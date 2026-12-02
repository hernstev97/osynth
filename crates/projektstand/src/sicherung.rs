//! Sicherung auf eine zweite Platte.
//!
//! * **Inkrementell:** Objekte sind unveränderlich und heißen nach ihrem Inhalt – was am
//!   Ziel schon liegt, wird nicht noch einmal kopiert.
//! * **Atomar:** Jede Datei entsteht am Ziel in `tmp/` und wird erst nach `fsync`
//!   umbenannt. Reihenfolge: Objekte → Versionseinträge → `projekt.json` → `varianten.json`.
//!   Die Sicherung zeigt also nie auf etwas, das (noch) nicht da ist.
//! * **Nie löschen:** Am Ziel wird nichts entfernt.
//! * **Nie Kaputtes weitergeben:** Jedes Objekt wird beim Kopieren nachgerechnet.
//! * **Ziel-Marke:** Gesichert wird nur in einen Ordner, der als Sicherungsziel eingerichtet
//!   wurde (Datei `.daw-sicherungsziel`). Ist die Platte nicht eingehängt, fehlt die Marke –
//!   dann wird nicht versehentlich auf die Systemplatte in einen leeren Einhängepunkt
//!   geschrieben, sondern klar gemeldet: „Sicherungsplatte nicht angeschlossen“.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, FixedOffset, Local};
use serde::{Deserialize, Serialize};

use crate::datei;
use crate::fehler::{Ergebnis, Fehler, MitPfad};
use crate::inhalt::Kopie;
use crate::pruefung::Pruefbericht;
use crate::speicher::Projektspeicher;
use crate::text::{anzahl, groesse, zeit};

pub const ZIEL_MARKE: &str = ".daw-sicherungsziel";

/// Richtet einen (vorhandenen) Ordner als Sicherungsziel ein.
pub fn ziel_einrichten(ordner: &Path) -> Ergebnis<()> {
    if !ordner.is_dir() {
        return Err(Fehler::KeinSicherungsziel(ordner.to_path_buf()));
    }
    let text = "Hier legt die DAW Sicherungen von Projekten ab. Diese Datei bitte nicht löschen –\n\
                an ihr erkennt die DAW, dass die Sicherungsplatte angeschlossen ist.\n";
    datei::atomar_schreiben(
        &ordner.join(".tmp-sicherung"),
        &ordner.join(ZIEL_MARKE),
        text.as_bytes(),
    )
    .mit_pfad(ordner)?;
    let _ = fs::remove_dir(ordner.join(".tmp-sicherung"));
    Ok(())
}

pub fn ist_sicherungsziel(ordner: &Path) -> bool {
    ordner.join(ZIEL_MARKE).is_file()
}

/// Wird nach jeder erfolgreichen Sicherung im Projekt vermerkt (nicht mitgesichert).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LetzteSicherung {
    pub ziel: PathBuf,
    pub zeit: DateTime<FixedOffset>,
    pub alles_gesichert: bool,
}

#[derive(Clone, Debug)]
pub struct Sicherungsbericht {
    pub ziel: PathBuf,
    pub neue_objekte: usize,
    pub neue_bytes: u64,
    pub schon_da: usize,
    pub neue_versionseintraege: usize,
    pub probleme: Vec<String>,
    pub pruefung: Pruefbericht,
}

impl Sicherungsbericht {
    pub fn erfolgreich(&self) -> bool {
        self.probleme.is_empty() && self.pruefung.alles_gesichert()
    }
}

impl fmt::Display for Sicherungsbericht {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.erfolgreich() {
            writeln!(f, "Gesichert ✓  →  {}", self.ziel.display())?;
        } else {
            writeln!(f, "Sicherung unvollständig ✗  →  {}", self.ziel.display())?;
        }
        writeln!(
            f,
            "  neu kopiert: {} ({}), schon vorhanden: {}, {}",
            anzahl(self.neue_objekte, "Teil", "Teile"),
            groesse(self.neue_bytes),
            self.schon_da,
            anzahl(
                self.neue_versionseintraege,
                "neuer Versionseintrag",
                "neue Versionseinträge"
            ),
        )?;
        for p in &self.probleme {
            writeln!(f, "  ✗ {p}")?;
        }
        write!(f, "  Prüfung der Sicherung: ")?;
        let text = self.pruefung.to_string();
        let mut zeilen = text.lines();
        if let Some(erste) = zeilen.next() {
            writeln!(f, "{erste}")?;
        }
        for z in zeilen {
            writeln!(f, "  {z}")?;
        }
        Ok(())
    }
}

impl Projektspeicher {
    fn letzte_sicherung_datei(&self) -> PathBuf {
        self.verlauf().join("letzte-sicherung.json")
    }

    pub fn letzte_sicherung(&self) -> Option<LetzteSicherung> {
        serde_json::from_slice(&fs::read(self.letzte_sicherung_datei()).ok()?).ok()
    }

    /// Text für die Statuszeile der DAW.
    pub fn sicherungsstatus(&self) -> String {
        match self.letzte_sicherung() {
            Some(s) if s.alles_gesichert => {
                format!(
                    "Gesichert ✓ (zuletzt {} auf {})",
                    zeit(&s.zeit),
                    s.ziel.display()
                )
            }
            Some(s) => format!("Letzte Sicherung am {} war unvollständig ✗", zeit(&s.zeit)),
            None => "Noch nie auf eine zweite Platte gesichert".into(),
        }
    }

