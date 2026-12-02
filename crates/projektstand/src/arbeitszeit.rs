//! Projektzeit (OSY-107): wie lange ein Projekt schon offen war und wie lange daran
//! gearbeitet wurde.
//!
//! Die beiden Zähler liegen in `verlauf/arbeitszeit.json`, **neben** den Versionen und nicht im
//! Projektstand selbst. Das hat drei Gründe:
//!
//! * Die Zeit läuft über alle Versionen und Varianten fort. Wer eine alte Version
//!   wiederherstellt, dreht die Uhr nicht zurück.
//! * Ein tickender Zähler im Projektstand würde das Projekt dauernd als „ungesichert“
//!   zeigen, jede Autosicherung auslösen und in der Liste der Änderungen stehen.
//! * Rückgängig soll die Zeit nicht anfassen.
//!
//! Geschrieben wird wie alles andere absturzsicher (`tmp → fsync → rename → dir-fsync`). Eine
//! unlesbare Datei wird nicht still überschrieben, sondern als `arbeitszeit.json.kaputt`
//! beiseitegelegt; gezählt wird dann wieder ab null.
use crate::datei;
use crate::fehler::{Ergebnis, MitPfad};
use crate::speicher::Projektspeicher;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;

/// Die beiden Zähler eines Projekts in ganzen Sekunden.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Arbeitszeit {
    /// So lange war das Projekt insgesamt in OSYNTH geöffnet.
    pub geoeffnet_s: u64,
    /// So lange wurde daran gearbeitet (Eingabe oder Wiedergabe). Nie größer als
    /// [`geoeffnet_s`](Self::geoeffnet_s).
    pub aktiv_s: u64,
}

impl Arbeitszeit {
    /// Gearbeitet kann nie länger sein als geöffnet (eine von Hand geänderte Datei).
    fn bereinigt(self) -> Arbeitszeit {
        Arbeitszeit { geoeffnet_s: self.geoeffnet_s, aktiv_s: self.aktiv_s.min(self.geoeffnet_s) }
    }
}

impl Projektspeicher {
    pub fn arbeitszeit_datei(&self) -> PathBuf {
        self.verlauf().join("arbeitszeit.json")
    }

