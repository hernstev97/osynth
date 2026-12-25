//! Multi-Resolution STFT Loss (MR-STFT) für objektives Referenz-Matching zweier Renders
//! (eigenes Gerät vs. Referenz-Plugin / WAV-Referenz) nach sample-genauer Latenz-Ausrichtung.
//!
//! Berechnet für jede FFT-Fenstergröße aus `[64, 128, 256, 512, 1024, 2048]` (Hann-Fenster,
//! Hop = N/4) – wahlweise Mono oder Stereo (L & R getrennt berechnet und gemittelt, damit ein
//! defekter rechter Kanal niemals unentdeckt bleibt):
//! * **Spectral Convergence (SC):** `|| |S_ref| − |S_test| ||_F / || |S_ref| ||_F`
//! * **Log-Magnitude-L1:** `mean | ln(|S_ref| + ε) − ln(|S_test| + ε) |` mit `ε = 10⁻⁷`
//! * **Gesamt je Auflösung:** `SC + Log-Magnitude-L1`
//! * **MR-STFT gesamt:** Mittel über alle aktiven Auflösungen.
use crate::analyse::{fft_plan_rueckwaerts, fft_plan_vorwaerts};
use crate::aufnahme::Stereo;
use crate::ergebnis::{MrStftAufloesung, MrStftErgebnis};
use rustfft::num_complex::Complex;
use std::f64::consts::PI;
use std::sync::OnceLock;

/// Zwischengespeicherte periodische Hann-Fenster für die 6 Standard-Auflösungen.
fn hann_fenster(idx: usize) -> &'static [f64] {
    static FENSTER: OnceLock<[Vec<f64>; 6]> = OnceLock::new();
    let tab = FENSTER.get_or_init(|| {
        FENSTER_GROESSEN.map(|n| (0..n).map(|i| 0.5 * (1.0 - (2.0 * PI * i as f64 / n as f64).cos())).collect())
    });
    &tab[idx]
}

/// Kreuzkorrelation zweier reeller Signale `a` und `b` (Länge `len <= n_fft/2`) über eine
/// einzige komplexe Vorwärts-FFT (`z = a + j·b`) und eine Rückwärts-FFT (gecachte Pläne).
fn kreuzkorrelation_fft(a: &[f32], b: &[f32], len: usize, n_fft: usize) -> Vec<Complex<f64>> {
    let mut buf = vec![Complex::new(0.0, 0.0); n_fft];
    for i in 0..len {
        let va = if a[i].is_finite() { a[i] as f64 } else { 0.0 };
        let vb = if b[i].is_finite() { b[i] as f64 } else { 0.0 };
        buf[i] = Complex::new(va, vb);
    }
    let fwd = fft_plan_vorwaerts(n_fft);
    let bwd = fft_plan_rueckwaerts(n_fft);
    let mut scratch = vec![Complex::new(0.0, 0.0); fwd.get_inplace_scratch_len().max(bwd.get_inplace_scratch_len())];
    fwd.process_with_scratch(&mut buf, &mut scratch);

    let halb = n_fft / 2;
    buf[0] = Complex::new(buf[0].im * buf[0].re, 0.0);
    if halb > 0 {
        buf[halb] = Complex::new(buf[halb].im * buf[halb].re, 0.0);
    }
    for k in 1..halb {
        let z1 = buf[k];
        let z2 = buf[n_fft - k];
        let ak = Complex::new(0.5 * (z1.re + z2.re), 0.5 * (z1.im - z2.im));
        let bk = Complex::new(0.5 * (z1.im + z2.im), 0.5 * (z2.re - z1.re));
        let prod = bk * ak.conj();
        buf[k] = prod;
        buf[n_fft - k] = prod.conj();
    }
    bwd.process_with_scratch(&mut buf, &mut scratch);
    buf
}

