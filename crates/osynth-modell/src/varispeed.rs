//! Varispeed (OSY-22): das ganze Projekt schneller oder langsamer abspielen, wie in Logic.
//!
//! Drei Modi wie in Logics Anzeige:
//! * **Nur Geschwindigkeit:** Das Tempo ändert sich, die Tonhöhe bleibt. Audioclips werden
//!   gedehnt (auch die ohne „folgt Tempo“), Instrumente spielen ihre Noten im neuen Tempo.
//! * **Varispeed (Geschwindigkeit und Tonhöhe):** wie eine Bandmaschine. Alles läuft schneller
//!   und klingt entsprechend höher (oder langsamer und tiefer): Audio, Plugin-Instrumente,
//!   Effekte, auf den Cent genau.
//! * **Varispeed und MIDI:** Audioclips wie ein Band (Tempo und Tonhöhe), die Noten der
//!   Instrumente werden um den nächsten ganzen Halbton versetzt. Die Instrumente selbst
//!   klingen unverändert, nur eben auf anderen Tönen.
//!
//! Der Wert steht im Projekt (`Projekt.varispeed`), ohne Varispeed wird nichts geschrieben.
use serde::{Deserialize, Serialize};

/// Kleinster und größter Wert in Prozent (Logic: −50 % bis +100 %).
pub const VARISPEED_MIN: f64 = -50.0;
pub const VARISPEED_MAX: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VarispeedModus {
    /// Tempo ändert sich, Tonhöhe bleibt
    #[default]
    NurGeschwindigkeit,
    /// Bandmaschine: Tempo und Tonhöhe, alles
    Band,
    /// Audio wie ein Band, Noten um ganze Halbtöne versetzt
    BandUndMidi,
}

impl VarispeedModus {
    pub const ALLE: [VarispeedModus; 3] = [VarispeedModus::NurGeschwindigkeit, VarispeedModus::Band, VarispeedModus::BandUndMidi];

    /// Name wie in Logics Anzeige.
    pub fn text(self) -> &'static str {
        match self {
            VarispeedModus::NurGeschwindigkeit => "Nur Geschwindigkeit",
            VarispeedModus::Band => "Varispeed (Geschwindigkeit und Tonhöhe)",
            VarispeedModus::BandUndMidi => "Varispeed und MIDI",
        }
    }
}

/// Wie die Kopfzeile den Wert zeigt (Logic: Prozent, resultierendes Tempo, Verstimmung).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VarispeedAnzeige {
    #[default]
    Prozent,
    Tempo,
    /// Halbtöne und Cent
    Verstimmung,
}

impl VarispeedAnzeige {
    pub const ALLE: [VarispeedAnzeige; 3] = [VarispeedAnzeige::Prozent, VarispeedAnzeige::Tempo, VarispeedAnzeige::Verstimmung];

    pub fn text(self) -> &'static str {
        match self {
            VarispeedAnzeige::Prozent => "Prozent",
            VarispeedAnzeige::Tempo => "Resultierendes Tempo",
            VarispeedAnzeige::Verstimmung => "Verstimmung (Halbtöne, Cent)",
        }
    }
}

fn ist_standard<T: Default + PartialEq>(x: &T) -> bool {
    *x == T::default()
}

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Varispeed {
    #[serde(default)]
    pub an: bool,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub modus: VarispeedModus,
    /// Abweichung der Geschwindigkeit in Prozent, −50 … +100. 0 = Originalgeschwindigkeit.
    #[serde(default)]
    pub prozent: f64,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub anzeige: VarispeedAnzeige,
}

impl Varispeed {
    /// Ohne Varispeed (Standard): wird nicht ins Projekt geschrieben.
    pub fn ist_standard(&self) -> bool {
        *self == Varispeed::default()
    }

    /// Geschwindigkeit als Faktor (1 = Original), auch wenn Varispeed aus ist.
    pub fn faktor_eingestellt(&self) -> f64 {
        let p = if self.prozent.is_finite() { self.prozent.clamp(VARISPEED_MIN, VARISPEED_MAX) } else { 0.0 };
        1.0 + p / 100.0
    }

