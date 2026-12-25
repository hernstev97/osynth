//! Spektrale Dynamik (OSY-59, Paket Q2): Bänder im Modus „Spektral“ regeln innerhalb ihres
//! Frequenzbereichs nur die Frequenzen, die über der Schwelle liegen; der Rest bleibt, wie er
//! ist (B: Handbuch des Vorbilds, „Spectral dynamics“).
//!
//! # Aufbau
//! Eine [`Stufe`] hinter allen Bändern des EQ, für alle spektralen Bänder zusammen:
//!
//! ```text
//! Eingang ──► Verzögerung um ein Fenster ────────────────────────────────►(+)──► Ausgang
//!    │                                                                      ▲
//!    └─► Fenster (Hann) ─► FFT ─► · (Gain je Frequenz − 1) ─► IFFT ─► Fenster, überlappt addiert
//!                                    ▲
//!  Quelle (Eingang des EQ oder Sidechain) ─► Fenster ─► FFT ─► Pegel je Frequenz ─► Regelung je Band
//! ```
//!
//! Gerechnet wird nur die **Änderung**: Regelt kein Band, ist sie genau 0, und der Ausgang ist
//! der um [`Stufe::latenz`] Samples verzögerte Eingang, Bit für Bit. Die Gains sind reell,
//! die Stufe dreht also keine Phase (lineare Phase, wie am Vorbild (B)).
//!
//! # Latenz
//! Ein Fenster: 2048, 4096 oder 8192 Samples bei der Auflösung Niedrig, Mittel, Hoch des EQ
//! (dieselbe Einstellung wie im Modus „Lineare Phase“; darüber bleibt es bei 8192) bis 50 kHz,
//! darüber das Doppelte bzw. Vierfache. Das Vorbild meldet bei 48 kHz 3072, 5120 und 9216
//! Samples (M), also je 1024 mehr. Die Latenz kommt zu der des Phasenmodus dazu (am Vorbild
//! nicht: dort teilt sich das spektrale Band die Verzögerung der linearen Phase). Die Latenz steht für die Lebensdauer des Geräts fest: Die Stufe entsteht
//! in [`Stufe::einrasten`] (beim Anlegen des Geräts, außerhalb des Audio-Threads), wenn
//! mindestens ein Band spektral regelt, sonst gibt es sie nicht und der EQ hat keine Latenz.
//! Ändert das Modell daran etwas, legt die Engine das Gerät neu an (`osynth_geraete::latenz`).
//! Schaltet nur die Automation ein Band auf „Spektral“, während das Gerät ohne Stufe läuft,
//! regelt dieses Band nicht, bis das Gerät neu angelegt ist.
//!
//! # Regelung je Band und Frequenz
//! Alle `Fenster / 8` Samples ein neues Spektrum. Je Band:
//!
//! 1. **Pegel je Frequenz:** Leistung der Quelle je Linie, darüber das Maximum in der Umgebung.
//!    Die Umgebung hat zwei Teile (M: Nebentöne 12 dB unter der Schwelle neben einem lauten
//!    Ton, in 20 Abständen, bei fünf Dichten und vier Pegeln):
//!    * außen: bis zum Rand [`RAND_HZ`] zählt ein lauter Ton mit [`AUSSEN_DB`] Abschlag. Ist er
//!      weit über der Schwelle, wird alles bis zum Rand voll mitgeregelt und dahinter abrupt
//!      nichts; ist er nur 10 dB darüber, bekommt der äußere Teil rund 3,5 dB weniger.
//!    * innen (ein Viertel des unteren Rands): der Ton zählt voll.
//!
//!    Der Rand hängt von der Dichte ab und liegt nicht immer gleich weit unter und über dem
//!    Ton (bei 1 kHz und Dichte 0 / 25 / 50 / 75 / 100 %: −135/+162, −120/+120, −92/+90,
//!    −76/+120, −55/+73 Hz); er wächst mit der Frequenz wie `f + 850 Hz` (M: bei 250 Hz
//!    −45/+65 Hz, bei 4 kHz ±250 Hz). Auflösung „Niedrig“: 1,47- bzw. 1,6-mal so weit.
//!    Ein Sinus liest sich mit seiner Spitze (bis −1,4 dB, wenn er zwischen zwei Linien liegt;
//!    am Vorbild −0,65 dB bei 1 kHz (M)).
//! 2. **Gewicht des Auslösers:** wie der Detektor im Modus „Band“ (Bandpass, Tief- oder
//!    Hochpass, oder die Grenzen des freien Auslösers) als Dämpfung in dB je Frequenz (M: die
//!    Schwelle eines Tons neben der Bandmitte liegt um diese Dämpfung höher, auf 1 dB). Dazu
//!    auf Wunsch die Neigung von 3 dB je Oktave um 1 kHz (B, M: ±6,0 dB bei 250 Hz und 4 kHz).
//! 3. **Kennlinie:** Betrag = Pegel über der Schwelle, 1 dB je dB ohne Knie, höchstens die
//!    Dynamik (M: `s1_kennlinie_*`). Automatische Schwelle wie im Modus „Band“, bezogen auf die
//!    lauteste Frequenz im Band (A).
//! 4. **Zeiten:** Attack und Release je Frequenz, ein Pol in dB: Attack
//!    `6,6 ms + 143 ms · p⁴`, Release `40 ms + 660 ms · p^1,65` (M: Ausläufe ab 100 ms nach dem
//!    Sprung bei 0 / 50 / 100 %: Attack rund 16 ms und 150 ms, Release 40 / 250 / 700 ms; in den
//!    ersten 85 ms nach einem Sprung überlagern sich die Fenster, dort ist der Verlauf kein Maß).
//! 5. **Gewicht des Bands:** Der Betrag wird mit dem Gewicht `w` der Frequenz im Band
//!    multipliziert. `w` hängt nur davon ab, welcher Anteil `b` der vollen Dynamik die Kurve
//!    des Bands dort hat ([`GEWICHT`], M für Q 0,3, 1 und 4 und das Tiefen-Shelf: dieselbe
//!    Funktion). Unter `b` ≈ 0,2 regelt das Band nicht.
//!
//! Der eingestellte Gain eines spektralen Bands bleibt ein gewöhnliches Band in der Kette
//! (minimalphasig, anders als am Vorbild, wo das ganze Band linearphasig rechnet).
//!
//! # Echtzeit
//! Alle Puffer entstehen beim Anlegen. Je Spektrum zwei bis sechs FFTs der Fensterlänge; die
//! Arbeit fällt alle `Fenster / 8` Samples in einem Stück an.
use super::dynamik::{AUTO_ANSTIEG_S, AutoBezug, FREI_Q, detektor_guete, guete_vorbild};
use super::anzeige::{EqAnzeige, SPEKTRAL_PUNKTE};
use super::soll;
use crate::bausteine::glaettung::Einpol;
use osynth_modell::{DynAusloeser, DynModus, DynQuelle, EQ_BAENDER, EQ_FLANKEN, EqAufloesung, EqBand, EqKanal, EqTyp, eq_param, eq_spektral_fenster};
use rustfft::num_complex::Complex64;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;

