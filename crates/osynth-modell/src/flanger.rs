//! OSYNTH Flanger (`OSY-139`): Kammfilter- & Through-Zero-Tape-Flanger auf `zeit_kern`-Basis.
//!
//! * 4 Modi: `Klassisch`, `Through-Zero` (echtes Through-Zero-Flanging mit phasenkorrektem
//!   Dry-Referenzdelay inkl. PDC-Latenzmeldung), `Tape` (`TapeStufe`), `Jet-BBD` (`BbdStufe`).
//! * Bipolares Feedback (`−98 % … +98 %`), stabil begrenzt durch `FeedbackLimiter`.
//! * 24 musikalische Werks-Presets in 6 Kategorien.
use crate::geraete::{ParamBereich, ParamEinheit};
use crate::modulation::ModNote;
use serde::{Deserialize, Serialize};

/// `Plugin::plugin_id` von OSYNTH Flanger (`OSY-139`).
pub const FLANGER_KENNUNG: &str = "osynth.flanger";
/// Anzeigename von OSYNTH Flanger.
pub const FLANGER_NAME: &str = "Flanger";

/// Feste Dry-Referenzverzögerung (in Sekunden) im `Through-Zero`-Modus (`5,0 ms` = 240 Samples @ 48 kHz).
pub const FLANGER_TZF_LATENZ_S: f64 = 0.005;

fn ist_null(x: &f64) -> bool { *x == 0.0 }
fn ist_falsch(b: &bool) -> bool { !*b }
fn ist_standard<T: Default + PartialEq>(x: &T) -> bool { *x == T::default() }

/// Modus von OSYNTH Flanger.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlangerModus {
    /// Klassischer sauberer Stereo-Flanger (0 Samples Latenz)
    #[default]
    Klassisch,
    /// Echtes Through-Zero-Tape-Flanging: Wet kreuzt `Δt = 0` mit vollem Auslöschungspunkt (PDC aktiv)
    ThroughZero,
    /// Bandmaschinen-Flanger mit asymmetrischer Sättigung, Kopf-EQ & Wow/Flutter (`TapeStufe`)
    Tape,
    /// Druckvoller Analog-Jet-Flanger mit `BbdStufe`
    JetBbd,
}

impl FlangerModus {
    pub const ALLE: [FlangerModus; 4] = [
        FlangerModus::Klassisch,
        FlangerModus::ThroughZero,
        FlangerModus::Tape,
        FlangerModus::JetBbd,
    ];
    pub const NAMEN: [&'static str; 4] = ["Klassisch", "Through-Zero", "Tape", "Jet-BBD"];
    pub const KURZ: [&'static str; 4] = ["Klassik", "Thru-Zero", "Tape", "Jet-BBD"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(FlangerModus::Klassisch)
    }
}

fn rate_hz_std() -> f64 { 0.35 }
fn ist_rate_hz_std(x: &f64) -> bool { *x == 0.35 }
fn rate_note_std() -> ModNote { ModNote::Takte2 }
fn ist_rate_note_std(n: &ModNote) -> bool { *n == ModNote::Takte2 }
fn tiefe_std() -> f64 { 0.65 }
fn ist_tiefe_std(x: &f64) -> bool { *x == 0.65 }
fn manuell_std() -> f64 { 2.5 }
fn ist_manuell_std(x: &f64) -> bool { *x == 2.5 }
fn fb_std() -> f64 { 0.55 }
fn ist_fb_std(x: &f64) -> bool { *x == 0.55 }
fn stereo_phase_std() -> f64 { 90.0 }
fn ist_stereo_phase_std(x: &f64) -> bool { *x == 90.0 }
fn hp_std() -> f64 { 60.0 }
fn ist_hp_std(x: &f64) -> bool { *x == 60.0 }
fn mix_std() -> f64 { 0.50 }
fn ist_mix_std(x: &f64) -> bool { *x == 0.50 }

const PRESET_STD: &str = "Subtil · Studio Bewegung";
fn preset_std() -> String { PRESET_STD.to_string() }
fn ist_preset_std(s: &String) -> bool { s == PRESET_STD }

/// Einstellungen von OSYNTH Flanger (`OSY-139`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlangerEinstellung {
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub modus: FlangerModus,
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub sync: bool,
    /// Freie LFO-Rate (`0,03…8,0 Hz`)
    #[serde(default = "rate_hz_std", skip_serializing_if = "ist_rate_hz_std")]
    pub rate_hz: f64,
    /// Tempo-Sync-Notenwert
    #[serde(default = "rate_note_std", skip_serializing_if = "ist_rate_note_std")]
    pub rate_note: ModNote,
    /// Modulationstiefe (`0,0..=1,0`)
    #[serde(default = "tiefe_std", skip_serializing_if = "ist_tiefe_std")]
    pub tiefe: f64,
    /// Zentral-Verzögerung in ms (`0,2…15,0 ms`; im Through-Zero-Modus Mittelpunkt bei `2,5 ms` = `Δt = 0`)
    #[serde(default = "manuell_std", skip_serializing_if = "ist_manuell_std")]
    pub manuell_ms: f64,
    /// Bipolares Feedback (`−0,98…+0,98`; negativ = hohler Kamm, positiv = Jet-Resonanz)
    #[serde(default = "fb_std", skip_serializing_if = "ist_fb_std")]
    pub feedback: f64,
    /// Stereo-Phasenversatz zwischen L und R (`0…180°`)
    #[serde(default = "stereo_phase_std", skip_serializing_if = "ist_stereo_phase_std")]
    pub stereo_phase_grad: f64,
    /// Hochpass auf dem Wet- & Feedback-Weg (`20…1200 Hz`)
    #[serde(default = "hp_std", skip_serializing_if = "ist_hp_std")]
    pub hochpass_hz: f64,
    /// Trocken/Effekt-Mischung (`0,0..=1,0`)
    #[serde(default = "mix_std", skip_serializing_if = "ist_mix_std")]
    pub mix: f64,
    /// Ausgangspegel (`−18…+12 dB`)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub ausgang_db: f64,
    /// Zuletzt geladenes Werks-Preset (nur Anzeige)
    #[serde(default = "preset_std", skip_serializing_if = "ist_preset_std")]
    pub preset_name: String,
}

