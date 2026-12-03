//! OSYNTH-Oberfläche als Bibliothek, damit Vorschau-Programme (`examples/`) einzelne Teile
//! zeigen können. Das Programm selbst ist `src/main.rs`.
//!
//! Module und Besitz (siehe docs/m1-plan.md):
//! * `theme`, `zustand`: gemeinsam
//! * `app`, `kopf`, `leiste`, `arrangement`, `pianoroll`: Paket C1
//! * `widgets`, `spurkopf`, `mixer`, `geraete`, `lautheit`: Paket C2
//! * `sitzung`: Paket D
pub mod theme;
pub mod dotmatrix;
pub mod analog_rack;
pub mod zustand;
// Paket C2
pub mod widgets;
pub mod spurkopf;
pub mod mixer;
pub mod inspektor;
pub mod bus_frage;
pub mod geraete;
// Eigene Geräte (OSY-29 Kanal-EQ, OSY-58 Kompressor): Fenster, Kurzfassung, Mixer-Vorschau
pub mod eigen;
pub mod lautheit;
// Paket C1
pub mod aktion;
pub mod automation;
pub mod app;
pub mod arrangement;
pub mod audioeditor;
pub mod bearbeiten;
// Paket K (Arbeitsfluss): Griffe am Clip
pub mod clipgriffe;
pub mod flex;
pub mod demo;
pub mod dnd;
pub mod export;
pub mod kopf;
pub mod leiste;
pub mod malen;
pub mod pianoroll;
pub mod raster;
pub mod reglerspur;
pub mod selbsttest;
// OSY-90: Messlauf ohne Fenster und ohne Ton
pub mod leistung;
// OSY-90: Leistungsprofil des Systems halten, solange OSYNTH läuft
pub mod leistungsprofil;
pub mod tasten;
pub mod verlauf;
pub mod wellenform;
pub mod sitzung;
// OSY-107: Projektzeit (geöffnet, gearbeitet), Anzeige im Projektmenü
pub mod projektzeit;
// Paket P (Arbeitsfluss): Bildlaufleiste der Pianoroll, Hülle um `widgets::bildlaufleiste`
pub mod bildlauf;
// Paket P: Anschlag-Spur (OSY-13), Logik ohne Zeichnung
pub mod anschlagspur;
// Arbeitsfluss, Paket S: Spuren duplizieren, Plugins ablegen
pub mod spuren;
// OSY-52: C setzt den Cycle auf die Auswahl
pub mod cycle;
// Paket B (Arbeitsfluss): Bibliothek
pub mod bib_vorschau;
pub mod bibliothek;
pub mod sample_info;
pub mod schlagworte;
pub mod splice;
#[doc(hidden)]
pub mod testaudio;
// OSY-51: auf Plugin-Zustände warten (Autosicherung, Wiederherstellen)
pub mod plugin_zustaende;
// Paket E (Arbeitsfluss)
pub mod beenden;
pub mod eingangswahl;
pub mod einstellungen;
pub mod einstellungen_dialog;
pub mod kuerzel;
// OSY-93: Übersicht aller Tastenkürzel als Overlay (liest live aus `kuerzel`)
pub mod kuerzel_overlay;
// OSY-41: Presets für Geräte und komplette Geräte-Ketten sichern und laden
pub mod presets;
// OSY-26: Step-Sequencer (Editor, Muster anlegen und ablegen) und die Liste „Steps“
pub mod steps;
pub mod steps_leiste;
// Paket Z (Automation): Tempo-Spur und Taktart-Zeile (OSY-23), Felder der Kopfzeile
pub mod tempospur;
pub mod zeitfeld;
// OSY-27: Drummer (Schreiben der Muster, Editor), Leiste „Drummer“ und die Werks-Kits
pub mod drummer;
pub mod drummer_leiste;
pub mod werkskit;
