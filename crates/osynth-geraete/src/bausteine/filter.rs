//! Filter erster und zweiter Ordnung, deren Betragsgang dem analogen Vorbild bis kurz vor die
//! halbe Abtastrate folgt, und die laufende Änderungen ihrer Parameter aushalten.
//!
//! # Das Problem
//! Die übliche bilineare Transformation staucht die Frequenzachse: Nahe Nyquist wird eine
//! Glocke schmaler, ein Shelf steiler, ein Tiefpass fällt zu schnell („Cramping“). Ein einzelner
//! Biquad kann das analoge Vorbild dort grundsätzlich nur auf einige Zehntel dB treffen, weil
//! `|H(ω)|²` als Funktion von `φ = sin²(ω/2)` bei `φ = 1` (Nyquist) einen Wurzel-Verzweigungspunkt
//! hat, den zwei Pole und zwei Nullstellen nicht nachbilden.
//!
//! # Der Weg hier
//! Jedes analoge Teilfilter (erste oder zweite Ordnung, [`Analog`]) wird zu **einem oder zwei**
//! digitalen Abschnitten zweiter Ordnung ([`Teil`]):
//!
//! 1. **Hauptabschnitt.** Die Pole kommen aus der Impulsinvarianz (`z = e^(s·T)`), damit eine
//!    Resonanz nahe Nyquist nicht schmaler wird (wie bei Vicanek, „Matched Second Order Digital
//!    Filters“, 2016). Der Zähler wird so gewählt, dass der Betrag an bis zu 13 Stützstellen
//!    zwischen 0 Hz und der Abgleichgrenze im Sinn kleinster relativer Fehlerquadrate zum Vorbild
//!    passt (Gleichanteil bzw. Nullstellen bei 0 Hz exakt). Das ist eine lineare Aufgabe mit
//!    höchstens zwei Unbekannten.
//! 2. **Korrekturabschnitt**, nur wenn der Hauptabschnitt allein an den Stützstellen um mehr
//!    als [`KORREKTUR_AB_DB`] abweicht (Bänder ab etwa 1 kHz bei 44,1 und 48 kHz): zwei feste
//!    reelle Pole auf der negativen reellen Achse ([`KORREKTUR_POLE`]), die den Verzweigungsschnitt
//!    nachbilden, und ein gemeinsamer Zähler vierten Grades für Haupt- und Korrekturabschnitt
//!    (vier Unbekannte, wieder linear). Seine Nullstellen werden gesucht und auf die beiden
//!    Abschnitte verteilt.
//!
//! Die Abgleichgrenze liegt bei `min(30 kHz, 0,907 · fs/2)`: 20,0 kHz bei 44,1 kHz, 21,8 kHz
//! bei 48 kHz, 30 kHz ab 88,2 kHz. Darüber, bis Nyquist, ist die Kurve frei; ein reelles
//! digitales Filter hat bei Nyquist immer die Steigung 0, das Vorbild nicht.
//!
//! Absenkungen (Glocke, Shelf, Kippe mit negativem Gain) sind der exakte Kehrwert der Anhebung:
//! entworfen wird die Anhebung, dann tauschen Pole und Nullstellen ([`Koeffizienten::umkehren`]).
//! So sitzt die scharfe Stelle immer in den analytisch abgebildeten Polen, und Anheben und
//! Absenken heben sich genau auf.
//!
//! # Struktur
//! Gerechnet wird jeder Abschnitt als Zustandsvariablenfilter mit Trapez-Integratoren (Simper,
//! Zavalishin) in `f64`. Die Koeffizienten stehen in der Form des analogen Prototyps
//! ([`Koeffizienten`]: `g`, `k` für die Pole, `cl`, `cb`, `ch` für den Zähler); jeder stabile
//! Biquad lässt sich so schreiben. Die Struktur bleibt stabil, wenn sich die Koeffizienten in
//! jedem Sample ändern (Wishnick, DAFx 2014), rauscht bei tiefen Frequenzen und hoher Güte kaum,
//! und zwischen zwei Koeffizientensätzen lässt sich linear gleiten ([`Abschnitt::ziel`]), ohne
//! dass es knackt.
//!
//! # Kosten
//! Ein Entwurf ([`Entwerfer::entwerfen`]) rechnet ohne Speicherreservierung und ist für das
//! Neuberechnen im Audio-Thread gedacht (dynamische Bänder, Automation). Ein Abschnitt kostet je
//! Sample und Kanal neun Multiplikationen.
pub use crate::eq::soll::Komplex;
use std::f64::consts::{FRAC_1_SQRT_2, PI};

/// Güte ohne Überhöhung (Butterworth)
pub const Q0: f64 = FRAC_1_SQRT_2;
/// Höchstzahl analoger Teilfilter je Kaskade (Ordnung 16 = 96 dB/Okt)
pub const MAX_TEILE: usize = 8;
/// Höchste Ordnung einer Kaskade
pub const MAX_ORDNUNG: usize = 16;
/// Radien der beiden festen Pole des Korrekturabschnitts (bei `z = −0,3` und `z = −0,7`).
/// Durch Probieren über Glocken, Shelves und Pässe bei 44,1 und 48 kHz gewählt.
pub const KORREKTUR_POLE: [f64; 2] = [0.3, 0.7];
/// Weicht der Hauptabschnitt allein an den Stützstellen um mehr als so viele dB vom Vorbild ab,
/// kommt der Korrekturabschnitt dazu.
pub const KORREKTUR_AB_DB: f64 = 0.002;
/// Obere Grenze des Abgleichs in Hz (darüber hört man nichts, und die Oberfläche zeichnet bis hier)
pub const ABGLEICH_BIS_HZ: f64 = 30_000.0;
/// Obere Grenze des Abgleichs als Anteil der halben Abtastrate (20 kHz bei 44,1 kHz)
pub const ABGLEICH_BIS_NYQUIST: f64 = 0.907;

const RASTER: usize = 8;
const PUNKTE: usize = RASTER + 5;

// ---------------------------------------------------------------------------
// Koeffizienten
// ---------------------------------------------------------------------------

/// Ein digitaler Abschnitt zweiter Ordnung in der Form seines analogen Prototyps:
///
/// ```text
/// H = (ch·s² + cb·s + cl) / (s² + k·s + 1)   mit   s = j·tan(ω/2) / g
/// ```
///
/// `g = tan(ωc/2)` legt die Eckfrequenz, `k` die Dämpfung (1/Q) der Pole; `cl`, `cb`, `ch` sind
/// die Anteile von Tief-, Band- und Hochpass. Stabil und minimalphasig, wenn `g, k > 0` und
/// `cl, cb, ch ≥ 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Koeffizienten {
    pub g: f64,
    pub k: f64,
    pub cl: f64,
    pub cb: f64,
    pub ch: f64,
}

impl Koeffizienten {
    /// Lässt das Signal unverändert durch (Zähler gleich Nenner).
    pub const DURCHLASS: Koeffizienten = Koeffizienten { g: 1.0, k: 2.0, cl: 1.0, cb: 2.0, ch: 1.0 };

    /// Aus einem Biquad `(b0 + b1·z⁻¹ + b2·z⁻²) / (1 + a1·z⁻¹ + a2·z⁻²)` mit stabilen Polen.
    /// Der Zähler muss minimalphasig sein (sonst kommt die minimalphasige Fassung gleichen
    /// Betrags heraus). `None`, wenn die Pole nicht stabil sind.
    pub fn aus_biquad(b: [f64; 3], a1: f64, a2: f64) -> Option<Koeffizienten> {
        let d0 = 1.0 + a1 + a2;
        let d1 = 1.0 - a1 + a2;
        if !(d0 > 0.0 && d1 > 0.0 && a2 < 1.0) {
            return None;
        }
        let g = (d0 / d1).sqrt();
        let k = 2.0 * (1.0 - a2) / (g * d1);
        let cl = (b[0] + b[1] + b[2]) / d0;
        let ch = (b[0] - b[1] + b[2]) / d1;
        let cb = 2.0 * (b[0] - b[2]) / (g * d1);
        Some(Koeffizienten { g, k, cl: cl.abs(), cb: cb.abs(), ch: ch.abs() })
    }

    /// Als Biquad: `([b0, b1, b2], [1, a1, a2])`.
    pub fn biquad(&self) -> ([f64; 3], [f64; 3]) {
        let Koeffizienten { g, k, cl, cb, ch } = *self;
        let n = 1.0 + k * g + g * g;
        let b0 = (ch + cb * g + cl * g * g) / n;
        let b1 = 2.0 * (cl * g * g - ch) / n;
        let b2 = (ch - cb * g + cl * g * g) / n;
        ([b0, b1, b2], [1.0, 2.0 * (g * g - 1.0) / n, (1.0 - k * g + g * g) / n])
    }

    /// Komplexe Antwort bei der Kreisfrequenz `w` (Radiant je Sample, 0 … π).
    pub fn antwort_w(&self, w: f64) -> Komplex {
        let w = w.abs();
        if w >= PI - 1e-12 {
            return Komplex::neu(self.ch, 0.0);
        }
        let x = (0.5 * w).tan() / self.g;
        if x > 1e100 {
            return Komplex::neu(self.ch, 0.0);
        }
        Komplex::neu(self.cl - self.ch * x * x, self.cb * x).durch(Komplex::neu(1.0 - x * x, self.k * x))
    }

    /// Komplexe Antwort bei `f` Hz.
    pub fn antwort(&self, f: f64, abtastrate: f64) -> Komplex {
        self.antwort_w(2.0 * PI * f / abtastrate)
    }

    /// Komplexe Antwort bei der Kreisfrequenz `ω`, gegeben als `tan(ω/2)` (für viele Abschnitte
    /// an derselben Frequenz: der Tangens wird nur einmal gerechnet).
    #[inline]
    pub fn antwort_tan(&self, tan_halb: f64) -> Komplex {
        let x = tan_halb / self.g;
        if !(x < 1e100) {
            return Komplex::neu(self.ch, 0.0);
        }
        Komplex::neu(self.cl - self.ch * x * x, self.cb * x).durch(Komplex::neu(1.0 - x * x, self.k * x))
    }

    /// Kehrwert des Abschnitts (Pole und Nullstellen tauschen). `None`, wenn eine Nullstelle
    /// auf oder zu nah am Einheitskreis liegt (der Kehrwert wäre nicht stabil).
    pub fn umkehren(&self) -> Option<Koeffizienten> {
        let Koeffizienten { g, k, cl, cb, ch } = *self;
        if !(cl > 0.0 && ch > 1e-9 * cl && cb > 1e-9 * (cl * ch).sqrt()) {
            return None;
        }
        let q = (cl * ch).sqrt();
        let u = Koeffizienten { g: g * (cl / ch).sqrt(), k: cb / q, cl: 1.0 / cl, cb: k / q, ch: 1.0 / ch };
        u.gueltig().then_some(u)
    }

    /// Stabil, minimalphasig und endlich?
    pub fn gueltig(&self) -> bool {
        let Koeffizienten { cl, cb, ch, .. } = *self;
        self.stabil() && cl >= 0.0 && cb >= 0.0 && ch >= 0.0
    }

    /// Stabil und endlich (ein Allpass ist nicht minimalphasig: sein `cb` ist negativ)?
    pub fn stabil(&self) -> bool {
        let Koeffizienten { g, k, cl, cb, ch } = *self;
        g.is_finite() && k.is_finite() && cl.is_finite() && cb.is_finite() && ch.is_finite() && g > 0.0 && k > 0.0
    }

    /// Allpass zu den Polen `g`, `k` (zweite Ordnung).
    pub fn allpass(g: f64, k: f64) -> Koeffizienten {
        Koeffizienten { g, k, cl: 1.0, cb: -k, ch: 1.0 }
    }
}

// ---------------------------------------------------------------------------
// Analoge Vorbilder
// ---------------------------------------------------------------------------

/// Analoges Teilfilter erster oder zweiter Ordnung in `s = j·f/f0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Analog {
    /// 1 oder 2
    pub ordnung: u8,
    /// Zähler `b0 + b1·s + b2·s²` (bei Ordnung 1 ist `b2` ohne Bedeutung)
    pub zaehler: [f64; 3],
    /// Nenner `a0 + a1·s + s²` (Ordnung 2) bzw. `a0 + s` (Ordnung 1)
    pub nenner: [f64; 2],
    /// Zahl der Nullstellen bei 0 Hz (Hochpass 2 bzw. 1, Bandpass 1); sie werden exakt gesetzt
    pub nullen_dc: u8,
    /// Nullstellen auf der Frequenzachse bei `f0 · √(b0/b2)` (Kerbe, Steilwand); sie werden
    /// exakt gesetzt
    pub kerbe: bool,
    /// Allpass: Der Zähler ist das Spiegelbild des Nenners (`b1 < 0`); der digitale Abschnitt
    /// bekommt die Pole der Impulsinvarianz und hat den Betrag 1.
    pub allpass: bool,
    /// Der digitale Abschnitt entsteht durch die bilineare Transformation, an der Bandfrequenz
    /// vorverzerrt, statt durch den Abgleich an das analoge Vorbild (Steilwand: so rechnet das
    /// Vorbild ohne Latenz, die Flanke rückt nahe der halben Abtastrate zusammen).
    pub bilinear: bool,
}

impl Analog {
    const EINS: Analog = Analog { ordnung: 2, zaehler: [1.0, 1.0, 1.0], nenner: [1.0, 1.0], nullen_dc: 0, kerbe: false, allpass: false, bilinear: false };

    /// Komplexe Antwort bei `u = f/f0`.
    pub fn antwort(&self, u: f64) -> Komplex {
        let [b0, b1, b2] = self.zaehler;
        let [a0, a1] = self.nenner;
        if self.ordnung == 2 {
            Komplex::neu(b0 - b2 * u * u, b1 * u).durch(Komplex::neu(a0 - u * u, a1 * u))
        } else {
            Komplex::neu(b0, b1 * u).durch(Komplex::neu(a0, u))
        }
    }

    /// Betragsquadrat bei `u = f/f0`.
    pub fn betrag2(&self, u: f64) -> f64 {
        let [b0, b1, b2] = self.zaehler;
        let [a0, a1] = self.nenner;
        let u2 = u * u;
        if self.ordnung == 2 {
            let z = b0 - b2 * u2;
            let n = a0 - u2;
            (z * z + b1 * b1 * u2) / (n * n + a1 * a1 * u2)
        } else {
            (b0 * b0 + b1 * b1 * u2) / (a0 * a0 + u2)
        }
    }
}

