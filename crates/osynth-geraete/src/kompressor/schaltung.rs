//! Die sieben Schaltungstypen als Tabelle. **Die eine Stelle, an der ein Typ nachjustiert
//! wird**, wenn später Messungen (Plugin Doctor o. Ä.) vorliegen.
//!
//! Jede Zeile beschreibt, was einen Typ ausmacht: Topologie, Detektor, Knie, Ratio-Gesetz,
//! Reduktionsgrenze, Zeitverhalten, Bassgewichtung der Detektion und Färbung. Der Rechenkern
//! (`kern.rs`) und die Kennlinie (`kennlinie.rs`) lesen nur diese Tabelle.
//!
//! ## Woher die Werte kommen
//!
//! Grundlage ist `docs/geraete-recherche/logic-kompressor.md`, Abschnitt 3.1 (Messungen von
//! H. Lagerfeldt am Vorbild) und Abschnitt 9 (empfohlene Modellierung). Kennzeichnung in den
//! Kommentaren:
//!
//! * **(B)** belegt (Handbuch des Herstellers),
//! * **(M)** Messung Dritter am Vorbild (qualitativ: „klein“, „mittel“, „stark“; Zahlen nur
//!   für die Reduktionsgrenzen),
//! * **(A)** Annahme: Die Recherche belegt die Eigenschaft höchstens dem Namen nach, die Zahl
//!   ist frei gewählt und hier leicht zu ändern.
//!
//! **Alle Zahlen außer den Reduktionsgrenzen sind Annahmen (A)**, weil es für das Vorbild
//! keine veröffentlichten Kennlinien, Zeitkonstanten oder Klirrwerte gibt.
use osynth_modell::{KompTyp, komp_param};

/// Wo der Detektor abgreift.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topologie {
    /// Feed-forward: Der Detektor sieht das Eingangs- bzw. Sidechain-Signal.
    Vorwaerts,
    /// Feedback: Der Detektor sieht den geregelten Pegel. Folge: Der Attack wird mit
    /// steigender Ratio und größerem Pegelsprung schneller (die wirksame Zeitkonstante ist um
    /// die Schleifenverstärkung kürzer), die Kompression setzt weicher ein.
    Rueckwaerts,
}

/// Was der Detektor misst.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Detektor {
    /// Spitzenwert oder RMS nach dem Schalter „Messart“ (nur der Digital-Typ); RMS als
    /// Leistungsmittel mit dieser Zeitkonstante in ms
    Waehlbar { rms_ms: f64 },
    /// Spitzenwert
    Spitze,
    /// RMS als Leistungsmittel mit dieser Zeitkonstante in ms. Mit [`Zeiten::Automatik`] ist
    /// dieses Mittel zugleich die ganze Ballistik.
    Rms { rms_ms: f64 },
}

/// Knie der Kennlinie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Knie {
    /// Der Regler „Knie“ (0 … 1) bestimmt die Breite: `weg(knie) · KNIE_MAX_DB`.
    Regler(Weg),
    /// Festes Knie dieser Breite in dB, der Regler wirkt nicht.
    Fest(f64),
}

/// Wie ein Nennwert (auf 0 … 1 normiert) auf die Wirkung abgebildet wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weg {
    /// Wirkung proportional zum Nennwert
    Linear,
    /// „Umgekehrte Glockenkurve“ (M): Der Regler wirkt an den Enden stärker als in der Mitte.
    /// Auslegung (A): `n + 0,5 · sin(2πn) / (2π)`, Steigung 1,5 an den Enden, 0,5 in der Mitte.
    Glocke,
    /// „Sanft logarithmisch“ (M), nur für die Ratio. Auslegung (A):
    /// `R' = 1 + 20 · ln(1 + (R − 1) / 20)`; 2:1 bleibt etwa 2:1, 30:1 wirkt wie etwa 19:1.
    Log,
}

impl Weg {
    /// Normierten Nennwert 0 … 1 abbilden (nur `Linear` und `Glocke`; `Log` gilt für die
    /// Ratio und wird in [`Schaltung::ratio_wirksam`] gerechnet).
    pub fn normiert(self, n: f64) -> f64 {
        let n = n.clamp(0.0, 1.0);
        match self {
            Weg::Linear | Weg::Log => n,
            Weg::Glocke => n + 0.5 * (std::f64::consts::TAU * n).sin() / std::f64::consts::TAU,
        }
    }
}

