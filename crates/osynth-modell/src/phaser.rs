//! OSYNTH Phaser (`OSY-139`): Allpass-Stufen- & Endlos-Barberpole-Phaser auf `zeit_kern`-Basis.
//!
//! * Modi/Stufen: `2`, `4`, `6`, `8`, `12` Allpass-Stufen (exakt 1, 2, 3, 4 bzw. 6 Kerben) sowie
//!   `Barberpole ↑` und `Barberpole ↓` (kontinuierlicher Endlos-Sweep ohne Umkehrpunkt).
//! * 3 Klang-Charaktere: `Sauber`, `Analog-FET` (Phase-90-Geist), `Opto-Warm` (Univibe-Geist) —
//!   im Leerlauf exakt `0,0`.
//! * 24 musikalische Werks-Presets in 6 Kategorien.
use crate::geraete::{ParamBereich, ParamEinheit};
use crate::modulation::ModNote;
use serde::{Deserialize, Serialize};

/// `Plugin::plugin_id` von OSYNTH Phaser (`OSY-139`).
pub const PHASER_KENNUNG: &str = "osynth.phaser";
/// Anzeigename von OSYNTH Phaser.
pub const PHASER_NAME: &str = "Phaser";

fn ist_null(x: &f64) -> bool { *x == 0.0 }
fn ist_falsch(b: &bool) -> bool { !*b }
fn ist_standard<T: Default + PartialEq>(x: &T) -> bool { *x == T::default() }

/// Stufenanzahl bzw. Barberpole-Endlos-Modus von OSYNTH Phaser.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaserModus {
    /// 2 Allpass-Stufen → 1 Kerbe (sehr weich & subtil)
    Stufen2,
    /// 4 Allpass-Stufen → 2 Kerben (klassischer Phase 90 / Small Stone)
    #[default]
    Stufen4,
    /// 6 Allpass-Stufen → 3 Kerben (dichter Studio-Phaser)
    Stufen6,
    /// 8 Allpass-Stufen → 4 Kerben (tiefe Synth-Kämme)
    Stufen8,
    /// 12 Allpass-Stufen → 6 Kerben (üppiger Mutron-/Bi-Phase-Klang)
    Stufen12,
    /// Endlos-Barberpole-Sweep aufwärts ohne Umkehrpunkt
    BarberpoleAuf,
    /// Endlos-Barberpole-Sweep abwärts ohne Umkehrpunkt
    BarberpoleAb,
}

impl PhaserModus {
    pub const ALLE: [PhaserModus; 7] = [
        PhaserModus::Stufen2,
        PhaserModus::Stufen4,
        PhaserModus::Stufen6,
        PhaserModus::Stufen8,
        PhaserModus::Stufen12,
        PhaserModus::BarberpoleAuf,
        PhaserModus::BarberpoleAb,
    ];
    pub const NAMEN: [&'static str; 7] = [
        "2 Stufen",
        "4 Stufen",
        "6 Stufen",
        "8 Stufen",
        "12 Stufen",
        "Barberpole ↑",
        "Barberpole ↓",
    ];
    pub const KURZ: [&'static str; 7] = ["2", "4", "6", "8", "12", "BP ↑", "BP ↓"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(PhaserModus::Stufen4)
    }

    /// Anzahl der Allpass-Stufen 1. Ordnung (`None` bei Barberpole).
    pub const fn stufen(self) -> Option<usize> {
        match self {
            PhaserModus::Stufen2 => Some(2),
            PhaserModus::Stufen4 => Some(4),
            PhaserModus::Stufen6 => Some(6),
            PhaserModus::Stufen8 => Some(8),
            PhaserModus::Stufen12 => Some(12),
            PhaserModus::BarberpoleAuf | PhaserModus::BarberpoleAb => None,
        }
    }

    pub const fn ist_barberpole(self) -> bool {
        matches!(self, PhaserModus::BarberpoleAuf | PhaserModus::BarberpoleAb)
    }
}

