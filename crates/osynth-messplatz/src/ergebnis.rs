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

/// Neue Ergebnisarten (ab Verfahren 9) zeigen sich über eine gemeinsame Tafel: Kennzahlen,
/// Sätze und Bilder mit Kurven. Bericht, Bilder und Vergleich bauen daraus, ohne die Art zu
/// kennen. Die Tafel steht nicht in `daten.json`; sie entsteht aus den Feldern des Ergebnisses.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tafel {
    pub kennzahlen: Vec<Kennzahl>,
    /// ganze Sätze für den Bericht (Urteile, Hinweise)
    pub saetze: Vec<String>,
    pub bilder: Vec<TafelBild>,
}

/// Ein Bild der Tafel: mehrere Kurven über derselben x-Achse.
#[derive(Clone, Debug, PartialEq)]
pub struct TafelBild {
    /// Dateiname ohne Endung
    pub datei: String,
    pub titel: String,
    pub x_log: bool,
    /// einzelne Linien (Stiele) statt eines Linienzugs
    pub stiele: bool,
    pub kurven: Vec<Kurve>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum Ergebnis {
    Frequenzgang(Frequenzgang),
    Harmonische(Harmonische),
    Kennlinie(Kennlinie),
    Zeitverhalten(Zeitverhalten),
    Vorecho(Vorecho),
    Spitzen(Spitzen),
    Lautheit(Lautheit),
    Aliasprofil(Aliasprofil),
    Zweiton(Zweiton),
    Edc(Edc),
}

impl Ergebnis {
    pub fn art(&self) -> &'static str {
        match self {
            Ergebnis::Frequenzgang(_) => "frequenzgang",
            Ergebnis::Harmonische(_) => "harmonische",
            Ergebnis::Kennlinie(_) => "kennlinie",
            Ergebnis::Zeitverhalten(_) => "zeitverhalten",
            Ergebnis::Vorecho(_) => "vorecho",
            Ergebnis::Spitzen(_) => "spitzen",
            Ergebnis::Lautheit(_) => "lautheit",
            Ergebnis::Aliasprofil(_) => "aliasprofil",
            Ergebnis::Zweiton(_) => "zweiton",
            Ergebnis::Edc(_) => "edc",
        }
    }

