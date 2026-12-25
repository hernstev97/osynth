//! OSYNTH Phaser (`OSY-139`): 2/4/6/8/12-Stufen-Allpass- & Endlos-Barberpole-Phaser auf Basis
//! von [`crate::zeit_kern`].
//!
//! * Modi: `2`, `4`, `6`, `8`, `12` Allpass-Stufen 1. Ordnung ([`AllpassBiquad1`] → exakt 1, 2, 3,
//!   4 bzw. 6 scharfe Phasenkerben) sowie `Barberpole ↑` / `Barberpole ↓` ([`BarberpoleKette`] auf
//!   6 kaskadierten TPT-SVF-Allpässen 2. Ordnung ohne Umkehrpunkt).
//! * 3 Klang-Charaktere: `Sauber`, `Analog-FET` ([`FetStufe`]), `Opto-Warm` ([`OptoStufe`] +
//!   organische Photozellen-LFO-Asymmetrie) — im Leerlauf exakt `0,0`.
//! * Bipolares Feedback (`−95 % … +95 %`), stabil selbstbegrenzt durch [`FeedbackLimiter`].
//!
//! ## Echtzeit-Vertrag
//! Reserviert keinerlei Heap-Speicher im Audio-Thread (`assert_no_alloc`), 64-Bit-intern,
//! blockgrößen-invariant (inkl. Blockgröße 1), denormalgeschützt und selbstheilend gegen `NaN`/`Inf`.
use crate::bausteine::denormal;
use crate::bausteine::glaettung::{Einpol, db_zu_faktor, exp2_schnell};
use crate::zeit_kern::verzoegerung::bereinigen;
use crate::zeit_kern::{
    AllpassBiquad1, BarberpoleKette, FeedbackLimiter, FetStufe, LfoWelle, MehrphasenLfo, OptoStufe,
};
use crate::{Anzeige, AtomF32, Geraet};
use osynth_modell::phaser::{PhaserCharakter, PhaserEinstellung, PhaserModus, phaser_param};
use std::sync::atomic::{AtomicBool, Ordering};

/// Anzeige-Daten von OSYNTH Phaser für die Oberfläche (Audio-Thread schreibt, UI liest lockfrei).
pub struct PhaserAnzeige {
    /// Wet-Signalspitze links/rechts seit dem letzten Lesen (`tauschen(0.0)`)
    pub wet_spitze: [AtomF32; 2],
    /// Aktuelle LFO-Position L/R (`[-1, 1]` bei Stufen, `[0, 1)` Umlaufphase bei Barberpole)
    pub lfo_pos: [AtomF32; 2],
    /// Aktuelle ausgelenkte Mittenfrequenz L/R in Hz
    pub mitte_hz: [AtomF32; 2],
    /// Läuft gerade hörbares Signal (für 0-Hz-Idle)
    pub aktiv: AtomicBool,
}

impl PhaserAnzeige {
    pub fn neu() -> Self {
        PhaserAnzeige {
            wet_spitze: [AtomF32::neu(0.0), AtomF32::neu(0.0)],
            lfo_pos: [AtomF32::neu(0.0), AtomF32::neu(0.5)],
            mitte_hz: [AtomF32::neu(900.0), AtomF32::neu(900.0)],
            aktiv: AtomicBool::new(false),
        }
    }
}

/// Höchstzahl an 1.-Ordnung-Allpass-Stufen je Kanal (zero-alloc Festarray).
const MAX_STUFEN: usize = 12;
/// Blockgrößen-invarianter Sample-Takt für Allpass-Koeffizienten-Updates.
const KOEFF_TAKT: u64 = 16;

