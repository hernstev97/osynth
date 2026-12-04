//! Programmeinstellungen (OSY-16, Paket E): gelten für OSYNTH, nicht für ein Projekt.
//!
//! Datei: `$XDG_CONFIG_HOME/osynth/einstellungen.json` (sonst `~/.config/osynth/…`). Tests
//! und Werkzeuge setzen den Pfad mit der Umgebungsvariable `OSYNTH_EINSTELLUNGEN` (voller
//! Dateipfad). Geschrieben wird atomar: Temp-Datei, fsync, umbenennen, Ordner fsync.
//!
//! Inhalt: Kopfhörer-Modus mit Deckel (vorher nur im egui-Speicher der Sitzung, also bei jedem
//! Start wieder Standard; eine Datei zum Übernehmen gab es nicht), Audio (Ausgangsziel,
//! Eingangsgerät, Puffergröße), abgeschaltete MIDI-Eingänge, eigene Tastenkürzel, die Werkzeuge
//! des Arrangements (rechte Maustaste, Linksklick und Strg+Klick).
//! Unbekannte oder fehlende Felder nehmen den Standard (`#[serde(default)]`); eine kaputte
//! Datei wird als `einstellungen.json.kaputt` beiseitegelegt, OSYNTH startet mit Standard.
use osynth_engine::{SCHUTZ_GRENZE_MAX_DB, SCHUTZ_GRENZE_MIN_DB, SCHUTZ_GRENZE_STANDARD_DB, Verkabelung};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Umgebungsvariable für einen anderen Pfad der Einstellungsdatei (Tests).
pub const PFAD_VARIABLE: &str = "OSYNTH_EINSTELLUNGEN";

fn schutz_grenze_standard() -> f64 {
    SCHUTZ_GRENZE_STANDARD_DB
}

/// Schutzgrenze auf den erlaubten Bereich (0…+36 dBFS) und 0,5-dB-Schritte runden.
pub fn schutz_grenze_begrenzen(db: f64) -> f64 {
    if !db.is_finite() {
        return SCHUTZ_GRENZE_STANDARD_DB;
    }
    ((db * 2.0).round() / 2.0).clamp(SCHUTZ_GRENZE_MIN_DB, SCHUTZ_GRENZE_MAX_DB)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Einstellungen {
    /// Kopfhörer-Modus (Stevens Entscheidung 6): fester Lautstärkedeckel am Ausgang
    pub kopfhoerer: bool,
    pub kopfhoerer_deckel_db: f64,
    /// Grenze des Ausgangsschutzes im Mix in dBFS (Entscheidung 1.12.2026: Standard +18 dBFS,
    /// einstellbar 0…+36 dBFS). NaN/Inf, Einblendung und Kopfhörer-Deckel bleiben fest.
    #[serde(default = "schutz_grenze_standard")]
    pub schutz_grenze_db: f64,
    pub audio: AudioEinstellungen,
    pub midi: MidiEinstellungen,
    /// Eigene Tastenkürzel: Aktion (`kuerzel::aktion_id`) → Tasten („Strg+Umschalt+Z“).
    /// Nur geänderte Aktionen; leere Liste = Aktion ohne Kürzel.
    pub kuerzel: BTreeMap<String, Vec<String>>,
    /// Rechte Maustaste im Arrangement (OSY-54, Logic „Rechte Maustaste“): `None` = Kontextmenü,
    /// sonst dieses Werkzeug (Strg+Rechtsklick öffnet dann weiter das Kontextmenü).
    /// W13b: nachsichtig lesen, damit ein unbekannter Werkzeugname nicht die ganze Datei verwirft.
    #[serde(deserialize_with = "werkzeug_nachsichtig")]
    pub rechte_maustaste: Option<crate::arrangement::Werkzeug>,
    /// Linksklick-Werkzeug des Arrangements (af-60, Stevens Antwort vom 1.12.): Jede Wahl in den
    /// Werkzeugmenüs wird gemerkt und beim Start wiederhergestellt. `None` (kein Eintrag oder
    /// ein unbekanntes Werkzeug) = Zeiger. Lesen über [`Einstellungen::werkzeug_links`].
    #[serde(deserialize_with = "werkzeug_nachsichtig")]
    pub werkzeug_links: Option<crate::arrangement::Werkzeug>,
    /// Strg+Klick-Werkzeug (af-60). `None` = Marquee. Lesen über [`Einstellungen::werkzeug_strg`].
    #[serde(deserialize_with = "werkzeug_nachsichtig")]
    pub werkzeug_strg: Option<crate::arrangement::Werkzeug>,
    /// Wie der Kanal-EQ Q zählt (OSY-83): Anzeige und Eingabe; innen gilt immer die eigene
    /// Zählung. Vorgabe bis zu Stevens Entscheidung: wie das Vorbild.
    #[serde(default = "eq_guete_vorgabe", deserialize_with = "eq_guete_nachsichtig")]
    pub eq_guete: osynth_modell::EqGueteZaehlung,
    /// Farbthema der Oberfläche: `NachtAlu` (Standard) oder `AluHell` (live umschaltbar).
    #[serde(default, deserialize_with = "thema_nachsichtig")]
    pub thema: crate::theme::OberflaechenThema,
}

fn eq_guete_vorgabe() -> osynth_modell::EqGueteZaehlung {
    crate::eigen::eq::GUETE_VORGABE
}

/// Ein gemerktes Werkzeug nachsichtig lesen: Ein unbekannter Name (Datei einer anderen Fassung)
/// oder ein falscher Typ gilt als „kein Eintrag“. Sonst würde die ganze Datei als beschädigt
/// beiseitegelegt, und alle anderen Einstellungen wären mit weg.
fn werkzeug_nachsichtig<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<crate::arrangement::Werkzeug>, D::Error> {
    let wert = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(wert).ok())
}

