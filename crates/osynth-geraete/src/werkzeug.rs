//! Kanal-Werkzeug (OSY-30): Gain, Stereo-Breite (M/S), Mono, Bass-Mono, Polarität L/R,
//! L/R-Tausch, Balance und DC-Filter.
//!
//! Signalfluss (64-Bit-Gleitkomma, alles pro Sample geglättet, blockgrößen-invariant):
//! 1. Selbstheilung (NaN/Inf → 0)
//! 2. Optionaler DC-Filter (1.-Ordnung-TPT-Hochpass bei 5 Hz, 10 ms Blende)
//! 3. Polarität L/R (× ±1, 5 ms Rampe) und L/R-Tausch (5 ms Überblendung)
//! 4. M/S-Stufe: optional Bass-Mono (2.-Ordnung-TPT-SVF-Hochpass im Seitensignal bei `bass_mono_hz`),
//!    danach Stereo-Breite (0 % … 200 %, bzw. 0 % bei aktivem Mono-Schalter, 10 ms Rampe)
//! 5. Balance (−100 % … +100 %, dämpft die Gegenseite ohne Anhebung in der Mitte, 10 ms Rampe)
//! 6. Gain (−96 … +24 dB; ≤ −95,9 dB = exakte Stille, lineare Faktor-Rampe 10 ms)
//! 7. Phasenkorrelations-Messer (−1 … +1) für die Anzeige
//!
//! Kennzeichnung nach `AGENTS.md`:
//! - (B) TPT-Hochpass 1. Ordnung (DC) & 2. Ordnung Butterworth SVF (Bass-Mono): Zavalishin (VA Filter Design).
//! - (B) M/S-Breite und Polaritätsumkehr: exakte lineare Matrix.
//! - (M) Phasenkorrelation: zeitgeglättetes `E[L·R] / sqrt(E[L²]·E[R²])` (τ = 120 ms).
use crate::bausteine::denormal::Schutz;
use crate::bausteine::glaettung::{LogRampe, Rampe, db_zu_faktor};
use crate::{Anzeige, Geraet};
use osynth_modell::{WerkzeugEinstellung, werkzeug_param};
use std::f64::consts::{PI, SQRT_2};

const RAMPE_S: f64 = 0.010;
const SCHALTER_RAMPE_S: f64 = 0.005;
const DC_HZ: f64 = 5.0;
const KORR_TAU_S: f64 = 0.120;
const STILLE_DB: f64 = -95.9;

#[derive(Clone, Copy, Debug, Default)]
struct TptHp1 {
    s: f64,
}

