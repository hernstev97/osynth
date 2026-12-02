//! Was der Kanal-EQ der Oberfläche über seine Dynamik zeigt (OSY-59, Paket Q2): der Pegel am
//! Auslöser und die wirksame Schwelle je Band und die Regelung je Frequenz der spektralen Bänder.
//!
//! Der Audio-Thread schreibt, die Oberfläche liest; alles sind Atomics, niemand wartet. Gefüllt
//! wird nur, solange die Oberfläche das Gerät groß zeigt ([`crate::Anzeige::analyzer_an`]);
//! sonst bleiben die letzten Werte stehen. Bei anderen Geräten als dem Kanal-EQ ist der Typ leer,
//! alle Lesefunktionen liefern dann „nichts“.
//!
//! Der Versatz des Gains je Band im Augenblick steht weiter in
//! [`crate::Anzeige::band_dyn_db`] (im spektralen Modus: die größte Regelung im Band).
//!
//! # Pegel am Auslöser
//! [`EqAnzeige::ausloeser_db`]: das, worauf die Dynamik des Bands hört, in dBFS, in allen drei
//! Dynamik-Modi. Im Modus „Band“ und „Klassisch“ der Pegel hinter dem Detektorfilter (ein Sinus
//! mit der Spitze −20 dBFS in der Bandmitte ergibt −20), im Modus „Spektral“ der Pegel der
//! lautesten Frequenz im Band nach dem Gewicht des Auslösers. Derselbe Maßstab wie die Schwelle:
//! Liegt der Wert über [`EqAnzeige::schwelle_db`], regelt das Band.
//! [`EqAnzeige::ausloeser_spitze_holen`] liefert den größten Wert seit dem letzten Aufruf.
//!
//! # Regelung je Frequenz (spektrale Bänder)
//! [`EqAnzeige::spektral`] gibt je Band eine [`SpektralKurve`] mit [`SPEKTRAL_PUNKTE`]
//! Stützstellen. Die Stützstellen liegen gleichmäßig über den Logarithmus der Frequenz zwischen
//! `von_hz` und `bis_hz` (dem Bereich, in dem das Band überhaupt regeln kann):
//!
//! ```text
//! f(i) = von_hz · (bis_hz / von_hz)^(i / (SPEKTRAL_PUNKTE − 1))        i = 0 … SPEKTRAL_PUNKTE − 1
//! ```
//!
//! Der Wert ist die Änderung des Gains bei dieser Frequenz in dB **mit Vorzeichen** (negativ =
//! Absenkung, positiv = Anhebung, 0 = dort regelt gerade nichts), mit Gain-Skalierung, ohne den
//! eingestellten Gain des Bands. Fallen mehrere Spektrallinien auf eine Stützstelle, zählt die
//! mit der stärksten Regelung: Schmale Kerben bleiben sichtbar. `von_hz == 0` heißt: Das Band
//! regelt nicht spektral. Die Kurve des Bands im Augenblick ist also `statische Kurve + Wert`.
//!
//! ```ignore
//! let az = &geteilt.anzeige.eq;
//! if let Some(k) = az.spektral(platz) {
//!     let (von, bis) = k.bereich_hz();
//!     if von > 0.0 {
//!         for i in 0..SPEKTRAL_PUNKTE {
//!             let (f, db) = (SpektralKurve::frequenz(von, bis, i), k.db[i].lesen());
//!             // Punkt bei f zeichnen: statische Kurve des Bands bei f plus db
//!         }
//!     }
//! }
//! let pegel = az.ausloeser_db(platz);           // −200 = das Band hört gerade auf nichts
//! let spitze = az.ausloeser_spitze_holen(platz);
//! let schwelle = az.schwelle_db(platz);         // die eingestellte oder die automatische
//! ```
use crate::AtomF32;
use osynth_modell::EQ_BAENDER;
use std::sync::atomic::{AtomicU32, Ordering};

/// Stützstellen der Regelung je Frequenz eines spektralen Bands
pub const SPEKTRAL_PUNKTE: usize = 128;
/// Wert für „kein Pegel“ in dBFS
pub const KEIN_PEGEL_DB: f32 = -200.0;

/// Regelung je Frequenz eines spektralen Bands. Siehe den Modulkopf.
pub struct SpektralKurve {
    /// unterste und oberste Frequenz des Rasters in Hz (0 = das Band regelt nicht spektral)
    pub von_hz: AtomF32,
    pub bis_hz: AtomF32,
    /// Änderung des Gains je Stützstelle in dB, mit Vorzeichen
    pub db: [AtomF32; SPEKTRAL_PUNKTE],
    /// zählt jedes neue Spektrum (steht er still, hat sich die Kurve nicht geändert)
    pub stand: AtomicU32,
}

impl SpektralKurve {
    fn neu() -> SpektralKurve {
        SpektralKurve { von_hz: AtomF32::neu(0.0), bis_hz: AtomF32::neu(0.0), db: std::array::from_fn(|_| AtomF32::neu(0.0)), stand: AtomicU32::new(0) }
    }

    /// Bereich des Rasters in Hz (`von`, `bis`); `von == 0`: keine Kurve.
    pub fn bereich_hz(&self) -> (f32, f32) {
        (self.von_hz.lesen(), self.bis_hz.lesen())
    }

