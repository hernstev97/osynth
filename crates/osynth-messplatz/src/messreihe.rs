//! Messreihe: viele Fälle aus einer JSON-Datei messen, je Fall mehrere Kandidaten mit eigenen
//! Einstellungen, und zwei davon vergleichen. Damit entsteht z. B. der Vergleich von Pro-Q 4
//! mit dem Kanal-EQ.
//!
//! ```json
//! {
//!   "aus": "docs/messungen/messplatz/proq4",
//!   "abtastrate": 48000,
//!   "blockgroesse": 512,
//!   "rohdaten": false,
//!   "kandidaten": {
//!     "proq4":    { "spec": "vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3" },
//!     "kanal_eq": { "spec": "eigen:kanal-eq" }
//!   },
//!   "faelle": [
//!     { "name": "glocke_1k_q1_+6db",
//!       "messung": { "art": "frequenzgang" },
//!       "einstellung": {
//!         "proq4":    [ { "p": "Band 1 Frequency", "text": "1000 Hz" }, { "p": 17, "normiert": 0.5 } ],
//!         "kanal_eq": [ { "p": 19, "text": "1000" } ]
//!       },
//!       "vergleich": ["proq4", "kanal_eq"] }
//!   ]
//! }
//! ```
//!
//! Parameter (`p`) nennt man mit ihrer ID oder ihrem genauen Namen. `text` setzt nach Anzeige,
//! `normiert` setzt 0…1. Die Reihenfolge in der Datei ist die Reihenfolge des Setzens. Jeder Fall
//! öffnet seine Kandidaten neu, Einstellungen wandern also nicht von Fall zu Fall.
//!
//! ## Geladen halten (`"halten": true` am Kandidaten)
//! Ein Plugin über yabridge kostet je Start einen Wine-Prozess und zeigt dem Nutzer je Start
//! eine Meldung. Mit `"halten": true` öffnet die Reihe den Kandidaten **einmal** und misst alle
//! Fälle mit demselben Prozess (schnelle Betriebsart, siehe `kandidat::plugin`). Vor jedem Fall
//! setzt sie den Zustand zurück, den der Kandidat direkt nach dem Öffnen hatte (nach `zustand`,
//! vor `grundeinstellung`); Einstellungen wandern also auch hier nicht von Fall zu Fall. Gibt
//! der Kandidat keinen Zustand her, setzt sie stattdessen jeden bisher gesetzten Parameter auf
//! seinen Wert nach dem Öffnen (er steht dann weiter in der Liste der gesetzten Parameter). Was
//! nicht im Zustand steckt (nachklingende Filter, innere Zähler), bleibt, wie die schnelle
//! Betriebsart es lässt. Ein Fall mit eigener Abtastrate öffnet seinen Kandidaten wie bisher
//! neu. Scheitert ein Fall, wird der gehaltene Kandidat verworfen und beim nächsten Fall neu
//! geöffnet.
//! Ergebnis: `<aus>/<fall>/<kandidat>/` je Messung, `<aus>/<fall>/vergleich/`, `<aus>/uebersicht.md`.
//!
//! ## Weitere Messarten (`messung.art`)
//! Neben `frequenzgang`, `sweep`, `harmonische`, `kennlinie` und `sprung` gibt es (Felder in
//! [`MessAngabe`], Verfahren in `docs/messplatz-verfahren.md`):
//!
//! ```json
//! { "art": "band", "f_mess_hz": 1000, "pegel_mess_dbfs": -20, "f_ausloeser_hz": 250,
//!   "ziel": "sidechain", "kanal": "links", "pegel_dbfs": [-60, -10, -60], "dauer_s": [0.3, 1, 2] }
//! { "art": "vorecho", "laenge_s": 2 }
//! { "art": "spitzen", "quelle": { "form": "sinus", "frequenz_hz": 12000, "phase_grad": 45, "pegel_dbfs": -6, "dauer_s": 1 }, "deckel_dbtp": -1 }
//! { "art": "lautheit", "quelle": { "form": "programm", "dauer_s": 30 }, "ziel_lufs": -14, "toleranz_lu": 1, "deckel_dbtp": -1 }
//! { "art": "aliasprofil", "pegel_dbfs": [-12, 0] }
//! { "art": "zweiton", "f_a_hz": 18000, "f_b_hz": 19000, "pegel_dbfs": -6 }
//! ```
//!
//! Quellen für `spitzen` und `lautheit`: `sinus`, `toene` (Folge von Tönen mit Pegel und Dauer,
//! wie in EBU Tech 3341), `wechsel`, `programm` und `datei` (`"pfad": "musik.wav"`).
//!
//! ## Kanäle (`"kanaele"` am Fall)
//! `"kanaele": "links" | "rechts" | "mitte" | "seite"` legt das Testsignal nur auf einen Kanal,
//! gleich auf beide oder gegenphasig. Dann werden beide Ausgänge einzeln ausgewertet: links und
//! rechts (Vorgabe bei `links`, `rechts`) oder Mitte und Seite (Vorgabe bei `mitte`, `seite`);
//! `"ausgaenge": "lr" | "ms"` wählt das Paar ausdrücklich. Der erste Ausgang steht im Ordner
//! der Messung, der zweite im Unterordner `rechts` bzw. `seite`; ein Vergleich vergleicht beide.
//! `"neutral": true` meldet beim Frequenzgang die Abweichung von 0 dB und von der reinen
//! Verzögerung.
//!
//! ## Summe mehrerer Einstellungen (`"summe"` am Fall)
//! ```json
//! { "name": "weiche_summe", "messung": { "art": "frequenzgang" },
//!   "einstellung": { "mb": [ … ] },
//!   "summe": { "teile": { "tief": { "mb": [ { "p": "Band 1 Solo", "text": "An" } ] },
//!                         "hoch": { "mb": [ { "p": "Band 2 Solo", "text": "An" } ] } } } }
//! ```
//! misst je Kandidat erst die Einstellung des Falls (das ganze Gerät), dann jedes Teil (dessen
//! Schritte kommen nach denen des Falls), addiert die Antworten der Teile und vergleicht die
//! Summe mit dem Ganzen: `<kandidat>/`, `<kandidat>/teil_<name>/`, `<kandidat>/summe/`,
//! `<kandidat>/summe_gegen_ganz/`.
use crate::aufnahme::{Aufnahme, Ausgaenge, Ausloeser, AusloeserKanal, AusloeserZiel, Eingang, Kanaele, Plan, QuellAbschnitt, Quelle, Stereo, Ziel};
use crate::ergebnis::Messdatei;
use crate::messung::Zusatz;
use crate::kandidat::{Kandidat, oeffnen};
use crate::pruefreihe::faelle;
use crate::{ausgabe, messung};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
pub struct Messreihe {
    pub aus: PathBuf,
    #[serde(default = "rate_vorgabe")]
    pub abtastrate: u32,
    #[serde(default = "block_vorgabe")]
    pub blockgroesse: usize,
    /// WAV-Dateien behalten (groß); Vorgabe nein
    #[serde(default)]
    pub rohdaten: bool,
    #[serde(default)]
    pub titel: String,
    #[serde(default)]
    pub einleitung: String,
    pub kandidaten: BTreeMap<String, KandidatAngabe>,
    pub faelle: Vec<FallAngabe>,
}