/// Das DSP-Gerät OSYNTH Phaser (`OSY-139`).
pub struct Phaser {
    sr: f64,
    einstellung: PhaserEinstellung,
    bpm: f64,
    // 12 kaskadierte 1.-Ordnung-Allpässe je Kanal + 2 Barberpole-Endlosketten
    stufen: [[AllpassBiquad1; MAX_STUFEN]; 2],
    barberpole: [BarberpoleKette; 2],
    fb_zustand: [f64; 2],
    // Modulations-Oszillatoren (Standard-LFO + unbegrenzte Barberpole-Umlaufphase)
    lfo: MehrphasenLfo,
    barber_phase: f64,
    // Geglättete Parameter
    g_dry: Einpol,
    g_wet: Einpol,
    g_freq: Einpol,
    g_spreizung: Einpol,
    g_tiefe: Einpol,
    g_feedback: Einpol,
    g_phase: Einpol,
    g_ausgang: Einpol,
    // Klang-Charaktere & Feedback-Schutz
    fet: FetStufe,
    opto: OptoStufe,
    fb_lim: FeedbackLimiter,
    // Aktuelle Koeffizienten-Zwischenwerte für Anzeige
    akt_mitte_hz: [f64; 2],
    akt_lfo: [f64; 2],
    sample_zaehler: u64,
    koeff_schmutzig: bool,
    hat_signal: bool,
    stille_proben: u32,
}

impl Phaser {
    pub fn neu(abtastrate: f64, _max_block: usize) -> Self {
        let sr = abtastrate.max(8000.0);
        let e = PhaserEinstellung::default();
        let mut p = Phaser {
            sr,
            einstellung: e.clone(),
            bpm: 120.0,
            stufen: [[AllpassBiquad1::neu(0.0); MAX_STUFEN]; 2],
            barberpole: [BarberpoleKette::neu(sr), BarberpoleKette::neu(sr)],
            fb_zustand: [0.0; 2],
            lfo: MehrphasenLfo::neu(0.0),
            barber_phase: 0.0,
            g_dry: Einpol::neu(1.0, 0.015, sr, 1e-5),
            g_wet: Einpol::neu(0.0, 0.015, sr, 1e-5),
            g_freq: Einpol::neu(e.frequenz_hz, 0.020, sr, 1e-3),
            g_spreizung: Einpol::neu(e.spreizung, 0.020, sr, 1e-5),
            g_tiefe: Einpol::neu(e.tiefe, 0.020, sr, 1e-5),
            g_feedback: Einpol::neu(e.feedback, 0.015, sr, 1e-5),
            g_phase: Einpol::neu(e.stereo_phase_grad / 360.0, 0.020, sr, 1e-5),
            g_ausgang: Einpol::neu(db_zu_faktor(e.ausgang_db), 0.015, sr, 1e-5),
            fet: FetStufe::neu(sr),
            opto: OptoStufe::neu(sr),
            fb_lim: FeedbackLimiter::neu(sr, 0.92),
            akt_mitte_hz: [e.frequenz_hz; 2],
            akt_lfo: [0.0; 2],
            sample_zaehler: 0,
            koeff_schmutzig: true,
            hat_signal: false,
            stille_proben: 0,
        };
        p.ziele_aktualisieren();
        p.einrasten();
        p
    }

    fn effektive_rate_hz(&self) -> f64 {
        if self.einstellung.sync {
            self.einstellung.rate_note.hz_bei_bpm(self.bpm)
        } else {
            self.einstellung.rate_hz.clamp(0.03, 10.0)
        }
    }

    fn ziele_aktualisieren(&mut self) {
        let e = &self.einstellung;
        let m = e.mix.clamp(0.0, 1.0);
        // Gleichleistungsmischung: bei 50 % sind dry_g und wet_g exakt 0,7071 -> volle Kerbentiefe!
        self.g_dry.ziel((1.0 - m).sqrt());
        self.g_wet.ziel(m.sqrt());
        self.g_freq.ziel(e.frequenz_hz.clamp(80.0, 6000.0));
        self.g_spreizung.ziel(e.spreizung.clamp(0.0, 1.0));
        self.g_tiefe.ziel(e.tiefe.clamp(0.0, 1.0));
        self.g_feedback.ziel(e.feedback.clamp(-0.95, 0.95));
        self.g_phase.ziel(e.stereo_phase_grad.clamp(0.0, 180.0) / 360.0);
        self.g_ausgang.ziel(db_zu_faktor(e.ausgang_db));
        self.koeff_schmutzig = true;
    }

