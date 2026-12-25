//! Klangfärbung des Kanal-EQ (OSY-59): „Sauber“, „Dezent“, „Warm“
//! ([`osynth_modell::EqCharakter`]; die Vorbilder heißen Clean, Subtle, Warm).
//!
//! # Was am Vorbild gemessen ist (M)
//! Obertöne bei 50, 100, 1000 und 5000 Hz, −36 … 0 dBFS, ohne Band und mit Bändern
//! (`docs/messungen/messplatz/q1-eq-filter-phase/bericht.md`):
//!
//! * **Clean:** nichts (Klirr unter −170 dB), Latenz 0.
//! * **Subtle:** bis −6 dBFS nichts Messbares (unter −110 dBc). Bei 0 dBFS im Bass (50 und
//!   100 Hz) setzen 2. bis 5. Harmonische gemeinsam bei rund −45 dBc ein, bei 1 kHz erst bei
//!   −92 dBc, bei 5 kHz gar nicht; mit +6 dBFS bei 5 kHz dann −33 dBc. Gerade und ungerade etwa
//!   gleich stark. Das ist eine Begrenzung, die fast erst an der Vollaussteuerung greift, eine
//!   Polarität früher trifft als die andere und den Bass eher als die Höhen (wie der Kern
//!   eines Übertragers, dessen Fluss mit fallender Frequenz steigt).
//! * **Warm:** eine 2. Harmonische, die genau mit dem Pegel wächst (bei 1 kHz −27,9 dBc bei
//!   0 dBFS, −39,9 dBc bei −12 dBFS), unter 100 Hz 6 dB stärker; dazu +0,55 dB Pegel, ein
//!   Hochpass bei 5 Hz und dieselbe Art Begrenzung, aber erst deutlich über 0 dBFS.
//! * Subtle und Warm melden **3 Samples Latenz**, und das ganze Signal läuft dort durch die
//!   Filter der Überabtastung: Die Phase dreht zu den Höhen hin weg (gegen 3 Samples −14° bei
//!   10 kHz, −188° bei 20 kHz), der Betrag bleibt flach. Beide rauschen (rund −105 dBFS).
//!
//! # Was hier gebaut ist
//! Wie beim Vorbild läuft in „Dezent“ und „Warm“ das **ganze Signal** vierfach überabgetastet
//! durch die Stufe, und sie meldet [`osynth_modell::EQ_CHARAKTER_LATENZ`] = 3 Samples:
//!
//! * **Überabtastung:** elliptische Polyphasen-Halbbänder ([`crate::bausteine::ueberabtastung`]),
//!   so entworfen, dass der Rundweg bei tiefen Frequenzen 2,9 Samples braucht (3,0 bei 5 kHz,
//!   3,4 bei 10 kHz; [`halbbaender`]) bei über 100 dB Sperrdämpfung.
//! * **Sättiger** (beide Modi), bei vierfacher Rate neben dem geraden Weg: Vorfilter, Knie-Clipper
//!   mit versetztem Arbeitspunkt (trifft eine Polarität früher: gerade und ungerade
//!   Harmonische), Nachfilter. Gerechnet wird nur die Differenz „Kennlinie minus Gerade“ mit
//!   ADAA erster Ordnung ([`crate::bausteine::saettigung::Adaa1`]); unter dem Knie ist sie
//!   genau 0, die Stufe ist dort linear.
//!   * Das **Vorfilter** bestimmt, ab welchem Pegel eine Frequenz sättigt: Bass angehoben
//!     ([`FLUSS`]; Einsatz bei 50 und 100 Hz 3 bzw. 4,6 dB früher als bei 1 kHz), Höhen leicht
//!     gesenkt ([`HOEHEN_VOR_HZ`]; Einsatz bei 5 kHz 1 dB, bei 10 kHz 1,7 dB später) und eine
//!     Kerbe an der Nyquist-Frequenz ([`KERBE_GUETE`]).
//!   * Das **Nachfilter** nimmt die Bassanhebung genau zurück, aber nicht die Höhensenkung:
//!     Die Obertöne des Vorbilds fallen zu den Höhen hin ([`HOEHEN_NACH_HZ`]). Dazu dieselbe
//!     Kerbe.
//!   * **Wozu die Kerbe:** Ein Halbband ist bei der Nyquist-Frequenz erst 3 dB unten. Ein Ton
//!     knapp darunter schwebt deshalb hinter dem Hochtasten mit seinem Spiegelbild und hätte
//!     den Sättiger schon bei Vollaussteuerung getroffen (gemessen: −56 dBc Aliasing bei
//!     23,5 kHz; mit Kerbe am Messboden). Hinter dem Sättiger nimmt sie die Obertöne zwischen
//!     20 und 28 kHz weg, die das letzte Halbband sonst zurückspiegelt.
//! * **Warm** zusätzlich: Quadrat des Signals (2. Harmonische), davor ein Tiefen-Shelf
//!   ([`WARM_BASS`]), dahinter ein Hochpass bei 5 Hz gegen den Gleichanteil. Dazu +0,55 dB.
//!   Das Quadrat verdoppelt die Bandbreite und nicht mehr. Davor steht deshalb ein steiler
//!   Tiefpass bei gut einem Fünftel der Abtastrate ([`WARM_QUADRAT_BAND`]): Was er durchlässt,
//!   bleibt quadriert unter der halben Abtastrate, das Quadrat ist ohne Überabtastung frei von
//!   Aliasing. Töne über 10 kHz bekommen damit keine 2. Harmonische; sie läge über 20 kHz.
//!
//! „Sauber“ hat keine Stufe und keine Latenz. Ob ein Gerät färbt, steht deshalb für seine
//! Lebensdauer fest ([`Charakter::einrichten`]); der Wechsel von und zu „Sauber“ ändert die
//! Latenz, und die Engine baut den Graphen neu. Zwischen „Dezent“ und „Warm“ gleitet die Stufe
//! im Lauf.
//!
//! Alle Zahlen sind an zwei Pegelreihen des Vorbilds angepasst (51 Hz bis 10 kHz, in
//! 1-dB-Schritten bis +6,5 dBFS am Ausgang, ohne Band und mit +6 dB davor): Verstärkung auf
//! 0,1 dB, 2. und 3. Harmonische meist auf 1 bis 3 dB. (A) Angenommen: dass die Eckfrequenzen
//! in Hz feststehen (gemessen ist nur bei 48 kHz) und die Bauform der Filter (je erster Ordnung).
//! Bewusst **nicht** nachgebaut: das Rauschen des Vorbilds (rund −105 dBFS), sein Hochpass bei
//! 5 Hz auf dem ganzen Signal in „Warm“ (hier nur auf dem Quadrat) und dass in „Warm“ ein Band
//! mit viel Gain die Sättigung früher auslöst (Bericht).
use crate::bausteine::glaettung::Rampe;
use crate::bausteine::filter::{Art, Entwerfer, Kaskade, Q0, Vorgabe};
use crate::bausteine::saettigung::{Adaa1, Kennlinie, KnieClip};
use crate::bausteine::ueberabtastung::{Halbband, Hoch2, Runter2};
use osynth_modell::EqCharakter;
use std::f64::consts::PI;

