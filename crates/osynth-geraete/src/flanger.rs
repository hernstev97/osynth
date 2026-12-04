//! OSYNTH Flanger (`OSY-139`): Kammfilter-, Tape-, Jet-BBD- & echter Through-Zero-Flanger auf
//! Basis von [`crate::zeit_kern`].
//!
//! * 4 Modi:
//!   - `Klassisch`: sauberer 64-Bit-Stereo-Flanger (0 Samples Latenz)
//!   - `Through-Zero`: echtes Through-Zero-Tape-Flanging mit phasenkorrektem Dry-Referenzdelay
//!     (`5,0 ms` = 240 Samples @ 48 kHz), gemeldet an die Engine für exakten Latenzausgleich (PDC),
//!     sodass Wet sauber durch `Δt = 0` läuft und den vollen Tape-Auslöschungspunkt trifft.
//!   - `Tape`: Bandmaschinen-Flanger mit [`TapeStufe`] (Sättigung, Kopf-EQ, Wow/Flutter).
//!   - `Jet-BBD`: druckvoller Resonanz-Flanger mit [`BbdStufe`].
//! * Bipolares Feedback (`−98 % … +98 %`), stabil selbstbegrenzend durch [`FeedbackLimiter`].
//!
//! ## Echtzeit-Vertrag
//! Reserviert Speicher ausschließlich in [`Flanger::neu`]; [`Geraet::prozess`] ist streng
//! allokationsfrei (`assert_no_alloc`), 64-Bit-intern, blockgrößen-invariant (inkl. Blockgröße 1),
//! denormalgeschützt und selbstheilend gegen `NaN`/`Inf`.
use crate::bausteine::denormal;
use crate::bausteine::glaettung::{Einpol, db_zu_faktor};
use crate::zeit_kern::verzoegerung::bereinigen;
use crate::zeit_kern::{
    BbdStufe, FeedbackLimiter, LfoWelle, MehrphasenLfo, TapeStufe, TptSvf, Verzoegerung,
};
use crate::{Anzeige, AtomF32, Geraet};
use osynth_modell::flanger::{FlangerEinstellung, FlangerModus, flanger_param};
use std::sync::atomic::{AtomicBool, Ordering};

/// Anzeige-Daten von OSYNTH Flanger für die Oberfläche (Audio-Thread schreibt, UI liest lockfrei).
pub struct FlangerAnzeige {
    /// Wet-Signalspitze links/rechts seit dem letzten Lesen (`tauschen(0.0)`)
    pub wet_spitze: [AtomF32; 2],
    /// Aktuelle effektive Verzögerung L/R in ms (im Through-Zero-Modus: signiertes `Δt` in ms)
    pub delay_ms: [AtomF32; 2],
    /// Aktuelle LFO-Position L/R in `[-1, 1]`
    pub lfo_pos: [AtomF32; 2],
    /// Läuft gerade hörbares Signal (für 0-Hz-Idle)
    pub aktiv: AtomicBool,
}

impl FlangerAnzeige {
    pub fn neu() -> Self {
        FlangerAnzeige {
            wet_spitze: [AtomF32::neu(0.0), AtomF32::neu(0.0)],
            delay_ms: [AtomF32::neu(2.5), AtomF32::neu(2.5)],
            lfo_pos: [AtomF32::neu(0.0), AtomF32::neu(0.5)],
            aktiv: AtomicBool::new(false),
        }
    }
}

/// Gemeldete Latenz in Samples für OSYNTH Flanger (nur im `Through-Zero`-Modus > 0 für PDC).
pub fn latenz_samples(e: &FlangerEinstellung, abtastrate: f64) -> usize {
    e.latenz(abtastrate)
}

/// Maximale Verzögerungs-Pufferdauer in Sekunden (32 ms für volle Flanger- & TZF-Reserve).
const MAX_VERZ_S: f64 = 0.032;
/// Blockgrößen-invarianter Sample-Takt für Filterkoeffizienten-Updates.
const KOEFF_TAKT: u64 = 32;

