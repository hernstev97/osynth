//! # projektstand – Versionen für Musikprojekte
//!
//! Skizze für Teil 4 des DAW-Durchstichs: „im Grunde Git, aber für Musikproduktion“.
//!
//! Ein Projekt ist ein Ordner:
//!
//! ```text
//! Nachtfahrt/
//!   projekt.json            aktueller Stand, gut lesbar (Tempo, Spuren, Plugins …)
//!   verlauf/
//!     LIESMICH.txt
//!     objekte/ab/cdef…      Samples, Plugin-Zustände und alte Projektstände,
//!                           abgelegt nach Inhalt (BLAKE3), schreibgeschützt
//!     versionen/000001.json ein kleiner Eintrag pro Version
//!     varianten.json        welche Varianten es gibt und welche gerade aktiv ist
//!     tmp/                  halbfertige Dateien (werden erst umbenannt, wenn fertig)
//! ```
//!
//! Begriffe (bewusst ohne Git-Wörter):
//! * **Version** – entsteht bei jedem Speichern, das etwas geändert hat.
//! * **Variante** – eigene Zeitleiste, abgezweigt von einer Version („Remix-Idee“).
//! * **Wiederherstellen** – alter Stand wird als *neue* Version übernommen, nichts geht verloren.
//! * **Gesichert ✓** – alle Samples und Zustände aller Versionen sind da und unbeschädigt.

mod datei;
mod fehler;
pub mod inhalt;
pub mod modell;
pub mod pruefung;
pub mod sicherung;
pub mod speicher;
pub mod text;
pub mod vergleich;

pub use fehler::{Ergebnis, Fehler};
pub use inhalt::Inhalt;
pub use modell::{Clip, Parameter, Plugin, PluginFormat, Projekt, SampleVerweis, Spur, SpurArt};
pub use pruefung::{Pruefbericht, Reparaturbericht};
pub use sicherung::{Sicherungsbericht, ziel_einrichten};
pub use speicher::{ORIGINAL, Projektspeicher, Speicherergebnis, Variante, Version};
pub use vergleich::{Aenderung, vergleiche};