fn thema_nachsichtig<'de, D: serde::Deserializer<'de>>(d: D) -> Result<crate::theme::OberflaechenThema, D::Error> {
    let wert = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(wert).unwrap_or_default())
}

fn eq_guete_nachsichtig<'de, D: serde::Deserializer<'de>>(d: D) -> Result<osynth_modell::EqGueteZaehlung, D::Error> {
    let wert = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(wert).unwrap_or_else(|_| eq_guete_vorgabe()))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioEinstellungen {
    /// Wiedergabe-Ports links, rechts (JACK-Namen). `None` = die ersten beiden des Systems.
    pub ausgang: Option<[String; 2]>,
    /// Gerät, dessen Eingänge „Eingang 1 …“ heißen. `None` = wie das Ausgangsgerät.
    pub eingangsgeraet: Option<String>,
    /// Puffergröße in Frames. `None` = Vorgabe von PipeWire.
    pub puffer: Option<u32>,
    /// Leistungsprofil des Systems halten, solange OSYNTH läuft (OSY-90, `leistungsprofil.rs`).
    /// Standard an: Ohne das taktet der Prozessor bei Audio-Last nicht hoch, und Plugins rechnen
    /// mehr als doppelt so lange.
    pub leistungsprofil: bool,
}

impl Default for AudioEinstellungen {
    fn default() -> Self {
        AudioEinstellungen { ausgang: None, eingangsgeraet: None, puffer: None, leistungsprofil: true }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MidiEinstellungen {
    /// MIDI-Eingänge (JACK-Namen), die OSYNTH nicht annimmt. Neue Geräte sind an.
    pub aus: Vec<String>,
}

impl Default for Einstellungen {
    fn default() -> Self {
        let k = crate::lautheit::Kopfhoerer::default();
        Einstellungen {
            kopfhoerer: k.an,
            kopfhoerer_deckel_db: k.deckel_db,
            schutz_grenze_db: SCHUTZ_GRENZE_STANDARD_DB,
            audio: Default::default(),
            midi: Default::default(),
            kuerzel: BTreeMap::new(),
            rechte_maustaste: None,
            werkzeug_links: None,
            werkzeug_strg: None,
            eq_guete: eq_guete_vorgabe(),
            thema: crate::theme::OberflaechenThema::default(),
        }
    }
}

/// Puffergrößen zur Auswahl (Frames). PipeWire erlaubt standardmäßig 32 … 2048.
pub const PUFFER: [u32; 6] = [64, 128, 256, 512, 1024, 2048];

impl Einstellungen {
    pub fn verkabelung(&self) -> Verkabelung {
        Verkabelung { ausgang: self.audio.ausgang.clone(), eingangsgeraet: self.audio.eingangsgeraet.clone(), midi_aus: self.midi.aus.clone() }
    }

    pub fn kopfhoerer(&self) -> crate::lautheit::Kopfhoerer {
        crate::lautheit::Kopfhoerer { an: self.kopfhoerer, deckel_db: crate::lautheit::deckel_begrenzen(self.kopfhoerer_deckel_db) }
    }

    pub fn kopfhoerer_setzen(&mut self, k: crate::lautheit::Kopfhoerer) {
        self.kopfhoerer = k.an;
        self.kopfhoerer_deckel_db = k.deckel_db;
    }

    /// Grenze des Ausgangsschutzes im Mix in dBFS (geklemmt auf 0…+36 dBFS, Standard +18 dBFS).
    pub fn schutz_grenze_db(&self) -> f64 {
        schutz_grenze_begrenzen(self.schutz_grenze_db)
    }

    pub fn schutz_grenze_setzen(&mut self, db: f64) {
        self.schutz_grenze_db = schutz_grenze_begrenzen(db);
    }

    /// Gemerktes Linksklick-Werkzeug (af-60). Fehlt der Eintrag oder ist das Werkzeug gesperrt
    /// oder unbekannt: [`WERKZEUG_LINKS_STANDARD`] (Zeiger).
    pub fn werkzeug_links(&self) -> crate::arrangement::Werkzeug {
        self.werkzeug_links.filter(|w| w.gesperrt().is_none()).unwrap_or(WERKZEUG_LINKS_STANDARD)
    }

    /// Gemerktes Strg+Klick-Werkzeug (af-60), sonst `werkzeuge::STRG_STANDARD` (Marquee).
    pub fn werkzeug_strg(&self) -> crate::arrangement::Werkzeug {
        self.werkzeug_strg.filter(|w| w.gesperrt().is_none()).unwrap_or(crate::arrangement::werkzeuge::STRG_STANDARD)
    }

    /// Die beiden Werkzeuge merken. `true`, wenn sich dadurch etwas geändert hat (dann sichern).
    /// Ein gemerktes, aber gesperrtes Werkzeug bleibt stehen, solange der Standard gilt.
    pub fn werkzeuge_merken(&mut self, links: crate::arrangement::Werkzeug, strg: crate::arrangement::Werkzeug) -> bool {
        let mut geaendert = false;
        if links != self.werkzeug_links() {
            self.werkzeug_links = Some(links);
            geaendert = true;
        }
        if strg != self.werkzeug_strg() {
            self.werkzeug_strg = Some(strg);
            geaendert = true;
        }
        geaendert
    }
}

/// Linksklick-Werkzeug ohne gemerkten Eintrag (af-60).
pub const WERKZEUG_LINKS_STANDARD: crate::arrangement::Werkzeug = crate::arrangement::Werkzeug::Zeiger;

/// Wo die Einstellungen liegen (siehe Moduldoku).
pub fn pfad() -> PathBuf {
    if let Some(p) = std::env::var_os(PFAD_VARIABLE) {
        return PathBuf::from(p);
    }
    let basis = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    basis.join("osynth").join("einstellungen.json")
}

/// Ist der Pfad über die Umgebungsvariable vorgegeben (Tests)?
pub fn pfad_vorgegeben() -> bool {
    std::env::var_os(PFAD_VARIABLE).is_some()
}

/// Laden. Fehlt die Datei: Standard, ohne Meldung. Ist sie kaputt: Standard und eine Meldung;
/// die kaputte Datei wird daneben als `….kaputt` aufgehoben (nichts geht verloren).
pub fn laden(datei: &Path) -> (Einstellungen, Option<String>) {
    let bytes = match std::fs::read(datei) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Einstellungen::default(), None),
        Err(e) => return (Einstellungen::default(), Some(format!("Einstellungen nicht lesbar ({e}), OSYNTH nimmt die Standardwerte"))),
    };
    match serde_json::from_slice(&bytes) {
        Ok(e) => (e, None),
        Err(e) => {
            let weg = datei.with_extension("json.kaputt");
            let _ = std::fs::rename(datei, &weg);
            (Einstellungen::default(), Some(format!("Einstellungen beschädigt ({e}), OSYNTH nimmt die Standardwerte. Die alte Datei liegt unter {}", weg.display())))
        }
    }
}

