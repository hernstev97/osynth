//! Gemeinsamer UI-Analyse-Zustand je `OSYNTH Analyse`-Instanz (läuft ausschließlich im
//! UI-Thread, niemals im Audio-Thread!).
//!
//! * Ein einziger [`SpektrumRechner`] (Mid/Side + L/R + Stereo + Mono) pro Instanz.
//! * Einmaliges Aktualisieren je Frame (`letzter_frame`), sodass gleichzeitig offenes Inline-Rack
//!   und Popout-Fenster dieselbe FFT, Spektrogramm-Textur, Goniometer-Wolke und Oszilloskop-Kurve
//!   ohne Doppelarbeit teilen.
//! * Strenger **0-Hz-Idle**: Wenn Stille anliegt (`audio_aktiv_stand` steht still) und alle
//!   Nachleucht-/Abfall-Spuren abgeklungen sind, wird kein `ctx.request_repaint()` angefordert.
use crate::eigen::Umfeld;
use crate::theme;
use eframe::egui::{self, Color32, ColorImage, Id, TextureFilter, TextureHandle, TextureOptions, TextureWrapMode};
use osynth_geraete::analyse::{
    LAUTHEIT_VERLAUF_N, LautheitPunkt, OsziFenster, SPEKTRUM_BODEN_DB, SpektrumRechner,
    StereoAbgriff, oszi_fenster_berechnen,
};
use osynth_modell::analyse::{
    AnalyseEinstellung, OszilloskopKanal, OszilloskopModus, OszilloskopTeilung, SpektrogrammQuelle,
};
use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

/// Breite (Zeit-Spalten) und Höhe (Log-Frequenz-Zeilen) der Spektrogramm-Textur (~110 KB VRAM).
pub const SPEKTRO_SPALTEN: usize = 220;
pub const SPEKTRO_ZEILEN: usize = 128;

/// Ein einzelner Nachleucht-Punkt im Goniometer (`x = (R−L)/2`, `y = (L+R)/2`, Alter in Sekunden).
#[derive(Clone, Copy, Debug)]
pub struct GonioPunkt {
    pub x: f32,
    pub y: f32,
    pub alter_s: f32,
}

/// Gepufferter Zustand einer `OSYNTH Analyse`-Instanz auf UI-Seite.
pub struct AnalyseUiZustand {
    pub spektrum: SpektrumRechner,
    /// Spektrogramm-Ring in dB: `SPEKTRO_SPALTEN` Spalten (alt → neu) × `SPEKTRO_ZEILEN` (20 Hz → 20 kHz)
    pub spektro_db: Vec<f32>,
    pub spektro_tex: Option<TextureHandle>,
    pub spektro_gefuellt: bool,
    spektro_quelle_alt: SpektrogrammQuelle,
    spektro_boden_alt: f64,
    spektro_decke_alt: f64,
    spektro_stand: u64,
    /// Goniometer-Phosphor-Punktwolke
    pub gonio_punkte: VecDeque<GonioPunkt>,
    /// Geglätteter Autoscale-Verstärkungsfaktor (1,0 = 0 dBFS füllt die volle Raute)
    pub gonio_autoscale_gain: f32,
    gonio_stand: u64,
    /// Oszilloskop-Wellenform-Schnappschuss
    pub oszi: OsziFenster,
    oszi_modus_alt: OszilloskopModus,
    oszi_teilung_alt: OszilloskopTeilung,
    oszi_kanal_alt: OszilloskopKanal,
    /// Loudness-Verlauf (60 s @ 10 Hz)
    pub lautheit_verlauf: Vec<LautheitPunkt>,
    /// Temporäre Lesepuffer (wiederverwendet, keine ständige Neu-Allokation)
    tmp_l: Vec<f32>,
    tmp_r: Vec<f32>,
    tmp_spalte: Vec<f32>,
    /// Synchronisation je Frame & 0-Hz-Idle
    letzter_aktiv_stand: u64,
    letzter_frame: u64,
    letzte_zeit: f64,
    pub braucht_repaint: bool,
    pub signal_laeuft: bool,
}

