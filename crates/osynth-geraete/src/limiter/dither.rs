//! Runden auf eine Wortbreite mit TPDF-Dither und Rauschformung.
//!
//! ## Rechenweg (B: Lipshitz, Wannamaker, Vanderkooy, „Quantization and Dither: A Theoretical
//! Survey“, JAES 1992; Fehlerrückführung nach Cutler)
//! Je Sample und Kanal:
//!
//! ```text
//! v = x − Σ c[k] · e[n − k]            Fehlerrückführung
//! y = runden(v + d)                     d: TPDF-Rauschen, ±1 LSB (Summe zweier Gleichverteilungen)
//! e[n] = y − v                          Gesamtfehler (Dither und Rundung)
//! ```
//!
//! Das Rauschen am Ausgang ist der weiße Gesamtfehler (Leistung ¼ LSB²), gefiltert mit
//! `1 − Σ c[k] z⁻ᵏ`. TPDF mit 2 LSB Spitze-Spitze macht Mittelwert und Leistung des Fehlers vom
//! Signal unabhängig (keine Verzerrung, kein Rauschmodulieren).
//!
//! ## Formen
//! Die Kurven sind am Vorbild gemessen (Paket L, 16 Bit, Stille am Eingang, Spektrum des
//! Ausgangs) und daraus per Ausgleich als Filter bestimmt (M); „Gewichtet“ trifft dabei auf
//! 0,2 dB die veröffentlichte 9-Koeffizienten-Kurve von Lipshitz, Vanderkooy und Wannamaker
//! („Minimally Audible Noise Shaping“, JAES 1991, für 44,1 kHz) (B), deren Koeffizienten hier
//! stehen.
//!
//! | Form | Filter | Rauschen gesamt | unter 4 kHz | bei fs/2 |
//! |---|---|---|---|---|
//! | Flach | – | 0,50 LSB | 0 dB | 0 dB |
//! | Einfach | 2 Koeffizienten | 0,75 LSB | −6 dB | +8 dB |
//! | Optimiert | 8 Koeffizienten | 1,7 LSB | −11 dB | +19 dB |
//! | Gewichtet | 9 Koeffizienten | 4,2 LSB | −12 bis −24 dB | +27 dB |
//!
//! ## Deckel
//! Der Fehler ist beschränkt: `|e| ≤ 1,5 LSB`, am Ausgang also höchstens
//! `1,5 · (1 + Σ|c|)` LSB ([`spitze_lsb`]). Der Limiter zieht diesen Betrag (mal 2,2 für die
//! Punkte zwischen den Samples) vorher vom Deckel ab; der gerundete Ausgang bleibt damit unter
//! dem eingestellten Deckel.
//!
//! ## Echtzeit
//! Keine Speicherreservierung. Der Zufall ist ein xorshift-Generator mit festem Startwert je
//! Kanal: zwei Läufe ergeben dasselbe Rauschen, links und rechts sind unabhängig.
use osynth_modell::LimiterDitherForm;

const MAX_KOEFF: usize = 9;

/// Koeffizienten `c[k]` der Fehlerrückführung je Form.
pub fn koeffizienten(form: LimiterDitherForm) -> &'static [f64] {
    match form {
        LimiterDitherForm::Flach => &[],
        // (M) Ausgleich an der Messung: 1 − z⁻¹ + 0,5 z⁻² (Abweichung 0,23 dB RMS)
        LimiterDitherForm::Einfach => &[1.0, -0.5],
        // (M) Ausgleich 8. Ordnung an der Messung (Abweichung 0,29 dB RMS)
        LimiterDitherForm::Optimiert => &[1.4731, -1.5808, 1.6270, -1.3378, 0.8870, -0.5071, 0.2187, -0.0641],
        // (B) Lipshitz, Vanderkooy, Wannamaker 1991, 9 Koeffizienten
        LimiterDitherForm::Gewichtet => &[2.412, -3.370, 3.937, -4.174, 3.353, -2.205, 1.281, -0.569, 0.0847],
    }
}

