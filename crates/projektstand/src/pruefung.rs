//! „Ist alles gesichert?“ – Prüfung und Reparatur.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

use crate::fehler::Ergebnis;
use crate::inhalt::{Inhalt, Kopie, Objektzustand};
use crate::speicher::Projektspeicher;
use crate::text::{anzahl, groesse, nummernliste};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Objektart {
    Projektstand,
    Sample,
    PluginZustand,
}

/// Wer braucht ein Objekt?
#[derive(Clone, Debug, Default)]
struct Bedarf {
    art: Option<Objektart>,
    anzeige: String,
    versionen: BTreeSet<u32>,
    aktueller_stand: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    Fehlt {
        art: Objektart,
        anzeige: String,
        inhalt: Inhalt,
        versionen: Vec<u32>,
        aktueller_stand: bool,
    },
    Beschaedigt {
        art: Objektart,
        anzeige: String,
        inhalt: Inhalt,
        versionen: Vec<u32>,
        aktueller_stand: bool,
    },
    VersionUnlesbar {
        nummer: u32,
        grund: String,
    },
    VariantenUnlesbar(String),
    VarianteOhneVersion {
        variante: String,
        nummer: u32,
    },
    ArbeitsstandUnlesbar(String),
}

fn betrifft(versionen: &[u32], aktuell: bool) -> String {
    let mut teile = Vec::new();
    if !versionen.is_empty() {
        let wort = if versionen.len() == 1 {
            "Version"
        } else {
            "Versionen"
        };
        teile.push(format!(
            "{wort} {}",
            nummernliste(versionen.iter().copied())
        ));
    }
    if aktuell {
        teile.push("den aktuellen Stand".into());
    }
    format!("betrifft {}", teile.join(" und "))
}