/// Spektren je Fenster (Überlappung 87,5 %)
pub const UEBERLAPPUNG: usize = 8;
/// Das Fenster des Detektors ist um diesen Faktor kürzer als das der Bearbeitung und liegt
/// mittig darin. Mit gleich langem Fenster sähe der Detektor einen Einsatz 15 bis 25 ms zu
/// früh und ein Ende 30 ms zu spät (M: `s_zeiten_*`); mit dem halben liegt er auf 10 ms am
/// Vorbild. Preis: Der Detektor löst die Frequenz nur halb so fein auf wie die Bearbeitung.
pub const DETEKTOR_FENSTER: usize = 2;
/// Ein Sinus liest sich um so viel unter seiner Spitze (M: am Vorbild −0,6 dB bei 1 kHz)
pub const LESEN_DB: f64 = -0.5;
/// Rand des mitgeregelten Bereichs um einen lauten Ton bei 1 kHz, Auflösung „Mittel“ und
/// „Hoch“: (Dichte, Hz unter dem Ton, Hz über dem Ton). (M: zwischen dem letzten mitgeregelten
/// und dem ersten freien Nebenton, am Gerät gegen alle Nebentöne abgeglichen; die Nebentöne
/// liegen 20 bis 50 Hz auseinander. Bei Dichte 0 % und 75 % liegt der Rand über dem Ton
/// deutlich weiter als darunter. A: dass das bei anderen Frequenzen genauso ist.)
pub const RAND_HZ: [(f64, f64, f64); 5] = [(0.0, 135.0, 162.0), (0.25, 120.0, 120.0), (0.5, 92.0, 90.0), (0.75, 76.0, 120.0), (1.0, 55.0, 73.0)];
/// Faktoren auf den Rand (unter, über dem Ton) bei der Auflösung „Niedrig“ (M: −125/+175 Hz)
pub const RAND_NIEDRIG: (f64, f64) = (1.47, 1.6);
/// Der Rand wächst mit der Frequenz wie `f + RAND_BEZUG_HZ` (M: 250 Hz, 1 kHz, 4 kHz)
pub const RAND_BEZUG_HZ: f64 = 850.0;
/// Abschlag in dB, mit dem ein lauter Ton im äußeren Teil der Umgebung zählt (M: 2,5 … 4 dB)
pub const AUSSEN_DB: f64 = 3.5;
/// Anteil des unteren Rands, bis zu dem ein Ton voll zählt (M: ±40 / ±20 / ±12 Hz bei Dichte
/// 0 / 50 / 100 %)
pub const INNEN_ANTEIL: f64 = 0.25;
/// kleinste halbe Breite des inneren Teils in Linien (deckt die Hauptkeule des Fensters)
pub const INNEN_MIN_LINIEN: usize = 2;
/// eigene Unschärfe in Linien (Hauptkeule des Fensters und Glättung der Gains): Um so viel
/// reicht die Regelung über die Umgebung hinaus, um so viel wird der Rand enger gerechnet
const UNSCHAERFE_LINIEN: f64 = 3.5;
/// Automatische Schwelle: Boden des Bezugspegels in dBFS (M: aus der Stille bei −50 dBFS
/// regelt das spektrale Band 5,4 dB, das im Modus „Band“ 2,5 dB)
pub const AUTO_BODEN_DB: f64 = -44.0;
/// Gewicht `w` über dem Anteil `b` der Bandkurve an der vollen Dynamik (M)
pub const GEWICHT: [(f64, f64); 16] = [
    (0.206, 0.0),
    (0.213, 0.036),
    (0.247, 0.148),
    (0.294, 0.180),
    (0.334, 0.208),
    (0.409, 0.264),
    (0.475, 0.317),
    (0.557, 0.391),
    (0.62, 0.452),
    (0.716, 0.556),
    (0.77, 0.622),
    (0.828, 0.700),
    (0.887, 0.788),
    (0.92, 0.845),
    (0.98, 0.957),
    (1.0, 1.0),
];
/// Neigung des Auslöse-Spektrums in dB je Oktave um 1 kHz (B, M)
pub const NEIGUNG_DB_OKT: f64 = 3.0;
/// Attack in Sekunden: `a + b · p⁴` (M: 50 % rund 16 ms, 100 % rund 150 ms; 0 % in einem
/// Spektrum fast da)
pub const ATTACK_S: (f64, f64) = (0.0066, 0.143);
/// Release in Sekunden: `a + b · p^c` (M: 40 / 250 / 700 ms bei 0 / 50 / 100 %)
pub const RELEASE_S: (f64, f64, f64) = (0.040, 0.660, 1.65);
/// tiefste Frequenz, die die Stufe regelt
const FREQ_MIN: f64 = 20.0;

/// Wert einer Tabelle `(x, y)` bei `x`, linear zwischen den Punkten, außerhalb der letzte Wert.
fn linear(x: f64, punkte: &[(f64, f64)]) -> f64 {
    if !(x > punkte[0].0) {
        return punkte[0].1;
    }
    for p in punkte.windows(2) {
        if x <= p[1].0 {
            return p[0].1 + (p[1].1 - p[0].1) * (x - p[0].0) / (p[1].0 - p[0].0);
        }
    }
    punkte[punkte.len() - 1].1
}

/// Gewicht des Bands bei einer Frequenz, an der seine Kurve den Anteil `b` der vollen Dynamik hat.
pub fn gewicht(b: f64) -> f64 {
    linear(b, &GEWICHT)
}

/// Rand des mitgeregelten Bereichs um einen lauten Ton der Frequenz `f` bei der Dichte
/// `dichte` (0 … 1): Hz unter und über dem Ton. `niedrig`: Auflösung „Niedrig“.
pub fn rand_hz(dichte: f64, f: f64, niedrig: bool) -> (f64, f64) {
    let d = dichte.clamp(0.0, 1.0);
    let (mut unter, mut ueber) = (RAND_HZ[RAND_HZ.len() - 1].1, RAND_HZ[RAND_HZ.len() - 1].2);
    for w in RAND_HZ.windows(2) {
        if d <= w[1].0 {
            let t = (d - w[0].0) / (w[1].0 - w[0].0);
            (unter, ueber) = (w[0].1 + t * (w[1].1 - w[0].1), w[0].2 + t * (w[1].2 - w[0].2));
            break;
        }
    }
    let mal = (f.max(0.0) + RAND_BEZUG_HZ) / (1000.0 + RAND_BEZUG_HZ);
    if niedrig { (unter * mal * RAND_NIEDRIG.0, ueber * mal * RAND_NIEDRIG.1) } else { (unter * mal, ueber * mal) }
}

/// Dämpfung eines Filters zweiter Ordnung in dB bei `f`: Bandpass (Spitze 0 dB), Tief- oder
/// Hochpass der Güte `q` bei `f0` (analog; für das Gewicht des Auslösers).
fn filter_db(art: u8, f: f64, f0: f64, q: f64) -> f64 {
    let u = (f / f0.max(1e-3)).max(1e-9);
    let nenner = (1.0 - u * u).powi(2) + (u / q).powi(2);
    let zaehler = match art {
        0 => (u / q).powi(2),
        1 => 1.0,
        _ => u.powi(4),
    };
    10.0 * (zaehler / nenner.max(1e-300)).max(1e-30).log10()
}

/// Einstellungen eines Bands, soweit die Stufe sie braucht.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Einstellung {
    benutzt: bool,
    an: bool,
    modus: DynModus,
    typ: EqTyp,
    flanke: u32,
    stand: u8,
    kanal: EqKanal,
    frequenz: f64,
    q: f64,
    dynamik_db: f64,
    schwelle_db: f64,
    schwelle_auto: bool,
    attack: f64,
    release: f64,
    ausloeser: DynAusloeser,
    tief: f64,
    hoch: f64,
    quelle: DynQuelle,
    dichte: f64,
    neigung: bool,
    /// Dynamik umgehen: Das Band regelt nicht
    umgehen: bool,
}

impl Default for Einstellung {
    fn default() -> Self {
        Einstellung {
            benutzt: false,
            an: true,
            modus: DynModus::Klassisch,
            typ: EqTyp::Glocke,
            flanke: 12,
            stand: osynth_modell::EQ_STAND,
            kanal: EqKanal::Stereo,
            frequenz: 1000.0,
            q: 1.0,
            dynamik_db: 0.0,
            schwelle_db: -30.0,
            schwelle_auto: true,
            attack: 0.5,
            release: 0.5,
            ausloeser: DynAusloeser::Band,
            tief: eq_param::AUSLOESER_MIN,
            hoch: eq_param::AUSLOESER_MAX,
            quelle: DynQuelle::Eigen,
            dichte: 0.5,
            neigung: true,
            umgehen: false,
        }
    }
}

impl Einstellung {
    /// Regelt das Band spektral?
    fn aktiv(&self) -> bool {
        self.benutzt && self.an && !self.umgehen && self.modus == DynModus::Spektral && self.typ.kann_dynamik() && self.dynamik_db != 0.0
    }

    /// Was die Kurven je Frequenz bestimmt (ändert sich das, werden sie neu gerechnet).
    fn kurven_schluessel(&self) -> (EqTyp, u32, f64, f64, f64, DynAusloeser, f64, f64, bool, f64) {
        (self.typ, self.flanke + 1000 * self.stand as u32, self.frequenz, self.q, self.dynamik_db, self.ausloeser, self.tief, self.hoch, self.neigung, self.dichte)
    }
}

