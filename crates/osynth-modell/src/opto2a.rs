//! OSYNTH Opto-2A (`OSY-231`): Röhren-Opto-Leveler mit T4B-Gedächtnis-Zelle,
//! R37-Sidechain-Emphasis und Übertrager-/Röhren-Aufholstufe.
//!
//! * Authentische 1:1-Bedienung: `Peak Reduction` (`0…100`), `Gain` (`−18…+36 dB`),
//!   `Komp / Limit`, `R37 Emphasis` (`0…100 %`), VU-Wahlschalter (`GR / +4 / +10`).
//! * OSYNTH-Utility-Leiste: `Mix` (`0…100 %`), `SC-HPF` (`20…300 Hz`), `Stereo-Link / Dual-Mono`,
//!   `Ausgang` (`−18…+18 dB`) und `Wärme` (`0…100 %`).
//! * 24 musikalische Werks-Presets in 5 Kategorien.
use crate::geraete::{ParamBereich, ParamEinheit};
use serde::{Deserialize, Serialize};

/// `Plugin::plugin_id` von OSYNTH Opto-2A (`OSY-231`).
pub const OPTO2A_KENNUNG: &str = "osynth.opto-2a";
/// Anzeigename von OSYNTH Opto-2A.
pub const OPTO2A_NAME: &str = "Opto-2A";

fn ist_null(x: &f64) -> bool { *x == 0.0 }
fn ist_eins(x: &f64) -> bool { *x == 1.0 }
fn ist_standard<T: Default + PartialEq>(x: &T) -> bool { *x == T::default() }

/// Betriebsart des Opto-Spannungsteilers (`Komp` ~3,6:1 weich vs. `Limit` ~12:1 straff).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Opto2aModus {
    /// Sanfte Programm-Kompression (~3,6:1, weiches Knie)
    #[default]
    Komp,
    /// Festeres Opto-Limiting (~12:1, strafferes Knie)
    Limit,
}

impl Opto2aModus {
    pub const ALLE: [Opto2aModus; 2] = [Opto2aModus::Komp, Opto2aModus::Limit];
    pub const NAMEN: [&'static str; 2] = ["Komp", "Limit"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Opto2aModus::Komp)
    }
}

/// Anzeigeart des großen Glas-VU-Meters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Opto2aVuModus {
    /// Pegelminderung (Gain Reduction, 0 bis −20 dB)
    #[default]
    Gr,
    /// Ausgangspegel bezogen auf +4 dBu (−18 dBFS = 0 VU)
    Plus4,
    /// Ausgangspegel bezogen auf +10 dBu (−12 dBFS = 0 VU)
    Plus10,
}

impl Opto2aVuModus {
    pub const ALLE: [Opto2aVuModus; 3] = [Opto2aVuModus::Gr, Opto2aVuModus::Plus4, Opto2aVuModus::Plus10];
    pub const NAMEN: [&'static str; 3] = ["GR", "+4", "+10"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Opto2aVuModus::Gr)
    }
}

/// Kopplung der beiden Kanäle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Opto2aStereoModus {
    /// Gemeinsamer Detektor (stabile Stereo-Mitte)
    #[default]
    StereoLink,
    /// Unabhängige Opto-Zellen links und rechts (breiteres Atmen)
    DualMono,
}

