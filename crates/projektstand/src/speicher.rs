//! Der Projektspeicher: Versionen, Varianten, Wiederherstellen.
//!
//! Reihenfolge beim Speichern (jeder Schritt einzeln absturzsicher):
//! 1. Samples und Plugin-Zustände liegen schon im Objektlager (beim Übernehmen abgelegt).
//! 2. Der Projektstand selbst wird als Objekt abgelegt.
//! 3. Der Versionseintrag `versionen/000007.json` wird geschrieben.
//! 4. `projekt.json` (aktueller Stand) wird ersetzt.
//! 5. `varianten.json` zeigt auf die neue Version – **erst jetzt gilt sie**.
//!
//! Stürzt es zwischen 3 und 5 ab, bleibt ein „unfertiger“ Versionseintrag übrig, auf den
//! nichts zeigt. Er stört nicht; die Prüfung meldet ihn als Hinweis.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, FixedOffset, Local};
use serde::{Deserialize, Serialize};

use osynth_modell::{Projekt, SampleVerweis};

use crate::datei;
use crate::fehler::{Ergebnis, Fehler, MitPfad};
use crate::format::projekt_lesen;
use crate::inhalt::{Inhalt, Objektlager};
use crate::sperre;
use crate::text;
use crate::vergleich::{Aenderung, vergleiche};

/// Name der ersten Variante.
pub const ORIGINAL: &str = "Original";

const LIESMICH: &str = "\
Dieser Ordner ist das Gedächtnis des Projekts.

Hier liegen alle Versionen, alle Samples und alle Plugin-Zustände – auch von alten
Versionen. Bitte nichts von Hand ändern oder löschen. Zum Sichern auf eine andere
Platte einfach den ganzen Projektordner kopieren (oder ‚projektstand sichern‘ benutzen).

  objekte/     Samples, Plugin-Zustände, alte Projektstände (Name = Prüfsumme)
  versionen/   ein kleiner Eintrag pro Version (lesbar)
  varianten.json  welche Varianten es gibt
  arbeitszeit.json  wie lange das Projekt offen war und wie lange daran gearbeitet wurde
";

/// Ein gespeicherter Stand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub nummer: u32,
    pub zeit: DateTime<FixedOffset>,
    pub variante: String,
    pub vorgaenger: Option<u32>,
    /// Name für wichtige Stände, z. B. „Mixdown 1“
    pub name: Option<String>,
    /// Automatischer Hinweis, z. B. „Wiederhergestellt aus Version 3“
    pub notiz: Option<String>,
    /// Prüfsumme des Projektstands (Objekt im Lager)
    pub projekt: Inhalt,
}

