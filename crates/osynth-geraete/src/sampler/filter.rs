//! Stimmen-Filter des OSYNTH Samplers (OSY-99): 12 Modelle auf Basis von 64-Bit-TPT-SVF
//! und 4-Pol-ZDF-Ladder mit 2×-Überabtastung + ADAA1-Sättigung bei Drive.
//!
//! Alle Modelle sind blockgrößen-invariant, im Audio-Thread frei von Speicherreservierung und
//! selbstheilend gegen `NaN`/`Inf`.
//!
//! Optimierungen:
//! - Topologie-spezialisierte Koeffizientenberechnung (kombiniert `tan`-Padé + Filter-Normierung
//!   in **einer** Division, ohne überflüssige `sqrt`/Koeffizienten fremder Filtertypen)
//! - 4-Kanal-Gleichschritt-Filterung (AVX2+FMA `f64x4`: 4 Mono-Stimmen oder 2 Stereo-Stimmen
//!   gleichzeitig im selben Register, mit Inline-4-fach-ADAA1 und 4-fach-Koeffizienten)
//! - Stückweise Einzelstimmen-Verarbeitung (`STUECK <= 64`) mit einmaligem `FilterTyp`-Dispatch,
//!   gepaarter `[f64; 2]`-Stereo- bzw. echter 1-Kanal-Mono-Berechnung.
//!
//! Kennzeichnung: Grundformen (LP/HP/BP/Notch/Peak) und Charakter-Benennungen (Sanft/Warm/Fett/
//! Klar/Kantig/Rau) nach Recherche `(B)`; genaue Sättigungs- und Kompensationsfaktoren `(A)`.
use osynth_modell::SamplerFilterTyp;
use std::f64::consts::PI;

/// Maximale interne Stückgröße für Stack-Puffer (null Heap-Allokation).
const MAX_STUECK: usize = 64;
const MAX_OS: usize = MAX_STUECK * 2;

/// Vorberechnete Koeffizienten der Padé-[5/4]-`tanh(u * 0.7) / 0.7`-Skalierung (`0.49 = 0.7²`).
const LAD_MAX_U: f64 = 4.5 / 0.7;
const LAD_CLAMP_Y: f64 = 1.0 / 0.7;
const LAD_P0: f64 = 135_135.0;
const LAD_P1: f64 = 17_325.0 * 0.49;
const LAD_P2: f64 = 378.0 * 0.49 * 0.49;
const LAD_Q1: f64 = 62_370.0 * 0.49;
const LAD_Q2: f64 = 3_150.0 * 0.49 * 0.49;
const LAD_Q3: f64 = 28.0 * 0.49 * 0.49 * 0.49;

/// Zähler und Nenner `(N, D)` der hochgenauen `tan(x)`-Approximation (`tan(x) ≈ N / D`,
/// Halbwinkel + Padé `[3/4]`, max. relativer Fehler < 1e-5 bis 20 kHz), **ohne Division**.
#[inline(always)]
fn tan_nd(x: f64) -> (f64, f64) {
    if x <= 0.785_398_163_397_448_3 {
        let x2 = x * x;
        let n = x * (105.0 - 10.0 * x2);
        let d = 105.0 - x2 * (45.0 - x2);
        (n, d)
    } else {
        let u = 0.5 * x;
        let u2 = u * u;
        let nh = u * (105.0 - 10.0 * u2);
        let dh = 105.0 - u2 * (45.0 - u2);
        let dh2 = dh * dh;
        let n = 2.0 * nh * dh;
        let d = (dh2 - nh * nh).max(1e-6 * dh2);
        (n, d)
    }
}

/// Zähler und Nenner für den 2×-OS-Bereich (`x <= 0.24 * PI < PI/4`, rein branchlos).
#[inline(always)]
fn tan_nd_os(x: f64) -> (f64, f64) {
    let x2 = x * x;
    let n = x * (105.0 - 10.0 * x2);
    let d = 105.0 - x2 * (45.0 - x2);
    (n, d)
}

/// Schnelle, glatte `tanh`-Approximation (Padé `[5/4]`, branchlos für SIMD).
#[inline(always)]
fn tanh_schnell(x: f64) -> f64 {
    let x2 = x * x;
    let x4 = x2 * x2;
    let num = x * ((135_135.0 + 17_325.0 * x2) + 378.0 * x4);
    let den = (135_135.0 + 62_370.0 * x2) + x4 * (3_150.0 + 28.0 * x2);
    let r = num / den;
    if x > 4.5 {
        1.0
    } else if x < -4.5 {
        -1.0
    } else {
        r
    }
}

/// `tanh_schnell(u * 0.7) * (1.0 / 0.7)` direkt auf `u`, Estrin-Schema, branchlos für SIMD.
#[inline(always)]
fn tanh_ladder_1(u: f64) -> f64 {
    let u2 = u * u;
    let u4 = u2 * u2;
    let num = u * ((LAD_P0 + LAD_P1 * u2) + LAD_P2 * u4);
    let den = (LAD_P0 + LAD_Q1 * u2) + u4 * (LAD_Q2 + LAD_Q3 * u2);
    let r = num / den;
    if u > LAD_MAX_U {
        LAD_CLAMP_Y
    } else if u < -LAD_MAX_U {
        -LAD_CLAMP_Y
    } else {
        r
    }
}

#[inline(always)]
fn tanh_ladder_2(u: [f64; 2]) -> [f64; 2] {
    [tanh_ladder_1(u[0]), tanh_ladder_1(u[1])]
}

#[inline(always)]
fn tanh_schnell_2(x: [f64; 2]) -> [f64; 2] {
    [tanh_schnell(x[0]), tanh_schnell(x[1])]
}

/// Spezialisierte Koeffizienten für 2-Pol- und 4-Pol-SVF (genau 1 Division; `sqrt` nur bei `Bp12Sanft`).
#[derive(Clone, Copy, Debug, Default)]
struct SvfKoeff {
    a1: f64,
    a2: f64,
    a3: f64,
    k: f64,
    extra: f64,
}

impl SvfKoeff {
    #[inline(always)]
    fn neu(fc: f64, inv_sr_eff_pi: f64, reso: f64, typ: SamplerFilterTyp, os: bool) -> Self {
        let x = fc * inv_sr_eff_pi;
        let (n, d) = if os { tan_nd_os(x) } else { tan_nd(x) };
        let ist_4pol = matches!(typ, SamplerFilterTyp::Lp24Kantig | SamplerFilterTyp::Hp24Kantig | SamplerFilterTyp::Bp24Kantig);
        let k = if ist_4pol {
            (std::f64::consts::SQRT_2 * (1.0 - reso * 0.88)).max(0.16)
        } else {
            (std::f64::consts::SQRT_2 * (1.0 - reso * 0.955)).max(0.06)
        };
        let d2 = d * d;
        let nd = n * d;
        let n2 = n * n;
        let inv = 1.0 / (d2 + n2 + k * nd);
        let extra = match typ {
            SamplerFilterTyp::Lp12Sanft => 1.0 + 0.12 * reso,
            SamplerFilterTyp::Bp12Sanft => k.sqrt(),
            SamplerFilterTyp::Peak12 => k * (1.0 + reso * 6.0),
            _ => 0.0,
        };
        SvfKoeff { a1: d2 * inv, a2: nd * inv, a3: n2 * inv, k, extra }
    }
}

/// Spezialisierte Koeffizienten für 4-Pol-ZDF-Ladder (kombiniert `tan` + `big_g` + `inv_denom`
/// in **einer einzigen Division**, null `sqrt`).
#[derive(Clone, Copy, Debug, Default)]
struct LadderKoeff {
    big_g: f64,
    omg: f64,
    g2: f64,
    g3: f64,
    k_lad: f64,
    inv_denom: f64,
    fett_mul: f64,
}

impl LadderKoeff {
    #[inline(always)]
    fn neu(fc: f64, inv_sr_eff_pi: f64, reso: f64) -> Self {
        let (n, d) = tan_nd_os(fc * inv_sr_eff_pi);
        let m = d + n;
        let m2 = m * m;
        let m4 = m2 * m2;
        let n2 = n * n;
        let n4 = n2 * n2;
        let k_lad = reso * 3.85;
        let q = m4 + k_lad * n4;
        let inv_p = 1.0 / (m * q);
        let big_g = (n * q) * inv_p;
        let omg = 1.0 - big_g;
        let g2 = big_g * big_g;
        let g3 = g2 * big_g;
        let inv_denom = (m4 * m) * inv_p;
        LadderKoeff { big_g, omg, g2, g3, k_lad, inv_denom, fett_mul: 1.0 + 0.55 * k_lad }
    }
}

#[inline(always)]
fn drive_skalierung(drive: f64) -> (f64, f64) {
    if drive > 1e-4 {
        let gain = 1.0 + drive * 7.0;
        (gain, 1.0 / gain.powf(0.45))
    } else {
        (1.0, 1.0)
    }
}

#[inline(always)]
fn braucht_os(typ: SamplerFilterTyp, drive: f64) -> bool {
    drive > 0.01 || matches!(typ, SamplerFilterTyp::Lp12Rau | SamplerFilterTyp::Lp24Warm | SamplerFilterTyp::Lp24Fett)
}

/// Skalarer ADAA1-Schritt (exakte Referenz & Fallback für Start-/Extrem-/NaN-Fälle).
#[inline(always)]
fn adaa_schritt_skalar(x: f64, x_alt: &mut f64, f1_alt: &mut f64, bereit: &mut bool) -> f64 {
    if !x.is_finite() {
        *x_alt = 0.0;
        *f1_alt = 0.0;
        *bereit = false;
        return 0.0;
    }
    let ax = x.abs();
    let f1 = if ax > 1.0e8 { ax - 1.0 } else { (1.0 + x * x).sqrt() - 1.0 };
    if !*bereit {
        *bereit = true;
        *x_alt = x;
        *f1_alt = f1;
        return if ax > 1.0e8 { x.signum() } else { x / (1.0 + x * x).sqrt() };
    }
    let d = x - *x_alt;
    let y = if d.abs() < 1e-6 {
        let m = 0.5 * (x + *x_alt);
        let am = m.abs();
        if am > 1.0e8 { m.signum() } else { m / (1.0 + m * m).sqrt() }
    } else {
        (f1 - *f1_alt) / d
    };
    if !y.is_finite() {
        *x_alt = 0.0;
        *f1_alt = 0.0;
        *bereit = false;
        return 0.0;
    }
    *x_alt = x;
    *f1_alt = f1;
    y
}

/// Vektorisierbarer Feedforward-ADAA1-Pass über `n <= MAX_OS` Samples eines Kanals (in-place).
#[inline]
fn adaa_pass_konst(buf: &mut [f64], dg: f64, di: f64, x_alt: &mut f64, f1_alt: &mut f64, bereit: &mut bool) {
    let n = buf.len();
    if n == 0 {
        return;
    }
    if !*bereit {
        for slot in buf.iter_mut() {
            *slot = adaa_schritt_skalar(*slot * dg, x_alt, f1_alt, bereit) * di;
        }
        return;
    }
    let mut prev_u = *x_alt;
    let mut prev_f1 = *f1_alt;
    for k in 0..n {
        let u = buf[k] * dg;
        if !(u.abs() <= 1.0e8) {
            *x_alt = prev_u;
            *f1_alt = prev_f1;
            for j in k..n {
                buf[j] = adaa_schritt_skalar(buf[j] * dg, x_alt, f1_alt, bereit) * di;
            }
            return;
        }
        let f1 = (1.0 + u * u).sqrt() - 1.0;
        let d = u - prev_u;
        let y = if d.abs() >= 1e-6 {
            (f1 - prev_f1) / d
        } else {
            let m = 0.5 * (u + prev_u);
            m / (1.0 + m * m).sqrt()
        };
        buf[k] = y * di;
        prev_u = u;
        prev_f1 = f1;
    }
    *x_alt = prev_u;
    *f1_alt = prev_f1;
}

#[inline]
fn adaa_pass_var(buf: &mut [f64], drive: &[f64], x_alt: &mut f64, f1_alt: &mut f64, bereit: &mut bool) {
    let m = drive.len();
    for i in 0..m {
        let d = if drive[i].is_finite() { drive[i].clamp(0.0, 1.0) } else { 0.0 };
        if d > 1e-4 {
            let (dg, di) = drive_skalierung(d);
            buf[2 * i] = adaa_schritt_skalar(buf[2 * i] * dg, x_alt, f1_alt, bereit) * di;
            buf[2 * i + 1] = adaa_schritt_skalar(buf[2 * i + 1] * dg, x_alt, f1_alt, bereit) * di;
        }
    }
}

/// Ein SVF-Schritt (1 Kanal).
#[inline(always)]
fn svf_schritt_1(v0: f64, ic1: &mut f64, ic2: &mut f64, c: SvfKoeff) -> (f64, f64, f64) {
    let v3 = v0 - *ic2;
    let v1 = c.a1 * *ic1 + c.a2 * v3;
    let v2 = *ic2 + c.a2 * *ic1 + c.a3 * v3;
    *ic1 = 2.0 * v1 - *ic1;
    *ic2 = 2.0 * v2 - *ic2;
    if !(*ic1 + *ic2).is_finite() {
        *ic1 = 0.0;
        *ic2 = 0.0;
        return (0.0, 0.0, 0.0);
    }
    let hp = v0 - c.k * v1 - v2;
    (v2, v1, hp)
}

#[inline(always)]
fn svf_rau_schritt_1(v0: f64, ic1: &mut f64, ic2: &mut f64, c: SvfKoeff, s: f64, inv_s: f64) -> (f64, f64, f64) {
    let v3 = v0 - *ic2;
    let v1 = c.a1 * *ic1 + c.a2 * v3;
    let v1_s = tanh_schnell(v1 * s) * inv_s;
    let v2 = *ic2 + c.a2 * *ic1 + c.a3 * v3;
    *ic1 = 2.0 * v1_s - *ic1;
    *ic2 = 2.0 * v2 - *ic2;
    if !(*ic1 + *ic2).is_finite() {
        *ic1 = 0.0;
        *ic2 = 0.0;
        return (0.0, 0.0, 0.0);
    }
    let hp = v0 - c.k * v1_s - v2;
    (v2, v1_s, hp)
}

#[inline(always)]
fn svf_schritt_2(v0: [f64; 2], ic1: &mut [f64; 2], ic2: &mut [f64; 2], c: SvfKoeff) -> ([f64; 2], [f64; 2], [f64; 2]) {
    let v3 = [v0[0] - ic2[0], v0[1] - ic2[1]];
    let v1 = [c.a1 * ic1[0] + c.a2 * v3[0], c.a1 * ic1[1] + c.a2 * v3[1]];
    let v2 = [ic2[0] + c.a2 * ic1[0] + c.a3 * v3[0], ic2[1] + c.a2 * ic1[1] + c.a3 * v3[1]];
    *ic1 = [2.0 * v1[0] - ic1[0], 2.0 * v1[1] - ic1[1]];
    *ic2 = [2.0 * v2[0] - ic2[0], 2.0 * v2[1] - ic2[1]];
    if !(ic1[0] + ic2[0] + ic1[1] + ic2[1]).is_finite() {
        let mut lp = v2;
        let mut bp = v1;
        let mut hp = [v0[0] - c.k * v1[0] - v2[0], v0[1] - c.k * v1[1] - v2[1]];
        for ch in 0..2 {
            if !(ic1[ch] + ic2[ch]).is_finite() {
                ic1[ch] = 0.0;
                ic2[ch] = 0.0;
                lp[ch] = 0.0;
                bp[ch] = 0.0;
                hp[ch] = 0.0;
            }
        }
        return (lp, bp, hp);
    }
    let hp = [v0[0] - c.k * v1[0] - v2[0], v0[1] - c.k * v1[1] - v2[1]];
    (v2, v1, hp)
}

