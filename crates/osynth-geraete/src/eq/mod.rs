//! Kanal-EQ (OSY-29): bis zu 24 Bänder, jede Kurve entspricht bis kurz vor die halbe
//! Abtastrate ihrem analogen Vorbild ([`soll`]), dynamische Bänder hören auf das eigene Signal
//! oder die externe Sidechain.
//!
//! # Aufbau
//! * [`soll`]: die Soll-Kurven (Vertrag für DSP und Oberfläche).
//! * [`band`]: ein Band mit Glättung seiner Einstellungen, Filterkaskade
//!   ([`crate::bausteine::filter`]), der Blende beim Ein- und Ausschalten und der Überblendung
//!   beim Umbau.
//! * [`dynamik`]: Detektor, Kennlinie und Zeiten der dynamischen Bänder.
//! * [`abhoerer`]: „Band abhören“ und „Auslöser abhören“ auf Wunsch der Oberfläche
//!   ([`Abhoeren`]); rechnet neben dem EQ und blendet hinter dem Ausgang um, ohne die Latenz
//!   zu ändern.
//! * dieses Modul: das Gerät [`KanalEq`] (Parameter, Takt, Kanalwege, Ausgang).
//!
//! # Signalweg
//! Der Block wird in `f64` gewandelt, läuft durch die Bänder in der Reihenfolge ihrer Plätze,
//! bekommt den Ausgangspegel und wird zurück nach `f32` gewandelt. Ein Band wirkt auf beide
//! Kanäle, nur links, nur rechts, auf die Mitte oder die Seite ([`osynth_modell::EqKanal`]).
//! Wirkt kein Band und steht der Ausgang auf 0 dB, bleibt der Block Bit für Bit, wie er war.
//!
//! # Takt
//! Alle [`TAKT`] Samples (unabhängig von der Blockgröße der Engine) schreiten die Glätter der
//! Einstellungen fort, bestimmen die dynamischen Bänder ihren Versatz, und Bänder, an denen
//! sich etwas geändert hat, entwerfen ihre Koeffizienten neu. Dazwischen gleiten die
//! Koeffizienten linear von Sample zu Sample. Ruhende Einstellungen kosten nichts.
//!
//! # Umbau ohne Knacken und ohne Lücke
//! Band an oder aus, Band anlegen oder löschen: Das Band blendet in [`BLENDE_S`] ein bzw. aus.
//! Wechsel von Art, Flanke oder Kanal: Altes und neues Filter rechnen [`UEBERBLENDE_S`] lang
//! nebeneinander und werden überblendet, das Band wirkt durchgehend (ge-17, siehe [`band`]).
//! Frequenz, Gain, Q, Dynamik, Skalierung und Ausgang gleiten in [`GLEITZEIT_S`].
//!
//! # Phasenmodi (OSY-59)
//! * [`Rechenmodus::MinimalPhase`] („Ohne Latenz“): der Weg oben, Latenz 0.
//! * [`Rechenmodus::NatuerlichePhase`]: derselbe Weg, dahinter ein kurzer Korrekturkern, der
//!   Betrag und Phase bis 0,96 · halbe Abtastrate auf das analoge Vorbild bringt; 320 Samples.
//! * [`Rechenmodus::LinearePhase`]: Die Bänder rechnen nicht selbst; ein nullphasiger Kern mit
//!   ihrem Betrag wird gefaltet. Latenz je nach Auflösung.
//!
//! Kernbau und Faltung stehen in [`phase`] und [`faltung`]. Die Latenz steht für die
//! Lebensdauer des Geräts fest: Der Modus gilt ab dem ersten [`Geraet::einrasten`] (das
//! [`crate::Instanz::neu`] außerhalb des Audio-Threads aufruft und das den Speicher für den
//! Modus reserviert); spätere Werte der Parameter Phasenmodus und Auflösung beachtet ein
//! laufendes Gerät nicht. Wechselt der Modus im Projekt, meldet [`crate::latenz`] die neue
//! Latenz, und die Engine baut den Graphen mit einem neuen Gerät neu (sie blendet dabei aus
//! und wieder ein).
//!
//! # Charakter
//! Hinter den Bändern (und dem Kern) die Klangfärbung ([`charakter`]): „Sauber“ rechnet
//! nichts; in „Dezent“ und „Warm“ läuft das Signal durch eine überabgetastete Sättigung, die
//! wie beim Vorbild 3 Samples Latenz meldet. Ob ein Gerät färbt, steht wie der Phasenmodus ab
//! dem ersten Einrasten fest.
//!
//! # Ausgang
//! Danach: Ausgangspegel, Auto Gain ([`AutoGain`]), Balance
//! (Links/Rechts oder Mitte/Seite) und Polarität. Alles gleitet in [`GLEITZEIT_S`].
use crate::bausteine::filter::Entwerfer;
use crate::bausteine::glaettung::{Rampe, db_zu_faktor};
use crate::{Anzeige, Geraet};
use band::{Band, Stueck};
use charakter::Charakter;
use osynth_modell::{DynQuelle, EQ_BAENDER, EqAufloesung, EqCharakter, EqKanal, EqPhasenmodus, EqTyp, eq_param};
use phase::Phase;

pub mod abhoerer;
pub mod angleich;
pub mod anzeige;
pub mod band;
pub mod bandregler;
pub mod charakter;
pub mod dynamik;
pub mod faltung;
pub mod phase;
pub mod soll;
pub mod spektral;