/// Zeit, in der die Stufe zwischen „Dezent“ und „Warm“ gleitet
pub const BLENDE_S: f64 = 0.010;
/// Vorfilter, Bass: Tiefen-Shelf als (Eckfrequenz in Hz, Anhebung in dB) für „Dezent“ und „Warm“,
/// auf 1 bei 1 kHz normiert. (M) Um so viel früher setzt die Sättigung des Vorbilds im Bass ein;
/// das Nachfilter nimmt die Anhebung genau zurück.
pub const FLUSS: [(f64, f64); 2] = [(320.3, 3.617), (206.2, 5.163)];
/// Vorfilter, Höhen: Pol und Nullstelle in Hz (eine Senke von 1,9 dB). (M) Mit der Kerbe
/// zusammen setzt die Sättigung bei 5 kHz 1 dB, bei 10 kHz 1,7 dB später ein als bei 1 kHz.
pub const HOEHEN_VOR_HZ: (f64, f64) = (12_662.0, 15_835.0);
/// Nachfilter, Höhen: Pol und Nullstelle in Hz (eine Senke von 3,4 dB). (M) Die Obertöne des
/// Vorbilds sind über 2 kHz um so viel schwächer, als es die Kennlinie allein ergäbe.
pub const HOEHEN_NACH_HZ: (f64, f64) = (1_498.0, 2_213.0);
/// Güte der Kerbe an der Nyquist-Frequenz vor und hinter dem Sättiger: −3 dB bei 0,86 und
/// 1,16 · Nyquist, −8 dB bei 0,94 · Nyquist; bei 10 kHz dreht sie die Phase um 9°. (A)
pub const KERBE_GUETE: f64 = 3.0;
/// Warm: Pegel in dB (M)
pub const WARM_PEGEL_DB: f64 = 0.55;
/// Warm: Anteil des Quadrats; bei Vollaussteuerung liegt die 2. Harmonische in den Höhen bei
/// −28,5 dBc (M). Das Vorzeichen ist aus der gemessenen Phasenlage der 2. Harmonischen bestimmt
/// (im Bass +83° zum Grundton; mit positivem Anteil läge sie bei −105°).
pub const WARM_QUADRAT: f64 = -0.0706;
/// Warm: Durchlasskante des Tiefpasses vor dem Quadrat als Anteil der Abtastrate (10,3 kHz bei
/// 48 kHz). Das elliptische Filter der Steilwand ([`crate::bausteine::filter::STEILWAND`]) sperrt
/// ab dem 1,15-fachen mit 90 dB, also unter einem Viertel der Abtastrate. (M) Am Vorbild ist die
/// 2. Harmonische bis zu einem Grundton von 10 kHz gemessen; (A) darüber nicht messbar.
pub const WARM_QUADRAT_BAND: f64 = 0.215;
/// Warm: Tiefen-Shelf vor dem Quadrat als (Eckfrequenz in Hz, Anhebung in dB). (M) Die
/// 2. Harmonische ist bei 50 und 100 Hz 6,6 dB, bei 1 kHz 0,6 dB stärker als in den Höhen.
pub const WARM_BASS: (f64, f64) = (250.0, 3.6);
/// Warm: Hochpass hinter dem Quadrat in Hz (M)
pub const WARM_HOCHPASS_HZ: f64 = 5.0;

