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

/// Bitmasken der tatsächlich sichtbaren Module (nicht gezeigte Module rechnen im UI-Thread nichts).
pub const MODUL_SPEKTRUM: u8 = 1 << 0;
pub const MODUL_GONIO: u8 = 1 << 1;
pub const MODUL_LAUTHEIT: u8 = 1 << 2;
pub const MODUL_SPEKTRO: u8 = 1 << 3;
pub const MODUL_OSZI: u8 = 1 << 4;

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
    /// Spektrogramm-Ring in dB: `SPEKTRO_SPALTEN` Spalten (Ring ab `spektro_kopf` = älteste) × `SPEKTRO_ZEILEN` (20 Hz → 20 kHz)
    pub spektro_db: Vec<f32>,
    /// Nächste Schreibspalte (= älteste Spalte) im GPU-Ringpuffer `spektro_tex`
    pub spektro_kopf: usize,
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
    letzte_module: u8,
    letzter_frame_dt: f32,
    letzter_frame_signal_neu: bool,
    letzter_frame_signal_aktiv: bool,
    letzte_zeit: f64,
    pub braucht_repaint: bool,
    pub signal_laeuft: bool,
}

impl Default for AnalyseUiZustand {
    fn default() -> Self {
        AnalyseUiZustand {
            spektrum: SpektrumRechner::neu(8192),
            spektro_db: vec![SPEKTRUM_BODEN_DB; SPEKTRO_SPALTEN * SPEKTRO_ZEILEN],
            spektro_kopf: 0,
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
            letzte_module: 0,
            letzter_frame_dt: 1.0 / 60.0,
            letzter_frame_signal_neu: false,
            letzter_frame_signal_aktiv: false,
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
        self.spektro_kopf = 0;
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

    /// Aktualisiert nur die tatsächlich sichtbaren UI-Rechner (`module_mask`) höchstens einmal je Frame
    /// aus dem lockfreien `StereoAbgriff`. Öffnet dieselbe Instanz Rack + Popout im selben Frame mit
    /// unterschiedlichen Slots, werden nur die noch fehlenden Module nachgezogen.
    pub fn auffrischen(&mut self, ctx: &egui::Context, e: &AnalyseEinstellung, u: &Umfeld, module_mask: u8) -> bool {
        let frame = ctx.cumulative_frame_nr();
        let gleicher_frame = self.letzter_frame == frame;
        let zu_rechnen = if gleicher_frame {
            let fehlend = module_mask & !self.letzte_module;
            if fehlend == 0 {
                return self.braucht_repaint;
            }
            self.letzte_module |= fehlend;
            fehlend
        } else {
            self.letzter_frame = frame;
            self.letzte_module = module_mask;
            module_mask
        };

        let Some(g) = u.geteilt else {
            if !gleicher_frame {
                self.braucht_repaint = false;
                self.signal_laeuft = false;
            }
            return false;
        };
        let az = &g.anzeige.analyse;
        if !az.abgriff.ist_aktiv() {
            if !gleicher_frame {
                self.braucht_repaint = false;
                self.signal_laeuft = false;
            }
            return false;
        }

        let (dt, signal_neu, signal_aktiv) = if gleicher_frame {
            (self.letzter_frame_dt, self.letzter_frame_signal_neu, self.letzter_frame_signal_aktiv)
        } else {
            let jetzt = ctx.input(|i| i.time);
            let dt = if self.letzte_zeit < 0.0 {
                1.0 / 60.0
            } else {
                (jetzt - self.letzte_zeit).clamp(0.0, 0.1) as f32
            };
            self.letzte_zeit = jetzt;
            let aktiv_stand = az.audio_aktiv_stand.load(Ordering::Acquire);
            let signal_aktiv = az.signal_aktiv.load(Ordering::Relaxed);
            let signal_neu = aktiv_stand != self.letzter_aktiv_stand;
            self.letzter_aktiv_stand = aktiv_stand;
            self.letzter_frame_dt = dt;
            self.letzter_frame_signal_neu = signal_neu;
            self.letzter_frame_signal_aktiv = signal_aktiv;
            self.signal_laeuft = signal_neu || signal_aktiv;
            (dt, signal_neu, signal_aktiv)
        };

        let sr = {
            let s = g.anzeige.abtastrate.load(Ordering::Relaxed);
            if s == 0 { 48_000.0 } else { s as f32 }
        };
        let abgriff_stand = az.abgriff.stand();

        // 1. Spektrum & Mid/Side FFT (nur wenn Spektrum oder Spektrogramm sichtbar ist)
        let spektrum_schon = gleicher_frame && (self.letzte_module & !zu_rechnen) & (MODUL_SPEKTRUM | MODUL_SPEKTRO) != 0;
        let spektrum_bewegt = if !spektrum_schon && (zu_rechnen & (MODUL_SPEKTRUM | MODUL_SPEKTRO)) != 0 {
            self.spektrum.aktualisieren(
                &az.abgriff,
                sr,
                dt,
                e.spektrum_fft.groesse(),
                e.spektrum_abfall.db_je_s(),
                e.spektrum_hold,
                signal_neu || signal_aktiv,
            )
        } else {
            false
        };

        // 2. Spektrogramm (GPU-Ringpuffer: nur 1 Spalte / 512 B per `set_partial` je Hop statt 112 KB)
        if (zu_rechnen & MODUL_SPEKTRO) != 0 {
            let spektro_param_neu = self.spektro_quelle_alt != e.spektrogramm_quelle
                || (self.spektro_boden_alt - e.spektrogramm_boden_db).abs() > 0.01
                || (self.spektro_decke_alt - e.spektrogramm_decke_db).abs() > 0.01;
            let mut voll_neu = spektro_param_neu || self.spektro_tex.is_none();

            if self.spektro_quelle_alt != e.spektrogramm_quelle {
                self.spektro_db.fill(SPEKTRUM_BODEN_DB);
                self.spektro_kopf = 0;
                self.spektro_gefuellt = false;
                self.spektro_stand = 0;
                self.spektro_quelle_alt = e.spektrogramm_quelle;
                voll_neu = true;
            }

            let mut einzelspalte_col: Option<usize> = None;
            if signal_neu && abgriff_stand > self.spektro_stand {
                if !self.spektro_gefuellt && abgriff_stand >= 4096 {
                    // Erster Aufhol-Lauf (z. B. beim Öffnen des Popouts oder im Screenshot)
                    self.spektrogramm_aufholen(&az.abgriff, sr, e.spektrogramm_quelle);
                    self.spektro_stand = abgriff_stand;
                    self.spektro_gefuellt = true;
                    voll_neu = true;
                } else {
                    self.spektrum.spektrogramm_spalte(
                        e.spektrogramm_quelle,
                        20.0,
                        20_000.0,
                        3.0,
                        &mut self.tmp_spalte,
                    );
                    let col = self.spektro_spalte_schreiben();
                    self.spektro_stand = abgriff_stand;
                    self.spektro_gefuellt = true;
                    einzelspalte_col = Some(col);
                }
            }

            if voll_neu {
                self.spektro_boden_alt = e.spektrogramm_boden_db;
                self.spektro_decke_alt = e.spektrogramm_decke_db;
                self.spektro_textur_bauen(ctx, u.plugin_id, e.spektrogramm_boden_db as f32, e.spektrogramm_decke_db as f32);
            } else if let Some(col) = einzelspalte_col {
                self.spektro_spalte_hochladen(col, e.spektrogramm_boden_db as f32, e.spektrogramm_decke_db as f32);
            }
        }

        // 3. Goniometer-Phosphor-Punktwolke (nur wenn Goniometer sichtbar ist)
        let mut gonio_bewegt = false;
        if (zu_rechnen & MODUL_GONIO) != 0 {
            let trail_s = e.goniometer_trail.dauer_s();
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
        }

        // 4. Oszilloskop-Fenster (nur wenn sichtbar, nicht eingefroren und frisches Signal/Parameter)
        if (zu_rechnen & MODUL_OSZI) != 0 {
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
        }

        // 5. Loudness-Verlauf lesen (nur wenn Loudness-Modul sichtbar ist)
        if (zu_rechnen & MODUL_LAUTHEIT) != 0 {
            az.verlauf.lesen(&mut self.lautheit_verlauf);
        }

        // Strenger 0-Hz-Idle: nur neu zeichnen, solange frisches Signal ankommt oder Nachleuchten/Abfall läuft.
        let dies = if signal_aktiv {
            true
        } else if signal_neu {
            false
        } else {
            spektrum_bewegt || gonio_bewegt
        };
        if gleicher_frame {
            self.braucht_repaint |= dies;
        } else {
            self.braucht_repaint = dies;
        }
        self.braucht_repaint
    }

    /// Schreibt `self.tmp_spalte` in die aktuelle Ringspalte `spektro_kopf` (O(ZEILEN), kein Verschieben)
    /// und liefert den beschriebenen Spaltenindex zurück.
    fn spektro_spalte_schreiben(&mut self) -> usize {
        let col = self.spektro_kopf % SPEKTRO_SPALTEN;
        for row in 0..SPEKTRO_ZEILEN {
            self.spektro_db[row * SPEKTRO_SPALTEN + col] = self.tmp_spalte[row];
        }
        self.spektro_kopf = (col + 1) % SPEKTRO_SPALTEN;
        col
    }

    fn spektrogramm_aufholen(&mut self, abgriff: &StereoAbgriff, sr: f32, quelle: SpektrogrammQuelle) {
        self.spektro_db.fill(SPEKTRUM_BODEN_DB);
        self.spektro_kopf = 0;
        let fft_n = 2048usize;
        let hops = SPEKTRO_SPALTEN;
        let hop_schritt = 512usize;
        let gesamt = fft_n + (hops - 1) * hop_schritt;
        let verfuegbar = (abgriff.stand() as usize).min(gesamt);
        if verfuegbar < fft_n {
            self.spektrum.spektrogramm_spalte(quelle, 20.0, 20_000.0, 3.0, &mut self.tmp_spalte);
            let col = SPEKTRO_SPALTEN - 1;
            for row in 0..SPEKTRO_ZEILEN {
                self.spektro_db[row * SPEKTRO_SPALTEN + col] = self.tmp_spalte[row];
            }
            return;
        }
        let mut bl = vec![0.0f32; verfuegbar];
        let mut br = vec![0.0f32; verfuegbar];
        abgriff.lesen(&mut bl, &mut br);
        let mut rechner = SpektrumRechner::neu(fft_n);
        let anzahl = ((verfuegbar - fft_n) / hop_schritt + 1).min(SPEKTRO_SPALTEN);
        let start_col = SPEKTRO_SPALTEN - anzahl;
        for h in 0..anzahl {
            let start = h * hop_schritt;
            rechner.verarbeiten_puffer(&bl[start..start + fft_n], &br[start..start + fft_n], sr, 120.0);
            rechner.spektrogramm_spalte(quelle, 20.0, 20_000.0, 3.0, &mut self.tmp_spalte);
            let col = start_col + h;
            for row in 0..SPEKTRO_ZEILEN {
                self.spektro_db[row * SPEKTRO_SPALTEN + col] = self.tmp_spalte[row];
            }
        }
    }

    fn spektro_tex_opts() -> TextureOptions {
        TextureOptions {
            magnification: TextureFilter::Linear,
            minification: TextureFilter::Linear,
            wrap_mode: TextureWrapMode::ClampToEdge,
            mipmap_mode: None,
        }
    }

    fn spektro_spalte_hochladen(&mut self, col: usize, boden_db: f32, decke_db: f32) {
        let Some(tex) = &mut self.spektro_tex else { return };
        let span = (decke_db - boden_db).max(6.0);
        let mut pixels = vec![Color32::TRANSPARENT; SPEKTRO_ZEILEN];
        for (y, px) in pixels.iter_mut().enumerate() {
            let row = SPEKTRO_ZEILEN - 1 - y;
            let db = self.spektro_db[row * SPEKTRO_SPALTEN + col];
            let norm = ((db - boden_db) / span).clamp(0.0, 1.0);
            *px = theme::analyse_spektrogramm_farbe(norm);
        }
        tex.set_partial([col, 0], ColorImage::new([1, SPEKTRO_ZEILEN], pixels), Self::spektro_tex_opts());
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
        let opts = Self::spektro_tex_opts();
        if let Some(tex) = &mut self.spektro_tex {
            tex.set(img, opts);
        } else {
            self.spektro_tex = Some(ctx.load_texture(format!("osynth-analyse-spektro-{plugin_id}"), img, opts));
        }
    }
}
