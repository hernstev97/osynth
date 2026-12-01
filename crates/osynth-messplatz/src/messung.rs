//! Messen: Kandidat und Plan ergeben eine Rohaufnahme. Dazu Standardpläne und die CPU-Messung.
//! Paket Analyse.
use crate::aufnahme::{Aufnahme, Plan};
use crate::ergebnis::Leistung;
use crate::kandidat::Kandidat;
use crate::referenz::Referenz;

/// Kandidat frisch starten, Testsignal laut Plan durchrechnen, Rohaufnahme zurückgeben.
/// `name` wird der Ordnername des Falls, `soll` beschreibt bei Prüfgeräten das Gerät.
pub fn aufnehmen(kandidat: &mut dyn Kandidat, name: &str, plan: Plan, soll: Option<Referenz>) -> Result<Aufnahme, String> {
    let _ = (kandidat, name, plan, soll);
    todo!("Paket Analyse")
}

/// CPU-Last nach Verfahren 6.
pub fn leistung(kandidat: &mut dyn Kandidat) -> Result<Leistung, String> {
    let _ = kandidat;
    todo!("Paket Analyse")
}
