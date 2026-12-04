//! OSYNTH Raumhall (OSY-124): Flaggschiff-Reverb mit 5 physikalisch eigenständigen
//! Hall-Topologien (Konzertsaal, Plattenhall, Raum, Federhall, Shimmer), 3 Klang-Ären
//! (1970s, 1980s, Jetzt), Dragonfly-Early/Late-Steuerung und 33 musikalischen Werks-Presets.
//!
//! Reine Daten, Parametertabelle und Werks-Presets – kein I/O, keine Oberfläche.
use crate::geraete::{ParamBereich, ParamEinheit};
use serde::{Deserialize, Serialize};

/// `Plugin::plugin_id` von OSYNTH Raumhall (OSY-124).
pub const REVERB_KENNUNG: &str = "osynth.raumhall";
/// Anzeigename von OSYNTH Raumhall in Menüs, Geräte-Rack, Mixer und Fensterkopf.
pub const REVERB_NAME: &str = "Raumhall";

fn ist_null(x: &f64) -> bool {
    *x == 0.0
}

fn ist_falsch(b: &bool) -> bool {
    !*b
}

/// Physikalisch eigenständige Hall-Topologie von OSYNTH Raumhall.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReverbModus {
    /// 16-Kanal Hadamard-FDN mit mehrstufigem Diffusor und proportionaler T60-Dämpfung
    #[default]
    Konzertsaal,
    /// Hochdichte Dattorro-Figure-8-Platte (EMT-140-Inspiration, Warm-Creme-Analog-Frontplatte)
    Plattenhall,
    /// Frühe Reflexionen + straffes 8-Kanal-Hadamard-FDN für realistische Drums & Räume
    Raum,
    /// 20.-Ordnung Allpass-Dispersion („Drip/Boing“) + gekoppelte Feder-Tanks
    Federhall,
    /// Konzertsaal-FDN mit Dual-Window-Hann-Pitch-Shifter im Feedback für schwebende Pads
    Shimmer,
}

impl ReverbModus {
    pub const ALLE: [ReverbModus; 5] = [
        ReverbModus::Konzertsaal,
        ReverbModus::Plattenhall,
        ReverbModus::Raum,
        ReverbModus::Federhall,
        ReverbModus::Shimmer,
    ];
    pub const NAMEN: [&'static str; 5] = ["Konzertsaal", "Plattenhall", "Raum", "Federhall", "Shimmer"];
    pub const KURZ: [&'static str; 5] = ["Saal", "Platte", "Raum", "Feder", "Shimmer"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(ReverbModus::Konzertsaal)
    }
}

/// Klang-Ära / Farbe (Vorbild Valhalla VintageVerb).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReverbAera {
    /// Dunkel, warm, ~6,2 kHz Sample-Hold-Bandbreite, 12-Bit-Körnigkeit, Tiefmitten-Körper & dunkle Modulation
    Era1970s,
    /// Klassisch 80er-Digitalhall: seidige breite Chorus-Modulation, +3 dB Präsenz/Air-Glanz & 14-Bit-Griffigkeit
    Era1980s,
    /// Glasklar, volle 64-Bit-Bandbreite, null Körnigkeit, ruhige neutrale Modulation
    #[default]
    Jetzt,
}

impl ReverbAera {
    pub const ALLE: [ReverbAera; 3] = [ReverbAera::Era1970s, ReverbAera::Era1980s, ReverbAera::Jetzt];
    pub const NAMEN: [&'static str; 3] = ["1970s", "1980s", "Jetzt"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(ReverbAera::Jetzt)
    }
}

/// Notenwerte für tempo-synchrones Pre-Delay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReverbPreDelayNote {
    Vierundsechzigstel,
    Zweiunddreissigstel,
    SechzehntelTriole,
    #[default]
    Sechzehntel,
    SechzehntelPunkt,
    AchtelTriole,
    Achtel,
    AchtelPunkt,
    Viertel,
}

impl ReverbPreDelayNote {
    pub const ALLE: [ReverbPreDelayNote; 9] = [
        ReverbPreDelayNote::Vierundsechzigstel,
        ReverbPreDelayNote::Zweiunddreissigstel,
        ReverbPreDelayNote::SechzehntelTriole,
        ReverbPreDelayNote::Sechzehntel,
        ReverbPreDelayNote::SechzehntelPunkt,
        ReverbPreDelayNote::AchtelTriole,
        ReverbPreDelayNote::Achtel,
        ReverbPreDelayNote::AchtelPunkt,
        ReverbPreDelayNote::Viertel,
    ];
    pub const NAMEN: [&'static str; 9] = ["1/64", "1/32", "1/16 T", "1/16", "1/16.", "1/8 T", "1/8", "1/8.", "1/4"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(ReverbPreDelayNote::Sechzehntel)
    }

    /// Dauer in Viertelschlägen (Beats).
    pub const fn schlaege(self) -> f64 {
        match self {
            ReverbPreDelayNote::Vierundsechzigstel => 0.0625,
            ReverbPreDelayNote::Zweiunddreissigstel => 0.125,
            ReverbPreDelayNote::SechzehntelTriole => 1.0 / 6.0,
            ReverbPreDelayNote::Sechzehntel => 0.25,
            ReverbPreDelayNote::SechzehntelPunkt => 0.375,
            ReverbPreDelayNote::AchtelTriole => 1.0 / 3.0,
            ReverbPreDelayNote::Achtel => 0.5,
            ReverbPreDelayNote::AchtelPunkt => 0.75,
            ReverbPreDelayNote::Viertel => 1.0,
        }
    }

    /// Umgerechnete Vorverzögerung in Millisekunden bei `bpm` (begrenzt auf 0…500 ms).
    pub fn ms_bei_bpm(self, bpm: f64) -> f64 {
        let tempo = bpm.clamp(20.0, 300.0);
        (self.schlaege() * 60_000.0 / tempo).clamp(0.0, 500.0)
    }
}

/// Tonhöhen-Intervall im Shimmer-Modus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReverbShimmerIntervall {
    #[default]
    OktaveHoch,
    QuinteHoch,
    OktaveTief,
    Akkord,
}

impl ReverbShimmerIntervall {
    pub const ALLE: [ReverbShimmerIntervall; 4] = [
        ReverbShimmerIntervall::OktaveHoch,
        ReverbShimmerIntervall::QuinteHoch,
        ReverbShimmerIntervall::OktaveTief,
        ReverbShimmerIntervall::Akkord,
    ];
    pub const NAMEN: [&'static str; 4] = ["+12 ST", "+7 ST", "−12 ST", "+12 & +7"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(ReverbShimmerIntervall::OktaveHoch)
    }
}