/// Abstand in Samples, in dem Einstellungen fortschreiten und Koeffizienten neu entstehen
pub const TAKT: usize = 16;
/// Zeit, in der Frequenz, Gain, Q, Dynamik, Skalierung und Ausgang zu einem neuen Wert gleiten
pub const GLEITZEIT_S: f64 = 0.020;
/// Dauer der Aus- bzw. Einblende eines Bands (an/aus, anlegen/löschen)
pub const BLENDE_S: f64 = 0.005;
/// Dauer der Überblendung vom alten auf das neue Filter, wenn Art, Flanke oder Kanal eines
/// Bands wechseln (ge-17)
pub const UEBERBLENDE_S: f64 = 0.010;

/// Wie der EQ rechnet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Rechenmodus {
    /// Minimalphasig wie das analoge Vorbild, ohne Latenz
    #[default]
    MinimalPhase,
    /// Betrag und Phase wie das analoge Vorbild, 320 Samples Latenz
    NatuerlichePhase,
    /// Lineare Phase, Latenz nach Auflösung
    LinearePhase,
}

/// Auto Gain: Zahl der Frequenzen, an denen der Betrag des EQ geschätzt wird
pub const AUTO_PUNKTE: usize = 96;
/// Auto Gain: unterste und oberste Frequenz in Hz (M)
pub const AUTO_VON_HZ: f64 = 38.6;
pub const AUTO_BIS_HZ: f64 = 13_600.0;
/// Auto Gain: Frequenzen je Takt, solange sich Einstellungen ändern
const AUTO_JE_TAKT: usize = 4;

/// Auto Gain: schätzt aus den Einstellungen, um wie viel der EQ den Pegel ändert, und gleicht
/// es am Ausgang aus.
///
/// (M) Wie das Vorbild, an 25 Einstellungen gemessen (Glocke, Shelf, Hoch- und Tiefpass,
/// Kerbe, Bandpass, Kippen; Rest höchstens 0,13 dB, im Mittel 0,04 dB): Der Ausgleich ist der
/// Kehrwert des **Mittelwerts des Betrags** (linear, nicht der Leistung) der Kurve aller
/// Bänder über die Frequenz, gleichmäßig über den Logarithmus der Frequenz von 38,6 Hz bis
/// 13,6 kHz (rosa gewichtet). Es zählen die eingestellten Gains mal Gain-Skalierung, nicht
/// die Dynamik; es wird nichts gemessen.
/// (A) Der Kanalweg eines Bands zählt nicht (ein Band nur auf der Mitte zählt wie eines auf
/// beiden Kanälen).
pub struct AutoGain {
    betrag: [f64; AUTO_PUNKTE],
    naechster: usize,
    /// Frequenzen, die seit der letzten Änderung noch zu rechnen sind
    offen: usize,
    signatur: u64,
}

impl AutoGain {
    fn neu() -> AutoGain {
        AutoGain { betrag: [1.0; AUTO_PUNKTE], naechster: 0, offen: AUTO_PUNKTE, signatur: 0 }
    }

    fn frequenz(i: usize) -> f64 {
        AUTO_VON_HZ * (AUTO_BIS_HZ / AUTO_VON_HZ).powf(i as f64 / (AUTO_PUNKTE - 1) as f64)
    }

    fn punkt(baender: &[Band], skalierung: f64, i: usize) -> f64 {
        let f = AutoGain::frequenz(i);
        baender.iter().filter_map(|b| b.vorgabe_statisch(skalierung)).fold(1.0, |h, v| h * v.soll(f).betrag())
    }

    /// Kennzahl der Einstellungen, von denen die Schätzung abhängt.
    fn signatur(baender: &[Band], skalierung: f64) -> u64 {
        let mut s = skalierung.to_bits();
        for (i, b) in baender.iter().enumerate() {
            if let Some(v) = b.vorgabe_statisch(skalierung) {
                let w = v.frequenz.to_bits() ^ v.gain_db.to_bits().rotate_left(17) ^ v.q.to_bits().rotate_left(31) ^ ((v.art as u64) << 8 | (v.ordnung as u64) << 16 | (v.steilwand as u64) << 24 | (v.alt as u64) << 25);
                s = s.wrapping_add(w.rotate_left(i as u32)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            }
        }
        s
    }

    /// Ausgleich in dB aus dem, was bisher gerechnet ist.
    fn ausgleich_db(&self) -> f64 {
        let mittel = self.betrag.iter().sum::<f64>() / AUTO_PUNKTE as f64;
        if mittel.is_finite() && mittel > 1e-6 { (-20.0 * mittel.log10()).clamp(-36.0, 36.0) } else { 36.0 }
    }

    /// Im Takt: einige Frequenzen neu rechnen, wenn sich etwas geändert hat. Liefert den
    /// Ausgleich in dB.
    fn takt(&mut self, baender: &[Band], skalierung: f64) -> f64 {
        let sig = AutoGain::signatur(baender, skalierung);
        if sig != self.signatur {
            self.signatur = sig;
            self.offen = AUTO_PUNKTE;
        }
        for _ in 0..AUTO_JE_TAKT.min(self.offen) {
            self.betrag[self.naechster] = AutoGain::punkt(baender, skalierung, self.naechster);
            self.naechster = (self.naechster + 1) % AUTO_PUNKTE;
            self.offen -= 1;
        }
        self.ausgleich_db()
    }

    /// Alles sofort rechnen (außerhalb des Audio-Threads). Liefert den Ausgleich in dB.
    fn sofort(&mut self, baender: &[Band], skalierung: f64) -> f64 {
        self.signatur = AutoGain::signatur(baender, skalierung);
        for i in 0..AUTO_PUNKTE {
            self.betrag[i] = AutoGain::punkt(baender, skalierung, i);
        }
        self.offen = 0;
        self.ausgleich_db()
    }
}

/// Ausgleich in dB, den Auto Gain für diese Einstellungen wählt (für Oberfläche und Messungen;
/// dieselbe Rechnung wie im Gerät, mit den Werten des Modells statt der geglätteten).
pub fn auto_gain_db(e: &osynth_modell::EqEinstellung) -> f64 {
    let mut summe = 0.0;
    for i in 0..AUTO_PUNKTE {
        let f = AutoGain::frequenz(i);
        summe += e.baender.iter().filter(|b| b.an).fold(1.0, |h, b| h * soll::band_antwort(b, soll::band_gain(e, b), f).betrag());
    }
    let mittel = summe / AUTO_PUNKTE as f64;
    if mittel.is_finite() && mittel > 1e-6 { (-20.0 * mittel.log10()).clamp(-36.0, 36.0) } else { 36.0 }
}

/// Was die Oberfläche am Kanal-EQ abhören kann ([`crate::Geteilt::abhoeren`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Abhoeren {
    /// den Frequenzbereich, auf den das Band wirkt (Solo des Bands)
    Band,
    /// das gefilterte Signal, auf das die Dynamik des Bands hört (Auslöser)
    Ausloeser,
}

