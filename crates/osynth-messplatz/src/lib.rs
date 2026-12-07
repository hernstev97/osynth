//! # osynth-messplatz – Messplatz für Plugins und eigene Geräte (OSY-63)
//!
//! Misst offline, was ein Gerät mit einem Testsignal macht: Frequenzgang und Phase, Latenz,
//! Obertöne und Aliasing, Kennlinie und Zeitverhalten von Dynamik, CPU-Last; dazu das
//! Zeitverhalten dynamischer Bänder (auch mit externer Sidechain), Vor-Echo, True Peak,
//! Lautheit, Summe von Frequenzweichen und beide Kanäle einzeln. Kandidaten sind
//! fremde Plugins über `osynth-plugin-worker` (CLAP, VST3, VST3 über yabridge), die eigenen
//! Geräte aus `osynth-geraete` und Prüfgeräte mit bekannter Antwort.
//!
//! Die Verfahren stehen in `docs/messplatz-verfahren.md`, die Grenzen der Prüfreihe in
//! `docs/messplatz-toleranzen.md`. Dieser Code hält sich an beide; ändert sich ein Verfahren,
//! ändert sich zuerst das Dokument.
//!
//! ## Aufbau
//!
//! | Modul | Aufgabe |
//! |---|---|
//! | [`aufnahme`] | Rohaufnahme: Plan des Testsignals, Testsignal, Antwort (`fall.json`) |
//! | [`ergebnis`] | Ergebnisse als reine Daten (`daten.json`) |
//! | [`kandidat`] | Was gemessen wird: Plugin-Prozess, eigenes Gerät, Prüfgerät |
//! | [`signal`] | Testsignale aus einem Plan erzeugen |
//! | [`analyse`] | Aus einer Rohaufnahme ein Ergebnis rechnen |
//! | [`messung`] | Kandidat + Plan → Rohaufnahme; Standardpläne; CPU-Messung |
//! | [`programm`] | das deterministische Programmsignal |
//! | [`tafel`] | Kennzahlen und Kurven der neuen Ergebnisarten für Bericht, Bilder, Vergleich |
//! | [`referenz`] | Prüfgeräte mit geschlossener Formel (Zeitbereich) |
//! | [`soll`] | Sollwerte der Prüfgeräte (aus den Formeln, nicht aus dem Zeitbereich) |
//! | [`ausgabe`] | WAV, JSON, Bilder (SVG), Berichte (Markdown), Vergleich zweier Kandidaten |
//! | [`messreihe`] | viele Fälle aus einer JSON-Datei messen und Kandidaten vergleichen |
//! | [`pruefreihe`] | Abnahme: Prüfgeräte mit bekannter Antwort gegen die Toleranzen |
//!
//! Alles ist deterministisch: gleiche Eingabe, gleiche Bytes. Keine Zeitstempel in Dateien.
pub mod abnahme;
pub mod analyse;
pub mod aufnahme;
pub mod ausgabe;
pub mod ergebnis;
pub mod kandidat;
pub mod messreihe;
pub mod messung;
pub mod programm;
pub mod pruefreihe;
pub mod referenz;
pub mod signal;
pub mod soll;
pub mod tafel;

/// Untergrenze für dB-Werte (0 wird als −400 geschrieben).
pub const DB_BODEN: f64 = -400.0;

/// 20·log10(x), nach unten auf [`DB_BODEN`] begrenzt.
pub fn db(x: f64) -> f64 {
    if x > 0.0 { (20.0 * x.log10()).max(DB_BODEN) } else { DB_BODEN }
}

/// 10·log10(x) für Leistungen, nach unten auf [`DB_BODEN`] begrenzt.
pub fn db_leistung(x: f64) -> f64 {
    if x > 0.0 { (10.0 * x.log10()).max(DB_BODEN) } else { DB_BODEN }
}

/// Winkel in Grad auf (−180, 180] wickeln.
pub fn wickeln(grad: f64) -> f64 {
    let w = grad - 360.0 * (grad / 360.0).floor();
    if w > 180.0 { w - 360.0 } else { w }
}

/// Runden wie im Verfahren festgelegt: ⌊x + 0,5⌋.
pub fn runden(x: f64) -> f64 {
    (x + 0.5).floor()
}