/// Filterart einer Kaskade.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Art {
    /// Glocke: `(s² + s·A/Q + 1) / (s² + s/(A·Q) + 1)`, `A = 10^(G/40)`
    Glocke,
    /// Tiefen-Shelf der Ordnung N nach Butterworth, bei f0 die halbe Verstärkung in dB
    TiefenShelf,
    /// Höhen-Shelf (Spiegelbild des Tiefen-Shelfs)
    HoehenShelf,
    /// Hochpass der Ordnung N (Butterworth, Q hebt die Eckfrequenz an)
    Hochpass,
    /// Tiefpass der Ordnung N
    Tiefpass,
    /// Kerbe: `(s² + 1) / (s² + s/Q + 1)`
    Kerbe,
    /// Bandpass: `(s/Q) / (s² + s/Q + 1)`, Spitze 0 dB
    Bandpass,
    /// Kippe: `(A·s + 1) / (s + A)`, `A = 10^(G/20)`
    Kippe,
    /// Kipp-Shelf der Ordnung N: Höhen-Shelf mit `2·G`, um `−G` verschoben (M)
    KippShelf,
    /// Flache Kippe: sechs Pol-Nullstellen-Paare bei festen Frequenzen, `G/5` dB je Oktave (M)
    FlachKippe,
    /// Allpass der Ordnung N mit den Polen nach Butterworth (M)
    Allpass,
}

impl Art {
    /// Hat die Art einen Gain?
    pub fn hat_gain(self) -> bool {
        matches!(self, Art::Glocke | Art::TiefenShelf | Art::HoehenShelf | Art::Kippe | Art::KippShelf | Art::FlachKippe)
    }

    /// Hat die Art eine wählbare Ordnung (sonst fest: Kippe 1, flache Kippe 6)? Glocke, Kerbe
    /// und Bandpass haben sie nur im aktuellen Rechenstand ([`Vorgabe::alt`]).
    pub fn hat_ordnung(self) -> bool {
        !matches!(self, Art::Kippe | Art::FlachKippe)
    }
}

/// Exponent, mit dem das angezeigte Q des Vorbilds (inneres Q · √2) auf die Güte des schärfsten
/// Teilfilters eines Shelfs wirkt: `Q_teil = Q_Butterworth · (Q·√2)^GUETE_SHELF`. (M) Am Vorbild
/// gemessen: Faktor 1,91787 bei Q 4 und 0,72209 bei Q 0,5, also `ln(4·√2) / ln(40)`: der ganze
/// Reglerweg 0,025 … 40 ändert die Güte um den Faktor 4·√2 in jede Richtung.
pub const GUETE_SHELF: f64 = 0.469_757_151_453_728_4;

/// Steilwand (Brickwall): elliptischer Tiefpass 12. Ordnung, 0,025 dB Welligkeit im
/// Durchlassbereich, 90 dB Sperrdämpfung, Durchlasskante bei der Bandfrequenz. Ohne Latenz
/// entsteht das digitale Filter wie beim Vorbild durch die bilineare Transformation
/// ([`Analog::bilinear`]); das analoge Vorbild gilt für die Soll-Kurve, die lineare Phase und
/// als Ziel der Korrektur in der natürlichen Phase. (M) Ordnung und
/// Kennwerte am Vorbild bestimmt (Abweichung der Kurve 0,02 dB im Durchlassbereich); die
/// Zahlen sind der Entwurf nach Cauer für diese Kennwerte: je Teilfilter Polfrequenz, Polgüte
/// und Nullfrequenz, auf die Bandfrequenz bezogen.
pub const STEILWAND: [(f64, f64, f64); 6] = [
    (0.437983262722, 0.566972965413, 6.258082790767),
    (0.634608178840, 1.060531282676, 2.247502680695),
    (0.814527351796, 2.136431835619, 1.534518852531),
    (0.927628438796, 4.371984111480, 1.283698654451),
    (0.987750770059, 9.658806398318, 1.180175193700),
    (1.013006118821, 33.751892975193, 1.141179688357),
];

/// Bandpass mit 6 dB/Okt: Zahl der Pole der Leiter (M)
pub const BANDPASS_HALB_POLE: usize = 6;
/// Bandpass mit 6 dB/Okt: Nullstelle je Pol, als Vielfaches der Polfrequenz (M: am Vorbild 2,3714)
pub const BANDPASS_HALB_NULL: f64 = 2.3714;

/// Flache Kippe: Mittenfrequenz des ersten der sechs Pol-Nullstellen-Paare in Hz; die weiteren
/// liegen je 2,5 Oktaven höher (8,4 Hz … 48,7 kHz). (M) Am Vorbild abgelesen: fest in Hz,
/// unabhängig von der Bandfrequenz, die nur den Pegel verschiebt.
pub const FLACH_ERSTE_HZ: f64 = 8.408_964_152_537_145;
/// Flache Kippe: Abstand der Paare in Oktaven
pub const FLACH_ABSTAND_OKT: f64 = 2.5;
/// Flache Kippe: Mitte der sechs Paare in Hz; dort liegt die Kurve bei `−1,5·G` unter dem
/// oberen Ende
pub const FLACH_MITTE_HZ: f64 = 640.0;

/// Wurzel einer komplexen Zahl (Hauptwert).
fn wurzel(re: f64, im: f64) -> (f64, f64) {
    let r = re.hypot(im);
    let a = ((r + re) * 0.5).max(0.0).sqrt();
    let b = ((r - re) * 0.5).max(0.0).sqrt();
    (a, if im < 0.0 { -b } else { b })
}

/// Die beiden Teilfilter zweiter Ordnung, in die ein komplexes Polpaar des Prototyps bei der
/// Transformation auf die Bandfrequenz zerfällt: Lösungen von `s² − c·s + 1 = 0` für komplexes
/// `c` (und sein konjugiertes). Liefert je Teilfilter `[a0, a1]` von `s² + a1·s + a0`, das mit
/// der tieferen Frequenz zuerst; ihr Produkt der `a0` ist 1.
fn bandpaar(c: (f64, f64)) -> [[f64; 2]; 2] {
    // s = c/2 ± √(c²/4 − 1)
    let (hr, hi) = (0.5 * c.0, 0.5 * c.1);
    let (wr, wi) = wurzel(hr * hr - hi * hi - 1.0, 2.0 * hr * hi);
    let (ar, ai) = (hr + wr, hi + wi);
    let (br, bi) = (hr - wr, hi - wi);
    let (ma, mb) = (ar * ar + ai * ai, br * br + bi * bi);
    let (x, y) = ([ma, -2.0 * ar], [mb, -2.0 * br]);
    if ma <= mb { [x, y] } else { [y, x] }
}

/// Was ein Filter tun soll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vorgabe {
    pub art: Art,
    /// Hz
    pub frequenz: f64,
    /// dB (nur Glocke, Shelf, Kippe)
    pub gain_db: f64,
    /// Güte. Glocke, Kerbe, Bandpass: Bandbreite. Shelf, Hoch- und Tiefpass: Überhöhung an der
    /// Eckfrequenz, 0,707 = ohne.
    pub q: f64,
    /// Ordnung 1 … 16 (6 dB/Okt je Ordnung). Glocke, Kerbe und Bandpass rechnen mit geraden
    /// Ordnungen (12 dB/Okt je Stufe).
    pub ordnung: usize,
    /// Steilwand statt der Flanke (nur Hoch- und Tiefpass, nur im aktuellen Rechenstand)
    pub steilwand: bool,
    /// Rechnen wie bis r521: Glocke, Kerbe und Bandpass immer zweiter Ordnung; Q verteilt sich
    /// bei Shelf, Hoch- und Tiefpass gleichmäßig auf alle Teilfilter. Sonst (M, wie das
    /// Vorbild): Q wirkt nur auf das schärfste Teilfilter, bei Hoch-, Tiefpass und Allpass mit
    /// `Q/Q0`, bei Shelf und Kipp-Shelf mit `(Q/Q0)^GUETE_SHELF`.
    pub alt: bool,
}

impl Vorgabe {
    /// Filter im Rechenstand bis r521 (so rechnen Hilfsfilter und alte Projekte weiter).
    pub fn neu(art: Art, frequenz: f64, gain_db: f64, q: f64, ordnung: usize) -> Vorgabe {
        Vorgabe { art, frequenz, gain_db, q, ordnung, steilwand: false, alt: true }
    }

    /// Filter im aktuellen Rechenstand (OSY-59).
    pub fn form(art: Art, frequenz: f64, gain_db: f64, q: f64, ordnung: usize, steilwand: bool) -> Vorgabe {
        Vorgabe { art, frequenz, gain_db, q, ordnung, steilwand, alt: false }
    }

    fn ist_steilwand(&self) -> bool {
        self.steilwand && !self.alt && matches!(self.art, Art::Hochpass | Art::Tiefpass)
    }

    /// Glocke
    pub fn glocke(frequenz: f64, gain_db: f64, q: f64) -> Vorgabe {
        Vorgabe::neu(Art::Glocke, frequenz, gain_db, q, 2)
    }

    /// Hochpass mit Butterworth-Verlauf
    pub fn hochpass(frequenz: f64, ordnung: usize) -> Vorgabe {
        Vorgabe::neu(Art::Hochpass, frequenz, 0.0, Q0, ordnung)
    }

    /// Tiefpass mit Butterworth-Verlauf
    pub fn tiefpass(frequenz: f64, ordnung: usize) -> Vorgabe {
        Vorgabe::neu(Art::Tiefpass, frequenz, 0.0, Q0, ordnung)
    }

    /// Bandpass
    pub fn bandpass(frequenz: f64, q: f64) -> Vorgabe {
        Vorgabe::neu(Art::Bandpass, frequenz, 0.0, q, 2)
    }

    /// Wirksame Ordnung (1 … 16) nach Art.
    pub fn ordnung(&self) -> usize {
        match self.art {
            Art::Kippe => 1,
            Art::FlachKippe => 6,
            Art::Glocke | Art::Kerbe | Art::Bandpass if self.alt => 2,
            // 12 dB/Okt je Stufe (gerade Ordnungen), dazu 18 dB/Okt (Ordnung 3) und beim Bandpass
            // 6 dB/Okt (Ordnung 1) mit eigenen Vorbildern
            Art::Bandpass if self.ordnung <= 1 => 1,
            Art::Glocke | Art::Kerbe | Art::Bandpass if self.ordnung == 3 => 3,
            Art::Glocke | Art::Kerbe | Art::Bandpass => 2 * (self.ordnung / 2).clamp(1, MAX_ORDNUNG / 2),
            Art::Hochpass | Art::Tiefpass if self.ist_steilwand() => 12,
            _ => self.ordnung.clamp(1, MAX_ORDNUNG),
        }
    }

