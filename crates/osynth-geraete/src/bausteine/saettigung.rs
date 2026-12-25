//! Aliasingarme Kennlinien: Clipper mit einstellbarem Knie, tanh, kubischer Soft-Clip und ein
//! Erzeuger für gezielte ungerade Harmonische.
//!
//! ## Zwei Mittel gegen Aliasing
//!
//! 1. **ADAA erster Ordnung** ([`Adaa1`], Parker, Zavalishin, Le Bivic, DAFx 2016): Statt die
//!    Kennlinie `f` auf einzelne Samples anzuwenden, wird über die Strecke zwischen zwei
//!    Samples gemittelt: `y[n] = (F0(x[n]) − F0(x[n−1])) / (x[n] − x[n−1])` mit der
//!    Stammfunktion `F0`. Liegen die Samples fast gleich, gilt `y = f((x[n] + x[n−1]) / 2)`.
//!    Preis: Im linearen Bereich ist das der Mittelwert zweier Samples, also eine halbe
//!    Sample Laufzeit und ein Höhenabfall mit Nullstelle bei der halben Abtastrate. Deshalb
//!    gehört ADAA hinter eine Überabtastung ([`super::ueberabtastung`]); bei 8-facher Rate
//!    bleibt bei 20 kHz ein Abfall von etwa 0,14 dB (bei 4-facher 0,56 dB), den
//!    [`AdaaAusgleich`] aufhebt.
//! 2. **Polynome niedriger Ordnung** ([`ungerade`]): Ein Polynom N-ter Ordnung erzeugt nur
//!    Harmonische bis zur N-ten. Bei M-facher Überabtastung bleibt das Nutzband frei von
//!    Aliasing, wenn `M >= (N + 1) / 2` (Recherche Abschnitt 4.2): 2× für die 3., 4× bis zur 7.
//!
//! ## Klirr gezielt einstellen
//!
//! * [`ungerade`] erzeugt aus einem Signal und seiner Hüllkurve genau die 3. und 5. Harmonische
//!   mit vorgegebenem Anteil, unabhängig vom Pegel (Tschebyschow-Polynome).
//! * [`tanh_antrieb`] liefert den Antrieb, mit dem `tanh` bei einem Bezugspegel einen
//!   vorgegebenen Klirr der 3. Harmonischen hat (`HD3 = A² / 12` für kleine `A`).
//!
//! Alle Kennlinien sind punktsymmetrisch und erzeugen deshalb nur ungerade Harmonische.

/// Eine gedächtnislose Kennlinie mit ihrer Stammfunktion (für [`Adaa1`]).
pub trait Kennlinie {
    /// `f(x)`
    fn f(&self, x: f64) -> f64;
    /// Stammfunktion `F0(x)` mit `F0(0) = 0`
    fn f0(&self, x: f64) -> f64;
}

/// Clipper mit der Decke ±1 und einem Knie der halben Breite `knie` (linear, 0 … 1):
///
/// * `|x| <= 1 − knie`: unverändert,
/// * dazwischen: Parabel mit stetiger Steigung, die bei `|x| = 1 + knie` waagrecht die Decke
///   erreicht,
/// * darüber: ±1.
///
/// `knie = 0` ist hartes Abschneiden. Unterhalb des Knies ist die Kennlinie exakt linear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnieClip {
    pub knie: f64,
}

impl KnieClip {
    pub const HART: KnieClip = KnieClip { knie: 0.0 };
}

impl Kennlinie for KnieClip {
    #[inline]
    fn f(&self, x: f64) -> f64 {
        let k = self.knie.clamp(0.0, 1.0);
        let (a, b) = (1.0 - k, 1.0 + k);
        let u = x.abs();
        if u <= a {
            x
        } else if u >= b {
            x.signum()
        } else {
            let d = u - a;
            (u - (d * d) / (4.0 * k)).copysign(x)
        }
    }