/// Zustand eines Bands in der Stufe.
struct BandZustand {
    /// Gewicht des Bands je Linie (0 … 1)
    gewicht: Vec<f32>,
    /// Gewicht des Auslösers je Linie in dB (Filter und Neigung)
    ausloeser_db: Vec<f32>,
    /// Betrag der Regelung je Linie in dB nach Attack und Release
    betrag: Vec<f32>,
    /// erste und letzte Linie mit Gewicht (leer: `von > bis`)
    von: usize,
    bis: usize,
    /// Kurven gerechnet für diese Einstellungen
    schluessel: Option<(EqTyp, u32, f64, f64, f64, DynAusloeser, f64, f64, bool, f64)>,
    auto: AutoBezug,
    /// größte Regelung im Band im Augenblick, dB mit Vorzeichen (für die Anzeige)
    anzeige_db: f64,
    /// regelt gerade irgendeine Linie?
    regelt: bool,
    /// für die Anzeige: Pegel der lautesten Frequenz nach dem Gewicht des Auslösers und die
    /// wirksame Schwelle, dBFS
    pegel_db: f64,
    schwelle_db: f64,
    /// für die Anzeige: Regelung je Stützstelle in dB mit Vorzeichen, die Grenzen der
    /// Stützstellen in Linien (Stützstelle i deckt die Linien `grenze[i]` … `grenze[i + 1] − 1`)
    /// und ob seit dem letzten Abholen ein neues Spektrum da ist
    kurve: [f32; SPEKTRAL_PUNKTE],
    grenze: [u32; SPEKTRAL_PUNKTE + 1],
    kurve_neu: bool,
}

/// Der rechnende Teil der Stufe (alle Puffer).
struct Kern {
    n: usize,
    schritt: usize,
    fft: Arc<dyn Fft<f64>>,
    ifft: Arc<dyn Fft<f64>>,
    arbeit: Vec<Complex64>,
    fenster: Vec<f64>,
    /// Fenster des Detektors: kürzer als das der Bearbeitung und mittig darin (siehe [`DETEKTOR_FENSTER`])
    fenster_quelle: Vec<f64>,
    /// Länge des Detektorfensters in Samples
    m: usize,
    /// Faktor für die überlappte Addition (Fenster zweimal, Summe über die Rahmen, 1/n der IFFT)
    norm: f64,
    /// Frequenz je Linie in Hz
    frequenz: Vec<f64>,
    /// die letzten n Samples des Eingangs (Ring), der Quelle „eigen“ und der Sidechain
    ein: [Vec<f64>; 2],
    eigen: [Vec<f64>; 2],
    seite: [Vec<f64>; 2],
    /// überlappt addierte Änderung, im selben Ring
    aus: [Vec<f64>; 2],
    pos: usize,
    zaehler: usize,
    /// Spektren: Eingang links/rechts, Quelle links/rechts (eigen, Sidechain)
    x: [Vec<Complex64>; 2],
    q_eigen: [Vec<Complex64>; 2],
    q_seite: [Vec<Complex64>; 2],
    /// Leistung der Quelle je Linie und ihr Maximum in der Umgebung
    leistung: Vec<f64>,
    umgebung: Vec<f64>,
    schlange: Vec<u32>,
    /// Gain in dB je Linie und Weg (Stereo, Links, Rechts, Mitte, Seite) und ob der Weg etwas tut
    weg_db: [Vec<f32>; 5],
    weg_aktiv: [bool; 5],
    glatt: Vec<f32>,
    baender: Vec<BandZustand>,
    /// in diesem Block lag eine Sidechain an
    seite_da: bool,
    /// Faktor auf die Breite der Umgebung (Auflösung)
    breite_mal: f64,
    /// Die Oberfläche zeigt das Gerät groß: Pegel und Kurven für die Anzeige mitrechnen
    anzeigen: bool,
}

