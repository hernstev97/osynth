//! OSYNTH Passiv-EQ 1A (`OSY-232`): Passiver Programm-Equalizer mit gekoppeltem
//! RC/LC-Netzwerk (gleichzeitiges Low-Boost & Low-Atten) und Röhren-/Übertrager-Aufholstufe.
//!
//! * Authentische 1:1-Bedienung:
//!   - Tiefen: `Low Freq` (`20 / 30 / 60 / 100 Hz`), `Low Boost` (`0…10`), `Low Atten` (`0…10`)
//!   - Höhen-Boost: `High Freq` (`3 / 4 / 5 / 8 / 10 / 12 / 16 kHz`), `High Boost` (`0…10`),
//!     `Bandwidth` (`Scharf ↔ Breit`)
//!   - Höhen-Cut: `Atten Freq` (`5 / 10 / 20 kHz`), `High Atten` (`0…10`)
//!   - `EQ Ein/Aus` (schaltet nur das passive Filter-Netzwerk — Röhre & Übertrager bleiben aktiv!)
//! * OSYNTH-Utility-Leiste: `Röhre` (`Aus / Warm / Heiß`), `Mix` (`0…100 %`),
//!   `Stereo / Mitte / Seite`, `Ausgang` (`−18…+18 dB`).
//! * 24 musikalische Werks-Presets in 5 Kategorien.
use crate::geraete::{ParamBereich, ParamEinheit};
use serde::{Deserialize, Serialize};

/// `Plugin::plugin_id` von OSYNTH Passiv-EQ 1A (`OSY-232`).
pub const PASSIV_EQ1A_KENNUNG: &str = "osynth.passiv-eq";
/// Anzeigename von OSYNTH Passiv-EQ 1A.
pub const PASSIV_EQ1A_NAME: &str = "Passiv-EQ 1A";

fn ist_null(x: &f64) -> bool { *x == 0.0 }
fn ist_eins(x: &f64) -> bool { *x == 1.0 }
fn ist_wahr(b: &bool) -> bool { *b }
fn wahr() -> bool { true }
fn eins() -> f64 { 1.0 }
fn ist_standard<T: Default + PartialEq>(x: &T) -> bool { *x == T::default() }

/// Gestufte Tiefen-Frequenz des gekoppelten RC-Tiefennetzwerks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassivLowFreq {
    Hz20,
    Hz30,
    #[default]
    Hz60,
    Hz100,
}

