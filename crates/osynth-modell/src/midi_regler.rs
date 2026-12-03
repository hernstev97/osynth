//! MIDI-Regler in MIDI-Clips (OSY-24): Controller (CC), Pitchbend und Kanal-Aftertouch.
//!
//! Ein MIDI-Clip trägt neben seinen Noten beliebig viele [`ReglerSpur`]en, je eine für einen
//! Regler auf einem MIDI-Kanal. Eine Spur ist eine Folge von [`ReglerPunkt`]en (Schläge ab
//! Clip-Anfang wie bei Noten, Rohwert wie im MIDI-Strom).
//!
//! ## Verlauf zwischen den Punkten
//! * **Stetige Regler** (Pitchbend, Modulation, Expression, jeder andere CC, Aftertouch):
//!   gerade Linie von Punkt zu Punkt. Ein Sprung sind zwei Punkte kurz hintereinander.
//! * **Schalter** (Sustain und die übrigen Pedale, CC 64–69): der Wert gilt, bis der nächste
//!   Punkt kommt.
//!
//! ## Wert außerhalb der Punkte
//! Vor dem ersten Punkt eines Clips und außerhalb aller Clips gilt der **Ruhewert**
//! ([`ReglerArt::ruhe`]): Pitchbend in der Mitte, Modulation, Pedale und Aftertouch auf 0,
//! Expression auf 127 (wie „Reset All Controllers“, MIDI RP-015). Alle anderen CCs haben
//! keinen Ruhewert: Dort bleibt stehen, was zuletzt gesendet wurde (ein Filter, das per
//! CC 74 offen steht, fährt beim Stop nicht zu).
use serde::{Deserialize, Serialize};

use crate::MidiClip;

/// Mitte des Pitchbends (kein Bend).
pub const PITCHBEND_MITTE: u16 = 8192;
/// Größter Pitchbend-Wert (14 Bit).
pub const PITCHBEND_MAX: u16 = 16383;

/// Welcher Regler.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReglerArt {
    /// Pitchbend, 14 Bit: 0 … 16383, Mitte 8192
    Pitchbend,
    /// Controller mit dieser Nummer (0 … 127), Wert 0 … 127
    Cc(u8),
    /// Kanal-Aftertouch (Channel Pressure), 0 … 127
    Aftertouch,
}

impl ReglerArt {
    pub const MODULATION: ReglerArt = ReglerArt::Cc(1);
    pub const EXPRESSION: ReglerArt = ReglerArt::Cc(11);
    pub const SUSTAIN: ReglerArt = ReglerArt::Cc(64);

    /// Die Regler, die die Auswahl in der Pianoroll immer anbietet.
    pub const STANDARD: [ReglerArt; 5] =
        [ReglerArt::Pitchbend, ReglerArt::MODULATION, ReglerArt::SUSTAIN, ReglerArt::EXPRESSION, ReglerArt::Aftertouch];

    /// Größter Rohwert: 16383 beim Pitchbend, sonst 127.
    pub fn max(self) -> u16 {
        match self {
            ReglerArt::Pitchbend => PITCHBEND_MAX,
            _ => 127,
        }
    }

    /// Schalter (Pedale, CC 64–69): an ab 64, kein Verlauf zwischen den Punkten.
    pub fn schalter(self) -> bool {
        matches!(self, ReglerArt::Cc(64..=69))
    }

    /// Haltepedale: Sie lassen Noten weiterklingen. Bei einem Sprung in der Wiedergabe
    /// werden sie kurz gelöst, damit nichts hängen bleibt.
    pub fn haltepedal(self) -> bool {
        matches!(self, ReglerArt::Cc(64 | 66 | 69))
    }

    /// Ruhewert, auf den der Regler außerhalb seiner Punkte zurückgeht. `None` = bleibt stehen.
    pub fn ruhe(self) -> Option<u16> {
        match self {
            ReglerArt::Pitchbend => Some(PITCHBEND_MITTE),
            ReglerArt::Aftertouch => Some(0),
            ReglerArt::Cc(1) | ReglerArt::Cc(64..=69) => Some(0),
            ReglerArt::Cc(11) => Some(127),
            ReglerArt::Cc(_) => None,
        }
    }