    /// Geschwindigkeit, die gerade gilt: 1, wenn Varispeed aus ist.
    pub fn faktor(&self) -> f64 {
        if self.an { self.faktor_eingestellt() } else { 1.0 }
    }

    /// Ändert Varispeed gerade etwas?
    pub fn wirksam(&self) -> bool {
        self.faktor() != 1.0
    }

    /// Verstimmung eines Bands bei dieser Geschwindigkeit in Halbtönen (+100 % = +12).
    pub fn halbtoene(&self) -> f64 {
        12.0 * self.faktor_eingestellt().log2()
    }

    /// Wert aus einer Verstimmung in Halbtönen setzen.
    pub fn halbtoene_setzen(&mut self, halbtoene: f64) {
        self.prozent = ((2f64.powf(halbtoene / 12.0) - 1.0) * 100.0).clamp(VARISPEED_MIN, VARISPEED_MAX);
    }

    /// Um wie viele ganze Halbtöne „Varispeed und MIDI“ die Noten versetzt.
    pub fn noten_versatz(&self) -> i32 {
        if self.an && self.modus == VarispeedModus::BandUndMidi { self.halbtoene().round() as i32 } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Projekt;

    #[test]
    fn faktor_und_verstimmung() {
        let mut v = Varispeed { an: true, prozent: 100.0, ..Default::default() };
        assert_eq!(v.faktor(), 2.0);
        assert!((v.halbtoene() - 12.0).abs() < 1e-12);
        v.prozent = -50.0;
        assert_eq!(v.faktor(), 0.5);
        assert!((v.halbtoene() + 12.0).abs() < 1e-12);
        v.prozent = 500.0;
        assert_eq!(v.faktor(), 2.0, "höchstens +100 %");
        v.prozent = f64::NAN;
        assert_eq!(v.faktor(), 1.0);
        v.halbtoene_setzen(1.0);
        assert!((v.prozent - 5.946_309_435_929_53).abs() < 1e-9);
        assert!((v.halbtoene() - 1.0).abs() < 1e-12);
        v.an = false;
        assert_eq!(v.faktor(), 1.0, "aus: Originalgeschwindigkeit, der Wert bleibt stehen");
        assert!(!v.wirksam());
        // Noten nur im Modus „Varispeed und MIDI“, auf ganze Halbtöne
        let mut v = Varispeed { an: true, modus: VarispeedModus::BandUndMidi, prozent: 25.0, ..Default::default() };
        assert_eq!(v.noten_versatz(), 4);
        v.modus = VarispeedModus::Band;
        assert_eq!(v.noten_versatz(), 0);
    }

    /// Alte Projekte laden unverändert und bleiben beim Speichern bytegleich.
    #[test]
    fn feld_additiv() {
        let mut p = Projekt::neu("Test", 128.0);
        let j = p.als_json();
        assert!(!j.contains("varispeed"), "ohne Varispeed kein neues Feld: {j}");
        assert_eq!(Projekt::aus_json(&j).unwrap().als_json(), j);
        p.varispeed = Varispeed { an: true, modus: VarispeedModus::Band, prozent: -6.0, anzeige: VarispeedAnzeige::Verstimmung };
        let j = p.als_json();
        assert!(j.contains("\"varispeed\"") && j.contains("\"band\"") && j.contains("verstimmung"), "{j}");
        let q = Projekt::aus_json(&j).unwrap();
        assert_eq!(q, p);
        assert_eq!(q.als_json(), j);
        // nur an/aus und Wert: Modus und Anzeige stehen nicht im JSON
        p.varispeed = Varispeed { an: false, prozent: 10.0, ..Default::default() };
        let j = p.als_json();
        assert!(!j.contains("modus\": \"nur") && !j.contains("anzeige"), "{j}");
        assert_eq!(Projekt::aus_json(&j).unwrap(), p);
    }
}
