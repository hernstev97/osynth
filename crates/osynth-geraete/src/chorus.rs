//! OSYNTH Chorus (`OSY-139`): Charakterstarker Stereo-, 3-Phasen-Ensemble-, Dimension- &
//! Juno-BBD-Chorus auf Basis von [`crate::zeit_kern`].
//!
//! * 4 Modi: `Klassisch` (Stereo-Chorus), `Ensemble` (3-Phasen-Solina-Dreistimmen-Chor mit
//!   [`EnsembleLfo`]), `Dimension` (4-Stufen-Dimension-D-artig, breit & mono-kompatibel),
//!   `Juno-BBD` (warmer Dual-Dreieck-Eimerkettensound).
//! * 3 Klang-Charaktere: `Sauber`, `Analog-BBD` ([`BbdStufe`]), `Tape` ([`TapeStufe`]) — blind
//!   deutlich unterscheidbar, im Leerlauf exakt `0,0`.
//!
//! ## Echtzeit-Vertrag
//! Reserviert Speicher ausschließlich in [`Chorus::neu`]; [`Geraet::prozess`] ist streng
//! allokationsfrei (`assert_no_alloc`), 64-Bit-intern, blockgrößen-invariant (inkl. Blockgröße 1),
//! denormalgeschützt und selbstheilend gegen `NaN`/`Inf`.
use crate::bausteine::denormal;
use crate::bausteine::glaettung::{Einpol, db_zu_faktor};
use crate::zeit_kern::verzoegerung::bereinigen;
use crate::zeit_kern::{
    BbdStufe, EinpolTiefpass, EnsembleLfo, FeedbackLimiter, LfoWelle, MehrphasenLfo, TapeStufe,
    TptSvf, Verzoegerung,
};
use crate::{Anzeige, AtomF32, Geraet};
use osynth_modell::chorus::{ChorusCharakter, ChorusEinstellung, ChorusModus, chorus_param};
use std::sync::atomic::{AtomicBool, Ordering};

/// Anzeige-Daten von OSYNTH Chorus für die Oberfläche (Audio-Thread schreibt, UI liest lockfrei).
pub struct ChorusAnzeige {
    /// Wet-Signalspitze links/rechts seit dem letzten Lesen (`tauschen(0.0)`)
    pub wet_spitze: [AtomF32; 2],
    /// Aktuelle LFO-/Stimmen-Positionen in `[-1, 1]` für das Live-OLED
    pub lfo_pos: [AtomF32; 4],
    /// Aktuelle Stereo-Phasenkorrelation am Ausgang (`-1..+1`)
    pub korrelation: AtomF32,
    /// Läuft gerade hörbares Signal (für 0-Hz-Idle)
    pub aktiv: AtomicBool,
}

impl ChorusAnzeige {
    pub fn neu() -> Self {
        ChorusAnzeige {
            wet_spitze: [AtomF32::neu(0.0), AtomF32::neu(0.0)],
            lfo_pos: [AtomF32::neu(0.0), AtomF32::neu(0.5), AtomF32::neu(-0.5), AtomF32::neu(0.0)],
            korrelation: AtomF32::neu(1.0),
            aktiv: AtomicBool::new(false),
        }
    }
}

/// Maximale Delay-Pufferdauer in Sekunden (genügend Reserve für 35 ms + Modulation + Ensemble-Staffelung).
const MAX_VERZ_S: f64 = 0.085;

/// Das DSP-Gerät OSYNTH Chorus (`OSY-139`).
pub struct Chorus {
    sr: f64,
    einstellung: ChorusEinstellung,
    bpm: f64,
    // Zwei vorab gepagete Ringpuffer (L/R) für alle Modi
    verz: [Verzoegerung; 2],
    fb_zustand: [f64; 2],
    // Modulations-Oszillatoren
    lfo: MehrphasenLfo,
    ens_lfo: EnsembleLfo,
    // Geglättete Parameter
    g_dry: Einpol,
    g_wet: Einpol,
    g_tiefe: Einpol,
    g_verz_ms: Einpol,
    g_phase: Einpol,
    g_feedback: Einpol,
    g_ausgang: Einpol,
    // Filter & Charakterstufen
    wet_hp: [TptSvf; 2],
    juno_lp: [EinpolTiefpass; 2],
    bbd: BbdStufe,
    tape: TapeStufe,
    fb_lim: FeedbackLimiter,
    // Korrelations-Glättung für Telemetrie
    korr_xy: f64,
    korr_xx: f64,
    korr_yy: f64,
    korr_a: f64,
    sample_zaehler: u64,
    koeff_schmutzig: bool,
    hat_signal: bool,
    stille_proben: u32,
}

