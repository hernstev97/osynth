//! Bibliothek (OSY-5, Stevens Entscheidung 28): Samples und Plugins zum Wiederfinden, über
//! alle Projekte hinweg.
//!
//! ## Ort und Aufbau
//!
//! `~/Musik/OSYNTH/Bibliothek/` (neben den Projekten, siehe [`crate::sitzung::standard_ordner`]),
//! für Tests überschreibbar mit der Umgebungsvariable [`UMGEBUNG`]:
//!
//! ```text
//! Bibliothek/
//!   Samples/
//!     Kicks/  Snares und Claps/  Hi-Hats und Becken/  Percussion/  Bass/
//!     Synths/  Loops/  FX/  Vocals/  Ablage/   (+ eigene Ordner)
//!   Plugins.json       Plugin-Ordner: nur Einträge, die Plugins bleiben, wo sie installiert sind
//! ```
//!
//! Samples und Plugins liegen getrennt, wie die zwei Listen „Samples“ und „Plugins“ der Leiste;
//! so sieht man in Dolphin unter `Samples/` nur Audio-Ordner.
//!
//! **Warum die Plugin-Ordner in der Bibliothek stehen und nicht in `~/.config/osynth/`:**
//! Sie sind Stevens Sortierung, also Nutzerdaten wie die Sample-Ordner, keine Einstellung des
//! Programms. Wer die Bibliothek sichert oder auf einen anderen Rechner mitnimmt, nimmt die
//! Sortierung mit. Die Einträge nennen die Plugin-ID (CLAP-ID bzw. VST3-Klassen-ID), nicht den
//! Pfad; sie gelten also auch dort, wo das Plugin woanders installiert ist.
//!
//! ## Regeln
//!
//! * Angelegt wird beim ersten Start (fehlende vorgefertigte Ordner kommen wieder dazu),
//!   gelöscht wird nie etwas außer einer Datei, die beim Verschieben auf eine inhaltsgleiche
//!   Datei im Zielordner trifft (sie wäre eine zweite Kopie).
//! * Ein Sample in einen Ordner ziehen **kopiert** die Datei dorthin, Verschieben innerhalb der
//!   Bibliothek **verschiebt** sie auf der Platte (`rename`).
//! * Namenskonflikte: nie überschreiben. Gleicher Inhalt → keine zweite Kopie, sonst eine
//!   Nummer wie bei Clips: „Kick.wav“, „Kick (01).wav“, „Kick (02).wav“ …
//! * Projekte haben ihre eigenen Kopien (`projektstand`, nach Inhalt): Umsortieren in der
//!   Bibliothek bricht kein Projekt.
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

/// Umgebungsvariable, die den Ort der Bibliothek überschreibt (Tests, nie Stevens echte).
pub const UMGEBUNG: &str = "OSYNTH_BIBLIOTHEK";

/// Die vorgefertigten Sample-Ordner in ihrer Reihenfolge (Entscheidung 28).
pub const VORGEFERTIGT: [&str; 10] =
    ["Kicks", "Snares und Claps", "Hi-Hats und Becken", "Percussion", "Bass", "Synths", "Loops", "FX", "Vocals", "Ablage"];

/// Hierhin kommt eine Kopie jedes Samples, das von außen direkt auf eine Spur gezogen wird.
pub const ABLAGE: &str = "Ablage";

/// Name eines neuen eigenen Ordners (Logic: „Neuer Ordner“).
pub const NEUER_ORDNER: &str = "Neuer Ordner";

const SAMPLES: &str = "Samples";
const PLUGINS: &str = "Plugins.json";

/// Endungen, die die Bibliothek als Samples annimmt (wie der Import).
pub const ENDUNGEN: [&str; 7] = ["wav", "wave", "flac", "aif", "aiff", "mp3", "ogg"];

pub fn ist_audio(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| ENDUNGEN.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// Ort der Bibliothek: [`UMGEBUNG`], sonst `<Musik>/OSYNTH/Bibliothek`.
pub fn standard_pfad() -> PathBuf {
    match std::env::var_os(UMGEBUNG) {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => crate::sitzung::standard_ordner().join("Bibliothek"),
    }
}

/// Ergebnis von Kopieren und Verschieben.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Abgelegt {
    /// Wo die Datei jetzt liegt
    pub pfad: PathBuf,
    /// `false`: Eine inhaltsgleiche Datei lag schon dort, es gibt keine zweite Kopie.
    pub neu: bool,
}

/// Ein Sample-Ordner (relativ zu `Samples/`) mit Unterordnern und Dateien, sortiert.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ordner {
    /// relativ zu `Samples/`, z. B. „Kicks“ oder „Loops/Vintage“
    pub rel: PathBuf,
    pub name: String,
    pub vorgefertigt: bool,
    pub unterordner: Vec<Ordner>,
    pub dateien: Vec<PathBuf>,
}

/// Plugin-Ordner: Name und Plugin-IDs in der Reihenfolge des Einsortierens.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginOrdner {
    pub name: String,
    #[serde(default)]
    pub plugins: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct PluginDatei {
    #[serde(default = "eins")]
    version: u32,
    #[serde(default)]
    ordner: Vec<PluginOrdner>,
}

fn eins() -> u32 {
    1
}