fn rate_vorgabe() -> u32 {
    48_000
}
fn block_vorgabe() -> usize {
    512
}

#[derive(Deserialize, Clone, Debug)]
pub struct KandidatAngabe {
    pub spec: String,
    /// Datei mit gespeichertem Zustand, wird vor den Parametern gesetzt
    #[serde(default)]
    pub zustand: Option<PathBuf>,
    /// Einstellungen, die für jeden Fall gelten (vor denen des Falls gesetzt)
    #[serde(default)]
    pub grundeinstellung: Einstellung,
    /// über alle Fälle der Reihe geladen halten (siehe die Doku des Moduls)
    #[serde(default)]
    pub halten: bool,
}

/// Parameter eines Kandidaten für einen Fall: Schritte in der Reihenfolge des Setzens.
pub type Einstellung = Vec<Schritt>;

/// Ein Parameter setzen. `p` ist die ID (Zahl) oder der genaue Name. Genau eines von `text`
/// (nach Anzeige) und `normiert` (0…1).
#[derive(Deserialize, Clone, Debug)]
pub struct Schritt {
    pub p: serde_json::Value,
    #[serde(default)]
    pub text: Option<serde_json::Value>,
    #[serde(default)]
    pub normiert: Option<f64>,
}

#[derive(Deserialize)]
pub struct FallAngabe {
    pub name: String,
    pub messung: MessAngabe,
    #[serde(default)]
    pub einstellung: BTreeMap<String, Einstellung>,
    /// zwei Kandidaten, die verglichen werden (B − A)
    #[serde(default)]
    pub vergleich: Option<(String, String)>,
    /// eigene Abtastrate für diesen Fall
    #[serde(default)]
    pub abtastrate: Option<u32>,
    /// Kanal-Weg des Testsignals: „links“, „rechts“, „mitte“, „seite“
    #[serde(default)]
    pub kanaele: Option<String>,
    /// Paar der Ausgänge: „lr“ oder „ms“ (Vorgabe je nach `kanaele`)
    #[serde(default)]
    pub ausgaenge: Option<String>,
    /// Frequenzgang: Abweichung von 0 dB und von der reinen Verzögerung melden
    #[serde(default)]
    pub neutral: bool,
    /// Summe mehrerer Einstellungen (siehe die Doku des Moduls)
    #[serde(default)]
    pub summe: Option<SummeAngabe>,
}

/// Teile einer Summe: je Teil und Kandidat die zusätzlichen Schritte.
#[derive(Deserialize, Clone, Debug)]
pub struct SummeAngabe {
    pub teile: BTreeMap<String, BTreeMap<String, Einstellung>>,
}

/// Kanal-Weg aus den Angaben eines Falls oder der Kommandozeile.
pub fn kanaele_lesen(kanaele: Option<&str>, ausgaenge: Option<&str>) -> Result<Option<Kanaele>, String> {
    let Some(k) = kanaele else {
        return if ausgaenge.is_some() { Err("„ausgaenge“ braucht „kanaele“ (links, rechts, mitte, seite)".into()) } else { Ok(None) };
    };
    let ein = match k {
        "links" => Eingang::Links,
        "rechts" => Eingang::Rechts,
        "mitte" | "beide" => Eingang::Mitte,
        "seite" => Eingang::Seite,
        andere => return Err(format!("kanaele „{andere}“: erlaubt sind links, rechts, mitte, seite")),
    };
    let aus = match ausgaenge {
        Some("lr") => Ausgaenge::Lr,
        Some("ms") => Ausgaenge::Ms,
        Some(andere) => return Err(format!("ausgaenge „{andere}“: erlaubt sind lr und ms")),
        None if matches!(ein, Eingang::Mitte | Eingang::Seite) => Ausgaenge::Ms,
        None => Ausgaenge::Lr,
    };
    Ok(Some(Kanaele { ein, aus }))
}

/// Testsignal der Messarten `spitzen` und `lautheit`.
#[derive(Deserialize, Clone, Debug)]
#[serde(tag = "form", rename_all = "snake_case")]
pub enum QuellAngabe {
    /// Sinus mit Anfangsphase, 10 ms ein- und ausgeblendet, davor und danach 100 ms Stille
    Sinus {
        frequenz_hz: f64,
        #[serde(default)]
        phase_grad: f64,
        pegel_dbfs: f64,
        dauer_s: f64,
    },
    /// Folge von Tönen: je [Pegel in dBFS, Dauer in s], ohne Blende und Pausen (wie EBU Tech 3341)
    Toene {
        #[serde(default = "tausend")]
        frequenz_hz: f64,
        toene: Vec<(f64, f64)>,
        #[serde(default)]
        wiederholungen: Option<usize>,
    },
    /// Folge +a, −a … mit Phasensprung nach `halb` Samples (Vorgabe 8)
    Wechsel {
        #[serde(default)]
        halb: Option<usize>,
        pegel_dbfs: f64,
    },
    /// deterministisches Programmsignal
    Programm {
        dauer_s: f64,
        #[serde(default)]
        pegel_db: f64,
        #[serde(default = "eins")]
        saat: u64,
    },
    /// deterministisches Rosa Rauschen (−3 dB/Oktave, RMS-kalibriert)
    Rosa {
        dauer_s: f64,
        #[serde(default = "minus_zwanzig")]
        pegel_dbfs: f64,
        #[serde(default = "eins")]
        saat: u64,
    },
    /// WAV-Datei (Mono oder Stereo) mit der Abtastrate der Messung
    Datei { pfad: PathBuf },
}