/// Code für [`crate::Geteilt::abhoeren`]: Band `platz` (0…23) abhören. 0 heißt „aus“ und ist
/// kein Code eines Bands.
pub const fn abhoeren_code(platz: u8, art: Abhoeren) -> u32 {
    1 + 2 * platz as u32 + art as u32
}

/// Umkehrung von [`abhoeren_code`]; `None` = aus oder kein gültiges Band.
pub fn abhoeren_zerlegen(code: u32) -> Option<(u8, Abhoeren)> {
    let c = code.checked_sub(1)?;
    let platz = c / 2;
    (platz < EQ_BAENDER as u32).then_some((platz as u8, if c % 2 == 0 { Abhoeren::Band } else { Abhoeren::Ausloeser }))
}

pub struct KanalEq {
    abtastrate: f64,
    modus: Rechenmodus,
    /// Modus, Auflösung und Charakter aus den Parametern; gelten ab dem ersten Einrasten (sie
    /// bestimmen die Latenz)
    wunsch: (EqPhasenmodus, EqAufloesung, EqCharakter),
    eingerichtet: bool,
    /// Kernbau und Faltung der Phasenmodi mit Latenz
    phase: Option<Box<Phase>>,
    entwerfer: Entwerfer,
    /// für die Detektorfilter der dynamischen Bänder (ohne Korrekturabschnitt)
    detektor: Entwerfer,
    baender: Box<[Band]>,
    /// Q2: Dynamik je Band im Modus „Band“ (rechnet hinter dem Band dazu)
    regler: Box<[bandregler::Bandregler]>,
    /// Q2: spektrale Dynamik aller Bänder im Modus „Spektral“ (eine Stufe hinter den Bändern)
    spektral: spektral::Stufe,
    /// Q2: Abhören eines Bands oder seines Auslösers (rechnet neben dem EQ, blendet am Ende um)
    abhoerer: abhoerer::Abhoerer,
    /// Q2: „Dynamik umgehen“ je Band und die eingestellte Dynamik (für die klassische Dynamik,
    /// die im Band selbst rechnet: umgangen bekommt das Band die Dynamik 0)
    dyn_umgehen: [bool; EQ_BAENDER],
    dyn_wert: [f64; EQ_BAENDER],
    skalierung: Rampe,
    ausgang_db: Rampe,
    auto_gain: bool,
    auto: AutoGain,
    /// Ausgleich von Auto Gain in dB, geglättet
    auto_db: Rampe,
    /// Balance −1 … +1, geglättet
    balance: Rampe,
    /// 0 = Balance wirkt auf Links/Rechts, 1 = auf Mitte/Seite; gleitet beim Umschalten
    balance_ms: Rampe,
    /// +1 = normal, −1 = Polarität gedreht; gleitet beim Umschalten durch 0
    polung: Rampe,
    /// Klangfärbung hinter den Bändern, vor dem Ausgang
    charakter: Charakter,
    /// Ausgangsmatrix im Augenblick (links aus links, links aus rechts, rechts aus links,
    /// rechts aus rechts), gleitet je Sample
    aus: [f64; 4],
    aus_ziel: [f64; 4],
    aus_delta: [f64; 4],
    aus_rest: u32,
    /// Samples bis zum nächsten Takt
    takt_rest: usize,
    l: Box<[f64]>,
    r: Box<[f64]>,
    /// Eingang vor den Bändern (Quelle der Detektoren)
    eigen: [Box<[f64]>; 2],
    sidechain: [Box<[f64]>; 2],
    /// Stille-Schnellpfad (blockgrößen-invariant)
    hat_signal: bool,
    stille_proben: u32,
    param_geaendert: bool,
}

const AUS_EINS: [f64; 4] = [1.0, 0.0, 0.0, 1.0];

/// Steht die Rampe auf `wert` und will auch nirgends anders hin?
fn steht(r: &Rampe, wert: f64) -> bool {
    r.wert() == wert && r.ziel_wert() == wert && !r.laeuft()
}