    /// Frequenz der Stützstelle `i` eines Rasters von `von` bis `bis` Hz.
    pub fn frequenz(von: f32, bis: f32, i: usize) -> f32 {
        if !(von > 0.0 && bis > von) {
            return von;
        }
        von * (bis / von).powf(i.min(SPEKTRAL_PUNKTE - 1) as f32 / (SPEKTRAL_PUNKTE - 1) as f32)
    }

    /// Audio-Thread: Kurve schreiben.
    pub(crate) fn schreiben(&self, von_hz: f32, bis_hz: f32, db: &[f32; SPEKTRAL_PUNKTE]) {
        self.von_hz.setzen(von_hz);
        self.bis_hz.setzen(bis_hz);
        for (a, v) in self.db.iter().zip(db) {
            a.setzen(*v);
        }
        self.stand.fetch_add(1, Ordering::Relaxed);
    }

    /// Audio-Thread: Das Band regelt nicht (mehr) spektral.
    pub(crate) fn leeren(&self) {
        if self.von_hz.lesen() != 0.0 {
            self.von_hz.setzen(0.0);
            self.bis_hz.setzen(0.0);
            for a in &self.db {
                a.setzen(0.0);
            }
            self.stand.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Anzeige eines Bands.
struct BandAnzeige {
    ausloeser_db: AtomF32,
    ausloeser_spitze_db: AtomF32,
    schwelle_db: AtomF32,
    spektral: SpektralKurve,
}

/// Anzeige der Dynamik des Kanal-EQ. Siehe den Modulkopf.
pub struct EqAnzeige {
    baender: Box<[BandAnzeige]>,
}

impl EqAnzeige {
    /// `eq`: Das Gerät ist ein Kanal-EQ; sonst bleibt die Anzeige leer.
    pub fn neu(eq: bool) -> EqAnzeige {
        let n = if eq { EQ_BAENDER } else { 0 };
        EqAnzeige {
            baender: (0..n)
                .map(|_| BandAnzeige { ausloeser_db: AtomF32::neu(KEIN_PEGEL_DB), ausloeser_spitze_db: AtomF32::neu(KEIN_PEGEL_DB), schwelle_db: AtomF32::neu(KEIN_PEGEL_DB), spektral: SpektralKurve::neu() })
                .collect(),
        }
    }

    /// Pegel am Auslöser des Bands im Augenblick in dBFS ([`KEIN_PEGEL_DB`]: Das Band hat keine
    /// Dynamik, oder sie ruht).
    pub fn ausloeser_db(&self, platz: u8) -> f32 {
        self.baender.get(platz as usize).map_or(KEIN_PEGEL_DB, |b| b.ausloeser_db.lesen())
    }

    /// Größter Pegel am Auslöser seit dem letzten Aufruf in dBFS.
    pub fn ausloeser_spitze_holen(&self, platz: u8) -> f32 {
        self.baender.get(platz as usize).map_or(KEIN_PEGEL_DB, |b| b.ausloeser_spitze_db.tauschen(KEIN_PEGEL_DB))
    }

    /// Wirksame Schwelle des Bands in dBFS: die eingestellte oder, bei automatischer Schwelle,
    /// die im Augenblick geltende ([`KEIN_PEGEL_DB`]: keine Dynamik, oder die automatische
    /// Schwelle hat noch nichts gelernt).
    pub fn schwelle_db(&self, platz: u8) -> f32 {
        self.baender.get(platz as usize).map_or(KEIN_PEGEL_DB, |b| b.schwelle_db.lesen())
    }

    /// Regelung je Frequenz des Bands (`None`: kein Kanal-EQ oder kein solcher Platz).
    pub fn spektral(&self, platz: u8) -> Option<&SpektralKurve> {
        self.baender.get(platz as usize).map(|b| &b.spektral)
    }

    /// Audio-Thread: Pegel am Auslöser (im Augenblick und größter seit dem letzten Schreiben)
    /// und wirksame Schwelle eines Bands.
    pub(crate) fn pegel_schreiben(&self, platz: usize, pegel_db: f64, spitze_db: f64, schwelle_db: f64) {
        let Some(b) = self.baender.get(platz) else { return };
        let sauber = |v: f64| if v.is_finite() { (v as f32).max(KEIN_PEGEL_DB) } else { KEIN_PEGEL_DB };
        b.ausloeser_db.setzen(sauber(pegel_db));
        b.ausloeser_spitze_db.anheben(sauber(spitze_db.max(pegel_db)));
        b.schwelle_db.setzen(sauber(schwelle_db));
    }

    /// Audio-Thread: Das Band hat keine Dynamik (mehr).
    pub(crate) fn pegel_leeren(&self, platz: usize) {
        let Some(b) = self.baender.get(platz) else { return };
        if b.ausloeser_db.lesen() != KEIN_PEGEL_DB || b.schwelle_db.lesen() != KEIN_PEGEL_DB {
            b.ausloeser_db.setzen(KEIN_PEGEL_DB);
            b.schwelle_db.setzen(KEIN_PEGEL_DB);
        }
    }
}
