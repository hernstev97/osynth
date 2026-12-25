//! Sitzung: das geöffnete Projekt für die Oberfläche (Paket D, benutzt von C1).
//!
//! Die Oberfläche ändert [`Sitzung::projekt`] direkt. Die Sitzung kümmert sich um alles, was
//! auf die Platte geht: Versionen (`projektstand`), Samples und Plugin-Zustände im Projekt,
//! Autosicherung gegen Abstürze und die Sperre gegen ein zweites Programm.
//!
//! ## Autosicherung
//! [`Sitzung::autosichern_wenn_faellig`] (aus der Hauptschleife aufrufen) schreibt den
//! Arbeitsstand alle [`AUTOSICHERUNG_ABSTAND`] nach `projekt.json`, **ohne** eine Version
//! anzulegen. Beim nächsten Öffnen ist der Unterschied zur letzten Version dann ein Hinweis
//! auf einen Absturz (oder Bearbeiten von Hand): [`Sitzung::wiederherstellbar`] bietet ihn
//! an, [`Sitzung::autosicherung_uebernehmen`] holt ihn, [`Sitzung::autosicherung_verwerfen`]
//! wirft ihn weg. Entscheidet die Oberfläche nicht und speichert einfach, wird der
//! automatisch gesicherte Stand vorher als eigene Version abgelegt – verloren geht nichts.
//!
//! Beim Schließen ohne Speichern („Nicht sichern“) ruft die Oberfläche
//! [`Sitzung::aenderungen_verwerfen`] auf, sonst gilt der letzte Arbeitsstand beim nächsten
//! Öffnen als wiederherstellbar.
//!
//! ## Projektzeit
//! Die Sitzung zählt, wie lange das Projekt offen ist und wie lange daran gearbeitet wird
//! (OSY-107, [`Sitzung::zeit_tick`], [`Sitzung::projektzeit`]). Der Stand liegt neben den
//! Versionen im Projektordner und wird mit jeder Autosicherung, jeder Version und beim
//! Schließen geschrieben; er gehört nicht zum Projektstand.
//!
//! ## Sperre
//! Die Sitzung hält die Sperre des Projekts (`verlauf/sperre`) vom Öffnen bis zum Ende.
//! Ein zweites OSYNTH oder `projektstand speichern` bekommt solange eine klare Meldung.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use chrono::{DateTime, Local, NaiveDate};
use osynth_modell::{AudioClip, Inhalt, Projekt, SampleVerweis, StretchModus};
use projektstand::text::zeit_relativ;
use projektstand::{Projektspeicher, Speicherergebnis, Version, vergleiche};

/// Wie oft [`Sitzung::autosichern_wenn_faellig`] den Arbeitsstand schreibt.
pub const AUTOSICHERUNG_ABSTAND: Duration = Duration::from_secs(30);

/// Programmname in der Sperre (erscheint in „Das Projekt ist gerade in „OSYNTH“ geöffnet“).
const PROGRAMM: &str = "OSYNTH";

/// Standardtempo neuer Projekte.
const TEMPO_NEU: f64 = 120.0;

pub struct Sitzung {
    pub projekt: Projekt,
    speicher: Projektspeicher,
    /// Stand der letzten Version der aktiven Variante (bzw. der Anfangsstand, solange es
    /// keine Version gibt). Vergleichsbasis für `ungespeichert` und `aenderungen`.
    basis: Projekt,
    /// Versionsnummer und BLAKE3-Prüfsumme von `basis`, sofern `basis` aus einer gespeicherten
    /// Version stammt (ermöglicht Einmal-Laden beim Öffnen und In-RAM-Diffs beim Speichern).
    basis_version: Option<u32>,
    basis_inhalt: Option<Inhalt>,
    /// Was gerade in `projekt.json` steht (spart Schreiben ohne Änderung).
    auf_platte: Projekt,
    letzte_autosicherung: Instant,
    /// Unterschied zwischen `projekt.json` und der letzten Version beim Öffnen
    ausstehend: Option<Ausstehend>,
    /// Träge und inkrementell gefüllter Verlaufscache der aktiven Variante.
    verlauf: Mutex<VerlaufCache>,
    /// Gecachte Klartext-Änderungen je `(basis_gen, stand_gen)` (spart 60-FPS-Diffs im Popup).
    aenderungen_cache: Mutex<Option<(u64, u64, Vec<String>)>>,
    /// Projektzeit (OSY-107): geöffnet und gearbeitet, zählt über Versionen fort
    zeit: crate::projektzeit::Projektzeit,
    /// Hinweise beim Öffnen (z. B. unbekannte Geräte im Bypass-Platzhalter oder W13c-Wiederherstellung)
    hinweise: Vec<String>,
    /// Zähler für Änderungen an `basis` bzw. `auf_platte` (spart doppelte `Projekt == Projekt`-Vergleiche je Bild)
    basis_gen: u64,
    platte_gen: u64,
}