    /// Tafel der neuen Ergebnisarten; `None` für die vier alten, die eigene Berichte haben.
    pub fn tafel(&self) -> Option<Tafel> {
        match self {
            Ergebnis::Frequenzgang(_) | Ergebnis::Harmonische(_) | Ergebnis::Kennlinie(_) | Ergebnis::Zeitverhalten(_) => None,
            Ergebnis::Vorecho(v) => Some(crate::tafel::vorecho(v)),
            Ergebnis::Spitzen(s) => Some(crate::tafel::spitzen(s)),
            Ergebnis::Lautheit(l) => Some(crate::tafel::lautheit(l)),
            Ergebnis::Aliasprofil(a) => Some(crate::tafel::aliasprofil(a)),
            Ergebnis::Zweiton(z) => Some(crate::tafel::zweiton(z)),
            Ergebnis::Edc(e) => Some(crate::tafel::edc(e)),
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
    /// Abweichung von 0 dB und von der reinen Verzögerung (nur wenn der Fall es verlangt)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neutral: Option<Neutral>,
}

/// Wie weit ein Frequenzgang von „neutral“ entfernt ist: Betrag gegen 0 dB, Phase gegen die
/// reine Verzögerung um die gemeldete Latenz. Beides im Hörbereich (20 Hz bis 20 kHz).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Neutral {
    /// größter |Betrag| in dB und seine Frequenz
    pub betrag_max_db: f64,
    pub betrag_bei_hz: f64,
    /// größte |Phase nach Abzug der Latenz| in Grad, nur wo der Betrag ≥ −60 dB ist
    pub phase_max_grad: f64,
    pub phase_bei_hz: f64,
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

/// Verfahren 9: Vor- und Nachschwingen der Impulsantwort.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vorecho {
    pub latenz_bezug: u32,
    /// Lage der Hauptspitze in Samples ab dem Impuls
    pub spitze: u32,
    /// Wert der Impulsantwort an der Spitze
    pub spitze_wert: f64,
    /// Energie vor der gemeldeten Latenz gegen die Gesamtenergie
    pub vor_latenz_energie_db: f64,
    /// Schwellen in dB relativ zur Spitze, zu denen die Dauern gehören (−60, −80, −100)
    pub schwellen_db: Vec<f64>,
    pub breit: Schwingen,
    pub baender: Vec<BandSchwingen>,
    /// Hüllkurve |h| in dB relativ zur Spitze, Zeit relativ zur Spitze
    pub huellkurve: Huellkurve,
    pub rechts_abweichung_dbfs: f64,
}

/// Vor- und Nachschwingen um eine Spitze.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Schwingen {
    pub vor_energie_db: f64,
    pub nach_energie_db: f64,
    /// Dauer vor der Spitze, ab der die Hüllkurve unter der Schwelle bleibt (je Schwelle)
    pub vor_s: Vec<f64>,
    pub nach_s: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BandSchwingen {
    pub mitte_hz: f64,
    /// Lage der Spitze der Band-Hüllkurve minus Lage der Hauptspitze, in Samples
    pub spitze_versatz: i64,
    /// Dauern, die das Bandfilter allein für einen einzelnen Impuls zeigt (je Schwelle)
    pub eigen_s: Vec<f64>,
    pub schwingen: Schwingen,
    /// Hüllkurve des Bands in dB relativ zu ihrer Spitze, auf dem Raster von `Vorecho::huellkurve`
    pub pegel_db: Vec<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Huellkurve {
    pub zeit_s: Vec<f64>,
    pub pegel_db: Vec<f64>,
}

/// Verfahren 10: Sample-Spitze und True Peak.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spitzen {
    /// je Kanal (links, rechts)
    pub ein: Vec<KanalSpitze>,
    pub aus: Vec<KanalSpitze>,
    /// Höchstwerte über beide Kanäle
    pub ein_gesamt: SpitzenWerte,
    pub aus_gesamt: SpitzenWerte,
    pub deckel_dbtp: Option<f64>,
    pub ueber: Option<Ueber>,
    pub verlauf: SpitzenVerlauf,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpitzenWerte {
    pub sample_dbfs: f64,
    /// True Peak nach ITU-R BS.1770, Anhang 2 (4-fach)
    pub true_peak_dbtp: f64,
    /// genauer Wert (bandbegrenzte Interpolation)
    pub genau_dbtp: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KanalSpitze {
    pub sample_dbfs: f64,
    pub sample_lage_s: f64,
    pub true_peak_dbtp: f64,
    pub true_peak_lage_s: f64,
    pub genau_dbtp: f64,
    pub genau_lage_s: f64,
    /// Zahl der verfeinerten Stellen und ob die Obergrenze erreicht war
    pub kandidaten: u32,
    pub begrenzt: bool,
}

/// Überschreitungen des Deckels in der Antwort (nach dem Messwert aus BS.1770).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ueber {
    /// True Peak minus Deckel (BS.1770 und genau); ≤ 0 heißt eingehalten
    pub ueberschreitung_db: f64,
    pub ueberschreitung_genau_db: f64,
    pub anzahl: u32,
    pub dauer_s: f64,
    /// die ersten 32 Stellen in zeitlicher Folge
    pub stellen: Vec<UeberStelle>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UeberStelle {
    /// 0 = links, 1 = rechts
    pub kanal: u32,
    pub zeit_s: f64,
    pub dauer_s: f64,
    pub spitze_dbtp: f64,
}

/// True Peak (BS.1770) je Block von 20 ms, Höchstwert beider Kanäle.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpitzenVerlauf {
    pub zeit_s: Vec<f64>,
    pub ein_dbtp: Vec<f64>,
    pub aus_dbtp: Vec<f64>,
}

/// Verfahren 11: Lautheit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lautheit {
    pub ein: LautWerte,
    pub aus: LautWerte,
    pub ziel: Option<crate::aufnahme::Ziel>,
    pub urteil: Option<Urteil>,
    pub verlauf: LautVerlauf,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LautWerte {
    /// integrierte Lautheit mit absolutem und relativem Tor; `None`, wenn kein Block das Tor passiert
    pub integriert_lufs: Option<f64>,
    pub momentan_max_lufs: Option<f64>,
    pub kurzzeit_max_lufs: Option<f64>,
    /// Lautheitsbereich nach EBU Tech 3342
    pub lra_lu: Option<f64>,
    pub true_peak_dbtp: f64,
    /// Blöcke von 400 ms insgesamt und nach beiden Toren
    pub bloecke: u32,
    pub bloecke_im_tor: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Urteil {
    /// integrierte Lautheit der Antwort minus Ziel
    pub lautheit_abstand_lu: f64,
    pub lautheit_ok: bool,
    /// True Peak der Antwort minus Deckel (≤ 0 heißt eingehalten)
    pub true_peak_abstand_db: f64,
    pub true_peak_ok: bool,
    pub eingehalten: bool,
}

/// Momentan- (400 ms) und Kurzzeit-Lautheit (3 s) alle 100 ms; Zeit = Ende des Fensters.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LautVerlauf {
    pub momentan_zeit_s: Vec<f64>,
    pub ein_momentan_lufs: Vec<f64>,
    pub aus_momentan_lufs: Vec<f64>,
    pub kurzzeit_zeit_s: Vec<f64>,
    pub ein_kurzzeit_lufs: Vec<f64>,
    pub aus_kurzzeit_lufs: Vec<f64>,
}

/// Verfahren 12: Aliasing über Frequenz und Pegel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aliasprofil {
    pub fenster: usize,
    pub pegel: Vec<AliasPegel>,
    pub rechts_abweichung_dbfs: f64,
}

/// Alle Töne eines Eingangspegels, aufsteigend nach Frequenz.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AliasPegel {
    pub pegel_ein_dbfs: f64,
    pub frequenz_hz: Vec<f64>,
    pub grundton_dbfs: Vec<f64>,
    pub thd_db: Vec<f64>,
    /// Summe der Alias-Anteile relativ zum Grundton
    pub alias_db: Vec<f64>,
    /// stärkste Alias-Linie relativ zum Grundton und ihre Frequenz (0 Hz, wenn es keine gibt)
    pub staerkste_dbc: Vec<f64>,
    pub staerkste_hz: Vec<f64>,
}