impl Kern {
    fn neu(n: usize) -> Kern {
        let linien = n / 2 + 1;
        let mut planer = FftPlanner::<f64>::new();
        let fft = planer.plan_fft_forward(n);
        let ifft = planer.plan_fft_inverse(n);
        let arbeit = vec![Complex64::default(); fft.get_inplace_scratch_len().max(ifft.get_inplace_scratch_len())];
        let fenster: Vec<f64> = (0..n).map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos()).collect();
        let schritt = n / UEBERLAPPUNG;
        let m = n / DETEKTOR_FENSTER;
        let fenster_quelle: Vec<f64> = (0..n).map(|i| if i >= (n - m) / 2 && i < (n + m) / 2 { 0.5 - 0.5 * (std::f64::consts::TAU * (i - (n - m) / 2) as f64 / m as f64).cos() } else { 0.0 }).collect();
        let quadrate: f64 = fenster.iter().map(|w| w * w).sum();
        let ring = || [vec![0.0; n], vec![0.0; n]];
        let spektrum = || [vec![Complex64::default(); n], vec![Complex64::default(); n]];
        Kern {
            n,
            schritt,
            fft,
            ifft,
            arbeit,
            fenster,
            fenster_quelle,
            m,
            norm: schritt as f64 / quadrate / n as f64,
            frequenz: vec![0.0; linien],
            ein: ring(),
            eigen: ring(),
            seite: ring(),
            aus: ring(),
            pos: 0,
            zaehler: 0,
            x: spektrum(),
            q_eigen: spektrum(),
            q_seite: spektrum(),
            leistung: vec![0.0; linien],
            umgebung: vec![0.0; linien],
            schlange: vec![0; linien],
            weg_db: std::array::from_fn(|_| vec![0.0; linien]),
            weg_aktiv: [false; 5],
            glatt: vec![0.0; linien],
            baender: (0..EQ_BAENDER)
                .map(|_| BandZustand {
                    gewicht: vec![0.0; linien],
                    ausloeser_db: vec![0.0; linien],
                    betrag: vec![0.0; linien],
                    von: 1,
                    bis: 0,
                    schluessel: None,
                    auto: AutoBezug::default(),
                    anzeige_db: 0.0,
                    regelt: false,
                    pegel_db: -200.0,
                    schwelle_db: -200.0,
                    kurve: [0.0; SPEKTRAL_PUNKTE],
                    grenze: [0; SPEKTRAL_PUNKTE + 1],
                    kurve_neu: false,
                })
                .collect(),
            seite_da: false,
            breite_mal: 1.0,
            anzeigen: false,
        }
    }

    fn zuruecksetzen(&mut self) {
        for ring in self.ein.iter_mut().chain(&mut self.eigen).chain(&mut self.seite).chain(&mut self.aus) {
            ring.fill(0.0);
        }
        self.pos = 0;
        self.zaehler = 0;
        for b in &mut self.baender {
            b.betrag.fill(0.0);
            b.auto = AutoBezug::default();
            b.anzeige_db = 0.0;
            b.regelt = false;
        }
    }

    /// Kurven eines Bands je Linie neu rechnen: Gewicht des Bands und des Auslösers.
    fn kurven(&mut self, platz: usize, e: &Einstellung, abtastrate: f64) {
        let linien = self.n / 2 + 1;
        let b = &mut self.baender[platz];
        b.schluessel = Some(e.kurven_schluessel());
        let band = EqBand { typ: e.typ, q: e.q, flanke: e.flanke, stand: e.stand, ..EqBand::neu(0, e.frequenz) };
        let voll = e.dynamik_db;
        let q_detektor = detektor_guete(guete_vorbild(e.typ, e.stand, e.q));
        let (mut von, mut bis) = (linien, 0);
        for k in 0..linien {
            let f = k as f64 * abtastrate / self.n as f64;
            self.frequenz[k] = f;
            let w = if f < FREQ_MIN || f > 0.49 * abtastrate { 0.0 } else { gewicht(soll::band_db(&band, voll, f) / voll) };
            b.gewicht[k] = w as f32;
            if w > 0.0 {
                von = von.min(k);
                bis = k;
            }
            let fl = f.max(1.0);
            let mut d = match (e.ausloeser, e.typ) {
                (DynAusloeser::Frei, _) => filter_db(2, fl, e.tief.min(e.hoch), FREI_Q) + filter_db(1, fl, e.hoch.max(e.tief), FREI_Q),
                (_, EqTyp::TiefenRegal) => filter_db(1, fl, e.frequenz, q_detektor),
                (_, EqTyp::HoehenRegal) => filter_db(2, fl, e.frequenz, q_detektor),
                _ => filter_db(0, fl, e.frequenz, q_detektor),
            };
            if e.neigung {
                d += NEIGUNG_DB_OKT * (fl / 1000.0).log2();
            }
            b.ausloeser_db[k] = d as f32;
        }
        b.von = von;
        b.bis = bis;
        // Stützstellen der Anzeige: gleichmäßig über den Logarithmus von der ersten bis zur
        // letzten Linie des Bands; jede deckt die Linien bis zur Mitte zur nächsten
        if von <= bis {
            let (lo, hi) = ((von.max(1)) as f64, (bis.max(von.max(1)) as f64).max(von.max(1) as f64 + 1e-9));
            let verhaeltnis = hi / lo;
            b.grenze[0] = von as u32;
            for i in 1..SPEKTRAL_PUNKTE {
                let mitte = lo * verhaeltnis.powf((i as f64 - 0.5) / (SPEKTRAL_PUNKTE - 1) as f64);
                b.grenze[i] = (mitte.ceil() as usize).clamp(von, bis + 1) as u32;
            }
            b.grenze[SPEKTRAL_PUNKTE] = bis as u32 + 1;
        }
        // was außerhalb des neuen Bereichs noch regelte, ist weg
        for k in 0..linien {
            if k < von || k > bis {
                b.betrag[k] = 0.0;
            }
        }
    }

    /// Fenster auf beide Stereo-Ringe legen und in **einer** komplexen FFT transformieren
    /// (Dual-Mono `L == R` bitgleich rein reell, sonst Stereo `L + i·R`).
    fn spektrum_stereo(
        fft: &dyn Fft<f64>,
        arbeit: &mut [Complex64],
        fenster: &[f64],
        ring: &[Vec<f64>; 2],
        pos: usize,
        ziel: &mut [Vec<Complex64>; 2],
    ) {
        let n = ring[0].len();
        let half = n / 2;
        let (zl, zr) = ziel.split_at_mut(1);
        let (zl, zr) = (&mut zl[0], &mut zr[0]);
        if ring[0] == ring[1] {
            for (j, (z, &w)) in zl.iter_mut().zip(fenster).enumerate() {
                let mut i = pos + j;
                if i >= n {
                    i -= n;
                }
                *z = Complex64::new(ring[0][i] * w, 0.0);
            }
            fft.process_with_scratch(zl, arbeit);
            zr[..=half].copy_from_slice(&zl[..=half]);
            return;
        }
        for (j, (z, &w)) in zl.iter_mut().zip(fenster).enumerate() {
            let mut i = pos + j;
            if i >= n {
                i -= n;
            }
            *z = Complex64::new(ring[0][i] * w, ring[1][i] * w);
        }
        fft.process_with_scratch(zl, arbeit);
        // Entpacken: L[k] = 0.5*(Z[k] + Z[N-k]*), R[k] = -0.5i*(Z[k] - Z[N-k]*)
        let z0 = zl[0];
        zl[0] = Complex64::new(z0.re, 0.0);
        zr[0] = Complex64::new(z0.im, 0.0);
        let zh = zl[half];
        zl[half] = Complex64::new(zh.re, 0.0);
        zr[half] = Complex64::new(zh.im, 0.0);
        for k in 1..half {
            let a = zl[k];
            let b = zl[n - k];
            let lk = Complex64::new(0.5 * (a.re + b.re), 0.5 * (a.im - b.im));
            let rk = Complex64::new(0.5 * (a.im + b.im), 0.5 * (b.re - a.re));
            zl[k] = lk;
            zr[k] = rk;
        }
    }

    /// Ein neues Spektrum: Regelung aller Bänder, Änderung überlappt addieren.
    fn rahmen(&mut self, einstellungen: &[Einstellung; EQ_BAENDER], skalierung: f64, abtastrate: f64) {
        let n = self.n;
        let linien = n / 2 + 1;
        let (mut braucht_eigen, mut braucht_seite) = (false, false);
        for (platz, e) in einstellungen.iter().enumerate() {
            if e.aktiv() {
                if self.baender[platz].schluessel != Some(e.kurven_schluessel()) {
                    self.kurven(platz, e, abtastrate);
                }
                if e.quelle == DynQuelle::Sidechain && self.seite_da {
                    braucht_seite = true;
                } else {
                    braucht_eigen = true;
                }
            }
        }
        if braucht_eigen {
            Kern::spektrum_stereo(&*self.fft, &mut self.arbeit, &self.fenster_quelle, &self.eigen, self.pos, &mut self.q_eigen);
        }
        if braucht_seite {
            Kern::spektrum_stereo(&*self.fft, &mut self.arbeit, &self.fenster_quelle, &self.seite, self.pos, &mut self.q_seite);
        }
        for (w, aktiv) in self.weg_db.iter_mut().zip(&mut self.weg_aktiv) {
            if *aktiv {
                w.fill(0.0);
                *aktiv = false;
            }
        }
        let dt = self.schritt as f64 / abtastrate;
        let rate = 1.0 / dt;
        let anstieg = Einpol::koeffizient(AUTO_ANSTIEG_S, rate);
        // Sinus mit Spitze 1 genau auf einer Linie → Leistung 1
        let eichung = (4.0 / self.m as f64).powi(2) * 10f64.powf(LESEN_DB / 10.0);
        for (platz, e) in einstellungen.iter().enumerate() {
            let b = &mut self.baender[platz];
            if !e.aktiv() {
                if b.regelt || b.anzeige_db != 0.0 {
                    b.betrag.fill(0.0);
                    b.regelt = false;
                    b.anzeige_db = 0.0;
                    b.auto = AutoBezug::default();
                }
                continue;
            }
            if b.von > b.bis {
                b.anzeige_db = 0.0;
                continue;
            }
            // --- Pegel je Linie ---
            let q = if e.quelle == DynQuelle::Sidechain && self.seite_da { &self.q_seite } else { &self.q_eigen };
            // Umgebung der Linie k in Linien: Ein lauter Ton regelt Nebentöne bis `unter` Hz
            // unter und `ueber` Hz über sich mit; die Linie k sieht also Töne bis `unter` Hz über
            // und `ueber` Hz unter sich. Alle Grenzen wachsen mit k.
            let je_hz = n as f64 / abtastrate;
            let niedrig = self.breite_mal > 1.0;
            let rand = |k: usize| {
                let (unter, ueber) = rand_hz(e.dichte, k as f64 / je_hz, niedrig);
                let linien = |hz: f64| ((hz * je_hz - UNSCHAERFE_LINIEN).round().max(1.0)) as usize;
                (linien(ueber), linien(unter), ((INNEN_ANTEIL * unter * je_hz).round() as usize).max(INNEN_MIN_LINIEN))
            };
            // Linien a … z decken die Umgebung aller Linien von … bis
            let (tief_von, _, innen_von) = rand(b.von);
            let (_, hoch_bis, innen_bis) = rand(b.bis);
            let a = b.von.saturating_sub(tief_von.max(innen_von)).max(1);
            let z = (b.bis + hoch_bis.max(innen_bis)).min(linien - 1);
            for k in a..=z {
                let (l, r) = (q[0][k], q[1][k]);
                self.leistung[k] = eichung
                    * match e.kanal {
                        EqKanal::Stereo => 0.5 * (l.norm_sqr() + r.norm_sqr()),
                        EqKanal::Links => l.norm_sqr(),
                        EqKanal::Rechts => r.norm_sqr(),
                        EqKanal::Mitte => (0.5 * (l + r)).norm_sqr(),
                        EqKanal::Seite => (0.5 * (l - r)).norm_sqr(),
                    };
            }
            // Maximum in der Umgebung mit einer Schlange fallender Werte: erst außen (mit
            // Abschlag), dann innen (voll); das größere zählt
            let aussen = 10f64.powf(-AUSSEN_DB / 10.0);
            for innen in [false, true] {
                let (mut kopf, mut ende, mut naechste) = (0usize, 0usize, a);
                for k in b.von..=b.bis {
                    let (tief, hoch, eng) = rand(k);
                    let (tief, hoch) = if innen { (eng, eng) } else { (tief, hoch) };
                    let unten = k.saturating_sub(tief).clamp(a, k);
                    let oben = (k + hoch).clamp(k, z);
                    while naechste <= oben {
                        while ende > kopf && self.leistung[self.schlange[ende - 1] as usize] <= self.leistung[naechste] {
                            ende -= 1;
                        }
                        self.schlange[ende] = naechste as u32;
                        ende += 1;
                        naechste += 1;
                    }
                    while (self.schlange[kopf] as usize) < unten {
                        kopf += 1;
                    }
                    let groesste = self.leistung[self.schlange[kopf] as usize];
                    self.umgebung[k] = if innen { self.umgebung[k].max(groesste) } else { groesste * aussen };
                }
            }
            // --- Schwelle ---
            let betrag_max = e.dynamik_db.abs();
            let mut lautester = -200.0f64;
            if e.schwelle_auto || self.anzeigen {
                for k in b.von..=b.bis {
                    let p = 10.0 * self.umgebung[k].max(1e-30).log10() + b.ausloeser_db[k] as f64;
                    lautester = lautester.max(p);
                }
            }
            let schwelle = if e.schwelle_auto {
                b.auto.schritt(lautester, dt, anstieg);
                b.auto.schwelle_mit_boden_db(e.dynamik_db, AUTO_BODEN_DB)
            } else {
                e.schwelle_db
            };
            b.pegel_db = lautester;
            b.schwelle_db = schwelle;
            // --- Kennlinie und Zeiten je Linie ---
            let p = e.attack.clamp(0.0, 1.0);
            let attack = Einpol::koeffizient(ATTACK_S.0 + ATTACK_S.1 * p.powi(4), rate);
            let release = Einpol::koeffizient(RELEASE_S.0 + RELEASE_S.1 * e.release.clamp(0.0, 1.0).powf(RELEASE_S.2), rate);
            let vorzeichen = if e.dynamik_db < 0.0 { -1.0 } else { 1.0 };
            let weg = match e.kanal {
                EqKanal::Stereo => 0,
                EqKanal::Links => 1,
                EqKanal::Rechts => 2,
                EqKanal::Mitte => 3,
                EqKanal::Seite => 4,
            };
            let mut groesster = 0.0f64;
            let mut regelt = false;
            // leiseste Leistung, die bei 0 dB Gewicht des Auslösers die Schwelle erreicht
            for k in b.von..=b.bis {
                let alt = b.betrag[k] as f64;
                let leistung = self.umgebung[k];
                let ziel = if leistung > 1e-30 { (10.0 * leistung.log10() + b.ausloeser_db[k] as f64 - schwelle).clamp(0.0, betrag_max) } else { 0.0 };
                if ziel == 0.0 && alt == 0.0 {
                    continue;
                }
                let mut neu = alt + (ziel - alt) * if ziel > alt { attack } else { release };
                if neu < 1e-4 && ziel == 0.0 {
                    neu = 0.0;
                }
                b.betrag[k] = neu as f32;
                let wirkung = neu * b.gewicht[k] as f64 * skalierung;
                if wirkung != 0.0 {
                    regelt = true;
                    groesster = groesster.max(wirkung);
                    self.weg_db[weg][k] += (vorzeichen * wirkung) as f32;
                }
            }
            b.regelt = regelt;
            b.anzeige_db = vorzeichen * groesster;
            if self.anzeigen {
                // je Stützstelle die stärkste Regelung ihrer Linien; ohne Linie die der nächsten
                for i in 0..SPEKTRAL_PUNKTE {
                    let (von, bis) = (b.grenze[i] as usize, b.grenze[i + 1] as usize);
                    let mut staerkste = 0.0f64;
                    if von < bis {
                        for k in von..bis.min(b.bis + 1) {
                            staerkste = staerkste.max(b.betrag[k] as f64 * b.gewicht[k] as f64);
                        }
                    } else {
                        let k = von.clamp(b.von, b.bis);
                        staerkste = b.betrag[k] as f64 * b.gewicht[k] as f64;
                    }
                    b.kurve[i] = (vorzeichen * staerkste * skalierung) as f32;
                }
                b.kurve_neu = true;
            }
            if regelt {
                self.weg_aktiv[weg] = true;
            }
        }
        if !self.weg_aktiv.iter().any(|a| *a) {
            return;
        }
        // --- Gains über die Frequenz leicht glätten (1-2-1), dann die Änderung ---
        for (w, aktiv) in self.weg_db.iter_mut().zip(&self.weg_aktiv) {
            if !*aktiv {
                continue;
            }
            self.glatt.copy_from_slice(w);
            for k in 1..linien - 1 {
                w[k] = 0.25 * self.glatt[k - 1] + 0.5 * self.glatt[k] + 0.25 * self.glatt[k + 1];
            }
        }
        Kern::spektrum_stereo(&*self.fft, &mut self.arbeit, &self.fenster, &self.ein, self.pos, &mut self.x);
        let faktor = |db: f32| if db == 0.0 { 1.0 } else { crate::bausteine::glaettung::db_zu_faktor(db as f64) };
        let half = n / 2;
        // Stereo-Änderung: Dual-Mono (L == R) rein reell & bitgleich, sonst `Y_L + i·Y_R` in einer IFFT
        let mut mono_aus = true;
        for k in 0..linien {
            let (st, li, re, mi, se) = (self.weg_db[0][k], self.weg_db[1][k], self.weg_db[2][k], self.weg_db[3][k], self.weg_db[4][k]);
            if st == 0.0 && li == 0.0 && re == 0.0 && mi == 0.0 && se == 0.0 {
                self.x[0][k] = Complex64::default();
                self.x[1][k] = Complex64::default();
                continue;
            }
            let (a_st, a_li, a_re, a_mi, a_se) = (faktor(st), faktor(li), faktor(re), faktor(mi), faktor(se));
            let (gl, gr) = (a_st * a_li, a_st * a_re);
            let (l, r) = (self.x[0][k], self.x[1][k]);
            let ms = 0.5 * (l + r) * (a_mi - 1.0);
            let ss = 0.5 * (l - r) * (a_se - 1.0);
            let yl = l * (gl - 1.0) + (ms + ss) * gl;
            let yr = r * (gr - 1.0) + (ms - ss) * gr;
            self.x[0][k] = yl;
            self.x[1][k] = yr;
            if yl != yr {
                mono_aus = false;
            }
        }
        let (aus_l, aus_r) = self.aus.split_at_mut(1);
        let (ring_l, ring_r) = (&mut aus_l[0], &mut aus_r[0]);
        let pos = self.pos;
        let norm = self.norm;
        if mono_aus {
            for k in 1..half {
                self.x[0][n - k] = self.x[0][k].conj();
            }
            self.ifft.process_with_scratch(&mut self.x[0], &mut self.arbeit);
            for (j, (v, &w)) in self.x[0].iter().zip(&self.fenster).enumerate() {
                let mut i = pos + j;
                if i >= n {
                    i -= n;
                }
                let y = v.re * w * norm;
                ring_l[i] += y;
                ring_r[i] += y;
            }
        } else {
            for k in 0..linien {
                let (yl, yr) = (self.x[0][k], self.x[1][k]);
                self.x[0][k] = Complex64::new(yl.re - yr.im, yl.im + yr.re);
                if k > 0 && k < half {
                    self.x[0][n - k] = Complex64::new(yl.re + yr.im, yr.re - yl.im);
                }
            }
            self.ifft.process_with_scratch(&mut self.x[0], &mut self.arbeit);
            for (j, (v, &w)) in self.x[0].iter().zip(&self.fenster).enumerate() {
                let mut i = pos + j;
                if i >= n {
                    i -= n;
                }
                let wn = w * norm;
                ring_l[i] += v.re * wn;
                ring_r[i] += v.im * wn;
            }
        }
    }
}