impl KanalEq {
    pub fn neu(abtastrate: f64, max_block: usize) -> KanalEq {
        let takt_rate = abtastrate / TAKT as f64;
        let puffer = || vec![0.0f64; max_block].into_boxed_slice();
        KanalEq {
            abtastrate,
            modus: Rechenmodus::MinimalPhase,
            wunsch: (EqPhasenmodus::OhneLatenz, EqAufloesung::Mittel, EqCharakter::Sauber),
            eingerichtet: false,
            phase: None,
            entwerfer: Entwerfer::neu(abtastrate),
            detektor: Entwerfer::ohne_korrektur(abtastrate),
            baender: (0..EQ_BAENDER).map(|_| Band::neu(abtastrate)).collect(),
            regler: (0..EQ_BAENDER).map(|_| bandregler::Bandregler::neu(abtastrate)).collect(),
            spektral: spektral::Stufe::neu(abtastrate),
            abhoerer: abhoerer::Abhoerer::neu(abtastrate),
            dyn_umgehen: [false; EQ_BAENDER],
            dyn_wert: [0.0; EQ_BAENDER],
            skalierung: Rampe::neu(1.0, GLEITZEIT_S, takt_rate),
            ausgang_db: Rampe::neu(0.0, GLEITZEIT_S, takt_rate),
            auto_gain: false,
            auto: AutoGain::neu(),
            auto_db: Rampe::neu(0.0, GLEITZEIT_S, takt_rate),
            balance: Rampe::neu(0.0, GLEITZEIT_S, takt_rate),
            balance_ms: Rampe::neu(0.0, GLEITZEIT_S, takt_rate),
            polung: Rampe::neu(1.0, GLEITZEIT_S, takt_rate),
            charakter: Charakter::neu(abtastrate),
            aus: AUS_EINS,
            aus_ziel: AUS_EINS,
            aus_delta: [0.0; 4],
            aus_rest: 0,
            takt_rest: 0,
            l: puffer(),
            r: puffer(),
            eigen: [puffer(), puffer()],
            sidechain: [puffer(), puffer()],
            hat_signal: false,
            stille_proben: 0,
            param_geaendert: false,
        }
    }

    pub fn modus(&self) -> Rechenmodus {
        self.modus
    }

    /// Zahl der Filterabschnitte zweiter Ordnung, die gerade rechnen (über alle Bänder).
    pub fn abschnitte(&self) -> usize {
        self.baender.iter().map(|b| b.abschnitte()).sum()
    }

    /// Zahl der Filterkerne, die die Phasenmodi seit dem Anlegen gebaut haben.
    pub fn kerne_gebaut(&self) -> u64 {
        self.phase.as_ref().map_or(0, |p| p.gebaut)
    }

    /// Baut gerade ein Phasenmodus an einem neuen Kern oder blendet auf ihn über?
    pub fn kern_im_bau(&self) -> bool {
        self.phase.as_ref().is_some_and(|p| p.baut())
    }

    /// Stand aller Änderungen an den Bändern (für den Kernbau).
    fn stand(&self) -> u64 {
        self.baender.iter().map(|b| b.aenderungen() as u64).sum()
    }

    /// Den Modus aus den Parametern einrichten (einmal, außerhalb des Audio-Threads).
    fn einrichten(&mut self) {
        self.eingerichtet = true;
        let (modus, aufloesung, charakter) = self.wunsch;
        self.charakter.einrichten(charakter);
        match modus {
            EqPhasenmodus::OhneLatenz => {}
            EqPhasenmodus::Natuerlich => {
                self.modus = Rechenmodus::NatuerlichePhase;
                self.phase = Some(Box::new(Phase::natuerlich(self.abtastrate)));
            }
            EqPhasenmodus::Linear => {
                self.modus = Rechenmodus::LinearePhase;
                self.phase = Some(Box::new(Phase::linear(self.abtastrate, aufloesung)));
                for b in self.baender.iter_mut() {
                    b.ohne_filter(true);
                }
                // Q2: Der Regler rechnet dann seine Mischung gegen den Durchlass
                for z in self.regler.iter_mut() {
                    z.linear(true);
                }
            }
        }
    }

    /// Ausgangsmatrix zu Pegel `g` (linear), Balance, Balance-Art und Polung.
    fn matrix(g: f64, balance: f64, ms: f64, polung: f64) -> [f64; 4] {
        // Balance wie beim Vorbild: die abgewandte Seite fällt linear auf 0, die andere bleibt voll
        let (ga, gb) = (g * (1.0 - balance).min(1.0), g * (1.0 + balance).min(1.0));
        let mut m = [ga, 0.0, 0.0, gb];
        if ms != 0.0 {
            // Mitte = (L + R)/2 mit ga, Seite = (L − R)/2 mit gb
            let (a, b) = (0.5 * (ga + gb), 0.5 * (ga - gb));
            let seite = [a, b, b, a];
            for i in 0..4 {
                m[i] += (seite[i] - m[i]) * ms;
            }
        }
        if polung != 1.0 {
            for v in &mut m {
                *v *= polung;
            }
        }
        m
    }

    /// Tut der EQ gerade gar nichts (kein Band wirkt, Ausgang 0 dB)?
    fn ruht(&self) -> bool {
        self.aus == AUS_EINS
            && self.aus_ziel == AUS_EINS
            && self.aus_rest == 0
            && !self.ausgang_db.laeuft()
            && self.ausgang_db.wert() == 0.0
            && self.charakter.ruht()
            && steht(&self.balance, 0.0)
            && steht(&self.balance_ms, 0.0)
            && steht(&self.polung, 1.0)
            && steht(&self.auto_db, 0.0)
            && self.baender.iter().all(|b| b.ruht())
            && self.regler.iter().all(|z| z.ruht())
            && self.spektral.ruht()
            && self.abhoerer.ruht()
    }