impl TptHp1 {
    #[inline]
    fn schritt(&mut self, x: f64, g_norm: f64) -> f64 {
        let v = (x - self.s) * g_norm;
        let lp = v + self.s;
        self.s = lp + v;
        if !self.s.is_finite() {
            self.s = 0.0;
            return 0.0;
        }
        x - lp
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct TptSvfHp2 {
    ic1eq: f64,
    ic2eq: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    k: f64,
}

impl TptSvfHp2 {
    fn koeff(&mut self, hz: f64, sr: f64) {
        let f = hz.clamp(10.0, (sr * 0.45).max(20.0));
        let g = (PI * f / sr).tan();
        let k = SQRT_2; // Butterworth (Q = 1/sqrt(2))
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        self.a1 = a1;
        self.a2 = a2;
        self.a3 = a3;
        self.k = k;
    }

    #[inline]
    fn schritt(&mut self, x: f64) -> f64 {
        let v3 = x - self.ic2eq;
        let v1 = self.a1 * self.ic1eq + self.a2 * v3;
        let v2 = self.ic2eq + self.a2 * self.ic1eq + self.a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        if !self.ic1eq.is_finite() || !self.ic2eq.is_finite() {
            self.ic1eq = 0.0;
            self.ic2eq = 0.0;
            return 0.0;
        }
        x - self.k * v1 - v2
    }

    fn zuruecksetzen(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }
}

pub struct KanalWerkzeug {
    sr: f64,
    gain: Rampe,
    breite: Rampe,
    balance: Rampe,
    phase_l: Rampe,
    phase_r: Rampe,
    tausch: Rampe,
    dc_mix: Rampe,
    bass_mono_mix: Rampe,
    bass_mono_hz: LogRampe,
    // Sollwerte für gekoppelte Parameter (Mono überschreibt Breite im Ziel, verliert Breite aber nicht)
    breite_soll: f64,
    mono_an: bool,
    // Filter
    dc_g: f64,
    dc_l: TptHp1,
    dc_r: TptHp1,
    bass_hp: TptSvfHp2,
    // Phasenkorrelation (geglättete Leistungen)
    korr_alpha: f64,
    korr_lr: f64,
    korr_ll: f64,
    korr_rr: f64,
}

impl KanalWerkzeug {
    pub fn neu(abtastrate: f64, _max_block: usize) -> Self {
        let sr = abtastrate.max(1000.0);
        let d = WerkzeugEinstellung::default();
        let g = (PI * DC_HZ / sr).tan();
        let dc_g = g / (1.0 + g);
        let mut bass_hp = TptSvfHp2::default();
        bass_hp.koeff(d.bass_mono_hz, sr);
        let korr_alpha = 1.0 - (-1.0 / (KORR_TAU_S * sr)).exp();
        KanalWerkzeug {
            sr,
            gain: Rampe::neu(gain_zu_faktor(d.gain_db), RAMPE_S, sr),
            breite: Rampe::neu(d.breite, RAMPE_S, sr),
            balance: Rampe::neu(d.balance, RAMPE_S, sr),
            phase_l: Rampe::neu(1.0, SCHALTER_RAMPE_S, sr),
            phase_r: Rampe::neu(1.0, SCHALTER_RAMPE_S, sr),
            tausch: Rampe::neu(0.0, SCHALTER_RAMPE_S, sr),
            dc_mix: Rampe::neu(0.0, RAMPE_S, sr),
            bass_mono_mix: Rampe::neu(0.0, RAMPE_S, sr),
            bass_mono_hz: LogRampe::neu(d.bass_mono_hz, RAMPE_S, sr),
            breite_soll: d.breite,
            mono_an: d.mono,
            dc_g,
            dc_l: TptHp1::default(),
            dc_r: TptHp1::default(),
            bass_hp,
            korr_alpha,
            korr_lr: 0.0,
            korr_ll: 0.0,
            korr_rr: 0.0,
        }
    }
}

#[inline]
fn gain_zu_faktor(db: f64) -> f64 {
    if !db.is_finite() || db <= STILLE_DB {
        0.0
    } else {
        db_zu_faktor(db.clamp(-96.0, 24.0))
    }
}

impl Geraet for KanalWerkzeug {
    fn parameter(&mut self, id: u32, wert: f64) {
        use werkzeug_param::*;
        if !wert.is_finite() {
            return;
        }
        match id {
            GAIN => self.gain.ziel(gain_zu_faktor(wert.clamp(-96.0, 24.0))),
            BREITE => {
                self.breite_soll = wert.clamp(0.0, 2.0);
                if !self.mono_an {
                    self.breite.ziel(self.breite_soll);
                }
            }
            BALANCE => self.balance.ziel(wert.clamp(-1.0, 1.0)),
            MONO => {
                self.mono_an = wert >= 0.5;
                self.breite.ziel(if self.mono_an { 0.0 } else { self.breite_soll });
            }
            PHASE_L => self.phase_l.ziel(if wert >= 0.5 { -1.0 } else { 1.0 }),
            PHASE_R => self.phase_r.ziel(if wert >= 0.5 { -1.0 } else { 1.0 }),
            TAUSCH => self.tausch.ziel(if wert >= 0.5 { 1.0 } else { 0.0 }),
            DC_FILTER => self.dc_mix.ziel(if wert >= 0.5 { 1.0 } else { 0.0 }),
            BASS_MONO => self.bass_mono_mix.ziel(if wert >= 0.5 { 1.0 } else { 0.0 }),
            BASS_MONO_HZ => self.bass_mono_hz.ziel(wert.clamp(20.0, 500.0)),
            _ => {}
        }
    }

    fn einrasten(&mut self) {
        self.gain.einrasten();
        self.breite.einrasten();
        self.balance.einrasten();
        self.phase_l.einrasten();
        self.phase_r.einrasten();
        self.tausch.einrasten();
        self.dc_mix.einrasten();
        self.bass_mono_mix.einrasten();
        self.bass_mono_hz.einrasten();
        self.bass_hp.koeff(self.bass_mono_hz.wert(), self.sr);
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], _sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        let _schutz = Schutz::an();
        let n = l.len().min(r.len());
        let alpha = self.korr_alpha;
        for i in 0..n {
            // 1. Selbstheilung gegen einseitige wie beidseitige NaN/Inf
            let mut xl = if l[i].is_finite() { l[i] as f64 } else { 0.0 };
            let mut xr = if r[i].is_finite() { r[i] as f64 } else { 0.0 };

            // 2. DC-Filter (läuft immer sanft mit, wenn aktiv oder in der Blende)
            let dc = self.dc_mix.weiter();
            let dcl = self.dc_l.schritt(xl, self.dc_g);
            let dcr = self.dc_r.schritt(xr, self.dc_g);
            if dc > 0.0 {
                xl += (dcl - xl) * dc;
                xr += (dcr - xr) * dc;
            }

            // 3. Polarität L/R und Kanaltausch
            let pl = self.phase_l.weiter();
            let pr = self.phase_r.weiter();
            xl *= pl;
            xr *= pr;
            let sw = self.tausch.weiter();
            if sw > 0.0 {
                let nl = xl + (xr - xl) * sw;
                let nr = xr + (xl - xr) * sw;
                xl = nl;
                xr = nr;
            }

            // 4. M/S-Stufe: Bass-Mono (Hochpass auf Seite) + Stereo-Breite / Mono
            if self.bass_mono_hz.laeuft() {
                let hz = self.bass_mono_hz.weiter();
                self.bass_hp.koeff(hz, self.sr);
            }
            let bm = self.bass_mono_mix.weiter();
            let w = self.breite.weiter();
            let m = 0.5 * (xl + xr);
            let mut s = 0.5 * (xl - xr);
            let s_hp = self.bass_hp.schritt(s);
            if bm > 0.0 {
                s += (s_hp - s) * bm;
            }
            s *= w;
            xl = m + s;
            xr = m - s;

            // 5. Balance (Gegenseite absenken, Mitte exakt 0 dB)
            let bal = self.balance.weiter();
            let bl = 1.0 - bal.max(0.0);
            let br = 1.0 + bal.min(0.0);
            xl *= bl;
            xr *= br;

            // 6. Gain
            let g = self.gain.weiter();
            xl *= g;
            xr *= g;

            let vl = xl as f32;
            let vr = xr as f32;
            if !vl.is_finite() {
                xl = 0.0;
            }
            if !vr.is_finite() {
                xr = 0.0;
            }
            l[i] = if vl.is_finite() { vl } else { 0.0 };
            r[i] = if vr.is_finite() { vr } else { 0.0 };

            // 7. Phasenkorrelation (geglättet)
            self.korr_lr += alpha * (xl * xr - self.korr_lr);
            self.korr_ll += alpha * (xl * xl - self.korr_ll);
            self.korr_rr += alpha * (xr * xr - self.korr_rr);
        }

        if !self.korr_lr.is_finite() || !self.korr_ll.is_finite() || !self.korr_rr.is_finite() {
            self.korr_lr = 0.0;
            self.korr_ll = 0.0;
            self.korr_rr = 0.0;
        }
        let nenner = (self.korr_ll * self.korr_rr).sqrt();
        let korr = if nenner > 1e-18 { (self.korr_lr / nenner).clamp(-1.0, 1.0) as f32 } else { 0.0 };
        anzeige.korrelation.setzen(korr);
    }

    fn zuruecksetzen(&mut self) {
        self.dc_l = TptHp1::default();
        self.dc_r = TptHp1::default();
        self.bass_hp.zuruecksetzen();
        self.korr_lr = 0.0;
        self.korr_ll = 0.0;
        self.korr_rr = 0.0;
    }
}