fn mix_std() -> f64 { 0.28 }
fn ist_mix_std(x: &f64) -> bool { *x == 0.28 }
fn decay_std() -> f64 { 2.2 }
fn ist_decay_std(x: &f64) -> bool { *x == 2.2 }
fn predelay_std() -> f64 { 18.0 }
fn ist_predelay_std(x: &f64) -> bool { *x == 18.0 }
fn groesse_std() -> f64 { 1.0 }
fn ist_groesse_std(x: &f64) -> bool { *x == 1.0 }
fn diffusion_std() -> f64 { 0.78 }
fn ist_diffusion_std(x: &f64) -> bool { *x == 0.78 }
fn daempfung_std() -> f64 { 6500.0 }
fn ist_daempfung_std(x: &f64) -> bool { *x == 6500.0 }
fn bass_std() -> f64 { 1.15 }
fn ist_bass_std(x: &f64) -> bool { *x == 1.15 }
fn uebergang_std() -> f64 { 320.0 }
fn ist_uebergang_std(x: &f64) -> bool { *x == 320.0 }
fn mod_tiefe_std() -> f64 { 0.35 }
fn ist_mod_tiefe_std(x: &f64) -> bool { *x == 0.35 }
fn mod_rate_std() -> f64 { 0.65 }
fn ist_mod_rate_std(x: &f64) -> bool { *x == 0.65 }
fn breite_std() -> f64 { 1.0 }
fn ist_breite_std(x: &f64) -> bool { *x == 1.0 }
fn hp_std() -> f64 { 80.0 }
fn ist_hp_std(x: &f64) -> bool { *x == 80.0 }
fn lp_std() -> f64 { 16_000.0 }
fn ist_lp_std(x: &f64) -> bool { *x == 16_000.0 }
fn shimmer_std() -> f64 { 0.45 }
fn ist_shimmer_std(x: &f64) -> bool { *x == 0.45 }
fn frueh_pegel_std() -> f64 { 0.0 }
fn ist_frueh_pegel_std(x: &f64) -> bool { *x == 0.0 }
fn frueh_send_std() -> f64 { 0.0 }
fn ist_frueh_send_std(x: &f64) -> bool { *x == 0.0 }
fn spaet_pegel_std() -> f64 { 1.0 }
fn ist_spaet_pegel_std(x: &f64) -> bool { *x == 1.0 }

const PRESET_STD: &str = "Saal · Konzertsaal Klassik";
fn preset_std() -> String { PRESET_STD.to_string() }
fn ist_preset_std(s: &String) -> bool { s == PRESET_STD }
fn ist_standard<T: Default + PartialEq>(x: &T) -> bool { *x == T::default() }

/// Einstellungen von OSYNTH Raumhall (OSY-124).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReverbEinstellung {
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub modus: ReverbModus,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub aera: ReverbAera,
    /// Trocken/Effekt-Mischung `0.0..=1.0`
    #[serde(default = "mix_std", skip_serializing_if = "ist_mix_std")]
    pub mix: f64,
    /// Kill-Dry („Nur Wet“) für Send-/Return-Busse
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub nur_wet: bool,
    /// Nachhallzeit T60 in Sekunden (`0.2..=30.0`)
    #[serde(default = "decay_std", skip_serializing_if = "ist_decay_std")]
    pub decay_s: f64,
    /// Vorverzögerung in Millisekunden (`0.0..=500.0`)
    #[serde(default = "predelay_std", skip_serializing_if = "ist_predelay_std")]
    pub predelay_ms: f64,
    /// Vorverzögerung zum Projekttempo synchronisieren
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub predelay_sync: bool,
    /// Notenwert für synchrones Pre-Delay
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub predelay_note: ReverbPreDelayNote,
    /// Raum-/Plattengröße (`0.25..=2.0`, 1,0 = 100 %)
    #[serde(default = "groesse_std", skip_serializing_if = "ist_groesse_std")]
    pub groesse: f64,
    /// Dichte / Eingangs- und Tank-Diffusion (`0.0..=1.0`)
    #[serde(default = "diffusion_std", skip_serializing_if = "ist_diffusion_std")]
    pub diffusion: f64,
    /// Höhen-Dämpfungs-Eckfrequenz im Hall-Tank (`500..=20000 Hz`)
    #[serde(default = "daempfung_std", skip_serializing_if = "ist_daempfung_std")]
    pub daempfung_hz: f64,
    /// Bass-Nachhallzeit-Multiplikator (`0.25..=2.5`, 1,0 = gleich wie Mitten)
    #[serde(default = "bass_std", skip_serializing_if = "ist_bass_std")]
    pub bass_mult: f64,
    /// Übergangsfrequenz zwischen Bass- und Mitten-Dämpfung (`80..=2000 Hz`)
    #[serde(default = "uebergang_std", skip_serializing_if = "ist_uebergang_std")]
    pub uebergang_hz: f64,
    /// Tank-Modulationstiefe (`0.0..=1.0`)
    #[serde(default = "mod_tiefe_std", skip_serializing_if = "ist_mod_tiefe_std")]
    pub mod_tiefe: f64,
    /// Tank-Modulationsrate in Hz (`0.05..=5.0`)
    #[serde(default = "mod_rate_std", skip_serializing_if = "ist_mod_rate_std")]
    pub mod_rate_hz: f64,
    /// Stereo-Breite des Hallsignals (`0.0..=2.0`, 1,0 = 100 %)
    #[serde(default = "breite_std", skip_serializing_if = "ist_breite_std")]
    pub breite: f64,
    /// Ausgangs-Hochpass auf dem Hallsignal (`20..=1000 Hz`)
    #[serde(default = "hp_std", skip_serializing_if = "ist_hp_std")]
    pub hp_hz: f64,
    /// Ausgangs-Tiefpass auf dem Hallsignal (`1500..=20000 Hz`)
    #[serde(default = "lp_std", skip_serializing_if = "ist_lp_std")]
    pub lp_hz: f64,
    /// Ducking-Stärke (`0.0..=1.0`; hört auf externe Sidechain oder Trockensignal)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub ducking: f64,
    /// Hall einfrieren (unendlicher stehender Klangteppich)
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub freeze: bool,
    /// Shimmer-Rückkopplungsanteil im Shimmer-Modus (`0.0..=1.0`)
    #[serde(default = "shimmer_std", skip_serializing_if = "ist_shimmer_std")]
    pub shimmer_anteil: f64,
    /// Tonhöhen-Intervall im Shimmer-Modus
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub shimmer_intervall: ReverbShimmerIntervall,
    /// Ausgangspegel in dB (`−18..=+12 dB`)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub ausgang_db: f64,
    /// Direkter Pegel der Frühreflexionen am Wet-Ausgang (`0.0..=1.0`; bei `spaet_pegel = 0` reine ER-Räume)
    #[serde(default = "frueh_pegel_std", skip_serializing_if = "ist_frueh_pegel_std")]
    pub frueh_pegel: f64,
    /// Anteil der Frühreflexionen, die in den Late-Hall-Tank eingespeist werden (`0.0..=1.0`)
    #[serde(default = "frueh_send_std", skip_serializing_if = "ist_frueh_send_std")]
    pub frueh_send: f64,
    /// Pegel der Hallfahne (Late Tail) am Wet-Ausgang (`0.0..=1.0`, Standard 100 %)
    #[serde(default = "spaet_pegel_std", skip_serializing_if = "ist_spaet_pegel_std")]
    pub spaet_pegel: f64,
    /// Zuletzt geladenes Werks-Preset (nur Anzeige; leer bei eigener Einstellung)
    #[serde(default = "preset_std", skip_serializing_if = "ist_preset_std")]
    pub preset_name: String,
}

