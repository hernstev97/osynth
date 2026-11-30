//! Drummer eines Musters (OSY-27, Stevens Entscheidung 37).
//!
//! Ein **Drummer-Clip** ist ein Muster-Clip, dessen Muster einen eingeschalteten Drummer hat
//! ([`Muster::drummer`], [`MusterDrummer::an`]). Die Einstellungen liegen am **Muster**, nicht
//! am Clip: Der Drummer schreibt die Steps des Musters, und derselbe Clip mehrfach im Song ist
//! dasselbe Muster (Entscheidung 35). „Eigenständig machen“ nimmt die Einstellungen in die
//! Kopie mit.
//!
//! **Die geschriebenen Steps liegen im Muster.** Dieses Modul und die Engine erzeugen nichts:
//! Laden, Abspielen und Exportieren lesen nur `Muster::zeilen`. Neu geschrieben wird allein in
//! der Oberfläche, wenn jemand den Drummer bewegt (`osynth::drummer`). So ändert eine spätere
//! Korrektur an einem Stil kein bestehendes Projekt.
//!
//! Die Typen der Einstellungen kommen aus dem Crate `osynth-drummer` und sind hier
//! weitergereicht, damit `projektstand` und die Oberfläche sie über das Modell bekommen.
use crate::{Clip, Muster, Projekt};
use serde::{Deserialize, Serialize};

pub use osynth_drummer::{DrummerEinstellungen, Fills, Gruppe, GruppenRegler, KitArt, Phrase, Rolle, Stil};

/// Der Drummer eines Musters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MusterDrummer {
    /// Eingeschaltet: Der Drummer schreibt die Steps. Aus („Von Hand weiter“): Das Muster ist
    /// ein gewöhnliches Muster; die Einstellungen ruhen, bis jemand den Drummer wieder
    /// einschaltet.
    #[serde(default = "ja", skip_serializing_if = "ist_ja")]
    pub an: bool,
    #[serde(default)]
    pub einstellungen: DrummerEinstellungen,
}

fn ja() -> bool {
    true
}

fn ist_ja(b: &bool) -> bool {
    *b
}

impl MusterDrummer {
    /// Eingeschalteter Drummer mit diesen Einstellungen.
    pub fn neu(einstellungen: DrummerEinstellungen) -> MusterDrummer {
        MusterDrummer { an: true, einstellungen }
    }
}

impl Muster {
    /// Einstellungen des Drummers, wenn er dieses Muster gerade schreibt.
    pub fn drummer_an(&self) -> Option<&DrummerEinstellungen> {
        self.drummer.as_ref().filter(|d| d.an).map(|d| &d.einstellungen)
    }
}

impl Projekt {
    /// Ist der Clip ein Drummer-Clip (Muster-Clip mit eingeschaltetem Drummer)?
    pub fn drummer_clip(&self, clip: &Clip) -> bool {
        self.muster_von(clip).is_some_and(|m| m.drummer_an().is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DrumKit, SpurArt};

    /// Additiv: Ohne Drummer und ohne Werks-Kit steht nichts Neues in der Datei; mit Drummer
    /// kommt alles genau so zurück, auch der ruhende.
    #[test]
    fn felder_additiv_und_rundlauf() {
        let mut p = Projekt::neu("T", 128.0);
        p.spur_hinzufuegen("Drums", SpurArt::Midi).drumkit = Some(DrumKit::default());
        let id = p.muster_anlegen("Beat");
        p.muster_clip_anlegen(0, &id, 0.0, 16.0).unwrap();
        let ohne = p.als_json();
        assert!(!ohne.contains("drummer") && !ohne.contains("\"werk\""), "{ohne}");
        assert!(!p.drummer_clip(&p.spuren[0].clips[0]));

        let mut e = DrummerEinstellungen::fuer_stil(Stil::Techno);
        e.komplex = 0.8;
        e.hats.an = false;
        e.saat = 0xdead_beef_cafe;
        p.muster_mut(&id).unwrap().drummer = Some(MusterDrummer::neu(e.clone()));
        p.spuren[0].drumkit.as_mut().unwrap().werk = Some(KitArt::Hart);
        let mit = p.als_json();
        assert!(mit.contains("\"drummer\"") && mit.contains("\"techno\"") && mit.contains("\"werk\": \"hart\""), "{mit}");
        let roh: serde_json::Value = serde_json::from_str(&mit).unwrap();
        assert!(roh["muster"][0]["drummer"].get("an").is_none(), "eingeschaltet ist die Vorgabe und steht nicht in der Datei");
        let zurueck = Projekt::aus_json(&mit).unwrap();
        assert_eq!(zurueck, p);
        assert_eq!(zurueck.als_json(), mit, "bytegleich nach dem Rundlauf");
        assert!(zurueck.drummer_clip(&zurueck.spuren[0].clips[0]));
        assert_eq!(zurueck.muster(&id).unwrap().drummer_an(), Some(&e));

        // „Von Hand weiter“: Einstellungen ruhen, der Clip ist kein Drummer-Clip mehr
        p.muster_mut(&id).unwrap().drummer.as_mut().unwrap().an = false;
        let ruht = p.als_json();
        let roh: serde_json::Value = serde_json::from_str(&ruht).unwrap();
        assert_eq!(roh["muster"][0]["drummer"]["an"], serde_json::Value::Bool(false));
        let zurueck = Projekt::aus_json(&ruht).unwrap();
        assert_eq!(zurueck, p);
        assert!(!zurueck.drummer_clip(&zurueck.spuren[0].clips[0]));
        assert_eq!(zurueck.muster(&id).unwrap().drummer.as_ref().unwrap().einstellungen, e);
    }

    /// „Eigenständig machen“ nimmt den Drummer in die Kopie mit.
    #[test]
    fn eigenstaendig_behaelt_den_drummer() {
        let mut p = Projekt::neu("T", 128.0);
        p.spur_hinzufuegen("Drums", SpurArt::Midi);
        let id = p.muster_anlegen("Techno · Gerade");
        p.muster_mut(&id).unwrap().drummer = Some(MusterDrummer::neu(DrummerEinstellungen::fuer_stil(Stil::Techno)));
        p.muster_clip_anlegen(0, &id, 0.0, 16.0).unwrap();
        let zweiter = p.muster_clip_anlegen(0, &id, 16.0, 16.0).unwrap();
        let kopie = p.muster_eigenstaendig(&zweiter).unwrap();
        assert_ne!(kopie, id);
        assert_eq!(p.muster(&kopie).unwrap().drummer, p.muster(&id).unwrap().drummer);
    }
}