/// Klang-Charakter von OSYNTH Phaser.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaserCharakter {
    /// Glasklar, volle Bandbreite, null Sättigung
    #[default]
    Sauber,
    /// Asymmetrische JFET-Sättigung & griffige Präsenz (Phase-90-Geist)
    AnalogFet,
    /// Warme Photozellen-Färbung mit weichen Höhen & organischem Opto-Pulsen (Univibe-Geist)
    OptoWarm,
}

impl PhaserCharakter {
    pub const ALLE: [PhaserCharakter; 3] = [
        PhaserCharakter::Sauber,
        PhaserCharakter::AnalogFet,
        PhaserCharakter::OptoWarm,
    ];
    pub const NAMEN: [&'static str; 3] = ["Sauber", "Analog-FET", "Opto-Warm"];
    pub const KURZ: [&'static str; 3] = ["Sauber", "FET", "Opto"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(PhaserCharakter::Sauber)
    }
}

fn charakter_std() -> PhaserCharakter { PhaserCharakter::AnalogFet }
fn ist_charakter_std(c: &PhaserCharakter) -> bool { *c == PhaserCharakter::AnalogFet }
fn freq_std() -> f64 { 900.0 }
fn ist_freq_std(x: &f64) -> bool { *x == 900.0 }
fn spreizung_std() -> f64 { 0.45 }
fn ist_spreizung_std(x: &f64) -> bool { *x == 0.45 }
fn rate_hz_std() -> f64 { 0.45 }
fn ist_rate_hz_std(x: &f64) -> bool { *x == 0.45 }
fn rate_note_std() -> ModNote { ModNote::Takte2 }
fn ist_rate_note_std(n: &ModNote) -> bool { *n == ModNote::Takte2 }
fn tiefe_std() -> f64 { 0.68 }
fn ist_tiefe_std(x: &f64) -> bool { *x == 0.68 }
fn fb_std() -> f64 { 0.45 }
fn ist_fb_std(x: &f64) -> bool { *x == 0.45 }
fn stereo_phase_std() -> f64 { 90.0 }
fn ist_stereo_phase_std(x: &f64) -> bool { *x == 90.0 }
fn mix_std() -> f64 { 0.50 }
fn ist_mix_std(x: &f64) -> bool { *x == 0.50 }

const PRESET_STD: &str = "Vintage · Phase 90 Klassik";
fn preset_std() -> String { PRESET_STD.to_string() }
fn ist_preset_std(s: &String) -> bool { s == PRESET_STD }

/// Einstellungen von OSYNTH Phaser (`OSY-139`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhaserEinstellung {
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub modus: PhaserModus,
    #[serde(default = "charakter_std", skip_serializing_if = "ist_charakter_std")]
    pub charakter: PhaserCharakter,
    /// Mittenfrequenz des Sweeps (`80…6000 Hz`)
    #[serde(default = "freq_std", skip_serializing_if = "ist_freq_std")]
    pub frequenz_hz: f64,
    /// Spreizung (Spread) der Stufen bzw. Kerbenschärfe im Barberpole-Modus (`0,0..=1,0`)
    #[serde(default = "spreizung_std", skip_serializing_if = "ist_spreizung_std")]
    pub spreizung: f64,
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub sync: bool,
    /// Freie LFO-Rate (`0,03…10,0 Hz`)
    #[serde(default = "rate_hz_std", skip_serializing_if = "ist_rate_hz_std")]
    pub rate_hz: f64,
    /// Tempo-Sync-Notenwert
    #[serde(default = "rate_note_std", skip_serializing_if = "ist_rate_note_std")]
    pub rate_note: ModNote,
    /// Modulationstiefe (`0,0..=1,0`)
    #[serde(default = "tiefe_std", skip_serializing_if = "ist_tiefe_std")]
    pub tiefe: f64,
    /// Bipolares Feedback (`−0,95…+0,95`, stabil begrenzt)
    #[serde(default = "fb_std", skip_serializing_if = "ist_fb_std")]
    pub feedback: f64,
    /// Stereo-Phasenversatz zwischen L und R (`0…180°`)
    #[serde(default = "stereo_phase_std", skip_serializing_if = "ist_stereo_phase_std")]
    pub stereo_phase_grad: f64,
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

impl Default for PhaserEinstellung {
    fn default() -> Self {
        PhaserEinstellung {
            modus: PhaserModus::Stufen4,
            charakter: PhaserCharakter::AnalogFet,
            frequenz_hz: freq_std(),
            spreizung: spreizung_std(),
            sync: false,
            rate_hz: rate_hz_std(),
            rate_note: rate_note_std(),
            tiefe: tiefe_std(),
            feedback: fb_std(),
            stereo_phase_grad: stereo_phase_std(),
            mix: mix_std(),
            ausgang_db: 0.0,
            preset_name: preset_std(),
        }
    }
}

/// Parameter-IDs von OSYNTH Phaser (fester Vertrag für Automation & Makros).
pub mod phaser_param {
    use super::*;