impl PassivLowFreq {
    pub const ALLE: [PassivLowFreq; 4] = [
        PassivLowFreq::Hz20,
        PassivLowFreq::Hz30,
        PassivLowFreq::Hz60,
        PassivLowFreq::Hz100,
    ];
    pub const NAMEN: [&'static str; 4] = ["20 Hz", "30 Hz", "60 Hz", "100 Hz"];
    pub const KURZ: [&'static str; 4] = ["20", "30", "60", "100"];

    pub const fn hz(self) -> f64 {
        match self {
            PassivLowFreq::Hz20 => 20.0,
            PassivLowFreq::Hz30 => 30.0,
            PassivLowFreq::Hz60 => 60.0,
            PassivLowFreq::Hz100 => 100.0,
        }
    }

    pub const fn name(self) -> &'static str { Self::NAMEN[self as usize] }
    pub const fn kurz(self) -> &'static str { Self::KURZ[self as usize] }
    pub fn aus_index(i: usize) -> Self { Self::ALLE.get(i).copied().unwrap_or(PassivLowFreq::Hz60) }
}

/// Gestufte Induktor-Frequenz der Höhen-Anhebung.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassivHighFreq {
    Khz3,
    Khz4,
    Khz5,
    #[default]
    Khz8,
    Khz10,
    Khz12,
    Khz16,
}

impl PassivHighFreq {
    pub const ALLE: [PassivHighFreq; 7] = [
        PassivHighFreq::Khz3,
        PassivHighFreq::Khz4,
        PassivHighFreq::Khz5,
        PassivHighFreq::Khz8,
        PassivHighFreq::Khz10,
        PassivHighFreq::Khz12,
        PassivHighFreq::Khz16,
    ];
    pub const NAMEN: [&'static str; 7] = ["3 kHz", "4 kHz", "5 kHz", "8 kHz", "10 kHz", "12 kHz", "16 kHz"];
    pub const KURZ: [&'static str; 7] = ["3k", "4k", "5k", "8k", "10k", "12k", "16k"];

    pub const fn hz(self) -> f64 {
        match self {
            PassivHighFreq::Khz3 => 3_000.0,
            PassivHighFreq::Khz4 => 4_000.0,
            PassivHighFreq::Khz5 => 5_000.0,
            PassivHighFreq::Khz8 => 8_000.0,
            PassivHighFreq::Khz10 => 10_000.0,
            PassivHighFreq::Khz12 => 12_000.0,
            PassivHighFreq::Khz16 => 16_000.0,
        }
    }

    pub const fn name(self) -> &'static str { Self::NAMEN[self as usize] }
    pub const fn kurz(self) -> &'static str { Self::KURZ[self as usize] }
    pub fn aus_index(i: usize) -> Self { Self::ALLE.get(i).copied().unwrap_or(PassivHighFreq::Khz8) }
}

/// Gestufte Eckfrequenz der passiven Höhen-Absenkung.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassivAttenFreq {
    Khz5,
    #[default]
    Khz10,
    Khz20,
}

impl PassivAttenFreq {
    pub const ALLE: [PassivAttenFreq; 3] = [
        PassivAttenFreq::Khz5,
        PassivAttenFreq::Khz10,
        PassivAttenFreq::Khz20,
    ];
    pub const NAMEN: [&'static str; 3] = ["5 kHz", "10 kHz", "20 kHz"];
    pub const KURZ: [&'static str; 3] = ["5k", "10k", "20k"];

    pub const fn hz(self) -> f64 {
        match self {
            PassivAttenFreq::Khz5 => 5_000.0,
            PassivAttenFreq::Khz10 => 10_000.0,
            PassivAttenFreq::Khz20 => 20_000.0,
        }
    }

    pub const fn name(self) -> &'static str { Self::NAMEN[self as usize] }
    pub const fn kurz(self) -> &'static str { Self::KURZ[self as usize] }
    pub fn aus_index(i: usize) -> Self { Self::ALLE.get(i).copied().unwrap_or(PassivAttenFreq::Khz10) }
}

/// Charakter der Röhren- & Übertrager-Aufholstufe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassivRoehreModus {
    /// Reine passive Kurve ohne Sättigung
    Aus,
    /// Klassische Push-Pull-Röhren- & Übertrager-Wärme (H2 + H3 + Bass-Fluss)
    #[default]
    Warm,
    /// Heiß angefahrene Röhren-Ausgangsstufe mit deutlicher Obertonglut
    Heiss,
}

impl PassivRoehreModus {
    pub const ALLE: [PassivRoehreModus; 3] = [
        PassivRoehreModus::Aus,
        PassivRoehreModus::Warm,
        PassivRoehreModus::Heiss,
    ];
    pub const NAMEN: [&'static str; 3] = ["Aus", "Warm", "Heiß"];

    pub const fn name(self) -> &'static str { Self::NAMEN[self as usize] }
    pub fn aus_index(i: usize) -> Self { Self::ALLE.get(i).copied().unwrap_or(PassivRoehreModus::Warm) }
}

/// Kanal-Bearbeitung (Stereo oder Mid/Side).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassivKanalModus {
    /// Beide Kanäle L/R gleichmäßig bearbeiten
    #[default]
    Stereo,
    /// Nur Mitten-Signal (M) bearbeiten, Seite (S) unberührt
    Mitte,
    /// Nur Seiten-Signal (S) bearbeiten, Mitte (M) unberührt
    Seite,
}

impl PassivKanalModus {
    pub const ALLE: [PassivKanalModus; 3] = [
        PassivKanalModus::Stereo,
        PassivKanalModus::Mitte,
        PassivKanalModus::Seite,
    ];
    pub const NAMEN: [&'static str; 3] = ["Stereo", "Mitte (M)", "Seite (S)"];
    pub const KURZ: [&'static str; 3] = ["L/R", "M", "S"];

    pub const fn name(self) -> &'static str { Self::NAMEN[self as usize] }
    pub const fn kurz(self) -> &'static str { Self::KURZ[self as usize] }
    pub fn aus_index(i: usize) -> Self { Self::ALLE.get(i).copied().unwrap_or(PassivKanalModus::Stereo) }
}

fn bw_std() -> f64 { 0.45 }
fn ist_bw_std(x: &f64) -> bool { *x == 0.45 }

const PRESET_STD: &str = "Master · Röhre Flach Warm";
fn preset_std() -> String { PRESET_STD.to_string() }
fn ist_preset_std(s: &String) -> bool { s == PRESET_STD }

/// Einstellungen von OSYNTH Passiv-EQ 1A (`OSY-232`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PassivEq1aEinstellung {
    /// Tiefen-Frequenz (`20 / 30 / 60 / 100 Hz`)
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub low_freq: PassivLowFreq,
    /// Tiefen-Anhebung (`0…10`, max. ~+13,5 dB)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub low_boost: f64,
    /// Tiefen-Absenkung (`0…10`, max. ~−17,5 dB; gekoppelt mit `low_boost`!)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub low_atten: f64,
    /// Höhen-Boost-Frequenz (`3 / 4 / 5 / 8 / 10 / 12 / 16 kHz`)
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub high_freq: PassivHighFreq,
    /// Höhen-Anhebung (`0…10`, max. ~+18 dB bei Scharf / ~+10,5 dB bei Breit)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub high_boost: f64,
    /// Induktor-Bandbreite (`0,0` = Scharf … `1,0` = Breit)
    #[serde(default = "bw_std", skip_serializing_if = "ist_bw_std")]
    pub bandwidth: f64,
    /// Höhen-Cut-Frequenz (`5 / 10 / 20 kHz`)
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub atten_freq: PassivAttenFreq,
    /// Höhen-Absenkung (`0…10`, max. ~−16 dB)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub high_atten: f64,
    /// Passives EQ-Netzwerk aktiv (`false` = EQ umgangen, Röhren-/Übertrager-Stufe bleibt aktiv!)
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub eq_ein: bool,
    /// Röhren- & Übertrager-Aufholstufe (`Aus / Warm / Heiß`)
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub roehre: PassivRoehreModus,
    /// Trocken/Effekt-Mischung (`0…1`)
    #[serde(default = "eins", skip_serializing_if = "ist_eins")]
    pub mix: f64,
    /// Stereo / Mitte / Seite
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub kanal: PassivKanalModus,
    /// Ausgangs-Trim (`−18…+18 dB`)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub ausgang_db: f64,
    /// Zuletzt geladenes Werks-Preset (nur Anzeige)
    #[serde(default = "preset_std", skip_serializing_if = "ist_preset_std")]
    pub preset_name: String,
}

impl Default for PassivEq1aEinstellung {
    fn default() -> Self {
        PassivEq1aEinstellung {
            low_freq: PassivLowFreq::Hz60,
            low_boost: 0.0,
            low_atten: 0.0,
            high_freq: PassivHighFreq::Khz8,
            high_boost: 0.0,
            bandwidth: bw_std(),
            atten_freq: PassivAttenFreq::Khz10,
            high_atten: 0.0,
            eq_ein: true,
            roehre: PassivRoehreModus::Warm,
            mix: 1.0,
            kanal: PassivKanalModus::Stereo,
            ausgang_db: 0.0,
            preset_name: preset_std(),
        }
    }
}

/// Parameter-IDs von OSYNTH Passiv-EQ 1A (fester Vertrag für Automation & Makros).
pub mod passiv_eq1a_param {
    use super::*;

