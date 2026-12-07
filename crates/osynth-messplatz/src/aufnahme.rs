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
    /// Verfahren 8: Zeitverhalten eines dynamischen Bands (Messton fest, Auslöser springt)
    Band { periode: usize, amplitude: f64, ausloeser: Ausloeser, fenster: usize, abschnitte: Vec<Abschnitt> },
    /// Verfahren 9: Vor- und Nachschwingen der Impulsantwort (Testsignal wie beim Impuls)
    Vorecho { vorlauf: usize, hoehe: f64, laenge: usize },
    /// Verfahren 10: Sample-Spitze und True Peak von Testsignal und Antwort
    Spitzen {
        quelle: Quelle,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        deckel_dbtp: Option<f64>,
    },
    /// Verfahren 11: Lautheit nach ITU-R BS.1770 / EBU R 128 von Testsignal und Antwort
    Lautheit {
        quelle: Quelle,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ziel: Option<Ziel>,
    },
    /// Verfahren 12: Aliasing über Frequenz und Pegel (Töne wie bei Verfahren 3)
    Aliasprofil { fenster: usize, segmente: Vec<TonSegment> },
    /// Verfahren 13: zwei Töne gleichzeitig, Differenz- und Faltprodukte
    Zweiton { fenster: usize, einschwingen: usize, blende: usize, bin_a: usize, bin_b: usize, amplitude_a: f64, amplitude_b: f64 },
    /// Verfahren 15: Energy Decay Curve & Nachhallzeit RT60 (ISO 3382)
    Edc { vorlauf: usize, hoehe: f64, laenge: usize },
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
            Plan::Band { .. } => "band",
            Plan::Vorecho { .. } => "vorecho",
            Plan::Spitzen { .. } => "spitzen",
            Plan::Lautheit { .. } => "lautheit",
            Plan::Aliasprofil { .. } => "aliasprofil",
            Plan::Zweiton { .. } => "zweiton",
            Plan::Edc { .. } => "edc",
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

/// Wo der Auslöser der Band-Messung liegt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AusloeserZiel {
    /// im Hauptsignal, zusätzlich zum Messton
    Haupt,
    /// am Neben-Eingang (externe Sidechain); das Hauptsignal ist nur der Messton
    Sidechain,
}

/// Auf welchen Kanälen der Auslöser liegt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AusloeserKanal {
    #[default]
    Beide,
    Links,
    Rechts,
}

impl AusloeserKanal {
    /// Anteil des Auslösers links und rechts (0 oder 1).
    pub fn anteile(self) -> [f64; 2] {
        match self {
            AusloeserKanal::Beide => [1.0, 1.0],
            AusloeserKanal::Links => [1.0, 0.0],
            AusloeserKanal::Rechts => [0.0, 1.0],
        }
    }
}

/// Auslöser der Band-Messung: ein Ton mit Periode `periode`, dessen Amplitude je Abschnitt
/// springt (die Amplituden stehen in den Abschnitten des Plans).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ausloeser {
    pub periode: usize,
    pub ziel: AusloeserZiel,
    #[serde(default)]
    pub kanal: AusloeserKanal,
}

/// Testsignal der Messarten, die ein ganzes Signal bewerten (Spitzen, Lautheit).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "form", rename_all = "snake_case")]
pub enum Quelle {
    /// Sinus der Frequenz fs · zaehler / nenner mit Anfangsphase, Amplitude je Abschnitt und Kanal
    Sinus { vorlauf: usize, zaehler: usize, nenner: usize, phase_grad: f64, blende: usize, abschnitte: Vec<QuellAbschnitt>, nachlauf: usize },
    /// Folge +a, −a, +a … mit einem Phasensprung in der Mitte (hoher Wert zwischen den Samples)
    Wechsel { vorlauf: usize, halb: usize, amplitude: f64, nachlauf: usize },
    /// deterministisches, programmähnliches Signal (Verfahren, Abschnitt „Programmsignal“)
    Programm { laenge: usize, pegel_db: f64, saat: u64 },
    /// deterministisches Rosa Rauschen (−3 dB/Oktave, RMS-kalibriert)
    RosaRauschen { laenge: usize, pegel_dbfs: f64, saat: u64 },
    /// Inhalt einer WAV-Datei; die Samples stehen in `stimulus.wav`
    Datei { name: String, laenge: usize, sha256: String },
}

impl Quelle {
    /// Länge in Samples.
    pub fn laenge(&self) -> usize {
        match self {
            Quelle::Sinus { vorlauf, abschnitte, nachlauf, .. } => vorlauf + abschnitte.iter().map(|a| a.laenge).sum::<usize>() + nachlauf,
            Quelle::Wechsel { vorlauf, halb, nachlauf, .. } => vorlauf + 2 * halb + nachlauf,
            Quelle::Programm { laenge, .. } | Quelle::RosaRauschen { laenge, .. } | Quelle::Datei { laenge, .. } => *laenge,
        }
    }
}

/// Ein Abschnitt der Sinus-Quelle mit festem Pegel je Kanal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QuellAbschnitt {
    pub laenge: usize,
    pub amplitude_l: f64,
    pub amplitude_r: f64,
}

/// Lautheitsziel: integrierte Lautheit mit Toleranz und höchster True Peak.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ziel {
    pub lufs: f64,
    pub toleranz_lu: f64,
    pub deckel_dbtp: f64,
}

/// Weg des Testsignals auf die beiden Eingangskanäle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Eingang {
    /// links = rechts = x
    Mitte,
    /// links = x, rechts still
    Links,
    /// links still, rechts = x
    Rechts,
    /// links = x, rechts = −x
    Seite,
}

impl Eingang {
    /// Faktor je Kanal (links, rechts).
    pub fn faktoren(self) -> [f32; 2] {
        match self {
            Eingang::Mitte => [1.0, 1.0],
            Eingang::Links => [1.0, 0.0],
            Eingang::Rechts => [0.0, 1.0],
            Eingang::Seite => [1.0, -1.0],
        }
    }
}

/// Welches Paar von Ausgängen getrennt ausgewertet wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ausgaenge {
    /// links und rechts
    Lr,
    /// Mitte (L + R) / 2 und Seite (L − R) / 2
    Ms,
}

impl Ausgaenge {
    /// Namen des ersten und zweiten Ausgangs, wie sie in `Fall::ausgang` stehen.
    pub fn namen(self) -> [&'static str; 2] {
        match self {
            Ausgaenge::Lr => ["links", "rechts"],
            Ausgaenge::Ms => ["mitte", "seite"],
        }
    }
}

/// Kanal-Weg einer Messung (Verfahren, Abschnitt „Kanäle“). Fehlt die Angabe, bekommen beide
/// Kanäle dasselbe Signal und ausgewertet wird links.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kanaele {
    pub ein: Eingang,
    pub aus: Ausgaenge,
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
    /// Kanal-Weg; fehlt er, gilt: beide Kanäle gleich, ausgewertet wird links
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kanaele: Option<Kanaele>,
    /// Welcher Ausgang in diesem Ordner ausgewertet ist („rechts“, „seite“); fehlt beim ersten
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ausgang: Option<String>,
    /// Frequenzgang: zusätzlich die Abweichung von 0 dB und von der reinen Verzögerung melden
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub neutral: bool,
    /// Summe mehrerer Messungen (Verfahren 14): Namen der Teile
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub teile: Vec<String>,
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