impl Default for FlangerEinstellung {
    fn default() -> Self {
        FlangerEinstellung {
            modus: FlangerModus::Klassisch,
            sync: false,
            rate_hz: rate_hz_std(),
            rate_note: rate_note_std(),
            tiefe: tiefe_std(),
            manuell_ms: manuell_std(),
            feedback: fb_std(),
            stereo_phase_grad: stereo_phase_std(),
            hochpass_hz: hp_std(),
            mix: mix_std(),
            ausgang_db: 0.0,
            preset_name: preset_std(),
        }
    }
}

impl FlangerEinstellung {
    /// Gemeldete Latenz in Samples bei `abtastrate` (nur im `Through-Zero`-Modus > 0 für PDC).
    pub fn latenz(&self, abtastrate: f64) -> usize {
        if self.modus == FlangerModus::ThroughZero {
            (FLANGER_TZF_LATENZ_S * abtastrate.max(8000.0)).round() as usize
        } else {
            0
        }
    }
}

/// Parameter-IDs von OSYNTH Flanger (fester Vertrag für Automation & Makros).
pub mod flanger_param {
    use super::*;

    pub const MODUS: u32 = 0;
    pub const SYNC: u32 = 1;
    pub const RATE_HZ: u32 = 2;
    pub const RATE_NOTE: u32 = 3;
    pub const TIEFE: u32 = 4;
    pub const MANUELL_MS: u32 = 5;
    pub const FEEDBACK: u32 = 6;
    pub const STEREO_PHASE: u32 = 7;
    pub const HOCHPASS_HZ: u32 = 8;
    pub const MIX: u32 = 9;
    pub const AUSGANG_DB: u32 = 10;
    pub const ANZAHL: u32 = 11;

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        Some(match id {
            MODUS => ParamBereich::auswahl(&FlangerModus::NAMEN, 0),
            SYNC => ParamBereich::schalter(false),
            RATE_HZ => ParamBereich::log(0.03, 8.0, 0.35, Hz),
            RATE_NOTE => ParamBereich::auswahl(&ModNote::NAMEN, 11),
            TIEFE => ParamBereich::linear(0.0, 1.0, 0.65, Prozent),
            MANUELL_MS => ParamBereich::log(0.2, 15.0, 2.5, Ms),
            FEEDBACK => ParamBereich::linear(-0.98, 0.98, 0.55, Prozent),
            STEREO_PHASE => ParamBereich::linear(0.0, 180.0, 90.0, Grad),
            HOCHPASS_HZ => ParamBereich::log(20.0, 1200.0, 60.0, Hz),
            MIX => ParamBereich::linear(0.0, 1.0, 0.50, Prozent),
            AUSGANG_DB => ParamBereich::linear(-18.0, 12.0, 0.0, Db),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            MODUS => "Modus",
            SYNC => "Tempo-Sync",
            RATE_HZ => "Rate",
            RATE_NOTE => "Notenwert",
            TIEFE => "Tiefe",
            MANUELL_MS => "Manuell",
            FEEDBACK => "Feedback",
            STEREO_PHASE => "Stereo-Phase",
            HOCHPASS_HZ => "Hochpass",
            MIX => "Mix",
            AUSGANG_DB => "Ausgang",
            _ => return None,
        })
    }
}