/// Obergrenze der Pegelminderung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grenze {
    /// größte Pegelminderung in dB bei Ratio 30:1 (M: Cheat Sheet)
    pub db: f64,
    /// Abhängigkeit von der Ratio: Grenze = `db · ((1 − 1/R) / (1 − 1/30))^exponent`.
    /// 0 = keine. (M qualitativ: „schwach“, „mittel“, „stark“; für „stark“ ist ein Punkt
    /// gemessen: 1,3:1 ergibt etwa 5 dB, daraus der Exponent 1,35. Sonst A.)
    pub exponent: f64,
    /// Wie weich die Grenze erreicht wird: Anteil der Grenze, über den die Kennlinie
    /// exponentiell einläuft. 0 = harte Kante, 1 = die ganze Kennlinie läuft sanft gegen die
    /// Grenze (die wirksame Ratio sinkt dann schon weit darunter). (A)
    pub weich: f64,
}

/// Zeitverhalten.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zeiten {
    /// Attack und Release kommen von den Reglern, multipliziert mit diesen Faktoren. Die
    /// Faktoren drücken aus, dass gleiche Nennwerte je Typ verschieden wirken (M); die Zahlen
    /// sind Annahmen. Bezug ist der Digital-Typ (Faktor 1: Nennwert = Zeitkonstante 63 %).
    Regler { attack: f64, release: f64 },
    /// Keine Regler: Die Zeiten folgen allein dem RMS-Detektor ([`Detektor::Rms`]).
    Automatik,
}

/// Form des Release.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReleaseForm {
    /// Anteil der Pegelminderung, den die langsame Stufe hält (0 = einstufig)
    pub anteil: f64,
    /// Release der schnellen Stufe = Reglerwert · dieser Faktor
    pub schnell: f64,
    /// Release der langsamen Stufe = Reglerwert · dieser Faktor
    pub langsam: f64,
    /// Übergangszeit (Aufladen der langsamen Stufe) = Reglerwert · dieser Faktor, begrenzt auf
    /// `uebergang_ms`
    pub uebergang: f64,
    /// Grenzen der Übergangszeit in ms (kleinste, größte)
    pub uebergang_ms: (f64, f64),
}

impl ReleaseForm {
    /// einstufig: das Release ist der Reglerwert
    pub const EINFACH: ReleaseForm = ReleaseForm { anteil: 0.0, schnell: 1.0, langsam: 1.0, uebergang: 1.0, uebergang_ms: (50.0, 1000.0) };
}

/// Release mit eingeschaltetem „Release automatisch“. Belegt ist nur (M): Die Automatik
/// verstellt um den Reglerwert herum, der Regler bleibt der Ausgangspunkt. Rechenweg und
/// Zahlen sind eine **Annahme**: Nach kurzen Spitzen löst der Kompressor doppelt so schnell
/// wie eingestellt, nach anhaltender Kompression viermal so langsam; „anhaltend“ heißt etwa
/// das Dreifache der eingestellten Zeit (mindestens 100 ms, höchstens 2 s).
pub const AUTO_RELEASE: ReleaseForm = ReleaseForm { anteil: 1.0, schnell: 0.5, langsam: 4.0, uebergang: 3.0, uebergang_ms: (100.0, 2000.0) };

/// Tiefen-Shelf im Detektorweg („versteckte Bassabhängigkeit der Detektion“, M: Tiefe Töne
/// lösen mehr Kompression aus). Eckfrequenz und Hub sind Annahmen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bass {
    pub hz: f64,
    /// Anhebung der Tiefen im Detektor in dB (0 = frequenzlinear)
    pub db: f64,
}

