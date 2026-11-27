//! Kleine Helfer zum Bearbeiten des Modells über Namen statt IDs (für Kommandozeile, Demo
//! und Tests). Die Oberfläche arbeitet mit IDs direkt auf `osynth_modell`.

use osynth_modell::{AudioClip, Bus, Clip, ClipInhalt, Kanal, Parameter, Plugin, Projekt, SampleVerweis, Spur};

use crate::format::anzeigename;

pub trait ProjektBearbeiten {
    fn spur_nach_name_mut(&mut self, name: &str) -> Option<&mut Spur>;
    fn spur_entfernen(&mut self, name: &str) -> Option<Spur>;
    fn bus_nach_name_mut(&mut self, name: &str) -> Option<&mut Bus>;
    fn bus_id(&self, name: &str) -> Option<String>;
}

impl ProjektBearbeiten for Projekt {
    fn spur_nach_name_mut(&mut self, name: &str) -> Option<&mut Spur> {
        self.spuren.iter_mut().find(|s| s.name == name)
    }

    fn spur_entfernen(&mut self, name: &str) -> Option<Spur> {
        let i = self.spuren.iter().position(|s| s.name == name)?;
        Some(self.spuren.remove(i))
    }

    fn bus_nach_name_mut(&mut self, name: &str) -> Option<&mut Bus> {
        self.busse.iter_mut().find(|b| b.name == name)
    }

    fn bus_id(&self, name: &str) -> Option<String> {
        self.busse.iter().find(|b| b.name == name).map(|b| b.id.clone())
    }
}

pub trait SpurBearbeiten {
    /// Audioclip mit dem Sample einfügen (Name = Dateiname ohne Endung). Schläge.
    fn audioclip_hinzufuegen(&mut self, sample: SampleVerweis, position: f64, laenge: f64) -> &mut Clip;
    fn clip_nach_name_mut(&mut self, name: &str) -> Option<&mut Clip>;
}

impl SpurBearbeiten for Spur {
    fn audioclip_hinzufuegen(&mut self, sample: SampleVerweis, position: f64, laenge: f64) -> &mut Clip {
        let name = anzeigename(&sample.datei);
        self.clip_hinzufuegen(&name, position, laenge, ClipInhalt::Audio(AudioClip::neu(sample)))
    }

    fn clip_nach_name_mut(&mut self, name: &str) -> Option<&mut Clip> {
        self.clips.iter_mut().find(|c| c.name == name)
    }
}

pub trait KanalBearbeiten {
    fn plugin_nach_name_mut(&mut self, name: &str) -> Option<&mut Plugin>;
}

impl KanalBearbeiten for Kanal {
    fn plugin_nach_name_mut(&mut self, name: &str) -> Option<&mut Plugin> {
        self.geraete.iter_mut().find(|p| p.name == name)
    }
}

pub trait PluginBearbeiten {
    /// Setzt einen Parameter (legt ihn an, falls das Plugin ihn noch nicht gemeldet hat).
    fn parameter_setzen(&mut self, name: &str, wert: f64) -> &mut Self;
    fn parameter_wert(&self, name: &str) -> Option<f64>;
}

impl PluginBearbeiten for Plugin {
    fn parameter_setzen(&mut self, name: &str, wert: f64) -> &mut Self {
        if let Some(p) = self.parameter.iter_mut().find(|p| p.name == name) {
            p.wert = wert;
        } else {
            let id = self.parameter.iter().map(|p| p.id + 1).max().unwrap_or(0);
            self.parameter.push(Parameter { id, name: name.into(), wert });
        }
        self
    }

    fn parameter_wert(&self, name: &str) -> Option<f64> {
        self.parameter.iter().find(|p| p.name == name).map(|p| p.wert)
    }
}