    #[inline]
    fn f0(&self, x: f64) -> f64 {
        let k = self.knie.clamp(0.0, 1.0);
        let (a, b) = (1.0 - k, 1.0 + k);
        let u = x.abs();
        if u <= a {
            0.5 * u * u
        } else if u >= b {
            // F0(b) = b²/2 − (2k)²/6, danach Steigung 1
            0.5 * b * b - (2.0 / 3.0) * k * k + (u - b)
        } else {
            let d = u - a;
            0.5 * u * u - (d * d * d) / (12.0 * k)
        }
    }
}

/// `tanh(x)` mit der Stammfunktion `ln(cosh(x))` in der Form, die für große `|x|` nicht
/// überläuft: `|x| + ln(1 + e^(−2|x|)) − ln 2`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tanh;

impl Kennlinie for Tanh {
    #[inline]
    fn f(&self, x: f64) -> f64 {
        x.tanh()
    }

    #[inline]
    fn f0(&self, x: f64) -> f64 {
        let u = x.abs();
        u + (-2.0 * u).exp().ln_1p() - std::f64::consts::LN_2
    }
}

/// Kubischer Soft-Clip `x − x³/3` bis `|x| = 1`, darüber ±2/3.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kubisch;

impl Kennlinie for Kubisch {
    #[inline]
    fn f(&self, x: f64) -> f64 {
        if x.abs() <= 1.0 { x - x * x * x / 3.0 } else { (2.0 / 3.0f64).copysign(x) }
    }

    #[inline]
    fn f0(&self, x: f64) -> f64 {
        let u = x.abs();
        if u <= 1.0 { 0.5 * u * u - u.powi(4) / 12.0 } else { 2.0 / 3.0 * u - 0.25 }
    }
}

/// Unter diesem Abstand zweier Samples rechnet [`Adaa1`] mit dem Ersatzzweig.
const ADAA_GRENZE: f64 = 1.0e-6;

/// ADAA erster Ordnung (Rechteckkern) für eine [`Kennlinie`]. Ein Zustand je Kanal.
#[derive(Clone, Copy, Debug, Default)]
pub struct Adaa1 {
    x1: f64,
    f1: f64,
}

impl Adaa1 {
    #[inline]
    pub fn schritt<K: Kennlinie>(&mut self, k: &K, x: f64) -> f64 {
        let f0 = k.f0(x);
        let d = x - self.x1;
        let y = if d.abs() < ADAA_GRENZE { k.f(0.5 * (x + self.x1)) } else { (f0 - self.f1) / d };
        self.x1 = x;
        self.f1 = f0;
        y
    }

    pub fn zuruecksetzen(&mut self) {
        *self = Adaa1::default();
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.x1.abs() < 1.0e-18 && self.f1.abs() < 1.0e-18
    }
}

/// Hebt den Höhenabfall von [`Adaa1`] im linearen Bereich wieder auf: ein einpoliges Glied
/// `(1 + a) / (1 + a · z⁻¹)`, das zusammen mit dem Zwei-Punkt-Mittel `(1 + z⁻¹) / 2` im
/// Nutzband einer mindestens 4-fach überabgetasteten Stufe flach ist (Abweichung unter
/// 0,01 dB bis 20 kHz bei 44,1 kHz Basisrate und 4-facher Rate, unter 0,002 dB bei 8-facher;
/// im Test gemessen). Die Anhebung liegt oberhalb des Nutzbands
/// und wird vom Abwärtstaster entfernt.
#[derive(Clone, Copy, Debug, Default)]
pub struct AdaaAusgleich {
    y1: f64,
}

impl AdaaAusgleich {
    /// Pol des Ausgleichs (bei −`A`)
    pub const A: f64 = 0.8;

    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        self.y1 = (1.0 + Self::A) * x - Self::A * self.y1;
        self.y1
    }

    pub fn zuruecksetzen(&mut self) {
        self.y1 = 0.0;
    }

    pub fn beruhigen(&mut self) {
        if self.y1.abs() < 1.0e-30 {
            self.y1 = 0.0;
        }
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.y1.abs() < 1.0e-18
    }
}