#[derive(Clone, Debug)]
pub struct Bibliothek {
    wurzel: PathBuf,
}

impl Bibliothek {
    /// Öffnet die Bibliothek unter [`standard_pfad`] und legt fehlende Ordner an.
    pub fn standard() -> Result<Bibliothek, String> {
        Bibliothek::oeffnen(&standard_pfad())
    }

    /// Öffnet die Bibliothek in `wurzel` und legt sie samt vorgefertigten Ordnern an, wo sie
    /// fehlen. Vorhandenes bleibt unberührt.
    pub fn oeffnen(wurzel: &Path) -> Result<Bibliothek, String> {
        let b = Bibliothek { wurzel: wurzel.to_path_buf() };
        for name in VORGEFERTIGT {
            let p = b.samples().join(name);
            fs::create_dir_all(&p).map_err(|e| format!("Bibliothek: ‚{}‘ lässt sich nicht anlegen: {e}", p.display()))?;
        }
        Ok(b)
    }

    pub fn wurzel(&self) -> &Path {
        &self.wurzel
    }

    /// Ordner aller Sample-Ordner (`<Bibliothek>/Samples`).
    pub fn samples(&self) -> PathBuf {
        self.wurzel.join(SAMPLES)
    }

    /// Absoluter Pfad eines Sample-Ordners (`rel` relativ zu `Samples/`).
    pub fn ordner_pfad(&self, rel: &Path) -> Result<PathBuf, String> {
        if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
            return Err(format!("Ungültiger Ordner ‚{}‘", rel.display()));
        }
        Ok(self.samples().join(rel))
    }

    /// Liegt `pfad` in der Bibliothek? (Auch über Verweise, Pfade werden aufgelöst.)
    pub fn enthaelt(&self, pfad: &Path) -> bool {
        let (Ok(w), Ok(p)) = (fs::canonicalize(self.samples()), fs::canonicalize(pfad)) else { return false };
        p.starts_with(w)
    }

    /// Relativer Pfad einer Datei unter `Samples/`, falls sie in der Bibliothek liegt.
    pub fn rel_pfad(&self, pfad: &Path) -> Option<PathBuf> {
        let w = self.samples();
        if let Ok(r) = pfad.strip_prefix(&w) {
            return Some(r.to_path_buf());
        }
        let (Ok(wc), Ok(pc)) = (fs::canonicalize(&w), fs::canonicalize(pfad)) else { return None };
        pc.strip_prefix(wc).ok().map(Path::to_path_buf)
    }

    /// Lädt den Schlagwort-Index (`Schlagworte.json`), falls vorhanden.
    pub fn schlagworte(&self) -> crate::schlagworte::SchlagwortIndex {
        crate::schlagworte::SchlagwortIndex::laden(&self.wurzel)
    }

    // ------------------------------------------------------------ Lesen

    /// Alle Sample-Ordner: vorgefertigte in fester Reihenfolge, dann eigene alphabetisch.
    pub fn ordner(&self) -> Vec<Ordner> {
        let mut v = self.ordner_lesen(Path::new(""));
        v.sort_by_key(|o| (VORGEFERTIGT.iter().position(|n| *n == o.name).unwrap_or(usize::MAX), o.name.to_lowercase()));
        v
    }

    fn ordner_lesen(&self, rel: &Path) -> Vec<Ordner> {
        let Ok(eintraege) = fs::read_dir(self.samples().join(rel)) else { return Vec::new() };
        let mut v: Vec<Ordner> = eintraege
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    return None;
                }
                let r = rel.join(&name);
                Some(Ordner {
                    vorgefertigt: rel.as_os_str().is_empty() && VORGEFERTIGT.contains(&name.as_str()),
                    unterordner: self.ordner_lesen(&r),
                    dateien: self.dateien(&r),
                    rel: r,
                    name,
                })
            })
            .collect();
        v.sort_by_key(|o| o.name.to_lowercase());
        v
    }

    /// Samples in einem Ordner (ohne Unterordner), alphabetisch.
    pub fn dateien(&self, rel: &Path) -> Vec<PathBuf> {
        let Ok(p) = self.ordner_pfad(rel) else { return Vec::new() };
        let Ok(eintraege) = fs::read_dir(p) else { return Vec::new() };
        let mut v: Vec<PathBuf> = eintraege
            .flatten()
            .filter(|e| e.file_type().map(|t| t.is_file() || (t.is_symlink() && e.path().is_file())).unwrap_or(false))
            .map(|e| e.path())
            .filter(|p| ist_audio(p) && !versteckt(p))
            .collect();
        v.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
        v
    }

    // ------------------------------------------------------------ Samples ablegen

    /// Kopiert `quelle` in den Sample-Ordner `ordner` (Name bleibt).
    pub fn kopieren(&self, quelle: &Path, ordner: &Path) -> Result<Abgelegt, String> {
        let name = quelle.file_name().ok_or_else(|| format!("‚{}‘ ist keine Datei", quelle.display()))?;
        self.kopieren_als(quelle, &name.to_string_lossy(), ordner)
    }

    /// Kopiert `quelle` unter dem Dateinamen `name` in `ordner` (z. B. ein Projekt-Sample, das
    /// im Projekt nach seinem Inhalt heißt). Nie überschreiben: gleicher Inhalt → keine zweite
    /// Kopie, sonst „Name (01).wav“ …
    pub fn kopieren_als(&self, quelle: &Path, name: &str, ordner: &Path) -> Result<Abgelegt, String> {
        let name = dateiname_sauber(name);
        if !ist_audio(Path::new(&name)) {
            return Err(format!("‚{name}‘ ist keine Audiodatei (WAV, FLAC, AIFF, MP3 oder OGG)"));
        }
        if !quelle.is_file() {
            return Err(format!("‚{}‘ gibt es nicht", quelle.display()));
        }
        let ziel_ordner = self.ordner_pfad(ordner)?;
        if !ziel_ordner.is_dir() {
            return Err(format!("Den Ordner ‚{}‘ gibt es in der Bibliothek nicht", ordner.display()));
        }
        let ziel = match freier_name(&ziel_ordner, &name, quelle)? {
            Platz::Gleich(p) => return Ok(Abgelegt { pfad: p, neu: false }),
            Platz::Frei(p) => p,
        };
        // erst vollständig in eine versteckte Datei, dann umbenennen: nie eine halbe Datei
        let tmp = ziel_ordner.join(format!(".{name}.osynth-kopie"));
        let ergebnis = (|| -> std::io::Result<()> {
            let mut von = File::open(quelle)?;
            let mut nach = File::create(&tmp)?;
            std::io::copy(&mut von, &mut nach)?;
            nach.sync_all()?;
            // `rename` überschreibt: kurz vorher prüfen (ein anderes Programm könnte die Datei
            // gerade angelegt haben)
            if ziel.exists() {
                return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "Ziel ist gerade entstanden"));
            }
            fs::rename(&tmp, &ziel)
        })();
        if let Err(e) = ergebnis {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Kopieren nach ‚{}‘: {e}", ziel.display()));
        }
        Ok(Abgelegt { pfad: ziel, neu: true })
    }

    /// Kopie in die Ablage (Sample von außen direkt auf eine Spur gezogen). Liegt die Datei
    /// schon in der Bibliothek, passiert nichts (`None`).
    pub fn in_ablage(&self, quelle: &Path) -> Result<Option<Abgelegt>, String> {
        if self.enthaelt(quelle) {
            return Ok(None);
        }
        self.kopieren(quelle, Path::new(ABLAGE)).map(Some)
    }

    /// Verschiebt eine Datei der Bibliothek in den Ordner `ordner` (auf der Platte, `rename`).
    /// Liegt dort schon eine inhaltsgleiche Datei, bleibt nur diese (keine zweite Kopie).
    pub fn verschieben(&self, datei: &Path, ordner: &Path) -> Result<Abgelegt, String> {
        if !self.enthaelt(datei) || !datei.is_file() {
            return Err(format!("‚{}‘ liegt nicht in der Bibliothek", datei.display()));
        }
        let ziel_ordner = self.ordner_pfad(ordner)?;
        if !ziel_ordner.is_dir() {
            return Err(format!("Den Ordner ‚{}‘ gibt es in der Bibliothek nicht", ordner.display()));
        }
        if datei.parent().and_then(|p| fs::canonicalize(p).ok()) == fs::canonicalize(&ziel_ordner).ok() {
            return Ok(Abgelegt { pfad: datei.to_path_buf(), neu: false });
        }
        let name = datei.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        match freier_name(&ziel_ordner, &name, datei)? {
            Platz::Gleich(p) => {
                // Symlink-Schutz (K7): Zeigt ein Symlink im Zielordner auf die echte Quelldatei,
                // würde `remove_file(datei)` das einzige Original löschen und einen toten Symlink
                // hinterlassen. Stattdessen ersetzt `rename(datei, &p)` den Symlink atomar durch
                // die echte Datei.
                let ziel_ist_link = fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink());
                let quelle_ist_link = fs::symlink_metadata(datei).is_ok_and(|m| m.file_type().is_symlink());
                if ziel_ist_link && !quelle_ist_link {
                    fs::rename(datei, &p).map_err(|e| format!("Verschieben nach ‚{}‘: {e}", p.display()))?;
                    return Ok(Abgelegt { pfad: p, neu: true });
                }
                // Zwei echte inhaltsgleiche Dateien (unterschiedliche Inodes): Quelle ist Duplikat
                if fs::canonicalize(&p).ok() == fs::canonicalize(datei).ok() && !quelle_ist_link {
                    // Selbe zugrundeliegende Datei ohne Symlink (z. B. Hardlink) → Quelle entfernen
                    // lässt den anderen Hardlink intakt; nur wenn es derselbe Pfad ist, nichts tun.
                    if p == datei {
                        return Ok(Abgelegt { pfad: p, neu: false });
                    }
                }
                fs::remove_file(datei).map_err(|e| format!("‚{}‘: {e}", datei.display()))?;
                Ok(Abgelegt { pfad: p, neu: false })
            }
            Platz::Frei(ziel) => {
                let alt_rel = self.rel_pfad(datei);
                fs::rename(datei, &ziel).map_err(|e| format!("Verschieben nach ‚{}‘: {e}", ziel.display()))?;
                if let (Some(a), Some(n)) = (alt_rel, self.rel_pfad(&ziel)) {
                    crate::schlagworte::eintrag_verschieben(&self.wurzel, &a, &n);
                }
                Ok(Abgelegt { pfad: ziel, neu: true })
            }
        }
    }

    // ------------------------------------------------------------ Eigene Ordner

    /// Legt einen eigenen Ordner in `in_ordner` an („“ = oberste Ebene). Ohne Namen heißt er
    /// „Neuer Ordner“, „Neuer Ordner (01)“ …; einen genannten Namen, den es schon gibt,
    /// lehnt er ab. Gibt den relativen Pfad zurück.
    pub fn ordner_anlegen(&self, in_ordner: &Path, name: Option<&str>) -> Result<PathBuf, String> {
        let eltern = self.ordner_pfad(in_ordner)?;
        if !eltern.is_dir() {
            return Err(format!("Den Ordner ‚{}‘ gibt es in der Bibliothek nicht", in_ordner.display()));
        }
        let name = match name {
            Some(n) => {
                let n = ordnername_pruefen(n)?;
                if eltern.join(&n).exists() {
                    return Err(format!("Einen Ordner ‚{n}‘ gibt es schon"));
                }
                n
            }
            None => (0..1000)
                .map(|i| if i == 0 { NEUER_ORDNER.to_string() } else { format!("{NEUER_ORDNER} ({i:02})") })
                .find(|n| !eltern.join(n).exists())
                .ok_or("Zu viele neue Ordner")?,
        };
        fs::create_dir(eltern.join(&name)).map_err(|e| format!("Ordner ‚{name}‘: {e}"))?;
        Ok(in_ordner.join(name))
    }

    /// Benennt einen eigenen Ordner um (vorgefertigte bleiben, wie sie sind). Gibt den neuen
    /// relativen Pfad zurück.
    pub fn ordner_umbenennen(&self, rel: &Path, neuer_name: &str) -> Result<PathBuf, String> {
        let alt = self.ordner_pfad(rel)?;
        if rel.components().count() == 1 && VORGEFERTIGT.iter().any(|n| Path::new(n) == rel) {
            return Err(format!("‚{}‘ ist ein vorgefertigter Ordner und behält seinen Namen", rel.display()));
        }
        if !alt.is_dir() || rel.as_os_str().is_empty() {
            return Err(format!("Den Ordner ‚{}‘ gibt es in der Bibliothek nicht", rel.display()));
        }
        let name = ordnername_pruefen(neuer_name)?;
        let neu_rel = rel.parent().unwrap_or(Path::new("")).join(&name);
        if neu_rel == rel {
            return Ok(neu_rel);
        }
        let neu = self.ordner_pfad(&neu_rel)?;
        // Nur Groß-/Kleinschreibung geändert ist auf manchen (case-insensitiven) Dateisystemen
        // derselbe Ordner; auf Linux (ext4/btrfs) sind zwei getrennte Ordner per Inode unterscheidbar.
        if neu.exists() && !selbe_datei(&alt, &neu) {
            return Err(format!("Einen Ordner ‚{name}‘ gibt es schon"));
        }
        fs::rename(&alt, &neu).map_err(|e| format!("Umbenennen: {e}"))?;
        crate::schlagworte::ordner_umbenennen(&self.wurzel, rel, &neu_rel);
        Ok(neu_rel)
    }

    // ------------------------------------------------------------ Plugin-Ordner

    fn plugin_datei(&self) -> PathBuf {
        self.wurzel.join(PLUGINS)
    }

    fn plugins_lesen(&self) -> PluginDatei {
        fs::read_to_string(self.plugin_datei())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(PluginDatei { version: 1, ordner: Vec::new() })
    }

    /// Liest `Plugins.json` streng vor dem Schreiben. Existiert die Datei, ist aber defekt,
    /// wird sie als `Plugins.json.kaputt` gesichert statt beim Schreiben still überschrieben (K7).
    fn plugins_lesen_streng(&self) -> Result<PluginDatei, String> {
        let pfad = self.plugin_datei();
        let text = match fs::read_to_string(&pfad) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(PluginDatei { version: 1, ordner: Vec::new() });
            }
            Err(e) => return Err(format!("Plugin-Ordner lesen: {e}")),
        };
        match serde_json::from_str(&text) {
            Ok(d) => Ok(d),
            Err(e) => {
                let sicherung = kaputt_sichern(&pfad);
                let hinweis = match sicherung {
                    Some(p) => format!(" (Sicherung unter ‚{}‘ abgelegt)", p.file_name().unwrap_or_default().to_string_lossy()),
                    None => String::new(),
                };
                Err(format!("Plugins.json ist beschädigt: {e}{hinweis}"))
            }
        }
    }

    fn plugins_schreiben(&self, d: &PluginDatei) -> Result<(), String> {
        static ZAEHLER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let text = serde_json::to_string_pretty(d).map_err(|e| e.to_string())?;
        let ziel = self.plugin_datei();
        let nr = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = self.wurzel.join(format!(".Plugins.json.{}.{nr}.tmp", std::process::id()));
        (|| -> std::io::Result<()> {
            let mut f = File::create(&tmp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
            fs::rename(&tmp, &ziel)?;
            if let Ok(dir) = File::open(&self.wurzel) {
                let _ = dir.sync_all();
            }
            Ok(())
        })()
        .map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("Plugin-Ordner sichern: {e}")
        })
    }

    /// Plugin-Ordner in der Reihenfolge des Anlegens.
    pub fn plugin_ordner(&self) -> Vec<PluginOrdner> {
        self.plugins_lesen().ordner
    }

    /// Neuer Plugin-Ordner; ohne Namen „Neuer Ordner“, „Neuer Ordner (01)“ … Gibt den Namen zurück.
    pub fn plugin_ordner_anlegen(&self, name: Option<&str>) -> Result<String, String> {
        let mut d = self.plugins_lesen_streng()?;
        let gibt = |n: &str, d: &PluginDatei| d.ordner.iter().any(|o| o.name.eq_ignore_ascii_case(n));
        let name = match name {
            Some(n) => {
                let n = n.trim().to_string();
                if n.is_empty() {
                    return Err("Der Ordner braucht einen Namen".into());
                }
                if gibt(&n, &d) {
                    return Err(format!("Einen Ordner ‚{n}‘ gibt es schon"));
                }
                n
            }
            None => (0..1000)
                .map(|i| if i == 0 { NEUER_ORDNER.to_string() } else { format!("{NEUER_ORDNER} ({i:02})") })
                .find(|n| !gibt(n, &d))
                .ok_or("Zu viele neue Ordner")?,
        };
        d.ordner.push(PluginOrdner { name: name.clone(), plugins: Vec::new() });
        self.plugins_schreiben(&d)?;
        Ok(name)
    }

    pub fn plugin_ordner_umbenennen(&self, alt: &str, neu: &str) -> Result<(), String> {
        let mut d = self.plugins_lesen_streng()?;
        let neu = neu.trim();
        if neu.is_empty() {
            return Err("Der Ordner braucht einen Namen".into());
        }
        if d.ordner.iter().any(|o| o.name != alt && o.name.eq_ignore_ascii_case(neu)) {
            return Err(format!("Einen Ordner ‚{neu}‘ gibt es schon"));
        }
        let o = d.ordner.iter_mut().find(|o| o.name == alt).ok_or_else(|| format!("Den Ordner ‚{alt}‘ gibt es nicht"))?;
        o.name = neu.to_string();
        self.plugins_schreiben(&d)
    }

    /// Plugin (ID) in einen Ordner einsortieren. Schon drin: nichts passiert. Ein Plugin darf
    /// in mehreren Ordnern stehen (es sind nur Einträge).
    pub fn plugin_einsortieren(&self, ordner: &str, plugin_id: &str) -> Result<(), String> {
        let mut d = self.plugins_lesen_streng()?;
        let o = d.ordner.iter_mut().find(|o| o.name == ordner).ok_or_else(|| format!("Den Ordner ‚{ordner}‘ gibt es nicht"))?;
        if !o.plugins.iter().any(|p| p == plugin_id) {
            o.plugins.push(plugin_id.to_string());
            self.plugins_schreiben(&d)?;
        }
        Ok(())
    }

    /// Eintrag von einem Plugin-Ordner in einen anderen verschieben.
    pub fn plugin_verschieben(&self, von: &str, nach: &str, plugin_id: &str) -> Result<(), String> {
        let mut d = self.plugins_lesen_streng()?;
        if !d.ordner.iter().any(|o| o.name == nach) {
            return Err(format!("Den Ordner ‚{nach}‘ gibt es nicht"));
        }
        if let Some(o) = d.ordner.iter_mut().find(|o| o.name == von) {
            o.plugins.retain(|p| p != plugin_id);
        }
        let o = d.ordner.iter_mut().find(|o| o.name == nach).expect("geprüft");
        if !o.plugins.iter().any(|p| p == plugin_id) {
            o.plugins.push(plugin_id.to_string());
        }
        self.plugins_schreiben(&d)
    }

    /// Eintrag aus einem Plugin-Ordner nehmen (das Plugin selbst bleibt unberührt).
    pub fn plugin_herausnehmen(&self, ordner: &str, plugin_id: &str) -> Result<(), String> {
        let mut d = self.plugins_lesen_streng()?;
        if let Some(o) = d.ordner.iter_mut().find(|o| o.name == ordner) {
            o.plugins.retain(|p| p != plugin_id);
        }
        self.plugins_schreiben(&d)
    }
}