/// Die spektrale Dynamik des EQ. Siehe den Modulkopf.
pub struct Stufe {
    abtastrate: f64,
    aufloesung: EqAufloesung,
    einstellungen: [Einstellung; EQ_BAENDER],
    skalierung: f64,
    kern: Option<Box<Kern>>,
}

impl Stufe {
    pub fn neu(abtastrate: f64) -> Stufe {
        Stufe { abtastrate, aufloesung: EqAufloesung::Mittel, einstellungen: [Einstellung::default(); EQ_BAENDER], skalierung: 1.0, kern: None }
    }

    /// Parameter des ersten Blocks eines Bands (`eq_param`).
    pub fn parameter(&mut self, platz: usize, k: u32, wert: f64) {
        use eq_param::*;
        let Some(e) = self.einstellungen.get_mut(platz) else { return };
        let an = wert >= 0.5;
        let stufe = wert.round().max(0.0) as usize;
        match k {
            BENUTZT => e.benutzt = an,
            AN => e.an = an,
            TYP => e.typ = EqTyp::aus_index(stufe.min(EqTyp::NAMEN_ALT.len() - 1)),
            FREQUENZ => e.frequenz = wert,
            Q => e.q = wert,
            FLANKE => e.flanke = EQ_FLANKEN[stufe.min(EQ_FLANKEN.len() - 1)],
            KANAL => e.kanal = EqKanal::ALLE[stufe.min(EqKanal::ALLE.len() - 1)],
            DYNAMIK => e.dynamik_db = wert,
            SCHWELLE => e.schwelle_db = wert,
            SCHWELLE_AUTO => e.schwelle_auto = an,
            DYN_QUELLE => e.quelle = if an { DynQuelle::Sidechain } else { DynQuelle::Eigen },
            _ => {}
        }
    }