#[inline(always)]
fn svf_rau_schritt_2(v0: [f64; 2], ic1: &mut [f64; 2], ic2: &mut [f64; 2], c: SvfKoeff, s: f64, inv_s: f64) -> ([f64; 2], [f64; 2], [f64; 2]) {
    let v3 = [v0[0] - ic2[0], v0[1] - ic2[1]];
    let v1 = [c.a1 * ic1[0] + c.a2 * v3[0], c.a1 * ic1[1] + c.a2 * v3[1]];
    let t = tanh_schnell_2([v1[0] * s, v1[1] * s]);
    let v1_s = [t[0] * inv_s, t[1] * inv_s];
    let v2 = [ic2[0] + c.a2 * ic1[0] + c.a3 * v3[0], ic2[1] + c.a2 * ic1[1] + c.a3 * v3[1]];
    *ic1 = [2.0 * v1_s[0] - ic1[0], 2.0 * v1_s[1] - ic1[1]];
    *ic2 = [2.0 * v2[0] - ic2[0], 2.0 * v2[1] - ic2[1]];
    if !(ic1[0] + ic2[0] + ic1[1] + ic2[1]).is_finite() {
        let mut lp = v2;
        let mut bp = v1_s;
        let mut hp = [v0[0] - c.k * v1_s[0] - v2[0], v0[1] - c.k * v1_s[1] - v2[1]];
        for ch in 0..2 {
            if !(ic1[ch] + ic2[ch]).is_finite() {
                ic1[ch] = 0.0;
                ic2[ch] = 0.0;
                lp[ch] = 0.0;
                bp[ch] = 0.0;
                hp[ch] = 0.0;
            }
        }
        return (lp, bp, hp);
    }
    let hp = [v0[0] - c.k * v1_s[0] - v2[0], v0[1] - c.k * v1_s[1] - v2[1]];
    (v2, v1_s, hp)
}

#[inline(always)]
fn ladder_schritt_1<const FETT: bool>(x: f64, s0: &mut f64, s1: &mut f64, s2: &mut f64, s3: &mut f64, c: LadderKoeff) -> f64 {
    let big_s = c.g3 * *s0 + c.g2 * *s1 + c.big_g * *s2 + *s3;
    let ein = if FETT { x * c.fett_mul } else { x };
    let u = (ein - c.k_lad * big_s) * c.inv_denom;
    let t0 = *s0 * c.omg;
    let t1 = *s1 * c.omg;
    let t2 = *s2 * c.omg;
    let t3 = *s3 * c.omg;
    let y = tanh_ladder_1(u);
    let o0 = y * c.big_g + t0;
    let o1 = o0 * c.big_g + t1;
    let o2 = o1 * c.big_g + t2;
    let o3 = o2 * c.big_g + t3;
    *s0 = 2.0 * o0 - *s0;
    *s1 = 2.0 * o1 - *s1;
    *s2 = 2.0 * o2 - *s2;
    *s3 = 2.0 * o3 - *s3;
    if !(o3 + *s0 + *s1 + *s2 + *s3).is_finite() {
        *s0 = 0.0;
        *s1 = 0.0;
        *s2 = 0.0;
        *s3 = 0.0;
        return 0.0;
    }
    o3
}

#[inline(always)]
fn ladder_schritt_2<const FETT: bool>(
    x: [f64; 2],
    s0: &mut [f64; 2],
    s1: &mut [f64; 2],
    s2: &mut [f64; 2],
    s3: &mut [f64; 2],
    c: LadderKoeff,
) -> [f64; 2] {
    let big_s = [
        c.g3 * s0[0] + c.g2 * s1[0] + c.big_g * s2[0] + s3[0],
        c.g3 * s0[1] + c.g2 * s1[1] + c.big_g * s2[1] + s3[1],
    ];
    let ein = if FETT { [x[0] * c.fett_mul, x[1] * c.fett_mul] } else { x };
    let u = [(ein[0] - c.k_lad * big_s[0]) * c.inv_denom, (ein[1] - c.k_lad * big_s[1]) * c.inv_denom];
    let t0 = [s0[0] * c.omg, s0[1] * c.omg];
    let t1 = [s1[0] * c.omg, s1[1] * c.omg];
    let t2 = [s2[0] * c.omg, s2[1] * c.omg];
    let t3 = [s3[0] * c.omg, s3[1] * c.omg];
    let y = tanh_ladder_2(u);
    let o0 = [y[0] * c.big_g + t0[0], y[1] * c.big_g + t0[1]];
    let o1 = [o0[0] * c.big_g + t1[0], o0[1] * c.big_g + t1[1]];
    let o2 = [o1[0] * c.big_g + t2[0], o1[1] * c.big_g + t2[1]];
    let o3 = [o2[0] * c.big_g + t3[0], o2[1] * c.big_g + t3[1]];
    *s0 = [2.0 * o0[0] - s0[0], 2.0 * o0[1] - s0[1]];
    *s1 = [2.0 * o1[0] - s1[0], 2.0 * o1[1] - s1[1]];
    *s2 = [2.0 * o2[0] - s2[0], 2.0 * o2[1] - s2[1]];
    *s3 = [2.0 * o3[0] - s3[0], 2.0 * o3[1] - s3[1]];
    if !(o3[0] + s0[0] + s1[0] + s2[0] + s3[0] + o3[1] + s0[1] + s1[1] + s2[1] + s3[1]).is_finite() {
        let mut out = o3;
        for ch in 0..2 {
            if !(o3[ch] + s0[ch] + s1[ch] + s2[ch] + s3[ch]).is_finite() {
                s0[ch] = 0.0;
                s1[ch] = 0.0;
                s2[ch] = 0.0;
                s3[ch] = 0.0;
                out[ch] = 0.0;
            }
        }
        return out;
    }
    o3
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx,fma")]
unsafe fn ladder_loop_mono_fma<const FETT: bool, const KONST: bool>(
    os_l: &[f64],
    aus_l: &mut [f64],
    koeff: &[LadderKoeff],
    s: &mut [[f64; 2]; 4],
    prev_os: &mut [f64; 2],
) {
    let mut s0 = s[0][0];
    let mut s1 = s[1][0];
    let mut s2 = s[2][0];
    let mut s3 = s[3][0];
    let mut po = prev_os[0];
    let m = aus_l.len();
    for i in 0..m {
        let c = if KONST { koeff[0] } else { koeff[i] };
        let y0 = ladder_schritt_1::<FETT>(os_l[2 * i], &mut s0, &mut s1, &mut s2, &mut s3, c);
        let y1 = ladder_schritt_1::<FETT>(os_l[2 * i + 1], &mut s0, &mut s1, &mut s2, &mut s3, c);
        let y = 0.25 * po + 0.5 * y0 + 0.25 * y1;
        po = if y1.is_finite() { y1 } else { 0.0 };
        aus_l[i] = if y.is_finite() { y } else { 0.0 };
    }
    s[0][0] = s0;
    s[1][0] = s1;
    s[2][0] = s2;
    s[3][0] = s3;
    prev_os[0] = po;
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx,fma")]
unsafe fn ladder_loop_stereo_fma<const FETT: bool, const KONST: bool>(
    os_l: &[f64],
    os_r: &[f64],
    aus_l: &mut [f64],
    aus_r: &mut [f64],
    koeff: &[LadderKoeff],
    s: &mut [[f64; 2]; 4],
    prev_os: &mut [f64; 2],
) {
    let mut s0 = s[0];
    let mut s1 = s[1];
    let mut s2 = s[2];
    let mut s3 = s[3];
    let mut po = *prev_os;
    let m = aus_l.len();
    for i in 0..m {
        let c = if KONST { koeff[0] } else { koeff[i] };
        let y0 = ladder_schritt_2::<FETT>([os_l[2 * i], os_r[2 * i]], &mut s0, &mut s1, &mut s2, &mut s3, c);
        let y1 = ladder_schritt_2::<FETT>([os_l[2 * i + 1], os_r[2 * i + 1]], &mut s0, &mut s1, &mut s2, &mut s3, c);
        let y = [0.25 * po[0] + 0.5 * y0[0] + 0.25 * y1[0], 0.25 * po[1] + 0.5 * y0[1] + 0.25 * y1[1]];
        po = [if y1[0].is_finite() { y1[0] } else { 0.0 }, if y1[1].is_finite() { y1[1] } else { 0.0 }];
        aus_l[i] = if y[0].is_finite() { y[0] } else { 0.0 };
        aus_r[i] = if y[1].is_finite() { y[1] } else { 0.0 };
    }
    s[0] = s0;
    s[1] = s1;
    s[2] = s2;
    s[3] = s3;
    *prev_os = po;
}

#[inline]
fn ladder_loop_mono_basis<const FETT: bool, const KONST: bool>(
    os_l: &[f64],
    aus_l: &mut [f64],
    koeff: &[LadderKoeff],
    s: &mut [[f64; 2]; 4],
    prev_os: &mut [f64; 2],
) {
    let mut s0 = s[0][0];
    let mut s1 = s[1][0];
    let mut s2 = s[2][0];
    let mut s3 = s[3][0];
    let mut po = prev_os[0];
    let m = aus_l.len();
    for i in 0..m {
        let c = if KONST { koeff[0] } else { koeff[i] };
        let y0 = ladder_schritt_1::<FETT>(os_l[2 * i], &mut s0, &mut s1, &mut s2, &mut s3, c);
        let y1 = ladder_schritt_1::<FETT>(os_l[2 * i + 1], &mut s0, &mut s1, &mut s2, &mut s3, c);
        let y = 0.25 * po + 0.5 * y0 + 0.25 * y1;
        po = if y1.is_finite() { y1 } else { 0.0 };
        aus_l[i] = if y.is_finite() { y } else { 0.0 };
    }
    s[0][0] = s0;
    s[1][0] = s1;
    s[2][0] = s2;
    s[3][0] = s3;
    prev_os[0] = po;
}

#[inline]
fn ladder_loop_stereo_basis<const FETT: bool, const KONST: bool>(
    os_l: &[f64],
    os_r: &[f64],
    aus_l: &mut [f64],
    aus_r: &mut [f64],
    koeff: &[LadderKoeff],
    s: &mut [[f64; 2]; 4],
    prev_os: &mut [f64; 2],
) {
    let mut s0 = s[0];
    let mut s1 = s[1];
    let mut s2 = s[2];
    let mut s3 = s[3];
    let mut po = *prev_os;
    let m = aus_l.len();
    for i in 0..m {
        let c = if KONST { koeff[0] } else { koeff[i] };
        let y0 = ladder_schritt_2::<FETT>([os_l[2 * i], os_r[2 * i]], &mut s0, &mut s1, &mut s2, &mut s3, c);
        let y1 = ladder_schritt_2::<FETT>([os_l[2 * i + 1], os_r[2 * i + 1]], &mut s0, &mut s1, &mut s2, &mut s3, c);
        let y = [0.25 * po[0] + 0.5 * y0[0] + 0.25 * y1[0], 0.25 * po[1] + 0.5 * y0[1] + 0.25 * y1[1]];
        po = [if y1[0].is_finite() { y1[0] } else { 0.0 }, if y1[1].is_finite() { y1[1] } else { 0.0 }];
        aus_l[i] = if y[0].is_finite() { y[0] } else { 0.0 };
        aus_r[i] = if y[1].is_finite() { y[1] } else { 0.0 };
    }
    s[0] = s0;
    s[1] = s1;
    s[2] = s2;
    s[3] = s3;
    *prev_os = po;
}

#[inline]
fn ladder_loop_mono<const FETT: bool, const KONST: bool>(
    os_l: &[f64],
    aus_l: &mut [f64],
    koeff: &[LadderKoeff],
    s: &mut [[f64; 2]; 4],
    prev_os: &mut [f64; 2],
) {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx") && std::is_x86_feature_detected!("fma") {
        // SAFETY: `avx` und `fma` geprüft.
        unsafe { ladder_loop_mono_fma::<FETT, KONST>(os_l, aus_l, koeff, s, prev_os) };
        return;
    }
    ladder_loop_mono_basis::<FETT, KONST>(os_l, aus_l, koeff, s, prev_os);
}

#[inline]
fn ladder_loop_stereo<const FETT: bool, const KONST: bool>(
    os_l: &[f64],
    os_r: &[f64],
    aus_l: &mut [f64],
    aus_r: &mut [f64],
    koeff: &[LadderKoeff],
    s: &mut [[f64; 2]; 4],
    prev_os: &mut [f64; 2],
) {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx") && std::is_x86_feature_detected!("fma") {
        // SAFETY: `avx` und `fma` geprüft.
        unsafe { ladder_loop_stereo_fma::<FETT, KONST>(os_l, os_r, aus_l, aus_r, koeff, s, prev_os) };
        return;
    }
    ladder_loop_stereo_basis::<FETT, KONST>(os_l, os_r, aus_l, aus_r, koeff, s, prev_os);
}

// =================================================================================================
// 4-Kanal-Gleichschritt-Filterung (AVX2 + FMA): 4 Mono-Stimmen ODER 2 Stereo-Stimmen gleichzeitig!
// =================================================================================================

/// Cutoff-Quelle je Stimme in einem 4-Kanal-Batch.
#[derive(Clone, Copy)]
pub enum BatchFc<'a> {
    Konst(f64),
    Mod(&'a [f64]),
}