    pub const MODUS: u32 = 0;
    pub const CHARAKTER: u32 = 1;
    pub const FREQUENZ_HZ: u32 = 2;
    pub const SPREIZUNG: u32 = 3;
    pub const SYNC: u32 = 4;
    pub const RATE_HZ: u32 = 5;
    pub const RATE_NOTE: u32 = 6;
    pub const TIEFE: u32 = 7;
    pub const FEEDBACK: u32 = 8;
    pub const STEREO_PHASE: u32 = 9;
    pub const MIX: u32 = 10;
    pub const AUSGANG_DB: u32 = 11;
    pub const ANZAHL: u32 = 12;

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        Some(match id {
            MODUS => ParamBereich::auswahl(&PhaserModus::NAMEN, 1),
            CHARAKTER => ParamBereich::auswahl(&PhaserCharakter::NAMEN, 1),
            FREQUENZ_HZ => ParamBereich::log(80.0, 6000.0, 900.0, Hz),
            SPREIZUNG => ParamBereich::linear(0.0, 1.0, 0.45, Prozent),
            SYNC => ParamBereich::schalter(false),
            RATE_HZ => ParamBereich::log(0.03, 10.0, 0.45, Hz),
            RATE_NOTE => ParamBereich::auswahl(&ModNote::NAMEN, 11),
            TIEFE => ParamBereich::linear(0.0, 1.0, 0.68, Prozent),
            FEEDBACK => ParamBereich::linear(-0.95, 0.95, 0.45, Prozent),
            STEREO_PHASE => ParamBereich::linear(0.0, 180.0, 90.0, Grad),
            MIX => ParamBereich::linear(0.0, 1.0, 0.50, Prozent),
            AUSGANG_DB => ParamBereich::linear(-18.0, 12.0, 0.0, Db),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            MODUS => "Stufen / Modus",
            CHARAKTER => "Charakter",
            FREQUENZ_HZ => "Frequenz",
            SPREIZUNG => "Spreizung",
            SYNC => "Tempo-Sync",
            RATE_HZ => "Rate",
            RATE_NOTE => "Notenwert",
            TIEFE => "Tiefe",
            FEEDBACK => "Feedback",
            STEREO_PHASE => "Stereo-Phase",
            MIX => "Mix",
            AUSGANG_DB => "Ausgang",
            _ => return None,
        })
    }
}

impl PhaserEinstellung {
    pub fn wert(&self, id: u32) -> Option<f64> {
        use phaser_param::*;
        Some(match id {
            MODUS => self.modus as u8 as f64,
            CHARAKTER => self.charakter as u8 as f64,
            FREQUENZ_HZ => self.frequenz_hz,
            SPREIZUNG => self.spreizung,
            SYNC => usize::from(self.sync) as f64,
            RATE_HZ => self.rate_hz,
            RATE_NOTE => self.rate_note as u8 as f64,
            TIEFE => self.tiefe,
            FEEDBACK => self.feedback,
            STEREO_PHASE => self.stereo_phase_grad,
            MIX => self.mix,
            AUSGANG_DB => self.ausgang_db,
            _ => return None,
        })
    }