    /// Aktualisiert die Allpass-Stufen bzw. Barberpole-Ketten für beide Kanäle.
    fn koeffizienten_anwenden(&mut self, freq_hz: f64, spreizung: f64, tiefe: f64, phase_off: f64) {
        let modus = self.einstellung.modus;
        let opto_asym = self.einstellung.charakter == PhaserCharakter::OptoWarm;

        if modus.ist_barberpole() {
            let guete = 0.72 + spreizung * 2.4;
            let ph_l = self.barber_phase;
            let ph_r = self.barber_phase + phase_off;
            self.barberpole[0].aktualisieren(ph_l, freq_hz, guete, tiefe);
            self.barberpole[1].aktualisieren(ph_r, freq_hz, guete, tiefe);
            self.akt_lfo = [ph_l.rem_euclid(1.0), ph_r.rem_euclid(1.0)];
            self.akt_mitte_hz = [freq_hz, freq_hz];
        } else {
            let anzahl = modus.stufen().unwrap_or(4);
            for ch in 0..2 {
                let off = if ch == 0 { 0.0 } else { phase_off };
                let mut u = self.lfo.wert(LfoWelle::Sinus, off);
                if opto_asym {
                    // Photozellen-Asymmetrie (Univibe-Throb): weich bauchig, C∞-stetig
                    u = (u + 0.22 * u * u - 0.11).clamp(-1.0, 1.0);
                }
                self.akt_lfo[ch] = u;
                // Modulationshub bis ±2,2 Oktaven um die Mittenfrequenz (`exp` statt `powf`)
                let f_mitte = (freq_hz * (u * tiefe * 2.2 * std::f64::consts::LN_2).exp()).clamp(35.0, self.sr * 0.40);
                self.akt_mitte_hz[ch] = f_mitte;

                let spanne_okt = spreizung * 2.4;
                if anzahl > 1 {
                    let mut fk = f_mitte * (-0.5 * spanne_okt * std::f64::consts::LN_2).exp();
                    let schritt = (spanne_okt * std::f64::consts::LN_2 / (anzahl - 1) as f64).exp();
                    for k in 0..anzahl {
                        self.stufen[ch][k].setzen_freq(fk.clamp(30.0, self.sr * 0.42), self.sr);
                        fk *= schritt;
                    }
                } else {
                    self.stufen[ch][0].setzen_freq(f_mitte.clamp(30.0, self.sr * 0.42), self.sr);
                }
            }
        }
        self.koeff_schmutzig = false;
    }

    #[inline]
    fn rampe_ruht(&self) -> bool {
        !self.g_dry.laeuft()
            && !self.g_wet.laeuft()
            && !self.g_freq.laeuft()
            && !self.g_spreizung.laeuft()
            && !self.g_tiefe.laeuft()
            && !self.g_feedback.laeuft()
            && !self.g_phase.laeuft()
            && !self.g_ausgang.laeuft()
    }

    #[inline]
    fn stille_vorruecken(&mut self, anzahl: usize, rate_hz: f64, barber_schritt: f64) {
        if anzahl == 0 {
            return;
        }
        self.sample_zaehler = self.sample_zaehler.wrapping_add(anzahl as u64);
        self.lfo.weiter_n(rate_hz, self.sr, anzahl);
        if barber_schritt != 0.0 {
            self.barber_phase += barber_schritt * anzahl as f64;
        }
        self.koeff_schmutzig = true;
    }

    #[inline]
    fn stille_anzeige_aktualisieren(&mut self) {
        let freq_hz = self.g_freq.wert();
        let tiefe = self.g_tiefe.wert();
        let phase_off = self.g_phase.wert();
        if self.einstellung.modus.ist_barberpole() {
            self.akt_lfo = [
                self.barber_phase.rem_euclid(1.0),
                (self.barber_phase + phase_off).rem_euclid(1.0),
            ];
            self.akt_mitte_hz = [freq_hz, freq_hz];
        } else {
            let opto_asym = self.einstellung.charakter == PhaserCharakter::OptoWarm;
            for ch in 0..2 {
                let off = if ch == 0 { 0.0 } else { phase_off };
                let mut u = self.lfo.wert(LfoWelle::Sinus, off);
                if opto_asym {
                    u = (u + 0.22 * u * u - 0.11).clamp(-1.0, 1.0);
                }
                self.akt_lfo[ch] = u;
                self.akt_mitte_hz[ch] =
                    (freq_hz * exp2_schnell(u * tiefe * 2.2)).clamp(35.0, self.sr * 0.40);
            }
        }
    }
}

