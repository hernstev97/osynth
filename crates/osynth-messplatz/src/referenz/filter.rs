//! Koeffizienten der Filter-Prüfgeräte: Glocke und Shelves nach dem Audio EQ Cookbook
//! (Bristow-Johnson), Hoch- und Tiefpass als Butterworth über die bilineare Transformation.
//! Alles in 64 Bit. Die Koeffizienten sind auf a0 = 1 normiert (jeder Wert durch a0 geteilt).
//!
//! Aus denselben Koeffizienten rechnet [`crate::soll::frequenzgang`] die Sollkurve; das Gerät
//! in [`super::Geraet`] läuft mit ihnen im Zeitbereich.
use super::{Referenz, ReferenzFehler};
use std::f64::consts::PI;

/// Ein Abschnitt zweiter Ordnung, a0 = 1:
/// H(z) = (b0 + b1·z⁻¹ + b2·z⁻²) / (1 + a1·z⁻¹ + a2·z⁻²).
/// Ein Abschnitt erster Ordnung hat b2 = a2 = 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Biquad {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl Biquad {
    /// H(z) = 1
    pub const EINS: Biquad = Biquad { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 };

    /// Ein Sample in transponierter Direktform II. `z` sind die beiden Speicher des Abschnitts.
    #[inline]
    pub fn schritt(&self, z: &mut [f64; 2], x: f64) -> f64 {
        let y = self.b0 * x + z[0];
        z[0] = self.b1 * x - self.a1 * y + z[1];
        z[1] = self.b2 * x - self.a2 * y;
        y
    }
}

/// Höchstens so viele Abschnitte hat ein Filter-Prüfgerät (Butterworth 8. Ordnung).
pub const MAX_ABSCHNITTE: usize = 4;

/// Kette von Abschnitten, in der Reihenfolge, in der das Signal sie durchläuft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kette {
    n: usize,
    abschnitte: [Biquad; MAX_ABSCHNITTE],
}

impl Kette {
    fn aus(liste: &[Biquad]) -> Kette {
        let mut abschnitte = [Biquad::EINS; MAX_ABSCHNITTE];
        abschnitte[..liste.len()].copy_from_slice(liste);
        Kette { n: liste.len(), abschnitte }
    }

    pub fn abschnitte(&self) -> &[Biquad] {
        &self.abschnitte[..self.n]
    }
}

/// Die drei Cookbook-Filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CookbookArt {
    Glocke,
    TiefenShelf,
    HoehenShelf,
}

/// Cookbook-Biquad („peakingEQ“, „lowShelf“, „highShelf“) mit alpha = sin(w0)/(2·q).
/// Die Werte müssen gültig sein (0 < f0 < fs/2, q > 0); das prüft [`Referenz::pruefen`].
pub fn cookbook(art: CookbookArt, f0: f64, q: f64, gain_db: f64, abtastrate: f64) -> Biquad {
    let a = 10f64.powf(gain_db / 40.0);
    let w0 = 2.0 * PI * f0 / abtastrate;
    let (sn, cs) = (w0.sin(), w0.cos());
    let alpha = sn / (2.0 * q);
    let (b0, b1, b2, a0, a1, a2) = match art {
        CookbookArt::Glocke => (1.0 + alpha * a, -2.0 * cs, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cs, 1.0 - alpha / a),
        CookbookArt::TiefenShelf => {
            let w = 2.0 * a.sqrt() * alpha;
            (
                a * ((a + 1.0) - (a - 1.0) * cs + w),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cs),
                a * ((a + 1.0) - (a - 1.0) * cs - w),
                (a + 1.0) + (a - 1.0) * cs + w,
                -2.0 * ((a - 1.0) + (a + 1.0) * cs),
                (a + 1.0) + (a - 1.0) * cs - w,
            )
        }
        CookbookArt::HoehenShelf => {
            let w = 2.0 * a.sqrt() * alpha;
            (
                a * ((a + 1.0) + (a - 1.0) * cs + w),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cs),
                a * ((a + 1.0) + (a - 1.0) * cs - w),
                (a + 1.0) - (a - 1.0) * cs + w,
                2.0 * ((a - 1.0) - (a + 1.0) * cs),
                (a + 1.0) - (a - 1.0) * cs - w,
            )
        }
    };
    Biquad { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 }
}