impl Chorus {
    pub fn neu(abtastrate: f64, _max_block: usize) -> Self {
        let sr = abtastrate.max(8000.0);
        let e = ChorusEinstellung::default();
        let max_s = (MAX_VERZ_S * sr).ceil() as usize;
        let mut c = Chorus {
            sr,
            einstellung: e.clone(),
            bpm: 120.0,
            verz: [Verzoegerung::neu(max_s), Verzoegerung::neu(max_s)],
            fb_zustand: [0.0; 2],
            lfo: MehrphasenLfo::neu(0.0),
            ens_lfo: EnsembleLfo::neu(0.0),
            g_dry: Einpol::neu(1.0, 0.015, sr, 1e-5),
            g_wet: Einpol::neu(0.0, 0.015, sr, 1e-5),
            g_tiefe: Einpol::neu(e.tiefe, 0.020, sr, 1e-5),
            g_verz_ms: Einpol::neu(e.verzoegerung_ms, 0.025, sr, 1e-4),
            g_phase: Einpol::neu(e.stereo_phase_grad / 360.0, 0.020, sr, 1e-5),
            g_feedback: Einpol::neu(e.feedback, 0.015, sr, 1e-5),
            g_ausgang: Einpol::neu(db_zu_faktor(e.ausgang_db), 0.015, sr, 1e-5),
            wet_hp: [TptSvf::neu(e.hochpass_hz, 0.707, sr), TptSvf::neu(e.hochpass_hz, 0.707, sr)],
            juno_lp: [EinpolTiefpass::neu(8200.0, sr), EinpolTiefpass::neu(8200.0, sr)],
            bbd: BbdStufe::neu(sr),
            tape: TapeStufe::neu(sr),
            fb_lim: FeedbackLimiter::neu(sr, 0.92),
            korr_xy: 0.0,
            korr_xx: 0.0,
            korr_yy: 0.0,
            korr_a: 1.0 - (-1.0 / (0.080 * sr)).exp(),
            sample_zaehler: 0,
            koeff_schmutzig: true,
            hat_signal: false,
            stille_proben: 0,
        };
        c.ziele_aktualisieren();
        c.einrasten();
        c
    }

    fn effektive_rate_hz(&self) -> f64 {
        if self.einstellung.sync {
            self.einstellung.rate_note.hz_bei_bpm(self.bpm)
        } else {
            self.einstellung.rate_hz.clamp(0.05, 10.0)
        }
    }

    fn ziele_aktualisieren(&mut self) {
        let e = &self.einstellung;
        let m = e.mix.clamp(0.0, 1.0);
        // Gleichleistungsmischung (bei 50 % exakt 0,707 / 0,707)
        self.g_dry.ziel((1.0 - m).sqrt());
        self.g_wet.ziel(m.sqrt());
        self.g_tiefe.ziel(e.tiefe.clamp(0.0, 1.0));
        self.g_verz_ms.ziel(e.verzoegerung_ms.clamp(2.0, 35.0));
        self.g_phase.ziel(e.stereo_phase_grad.clamp(0.0, 180.0) / 360.0);
        self.g_feedback.ziel(e.feedback.clamp(0.0, 0.80));
        self.g_ausgang.ziel(db_zu_faktor(e.ausgang_db));
        self.koeff_schmutzig = true;
    }

    fn koeffizienten_anwenden(&mut self) {
        let hp = self.einstellung.hochpass_hz.clamp(20.0, 600.0);
        self.wet_hp[0].setzen(hp, 0.707, self.sr);
        self.wet_hp[1].setzen(hp, 0.707, self.sr);
        self.koeff_schmutzig = false;
    }

    #[inline]
    fn rampe_ruht(&self) -> bool {
        !self.g_dry.laeuft()
            && !self.g_wet.laeuft()
            && !self.g_tiefe.laeuft()
            && !self.g_verz_ms.laeuft()
            && !self.g_phase.laeuft()
            && !self.g_feedback.laeuft()
            && !self.g_ausgang.laeuft()
    }