/// Größter möglicher Fehler am Ausgang in LSB (Schranke, nicht der übliche Wert).
pub fn spitze_lsb(form: LimiterDitherForm) -> f64 {
    1.5 * (1.0 + koeffizienten(form).iter().map(|c| c.abs()).sum::<f64>())
}

/// Betrag der Rauschformung `|1 − Σ c[k] e^(−jωk)|` in dB bei der normierten Frequenz `f`
/// (0 … 0,5).
pub fn formung_db(form: LimiterDitherForm, f: f64) -> f64 {
    let w = std::f64::consts::TAU * f;
    let (mut re, mut im) = (1.0, 0.0);
    for (k, c) in koeffizienten(form).iter().enumerate() {
        re -= c * (w * (k + 1) as f64).cos();
        im += c * (w * (k + 1) as f64).sin();
    }
    10.0 * (re * re + im * im).max(1e-30).log10()
}

/// Dither und Runden für einen Kanal.
#[derive(Clone, Copy, Debug)]
pub struct Dither {
    rng: u64,
    /// `e[n − 1 − k]`
    fehler: [f64; MAX_KOEFF],
}

impl Dither {
    /// `kanal`: 0 links, 1 rechts (verschiedene Zufallsfolgen)
    pub fn neu(kanal: usize) -> Dither {
        Dither { rng: 0x9E37_79B9_7F4A_7C15 ^ (0xD1B5_4A32_D192_ED03u64.wrapping_mul(kanal as u64 + 1)), fehler: [0.0; MAX_KOEFF] }
    }

