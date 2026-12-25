//! Rechenkern der Multiband-Dynamik bei der inneren Abtastrate (mit Überabtastung das Zwei-
//! oder Vierfache): Bänder ordnen, Detektor und Regelung je Band, und die drei Arten, den Gain
//! eines Bands auf seinen Frequenzbereich zu legen.
//!
//! ```text
//! Eingang ─ Pegel ─┬─────────────── Verzögerung (Lookahead 20 ms) ─ Bänder ─ Pegel ─ Ausgang
//!                  │                                                  ▲ Gain je Band und Kanal
//!   Sidechain ─────┴─ je Band: Bandfilter → Hüllkurve → Kennlinie → Attack/Release → Vorlauf
//! ```
//!
//! * **Detektor** (A, mit Messwerten des Vorbilds gestimmt): Das Band hört auf sein
//!   bandgefiltertes Signal (M: ein Ton am Bandrand regelt entsprechend schwächer); an der
//!   externen Sidechain und mit eigenem Erkennungsbereich hat das Filter Butterworth-Kanten
//!   (`bandpass`). Die Hüllkurve ist der Betrag des analytischen Signals ([`Huellkurve`]): ein
//!   Sinus mit Spitze 0 dBFS misst 0 dBFS (M), ohne Welligkeit. Die Kopplung mischt die
//!   Amplituden der Kanäle; „nur Mitte“ / „nur Seite“ hört anteilig den gewählten Anteil (M).
//! * **Regelung:** Kennlinie in dB ([`Kennlinie`]), dann der Betrag der Pegeländerung durch
//!   zwei Glieder: Attack/Release, dahinter ein zweites Release-Glied (M: das Release des
//!   Vorbilds hat zwei Pole, der Attack einen). Unter der Schwelle folgt beim Schließen ein
//!   drittes (`SCHLIESSEN_S`).
//! * **Lookahead:** Die Pegeländerung wird über die Lookahead-Zeit des Bands gemittelt und so
//!   verzögert, dass sie mit dem Signal ankommt, das sie ausgelöst hat, vorgehalten um die
//!   Laufzeit der Hüllkurve ((A): das Vorbild erreicht die Hälfte des Wegs etwas früher).
//! * **Bänder:** siehe [`super::filter`] (Dynamisch), [`super::weiche`] (Minimal),
//!   [`super::linear`] (Linear).
//!
//! Alles rechnet Sample für Sample; Koeffizienten und Gleitwerte werden im Takt von [`TAKT`]
//! Samples neu bestimmt. Ein Parameterwechsel beginnt einen neuen Takt, darum hängt das
//! Ergebnis nicht von der Blockgröße ab.
use super::filter::{Bandfaktor, Bauart, Huellkurve, Kante, Koeff, MAX_ABSCHNITTE, MAX_JE_KANTE, Svf};
use super::kennlinie::{Kennlinie, attack_s, release_s};
use super::linear::{Bandform, Faltung};
use super::weiche::{KantenPlan, MAX_KANTEN, Weiche};
use crate::bausteine::glaettung::{LogRampe, Rampe};
use crate::bausteine::huellkurve::{db, koeff, linear};
use osynth_modell::{MB_BAENDER, MbArt, MbBand, MbModus, multiband_param as mp};

/// Takt der Koeffizienten in Samples der inneren Rate
pub const TAKT: u32 = 8;
/// Gleitzeit der Regler in Sekunden
const RAMPE_S: f64 = 0.010;
/// Gleitzeit der Bandgrenzen in Sekunden
const FREQ_RAMPE_S: f64 = 0.030;
/// Zeit, in der ein Band für einen Umbau neutral gefahren wird, in Sekunden
const UMBAU_S: f64 = 0.005;
/// Überblendung beim Umbau der Weiche (Modus „Minimal“) in Sekunden
const WEICHEN_BLENDE_S: f64 = 0.020;
/// Lookahead-Latenz in Sekunden, wenn der Lookahead eingeschaltet ist (M: 960 Samples bei 48 kHz)
pub const LOOKAHEAD_S: f64 = 0.020;
/// Lookahead-Latenz in Samples bei dieser Abtastrate.
pub fn lookahead_samples(abtastrate: f64) -> usize {
    (LOOKAHEAD_S * abtastrate).round() as usize
}

/// Zwei Grenzen gelten als dieselbe, wenn sie um weniger als diesen Faktor auseinander liegen
const GLEICH: f64 = 1.0005;
/// Mindestbreite eines Bands als Frequenzverhältnis: 0,8 Oktaven (M: Ein am Vorbild auf
/// 1000–1500 Hz gestelltes Band rechnet von 1000 bis 1741 Hz; die obere Grenze weicht)
pub const MIN_BREITE: f64 = 1.741_101;

/// Einstellungen eines Bands, wie die Parameter sie setzen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandWerte {
    pub benutzt: bool,
    pub an: bool,
    pub von: f64,
    pub bis: f64,
    pub flanke_unten: f64,
    pub flanke_oben: f64,
    pub expansion: bool,
    pub schwelle: f64,
    pub bereich: f64,
    pub ratio: f64,
    pub knie: f64,
    pub attack: f64,
    pub release: f64,
    pub lookahead_ms: f64,
    pub pegel: f64,
    pub balance: f64,
    pub kopplung: f64,
    pub seite: bool,
    pub sidechain: bool,
    pub sc_frei: bool,
    pub sc_von: f64,
    pub sc_bis: f64,
    pub solo: bool,
    pub stumm: bool,
    pub abhoeren: bool,
}

impl Default for BandWerte {
    fn default() -> Self {
        let b = MbBand::neu(0, 200.0, 2000.0);
        BandWerte {
            benutzt: false,
            an: b.an,
            von: b.von_hz,
            bis: b.bis_hz,
            flanke_unten: b.flanke_unten,
            flanke_oben: b.flanke_oben,
            expansion: false,
            schwelle: b.schwelle_db,
            bereich: b.bereich_db,
            ratio: b.ratio,
            knie: b.knie_db,
            attack: b.attack,
            release: b.release,
            lookahead_ms: b.lookahead_ms,
            pegel: b.pegel_db,
            balance: b.balance,
            kopplung: b.kopplung,
            seite: false,
            sidechain: false,
            sc_frei: false,
            sc_von: b.sc_von_hz,
            sc_bis: b.sc_bis_hz,
            solo: false,
            stumm: false,
            abhoeren: false,
        }
    }
}

/// Alle Einstellungen des Geräts als Zahlen (Ziel der Parameter).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Werte {
    pub baender: [BandWerte; MB_BAENDER],
    pub modus: MbModus,
    /// Faktor der Überabtastung: 1, 2 oder 4
    pub ueberabtastung: usize,
    pub lookahead_an: bool,
    pub mix: f64,
    pub eingang_db: f64,
    pub ausgang_db: f64,
}

impl Default for Werte {
    fn default() -> Self {
        Werte { baender: [BandWerte::default(); MB_BAENDER], modus: MbModus::Dynamisch, ueberabtastung: 1, lookahead_an: true, mix: 1.0, eingang_db: 0.0, ausgang_db: 0.0 }
    }
}

impl Werte {
    /// Parameter setzen (natürlicher Wert). Liefert `false`, wenn die ID nicht belegt ist.
    pub fn setzen(&mut self, id: u32, w: f64) -> bool {
        if !w.is_finite() {
            return false;
        }
        let an = w >= 0.5;
        if let Some((platz, k)) = mp::zerlegen(id) {
            let Some(b) = self.baender.get_mut(platz as usize) else { return false };
            match k {
                mp::BENUTZT => b.benutzt = an,
                mp::AN => b.an = an,
                mp::VON => b.von = w,
                mp::BIS => b.bis = w,
                mp::FLANKE_UNTEN => b.flanke_unten = w,
                mp::FLANKE_OBEN => b.flanke_oben = w,
                mp::ART => b.expansion = an,
                mp::SCHWELLE => b.schwelle = w,
                mp::BEREICH => b.bereich = w,
                mp::RATIO => b.ratio = w,
                mp::KNIE => b.knie = w,
                mp::ATTACK => b.attack = w,
                mp::RELEASE => b.release = w,
                mp::LOOKAHEAD => b.lookahead_ms = w,
                mp::PEGEL => b.pegel = w,
                mp::BALANCE => b.balance = w,
                mp::KOPPLUNG => b.kopplung = w,
                mp::KANAL => b.seite = an,
                mp::QUELLE => b.sidechain = an,
                mp::SC_FREI => b.sc_frei = an,
                mp::SC_VON => b.sc_von = w,
                mp::SC_BIS => b.sc_bis = w,
                mp::SOLO => b.solo = an,
                mp::STUMM => b.stumm = an,
                mp::ABHOEREN => b.abhoeren = an,
                _ => return false,
            }
            return true;
        }
        match id {
            mp::MODUS => self.modus = MbModus::aus_index(w.round().max(0.0) as usize),
            mp::UEBERABTASTUNG => self.ueberabtastung = 1 << (w.round().max(0.0) as usize).min(2),
            mp::LOOKAHEAD_AN => self.lookahead_an = an,
            mp::MIX => self.mix = w,
            mp::EINGANG => self.eingang_db = w,
            mp::AUSGANG => self.ausgang_db = w,
            _ => return false,
        }
        true
    }
}

