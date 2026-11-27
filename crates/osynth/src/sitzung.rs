//! PLATZHALTER (C1) – wird durch Paket C2/D ersetzt
//!
//! Sitzung nach dem Vertrag in docs/m1-plan.md, nur im Speicher: „Speichern“ zählt
//! Versionen hoch und hält Schnappschüsse, Samples bleiben an ihrem Ort auf der Platte.
use osynth_modell::{Inhalt, Projekt, SampleVerweis, StretchModus};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub struct Sitzung {
    pub projekt: Projekt,
    ordner: PathBuf,
    versionen: Vec<(VersionInfo, Projekt)>,
    samples: Arc<Mutex<HashMap<Inhalt, PathBuf>>>,
    zustaende: Arc<Mutex<HashMap<Inhalt, Vec<u8>>>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VersionInfo {
    pub nummer: u32,
    pub name: Option<String>,
    pub zeit: String,
    pub zusammenfassung: String,
    pub variante: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportInfo {
    pub sample: SampleVerweis,
    pub dauer_s: f64,
    pub abtastrate: u32,
    pub kanaele: u16,
    pub tempo_vorschlag: Option<f64>,
    pub modus_vorschlag: StretchModus,
}

fn jetzt() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("heute {:02}:{:02}", (t / 3600) % 24, (t / 60) % 60)
}

impl Sitzung {
    pub fn neu(ordner: &Path, titel: &str) -> Result<Sitzung, String> {
        Ok(Sitzung {
            projekt: Projekt::neu(titel, 120.0),
            ordner: ordner.to_path_buf(),
            versionen: Vec::new(),
            samples: Arc::new(Mutex::new(HashMap::new())),
            zustaende: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    pub fn oeffnen(ordner: &Path) -> Result<Sitzung, String> {
        Err(format!("{}: Öffnen kann der Platzhalter nicht", ordner.display()))
    }

    pub fn ordner(&self) -> &Path {
        &self.ordner
    }

    pub fn speichern(&mut self, name: Option<&str>) -> Result<Option<u32>, String> {
        if !self.ungespeichert() && name.is_none() {
            return Ok(None);
        }
        let nummer = self.versionen.last().map(|v| v.0.nummer + 1).unwrap_or(1);
        let aenderungen = self.aenderungen();
        let info = VersionInfo {
            nummer,
            name: name.map(str::to_string),
            zeit: jetzt(),
            zusammenfassung: if aenderungen.is_empty() { "Erste Version".into() } else { aenderungen.join(", ") },
            variante: "Original".into(),
        };
        self.versionen.push((info, self.projekt.clone()));
        Ok(Some(nummer))
    }

    pub fn ungespeichert(&self) -> bool {
        self.versionen.last().map(|v| v.1 != self.projekt).unwrap_or(true)
    }

    pub fn aktuelle_version(&self) -> Option<VersionInfo> {
        self.versionen.last().map(|v| v.0.clone())
    }

    pub fn versionen(&self) -> Vec<VersionInfo> {
        self.versionen.iter().rev().map(|v| v.0.clone()).collect()
    }

    pub fn aenderungen(&self) -> Vec<String> {
        let Some((_, alt)) = self.versionen.last() else { return Vec::new() };
        let p = &self.projekt;
        let mut a = Vec::new();
        if alt.tempo != p.tempo {
            a.push(format!("Tempo {} statt {}", p.tempo, alt.tempo));
        }
        if alt.spuren.len() != p.spuren.len() {
            a.push(format!("{} Spuren statt {}", p.spuren.len(), alt.spuren.len()));
        }
        let clips = |q: &Projekt| q.spuren.iter().map(|s| s.clips.len()).sum::<usize>();
        if clips(alt) != clips(p) {
            a.push(format!("{} Clips statt {}", clips(p), clips(alt)));
        }
        if a.is_empty() && alt != p {
            a.push("Arrangement geändert".into());
        }
        a
    }

    pub fn wiederherstellen(&mut self, nummer: u32) -> Result<(), String> {
        let p = self.versionen.iter().find(|v| v.0.nummer == nummer).map(|v| v.1.clone()).ok_or("Version fehlt")?;
        self.projekt = p;
        self.speichern(Some(&format!("v{nummer} wiederhergestellt")))?;
        Ok(())
    }

    pub fn sample_importieren(&mut self, datei: &Path) -> Result<ImportInfo, String> {
        let bytes = std::fs::read(datei).map_err(|e| format!("{}: {e}", datei.display()))?;
        let inhalt = Inhalt::von_bytes(&bytes);
        // WAV direkt, andere Formate über die Wellenform-Übersicht (symphonia)
        let (dauer_s, abtastrate, kanaele) = match hound::WavReader::new(std::io::Cursor::new(&bytes)) {
            Ok(r) => (r.duration() as f64 / r.spec().sample_rate as f64, r.spec().sample_rate, r.spec().channels),
            Err(_) => {
                let u = crate::wellenform::berechnen(datei)?;
                (u.dauer_s(), u.abtastrate, 2)
            }
        };
        let name = datei.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        self.samples.lock().unwrap().insert(inhalt.clone(), datei.to_path_buf());
        let klein = name.to_lowercase();
        let rhythmisch = ["kick", "clap", "snare", "hat", "drum", "perc", "loop", "beat"].iter().any(|w| klein.contains(w));
        let tempo_vorschlag = klein
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|t| t.parse::<f64>().ok())
            .find(|t| (60.0..=200.0).contains(t));
        Ok(ImportInfo {
            sample: SampleVerweis { datei: name, inhalt, bytes: bytes.len() as u64 },
            dauer_s,
            abtastrate,
            kanaele,
            tempo_vorschlag,
            modus_vorschlag: if rhythmisch { StretchModus::Rhythmisch } else { StretchModus::Tonal },
        })
    }

    pub fn sample_pfad(&self, s: &SampleVerweis) -> PathBuf {
        self.samples.lock().unwrap().get(&s.inhalt).cloned().unwrap_or_else(|| self.ordner.join(&s.datei))
    }

    pub fn sample_quelle(&self) -> Box<dyn osynth_engine::SampleQuelle> {
        Box::new(Quelle { samples: self.samples.clone(), zustaende: self.zustaende.clone(), ordner: self.ordner.clone() })
    }

    pub fn zustand_ablegen(&mut self, plugin_id: &str, bytes: &[u8]) -> Result<(), String> {
        let inhalt = Inhalt::von_bytes(bytes);
        self.zustaende.lock().unwrap().insert(inhalt.clone(), bytes.to_vec());
        for k in self.projekt.spuren.iter_mut().map(|s| &mut s.kanal).chain(self.projekt.busse.iter_mut().map(|b| &mut b.kanal)).chain(std::iter::once(&mut self.projekt.master)) {
            for g in &mut k.geraete {
                if g.id == plugin_id {
                    g.zustand = Some(inhalt.clone());
                }
            }
        }
        Ok(())
    }

    pub fn zustand_laden(&self, inhalt: &Inhalt) -> Result<Vec<u8>, String> {
        self.zustaende.lock().unwrap().get(inhalt).cloned().ok_or_else(|| "Zustand fehlt".into())
    }
}

struct Quelle {
    samples: Arc<Mutex<HashMap<Inhalt, PathBuf>>>,
    zustaende: Arc<Mutex<HashMap<Inhalt, Vec<u8>>>>,
    ordner: PathBuf,
}

impl osynth_engine::SampleQuelle for Quelle {
    fn pfad(&self, s: &SampleVerweis) -> PathBuf {
        self.samples.lock().unwrap().get(&s.inhalt).cloned().unwrap_or_else(|| self.ordner.join(&s.datei))
    }
    fn zustand(&self, inhalt: &Inhalt) -> Option<Vec<u8>> {
        self.zustaende.lock().unwrap().get(inhalt).cloned()
    }
}
