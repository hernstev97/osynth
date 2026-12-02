//! Spitzen zwischen den Samples (True Peak) schätzen und halten.
//!
//! ## Maßstab
//! ITU-R BS.1770-4, Anhang 2 beschreibt die Messung der wahren Spitze: 4-fach überabtasten mit
//! einem dort abgedruckten FIR (48 Koeffizienten, je Phase 12) und den Betrag nehmen. Dieses
//! Filter ist der Maßstab, an dem ein Deckel in dBTP gemessen wird, auch wenn es kein genauer
//! Interpolator ist: Die Phasen bei ⅜ und ⅝ Sample haben bei Gleichspannung die Verstärkung
//! 0,973 und lesen um 12 kHz bis 0,22 dB zu hoch (Test `anhang2_hat_die_bekannte_welligkeit`).
//! Das Vorbild hält seinen Deckel genau gegen dieses Filter (gemessen, Paket L: Ausgang bei
//! 12 kHz −1,212 dBFS Sample-Spitze, −1,001 dBTP nach Anhang 2).
//!
//! [`Zwischenspitze`] rechnet deshalb je Sample:
//! * die vier Phasen aus Anhang 2 (Lagen ⅛, ⅜, ⅝, ⅞ zwischen zwei Samples) (B),
//! * drei eigene Phasen bei ¼, ½, ¾ (gefensterter Sinc, 12 Stützstellen) (B: Whittaker-Shannon;
//!   Fenster nach Kaiser),
//! * den Betrag des Samples selbst,
//!
//! und liefert das Maximum. Das ist ein Raster von ⅛ Sample; ein Ton bei 20 kHz und 48 kHz wird
//! damit höchstens 0,2 dB zu niedrig gelesen (Test).
//!
//! ## Lage
//! Der Wert, den [`Zwischenspitze::schritt`] nach dem Sample `x[n]` liefert, gilt für das Stück
//! von `x[n − 6]` bis kurz vor `x[n − 5]` ([`VERZUG`] = 6). Die Punkte dazwischen hängen von den
//! zwölf Samples `x[n − 11] … x[n]` ab ([`KERN`]).
//!
//! ## Echtzeit
//! Keine Speicherreservierung, kein Zustand außer den letzten zwölf Samples.

/// Stützstellen je Phase
pub const KERN: usize = 12;
/// So viele Samples liegt das beurteilte Stück hinter dem jüngsten Sample
pub const VERZUG: usize = 6;

/// ITU-R BS.1770-4, Anhang 2: Koeffizienten des 4-fach-Interpolators, Phase × Stützstelle (B).
/// `ANHANG2[p][j]` gehört zu `x[n − j]`; Phase `p` liegt `⅛ + p/4` Sample hinter `x[n − 6]`.
pub const ANHANG2: [[f64; KERN]; 4] = [
    [
        0.0017089843750,
        0.0109863281250,
        -0.0196533203125,
        0.0332031250000,
        -0.0594482421875,
        0.1373291015625,
        0.9721679687500,
        -0.1022949218750,
        0.0476074218750,
        -0.0266113281250,
        0.0148925781250,
        -0.0083007812500,
    ],
    [
        -0.0291748046875,
        0.0292968750000,
        -0.0517578125000,
        0.0891113281250,
        -0.1665039062500,
        0.4650878906250,
        0.7797851562500,
        -0.2003173828125,
        0.1015625000000,
        -0.0582275390625,
        0.0330810546875,
        -0.0189208984375,
    ],
    [
        -0.0189208984375,
        0.0330810546875,
        -0.0582275390625,
        0.1015625000000,
        -0.2003173828125,
        0.7797851562500,
        0.4650878906250,
        -0.1665039062500,
        0.0891113281250,
        -0.0517578125000,
        0.0292968750000,
        -0.0291748046875,
    ],
    [
        -0.0083007812500,
        0.0148925781250,
        -0.0266113281250,
        0.0476074218750,
        -0.1022949218750,
        0.9721679687500,
        0.1373291015625,
        -0.0594482421875,
        0.0332031250000,
        -0.0196533203125,
        0.0109863281250,
        0.0017089843750,
    ],
];

fn bessel_i0(x: f64) -> f64 {
    let (mut s, mut t, mut k) = (1.0, 1.0, 1.0);
    while t > 1.0e-17 * s {
        t *= (x / (2.0 * k)).powi(2);
        s += t;
        k += 1.0;
    }
    s
}

