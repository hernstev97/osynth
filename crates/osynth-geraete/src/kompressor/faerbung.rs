//! Färbung der Schaltungstypen: ungerade Harmonische als **Zusatz** zum unveränderten Signal.
//!
//! Das Nutzsignal läuft durch kein Filter und keine Kennlinie. Gerechnet wird nur der Zusatz
//! (3. und 5. Harmonische, [`ungerade`]), und zwar bei 4-facher Abtastrate, damit er im
//! Nutzband frei von Aliasing bleibt (Polynom 5. Ordnung, siehe `bausteine::saettigung`).
//! Folgen:
//!
//! * Ohne Färbung (Anteil 0) ist der Zusatz exakt 0, das Signal bleibt Bit für Bit gleich.
//! * Keine Latenz und kein Phasengang im Nutzsignal. Nur die Obertöne selbst kommen um die
//!   Laufzeit der Überabtastung später (etwa 4 Samples bei tiefen Frequenzen, unter 0,1 ms),
//!   was nicht hörbar ist.
//! * Der Klirr ist unabhängig vom Pegel: Das Signal wird auf seine Hüllkurve bezogen. Für
//!   einen Sinus entstehen genau die vorgegebenen Anteile, die Grundwelle bleibt gleich.
use crate::bausteine::huellkurve::koeff;
use crate::bausteine::saettigung::ungerade_skaliert;
use crate::bausteine::ueberabtastung::{Hoch4, Runter4};

/// Release der Hüllkurve, auf die das Signal bezogen wird (Annahme: lang genug, dass sie
/// auch bei 40 Hz innerhalb einer Halbwelle kaum fällt)
const HUELLE_RELEASE_S: f64 = 0.2;
/// Zeitkonstante der lokalen Leistungs-Schätzung für `r² = 2·P / e²` (W6b): schnell genug,
/// damit nach einem Transienten der lineare Term sofort abklingt, langsam genug für 40 Hz.
const LEISTUNG_S: f64 = 0.03;
/// So viele Samples läuft die Stufe nach, wenn der Anteil auf 0 gefallen ist (Filter leeren)
const NACHLAUF: u32 = 256;

/// Ein Kanal der Färbung.
#[derive(Clone, Copy, Debug)]
pub struct Faerbung {
    hoch: Hoch4,
    runter: Runter4,
    huelle: f64,
    a_huelle: f64,
    leistung: f64,
    a_leistung: f64,
    nachlauf: u32,
}

impl Faerbung {
    pub fn neu(abtastrate: f64) -> Faerbung {
        Faerbung {
            hoch: Hoch4::neu(),
            runter: Runter4::neu(),
            huelle: 0.0,
            a_huelle: koeff(HUELLE_RELEASE_S, abtastrate),
            leistung: 0.0,
            a_leistung: koeff(LEISTUNG_S, abtastrate),
            nachlauf: 0,
        }
    }

    /// Zusatz für das Sample `x` (hinter der Regelstufe) mit den Anteilen `h3` und `h5`.
    /// Liefert exakt 0, solange `h3` und `h5` 0 sind und die Filter leer gelaufen sind.
    #[inline(always)]
    pub fn schritt(&mut self, x: f64, h3: f64, h5: f64) -> f64 {
        // Hüllkurve: Spitzenwert mit sofortigem Attack; lokale Leistung für amplitudenrichtiges T3/T5
        self.huelle = x.abs().max(self.a_huelle * self.huelle);
        self.leistung = self.a_leistung * self.leistung + (1.0 - self.a_leistung) * x * x;
        if h3 > 0.0 || h5 > 0.0 {
            self.nachlauf = NACHLAUF;
        } else if self.nachlauf == 0 {
            return 0.0;
        } else {
            self.nachlauf -= 1;
            if self.nachlauf == 0 {
                self.hoch.zuruecksetzen();
                self.runter.zuruecksetzen();
                return 0.0;
            }
        }
        let e = self.huelle.max(1.0e-9);
        let kehr = 1.0 / e;
        let r2 = (2.0 * self.leistung * kehr * kehr).clamp(0.0, 1.0);
        let u = self.hoch.schritt(x);
        self.runter.schritt(u.map(|v| e * ungerade_skaliert(v * kehr, r2, h3, h5)))
    }

    /// Rechnet die Stufe noch (auch im Nachlauf, wenn der Anteil schon 0 ist)?
    #[inline(always)]
    pub fn laeuft(&self) -> bool {
        self.nachlauf > 0
    }

    pub fn zuruecksetzen(&mut self) {
        self.hoch.zuruecksetzen();
        self.runter.zuruecksetzen();
        self.huelle = 0.0;
        self.leistung = 0.0;
        self.nachlauf = 0;
    }

    pub fn beruhigen(&mut self) {
        self.hoch.beruhigen();
        self.runter.beruhigen();
        if self.huelle < 1.0e-30 {
            self.huelle = 0.0;
        }
        if self.leistung < 1.0e-30 {
            self.leistung = 0.0;
        }
    }
}