/// Ein Band nach dem Ordnen: Grenzen, die sich nicht überlappen, und seine Kanten.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geordnet {
    pub von: f64,
    pub bis: f64,
    pub bauart: Bauart,
    /// teilt die untere Kante mit dem Band darunter
    pub unten_geteilt: bool,
}

/// Bänder ordnen: nach der unteren Grenze sortieren, Überlappungen auflösen (das höhere Band
/// weicht), Grenzen am Rand des Bereichs öffnen, aneinanderstoßende Bänder teilen sich die
/// Kante (es gilt die Flanke des unteren). Liefert je Platz das geordnete Band und die
/// Reihenfolge der Plätze von unten nach oben. Ein Band, das über einem nach oben offenen Band
/// läge, hat keinen Platz mehr und fällt weg (`None`).
pub fn ordnen(w: &[BandWerte; MB_BAENDER], nyquist: f64) -> ([Option<Geordnet>; MB_BAENDER], [usize; MB_BAENDER], usize) {
    let mut folge = [0usize; MB_BAENDER];
    let mut n = 0;
    for (i, b) in w.iter().enumerate() {
        if b.benutzt {
            folge[n] = i;
            n += 1;
        }
    }
    let unten = |b: &BandWerte| b.von.min(b.bis);
    folge[..n].sort_by(|&a, &b| unten(&w[a]).total_cmp(&unten(&w[b])).then(a.cmp(&b)));
    let mut aus = [None; MB_BAENDER];
    let oben_offen = (mp::FREQ_MAX / GLEICH).min(0.9 * nyquist);
    let mut vor: Option<(f64, Option<Kante>)> = None;
    for &i in &folge[..n] {
        let b = &w[i];
        let (mut von, mut bis) = (b.von.min(b.bis).max(mp::FREQ_MIN), b.von.max(b.bis).min(mp::FREQ_MAX));
        let mut k_unten = Kante::aus_flanke(b.flanke_unten);
        let mut geteilt = false;
        if let Some((grenze, kante)) = vor {
            if von <= grenze * GLEICH {
                von = grenze;
                if let Some(k) = kante {
                    k_unten = k;
                    geteilt = true;
                }
            }
        }
        bis = bis.max(von * MIN_BREITE);
        let offen_unten = von <= mp::FREQ_MIN * GLEICH;
        let offen_oben = bis >= oben_offen;
        let k_oben = Kante::aus_flanke(b.flanke_oben);
        // ein Band, das unter einem ganz offenen beginnt, hat keinen Platz mehr
        if matches!(vor, Some((_, None))) {
            continue;
        }
        aus[i] = Some(Geordnet {
            von,
            bis,
            bauart: Bauart { unten: (!offen_unten).then_some(k_unten), oben: (!offen_oben).then_some(k_oben) },
            unten_geteilt: geteilt && !offen_unten,
        });
        vor = Some((bis, (!offen_oben).then_some(k_oben)));
    }
    (aus, folge, n)
}

/// Attack/Release auf der Regelgröße `u` (dB): die Pegeländerung mit dem Vorzeichen, bei dem
/// „Pegel am Detektor steigt“ immer „`u` steigt“ heißt (über der Schwelle der Betrag, darunter
/// sein Negatives). So gilt der Attack, wenn das Signal lauter wird, und das Release, wenn es
/// leiser wird (M: Ein Gate öffnet mit der Attack-Zeit und schließt mit der Release-Zeit).
///
/// Zwei Glieder: `y1` folgt mit Attack und erstem Release-Pol. `y2` glättet `y1` mit dem
/// zweiten Release-Pol und lädt sich doppelt so langsam auf (höchstens 250 ms); der Ausgang ist der größere von
/// beiden. Nach anhaltendem Pegel ist `y2` geladen und das Release hat zwei Pole (M); nach
/// einer kurzen Spitze ist es das kaum, und das Release folgt nur dem ersten Pol (M: nach
/// 20 ms Dauer 240 ms statt 361 ms bis 63 % bei Release 50 %; (A) die Ladezeit: nach 1 s ist
/// das Vorbild voll geladen).
#[derive(Clone, Copy, Debug, Default)]
struct Ballistik {
    y1: f64,
    y2: f64,
    /// Nachlauf beim Schließen unter der Schwelle
    y3: f64,
}

impl Ballistik {
    #[inline]
    fn schritt(&mut self, ziel: f64, a_att: f64, a_rel1: f64, a_rel2: f64, a_lade: f64, a_zu: f64) -> f64 {
        let a = if ziel > self.y1 { a_att } else { a_rel1 };
        self.y1 = ziel + a * (self.y1 - ziel);
        if self.y1.abs() < 1.0e-9 {
            self.y1 = 0.0;
        }
        let b = if self.y1 > self.y2 { a_lade } else { a_rel2 };
        self.y2 = self.y1 + b * (self.y2 - self.y1);
        if self.y2.abs() < 1.0e-9 {
            self.y2 = 0.0;
        }
        let aus = self.y1.max(self.y2);
        // `a_zu = 0`: kein Nachlauf
        self.y3 = if aus >= self.y3 { aus } else { aus + a_zu * (self.y3 - aus) };
        if self.y3.abs() < 1.0e-9 {
            self.y3 = 0.0;
        }
        self.y3
    }
}

/// Unter der Schwelle (Gate, Kompression aufwärts) schließt das Vorbild später, als sein
/// Release allein erklärt: bis 63 % bei Release 0 % 152 statt 108 ms, bei 20 % 199 statt 164 ms,
/// bei 50 % 367 statt 342 ms (M). Hier ein weiteres Glied von 40 ms in der Schließrichtung
/// ((A) die Form; die Schwelle und der Attack ändern am Vorbild daran nichts Wesentliches).
const SCHLIESSEN_S: f64 = 0.040;

/// Die Hüllkurve des Detektors braucht Zeit. Ist der Lookahead eingeschaltet, gleicht das
/// Vorbild das aus: Bei Lookahead 0 ms am Band setzt die Regelung dort 0,4 … 0,6 ms früher ein
/// als ohne (M: 0,83 statt 1,42 ms bis 63 % im Band 200 Hz – 2 kHz, 0,44 statt 0,80 ms im
/// ganzen Bereich, je Attack 20 %). Hier: Vorhalt um die Laufzeit der Hüllkurve an der
/// Bandmitte ((A); die Laufzeit des Bandfilters bleibt, sonst käme ein schmales Band zu früh:
/// M 1,93 ms im Band 800 – 1250 Hz), höchstens 5 ms.
const DETEKTOR_AUSGLEICH_MAX_S: f64 = 0.005;


/// Anteil des Lookahead, über den die Pegeländerung gemittelt wird; der Rest ist Vorhalt, damit
/// sie fertig ist, bevor das Signal ankommt, auch wenn Bandfilter und Hüllkurve des Detektors
/// etwas brauchen ((A); M am Vorbild: bei 20 ms nach der halben Zeit 65 %, 5 ms vor dem Einsatz
/// 92 %, hier 62 % und 94 %).
const VORLAUF_FENSTER: f64 = 0.8;

/// Mittelung über das Lookahead-Fenster und Verzögerung auf den Signalweg in einem Ring: das
/// Mittel der rohen Werte von `n − gesamt + vorhalt` bis `n − gesamt + vorhalt + fenster`,
/// mindestens aber der Wert, der zeitgleich mit dem Signal liegt (`n − gesamt`). So beginnt
/// der Attack vor dem Einsatz, das Release aber erst, wenn das Signal wirklich leiser wird
/// (M: mit 20 ms Lookahead beginnt das Release am Vorbild nicht früher).
#[derive(Clone, Debug)]
struct Vorlauf {
    ring: Box<[f64]>,
    pos: usize,
    summe: f64,
    /// Verzögerung des Signalwegs gegenüber dem Detektor in Samples
    gesamt: usize,
    /// Länge der Mittelung in Samples
    fenster: usize,
    inv_fenster: f64,
    /// um so viele Samples ist die Mittelung vor dem Signal fertig
    vorhalt: usize,
}

