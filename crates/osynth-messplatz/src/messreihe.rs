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
use crate::aufnahme::Plan;
use crate::ergebnis::Messdatei;
use crate::kandidat::{Kandidat, oeffnen};
use crate::pruefreihe::faelle;
use crate::{analyse, ausgabe, messung};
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

#[derive(Deserialize)]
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
}

impl MessAngabe {
    pub fn plan(&self, fs: u32) -> Plan {
        match self {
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
    einstellen(k, &angabe.grundeinstellung)?;
    if let Some(e) = einstellung {
        einstellen(k, e)?;
    }
    let aufnahme = messung::aufnehmen(k, name, plan, None)?;
    let ergebnis = analyse::auswerten(&aufnahme)?;
    ausgabe::fall_schreiben(ordner, &aufnahme, &ergebnis)?;
    if !rohdaten {
        for d in ["stimulus.wav", "antwort.wav"] {
            let _ = std::fs::remove_file(ordner.join(d));
        }
    }
    Ok(Messdatei { schema: crate::aufnahme::SCHEMA, fall: aufnahme.fall, ergebnis })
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

/// Ganze Messreihe laufen lassen. Fehler eines Falls brechen die Reihe nicht ab.
pub fn laufen(reihe: &Messreihe, nur: Option<&str>) -> Result<Vec<Zeile>, String> {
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
        let plan = fall.messung.plan(fs);
        let mut dateien: BTreeMap<String, Messdatei> = BTreeMap::new();
        let mut fehler = Vec::new();
        for (kname, angabe) in &reihe.kandidaten {
            // nur Kandidaten, die der Fall nennt (in `einstellung` oder `vergleich`)
            let genannt = fall.einstellung.contains_key(kname) || fall.vergleich.as_ref().is_some_and(|(a, b)| a == kname || b == kname);
            if !genannt {
                continue;
            }
            let ordner = reihe.aus.join(&fall.name).join(kname);
            let fallname = format!("{}_{kname}", fall.name);
            let ergebnis = if angabe.halten && fs == reihe.abtastrate {
                // einmal öffnen, vor jedem Fall auf den Zustand nach dem Öffnen zurück
                let r = (|| {
                    if !gehalten.contains_key(kname) {
                        gehalten.insert(kname.clone(), Gehalten::oeffnen(angabe, fs, reihe.blockgroesse)?);
                    }
                    let g = gehalten.get_mut(kname).expect("eben eingetragen");
                    g.zuruecksetzen()?;
                    messen_mit(g.k.as_mut(), angabe, fall.einstellung.get(kname), &fallname, plan.clone(), &ordner, reihe.rohdaten)
                })();
                if r.is_err() {
                    gehalten.remove(kname);
                }
                r
            } else {
                messen(angabe, fall.einstellung.get(kname), fs, reihe.blockgroesse, &fallname, plan.clone(), &ordner, reihe.rohdaten)
            };
            match ergebnis {
                Ok(m) => {
                    dateien.insert(kname.clone(), m);
                }
                Err(e) => fehler.push(format!("{kname}: {e}")),
            }
        }
        let mut kennzahlen = Vec::new();
        if let Some((a, b)) = &fall.vergleich {
            match (dateien.get(a), dateien.get(b)) {
                (Some(da), Some(db)) => match ausgabe::vergleich_schreiben(&reihe.aus.join(&fall.name).join("vergleich"), da, db) {
                    Ok(v) => kennzahlen = v.kennzahlen,
                    Err(e) => fehler.push(format!("Vergleich: {e}")),
                },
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