/// Die beiden Halbbänder der Stufe (1× ↔ 2× und 2× ↔ 4×). Gewählt, damit der Rundweg die
/// gemeldeten 3 Samples trifft: 2,90 Samples bei tiefen Frequenzen, 3,02 bei 5 kHz, 3,44 bei
/// 10 kHz, 7,3 bei 20 kHz (48 kHz Abtastrate), Sperrdämpfung 106 und 134 dB, Durchlass flach
/// bis 20 kHz (−0,0001 dB). Die Halbbänder der anderen Geräte
/// ([`Halbband::stufe1`]) brauchen 4,3 Samples.
pub fn halbbaender() -> (Halbband, Halbband) {
    (Halbband::neu(4, 0.1), Halbband::neu(4, 0.25))
}

/// Knie-Clipper mit versetztem Arbeitspunkt, als Differenz zur Geraden:
/// `h(v) = T·clip((v + b)/T) − T·clip(b/T) − v`. Im linearen Teil genau 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Saettiger {
    /// Decke `T`
    pub decke: f64,
    /// halbe Breite des Knies, Anteil der Decke
    pub knie: f64,
    /// Versatz `b` des Arbeitspunkts
    pub versatz: f64,
}

impl Saettiger {
    /// (M) An „Subtle“ angepasst (Pegelreihe −9 … 0 dBFS in 1-dB-Schritten bei 51 Hz bis 10 kHz,
    /// mit und ohne +6 dB davor, zusammen mit den Filtern der Stufe): weites Knie, positive
    /// Halbwelle ab 1,015, negative ab 1,40.
    pub const DEZENT: Saettiger = Saettiger { decke: 2.0532, knie: 0.4110, versatz: 0.1946 };
    /// (M) An „Warm“ angepasst (dieselbe Pegelreihe): engeres Knie, negative Halbwelle ab 1,71,
    /// positive ab 3,21. Mit dieser Polarität hebt die 2. Harmonische des Sättigers die des
    /// Quadrats teilweise auf, und sie bleibt wie beim Vorbild über der Vollaussteuerung bei
    /// −20 … −23 dBc stehen.
    pub const WARM: Saettiger = Saettiger { decke: 2.9968, knie: 0.1790, versatz: -0.7473 };

    /// Bis zu diesem Betrag ist die Kennlinie auf beiden Seiten sicher linear.
    pub fn linear_bis(&self) -> f64 {
        (self.decke * (1.0 - self.knie) - self.versatz.abs()) * (1.0 - 1e-9)
    }
}

impl Kennlinie for Saettiger {
    #[inline]
    fn f(&self, v: f64) -> f64 {
        let (t, clip) = (self.decke, KnieClip { knie: self.knie });
        let u = (v + self.versatz) / t;
        if u.abs() <= 1.0 - self.knie {
            return 0.0;
        }
        t * clip.f(u) - t * clip.f(self.versatz / t) - v
    }

    #[inline]
    fn f0(&self, v: f64) -> f64 {
        let (t, clip) = (self.decke, KnieClip { knie: self.knie });
        let u = (v + self.versatz) / t;
        if u.abs() <= 1.0 - self.knie {
            return 0.0;
        }
        let u0 = self.versatz / t;
        t * t * (clip.f0(u) - clip.f0(u0)) - t * clip.f(u0) * v - 0.5 * v * v
    }
}

/// Filter erster Ordnung `(1 + s/ωz) / (1 + s/ωp) · pegel` und sein Kehrwert.
#[derive(Clone, Copy, Debug)]
struct Glied {
    b0: f64,
    inv_b0: f64,
    b1: f64,
    a1: f64,
}

impl Glied {
    fn neu(pol_hz: f64, null_hz: f64, pegel: f64, abtastrate: f64) -> Glied {
        // bilinear, jede Ecke für sich vorverzerrt
        let ecke = |hz: f64| 1.0 / (PI * hz.min(0.49 * abtastrate) / abtastrate).tan();
        let (cz, cp) = (ecke(null_hz), ecke(pol_hz));
        let b0 = pegel * (1.0 + cz) / (1.0 + cp);
        Glied { b0, inv_b0: 1.0 / b0, b1: pegel * (1.0 - cz) / (1.0 + cp), a1: (1.0 - cp) / (1.0 + cp) }
    }