impl Vorlauf {
    fn neu(gesamt: usize) -> Vorlauf {
        Vorlauf { ring: vec![0.0; gesamt + 2].into_boxed_slice(), pos: 0, summe: 0.0, gesamt, fenster: 0, inv_fenster: 1.0, vorhalt: 0 }
    }

    #[inline]
    fn alt(&self, zurueck: usize) -> f64 {
        let l = self.ring.len();
        let idx = self.pos + l - zurueck;
        self.ring[if idx >= l { idx - l } else { idx }]
    }

    /// Summe über das Fenster genau neu bilden (nach einem Wechsel des Fensters und einmal je
    /// Umlauf gegen Rundungsdrift).
    fn nachsummieren(&mut self) {
        let ende = self.gesamt - self.vorhalt;
        let mut s = 0.0;
        for k in (ende - self.fenster)..=ende {
            s += self.alt(k);
        }
        self.summe = s;
    }

    /// Lookahead des Bands in Samples (höchstens `gesamt`) und der Vorhalt, den es mindestens
    /// gibt (Ausgleich der Laufzeit des Detektors).
    fn lookahead_setzen(&mut self, lookahead: usize, vorhalt_min: usize) {
        let la = lookahead.min(self.gesamt);
        let fenster = (VORLAUF_FENSTER * la as f64).round() as usize;
        let vorhalt = (la - fenster).max(vorhalt_min.min(self.gesamt - fenster));
        if fenster != self.fenster || vorhalt != self.vorhalt {
            self.fenster = fenster;
            self.inv_fenster = 1.0 / (fenster + 1) as f64;
            self.vorhalt = vorhalt;
            self.nachsummieren();
        }
    }

    #[inline]
    fn schritt(&mut self, x: f64) -> f64 {
        if self.gesamt == 0 {
            return x;
        }
        let l = self.ring.len();
        self.pos += 1;
        if self.pos == l {
            self.pos = 0;
        }
        self.ring[self.pos] = x;
        if self.pos == 0 {
            self.nachsummieren();
        } else {
            let ende = self.gesamt - self.vorhalt;
            self.summe += self.alt(ende - self.fenster) - self.alt(ende + 1);
        }
        (self.summe * self.inv_fenster).max(self.alt(self.gesamt))
    }

    /// Zustand allokationsfrei aus dem gekoppelten Kanal übernehmen.
    fn sync_von(&mut self, quelle: &Vorlauf) {
        self.ring.copy_from_slice(&quelle.ring);
        self.pos = quelle.pos;
        self.summe = quelle.summe;
        self.gesamt = quelle.gesamt;
        self.fenster = quelle.fenster;
        self.inv_fenster = quelle.inv_fenster;
        self.vorhalt = quelle.vorhalt;
    }

    /// Zustand löschen: der Ring steht überall auf `wert`.
    fn fuellen(&mut self, wert: f64) {
        self.ring.fill(wert);
        self.pos = 0;
        self.nachsummieren();
    }
}

/// Stereo-Verzögerung um eine feste Zahl Samples.
#[derive(Clone, Debug)]
struct Verzoegerung {
    ring: [Box<[f64]>; 2],
    pos: usize,
}

impl Verzoegerung {
    fn neu(samples: usize) -> Verzoegerung {
        Verzoegerung { ring: [vec![0.0; samples].into_boxed_slice(), vec![0.0; samples].into_boxed_slice()], pos: 0 }
    }

    #[inline]
    fn schritt(&mut self, x: [f64; 2]) -> [f64; 2] {
        let l = self.ring[0].len();
        if l == 0 {
            return x;
        }
        let alt = [self.ring[0][self.pos], self.ring[1][self.pos]];
        self.ring[0][self.pos] = x[0];
        self.ring[1][self.pos] = x[1];
        self.pos += 1;
        if self.pos == l {
            self.pos = 0;
        }
        alt
    }

    fn zuruecksetzen(&mut self) {
        self.ring[0].fill(0.0);
        self.ring[1].fill(0.0);
        self.pos = 0;
    }
}

#[inline]
fn zu_ms(x: [f64; 2]) -> [f64; 2] {
    [0.5 * (x[0] + x[1]), 0.5 * (x[0] - x[1])]
}

#[inline]
fn zu_lr(x: [f64; 2]) -> [f64; 2] {
    [x[0] + x[1], x[0] - x[1]]
}

/// Laufzeit eines Bands.
struct Band {
    benutzt: bool,
    /// Bau der Filter, wie er gerade rechnet
    bauart: Bauart,
    /// Gains gelten für Mitte/Seite statt Links/Rechts
    ms: bool,
    /// Grenzen, wie die Filter sie gerade haben (gleiten)
    von: LogRampe,
    bis: LogRampe,
    /// Flanken (`m`) der unteren und oberen Kante, wie das dynamische Filter sie gerade hat
    flanke: [Rampe; 2],
    /// Grenzen, für die das FIR des Modus „Linear“ entworfen ist
    form: Option<Bandform>,
    pegel: Rampe,
    an: Rampe,
    laut: Rampe,
    balance: Rampe,
    schwelle: Rampe,
    bereich: Rampe,
    knie: Rampe,
    ratio: Rampe,
    kopplung: Rampe,
    kennlinie: Kennlinie,
    a_att: f64,
    a_rel1: f64,
    a_rel2: f64,
    a_lade: f64,
    a_zu: f64,
    /// Lookahead des Bands in Samples (0, wenn der Lookahead aus ist)
    la_soll: usize,
    /// 1 = normal; fährt für einen Umbau auf 0 (Band neutral) und wieder auf 1
    blende: Rampe,
    /// Modus „Linear“: so viele Samples bleibt das Band nach einem Umbau noch neutral (bis die
    /// Faltung den nächsten Block mit dem neuen Filter gerechnet hat)
    sperre: usize,
    // Detektor
    det_bauart: Bauart,
    /// Detektorfilter mit einem Durchgang je Kante (externe Sidechain, eigener Bereich)
    det_einfach: bool,
    det: [[Svf; 2]; MAX_ABSCHNITTE],
    det_n: usize,
    huell: [Huellkurve; 2],
    /// Hüllkurve des gewählten Anteils (Mitte oder Seite) für „nur Mitte“ / „nur Seite“
    huell_ms: Huellkurve,
    ballistik: [Ballistik; 2],
    vorlauf: [Vorlauf; 2],
    /// Signal, auf das das Band hört (L/R), für „Abhören“
    det_aus: [f64; 2],
    // Modus „Dynamisch“
    faktor: [[Svf; MAX_ABSCHNITTE]; 2],
    /// Abschnitte der unteren Kante (ab Platz 0) und der oberen (ab `MAX_JE_KANTE`)
    faktor_n: (usize, usize),
    entwurf: Bandfaktor,
    entworfen: [f64; 2],
    // Ergebnis je Sample
    /// dynamische Pegeländerung in dB je Kanal (ohne Bandpegel)
    dyn_db: [f64; 2],
    /// gesamter Gain je Kanal (linear), mit Blende
    gain: [f64; 2],
    /// Pegel am Detektor in dBFS
    pegel_det: f64,
    /// kleinste und größte dynamische Pegeländerung und höchster Detektorpegel seit dem
    /// letzten Lesen
    dyn_min: f64,
    dyn_max: f64,
    pegel_max: f64,
    /// Cache für Detektor-Filter-Entwurf und Zeitkonstanten (spart ~110 Transzendenten je Takt bei Ruhe)
    det_cache: (f64, f64, Bauart, bool),
    zeit_cache: (f64, f64, f64, bool, usize),
    /// Beide Kanäle laufen synchron in Ballistik & Vorlauf (100 % Stereo-Kopplung, kein M/S)
    stereo_sync: bool,
}

/// Stand eines Bands für die Anzeige.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandStand {
    /// dynamische Pegeländerung je Kanal (L/R bzw. Mitte/Seite) im Augenblick, dB
    pub dyn_db: [f64; 2],
    /// stärkste Absenkung (≤ 0) und Anhebung (≥ 0) seit dem letzten Lesen, dB
    pub dyn_min: f64,
    pub dyn_max: f64,
    /// Pegel am Detektor im Augenblick und als Spitze seit dem letzten Lesen, dBFS
    pub pegel_db: f64,
    pub pegel_max: f64,
}