    /// Parameter des zweiten Blocks eines Bands (`eq_param`).
    pub fn parameter_ext(&mut self, platz: usize, k: u32, wert: f64) {
        use eq_param::*;
        let Some(e) = self.einstellungen.get_mut(platz) else { return };
        match k {
            FORM => e.typ = EqTyp::aus_index(wert.round().max(0.0) as usize),
            STAND => e.stand = wert.round().max(0.0) as u8,
            DYN_MODUS => e.modus = DynModus::ALLE[(wert.round().max(0.0) as usize).min(DynModus::ALLE.len() - 1)],
            DYN_ATTACK => e.attack = wert,
            DYN_RELEASE => e.release = wert,
            DYN_AUSLOESER => e.ausloeser = if wert >= 0.5 { DynAusloeser::Frei } else { DynAusloeser::Band },
            AUSLOESER_TIEF => e.tief = wert,
            AUSLOESER_HOCH => e.hoch = wert,
            SPEKTRAL_DICHTE => e.dichte = wert,
            SPEKTRAL_NEIGUNG => e.neigung = wert >= 0.5,
            DYN_UMGEHEN => e.umgehen = wert >= 0.5,
            _ => {}
        }
    }

    /// Auflösung des EQ (dieselbe wie im Modus „Lineare Phase“; über „Hoch“ rechnet die Stufe
    /// mit „Hoch“). Wirkt erst beim nächsten [`Stufe::einrasten`].
    pub fn aufloesung(&mut self, aufloesung: EqAufloesung) {
        self.aufloesung = aufloesung;
    }

    /// Beim Anlegen des Geräts (nicht im Audio-Thread): Die Stufe entsteht, wenn mindestens ein
    /// Band spektral regelt, mit der eingestellten Auflösung; sonst verschwindet sie.
    pub fn einrasten(&mut self, skalierung: f64) {
        self.skalierung = skalierung;
        if !self.einstellungen.iter().any(|e| e.aktiv()) {
            self.kern = None;
            return;
        }
        let n = eq_spektral_fenster(self.aufloesung, self.abtastrate);
        match &mut self.kern {
            Some(k) if k.n == n => k.zuruecksetzen(),
            _ => self.kern = Some(Box::new(Kern::neu(n))),
        }
        if let Some(k) = &mut self.kern {
            k.breite_mal = if self.aufloesung == EqAufloesung::Niedrig { 2.0 } else { 1.0 };
            for (platz, e) in self.einstellungen.iter().enumerate() {
                if e.aktiv() {
                    k.kurven(platz, e, self.abtastrate);
                }
            }
        }
    }

    /// Gibt es die Stufe nicht (keine Latenz, keine Rechenzeit)?
    #[inline]
    pub fn ruht(&self) -> bool {
        self.kern.is_none()
    }

    /// Latenz in Samples (0 ohne Stufe).
    pub fn latenz(&self) -> usize {
        self.kern.as_ref().map_or(0, |k| k.n)
    }