/// Zwei-Punkt-Mittel `(x[n] + x[n−1]) / 2`: das, was [`Adaa1`] im linearen Bereich tut. Damit
/// läuft ein trockener Vergleichsweg durch genau dieselbe lineare Kette wie der bearbeitete.
#[derive(Clone, Copy, Debug, Default)]
pub struct ZweiPunktMittel {
    x1: f64,
}

impl ZweiPunktMittel {
    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        let y = 0.5 * (x + self.x1);
        self.x1 = x;
        y
    }

    pub fn zuruecksetzen(&mut self) {
        self.x1 = 0.0;
    }
}

/// Zusatzsignal mit genau der 3. und 5. Harmonischen.
///
/// `c` ist das Signal geteilt durch seine Hüllkurve (wird auf −1 … 1 begrenzt), `h3` und `h5`
/// sind die gewünschten Anteile bezogen auf die Grundwelle (0,01 = 1 % = −40 dB). Für einen
/// Sinus mit `c = sin(θ)` ist das Ergebnis `h3 · sin(3θ) + h5 · sin(5θ)`: Die Grundwelle bleibt
/// unverändert, es entstehen genau diese beiden Obertöne, mit der Phasenlage einer
/// Kennlinie, die die Spitzen abflacht. Das Ergebnis ist mit der Hüllkurve zu multiplizieren
/// und zum Signal zu addieren.
///
/// Rechenweg: Tschebyschow-Polynome, `T3(sin θ) = −sin 3θ` und `T5(sin θ) = sin 5θ`. Das
/// Polynom hat die Ordnung 5 (mit `h5 = 0` die Ordnung 3).
#[inline]
pub fn ungerade(c: f64, h3: f64, h5: f64) -> f64 {
    ungerade_skaliert(c, 1.0, h3, h5)
}

/// Wie [`ungerade`], skaliert den linearen Grundton-Kompensationsterm aber mit dem quadratischen
/// Momentanamplituden-Verhältnis `r2 = (A_lokal / e)² ∈ [0, 1]` (W6b):
/// `4c³ − 3·r2·c = −r³·sin(3θ)` und `16c⁵ − 20·r2·c³ + 5·r2²·c = +r⁵·sin(5θ)`.
/// Für stationären Vollaussteuerungs-Sinus (`r2 = 1`) identisch zu [`ungerade`]; bei kleinem
/// Momentanpegel nach einem Transienten (`r2 ≪ 1`) verschwindet der verzögerte Grundtonanteil
/// und verhindert den Kammfilter.
#[inline]
pub fn ungerade_skaliert(c: f64, r2: f64, h3: f64, h5: f64) -> f64 {
    let c = c.clamp(-1.0, 1.0);
    let r2 = r2.clamp(0.0, 1.0);
    let c2 = c * c;
    let t3 = c * (4.0 * c2 - 3.0 * r2);
    let t5 = c * (5.0 * r2 * r2 + c2 * (16.0 * c2 - 20.0 * r2));
    h5 * t5 - h3 * t3
}

/// Antrieb `A` (Spitzenwert vor `tanh`), bei dem `tanh` den Klirr `hd3` der 3. Harmonischen hat
/// (Kleinsignal-Näherung `HD3 = A² / 12`, gut bis etwa `A = 0,5`, also `hd3` bis 2 %).
#[inline]
pub fn tanh_antrieb(hd3: f64) -> f64 {
    (12.0 * hd3.max(0.0)).sqrt()
}

