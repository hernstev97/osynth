//! OSYNTH Echo (OSY-125): Flaggschiff-Delay inspiriert von Waves H-Delay, Soundtoys EchoBoy,
//! D16 Repeater & Sonic Charge Echobode.
//!
//! 5 echte Klang-Charaktere im Feedback-Pfad (Digital, Tape, Analog/BBD, Vintage Lo-Fi,
//! Hilbert Freq-Shift), 4 Stereo-Routing-Modi (Gelinkt, Dual, Ping-Pong, Mid-Side), Tempo-Sync
//! (`1/32` bis `2 Takte`, normal / punktiert / Triole) oder freie ms (`1…4000 ms`), Groove/Feel
//! & Shuffle, umschaltbares Zeitänderungs-Verhalten (Band-Repitch vs. Sanft-Crossfade),
//! Feedback bis 115 % (kontrollierte Selbstoszillation), Diffusion/Smear, Ducking, Freeze
//! und 30 musikalische Werks-Presets in 6 Kategorien.
use crate::geraete::{ParamBereich, ParamEinheit};
use serde::{Deserialize, Serialize};

/// `Plugin::plugin_id` von OSYNTH Echo (OSY-125).
pub const DELAY_KENNUNG: &str = "osynth.echo";
/// Anzeigename von OSYNTH Echo in Menüs, Geräte-Rack, Mixer und Fensterkopf.
pub const DELAY_NAME: &str = "Echo";

fn ist_null(x: &f64) -> bool { *x == 0.0 }
fn ist_wahr(b: &bool) -> bool { *b }
fn ist_falsch(b: &bool) -> bool { !*b }
fn wahr() -> bool { true }
fn ist_standard<T: Default + PartialEq>(x: &T) -> bool { *x == T::default() }

/// Klang-Charakter im Feedback-Pfad von OSYNTH Echo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DelayCharakter {
    /// Glasklar, 64-Bit volle Bandbreite, präzise Wiederholungen
    Digital,
    /// Asymmetrische Bandsättigung, Kopf-EQ, Wow & Flutter (EchoBoy / Space Echo)
    #[default]
    Tape,
    /// Warmes BBD-Tiefpass-Roll-Off, weiche Compander-Dynamik, analoge Wärme
    Analog,
    /// Bandbegrenzung, sanfte 12-Bit-Körnigkeit, warmes Feedback (H-Delay Lo-Fi)
    VintageLoFi,
    /// Echter Hilbert-Einseitenband-Frequenzschieber im Feedback-Weg (Echobode)
    FreqShift,
}

impl DelayCharakter {
    pub const ALLE: [DelayCharakter; 5] = [
        DelayCharakter::Digital,
        DelayCharakter::Tape,
        DelayCharakter::Analog,
        DelayCharakter::VintageLoFi,
        DelayCharakter::FreqShift,
    ];
    pub const NAMEN: [&'static str; 5] = ["Digital", "Tape", "Analog (BBD)", "Vintage Lo-Fi", "Freq-Shift"];
    pub const KURZ: [&'static str; 5] = ["Digital", "Tape", "BBD", "Lo-Fi", "Shift"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(DelayCharakter::Tape)
    }
}

/// Stereo-Routing von OSYNTH Echo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DelayStereoModus {
    /// Links und Rechts teilen sich Zeit/Notenwert (+ optionaler Stereo-Spread)
    #[default]
    Gelinkt,
    /// Unabhängige Zeiten/Notenwerte für Links und Rechts
    Dual,
    /// Abwechselnde L-R-L-R-Wiederholungen (+ Shuffle-Timing)
    PingPong,
    /// Getrennte Verzögerung für Mitte (L-Regler) und Seite (R-Regler)
    MidSide,
}

impl DelayStereoModus {
    pub const ALLE: [DelayStereoModus; 4] = [
        DelayStereoModus::Gelinkt,
        DelayStereoModus::Dual,
        DelayStereoModus::PingPong,
        DelayStereoModus::MidSide,
    ];
    pub const NAMEN: [&'static str; 4] = ["Gelinkt", "Dual", "Ping-Pong", "Mid-Side"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(DelayStereoModus::Gelinkt)
    }
}

/// Verhalten bei Änderung der Verzögerungszeit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DelayZeitWechsel {
    /// Musikalisches Band-Pitch-Gliding (Tape / H-Delay)
    #[default]
    Band,
    /// Klickfreies Dual-Tap-Crossfade ohne Pitch-Wobble
    Sanft,
}

impl DelayZeitWechsel {
    pub const ALLE: [DelayZeitWechsel; 2] = [DelayZeitWechsel::Band, DelayZeitWechsel::Sanft];
    pub const NAMEN: [&'static str; 2] = ["Band", "Sanft"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(DelayZeitWechsel::Band)
    }
}

/// Tempo-Sync-Notenwerte von `1/32` bis `2 Takte` (normal, punktiert, Triole).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DelayNote {
    ZweiunddreissigstelTriole,
    Zweiunddreissigstel,
    ZweiunddreissigstelPunkt,
    SechzehntelTriole,
    Sechzehntel,
    SechzehntelPunkt,
    AchtelTriole,
    Achtel,
    #[default]
    AchtelPunkt,
    ViertelTriole,
    Viertel,
    ViertelPunkt,
    HalbeTriole,
    Halbe,
    HalbePunkt,
    Takt1,
    Takte2,
}