impl Band {
    fn neu(fs: f64, takt_rate: f64, vorlauf: usize) -> Band {
        let w = BandWerte::default();
        let r = |v: f64| Rampe::neu(v, RAMPE_S, takt_rate);
        // was den Gain unmittelbar bewegt, gleitet je Sample
        let rs = |v: f64| Rampe::neu(v, RAMPE_S, fs);
        let offen = Bauart { unten: None, oben: None };
        Band {
            benutzt: false,
            bauart: offen,
            ms: false,
            von: LogRampe::neu(w.von, FREQ_RAMPE_S, takt_rate),
            bis: LogRampe::neu(w.bis, FREQ_RAMPE_S, takt_rate),
            flanke: [Rampe::neu(4.0, FREQ_RAMPE_S, takt_rate); 2],
            form: None,
            pegel: rs(0.0),
            an: rs(1.0),
            laut: rs(1.0),
            balance: rs(0.0),
            schwelle: r(w.schwelle),
            bereich: r(0.0),
            knie: r(w.knie),
            ratio: r(w.ratio),
            kopplung: r(1.0),
            kennlinie: Kennlinie { art: MbArt::Kompression, schwelle: w.schwelle, bereich: 0.0, ratio: w.ratio, knie: w.knie },
            a_att: 0.0,
            a_rel1: 0.0,
            a_rel2: 0.0,
            a_lade: 0.0,
            a_zu: 0.0,
            la_soll: 0,
            blende: Rampe::neu(1.0, UMBAU_S, fs),
            sperre: 0,
            det_bauart: offen,
            det_einfach: false,
            det: [[Svf::neu(); 2]; MAX_ABSCHNITTE],
            det_n: 0,
            huell: [Huellkurve::default(); 2],
            huell_ms: Huellkurve::default(),
            ballistik: [Ballistik::default(); 2],
            vorlauf: [Vorlauf::neu(vorlauf), Vorlauf::neu(vorlauf)],
            det_aus: [0.0; 2],
            faktor: [[Svf::neu(); MAX_ABSCHNITTE]; 2],
            faktor_n: (0, 0),
            entwurf: Bandfaktor::neu(offen, w.von, w.bis, fs),
            entworfen: [f64::NAN; 2],
            dyn_db: [0.0; 2],
            gain: [1.0; 2],
            pegel_det: -200.0,
            dyn_min: 0.0,
            dyn_max: 0.0,
            pegel_max: -200.0,
            det_cache: (f64::NAN, f64::NAN, offen, false),
            zeit_cache: (f64::NAN, f64::NAN, f64::NAN, false, usize::MAX),
            stereo_sync: true,
        }
    }

    fn zuruecksetzen(&mut self) {
        for s in self.det.iter_mut() {
            s[0].zuruecksetzen();
            s[1].zuruecksetzen();
        }
        for kanal in self.faktor.iter_mut() {
            for s in kanal.iter_mut() {
                s.zuruecksetzen();
            }
        }
        self.huell = [Huellkurve::default(); 2];
        self.huell_ms = Huellkurve::default();
        // Stille am Eingang ist der Ausgangspunkt: Ein Band, das unter der Schwelle arbeitet
        // (Gate, Kompression aufwärts), beginnt mit seiner vollen Pegeländerung (M)
        let ruhe = if self.kennlinie.ueber_schwelle() { 0.0 } else { -self.kennlinie.gain_db(-200.0).abs() };
        self.ballistik = [Ballistik { y1: ruhe, y2: ruhe, y3: ruhe }; 2];
        self.vorlauf[0].fuellen(ruhe);
        self.vorlauf[1].fuellen(ruhe);
        self.stereo_sync = true;
        self.det_aus = [0.0; 2];
        self.dyn_db = [0.0; 2];
        self.pegel_det = -200.0;
    }

    /// Gains der beiden Kanäle auf ein Stereo-Sample anwenden (in der Basis des Bands).
    #[inline]
    fn anwenden(&self, x: [f64; 2], g: [f64; 2]) -> [f64; 2] {
        if self.ms {
            let m = zu_ms(x);
            zu_lr([m[0] * g[0], m[1] * g[1]])
        } else {
            [x[0] * g[0], x[1] * g[1]]
        }
    }
}

/// Bandpass eines Bands (Hochpass der unteren, Tiefpass der oberen Kante) als Abschnitte.
///
/// Hört das Band sich selbst, ist das der Bandzweig der Weiche (M: an der Bandgrenze −6 dB).
/// Mit `einfach` (externe Sidechain oder eigener Erkennungsbereich) ist jede Kante ein
/// Butterworth-Filter derselben Steilheit, an der Grenze −3 dB und im Bereich flacher (M am
/// Vorbild, Band 200 Hz – 2 kHz, 24 dB/Okt, externer Auslöser mit −10 dBFS: auf der Grenze
/// −9,6 dB gegenüber −10,3 dB in der Mitte, eine Oktave darüber nichts mehr; mit dem
/// Bandzweig der Weiche wären es auf der Grenze −8,7 dB).
fn bandpass(bauart: &Bauart, von: f64, bis: f64, fs: f64, einfach: bool, aus: &mut [Koeff; MAX_ABSCHNITTE]) -> usize {
    let mut k = [Koeff::DURCHLASS; MAX_JE_KANTE];
    let mut n = 0;
    if let Some(u) = bauart.unten {
        let m = if einfach { u.butterworth(true, von, fs, &mut k) } else { u.pass(true, von, fs, &mut k) };
        aus[n..n + m].copy_from_slice(&k[..m]);
        n += m;
    }
    if let Some(o) = bauart.oben {
        let m = if einfach { o.butterworth(false, bis, fs, &mut k) } else { o.pass(false, bis, fs, &mut k) };
        aus[n..n + m].copy_from_slice(&k[..m]);
        n += m;
    }
    n
}

/// Der Rechenkern. Anlegen reserviert alles; danach reserviert nichts mehr.
pub struct Kern {
    fs: f64,
    modus: MbModus,
    /// Verzögerung des Signalwegs für den Lookahead in Samples (0 = Lookahead aus)
    la: usize,
    werte: Werte,
    geordnet: [Option<Geordnet>; MB_BAENDER],
    folge: [usize; MB_BAENDER],
    n_folge: usize,
    baender: Box<[Band; MB_BAENDER]>,
    eingang: Rampe,
    ausgang: Rampe,
    mix: Rampe,
    solo: Rampe,
    abhoeren: Rampe,
    verz: Verzoegerung,
    takt_rest: u32,
    /// im nächsten Takt Ziele neu ordnen (ein Parameter hat sich geändert)
    ordnen_faellig: bool,
    // Modus „Minimal“
    weichen: [Weiche; 2],
    /// Zuordnung Bereich → Band je Weiche (`usize::MAX` = Lücke)
    bereiche: [[usize; MAX_KANTEN + 1]; 2],
    weiche_aktiv: usize,
    weichen_blende: Rampe,
    /// Ist die Solo-Weiche im Modus „Dynamisch“ auf aktuellem Stand?
    weiche_aktuell: bool,
    // Modus „Linear“
    faltung: Option<Faltung>,
    /// Zahl der Samples, deren Ausgang keine Zahl war (Selbstheilung)
    pub geheilt: u64,
}

impl Kern {
    /// `fs`: innere Abtastrate, `os`: Faktor der Überabtastung darin (1, 2, 4). Modus und
    /// Lookahead stehen für die Lebensdauer fest (sie bestimmen die Latenz).
    pub fn neu(fs: f64, werte: &Werte, os: usize) -> Kern {
        let fs = fs.max(8000.0);
        let os = os.max(1);
        let modus = werte.modus;
        // ganze Samples des Geräts, auch mit Überabtastung
        let la = if werte.lookahead_an { lookahead_samples(fs / os as f64) * os } else { 0 };
        let faltung = (modus == MbModus::Linear).then(|| Faltung::neu(fs, super::linear::teillaenge(fs / os as f64) * os));
        let d_lin = faltung.as_ref().map_or(0, Faltung::latenz);
        let takt_rate = fs / TAKT as f64;
        // Im Modus „Dynamisch“ gleiten die Filter einen Takt lang zum neuen Gain; der Gain wird
        // darum einen Takt früher gelesen
        let vorlauf = if modus == MbModus::Dynamisch { la.saturating_sub(TAKT as usize) } else { la + d_lin };
        let baender: Vec<Band> = (0..MB_BAENDER).map(|_| Band::neu(fs, takt_rate, vorlauf)).collect();
        let baender: Box<[Band; MB_BAENDER]> = baender.into_boxed_slice().try_into().ok().expect("sechs Bänder");
        let mut k = Kern {
            fs,
            modus,
            la,
            werte: *werte,
            geordnet: [None; MB_BAENDER],
            folge: [0; MB_BAENDER],
            n_folge: 0,
            baender,
            eingang: Rampe::neu(1.0, RAMPE_S, fs),
            ausgang: Rampe::neu(1.0, RAMPE_S, fs),
            mix: Rampe::neu(1.0, RAMPE_S, takt_rate),
            solo: Rampe::neu(0.0, RAMPE_S, fs),
            abhoeren: Rampe::neu(0.0, RAMPE_S, fs),
            verz: Verzoegerung::neu(la),
            takt_rest: 0,
            ordnen_faellig: true,
            weichen: [Weiche::neu(), Weiche::neu()],
            bereiche: [[usize::MAX; MAX_KANTEN + 1]; 2],
            weiche_aktiv: 0,
            weichen_blende: Rampe::neu(1.0, WEICHEN_BLENDE_S, fs),
            weiche_aktuell: true,
            faltung,
            geheilt: 0,
        };
        k.einrasten();
        k
    }