/// Zwölf Stützstellen für einen Punkt `lage` Samples hinter `x[n − 6]` (0 < lage < 1):
/// gefensterter Sinc (Kaiser, β = 5), Summe 1. Mit zwölf Stützstellen ist kein Interpolator bis
/// 20 kHz genau; dieser liest bis 15 kHz auf 0,06 dB richtig, nie mehr als 0,08 dB zu hoch und
/// fällt darüber ab (bei 20 kHz und 48 kHz bis −1 dB in der Mitte zwischen zwei Samples). Dort
/// tragen die Phasen aus Anhang 2 und das Raster von ⅛ Sample. `kern[j]` gehört zu `x[n − j]`.
pub fn sinc_kern(lage: f64) -> [f64; KERN] {
    const BETA: f64 = 5.0;
    let mut kern = [0.0; KERN];
    let mut summe = 0.0;
    for (j, k) in kern.iter_mut().enumerate() {
        // Abstand der Stützstelle x[n − j] vom Punkt (n − 6 + lage)
        let t = 6.0 - j as f64 - lage;
        let sinc = if t.abs() < 1e-12 { 1.0 } else { (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t) };
        let r = t / 6.5;
        *k = sinc * bessel_i0(BETA * (1.0 - r * r).max(0.0).sqrt()) / bessel_i0(BETA);
        summe += *k;
    }
    for k in kern.iter_mut() {
        *k /= summe;
    }
    kern
}

/// Die sieben Phasen in der Form, in der die Schleife sie braucht: je Stützstelle acht Werte
/// (die achte Spalte ist 0), damit der Compiler acht Phasen auf einmal rechnen kann.
pub type Tabelle = [[f64; 8]; KERN];

/// Spalten 0…3: Anhang 2. Spalten 4…6: eigene Phasen bei ¼, ½, ¾.
pub fn tabelle() -> Tabelle {
    let eigen = [sinc_kern(0.25), sinc_kern(0.5), sinc_kern(0.75)];
    let mut t = [[0.0; 8]; KERN];
    for (j, zeile) in t.iter_mut().enumerate() {
        for p in 0..4 {
            zeile[p] = ANHANG2[p][j];
        }
        for p in 0..3 {
            zeile[4 + p] = eigen[p][j];
        }
    }
    t
}

/// Größter Betrag eines Kanals zwischen zwei Samples. Siehe die Doku des Moduls.
#[derive(Clone, Copy, Debug)]
pub struct Zwischenspitze {
    tab: Tabelle,
    /// `h[j] = x[n − j]`
    h: [f64; KERN],
}

impl Default for Zwischenspitze {
    fn default() -> Self {
        Zwischenspitze::neu()
    }
}

impl Zwischenspitze {
    pub fn neu() -> Zwischenspitze {
        Zwischenspitze { tab: tabelle(), h: [0.0; KERN] }
    }

    #[inline]
    fn schieben(&mut self, x: f64) {
        self.h.copy_within(0..KERN - 1, 1);
        self.h[0] = x;
    }

    /// Ein Sample; liefert die größte Spitze (linear, ≥ 0) im Stück ab `x[n − 6]`: das Sample
    /// selbst und die sieben Punkte bis zum nächsten.
    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        self.schieben(x);
        let mut summe = [0.0f64; 8];
        for j in 0..KERN {
            let v = self.h[j];
            let zeile = &self.tab[j];
            for p in 0..8 {
                summe[p] += zeile[p] * v;
            }
        }
        let mut m = self.h[VERZUG].abs();
        for s in &summe[..7] {
            m = m.max(s.abs());
        }
        m
    }

    /// Wie [`Zwischenspitze::schritt`], aber nur der Betrag des Samples `x[n − 6]` (Sample-Deckel
    /// statt True Peak). Gleiche Lage, damit beide Betriebsarten zeitgleich sind.
    #[inline]
    pub fn schritt_nur_sample(&mut self, x: f64) -> f64 {
        self.schieben(x);
        self.h[VERZUG].abs()
    }

    /// das Sample `x[n − 6]`, zu dem der zuletzt gelieferte Wert gehört
    #[inline]
    pub fn sample(&self) -> f64 {
        self.h[VERZUG]
    }

    pub fn zuruecksetzen(&mut self) {
        self.h = [0.0; KERN];
    }
}

