//! Notenskalen für die Pianoroll-Skalenquantisierung (Entscheidung E, 1.12.2026).
//!
//! Eine [`Notenskala`] besteht aus Grundton (0 = C … 11 = H) und [`TonleiterArt`].
//! Sie lässt sich aus `Projekt::tonart` (z. B. `"F-Moll"`, `"C-Dur"`, `"Gis-Moll"`)
//! parsen und zusätzlich pro Spur oder pro MIDI-Clip überschreiben.

use serde::{Deserialize, Serialize};

/// Grundton-Namen für Dur- und Dur-nahe Skalen (identisch zu `kopf.rs`).
pub const GRUNDTOENE_DUR: [&str; 12] = ["C", "Des", "D", "Es", "E", "F", "Fis", "G", "As", "A", "B", "H"];
/// Grundton-Namen für Moll- und Moll-nahe Skalen (identisch zu `kopf.rs`).
pub const GRUNDTOENE_MOLL: [&str; 12] = ["C", "Cis", "D", "Es", "E", "F", "Fis", "G", "Gis", "A", "B", "H"];

/// Gebräuchliche Tonleitern für die MIDI-Skalenquantisierung.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TonleiterArt {
    #[default]
    Dur,
    Moll,
    HarmonischMoll,
    MelodischMoll,
    Dorisch,
    Phrygisch,
    Lydisch,
    Mixolydisch,
    PentatonikDur,
    PentatonikMoll,
    Blues,
}

impl TonleiterArt {
    pub const ALLE: [TonleiterArt; 11] = [
        TonleiterArt::Dur,
        TonleiterArt::Moll,
        TonleiterArt::HarmonischMoll,
        TonleiterArt::MelodischMoll,
        TonleiterArt::Dorisch,
        TonleiterArt::Phrygisch,
        TonleiterArt::Lydisch,
        TonleiterArt::Mixolydisch,
        TonleiterArt::PentatonikDur,
        TonleiterArt::PentatonikMoll,
        TonleiterArt::Blues,
    ];

    /// Halbton-Abstände vom Grundton (0…11, streng aufsteigend).
    pub const fn halbtoene(self) -> &'static [u8] {
        match self {
            TonleiterArt::Dur => &[0, 2, 4, 5, 7, 9, 11],
            TonleiterArt::Moll => &[0, 2, 3, 5, 7, 8, 10],
            TonleiterArt::HarmonischMoll => &[0, 2, 3, 5, 7, 8, 11],
            TonleiterArt::MelodischMoll => &[0, 2, 3, 5, 7, 9, 11],
            TonleiterArt::Dorisch => &[0, 2, 3, 5, 7, 9, 10],
            TonleiterArt::Phrygisch => &[0, 1, 3, 5, 7, 8, 10],
            TonleiterArt::Lydisch => &[0, 2, 4, 6, 7, 9, 11],
            TonleiterArt::Mixolydisch => &[0, 2, 4, 5, 7, 9, 10],
            TonleiterArt::PentatonikDur => &[0, 2, 4, 7, 9],
            TonleiterArt::PentatonikMoll => &[0, 3, 5, 7, 10],
            TonleiterArt::Blues => &[0, 3, 5, 6, 7, 10],
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            TonleiterArt::Dur => "Dur",
            TonleiterArt::Moll => "Moll",
            TonleiterArt::HarmonischMoll => "Harmonisch Moll",
            TonleiterArt::MelodischMoll => "Melodisch Moll",
            TonleiterArt::Dorisch => "Dorisch",
            TonleiterArt::Phrygisch => "Phrygisch",
            TonleiterArt::Lydisch => "Lydisch",
            TonleiterArt::Mixolydisch => "Mixolydisch",
            TonleiterArt::PentatonikDur => "Pentatonik Dur",
            TonleiterArt::PentatonikMoll => "Pentatonik Moll",
            TonleiterArt::Blues => "Blues",
        }
    }

    /// Kurzname für schmale Knöpfe (z. B. „F-Moll“, „D-Dorisch“, „A-Pent. Moll“).
    pub const fn kurzname(self) -> &'static str {
        match self {
            TonleiterArt::Dur => "Dur",
            TonleiterArt::Moll => "Moll",
            TonleiterArt::HarmonischMoll => "Harm. Moll",
            TonleiterArt::MelodischMoll => "Mel. Moll",
            TonleiterArt::Dorisch => "Dorisch",
            TonleiterArt::Phrygisch => "Phrygisch",
            TonleiterArt::Lydisch => "Lydisch",
            TonleiterArt::Mixolydisch => "Mixolydisch",
            TonleiterArt::PentatonikDur => "Pent. Dur",
            TonleiterArt::PentatonikMoll => "Pent. Moll",
            TonleiterArt::Blues => "Blues",
        }
    }

    /// Nutzt Moll-Benennung für den Grundton (Cis/Gis statt Des/As)?
    pub const fn moll_namen(self) -> bool {
        matches!(
            self,
            TonleiterArt::Moll
                | TonleiterArt::HarmonischMoll
                | TonleiterArt::MelodischMoll
                | TonleiterArt::Dorisch
                | TonleiterArt::Phrygisch
                | TonleiterArt::PentatonikMoll
                | TonleiterArt::Blues
        )
    }
}

