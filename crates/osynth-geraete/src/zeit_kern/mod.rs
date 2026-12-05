//! Gemeinsamer Zeit- & Modulations-DSP-Kern für OSYNTH (`OSY-124` Raumhall, `OSY-125` Echo,
//! und direkter Baukasten für `0304` Flanger, Phaser & Chorus `OSY-139`).
//!
//! ## Echtzeit-Vertrag
//! * Reserviert Speicher ausschließlich in `neu(...)` (außerhalb des Audio-Threads).
//! * Alle Rechenfunktionen sind 64-Bit-genau, lock- und allokationsfrei, selbstheilend gegen
//!   `NaN`/`Inf`, denormalsicher und blockgrößen-invariant.
//! * Saubere Skalierung über 44,1 / 48 / 88,2 / 96 kHz.
pub mod allpass;
pub mod charakter;
pub mod modulation;
pub mod spezial;
pub mod verzoegerung;

pub use allpass::{
    Allpass1, AllpassBiquad1, AllpassBiquad2, BARBERPOLE_STUFEN, BarberpoleKette, DiffusorKette4,
    DispersionsKette, MAX_DISPERSION_STUFEN,
};
pub use charakter::{
    AsymTanh, BbdStufe, FeedbackLimiter, FetStufe, OptoStufe, TapeStufe, VintageDigitalModus,
    VintageDigitalStufe, asymmetrisch_tanh,
};
pub use modulation::{
    DaempfungsFilter, DaempfungsSatz, DcBlocker, DuckingFolger, EinpolHochpass, EinpolTiefpass,
    EnsembleLfo, LfoWelle, MehrphasenLfo, TptSvf,
};
pub use spezial::{DualWindowPitchShifter, HilbertFreqShifter};
pub use verzoegerung::{GleitVerzoegerung, Verzoegerung, ZeitWechselModus};

/// Schnelle normierte 16-Kanal-Walsh-Hadamard-Transformation (`H₁₆ / 4`, exakt unitär & orthogonal).
///
/// `(B)` Energieerhaltende Rückkopplungsmatrix für 16-Kanal-FDN-Hall (Jot 1991 / Smith):
/// `‖H₁₆/4 · x‖₂ = ‖x‖₂`, maximal dichte Kreuzkopplung mit nur 64 Additionen/Subtraktionen.
#[inline]
pub fn hadamard_16(v: &mut [f64; 16]) {
    let mut step = 1;
    while step < 16 {
        let mut i = 0;
        while i < 16 {
            for j in 0..step {
                let a = v[i + j];
                let b = v[i + j + step];
                v[i + j] = a + b;
                v[i + j + step] = a - b;
            }
            i += step * 2;
        }
        step *= 2;
    }
    for x in v.iter_mut() {
        *x *= 0.25;
    }
}