    /// Latenz in Samples der inneren Rate.
    pub fn latenz(&self) -> usize {
        self.la + self.faltung.as_ref().map_or(0, Faltung::latenz)
    }

    pub fn modus(&self) -> MbModus {
        self.modus
    }

    /// Parameter setzen; wirkt ab dem nächsten Sample (ein neuer Takt beginnt).
    pub fn parameter(&mut self, id: u32, wert: f64) {
        if self.werte.setzen(id, wert) {
            self.ordnen_faellig = true;
            self.takt_rest = 0;
        }
    }

    pub fn werte(&self) -> &Werte {
        &self.werte
    }

    /// Stand eines Bands für die Anzeige; setzt die Spitzen zurück. `None`, wenn das Band
    /// nicht rechnet (nicht angelegt oder ohne Platz).
    pub fn band_stand(&mut self, platz: usize) -> Option<BandStand> {
        let b = &mut self.baender[platz];
        if !b.benutzt {
            return None;
        }
        let s = BandStand { dyn_db: b.dyn_db, dyn_min: b.dyn_min, dyn_max: b.dyn_max, pegel_db: b.pegel_det, pegel_max: b.pegel_max };
        b.dyn_min = 0.0;
        b.dyn_max = 0.0;
        b.pegel_max = -200.0;
        Some(s)
    }

    /// Alle Einstellungen auf einmal übernehmen (Modus und Lookahead-Schalter bleiben, wie
    /// beim Anlegen); danach [`Kern::einrasten`].
    pub fn werte_setzen(&mut self, w: &Werte) {
        self.werte = *w;
        self.ordnen_faellig = true;
        self.takt_rest = 0;
    }

    /// Ziele aus den Werten übernehmen (Rampen starten; Bau und Filter folgen im Takt).
    fn ziele(&mut self) {
        let (geordnet, folge, n) = ordnen(&self.werte.baender, 0.5 * self.fs);
        self.geordnet = geordnet;
        self.folge = folge;
        self.n_folge = n;
        self.eingang.ziel(linear(self.werte.eingang_db));
        self.ausgang.ziel(linear(self.werte.ausgang_db));
        self.mix.ziel(self.werte.mix);
        let mut solo = false;
        let mut hoeren = false;
        for (i, b) in self.baender.iter_mut().enumerate() {
            let w = &self.werte.baender[i];
            let Some(g) = &self.geordnet[i] else { continue };
            solo |= w.solo;
            hoeren |= w.abhoeren;
            b.von.ziel(g.von);
            b.bis.ziel(g.bis);
            b.pegel.ziel(w.pegel);
            b.an.ziel(if w.an { 1.0 } else { 0.0 });
            b.laut.ziel(if w.stumm { 0.0 } else { 1.0 });
            b.balance.ziel(w.balance);
            b.schwelle.ziel(w.schwelle);
            b.bereich.ziel(w.bereich);
            b.knie.ziel(w.knie);
            b.ratio.ziel(w.ratio);
            b.kopplung.ziel(w.kopplung);
            b.kennlinie.art = if w.expansion { MbArt::Expansion } else { MbArt::Kompression };
            b.la_soll = if self.la == 0 { 0 } else { (w.lookahead_ms.clamp(0.0, mp::LOOKAHEAD_MAX_MS) * 0.001 * self.fs).round() as usize };
        }
        self.solo.ziel(if solo { 1.0 } else { 0.0 });
        self.abhoeren.ziel(if hoeren { 1.0 } else { 0.0 });
    }

    /// Soll ein Band Mitte/Seite statt Links/Rechts regeln?
    fn ms_soll(w: &BandWerte) -> bool {
        w.kopplung > 1.0 || w.balance != 0.0
    }

    /// Bau eines Bands übernehmen: Filterzustände leeren, Grenzen einrasten, FIR entwerfen.
    fn band_bauen(&mut self, i: usize) {
        let Some(g) = self.geordnet[i] else {
            let b = &mut self.baender[i];
            if b.benutzt {
                b.benutzt = false;
                b.zuruecksetzen();
                if let Some(f) = self.faltung.as_mut() {
                    f.band_entwerfen(i, None);
                }
                b.form = None;
            }
            return;
        };
        let w = self.werte.baender[i];
        let fs = self.fs;
        let b = &mut self.baender[i];
        let neu = !b.benutzt;
        b.benutzt = true;
        b.bauart = g.bauart;
        b.ms = Kern::ms_soll(&w);
        b.von.ziel(g.von);
        b.von.einrasten();
        b.bis.ziel(g.bis);
        b.bis.einrasten();
        for (r, k) in b.flanke.iter_mut().zip([g.bauart.unten, g.bauart.oben]) {
            r.setzen(k.map_or(4.0, |k| k.m));
        }
        for kanal in b.faktor.iter_mut() {
            for s in kanal.iter_mut() {
                *s = Svf::neu();
            }
        }
        b.entworfen = [f64::NAN; 2];
        b.det_cache = (f64::NAN, f64::NAN, Bauart { unten: None, oben: None }, false);
        b.zeit_cache = (f64::NAN, f64::NAN, f64::NAN, false, usize::MAX);
        b.entwurf = Bandfaktor::neu(b.bauart, g.von, g.bis, fs);
        b.faktor_n = b.entwurf.abschnitte();
        if neu {
            b.zuruecksetzen();
        }
        if let Some(f) = self.faltung.as_mut() {
            let form = Bandform { unten: g.bauart.unten.map(|k| (k, g.von)), oben: g.bauart.oben.map(|k| (k, g.bis)) };
            f.band_entwerfen(i, Some(&form));
            b.form = Some(form);
        }
    }

    /// Kantenplan der Weiche aus den Bändern, mit den Grenzen `grenze(platz) → (von, bis)`.
    fn weichen_plan(&self, grenze: impl Fn(usize) -> (f64, f64), plan: &mut [KantenPlan; MAX_KANTEN], bereiche: &mut [usize; MAX_KANTEN + 1]) -> usize {
        let mut n = 0;
        *bereiche = [usize::MAX; MAX_KANTEN + 1];
        for &i in &self.folge[..self.n_folge] {
            let Some(g) = &self.geordnet[i] else { continue };
            let (von, bis) = grenze(i);
            if let Some(k) = g.bauart.unten
                && !g.unten_geteilt
                && n < MAX_KANTEN
            {
                plan[n] = KantenPlan { kante: k, hz: von };
                n += 1;
            }
            bereiche[n] = i;
            if let Some(k) = g.bauart.oben
                && n < MAX_KANTEN
            {
                plan[n] = KantenPlan { kante: k, hz: bis };
                n += 1;
            }
        }
        n
    }

