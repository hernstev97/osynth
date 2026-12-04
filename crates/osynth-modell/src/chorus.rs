//! OSYNTH Chorus (`OSY-139`): Charakterstarker Modulations-Chor auf `zeit_kern`-Basis.
//!
//! * 4 Modi: `Klassisch` (Stereo-Chorus), `Ensemble` (3-Phasen-Dreistimmen-Chor, Solina-Geist),
//!   `Dimension` (4-Stufen-Dimension-D-artig, breit & phasensicher), `Juno-BBD` (warmer
//!   Analog-Eimerkettensound).
//! * 3 Klang-Charaktere: `Sauber`, `Analog-BBD`, `Tape` (im Leerlauf exakt `0,0`).
//! * 24 musikalische Werks-Presets in 6 Kategorien.
use crate::geraete::{ParamBereich, ParamEinheit};
use crate::modulation::ModNote;
use serde::{Deserialize, Serialize};

/// `Plugin::plugin_id` von OSYNTH Chorus (`OSY-139`).
pub const CHORUS_KENNUNG: &str = "osynth.chorus";
/// Anzeigename von OSYNTH Chorus.
pub const CHORUS_NAME: &str = "Chorus";

fn ist_null(x: &f64) -> bool { *x == 0.0 }
fn ist_falsch(b: &bool) -> bool { !*b }
fn ist_standard<T: Default + PartialEq>(x: &T) -> bool { *x == T::default() }

/// Topologie / Modus von OSYNTH Chorus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChorusModus {
    /// Klassischer Stereo-Chorus mit zwei phasenversetzten Stimmen
    #[default]
    Klassisch,
    /// 3-Phasen-Dreistimmen-Ensemble (0°/120°/240°, Solina-/String-Machine-Charakter)
    Ensemble,
    /// 4-Stufen-Dimension-D-artig: gegenphasig gepaarte Modulatoren, breit & mono-kompatibel
    Dimension,
    /// Warmer Analog-Eimerkettensound im Roland-Juno-Geist (Dual-Dreieck-BBD)
    JunoBbd,
}

impl ChorusModus {
    pub const ALLE: [ChorusModus; 4] = [
        ChorusModus::Klassisch,
        ChorusModus::Ensemble,
        ChorusModus::Dimension,
        ChorusModus::JunoBbd,
    ];
    pub const NAMEN: [&'static str; 4] = ["Klassisch", "Ensemble", "Dimension", "Juno-BBD"];
    pub const KURZ: [&'static str; 4] = ["Klassik", "Ensemble", "Dimension", "Juno-BBD"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(ChorusModus::Klassisch)
    }
}

/// Klang-Charakter / Ära von OSYNTH Chorus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChorusCharakter {
    /// Glasklar, volle Bandbreite, null Sättigung
    #[default]
    Sauber,
    /// Warme Eimerkette (BBD-Tiefpass, Compander-Dynamik, analoge Wärme)
    AnalogBbd,
    /// Bandmaschinen-Färbung (asymmetrische Sättigung, Tonkopf-EQ, subtiles Wow/Flutter)
    Tape,
}

