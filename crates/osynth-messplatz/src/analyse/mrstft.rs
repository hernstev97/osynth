//! Multi-Resolution STFT Loss (MR-STFT) für objektives Referenz-Matching zweier Renders
//! (eigenes Gerät vs. Referenz-Plugin / WAV-Referenz) nach sample-genauer Latenz-Ausrichtung.
//!
//! Berechnet für jede FFT-Fenstergröße aus `[64, 128, 256, 512, 1024, 2048]` (Hann-Fenster,
//! Hop = N/4):
//! * **Spectral Convergence (SC):** `|| |S_ref| − |S_test| ||_F / || |S_ref| ||_F`
//! * **Log-Magnitude-L1:** `mean | ln(|S_ref| + ε) − ln(|S_test| + ε) |` mit `ε = 10⁻⁷`
//! * **Gesamt je Auflösung:** `SC + Log-Magnitude-L1`
//! * **MR-STFT gesamt:** Mittel über alle aktiven Auflösungen.
use crate::analyse::fft_reell;
use crate::ergebnis::{MrStftAufloesung, MrStftErgebnis};
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use std::f64::consts::PI;

/// Standard-Auflösungen für den Multi-Resolution STFT Loss.
pub const FENSTER_GROESSEN: [usize; 6] = [64, 128, 256, 512, 1024, 2048];
const EPS: f64 = 1e-7;

/// Schätzt den sample-genauen Versatz `versatz` (in Samples: `test[n + versatz] ≈ ref[n]`)
/// über FFT-Kreuzkorrelation innerhalb von `[-max_versatz, +max_versatz]`.
pub fn versatz_schaetzen(referenz: &[f32], test: &[f32], max_versatz: usize) -> i64 {
    let n_ref = referenz.len();
    let n_test = test.len();
    if n_ref == 0 || n_test == 0 {
        return 0;
    }
    // Auf maximal 262144 Samples (~5,4 s bei 48 kHz) begrenzen, damit die Kreuzkorrelation flott bleibt
    let len = n_ref.min(n_test).min(262_144);
    let n_fft = (2 * len).next_power_of_two();
    let aa = fft_reell(referenz[..len].iter().map(|v| *v as f64), n_fft);
    let bb = fft_reell(test[..len].iter().map(|v| *v as f64), n_fft);
    // R[k] = Σ test[n + k] * ref[n] = IFFT(FFT(test) * conj(FFT(ref)))
    let mut kreuz: Vec<Complex<f64>> = bb.iter().zip(&aa).map(|(b, a)| b * a.conj()).collect();
    FftPlanner::<f64>::new().plan_fft_inverse(n_fft).process(&mut kreuz);

    let grenze = max_versatz.min(len.saturating_sub(1));
    let mut bester_versatz = 0i64;
    let mut bester_wert = f64::NEG_INFINITY;

    // Positive Versätze: test ist verzögert gegenüber ref (k = 0 ..= grenze)
    for k in 0..=grenze {
        let w = kreuz[k].re;
        if w > bester_wert {
            bester_wert = w;
            bester_versatz = k as i64;
        }
    }
    // Negative Versätze: test eilt ref voraus (k = n_fft - grenze .. n_fft)
    for k in 1..=grenze {
        let w = kreuz[n_fft - k].re;
        if w > bester_wert {
            bester_wert = w;
            bester_versatz = -(k as i64);
        }
    }
    bester_versatz
}

/// Richtet zwei Signale mit bekanntem Versatz (`test[n + versatz] ≈ ref[n]`) sample-genau auf ihre
/// gemeinsame Überlappung aus.
pub fn ausrichten<'a>(referenz: &'a [f32], test: &'a [f32], versatz: i64) -> (&'a [f32], &'a [f32]) {
    let (a_start, b_start) = if versatz >= 0 { (0usize, versatz as usize) } else { ((-versatz) as usize, 0usize) };
    if a_start >= referenz.len() || b_start >= test.len() {
        return (&[], &[]);
    }
    let len = (referenz.len() - a_start).min(test.len() - b_start);
    (&referenz[a_start..a_start + len], &test[b_start..b_start + len])
}

/// Berechnet den MR-STFT-Loss zweier bereits sample-genau ausgerichteter Signale.
pub fn berechnen(referenz: &[f32], test: &[f32]) -> MrStftErgebnis {
    berechnen_mit_versatz(referenz, test, 0)
}

/// Berechnet den MR-STFT-Loss nach automatischer sample-genauer Latenz-Ausrichtung per
/// Kreuzkorrelation (`±max_versatz` Samples).
pub fn berechnen_ausgerichtet(referenz: &[f32], test: &[f32], max_versatz: usize) -> MrStftErgebnis {
    let versatz = versatz_schaetzen(referenz, test, max_versatz);
    berechnen_mit_versatz(referenz, test, versatz)
}

