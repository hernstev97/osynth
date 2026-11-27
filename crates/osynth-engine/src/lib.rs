//! # osynth-engine – die Audio-Engine von OSYNTH
//!
//! ## Vertrag mit der Oberfläche
//!
//! Das **Projektmodell** (`osynth_modell::Projekt`) ist die Wahrheit. Die Oberfläche ändert
//! es und ruft danach [`Engine::projekt`] auf. Die Engine gleicht sich daran ab:
//! Ändert sich nur ein Wert (Fader, Pan, Stumm, Send-Pegel, Noten, Tempo …), geht er ohne
//! Neuaufbau an den Audio-Thread. Ändert sich der Aufbau (Spur neu, Plugin neu, Routing),
//! baut die Engine den Graphen außerhalb des Audio-Threads neu und tauscht ihn atomar.
//! `projekt` darf also bei jedem Bild aufgerufen werden, ohne dass etwas knackt.
//!
//! Transport und Einzelaktionen gehen über [`Engine::befehl`]. Den Zustand für die Anzeige
//! (Position, Pegel, CPU, Ausgangsschutz) liefert [`Engine::status`] als Kopie.
//! Seltene Ereignisse (Plugin abgestürzt, Aufnahme fertig, Parameter im Plugin-Fenster
//! geändert) holt die Oberfläche mit [`Engine::ereignisse`] ab.
//!
//! Samples löst die Engine über eine [`SampleQuelle`] auf: Verweis → Datei auf der Platte.
//!
//! ## Echtzeit
//!
//! Der Audio-Thread reserviert keinen Speicher, nimmt keine Sperre und macht kein I/O.
//! Er spricht mit dem Rest nur über Atomics und lock-freie Ringpuffer.
//!
//! **Erste Fassung (Gerüst):** Die Typen hier sind der Vertrag. Die Umsetzung dahinter ist
//! ein Platzhalter ohne Ton, damit die Oberfläche schon dagegen gebaut werden kann.
use osynth_modell::{Projekt, SampleVerweis};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

/// Löst einen Sample-Verweis zu einer lesbaren Datei auf (im Projektordner).
pub trait SampleQuelle: Send + Sync {
    fn pfad(&self, sample: &SampleVerweis) -> PathBuf;
}

impl<F: Fn(&SampleVerweis) -> PathBuf + Send + Sync> SampleQuelle for F {
    fn pfad(&self, sample: &SampleVerweis) -> PathBuf {
        self(sample)
    }
}

#[derive(Clone, Debug)]
pub struct Konfig {
    /// Name des JACK-Clients (in PipeWire sichtbar)
    pub client_name: String,
    /// Ausgänge automatisch mit den System-Ausgängen verbinden
    pub verbinden: bool,
    /// Startlautstärke des Ausgangs, dB (Ohrenschutz bei Tests: z. B. −30)
    pub ausgang_db: f64,
}

impl Default for Konfig {
    fn default() -> Self {
        Konfig { client_name: "OSYNTH".into(), verbinden: true, ausgang_db: 0.0 }
    }
}

/// Befehle von der Oberfläche an die Engine.
#[derive(Clone, Debug, PartialEq)]
pub enum Befehl {
    Abspielen,
    /// Stop. Zweimal Stop springt an den Anfang (bzw. Loop-Anfang), wie in Logic.
    Stop,
    /// Aufnahme starten (spielt mit, nimmt auf allen aufnahmebereiten Spuren auf)
    Aufnahme,
    /// Abspielposition setzen, in Schlägen
    Springen(f64),
    /// Ausgangsschutz nach einer Auslösung wieder freigeben
    SchutzZuruecksetzen,
    /// Plugin-Fenster öffnen; `skalierung` = Skalierungsfaktor des Monitors (1,0 / 1,7)
    PluginFensterOeffnen { plugin_id: String, skalierung: f64 },
    PluginFensterSchliessen { plugin_id: String },
    /// Parameter eines Plugins setzen (normiert 0…1), z. B. von einem Makroregler
    PluginParameter { plugin_id: String, param_id: u32, wert: f64 },
    /// Eine Note vorhören (Pianoroll, Tastatur), auf der Spur mit dieser ID
    NoteVorhoeren { spur_id: String, tonhoehe: u8, anschlag: u8, an: bool },
}

/// Zustand des Ausgangsschutzes.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Schutz {
    /// bereit, nichts passiert
    #[default]
    Bereit,
    /// Ausgang stumm. `grund` ist für die Warnung gedacht („NaN von Serum 2 auf Lead“,
    /// „Pegel +14 dBFS“). Bleibt stumm bis `SchutzZuruecksetzen`.
    Ausgeloest { grund: String },
}

/// Pegel eines Kanals seit der letzten Abfrage.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pegel {
    /// Spitze links/rechts, linear
    pub spitze: [f32; 2],
    /// Effektivwert links/rechts, linear
    pub rms: [f32; 2],
}

/// Zustand eines Plugins aus Sicht der Oberfläche.
#[derive(Clone, Debug, PartialEq)]
pub enum PluginZustand {
    Laedt,
    Laeuft,
    /// abgestürzt, wird neu gestartet; die Spur spielt ohne Plugin weiter
    Neustart,
    Fehler(String),
}

/// Kopie des Engine-Zustands für ein Bild der Oberfläche.
#[derive(Clone, Debug, Default)]
pub struct Status {
    /// Engine läuft (JACK verbunden)
    pub verbunden: bool,
    pub abtastrate: u32,
    pub puffer: u32,
    pub spielt: bool,
    pub nimmt_auf: bool,
    /// Abspielposition in Schlägen
    pub position: f64,
    /// Auslastung des Audio-Threads in Prozent der Blockdauer
    pub cpu: f32,
    pub aussetzer: u32,
    pub schutz: Schutz,
    /// Pegel je Kanal: (Spur- oder Bus-ID, Pegel). Master unter der ID "master".
    pub pegel: Vec<(String, Pegel)>,
    /// Lautheit am Master
    pub lufs_kurz: f32,
    pub lufs_integriert: f32,
    pub true_peak_db: f32,
    /// Zustand je Plugin-ID
    pub plugins: Vec<(String, PluginZustand)>,
}