impl ChorusCharakter {
    pub const ALLE: [ChorusCharakter; 3] = [
        ChorusCharakter::Sauber,
        ChorusCharakter::AnalogBbd,
        ChorusCharakter::Tape,
    ];
    pub const NAMEN: [&'static str; 3] = ["Sauber", "Analog-BBD", "Tape"];
    pub const KURZ: [&'static str; 3] = ["Sauber", "BBD", "Tape"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(ChorusCharakter::Sauber)
    }
}

fn rate_hz_std() -> f64 { 0.65 }
fn ist_rate_hz_std(x: &f64) -> bool { *x == 0.65 }
fn tiefe_std() -> f64 { 0.48 }
fn ist_tiefe_std(x: &f64) -> bool { *x == 0.48 }
fn verz_std() -> f64 { 11.0 }
fn ist_verz_std(x: &f64) -> bool { *x == 11.0 }
fn stereo_phase_std() -> f64 { 90.0 }
fn ist_stereo_phase_std(x: &f64) -> bool { *x == 90.0 }
fn hp_std() -> f64 { 90.0 }
fn ist_hp_std(x: &f64) -> bool { *x == 90.0 }
fn fb_std() -> f64 { 0.15 }
fn ist_fb_std(x: &f64) -> bool { *x == 0.15 }
fn mix_std() -> f64 { 0.45 }
fn ist_mix_std(x: &f64) -> bool { *x == 0.45 }

const PRESET_STD: &str = "Subtil · Studio Glanz";
fn preset_std() -> String { PRESET_STD.to_string() }
fn ist_preset_std(s: &String) -> bool { s == PRESET_STD }

/// Einstellungen von OSYNTH Chorus (`OSY-139`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChorusEinstellung {
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub modus: ChorusModus,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub charakter: ChorusCharakter,
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub sync: bool,
    /// Freie LFO-Rate (`0,05…10,0 Hz`)
    #[serde(default = "rate_hz_std", skip_serializing_if = "ist_rate_hz_std")]
    pub rate_hz: f64,
    /// Tempo-Sync-Notenwert
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub rate_note: ModNote,
    /// Modulationstiefe (`0,0..=1,0`)
    #[serde(default = "tiefe_std", skip_serializing_if = "ist_tiefe_std")]
    pub tiefe: f64,
    /// Basis-Verzögerung / Breite in ms (`2,0…35,0 ms`)
    #[serde(default = "verz_std", skip_serializing_if = "ist_verz_std")]
    pub verzoegerung_ms: f64,
    /// Stereo-Phasenversatz zwischen L und R (`0…180°`)
    #[serde(default = "stereo_phase_std", skip_serializing_if = "ist_stereo_phase_std")]
    pub stereo_phase_grad: f64,
    /// Hochpass auf dem Wet-Signal (`20…600 Hz`, hält den Bass sauber)
    #[serde(default = "hp_std", skip_serializing_if = "ist_hp_std")]
    pub hochpass_hz: f64,
    /// Feedback / Wärme (`0,0..=0,80`)
    #[serde(default = "fb_std", skip_serializing_if = "ist_fb_std")]
    pub feedback: f64,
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

impl Default for ChorusEinstellung {
    fn default() -> Self {
        ChorusEinstellung {
            modus: ChorusModus::Klassisch,
            charakter: ChorusCharakter::Sauber,
            sync: false,
            rate_hz: rate_hz_std(),
            rate_note: ModNote::Takt1,
            tiefe: tiefe_std(),
            verzoegerung_ms: verz_std(),
            stereo_phase_grad: stereo_phase_std(),
            hochpass_hz: hp_std(),
            feedback: fb_std(),
            mix: mix_std(),
            ausgang_db: 0.0,
            preset_name: preset_std(),
        }
    }
}

/// Parameter-IDs von OSYNTH Chorus (fester Vertrag für Automation & Makros).
pub mod chorus_param {
    use super::*;

    pub const MODUS: u32 = 0;
    pub const CHARAKTER: u32 = 1;
    pub const SYNC: u32 = 2;
    pub const RATE_HZ: u32 = 3;
    pub const RATE_NOTE: u32 = 4;
    pub const TIEFE: u32 = 5;
    pub const VERZOEGERUNG_MS: u32 = 6;
    pub const STEREO_PHASE: u32 = 7;
    pub const HOCHPASS_HZ: u32 = 8;
    pub const FEEDBACK: u32 = 9;
    pub const MIX: u32 = 10;
    pub const AUSGANG_DB: u32 = 11;
    pub const ANZAHL: u32 = 12;

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        Some(match id {
            MODUS => ParamBereich::auswahl(&ChorusModus::NAMEN, 0),
            CHARAKTER => ParamBereich::auswahl(&ChorusCharakter::NAMEN, 0),
            SYNC => ParamBereich::schalter(false),
            RATE_HZ => ParamBereich::log(0.05, 10.0, 0.65, Hz),
            RATE_NOTE => ParamBereich::auswahl(&ModNote::NAMEN, 10),
            TIEFE => ParamBereich::linear(0.0, 1.0, 0.48, Prozent),
            VERZOEGERUNG_MS => ParamBereich::log(2.0, 35.0, 11.0, Ms),
            STEREO_PHASE => ParamBereich::linear(0.0, 180.0, 90.0, Grad),
            HOCHPASS_HZ => ParamBereich::log(20.0, 600.0, 90.0, Hz),
            FEEDBACK => ParamBereich::linear(0.0, 0.80, 0.15, Prozent),
            MIX => ParamBereich::linear(0.0, 1.0, 0.45, Prozent),
            AUSGANG_DB => ParamBereich::linear(-18.0, 12.0, 0.0, Db),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            MODUS => "Modus",
            CHARAKTER => "Charakter",
            SYNC => "Tempo-Sync",
            RATE_HZ => "Rate",
            RATE_NOTE => "Notenwert",
            TIEFE => "Tiefe",
            VERZOEGERUNG_MS => "Verzögerung",
            STEREO_PHASE => "Stereo-Phase",
            HOCHPASS_HZ => "Hochpass",
            FEEDBACK => "Feedback / Wärme",
            MIX => "Mix",
            AUSGANG_DB => "Ausgang",
            _ => return None,
        })
    }
}