    fn takt(&mut self, anzeige: &Anzeige) {
        self.param_geaendert = false;
        let skalierung = self.skalierung.weiter();
        let aus_db = self.ausgang_db.weiter();
        let mut g = if aus_db == 0.0 { 1.0 } else { db_zu_faktor(aus_db) };
        if self.auto_gain {
            let db = self.auto.takt(&self.baender, skalierung);
            self.auto_db.ziel(db);
        } else {
            self.auto_db.ziel(0.0);
        }
        let auto = self.auto_db.weiter();
        if auto != 0.0 {
            g *= db_zu_faktor(auto);
        }
        let ziel = KanalEq::matrix(g, self.balance.weiter(), self.balance_ms.weiter(), self.polung.weiter());
        if ziel != self.aus_ziel || self.aus != ziel {
            self.aus_ziel = ziel;
            for i in 0..4 {
                self.aus_delta[i] = (ziel[i] - self.aus[i]) / TAKT as f64;
            }
            self.aus_rest = TAKT as u32;
        }
        for (platz, ((b, z), az)) in self.baender.iter_mut().zip(self.regler.iter_mut()).zip(&anzeige.band_dyn_db).enumerate() {
            // Q2: Bandregler und spektrale Stufe laufen neben dem Band mit
            let spektral = self.spektral.versatz_db(platz);
            if b.ruht() && z.ruht() && spektral == 0.0 {
                continue;
            }
            if !b.ruht() {
                b.takt(&self.entwerfer, &self.detektor, skalierung, self.abtastrate);
            }
            z.takt(&self.entwerfer, skalierung);
            az.setzen((b.versatz_db() + z.versatz_db() + spektral) as f32);
        }
        self.spektral.takt(skalierung);
        // Q2: Anzeige der Dynamik (Pegel am Auslöser, wirksame Schwelle, Regelung je Frequenz),
        // nur solange die Oberfläche das Gerät groß zeigt
        let zeigen = anzeige.analyzer_an.load(std::sync::atomic::Ordering::Relaxed);
        self.spektral.anzeigen(zeigen);
        if zeigen {
            for (platz, (b, z)) in self.baender.iter().zip(self.regler.iter_mut()).enumerate() {
                let werte = z.anzeige().or_else(|| b.dyn_anzeige().map(|(p, s)| (p, p, s))).or_else(|| self.spektral.band_anzeige(platz).map(|(p, s)| (p, p, s)));
                match werte {
                    Some((pegel, spitze, schwelle)) => anzeige.eq.pegel_schreiben(platz, pegel, spitze, schwelle),
                    None => anzeige.eq.pegel_leeren(platz),
                }
            }
            self.spektral.kurven_schreiben(&anzeige.eq);
        }
        self.abhoerer.takt();
        if self.phase.is_some() {
            let stand = self.stand();
            if let Some(ph) = &mut self.phase {
                ph.takt(&self.baender, stand);
            }
        }
    }

    /// Ausgangsmatrix auf ein Stück anwenden.
    #[inline]
    fn ausgang(&mut self, pl: &mut [f64], pr: &mut [f64]) {
        let len = pl.len();
        let diagonal = self.aus[1] == 0.0 && self.aus[2] == 0.0 && self.aus_ziel[1] == 0.0 && self.aus_ziel[2] == 0.0;
        if diagonal {
            // ohne Kreuzwege: zwei Faktoren (bei gleichem Faktor rechnet das wie vor OSY-59)
            if self.aus_rest > 0 {
                let m = (self.aus_rest as usize).min(len);
                for i in 0..m {
                    self.aus[0] += self.aus_delta[0];
                    self.aus[3] += self.aus_delta[3];
                    pl[i] *= self.aus[0];
                    pr[i] *= self.aus[3];
                }
                self.aus_rest -= m as u32;
                if self.aus_rest == 0 {
                    self.aus = self.aus_ziel;
                }
                for i in m..len {
                    pl[i] *= self.aus[0];
                    pr[i] *= self.aus[3];
                }
            } else if self.aus[0] != 1.0 || self.aus[3] != 1.0 {
                for i in 0..len {
                    pl[i] *= self.aus[0];
                    pr[i] *= self.aus[3];
                }
            }
            return;
        }
        for i in 0..len {
            if self.aus_rest > 0 {
                for k in 0..4 {
                    self.aus[k] += self.aus_delta[k];
                }
                self.aus_rest -= 1;
                if self.aus_rest == 0 {
                    self.aus = self.aus_ziel;
                }
            }
            let (xl, xr) = (pl[i], pr[i]);
            pl[i] = self.aus[0] * xl + self.aus[1] * xr;
            pr[i] = self.aus[2] * xl + self.aus[3] * xr;
        }
    }