fn art_wort(art: Objektart, anzeige: &str) -> String {
    match art {
        Objektart::Sample => format!("Sample ‚{anzeige}‘"),
        Objektart::PluginZustand => format!("Plugin-Zustand von {anzeige}"),
        Objektart::Projektstand => format!("Projektstand von {anzeige}"),
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::Fehlt {
                art,
                anzeige,
                versionen,
                aktueller_stand,
                ..
            } => write!(
                f,
                "{} fehlt – {}",
                art_wort(*art, anzeige),
                betrifft(versionen, *aktueller_stand)
            ),
            Problem::Beschaedigt {
                art,
                anzeige,
                versionen,
                aktueller_stand,
                ..
            } => write!(
                f,
                "{} ist beschädigt – {}",
                art_wort(*art, anzeige),
                betrifft(versionen, *aktueller_stand)
            ),
            Problem::VersionUnlesbar { nummer, grund } => {
                write!(f, "Eintrag von Version {nummer} ist unlesbar ({grund})")
            }
            Problem::VariantenUnlesbar(g) => {
                write!(f, "Die Liste der Varianten ist unlesbar ({g})")
            }
            Problem::VarianteOhneVersion { variante, nummer } => {
                write!(
                    f,
                    "Variante „{variante}“ zeigt auf Version {nummer}, die es nicht gibt"
                )
            }
            Problem::ArbeitsstandUnlesbar(g) => write!(f, "projekt.json ist unlesbar ({g})"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Pruefbericht {
    pub gruendlich: bool,
    pub versionen: usize,
    pub varianten: usize,
    pub samples: usize,
    pub sample_bytes: u64,
    pub zustaende: usize,
    pub lager_bytes: u64,
    pub probleme: Vec<Problem>,
    pub hinweise: Vec<String>,
}

impl Pruefbericht {
    pub fn alles_gesichert(&self) -> bool {
        self.probleme.is_empty()
    }

    /// Betroffene Objekte (fehlend oder beschädigt) – für die Reparatur.
    pub fn kaputte_objekte(&self) -> Vec<Inhalt> {
        self.probleme
            .iter()
            .filter_map(|p| match p {
                Problem::Fehlt { inhalt, .. } | Problem::Beschaedigt { inhalt, .. } => {
                    Some(inhalt.clone())
                }
                _ => None,
            })
            .collect()
    }
}

impl fmt::Display for Pruefbericht {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.alles_gesichert() {
            writeln!(f, "Alles gesichert ✓")?;
        } else {
            writeln!(
                f,
                "Achtung: {} ✗",
                anzahl(self.probleme.len(), "Problem gefunden", "Probleme gefunden")
            )?;
            for p in &self.probleme {
                writeln!(f, "  ✗ {p}")?;
            }
        }
        writeln!(
            f,
            "  {} in {}",
            anzahl(self.versionen, "Version", "Versionen"),
            anzahl(self.varianten, "Variante", "Varianten")
        )?;
        let zustand = if self.alles_gesichert() {
            if self.gruendlich {
                " – alle vorhanden und unbeschädigt"
            } else {
                " – alle vorhanden"
            }
        } else {
            ""
        };
        writeln!(
            f,
            "  {} ({}) und {}{zustand}",
            anzahl(self.samples, "Sample", "Samples"),
            groesse(self.sample_bytes),
            anzahl(self.zustaende, "Plugin-Zustand", "Plugin-Zustände"),
        )?;
        writeln!(
            f,
            "  Belegter Platz insgesamt: {}",
            groesse(self.lager_bytes)
        )?;
        if !self.gruendlich {
            writeln!(f, "  (Schnellprüfung: Inhalte nicht nachgerechnet)")?;
        }
        for h in &self.hinweise {
            writeln!(f, "  Hinweis: {h}")?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default)]
pub struct Reparaturbericht {
    pub repariert: Vec<String>,
    pub nicht_reparierbar: Vec<String>,
}

impl fmt::Display for Reparaturbericht {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.repariert.is_empty() && self.nicht_reparierbar.is_empty() {
            return writeln!(f, "Nichts zu reparieren ✓");
        }
        for r in &self.repariert {
            writeln!(f, "  ✓ {r} aus der Sicherung zurückgeholt")?;
        }
        for r in &self.nicht_reparierbar {
            writeln!(f, "  ✗ {r} – auch in der Sicherung nicht heil vorhanden")?;
        }
        Ok(())
    }
}

impl Projektspeicher {
    /// **Ist alles gesichert?** Prüft alle Versionen aller Varianten: Ist jeder
    /// Projektstand, jedes Sample und jeder Plugin-Zustand vorhanden – und bei
    /// `gruendlich` auch unbeschädigt (Prüfsumme nachgerechnet)?
    pub fn pruefen(&self, gruendlich: bool) -> Ergebnis<Pruefbericht> {
        let mut probleme = Vec::new();
        let mut hinweise = Vec::new();
        let mut bedarf: BTreeMap<Inhalt, Bedarf> = BTreeMap::new();
        let mut zustand_cache: HashMap<Inhalt, Objektzustand> = HashMap::new();
        let pruefe = |i: &Inhalt, cache: &mut HashMap<Inhalt, Objektzustand>| -> Objektzustand {
            *cache.entry(i.clone()).or_insert_with(|| {
                if gruendlich {
                    self.lager().pruefen(i)
                } else {
                    self.lager().vorhanden(i)
                }
            })
        };

        // Varianten
        let varianten = match self.varianten_laden() {
            Ok(l) => l.varianten,
            Err(e) => {
                probleme.push(Problem::VariantenUnlesbar(e.to_string()));
                Vec::new()
            }
        };

        // Versionen
        let nummern = self.versionsnummern()?;
        let mut lesbare = BTreeMap::new();
        for n in &nummern {
            match self.version(*n) {
                Ok(v) => {
                    lesbare.insert(*n, v);
                }
                Err(e) => probleme.push(Problem::VersionUnlesbar {
                    nummer: *n,
                    grund: e.to_string(),
                }),
            }
        }
        for v in &varianten {
            if let Some(n) = v.spitze
                && !lesbare.contains_key(&n)
                && !nummern.contains(&n)
            {
                probleme.push(Problem::VarianteOhneVersion {
                    variante: v.name.clone(),
                    nummer: n,
                });
            }
        }

        // Erreichbare Versionen (alles andere: beim Speichern abgebrochen)
        let mut erreichbar = BTreeSet::new();
        for v in &varianten {
            let mut n = v.spitze;
            while let Some(x) = n {
                if !erreichbar.insert(x) {
                    break;
                }
                n = lesbare.get(&x).and_then(|v| v.vorgaenger);
            }
        }
        let unfertig: Vec<u32> = lesbare
            .keys()
            .filter(|n| !erreichbar.contains(n))
            .copied()
            .collect();
        if !unfertig.is_empty() {
            let (wort, wurde) = if unfertig.len() == 1 {
                ("Version", "wurde")
            } else {
                ("Versionen", "wurden")
            };
            hinweise.push(format!(
                "{wort} {} {wurde} nie fertig gespeichert (vermutlich Absturz beim Speichern) – harmlos, wird ignoriert",
                nummernliste(unfertig.iter().copied())
            ));
        }

        // Projektstände der Versionen öffnen und Verweise sammeln
        let mut projekte = Vec::new();
        for (n, v) in &lesbare {
            let b = bedarf.entry(v.projekt.clone()).or_default();
            b.art = Some(Objektart::Projektstand);
            b.anzeige = format!("Version {n}");
            b.versionen.insert(*n);
            if let Objektzustand::InOrdnung { .. } = pruefe(&v.projekt, &mut zustand_cache) {
                // Projektstände sind klein und werden beim Laden immer nachgerechnet.
                match self.projekt_laden(&v.projekt) {
                    Ok(p) => projekte.push((Some(*n), p)),
                    Err(crate::Fehler::FormatZuNeu(gefunden)) => {
                        hinweise.push(format!(
                            "Version {n} nutzt ein neueres Projektformat ({gefunden}, unterstützt bis {}) – Prüfsumme intakt",
                            osynth_modell::FORMAT
                        ));
                    }
                    Err(_) => {
                        zustand_cache.insert(v.projekt.clone(), Objektzustand::Beschaedigt);
                    }
                }
            }
        }
        match self.arbeitsstand() {
            Ok(p) => projekte.push((None, p)),
            Err(e) => probleme.push(Problem::ArbeitsstandUnlesbar(e.to_string())),
        }
        for (nummer, p) in &projekte {
            let mut eintragen = |i: &Inhalt, art: Objektart, anzeige: String| {
                let b = bedarf.entry(i.clone()).or_default();
                if b.art.is_none() {
                    b.art = Some(art);
                    b.anzeige = anzeige;
                }
                match nummer {
                    Some(n) => {
                        b.versionen.insert(*n);
                    }
                    None => b.aktueller_stand = true,
                }
            };
            for (_, s) in p.samples() {
                eintragen(&s.inhalt, Objektart::Sample, s.datei.clone());
            }
            for (kanal, plugin, z) in p.zustaende() {
                eintragen(
                    z,
                    Objektart::PluginZustand,
                    format!("{} auf ‚{}‘", plugin.name, kanal),
                );
            }
        }

        // Alles Benötigte prüfen
        let mut samples = 0;
        let mut sample_bytes = 0;
        let mut zustaende = 0;
        for (inhalt, b) in &bedarf {
            let art = b.art.unwrap_or(Objektart::Sample);
            let zustand = pruefe(inhalt, &mut zustand_cache);
            match art {
                Objektart::Sample => {
                    samples += 1;
                    if let Objektzustand::InOrdnung { bytes } = zustand {
                        sample_bytes += bytes;
                    }
                }
                Objektart::PluginZustand => zustaende += 1,
                Objektart::Projektstand => {}
            }
            let versionen: Vec<u32> = b.versionen.iter().copied().collect();
            match zustand {
                Objektzustand::InOrdnung { .. } => {}
                Objektzustand::Fehlt => probleme.push(Problem::Fehlt {
                    art,
                    anzeige: b.anzeige.clone(),
                    inhalt: inhalt.clone(),
                    versionen,
                    aktueller_stand: b.aktueller_stand,
                }),
                Objektzustand::Beschaedigt => probleme.push(Problem::Beschaedigt {
                    art,
                    anzeige: b.anzeige.clone(),
                    inhalt: inhalt.clone(),
                    versionen,
                    aktueller_stand: b.aktueller_stand,
                }),
            }
        }

        // Platzbedarf des ganzen Lagers
        let mut lager_bytes = 0;
        for i in self.lager().alle()? {
            if let Objektzustand::InOrdnung { bytes } = self.lager().vorhanden(&i) {
                lager_bytes += bytes;
            }
        }

        Ok(Pruefbericht {
            gruendlich,
            versionen: lesbare.len() - unfertig.len(),
            varianten: varianten.len(),
            samples,
            sample_bytes,
            zustaende,
            lager_bytes,
            probleme,
            hinweise,
        })
    }

    /// Holt fehlende oder beschädigte Teile aus einer Sicherung (oder einer anderen Kopie
    /// des Projekts) zurück. Die Sicherung wird dabei nicht verändert.
    pub fn reparieren(&self, sicherung: &Projektspeicher) -> Ergebnis<Reparaturbericht> {
        let bericht = self.pruefen(true)?;
        let mut r = Reparaturbericht::default();
        for p in &bericht.probleme {
            let (inhalt, art, anzeige) = match p {
                Problem::Fehlt {
                    inhalt,
                    art,
                    anzeige,
                    ..
                }
                | Problem::Beschaedigt {
                    inhalt,
                    art,
                    anzeige,
                    ..
                } => (inhalt, *art, anzeige),
                _ => continue,
            };
            let text = art_wort(art, anzeige);
            match sicherung
                .lager()
                .kopieren_nach(inhalt, self.lager(), true)?
            {
                Kopie::Neu { .. } => r.repariert.push(text),
                _ => r.nicht_reparierbar.push(text),
            }
        }
        Ok(r)
    }
}