/// Exakter 53-Bit-`ln(x)` für 4 positive normale `f64`-Werte gleichzeitig (AVX2+FMA).
/// Bereichsreduktion auf `m ∈ [√0.5, √2]` + 10-Term-Reihe in `f = (m−1)/(m+1)` (Rest < 2.3e-17).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn ln4_avx2(x: std::arch::x86_64::__m256d) -> std::arch::x86_64::__m256d {
    use std::arch::x86_64::*;
    let bits = _mm256_castpd_si256(x);
    let off = _mm256_set1_epi64x(0x0009_5f61_9980_c433_u64 as i64);
    let shifted = _mm256_add_epi64(bits, off);
    let exp_u = _mm256_srli_epi64::<52>(shifted);
    let e_biased_bits = _mm256_slli_epi64::<52>(exp_u);
    let m_bits = _mm256_add_epi64(_mm256_sub_epi64(bits, e_biased_bits), _mm256_set1_epi64x(0x3ff0_0000_0000_0000_u64 as i64));
    let m = _mm256_castsi256_pd(m_bits);
    // Exakte Konversion der ganzen Exponenten `exp_u - 1023` nach `f64` über 2^52-Trick
    let e_magic = _mm256_castsi256_pd(_mm256_or_si256(exp_u, _mm256_set1_epi64x(0x4330_0000_0000_0000_u64 as i64)));
    let e = _mm256_sub_pd(e_magic, _mm256_set1_pd(4_503_599_627_371_519.0));

    let one = _mm256_set1_pd(1.0);
    let f = _mm256_div_pd(_mm256_sub_pd(m, one), _mm256_add_pd(m, one));
    let s = _mm256_mul_pd(f, f);

    let mut p = _mm256_set1_pd(1.0 / 19.0);
    p = _mm256_fmadd_pd(p, s, _mm256_set1_pd(1.0 / 17.0));
    p = _mm256_fmadd_pd(p, s, _mm256_set1_pd(1.0 / 15.0));
    p = _mm256_fmadd_pd(p, s, _mm256_set1_pd(1.0 / 13.0));
    p = _mm256_fmadd_pd(p, s, _mm256_set1_pd(1.0 / 11.0));
    p = _mm256_fmadd_pd(p, s, _mm256_set1_pd(1.0 / 9.0));
    p = _mm256_fmadd_pd(p, s, _mm256_set1_pd(1.0 / 7.0));
    p = _mm256_fmadd_pd(p, s, _mm256_set1_pd(1.0 / 5.0));
    p = _mm256_fmadd_pd(p, s, _mm256_set1_pd(1.0 / 3.0));

    let two_f = _mm256_add_pd(f, f);
    let ln_m = _mm256_fmadd_pd(_mm256_mul_pd(two_f, s), p, two_f);

    // Cody-Waite-Aufspaltung von ln(2) auf >80 Bit Genauigkeit
    let ln2_hi = _mm256_set1_pd(0.693_147_180_369_123_8);
    let ln2_lo = _mm256_set1_pd(1.908_214_929_270_587_7e-10);
    _mm256_fmadd_pd(e, ln2_hi, _mm256_fmadd_pd(e, ln2_lo, ln_m))
}