    /// Tiefen-Shelf: unter `eck_hz` um `db` angehoben, bei 1 kHz genau 1.
    fn tiefen_shelf(eck_hz: f64, db: f64, abtastrate: f64) -> Glied {
        let g = 10f64.powf(db / 20.0);
        let roh = Glied::neu(eck_hz, eck_hz * g, g, abtastrate);
        Glied::neu(eck_hz, eck_hz * g, g / roh.betrag(1000.0, abtastrate), abtastrate)
    }

    fn betrag(&self, hz: f64, abtastrate: f64) -> f64 {
        let (sin, cos) = (2.0 * PI * hz / abtastrate).sin_cos();
        (((self.b0 + self.b1 * cos).powi(2) + (self.b1 * sin).powi(2)) / ((1.0 + self.a1 * cos).powi(2) + (self.a1 * sin).powi(2))).sqrt()
    }

    /// Zustand: (letzter Eingang, letzter Ausgang)
    #[inline(always)]
    fn vor(&self, z: &mut (f64, f64), x: f64) -> f64 {
        let y = self.b0 * x + self.b1 * z.0 - self.a1 * z.1;
        *z = (x, y);
        y
    }

    /// der genaue Kehrwert von [`Glied::vor`]
    #[inline(always)]
    fn zurueck(&self, z: &mut (f64, f64), x: f64) -> f64 {
        let y = (x + self.a1 * z.0 - self.b1 * z.1) * self.inv_b0;
        *z = (x, y);
        y
    }
}

/// Kerbe zweiter Ordnung bei einem Achtel der Rate, in der sie läuft: bei vierfacher
/// Überabtastung die Nyquist-Frequenz der Basisrate, bei jeder Abtastrate.
#[derive(Clone, Copy, Debug)]
struct Kerbe {
    b0: f64,
    b1: f64,
    a2: f64,
}

impl Kerbe {
    fn neu(guete: f64) -> Kerbe {
        // bilinear aus (s² + 1) / (s² + s/Q + 1), k = tan(π/8)
        let k = (PI / 8.0).tan();
        let norm = 1.0 / (1.0 + k / guete + k * k);
        Kerbe { b0: (1.0 + k * k) * norm, b1: 2.0 * (k * k - 1.0) * norm, a2: (1.0 - k / guete + k * k) * norm }
    }

    /// transponierte Direktform II; `b2 = b0`, `a1 = b1`
    #[inline(always)]
    fn schritt(&self, z: &mut (f64, f64), x: f64) -> f64 {
        let y = self.b0 * x + z.0;
        z.0 = self.b1 * (x - y) + z.1;
        z.1 = self.b0 * x - self.a2 * y;
        y
    }
}

/// Vierfache Überabtastung hin und zurück mit den Halbbändern der Stufe.
#[derive(Clone, Copy, Debug)]
struct Vierfach {
    hoch_a: Hoch2,
    hoch_b: Hoch2,
    runter_b: Runter2,
    runter_a: Runter2,
}

impl Vierfach {
    fn neu() -> Vierfach {
        let (a, b) = halbbaender();
        Vierfach { hoch_a: Hoch2::neu(a), hoch_b: Hoch2::neu(b), runter_b: Runter2::neu(b), runter_a: Runter2::neu(a) }
    }

    #[inline(always)]
    fn hoch(&mut self, x: f64) -> [f64; 4] {
        let [u0, u1] = self.hoch_a.schritt(x);
        let [v0, v1] = self.hoch_b.schritt(u0);
        let [v2, v3] = self.hoch_b.schritt(u1);
        [v0, v1, v2, v3]
    }

    #[inline(always)]
    fn runter(&mut self, x: [f64; 4]) -> f64 {
        let u0 = self.runter_b.schritt([x[0], x[1]]);
        let u1 = self.runter_b.schritt([x[2], x[3]]);
        self.runter_a.schritt([u0, u1])
    }

    fn beruhigen(&mut self) {
        self.hoch_a.beruhigen();
        self.hoch_b.beruhigen();
        self.runter_b.beruhigen();
        self.runter_a.beruhigen();
    }

    #[inline]
    fn still(&self) -> bool {
        self.hoch_a.still() && self.hoch_b.still() && self.runter_b.still() && self.runter_a.still()
    }
}