/// Atomar schreiben: Temp-Datei im selben Ordner, fsync, umbenennen, Ordner fsync.
pub fn speichern(datei: &Path, e: &Einstellungen) -> Result<(), String> {
    let ordner = datei.parent().ok_or("Einstellungen: kein Ordner")?;
    std::fs::create_dir_all(ordner).map_err(|x| format!("Einstellungen: {x}"))?;
    static TMP_NR: AtomicU64 = AtomicU64::new(0);
    let nr = TMP_NR.fetch_add(1, Ordering::Relaxed);
    let tmp = datei.with_extension(format!("json.tmp-{}-{nr}", std::process::id()));
    let text = serde_json::to_vec_pretty(e).map_err(|x| x.to_string())?;
    let schreiben = || -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&text)?;
        f.write_all(b"\n")?;
        f.sync_all()?;
        std::fs::rename(&tmp, datei)?;
        if let Ok(o) = std::fs::File::open(ordner) {
            let _ = o.sync_all();
        }
        Ok(())
    };
    schreiben().map_err(|x| {
        let _ = std::fs::remove_file(&tmp);
        format!("Einstellungen sichern: {x}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// OSY-90: Das Leistungsprofil ist an, auch bei einer Datei aus einer älteren Fassung
    /// (ohne den Eintrag), und lässt sich abschalten.
    #[test]
    fn eq_guete_zaehlt_wie_das_vorbild_bis_anders_gewaehlt() {
        use osynth_modell::EqGueteZaehlung;
        assert_eq!(Einstellungen::default().eq_guete, EqGueteZaehlung::Vorbild);
        // eine Datei von früher ohne den Eintrag
        let alt: Einstellungen = serde_json::from_str(r#"{"kopfhoerer":true}"#).unwrap();
        assert_eq!(alt.eq_guete, EqGueteZaehlung::Vorbild);
        let eigen: Einstellungen = serde_json::from_str(r#"{"eq_guete":"eigen"}"#).unwrap();
        assert_eq!(eigen.eq_guete, EqGueteZaehlung::Eigen);
        let wieder: Einstellungen = serde_json::from_str(&serde_json::to_string(&eigen).unwrap()).unwrap();
        assert_eq!(wieder.eq_guete, EqGueteZaehlung::Eigen);
    }

    #[test]
    fn thema_standard_und_nachsichtig() {
        use crate::theme::OberflaechenThema;
        assert_eq!(Einstellungen::default().thema, OberflaechenThema::NachtAlu);
        let alt: Einstellungen = serde_json::from_str(r#"{"kopfhoerer":true}"#).unwrap();
        assert_eq!(alt.thema, OberflaechenThema::NachtAlu);
        let hell: Einstellungen = serde_json::from_str(r#"{"thema":"alu-hell"}"#).unwrap();
        assert_eq!(hell.thema, OberflaechenThema::AluHell);
        let wieder: Einstellungen = serde_json::from_str(&serde_json::to_string(&hell).unwrap()).unwrap();
        assert_eq!(wieder.thema, OberflaechenThema::AluHell);
        let fremd: Einstellungen = serde_json::from_str(r#"{"thema":"unbekannt"}"#).unwrap();
        assert_eq!(fremd.thema, OberflaechenThema::NachtAlu);
    }

    #[test]
    fn leistungsprofil_ist_standard_an() {
        assert!(Einstellungen::default().audio.leistungsprofil);
        let alt: Einstellungen = serde_json::from_str(r#"{"audio":{"puffer":256}}"#).unwrap();
        assert!(alt.audio.leistungsprofil);
        assert_eq!(alt.audio.puffer, Some(256));
        let aus: Einstellungen = serde_json::from_str(r#"{"audio":{"leistungsprofil":false}}"#).unwrap();
        assert!(!aus.audio.leistungsprofil);
        let wieder: Einstellungen = serde_json::from_str(&serde_json::to_string(&aus).unwrap()).unwrap();
        assert!(!wieder.audio.leistungsprofil);
    }

    #[test]
    fn standard_laden_speichern() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("osynth").join("einstellungen.json");
        let (e, f) = laden(&d);
        assert_eq!(e, Einstellungen::default());
        assert!(f.is_none(), "fehlende Datei ist kein Fehler");
        assert!(e.kopfhoerer, "Kopfhörer-Modus standardmäßig an");
        assert_eq!(e.kopfhoerer_deckel_db, -12.0);

        let mut e = e;
        e.kopfhoerer_deckel_db = -18.5;
        e.audio.ausgang = Some(["A:playback_FL".into(), "A:playback_FR".into()]);
        e.audio.puffer = Some(256);
        e.midi.aus = vec!["Midi-Bridge:Midi Through: Port-0 (capture)".into()];
        e.kuerzel.insert("Metronom".into(), vec!["Strg+K".into()]);
        e.rechte_maustaste = Some(crate::arrangement::Werkzeug::Marquee);
        assert!(e.werkzeuge_merken(crate::arrangement::Werkzeug::Schere, crate::arrangement::Werkzeug::Stumm));
        assert!(!e.werkzeuge_merken(crate::arrangement::Werkzeug::Schere, crate::arrangement::Werkzeug::Stumm), "nichts Neues");
        speichern(&d, &e).unwrap();
        assert_eq!(laden(&d), (e.clone(), None));
        // keine Temp-Datei bleibt liegen
        let namen: Vec<_> = std::fs::read_dir(d.parent().unwrap()).unwrap().map(|x| x.unwrap().file_name()).collect();
        assert_eq!(namen.len(), 1, "{namen:?}");
        assert_eq!(e.verkabelung().midi_aus, e.midi.aus);
    }

    #[test]
    fn alte_und_kaputte_dateien() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("einstellungen.json");
        // fehlende Felder und unbekannte Felder: Standard bzw. ignoriert
        std::fs::write(&d, r#"{"kopfhoerer": false, "spaeter": 3}"#).unwrap();
        let (e, f) = laden(&d);
        assert!(f.is_none());
        assert!(!e.kopfhoerer);
        assert_eq!(e.kopfhoerer_deckel_db, -12.0);
        // af-60: ohne Eintrag gelten Zeiger und Marquee
        use crate::arrangement::Werkzeug;
        assert_eq!((e.werkzeug_links, e.werkzeug_strg), (None, None));
        assert_eq!((e.werkzeug_links(), e.werkzeug_strg()), (Werkzeug::Zeiger, Werkzeug::Marquee));
        // gemerkte Werkzeuge; ein unbekanntes oder unsinniges gilt als kein Eintrag, der Rest
        // der Datei bleibt gültig
        std::fs::write(&d, r#"{"kopfhoerer": false, "werkzeug_links": "Schere", "werkzeug_strg": "Radiergummi"}"#).unwrap();
        let (e, f) = laden(&d);
        assert!(f.is_none(), "{f:?}");
        assert!(!e.kopfhoerer);
        assert_eq!((e.werkzeug_links(), e.werkzeug_strg()), (Werkzeug::Schere, Werkzeug::Marquee));
        std::fs::write(&d, r#"{"werkzeug_links": 7, "werkzeug_strg": null, "eq_guete": "unbekannt_v9"}"#).unwrap();
        let (e, f) = laden(&d);
        assert!(f.is_none(), "{f:?}");
        assert_eq!((e.werkzeug_links(), e.werkzeug_strg()), (Werkzeug::Zeiger, Werkzeug::Marquee));
        assert_eq!(e.eq_guete, eq_guete_vorgabe());
        assert!(!d.with_extension("json.kaputt").exists());
        // kaputt: Standard, Meldung, alte Datei bleibt erhalten
        std::fs::write(&d, b"{kaputt").unwrap();
        let (e, f) = laden(&d);
        assert_eq!(e, Einstellungen::default());
        assert!(f.unwrap().contains("beschädigt"));
        assert_eq!(std::fs::read(t.path().join("einstellungen.json.kaputt")).unwrap(), b"{kaputt");
    }
}
