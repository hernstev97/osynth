//! Sollwerte der Prüfgeräte, gerechnet aus den Formeln in `docs/messplatz-verfahren.md`
//! (Abschnitt „Sollwerte“), nicht aus dem Zeitbereich. Paket Referenz.
use crate::referenz::Referenz;

/// Komplexe Zahl (Real, Imaginär).
pub type Komplex = (f64, f64);

/// H(e^(jω)) eines linearen Prüfgeräts an den Frequenzen `frequenz_hz`, **ohne** Abzug einer
/// Latenz (die Verzögerung liefert also e^(−jωN)). `None` für nichtlineare Geräte.
pub fn frequenzgang(geraet: &Referenz, abtastrate: u32, frequenz_hz: &[f64]) -> Option<Vec<Komplex>> {
    let _ = (geraet, abtastrate, frequenz_hz);
    todo!("Paket Referenz")
}

/// Sollspektrum eines statischen Verzerrers für den Ton `amplitude · sin(2π · bin · n / fenster)`:
/// Sinus-Amplitude mit Vorzeichen je Frequenzpunkt j = 0 … fenster/2 (Index = Punkt), gefaltete
/// Anteile eingerechnet (Ordnungen bis 4 · fenster). `None` für Geräte mit Gedächtnis.
pub fn spektrum(geraet: &Referenz, amplitude: f64, bin: usize, fenster: usize) -> Option<Vec<f64>> {
    let _ = (geraet, amplitude, bin, fenster);
    todo!("Paket Referenz")
}

/// Ausgangspegel der statischen Kennlinie des Kompressor-Prüfgeräts für den Eingangspegel
/// `ein_dbfs` (Spitze eines Sinus der Prüffrequenz), einschließlich Aufholverstärkung.
/// `None` für andere Geräte.
pub fn kennlinie(geraet: &Referenz, ein_dbfs: f64) -> Option<f64> {
    let _ = (geraet, ein_dbfs);
    todo!("Paket Referenz")
}