impl ChorusEinstellung {
    pub fn wert(&self, id: u32) -> Option<f64> {
        use chorus_param::*;
        Some(match id {
            MODUS => self.modus as u8 as f64,
            CHARAKTER => self.charakter as u8 as f64,
            SYNC => usize::from(self.sync) as f64,
            RATE_HZ => self.rate_hz,
            RATE_NOTE => self.rate_note as u8 as f64,
            TIEFE => self.tiefe,
            VERZOEGERUNG_MS => self.verzoegerung_ms,
            STEREO_PHASE => self.stereo_phase_grad,
            HOCHPASS_HZ => self.hochpass_hz,
            FEEDBACK => self.feedback,
            MIX => self.mix,
            AUSGANG_DB => self.ausgang_db,
            _ => return None,
        })
    }

    pub fn setzen(&mut self, id: u32, w: f64) {
        use chorus_param::*;
        match id {
            MODUS => self.modus = ChorusModus::aus_index(w.round() as usize),
            CHARAKTER => self.charakter = ChorusCharakter::aus_index(w.round() as usize),
            SYNC => self.sync = w >= 0.5,
            RATE_HZ => self.rate_hz = w,
            RATE_NOTE => self.rate_note = ModNote::aus_index(w.round() as usize),
            TIEFE => self.tiefe = w,
            VERZOEGERUNG_MS => self.verzoegerung_ms = w,
            STEREO_PHASE => self.stereo_phase_grad = w,
            HOCHPASS_HZ => self.hochpass_hz = w,
            FEEDBACK => self.feedback = w,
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
pub struct ChorusWerksPresetInfo {
    pub name: &'static str,
    pub gruppe: &'static str,
    pub kurz: &'static str,
}

pub const CHORUS_WERKS_GRUPPEN: [&str; 6] = [
    "Subtil & Studio",
    "Breite & Stereo",
    "Vintage & Analog",
    "Synth & Pads",
    "Gitarre & Keys",
    "Kreativ & Extrem",
];

pub const CHORUS_WERKS_PRESETS: [ChorusWerksPresetInfo; 24] = [
    // 1. Subtil & Studio (4)
    ChorusWerksPresetInfo { name: "Subtil · Studio Glanz", gruppe: "Subtil & Studio", kurz: "Studio Glanz" },
    ChorusWerksPresetInfo { name: "Subtil · Vocal Seide", gruppe: "Subtil & Studio", kurz: "Vocal Seide" },
    ChorusWerksPresetInfo { name: "Subtil · Bass-Sauber 180 Hz", gruppe: "Subtil & Studio", kurz: "Bass-Sauber 180 Hz" },
    ChorusWerksPresetInfo { name: "Subtil · Mix-Politur", gruppe: "Subtil & Studio", kurz: "Mix-Politur" },
    // 2. Breite & Stereo (4)
    ChorusWerksPresetInfo { name: "Breite · Dimension D I", gruppe: "Breite & Stereo", kurz: "Dimension D I" },
    ChorusWerksPresetInfo { name: "Breite · Dimension D III", gruppe: "Breite & Stereo", kurz: "Dimension D III" },
    ChorusWerksPresetInfo { name: "Breite · Mono-Fester Raum", gruppe: "Breite & Stereo", kurz: "Mono-Fester Raum" },
    ChorusWerksPresetInfo { name: "Breite · Breitwand 180°", gruppe: "Breite & Stereo", kurz: "Breitwand 180°" },
    // 3. Vintage & Analog (4)
    ChorusWerksPresetInfo { name: "Vintage · Juno-60 Modus I", gruppe: "Vintage & Analog", kurz: "Juno-60 Modus I" },
    ChorusWerksPresetInfo { name: "Vintage · Juno-60 Modus II", gruppe: "Vintage & Analog", kurz: "Juno-60 Modus II" },
    ChorusWerksPresetInfo { name: "Vintage · Band-Verdoppler", gruppe: "Vintage & Analog", kurz: "Band-Verdoppler" },
    ChorusWerksPresetInfo { name: "Vintage · Warme Eimerkette", gruppe: "Vintage & Analog", kurz: "Warme Eimerkette" },
    // 4. Synth & Pads (4)
    ChorusWerksPresetInfo { name: "Synth · Solina Streicher", gruppe: "Synth & Pads", kurz: "Solina Streicher" },
    ChorusWerksPresetInfo { name: "Synth · 80s Polysynth", gruppe: "Synth & Pads", kurz: "80s Polysynth" },
    ChorusWerksPresetInfo { name: "Synth · Schwebender Teppich", gruppe: "Synth & Pads", kurz: "Schwebender Teppich" },
    ChorusWerksPresetInfo { name: "Synth · Tempo-Sync 2 Takte", gruppe: "Synth & Pads", kurz: "Tempo-Sync 2 Takte" },
    // 5. Gitarre & Keys (4)
    ChorusWerksPresetInfo { name: "Gitarre · Jazz Clean 120", gruppe: "Gitarre & Keys", kurz: "Jazz Clean 120" },
    ChorusWerksPresetInfo { name: "Gitarre · 80s Arpeggio", gruppe: "Gitarre & Keys", kurz: "80s Arpeggio" },
    ChorusWerksPresetInfo { name: "Keys · Rhodes Wolke", gruppe: "Gitarre & Keys", kurz: "Rhodes Wolke" },
    ChorusWerksPresetInfo { name: "Keys · Tape Wurli", gruppe: "Gitarre & Keys", kurz: "Tape Wurli" },
    // 6. Kreativ & Extrem (4)
    ChorusWerksPresetInfo { name: "Kreativ · Tiefer Ozean", gruppe: "Kreativ & Extrem", kurz: "Tiefer Ozean" },
    ChorusWerksPresetInfo { name: "Kreativ · Metallischer Chor", gruppe: "Kreativ & Extrem", kurz: "Metallischer Chor" },
    ChorusWerksPresetInfo { name: "Kreativ · Vibrato-Taumel", gruppe: "Kreativ & Extrem", kurz: "Vibrato-Taumel" },
    ChorusWerksPresetInfo { name: "Kreativ · 1/8-Takt-Puls", gruppe: "Kreativ & Extrem", kurz: "1/8-Takt-Puls" },
];

/// Baut eines der 24 Werks-Presets nach seinem Namen.
pub fn chorus_werks_preset(name: &str) -> Option<ChorusEinstellung> {
    use ChorusCharakter::*;
    use ChorusModus::*;
    use ModNote::*;

    let mut e = ChorusEinstellung { preset_name: name.to_string(), ..Default::default() };
    match name {
        // 1. Subtil & Studio
        "Subtil · Studio Glanz" => {
            e.modus = Klassisch; e.charakter = Sauber; e.rate_hz = 0.55; e.tiefe = 0.35;
            e.verzoegerung_ms = 9.5; e.stereo_phase_grad = 90.0; e.hochpass_hz = 110.0; e.feedback = 0.10; e.mix = 0.32;
        }
        "Subtil · Vocal Seide" => {
            e.modus = Dimension; e.charakter = Tape; e.rate_hz = 0.42; e.tiefe = 0.32;
            e.verzoegerung_ms = 12.0; e.stereo_phase_grad = 120.0; e.hochpass_hz = 220.0; e.feedback = 0.08; e.mix = 0.28;
        }
        "Subtil · Bass-Sauber 180 Hz" => {
            e.modus = Klassisch; e.charakter = AnalogBbd; e.rate_hz = 0.72; e.tiefe = 0.46;
            e.verzoegerung_ms = 10.5; e.stereo_phase_grad = 100.0; e.hochpass_hz = 180.0; e.feedback = 0.14; e.mix = 0.38;
        }
        "Subtil · Mix-Politur" => {
            e.modus = Dimension; e.charakter = Sauber; e.rate_hz = 0.35; e.tiefe = 0.25;
            e.verzoegerung_ms = 8.0; e.stereo_phase_grad = 90.0; e.hochpass_hz = 140.0; e.feedback = 0.05; e.mix = 0.22;
        }

        // 2. Breite & Stereo
        "Breite · Dimension D I" => {
            e.modus = Dimension; e.charakter = AnalogBbd; e.rate_hz = 0.48; e.tiefe = 0.42;
            e.verzoegerung_ms = 8.5; e.stereo_phase_grad = 180.0; e.hochpass_hz = 95.0; e.feedback = 0.08; e.mix = 0.48;
        }
        "Breite · Dimension D III" => {
            e.modus = Dimension; e.charakter = AnalogBbd; e.rate_hz = 0.65; e.tiefe = 0.74;
            e.verzoegerung_ms = 12.5; e.stereo_phase_grad = 180.0; e.hochpass_hz = 110.0; e.feedback = 0.16; e.mix = 0.56;
        }
        "Breite · Mono-Fester Raum" => {
            e.modus = Dimension; e.charakter = Sauber; e.rate_hz = 0.52; e.tiefe = 0.58;
            e.verzoegerung_ms = 14.0; e.stereo_phase_grad = 160.0; e.hochpass_hz = 120.0; e.feedback = 0.10; e.mix = 0.50;
        }
        "Breite · Breitwand 180°" => {
            e.modus = Klassisch; e.charakter = Sauber; e.rate_hz = 0.38; e.tiefe = 0.72;
            e.verzoegerung_ms = 18.0; e.stereo_phase_grad = 180.0; e.hochpass_hz = 85.0; e.feedback = 0.18; e.mix = 0.55;
        }

        // 3. Vintage & Analog
        "Vintage · Juno-60 Modus I" => {
            e.modus = JunoBbd; e.charakter = AnalogBbd; e.rate_hz = 0.51; e.tiefe = 0.52;
            e.verzoegerung_ms = 7.5; e.stereo_phase_grad = 180.0; e.hochpass_hz = 75.0; e.feedback = 0.12; e.mix = 0.50;
        }
        "Vintage · Juno-60 Modus II" => {
            e.modus = JunoBbd; e.charakter = AnalogBbd; e.rate_hz = 0.86; e.tiefe = 0.76;
            e.verzoegerung_ms = 8.8; e.stereo_phase_grad = 180.0; e.hochpass_hz = 85.0; e.feedback = 0.18; e.mix = 0.55;
        }
        "Vintage · Band-Verdoppler" => {
            e.modus = Klassisch; e.charakter = Tape; e.rate_hz = 0.44; e.tiefe = 0.45;
            e.verzoegerung_ms = 21.0; e.stereo_phase_grad = 110.0; e.hochpass_hz = 100.0; e.feedback = 0.14; e.mix = 0.44;
        }
        "Vintage · Warme Eimerkette" => {
            e.modus = JunoBbd; e.charakter = AnalogBbd; e.rate_hz = 0.32; e.tiefe = 0.64;
            e.verzoegerung_ms = 14.5; e.stereo_phase_grad = 140.0; e.hochpass_hz = 65.0; e.feedback = 0.28; e.mix = 0.52;
        }

        // 4. Synth & Pads
        "Synth · Solina Streicher" => {
            e.modus = Ensemble; e.charakter = AnalogBbd; e.rate_hz = 0.62; e.tiefe = 0.72;
            e.verzoegerung_ms = 11.5; e.stereo_phase_grad = 120.0; e.hochpass_hz = 95.0; e.feedback = 0.16; e.mix = 0.62;
        }
        "Synth · 80s Polysynth" => {
            e.modus = JunoBbd; e.charakter = AnalogBbd; e.rate_hz = 0.68; e.tiefe = 0.68;
            e.verzoegerung_ms = 9.2; e.stereo_phase_grad = 180.0; e.hochpass_hz = 105.0; e.feedback = 0.22; e.mix = 0.54;
        }
        "Synth · Schwebender Teppich" => {
            e.modus = Ensemble; e.charakter = Tape; e.rate_hz = 0.34; e.tiefe = 0.80;
            e.verzoegerung_ms = 16.0; e.stereo_phase_grad = 135.0; e.hochpass_hz = 120.0; e.feedback = 0.30; e.mix = 0.65;
        }
        "Synth · Tempo-Sync 2 Takte" => {
            e.modus = Ensemble; e.charakter = Sauber; e.sync = true; e.rate_note = Takte2; e.tiefe = 0.66;
            e.verzoegerung_ms = 13.0; e.stereo_phase_grad = 120.0; e.hochpass_hz = 100.0; e.feedback = 0.24; e.mix = 0.52;
        }

        // 5. Gitarre & Keys
        "Gitarre · Jazz Clean 120" => {
            e.modus = Klassisch; e.charakter = AnalogBbd; e.rate_hz = 0.82; e.tiefe = 0.58;
            e.verzoegerung_ms = 8.0; e.stereo_phase_grad = 180.0; e.hochpass_hz = 120.0; e.feedback = 0.12; e.mix = 0.50;
        }
        "Gitarre · 80s Arpeggio" => {
            e.modus = Dimension; e.charakter = Sauber; e.rate_hz = 1.15; e.tiefe = 0.65;
            e.verzoegerung_ms = 11.0; e.stereo_phase_grad = 150.0; e.hochpass_hz = 150.0; e.feedback = 0.22; e.mix = 0.48;
        }
        "Keys · Rhodes Wolke" => {
            e.modus = Ensemble; e.charakter = Tape; e.rate_hz = 0.48; e.tiefe = 0.54;
            e.verzoegerung_ms = 12.5; e.stereo_phase_grad = 120.0; e.hochpass_hz = 110.0; e.feedback = 0.18; e.mix = 0.46;
        }
        "Keys · Tape Wurli" => {
            e.modus = JunoBbd; e.charakter = Tape; e.rate_hz = 0.78; e.tiefe = 0.50;
            e.verzoegerung_ms = 10.0; e.stereo_phase_grad = 130.0; e.hochpass_hz = 130.0; e.feedback = 0.20; e.mix = 0.44;
        }

        // 6. Kreativ & Extrem
        "Kreativ · Tiefer Ozean" => {
            e.modus = Ensemble; e.charakter = Tape; e.rate_hz = 0.22; e.tiefe = 0.96;
            e.verzoegerung_ms = 24.0; e.stereo_phase_grad = 165.0; e.hochpass_hz = 75.0; e.feedback = 0.48; e.mix = 0.72;
        }
        "Kreativ · Metallischer Chor" => {
            e.modus = Klassisch; e.charakter = Sauber; e.rate_hz = 1.85; e.tiefe = 0.78;
            e.verzoegerung_ms = 4.5; e.stereo_phase_grad = 120.0; e.hochpass_hz = 80.0; e.feedback = 0.74; e.mix = 0.60;
        }
        "Kreativ · Vibrato-Taumel" => {
            e.modus = JunoBbd; e.charakter = Tape; e.rate_hz = 4.20; e.tiefe = 0.82;
            e.verzoegerung_ms = 6.5; e.stereo_phase_grad = 45.0; e.hochpass_hz = 40.0; e.feedback = 0.08; e.mix = 0.95;
        }
        "Kreativ · 1/8-Takt-Puls" => {
            e.modus = Ensemble; e.charakter = AnalogBbd; e.sync = true; e.rate_note = Achtel; e.tiefe = 0.75;
            e.verzoegerung_ms = 14.0; e.stereo_phase_grad = 180.0; e.hochpass_hz = 120.0; e.feedback = 0.42; e.mix = 0.62;
        }
        _ => return None,
    }
    Some(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_24_chorus_presets_gueltig_und_decken_alle_modi_und_charaktere() {
        assert_eq!(CHORUS_WERKS_PRESETS.len(), 24);
        assert_eq!(CHORUS_WERKS_GRUPPEN.len(), 6);
        for info in CHORUS_WERKS_PRESETS {
            assert!(CHORUS_WERKS_GRUPPEN.contains(&info.gruppe));
            let p = chorus_werks_preset(info.name).unwrap_or_else(|| panic!("Preset fehlt: {}", info.name));
            assert_eq!(p.preset_name, info.name);
            for id in 0..chorus_param::ANZAHL {
                let w = p.wert(id).unwrap();
                let b = chorus_param::bereich(id).unwrap();
                assert!(w >= b.min - 1e-9 && w <= b.max + 1e-9, "{}: Param {id} = {w}", info.name);
            }
        }
        for m in ChorusModus::ALLE {
            assert!(CHORUS_WERKS_PRESETS.iter().any(|p| chorus_werks_preset(p.name).unwrap().modus == m));
        }
        for c in ChorusCharakter::ALLE {
            assert!(CHORUS_WERKS_PRESETS.iter().any(|p| chorus_werks_preset(p.name).unwrap().charakter == c));
        }
    }
}