/// 4 unabhängige Filterkanäle im SoA-Register-Layout für AVX2 `f64x4`.
#[cfg(target_arch = "x86_64")]
#[derive(Clone, Copy)]
struct Zustand4 {
    svf1_ic1: [f64; 4],
    svf1_ic2: [f64; 4],
    svf2_ic1: [f64; 4],
    svf2_ic2: [f64; 4],
    lad_s: [[f64; 4]; 4],
    adaa_x: [f64; 4],
    adaa_f1: [f64; 4],
    adaa_bereit: [bool; 4],
    prev_in: [f64; 4],
    prev_os: [f64; 4],
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn tanh_schnell_4(x: std::arch::x86_64::__m256d) -> std::arch::x86_64::__m256d {
    use std::arch::x86_64::*;
    let x2 = _mm256_mul_pd(x, x);
    let x4 = _mm256_mul_pd(x2, x2);
    let p_lo = _mm256_fmadd_pd(_mm256_set1_pd(17_325.0), x2, _mm256_set1_pd(135_135.0));
    let num = _mm256_mul_pd(x, _mm256_fmadd_pd(_mm256_set1_pd(378.0), x4, p_lo));
    let q_lo = _mm256_fmadd_pd(_mm256_set1_pd(62_370.0), x2, _mm256_set1_pd(135_135.0));
    let q_hi = _mm256_fmadd_pd(_mm256_set1_pd(28.0), x2, _mm256_set1_pd(3_150.0));
    let den = _mm256_fmadd_pd(q_hi, x4, q_lo);
    let r = _mm256_div_pd(num, den);
    let gt = _mm256_cmp_pd::<_CMP_GT_OQ>(x, _mm256_set1_pd(4.5));
    let lt = _mm256_cmp_pd::<_CMP_LT_OQ>(x, _mm256_set1_pd(-4.5));
    let r1 = _mm256_blendv_pd(r, _mm256_set1_pd(1.0), gt);
    _mm256_blendv_pd(r1, _mm256_set1_pd(-1.0), lt)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn tanh_ladder_4(u: std::arch::x86_64::__m256d) -> std::arch::x86_64::__m256d {
    use std::arch::x86_64::*;
    let u2 = _mm256_mul_pd(u, u);
    let u4 = _mm256_mul_pd(u2, u2);
    let p_lo = _mm256_fmadd_pd(_mm256_set1_pd(LAD_P1), u2, _mm256_set1_pd(LAD_P0));
    let num = _mm256_mul_pd(u, _mm256_fmadd_pd(_mm256_set1_pd(LAD_P2), u4, p_lo));
    let q_lo = _mm256_fmadd_pd(_mm256_set1_pd(LAD_Q1), u2, _mm256_set1_pd(LAD_P0));
    let q_hi = _mm256_fmadd_pd(_mm256_set1_pd(LAD_Q3), u2, _mm256_set1_pd(LAD_Q2));
    let den = _mm256_fmadd_pd(q_hi, u4, q_lo);
    let r = _mm256_div_pd(num, den);
    let gt = _mm256_cmp_pd::<_CMP_GT_OQ>(u, _mm256_set1_pd(LAD_MAX_U));
    let lt = _mm256_cmp_pd::<_CMP_LT_OQ>(u, _mm256_set1_pd(-LAD_MAX_U));
    let r1 = _mm256_blendv_pd(r, _mm256_set1_pd(LAD_CLAMP_Y), gt);
    _mm256_blendv_pd(r1, _mm256_set1_pd(-LAD_CLAMP_Y), lt)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn sanitize_finite_4(x: std::arch::x86_64::__m256d) -> std::arch::x86_64::__m256d {
    use std::arch::x86_64::*;
    let sign = _mm256_set1_pd(-0.0);
    let ax = _mm256_andnot_pd(sign, x);
    let fin = _mm256_cmp_pd::<_CMP_LE_OQ>(ax, _mm256_set1_pd(f64::MAX));
    _mm256_and_pd(x, fin)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn clamp_fc_4(fc: std::arch::x86_64::__m256d, fc_max: std::arch::x86_64::__m256d) -> std::arch::x86_64::__m256d {
    use std::arch::x86_64::*;
    let sign = _mm256_set1_pd(-0.0);
    let fin = _mm256_cmp_pd::<_CMP_LE_OQ>(_mm256_andnot_pd(sign, fc), _mm256_set1_pd(f64::MAX));
    let clamped = _mm256_min_pd(_mm256_max_pd(fc, _mm256_set1_pd(20.0)), fc_max);
    _mm256_blendv_pd(fc_max, clamped, fin)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn adaa_step_4(
    x_raw: std::arch::x86_64::__m256d,
    dg: std::arch::x86_64::__m256d,
    di: std::arch::x86_64::__m256d,
    adaa_x: &mut std::arch::x86_64::__m256d,
    adaa_f1: &mut std::arch::x86_64::__m256d,
    bereit: &mut [bool; 4],
) -> std::arch::x86_64::__m256d {
    use std::arch::x86_64::*;
    let u = _mm256_mul_pd(x_raw, dg);
    let sign = _mm256_set1_pd(-0.0);
    let au = _mm256_andnot_pd(sign, u);
    let ok_range = _mm256_cmp_pd::<_CMP_LE_OQ>(au, _mm256_set1_pd(1.0e8));
    if (bereit[0] & bereit[1] & bereit[2] & bereit[3]) && _mm256_movemask_pd(ok_range) == 0xF {
        let vone = _mm256_set1_pd(1.0);
        let f1 = _mm256_sub_pd(_mm256_sqrt_pd(_mm256_fmadd_pd(u, u, vone)), vone);
        let d = _mm256_sub_pd(u, *adaa_x);
        let d_abs = _mm256_andnot_pd(sign, d);
        let small = _mm256_cmp_pd::<_CMP_LT_OQ>(d_abs, _mm256_set1_pd(1e-6));
        let y = if _mm256_movemask_pd(small) == 0 {
            _mm256_div_pd(_mm256_sub_pd(f1, *adaa_f1), d)
        } else {
            let m = _mm256_mul_pd(_mm256_set1_pd(0.5), _mm256_add_pd(u, *adaa_x));
            let y_mid = _mm256_div_pd(m, _mm256_sqrt_pd(_mm256_fmadd_pd(m, m, vone)));
            let d_safe = _mm256_blendv_pd(d, vone, small);
            let y_div = _mm256_div_pd(_mm256_sub_pd(f1, *adaa_f1), d_safe);
            _mm256_blendv_pd(y_div, y_mid, small)
        };
        *adaa_x = u;
        *adaa_f1 = f1;
        _mm256_mul_pd(y, di)
    } else {
        // Exakter skalarer Fallback für Erst-Sample (`!bereit`) oder Extremwert (`|u| > 1e8` / NaN)
        let mut ua = [0.0f64; 4];
        let mut xa = [0.0f64; 4];
        let mut f1a = [0.0f64; 4];
        let mut dia = [0.0f64; 4];
        let mut out = [0.0f64; 4];
        unsafe {
            _mm256_storeu_pd(ua.as_mut_ptr(), u);
            _mm256_storeu_pd(xa.as_mut_ptr(), *adaa_x);
            _mm256_storeu_pd(f1a.as_mut_ptr(), *adaa_f1);
            _mm256_storeu_pd(dia.as_mut_ptr(), di);
            for ch in 0..4 {
                out[ch] = adaa_schritt_skalar(ua[ch], &mut xa[ch], &mut f1a[ch], &mut bereit[ch]) * dia[ch];
            }
            *adaa_x = _mm256_loadu_pd(xa.as_ptr());
            *adaa_f1 = _mm256_loadu_pd(f1a.as_ptr());
            _mm256_loadu_pd(out.as_ptr())
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn ladder_koeff_4(
    fc: std::arch::x86_64::__m256d,
    inv_sr_eff_pi: std::arch::x86_64::__m256d,
    k_lad: std::arch::x86_64::__m256d,
) -> (
    std::arch::x86_64::__m256d,
    std::arch::x86_64::__m256d,
    std::arch::x86_64::__m256d,
    std::arch::x86_64::__m256d,
    std::arch::x86_64::__m256d,
) {
    use std::arch::x86_64::*;
    let x = _mm256_mul_pd(fc, inv_sr_eff_pi);
    let x2 = _mm256_mul_pd(x, x);
    let n = _mm256_mul_pd(x, _mm256_fnmadd_pd(_mm256_set1_pd(10.0), x2, _mm256_set1_pd(105.0)));
    let d = _mm256_fnmadd_pd(x2, _mm256_sub_pd(_mm256_set1_pd(45.0), x2), _mm256_set1_pd(105.0));
    let m = _mm256_add_pd(d, n);
    let m2 = _mm256_mul_pd(m, m);
    let m4 = _mm256_mul_pd(m2, m2);
    let n2 = _mm256_mul_pd(n, n);
    let n4 = _mm256_mul_pd(n2, n2);
    let q = _mm256_fmadd_pd(k_lad, n4, m4);
    let inv_p = _mm256_div_pd(_mm256_set1_pd(1.0), _mm256_mul_pd(m, q));
    let big_g = _mm256_mul_pd(_mm256_mul_pd(n, q), inv_p);
    let omg = _mm256_sub_pd(_mm256_set1_pd(1.0), big_g);
    let g2 = _mm256_mul_pd(big_g, big_g);
    let g3 = _mm256_mul_pd(g2, big_g);
    let inv_denom = _mm256_mul_pd(_mm256_mul_pd(m4, m), inv_p);
    (big_g, omg, g2, g3, inv_denom)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn svf_koeff_4<const OS: bool>(
    fc: std::arch::x86_64::__m256d,
    inv_sr_eff_pi: std::arch::x86_64::__m256d,
    k: std::arch::x86_64::__m256d,
) -> (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d, std::arch::x86_64::__m256d) {
    use std::arch::x86_64::*;
    let x = _mm256_mul_pd(fc, inv_sr_eff_pi);
    let (n, d) = if OS {
        let x2 = _mm256_mul_pd(x, x);
        let n = _mm256_mul_pd(x, _mm256_fnmadd_pd(_mm256_set1_pd(10.0), x2, _mm256_set1_pd(105.0)));
        let d = _mm256_fnmadd_pd(x2, _mm256_sub_pd(_mm256_set1_pd(45.0), x2), _mm256_set1_pd(105.0));
        (n, d)
    } else {
        let half_mask = _mm256_cmp_pd::<_CMP_GT_OQ>(x, _mm256_set1_pd(0.785_398_163_397_448_3));
        let u = _mm256_blendv_pd(x, _mm256_mul_pd(x, _mm256_set1_pd(0.5)), half_mask);
        let u2 = _mm256_mul_pd(u, u);
        let nh = _mm256_mul_pd(u, _mm256_fnmadd_pd(_mm256_set1_pd(10.0), u2, _mm256_set1_pd(105.0)));
        let dh = _mm256_fnmadd_pd(u2, _mm256_sub_pd(_mm256_set1_pd(45.0), u2), _mm256_set1_pd(105.0));
        if _mm256_movemask_pd(half_mask) == 0 {
            (nh, dh)
        } else {
            let dh2 = _mm256_mul_pd(dh, dh);
            let n_hi = _mm256_mul_pd(_mm256_set1_pd(2.0), _mm256_mul_pd(nh, dh));
            let d_hi = _mm256_max_pd(_mm256_fnmadd_pd(nh, nh, dh2), _mm256_mul_pd(_mm256_set1_pd(1e-6), dh2));
            (_mm256_blendv_pd(nh, n_hi, half_mask), _mm256_blendv_pd(dh, d_hi, half_mask))
        }
    };
    let d2 = _mm256_mul_pd(d, d);
    let nd = _mm256_mul_pd(n, d);
    let n2 = _mm256_mul_pd(n, n);
    let den = _mm256_fmadd_pd(k, nd, _mm256_add_pd(d2, n2));
    let inv = _mm256_div_pd(_mm256_set1_pd(1.0), den);
    (_mm256_mul_pd(d2, inv), _mm256_mul_pd(nd, inv), _mm256_mul_pd(n2, inv))
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn ladder_step_4<const FETT: bool>(
    x: std::arch::x86_64::__m256d,
    s0: &mut std::arch::x86_64::__m256d,
    s1: &mut std::arch::x86_64::__m256d,
    s2: &mut std::arch::x86_64::__m256d,
    s3: &mut std::arch::x86_64::__m256d,
    big_g: std::arch::x86_64::__m256d,
    omg: std::arch::x86_64::__m256d,
    g2: std::arch::x86_64::__m256d,
    g3: std::arch::x86_64::__m256d,
    k_lad: std::arch::x86_64::__m256d,
    inv_denom: std::arch::x86_64::__m256d,
    fett_mul: std::arch::x86_64::__m256d,
) -> std::arch::x86_64::__m256d {
    use std::arch::x86_64::*;
    let big_s = _mm256_fmadd_pd(g3, *s0, _mm256_fmadd_pd(g2, *s1, _mm256_fmadd_pd(big_g, *s2, *s3)));
    let ein = if FETT { _mm256_mul_pd(x, fett_mul) } else { x };
    let u = _mm256_mul_pd(_mm256_fnmadd_pd(k_lad, big_s, ein), inv_denom);
    let t0 = _mm256_mul_pd(*s0, omg);
    let t1 = _mm256_mul_pd(*s1, omg);
    let t2 = _mm256_mul_pd(*s2, omg);
    let t3 = _mm256_mul_pd(*s3, omg);
    let y = unsafe { tanh_ladder_4(u) };
    let o0 = _mm256_fmadd_pd(y, big_g, t0);
    let o1 = _mm256_fmadd_pd(o0, big_g, t1);
    let o2 = _mm256_fmadd_pd(o1, big_g, t2);
    let o3 = _mm256_fmadd_pd(o2, big_g, t3);
    let v2 = _mm256_set1_pd(2.0);
    *s0 = _mm256_fmsub_pd(v2, o0, *s0);
    *s1 = _mm256_fmsub_pd(v2, o1, *s1);
    *s2 = _mm256_fmsub_pd(v2, o2, *s2);
    *s3 = _mm256_fmsub_pd(v2, o3, *s3);
    let chk = _mm256_add_pd(_mm256_add_pd(_mm256_add_pd(*s0, *s1), _mm256_add_pd(*s2, *s3)), o3);
    let fin = _mm256_cmp_pd::<_CMP_LE_OQ>(_mm256_andnot_pd(_mm256_set1_pd(-0.0), chk), _mm256_set1_pd(f64::MAX));
    if _mm256_movemask_pd(fin) != 0xF {
        *s0 = _mm256_and_pd(*s0, fin);
        *s1 = _mm256_and_pd(*s1, fin);
        *s2 = _mm256_and_pd(*s2, fin);
        *s3 = _mm256_and_pd(*s3, fin);
        return _mm256_and_pd(o3, fin);
    }
    o3
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn svf_step_4(
    v0: std::arch::x86_64::__m256d,
    ic1: &mut std::arch::x86_64::__m256d,
    ic2: &mut std::arch::x86_64::__m256d,
    a1: std::arch::x86_64::__m256d,
    a2: std::arch::x86_64::__m256d,
    a3: std::arch::x86_64::__m256d,
    k: std::arch::x86_64::__m256d,
) -> (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d, std::arch::x86_64::__m256d) {
    use std::arch::x86_64::*;
    let v3 = _mm256_sub_pd(v0, *ic2);
    let v1 = _mm256_fmadd_pd(a1, *ic1, _mm256_mul_pd(a2, v3));
    let v2 = _mm256_fmadd_pd(a3, v3, _mm256_fmadd_pd(a2, *ic1, *ic2));
    let two = _mm256_set1_pd(2.0);
    *ic1 = _mm256_fmsub_pd(two, v1, *ic1);
    *ic2 = _mm256_fmsub_pd(two, v2, *ic2);
    let chk = _mm256_add_pd(*ic1, *ic2);
    let fin = _mm256_cmp_pd::<_CMP_LE_OQ>(_mm256_andnot_pd(_mm256_set1_pd(-0.0), chk), _mm256_set1_pd(f64::MAX));
    let hp = _mm256_sub_pd(_mm256_fnmadd_pd(k, v1, v0), v2);
    if _mm256_movemask_pd(fin) != 0xF {
        *ic1 = _mm256_and_pd(*ic1, fin);
        *ic2 = _mm256_and_pd(*ic2, fin);
        return (_mm256_and_pd(v2, fin), _mm256_and_pd(v1, fin), _mm256_and_pd(hp, fin));
    }
    (v2, v1, hp)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn svf_rau_step_4(
    v0: std::arch::x86_64::__m256d,
    ic1: &mut std::arch::x86_64::__m256d,
    ic2: &mut std::arch::x86_64::__m256d,
    a1: std::arch::x86_64::__m256d,
    a2: std::arch::x86_64::__m256d,
    a3: std::arch::x86_64::__m256d,
    k: std::arch::x86_64::__m256d,
    s: std::arch::x86_64::__m256d,
    inv_s: std::arch::x86_64::__m256d,
) -> (std::arch::x86_64::__m256d, std::arch::x86_64::__m256d, std::arch::x86_64::__m256d) {
    use std::arch::x86_64::*;
    let v3 = _mm256_sub_pd(v0, *ic2);
    let v1 = _mm256_fmadd_pd(a1, *ic1, _mm256_mul_pd(a2, v3));
    let v1_s = _mm256_mul_pd(unsafe { tanh_schnell_4(_mm256_mul_pd(v1, s)) }, inv_s);
    let v2 = _mm256_fmadd_pd(a3, v3, _mm256_fmadd_pd(a2, *ic1, *ic2));
    let two = _mm256_set1_pd(2.0);
    *ic1 = _mm256_fmsub_pd(two, v1_s, *ic1);
    *ic2 = _mm256_fmsub_pd(two, v2, *ic2);
    let chk = _mm256_add_pd(*ic1, *ic2);
    let fin = _mm256_cmp_pd::<_CMP_LE_OQ>(_mm256_andnot_pd(_mm256_set1_pd(-0.0), chk), _mm256_set1_pd(f64::MAX));
    let hp = _mm256_sub_pd(_mm256_fnmadd_pd(k, v1_s, v0), v2);
    if _mm256_movemask_pd(fin) != 0xF {
        *ic1 = _mm256_and_pd(*ic1, fin);
        *ic2 = _mm256_and_pd(*ic2, fin);
        return (_mm256_and_pd(v2, fin), _mm256_and_pd(v1_s, fin), _mm256_and_pd(hp, fin));
    }
    (v2, v1_s, hp)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn prozess_4kanal_ladder_avx2<const FETT: bool, const DRIVE: bool, const MOD_FC: bool>(
    z: &mut Zustand4,
    x4: &mut [[f64; 4]],
    fc4: &[[f64; 4]],
    fc_konst: [f64; 4],
    reso: f64,
    dg: f64,
    di: f64,
    sr: f64,
) {
    use std::arch::x86_64::*;
    let sr_eff = sr * 2.0;
    let inv_sr_eff_pi = _mm256_set1_pd(PI / sr_eff);
    let fc_max = _mm256_set1_pd((sr * 0.48).min(20_000.0));
    let k_lad = _mm256_set1_pd(reso * 3.85);
    let fett_mul = _mm256_set1_pd(1.0 + 0.55 * reso * 3.85);
    let v_dg = _mm256_set1_pd(dg);
    let v_di = _mm256_set1_pd(di);
    let vhalf = _mm256_set1_pd(0.5);
    let vqtr = _mm256_set1_pd(0.25);

    unsafe {
        let mut s0 = _mm256_loadu_pd(z.lad_s[0].as_ptr());
        let mut s1 = _mm256_loadu_pd(z.lad_s[1].as_ptr());
        let mut s2 = _mm256_loadu_pd(z.lad_s[2].as_ptr());
        let mut s3 = _mm256_loadu_pd(z.lad_s[3].as_ptr());
        let mut prev_in = _mm256_loadu_pd(z.prev_in.as_ptr());
        let mut prev_os = _mm256_loadu_pd(z.prev_os.as_ptr());
        let mut adaa_x = _mm256_loadu_pd(z.adaa_x.as_ptr());
        let mut adaa_f1 = _mm256_loadu_pd(z.adaa_f1.as_ptr());

        let (mut big_g, mut omg, mut g2, mut g3, mut inv_denom) = if !MOD_FC {
            let fc0 = clamp_fc_4(_mm256_loadu_pd(fc_konst.as_ptr()), fc_max);
            ladder_koeff_4(fc0, inv_sr_eff_pi, k_lad)
        } else {
            let z0 = _mm256_setzero_pd();
            (z0, z0, z0, z0, z0)
        };

        let m = x4.len();
        for i in 0..m {
            if MOD_FC {
                let fc = clamp_fc_4(_mm256_loadu_pd(fc4.get_unchecked(i).as_ptr()), fc_max);
                (big_g, omg, g2, g3, inv_denom) = ladder_koeff_4(fc, inv_sr_eff_pi, k_lad);
            }
            let x = sanitize_finite_4(_mm256_loadu_pd(x4.get_unchecked(i).as_ptr()));
            let mid = _mm256_mul_pd(vhalf, _mm256_add_pd(prev_in, x));
            prev_in = x;
            let (in0, in1) = if DRIVE {
                let a0 = adaa_step_4(mid, v_dg, v_di, &mut adaa_x, &mut adaa_f1, &mut z.adaa_bereit);
                let a1 = adaa_step_4(x, v_dg, v_di, &mut adaa_x, &mut adaa_f1, &mut z.adaa_bereit);
                (a0, a1)
            } else {
                (mid, x)
            };
            let y0 = ladder_step_4::<FETT>(in0, &mut s0, &mut s1, &mut s2, &mut s3, big_g, omg, g2, g3, k_lad, inv_denom, fett_mul);
            let y1 = ladder_step_4::<FETT>(in1, &mut s0, &mut s1, &mut s2, &mut s3, big_g, omg, g2, g3, k_lad, inv_denom, fett_mul);
            let y = _mm256_fmadd_pd(vqtr, prev_os, _mm256_fmadd_pd(vhalf, y0, _mm256_mul_pd(vqtr, y1)));
            prev_os = sanitize_finite_4(y1);
            _mm256_storeu_pd(x4.get_unchecked_mut(i).as_mut_ptr(), sanitize_finite_4(y));
        }

        _mm256_storeu_pd(z.lad_s[0].as_mut_ptr(), s0);
        _mm256_storeu_pd(z.lad_s[1].as_mut_ptr(), s1);
        _mm256_storeu_pd(z.lad_s[2].as_mut_ptr(), s2);
        _mm256_storeu_pd(z.lad_s[3].as_mut_ptr(), s3);
        _mm256_storeu_pd(z.prev_in.as_mut_ptr(), prev_in);
        _mm256_storeu_pd(z.prev_os.as_mut_ptr(), prev_os);
        _mm256_storeu_pd(z.adaa_x.as_mut_ptr(), adaa_x);
        _mm256_storeu_pd(z.adaa_f1.as_mut_ptr(), adaa_f1);
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn prozess_4kanal_svf_avx2<const OS: bool, const DRIVE: bool, const MOD_FC: bool>(
    z: &mut Zustand4,
    x4: &mut [[f64; 4]],
    fc4: &[[f64; 4]],
    fc_konst: [f64; 4],
    typ: SamplerFilterTyp,
    reso: f64,
    drive: f64,
    dg: f64,
    di: f64,
    sr: f64,
) {
    use std::arch::x86_64::*;
    let sr_eff = if OS { sr * 2.0 } else { sr };
    let inv_sr_eff_pi = _mm256_set1_pd(PI / sr_eff);
    let fc_max = _mm256_set1_pd((sr * if OS { 0.48 } else { 0.47 }).min(20_000.0));
    let ist_4pol = matches!(typ, SamplerFilterTyp::Lp24Kantig | SamplerFilterTyp::Hp24Kantig | SamplerFilterTyp::Bp24Kantig);
    let k_val = if ist_4pol {
        (std::f64::consts::SQRT_2 * (1.0 - reso * 0.88)).max(0.16)
    } else {
        (std::f64::consts::SQRT_2 * (1.0 - reso * 0.955)).max(0.06)
    };
    let vk = _mm256_set1_pd(k_val);
    let v_extra = _mm256_set1_pd(match typ {
        SamplerFilterTyp::Lp12Sanft => 1.0 + 0.12 * reso,
        SamplerFilterTyp::Bp12Sanft => k_val.sqrt(),
        SamplerFilterTyp::Peak12 => k_val * (1.0 + reso * 6.0),
        _ => 1.0,
    });
    let v_dg = _mm256_set1_pd(dg);
    let v_di = _mm256_set1_pd(di);
    let vhalf = _mm256_set1_pd(0.5);
    let vqtr = _mm256_set1_pd(0.25);

    unsafe {
        let mut ic1 = _mm256_loadu_pd(z.svf1_ic1.as_ptr());
        let mut ic2 = _mm256_loadu_pd(z.svf1_ic2.as_ptr());
        let mut ic1_2 = _mm256_loadu_pd(z.svf2_ic1.as_ptr());
        let mut ic2_2 = _mm256_loadu_pd(z.svf2_ic2.as_ptr());
        let mut prev_in = _mm256_loadu_pd(z.prev_in.as_ptr());
        let mut prev_os = _mm256_loadu_pd(z.prev_os.as_ptr());
        let mut adaa_x = _mm256_loadu_pd(z.adaa_x.as_ptr());
        let mut adaa_f1 = _mm256_loadu_pd(z.adaa_f1.as_ptr());

        let (mut a1, mut a2, mut a3) = if !MOD_FC {
            let fc0 = clamp_fc_4(_mm256_loadu_pd(fc_konst.as_ptr()), fc_max);
            svf_koeff_4::<OS>(fc0, inv_sr_eff_pi, vk)
        } else {
            let z0 = _mm256_setzero_pd();
            (z0, z0, z0)
        };

        let m = x4.len();
        macro_rules! lauf_4 {
            ($kern:expr) => {
                for i in 0..m {
                    if MOD_FC {
                        let fc = clamp_fc_4(_mm256_loadu_pd(fc4.get_unchecked(i).as_ptr()), fc_max);
                        (a1, a2, a3) = svf_koeff_4::<OS>(fc, inv_sr_eff_pi, vk);
                    }
                    let x = sanitize_finite_4(_mm256_loadu_pd(x4.get_unchecked(i).as_ptr()));
                    if OS {
                        let mid = _mm256_mul_pd(vhalf, _mm256_add_pd(prev_in, x));
                        prev_in = x;
                        let (in0, in1) = if DRIVE {
                            let d0 = adaa_step_4(mid, v_dg, v_di, &mut adaa_x, &mut adaa_f1, &mut z.adaa_bereit);
                            let d1 = adaa_step_4(x, v_dg, v_di, &mut adaa_x, &mut adaa_f1, &mut z.adaa_bereit);
                            (d0, d1)
                        } else {
                            (mid, x)
                        };
                        let y0: __m256d = $kern(in0, a1, a2, a3);
                        let y1: __m256d = $kern(in1, a1, a2, a3);
                        let y = _mm256_fmadd_pd(vqtr, prev_os, _mm256_fmadd_pd(vhalf, y0, _mm256_mul_pd(vqtr, y1)));
                        prev_os = sanitize_finite_4(y1);
                        _mm256_storeu_pd(x4.get_unchecked_mut(i).as_mut_ptr(), sanitize_finite_4(y));
                    } else {
                        prev_in = x;
                        let y: __m256d = sanitize_finite_4($kern(x, a1, a2, a3));
                        prev_os = y;
                        _mm256_storeu_pd(x4.get_unchecked_mut(i).as_mut_ptr(), y);
                    }
                }
            };
        }

        match typ {
            SamplerFilterTyp::Lp12Sanft => {
                let s_val = if OS { 1.25 + 0.5 * drive } else { 1.25 };
                let vs = _mm256_set1_pd(s_val);
                let vis = _mm256_set1_pd(1.0 / s_val);
                lauf_4!(|v, a1, a2, a3| _mm256_mul_pd(svf_rau_step_4(v, &mut ic1, &mut ic2, a1, a2, a3, vk, vs, vis).0, v_extra));
            }
            SamplerFilterTyp::Lp12Rau => {
                let s_val = 2.4 + 2.5 * drive;
                let vs = _mm256_set1_pd(s_val);
                let vis = _mm256_set1_pd(1.0 / s_val);
                lauf_4!(|v, a1, a2, a3| svf_rau_step_4(v, &mut ic1, &mut ic2, a1, a2, a3, vk, vs, vis).0);
            }
            SamplerFilterTyp::Lp12Klar => {
                lauf_4!(|v, a1, a2, a3| svf_step_4(v, &mut ic1, &mut ic2, a1, a2, a3, vk).0);
            }
            SamplerFilterTyp::Lp24Kantig => {
                lauf_4!(|v, a1, a2, a3| {
                    let lp1 = svf_step_4(v, &mut ic1, &mut ic2, a1, a2, a3, vk).0;
                    svf_step_4(lp1, &mut ic1_2, &mut ic2_2, a1, a2, a3, vk).0
                });
            }
            SamplerFilterTyp::Hp12Klar => {
                lauf_4!(|v, a1, a2, a3| svf_step_4(v, &mut ic1, &mut ic2, a1, a2, a3, vk).2);
            }
            SamplerFilterTyp::Hp24Kantig => {
                lauf_4!(|v, a1, a2, a3| {
                    let hp1 = svf_step_4(v, &mut ic1, &mut ic2, a1, a2, a3, vk).2;
                    svf_step_4(hp1, &mut ic1_2, &mut ic2_2, a1, a2, a3, vk).2
                });
            }
            SamplerFilterTyp::Bp12Sanft => {
                lauf_4!(|v, a1, a2, a3| _mm256_mul_pd(svf_step_4(v, &mut ic1, &mut ic2, a1, a2, a3, vk).1, v_extra));
            }
            SamplerFilterTyp::Bp24Kantig => {
                lauf_4!(|v, a1, a2, a3| {
                    let bp1 = svf_step_4(v, &mut ic1, &mut ic2, a1, a2, a3, vk).1;
                    _mm256_mul_pd(svf_step_4(bp1, &mut ic1_2, &mut ic2_2, a1, a2, a3, vk).1, vk)
                });
            }
            SamplerFilterTyp::Notch12 => {
                lauf_4!(|v, a1, a2, a3| {
                    let (lp, _, hp) = svf_step_4(v, &mut ic1, &mut ic2, a1, a2, a3, vk);
                    _mm256_add_pd(lp, hp)
                });
            }
            SamplerFilterTyp::Peak12 => {
                lauf_4!(|v, a1, a2, a3| {
                    let (lp, bp, hp) = svf_step_4(v, &mut ic1, &mut ic2, a1, a2, a3, vk);
                    _mm256_fmadd_pd(bp, v_extra, _mm256_add_pd(lp, hp))
                });
            }
            SamplerFilterTyp::Lp24Warm | SamplerFilterTyp::Lp24Fett => {}
        }

        _mm256_storeu_pd(z.svf1_ic1.as_mut_ptr(), ic1);
        _mm256_storeu_pd(z.svf1_ic2.as_mut_ptr(), ic2);
        _mm256_storeu_pd(z.svf2_ic1.as_mut_ptr(), ic1_2);
        _mm256_storeu_pd(z.svf2_ic2.as_mut_ptr(), ic2_2);
        _mm256_storeu_pd(z.prev_in.as_mut_ptr(), prev_in);
        _mm256_storeu_pd(z.prev_os.as_mut_ptr(), prev_os);
        _mm256_storeu_pd(z.adaa_x.as_mut_ptr(), adaa_x);
        _mm256_storeu_pd(z.adaa_f1.as_mut_ptr(), adaa_f1);
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn dispatch_4kanal_avx2(
    z: &mut Zustand4,
    x4: &mut [[f64; 4]],
    fc4: &[[f64; 4]],
    fc_konst: [f64; 4],
    mod_fc: bool,
    typ: SamplerFilterTyp,
    reso: f64,
    drive: f64,
    sr: f64,
) {
    let os = braucht_os(typ, drive);
    let drv = drive > 1e-4;
    let (dg, di) = drive_skalierung(drive);
    unsafe {
        match typ {
            SamplerFilterTyp::Lp24Warm => match (drv, mod_fc) {
                (false, false) => prozess_4kanal_ladder_avx2::<false, false, false>(z, x4, fc4, fc_konst, reso, dg, di, sr),
                (false, true) => prozess_4kanal_ladder_avx2::<false, false, true>(z, x4, fc4, fc_konst, reso, dg, di, sr),
                (true, false) => prozess_4kanal_ladder_avx2::<false, true, false>(z, x4, fc4, fc_konst, reso, dg, di, sr),
                (true, true) => prozess_4kanal_ladder_avx2::<false, true, true>(z, x4, fc4, fc_konst, reso, dg, di, sr),
            },
            SamplerFilterTyp::Lp24Fett => match (drv, mod_fc) {
                (false, false) => prozess_4kanal_ladder_avx2::<true, false, false>(z, x4, fc4, fc_konst, reso, dg, di, sr),
                (false, true) => prozess_4kanal_ladder_avx2::<true, false, true>(z, x4, fc4, fc_konst, reso, dg, di, sr),
                (true, false) => prozess_4kanal_ladder_avx2::<true, true, false>(z, x4, fc4, fc_konst, reso, dg, di, sr),
                (true, true) => prozess_4kanal_ladder_avx2::<true, true, true>(z, x4, fc4, fc_konst, reso, dg, di, sr),
            },
            _ => match (os, drv, mod_fc) {
                (false, _, false) => prozess_4kanal_svf_avx2::<false, false, false>(z, x4, fc4, fc_konst, typ, reso, 0.0, 1.0, 1.0, sr),
                (false, _, true) => prozess_4kanal_svf_avx2::<false, false, true>(z, x4, fc4, fc_konst, typ, reso, 0.0, 1.0, 1.0, sr),
                (true, false, false) => prozess_4kanal_svf_avx2::<true, false, false>(z, x4, fc4, fc_konst, typ, reso, drive, dg, di, sr),
                (true, false, true) => prozess_4kanal_svf_avx2::<true, false, true>(z, x4, fc4, fc_konst, typ, reso, drive, dg, di, sr),
                (true, true, false) => prozess_4kanal_svf_avx2::<true, true, false>(z, x4, fc4, fc_konst, typ, reso, drive, dg, di, sr),
                (true, true, true) => prozess_4kanal_svf_avx2::<true, true, true>(z, x4, fc4, fc_konst, typ, reso, drive, dg, di, sr),
            },
        }
    }
}

/// Filtert **4 unabhängige Mono-Stimmen gleichzeitig** in einem AVX2+FMA-`f64x4`-Pass
/// (oder sauberem portablen Fallback auf Plattformen ohne AVX2+FMA). Null Heap-Allokation!
#[inline]
pub fn prozess_4mono(
    f: [&mut StereoFilter; 4],
    bufs: [&mut [f64]; 4],
    typ: SamplerFilterTyp,
    fc: [BatchFc<'_>; 4],
    reso: f64,
    drive: f64,
    sr: f64,
) {
    let m = bufs[0].len().min(bufs[1].len()).min(bufs[2].len()).min(bufs[3].len());
    if m == 0 {
        return;
    }
    let reso = if reso.is_finite() { reso.clamp(0.0, 1.0) } else { 0.0 };
    let drive = if drive.is_finite() { drive.clamp(0.0, 1.0) } else { 0.0 };
    let sr = if sr.is_finite() { sr.max(1000.0) } else { 48_000.0 };

    #[cfg(target_arch = "x86_64")]
    if m <= MAX_STUECK && std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
        let mut z = Zustand4 {
            svf1_ic1: [f[0].svf1_ic1[0], f[1].svf1_ic1[0], f[2].svf1_ic1[0], f[3].svf1_ic1[0]],
            svf1_ic2: [f[0].svf1_ic2[0], f[1].svf1_ic2[0], f[2].svf1_ic2[0], f[3].svf1_ic2[0]],
            svf2_ic1: [f[0].svf2_ic1[0], f[1].svf2_ic1[0], f[2].svf2_ic1[0], f[3].svf2_ic1[0]],
            svf2_ic2: [f[0].svf2_ic2[0], f[1].svf2_ic2[0], f[2].svf2_ic2[0], f[3].svf2_ic2[0]],
            lad_s: [
                [f[0].ladder_s[0][0], f[1].ladder_s[0][0], f[2].ladder_s[0][0], f[3].ladder_s[0][0]],
                [f[0].ladder_s[1][0], f[1].ladder_s[1][0], f[2].ladder_s[1][0], f[3].ladder_s[1][0]],
                [f[0].ladder_s[2][0], f[1].ladder_s[2][0], f[2].ladder_s[2][0], f[3].ladder_s[2][0]],
                [f[0].ladder_s[3][0], f[1].ladder_s[3][0], f[2].ladder_s[3][0], f[3].ladder_s[3][0]],
            ],
            adaa_x: [f[0].adaa_x_alt[0], f[1].adaa_x_alt[0], f[2].adaa_x_alt[0], f[3].adaa_x_alt[0]],
            adaa_f1: [f[0].adaa_f1_alt[0], f[1].adaa_f1_alt[0], f[2].adaa_f1_alt[0], f[3].adaa_f1_alt[0]],
            adaa_bereit: [f[0].adaa_bereit[0], f[1].adaa_bereit[0], f[2].adaa_bereit[0], f[3].adaa_bereit[0]],
            prev_in: [f[0].prev_in[0], f[1].prev_in[0], f[2].prev_in[0], f[3].prev_in[0]],
            prev_os: [f[0].prev_os[0], f[1].prev_os[0], f[2].prev_os[0], f[3].prev_os[0]],
        };
        let mut x4 = [[0.0f64; 4]; MAX_STUECK];
        for i in 0..m {
            x4[i] = [bufs[0][i], bufs[1][i], bufs[2][i], bufs[3][i]];
        }
        let mod_fc = fc.iter().any(|c| matches!(c, BatchFc::Mod(_)));
        let mut fc4 = [[0.0f64; 4]; MAX_STUECK];
        let mut fc_konst = [0.0f64; 4];
        if mod_fc {
            for i in 0..m {
                fc4[i] = [
                    match fc[0] { BatchFc::Konst(v) => v, BatchFc::Mod(s) => s[i] },
                    match fc[1] { BatchFc::Konst(v) => v, BatchFc::Mod(s) => s[i] },
                    match fc[2] { BatchFc::Konst(v) => v, BatchFc::Mod(s) => s[i] },
                    match fc[3] { BatchFc::Konst(v) => v, BatchFc::Mod(s) => s[i] },
                ];
            }
        } else {
            for k in 0..4 {
                fc_konst[k] = match fc[k] { BatchFc::Konst(v) => v, BatchFc::Mod(s) => s[0] };
            }
        }
        // SAFETY: `avx2` und `fma` geprüft; `m <= MAX_STUECK`.
        unsafe {
            dispatch_4kanal_avx2(&mut z, &mut x4[..m], &fc4[..m], fc_konst, mod_fc, typ, reso, drive, sr);
        }
        for i in 0..m {
            bufs[0][i] = x4[i][0];
            bufs[1][i] = x4[i][1];
            bufs[2][i] = x4[i][2];
            bufs[3][i] = x4[i][3];
        }
        for k in 0..4 {
            f[k].svf1_ic1[0] = z.svf1_ic1[k];
            f[k].svf1_ic2[0] = z.svf1_ic2[k];
            f[k].svf2_ic1[0] = z.svf2_ic1[k];
            f[k].svf2_ic2[0] = z.svf2_ic2[k];
            f[k].ladder_s[0][0] = z.lad_s[0][k];
            f[k].ladder_s[1][0] = z.lad_s[1][k];
            f[k].ladder_s[2][0] = z.lad_s[2][k];
            f[k].ladder_s[3][0] = z.lad_s[3][k];
            f[k].adaa_x_alt[0] = z.adaa_x[k];
            f[k].adaa_f1_alt[0] = z.adaa_f1[k];
            f[k].adaa_bereit[0] = z.adaa_bereit[k];
            f[k].prev_in[0] = z.prev_in[k];
            f[k].prev_os[0] = z.prev_os[k];
        }
        return;
    }

    for k in 0..4 {
        match fc[k] {
            BatchFc::Konst(v) => f[k].prozess_mono_konst(&mut bufs[k][..m], typ, v, reso, drive, sr),
            BatchFc::Mod(s) => f[k].prozess_mono_mod(&mut bufs[k][..m], typ, &s[..m], reso, None, drive, None, sr),
        }
    }
}

/// Filtert **2 unabhängige Stereo-Stimmen (= 4 Kanäle `[V0_L, V0_R, V1_L, V1_R]`) gleichzeitig**
/// in einem AVX2+FMA-`f64x4`-Pass. Null Heap-Allokation!
#[inline]
pub fn prozess_2stereo(
    f0: &mut StereoFilter,
    f1: &mut StereoFilter,
    l0: &mut [f64],
    r0: &mut [f64],
    l1: &mut [f64],
    r1: &mut [f64],
    typ: SamplerFilterTyp,
    fc0: BatchFc<'_>,
    fc1: BatchFc<'_>,
    reso: f64,
    drive: f64,
    sr: f64,
) {
    let m = l0.len().min(r0.len()).min(l1.len()).min(r1.len());
    if m == 0 {
        return;
    }
    let reso = if reso.is_finite() { reso.clamp(0.0, 1.0) } else { 0.0 };
    let drive = if drive.is_finite() { drive.clamp(0.0, 1.0) } else { 0.0 };
    let sr = if sr.is_finite() { sr.max(1000.0) } else { 48_000.0 };

    #[cfg(target_arch = "x86_64")]
    if m <= MAX_STUECK && std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
        let mut z = Zustand4 {
            svf1_ic1: [f0.svf1_ic1[0], f0.svf1_ic1[1], f1.svf1_ic1[0], f1.svf1_ic1[1]],
            svf1_ic2: [f0.svf1_ic2[0], f0.svf1_ic2[1], f1.svf1_ic2[0], f1.svf1_ic2[1]],
            svf2_ic1: [f0.svf2_ic1[0], f0.svf2_ic1[1], f1.svf2_ic1[0], f1.svf2_ic1[1]],
            svf2_ic2: [f0.svf2_ic2[0], f0.svf2_ic2[1], f1.svf2_ic2[0], f1.svf2_ic2[1]],
            lad_s: [
                [f0.ladder_s[0][0], f0.ladder_s[0][1], f1.ladder_s[0][0], f1.ladder_s[0][1]],
                [f0.ladder_s[1][0], f0.ladder_s[1][1], f1.ladder_s[1][0], f1.ladder_s[1][1]],
                [f0.ladder_s[2][0], f0.ladder_s[2][1], f1.ladder_s[2][0], f1.ladder_s[2][1]],
                [f0.ladder_s[3][0], f0.ladder_s[3][1], f1.ladder_s[3][0], f1.ladder_s[3][1]],
            ],
            adaa_x: [f0.adaa_x_alt[0], f0.adaa_x_alt[1], f1.adaa_x_alt[0], f1.adaa_x_alt[1]],
            adaa_f1: [f0.adaa_f1_alt[0], f0.adaa_f1_alt[1], f1.adaa_f1_alt[0], f1.adaa_f1_alt[1]],
            adaa_bereit: [f0.adaa_bereit[0], f0.adaa_bereit[1], f1.adaa_bereit[0], f1.adaa_bereit[1]],
            prev_in: [f0.prev_in[0], f0.prev_in[1], f1.prev_in[0], f1.prev_in[1]],
            prev_os: [f0.prev_os[0], f0.prev_os[1], f1.prev_os[0], f1.prev_os[1]],
        };
        let mut x4 = [[0.0f64; 4]; MAX_STUECK];
        for i in 0..m {
            x4[i] = [l0[i], r0[i], l1[i], r1[i]];
        }
        let mod_fc = matches!(fc0, BatchFc::Mod(_)) || matches!(fc1, BatchFc::Mod(_));
        let mut fc4 = [[0.0f64; 4]; MAX_STUECK];
        let mut fc_konst = [0.0f64; 4];
        if mod_fc {
            for i in 0..m {
                let a = match fc0 { BatchFc::Konst(v) => v, BatchFc::Mod(s) => s[i] };
                let b = match fc1 { BatchFc::Konst(v) => v, BatchFc::Mod(s) => s[i] };
                fc4[i] = [a, a, b, b];
            }
        } else {
            let a = match fc0 { BatchFc::Konst(v) => v, BatchFc::Mod(s) => s[0] };
            let b = match fc1 { BatchFc::Konst(v) => v, BatchFc::Mod(s) => s[0] };
            fc_konst = [a, a, b, b];
        }
        // SAFETY: `avx2` und `fma` geprüft; `m <= MAX_STUECK`.
        unsafe {
            dispatch_4kanal_avx2(&mut z, &mut x4[..m], &fc4[..m], fc_konst, mod_fc, typ, reso, drive, sr);
        }
        for i in 0..m {
            l0[i] = x4[i][0];
            r0[i] = x4[i][1];
            l1[i] = x4[i][2];
            r1[i] = x4[i][3];
        }
        f0.svf1_ic1 = [z.svf1_ic1[0], z.svf1_ic1[1]];
        f0.svf1_ic2 = [z.svf1_ic2[0], z.svf1_ic2[1]];
        f0.svf2_ic1 = [z.svf2_ic1[0], z.svf2_ic1[1]];
        f0.svf2_ic2 = [z.svf2_ic2[0], z.svf2_ic2[1]];
        f0.ladder_s[0] = [z.lad_s[0][0], z.lad_s[0][1]];
        f0.ladder_s[1] = [z.lad_s[1][0], z.lad_s[1][1]];
        f0.ladder_s[2] = [z.lad_s[2][0], z.lad_s[2][1]];
        f0.ladder_s[3] = [z.lad_s[3][0], z.lad_s[3][1]];
        f0.adaa_x_alt = [z.adaa_x[0], z.adaa_x[1]];
        f0.adaa_f1_alt = [z.adaa_f1[0], z.adaa_f1[1]];
        f0.adaa_bereit = [z.adaa_bereit[0], z.adaa_bereit[1]];
        f0.prev_in = [z.prev_in[0], z.prev_in[1]];
        f0.prev_os = [z.prev_os[0], z.prev_os[1]];

        f1.svf1_ic1 = [z.svf1_ic1[2], z.svf1_ic1[3]];
        f1.svf1_ic2 = [z.svf1_ic2[2], z.svf1_ic2[3]];
        f1.svf2_ic1 = [z.svf2_ic1[2], z.svf2_ic1[3]];
        f1.svf2_ic2 = [z.svf2_ic2[2], z.svf2_ic2[3]];
        f1.ladder_s[0] = [z.lad_s[0][2], z.lad_s[0][3]];
        f1.ladder_s[1] = [z.lad_s[1][2], z.lad_s[1][3]];
        f1.ladder_s[2] = [z.lad_s[2][2], z.lad_s[2][3]];
        f1.ladder_s[3] = [z.lad_s[3][2], z.lad_s[3][3]];
        f1.adaa_x_alt = [z.adaa_x[2], z.adaa_x[3]];
        f1.adaa_f1_alt = [z.adaa_f1[2], z.adaa_f1[3]];
        f1.adaa_bereit = [z.adaa_bereit[2], z.adaa_bereit[3]];
        f1.prev_in = [z.prev_in[2], z.prev_in[3]];
        f1.prev_os = [z.prev_os[2], z.prev_os[3]];
        return;
    }

    match fc0 {
        BatchFc::Konst(v) => f0.prozess_stereo_konst(&mut l0[..m], &mut r0[..m], typ, v, reso, drive, sr),
        BatchFc::Mod(s) => f0.prozess_stereo_mod(&mut l0[..m], &mut r0[..m], typ, &s[..m], reso, None, drive, None, sr),
    }
    match fc1 {
        BatchFc::Konst(v) => f1.prozess_stereo_konst(&mut l1[..m], &mut r1[..m], typ, v, reso, drive, sr),
        BatchFc::Mod(s) => f1.prozess_stereo_mod(&mut l1[..m], &mut r1[..m], typ, &s[..m], reso, None, drive, None, sr),
    }
}

/// Stereo-/Mono-Filter für eine Sampler-Stimme in gepaartem SoA-Layout (`[f64; 2]`).
/// Für Mono-Samples rechnet `prozess_mono_*` ausschließlich Spur 0 (halbe Filter-Last!).
#[derive(Clone, Copy, Debug)]
pub struct StereoFilter {
    svf1_ic1: [f64; 2],
    svf1_ic2: [f64; 2],
    svf2_ic1: [f64; 2],
    svf2_ic2: [f64; 2],
    ladder_s: [[f64; 2]; 4],
    adaa_x_alt: [f64; 2],
    adaa_f1_alt: [f64; 2],
    adaa_bereit: [bool; 2],
    prev_in: [f64; 2],
    prev_os: [f64; 2],
    cache_typ: u8,
    cache_fc: f64,
    cache_sr_os: f64,
    cache_reso: f64,
    cache_svf: SvfKoeff,
    cache_lad: LadderKoeff,
    cache_drive: f64,
    cache_drive_gain: f64,
    cache_drive_inv: f64,
}

impl Default for StereoFilter {
    fn default() -> Self {
        StereoFilter {
            svf1_ic1: [0.0; 2],
            svf1_ic2: [0.0; 2],
            svf2_ic1: [0.0; 2],
            svf2_ic2: [0.0; 2],
            ladder_s: [[0.0; 2]; 4],
            adaa_x_alt: [0.0; 2],
            adaa_f1_alt: [0.0; 2],
            adaa_bereit: [false; 2],
            prev_in: [0.0; 2],
            prev_os: [0.0; 2],
            cache_typ: 255,
            cache_fc: -1.0,
            cache_sr_os: -1.0,
            cache_reso: -1.0,
            cache_svf: SvfKoeff::default(),
            cache_lad: LadderKoeff::default(),
            cache_drive: -1.0,
            cache_drive_gain: 1.0,
            cache_drive_inv: 1.0,
        }
    }
}

impl StereoFilter {
    pub fn zuruecksetzen(&mut self) {
        self.svf1_ic1 = [0.0; 2];
        self.svf1_ic2 = [0.0; 2];
        self.svf2_ic1 = [0.0; 2];
        self.svf2_ic2 = [0.0; 2];
        self.ladder_s = [[0.0; 2]; 4];
        self.adaa_x_alt = [0.0; 2];
        self.adaa_f1_alt = [0.0; 2];
        self.adaa_bereit = [false; 2];
        self.prev_in = [0.0; 2];
        self.prev_os = [0.0; 2];
    }

    #[inline(always)]
    fn cache_drive_holen(&mut self, drive: f64) -> (f64, f64) {
        if (drive - self.cache_drive).abs() > 1e-9 {
            self.cache_drive = drive;
            let (dg, di) = drive_skalierung(drive);
            self.cache_drive_gain = dg;
            self.cache_drive_inv = di;
        }
        (self.cache_drive_gain, self.cache_drive_inv)
    }

    #[inline(always)]
    fn cache_ladder_holen(&mut self, fc: f64, sr_eff: f64, reso: f64) -> LadderKoeff {
        let typ_id = 100u8;
        if self.cache_typ != typ_id
            || (fc - self.cache_fc).abs() > 1e-6
            || (sr_eff - self.cache_sr_os).abs() > 1e-6
            || (reso - self.cache_reso).abs() > 1e-6
        {
            self.cache_typ = typ_id;
            self.cache_fc = fc;
            self.cache_sr_os = sr_eff;
            self.cache_reso = reso;
            self.cache_lad = LadderKoeff::neu(fc, PI / sr_eff, reso);
        }
        self.cache_lad
    }

    #[inline(always)]
    fn cache_svf_holen(&mut self, fc: f64, sr_eff: f64, reso: f64, typ: SamplerFilterTyp, os: bool) -> SvfKoeff {
        let typ_id = typ as u8;
        if self.cache_typ != typ_id
            || (fc - self.cache_fc).abs() > 1e-6
            || (sr_eff - self.cache_sr_os).abs() > 1e-6
            || (reso - self.cache_reso).abs() > 1e-6
        {
            self.cache_typ = typ_id;
            self.cache_fc = fc;
            self.cache_sr_os = sr_eff;
            self.cache_reso = reso;
            self.cache_svf = SvfKoeff::neu(fc, PI / sr_eff, reso, typ, os);
        }
        self.cache_svf
    }

    #[inline]
    pub fn schritt(&mut self, l: f64, r: f64, typ: SamplerFilterTyp, cutoff_hz: f64, reso: f64, drive: f64, sr: f64) -> (f64, f64) {
        let mut bl = [l];
        let mut br = [r];
        self.prozess_stereo_konst(&mut bl, &mut br, typ, cutoff_hz, reso, drive, sr);
        (bl[0], br[0])
    }

    #[inline]
    pub fn prozess_stereo_konst(&mut self, buf_l: &mut [f64], buf_r: &mut [f64], typ: SamplerFilterTyp, cutoff_hz: f64, reso: f64, drive: f64, sr: f64) {
        let n = buf_l.len().min(buf_r.len());
        let cutoff_hz = if cutoff_hz.is_finite() { cutoff_hz } else { 20_000.0 };
        let reso = if reso.is_finite() { reso.clamp(0.0, 1.0) } else { 0.0 };
        let drive = if drive.is_finite() { drive.clamp(0.0, 1.0) } else { 0.0 };
        let sr = if sr.is_finite() { sr.max(1000.0) } else { 48_000.0 };
        let os = braucht_os(typ, drive);
        let sr_eff = if os { sr * 2.0 } else { sr };
        let fc = cutoff_hz.clamp(20.0, (sr * if os { 0.48 } else { 0.47 }).min(20_000.0));
        let (dg, di) = self.cache_drive_holen(drive);
        let mut os_l = [0.0f64; MAX_OS];
        let mut os_r = [0.0f64; MAX_OS];

        let mut off = 0usize;
        while off < n {
            let m = (n - off).min(MAX_STUECK);
            let sl = &mut buf_l[off..off + m];
            let sr_s = &mut buf_r[off..off + m];
            if matches!(typ, SamplerFilterTyp::Lp24Warm | SamplerFilterTyp::Lp24Fett) {
                let c = [self.cache_ladder_holen(fc, sr_eff, reso)];
                self.upsample_und_adaa_stereo_konst(sl, sr_s, &mut os_l[..2 * m], &mut os_r[..2 * m], drive, dg, di);
                if typ == SamplerFilterTyp::Lp24Warm {
                    ladder_loop_stereo::<false, true>(&os_l[..2 * m], &os_r[..2 * m], sl, sr_s, &c, &mut self.ladder_s, &mut self.prev_os);
                } else {
                    ladder_loop_stereo::<true, true>(&os_l[..2 * m], &os_r[..2 * m], sl, sr_s, &c, &mut self.ladder_s, &mut self.prev_os);
                }
            } else {
                let c = [self.cache_svf_holen(fc, sr_eff, reso, typ, os)];
                if os {
                    self.upsample_und_adaa_stereo_konst(sl, sr_s, &mut os_l[..2 * m], &mut os_r[..2 * m], drive, dg, di);
                    self.svf_os_stereo::<true>(&os_l[..2 * m], &os_r[..2 * m], sl, sr_s, typ, &c, drive);
                } else {
                    self.svf_1x_stereo::<true>(sl, sr_s, typ, &c);
                }
            }
            off += m;
        }
    }

    #[inline]
    pub fn prozess_mono_konst(&mut self, buf: &mut [f64], typ: SamplerFilterTyp, cutoff_hz: f64, reso: f64, drive: f64, sr: f64) {
        let n = buf.len();
        let cutoff_hz = if cutoff_hz.is_finite() { cutoff_hz } else { 20_000.0 };
        let reso = if reso.is_finite() { reso.clamp(0.0, 1.0) } else { 0.0 };
        let drive = if drive.is_finite() { drive.clamp(0.0, 1.0) } else { 0.0 };
        let sr = if sr.is_finite() { sr.max(1000.0) } else { 48_000.0 };
        let os = braucht_os(typ, drive);
        let sr_eff = if os { sr * 2.0 } else { sr };
        let fc = cutoff_hz.clamp(20.0, (sr * if os { 0.48 } else { 0.47 }).min(20_000.0));
        let (dg, di) = self.cache_drive_holen(drive);
        let mut os_l = [0.0f64; MAX_OS];

        let mut off = 0usize;
        while off < n {
            let m = (n - off).min(MAX_STUECK);
            let sl = &mut buf[off..off + m];
            if matches!(typ, SamplerFilterTyp::Lp24Warm | SamplerFilterTyp::Lp24Fett) {
                let c = [self.cache_ladder_holen(fc, sr_eff, reso)];
                self.upsample_und_adaa_mono_konst(sl, &mut os_l[..2 * m], drive, dg, di);
                if typ == SamplerFilterTyp::Lp24Warm {
                    ladder_loop_mono::<false, true>(&os_l[..2 * m], sl, &c, &mut self.ladder_s, &mut self.prev_os);
                } else {
                    ladder_loop_mono::<true, true>(&os_l[..2 * m], sl, &c, &mut self.ladder_s, &mut self.prev_os);
                }
            } else {
                let c = [self.cache_svf_holen(fc, sr_eff, reso, typ, os)];
                if os {
                    self.upsample_und_adaa_mono_konst(sl, &mut os_l[..2 * m], drive, dg, di);
                    self.svf_os_mono::<true>(&os_l[..2 * m], sl, typ, &c, drive);
                } else {
                    self.svf_1x_mono::<true>(sl, typ, &c);
                }
            }
            off += m;
        }
    }

    #[inline]
    pub fn prozess_stereo_mod(
        &mut self,
        buf_l: &mut [f64],
        buf_r: &mut [f64],
        typ: SamplerFilterTyp,
        cutoff_hz: &[f64],
        reso_konst: f64,
        reso_var: Option<&[f64]>,
        drive_konst: f64,
        drive_var: Option<&[f64]>,
        sr: f64,
    ) {
        let n = buf_l.len().min(buf_r.len()).min(cutoff_hz.len());
        let sr = if sr.is_finite() { sr.max(1000.0) } else { 48_000.0 };
        let reso_k = if reso_konst.is_finite() { reso_konst.clamp(0.0, 1.0) } else { 0.0 };
        let drive_k = if drive_konst.is_finite() { drive_konst.clamp(0.0, 1.0) } else { 0.0 };
        let (dg_k, di_k) = if drive_var.is_none() { self.cache_drive_holen(drive_k) } else { (1.0, 1.0) };

        if let Some(drv_sl) = drive_var {
            let os_immer = matches!(typ, SamplerFilterTyp::Lp12Rau | SamplerFilterTyp::Lp24Warm | SamplerFilterTyp::Lp24Fett);
            if !os_immer {
                let hat_os = drv_sl[..n].iter().any(|&d| d.is_finite() && d > 0.01);
                let hat_nicht_os = drv_sl[..n].iter().any(|&d| !d.is_finite() || d <= 0.01);
                if hat_os && hat_nicht_os {
                    for i in 0..n {
                        let r_i = reso_var.map_or(reso_k, |rv| rv[i]);
                        let (ol, or) = self.schritt(buf_l[i], buf_r[i], typ, cutoff_hz[i], r_i, drv_sl[i], sr);
                        buf_l[i] = ol;
                        buf_r[i] = or;
                    }
                    return;
                }
            }
        }

        let os = if let Some(drv_sl) = drive_var {
            matches!(typ, SamplerFilterTyp::Lp12Rau | SamplerFilterTyp::Lp24Warm | SamplerFilterTyp::Lp24Fett)
                || drv_sl[..n].iter().any(|&d| d.is_finite() && d > 0.01)
        } else {
            braucht_os(typ, drive_k)
        };
        let sr_eff = if os { sr * 2.0 } else { sr };
        let fc_max = (sr * if os { 0.48 } else { 0.47 }).min(20_000.0);
        let inv_sr_eff_pi = PI / sr_eff;
        let mut os_l = [0.0f64; MAX_OS];
        let mut os_r = [0.0f64; MAX_OS];

        let mut off = 0usize;
        while off < n {
            let m = (n - off).min(MAX_STUECK);
            let sl = &mut buf_l[off..off + m];
            let sr_s = &mut buf_r[off..off + m];
            let fc_sl = &cutoff_hz[off..off + m];
            let reso_sl = reso_var.map(|rv| &rv[off..off + m]);
            let drv_sl = drive_var.map(|dv| &dv[off..off + m]);

            if matches!(typ, SamplerFilterTyp::Lp24Warm | SamplerFilterTyp::Lp24Fett) {
                let mut koeff = [LadderKoeff::default(); MAX_STUECK];
                if let Some(rs) = reso_sl {
                    for i in 0..m {
                        let fc = if fc_sl[i].is_finite() { fc_sl[i].clamp(20.0, fc_max) } else { fc_max };
                        let r = if rs[i].is_finite() { rs[i].clamp(0.0, 1.0) } else { 0.0 };
                        koeff[i] = LadderKoeff::neu(fc, inv_sr_eff_pi, r);
                    }
                } else {
                    for i in 0..m {
                        let fc = if fc_sl[i].is_finite() { fc_sl[i].clamp(20.0, fc_max) } else { fc_max };
                        koeff[i] = LadderKoeff::neu(fc, inv_sr_eff_pi, reso_k);
                    }
                }
                match drv_sl {
                    Some(ds) => self.upsample_und_adaa_stereo_var(sl, sr_s, &mut os_l[..2 * m], &mut os_r[..2 * m], ds),
                    None => self.upsample_und_adaa_stereo_konst(sl, sr_s, &mut os_l[..2 * m], &mut os_r[..2 * m], drive_k, dg_k, di_k),
                }
                if typ == SamplerFilterTyp::Lp24Warm {
                    ladder_loop_stereo::<false, false>(&os_l[..2 * m], &os_r[..2 * m], sl, sr_s, &koeff[..m], &mut self.ladder_s, &mut self.prev_os);
                } else {
                    ladder_loop_stereo::<true, false>(&os_l[..2 * m], &os_r[..2 * m], sl, sr_s, &koeff[..m], &mut self.ladder_s, &mut self.prev_os);
                }
            } else {
                let mut koeff = [SvfKoeff::default(); MAX_STUECK];
                if let Some(rs) = reso_sl {
                    for i in 0..m {
                        let fc = if fc_sl[i].is_finite() { fc_sl[i].clamp(20.0, fc_max) } else { fc_max };
                        let r = if rs[i].is_finite() { rs[i].clamp(0.0, 1.0) } else { 0.0 };
                        koeff[i] = SvfKoeff::neu(fc, inv_sr_eff_pi, r, typ, os);
                    }
                } else {
                    for i in 0..m {
                        let fc = if fc_sl[i].is_finite() { fc_sl[i].clamp(20.0, fc_max) } else { fc_max };
                        koeff[i] = SvfKoeff::neu(fc, inv_sr_eff_pi, reso_k, typ, os);
                    }
                }
                if os {
                    match drv_sl {
                        Some(ds) => self.upsample_und_adaa_stereo_var(sl, sr_s, &mut os_l[..2 * m], &mut os_r[..2 * m], ds),
                        None => self.upsample_und_adaa_stereo_konst(sl, sr_s, &mut os_l[..2 * m], &mut os_r[..2 * m], drive_k, dg_k, di_k),
                    }
                    if let Some(ds) = drv_sl {
                        self.svf_os_stereo_var_drive(&os_l[..2 * m], &os_r[..2 * m], sl, sr_s, typ, &koeff[..m], ds);
                    } else {
                        self.svf_os_stereo::<false>(&os_l[..2 * m], &os_r[..2 * m], sl, sr_s, typ, &koeff[..m], drive_k);
                    }
                } else {
                    self.svf_1x_stereo::<false>(sl, sr_s, typ, &koeff[..m]);
                }
            }
            off += m;
        }
    }

    #[inline]
    pub fn prozess_mono_mod(
        &mut self,
        buf: &mut [f64],
        typ: SamplerFilterTyp,
        cutoff_hz: &[f64],
        reso_konst: f64,
        reso_var: Option<&[f64]>,
        drive_konst: f64,
        drive_var: Option<&[f64]>,
        sr: f64,
    ) {
        let n = buf.len().min(cutoff_hz.len());
        let sr = if sr.is_finite() { sr.max(1000.0) } else { 48_000.0 };
        let reso_k = if reso_konst.is_finite() { reso_konst.clamp(0.0, 1.0) } else { 0.0 };
        let drive_k = if drive_konst.is_finite() { drive_konst.clamp(0.0, 1.0) } else { 0.0 };
        let (dg_k, di_k) = if drive_var.is_none() { self.cache_drive_holen(drive_k) } else { (1.0, 1.0) };

        if let Some(drv_sl) = drive_var {
            let os_immer = matches!(typ, SamplerFilterTyp::Lp12Rau | SamplerFilterTyp::Lp24Warm | SamplerFilterTyp::Lp24Fett);
            if !os_immer {
                let hat_os = drv_sl[..n].iter().any(|&d| d.is_finite() && d > 0.01);
                let hat_nicht_os = drv_sl[..n].iter().any(|&d| !d.is_finite() || d <= 0.01);
                if hat_os && hat_nicht_os {
                    for i in 0..n {
                        let r_i = reso_var.map_or(reso_k, |rv| rv[i]);
                        let mut one = [buf[i]];
                        self.prozess_mono_konst(&mut one, typ, cutoff_hz[i], r_i, drv_sl[i], sr);
                        buf[i] = one[0];
                    }
                    return;
                }
            }
        }

        let os = if let Some(drv_sl) = drive_var {
            matches!(typ, SamplerFilterTyp::Lp12Rau | SamplerFilterTyp::Lp24Warm | SamplerFilterTyp::Lp24Fett)
                || drv_sl[..n].iter().any(|&d| d.is_finite() && d > 0.01)
        } else {
            braucht_os(typ, drive_k)
        };
        let sr_eff = if os { sr * 2.0 } else { sr };
        let fc_max = (sr * if os { 0.48 } else { 0.47 }).min(20_000.0);
        let inv_sr_eff_pi = PI / sr_eff;
        let mut os_l = [0.0f64; MAX_OS];

        let mut off = 0usize;
        while off < n {
            let m = (n - off).min(MAX_STUECK);
            let sl = &mut buf[off..off + m];
            let fc_sl = &cutoff_hz[off..off + m];
            let reso_sl = reso_var.map(|rv| &rv[off..off + m]);
            let drv_sl = drive_var.map(|dv| &dv[off..off + m]);

            if matches!(typ, SamplerFilterTyp::Lp24Warm | SamplerFilterTyp::Lp24Fett) {
                let mut koeff = [LadderKoeff::default(); MAX_STUECK];
                if let Some(rs) = reso_sl {
                    for i in 0..m {
                        let fc = if fc_sl[i].is_finite() { fc_sl[i].clamp(20.0, fc_max) } else { fc_max };
                        let r = if rs[i].is_finite() { rs[i].clamp(0.0, 1.0) } else { 0.0 };
                        koeff[i] = LadderKoeff::neu(fc, inv_sr_eff_pi, r);
                    }
                } else {
                    for i in 0..m {
                        let fc = if fc_sl[i].is_finite() { fc_sl[i].clamp(20.0, fc_max) } else { fc_max };
                        koeff[i] = LadderKoeff::neu(fc, inv_sr_eff_pi, reso_k);
                    }
                }
                match drv_sl {
                    Some(ds) => self.upsample_und_adaa_mono_var(sl, &mut os_l[..2 * m], ds),
                    None => self.upsample_und_adaa_mono_konst(sl, &mut os_l[..2 * m], drive_k, dg_k, di_k),
                }
                if typ == SamplerFilterTyp::Lp24Warm {
                    ladder_loop_mono::<false, false>(&os_l[..2 * m], sl, &koeff[..m], &mut self.ladder_s, &mut self.prev_os);
                } else {
                    ladder_loop_mono::<true, false>(&os_l[..2 * m], sl, &koeff[..m], &mut self.ladder_s, &mut self.prev_os);
                }
            } else {
                let mut koeff = [SvfKoeff::default(); MAX_STUECK];
                if let Some(rs) = reso_sl {
                    for i in 0..m {
                        let fc = if fc_sl[i].is_finite() { fc_sl[i].clamp(20.0, fc_max) } else { fc_max };
                        let r = if rs[i].is_finite() { rs[i].clamp(0.0, 1.0) } else { 0.0 };
                        koeff[i] = SvfKoeff::neu(fc, inv_sr_eff_pi, r, typ, os);
                    }
                } else {
                    for i in 0..m {
                        let fc = if fc_sl[i].is_finite() { fc_sl[i].clamp(20.0, fc_max) } else { fc_max };
                        koeff[i] = SvfKoeff::neu(fc, inv_sr_eff_pi, reso_k, typ, os);
                    }
                }
                if os {
                    match drv_sl {
                        Some(ds) => self.upsample_und_adaa_mono_var(sl, &mut os_l[..2 * m], ds),
                        None => self.upsample_und_adaa_mono_konst(sl, &mut os_l[..2 * m], drive_k, dg_k, di_k),
                    }
                    if let Some(ds) = drv_sl {
                        self.svf_os_mono_var_drive(&os_l[..2 * m], sl, typ, &koeff[..m], ds);
                    } else {
                        self.svf_os_mono::<false>(&os_l[..2 * m], sl, typ, &koeff[..m], drive_k);
                    }
                } else {
                    self.svf_1x_mono::<false>(sl, typ, &koeff[..m]);
                }
            }
            off += m;
        }
    }

    #[inline]
    fn upsample_und_adaa_mono_konst(&mut self, sl: &[f64], os_l: &mut [f64], drive: f64, dg: f64, di: f64) {
        let m = sl.len();
        let mut prev = self.prev_in[0];
        for i in 0..m {
            let x = if sl[i].is_finite() { sl[i] } else { 0.0 };
            os_l[2 * i] = 0.5 * (prev + x);
            os_l[2 * i + 1] = x;
            prev = x;
        }
        self.prev_in[0] = prev;
        if drive > 1e-4 {
            adaa_pass_konst(os_l, dg, di, &mut self.adaa_x_alt[0], &mut self.adaa_f1_alt[0], &mut self.adaa_bereit[0]);
        }
    }

    #[inline]
    fn upsample_und_adaa_mono_var(&mut self, sl: &[f64], os_l: &mut [f64], drive: &[f64]) {
        let m = sl.len();
        let mut prev = self.prev_in[0];
        for i in 0..m {
            let x = if sl[i].is_finite() { sl[i] } else { 0.0 };
            os_l[2 * i] = 0.5 * (prev + x);
            os_l[2 * i + 1] = x;
            prev = x;
        }
        self.prev_in[0] = prev;
        adaa_pass_var(os_l, drive, &mut self.adaa_x_alt[0], &mut self.adaa_f1_alt[0], &mut self.adaa_bereit[0]);
    }

    #[inline]
    fn upsample_und_adaa_stereo_konst(&mut self, sl: &[f64], sr_s: &[f64], os_l: &mut [f64], os_r: &mut [f64], drive: f64, dg: f64, di: f64) {
        let m = sl.len();
        let mut pl = self.prev_in[0];
        let mut pr = self.prev_in[1];
        for i in 0..m {
            let xl = if sl[i].is_finite() { sl[i] } else { 0.0 };
            let xr = if sr_s[i].is_finite() { sr_s[i] } else { 0.0 };
            os_l[2 * i] = 0.5 * (pl + xl);
            os_l[2 * i + 1] = xl;
            os_r[2 * i] = 0.5 * (pr + xr);
            os_r[2 * i + 1] = xr;
            pl = xl;
            pr = xr;
        }
        self.prev_in = [pl, pr];
        if drive > 1e-4 {
            adaa_pass_konst(os_l, dg, di, &mut self.adaa_x_alt[0], &mut self.adaa_f1_alt[0], &mut self.adaa_bereit[0]);
            adaa_pass_konst(os_r, dg, di, &mut self.adaa_x_alt[1], &mut self.adaa_f1_alt[1], &mut self.adaa_bereit[1]);
        }
    }

    #[inline]
    fn upsample_und_adaa_stereo_var(&mut self, sl: &[f64], sr_s: &[f64], os_l: &mut [f64], os_r: &mut [f64], drive: &[f64]) {
        let m = sl.len();
        let mut pl = self.prev_in[0];
        let mut pr = self.prev_in[1];
        for i in 0..m {
            let xl = if sl[i].is_finite() { sl[i] } else { 0.0 };
            let xr = if sr_s[i].is_finite() { sr_s[i] } else { 0.0 };
            os_l[2 * i] = 0.5 * (pl + xl);
            os_l[2 * i + 1] = xl;
            os_r[2 * i] = 0.5 * (pr + xr);
            os_r[2 * i + 1] = xr;
            pl = xl;
            pr = xr;
        }
        self.prev_in = [pl, pr];
        adaa_pass_var(os_l, drive, &mut self.adaa_x_alt[0], &mut self.adaa_f1_alt[0], &mut self.adaa_bereit[0]);
        adaa_pass_var(os_r, drive, &mut self.adaa_x_alt[1], &mut self.adaa_f1_alt[1], &mut self.adaa_bereit[1]);
    }

    #[inline]
    fn svf_1x_mono<const KONST: bool>(&mut self, buf: &mut [f64], typ: SamplerFilterTyp, koeff: &[SvfKoeff]) {
        let m = buf.len();
        let mut ic1 = self.svf1_ic1[0];
        let mut ic2 = self.svf1_ic2[0];
        let mut ic1_2 = self.svf2_ic1[0];
        let mut ic2_2 = self.svf2_ic2[0];
        let mut prev_in = self.prev_in[0];
        let mut prev_os = self.prev_os[0];

        macro_rules! lauf {
            ($body:expr) => {
                for i in 0..m {
                    let x = if buf[i].is_finite() { buf[i] } else { 0.0 };
                    prev_in = x;
                    let c = if KONST { koeff[0] } else { koeff[i] };
                    let y: f64 = $body(x, c);
                    if y.is_finite() {
                        prev_os = y;
                        buf[i] = y;
                    } else {
                        ic1 = 0.0;
                        ic2 = 0.0;
                        ic1_2 = 0.0;
                        ic2_2 = 0.0;
                        prev_os = 0.0;
                        buf[i] = 0.0;
                    }
                }
            };
        }

        match typ {
            SamplerFilterTyp::Lp12Sanft => {
                let s = 1.25;
                let inv_s = 1.0 / s;
                lauf!(|x, c: SvfKoeff| svf_rau_schritt_1(x, &mut ic1, &mut ic2, c, s, inv_s).0 * c.extra);
            }
            SamplerFilterTyp::Lp12Klar => {
                lauf!(|x, c: SvfKoeff| svf_schritt_1(x, &mut ic1, &mut ic2, c).0);
            }
            SamplerFilterTyp::Lp24Kantig => {
                lauf!(|x, c: SvfKoeff| {
                    let lp1 = svf_schritt_1(x, &mut ic1, &mut ic2, c).0;
                    svf_schritt_1(lp1, &mut ic1_2, &mut ic2_2, c).0
                });
            }
            SamplerFilterTyp::Hp12Klar => {
                lauf!(|x, c: SvfKoeff| svf_schritt_1(x, &mut ic1, &mut ic2, c).2);
            }
            SamplerFilterTyp::Hp24Kantig => {
                lauf!(|x, c: SvfKoeff| {
                    let hp1 = svf_schritt_1(x, &mut ic1, &mut ic2, c).2;
                    svf_schritt_1(hp1, &mut ic1_2, &mut ic2_2, c).2
                });
            }
            SamplerFilterTyp::Bp12Sanft => {
                lauf!(|x, c: SvfKoeff| svf_schritt_1(x, &mut ic1, &mut ic2, c).1 * c.extra);
            }
            SamplerFilterTyp::Bp24Kantig => {
                lauf!(|x, c: SvfKoeff| {
                    let bp1 = svf_schritt_1(x, &mut ic1, &mut ic2, c).1;
                    svf_schritt_1(bp1, &mut ic1_2, &mut ic2_2, c).1 * c.k
                });
            }
            SamplerFilterTyp::Notch12 => {
                lauf!(|x, c: SvfKoeff| {
                    let (lp, _, hp) = svf_schritt_1(x, &mut ic1, &mut ic2, c);
                    lp + hp
                });
            }
            SamplerFilterTyp::Peak12 => {
                lauf!(|x, c: SvfKoeff| {
                    let (lp, bp, hp) = svf_schritt_1(x, &mut ic1, &mut ic2, c);
                    lp + hp + bp * c.extra
                });
            }
            SamplerFilterTyp::Lp12Rau | SamplerFilterTyp::Lp24Warm | SamplerFilterTyp::Lp24Fett => {}
        }

        self.svf1_ic1[0] = ic1;
        self.svf1_ic2[0] = ic2;
        self.svf2_ic1[0] = ic1_2;
        self.svf2_ic2[0] = ic2_2;
        self.prev_in[0] = prev_in;
        self.prev_os[0] = prev_os;
    }

    #[inline]
    fn svf_1x_stereo<const KONST: bool>(&mut self, buf_l: &mut [f64], buf_r: &mut [f64], typ: SamplerFilterTyp, koeff: &[SvfKoeff]) {
        let m = buf_l.len();
        let mut ic1 = self.svf1_ic1;
        let mut ic2 = self.svf1_ic2;
        let mut ic1_2 = self.svf2_ic1;
        let mut ic2_2 = self.svf2_ic2;
        let mut prev_in = self.prev_in;
        let mut prev_os = self.prev_os;

        macro_rules! lauf {
            ($body:expr) => {
                for i in 0..m {
                    let x = [
                        if buf_l[i].is_finite() { buf_l[i] } else { 0.0 },
                        if buf_r[i].is_finite() { buf_r[i] } else { 0.0 },
                    ];
                    prev_in = x;
                    let c = if KONST { koeff[0] } else { koeff[i] };
                    let y: [f64; 2] = $body(x, c);
                    if (y[0] + y[1]).is_finite() {
                        prev_os = y;
                        buf_l[i] = y[0];
                        buf_r[i] = y[1];
                    } else {
                        for ch in 0..2 {
                            if y[ch].is_finite() {
                                prev_os[ch] = y[ch];
                            } else {
                                ic1[ch] = 0.0;
                                ic2[ch] = 0.0;
                                ic1_2[ch] = 0.0;
                                ic2_2[ch] = 0.0;
                                prev_os[ch] = 0.0;
                            }
                        }
                        buf_l[i] = if y[0].is_finite() { y[0] } else { 0.0 };
                        buf_r[i] = if y[1].is_finite() { y[1] } else { 0.0 };
                    }
                }
            };
        }

        match typ {
            SamplerFilterTyp::Lp12Sanft => {
                let s = 1.25;
                let inv_s = 1.0 / s;
                lauf!(|x, c: SvfKoeff| {
                    let lp = svf_rau_schritt_2(x, &mut ic1, &mut ic2, c, s, inv_s).0;
                    [lp[0] * c.extra, lp[1] * c.extra]
                });
            }
            SamplerFilterTyp::Lp12Klar => {
                lauf!(|x, c: SvfKoeff| svf_schritt_2(x, &mut ic1, &mut ic2, c).0);
            }
            SamplerFilterTyp::Lp24Kantig => {
                lauf!(|x, c: SvfKoeff| {
                    let lp1 = svf_schritt_2(x, &mut ic1, &mut ic2, c).0;
                    svf_schritt_2(lp1, &mut ic1_2, &mut ic2_2, c).0
                });
            }
            SamplerFilterTyp::Hp12Klar => {
                lauf!(|x, c: SvfKoeff| svf_schritt_2(x, &mut ic1, &mut ic2, c).2);
            }
            SamplerFilterTyp::Hp24Kantig => {
                lauf!(|x, c: SvfKoeff| {
                    let hp1 = svf_schritt_2(x, &mut ic1, &mut ic2, c).2;
                    svf_schritt_2(hp1, &mut ic1_2, &mut ic2_2, c).2
                });
            }
            SamplerFilterTyp::Bp12Sanft => {
                lauf!(|x, c: SvfKoeff| {
                    let bp = svf_schritt_2(x, &mut ic1, &mut ic2, c).1;
                    [bp[0] * c.extra, bp[1] * c.extra]
                });
            }
            SamplerFilterTyp::Bp24Kantig => {
                lauf!(|x, c: SvfKoeff| {
                    let bp1 = svf_schritt_2(x, &mut ic1, &mut ic2, c).1;
                    let bp2 = svf_schritt_2(bp1, &mut ic1_2, &mut ic2_2, c).1;
                    [bp2[0] * c.k, bp2[1] * c.k]
                });
            }
            SamplerFilterTyp::Notch12 => {
                lauf!(|x, c: SvfKoeff| {
                    let (lp, _, hp) = svf_schritt_2(x, &mut ic1, &mut ic2, c);
                    [lp[0] + hp[0], lp[1] + hp[1]]
                });
            }
            SamplerFilterTyp::Peak12 => {
                lauf!(|x, c: SvfKoeff| {
                    let (lp, bp, hp) = svf_schritt_2(x, &mut ic1, &mut ic2, c);
                    [lp[0] + hp[0] + bp[0] * c.extra, lp[1] + hp[1] + bp[1] * c.extra]
                });
            }
            SamplerFilterTyp::Lp12Rau | SamplerFilterTyp::Lp24Warm | SamplerFilterTyp::Lp24Fett => {}
        }

        self.svf1_ic1 = ic1;
        self.svf1_ic2 = ic2;
        self.svf2_ic1 = ic1_2;
        self.svf2_ic2 = ic2_2;
        self.prev_in = prev_in;
        self.prev_os = prev_os;
    }

    #[inline]
    fn svf_os_mono<const KONST: bool>(&mut self, os_l: &[f64], buf: &mut [f64], typ: SamplerFilterTyp, koeff: &[SvfKoeff], drive: f64) {
        let m = buf.len();
        let mut ic1 = self.svf1_ic1[0];
        let mut ic2 = self.svf1_ic2[0];
        let mut ic1_2 = self.svf2_ic1[0];
        let mut ic2_2 = self.svf2_ic2[0];
        let mut po = self.prev_os[0];

        macro_rules! lauf {
            ($step:expr) => {
                for i in 0..m {
                    let c = if KONST { koeff[0] } else { koeff[i] };
                    let y0: f64 = $step(os_l[2 * i], c);
                    let y1: f64 = $step(os_l[2 * i + 1], c);
                    let y = 0.25 * po + 0.5 * y0 + 0.25 * y1;
                    po = if y1.is_finite() { y1 } else { 0.0 };
                    buf[i] = if y.is_finite() { y } else { 0.0 };
                }
            };
        }

        match typ {
            SamplerFilterTyp::Lp12Sanft => {
                let s = 1.25 + 0.5 * drive;
                let inv_s = 1.0 / s;
                lauf!(|x, c: SvfKoeff| svf_rau_schritt_1(x, &mut ic1, &mut ic2, c, s, inv_s).0 * c.extra);
            }
            SamplerFilterTyp::Lp12Rau => {
                let s = 2.4 + 2.5 * drive;
                let inv_s = 1.0 / s;
                lauf!(|x, c: SvfKoeff| svf_rau_schritt_1(x, &mut ic1, &mut ic2, c, s, inv_s).0);
            }
            SamplerFilterTyp::Lp12Klar => {
                lauf!(|x, c: SvfKoeff| svf_schritt_1(x, &mut ic1, &mut ic2, c).0);
            }
            SamplerFilterTyp::Lp24Kantig => {
                lauf!(|x, c: SvfKoeff| {
                    let lp1 = svf_schritt_1(x, &mut ic1, &mut ic2, c).0;
                    svf_schritt_1(lp1, &mut ic1_2, &mut ic2_2, c).0
                });
            }
            SamplerFilterTyp::Hp12Klar => {
                lauf!(|x, c: SvfKoeff| svf_schritt_1(x, &mut ic1, &mut ic2, c).2);
            }
            SamplerFilterTyp::Hp24Kantig => {
                lauf!(|x, c: SvfKoeff| {
                    let hp1 = svf_schritt_1(x, &mut ic1, &mut ic2, c).2;
                    svf_schritt_1(hp1, &mut ic1_2, &mut ic2_2, c).2
                });
            }
            SamplerFilterTyp::Bp12Sanft => {
                lauf!(|x, c: SvfKoeff| svf_schritt_1(x, &mut ic1, &mut ic2, c).1 * c.extra);
            }
            SamplerFilterTyp::Bp24Kantig => {
                lauf!(|x, c: SvfKoeff| {
                    let bp1 = svf_schritt_1(x, &mut ic1, &mut ic2, c).1;
                    svf_schritt_1(bp1, &mut ic1_2, &mut ic2_2, c).1 * c.k
                });
            }
            SamplerFilterTyp::Notch12 => {
                lauf!(|x, c: SvfKoeff| {
                    let (lp, _, hp) = svf_schritt_1(x, &mut ic1, &mut ic2, c);
                    lp + hp
                });
            }
            SamplerFilterTyp::Peak12 => {
                lauf!(|x, c: SvfKoeff| {
                    let (lp, bp, hp) = svf_schritt_1(x, &mut ic1, &mut ic2, c);
                    lp + hp + bp * c.extra
                });
            }
            SamplerFilterTyp::Lp24Warm | SamplerFilterTyp::Lp24Fett => {}
        }

        self.svf1_ic1[0] = ic1;
        self.svf1_ic2[0] = ic2;
        self.svf2_ic1[0] = ic1_2;
        self.svf2_ic2[0] = ic2_2;
        self.prev_os[0] = po;
    }

    #[inline]
    fn svf_os_stereo<const KONST: bool>(
        &mut self,
        os_l: &[f64],
        os_r: &[f64],
        buf_l: &mut [f64],
        buf_r: &mut [f64],
        typ: SamplerFilterTyp,
        koeff: &[SvfKoeff],
        drive: f64,
    ) {
        let m = buf_l.len();
        let mut ic1 = self.svf1_ic1;
        let mut ic2 = self.svf1_ic2;
        let mut ic1_2 = self.svf2_ic1;
        let mut ic2_2 = self.svf2_ic2;
        let mut po = self.prev_os;

        macro_rules! lauf {
            ($step:expr) => {
                for i in 0..m {
                    let c = if KONST { koeff[0] } else { koeff[i] };
                    let y0: [f64; 2] = $step([os_l[2 * i], os_r[2 * i]], c);
                    let y1: [f64; 2] = $step([os_l[2 * i + 1], os_r[2 * i + 1]], c);
                    let y = [0.25 * po[0] + 0.5 * y0[0] + 0.25 * y1[0], 0.25 * po[1] + 0.5 * y0[1] + 0.25 * y1[1]];
                    po = [if y1[0].is_finite() { y1[0] } else { 0.0 }, if y1[1].is_finite() { y1[1] } else { 0.0 }];
                    buf_l[i] = if y[0].is_finite() { y[0] } else { 0.0 };
                    buf_r[i] = if y[1].is_finite() { y[1] } else { 0.0 };
                }
            };
        }

        match typ {
            SamplerFilterTyp::Lp12Sanft => {
                let s = 1.25 + 0.5 * drive;
                let inv_s = 1.0 / s;
                lauf!(|x, c: SvfKoeff| {
                    let lp = svf_rau_schritt_2(x, &mut ic1, &mut ic2, c, s, inv_s).0;
                    [lp[0] * c.extra, lp[1] * c.extra]
                });
            }
            SamplerFilterTyp::Lp12Rau => {
                let s = 2.4 + 2.5 * drive;
                let inv_s = 1.0 / s;
                lauf!(|x, c: SvfKoeff| svf_rau_schritt_2(x, &mut ic1, &mut ic2, c, s, inv_s).0);
            }
            SamplerFilterTyp::Lp12Klar => {
                lauf!(|x, c: SvfKoeff| svf_schritt_2(x, &mut ic1, &mut ic2, c).0);
            }
            SamplerFilterTyp::Lp24Kantig => {
                lauf!(|x, c: SvfKoeff| {
                    let lp1 = svf_schritt_2(x, &mut ic1, &mut ic2, c).0;
                    svf_schritt_2(lp1, &mut ic1_2, &mut ic2_2, c).0
                });
            }
            SamplerFilterTyp::Hp12Klar => {
                lauf!(|x, c: SvfKoeff| svf_schritt_2(x, &mut ic1, &mut ic2, c).2);
            }
            SamplerFilterTyp::Hp24Kantig => {
                lauf!(|x, c: SvfKoeff| {
                    let hp1 = svf_schritt_2(x, &mut ic1, &mut ic2, c).2;
                    svf_schritt_2(hp1, &mut ic1_2, &mut ic2_2, c).2
                });
            }
            SamplerFilterTyp::Bp12Sanft => {
                lauf!(|x, c: SvfKoeff| {
                    let bp = svf_schritt_2(x, &mut ic1, &mut ic2, c).1;
                    [bp[0] * c.extra, bp[1] * c.extra]
                });
            }
            SamplerFilterTyp::Bp24Kantig => {
                lauf!(|x, c: SvfKoeff| {
                    let bp1 = svf_schritt_2(x, &mut ic1, &mut ic2, c).1;
                    let bp2 = svf_schritt_2(bp1, &mut ic1_2, &mut ic2_2, c).1;
                    [bp2[0] * c.k, bp2[1] * c.k]
                });
            }
            SamplerFilterTyp::Notch12 => {
                lauf!(|x, c: SvfKoeff| {
                    let (lp, _, hp) = svf_schritt_2(x, &mut ic1, &mut ic2, c);
                    [lp[0] + hp[0], lp[1] + hp[1]]
                });
            }
            SamplerFilterTyp::Peak12 => {
                lauf!(|x, c: SvfKoeff| {
                    let (lp, bp, hp) = svf_schritt_2(x, &mut ic1, &mut ic2, c);
                    [lp[0] + hp[0] + bp[0] * c.extra, lp[1] + hp[1] + bp[1] * c.extra]
                });
            }
            SamplerFilterTyp::Lp24Warm | SamplerFilterTyp::Lp24Fett => {}
        }

        self.svf1_ic1 = ic1;
        self.svf1_ic2 = ic2;
        self.svf2_ic1 = ic1_2;
        self.svf2_ic2 = ic2_2;
        self.prev_os = po;
    }

    #[inline]
    fn svf_os_mono_var_drive(&mut self, os_l: &[f64], buf: &mut [f64], typ: SamplerFilterTyp, koeff: &[SvfKoeff], drive: &[f64]) {
        if !matches!(typ, SamplerFilterTyp::Lp12Sanft | SamplerFilterTyp::Lp12Rau) {
            self.svf_os_mono::<false>(os_l, buf, typ, koeff, 0.0);
            return;
        }
        let m = buf.len();
        let mut ic1 = self.svf1_ic1[0];
        let mut ic2 = self.svf1_ic2[0];
        let mut po = self.prev_os[0];
        let sanft = typ == SamplerFilterTyp::Lp12Sanft;
        for i in 0..m {
            let d = if drive[i].is_finite() { drive[i].clamp(0.0, 1.0) } else { 0.0 };
            let s = if sanft { 1.25 + 0.5 * d } else { 2.4 + 2.5 * d };
            let inv_s = 1.0 / s;
            let c = koeff[i];
            let mul = if sanft { c.extra } else { 1.0 };
            let y0 = svf_rau_schritt_1(os_l[2 * i], &mut ic1, &mut ic2, c, s, inv_s).0 * mul;
            let y1 = svf_rau_schritt_1(os_l[2 * i + 1], &mut ic1, &mut ic2, c, s, inv_s).0 * mul;
            let y = 0.25 * po + 0.5 * y0 + 0.25 * y1;
            po = if y1.is_finite() { y1 } else { 0.0 };
            buf[i] = if y.is_finite() { y } else { 0.0 };
        }
        self.svf1_ic1[0] = ic1;
        self.svf1_ic2[0] = ic2;
        self.prev_os[0] = po;
    }

    #[inline]
    fn svf_os_stereo_var_drive(
        &mut self,
        os_l: &[f64],
        os_r: &[f64],
        buf_l: &mut [f64],
        buf_r: &mut [f64],
        typ: SamplerFilterTyp,
        koeff: &[SvfKoeff],
        drive: &[f64],
    ) {
        if !matches!(typ, SamplerFilterTyp::Lp12Sanft | SamplerFilterTyp::Lp12Rau) {
            self.svf_os_stereo::<false>(os_l, os_r, buf_l, buf_r, typ, koeff, 0.0);
            return;
        }
        let m = buf_l.len();
        let mut ic1 = self.svf1_ic1;
        let mut ic2 = self.svf1_ic2;
        let mut po = self.prev_os;
        let sanft = typ == SamplerFilterTyp::Lp12Sanft;
        for i in 0..m {
            let d = if drive[i].is_finite() { drive[i].clamp(0.0, 1.0) } else { 0.0 };
            let s = if sanft { 1.25 + 0.5 * d } else { 2.4 + 2.5 * d };
            let inv_s = 1.0 / s;
            let c = koeff[i];
            let mul = if sanft { c.extra } else { 1.0 };
            let lp0 = svf_rau_schritt_2([os_l[2 * i], os_r[2 * i]], &mut ic1, &mut ic2, c, s, inv_s).0;
            let lp1 = svf_rau_schritt_2([os_l[2 * i + 1], os_r[2 * i + 1]], &mut ic1, &mut ic2, c, s, inv_s).0;
            let y0 = [lp0[0] * mul, lp0[1] * mul];
            let y1 = [lp1[0] * mul, lp1[1] * mul];
            let y = [0.25 * po[0] + 0.5 * y0[0] + 0.25 * y1[0], 0.25 * po[1] + 0.5 * y0[1] + 0.25 * y1[1]];
            po = [if y1[0].is_finite() { y1[0] } else { 0.0 }, if y1[1].is_finite() { y1[1] } else { 0.0 }];
            buf_l[i] = if y[0].is_finite() { y[0] } else { 0.0 };
            buf_r[i] = if y[1].is_finite() { y[1] } else { 0.0 };
        }
        self.svf1_ic1 = ic1;
        self.svf1_ic2 = ic2;
        self.prev_os = po;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn alle_12_filtertypen_stabil_und_selbstheilend() {
        let sr = 48_000.0;
        for typ in SamplerFilterTyp::ALLE {
            let mut f = StereoFilter::default();
            let (a, b) = f.schritt(f64::NAN, f64::INFINITY, typ, 1000.0, 0.85, 0.7, sr);
            assert!(a.is_finite() && b.is_finite(), "{typ:?}: NaN durchgelassen");
            for i in 0..2048 {
                let s = (TAU * 440.0 * i as f64 / sr).sin() * 0.5;
                let (ol, or) = f.schritt(s, s, typ, 1200.0, 0.8, 0.5, sr);
                assert!(ol.is_finite() && or.is_finite() && ol.abs() < 20.0, "{typ:?} instabil bei {i}: {ol}");
            }
        }
    }

    #[test]
    fn tiefpass_daempft_hoehen_und_hochpass_daempft_baesse() {
        let sr = 48_000.0;
        let rms = |typ: SamplerFilterTyp, freq: f64, cutoff: f64| -> f64 {
            let mut f = StereoFilter::default();
            let mut sum = 0.0;
            for i in 0..4096 {
                let x = (TAU * freq * i as f64 / sr).sin();
                let (y, _) = f.schritt(x, x, typ, cutoff, 0.0, 0.0, sr);
                if i >= 2048 {
                    sum += y * y;
                }
            }
            (sum / 2048.0).sqrt()
        };
        let lp_hi = rms(SamplerFilterTyp::Lp24Warm, 8000.0, 500.0);
        let lp_lo = rms(SamplerFilterTyp::Lp24Warm, 100.0, 500.0);
        assert!(lp_hi < lp_lo * 0.02, "LP 24 dB dämpft 8 kHz zu wenig: {lp_hi} vs {lp_lo}");

        let hp_lo = rms(SamplerFilterTyp::Hp24Kantig, 100.0, 2000.0);
        let hp_hi = rms(SamplerFilterTyp::Hp24Kantig, 8000.0, 2000.0);
        assert!(hp_lo < hp_hi * 0.02, "HP 24 dB dämpft 100 Hz zu wenig: {hp_lo} vs {hp_hi}");
    }

    #[test]
    fn stueck_mono_stereo_und_4kanal_batch_identisch_zu_einzelschritt() {
        let sr = 48_000.0;
        let n = 64usize;
        let sigs: Vec<Vec<f64>> = (0..4)
            .map(|k| (0..n).map(|i| (TAU * (220.0 + k as f64 * 130.0) * i as f64 / sr).sin() * (0.4 + 0.1 * k as f64)).collect())
            .collect();
        let fcs: Vec<Vec<f64>> = (0..4)
            .map(|k| (0..n).map(|i| 400.0 + k as f64 * 700.0 + 2500.0 * (i as f64 / n as f64)).collect())
            .collect();

        for typ in SamplerFilterTyp::ALLE {
            for &drive in &[0.0, 0.45] {
                // 1. 4-Mono Batch (moduliert) vs 4 einzelne `schritt`
                let mut f_ref = [StereoFilter::default(); 4];
                let mut ref_out = [[0.0f64; 64]; 4];
                for k in 0..4 {
                    for i in 0..n {
                        ref_out[k][i] = f_ref[k].schritt(sigs[k][i], sigs[k][i], typ, fcs[k][i], 0.55, drive, sr).0;
                    }
                }
                let mut fm = [StereoFilter::default(); 4];
                let mut b0 = sigs[0].clone();
                let mut b1 = sigs[1].clone();
                let mut b2 = sigs[2].clone();
                let mut b3 = sigs[3].clone();
                let [f0, f1, f2, f3] = fm.each_mut();
                prozess_4mono(
                    [f0, f1, f2, f3],
                    [&mut b0, &mut b1, &mut b2, &mut b3],
                    typ,
                    [BatchFc::Mod(&fcs[0]), BatchFc::Mod(&fcs[1]), BatchFc::Mod(&fcs[2]), BatchFc::Mod(&fcs[3])],
                    0.55,
                    drive,
                    sr,
                );
                let bs = [&b0, &b1, &b2, &b3];
                for k in 0..4 {
                    for i in 0..n {
                        assert!((bs[k][i] - ref_out[k][i]).abs() < 1e-11, "{typ:?} drive={drive} 4mono k={k} @ {i}: {} vs {}", bs[k][i], ref_out[k][i]);
                    }
                }

                // 2. 2-Stereo Batch (konstant + moduliert) vs 2 einzelne `schritt`
                let mut fs_ref = [StereoFilter::default(); 2];
                let mut ref_l = [[0.0f64; 64]; 2];
                let mut ref_r = [[0.0f64; 64]; 2];
                for i in 0..n {
                    let (a, b) = fs_ref[0].schritt(sigs[0][i], sigs[1][i], typ, 1400.0, 0.55, drive, sr);
                    ref_l[0][i] = a;
                    ref_r[0][i] = b;
                    let (c, d) = fs_ref[1].schritt(sigs[2][i], sigs[3][i], typ, fcs[2][i], 0.55, drive, sr);
                    ref_l[1][i] = c;
                    ref_r[1][i] = d;
                }
                let mut f_a = StereoFilter::default();
                let mut f_b = StereoFilter::default();
                let mut l0 = sigs[0].clone();
                let mut r0 = sigs[1].clone();
                let mut l1 = sigs[2].clone();
                let mut r1 = sigs[3].clone();
                prozess_2stereo(&mut f_a, &mut f_b, &mut l0, &mut r0, &mut l1, &mut r1, typ, BatchFc::Konst(1400.0), BatchFc::Mod(&fcs[2]), 0.55, drive, sr);
                for i in 0..n {
                    assert!((l0[i] - ref_l[0][i]).abs() < 1e-11, "{typ:?} drive={drive} 2st L0 @ {i}");
                    assert!((r0[i] - ref_r[0][i]).abs() < 1e-11, "{typ:?} drive={drive} 2st R0 @ {i}");
                    assert!((l1[i] - ref_l[1][i]).abs() < 1e-11, "{typ:?} drive={drive} 2st L1 @ {i}");
                    assert!((r1[i] - ref_r[1][i]).abs() < 1e-11, "{typ:?} drive={drive} 2st R1 @ {i}");
                }
            }
        }
    }
}
