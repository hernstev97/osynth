//! Färbung der Schaltungstypen (`OSY-72` P0): H2 + H3 + H5 mit Übertrager-Bass-Fluss,
//! Eingangspegel-Einfluss und seidigem Oberton-Roll-Off über den gemeinsamen Baustein
//! [`crate::bausteine::analog::RoehrenStufe`] (4×-IIR-Überabtastung + ADAA1, 0 Samples Latenz,
//! Stille exakt `0.0`).
use crate::bausteine::analog::{RoehrenParam, RoehrenStufe};

/// Ein Kanal der Kompressor-Färbung.
#[derive(Clone, Copy, Debug)]
pub struct Faerbung {
    stufe: RoehrenStufe,
}

impl Faerbung {
    pub fn neu(abtastrate: f64) -> Faerbung {
        Faerbung { stufe: RoehrenStufe::neu(abtastrate) }
    }

    pub fn konfigurieren(&mut self, fluss_hz: f64, fluss_db: f64, hoehen_daempfung_hz: f64) {
        self.stufe.konfigurieren(fluss_hz, fluss_db, hoehen_daempfung_hz);
    }

    /// Harmonischer Zusatz für das Sample `x`. Bei `param` inaktiv und leerem Nachlauf exakt `0.0`.
    #[inline(always)]
    pub fn schritt(&mut self, x: f64, param: RoehrenParam) -> f64 {
        self.stufe.schritt(x, param)
    }

    #[inline(always)]
    pub fn laeuft(&self) -> bool {
        self.stufe.laeuft()
    }

    pub fn zuruecksetzen(&mut self) {
        self.stufe.zuruecksetzen();
    }

    pub fn beruhigen(&mut self) {
        self.stufe.beruhigen();
    }
}