#[derive(Default)]
struct VerlaufCache {
    /// Wurde `aktuell` bereits für die aktuelle Spitze bestimmt?
    spitze_geladen: bool,
    aktuell: Option<VersionInfoRoh>,
    /// Vollständige Zeitleiste (neueste zuerst), erst bei `versionen()` geladen.
    vollstaendig: Option<Vec<VersionInfoRoh>>,
    /// Inkrementeller Cache unveränderlicher Zusammenfassungen je Versionsnummer.
    zusammenfassungen: HashMap<u32, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VersionInfo {
    pub nummer: u32,
    pub name: Option<String>,
    /// „heute 21:14“, „gestern 18:02“, „23.11. 10:00“, „23.11.2025 10:00“
    pub zeit: String,
    /// „Tempo 120 → 128 · Spur ‚Bass‘ neu · 3 weitere“ bzw. die Notiz
    /// („wiederhergestellt aus Version 3“)
    pub zusammenfassung: String,
    pub variante: String,
}

#[derive(Clone, Debug)]
struct VersionInfoRoh {
    version: Version,
    zusammenfassung: String,
}

impl VersionInfoRoh {
    fn info(&self, heute: NaiveDate) -> VersionInfo {
        VersionInfo {
            nummer: self.version.nummer,
            name: self.version.name.clone(),
            zeit: zeit_relativ(&self.version.zeit, heute),
            zusammenfassung: self.zusammenfassung.clone(),
            variante: self.version.variante.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportInfo {
    pub sample: SampleVerweis,
    pub dauer_s: f64,
    pub abtastrate: u32,
    pub kanaele: u16,
    /// Originaltempo, aus dem Dateinamen („Drums_128bpm.wav“) oder aus der Länge bei ganzen
    /// Takten (4/4, 70–180 BPM)
    pub tempo_vorschlag: Option<f64>,
    /// Rhythmisch für perkussives Material, sonst Tonal (`osynth_stretch::modus_vorschlag`)
    pub modus_vorschlag: StretchModus,
}

impl ImportInfo {
    /// Audioclip mit den Vorschlägen (Originaltempo, Stretch-Modus).
    pub fn audioclip(&self) -> AudioClip {
        let mut a = AudioClip::neu(self.sample.clone());
        a.quell_tempo = self.tempo_vorschlag;
        a.modus = self.modus_vorschlag;
        a
    }

    /// Länge im Arrangement in Schlägen beim Projekttempo (folgt der Clip dem Tempo, gilt
    /// das Originaltempo).
    pub fn laenge_schlaege(&self, projekt_tempo: f64) -> f64 {
        self.dauer_s * self.tempo_vorschlag.unwrap_or(projekt_tempo) / 60.0
    }
}

/// Ein automatisch gesicherter Stand, der neuer ist als die letzte Version.
#[derive(Clone, Debug, PartialEq)]
pub struct Wiederherstellbar {
    /// Wann zuletzt automatisch gesichert wurde („heute 21:14“)
    pub zeit: String,
    /// Was er gegenüber der letzten Version enthält
    pub aenderungen: Vec<String>,
}

#[derive(Clone, Debug)]
struct Ausstehend {
    projekt: Projekt,
    info: Wiederherstellbar,
}

/// „Tempo 120 → 128 · Spur ‚Bass‘ neu · 3 weitere“
fn zusammenfassen(vorher: &Projekt, jetzt: &Projekt) -> String {
    let a: Vec<String> = vergleiche(vorher, jetzt).iter().map(|x| x.to_string()).collect();
    match a.len() {
        0 => "Keine Änderungen".into(),
        1 | 2 => a.join(" · "),
        n => format!("{} · {} · {} weitere", a[0], a[1], n - 2),
    }
}

fn fehler(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Sitzung {
    /// Neues Projekt im (neuen oder leeren) Ordner `ordner`. Noch keine Version.
    pub fn neu(ordner: &Path, titel: &str) -> Result<Sitzung, String> {
        let titel = titel.trim();
        let titel = if titel.is_empty() { "Neues Projekt" } else { titel };
        let projekt = Projekt::neu(titel, TEMPO_NEU);
        let speicher = Projektspeicher::anlegen(ordner, &projekt).map_err(fehler)?;
        speicher.sperren(PROGRAMM).map_err(fehler)?;
        Ok(Sitzung::mit(speicher, projekt.clone(), projekt, None))
    }

    /// Öffnet ein Projekt (auch im alten Format 1). Der Stand ist die letzte Version der
    /// aktiven Variante; ein neuerer, automatisch gesicherter Stand steht in
    /// [`wiederherstellbar`](Self::wiederherstellbar).
    pub fn oeffnen(ordner: &Path) -> Result<Sitzung, String> {
        let speicher = Projektspeicher::oeffnen(ordner).map_err(fehler)?;
        speicher.sperren(PROGRAMM).map_err(fehler)?;
        let letzte = speicher.letzte_version().map_err(fehler)?;
        let mut hinweise = Vec::new();
        let (arbeitsstand, basis, basis_version, basis_inhalt, ausstehend) = match speicher.arbeitsstand_mit_inhalt() {
            Ok((arbeitsstand, arbeits_inhalt)) => {
                let (basis, basis_version, basis_inhalt, gleich_bytes) = match &letzte {
                    Some(v) if v.projekt == arbeits_inhalt && speicher.lager().hat(&v.projekt) => {
                        // Schnellpfad (sauberes Öffnen): `projekt.json` stimmt bytegleich mit der
                        // letzten Version überein -> nur einmal parsen und wiederverwenden.
                        (arbeitsstand.clone(), Some(v.nummer), Some(v.projekt.clone()), true)
                    }
                    Some(v) => (
                        speicher.version_laden(v.nummer).map_err(fehler)?,
                        Some(v.nummer),
                        Some(v.projekt.clone()),
                        false,
                    ),
                    None => (arbeitsstand.clone(), None, None, true),
                };
                let ausstehend = (!gleich_bytes && letzte.is_some() && arbeitsstand != basis).then(|| {
                    let zeit = std::fs::metadata(speicher.projektdatei())
                        .and_then(|m| m.modified())
                        .map(|t| zeit_relativ(&DateTime::<Local>::from(t).fixed_offset(), Local::now().date_naive()))
                        .unwrap_or_default();
                    let aenderungen = vergleiche(&basis, &arbeitsstand).iter().map(|a| a.to_string()).collect();
                    Ausstehend { projekt: arbeitsstand.clone(), info: Wiederherstellbar { zeit, aenderungen } }
                });
                (arbeitsstand, basis, basis_version, basis_inhalt, ausstehend)
            }
            Err(e @ projektstand::Fehler::FormatZuNeu(_)) => {
                // Niemals still auf eine ältere Version zurückfallen, wenn projekt.json aus
                // einem neueren Hauptformat stammt!
                return Err(fehler(e));
            }
            Err(e) => {
                // W13c: Ist `projekt.json` beschädigt, die neueste lesbare gesicherte Version
                // suchen, die kaputte Arbeitsdatei verlustfrei wegsichern und klar melden.
                let kandidaten = speicher.aktive_variante().ok().and_then(|v| speicher.zeitleiste(&v.name).ok());
                let mut gefunden: Option<(u32, Inhalt, Projekt)> = None;
                if let Some(zeitleiste) = kandidaten {
                    for v in zeitleiste {
                        if let Ok(p) = speicher.version_laden(v.nummer) {
                            gefunden = Some((v.nummer, v.projekt, p));
                            break;
                        }
                    }
                } else if let Some(v) = &letzte
                    && let Ok(p) = speicher.version_laden(v.nummer)
                {
                    gefunden = Some((v.nummer, v.projekt.clone(), p));
                }
                let Some((nr, inhalt, basis)) = gefunden else { return Err(fehler(e)) };
                let kaputt = freier_kaputt_pfad(&speicher.projektdatei());
                let _ = std::fs::rename(speicher.projektdatei(), &kaputt);
                let _ = speicher.arbeitsstand_schreiben(&basis);
                hinweise.push(format!(
                    "projekt.json war beschädigt und wurde als „{}“ gesichert – letzte intakte Version v{nr} geöffnet.",
                    kaputt.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()
                ));
                (basis.clone(), basis, Some(nr), Some(inhalt), None)
            }
        };
        let mut unbekannte = basis.unbekannte_eigene_geraete();
        if unbekannte.is_empty()
            && let Some(a) = &ausstehend
        {
            unbekannte = a.projekt.unbekannte_eigene_geraete();
        }
        if !unbekannte.is_empty() {
            let mut namen: Vec<String> = unbekannte.iter().map(|(k, _, art)| format!("„{art}“ auf {k}")).collect();
            namen.sort();
            namen.dedup();
            let vorschau = if namen.len() > 3 {
                format!("{} und {} weitere", namen[..3].join(", "), namen.len() - 3)
            } else {
                namen.join(", ")
            };
            hinweise.push(format!(
                "Unbekannte OSYNTH-Geräte ({vorschau}) laufen in Umgehung; ihre Einstellungen bleiben beim Speichern erhalten."
            ));
        }
        let mut s = Sitzung::mit(speicher, basis.clone(), basis, ausstehend);
        s.basis_version = basis_version;
        s.basis_inhalt = basis_inhalt;
        s.auf_platte = arbeitsstand;
        s.hinweise = hinweise;
        Ok(s)
    }

    fn mit(speicher: Projektspeicher, projekt: Projekt, basis: Projekt, ausstehend: Option<Ausstehend>) -> Sitzung {
        let zeit = crate::projektzeit::Projektzeit::neu(speicher.arbeitszeit());
        Sitzung {
            zeit,
            auf_platte: projekt.clone(),
            projekt,
            speicher,
            basis,
            basis_version: None,
            basis_inhalt: None,
            letzte_autosicherung: Instant::now(),
            ausstehend,
            verlauf: Mutex::new(VerlaufCache::default()),
            aenderungen_cache: Mutex::new(None),
            hinweise: Vec::new(),
            basis_gen: 1,
            platte_gen: 1,
        }
    }

    /// Hinweise vom Öffnen (z. B. unbekannte Geräte oder Wiederherstellung) einmalig abholen.
    pub fn hinweise_abholen(&mut self) -> Vec<String> {
        std::mem::take(&mut self.hinweise)
    }

    /// Aktuelle Hinweise ohne Leeren lesen (für Tests/Diagnose).
    pub fn hinweise(&self) -> &[String] {
        &self.hinweise
    }

    pub fn ordner(&self) -> &Path {
        self.speicher.ordner()
    }

    /// Für Werkzeuge, die mehr brauchen (Varianten, Prüfung, Sicherung).
    pub fn speicher(&self) -> &Projektspeicher {
        &self.speicher
    }

    // ------------------------------------------------------------ Versionen

    /// Version anlegen. `Ok(None)` = nichts geändert, keine Version. Mit `name` und ohne
    /// Änderung bekommt die letzte Version den Namen (`Ok(Some(n))` mit ihrer Nummer).
    pub fn speichern(&mut self, name: Option<&str>) -> Result<Option<u32>, String> {
        let hat_ausstehend = self.ausstehend.is_some();
        self.ausstehendes_sichern()?;
        let name = name.map(str::trim).filter(|n| !n.is_empty());
        if name.is_none() && !self.ungespeichert() {
            return Ok(None);
        }
        let basis_arg = if hat_ausstehend {
            None
        } else {
            self.basis_inhalt.as_ref().map(|i| (i, &self.basis))
        };
        let (ergebnis, version) = self
            .speicher
            .speichern_mit_basis(&self.projekt, basis_arg, name, None)
            .map_err(fehler)?;
        match (&ergebnis, version) {
            (Speicherergebnis::NeueVersion(_), Some(v)) => {
                let zusammenfassung = match (&v.notiz, v.vorgaenger) {
                    (Some(n), _) => Some(n.clone()),
                    (None, None) => Some("Erste Version".into()),
                    (None, Some(_))
                        if !hat_ausstehend
                            && v.vorgaenger == self.basis_version
                            && self.basis_inhalt.is_some() =>
                    {
                        // Vorgänger ist exakt `self.basis`: Zusammenfassung ohne Platten-I/O im RAM.
                        Some(zusammenfassen(&self.basis, &self.projekt))
                    }
                    _ => None,
                };
                self.basis_version = Some(v.nummer);
                self.basis_inhalt = Some(v.projekt.clone());
                self.basis_aktualisieren();
                self.verlauf_nach_neuer_version(v, zusammenfassung);
            }
            (Speicherergebnis::Benannt(_), Some(v)) => {
                self.basis_version = Some(v.nummer);
                self.basis_inhalt = Some(v.projekt.clone());
                self.basis_aktualisieren();
                self.verlauf_nach_umbenennung(v);
            }
            (_, Some(v)) => {
                self.basis_version = Some(v.nummer);
                self.basis_inhalt = Some(v.projekt.clone());
                self.basis_aktualisieren();
            }
            (_, None) => {
                let letzte = self.speicher.letzte_version().ok().flatten();
                self.basis_version = letzte.as_ref().map(|v| v.nummer);
                self.basis_inhalt = letzte.map(|v| v.projekt);
                self.basis_aktualisieren();
                self.verlauf_spitze_ungueltig();
            }
        }
        Ok(match ergebnis {
            Speicherergebnis::NeueVersion(n) | Speicherergebnis::Benannt(n) => Some(n),
            Speicherergebnis::Unveraendert(_) => None,
        })
    }

    pub fn ungespeichert(&self) -> bool {
        self.projekt != self.basis
    }

    pub fn basis_gen(&self) -> u64 {
        self.basis_gen
    }

    pub fn platte_gen(&self) -> u64 {
        self.platte_gen
    }

    pub fn platte_abweichend(&self) -> bool {
        self.ausstehend.is_none() && self.projekt != self.auf_platte
    }

    pub fn autosicherung_rest(&self) -> Duration {
        AUTOSICHERUNG_ABSTAND.saturating_sub(self.letzte_autosicherung.elapsed())
    }

    /// Neueste Version der aktiven Variante (lädt träge höchstens den Vorgänger der Spitze,
    /// niemals alle V historischen Versionen).
    pub fn aktuelle_version(&self) -> Option<VersionInfo> {
        let mut cache = self.verlauf.lock().unwrap_or_else(|e| e.into_inner());
        if !cache.spitze_geladen {
            cache.aktuell = self.spitze_laden(&mut cache.zusammenfassungen);
            cache.spitze_geladen = true;
        }
        let heute = Local::now().date_naive();
        cache.aktuell.as_ref().map(|v| v.info(heute))
    }

    /// Zeitleiste der aktiven Variante, neueste zuerst (erst bei Bedarf gestreamt mit höchstens
    /// zwei `Projekt`-Ständen gleichzeitig im Speicher).
    pub fn versionen(&self) -> Vec<VersionInfo> {
        let mut cache = self.verlauf.lock().unwrap_or_else(|e| e.into_inner());
        if cache.vollstaendig.is_none() {
            let liste = self.verlauf_laden(&mut cache.zusammenfassungen);
            cache.aktuell = liste.first().cloned();
            cache.spitze_geladen = true;
            cache.vollstaendig = Some(liste);
        }
        let heute = Local::now().date_naive();
        cache
            .vollstaendig
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .map(|v| v.info(heute))
            .collect()
    }

    /// Klartext seit der letzten Version („Tempo 120 → 128“ …).
    pub fn aenderungen(&self) -> Vec<String> {
        if self.projekt == self.basis {
            return Vec::new();
        }
        vergleiche(&self.basis, &self.projekt).iter().map(|a| a.to_string()).collect()
    }

    /// Wie [`aenderungen`](Self::aenderungen), aber für `(basis_gen, stand_gen)` zwischengespeichert,
    /// damit das Versions-Popup bei 60 FPS nicht jedes Bild neu vergleicht.
    pub fn aenderungen_gecacht(&self, stand_gen: Option<u64>) -> Vec<String> {
        let Some(sgen) = stand_gen else {
            return self.aenderungen();
        };
        let mut cache = self.aenderungen_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((bg, sg, ref liste)) = *cache
            && bg == self.basis_gen
            && sg == sgen
        {
            return liste.clone();
        }
        let liste = self.aenderungen();
        *cache = Some((self.basis_gen, sgen, liste.clone()));
        liste
    }

    /// Stand von Version `nummer` wird zur neuesten Version. Ungespeicherte Änderungen
    /// werden vorher automatisch als eigene Version gesichert.
    pub fn wiederherstellen(&mut self, nummer: u32) -> Result<(), String> {
        self.ausstehendes_sichern()?;
        self.speicher.version(nummer).map_err(fehler)?;
        // projekt.json = aktueller Stand, damit projektstand ihn vorher sichert
        self.speicher.arbeitsstand_schreiben(&self.projekt).map_err(fehler)?;
        self.speicher.wiederherstellen(nummer).map_err(fehler)?;
        self.projekt = self.speicher.arbeitsstand().map_err(fehler)?;
        let letzte = self.speicher.letzte_version().ok().flatten();
        self.basis_version = letzte.as_ref().map(|v| v.nummer);
        self.basis_inhalt = letzte.map(|v| v.projekt);
        self.basis_aktualisieren();
        self.verlauf_spitze_ungueltig();
        Ok(())
    }

    /// Verwirft alles seit der letzten Version (Schließen mit „Nicht sichern“).
    pub fn aenderungen_verwerfen(&mut self) -> Result<(), String> {
        self.projekt = self.basis.clone();
        self.ausstehend = None;
        self.speicher.arbeitsstand_schreiben(&self.projekt).map_err(fehler)?;
        self.auf_platte = self.projekt.clone();
        self.basis_gen = self.basis_gen.wrapping_add(1);
        self.platte_gen = self.platte_gen.wrapping_add(1);
        Ok(())
    }

    fn basis_aktualisieren(&mut self) {
        self.zeit_sichern();
        self.basis = self.projekt.clone();
        self.auf_platte = self.projekt.clone();
        self.basis_gen = self.basis_gen.wrapping_add(1);
        self.platte_gen = self.platte_gen.wrapping_add(1);
        self.letzte_autosicherung = Instant::now();
    }

    fn verlauf_spitze_ungueltig(&self) {
        let mut cache = self.verlauf.lock().unwrap_or_else(|e| e.into_inner());
        cache.spitze_geladen = false;
        cache.aktuell = None;
        cache.vollstaendig = None;
    }

    fn verlauf_nach_neuer_version(&self, version: Version, zusammenfassung: Option<String>) {
        let mut cache = self.verlauf.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(z) = zusammenfassung {
            cache.zusammenfassungen.insert(version.nummer, z.clone());
            let eintrag = VersionInfoRoh { version, zusammenfassung: z };
            if let Some(ref mut liste) = cache.vollstaendig {
                if liste.first().map(|x| x.version.nummer) == eintrag.version.vorgaenger {
                    liste.insert(0, eintrag.clone());
                } else {
                    cache.vollstaendig = None;
                }
            }
            cache.aktuell = Some(eintrag);
            cache.spitze_geladen = true;
        } else {
            cache.spitze_geladen = false;
            cache.aktuell = None;
            cache.vollstaendig = None;
        }
    }

    fn verlauf_nach_umbenennung(&self, version: Version) {
        let mut cache = self.verlauf.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref mut akt) = cache.aktuell
            && akt.version.nummer == version.nummer
        {
            akt.version.name = version.name.clone();
        }
        if let Some(ref mut liste) = cache.vollstaendig
            && let Some(erstes) = liste.first_mut()
            && erstes.version.nummer == version.nummer
        {
            erstes.version.name = version.name;
        }
    }

    fn spitze_laden(&self, zusammenfassungen: &mut HashMap<u32, String>) -> Option<VersionInfoRoh> {
        let version = self.speicher.letzte_version().ok()??;
        let zusammenfassung = if let Some(z) = zusammenfassungen.get(&version.nummer) {
            z.clone()
        } else {
            let z = match (&version.notiz, version.vorgaenger) {
                (Some(n), _) => n.clone(),
                (None, None) => "Erste Version".into(),
                (None, Some(v)) => {
                    let vorher = self.speicher.version_laden(v).ok();
                    let text = if self.basis_inhalt.as_ref() == Some(&version.projekt) {
                        vorher.as_ref().map(|a| zusammenfassen(a, &self.basis))
                    } else {
                        let jetzt = self.speicher.version_laden(version.nummer).ok();
                        match (vorher.as_ref(), jetzt.as_ref()) {
                            (Some(a), Some(b)) => Some(zusammenfassen(a, b)),
                            _ => None,
                        }
                    };
                    text.unwrap_or_else(|| "nicht lesbar".into())
                }
            };
            zusammenfassungen.insert(version.nummer, z.clone());
            z
        };
        Some(VersionInfoRoh { version, zusammenfassung })
    }

    fn verlauf_laden(&self, zusammenfassungen: &mut HashMap<u32, String>) -> Vec<VersionInfoRoh> {
        let Ok(variante) = self.speicher.aktive_variante() else { return Vec::new() };
        let Ok(zeitleiste) = self.speicher.zeitleiste(&variante.name) else { return Vec::new() };
        // Strömt über aufeinanderfolgende Paare (vorher, jetzt): es liegen höchstens 2 `Projekt`-
        // Stände gleichzeitig im Speicher statt aller V Versionen.
        let mut zwischen: Option<(u32, Option<Projekt>)> = None;
        let mut ergebnis = Vec::with_capacity(zeitleiste.len());
        for idx in 0..zeitleiste.len() {
            let version = &zeitleiste[idx];
            let zusammenfassung = if let Some(z) = zusammenfassungen.get(&version.nummer) {
                if zwischen.as_ref().is_some_and(|(nr, _)| Some(*nr) != version.vorgaenger) {
                    zwischen = None;
                }
                z.clone()
            } else {
                let z = match (&version.notiz, version.vorgaenger) {
                    (Some(n), _) => {
                        if zwischen.as_ref().is_some_and(|(nr, _)| Some(*nr) != version.vorgaenger) {
                            zwischen = None;
                        }
                        n.clone()
                    }
                    (None, None) => {
                        zwischen = None;
                        "Erste Version".into()
                    }
                    (None, Some(v)) => {
                        let jetzt_eigen: Option<Option<Projekt>> =
                            if zwischen.as_ref().is_some_and(|(nr, _)| *nr == version.nummer) {
                                Some(zwischen.take().unwrap().1)
                            } else if self.basis_inhalt.as_ref() == Some(&version.projekt) {
                                None
                            } else {
                                Some(self.speicher.projekt_laden(&version.projekt).ok())
                            };
                        let jetzt_ref: Option<&Projekt> = match &jetzt_eigen {
                            None => Some(&self.basis),
                            Some(opt) => opt.as_ref(),
                        };
                        let vorher = if let Some(v_eintrag) = zeitleiste.get(idx + 1)
                            && v_eintrag.nummer == v
                        {
                            self.speicher.projekt_laden(&v_eintrag.projekt).ok()
                        } else {
                            self.speicher.version_laden(v).ok()
                        };
                        let text = match (vorher.as_ref(), jetzt_ref) {
                            (Some(a), Some(b)) => zusammenfassen(a, b),
                            _ => "nicht lesbar".into(),
                        };
                        drop(jetzt_eigen);
                        zwischen = Some((v, vorher));
                        text
                    }
                };
                zusammenfassungen.insert(version.nummer, z.clone());
                z
            };
            ergebnis.push(VersionInfoRoh { version: version.clone(), zusammenfassung });
        }
        ergebnis
    }

    /// Verlauf neu einlesen, z. B. nachdem ein Werkzeug über [`speicher`](Self::speicher)
    /// Varianten gewechselt hat. Speichern und Wiederherstellen tun das selbst.
    pub fn verlauf_auffrischen(&self) {
        *self.verlauf.lock().unwrap_or_else(|e| e.into_inner()) = VerlaufCache::default();
    }

    // ------------------------------------------------------------ Autosicherung

    /// Schreibt den Arbeitsstand, falls er sich seit dem letzten Schreiben geändert hat.
    /// Legt keine Version an. Solange ein wiederherstellbarer Stand aussteht, wird er nicht
    /// überschrieben (`Ok(false)`).
    pub fn autosichern(&mut self) -> Result<bool, String> {
        self.letzte_autosicherung = Instant::now();
        // die Projektzeit geht mit jedem Takt der Autosicherung auf die Platte, auch wenn sich
        // am Projekt nichts geändert hat
        self.zeit_sichern();
        if self.ausstehend.is_some() || self.projekt == self.auf_platte {
            return Ok(false);
        }
        self.speicher.arbeitsstand_schreiben(&self.projekt).map_err(fehler)?;
        self.auf_platte = self.projekt.clone();
        self.platte_gen = self.platte_gen.wrapping_add(1);
        Ok(true)
    }

    /// Seit der letzten Autosicherung (oder Version) ist [`AUTOSICHERUNG_ABSTAND`] vergangen.
    /// Die Oberfläche holt dann erst die Plugin-Zustände und ruft danach
    /// [`autosichern`](Self::autosichern) (OSY-51).
    pub fn autosicherung_faellig(&self) -> bool {
        self.letzte_autosicherung.elapsed() >= AUTOSICHERUNG_ABSTAND
    }

    /// Für Tests: die nächste Autosicherung sofort fällig machen, statt 30 s zu warten.
    #[doc(hidden)]
    pub fn autosicherung_faellig_machen(&mut self) {
        self.letzte_autosicherung = Instant::now().checked_sub(AUTOSICHERUNG_ABSTAND).unwrap_or_else(Instant::now);
    }

    /// [`autosichern`](Self::autosichern), höchstens alle [`AUTOSICHERUNG_ABSTAND`].
    /// Billig genug für jedes Bild.
    pub fn autosichern_wenn_faellig(&mut self) -> Result<bool, String> {
        if self.letzte_autosicherung.elapsed() < AUTOSICHERUNG_ABSTAND {
            return Ok(false);
        }
        self.autosichern()
    }

    /// Ein automatisch gesicherter Stand, der neuer ist als die letzte Version (meist nach
    /// einem Absturz). Die Oberfläche fragt: „Ungesicherte Änderungen von heute 21:14
    /// wiederherstellen?“
    pub fn wiederherstellbar(&self) -> Option<Wiederherstellbar> {
        self.ausstehend.as_ref().map(|a| a.info.clone())
    }

    /// Holt den automatisch gesicherten Stand in die Sitzung (danach: ungespeichert).
    pub fn autosicherung_uebernehmen(&mut self) {
        if let Some(a) = self.ausstehend.take() {
            self.projekt = a.projekt;
            self.auf_platte = self.projekt.clone();
            self.basis_gen = self.basis_gen.wrapping_add(1);
            self.platte_gen = self.platte_gen.wrapping_add(1);
        }
    }

    /// Wirft den automatisch gesicherten Stand weg.
    pub fn autosicherung_verwerfen(&mut self) -> Result<(), String> {
        if self.ausstehend.take().is_some() {
            self.speicher.arbeitsstand_schreiben(&self.projekt).map_err(fehler)?;
            self.auf_platte = self.projekt.clone();
            self.platte_gen = self.platte_gen.wrapping_add(1);
        }
        Ok(())
    }

    /// Beim Beenden (OSY-18): ungesicherte Änderungen werden still zur Version `name`; sonst
    /// wird nur `projekt.json` auf den aktuellen Stand gebracht (z. B. nach Rückgängig über
    /// eine Autosicherung hinweg), damit beim nächsten Start keine Wiederherstellen-Frage kommt.
    /// Ein noch nicht entschiedener automatischer Stand bleibt unangetastet: Die Frage kommt
    /// dann beim nächsten Start wieder. `Ok(Some(n))` = Version n angelegt.
    pub fn beim_beenden(&mut self, name: &str) -> Result<Option<u32>, String> {
        if self.ungespeichert() {
            return self.speichern(Some(name));
        }
        self.autosichern().map(|_| None)
    }

    /// Nicht entschiedener automatisch gesicherter Stand → als eigene Version ablegen,
    /// bevor etwas Neues gespeichert wird.
    fn ausstehendes_sichern(&mut self) -> Result<(), String> {
        let Some(a) = self.ausstehend.take() else { return Ok(()) };
        self.speicher
            .speichern_mit_notiz(&a.projekt, None, Some(format!("automatisch gesichert ({})", a.info.zeit)))
            .map_err(fehler)?;
        self.basis_version = None;
        self.basis_inhalt = None;
        self.verlauf_spitze_ungueltig();
        Ok(())
    }

    // ------------------------------------------------------------ Projektzeit

    /// Einmal je Bild: Projektzeit weiterzählen (OSY-107). `taetig`: In diesem Bild gab es eine
    /// Eingabe, oder es läuft oder klingt etwas (siehe `projektzeit.rs`).
    pub fn zeit_tick(&mut self, jetzt: Instant, taetig: bool) {
        self.zeit.tick(jetzt, taetig);
    }

    /// Projektzeit in ganzen Sekunden: geöffnet und gearbeitet.
    pub fn projektzeit(&self) -> projektstand::Arbeitszeit {
        self.zeit.stand()
    }

    /// Zählt „Gearbeitet“ gerade weiter?
    pub fn zeit_arbeitet(&self, jetzt: Instant) -> bool {
        self.zeit.arbeitet(jetzt)
    }

    /// Projektzeit in den Projektordner schreiben (nur wenn sich die Sekunden geändert haben).
    /// Ein Fehler hier darf kein Speichern aufhalten: Er wird gemeldet und beim nächsten Mal
    /// wieder versucht.
    pub fn zeit_sichern(&self) {
        if let Err(e) = self.speicher.arbeitszeit_schreiben(self.zeit.stand()) {
            eprintln!("osynth: Projektzeit nicht geschrieben: {e}");
        }
    }

    // ------------------------------------------------------------ Samples

    /// Kopiert ein Sample ins Projekt (nach Inhalt, gleiche Datei belegt einmal Platz) und
    /// liest Dauer, Abtastrate und Kanäle (WAV, FLAC, AIFF, MP3, OGG Vorbis). Fügt keinen
    /// Clip ein; dafür gibt es [`ImportInfo::audioclip`].
    pub fn sample_importieren(&mut self, datei: &Path) -> Result<ImportInfo, String> {
        let gelesen = audio::lesen(datei)?;
        let sample = self.speicher.sample_uebernehmen(datei).map_err(fehler)?;
        let dateiname = datei.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let tempo_vorschlag = tempo::vorschlag(&dateiname, gelesen.dauer_s());
        let modus_vorschlag = osynth_stretch::modus_vorschlag(&gelesen.anfang, gelesen.abtastrate);
        Ok(ImportInfo {
            sample,
            dauer_s: gelesen.dauer_s(),
            abtastrate: gelesen.abtastrate,
            kanaele: gelesen.kanaele,
            tempo_vorschlag,
            modus_vorschlag,
        })
    }

    pub fn sample_pfad(&self, s: &SampleVerweis) -> PathBuf {
        self.speicher.sample_pfad(s)
    }

    /// Länge eines Samples im Projekt in Sekunden, für alle Formate des Imports (OSY-19:
    /// vorher nur WAV, alles andere wurde 4 s lang).
    pub fn sample_dauer(&self, s: &SampleVerweis) -> Result<f64, String> {
        audio_dauer(&self.sample_pfad(s))
    }

    /// Für die Engine: löst Sample-Verweise zu Dateien im Projekt auf und liefert die
    /// abgelegten Plugin-Zustände (`Plugin::zustand`), mit denen die Plugins starten.
    pub fn sample_quelle(&self) -> Box<dyn osynth_engine::SampleQuelle> {
        Box::new(ProjektQuelle { lager: self.speicher.lager().clone() })
    }

    // ------------------------------------------------------------ Plugin-Zustände

    /// Legt den Zustand eines Plugins im Projekt ab und trägt ihn beim Plugin ein.
    /// `plugin_id` ist die ID der Instanz (`Plugin::id`, „plugin-3f9a…“), nicht die CLAP-
    /// oder VST3-Klassen-ID.
    pub fn zustand_ablegen(&mut self, plugin_id: &str, bytes: &[u8]) -> Result<(), String> {
        let plugin = self
            .projekt
            .kanaele_mut()
            .flat_map(|k| k.geraete.iter_mut())
            .find(|g| g.id == plugin_id)
            .ok_or_else(|| format!("Ein Plugin ‚{plugin_id}‘ gibt es in diesem Projekt nicht"))?;
        let inhalt = self.speicher.zustand_ablegen(bytes).map_err(fehler)?;
        plugin.zustand = Some(inhalt);
        Ok(())
    }

    pub fn zustand_laden(&self, inhalt: &Inhalt) -> Result<Vec<u8>, String> {
        self.speicher.zustand_laden(inhalt).map_err(fehler)
    }
}

/// Quelle der Engine für ein geöffnetes Projekt: Samples und Plugin-Zustände aus dem
/// Objektlager. OSY-51: Vorher war das eine Closure, die nur `pfad` kannte; `zustand` fiel auf
/// den Standard (`None`) zurück, und jedes Plugin startete mit seinem Init-Zustand.
struct ProjektQuelle {
    lager: projektstand::inhalt::Objektlager,
}

impl osynth_engine::SampleQuelle for ProjektQuelle {
    fn pfad(&self, s: &SampleVerweis) -> PathBuf {
        self.lager.pfad(&s.inhalt)
    }

    fn zustand(&self, inhalt: &Inhalt) -> Option<Vec<u8>> {
        match self.lager.lesen(inhalt) {
            Ok(b) => Some(b),
            Err(e) => {
                eprintln!("osynth: Plugin-Zustand {} nicht lesbar: {e}", inhalt.kurz());
                None
            }
        }
    }
}

impl Drop for Sitzung {
    fn drop(&mut self) {
        // Projektzeit bis zum Schließen festhalten, solange die Sperre noch gilt
        self.zeit_sichern();
        self.speicher.freigeben();
    }
}

// ---------------------------------------------------------------------------
// Ordner
// ---------------------------------------------------------------------------

/// Wo neue Projekte hinkommen: `~/Musik/OSYNTH`, oder `~/Music/OSYNTH`, wenn es nur `~/Music`
/// gibt (sonst der XDG-Musikordner, sonst `~/Musik`).
pub fn standard_ordner() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let xdg = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).ok();
    standard_ordner_in(&home, xdg.as_deref())
}

/// [`standard_ordner`] für ein bestimmtes Home und den Inhalt von `user-dirs.dirs`.
pub fn standard_ordner_in(home: &Path, user_dirs: Option<&str>) -> PathBuf {
    for name in ["Musik", "Music"] {
        if home.join(name).is_dir() {
            return home.join(name).join("OSYNTH");
        }
    }
    let xdg = user_dirs.and_then(|t| {
        t.lines().find_map(|z| {
            let wert = z.trim().strip_prefix("XDG_MUSIC_DIR=")?.trim_matches('"');
            let pfad = wert.replace("$HOME", &home.to_string_lossy());
            (pfad != home.to_string_lossy()).then(|| PathBuf::from(pfad))
        })
    });
    xdg.unwrap_or_else(|| home.join("Musik")).join("OSYNTH")
}

/// Freier Ordner für ein neues Projekt: `<standard_ordner>/<Titel>`, bei Bedarf
/// „Titel 2“, „Titel 3“ … Zeichen, die in Dateinamen stören, werden ersetzt.
pub fn neuer_projektordner(titel: &str) -> PathBuf {
    neuer_projektordner_in(&standard_ordner(), titel)
}

pub fn neuer_projektordner_in(wurzel: &Path, titel: &str) -> PathBuf {
    let sauber: String = titel
        .trim()
        .chars()
        .map(|c| if c == '/' || c == '\0' || c.is_control() { '-' } else { c })
        .collect();
    let sauber = sauber.trim_start_matches('.').trim();
    let name = if sauber.is_empty() { "Neues Projekt" } else { sauber };
    let frei = |p: &Path| !p.exists() || std::fs::read_dir(p).map(|mut d| d.next().is_none()).unwrap_or(false);
    let erster = wurzel.join(name);
    if frei(&erster) {
        return erster;
    }
    (2..)
        .map(|n| wurzel.join(format!("{name} {n}")))
        .find(|p| frei(p))
        .expect("irgendwann ist ein Name frei")
}

// ---------------------------------------------------------------------------
// Zuletzt geöffnet (Projektmenü)
// ---------------------------------------------------------------------------

const ZULETZT_MAX: usize = 12;

fn zuletzt_datei() -> PathBuf {
    let basis = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    basis.join("osynth").join("zuletzt.json")
}

/// Zuletzt geöffnete Projekte, neuestes zuerst, nur solche, die es noch gibt.
pub fn zuletzt() -> Vec<PathBuf> {
    zuletzt_in(&zuletzt_datei())
}

/// Merkt sich ein Projekt für „Zuletzt“ (nach Neu/Öffnen aufrufen).
pub fn zuletzt_merken(ordner: &Path) -> Result<(), String> {
    zuletzt_merken_in(&zuletzt_datei(), ordner)
}

pub fn zuletzt_in(datei: &Path) -> Vec<PathBuf> {
    let liste: Vec<PathBuf> = std::fs::read(datei)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    liste.into_iter().filter(|p| p.join("verlauf").is_dir()).collect()
}

fn freier_kaputt_pfad(projektdatei: &Path) -> PathBuf {
    let basis = projektdatei.with_extension("json.kaputt");
    if std::fs::symlink_metadata(&basis).is_err() {
        return basis;
    }
    let stempel = Local::now().format("%Y%m%d-%H%M%S");
    let mit_zeit = projektdatei.with_extension(format!("json.kaputt.{stempel}"));
    if std::fs::symlink_metadata(&mit_zeit).is_err() {
        return mit_zeit;
    }
    for n in 2..1000u32 {
        let p = projektdatei.with_extension(format!("json.kaputt.{stempel}-{n}"));
        if std::fs::symlink_metadata(&p).is_err() {
            return p;
        }
    }
    mit_zeit
}

pub fn zuletzt_merken_in(datei: &Path, ordner: &Path) -> Result<(), String> {
    let ordner = std::fs::canonicalize(ordner).unwrap_or_else(|_| ordner.to_path_buf());
    let mut liste = zuletzt_in(datei);
    liste.retain(|p| *p != ordner);
    liste.insert(0, ordner);
    liste.truncate(ZULETZT_MAX);
    if let Some(o) = datei.parent() {
        std::fs::create_dir_all(o).map_err(fehler)?;
    }
    let bytes = serde_json::to_vec_pretty(&liste).map_err(fehler)?;
    let tmp = datei.with_extension(format!("tmp-{}-{}", std::process::id(), Local::now().timestamp_subsec_nanos()));
    let res = (|| -> std::io::Result<()> {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, datei)
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res.map_err(fehler)
}

// ---------------------------------------------------------------------------
// Tempo-Vorschlag
// ---------------------------------------------------------------------------

/// Tempo-Vorschlag beim Import.
///
/// 1. **„bpm“ im Namen**: Zahl direkt davor oder danach („Drums_128bpm“, „loop 120 BPM“,
///    „BPM-92“, „87,5bpm“), 40–300 BPM. Gilt immer.
/// 2. **Freistehende Zahl** („Loop_90_Am“, „Beat 124“): genau eine Zahl 60–200 zwischen
///    Trennzeichen. Gilt nur, wenn das Sample mindestens einen Takt (4/4) lang ist und
///    ungefähr auf ganze Schläge aufgeht (±5 %) – sonst ist die Zahl eher eine Nummer.
/// 3. **Aus der Länge**: ganze Takte (1, 2, 4, 8, 16, 32 in 4/4) bei einem ganzzahligen
///    Tempo von 70–180 BPM (±0,005 BPM – exportierte Loops treffen das auf ein Frame
///    genau, zufällige Längen fast nie). Mehrere Treffer: das Tempo, das 120 am nächsten
///    liegt, bei Gleichstand das langsamere.
pub mod tempo {
    pub fn vorschlag(dateiname: &str, dauer_s: f64) -> Option<f64> {
        if let Some(t) = aus_bpm(dateiname) {
            return Some(t);
        }
        if let Some(t) = freistehend(dateiname)
            && passt_zur_laenge(t, dauer_s)
        {
            return Some(t);
        }
        aus_laenge(dauer_s)
    }

    fn zahl_vor(text: &[char], ende: usize) -> Option<f64> {
        let mut i = ende;
        while i > 0 && matches!(text[i - 1], ' ' | '_' | '-' | '.') {
            i -= 1;
        }
        let bis = i;
        while i > 0 && (text[i - 1].is_ascii_digit() || matches!(text[i - 1], ',' | '.')) {
            i -= 1;
        }
        while i < bis && !text[i].is_ascii_digit() {
            i += 1;
        }
        if i == bis || (i > 0 && text[i - 1].is_alphabetic()) {
            return None;
        }
        text[i..bis].iter().collect::<String>().replace(',', ".").trim_matches('.').parse().ok()
    }

    fn zahl_nach(text: &[char], start: usize) -> Option<f64> {
        let mut i = start;
        while i < text.len() && matches!(text[i], ' ' | '_' | '-' | '.' | ':' | '=') {
            i += 1;
        }
        let von = i;
        while i < text.len() && (text[i].is_ascii_digit() || matches!(text[i], ',' | '.')) {
            i += 1;
        }
        if i == von || (i < text.len() && text[i].is_alphabetic()) {
            return None;
        }
        text[von..i].iter().collect::<String>().replace(',', ".").trim_matches('.').parse().ok()
    }

    pub fn aus_bpm(name: &str) -> Option<f64> {
        let klein: Vec<char> = name.to_lowercase().chars().collect();
        let mut i = 0;
        while i + 3 <= klein.len() {
            if klein[i..i + 3] == ['b', 'p', 'm'] {
                let t = zahl_vor(&klein, i).or_else(|| zahl_nach(&klein, i + 3));
                if let Some(t) = t.filter(|t| (40.0..=300.0).contains(t)) {
                    return Some(t);
                }
            }
            i += 1;
        }
        None
    }

    pub fn freistehend(name: &str) -> Option<f64> {
        let kandidaten: Vec<f64> = name
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()))
            .filter_map(|t| t.parse::<f64>().ok())
            .filter(|t| (60.0..=200.0).contains(t))
            .collect();
        (kandidaten.len() == 1).then(|| kandidaten[0])
    }