    /// Stand der Projektzeit. Fehlt die Datei (neues oder älteres Projekt), beginnt die Zählung
    /// bei null. Ist sie unlesbar, wird sie als `arbeitszeit.json.kaputt` beiseitegelegt und
    /// ebenfalls bei null begonnen: Das Projekt öffnet in jedem Fall.
    pub fn arbeitszeit(&self) -> Arbeitszeit {
        let datei = self.arbeitszeit_datei();
        let bytes = match fs::read(&datei) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Arbeitszeit::default(),
            Err(_) => return Arbeitszeit::default(),
        };
        match serde_json::from_slice::<Arbeitszeit>(&bytes) {
            Ok(z) => z.bereinigt(),
            Err(_) => {
                let _ = fs::rename(&datei, datei.with_extension("json.kaputt"));
                Arbeitszeit::default()
            }
        }
    }

    /// Projektzeit absturzsicher schreiben. Gibt es das Projekt nicht mehr (Ordner gelöscht),
    /// geschieht nichts: Die Uhr legt keinen Ordner wieder an.
    pub fn arbeitszeit_schreiben(&self, zeit: Arbeitszeit) -> Ergebnis<()> {
        if !self.variantendatei().is_file() {
            return Ok(());
        }
        let mut bytes = serde_json::to_vec_pretty(&zeit.bereinigt())?;
        bytes.push(b'\n');
        datei::schreiben_falls_anders(&self.tmp(), &self.arbeitszeit_datei(), &bytes).mit_pfad(self.arbeitszeit_datei())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::Projekt;

    fn projekt(ordner: &std::path::Path) -> Projektspeicher {
        Projektspeicher::anlegen(ordner, &Projekt::neu("Zeit", 120.0)).unwrap()
    }

    #[test]
    fn neues_projekt_beginnt_bei_null_und_merkt_sich_die_zeit() {
        let tmp = tempfile::tempdir().unwrap();
        let s = projekt(&tmp.path().join("p"));
        assert_eq!(s.arbeitszeit(), Arbeitszeit::default());
        assert!(!s.arbeitszeit_datei().exists(), "Lesen legt nichts an");
        s.arbeitszeit_schreiben(Arbeitszeit { geoeffnet_s: 3725, aktiv_s: 610 }).unwrap();
        // wie nach einem Neustart: frisch geöffnet
        let neu = Projektspeicher::oeffnen(&tmp.path().join("p")).unwrap();
        assert_eq!(neu.arbeitszeit(), Arbeitszeit { geoeffnet_s: 3725, aktiv_s: 610 });
        let text = fs::read_to_string(neu.arbeitszeit_datei()).unwrap();
        assert!(text.contains("\"geoeffnet_s\": 3725") && text.contains("\"aktiv_s\": 610"), "lesbar: {text}");
        // kein Rest in tmp/
        assert_eq!(fs::read_dir(neu.tmp()).unwrap().count(), 0);
    }

    #[test]
    fn kaputte_datei_wird_beiseitegelegt_statt_ueberschrieben() {
        let tmp = tempfile::tempdir().unwrap();
        let s = projekt(&tmp.path().join("p"));
        fs::write(s.arbeitszeit_datei(), b"{ \"geoeffnet_s\": \"viel\"").unwrap();
        assert_eq!(s.arbeitszeit(), Arbeitszeit::default());
        let kaputt = s.arbeitszeit_datei().with_extension("json.kaputt");
        assert_eq!(fs::read(&kaputt).unwrap(), b"{ \"geoeffnet_s\": \"viel\"", "der alte Inhalt bleibt erhalten");
        assert!(!s.arbeitszeit_datei().exists());
        s.arbeitszeit_schreiben(Arbeitszeit { geoeffnet_s: 5, aktiv_s: 2 }).unwrap();
        assert_eq!(s.arbeitszeit(), Arbeitszeit { geoeffnet_s: 5, aktiv_s: 2 });
        assert!(kaputt.exists());
    }

    #[test]
    fn unsinnige_werte_werden_bereinigt_und_negative_abgewiesen() {
        let tmp = tempfile::tempdir().unwrap();
        let s = projekt(&tmp.path().join("p"));
        fs::write(s.arbeitszeit_datei(), b"{ \"geoeffnet_s\": 10, \"aktiv_s\": 99 }").unwrap();
        assert_eq!(s.arbeitszeit(), Arbeitszeit { geoeffnet_s: 10, aktiv_s: 10 }, "gearbeitet höchstens geöffnet");
        // fehlende Felder: null
        fs::write(s.arbeitszeit_datei(), b"{ \"geoeffnet_s\": 7 }").unwrap();
        assert_eq!(s.arbeitszeit(), Arbeitszeit { geoeffnet_s: 7, aktiv_s: 0 });
        // negativ oder gebrochen ist keine Sekundenzahl: kaputt
        for unsinn in ["{ \"geoeffnet_s\": -3 }", "{ \"aktiv_s\": 1.5 }", "\"viel\"", ""] {
            let _ = fs::remove_file(s.arbeitszeit_datei().with_extension("json.kaputt"));
            fs::write(s.arbeitszeit_datei(), unsinn).unwrap();
            assert_eq!(s.arbeitszeit(), Arbeitszeit::default(), "{unsinn}");
            assert!(s.arbeitszeit_datei().with_extension("json.kaputt").exists(), "{unsinn}");
        }
    }

    #[test]
    fn geloeschtes_projekt_wird_nicht_wieder_angelegt() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("p");
        let s = projekt(&ordner);
        fs::remove_dir_all(&ordner).unwrap();
        s.arbeitszeit_schreiben(Arbeitszeit { geoeffnet_s: 5, aktiv_s: 2 }).unwrap();
        assert!(!ordner.exists(), "die Uhr legt keinen Projektordner an");
    }

    #[test]
    fn sicherung_nimmt_die_projektzeit_mit() {
        let tmp = tempfile::tempdir().unwrap();
        let s = projekt(&tmp.path().join("p"));
        let ziel = tmp.path().join("platte");
        fs::create_dir_all(&ziel).unwrap();
        crate::sicherung::ziel_einrichten(&ziel).unwrap();
        // ohne Projektzeit: die Sicherung läuft und legt keine an
        assert!(s.sichern(&ziel, false).unwrap().erfolgreich());
        let kopie = Projektspeicher::oeffnen(&ziel.join("p")).unwrap();
        assert!(!kopie.arbeitszeit_datei().exists());
        s.arbeitszeit_schreiben(Arbeitszeit { geoeffnet_s: 7200, aktiv_s: 5400 }).unwrap();
        assert!(s.sichern(&ziel, false).unwrap().erfolgreich());
        assert_eq!(kopie.arbeitszeit(), Arbeitszeit { geoeffnet_s: 7200, aktiv_s: 5400 });
    }

    #[test]
    fn gleicher_stand_schreibt_nicht_neu() {
        let tmp = tempfile::tempdir().unwrap();
        let s = projekt(&tmp.path().join("p"));
        let z = Arbeitszeit { geoeffnet_s: 60, aktiv_s: 30 };
        s.arbeitszeit_schreiben(z).unwrap();
        let vorher = fs::metadata(s.arbeitszeit_datei()).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        s.arbeitszeit_schreiben(z).unwrap();
        assert_eq!(fs::metadata(s.arbeitszeit_datei()).unwrap().modified().unwrap(), vorher);
    }
}
