//! Einstellungen des Drummers. Sie werden im Projekt gespeichert (Serde) und
//! ergeben zusammen mit der Saat immer dasselbe Muster.

use serde::{Deserialize, Serialize};

use crate::klang::KitArt;
use crate::stile::{self, StilDaten};
use crate::typen::{Gruppe, Schrittweite};

/// Stil des Drummers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stil {
    House,
    TechHouse,
    Techno,
    Trap,
    DrumAndBass,
    UkGarage,
    HipHop,
    Electro,
}

/// Typischer Tempobereich eines Stils in BPM.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoBereich {
    pub von: f32,
    pub bis: f32,
    /// Tempo, das der Stil vorschlägt, wenn das Projekt noch keins hat.
    pub typisch: f32,
}

impl TempoBereich {
    pub fn enthaelt(&self, bpm: f32) -> bool {
        (self.von..=self.bis).contains(&bpm)
    }
}

impl Stil {
    /// Alle Stile in der Reihenfolge der Liste in der Oberfläche.
    pub const ALLE: [Stil; 8] = [
        Stil::House,
        Stil::TechHouse,
        Stil::Techno,
        Stil::Trap,
        Stil::DrumAndBass,
        Stil::UkGarage,
        Stil::HipHop,
        Stil::Electro,
    ];

    /// Regeln und Grundmuster des Stils.
    pub fn daten(self) -> &'static StilDaten {
        stile::daten(self)
    }

    /// Anzeigename.
    pub fn name(self) -> &'static str {
        self.daten().name
    }

    /// Kennung für Dateinamen und Schlüssel (wie in der Serde-Form).
    pub fn kennung(self) -> &'static str {
        match self {
            Stil::House => "house",
            Stil::TechHouse => "tech_house",
            Stil::Techno => "techno",
            Stil::Trap => "trap",
            Stil::DrumAndBass => "drum_and_bass",
            Stil::UkGarage => "uk_garage",
            Stil::HipHop => "hip_hop",
            Stil::Electro => "electro",
        }
    }

    /// Ein Satz, der den Stil beschreibt.
    pub fn beschreibung(self) -> &'static str {
        self.daten().beschreibung
    }

    pub fn tempo(self) -> TempoBereich {
        self.daten().tempo
    }

    /// Raster, auf dem der Stil seine Muster schreibt.
    pub fn schrittweite(self) -> Schrittweite {
        self.daten().schrittweite
    }

    /// Swing, den der Stil vorschlägt (0…1).
    pub fn swing(self) -> f32 {
        self.daten().swing
    }

    /// Werks-Kit, das zum Stil passt.
    pub fn kit(self) -> KitArt {
        self.daten().kit
    }

    /// Namen der Grundmuster, Index wie in [`DrummerEinstellungen::grundmuster`].
    pub fn grundmuster_namen(self) -> Vec<&'static str> {
        self.daten().grundmuster.iter().map(|g| g.name).collect()
    }
}

/// Regler einer Instrumentgruppe.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GruppenRegler {
    pub an: bool,
    /// Menge und Variation 0…1. 0,5 folgt genau dem Feld, darüber spielt die Gruppe
    /// dichter und abwechslungsreicher, darunter sparsamer.
    pub menge: f32,
}

impl Default for GruppenRegler {
    fn default() -> Self {
        GruppenRegler {
            an: true,
            menge: 0.5,
        }
    }
}

/// Länge einer Phrase. An ihrem Ende darf ein Fill stehen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phrase {
    Vier,
    Acht,
}

impl Phrase {
    pub fn takte(self) -> u32 {
        match self {
            Phrase::Vier => 4,
            Phrase::Acht => 8,
        }
    }
}

/// Fills am Ende von Phrasen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fills {
    /// Wie oft 0…1: 0 = nie, 1 = an jedem Phrasenende. Dazwischen kommen zuerst die
    /// Enden der großen Abschnitte (16 Takte, dann 8, dann 4).
    pub haeufigkeit: f32,
    /// Wie groß 0…1: von einer halben Zählzeit bis zu einem ganzen Takt.
    pub groesse: f32,
    pub phrase: Phrase,
}

impl Fills {
    /// Ein einziger Drehregler „Fills“ 0…1 (wie im Entwurf der Oberfläche): mehr
    /// heißt öfter und zugleich größer. Die Phrasenlänge bleibt.
    pub fn mit_regler(self, wert: f32) -> Fills {
        let wert = if wert.is_finite() { wert.clamp(0.0, 1.0) } else { 0.0 };
        Fills {
            haeufigkeit: wert,
            groesse: 0.15 + 0.7 * wert,
            phrase: self.phrase,
        }
    }

    /// Stellung des Drehreglers „Fills“, die zu diesen Werten gehört.
    pub fn regler(&self) -> f32 {
        self.haeufigkeit
    }
}