impl Default for AnalyseUiZustand {
    fn default() -> Self {
        AnalyseUiZustand {
            spektrum: SpektrumRechner::neu(8192),
            spektro_db: vec![SPEKTRUM_BODEN_DB; SPEKTRO_SPALTEN * SPEKTRO_ZEILEN],
            spektro_tex: None,
            spektro_gefuellt: false,
            spektro_quelle_alt: SpektrogrammQuelle::Stereo,
            spektro_boden_alt: -84.0,
            spektro_decke_alt: 0.0,
            spektro_stand: 0,
            gonio_punkte: VecDeque::with_capacity(2400),
            gonio_autoscale_gain: 1.0,
            gonio_stand: 0,
            oszi: OsziFenster::default(),
            oszi_modus_alt: OszilloskopModus::TempoSync,
            oszi_teilung_alt: OszilloskopTeilung::Viertel,
            oszi_kanal_alt: OszilloskopKanal::Stereo,
            lautheit_verlauf: vec![LautheitPunkt::default(); LAUTHEIT_VERLAUF_N],
            tmp_l: Vec::new(),
            tmp_r: Vec::new(),
            tmp_spalte: vec![SPEKTRUM_BODEN_DB; SPEKTRO_ZEILEN],
            letzter_aktiv_stand: 0,
            letzter_frame: u64::MAX,
            letzte_zeit: -1.0,
            braucht_repaint: false,
            signal_laeuft: false,
        }
    }
}

pub type ZustandHandle = Arc<Mutex<AnalyseUiZustand>>;

fn zustand_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-analyse-ui-zustand", plugin_id))
}

/// Holt (oder erzeugt einmalig) den geteilten UI-Zustand für diese Plugin-Instanz.
pub fn holen(ctx: &egui::Context, plugin_id: &str) -> ZustandHandle {
    let id = zustand_id(plugin_id);
    if let Some(h) = ctx.data(|d| d.get_temp::<ZustandHandle>(id)) {
        return h;
    }
    let h = Arc::new(Mutex::new(AnalyseUiZustand::default()));
    ctx.data_mut(|d| d.insert_temp(id, h.clone()));
    h
}

impl AnalyseUiZustand {
    /// Setzt Peak-Hold, Autoscale und optional den Spektrogramm-Verlauf zurück.
    pub fn alles_zuruecksetzen(&mut self, ctx: &egui::Context, plugin_id: &str, u: &Umfeld) {
        self.spektrum.peak_zuruecksetzen();
        self.gonio_autoscale_gain = 1.0;
        self.gonio_punkte.clear();
        self.spektro_db.fill(SPEKTRUM_BODEN_DB);
        self.spektro_gefuellt = false;
        self.spektro_textur_bauen(ctx, plugin_id, -84.0, 0.0);
        if let Some(g) = u.geteilt {
            g.anzeige.analyse.zuruecksetzen();
        }
    }

    /// Setzt nur den Autoscale-Zoom des Goniometers per Klick zurück.
    pub fn gonio_autoscale_reset(&mut self) {
        self.gonio_autoscale_gain = 1.0;
    }