impl Default for ReverbEinstellung {
    fn default() -> Self {
        ReverbEinstellung {
            modus: ReverbModus::Konzertsaal,
            aera: ReverbAera::Jetzt,
            mix: mix_std(),
            nur_wet: false,
            decay_s: decay_std(),
            predelay_ms: predelay_std(),
            predelay_sync: false,
            predelay_note: ReverbPreDelayNote::Sechzehntel,
            groesse: groesse_std(),
            diffusion: diffusion_std(),
            daempfung_hz: daempfung_std(),
            bass_mult: bass_std(),
            uebergang_hz: uebergang_std(),
            mod_tiefe: mod_tiefe_std(),
            mod_rate_hz: mod_rate_std(),
            breite: breite_std(),
            hp_hz: hp_std(),
            lp_hz: lp_std(),
            ducking: 0.0,
            freeze: false,
            shimmer_anteil: shimmer_std(),
            shimmer_intervall: ReverbShimmerIntervall::OktaveHoch,
            ausgang_db: 0.0,
            frueh_pegel: frueh_pegel_std(),
            frueh_send: frueh_send_std(),
            spaet_pegel: spaet_pegel_std(),
            preset_name: preset_std(),
        }
    }
}

/// Parameter-IDs von OSYNTH Raumhall (fester Vertrag für Automation & Makros).
pub mod reverb_param {
    use super::*;

    pub const MODUS: u32 = 0;
    pub const AERA: u32 = 1;
    pub const MIX: u32 = 2;
    pub const NUR_WET: u32 = 3;
    /// Nachhallzeit T60 in Millisekunden (`200..=30000 ms`, angezeigt als `0,20 s … 30,00 s`)
    pub const DECAY: u32 = 4;
    pub const PREDELAY_MS: u32 = 5;
    pub const PREDELAY_SYNC: u32 = 6;
    pub const PREDELAY_NOTE: u32 = 7;
    pub const GROESSE: u32 = 8;
    pub const DIFFUSION: u32 = 9;
    pub const DAEMPFUNG_HZ: u32 = 10;
    pub const BASS_MULT: u32 = 11;
    pub const UEBERGANG_HZ: u32 = 12;
    pub const MOD_TIEFE: u32 = 13;
    pub const MOD_RATE_HZ: u32 = 14;
    pub const BREITE: u32 = 15;
    pub const HP_HZ: u32 = 16;
    pub const LP_HZ: u32 = 17;
    pub const DUCKING: u32 = 18;
    pub const FREEZE: u32 = 19;
    pub const SHIMMER_ANTEIL: u32 = 20;
    pub const SHIMMER_INTERVALL: u32 = 21;
    pub const AUSGANG_DB: u32 = 22;
    pub const FRUEH_PEGEL: u32 = 23;
    pub const FRUEH_SEND: u32 = 24;
    pub const SPAET_PEGEL: u32 = 25;
    pub const ANZAHL: u32 = 26;

    const PREDELAY_STUETZEN: [(f64, f64); 5] = [(0.0, 0.0), (0.25, 15.0), (0.5, 50.0), (0.75, 160.0), (1.0, 500.0)];

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        Some(match id {
            MODUS => ParamBereich::auswahl(&ReverbModus::NAMEN, 0),
            AERA => ParamBereich::auswahl(&ReverbAera::NAMEN, 2),
            MIX => ParamBereich::linear(0.0, 1.0, 0.28, Prozent),
            NUR_WET => ParamBereich::schalter(false),
            DECAY => ParamBereich::log(200.0, 30_000.0, 2200.0, Ms),
            PREDELAY_MS => ParamBereich::stuetzen(&PREDELAY_STUETZEN, 18.0, Ms),
            PREDELAY_SYNC => ParamBereich::schalter(false),
            PREDELAY_NOTE => ParamBereich::auswahl(&ReverbPreDelayNote::NAMEN, 3),
            GROESSE => ParamBereich::linear(0.25, 2.0, 1.0, Prozent),
            DIFFUSION => ParamBereich::linear(0.0, 1.0, 0.78, Prozent),
            DAEMPFUNG_HZ => ParamBereich::log(500.0, 20_000.0, 6500.0, Hz),
            BASS_MULT => ParamBereich::linear(0.25, 2.5, 1.15, Prozent),
            UEBERGANG_HZ => ParamBereich::log(80.0, 2000.0, 320.0, Hz),
            MOD_TIEFE => ParamBereich::linear(0.0, 1.0, 0.35, Prozent),
            MOD_RATE_HZ => ParamBereich::log(0.05, 5.0, 0.65, Hz),
            BREITE => ParamBereich::linear(0.0, 2.0, 1.0, Prozent),
            HP_HZ => ParamBereich::log(20.0, 1000.0, 80.0, Hz),
            LP_HZ => ParamBereich::log(1500.0, 20_000.0, 16_000.0, Hz),
            DUCKING => ParamBereich::linear(0.0, 1.0, 0.0, Prozent),
            FREEZE => ParamBereich::schalter(false),
            SHIMMER_ANTEIL => ParamBereich::linear(0.0, 1.0, 0.45, Prozent),
            SHIMMER_INTERVALL => ParamBereich::auswahl(&ReverbShimmerIntervall::NAMEN, 0),
            AUSGANG_DB => ParamBereich::linear(-18.0, 12.0, 0.0, Db),
            FRUEH_PEGEL => ParamBereich::linear(0.0, 1.0, frueh_pegel_std(), Prozent),
            FRUEH_SEND => ParamBereich::linear(0.0, 1.0, frueh_send_std(), Prozent),
            SPAET_PEGEL => ParamBereich::linear(0.0, 1.0, spaet_pegel_std(), Prozent),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            MODUS => "Algorithmus",
            AERA => "Ära / Farbe",
            MIX => "Mix",
            NUR_WET => "Nur Wet",
            DECAY => "Nachhallzeit",
            PREDELAY_MS => "Pre-Delay",
            PREDELAY_SYNC => "Pre-Delay Sync",
            PREDELAY_NOTE => "Pre-Delay Notenwert",
            GROESSE => "Größe",
            DIFFUSION => "Diffusion",
            DAEMPFUNG_HZ => "Höhen-Dämpfung",
            BASS_MULT => "Bass-Multiplikator",
            UEBERGANG_HZ => "Bass-Übergang",
            MOD_TIEFE => "Modulation Tiefe",
            MOD_RATE_HZ => "Modulation Rate",
            BREITE => "Stereo-Breite",
            HP_HZ => "Ausgang Hochpass",
            LP_HZ => "Ausgang Tiefpass",
            DUCKING => "Ducking",
            FREEZE => "Freeze",
            SHIMMER_ANTEIL => "Shimmer-Anteil",
            SHIMMER_INTERVALL => "Shimmer-Intervall",
            AUSGANG_DB => "Ausgang",
            FRUEH_PEGEL => "Early Level",
            FRUEH_SEND => "Early Send",
            SPAET_PEGEL => "Late Level",
            _ => return None,
        })
    }
}