/// Seltene Ereignisse aus der Engine.
#[derive(Clone, Debug, PartialEq)]
pub enum Ereignis {
    PluginAbgestuerzt { plugin_id: String, name: String },
    PluginNeuGestartet { plugin_id: String, name: String, ms: u32 },
    /// Parameter im Plugin-Fenster geändert (für Makros, Vergleich, Projekt)
    ParameterGeaendert { plugin_id: String, param_id: u32, wert: f64 },
    /// Neuer Plugin-Zustand liegt vor (wird beim Speichern abgelegt)
    PluginZustand { plugin_id: String, zustand: Vec<u8> },
    /// Aufnahme beendet: Audio-Datei bzw. Noten für die Spur
    AudioAufgenommen { spur_id: String, datei: PathBuf, position: f64 },
    MidiAufgenommen { spur_id: String, noten: Vec<osynth_modell::Note>, position: f64 },
    SchutzAusgeloest { grund: String },
    Fehler(String),
}

/// Einstellungen für den Export.
#[derive(Clone, Debug)]
pub struct Export {
    pub ziel: PathBuf,
    /// Bereich in Schlägen. `None` = von 0 bis Projektende (plus Ausklang)
    pub bereich: Option<(f64, f64)>,
    pub abtastrate: u32,
    /// 16, 24 oder 32 (float)
    pub bits: u16,
    /// Ausklang nach dem Ende in Sekunden (Hall-Fahnen)
    pub ausklang_s: f64,
}

/// Fortschritt eines Exports, 0…1, oder Ergebnis.
#[derive(Clone, Debug, PartialEq)]
pub enum ExportStand {
    Laeuft(f32),
    Fertig { datei: PathBuf, spitze_db: f32 },
    Fehler(String),
}

/// Die Engine. Eine pro Programm.
pub struct Engine {
    inner: Mutex<Platzhalter>,
}

struct Platzhalter {
    projekt: Option<Projekt>,
    status: Status,
    start: Option<(Instant, f64)>,
}

impl Engine {
    /// Engine starten: JACK-Client über PipeWire, Plugin-Aufsicht, Hintergrund-Threads.
    pub fn starten(_konfig: Konfig, _samples: Box<dyn SampleQuelle>) -> Result<Engine, String> {
        Ok(Engine {
            inner: Mutex::new(Platzhalter {
                projekt: None,
                status: Status { abtastrate: 48000, puffer: 128, ..Default::default() },
                start: None,
            }),
        })
    }

    /// Projekt abgleichen. Billig, wenn sich nichts geändert hat.
    pub fn projekt(&self, p: &Projekt) {
        let mut i = self.inner.lock().unwrap();
        if i.projekt.as_ref() != Some(p) {
            i.projekt = Some(p.clone());
        }
    }

    pub fn befehl(&self, b: Befehl) {
        let mut i = self.inner.lock().unwrap();
        let pos = i.aktuelle_position();
        match b {
            Befehl::Abspielen | Befehl::Aufnahme => {
                i.status.spielt = true;
                i.status.nimmt_auf = b == Befehl::Aufnahme;
                i.start = Some((Instant::now(), pos));
            }
            Befehl::Stop => {
                if !i.status.spielt {
                    i.status.position = 0.0;
                } else {
                    i.status.position = pos;
                }
                i.status.spielt = false;
                i.status.nimmt_auf = false;
                i.start = None;
            }
            Befehl::Springen(s) => {
                i.status.position = s.max(0.0);
                if i.status.spielt {
                    i.start = Some((Instant::now(), s.max(0.0)));
                }
            }
            Befehl::SchutzZuruecksetzen => i.status.schutz = Schutz::Bereit,
            _ => {}
        }
    }

    pub fn status(&self) -> Status {
        let mut i = self.inner.lock().unwrap();
        let pos = i.aktuelle_position();
        i.status.position = pos;
        i.status.clone()
    }

    pub fn ereignisse(&self) -> Vec<Ereignis> {
        Vec::new()
    }

    /// Projekt offline als WAV rendern (ohne Audio-Gerät, schneller als Echtzeit).
    /// Läuft im aufrufenden Thread; `fortschritt` wird regelmäßig aufgerufen.
    pub fn exportieren(
        _projekt: &Projekt,
        _samples: &dyn SampleQuelle,
        _export: &Export,
        _fortschritt: &mut dyn FnMut(f32),
    ) -> Result<PathBuf, String> {
        Err("Export ist noch nicht gebaut".into())
    }
}

impl Platzhalter {
    fn aktuelle_position(&self) -> f64 {
        match (self.start, &self.projekt) {
            (Some((t, p0)), Some(p)) => {
                let mut pos = p0 + t.elapsed().as_secs_f64() * p.tempo / 60.0;
                let l = p.loop_bereich;
                if l.an && l.ende > l.start && pos >= l.ende {
                    pos = l.start + (pos - l.start) % (l.ende - l.start);
                }
                pos
            }
            (Some((t, p0)), None) => p0 + t.elapsed().as_secs_f64() * 2.0,
            _ => self.status.position,
        }
    }
}

/// Hilfsfunktion: Pfad mit `~` am Anfang auflösen.
pub fn heim_aufloesen(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Ok(h) = std::env::var("HOME") {
            return Path::new(&h).join(rest);
        }
    }
    PathBuf::from(p)
}