    /// Alle Gleitwerte sofort auf ihr Ziel, Filter für diesen Stand setzen, Zustand leeren.
    pub fn einrasten(&mut self) {
        self.ziele();
        self.ordnen_faellig = false;
        self.eingang.einrasten();
        self.ausgang.einrasten();
        self.mix.einrasten();
        self.solo.einrasten();
        self.abhoeren.einrasten();
        for i in 0..MB_BAENDER {
            self.baender[i].benutzt = false;
            self.band_bauen(i);
            let b = &mut self.baender[i];
            for r in [&mut b.pegel, &mut b.an, &mut b.laut, &mut b.balance, &mut b.schwelle, &mut b.bereich, &mut b.knie, &mut b.ratio, &mut b.kopplung] {
                r.einrasten();
            }
            b.blende.setzen(1.0);
            b.kennlinie = Kennlinie { art: b.kennlinie.art, schwelle: b.schwelle.wert(), bereich: b.bereich.wert(), ratio: b.ratio.wert(), knie: b.knie.wert() };
            b.det_bauart = Bauart { unten: None, oben: None };
            b.det_einfach = false;
            b.det_n = 0;
            // Gain in Ruhe (ohne Regelung), damit die Filter nicht erst hingleiten müssen
            let w = &self.werte.baender[i];
            let an = if w.an { 1.0 } else { 0.0 };
            for c in 0..2 {
                let mut g = linear(self.werte.mix * an * w.pegel);
                if b.ms {
                    let anteil = if c == 0 { 1.0 - w.balance.max(0.0) } else { 1.0 + w.balance.min(0.0) };
                    g *= 1.0 + an * (anteil - 1.0);
                }
                b.gain[c] = if w.stumm { 0.0 } else { g };
            }
        }
        // Weiche des Modus „Minimal“
        let mut plan = [KantenPlan { kante: Kante { m: 4.0 }, hz: 1000.0 }; MAX_KANTEN];
        let mut bereiche = [usize::MAX; MAX_KANTEN + 1];
        let n = self.weichen_plan(|i| self.geordnet[i].map_or((0.0, 0.0), |g| (g.von, g.bis)), &mut plan, &mut bereiche);
        self.weiche_aktiv = 0;
        self.weichen[0] = Weiche::neu();
        self.weichen[1] = Weiche::neu();
        self.weichen[0].setzen(&plan[..n], self.fs, 0);
        self.bereiche[0] = bereiche;
        self.weichen_blende.setzen(1.0);
        self.zuruecksetzen();
        self.takt(0);
    }

    /// Zustand löschen (Filter, Hüllkurven, Verzögerungen), Einstellungen bleiben.
    pub fn zuruecksetzen(&mut self) {
        for b in self.baender.iter_mut() {
            b.zuruecksetzen();
        }
        self.verz.zuruecksetzen();
        self.weichen[0].zuruecksetzen();
        self.weichen[1].zuruecksetzen();
        if let Some(f) = self.faltung.as_mut() {
            f.zuruecksetzen();
        }
        self.takt_rest = 0;
    }

    /// Takt: Gleitwerte weiter, Bau prüfen, Koeffizienten zum neuen Stand gleiten lassen.
    /// `schritte`: Samples bis zum nächsten Takt (0 = sofort setzen).
    #[inline(never)]
    fn takt(&mut self, schritte: u32) {
        if self.ordnen_faellig {
            self.ordnen_faellig = false;
            self.ziele();
        }
        let fs = self.fs;
        self.mix.weiter();
        let mut ab = [Koeff::DURCHLASS; MAX_ABSCHNITTE];
        for i in 0..MB_BAENDER {
            let w = self.werte.baender[i];
            // Bau: stimmt er nicht mehr, Band neutral fahren, umbauen, zurück
            let soll = self.geordnet[i];
            let b = &self.baender[i];
            let anders = match &soll {
                None => b.benutzt,
                Some(g) => {
                    let form = Bandform { unten: g.bauart.unten.map(|k| (k, g.von)), oben: g.bauart.oben.map(|k| (k, g.bis)) };
                    !b.benutzt || !g.bauart.gleich_gebaut(&b.bauart) || Kern::ms_soll(&w) != b.ms || (self.modus == MbModus::Linear && b.form != Some(form))
                }
            };
            if anders {
                let neutral = b.blende.wert() <= 0.0 && !b.blende.laeuft();
                let warten = self.faltung.as_ref().map_or(0, |f| f.latenz() / super::linear::VERZ_TEILE + TAKT as usize);
                if !b.benutzt {
                    // neues Band: beginnt neutral und blendet ein
                    self.band_bauen(i);
                    self.baender[i].blende.setzen(0.0);
                    self.baender[i].sperre = warten;
                } else if soll.is_some() && self.modus == MbModus::Minimal {
                    // die Weiche blendet selbst über; das Band hat keinen eigenen Filterzustand
                    self.band_bauen(i);
                } else if b.sperre > 0 {
                    // der vorige Umbau ist noch nicht hörbar; erst danach den nächsten
                } else if neutral || schritte == 0 {
                    self.band_bauen(i);
                    self.baender[i].sperre = if schritte == 0 { 0 } else { warten };
                } else {
                    self.baender[i].blende.ziel(0.0);
                }
            }
            {
                let b = &mut self.baender[i];
                b.sperre = b.sperre.saturating_sub(schritte as usize);
                if b.benutzt && b.sperre == 0 && self.geordnet[i].is_some() && !anders {
                    b.blende.ziel(1.0);
                }
            }
            let b = &mut self.baender[i];
            if !b.benutzt {
                continue;
            }
            if let Some(g) = &soll
                && !anders
            {
                // nur die Flanken sind anders: sie gleiten ohne Umbau
                b.bauart = g.bauart;
            }
            for (r, k) in b.flanke.iter_mut().zip([b.bauart.unten, b.bauart.oben]) {
                if let Some(k) = k {
                    r.ziel(k.m);
                }
                r.weiter();
            }
            let (von, bis) = (b.von.weiter(), b.bis.weiter());
            b.kopplung.weiter();
            b.kennlinie.schwelle = b.schwelle.weiter();
            b.kennlinie.bereich = b.bereich.weiter();
            b.kennlinie.knie = b.knie.weiter();
            b.kennlinie.ratio = b.ratio.weiter();
            // Detektor: Bereich des Bands oder ein eigener, mit den Flanken des Bands
            let (d_von, d_bis, d_bau) = if w.sc_frei {
                let (a, e) = (w.sc_von.min(w.sc_bis), w.sc_von.max(w.sc_bis));
                let oben_offen = (mp::FREQ_MAX / GLEICH).min(0.45 * fs);
                (a, e, Bauart { unten: (a > mp::FREQ_MIN * GLEICH).then_some(Kante::aus_flanke(w.flanke_unten)), oben: (e < oben_offen).then_some(Kante::aus_flanke(w.flanke_oben)) })
            } else {
                (von, bis, b.bauart)
            };
            let einfach = w.sc_frei || w.sidechain;
            let det_neu = (d_von, d_bis, d_bau, einfach);
            if schritte == 0 || det_neu != b.det_cache {
                let n = bandpass(&d_bau, d_von, d_bis, fs, einfach, &mut ab);
                let umbau = !d_bau.gleiche_weiche(&b.det_bauart) || einfach != b.det_einfach;
                let sofort = umbau || schritte == 0;
                if umbau {
                    b.det_n = n;
                    for s in b.det.iter_mut() {
                        *s = [Svf::neu(); 2];
                    }
                }
                b.det_bauart = d_bau;
                b.det_einfach = einfach;
                for (s, c) in b.det.iter_mut().zip(&ab[..n]) {
                    s[0].ziel(c, if sofort { 0 } else { schritte });
                    s[1].ziel(c, if sofort { 0 } else { schritte });
                }
                b.det_cache = det_neu;
            }
            let d_von = d_von.max(mp::FREQ_MIN);
            let d_bis = d_bis.min(20_000.0).max(d_von);
            let mitte = (d_von * d_bis).sqrt();
            let ueber = b.kennlinie.ueber_schwelle();
            let zeit_neu = (mitte, w.attack, w.release, ueber, b.la_soll);
            if schritte == 0 || zeit_neu != b.zeit_cache {
                b.a_att = koeff(attack_s(w.attack, mitte), fs);
                let (r1, r2) = release_s(w.release);
                b.a_rel1 = koeff(r1, fs);
                b.a_rel2 = koeff(r2, fs);
                // doppelt so langsam laden wie entladen, höchstens 250 ms (M: nach 1 s voll geladen)
                b.a_lade = koeff((2.0 * r2).min(0.25), fs);
                b.a_zu = if ueber { 0.0 } else { koeff(SCHLIESSEN_S, fs) };
                // Lookahead des Bands, mit dem Ausgleich der Laufzeit des Detektors
                let vorhalt = if self.la == 0 {
                    0
                } else {
                    Huellkurve::laufzeit(mitte, fs).clamp(0.0, DETEKTOR_AUSGLEICH_MAX_S * fs).round() as usize
                };
                b.vorlauf[0].lookahead_setzen(b.la_soll, vorhalt);
                b.vorlauf[1].lookahead_setzen(b.la_soll, vorhalt);
                b.zeit_cache = zeit_neu;
            }
        }
        match self.modus {
            MbModus::Dynamisch => {
                self.takt_dynamisch(schritte);
                // die Weiche wird im Modus „Dynamisch“ nur für Solo gebraucht
                if self.solo.wert() > 0.0 || self.solo.laeuft() || schritte == 0 {
                    let s = if self.weiche_aktuell { schritte } else { 0 };
                    self.takt_minimal(s);
                    self.weiche_aktuell = true;
                } else {
                    self.weiche_aktuell = false;
                }
            }
            MbModus::Minimal => {
                self.takt_minimal(schritte);
                self.weiche_aktuell = true;
            }
            MbModus::Linear => {}
        }
    }

