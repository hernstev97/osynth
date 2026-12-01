//! Testsignale aus einem Plan (`docs/messplatz-verfahren.md`). Paket Analyse.
use crate::aufnahme::Plan;

/// Länge des Testsignals laut Plan in Samples, ohne die angehängte Stille für die Latenz.
pub fn laenge(plan: &Plan) -> usize {
    let _ = plan;
    todo!("Paket Analyse")
}

/// Testsignal (ein Kanal) laut Plan, dahinter `latenz` Samples Stille.
pub fn erzeugen(plan: &Plan, abtastrate: u32, latenz: u32) -> Vec<f32> {
    let _ = (plan, abtastrate, latenz);
    todo!("Paket Analyse")
}
