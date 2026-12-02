//! Soll-Kurven des Kanal-EQ: die analogen Vorbilder als Formel.
//!
//! **Das ist die Vorgabe**, an der sich die digitalen Filter messen lassen (Frequenzgang bis
//! zur halben Abtastrate, ohne Stauchung nahe Nyquist), und zugleich die Kurve, die die
//! Oberfläche zeichnet. Alle Formeln stehen in `s = j·f/f0` (auf die Bandfrequenz normiert).
//!
//! | Art | Übertragungsfunktion |
//! |---|---|
//! | Glocke | `(s² + s·A/Q + 1) / (s² + s/(A·Q) + 1)`, `A = 10^(G/40)` |
//! | Kerbe | `(s² + 1) / (s² + s/Q + 1)` |
//! | Bandpass | `(s/Q) / (s² + s/Q + 1)` (Spitze 0 dB) |
//! | Kippe | `(A·s + 1) / (s + A)`, `A = 10^(G/20)`: unten −G, oben +G, bei f0 0 dB |
//! | Hochpass, Tiefpass | Butterworth der Ordnung N, Güte der Teilfilter mit `(Q/Q0)^(1/M)` skaliert |
//! | Shelf | Ordnung N nach Butterworth, bei f0 die halbe Verstärkung (in dB) |
//!
//! `N` = Flanke / 6 dB (1 … 16), `M` = Zahl der Teilfilter zweiter Ordnung (`N / 2`),
//! `Q0 = 1/√2`. Mit `Q = Q0` sind Hoch-, Tiefpass und Shelf reine Butterworth-Filter; ein
//! größeres Q hebt die Eckfrequenz an: bei Hoch- und Tiefpass um `20·log10(Q/Q0)` dB,
//! gleich bei jeder Flanke. Bei Ordnung 1 wirkt Q nicht.
//!
//! Shelf der Ordnung N mit Verstärkung `g = 10^(G/20)` (Tiefen-Shelf; das Höhen-Shelf ist
//! dasselbe mit `s → 1/s`): je Teilfilter `k = 1 … M` mit `d_k = 2·sin((2k−1)·π/(2N)) · (Q0/Q)^(1/M)`
//!
//! ```text
//! (s² + d_k·g^(1/2N)·s + g^(1/N)) / (s² + d_k·g^(−1/2N)·s + g^(−1/N))
//! ```
//!
//! und bei ungeradem N dazu `(s + g^(1/2N)) / (s + g^(−1/2N))`. Für N = 2 ist das genau das
//! Shelf aus dem „Audio EQ Cookbook“ (RBJ) vor der bilinearen Transformation.
use osynth_modell::{EQ_STAND_R521, EqBand, EqEinstellung, EqTyp};

/// Güte ohne Überhöhung (Butterworth)
pub const Q0: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// Komplexe Zahl (nur was die Kurven brauchen).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Komplex {
    pub re: f64,
    pub im: f64,
}

impl Komplex {
    pub const EINS: Komplex = Komplex { re: 1.0, im: 0.0 };

    pub const fn neu(re: f64, im: f64) -> Komplex {
        Komplex { re, im }
    }