fn tausend() -> f64 {
    1000.0
}
fn eins() -> u64 {
    1
}
fn minus_zwanzig() -> f64 {
    -20.0
}

/// Frequenz als Bruch der Abtastrate: fs · zaehler / nenner, auf Millihertz genau; ergibt das
/// einen Nenner über 2²⁰, wird auf den nächsten Bruch mit Nenner 2²⁰ gerundet.
pub fn frequenz_bruch(frequenz_hz: f64, fs: u32) -> (usize, usize) {
    let (z, n) = ((frequenz_hz * 1000.0).round().max(1.0) as usize, fs as usize * 1000);
    let g = crate::signal::ggt(z, n);
    let (z, n) = (z / g, n / g);
    if n <= 1 << 20 { (z, n) } else { (((frequenz_hz / fs as f64 * (1u64 << 20) as f64).round() as usize).max(1), 1 << 20) }
}

impl QuellAngabe {
    /// Quelle für den Plan; bei einer Datei auch ihre Samples.
    pub fn quelle(&self, fs: u32) -> Result<(Quelle, Option<Stereo>), String> {
        let sek = |s: f64| (s * fs as f64).round().max(1.0) as usize;
        Ok(match self {
            QuellAngabe::Sinus { frequenz_hz, phase_grad, pegel_dbfs, dauer_s } => {
                let (zaehler, nenner) = frequenz_bruch(*frequenz_hz, fs);
                let a = 10f64.powf(pegel_dbfs / 20.0);
                let f = fs as usize;
                let laenge = sek(*dauer_s).max(2 * (f / 100));
                (Quelle::Sinus { vorlauf: f / 10, zaehler, nenner, phase_grad: *phase_grad, blende: f / 100, abschnitte: vec![QuellAbschnitt { laenge, amplitude_l: a, amplitude_r: a }], nachlauf: f / 10 }, None)
            }
            QuellAngabe::Toene { frequenz_hz, toene, wiederholungen } => {
                let (zaehler, nenner) = frequenz_bruch(*frequenz_hz, fs);
                let mut abschnitte = Vec::new();
                for _ in 0..wiederholungen.unwrap_or(1).max(1) {
                    for &(pegel, dauer) in toene {
                        let a = 10f64.powf(pegel / 20.0);
                        abschnitte.push(QuellAbschnitt { laenge: sek(dauer), amplitude_l: a, amplitude_r: a });
                    }
                }
                (Quelle::Sinus { vorlauf: 0, zaehler, nenner, phase_grad: 0.0, blende: 0, abschnitte, nachlauf: 0 }, None)
            }
            QuellAngabe::Wechsel { halb, pegel_dbfs } => (Quelle::Wechsel { vorlauf: fs as usize / 10, halb: halb.unwrap_or(8).max(1), amplitude: 10f64.powf(pegel_dbfs / 20.0), nachlauf: fs as usize / 10 }, None),
            QuellAngabe::Programm { dauer_s, pegel_db, saat } => (Quelle::Programm { laenge: sek(*dauer_s), pegel_db: *pegel_db, saat: *saat }, None),
            QuellAngabe::Rosa { dauer_s, pegel_dbfs, saat } => (Quelle::RosaRauschen { laenge: sek(*dauer_s), pegel_dbfs: *pegel_dbfs, saat: *saat }, None),
            QuellAngabe::Datei { pfad } => {
                let (signal, rate, sha256) = crate::signal::wav_lesen(pfad)?;
                if rate != fs {
                    return Err(format!("{}: Die Datei hat {rate} Hz, gemessen wird mit {fs} Hz (mit --rate {rate} messen oder die Datei umrechnen)", pfad.display()));
                }
                let name = pfad.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                (Quelle::Datei { name, laenge: signal.len(), sha256 }, Some(signal))
            }
        })
    }
}