/// Eine musikalische Skala (Grundton 0 = C … 11 = H + Tonleiter-Art).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Notenskala {
    /// 0 = C, 1 = Cis/Des, 2 = D, …, 11 = H
    pub grundton: u8,
    pub art: TonleiterArt,
}

impl Notenskala {
    pub const fn neu(grundton: u8, art: TonleiterArt) -> Self {
        Notenskala {
            grundton: grundton % 12,
            art,
        }
    }

    /// Grundton-Name passend zur Tonleiter-Art (z. B. `"Cis"` in Moll, `"Des"` in Dur).
    pub fn grundton_name(self) -> &'static str {
        let i = (self.grundton % 12) as usize;
        if self.art.moll_namen() {
            GRUNDTOENE_MOLL[i]
        } else {
            GRUNDTOENE_DUR[i]
        }
    }

    /// Lesbare Bezeichnung, kompatibel zu `Projekt::tonart` (z. B. `"F-Moll"`, `"C-Dur"`).
    pub fn text(self) -> String {
        format!("{}-{}", self.grundton_name(), self.art.name())
    }

    /// Kompakte Anzeige für die Editor-Kopfzeile (z. B. `"F-Moll"`, `"A-Pent. Moll"`).
    pub fn kurztext(self) -> String {
        format!("{}-{}", self.grundton_name(), self.art.kurzname())
    }

    /// Parst eine Tonart-Zeichenkette wie `"F-Moll"`, `"C-Dur"`, `"Gis-Moll"`, `"D-Dorisch"`
    /// oder englische Schreibweisen wie `"F# Minor"`, `"Bb Major"`.
    pub fn aus_tonart(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.is_empty() {
            return None;
        }
        // Am ersten `-` oder Leerzeichen trennen (z. B. "F-Moll", "A-Pentatonik Moll", "C# minor")
        let (ton_teil, art_teil) = match s.find(['-', ' ']) {
            Some(pos) => (&s[..pos], s[pos + 1..].trim()),
            None => (s, "dur"),
        };
        let grundton = grundton_parsen(ton_teil)?;
        let art = art_parsen(art_teil)?;
        Some(Notenskala { grundton, art })
    }

    /// Liegt die MIDI-Tonhöhe (0…127) in dieser Skala?
    pub fn enthaelt(self, ton: u8) -> bool {
        let rel = (ton % 12 + 12 - (self.grundton % 12)) % 12;
        self.art.halbtoene().contains(&rel)
    }

    /// Rastet eine MIDI-Tonhöhe (0…127) auf den nächstgelegenen Skalenton ein.
    /// Bei exakt gleichem Abstand (1 Halbton zu beiden Nachbarn) wird der tiefere
    /// Skalenton gewählt (außer am unteren Rand 0).
    pub fn einrasten(self, ton: u8) -> u8 {
        let ton = ton.min(127);
        if self.enthaelt(ton) {
            return ton;
        }
        for d in 1..=12u8 {
            if let Some(unten) = ton.checked_sub(d)
                && self.enthaelt(unten)
            {
                return unten;
            }
            if ton + d <= 127 && self.enthaelt(ton + d) {
                return ton + d;
            }
        }
        ton
    }

    /// Bewegt eine MIDI-Tonhöhe um `stufen` Skalenstufen nach oben (`> 0`) oder unten (`< 0`).
    /// Liegt der Ausgangston außerhalb der Skala, wird zuerst eingerastet.
    pub fn schritt(self, ton: u8, stufen: i32) -> u8 {
        let mut t = self.einrasten(ton) as i32;
        if stufen == 0 {
            return t as u8;
        }
        let richtung = stufen.signum();
        let mut rest = stufen.abs();
        while rest > 0 {
            let mut k = t + richtung;
            let mut gefunden = None;
            while (0..=127).contains(&k) {
                if self.enthaelt(k as u8) {
                    gefunden = Some(k);
                    break;
                }
                k += richtung;
            }
            match gefunden {
                Some(neu) => {
                    t = neu;
                    rest -= 1;
                }
                None => break,
            }
        }
        t.clamp(0, 127) as u8
    }
}