/// Zustände eines Kanals; die Filter um den Sättiger laufen bei vierfacher Rate.
#[derive(Clone, Copy, Debug)]
struct Kanal {
    vier: Vierfach,
    kerbe_vor: (f64, f64),
    fluss: (f64, f64),
    hoehen_vor: (f64, f64),
    adaa_dezent: Adaa1,
    adaa_warm: Adaa1,
    hoehen_nach: (f64, f64),
    rueck: (f64, f64),
    kerbe_nach: (f64, f64),
    /// Ob im Nachfilter-Zweig (Sättigungsdifferenz) noch nicht-verschwindende Zustände schwingen.
    rueck_aktiv: bool,
    /// Tiefen-Shelf vor dem Quadrat (Basisrate)
    bass: (f64, f64),
    /// Hochpass hinter dem Quadrat: (letzter Eingang, letzter Ausgang)
    dc: (f64, f64),
}

impl Kanal {
    fn neu() -> Kanal {
        Kanal {
            vier: Vierfach::neu(),
            kerbe_vor: (0.0, 0.0),
            fluss: (0.0, 0.0),
            hoehen_vor: (0.0, 0.0),
            adaa_dezent: Adaa1::default(),
            adaa_warm: Adaa1::default(),
            hoehen_nach: (0.0, 0.0),
            rueck: (0.0, 0.0),
            kerbe_nach: (0.0, 0.0),
            rueck_aktiv: false,
            bass: (0.0, 0.0),
            dc: (0.0, 0.0),
        }
    }

    #[inline]
    fn rueck_beruhigen(&mut self) {
        if self.rueck_aktiv
            && self.hoehen_nach.0.abs() < 1e-24
            && self.hoehen_nach.1.abs() < 1e-24
            && self.rueck.0.abs() < 1e-24
            && self.rueck.1.abs() < 1e-24
            && self.kerbe_nach.0.abs() < 1e-24
            && self.kerbe_nach.1.abs() < 1e-24
        {
            self.hoehen_nach = (0.0, 0.0);
            self.rueck = (0.0, 0.0);
            self.kerbe_nach = (0.0, 0.0);
            self.rueck_aktiv = false;
        }
    }

    #[inline]
    fn still(&self) -> bool {
        let paar = |p: (f64, f64)| p.0.abs() < 1e-18 && p.1.abs() < 1e-18;
        self.vier.still()
            && paar(self.kerbe_vor)
            && paar(self.fluss)
            && paar(self.hoehen_vor)
            && self.adaa_dezent.still()
            && self.adaa_warm.still()
            && !self.rueck_aktiv
            && paar(self.hoehen_nach)
            && paar(self.rueck)
            && paar(self.kerbe_nach)
            && paar(self.bass)
            && paar(self.dc)
    }
}

/// Die Färbungsstufe für zwei Kanäle.
pub struct Charakter {
    /// Das Gerät färbt („Dezent“ oder „Warm“); steht nach [`Charakter::einrichten`] fest
    aktiv: bool,
    /// 0 = „Dezent“, 1 = „Warm“; gleitet beim Umschalten, je Sample
    warm: Rampe,
    /// Vorberechneter Pegel-Faktor für „Warm“ (`10^(WARM_PEGEL_DB / 20)`)
    warm_pegel: f64,
    /// Bass des Vorfilters für „Dezent“ und „Warm“; beim Gleiten zwischen beiden gemischt
    fluss: [Glied; 2],
    hoehen_vor: Glied,
    hoehen_nach: Glied,
    kerbe: Kerbe,
    /// Quadrat („Warm“), bei der Basisrate: Tiefen-Shelf, Tiefpass, Hochpass dahinter
    bass: Glied,
    quadrat_tiefpass: Kaskade,
    dc_r: f64,
    /// Das Quadrat lief im letzten Stück mit (sonst beginnen seine Filter beim nächsten Mal neu)
    quadrat_lief: bool,
    kanaele: [Kanal; 2],
}

/// So viele Samples rechnet [`Charakter::rechnen`] am Stück (Puffer auf dem Stapel).
const STUECK: usize = 64;

impl Charakter {
    pub fn neu(abtastrate: f64) -> Charakter {
        // alle Filter der Stufe laufen bei vierfacher Rate
        let rate = 4.0 * abtastrate;
        let bass = 10f64.powf(WARM_BASS.1 / 20.0);
        Charakter {
            aktiv: false,
            warm: Rampe::neu(0.0, BLENDE_S, abtastrate),
            warm_pegel: 10f64.powf(WARM_PEGEL_DB / 20.0),
            fluss: FLUSS.map(|(hz, db)| Glied::tiefen_shelf(hz, db, rate)),
            hoehen_vor: Glied::neu(HOEHEN_VOR_HZ.0, HOEHEN_VOR_HZ.1, 1.0, rate),
            hoehen_nach: Glied::neu(HOEHEN_NACH_HZ.0, HOEHEN_NACH_HZ.1, 1.0, rate),
            kerbe: Kerbe::neu(KERBE_GUETE),
            bass: Glied::neu(WARM_BASS.0, WARM_BASS.0 * bass, bass, abtastrate),
            quadrat_tiefpass: {
                let mut tiefpass = Kaskade::neu();
                tiefpass.setzen(&Entwerfer::ohne_korrektur(abtastrate).satz(&Vorgabe::form(Art::Tiefpass, WARM_QUADRAT_BAND * abtastrate, 0.0, Q0, 12, true)));
                tiefpass
            },
            dc_r: 1.0 - 2.0 * PI * WARM_HOCHPASS_HZ / abtastrate,
            quadrat_lief: false,
            kanaele: [Kanal::neu(); 2],
        }
    }

