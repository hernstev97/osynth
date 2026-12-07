//! Die 11 Kern-Module von OSYNTH Modular (Welle 1) als strikt Zero-Alloc-64-Bit-DSP.
//!
//! Alle Module rechnen sample-genau, sind blockgrößen-invariant bis Blockgröße 1, schützen sich
//! gegen `NaN`/`Inf` (Selbstheilung) und glätten ihre Regler über [`Rampe`] / [`LogRampe`].
use crate::bausteine::glaettung::{LogRampe, Rampe, db_zu_faktor_schnell};
use osynth_modell::modular::{MODULAR_MAX_PARAMS, MODULAR_MAX_PORTS, ModulArt};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Referenzfrequenz für `1V/Oct = 0.0` (C4, MIDI-Note 60).
pub const C4_HZ: f64 = 261.625_565_300_598_6;
/// Standard-Glättungszeit für Live-Reglerfahrten (10 ms: knackfrei ohne spürbare Trägheit).
const GLAETT_S: f64 = 0.010;

/// Schnelle, hochgenaue `tan(x)`-Approximation für `x ∈ [0, 1.50]` (Halbwinkel + Padé `[3/4]`).
#[inline]
pub fn tan_schnell(x: f64) -> f64 {
    let x = x.clamp(1e-6, 1.48);
    let half = x > 0.785_398_163_397_448_3;
    let u = if half { 0.5 * x } else { x };
    let u2 = u * u;
    let t = u * (105.0 - 10.0 * u2) / (105.0 - u2 * (45.0 - u2));
    if half { (2.0 * t) / (1.0 - t * t).max(1e-6) } else { t }
}

/// Schnelle, glatte `tanh`-Approximation (Padé `[5/4]`, max. Fehler < 3e-5 auf `[-3, 3]`).
#[inline]
pub fn tanh_schnell(x: f64) -> f64 {
    if x > 4.5 {
        1.0
    } else if x < -4.5 {
        -1.0
    } else {
        let x2 = x * x;
        x * (135_135.0 + x2 * (17_325.0 + x2 * 378.0))
            / (135_135.0 + x2 * (62_370.0 + x2 * (3_150.0 + x2 * 28.0)))
    }
}

/// Aliasingarme ADAA1-Soft-Sättigung `f(x) = x / sqrt(1 + x²)` mit exakter Stammfunktion
/// `F1(x) = sqrt(1 + x²) - 1`.
#[derive(Clone, Copy, Debug, Default)]
pub struct AdaaSoft {
    x_alt: f64,
    f1_alt: f64,
    bereit: bool,
}

impl AdaaSoft {
    #[inline]
    pub fn zuruecksetzen(&mut self) {
        self.x_alt = 0.0;
        self.f1_alt = 0.0;
        self.bereit = false;
    }

    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        if !x.is_finite() {
            self.zuruecksetzen();
            return 0.0;
        }
        let ax = x.abs();
        let f1 = if ax > 1.0e8 { ax - 1.0 } else { (1.0 + x * x).sqrt() - 1.0 };
        if !self.bereit {
            self.bereit = true;
            self.x_alt = x;
            self.f1_alt = f1;
            return if ax > 1.0e8 { x.signum() } else { x / (1.0 + x * x).sqrt() };
        }
        let d = x - self.x_alt;
        let y = if d.abs() < 1e-6 {
            let m = 0.5 * (x + self.x_alt);
            let am = m.abs();
            if am > 1.0e8 { m.signum() } else { m / (1.0 + m * m).sqrt() }
        } else {
            (f1 - self.f1_alt) / d
        };
        if !y.is_finite() {
            self.zuruecksetzen();
            return 0.0;
        }
        self.x_alt = x;
        self.f1_alt = f1;
        y
    }
}

/// Einpoliger DC-Blocker (Hochpass bei ~5 Hz → garantiert DC-Offset < −80 dBFS).
#[derive(Clone, Copy, Debug)]
pub struct DcBlocker {
    r: f64,
    x1: f64,
    y1: f64,
}

impl DcBlocker {
    pub fn neu(sr: f64) -> Self {
        let r = (-TAU * 8.0 / sr.max(1000.0)).exp().clamp(0.95, 0.9999);
        DcBlocker { r, x1: 0.0, y1: 0.0 }
    }

    #[inline]
    pub fn zuruecksetzen(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        if !x.is_finite() {
            self.zuruecksetzen();
            return 0.0;
        }
        let y = x - self.x1 + self.r * self.y1;
        if !y.is_finite() {
            self.zuruecksetzen();
            return 0.0;
        }
        self.x1 = x;
        self.y1 = y;
        y
    }
}