impl Version {
    /// Einzeilige Beschreibung für Zeitleisten.
    pub fn zeile(&self) -> String {
        let mut s = format!("Version {:<3} {}", self.nummer, text::zeit(&self.zeit));
        if let Some(n) = &self.name {
            s.push_str(&format!("  ★ „{n}“"));
        }
        if let Some(n) = &self.notiz {
            s.push_str(&format!("  ({n})"));
        }
        s
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Variante {
    pub name: String,
    /// Neueste Version dieser Variante (None, solange noch nie gespeichert wurde)
    pub spitze: Option<u32>,
    pub abgezweigt_von: Option<u32>,
    pub angelegt: DateTime<FixedOffset>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Variantenliste {
    pub aktiv: String,
    pub varianten: Vec<Variante>,
}

impl Variantenliste {
    fn aktive(&self) -> Ergebnis<&Variante> {
        self.varianten
            .iter()
            .find(|v| v.name == self.aktiv)
            .ok_or_else(|| Fehler::Beschaedigt(format!("aktive Variante „{}“ fehlt in varianten.json", self.aktiv)))
    }

    fn aktive_mut(&mut self) -> Ergebnis<&mut Variante> {
        let aktiv = self.aktiv.clone();
        self.varianten
            .iter_mut()
            .find(|v| v.name == aktiv)
            .ok_or_else(|| Fehler::Beschaedigt(format!("aktive Variante „{aktiv}“ fehlt in varianten.json")))
    }
}

/// Was beim Speichern passiert ist.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Speicherergebnis {
    NeueVersion(u32),
    /// Nichts geändert – keine leere Version angelegt.
    Unveraendert(Option<u32>),
    /// Nichts geändert, aber die bestehende Version hat jetzt einen Namen bekommen.
    Benannt(u32),
}

impl Speicherergebnis {
    pub fn text(&self) -> String {
        match self {
            Speicherergebnis::NeueVersion(n) => format!("Gespeichert als Version {n}"),
            Speicherergebnis::Unveraendert(Some(n)) => {
                format!("Keine Änderungen seit Version {n} – keine neue Version angelegt")
            }
            Speicherergebnis::Unveraendert(None) => "Keine Änderungen".into(),
            Speicherergebnis::Benannt(n) => {
                format!("Keine Änderungen – Version {n} hat jetzt einen Namen")
            }
        }
    }

    pub fn version(&self) -> Option<u32> {
        match self {
            Speicherergebnis::NeueVersion(n) | Speicherergebnis::Benannt(n) => Some(*n),
            Speicherergebnis::Unveraendert(n) => *n,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Projektspeicher {
    ordner: PathBuf,
    lager: Objektlager,
    /// geteilt zwischen Klonen: ein Prozess, eine Sperre
    sperre: sperre::Geteilt,
    /// Zuletzt von diesem Prozess im aktuellen JSON-Format geschriebener Projektstand-Hash.
    zuletzt_geschrieben: Arc<Mutex<Option<Inhalt>>>,
}

fn jetzt() -> DateTime<FixedOffset> {
    Local::now().fixed_offset()
}

fn json_bytes<T: Serialize>(wert: &T) -> Vec<u8> {
    let mut v = serde_json::to_vec_pretty(wert).expect("serialisierbar");
    v.push(b'\n');
    v
}

impl Projektspeicher {
    // ---------- Pfade ----------

    pub fn ordner(&self) -> &Path {
        &self.ordner
    }
    pub(crate) fn verlauf(&self) -> PathBuf {
        self.ordner.join("verlauf")
    }
    pub(crate) fn tmp(&self) -> PathBuf {
        self.verlauf().join("tmp")
    }
    pub(crate) fn versionen_ordner(&self) -> PathBuf {
        self.verlauf().join("versionen")
    }
    pub(crate) fn versionsdatei(&self, nummer: u32) -> PathBuf {
        self.versionen_ordner().join(format!("{nummer:06}.json"))
    }
    pub(crate) fn variantendatei(&self) -> PathBuf {
        self.verlauf().join("varianten.json")
    }
    pub fn projektdatei(&self) -> PathBuf {
        self.ordner.join("projekt.json")
    }
    pub fn lager(&self) -> &Objektlager {
        &self.lager
    }

    fn mit_ordner(ordner: &Path) -> Self {
        Projektspeicher {
            ordner: ordner.to_path_buf(),
            lager: Objektlager::neu(&ordner.join("verlauf")),
            sperre: Default::default(),
            zuletzt_geschrieben: Arc::new(Mutex::new(None)),
        }
    }

    pub(crate) fn sperrzustand(&self) -> &sperre::Geteilt {
        &self.sperre
    }

    /// Prüft, dass keine internen Einträge *innerhalb* des Projektordners Symlinks sind.
    /// Elternordner oberhalb von `self.ordner` (oder ein Symlink auf den Projektordner selbst)
    /// werden bewusst nicht beanstandet.
    pub(crate) fn keine_symlinks_im_speicher(&self) -> Ergebnis<()> {
        let pfade = [
            self.verlauf(),
            self.tmp(),
            self.verlauf().join("objekte"),
            self.versionen_ordner(),
            self.verlauf().join("sperre"),
            self.arbeitszeit_datei(),
            self.variantendatei(),
            self.verlauf().join("LIESMICH.txt"),
            self.verlauf().join("letzte-sicherung.json"),
            self.projektdatei(),
        ];
        for pfad in pfade {
            match fs::symlink_metadata(&pfad) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    return Err(Fehler::Datei {
                        pfad,
                        quelle: std::io::Error::new(
                            std::io::ErrorKind::InvalidInput,
                            "Symlink im Projektordner ist nicht erlaubt",
                        ),
                    });
                }
                Ok(_) => {}
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                    ) => {}
                Err(e) => return Err(Fehler::Datei { pfad, quelle: e }),
            }
        }
        for unterordner in [self.verlauf().join("objekte"), self.versionen_ordner()] {
            let Ok(eintraege) = fs::read_dir(&unterordner) else {
                continue;
            };
            for eintrag in eintraege {
                let eintrag = eintrag.mit_pfad(&unterordner)?;
                if eintrag.file_type().mit_pfad(eintrag.path())?.is_symlink() {
                    return Err(Fehler::Datei {
                        pfad: eintrag.path(),
                        quelle: std::io::Error::new(
                            std::io::ErrorKind::InvalidInput,
                            "Symlink im Projektordner ist nicht erlaubt",
                        ),
                    });
                }
            }
        }
        Ok(())
    }

    /// Ordnerstruktur anlegen (auch für Sicherungsziele).
    pub(crate) fn struktur_anlegen(ordner: &Path) -> Ergebnis<Self> {
        let s = Self::mit_ordner(ordner);
        s.keine_symlinks_im_speicher()?;
        for o in [s.verlauf().join("objekte"), s.versionen_ordner(), s.tmp()] {
            datei::ordner_anlegen(&o).mit_pfad(&o)?;
        }
        datei::schreiben_falls_anders(
            &s.tmp(),
            &s.verlauf().join("LIESMICH.txt"),
            LIESMICH.as_bytes(),
        )
        .mit_pfad(s.verlauf())?;
        Ok(s)
    }

    // ---------- Anlegen / Öffnen ----------

    /// Neues Projekt in einem neuen (oder leeren) Ordner. Noch keine Version –
    /// die erste entsteht beim ersten Speichern.
    pub fn anlegen(ordner: &Path, projekt: &Projekt) -> Ergebnis<Self> {
        if ordner.exists() && fs::read_dir(ordner).mit_pfad(ordner)?.next().is_some() {
            return Err(Fehler::OrdnerBelegt(ordner.to_path_buf()));
        }
        // Projekt zuerst validieren (z. B. NaN/Inf), bevor auf der Platte ein halbfertiger
        // Ordner zurückbleibt.
        let json = projekt.als_json_geprueft().map_err(Fehler::Beschaedigt)?;
        let s = Self::struktur_anlegen(ordner)?;
        let liste = Variantenliste {
            aktiv: ORIGINAL.into(),
            varianten: vec![Variante {
                name: ORIGINAL.into(),
                spitze: None,
                abgezweigt_von: None,
                angelegt: jetzt(),
            }],
        };
        s.varianten_schreiben(&liste)?;
        datei::atomar_schreiben(&s.tmp(), &s.projektdatei(), json.as_bytes()).mit_pfad(s.projektdatei())?;
        Ok(s)
    }

    pub fn oeffnen(ordner: &Path) -> Ergebnis<Self> {
        let s = Self::mit_ordner(ordner);
        s.keine_symlinks_im_speicher()?;
        if !s.variantendatei().is_file() {
            return Err(Fehler::KeinProjekt(ordner.to_path_buf()));
        }
        Ok(s)
    }

    // ---------- Samples & Plugin-Zustände ----------

    /// Übernimmt ein Sample ins Projekt (Kopie, nach Inhalt abgelegt).
    /// Die Originaldatei wird danach nicht mehr gebraucht.
    pub fn sample_uebernehmen(&self, datei: &Path) -> Ergebnis<SampleVerweis> {
        Ok(self.sample_uebernehmen_mit_info(datei)?.0)
    }

    /// Wie `sample_uebernehmen`, meldet zusätzlich, ob der Inhalt neu war
    /// (`false` = gleiche Datei lag schon im Projekt, kein zusätzlicher Platz).
    pub fn sample_uebernehmen_mit_info(&self, datei: &Path) -> Ergebnis<(SampleVerweis, bool)> {
        let (inhalt, bytes, neu) = self.lager.ablegen_datei(datei)?;
        let name = datei
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "sample".into());
        Ok((
            SampleVerweis {
                datei: name,
                inhalt,
                bytes,
            },
            neu,
        ))
    }

    /// Wo die DAW das Sample zum Abspielen findet.
    pub fn sample_pfad(&self, sample: &SampleVerweis) -> PathBuf {
        self.lager.pfad(&sample.inhalt)
    }

    /// Legt einen Plugin-Zustand (opake Bytes vom Plugin) ab.
    pub fn zustand_ablegen(&self, bytes: &[u8]) -> Ergebnis<Inhalt> {
        Ok(self.lager.ablegen_bytes(bytes)?.0)
    }

    pub fn zustand_laden(&self, inhalt: &Inhalt) -> Ergebnis<Vec<u8>> {
        self.lager.lesen(inhalt)
    }

    // ---------- Lesen ----------

    pub(crate) fn varianten_laden(&self) -> Ergebnis<Variantenliste> {
        let p = self.variantendatei();
        Ok(serde_json::from_slice(&fs::read(&p).mit_pfad(&p)?)?)
    }

    fn varianten_schreiben(&self, liste: &Variantenliste) -> Ergebnis<()> {
        datei::atomar_schreiben(&self.tmp(), &self.variantendatei(), &json_bytes(liste))
            .mit_pfad(self.variantendatei())
    }

    pub fn varianten(&self) -> Ergebnis<Vec<Variante>> {
        Ok(self.varianten_laden()?.varianten)
    }

    pub fn aktive_variante(&self) -> Ergebnis<Variante> {
        Ok(self.varianten_laden()?.aktive()?.clone())
    }

    pub fn version(&self, nummer: u32) -> Ergebnis<Version> {
        let p = self.versionsdatei(nummer);
        let bytes = fs::read(&p).map_err(|_| Fehler::VersionFehlt(nummer))?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    /// Projektstand einer Version (Prüfsumme wird beim Lesen kontrolliert).
    pub fn version_laden(&self, nummer: u32) -> Ergebnis<Projekt> {
        let v = self.version(nummer)?;
        self.projekt_laden(&v.projekt)
    }

    pub fn projekt_laden(&self, inhalt: &Inhalt) -> Ergebnis<Projekt> {
        let bytes = self.lager.lesen(inhalt)?;
        projekt_lesen(&bytes)
    }

    /// Nummern aller vorhandenen Versionseinträge (aufsteigend).
    pub(crate) fn versionsnummern(&self) -> Ergebnis<Vec<u32>> {
        let ordner = self.versionen_ordner();
        let mut v = Vec::new();
        for e in fs::read_dir(&ordner).mit_pfad(&ordner)? {
            let name = e
                .mit_pfad(&ordner)?
                .file_name()
                .to_string_lossy()
                .to_string();
            if let Some(n) = name.strip_suffix(".json").and_then(|n| n.parse().ok()) {
                v.push(n);
            }
        }
        v.sort_unstable();
        v.dedup();
        Ok(v)
    }

    /// Alle Versionen aller Varianten, aufsteigend.
    pub fn alle_versionen(&self) -> Ergebnis<Vec<Version>> {
        self.versionsnummern()?
            .into_iter()
            .map(|n| self.version(n))
            .collect()
    }

    /// Zeitleiste einer Variante, neueste zuerst. Enthält auch die Versionen vor der
    /// Abzweigung (die Vorgeschichte der Variante).
    pub fn zeitleiste(&self, variante: &str) -> Ergebnis<Vec<Version>> {
        let liste = self.varianten_laden()?;
        let v = liste
            .varianten
            .iter()
            .find(|v| v.name == variante)
            .ok_or_else(|| Fehler::VarianteFehlt(variante.into()))?;
        let mut ergebnis = Vec::new();
        let mut gesehen = std::collections::HashSet::new();
        let mut naechste = v.spitze;
        while let Some(n) = naechste {
            if !gesehen.insert(n) {
                return Err(Fehler::Beschaedigt(format!("Zyklus in Versionskette ab Version {n}")));
            }
            let version = self.version(n)?;
            naechste = version.vorgaenger;
            ergebnis.push(version);
        }
        Ok(ergebnis)
    }

    /// Der aktuelle Stand (`projekt.json`), ältere Formate angehoben.
    pub fn arbeitsstand(&self) -> Ergebnis<Projekt> {
        Ok(self.arbeitsstand_mit_inhalt()?.0)
    }

    /// Wie [`arbeitsstand`](Self::arbeitsstand), liefert aber zusätzlich die BLAKE3-Prüfsumme
    /// der gelesenen Rohbytes von `projekt.json` (spart erneutes Lesen/Parsen beim Öffnen).
    pub fn arbeitsstand_mit_inhalt(&self) -> Ergebnis<(Projekt, Inhalt)> {
        let p = self.projektdatei();
        let bytes = fs::read(&p).mit_pfad(&p)?;
        let inhalt = Inhalt::von_bytes(&bytes);
        let projekt = projekt_lesen(&bytes)?;
        Ok((projekt, inhalt))
    }

    /// Schreibt bereits geprüfte JSON-Bytes atomar nach `projekt.json` (Aufrufer hält Schreibrecht).
    fn arbeitsstand_schreiben_bytes(&self, bytes: &[u8]) -> Ergebnis<()> {
        datei::schreiben_falls_anders(&self.tmp(), &self.projektdatei(), bytes)
            .mit_pfad(self.projektdatei())?;
        Ok(())
    }

    /// Schreibt den aktuellen Stand (`projekt.json`), **ohne** eine Version anzulegen –
    /// z. B. für ein automatisches Zwischenspeichern der DAW.
    pub fn arbeitsstand_schreiben(&self, projekt: &Projekt) -> Ergebnis<()> {
        let _recht = self.schreibrecht()?;
        let json = projekt.als_json_geprueft().map_err(Fehler::Beschaedigt)?;
        self.arbeitsstand_schreiben_bytes(json.as_bytes())
    }

    /// Neueste Version der aktiven Variante.
    pub fn letzte_version(&self) -> Ergebnis<Option<Version>> {
        match self.varianten_laden()?.aktive()?.spitze {
            Some(n) => Ok(Some(self.version(n)?)),
            None => Ok(None),
        }
    }

    /// Was hat sich im aktuellen Stand seit der letzten Version geändert?
    pub fn ungesicherte_aenderungen(&self) -> Ergebnis<Vec<Aenderung>> {
        let jetzt = self.arbeitsstand()?;
        match self.letzte_version()? {
            Some(v) => Ok(vergleiche(&self.projekt_laden(&v.projekt)?, &jetzt)),
            None => Ok(vergleiche(&Projekt::neu(&jetzt.titel, jetzt.tempo), &jetzt)),
        }
    }

    /// Vergleich zweier Versionen in Klartext.
    pub fn vergleichen(&self, alt: u32, neu: u32) -> Ergebnis<Vec<Aenderung>> {
        Ok(vergleiche(
            &self.version_laden(alt)?,
            &self.version_laden(neu)?,
        ))
    }

    /// In welchen Versionen gibt es eine Spur dieses Namens? (Groß-/Kleinschreibung egal)
    pub fn spur_suchen(&self, name: &str) -> Ergebnis<Vec<Version>> {
        let gesucht = name.to_lowercase();
        let mut treffer = Vec::new();
        for v in self.alle_versionen()? {
            let p = self.projekt_laden(&v.projekt)?;
            if p.spuren.iter().any(|s| s.name.to_lowercase() == gesucht) {
                treffer.push(v);
            }
        }
        Ok(treffer)
    }

    // ---------- Schreiben ----------

    /// Stellt sicher, dass alles, worauf das Projekt verweist, im Projekt liegt.
    fn verweise_pruefen(&self, projekt: &Projekt) -> Ergebnis<()> {
        for (_, s) in projekt.samples() {
            if !self.lager.hat(&s.inhalt) {
                return Err(Fehler::SampleNichtAbgelegt(s.datei.clone()));
            }
        }
        for (kanal, plugin, z) in projekt.zustaende() {
            if !self.lager.hat(z) {
                return Err(Fehler::ZustandNichtAbgelegt(format!(
                    "{} auf {}",
                    plugin.name, kanal
                )));
            }
        }
        Ok(())
    }

    /// **Speichern.** Legt eine neue Version an – aber nur, wenn sich etwas geändert hat.
    /// Mit `name` bekommt die Version einen Namen („Mixdown 1“); hat sich nichts geändert,
    /// bekommt die letzte Version diesen Namen (falls sie noch keinen hat).
    pub fn speichern(&self, projekt: &Projekt, name: Option<&str>) -> Ergebnis<Speicherergebnis> {
        self.speichern_mit_notiz(projekt, name, None)
    }

    /// Wie [`speichern`](Self::speichern), mit einer automatischen Notiz an der neuen
    /// Version („automatisch gesichert …“).
    pub fn speichern_mit_notiz(
        &self,
        projekt: &Projekt,
        name: Option<&str>,
        notiz: Option<String>,
    ) -> Ergebnis<Speicherergebnis> {
        Ok(self.speichern_mit_basis(projekt, None, name, notiz)?.0)
    }

    /// Wie [`speichern_mit_notiz`](Self::speichern_mit_notiz), nutzt aber optional eine bereits
    /// im Speicher vorliegende Vergleichsbasis `(inhalt, projekt)` für die aktuelle Spitze und
    /// gibt den betroffenen [`Version`]-Eintrag mit zurück.
    pub fn speichern_mit_basis(
        &self,
        projekt: &Projekt,
        basis: Option<(&Inhalt, &Projekt)>,
        name: Option<&str>,
        notiz: Option<String>,
    ) -> Ergebnis<(Speicherergebnis, Option<Version>)> {
        let _recht = self.schreibrecht()?;
        self.verweise_pruefen(projekt)?;
        let json = projekt.als_json_geprueft().map_err(Fehler::Beschaedigt)?;
        let bytes = json.as_bytes();
        let inhalt = Inhalt::von_bytes(bytes);
        let mut liste = self.varianten_laden()?;
        let name = name.map(str::trim).filter(|n| !n.is_empty());

        if let Some(spitze) = liste.aktive()?.spitze {
            let mut letzte = self.version(spitze)?;
            // Gleich ist auch ein älteres Format mit demselben Inhalt (nach dem Anheben).
            let gleich = if letzte.projekt == inhalt {
                true
            } else if let Some((basis_inhalt, basis_projekt)) = basis
                && *basis_inhalt == letzte.projekt
            {
                // Spitze liegt bereits dekodiert vor: kein Lesen/Parsen von Platte nötig.
                *basis_projekt == *projekt
            } else if self
                .zuletzt_geschrieben
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_ref()
                == Some(&letzte.projekt)
            {
                // Vorgänger wurde im selben Prozess mit demselben deterministischen Serialisierer
                // geschrieben; abweichender BLAKE3-Hash bedeutet geänderter Stand.
                false
            } else {
                self.projekt_laden(&letzte.projekt).is_ok_and(|p| p == *projekt)
            };
            if gleich {
                self.arbeitsstand_schreiben_bytes(bytes)?;
                if let (Some(n), None) = (name, &letzte.name) {
                    letzte.name = Some(n.to_string());
                    datei::atomar_schreiben(
                        &self.tmp(),
                        &self.versionsdatei(spitze),
                        &json_bytes(&letzte),
                    )
                    .mit_pfad(self.versionsdatei(spitze))?;
                    return Ok((Speicherergebnis::Benannt(spitze), Some(letzte)));
                }
                return Ok((Speicherergebnis::Unveraendert(Some(spitze)), Some(letzte)));
            }
        }

        // 2. Projektstand als Objekt (mit bereits berechneter Prüfsumme)
        self.lager.ablegen_bytes_mit_inhalt(bytes, &inhalt)?;
        // 3. Versionseintrag
        let nummer = match self.versionsnummern()?.last().copied() {
            None => 1,
            Some(n) => n.checked_add(1).ok_or_else(|| Fehler::Beschaedigt("Maximale Versionsnummer erreicht".into()))?,
        };
        let version = Version {
            nummer,
            zeit: jetzt(),
            variante: liste.aktiv.clone(),
            vorgaenger: liste.aktive()?.spitze,
            name: name.map(String::from),
            notiz,
            projekt: inhalt.clone(),
        };
        datei::atomar_schreiben(
            &self.tmp(),
            &self.versionsdatei(nummer),
            &json_bytes(&version),
        )
        .mit_pfad(self.versionsdatei(nummer))?;
        // 4. aktueller Stand (direkt aus den bereits geprüften JSON-Bytes)
        self.arbeitsstand_schreiben_bytes(bytes)?;
        // 5. ab jetzt gilt die Version
        liste.aktive_mut()?.spitze = Some(nummer);
        self.varianten_schreiben(&liste)?;
        *self.zuletzt_geschrieben.lock().unwrap_or_else(|e| e.into_inner()) = Some(inhalt);
        Ok((Speicherergebnis::NeueVersion(nummer), Some(version)))
    }

    /// Falls `projekt.json` Änderungen enthält, die noch in keiner Version stecken
    /// (z. B. von Hand bearbeitet), werden sie vorher automatisch gesichert.
    fn offenes_sichern(&self, anlass: &str) -> Ergebnis<Option<u32>> {
        let Ok((stand, stand_inhalt)) = self.arbeitsstand_mit_inhalt() else {
            return Ok(None);
        };
        let liste = self.varianten_laden()?;
        let offen = match liste.aktive()?.spitze {
            Some(n) => {
                let v = self.version(n)?;
                v.projekt != stand_inhalt
                    && v.projekt != Inhalt::von_bytes(stand.als_json().as_bytes())
            }
            None => stand != Projekt::neu(&stand.titel, stand.tempo),
        };
        if !offen {
            return Ok(None);
        }
        match self.speichern_mit_notiz(
            &stand,
            None,
            Some(format!("automatisch gesichert vor: {anlass}")),
        )? {
            Speicherergebnis::NeueVersion(n) => Ok(Some(n)),
            _ => Ok(None),
        }
    }

    /// **Wiederherstellen.** Der Stand von Version `nummer` wird zur neuesten Version der
    /// aktiven Variante. Alles dazwischen bleibt erhalten.
    pub fn wiederherstellen(&self, nummer: u32) -> Ergebnis<Speicherergebnis> {
        let _recht = self.schreibrecht()?;
        let alt = self.version_laden(nummer)?;
        self.offenes_sichern(&format!("Wiederherstellen von Version {nummer}"))?;
        self.speichern_mit_notiz(
            &alt,
            None,
            Some(format!("wiederhergestellt aus Version {nummer}")),
        )
    }

    /// **Spur zurückholen.** Holt eine einzelne Spur (mit Clips, Plugins, Einstellungen)
    /// aus einer alten Version in den aktuellen Stand und speichert das als neue Version.
    /// Gibt es die Spur noch, wird sie durch den alten Stand ersetzt.
    pub fn spur_zurueckholen(&self, nummer: u32, spurname: &str) -> Ergebnis<Speicherergebnis> {
        let _recht = self.schreibrecht()?;
        let alt = self.version_laden(nummer)?;
        let (index, spur) = alt
            .spuren
            .iter()
            .enumerate()
            .find(|(_, s)| s.name == spurname)
            .map(|(i, s)| (i, s.clone()))
            .ok_or_else(|| Fehler::SpurFehlt {
                version: nummer,
                spur: spurname.into(),
            })?;
        self.offenes_sichern(&format!("Zurückholen der Spur ‚{spurname}‘"))?;
        let mut jetzt = self.arbeitsstand()?;
        match jetzt.spuren.iter().position(|s| s.id == spur.id) {
            Some(i) => jetzt.spuren[i] = spur,
            None => jetzt.spuren.insert(index.min(jetzt.spuren.len()), spur),
        }
        self.speichern_mit_notiz(
            &jetzt,
            None,
            Some(format!(
                "Spur ‚{spurname}‘ aus Version {nummer} zurückgeholt"
            )),
        )
    }

    /// **Neue Variante** ab Version `von` (Standard: neueste Version der aktiven Variante).
    /// Die neue Variante wird gleich aktiv.
    pub fn variante_anlegen(&self, name: &str, von: Option<u32>) -> Ergebnis<Projekt> {
        let _recht = self.schreibrecht()?;
        let name = name.trim();
        if name.is_empty() || name.contains(['/', '\n']) {
            return Err(Fehler::VariantenameUngueltig(name.into()));
        }
        if self
            .varianten_laden()?
            .varianten
            .iter()
            .any(|v| v.name == name)
        {
            return Err(Fehler::VarianteExistiert(name.into()));
        }
        self.offenes_sichern(&format!("Anlegen der Variante „{name}“"))?;
        let mut liste = self.varianten_laden()?;
        let von = match von {
            Some(n) => n,
            None => liste.aktive()?.spitze.ok_or(Fehler::NochKeineVersion)?,
        };
        let projekt = self.version_laden(von)?;
        liste.varianten.push(Variante {
            name: name.into(),
            spitze: Some(von),
            abgezweigt_von: Some(von),
            angelegt: jetzt(),
        });
        liste.aktiv = name.into();
        self.arbeitsstand_schreiben(&projekt)?;
        self.varianten_schreiben(&liste)?;
        Ok(projekt)
    }

    /// **Zur Variante wechseln.** Der aktuelle Stand wird zum neuesten Stand dieser Variante.
    pub fn variante_wechseln(&self, name: &str) -> Ergebnis<Projekt> {
        let _recht = self.schreibrecht()?;
        let mut liste = self.varianten_laden()?;
        let ziel = liste
            .varianten
            .iter()
            .find(|v| v.name == name)
            .cloned()
            .ok_or_else(|| Fehler::VarianteFehlt(name.into()))?;
        if liste.aktiv != name {
            self.offenes_sichern(&format!("Wechsel zur Variante „{name}“"))?;
            liste = self.varianten_laden()?;
        }
        let projekt = match ziel.spitze {
            Some(n) => self.version_laden(n)?,
            None => self.arbeitsstand()?,
        };
        liste.aktiv = name.into();
        self.arbeitsstand_schreiben(&projekt)?;
        self.varianten_schreiben(&liste)?;
        Ok(projekt)
    }
}