    /// Dynamische Bandfilter zum Gain entwerfen, den das Band am Ende des Takts haben soll.
    fn takt_dynamisch(&mut self, schritte: u32) {
        let mut ab = [Koeff::DURCHLASS; MAX_ABSCHNITTE];
        let fs = self.fs;
        for b in self.baender.iter_mut().filter(|b| b.benutzt) {
            let (von, bis) = (b.von.wert(), b.bis.wert());
            let bauart = Bauart { unten: b.bauart.unten.map(|_| Kante { m: b.flanke[0].wert() }), oben: b.bauart.oben.map(|_| Kante { m: b.flanke[1].wert() }) };
            let neu = b.entwurf.bauart != bauart || b.entwurf.von != von || b.entwurf.bis != bis.max(von * 1.000_001);
            if neu {
                b.entwurf = Bandfaktor::neu(bauart, von, bis, fs);
                let n = b.entwurf.abschnitte();
                if n != b.faktor_n {
                    // Abschnitte, die mit der Flanke dazukommen oder wegfallen, sind an dieser
                    // Stelle neutral: leer beginnen
                    let alt = b.faktor_n;
                    for kanal in b.faktor.iter_mut() {
                        for (j, s) in kanal.iter_mut().enumerate() {
                            let (war, ist) = if j < MAX_JE_KANTE { (j < alt.0, j < n.0) } else { (j - MAX_JE_KANTE < alt.1, j - MAX_JE_KANTE < n.1) };
                            if war != ist {
                                *s = Svf::neu();
                            }
                        }
                    }
                    b.faktor_n = n;
                }
            }
            let (nu, no) = b.faktor_n;
            // gekoppelte Kanäle haben denselben Gain: ein Entwurf für beide
            let mut im_feld = f64::NAN;
            for c in 0..2 {
                let g = b.gain[c];
                if g == b.entworfen[c] && !neu && schritte != 0 {
                    continue;
                }
                b.entworfen[c] = g;
                if g != im_feld {
                    b.entwurf.entwerfen(g, &mut ab);
                    im_feld = g;
                }
                for j in (0..nu).chain(MAX_JE_KANTE..MAX_JE_KANTE + no) {
                    b.faktor[c][j].ziel(&ab[j], schritte);
                }
            }
        }
    }

    /// Weiche: Frequenzen gleiten lassen; ändert sich der Bau, die zweite Weiche neu bauen
    /// und überblenden.
    fn takt_minimal(&mut self, schritte: u32) {
        let mut plan = [KantenPlan { kante: Kante { m: 4.0 }, hz: 1000.0 }; MAX_KANTEN];
        let mut bereiche = [usize::MAX; MAX_KANTEN + 1];
        let blendet = self.weichen_blende.laeuft();
        let a = self.weiche_aktiv;
        // Ziel-Plan (Bau)
        let n = self.weichen_plan(|i| self.geordnet[i].map_or((0.0, 0.0), |g| (g.von, g.bis)), &mut plan, &mut bereiche);
        let gleich = self.weichen[a].gleich_gebaut(&plan[..n]) && self.bereiche[a] == bereiche;
        if !gleich && !blendet {
            if schritte == 0 {
                self.weichen[a] = Weiche::neu();
                self.weichen[a].setzen(&plan[..n], self.fs, 0);
                self.bereiche[a] = bereiche;
                self.weichen_blende.setzen(1.0);
                return;
            }
            let neu = 1 - a;
            self.weichen[neu] = Weiche::neu();
            self.weichen[neu].setzen(&plan[..n], self.fs, 0);
            self.bereiche[neu] = bereiche;
            self.weiche_aktiv = neu;
            self.weichen_blende.setzen(0.0);
            self.weichen_blende.ziel(1.0);
            return;
        }
        if gleich {
            // gleitende Grenzen
            let n = self.weichen_plan(|i| (self.baender[i].von.wert(), self.baender[i].bis.wert()), &mut plan, &mut bereiche);
            self.weichen[a].setzen(&plan[..n], self.fs, schritte);
        }
    }

    /// Ein Sample durch die Weiche: jeder Bereich mit dem Gain seines Bands, Lücken unverändert.
    /// `solo` (0 … 1) blendet auf die solo geschalteten Bänder allein über.
    #[inline]
    fn weiche_schritt(&mut self, xd: [f64; 2], solo: f64) -> [f64; 2] {
        let blende = self.weichen_blende.weiter();
        let (werte, baender) = (&self.werte, &self.baender);
        let rechne = |weiche: &mut Weiche, bereiche: &[usize; MAX_KANTEN + 1]| {
            weiche.schritt(xd, |r, s| {
                let i = bereiche[r];
                if i == usize::MAX {
                    // Lücke: unbearbeitet, im Solo stumm
                    [s[0] * (1.0 - solo), s[1] * (1.0 - solo)]
                } else {
                    let b = &baender[i];
                    let anteil = if werte.baender[i].solo { 1.0 } else { 1.0 - solo };
                    b.anwenden(s, [b.gain[0] * anteil, b.gain[1] * anteil])
                }
            })
        };
        let a = self.weiche_aktiv;
        let (erste, zweite) = self.weichen.split_at_mut(1);
        let (aktiv, andere) = if a == 0 { (&mut erste[0], &mut zweite[0]) } else { (&mut zweite[0], &mut erste[0]) };
        let neu = rechne(aktiv, &self.bereiche[a]);
        if blende < 1.0 {
            let alt = rechne(andere, &self.bereiche[1 - a]);
            [alt[0] + blende * (neu[0] - alt[0]), alt[1] + blende * (neu[1] - alt[1])]
        } else {
            neu
        }
    }