    /// Darf der Stille-Schnellpfad rechnen (alle Fahrten, Kernbauten, Blenden & Dynamik in Ruhe)?
    #[inline]
    fn stille_bereit(&self) -> bool {
        if self.param_geaendert
            || self.aus != self.aus_ziel
            || self.aus_rest != 0
            || self.skalierung.laeuft()
            || self.ausgang_db.laeuft()
            || self.auto_db.laeuft()
            || self.balance.laeuft()
            || self.balance_ms.laeuft()
            || self.polung.laeuft()
            || self.charakter.gleitet()
            || !self.abhoerer.stille_bereit()
            || !self.spektral.stille_bereit()
        {
            return false;
        }
        if self.auto_gain {
            if self.auto.offen > 0 || self.auto_db.wert() != self.auto.ausgleich_db() {
                return false;
            }
        } else if self.auto_db.wert() != 0.0 {
            return false;
        }
        if let Some(ph) = &self.phase {
            if !ph.stille_bereit(self.stand()) {
                return false;
            }
        }
        let s = self.skalierung.wert();
        self.baender.iter().all(|b| b.stille_bereit(s))
            && self.regler.iter().all(|z| z.stille_bereit(s))
    }

    #[inline]
    fn zustand_still(&self) -> bool {
        self.charakter.still()
            && self.baender.iter().all(|b| b.zustand_still())
            && self.regler.iter().all(|z| z.zustand_still())
            && self.spektral.zustand_still()
    }

    fn leise_leeren(&mut self) {
        for b in self.baender.iter_mut() {
            b.leise_leeren();
        }
        for z in self.regler.iter_mut() {
            z.leise_leeren();
        }
        self.spektral.leise_leeren();
        if let Some(ph) = &mut self.phase {
            ph.leise_leeren();
        }
        self.charakter.leise_leeren();
        self.abhoerer.leise_leeren();
    }

    #[inline]
    fn stille_vorruecken(&mut self, anzahl: usize, mit_sidechain: bool, anzeige: &Anzeige) {
        if anzahl == 0 {
            return;
        }
        if self.takt_rest == 0 {
            let rem = anzahl % TAKT;
            self.takt_rest = if rem == 0 { 0 } else { TAKT - rem };
        } else if anzahl <= self.takt_rest {
            self.takt_rest -= anzahl;
        } else {
            let nach = anzahl - self.takt_rest;
            let rem = nach % TAKT;
            self.takt_rest = if rem == 0 { 0 } else { TAKT - rem };
        }
        for z in self.regler.iter_mut() {
            z.vorruecken_stille(anzahl);
        }
        self.spektral.vorruecken_stille(anzahl, mit_sidechain);
        if let Some(ph) = &mut self.phase {
            ph.vorruecken_stille(anzahl);
        }
        self.abhoerer.vorruecken_stille(anzahl, mit_sidechain);
        let zeigen = anzeige.analyzer_an.load(std::sync::atomic::Ordering::Relaxed);
        self.spektral.anzeigen(zeigen);
        if zeigen {
            for (platz, (b, z)) in self.baender.iter().zip(self.regler.iter_mut()).enumerate() {
                let werte = z
                    .anzeige()
                    .or_else(|| b.dyn_anzeige().map(|(p, s)| (p, p, s)))
                    .or_else(|| self.spektral.band_anzeige(platz).map(|(p, s)| (p, p, s)));
                match werte {
                    Some((pegel, spitze, schwelle)) => anzeige.eq.pegel_schreiben(platz, pegel, spitze, schwelle),
                    None => anzeige.eq.pegel_leeren(platz),
                }
            }
            self.spektral.kurven_schreiben(&anzeige.eq);
        }
    }