    /// Die analogen Teilfilter (in `s = j·f/frequenz`). Liefert ihre Zahl. Bei `umgekehrt` sind
    /// es die Teilfilter der Anhebung mit `|gain_db|`; das Filter ist ihr Kehrwert. Gain 0 bei
    /// Glocke, Shelf und Kippe ergibt 0 Teilfilter (Durchlass).
    pub fn analog(&self, direkt: bool, aus: &mut [Analog; MAX_TEILE]) -> (usize, bool) {
        let q = self.q.max(1e-3);
        let n = self.ordnung();
        let m = n / 2;
        let alt = self.alt;
        let faktor = if m > 0 { (Q0 / q).powf(1.0 / m as f64) } else { 1.0 };
        // Dämpfung des Teilfilters k (das erste ist das schärfste) nach Butterworth, mit Q:
        // alt gleichmäßig auf alle verteilt, sonst nur auf das erste (M).
        let exponent = if matches!(self.art, Art::TiefenShelf | Art::HoehenShelf | Art::KippShelf) { GUETE_SHELF } else { 1.0 };
        let schaerfe = (Q0 / q).powf(exponent);
        let d = |k: usize| {
            let bw = 2.0 * ((2 * k + 1) as f64 * PI / (2 * n) as f64).sin();
            if alt {
                bw * faktor
            } else if k == 0 {
                bw * schaerfe
            } else {
                bw
            }
        };
        let mut umgekehrt = false;
        let mut gain = self.gain_db;
        if self.art.hat_gain() {
            if gain == 0.0 || !gain.is_finite() {
                return (0, false);
            }
            if gain < 0.0 && !direkt {
                umgekehrt = true;
                gain = -gain;
            }
        }
        let mut z = 0;
        let mut dazu = |a: Analog| {
            aus[z] = a;
            z += 1;
        };
        let zwei = |zaehler: [f64; 3], nenner: [f64; 2], nullen_dc: u8| Analog { ordnung: 2, zaehler, nenner, nullen_dc, kerbe: false, allpass: false, bilinear: false };
        let eins = |zaehler: [f64; 2], a0: f64, nullen_dc: u8| Analog { ordnung: 1, zaehler: [zaehler[0], zaehler[1], 0.0], nenner: [a0, 0.0], nullen_dc, kerbe: false, allpass: false, bilinear: false };
        let kerbe = |zaehler: [f64; 3], nenner: [f64; 2]| Analog { ordnung: 2, zaehler, nenner, nullen_dc: 0, kerbe: true, allpass: false, bilinear: false };
        // Winkel des Polpaars k eines Butterworth-Prototyps der Ordnung `mp` als (Re, Im) auf
        // dem Einheitskreis, linke Halbebene
        let proto = |mp: usize, k: usize| {
            let dk = 2.0 * ((2 * k + 1) as f64 * PI / (2 * mp) as f64).sin();
            (-0.5 * dk, (1.0 - 0.25 * dk * dk).max(0.0).sqrt())
        };
        match self.art {
            // (M) Glocke mit 18 dB/Okt (M = 1,5): ein Shelf zweiter Ordnung in p = Q·(s + 1/s) mit
            // den Radien g^(±1/4), dessen Dämpfung vom Gain abhängt: d² = 2·√2·cosh(ln(g)/4).
            // Am Vorbild an 17 Gains von −24 bis +30 dB gemessen, Abweichung unter 0,001 dB.
            // (Allgemein für M zwischen 1 und 2: d² = 2^(3−M)·cosh(ln(g)·√((2−M)/8)).)
            Art::Glocke if n == 3 => {
                let g = 10f64.powf(gain / 20.0);
                let a = g.powf(0.25);
                let dd = (2.0 * std::f64::consts::SQRT_2 * (0.25 * g.ln()).cosh()).sqrt();
                if dd < 2.0 {
                    let (re, im) = (-0.5 * dd, (1.0 - 0.25 * dd * dd).sqrt());
                    let zn = bandpaar((a * re / q, a * im / q));
                    let nn = bandpaar((re / (a * q), im / (a * q)));
                    for i in 0..2 {
                        dazu(zwei([zn[i][0], zn[i][1], 1.0], nn[i], 0));
                    }
                } else {
                    // über etwa 30 dB zwei reelle Pole: je einer wird ein Teilfilter bei f0
                    let w = (0.25 * dd * dd - 1.0).sqrt();
                    for r in [0.5 * dd + w, 0.5 * dd - w] {
                        dazu(zwei([1.0, r * a / q, 1.0], [1.0, r / (a * q)], 0));
                    }
                }
            }
            // (M) Kerbe mit 18 dB/Okt: Tiefpass der Ordnung 1,5, (1 + p/√2) / (p² + √3·p + 1), in
            // p = 1/(Q·(s + 1/s)): zwei Teilfilter, eines mit der Nullstelle bei f0.
            Art::Kerbe if n == 3 => {
                let nn = bandpaar((-0.5 * 3f64.sqrt() / q, -0.5 / q));
                dazu(kerbe([1.0, 0.0, 1.0], nn[0]));
                dazu(zwei([1.0, 1.0 / (std::f64::consts::SQRT_2 * q), 1.0], nn[1], 0));
            }
            // (M) Bandpass mit 18 dB/Okt: derselbe Tiefpass in p = Q·(s + 1/s).
            Art::Bandpass if n == 3 => {
                let nn = bandpaar((-0.5 * 3f64.sqrt() / q, 0.5 / q));
                dazu(zwei([0.0, 1.0 / (std::f64::consts::SQRT_2 * q), 0.0], nn[0], 1));
                dazu(zwei([1.0, std::f64::consts::SQRT_2 / q, 1.0], nn[1], 0));
            }
            // (M) Bandpass mit 6 dB/Okt: Tiefpass der Ordnung 0,5 (3 dB/Okt) als Leiter aus Polen
            // im Abstand von 2,5 Oktaven (1, 5,66, 32 … mal der Eckfrequenz) und Nullstellen
            // dazwischen (das 2,3714-fache des Pols), in p = Q·(s + 1/s). Sechs Pole, fünf
            // Nullstellen: Jeder Pol wird ein Teilfilter bei f0.
            Art::Bandpass if n == 1 => {
                for k in 0..BANDPASS_HALB_POLE {
                    let pol = 2f64.powf(2.5 * k as f64);
                    if k + 1 < BANDPASS_HALB_POLE {
                        let null = pol * BANDPASS_HALB_NULL;
                        dazu(zwei([pol / null, pol / q, pol / null], [1.0, pol / q], 0));
                    } else {
                        dazu(zwei([0.0, pol / q, 0.0], [1.0, pol / q], 1));
                    }
                }
            }
            // (M) Glocke der Ordnung 2·M: Butterworth-Shelf der Ordnung M in p = Q·(s + 1/s).
            // M = 1 ist die gewohnte Glocke.
            Art::Glocke => {
                let mp = n / 2;
                let a = 10f64.powf(gain / 20.0).powf(1.0 / (2 * mp) as f64);
                for k in 0..mp / 2 {
                    let (re, im) = proto(mp, k);
                    let zn = bandpaar((a * re / q, a * im / q));
                    let nn = bandpaar((re / (a * q), im / (a * q)));
                    for i in 0..2 {
                        dazu(zwei([zn[i][0], zn[i][1], 1.0], nn[i], 0));
                    }
                }
                if mp % 2 == 1 {
                    dazu(zwei([1.0, a / q, 1.0], [1.0, 1.0 / (a * q)], 0));
                }
            }
            // (M) Kerbe der Ordnung 2·M: Butterworth-Tiefpass der Ordnung M in p = 1/(Q·(s + 1/s)).
            Art::Kerbe => {
                let mp = n / 2;
                for k in 0..mp / 2 {
                    let (re, im) = proto(mp, k);
                    // 1/p1 = konj(p1) auf dem Einheitskreis
                    for nn in bandpaar((re / q, -im / q)) {
                        dazu(kerbe([nn[0], 0.0, nn[0]], nn));
                    }
                }
                if mp % 2 == 1 {
                    dazu(kerbe([1.0, 0.0, 1.0], [1.0, 1.0 / q]));
                }
            }
            // (M) Bandpass der Ordnung 2·M: Butterworth-Tiefpass der Ordnung M in p = Q·(s + 1/s).
            Art::Bandpass => {
                let mp = n / 2;
                for k in 0..mp / 2 {
                    let (re, im) = proto(mp, k);
                    for nn in bandpaar((re / q, im / q)) {
                        dazu(zwei([0.0, 1.0 / q, 0.0], nn, 1));
                    }
                }
                if mp % 2 == 1 {
                    dazu(zwei([0.0, 1.0 / q, 0.0], [1.0, 1.0 / q], 1));
                }
            }
            Art::Kippe => {
                let a = 10f64.powf(gain / 20.0);
                dazu(eins([1.0, a], a, 0));
            }
            // (M) Kipp-Shelf: Höhen-Shelf mit dem doppelten Gain, um −G verschoben.
            Art::KippShelf => {
                let g = 10f64.powf(gain / 20.0);
                let a = g.powf(1.0 / n as f64);
                let a2 = a * a;
                // die Verschiebung um −G steckt im Zähler des ersten Teilfilters
                let mut skala = 1.0 / g;
                for k in 0..m {
                    let s = std::mem::replace(&mut skala, 1.0);
                    dazu(zwei([s * a2, s * d(k) * a * a2, s * a2 * a2], [a2, d(k) * a], 0));
                }
                if n % 2 == 1 {
                    dazu(eins([skala * a, skala * a2], a, 0));
                }
            }
            // (M) Flache Kippe: sechs Paare aus Nullstelle und Pol bei festen Frequenzen im
            // Abstand von 2,5 Oktaven, je zwei in einem Teilfilter; die Bandfrequenz verschiebt
            // nur den Pegel, sodass die Kurve dort die 0-dB-Linie einer Geraden mit G/5 dB je
            // Oktave trifft.
            Art::FlachKippe => {
                let f0 = if self.frequenz.is_finite() { self.frequenz.clamp(0.1, 1.0e6) } else { 1000.0 };
                let r = 10f64.powf(gain / 80.0);
                let paar = |i: usize| {
                    let c = FLACH_ERSTE_HZ * 2f64.powf(FLACH_ABSTAND_OKT * i as f64) / f0;
                    (c / r, c * r)
                };
                let pegel = 10f64.powf(gain * (1.5 - 0.2 * (f0 / FLACH_MITTE_HZ).log2()) / 20.0);
                for i in 0..3 {
                    let ((z0, p0), (z1, p1)) = (paar(2 * i), paar(2 * i + 1));
                    let k = if i == 0 { pegel } else { 1.0 };
                    dazu(zwei([k * z0 * z1, k * (z0 + z1), k], [p0 * p1, p0 + p1], 0));
                }
            }
            // (M) Allpass der Ordnung N: Pole nach Butterworth, Q auf dem schärfsten Teilfilter.
            Art::Allpass => {
                for k in 0..m {
                    dazu(Analog { ordnung: 2, zaehler: [1.0, -d(k), 1.0], nenner: [1.0, d(k)], nullen_dc: 0, kerbe: false, allpass: true, bilinear: false });
                }
                if n % 2 == 1 {
                    dazu(Analog { ordnung: 1, zaehler: [-1.0, 1.0, 0.0], nenner: [1.0, 0.0], nullen_dc: 0, kerbe: false, allpass: true, bilinear: false });
                }
            }
            Art::Tiefpass if self.ist_steilwand() => {
                for (wp, qp, wz) in STEILWAND {
                    dazu(Analog { bilinear: true, ..kerbe([wp * wp, 0.0, wp * wp / (wz * wz)], [wp * wp, wp / qp]) });
                }
            }
            Art::Hochpass if self.ist_steilwand() => {
                for (wp, qp, wz) in STEILWAND {
                    dazu(Analog { bilinear: true, ..kerbe([1.0 / (wz * wz), 0.0, 1.0], [1.0 / (wp * wp), 1.0 / (qp * wp)]) });
                }
            }
            Art::Tiefpass => {
                for k in 0..m {
                    dazu(zwei([1.0, 0.0, 0.0], [1.0, d(k)], 0));
                }
                if n % 2 == 1 {
                    dazu(eins([1.0, 0.0], 1.0, 0));
                }
            }
            Art::Hochpass => {
                for k in 0..m {
                    dazu(zwei([0.0, 0.0, 1.0], [1.0, d(k)], 2));
                }
                if n % 2 == 1 {
                    dazu(eins([0.0, 1.0], 1.0, 1));
                }
            }
            Art::TiefenShelf => {
                let a = 10f64.powf(gain / 20.0).powf(1.0 / (2 * n) as f64);
                for k in 0..m {
                    dazu(zwei([a * a, d(k) * a, 1.0], [1.0 / (a * a), d(k) / a], 0));
                }
                if n % 2 == 1 {
                    dazu(eins([a, 1.0], 1.0 / a, 0));
                }
            }
            Art::HoehenShelf => {
                let a = 10f64.powf(gain / 20.0).powf(1.0 / (2 * n) as f64);
                let a2 = a * a;
                for k in 0..m {
                    dazu(zwei([a2, d(k) * a * a2, a2 * a2], [a2, d(k) * a], 0));
                }
                if n % 2 == 1 {
                    dazu(eins([a, a2], a, 0));
                }
            }
        }
        (z, umgekehrt)
    }

    /// Das analoge Vorbild: komplexe Antwort bei `f` Hz (dieselbe Formel wie `eq::soll`).
    pub fn soll(&self, f: f64) -> Komplex {
        let mut teile = [Analog::EINS; MAX_TEILE];
        let (n, umgekehrt) = self.analog(false, &mut teile);
        let u = f / self.frequenz.max(1e-3);
        let h = teile[..n].iter().fold(Komplex::EINS, |h, a| h.mal(a.antwort(u)));
        if umgekehrt { Komplex::EINS.durch(h) } else { h }
    }
}

// ---------------------------------------------------------------------------
// Entwurf
// ---------------------------------------------------------------------------

/// Ein analoges Teilfilter als digitale Abschnitte: Hauptabschnitt und, wo nötig, Korrektur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Teil {
    pub haupt: Koeffizienten,
    pub korrektur: Option<Koeffizienten>,
}

impl Teil {
    pub const DURCHLASS: Teil = Teil { haupt: Koeffizienten::DURCHLASS, korrektur: None };

    pub fn antwort_w(&self, w: f64) -> Komplex {
        let h = self.haupt.antwort_w(w);
        match &self.korrektur {
            Some(k) => h.mal(k.antwort_w(w)),
            None => h,
        }
    }
}

/// Koeffizienten einer ganzen Kaskade (ein Filter beliebiger Art und Ordnung).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Satz {
    pub teile: [Teil; MAX_TEILE],
    /// belegte Teile; 0 = Durchlass
    pub n: usize,
}

impl Default for Satz {
    fn default() -> Self {
        Satz::DURCHLASS
    }
}

impl Satz {
    pub const DURCHLASS: Satz = Satz { teile: [Teil::DURCHLASS; MAX_TEILE], n: 0 };

    pub fn teile(&self) -> &[Teil] {
        &self.teile[..self.n]
    }

    /// Zahl der digitalen Abschnitte zweiter Ordnung (Haupt- und Korrekturabschnitte).
    pub fn abschnitte(&self) -> usize {
        self.teile().iter().map(|t| 1 + t.korrektur.is_some() as usize).sum()
    }

    /// Komplexe Antwort der Kaskade bei der Kreisfrequenz `w` (Radiant je Sample).
    pub fn antwort_w(&self, w: f64) -> Komplex {
        self.teile().iter().fold(Komplex::EINS, |h, t| h.mal(t.antwort_w(w)))
    }

    /// Komplexe Antwort der Kaskade bei `f` Hz.
    pub fn antwort(&self, f: f64, abtastrate: f64) -> Komplex {
        self.antwort_w(2.0 * PI * f / abtastrate)
    }

    pub fn gueltig(&self) -> bool {
        self.teile().iter().all(|t| t.haupt.stabil() && t.korrektur.is_none_or(|k| k.gueltig()))
    }
}

/// Entwirft Filter für eine Abtastrate. Anlegen außerhalb des Audio-Threads; die Entwürfe
/// selbst reservieren nichts.
#[derive(Clone, Debug)]
pub struct Entwerfer {
    abtastrate: f64,
    /// obere Grenze des Abgleichs, Radiant je Sample
    wm: f64,
    /// feste Stützstellen: Kreisfrequenz und tan²(ω/2)
    raster: [(f64, f64); RASTER],
    /// Korrekturabschnitt: Nenner `(1 + γ0·t)(1 + γ1·t)` in `t = tan²(ω/2)`
    gamma: [f64; 2],
    korr_g: f64,
    korr_k: f64,
    mit_korrektur: bool,
}

impl Entwerfer {
    pub fn neu(abtastrate: f64) -> Entwerfer {
        let wm = (2.0 * PI * ABGLEICH_BIS_HZ / abtastrate).min(ABGLEICH_BIS_NYQUIST * PI);
        let mut raster = [(0.0, 0.0); RASTER];
        for (i, p) in raster.iter_mut().enumerate() {
            let w = wm * (1.0 + 7.0 * i as f64 / (RASTER - 1) as f64) / 8.0;
            *p = (w, (0.5 * w).tan().powi(2));
        }
        let gamma = KORREKTUR_POLE.map(|d| ((1.0 - d) / (1.0 + d)).powi(2));
        let gg = (gamma[0] * gamma[1]).sqrt();
        Entwerfer {
            abtastrate,
            wm,
            raster,
            gamma,
            korr_g: (1.0 / gg).sqrt(),
            korr_k: (gamma[0].sqrt() + gamma[1].sqrt()) / gg.sqrt(),
            mit_korrektur: true,
        }
    }

