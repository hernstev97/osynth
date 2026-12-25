//! Hüllkurven (AD, AR, AHD, ADSR, AHDSR), LFOs (7 Wellenformen, Tempo-Sync, Fade, Phase)
//! und Modulations-Matrix für den OSYNTH Sampler (OSY-99).
//!
//! Alles rechnet im Audio-Thread ohne Speicherreservierung in `f64`.
use osynth_modell::{HuellkurvenModus, LfoModus, LfoSyncRate, LfoWelle, ModQuelle, ModZiel, SAMPLER_MOD_SLOTS};

/// Minimale Rampenzeit gegen Klicks (0,3 ms ≈ 14 Samples bei 48 kHz, A).
const MIN_RAMPE_S: f64 = 0.0003;
const MAX_STUECK: usize = 64;

/// Schnelle, hochgenaue `2^x`-Approximation für `x ∈ [-60, 16]` (max. relativer Fehler < 6e-9,
/// branchlos, ohne `libm::floor` und ohne `libm::exp2`).
#[inline(always)]
pub(crate) fn exp2_schnell(x: f64) -> f64 {
    let x = x.clamp(-60.0, 16.0);
    // `x + 64.0 >= 4.0 > 0`, daher ist Integer-Trunkierung exakter Floor ohne `libm::floor`!
    let n = (x + 64.0) as i64 - 64;
    let f = x - n as f64;
    // Tschebyscheff-Polynom Grad 6 auf [0, 1], exakt bei f = 0 (p(0) = 1.0)
    let p = 1.0
        + f * (0.693_147_170_864_982_1
            + f * (0.240_227_204_181_009_98
                + f * (0.055_496_023_564_425_77
                    + f * (0.009_652_195_055_214_868
                        + f * (0.001_269_216_607_631_684_6 + f * 0.000_208_179_150_197_405_47)))));
    let pow2_n = f64::from_bits(((n + 1023) as u64) << 52);
    pow2_n * p
}

