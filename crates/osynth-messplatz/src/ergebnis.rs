//! Ergebnisse als reine Daten. So stehen sie in `daten.json` ([`Messdatei`]), und so liefert sie
//! auch die zweite Rechnung in Python (`gegenprobe.json`, dieselben Feldnamen unter `ergebnis`).
//!
//! Die Rechenvorschrift zu jedem Feld steht in `docs/messplatz-verfahren.md`.
use crate::aufnahme::Fall;
use serde::{Deserialize, Serialize};

/// Inhalt von `daten.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Messdatei {
    pub schema: u32,
    pub fall: Fall,
    pub ergebnis: Ergebnis,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum Ergebnis {
    Frequenzgang(Frequenzgang),
    Harmonische(Harmonische),
    Kennlinie(Kennlinie),
    Zeitverhalten(Zeitverhalten),
}

impl Ergebnis {
    pub fn art(&self) -> &'static str {
        match self {
            Ergebnis::Frequenzgang(_) => "frequenzgang",
            Ergebnis::Harmonische(_) => "harmonische",
            Ergebnis::Kennlinie(_) => "kennlinie",
            Ergebnis::Zeitverhalten(_) => "zeitverhalten",
        }
    }
}

/// Verfahren 1 und 2.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frequenzgang {
    /// „impuls“ oder „sweep“
    pub verfahren: String,
    /// N der FFT
    pub fft_laenge: usize,
    pub bin: Vec<u32>,
    pub frequenz_hz: Vec<f64>,
    pub betrag_db: Vec<f64>,
    /// nach Abzug von `latenz_bezug`, gewickelt
    pub phase_grad: Vec<f64>,
    /// ohne Abzug der Latenz
    pub gruppenlaufzeit_samples: Vec<f64>,
    /// = gemeldete Latenz
    pub latenz_bezug: u32,
    /// Lage der Spitze der Impulsantwort (nur Impulsverfahren)
    pub latenz_spitze: Option<u32>,
    /// Energie in den letzten 10 % des Fensters gegen alles (nur Impulsverfahren)
    pub abkling_db: Option<f64>,
    /// größter Unterschied zwischen linker und rechter Antwort, 20·log10 des Betrags
    pub rechts_abweichung_dbfs: f64,
    /// erste 2048 Werte der Impulsantwort (nur Impulsverfahren, sonst leer)
    pub impulsantwort: Vec<f64>,
}

/// Verfahren 3.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Harmonische {
    pub fenster: usize,
    pub toene: Vec<Ton>,
    pub rechts_abweichung_dbfs: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ton {
    pub bin: u32,
    pub frequenz_hz: f64,
    pub pegel_ein_dbfs: f64,
    pub grundton_dbfs: f64,
    pub grundton_phase_grad: f64,
    pub verstaerkung_db: f64,
    pub dc_dbfs: f64,
    pub thd_db: f64,
    pub thd_n_db: f64,
    pub rest_db: f64,
    pub alias_db: f64,
    pub harmonische: Vec<Oberton>,
    pub alias: Vec<AliasAnteil>,
    pub spitzen: Vec<Spitze>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Oberton {
    pub ordnung: u32,
    pub frequenz_hz: f64,
    pub pegel_dbfs: f64,
    pub pegel_dbc: f64,
    pub phase_grad: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AliasAnteil {
    pub ordnung: u32,
    pub bin: u32,
    pub frequenz_hz: f64,
    pub pegel_dbfs: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spitze {
    pub bin: u32,
    pub frequenz_hz: f64,
    pub pegel_dbfs: f64,
}

/// Verfahren 4.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kennlinie {
    pub periode: u32,
    pub frequenz_hz: f64,
    pub punkte: Vec<KennPunkt>,
    pub anpassung: Option<Anpassung>,
    pub rechts_abweichung_dbfs: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KennPunkt {
    pub ein_dbfs: f64,
    pub aus_dbfs: f64,
    pub verstaerkung_db: f64,
    pub drift_db: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anpassung {
    pub schwelle_db: f64,
    pub ratio: f64,
    pub knie_db: f64,
    pub aufholung_db: f64,
    pub rest_rms_db: f64,
    pub rest_max_db: f64,
}

/// Verfahren 5.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zeitverhalten {
    pub periode: u32,
    pub frequenz_hz: f64,
    /// „punktweise“ oder „traeger“: womit die Kennzahlen der Sprünge gerechnet sind
    pub verfahren: String,
    pub streuung_db: f64,
    /// Träger-Verlauf über die ganze Aufnahme
    pub verlauf: Verlauf,
    pub spruenge: Vec<Sprung>,
    pub rechts_abweichung_dbfs: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Verlauf {
    pub zeit_s: Vec<f64>,
    pub verstaerkung_db: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sprung {
    /// Zeitpunkt des Sprungs ab Anfang der Aufnahme
    pub zeit_s: f64,
    /// Eingangspegel vor und nach dem Sprung
    pub von_dbfs: f64,
    pub nach_dbfs: f64,
    pub g_start_db: f64,
    pub g_ende_db: f64,
    pub t63_s: Option<f64>,
    pub t10_90_s: Option<f64>,
    pub tau_s: Option<f64>,
    pub tau_r2: Option<f64>,
    pub ueberschwingen_db: f64,
}

/// Verfahren 6 (`leistung.json`). Nicht bitgleich wiederholbar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Leistung {
    pub abtastrate: u32,
    pub blockgroesse: u32,
    /// gezählte Blöcke (ohne die ersten 10)
    pub bloecke: usize,
    pub block_dauer_ns: f64,
    pub median_ns: f64,
    pub mittel_ns: f64,
    pub p99_ns: f64,
    pub max_ns: f64,
    /// Median bzw. Maximum als Anteil der Blockdauer, in Prozent
    pub last_median_prozent: f64,
    pub last_p99_prozent: f64,
    pub last_max_prozent: f64,
    /// CPU-Zeit des Plugin-Prozesses über die Messung (nur bei Plugins)
    pub cpu_sekunden: Option<f64>,
}

/// Verfahren 7: Vergleich zweier Ergebnisse derselben Art (`vergleich.json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vergleich {
    pub schema: u32,
    /// Art der verglichenen Ergebnisse
    pub art: String,
    pub name_a: String,
    pub name_b: String,
    pub kennzahlen: Vec<Kennzahl>,
    /// Differenzkurven B − A (z. B. Betrag in dB über der Frequenz)
    pub kurven: Vec<Kurve>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kennzahl {
    /// sprechender Name, z. B. „Betrag: größte Abweichung“
    pub name: String,
    pub wert: f64,
    pub einheit: String,
    /// wo der Wert auftritt, z. B. „1012,5 Hz“; leer wenn nicht sinnvoll
    pub bei: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kurve {
    pub name: String,
    pub x_einheit: String,
    pub y_einheit: String,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
}