    fn rechne(&mut self, l: &mut [f32], r: &mut [f32], sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        let _denormal = crate::bausteine::denormal::Schutz::an();
        let n = l.len().min(r.len()).min(self.l.len());
        if n == 0 {
            return;
        }
        if self.modus == Rechenmodus::MinimalPhase && self.ruht() {
            for x in &mut l[..n] {
                if !x.is_finite() {
                    *x = 0.0;
                }
            }
            for x in &mut r[..n] {
                if !x.is_finite() {
                    *x = 0.0;
                }
            }
            return;
        }
        let mut start = 0usize;
        if !self.hat_signal && self.stille_bereit() {
            match sidechain {
                Some([a, b]) if a.len() >= n && b.len() >= n => {
                    while start < n && l[start] == 0.0 && r[start] == 0.0 && a[start] == 0.0 && b[start] == 0.0 {
                        start += 1;
                    }
                }
                _ => {
                    while start < n && l[start] == 0.0 && r[start] == 0.0 {
                        start += 1;
                    }
                }
            }
            if start > 0 {
                self.stille_vorruecken(start, sidechain.is_some(), anzeige);
            }
            if start == n {
                return;
            }
            self.hat_signal = true;
            self.stille_proben = 0;
        } else if !self.hat_signal {
            self.hat_signal = true;
            self.stille_proben = 0;
        }
        for i in start..n {
            self.l[i] = if l[i].is_finite() { l[i] as f64 } else { 0.0 };
            self.r[i] = if r[i].is_finite() { r[i] as f64 } else { 0.0 };
        }
        // Quellen der Detektoren
        let (mut mit_eigen, mut mit_sidechain) = (false, false);
        for quelle in self.baender.iter().map(|b| b.braucht_quelle()).chain(self.regler.iter().map(|z| z.braucht_quelle())).chain(self.spektral.braucht_quellen()).chain(std::iter::once(self.abhoerer.braucht_quelle())) {
            match quelle {
                Some(DynQuelle::Sidechain) if sidechain.is_some() => mit_sidechain = true,
                Some(_) => mit_eigen = true,
                None => {}
            }
        }
        if mit_eigen {
            self.eigen[0][start..n].copy_from_slice(&self.l[start..n]);
            self.eigen[1][start..n].copy_from_slice(&self.r[start..n]);
        }
        if let (true, Some([a, b])) = (mit_sidechain, sidechain) {
            for i in start..n.min(a.len()).min(b.len()) {
                self.sidechain[0][i] = if a[i].is_finite() { a[i] as f64 } else { 0.0 };
                self.sidechain[1][i] = if b[i].is_finite() { b[i] as f64 } else { 0.0 };
            }
        }
        let linear = self.modus == Rechenmodus::LinearePhase;
        let mut pos = start;
        while pos < n {
            if self.takt_rest == 0 {
                self.takt(anzeige);
                self.takt_rest = TAKT;
            }
            let len = self.takt_rest.min(n - pos);
            let bis = pos + len;
            {
                let (pl, pr) = (&mut self.l[pos..bis], &mut self.r[pos..bis]);
                let eigen = mit_eigen.then(|| (&self.eigen[0][pos..bis], &self.eigen[1][pos..bis]));
                let sc = mit_sidechain.then(|| (&self.sidechain[0][pos..bis], &self.sidechain[1][pos..bis]));
                // Q2: Eingang (und Sidechain) für das Abhören festhalten, bevor die Bänder rechnen
                self.abhoerer.merken(pl, pr, sc);
                for (b, z) in self.baender.iter_mut().zip(self.regler.iter_mut()) {
                    if b.ruht() && z.ruht() {
                        continue;
                    }
                    // Q2: Der Regler merkt sich den Eingang des Bands und legt hinter dem Band
                    // die Dynamik dazu
                    z.merken(pl, pr);
                    if !b.ruht() {
                        let mut stueck = Stueck { l: pl, r: pr, eigen, sidechain: sc };
                        if linear {
                            b.leerlauf(&stueck);
                        } else {
                            b.rechnen(&mut stueck);
                        }
                    }
                    z.rechnen(pl, pr, eigen, sc);
                }
                // Q2: spektrale Dynamik, vor der Faltung der Phasenmodi (Quelle und Signal sind
                // hier zeitgleich)
                self.spektral.rechnen(pl, pr, eigen, sc);
                if let Some(ph) = &mut self.phase {
                    ph.faltung.rechnen(pl, pr);
                }
                self.charakter.rechnen(pl, pr);
            }
            let (mut pl, mut pr) = (std::mem::take(&mut self.l), std::mem::take(&mut self.r));
            self.ausgang(&mut pl[pos..bis], &mut pr[pos..bis]);
            // Q2: Abhören blendet hinter dem Ausgang um
            self.abhoerer.rechnen(&mut pl[pos..bis], &mut pr[pos..bis]);
            (self.l, self.r) = (pl, pr);
            self.takt_rest -= len;
            pos = bis;
        }
        let mut sauber = true;
        for i in start..n {
            let in_null = l[i] == 0.0 && r[i] == 0.0;
            let sc_null = match sidechain {
                Some([a, b]) if i < a.len() && i < b.len() => a[i] == 0.0 && b[i] == 0.0,
                _ => true,
            };
            let vl = self.l[i] as f32;
            let vr = self.r[i] as f32;
            if !(vl.is_finite() && vr.is_finite()) {
                sauber = false;
            }
            l[i] = vl;
            r[i] = vr;
            if in_null && sc_null && vl == 0.0 && vr == 0.0 {
                self.stille_proben = self.stille_proben.saturating_add(1);
            } else {
                self.stille_proben = 0;
            }
        }
        if !sauber {
            self.zuruecksetzen();
            l[..n].fill(0.0);
            r[..n].fill(0.0);
            return;
        }
        let schwelle = (self.latenz()
            + self.phase.as_ref().map_or(0, |p| p.kern_laenge())
            + self.spektral.latenz()) as u32
            + (0.040 * self.abtastrate).ceil() as u32;
        if self.stille_proben >= schwelle && self.stille_bereit() && self.zustand_still() {
            self.leise_leeren();
            self.hat_signal = false;
            self.stille_proben = 0;
        }
    }
}