    pub fn setzen(&mut self, id: u32, w: f64) {
        use phaser_param::*;
        match id {
            MODUS => self.modus = PhaserModus::aus_index(w.round() as usize),
            CHARAKTER => self.charakter = PhaserCharakter::aus_index(w.round() as usize),
            FREQUENZ_HZ => self.frequenz_hz = w,
            SPREIZUNG => self.spreizung = w,
            SYNC => self.sync = w >= 0.5,
            RATE_HZ => self.rate_hz = w,
            RATE_NOTE => self.rate_note = ModNote::aus_index(w.round() as usize),
            TIEFE => self.tiefe = w,
            FEEDBACK => self.feedback = w,
            STEREO_PHASE => self.stereo_phase_grad = w,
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
pub struct PhaserWerksPresetInfo {
    pub name: &'static str,
    pub gruppe: &'static str,
    pub kurz: &'static str,
}

pub const PHASER_WERKS_GRUPPEN: [&str; 6] = [
    "Subtil & Studio",
    "Vintage & Analog",
    "Barberpole & Endlos",
    "Synth & Pads",
    "Gitarre & Keys",
    "Kreativ & Extrem",
];

pub const PHASER_WERKS_PRESETS: [PhaserWerksPresetInfo; 24] = [
    // 1. Subtil & Studio (4)
    PhaserWerksPresetInfo { name: "Subtil · 2-Stufen-Brise", gruppe: "Subtil & Studio", kurz: "2-Stufen-Brise" },
    PhaserWerksPresetInfo { name: "Subtil · Sanfte Bewegung", gruppe: "Subtil & Studio", kurz: "Sanfte Bewegung" },
    PhaserWerksPresetInfo { name: "Subtil · Vocal Luft-Schimmer", gruppe: "Subtil & Studio", kurz: "Vocal Luft-Schimmer" },
    PhaserWerksPresetInfo { name: "Subtil · Clean 4-Stage", gruppe: "Subtil & Studio", kurz: "Clean 4-Stage" },
    // 2. Vintage & Analog (4)
    PhaserWerksPresetInfo { name: "Vintage · Phase 90 Klassik", gruppe: "Vintage & Analog", kurz: "Phase 90 Klassik" },
    PhaserWerksPresetInfo { name: "Vintage · Small Stone Warm", gruppe: "Vintage & Analog", kurz: "Small Stone Warm" },
    PhaserWerksPresetInfo { name: "Vintage · Univibe Opto-Puls", gruppe: "Vintage & Analog", kurz: "Univibe Opto-Puls" },
    PhaserWerksPresetInfo { name: "Vintage · Bi-Phase 12-Stufen", gruppe: "Vintage & Analog", kurz: "Bi-Phase 12-Stufen" },
    // 3. Barberpole & Endlos (4)
    PhaserWerksPresetInfo { name: "Barberpole · Endlos Aufstieg ↑", gruppe: "Barberpole & Endlos", kurz: "Endlos Aufstieg ↑" },
    PhaserWerksPresetInfo { name: "Barberpole · Endlos Sog ↓", gruppe: "Barberpole & Endlos", kurz: "Endlos Sog ↓" },
    PhaserWerksPresetInfo { name: "Barberpole · 4-Takt-Spirale ↑", gruppe: "Barberpole & Endlos", kurz: "4-Takt-Spirale ↑" },
    PhaserWerksPresetInfo { name: "Barberpole · Opto-Hypnose ↓", gruppe: "Barberpole & Endlos", kurz: "Opto-Hypnose ↓" },
    // 4. Synth & Pads (4)
    PhaserWerksPresetInfo { name: "Synth · Jarre Streicher-Phase", gruppe: "Synth & Pads", kurz: "Jarre Streicher-Phase" },
    PhaserWerksPresetInfo { name: "Synth · 8-Stufen-Kosmisch", gruppe: "Synth & Pads", kurz: "8-Stufen-Kosmisch" },
    PhaserWerksPresetInfo { name: "Synth · Dichter 12-Stufen-Chor", gruppe: "Synth & Pads", kurz: "Dichter 12-Stufen-Chor" },
    PhaserWerksPresetInfo { name: "Synth · 2-Takt-Stereo-Welle", gruppe: "Synth & Pads", kurz: "2-Takt-Stereo-Welle" },
    // 5. Gitarre & Keys (4)
    PhaserWerksPresetInfo { name: "Gitarre · 70s Funk Rhythm", gruppe: "Gitarre & Keys", kurz: "70s Funk Rhythm" },
    PhaserWerksPresetInfo { name: "Gitarre · Psychedelisch Opto", gruppe: "Gitarre & Keys", kurz: "Psychedelisch Opto" },
    PhaserWerksPresetInfo { name: "Keys · Rhodes 6-Stufen-Samt", gruppe: "Gitarre & Keys", kurz: "Rhodes 6-Stufen-Samt" },
    PhaserWerksPresetInfo { name: "Keys · E-Piano 70s FET", gruppe: "Gitarre & Keys", kurz: "E-Piano 70s FET" },
    // 6. Kreativ & Extrem (4)
    PhaserWerksPresetInfo { name: "Kreativ · Resonanz-Laser 12", gruppe: "Kreativ & Extrem", kurz: "Resonanz-Laser 12" },
    PhaserWerksPresetInfo { name: "Kreativ · Negativ-Hohlraum", gruppe: "Kreativ & Extrem", kurz: "Negativ-Hohlraum" },
    PhaserWerksPresetInfo { name: "Kreativ · Schneller 1/8-Wirbel", gruppe: "Kreativ & Extrem", kurz: "Schneller 1/8-Wirbel" },
    PhaserWerksPresetInfo { name: "Kreativ · Sci-Fi Endlos-Rausch ↑", gruppe: "Kreativ & Extrem", kurz: "Sci-Fi Endlos-Rausch ↑" },
];

/// Baut eines der 24 Werks-Presets nach seinem Namen.
pub fn phaser_werks_preset(name: &str) -> Option<PhaserEinstellung> {
    use ModNote::*;
    use PhaserCharakter::*;
    use PhaserModus::*;

    let mut e = PhaserEinstellung { preset_name: name.to_string(), ..Default::default() };
    match name {
        // 1. Subtil & Studio
        "Subtil · 2-Stufen-Brise" => {
            e.modus = Stufen2; e.charakter = Sauber; e.frequenz_hz = 1200.0; e.spreizung = 0.30;
            e.rate_hz = 0.30; e.tiefe = 0.45; e.feedback = 0.20; e.stereo_phase_grad = 90.0; e.mix = 0.35;
        }
        "Subtil · Sanfte Bewegung" => {
            e.modus = Stufen4; e.charakter = OptoWarm; e.frequenz_hz = 850.0; e.spreizung = 0.40;
            e.rate_hz = 0.24; e.tiefe = 0.50; e.feedback = 0.25; e.stereo_phase_grad = 120.0; e.mix = 0.36;
        }
        "Subtil · Vocal Luft-Schimmer" => {
            e.modus = Stufen4; e.charakter = Sauber; e.frequenz_hz = 2200.0; e.spreizung = 0.55;
            e.rate_hz = 0.38; e.tiefe = 0.42; e.feedback = 0.18; e.stereo_phase_grad = 140.0; e.mix = 0.28;
        }
        "Subtil · Clean 4-Stage" => {
            e.modus = Stufen4; e.charakter = Sauber; e.frequenz_hz = 950.0; e.spreizung = 0.35;
            e.rate_hz = 0.42; e.tiefe = 0.62; e.feedback = 0.35; e.stereo_phase_grad = 90.0; e.mix = 0.45;
        }

        // 2. Vintage & Analog
        "Vintage · Phase 90 Klassik" => {
            e.modus = Stufen4; e.charakter = AnalogFet; e.frequenz_hz = 900.0; e.spreizung = 0.45;
            e.rate_hz = 0.45; e.tiefe = 0.68; e.feedback = 0.45; e.stereo_phase_grad = 90.0; e.mix = 0.50;
        }
        "Vintage · Small Stone Warm" => {
            e.modus = Stufen4; e.charakter = OptoWarm; e.frequenz_hz = 720.0; e.spreizung = 0.25;
            e.rate_hz = 0.32; e.tiefe = 0.82; e.feedback = 0.72; e.stereo_phase_grad = 60.0; e.mix = 0.52;
        }
        "Vintage · Univibe Opto-Puls" => {
            e.modus = Stufen4; e.charakter = OptoWarm; e.frequenz_hz = 620.0; e.spreizung = 0.78;
            e.rate_hz = 1.65; e.tiefe = 0.78; e.feedback = 0.38; e.stereo_phase_grad = 75.0; e.mix = 0.55;
        }
        "Vintage · Bi-Phase 12-Stufen" => {
            e.modus = Stufen12; e.charakter = OptoWarm; e.frequenz_hz = 1100.0; e.spreizung = 0.60;
            e.rate_hz = 0.26; e.tiefe = 0.80; e.feedback = 0.68; e.stereo_phase_grad = 140.0; e.mix = 0.52;
        }

        // 3. Barberpole & Endlos
        "Barberpole · Endlos Aufstieg ↑" => {
            e.modus = BarberpoleAuf; e.charakter = Sauber; e.frequenz_hz = 950.0; e.spreizung = 0.55;
            e.rate_hz = 0.28; e.tiefe = 0.90; e.feedback = 0.55; e.stereo_phase_grad = 90.0; e.mix = 0.52;
        }
        "Barberpole · Endlos Sog ↓" => {
            e.modus = BarberpoleAb; e.charakter = AnalogFet; e.frequenz_hz = 850.0; e.spreizung = 0.60;
            e.rate_hz = 0.24; e.tiefe = 0.92; e.feedback = 0.58; e.stereo_phase_grad = 120.0; e.mix = 0.52;
        }
        "Barberpole · 4-Takt-Spirale ↑" => {
            e.modus = BarberpoleAuf; e.charakter = AnalogFet; e.frequenz_hz = 1100.0; e.spreizung = 0.50;
            e.sync = true; e.rate_note = Takte4; e.tiefe = 0.88; e.feedback = 0.62; e.stereo_phase_grad = 180.0; e.mix = 0.55;
        }
        "Barberpole · Opto-Hypnose ↓" => {
            e.modus = BarberpoleAb; e.charakter = OptoWarm; e.frequenz_hz = 760.0; e.spreizung = 0.45;
            e.rate_hz = 0.16; e.tiefe = 0.85; e.feedback = 0.48; e.stereo_phase_grad = 135.0; e.mix = 0.50;
        }

        // 4. Synth & Pads
        "Synth · Jarre Streicher-Phase" => {
            e.modus = Stufen6; e.charakter = OptoWarm; e.frequenz_hz = 820.0; e.spreizung = 0.32;
            e.rate_hz = 0.20; e.tiefe = 0.84; e.feedback = 0.74; e.stereo_phase_grad = 110.0; e.mix = 0.55;
        }
        "Synth · 8-Stufen-Kosmisch" => {
            e.modus = Stufen8; e.charakter = Sauber; e.frequenz_hz = 1050.0; e.spreizung = 0.52;
            e.rate_hz = 0.18; e.tiefe = 0.86; e.feedback = 0.68; e.stereo_phase_grad = 150.0; e.mix = 0.52;
        }
        "Synth · Dichter 12-Stufen-Chor" => {
            e.modus = Stufen12; e.charakter = AnalogFet; e.frequenz_hz = 1250.0; e.spreizung = 0.68;
            e.rate_hz = 0.34; e.tiefe = 0.76; e.feedback = 0.62; e.stereo_phase_grad = 180.0; e.mix = 0.54;
        }
        "Synth · 2-Takt-Stereo-Welle" => {
            e.modus = Stufen8; e.charakter = OptoWarm; e.frequenz_hz = 980.0; e.spreizung = 0.48;
            e.sync = true; e.rate_note = Takte2; e.tiefe = 0.78; e.feedback = 0.55; e.stereo_phase_grad = 180.0; e.mix = 0.50;
        }

        // 5. Gitarre & Keys
        "Gitarre · 70s Funk Rhythm" => {
            e.modus = Stufen4; e.charakter = AnalogFet; e.frequenz_hz = 1150.0; e.spreizung = 0.42;
            e.sync = true; e.rate_note = Halbe; e.tiefe = 0.72; e.feedback = 0.52; e.stereo_phase_grad = 60.0; e.mix = 0.48;
        }
        "Gitarre · Psychedelisch Opto" => {
            e.modus = Stufen6; e.charakter = OptoWarm; e.frequenz_hz = 740.0; e.spreizung = 0.65;
            e.rate_hz = 0.88; e.tiefe = 0.82; e.feedback = 0.64; e.stereo_phase_grad = 95.0; e.mix = 0.55;
        }
        "Keys · Rhodes 6-Stufen-Samt" => {
            e.modus = Stufen6; e.charakter = OptoWarm; e.frequenz_hz = 920.0; e.spreizung = 0.46;
            e.rate_hz = 0.36; e.tiefe = 0.66; e.feedback = 0.44; e.stereo_phase_grad = 130.0; e.mix = 0.48;
        }
        "Keys · E-Piano 70s FET" => {
            e.modus = Stufen4; e.charakter = AnalogFet; e.frequenz_hz = 840.0; e.spreizung = 0.38;
            e.rate_hz = 0.52; e.tiefe = 0.64; e.feedback = 0.48; e.stereo_phase_grad = 100.0; e.mix = 0.46;
        }

        // 6. Kreativ & Extrem
        "Kreativ · Resonanz-Laser 12" => {
            e.modus = Stufen12; e.charakter = AnalogFet; e.frequenz_hz = 1350.0; e.spreizung = 0.35;
            e.rate_hz = 0.65; e.tiefe = 0.92; e.feedback = 0.90; e.stereo_phase_grad = 90.0; e.mix = 0.58;
        }
        "Kreativ · Negativ-Hohlraum" => {
            e.modus = Stufen8; e.charakter = Sauber; e.frequenz_hz = 1000.0; e.spreizung = 0.50;
            e.rate_hz = 0.40; e.tiefe = 0.85; e.feedback = -0.88; e.stereo_phase_grad = 120.0; e.mix = 0.55;
        }
        "Kreativ · Schneller 1/8-Wirbel" => {
            e.modus = Stufen6; e.charakter = AnalogFet; e.frequenz_hz = 1400.0; e.spreizung = 0.55;
            e.sync = true; e.rate_note = Achtel; e.tiefe = 0.80; e.feedback = 0.72; e.stereo_phase_grad = 180.0; e.mix = 0.55;
        }
        "Kreativ · Sci-Fi Endlos-Rausch ↑" => {
            e.modus = BarberpoleAuf; e.charakter = AnalogFet; e.frequenz_hz = 1500.0; e.spreizung = 0.78;
            e.rate_hz = 0.95; e.tiefe = 1.0; e.feedback = 0.84; e.stereo_phase_grad = 180.0; e.mix = 0.60;
        }
        _ => return None,
    }
    Some(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_24_phaser_presets_gueltig_und_decken_alle_modi_und_charaktere() {
        assert_eq!(PHASER_WERKS_PRESETS.len(), 24);
        assert_eq!(PHASER_WERKS_GRUPPEN.len(), 6);
        for info in PHASER_WERKS_PRESETS {
            assert!(PHASER_WERKS_GRUPPEN.contains(&info.gruppe));
            let p = phaser_werks_preset(info.name).unwrap_or_else(|| panic!("Preset fehlt: {}", info.name));
            assert_eq!(p.preset_name, info.name);
            for id in 0..phaser_param::ANZAHL {
                let w = p.wert(id).unwrap();
                let b = phaser_param::bereich(id).unwrap();
                assert!(w >= b.min - 1e-9 && w <= b.max + 1e-9, "{}: Param {id} = {w}", info.name);
            }
        }
        for m in PhaserModus::ALLE {
            assert!(PHASER_WERKS_PRESETS.iter().any(|p| phaser_werks_preset(p.name).unwrap().modus == m));
        }
        for c in PhaserCharakter::ALLE {
            assert!(PHASER_WERKS_PRESETS.iter().any(|p| phaser_werks_preset(p.name).unwrap().charakter == c));
        }
    }
}