    /// Wert, mit dem ein neuer Punkt ohne Vorgabe beginnt (Ruhewert, sonst 0).
    pub fn grundwert(self) -> u16 {
        self.ruhe().unwrap_or(0)
    }

    /// Rohwert auf den gültigen Bereich bringen; Schalter werden zu 0 oder 127.
    pub fn begrenzen(self, wert: f64) -> u16 {
        let max = self.max();
        let w = if wert.is_finite() { wert.round().clamp(0.0, max as f64) as u16 } else { self.grundwert() };
        if self.schalter() { if w >= 64 { 127 } else { 0 } } else { w }
    }

    /// Bekannter Name eines Controllers, sonst `None`.
    fn cc_name(nr: u8) -> Option<&'static str> {
        Some(match nr {
            1 => "Modulation",
            2 => "Breath",
            5 => "Portamento-Zeit",
            7 => "Lautstärke",
            10 => "Pan",
            11 => "Expression",
            64 => "Sustain",
            65 => "Portamento",
            66 => "Sostenuto",
            67 => "Soft-Pedal",
            68 => "Legato",
            69 => "Hold 2",
            71 => "Resonanz",
            72 => "Release",
            73 => "Attack",
            74 => "Cutoff",
            91 => "Hall",
            93 => "Chorus",
            _ => return None,
        })
    }

    /// Kurzer Name für Knopf und Tooltip: „Pitchbend“, „Modulation“, „Sustain“, „CC 20“.
    pub fn name(self) -> String {
        match self {
            ReglerArt::Pitchbend => "Pitchbend".into(),
            ReglerArt::Aftertouch => "Aftertouch".into(),
            ReglerArt::Cc(nr) => Self::cc_name(nr).map(str::to_string).unwrap_or_else(|| format!("CC {nr}")),
        }
    }

    /// Name mit Controller-Nummer für Listen: „Modulation (CC 1)“, „CC 20“, „Pitchbend“.
    pub fn name_lang(self) -> String {
        match self {
            ReglerArt::Cc(nr) => match Self::cc_name(nr) {
                Some(n) => format!("{n} (CC {nr})"),
                None => format!("CC {nr}"),
            },
            _ => self.name(),
        }
    }

    /// Wert als Text: Pitchbend um die Mitte („+2048“, „0“, „−8192“), Schalter „an“/„aus“,
    /// sonst die Zahl.
    pub fn wert_text(self, wert: u16) -> String {
        match self {
            ReglerArt::Pitchbend => {
                let d = wert as i32 - PITCHBEND_MITTE as i32;
                match d {
                    0 => "0".into(),
                    d if d > 0 => format!("+{d}"),
                    d => format!("\u{2212}{}", -d),
                }
            }
            a if a.schalter() => if wert >= 64 { "an".into() } else { "aus".into() },
            _ => wert.to_string(),
        }
    }

    /// MIDI-Bytes für diesen Regler auf `kanal` (0 … 15) mit Rohwert `wert`.
    pub fn midi(self, kanal: u8, wert: u16) -> [u8; 3] {
        let k = kanal & 0x0F;
        let w = wert.min(self.max());
        match self {
            ReglerArt::Pitchbend => [0xE0 | k, (w & 0x7F) as u8, (w >> 7) as u8],
            ReglerArt::Cc(nr) => [0xB0 | k, nr & 0x7F, w as u8],
            ReglerArt::Aftertouch => [0xD0 | k, w as u8, 0],
        }
    }

    /// Regler, Kanal und Rohwert aus MIDI-Bytes. Noten, Poly-Aftertouch, Programmwechsel und
    /// die Kanalmodus-Befehle (CC 120–127) sind keine Regler.
    pub fn aus_midi(daten: [u8; 3]) -> Option<(ReglerArt, u8, u16)> {
        let k = daten[0] & 0x0F;
        match daten[0] & 0xF0 {
            0xB0 if daten[1] < 120 => Some((ReglerArt::Cc(daten[1]), k, (daten[2] & 0x7F) as u16)),
            0xD0 => Some((ReglerArt::Aftertouch, k, (daten[1] & 0x7F) as u16)),
            0xE0 => Some((ReglerArt::Pitchbend, k, (((daten[2] & 0x7F) as u16) << 7) | (daten[1] & 0x7F) as u16)),
            _ => None,
        }
    }
}