    /// Aktualisiert alle UI-Rechner höchstens einmal je Frame aus dem lockfreien `StereoAbgriff`.
    pub fn auffrischen(&mut self, ctx: &egui::Context, e: &AnalyseEinstellung, u: &Umfeld) -> bool {
        let frame = ctx.cumulative_frame_nr();
        if self.letzter_frame == frame {
            return self.braucht_repaint;
        }
        self.letzter_frame = frame;

        let jetzt = ctx.input(|i| i.time);
        let dt = if self.letzte_zeit < 0.0 {
            1.0 / 60.0
        } else {
            (jetzt - self.letzte_zeit).clamp(0.0, 0.1) as f32
        };
        self.letzte_zeit = jetzt;

        let Some(g) = u.geteilt else {
            self.braucht_repaint = false;
            self.signal_laeuft = false;
            return false;
        };
        let az = &g.anzeige.analyse;
        if !az.abgriff.ist_aktiv() {
            self.braucht_repaint = false;
            self.signal_laeuft = false;
            return false;
        }

        let sr = {
            let s = g.anzeige.abtastrate.load(Ordering::Relaxed);
            if s == 0 { 48_000.0 } else { s as f32 }
        };
        let aktiv_stand = az.audio_aktiv_stand.load(Ordering::Acquire);
        let signal_aktiv = az.signal_aktiv.load(Ordering::Relaxed);
        let signal_neu = aktiv_stand != self.letzter_aktiv_stand;
        self.letzter_aktiv_stand = aktiv_stand;
        self.signal_laeuft = signal_neu || signal_aktiv;

        // 1. Spektrum & Mid/Side FFT
        let spektrum_bewegt = self.spektrum.aktualisieren(
            &az.abgriff,
            sr,
            dt,
            e.spektrum_fft.groesse(),
            e.spektrum_abfall.db_je_s(),
            e.spektrum_hold,
            signal_neu || signal_aktiv,
        );

        // 2. Spektrogramm: neue Spalte schieben wenn frisches Signal da ist, oder bei Parameterwechsel neu einfärben
        let spektro_param_neu = self.spektro_quelle_alt != e.spektrogramm_quelle
            || (self.spektro_boden_alt - e.spektrogramm_boden_db).abs() > 0.01
            || (self.spektro_decke_alt - e.spektrogramm_decke_db).abs() > 0.01;
        let abgriff_stand = az.abgriff.stand();
        let mut spektro_schmutzig = spektro_param_neu || self.spektro_tex.is_none();

        if self.spektro_quelle_alt != e.spektrogramm_quelle {
            self.spektro_db.fill(SPEKTRUM_BODEN_DB);
            self.spektro_gefuellt = false;
            self.spektro_stand = 0;
            self.spektro_quelle_alt = e.spektrogramm_quelle;
        }

        if signal_neu && abgriff_stand > self.spektro_stand {
            if !self.spektro_gefuellt && abgriff_stand >= 4096 {
                // Erster Aufhol-Lauf (z. B. beim Öffnen des Popouts oder im Screenshot):
                // bis zu 64 vergangene Zeitspalten aus dem Ringpuffer füllen, damit sofort
                // ein echter Zeitverlauf sichtbar ist!
                self.spektrogramm_aufholen(&az.abgriff, sr, e.spektrogramm_quelle);
                self.spektro_stand = abgriff_stand;
                self.spektro_gefuellt = true;
                spektro_schmutzig = true;
            } else {
                // Laufender Betrieb: pro Hop eine neue Spalte rechts einschieben (feste 3 dB/Okt
                // Gewichtung für gleichbleibende Spektrogramm-Lesbarkeit über die Zeit)
                self.spektrum.spektrogramm_spalte(
                    e.spektrogramm_quelle,
                    20.0,
                    20_000.0,
                    3.0,
                    &mut self.tmp_spalte,
                );
                self.spektro_spalte_schieben();
                self.spektro_stand = abgriff_stand;
                self.spektro_gefuellt = true;
                spektro_schmutzig = true;
            }
        }

        if spektro_schmutzig {
            self.spektro_boden_alt = e.spektrogramm_boden_db;
            self.spektro_decke_alt = e.spektrogramm_decke_db;
            self.spektro_textur_bauen(ctx, u.plugin_id, e.spektrogramm_boden_db as f32, e.spektrogramm_decke_db as f32);
        }

        // 3. Goniometer-Phosphor-Punktwolke (Nachleuchten + Autoscale)
        let trail_s = e.goniometer_trail.dauer_s();
        let mut gonio_bewegt = false;
        if dt > 0.0 && !self.gonio_punkte.is_empty() {
            for pt in &mut self.gonio_punkte {
                pt.alter_s += dt;
            }
            while self.gonio_punkte.front().is_some_and(|p| p.alter_s > trail_s) {
                self.gonio_punkte.pop_front();
            }
            if !self.gonio_punkte.is_empty() {
                gonio_bewegt = true;
            }
        }
        if signal_neu && abgriff_stand > self.gonio_stand {
            let max_lese = if self.gonio_stand == 0 { 4096 } else { 1536 };
            let neu_stand = az.abgriff.lesen_ab(self.gonio_stand, &mut self.tmp_l, &mut self.tmp_r, max_lese);
            self.gonio_stand = neu_stand;
            let len = self.tmp_l.len().min(self.tmp_r.len());
            if len > 0 {
                let ziel_punkte = if self.gonio_punkte.is_empty() { 720 } else { 360 };
                let schritt = (len / ziel_punkte).max(1);
                let mut sp_max = 0.0f32;
                for i in (0..len).step_by(schritt) {
                    let l = self.tmp_l[i];
                    let r = self.tmp_r[i];
                    let x = (r - l) * 0.5;
                    let y = (l + r) * 0.5;
                    sp_max = sp_max.max(x.abs() + y.abs());
                    if self.gonio_punkte.len() >= 2200 {
                        self.gonio_punkte.pop_front();
                    }
                    self.gonio_punkte.push_back(GonioPunkt { x, y, alter_s: 0.0 });
                }
                if e.goniometer_autoscale && sp_max > 0.002 {
                    let ziel = (0.86 / sp_max).clamp(0.5, 14.0);
                    // Schnelles Nachgeben bei lauten Spitzen, langsames Nachziehen bei leisen Passagen
                    let k = if ziel < self.gonio_autoscale_gain { 0.35 } else { 0.06 };
                    self.gonio_autoscale_gain += (ziel - self.gonio_autoscale_gain) * k;
                } else if !e.goniometer_autoscale {
                    self.gonio_autoscale_gain = 1.0;
                }
                gonio_bewegt = true;
            }
        }

        // 4. Oszilloskop-Fenster (nur aktualisieren wenn nicht eingefroren und frisches Signal oder Parameterwechsel)
        let oszi_param_neu = self.oszi_modus_alt != e.oszi_modus
            || self.oszi_teilung_alt != e.oszi_teilung
            || self.oszi_kanal_alt != e.oszi_kanal;
        if !e.oszi_freeze && (signal_neu || oszi_param_neu || self.oszi.a.is_empty()) && abgriff_stand > 0 {
            let bpm = az.bpm.lesen().max(20.0) as f64;
            let ende_schlag = az.ende_schlag();
            self.oszi = oszi_fenster_berechnen(
                &az.abgriff,
                sr as f64,
                bpm,
                ende_schlag,
                e.oszi_modus,
                e.oszi_teilung,
                e.oszi_kanal == OszilloskopKanal::MidSide,
                512,
            );
            self.oszi_modus_alt = e.oszi_modus;
            self.oszi_teilung_alt = e.oszi_teilung;
            self.oszi_kanal_alt = e.oszi_kanal;
        }

        // 5. Loudness-Verlauf lesen
        az.verlauf.lesen(&mut self.lautheit_verlauf);

        // Strenger 0-Hz-Idle: nur neu zeichnen, solange frisches Signal ankommt oder Nachleuchten/Abfall läuft.
        // Wenn `signal_aktiv == false` und `signal_neu` einmalig einen Schnappschuss gezogen hat
        // (z. B. statischer Screenshot-Harness), nicht unendlich weiterdrehen.
        self.braucht_repaint = if signal_aktiv {
            true
        } else if signal_neu {
            false
        } else {
            spektrum_bewegt || gonio_bewegt
        };
        self.braucht_repaint
    }

