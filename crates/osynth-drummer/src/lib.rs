//! # osynth-drummer – Drummer für elektronische Musik
//!
//! Der Kern ohne Oberfläche: Aus Einstellungen (Stil, Feld laut × komplex, Regler
//! je Instrumentgruppe, Fills, Swing, Ghost-Notes, Saat) entsteht ein
//! Schlagzeugmuster, das sich direkt in einen Step-Sequencer schreiben lässt. Dazu
//! drei Werks-Kits aus Drum-Synthese, die zur Laufzeit gerechnet werden.
//!
//! Das Crate braucht nichts aus den anderen OSYNTH-Crates und macht kein I/O.
//!
//! ## Muster erzeugen
//! ```
//! use osynth_drummer::{DrummerEinstellungen, Rolle, Stil, Taktart, erzeuge};
//!
//! let mut e = DrummerEinstellungen::fuer_stil(Stil::House);
//! e.laut = 0.7;
//! e.komplex = 0.4;
//! e.saat = 42; // „Neu würfeln“ = andere Saat
//!
//! let muster = erzeuge(&e, 4, Taktart::VIER_VIERTEL).unwrap();
//! assert_eq!(muster.steps_je_takt, 16); // House schreibt in Sechzehnteln
//!
//! // Je Rolle eine Zeile, je Step an/aus und Anschlag 1…127.
//! for zeile in &muster.zeilen {
//!     for (step, anschlag) in zeile.schlaege() {
//!         let _ = (zeile.rolle, step, anschlag);
//!     }
//! }
//! assert!(muster.an(Rolle::Kick, 0));
//!
//! // Gleiche Einstellungen, gleiches Muster.
//! assert_eq!(muster, erzeuge(&e, 4, Taktart::VIER_VIERTEL).unwrap());
//! ```
//!
//! ## Werks-Klänge
//! ```
//! use osynth_drummer::{Rolle, Stil, klang};
//!
//! let kit = klang::kit(Stil::House.kit()); // ein Klang je Rolle, Mono, 48 kHz
//! let kick = kit.klang(Rolle::Kick);
//! assert_eq!(kick.abtastrate, 48_000);
//! assert!(kick.samples.iter().all(|s| s.abs() < 1.0));
//! ```
//!
//! ## Aufbau
//! - [`typen`]: Rollen, Raster, [`DrumMuster`] (die Ausgabe).
//! - [`einstellungen`]: [`DrummerEinstellungen`] mit Serde (wird im Projekt gespeichert).
//! - [`stile`]: die Regeln der Stile als Daten.
//! - [`erzeuger`]: [`erzeuge`], der Weg von den Daten zum Muster.
//! - [`klang`]: die Werks-Kits.
//! - [`messung`]: Messungen an Klängen (für Tests und das Beispiel `kits_schreiben`).

pub mod einstellungen;
pub mod erzeuger;
pub mod klang;
pub mod messung;
pub mod stile;
pub mod typen;
mod zufall;

pub use einstellungen::{DrummerEinstellungen, Fills, GruppenRegler, Phrase, Stil, TempoBereich};
pub use erzeuger::{DrummerFehler, MAX_TAKTE, erzeuge};
pub use klang::{ABTASTRATE, Kit, KitArt, Klang};
pub use typen::{
    ANSCHLAG_NEUTRAL, DrumMuster, Gruppe, Rolle, Schrittweite, Step, Taktart, Zeile,
};
