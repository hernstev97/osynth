//! Prüfgeräte mit bekannter Antwort, gerechnet im Zeitbereich (64 Bit, Ausgang 32 Bit).
//! Die Rechenvorschrift je Gerät steht in `docs/messplatz-verfahren.md`, Abschnitt „Prüfgeräte“.
//! Die Sollwerte dazu rechnet [`crate::soll`] auf einem anderen Weg (aus den Formeln).
use crate::aufnahme::{KandidatInfo, Stereo};
use crate::kandidat::{Kandidat, Parameter};
use serde::{Deserialize, Serialize};

/// Beschreibung eines Prüfgeräts. Steht als `soll` in `fall.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "geraet", rename_all = "snake_case")]
pub enum Referenz {
    Durch,
    Verzoegerung { samples: u32 },
    Glocke { f0: f64, q: f64, gain_db: f64 },
    TiefenShelf { f0: f64, q: f64, gain_db: f64 },
    HoehenShelf { f0: f64, q: f64, gain_db: f64 },
    /// `ordnung`: 1, 2, 4 oder 8 (6, 12, 24, 48 dB je Oktave)
    Hochpass { f0: f64, ordnung: u32 },
    Tiefpass { f0: f64, ordnung: u32 },
    Kubik,
    Clip { schwelle: f64 },
    Tanh { drive: f64 },
    Kompressor { schwelle_db: f64, ratio: f64, knie_db: f64, attack_s: f64, release_s: f64, aufholung_db: f64, periode: u32 },
}

/// Prüfgerät als Kandidat im selben Programm (ohne Plugin-Prozess).
pub struct ReferenzKandidat {
    referenz: Referenz,
    abtastrate: u32,
    blockgroesse: usize,
    zeiten: Vec<u64>,
}

impl ReferenzKandidat {
    pub fn neu(referenz: Referenz, abtastrate: u32, blockgroesse: usize) -> ReferenzKandidat {
        ReferenzKandidat { referenz, abtastrate, blockgroesse, zeiten: Vec::new() }
    }
}

impl Kandidat for ReferenzKandidat {
    fn info(&self) -> KandidatInfo {
        KandidatInfo { name: "Prüfgerät".into(), spec: format!("referenz:{}", serde_json::to_string(&self.referenz).unwrap()), ..Default::default() }
    }
    fn abtastrate(&self) -> u32 {
        self.abtastrate
    }
    fn blockgroesse(&self) -> usize {
        self.blockgroesse
    }
    fn latenz(&mut self) -> u32 {
        todo!("Paket Referenz")
    }
    fn neu_starten(&mut self) -> Result<(), String> {
        todo!("Paket Referenz")
    }
    fn rechnen(&mut self, _ein: &Stereo) -> Result<Stereo, String> {
        todo!("Paket Referenz")
    }
    fn blockzeiten_ns(&self) -> &[u64] {
        &self.zeiten
    }
    fn parameter(&mut self) -> Result<Vec<Parameter>, String> {
        Ok(Vec::new())
    }
    fn parameter_setzen(&mut self, _: u32, _: f64) -> Result<(), String> {
        Err("Prüfgeräte haben keine Parameter; die Werte stehen in der Beschreibung".into())
    }
    fn parameter_setzen_text(&mut self, _: u32, _: &str) -> Result<(), String> {
        Err("Prüfgeräte haben keine Parameter; die Werte stehen in der Beschreibung".into())
    }
    fn parameter_text(&mut self, _: u32, _: f64) -> Result<String, String> {
        Err("Prüfgeräte haben keine Parameter".into())
    }
    fn zustand_holen(&mut self) -> Result<Vec<u8>, String> {
        Ok(serde_json::to_vec(&self.referenz).unwrap())
    }
    fn zustand_setzen(&mut self, daten: &[u8]) -> Result<(), String> {
        self.referenz = serde_json::from_slice(daten).map_err(|e| e.to_string())?;
        self.neu_starten()
    }
}
