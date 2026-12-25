//! Schlagworte und Metadaten für Samples der Bibliothek (`Bibliothek/Schlagworte.json`).
//!
//! Speichert BPM, Tonart, Pack, Art (`loop` / `one-shot`) und Such-Schlagworte je
//! relativem Pfad unter `Samples/`. Die Datei entsteht nur, wenn Schlagworte geschrieben
//! werden (z. B. beim Splice-Import); ohne sie arbeitet die Bibliothek unverändert weiter.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Dateiname im Wurzelordner der Bibliothek (neben `Plugins.json` und `Samples/`).
pub const DATEI: &str = "Schlagworte.json";

/// Gespeicherte Metadaten zu einem Sample.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SampleEintrag {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tonart: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack: Option<String>,
    /// `"loop"` oder `"one-shot"`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art: Option<String>,
    /// Weitere Suchbegriffe (Kategorie, Instrument, Genre …)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schlagworte: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dauer_s: Option<f64>,
}

/// Gespeicherte Datei `Schlagworte.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SchlagwortDatei {
    #[serde(default = "eins")]
    pub version: u32,
    /// Relativer Pfad unter `Samples/` (Schrägstriche `/`) → Metadaten
    #[serde(default)]
    pub eintraege: BTreeMap<String, SampleEintrag>,
}

fn eins() -> u32 {
    1
}

/// Normiert einen Pfad relativ zu `Samples/` auf `/` als Schlüssel.
pub fn schluessel(rel: &Path) -> String {
    rel.to_string_lossy().replace('\\', "/")
}

/// Vorbereiteter Suchindex im Speicher (für schnelles Filtern auch bei Tausenden Dateien).
#[derive(Clone, Debug, Default)]
pub struct SchlagwortIndex {
    /// Relativer Pfad unter `Samples/` → Eintrag und kleingeschriebener Suchtext
    eintraege: BTreeMap<String, (SampleEintrag, String)>,
}

impl SchlagwortIndex {
    pub fn aus_datei(d: SchlagwortDatei) -> Self {
        let eintraege = d
            .eintraege
            .into_iter()
            .map(|(k, e)| {
                let s = suchtext(&e);
                (k, (e, s))
            })
            .collect();
        SchlagwortIndex { eintraege }
    }

    pub fn laden(bib_wurzel: &Path) -> Self {
        let pfad = bib_wurzel.join(DATEI);
        let Ok(text) = fs::read_to_string(pfad) else {
            return Self::default();
        };
        let Ok(d) = serde_json::from_str::<SchlagwortDatei>(&text) else {
            return Self::default();
        };
        Self::aus_datei(d)
    }

    pub fn ist_leer(&self) -> bool {
        self.eintraege.is_empty()
    }

    pub fn len(&self) -> usize {
        self.eintraege.len()
    }

    pub fn eintrag(&self, rel: &Path) -> Option<&SampleEintrag> {
        self.eintraege.get(&schluessel(rel)).map(|(e, _)| e)
    }

    /// Liefert den vorberechneten, kleingeschriebenen Suchtext zu einem normierten Schlüssel (`/`).
    pub fn suchtext_fuer(&self, key: &str) -> Option<&str> {
        self.eintraege.get(key).map(|(_, s)| s.as_str())
    }

    /// Prüft, ob alle Suchwörter (kleingeschrieben, durch Leerzeichen getrennt) in Dateiname,
    /// Ordnerpfad oder gespeicherten Schlagworten vorkommen.
    pub fn passt(&self, rel: &Path, suchwoerter: &[&str]) -> bool {
        if suchwoerter.is_empty() {
            return true;
        }
        let k = schluessel(rel);
        let pfad_klein = k.to_lowercase();
        let meta = self.eintraege.get(&k).map(|(_, s)| s.as_str()).unwrap_or("");
        suchwoerter.iter().all(|w| pfad_klein.contains(w) || meta.contains(w))
    }
}

fn suchtext(e: &SampleEintrag) -> String {
    let mut teile = Vec::new();
    if let Some(b) = e.bpm {
        let r = b.round() as u32;
        teile.push(format!("{r} {r}bpm"));
        if (b - b.round()).abs() >= 0.05 {
            teile.push(format!("{b:.1}"));
        }
    }
    if let Some(t) = &e.tonart {
        teile.push(t.to_lowercase());
    }
    if let Some(p) = &e.pack {
        teile.push(p.to_lowercase());
    }
    if let Some(a) = &e.art {
        teile.push(a.to_lowercase());
    }
    for s in &e.schlagworte {
        teile.push(s.to_lowercase());
    }
    teile.join(" ")
}

/// Liest `Schlagworte.json` streng vor dem Schreiben; bei Beschädigung wird `.kaputt` gesichert.
pub fn lesen_streng(bib_wurzel: &Path) -> Result<SchlagwortDatei, String> {
    let pfad = bib_wurzel.join(DATEI);
    let text = match fs::read_to_string(&pfad) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(SchlagwortDatei { version: 1, eintraege: BTreeMap::new() });
        }
        Err(e) => return Err(format!("Schlagworte.json lesen: {e}")),
    };
    match serde_json::from_str(&text) {
        Ok(d) => Ok(d),
        Err(e) => {
            let sicherung = kaputt_sichern(&pfad);
            let hinweis = match sicherung {
                Some(p) => format!(" (Sicherung unter ‚{}‘ abgelegt)", p.file_name().unwrap_or_default().to_string_lossy()),
                None => String::new(),
            };
            Err(format!("Schlagworte.json ist beschädigt: {e}{hinweis}"))
        }
    }
}