/// Verfahren 13: zwei Töne.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zweiton {
    pub fenster: usize,
    pub frequenz_a_hz: f64,
    pub frequenz_b_hz: f64,
    pub ein_a_dbfs: f64,
    pub ein_b_dbfs: f64,
    pub ton_a_dbfs: f64,
    pub ton_b_dbfs: f64,
    /// Differenzton f_b − f_a relativ zum stärkeren der beiden Töne
    pub differenz_dbc: f64,
    /// stärkeres der Produkte 2f_a − f_b und 2f_b − f_a
    pub imd3_dbc: f64,
    /// Summe aller Produkte, die über der halben Abtastrate liegen und zurückfalten
    pub falt_summe_dbc: f64,
    /// Summe aller Produkte unter der halben Abtastrate
    pub produkt_summe_dbc: f64,
    /// alles außer den beiden Tönen und den Produkten
    pub rest_dbc: f64,
    pub produkte: Vec<Produkt>,
    pub rechts_abweichung_dbfs: f64,
}

/// Ein Mischprodukt p · f_a + q · f_b.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Produkt {
    pub p: i32,
    pub q: i32,
    pub bin: u32,
    pub frequenz_hz: f64,
    pub gefaltet: bool,
    pub pegel_dbfs: f64,
    pub pegel_dbc: f64,
}

