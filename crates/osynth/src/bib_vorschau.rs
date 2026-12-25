//! Hintergrund-Lader und Zwischenspeicher für Wellenformen und Sample-Metadaten der Bibliothek.
//!
//! Ein einzelner Hintergrund-Thread mit „Letzter gewinnt“-Slot verhindert Thread-Flut und
//! Ruckeln beim schnellen Durchklicken durch Tausende Dateien. Fertige Übersichten werden
//! begrenzt (LRU) zwischengespeichert und über Dateigröße/Änderungszeit frisch gehalten.
use crate::sample_info::{self, SampleInfo};
use crate::schlagworte::SampleEintrag;
use crate::wellenform::{self, Uebersicht};
use eframe::egui;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::UNIX_EPOCH;

/// Höchstens so viele Wellenform-Übersichten bleiben gleichzeitig im Speicher.
const MAX_CACHE: usize = 256;
/// Höchstens so viele schnelle Kopf-Analysen bleiben gleichzeitig im Speicher.
const MAX_SOFORT: usize = 2048;

/// Datei-Fingerabdruck (Größe + Änderungszeit), erkennt geänderte Dateien.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stand {
    len: u64,
    mtime_ns: u128,
}

fn datei_stand(pfad: &Path) -> Option<Stand> {
    let m = std::fs::metadata(pfad).ok()?;
    let mtime_ns = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
    Some(Stand { len: m.len(), mtime_ns })
}

/// Fertig berechnete Vorschau-Daten für eine Datei.
#[derive(Clone, Debug)]
pub struct VorschauDaten {
    pub welle: Option<Arc<Uebersicht>>,
    pub info: SampleInfo,
    pub fehler: Option<String>,
}

struct CacheEintrag {
    stand: Option<Stand>,
    daten: VorschauDaten,
    zuletzt: u64,
}

struct Auftrag {
    pfad: PathBuf,
    anzeigename: Option<String>,
    stand: Option<Stand>,
    eintrag: Option<SampleEintrag>,
    ctx: egui::Context,
}

struct Ergebnis {
    pfad: PathBuf,
    stand: Option<Stand>,
    daten: VorschauDaten,
}

/// Zwischenspeicher + Einzel-Worker für Bibliothek-Wellenformen und Sample-Analyse.
pub struct BibVorschau {
    cache: HashMap<PathBuf, CacheEintrag>,
    /// Schnelle Kopf-Analyse (ohne Audio-Dekodierung), begrenzt (LRU), bis der Worker fertig ist
    sofort: HashMap<PathBuf, (SampleInfo, u64)>,
    takt: u64,
    slot: Option<Arc<(Mutex<Option<Auftrag>>, Condvar)>>,
    rx: Option<Receiver<Ergebnis>>,
    /// Zuletzt angeforderter Pfad (damit ein unveränderter Rahmen nicht erneut sendet)
    angefordert: Option<PathBuf>,
}

impl Default for BibVorschau {
    fn default() -> Self {
        BibVorschau {
            cache: HashMap::new(),
            sofort: HashMap::new(),
            takt: 0,
            slot: None,
            rx: None,
            angefordert: None,
        }
    }
}

impl BibVorschau {
    /// Fertige Hintergrund-Ergebnisse übernehmen.
    pub fn abholen(&mut self) {
        let Some(rx) = &self.rx else { return };
        while let Ok(e) = rx.try_recv() {
            if self.angefordert.as_deref() == Some(e.pfad.as_path()) {
                self.angefordert = None;
            }
            self.takt += 1;
            self.sofort.insert(e.pfad.clone(), (e.daten.info.clone(), self.takt));
            self.cache.insert(e.pfad, CacheEintrag { stand: e.stand, daten: e.daten, zuletzt: self.takt });
        }
        self.begrenzen();
    }

    fn begrenzen(&mut self) {
        if self.cache.len() > MAX_CACHE {
            let mut eintraege: Vec<(u64, PathBuf)> = self.cache.iter().map(|(k, v)| (v.zuletzt, k.clone())).collect();
            let entfernen = self.cache.len() - MAX_CACHE + MAX_CACHE / 4;
            let grenze = entfernen.min(eintraege.len());
            if grenze > 0 {
                eintraege.select_nth_unstable_by_key(grenze - 1, |(t, _)| *t);
                for (_, k) in eintraege.into_iter().take(grenze) {
                    self.cache.remove(&k);
                }
            }
        }
        self.sofort_begrenzen();
    }