impl DelayNote {
    pub const ALLE: [DelayNote; 17] = [
        DelayNote::ZweiunddreissigstelTriole,
        DelayNote::Zweiunddreissigstel,
        DelayNote::ZweiunddreissigstelPunkt,
        DelayNote::SechzehntelTriole,
        DelayNote::Sechzehntel,
        DelayNote::SechzehntelPunkt,
        DelayNote::AchtelTriole,
        DelayNote::Achtel,
        DelayNote::AchtelPunkt,
        DelayNote::ViertelTriole,
        DelayNote::Viertel,
        DelayNote::ViertelPunkt,
        DelayNote::HalbeTriole,
        DelayNote::Halbe,
        DelayNote::HalbePunkt,
        DelayNote::Takt1,
        DelayNote::Takte2,
    ];
    pub const NAMEN: [&'static str; 17] = [
        "1/32 T", "1/32", "1/32.", "1/16 T", "1/16", "1/16.", "1/8 T", "1/8", "1/8.",
        "1/4 T", "1/4", "1/4.", "1/2 T", "1/2", "1/2.", "1 Takt", "2 Takte",
    ];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(DelayNote::AchtelPunkt)
    }

    /// Dauer in Viertelschlägen (Beats).
    pub const fn schlaege(self) -> f64 {
        match self {
            DelayNote::ZweiunddreissigstelTriole => 1.0 / 12.0,
            DelayNote::Zweiunddreissigstel => 0.125,
            DelayNote::ZweiunddreissigstelPunkt => 0.1875,
            DelayNote::SechzehntelTriole => 1.0 / 6.0,
            DelayNote::Sechzehntel => 0.25,
            DelayNote::SechzehntelPunkt => 0.375,
            DelayNote::AchtelTriole => 1.0 / 3.0,
            DelayNote::Achtel => 0.5,
            DelayNote::AchtelPunkt => 0.75,
            DelayNote::ViertelTriole => 2.0 / 3.0,
            DelayNote::Viertel => 1.0,
            DelayNote::ViertelPunkt => 1.5,
            DelayNote::HalbeTriole => 4.0 / 3.0,
            DelayNote::Halbe => 2.0,
            DelayNote::HalbePunkt => 3.0,
            DelayNote::Takt1 => 4.0,
            DelayNote::Takte2 => 8.0,
        }
    }

    /// Umgerechnete Verzögerung in Millisekunden bei `bpm` (begrenzt auf `1…4000 ms`).
    pub fn ms_bei_bpm(self, bpm: f64) -> f64 {
        let tempo = bpm.clamp(20.0, 300.0);
        (self.schlaege() * 60_000.0 / tempo).clamp(1.0, 4000.0)
    }
}

fn zeit_l_std() -> f64 { 375.0 }
fn ist_zeit_l_std(x: &f64) -> bool { *x == 375.0 }
fn zeit_r_std() -> f64 { 500.0 }
fn ist_zeit_r_std(x: &f64) -> bool { *x == 500.0 }
fn note_r_std() -> DelayNote { DelayNote::Viertel }
fn ist_note_r_std(n: &DelayNote) -> bool { *n == DelayNote::Viertel }
fn fb_std() -> f64 { 0.42 }
fn ist_fb_std(x: &f64) -> bool { *x == 0.42 }
fn mix_std() -> f64 { 0.30 }
fn ist_mix_std(x: &f64) -> bool { *x == 0.30 }
fn hp_std() -> f64 { 120.0 }
fn ist_hp_std(x: &f64) -> bool { *x == 120.0 }
fn lp_std() -> f64 { 8500.0 }
fn ist_lp_std(x: &f64) -> bool { *x == 8500.0 }
fn reso_std() -> f64 { 0.15 }
fn ist_reso_std(x: &f64) -> bool { *x == 0.15 }
fn mod_tiefe_std() -> f64 { 0.15 }
fn ist_mod_tiefe_std(x: &f64) -> bool { *x == 0.15 }
fn mod_rate_std() -> f64 { 0.85 }
fn ist_mod_rate_std(x: &f64) -> bool { *x == 0.85 }
fn freq_shift_std() -> f64 { 12.0 }
fn ist_freq_shift_std(x: &f64) -> bool { *x == 12.0 }

const PRESET_STD: &str = "Tape · Space Echo 201";
fn preset_std() -> String { PRESET_STD.to_string() }
fn ist_preset_std(s: &String) -> bool { s == PRESET_STD }