/// Verfahren 15: Energy Decay Curve & Nachhallzeit RT60 (ISO 3382-1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edc {
    pub abtastrate: u32,
    pub latenz_bezug: u32,
    /// Einsatzpunkt (Direktschall) ab `vorlauf + latenz` in Samples
    pub einsatz_samples: u32,
    /// Ausgewertete Nachhall-Fensterdauer in Sekunden
    pub dauer_s: f64,
    pub breit: EdcSchaetzung,
    pub kurve: EdcKurve,
    pub baender: Vec<EdcBand>,
    pub rechts_abweichung_dbfs: f64,
}

/// T20/T30/EDT-Schätzung aus einer Schroeder-Kurve.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EdcSchaetzung {
    /// Early Decay Time (0 bis −10 dB, hochgerechnet auf −60 dB) in Sekunden
    pub edt_s: Option<f64>,
    /// RT60 aus −5 bis −25 dB in Sekunden
    pub t20_s: Option<f64>,
    /// Bestimmtheitsmaß R² der T20-Regression
    pub t20_r2: Option<f64>,
    /// RT60 aus −5 bis −35 dB in Sekunden
    pub t30_s: Option<f64>,
    /// Bestimmtheitsmaß R² der T30-Regression
    pub t30_r2: Option<f64>,
    /// Restpegel der EDC am Fensterende in dB
    pub end_pegel_db: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EdcKurve {
    pub zeit_s: Vec<f64>,
    pub pegel_db: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EdcBand {
    pub mitte_hz: f64,
    pub schaetzung: EdcSchaetzung,
    pub kurve: EdcKurve,
}

/// Eine Auflösung des Multi-Resolution STFT Loss.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MrStftAufloesung {
    pub fft_groesse: usize,
    pub sprung: usize,
    pub rahmen: usize,
    pub spectral_convergence: f64,
    pub log_mag_l1: f64,
    pub gesamt: f64,
}

/// Multi-Resolution STFT Loss zweier sample-genau ausgerichteter Signale.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MrStftErgebnis {
    /// Ausrichtungs-Versatz in Samples (`test[n + versatz] ≈ ref[n]`)
    pub versatz_samples: i64,
    /// Anzahl gemeinsam ausgewerteter Samples
    pub verglichene_samples: usize,
    pub sc_mittel: f64,
    pub mag_l1_mittel: f64,
    pub verlust_gesamt: f64,
    pub aufloesungen: Vec<MrStftAufloesung>,
}

/// Eine Zeile der H2..H5-Harmonischen-Vergleichstabelle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HarmonischeZeile {
    pub ordnung: u32,
    pub frequenz_hz: f64,
    pub a_dbc: f64,
    pub b_dbc: f64,
    /// B − A in dB (unter −120 dBc gekappt)
    pub abweichung_db: f64,
}

/// Kompakte H2..H5-Gegenüberstellung inkl. H2/H3-Verhältnis für einen Testton.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HarmonischeVergleich {
    pub ton: String,
    pub frequenz_hz: f64,
    pub pegel_ein_dbfs: f64,
    pub zeilen: Vec<HarmonischeZeile>,
    /// H2 − H3 in dB für A (positiv = H2-dominant / gerade, negativ = H3-dominant / ungerade)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h2_h3_a_db: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h2_h3_b_db: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h2_h3_abweichung_db: Option<f64>,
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
    /// Kompakte H2..H5-Tabelle inkl. H2/H3-Verhältnis (nur bei Oberton-Vergleichen)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub harmonische_tabelle: Vec<HarmonischeVergleich>,
    /// Multi-Resolution STFT Loss über 64..2048 (falls Roh-WAVs vorlagen)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mr_stft: Option<MrStftErgebnis>,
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