    fn sofort_begrenzen(&mut self) {
        if self.sofort.len() > MAX_SOFORT {
            let mut eintraege: Vec<(u64, PathBuf)> = self.sofort.iter().map(|(k, (_, t))| (*t, k.clone())).collect();
            let entfernen = self.sofort.len() - MAX_SOFORT + MAX_SOFORT / 4;
            let grenze = entfernen.min(eintraege.len());
            if grenze > 0 {
                eintraege.select_nth_unstable_by_key(grenze - 1, |(t, _)| *t);
                for (_, k) in eintraege.into_iter().take(grenze) {
                    self.sofort.remove(&k);
                }
            }
        }
    }

    fn worker_sicherstellen(&mut self) {
        if self.slot.is_some() {
            return;
        }
        let slot: Arc<(Mutex<Option<Auftrag>>, Condvar)> = Arc::new((Mutex::new(None), Condvar::new()));
        let (tx, rx): (Sender<Ergebnis>, Receiver<Ergebnis>) = channel();
        let w_slot = slot.clone();
        let _ = std::thread::Builder::new().name("osynth-bib-vorschau".into()).spawn(move || {
            let (lock, cv) = &*w_slot;
            loop {
                let auftrag = {
                    let mut guard = match lock.lock() {
                        Ok(g) => g,
                        Err(_) => break,
                    };
                    while guard.is_none() {
                        guard = match cv.wait(guard) {
                            Ok(g) => g,
                            Err(_) => return,
                        };
                    }
                    guard.take().unwrap()
                };
                let (welle, fehler) = match wellenform::berechnen(&auftrag.pfad) {
                    Ok(u) => (Some(Arc::new(u)), None),
                    Err(e) => (None, Some(e)),
                };
                let info = sample_info::analysieren_mit_name(&auftrag.pfad, auftrag.anzeigename.as_deref(), auftrag.eintrag.as_ref(), true);
                let ctx = auftrag.ctx;
                if tx.send(Ergebnis { pfad: auftrag.pfad, stand: auftrag.stand, daten: VorschauDaten { welle, info, fehler } }).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        self.slot = Some(slot);
        self.rx = Some(rx);
    }

    /// Holt fertige Vorschau-Daten oder stößt sie im Hintergrund an („Letzter gewinnt“).
    pub fn holen(&mut self, pfad: &Path, anzeigename: Option<&str>, eintrag: Option<&SampleEintrag>, ctx: &egui::Context) -> Option<&VorschauDaten> {
        let stand = datei_stand(pfad);
        let gueltig = self.cache.get(pfad).is_some_and(|c| c.stand == stand);
        if gueltig {
            self.takt += 1;
            if let Some(c) = self.cache.get_mut(pfad) {
                c.zuletzt = self.takt;
            }
            return self.cache.get(pfad).map(|c| &c.daten);
        }
        if self.angefordert.as_deref() != Some(pfad) {
            self.worker_sicherstellen();
            if let Some(slot) = &self.slot {
                let (lock, cv) = &**slot;
                if let Ok(mut guard) = lock.lock() {
                    *guard = Some(Auftrag {
                        pfad: pfad.to_path_buf(),
                        anzeigename: anzeigename.map(String::from),
                        stand,
                        eintrag: eintrag.cloned(),
                        ctx: ctx.clone(),
                    });
                    cv.notify_one();
                }
            }
            self.angefordert = Some(pfad.to_path_buf());
        }
        None
    }

    /// Liefert sofort verfügbare Sample-Metadaten (aus Cache oder schneller Kopf-Analyse).
    pub fn info_sofort(&mut self, pfad: &Path, anzeigename: Option<&str>, eintrag: Option<&SampleEintrag>) -> SampleInfo {
        if let Some(c) = self.cache.get(pfad) {
            return c.daten.info.clone();
        }
        if let Some((i, t)) = self.sofort.get_mut(pfad) {
            self.takt += 1;
            *t = self.takt;
            return i.clone();
        }
        let info = sample_info::analysieren_mit_name(pfad, anzeigename, eintrag, false);
        self.takt += 1;
        self.sofort.insert(pfad.to_path_buf(), (info.clone(), self.takt));
        self.sofort_begrenzen();
        info
    }

    /// Gibt an, ob für `pfad` gerade eine Berechnung läuft.
    pub fn laedt(&self, pfad: &Path) -> bool {
        self.angefordert.as_deref() == Some(pfad)
    }

    /// Cache zurücksetzen (z. B. nach Bibliothekswechsel).
    pub fn leeren(&mut self) {
        self.cache.clear();
        self.sofort.clear();
        self.angefordert = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sofort_cache_bleibt_begrenzt() {
        let mut bv = BibVorschau::default();
        for i in 0..(MAX_SOFORT + 500) {
            let p = PathBuf::from(format!("/nicht-vorhanden/sample_{i}.wav"));
            let _ = bv.info_sofort(&p, Some("kick.wav"), None);
        }
        assert!(bv.sofort.len() <= MAX_SOFORT, "sofort-Cache unbegrenzt gewachsen: {}", bv.sofort.len());
    }
}
