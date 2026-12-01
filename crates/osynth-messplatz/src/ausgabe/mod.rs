//! Ausgabe: Rohaufnahmen (WAV, `fall.json`), Ergebnisse (`daten.json`), Bilder (SVG), Berichte
//! (Markdown) und der Vergleich zweier Ergebnisse. Alles bytegenau wiederholbar. Paket Ausgabe.
use crate::aufnahme::Aufnahme;
use crate::ergebnis::{Ergebnis, Leistung, Messdatei, Vergleich};
use std::path::Path;

/// Einen Fall vollständig in `ordner` schreiben: `fall.json`, `stimulus.wav`, `antwort.wav`,
/// `daten.json`, `bericht.md` und die Bilder. Der Ordner wird angelegt.
pub fn fall_schreiben(ordner: &Path, aufnahme: &Aufnahme, ergebnis: &Ergebnis) -> Result<(), String> {
    let _ = (ordner, aufnahme, ergebnis);
    todo!("Paket Ausgabe")
}

/// Rohaufnahme eines Falls lesen (`fall.json`, `stimulus.wav`, `antwort.wav`).
pub fn aufnahme_lesen(ordner: &Path) -> Result<Aufnahme, String> {
    let _ = ordner;
    todo!("Paket Ausgabe")
}

/// `daten.json` eines Falls lesen.
pub fn messdatei_lesen(ordner: &Path) -> Result<Messdatei, String> {
    let _ = ordner;
    todo!("Paket Ausgabe")
}

/// `leistung.json` in den Ordner eines Falls schreiben.
pub fn leistung_schreiben(ordner: &Path, leistung: &Leistung) -> Result<(), String> {
    let _ = (ordner, leistung);
    todo!("Paket Ausgabe")
}

/// Zwei Ergebnisse derselben Art vergleichen (Verfahren 7).
pub fn vergleichen(a: &Messdatei, b: &Messdatei) -> Result<Vergleich, String> {
    let _ = (a, b);
    todo!("Paket Ausgabe")
}

/// Vergleich in `ordner` schreiben: `vergleich.json`, `vergleich.md` und Bilder mit beiden
/// Kurven übereinander und der Differenz.
pub fn vergleich_schreiben(ordner: &Path, a: &Messdatei, b: &Messdatei) -> Result<Vergleich, String> {
    let _ = (ordner, a, b);
    todo!("Paket Ausgabe")
}
