//! Aufsicht über alle Plugin-Prozesse eines Projekts (Vertrag).
//!
//! **Gerüst:** Die Signaturen sind der Vertrag zwischen Engine und Plugin-Hosting.
//! `laden` startet schon einen echten Prozess. Absturzerkennung, Neustart mit Zustand,
//! Parameter, Fenster und Suche baut das Paket Plugin-Hosting dahinter.
use crate::rt::PluginPlatz;
use crate::worker::{PluginSpec, Worker};
use osynth_modell::{Plugin, PluginFormat};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Ein gefundenes Plugin (Ergebnis der Suche).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PluginInfo {
    pub name: String,
    pub hersteller: String,
    pub format: PluginFormat,
    /// Pfad zum Bundle
    pub pfad: String,
    /// CLAP-ID bzw. VST3-Klassen-ID (hex)
    pub plugin_id: String,
    pub instrument: bool,
    /// läuft über yabridge (Windows-Plugin)
    pub yabridge: bool,
}

/// Ein Parameter, wie das Plugin ihn meldet.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ParamInfo {
    pub id: u32,
    pub name: String,
    /// normiert 0…1
    pub wert: f64,
    pub standard: f64,
    /// Anzeige des aktuellen Werts im Plugin-Format („1,8 kHz“), falls das Plugin sie liefert
    pub text: String,
    /// Anzahl Stufen (0 = stufenlos)
    pub stufen: u32,
    pub automatisierbar: bool,
}

/// Was die Aufsicht meldet. Die Engine reicht das als `osynth_engine::Ereignis` weiter.
#[derive(Clone, Debug, PartialEq)]
pub enum HostEreignis {
    Abgestuerzt { plugin_id: String, name: String },
    NeuGestartet { plugin_id: String, name: String, ms: u32 },
    /// Parameter im Plugin-Fenster geändert
    ParameterGeaendert { plugin_id: String, param_id: u32, wert: f64 },
    /// Fenster vom Nutzer geschlossen
    FensterGeschlossen { plugin_id: String },
    Fehler { plugin_id: String, text: String },
}

/// Zustand einer Instanz.
#[derive(Clone, Debug, PartialEq)]
pub enum InstanzZustand {
    Laeuft,
    Neustart,
    Fehler(String),
}

pub struct Host {
    abtastrate: u32,
    instanzen: Mutex<HashMap<String, (Worker, Arc<PluginPlatz>)>>,
}

impl Host {
    pub fn neu(abtastrate: u32) -> Host {
        Host { abtastrate, instanzen: Mutex::new(HashMap::new()) }
    }

    /// Prozess für ein Gerät starten und Zustand setzen. Blockiert bis geladen
    /// (Wine beim ersten Mal bis ~8 s); nie im Audio-Thread aufrufen.
    /// Schlüssel ist `plugin.id` (die Instanz-ID im Projekt).
    pub fn laden(&self, plugin: &Plugin, zustand: Option<&[u8]>) -> Result<Arc<PluginPlatz>, String> {
        let spec = PluginSpec {
            format: match plugin.format {
                PluginFormat::Clap => "clap".into(),
                PluginFormat::Vst3 => "vst3".into(),
            },
            path: heim(&plugin.pfad),
            id: (plugin.format == PluginFormat::Clap && !plugin.plugin_id.is_empty()).then(|| plugin.plugin_id.clone()),
            label: plugin.name.clone(),
        };
        let mut w = Worker::spawn(&spec, self.abtastrate)?;
        // Zustand setzen (Base64 über den Steuerkanal) baut das Paket Plugin-Hosting ein.
        let _ = zustand;
        let platz = Arc::new(PluginPlatz::neu(plugin.instrument));
        platz.einhaengen(w.shm.clone());
        let _ = w.info();
        self.instanzen.lock().unwrap().insert(plugin.id.clone(), (w, platz.clone()));
        Ok(platz)
    }

    /// Prozess beenden und Platz freigeben. Der Audio-Thread muss den Platz vorher losgelassen haben
    /// (die Engine tauscht erst den Graphen, dann ruft sie `entfernen`).
    pub fn entfernen(&self, plugin_id: &str) {
        if let Some((mut w, p)) = self.instanzen.lock().unwrap().remove(plugin_id) {
            p.als_tot_markieren();
            w.kill();
        }
    }

    /// Aktuellen Zustand des Plugins holen (für Speichern und Neustart).
    pub fn zustand_holen(&self, plugin_id: &str) -> Result<Vec<u8>, String> {
        let _ = plugin_id;
        Err("noch nicht gebaut".into())
    }

    pub fn parameter(&self, plugin_id: &str) -> Result<Vec<ParamInfo>, String> {
        let _ = plugin_id;
        Err("noch nicht gebaut".into())
    }

    pub fn fenster_oeffnen(&self, plugin_id: &str, skalierung: f64) -> Result<(), String> {
        let _ = (plugin_id, skalierung);
        Err("noch nicht gebaut".into())
    }

    pub fn fenster_schliessen(&self, plugin_id: &str) {
        let _ = plugin_id;
    }

    pub fn zustand(&self, plugin_id: &str) -> Option<InstanzZustand> {
        self.instanzen.lock().unwrap().get(plugin_id).map(|_| InstanzZustand::Laeuft)
    }

    /// Ereignisse seit dem letzten Aufruf (Abstürze, Neustarts, Parameter aus dem Fenster).
    pub fn ereignisse(&self) -> Vec<HostEreignis> {
        Vec::new()
    }
}

/// Plugins auf dem Rechner suchen (CLAP und VST3, auch yabridge). Darf dauern; Ergebnis wird
/// zwischengespeichert. Ein Plugin, das beim Untersuchen abstürzt, reißt die Suche nicht mit.
pub fn suchen() -> Vec<PluginInfo> {
    Vec::new()
}

fn heim(p: &str) -> String {
    match (p.strip_prefix("~/"), std::env::var("HOME")) {
        (Some(rest), Ok(h)) => format!("{h}/{rest}"),
        _ => p.to_string(),
    }
}