    /// Einmal vor dem ersten Block: Färbt dieses Gerät? Danach steht es (und die Latenz) fest.
    pub fn einrichten(&mut self, art: EqCharakter) {
        self.aktiv = art != EqCharakter::Sauber;
        self.warm.setzen(if art == EqCharakter::Warm { 1.0 } else { 0.0 });
    }

    /// Gewünschten Modus setzen. Zwischen „Dezent“ und „Warm“ gleitet die Stufe; den Wechsel
    /// von und zu „Sauber“ nimmt ein laufendes Gerät nicht an (er ändert die Latenz).
    pub fn ziel(&mut self, art: EqCharakter) {
        if self.aktiv && art != EqCharakter::Sauber {
            self.warm.ziel(if art == EqCharakter::Warm { 1.0 } else { 0.0 });
        }
    }

    /// Sofort im gewünschten Modus, ohne Gleiten.
    pub fn einrasten(&mut self) {
        self.warm.einrasten();
        self.zuruecksetzen();
    }

    pub fn zuruecksetzen(&mut self) {
        self.kanaele = [Kanal::neu(); 2];
        self.quadrat_tiefpass.zuruecksetzen();
        self.quadrat_lief = false;
    }

    /// Latenz der Stufe in Samples.
    pub fn latenz(&self) -> usize {
        if self.aktiv { osynth_modell::EQ_CHARAKTER_LATENZ } else { 0 }
    }

    /// Tut die Stufe gar nichts (Gerät im Modus „Sauber“)?
    #[inline]
    pub fn ruht(&self) -> bool {
        !self.aktiv
    }

    /// Gleitet gerade die Blende zwischen „Dezent“ und „Warm“?
    #[inline]
    pub fn gleitet(&self) -> bool {
        self.aktiv && self.warm.laeuft()
    }

    /// Sind alle internen Filter- und Überabtastungszustände unter `1e-18`?
    #[inline]
    pub fn still(&self) -> bool {
        !self.aktiv
            || (self.quadrat_tiefpass.still() && self.kanaele[0].still() && self.kanaele[1].still())
    }

    /// Leert alle Signalzustände (bewahrt Modus und Rampe).
    pub fn leise_leeren(&mut self) {
        if self.aktiv {
            self.kanaele = [Kanal::neu(); 2];
            self.quadrat_tiefpass.zuruecksetzen();
        }
    }