impl Default for Fills {
    fn default() -> Self {
        Fills {
            haeufigkeit: 0.5,
            groesse: 0.5,
            phrase: Phrase::Vier,
        }
    }
}

/// Alle Einstellungen eines Drummers.
///
/// Gleiche Einstellungen (samt Saat) ergeben mit [`crate::erzeuge`] immer dasselbe
/// Muster. Neue Felder kommen nur mit Vorgabewert dazu (`#[serde(default)]`),
/// damit ältere Projekte lesbar bleiben.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DrummerEinstellungen {
    pub stil: Stil,
    /// Grundmuster des Stils (Index in [`Stil::grundmuster_namen`], größere Werte
    /// laufen um). `None` = die Saat wählt, „Neu würfeln“ wechselt also auch das
    /// Grundmuster.
    pub grundmuster: Option<u8>,
    /// Feld, senkrecht: 0 = leise, 1 = laut. Hebt den Anschlag und holt
    /// Instrumente dazu (offene Hats, Ride, Becken, Snare unter dem Clap).
    pub laut: f32,
    /// Feld, waagrecht: 0 = einfach, 1 = komplex. Mehr Schläge, Synkopen und
    /// Ghost-Notes; nimmt nie Schläge weg.
    pub komplex: f32,
    pub kick: GruppenRegler,
    pub snare_clap: GruppenRegler,
    pub hats: GruppenRegler,
    pub percussion: GruppenRegler,
    pub fills: Fills,
    /// Swing 0…1 (siehe [`crate::DrumMuster::swing`]). Wird nur durchgereicht.
    pub swing: f32,
    /// Ghost-Notes 0…1: leise Zwischenschläge, vor allem auf der Snare.
    pub ghosts: f32,
    /// Saat für „Neu würfeln“.
    pub saat: u64,
}

impl Default for DrummerEinstellungen {
    fn default() -> Self {
        DrummerEinstellungen::fuer_stil(Stil::House)
    }
}

impl DrummerEinstellungen {
    /// Vorgaben für einen Stil: Feld in der Mitte, alle Gruppen an, Swing des Stils.
    pub fn fuer_stil(stil: Stil) -> DrummerEinstellungen {
        DrummerEinstellungen {
            stil,
            grundmuster: None,
            laut: 0.5,
            komplex: 0.5,
            kick: GruppenRegler::default(),
            snare_clap: GruppenRegler::default(),
            hats: GruppenRegler::default(),
            percussion: GruppenRegler::default(),
            fills: Fills::default(),
            swing: stil.swing(),
            ghosts: 0.3,
            saat: 1,
        }
    }

    /// Wechselt den Stil und übernimmt dessen Swing. Feld, Regler und Saat bleiben.
    pub fn mit_stil(mut self, stil: Stil) -> DrummerEinstellungen {
        self.stil = stil;
        self.swing = stil.swing();
        self.grundmuster = None;
        self
    }

    pub fn gruppe(&self, gruppe: Gruppe) -> GruppenRegler {
        match gruppe {
            Gruppe::Kick => self.kick,
            Gruppe::SnareClap => self.snare_clap,
            Gruppe::Hats => self.hats,
            Gruppe::Percussion => self.percussion,
        }
    }

    pub fn gruppe_mut(&mut self, gruppe: Gruppe) -> &mut GruppenRegler {
        match gruppe {
            Gruppe::Kick => &mut self.kick,
            Gruppe::SnareClap => &mut self.snare_clap,
            Gruppe::Hats => &mut self.hats,
            Gruppe::Percussion => &mut self.percussion,
        }
    }

    /// Index des Grundmusters, das mit diesen Einstellungen gespielt wird.
    pub fn grundmuster_index(&self) -> usize {
        let anzahl = self.stil.daten().grundmuster.len();
        match self.grundmuster {
            Some(i) => i as usize % anzahl,
            None => crate::zufall::wahl(self.saat, &[crate::erzeuger::ZWECK_GRUNDMUSTER], anzahl),
        }
    }

    /// Kopie mit allen Werten im gültigen Bereich (0…1, keine NaN).
    pub fn bereinigt(&self) -> DrummerEinstellungen {
        let mut e = self.clone();
        e.laut = einheit(e.laut, 0.5);
        e.komplex = einheit(e.komplex, 0.5);
        e.swing = einheit(e.swing, 0.0);
        e.ghosts = einheit(e.ghosts, 0.0);
        e.fills.haeufigkeit = einheit(e.fills.haeufigkeit, 0.0);
        e.fills.groesse = einheit(e.fills.groesse, 0.0);
        for g in Gruppe::ALLE {
            let r = e.gruppe_mut(g);
            r.menge = einheit(r.menge, 0.5);
        }
        e
    }
}

fn einheit(wert: f32, ersatz: f32) -> f32 {
    if wert.is_finite() {
        wert.clamp(0.0, 1.0)
    } else {
        ersatz
    }
}
