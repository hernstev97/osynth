//! Programmeinstellungen (OSY-16, Paket E): gelten für OSYNTH, nicht für ein Projekt.
//!
//! Datei: `$XDG_CONFIG_HOME/osynth/einstellungen.json` (sonst `~/.config/osynth/…`). Tests
//! und Werkzeuge setzen den Pfad mit der Umgebungsvariable `OSYNTH_EINSTELLUNGEN` (voller
//! Dateipfad). Geschrieben wird atomar: Temp-Datei, fsync, umbenennen, Ordner fsync.
//!
//! Inhalt: Kopfhörer-Modus mit Deckel (vorher nur im egui-Speicher der Sitzung, also bei jedem
//! Start wieder Standard; eine Datei zum Übernehmen gab es nicht), Audio (Ausgangsziel,
//! Eingangsgerät, Puffergröße), abgeschaltete MIDI-Eingänge, eigene Tastenkürzel.
//! Unbekannte oder fehlende Felder nehmen den Standard (`#[serde(default)]`); eine kaputte
//! Datei wird als `einstellungen.json.kaputt` beiseitegelegt, OSYNTH startet mit Standard.
use osynth_engine::Verkabelung;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Umgebungsvariable für einen anderen Pfad der Einstellungsdatei (Tests).
pub const PFAD_VARIABLE: &str = "OSYNTH_EINSTELLUNGEN";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Einstellungen {
    /// Kopfhörer-Modus (Stevens Entscheidung 6): fester Lautstärkedeckel am Ausgang
    pub kopfhoerer: bool,
    pub kopfhoerer_deckel_db: f64,
    pub audio: AudioEinstellungen,
    pub midi: MidiEinstellungen,
    /// Eigene Tastenkürzel: Aktion (`kuerzel::aktion_id`) → Tasten („Strg+Umschalt+Z“).
    /// Nur geänderte Aktionen; leere Liste = Aktion ohne Kürzel.
    pub kuerzel: BTreeMap<String, Vec<String>>,
    /// Rechte Maustaste im Arrangement (OSY-54, Logic „Rechte Maustaste“): `None` = Kontextmenü,
    /// sonst dieses Werkzeug (Strg+Rechtsklick öffnet dann weiter das Kontextmenü)
    pub rechte_maustaste: Option<crate::arrangement::Werkzeug>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioEinstellungen {
    /// Wiedergabe-Ports links, rechts (JACK-Namen). `None` = die ersten beiden des Systems.
    pub ausgang: Option<[String; 2]>,
    /// Gerät, dessen Eingänge „Eingang 1 …“ heißen. `None` = wie das Ausgangsgerät.
    pub eingangsgeraet: Option<String>,
    /// Puffergröße in Frames. `None` = Vorgabe von PipeWire.
    pub puffer: Option<u32>,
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
        Einstellungen { kopfhoerer: k.an, kopfhoerer_deckel_db: k.deckel_db, audio: Default::default(), midi: Default::default(), kuerzel: BTreeMap::new(), rechte_maustaste: None }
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
}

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
    let tmp = datei.with_extension(format!("json.tmp-{}", std::process::id()));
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
        // kaputt: Standard, Meldung, alte Datei bleibt erhalten
        std::fs::write(&d, b"{kaputt").unwrap();
        let (e, f) = laden(&d);
        assert_eq!(e, Einstellungen::default());
        assert!(f.unwrap().contains("beschädigt"));
        assert_eq!(std::fs::read(t.path().join("einstellungen.json.kaputt")).unwrap(), b"{kaputt");
    }
}