    /// Ein Stereo-Sample. `sc`: externe Sidechain desselben Zeitpunkts.
    #[inline]
    pub fn schritt(&mut self, x: [f64; 2], sc: Option<[f64; 2]>) -> [f64; 2] {
        if self.takt_rest == 0 {
            self.takt(TAKT);
            self.takt_rest = TAKT;
        }
        self.takt_rest -= 1;
        let ein = self.eingang.weiter();
        let x = [x[0] * ein, x[1] * ein];
        let mix = self.mix.wert();
        let solo = self.solo.weiter();
        let hoeren = self.abhoeren.weiter();
        let mut gehoert = [0.0; 2];
        // --- Detektor und Regelung je Band ---
        for (i, b) in self.baender.iter_mut().enumerate() {
            if !b.benutzt {
                continue;
            }
            let w = &self.werte.baender[i];
            let quelle = match sc {
                Some(s) if w.sidechain => s,
                _ => x,
            };
            // der Detektor hört immer Links und Rechts
            let mut d = quelle;
            for s in b.det[..b.det_n].iter_mut() {
                d = [s[0].schritt(d[0]), s[1].schritt(d[1])];
            }
            b.det_aus = d;
            if w.abhoeren {
                gehoert = [gehoert[0] + b.det_aus[0], gehoert[1] + b.det_aus[1]];
            }
            let h = [b.huell[0].schritt(d[0]), b.huell[1].schritt(d[1])];
            let kopplung = b.kopplung.wert();
            // Pegel je Kanal in dBFS, nach Kopplung. (M) Die Kopplung mischt die Amplituden:
            // Bei 50 % und einem Auslöser nur rechts regelt links am Vorbild schon −9,7 von
            // −11,6 dB (mit einer Mischung der Pegel in dB wären es −3,9 dB).
            let lauter = h[0].max(h[1]);
            let an = b.an.weiter();
            let pegel_db = b.pegel.weiter();
            let laut = b.laut.weiter();
            let blende = b.blende.weiter();
            let balance = b.balance.weiter();
            // Regelgröße mit dem Vorzeichen „lauter = größer“ (siehe `Ballistik`)
            let richtung = if b.kennlinie.ueber_schwelle() { 1.0 } else { -1.0 };

            // Voll gekoppelter Stereo-Schnellpfad: Ballistik, Vorlauf & Gain nur einmal rechnen
            if !b.ms && kopplung >= 1.0 && !b.kopplung.laeuft() && b.stereo_sync {
                let p = db(lauter);
                b.pegel_det = p;
                b.pegel_max = b.pegel_max.max(p);
                let ziel = richtung * b.kennlinie.gain_db(p).abs();
                let u = b.ballistik[0].schritt(ziel, b.a_att, b.a_rel1, b.a_rel2, b.a_lade, b.a_zu);
                let dyn_db = b.vorlauf[0].schritt(u).abs().copysign(b.kennlinie.bereich);
                let dyn_an = dyn_db * an;
                b.dyn_db = [dyn_an, dyn_an];
                b.dyn_min = b.dyn_min.min(dyn_an);
                b.dyn_max = b.dyn_max.max(dyn_an);
                let gesamt_db = mix * an * (dyn_db + pegel_db);
                let g = (if gesamt_db == 0.0 { 1.0 } else { crate::bausteine::glaettung::db_zu_faktor_schnell(gesamt_db) }) * laut;
                let g_blende = 1.0 + blende * (g - 1.0);
                b.gain = [g_blende, g_blende];
            } else {
                if b.stereo_sync {
                    b.ballistik[1] = b.ballistik[0];
                    let (v0, v1) = b.vorlauf.split_at_mut(1);
                    v1[0].sync_von(&v0[0]);
                    b.stereo_sync = false;
                }
                let pegel = if b.ms {
                    // Mitte/Seite: ganz gekoppelt. Bei „nur Mitte“ / „nur Seite“ wandert der Detektor
                    // mit dem Anteil vom lauteren Kanal zur Hüllkurve des gewählten Anteils, wieder
                    // als Mischung der Amplituden (M: Signal nur links mit −30 dBFS, Schwelle −40,
                    // 100:1 → bei 100 % regelt die Mitte −4,0 dB, wie für ihren eigenen Pegel von
                    // −36 dBFS; bei 50 % −7,4 dB, wie für −32,5 dBFS)
                    let anteil = (kopplung - 1.0).clamp(0.0, 1.0);
                    let eigen = if anteil > 0.0 { b.huell_ms.schritt(0.5 * if w.seite { d[0] - d[1] } else { d[0] + d[1] }) } else { lauter };
                    let p = db(lauter + anteil * (eigen - lauter));
                    [p, p]
                } else {
                    let k = kopplung.clamp(0.0, 1.0);
                    [db(h[0] + k * (lauter - h[0])), db(h[1] + k * (lauter - h[1]))]
                };
                b.pegel_det = pegel[0].max(pegel[1]);
                b.pegel_max = b.pegel_max.max(b.pegel_det);
                for c in 0..2 {
                    let ziel = richtung * b.kennlinie.gain_db(pegel[c]).abs();
                    let u = b.ballistik[c].schritt(ziel, b.a_att, b.a_rel1, b.a_rel2, b.a_lade, b.a_zu);
                    let mut dyn_db = b.vorlauf[c].schritt(u).abs().copysign(b.kennlinie.bereich);
                    if b.ms && kopplung > 1.0 {
                        // nur Mitte bzw. nur Seite: Der andere Anteil bekommt die Pegeländerung
                        // anteilig, linear gemischt (M: bei 50 % und −12 dB am gewählten Anteil
                        // −4,07 dB am anderen = 20·lg(0,5·0,251 + 0,5))
                        let gewaehlt = (c == 1) == w.seite;
                        if !gewaehlt {
                            let p = (kopplung - 1.0).clamp(0.0, 1.0);
                            dyn_db = db((1.0 - p) * crate::bausteine::glaettung::db_zu_faktor_schnell(dyn_db) + p);
                        }
                    }
                    b.dyn_db[c] = dyn_db * an;
                    b.dyn_min = b.dyn_min.min(b.dyn_db[c]);
                    b.dyn_max = b.dyn_max.max(b.dyn_db[c]);
                    let gesamt_db = mix * an * (dyn_db + pegel_db);
                    let mut g = if gesamt_db == 0.0 { 1.0 } else { crate::bausteine::glaettung::db_zu_faktor_schnell(gesamt_db) };
                    if b.ms {
                        // Balance: −1 = nur Mitte (Seite stumm), +1 = nur Seite
                        let anteil = if c == 0 { 1.0 - balance.max(0.0) } else { 1.0 + balance.min(0.0) };
                        g *= 1.0 + an * (anteil - 1.0);
                    }
                    g *= laut;
                    b.gain[c] = 1.0 + blende * (g - 1.0);
                }
            }
        }
        // --- Signalweg ---
        let xd = self.verz.schritt(x);
        let mut y = match self.modus {
            MbModus::Dynamisch => {
                let mut y = xd;
                for b in self.baender.iter_mut().filter(|b| b.benutzt) {
                    let mut v = if b.ms { zu_ms(y) } else { y };
                    let (nu, no) = b.faktor_n;
                    if nu + no == 0 {
                        v = [v[0] * b.gain[0], v[1] * b.gain[1]];
                    } else {
                        for c in 0..2 {
                            let (unten, oben) = b.faktor[c].split_at_mut(MAX_JE_KANTE);
                            for s in unten[..nu].iter_mut().chain(oben[..no].iter_mut()) {
                                v[c] = s.schritt(v[c]);
                            }
                        }
                    }
                    y = if b.ms { zu_lr(v) } else { v };
                }
                if solo > 0.0 {
                    // Solo: die Bänder aus der Weiche (wie im Modus „Minimal“), damit sich solo
                    // gehörte Bänder zum Ganzen ergänzen (M: am Vorbild auf 0,000 dB)
                    let allein = self.weiche_schritt(xd, 1.0);
                    y = [y[0] + solo * (allein[0] - y[0]), y[1] + solo * (allein[1] - y[1])];
                }
                y
            }
            MbModus::Minimal => self.weiche_schritt(xd, solo),
            MbModus::Linear => {
                let f = self.faltung.as_mut().expect("Modus Linear hat eine Faltung");
                let trocken = f.schritt(xd);
                let mut y = [trocken[0] * (1.0 - solo), trocken[1] * (1.0 - solo)];
                for (i, b) in self.baender.iter().enumerate() {
                    if !b.benutzt {
                        continue;
                    }
                    let s = f.band(i);
                    // (1 − solo)·(g − 1) + solo·(Solo? g : 0)
                    let allein = if self.werte.baender[i].solo { solo } else { 0.0 };
                    let g = [(1.0 - solo) * (b.gain[0] - 1.0) + allein * b.gain[0], (1.0 - solo) * (b.gain[1] - 1.0) + allein * b.gain[1]];
                    let v = b.anwenden(s, g);
                    y = [y[0] + v[0], y[1] + v[1]];
                }
                y
            }
        };
        if hoeren > 0.0 {
            y = [y[0] + hoeren * (gehoert[0] - y[0]), y[1] + hoeren * (gehoert[1] - y[1])];
        }
        let aus = self.ausgang.weiter();
        y = [y[0] * aus, y[1] * aus];
        if !(y[0].is_finite() && y[1].is_finite()) {
            // Selbstheilung: Zustand verwerfen, Stille für dieses Sample
            self.geheilt += 1;
            self.zuruecksetzen();
            return [0.0; 2];
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_sidechain_frequenzen_erzeugen_kein_nan_im_zeit_cache() {
        let mut w = Werte::default();
        w.baender[0].benutzt = true;
        w.baender[0].an = true;
        w.baender[0].von = 100.0;
        w.baender[0].bis = 4000.0;
        w.baender[0].bereich = -6.0;
        w.baender[0].sc_frei = true;
        w.baender[0].sc_von = -100.0;
        w.baender[0].sc_bis = -50.0;
        let mut k = Kern::neu(48_000.0, &w, 1);
        for i in 0..64 {
            let s = (std::f64::consts::TAU * 100.0 * i as f64 / 48_000.0).sin() * 0.5;
            let y = k.schritt([s, s], None);
            assert!(y[0].is_finite() && y[1].is_finite());
        }
        let mitte = k.baender[0].zeit_cache.0;
        assert!(
            mitte.is_finite() && mitte >= mp::FREQ_MIN,
            "mitte im zeit_cache darf bei negativen SC-Frequenzen nie NaN sein, war {mitte}"
        );
        // NaN != NaN würde den zeit_cache sonst bei jedem 8-Sample-Takt verfehlen
        assert_eq!(k.baender[0].zeit_cache, k.baender[0].zeit_cache);
    }
}