/// Schnelle, branchlose `log2(x)`-Approximation für `x > 0` (max. absoluter Fehler < 2e-8,
/// null Divisionen, IEEE-754-Zentrierung auf `[√0.5, √2]`).
#[inline(always)]
fn log2_schnell(x: f64) -> f64 {
    // 0x3FF0_0000_0000_0000 - 0x3FE6_A09E_667F_3BCD (√0.5) = 0x0009_5F61_9980_C433
    const OFF: u64 = 0x0009_5F61_9980_C433;
    let bits = x.to_bits();
    let adj = bits.wrapping_add(OFF);
    let e = ((adj >> 52) as i64 - 1023) as f64;
    let m = f64::from_bits((adj & 0x000F_FFFF_FFFF_FFFF).wrapping_sub(OFF).wrapping_add(0x3FF0_0000_0000_0000));
    let u = m - 1.0;
    // Tschebyscheff-Polynom Grad 9 für log2(1 + u) auf [√0.5 - 1, √2 - 1]
    let p = 1.442_695_003_567_982_9
        + u * (-0.721_347_468_249_551_8
            + u * (0.480_910_753_459_363_5
                + u * (-0.360_693_268_135_591_7
                    + u * (0.287_903_260_926_163_5
                        + u * (-0.239_169_881_400_087_3
                            + u * (0.216_078_225_510_093_15 + u * (-0.205_861_880_494_346_73 + u * 0.123_109_684_676_791_62)))))));
    e + u * p
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn exp2_avx2(x: std::arch::x86_64::__m256d) -> std::arch::x86_64::__m256d {
    use std::arch::x86_64::*;
    let x = _mm256_min_pd(_mm256_max_pd(x, _mm256_set1_pd(-60.0)), _mm256_set1_pd(16.0));
    let n_f = _mm256_floor_pd(x);
    let f = _mm256_sub_pd(x, n_f);
    let mut p = _mm256_set1_pd(0.000_208_179_150_197_405_47);
    p = _mm256_fmadd_pd(p, f, _mm256_set1_pd(0.001_269_216_607_631_684_6));
    p = _mm256_fmadd_pd(p, f, _mm256_set1_pd(0.009_652_195_055_214_868));
    p = _mm256_fmadd_pd(p, f, _mm256_set1_pd(0.055_496_023_564_425_77));
    p = _mm256_fmadd_pd(p, f, _mm256_set1_pd(0.240_227_204_181_009_98));
    p = _mm256_fmadd_pd(p, f, _mm256_set1_pd(0.693_147_170_864_982_1));
    p = _mm256_fmadd_pd(p, f, _mm256_set1_pd(1.0));
    // Exaktes 2^n über IEEE-754-Magic-Bias (n + 1023 in den untersten 12 Bits → << 52)
    let biased = _mm256_add_pd(n_f, _mm256_set1_pd(4_503_599_627_370_496.0 + 1023.0));
    let pow2_n = _mm256_castsi256_pd(_mm256_slli_epi64::<52>(_mm256_castpd_si256(biased)));
    _mm256_mul_pd(pow2_n, p)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn log2_avx2(x: std::arch::x86_64::__m256d) -> std::arch::x86_64::__m256d {
    use std::arch::x86_64::*;
    let off = _mm256_set1_epi64x(0x0009_5F61_9980_C433u64 as i64);
    let mant_mask = _mm256_set1_epi64x(0x000F_FFFF_FFFF_FFFFu64 as i64);
    let one_bits = _mm256_set1_epi64x(0x3FF0_0000_0000_0000u64 as i64);
    let magic_i = _mm256_set1_epi64x(0x4330_0000_0000_0000u64 as i64);
    let magic_sub = _mm256_set1_pd(4_503_599_627_370_496.0 + 1023.0);

    let bits = _mm256_castpd_si256(x);
    let adj = _mm256_add_epi64(bits, off);
    let exp_u64 = _mm256_srli_epi64::<52>(adj);
    let e = _mm256_sub_pd(_mm256_castsi256_pd(_mm256_or_si256(exp_u64, magic_i)), magic_sub);
    let m_bits = _mm256_add_epi64(_mm256_sub_epi64(_mm256_and_si256(adj, mant_mask), off), one_bits);
    let u = _mm256_sub_pd(_mm256_castsi256_pd(m_bits), _mm256_set1_pd(1.0));

    let mut p = _mm256_set1_pd(0.123_109_684_676_791_62);
    p = _mm256_fmadd_pd(p, u, _mm256_set1_pd(-0.205_861_880_494_346_73));
    p = _mm256_fmadd_pd(p, u, _mm256_set1_pd(0.216_078_225_510_093_15));
    p = _mm256_fmadd_pd(p, u, _mm256_set1_pd(-0.239_169_881_400_087_3));
    p = _mm256_fmadd_pd(p, u, _mm256_set1_pd(0.287_903_260_926_163_5));
    p = _mm256_fmadd_pd(p, u, _mm256_set1_pd(-0.360_693_268_135_591_7));
    p = _mm256_fmadd_pd(p, u, _mm256_set1_pd(0.480_910_753_459_363_5));
    p = _mm256_fmadd_pd(p, u, _mm256_set1_pd(-0.721_347_468_249_551_8));
    p = _mm256_fmadd_pd(p, u, _mm256_set1_pd(1.442_695_003_567_982_9));
    _mm256_fmadd_pd(u, p, e)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn pow_stueck_avx2(ts: &[f64], out: &mut [f64], start: f64, span: f64, p: f64, konkav: bool) {
    use std::arch::x86_64::*;
    let m = out.len().min(ts.len());
    let vp = _mm256_set1_pd(p);
    let vstart = _mm256_set1_pd(start);
    let vspan = _mm256_set1_pd(span);
    let vone = _mm256_set1_pd(1.0);
    let vzero = _mm256_setzero_pd();
    let vmin_x = _mm256_set1_pd(1e-15);
    let mut i = 0usize;
    unsafe {
        while i + 4 <= m {
            let t = _mm256_loadu_pd(ts.as_ptr().add(i));
            let x = if konkav { _mm256_sub_pd(vone, t) } else { t };
            let x_safe = _mm256_max_pd(x, vmin_x);
            let mut y = exp2_avx2(_mm256_mul_pd(vp, log2_avx2(x_safe)));
            let mask_zero = _mm256_cmp_pd::<_CMP_LE_OQ>(x, vmin_x);
            let mask_one = _mm256_cmp_pd::<_CMP_GE_OQ>(x, vone);
            y = _mm256_blendv_pd(y, vzero, mask_zero);
            y = _mm256_blendv_pd(y, vone, mask_one);
            let s = if konkav { _mm256_sub_pd(vone, y) } else { y };
            let res = _mm256_fmadd_pd(vspan, s, vstart);
            _mm256_storeu_pd(out.as_mut_ptr().add(i), res);
            i += 4;
        }
    }
    for k in i..m {
        let s = if konkav { 1.0 - pow_schnell(1.0 - ts[k], p) } else { pow_schnell(ts[k], p) };
        out[k] = start + span * s;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn fc_berechnen_avx2(g_cutoff: &[f64], okt: &[f64], fc_out: &mut [f64]) {
    use std::arch::x86_64::*;
    let m = fc_out.len().min(g_cutoff.len()).min(okt.len());
    let vlo_okt = _mm256_set1_pd(-8.0);
    let vhi_okt = _mm256_set1_pd(8.0);
    let vlo_fc = _mm256_set1_pd(20.0);
    let vhi_fc = _mm256_set1_pd(20_000.0);
    let mut i = 0usize;
    unsafe {
        while i + 4 <= m {
            let o = _mm256_min_pd(_mm256_max_pd(_mm256_loadu_pd(okt.as_ptr().add(i)), vlo_okt), vhi_okt);
            let mul = exp2_avx2(o);
            let gc = _mm256_loadu_pd(g_cutoff.as_ptr().add(i));
            let fc = _mm256_min_pd(_mm256_max_pd(_mm256_mul_pd(gc, mul), vlo_fc), vhi_fc);
            _mm256_storeu_pd(fc_out.as_mut_ptr().add(i), fc);
            i += 4;
        }
    }
    for k in i..m {
        fc_out[k] = (g_cutoff[k] * exp2_schnell(okt[k].clamp(-8.0, 8.0))).clamp(20.0, 20_000.0);
    }
}

/// Berechnet `fc_out[i] = (g_cutoff[i] * 2^clamp(okt[i], -8, 8)).clamp(20, 20000)` vektorisiert (AVX2+FMA).
#[inline]
pub(crate) fn fc_aus_oktaven_stueck(g_cutoff: &[f64], okt: &[f64], fc_out: &mut [f64]) {
    let m = fc_out.len().min(g_cutoff.len()).min(okt.len());
    #[cfg(target_arch = "x86_64")]
    if m >= 4 && std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
        // SAFETY: `avx2` und `fma` geprüft; alle Slices haben mindestens Länge `m`.
        unsafe { fc_berechnen_avx2(&g_cutoff[..m], &okt[..m], &mut fc_out[..m]) };
        return;
    }
    for i in 0..m {
        fc_out[i] = (g_cutoff[i] * exp2_schnell(okt[i].clamp(-8.0, 8.0))).clamp(20.0, 20_000.0);
    }
}

/// Schnelle Potenz `x^p` für `x ∈ [0, 1]` und `p ∈ (1, 4]` (max. Fehler < 2e-8, ohne `libm::pow`).
#[inline(always)]
fn pow_schnell(x: f64, p: f64) -> f64 {
    if x <= 1e-15 {
        0.0
    } else if x >= 1.0 {
        1.0
    } else {
        exp2_schnell(p * log2_schnell(x))
    }
}

/// Vorberechnete Kurvenform einer Hüllkurvenphase (spart `(2|k|).exp2()` je Sample).
#[derive(Clone, Copy, Debug)]
pub enum KurveForm {
    Linear,
    QuadKonkav,
    QuadKonvex,
    /// `k < 0`: `1 - (1 - t)^p`, `p = 2^(-2k) ∈ (1, 4]`
    PotenzKonkav(f64),
    /// `k > 0`: `t^p`, `p = 2^(2k) ∈ (1, 4]`
    PotenzKonvex(f64),
}

impl KurveForm {
    #[inline]
    pub fn neu(k: f64) -> Self {
        let k = k.clamp(-1.0, 1.0);
        if k.abs() < 1e-4 {
            KurveForm::Linear
        } else if (k + 0.5).abs() < 1e-4 {
            KurveForm::QuadKonkav
        } else if (k - 0.5).abs() < 1e-4 {
            KurveForm::QuadKonvex
        } else if k < 0.0 {
            KurveForm::PotenzKonkav((2.0 * -k).exp2())
        } else {
            KurveForm::PotenzKonvex((2.0 * k).exp2())
        }
    }

    #[inline(always)]
    pub fn auswerten(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            KurveForm::Linear => t,
            KurveForm::QuadKonkav => {
                let u = 1.0 - t;
                1.0 - u * u
            }
            KurveForm::QuadKonvex => t * t,
            KurveForm::PotenzKonkav(p) => 1.0 - pow_schnell(1.0 - t, p),
            KurveForm::PotenzKonvex(p) => pow_schnell(t, p),
        }
    }
}

/// Laufzeit-Parameter einer Hüllkurve (mit vorberechneten Kurvenexponenten).
#[derive(Clone, Copy, Debug)]
pub struct EnvParam {
    pub modus: HuellkurvenModus,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub decay_ms: f64,
    pub sustain: f64,
    pub release_ms: f64,
    pub vel: f64,
    pub attack_kurve: f64,
    pub decay_kurve: f64,
    pub release_kurve: f64,
    pub attack_form: KurveForm,
    pub decay_form: KurveForm,
    pub release_form: KurveForm,
}

impl Default for EnvParam {
    fn default() -> Self {
        EnvParam {
            modus: HuellkurvenModus::Adsr,
            attack_ms: 0.0,
            hold_ms: 0.0,
            decay_ms: 0.0,
            sustain: 1.0,
            release_ms: 131.0,
            vel: 0.0,
            attack_kurve: 0.0,
            decay_kurve: -0.5,
            release_kurve: -0.5,
            attack_form: KurveForm::Linear,
            decay_form: KurveForm::QuadKonkav,
            release_form: KurveForm::QuadKonkav,
        }
    }
}

impl EnvParam {
    #[inline]
    pub fn set_attack_kurve(&mut self, k: f64) {
        self.attack_kurve = k.clamp(-1.0, 1.0);
        self.attack_form = KurveForm::neu(self.attack_kurve);
    }

    #[inline]
    pub fn set_decay_kurve(&mut self, k: f64) {
        self.decay_kurve = k.clamp(-1.0, 1.0);
        self.decay_form = KurveForm::neu(self.decay_kurve);
    }

    #[inline]
    pub fn set_release_kurve(&mut self, k: f64) {
        self.release_kurve = k.clamp(-1.0, 1.0);
        self.release_form = KurveForm::neu(self.release_kurve);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EnvPhase {
    Aus,
    Attack,
    Hold,
    Decay,
    Sustain,
    Release,
}

/// Klickfreie Multimode-Hüllkurve (AD, AR, AHD, ADSR, AHDSR) mit Kurvenformung.
#[derive(Clone, Copy, Debug)]
pub struct Huellkurve {
    phase: EnvPhase,
    /// Fortschritt 0…1 innerhalb der aktuellen Phase
    fortschritt: f64,
    /// Startpegel der aktuellen Phase (für weiches Retrigger / Release von beliebigem Punkt)
    start_wert: f64,
    /// Aktueller Ausgangswert 0…1
    wert: f64,
}

impl Default for Huellkurve {
    fn default() -> Self {
        Huellkurve { phase: EnvPhase::Aus, fortschritt: 0.0, start_wert: 0.0, wert: 0.0 }
    }
}

/// Wertet eine Kurvenform vektorisierbar über `ts[0..m]` mit affiner Skalierung `start + span * s` aus.
#[inline]
fn kurve_stueck_anwenden(ts: &[f64], out: &mut [f64], start: f64, span: f64, form: KurveForm) {
    let m = out.len();
    match form {
        KurveForm::Linear => {
            for i in 0..m {
                out[i] = start + span * ts[i];
            }
        }
        KurveForm::QuadKonkav => {
            for i in 0..m {
                let u = 1.0 - ts[i];
                out[i] = start + span * (1.0 - u * u);
            }
        }
        KurveForm::QuadKonvex => {
            for i in 0..m {
                let t = ts[i];
                out[i] = start + span * (t * t);
            }
        }
        KurveForm::PotenzKonkav(p) => {
            #[cfg(target_arch = "x86_64")]
            if m >= 4 && std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
                // SAFETY: `avx2` und `fma` geprüft.
                unsafe { pow_stueck_avx2(ts, out, start, span, p, true) };
                return;
            }
            for i in 0..m {
                out[i] = start + span * (1.0 - pow_schnell(1.0 - ts[i], p));
            }
        }
        KurveForm::PotenzKonvex(p) => {
            #[cfg(target_arch = "x86_64")]
            if m >= 4 && std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
                // SAFETY: `avx2` und `fma` geprüft.
                unsafe { pow_stueck_avx2(ts, out, start, span, p, false) };
                return;
            }
            for i in 0..m {
                out[i] = start + span * pow_schnell(ts[i], p);
            }
        }
    }
}

/// Wertet eine Kurvenform für Release vektorisierbar aus: `start * (1 - s)` (bit-identisch zu `schritt`).
#[inline]
fn kurve_stueck_release(ts: &[f64], out: &mut [f64], start: f64, form: KurveForm) {
    let m = out.len();
    match form {
        KurveForm::Linear => {
            for i in 0..m {
                out[i] = start * (1.0 - ts[i]);
            }
        }
        KurveForm::QuadKonkav => {
            for i in 0..m {
                let u = 1.0 - ts[i];
                out[i] = start * (1.0 - (1.0 - u * u));
            }
        }
        KurveForm::QuadKonvex => {
            for i in 0..m {
                let t = ts[i];
                out[i] = start * (1.0 - t * t);
            }
        }
        KurveForm::PotenzKonkav(p) => {
            for i in 0..m {
                out[i] = start * (1.0 - (1.0 - pow_schnell(1.0 - ts[i], p)));
            }
        }
        KurveForm::PotenzKonvex(p) => {
            for i in 0..m {
                out[i] = start * (1.0 - pow_schnell(ts[i], p));
            }
        }
    }
}

impl Huellkurve {
    #[inline]
    pub fn ausloesen(&mut self) {
        self.start_wert = self.wert;
        self.fortschritt = 0.0;
        self.phase = EnvPhase::Attack;
    }

    #[inline]
    pub fn loslassen(&mut self, p: &EnvParam) {
        if self.phase == EnvPhase::Aus || self.phase == EnvPhase::Release {
            return;
        }
        // AD und AHD laufen unabhängig von Note-Off durch ihren Decay
        if matches!(p.modus, HuellkurvenModus::Ad | HuellkurvenModus::Ahd) {
            return;
        }
        self.start_wert = self.wert;
        self.fortschritt = 0.0;
        self.phase = EnvPhase::Release;
    }

    /// Hartes, aber klickfreies schnelles Ausblenden (z. B. Voice-Stealing / All Notes Off).
    #[inline]
    pub fn schnell_aus(&mut self) {
        if self.phase != EnvPhase::Aus {
            self.start_wert = self.wert;
            self.fortschritt = 0.0;
            self.phase = EnvPhase::Release;
        }
    }

    #[inline]
    pub fn zuruecksetzen(&mut self) {
        *self = Self::default();
    }

    #[inline]
    pub fn ist_aus(&self) -> bool {
        self.phase == EnvPhase::Aus
    }

    #[inline]
    pub fn wert(&self) -> f64 {
        self.wert
    }

    #[inline]
    pub fn schritt(&mut self, p: &EnvParam, sr: f64, erzwinge_release_ms: Option<f64>) -> f64 {
        match self.phase {
            EnvPhase::Aus => {
                self.wert = 0.0;
            }
            EnvPhase::Attack => {
                let dauer = (p.attack_ms * 0.001).max(MIN_RAMPE_S);
                self.fortschritt += 1.0 / (dauer * sr);
                if self.fortschritt >= 1.0 {
                    self.wert = 1.0;
                    self.fortschritt = 0.0;
                    self.start_wert = 1.0;
                    self.phase = if p.modus.hat_hold() && p.hold_ms > 0.0 {
                        EnvPhase::Hold
                    } else if p.modus.hat_decay() {
                        EnvPhase::Decay
                    } else {
                        EnvPhase::Sustain
                    };
                } else {
                    let s = p.attack_form.auswerten(self.fortschritt);
                    self.wert = self.start_wert + (1.0 - self.start_wert) * s;
                }
            }
            EnvPhase::Hold => {
                self.wert = 1.0;
                let dauer = (p.hold_ms * 0.001).max(1e-6);
                self.fortschritt += 1.0 / (dauer * sr);
                if self.fortschritt >= 1.0 {
                    self.fortschritt = 0.0;
                    self.start_wert = 1.0;
                    self.phase = if p.modus.hat_decay() { EnvPhase::Decay } else { EnvPhase::Sustain };
                }
            }
            EnvPhase::Decay => {
                let ziel = if p.modus.hat_sustain() { p.sustain.clamp(0.0, 1.0) } else { 0.0 };
                let dauer = (p.decay_ms * 0.001).max(MIN_RAMPE_S);
                self.fortschritt += 1.0 / (dauer * sr);
                if self.fortschritt >= 1.0 {
                    self.wert = ziel;
                    self.fortschritt = 0.0;
                    self.phase = if p.modus.hat_sustain() { EnvPhase::Sustain } else { EnvPhase::Aus };
                } else {
                    let s = p.decay_form.auswerten(self.fortschritt);
                    self.wert = self.start_wert + (ziel - self.start_wert) * s;
                }
            }
            EnvPhase::Sustain => {
                self.wert = if p.modus.hat_sustain() { p.sustain.clamp(0.0, 1.0) } else { 1.0 };
            }
            EnvPhase::Release => {
                let rel_ms = erzwinge_release_ms.unwrap_or(p.release_ms);
                let dauer = (rel_ms * 0.001).max(MIN_RAMPE_S);
                self.fortschritt += 1.0 / (dauer * sr);
                if self.fortschritt >= 1.0 {
                    self.wert = 0.0;
                    self.phase = EnvPhase::Aus;
                } else {
                    let s = p.release_form.auswerten(self.fortschritt);
                    self.wert = self.start_wert * (1.0 - s);
                }
            }
        }
        self.wert
    }

    /// Stückweise Hüllkurven-Berechnung (`out.len() <= 64`) für Amp-Hüllkurve:
    /// bricht ab, sobald `EnvPhase::Aus` erreicht wird, und liefert die Anzahl aktiver Samples.
    /// Bit-identisch zu wiederholtem `schritt()` (exakte Blockgrößen-Invarianz bis Blockgröße 1).
    #[inline]
    pub fn schritt_stueck_amp(&mut self, p: &EnvParam, sr: f64, out: &mut [f64]) -> usize {
        let m = out.len();
        if m == 0 {
            return 0;
        }
        match self.phase {
            EnvPhase::Aus => {
                self.wert = 0.0;
                return 0;
            }
            EnvPhase::Sustain => {
                let w = if p.modus.hat_sustain() { p.sustain.clamp(0.0, 1.0) } else { 1.0 };
                self.wert = w;
                out.fill(w);
                return m;
            }
            EnvPhase::Hold => {
                let dauer = (p.hold_ms * 0.001).max(1e-6);
                let inc = 1.0 / (dauer * sr);
                if self.fortschritt + (m as f64) * inc < 1.0 - 1e-12 {
                    let mut f = self.fortschritt;
                    for _ in 0..m {
                        f += inc;
                    }
                    self.fortschritt = f;
                    self.wert = 1.0;
                    out.fill(1.0);
                    return m;
                }
            }
            EnvPhase::Attack => {
                let dauer = (p.attack_ms * 0.001).max(MIN_RAMPE_S);
                let inc = 1.0 / (dauer * sr);
                if m <= MAX_STUECK && self.fortschritt + (m as f64) * inc < 1.0 - 1e-12 {
                    let mut ts = [0.0f64; MAX_STUECK];
                    let mut f = self.fortschritt;
                    for i in 0..m {
                        f += inc;
                        ts[i] = f;
                    }
                    self.fortschritt = f;
                    kurve_stueck_anwenden(&ts[..m], out, self.start_wert, 1.0 - self.start_wert, p.attack_form);
                    self.wert = out[m - 1];
                    return m;
                }
            }
            EnvPhase::Decay => {
                let dauer = (p.decay_ms * 0.001).max(MIN_RAMPE_S);
                let inc = 1.0 / (dauer * sr);
                if m <= MAX_STUECK && self.fortschritt + (m as f64) * inc < 1.0 - 1e-12 {
                    let ziel = if p.modus.hat_sustain() { p.sustain.clamp(0.0, 1.0) } else { 0.0 };
                    let mut ts = [0.0f64; MAX_STUECK];
                    let mut f = self.fortschritt;
                    for i in 0..m {
                        f += inc;
                        ts[i] = f;
                    }
                    self.fortschritt = f;
                    kurve_stueck_anwenden(&ts[..m], out, self.start_wert, ziel - self.start_wert, p.decay_form);
                    self.wert = out[m - 1];
                    return m;
                }
            }
            EnvPhase::Release => {
                let dauer = (p.release_ms * 0.001).max(MIN_RAMPE_S);
                let inc = 1.0 / (dauer * sr);
                if m <= MAX_STUECK && self.fortschritt + (m as f64) * inc < 1.0 - 1e-12 {
                    let mut ts = [0.0f64; MAX_STUECK];
                    let mut f = self.fortschritt;
                    for i in 0..m {
                        f += inc;
                        ts[i] = f;
                    }
                    self.fortschritt = f;
                    // start_wert * (1 - s), bit-identisch zu `schritt()`
                    kurve_stueck_release(&ts[..m], out, self.start_wert, p.release_form);
                    self.wert = out[m - 1];
                    return m;
                }
            }
        }
        // Phasenübergang innerhalb dieses Stücks: exakte Einzelsample-Schleife
        for i in 0..m {
            let w = self.schritt(p, sr, None);
            if self.phase == EnvPhase::Aus {
                return i;
            }
            out[i] = w;
        }
        m
    }

    /// Stückweise Hüllkurven-Berechnung für Pitch-/Filter-Hüllkurven: füllt alle `out.len()` Werte
    /// und liefert `true`, wenn der Ausgang über das gesamte Stück konstant ist.
    #[inline]
    pub fn schritt_stueck(&mut self, p: &EnvParam, sr: f64, out: &mut [f64]) -> bool {
        let m = out.len();
        if m == 0 {
            return true;
        }
        match self.phase {
            EnvPhase::Aus => {
                self.wert = 0.0;
                out.fill(0.0);
                return true;
            }
            EnvPhase::Sustain => {
                let w = if p.modus.hat_sustain() { p.sustain.clamp(0.0, 1.0) } else { 1.0 };
                self.wert = w;
                out.fill(w);
                return true;
            }
            EnvPhase::Hold => {
                let dauer = (p.hold_ms * 0.001).max(1e-6);
                let inc = 1.0 / (dauer * sr);
                if self.fortschritt + (m as f64) * inc < 1.0 - 1e-12 {
                    let mut f = self.fortschritt;
                    for _ in 0..m {
                        f += inc;
                    }
                    self.fortschritt = f;
                    self.wert = 1.0;
                    out.fill(1.0);
                    return true;
                }
            }
            EnvPhase::Attack => {
                let dauer = (p.attack_ms * 0.001).max(MIN_RAMPE_S);
                let inc = 1.0 / (dauer * sr);
                if m <= MAX_STUECK && self.fortschritt + (m as f64) * inc < 1.0 - 1e-12 {
                    let mut ts = [0.0f64; MAX_STUECK];
                    let mut f = self.fortschritt;
                    for i in 0..m {
                        f += inc;
                        ts[i] = f;
                    }
                    self.fortschritt = f;
                    kurve_stueck_anwenden(&ts[..m], out, self.start_wert, 1.0 - self.start_wert, p.attack_form);
                    self.wert = out[m - 1];
                    return false;
                }
            }
            EnvPhase::Decay => {
                let dauer = (p.decay_ms * 0.001).max(MIN_RAMPE_S);
                let inc = 1.0 / (dauer * sr);
                if m <= MAX_STUECK && self.fortschritt + (m as f64) * inc < 1.0 - 1e-12 {
                    let ziel = if p.modus.hat_sustain() { p.sustain.clamp(0.0, 1.0) } else { 0.0 };
                    let mut ts = [0.0f64; MAX_STUECK];
                    let mut f = self.fortschritt;
                    for i in 0..m {
                        f += inc;
                        ts[i] = f;
                    }
                    self.fortschritt = f;
                    kurve_stueck_anwenden(&ts[..m], out, self.start_wert, ziel - self.start_wert, p.decay_form);
                    self.wert = out[m - 1];
                    return false;
                }
            }
            EnvPhase::Release => {
                let dauer = (p.release_ms * 0.001).max(MIN_RAMPE_S);
                let inc = 1.0 / (dauer * sr);
                if m <= MAX_STUECK && self.fortschritt + (m as f64) * inc < 1.0 - 1e-12 {
                    let mut ts = [0.0f64; MAX_STUECK];
                    let mut f = self.fortschritt;
                    for i in 0..m {
                        f += inc;
                        ts[i] = f;
                    }
                    self.fortschritt = f;
                    kurve_stueck_release(&ts[..m], out, self.start_wert, p.release_form);
                    self.wert = out[m - 1];
                    return false;
                }
            }
        }
        // Phasenübergang innerhalb dieses Stücks
        for i in 0..m {
            out[i] = self.schritt(p, sr, None);
        }
        false
    }
}

/// Laufzeit-Parameter eines LFO.
#[derive(Clone, Copy, Debug)]
pub struct LfoParam {
    pub an: bool,
    pub rate_hz: f64,
    pub sync: bool,
    pub sync_rate: LfoSyncRate,
    pub fade_ms: f64,
    pub phase_grad: f64,
    pub welle: LfoWelle,
    pub bipolar: bool,
    pub modus: LfoModus,
    pub key_trigger: bool,
    pub tiefe: f64,
    pub via: ModQuelle,
    pub ziel: ModZiel,
}

impl Default for LfoParam {
    fn default() -> Self {
        LfoParam {
            an: false,
            rate_hz: 2.0,
            sync: false,
            sync_rate: LfoSyncRate::Viertel,
            fade_ms: 0.0,
            phase_grad: 0.0,
            welle: LfoWelle::Sinus,
            bipolar: true,
            modus: LfoModus::Poly,
            key_trigger: true,
            tiefe: 0.0,
            via: ModQuelle::Aus,
            ziel: ModZiel::Aus,
        }
    }
}

/// Schnelle Sinus-Approximation für `phase ∈ [0, 1)` (Fehler < 1e-3, null `libm::sin`).
#[inline(always)]
fn sin_phase_schnell(phase: f64) -> f64 {
    let x = if phase < 0.5 { phase * 2.0 } else { (phase - 1.0) * 2.0 };
    let y = 4.0 * x * (1.0 - x.abs());
    0.225 * (y * y.abs() - y) + y
}

/// Laufzeit-Zustand eines LFO (Poly je Stimme oder Mono global).
#[derive(Clone, Copy, Debug)]
pub struct LfoZustand {
    phase: f64,
    fade_pos: f64,
    rng: u64,
    zufall_alt: f64,
    zufall_neu: f64,
    pub wert: f64,
}

impl LfoZustand {
    pub fn neu(saat: u64) -> Self {
        let mut s = LfoZustand {
            phase: 0.0,
            fade_pos: 1.0,
            rng: saat.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) | 1,
            zufall_alt: 0.0,
            zufall_neu: 0.0,
            wert: 0.0,
        };
        s.zufall_alt = s.naechster_zufall();
        s.zufall_neu = s.naechster_zufall();
        s
    }

    #[inline(always)]
    fn naechster_zufall(&mut self) -> f64 {
        self.rng = self.rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let u = ((self.rng >> 33) as f64) / ((1u64 << 31) as f64);
        u * 2.0 - 1.0
    }

    #[inline]
    pub fn ausloesen(&mut self, p: &LfoParam) {
        if p.key_trigger {
            self.phase = (p.phase_grad / 360.0).rem_euclid(1.0);
            self.zufall_alt = self.zufall_neu;
            self.zufall_neu = self.naechster_zufall();
        }
        self.fade_pos = if p.fade_ms > 0.5 { 0.0 } else { 1.0 };
    }

    #[inline]
    pub fn schritt(&mut self, p: &LfoParam, sr: f64, bpm: f64, rate_mod_okt: f64) -> f64 {
        if !p.an {
            self.wert = 0.0;
            return 0.0;
        }
        let basis_hz = if p.sync { p.sync_rate.frequenz_hz(bpm) } else { p.rate_hz };
        let hz = if rate_mod_okt.abs() > 1e-6 {
            (basis_hz * exp2_schnell(rate_mod_okt.clamp(-4.0, 4.0))).clamp(0.005, 80.0)
        } else {
            basis_hz.clamp(0.005, 80.0)
        };
        let inc = hz / sr;
        let ph = self.phase;
        let mut w = match p.welle {
            LfoWelle::Sinus => sin_phase_schnell(ph),
            LfoWelle::Dreieck => {
                if ph < 0.25 {
                    ph * 4.0
                } else if ph < 0.75 {
                    2.0 - ph * 4.0
                } else {
                    ph * 4.0 - 4.0
                }
            }
            LfoWelle::SaegeAuf => 2.0 * ph - 1.0,
            LfoWelle::SaegeAb => 1.0 - 2.0 * ph,
            LfoWelle::Rechteck => if ph < 0.5 { 1.0 } else { -1.0 },
            LfoWelle::Zufall => self.zufall_neu,
            LfoWelle::ZufallWeich => {
                // Kosinus-Interpolation zwischen zufall_alt und zufall_neu
                let t = 0.5 - 0.5 * (ph * std::f64::consts::PI).cos();
                self.zufall_alt + (self.zufall_neu - self.zufall_alt) * t
            }
        };
        if !p.bipolar {
            w = 0.5 * (w + 1.0);
        }
        // Fade-In (>0) oder Fade-Out (<0)
        if p.fade_ms > 0.5 {
            self.fade_pos = (self.fade_pos + 1.0 / (p.fade_ms * 0.001 * sr)).min(1.0);
        } else if p.fade_ms < -0.5 {
            self.fade_pos = (self.fade_pos - 1.0 / (-p.fade_ms * 0.001 * sr)).max(0.0);
        } else {
            self.fade_pos = 1.0;
        }
        self.phase += inc;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            if self.phase >= 1.0 {
                self.phase -= (self.phase as u64) as f64;
            }
            self.zufall_alt = self.zufall_neu;
            self.zufall_neu = self.naechster_zufall();
        }
        self.wert = w * self.fade_pos;
        self.wert
    }

    /// Stückweise LFO-Berechnung (`out.len() <= 64`, ohne Rate-Modulation):
    /// zieht `p.welle`, `p.bipolar`, `inc` und `fade` vor die Schleife.
    #[inline]
    pub fn schritt_stueck(&mut self, p: &LfoParam, sr: f64, bpm: f64, out: &mut [f64]) {
        let m = out.len();
        if m == 0 {
            return;
        }
        if !p.an {
            self.wert = 0.0;
            out.fill(0.0);
            return;
        }
        let basis_hz = if p.sync { p.sync_rate.frequenz_hz(bpm) } else { p.rate_hz };
        let inc = basis_hz.clamp(0.005, 80.0) / sr;
        let hat_fade = p.fade_ms.abs() > 0.5;

        // Schnellpfad für die 5 deterministischen Wellenformen ohne Fade (99 % der Fälle)
        if !hat_fade && !matches!(p.welle, LfoWelle::Zufall | LfoWelle::ZufallWeich) {
            self.fade_pos = 1.0;
            let mut ph = self.phase;
            let bipolar = p.bipolar;
            macro_rules! lauf {
                ($f:expr) => {
                    for slot in out.iter_mut() {
                        let mut w: f64 = $f(ph);
                        if !bipolar {
                            w = 0.5 * (w + 1.0);
                        }
                        *slot = w;
                        ph += inc;
                        if ph >= 1.0 {
                            ph -= 1.0;
                            if ph >= 1.0 {
                                ph -= (ph as u64) as f64;
                            }
                            self.zufall_alt = self.zufall_neu;
                            self.zufall_neu = self.naechster_zufall();
                        }
                    }
                };
            }
            match p.welle {
                LfoWelle::Sinus => lauf!(|ph: f64| sin_phase_schnell(ph)),
                LfoWelle::Dreieck => lauf!(|ph: f64| {
                    if ph < 0.25 {
                        ph * 4.0
                    } else if ph < 0.75 {
                        2.0 - ph * 4.0
                    } else {
                        ph * 4.0 - 4.0
                    }
                }),
                LfoWelle::SaegeAuf => lauf!(|ph: f64| 2.0 * ph - 1.0),
                LfoWelle::SaegeAb => lauf!(|ph: f64| 1.0 - 2.0 * ph),
                LfoWelle::Rechteck => lauf!(|ph: f64| if ph < 0.5 { 1.0 } else { -1.0 }),
                LfoWelle::Zufall | LfoWelle::ZufallWeich => unreachable!(),
            }
            self.phase = ph;
            self.wert = out[m - 1];
            return;
        }
        // Allgemeiner Pfad (Zufall / Fade)
        for slot in out.iter_mut() {
            *slot = self.schritt(p, sr, bpm, 0.0);
        }
    }
}

/// Laufzeit-Zustand eines Mod-Matrix-Slots.
#[derive(Clone, Copy, Debug, Default)]
pub struct ModSlotParam {
    pub quelle: ModQuelle,
    pub via: ModQuelle,
    pub ziel: ModZiel,
    pub tiefe: f64,
    pub via_min: f64,
}

/// Aktuelle Werte aller Modulationsquellen für eine Stimme.
#[derive(Clone, Copy, Debug, Default)]
pub struct ModQuellenWerte {
    pub lfo1: f64,
    pub lfo2: f64,
    pub pitch_env: f64,
    pub filter_env: f64,
    pub amp_env: f64,
    pub anschlag: f64,
    pub tonhoehe: f64, // −1…+1 relativ zu C3
    pub pitchbend: f64, // −1…+1
    pub modwheel: f64, // 0…1
    pub aftertouch: f64, // 0…1
    pub expression: f64, // 0…1
    pub zufall: f64, // −1…+1 je Note
}

impl ModQuellenWerte {
    #[inline]
    pub fn wert(&self, q: ModQuelle) -> f64 {
        match q {
            ModQuelle::Aus => 0.0,
            ModQuelle::Lfo1 => self.lfo1,
            ModQuelle::Lfo2 => self.lfo2,
            ModQuelle::PitchEnv => self.pitch_env,
            ModQuelle::FilterEnv => self.filter_env,
            ModQuelle::AmpEnv => self.amp_env,
            ModQuelle::Anschlag => self.anschlag,
            ModQuelle::AnschlagInv => 1.0 - self.anschlag,
            ModQuelle::Tonhoehe => self.tonhoehe,
            ModQuelle::Pitchbend => self.pitchbend,
            ModQuelle::Modwheel => self.modwheel,
            ModQuelle::Aftertouch => self.aftertouch,
            ModQuelle::Expression => self.expression,
            ModQuelle::Zufall => self.zufall,
            ModQuelle::Max => 1.0,
        }
    }
}

/// Aufsummierte Modulations-Versätze aller aktiven Routings (LFO 1/2 + 8 Matrix-Slots).
#[derive(Clone, Copy, Debug, Default)]
pub struct ModSummen {
    /// Halbtöne (±24 HT bei Tiefe 1,0)
    pub pitch_ht: f64,
    /// Oktaven (±5 Okt bei Tiefe 1,0)
    pub filter_cutoff_okt: f64,
    /// Resonanz-Versatz (±1,0)
    pub filter_reso: f64,
    /// Drive-Versatz (±1,0)
    pub filter_drive: f64,
    /// Pegel-Versatz in dB (±24 dB)
    pub amp_db: f64,
    /// Pan-Versatz (±1,0)
    pub amp_pan: f64,
    /// Sample-Start-Versatz (normiert ±1,0)
    pub sample_start: f64,
    /// Sample-Ende-Versatz (normiert ±1,0)
    pub sample_ende: f64,
    /// Loop-Start-Versatz (normiert ±1,0)
    pub loop_start: f64,
    /// Loop-Längen-Versatz (normiert ±1,0)
    pub loop_laenge: f64,
    /// Loop-Positions-Versatz (normiert ±1,0)
    pub loop_pos: f64,
    /// LFO-Rate-Versatz in Oktaven (±4 Okt)
    pub lfo_rate_okt: [f64; 2],
    /// LFO-Tiefe-Skalierung (additiv ±1,0)
    pub lfo_tiefe: [f64; 2],
}

impl ModSummen {
    #[inline]
    fn addieren(&mut self, ziel: ModZiel, v: f64) {
        match ziel {
            ModZiel::Aus => {}
            ModZiel::Pitch => self.pitch_ht += v * 24.0,
            ModZiel::PitchFein => self.pitch_ht += v * 1.0,
            ModZiel::FilterCutoff => self.filter_cutoff_okt += v * 5.0,
            ModZiel::FilterReso => self.filter_reso += v,
            ModZiel::FilterDrive => self.filter_drive += v,
            ModZiel::AmpPegel => self.amp_db += v * 24.0,
            ModZiel::AmpPan => self.amp_pan += v,
            ModZiel::SampleStart => self.sample_start += v,
            ModZiel::SampleEnde => self.sample_ende += v,
            ModZiel::LoopStart => self.loop_start += v,
            ModZiel::LoopLaenge => self.loop_laenge += v,
            ModZiel::LoopPosition => self.loop_pos += v,
            ModZiel::Lfo1Rate => self.lfo_rate_okt[0] += v * 4.0,
            ModZiel::Lfo2Rate => self.lfo_rate_okt[1] += v * 4.0,
            ModZiel::Lfo1Tiefe => self.lfo_tiefe[0] += v,
            ModZiel::Lfo2Tiefe => self.lfo_tiefe[1] += v,
        }
    }
}

/// Bitmasken-Flags aktiver Modulationsziele für schnellen Überspring-Pfad im Stimmen-Loop.
pub const MOD_ZIEL_PITCH: u32 = 1 << 0;
pub const MOD_ZIEL_CUTOFF: u32 = 1 << 1;
pub const MOD_ZIEL_RESO: u32 = 1 << 2;
pub const MOD_ZIEL_DRIVE: u32 = 1 << 3;
pub const MOD_ZIEL_AMP: u32 = 1 << 4;
pub const MOD_ZIEL_PAN: u32 = 1 << 5;
pub const MOD_ZIEL_LOOP: u32 = 1 << 6;
pub const MOD_ZIEL_LFO_TIEFE: u32 = 1 << 7;

#[inline]
pub fn mod_ziel_bit(ziel: ModZiel) -> u32 {
    match ziel {
        ModZiel::Pitch | ModZiel::PitchFein => MOD_ZIEL_PITCH,
        ModZiel::FilterCutoff => MOD_ZIEL_CUTOFF,
        ModZiel::FilterReso => MOD_ZIEL_RESO,
        ModZiel::FilterDrive => MOD_ZIEL_DRIVE,
        ModZiel::AmpPegel => MOD_ZIEL_AMP,
        ModZiel::AmpPan => MOD_ZIEL_PAN,
        ModZiel::LoopStart | ModZiel::LoopLaenge | ModZiel::LoopPosition => MOD_ZIEL_LOOP,
        ModZiel::Lfo1Tiefe | ModZiel::Lfo2Tiefe => MOD_ZIEL_LFO_TIEFE,
        _ => 0,
    }
}

/// Wertet zuerst die belegten Mod-Matrix-Slots und danach die Direkt-Ziele von LFO 1 und LFO 2 aus.
#[inline]
pub fn mod_auswerten(q: &ModQuellenWerte, lfo: &[LfoParam; 2], slots: &[ModSlotParam; SAMPLER_MOD_SLOTS]) -> ModSummen {
    let mut s = ModSummen::default();
    for slot in slots {
        if slot.quelle == ModQuelle::Aus || slot.ziel == ModZiel::Aus {
            continue;
        }
        let src = q.wert(slot.quelle);
        let tiefe = if slot.via == ModQuelle::Aus {
            slot.tiefe
        } else {
            let v = q.wert(slot.via).clamp(0.0, 1.0);
            slot.via_min + (slot.tiefe - slot.via_min) * v
        };
        if tiefe.abs() > 1e-6 {
            s.addieren(slot.ziel, src * tiefe);
        }
    }
    for (idx, lp) in lfo.iter().enumerate() {
        if !lp.an || lp.ziel == ModZiel::Aus {
            continue;
        }
        let src = if idx == 0 { q.lfo1 } else { q.lfo2 };
        let via_faktor = if lp.via == ModQuelle::Aus { 1.0 } else { q.wert(lp.via).clamp(0.0, 1.0) };
        let tiefe = (lp.tiefe + s.lfo_tiefe[idx]) * via_faktor;
        if tiefe.abs() > 1e-6 {
            s.addieren(lp.ziel, src * tiefe);
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kurve_form_und_pow_schnell_exakt() {
        for ki in -20..=20 {
            let k = ki as f64 * 0.05;
            let form = KurveForm::neu(k);
            for ti in 0..=200 {
                let t = ti as f64 / 200.0;
                let ref_w = if k.abs() < 1e-4 {
                    t
                } else if k < 0.0 {
                    1.0 - (1.0 - t).powf((2.0 * -k).exp2())
                } else {
                    t.powf((2.0 * k).exp2())
                };
                let got = form.auswerten(t);
                assert!((got - ref_w).abs() < 5e-7, "k={k} t={t}: got={got} ref={ref_w}");
            }
        }
    }

    #[test]
    fn huellkurve_stueck_identisch_zu_einzelschritt() {
        let mut p = EnvParam::default();
        p.modus = HuellkurvenModus::Ahdsr;
        p.attack_ms = 2.0;
        p.hold_ms = 1.0;
        p.decay_ms = 3.0;
        p.sustain = 0.4;
        p.release_ms = 2.5;
        p.set_attack_kurve(0.3);
        p.set_decay_kurve(-0.3);
        p.set_release_kurve(0.7);
        let sr = 48_000.0;

        let mut e_ref = Huellkurve::default();
        let mut e_st = Huellkurve::default();
        let mut e_amp = Huellkurve::default();
        e_ref.ausloesen();
        e_st.ausloesen();
        e_amp.ausloesen();

        for block in 0..12 {
            if block == 7 {
                e_ref.loslassen(&p);
                e_st.loslassen(&p);
                e_amp.loslassen(&p);
            }
            let mut ref_buf = [0.0f64; 64];
            let mut ref_aktiv = 64usize;
            for i in 0..64 {
                ref_buf[i] = e_ref.schritt(&p, sr, None);
                if e_ref.ist_aus() && ref_aktiv == 64 {
                    ref_aktiv = i;
                }
            }
            let mut st_buf = [0.0f64; 64];
            let _ = e_st.schritt_stueck(&p, sr, &mut st_buf);
            let mut amp_buf = [0.0f64; 64];
            let amp_aktiv = e_amp.schritt_stueck_amp(&p, sr, &mut amp_buf);
            assert_eq!(amp_aktiv, ref_aktiv, "Block {block}: amp_aktiv");
            for i in 0..64 {
                assert!((st_buf[i] - ref_buf[i]).abs() < 1e-14, "Block {block} idx {i}: stueck {} vs {}", st_buf[i], ref_buf[i]);
            }
            for i in 0..amp_aktiv {
                assert!((amp_buf[i] - ref_buf[i]).abs() < 1e-14, "Block {block} idx {i}: amp {} vs {}", amp_buf[i], ref_buf[i]);
            }
        }
    }

    #[test]
    fn lfo_stueck_identisch_zu_einzelschritt() {
        let sr = 48_000.0;
        for welle in LfoWelle::ALLE {
            for &bipolar in &[true, false] {
                let p = LfoParam { an: true, rate_hz: 17.5, welle, bipolar, ..Default::default() };
                let mut l_ref = LfoZustand::neu(123);
                let mut l_st = LfoZustand::neu(123);
                for _ in 0..8 {
                    let mut ref_buf = [0.0f64; 64];
                    for slot in &mut ref_buf {
                        *slot = l_ref.schritt(&p, sr, 128.0, 0.0);
                    }
                    let mut st_buf = [0.0f64; 64];
                    l_st.schritt_stueck(&p, sr, 128.0, &mut st_buf);
                    assert_eq!(st_buf, ref_buf, "{welle:?} bipolar={bipolar}");
                }
            }
        }
    }
}
