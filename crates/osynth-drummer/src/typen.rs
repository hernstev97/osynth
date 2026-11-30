//! Ausgabe-Typen des Drummers: Rollen, Raster und das fertige Muster.
//!
//! Die Typen sind bewusst schlicht, damit sie sich ohne Umweg in einen
//! Step-Sequencer schreiben lassen: je Rolle eine Zeile, je Step an/aus und Anschlag.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Instrument einer Zeile. Jedes Werks-Kit liefert für jede Rolle einen Klang.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rolle {
    Kick,
    Snare,
    Clap,
    HatZu,
    HatOffen,
    Ride,
    Becken,
    Rim,
    TomTief,
    TomHoch,
    Shaker,
    Perc,
}

impl Rolle {
    /// Alle Rollen in der Reihenfolge, in der die Zeilen im Muster stehen.
    pub const ALLE: [Rolle; 12] = [
        Rolle::Kick,
        Rolle::Snare,
        Rolle::Clap,
        Rolle::HatZu,
        Rolle::HatOffen,
        Rolle::Ride,
        Rolle::Becken,
        Rolle::Rim,
        Rolle::TomTief,
        Rolle::TomHoch,
        Rolle::Shaker,
        Rolle::Perc,
    ];

    /// Anzeigename.
    pub fn name(self) -> &'static str {
        match self {
            Rolle::Kick => "Kick",
            Rolle::Snare => "Snare",
            Rolle::Clap => "Clap",
            Rolle::HatZu => "Hat zu",
            Rolle::HatOffen => "Hat offen",
            Rolle::Ride => "Ride",
            Rolle::Becken => "Becken",
            Rolle::Rim => "Rim",
            Rolle::TomTief => "Tom tief",
            Rolle::TomHoch => "Tom hoch",
            Rolle::Shaker => "Shaker",
            Rolle::Perc => "Perc",
        }
    }

    /// Kennung für Dateinamen und Schlüssel (wie in der Serde-Form).
    pub fn kennung(self) -> &'static str {
        match self {
            Rolle::Kick => "kick",
            Rolle::Snare => "snare",
            Rolle::Clap => "clap",
            Rolle::HatZu => "hat_zu",
            Rolle::HatOffen => "hat_offen",
            Rolle::Ride => "ride",
            Rolle::Becken => "becken",
            Rolle::Rim => "rim",
            Rolle::TomTief => "tom_tief",
            Rolle::TomHoch => "tom_hoch",
            Rolle::Shaker => "shaker",
            Rolle::Perc => "perc",
        }
    }

    /// Gruppe, deren Regler diese Rolle steuert.
    pub fn gruppe(self) -> Gruppe {
        match self {
            Rolle::Kick => Gruppe::Kick,
            Rolle::Snare | Rolle::Clap => Gruppe::SnareClap,
            Rolle::HatZu | Rolle::HatOffen | Rolle::Ride | Rolle::Becken => Gruppe::Hats,
            Rolle::Rim | Rolle::TomTief | Rolle::TomHoch | Rolle::Shaker | Rolle::Perc => {
                Gruppe::Percussion
            }
        }
    }

    /// Notennummer nach General MIDI (Schlagzeug-Belegung). Für Spuren, auf denen
    /// eine Zeile kein Sample, sondern eine Note an ein Plugin-Instrument schickt.
    pub fn gm_note(self) -> u8 {
        match self {
            Rolle::Kick => 36,
            Rolle::Snare => 38,
            Rolle::Clap => 39,
            Rolle::HatZu => 42,
            Rolle::HatOffen => 46,
            Rolle::Ride => 51,
            Rolle::Becken => 49,
            Rolle::Rim => 37,
            Rolle::TomTief => 45,
            Rolle::TomHoch => 50,
            Rolle::Shaker => 70,
            Rolle::Perc => 56,
        }
    }
}

impl fmt::Display for Rolle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Instrumentgruppe mit eigenem Regler (an/aus, Menge).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gruppe {
    Kick,
    SnareClap,
    Hats,
    Percussion,
}

impl Gruppe {
    pub const ALLE: [Gruppe; 4] = [
        Gruppe::Kick,
        Gruppe::SnareClap,
        Gruppe::Hats,
        Gruppe::Percussion,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Gruppe::Kick => "Kick",
            Gruppe::SnareClap => "Snare/Clap",
            Gruppe::Hats => "Hats",
            Gruppe::Percussion => "Percussion",
        }
    }
}

/// Schrittweite eines Musters: Länge eines Steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Schrittweite {
    Achtel,
    Sechzehntel,
    Zweiunddreissigstel,
    AchtelTriole,
    SechzehntelTriole,
}

