//! # projektstand – Versionen für Musikprojekte
//!
//! „Im Grunde Git, aber für Musikproduktion“. Versioniert das Projektmodell von OSYNTH
//! (`osynth-modell`, Format 2). Projekte im Format 1 (Skizze aus dem Durchstich) werden beim
//! Lesen angehoben ([`format`]).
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
//!     arbeitszeit.json      Projektzeit: wie lange geöffnet, wie lange gearbeitet (OSY-107)
//!     sperre                wer das Projekt gerade zum Schreiben offen hat
//!     tmp/                  halbfertige Dateien (werden erst umbenannt, wenn fertig)
//! ```
//!
//! Begriffe (bewusst ohne Git-Wörter):
//! * **Version** – entsteht bei jedem Speichern, das etwas geändert hat.
//! * **Variante** – eigene Zeitleiste, abgezweigt von einer Version („Remix-Idee“).
//! * **Wiederherstellen** – alter Stand wird als *neue* Version übernommen, nichts geht verloren.
//! * **Gesichert ✓** – alle Samples und Zustände aller Versionen sind da und unbeschädigt.

// OSY-107: Projektzeit neben den Versionen
pub mod arbeitszeit;
pub mod bearbeiten;
mod datei;
mod fehler;
mod tempo_text;
pub mod format;
pub mod inhalt;
pub mod pruefung;
pub mod sicherung;
pub mod sperre;
pub mod speicher;
pub mod text;
pub mod vergleich;
mod vergleich_regler;
// OSY-26: Klartext für Muster und Drum-Kit
mod vergleich_muster;
// OSY-27: Klartext für den Drummer und die Werks-Kits
mod vergleich_drummer;

/// Das Projektmodell (re-exportiert, damit Nutzer nur einen Crate brauchen).
pub use osynth_modell as modell;
pub use osynth_modell::{
    AudioClip, Ausgang, Bus, Clip, ClipInhalt, Inhalt, Kanal, Makro, MidiClip, Note, Parameter, Plugin,
    PluginFormat, Projekt, SampleVerweis, Send, Spur, SpurArt, StretchModus,
};

pub use arbeitszeit::Arbeitszeit;
pub use bearbeiten::{KanalBearbeiten, PluginBearbeiten, ProjektBearbeiten, SpurBearbeiten};
pub use fehler::{Ergebnis, Fehler};
pub use pruefung::{Pruefbericht, Reparaturbericht};
pub use sicherung::{Sicherungsbericht, ziel_einrichten};
pub use sperre::Sperrinfo;
pub use speicher::{ORIGINAL, Projektspeicher, Speicherergebnis, Variante, Version};
pub use vergleich::{Aenderung, Bereich, vergleiche};
