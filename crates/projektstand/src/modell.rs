//! Mini-Projektmodell: so viel, wie für den Durchstich nötig ist.
//!
//! Alles, was Spuren, Clips und Plugins wiedererkennbar macht, ist eine **stabile ID**.
//! Der Name ist nur Anzeige – deshalb erkennt der Vergleich eine Umbenennung als
//! Umbenennung und nicht als „Spur gelöscht + Spur neu“.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::inhalt::Inhalt;

/// Version des Dateiformats von `projekt.json` (für spätere Umstellungen).
pub const FORMAT: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Projekt {
    pub format: u32,
    pub titel: String,
    /// Schläge pro Minute
    pub tempo: f64,
    pub spuren: Vec<Spur>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpurArt {
    Audio,
    Midi,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spur {
    pub id: String,
    pub name: String,
    pub art: SpurArt,
    pub lautstaerke_db: f64,
    /// −1 = ganz links, 0 = Mitte, +1 = ganz rechts
    pub pan: f64,
    pub stumm: bool,
    #[serde(default)]
    pub clips: Vec<Clip>,
    /// Geräte-Kette, in Signalreihenfolge
    #[serde(default)]
    pub geraete: Vec<Plugin>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: String,
    /// Startposition in Takten (1 = Anfang)
    pub position_takt: f64,
    pub laenge_takte: f64,
    pub sample: SampleVerweis,
}

/// Verweis auf ein Sample im Projekt – über den Inhalt, nicht über den Pfad.
/// Der ursprüngliche Dateiname bleibt nur zur Anzeige erhalten.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleVerweis {
    pub datei: String,
    pub inhalt: Inhalt,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PluginFormat {
    #[serde(rename = "CLAP")]
    Clap,
    #[serde(rename = "VST3")]
    Vst3,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plugin {
    /// Stabile ID dieser Plugin-Instanz auf der Spur
    pub id: String,
    pub format: PluginFormat,
    /// CLAP-ID (z. B. „org.surge-synth-team.surge-xt“) bzw. VST3-Klassen-ID
    pub plugin_id: String,
    pub name: String,
    #[serde(default)]
    pub umgangen: bool,
    /// Parameter, wie das Plugin sie meldet (Werte normiert 0…1)
    #[serde(default)]
    pub parameter: Vec<Parameter>,
    /// Opaker Zustand, den das Plugin selbst speichert (Preset, Wavetables …),
    /// als Objekt im Projekt abgelegt.
    #[serde(default)]
    pub zustand: Option<Inhalt>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Parameter {
    /// Parameter-ID des Plugins (CLAP `clap_id`, VST3 `ParamID`)
    pub id: u32,
    pub name: String,
    pub wert: f64,
}

static ID_ZAEHLER: AtomicU64 = AtomicU64::new(0);

/// Neue, praktisch eindeutige ID (z. B. „spur-3f9a1c2e7b“).
/// Zufällig statt fortlaufend, damit zwei Varianten nie dieselbe ID vergeben.
pub fn neue_id(praefix: &str) -> String {
    let n = ID_ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let h = blake3::hash(format!("{nanos}-{}-{n}", std::process::id()).as_bytes());
    format!("{praefix}-{}", &h.to_hex()[..10])
}

impl Projekt {
    pub fn neu(titel: &str, tempo: f64) -> Self {
        Projekt {
            format: FORMAT,
            titel: titel.into(),
            tempo,
            spuren: Vec::new(),
        }
    }

    pub fn spur_hinzufuegen(&mut self, name: &str, art: SpurArt) -> &mut Spur {
        self.spuren.push(Spur {
            id: neue_id("spur"),
            name: name.into(),
            art,
            lautstaerke_db: 0.0,
            pan: 0.0,
            stumm: false,
            clips: Vec::new(),
            geraete: Vec::new(),
        });
        self.spuren.last_mut().expect("gerade angelegt")
    }

    pub fn spur(&self, name: &str) -> Option<&Spur> {
        self.spuren.iter().find(|s| s.name == name)
    }

    pub fn spur_mut(&mut self, name: &str) -> Option<&mut Spur> {
        self.spuren.iter_mut().find(|s| s.name == name)
    }

    pub fn spur_entfernen(&mut self, name: &str) -> Option<Spur> {
        let i = self.spuren.iter().position(|s| s.name == name)?;
        Some(self.spuren.remove(i))
    }

    /// Alle Sample-Verweise des Projekts.
    pub fn samples(&self) -> impl Iterator<Item = (&Spur, &SampleVerweis)> {
        self.spuren
            .iter()
            .flat_map(|s| s.clips.iter().map(move |c| (s, &c.sample)))
    }

    /// Alle abgelegten Plugin-Zustände des Projekts.
    pub fn zustaende(&self) -> impl Iterator<Item = (&Spur, &Plugin, &Inhalt)> {
        self.spuren.iter().flat_map(|s| {
            s.geraete
                .iter()
                .filter_map(move |p| p.zustand.as_ref().map(|z| (s, p, z)))
        })
    }

    /// Gut lesbares JSON. Gleiche Projekte ergeben byte-gleiches JSON.
    pub fn als_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).expect("Projekt ist immer serialisierbar");
        s.push('\n');
        s
    }

    pub fn aus_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }
}

impl Spur {
    pub fn clip_hinzufuegen(
        &mut self,
        sample: SampleVerweis,
        position_takt: f64,
        laenge_takte: f64,
    ) -> &mut Clip {
        self.clips.push(Clip {
            id: neue_id("clip"),
            position_takt,
            laenge_takte,
            sample,
        });
        self.clips.last_mut().expect("gerade angelegt")
    }

    pub fn plugin_hinzufuegen(
        &mut self,
        format: PluginFormat,
        plugin_id: &str,
        name: &str,
    ) -> &mut Plugin {
        self.geraete.push(Plugin {
            id: neue_id("plugin"),
            format,
            plugin_id: plugin_id.into(),
            name: name.into(),
            umgangen: false,
            parameter: Vec::new(),
            zustand: None,
        });
        self.geraete.last_mut().expect("gerade angelegt")
    }

    pub fn plugin_mut(&mut self, name: &str) -> Option<&mut Plugin> {
        self.geraete.iter_mut().find(|p| p.name == name)
    }
}

impl Plugin {
    /// Setzt einen Parameter (legt ihn an, falls das Plugin ihn noch nicht gemeldet hat).
    pub fn parameter_setzen(&mut self, name: &str, wert: f64) -> &mut Self {
        if let Some(p) = self.parameter.iter_mut().find(|p| p.name == name) {
            p.wert = wert;
        } else {
            let id = self.parameter.iter().map(|p| p.id + 1).max().unwrap_or(0);
            self.parameter.push(Parameter {
                id,
                name: name.into(),
                wert,
            });
        }
        self
    }

    pub fn parameter(&self, name: &str) -> Option<f64> {
        self.parameter
            .iter()
            .find(|p| p.name == name)
            .map(|p| p.wert)
    }
}