impl Opto2aStereoModus {
    pub const ALLE: [Opto2aStereoModus; 2] = [Opto2aStereoModus::StereoLink, Opto2aStereoModus::DualMono];
    pub const NAMEN: [&'static str; 2] = ["Stereo-Link", "Dual-Mono"];
    pub const KURZ: [&'static str; 2] = ["Link", "Dual"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Opto2aStereoModus::StereoLink)
    }
}

fn pr_std() -> f64 { 35.0 }
fn ist_pr_std(x: &f64) -> bool { *x == 35.0 }
fn r37_std() -> f64 { 0.35 }
fn ist_r37_std(x: &f64) -> bool { *x == 0.35 }
fn sc_hpf_std() -> f64 { 20.0 }
fn ist_sc_hpf_std(x: &f64) -> bool { *x == 20.0 }
fn waerme_std() -> f64 { 0.55 }
fn ist_waerme_std(x: &f64) -> bool { *x == 0.55 }

const PRESET_STD: &str = "Vocals · Samt-Leveler";
fn preset_std() -> String { PRESET_STD.to_string() }
fn ist_preset_std(s: &String) -> bool { s == PRESET_STD }

/// Einstellungen von OSYNTH Opto-2A (`OSY-231`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Opto2aEinstellung {
    /// Spitzensenkung / Kompressionstiefe (`0…100`, 0 = keine Regelung, 100 = tiefste Kompression)
    #[serde(default = "pr_std", skip_serializing_if = "ist_pr_std")]
    pub peak_reduction: f64,
    /// Aufholverstärkung vor der Röhren-/Übertrager-Ausgangsstufe (`−18…+36 dB`)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub gain_db: f64,
    /// `Komp` (~3,6:1 weich) oder `Limit` (~12:1 straff)
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub modus: Opto2aModus,
    /// R37-Sidechain-Höhenbetonung (`0…1`: 0 = flach, 1 = stark höhen-/präsenzempfindlich)
    #[serde(default = "r37_std", skip_serializing_if = "ist_r37_std")]
    pub r37_emphasis: f64,
    /// Anzeigeart des Glas-VU-Meters (`GR`, `+4`, `+10`)
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub vu_modus: Opto2aVuModus,
    /// Trocken/Effekt-Mischung für Parallel-Kompression (`0…1`)
    #[serde(default = "eins", skip_serializing_if = "ist_eins")]
    pub mix: f64,
    /// Sidechain-Hochpass (`20…300 Hz`, bei 20 Hz praktisch durchlässig)
    #[serde(default = "sc_hpf_std", skip_serializing_if = "ist_sc_hpf_std")]
    pub sc_hpf_hz: f64,
    /// Stereo-Link oder Dual-Mono
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub stereo_modus: Opto2aStereoModus,
    /// Feiner Ausgangs-Trim (`−18…+18 dB`)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub ausgang_db: f64,
    /// Intensität der Röhren- & Übertrager-Sättigung (`0…1`, 0,55 = klassische Studio-Wärme)
    #[serde(default = "waerme_std", skip_serializing_if = "ist_waerme_std")]
    pub waerme: f64,
    /// Zuletzt geladenes Werks-Preset (nur Anzeige)
    #[serde(default = "preset_std", skip_serializing_if = "ist_preset_std")]
    pub preset_name: String,
}

fn eins() -> f64 { 1.0 }

impl Default for Opto2aEinstellung {
    fn default() -> Self {
        Opto2aEinstellung {
            peak_reduction: pr_std(),
            gain_db: 0.0,
            modus: Opto2aModus::Komp,
            r37_emphasis: r37_std(),
            vu_modus: Opto2aVuModus::Gr,
            mix: 1.0,
            sc_hpf_hz: sc_hpf_std(),
            stereo_modus: Opto2aStereoModus::StereoLink,
            ausgang_db: 0.0,
            waerme: waerme_std(),
            preset_name: preset_std(),
        }
    }
}

/// Parameter-IDs von OSYNTH Opto-2A (fester Vertrag für Automation & Makros).
pub mod opto2a_param {
    use super::*;