/// Färbung: ungerade Harmonische, erzeugt hinter der Regelstufe.
///
/// Anteil der 3. Harmonischen bezogen auf die Grundwelle (0,01 = 1 %):
/// `h3 = min(max, fest · min(1, GR / 1 dB) + je_db · GR + einsatz_je_db · (GR − GR_träge)₊)`,
/// mit GR = Pegelminderung in dB. Ohne Pegelminderung ist die Färbung 0: Kein Typ färbt, solange
/// er nicht komprimiert (M: Hallum).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Klirr {
    /// fester Anteil, sobald komprimiert wird („Sättigung fest“, M)
    pub fest: f64,
    /// Anteil je dB Pegelminderung („hängt von der Kompressionsmenge ab“, M)
    pub je_db: f64,
    /// Anteil je dB, um die die Pegelminderung ihrem trägen Mittel (300 ms) vorauseilt
    /// („vor allem beim Einsetzen der Reduktion“, M)
    pub einsatz_je_db: f64,
    /// 5. Harmonische im Verhältnis zur 3. (0 = nur die 3.)
    pub h5: f64,
    /// Obergrenze für `h3`
    pub max: f64,
}

impl Klirr {
    pub const KEINER: Klirr = Klirr { fest: 0.0, je_db: 0.0, einsatz_je_db: 0.0, h5: 0.0, max: 0.0 };

    pub fn aktiv(&self) -> bool {
        self.max > 0.0
    }
}

/// Ein Schaltungstyp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Schaltung {
    pub typ: KompTyp,
    pub topologie: Topologie,
    pub detektor: Detektor,
    pub knie: Knie,
    /// Nennwert der Ratio → wirksame Ratio
    pub ratio: Weg,
    pub grenze: Grenze,
    pub zeiten: Zeiten,
    /// Release ohne „Release automatisch“
    pub release: ReleaseForm,
    /// Haltezeit in ms: So lange bleibt die Pegelminderung nach einer Spitze stehen, bevor das
    /// Release beginnt (gleitendes Maximum). Sie überbrückt die Halbwellen aller Töne oberhalb
    /// von `1 / (2 · Haltezeit)`; für diese Töne folgt der Faktor der einzelnen Schwingung
    /// nicht, es entsteht weder Klirr noch Aliasing durch die Regelung. Darunter verzerren
    /// schnelle Zeiten den Ton wie bei analogen Geräten (gewollt: „Verzerrung wächst mit
    /// kürzerem Release“, M). Alle Werte sind Annahmen; sie staffeln, wie stark ein Typ bei
    /// schnellen Zeiten im Bass verzerrt: Digital 15 ms (sauber ab 33 Hz), Opto 10 ms (die
    /// Zelle ist träge), die VCA-Typen 5 ms (ab 100 Hz), Vintage-FET 4 ms, Studio-FET 2 ms
    /// (ab 250 Hz; „bei kurzen Zeiten der am stärksten verzerrende Typ“, M).
    pub halten_ms: f64,
    pub bass: Bass,
    pub klirr: Klirr,
}

