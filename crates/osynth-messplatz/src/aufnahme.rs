//! Rohaufnahme: was gemessen wurde und was dabei herauskam, vor jeder Auswertung.
//!
//! Auf der Platte ist ein Fall ein Ordner mit `fall.json` ([`Fall`]), `stimulus.wav` und
//! `antwort.wav`. Die zweite Rechnung in Python liest genau diese drei Dateien.
use crate::referenz::Referenz;
use serde::{Deserialize, Serialize};

/// Version des Dateiformats von `fall.json` und `daten.json`.
pub const SCHEMA: u32 = 1;

/// Stereo-Signal, beide Kanäle gleich lang.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stereo {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
}

impl Stereo {
    /// Dasselbe Signal auf beiden Kanälen.
    pub fn doppelt(mono: Vec<f32>) -> Stereo {
        Stereo { r: mono.clone(), l: mono }
    }
    pub fn stille(n: usize) -> Stereo {
        Stereo { l: vec![0.0; n], r: vec![0.0; n] }
    }
    pub fn len(&self) -> usize {
        self.l.len()
    }
    pub fn is_empty(&self) -> bool {
        self.l.is_empty()
    }
}

/// Ein Parameter des Kandidaten, wie er bei der Messung stand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParamStand {
    pub id: u32,
    pub name: String,
    /// normiert 0…1
    pub normiert: f64,
    /// Anzeige des Kandidaten („1,8 kHz“), leer wenn er keine liefert
    pub text: String,
}

/// Wer gemessen wurde.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct KandidatInfo {
    /// Anzeigename („FabFilter Pro-Q 4“, „OSYNTH Kanal-EQ“, „Prüfgerät Glocke“)
    pub name: String,
    /// Beschreibung, mit der [`crate::kandidat::oeffnen`] ihn geöffnet hat
    pub spec: String,
    /// Nur die Parameter, die für diese Messung gesetzt wurden (nicht die ganze Liste)
    pub parameter: Vec<ParamStand>,
    /// SHA-256 des gesetzten Zustands (hex), falls einer geladen wurde
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zustand_sha256: Option<String>,
}

/// Plan des Testsignals. Die Bedeutung jedes Felds steht in `docs/messplatz-verfahren.md`.
/// Alle Längen und Positionen in Samples.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum Plan {
    /// Verfahren 1: Frequenzgang aus der Impulsantwort
    Impuls { vorlauf: usize, hoehe: f64, laenge: usize },
    /// Verfahren 2: Frequenzgang aus einem Sweep
    Sweep { vorlauf: usize, dauer: usize, f_start: f64, f_ende: f64, amplitude: f64, blende: usize, nachlauf: usize },
    /// Verfahren 3: Obertöne, THD, Aliasing
    Ton { fenster: usize, segmente: Vec<TonSegment> },
    /// Verfahren 4: statische Kennlinie
    Kennlinie { periode: usize, segmente: Vec<PegelSegment> },
    /// Verfahren 5: Zeitverhalten bei Pegelsprüngen
    Sprung { periode: usize, abschnitte: Vec<Abschnitt> },
}

impl Plan {
    /// Name der Art, wie er in `fall.json` steht.
    pub fn art(&self) -> &'static str {
        match self {
            Plan::Impuls { .. } => "impuls",
            Plan::Sweep { .. } => "sweep",
            Plan::Ton { .. } => "ton",
            Plan::Kennlinie { .. } => "kennlinie",
            Plan::Sprung { .. } => "sprung",
        }
    }
}

/// Ein Ton für die Obertonmessung: `amplitude · sin(2π · bin · n / fenster)`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TonSegment {
    pub start: usize,
    /// Vielfaches von `fenster`
    pub einschwingen: usize,
    /// ungerade
    pub bin: usize,
    pub amplitude: f64,
    /// Einblenden über so viele Samples am Segmentanfang
    pub blende: usize,
}

/// Ein Pegel der Kennlinienmessung.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PegelSegment {
    pub start: usize,
    pub einschwingen: usize,
    pub fenster: usize,
    pub amplitude: f64,
}

/// Ein Abschnitt mit festem Pegel in der Sprungmessung.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Abschnitt {
    pub start: usize,
    pub laenge: usize,
    pub amplitude: f64,
}

/// Inhalt von `fall.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fall {
    pub schema: u32,
    /// Ordnername des Falls, nur `[a-z0-9_+-.]`
    pub name: String,
    pub abtastrate: u32,
    pub blockgroesse: u32,
    /// Latenz in Samples, die der Kandidat vor der Aufnahme gemeldet hat
    pub latenz_gemeldet: u32,
    pub kandidat: KandidatInfo,
    pub plan: Plan,
    /// Bei Prüfgeräten: das Gerät, damit die Auswertung den Sollwert ausrechnen kann
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soll: Option<Referenz>,
}

/// Eine vollständige Rohaufnahme.
#[derive(Clone, Debug, PartialEq)]
pub struct Aufnahme {
    pub fall: Fall,
    /// Testsignal, um `latenz_gemeldet` Samples Stille länger als der Plan
    pub stimulus: Stereo,
    /// Antwort des Kandidaten, gleich lang wie `stimulus`
    pub antwort: Stereo,
}