    pub const PEAK_REDUCTION: u32 = 0;
    pub const GAIN_DB: u32 = 1;
    pub const MODUS: u32 = 2;
    pub const R37_EMPHASIS: u32 = 3;
    pub const VU_MODUS: u32 = 4;
    pub const MIX: u32 = 5;
    pub const SC_HPF_HZ: u32 = 6;
    pub const STEREO_MODUS: u32 = 7;
    pub const AUSGANG_DB: u32 = 8;
    pub const WAERME: u32 = 9;
    pub const ANZAHL: u32 = 10;

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        Some(match id {
            PEAK_REDUCTION => ParamBereich::linear(0.0, 100.0, 35.0, Keine),
            GAIN_DB => ParamBereich::linear(-18.0, 36.0, 0.0, Db),
            MODUS => ParamBereich::auswahl(&Opto2aModus::NAMEN, 0),
            R37_EMPHASIS => ParamBereich::linear(0.0, 1.0, 0.35, Prozent),
            VU_MODUS => ParamBereich::auswahl(&Opto2aVuModus::NAMEN, 0),
            MIX => ParamBereich::linear(0.0, 1.0, 1.0, Prozent),
            SC_HPF_HZ => ParamBereich::log(20.0, 300.0, 20.0, Hz),
            STEREO_MODUS => ParamBereich::auswahl(&Opto2aStereoModus::NAMEN, 0),
            AUSGANG_DB => ParamBereich::linear(-18.0, 18.0, 0.0, Db),
            WAERME => ParamBereich::linear(0.0, 1.0, 0.55, Prozent),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            PEAK_REDUCTION => "Peak Reduction",
            GAIN_DB => "Gain",
            MODUS => "Komp / Limit",
            R37_EMPHASIS => "R37 Emphasis",
            VU_MODUS => "VU-Anzeige",
            MIX => "Mix",
            SC_HPF_HZ => "SC-HPF",
            STEREO_MODUS => "Stereo-Kopplung",
            AUSGANG_DB => "Ausgang",
            WAERME => "Röhren-Wärme",
            _ => return None,
        })
    }
}

impl Opto2aEinstellung {
    pub fn wert(&self, id: u32) -> Option<f64> {
        use opto2a_param::*;
        Some(match id {
            PEAK_REDUCTION => self.peak_reduction,
            GAIN_DB => self.gain_db,
            MODUS => self.modus as u8 as f64,
            R37_EMPHASIS => self.r37_emphasis,
            VU_MODUS => self.vu_modus as u8 as f64,
            MIX => self.mix,
            SC_HPF_HZ => self.sc_hpf_hz,
            STEREO_MODUS => self.stereo_modus as u8 as f64,
            AUSGANG_DB => self.ausgang_db,
            WAERME => self.waerme,
            _ => return None,
        })
    }