/// Was gemessen wird. Fehlende Angaben nehmen die Vorgaben.
#[derive(Deserialize, Clone, Debug)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum MessAngabe {
    /// Frequenzgang aus der Impulsantwort; `laenge_s` Vorgabe 2
    Frequenzgang {
        #[serde(default)]
        laenge_s: Option<f64>,
        #[serde(default)]
        hoehe: Option<f64>,
    },
    /// Frequenzgang aus einem Sweep
    Sweep {
        #[serde(default)]
        amplitude: Option<f64>,
    },
    /// Obertöne: jede Frequenz bei jedem Pegel
    Harmonische { frequenzen_hz: Vec<f64>, pegel_dbfs: Vec<f64> },
    /// statische Kennlinie
    Kennlinie {
        #[serde(default)]
        periode: Option<usize>,
        von_dbfs: f64,
        bis_dbfs: f64,
        schritt_db: f64,
        einschwingen_s: f64,
        #[serde(default)]
        fenster_s: Option<f64>,
    },
    /// Pegelsprünge
    Sprung {
        #[serde(default)]
        periode: Option<usize>,
        pegel_dbfs: Vec<f64>,
        dauer_s: Vec<f64>,
    },
    /// Zeitverhalten eines dynamischen Bands: Messton bei `f_mess_hz` mit festem Pegel, Auslöser
    /// bei `f_ausloeser_hz` (Vorgabe: dieselbe Frequenz) mit den Pegeln `pegel_dbfs` (unter
    /// −200 heißt: aus) über die Dauern `dauer_s`. `ziel`: „haupt“ (Vorgabe) oder „sidechain“;
    /// `kanal`: „beide“ (Vorgabe), „links“, „rechts“. Fehlt `pegel_mess_dbfs` und liegt der
    /// Auslöser mit derselben Frequenz im Hauptsignal, gibt es nur einen Ton, und der springt
    /// (wie `sprung`, bei frei wählbarer Frequenz); sonst ist die Vorgabe −20 dBFS.
    Band {
        f_mess_hz: f64,
        #[serde(default)]
        pegel_mess_dbfs: Option<f64>,
        #[serde(default)]
        f_ausloeser_hz: Option<f64>,
        #[serde(default)]
        ziel: Option<String>,
        #[serde(default)]
        kanal: Option<String>,
        pegel_dbfs: Vec<f64>,
        dauer_s: Vec<f64>,
        /// Fenster der Demodulation in Samples (Vorgabe: siehe `faelle::plan_band`)
        #[serde(default)]
        fenster: Option<usize>,
    },
    /// Vor- und Nachschwingen der Impulsantwort; `laenge_s` Vorgabe 2
    Vorecho {
        #[serde(default)]
        laenge_s: Option<f64>,
        #[serde(default)]
        hoehe: Option<f64>,
    },
    /// Sample-Spitze und True Peak
    Spitzen {
        quelle: QuellAngabe,
        #[serde(default)]
        deckel_dbtp: Option<f64>,
    },
    /// Lautheit; mit `ziel_lufs` dazu das Urteil (Toleranz Vorgabe 1 LU, Deckel Vorgabe −1 dBTP)
    Lautheit {
        quelle: QuellAngabe,
        #[serde(default)]
        ziel_lufs: Option<f64>,
        #[serde(default)]
        toleranz_lu: Option<f64>,
        #[serde(default)]
        deckel_dbtp: Option<f64>,
    },
    /// Aliasing über Frequenz und Pegel; ohne `frequenzen_hz` Sechstel-Oktaven ab 1 kHz bis kurz
    /// unter die halbe Abtastrate; `fenster` Vorgabe 16384
    Aliasprofil {
        #[serde(default)]
        frequenzen_hz: Option<Vec<f64>>,
        pegel_dbfs: Vec<f64>,
        #[serde(default)]
        fenster: Option<usize>,
    },
    /// Zwei Töne gleichzeitig; `pegel_b_dbfs` Vorgabe wie `pegel_dbfs`, `fenster` Vorgabe 65536
    Zweiton {
        f_a_hz: f64,
        f_b_hz: f64,
        pegel_dbfs: f64,
        #[serde(default)]
        pegel_b_dbfs: Option<f64>,
        #[serde(default)]
        fenster: Option<usize>,
    },
    /// Energy Decay Curve & Nachhallzeit RT60 (ISO 3382); `laenge_s` Vorgabe 4
    Edc {
        #[serde(default)]
        laenge_s: Option<f64>,
        #[serde(default)]
        hoehe: Option<f64>,
    },
}

impl MessAngabe {
    /// Plan des Testsignals und, wenn die Quelle eine Datei ist, ihre Samples.
    pub fn vorbereiten(&self, fs: u32) -> Result<(Plan, Option<Stereo>), String> {
        let endlich = |x: f64, was: &str| if x.is_finite() { Ok(x) } else { Err(format!("{was} ist keine endliche Zahl")) };
        Ok(match self {
            MessAngabe::Band { f_mess_hz, pegel_mess_dbfs, f_ausloeser_hz, ziel, kanal, pegel_dbfs, dauer_s, fenster } => {
                if pegel_dbfs.len() != dauer_s.len() || pegel_dbfs.len() < 2 {
                    return Err("band: pegel_dbfs und dauer_s brauchen gleich viele Werte, mindestens zwei".into());
                }
                let ziel = match ziel.as_deref() {
                    None | Some("haupt") => AusloeserZiel::Haupt,
                    Some("sidechain") => AusloeserZiel::Sidechain,
                    Some(andere) => return Err(format!("band: ziel „{andere}“: erlaubt sind haupt und sidechain")),
                };
                let kanal = match kanal.as_deref() {
                    None | Some("beide") => AusloeserKanal::Beide,
                    Some("links") => AusloeserKanal::Links,
                    Some("rechts") => AusloeserKanal::Rechts,
                    Some(andere) => return Err(format!("band: kanal „{andere}“: erlaubt sind beide, links, rechts")),
                };
                let f_mess = endlich(*f_mess_hz, "f_mess_hz")?;
                let f_ausl = endlich(f_ausloeser_hz.unwrap_or(f_mess), "f_ausloeser_hz")?;
                if f_mess <= 0.0 || f_ausl <= 0.0 {
                    return Err("band: Frequenzen müssen größer 0 sein".into());
                }
                // Perioden in ganzzahligem Verhältnis, damit ein kurzes Fenster beide Töne trennt
                let mut p_mess = messung::periode_fuer(fs, f_mess);
                let mut p_ausl = messung::periode_fuer(fs, f_ausl);
                if p_ausl >= p_mess {
                    p_ausl = p_mess * ((p_ausl as f64 / p_mess as f64).round() as usize).max(1);
                } else {
                    p_mess = p_ausl * ((p_mess as f64 / p_ausl as f64).round() as usize).max(1);
                }
                let gleich = ziel == AusloeserZiel::Haupt && p_ausl == p_mess;
                let amplitude = match pegel_mess_dbfs {
                    Some(p) => 10f64.powf(p / 20.0),
                    None if gleich => 0.0,
                    None => 0.1,
                };
                (faelle::plan_band(fs, p_mess, amplitude, Ausloeser { periode: p_ausl, ziel, kanal }, *fenster, pegel_dbfs, dauer_s), None)
            }
            MessAngabe::Vorecho { laenge_s, hoehe } => (Plan::Vorecho { vorlauf: fs as usize / 10, hoehe: hoehe.unwrap_or(0.25), laenge: (laenge_s.unwrap_or(2.0) * fs as f64).ceil().max(1.0) as usize }, None),
            MessAngabe::Spitzen { quelle, deckel_dbtp } => {
                let (q, signal) = quelle.quelle(fs)?;
                (Plan::Spitzen { quelle: q, deckel_dbtp: *deckel_dbtp }, signal)
            }
            MessAngabe::Lautheit { quelle, ziel_lufs, toleranz_lu, deckel_dbtp } => {
                let (q, signal) = quelle.quelle(fs)?;
                let ziel = ziel_lufs.map(|lufs| Ziel { lufs, toleranz_lu: toleranz_lu.unwrap_or(1.0), deckel_dbtp: deckel_dbtp.unwrap_or(-1.0) });
                (Plan::Lautheit { quelle: q, ziel }, signal)
            }
            MessAngabe::Aliasprofil { frequenzen_hz, pegel_dbfs, fenster } => {
                let f = frequenzen_hz.clone().unwrap_or_else(|| faelle::alias_frequenzen(fs));
                (faelle::plan_aliasprofil(fs, fenster.unwrap_or(16_384), &f, pegel_dbfs), None)
            }
            MessAngabe::Zweiton { f_a_hz, f_b_hz, pegel_dbfs, pegel_b_dbfs, fenster } => {
                (faelle::plan_zweiton(fs, fenster.unwrap_or(faelle::TON_FENSTER), *f_a_hz, *f_b_hz, 10f64.powf(pegel_dbfs / 20.0), 10f64.powf(pegel_b_dbfs.unwrap_or(*pegel_dbfs) / 20.0)), None)
            }
            MessAngabe::Edc { laenge_s, hoehe } => (Plan::Edc { vorlauf: fs as usize / 10, hoehe: hoehe.unwrap_or(0.5), laenge: (laenge_s.unwrap_or(4.0) * fs as f64).ceil().max(1.0) as usize }, None),
            alt => (alt.plan(fs), None),
        })
    }