impl Geraet for KanalEq {
    fn parameter(&mut self, id: u32, wert: f64) {
        use eq_param::*;
        if !wert.is_finite() {
            return;
        }
        self.param_geaendert = true;
        if let Some((platz, k)) = zerlegen_ext(id) {
            // Q2: Dynamik-Modus, Zeiten in Prozent, Auslöser, Spektral
            if let Some(z) = self.regler.get_mut(platz as usize) {
                z.parameter_ext(k, wert);
                self.spektral.parameter_ext(platz as usize, k, wert);
                self.abhoerer.parameter_ext(platz as usize, k, wert);
            }
            let Some(b) = self.baender.get_mut(platz as usize) else { return };
            match k {
                // Q2: Dynamik umgehen. Bandregler und spektrale Stufe wissen es schon; die
                // klassische Dynamik im Band bekommt die Dynamik 0 (gleitet)
                DYN_UMGEHEN => {
                    self.dyn_umgehen[platz as usize] = wert >= 0.5;
                    b.dynamik(if wert >= 0.5 { 0.0 } else { self.dyn_wert[platz as usize] });
                }
                DYN_MODUS => b.dyn_fremd = wert >= 0.5,
                FORM => b.typ(EqTyp::aus_index(wert.round().max(0.0) as usize)),
                STEILWAND => b.steilwand(wert >= 0.5),
                STAND => b.stand(wert.round().max(0.0) as u8),
                _ => {}
            }
            return;
        }
        let an = wert >= 0.5;
        let stufe = wert.round().max(0.0) as usize;
        let Some((platz, k)) = zerlegen(id) else {
            match id {
                AUSGANG => self.ausgang_db.ziel(wert.clamp(-36.0, 36.0)),
                SKALIERUNG => self.skalierung.ziel(wert.clamp(0.0, 2.0)),
                // Modus und Auflösung bestimmen die Latenz: Sie gelten ab dem ersten Einrasten
                // und bleiben dann für dieses Gerät stehen.
                PHASENMODUS if !self.eingerichtet => self.wunsch.0 = EqPhasenmodus::ALLE[stufe.min(2)],
                AUFLOESUNG if !self.eingerichtet => {
                    self.wunsch.1 = EqAufloesung::ALLE[stufe.min(4)];
                    self.spektral.aufloesung(self.wunsch.1);
                }
                // Ob das Gerät färbt (3 Samples Latenz), steht ab dem ersten Einrasten fest;
                // zwischen „Dezent“ und „Warm“ gleitet es im Lauf.
                CHARAKTER if !self.eingerichtet => self.wunsch.2 = EqCharakter::ALLE[stufe.min(2)],
                CHARAKTER => self.charakter.ziel(EqCharakter::ALLE[stufe.min(2)]),
                AUTO_GAIN => self.auto_gain = an,
                BALANCE => self.balance.ziel(wert.clamp(-1.0, 1.0)),
                BALANCE_ART => self.balance_ms.ziel(if an { 1.0 } else { 0.0 }),
                PHASE_DREHEN => self.polung.ziel(if an { -1.0 } else { 1.0 }),
                _ => {}
            }
            return;
        };
        // Q2: Bandregler und spektrale Stufe führen die Einstellungen des Bands mit
        if let Some(z) = self.regler.get_mut(platz as usize) {
            z.parameter(k, wert);
            self.spektral.parameter(platz as usize, k, wert);
            self.abhoerer.parameter(platz as usize, k, wert);
        }
        let Some(b) = self.baender.get_mut(platz as usize) else { return };
        match k {
            BENUTZT => b.benutzt = an,
            AN => b.an = an,
            // der alte Parameter kennt nur die acht alten Arten
            TYP => b.typ(EqTyp::aus_index(stufe.min(EqTyp::NAMEN_ALT.len() - 1))),
            FREQUENZ => b.frequenz(wert),
            GAIN => b.gain(wert),
            Q => b.q(wert),
            FLANKE => b.flanke(stufe),
            KANAL => b.kanal(EqKanal::ALLE[stufe.min(EqKanal::ALLE.len() - 1)]),
            DYNAMIK => {
                self.dyn_wert[platz as usize] = wert;
                b.dynamik(if self.dyn_umgehen[platz as usize] { 0.0 } else { wert });
            }
            SCHWELLE => b.dyn_e.schwelle_db = wert,
            SCHWELLE_AUTO => b.dyn_e.schwelle_auto = an,
            ATTACK => b.dyn_e.attack_ms = wert,
            RELEASE => b.dyn_e.release_ms = wert,
            DYN_QUELLE => b.dyn_quelle = if an { DynQuelle::Sidechain } else { DynQuelle::Eigen },
            _ => {}
        }
    }

    fn einrasten(&mut self) {
        if !self.eingerichtet {
            self.einrichten();
        }
        self.skalierung.einrasten();
        self.ausgang_db.einrasten();
        self.balance.einrasten();
        self.balance_ms.einrasten();
        self.polung.einrasten();
        self.charakter.einrasten();
        self.takt_rest = 0;
        let s = self.skalierung.wert();
        for b in self.baender.iter_mut() {
            b.einrasten(&self.entwerfer, &self.detektor, s, self.abtastrate);
        }
        for z in self.regler.iter_mut() {
            z.einrasten(&self.entwerfer, s);
        }
        self.spektral.einrasten(s);
        let auto = if self.auto_gain { self.auto.sofort(&self.baender, s) } else { 0.0 };
        self.auto_db.setzen(auto);
        let mut g = db_zu_faktor(self.ausgang_db.wert());
        if auto != 0.0 {
            g *= db_zu_faktor(auto);
        }
        self.aus = KanalEq::matrix(g, self.balance.wert(), self.balance_ms.wert(), self.polung.wert());
        self.aus_ziel = self.aus;
        self.aus_rest = 0;
        let stand = self.stand();
        if let Some(ph) = &mut self.phase {
            ph.einrasten(&self.baender, stand);
        }
        // Q2: Verzug des Abhörens in der Länge der gemeldeten Latenz
        self.abhoerer.einrasten(self.latenz());
        self.hat_signal = false;
        self.stille_proben = 0;
        self.param_geaendert = false;
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        self.rechne(l, r, sidechain, anzeige);
    }

    fn zuruecksetzen(&mut self) {
        for b in self.baender.iter_mut() {
            b.zuruecksetzen();
        }
        for z in self.regler.iter_mut() {
            z.zuruecksetzen();
        }
        self.spektral.zuruecksetzen();
        if let Some(ph) = &mut self.phase {
            ph.zuruecksetzen();
        }
        self.charakter.zuruecksetzen();
        self.abhoerer.zuruecksetzen();
        self.hat_signal = false;
        self.stille_proben = 0;
        self.param_geaendert = false;
    }

    fn abhoeren(&mut self, code: u32) {
        self.param_geaendert = true;
        self.abhoerer.wunsch(abhoeren_zerlegen(code));
    }

    fn latenz(&self) -> usize {
        self.phase.as_ref().map_or(0, |p| p.latenz()) + self.charakter.latenz() + self.spektral.latenz()
    }
}