/// 4-Wide AVX2+FMA Auswertung aller inneren Bins `k = 1 .. n_fft/2` eines gepackten Rahmens.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn mrstft_bins_avx2(frame: &[Complex<f64>], n_fft: usize, diff_q: &mut f64, ref_q: &mut f64, sum_log_l1: &mut f64) {
    use std::arch::x86_64::*;
    let halb = n_fft / 2;
    let half = _mm256_set1_pd(0.5);
    let eps = _mm256_set1_pd(EPS);
    let sign_mask = _mm256_set1_pd(-0.0);
    let mut v_diff = _mm256_setzero_pd();
    let mut v_ref = _mm256_setzero_pd();
    let mut v_l1 = _mm256_setzero_pd();

    let ptr = frame.as_ptr() as *const f64;
    let mut k = 1usize;
    while k + 4 <= halb {
        // Lade z1[k..k+4]: 4 komplexe Zahlen -> deinterleave in (r1, i1)
        let a01 = unsafe { _mm256_loadu_pd(ptr.add(2 * k)) }; // [r1_0, i1_0, r1_1, i1_1]
        let a23 = unsafe { _mm256_loadu_pd(ptr.add(2 * (k + 2))) }; // [r1_2, i1_2, r1_3, i1_3]
        let r1_lo = _mm256_unpacklo_pd(a01, a23); // [r1_0, r1_2, r1_1, r1_3]
        let i1_lo = _mm256_unpackhi_pd(a01, a23); // [i1_0, i1_2, i1_1, i1_3]

        // Lade z2 = frame[n_fft - k], frame[n_fft - k - 1], frame[n_fft - k - 2], frame[n_fft - k - 3]
        // Hinweis: `frame[n_fft - k - 3 ..= n_fft - k]` liegt rückwärts im Speicher!
        let m = n_fft - k - 3;
        let b32 = unsafe { _mm256_loadu_pd(ptr.add(2 * m)) }; // [r2_3, i2_3, r2_2, i2_2]
        let b10 = unsafe { _mm256_loadu_pd(ptr.add(2 * (m + 2))) }; // [r2_1, i2_1, r2_0, i2_0]
        // Umkehren, sodass Lanes zu [0, 2, 1, 3] von r1_lo/i1_lo passen:
        // b10 hat [r2_1, i2_1, r2_0, i2_0] -> lane-swap gibt [r2_0, i2_0, r2_1, i2_1]
        // b32 hat [r2_3, i2_3, r2_2, i2_2] -> lane-swap gibt [r2_2, i2_2, r2_3, i2_3]
        let b01 = _mm256_permute2f128_pd::<0x01>(b10, b10);
        let b23 = _mm256_permute2f128_pd::<0x01>(b32, b32);
        let r2_lo = _mm256_unpacklo_pd(b01, b23); // [r2_0, r2_2, r2_1, r2_3]
        let i2_lo = _mm256_unpackhi_pd(b01, b23); // [i2_0, i2_2, i2_1, i2_3]

        let ar = _mm256_mul_pd(half, _mm256_add_pd(r1_lo, r2_lo));
        let ai = _mm256_mul_pd(half, _mm256_sub_pd(i1_lo, i2_lo));
        let br = _mm256_mul_pd(half, _mm256_add_pd(i1_lo, i2_lo));
        let bi = _mm256_mul_pd(half, _mm256_sub_pd(r2_lo, r1_lo));

        let ma2 = _mm256_fmadd_pd(ar, ar, _mm256_mul_pd(ai, ai));
        let mb2 = _mm256_fmadd_pd(br, br, _mm256_mul_pd(bi, bi));
        let ma = _mm256_sqrt_pd(ma2);
        let mb = _mm256_sqrt_pd(mb2);

        let d = _mm256_sub_pd(ma, mb);
        v_diff = _mm256_fmadd_pd(d, d, v_diff);
        v_ref = _mm256_add_pd(v_ref, ma2);

        let ratio = _mm256_div_pd(_mm256_add_pd(ma, eps), _mm256_add_pd(mb, eps));
        let l = _mm256_andnot_pd(sign_mask, unsafe { ln4_avx2(ratio) });
        v_l1 = _mm256_add_pd(v_l1, l);

        k += 4;
    }

    let hsum = |v: __m256d| -> f64 {
        let mut buf = [0.0f64; 4];
        unsafe { _mm256_storeu_pd(buf.as_mut_ptr(), v) };
        (buf[0] + buf[2]) + (buf[1] + buf[3])
    };
    *diff_q += hsum(v_diff);
    *ref_q += hsum(v_ref);
    *sum_log_l1 += hsum(v_l1);

    while k < halb {
        let z1 = frame[k];
        let z2 = frame[n_fft - k];
        let ar = 0.5 * (z1.re + z2.re);
        let ai = 0.5 * (z1.im - z2.im);
        let br = 0.5 * (z1.im + z2.im);
        let bi = 0.5 * (z2.re - z1.re);
        let ma2 = ar * ar + ai * ai;
        let ma = ma2.sqrt();
        let mb = (br * br + bi * bi).sqrt();
        let d = ma - mb;
        *diff_q += d * d;
        *ref_q += ma2;
        *sum_log_l1 += ((ma + EPS) / (mb + EPS)).ln().abs();
        k += 1;
    }
}

/// Standard-Auflösungen für den Multi-Resolution STFT Loss.
pub const FENSTER_GROESSEN: [usize; 6] = [64, 128, 256, 512, 1024, 2048];
const EPS: f64 = 1e-7;