    /// Plan der Messarten ohne Datei als Quelle. Für alle Arten: [`MessAngabe::vorbereiten`].
    pub fn plan(&self, fs: u32) -> Plan {
        match self {
            neu @ (MessAngabe::Band { .. } | MessAngabe::Vorecho { .. } | MessAngabe::Spitzen { .. } | MessAngabe::Lautheit { .. } | MessAngabe::Aliasprofil { .. } | MessAngabe::Zweiton { .. } | MessAngabe::Edc { .. }) => {
                neu.vorbereiten(fs).map(|(p, _)| p).unwrap_or_else(|e| panic!("Plan der Messung: {e}"))
            }
            MessAngabe::Frequenzgang { laenge_s, hoehe } => {
                let fs_u = fs as usize;
                Plan::Impuls { vorlauf: fs_u / 10, hoehe: hoehe.unwrap_or(0.25), laenge: (laenge_s.unwrap_or(2.0) * fs as f64).ceil() as usize }
            }
            MessAngabe::Sweep { amplitude } => match faelle::plan_sweep(fs) {
                Plan::Sweep { vorlauf, dauer, f_start, f_ende, blende, nachlauf, .. } => Plan::Sweep { vorlauf, dauer, f_start, f_ende, amplitude: amplitude.unwrap_or(0.25), blende, nachlauf },
                p => p,
            },
            MessAngabe::Harmonische { frequenzen_hz, pegel_dbfs } => {
                let toene: Vec<(f64, f64)> = frequenzen_hz.iter().flat_map(|&f| pegel_dbfs.iter().map(move |&p| (f, 10f64.powf(p / 20.0)))).collect();
                faelle::plan_ton(fs, &toene)
            }
            MessAngabe::Kennlinie { periode, von_dbfs, bis_dbfs, schritt_db, einschwingen_s, fenster_s } => {
                faelle::plan_kennlinie(fs, periode.unwrap_or_else(|| faelle::komp_periode(fs)), *von_dbfs, *bis_dbfs, *schritt_db, *einschwingen_s, fenster_s.unwrap_or(0.1))
            }
            MessAngabe::Sprung { periode, pegel_dbfs, dauer_s } => faelle::plan_sprung(fs, periode.unwrap_or_else(|| faelle::komp_periode(fs)), pegel_dbfs, dauer_s),
        }
    }
}

/// Parameter-ID aus ID oder genauem Namen.
pub fn param_id(k: &mut dyn Kandidat, schluessel: &str) -> Result<u32, String> {
    if let Ok(id) = schluessel.trim().parse::<u32>() {
        return Ok(id);
    }
    let liste = k.parameter()?;
    let treffer: Vec<u32> = liste.iter().filter(|p| p.name == schluessel).map(|p| p.id).collect();
    match treffer.as_slice() {
        [id] => Ok(*id),
        [] => Err(format!("Parameter „{schluessel}“ gibt es nicht")),
        _ => Err(format!("Parameter „{schluessel}“ gibt es mehrfach, bitte die ID nennen ({treffer:?})")),
    }
}

/// Einstellung setzen, Schritt für Schritt in der Reihenfolge der Datei.
pub fn einstellen(k: &mut dyn Kandidat, e: &Einstellung) -> Result<(), String> {
    for schritt in e {
        let schluessel = match &schritt.p {
            serde_json::Value::String(s) => s.clone(),
            andere => andere.to_string(),
        };
        let id = param_id(k, &schluessel)?;
        match (&schritt.text, schritt.normiert) {
            (Some(t), None) => {
                let w = match t {
                    serde_json::Value::String(s) => s.clone(),
                    andere => andere.to_string(),
                };
                k.parameter_setzen_text(id, &w).map_err(|f| format!("Parameter {schluessel} = „{w}“: {f}"))?;
            }
            (None, Some(w)) => k.parameter_setzen(id, w).map_err(|f| format!("Parameter {schluessel} = {w}: {f}"))?,
            _ => return Err(format!("Parameter {schluessel}: genau eines von „text“ und „normiert“ angeben")),
        }
    }
    Ok(())
}