/// Die Tabelle, in der Reihenfolge von [`KompTyp::ALLE`].
pub static SCHALTUNGEN: [Schaltung; 7] = [
    // Vorbild: der saubere digitale Typ. Feed-forward (M), Peak oder RMS (B), frequenzlinear
    // (M), praktisch ohne Klirr (M), Reduktion bis 48 dB, schwach von der Ratio abhängig (M).
    // Knie einstellbar, Nennwert wirkt als „umgekehrte Glocke“ (M). Hier: gar keine Färbung,
    // geglätteter entkoppelter Detektor in der Log-Domäne (Literatur, GMR12). RMS-Zeit (A).
    // Haltezeit 15 ms (A): Am Vorbild ist gemessen, dass dieser Typ selbst bei 40 Hz mit
    // Attack 0 und Release 5 ms kaum klirrt (3. Harmonische unter −56 dB) und ein
    // „vergleichsweise langsames Release“ hat. Beides erklärt eine Haltezeit; belegt ist sie
    // nicht.
    Schaltung {
        typ: KompTyp::Digital,
        topologie: Topologie::Vorwaerts,
        detektor: Detektor::Waehlbar { rms_ms: 20.0 },
        knie: Knie::Regler(Weg::Glocke),
        ratio: Weg::Linear,
        grenze: Grenze { db: 48.0, exponent: 0.15, weich: 0.1 },
        zeiten: Zeiten::Regler { attack: 1.0, release: 1.0 },
        release: ReleaseForm::EINFACH,
        halten_ms: 15.0,
        bass: Bass { hz: 150.0, db: 0.0 },
        klirr: Klirr::KEINER,
    },
    // Vorbild: Studio-VCA. Feedback (M), Peak (M, B), festes weiches Knie (M), Ratio als
    // sanfte umgekehrte Glocke (M), Grenze 36 dB, stark von der Ratio abhängig (M: 1,3:1 → 5 dB),
    // kleine Bassgewichtung (M), Klirr hoch und abhängig von der Kompressionsmenge (M), schneller
    // und linearer als der Bus-Typ (M).
    Schaltung {
        typ: KompTyp::StudioVca,
        topologie: Topologie::Rueckwaerts,
        detektor: Detektor::Spitze,
        knie: Knie::Fest(12.0),
        ratio: Weg::Glocke,
        grenze: Grenze { db: 36.0, exponent: 1.35, weich: 0.2 },
        zeiten: Zeiten::Regler { attack: 1.5, release: 0.7 },
        release: ReleaseForm::EINFACH,
        halten_ms: 5.0,
        bass: Bass { hz: 150.0, db: 1.0 },
        klirr: Klirr { fest: 0.0, je_db: 0.0006, einsatz_je_db: 0.0, h5: 0.3, max: 0.02 },
    },
    // Vorbild: Studio-FET. Feedback (M, B), Peak (M), festes sanftes Knie (M), Ratio linear
    // (M), Grenze 26 dB, mittel von der Ratio abhängig (M), kleine Bassgewichtung (M), Klirr
    // hoch und abhängig von der Kompressionsmenge, bei kurzen Zeiten der am stärksten
    // verzerrende Typ (M); deutlich schneller als die VCA-Typen (Hörvergleiche).
    Schaltung {
        typ: KompTyp::StudioFet,
        topologie: Topologie::Rueckwaerts,
        detektor: Detektor::Spitze,
        knie: Knie::Fest(6.0),
        ratio: Weg::Linear,
        grenze: Grenze { db: 26.0, exponent: 0.6, weich: 0.2 },
        zeiten: Zeiten::Regler { attack: 0.5, release: 0.5 },
        release: ReleaseForm::EINFACH,
        halten_ms: 2.0,
        bass: Bass { hz: 150.0, db: 1.0 },
        klirr: Klirr { fest: 0.0, je_db: 0.0008, einsatz_je_db: 0.0, h5: 0.4, max: 0.03 },
    },
    // Vorbild: klassischer VCA ohne Zeitregler. Feed-forward, RMS (M, B für die Hardware),
    // festes weiches Knie (M), Grenze 44 dB, schwach abhängig (M), kleine Bassgewichtung (M).
    // Zeiten: Leistungsmittel mit 35 ms; das ergibt die Handbuchwerte der Hardware (Attack
    // 15/5/3 ms für 10/20/30 dB, Release 120 bis 125 dB/s; B für die Hardware, A für das
    // Vorbild). Klirr „mittel, 3. betont, abhängig von der Kompressionsmenge“ (M): Die
    // Welligkeit des Leistungsmittels bei der doppelten Signalfrequenz erzeugt genau das von
    // selbst (3. Harmonische, fällt mit 6 dB je Oktave wie im Handbuch der Hardware); dazu
    // ein kleiner fester Zusatz je dB.
    Schaltung {
        typ: KompTyp::KlassikVca,
        topologie: Topologie::Vorwaerts,
        detektor: Detektor::Rms { rms_ms: 35.0 },
        knie: Knie::Fest(10.0),
        ratio: Weg::Linear,
        grenze: Grenze { db: 44.0, exponent: 0.15, weich: 0.1 },
        zeiten: Zeiten::Automatik,
        release: ReleaseForm::EINFACH,
        halten_ms: 0.0,
        bass: Bass { hz: 150.0, db: 1.0 },
        klirr: Klirr { fest: 0.0, je_db: 0.0001, einsatz_je_db: 0.0, h5: 0.0, max: 0.005 },
    },
    // Vorbild: Bus-VCA. Feed-forward (M), Peak (M, B), Knie einstellbar und linear
    // proportional (M), Ratio linear (M), Grenze 48 dB ohne Ratio-Abhängigkeit (M), mittlere
    // Bassgewichtung (M), Klirr hoch und fest (M). Rauschen des Vorbilds: nicht gebaut.
    Schaltung {
        typ: KompTyp::BusVca,
        topologie: Topologie::Vorwaerts,
        detektor: Detektor::Spitze,
        knie: Knie::Regler(Weg::Linear),
        ratio: Weg::Linear,
        grenze: Grenze { db: 48.0, exponent: 0.0, weich: 0.1 },
        zeiten: Zeiten::Regler { attack: 1.0, release: 0.8 },
        release: ReleaseForm::EINFACH,
        halten_ms: 5.0,
        bass: Bass { hz: 150.0, db: 2.0 },
        klirr: Klirr { fest: 0.005, je_db: 0.0, einsatz_je_db: 0.0, h5: 0.3, max: 0.02 },
    },
    // Vorbild: Vintage-FET. Feedback (M, B), Peak (M), Knie einstellbar und linear
    // proportional (M), Ratio linear mit logarithmischem Knie nahe der Reduktionsgrenze (M),
    // Grenze nur 19 dB ohne Ratio-Abhängigkeit (M), mittlere Bassgewichtung (M), Klirr hoch und
    // fest, rauer als der Studio-FET (M). Rauschen des Vorbilds: nicht gebaut.
    Schaltung {
        typ: KompTyp::VintageFet,
        topologie: Topologie::Rueckwaerts,
        detektor: Detektor::Spitze,
        knie: Knie::Regler(Weg::Linear),
        ratio: Weg::Linear,
        grenze: Grenze { db: 19.0, exponent: 0.0, weich: 0.5 },
        zeiten: Zeiten::Regler { attack: 0.5, release: 0.5 },
        release: ReleaseForm::EINFACH,
        halten_ms: 4.0,
        bass: Bass { hz: 150.0, db: 2.0 },
        klirr: Klirr { fest: 0.007, je_db: 0.0, einsatz_je_db: 0.0, h5: 0.4, max: 0.03 },
    },
    // Vorbild: Opto. Feedback (M), „Peak-ish“ (M), Knie einstellbar und linear proportional
    // (M), Ratio sanft logarithmisch (M), Grenze 41 dB ohne Ratio-Abhängigkeit (M), starke
    // Bassgewichtung (M), Klirr gering, vor allem beim Einsetzen der Reduktion (M), sanftes
    // Transientenverhalten und nichtlineares Release (B), kein echtes zweistufiges Release
    // wie bei der Hardware (M). Hier (A): langsamerer Attack, und ein Drittel der
    // Pegelminderung löst nach anhaltender Kompression fünfmal langsamer als eingestellt.
    // Rauschen des Vorbilds: nicht gebaut.
    Schaltung {
        typ: KompTyp::Opto,
        topologie: Topologie::Rueckwaerts,
        detektor: Detektor::Spitze,
        knie: Knie::Regler(Weg::Linear),
        ratio: Weg::Log,
        grenze: Grenze { db: 41.0, exponent: 0.0, weich: 0.3 },
        zeiten: Zeiten::Regler { attack: 3.0, release: 1.0 },
        release: ReleaseForm { anteil: 0.33, schnell: 1.0, langsam: 5.0, uebergang: 4.0, uebergang_ms: (200.0, 3000.0) },
        halten_ms: 10.0,
        bass: Bass { hz: 150.0, db: 4.0 },
        klirr: Klirr { fest: 0.0005, je_db: 0.0, einsatz_je_db: 0.0015, h5: 0.2, max: 0.01 },
    },
];