    #[inline]
    fn stille_vorruecken(&mut self, anzahl: usize, rate_hz: f64) {
        if anzahl == 0 {
            return;
        }
        self.sample_zaehler = self.sample_zaehler.wrapping_add(anzahl as u64);
        self.lfo.weiter_n(rate_hz, self.sr, anzahl);
        let fast_ens_hz = (rate_hz * 8.5).clamp(4.8, 6.8);
        self.ens_lfo.weiter_n(rate_hz, fast_ens_hz, self.sr, anzahl);
        if self.einstellung.charakter == ChorusCharakter::Tape {
            self.tape.vorruecken_stille(anzahl);
        }
        self.verz[0].stille_vorruecken(anzahl);
        self.verz[1].stille_vorruecken(anzahl);
    }

    #[inline]
    fn stille_lfo_anzeige(&self) -> [f32; 4] {
        let phase_off = self.g_phase.wert();
        let mut out = [0.0f32; 4];
        match self.einstellung.modus {
            ChorusModus::Klassisch => {
                let ml = self.lfo.wert(LfoWelle::Sinus, 0.0);
                let mr = self.lfo.wert(LfoWelle::Sinus, phase_off);
                letzl(&mut out, [ml, mr, 0.0, 0.0]);
            }
            ChorusModus::Ensemble => {
                let vl = self.ens_lfo.werte(0.24, 0.0);
                let vr = self.ens_lfo.werte(0.24, phase_off);
                letzl(&mut out, [vl[0], vl[1], vl[2], vr[0]]);
            }
            ChorusModus::Dimension => {
                let m0 = self.lfo.wert(LfoWelle::Dreieck, 0.0);
                let m1 = self.lfo.wert(LfoWelle::Dreieck, 0.5);
                let m2 = self.lfo.wert(LfoWelle::Dreieck, 0.25 + phase_off * 0.5);
                let m3 = self.lfo.wert(LfoWelle::Dreieck, 0.75 + phase_off * 0.5);
                letzl(&mut out, [m0, m1, m2, m3]);
            }
            ChorusModus::JunoBbd => {
                let ml = self.lfo.wert(LfoWelle::Dreieck, 0.0);
                let mr = self.lfo.wert(LfoWelle::Dreieck, phase_off.max(0.25));
                letzl(&mut out, [ml, mr, -ml, -mr]);
            }
        }
        out
    }
}

impl Geraet for Chorus {
    fn parameter(&mut self, id: u32, wert: f64) {
        let Some(b) = chorus_param::bereich(id) else { return };
        let w = b.begrenzen(wert);
        self.einstellung.setzen(id, w);
        self.ziele_aktualisieren();
    }