/// Einstellungen von OSYNTH Echo (OSY-125).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DelayEinstellung {
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub charakter: DelayCharakter,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub stereo_modus: DelayStereoModus,
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub sync: bool,
    /// Freie Verzögerungszeit Links / Mitte in ms (`1…4000 ms`)
    #[serde(default = "zeit_l_std", skip_serializing_if = "ist_zeit_l_std")]
    pub zeit_l_ms: f64,
    /// Freie Verzögerungszeit Rechts / Seite in ms (`1…4000 ms`)
    #[serde(default = "zeit_r_std", skip_serializing_if = "ist_zeit_r_std")]
    pub zeit_r_ms: f64,
    /// Sync-Notenwert Links / Mitte
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub note_l: DelayNote,
    /// Sync-Notenwert Rechts / Seite
    #[serde(default = "note_r_std", skip_serializing_if = "ist_note_r_std")]
    pub note_r: DelayNote,
    /// Verhalten bei Zeitänderungen (`Band` = Repitch vs. `Sanft` = Crossfade)
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub zeit_wechsel: DelayZeitWechsel,
    /// Feedback `0.0..=1.15` (0…115 %, sicher gezähmt für musikalische Selbstoszillation)
    #[serde(default = "fb_std", skip_serializing_if = "ist_fb_std")]
    pub feedback: f64,
    /// Trocken/Effekt-Mischung `0.0..=1.0`
    #[serde(default = "mix_std", skip_serializing_if = "ist_mix_std")]
    pub mix: f64,
    /// Kill-Dry („Nur Wet“) für Send-Busse
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub nur_wet: bool,
    /// Feedback-Hochpass (`20…4000 Hz`)
    #[serde(default = "hp_std", skip_serializing_if = "ist_hp_std")]
    pub hp_hz: f64,
    /// Feedback-Tiefpass (`300…20000 Hz`)
    #[serde(default = "lp_std", skip_serializing_if = "ist_lp_std")]
    pub lp_hz: f64,
    /// Resonanz des Feedback-HP/LP (`0.0..=0.85`)
    #[serde(default = "reso_std", skip_serializing_if = "ist_reso_std")]
    pub filter_reso: f64,
    /// Modulationstiefe (`0.0..=1.0`)
    #[serde(default = "mod_tiefe_std", skip_serializing_if = "ist_mod_tiefe_std")]
    pub mod_tiefe: f64,
    /// Modulationsrate (`0.05…8.0 Hz`)
    #[serde(default = "mod_rate_std", skip_serializing_if = "ist_mod_rate_std")]
    pub mod_rate_hz: f64,
    /// Diffusion / Smear im Feedback- & Ausgangsweg (`0.0..=1.0`)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub diffusion: f64,
    /// Frequenzverschiebung im `FreqShift`-Modus in Hz (`−500…+500 Hz`)
    #[serde(default = "freq_shift_std", skip_serializing_if = "ist_freq_shift_std")]
    pub freq_shift_hz: f64,
    /// Groove-Feel Rush/Drag (`−0.25…+0.25`: leicht vor oder hinter dem Raster wie EchoBoy)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub feel: f64,
    /// Shuffle / Swing-Versatz (`−0.5…+0.5`, rhythmischer Swing für Ping-Pong & Dual)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub shuffle: f64,
    /// Stereo-Spread L/R-Mikroversatz in ms (`−35…+35 ms`)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub spread_ms: f64,
    /// Ducking-Stärke (`0.0..=1.0`; Sidechain oder Trockensignal)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub ducking: f64,
    /// Freeze / Hold: hält den aktuellen Echo-Puffer endlos als Loop
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub freeze: bool,
    /// Ausgangspegel (`−18…+12 dB`)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub ausgang_db: f64,
    /// Zuletzt geladenes Werks-Preset (nur Anzeige)
    #[serde(default = "preset_std", skip_serializing_if = "ist_preset_std")]
    pub preset_name: String,
}

impl Default for DelayEinstellung {
    fn default() -> Self {
        DelayEinstellung {
            charakter: DelayCharakter::Tape,
            stereo_modus: DelayStereoModus::Gelinkt,
            sync: true,
            zeit_l_ms: zeit_l_std(),
            zeit_r_ms: zeit_r_std(),
            note_l: DelayNote::AchtelPunkt,
            note_r: note_r_std(),
            zeit_wechsel: DelayZeitWechsel::Band,
            feedback: fb_std(),
            mix: mix_std(),
            nur_wet: false,
            hp_hz: hp_std(),
            lp_hz: lp_std(),
            filter_reso: reso_std(),
            mod_tiefe: mod_tiefe_std(),
            mod_rate_hz: mod_rate_std(),
            diffusion: 0.0,
            freq_shift_hz: freq_shift_std(),
            feel: 0.0,
            shuffle: 0.0,
            spread_ms: 0.0,
            ducking: 0.0,
            freeze: false,
            ausgang_db: 0.0,
            preset_name: preset_std(),
        }
    }
}

/// Parameter-IDs von OSYNTH Echo (fester Vertrag für Automation & Makros).
pub mod delay_param {
    use super::*;

    pub const CHARAKTER: u32 = 0;
    pub const STEREO_MODUS: u32 = 1;
    pub const SYNC: u32 = 2;
    pub const ZEIT_L_MS: u32 = 3;
    pub const ZEIT_R_MS: u32 = 4;
    pub const NOTE_L: u32 = 5;
    pub const NOTE_R: u32 = 6;
    pub const ZEIT_WECHSEL: u32 = 7;
    pub const FEEDBACK: u32 = 8;
    pub const MIX: u32 = 9;
    pub const NUR_WET: u32 = 10;
    pub const HP_HZ: u32 = 11;
    pub const LP_HZ: u32 = 12;
    pub const FILTER_RESO: u32 = 13;
    pub const MOD_TIEFE: u32 = 14;
    pub const MOD_RATE_HZ: u32 = 15;
    pub const DIFFUSION: u32 = 16;
    pub const FREQ_SHIFT_HZ: u32 = 17;
    pub const FEEL: u32 = 18;
    pub const SHUFFLE: u32 = 19;
    pub const SPREAD_MS: u32 = 20;
    pub const DUCKING: u32 = 21;
    pub const FREEZE: u32 = 22;
    pub const AUSGANG_DB: u32 = 23;
    pub const ANZAHL: u32 = 24;