/// Wahre Spitze eines ganzen Signals nach BS.1770-4 Anhang 2 (4-fach, die vier Phasen) und
/// zusätzlich der größte Sample-Betrag. Für Tests und Messberichte, nicht für den Audio-Thread.
pub fn wahre_spitze_anhang2(x: &[f32]) -> f64 {
    let mut m = 0.0f64;
    for (n, v) in x.iter().enumerate() {
        m = m.max((*v as f64).abs());
        if n + 1 >= KERN {
            for phase in &ANHANG2 {
                let mut s = 0.0;
                for (j, k) in phase.iter().enumerate() {
                    s += k * x[n - j] as f64;
                }
                m = m.max(s.abs());
            }
        }
    }
    m
}

/// Wahre Spitze eines ganzen Signals mit einem langen gefensterten Sinc auf einem Raster von
/// 1/`faktor` Sample (genaue Gegenprobe zu Anhang 2). Für Tests und Messberichte.
pub fn wahre_spitze_genau(x: &[f32], faktor: usize) -> f64 {
    const HALB: isize = 32;
    const BETA: f64 = 12.0;
    let i0b = bessel_i0(BETA);
    let mut m = x.iter().fold(0.0f64, |a, v| a.max((*v as f64).abs()));
    for k in 1..faktor {
        let lage = k as f64 / faktor as f64;
        // Kern für den Punkt (n + lage): Stützstellen n − HALB + 1 … n + HALB
        let kern: Vec<f64> = (-HALB + 1..=HALB)
            .map(|i| {
                let t = i as f64 - lage;
                let r = t / (HALB as f64 + 0.5);
                let sinc = (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t);
                sinc * bessel_i0(BETA * (1.0 - r * r).max(0.0).sqrt()) / i0b
            })
            .collect();
        let summe: f64 = kern.iter().sum();
        for n in (HALB as usize - 1)..x.len().saturating_sub(HALB as usize) {
            let mut s = 0.0;
            for (j, c) in kern.iter().enumerate() {
                s += c * x[n + 1 + j - HALB as usize] as f64;
            }
            m = m.max((s / summe).abs());
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn betrag(kern: &[f64; KERN], f: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (j, k) in kern.iter().enumerate() {
            re += k * (TAU * f * j as f64).cos();
            im -= k * (TAU * f * j as f64).sin();
        }
        (re * re + im * im).sqrt()
    }

    #[test]
    fn anhang2_hat_die_bekannte_welligkeit() {
        // Summen der Phasen: 1,0016 und 0,9730 (so steht das Filter in der Empfehlung)
        let summen: Vec<f64> = ANHANG2.iter().map(|p| p.iter().sum()).collect();
        assert!((summen[0] - 1.00159).abs() < 1e-4 && (summen[3] - 1.00159).abs() < 1e-4, "{summen:?}");
        assert!((summen[1] - 0.97302).abs() < 1e-4 && (summen[2] - 0.97302).abs() < 1e-4, "{summen:?}");
        // die mittleren Phasen lesen um 12 kHz (bei 48 kHz) 0,22 dB zu hoch
        let hoch = (0..=500).map(|i| 20.0 * betrag(&ANHANG2[1], i as f64 / 1000.0).log10()).fold(f64::MIN, f64::max);
        assert!((hoch - 0.222).abs() < 0.01, "größte Überhöhung {hoch} dB");
        // Phase 3 ist Phase 0 rückwärts, Phase 2 ist Phase 1 rückwärts
        for j in 0..KERN {
            assert_eq!(ANHANG2[0][j], ANHANG2[3][KERN - 1 - j]);
            assert_eq!(ANHANG2[1][j], ANHANG2[2][KERN - 1 - j]);
        }
    }

    #[test]
    fn eigene_phasen_sind_im_nutzband_genau() {
        for lage in [0.25, 0.5, 0.75] {
            let k = sinc_kern(lage);
            assert!((k.iter().sum::<f64>() - 1.0).abs() < 1e-12);
            for hz in [100.0, 1000.0, 5000.0, 10_000.0, 15_000.0] {
                let b = 20.0 * betrag(&k, hz / 48_000.0).log10();
                assert!(b.abs() < 0.06, "Lage {lage}, {hz} Hz: {b} dB");
            }
            // darüber nie nennenswert zu hoch, bei 20 kHz höchstens 1,1 dB zu tief
            let mut hoch = f64::MIN;
            for i in 0..=400 {
                hoch = hoch.max(20.0 * betrag(&k, i as f64 * 50.0 / 48_000.0).log10());
            }
            assert!(hoch < 0.08, "Lage {lage}: liest bis {hoch} dB zu hoch");
            let b = 20.0 * betrag(&k, 20_000.0 / 48_000.0).log10();
            assert!(b > -1.1 && b < 0.08, "Lage {lage}, 20 kHz: {b} dB");
        }
    }

    #[test]
    fn misst_die_spitze_eines_sinus_unabhaengig_von_der_lage_der_samples() {
        // fs/4 bei 45°: die Samples liegen 3,01 dB unter der Spitze
        let mut z = Zwischenspitze::neu();
        let mut m = 0.0f64;
        let mut s = 0.0f64;
        for n in 0..2000 {
            let x = (TAU * 0.25 * n as f64 + TAU / 8.0).sin();
            let v = z.schritt(x);
            if n > 100 {
                m = m.max(v);
                s = s.max(x.abs());
            }
        }
        assert!((20.0 * s.log10() + 3.0103).abs() < 0.001, "Samples: {} dB", 20.0 * s.log10());
        // Anhang 2 liest hier (12 kHz) bis 0,22 dB zu hoch, nie zu tief
        assert!(20.0 * m.log10() > -0.02 && 20.0 * m.log10() < 0.23, "wahre Spitze {} dB", 20.0 * m.log10());
        // andere Töne: nie mehr als 0,2 dB zu tief, nie mehr als 0,23 dB zu hoch
        for hz in [997.0f64, 5003.0, 10_007.0, 15_013.0, 19_001.0, 20_000.0] {
            let mut z = Zwischenspitze::neu();
            let (mut lo, mut hi) = (f64::MAX, 0.0f64);
            let periode = (48_000.0 / hz).ceil() as usize + 1;
            let mut fenster = 0.0f64;
            for n in 0..40_000 {
                fenster = fenster.max(z.schritt((TAU * hz / 48_000.0 * n as f64).sin()));
                if n % periode == periode - 1 {
                    if n > 2000 {
                        lo = lo.min(fenster);
                        hi = hi.max(fenster);
                    }
                    fenster = 0.0;
                }
            }
            assert!(20.0 * lo.log10() > -0.2 && 20.0 * hi.log10() < 0.23, "{hz} Hz: {} … {} dB", 20.0 * lo.log10(), 20.0 * hi.log10());
        }
    }

    #[test]
    fn lage_und_stille() {
        // Ein einzelnes Sample: sein Betrag erscheint genau VERZUG Samples später
        let mut z = Zwischenspitze::neu();
        let mut antwort = Vec::new();
        for n in 0..30 {
            antwort.push(z.schritt(if n == 0 { 1.0 } else { 0.0 }));
        }
        assert_eq!(antwort[VERZUG], 1.0);
        assert_eq!(z.sample(), 0.0);
        assert!(antwort[KERN + 1..].iter().all(|v| *v == 0.0), "nach zwölf Samples ist der Impuls vergessen");
        let mut z = Zwischenspitze::neu();
        let mut e = Vec::new();
        for n in 0..30 {
            e.push(z.schritt_nur_sample(if n == 3 { -0.5 } else { 0.0 }));
        }
        assert_eq!(e[3 + VERZUG], 0.5);
        assert_eq!(e.iter().filter(|v| **v != 0.0).count(), 1);
    }

    #[test]
    fn gegenproben_stimmen_mit_dem_detektor_ueberein() {
        let x: Vec<f32> = (0..4000).map(|n| (TAU * 0.25 * n as f64 + TAU / 8.0).sin() as f32 * 0.5).collect();
        let a = wahre_spitze_anhang2(&x);
        let g = wahre_spitze_genau(&x, 16);
        assert!((20.0 * g.log10() + 6.02).abs() < 0.01, "genau: {} dB", 20.0 * g.log10());
        assert!(20.0 * a.log10() > -6.03 && 20.0 * a.log10() < -5.79, "Anhang 2: {} dB", 20.0 * a.log10());
        let mut z = Zwischenspitze::neu();
        let d = x.iter().fold(0.0f64, |m, v| m.max(z.schritt(*v as f64)));
        assert!(d >= a - 1e-9 && d >= g * 0.99, "Detektor {d} gegen {a} und {g}");
    }
}