    /// Welche Quellen die spektralen Bänder in diesem Block brauchen.
    pub fn braucht_quellen(&self) -> impl Iterator<Item = Option<DynQuelle>> + '_ {
        let da = self.kern.is_some();
        self.einstellungen.iter().map(move |e| (da && e.aktiv()).then_some(e.quelle))
    }

    /// Größte Regelung des Bands `platz` im Augenblick in dB (0 = regelt nicht).
    #[inline]
    pub fn versatz_db(&self, platz: usize) -> f64 {
        match &self.kern {
            Some(k) => k.baender[platz].anzeige_db,
            None => 0.0,
        }
    }

    /// Im Takt des EQ: die Skalierung der Gains übernehmen.
    #[inline]
    pub fn takt(&mut self, skalierung: f64) {
        self.skalierung = skalierung;
    }

    /// Im Takt des EQ: Soll die Stufe für die Anzeige mitrechnen (Pegel und Kurven)?
    #[inline]
    pub fn anzeigen(&mut self, an: bool) {
        if let Some(k) = &mut self.kern {
            k.anzeigen = an;
        }
    }

    /// Für die Anzeige: Pegel am Auslöser (lauteste Frequenz im Band nach dem Gewicht des
    /// Auslösers) und wirksame Schwelle des spektralen Bands `platz` in dBFS; `None`, wenn das
    /// Band nicht spektral regelt.
    pub fn band_anzeige(&self, platz: usize) -> Option<(f64, f64)> {
        let k = self.kern.as_ref()?;
        self.einstellungen[platz].aktiv().then(|| (k.baender[platz].pegel_db, k.baender[platz].schwelle_db))
    }

    /// Für die Anzeige: die Regelung je Frequenz aller spektralen Bänder schreiben (nur was
    /// sich seit dem letzten Aufruf geändert hat).
    pub fn kurven_schreiben(&mut self, az: &EqAnzeige) {
        let Some(k) = &mut self.kern else { return };
        let je_linie = self.abtastrate / k.n as f64;
        for (platz, (b, e)) in k.baender.iter_mut().zip(&self.einstellungen).enumerate() {
            let Some(kurve) = az.spektral(platz as u8) else { return };
            if !e.aktiv() || b.von > b.bis {
                kurve.leeren();
                b.kurve_neu = false;
            } else if b.kurve_neu {
                b.kurve_neu = false;
                kurve.schreiben((b.von.max(1) as f64 * je_linie) as f32, (b.bis as f64 * je_linie) as f32, &b.kurve);
            }
        }
    }

    pub fn zuruecksetzen(&mut self) {
        if let Some(k) = &mut self.kern {
            k.zuruecksetzen();
        }
    }

    /// Darf der Stille-Schnellpfad die spektrale Stufe überspringen?
    #[inline]
    pub fn stille_bereit(&self) -> bool {
        let Some(k) = &self.kern else {
            return true;
        };
        for (b, e) in k.baender.iter().zip(&self.einstellungen) {
            if b.regelt || b.anzeige_db != 0.0 {
                return false;
            }
            if e.aktiv() && b.schluessel != Some(e.kurven_schluessel()) {
                return false;
            }
        }
        true
    }

    /// Sind alle spektralen Bandregelungen abgeklungen (für Übergang in den Stille-Schnellpfad)?
    pub fn zustand_still(&self) -> bool {
        let Some(k) = &self.kern else {
            return true;
        };
        k.baender.iter().all(|b| {
            !b.regelt
                && b.anzeige_db == 0.0
                && (b.von > b.bis || b.betrag[b.von..=b.bis].iter().all(|&v| v == 0.0))
        })
    }

    /// Leert die Signal- und Überlappungsringe in der Stille (bewahrt `pos`, `zaehler`, `auto`, Kurven).
    pub fn leise_leeren(&mut self) {
        let Some(k) = &mut self.kern else { return };
        for ring in k.ein.iter_mut().chain(&mut k.eigen).chain(&mut k.seite).chain(&mut k.aus) {
            ring.fill(0.0);
        }
    }

    /// O(1)-Fortschritt über `n` stille Samples bei leeren Ringen und ruhender Regelung.
    #[inline]
    pub fn vorruecken_stille(&mut self, n: usize, seite_da: bool) {
        let Some(k) = &mut self.kern else { return };
        if n == 0 {
            return;
        }
        k.seite_da = seite_da;
        k.pos = (k.pos + n) % k.n;
        let gesamt = k.zaehler + n;
        let rahmen = gesamt / k.schritt;
        k.zaehler = gesamt % k.schritt;
        if rahmen > 0 {
            let dt = k.schritt as f64 / self.abtastrate;
            for (b, e) in k.baender.iter_mut().zip(&self.einstellungen) {
                if !e.aktiv() || b.von > b.bis {
                    continue;
                }
                if e.schwelle_auto {
                    b.auto.vorruecken_stille(rahmen, dt, -200.0);
                    b.schwelle_db = b.auto.schwelle_mit_boden_db(e.dynamik_db, AUTO_BODEN_DB);
                } else {
                    b.schwelle_db = e.schwelle_db;
                }
                b.pegel_db = -200.0;
                if k.anzeigen {
                    b.kurve.fill(0.0);
                    b.kurve_neu = true;
                }
            }
        }
    }

    /// Ein Stück rechnen (hinter den Bändern, an Ort und Stelle). `eigen`: Eingang des EQ vor
    /// allen Bändern; `sidechain`: externe Quelle, wenn eine anliegt. Ohne `eigen` hört die
    /// Stufe auf ihren eigenen Eingang.
    #[inline]
    pub fn rechnen(&mut self, l: &mut [f64], r: &mut [f64], eigen: Option<(&[f64], &[f64])>, sidechain: Option<(&[f64], &[f64])>) {
        let Some(k) = &mut self.kern else { return };
        let n = k.n;
        k.seite_da = sidechain.is_some();
        for i in 0..l.len().min(r.len()) {
            let pos = k.pos;
            let (xl, xr) = (l[i], r[i]);
            // was vor einem Fenster hereinkam, geht jetzt hinaus: verzögerter Eingang plus Änderung
            l[i] = k.ein[0][pos] + k.aus[0][pos];
            r[i] = k.ein[1][pos] + k.aus[1][pos];
            k.aus[0][pos] = 0.0;
            k.aus[1][pos] = 0.0;
            k.ein[0][pos] = xl;
            k.ein[1][pos] = xr;
            let (el, er) = eigen.map_or((xl, xr), |(a, b)| (a[i], b[i]));
            k.eigen[0][pos] = el;
            k.eigen[1][pos] = er;
            let (sl, sr) = sidechain.map_or((0.0, 0.0), |(a, b)| (a[i], b[i]));
            k.seite[0][pos] = sl;
            k.seite[1][pos] = sr;
            k.pos = if pos + 1 == n { 0 } else { pos + 1 };
            k.zaehler += 1;
            if k.zaehler == k.schritt {
                k.zaehler = 0;
                k.rahmen(&self.einstellungen, self.skalierung, self.abtastrate);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// Stufe mit einem spektralen Band auf Platz 0: Glocke 1 kHz, Q 1 am Vorbild.
    fn stufe(fs: f64, dynamik: f64, schwelle: f64, mehr: impl Fn(&mut Stufe)) -> Stufe {
        use eq_param::*;
        let mut s = Stufe::neu(fs);
        s.parameter(0, BENUTZT, 1.0);
        s.parameter(0, FREQUENZ, 1000.0);
        s.parameter(0, Q, 1.0 / std::f64::consts::SQRT_2);
        s.parameter(0, DYNAMIK, dynamik);
        s.parameter(0, SCHWELLE, schwelle);
        s.parameter(0, SCHWELLE_AUTO, 0.0);
        s.parameter_ext(0, DYN_MODUS, 2.0);
        s.parameter_ext(0, SPEKTRAL_NEIGUNG, 0.0);
        mehr(&mut s);
        s.einrasten(1.0);
        s
    }

    /// Signal in Blöcken der Größe `block` durch die Stufe; liefert den linken Ausgang.
    fn durch(s: &mut Stufe, x: &[f64], block: usize) -> Vec<f64> {
        let (mut l, mut r) = (x.to_vec(), x.to_vec());
        for (a, b) in l.chunks_mut(block).zip(r.chunks_mut(block)) {
            // in Stücken von höchstens 16 wie im EQ
            for (c, d) in a.chunks_mut(16).zip(b.chunks_mut(16)) {
                s.rechnen(c, d, None, None);
            }
        }
        l
    }

    fn ton(f: f64, db: f64, n: usize, fs: f64) -> Vec<f64> {
        let a = 10f64.powf(db / 20.0);
        (0..n).map(|i| a * (TAU * f * i as f64 / fs).sin()).collect()
    }

    /// Spitze des Tons `f` in dB im Stück `x` (ganze Perioden vorausgesetzt).
    fn pegel(x: &[f64], f: f64, fs: f64) -> f64 {
        let (mut s, mut c) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let w = TAU * f * i as f64 / fs;
            s += v * w.sin();
            c += v * w.cos();
        }
        20.0 * (2.0 * s.hypot(c) / x.len() as f64).log10()
    }

    #[test]
    fn ohne_spektrales_band_gibt_es_die_stufe_nicht() {
        let mut s = Stufe::neu(48_000.0);
        s.einrasten(1.0);
        assert!(s.ruht());
        assert_eq!(s.latenz(), 0);
        let x = ton(1000.0, -6.0, 1000, 48_000.0);
        assert_eq!(durch(&mut s, &x, 64), x);
        // dynamisch, aber im Modus „Band“: keine Stufe
        let s = stufe(48_000.0, -12.0, -40.0, |s| s.parameter_ext(0, eq_param::DYN_MODUS, 1.0));
        assert!(s.ruht());
        // spektral ohne Dynamik oder ausgeschaltet: keine Stufe
        assert!(stufe(48_000.0, 0.0, -40.0, |_| {}).ruht());
        assert!(stufe(48_000.0, -12.0, -40.0, |s| s.parameter(0, eq_param::AN, 0.0)).ruht());
    }

    #[test]
    fn latenz_ist_ein_fenster_und_unter_der_schwelle_bleibt_alles_bit_fuer_bit() {
        use EqAufloesung::*;
        for (fs, wahl, soll) in [(48_000.0, Niedrig, 2048), (48_000.0, Mittel, 4096), (44_100.0, Hoch, 8192), (48_000.0, Maximal, 8192), (96_000.0, Mittel, 8192), (192_000.0, Niedrig, 8192)] {
            let mut s = stufe(fs, -12.0, -40.0, |s| s.aufloesung(wahl));
            assert_eq!(s.latenz(), soll, "{fs} Hz, Auflösung {wahl:?}");
            // Rauschen weit unter der Schwelle: der Ausgang ist der Eingang, um die Latenz verzögert
            let mut z = 12345u64;
            let x: Vec<f64> = (0..3 * soll)
                .map(|_| {
                    z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    ((z >> 33) as f64 / (1u64 << 31) as f64 - 0.5) * 1e-4
                })
                .collect();
            let y = durch(&mut s, &x, 480);
            assert!(y[..soll].iter().all(|v| *v == 0.0));
            assert_eq!(&y[soll..], &x[..2 * soll], "{fs} Hz: nicht Bit für Bit");
        }
    }

    #[test]
    fn ein_ton_ueber_der_schwelle_wird_wie_am_vorbild_abgesenkt() {
        let fs = 48_000.0;
        // Referenz `s1_kennlinie_dichte_50`: Pegel → Verstärkung (Schwelle −40 dBFS, Dynamik −12 dB)
        for (pegel_db, soll) in [(-44.0, 0.0), (-36.0, -3.40), (-32.0, -7.40), (-28.0, -11.39), (-20.0, -12.0), (0.0, -12.0)] {
            let mut s = stufe(fs, -12.0, -40.0, |_| {});
            let x = ton(1000.0, pegel_db, 96_000, fs);
            let y = durch(&mut s, &x, 256);
            let g = pegel(&y[48_000..96_000], 1000.0, fs) - pegel_db;
            assert!((g - soll).abs() < 0.9, "{pegel_db} dBFS: {g:.2} dB statt {soll}");
            assert!((s.versatz_db(0) - g).abs() < 0.3, "Anzeige {} bei {g}", s.versatz_db(0));
        }
        // Anhebung: +12 dB
        let mut s = stufe(fs, 12.0, -40.0, |_| {});
        let y = durch(&mut s, &ton(1000.0, -20.0, 96_000, fs), 256);
        assert!((pegel(&y[48_000..], 1000.0, fs) + 20.0 - 12.0).abs() < 0.2);
        // Skalierung der Gains wirkt auch hier
        let mut s = stufe(fs, -12.0, -40.0, |_| {});
        s.takt(0.5);
        let y = durch(&mut s, &ton(1000.0, -20.0, 96_000, fs), 256);
        assert!((pegel(&y[48_000..], 1000.0, fs) + 20.0 + 6.0).abs() < 0.2);
    }

    /// Verstärkung des Tons bei 1 kHz (−10 dBFS, 30 dB über der Schwelle) und eines Nebentons
    /// (12 dB unter der Schwelle) im Abstand `abstand` Hz.
    fn mit_nebenton(abstand: f64, dichte: f64) -> (f64, f64) {
        let fs = 48_000.0;
        let mut s = stufe(fs, -12.0, -40.0, |s| s.parameter_ext(0, eq_param::SPEKTRAL_DICHTE, dichte));
        let n = 96_000;
        let x: Vec<f64> = ton(1000.0, -10.0, n, fs).iter().zip(ton(1000.0 + abstand, -52.0, n, fs)).map(|(a, b)| a + b).collect();
        let y = durch(&mut s, &x, 256);
        (pegel(&y[48_000..], 1000.0, fs) + 10.0, pegel(&y[48_000..], 1000.0 + abstand, fs) + 52.0)
    }

    #[test]
    fn nur_die_umgebung_des_lauten_tons_wird_geregelt() {
        // Referenz `s_neben_dichte_50_pegel_m10`: ±50 Hz −9,9 dB, ±150 Hz und weiter 0 dB
        let (haupt, nah) = mit_nebenton(50.0, 0.5);
        assert!((haupt + 12.0).abs() < 0.3 && nah < -8.0, "50 Hz daneben: {haupt:.2} / {nah:.2}");
        for abstand in [-300.0, -200.0, 200.0, 300.0] {
            let (haupt, fern) = mit_nebenton(abstand, 0.5);
            assert!((haupt + 12.0).abs() < 0.3 && fern.abs() < 1.0, "{abstand} Hz daneben: {haupt:.2} / {fern:.2}");
        }
        // Dichte: 0 % regelt breit (±100 Hz noch mit), 100 % schmal (±100 Hz nicht mehr)
        assert!(mit_nebenton(100.0, 0.0).1 < -8.0, "Dichte 0 %: {:?}", mit_nebenton(100.0, 0.0));
        assert!(mit_nebenton(100.0, 1.0).1.abs() < 1.5, "Dichte 100 %: {:?}", mit_nebenton(100.0, 1.0));
        assert!(mit_nebenton(-30.0, 1.0).1 < -8.0);
        // der Rand liegt unter dem Ton näher als darüber (Referenz `s_neben_dichte_*_pegel_m10`):
        // Dichte 0 %: −100 Hz und +150 Hz noch mit, −150 Hz und +200 Hz nicht mehr; Dichte 75 %:
        // +100 Hz noch mit, −100 Hz nicht mehr; Dichte 50 %: ±70 Hz mit, −100 Hz nicht mehr
        for (dichte, abstand, mit) in [(0.0, -100.0, true), (0.0, 150.0, true), (0.0, -150.0, false), (0.0, 200.0, false), (0.75, 100.0, true), (0.75, -100.0, false), (0.5, -70.0, true), (0.5, 70.0, true), (0.5, -100.0, false), (1.0, 50.0, true), (1.0, -70.0, false)] {
            let nah = mit_nebenton(abstand, dichte).1;
            assert_eq!(nah < -6.0, mit, "Dichte {dichte}, {abstand} Hz daneben: {nah:.2} dB");
        }
        assert_eq!(rand_hz(0.5, 1000.0, false), (92.0, 90.0));
        assert_eq!(rand_hz(0.0, 1000.0, false), (135.0, 162.0));
        let (unter, ueber) = rand_hz(0.5, 250.0, false);
        assert!((unter - 54.7).abs() < 0.5 && (ueber - 53.5).abs() < 0.5);
        assert!((rand_hz(0.5, 1000.0, true).1 - 144.0).abs() < 0.5);
    }

    #[test]
    fn gewicht_des_bands_und_des_ausloesers_wie_gemessen() {
        let fs = 48_000.0;
        // Referenz `s_gewicht_q1_*`: lauter Ton (0 dBFS) neben der Mitte → Gewicht mal 12 dB
        for (f, soll) in [(300.0, 0.0), (500.0, -3.81), (800.0, -9.46), (1200.0, -10.14), (2000.0, -3.81), (3000.0, -1.78), (4000.0, 0.0)] {
            let mut s = stufe(fs, -12.0, -40.0, |_| {});
            let y = durch(&mut s, &ton(f, 0.0, 96_000, fs), 256);
            let g = pegel(&y[48_000..], f, fs);
            assert!((g - soll).abs() < 0.5, "{f} Hz: {g:.2} dB statt {soll}");
        }
        assert_eq!((gewicht(0.1), gewicht(0.206), gewicht(1.0), gewicht(2.0)), (0.0, 0.0, 1.0, 1.0));
        assert!((gewicht(0.5) - 0.339).abs() < 0.01);
        // Neigung: bei 4 kHz löst ein Ton 6 dB früher aus (Referenz `s4_neigung_*`, Q 0,3)
        let messen = |neigung: f64, pegel_db: f64| {
            let mut s = stufe(fs, -12.0, -40.0, |s| {
                s.parameter(0, eq_param::Q, 0.3 / std::f64::consts::SQRT_2);
                s.parameter_ext(0, eq_param::SPEKTRAL_NEIGUNG, neigung);
            });
            let y = durch(&mut s, &ton(4000.0, pegel_db, 96_000, fs), 256);
            pegel(&y[48_000..], 4000.0, fs) - pegel_db
        };
        assert!(messen(0.0, -37.0).abs() < 0.05 && messen(1.0, -37.0) < -1.0, "{} / {}", messen(0.0, -37.0), messen(1.0, -37.0));
        // Filter des Auslösers: Bandpass 0 dB in der Mitte, Tief- und Hochpass 0 dB im Durchlass
        assert!(filter_db(0, 1000.0, 1000.0, 1.07).abs() < 1e-9);
        assert!((filter_db(0, 500.0, 1000.0, 1.073) + 5.55).abs() < 0.05);
        assert!(filter_db(1, 10.0, 1000.0, 0.76).abs() < 0.01 && filter_db(2, 20_000.0, 1000.0, 0.76).abs() < 0.02);
        assert!((filter_db(1, 2000.0, 1000.0, 0.757) + 12.04).abs() < 0.1);
    }

    #[test]
    fn blockgroesse_aendert_nichts_und_unsinn_schadet_nicht() {
        let fs = 48_000.0;
        let n = 30_000;
        let x: Vec<f64> = ton(1000.0, -15.0, n, fs).iter().zip(ton(1700.0, -30.0, n, fs)).enumerate().map(|(i, (a, b))| (a + b) * if (i / 6000) % 2 == 0 { 1.0 } else { 0.05 }).collect();
        let mut bezug = stufe(fs, -12.0, -40.0, |_| {});
        let y = durch(&mut bezug, &x, 512);
        for block in [1, 7, 64, 480, 4096] {
            let mut s = stufe(fs, -12.0, -40.0, |_| {});
            assert_eq!(durch(&mut s, &x, block), y, "Blockgröße {block}");
        }
        // zurücksetzen: wie neu
        bezug.zuruecksetzen();
        assert_eq!(durch(&mut bezug, &x, 512), y);
        // Parameter außerhalb aller Bänder und unbekannte Parameter
        let mut s = stufe(fs, -12.0, -40.0, |_| {});
        s.parameter(99, eq_param::GAIN, 1.0);
        s.parameter_ext(99, eq_param::DYN_MODUS, 2.0);
        s.parameter(0, 15, 3.0);
        s.aufloesung(EqAufloesung::Hoch);
        assert_eq!(s.latenz(), 4096, "die Auflösung wirkt erst beim nächsten Anlegen");
    }

    #[test]
    fn mitte_seite_und_sidechain() {
        let fs = 48_000.0;
        let n = 96_000;
        // Band auf der Seite: ein Ton nur links (Mitte und Seite gleich laut, je −26 dBFS)
        let mut s = stufe(fs, -12.0, -40.0, |s| s.parameter(0, eq_param::KANAL, 4.0));
        let x = ton(1000.0, -20.0, n, fs);
        let (mut l, mut r) = (x.clone(), vec![0.0; n]);
        for (a, b) in l.chunks_mut(16).zip(r.chunks_mut(16)) {
            s.rechnen(a, b, None, None);
        }
        // Seite um 12 dB leiser, Mitte unverändert: L = M + S, R = M − S
        let (pl, pr) = (pegel(&l[48_000..], 1000.0, fs), pegel(&r[48_000..], 1000.0, fs));
        let k = 10f64.powf(-12.0 / 20.0);
        assert!((pl - (-20.0 + 20.0 * (0.5 * (1.0 + k)).log10())).abs() < 0.2, "links {pl}");
        assert!((pr - (-20.0 + 20.0 * (0.5 * (1.0 - k)).log10())).abs() < 0.2, "rechts {pr}");
        // Sidechain löst aus, das eigene (leise) Signal wird abgesenkt
        let mut s = stufe(fs, -12.0, -40.0, |s| s.parameter(0, eq_param::DYN_QUELLE, 1.0));
        let leise = ton(1000.0, -60.0, n, fs);
        let laut = ton(1000.0, -10.0, n, fs);
        let (mut l, mut r) = (leise.clone(), leise.clone());
        for ((a, b), q) in l.chunks_mut(16).zip(r.chunks_mut(16)).zip(laut.chunks(16)) {
            s.rechnen(a, b, None, Some((q, q)));
        }
        assert!((pegel(&l[48_000..], 1000.0, fs) + 60.0 + 12.0).abs() < 0.3);
        assert_eq!(s.braucht_quellen().flatten().collect::<Vec<_>>(), vec![DynQuelle::Sidechain]);
        // ohne Sidechain hört das Band auf das eigene Signal: nichts
        let mut s = stufe(fs, -12.0, -40.0, |s| s.parameter(0, eq_param::DYN_QUELLE, 1.0));
        assert!((pegel(&durch(&mut s, &leise, 256)[48_000..], 1000.0, fs) + 60.0).abs() < 0.01);
    }
}