/// Berechnet den MR-STFT-Loss mit explizitem Versatz (`test[n + versatz] ≈ ref[n]`).
pub fn berechnen_mit_versatz(referenz: &[f32], test: &[f32], versatz: i64) -> MrStftErgebnis {
    let (a, b) = ausrichten(referenz, test, versatz);
    let n_samples = a.len().min(b.len());
    if n_samples < 64 {
        return MrStftErgebnis { versatz_samples: versatz, verglichene_samples: n_samples, sc_mittel: 0.0, mag_l1_mittel: 0.0, verlust_gesamt: 0.0, aufloesungen: Vec::new() };
    }

    let mut planer = FftPlanner::<f64>::new();
    let mut aufloesungen = Vec::new();
    let mut sum_sc = 0.0f64;
    let mut sum_l1 = 0.0f64;

    for &n_fft in &FENSTER_GROESSEN {
        if n_samples < n_fft {
            continue;
        }
        let hop = (n_fft / 4).max(1);
        let bins = n_fft / 2 + 1;
        let fenster: Vec<f64> = (0..n_fft).map(|i| 0.5 * (1.0 - (2.0 * PI * i as f64 / n_fft as f64).cos())).collect();
        let fft = planer.plan_fft_forward(n_fft);
        let rahmen = (n_samples - n_fft) / hop + 1;

        let mut buf_a = vec![Complex::new(0.0, 0.0); n_fft];
        let mut buf_b = vec![Complex::new(0.0, 0.0); n_fft];

        let mut diff_q = 0.0f64;
        let mut ref_q = 0.0f64;
        let mut sum_log_l1 = 0.0f64;
        let anzahl_zellen = (rahmen * bins) as f64;

        for r in 0..rahmen {
            let start = r * hop;
            for i in 0..n_fft {
                let va = a[start + i] as f64;
                let vb = b[start + i] as f64;
                buf_a[i] = Complex::new(if va.is_finite() { va * fenster[i] } else { 0.0 }, 0.0);
                buf_b[i] = Complex::new(if vb.is_finite() { vb * fenster[i] } else { 0.0 }, 0.0);
            }
            fft.process(&mut buf_a);
            fft.process(&mut buf_b);

            for k in 0..bins {
                let ma = buf_a[k].norm();
                let mb = buf_b[k].norm();
                let d = ma - mb;
                diff_q += d * d;
                ref_q += ma * ma;
                sum_log_l1 += ((ma + EPS).ln() - (mb + EPS).ln()).abs();
            }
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
    MrStftErgebnis {
        versatz_samples: versatz,
        verglichene_samples: n_samples,
        sc_mittel: if sc_mittel == 0.0 { 0.0 } else { sc_mittel },
        mag_l1_mittel: if mag_l1_mittel == 0.0 { 0.0 } else { mag_l1_mittel },
        verlust_gesamt: if verlust_gesamt == 0.0 { 0.0 } else { verlust_gesamt },
        aufloesungen,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::rosa_rauschen;

    #[test]
    fn identisch_ergibt_exakt_null_und_monoton_bei_abweichung() {
        let sig = rosa_rauschen(48_000, 16_384, -12.0, 7);
        let null = berechnen(&sig, &sig);
        assert_eq!(null.aufloesungen.len(), 6);
        assert_eq!(null.verlust_gesamt, 0.0);
        assert_eq!(null.sc_mittel, 0.0);
        assert_eq!(null.mag_l1_mittel, 0.0);
        assert!(null.verlust_gesamt.is_sign_positive());

        // Monoton steigend bei zunehmender Abweichung (Pegeländerung 0,5 / 2,0 / 6,0 dB)
        let mut vorher = 0.0f64;
        for db_err in [0.5f64, 2.0, 6.0] {
            let f = 10f64.powf(db_err / 20.0) as f32;
            let mod_sig: Vec<f32> = sig.iter().map(|v| v * f).collect();
            let erg = berechnen(&sig, &mod_sig);
            assert!(erg.verlust_gesamt > vorher, "MR-STFT muss monoton steigen: {} <= {} bei +{db_err} dB", erg.verlust_gesamt, vorher);
            vorher = erg.verlust_gesamt;
        }
    }

    #[test]
    fn richtet_latenzversatz_samplegenau_aus() {
        let sig = rosa_rauschen(48_000, 12_000, -12.0, 11);
        let latenz = 137usize;
        let mut verschoben = vec![0.0f32; latenz];
        verschoben.extend_from_slice(&sig);
        let erg = berechnen_ausgerichtet(&sig, &verschoben, 1024);
        assert_eq!(erg.versatz_samples, latenz as i64);
        assert_eq!(erg.verlust_gesamt, 0.0);
    }
}