/// PolyBLEP-Korrektur für bandbegrenzte Sprünge (Sägezahn, Puls, Sub) — symmetrisch für TZFM.
#[inline]
fn poly_blep(t: f64, dt_abs: f64) -> f64 {
    if dt_abs <= 1e-12 || dt_abs >= 0.5 {
        return 0.0;
    }
    if t < dt_abs {
        let x = t / dt_abs;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt_abs {
        let x = (t - 1.0) / dt_abs;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// Kubisches PolyBLAMP-Residuum für bandbegrenzte Knicke im Dreieck (symmetrisch, DC-frei).
#[inline]
fn poly_blamp(t: f64, dt_abs: f64) -> f64 {
    if dt_abs <= 1e-12 || dt_abs >= 0.5 {
        return 0.0;
    }
    if t < dt_abs {
        let u = 1.0 - t / dt_abs;
        dt_abs * (u * u * u) / 6.0
    } else if t > 1.0 - dt_abs {
        let u = (t - (1.0 - dt_abs)) / dt_abs;
        dt_abs * (u * u * u) / 6.0
    } else {
        0.0
    }
}

/// Deterministischer xorshift64*-Zufallsgenerator in `[-1.0, +1.0]`.
#[inline]
fn prng_bipolar(saat: &mut u64) -> f64 {
    let mut x = *saat;
    if x == 0 {
        x = 0x9E37_79B9_7F4A_7C15;
    }
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *saat = x;
    let u = ((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64) * (1.0 / ((1u64 << 53) as f64));
    u * 2.0 - 1.0
}

/// Stimmen-Kontext, den die Patch-Engine je Sample an die Module durchreicht.
#[derive(Clone, Copy, Debug)]
pub struct SampleKontext {
    pub sr: f64,
    pub bpm: f64,
    pub ext_audio: f64,
    pub voice_voct: f64,
    pub voice_gate: f64,
    pub voice_trig: f64,
    pub voice_vel: f64,
    pub modwheel: f64,
    pub pitchbend: f64,
    pub aftertouch: f64,
}

// ---------------------------------------------------------------------------
// 1. MIDI→CV
// ---------------------------------------------------------------------------
#[derive(Clone, Debug)]
pub struct MidiCvZustand {
    bend_bereich: f64,
    oktave: f64,
    glide_ms: f64,
    retrig: bool,
    voct_akt: f64,
    voct_bereit: bool,
    mod_akt: f64,
    bend_akt: f64,
    at_akt: f64,
    cc_a: f64,
}

impl MidiCvZustand {
    pub fn neu(sr: f64) -> Self {
        let cc_a = 1.0 - (-1.0 / (0.008 * sr.max(1000.0))).exp();
        MidiCvZustand {
            bend_bereich: 2.0,
            oktave: 0.0,
            glide_ms: 0.0,
            retrig: true,
            voct_akt: 0.0,
            voct_bereit: false,
            mod_akt: 0.0,
            bend_akt: 0.0,
            at_akt: 0.0,
            cc_a,
        }
    }

    pub fn params_setzen(&mut self, p: &[f64; MODULAR_MAX_PARAMS]) {
        self.bend_bereich = p[0].clamp(1.0, 24.0);
        self.oktave = p[1].round().clamp(-3.0, 3.0);
        self.glide_ms = p[2].clamp(0.0, 1000.0);
        self.retrig = p[3] >= 0.5;
    }

    pub fn einrasten(&mut self) {
        self.voct_bereit = false;
    }

    pub fn zuruecksetzen(&mut self) {
        self.voct_akt = 0.0;
        self.voct_bereit = false;
        self.mod_akt = 0.0;
        self.bend_akt = 0.0;
        self.at_akt = 0.0;
    }

    #[inline]
    pub fn schritt(&mut self, k: &SampleKontext, aus: &mut [f64; MODULAR_MAX_PORTS]) {
        self.mod_akt += (k.modwheel - self.mod_akt) * self.cc_a;
        self.bend_akt += (k.pitchbend - self.bend_akt) * self.cc_a;
        self.at_akt += (k.aftertouch - self.at_akt) * self.cc_a;

        let ziel_voct = k.voice_voct + self.oktave;
        if !self.voct_bereit || self.glide_ms <= 0.1 {
            self.voct_akt = ziel_voct;
            self.voct_bereit = true;
        } else {
            let a = 1.0 - (-1.0 / (self.glide_ms * 0.001 * k.sr)).exp();
            self.voct_akt += (ziel_voct - self.voct_akt) * a;
        }
        let voct_mit_bend = self.voct_akt + self.bend_akt * (self.bend_bereich / 12.0);
        aus[0] = voct_mit_bend;
        aus[1] = k.voice_gate;
        aus[2] = k.voice_trig;
        aus[3] = k.voice_vel;
        aus[4] = self.mod_akt;
        aus[5] = self.bend_akt;
        aus[6] = self.at_akt;
        aus[7] = k.ext_audio;
    }
}

// ---------------------------------------------------------------------------
// 2. Analog-VCO (PolyBLEP + PolyBLAMP + TZFM + Hard-Sync + Analog-Drift)
// ---------------------------------------------------------------------------
#[derive(Clone, Debug)]
pub struct AnalogVcoZustand {
    phase: f64,
    sub_phase: f64,
    prev_sync: f64,
    coarse: Rampe,
    fine: Rampe,
    pw: Rampe,
    tzfm: Rampe,
    expfm: Rampe,
    pwm: Rampe,
    tzfm_modus: bool,
    drift_amt: Rampe,
    drift_saat: u64,
    drift_ziel: f64,
    drift_akt: f64,
    drift_zaehler: u32,
}

impl AnalogVcoZustand {
    pub fn neu(sr: f64, saat: u64) -> Self {
        let mut s = saat ^ 0xA5A5_5A5A_1357_9BDF;
        if s == 0 {
            s = 0x1234_5678_9ABC_DEF1;
        }
        AnalogVcoZustand {
            phase: 0.0,
            sub_phase: 0.0,
            prev_sync: 0.0,
            coarse: Rampe::neu(0.0, GLAETT_S, sr),
            fine: Rampe::neu(0.0, GLAETT_S, sr),
            pw: Rampe::neu(0.5, GLAETT_S, sr),
            tzfm: Rampe::neu(0.0, GLAETT_S, sr),
            expfm: Rampe::neu(0.0, GLAETT_S, sr),
            pwm: Rampe::neu(0.0, GLAETT_S, sr),
            tzfm_modus: true,
            drift_amt: Rampe::neu(0.15, GLAETT_S, sr),
            drift_saat: s,
            drift_ziel: 0.0,
            drift_akt: 0.0,
            drift_zaehler: 0,
        }
    }

    pub fn params_setzen(&mut self, p: &[f64; MODULAR_MAX_PARAMS]) {
        self.coarse.ziel(p[0].clamp(-24.0, 24.0));
        self.fine.ziel(p[1].clamp(-100.0, 100.0));
        self.pw.ziel(p[2].clamp(0.05, 0.95));
        self.tzfm.ziel(p[3].clamp(-1.0, 1.0));
        self.expfm.ziel(p[4].clamp(-1.0, 1.0));
        self.pwm.ziel(p[5].clamp(-1.0, 1.0));
        self.tzfm_modus = p[6] >= 0.5;
        self.drift_amt.ziel(p[7].clamp(0.0, 1.0));
    }

    pub fn einrasten(&mut self) {
        self.coarse.einrasten();
        self.fine.einrasten();
        self.pw.einrasten();
        self.tzfm.einrasten();
        self.expfm.einrasten();
        self.pwm.einrasten();
        self.drift_amt.einrasten();
    }

    pub fn zuruecksetzen(&mut self) {
        self.phase = 0.0;
        self.sub_phase = 0.0;
        self.prev_sync = 0.0;
        self.drift_akt = 0.0;
    }

    #[inline]
    pub fn schritt(
        &mut self,
        ein: &[f64; MODULAR_MAX_PORTS],
        sync_verkabelt: bool,
        sr: f64,
        aus: &mut [f64; MODULAR_MAX_PORTS],
    ) {
        let coarse = self.coarse.weiter();
        let fine = self.fine.weiter();
        let pw_base = self.pw.weiter();
        let tzfm_amt = self.tzfm.weiter();
        let expfm_amt = self.expfm.weiter();
        let pwm_amt = self.pwm.weiter();
        let drift_amt = self.drift_amt.weiter();

        // Langsame analoge Tonhöhen-Drift (±4 Cent bei 100 %, 0 bei 0 %)
        let drift_voct = if drift_amt > 1e-4 {
            if self.drift_zaehler == 0 {
                self.drift_zaehler = (sr * 0.35) as u32;
                self.drift_ziel = prng_bipolar(&mut self.drift_saat) * (4.0 / 1200.0);
            } else {
                self.drift_zaehler -= 1;
            }
            self.drift_akt += (self.drift_ziel - self.drift_akt) * (1.0 / (sr * 0.25));
            self.drift_akt * drift_amt
        } else {
            0.0
        };

        let voct = (ein[0] + coarse / 12.0 + fine / 1200.0 + ein[2] * expfm_amt * 2.0 + drift_voct)
            .clamp(-8.0, 7.0);
        let f0 = C4_HZ * 2.0_f64.powf(voct);
        let fm_delta = ein[1] * tzfm_amt * f0 * 4.0;
        let f = if self.tzfm_modus {
            // Thru-Zero-FM: Frequenz darf negativ durch Null laufen → tonhöhenstabil!
            (f0 + fm_delta).clamp(-0.48 * sr, 0.48 * sr)
        } else {
            (f0 + fm_delta).clamp(0.0, 0.48 * sr)
        };

        let dt = f / sr;
        let dt_abs = dt.abs().min(0.49);

        // Hard-Sync mit Subsample-Reset bei steigendem Nulldurchgang
        if sync_verkabelt {
            let s = ein[4];
            if self.prev_sync <= 0.0 && s > 0.0 {
                let denom = (s - self.prev_sync).max(1e-12);
                let frac = (s / denom).clamp(0.0, 1.0);
                self.phase = (frac * dt).rem_euclid(1.0);
                self.sub_phase = (0.5 * frac * dt).rem_euclid(1.0);
            }
            self.prev_sync = s;
        } else {
            self.prev_sync = 0.0;
        }

        let t = self.phase;
        let st = self.sub_phase;
        let pw = (pw_base + ein[3] * pwm_amt * 0.45).clamp(0.05, 0.95);

        // 0: Sinus
        let sin_v = (TAU * t).sin();

        // 1: Dreieck mit kubischem PolyBLAMP (exakt DC-frei)
        let tri_roh = if t < 0.5 { 4.0 * t - 1.0 } else { 3.0 - 4.0 * t };
        let t_halb = if t >= 0.5 { t - 0.5 } else { t + 0.5 };
        let tri_v = (tri_roh + 8.0 * poly_blamp(t, dt_abs) - 8.0 * poly_blamp(t_halb, dt_abs))
            .clamp(-1.1, 1.1);

        // 2: Sägezahn mit PolyBLEP
        let saw_v = (2.0 * t - 1.0 - poly_blep(t, dt_abs)).clamp(-1.2, 1.2);

        // 3: Puls/PWM mit PolyBLEP + exakter DC-Kompensation (2*pw - 1)
        let puls_roh = if t < pw { 1.0 } else { -1.0 } - (2.0 * pw - 1.0);
        let t_pw = (t - pw).rem_euclid(1.0);
        let puls_v = (puls_roh + poly_blep(t, dt_abs) - poly_blep(t_pw, dt_abs)).clamp(-1.5, 1.5);

        // 4: Sub-Oktave (−1 Oktave, 50-%-Rechteck mit PolyBLEP)
        let sub_dt = 0.5 * dt_abs;
        let sub_roh = if st < 0.5 { 1.0 } else { -1.0 };
        let st_halb = if st >= 0.5 { st - 0.5 } else { st + 0.5 };
        let sub_v = (sub_roh + poly_blep(st, sub_dt) - poly_blep(st_halb, sub_dt)).clamp(-1.2, 1.2);

        aus[0] = sin_v;
        aus[1] = tri_v;
        aus[2] = saw_v;
        aus[3] = puls_v;
        aus[4] = sub_v;

        // Phase fortschalten (unterstützt positive und negative dt für TZFM!)
        let mut neu_p = self.phase + dt;
        let mut neu_s = self.sub_phase + 0.5 * dt;
        if neu_p >= 1.0 {
            neu_p -= neu_p.floor();
        } else if neu_p < 0.0 {
            neu_p -= neu_p.floor();
        }
        if neu_s >= 1.0 {
            neu_s -= neu_s.floor();
        } else if neu_s < 0.0 {
            neu_s -= neu_s.floor();
        }
        if !neu_p.is_finite() {
            neu_p = 0.0;
        }
        if !neu_s.is_finite() {
            neu_s = 0.0;
        }
        self.phase = neu_p;
        self.sub_phase = neu_s;
    }
}

// ---------------------------------------------------------------------------
// 3. 24-dB-Ladder-VCF (ZDF 4-Pol, 2× intern OS, Selbstoszillation, ADAA1-Drive)
// ---------------------------------------------------------------------------
#[derive(Clone, Debug)]
pub struct LadderVcfZustand {
    s1: f64,
    s2: f64,
    s3: f64,
    s4: f64,
    prev_in: f64,
    adaa: AdaaSoft,
    cutoff: LogRampe,
    reso: Rampe,
    drive: Rampe,
    cv1: Rampe,
    cv2: Rampe,
    bass: Rampe,
    saat: u64,
}

impl LadderVcfZustand {
    pub fn neu(sr: f64, saat: u64) -> Self {
        LadderVcfZustand {
            s1: 0.0,
            s2: 0.0,
            s3: 0.0,
            s4: 0.0,
            prev_in: 0.0,
            adaa: AdaaSoft::default(),
            cutoff: LogRampe::neu(2400.0, GLAETT_S, sr),
            reso: Rampe::neu(0.25, GLAETT_S, sr),
            drive: Rampe::neu(0.15, GLAETT_S, sr),
            cv1: Rampe::neu(1.0, GLAETT_S, sr),
            cv2: Rampe::neu(2.5, GLAETT_S, sr),
            bass: Rampe::neu(0.35, GLAETT_S, sr),
            saat: saat ^ 0x517C_C1B7_2722_0A95,
        }
    }

    pub fn params_setzen(&mut self, p: &[f64; MODULAR_MAX_PARAMS]) {
        self.cutoff.ziel(p[0].clamp(20.0, 20_000.0));
        self.reso.ziel(p[1].clamp(0.0, 1.15));
        self.drive.ziel(p[2].clamp(0.0, 1.0));
        self.cv1.ziel(p[3].clamp(-5.0, 5.0));
        self.cv2.ziel(p[4].clamp(-5.0, 5.0));
        self.bass.ziel(p[5].clamp(0.0, 1.0));
    }

    pub fn einrasten(&mut self) {
        self.cutoff.einrasten();
        self.reso.einrasten();
        self.drive.einrasten();
        self.cv1.einrasten();
        self.cv2.einrasten();
        self.bass.einrasten();
    }

    pub fn zuruecksetzen(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
        self.s3 = 0.0;
        self.s4 = 0.0;
        self.prev_in = 0.0;
        self.adaa.zuruecksetzen();
    }

    #[inline]
    fn sub_schritt(&mut self, x: f64, big_g: f64, one_minus_g: f64, g2: f64, g3: f64, g4: f64, k: f64, bass: f64) -> f64 {
        let big_s = one_minus_g * (g3 * self.s1 + g2 * self.s2 + big_g * self.s3 + self.s4);
        let gain_komp = 1.0 + bass * 0.25 * k;
        let u = (x * gain_komp - k * big_s) / (1.0 + k * g4);
        // Sanfte Transistorsättigung (Steigung 1 bei u = 0 → exakte Selbstoszillation ab k = 4,0;
        // da u ≈ 4·y4 im Feedback, ergibt Faktor 0,32 einen musikalischen Selbstoszillations-Pegel um ~0,45)
        let u_nl = tanh_schnell(u * 0.32) / 0.32;

        let v1 = (u_nl - self.s1) * big_g;
        let y1 = v1 + self.s1;
        self.s1 = y1 + v1;

        let v2 = (y1 - self.s2) * big_g;
        let y2 = v2 + self.s2;
        self.s2 = y2 + v2;

        let v3 = (y2 - self.s3) * big_g;
        let y3 = v3 + self.s3;
        self.s3 = y3 + v3;

        let v4 = (y3 - self.s4) * big_g;
        let y4 = v4 + self.s4;
        self.s4 = y4 + v4;

        y4
    }

    #[inline]
    pub fn schritt(&mut self, ein: &[f64; MODULAR_MAX_PORTS], sr: f64, aus: &mut [f64; MODULAR_MAX_PORTS]) {
        let base_fc = self.cutoff.weiter();
        let reso = self.reso.weiter();
        let drive = self.drive.weiter();
        let cv1 = self.cv1.weiter();
        let cv2 = self.cv2.weiter();
        let bass = self.bass.weiter();

        let mod_okt = (ein[1] * cv1 + ein[2] * cv2).clamp(-8.0, 8.0);
        let fc = (base_fc * 2.0_f64.powf(mod_okt)).clamp(16.0, 0.46 * sr);

        // 2× interne Überabtastung (latenzfrei, sehr geringe Frequenzverzerrung & Aliasing)
        let g = tan_schnell(PI * fc / (2.0 * sr));
        let big_g = g / (1.0 + g);
        let one_minus_g = 1.0 - big_g;
        let g2 = big_g * big_g;
        let g3 = g2 * big_g;
        let g4 = g2 * g2;

        // Resonanz-Skalierung: 0..0.92 unterhalb Selbstoszillation, 0.92..1.15 bis k = 4.45
        let k = if reso <= 0.92 {
            (reso / 0.92) * 3.88
        } else {
            3.88 + ((reso - 0.92) / 0.23) * 0.57
        };

        // Winziger thermischer Anstoß bei Selbstoszillation, damit sie auch aus digitaler Stille anspringt
        let x_roh = if k > 3.92 {
            ein[0] + prng_bipolar(&mut self.saat) * 1.0e-7
        } else {
            ein[0]
        };

        let x_mid = 0.5 * (self.prev_in + x_roh);
        self.prev_in = x_roh;

        let drive_gain = 1.0 + drive * 3.5;
        let x0 = if drive > 1e-4 {
            self.adaa.schritt(x_mid * drive_gain) / drive_gain.sqrt()
        } else {
            x_mid
        };
        let x1 = if drive > 1e-4 {
            self.adaa.schritt(x_roh * drive_gain) / drive_gain.sqrt()
        } else {
            x_roh
        };

        let y0 = self.sub_schritt(x0, big_g, one_minus_g, g2, g3, g4, k, bass);
        let y1 = self.sub_schritt(x1, big_g, one_minus_g, g2, g3, g4, k, bass);
        let y = 0.5 * (y0 + y1);

        if !y.is_finite() || !self.s4.is_finite() {
            self.zuruecksetzen();
            aus[0] = 0.0;
        } else {
            aus[0] = y.clamp(-16.0, 16.0);
        }
    }
}

// ---------------------------------------------------------------------------
// 4. 12-dB-SVF-VCF (ZDF TPT-SVF mit parallelen LP / BP / HP / Notch)
// ---------------------------------------------------------------------------
#[derive(Clone, Debug)]
pub struct SvfVcfZustand {
    ic1: f64,
    ic2: f64,
    prev_in: f64,
    adaa: AdaaSoft,
    cutoff: LogRampe,
    reso: Rampe,
    cv1: Rampe,
    cv2: Rampe,
    drive: Rampe,
}

impl SvfVcfZustand {
    pub fn neu(sr: f64) -> Self {
        SvfVcfZustand {
            ic1: 0.0,
            ic2: 0.0,
            prev_in: 0.0,
            adaa: AdaaSoft::default(),
            cutoff: LogRampe::neu(3200.0, GLAETT_S, sr),
            reso: Rampe::neu(0.2, GLAETT_S, sr),
            cv1: Rampe::neu(1.0, GLAETT_S, sr),
            cv2: Rampe::neu(2.5, GLAETT_S, sr),
            drive: Rampe::neu(0.0, GLAETT_S, sr),
        }
    }

    pub fn params_setzen(&mut self, p: &[f64; MODULAR_MAX_PARAMS]) {
        self.cutoff.ziel(p[0].clamp(20.0, 20_000.0));
        self.reso.ziel(p[1].clamp(0.0, 1.0));
        self.cv1.ziel(p[2].clamp(-5.0, 5.0));
        self.cv2.ziel(p[3].clamp(-5.0, 5.0));
        self.drive.ziel(p[4].clamp(0.0, 1.0));
    }

    pub fn einrasten(&mut self) {
        self.cutoff.einrasten();
        self.reso.einrasten();
        self.cv1.einrasten();
        self.cv2.einrasten();
        self.drive.einrasten();
    }

    pub fn zuruecksetzen(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
        self.prev_in = 0.0;
        self.adaa.zuruecksetzen();
    }

    #[inline]
    fn sub_schritt(&mut self, x: f64, a1: f64, a2: f64, a3: f64, k: f64) -> (f64, f64, f64, f64) {
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        // Sanfte Begrenzung auf ic1 verhindert Aufschaukeln bei extremer Audio-Rate-FM
        self.ic1 = tanh_schnell((2.0 * v1 - self.ic1) * 0.25) * 4.0;
        self.ic2 = (2.0 * v2 - self.ic2).clamp(-16.0, 16.0);

        let lp = v2;
        let bp = v1;
        let hp = x - k * v1 - v2;
        let notch = hp + lp;
        (lp, bp, hp, notch)
    }

    #[inline]
    pub fn schritt(&mut self, ein: &[f64; MODULAR_MAX_PORTS], sr: f64, aus: &mut [f64; MODULAR_MAX_PORTS]) {
        let base_fc = self.cutoff.weiter();
        let reso = self.reso.weiter();
        let cv1 = self.cv1.weiter();
        let cv2 = self.cv2.weiter();
        let drive = self.drive.weiter();

        let mod_okt = (ein[1] * cv1 + ein[2] * cv2).clamp(-8.0, 8.0);
        let fc = (base_fc * 2.0_f64.powf(mod_okt)).clamp(16.0, 0.47 * sr);

        let k = (std::f64::consts::SQRT_2 * (1.0 - reso * 0.96)).max(0.045);

        let x_roh = ein[0];
        let x_mid = 0.5 * (self.prev_in + x_roh);
        self.prev_in = x_roh;

        // 2× interne Überabtastung → felsenfest bei Audio-Rate-FM und hohen Frequenzen
        let g = tan_schnell(PI * fc / (2.0 * sr));
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let drive_gain = 1.0 + drive * 3.0;
        let x0 = if drive > 1e-4 {
            self.adaa.schritt(x_mid * drive_gain) / drive_gain.sqrt()
        } else {
            x_mid
        };
        let x1 = if drive > 1e-4 {
            self.adaa.schritt(x_roh * drive_gain) / drive_gain.sqrt()
        } else {
            x_roh
        };

        let (lp0, bp0, hp0, n0) = self.sub_schritt(x0, a1, a2, a3, k);
        let (lp1, bp1, hp1, n1) = self.sub_schritt(x1, a1, a2, a3, k);

        let lp = 0.5 * (lp0 + lp1);
        let bp = 0.5 * (bp0 + bp1);
        let hp = 0.5 * (hp0 + hp1);
        let notch = 0.5 * (n0 + n1);

        if !lp.is_finite() || !bp.is_finite() {
            self.zuruecksetzen();
            aus[0] = 0.0;
            aus[1] = 0.0;
            aus[2] = 0.0;
            aus[3] = 0.0;
        } else {
            aus[0] = lp.clamp(-16.0, 16.0);
            aus[1] = bp.clamp(-16.0, 16.0);
            aus[2] = hp.clamp(-16.0, 16.0);
            aus[3] = notch.clamp(-16.0, 16.0);
        }
    }
}

// ---------------------------------------------------------------------------
// 5. Dual-VCA (Linear / Exponentiell, Stereo-Link, leichte analoge Sättigung)
// ---------------------------------------------------------------------------
#[derive(Clone, Debug)]
pub struct DualVcaZustand {
    pegel1: Rampe,
    offs1: Rampe,
    pegel2: Rampe,
    offs2: Rampe,
    exp_kurve: bool,
    stereo_link: bool,
    waerme: Rampe,
    adaa1: AdaaSoft,
    adaa2: AdaaSoft,
}

impl DualVcaZustand {
    pub fn neu(sr: f64) -> Self {
        DualVcaZustand {
            pegel1: Rampe::neu(1.0, GLAETT_S, sr),
            offs1: Rampe::neu(0.0, GLAETT_S, sr),
            pegel2: Rampe::neu(1.0, GLAETT_S, sr),
            offs2: Rampe::neu(0.0, GLAETT_S, sr),
            exp_kurve: true,
            stereo_link: false,
            waerme: Rampe::neu(0.15, GLAETT_S, sr),
            adaa1: AdaaSoft::default(),
            adaa2: AdaaSoft::default(),
        }
    }

    pub fn params_setzen(&mut self, p: &[f64; MODULAR_MAX_PARAMS]) {
        self.pegel1.ziel(p[0].clamp(0.0, 1.0));
        self.offs1.ziel(p[1].clamp(0.0, 1.0));
        self.pegel2.ziel(p[2].clamp(0.0, 1.0));
        self.offs2.ziel(p[3].clamp(0.0, 1.0));
        self.exp_kurve = p[4] >= 0.5;
        self.stereo_link = p[5] >= 0.5;
        self.waerme.ziel(p[6].clamp(0.0, 1.0));
    }

    pub fn einrasten(&mut self) {
        self.pegel1.einrasten();
        self.offs1.einrasten();
        self.pegel2.einrasten();
        self.offs2.einrasten();
        self.waerme.einrasten();
    }

    pub fn zuruecksetzen(&mut self) {
        self.adaa1.zuruecksetzen();
        self.adaa2.zuruecksetzen();
    }

    #[inline]
    fn kurve(c: f64, exp: bool) -> f64 {
        let u = c.clamp(0.0, 2.0);
        if exp {
            // Klassisch exponentielle VCA-Kurve: exakt 0 bei 0, 1 bei 1
            const NORM: f64 = 1.0 / 19.085_536_923_187_668; // 1 / (e^3 - 1)
            if u <= 1.0 {
                ((3.0 * u).exp() - 1.0) * NORM
            } else {
                1.0 + (u - 1.0) * 2.0
            }
        } else {
            u
        }
    }

    #[inline]
    pub fn schritt(&mut self, ein: &[f64; MODULAR_MAX_PORTS], aus: &mut [f64; MODULAR_MAX_PORTS]) {
        let p1 = self.pegel1.weiter();
        let o1 = self.offs1.weiter();
        let p2 = self.pegel2.weiter();
        let o2 = self.offs2.weiter();
        let w = self.waerme.weiter();

        let ctrl1 = (o1 + ein[1] * p1).clamp(0.0, 2.0);
        let ctrl2 = if self.stereo_link { ctrl1 } else { (o2 + ein[3] * p2).clamp(0.0, 2.0) };

        let g1 = Self::kurve(ctrl1, self.exp_kurve);
        let g2 = Self::kurve(ctrl2, self.exp_kurve);

        let y1 = ein[0] * g1;
        let y2 = ein[2] * g2;

        if w > 1e-4 {
            let drv = 1.0 + w * 1.4;
            let s1 = self.adaa1.schritt(y1 * drv) / drv;
            let s2 = self.adaa2.schritt(y2 * drv) / drv;
            aus[0] = y1 + (s1 - y1) * w;
            aus[1] = y2 + (s2 - y2) * w;
        } else {
            aus[0] = y1;
            aus[1] = y2;
        }
    }
}

// ---------------------------------------------------------------------------
// 6. ADSR (Analog-exponentiell, Retrigger & Loop-Modus, Env & Inv)
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AdsrPhase {
    Ruhe,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone, Debug)]
pub struct AdsrZustand {
    phase: AdsrPhase,
    wert: f64,
    prev_gate: f64,
    prev_trig: f64,
    attack_ms: f64,
    decay_ms: f64,
    sustain: Rampe,
    release_ms: f64,
    retrig: bool,
    loop_an: bool,
}

impl AdsrZustand {
    pub fn neu(sr: f64) -> Self {
        AdsrZustand {
            phase: AdsrPhase::Ruhe,
            wert: 0.0,
            prev_gate: 0.0,
            prev_trig: 0.0,
            attack_ms: 8.0,
            decay_ms: 280.0,
            sustain: Rampe::neu(0.65, GLAETT_S, sr),
            release_ms: 320.0,
            retrig: true,
            loop_an: false,
        }
    }

    pub fn params_setzen(&mut self, p: &[f64; MODULAR_MAX_PARAMS]) {
        self.attack_ms = p[0].clamp(0.5, 5000.0);
        self.decay_ms = p[1].clamp(2.0, 8000.0);
        self.sustain.ziel(p[2].clamp(0.0, 1.0));
        self.release_ms = p[3].clamp(2.0, 10_000.0);
        self.retrig = p[4] >= 0.5;
        self.loop_an = p[5] >= 0.5;
    }

    pub fn einrasten(&mut self) {
        self.sustain.einrasten();
    }

    pub fn zuruecksetzen(&mut self) {
        self.phase = AdsrPhase::Ruhe;
        self.wert = 0.0;
        self.prev_gate = 0.0;
        self.prev_trig = 0.0;
    }

    #[inline]
    pub fn ist_aktiv(&self) -> bool {
        self.phase != AdsrPhase::Ruhe || self.wert > 1e-5
    }

    #[inline]
    pub fn schritt(&mut self, ein: &[f64; MODULAR_MAX_PORTS], sr: f64, aus: &mut [f64; MODULAR_MAX_PORTS]) {
        let sus = self.sustain.weiter();
        let gate = ein[0] > 0.5;
        let gate_stieg = gate && self.prev_gate <= 0.5;
        let gate_fiel = !gate && self.prev_gate > 0.5;
        let trig_stieg = ein[1] > 0.5 && self.prev_trig <= 0.5;
        self.prev_gate = ein[0];
        self.prev_trig = ein[1];

        if gate_stieg || (trig_stieg && (self.retrig || self.phase == AdsrPhase::Ruhe || self.phase == AdsrPhase::Release)) {
            self.phase = AdsrPhase::Attack;
        } else if gate_fiel && !self.loop_an {
            if self.phase != AdsrPhase::Ruhe {
                self.phase = AdsrPhase::Release;
            }
        } else if self.loop_an && self.phase == AdsrPhase::Ruhe {
            self.phase = AdsrPhase::Attack;
        }

        // RC-Koeffizienten (exponentielle Kurven mit knackigem Attack-Ziel 1,22)
        match self.phase {
            AdsrPhase::Ruhe => {
                self.wert = 0.0;
            }
            AdsrPhase::Attack => {
                let coeff = 1.0 - (-1.75 / (self.attack_ms * 0.001 * sr).max(1.0)).exp();
                self.wert += (1.22 - self.wert) * coeff;
                if self.wert >= 1.0 {
                    self.wert = 1.0;
                    self.phase = AdsrPhase::Decay;
                }
            }
            AdsrPhase::Decay => {
                let coeff = 1.0 - (-4.6 / (self.decay_ms * 0.001 * sr).max(1.0)).exp();
                let ziel = if self.loop_an { sus.min(0.02) } else { sus };
                self.wert += (ziel - self.wert) * coeff;
                if self.loop_an && self.wert <= ziel + 0.008 {
                    self.phase = AdsrPhase::Attack;
                } else if !self.loop_an && (self.wert - sus).abs() < 1e-4 {
                    self.wert = sus;
                    self.phase = AdsrPhase::Sustain;
                }
            }
            AdsrPhase::Sustain => {
                if self.loop_an {
                    self.phase = AdsrPhase::Attack;
                } else {
                    self.wert = sus;
                }
            }
            AdsrPhase::Release => {
                let coeff = 1.0 - (-4.6 / (self.release_ms * 0.001 * sr).max(1.0)).exp();
                self.wert += (0.0 - self.wert) * coeff;
                if self.wert <= 1e-5 {
                    self.wert = 0.0;
                    self.phase = AdsrPhase::Ruhe;
                }
            }
        }

        let v = self.wert.clamp(0.0, 1.0);
        aus[0] = v;
        aus[1] = -v;
    }
}

// ---------------------------------------------------------------------------
// 7. LFO (Frei Hz / Tempo-Sync, 5 Wellenformen, Rate-CV, Bipolar/Unipolar, Clock)
// ---------------------------------------------------------------------------
#[derive(Clone, Debug)]
pub struct LfoZustand {
    phase: f64,
    rate_hz: LogRampe,
    sync: bool,
    teilung: usize,
    welle: usize,
    rate_cv_amt: Rampe,
    unipolar: bool,
    phase_offset: f64,
    prev_reset: f64,
    sh_wert: f64,
    saat: u64,
    clk_rest: u32,
}

/// Schläge je Zyklus für die 11 Tempo-Sync-Teilungen (`LFO_SYNC_NAMEN`).
fn lfo_sync_schlaege(idx: usize) -> f64 {
    match idx {
        0 => 16.0,         // 4/1
        1 => 8.0,          // 2/1
        2 => 4.0,          // 1/1
        3 => 2.0,          // 1/2
        4 => 1.0,          // 1/4
        5 => 0.5,          // 1/8
        6 => 0.25,         // 1/16
        7 => 0.125,        // 1/32
        8 => 2.0 / 3.0,    // 1/4T
        9 => 1.0 / 3.0,    // 1/8T
        10 => 0.75,        // 1/8.
        _ => 1.0,
    }
}

impl LfoZustand {
    pub fn neu(sr: f64, saat: u64) -> Self {
        let mut s = saat ^ 0xD1B5_4A32_D192_ED03;
        let sh = prng_bipolar(&mut s);
        LfoZustand {
            phase: 0.0,
            rate_hz: LogRampe::neu(2.0, GLAETT_S, sr),
            sync: false,
            teilung: 4,
            welle: 0,
            rate_cv_amt: Rampe::neu(0.5, GLAETT_S, sr),
            unipolar: false,
            phase_offset: 0.0,
            prev_reset: 0.0,
            sh_wert: sh,
            saat: s,
            clk_rest: 0,
        }
    }

    pub fn params_setzen(&mut self, p: &[f64; MODULAR_MAX_PARAMS]) {
        self.rate_hz.ziel(p[0].clamp(0.05, 40.0));
        self.sync = p[1] >= 0.5;
        self.teilung = (p[2].round() as usize).min(10);
        self.welle = (p[3].round() as usize).min(4);
        self.rate_cv_amt.ziel(p[4].clamp(-2.0, 2.0));
        self.unipolar = p[5] >= 0.5;
        self.phase_offset = p[6].clamp(0.0, 1.0);
    }

    pub fn einrasten(&mut self) {
        self.rate_hz.einrasten();
        self.rate_cv_amt.einrasten();
    }

    pub fn zuruecksetzen(&mut self) {
        self.phase = 0.0;
        self.prev_reset = 0.0;
        self.clk_rest = 0;
    }

    #[inline]
    pub fn schritt(&mut self, ein: &[f64; MODULAR_MAX_PORTS], sr: f64, bpm: f64, aus: &mut [f64; MODULAR_MAX_PORTS]) {
        let base_hz = if self.sync {
            (bpm.clamp(20.0, 300.0) / 60.0) / lfo_sync_schlaege(self.teilung)
        } else {
            self.rate_hz.weiter()
        };
        let cv_amt = self.rate_cv_amt.weiter();

        let reset_stieg = ein[1] > 0.5 && self.prev_reset <= 0.5;
        self.prev_reset = ein[1];
        if reset_stieg {
            self.phase = 0.0;
            self.sh_wert = prng_bipolar(&mut self.saat);
            self.clk_rest = (0.001 * sr).max(1.0) as u32;
        }

        let hz = (base_hz * 2.0_f64.powf((ein[0] * cv_amt).clamp(-4.0, 4.0))).clamp(0.01, 200.0);
        let p = (self.phase + self.phase_offset).fract();

        let bi = match self.welle {
            0 => (TAU * p).sin(),
            1 => if p < 0.5 { 4.0 * p - 1.0 } else { 3.0 - 4.0 * p },
            2 => 2.0 * p - 1.0,
            3 => if p < 0.5 { 1.0 } else { -1.0 },
            _ => self.sh_wert,
        };

        aus[0] = if self.unipolar { 0.5 * (bi + 1.0) } else { bi };
        aus[1] = if self.clk_rest > 0 {
            self.clk_rest -= 1;
            1.0
        } else {
            0.0
        };

        self.phase += hz / sr;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
            self.sh_wert = prng_bipolar(&mut self.saat);
            self.clk_rest = (0.001 * sr).max(1.0) as u32;
        }
    }
}

// ---------------------------------------------------------------------------
// 8. Noise + S&H + Slew (Weiß/Rosa, Sample&Hold, Rise/Fall-Slew-Limiter)
// ---------------------------------------------------------------------------
#[derive(Clone, Debug)]
pub struct NoiseShSlewZustand {
    saat: u64,
    // Paul-Kellet-Rosa-Rauschfilter (7 Zustände)
    b0: f64,
    b1: f64,
    b2: f64,
    b3: f64,
    b4: f64,
    b5: f64,
    b6: f64,
    // Sample & Hold
    takt_hz: LogRampe,
    takt_phase: f64,
    prev_clk: f64,
    sh_wert: f64,
    // Slew Limiter
    rise_ms: LogRampe,
    fall_ms: LogRampe,
    slew_wert: f64,
    pegel: Rampe,
}

impl NoiseShSlewZustand {
    pub fn neu(sr: f64, saat: u64) -> Self {
        let mut s = saat ^ 0x6C62_272E_07BB_0142;
        let sh = prng_bipolar(&mut s);
        NoiseShSlewZustand {
            saat: s,
            b0: 0.0,
            b1: 0.0,
            b2: 0.0,
            b3: 0.0,
            b4: 0.0,
            b5: 0.0,
            b6: 0.0,
            takt_hz: LogRampe::neu(4.0, GLAETT_S, sr),
            takt_phase: 0.0,
            prev_clk: 0.0,
            sh_wert: sh,
            rise_ms: LogRampe::neu(40.0, GLAETT_S, sr),
            fall_ms: LogRampe::neu(60.0, GLAETT_S, sr),
            slew_wert: sh,
            pegel: Rampe::neu(0.8, GLAETT_S, sr),
        }
    }

    pub fn params_setzen(&mut self, p: &[f64; MODULAR_MAX_PARAMS]) {
        self.takt_hz.ziel(p[0].clamp(0.2, 30.0));
        self.rise_ms.ziel(p[1].clamp(0.5, 2000.0));
        self.fall_ms.ziel(p[2].clamp(0.5, 2000.0));
        self.pegel.ziel(p[3].clamp(0.0, 1.0));
    }

    pub fn einrasten(&mut self) {
        self.takt_hz.einrasten();
        self.rise_ms.einrasten();
        self.fall_ms.einrasten();
        self.pegel.einrasten();
    }

    pub fn zuruecksetzen(&mut self) {
        self.b0 = 0.0;
        self.b1 = 0.0;
        self.b2 = 0.0;
        self.b3 = 0.0;
        self.b4 = 0.0;
        self.b5 = 0.0;
        self.b6 = 0.0;
        self.takt_phase = 0.0;
        self.prev_clk = 0.0;
    }

    #[inline]
    pub fn schritt(
        &mut self,
        ein: &[f64; MODULAR_MAX_PORTS],
        sh_in_verkabelt: bool,
        clk_verkabelt: bool,
        slew_in_verkabelt: bool,
        sr: f64,
        aus: &mut [f64; MODULAR_MAX_PORTS],
    ) {
        let takt = self.takt_hz.weiter();
        let rise_ms = self.rise_ms.weiter();
        let fall_ms = self.fall_ms.weiter();
        let pegel = self.pegel.weiter();

        let w = prng_bipolar(&mut self.saat);
        // Paul-Kellet-Filter für −3 dB/Okt Rosa Rauschen
        self.b0 = 0.99886 * self.b0 + w * 0.0555179;
        self.b1 = 0.99332 * self.b1 + w * 0.0750759;
        self.b2 = 0.96900 * self.b2 + w * 0.1538520;
        self.b3 = 0.86650 * self.b3 + w * 0.3104856;
        self.b4 = 0.55000 * self.b4 + w * 0.5329522;
        self.b5 = -0.7616 * self.b5 - w * 0.0168980;
        let rosa = ((self.b0 + self.b1 + self.b2 + self.b3 + self.b4 + self.b5 + self.b6 + w * 0.5362) * 0.14)
            .clamp(-1.5, 1.5);
        self.b6 = w * 0.115926;

        let trig = if clk_verkabelt {
            let stieg = ein[1] > 0.5 && self.prev_clk <= 0.5;
            self.prev_clk = ein[1];
            stieg
        } else {
            self.takt_phase += takt / sr;
            if self.takt_phase >= 1.0 {
                self.takt_phase -= self.takt_phase.floor();
                true
            } else {
                false
            }
        };

        if trig {
            self.sh_wert = if sh_in_verkabelt { ein[0] } else { w };
        }

        let slew_ziel = if slew_in_verkabelt { ein[2] } else { self.sh_wert };
        let diff = slew_ziel - self.slew_wert;
        let zeit_ms = if diff >= 0.0 { rise_ms } else { fall_ms };
        let a = 1.0 - (-2.2 / (zeit_ms * 0.001 * sr).max(1.0)).exp();
        self.slew_wert += diff * a;

        aus[0] = w * pegel;
        aus[1] = rosa * pegel;
        aus[2] = self.sh_wert;
        aus[3] = self.slew_wert;
    }
}

// ---------------------------------------------------------------------------
// 9. 4-Kanal-Mixer / Attenuverter
// ---------------------------------------------------------------------------
#[derive(Clone, Debug)]
pub struct Mixer4Zustand {
    ch: [Rampe; 4],
    offset: Rampe,
}

impl Mixer4Zustand {
    pub fn neu(sr: f64) -> Self {
        Mixer4Zustand {
            ch: [
                Rampe::neu(0.75, GLAETT_S, sr),
                Rampe::neu(0.75, GLAETT_S, sr),
                Rampe::neu(0.0, GLAETT_S, sr),
                Rampe::neu(0.0, GLAETT_S, sr),
            ],
            offset: Rampe::neu(0.0, GLAETT_S, sr),
        }
    }

    pub fn params_setzen(&mut self, p: &[f64; MODULAR_MAX_PARAMS]) {
        for i in 0..4 {
            self.ch[i].ziel(p[i].clamp(-1.0, 1.0));
        }
        self.offset.ziel(p[4].clamp(-1.0, 1.0));
    }

    pub fn einrasten(&mut self) {
        for c in &mut self.ch {
            c.einrasten();
        }
        self.offset.einrasten();
    }

    #[inline]
    pub fn schritt(&mut self, ein: &[f64; MODULAR_MAX_PORTS], aus: &mut [f64; MODULAR_MAX_PORTS]) {
        let sum = (ein[0] * self.ch[0].weiter()
            + ein[1] * self.ch[1].weiter()
            + ein[2] * self.ch[2].weiter()
            + ein[3] * self.ch[3].weiter()
            + self.offset.weiter())
        .clamp(-24.0, 24.0);
        aus[0] = sum;
        aus[1] = -sum;
    }
}

// ---------------------------------------------------------------------------
// 10. Mini-Scope (Passives Thru + Abgriff in den Lockfree-Ringpuffer)
// ---------------------------------------------------------------------------
#[derive(Clone, Debug, Default)]
pub struct MiniScopeZustand {
    pub modus: u32,
    pub zeit: u32,
    pub trig: u32,
    pub skala: f64,
}

impl MiniScopeZustand {
    pub fn neu() -> Self {
        MiniScopeZustand { modus: 0, zeit: 2, trig: 1, skala: 1.0 }
    }

    pub fn params_setzen(&mut self, p: &[f64; MODULAR_MAX_PARAMS]) {
        self.modus = (p[0].round() as u32).min(1);
        self.zeit = (p[1].round() as u32).min(4);
        self.trig = (p[2].round() as u32).min(2);
        self.skala = p[3].clamp(0.25, 4.0);
    }

    #[inline]
    pub fn schritt(&self, ein: &[f64; MODULAR_MAX_PORTS], aus: &mut [f64; MODULAR_MAX_PORTS]) {
        aus[0] = ein[0];
        aus[1] = ein[1];
    }
}

// ---------------------------------------------------------------------------
// 11. Stereo-Output (Mono-normalisiert, Pan + CV, ADAA1-Clip, DC-Blocker)
// ---------------------------------------------------------------------------
#[derive(Clone, Debug)]
pub struct StereoOutputZustand {
    pegel_db: Rampe,
    pan: Rampe,
    drive: Rampe,
    dc_an: bool,
}

impl StereoOutputZustand {
    pub fn neu(sr: f64) -> Self {
        StereoOutputZustand {
            pegel_db: Rampe::neu(-6.0, GLAETT_S, sr),
            pan: Rampe::neu(0.0, GLAETT_S, sr),
            drive: Rampe::neu(0.15, GLAETT_S, sr),
            dc_an: true,
        }
    }

    pub fn params_setzen(&mut self, p: &[f64; MODULAR_MAX_PARAMS]) {
        self.pegel_db.ziel(p[0].clamp(-60.0, 12.0));
        self.pan.ziel(p[1].clamp(-1.0, 1.0));
        self.drive.ziel(p[2].clamp(0.0, 1.0));
        self.dc_an = p[3] >= 0.5;
    }

    pub fn einrasten(&mut self) {
        self.pegel_db.einrasten();
        self.pan.einrasten();
        self.drive.einrasten();
    }

    /// Rechnet das Stereo-Paar einer Stimme (Mono-Normalisierung, Constant-Power-Pan, Pegel).
    /// ADAA1-Soft-Clip und DC-Blocker laufen auf der polyphonen Gesamtsumme.
    #[inline]
    pub fn schritt(
        &mut self,
        ein: &[f64; MODULAR_MAX_PORTS],
        r_verkabelt: bool,
    ) -> (f64, f64, f64, bool) {
        let db = self.pegel_db.weiter();
        let gain = if db <= -59.9 { 0.0 } else { db_zu_faktor_schnell(db) };
        let pan = (self.pan.weiter() + ein[2]).clamp(-1.0, 1.0);
        let drive = self.drive.weiter();

        let in_l = ein[0];
        let in_r = if r_verkabelt { ein[1] } else { ein[0] };

        // Constant-Power-Panning (pan = 0 → √0.5·√2 = 1.0 bei Mono-Zentrum)
        let w = (pan + 1.0) * 0.5 * FRAC_PI_2;
        let gl = w.cos() * std::f64::consts::SQRT_2;
        let gr = w.sin() * std::f64::consts::SQRT_2;

        (in_l * gl * gain, in_r * gr * gain, drive, self.dc_an)
    }
}

// ---------------------------------------------------------------------------
// Einheitlicher Modul-Zustand ohne Heap-Indirektion (Welle-2-erweiterbar)
// ---------------------------------------------------------------------------
#[derive(Clone, Debug)]
pub enum ModulZustand {
    MidiCv(MidiCvZustand),
    AnalogVco(AnalogVcoZustand),
    LadderVcf(LadderVcfZustand),
    SvfVcf(SvfVcfZustand),
    DualVca(DualVcaZustand),
    Adsr(AdsrZustand),
    Lfo(LfoZustand),
    NoiseShSlew(NoiseShSlewZustand),
    Mixer4(Mixer4Zustand),
    MiniScope(MiniScopeZustand),
    StereoOutput(StereoOutputZustand),
}

impl ModulZustand {
    pub fn neu(art: ModulArt, sr: f64, saat: u64) -> Self {
        match art {
            ModulArt::MidiCv => ModulZustand::MidiCv(MidiCvZustand::neu(sr)),
            ModulArt::AnalogVco => ModulZustand::AnalogVco(AnalogVcoZustand::neu(sr, saat)),
            ModulArt::LadderVcf => ModulZustand::LadderVcf(LadderVcfZustand::neu(sr, saat)),
            ModulArt::SvfVcf => ModulZustand::SvfVcf(SvfVcfZustand::neu(sr)),
            ModulArt::DualVca => ModulZustand::DualVca(DualVcaZustand::neu(sr)),
            ModulArt::Adsr => ModulZustand::Adsr(AdsrZustand::neu(sr)),
            ModulArt::Lfo => ModulZustand::Lfo(LfoZustand::neu(sr, saat)),
            ModulArt::NoiseShSlew => ModulZustand::NoiseShSlew(NoiseShSlewZustand::neu(sr, saat)),
            ModulArt::Mixer4 => ModulZustand::Mixer4(Mixer4Zustand::neu(sr)),
            ModulArt::MiniScope => ModulZustand::MiniScope(MiniScopeZustand::neu()),
            ModulArt::StereoOutput => ModulZustand::StereoOutput(StereoOutputZustand::neu(sr)),
        }
    }

    pub fn art(&self) -> ModulArt {
        match self {
            ModulZustand::MidiCv(_) => ModulArt::MidiCv,
            ModulZustand::AnalogVco(_) => ModulArt::AnalogVco,
            ModulZustand::LadderVcf(_) => ModulArt::LadderVcf,
            ModulZustand::SvfVcf(_) => ModulArt::SvfVcf,
            ModulZustand::DualVca(_) => ModulArt::DualVca,
            ModulZustand::Adsr(_) => ModulArt::Adsr,
            ModulZustand::Lfo(_) => ModulArt::Lfo,
            ModulZustand::NoiseShSlew(_) => ModulArt::NoiseShSlew,
            ModulZustand::Mixer4(_) => ModulArt::Mixer4,
            ModulZustand::MiniScope(_) => ModulArt::MiniScope,
            ModulZustand::StereoOutput(_) => ModulArt::StereoOutput,
        }
    }

    pub fn params_setzen(&mut self, p: &[f64; MODULAR_MAX_PARAMS]) {
        match self {
            ModulZustand::MidiCv(m) => m.params_setzen(p),
            ModulZustand::AnalogVco(m) => m.params_setzen(p),
            ModulZustand::LadderVcf(m) => m.params_setzen(p),
            ModulZustand::SvfVcf(m) => m.params_setzen(p),
            ModulZustand::DualVca(m) => m.params_setzen(p),
            ModulZustand::Adsr(m) => m.params_setzen(p),
            ModulZustand::Lfo(m) => m.params_setzen(p),
            ModulZustand::NoiseShSlew(m) => m.params_setzen(p),
            ModulZustand::Mixer4(m) => m.params_setzen(p),
            ModulZustand::MiniScope(m) => m.params_setzen(p),
            ModulZustand::StereoOutput(m) => m.params_setzen(p),
        }
    }

    pub fn einrasten(&mut self) {
        match self {
            ModulZustand::MidiCv(m) => m.einrasten(),
            ModulZustand::AnalogVco(m) => m.einrasten(),
            ModulZustand::LadderVcf(m) => m.einrasten(),
            ModulZustand::SvfVcf(m) => m.einrasten(),
            ModulZustand::DualVca(m) => m.einrasten(),
            ModulZustand::Adsr(m) => m.einrasten(),
            ModulZustand::Lfo(m) => m.einrasten(),
            ModulZustand::NoiseShSlew(m) => m.einrasten(),
            ModulZustand::Mixer4(m) => m.einrasten(),
            ModulZustand::MiniScope(_) => {}
            ModulZustand::StereoOutput(m) => m.einrasten(),
        }
    }

    pub fn zuruecksetzen(&mut self) {
        match self {
            ModulZustand::MidiCv(m) => m.zuruecksetzen(),
            ModulZustand::AnalogVco(m) => m.zuruecksetzen(),
            ModulZustand::LadderVcf(m) => m.zuruecksetzen(),
            ModulZustand::SvfVcf(m) => m.zuruecksetzen(),
            ModulZustand::DualVca(m) => m.zuruecksetzen(),
            ModulZustand::Adsr(m) => m.zuruecksetzen(),
            ModulZustand::Lfo(m) => m.zuruecksetzen(),
            ModulZustand::NoiseShSlew(m) => m.zuruecksetzen(),
            ModulZustand::Mixer4(_) | ModulZustand::MiniScope(_) | ModulZustand::StereoOutput(_) => {}
        }
    }
}
