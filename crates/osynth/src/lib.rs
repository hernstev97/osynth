//! OSYNTH-Oberfläche als Bibliothek, damit Vorschau-Programme (`examples/`) einzelne Teile
//! zeigen können. Das Programm selbst ist `src/main.rs`.
//!
//! Module und Besitz (siehe docs/m1-plan.md):
//! * `theme`, `zustand`: gemeinsam
//! * `app`, `kopf`, `leiste`, `arrangement`, `pianoroll`: Paket C1
//! * `widgets`, `spurkopf`, `mixer`, `geraete`, `lautheit`: Paket C2
//! * `sitzung`: Paket D
pub mod theme;
pub mod zustand;
// Paket C1
pub mod bearbeiten;
pub mod malen;
pub mod raster;
pub mod verlauf;
pub mod wellenform;
// Platzhalter (C1) für Paket C2 und D; beim Zusammenführen gilt deren Fassung
pub mod geraete;
pub mod mixer;
pub mod sitzung;
pub mod spurkopf;