    /// Feine Auflösung um 0 Hz (−50…+50 Hz in der Mitte) und weiter Spielraum bis ±500 Hz.
    const SHIFT_STUETZEN: [(f64, f64); 7] = [
        (0.0, -500.0),
        (0.15, -150.0),
        (0.32, -30.0),
        (0.5, 0.0),
        (0.68, 30.0),
        (0.85, 150.0),
        (1.0, 500.0),
    ];

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        Some(match id {
            CHARAKTER => ParamBereich::auswahl(&DelayCharakter::NAMEN, 1),
            STEREO_MODUS => ParamBereich::auswahl(&DelayStereoModus::NAMEN, 0),
            SYNC => ParamBereich::schalter(true),
            ZEIT_L_MS => ParamBereich::log(1.0, 4000.0, 375.0, Ms),
            ZEIT_R_MS => ParamBereich::log(1.0, 4000.0, 500.0, Ms),
            NOTE_L => ParamBereich::auswahl(&DelayNote::NAMEN, 8),
            NOTE_R => ParamBereich::auswahl(&DelayNote::NAMEN, 10),
            ZEIT_WECHSEL => ParamBereich::auswahl(&DelayZeitWechsel::NAMEN, 0),
            FEEDBACK => ParamBereich::linear(0.0, 1.15, 0.42, Prozent),
            MIX => ParamBereich::linear(0.0, 1.0, 0.30, Prozent),
            NUR_WET => ParamBereich::schalter(false),
            HP_HZ => ParamBereich::log(20.0, 4000.0, 120.0, Hz),
            LP_HZ => ParamBereich::log(300.0, 20_000.0, 8500.0, Hz),
            FILTER_RESO => ParamBereich::linear(0.0, 0.85, 0.15, Prozent),
            MOD_TIEFE => ParamBereich::linear(0.0, 1.0, 0.15, Prozent),
            MOD_RATE_HZ => ParamBereich::log(0.05, 8.0, 0.85, Hz),
            DIFFUSION => ParamBereich::linear(0.0, 1.0, 0.0, Prozent),
            FREQ_SHIFT_HZ => ParamBereich::stuetzen(&SHIFT_STUETZEN, 12.0, Hz),
            FEEL => ParamBereich::linear(-0.25, 0.25, 0.0, Prozent),
            SHUFFLE => ParamBereich::linear(-0.5, 0.5, 0.0, Prozent),
            SPREAD_MS => ParamBereich::linear(-35.0, 35.0, 0.0, Ms),
            DUCKING => ParamBereich::linear(0.0, 1.0, 0.0, Prozent),
            FREEZE => ParamBereich::schalter(false),
            AUSGANG_DB => ParamBereich::linear(-18.0, 12.0, 0.0, Db),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            CHARAKTER => "Charakter",
            STEREO_MODUS => "Stereo-Modus",
            SYNC => "Tempo-Sync",
            ZEIT_L_MS => "Zeit Links",
            ZEIT_R_MS => "Zeit Rechts",
            NOTE_L => "Notenwert Links",
            NOTE_R => "Notenwert Rechts",
            ZEIT_WECHSEL => "Zeitänderung",
            FEEDBACK => "Feedback",
            MIX => "Mix",
            NUR_WET => "Nur Wet",
            HP_HZ => "Feedback Hochpass",
            LP_HZ => "Feedback Tiefpass",
            FILTER_RESO => "Filter Resonanz",
            MOD_TIEFE => "Modulation Tiefe",
            MOD_RATE_HZ => "Modulation Rate",
            DIFFUSION => "Diffusion / Smear",
            FREQ_SHIFT_HZ => "Frequenz-Shift",
            FEEL => "Groove / Feel",
            SHUFFLE => "Shuffle",
            SPREAD_MS => "Stereo-Spread",
            DUCKING => "Ducking",
            FREEZE => "Freeze / Hold",
            AUSGANG_DB => "Ausgang",
            _ => return None,
        })
    }
}

impl DelayEinstellung {
    pub fn wert(&self, id: u32) -> Option<f64> {
        use delay_param::*;
        Some(match id {
            CHARAKTER => self.charakter as u8 as f64,
            STEREO_MODUS => self.stereo_modus as u8 as f64,
            SYNC => usize::from(self.sync) as f64,
            ZEIT_L_MS => self.zeit_l_ms,
            ZEIT_R_MS => self.zeit_r_ms,
            NOTE_L => self.note_l as u8 as f64,
            NOTE_R => self.note_r as u8 as f64,
            ZEIT_WECHSEL => self.zeit_wechsel as u8 as f64,
            FEEDBACK => self.feedback,
            MIX => self.mix,
            NUR_WET => usize::from(self.nur_wet) as f64,
            HP_HZ => self.hp_hz,
            LP_HZ => self.lp_hz,
            FILTER_RESO => self.filter_reso,
            MOD_TIEFE => self.mod_tiefe,
            MOD_RATE_HZ => self.mod_rate_hz,
            DIFFUSION => self.diffusion,
            FREQ_SHIFT_HZ => self.freq_shift_hz,
            FEEL => self.feel,
            SHUFFLE => self.shuffle,
            SPREAD_MS => self.spread_ms,
            DUCKING => self.ducking,
            FREEZE => usize::from(self.freeze) as f64,
            AUSGANG_DB => self.ausgang_db,
            _ => return None,
        })
    }