impl Geraet for Phaser {
    fn parameter(&mut self, id: u32, wert: f64) {
        if !wert.is_finite() {
            return;
        }
        let Some(b) = phaser_param::bereich(id) else { return };
        let w = b.begrenzen(wert);
        self.einstellung.setzen(id, w);
        self.ziele_aktualisieren();
    }

    fn einrasten(&mut self) {
        self.g_dry.einrasten();
        self.g_wet.einrasten();
        self.g_freq.einrasten();
        self.g_spreizung.einrasten();
        self.g_tiefe.einrasten();
        self.g_feedback.einrasten();
        self.g_phase.einrasten();
        self.g_ausgang.einrasten();
        let f = self.g_freq.wert();
        let sp = self.g_spreizung.wert();
        let t = self.g_tiefe.wert();
        let ph = self.g_phase.wert();
        self.koeffizienten_anwenden(f, sp, t, ph);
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
        let modus = self.einstellung.modus;
        let charakter = self.einstellung.charakter;
        let barber_schritt = match modus {
            PhaserModus::BarberpoleAuf => rate_hz * 0.25 / self.sr,
            PhaserModus::BarberpoleAb => -rate_hz * 0.25 / self.sr,
            _ => 0.0,
        };
        let stufen_anz = modus.stufen().unwrap_or(4);

        let mut wet_max_l = 0.0f32;
        let mut wet_max_r = 0.0f32;

        let mut start = 0usize;
        if !self.hat_signal && self.rampe_ruht() {
            while start < n && l[start] == 0.0 && r[start] == 0.0 {
                start += 1;
            }
            if start > 0 {
                self.stille_vorruecken(start, rate_hz, barber_schritt);
            }
            if start == n {
                self.stille_anzeige_aktualisieren();
                let az = &anzeige.phaser;
                az.lfo_pos[0].setzen(self.akt_lfo[0] as f32);
                az.lfo_pos[1].setzen(self.akt_lfo[1] as f32);
                az.mitte_hz[0].setzen(self.akt_mitte_hz[0] as f32);
                az.mitte_hz[1].setzen(self.akt_mitte_hz[1] as f32);
                az.aktiv.store(false, Ordering::Relaxed);
                return;
            }
            self.hat_signal = true;
            self.stille_proben = 0;
        }

        let stille_schwelle = (0.040 * self.sr).ceil() as u32;
        let mut i = start;
        while i < n {
            let roh_l = l[i];
            let roh_r = r[i];
            let in_l = bereinigen(roh_l as f64);
            let in_r = bereinigen(roh_r as f64);

            let dry_g = self.g_dry.weiter();
            let wet_g = self.g_wet.weiter();
            let freq_hz = self.g_freq.weiter();
            let spreizung = self.g_spreizung.weiter();
            let tiefe = self.g_tiefe.weiter();
            let fb_g = self.g_feedback.weiter();
            let phase_off = self.g_phase.weiter();
            let out_g = self.g_ausgang.weiter();

            if self.koeff_schmutzig || (self.sample_zaehler & (KOEFF_TAKT - 1)) == 0 {
                self.koeffizienten_anwenden(freq_hz, spreizung, tiefe, phase_off);
            }
            self.sample_zaehler = self.sample_zaehler.wrapping_add(1);

            // Modulatoren weiterschalten
            self.lfo.weiter(rate_hz, self.sr);
            if barber_schritt != 0.0 {
                self.barber_phase += barber_schritt;
            }

            // 1. Allpass-Kaskade bzw. Endlos-Barberpole-Kette rechnen
            let mut ap_l = in_l + self.fb_zustand[0];
            let mut ap_r = in_r + self.fb_zustand[1];

            if modus.ist_barberpole() {
                ap_l = self.barberpole[0].schritt(ap_l);
                ap_r = self.barberpole[1].schritt(ap_r);
            } else {
                for k in 0..stufen_anz {
                    ap_l = self.stufen[0][k].schritt(ap_l);
                    ap_r = self.stufen[1][k].schritt(ap_r);
                }
            }

            // 2. Charakterstufe (im Leerlauf strikt 0,0!)
            let (wl, wr) = match charakter {
                PhaserCharakter::Sauber => (ap_l, ap_r),
                PhaserCharakter::AnalogFet => self.fet.schritt(ap_l, ap_r, 0.72 + 0.28 * fb_g.abs()),
                PhaserCharakter::OptoWarm => self.opto.schritt(ap_l, ap_r, 0.78 + 0.22 * fb_g.abs()),
            };

            // 3. Bipolares Feedback (−95 % … +95 %), sicher begrenzt ohne DC-Drift
            let (fl, fr) = self.fb_lim.schritt(wl * fb_g, wr * fb_g);
            self.fb_zustand = [fl, fr];

            wet_max_l = wet_max_l.max((wl * wet_g).abs() as f32);
            wet_max_r = wet_max_r.max((wr * wet_g).abs() as f32);

            let yl = bereinigen((in_l * dry_g + wl * wet_g) * out_g);
            let yr = bereinigen((in_r * dry_g + wr * wet_g) * out_g);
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
                    && self.fb_lim.still()
                    && self.fet.still()
                    && self.opto.still()
                    && self.barberpole[0].still()
                    && self.barberpole[1].still()
                    && self.stufen[0][..stufen_anz].iter().all(|s| s.still())
                    && self.stufen[1][..stufen_anz].iter().all(|s| s.still())
                {
                    self.fb_zustand = [0.0; 2];
                    for ch in 0..2 {
                        for s in &mut self.stufen[ch] {
                            s.zuruecksetzen();
                        }
                        self.barberpole[ch].zustand_leeren();
                    }
                    self.fet.zuruecksetzen();
                    self.opto.zuruecksetzen();
                    self.fb_lim.zuruecksetzen();
                    self.hat_signal = false;
                    self.stille_proben = 0;
                    let mut j = i + 1;
                    while j < n && l[j] == 0.0 && r[j] == 0.0 {
                        j += 1;
                    }
                    let uebersprungen = j - (i + 1);
                    if uebersprungen > 0 {
                        self.stille_vorruecken(uebersprungen, rate_hz, barber_schritt);
                        self.stille_anzeige_aktualisieren();
                    }
                    if j == n {
                        break;
                    }
                    self.hat_signal = true;
                    i = j;
                    continue;
                }
            } else {
                self.stille_proben = 0;
            }
            i += 1;
        }

        let az = &anzeige.phaser;
        az.wet_spitze[0].anheben(wet_max_l);
        az.wet_spitze[1].anheben(wet_max_r);
        az.lfo_pos[0].setzen(self.akt_lfo[0] as f32);
        az.lfo_pos[1].setzen(self.akt_lfo[1] as f32);
        az.mitte_hz[0].setzen(self.akt_mitte_hz[0] as f32);
        az.mitte_hz[1].setzen(self.akt_mitte_hz[1] as f32);
        az.aktiv.store(wet_max_l > 1e-4 || wet_max_r > 1e-4, Ordering::Relaxed);
    }

    fn zuruecksetzen(&mut self) {
        for ch in 0..2 {
            for s in &mut self.stufen[ch] {
                s.zuruecksetzen();
            }
            self.barberpole[ch].zuruecksetzen();
        }
        self.fb_zustand = [0.0; 2];
        self.lfo.zuruecksetzen(0.0);
        self.barber_phase = 0.0;
        self.fet.zuruecksetzen();
        self.opto.zuruecksetzen();
        self.fb_lim.zuruecksetzen();
        self.sample_zaehler = 0;
        self.koeff_schmutzig = true;
        self.hat_signal = false;
        self.stille_proben = 0;
    }
}