/// Zeigen zwei Pfade auf denselben Inode (ohne Symlinks blind zu folgen)?
fn selbe_datei(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(ma), Ok(mb)) = (fs::symlink_metadata(a), fs::symlink_metadata(b)) {
            return ma.dev() == mb.dev() && ma.ino() == mb.ino();
        }
    }
    false
}

/// Legt eine beschädigte `Plugins.json` als `Plugins.json.kaputt` (bzw. `.kaputt.1` …) beiseite.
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

fn versteckt(p: &Path) -> bool {
    p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

/// Zeichen, die in Dateinamen stören, ersetzen; führende Punkte weg (sonst versteckt).
fn dateiname_sauber(name: &str) -> String {
    let s: String = name.chars().map(|c| if c == '/' || c == '\0' || c.is_control() { '-' } else { c }).collect();
    let s = s.trim().trim_start_matches('.').trim().to_string();
    if s.is_empty() { "Sample.wav".into() } else { s }
}

fn ordnername_pruefen(name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("Der Ordner braucht einen Namen".into());
    }
    if n.contains('/') || n.contains('\0') || n.starts_with('.') || n.chars().any(char::is_control) {
        return Err(format!("‚{n}‘ geht als Ordnername nicht (kein „/“, nicht mit Punkt beginnen)"));
    }
    Ok(n.to_string())
}