/// Das DSP-Gerät OSYNTH Flanger (`OSY-139`).
pub struct Flanger {
    sr: f64,
    einstellung: FlangerEinstellung,
    bpm: f64,
    /// Beim Einrasten festgesetzte Through-Zero-Latenz in Samples (`0` oder `(5 ms * sr).round()`)
    tzf_latenz: usize,
    // Modulierter Wet-Ringpuffer + fester Dry-Referenzpuffer für Through-Zero
    verz: [Verzoegerung; 2],
    dry_ref: [Verzoegerung; 2],
    fb_zustand: [f64; 2],
    // LFO
    lfo: MehrphasenLfo,
    // Geglättete Parameter
    g_dry: Einpol,
    g_wet: Einpol,
    g_tiefe: Einpol,
    g_manuell_ms: Einpol,
    g_feedback: Einpol,
    g_phase: Einpol,
    g_ausgang: Einpol,
    // Filter & Charakterstufen
    wet_hp: [TptSvf; 2],
    tape: TapeStufe,
    bbd: BbdStufe,
    fb_lim: FeedbackLimiter,
    sample_zaehler: u64,
    koeff_schmutzig: bool,
}

impl Flanger {
    pub fn neu(abtastrate: f64, _max_block: usize) -> Self {
        let sr = abtastrate.max(8000.0);
        let e = FlangerEinstellung::default();
        let max_s = (MAX_VERZ_S * sr).ceil() as usize;
        let dry_s = (0.012 * sr).ceil() as usize;
        let mut f = Flanger {
            sr,
            einstellung: e.clone(),
            bpm: 120.0,
            tzf_latenz: 0,
            verz: [Verzoegerung::neu(max_s), Verzoegerung::neu(max_s)],
            dry_ref: [Verzoegerung::neu(dry_s), Verzoegerung::neu(dry_s)],
            fb_zustand: [0.0; 2],
            lfo: MehrphasenLfo::neu(0.0),
            g_dry: Einpol::neu(1.0, 0.015, sr, 1e-5),
            g_wet: Einpol::neu(0.0, 0.015, sr, 1e-5),
            g_tiefe: Einpol::neu(e.tiefe, 0.020, sr, 1e-5),
            g_manuell_ms: Einpol::neu(e.manuell_ms, 0.020, sr, 1e-4),
            g_feedback: Einpol::neu(e.feedback, 0.015, sr, 1e-5),
            g_phase: Einpol::neu(e.stereo_phase_grad / 360.0, 0.020, sr, 1e-5),
            g_ausgang: Einpol::neu(db_zu_faktor(e.ausgang_db), 0.015, sr, 1e-5),
            wet_hp: [TptSvf::neu(e.hochpass_hz, 0.707, sr), TptSvf::neu(e.hochpass_hz, 0.707, sr)],
            tape: TapeStufe::neu(sr),
            bbd: BbdStufe::neu(sr),
            fb_lim: FeedbackLimiter::neu(sr, 0.90),
            sample_zaehler: 0,
            koeff_schmutzig: true,
        };
        f.ziele_aktualisieren();
        f.einrasten();
        f
    }

    fn effektive_rate_hz(&self) -> f64 {
        if self.einstellung.sync {
            self.einstellung.rate_note.hz_bei_bpm(self.bpm)
        } else {
            self.einstellung.rate_hz.clamp(0.03, 8.0)
        }
    }

    fn ziele_aktualisieren(&mut self) {
        let e = &self.einstellung;
        let m = e.mix.clamp(0.0, 1.0);
        // Gleichleistungsmischung: bei 50 % sind dry_g und wet_g exakt gleich (0,7071) ->
        // im Through-Zero-Modus perfekte Auslöschung am Punkt Δt = 0!
        self.g_dry.ziel((1.0 - m).sqrt());
        self.g_wet.ziel(m.sqrt());
        self.g_tiefe.ziel(e.tiefe.clamp(0.0, 1.0));
        self.g_manuell_ms.ziel(e.manuell_ms.clamp(0.2, 15.0));
        self.g_feedback.ziel(e.feedback.clamp(-0.98, 0.98));
        self.g_phase.ziel(e.stereo_phase_grad.clamp(0.0, 180.0) / 360.0);
        self.g_ausgang.ziel(db_zu_faktor(e.ausgang_db));
        self.koeff_schmutzig = true;
    }

    fn koeffizienten_anwenden(&mut self) {
        let hp = self.einstellung.hochpass_hz.clamp(20.0, 1200.0);
        self.wet_hp[0].setzen(hp, 0.707, self.sr);
        self.wet_hp[1].setzen(hp, 0.707, self.sr);
        self.koeff_schmutzig = false;
    }
}

impl Geraet for Flanger {
    fn parameter(&mut self, id: u32, wert: f64) {
        let Some(b) = flanger_param::bereich(id) else { return };
        let w = b.begrenzen(wert);
        self.einstellung.setzen(id, w);
        self.ziele_aktualisieren();
    }