impl ReverbEinstellung {
    pub fn wert(&self, id: u32) -> Option<f64> {
        use reverb_param::*;
        Some(match id {
            MODUS => self.modus as u8 as f64,
            AERA => self.aera as u8 as f64,
            MIX => self.mix,
            NUR_WET => usize::from(self.nur_wet) as f64,
            DECAY => self.decay_s * 1000.0,
            PREDELAY_MS => self.predelay_ms,
            PREDELAY_SYNC => usize::from(self.predelay_sync) as f64,
            PREDELAY_NOTE => self.predelay_note as u8 as f64,
            GROESSE => self.groesse,
            DIFFUSION => self.diffusion,
            DAEMPFUNG_HZ => self.daempfung_hz,
            BASS_MULT => self.bass_mult,
            UEBERGANG_HZ => self.uebergang_hz,
            MOD_TIEFE => self.mod_tiefe,
            MOD_RATE_HZ => self.mod_rate_hz,
            BREITE => self.breite,
            HP_HZ => self.hp_hz,
            LP_HZ => self.lp_hz,
            DUCKING => self.ducking,
            FREEZE => usize::from(self.freeze) as f64,
            SHIMMER_ANTEIL => self.shimmer_anteil,
            SHIMMER_INTERVALL => self.shimmer_intervall as u8 as f64,
            AUSGANG_DB => self.ausgang_db,
            FRUEH_PEGEL => self.frueh_pegel,
            FRUEH_SEND => self.frueh_send,
            SPAET_PEGEL => self.spaet_pegel,
            _ => return None,
        })
    }