/// Größte Kniebreite in dB (Regler „Knie“ auf 1). **Annahme**: Die Recherche belegt keine
/// Zahl. Anhaltspunkt (M): Beim Bus-Typ mit Knie 1,0 und 2:1 liegt die Ratio über einen
/// weiten Pegelbereich erst bei etwa 1,5:1; mit 30 dB ist 2:1 erst 15 dB über der Schwelle
/// erreicht.
pub const KNIE_MAX_DB: f64 = 30.0;

/// Größte wirksame Steigung `1 − 1/R` (hält die Schleifenverstärkung der Feedback-Typen endlich)
pub const STEIGUNG_MAX: f64 = 0.98;

impl Schaltung {
    pub fn von(typ: KompTyp) -> &'static Schaltung {
        &SCHALTUNGEN[typ as usize]
    }

    /// Wirksame Kniebreite in dB zum Regler `knee` (0 … 1).
    pub fn knie_db(&self, knee: f64) -> f64 {
        match self.knie {
            Knie::Regler(weg) => weg.normiert(knee) * KNIE_MAX_DB,
            Knie::Fest(db) => db,
        }
    }

    /// Wirksame Ratio zum Nennwert `ratio` (≥ 1).
    pub fn ratio_wirksam(&self, ratio: f64) -> f64 {
        let r = ratio.max(1.0);
        match self.ratio {
            Weg::Linear => r,
            Weg::Glocke => match komp_param::bereich(komp_param::RATIO) {
                Some(b) => b.wert(Weg::Glocke.normiert(b.normiert(r))),
                None => r,
            },
            Weg::Log => 1.0 + 20.0 * (1.0 + (r - 1.0) / 20.0).ln(),
        }
    }

    /// Steigung der Pegelminderung oberhalb des Knies, `1 − 1/R'` (0 = keine Kompression).
    pub fn steigung(&self, ratio: f64) -> f64 {
        (1.0 - 1.0 / self.ratio_wirksam(ratio)).clamp(0.0, STEIGUNG_MAX)
    }

    /// Reduktionsgrenze in dB zum Nennwert `ratio`.
    pub fn grenze_db(&self, ratio: f64) -> f64 {
        let r = ratio.max(1.0);
        if self.grenze.exponent <= 0.0 {
            return self.grenze.db;
        }
        self.grenze.db * (((1.0 - 1.0 / r) / (1.0 - 1.0 / 30.0)).clamp(0.0, 1.0)).powf(self.grenze.exponent)
    }

    /// Zeitkonstanten (Sekunden, 63 %) zu den Reglern in ms: Attack, Release.
    pub fn zeiten_s(&self, attack_ms: f64, release_ms: f64) -> (f64, f64) {
        match self.zeiten {
            Zeiten::Regler { attack, release } => (attack_ms.max(0.0) * attack / 1000.0, release_ms.max(1.0) * release / 1000.0),
            Zeiten::Automatik => (0.0, 0.0),
        }
    }

    /// Zeitkonstante des RMS-Detektors in Sekunden, wenn der Typ mit diesen Einstellungen RMS
    /// misst.
    pub fn rms_s(&self, rms_gewaehlt: bool) -> Option<f64> {
        match self.detektor {
            Detektor::Waehlbar { rms_ms } if rms_gewaehlt => Some(rms_ms / 1000.0),
            Detektor::Rms { rms_ms } => Some(rms_ms / 1000.0),
            _ => None,
        }
    }
}