/// `tanh`-Sättigung mit Kleinsignalverstärkung 1: `tanh(antrieb · x) / antrieb`. `antrieb`
/// bezieht sich auf den Bezugspegel 1,0 (0 dBFS); mit [`tanh_antrieb`] lässt sich der Klirr
/// bei diesem Pegel vorgeben.
#[inline]
pub fn tanh_saettigung(x: f64, antrieb: f64) -> f64 {
    if antrieb < 1.0e-6 { x } else { (antrieb * x).tanh() / antrieb }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustfft::{FftPlanner, num_complex::Complex};
    use std::f64::consts::TAU;

    /// Amplituden je FFT-Linie (Sinus mit Amplitude 1 auf einer Linie ergibt 1)
    fn spektrum(x: &[f64]) -> Vec<f64> {
        let n = x.len();
        let mut puffer: Vec<Complex<f64>> = x.iter().map(|v| Complex::new(*v, 0.0)).collect();
        FftPlanner::new().plan_fft_forward(n).process(&mut puffer);
        puffer[..n / 2].iter().map(|c| c.norm() * 2.0 / n as f64).collect()
    }

    /// Summe der Anteile, die nicht auf Vielfachen von `k` liegen (Aliasing), als Amplitude
    fn nichtharmonisch(s: &[f64], k: usize) -> f64 {
        s.iter().enumerate().filter(|(i, _)| *i % k != 0).map(|(_, a)| a * a).sum::<f64>().sqrt()
    }

    #[test]
    fn kennlinien_sind_stetig_und_die_stammfunktion_stimmt() {
        let knie = [KnieClip::HART, KnieClip { knie: 0.1 }, KnieClip { knie: 0.5 }, KnieClip { knie: 1.0 }];
        let pruefen = |k: &dyn Kennlinie, name: &str| {
            assert_eq!(k.f(0.0), 0.0);
            assert_eq!(k.f0(0.0), 0.0);
            let mut vor = k.f(-4.0);
            let mut i = -4000;
            while i <= 4000 {
                let x = i as f64 / 1000.0;
                let y = k.f(x);
                assert!(y >= vor - 1e-12 && y - vor < 0.0011, "{name}: stetig und steigend bei {x}");
                assert!((k.f(-x) + y).abs() < 1e-12, "{name}: punktsymmetrisch");
                assert!((k.f0(-x) - k.f0(x)).abs() < 1e-12, "{name}: F0 gerade");
                let d = 1e-5;
                let ableitung = (k.f0(x + d) - k.f0(x - d)) / (2.0 * d);
                assert!((ableitung - y).abs() < 2e-5, "{name}: F0' = f bei {x}: {ableitung} gegen {y}");
                vor = y;
                i += 1;
            }
        };
        for k in &knie {
            pruefen(k, "KnieClip");
            // Decke 1, unterhalb des Knies exakt linear
            assert_eq!(k.f(5.0), 1.0);
            assert_eq!(k.f(-5.0), -1.0);
            let x = (1.0 - k.knie) * 0.999;
            assert_eq!(k.f(x), x);
        }
        pruefen(&Tanh, "Tanh");
        pruefen(&Kubisch, "Kubisch");
        assert!((Tanh.f0(50.0) - (50.0 - std::f64::consts::LN_2)).abs() < 1e-12, "kein Überlauf");
    }

    #[test]
    fn adaa_ist_im_linearen_bereich_das_mittel_zweier_samples() {
        let k = KnieClip { knie: 0.2 };
        let mut a = Adaa1::default();
        let mut m = ZweiPunktMittel::default();
        for n in 0..2000 {
            let x = 0.7 * (TAU * 0.013 * n as f64).sin() + 0.05 * (TAU * 0.31 * n as f64).sin();
            let (y, soll) = (a.schritt(&k, x), m.schritt(x));
            assert!((y - soll).abs() < 1e-9, "Sample {n}: {y} statt {soll}");
        }
        // gleiche Samples: Ersatzzweig
        let mut a = Adaa1::default();
        a.schritt(&k, 3.0);
        assert_eq!(a.schritt(&k, 3.0), 1.0);
    }

    #[test]
    fn adaa_senkt_das_aliasing_beim_harten_abschneiden() {
        // Sinus auf einer Linie von 16384 (bei 48 kHz etwa 296, 882 und 2991 Hz), 12 dB über der
        // Decke, ohne Überabtastung: ADAA allein bringt etwa 7 dB
        for linie in [101usize, 301, 1021] {
        let n = 16_384;
        let x: Vec<f64> = (0..2 * n).map(|i| 4.0 * (TAU * linie as f64 * i as f64 / n as f64).sin()).collect();
        let roh: Vec<f64> = x.iter().map(|v| KnieClip::HART.f(*v)).collect();
        let mut a = Adaa1::default();
        let adaa: Vec<f64> = x.iter().map(|v| a.schritt(&KnieClip::HART, *v)).collect();
        let (s_roh, s_adaa) = (spektrum(&roh[n..]), spektrum(&adaa[n..]));
        let (alias_roh, alias_adaa) = (nichtharmonisch(&s_roh, linie), nichtharmonisch(&s_adaa, linie));
        let gewinn = 20.0 * (alias_roh / alias_adaa).log10();
        assert!(gewinn > 6.0, "ADAA senkt Aliasing nur um {gewinn} dB ({alias_roh} → {alias_adaa})");
        }
    }

    #[test]
    fn adaa_hinter_achtfacher_ueberabtastung() {
        use crate::bausteine::ueberabtastung::{Hoch8, Runter8};
        // hartes Abschneiden 12 dB über der Decke bei 8-facher Rate, mit und ohne ADAA
        // (Sinus bei 882, 2991 und 5974 Hz bezogen auf 48 kHz). Gemessen: ohne ADAA etwa
        // −82 / −67 / −59 dB, mit ADAA etwa −112 / −100 / −89 dB unter der Grundwelle; bei
        // 4-facher Rate mit ADAA wären es −97 / −80 / −66 dB.
        let n = 16_384;
        for linie in [301usize, 1021, 2039] {
            let lauf = |adaa: bool| {
                let (mut hoch, mut runter, mut a, mut g) = (Hoch8::neu(), Runter8::neu(), Adaa1::default(), AdaaAusgleich::default());
                let y: Vec<f64> = (0..2 * n)
                    .map(|i| {
                        let u = hoch.schritt(4.0 * (TAU * linie as f64 * i as f64 / n as f64).sin());
                        runter.schritt(u.map(|v| if adaa { g.schritt(a.schritt(&KnieClip::HART, v)) } else { KnieClip::HART.f(v) }))
                    })
                    .collect();
                let s = spektrum(&y[n..]);
                // nur das hörbare Band bis 20 kHz bei 48 kHz (Linie 6827)
                (nichtharmonisch(&s[..6827], linie), s[linie])
            };
            let ((alias_roh, grund_roh), (alias_adaa, grund_adaa)) = (lauf(false), lauf(true));
            let (db_roh, db_adaa) = (20.0 * (alias_roh / grund_roh).log10(), 20.0 * (alias_adaa / grund_adaa).log10());
            assert!(db_adaa < db_roh - 20.0, "Linie {linie}: {db_roh} dB ohne, {db_adaa} dB mit ADAA");
            assert!(db_adaa < -85.0, "Linie {linie}: Aliasing {db_adaa} dB unter der Grundwelle");
            assert!((grund_adaa / grund_roh - 1.0).abs() < 0.002, "Grundwelle gleich: {grund_adaa} {grund_roh}");
        }
    }

    #[test]
    fn ausgleich_macht_adaa_bei_vierfacher_rate_flach() {
        // Betrag von (1 + z^-1)/2 · (1 + a)/(1 + a z^-1) bei f bezogen auf die 4-fache Rate
        let betrag = |f: f64| {
            let w = TAU * f;
            let mittel = (w / 2.0).cos();
            let a = AdaaAusgleich::A;
            let nenner = (1.0 + 2.0 * a * w.cos() + a * a).sqrt();
            20.0 * (mittel * (1.0 + a) / nenner).log10()
        };
        // 20 kHz bei 44,1 kHz Basisrate = 0,1134 der 4-fachen Rate
        let mut schlecht: f64 = 0.0;
        let mut f = 0.0;
        while f <= 0.1134 {
            schlecht = schlecht.max(betrag(f).abs());
            f += 0.001;
        }
        assert!(schlecht < 0.01, "Abweichung mit Ausgleich {schlecht} dB");
        // bei 8-facher Rate (20 kHz = 0,0567) noch einmal deutlich weniger
        assert!(betrag(0.0567).abs() < 0.002 && betrag(0.03).abs() < 0.002, "8-fach: {}", betrag(0.0567));
        // ohne Ausgleich wären es etwa 0,56 dB
        assert!((20.0 * (TAU * 0.1134 / 2.0).cos().log10() + 0.56).abs() < 0.02);
        // Gegenprobe im Zeitbereich
        let (mut m, mut g) = (ZweiPunktMittel::default(), AdaaAusgleich::default());
        let aus: Vec<f64> = (0..4000).map(|n| g.schritt(m.schritt((TAU * 0.1 * n as f64).sin()))).collect();
        let amplitude = (aus[2000..].iter().map(|v| v * v).sum::<f64>() / 2000.0 * 2.0).sqrt();
        assert!((amplitude - 1.0).abs() < 0.002, "Amplitude {amplitude}");
    }

    #[test]
    fn ungerade_erzeugt_genau_die_vorgegebenen_harmonischen() {
        let (n, linie) = (8192, 101);
        for (h3, h5, pegel) in [(0.01, 0.0, 1.0), (0.005, 0.002, 0.25), (0.02, 0.006, 0.01)] {
            // Signal mit Spitze `pegel`, Hüllkurve = Spitze
            let y: Vec<f64> = (0..n)
                .map(|i| {
                    let x = pegel * (TAU * linie as f64 * i as f64 / n as f64).sin();
                    x + pegel * ungerade(x / pegel, h3, h5)
                })
                .collect();
            let s = spektrum(&y);
            assert!((s[linie] / pegel - 1.0).abs() < 1e-9, "Grundwelle unverändert");
            assert!((s[3 * linie] / pegel - h3).abs() < 1e-9, "3. Harmonische {} statt {h3}", s[3 * linie] / pegel);
            assert!((s[5 * linie] / pegel - h5).abs() < 1e-9, "5. Harmonische {} statt {h5}", s[5 * linie] / pegel);
            let rest: f64 = s.iter().enumerate().filter(|(i, _)| ![linie, 3 * linie, 5 * linie].contains(i)).map(|(_, a)| a * a).sum::<f64>().sqrt();
            assert!(rest / pegel < 1e-9, "sonst nichts: {rest}");
        }
        // Phasenlage: die Spitze wird flacher (wie bei einer sättigenden Kennlinie)
        assert!(1.0 + ungerade(1.0, 0.01, 0.0) < 1.0);
        // außerhalb der Hüllkurve begrenzt
        assert_eq!(ungerade(3.0, 0.01, 0.002), ungerade(1.0, 0.01, 0.002));
    }

    #[test]
    fn tanh_trifft_den_vorgegebenen_klirr() {
        let (n, linie) = (8192, 101);
        for hd3 in [0.0005, 0.0025, 0.01] {
            let antrieb = tanh_antrieb(hd3);
            let y: Vec<f64> = (0..n).map(|i| tanh_saettigung((TAU * linie as f64 * i as f64 / n as f64).sin(), antrieb)).collect();
            let s = spektrum(&y);
            let gemessen = s[3 * linie] / s[linie];
            assert!((gemessen / hd3 - 1.0).abs() < 0.08, "Soll {hd3}, gemessen {gemessen}");
            // nur ungerade Harmonische
            assert!(s[2 * linie] < 1e-12 && s[4 * linie] < 1e-12);
        }
        // Kleinsignalverstärkung 1, Antrieb 0 = Durchgang
        assert!((tanh_saettigung(1e-4, 0.3) - 1e-4).abs() < 1e-11);
        assert_eq!(tanh_saettigung(0.7, 0.0), 0.7);
    }
}