impl Schrittweite {
    /// Steps je Viertelnote (ein „Schlag“ im Projektmodell).
    pub fn steps_je_viertel(self) -> u32 {
        match self {
            Schrittweite::Achtel => 2,
            Schrittweite::Sechzehntel => 4,
            Schrittweite::Zweiunddreissigstel => 8,
            Schrittweite::AchtelTriole => 3,
            Schrittweite::SechzehntelTriole => 6,
        }
    }

    /// Länge eines Steps in Schlägen (Viertelnoten).
    pub fn step_in_schlaegen(self) -> f64 {
        1.0 / f64::from(self.steps_je_viertel())
    }

    pub fn name(self) -> &'static str {
        match self {
            Schrittweite::Achtel => "1/8",
            Schrittweite::Sechzehntel => "1/16",
            Schrittweite::Zweiunddreissigstel => "1/32",
            Schrittweite::AchtelTriole => "1/8T",
            Schrittweite::SechzehntelTriole => "1/16T",
        }
    }
}

/// Taktart. Der Drummer spielt 4/4 voll aus. Andere Taktarten mit Vierteln als
/// Zählzeit (2/4 bis 7/4) vereinfacht er: Der 4/4-Takt wird nach der passenden Zahl
/// Viertel abgeschnitten oder von vorn fortgesetzt. Alles andere lehnt
/// [`crate::erzeuge`] mit [`crate::DrummerFehler::TaktartNichtUnterstuetzt`] ab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Taktart {
    pub zaehler: u8,
    pub nenner: u8,
}

impl Taktart {
    pub const VIER_VIERTEL: Taktart = Taktart {
        zaehler: 4,
        nenner: 4,
    };

    pub fn neu(zaehler: u8, nenner: u8) -> Taktart {
        Taktart { zaehler, nenner }
    }

    /// Kann der Drummer diese Taktart spielen (voll oder vereinfacht)?
    pub fn unterstuetzt(self) -> bool {
        self.nenner == 4 && (2..=7).contains(&self.zaehler)
    }
}

impl Default for Taktart {
    fn default() -> Self {
        Taktart::VIER_VIERTEL
    }
}

impl fmt::Display for Taktart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.zaehler, self.nenner)
    }
}

/// Anschlag, den ein ausgeschalteter Step trägt. So lässt sich ein Step im
/// Step-Sequencer von Hand einschalten, ohne dass er stumm oder mit vollem Pegel kommt.
pub const ANSCHLAG_NEUTRAL: u8 = 100;

/// Ein Step einer Zeile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Step {
    pub an: bool,
    /// Anschlag 1…127. Bei ausgeschalteten Steps steht hier [`ANSCHLAG_NEUTRAL`].
    pub anschlag: u8,
}

impl Step {
    pub const AUS: Step = Step {
        an: false,
        anschlag: ANSCHLAG_NEUTRAL,
    };

    pub fn an(anschlag: u8) -> Step {
        Step {
            an: true,
            anschlag: anschlag.clamp(1, 127),
        }
    }
}

impl Default for Step {
    fn default() -> Self {
        Step::AUS
    }
}

/// Eine Zeile des Musters: ein Instrument, ein Step je Rasterplatz über alle Takte.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zeile {
    pub rolle: Rolle,
    /// Länge immer `takte × steps_je_takt` des Musters.
    pub steps: Vec<Step>,
}

impl Zeile {
    /// Eingeschaltete Steps als (Index, Anschlag).
    pub fn schlaege(&self) -> impl Iterator<Item = (usize, u8)> + '_ {
        self.steps
            .iter()
            .enumerate()
            .filter(|(_, s)| s.an)
            .map(|(i, s)| (i, s.anschlag))
    }

    pub fn anzahl(&self) -> usize {
        self.steps.iter().filter(|s| s.an).count()
    }

    pub fn ist_leer(&self) -> bool {
        self.steps.iter().all(|s| !s.an)
    }
}

/// Fertiges Schlagzeugmuster auf einem festen Raster.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrumMuster {
    /// Länge in Takten.
    pub takte: u32,
    pub taktart: Taktart,
    pub schrittweite: Schrittweite,
    /// Steps je Takt (bei 4/4 und 1/16 also 16).
    pub steps_je_takt: usize,
    /// Swing 0…1 zum Durchreichen an das Muster des Step-Sequencers. Die Steps
    /// selbst stehen gerade auf dem Raster. 0 = gerade, 1 = triolisch: Die zweite
    /// Sechzehntel jeder Achtel liegt dann bei 2/3 statt bei 1/2 der Achtel.
    pub swing: f32,
    /// Eine Zeile je Rolle, in der Reihenfolge von [`Rolle::ALLE`]. Enthalten sind
    /// alle Rollen, die der Stil kennt und deren Gruppe eingeschaltet ist, auch wenn
    /// sie gerade keinen Schlag haben. Die Zeilen bleiben so stehen, während man am
    /// Feld zieht.
    pub zeilen: Vec<Zeile>,
}

impl DrumMuster {
    /// Zahl der Steps über alle Takte.
    pub fn steps_gesamt(&self) -> usize {
        self.takte as usize * self.steps_je_takt
    }