    fn passt_zur_laenge(tempo: f64, dauer_s: f64) -> bool {
        let schlaege = dauer_s * tempo / 60.0;
        schlaege >= 4.0 - 0.2 && (schlaege - schlaege.round()).abs() <= 0.05
    }

    pub fn aus_laenge(dauer_s: f64) -> Option<f64> {
        if !(dauer_s.is_finite() && dauer_s > 0.0) {
            return None;
        }
        let mut treffer: Vec<f64> = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0]
            .iter()
            .map(|takte| takte * 4.0 * 60.0 / dauer_s)
            .filter(|t| (70.0..=180.0).contains(t) && (t - t.round()).abs() <= 0.005)
            .map(f64::round)
            .collect();
        treffer.sort_by(|a, b| (a - 120.0).abs().total_cmp(&(b - 120.0).abs()).then(a.total_cmp(b)));
        treffer.first().copied()
    }
}

// ---------------------------------------------------------------------------
// Audio lesen (symphonia)
// ---------------------------------------------------------------------------

/// Länge einer Audiodatei in Sekunden (WAV, FLAC, AIFF, MP3, OGG). Liest die Länge aus dem
/// Kopf; fehlt sie dort (MP3 ohne Xing-Kopf), zählt sie die Pakete, ohne zu dekodieren.
pub fn audio_dauer(datei: &Path) -> Result<f64, String> {
    audio::dauer(datei)
}

