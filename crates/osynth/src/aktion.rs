//! Aktionen, die Teile der Oberfläche (Kopfzeile, Leiste, Arrangement, Editor) an das
//! Programm melden. `app.rs` führt sie nach dem Zeichnen aus.
use osynth_modell::SampleVerweis;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub enum Aktion {
    Engine(osynth_engine::Befehl),
    Sichern(Option<String>),
    VersionWiederherstellen(u32),
    NeuesProjekt,
    ProjektOeffnen,
    ZuletztOeffnen(PathBuf),
    ExportDialog,
    /// Dateidialog für Audio; Ziel-Spur (Index) und Position in Schlägen
    AudioImportieren { spur: Option<usize>, position: f64 },
    /// Dateien einfügen (Drag & Drop, Dateidialog)
    DateienEinfuegen { pfade: Vec<PathBuf>, spur: Option<usize>, position: f64 },
    /// Sample aus dem Projekt (Leiste „Samples“) als Clip einfügen
    SampleEinfuegen { sample: SampleVerweis, spur: usize, position: f64 },
    PluginEinfuegen { spur: usize, plugin: osynth_plugin_host::PluginInfo },
    EditorOeffnen(String),
    Reiter(crate::zustand::UntenReiter),
    Meldung(String),
    Fehler(String),
    Rueckgaengig,
    Wiederholen,
    EngineNeuStarten,
    /// Spur duplizieren (OSY-9): Plugins mit ihrem aktuellen Zustand, Einstellungen, auf
    /// Wunsch mit Clips; `None` = ausgewählte Spur
    SpurDuplizieren { spur: Option<String>, mit_clips: bool },
    /// Spur löschen (OSY-53): Plugins vorher mit ihrem aktuellen Zustand sichern, damit
    /// Strg+Z sie so zurückbringt; `None` = ausgewählte Spur
    SpurLoeschen { spur: Option<String> },
    /// „OSYNTH beenden“ im Projektmenü (af-30): derselbe Weg wie Strg+Q
    Beenden,
    /// Einstellungen öffnen, optional auf einem Reiter (Paket E, OSY-16)
    Einstellungen(Option<crate::einstellungen_dialog::Reiter>),
    /// Oberfläche zwischen `Nacht-Alu` und `Alu-Hell` live umschalten
    ThemaWechseln(crate::theme::OberflaechenThema),
    /// Übersicht aller Tastenkürzel als Overlay öffnen (OSY-93)
    KuerzelUebersicht,
    /// Solo-Werkzeug (OSY-54): `Some` = nur diesen Clip ab `schlag` abspielen, solange die Maus
    /// gedrückt ist; `None` = loslassen, stoppen, alles wie vorher
    ClipSolo { clip: Option<String>, schlag: f64 },
    /// Solo-Werkzeug: beim waagrechten Ziehen mitspringen (Startmarker bleibt)
    ClipSoloSpringen(f64),
    /// Kleben-Werkzeug (OSY-54): Audioclips einer Spur offline in eine neue Datei rendern und
    /// durch einen Clip ersetzen
    AudioKleben(Vec<String>),
    /// Step-Sequencer (OSY-26): Sample als neue Zeile ins Drum-Kit (braucht die Sitzung)
    Steps(crate::steps::StepsAktion),
    /// Drummer (OSY-27): Stil ablegen, Drummer einschalten (das Kit braucht die Sitzung)
    Drummer(crate::drummer::DrummerAktion),
    /// Werks-Kits (OSY-27): neue Spur mit Kit, Kit wechseln, Werks-Klang als Zeile
    Kit(crate::werkskit::KitAktion),
    /// Presets und Geräte-Ketten sichern/laden (OSY-41)
    Preset(crate::presets::PresetAktion),
    /// Ordner- oder Summen-Stapel aus gewählten Spuren anlegen (OSY-31)
    OrdnerAnlegen { spuren: Vec<String>, art: osynth_modell::OrdnerArt },
    /// Ordner-Spur auflösen (Kinder werden wieder eigenständig, OSY-31)
    OrdnerAufloesen(String),
    /// Spur einfrieren (OSY-32): offline als 32-Bit-WAV rendern, Plugins stoppen;
    /// `mit_effekten = true` friert Instrument + Effekte ein, `false` nur Instrument/Quelle
    SpurEinfrieren { spur: String, mit_effekten: bool },
    /// Eingefrorene Spur wieder auftauen (OSY-32)
    SpurAuftauen(String),
    /// OSYNTH Sampler (OSY-99): Sample laden/analysieren, Recorder, MIDI-Muster, neue Spur
    Sampler(crate::eigen::sampler::SamplerAktion),
}

/// Was man aus der Leiste auf eine Spur ziehen kann (egui-Drag-and-Drop-Nutzlast).
#[derive(Clone, Debug)]
pub enum Ziehgut {
    Sample(SampleVerweis),
    Plugin(osynth_plugin_host::PluginInfo),
    /// Datei aus der Bibliothek (OSY-5): auf eine Spur = importieren wie aus dem Dateimanager
    Datei(PathBuf),
    /// Muster aus der Leiste „Steps“ (OSY-26): ID des Musters, `None` = neues leeres Muster
    Muster(Option<String>),
    /// Stil aus der Leiste „Drummer“ (OSY-27): auf eine Spur gezogen ein Drummer-Clip
    Stil(osynth_modell::drummer::Stil),
}