    /// Wie [`Entwerfer::neu`], aber ohne Korrekturabschnitte: je Teilfilter genau ein Abschnitt
    /// (halbe Rechenzeit für Bänder nahe Nyquist, dort einige Zehntel dB Abweichung). Für
    /// Hilfsfilter wie den Detektor eines dynamischen Bands oder ein Sidechain-Filter.
    pub fn ohne_korrektur(abtastrate: f64) -> Entwerfer {
        Entwerfer { mit_korrektur: false, ..Entwerfer::neu(abtastrate) }
    }

    pub fn abtastrate(&self) -> f64 {
        self.abtastrate
    }

    /// Bis zu dieser Frequenz in Hz folgt der Betrag dem Vorbild.
    pub fn abgleich_bis(&self) -> f64 {
        self.wm * self.abtastrate / (2.0 * PI)
    }

    /// Filter entwerfen. Ohne Speicherreservierung.
    pub fn entwerfen(&self, v: &Vorgabe, satz: &mut Satz) {
        let mut teile = [Analog::EINS; MAX_TEILE];
        let (n, umgekehrt) = v.analog(false, &mut teile);
        if self.entwerfen_teile(v, &teile[..n], satz) && umgekehrt {
            let mut ok = true;
            for t in &mut satz.teile[..n] {
                match (t.haupt.umkehren(), t.korrektur.map(|k| k.umkehren())) {
                    (Some(h), None) => *t = Teil { haupt: h, korrektur: None },
                    (Some(h), Some(Some(k))) => *t = Teil { haupt: h, korrektur: Some(k) },
                    _ => ok = false,
                }
            }
            if !ok {
                // Der Kehrwert wäre nicht stabil (Nullstelle am Einheitskreis): die Absenkung
                // unmittelbar entwerfen.
                let (n, _) = v.analog(true, &mut teile);
                self.entwerfen_teile(v, &teile[..n], satz);
            }
        }
    }

    /// Bequem: Filter entwerfen und den Satz liefern.
    pub fn satz(&self, v: &Vorgabe) -> Satz {
        let mut s = Satz::DURCHLASS;
        self.entwerfen(v, &mut s);
        s
    }

    fn entwerfen_teile(&self, v: &Vorgabe, teile: &[Analog], satz: &mut Satz) -> bool {
        let n = teile.len();
        satz.n = n;
        if n == 0 {
            return false;
        }
        let f0 = if v.frequenz.is_finite() { v.frequenz.clamp(0.1, 1.0e6) } else { 1000.0 };
        let w0 = 2.0 * PI * f0 / self.abtastrate;
        // Sperrbereich: Stützstellen, an denen die ganze Kaskade unter −100 dB liegt, zählen
        // nicht (sonst bekäme ein Tiefpass bei 30 Hz Korrekturabschnitte für −150 dB).
        let boden = match v.art {
            Art::Tiefpass | Art::Hochpass if v.ist_steilwand() => 1e-12,
            Art::Tiefpass | Art::Hochpass => 10f64.powf(-10.0 / n as f64),
            Art::Bandpass => 1e-10,
            _ => 0.0,
        };
        for (a, t) in teile.iter().zip(&mut satz.teile) {
            *t = self.teil(a, w0, boden);
        }
        true
    }

    /// Ein analoges Teilfilter (mit `f0` als Kreisfrequenz `w0` in Radiant je Sample) entwerfen.
    /// Stützstellen, an denen das Betragsquadrat des Vorbilds unter `boden` liegt, zählen nicht.
    pub fn teil(&self, a: &Analog, w0: f64, boden: f64) -> Teil {
        let [b0, b1, b2] = a.zaehler;
        let m = a.ordnung.clamp(1, 2) as usize;
        if a.bilinear && m == 2 {
            // (M) Steilwand ohne Latenz wie das Vorbild: bilineare Transformation, an der
            // Bandfrequenz vorverzerrt (am Vorbild gemessen: die Flanke liegt bei 5 bis 18 kHz
            // genau dort, wo die bilineare Transformation bei 48 kHz sie hinlegt). In der Form
            // dieser Abschnitte ist das ohne Rechnung dasselbe Filter mit g = tan(ω0/2)·√a0.
            let a0 = a.nenner[0].max(1e-300);
            let t = (0.5 * w0.min(0.999 * PI)).tan();
            let kf = Koeffizienten { g: t * a0.sqrt(), k: a.nenner[1] / a0.sqrt(), cl: b0 / a0, cb: b1 / a0.sqrt(), ch: b2 };
            return if kf.gueltig() { Teil { haupt: kf, korrektur: None } } else { Teil::DURCHLASS };
        }
        if a.allpass {
            // Pole per Impulsinvarianz, Zähler gespiegelt: Betrag genau 1, die Phase folgt den
            // Polen. Erste Ordnung: Pol bei z = e^(−p), dazu ein Paar aus Pol und Nullstelle bei
            // z = 0, das sich aufhebt; H = (w − th)/(w + th) in w = j·tan(ω/2).
            let kf = if m == 2 {
                let a0 = a.nenner[0].max(1e-300);
                let (g, k) = pole_zweiter_ordnung(w0 * a0.sqrt(), a.nenner[1] / a0.sqrt());
                Koeffizienten::allpass(g, k)
            } else {
                let th = (0.5 * a.nenner[0] * w0).tanh().max(1e-300);
                let g = th.sqrt();
                Koeffizienten { g, k: (1.0 + th) / g, cl: -1.0, cb: (1.0 - th) / g, ch: 1.0 }
            };
            return if kf.stabil() { Teil { haupt: kf, korrektur: None } } else { Teil::DURCHLASS };
        }
        // --- Pole: Impulsinvarianz ---
        let (g, k, sx, wp, wz);
        if m == 2 {
            let a0 = a.nenner[0].max(1e-300);
            let wn = w0 * a0.sqrt();
            (g, k) = pole_zweiter_ordnung(wn, a.nenner[1] / a0.sqrt());
            sx = g * g;
            wp = wn;
            wz = if b0 > 0.0 && b2 > 0.0 { w0 * (b0 / b2).sqrt() } else { wn };
        } else {
            // Pol bei z = e^(−p) und ein zweiter bei z = 0 (mit Nullstelle dort): so läuft auch
            // die erste Ordnung in derselben Struktur.
            let p = a.nenner[0] * w0;
            let th = (0.5 * p).tanh().max(1e-300); // (1 − r)/(1 + r)
            sx = th * th;
            g = th.sqrt();
            k = (1.0 + th) / g;
            wp = p;
            wz = if b0 > 0.0 && b1 > 0.0 { w0 * b0 / b1 } else { p };
        }
        let nur_haupt = |x: [f64; 3]| Teil { haupt: haupt_koeffizienten(m, g, k, sx, x, true).unwrap_or(Koeffizienten { g, k, cl: 1.0, cb: k, ch: 1.0 }), korrektur: None };
        if !(g.is_finite() && k.is_finite() && g > 0.0 && k > 0.0) {
            return Teil::DURCHLASS;
        }
        // --- Stützstellen ---
        let zdc = (a.nullen_dc as usize).min(m);
        let mut t = [0.0; PUNKTE];
        let mut x = [0.0; PUNKTE];
        let mut ziel = [0.0; PUNKTE]; // Betragsquadrat des Vorbilds mal Hauptnenner
        let mut np = 0;
        let wc = (wp * wz).sqrt();
        // Kerbe: Nullstelle auf dem Einheitskreis bei f0·√(b0/b2), Gleichanteil wie das Vorbild
        let w_null = if b0 > 0.0 && b2 > 0.0 { w0 * (b0 / b2).sqrt() } else { w0 };
        let nenner = |x: f64| if m == 2 { (1.0 - x) * (1.0 - x) + k * k * x } else { 1.0 + x };
        for durchgang in 0..2 {
            np = 0;
            let mut dazu = |w: f64, tt: f64| {
                let tb = a.betrag2(w / w0);
                if tb.is_finite() && tb > 0.0 && (durchgang == 1 || tb > boden) {
                    t[np] = tt;
                    x[np] = tt / sx;
                    ziel[np] = tb * nenner(tt / sx);
                    np += 1;
                }
            };
            for f in [0.5, 0.8, 1.0, 1.25, 2.0] {
                let w = f * wc;
                if w <= self.wm && w > 0.0 && !(a.kerbe && (w - w_null).abs() < 1e-9 * w_null) {
                    dazu(w, (0.5 * w).tan().powi(2));
                }
            }
            for &(w, tt) in &self.raster {
                dazu(w, tt);
            }
            if np >= 3 {
                break;
            }
        }
        if np == 0 {
            return nur_haupt([1.0, if m == 2 { k * k - 2.0 } else { 1.0 }, if m == 2 { 1.0 } else { 0.0 }]);
        }
        let t0 = if zdc == 0 { a.betrag2(0.0) } else { 0.0 };
        let j0 = zdc.max(1);
        // --- Stufe A: nur der Hauptabschnitt ---
        let mut xa = [t0, 0.0, 0.0];
        let kerbe_xz = if a.kerbe && w_null < 0.98 * PI { Some((0.5 * w_null).tan().powi(2) / sx) } else { None };
        if let Some(xz) = kerbe_xz {
            xa = [t0, -2.0 * t0 / xz, t0 / (xz * xz)];
        } else {
            let nu = m + 1 - j0;
            let mut mm = [[0.0; 4]; 4];
            let mut y = [0.0; 4];
            for i in 0..np {
                let mut sp = [0.0; 4];
                for (u, s) in sp.iter_mut().enumerate().take(nu) {
                    *s = x[i].powi((j0 + u) as i32) / ziel[i];
                }
                normal_dazu(&mut mm, &mut y, &sp, 1.0 - t0 / ziel[i], nu);
            }
            if cholesky_loesen(&mut mm, &mut y, nu) {
                xa[j0..j0 + nu].copy_from_slice(&y[..nu]);
            } else if m == 2 && zdc == 0 {
                xa = [t0, k * k - 2.0, 1.0];
            }
        }
        let poly = |c: &[f64; 3], x: f64| c[0] + x * (c[1] + x * c[2]);
        let mut fehler: f64 = 0.0;
        for i in 0..np {
            fehler = fehler.max((poly(&xa, x[i]) / ziel[i] - 1.0).abs());
        }
        let stufe_a = nur_haupt(xa);
        let schwelle = 10f64.powf(KORREKTUR_AB_DB / 10.0) - 1.0;
        if !self.mit_korrektur || fehler <= schwelle || np < 5 {
            return stufe_a;
        }
        // --- Stufe B: Haupt- und Korrekturabschnitt mit gemeinsamem Zähler ---
        let [ga, gb] = self.gamma;
        let korr = |e1: f64, e2: f64| -> Option<Koeffizienten> {
            let gc2 = self.korr_g * self.korr_g;
            let cb2 = e1 + 2.0 * e2.max(0.0).sqrt();
            (e2 >= 0.0 && cb2 >= 0.0 && e1.is_finite() && e2.is_finite()).then(|| Koeffizienten { g: self.korr_g, k: self.korr_k, cl: 1.0, cb: (gc2 * cb2).sqrt(), ch: gc2 * e2.sqrt() })
        };
        let fertig = |xh: [f64; 3], e1: f64, e2: f64| -> Option<Teil> {
            let haupt = haupt_koeffizienten(m, g, k, sx, xh, false)?;
            let korrektur = korr(e1, e2)?;
            (haupt.gueltig() && korrektur.gueltig()).then_some(Teil { haupt, korrektur: Some(korrektur) })
        };
        if kerbe_xz.is_some() {
            // Hauptzähler steht fest (Nullstellen bei f0); nur der Korrekturzähler ist frei.
            let mut mm = [[0.0; 4]; 4];
            let mut y = [0.0; 4];
            for i in 0..np {
                let z = ziel[i] * (1.0 + ga * t[i]) * (1.0 + gb * t[i]) / poly(&xa, x[i]);
                normal_dazu(&mut mm, &mut y, &[t[i] / z, t[i] * t[i] / z, 0.0, 0.0], 1.0 - 1.0 / z, 2);
            }
            if !cholesky_loesen(&mut mm, &mut y, 2) {
                return stufe_a;
            }
            return fertig(xa, y[0], y[1]).unwrap_or(stufe_a);
        }
        let nu = m + 1 - j0 + 2;
        let mut mm = [[0.0; 4]; 4];
        let mut y = [0.0; 4];
        for i in 0..np {
            let z = ziel[i] * (1.0 + ga * t[i]) * (1.0 + gb * t[i]);
            let mut sp = [0.0; 4];
            for (u, s) in sp.iter_mut().enumerate().take(nu - 2) {
                *s = x[i].powi((j0 + u) as i32) / z;
            }
            let xm = x[i].powi(m as i32) / z;
            sp[nu - 2] = xm * t[i];
            sp[nu - 1] = xm * t[i] * t[i];
            normal_dazu(&mut mm, &mut y, &sp, 1.0 - t0 / z, nu);
        }
        if !cholesky_loesen(&mut mm, &mut y, nu) {
            return stufe_a;
        }
        // Zähler als Polynom in t (aufsteigend), ohne die Nullstellen bei 0 Hz
        let mut p = [0.0; 5];
        p[0] = t0;
        for u in 0..nu - 2 {
            p[j0 + u] = y[u] / sx.powi((j0 + u) as i32);
        }
        let sxm = sx.powi(m as i32);
        p[m + 1] = y[nu - 2] / sxm;
        p[m + 2] = y[nu - 1] / sxm;
        let grad = m + 2 - zdc;
        let q = &p[zdc..zdc + grad + 1];
        // Startwerte der Nullstellensuche: Nullstellen aus Stufe A und die Korrekturpole
        let Some((haupt_t, e1, e2)) = zerlegen(q, grad, [-1.0 / gb, -1.0 / ga], &xa, sx, zdc) else {
            return stufe_a;
        };
        let mut xh = [0.0; 3];
        for (i, c) in haupt_t.iter().enumerate().take(m + 1 - zdc) {
            xh[zdc + i] = c * sx.powi((zdc + i) as i32);
        }
        fertig(xh, e1, e2).unwrap_or(stufe_a)
    }
}