    /// Zwei Kanäle an Ort und Stelle rechnen.
    pub fn rechnen(&mut self, l: &mut [f64], r: &mut [f64]) {
        if !self.aktiv {
            return;
        }
        let n = l.len().min(r.len());
        let warm_pegel = self.warm_pegel;
        let (kerbe, hoehen_vor, hoehen_nach, bass, dc_r) = (self.kerbe, self.hoehen_vor, self.hoehen_nach, self.bass, self.dc_r);
        let mut start = 0;
        while start < n {
            let ende = (start + STUECK).min(n);
            // Anteil von „Warm“ je Sample und der Eingang des Quadrats (Bass angehoben)
            let (mut anteil, mut ql, mut qr) = ([0.0; STUECK], [0.0; STUECK], [0.0; STUECK]);
            let mut warm_dabei = false;
            for i in start..ende {
                let w = self.warm.weiter();
                anteil[i - start] = w;
                if w > 0.0 && !warm_dabei {
                    warm_dabei = true;
                    if !self.quadrat_lief {
                        // „Warm“ beginnt (wieder): Die Filter des Quadrats fangen neu an
                        self.quadrat_tiefpass.zuruecksetzen();
                        for kanal in &mut self.kanaele {
                            (kanal.bass, kanal.dc) = ((0.0, 0.0), (0.0, 0.0));
                        }
                        self.quadrat_lief = true;
                    }
                }
                let pegel = 1.0 + (warm_pegel - 1.0) * w;
                // Bass des Vorfilters je Modus; beim Gleiten die Koeffizienten gemischt (hin und
                // zurück dieselben, also weiter genau Kehrwerte)
                let [d, wm] = self.fluss;
                let fluss = if w == 0.0 {
                    d
                } else if w == 1.0 {
                    wm
                } else {
                    let b0 = d.b0 + (wm.b0 - d.b0) * w;
                    Glied { b0, inv_b0: 1.0 / b0, b1: d.b1 + (wm.b1 - d.b1) * w, a1: d.a1 + (wm.a1 - d.a1) * w }
                };
                for (k, (kanal, x)) in self.kanaele.iter_mut().zip([&mut l[i], &mut r[i]]).enumerate() {
                    let xg = *x * pegel;
                    if warm_dabei {
                        let b = bass.vor(&mut kanal.bass, xg);
                        if k == 0 {
                            ql[i - start] = b;
                        } else {
                            qr[i - start] = b;
                        }
                    }
                    // das ganze Signal vierfach überabgetastet; daneben, was der Sättiger
                    // hinzufügt (unter dem Knie genau 0)
                    let mut z = kanal.vier.hoch(xg);
                    for s in &mut z {
                        let v = kerbe.schritt(&mut kanal.kerbe_vor, *s);
                        let v = hoehen_vor.vor(&mut kanal.hoehen_vor, fluss.vor(&mut kanal.fluss, v));
                        let dezent = if w < 1.0 { kanal.adaa_dezent.schritt(&Saettiger::DEZENT, v) } else { 0.0 };
                        let warm = if w > 0.0 { kanal.adaa_warm.schritt(&Saettiger::WARM, v) } else { 0.0 };
                        let differenz = dezent + (warm - dezent) * w;
                        if differenz != 0.0 || kanal.rueck_aktiv {
                            kanal.rueck_aktiv = true;
                            let zusatz = fluss.zurueck(&mut kanal.rueck, hoehen_nach.vor(&mut kanal.hoehen_nach, differenz));
                            *s += kerbe.schritt(&mut kanal.kerbe_nach, zusatz);
                        }
                    }
                    *x = kanal.vier.runter(z);
                }
            }
            if warm_dabei {
                // zweite Harmonische: Quadrat des bandbegrenzten Signals, ohne Gleichanteil
                let m = ende - start;
                self.quadrat_tiefpass.prozess_stereo(&mut ql[..m], &mut qr[..m]);
                for (kanal, (q, aus)) in self.kanaele.iter_mut().zip([(&ql, &mut l[start..ende]), (&qr, &mut r[start..ende])]) {
                    for j in 0..m {
                        let quadrat = WARM_QUADRAT * q[j] * q[j];
                        let y = quadrat - kanal.dc.0 + dc_r * kanal.dc.1;
                        kanal.dc = (quadrat, y);
                        aus[j] += y * anteil[j];
                    }
                }
            } else {
                self.quadrat_lief = false;
            }
            start = ende;
        }
        // winzige Zustände der Halbbänder und des Rückwegs nicht ewig ausklingen lassen
        for kanal in &mut self.kanaele {
            kanal.vier.beruhigen();
            kanal.rueck_beruhigen();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bausteine::ueberabtastung::gruppenlaufzeit_iir;

    #[test]
    fn saettiger_ist_im_linearen_teil_genau_null_und_stetig() {
        for s in [Saettiger::DEZENT, Saettiger::WARM] {
            let g = s.linear_bis();
            assert!(g > 1.0 && g < 2.0, "{g}");
            for i in -1000..=1000 {
                let v = g * i as f64 / 1000.0;
                assert_eq!((s.f(v), s.f0(v)), (0.0, 0.0), "{v}");
            }
            // stetig, begrenzt, Stammfunktion passt zur Kennlinie
            let mut vor = (s.f(-6.0), s.f0(-6.0));
            let d = 1e-4;
            for i in 1..=120_000 {
                let v = -6.0 + d * i as f64;
                let jetzt = (s.f(v), s.f0(v));
                assert!((jetzt.0 - vor.0).abs() < 2.0 * d, "Sprung der Kennlinie bei {v}");
                assert!(((jetzt.1 - vor.1) / d - 0.5 * (jetzt.0 + vor.0)).abs() < 1e-6, "Stammfunktion bei {v}");
                vor = jetzt;
            }
            // weit über der Decke: Ausgang = Decke − Versatz, also h = Decke − Arbeitspunkt − v
            // weit über der Decke steht der Ausgang; die eine Polarität reicht weiter als die andere
            let (oben, unten) = (s.f(50.0) + 50.0, -(s.f(-50.0) - 50.0));
            assert!(oben.min(unten) > 0.9 && oben.max(unten) < 2.0 * s.decke, "{oben} {unten}");
            assert!((oben - unten).abs() > 0.2 && (oben + unten - 2.0 * s.decke).abs() < 1e-9, "{oben} {unten}");
        }
    }

    #[test]
    fn glied_und_kehrwert_heben_sich_auf() {
        let g = Glied::neu(250.0, 500.0, 2.0, 48_000.0);
        let (mut a, mut b) = ((0.0, 0.0), (0.0, 0.0));
        let mut zustand = 1u64;
        for _ in 0..5000 {
            zustand = zustand.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let x = (zustand >> 11) as f64 / (1u64 << 52) as f64 - 1.0;
            let y = g.zurueck(&mut b, g.vor(&mut a, x));
            assert!((y - x).abs() < 1e-12);
        }
        // Bass um den Faktor 2 angehoben, Höhen unberührt
        assert!(((g.b0 + g.b1) / (1.0 + g.a1) - 2.0).abs() < 1e-12);
        let hoehen = ((g.b0 - g.b1) / (1.0 - g.a1)).abs();
        assert!((hoehen - 1.0).abs() < 0.01, "{hoehen}");
    }

    #[test]
    fn vorfilter_sind_bei_1_khz_eins_und_die_kerbe_sitzt_auf_der_nyquist_frequenz() {
        for fs in [44_100.0, 48_000.0, 96_000.0] {
            let rate = 4.0 * fs;
            for (hz, db) in FLUSS {
                let g = Glied::tiefen_shelf(hz, db, rate);
                assert!((g.betrag(1000.0, rate) - 1.0).abs() < 1e-12);
                let bass = 20.0 * (g.betrag(20.0, rate) / g.betrag(20_000.0, rate)).log10();
                assert!((bass - db).abs() < 0.05, "{bass}");
            }
            // Kerbe: Gleichanteil 1, bei der Nyquist-Frequenz der Basisrate nichts, daneben schmal
            let k = Kerbe::neu(KERBE_GUETE);
            let antwort = |hz: f64| {
                let (mut z, w, n) = ((0.0, 0.0), 2.0 * PI * hz / rate, 40_000);
                let (mut re, mut im) = (0.0, 0.0);
                for i in 0..n {
                    let y = k.schritt(&mut z, (w * i as f64).sin());
                    if i >= n / 2 {
                        re += y * (w * i as f64).sin();
                        im += y * (w * i as f64).cos();
                    }
                }
                (20.0 * ((re * re + im * im).sqrt() / (n as f64 / 4.0)).log10(), im.atan2(re).to_degrees())
            };
            let ny = fs / 2.0;
            assert!(antwort(0.02 * ny).0.abs() < 0.001);
            assert!(antwort(ny).0 < -100.0, "{}", antwort(ny).0);
            assert!(antwort(0.98 * ny).0 < -17.0 && antwort(0.94 * ny).0 < -8.0);
            let (betrag, phase) = antwort(10_000.0 / 24_000.0 * ny);
            assert!(betrag > -0.15 && phase.abs() < 10.0, "{betrag} dB, {phase}°");
        }
    }

    #[test]
    fn tiefpass_vor_dem_quadrat_sperrt_ab_einem_viertel_der_abtastrate() {
        for fs in [44_100.0, 48_000.0, 96_000.0] {
            let c = Charakter::neu(fs);
            let db = |anteil: f64| -> f64 { 20.0 * c.quadrat_tiefpass.antwort(anteil * fs, fs).betrag().log10() };
            assert_eq!(c.quadrat_tiefpass.abschnitte(), 6);
            for anteil in [0.001, 0.05, 0.1, 0.2, 0.21] {
                assert!(db(anteil).abs() < 0.03, "{fs}: Durchlass bei {anteil}: {} dB", db(anteil));
            }
            for anteil in [0.25, 0.26, 0.3, 0.4, 0.49] {
                assert!(db(anteil) < -89.0, "{fs}: Sperrbereich bei {anteil}: {} dB", db(anteil));
            }
        }
    }

    #[test]
    fn rundweg_der_halbbaender_braucht_die_gemeldeten_drei_samples() {
        // Laufzeit des Rundwegs 1× → 4× → 1× in Samples der Basisrate (wie
        // `ueberabtastung::laufzeit_rundweg_4x`, mit den Halbbändern dieser Stufe)
        let (a, b) = halbbaender();
        let laufzeit = |f: f64| (2.0 * gruppenlaufzeit_iir(&a, f / 2.0) - 1.0) / 2.0 + (2.0 * gruppenlaufzeit_iir(&b, f / 4.0) - 1.0) / 4.0;
        let soll = osynth_modell::EQ_CHARAKTER_LATENZ as f64;
        for (hz, grenze) in [(20.0, 0.15), (1000.0, 0.15), (5000.0, 0.15), (10_000.0, 0.5)] {
            let lz = laufzeit(hz / 48_000.0);
            assert!((lz - soll).abs() < grenze, "{hz} Hz: {lz:.3} Samples");
        }
        // Sperrdämpfung über 100 dB, Durchlass flach
        assert!(a.betrag_db(0.25 + 0.05 + 0.002) < -100.0 && b.betrag_db(0.25 + 0.125 + 0.002) < -100.0);
        assert!(a.betrag_db(20_000.0 / 96_000.0).abs() < 0.001);
    }
}