    pub const LOW_FREQ: u32 = 0;
    pub const LOW_BOOST: u32 = 1;
    pub const LOW_ATTEN: u32 = 2;
    pub const HIGH_FREQ: u32 = 3;
    pub const HIGH_BOOST: u32 = 4;
    pub const BANDWIDTH: u32 = 5;
    pub const ATTEN_FREQ: u32 = 6;
    pub const HIGH_ATTEN: u32 = 7;
    pub const EQ_EIN: u32 = 8;
    pub const ROEHRE: u32 = 9;
    pub const MIX: u32 = 10;
    pub const KANAL: u32 = 11;
    pub const AUSGANG_DB: u32 = 12;
    pub const ANZAHL: u32 = 13;

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        Some(match id {
            LOW_FREQ => ParamBereich::auswahl(&PassivLowFreq::NAMEN, 2),
            LOW_BOOST => ParamBereich::linear(0.0, 10.0, 0.0, Keine),
            LOW_ATTEN => ParamBereich::linear(0.0, 10.0, 0.0, Keine),
            HIGH_FREQ => ParamBereich::auswahl(&PassivHighFreq::NAMEN, 3),
            HIGH_BOOST => ParamBereich::linear(0.0, 10.0, 0.0, Keine),
            BANDWIDTH => ParamBereich::linear(0.0, 1.0, 0.45, Prozent),
            ATTEN_FREQ => ParamBereich::auswahl(&PassivAttenFreq::NAMEN, 1),
            HIGH_ATTEN => ParamBereich::linear(0.0, 10.0, 0.0, Keine),
            EQ_EIN => ParamBereich::schalter(true),
            ROEHRE => ParamBereich::auswahl(&PassivRoehreModus::NAMEN, 1),
            MIX => ParamBereich::linear(0.0, 1.0, 1.0, Prozent),
            KANAL => ParamBereich::auswahl(&PassivKanalModus::NAMEN, 0),
            AUSGANG_DB => ParamBereich::linear(-18.0, 18.0, 0.0, Db),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            LOW_FREQ => "Low Freq",
            LOW_BOOST => "Low Boost",
            LOW_ATTEN => "Low Atten",
            HIGH_FREQ => "High Freq",
            HIGH_BOOST => "High Boost",
            BANDWIDTH => "Bandwidth",
            ATTEN_FREQ => "Atten Freq",
            HIGH_ATTEN => "High Atten",
            EQ_EIN => "EQ Ein",
            ROEHRE => "Röhre",
            MIX => "Mix",
            KANAL => "Kanal",
            AUSGANG_DB => "Ausgang",
            _ => return None,
        })
    }
}

impl PassivEq1aEinstellung {
    pub fn wert(&self, id: u32) -> Option<f64> {
        use passiv_eq1a_param::*;
        Some(match id {
            LOW_FREQ => self.low_freq as u8 as f64,
            LOW_BOOST => self.low_boost,
            LOW_ATTEN => self.low_atten,
            HIGH_FREQ => self.high_freq as u8 as f64,
            HIGH_BOOST => self.high_boost,
            BANDWIDTH => self.bandwidth,
            ATTEN_FREQ => self.atten_freq as u8 as f64,
            HIGH_ATTEN => self.high_atten,
            EQ_EIN => usize::from(self.eq_ein) as f64,
            ROEHRE => self.roehre as u8 as f64,
            MIX => self.mix,
            KANAL => self.kanal as u8 as f64,
            AUSGANG_DB => self.ausgang_db,
            _ => return None,
        })
    }