/// Ein Punkt einer Regler-Spur.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReglerPunkt {
    /// Schläge ab Clip-Anfang (wie `Note::start`)
    pub zeit: f64,
    /// Rohwert: 0 … 127, beim Pitchbend 0 … 16383 (Mitte 8192)
    pub wert: u16,
}

/// Alle Punkte eines Reglers auf einem MIDI-Kanal in einem Clip, nach `zeit` sortiert.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReglerSpur {
    pub art: ReglerArt,
    /// MIDI-Kanal 0 … 15 (wie `Note::kanal`)
    #[serde(default, skip_serializing_if = "kanal_null")]
    pub kanal: u8,
    pub punkte: Vec<ReglerPunkt>,
}

fn kanal_null(k: &u8) -> bool {
    *k == 0
}

impl ReglerSpur {
    pub fn neu(art: ReglerArt, kanal: u8) -> ReglerSpur {
        ReglerSpur { art, kanal: kanal & 0x0F, punkte: Vec::new() }
    }

    /// Punkte nach Zeit ordnen (stabil: gleichzeitige Punkte behalten ihre Reihenfolge, der
    /// letzte gilt) und unbrauchbare (NaN) entfernen.
    pub fn sortieren(&mut self) {
        self.punkte.retain(|p| p.zeit.is_finite());
        self.punkte.sort_by(|a, b| a.zeit.total_cmp(&b.zeit));
    }

    /// Index des letzten Punkts mit `zeit ≤ t`.
    pub fn index_bei(&self, t: f64) -> Option<usize> {
        self.punkte.partition_point(|p| p.zeit <= t).checked_sub(1)
    }

    /// Wert bei `t` (Schläge ab Clip-Anfang): Linie bzw. Stufe wie im Modulkommentar.
    /// `None` vor dem ersten Punkt.
    pub fn wert_bei(&self, t: f64) -> Option<f64> {
        let i = self.index_bei(t)?;
        let a = self.punkte[i];
        match self.punkte.get(i + 1) {
            Some(b) if !self.art.schalter() && b.zeit > a.zeit => {
                let f = ((t - a.zeit) / (b.zeit - a.zeit)).clamp(0.0, 1.0);
                Some(a.wert as f64 + (b.wert as f64 - a.wert as f64) * f)
            }
            _ => Some(a.wert as f64),
        }
    }

    /// Punkt einsortieren; liefert seinen Index. Hinter gleichzeitigen Punkten.
    pub fn einfuegen(&mut self, zeit: f64, wert: u16) -> usize {
        let i = self.punkte.partition_point(|p| p.zeit <= zeit);
        self.punkte.insert(i, ReglerPunkt { zeit, wert: wert.min(self.art.max()) });
        i
    }
}

impl MidiClip {
    /// Regler-Spur für `art`. Gibt es sie auf mehreren Kanälen, die mit dem kleinsten Kanal.
    pub fn regler_spur(&self, art: ReglerArt) -> Option<&ReglerSpur> {
        self.regler.iter().filter(|r| r.art == art).min_by_key(|r| r.kanal)
    }

    /// Index der Spur aus [`MidiClip::regler_spur`].
    pub fn regler_index(&self, art: ReglerArt) -> Option<usize> {
        self.regler.iter().enumerate().filter(|(_, r)| r.art == art).min_by_key(|(_, r)| r.kanal).map(|(i, _)| i)
    }

    /// Regler-Spur für `art` zum Bearbeiten; fehlt sie, entsteht sie auf dem Kanal der Noten
    /// (der ersten Note, sonst Kanal 0).
    pub fn regler_spur_mut(&mut self, art: ReglerArt) -> &mut ReglerSpur {
        let i = match self.regler_index(art) {
            Some(i) => i,
            None => {
                let kanal = self.noten.first().map(|n| n.kanal).unwrap_or(0);
                self.regler.push(ReglerSpur::neu(art, kanal));
                self.regler.len() - 1
            }
        };
        &mut self.regler[i]
    }

