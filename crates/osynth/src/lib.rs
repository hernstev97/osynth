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
pub mod widgets;
pub mod spurkopf;
pub mod mixer;
pub mod geraete;
pub mod lautheit;
pub mod sitzung;