    pub fn setzen(&mut self, id: u32, w: f64) {
        use passiv_eq1a_param::*;
        match id {
            LOW_FREQ => self.low_freq = PassivLowFreq::aus_index(w.round() as usize),
            LOW_BOOST => self.low_boost = w,
            LOW_ATTEN => self.low_atten = w,
            HIGH_FREQ => self.high_freq = PassivHighFreq::aus_index(w.round() as usize),
            HIGH_BOOST => self.high_boost = w,
            BANDWIDTH => self.bandwidth = w,
            ATTEN_FREQ => self.atten_freq = PassivAttenFreq::aus_index(w.round() as usize),
            HIGH_ATTEN => self.high_atten = w,
            EQ_EIN => self.eq_ein = w >= 0.5,
            ROEHRE => self.roehre = PassivRoehreModus::aus_index(w.round() as usize),
            MIX => self.mix = w,
            KANAL => self.kanal = PassivKanalModus::aus_index(w.round() as usize),
            AUSGANG_DB => self.ausgang_db = w,
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// 24 musikalische Werks-Presets in 5 Kategorien
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassivEq1aWerksPresetInfo {
    pub name: &'static str,
    pub gruppe: &'static str,
    pub kurz: &'static str,
}

pub const PASSIV_EQ1A_WERKS_GRUPPEN: [&str; 5] = [
    "EDM Kick & Sub",
    "Bass",
    "Vocal Air",
    "Drum Bus",
    "Master Polish",
];

pub const PASSIV_EQ1A_WERKS_PRESETS: [PassivEq1aWerksPresetInfo; 24] = [
    // 1. EDM Kick & Sub (5)
    PassivEq1aWerksPresetInfo { name: "Kick · Klassik-Trick 60 Hz", gruppe: "EDM Kick & Sub", kurz: "Klassik-Trick 60 Hz" },
    PassivEq1aWerksPresetInfo { name: "Kick · Sub-Druck 30 Hz", gruppe: "EDM Kick & Sub", kurz: "Sub-Druck 30 Hz" },
    PassivEq1aWerksPresetInfo { name: "Kick · Club-Klick + Sub", gruppe: "EDM Kick & Sub", kurz: "Club-Klick + Sub" },
    PassivEq1aWerksPresetInfo { name: "Kick · Deep-House Rund", gruppe: "EDM Kick & Sub", kurz: "Deep-House Rund" },
    PassivEq1aWerksPresetInfo { name: "Kick · 808-Sub Fundament", gruppe: "EDM Kick & Sub", kurz: "808-Sub Fundament" },
    // 2. Bass (5)
    PassivEq1aWerksPresetInfo { name: "Bass · Straffer Tiefmitten-Dip", gruppe: "Bass", kurz: "Straffer Tiefmitten-Dip" },
    PassivEq1aWerksPresetInfo { name: "Bass · Synth-Gewicht 60 Hz", gruppe: "Bass", kurz: "Synth-Gewicht 60 Hz" },
    PassivEq1aWerksPresetInfo { name: "Bass · E-Bass Knurren", gruppe: "Bass", kurz: "E-Bass Knurren" },
    PassivEq1aWerksPresetInfo { name: "Bass · 100 Hz Druck & Seide", gruppe: "Bass", kurz: "100 Hz Druck & Seide" },
    PassivEq1aWerksPresetInfo { name: "Bass · Sub-Aufräumen", gruppe: "Bass", kurz: "Sub-Aufräumen" },
    // 3. Vocal Air (5)
    PassivEq1aWerksPresetInfo { name: "Vocal · Luftige Seide 12 kHz", gruppe: "Vocal Air", kurz: "Luftige Seide 12 kHz" },
    PassivEq1aWerksPresetInfo { name: "Vocal · Atem & Glanz 16 kHz", gruppe: "Vocal Air", kurz: "Atem & Glanz 16 kHz" },
    PassivEq1aWerksPresetInfo { name: "Vocal · Präsenz & Körper", gruppe: "Vocal Air", kurz: "Präsenz & Körper" },
    PassivEq1aWerksPresetInfo { name: "Vocal · Sanfte Schärfe-Zähmung", gruppe: "Vocal Air", kurz: "Sanfte Schärfe-Zähmung" },
    PassivEq1aWerksPresetInfo { name: "Vocal · Warme Radio-Stimme", gruppe: "Vocal Air", kurz: "Warme Radio-Stimme" },
    // 4. Drum Bus (5)
    PassivEq1aWerksPresetInfo { name: "Drum Bus · Punch-Trick 60 Hz", gruppe: "Drum Bus", kurz: "Punch-Trick 60 Hz" },
    PassivEq1aWerksPresetInfo { name: "Drum Bus · Snare-Crack & Sub", gruppe: "Drum Bus", kurz: "Snare-Crack & Sub" },
    PassivEq1aWerksPresetInfo { name: "Drum Bus · Becken-Seide 12 kHz", gruppe: "Drum Bus", kurz: "Becken-Seide 12 kHz" },
    PassivEq1aWerksPresetInfo { name: "Drum Bus · Heiße Röhren-Glut", gruppe: "Drum Bus", kurz: "Heiße Röhren-Glut" },
    PassivEq1aWerksPresetInfo { name: "Drum Bus · Vintage-Raum Warm", gruppe: "Drum Bus", kurz: "Vintage-Raum Warm" },
    // 5. Master Polish (4)
    PassivEq1aWerksPresetInfo { name: "Master · Röhre Flach Warm", gruppe: "Master Polish", kurz: "Röhre Flach Warm" },
    PassivEq1aWerksPresetInfo { name: "Master · Edles Lächeln", gruppe: "Master Polish", kurz: "Edles Lächeln" },
    PassivEq1aWerksPresetInfo { name: "Master · Seiten-Glanz 16 kHz", gruppe: "Master Polish", kurz: "Seiten-Glanz 16 kHz" },
    PassivEq1aWerksPresetInfo { name: "Master · Mitten-Fundament 60 Hz", gruppe: "Master Polish", kurz: "Mitten-Fundament 60 Hz" },
];

/// Baut eines der 24 Werks-Presets nach seinem Namen.
pub fn passiv_eq1a_werks_preset(name: &str) -> Option<PassivEq1aEinstellung> {
    use PassivAttenFreq as AF;
    use PassivHighFreq as HF;
    use PassivKanalModus::*;
    use PassivLowFreq::*;
    use PassivRoehreModus::*;

    let mut e = PassivEq1aEinstellung { preset_name: name.to_string(), ..Default::default() };
    match name {
        // 1. EDM Kick & Sub
        "Kick · Klassik-Trick 60 Hz" => {
            e.low_freq = Hz60; e.low_boost = 6.0; e.low_atten = 5.0;
            e.high_freq = HF::Khz4; e.high_boost = 2.0; e.bandwidth = 0.35;
            e.roehre = Warm; e.ausgang_db = -1.0;
        }
        "Kick · Sub-Druck 30 Hz" => {
            e.low_freq = Hz30; e.low_boost = 5.5; e.low_atten = 4.0;
            e.high_freq = HF::Khz5; e.high_boost = 1.5; e.bandwidth = 0.30;
            e.roehre = Warm; e.ausgang_db = -1.5;
        }
        "Kick · Club-Klick + Sub" => {
            e.low_freq = Hz60; e.low_boost = 6.5; e.low_atten = 5.5;
            e.high_freq = HF::Khz3; e.high_boost = 3.5; e.bandwidth = 0.25;
            e.atten_freq = AF::Khz10; e.high_atten = 2.0; e.roehre = Heiss; e.ausgang_db = -1.5;
        }
        "Kick · Deep-House Rund" => {
            e.low_freq = Hz60; e.low_boost = 4.5; e.low_atten = 3.5;
            e.atten_freq = AF::Khz5; e.high_atten = 3.0; e.roehre = Warm; e.ausgang_db = -0.5;
        }
        "Kick · 808-Sub Fundament" => {
            e.low_freq = Hz30; e.low_boost = 6.0; e.low_atten = 3.5;
            e.atten_freq = AF::Khz10; e.high_atten = 2.5; e.roehre = Heiss; e.ausgang_db = -1.5;
        }

        // 2. Bass
        "Bass · Straffer Tiefmitten-Dip" => {
            e.low_freq = Hz60; e.low_boost = 5.0; e.low_atten = 4.5;
            e.high_freq = HF::Khz3; e.high_boost = 2.0; e.bandwidth = 0.50;
            e.roehre = Warm; e.ausgang_db = -0.5;
        }
        "Bass · Synth-Gewicht 60 Hz" => {
            e.low_freq = Hz60; e.low_boost = 4.5; e.low_atten = 2.5;
            e.high_freq = HF::Khz8; e.high_boost = 2.5; e.bandwidth = 0.60;
            e.roehre = Heiss; e.ausgang_db = -1.0;
        }
        "Bass · E-Bass Knurren" => {
            e.low_freq = Hz100; e.low_boost = 4.0; e.low_atten = 3.5;
            e.high_freq = HF::Khz3; e.high_boost = 3.0; e.bandwidth = 0.35;
            e.atten_freq = AF::Khz10; e.high_atten = 2.0; e.roehre = Warm;
        }
        "Bass · 100 Hz Druck & Seide" => {
            e.low_freq = Hz100; e.low_boost = 3.5; e.low_atten = 2.5;
            e.high_freq = HF::Khz5; e.high_boost = 2.0; e.bandwidth = 0.55;
            e.roehre = Warm;
        }
        "Bass · Sub-Aufräumen" => {
            e.low_freq = Hz30; e.low_boost = 0.0; e.low_atten = 4.0;
            e.high_freq = HF::Khz4; e.high_boost = 1.5; e.bandwidth = 0.50;
            e.roehre = Warm;
        }

        // 3. Vocal Air
        "Vocal · Luftige Seide 12 kHz" => {
            e.low_freq = Hz100; e.low_boost = 1.5; e.low_atten = 2.5;
            e.high_freq = HF::Khz12; e.high_boost = 4.5; e.bandwidth = 0.65;
            e.roehre = Warm; e.ausgang_db = -0.5;
        }
        "Vocal · Atem & Glanz 16 kHz" => {
            e.low_freq = Hz60; e.low_boost = 0.0; e.low_atten = 3.0;
            e.high_freq = HF::Khz16; e.high_boost = 5.5; e.bandwidth = 0.72;
            e.roehre = Warm; e.ausgang_db = -0.5;
        }
        "Vocal · Präsenz & Körper" => {
            e.low_freq = Hz100; e.low_boost = 3.0; e.low_atten = 2.0;
            e.high_freq = HF::Khz5; e.high_boost = 3.0; e.bandwidth = 0.45;
            e.atten_freq = AF::Khz20; e.high_atten = 1.5; e.roehre = Warm;
        }
        "Vocal · Sanfte Schärfe-Zähmung" => {
            e.low_freq = Hz100; e.low_boost = 2.0; e.low_atten = 1.0;
            e.high_freq = HF::Khz16; e.high_boost = 2.5; e.bandwidth = 0.70;
            e.atten_freq = AF::Khz5; e.high_atten = 3.0; e.roehre = Warm;
        }
        "Vocal · Warme Radio-Stimme" => {
            e.low_freq = Hz100; e.low_boost = 3.5; e.low_atten = 2.5;
            e.high_freq = HF::Khz8; e.high_boost = 3.5; e.bandwidth = 0.55;
            e.roehre = Heiss; e.ausgang_db = -1.0;
        }

        // 4. Drum Bus
        "Drum Bus · Punch-Trick 60 Hz" => {
            e.low_freq = Hz60; e.low_boost = 4.5; e.low_atten = 3.5;
            e.high_freq = HF::Khz10; e.high_boost = 3.0; e.bandwidth = 0.60;
            e.roehre = Warm; e.ausgang_db = -1.0;
        }
        "Drum Bus · Snare-Crack & Sub" => {
            e.low_freq = Hz60; e.low_boost = 4.0; e.low_atten = 3.5;
            e.high_freq = HF::Khz4; e.high_boost = 2.5; e.bandwidth = 0.35;
            e.atten_freq = AF::Khz20; e.high_atten = 1.5; e.roehre = Heiss; e.ausgang_db = -1.0;
        }
        "Drum Bus · Becken-Seide 12 kHz" => {
            e.low_freq = Hz60; e.low_boost = 2.5; e.low_atten = 2.0;
            e.high_freq = HF::Khz12; e.high_boost = 4.0; e.bandwidth = 0.68;
            e.atten_freq = AF::Khz20; e.high_atten = 2.0; e.roehre = Warm;
        }
        "Drum Bus · Heiße Röhren-Glut" => {
            e.low_freq = Hz60; e.low_boost = 5.0; e.low_atten = 4.5;
            e.high_freq = HF::Khz8; e.high_boost = 3.5; e.bandwidth = 0.50;
            e.roehre = Heiss; e.mix = 0.70; e.ausgang_db = -1.0;
        }
        "Drum Bus · Vintage-Raum Warm" => {
            e.low_freq = Hz100; e.low_boost = 3.5; e.low_atten = 2.0;
            e.atten_freq = AF::Khz5; e.high_atten = 4.0; e.roehre = Heiss;
        }

        // 5. Master Polish
        "Master · Röhre Flach Warm" => {
            e.low_freq = Hz60; e.low_boost = 0.0; e.low_atten = 0.0;
            e.high_freq = HF::Khz8; e.high_boost = 0.0; e.bandwidth = 0.45;
            e.atten_freq = AF::Khz10; e.high_atten = 0.0; e.eq_ein = true;
            e.roehre = Warm; e.mix = 1.0; e.kanal = Stereo; e.ausgang_db = 0.0;
        }
        "Master · Edles Lächeln" => {
            e.low_freq = Hz60; e.low_boost = 2.5; e.low_atten = 2.0;
            e.high_freq = HF::Khz12; e.high_boost = 2.5; e.bandwidth = 0.75;
            e.atten_freq = AF::Khz20; e.high_atten = 1.0; e.roehre = Warm; e.ausgang_db = -0.5;
        }
        "Master · Seiten-Glanz 16 kHz" => {
            e.low_freq = Hz100; e.low_boost = 0.0; e.low_atten = 2.5;
            e.high_freq = HF::Khz16; e.high_boost = 4.0; e.bandwidth = 0.75;
            e.roehre = Warm; e.kanal = Seite;
        }
        "Master · Mitten-Fundament 60 Hz" => {
            e.low_freq = Hz60; e.low_boost = 3.5; e.low_atten = 2.8;
            e.high_freq = HF::Khz8; e.high_boost = 1.0; e.bandwidth = 0.60;
            e.roehre = Warm; e.kanal = Mitte; e.ausgang_db = -0.5;
        }

        _ => return None,
    }
    Some(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_24_passiv_eq1a_presets_gueltig_und_rundlauf() {
        assert_eq!(PASSIV_EQ1A_WERKS_PRESETS.len(), 24);
        for info in PASSIV_EQ1A_WERKS_PRESETS {
            assert!(PASSIV_EQ1A_WERKS_GRUPPEN.contains(&info.gruppe), "unbekannte Gruppe: {}", info.gruppe);
            let e = passiv_eq1a_werks_preset(info.name).expect("Preset existiert");
            assert_eq!(e.preset_name, info.name);
            let json = serde_json::to_string(&e).unwrap();
            let zurueck: PassivEq1aEinstellung = serde_json::from_str(&json).unwrap();
            assert_eq!(zurueck, e);
            for id in 0..passiv_eq1a_param::ANZAHL {
                let b = passiv_eq1a_param::bereich(id).unwrap();
                let w = e.wert(id).unwrap();
                assert!(w >= b.min - 1e-9 && w <= b.max + 1e-9, "{} id {id}: {w}", info.name);
            }
        }
    }
}