/// Butterworth-Hoch- oder -Tiefpass der Ordnung `ordnung` (1, 2, 4, 8) mit −3 dB bei `f0`.
///
/// Herleitung: Der analoge Tiefpass mit Grenzfrequenz 1 hat die Pole
/// s_k = e^(jπ(2k + n + 1)/(2n)), k = 0 … n − 1. Je zwei konjugierte Pole ergeben den Nenner
/// s² + d_k·s + 1 mit d_k = 2·sin(π(2k + 1)/(2n)), k = 0 … n/2 − 1; bei ungerader Ordnung kommt
/// (s + 1) dazu. Bilineare Transformation mit Vorverzerrung auf f0: K = tan(π·f0/fs), für den
/// Tiefpass s = (1/K)·(1 − z⁻¹)/(1 + z⁻¹), für den Hochpass s = K·(1 + z⁻¹)/(1 − z⁻¹). Daraus
///
/// * zweite Ordnung: a0 = 1 + d·K + K², a1 = 2(K² − 1)/a0, a2 = (1 − d·K + K²)/a0;
///   Tiefpass b = (K², 2K², K²)/a0, Hochpass b = (1, −2, 1)/a0
/// * erste Ordnung: a1 = (K − 1)/(K + 1); Tiefpass b = (K, K)/(K + 1), Hochpass b = (1, −1)/(K + 1)
///
/// Das ist dasselbe Filter wie `scipy.signal.butter(ordnung, f0, btype, fs=fs)`. Die Abschnitte
/// stehen in der Reihenfolge k = 0, 1, … (höchste Güte zuerst).
pub fn butterworth(hochpass: bool, f0: f64, ordnung: u32, abtastrate: f64) -> Kette {
    let k = (PI * f0 / abtastrate).tan();
    let mut liste = [Biquad::EINS; MAX_ABSCHNITTE];
    let mut n = 0;
    let paare = (ordnung / 2) as usize;
    for i in 0..paare.min(MAX_ABSCHNITTE) {
        let d = 2.0 * (PI * (2 * i + 1) as f64 / (2.0 * ordnung as f64)).sin();
        let a0 = 1.0 + d * k + k * k;
        let (b0, b1, b2) = if hochpass { (1.0, -2.0, 1.0) } else { (k * k, 2.0 * (k * k), k * k) };
        liste[n] = Biquad { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: 2.0 * (k * k - 1.0) / a0, a2: (1.0 - d * k + k * k) / a0 };
        n += 1;
    }
    if ordnung % 2 == 1 && n < MAX_ABSCHNITTE {
        let a0 = k + 1.0;
        let (b0, b1) = if hochpass { (1.0, -1.0) } else { (k, k) };
        liste[n] = Biquad { b0: b0 / a0, b1: b1 / a0, b2: 0.0, a1: (k - 1.0) / a0, a2: 0.0 };
        n += 1;
    }
    Kette::aus(&liste[..n])
}

/// Zweig einer Frequenzweiche bei `f0`. `typ` 0: Butterworth 2. Ordnung; 1: Linkwitz-Riley
/// 2. Ordnung (zwei Butterworth-Abschnitte 1. Ordnung hintereinander); 2: Linkwitz-Riley
/// 4. Ordnung (zweimal Butterworth 2. Ordnung hintereinander).
pub fn weiche(hochpass: bool, typ: u32, f0: f64, abtastrate: f64) -> Kette {
    let ordnung = if typ == 1 { 1 } else { 2 };
    let einer = butterworth(hochpass, f0, ordnung, abtastrate).abschnitte()[0];
    if typ == 0 { Kette::aus(&[einer]) } else { Kette::aus(&[einer, einer]) }
}

/// Koeffizienten des linearphasigen FIR-Tiefpasses mit 2·`halb` + 1 Werten nach `aus`
/// (mindestens so lang): Spaltfunktion mal Hann-Fenster, auf Summe 1 normiert.
///
/// t = i − halb, x = f0/fs: roh[i] = 0,5·(1 + cos(π·t/(halb + 1))) · 2x · si(2x·t) mit
/// si(u) = sin(πu)/(πu), si(0) = 1. h[i] = roh[i] / Σ roh (Summe über i aufsteigend).
pub fn linfir(f0: f64, halb: usize, abtastrate: f64, aus: &mut [f64]) {
    let x = f0 / abtastrate;
    let n = 2 * halb + 1;
    let mut summe = 0.0;
    for (i, platz) in aus[..n].iter_mut().enumerate() {
        let t = i as f64 - halb as f64;
        let u = 2.0 * x * t;
        let si = if t == 0.0 { 1.0 } else { (PI * u).sin() / (PI * u) };
        let fenster = 0.5 * (1.0 + (PI * t / (halb as f64 + 1.0)).cos());
        *platz = fenster * 2.0 * x * si;
        summe += *platz;
    }
    for platz in aus[..n].iter_mut() {
        *platz /= summe;
    }
}

/// Abschnitte eines Filter-Prüfgeräts. `Ok(None)` für Geräte, die kein Filter aus Biquads sind
/// (Durchleitung, Verzögerung, Verzerrer, Kompressor); `Err` für ungültige Werte.
pub fn kette(geraet: &Referenz, abtastrate: u32) -> Result<Option<Kette>, ReferenzFehler> {
    geraet.pruefen(abtastrate)?;
    let fs = abtastrate as f64;
    Ok(match *geraet {
        Referenz::Glocke { f0, q, gain_db } => Some(Kette::aus(&[cookbook(CookbookArt::Glocke, f0, q, gain_db, fs)])),
        Referenz::TiefenShelf { f0, q, gain_db } => Some(Kette::aus(&[cookbook(CookbookArt::TiefenShelf, f0, q, gain_db, fs)])),
        Referenz::HoehenShelf { f0, q, gain_db } => Some(Kette::aus(&[cookbook(CookbookArt::HoehenShelf, f0, q, gain_db, fs)])),
        Referenz::Hochpass { f0, ordnung } => Some(butterworth(true, f0, ordnung, fs)),
        Referenz::Tiefpass { f0, ordnung } => Some(butterworth(false, f0, ordnung, fs)),
        _ => None,
    })
}