    fn einrasten(&mut self) {
        // Latenz für die Lebensdauer dieser Instanz festlegen (Engine baut bei Moduswechsel neu)
        self.tzf_latenz = latenz_samples(&self.einstellung, self.sr);
        self.g_dry.einrasten();
        self.g_wet.einrasten();
        self.g_tiefe.einrasten();
        self.g_manuell_ms.einrasten();
        self.g_feedback.einrasten();
        self.g_phase.einrasten();
        self.g_ausgang.einrasten();
        self.koeffizienten_anwenden();
    }

    fn latenz(&self) -> usize {
        self.tzf_latenz
    }

    fn transport(&mut self, bpm: f64, _spielt: bool, _schlag: f64) {
        if bpm.is_finite() && bpm >= 20.0 {
            self.bpm = bpm.clamp(20.0, 300.0);
        }
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], _sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        let _schutz = denormal::Schutz::an();
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let rate_hz = self.effektive_rate_hz();
        let ms_zu_s = 0.001 * self.sr;
        let s_zu_ms = 1000.0 / self.sr;
        let max_d_s = (self.verz[0].max_samples().saturating_sub(4)) as f64;
        let modus = self.einstellung.modus;
        let tzf_aktiv = self.tzf_latenz > 0;
        let ref_ms = self.tzf_latenz as f64 * s_zu_ms;
        let hp_aktiv = self.einstellung.hochpass_hz > 20.5;

        let mut wet_max_l = 0.0f32;
        let mut wet_max_r = 0.0f32;
        let mut letzte_ms = [self.einstellung.manuell_ms as f32; 2];
        let mut letzte_lfo = [0.0f32; 2];