fn grundton_parsen(s: &str) -> Option<u8> {
    match s.trim().to_lowercase().as_str() {
        "c" | "his" | "b#" => Some(0),
        "cis" | "des" | "c#" | "db" => Some(1),
        "d" => Some(2),
        "dis" | "es" | "d#" | "eb" => Some(3),
        "e" | "fes" | "fb" => Some(4),
        "f" | "eis" | "e#" => Some(5),
        "fis" | "ges" | "f#" | "gb" => Some(6),
        "g" => Some(7),
        "gis" | "as" | "g#" | "ab" => Some(8),
        "a" => Some(9),
        "ais" | "b" | "bes" | "a#" | "bb" => Some(10),
        "h" | "ces" | "cb" => Some(11),
        _ => None,
    }
}

fn art_parsen(s: &str) -> Option<TonleiterArt> {
    let k = s.trim().to_lowercase().replace(['-', '_'], " ");
    let k = k.split_whitespace().collect::<Vec<_>>().join(" ");
    match k.as_str() {
        "" | "dur" | "major" | "maj" | "ionisch" => Some(TonleiterArt::Dur),
        "moll" | "minor" | "min" | "m" | "natuerlich moll" | "natürlich moll" | "aeolisch" | "äolisch" => Some(TonleiterArt::Moll),
        "harmonisch moll" | "harm moll" | "harm. moll" | "harmonic minor" => Some(TonleiterArt::HarmonischMoll),
        "melodisch moll" | "mel moll" | "mel. moll" | "melodic minor" => Some(TonleiterArt::MelodischMoll),
        "dorisch" | "dorian" => Some(TonleiterArt::Dorisch),
        "phrygisch" | "phrygian" => Some(TonleiterArt::Phrygisch),
        "lydisch" | "lydian" => Some(TonleiterArt::Lydisch),
        "mixolydisch" | "mixolydian" => Some(TonleiterArt::Mixolydisch),
        "pentatonik dur" | "pent dur" | "pent. dur" | "major pentatonic" => Some(TonleiterArt::PentatonikDur),
        "pentatonik moll" | "pent moll" | "pent. moll" | "minor pentatonic" => Some(TonleiterArt::PentatonikMoll),
        "blues" => Some(TonleiterArt::Blues),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_kopf_tonarten_parsen_und_rundreise() {
        for (i, &t) in GRUNDTOENE_DUR.iter().enumerate() {
            let s = format!("{t}-Dur");
            let sk = Notenskala::aus_tonart(&s).expect(&s);
            assert_eq!(sk, Notenskala::neu(i as u8, TonleiterArt::Dur));
            assert_eq!(sk.text(), s);
        }
        for (i, &t) in GRUNDTOENE_MOLL.iter().enumerate() {
            let s = format!("{t}-Moll");
            let sk = Notenskala::aus_tonart(&s).expect(&s);
            assert_eq!(sk, Notenskala::neu(i as u8, TonleiterArt::Moll));
            assert_eq!(sk.text(), s);
        }
    }

    #[test]
    fn c_dur_einrasten_und_schritt() {
        let c_dur = Notenskala::neu(0, TonleiterArt::Dur);
        assert!(c_dur.enthaelt(60)); // C3
        assert!(!c_dur.enthaelt(61)); // Cis3
        assert_eq!(c_dur.einrasten(60), 60);
        assert_eq!(c_dur.einrasten(61), 60); // gleicher Abstand → tieferer Ton C3
        assert_eq!(c_dur.einrasten(63), 62); // Es3 → D3
        assert_eq!(c_dur.schritt(60, 1), 62); // C3 → D3
        assert_eq!(c_dur.schritt(60, 2), 64); // C3 → E3
        assert_eq!(c_dur.schritt(60, -1), 59); // C3 → H2
        assert_eq!(c_dur.schritt(60, 7), 72); // C3 → C4
    }

    #[test]
    fn pentatonik_einrasten_naechster_ton() {
        // C-Pentatonik Moll: C(0), Es(3), F(5), G(7), B(10)
        let sk = Notenskala::neu(0, TonleiterArt::PentatonikMoll);
        assert_eq!(sk.einrasten(61), 60); // Cis(1): Abstand 1 zu C, 2 zu Es → C
        assert_eq!(sk.einrasten(62), 63); // D(2): Abstand 2 zu C, 1 zu Es → Es
        assert_eq!(sk.einrasten(127), 127); // G9 ist in C-Pentatonik Moll
        assert_eq!(sk.einrasten(0), 0);
    }
}