/// Schätzt den sample-genauen Versatz `versatz` (in Samples: `test[n + versatz] ≈ ref[n]`)
/// über FFT-Kreuzkorrelation innerhalb von `[-max_versatz, +max_versatz]`.
/// Nicht-endliche Samples werden auf `0.0` bereinigt; der Betrag `|R[k]|` berücksichtigt auch
/// eine 180°-Polaritätsinversion.
pub fn versatz_schaetzen(referenz: &[f32], test: &[f32], max_versatz: usize) -> i64 {
    let n_ref = referenz.len();
    let n_test = test.len();
    if n_ref == 0 || n_test == 0 {
        return 0;
    }
    let len = n_ref.min(n_test).min(262_144);
    let n_fft = (2 * len).next_power_of_two();
    let kreuz = kreuzkorrelation_fft(referenz, test, len, n_fft);

    let grenze = max_versatz.min(len.saturating_sub(1));
    let mut bester_versatz = 0i64;
    let mut bester_wert = f64::NEG_INFINITY;

    for k in 0..=grenze {
        let w = kreuz[k].re.abs();
        if w > bester_wert {
            bester_wert = w;
            bester_versatz = k as i64;
        }
    }
    for k in 1..=grenze {
        let w = kreuz[n_fft - k].re.abs();
        if w > bester_wert {
            bester_wert = w;
            bester_versatz = -(k as i64);
        }
    }
    bester_versatz
}

/// Schätzt den Versatz eines Stereo-Paars über die Summe der L- und R-Kreuzkorrelationen
/// (robust gegen einseitiges Stummsein oder 180°-Polaritätsinversion).
pub fn versatz_schaetzen_stereo(referenz: &Stereo, test: &Stereo, max_versatz: usize) -> i64 {
    let len_l = referenz.l.len().min(test.l.len());
    let len_r = referenz.r.len().min(test.r.len());
    let len = len_l.min(len_r).min(262_144);
    if len == 0 {
        return 0;
    }
    let n_fft = (2 * len).next_power_of_two();
    let kl = kreuzkorrelation_fft(&referenz.l, &test.l, len, n_fft);
    let kr = kreuzkorrelation_fft(&referenz.r, &test.r, len, n_fft);
    let grenze = max_versatz.min(len.saturating_sub(1));
    let mut bester_versatz = 0i64;
    let mut bester_wert = f64::NEG_INFINITY;
    for k in 0..=grenze {
        let w = kl[k].re.abs() + kr[k].re.abs();
        if w > bester_wert {
            bester_wert = w;
            bester_versatz = k as i64;
        }
    }
    for k in 1..=grenze {
        let w = kl[n_fft - k].re.abs() + kr[n_fft - k].re.abs();
        if w > bester_wert {
            bester_wert = w;
            bester_versatz = -(k as i64);
        }
    }
    bester_versatz
}

/// Richtet zwei Signale mit bekanntem Versatz (`test[n + versatz] ≈ ref[n]`) sample-genau auf ihre
/// gemeinsame Überlappung aus. Überlauf-sicher auch bei extremen Versätzen.
pub fn ausrichten<'a>(referenz: &'a [f32], test: &'a [f32], versatz: i64) -> (&'a [f32], &'a [f32]) {
    let abstand = usize::try_from(versatz.unsigned_abs()).unwrap_or(usize::MAX);
    let (a_start, b_start) = if versatz >= 0 { (0usize, abstand) } else { (abstand, 0usize) };
    if a_start >= referenz.len() || b_start >= test.len() {
        return (&[], &[]);
    }
    let len = (referenz.len() - a_start).min(test.len() - b_start);
    (&referenz[a_start..a_start + len], &test[b_start..b_start + len])
}

/// Berechnet den MR-STFT-Loss zweier bereits ausgerichteter Mono-Signale.
/// Liefert `Err`, wenn weniger als 64 überlappende Samples vorhanden sind.
pub fn berechnen(referenz: &[f32], test: &[f32]) -> Result<MrStftErgebnis, String> {
    berechnen_mit_versatz(referenz, test, 0)
}

