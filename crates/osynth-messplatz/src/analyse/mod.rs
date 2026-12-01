//! Auswertung: aus einer Rohaufnahme das Ergebnis rechnen, nach `docs/messplatz-verfahren.md`.
//! Paket Analyse.
use crate::aufnahme::Aufnahme;
use crate::ergebnis::Ergebnis;

/// Rohaufnahme auswerten. Welches Verfahren, entscheidet der Plan der Aufnahme.
pub fn auswerten(aufnahme: &Aufnahme) -> Result<Ergebnis, String> {
    let _ = aufnahme;
    todo!("Paket Analyse")
}