    /// Spiegelt das Projekt nach `<ziel_wurzel>/<Projektordnername>/`.
    /// `gruendlich`: danach die ganze Sicherung nachrechnen (sonst: neu Kopiertes wird beim
    /// Kopieren geprüft, der Rest nur auf Vorhandensein).
    pub fn sichern(&self, ziel_wurzel: &Path, gruendlich: bool) -> Ergebnis<Sicherungsbericht> {
        if !ist_sicherungsziel(ziel_wurzel) {
            return Err(Fehler::KeinSicherungsziel(ziel_wurzel.to_path_buf()));
        }
        let name = self
            .ordner()
            .canonicalize()
            .mit_pfad(self.ordner())?
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_else(|| "projekt".into());
        let ziel_ordner = ziel_wurzel.join(name);
        let ziel = Projektspeicher::struktur_anlegen(&ziel_ordner)?;

        // Momentaufnahme der „Zeiger“ zuerst lesen: alles, worauf sie zeigen, liegt dann
        // garantiert schon im Lager, auch wenn die DAW währenddessen weiter speichert.
        let varianten = fs::read(self.variantendatei()).mit_pfad(self.variantendatei())?;
        let projekt = fs::read(self.projektdatei()).mit_pfad(self.projektdatei())?;

        let mut bericht = Sicherungsbericht {
            ziel: ziel_ordner.clone(),
            neue_objekte: 0,
            neue_bytes: 0,
            schon_da: 0,
            neue_versionseintraege: 0,
            probleme: Vec::new(),
            pruefung: Pruefbericht {
                gruendlich,
                versionen: 0,
                varianten: 0,
                samples: 0,
                sample_bytes: 0,
                zustaende: 0,
                lager_bytes: 0,
                probleme: Vec::new(),
                hinweise: Vec::new(),
            },
        };

        // 1. Objekte
        for inhalt in self.lager().alle()? {
            match self.lager().kopieren_nach(&inhalt, ziel.lager(), false)? {
                Kopie::Neu { bytes } => {
                    bericht.neue_objekte += 1;
                    bericht.neue_bytes += bytes;
                }
                Kopie::SchonDa => bericht.schon_da += 1,
                Kopie::QuelleBeschaedigt => bericht.probleme.push(format!(
                    "Teil {} ist im Projekt beschädigt und wurde nicht gesichert (‚projektstand pruefen‘)",
                    inhalt.kurz()
                )),
            }
        }
        // 2. Versionseinträge (klein; ein nachträglich vergebener Name wird übernommen)
        for n in self.versionsnummern()? {
            let quelle = self.versionsdatei(n);
            let bytes = fs::read(&quelle).mit_pfad(&quelle)?;
            let war_da = ziel.versionsdatei(n).exists();
            if datei::schreiben_falls_anders(&ziel.tmp(), &ziel.versionsdatei(n), &bytes)
                .mit_pfad(ziel.versionsdatei(n))?
                && !war_da
            {
                bericht.neue_versionseintraege += 1;
            }
        }
        // 3. Zeiger zuletzt
        datei::schreiben_falls_anders(&ziel.tmp(), &ziel.projektdatei(), &projekt)
            .mit_pfad(ziel.projektdatei())?;
        datei::schreiben_falls_anders(&ziel.tmp(), &ziel.variantendatei(), &varianten)
            .mit_pfad(ziel.variantendatei())?;
        // Projektzeit (OSY-107): klein, kein Zeiger; fehlt sie in der Quelle, bleibt das Ziel wie es ist
        if let Ok(zeit) = fs::read(self.arbeitszeit_datei()) {
            datei::schreiben_falls_anders(&ziel.tmp(), &ziel.arbeitszeit_datei(), &zeit)
                .mit_pfad(ziel.arbeitszeit_datei())?;
        }

        // 4. Sicherung prüfen
        bericht.pruefung = ziel.pruefen(gruendlich)?;

        let vermerk = LetzteSicherung {
            ziel: ziel_ordner,
            zeit: Local::now().fixed_offset(),
            alles_gesichert: bericht.erfolgreich(),
        };
        let mut bytes = serde_json::to_vec_pretty(&vermerk)?;
        bytes.push(b'\n');
        datei::atomar_schreiben(&self.tmp(), &self.letzte_sicherung_datei(), &bytes)
            .mit_pfad(self.letzte_sicherung_datei())?;
        Ok(bericht)
    }
}

/// Sichert alle Projekte unterhalb von `projekte` (für den Timer).
pub fn alle_sichern(
    projekte: &Path,
    ziel: &Path,
) -> Ergebnis<Vec<(PathBuf, Ergebnis<Sicherungsbericht>)>> {
    if !ist_sicherungsziel(ziel) {
        return Err(Fehler::KeinSicherungsziel(ziel.to_path_buf()));
    }
    let mut ergebnisse = Vec::new();
    let mut ordner: Vec<PathBuf> = fs::read_dir(projekte)
        .mit_pfad(projekte)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join("verlauf").join("varianten.json").is_file())
        .collect();
    ordner.sort();
    for p in ordner {
        let r = Projektspeicher::oeffnen(&p).and_then(|s| s.sichern(ziel, false));
        ergebnisse.push((p, r));
    }
    Ok(ergebnisse)
}