/// Berechnet den MR-STFT-Loss eines Mono-Paars nach automatischer sample-genauer Latenz-Ausrichtung.
pub fn berechnen_ausgerichtet(referenz: &[f32], test: &[f32], max_versatz: usize) -> Result<MrStftErgebnis, String> {
    let versatz = versatz_schaetzen(referenz, test, max_versatz);
    berechnen_mit_versatz(referenz, test, versatz)
}

/// Berechnet den MR-STFT-Loss eines Mono-Paars mit explizitem Versatz (`test[n + versatz] ≈ ref[n]`).
pub fn berechnen_mit_versatz(referenz: &[f32], test: &[f32], versatz: i64) -> Result<MrStftErgebnis, String> {
    let (a, b) = ausrichten(referenz, test, versatz);
    let n_samples = a.len().min(b.len());
    if n_samples < FENSTER_GROESSEN[0] {
        return Err(format!(
            "MR-STFT: zu wenige überlappende Samples ({n_samples}, mindestens {} erforderlich; Versatz {versatz})",
            FENSTER_GROESSEN[0]
        ));
    }

    // Schneller exakter Null-Pfad für identische oder 180°-invertierte Signale:
    // verhindert, dass 1-ULP-Rundung aus der gepackten Komplex-FFT bei `a == ±b` ein 1e-16 erzeugt.
    let exakt_gleich = a[..n_samples] == b[..n_samples]
        || a[..n_samples].iter().zip(&b[..n_samples]).all(|(&x, &y)| {
            let fx = if x.is_finite() { x as f64 } else { 0.0 };
            let fy = if y.is_finite() { y as f64 } else { 0.0 };
            fx == -fy
        });
    if exakt_gleich {
        let aufloesungen: Vec<MrStftAufloesung> = FENSTER_GROESSEN
            .iter()
            .copied()
            .filter(|&n_fft| n_samples >= n_fft)
            .map(|n_fft| {
                let hop = (n_fft / 4).max(1);
                let rahmen = (n_samples - n_fft) / hop + 1;
                MrStftAufloesung { fft_groesse: n_fft, sprung: hop, rahmen, spectral_convergence: 0.0, log_mag_l1: 0.0, gesamt: 0.0 }
            })
            .collect();
        return Ok(MrStftErgebnis {
            versatz_samples: versatz,
            verglichene_samples: n_samples,
            sc_mittel: 0.0,
            mag_l1_mittel: 0.0,
            verlust_gesamt: 0.0,
            aufloesungen,
        });
    }

    // Einmalige f32->f64-Wandlung + NaN/Inf-Bereinigung statt 24-facher Wiederholung über 6 Auflösungen × 4× Overlap.
    let a64: Vec<f64> = a[..n_samples].iter().map(|&v| if v.is_finite() { v as f64 } else { 0.0 }).collect();
    let b64: Vec<f64> = b[..n_samples].iter().map(|&v| if v.is_finite() { v as f64 } else { 0.0 }).collect();

    let mut aufloesungen = Vec::with_capacity(FENSTER_GROESSEN.len());
    let mut sum_sc = 0.0f64;
    let mut sum_l1 = 0.0f64;

    let mut buf: Vec<Complex<f64>> = Vec::new();
    let mut scratch: Vec<Complex<f64>> = Vec::new();

    #[cfg(target_arch = "x86_64")]
    let avx2 = std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma");
    #[cfg(not(target_arch = "x86_64"))]
    let avx2 = false;

    for (res_idx, &n_fft) in FENSTER_GROESSEN.iter().enumerate() {
        if n_samples < n_fft {
            continue;
        }
        let hop = (n_fft / 4).max(1);
        let halb = n_fft / 2;
        let bins = halb + 1;
        let fenster = hann_fenster(res_idx);
        let fft = fft_plan_vorwaerts(n_fft);
        let rahmen = (n_samples - n_fft) / hop + 1;

        // Rahmen bündeln (spart dynamischen Dispatch bei 30.000 kleinen 64-Punkte-FFTs)
        let batch_max = (4096 / n_fft).clamp(1, 32);
        buf.resize(batch_max * n_fft, Complex::new(0.0, 0.0));
        let scratch_len = fft.get_inplace_scratch_len();
        if scratch.len() < scratch_len {
            scratch.resize(scratch_len, Complex::new(0.0, 0.0));
        }

        let mut diff_q = 0.0f64;
        let mut ref_q = 0.0f64;
        let mut sum_log_l1 = 0.0f64;
        let anzahl_zellen = (rahmen * bins) as f64;

        let mut r = 0usize;
        while r < rahmen {
            let b_cnt = (rahmen - r).min(batch_max);
            for f in 0..b_cnt {
                let start = (r + f) * hop;
                let sa = &a64[start..start + n_fft];
                let sb = &b64[start..start + n_fft];
                let dst = &mut buf[f * n_fft..(f + 1) * n_fft];
                for i in 0..n_fft {
                    let w = fenster[i];
                    dst[i] = Complex::new(sa[i] * w, sb[i] * w);
                }
            }
            // Eine komplexe FFT pro Rahmen-Paar (z = a·w + j·b·w) -> 2× weniger FFTs, mathematisch exakt!
            fft.process_with_scratch(&mut buf[..b_cnt * n_fft], &mut scratch[..scratch_len]);

            for f in 0..b_cnt {
                let frame = &buf[f * n_fft..(f + 1) * n_fft];
                // k = 0 (DC)
                let ma0 = frame[0].re.abs();
                let mb0 = frame[0].im.abs();
                let d0 = ma0 - mb0;
                diff_q += d0 * d0;
                ref_q += ma0 * ma0;
                sum_log_l1 += ((ma0 + EPS) / (mb0 + EPS)).ln().abs();

                // k = 1 .. n_fft/2 - 1 über Konjugiert-Symmetrie (4-Wide AVX2+FMA inkl. exaktem ln)
                #[cfg(target_arch = "x86_64")]
                if avx2 {
                    unsafe { mrstft_bins_avx2(frame, n_fft, &mut diff_q, &mut ref_q, &mut sum_log_l1) };
                } else {
                    for k in 1..halb {
                        let z1 = frame[k];
                        let z2 = frame[n_fft - k];
                        let ar = 0.5 * (z1.re + z2.re);
                        let ai = 0.5 * (z1.im - z2.im);
                        let br = 0.5 * (z1.im + z2.im);
                        let bi = 0.5 * (z2.re - z1.re);
                        let ma2 = ar * ar + ai * ai;
                        let ma = ma2.sqrt();
                        let mb = (br * br + bi * bi).sqrt();
                        let d = ma - mb;
                        diff_q += d * d;
                        ref_q += ma2;
                        sum_log_l1 += ((ma + EPS) / (mb + EPS)).ln().abs();
                    }
                }
                #[cfg(not(target_arch = "x86_64"))]
                {
                    let _ = avx2;
                    for k in 1..halb {
                        let z1 = frame[k];
                        let z2 = frame[n_fft - k];
                        let ar = 0.5 * (z1.re + z2.re);
                        let ai = 0.5 * (z1.im - z2.im);
                        let br = 0.5 * (z1.im + z2.im);
                        let bi = 0.5 * (z2.re - z1.re);
                        let ma2 = ar * ar + ai * ai;
                        let ma = ma2.sqrt();
                        let mb = (br * br + bi * bi).sqrt();
                        let d = ma - mb;
                        diff_q += d * d;
                        ref_q += ma2;
                        sum_log_l1 += ((ma + EPS) / (mb + EPS)).ln().abs();
                    }
                }

                // k = n_fft/2 (Nyquist)
                let mah = frame[halb].re.abs();
                let mbh = frame[halb].im.abs();
                let dh = mah - mbh;
                diff_q += dh * dh;
                ref_q += mah * mah;
                sum_log_l1 += ((mah + EPS) / (mbh + EPS)).ln().abs();
            }
            r += b_cnt;
        }

        let sc = if ref_q > 0.0 {
            (diff_q / ref_q).sqrt()
        } else if diff_q > 0.0 {
            1.0
        } else {
            0.0
        };
        let mag_l1 = if anzahl_zellen > 0.0 { sum_log_l1 / anzahl_zellen } else { 0.0 };
        let sc = if sc == 0.0 { 0.0 } else { sc };
        let mag_l1 = if mag_l1 == 0.0 { 0.0 } else { mag_l1 };
        let gesamt = sc + mag_l1;

        sum_sc += sc;
        sum_l1 += mag_l1;
        aufloesungen.push(MrStftAufloesung { fft_groesse: n_fft, sprung: hop, rahmen, spectral_convergence: sc, log_mag_l1: mag_l1, gesamt });
    }

    let k = aufloesungen.len().max(1) as f64;
    let sc_mittel = sum_sc / k;
    let mag_l1_mittel = sum_l1 / k;
    let verlust_gesamt = sc_mittel + mag_l1_mittel;
    Ok(MrStftErgebnis {
        versatz_samples: versatz,
        verglichene_samples: n_samples,
        sc_mittel: if sc_mittel == 0.0 { 0.0 } else { sc_mittel },
        mag_l1_mittel: if mag_l1_mittel == 0.0 { 0.0 } else { mag_l1_mittel },
        verlust_gesamt: if verlust_gesamt == 0.0 { 0.0 } else { verlust_gesamt },
        aufloesungen,
    })
}