/// Pole von `s² + d·wn·s + wn²` (wn in Radiant je Sample) per Impulsinvarianz, als `g` und `k`.
fn pole_zweiter_ordnung(wn: f64, d: f64) -> (f64, f64) {
    let sigma = 0.5 * d * wn;
    let (d0, d1);
    if d < 2.0 {
        let theta = (wn * (1.0 - 0.25 * d * d).sqrt()).min(PI);
        let r = (-sigma).exp();
        let s2 = (0.5 * theta).sin().powi(2);
        let em = -(-sigma).exp_m1(); // 1 − r
        d0 = em * em + 4.0 * r * s2;
        d1 = (1.0 + r) * (1.0 + r) - 4.0 * r * s2;
    } else {
        let delta = wn * (0.25 * d * d - 1.0).sqrt();
        let (r1, r2) = ((-sigma + delta).exp(), (-sigma - delta).exp());
        d0 = (-(-sigma + delta).exp_m1()) * (-(-sigma - delta).exp_m1());
        d1 = (1.0 + r1) * (1.0 + r2);
    }
    let g = (d0 / d1).sqrt();
    (g, 2.0 * (-(-2.0 * sigma).exp_m1()) / (g * d1))
}

/// Hauptabschnitt aus dem Zähler `x[0] + x[1]·ξ + x[2]·ξ²` (in `ξ = tan²(ω/2)/sx`).
/// `nachsichtig`: unzulässige Werte auf 0 setzen statt aufzugeben.
fn haupt_koeffizienten(m: usize, g: f64, k: f64, sx: f64, x: [f64; 3], nachsichtig: bool) -> Option<Koeffizienten> {
    let pos = |v: f64| -> Option<f64> {
        if v >= 0.0 {
            Some(v)
        } else if nachsichtig || v > -1e-12 {
            Some(0.0)
        } else {
            None
        }
    };
    let kf = if m == 2 {
        let x0 = pos(x[0])?;
        let x2 = pos(x[2])?;
        let w = 2.0 * (x0 * x2).sqrt();
        let cb2 = x[1] + w;
        let cb2 = if cb2 >= 0.0 {
            cb2
        } else if nachsichtig || cb2 > -1e-9 * (x[1].abs() + w) {
            0.0
        } else {
            return None;
        };
        Koeffizienten { g, k, cl: x0.sqrt(), cb: cb2.sqrt(), ch: x2.sqrt() }
    } else {
        // (n0 + n1·t)·(1 + t): Nullstelle des Abschnitts erster Ordnung und eine bei z = 0
        let n0 = pos(x[0])?;
        let n1 = pos(x[1])? / sx;
        Koeffizienten { g, k, cl: n0.sqrt(), cb: g * (n0.sqrt() + n1.sqrt()), ch: g * g * n1.sqrt() }
    };
    kf.gueltig().then_some(kf)
}

/// Eine Zeile zu den Normalgleichungen `(AᵀA)·c = Aᵀb` addieren.
#[inline]
fn normal_dazu(mm: &mut [[f64; 4]; 4], y: &mut [f64; 4], zeile: &[f64; 4], b: f64, n: usize) {
    for i in 0..n {
        for j in 0..=i {
            mm[i][j] += zeile[i] * zeile[j];
        }
        y[i] += zeile[i] * b;
    }
}

/// Normalgleichungen (untere Dreiecksmatrix in `mm`) nach Cholesky lösen; Lösung in `y`.
fn cholesky_loesen(mm: &mut [[f64; 4]; 4], y: &mut [f64; 4], n: usize) -> bool {
    for i in 0..n {
        for j in 0..=i {
            let mut s = mm[i][j];
            for k in 0..j {
                s -= mm[i][k] * mm[j][k];
            }
            if i == j {
                if !(s > 1e-14 * mm[i][i].abs() && s.is_finite()) {
                    return false;
                }
                mm[i][i] = s.sqrt();
            } else {
                mm[i][j] = s / mm[j][j];
            }
        }
    }
    for i in 0..n {
        let mut s = y[i];
        for k in 0..i {
            s -= mm[i][k] * y[k];
        }
        y[i] = s / mm[i][i];
    }
    for i in (0..n).rev() {
        let mut s = y[i];
        for k in i + 1..n {
            s -= mm[k][i] * y[k];
        }
        y[i] = s / mm[i][i];
    }
    y[..n].iter().all(|v| v.is_finite())
}

#[derive(Clone, Copy)]
struct Z {
    re: f64,
    im: f64,
}

impl Z {
    #[inline]
    fn mal(self, o: Z) -> Z {
        Z { re: self.re * o.re - self.im * o.im, im: self.re * o.im + self.im * o.re }
    }
    #[inline]
    fn minus(self, o: Z) -> Z {
        Z { re: self.re - o.re, im: self.im - o.im }
    }
    #[inline]
    fn durch(self, o: Z) -> Z {
        let n = o.re * o.re + o.im * o.im;
        Z { re: (self.re * o.re + self.im * o.im) / n, im: (self.im * o.re - self.re * o.im) / n }
    }
    #[inline]
    fn betrag(self) -> f64 {
        self.re.hypot(self.im)
    }
}

/// Alle Nullstellen eines Polynoms vom Grad 3 oder 4 (aufsteigende Koeffizienten) nach
/// Durand-Kerner. `start`: Startwerte. Liefert `false`, wenn das Verfahren nicht einschwingt.
fn nullstellen(q: &[f64], grad: usize, z: &mut [Z; 4]) -> bool {
    let lead = q[grad];
    if !(lead.is_finite() && lead != 0.0) {
        return false;
    }
    let mut a = [0.0; 5];
    for i in 0..=grad {
        a[i] = q[i] / lead;
        if !a[i].is_finite() {
            return false;
        }
    }
    for _ in 0..60 {
        let mut aenderung: f64 = 0.0;
        for i in 0..grad {
            let zi = z[i];
            let mut p = Z { re: 1.0, im: 0.0 };
            for c in a[..grad].iter().rev() {
                p = p.mal(zi);
                p.re += c;
            }
            let mut d = Z { re: 1.0, im: 0.0 };
            for (j, zj) in z.iter().enumerate().take(grad) {
                if j != i {
                    d = d.mal(zi.minus(*zj));
                }
            }
            if d.re == 0.0 && d.im == 0.0 {
                // zwei gleiche Schätzwerte: etwas auseinanderschieben
                z[i] = Z { re: zi.re * 1.0001 + 1e-9, im: zi.im + 1e-6 * (1.0 + zi.betrag()) };
                aenderung = 1.0;
                continue;
            }
            let dz = p.durch(d);
            z[i] = zi.minus(dz);
            if !(z[i].re.is_finite() && z[i].im.is_finite()) {
                return false;
            }
            aenderung = aenderung.max(dz.betrag() / (z[i].betrag() + 1e-300));
        }
        if aenderung < 1e-13 {
            return true;
        }
    }
    false
}

/// Zähler `q` (Grad 2 bis 4 in `t`) in Hauptzähler und Korrekturzähler `1 + e1·t + e2·t²`
/// zerlegen. Liefert den Hauptzähler (aufsteigend, Grad `grad − 2`) und `(e1, e2)`.
///
/// Verteilung: Der Korrekturabschnitt bekommt die beiden reellen Nullstellen mit dem größten
/// Betrag (sie liegen nahe den Korrekturpolen), der Hauptabschnitt den Rest. Gibt es keine zwei
/// reellen, bekommt er das komplexe Paar mit dem größten Betrag. Reelle Nullstellen müssen
/// negativ sein (sonst hätte der Betrag im Durchlassbereich eine Nullstelle).
fn zerlegen(q: &[f64], grad: usize, korr_start: [f64; 2], xa: &[f64; 3], sx: f64, zdc: usize) -> Option<([f64; 3], f64, f64)> {
    if !(q[0].is_finite() && q[0] > 0.0) {
        return None;
    }
    if grad == 2 {
        return Some(([q[0], 0.0, 0.0], q[1] / q[0], q[2] / q[0]));
    }
    // Startwerte: Korrekturpole, dazu die Nullstellen des Hauptzählers aus Stufe A (in t)
    let mut z = [Z { re: 0.0, im: 0.0 }; 4];
    z[0] = Z { re: korr_start[0], im: 0.03 * korr_start[0] };
    z[1] = Z { re: korr_start[1], im: -0.05 * korr_start[1] };
    let rest = grad - 2;
    let h = [xa[zdc], if zdc < 2 { xa[zdc + 1] } else { 0.0 }, if zdc < 1 { xa[2] } else { 0.0 }];
    if rest == 1 {
        let r = if h[1] != 0.0 { -h[0] / h[1] * sx } else { -sx };
        z[2] = Z { re: if r.is_finite() && r != 0.0 { r } else { -sx }, im: 0.02 * sx };
    } else {
        // h0 + h1·ξ + h2·ξ² = 0
        let disc = h[1] * h[1] - 4.0 * h[2] * h[0];
        if h[2] != 0.0 && disc.is_finite() {
            let (re, im) = if disc < 0.0 { (-h[1] / (2.0 * h[2]), (-disc).sqrt() / (2.0 * h[2])) } else { (-h[1] / (2.0 * h[2]), disc.sqrt() / (2.0 * h[2])) };
            if disc < 0.0 {
                z[2] = Z { re: re * sx, im: im * sx };
                z[3] = Z { re: re * sx, im: -im * sx };
            } else {
                z[2] = Z { re: (re + im) * sx, im: 0.04 * sx };
                z[3] = Z { re: (re - im) * sx, im: -0.07 * sx };
            }
        } else {
            z[2] = Z { re: -0.9 * sx, im: 0.5 * sx };
            z[3] = Z { re: -1.1 * sx, im: -0.6 * sx };
        }
    }
    if !nullstellen(q, grad, &mut z) {
        // zweiter Versuch mit allgemeinen Startwerten
        let r = (q[0] / q[grad]).abs().powf(1.0 / grad as f64).max(1e-12);
        let mut s = Z { re: r, im: 0.0 };
        for zi in z.iter_mut().take(grad) {
            s = s.mal(Z { re: 0.4, im: 0.9 });
            *zi = s;
        }
        if !nullstellen(q, grad, &mut z) {
            return None;
        }
    }
    // reelle und komplexe Nullstellen trennen
    let mut reell = [0.0; 4];
    let mut nr = 0;
    let mut paare = [(0.0, 0.0); 2]; // (Realteil, Betragsquadrat)
    let mut nk = 0;
    for zi in z.iter().take(grad) {
        if zi.im.abs() <= 1e-7 * zi.betrag() {
            reell[nr] = zi.re;
            nr += 1;
        } else if zi.im > 0.0 {
            if nk == 2 {
                return None;
            }
            paare[nk] = (zi.re, zi.re * zi.re + zi.im * zi.im);
            nk += 1;
        }
    }
    if nr + 2 * nk != grad || reell[..nr].iter().any(|r| *r >= 0.0) {
        return None;
    }
    reell[..nr].sort_unstable_by(|a, b| a.abs().total_cmp(&b.abs()));
    if nk == 2 && paare[0].1 > paare[1].1 {
        paare.swap(0, 1);
    }
    let lead = q[grad];
    let (e1, e2, skala);
    if nr >= 2 {
        let (ra, rb) = (reell[nr - 2], reell[nr - 1]);
        nr -= 2;
        e2 = 1.0 / (ra * rb);
        e1 = -(ra + rb) * e2;
        skala = lead * ra * rb;
    } else {
        nk -= 1;
        let (re, b2) = paare[nk];
        e2 = 1.0 / b2;
        e1 = -2.0 * re * e2;
        skala = lead * b2;
    }
    // Hauptzähler aus den übrigen Nullstellen
    let mut haupt = [skala, 0.0, 0.0];
    let mut hg = 0;
    for r in &reell[..nr] {
        // mal (t − r)
        for i in (0..=hg).rev() {
            haupt[i + 1] += haupt[i];
            haupt[i] *= -r;
        }
        hg += 1;
    }
    for &(re, b2) in &paare[..nk] {
        if hg != 0 {
            return None;
        }
        haupt = [skala * b2, -2.0 * re * skala, skala];
        hg = 2;
    }
    (hg == rest && haupt.iter().all(|v| v.is_finite())).then_some((haupt, e1, e2))
}

// ---------------------------------------------------------------------------
// Rechnen
// ---------------------------------------------------------------------------

/// Zustände unter dieser Größe (−600 dBFS) setzt [`Abschnitt::ohne_winzig`] auf 0.
const WINZIG: f64 = 1e-30;

/// Laufende Koeffizienten eines Abschnitts: Pole (`g`, `k`) und Mischung (`m0·x + m1·v1 + m2·v2`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lauf {
    g: f64,
    k: f64,
    m0: f64,
    m1: f64,
    m2: f64,
}

impl Lauf {
    fn aus(c: &Koeffizienten) -> Lauf {
        Lauf { g: c.g, k: c.k, m0: c.ch, m1: c.cb - c.ch * c.k, m2: c.cl - c.ch }
    }

    /// Durchlass mit den Polen von `c`
    fn durchlass(g: f64, k: f64) -> Lauf {
        Lauf { g, k, m0: 1.0, m1: 0.0, m2: 0.0 }
    }
}

/// Ein Abschnitt zweiter Ordnung mit Zustand für zwei Kanäle (Mono nutzt den ersten).
/// Zustandsvariablenfilter mit Trapez-Integratoren, alles in `f64`.
#[derive(Clone, Debug)]
pub struct Abschnitt {
    jetzt: Lauf,
    ziel: Lauf,
    delta: Lauf,
    /// Samples, die die Koeffizienten noch gleiten
    rest: u32,
    a1: f64,
    a2: f64,
    a3: f64,
    ic1: [f64; 2],
    ic2: [f64; 2],
    aktiv: bool,
    /// nach dem Gleiten abschalten (Ziel ist Durchlass)
    aus_danach: bool,
}

impl Default for Abschnitt {
    fn default() -> Self {
        Abschnitt::neu()
    }
}