impl FlangerEinstellung {
    pub fn wert(&self, id: u32) -> Option<f64> {
        use flanger_param::*;
        Some(match id {
            MODUS => self.modus as u8 as f64,
            SYNC => usize::from(self.sync) as f64,
            RATE_HZ => self.rate_hz,
            RATE_NOTE => self.rate_note as u8 as f64,
            TIEFE => self.tiefe,
            MANUELL_MS => self.manuell_ms,
            FEEDBACK => self.feedback,
            STEREO_PHASE => self.stereo_phase_grad,
            HOCHPASS_HZ => self.hochpass_hz,
            MIX => self.mix,
            AUSGANG_DB => self.ausgang_db,
            _ => return None,
        })
    }

    pub fn setzen(&mut self, id: u32, w: f64) {
        use flanger_param::*;
        match id {
            MODUS => self.modus = FlangerModus::aus_index(w.round() as usize),
            SYNC => self.sync = w >= 0.5,
            RATE_HZ => self.rate_hz = w,
            RATE_NOTE => self.rate_note = ModNote::aus_index(w.round() as usize),
            TIEFE => self.tiefe = w,
            MANUELL_MS => self.manuell_ms = w,
            FEEDBACK => self.feedback = w,
            STEREO_PHASE => self.stereo_phase_grad = w,
            HOCHPASS_HZ => self.hochpass_hz = w,
            MIX => self.mix = w,
            AUSGANG_DB => self.ausgang_db = w,
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// 24 musikalische Werks-Presets in 6 Kategorien
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlangerWerksPresetInfo {
    pub name: &'static str,
    pub gruppe: &'static str,
    pub kurz: &'static str,
}

pub const FLANGER_WERKS_GRUPPEN: [&str; 6] = [
    "Subtil & Studio",
    "Through-Zero & Tape",
    "Jet & Resonanz",
    "Stereo & Breite",
    "Gitarre & Keys",
    "Kreativ & Extrem",
];

pub const FLANGER_WERKS_PRESETS: [FlangerWerksPresetInfo; 24] = [
    // 1. Subtil & Studio (4)
    FlangerWerksPresetInfo { name: "Subtil · Studio Bewegung", gruppe: "Subtil & Studio", kurz: "Studio Bewegung" },
    FlangerWerksPresetInfo { name: "Subtil · Seidiger Glanz", gruppe: "Subtil & Studio", kurz: "Seidiger Glanz" },
    FlangerWerksPresetInfo { name: "Subtil · Bass-Kamm 220 Hz", gruppe: "Subtil & Studio", kurz: "Bass-Kamm 220 Hz" },
    FlangerWerksPresetInfo { name: "Subtil · Mix-Belebung", gruppe: "Subtil & Studio", kurz: "Mix-Belebung" },
    // 2. Through-Zero & Tape (4)
    FlangerWerksPresetInfo { name: "TZF · Abbey Road Nullpunkt", gruppe: "Through-Zero & Tape", kurz: "Abbey Road Nullpunkt" },
    FlangerWerksPresetInfo { name: "TZF · Langsamer 4-Takt-Sog", gruppe: "Through-Zero & Tape", kurz: "Langsamer 4-Takt-Sog" },
    FlangerWerksPresetInfo { name: "Tape · Doppel-Bandmaschine", gruppe: "Through-Zero & Tape", kurz: "Doppel-Bandmaschine" },
    FlangerWerksPresetInfo { name: "Tape · Psychedelisch 60s", gruppe: "Through-Zero & Tape", kurz: "Psychedelisch 60s" },
    // 3. Jet & Resonanz (4)
    FlangerWerksPresetInfo { name: "Jet · Klassik Düsenjet", gruppe: "Jet & Resonanz", kurz: "Klassik Düsenjet" },
    FlangerWerksPresetInfo { name: "Jet · BBD Druckwelle", gruppe: "Jet & Resonanz", kurz: "BBD Druckwelle" },
    FlangerWerksPresetInfo { name: "Jet · Hohler Negativ-Kamm", gruppe: "Jet & Resonanz", kurz: "Hohler Negativ-Kamm" },
    FlangerWerksPresetInfo { name: "Jet · 8-Takt-Riser", gruppe: "Jet & Resonanz", kurz: "8-Takt-Riser" },
    // 4. Stereo & Breite (4)
    FlangerWerksPresetInfo { name: "Stereo · 180° Gegenlauf", gruppe: "Stereo & Breite", kurz: "180° Gegenlauf" },
    FlangerWerksPresetInfo { name: "Stereo · Drum-Bus Luft", gruppe: "Stereo & Breite", kurz: "Drum-Bus Luft" },
    FlangerWerksPresetInfo { name: "Stereo · Breite Pad-Kante", gruppe: "Stereo & Breite", kurz: "Breite Pad-Kante" },
    FlangerWerksPresetInfo { name: "Stereo · TZF Stereo-Schnitt", gruppe: "Stereo & Breite", kurz: "TZF Stereo-Schnitt" },
    // 5. Gitarre & Keys (4)
    FlangerWerksPresetInfo { name: "Gitarre · Electric Mistress", gruppe: "Gitarre & Keys", kurz: "Electric Mistress" },
    FlangerWerksPresetInfo { name: "Gitarre · 80s Rock Sweep", gruppe: "Gitarre & Keys", kurz: "80s Rock Sweep" },
    FlangerWerksPresetInfo { name: "Keys · Clavinet Funk", gruppe: "Gitarre & Keys", kurz: "Clavinet Funk" },
    FlangerWerksPresetInfo { name: "Keys · Warmes Tape-Pad", gruppe: "Gitarre & Keys", kurz: "Warmes Tape-Pad" },
    // 6. Kreativ & Extrem (4)
    FlangerWerksPresetInfo { name: "Kreativ · Metallische Röhre", gruppe: "Kreativ & Extrem", kurz: "Metallische Röhre" },
    FlangerWerksPresetInfo { name: "Kreativ · Glas-Resonanz −92 %", gruppe: "Kreativ & Extrem", kurz: "Glas-Resonanz −92 %" },
    FlangerWerksPresetInfo { name: "Kreativ · Roboter-Kamm", gruppe: "Kreativ & Extrem", kurz: "Roboter-Kamm" },
    FlangerWerksPresetInfo { name: "Kreativ · Schneller 1/8-Schnitt", gruppe: "Kreativ & Extrem", kurz: "Schneller 1/8-Schnitt" },
];

/// Baut eines der 24 Werks-Presets nach seinem Namen.
pub fn flanger_werks_preset(name: &str) -> Option<FlangerEinstellung> {
    use FlangerModus::*;
    use ModNote::*;

    let mut e = FlangerEinstellung { preset_name: name.to_string(), ..Default::default() };
    match name {
        // 1. Subtil & Studio
        "Subtil · Studio Bewegung" => {
            e.modus = Klassisch; e.rate_hz = 0.28; e.tiefe = 0.42; e.manuell_ms = 2.6;
            e.feedback = 0.30; e.stereo_phase_grad = 90.0; e.hochpass_hz = 120.0; e.mix = 0.35;
        }
        "Subtil · Seidiger Glanz" => {
            e.modus = Tape; e.rate_hz = 0.18; e.tiefe = 0.35; e.manuell_ms = 3.2;
            e.feedback = 0.25; e.stereo_phase_grad = 70.0; e.hochpass_hz = 180.0; e.mix = 0.30;
        }
        "Subtil · Bass-Kamm 220 Hz" => {
            e.modus = Klassisch; e.rate_hz = 0.40; e.tiefe = 0.50; e.manuell_ms = 2.0;
            e.feedback = 0.45; e.stereo_phase_grad = 120.0; e.hochpass_hz = 220.0; e.mix = 0.40;
        }
        "Subtil · Mix-Belebung" => {
            e.modus = Klassisch; e.rate_hz = 0.22; e.tiefe = 0.28; e.manuell_ms = 4.2;
            e.feedback = -0.22; e.stereo_phase_grad = 110.0; e.hochpass_hz = 160.0; e.mix = 0.26;
        }

        // 2. Through-Zero & Tape
        "TZF · Abbey Road Nullpunkt" => {
            e.modus = ThroughZero; e.rate_hz = 0.24; e.tiefe = 0.72; e.manuell_ms = 2.5;
            e.feedback = 0.35; e.stereo_phase_grad = 0.0; e.hochpass_hz = 20.0; e.mix = 0.50;
        }
        "TZF · Langsamer 4-Takt-Sog" => {
            e.modus = ThroughZero; e.sync = true; e.rate_note = Takte4; e.tiefe = 0.85; e.manuell_ms = 2.5;
            e.feedback = 0.58; e.stereo_phase_grad = 35.0; e.hochpass_hz = 35.0; e.mix = 0.50;
        }
        "Tape · Doppel-Bandmaschine" => {
            e.modus = Tape; e.rate_hz = 0.32; e.tiefe = 0.68; e.manuell_ms = 3.4;
            e.feedback = 0.48; e.stereo_phase_grad = 60.0; e.hochpass_hz = 55.0; e.mix = 0.50;
        }
        "Tape · Psychedelisch 60s" => {
            e.modus = ThroughZero; e.rate_hz = 0.42; e.tiefe = 0.90; e.manuell_ms = 2.5;
            e.feedback = -0.62; e.stereo_phase_grad = 90.0; e.hochpass_hz = 40.0; e.mix = 0.50;
        }

        // 3. Jet & Resonanz
        "Jet · Klassik Düsenjet" => {
            e.modus = Klassisch; e.rate_hz = 0.20; e.tiefe = 0.88; e.manuell_ms = 1.8;
            e.feedback = 0.82; e.stereo_phase_grad = 40.0; e.hochpass_hz = 60.0; e.mix = 0.55;
        }
        "Jet · BBD Druckwelle" => {
            e.modus = JetBbd; e.rate_hz = 0.28; e.tiefe = 0.84; e.manuell_ms = 2.2;
            e.feedback = 0.86; e.stereo_phase_grad = 65.0; e.hochpass_hz = 75.0; e.mix = 0.55;
        }
        "Jet · Hohler Negativ-Kamm" => {
            e.modus = JetBbd; e.rate_hz = 0.36; e.tiefe = 0.78; e.manuell_ms = 2.8;
            e.feedback = -0.82; e.stereo_phase_grad = 80.0; e.hochpass_hz = 85.0; e.mix = 0.52;
        }
        "Jet · 8-Takt-Riser" => {
            e.modus = JetBbd; e.sync = true; e.rate_note = Takte8; e.tiefe = 0.94; e.manuell_ms = 1.6;
            e.feedback = 0.88; e.stereo_phase_grad = 50.0; e.hochpass_hz = 90.0; e.mix = 0.58;
        }

        // 4. Stereo & Breite
        "Stereo · 180° Gegenlauf" => {
            e.modus = Klassisch; e.rate_hz = 0.45; e.tiefe = 0.65; e.manuell_ms = 3.5;
            e.feedback = 0.45; e.stereo_phase_grad = 180.0; e.hochpass_hz = 110.0; e.mix = 0.48;
        }
        "Stereo · Drum-Bus Luft" => {
            e.modus = Tape; e.sync = true; e.rate_note = Takte2; e.tiefe = 0.55; e.manuell_ms = 2.2;
            e.feedback = 0.42; e.stereo_phase_grad = 140.0; e.hochpass_hz = 280.0; e.mix = 0.34;
        }
        "Stereo · Breite Pad-Kante" => {
            e.modus = Tape; e.rate_hz = 0.16; e.tiefe = 0.72; e.manuell_ms = 5.5;
            e.feedback = -0.45; e.stereo_phase_grad = 165.0; e.hochpass_hz = 100.0; e.mix = 0.48;
        }
        "Stereo · TZF Stereo-Schnitt" => {
            e.modus = ThroughZero; e.rate_hz = 0.30; e.tiefe = 0.78; e.manuell_ms = 2.5;
            e.feedback = 0.40; e.stereo_phase_grad = 180.0; e.hochpass_hz = 50.0; e.mix = 0.50;
        }

        // 5. Gitarre & Keys
        "Gitarre · Electric Mistress" => {
            e.modus = JetBbd; e.rate_hz = 0.42; e.tiefe = 0.62; e.manuell_ms = 3.0;
            e.feedback = 0.64; e.stereo_phase_grad = 90.0; e.hochpass_hz = 90.0; e.mix = 0.48;
        }
        "Gitarre · 80s Rock Sweep" => {
            e.modus = JetBbd; e.rate_hz = 0.55; e.tiefe = 0.74; e.manuell_ms = 2.4;
            e.feedback = 0.72; e.stereo_phase_grad = 45.0; e.hochpass_hz = 110.0; e.mix = 0.50;
        }
        "Keys · Clavinet Funk" => {
            e.modus = Klassisch; e.sync = true; e.rate_note = Halbe; e.tiefe = 0.68; e.manuell_ms = 1.9;
            e.feedback = -0.68; e.stereo_phase_grad = 110.0; e.hochpass_hz = 130.0; e.mix = 0.46;
        }
        "Keys · Warmes Tape-Pad" => {
            e.modus = Tape; e.rate_hz = 0.19; e.tiefe = 0.60; e.manuell_ms = 4.6;
            e.feedback = 0.50; e.stereo_phase_grad = 120.0; e.hochpass_hz = 85.0; e.mix = 0.45;
        }

        // 6. Kreativ & Extrem
        "Kreativ · Metallische Röhre" => {
            e.modus = Klassisch; e.rate_hz = 0.12; e.tiefe = 0.25; e.manuell_ms = 4.0;
            e.feedback = 0.94; e.stereo_phase_grad = 30.0; e.hochpass_hz = 70.0; e.mix = 0.65;
        }
        "Kreativ · Glas-Resonanz −92 %" => {
            e.modus = Klassisch; e.rate_hz = 0.30; e.tiefe = 0.55; e.manuell_ms = 2.2;
            e.feedback = -0.92; e.stereo_phase_grad = 120.0; e.hochpass_hz = 110.0; e.mix = 0.60;
        }
        "Kreativ · Roboter-Kamm" => {
            e.modus = JetBbd; e.rate_hz = 5.40; e.tiefe = 0.48; e.manuell_ms = 5.5;
            e.feedback = 0.86; e.stereo_phase_grad = 150.0; e.hochpass_hz = 95.0; e.mix = 0.62;
        }
        "Kreativ · Schneller 1/8-Schnitt" => {
            e.modus = ThroughZero; e.sync = true; e.rate_note = Achtel; e.tiefe = 0.85; e.manuell_ms = 2.5;
            e.feedback = -0.70; e.stereo_phase_grad = 180.0; e.hochpass_hz = 60.0; e.mix = 0.50;
        }
        _ => return None,
    }
    Some(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_24_flanger_presets_gueltig_und_decken_alle_modi() {
        assert_eq!(FLANGER_WERKS_PRESETS.len(), 24);
        assert_eq!(FLANGER_WERKS_GRUPPEN.len(), 6);
        for info in FLANGER_WERKS_PRESETS {
            assert!(FLANGER_WERKS_GRUPPEN.contains(&info.gruppe));
            let p = flanger_werks_preset(info.name).unwrap_or_else(|| panic!("Preset fehlt: {}", info.name));
            assert_eq!(p.preset_name, info.name);
            for id in 0..flanger_param::ANZAHL {
                let w = p.wert(id).unwrap();
                let b = flanger_param::bereich(id).unwrap();
                assert!(w >= b.min - 1e-9 && w <= b.max + 1e-9, "{}: Param {id} = {w}", info.name);
            }
        }
        for m in FlangerModus::ALLE {
            assert!(FLANGER_WERKS_PRESETS.iter().any(|p| flanger_werks_preset(p.name).unwrap().modus == m));
        }
        // Latenz: nur Through-Zero > 0
        let k = FlangerEinstellung { modus: FlangerModus::Klassisch, ..Default::default() };
        let tzf = FlangerEinstellung { modus: FlangerModus::ThroughZero, ..Default::default() };
        assert_eq!(k.latenz(48_000.0), 0);
        assert_eq!(tzf.latenz(48_000.0), 240);
        assert_eq!(tzf.latenz(96_000.0), 480);
    }
}