    /// Spuren ohne Punkte entfernen (damit ein geleerter Regler nichts im Projekt hinterlässt).
    pub fn regler_aufraeumen(&mut self) {
        self.regler.retain(|r| !r.punkte.is_empty());
    }

    /// Welche Regler haben in diesem Clip Punkte? Ohne Doppelte, in fester Reihenfolge
    /// (Pitchbend, CCs nach Nummer, Aftertouch).
    pub fn regler_arten(&self) -> Vec<ReglerArt> {
        let mut v: Vec<ReglerArt> = self.regler.iter().filter(|r| !r.punkte.is_empty()).map(|r| r.art).collect();
        v.sort();
        v.dedup();
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ClipInhalt, Note, Projekt, SpurArt};

    fn spur(art: ReglerArt, punkte: &[(f64, u16)]) -> ReglerSpur {
        ReglerSpur { art, kanal: 0, punkte: punkte.iter().map(|&(zeit, wert)| ReglerPunkt { zeit, wert }).collect() }
    }

    /// Projekte von vor OSY-24 laden unverändert und bleiben beim Speichern bytegleich.
    #[test]
    fn altes_projekt_bytegleich() {
        let mut p = Projekt::neu("Alt", 120.0);
        let noten = vec![Note { tonhoehe: 60, start: 0.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false }];
        p.spur_hinzufuegen("Lead", SpurArt::Midi).clip_hinzufuegen("Hook", 0.0, 4.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
        let j = p.als_json();
        assert!(!j.contains("regler"), "ohne Regler kein neues Feld: {j}");
        // so sah ein MIDI-Clip vor OSY-24 aus
        assert!(j.contains("\"art\": \"midi\",\n            \"noten\": ["), "{j}");
        let q = Projekt::aus_json(&j).unwrap();
        assert_eq!(p, q);
        assert_eq!(q.als_json(), j, "bytegleich nach Laden und Speichern");
    }

    #[test]
    fn rundlauf_mit_reglern() {
        let mut p = Projekt::neu("Neu", 120.0);
        let c = p.spur_hinzufuegen("Lead", SpurArt::Midi).clip_hinzufuegen("Hook", 0.0, 4.0, ClipInhalt::Midi(MidiClip::default()));
        let ClipInhalt::Midi(m) = &mut c.inhalt else { unreachable!() };
        m.regler.push(spur(ReglerArt::Pitchbend, &[(0.0, 8192), (1.0, 16383), (2.0, 0)]));
        m.regler.push(spur(ReglerArt::SUSTAIN, &[(0.5, 127), (3.0, 0)]));
        m.regler.push(ReglerSpur { art: ReglerArt::Cc(74), kanal: 3, punkte: vec![ReglerPunkt { zeit: 0.25, wert: 99 }] });
        m.regler.push(spur(ReglerArt::Aftertouch, &[(1.5, 64)]));
        let j = p.als_json();
        assert!(j.contains("\"pitchbend\"") && j.contains("\"cc\": 64") && j.contains("\"aftertouch\""), "{j}");
        assert!(j.contains("16383"), "Pitchbend in voller Auflösung: {j}");
        let q = Projekt::aus_json(&j).unwrap();
        assert_eq!(p, q);
        assert_eq!(q.als_json(), j);
    }

    #[test]
    fn midi_bytes_hin_und_zurueck() {
        for (art, kanal, wert) in [
            (ReglerArt::Pitchbend, 0u8, 0u16),
            (ReglerArt::Pitchbend, 5, 8192),
            (ReglerArt::Pitchbend, 15, 16383),
            (ReglerArt::Pitchbend, 2, 8193),
            (ReglerArt::MODULATION, 0, 127),
            (ReglerArt::SUSTAIN, 9, 0),
            (ReglerArt::Cc(119), 1, 77),
            (ReglerArt::Aftertouch, 4, 100),
        ] {
            assert_eq!(ReglerArt::aus_midi(art.midi(kanal, wert)), Some((art, kanal, wert)), "{art:?}");
        }
        assert_eq!(ReglerArt::Pitchbend.midi(0, 8193), [0xE0, 1, 64], "LSB zuerst");
        assert_eq!(ReglerArt::aus_midi([0x90, 60, 100]), None, "Noten sind keine Regler");
        assert_eq!(ReglerArt::aus_midi([0xB0, 123, 0]), None, "All Notes Off ist kein Regler");
        assert_eq!(ReglerArt::aus_midi([0xA0, 60, 50]), None, "Poly-Aftertouch nicht");
    }

    #[test]
    fn verlauf_linie_und_stufe() {
        let pb = spur(ReglerArt::Pitchbend, &[(1.0, 8192), (2.0, 10192), (2.0, 4000), (3.0, 4000)]);
        assert_eq!(pb.wert_bei(0.5), None, "vor dem ersten Punkt");
        assert_eq!(pb.wert_bei(1.0), Some(8192.0));
        assert_eq!(pb.wert_bei(1.5), Some(9192.0), "Linie");
        assert_eq!(pb.wert_bei(2.0), Some(4000.0), "bei gleichzeitigen Punkten gilt der letzte (Sprung)");
        assert_eq!(pb.wert_bei(9.0), Some(4000.0), "hinter dem letzten Punkt bleibt der Wert");
        let pedal = spur(ReglerArt::SUSTAIN, &[(1.0, 127), (2.0, 0)]);
        assert_eq!(pedal.wert_bei(1.9), Some(127.0), "Schalter: Stufe bis zum nächsten Punkt");
        assert_eq!(pedal.wert_bei(2.0), Some(0.0));
    }

    #[test]
    fn ruhewerte_und_grenzen() {
        assert_eq!(ReglerArt::Pitchbend.ruhe(), Some(8192));
        assert_eq!(ReglerArt::MODULATION.ruhe(), Some(0));
        assert_eq!(ReglerArt::SUSTAIN.ruhe(), Some(0));
        assert_eq!(ReglerArt::EXPRESSION.ruhe(), Some(127));
        assert_eq!(ReglerArt::Cc(7).ruhe(), None, "Lautstärke fährt beim Stop nicht auf 0");
        assert_eq!(ReglerArt::Cc(74).ruhe(), None);
        assert_eq!(ReglerArt::Pitchbend.begrenzen(99999.0), 16383);
        assert_eq!(ReglerArt::MODULATION.begrenzen(-3.0), 0);
        assert_eq!(ReglerArt::MODULATION.begrenzen(63.6), 64);
        assert_eq!(ReglerArt::SUSTAIN.begrenzen(63.0), 0, "Schalter: aus");
        assert_eq!(ReglerArt::SUSTAIN.begrenzen(64.0), 127, "Schalter: an");
        assert_eq!(ReglerArt::Pitchbend.wert_text(8192), "0");
        assert_eq!(ReglerArt::Pitchbend.wert_text(16383), "+8191");
        assert_eq!(ReglerArt::Pitchbend.wert_text(0), "\u{2212}8192");
        assert_eq!(ReglerArt::SUSTAIN.wert_text(127), "an");
        assert_eq!(ReglerArt::Cc(20).name(), "CC 20");
        assert_eq!(ReglerArt::MODULATION.name_lang(), "Modulation (CC 1)");
    }

    #[test]
    fn spur_finden_und_anlegen() {
        let mut m = MidiClip { noten: vec![Note { tonhoehe: 60, start: 0.0, laenge: 1.0, anschlag: 100, kanal: 2, stumm: false }], ..Default::default() };
        assert!(m.regler_spur(ReglerArt::MODULATION).is_none());
        let r = m.regler_spur_mut(ReglerArt::MODULATION);
        assert_eq!(r.kanal, 2, "neue Spur auf dem Kanal der Noten");
        assert_eq!(r.einfuegen(1.0, 50), 0);
        assert_eq!(r.einfuegen(0.5, 20), 0);
        assert_eq!(r.einfuegen(1.0, 60), 2, "hinter gleichzeitigen Punkten");
        m.regler.push(ReglerSpur::neu(ReglerArt::MODULATION, 0));
        assert_eq!(m.regler_spur(ReglerArt::MODULATION).unwrap().kanal, 0, "kleinster Kanal zuerst");
        assert_eq!(m.regler_arten(), vec![ReglerArt::MODULATION]);
        m.regler_aufraeumen();
        assert_eq!(m.regler.len(), 1, "leere Spur ist weg");
    }
}