    pub fn mal(self, o: Komplex) -> Komplex {
        Komplex::neu(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }

    pub fn durch(self, o: Komplex) -> Komplex {
        let n = o.re * o.re + o.im * o.im;
        Komplex::neu((self.re * o.re + self.im * o.im) / n, (self.im * o.re - self.re * o.im) / n)
    }

    pub fn plus(self, o: Komplex) -> Komplex {
        Komplex::neu(self.re + o.re, self.im + o.im)
    }

    pub fn betrag(self) -> f64 {
        self.re.hypot(self.im)
    }

    /// Phase in Bogenmaß, −π … π
    pub fn phase(self) -> f64 {
        self.im.atan2(self.re)
    }

    pub fn db(self) -> f64 {
        20.0 * self.betrag().max(1e-30).log10()
    }
}

/// `a·s² + b·s + c` an der Stelle `s`
fn quad(s: Komplex, a: f64, b: f64, c: f64) -> Komplex {
    let s2 = s.mal(s);
    Komplex::neu(a * s2.re + b * s.re + c, a * s2.im + b * s.im)
}

/// Dämpfung `2·sin(θ_k)` des Butterworth-Teilfilters `k` (ab 0) der Ordnung `n`.
/// Die Güte des Teilfilters ist der Kehrwert.
pub fn butterworth_daempfung(n: usize, k: usize) -> f64 {
    2.0 * ((2 * k + 1) as f64 * std::f64::consts::PI / (2 * n) as f64).sin()
}

/// Tiefpass der Ordnung `n` an der Stelle `s`, Überhöhung nach `q`.
fn tiefpass(s: Komplex, n: usize, q: f64) -> Komplex {
    let m = n / 2;
    let faktor = if m > 0 { (Q0 / q).powf(1.0 / m as f64) } else { 1.0 };
    let mut h = Komplex::EINS;
    for k in 0..m {
        h = h.durch(quad(s, 1.0, butterworth_daempfung(n, k) * faktor, 1.0));
    }
    if n % 2 == 1 {
        h = h.durch(Komplex::neu(s.re + 1.0, s.im));
    }
    h
}

/// Tiefen-Shelf der Ordnung `n` mit linearer Verstärkung `g` an der Stelle `s`.
fn tiefen_regal(s: Komplex, n: usize, g: f64, q: f64) -> Komplex {
    let m = n / 2;
    let faktor = if m > 0 { (Q0 / q).powf(1.0 / m as f64) } else { 1.0 };
    let a = g.powf(1.0 / (2 * n) as f64);
    let mut h = Komplex::EINS;
    for k in 0..m {
        let d = butterworth_daempfung(n, k) * faktor;
        h = h.mal(quad(s, 1.0, d * a, a * a)).durch(quad(s, 1.0, d / a, 1.0 / (a * a)));
    }
    if n % 2 == 1 {
        h = h.mal(Komplex::neu(s.re + a, s.im)).durch(Komplex::neu(s.re + 1.0 / a, s.im));
    }
    h
}

/// Komplexe Antwort eines Bands bei der Frequenz `f` (Hz) mit dem Gain `gain_db` (statt
/// `band.gain_db`: so lässt sich die Kurve mit Skalierung und Dynamik-Versatz zeichnen).
/// `band.an` wird nicht beachtet.
pub fn band_antwort(band: &EqBand, gain_db: f64, f: f64) -> Komplex {
    // Alles, was es seit OSY-59 gibt (neue Arten, Flanken für Glocke, Kerbe und Bandpass,
    // Steilwand, die Güte wie am Vorbild), steht als analoges Vorbild in den Filter-Bausteinen
    // ([`crate::bausteine::filter::Vorgabe::analog`]); die Formeln unten sind der Rechenstand
    // bis r521.
    if band.stand != EQ_STAND_R521 || matches!(band.typ, EqTyp::KippRegal | EqTyp::FlachKippe | EqTyp::Allpass) {
        return super::band::vorgabe(band, gain_db).soll(f.max(1e-9));
    }
    let f0 = band.frequenz.max(1e-3);
    let q = band.q.max(1e-3);
    let s = Komplex::neu(0.0, f / f0);
    let n = band.ordnung();
    match band.typ {
        EqTyp::Glocke => {
            let a = 10f64.powf(gain_db / 40.0);
            quad(s, 1.0, a / q, 1.0).durch(quad(s, 1.0, 1.0 / (a * q), 1.0))
        }
        EqTyp::Kerbe => quad(s, 1.0, 0.0, 1.0).durch(quad(s, 1.0, 1.0 / q, 1.0)),
        EqTyp::Bandpass => Komplex::neu(0.0, s.im / q).durch(quad(s, 1.0, 1.0 / q, 1.0)),
        EqTyp::Kippe => {
            let a = 10f64.powf(gain_db / 20.0);
            Komplex::neu(1.0, a * s.im).durch(Komplex::neu(a, s.im))
        }
        EqTyp::Tiefpass => tiefpass(s, n, q),
        // Hochpass = Tiefpass mit s → 1/s
        EqTyp::Hochpass => tiefpass(Komplex::EINS.durch(if f > 0.0 { s } else { Komplex::neu(0.0, 1e-12) }), n, q),
        EqTyp::TiefenRegal => tiefen_regal(s, n, 10f64.powf(gain_db / 20.0), q),
        EqTyp::HoehenRegal => tiefen_regal(Komplex::EINS.durch(if f > 0.0 { s } else { Komplex::neu(0.0, 1e-12) }), n, 10f64.powf(gain_db / 20.0), q),
        EqTyp::KippRegal | EqTyp::FlachKippe | EqTyp::Allpass => Komplex::EINS,
    }
}

/// Betrag eines Bands in dB bei `f`, mit dem Gain `gain_db`.
pub fn band_db(band: &EqBand, gain_db: f64, f: f64) -> f64 {
    band_antwort(band, gain_db, f).db()
}

/// Wirksamer statischer Gain eines Bands: `gain_db · skalierung` (ohne Dynamik).
pub fn band_gain(e: &EqEinstellung, band: &EqBand) -> f64 {
    band.gain_db * e.skalierung
}

/// Komplexe Antwort des ganzen EQ bei `f`: alle eingeschalteten Bänder (ohne Rücksicht auf
/// `EqBand::kanal`), statisch (ohne Dynamik), ohne Ausgangspegel.
pub fn gesamt_antwort(e: &EqEinstellung, f: f64) -> Komplex {
    e.baender.iter().filter(|b| b.an).fold(Komplex::EINS, |h, b| h.mal(band_antwort(b, band_gain(e, b), f)))
}

/// Betrag des ganzen EQ in dB bei `f` (statisch, ohne Ausgangspegel).
pub fn gesamt_db(e: &EqEinstellung, f: f64) -> f64 {
    gesamt_antwort(e, f).db()
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::EQ_FLANKEN;

    /// Band im Rechenstand bis r521 (die Formeln dieses Moduls)
    fn band(typ: EqTyp, f: f64, gain: f64, q: f64, flanke: u32) -> EqBand {
        EqBand { typ, gain_db: gain, q, flanke, stand: EQ_STAND_R521, ..EqBand::neu(0, f) }
    }

    fn nah(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn glocke() {
        let b = band(EqTyp::Glocke, 1000.0, 6.0, 2.0, 12);
        assert!(nah(band_db(&b, 6.0, 1000.0), 6.0, 1e-9));
        assert!(nah(band_db(&b, 6.0, 10.0), 0.0, 0.01));
        assert!(nah(band_db(&b, 6.0, 100_000.0), 0.0, 0.01));
        // Absenkung ist das Spiegelbild der Anhebung
        for f in [200.0, 700.0, 1000.0, 1500.0, 9000.0] {
            assert!(nah(band_db(&b, 6.0, f), -band_db(&b, -6.0, f), 1e-9));
        }
        // Gain 0: flach
        assert!(nah(band_db(&b, 0.0, 1234.0), 0.0, 1e-9));
    }

    #[test]
    fn hoch_und_tiefpass() {
        for (i, &flanke) in EQ_FLANKEN.iter().enumerate() {
            let tp = band(EqTyp::Tiefpass, 1000.0, 0.0, Q0, flanke);
            let hp = band(EqTyp::Hochpass, 1000.0, 0.0, Q0, flanke);
            assert_eq!(tp.ordnung(), [1, 2, 3, 4, 6, 8, 12, 16][i]);
            // Butterworth: −3,01 dB an der Eckfrequenz, bei jeder Ordnung
            assert!(nah(band_db(&tp, 0.0, 1000.0), -3.0103, 1e-3), "{flanke}: {}", band_db(&tp, 0.0, 1000.0));
            assert!(nah(band_db(&hp, 0.0, 1000.0), -3.0103, 1e-3));
            // Flanke: je Oktave die genannten dB (weit im Sperrbereich)
            let d = band_db(&tp, 0.0, 8000.0) - band_db(&tp, 0.0, 16_000.0);
            assert!(nah(d, flanke as f64 * 1.0034, 0.05 * flanke as f64), "{flanke}: {d}");
            // Hochpass ist das Spiegelbild
            assert!(nah(band_db(&hp, 0.0, 250.0), band_db(&tp, 0.0, 4000.0), 1e-9));
            // Durchlass flach
            assert!(nah(band_db(&tp, 0.0, 20.0), 0.0, 0.01));
            assert!(band_db(&hp, 0.0, 0.0) < -100.0);
        }
        // Q hebt die Eckfrequenz um 20·log10(Q/Q0) an, bei jeder Flanke ab 12 dB
        for flanke in [12, 24, 48, 96] {
            let tp = band(EqTyp::Tiefpass, 1000.0, 0.0, 2.0 * Q0, flanke);
            assert!(nah(band_db(&tp, 0.0, 1000.0), -3.0103 + 6.0206, 1e-3), "{flanke}");
        }
    }

    #[test]
    fn regale() {
        for &flanke in &EQ_FLANKEN {
            let ts = band(EqTyp::TiefenRegal, 200.0, 9.0, Q0, flanke);
            let hs = band(EqTyp::HoehenRegal, 200.0, 9.0, Q0, flanke);
            assert!(nah(band_db(&ts, 9.0, 0.01), 9.0, 0.01), "{flanke}");
            assert!(nah(band_db(&ts, 9.0, 1.0e6), 0.0, 0.01));
            assert!(nah(band_db(&ts, 9.0, 200.0), 4.5, 1e-6), "{flanke}: Mitte {}", band_db(&ts, 9.0, 200.0));
            assert!(nah(band_db(&hs, 9.0, 1.0e6), 9.0, 0.01));
            assert!(nah(band_db(&hs, 9.0, 0.01), 0.0, 0.01));
            assert!(nah(band_db(&hs, 9.0, 200.0), 4.5, 1e-6));
            // Absenkung ist das Spiegelbild
            assert!(nah(band_db(&ts, 9.0, 150.0), -band_db(&ts, -9.0, 150.0), 1e-9));
            // Butterworth: monoton
            let mut vor = band_db(&ts, 9.0, 1.0);
            for i in 1..200 {
                let y = band_db(&ts, 9.0, 10f64.powf(i as f64 * 0.03));
                assert!(y <= vor + 1e-9, "{flanke}: nicht monoton");
                vor = y;
            }
        }
        // 12 dB/Okt entspricht dem Shelf aus dem Cookbook: A(s² + √A/Q·s + A)/(A·s² + √A/Q·s + 1)
        let ts = band(EqTyp::TiefenRegal, 1000.0, 6.0, 1.3, 12);
        let a = 10f64.powf(6.0 / 40.0);
        for f in [100.0, 600.0, 1000.0, 2500.0] {
            let s = Komplex::neu(0.0, f / 1000.0);
            let rbj = quad(s, a, a * a.sqrt() / 1.3, a * a).durch(quad(s, a, a.sqrt() / 1.3, 1.0));
            assert!(nah(band_db(&ts, 6.0, f), rbj.db(), 1e-9));
        }
    }

    #[test]
    fn kerbe_bandpass_kippe() {
        let k = band(EqTyp::Kerbe, 1000.0, 0.0, 4.0, 12);
        assert!(band_db(&k, 0.0, 1000.0) < -200.0);
        assert!(nah(band_db(&k, 0.0, 100.0), 0.0, 0.05));
        let bp = band(EqTyp::Bandpass, 1000.0, 0.0, 4.0, 12);
        assert!(nah(band_db(&bp, 0.0, 1000.0), 0.0, 1e-9));
        assert!(band_db(&bp, 0.0, 100.0) < -20.0);
        let t = band(EqTyp::Kippe, 1000.0, 6.0, 1.0, 12);
        assert!(nah(band_db(&t, 6.0, 1000.0), 0.0, 1e-9));
        assert!(nah(band_db(&t, 6.0, 1.0), -6.0, 0.01));
        assert!(nah(band_db(&t, 6.0, 1.0e6), 6.0, 0.01));
    }

    #[test]
    fn gesamt_mit_skalierung_und_schaltern() {
        let mut e = EqEinstellung::default();
        e.band_anlegen(100.0);
        e.band_anlegen(1000.0);
        e.baender[0].gain_db = 6.0;
        e.baender[1].gain_db = -4.0;
        e.baender[0].q = 4.0;
        e.baender[1].q = 4.0;
        assert!(nah(gesamt_db(&e, 100.0), 6.0, 0.05));
        assert!(nah(gesamt_db(&e, 1000.0), -4.0, 0.05));
        e.skalierung = 0.5;
        assert!(nah(gesamt_db(&e, 100.0), 3.0, 0.05));
        e.baender[0].an = false;
        assert!(nah(gesamt_db(&e, 100.0), 0.0, 0.05));
        assert_eq!(gesamt_db(&EqEinstellung::default(), 440.0), 0.0);
    }
}