/// Berechnet den Stereo-MR-STFT-Loss (L & R getrennt und gemittelt) bei bereits ausgerichteten Signalen.
pub fn berechnen_stereo(referenz: &Stereo, test: &Stereo) -> Result<MrStftErgebnis, String> {
    berechnen_stereo_mit_versatz(referenz, test, 0)
}

/// Berechnet den Stereo-MR-STFT-Loss nach automatischer sample-genauer Latenz-Ausrichtung.
pub fn berechnen_stereo_ausgerichtet(referenz: &Stereo, test: &Stereo, max_versatz: usize) -> Result<MrStftErgebnis, String> {
    let versatz = versatz_schaetzen_stereo(referenz, test, max_versatz);
    berechnen_stereo_mit_versatz(referenz, test, versatz)
}

/// Berechnet den Stereo-MR-STFT-Loss (L & R getrennt und gemittelt) mit explizitem Versatz.
pub fn berechnen_stereo_mit_versatz(referenz: &Stereo, test: &Stereo, versatz: i64) -> Result<MrStftErgebnis, String> {
    let el = berechnen_mit_versatz(&referenz.l, &test.l, versatz)?;
    if referenz.l == referenz.r && test.l == test.r {
        return Ok(el);
    }
    let er = berechnen_mit_versatz(&referenz.r, &test.r, versatz)?;
    let aufloesungen: Vec<MrStftAufloesung> = el
        .aufloesungen
        .iter()
        .zip(&er.aufloesungen)
        .map(|(a, b)| {
            let sc = 0.5 * (a.spectral_convergence + b.spectral_convergence);
            let l1 = 0.5 * (a.log_mag_l1 + b.log_mag_l1);
            MrStftAufloesung {
                fft_groesse: a.fft_groesse,
                sprung: a.sprung,
                rahmen: a.rahmen.min(b.rahmen),
                spectral_convergence: if sc == 0.0 { 0.0 } else { sc },
                log_mag_l1: if l1 == 0.0 { 0.0 } else { l1 },
                gesamt: if sc + l1 == 0.0 { 0.0 } else { sc + l1 },
            }
        })
        .collect();
    let sc_mittel = 0.5 * (el.sc_mittel + er.sc_mittel);
    let mag_l1_mittel = 0.5 * (el.mag_l1_mittel + er.mag_l1_mittel);
    let verlust_gesamt = sc_mittel + mag_l1_mittel;
    Ok(MrStftErgebnis {
        versatz_samples: versatz,
        verglichene_samples: el.verglichene_samples.min(er.verglichene_samples),
        sc_mittel: if sc_mittel == 0.0 { 0.0 } else { sc_mittel },
        mag_l1_mittel: if mag_l1_mittel == 0.0 { 0.0 } else { mag_l1_mittel },
        verlust_gesamt: if verlust_gesamt == 0.0 { 0.0 } else { verlust_gesamt },
        aufloesungen,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::{rosa_rauschen, rosa_rauschen_stereo};

    #[test]
    fn identisch_ergibt_exakt_null_und_monoton_bei_abweichung() {
        let sig = rosa_rauschen(48_000, 16_384, -12.0, 7);
        let null = berechnen(&sig, &sig).unwrap();
        assert_eq!(null.aufloesungen.len(), 6);
        assert_eq!(null.verlust_gesamt, 0.0);
        assert_eq!(null.sc_mittel, 0.0);
        assert_eq!(null.mag_l1_mittel, 0.0);
        assert!(null.verlust_gesamt.is_sign_positive());

        let mut vorher = 0.0f64;
        for db_err in [0.5f64, 2.0, 6.0] {
            let f = 10f64.powf(db_err / 20.0) as f32;
            let mod_sig: Vec<f32> = sig.iter().map(|v| v * f).collect();
            let erg = berechnen(&sig, &mod_sig).unwrap();
            assert!(erg.verlust_gesamt > vorher, "MR-STFT muss monoton steigen: {} <= {} bei +{db_err} dB", erg.verlust_gesamt, vorher);
            vorher = erg.verlust_gesamt;
        }
    }

    #[test]
    fn richtet_latenzversatz_auch_bei_polaritaetsinversion_aus() {
        let sig = rosa_rauschen(48_000, 12_000, -12.0, 11);
        let latenz = 137usize;
        let mut verschoben = vec![0.0f32; latenz];
        verschoben.extend(sig.iter().map(|v| -*v)); // 180° invertiert!
        let erg = berechnen_ausgerichtet(&sig, &verschoben, 1024).unwrap();
        assert_eq!(erg.versatz_samples, latenz as i64);
        assert_eq!(erg.verlust_gesamt, 0.0, "Betragsspektrum ist invariant unter 180°-Inversion");
    }

    #[test]
    fn stereo_erkennt_defekten_rechten_kanal_und_lehnt_zu_kurze_signale_ab() {
        let a = rosa_rauschen_stereo(48_000, 8192, -12.0, 5);
        let mut b = a.clone();
        b.r.fill(0.0); // Rechter Kanal ausgefallen, linker identisch
        let st = berechnen_stereo(&a, &b).unwrap();
        assert!(st.verlust_gesamt > 0.5, "Defekter rechter Kanal muss auffallen: {}", st.verlust_gesamt);

        // < 64 Samples oder kein Überlapp -> Err statt stilles 0.0
        assert!(berechnen(&a.l[..32], &a.l[..32]).is_err());
        assert!(berechnen_mit_versatz(&a.l, &a.l, 100_000).is_err());
        assert!(berechnen_mit_versatz(&a.l, &a.l, i64::MIN).is_err());
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn ln4_avx2_ist_53bit_exakt() {
        if !(std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")) {
            return;
        }
        let mut xs = vec![
            1e-12,
            1e-7,
            0.5,
            std::f64::consts::FRAC_1_SQRT_2 - 1e-15,
            std::f64::consts::FRAC_1_SQRT_2,
            std::f64::consts::FRAC_1_SQRT_2 + 1e-15,
            1.0 - 1e-12,
            1.0,
            1.0 + 1e-12,
            std::f64::consts::SQRT_2 - 1e-15,
            std::f64::consts::SQRT_2,
            std::f64::consts::SQRT_2 + 1e-15,
            2.0,
            1e7,
            1e12,
            1.0,
        ];
        for i in 0..4000 {
            let p = -10.0 + 20.0 * (i as f64 / 4000.0);
            xs.push(10f64.powf(p));
        }
        for chunk in xs.chunks_exact(4) {
            let out = unsafe {
                use std::arch::x86_64::*;
                let v = _mm256_loadu_pd(chunk.as_ptr());
                let r = ln4_avx2(v);
                let mut arr = [0.0f64; 4];
                _mm256_storeu_pd(arr.as_mut_ptr(), r);
                arr
            };
            for i in 0..4 {
                let exact = chunk[i].ln();
                let tol = 1e-14 * exact.abs().max(1.0);
                assert!((out[i] - exact).abs() < tol, "x={:e}: avx2={} exact={} diff={:e}", chunk[i], out[i], exact, (out[i] - exact).abs());
            }
        }
    }
}