impl Abschnitt {
    /// Neuer, abgeschalteter Abschnitt (lässt das Signal unverändert durch und kostet nichts).
    pub fn neu() -> Abschnitt {
        let l = Lauf::durchlass(1.0, 2.0);
        let mut a = Abschnitt { jetzt: l, ziel: l, delta: l, rest: 0, a1: 0.0, a2: 0.0, a3: 0.0, ic1: [0.0; 2], ic2: [0.0; 2], aktiv: false, aus_danach: false };
        a.pole();
        a
    }

    #[inline]
    fn pole(&mut self) {
        let (g, k) = (self.jetzt.g, self.jetzt.k);
        self.a1 = 1.0 / (1.0 + g * (g + k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    /// Rechnet der Abschnitt (sonst ist er Durchlass)?
    pub fn aktiv(&self) -> bool {
        self.aktiv
    }

    /// Gleiten die Koeffizienten noch?
    pub fn gleitet(&self) -> bool {
        self.rest > 0
    }

    /// Koeffizienten sofort setzen. Der Zustand bleibt.
    pub fn setzen(&mut self, c: &Koeffizienten) {
        self.jetzt = Lauf::aus(c);
        self.ziel = self.jetzt;
        self.rest = 0;
        self.aktiv = true;
        self.aus_danach = false;
        self.pole();
    }

    /// Sofort abschalten und den Zustand löschen.
    pub fn aus(&mut self) {
        *self = Abschnitt::neu();
    }

    /// In `schritte` Samples linear zu den Koeffizienten `c` gleiten. War der Abschnitt
    /// abgeschaltet, beginnt er als Durchlass mit den Polen von `c`.
    pub fn ziel(&mut self, c: &Koeffizienten, schritte: u32) {
        if !self.aktiv {
            self.jetzt = Lauf::durchlass(c.g, c.k);
            self.ic1 = [0.0; 2];
            self.ic2 = [0.0; 2];
            self.aktiv = true;
            self.pole();
        }
        self.aus_danach = false;
        self.gleiten(Lauf::aus(c), schritte);
    }

    /// In `schritte` Samples zum Durchlass gleiten und dann abschalten.
    pub fn ziel_aus(&mut self, schritte: u32) {
        if !self.aktiv {
            return;
        }
        self.aus_danach = true;
        self.gleiten(Lauf::durchlass(self.jetzt.g, self.jetzt.k), schritte);
        if self.rest == 0 {
            self.aus();
        }
    }

    fn gleiten(&mut self, ziel: Lauf, schritte: u32) {
        self.ziel = ziel;
        if schritte == 0 || ziel == self.jetzt {
            self.jetzt = ziel;
            self.rest = 0;
            self.pole();
            return;
        }
        let n = schritte as f64;
        let j = &self.jetzt;
        self.delta = Lauf { g: (ziel.g - j.g) / n, k: (ziel.k - j.k) / n, m0: (ziel.m0 - j.m0) / n, m1: (ziel.m1 - j.m1) / n, m2: (ziel.m2 - j.m2) / n };
        self.rest = schritte;
    }

    /// Zustand löschen, Koeffizienten bleiben.
    pub fn zuruecksetzen(&mut self) {
        self.ic1 = [0.0; 2];
        self.ic2 = [0.0; 2];
    }

    /// Zustand so setzen, als hätte am Eingang schon immer der feste Wert `x` (je Kanal)
    /// angelegen; liefert, was der Abschnitt dabei ausgibt (Eingang des nächsten Abschnitts).
    /// Bei ruhenden Trapez-Integratoren ist der Bandpass-Zustand 0 und der Tiefpass-Zustand `x`.
    pub fn vorwaermen(&mut self, x: [f64; 2]) -> [f64; 2] {
        if !self.aktiv {
            return x;
        }
        self.ic1 = [0.0; 2];
        self.ic2 = x;
        let c = self.jetzt.m0 + self.jetzt.m2;
        [c * x[0], c * x[1]]
    }

    /// Zustände unter −600 dBFS auf 0 setzen. So klingt das Filter in endlicher Zeit auf genau 0
    /// aus und rechnet in der Stille nie mit denormalen Zahlen, auch wenn der Aufrufer FTZ/DAZ
    /// nicht gesetzt hat ([`crate::bausteine::denormal::Schutz`]). Gelegentlich aufrufen (die
    /// [`Kaskade`] tut es selbst bei jedem vierten Aufruf); in der Rechenschleife wäre es teuer.
    #[inline(never)]
    pub fn ohne_winzig(&mut self) {
        for v in self.ic1.iter_mut().chain(&mut self.ic2) {
            if v.abs() < WINZIG {
                *v = 0.0;
            }
        }
    }

    /// Alle Zustände auf 0 setzen, wenn alle gemeinsam unter `grenze` liegen (für zügiges
    /// Ausklingen in Stille ohne Verzerrung realer Kleinsignale).
    pub fn beruhigen(&mut self, grenze: f64) {
        if self.ic1.iter().chain(&self.ic2).all(|v| v.abs() < grenze) {
            self.ic1 = [0.0; 2];
            self.ic2 = [0.0; 2];
        }
    }

    fn rampe_fertig(&mut self) {
        self.jetzt = self.ziel;
        self.pole();
        if self.aus_danach {
            self.aus();
        }
    }

    /// Zwei Kanäle an Ort und Stelle rechnen (`l.len() == r.len()`).
    pub fn prozess_stereo(&mut self, l: &mut [f64], r: &mut [f64]) {
        if !self.aktiv {
            return;
        }
        let n = l.len().min(r.len());
        let (mut s1l, mut s2l, mut s1r, mut s2r) = (self.ic1[0], self.ic2[0], self.ic1[1], self.ic2[1]);
        let mut i = 0;
        if self.rest > 0 {
            let m = (self.rest as usize).min(n);
            let d = self.delta;
            let mut c = self.jetzt;
            while i < m {
                c.g += d.g;
                c.k += d.k;
                c.m0 += d.m0;
                c.m1 += d.m1;
                c.m2 += d.m2;
                let a1 = 1.0 / (1.0 + c.g * (c.g + c.k));
                let a2 = c.g * a1;
                let a3 = c.g * a2;
                let (xl, xr) = (l[i], r[i]);
                let (v3l, v3r) = (xl - s2l, xr - s2r);
                let (v1l, v1r) = (a1 * s1l + a2 * v3l, a1 * s1r + a2 * v3r);
                let (v2l, v2r) = (s2l + a2 * s1l + a3 * v3l, s2r + a2 * s1r + a3 * v3r);
                s1l = 2.0 * v1l - s1l;
                s1r = 2.0 * v1r - s1r;
                s2l = 2.0 * v2l - s2l;
                s2r = 2.0 * v2r - s2r;
                l[i] = c.m0 * xl + c.m1 * v1l + c.m2 * v2l;
                r[i] = c.m0 * xr + c.m1 * v1r + c.m2 * v2r;
                i += 1;
            }
            self.jetzt = c;
            self.rest -= m as u32;
            if self.rest == 0 {
                self.ic1 = [s1l, s1r];
                self.ic2 = [s2l, s2r];
                self.rampe_fertig();
                if !self.aktiv {
                    return;
                }
            }
        }
        let (a1, a2, a3) = (self.a1, self.a2, self.a3);
        let Lauf { m0, m1, m2, .. } = self.jetzt;
        while i < n {
            let (xl, xr) = (l[i], r[i]);
            let (v3l, v3r) = (xl - s2l, xr - s2r);
            let (v1l, v1r) = (a1 * s1l + a2 * v3l, a1 * s1r + a2 * v3r);
            let (v2l, v2r) = (s2l + a2 * s1l + a3 * v3l, s2r + a2 * s1r + a3 * v3r);
            s1l = 2.0 * v1l - s1l;
            s1r = 2.0 * v1r - s1r;
            s2l = 2.0 * v2l - s2l;
            s2r = 2.0 * v2r - s2r;
            l[i] = m0 * xl + m1 * v1l + m2 * v2l;
            r[i] = m0 * xr + m1 * v1r + m2 * v2r;
            i += 1;
        }
        self.ic1 = [s1l, s1r];
        self.ic2 = [s2l, s2r];
    }

    /// Einen Kanal an Ort und Stelle rechnen.
    pub fn prozess_mono(&mut self, x: &mut [f64]) {
        if !self.aktiv {
            return;
        }
        let n = x.len();
        let (mut s1, mut s2) = (self.ic1[0], self.ic2[0]);
        let mut i = 0;
        if self.rest > 0 {
            let m = (self.rest as usize).min(n);
            let d = self.delta;
            let mut c = self.jetzt;
            while i < m {
                c.g += d.g;
                c.k += d.k;
                c.m0 += d.m0;
                c.m1 += d.m1;
                c.m2 += d.m2;
                let a1 = 1.0 / (1.0 + c.g * (c.g + c.k));
                let a2 = c.g * a1;
                let a3 = c.g * a2;
                let v0 = x[i];
                let v3 = v0 - s2;
                let v1 = a1 * s1 + a2 * v3;
                let v2 = s2 + a2 * s1 + a3 * v3;
                s1 = 2.0 * v1 - s1;
                s2 = 2.0 * v2 - s2;
                x[i] = c.m0 * v0 + c.m1 * v1 + c.m2 * v2;
                i += 1;
            }
            self.jetzt = c;
            self.rest -= m as u32;
            if self.rest == 0 {
                self.ic1[0] = s1;
                self.ic2[0] = s2;
                self.rampe_fertig();
                if !self.aktiv {
                    return;
                }
            }
        }
        let (a1, a2, a3) = (self.a1, self.a2, self.a3);
        let Lauf { m0, m1, m2, .. } = self.jetzt;
        while i < n {
            let v0 = x[i];
            let v3 = v0 - s2;
            let v1 = a1 * s1 + a2 * v3;
            let v2 = s2 + a2 * s1 + a3 * v3;
            s1 = 2.0 * v1 - s1;
            s2 = 2.0 * v2 - s2;
            x[i] = m0 * v0 + m1 * v1 + m2 * v2;
            i += 1;
        }
        self.ic1[0] = s1;
        self.ic2[0] = s2;
    }
}

/// Eine Kaskade aus bis zu acht Teilfiltern (je Haupt- und Korrekturabschnitt): ein Filter
/// beliebiger Art bis zur Ordnung 16, mit Zustand für zwei Kanäle.
#[derive(Clone, Debug)]
pub struct Kaskade {
    haupt: [Abschnitt; MAX_TEILE],
    korrektur: [Abschnitt; MAX_TEILE],
    satz: Satz,
    /// zählt die Aufrufe (jeder vierte räumt winzige Zustände weg)
    aufrufe: u32,
}

impl Default for Kaskade {
    fn default() -> Self {
        Kaskade::neu()
    }
}

impl Kaskade {
    /// Neue Kaskade als Durchlass.
    pub fn neu() -> Kaskade {
        Kaskade { haupt: std::array::from_fn(|_| Abschnitt::neu()), korrektur: std::array::from_fn(|_| Abschnitt::neu()), satz: Satz::DURCHLASS, aufrufe: 0 }
    }

    /// Koeffizienten sofort setzen. Zustände bestehender Abschnitte bleiben.
    pub fn setzen(&mut self, satz: &Satz) {
        for i in 0..MAX_TEILE {
            if i < satz.n {
                self.haupt[i].setzen(&satz.teile[i].haupt);
                match &satz.teile[i].korrektur {
                    Some(k) => self.korrektur[i].setzen(k),
                    None => self.korrektur[i].aus(),
                }
            } else {
                self.haupt[i].aus();
                self.korrektur[i].aus();
            }
        }
        self.satz = *satz;
    }

    /// In `schritte` Samples zu den Koeffizienten `satz` gleiten. Abschnitte, die dazukommen,
    /// beginnen als Durchlass; Abschnitte, die wegfallen, gleiten zum Durchlass.
    pub fn ziel(&mut self, satz: &Satz, schritte: u32) {
        for i in 0..MAX_TEILE {
            if i < satz.n {
                self.haupt[i].ziel(&satz.teile[i].haupt, schritte);
                match &satz.teile[i].korrektur {
                    Some(k) => self.korrektur[i].ziel(k, schritte),
                    None => self.korrektur[i].ziel_aus(schritte),
                }
            } else {
                self.haupt[i].ziel_aus(schritte);
                self.korrektur[i].ziel_aus(schritte);
            }
        }
        self.satz = *satz;
    }

    /// Der Satz, zu dem die Kaskade gleitet oder auf dem sie steht.
    pub fn satz(&self) -> &Satz {
        &self.satz
    }

    /// Komplexe Antwort bei `f` Hz (des Ziel-Satzes).
    pub fn antwort(&self, f: f64, abtastrate: f64) -> Komplex {
        self.satz.antwort(f, abtastrate)
    }

    /// Rechnet gar kein Abschnitt (Durchlass ohne Kosten)?
    pub fn ruht(&self) -> bool {
        !self.haupt.iter().chain(&self.korrektur).any(|a| a.aktiv)
    }

    /// Gleitet noch ein Abschnitt?
    pub fn gleitet(&self) -> bool {
        self.haupt.iter().chain(&self.korrektur).any(|a| a.rest > 0)
    }

    /// Zahl der Abschnitte, die gerade rechnen.
    pub fn abschnitte(&self) -> usize {
        self.haupt.iter().chain(&self.korrektur).filter(|a| a.aktiv).count()
    }

    /// Zustände löschen, Koeffizienten bleiben.
    pub fn zuruecksetzen(&mut self) {
        for a in self.haupt.iter_mut().chain(&mut self.korrektur) {
            a.zuruecksetzen();
        }
    }

    /// Winzige Ausklang-Reste in allen Abschnitten unter `grenze` auf 0 setzen.
    pub fn beruhigen(&mut self, grenze: f64) {
        for a in self.haupt.iter_mut().chain(&mut self.korrektur) {
            a.beruhigen(grenze);
        }
    }

    /// Alle Zustände so setzen, als hätte am Eingang schon immer der feste Wert `x` (links,
    /// rechts; Mono nutzt den ersten) angelegen: Ein Filter, das mitten im Signal beginnt, sieht
    /// dann keinen Einschaltsprung von 0 auf `x`.
    pub fn vorwaermen(&mut self, x: [f64; 2]) {
        let mut x = x;
        for (h, k) in self.haupt.iter_mut().zip(&mut self.korrektur) {
            x = h.vorwaermen(x);
            x = k.vorwaermen(x);
        }
    }

    /// Zwei Kanäle an Ort und Stelle rechnen.
    pub fn prozess_stereo(&mut self, l: &mut [f64], r: &mut [f64]) {
        for (h, k) in self.haupt.iter_mut().zip(&mut self.korrektur) {
            h.prozess_stereo(l, r);
            k.prozess_stereo(l, r);
        }
        self.aufraeumen();
    }

    /// Einen Kanal an Ort und Stelle rechnen.
    pub fn prozess_mono(&mut self, x: &mut [f64]) {
        for (h, k) in self.haupt.iter_mut().zip(&mut self.korrektur) {
            h.prozess_mono(x);
            k.prozess_mono(x);
        }
        self.aufraeumen();
    }

    /// Bei jedem vierten Aufruf: Zustände unter −600 dBFS auf 0 (siehe [`Abschnitt::ohne_winzig`]).
    #[inline]
    fn aufraeumen(&mut self) {
        self.aufrufe = self.aufrufe.wrapping_add(1);
        if self.aufrufe & 3 == 0 {
            for a in self.haupt.iter_mut().chain(&mut self.korrektur) {
                if a.aktiv {
                    a.ohne_winzig();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vorwaermen_setzt_den_eingeschwungenen_zustand_fuer_einen_festen_wert() {
        // Nach `vorwaermen(x)` liefert das Filter für den festen Eingang x sofort seinen
        // Endwert (Gleichanteil mal x), ohne Einschwingen.
        let e = Entwerfer::neu(48_000.0);
        for v in [Vorgabe::hochpass(40.0, 8), Vorgabe::tiefpass(1000.0, 4), Vorgabe::glocke(200.0, 9.0, 2.0), Vorgabe::neu(Art::TiefenShelf, 300.0, -6.0, Q0, 3)] {
            let satz = e.satz(&v);
            let gleich = satz.antwort(0.0, 48_000.0).re;
            let mut k = Kaskade::neu();
            k.setzen(&satz);
            k.vorwaermen([0.5, -0.25]);
            let (mut l, mut r) = ([0.5; 64], [-0.25; 64]);
            k.prozess_stereo(&mut l, &mut r);
            for i in 0..64 {
                assert!((l[i] - 0.5 * gleich).abs() < 1e-9 && (r[i] + 0.25 * gleich).abs() < 1e-9, "{v:?} Sample {i}: {} {} statt {}", l[i], r[i], 0.5 * gleich);
            }
        }
    }

    fn db(k: Komplex) -> f64 {
        k.db()
    }

    /// Größte Abweichung in dB zwischen Entwurf und Vorbild von 10 Hz bis `bis` Hz, wo das
    /// Vorbild über `boden_db` liegt.
    fn abweichung(e: &Entwerfer, v: &Vorgabe, bis: f64, boden_db: f64) -> f64 {
        let s = e.satz(v);
        assert!(s.gueltig(), "{v:?}: {s:?}");
        let mut max: f64 = 0.0;
        for i in 0..600 {
            let f = 10.0 * (bis / 10.0f64).powf(i as f64 / 599.0);
            let soll = db(v.soll(f));
            if soll > boden_db {
                max = max.max((db(s.antwort(f, e.abtastrate())) - soll).abs());
            }
        }
        max
    }

    #[test]
    fn glocke_und_shelf_treffen_das_vorbild_bis_20_khz() {
        for fs in [44_100.0, 48_000.0, 96_000.0] {
            let e = Entwerfer::neu(fs);
            for f0 in [30.0, 100.0, 1000.0, 5000.0, 10_000.0, 16_000.0, 20_000.0] {
                for gain in [-12.0, -6.0, 3.0, 6.0, 12.0] {
                    for q in [0.71, 1.0, 2.0, 4.0] {
                        let a = abweichung(&e, &Vorgabe::glocke(f0, gain, q), 20_000.0, -200.0);
                        assert!(a < 0.02, "Glocke {fs} {f0} {gain} {q}: {a}");
                    }
                    for art in [Art::TiefenShelf, Art::HoehenShelf] {
                        for (q, ordnung) in [(Q0, 2), (1.0, 2), (Q0, 1), (Q0, 4)] {
                            let a = abweichung(&e, &Vorgabe::neu(art, f0, gain, q, ordnung), 20_000.0, -200.0);
                            assert!(a < 0.05, "{art:?} {fs} {f0} {gain} {q} {ordnung}: {a}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn paesse_kerbe_bandpass_kippe_treffen_das_vorbild() {
        for fs in [44_100.0, 48_000.0, 96_000.0] {
            let e = Entwerfer::neu(fs);
            for f0 in [30.0, 1000.0, 10_000.0, 16_000.0] {
                for ordnung in [1, 2, 3, 4, 6, 8, 12, 16] {
                    for q in [Q0, 1.5] {
                        let a = abweichung(&e, &Vorgabe::neu(Art::Tiefpass, f0, 0.0, q, ordnung), 20_000.0, -100.0);
                        assert!(a < 0.3, "Tiefpass {fs} {f0} {ordnung} {q}: {a}");
                        let a = abweichung(&e, &Vorgabe::neu(Art::Hochpass, f0, 0.0, q, ordnung), 20_000.0, -100.0);
                        assert!(a < 0.3, "Hochpass {fs} {f0} {ordnung} {q}: {a}");
                    }
                }
                for q in [0.5, 1.0, 4.0] {
                    let a = abweichung(&e, &Vorgabe::bandpass(f0, q), 20_000.0, -100.0);
                    assert!(a < 0.05, "Bandpass {fs} {f0} {q}: {a}");
                }
                for gain in [-6.0, 3.0, 12.0] {
                    let a = abweichung(&e, &Vorgabe::neu(Art::Kippe, f0, gain, 1.0, 1), 20_000.0, -100.0);
                    assert!(a < 0.05, "Kippe {fs} {f0} {gain}: {a}");
                }
                // Kerbe: Nullstelle genau bei f0, abseits wie das Vorbild
                let v = Vorgabe::neu(Art::Kerbe, f0, 0.0, 2.0, 2);
                let s = e.satz(&v);
                assert!(db(s.antwort(f0, fs)) < -200.0, "Kerbe {fs} {f0}: {}", db(s.antwort(f0, fs)));
                for f in [f0 * 0.25, f0 * 0.5, f0 * 0.8, f0 * 1.2] {
                    let d = (s.antwort(f, fs).betrag() - v.soll(f).betrag()).abs();
                    assert!(d < 0.005, "Kerbe {fs} {f0} bei {f}: {d}");
                }
            }
        }
    }

    #[test]
    fn korrektur_nur_wo_noetig_und_absenkung_ist_kehrwert() {
        let e = Entwerfer::neu(48_000.0);
        // tiefes Band: ein Abschnitt; hohes Band: zwei
        assert_eq!(e.satz(&Vorgabe::glocke(100.0, 6.0, 1.0)).abschnitte(), 1);
        assert_eq!(e.satz(&Vorgabe::glocke(8000.0, 6.0, 1.0)).abschnitte(), 2);
        assert_eq!(e.satz(&Vorgabe::tiefpass(40.0, 16)).abschnitte(), 8);
        assert_eq!(Entwerfer::ohne_korrektur(48_000.0).satz(&Vorgabe::glocke(8000.0, 6.0, 1.0)).abschnitte(), 1);
        // Gain 0: Durchlass ohne Abschnitte
        assert_eq!(e.satz(&Vorgabe::glocke(1000.0, 0.0, 1.0)).n, 0);
        assert_eq!(e.satz(&Vorgabe::neu(Art::HoehenShelf, 1000.0, 0.0, 1.0, 4)).n, 0);
        // Anhebung mal Absenkung ist 1, bei jeder Frequenz
        for (art, ordnung) in [(Art::Glocke, 2), (Art::TiefenShelf, 2), (Art::HoehenShelf, 3), (Art::Kippe, 1), (Art::HoehenShelf, 8)] {
            for f0 in [80.0, 3000.0, 15_000.0] {
                let auf = e.satz(&Vorgabe::neu(art, f0, 9.0, 1.3, ordnung));
                let ab = e.satz(&Vorgabe::neu(art, f0, -9.0, 1.3, ordnung));
                for f in [20.0, 500.0, 2900.0, 3100.0, 14_000.0, 23_000.0] {
                    let p = auf.antwort(f, 48_000.0).mal(ab.antwort(f, 48_000.0));
                    assert!((p.re - 1.0).abs() < 1e-9 && p.im.abs() < 1e-9, "{art:?} {f0} bei {f}: {p:?}");
                }
            }
        }
    }

    #[test]
    fn jeder_entwurf_im_parameterfeld_ist_stabil() {
        // deterministische Zufallsfolge über das ganze Parameterfeld des EQ
        let mut zustand = 0x2545F4914F6CDD1Du64;
        let mut zufall = || {
            zustand ^= zustand << 13;
            zustand ^= zustand >> 7;
            zustand ^= zustand << 17;
            (zustand >> 11) as f64 / (1u64 << 53) as f64
        };
        let arten = [
            Art::Glocke,
            Art::TiefenShelf,
            Art::HoehenShelf,
            Art::Hochpass,
            Art::Tiefpass,
            Art::Kerbe,
            Art::Bandpass,
            Art::Kippe,
            Art::KippShelf,
            Art::FlachKippe,
            Art::Allpass,
        ];
        for fs in [44_100.0, 48_000.0, 88_200.0, 96_000.0, 192_000.0] {
            let e = Entwerfer::neu(fs);
            for _ in 0..9000 {
                let v = Vorgabe {
                    art: arten[(zufall() * 11.0) as usize % 11],
                    frequenz: 10.0 * 3000f64.powf(zufall()),
                    gain_db: 120.0 * zufall() - 60.0,
                    q: 0.025 * 1600f64.powf(zufall()),
                    ordnung: [1, 2, 3, 4, 6, 8, 12, 16][(zufall() * 8.0) as usize % 8],
                    steilwand: zufall() < 0.2,
                    alt: zufall() < 0.3,
                };
                let s = e.satz(&v);
                assert!(s.gueltig(), "{fs} {v:?}: {s:?}");
                for t in s.teile() {
                    // Pole deutlich im Einheitskreis: a2 < 1
                    let (_, a) = t.haupt.biquad();
                    assert!(a[2] < 1.0 && a[2].abs() <= 1.0 && a[1].abs() < 1.0 + a[2], "{fs} {v:?}: {a:?}");
                }
                assert!(db(s.antwort(1000.0, fs)).is_finite());
            }
        }
    }

    #[test]
    fn neue_formen_im_aktuellen_rechenstand() {
        let fs = 48_000.0;
        let e = Entwerfer::neu(fs);
        // alter Stand: Glocke bleibt zweiter Ordnung, was auch immer als Ordnung dasteht
        assert_eq!(e.satz(&Vorgabe::neu(Art::Glocke, 300.0, 6.0, 1.0, 8)).n, 1);
        assert_eq!(Vorgabe::neu(Art::Glocke, 300.0, 6.0, 1.0, 8).soll(250.0), Vorgabe::glocke(300.0, 6.0, 1.0).soll(250.0));
        // aktueller Stand: Ordnung 8 = 48 dB/Okt = vier Teilfilter; Spitze genau der Gain
        let v = Vorgabe::form(Art::Glocke, 300.0, 6.0, 1.0, 8, false);
        assert_eq!((v.ordnung(), e.satz(&v).n), (8, 4));
        assert!((db(v.soll(300.0)) - 6.0).abs() < 1e-9);
        // Glocke, Kerbe, Bandpass: gerade Ordnungen, dazu 3 (18 dB/Okt) und beim Bandpass 1 (6 dB/Okt)
        assert_eq!(Vorgabe::form(Art::Kerbe, 300.0, 0.0, 1.0, 5, false).ordnung(), 4);
        assert_eq!([Art::Glocke, Art::Kerbe, Art::Bandpass].map(|a| Vorgabe::form(a, 300.0, 6.0, 1.0, 3, false).ordnung()), [3, 3, 3]);
        assert_eq!([Art::Glocke, Art::Kerbe, Art::Bandpass].map(|a| Vorgabe::form(a, 300.0, 6.0, 1.0, 1, false).ordnung()), [2, 2, 1]);
        // 18 dB/Okt: Spitze der Glocke genau der Gain, Kerbe mit Nullstelle bei f0, Bandpass mit 0 dB
        for g in [-30.0, -6.0, 3.0, 12.0, 30.0, 45.0] {
            let v = Vorgabe::form(Art::Glocke, 300.0, g, 1.0, 3, false);
            assert!((db(v.soll(300.0)) - g).abs() < 1e-9 && db(v.soll(0.003)).abs() < 0.01 && e.satz(&v).n == 2, "{g}");
        }
        assert!(db(e.satz(&Vorgabe::form(Art::Kerbe, 1000.0, 0.0, 1.0, 3, false)).antwort(1000.0, fs)) < -300.0);
        assert!(db(Vorgabe::form(Art::Bandpass, 1000.0, 0.0, 2.0, 3, false).soll(1000.0)).abs() < 1e-9);
        // Bandpass 6 dB/Okt: 0 dB bei f0, eine Dekade daneben rund halb so viel Dämpfung (in dB) wie mit 12 dB/Okt
        let (b6, b12) = (Vorgabe::form(Art::Bandpass, 1000.0, 0.0, 1.0, 1, false), Vorgabe::form(Art::Bandpass, 1000.0, 0.0, 1.0, 2, false));
        assert!(db(b6.soll(1000.0)).abs() < 1e-9 && e.satz(&b6).n == 6);
        let anteil = db(b6.soll(100.0)) / db(b12.soll(100.0));
        assert!((0.45..0.7).contains(&anteil), "{} {}", db(b6.soll(100.0)), db(b12.soll(100.0)));
        // Kerbe höherer Ordnung: Nullstelle genau bei f0, in jedem Teilfilter
        let s = e.satz(&Vorgabe::form(Art::Kerbe, 1000.0, 0.0, 1.0, 8, false));
        assert_eq!(s.n, 4);
        assert!(db(s.antwort(1000.0, fs)) < -400.0);
        // Bandpass höherer Ordnung: Spitze 0 dB
        let v = Vorgabe::form(Art::Bandpass, 2000.0, 0.0, 2.0, 12, false);
        assert!(db(v.soll(2000.0)).abs() < 1e-9 && abweichung(&e, &v, 20_000.0, -100.0) < 0.05);
        // Kipp-Shelf mit 6 dB/Okt ist die alte Kippe
        for f in [30.0, 700.0, 5000.0] {
            let (a, b) = (Vorgabe::form(Art::KippShelf, 700.0, 5.0, 1.0, 1, false).soll(f), Vorgabe::neu(Art::Kippe, 700.0, 5.0, 1.0, 1).soll(f));
            assert!((a.re - b.re).abs() < 1e-12 && (a.im - b.im).abs() < 1e-12);
        }
        // Kipp-Shelf: unten −G, oben +G, bei f0 0 dB; Absenkung ist der Kehrwert
        for ordnung in [1, 2, 3, 4, 8, 16] {
            let v = Vorgabe::form(Art::KippShelf, 1000.0, 6.0, Q0, ordnung, false);
            assert!((db(v.soll(1.0)) + 6.0).abs() < 0.01 && (db(v.soll(1.0e6)) - 6.0).abs() < 0.01 && db(v.soll(1000.0)).abs() < 1e-9, "{ordnung}");
            let p = e.satz(&v).antwort(700.0, fs).mal(e.satz(&Vorgabe::form(Art::KippShelf, 1000.0, -6.0, Q0, ordnung, false)).antwort(700.0, fs));
            assert!((p.re - 1.0).abs() < 1e-9 && p.im.abs() < 1e-9);
        }
        // flache Kippe: G/5 dB je Oktave, über fünf Oktaven also G; die Frequenz verschiebt nur den Pegel
        let v = Vorgabe::form(Art::FlachKippe, 1000.0, 6.0, 1.0, 2, false);
        assert!((db(v.soll(5657.0)) - db(v.soll(176.8)) - 6.0).abs() < 0.1);
        assert!(db(v.soll(1000.0)).abs() < 0.05);
        let w = Vorgabe::form(Art::FlachKippe, 250.0, 6.0, 1.0, 2, false);
        for f in [40.0, 900.0, 12_000.0] {
            assert!((db(w.soll(f)) - db(v.soll(f)) - 2.4).abs() < 1e-9, "zwei Oktaven tiefer: 2,4 dB mehr");
        }
        assert!(abweichung(&e, &v, 20_000.0, -100.0) < 0.01 && abweichung(&e, &Vorgabe::form(Art::FlachKippe, 8000.0, -18.0, 1.0, 2, false), 20_000.0, -100.0) < 0.02);
        // Allpass: Betrag genau 1 bei jeder Ordnung, nicht minimalphasig, stabil
        for ordnung in [1, 2, 3, 4, 8, 16] {
            let s = e.satz(&Vorgabe::form(Art::Allpass, 1500.0, 0.0, 1.3, ordnung, false));
            assert!(s.gueltig() && s.n == ordnung.div_ceil(2));
            for f in [10.0, 1400.0, 1500.0, 9000.0, 23_000.0] {
                assert!((s.antwort(f, fs).betrag() - 1.0).abs() < 1e-12, "{ordnung} bei {f}");
            }
            // Gleichanteil: (−1)^Ordnung wie beim Vorbild
            assert!((s.antwort(0.0, fs).re - if ordnung % 2 == 1 { -1.0 } else { 1.0 }).abs() < 1e-9);
        }
        // Q wirkt im aktuellen Stand nur auf das schärfste Teilfilter: an der Eckfrequenz derselbe
        // Pegel wie im alten, daneben eine andere Kurve
        let (alt, neu) = (Vorgabe::neu(Art::Tiefpass, 1000.0, 0.0, 2.0, 8), Vorgabe::form(Art::Tiefpass, 1000.0, 0.0, 2.0, 8, false));
        assert!((db(alt.soll(1000.0)) - db(neu.soll(1000.0))).abs() < 1e-9);
        assert!((db(alt.soll(800.0)) - db(neu.soll(800.0))).abs() > 0.5);
        // Steilwand: sechs Teilfilter, Sperrbereich −90 dB, Hochpass ist das Spiegelbild
        let tp = Vorgabe::form(Art::Tiefpass, 1000.0, 0.0, Q0, 2, true);
        let hp = Vorgabe::form(Art::Hochpass, 1000.0, 0.0, Q0, 2, true);
        assert_eq!(e.satz(&tp).n, 6);
        assert!(db(tp.soll(10.0)).abs() < 1e-3 && db(tp.soll(950.0)).abs() < 0.03, "{} {}", db(tp.soll(10.0)), db(tp.soll(950.0)));
        for f in [1160.0, 1500.0, 4000.0, 15_000.0] {
            assert!(db(tp.soll(f)) < -89.9, "{f}: {}", db(tp.soll(f)));
            assert!((db(hp.soll(1.0e6 / f)) - db(tp.soll(f))).abs() < 1e-6);
        }
        // im alten Stand gibt es keine Steilwand
        assert_eq!(Vorgabe { alt: true, ..tp }.ordnung(), 2);
    }

    #[test]
    fn biquad_und_antwort_passen_zusammen() {
        let e = Entwerfer::neu(44_100.0);
        let s = e.satz(&Vorgabe::glocke(12_000.0, 8.0, 2.0));
        for t in s.teile() {
            for c in [Some(t.haupt), t.korrektur].into_iter().flatten() {
                let (b, a) = c.biquad();
                for f in [100.0, 5000.0, 12_000.0, 21_000.0] {
                    let w = 2.0 * PI * f / 44_100.0;
                    let z1 = Komplex::neu(w.cos(), -w.sin());
                    let z2 = z1.mal(z1);
                    let h = Komplex::neu(b[0], 0.0)
                        .plus(Komplex::neu(b[1], 0.0).mal(z1))
                        .plus(Komplex::neu(b[2], 0.0).mal(z2))
                        .durch(Komplex::neu(a[0], 0.0).plus(Komplex::neu(a[1], 0.0).mal(z1)).plus(Komplex::neu(a[2], 0.0).mal(z2)));
                    let d = h.plus(Komplex::neu(-c.antwort_w(w).re, -c.antwort_w(w).im)).betrag();
                    assert!(d < 1e-12, "{f}: {d}");
                }
                // und zurück
                let z = Koeffizienten::aus_biquad(b, a[1], a[2]).unwrap();
                assert!((z.g - c.g).abs() < 1e-9 * c.g && (z.k - c.k).abs() < 1e-9 * c.k && (z.cb - c.cb).abs() < 1e-9 * c.cb.max(1.0), "{z:?} {c:?}");
            }
        }
    }

    /// Antwort der rechnenden Kaskade bei `f` aus ihrer Impulsantwort.
    fn gemessen(k: &mut Kaskade, f: f64, fs: f64, n: usize, stereo: bool) -> Komplex {
        let mut l = vec![0.0; n];
        let mut r = vec![0.0; n];
        l[0] = 1.0;
        r[0] = 1.0;
        k.zuruecksetzen();
        if stereo {
            k.prozess_stereo(&mut l, &mut r);
            assert_eq!(l, r);
        } else {
            k.prozess_mono(&mut l);
        }
        let w = 2.0 * PI * f / fs;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in l.iter().enumerate() {
            re += v * (w * i as f64).cos();
            im -= v * (w * i as f64).sin();
        }
        Komplex::neu(re, im)
    }

    #[test]
    fn die_kaskade_rechnet_was_der_entwurf_verspricht() {
        let fs = 48_000.0;
        let e = Entwerfer::neu(fs);
        for v in [
            Vorgabe::glocke(1000.0, 12.0, 4.0),
            Vorgabe::glocke(15_000.0, -9.0, 1.0),
            Vorgabe::neu(Art::HoehenShelf, 9000.0, 6.0, Q0, 3),
            Vorgabe::neu(Art::Tiefpass, 8000.0, 0.0, Q0, 16),
            Vorgabe::neu(Art::Hochpass, 200.0, 0.0, 1.2, 8),
            Vorgabe::neu(Art::Kippe, 700.0, 4.0, 1.0, 1),
            Vorgabe::bandpass(3000.0, 2.0),
        ] {
            let satz = e.satz(&v);
            let mut k = Kaskade::neu();
            k.setzen(&satz);
            assert_eq!(k.abschnitte(), satz.abschnitte());
            for stereo in [true, false] {
                for f in [50.0, 400.0, 1000.0, 5000.0, 12_000.0, 20_000.0] {
                    let (ist, soll) = (gemessen(&mut k, f, fs, 1 << 16, stereo), satz.antwort(f, fs));
                    let d = ist.plus(Komplex::neu(-soll.re, -soll.im)).betrag();
                    assert!(d < 1e-9 * (1.0 + soll.betrag()), "{v:?} bei {f}: {ist:?} statt {soll:?}");
                }
            }
        }
    }

    #[test]
    fn gleiten_endet_genau_auf_dem_ziel_und_durchlass_ist_bitgleich() {
        let e = Entwerfer::neu(48_000.0);
        let a = e.satz(&Vorgabe::glocke(6000.0, 6.0, 2.0));
        let b = e.satz(&Vorgabe::glocke(9000.0, -3.0, 1.0));
        let mut gleitend = Kaskade::neu();
        gleitend.setzen(&a);
        gleitend.ziel(&b, 100);
        assert!(gleitend.gleitet());
        let mut fest = Kaskade::neu();
        fest.setzen(&b);
        let mut x: Vec<f64> = (0..4000).map(|i| (i as f64 * 0.37).sin()).collect();
        let mut y = x.clone();
        let (mut x2, mut y2) = (x.clone(), y.clone());
        gleitend.prozess_stereo(&mut x, &mut x2);
        fest.prozess_stereo(&mut y, &mut y2);
        assert!(!gleitend.gleitet());
        // nach dem Gleiten dieselben Koeffizienten: der Unterschied klingt ab
        let rest = x[3000..].iter().zip(&y[3000..]).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        assert!(rest < 1e-9, "Rest {rest}");
        // zum Durchlass gleiten: danach ruht die Kaskade und rechnet bitgleich nichts
        gleitend.ziel(&Satz::DURCHLASS, 64);
        let mut z: Vec<f64> = (0..200).map(|i| (i as f64 * 0.11).cos()).collect();
        let roh = z.clone();
        let mut z2 = z.clone();
        gleitend.prozess_stereo(&mut z, &mut z2);
        assert!(gleitend.ruht());
        assert_eq!(z[64..], roh[64..]);
    }

    #[test]
    fn wilde_modulation_bleibt_beschraenkt() {
        // Koeffizienten wechseln alle 16 Samples über das ganze Feld: kein Aufschwingen
        let fs = 44_100.0;
        let e = Entwerfer::neu(fs);
        let mut zustand = 0x9E3779B97F4A7C15u64;
        let mut zufall = || {
            zustand ^= zustand << 13;
            zustand ^= zustand >> 7;
            zustand ^= zustand << 17;
            (zustand >> 11) as f64 / (1u64 << 53) as f64
        };
        for art in [Art::Glocke, Art::HoehenShelf, Art::TiefenShelf] {
            let mut k = Kaskade::neu();
            let mut satz = Satz::DURCHLASS;
            let mut spitze: f64 = 0.0;
            let mut phase: f64 = 0.0;
            for _ in 0..4000 {
                let v = Vorgabe::neu(art, 20.0 * 1000f64.powf(zufall()), 36.0 * zufall() - 18.0, 0.3 * 30f64.powf(zufall()), 2);
                e.entwerfen(&v, &mut satz);
                k.ziel(&satz, 16);
                let mut l = [0.0; 16];
                for s in l.iter_mut() {
                    phase += 0.21;
                    *s = 0.25 * phase.sin();
                }
                let mut r = l;
                k.prozess_stereo(&mut l, &mut r);
                spitze = l.iter().fold(spitze, |m, v| m.max(v.abs()));
            }
            // 18 dB Anhebung auf 0,25: höchstens rund 2, mit Einschwingern etwas mehr
            assert!(spitze.is_finite() && spitze < 30.0, "{art:?}: Spitze {spitze}");
        }
    }
    /// Übersicht für den Bericht: `cargo test -p osynth-geraete --release --lib uebersicht -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn uebersicht_abweichung_und_dauer() {
        for fs in [44_100.0, 48_000.0, 96_000.0] {
            let e = Entwerfer::neu(fs);
            let o = Entwerfer::ohne_korrektur(fs);
            for (name, v) in [
                ("Glocke 1k +6 Q1", Vorgabe::glocke(1000.0, 6.0, 1.0)),
                ("Glocke 10k +12 Q1", Vorgabe::glocke(10_000.0, 12.0, 1.0)),
                ("Glocke 16k +12 Q2", Vorgabe::glocke(16_000.0, 12.0, 2.0)),
                ("Glocke 20k −12 Q4", Vorgabe::glocke(20_000.0, -12.0, 4.0)),
                ("Höhen-Shelf 10k +12", Vorgabe::neu(Art::HoehenShelf, 10_000.0, 12.0, Q0, 2)),
                ("Höhen-Shelf 16k +6 96 dB", Vorgabe::neu(Art::HoehenShelf, 16_000.0, 6.0, Q0, 16)),
                ("Tiefpass 16k 96 dB", Vorgabe::tiefpass(16_000.0, 16)),
                ("Hochpass 30 96 dB", Vorgabe::hochpass(30.0, 16)),
            ] {
                let mut satz = Satz::DURCHLASS;
                let n = 20_000;
                let t = std::time::Instant::now();
                for i in 0..n {
                    let mut w = v;
                    w.gain_db += (i % 7) as f64 * 1e-3;
                    w.frequenz *= 1.0 + (i % 5) as f64 * 1e-4;
                    e.entwerfen(std::hint::black_box(&w), &mut satz);
                }
                let ns = t.elapsed().as_nanos() as f64 / n as f64;
                println!(
                    "{fs:6} {name:26} Abweichung {:.4} dB (ohne Korrektur {:.3} dB), {} Abschnitte, Entwurf {:.0} ns",
                    abweichung(&e, &v, 20_000.0, -100.0),
                    abweichung(&o, &v, 20_000.0, -100.0),
                    e.satz(&v).abschnitte(),
                    ns
                );
            }
        }
    }
}