/// Schreibt `Schlagworte.json` atomar (`tmp -> fsync -> rename -> dir-fsync`).
pub fn schreiben(bib_wurzel: &Path, d: &SchlagwortDatei) -> Result<(), String> {
    static ZAEHLER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let text = serde_json::to_string_pretty(d).map_err(|e| e.to_string())?;
    let ziel = bib_wurzel.join(DATEI);
    let nr = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = bib_wurzel.join(format!(".{DATEI}.{}.{nr}.tmp", std::process::id()));
    (|| -> std::io::Result<()> {
        let mut f = File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        fs::rename(&tmp, &ziel)?;
        if let Ok(dir) = File::open(bib_wurzel) {
            let _ = dir.sync_all();
        }
        Ok(())
    })()
    .map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Schlagworte.json sichern: {e}")
    })
}

/// Überträgt einen vorhandenen Schlagwort-Eintrag nach dem Verschieben einer Datei.
/// Tut nichts, wenn `Schlagworte.json` nicht existiert oder keinen Eintrag hat.
pub fn eintrag_verschieben(bib_wurzel: &Path, alt_rel: &Path, neu_rel: &Path) {
    if !bib_wurzel.join(DATEI).is_file() {
        return;
    }
    let Ok(mut d) = lesen_streng(bib_wurzel) else { return };
    let alt = schluessel(alt_rel);
    if let Some(e) = d.eintraege.remove(&alt) {
        d.eintraege.insert(schluessel(neu_rel), e);
        let _ = schreiben(bib_wurzel, &d);
    }
}

/// Aktualisiert alle Schlüssel unter einem umbenannten Ordner.
pub fn ordner_umbenennen(bib_wurzel: &Path, alt_rel: &Path, neu_rel: &Path) {
    if !bib_wurzel.join(DATEI).is_file() {
        return;
    }
    let Ok(mut d) = lesen_streng(bib_wurzel) else { return };
    let praefix_alt = format!("{}/", schluessel(alt_rel));
    let praefix_neu = format!("{}/", schluessel(neu_rel));
    let betroffen: Vec<String> = d.eintraege.keys().filter(|k| k.starts_with(&praefix_alt)).cloned().collect();
    if betroffen.is_empty() {
        return;
    }
    for k in betroffen {
        if let Some(e) = d.eintraege.remove(&k) {
            let neu = format!("{praefix_neu}{}", &k[praefix_alt.len()..]);
            d.eintraege.insert(neu, e);
        }
    }
    let _ = schreiben(bib_wurzel, &d);
}

fn kaputt_sichern(pfad: &Path) -> Option<PathBuf> {
    let basis = format!("{}.kaputt", pfad.file_name()?.to_string_lossy());
    let eltern = pfad.parent()?;
    for i in 0..1000 {
        let name = if i == 0 { basis.clone() } else { format!("{basis}.{i}") };
        let ziel = eltern.join(name);
        if !ziel.exists() {
            if fs::rename(pfad, &ziel).is_ok() {
                return Some(ziel);
            }
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schreiben_laden_suchen_und_verschieben() {
        let tmp = tempfile::tempdir().unwrap();
        let mut d = SchlagwortDatei { version: 1, eintraege: BTreeMap::new() };
        d.eintraege.insert(
            "Loops/Drums/Break_128.wav".into(),
            SampleEintrag {
                bpm: Some(128.0),
                tonart: Some("Dm".into()),
                pack: Some("Eliminate - Cyber Trap".into()),
                art: Some("loop".into()),
                schlagworte: vec!["drums".into(), "trap".into()],
                dauer_s: Some(3.75),
            },
        );
        schreiben(tmp.path(), &d).unwrap();
        let idx = SchlagwortIndex::laden(tmp.path());
        assert_eq!(idx.len(), 1);
        let rel = Path::new("Loops/Drums/Break_128.wav");
        assert!(idx.passt(rel, &["128", "trap"]));
        assert!(idx.passt(rel, &["dm", "eliminate"]));
        assert!(idx.passt(rel, &["128bpm", "loop"]));
        assert!(!idx.passt(rel, &["128", "vocal"]));

        eintrag_verschieben(tmp.path(), rel, Path::new("Ablage/Break_128.wav"));
        let idx2 = SchlagwortIndex::laden(tmp.path());
        assert!(idx2.eintrag(rel).is_none());
        assert_eq!(idx2.eintrag(Path::new("Ablage/Break_128.wav")).unwrap().bpm, Some(128.0));
    }

    #[test]
    fn kaputte_datei_wird_gesichert() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join(DATEI), "{ kaputt").unwrap();
        let err = lesen_streng(tmp.path()).unwrap_err();
        assert!(err.contains("beschädigt"), "{err}");
        assert!(tmp.path().join("Schlagworte.json.kaputt").is_file());
    }
}