    #[inline]
    fn gleich(&mut self) -> f64 {
        // xorshift64* (Vigna), obere 53 Bit → [0, 1)
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// Ein Sample auf `bits` Bit runden (`skala = 2^(bits − 1)`).
    #[inline]
    pub fn schritt(&mut self, x: f64, skala: f64, form: LimiterDitherForm) -> f64 {
        let c = koeffizienten(form);
        let mut v = x * skala;
        for (k, ck) in c.iter().enumerate() {
            v -= ck * self.fehler[k];
        }
        let d = self.gleich() - self.gleich();
        let y = (v + d).round();
        let e = y - v;
        if !c.is_empty() {
            self.fehler.copy_within(0..MAX_KOEFF - 1, 1);
            // ein nicht endlicher Wert darf nicht im Kreis bleiben
            self.fehler[0] = if e.is_finite() { e } else { 0.0 };
        }
        y / skala
    }

    pub fn zuruecksetzen(&mut self) {
        self.fehler = [0.0; MAX_KOEFF];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rauschen(form: LimiterDitherForm, bits: u32, n: usize, eingang: f64) -> Vec<f64> {
        let mut d = Dither::neu(0);
        let skala = (1u64 << (bits - 1)) as f64;
        (0..n).map(|_| d.schritt(eingang, skala, form) * skala).collect()
    }

    /// Leistung im Band um die normierte Frequenz `f` (Goertzel über Stücke), bezogen auf weiß
    fn band_db(x: &[f64], f: f64) -> f64 {
        let stueck = 2048;
        let mut summe = 0.0;
        let mut anzahl = 0;
        for teil in x.chunks_exact(stueck) {
            for df in [-0.004, 0.0, 0.004] {
                let w = std::f64::consts::TAU * (f + df);
                let (mut re, mut im) = (0.0, 0.0);
                for (n, v) in teil.iter().enumerate() {
                    let fenster = 0.5 - 0.5 * (std::f64::consts::TAU * n as f64 / stueck as f64).cos();
                    re += v * fenster * (w * n as f64).cos();
                    im -= v * fenster * (w * n as f64).sin();
                }
                summe += re * re + im * im;
                anzahl += 1;
            }
        }
        // weißes Rauschen der Leistung ¼: Erwartungswert je Stück = ¼ · Σ fenster² = ¼ · 3/8 · stueck
        10.0 * (summe / anzahl as f64 / (0.25 * 0.375 * stueck as f64)).log10()
    }

    #[test]
    fn flach_ist_weiss_mit_einem_halben_lsb_und_liegt_auf_dem_raster() {
        let x = rauschen(LimiterDitherForm::Flach, 16, 400_000, 0.0);
        assert!(x.iter().all(|v| *v == v.round() && v.abs() <= 1.0), "Raster und Schranke");
        let rms = (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt();
        assert!((rms - 0.5).abs() < 0.01, "RMS {rms} LSB");
        for f in [0.01, 0.1, 0.25, 0.4, 0.49] {
            assert!(band_db(&x, f).abs() < 0.6, "bei {f}: {} dB", band_db(&x, f));
        }
    }

    #[test]
    fn formen_treffen_die_gemessenen_kurven() {
        // gemessen am Vorbild bei 48 kHz, 16 Bit (dB gegenüber Flach): (Frequenz in kHz, dB)
        let soll: [(LimiterDitherForm, f64, &[(f64, f64)]); 3] = [
            (LimiterDitherForm::Einfach, 0.75, &[(1.0, -6.5), (4.0, -8.2), (6.0, -9.2), (10.0, -1.6), (15.0, 4.3), (20.0, 7.2), (23.5, 8.2)]),
            (LimiterDitherForm::Optimiert, 1.70, &[(1.0, -10.9), (4.0, -9.6), (8.0, -4.8), (12.0, -4.1), (15.0, -2.5), (18.0, 8.5), (20.0, 14.5), (23.5, 19.4)]),
            (LimiterDitherForm::Gewichtet, 4.16, &[(1.0, -13.1), (3.0, -24.2), (4.0, -23.9), (6.0, -15.9), (8.0, -3.8), (10.0, -0.8), (15.0, -4.2), (18.0, 14.7), (20.0, 21.9), (23.5, 27.1)]),
        ];
        for (form, rms_soll, punkte) in soll {
            let x = rauschen(form, 16, 600_000, 0.0);
            assert!(x.iter().all(|v| *v == v.round()), "{form:?}: nicht auf dem Raster");
            let rms = (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt();
            assert!((rms / rms_soll - 1.0).abs() < 0.05, "{form:?}: RMS {rms} LSB statt {rms_soll}");
            let spitze = x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            assert!(spitze <= spitze_lsb(form), "{form:?}: Spitze {spitze} über der Schranke {}", spitze_lsb(form));
            for (khz, db) in punkte {
                let f = khz / 48.0;
                let gemessen = band_db(&x, f);
                assert!((gemessen - db).abs() < 1.6, "{form:?} bei {khz} kHz: {gemessen:.1} dB statt {db}");
                assert!((formung_db(form, f) - gemessen).abs() < 0.8, "{form:?} bei {khz} kHz: Formel {:.1} gegen Rauschen {gemessen:.1}", formung_db(form, f));
            }
        }
    }

    #[test]
    fn rundet_ohne_verzerrung_und_mit_dem_richtigen_mittel() {
        // Gleichwert zwischen zwei Stufen: das Mittel des Ausgangs trifft ihn (kein Versatz)
        for form in LimiterDitherForm::ALLE {
            let skala = 32768.0;
            let mut d = Dither::neu(1);
            let x = 100.3 / skala;
            let n = 200_000;
            let mittel = (0..n).map(|_| d.schritt(x, skala, form) * skala).sum::<f64>() / n as f64;
            assert!((mittel - 100.3).abs() < 0.02, "{form:?}: Mittel {mittel}");
        }
        // links und rechts sind unabhängig
        let (mut l, mut r) = (Dither::neu(0), Dither::neu(1));
        let n = 100_000;
        let k: f64 = (0..n).map(|_| l.schritt(0.0, 32768.0, LimiterDitherForm::Flach) * r.schritt(0.0, 32768.0, LimiterDitherForm::Flach) * 32768.0 * 32768.0).sum::<f64>() / n as f64;
        assert!(k.abs() < 0.01, "Kreuzkorrelation {k}");
        // 24 Bit: Raster 2^-23
        let mut d = Dither::neu(0);
        let y = d.schritt(0.123456789, 8_388_608.0, LimiterDitherForm::Optimiert) * 8_388_608.0;
        assert_eq!(y, y.round());
    }
}