/// Einen Kandidaten mit Einstellung messen und nach `ordner` schreiben.
#[allow(clippy::too_many_arguments)]
pub fn messen(angabe: &KandidatAngabe, einstellung: Option<&Einstellung>, fs: u32, block: usize, name: &str, plan: Plan, ordner: &Path, rohdaten: bool) -> Result<Messdatei, String> {
    let mut k = oeffnen(&angabe.spec, fs, block)?;
    if let Some(z) = &angabe.zustand {
        let daten = std::fs::read(z).map_err(|e| format!("{}: {e}", z.display()))?;
        k.zustand_setzen(&daten)?;
    }
    messen_mit(k.as_mut(), angabe, einstellung, name, plan, ordner, rohdaten)
}

/// Wie [`messen`], aber mit einem schon geöffneten Kandidaten (Zustand ist gesetzt).
pub fn messen_mit(k: &mut dyn Kandidat, angabe: &KandidatAngabe, einstellung: Option<&Einstellung>, name: &str, plan: Plan, ordner: &Path, rohdaten: bool) -> Result<Messdatei, String> {
    let einstellungen: Vec<&Einstellung> = einstellung.into_iter().collect();
    messen_voll(k, angabe, &einstellungen, name, plan, &Zusatz::default(), ordner, rohdaten).map(|g| g.erste)
}

/// Was eine Messung liefert: das Ergebnis des ersten Ausgangs, bei einem Kanal-Weg auch das des
/// zweiten, und die Rohaufnahme (für die Summe mehrerer Messungen).
pub struct Gemessen {
    pub erste: Messdatei,
    pub zweite: Option<Messdatei>,
    pub aufnahme: Aufnahme,
}

/// Messen mit allem: mehrere Einstellungen nacheinander (Grundeinstellung des Kandidaten, dann
/// `einstellungen` in dieser Reihenfolge), Kanal-Weg und fertiges Testsignal aus `zusatz`.
#[allow(clippy::too_many_arguments)]
pub fn messen_voll(k: &mut dyn Kandidat, angabe: &KandidatAngabe, einstellungen: &[&Einstellung], name: &str, plan: Plan, zusatz: &Zusatz, ordner: &Path, rohdaten: bool) -> Result<Gemessen, String> {
    einstellen(k, &angabe.grundeinstellung)?;
    for e in einstellungen {
        einstellen(k, e)?;
    }
    let aufnahme = messung::aufnehmen_mit(k, name, plan, None, zusatz)?;
    let (erste, zweite) = ausgabe::fall_auswerten_und_schreiben(ordner, &aufnahme)?;
    if !rohdaten {
        rohdaten_entfernen(ordner);
    }
    Ok(Gemessen { erste, zweite, aufnahme })
}

fn rohdaten_entfernen(ordner: &Path) {
    for d in ["stimulus.wav", "antwort.wav", "sidechain.wav"] {
        let _ = std::fs::remove_file(ordner.join(d));
    }
}

/// Kandidaten nach Angabe öffnen und den Zustand setzen.
pub fn kandidat_oeffnen(angabe: &KandidatAngabe, fs: u32, block: usize) -> Result<Box<dyn Kandidat>, String> {
    let mut k = oeffnen(&angabe.spec, fs, block)?;
    if let Some(z) = &angabe.zustand {
        let daten = std::fs::read(z).map_err(|e| format!("{}: {e}", z.display()))?;
        k.zustand_setzen(&daten)?;
    }
    Ok(k)
}

/// Summe gemessener Teile nach `ordner` schreiben (Verfahren 14) und, wenn es eine Messung des
/// ganzen Geräts gibt, mit ihr vergleichen (`ordner_vergleich`, Summe − Ganzes).
pub fn summe_schreiben(name: &str, teile: &[&Aufnahme], ganz: Option<&Messdatei>, ordner: &Path, ordner_vergleich: &Path, rohdaten: bool) -> Result<(Messdatei, Vec<crate::ergebnis::Kennzahl>), String> {
    let summe = messung::summieren(name, teile)?;
    let (erste, _) = ausgabe::fall_auswerten_und_schreiben(ordner, &summe)?;
    if !rohdaten {
        rohdaten_entfernen(ordner);
    }
    let kennzahlen = match ganz {
        Some(g) => ausgabe::vergleich_schreiben(ordner_vergleich, g, &erste)?.kennzahlen,
        None => Vec::new(),
    };
    Ok((erste, kennzahlen))
}

/// Ein Kandidat, der über die Reihe geladen bleibt, samt dem Stand direkt nach dem Öffnen.
struct Gehalten {
    k: Box<dyn Kandidat>,
    /// Zustand nach dem Öffnen; `None`, wenn der Kandidat keinen Zustand hergibt
    grundzustand: Option<Vec<u8>>,
    /// Wert je Parameter-ID nach dem Öffnen (Rückweg ohne Zustand)
    grundwerte: BTreeMap<u32, f64>,
}

impl Gehalten {
    fn oeffnen(angabe: &KandidatAngabe, fs: u32, block: usize) -> Result<Gehalten, String> {
        let mut k = oeffnen(&angabe.spec, fs, block)?;
        if let Some(z) = &angabe.zustand {
            let daten = std::fs::read(z).map_err(|e| format!("{}: {e}", z.display()))?;
            k.zustand_setzen(&daten)?;
        }
        let grundwerte = k.parameter()?.into_iter().map(|p| (p.id, p.wert)).collect();
        let grundzustand = k.zustand_holen().ok();
        k.halten(true);
        Ok(Gehalten { k, grundzustand, grundwerte })
    }

    /// Zurück auf den Stand nach dem Öffnen: über den Zustand, wenn es einen gibt, sonst jeden
    /// bisher gesetzten Parameter auf seinen Wert nach dem Öffnen.
    fn zuruecksetzen(&mut self) -> Result<(), String> {
        if let Some(z) = &self.grundzustand {
            return self.k.zustand_setzen(z);
        }
        for p in self.k.info().parameter {
            if let Some(w) = self.grundwerte.get(&p.id) {
                self.k.parameter_setzen(p.id, *w)?;
            }
        }
        Ok(())
    }
}

/// Zeile der Übersicht: Fall, die wichtigsten Kennzahlen des Vergleichs.
pub struct Zeile {
    pub fall: String,
    pub kennzahlen: Vec<crate::ergebnis::Kennzahl>,
    pub fehler: Option<String>,
}