/// Schnelle normierte 8-Kanal-Walsh-Hadamard-Transformation (`H₈ / √8`, exakt unitär & orthogonal).
#[inline]
pub fn hadamard_8(v: &mut [f64; 8]) {
    const INV_SQRT8: f64 = 0.353_553_390_593_273_8;
    let mut step = 1;
    while step < 8 {
        let mut i = 0;
        while i < 8 {
            for j in 0..step {
                let a = v[i + j];
                let b = v[i + j + step];
                v[i + j] = a + b;
                v[i + j + step] = a - b;
            }
            i += step * 2;
        }
        step *= 2;
    }
    for x in v.iter_mut() {
        *x *= INV_SQRT8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustfft::{FftPlanner, num_complex::Complex};
    use std::f64::consts::TAU;

    fn fft_betrag(x: &[f64]) -> Vec<f64> {
        let n = x.len();
        let mut buf: Vec<Complex<f64>> = x.iter().map(|&v| Complex::new(v, 0.0)).collect();
        FftPlanner::new().plan_fft_forward(n).process(&mut buf);
        buf[..n / 2].iter().map(|c| c.norm() * 2.0 / n as f64).collect()
    }

    #[test]
    fn hadamard_matrizen_sind_exakt_unitaer() {
        let mut v16 = [0.0; 16];
        for (i, x) in v16.iter_mut().enumerate() {
            *x = ((i as f64 + 1.0) * 0.37).sin();
        }
        let e0: f64 = v16.iter().map(|x| x * x).sum();
        hadamard_16(&mut v16);
        let e1: f64 = v16.iter().map(|x| x * x).sum();
        assert!((e0 - e1).abs() < 1e-12, "H16 Energie {e0} -> {e1}");

        let mut v8 = [0.0; 8];
        for (i, x) in v8.iter_mut().enumerate() {
            *x = ((i as f64 + 1.0) * 0.51).cos();
        }
        let e0: f64 = v8.iter().map(|x| x * x).sum();
        hadamard_8(&mut v8);
        let e1: f64 = v8.iter().map(|x| x * x).sum();
        assert!((e0 - e1).abs() < 1e-12, "H8 Energie {e0} -> {e1}");
    }

    #[test]
    fn hermite_und_lagrange_interpolieren_exakt_ohne_zipper() {
        let sr = 48_000.0;
        let mut v = Verzoegerung::neu(1024);
        let f = 440.0;
        for i in 0..4096 {
            let x = (TAU * f * i as f64 / sr).sin();
            v.schreiben(x);
            if i > 100 {
                // Fraktionelle Verzögerung 17.35 Samples
                let d = 17.35;
                let soll = (TAU * f * (i as f64 - d + 1.0) / sr).sin();
                let yh = v.lesen_hermite(d);
                let yl = v.lesen_lagrange(d);
                assert!((yh - soll).abs() < 5e-4, "Hermite {yh} vs {soll}");
                assert!((yl - soll).abs() < 2e-4, "Lagrange {yl} vs {soll}");
            }
        }
    }

    #[test]
    fn zeitwechsel_crossfade_bleibt_klickfrei_und_ohne_pitch_wobble() {
        let sr = 48_000.0;
        let mut g = GleitVerzoegerung::neu(8192, sr, ZeitWechselModus::SanftCrossfade);
        g.ziel_setzen(200.0);
        g.einrasten();
        let mut vor = 0.0;
        let mut max_sprung = 0.0f64;
        for i in 0..8000 {
            let x = (TAU * 330.0 * i as f64 / sr).sin() * 0.5;
            g.schreiben(x);
            if i == 2000 {
                g.ziel_setzen(1400.0);
            }
            let y = g.lesen_und_weiter(0.0);
            if i > 2000 {
                max_sprung = max_sprung.max((y - vor).abs());
            }
            vor = y;
        }
        // Ein 330-Hz-Sinus mit Amplitude 0,5 hat max. Schrittweite ~0,022; ohne Klick bleibt Sprung klein
        assert!(max_sprung < 0.06, "Crossfade-Sprung zu groß: {max_sprung}");
    }

    #[test]
    fn allpaesse_haben_einheitsbetrag_und_dispersion_trennt_gruppenlaufzeit() {
        let sr = 48_000.0;
        // 1. AllpassBiquad2: Einheitsbetrag bei 200 Hz, 1500 Hz und 6000 Hz
        for hz in [200.0, 1500.0, 6000.0] {
            let mut ap = AllpassBiquad2::neu(1800.0, 1.4, sr);
            let mut sum = 0.0;
            for i in 0..8192 {
                let x = (TAU * hz * i as f64 / sr).sin();
                let y = ap.schritt(x);
                if i >= 4096 {
                    sum += y * y;
                }
            }
            let rms = (sum / 4096.0).sqrt();
            assert!((rms - std::f64::consts::FRAC_1_SQRT_2).abs() < 2e-3, "{hz} Hz RMS={rms}");
        }

        // 2. DispersionsKette: deutlich längere Gruppenlaufzeit im 2,2-kHz-Band als bei 200 Hz
        let mut disp = DispersionsKette::neu(sr, 18, 2200.0, 1.6);
        let schwerpunkt_ms = |freq_hz: f64, disp: &mut DispersionsKette| -> f64 {
            disp.zuruecksetzen();
            let n = 8192;
            let burst_len = 512;
            let mut num = 0.0;
            let mut den = 0.0;
            for i in 0..n {
                let env = if i < burst_len {
                    0.5 * (1.0 - (TAU * i as f64 / burst_len as f64).cos())
                } else {
                    0.0
                };
                let x = env * (TAU * freq_hz * i as f64 / sr).sin();
                let y = disp.schritt(x);
                let e = y * y;
                num += e * (i as f64);
                den += e;
            }
            (num / den.max(1e-20)) * 1000.0 / sr
        };
        let t_tief = schwerpunkt_ms(200.0, &mut disp);
        let t_hoch = schwerpunkt_ms(2200.0, &mut disp);
        assert!(t_hoch - t_tief > 2.5, "Dispersion zu schwach: tief={t_tief:.2} ms, hoch={t_hoch:.2} ms");
    }

    #[test]
    fn hilbert_freq_shifter_verschiebt_sauber_mit_hoher_seitenbandunterdrueckung() {
        let sr = 48_000.0;
        let n = 16_384;
        let f_ein = 1000.0;
        let shift = 50.0;
        let mut shifter = HilbertFreqShifter::neu(sr);
        let mut aus = Vec::with_capacity(n);
        for i in 0..(n * 2) {
            let x = (TAU * f_ein * i as f64 / sr).sin();
            let (yl, _) = shifter.schritt(x, x, shift, 0.0);
            if i >= n {
                aus.push(yl);
            }
        }
        // Hann-Fenster für saubere Spektralmessung (auch für nicht-ganzzahlige Bins)
        let gefenstert: Vec<f64> = aus
            .iter()
            .enumerate()
            .map(|(i, &v)| v * 0.5 * (1.0 - (TAU * i as f64 / n as f64).cos()))
            .collect();
        let sp = fft_betrag(&gefenstert);
        let bin_von = |hz: f64| ((hz * n as f64 / sr).round() as usize).min(sp.len() - 1);
        let max_um = |hz: f64| -> f64 {
            let b = bin_von(hz);
            sp[b.saturating_sub(3)..=(b + 3).min(sp.len() - 1)].iter().copied().fold(0.0f64, f64::max)
        };
        let ziel = max_um(f_ein + shift); // 1050 Hz
        let spiegel = max_um(f_ein - shift); // 950 Hz
        let unterdrueckung_db = 20.0 * (ziel / spiegel.max(1e-15)).log10();
        assert!(ziel > 0.4, "Zielton +50 Hz zu leise: {ziel}");
        assert!(unterdrueckung_db > 45.0, "Spiegelseitenband-Unterdrückung zu gering: {unterdrueckung_db:.1} dB");

        // Gegenprobe: negative Verschiebung −50 Hz -> 950 Hz
        shifter.zuruecksetzen();
        let mut aus_neg = Vec::with_capacity(n);
        for i in 0..(n * 2) {
            let x = (TAU * f_ein * i as f64 / sr).sin();
            let (yl, _) = shifter.schritt(x, x, -shift, 0.0);
            if i >= n {
                aus_neg.push(yl);
            }
        }
        let gef_neg: Vec<f64> = aus_neg
            .iter()
            .enumerate()
            .map(|(i, &v)| v * 0.5 * (1.0 - (TAU * i as f64 / n as f64).cos()))
            .collect();
        let sp_neg = fft_betrag(&gef_neg);
        let max_um_neg = |hz: f64| -> f64 {
            let b = bin_von(hz);
            sp_neg[b.saturating_sub(3)..=(b + 3).min(sp_neg.len() - 1)].iter().copied().fold(0.0f64, f64::max)
        };
        let ziel_neg = max_um_neg(f_ein - shift);
        let spiegel_neg = max_um_neg(f_ein + shift);
        let unt_neg = 20.0 * (ziel_neg / spiegel_neg.max(1e-15)).log10();
        assert!(unt_neg > 45.0, "Negative Verschiebung Unterdrückung: {unt_neg:.1} dB");
    }

    #[test]
    fn dual_window_pitch_shifter_verschiebt_oktave_quinte_und_suboktave() {
        let sr = 48_000.0;
        let n = 16_384;
        for (f_ein, st, ziel_hz) in [
            (500.0, 12.0, 1000.0),
            (440.0, 12.0, 880.0),
            (440.0, 7.0, 440.0 * 2.0f64.powf(7.0 / 12.0)),
            (440.0, -12.0, 220.0),
        ] {
            let mut ps = DualWindowPitchShifter::neu(sr);
            let mut aus = Vec::with_capacity(n);
            for i in 0..(n * 2) {
                let x = (TAU * f_ein * i as f64 / sr).sin();
                let (yl, _) = ps.schritt(x, x, st);
                if i >= n {
                    aus.push(yl);
                }
            }
            let gef: Vec<f64> = aus.iter().enumerate().map(|(i, &v)| v * 0.5 * (1.0 - (TAU * i as f64 / n as f64).cos())).collect();
            let sp = fft_betrag(&gef);
            // Energieschwerpunkt im Zielband ±60 Hz & Anteil an Gesamtenergie
            let mut e_ges = 0.0;
            let mut e_band = 0.0;
            let mut num = 0.0;
            for (b, &amp) in sp.iter().enumerate().skip(4) {
                let hz = b as f64 * sr / n as f64;
                let e = amp * amp;
                e_ges += e;
                if (hz - ziel_hz).abs() <= 60.0 {
                    e_band += e;
                    num += e * hz;
                }
            }
            let schwerpunkt = num / e_band.max(1e-20);
            let anteil = e_band / e_ges.max(1e-20);
            assert!(
                (schwerpunkt - ziel_hz).abs() < 6.0 && anteil > 0.90,
                "{f_ein} Hz ({st:+.0} ST): Schwerpunkt {schwerpunkt:.1} Hz (Soll {ziel_hz:.1} Hz), Bandanteil {:.1}%",
                anteil * 100.0
            );
        }
    }

    #[test]
    fn feedback_limiter_haelt_selbstoszillation_stabil_ohne_dc_drift() {
        let sr = 48_000.0;
        let mut lim = FeedbackLimiter::neu(sr, 1.0);
        let mut state_l = 0.25;
        let mut state_r = -0.20;
        let mut max_p = 0.0f64;
        let mut sum_dc = 0.0;
        for i in 0..96_000 {
            let inj = if i < 200 { (TAU * 300.0 * i as f64 / sr).sin() * 0.4 } else { 0.0 };
            let (l, r) = lim.schritt(state_l * 1.15 + inj, state_r * 1.15 - inj);
            assert!(l.is_finite() && r.is_finite());
            max_p = max_p.max(l.abs()).max(r.abs());
            if i >= 48_000 {
                sum_dc += l;
            }
            state_l = l;
            state_r = r;
        }
        assert!(max_p <= 1.05, "Spitze über Decke: {max_p}");
        assert!((sum_dc / 48_000.0).abs() < 1e-3, "DC-Drift erkannt");
    }

    #[test]
    fn ensemble_lfo_ist_exakt_120_grad_symmetrisch() {
        let mut lfo = EnsembleLfo::neu(0.0);
        for _ in 0..4800 {
            let v = lfo.werte(0.25, 0.0);
            // Summe dreier gleich starker, um 120° versetzter Sinusschwingungen ist exakt 0
            let sum = v[0] + v[1] + v[2];
            assert!(sum.abs() < 1e-12, "3-Phasen-Summe != 0: {sum}");
            lfo.weiter(0.65, 6.0, 48_000.0);
        }
    }

    #[test]
    fn barberpole_kette_umlaeuft_klickfrei_und_bleibt_passiv() {
        let sr = 48_000.0;
        let mut bp = BarberpoleKette::neu(sr);
        let mut phase = 0.0f64;
        let mut vor = 0.0f64;
        let mut max_sprung = 0.0f64;
        let mut max_amp = 0.0f64;
        // 2 volle Umläufe bei 0,8 Hz (jede Stufe schlägt zweimal um!)
        for i in 0..96_000 {
            if i % 32 == 0 {
                bp.aktualisieren(phase, 900.0, 1.4, 1.0);
            }
            phase += 0.8 / sr;
            let x = (TAU * 660.0 * i as f64 / sr).sin() * 0.5;
            let y = bp.schritt(x);
            assert!(y.is_finite());
            max_amp = max_amp.max(y.abs());
            if i > 1000 {
                max_sprung = max_sprung.max((y - vor).abs());
            }
            vor = y;
        }
        assert!(max_amp <= 0.72, "Barberpole überschießt passiven Pegel: {max_amp}");
        // Ein 660-Hz-Sinus mit Amplitude 0,5 hat Schrittweite ~0,043; ohne Klick bleibt max_sprung < 0,10
        assert!(max_sprung < 0.12, "Klick beim Barberpole-Umschlag: {max_sprung}");
    }

    #[test]
    fn charakter_stufen_sind_bei_stille_exakt_null() {
        let sr = 48_000.0;
        let mut tape = TapeStufe::neu(sr);
        let mut bbd = BbdStufe::neu(sr);
        let mut fet = FetStufe::neu(sr);
        let mut opto = OptoStufe::neu(sr);
        for _ in 0..2048 {
            assert_eq!(tape.schritt(0.0, 0.0, 1.0), (0.0, 0.0));
            assert_eq!(bbd.schritt(0.0, 0.0), (0.0, 0.0));
            assert_eq!(fet.schritt(0.0, 0.0, 1.0), (0.0, 0.0));
            assert_eq!(opto.schritt(0.0, 0.0, 1.0), (0.0, 0.0));
        }
    }
}