    /// Länge in Schlägen (Viertelnoten).
    pub fn laenge_in_schlaegen(&self) -> f64 {
        self.steps_gesamt() as f64 * self.schrittweite.step_in_schlaegen()
    }

    pub fn zeile(&self, rolle: Rolle) -> Option<&Zeile> {
        self.zeilen.iter().find(|z| z.rolle == rolle)
    }

    /// Step einer Rolle. Fehlt die Zeile, ist der Step aus.
    pub fn step(&self, rolle: Rolle, index: usize) -> Step {
        self.zeile(rolle)
            .and_then(|z| z.steps.get(index).copied())
            .unwrap_or(Step::AUS)
    }

    /// Ist der Step dieser Rolle eingeschaltet?
    pub fn an(&self, rolle: Rolle, index: usize) -> bool {
        self.step(rolle, index).an
    }

    /// Zahl aller Schläge.
    pub fn anzahl(&self) -> usize {
        self.zeilen.iter().map(Zeile::anzahl).sum()
    }

    /// Summe aller Anschläge (Maß für die Lautheit des Musters).
    pub fn anschlag_summe(&self) -> u32 {
        self.zeilen
            .iter()
            .flat_map(|z| z.schlaege())
            .map(|(_, a)| u32::from(a))
            .sum()
    }

    /// Position eines Steps in Schlägen ab Musteranfang, gerade auf dem Raster.
    pub fn step_in_schlaegen(&self, index: usize) -> f64 {
        index as f64 * self.schrittweite.step_in_schlaegen()
    }

    /// Position eines Steps in Schlägen mit eingerechnetem Swing. Geswingt wird die
    /// zweite Sechzehntel jeder Achtel (bei 1/32 auch die 32stel, die an ihr hängen).
    /// Bei Achteln und Triolen gibt es keinen Swing. Gedacht für Vorhören und Tests;
    /// der Step-Sequencer rechnet seinen Swing selbst.
    pub fn step_in_schlaegen_mit_swing(&self, index: usize) -> f64 {
        let gerade = self.step_in_schlaegen(index);
        let je_achtel = match self.schrittweite {
            Schrittweite::Sechzehntel => 2,
            Schrittweite::Zweiunddreissigstel => 4,
            _ => return gerade,
        };
        let in_achtel = index % je_achtel;
        if in_achtel < je_achtel / 2 {
            return gerade;
        }
        // Zweite Hälfte der Achtel: von 1/2 auf bis zu 2/3 der Achtel (0,5 Schläge).
        gerade + f64::from(self.swing.clamp(0.0, 1.0)) * 0.5 / 6.0
    }

    /// Dasselbe Muster auf einer anderen Schrittweite. `None`, wenn ein Schlag
    /// nicht auf das neue Raster fällt (z. B. 32stel-Roll nach 1/16).
    pub fn auf_schrittweite(&self, neu: Schrittweite) -> Option<DrumMuster> {
        let alt = self.schrittweite.steps_je_viertel() as usize;
        let ziel = neu.steps_je_viertel() as usize;
        let viertel = self.steps_je_takt / alt;
        let steps_je_takt = viertel * ziel;
        let gesamt = self.takte as usize * steps_je_takt;
        let mut zeilen = Vec::with_capacity(self.zeilen.len());
        for z in &self.zeilen {
            let mut steps = vec![Step::AUS; gesamt];
            for (i, anschlag) in z.schlaege() {
                if !(i * ziel).is_multiple_of(alt) {
                    return None;
                }
                steps[i * ziel / alt] = Step::an(anschlag);
            }
            zeilen.push(Zeile {
                rolle: z.rolle,
                steps,
            });
        }
        Some(DrumMuster {
            takte: self.takte,
            taktart: self.taktart,
            schrittweite: neu,
            steps_je_takt,
            swing: self.swing,
            zeilen,
        })
    }

    /// Muster als Text, eine Zeile je Rolle, Takte durch `|` getrennt.
    /// `X` = laut (ab 100), `x` = mittel, `o` = leise (unter 50), `.` = aus.
    pub fn als_text(&self) -> String {
        let mut text = String::new();
        let viertel = (self.steps_je_takt / self.taktart.zaehler.max(1) as usize).max(1);
        for z in &self.zeilen {
            text.push_str(&format!("{:<10}", z.rolle.name()));
            for (i, s) in z.steps.iter().enumerate() {
                if i % self.steps_je_takt == 0 {
                    text.push('|');
                } else if i % viertel == 0 {
                    text.push(' ');
                }
                text.push(match (s.an, s.anschlag) {
                    (false, _) => '.',
                    (true, a) if a >= 100 => 'X',
                    (true, a) if a >= 50 => 'x',
                    _ => 'o',
                });
            }
            text.push_str("|\n");
        }
        text
    }
}