enum Platz {
    /// inhaltsgleiche Datei liegt schon hier
    Gleich(PathBuf),
    Frei(PathBuf),
}

/// „Kick.wav“, „Kick (01).wav“, „Kick (02).wav“ … bis eine Stelle frei ist; unterwegs eine
/// inhaltsgleiche Datei → [`Platz::Gleich`].
fn freier_name(ordner: &Path, name: &str, quelle: &Path) -> Result<Platz, String> {
    let p = Path::new(name);
    let stamm = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let endung = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for i in 0..10_000 {
        let kandidat = if i == 0 { ordner.join(name) } else { ordner.join(format!("{stamm} ({i:02}){endung}")) };
        if !kandidat.exists() {
            return Ok(Platz::Frei(kandidat));
        }
        if gleicher_inhalt(&kandidat, quelle).map_err(|e| format!("‚{}‘: {e}", kandidat.display()))? {
            return Ok(Platz::Gleich(kandidat));
        }
    }
    Err(format!("Zu viele Dateien namens ‚{name}‘"))
}

/// Byteweise gleich? (Erst die Größe, dann der Inhalt in Stücken.)
fn gleicher_inhalt(a: &Path, b: &Path) -> std::io::Result<bool> {
    if fs::canonicalize(a)? == fs::canonicalize(b)? {
        return Ok(true);
    }
    let (ma, mb) = (fs::metadata(a)?, fs::metadata(b)?);
    if !ma.is_file() || !mb.is_file() || ma.len() != mb.len() {
        return Ok(false);
    }
    let (mut fa, mut fb) = (File::open(a)?, File::open(b)?);
    let (mut ba, mut bb) = (vec![0u8; 64 * 1024], vec![0u8; 64 * 1024]);
    loop {
        let na = lesen_voll(&mut fa, &mut ba)?;
        let nb = lesen_voll(&mut fb, &mut bb)?;
        if na != nb || ba[..na] != bb[..nb] {
            return Ok(false);
        }
        if na == 0 {
            return Ok(true);
        }
    }
}