    pub fn setzen(&mut self, id: u32, w: f64) {
        use reverb_param::*;
        match id {
            MODUS => self.modus = ReverbModus::aus_index(w.round() as usize),
            AERA => self.aera = ReverbAera::aus_index(w.round() as usize),
            MIX => self.mix = w,
            NUR_WET => self.nur_wet = w >= 0.5,
            DECAY => self.decay_s = w / 1000.0,
            PREDELAY_MS => self.predelay_ms = w,
            PREDELAY_SYNC => self.predelay_sync = w >= 0.5,
            PREDELAY_NOTE => self.predelay_note = ReverbPreDelayNote::aus_index(w.round() as usize),
            GROESSE => self.groesse = w,
            DIFFUSION => self.diffusion = w,
            DAEMPFUNG_HZ => self.daempfung_hz = w,
            BASS_MULT => self.bass_mult = w,
            UEBERGANG_HZ => self.uebergang_hz = w,
            MOD_TIEFE => self.mod_tiefe = w,
            MOD_RATE_HZ => self.mod_rate_hz = w,
            BREITE => self.breite = w,
            HP_HZ => self.hp_hz = w,
            LP_HZ => self.lp_hz = w,
            DUCKING => self.ducking = w,
            FREEZE => self.freeze = w >= 0.5,
            SHIMMER_ANTEIL => self.shimmer_anteil = w,
            SHIMMER_INTERVALL => self.shimmer_intervall = ReverbShimmerIntervall::aus_index(w.round() as usize),
            AUSGANG_DB => self.ausgang_db = w,
            FRUEH_PEGEL => self.frueh_pegel = w,
            FRUEH_SEND => self.frueh_send = w,
            SPAET_PEGEL => self.spaet_pegel = w,
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// 33 musikalische Werks-Presets in 6 Kategorien (inkl. Dragonfly-ER-Räumen)
// ---------------------------------------------------------------------------

/// Metadaten eines Werks-Presets von OSYNTH Raumhall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReverbWerksPresetInfo {
    pub name: &'static str,
    pub gruppe: &'static str,
    pub kurz: &'static str,
}

pub const REVERB_WERKS_GRUPPEN: [&str; 6] = [
    "Plattenhall & Vocals",
    "Große Säle",
    "Räume & Drums",
    "Federhall & Vintage",
    "Shimmer & Ambient",
    "Kreativ & Freeze",
];

pub const REVERB_WERKS_PRESETS: [ReverbWerksPresetInfo; 33] = [
    // 1. Plattenhall & Vocals (6)
    ReverbWerksPresetInfo { name: "Platte · Studio Vocal Gold", gruppe: "Plattenhall & Vocals", kurz: "Studio Vocal Gold" },
    ReverbWerksPresetInfo { name: "Platte · Snare Punch 140", gruppe: "Plattenhall & Vocals", kurz: "Snare Punch 140" },
    ReverbWerksPresetInfo { name: "Platte · Seiden-Lead", gruppe: "Plattenhall & Vocals", kurz: "Seiden-Lead" },
    ReverbWerksPresetInfo { name: "Platte · Balladen-Glanz", gruppe: "Plattenhall & Vocals", kurz: "Balladen-Glanz" },
    ReverbWerksPresetInfo { name: "Platte · Dunkle Röhre", gruppe: "Plattenhall & Vocals", kurz: "Dunkle Röhre" },
    ReverbWerksPresetInfo { name: "Platte · Send-Bus 100 %", gruppe: "Plattenhall & Vocals", kurz: "Send-Bus 100 %" },
    // 2. Große Säle (6)
    ReverbWerksPresetInfo { name: "Saal · Konzertsaal Klassik", gruppe: "Große Säle", kurz: "Konzertsaal Klassik" },
    ReverbWerksPresetInfo { name: "Saal · Vintage 80s Arena", gruppe: "Große Säle", kurz: "Vintage 80s Arena" },
    ReverbWerksPresetInfo { name: "Saal · 70s Warmes Gold", gruppe: "Große Säle", kurz: "70s Warmes Gold" },
    ReverbWerksPresetInfo { name: "Saal · Kathedrale 9 s", gruppe: "Große Säle", kurz: "Kathedrale 9 s" },
    ReverbWerksPresetInfo { name: "Saal · Klavier-Bühne", gruppe: "Große Säle", kurz: "Klavier-Bühne" },
    ReverbWerksPresetInfo { name: "Saal · Orchester-Tiefgang", gruppe: "Große Säle", kurz: "Orchester-Tiefgang" },
    // 3. Räume & Drums (8 – inkl. 3 Dragonfly-inspirierter Frühreflexions-Räume)
    ReverbWerksPresetInfo { name: "Raum · Tight Drum Room", gruppe: "Räume & Drums", kurz: "Tight Drum Room" },
    ReverbWerksPresetInfo { name: "Raum · Holz-Studio", gruppe: "Räume & Drums", kurz: "Holz-Studio" },
    ReverbWerksPresetInfo { name: "Raum · Vocal Booth Intim", gruppe: "Räume & Drums", kurz: "Vocal Booth Intim" },
    ReverbWerksPresetInfo { name: "Raum · Live Percussion", gruppe: "Räume & Drums", kurz: "Live Percussion" },
    ReverbWerksPresetInfo { name: "Raum · Gitarren-Kabine", gruppe: "Räume & Drums", kurz: "Gitarren-Kabine" },
    ReverbWerksPresetInfo { name: "Raum · Reine Frühreflexionen", gruppe: "Räume & Drums", kurz: "Reine Frühreflexionen" },
    ReverbWerksPresetInfo { name: "Raum · Enge Studio-Kabine (ER)", gruppe: "Räume & Drums", kurz: "Enge Studio-Kabine (ER)" },
    ReverbWerksPresetInfo { name: "Raum · Große Bühne (ER + Luft)", gruppe: "Räume & Drums", kurz: "Große Bühne (ER + Luft)" },
    // 4. Federhall & Vintage (5)
    ReverbWerksPresetInfo { name: "Feder · Surf Drip 63", gruppe: "Federhall & Vintage", kurz: "Surf Drip 63" },
    ReverbWerksPresetInfo { name: "Feder · Dub King Tank", gruppe: "Federhall & Vintage", kurz: "Dub King Tank" },
    ReverbWerksPresetInfo { name: "Feder · Combo-Amp Warm", gruppe: "Federhall & Vintage", kurz: "Combo-Amp Warm" },
    ReverbWerksPresetInfo { name: "Feder · Psychedelic Boing", gruppe: "Federhall & Vintage", kurz: "Psychedelic Boing" },
    ReverbWerksPresetInfo { name: "Feder · Lo-Fi Feder-Send", gruppe: "Federhall & Vintage", kurz: "Lo-Fi Feder-Send" },
    // 5. Shimmer & Ambient (4)
    ReverbWerksPresetInfo { name: "Shimmer · Engelschor +12", gruppe: "Shimmer & Ambient", kurz: "Engelschor +12" },
    ReverbWerksPresetInfo { name: "Shimmer · Quinte-Himmel +7", gruppe: "Shimmer & Ambient", kurz: "Quinte-Himmel +7" },
    ReverbWerksPresetInfo { name: "Shimmer · Dunkler Abgrund −12", gruppe: "Shimmer & Ambient", kurz: "Dunkler Abgrund −12" },
    ReverbWerksPresetInfo { name: "Shimmer · Kosmos-Akkord", gruppe: "Shimmer & Ambient", kurz: "Kosmos-Akkord" },
    // 6. Kreativ & Freeze (4)
    ReverbWerksPresetInfo { name: "Kreativ · Ducking-Pop-Hall", gruppe: "Kreativ & Freeze", kurz: "Ducking-Pop-Hall" },
    ReverbWerksPresetInfo { name: "Kreativ · Tempo-Pre-Delay 1/16", gruppe: "Kreativ & Freeze", kurz: "Tempo-Pre-Delay 1/16" },
    ReverbWerksPresetInfo { name: "Kreativ · Unendliches Pad (Freeze)", gruppe: "Kreativ & Freeze", kurz: "Unendliches Pad" },
    ReverbWerksPresetInfo { name: "Kreativ · Shimmer-Eiswolke", gruppe: "Kreativ & Freeze", kurz: "Shimmer-Eiswolke" },
];

/// Baut eines der 33 Werks-Presets nach seinem Namen.
pub fn reverb_werks_preset(name: &str) -> Option<ReverbEinstellung> {
    use ReverbAera::*;
    use ReverbModus::*;
    use ReverbPreDelayNote::*;
    use ReverbShimmerIntervall::*;

    let mut e = ReverbEinstellung { preset_name: name.to_string(), ..Default::default() };
    match name {
        // 1. Plattenhall & Vocals (straffe, saubere Platte – nur dezenter ER-Hauch, 100 % Late)
        "Platte · Studio Vocal Gold" => {
            e.modus = Plattenhall; e.aera = Era1970s; e.decay_s = 1.85; e.predelay_ms = 24.0;
            e.groesse = 1.0; e.diffusion = 0.88; e.daempfung_hz = 5800.0; e.bass_mult = 1.05;
            e.uebergang_hz = 280.0; e.mod_tiefe = 0.28; e.mod_rate_hz = 0.55; e.breite = 1.15;
            e.hp_hz = 135.0; e.lp_hz = 13_500.0; e.mix = 0.26;
            e.frueh_pegel = 0.08; e.frueh_send = 0.15; e.spaet_pegel = 1.0;
        }
        "Platte · Snare Punch 140" => {
            e.modus = Plattenhall; e.aera = Era1980s; e.decay_s = 1.20; e.predelay_ms = 8.0;
            e.groesse = 0.85; e.diffusion = 0.92; e.daempfung_hz = 9200.0; e.bass_mult = 0.75;
            e.uebergang_hz = 360.0; e.mod_tiefe = 0.18; e.mod_rate_hz = 0.75; e.breite = 1.10;
            e.hp_hz = 160.0; e.lp_hz = 16_000.0; e.mix = 0.24;
            e.frueh_pegel = 0.12; e.frueh_send = 0.18; e.spaet_pegel = 1.0;
        }
        "Platte · Seiden-Lead" => {
            e.modus = Plattenhall; e.aera = Jetzt; e.decay_s = 2.40; e.predelay_ms = 36.0;
            e.groesse = 1.12; e.diffusion = 0.90; e.daempfung_hz = 8500.0; e.bass_mult = 0.90;
            e.mod_tiefe = 0.32; e.mod_rate_hz = 0.62; e.breite = 1.35;
            e.hp_hz = 180.0; e.lp_hz = 17_000.0; e.ducking = 0.28; e.mix = 0.30;
            e.frueh_pegel = 0.06; e.frueh_send = 0.15; e.spaet_pegel = 1.0;
        }
        "Platte · Balladen-Glanz" => {
            e.modus = Plattenhall; e.aera = Era1980s; e.decay_s = 3.60; e.predelay_ms = 46.0;
            e.groesse = 1.25; e.diffusion = 0.94; e.daempfung_hz = 7400.0; e.bass_mult = 1.10;
            e.mod_tiefe = 0.45; e.mod_rate_hz = 0.48; e.breite = 1.30;
            e.hp_hz = 140.0; e.lp_hz = 15_000.0; e.mix = 0.32;
            e.frueh_pegel = 0.08; e.frueh_send = 0.20; e.spaet_pegel = 1.0;
        }
        "Platte · Dunkle Röhre" => {
            e.modus = Plattenhall; e.aera = Era1970s; e.decay_s = 2.10; e.predelay_ms = 14.0;
            e.groesse = 0.95; e.diffusion = 0.85; e.daempfung_hz = 3200.0; e.bass_mult = 1.35;
            e.uebergang_hz = 340.0; e.mod_tiefe = 0.25; e.mod_rate_hz = 0.40; e.breite = 0.95;
            e.hp_hz = 95.0; e.lp_hz = 7500.0; e.mix = 0.28;
            e.frueh_pegel = 0.05; e.frueh_send = 0.15; e.spaet_pegel = 1.0;
        }
        "Platte · Send-Bus 100 %" => {
            e.modus = Plattenhall; e.aera = Era1980s; e.decay_s = 2.00; e.predelay_ms = 22.0;
            e.groesse = 1.05; e.diffusion = 0.90; e.daempfung_hz = 6800.0; e.bass_mult = 0.95;
            e.mod_tiefe = 0.30; e.mod_rate_hz = 0.60; e.breite = 1.20;
            e.hp_hz = 170.0; e.lp_hz = 14_000.0; e.nur_wet = true; e.mix = 1.0;
            e.frueh_pegel = 0.10; e.frueh_send = 0.20; e.spaet_pegel = 1.0;
        }

        // 2. Große Säle
        "Saal · Konzertsaal Klassik" => {
            e.modus = Konzertsaal; e.aera = Jetzt; e.decay_s = 2.60; e.predelay_ms = 28.0;
            e.groesse = 1.15; e.diffusion = 0.82; e.daempfung_hz = 6800.0; e.bass_mult = 1.20;
            e.uebergang_hz = 300.0; e.mod_tiefe = 0.32; e.mod_rate_hz = 0.55; e.breite = 1.10;
            e.hp_hz = 75.0; e.lp_hz = 16_500.0; e.mix = 0.28;
            e.frueh_pegel = 0.22; e.frueh_send = 0.32; e.spaet_pegel = 1.0;
        }
        "Saal · Vintage 80s Arena" => {
            e.modus = Konzertsaal; e.aera = Era1980s; e.decay_s = 4.20; e.predelay_ms = 42.0;
            e.groesse = 1.40; e.diffusion = 0.86; e.daempfung_hz = 6200.0; e.bass_mult = 1.15;
            e.mod_tiefe = 0.58; e.mod_rate_hz = 0.72; e.breite = 1.40;
            e.hp_hz = 110.0; e.lp_hz = 14_500.0; e.mix = 0.34;
            e.frueh_pegel = 0.18; e.frueh_send = 0.35; e.spaet_pegel = 1.0;
        }
        "Saal · 70s Warmes Gold" => {
            e.modus = Konzertsaal; e.aera = Era1970s; e.decay_s = 3.10; e.predelay_ms = 26.0;
            e.groesse = 1.22; e.diffusion = 0.84; e.daempfung_hz = 4200.0; e.bass_mult = 1.32;
            e.uebergang_hz = 380.0; e.mod_tiefe = 0.42; e.mod_rate_hz = 0.45; e.breite = 1.15;
            e.hp_hz = 90.0; e.lp_hz = 9500.0; e.mix = 0.30;
            e.frueh_pegel = 0.16; e.frueh_send = 0.30; e.spaet_pegel = 1.0;
        }
        "Saal · Kathedrale 9 s" => {
            e.modus = Konzertsaal; e.aera = Jetzt; e.decay_s = 9.00; e.predelay_ms = 58.0;
            e.groesse = 1.75; e.diffusion = 0.90; e.daempfung_hz = 5200.0; e.bass_mult = 1.38;
            e.uebergang_hz = 260.0; e.mod_tiefe = 0.46; e.mod_rate_hz = 0.38; e.breite = 1.48;
            e.hp_hz = 85.0; e.lp_hz = 15_000.0; e.mix = 0.38;
            e.frueh_pegel = 0.25; e.frueh_send = 0.42; e.spaet_pegel = 1.0;
        }
        "Saal · Klavier-Bühne" => {
            e.modus = Konzertsaal; e.aera = Jetzt; e.decay_s = 1.90; e.predelay_ms = 18.0;
            e.groesse = 0.96; e.diffusion = 0.74; e.daempfung_hz = 10_500.0; e.bass_mult = 1.08;
            e.mod_tiefe = 0.22; e.mod_rate_hz = 0.50; e.breite = 1.05;
            e.hp_hz = 60.0; e.lp_hz = 18_000.0; e.mix = 0.24;
            e.frueh_pegel = 0.28; e.frueh_send = 0.35; e.spaet_pegel = 0.95;
        }
        "Saal · Orchester-Tiefgang" => {
            e.modus = Konzertsaal; e.aera = Era1980s; e.decay_s = 3.40; e.predelay_ms = 34.0;
            e.groesse = 1.35; e.diffusion = 0.80; e.daempfung_hz = 5800.0; e.bass_mult = 1.28;
            e.uebergang_hz = 290.0; e.mod_tiefe = 0.34; e.mod_rate_hz = 0.42; e.breite = 1.25;
            e.hp_hz = 55.0; e.lp_hz = 15_000.0; e.mix = 0.30;
            e.frueh_pegel = 0.26; e.frueh_send = 0.40; e.spaet_pegel = 1.0;
        }

        // 3. Räume & Drums (inkl. Dragonfly-inspirierter Frühreflexions-Räume)
        "Raum · Tight Drum Room" => {
            e.modus = Raum; e.aera = Era1980s; e.decay_s = 0.55; e.predelay_ms = 4.0;
            e.groesse = 0.72; e.diffusion = 0.58; e.daempfung_hz = 8200.0; e.bass_mult = 0.85;
            e.uebergang_hz = 250.0; e.mod_tiefe = 0.12; e.mod_rate_hz = 0.60; e.breite = 1.00;
            e.hp_hz = 90.0; e.lp_hz = 14_000.0; e.mix = 0.22;
            e.frueh_pegel = 0.55; e.frueh_send = 0.52; e.spaet_pegel = 0.85;
        }
        "Raum · Holz-Studio" => {
            e.modus = Raum; e.aera = Era1970s; e.decay_s = 0.85; e.predelay_ms = 10.0;
            e.groesse = 0.90; e.diffusion = 0.65; e.daempfung_hz = 5000.0; e.bass_mult = 1.10;
            e.uebergang_hz = 320.0; e.mod_tiefe = 0.15; e.mod_rate_hz = 0.45; e.breite = 1.05;
            e.hp_hz = 80.0; e.lp_hz = 10_500.0; e.mix = 0.25;
            e.frueh_pegel = 0.58; e.frueh_send = 0.55; e.spaet_pegel = 0.85;
        }
        "Raum · Vocal Booth Intim" => {
            e.modus = Raum; e.aera = Jetzt; e.decay_s = 0.42; e.predelay_ms = 6.0;
            e.groesse = 0.55; e.diffusion = 0.52; e.daempfung_hz = 6400.0; e.bass_mult = 0.80;
            e.mod_tiefe = 0.08; e.mod_rate_hz = 0.50; e.breite = 0.85;
            e.hp_hz = 140.0; e.lp_hz = 12_000.0; e.mix = 0.18;
            e.frueh_pegel = 0.62; e.frueh_send = 0.48; e.spaet_pegel = 0.72;
        }
        "Raum · Live Percussion" => {
            e.modus = Raum; e.aera = Jetzt; e.decay_s = 1.15; e.predelay_ms = 12.0;
            e.groesse = 1.08; e.diffusion = 0.68; e.daempfung_hz = 11_000.0; e.bass_mult = 0.78;
            e.mod_tiefe = 0.18; e.mod_rate_hz = 0.70; e.breite = 1.18;
            e.hp_hz = 120.0; e.lp_hz = 17_500.0; e.mix = 0.26;
            e.frueh_pegel = 0.52; e.frueh_send = 0.58; e.spaet_pegel = 0.88;
        }
        "Raum · Gitarren-Kabine" => {
            e.modus = Raum; e.aera = Era1970s; e.decay_s = 0.65; e.predelay_ms = 3.0;
            e.groesse = 0.62; e.diffusion = 0.60; e.daempfung_hz = 4600.0; e.bass_mult = 1.05;
            e.mod_tiefe = 0.10; e.mod_rate_hz = 0.40; e.breite = 0.90;
            e.hp_hz = 100.0; e.lp_hz = 8500.0; e.mix = 0.22;
            e.frueh_pegel = 0.60; e.frueh_send = 0.50; e.spaet_pegel = 0.78;
        }
        "Raum · Reine Frühreflexionen" => {
            e.modus = Raum; e.aera = Jetzt; e.decay_s = 0.45; e.predelay_ms = 2.0;
            e.groesse = 0.95; e.diffusion = 0.55; e.daempfung_hz = 9500.0; e.bass_mult = 0.90;
            e.mod_tiefe = 0.0; e.mod_rate_hz = 0.50; e.breite = 1.15;
            e.hp_hz = 95.0; e.lp_hz = 15_500.0; e.mix = 0.30;
            e.frueh_pegel = 1.0; e.frueh_send = 0.0; e.spaet_pegel = 0.0;
        }
        "Raum · Enge Studio-Kabine (ER)" => {
            e.modus = Raum; e.aera = Era1970s; e.decay_s = 0.35; e.predelay_ms = 1.0;
            e.groesse = 0.52; e.diffusion = 0.48; e.daempfung_hz = 5400.0; e.bass_mult = 0.95;
            e.mod_tiefe = 0.05; e.mod_rate_hz = 0.45; e.breite = 0.92;
            e.hp_hz = 110.0; e.lp_hz = 11_000.0; e.mix = 0.26;
            e.frueh_pegel = 0.95; e.frueh_send = 0.25; e.spaet_pegel = 0.15;
        }
        "Raum · Große Bühne (ER + Luft)" => {
            e.modus = Konzertsaal; e.aera = Jetzt; e.decay_s = 1.45; e.predelay_ms = 8.0;
            e.groesse = 1.38; e.diffusion = 0.72; e.daempfung_hz = 8800.0; e.bass_mult = 1.05;
            e.mod_tiefe = 0.20; e.mod_rate_hz = 0.52; e.breite = 1.25;
            e.hp_hz = 80.0; e.lp_hz = 16_500.0; e.mix = 0.28;
            e.frueh_pegel = 0.80; e.frueh_send = 0.68; e.spaet_pegel = 0.55;
        }

        // 4. Federhall & Vintage (reiner Federtank ohne Wand-ER, damit der Drip/Boing glasklar bleibt)
        "Feder · Surf Drip 63" => {
            e.modus = Federhall; e.aera = Era1970s; e.decay_s = 2.50; e.predelay_ms = 0.0;
            e.groesse = 1.05; e.diffusion = 0.78; e.daempfung_hz = 6400.0; e.bass_mult = 0.82;
            e.uebergang_hz = 380.0; e.mod_tiefe = 0.26; e.mod_rate_hz = 0.80; e.breite = 1.05;
            e.hp_hz = 120.0; e.lp_hz = 8200.0; e.mix = 0.34;
            e.frueh_pegel = 0.0; e.frueh_send = 0.0; e.spaet_pegel = 1.0;
        }
        "Feder · Dub King Tank" => {
            e.modus = Federhall; e.aera = Era1970s; e.decay_s = 4.00; e.predelay_ms = 16.0;
            e.groesse = 1.25; e.diffusion = 0.84; e.daempfung_hz = 3600.0; e.bass_mult = 1.15;
            e.uebergang_hz = 320.0; e.mod_tiefe = 0.38; e.mod_rate_hz = 0.52; e.breite = 1.20;
            e.hp_hz = 135.0; e.lp_hz = 5600.0; e.mix = 0.40;
            e.frueh_pegel = 0.0; e.frueh_send = 0.0; e.spaet_pegel = 1.0;
        }
        "Feder · Combo-Amp Warm" => {
            e.modus = Federhall; e.aera = Era1970s; e.decay_s = 1.45; e.predelay_ms = 2.0;
            e.groesse = 0.85; e.diffusion = 0.72; e.daempfung_hz = 4800.0; e.bass_mult = 0.92;
            e.mod_tiefe = 0.18; e.mod_rate_hz = 0.65; e.breite = 0.80;
            e.hp_hz = 110.0; e.lp_hz = 6800.0; e.mix = 0.26;
            e.frueh_pegel = 0.08; e.frueh_send = 0.0; e.spaet_pegel = 1.0;
        }
        "Feder · Psychedelic Boing" => {
            e.modus = Federhall; e.aera = Era1980s; e.decay_s = 3.20; e.predelay_ms = 12.0;
            e.groesse = 1.35; e.diffusion = 0.92; e.daempfung_hz = 7500.0; e.bass_mult = 1.00;
            e.mod_tiefe = 0.62; e.mod_rate_hz = 1.15; e.breite = 1.45;
            e.hp_hz = 100.0; e.lp_hz = 10_500.0; e.mix = 0.38;
            e.frueh_pegel = 0.0; e.frueh_send = 0.0; e.spaet_pegel = 1.0;
        }
        "Feder · Lo-Fi Feder-Send" => {
            e.modus = Federhall; e.aera = Era1970s; e.decay_s = 2.80; e.predelay_ms = 8.0;
            e.groesse = 1.10; e.diffusion = 0.80; e.daempfung_hz = 3400.0; e.bass_mult = 0.88;
            e.mod_tiefe = 0.30; e.mod_rate_hz = 0.60; e.breite = 1.10;
            e.hp_hz = 180.0; e.lp_hz = 5500.0; e.nur_wet = true; e.mix = 1.0;
            e.frueh_pegel = 0.0; e.frueh_send = 0.0; e.spaet_pegel = 1.0;
        }

        // 5. Shimmer & Ambient
        "Shimmer · Engelschor +12" => {
            e.modus = Shimmer; e.aera = Jetzt; e.decay_s = 6.50; e.predelay_ms = 35.0;
            e.groesse = 1.45; e.diffusion = 0.88; e.daempfung_hz = 6800.0; e.bass_mult = 1.15;
            e.mod_tiefe = 0.48; e.mod_rate_hz = 0.45; e.breite = 1.42;
            e.hp_hz = 120.0; e.lp_hz = 14_000.0; e.shimmer_anteil = 0.55; e.shimmer_intervall = OktaveHoch;
            e.mix = 0.42; e.frueh_pegel = 0.10; e.frueh_send = 0.25; e.spaet_pegel = 1.0;
        }
        "Shimmer · Quinte-Himmel +7" => {
            e.modus = Shimmer; e.aera = Era1980s; e.decay_s = 5.20; e.predelay_ms = 30.0;
            e.groesse = 1.32; e.diffusion = 0.86; e.daempfung_hz = 5800.0; e.bass_mult = 1.10;
            e.mod_tiefe = 0.42; e.mod_rate_hz = 0.52; e.breite = 1.35;
            e.hp_hz = 110.0; e.lp_hz = 13_000.0; e.shimmer_anteil = 0.48; e.shimmer_intervall = QuinteHoch;
            e.mix = 0.38; e.frueh_pegel = 0.10; e.frueh_send = 0.25; e.spaet_pegel = 1.0;
        }
        "Shimmer · Dunkler Abgrund −12" => {
            e.modus = Shimmer; e.aera = Era1970s; e.decay_s = 5.80; e.predelay_ms = 24.0;
            e.groesse = 1.50; e.diffusion = 0.85; e.daempfung_hz = 3800.0; e.bass_mult = 1.40;
            e.uebergang_hz = 350.0; e.mod_tiefe = 0.38; e.mod_rate_hz = 0.36; e.breite = 1.30;
            e.hp_hz = 45.0; e.lp_hz = 9500.0; e.shimmer_anteil = 0.45; e.shimmer_intervall = OktaveTief;
            e.mix = 0.40; e.frueh_pegel = 0.08; e.frueh_send = 0.25; e.spaet_pegel = 1.0;
        }
        "Shimmer · Kosmos-Akkord" => {
            e.modus = Shimmer; e.aera = Jetzt; e.decay_s = 10.50; e.predelay_ms = 48.0;
            e.groesse = 1.75; e.diffusion = 0.92; e.daempfung_hz = 6200.0; e.bass_mult = 1.25;
            e.mod_tiefe = 0.54; e.mod_rate_hz = 0.34; e.breite = 1.55;
            e.hp_hz = 100.0; e.lp_hz = 14_500.0; e.shimmer_anteil = 0.60; e.shimmer_intervall = Akkord;
            e.mix = 0.46; e.frueh_pegel = 0.10; e.frueh_send = 0.30; e.spaet_pegel = 1.0;
        }

        // 6. Kreativ & Freeze
        "Kreativ · Ducking-Pop-Hall" => {
            e.modus = Konzertsaal; e.aera = Jetzt; e.decay_s = 3.80; e.predelay_ms = 36.0;
            e.groesse = 1.28; e.diffusion = 0.84; e.daempfung_hz = 7200.0; e.bass_mult = 1.05;
            e.mod_tiefe = 0.36; e.mod_rate_hz = 0.62; e.breite = 1.35;
            e.hp_hz = 150.0; e.lp_hz = 15_000.0; e.ducking = 0.65; e.mix = 0.38;
            e.frueh_pegel = 0.14; e.frueh_send = 0.25; e.spaet_pegel = 1.0;
        }
        "Kreativ · Tempo-Pre-Delay 1/16" => {
            e.modus = Plattenhall; e.aera = Era1980s; e.decay_s = 2.20;
            e.predelay_sync = true; e.predelay_note = Sechzehntel;
            e.groesse = 1.05; e.diffusion = 0.88; e.daempfung_hz = 7000.0; e.bass_mult = 0.95;
            e.mod_tiefe = 0.30; e.mod_rate_hz = 0.58; e.breite = 1.25;
            e.hp_hz = 160.0; e.lp_hz = 14_500.0; e.ducking = 0.35; e.mix = 0.30;
            e.frueh_pegel = 0.10; e.frueh_send = 0.20; e.spaet_pegel = 1.0;
        }
        "Kreativ · Unendliches Pad (Freeze)" => {
            e.modus = Konzertsaal; e.aera = Jetzt; e.decay_s = 12.00; e.predelay_ms = 20.0;
            e.groesse = 1.55; e.diffusion = 0.92; e.daempfung_hz = 7500.0; e.bass_mult = 1.15;
            e.mod_tiefe = 0.46; e.mod_rate_hz = 0.40; e.breite = 1.45;
            e.hp_hz = 90.0; e.lp_hz = 15_000.0; e.freeze = true; e.mix = 0.50;
            e.frueh_pegel = 0.08; e.frueh_send = 0.35; e.spaet_pegel = 1.0;
        }
        "Kreativ · Shimmer-Eiswolke" => {
            e.modus = Shimmer; e.aera = Jetzt; e.decay_s = 18.00; e.predelay_ms = 40.0;
            e.groesse = 1.70; e.diffusion = 0.94; e.daempfung_hz = 6400.0; e.bass_mult = 1.20;
            e.mod_tiefe = 0.50; e.mod_rate_hz = 0.32; e.breite = 1.55;
            e.hp_hz = 130.0; e.lp_hz = 14_000.0; e.freeze = true;
            e.shimmer_anteil = 0.42; e.shimmer_intervall = OktaveHoch; e.mix = 0.52;
            e.frueh_pegel = 0.06; e.frueh_send = 0.30; e.spaet_pegel = 1.0;
        }
        _ => return None,
    }
    Some(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_werks_presets_gueltig_und_in_bereichen() {
        assert_eq!(REVERB_WERKS_PRESETS.len(), 33);
        assert_eq!(REVERB_WERKS_GRUPPEN.len(), 6);
        for info in REVERB_WERKS_PRESETS {
            assert!(REVERB_WERKS_GRUPPEN.contains(&info.gruppe), "Unbekannte Gruppe {}", info.gruppe);
            let p = reverb_werks_preset(info.name).unwrap_or_else(|| panic!("Preset fehlt: {}", info.name));
            assert_eq!(p.preset_name, info.name);
            for id in 0..reverb_param::ANZAHL {
                let w = p.wert(id).unwrap();
                let b = reverb_param::bereich(id).unwrap();
                assert!(w >= b.min - 1e-9 && w <= b.max + 1e-9, "{}: Param {id} = {w} außerhalb {:?}..={:?}", info.name, b.min, b.max);
            }
        }
        // Mindestens ein Preset je Hall-Topologie vorhanden + mindestens ein reines Early-Reflections-Preset
        for m in ReverbModus::ALLE {
            assert!(REVERB_WERKS_PRESETS.iter().any(|p| reverb_werks_preset(p.name).unwrap().modus == m));
        }
        let rein_er = reverb_werks_preset("Raum · Reine Frühreflexionen").unwrap();
        assert_eq!(rein_er.frueh_pegel, 1.0);
        assert_eq!(rein_er.spaet_pegel, 0.0);
    }

    #[test]
    fn rueckwaertskompatibel_ohne_early_late_felder() {
        // Älteres Projekt-JSON ohne frueh_pegel / frueh_send / spaet_pegel lädt mit sauberen Defaults
        let alt_json = r#"{"modus":"plattenhall","aera":"era1970s","decay_s":1.85,"mix":0.26}"#;
        let e: ReverbEinstellung = serde_json::from_str(alt_json).unwrap();
        assert_eq!(e.modus, ReverbModus::Plattenhall);
        assert_eq!(e.aera, ReverbAera::Era1970s);
        assert_eq!(e.frueh_pegel, frueh_pegel_std());
        assert_eq!(e.frueh_send, frueh_send_std());
        assert_eq!(e.spaet_pegel, 1.0);
    }
}