    pub fn setzen(&mut self, id: u32, w: f64) {
        use delay_param::*;
        match id {
            CHARAKTER => self.charakter = DelayCharakter::aus_index(w.round() as usize),
            STEREO_MODUS => self.stereo_modus = DelayStereoModus::aus_index(w.round() as usize),
            SYNC => self.sync = w >= 0.5,
            ZEIT_L_MS => self.zeit_l_ms = w,
            ZEIT_R_MS => self.zeit_r_ms = w,
            NOTE_L => self.note_l = DelayNote::aus_index(w.round() as usize),
            NOTE_R => self.note_r = DelayNote::aus_index(w.round() as usize),
            ZEIT_WECHSEL => self.zeit_wechsel = DelayZeitWechsel::aus_index(w.round() as usize),
            FEEDBACK => self.feedback = w,
            MIX => self.mix = w,
            NUR_WET => self.nur_wet = w >= 0.5,
            HP_HZ => self.hp_hz = w,
            LP_HZ => self.lp_hz = w,
            FILTER_RESO => self.filter_reso = w,
            MOD_TIEFE => self.mod_tiefe = w,
            MOD_RATE_HZ => self.mod_rate_hz = w,
            DIFFUSION => self.diffusion = w,
            FREQ_SHIFT_HZ => self.freq_shift_hz = w,
            FEEL => self.feel = w,
            SHUFFLE => self.shuffle = w,
            SPREAD_MS => self.spread_ms = w,
            DUCKING => self.ducking = w,
            FREEZE => self.freeze = w >= 0.5,
            AUSGANG_DB => self.ausgang_db = w,
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// 30 musikalische Werks-Presets in 6 Kategorien
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelayWerksPresetInfo {
    pub name: &'static str,
    pub gruppe: &'static str,
    pub kurz: &'static str,
}

pub const DELAY_WERKS_GRUPPEN: [&str; 6] = [
    "Vocal & Lead",
    "Ping-Pong & Tempo",
    "Tape & Dub",
    "Analog/BBD & Lo-Fi",
    "Freq-Shift & Kreativ",
    "Slapback & Raum",
];

pub const DELAY_WERKS_PRESETS: [DelayWerksPresetInfo; 30] = [
    // 1. Vocal & Lead (5)
    DelayWerksPresetInfo { name: "Vocal · Klassik 1/4 Duck", gruppe: "Vocal & Lead", kurz: "Klassik 1/4 Duck" },
    DelayWerksPresetInfo { name: "Vocal · Breites 1/8. Glanz", gruppe: "Vocal & Lead", kurz: "Breites 1/8. Glanz" },
    DelayWerksPresetInfo { name: "Vocal · Slapback Studio", gruppe: "Vocal & Lead", kurz: "Slapback Studio" },
    DelayWerksPresetInfo { name: "Vocal · Seidiger Wolken-Send", gruppe: "Vocal & Lead", kurz: "Seidiger Wolken-Send" },
    DelayWerksPresetInfo { name: "Lead · Stereo-Verdoppler", gruppe: "Vocal & Lead", kurz: "Stereo-Verdoppler" },
    // 2. Ping-Pong & Tempo (5)
    DelayWerksPresetInfo { name: "Ping-Pong · 1/8. Hymne", gruppe: "Ping-Pong & Tempo", kurz: "1/8. Hymne" },
    DelayWerksPresetInfo { name: "Ping-Pong · 1/4 Shuffle-Groove", gruppe: "Ping-Pong & Tempo", kurz: "1/4 Shuffle-Groove" },
    DelayWerksPresetInfo { name: "Ping-Pong · Triolen-Lauf 1/8 T", gruppe: "Ping-Pong & Tempo", kurz: "Triolen-Lauf 1/8 T" },
    DelayWerksPresetInfo { name: "Tempo · Dual 1/8 vs 1/4.", gruppe: "Ping-Pong & Tempo", kurz: "Dual 1/8 vs 1/4." },
    DelayWerksPresetInfo { name: "Tempo · Mid-Side Breite", gruppe: "Ping-Pong & Tempo", kurz: "Mid-Side Breite" },
    // 3. Tape & Dub (5)
    DelayWerksPresetInfo { name: "Tape · Band-Echo 201", gruppe: "Tape & Dub", kurz: "Band-Echo 201" },
    DelayWerksPresetInfo { name: "Tape · Dub Sirene 105 %", gruppe: "Tape & Dub", kurz: "Dub Sirene 105 %" },
    DelayWerksPresetInfo { name: "Tape · Warmes Band-Echo", gruppe: "Tape & Dub", kurz: "Warmes Band-Echo" },
    DelayWerksPresetInfo { name: "Tape · Laid-Back Groove", gruppe: "Tape & Dub", kurz: "Laid-Back Groove" },
    DelayWerksPresetInfo { name: "Tape · Band-Nebel", gruppe: "Tape & Dub", kurz: "Band-Nebel" },
    // 4. Analog/BBD & Lo-Fi (5)
    DelayWerksPresetInfo { name: "Analog · BBD Warm 1/4", gruppe: "Analog/BBD & Lo-Fi", kurz: "BBD Warm 1/4" },
    DelayWerksPresetInfo { name: "Analog · Chorus-Eimerkette", gruppe: "Analog/BBD & Lo-Fi", kurz: "Chorus-Eimerkette" },
    DelayWerksPresetInfo { name: "Analog · Dunkler Bass-Bounce", gruppe: "Analog/BBD & Lo-Fi", kurz: "Dunkler Bass-Bounce" },
    DelayWerksPresetInfo { name: "Lo-Fi · 12-Bit Studio Schmutz", gruppe: "Analog/BBD & Lo-Fi", kurz: "12-Bit Schmutz" },
    DelayWerksPresetInfo { name: "Lo-Fi · Radio-Kassette", gruppe: "Analog/BBD & Lo-Fi", kurz: "Radio-Kassette" },
    // 5. Freq-Shift & Kreativ (5)
    DelayWerksPresetInfo { name: "Freq-Shift · Aufwärts-Spirale +35 Hz", gruppe: "Freq-Shift & Kreativ", kurz: "Aufwärts-Spirale +35 Hz" },
    DelayWerksPresetInfo { name: "Freq-Shift · Abwärts-Sog −25 Hz", gruppe: "Freq-Shift & Kreativ", kurz: "Abwärts-Sog −25 Hz" },
    DelayWerksPresetInfo { name: "Freq-Shift · Dub-Schwebung +4 Hz", gruppe: "Freq-Shift & Kreativ", kurz: "Dub-Schwebung +4 Hz" },
    DelayWerksPresetInfo { name: "Freq-Shift · Sci-Fi Laser +140 Hz", gruppe: "Freq-Shift & Kreativ", kurz: "Sci-Fi Laser +140 Hz" },
    DelayWerksPresetInfo { name: "Kreativ · Endlos-Loop (Freeze)", gruppe: "Freq-Shift & Kreativ", kurz: "Endlos-Loop (Freeze)" },
    // 6. Slapback & Raum (5)
    DelayWerksPresetInfo { name: "Slapback · Rockabilly Band", gruppe: "Slapback & Raum", kurz: "Rockabilly Band" },
    DelayWerksPresetInfo { name: "Slapback · Kurzer Raum 48 ms", gruppe: "Slapback & Raum", kurz: "Kurzer Raum 48 ms" },
    DelayWerksPresetInfo { name: "Slapback · Haas Stereo-Tiefe", gruppe: "Slapback & Raum", kurz: "Haas Stereo-Tiefe" },
    DelayWerksPresetInfo { name: "Raum · Diffuser Echo-Saal", gruppe: "Slapback & Raum", kurz: "Diffuser Echo-Saal" },
    DelayWerksPresetInfo { name: "Raum · Ambient Drift-Wolke", gruppe: "Slapback & Raum", kurz: "Ambient Drift-Wolke" },
];

/// Baut eines der 30 Werks-Presets nach seinem Namen.
pub fn delay_werks_preset(name: &str) -> Option<DelayEinstellung> {
    use DelayCharakter::*;
    use DelayNote::*;
    use DelayStereoModus::*;
    use DelayZeitWechsel::*;

    let mut e = DelayEinstellung { preset_name: name.to_string(), ..Default::default() };
    match name {
        // 1. Vocal & Lead
        "Vocal · Klassik 1/4 Duck" => {
            e.charakter = Tape; e.stereo_modus = Gelinkt; e.sync = true; e.note_l = Viertel;
            e.feedback = 0.38; e.hp_hz = 240.0; e.lp_hz = 5600.0; e.filter_reso = 0.12;
            e.mod_tiefe = 0.16; e.ducking = 0.55; e.mix = 0.28;
        }
        "Vocal · Breites 1/8. Glanz" => {
            e.charakter = Digital; e.stereo_modus = PingPong; e.sync = true; e.note_l = AchtelPunkt;
            e.feedback = 0.36; e.hp_hz = 280.0; e.lp_hz = 9500.0; e.filter_reso = 0.10;
            e.mod_tiefe = 0.12; e.ducking = 0.40; e.mix = 0.26;
        }
        "Vocal · Slapback Studio" => {
            e.charakter = Tape; e.stereo_modus = Gelinkt; e.sync = false; e.zeit_l_ms = 92.0;
            e.feedback = 0.12; e.hp_hz = 190.0; e.lp_hz = 6200.0; e.spread_ms = 8.0;
            e.mod_tiefe = 0.14; e.mix = 0.28;
        }
        "Vocal · Seidiger Wolken-Send" => {
            e.charakter = Digital; e.stereo_modus = PingPong; e.sync = true; e.note_l = Viertel;
            e.feedback = 0.48; e.hp_hz = 260.0; e.lp_hz = 7800.0; e.diffusion = 0.56;
            e.mod_tiefe = 0.22; e.nur_wet = true; e.mix = 1.0;
        }
        "Lead · Stereo-Verdoppler" => {
            e.charakter = Analog; e.stereo_modus = Dual; e.sync = false; e.zeit_l_ms = 24.0; e.zeit_r_ms = 36.0;
            e.zeit_wechsel = Sanft; e.feedback = 0.08; e.hp_hz = 160.0; e.lp_hz = 7500.0;
            e.mod_tiefe = 0.26; e.mod_rate_hz = 0.65; e.mix = 0.32;
        }

        // 2. Ping-Pong & Tempo
        "Ping-Pong · 1/8. Hymne" => {
            e.charakter = Digital; e.stereo_modus = PingPong; e.sync = true; e.note_l = AchtelPunkt;
            e.feedback = 0.46; e.hp_hz = 160.0; e.lp_hz = 11_000.0; e.filter_reso = 0.12;
            e.mod_tiefe = 0.10; e.mix = 0.32;
        }
        "Ping-Pong · 1/4 Shuffle-Groove" => {
            e.charakter = Tape; e.stereo_modus = PingPong; e.sync = true; e.note_l = Viertel;
            e.shuffle = 0.28; e.feedback = 0.44; e.hp_hz = 150.0; e.lp_hz = 6500.0;
            e.mod_tiefe = 0.18; e.mix = 0.32;
        }
        "Ping-Pong · Triolen-Lauf 1/8 T" => {
            e.charakter = Digital; e.stereo_modus = PingPong; e.sync = true; e.note_l = AchtelTriole;
            e.feedback = 0.44; e.hp_hz = 180.0; e.lp_hz = 9800.0; e.diffusion = 0.20;
            e.mix = 0.30;
        }
        "Tempo · Dual 1/8 vs 1/4." => {
            e.charakter = Digital; e.stereo_modus = Dual; e.sync = true; e.note_l = Achtel; e.note_r = ViertelPunkt;
            e.feedback = 0.45; e.hp_hz = 150.0; e.lp_hz = 10_500.0; e.mix = 0.30;
        }
        "Tempo · Mid-Side Breite" => {
            e.charakter = Digital; e.stereo_modus = MidSide; e.sync = true; e.note_l = Achtel; e.note_r = Viertel;
            e.feedback = 0.38; e.hp_hz = 180.0; e.lp_hz = 12_000.0; e.mix = 0.32;
        }

        // 3. Tape & Dub
        "Tape · Band-Echo 201" => {
            e.charakter = Tape; e.stereo_modus = Gelinkt; e.sync = true; e.note_l = AchtelPunkt;
            e.feedback = 0.58; e.hp_hz = 140.0; e.lp_hz = 4800.0; e.filter_reso = 0.22;
            e.mod_tiefe = 0.28; e.mod_rate_hz = 0.55; e.diffusion = 0.18; e.mix = 0.34;
        }
        "Tape · Dub Sirene 105 %" => {
            e.charakter = Tape; e.stereo_modus = PingPong; e.sync = true; e.note_l = Viertel;
            e.feedback = 1.05; e.hp_hz = 220.0; e.lp_hz = 3600.0; e.filter_reso = 0.48;
            e.mod_tiefe = 0.24; e.mix = 0.38;
        }
        "Tape · Warmes Band-Echo" => {
            e.charakter = Tape; e.stereo_modus = Gelinkt; e.sync = false; e.zeit_l_ms = 310.0;
            e.feedback = 0.42; e.feel = 0.08; e.spread_ms = 6.0; e.hp_hz = 120.0; e.lp_hz = 5400.0;
            e.mod_tiefe = 0.22; e.mix = 0.30;
        }
        "Tape · Laid-Back Groove" => {
            e.charakter = Tape; e.stereo_modus = Dual; e.sync = true; e.note_l = AchtelPunkt; e.note_r = Viertel;
            e.feel = 0.14; e.shuffle = 0.20; e.feedback = 0.40; e.hp_hz = 140.0; e.lp_hz = 5800.0;
            e.mod_tiefe = 0.20; e.mix = 0.30;
        }
        "Tape · Band-Nebel" => {
            e.charakter = Tape; e.stereo_modus = PingPong; e.sync = true; e.note_l = ViertelPunkt;
            e.feedback = 0.68; e.hp_hz = 150.0; e.lp_hz = 4200.0; e.diffusion = 0.65;
            e.mod_tiefe = 0.34; e.mix = 0.38;
        }

        // 4. Analog/BBD & Lo-Fi
        "Analog · BBD Warm 1/4" => {
            e.charakter = Analog; e.stereo_modus = Gelinkt; e.sync = true; e.note_l = Viertel;
            e.feedback = 0.48; e.hp_hz = 110.0; e.lp_hz = 3800.0; e.filter_reso = 0.18;
            e.mod_tiefe = 0.35; e.mod_rate_hz = 0.72; e.mix = 0.32;
        }
        "Analog · Chorus-Eimerkette" => {
            e.charakter = Analog; e.stereo_modus = Dual; e.sync = false; e.zeit_l_ms = 185.0; e.zeit_r_ms = 245.0;
            e.feedback = 0.42; e.hp_hz = 130.0; e.lp_hz = 4400.0; e.mod_tiefe = 0.62; e.mod_rate_hz = 0.55;
            e.mix = 0.34;
        }
        "Analog · Dunkler Bass-Bounce" => {
            e.charakter = Analog; e.stereo_modus = PingPong; e.sync = true; e.note_l = Achtel;
            e.feedback = 0.52; e.hp_hz = 90.0; e.lp_hz = 2400.0; e.filter_reso = 0.35;
            e.mod_tiefe = 0.18; e.mix = 0.28;
        }
        "Lo-Fi · 12-Bit Studio Schmutz" => {
            e.charakter = VintageLoFi; e.stereo_modus = Gelinkt; e.sync = true; e.note_l = AchtelPunkt;
            e.feedback = 0.54; e.hp_hz = 240.0; e.lp_hz = 4000.0; e.filter_reso = 0.28;
            e.mod_tiefe = 0.24; e.mix = 0.34;
        }
        "Lo-Fi · Radio-Kassette" => {
            e.charakter = VintageLoFi; e.stereo_modus = PingPong; e.sync = true; e.note_l = Viertel;
            e.feedback = 0.50; e.hp_hz = 420.0; e.lp_hz = 3100.0; e.filter_reso = 0.24;
            e.mod_tiefe = 0.45; e.mod_rate_hz = 1.25; e.mix = 0.36;
        }

        // 5. Freq-Shift & Kreativ
        "Freq-Shift · Aufwärts-Spirale +35 Hz" => {
            e.charakter = FreqShift; e.stereo_modus = PingPong; e.sync = true; e.note_l = Achtel;
            e.feedback = 0.68; e.freq_shift_hz = 35.0; e.hp_hz = 120.0; e.lp_hz = 7500.0;
            e.mod_tiefe = 0.10; e.mix = 0.38;
        }
        "Freq-Shift · Abwärts-Sog −25 Hz" => {
            e.charakter = FreqShift; e.stereo_modus = PingPong; e.sync = true; e.note_l = AchtelPunkt;
            e.feedback = 0.66; e.freq_shift_hz = -25.0; e.hp_hz = 95.0; e.lp_hz = 6500.0;
            e.mod_tiefe = 0.12; e.mix = 0.38;
        }
        "Freq-Shift · Dub-Schwebung +4 Hz" => {
            e.charakter = FreqShift; e.stereo_modus = Gelinkt; e.sync = true; e.note_l = Viertel;
            e.feedback = 0.74; e.freq_shift_hz = 4.0; e.hp_hz = 160.0; e.lp_hz = 5200.0;
            e.filter_reso = 0.30; e.mix = 0.36;
        }
        "Freq-Shift · Sci-Fi Laser +140 Hz" => {
            e.charakter = FreqShift; e.stereo_modus = PingPong; e.sync = true; e.note_l = Sechzehntel;
            e.feedback = 0.72; e.freq_shift_hz = 140.0; e.hp_hz = 140.0; e.lp_hz = 9500.0;
            e.diffusion = 0.25; e.mix = 0.42;
        }
        "Kreativ · Endlos-Loop (Freeze)" => {
            e.charakter = Tape; e.stereo_modus = PingPong; e.sync = true; e.note_l = Viertel;
            e.feedback = 0.80; e.hp_hz = 120.0; e.lp_hz = 7000.0; e.diffusion = 0.35;
            e.freeze = true; e.mix = 0.45;
        }

        // 6. Slapback & Raum
        "Slapback · Rockabilly Band" => {
            e.charakter = Tape; e.stereo_modus = Gelinkt; e.sync = false; e.zeit_l_ms = 115.0;
            e.feedback = 0.10; e.hp_hz = 160.0; e.lp_hz = 5800.0; e.mod_tiefe = 0.15; e.mix = 0.32;
        }
        "Slapback · Kurzer Raum 48 ms" => {
            e.charakter = Analog; e.stereo_modus = Dual; e.sync = false; e.zeit_l_ms = 44.0; e.zeit_r_ms = 56.0;
            e.zeit_wechsel = Sanft; e.feedback = 0.18; e.hp_hz = 140.0; e.lp_hz = 6200.0;
            e.diffusion = 0.42; e.mix = 0.24;
        }
        "Slapback · Haas Stereo-Tiefe" => {
            e.charakter = Digital; e.stereo_modus = Gelinkt; e.sync = false; e.zeit_l_ms = 22.0;
            e.zeit_wechsel = Sanft; e.spread_ms = 14.0; e.feedback = 0.0; e.hp_hz = 200.0; e.lp_hz = 14_000.0;
            e.mod_tiefe = 0.0; e.mix = 0.30;
        }
        "Raum · Diffuser Echo-Saal" => {
            e.charakter = Digital; e.stereo_modus = PingPong; e.sync = true; e.note_l = Achtel;
            e.feedback = 0.62; e.hp_hz = 140.0; e.lp_hz = 6500.0; e.diffusion = 0.85;
            e.mod_tiefe = 0.26; e.mix = 0.36;
        }
        "Raum · Ambient Drift-Wolke" => {
            e.charakter = Tape; e.stereo_modus = Dual; e.sync = true; e.note_l = ViertelPunkt; e.note_r = Halbe;
            e.feedback = 0.72; e.hp_hz = 150.0; e.lp_hz = 5200.0; e.diffusion = 0.78;
            e.mod_tiefe = 0.42; e.mod_rate_hz = 0.38; e.ducking = 0.30; e.mix = 0.40;
        }
        _ => return None,
    }
    Some(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_30_delay_presets_gueltig_und_decken_alle_charaktere() {
        assert_eq!(DELAY_WERKS_PRESETS.len(), 30);
        assert_eq!(DELAY_WERKS_GRUPPEN.len(), 6);
        for info in DELAY_WERKS_PRESETS {
            assert!(DELAY_WERKS_GRUPPEN.contains(&info.gruppe), "Unbekannte Gruppe {}", info.gruppe);
            let p = delay_werks_preset(info.name).unwrap_or_else(|| panic!("Preset fehlt: {}", info.name));
            assert_eq!(p.preset_name, info.name);
            for id in 0..delay_param::ANZAHL {
                let w = p.wert(id).unwrap();
                let b = delay_param::bereich(id).unwrap();
                assert!(w >= b.min - 1e-9 && w <= b.max + 1e-9, "{}: Param {id} = {w} außerhalb {:?}..={:?}", info.name, b.min, b.max);
            }
        }
        for c in DelayCharakter::ALLE {
            assert!(DELAY_WERKS_PRESETS.iter().any(|p| delay_werks_preset(p.name).unwrap().charakter == c));
        }
        for sm in DelayStereoModus::ALLE {
            assert!(DELAY_WERKS_PRESETS.iter().any(|p| delay_werks_preset(p.name).unwrap().stereo_modus == sm));
        }
    }
}