    pub fn setzen(&mut self, id: u32, w: f64) {
        use opto2a_param::*;
        match id {
            PEAK_REDUCTION => self.peak_reduction = w,
            GAIN_DB => self.gain_db = w,
            MODUS => self.modus = Opto2aModus::aus_index(w.round() as usize),
            R37_EMPHASIS => self.r37_emphasis = w,
            VU_MODUS => self.vu_modus = Opto2aVuModus::aus_index(w.round() as usize),
            MIX => self.mix = w,
            SC_HPF_HZ => self.sc_hpf_hz = w,
            STEREO_MODUS => self.stereo_modus = Opto2aStereoModus::aus_index(w.round() as usize),
            AUSGANG_DB => self.ausgang_db = w,
            WAERME => self.waerme = w,
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// 24 musikalische Werks-Presets in 5 Kategorien
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opto2aWerksPresetInfo {
    pub name: &'static str,
    pub gruppe: &'static str,
    pub kurz: &'static str,
}

pub const OPTO2A_WERKS_GRUPPEN: [&str; 5] = [
    "Vocals",
    "Bass",
    "Synth & Pads",
    "Mix-Glue",
    "Parallel",
];

pub const OPTO2A_WERKS_PRESETS: [Opto2aWerksPresetInfo; 24] = [
    // 1. Vocals (5)
    Opto2aWerksPresetInfo { name: "Vocals · Samt-Leveler", gruppe: "Vocals", kurz: "Samt-Leveler" },
    Opto2aWerksPresetInfo { name: "Vocals · Pop Lead Präsenz", gruppe: "Vocals", kurz: "Pop Lead Präsenz" },
    Opto2aWerksPresetInfo { name: "Vocals · Intime Ballade", gruppe: "Vocals", kurz: "Intime Ballade" },
    Opto2aWerksPresetInfo { name: "Vocals · Sprache & Rap Fest", gruppe: "Vocals", kurz: "Sprache & Rap Fest" },
    Opto2aWerksPresetInfo { name: "Vocals · Backing-Chor Weich", gruppe: "Vocals", kurz: "Backing-Chor Weich" },
    // 2. Bass (5)
    Opto2aWerksPresetInfo { name: "Bass · Sub-Fundament Fest", gruppe: "Bass", kurz: "Sub-Fundament Fest" },
    Opto2aWerksPresetInfo { name: "Bass · Fingerbass Warm", gruppe: "Bass", kurz: "Fingerbass Warm" },
    Opto2aWerksPresetInfo { name: "Bass · Synth-Bass Röhre", gruppe: "Bass", kurz: "Synth-Bass Röhre" },
    Opto2aWerksPresetInfo { name: "Bass · 808-Sustain Rund", gruppe: "Bass", kurz: "808-Sustain Rund" },
    Opto2aWerksPresetInfo { name: "Bass · Slap-Kontrolle", gruppe: "Bass", kurz: "Slap-Kontrolle" },
    // 3. Synth & Pads (5)
    Opto2aWerksPresetInfo { name: "Synth · Analog-Fläche Breit", gruppe: "Synth & Pads", kurz: "Analog-Fläche Breit" },
    Opto2aWerksPresetInfo { name: "Synth · Lead-Samt", gruppe: "Synth & Pads", kurz: "Lead-Samt" },
    Opto2aWerksPresetInfo { name: "Synth · E-Piano Glanz", gruppe: "Synth & Pads", kurz: "E-Piano Glanz" },
    Opto2aWerksPresetInfo { name: "Synth · Streicher Atem", gruppe: "Synth & Pads", kurz: "Streicher Atem" },
    Opto2aWerksPresetInfo { name: "Synth · Arpeggio Gebettet", gruppe: "Synth & Pads", kurz: "Arpeggio Gebettet" },
    // 4. Mix-Glue (5)
    Opto2aWerksPresetInfo { name: "Mix-Glue · Master-Kleber Sanft", gruppe: "Mix-Glue", kurz: "Master-Kleber Sanft" },
    Opto2aWerksPresetInfo { name: "Mix-Glue · Akustik-Bus Warm", gruppe: "Mix-Glue", kurz: "Akustik-Bus Warm" },
    Opto2aWerksPresetInfo { name: "Mix-Glue · Drum-Bus Luftig", gruppe: "Mix-Glue", kurz: "Drum-Bus Luftig" },
    Opto2aWerksPresetInfo { name: "Mix-Glue · Instrumente Dual", gruppe: "Mix-Glue", kurz: "Instrumente Dual" },
    Opto2aWerksPresetInfo { name: "Mix-Glue · Röhren-Stufe Pur", gruppe: "Mix-Glue", kurz: "Röhren-Stufe Pur" },
    // 5. Parallel (4)
    Opto2aWerksPresetInfo { name: "Parallel · Vocal-Dichte 35 %", gruppe: "Parallel", kurz: "Vocal-Dichte 35 %" },
    Opto2aWerksPresetInfo { name: "Parallel · Bass-Druck 45 %", gruppe: "Parallel", kurz: "Bass-Druck 45 %" },
    Opto2aWerksPresetInfo { name: "Parallel · Drum-Atmen 30 %", gruppe: "Parallel", kurz: "Drum-Atmen 30 %" },
    Opto2aWerksPresetInfo { name: "Parallel · Limit-Glut 25 %", gruppe: "Parallel", kurz: "Limit-Glut 25 %" },
];

/// Baut eines der 24 Werks-Presets nach seinem Namen.
pub fn opto2a_werks_preset(name: &str) -> Option<Opto2aEinstellung> {
    use Opto2aModus::*;
    use Opto2aStereoModus::*;

    let mut e = Opto2aEinstellung { preset_name: name.to_string(), ..Default::default() };
    match name {
        // 1. Vocals
        "Vocals · Samt-Leveler" => {
            e.peak_reduction = 35.0; e.gain_db = 2.5; e.modus = Komp; e.r37_emphasis = 0.35;
            e.sc_hpf_hz = 60.0; e.waerme = 0.55; e.mix = 1.0;
        }
        "Vocals · Pop Lead Präsenz" => {
            e.peak_reduction = 52.0; e.gain_db = 5.0; e.modus = Komp; e.r37_emphasis = 0.65;
            e.sc_hpf_hz = 90.0; e.waerme = 0.68; e.mix = 1.0;
        }
        "Vocals · Intime Ballade" => {
            e.peak_reduction = 28.0; e.gain_db = 2.0; e.modus = Komp; e.r37_emphasis = 0.25;
            e.sc_hpf_hz = 45.0; e.waerme = 0.72; e.mix = 1.0;
        }
        "Vocals · Sprache & Rap Fest" => {
            e.peak_reduction = 64.0; e.gain_db = 7.0; e.modus = Limit; e.r37_emphasis = 0.70;
            e.sc_hpf_hz = 110.0; e.waerme = 0.50; e.mix = 1.0;
        }
        "Vocals · Backing-Chor Weich" => {
            e.peak_reduction = 46.0; e.gain_db = 4.0; e.modus = Komp; e.r37_emphasis = 0.50;
            e.sc_hpf_hz = 120.0; e.stereo_modus = DualMono; e.waerme = 0.60;
        }

        // 2. Bass
        "Bass · Sub-Fundament Fest" => {
            e.peak_reduction = 56.0; e.gain_db = 5.5; e.modus = Limit; e.r37_emphasis = 0.05;
            e.sc_hpf_hz = 25.0; e.waerme = 0.65; e.mix = 1.0;
        }
        "Bass · Fingerbass Warm" => {
            e.peak_reduction = 42.0; e.gain_db = 3.5; e.modus = Komp; e.r37_emphasis = 0.20;
            e.sc_hpf_hz = 35.0; e.waerme = 0.75; e.mix = 1.0;
        }
        "Bass · Synth-Bass Röhre" => {
            e.peak_reduction = 48.0; e.gain_db = 5.0; e.modus = Komp; e.r37_emphasis = 0.30;
            e.sc_hpf_hz = 55.0; e.waerme = 0.90; e.ausgang_db = -1.0;
        }
        "Bass · 808-Sustain Rund" => {
            e.peak_reduction = 60.0; e.gain_db = 6.0; e.modus = Komp; e.r37_emphasis = 0.0;
            e.sc_hpf_hz = 20.0; e.waerme = 0.80; e.ausgang_db = -1.0;
        }
        "Bass · Slap-Kontrolle" => {
            e.peak_reduction = 58.0; e.gain_db = 5.0; e.modus = Limit; e.r37_emphasis = 0.75;
            e.sc_hpf_hz = 40.0; e.waerme = 0.55; e.mix = 1.0;
        }

        // 3. Synth & Pads
        "Synth · Analog-Fläche Breit" => {
            e.peak_reduction = 32.0; e.gain_db = 2.0; e.modus = Komp; e.r37_emphasis = 0.40;
            e.sc_hpf_hz = 80.0; e.stereo_modus = DualMono; e.waerme = 0.65;
        }
        "Synth · Lead-Samt" => {
            e.peak_reduction = 44.0; e.gain_db = 3.5; e.modus = Komp; e.r37_emphasis = 0.60;
            e.sc_hpf_hz = 100.0; e.waerme = 0.78;
        }
        "Synth · E-Piano Glanz" => {
            e.peak_reduction = 38.0; e.gain_db = 3.0; e.modus = Komp; e.r37_emphasis = 0.45;
            e.sc_hpf_hz = 70.0; e.waerme = 0.60;
        }
        "Synth · Streicher Atem" => {
            e.peak_reduction = 26.0; e.gain_db = 1.5; e.modus = Komp; e.r37_emphasis = 0.30;
            e.sc_hpf_hz = 90.0; e.stereo_modus = DualMono; e.waerme = 0.50;
        }
        "Synth · Arpeggio Gebettet" => {
            e.peak_reduction = 50.0; e.gain_db = 4.5; e.modus = Limit; e.r37_emphasis = 0.55;
            e.sc_hpf_hz = 130.0; e.waerme = 0.58;
        }

        // 4. Mix-Glue
        "Mix-Glue · Master-Kleber Sanft" => {
            e.peak_reduction = 22.0; e.gain_db = 1.5; e.modus = Komp; e.r37_emphasis = 0.25;
            e.sc_hpf_hz = 95.0; e.waerme = 0.42; e.mix = 1.0;
        }
        "Mix-Glue · Akustik-Bus Warm" => {
            e.peak_reduction = 34.0; e.gain_db = 2.5; e.modus = Komp; e.r37_emphasis = 0.40;
            e.sc_hpf_hz = 75.0; e.waerme = 0.62;
        }
        "Mix-Glue · Drum-Bus Luftig" => {
            e.peak_reduction = 30.0; e.gain_db = 2.5; e.modus = Komp; e.r37_emphasis = 0.20;
            e.sc_hpf_hz = 135.0; e.waerme = 0.68; e.mix = 0.75;
        }
        "Mix-Glue · Instrumente Dual" => {
            e.peak_reduction = 28.0; e.gain_db = 2.0; e.modus = Komp; e.r37_emphasis = 0.35;
            e.sc_hpf_hz = 85.0; e.stereo_modus = DualMono; e.waerme = 0.55;
        }
        "Mix-Glue · Röhren-Stufe Pur" => {
            e.peak_reduction = 0.0; e.gain_db = 3.0; e.modus = Komp; e.r37_emphasis = 0.0;
            e.sc_hpf_hz = 20.0; e.waerme = 0.85; e.ausgang_db = -3.0;
        }

        // 5. Parallel
        "Parallel · Vocal-Dichte 35 %" => {
            e.peak_reduction = 76.0; e.gain_db = 10.0; e.modus = Limit; e.r37_emphasis = 0.60;
            e.sc_hpf_hz = 110.0; e.waerme = 0.75; e.mix = 0.35; e.ausgang_db = -1.5;
        }
        "Parallel · Bass-Druck 45 %" => {
            e.peak_reduction = 72.0; e.gain_db = 9.0; e.modus = Limit; e.r37_emphasis = 0.10;
            e.sc_hpf_hz = 30.0; e.waerme = 0.85; e.mix = 0.45; e.ausgang_db = -1.5;
        }
        "Parallel · Drum-Atmen 30 %" => {
            e.peak_reduction = 82.0; e.gain_db = 11.0; e.modus = Komp; e.r37_emphasis = 0.30;
            e.sc_hpf_hz = 90.0; e.waerme = 0.80; e.mix = 0.30; e.ausgang_db = -2.0;
        }
        "Parallel · Limit-Glut 25 %" => {
            e.peak_reduction = 88.0; e.gain_db = 12.0; e.modus = Limit; e.r37_emphasis = 0.45;
            e.sc_hpf_hz = 100.0; e.waerme = 1.0; e.mix = 0.25; e.ausgang_db = -2.5;
        }

        _ => return None,
    }
    Some(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_24_opto2a_presets_gueltig_und_rundlauf() {
        assert_eq!(OPTO2A_WERKS_PRESETS.len(), 24);
        for info in OPTO2A_WERKS_PRESETS {
            assert!(OPTO2A_WERKS_GRUPPEN.contains(&info.gruppe), "unbekannte Gruppe: {}", info.gruppe);
            let e = opto2a_werks_preset(info.name).expect("Preset existiert");
            assert_eq!(e.preset_name, info.name);
            let json = serde_json::to_string(&e).unwrap();
            let zurueck: Opto2aEinstellung = serde_json::from_str(&json).unwrap();
            assert_eq!(zurueck, e);
            for id in 0..opto2a_param::ANZAHL {
                let b = opto2a_param::bereich(id).unwrap();
                let w = e.wert(id).unwrap();
                assert!(w >= b.min - 1e-9 && w <= b.max + 1e-9, "{} id {id}: {w}", info.name);
            }
        }
    }
}
