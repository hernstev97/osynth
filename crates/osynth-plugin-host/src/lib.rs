//! # osynth-plugin-host – Engine-Seite der Plugin-Prozesse
//!
//! Jedes fremde Plugin läuft in einem eigenen `osynth-plugin-worker`-Prozess. Dieser Crate
//! ist die Seite der Engine:
//!
//! * [`worker`]: einen Prozess starten, über den Steuerkanal sprechen (Zustand, Info, Fenster).
//! * [`rt`]: der [`rt::PluginPlatz`], den der Audio-Thread benutzt. Nur Atomics, keine
//!   Reservierung, keine Sperre, Warten nur per Futex mit Frist.
//! * [`Host`]: Aufsicht über alle Plugin-Prozesse eines Projekts.
//!
//! ## Vertrag zwischen Engine und Plugin-Host
//!
//! Die Engine legt pro Gerät in einer Geräte-Kette einen Platz an
//! (`Host::laden(&Plugin, zustand) -> Arc<PluginPlatz>`) und reicht das `Arc` an den
//! Audio-Thread weiter. Im Audio-Thread:
//!
//! ```text
//! let a = platz.anstossen(&eingang, &ereignisse, n);  // schreibt Block, weckt Prozess
//! ... andere Plätze anstoßen (parallel) ...
//! let ok = platz.abholen(a, &mut ausgang, frist_ns);  // wartet mit Frist, kopiert Ausgang
//! if !ok { /* Block ohne dieses Plugin: Effekt = durchreichen, Instrument = still */ }
//! ```
//!
//! Stürzt ein Prozess ab, merkt der Host das (pidfd), startet ihn neu, setzt den zuletzt
//! gesicherten Zustand und hängt den neuen Speicherblock in **denselben** Platz. Der
//! Audio-Thread merkt davon nur, dass `abholen` ein paar Blöcke lang `false` liefert.
pub mod fenster_ebene;
pub mod host;
pub mod rt;
pub mod suche;
pub mod worker;

pub use host::{
    Host, HostEreignis, InstanzZustand, ParamInfo, PluginInfo, fenstertitel, plugin_pfad_pruefen,
    plugin_pfad_pruefen_mit_wurzeln, suchen,
};
pub use fenster_ebene::FensterEbene;
pub use suche::{SuchBericht, SuchOptionen, suchen_mit};
pub use rt::{Anfrage, PluginPlatz};
pub use worker::{PluginSpec, Worker, cpu_seconds};