        for i in 0..n {
            if self.koeff_schmutzig || (self.sample_zaehler & (KOEFF_TAKT - 1)) == 0 {
                self.koeffizienten_anwenden();
            }
            self.sample_zaehler = self.sample_zaehler.wrapping_add(1);

            let in_l = bereinigen(l[i] as f64);
            let in_r = bereinigen(r[i] as f64);

            let dry_g = self.g_dry.weiter();
            let wet_g = self.g_wet.weiter();
            let tiefe = self.g_tiefe.weiter();
            let manuell_ms = self.g_manuell_ms.weiter();
            let fb_g = self.g_feedback.weiter();
            let phase_off = self.g_phase.weiter();
            let out_g = self.g_ausgang.weiter();

            // LFO fortschalten
            self.lfo.weiter(rate_hz, self.sr);
            let welle = match modus {
                FlangerModus::ThroughZero => LfoWelle::Sinus,
                FlangerModus::JetBbd => LfoWelle::Dreieck,
                FlangerModus::Klassisch | FlangerModus::Tape => LfoWelle::Sinus,
            };
            let ml = self.lfo.wert(welle, 0.0);
            let mr = self.lfo.wert(welle, phase_off);
            letzte_lfo = [ml as f32, mr as f32];

            // Tape-Wow/Flutter nur im Tape-Modus (im Through-Zero-Modus präzise phasenrein)
            let (wow_l, wow_r) = if modus == FlangerModus::Tape {
                self.tape.wow_flutter_ms(0.18 + 0.30 * tiefe)
            } else {
                (0.0, 0.0)
            };

            // 1. Dry-Referenz (nur bei aktivem Through-Zero um exakt tzf_latenz Samples verzögert)
            //    und Wet-Delay-Line gleichzeitig schreiben -> nach schreiben() liegt x[n - k] an Index k + 1!
            let (dry_l, dry_r) = if tzf_aktiv {
                self.dry_ref[0].schreiben(in_l);
                self.dry_ref[1].schreiben(in_r);
                (
                    self.dry_ref[0].lesen_ganz(self.tzf_latenz + 1),
                    self.dry_ref[1].lesen_ganz(self.tzf_latenz + 1),
                )
            } else {
                (in_l, in_r)
            };
            self.verz[0].schreiben(in_l + self.fb_zustand[0]);
            self.verz[1].schreiben(in_r + self.fb_zustand[1]);

            // 2. Modulierte Verzögerungszeiten L/R bestimmen (+1 Sample für exakten Abstand nach schreiben())
            let (dl_s, dr_s) = if tzf_aktiv {
                // Echtes Through-Zero: bei Manuell = 2,5 ms liegt der Mittelpunkt exakt auf ref_ms (Δt = 0).
                // Der LFO schwingt symmetrisch über ±4,2 ms um Δt = 0 (sicher >= 2 Samples im Ringpuffer).
                let zentrum_ms = ref_ms + (manuell_ms - 2.5) * 0.45;
                let hub_ms = tiefe * 4.2;
                let dl_ms = (zentrum_ms + ml * hub_ms).clamp(0.08, 22.0);
                let dr_ms = (zentrum_ms + mr * hub_ms).clamp(0.08, 22.0);
                letzte_ms = [(dl_ms - ref_ms) as f32, (dr_ms - ref_ms) as f32];
                ((dl_ms * ms_zu_s + 1.0).clamp(2.0, max_d_s), (dr_ms * ms_zu_s + 1.0).clamp(2.0, max_d_s))
            } else {
                // Logarithmischer Delay-Sweep: Kammfilter-Kerben wandern gleichmäßig im Oktavraum!
                let okt_hub = tiefe * 1.65;
                let dl_ms = (manuell_ms * 2.0f64.powf(ml * okt_hub) + wow_l).clamp(0.12, 22.0);
                let dr_ms = (manuell_ms * 2.0f64.powf(mr * okt_hub) + wow_r).clamp(0.12, 22.0);
                letzte_ms = [dl_ms as f32, dr_ms as f32];
                ((dl_ms * ms_zu_s + 1.0).clamp(2.0, max_d_s), (dr_ms * ms_zu_s + 1.0).clamp(2.0, max_d_s))
            };

            let mut wl = self.verz[0].lesen_hermite(dl_s);
            let mut wr = self.verz[1].lesen_hermite(dr_s);

            // 3. Hochpass auf dem Wet- & Feedback-Weg (bei 20 Hz exakt bypass für reinen TZF-Nullpunkt)
            if hp_aktiv {
                wl = self.wet_hp[0].hochpass(wl);
                wr = self.wet_hp[1].hochpass(wr);
            }

            // 4. Modus-spezifische Charakterstufe
            let (cl, cr) = match modus {
                FlangerModus::Klassisch | FlangerModus::ThroughZero => (wl, wr),
                FlangerModus::Tape => self.tape.schritt(wl, wr, 0.55 + 0.35 * fb_g.abs()),
                FlangerModus::JetBbd => self.bbd.schritt(wl, wr),
            };

            // 5. Bipolares Feedback (−98 % … +98 %), sicher gebändigt durch FeedbackLimiter + DC-Blocker
            let (fl, fr) = self.fb_lim.schritt(cl * fb_g, cr * fb_g);
            self.fb_zustand = [fl, fr];

            // 6. Mischung Dry + Wet (im Through-Zero-Modus invertiertes Wet für volle Tape-Auslöschung bei Δt = 0)
            let wet_vorz = if tzf_aktiv { -1.0 } else { 1.0 };
            wet_max_l = wet_max_l.max((cl * wet_g).abs() as f32);
            wet_max_r = wet_max_r.max((cr * wet_g).abs() as f32);

            let yl = bereinigen((dry_l * dry_g + wet_vorz * cl * wet_g) * out_g);
            let yr = bereinigen((dry_r * dry_g + wet_vorz * cr * wet_g) * out_g);
            l[i] = yl as f32;
            r[i] = yr as f32;
        }

        let az = &anzeige.flanger;
        az.wet_spitze[0].anheben(wet_max_l);
        az.wet_spitze[1].anheben(wet_max_r);
        az.delay_ms[0].setzen(letzte_ms[0]);
        az.delay_ms[1].setzen(letzte_ms[1]);
        az.lfo_pos[0].setzen(letzte_lfo[0]);
        az.lfo_pos[1].setzen(letzte_lfo[1]);
        az.aktiv.store(wet_max_l > 1e-4 || wet_max_r > 1e-4, Ordering::Relaxed);
    }

    fn zuruecksetzen(&mut self) {
        self.verz[0].zuruecksetzen();
        self.verz[1].zuruecksetzen();
        self.dry_ref[0].zuruecksetzen();
        self.dry_ref[1].zuruecksetzen();
        self.fb_zustand = [0.0; 2];
        self.lfo.zuruecksetzen(0.0);
        self.wet_hp[0].zuruecksetzen();
        self.wet_hp[1].zuruecksetzen();
        self.tape.zuruecksetzen();
        self.bbd.zuruecksetzen();
        self.fb_lim.zuruecksetzen();
        self.sample_zaehler = 0;
        self.koeff_schmutzig = true;
    }
}