    fn einrasten(&mut self) {
        self.g_dry.einrasten();
        self.g_wet.einrasten();
        self.g_tiefe.einrasten();
        self.g_verz_ms.einrasten();
        self.g_phase.einrasten();
        self.g_feedback.einrasten();
        self.g_ausgang.einrasten();
        self.koeffizienten_anwenden();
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
        let max_d_s = (self.verz[0].max_samples().saturating_sub(4)) as f64;
        let modus = self.einstellung.modus;
        let charakter = self.einstellung.charakter;
        let hp_aktiv = self.einstellung.hochpass_hz > 20.5;

        let mut wet_max_l = 0.0f32;
        let mut wet_max_r = 0.0f32;
        let mut letzte_lfo = [0.0f32; 4];

        let mut start = 0usize;
        if !self.hat_signal && self.rampe_ruht() {
            if self.koeff_schmutzig {
                self.koeffizienten_anwenden();
            }
            while start < n && l[start] == 0.0 && r[start] == 0.0 {
                start += 1;
            }
            if start > 0 {
                self.stille_vorruecken(start, rate_hz);
            }
            if start == n {
                let lfo_a = self.stille_lfo_anzeige();
                let az = &anzeige.chorus;
                for k in 0..4 {
                    az.lfo_pos[k].setzen(lfo_a[k]);
                }
                az.korrelation.setzen(1.0);
                az.aktiv.store(false, Ordering::Relaxed);
                return;
            }
            self.hat_signal = true;
            self.stille_proben = 0;
        }
        self.verz[0].markieren_unrein();
        self.verz[1].markieren_unrein();

        let stille_schwelle = (MAX_VERZ_S * self.sr).ceil() as u32 + 64;
        let mut i = start;
        while i < n {
            if self.koeff_schmutzig {
                self.koeffizienten_anwenden();
            }
            self.sample_zaehler = self.sample_zaehler.wrapping_add(1);

            let roh_l = l[i];
            let roh_r = r[i];
            let in_l = bereinigen(roh_l as f64);
            let in_r = bereinigen(roh_r as f64);

            let dry_g = self.g_dry.weiter();
            let wet_g = self.g_wet.weiter();
            let tiefe = self.g_tiefe.weiter();
            let basis_ms = self.g_verz_ms.weiter();
            let phase_off = self.g_phase.weiter();
            let fb_g = self.g_feedback.weiter();
            let out_g = self.g_ausgang.weiter();

            // Modulatoren weiterschalten
            self.lfo.weiter(rate_hz, self.sr);
            let fast_ens_hz = (rate_hz * 8.5).clamp(4.8, 6.8);
            self.ens_lfo.weiter(rate_hz, fast_ens_hz, self.sr);

            // Subtiler organischer Tape-Wow/Flutter-Versatz bei Tape-Charakter
            let (wow_l, wow_r) = if charakter == ChorusCharakter::Tape {
                self.tape.wow_flutter_ms(0.22 + 0.35 * tiefe)
            } else {
                (0.0, 0.0)
            };

            // Eingang + stabilisiertes Feedback in die Delay-Lines schreiben
            self.verz[0].schreiben(in_l + self.fb_zustand[0]);
            self.verz[1].schreiben(in_r + self.fb_zustand[1]);

            let (mut wl, mut wr) = match modus {
                ChorusModus::Klassisch => {
                    let hub_ms = tiefe * (basis_ms * 0.42).clamp(1.2, 7.5);
                    let ml = self.lfo.wert(LfoWelle::Sinus, 0.0);
                    let mr = self.lfo.wert(LfoWelle::Sinus, phase_off);
                    let dl = ((basis_ms + ml * hub_ms + wow_l) * ms_zu_s + 1.0).clamp(2.0, max_d_s);
                    let dr = ((basis_ms + mr * hub_ms + wow_r) * ms_zu_s + 1.0).clamp(2.0, max_d_s);
                    letzl(&mut letzte_lfo, [ml, mr, 0.0, 0.0]);
                    (self.verz[0].lesen_hermite(dl), self.verz[1].lesen_hermite(dr))
                }
                ChorusModus::Ensemble => {
                    // 3-Phasen-Solina-Ensemble (0° / 120° / 240°): 3 Stimmen pro Seite, breit verteilt
                    let hub_ms = tiefe * (basis_ms * 0.36).clamp(1.4, 6.2);
                    let vl = self.ens_lfo.werte(0.24, 0.0);
                    let vr = self.ens_lfo.werte(0.24, phase_off);
                    let mut tl = [0.0; 3];
                    let mut tr = [0.0; 3];
                    const SKALEN: [f64; 3] = [0.76, 1.00, 1.26];
                    for k in 0..3 {
                        let dl = ((basis_ms * SKALEN[k] + vl[k] * hub_ms + wow_l) * ms_zu_s).clamp(2.0, max_d_s);
                        let dr = ((basis_ms * SKALEN[k] + vr[k] * hub_ms + wow_r) * ms_zu_s).clamp(2.0, max_d_s);
                        tl[k] = self.verz[0].lesen_hermite(dl);
                        tr[k] = self.verz[1].lesen_hermite(dr);
                    }
                    letzl(&mut letzte_lfo, [vl[0], vl[1], vl[2], vr[0]]);
                    // Dreistimmen-Chor mit musikalischem L-C-R-Panorama (ausgeglichene Leistung)
                    let el = 0.48 * tl[0] + 0.36 * tl[1] + 0.24 * tr[2];
                    let er = 0.48 * tr[2] + 0.36 * tr[1] + 0.24 * tl[0];
                    (el, er)
                }
                ChorusModus::Dimension => {
                    // 4-Stufen-Dimension-D-Geist: 4 Dreieck-Modulatoren in gegenphasigen Paaren;
                    // der zusätzliche Seiten-Anteil löscht sich bei Mono-Summe exakt aus (phasensicher!).
                    let hub_ms = tiefe * (basis_ms * 0.28).clamp(0.9, 4.4);
                    let m0 = self.lfo.wert(LfoWelle::Dreieck, 0.0);
                    let m1 = self.lfo.wert(LfoWelle::Dreieck, 0.5);
                    let m2 = self.lfo.wert(LfoWelle::Dreieck, 0.25 + phase_off * 0.5);
                    let m3 = self.lfo.wert(LfoWelle::Dreieck, 0.75 + phase_off * 0.5);
                    let d0 = ((basis_ms * 0.80 + m0 * hub_ms + wow_l) * ms_zu_s).clamp(2.0, max_d_s);
                    let d1 = ((basis_ms * 1.18 + m1 * hub_ms + wow_r) * ms_zu_s).clamp(2.0, max_d_s);
                    let d2 = ((basis_ms * 0.94 + m2 * hub_ms + wow_l) * ms_zu_s).clamp(2.0, max_d_s);
                    let d3 = ((basis_ms * 1.08 + m3 * hub_ms + wow_r) * ms_zu_s).clamp(2.0, max_d_s);
                    let tap_l0 = self.verz[0].lesen_hermite(d0);
                    let tap_l1 = self.verz[0].lesen_hermite(d1);
                    let tap_r2 = self.verz[1].lesen_hermite(d2);
                    let tap_r3 = self.verz[1].lesen_hermite(d3);
                    letzl(&mut letzte_lfo, [m0, m1, m2, m3]);
                    // Kern (mono-stabil) + anti-phasige Breite (verschwindet sauber in Mono)
                    let kern_l = 0.56 * tap_l0 + 0.44 * tap_r2;
                    let kern_r = 0.56 * tap_r3 + 0.44 * tap_l1;
                    let seite = 0.30 * (tap_l1 - tap_r2);
                    (kern_l + seite, kern_r - seite)
                }
                ChorusModus::JunoBbd => {
                    // Roland Juno-60/106 BBD-Topologie: zwei gegenläufige Dreieck-Eimerketten mit
                    // charakteristischem kurzem BBD-Hub und sanftem Takt-Tiefpass
                    let bbd_basis = (basis_ms * 0.62).clamp(2.4, 22.0);
                    let hub_ms = tiefe * (bbd_basis * 0.46).clamp(1.2, 4.8);
                    let ml = self.lfo.wert(LfoWelle::Dreieck, 0.0);
                    let mr = self.lfo.wert(LfoWelle::Dreieck, phase_off.max(0.25));
                    let dl = ((bbd_basis + ml * hub_ms + wow_l) * ms_zu_s).clamp(2.0, max_d_s);
                    let dr = ((bbd_basis + mr * hub_ms + wow_r) * ms_zu_s).clamp(2.0, max_d_s);
                    letzl(&mut letzte_lfo, [ml, mr, -ml, -mr]);
                    let tl = self.juno_lp[0].schritt(self.verz[0].lesen_hermite(dl));
                    let tr = self.juno_lp[1].schritt(self.verz[1].lesen_hermite(dr));
                    // Klassische gekreuzte Stereo-Panning-Stufe der Juno-BBD-Platine
                    (0.84 * tl + 0.28 * tr, 0.84 * tr + 0.28 * tl)
                }
            };

            // Hochpass auf dem Effektsignal: hält Subbass & Kick trocken und zentriert
            if hp_aktiv {
                wl = self.wet_hp[0].hochpass(wl);
                wr = self.wet_hp[1].hochpass(wr);
            }

            // Charakterstufe (im Leerlauf strikt 0,0!)
            let (cl, cr) = match charakter {
                ChorusCharakter::Sauber => (wl, wr),
                ChorusCharakter::AnalogBbd => self.bbd.schritt(wl, wr),
                ChorusCharakter::Tape => self.tape.schritt(wl, wr, 0.65 + 0.35 * fb_g),
            };

            // Stabilisiertes Feedback zurück in die Delay-Lines
            let fb_skala = fb_g * 0.85;
            let (fl, fr) = self.fb_lim.schritt(cl * fb_skala, cr * fb_skala);
            self.fb_zustand = [fl, fr];

            wet_max_l = wet_max_l.max((cl * wet_g).abs() as f32);
            wet_max_r = wet_max_r.max((cr * wet_g).abs() as f32);

            let yl = bereinigen((in_l * dry_g + cl * wet_g) * out_g);
            let yr = bereinigen((in_r * dry_g + cr * wet_g) * out_g);

            // Laufende Stereo-Korrelation für die UI-Anzeige
            self.korr_xy = bereinigen(self.korr_xy + self.korr_a * (yl * yr - self.korr_xy));
            self.korr_xx = bereinigen(self.korr_xx + self.korr_a * (yl * yl - self.korr_xx));
            self.korr_yy = bereinigen(self.korr_yy + self.korr_a * (yr * yr - self.korr_yy));

            let out_l = yl as f32;
            let out_r = yr as f32;
            l[i] = out_l;
            r[i] = out_r;

            if roh_l == 0.0
                && roh_r == 0.0
                && out_l == 0.0
                && out_r == 0.0
                && fl.abs() < 1e-18
                && fr.abs() < 1e-18
            {
                self.stille_proben = self.stille_proben.saturating_add(1);
                if self.stille_proben >= stille_schwelle
                    && self.rampe_ruht()
                    && self.wet_hp[0].still()
                    && self.wet_hp[1].still()
                    && self.juno_lp[0].still()
                    && self.juno_lp[1].still()
                    && self.bbd.still()
                    && self.tape.still()
                    && self.fb_lim.still()
                    && self.korr_xx < 1e-18
                    && self.korr_yy < 1e-18
                {
                    self.fb_zustand = [0.0; 2];
                    self.wet_hp[0].zuruecksetzen();
                    self.wet_hp[1].zuruecksetzen();
                    self.juno_lp[0].zuruecksetzen();
                    self.juno_lp[1].zuruecksetzen();
                    self.bbd.zuruecksetzen();
                    self.tape.filter_leeren();
                    self.fb_lim.zuruecksetzen();
                    self.korr_xy = 0.0;
                    self.korr_xx = 0.0;
                    self.korr_yy = 0.0;
                    self.hat_signal = false;
                    self.stille_proben = 0;
                    let mut j = i + 1;
                    while j < n && l[j] == 0.0 && r[j] == 0.0 {
                        j += 1;
                    }
                    let uebersprungen = j - (i + 1);
                    if uebersprungen > 0 {
                        self.stille_vorruecken(uebersprungen, rate_hz);
                        letzte_lfo = self.stille_lfo_anzeige();
                    }
                    if j == n {
                        break;
                    }
                    self.hat_signal = true;
                    self.verz[0].markieren_unrein();
                    self.verz[1].markieren_unrein();
                    i = j;
                    continue;
                }
            } else {
                self.stille_proben = 0;
            }
            i += 1;
        }

        let az = &anzeige.chorus;
        az.wet_spitze[0].anheben(wet_max_l);
        az.wet_spitze[1].anheben(wet_max_r);
        for k in 0..4 {
            az.lfo_pos[k].setzen(letzte_lfo[k]);
        }
        let denom = (self.korr_xx * self.korr_yy).sqrt();
        let korr = if denom > 1e-12 { (self.korr_xy / denom).clamp(-1.0, 1.0) as f32 } else { 1.0 };
        az.korrelation.setzen(korr);
        az.aktiv.store(wet_max_l > 1e-4 || wet_max_r > 1e-4, Ordering::Relaxed);
    }

    fn zuruecksetzen(&mut self) {
        self.verz[0].zuruecksetzen();
        self.verz[1].zuruecksetzen();
        self.fb_zustand = [0.0; 2];
        self.lfo.zuruecksetzen(0.0);
        self.ens_lfo.zuruecksetzen(0.0);
        self.wet_hp[0].zuruecksetzen();
        self.wet_hp[1].zuruecksetzen();
        self.juno_lp[0].zuruecksetzen();
        self.juno_lp[1].zuruecksetzen();
        self.bbd.zuruecksetzen();
        self.tape.zuruecksetzen();
        self.fb_lim.zuruecksetzen();
        self.korr_xy = 0.0;
        self.korr_xx = 0.0;
        self.korr_yy = 0.0;
        self.sample_zaehler = 0;
        self.koeff_schmutzig = true;
        self.hat_signal = false;
        self.stille_proben = 0;
    }
}

#[inline]
fn letzl(ziel: &mut [f32; 4], src: [f64; 4]) {
    ziel[0] = src[0] as f32;
    ziel[1] = src[1] as f32;
    ziel[2] = src[2] as f32;
    ziel[3] = src[3] as f32;
}