fn lesen_voll(f: &mut File, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testaudio;

    fn neu() -> (tempfile::TempDir, Bibliothek) {
        let tmp = tempfile::tempdir().unwrap();
        let b = Bibliothek::oeffnen(&tmp.path().join("Bibliothek")).unwrap();
        (tmp, b)
    }

    fn sample(ordner: &Path, name: &str, hz: f32) -> PathBuf {
        fs::create_dir_all(ordner).unwrap();
        let p = ordner.join(name);
        testaudio::wav(&p, 48_000, 4800, testaudio::sinus(48_000, hz, 0.5));
        p
    }

    #[test]
    fn anlegen_und_nie_loeschen() {
        let (tmp, b) = neu();
        let o: Vec<String> = b.ordner().into_iter().map(|o| o.name).collect();
        assert_eq!(o, VORGEFERTIGT);
        assert!(b.ordner().iter().all(|o| o.vorgefertigt));
        // eigene Datei, eigener Ordner, ein fehlender vorgefertigter: erneutes Öffnen ergänzt nur
        let k = sample(&b.samples().join("Kicks"), "Kick.wav", 60.0);
        fs::create_dir(b.samples().join("Meins")).unwrap();
        fs::remove_dir(b.samples().join("FX")).unwrap();
        let b = Bibliothek::oeffnen(b.wurzel()).unwrap();
        assert!(k.is_file());
        assert!(b.samples().join("FX").is_dir());
        let namen: Vec<String> = b.ordner().into_iter().map(|o| o.name).collect();
        assert_eq!(namen.last().unwrap(), "Meins", "eigene Ordner nach den vorgefertigten");
        assert_eq!(b.dateien(Path::new("Kicks")), vec![k]);
        // Ort über die Umgebungsvariable (nur lesen, nicht setzen: Tests laufen parallel)
        if let Some(v) = std::env::var_os(UMGEBUNG) {
            assert_eq!(standard_pfad(), PathBuf::from(v));
        } else {
            assert!(standard_pfad().ends_with("OSYNTH/Bibliothek"));
        }
        drop(tmp);
    }

    #[test]
    fn kopieren_und_konflikte() {
        let (tmp, b) = neu();
        let aussen = tmp.path().join("Downloads");
        let kick = sample(&aussen, "Kick.wav", 60.0);
        // 1. Kopie
        let a = b.kopieren(&kick, Path::new("Kicks")).unwrap();
        assert_eq!(a, Abgelegt { pfad: b.samples().join("Kicks/Kick.wav"), neu: true });
        assert!(kick.is_file(), "Quelle bleibt");
        assert_eq!(fs::read(&kick).unwrap(), fs::read(&a.pfad).unwrap());
        // 2. gleicher Inhalt noch einmal: keine zweite Kopie
        let a2 = b.kopieren(&kick, Path::new("Kicks")).unwrap();
        assert_eq!(a2, Abgelegt { pfad: a.pfad.clone(), neu: false });
        // 3. anderer Inhalt, gleicher Name: Nummer, nichts überschrieben
        let anders = sample(&tmp.path().join("Anderswo"), "Kick.wav", 80.0);
        let vorher = fs::read(&a.pfad).unwrap();
        let a3 = b.kopieren(&anders, Path::new("Kicks")).unwrap();
        assert_eq!(a3.pfad, b.samples().join("Kicks/Kick (01).wav"));
        assert!(a3.neu);
        assert_eq!(fs::read(&a.pfad).unwrap(), vorher, "nie überschreiben");
        // 4. dieser Inhalt noch einmal: findet „Kick (01).wav“
        assert_eq!(b.kopieren(&anders, Path::new("Kicks")).unwrap(), Abgelegt { pfad: a3.pfad.clone(), neu: false });
        // 5. dritter Inhalt → (02)
        let dritter = sample(&tmp.path().join("Dritter"), "Kick.wav", 100.0);
        assert_eq!(b.kopieren(&dritter, Path::new("Kicks")).unwrap().pfad, b.samples().join("Kicks/Kick (02).wav"));
        // 6. Projekt-Sample unter seinem Dateinamen
        let roh = tmp.path().join("lager-3f9a");
        fs::copy(&kick, &roh).unwrap();
        let a6 = b.kopieren_als(&roh, "Bassdrum.wav", Path::new("Kicks")).unwrap();
        assert_eq!(a6.pfad, b.samples().join("Kicks/Bassdrum.wav"));
        // keine halben Dateien liegen herum
        assert!(fs::read_dir(b.samples().join("Kicks")).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().starts_with('.')));
        // Fehler: keine Audiodatei, Ordner fehlt, Ordner außerhalb
        let txt = aussen.join("notiz.txt");
        fs::write(&txt, "x").unwrap();
        assert!(b.kopieren(&txt, Path::new("Kicks")).is_err());
        assert!(b.kopieren(&kick, Path::new("Gibtsnicht")).is_err());
        assert!(b.kopieren(&kick, Path::new("../..")).is_err());
        assert!(!tmp.path().join("Kick.wav").exists());
    }

    #[test]
    fn ablage() {
        let (tmp, b) = neu();
        let aussen = sample(&tmp.path().join("Dolphin"), "Snare 2.flac", 200.0);
        let a = b.in_ablage(&aussen).unwrap().unwrap();
        assert_eq!(a.pfad, b.samples().join("Ablage/Snare 2.flac"));
        assert!(aussen.is_file());
        // noch einmal: keine zweite Kopie
        assert!(!b.in_ablage(&aussen).unwrap().unwrap().neu);
        // Datei aus der Bibliothek selbst: keine Kopie in die Ablage
        assert_eq!(b.in_ablage(&a.pfad).unwrap(), None);
        assert_eq!(b.dateien(Path::new(ABLAGE)).len(), 1);
    }

    #[test]
    fn verschieben() {
        let (tmp, b) = neu();
        let a = b.in_ablage(&sample(&tmp.path().join("x"), "Hat.wav", 5000.0)).unwrap().unwrap();
        // in einen anderen Ordner: Datei wandert auf der Platte
        let v = b.verschieben(&a.pfad, Path::new("Hi-Hats und Becken")).unwrap();
        assert_eq!(v, Abgelegt { pfad: b.samples().join("Hi-Hats und Becken/Hat.wav"), neu: true });
        assert!(!a.pfad.exists());
        // in denselben Ordner: nichts passiert
        assert_eq!(b.verschieben(&v.pfad, Path::new("Hi-Hats und Becken")).unwrap().pfad, v.pfad);
        // Namenskonflikt mit anderem Inhalt: Nummer
        let anders = b.in_ablage(&sample(&tmp.path().join("y"), "Hat.wav", 7000.0)).unwrap().unwrap();
        let v2 = b.verschieben(&anders.pfad, Path::new("Hi-Hats und Becken")).unwrap();
        assert_eq!(v2.pfad, b.samples().join("Hi-Hats und Becken/Hat (01).wav"));
        assert!(v.pfad.is_file());
        // gleicher Inhalt liegt schon im Ziel: keine zweite Kopie
        let gleich = b.kopieren(&v.pfad, Path::new("Ablage")).unwrap();
        let v3 = b.verschieben(&gleich.pfad, Path::new("Hi-Hats und Becken")).unwrap();
        assert_eq!(v3, Abgelegt { pfad: v.pfad.clone(), neu: false });
        assert!(!gleich.pfad.exists());
        assert_eq!(b.dateien(Path::new("Hi-Hats und Becken")).len(), 2);
        // nur innerhalb der Bibliothek
        let aussen = sample(&tmp.path().join("z"), "Fremd.wav", 300.0);
        assert!(b.verschieben(&aussen, Path::new("Kicks")).is_err());
        assert!(aussen.is_file());
    }

    #[test]
    fn eigene_ordner() {
        let (_tmp, b) = neu();
        assert_eq!(b.ordner_anlegen(Path::new(""), None).unwrap(), PathBuf::from("Neuer Ordner"));
        assert_eq!(b.ordner_anlegen(Path::new(""), None).unwrap(), PathBuf::from("Neuer Ordner (01)"));
        assert!(b.ordner_anlegen(Path::new(""), Some("Kicks")).is_err(), "gibt es schon");
        assert!(b.ordner_anlegen(Path::new(""), Some("a/b")).is_err());
        assert!(b.ordner_anlegen(Path::new(""), Some(".versteckt")).is_err());
        let unter = b.ordner_anlegen(Path::new("Loops"), Some("Vintage")).unwrap();
        assert_eq!(unter, PathBuf::from("Loops/Vintage"));
        let loops = b.ordner().into_iter().find(|o| o.name == "Loops").unwrap();
        assert_eq!(loops.unterordner[0].rel, unter);
        // umbenennen; Inhalt kommt mit
        let s = sample(&b.samples().join("Neuer Ordner"), "Riser.wav", 1000.0);
        let neu = b.ordner_umbenennen(Path::new("Neuer Ordner"), "Riser").unwrap();
        assert_eq!(neu, PathBuf::from("Riser"));
        assert!(!s.exists());
        assert!(b.samples().join("Riser/Riser.wav").is_file());
        assert!(b.ordner_umbenennen(Path::new("Riser"), "Neuer Ordner (01)").is_err(), "Ziel gibt es");
        assert!(b.ordner_umbenennen(Path::new("Kicks"), "Bassdrums").is_err(), "vorgefertigt");
        assert!(b.ordner_umbenennen(Path::new("Ablage"), "Eingang").is_err(), "vorgefertigt");
        assert_eq!(b.ordner_umbenennen(Path::new("Loops/Vintage"), "Alt").unwrap(), PathBuf::from("Loops/Alt"));
        assert!(b.ordner_umbenennen(Path::new("Gibtsnicht"), "X").is_err());
    }

    #[test]
    fn plugin_ordner() {
        let (_tmp, b) = neu();
        assert!(b.plugin_ordner().is_empty());
        assert_eq!(b.plugin_ordner_anlegen(Some("Synths")).unwrap(), "Synths");
        assert_eq!(b.plugin_ordner_anlegen(None).unwrap(), "Neuer Ordner");
        assert!(b.plugin_ordner_anlegen(Some("synths")).is_err());
        b.plugin_einsortieren("Synths", "com.xfer.serum2").unwrap();
        b.plugin_einsortieren("Synths", "com.xfer.serum2").unwrap();
        b.plugin_einsortieren("Neuer Ordner", "dragonfly-hall").unwrap();
        b.plugin_ordner_umbenennen("Neuer Ordner", "Hall").unwrap();
        assert!(b.plugin_ordner_umbenennen("Hall", "Synths").is_err());
        b.plugin_einsortieren("Hall", "com.xfer.serum2").unwrap();
        b.plugin_verschieben("Hall", "Synths", "dragonfly-hall").unwrap();
        b.plugin_herausnehmen("Hall", "com.xfer.serum2").unwrap();
        // neu geöffnet: Sortierung steht in der Datei, nichts sonst
        let b2 = Bibliothek::oeffnen(b.wurzel()).unwrap();
        assert_eq!(
            b2.plugin_ordner(),
            vec![
                PluginOrdner { name: "Synths".into(), plugins: vec!["com.xfer.serum2".into(), "dragonfly-hall".into()] },
                PluginOrdner { name: "Hall".into(), plugins: vec![] },
            ]
        );
        assert!(b.wurzel().join("Plugins.json").is_file());
        assert!(!b.wurzel().join(".Plugins.json.tmp").exists());
        assert!(b.plugin_einsortieren("Gibtsnicht", "x").is_err());
    }

    /// Umsortieren in der Bibliothek bricht kein Projekt: das Projekt hat eine eigene Kopie.
    #[test]
    fn umsortieren_bricht_kein_projekt() {
        use crate::sitzung::Sitzung;
        let (tmp, b) = neu();
        let a = b.kopieren(&sample(&tmp.path().join("x"), "Loop.wav", 440.0), Path::new("Loops")).unwrap();
        let ordner = tmp.path().join("Projekt");
        let inhalt = {
            let mut s = Sitzung::neu(&ordner, "Projekt").unwrap();
            let i = s.sample_importieren(&a.pfad).unwrap();
            let spur = s.projekt.spur_hinzufuegen("Audio 1", osynth_modell::SpurArt::Audio).id.clone();
            let clip = osynth_modell::ClipInhalt::Audio(osynth_modell::AudioClip::neu(i.sample.clone()));
            s.projekt.spur_mut(&spur).unwrap().clip_hinzufuegen("Loop", 0.0, 4.0, clip);
            s.speichern(None).unwrap();
            i.sample
        };
        // umbenennen, verschieben, Ordner umbenennen
        let v = b.verschieben(&a.pfad, Path::new("Ablage")).unwrap();
        let neu_ordner = b.ordner_anlegen(Path::new(""), Some("Alt")).unwrap();
        b.verschieben(&v.pfad, &neu_ordner).unwrap();
        b.ordner_umbenennen(&neu_ordner, "Ganz alt").unwrap();
        let s = Sitzung::oeffnen(&ordner).unwrap();
        let pfad = s.sample_pfad(&inhalt);
        assert!(pfad.is_file(), "Projekt-Sample fehlt nach dem Umsortieren");
        assert!(!pfad.starts_with(b.wurzel()));
        assert!((s.sample_dauer(&inhalt).unwrap() - 0.1).abs() < 1e-6);
    }
}