mod audio {
    use super::*;
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
    use symphonia::core::errors::Error;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    /// Für den Modus-Vorschlag reichen die ersten Sekunden.
    const ANALYSE_S: f64 = 30.0;
    const MAX_AUDIO_SAMPLE_RATE: u32 = 768_000;
    const MAX_AUDIO_CHANNELS: usize = 64;
    const MAX_AUDIO_FRAMES: usize = 120_000_000;
    const MAX_AUDIO_SAMPLES: usize = MAX_AUDIO_FRAMES * 2;
    const MAX_ANALYSE_FRAMES: usize = 30 * 192_000;

    pub(super) fn sample_puffer_bereiten<'a>(
        puf: &'a mut Option<SampleBuffer<f32>>,
        b: &symphonia::core::audio::AudioBufferRef<'_>,
        k: usize,
    ) -> Result<&'a mut SampleBuffer<f32>, String> {
        let spec = *b.spec();
        let benoetigte_frames = b.capacity().max(b.frames());
        if benoetigte_frames > MAX_AUDIO_FRAMES {
            return Err(format!("Audioblock überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames"));
        }
        let benoetigte_samples = benoetigte_frames
            .checked_mul(k)
            .filter(|&n| n <= MAX_AUDIO_SAMPLES)
            .ok_or_else(|| "Audiopuffergröße überschreitet das Limit".to_string())?;
        if puf.as_ref().is_none_or(|pb| pb.capacity() < benoetigte_samples) {
            *puf = Some(SampleBuffer::new(benoetigte_frames as u64, spec));
        }
        Ok(puf.as_mut().unwrap())
    }

    pub struct Gelesen {
        pub abtastrate: u32,
        pub kanaele: u16,
        pub frames: u64,
        /// höchstens die ersten 30 s, Stereo (Mono verdoppelt)
        pub anfang: osynth_stretch::Stereo,
    }

    impl Gelesen {
        pub fn dauer_s(&self) -> f64 {
            self.frames as f64 / self.abtastrate.max(1) as f64
        }
    }

    /// `numSampleFrames` aus dem COMM-Block einer AIFF/AIFC-Datei.
    pub fn aiff_frames(datei: &Path) -> Option<u64> {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = File::open(datei).ok()?;
        let mut kopf = [0u8; 12];
        f.read_exact(&mut kopf).ok()?;
        if &kopf[0..4] != b"FORM" || !(&kopf[8..12] == b"AIFF" || &kopf[8..12] == b"AIFC") {
            return None;
        }
        for _ in 0..64 {
            let mut c = [0u8; 8];
            f.read_exact(&mut c).ok()?;
            let laenge = u32::from_be_bytes([c[4], c[5], c[6], c[7]]) as i64;
            if &c[0..4] == b"COMM" {
                let mut comm = [0u8; 6];
                f.read_exact(&mut comm).ok()?;
                return Some(u32::from_be_bytes([comm[2], comm[3], comm[4], comm[5]]) as u64);
            }
            f.seek(SeekFrom::Current(laenge + (laenge & 1))).ok()?;
        }
        None
    }

    fn oeffnen(datei: &Path) -> Result<Box<dyn symphonia::core::formats::FormatReader>, String> {
        let name = datei.display();
        let f = File::open(datei).map_err(|e| format!("‚{name}‘ lässt sich nicht öffnen: {e}"))?;
        let mss = MediaSourceStream::new(Box::new(f), Default::default());
        let mut hint = Hint::new();
        if let Some(e) = datei.extension().and_then(|e| e.to_str()) {
            hint.with_extension(e);
        }
        let opts = FormatOptions { enable_gapless: true, ..Default::default() };
        Ok(symphonia::default::get_probe()
            .format(&hint, mss, &opts, &MetadataOptions::default())
            .map_err(|_| format!("‚{name}‘ ist keine lesbare Audiodatei (WAV, FLAC, AIFF, MP3 oder OGG)"))?
            .format)
    }

    pub fn dauer(datei: &Path) -> Result<f64, String> {
        let name = datei.display();
        let mut format = oeffnen(datei)?;
        let spur = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| format!("‚{name}‘ enthält keine Audiospur"))?;
        let spur_id = spur.id;
        let params = spur.codec_params.clone();
        let rate = params
            .sample_rate
            .filter(|&r| r > 0 && r <= MAX_AUDIO_SAMPLE_RATE)
            .ok_or_else(|| format!("‚{name}‘: Abtastrate ungültig oder unbekannt"))?;
        if let Some(n) = aiff_frames(datei).or(params.n_frames) {
            return Ok(n as f64 / rate as f64);
        }
        // Länge nicht im Kopf: Pakete zählen (ohne Dekodieren)
        let mut summe = 0u64;
        loop {
            match format.next_packet() {
                Ok(p) if p.track_id() == spur_id => {
                    summe = summe.saturating_add(p.dur);
                    if summe > MAX_AUDIO_FRAMES as u64 {
                        return Err(format!("‚{name}‘: Datei überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames"));
                    }
                }
                Ok(_) => {}
                Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
                Err(Error::ResetRequired) => break,
                Err(e) => return Err(format!("‚{name}‘ ist beschädigt: {e}")),
            }
        }
        Ok(match params.time_base {
            Some(tb) => {
                let t = tb.calc_time(summe);
                t.seconds as f64 + t.frac
            }
            None => summe as f64 / rate as f64,
        })
    }

    pub fn lesen(datei: &Path) -> Result<Gelesen, String> {
        let name = datei.display();
        let f = File::open(datei).map_err(|e| format!("‚{name}‘ lässt sich nicht öffnen: {e}"))?;
        let mss = MediaSourceStream::new(Box::new(f), Default::default());
        let mut hint = Hint::new();
        if let Some(e) = datei.extension().and_then(|e| e.to_str()) {
            hint.with_extension(e);
        }
        let opts = FormatOptions { enable_gapless: true, ..Default::default() };
        let mut format = symphonia::default::get_probe()
            .format(&hint, mss, &opts, &MetadataOptions::default())
            .map_err(|_| format!("‚{name}‘ ist keine lesbare Audiodatei (WAV, FLAC, AIFF, MP3 oder OGG)"))?
            .format;
        let spur = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| format!("‚{name}‘ enthält keine Audiospur"))?;
        let spur_id = spur.id;
        let params = spur.codec_params.clone();
        if let Some(r) = params.sample_rate
            && (r == 0 || r > MAX_AUDIO_SAMPLE_RATE)
        {
            return Err(format!("‚{name}‘: Abtastrate {r} Hz außerhalb des gültigen Bereichs"));
        }
        if let Some(c) = params.channels
            && (c.count() == 0 || c.count() > MAX_AUDIO_CHANNELS)
        {
            return Err(format!("‚{name}‘: Kanalanzahl {} außerhalb des gültigen Bereichs", c.count()));
        }
        if let Some(n) = params.n_frames
            && n > MAX_AUDIO_FRAMES as u64
        {
            return Err(format!("‚{name}‘: Datei überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames"));
        }
        let mut decoder = symphonia::default::get_codecs()
            .make(&params, &DecoderOptions::default())
            .map_err(|_| format!("‚{name}‘: dieses Audioformat wird nicht unterstützt"))?;

        let mut abtastrate = params.sample_rate.unwrap_or(0);
        let mut kanaele = params.channels.map(|c| c.count() as u16).unwrap_or(0);
        let analyse_frames = |rate: u32| ((ANALYSE_S * rate as f64) as usize).min(MAX_ANALYSE_FRAMES);
        let mut anfang: osynth_stretch::Stereo = [Vec::new(), Vec::new()];
        let mut frames = 0u64;
        let mut puffer: Option<SampleBuffer<f32>> = None;
        loop {
            let paket = match format.next_packet() {
                Ok(p) => p,
                Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
                Err(Error::ResetRequired) => break,
                Err(e) => return Err(format!("‚{name}‘ ist beschädigt: {e}")),
            };
            if paket.track_id() != spur_id {
                continue;
            }
            let block = match decoder.decode(&paket) {
                Ok(b) => b,
                Err(Error::DecodeError(_)) => continue,
                Err(e) => return Err(format!("‚{name}‘ ist beschädigt: {e}")),
            };
            let spec = *block.spec();
            if spec.rate == 0 || spec.rate > MAX_AUDIO_SAMPLE_RATE {
                return Err(format!("‚{name}‘: Abtastrate {} Hz außerhalb des gültigen Bereichs", spec.rate));
            }
            let k = spec.channels.count();
            if k == 0 || k > MAX_AUDIO_CHANNELS {
                return Err(format!("‚{name}‘: Kanalanzahl {k} außerhalb des gültigen Bereichs"));
            }
            abtastrate = spec.rate;
            kanaele = k as u16;
            let n = block.frames();
            if n == 0 {
                continue;
            }
            frames = frames.saturating_add(n as u64);
            if frames > MAX_AUDIO_FRAMES as u64 {
                return Err(format!("‚{name}‘: Datei überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames"));
            }
            let ziel = analyse_frames(abtastrate);
            if anfang[0].len() < ziel {
                let pb = sample_puffer_bereiten(&mut puffer, &block, k).map_err(|e| format!("‚{name}‘: {e}"))?;
                pb.copy_interleaved_ref(block);
                for frame in pb.samples().chunks_exact(k) {
                    if anfang[0].len() >= ziel {
                        break;
                    }
                    anfang[0].push(frame[0]);
                    anfang[1].push(*frame.get(1).unwrap_or(&frame[0]));
                }
            } else if params.n_frames.is_some() {
                break; // Länge steht im Kopf, Rest muss nicht gelesen werden
            }
        }
        // Steht die Länge im Kopf, gilt sie (dann wurde nach 30 s nicht weitergelesen).
        if let Some(n) = params.n_frames {
            frames = n;
        }
        // symphonia 0.5.5 rechnet bei AIFF die 8 Kopfbytes des SSND-Blocks als Audio mit
        // (2 Frames zu viel bei 16 Bit Stereo). Die Wahrheit steht im COMM-Block.
        if let Some(n) = aiff_frames(datei) {
            frames = n;
        }
        if frames > MAX_AUDIO_FRAMES as u64 {
            return Err(format!("‚{name}‘: Datei überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames"));
        }
        if abtastrate == 0 || abtastrate > MAX_AUDIO_SAMPLE_RATE || kanaele == 0 || (kanaele as usize) > MAX_AUDIO_CHANNELS {
            return Err(format!("‚{name}‘: Abtastrate oder Kanäle unbekannt"));
        }
        Ok(Gelesen { abtastrate, kanaele, frames, anfang })
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{ClipInhalt, PluginFormat, SpurArt};
    use std::process::Command;

    fn material(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../material").join(name)
    }

    /// 16-Bit-WAV schreiben (Stereo).
    fn wav(pfad: &Path, rate: u32, frames: usize, f: impl Fn(usize) -> (f32, f32)) {
        let mut d = Vec::new();
        let n = frames as u32;
        d.extend_from_slice(b"RIFF");
        d.extend_from_slice(&(36 + n * 4).to_le_bytes());
        d.extend_from_slice(b"WAVEfmt ");
        d.extend_from_slice(&16u32.to_le_bytes());
        d.extend_from_slice(&1u16.to_le_bytes());
        d.extend_from_slice(&2u16.to_le_bytes());
        d.extend_from_slice(&rate.to_le_bytes());
        d.extend_from_slice(&(rate * 4).to_le_bytes());
        d.extend_from_slice(&4u16.to_le_bytes());
        d.extend_from_slice(&16u16.to_le_bytes());
        d.extend_from_slice(b"data");
        d.extend_from_slice(&(n * 4).to_le_bytes());
        for i in 0..frames {
            let (l, r) = f(i);
            d.extend_from_slice(&((l.clamp(-1.0, 1.0) * 32000.0) as i16).to_le_bytes());
            d.extend_from_slice(&((r.clamp(-1.0, 1.0) * 32000.0) as i16).to_le_bytes());
        }
        std::fs::write(pfad, d).unwrap();
    }

    #[test]
    fn neu_speichern_und_versionen() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("Nachtfahrt");
        let mut s = Sitzung::neu(&ordner, "Nachtfahrt").unwrap();
        assert_eq!(s.ordner(), ordner);
        assert_eq!(s.projekt.titel, "Nachtfahrt");
        assert!(!s.ungespeichert());
        assert_eq!(s.speichern(None).unwrap(), None, "keine leere Version");
        assert!(s.versionen().is_empty());
        assert!(s.aktuelle_version().is_none());

        s.projekt.tempo = 128.0;
        s.projekt.spur_hinzufuegen("Drums", SpurArt::Audio);
        assert!(s.ungespeichert());
        assert_eq!(s.aenderungen(), ["Tempo 120 → 128", "Spur ‚Drums‘ neu"]);
        assert_eq!(s.speichern(None).unwrap(), Some(1));
        assert!(!s.ungespeichert());
        assert!(s.aenderungen().is_empty());
        assert_eq!(s.speichern(None).unwrap(), None);

        s.projekt.spuren[0].kanal.lautstaerke_db = -6.0;
        s.projekt.spur_hinzufuegen("Bass", SpurArt::Midi);
        s.projekt.spur_hinzufuegen("Pad", SpurArt::Midi);
        assert_eq!(s.speichern(Some("Mixdown 1")).unwrap(), Some(2));
        let v = s.versionen();
        assert_eq!(v.iter().map(|v| v.nummer).collect::<Vec<_>>(), [2, 1], "neueste zuerst");
        assert_eq!(v[0].name.as_deref(), Some("Mixdown 1"));
        assert!(v[0].zeit.starts_with("heute "), "{}", v[0].zeit);
        assert_eq!(v[0].zeit.len(), "heute 21:14".len());
        assert_eq!(v[0].zusammenfassung, "Lautstärke ‚Drums‘ 0,0 dB → −6,0 dB · Spur ‚Bass‘ neu · 1 weitere");
        assert_eq!(v[1].zusammenfassung, "Erste Version");
        assert_eq!(v[0].variante, "Original");
        assert_eq!(s.aktuelle_version().unwrap(), v[0]);
        // Name ohne Änderung: benennt die letzte Version (wenn sie noch keinen hat)
        assert_eq!(s.speichern(Some("   ")).unwrap(), None);
        assert_eq!(s.speichern(Some("Final")).unwrap(), None, "Version 2 hat schon einen Namen");

        // Öffnen liefert den gespeicherten Stand
        let stand = s.projekt.clone();
        drop(s);
        let s = Sitzung::oeffnen(&ordner).unwrap();
        assert_eq!(s.projekt, stand);
        assert!(s.wiederherstellbar().is_none());
        assert!(!s.ungespeichert());
        assert_eq!(s.versionen().len(), 2);
    }

    #[test]
    fn wiederherstellen_sichert_vorher() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = Sitzung::neu(&tmp.path().join("P"), "P").unwrap();
        s.projekt.tempo = 100.0;
        s.speichern(None).unwrap();
        s.projekt.tempo = 110.0;
        s.speichern(None).unwrap();
        s.projekt.tempo = 115.0; // ungespeichert
        s.wiederherstellen(1).unwrap();
        assert_eq!(s.projekt.tempo, 100.0);
        assert!(!s.ungespeichert());
        let v = s.versionen();
        assert_eq!(v.iter().map(|v| v.nummer).collect::<Vec<_>>(), [4, 3, 2, 1]);
        assert_eq!(v[0].zusammenfassung, "wiederhergestellt aus Version 1");
        assert!(v[1].zusammenfassung.starts_with("automatisch gesichert vor: Wiederherstellen"));
        assert_eq!(s.speicher().version_laden(3).unwrap().tempo, 115.0, "nichts geht verloren");
        assert!(s.wiederherstellen(99).is_err());
    }

    #[test]
    fn autosicherung_nach_absturz() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("P");
        let mut s = Sitzung::neu(&ordner, "P").unwrap();
        s.projekt.spur_hinzufuegen("Drums", SpurArt::Audio);
        s.speichern(None).unwrap();
        assert!(!s.autosichern().unwrap(), "nichts zu tun");
        s.projekt.tempo = 97.5;
        assert!(!s.autosichern_wenn_faellig().unwrap(), "noch nicht fällig");
        assert!(s.autosichern().unwrap());
        assert_eq!(s.versionen().len(), 1, "Autosicherung legt keine Version an");
        drop(s); // „Absturz“: nichts gespeichert

        let mut s = Sitzung::oeffnen(&ordner).unwrap();
        assert_eq!(s.projekt.tempo, 120.0, "geöffnet wird die letzte Version");
        let w = s.wiederherstellbar().expect("Autosicherung wird angeboten");
        assert_eq!(w.aenderungen, ["Tempo 120 → 97,5"]);
        assert!(w.zeit.starts_with("heute "));
        // solange nicht entschieden, wird die Autosicherung nicht überschrieben
        s.projekt.titel = "anders".into();
        assert!(!s.autosichern().unwrap());
        s.projekt.titel = "P".into();
        s.autosicherung_uebernehmen();
        assert!(s.wiederherstellbar().is_none());
        assert_eq!(s.projekt.tempo, 97.5);
        assert!(s.ungespeichert());
        assert_eq!(s.speichern(None).unwrap(), Some(2));

        // verwerfen
        s.projekt.tempo = 80.0;
        s.autosichern().unwrap();
        drop(s);
        let mut s = Sitzung::oeffnen(&ordner).unwrap();
        assert!(s.wiederherstellbar().is_some());
        s.autosicherung_verwerfen().unwrap();
        drop(s);
        let s = Sitzung::oeffnen(&ordner).unwrap();
        assert!(s.wiederherstellbar().is_none());
        assert_eq!(s.projekt.tempo, 97.5);

        // nicht entschieden und einfach weitergespeichert: Autosicherung wird eigene Version
        let mut s = s;
        s.projekt.tempo = 70.0;
        s.autosichern().unwrap();
        drop(s);
        let mut s = Sitzung::oeffnen(&ordner).unwrap();
        s.projekt.tempo = 140.0;
        assert_eq!(s.speichern(None).unwrap(), Some(4));
        let v = s.versionen();
        assert!(v[1].zusammenfassung.starts_with("automatisch gesichert (heute "), "{}", v[1].zusammenfassung);
        assert_eq!(s.speicher().version_laden(3).unwrap().tempo, 70.0);
        assert_eq!(s.speicher().version_laden(4).unwrap().tempo, 140.0);
    }

    /// OSY-51: Die Quelle der Engine liefert die abgelegten Plugin-Zustände (vorher immer
    /// `None`, Plugins starteten nach dem Öffnen mit ihrem Init-Zustand).
    #[test]
    fn quelle_liefert_plugin_zustand() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("P");
        let mut s = Sitzung::neu(&ordner, "P").unwrap();
        let spur = s.projekt.spur_hinzufuegen("Synth", osynth_modell::SpurArt::Midi);
        let id = spur.kanal.plugin_hinzufuegen(osynth_modell::PluginFormat::Clap, "~/.clap/x.clap", "x", "X").id.clone();
        let bytes: Vec<u8> = (0..5000u32).map(|i| (i * 7 % 251) as u8).collect();
        s.zustand_ablegen(&id, &bytes).unwrap();
        s.speichern(None).unwrap();
        drop(s);
        let s = Sitzung::oeffnen(&ordner).unwrap();
        let inhalt = s.projekt.spuren[0].kanal.geraete[0].zustand.clone().expect("Zustand im Projekt");
        let quelle = s.sample_quelle();
        assert_eq!(quelle.zustand(&inhalt).as_deref(), Some(&bytes[..]), "Engine bekommt den Zustand");
        assert_eq!(quelle.zustand(&osynth_modell::Inhalt::von_bytes(b"gibt es nicht")), None);
    }

    #[test]
    fn beim_beenden_sichern() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("P");
        let mut s = Sitzung::neu(&ordner, "P").unwrap();
        // neues Projekt ohne Version, geändert: wird v1
        s.projekt.tempo = 101.0;
        assert_eq!(s.beim_beenden("Automatisch beim Beenden").unwrap(), Some(1));
        drop(s);
        let mut s = Sitzung::oeffnen(&ordner).unwrap();
        assert!(s.wiederherstellbar().is_none());
        assert_eq!(s.projekt.tempo, 101.0);
        assert_eq!(s.versionen()[0].name.as_deref(), Some("Automatisch beim Beenden"));

        // nichts geändert: keine Version
        assert_eq!(s.beim_beenden("Automatisch beim Beenden").unwrap(), None);
        assert_eq!(s.versionen().len(), 1);

        // geändert, automatisch gesichert, zurückgenommen: projekt.json wird zurückgeschrieben,
        // keine Wiederherstellen-Frage beim nächsten Start
        s.projekt.tempo = 90.0;
        assert!(s.autosichern().unwrap());
        s.projekt.tempo = 101.0;
        assert!(!s.ungespeichert());
        assert_eq!(s.beim_beenden("Automatisch beim Beenden").unwrap(), None);
        drop(s);
        let mut s = Sitzung::oeffnen(&ordner).unwrap();
        assert!(s.wiederherstellbar().is_none(), "keine Frage nach sauberem Beenden");
        assert_eq!(s.versionen().len(), 1);

        // unentschiedene Autosicherung (Absturz vorher) bleibt für die Frage beim nächsten Start
        s.projekt.tempo = 70.0;
        s.autosichern().unwrap();
        drop(s);
        let mut s = Sitzung::oeffnen(&ordner).unwrap();
        assert!(s.wiederherstellbar().is_some());
        assert_eq!(s.beim_beenden("Automatisch beim Beenden").unwrap(), None);
        drop(s);
        assert!(Sitzung::oeffnen(&ordner).unwrap().wiederherstellbar().is_some());
    }

    #[test]
    fn schliessen_ohne_sichern() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("P");
        let mut s = Sitzung::neu(&ordner, "P").unwrap();
        s.speichern(Some("leer")).unwrap();
        s.projekt.tempo = 90.0;
        s.autosichern().unwrap();
        s.aenderungen_verwerfen().unwrap();
        assert_eq!(s.projekt.tempo, 120.0);
        drop(s);
        assert!(Sitzung::oeffnen(&ordner).unwrap().wiederherstellbar().is_none());
    }

    #[test]
    fn zweites_programm_wird_abgewiesen() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("P");
        let s = Sitzung::neu(&ordner, "P").unwrap();
        let f = Sitzung::oeffnen(&ordner).err().expect("gesperrt");
        assert!(f.starts_with("Das Projekt ist gerade in „OSYNTH“ geöffnet"), "{f}");
        drop(s);
        assert!(Sitzung::oeffnen(&ordner).is_ok());
        assert!(Sitzung::oeffnen(&tmp.path().join("gibt-es-nicht")).is_err());
        assert!(Sitzung::neu(&ordner, "P").is_err(), "Ordner belegt");
    }

    #[test]
    fn sample_import_wav_und_material() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = Sitzung::neu(&tmp.path().join("P"), "P").unwrap();
        // 2 Takte bei 128 BPM, Name sagt es auch
        let datei = tmp.path().join("Drums_128bpm.wav");
        let frames = (2.0 * 4.0 * 60.0 / 128.0 * 44_100.0_f64).round() as usize;
        wav(&datei, 44_100, frames, |i| {
            let t = (i % 10_336) as f32 / 44_100.0;
            let x = (t * 2000.0).sin() * (-t * 40.0).exp();
            (x, x)
        });
        let info = s.sample_importieren(&datei).unwrap();
        assert_eq!(info.abtastrate, 44_100);
        assert_eq!(info.kanaele, 2);
        assert!((info.dauer_s - 3.75).abs() < 1e-4, "{}", info.dauer_s);
        assert_eq!(info.tempo_vorschlag, Some(128.0));
        assert_eq!(info.sample.datei, "Drums_128bpm.wav");
        let kopie = s.sample_pfad(&info.sample);
        assert!(kopie.starts_with(s.ordner()));
        assert_eq!(std::fs::read(&kopie).unwrap(), std::fs::read(&datei).unwrap());
        assert_eq!(s.sample_quelle().pfad(&info.sample), kopie);
        // Clip daraus: Länge 8 Schläge, Originaltempo gesetzt, Original darf weg
        let clip = info.audioclip();
        assert_eq!(clip.quell_tempo, Some(128.0));
        assert!((info.laenge_schlaege(100.0) - 8.0).abs() < 1e-3);
        s.projekt
            .spur_hinzufuegen("Drums", SpurArt::Audio)
            .clip_hinzufuegen("Drums", 0.0, 8.0, ClipInhalt::Audio(clip));
        std::fs::remove_file(&datei).unwrap();
        assert_eq!(s.speichern(None).unwrap(), Some(1));

        // echtes Material: Drums → Rhythmisch, Keys → Tonal, Tempo aus Name bzw. Länge
        let d = s.sample_importieren(&material("drums_120bpm.wav")).unwrap();
        assert_eq!((d.modus_vorschlag, d.tempo_vorschlag), (StretchModus::Rhythmisch, Some(120.0)));
        let k_datei = tmp.path().join("keys.wav");
        std::fs::copy(material("keys_120bpm.wav"), &k_datei).unwrap();
        let k = s.sample_importieren(&k_datei).unwrap();
        assert_eq!(k.modus_vorschlag, StretchModus::Tonal);
        assert_eq!(k.tempo_vorschlag, Some(120.0), "aus der Länge: 4 s = 2 Takte bei 120");
        assert_eq!((k.abtastrate, k.kanaele), (48_000, 2));
        // gleicher Inhalt: gleiches Objekt
        let k2 = s.sample_importieren(&material("keys_120bpm.wav")).unwrap();
        assert_eq!(k.sample.inhalt, k2.sample.inhalt);

        // keine Audiodatei → Fehler, nichts übernommen
        let text = tmp.path().join("notiz.wav");
        std::fs::write(&text, "kein Audio").unwrap();
        let vorher = s.speicher().lager().alle().unwrap().len();
        let f = s.sample_importieren(&text).unwrap_err();
        assert!(f.contains("keine lesbare Audiodatei"), "{f}");
        assert_eq!(s.speicher().lager().alle().unwrap().len(), vorher);
        assert!(s.sample_importieren(&tmp.path().join("fehlt.wav")).is_err());
    }

    /// FLAC, AIFF, MP3, OGG über ffmpeg aus dem Keys-Loop (übersprungen ohne ffmpeg).
    #[test]
    fn sample_import_andere_formate() {
        if Command::new("ffmpeg").arg("-version").output().is_err() {
            eprintln!("ffmpeg fehlt – Test übersprungen");
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let mut s = Sitzung::neu(&tmp.path().join("P"), "P").unwrap();
        for (endung, codec, verlustfrei) in [
            ("flac", "flac", true),
            ("aiff", "pcm_s16be", true),
            ("mp3", "libmp3lame", false),
            ("ogg", "libvorbis", false),
        ] {
            let ziel = tmp.path().join(format!("keys.{endung}"));
            let ok = Command::new("ffmpeg")
                .args(["-loglevel", "error", "-y", "-i"])
                .arg(material("keys_120bpm.wav"))
                .args(["-c:a", codec])
                .arg(&ziel)
                .status()
                .unwrap()
                .success();
            assert!(ok, "ffmpeg {endung}");
            let i = s.sample_importieren(&ziel).unwrap_or_else(|e| panic!("{endung}: {e}"));
            assert_eq!((i.abtastrate, i.kanaele), (48_000, 2), "{endung}");
            assert!((i.dauer_s - 4.0).abs() < 0.06, "{endung}: {} s", i.dauer_s);
            assert_eq!(i.modus_vorschlag, StretchModus::Tonal, "{endung}");
            if verlustfrei {
                assert_eq!(i.tempo_vorschlag, Some(120.0), "{endung}");
                assert!((i.dauer_s - 4.0).abs() < 1e-6, "{endung}: {} s", i.dauer_s);
            }
        }
    }

    /// OSY-19: Länge für FLAC und MP3 (ohne Längenangabe im Kopf) stimmt, nicht 4 s.
    #[test]
    fn dauer_flac_und_mp3() {
        use crate::testaudio;
        let tmp = tempfile::tempdir().unwrap();
        let flac = tmp.path().join("Pad.flac");
        testaudio::flac(&flac, 44_100, 44_100 * 7 + 123, testaudio::sinus(44_100, 220.0, 0.5));
        let d = audio_dauer(&flac).unwrap();
        assert!((d - (7.0 + 123.0 / 44_100.0)).abs() < 1e-9, "FLAC {d}");
        let mp3 = tmp.path().join("Stille.mp3");
        testaudio::mp3_still(&mp3, 250); // 250 × 1152 / 48000 = 6 s
        let d = audio_dauer(&mp3).unwrap();
        assert!((d - 6.0).abs() < 0.05, "MP3 {d}");
        // dieselben Dateien über den Import: gleiche Länge, und über das Projekt-Sample auch
        let mut s = Sitzung::neu(&tmp.path().join("P"), "P").unwrap();
        for (datei, soll) in [(&flac, 7.0 + 123.0 / 44_100.0), (&mp3, 6.0)] {
            let i = s.sample_importieren(datei).unwrap();
            assert!((i.dauer_s - soll).abs() < 0.05, "{}: {}", datei.display(), i.dauer_s);
            let d = s.sample_dauer(&i.sample).unwrap();
            assert!((d - soll).abs() < 0.05, "{}: {d}", datei.display());
        }
        assert!(audio_dauer(&tmp.path().join("fehlt.flac")).is_err());
    }

    #[test]
    fn plugin_zustaende() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = Sitzung::neu(&tmp.path().join("P"), "P").unwrap();
        let spur = s.projekt.spur_hinzufuegen("Lead", SpurArt::Midi);
        let serum = spur.kanal.plugin_hinzufuegen(PluginFormat::Vst3, "~/.vst3/Serum2.vst3", "serum", "Serum 2").id.clone();
        let limiter = s.projekt.master.plugin_hinzufuegen(PluginFormat::Vst3, "", "pro-l", "Pro-L 2").id.clone();
        s.zustand_ablegen(&serum, b"preset A").unwrap();
        s.zustand_ablegen(&limiter, &vec![7u8; 100_000]).unwrap();
        assert!(s.zustand_ablegen("plugin-gibtsnicht", b"x").is_err());
        let z = s.projekt.spuren[0].kanal.geraete[0].zustand.clone().unwrap();
        assert_eq!(s.zustand_laden(&z).unwrap(), b"preset A");
        assert_eq!(s.speichern(None).unwrap(), Some(1));
        s.zustand_ablegen(&serum, b"preset B").unwrap();
        assert_eq!(s.aenderungen(), ["Serum 2 auf ‚Lead‘: interner Zustand geändert (Preset, Wavetable o. Ä.)"]);
        assert_eq!(s.speichern(None).unwrap(), Some(2));
        assert_eq!(s.zustand_laden(&z).unwrap(), b"preset A", "alter Zustand bleibt für Version 1");
        assert!(s.speicher().pruefen(true).unwrap().alles_gesichert());
    }

    #[test]
    fn tempo_vorschlaege() {
        use tempo::*;
        for (name, soll) in [
            ("Drums_128bpm", Some(128.0)),
            ("loop 120 BPM", Some(120.0)),
            ("BPM-92 Groove", Some(92.0)),
            ("Vocal_87,5bpm_Am", Some(87.5)),
            ("Kick 808", None),
            ("snare_01", None),
            ("bpm", None),
        ] {
            assert_eq!(aus_bpm(name), soll, "{name}");
        }
        assert_eq!(freistehend("Loop_90_Am"), Some(90.0));
        assert_eq!(freistehend("Beat 124"), Some(124.0));
        assert_eq!(freistehend("Kick_01"), None);
        assert_eq!(freistehend("Drums 120 140"), None, "mehrdeutig");
        assert_eq!(freistehend("Pad808"), None);
        // freistehende Zahl nur, wenn die Länge passt: 2 Takte bei 90 BPM = 5,333 s
        assert_eq!(vorschlag("Loop_90_", 2.0 * 4.0 * 60.0 / 90.0), Some(90.0));
        assert_eq!(vorschlag("Snare_100", 0.4), None, "One-Shot: Zahl ist eine Nummer");
        // aus der Länge
        assert_eq!(aus_laenge(4.0), Some(120.0));
        assert_eq!(aus_laenge(2.0 * 4.0 * 60.0 / 93.0), Some(93.0));
        assert_eq!(aus_laenge(227_613.0 / 44_100.0), Some(93.0), "auf ein Frame gerundet");
        assert_eq!(aus_laenge(3.0), Some(80.0), "80 oder 160: gleich weit von 120, das langsamere");
        assert_eq!(aus_laenge(3.7), None);
        assert_eq!(aus_laenge(0.25), None, "One-Shot");
        assert_eq!(aus_laenge(16.0 * 4.0 * 60.0 / 175.0), Some(175.0));
        assert_eq!(vorschlag("irgendwas", 3.7), None);
    }

    #[test]
    fn ordner_fuer_neue_projekte() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        assert_eq!(standard_ordner_in(home, None), home.join("Musik/OSYNTH"));
        let xdg = "# Kommentar\nXDG_MUSIC_DIR=\"$HOME/Klänge\"\n";
        assert_eq!(standard_ordner_in(home, Some(xdg)), home.join("Klänge/OSYNTH"));
        std::fs::create_dir(home.join("Music")).unwrap();
        assert_eq!(standard_ordner_in(home, Some(xdg)), home.join("Music/OSYNTH"));
        std::fs::create_dir(home.join("Musik")).unwrap();
        assert_eq!(standard_ordner_in(home, None), home.join("Musik/OSYNTH"));
        assert!(standard_ordner().ends_with("OSYNTH"));

        let wurzel = home.join("Musik/OSYNTH");
        assert_eq!(neuer_projektordner_in(&wurzel, "Nachtfahrt"), wurzel.join("Nachtfahrt"));
        let s = Sitzung::neu(&wurzel.join("Nachtfahrt"), "Nachtfahrt").unwrap();
        assert_eq!(neuer_projektordner_in(&wurzel, "Nachtfahrt"), wurzel.join("Nachtfahrt 2"));
        assert_eq!(neuer_projektordner_in(&wurzel, "AC/DC"), wurzel.join("AC-DC"));
        assert_eq!(neuer_projektordner_in(&wurzel, "  "), wurzel.join("Neues Projekt"));
        assert_eq!(neuer_projektordner_in(&wurzel, "../oben"), wurzel.join("-oben"));
        drop(s);
    }

    #[test]
    fn zuletzt_geoeffnet() {
        let tmp = tempfile::tempdir().unwrap();
        let liste = tmp.path().join("conf/osynth/zuletzt.json");
        assert!(zuletzt_in(&liste).is_empty());
        let a = tmp.path().join("A");
        let b = tmp.path().join("B");
        drop(Sitzung::neu(&a, "A").unwrap());
        drop(Sitzung::neu(&b, "B").unwrap());
        zuletzt_merken_in(&liste, &a).unwrap();
        zuletzt_merken_in(&liste, &b).unwrap();
        zuletzt_merken_in(&liste, &a).unwrap();
        let ka = std::fs::canonicalize(&a).unwrap();
        let kb = std::fs::canonicalize(&b).unwrap();
        assert_eq!(zuletzt_in(&liste), [ka.clone(), kb]);
        std::fs::remove_dir_all(&b).unwrap();
        assert_eq!(zuletzt_in(&liste), [ka], "gelöschte Projekte fallen raus");
    }

    #[test]
    fn oeffnen_mit_unbekanntem_geraet_warnt_und_bewahrt_daten() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("Unbenannt3");
        {
            let mut s = Sitzung::neu(&ordner, "Unbenannt 3").unwrap();
            let sp = s.projekt.spur_hinzufuegen("Lead", osynth_modell::SpurArt::Audio);
            sp.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq);
            s.speichern(Some("v1")).unwrap();
        }
        // Unbekanntes Gerät in projekt.json schreiben
        let pdatei = ordner.join("projekt.json");
        let mut val: serde_json::Value = serde_json::from_slice(&std::fs::read(&pdatei).unwrap()).unwrap();
        let roh = serde_json::json!({ "art": "zukunft_lfo", "rate": 4.0, "kurve": [0.0, 1.0] });
        val["spuren"][0]["kanal"]["geraete"][0]["eigen"] = roh.clone();
        std::fs::write(&pdatei, serde_json::to_vec_pretty(&val).unwrap()).unwrap();

        let mut s = Sitzung::oeffnen(&ordner).expect("unbekanntes Gerät darf Laden nicht abbrechen");
        assert!(s.hinweise().iter().any(|h| h.contains("zukunft_lfo")), "Warnung fehlt: {:?}", s.hinweise());
        assert!(s.wiederherstellbar().is_some());
        s.autosicherung_uebernehmen();
        s.speichern(Some("v2")).unwrap();
        let neu_val = serde_json::to_value(&s.projekt).unwrap();
        assert_eq!(neu_val["spuren"][0]["kanal"]["geraete"][0]["eigen"], roh);
    }

    #[test]
    fn format_zu_neu_loest_keinen_stillen_rueckfall_aus() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("NeuFormat");
        {
            let mut s = Sitzung::neu(&ordner, "Zukunft").unwrap();
            s.speichern(Some("v1")).unwrap();
        }
        let pdatei = ordner.join("projekt.json");
        let mut val: serde_json::Value = serde_json::from_slice(&std::fs::read(&pdatei).unwrap()).unwrap();
        val["format"] = serde_json::json!(osynth_modell::FORMAT + 10);
        let original_bytes = serde_json::to_vec_pretty(&val).unwrap();
        std::fs::write(&pdatei, &original_bytes).unwrap();

        let err = Sitzung::oeffnen(&ordner).err().expect("FormatZuNeu muss Fehler liefern");
        assert!(err.contains("neuer"), "{err}");
        // projekt.json darf NICHT überschrieben oder nach .kaputt verschoben worden sein!
        assert_eq!(std::fs::read(&pdatei).unwrap(), original_bytes);
        assert!(!ordner.join("projekt.json.kaputt").exists());
    }

    #[test]
    fn w13c_wiederherstellung_ueberschreibt_altes_kaputt_nicht_und_meldet_hinweis() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("KaputtBackup");
        {
            let mut s = Sitzung::neu(&ordner, "Test").unwrap();
            s.projekt.tempo = 123.0;
            s.speichern(Some("v1")).unwrap();
        }
        std::fs::write(ordner.join("projekt.json.kaputt"), b"altes-backup").unwrap();
        std::fs::write(ordner.join("projekt.json"), b"{abgeschnitten").unwrap();

        let s = Sitzung::oeffnen(&ordner).expect("muss aus v1 wiederherstellen");
        assert_eq!(s.projekt.tempo, 123.0);
        assert!(s.hinweise().iter().any(|h| h.contains("beschädigt")), "Hinweis fehlt: {:?}", s.hinweise());
        assert_eq!(std::fs::read(ordner.join("projekt.json.kaputt")).unwrap(), b"altes-backup");
    }

    #[test]
    fn audio_sample_puffer_waechst_bei_stereo_blockgroessenwechsel() {
        use symphonia::core::audio::{AudioBuffer, AudioBufferRef, Channels, Signal, SignalSpec};
        let spec = SignalSpec::new(48_000, Channels::FRONT_LEFT | Channels::FRONT_RIGHT);
        let mut puf = None;

        let mut b1 = AudioBuffer::<f32>::new(1024, spec);
        b1.render_reserved(Some(1024));
        let r1 = AudioBufferRef::F32(std::borrow::Cow::Borrowed(&b1));
        let sb1 = audio::sample_puffer_bereiten(&mut puf, &r1, 2).unwrap();
        assert_eq!(sb1.capacity(), 2048);
        sb1.copy_interleaved_ref(r1);

        let mut b2 = AudioBuffer::<f32>::new(2048, spec);
        b2.render_reserved(Some(2048));
        let r2 = AudioBufferRef::F32(std::borrow::Cow::Borrowed(&b2));
        let sb2 = audio::sample_puffer_bereiten(&mut puf, &r2, 2).unwrap();
        assert!(sb2.capacity() >= 4096);
        sb2.copy_interleaved_ref(r2);
        assert_eq!(sb2.samples().len(), 4096);
    }

    #[test]
    fn inkrementeller_verlauf_und_aenderungen_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("Inkrementell");
        {
            let mut s = Sitzung::neu(&ordner, "Test").unwrap();
            s.projekt.tempo = 122.0;
            assert_eq!(s.speichern(None).unwrap(), Some(1));
            assert_eq!(s.aktuelle_version().unwrap().zusammenfassung, "Erste Version");

            s.projekt.tempo = 125.0;
            assert_eq!(s.speichern(None).unwrap(), Some(2));
            assert_eq!(s.aktuelle_version().unwrap().zusammenfassung, "Tempo 122 → 125");

            // Nachträglich benennen aktualisiert den Cache ohne Neuladen
            assert_eq!(s.speichern(Some("Bridge")).unwrap(), Some(2));
            assert_eq!(s.aktuelle_version().unwrap().name.as_deref(), Some("Bridge"));

            s.projekt.tempo = 130.0;
            assert_eq!(s.speichern(None).unwrap(), Some(3));
            assert_eq!(s.aktuelle_version().unwrap().zusammenfassung, "Tempo 125 → 130");
        }

        // Neu öffnen: `aktuelle_version()` lädt nur die Spitze (nicht alle alten Versionen)
        let mut s = Sitzung::oeffnen(&ordner).unwrap();
        let akt = s.aktuelle_version().unwrap();
        assert_eq!(akt.nummer, 3);
        assert_eq!(akt.zusammenfassung, "Tempo 125 → 130");
        {
            let cache = s.verlauf.lock().unwrap();
            assert!(cache.vollstaendig.is_none(), "aktuelle_version() darf nicht die volle Liste laden");
            assert_eq!(cache.zusammenfassungen.len(), 1, "nur die Spitze wurde berechnet");
        }

        // Nach `speichern` bleibt der inkrementelle Cache ohne volles Neuladen aktuell
        s.projekt.tempo = 135.0;
        assert_eq!(s.aenderungen_gecacht(Some(10)), ["Tempo 130 → 135"]);
        assert_eq!(s.aenderungen_gecacht(Some(10)), ["Tempo 130 → 135"]);
        s.projekt.tempo = 138.0;
        assert_eq!(s.aenderungen_gecacht(Some(11)), ["Tempo 130 → 138"]);
        assert_eq!(s.speichern(None).unwrap(), Some(4));
        assert_eq!(s.aktuelle_version().unwrap().zusammenfassung, "Tempo 130 → 138");
        assert!(s.aenderungen_gecacht(Some(11)).is_empty(), "basis_gen hat sich geändert");

        // Erst `versionen()` füllt die vollständige Liste (streaming) und behält alles konsistent
        let liste = s.versionen();
        assert_eq!(liste.iter().map(|v| v.nummer).collect::<Vec<_>>(), [4, 3, 2, 1]);
        assert_eq!(liste[0].zusammenfassung, "Tempo 130 → 138");
        assert_eq!(liste[1].zusammenfassung, "Tempo 125 → 130");
        assert_eq!(liste[2].zusammenfassung, "Tempo 122 → 125");
        assert_eq!(liste[2].name.as_deref(), Some("Bridge"));
        assert_eq!(liste[3].zusammenfassung, "Erste Version");

        // Weiteres Speichern hängt vorn an die bereits geladene Liste an
        s.projekt.tempo = 140.0;
        assert_eq!(s.speichern(Some("Finale")).unwrap(), Some(5));
        let liste2 = s.versionen();
        assert_eq!(liste2.iter().map(|v| v.nummer).collect::<Vec<_>>(), [5, 4, 3, 2, 1]);
        assert_eq!(liste2[0].name.as_deref(), Some("Finale"));
        assert_eq!(liste2[0].zusammenfassung, "Tempo 138 → 140");
    }
}