    fn spektro_spalte_schieben(&mut self) {
        // Alle Spalten um 1 nach links verschieben, neue Spalte rechts eintragen
        let zeilen = SPEKTRO_ZEILEN;
        let spalten = SPEKTRO_SPALTEN;
        for row in 0..zeilen {
            let off = row * spalten;
            self.spektro_db.copy_within((off + 1)..(off + spalten), off);
            self.spektro_db[off + spalten - 1] = self.tmp_spalte[row];
        }
    }

    fn spektrogramm_aufholen(&mut self, abgriff: &StereoAbgriff, sr: f32, quelle: SpektrogrammQuelle) {
        let fft_n = 2048usize;
        let hops = SPEKTRO_SPALTEN;
        let hop_schritt = 512usize;
        let gesamt = fft_n + (hops - 1) * hop_schritt;
        let verfuegbar = (abgriff.stand() as usize).min(gesamt);
        if verfuegbar < fft_n {
            self.spektrum.spektrogramm_spalte(quelle, 20.0, 20_000.0, 3.0, &mut self.tmp_spalte);
            self.spektro_spalte_schieben();
            return;
        }
        let mut bl = vec![0.0f32; verfuegbar];
        let mut br = vec![0.0f32; verfuegbar];
        abgriff.lesen(&mut bl, &mut br);
        let mut rechner = SpektrumRechner::neu(fft_n);
        let anzahl = ((verfuegbar - fft_n) / hop_schritt + 1).min(SPEKTRO_SPALTEN);
        for h in 0..anzahl {
            let start = h * hop_schritt;
            rechner.verarbeiten_puffer(&bl[start..start + fft_n], &br[start..start + fft_n], sr, 120.0);
            rechner.spektrogramm_spalte(quelle, 20.0, 20_000.0, 3.0, &mut self.tmp_spalte);
            self.spektro_spalte_schieben();
        }
    }

    fn spektro_textur_bauen(&mut self, ctx: &egui::Context, plugin_id: &str, boden_db: f32, decke_db: f32) {
        let span = (decke_db - boden_db).max(6.0);
        let mut pixels = vec![Color32::TRANSPARENT; SPEKTRO_SPALTEN * SPEKTRO_ZEILEN];
        for y in 0..SPEKTRO_ZEILEN {
            // y = 0 im Bild ist oben (= 20 kHz), Zeile 0 in spektro_db ist unten (= 20 Hz)
            let row = SPEKTRO_ZEILEN - 1 - y;
            let src_off = row * SPEKTRO_SPALTEN;
            let dst_off = y * SPEKTRO_SPALTEN;
            for x in 0..SPEKTRO_SPALTEN {
                let db = self.spektro_db[src_off + x];
                let norm = ((db - boden_db) / span).clamp(0.0, 1.0);
                pixels[dst_off + x] = theme::analyse_spektrogramm_farbe(norm);
            }
        }
        let img = ColorImage::new([SPEKTRO_SPALTEN, SPEKTRO_ZEILEN], pixels);
        let opts = TextureOptions {
            magnification: TextureFilter::Linear,
            minification: TextureFilter::Linear,
            wrap_mode: TextureWrapMode::ClampToEdge,
            mipmap_mode: None,
        };
        if let Some(tex) = &mut self.spektro_tex {
            tex.set(img, opts);
        } else {
            self.spektro_tex = Some(ctx.load_texture(format!("osynth-analyse-spektro-{plugin_id}"), img, opts));
        }
    }
}