/// Prüft, dass `name` ein einzelnes, sicheres Pfadsegment ohne Traversal, Pfadtrenner oder
/// Steuerzeichen ist.
pub fn sicherer_pfadname(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains(['/', '\\', '\0'])
        || name.chars().any(|c| c.is_control())
    {
        return Err(format!("Ungültiger Pfadname „{name}“: nur ein einzelner sicherer Ordnername erlaubt"));
    }
    let mut comps = Path::new(name).components();
    match (comps.next(), comps.next()) {
        (Some(std::path::Component::Normal(seg)), None) if seg == name => Ok(()),
        _ => Err(format!("Ungültiger Pfadname „{name}“: nur ein einzelner sicherer Ordnername erlaubt")),
    }
}

fn reihe_pfadnamen_pruefen(reihe: &Messreihe) -> Result<(), String> {
    for kname in reihe.kandidaten.keys() {
        sicherer_pfadname(kname).map_err(|e| format!("Kandidat: {e}"))?;
    }
    for fall in &reihe.faelle {
        sicherer_pfadname(&fall.name).map_err(|e| format!("Fall: {e}"))?;
        for kname in fall.einstellung.keys() {
            sicherer_pfadname(kname).map_err(|e| format!("Fall „{}“, Einstellung: {e}", fall.name))?;
        }
        if let Some((a, b)) = &fall.vergleich {
            sicherer_pfadname(a).map_err(|e| format!("Fall „{}“, Vergleich A: {e}", fall.name))?;
            sicherer_pfadname(b).map_err(|e| format!("Fall „{}“, Vergleich B: {e}", fall.name))?;
        }
        if let Some(summe) = &fall.summe {
            for (tname, je_kandidat) in &summe.teile {
                sicherer_pfadname(tname).map_err(|e| format!("Fall „{}“, Summe-Teil: {e}", fall.name))?;
                for kname in je_kandidat.keys() {
                    sicherer_pfadname(kname).map_err(|e| format!("Fall „{}“, Summe-Teil „{tname}“: {e}", fall.name))?;
                }
            }
        }
    }
    Ok(())
}