/// Wirkt dieser Regler bei diesem Schaltungstyp? Die Oberfläche blendet die übrigen aus bzw.
/// zeigt sie gesperrt (Recherche Abschnitt 1.6, M):
///
/// * Knie: nur Digital, Bus-VCA, Vintage-FET, Opto (die anderen haben ein festes Knie),
/// * Attack, Release, „Release automatisch“: alle außer Klassik-VCA (vollautomatisch; ob das
///   Vorbild dort die Auto-Taste zeigt, ist nicht belegt, hier: nein),
/// * Messart (Peak/RMS): nur Digital.
pub fn regler_verfuegbar(typ: KompTyp, param_id: u32) -> bool {
    let s = Schaltung::von(typ);
    match param_id {
        komp_param::KNEE => matches!(s.knie, Knie::Regler(_)),
        komp_param::ATTACK | komp_param::RELEASE | komp_param::AUTO_RELEASE => matches!(s.zeiten, Zeiten::Regler { .. }),
        komp_param::MESSART => matches!(s.detektor, Detektor::Waehlbar { .. }),
        id => id < komp_param::ANZAHL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabelle_folgt_der_reihenfolge_der_typen() {
        for t in KompTyp::ALLE {
            assert_eq!(Schaltung::von(t).typ, t);
        }
    }

    #[test]
    fn regler_je_typ() {
        use KompTyp::*;
        for t in KompTyp::ALLE {
            assert_eq!(regler_verfuegbar(t, komp_param::KNEE), matches!(t, Digital | BusVca | VintageFet | Opto), "{t:?} Knie");
            assert_eq!(regler_verfuegbar(t, komp_param::ATTACK), t != KlassikVca, "{t:?} Attack");
            assert_eq!(regler_verfuegbar(t, komp_param::RELEASE), t != KlassikVca);
            assert_eq!(regler_verfuegbar(t, komp_param::AUTO_RELEASE), t != KlassikVca);
            assert_eq!(regler_verfuegbar(t, komp_param::MESSART), t == Digital);
            for id in [komp_param::SCHWELLE, komp_param::RATIO, komp_param::MAKEUP, komp_param::MIX, komp_param::LIMITER, komp_param::SC_FILTER] {
                assert!(regler_verfuegbar(t, id));
            }
            assert!(!regler_verfuegbar(t, komp_param::ANZAHL));
        }
    }

    #[test]
    fn grenzen_wie_gemessen() {
        // bei 30:1 die Werte aus dem Cheat Sheet
        let soll = [48.0, 36.0, 26.0, 44.0, 48.0, 19.0, 41.0];
        for (t, g) in KompTyp::ALLE.into_iter().zip(soll) {
            assert!((Schaltung::von(t).grenze_db(30.0) - g).abs() < 1e-9, "{t:?}");
        }
        // Studio-VCA: bei 1,3:1 etwa 5 dB
        let g = Schaltung::von(KompTyp::StudioVca).grenze_db(1.3);
        assert!((g - 5.0).abs() < 0.3, "Studio-VCA bei 1,3:1: {g} dB");
        // ohne Abhängigkeit: gleich bei jeder Ratio
        assert_eq!(Schaltung::von(KompTyp::VintageFet).grenze_db(1.5), 19.0);
        // Ratio 1: keine Reduktion möglich, wo die Grenze von der Ratio abhängt
        assert_eq!(Schaltung::von(KompTyp::Digital).grenze_db(1.0), 0.0);
    }

    #[test]
    fn wege_sind_monoton_und_treffen_die_enden() {
        for weg in [Weg::Linear, Weg::Glocke] {
            assert_eq!(weg.normiert(0.0), 0.0);
            assert!((weg.normiert(1.0) - 1.0).abs() < 1e-12);
            let mut vor = 0.0;
            for i in 1..=100 {
                let y = weg.normiert(i as f64 / 100.0);
                assert!(y > vor);
                vor = y;
            }
        }
        for t in KompTyp::ALLE {
            let s = Schaltung::von(t);
            assert!((s.ratio_wirksam(1.0) - 1.0).abs() < 1e-9, "{t:?}: 1:1 bleibt 1:1");
            assert_eq!(s.steigung(1.0), 0.0);
            let mut vor = 1.0;
            for r in [1.4, 2.0, 3.0, 5.0, 8.0, 12.0, 20.0, 30.0] {
                let w = s.ratio_wirksam(r);
                assert!(w > vor && w <= 30.0 + 1e-9, "{t:?}: {r} → {w}");
                vor = w;
            }
            assert!(s.steigung(30.0) <= STEIGUNG_MAX);
        }
        // Digital: Ratio wie beschriftet
        assert_eq!(Schaltung::von(KompTyp::Digital).ratio_wirksam(4.0), 4.0);
        // Opto: sanft logarithmisch
        let o = Schaltung::von(KompTyp::Opto);
        assert!((o.ratio_wirksam(2.0) - 2.0).abs() < 0.05 && o.ratio_wirksam(30.0) < 20.0);
    }

    #[test]
    fn knie_fest_oder_vom_regler() {
        assert_eq!(Schaltung::von(KompTyp::StudioVca).knie_db(0.0), 12.0);
        assert_eq!(Schaltung::von(KompTyp::StudioVca).knie_db(1.0), 12.0);
        assert_eq!(Schaltung::von(KompTyp::BusVca).knie_db(0.5), 15.0);
        let d = Schaltung::von(KompTyp::Digital);
        assert_eq!(d.knie_db(0.0), 0.0);
        assert!((d.knie_db(1.0) - KNIE_MAX_DB).abs() < 1e-9);
        assert!((d.knie_db(0.5) - 15.0).abs() < 1e-9);
        assert!(d.knie_db(0.1) > 3.0, "an den Enden wirkt der Regler stärker");
    }
}