/// Ganze Messreihe laufen lassen. Fehler eines Falls brechen die Reihe nicht ab.
pub fn laufen(reihe: &Messreihe, nur: Option<&str>) -> Result<Vec<Zeile>, String> {
    reihe_pfadnamen_pruefen(reihe)?;
    std::fs::create_dir_all(&reihe.aus).map_err(|e| format!("{}: {e}", reihe.aus.display()))?;
    let mut zeilen = Vec::new();
    let mut gehalten: BTreeMap<String, Gehalten> = BTreeMap::new();
    for (i, fall) in reihe.faelle.iter().enumerate() {
        if let Some(n) = nur
            && !fall.name.contains(n)
        {
            continue;
        }
        eprintln!("Messreihe: {}/{} {}", i + 1, reihe.faelle.len(), fall.name);
        let fs = fall.abtastrate.unwrap_or(reihe.abtastrate);
        let mut dateien: BTreeMap<String, Gemessen> = BTreeMap::new();
        let mut fehler = Vec::new();
        let mut kennzahlen = Vec::new();
        let vorbereitet = fall.messung.vorbereiten(fs).and_then(|(plan, stimulus)| Ok((plan, Zusatz { kanaele: kanaele_lesen(fall.kanaele.as_deref(), fall.ausgaenge.as_deref())?, stimulus, neutral: fall.neutral })));
        let (plan, zusatz) = match vorbereitet {
            Ok(x) => x,
            Err(e) => {
                eprintln!("  Fehler: {e}");
                zeilen.push(Zeile { fall: fall.name.clone(), kennzahlen, fehler: Some(e) });
                continue;
            }
        };
        for (kname, angabe) in &reihe.kandidaten {
            // nur Kandidaten, die der Fall nennt (in `einstellung` oder `vergleich`)
            let genannt = fall.einstellung.contains_key(kname) || fall.vergleich.as_ref().is_some_and(|(a, b)| a == kname || b == kname);
            if !genannt {
                continue;
            }
            let ordner = reihe.aus.join(&fall.name).join(kname);
            let fallname = format!("{}_{kname}", fall.name);
            // Eine Messung dieses Kandidaten: Einstellung des Falls, dann die des Teils (bei einer Summe)
            let mut eine = |zusaetzlich: Option<&Einstellung>, name: &str, ziel: &Path, roh: bool| -> Result<Gemessen, String> {
                let einstellungen: Vec<&Einstellung> = fall.einstellung.get(kname).into_iter().chain(zusaetzlich).collect();
                if angabe.halten && fs == reihe.abtastrate {
                    // einmal öffnen, vor jeder Messung auf den Zustand nach dem Öffnen zurück
                    let r = (|| {
                        if !gehalten.contains_key(kname) {
                            gehalten.insert(kname.clone(), Gehalten::oeffnen(angabe, fs, reihe.blockgroesse)?);
                        }
                        let g = gehalten.get_mut(kname).expect("eben eingetragen");
                        g.zuruecksetzen()?;
                        messen_voll(g.k.as_mut(), angabe, &einstellungen, name, plan.clone(), &zusatz, ziel, roh)
                    })();
                    if r.is_err() {
                        gehalten.remove(kname);
                    }
                    r
                } else {
                    let mut k = kandidat_oeffnen(angabe, fs, reihe.blockgroesse)?;
                    messen_voll(k.as_mut(), angabe, &einstellungen, name, plan.clone(), &zusatz, ziel, roh)
                }
            };
            match eine(None, &fallname, &ordner, reihe.rohdaten) {
                Ok(m) => {
                    if let Some(summe) = &fall.summe {
                        // Teile messen, Antworten addieren, mit dem Ganzen vergleichen
                        let mut teile = Vec::new();
                        for (tname, je_kandidat) in &summe.teile {
                            let name = format!("{fallname}_teil_{tname}");
                            match eine(je_kandidat.get(kname), &name, &ordner.join(format!("teil_{tname}")), reihe.rohdaten) {
                                Ok(g) => teile.push(g.aufnahme),
                                Err(e) => fehler.push(format!("{kname}, Teil {tname}: {e}")),
                            }
                        }
                        if teile.len() == summe.teile.len() && !teile.is_empty() {
                            match summe_schreiben(&format!("{fallname}_summe"), &teile.iter().collect::<Vec<_>>(), Some(&m.erste), &ordner.join("summe"), &ordner.join("summe_gegen_ganz"), reihe.rohdaten) {
                                Ok((_, kz)) => kennzahlen.extend(kz),
                                Err(e) => fehler.push(format!("{kname}, Summe: {e}")),
                            }
                        }
                    }
                    dateien.insert(kname.clone(), m);
                }
                Err(e) => fehler.push(format!("{kname}: {e}")),
            }
        }
        if let Some((a, b)) = &fall.vergleich {
            match (dateien.get(a), dateien.get(b)) {
                (Some(da), Some(db)) => {
                    let versatz = db.erste.fall.latenz_gemeldet as i64 - da.erste.fall.latenz_gemeldet as i64;
                    let mr = crate::analyse::mrstft::berechnen_stereo_mit_versatz(&da.aufnahme.antwort, &db.aufnahme.antwort, versatz).ok();
                    match ausgabe::vergleich_schreiben_mit_mrstft(&reihe.aus.join(&fall.name).join("vergleich"), &da.erste, &db.erste, mr) {
                        Ok(v) => kennzahlen = v.kennzahlen,
                        Err(e) => fehler.push(format!("Vergleich: {e}")),
                    }
                    // zweiter Ausgang (rechts oder Seite), wenn beide Seiten ihn haben
                    if let (Some(za), Some(zb)) = (&da.zweite, &db.zweite) {
                        let name = za.fall.ausgang.clone().unwrap_or_else(|| "zweiter".into());
                        if let Err(e) = sicherer_pfadname(&name) {
                            fehler.push(format!("Vergleich ({name}): {e}"));
                        } else if let Err(e) = ausgabe::vergleich_schreiben(&reihe.aus.join(&fall.name).join(format!("vergleich_{name}")), za, zb) {
                            fehler.push(format!("Vergleich ({name}): {e}"));
                        }
                    }
                }
                _ => fehler.push("Vergleich: eine der beiden Messungen fehlt".into()),
            }
        }
        for f in &fehler {
            eprintln!("  Fehler: {f}");
        }
        zeilen.push(Zeile { fall: fall.name.clone(), kennzahlen, fehler: (!fehler.is_empty()).then(|| fehler.join("; ")) });
    }
    Ok(zeilen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sicherer_pfadname_weist_traversal_und_sonderzeichen_ab() {
        for ok in ["glocke_1k_q1_+6db", "kanal-eq", "v1.2", "teil1"] {
            assert!(sicherer_pfadname(ok).is_ok(), "{ok:?} sollte gültig sein");
        }
        for bad in ["", ".", "..", "../escape", "/tmp/outside", "a/b", "a\\b", "a\0b", "a\nb", "a\rb"] {
            assert!(sicherer_pfadname(bad).is_err(), "{bad:?} muss abgewiesen werden");
        }
    }

    #[test]
    fn laufen_weist_pfad_traversal_vor_ordneranlage_ab() {
        let basis = std::env::temp_dir().join(format!("osynth-messreihe-traversal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&basis);
        let sandbox = basis.join("sandbox");
        let aus = sandbox.join("out");
        let outside = basis.join("outside_abs");

        let faelle_json = [
            serde_json::json!({
                "aus": &aus,
                "kandidaten": { "ok": { "spec": "referenz:{\"geraet\":\"durch\"}" } },
                "faelle": [
                    { "name": "../escape", "messung": { "art": "frequenzgang", "laenge_s": 0.1 }, "einstellung": { "ok": [] } }
                ]
            }),
            serde_json::json!({
                "aus": &aus,
                "kandidaten": { "..": { "spec": "referenz:{\"geraet\":\"durch\"}" } },
                "faelle": [
                    { "name": "..", "messung": { "art": "frequenzgang", "laenge_s": 0.1 }, "einstellung": { "..": [] } }
                ]
            }),
            serde_json::json!({
                "aus": &aus,
                "kandidaten": { outside.to_str().unwrap(): { "spec": "referenz:{\"geraet\":\"durch\"}" } },
                "faelle": [
                    { "name": "ok", "messung": { "art": "frequenzgang", "laenge_s": 0.1 }, "einstellung": { outside.to_str().unwrap(): [] } }
                ]
            }),
            serde_json::json!({
                "aus": &aus,
                "kandidaten": { "ok": { "spec": "referenz:{\"geraet\":\"durch\"}" } },
                "faelle": [
                    {
                        "name": "ok",
                        "messung": { "art": "frequenzgang", "laenge_s": 0.1 },
                        "einstellung": { "ok": [] },
                        "summe": { "teile": { "../x": { "ok": [] } } }
                    }
                ]
            }),
            serde_json::json!({
                "aus": &aus,
                "kandidaten": { "ok": { "spec": "referenz:{\"geraet\":\"durch\"}" } },
                "faelle": [
                    { "name": "a/b", "messung": { "art": "frequenzgang", "laenge_s": 0.1 }, "einstellung": { "ok": [] } }
                ]
            }),
            serde_json::json!({
                "aus": &aus,
                "kandidaten": { "ok": { "spec": "referenz:{\"geraet\":\"durch\"}" } },
                "faelle": [
                    { "name": "ok", "messung": { "art": "frequenzgang", "laenge_s": 0.1 }, "einstellung": { "ok": [] }, "vergleich": ["../a", "ok"] }
                ]
            }),
        ];

        for (idx, val) in faelle_json.iter().enumerate() {
            let reihe: Messreihe = serde_json::from_value(val.clone()).unwrap();
            let err = laufen(&reihe, None);
            assert!(err.is_err(), "Traversal-Fall {idx} muss mit Err abgewiesen werden");
            assert!(!basis.exists(), "Traversal-Fall {idx} darf keinerlei Ordner anlegen");
        }
    }
}
