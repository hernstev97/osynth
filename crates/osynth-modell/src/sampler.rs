//! OSYNTH Sampler (OSY-99): Einstellungen und Parameterbereiche als reine Daten.
//!
//! Vorbild für Aufbau und Bedienung ist der Quick Sampler aus Logic Pro
//! (Recherche: `docs/sampler-recherche.md`). Alle Namen sind eigene OSYNTH-Namen.
//! Jede automatisierbare Einstellung trägt eine feste Parameter-ID (`sampler_param`).
use crate::SampleVerweis;
use crate::geraete::{ParamBereich, ParamEinheit, ParamSkala};
use serde::{Deserialize, Serialize};

/// `Plugin::plugin_id` des OSYNTH Samplers.
pub const SAMPLER_KENNUNG: &str = "osynth.sampler";

/// Anzahl der frei belegbaren Zeilen in der Mod-Matrix.
pub const SAMPLER_MOD_SLOTS: usize = 8;

/// Höchste Stimmenzahl einer Sampler-Instanz (fester Pool im Audio-Thread).
pub const SAMPLER_MAX_STIMMEN: usize = 64;

/// Betriebsmodus des Samplers (Kopfzeile).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SamplerModus {
    #[default]
    Classic,
    OneShot,
    Slice,
    Recorder,
}

impl SamplerModus {
    pub const ALLE: [SamplerModus; 4] = [SamplerModus::Classic, SamplerModus::OneShot, SamplerModus::Slice, SamplerModus::Recorder];
    pub const NAMEN: [&'static str; 4] = ["Classic", "One Shot", "Slice", "Recorder"];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Self::Classic)
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// Wie das Sample geladen wurde (Original oder Optimiert).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportArt {
    #[default]
    Original,
    Optimiert,
}

/// Wiedergaberichtung des Samples.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WiedergabeRichtung {
    #[default]
    Vorwaerts,
    Rueckwaerts,
}

impl WiedergabeRichtung {
    pub const NAMEN: [&'static str; 2] = ["Vorwärts", "Rückwärts"];
    pub fn aus_index(i: usize) -> Self {
        if i == 1 { Self::Rueckwaerts } else { Self::Vorwaerts }
    }
}

/// Loop-Modus im Classic-Betrieb.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoopModus {
    #[default]
    Aus,
    Vorwaerts,
    Rueckwaerts,
    /// Vorwärts und rückwärts abwechselnd (Ping-Pong)
    Wechselnd,
    /// Vorwärts-Loop beim Halten; nach Loslassen läuft der Rest bis Sample-Ende aus
    Ausklang,
}

impl LoopModus {
    pub const ALLE: [LoopModus; 5] = [LoopModus::Aus, LoopModus::Vorwaerts, LoopModus::Rueckwaerts, LoopModus::Wechselnd, LoopModus::Ausklang];
    pub const NAMEN: [&'static str; 5] = ["Aus", "Vorwärts", "Rückwärts", "Ping-Pong", "Ausklang"];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Self::Aus)
    }
}

/// Flex-Geschwindigkeitsfaktor relativ zum Tempo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlexSpeed {
    Achtel,
    Viertel,
    Halb,
    #[default]
    Eins,
    Zwei,
    Vier,
    Acht,
}

impl FlexSpeed {
    pub const ALLE: [FlexSpeed; 7] = [FlexSpeed::Achtel, FlexSpeed::Viertel, FlexSpeed::Halb, FlexSpeed::Eins, FlexSpeed::Zwei, FlexSpeed::Vier, FlexSpeed::Acht];
    pub const NAMEN: [&'static str; 7] = ["1/8", "1/4", "1/2", "1", "2", "4", "8"];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Self::Eins)
    }

    /// Abspielgeschwindigkeits-Faktor (2.0 = doppelt so schnell, halbe Dauer).
    pub fn faktor(self) -> f64 {
        match self {
            FlexSpeed::Achtel => 0.125,
            FlexSpeed::Viertel => 0.25,
            FlexSpeed::Halb => 0.5,
            FlexSpeed::Eins => 1.0,
            FlexSpeed::Zwei => 2.0,
            FlexSpeed::Vier => 4.0,
            FlexSpeed::Acht => 8.0,
        }
    }
}

/// Wie Slice-Marker erzeugt werden.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SliceArt {
    #[default]
    Transienten,
    Raster,
    Gleich,
    Manuell,
}

impl SliceArt {
    pub const ALLE: [SliceArt; 4] = [SliceArt::Transienten, SliceArt::Raster, SliceArt::Gleich, SliceArt::Manuell];
    pub const NAMEN: [&'static str; 4] = ["Transienten", "Raster", "Gleich groß", "Manuell"];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Self::Transienten)
    }
}

/// Musikalische Teilung im Slice-Modus „Raster“.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SliceRaster {
    Ganze,
    Halbe,
    Viertel,
    ViertelTriole,
    #[default]
    Achtel,
    AchtelTriole,
    Sechzehntel,
    SechzehntelTriole,
    Zweiunddreissigstel,
    ZweiunddreissigstelTriole,
}

impl SliceRaster {
    pub const ALLE: [SliceRaster; 10] = [
        Self::Ganze,
        Self::Halbe,
        Self::Viertel,
        Self::ViertelTriole,
        Self::Achtel,
        Self::AchtelTriole,
        Self::Sechzehntel,
        Self::SechzehntelTriole,
        Self::Zweiunddreissigstel,
        Self::ZweiunddreissigstelTriole,
    ];
    pub const NAMEN: [&'static str; 10] = ["1/1", "1/2", "1/4", "1/4 T", "1/8", "1/8 T", "1/16", "1/16 T", "1/32", "1/32 T"];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Self::Achtel)
    }

    /// Dauer einer Teilung in Viertelschlägen.
    pub fn schlaege(self) -> f64 {
        match self {
            Self::Ganze => 4.0,
            Self::Halbe => 2.0,
            Self::Viertel => 1.0,
            Self::ViertelTriole => 2.0 / 3.0,
            Self::Achtel => 0.5,
            Self::AchtelTriole => 1.0 / 3.0,
            Self::Sechzehntel => 0.25,
            Self::SechzehntelTriole => 1.0 / 6.0,
            Self::Zweiunddreissigstel => 0.125,
            Self::ZweiunddreissigstelTriole => 1.0 / 12.0,
        }
    }
}

/// Einrasten beim Ziehen von Markern in der Wellenform.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapModus {
    #[default]
    Aus,
    Nulldurchgang,
    Transiente,
    Raster,
    Alle,
}

impl SnapModus {
    pub const ALLE: [SnapModus; 5] = [Self::Aus, Self::Nulldurchgang, Self::Transiente, Self::Raster, Self::Alle];
    pub const NAMEN: [&'static str; 5] = ["Aus", "Nulldurchgang", "Transiente", "Raster", "Alle"];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Self::Aus)
    }
}

/// Startverhalten im Recorder-Modus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AufnahmeStart {
    #[default]
    Sofort,
    Schwellwert,
}

impl AufnahmeStart {
    pub const NAMEN: [&'static str; 2] = ["Sofort", "Ab Schwellwert"];
    pub fn aus_index(i: usize) -> Self {
        if i == 1 { Self::Schwellwert } else { Self::Sofort }
    }
}

/// Filtertyp und -charakter des Samplers (12 Modelle).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SamplerFilterTyp {
    #[default]
    Lp12Sanft,
    Lp24Warm,
    Lp24Fett,
    Lp12Klar,
    Lp24Kantig,
    Lp12Rau,
    Hp12Klar,
    Hp24Kantig,
    Bp12Sanft,
    Bp24Kantig,
    Notch12,
    Peak12,
}

impl SamplerFilterTyp {
    pub const ALLE: [SamplerFilterTyp; 12] = [
        Self::Lp12Sanft,
        Self::Lp24Warm,
        Self::Lp24Fett,
        Self::Lp12Klar,
        Self::Lp24Kantig,
        Self::Lp12Rau,
        Self::Hp12Klar,
        Self::Hp24Kantig,
        Self::Bp12Sanft,
        Self::Bp24Kantig,
        Self::Notch12,
        Self::Peak12,
    ];
    pub const NAMEN: [&'static str; 12] = [
        "LP 12 dB Sanft",
        "LP 24 dB Warm",
        "LP 24 dB Fett",
        "LP 12 dB Klar",
        "LP 24 dB Kantig",
        "LP 12 dB Rau",
        "HP 12 dB Klar",
        "HP 24 dB Kantig",
        "BP 12 dB Sanft",
        "BP 24 dB Kantig",
        "Notch 12 dB",
        "Peak 12 dB",
    ];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Self::Lp12Sanft)
    }

    pub fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }
}

/// Polyphonie- und Mono-/Legato-Wahl.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolyphonieWahl {
    Mono,
    Legato,
    Stimmen2,
    Stimmen4,
    Stimmen6,
    Stimmen8,
    Stimmen12,
    #[default]
    Stimmen16,
    Stimmen24,
    Stimmen32,
    Stimmen64,
}

impl PolyphonieWahl {
    pub const ALLE: [PolyphonieWahl; 11] = [
        Self::Mono,
        Self::Legato,
        Self::Stimmen2,
        Self::Stimmen4,
        Self::Stimmen6,
        Self::Stimmen8,
        Self::Stimmen12,
        Self::Stimmen16,
        Self::Stimmen24,
        Self::Stimmen32,
        Self::Stimmen64,
    ];
    pub const NAMEN: [&'static str; 11] = ["Mono", "Legato", "2", "4", "6", "8", "12", "16", "24", "32", "64"];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Self::Stimmen16)
    }

    pub fn max_stimmen(self) -> usize {
        match self {
            Self::Mono | Self::Legato => 1,
            Self::Stimmen2 => 2,
            Self::Stimmen4 => 4,
            Self::Stimmen6 => 6,
            Self::Stimmen8 => 8,
            Self::Stimmen12 => 12,
            Self::Stimmen16 => 16,
            Self::Stimmen24 => 24,
            Self::Stimmen32 => 32,
            Self::Stimmen64 => 64,
        }
    }

    pub fn ist_legato(self) -> bool {
        self == Self::Legato
    }

    pub fn ist_mono(self) -> bool {
        matches!(self, Self::Mono | Self::Legato)
    }
}

/// Hüllkurven-Form (AD, AR, AHD, ADSR, AHDSR).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HuellkurvenModus {
    Ad,
    Ar,
    Ahd,
    #[default]
    Adsr,
    Ahdsr,
}

impl HuellkurvenModus {
    pub const ALLE: [HuellkurvenModus; 5] = [Self::Ad, Self::Ar, Self::Ahd, Self::Adsr, Self::Ahdsr];
    pub const NAMEN: [&'static str; 5] = ["AD", "AR", "AHD", "ADSR", "AHDSR"];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Self::Adsr)
    }

    pub fn hat_hold(self) -> bool {
        matches!(self, Self::Ahd | Self::Ahdsr)
    }

    pub fn hat_decay(self) -> bool {
        !matches!(self, Self::Ar)
    }

    pub fn hat_sustain(self) -> bool {
        matches!(self, Self::Adsr | Self::Ahdsr)
    }

    pub fn hat_release(self) -> bool {
        matches!(self, Self::Ar | Self::Adsr | Self::Ahdsr)
    }
}

/// Wellenform eines LFO.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LfoWelle {
    #[default]
    Sinus,
    Dreieck,
    SaegeAuf,
    SaegeAb,
    Rechteck,
    Zufall,
    ZufallWeich,
}

impl LfoWelle {
    pub const ALLE: [LfoWelle; 7] = [
        Self::Sinus,
        Self::Dreieck,
        Self::SaegeAuf,
        Self::SaegeAb,
        Self::Rechteck,
        Self::Zufall,
        Self::ZufallWeich,
    ];
    pub const NAMEN: [&'static str; 7] = ["Sinus", "Dreieck", "Säge auf", "Säge ab", "Rechteck", "Zufall", "Zufall weich"];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Self::Sinus)
    }
}

/// LFO Poly- oder Mono-Betrieb.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LfoModus {
    #[default]
    Poly,
    Mono,
}

impl LfoModus {
    pub const NAMEN: [&'static str; 2] = ["Poly", "Mono"];
    pub fn aus_index(i: usize) -> Self {
        if i == 1 { Self::Mono } else { Self::Poly }
    }
}

/// Tempo-synchronisierte LFO-Raten.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LfoSyncRate {
    Takte8,
    Takte4,
    Takte2,
    Ganze,
    HalbePunktiert,
    Halbe,
    HalbeTriole,
    ViertelPunktiert,
    #[default]
    Viertel,
    ViertelTriole,
    AchtelPunktiert,
    Achtel,
    AchtelTriole,
    SechzehntelPunktiert,
    Sechzehntel,
    SechzehntelTriole,
    Zweiunddreissigstel,
}

impl LfoSyncRate {
    pub const ALLE: [LfoSyncRate; 17] = [
        Self::Takte8,
        Self::Takte4,
        Self::Takte2,
        Self::Ganze,
        Self::HalbePunktiert,
        Self::Halbe,
        Self::HalbeTriole,
        Self::ViertelPunktiert,
        Self::Viertel,
        Self::ViertelTriole,
        Self::AchtelPunktiert,
        Self::Achtel,
        Self::AchtelTriole,
        Self::SechzehntelPunktiert,
        Self::Sechzehntel,
        Self::SechzehntelTriole,
        Self::Zweiunddreissigstel,
    ];
    pub const NAMEN: [&'static str; 17] = [
        "8/1", "4/1", "2/1", "1/1", "1/2.", "1/2", "1/2T", "1/4.", "1/4", "1/4T", "1/8.", "1/8", "1/8T", "1/16.", "1/16", "1/16T", "1/32",
    ];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Self::Viertel)
    }

    /// Zyklusdauer in Viertelschlägen.
    pub fn schlaege(self) -> f64 {
        match self {
            Self::Takte8 => 32.0,
            Self::Takte4 => 16.0,
            Self::Takte2 => 8.0,
            Self::Ganze => 4.0,
            Self::HalbePunktiert => 3.0,
            Self::Halbe => 2.0,
            Self::HalbeTriole => 4.0 / 3.0,
            Self::ViertelPunktiert => 1.5,
            Self::Viertel => 1.0,
            Self::ViertelTriole => 2.0 / 3.0,
            Self::AchtelPunktiert => 0.75,
            Self::Achtel => 0.5,
            Self::AchtelTriole => 1.0 / 3.0,
            Self::SechzehntelPunktiert => 0.375,
            Self::Sechzehntel => 0.25,
            Self::SechzehntelTriole => 1.0 / 6.0,
            Self::Zweiunddreissigstel => 0.125,
        }
    }

    pub fn frequenz_hz(self, bpm: f64) -> f64 {
        let b = if bpm.is_finite() && bpm > 1.0 { bpm } else { 120.0 };
        (b / 60.0) / self.schlaege()
    }
}

/// Modulationsquelle (für LFO-Via und Mod-Matrix).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModQuelle {
    #[default]
    Aus,
    Lfo1,
    Lfo2,
    PitchEnv,
    FilterEnv,
    AmpEnv,
    Anschlag,
    AnschlagInv,
    Tonhoehe,
    Pitchbend,
    Modwheel,
    Aftertouch,
    Expression,
    Zufall,
    Max,
}

impl ModQuelle {
    pub const ALLE: [ModQuelle; 15] = [
        Self::Aus,
        Self::Lfo1,
        Self::Lfo2,
        Self::PitchEnv,
        Self::FilterEnv,
        Self::AmpEnv,
        Self::Anschlag,
        Self::AnschlagInv,
        Self::Tonhoehe,
        Self::Pitchbend,
        Self::Modwheel,
        Self::Aftertouch,
        Self::Expression,
        Self::Zufall,
        Self::Max,
    ];
    pub const NAMEN: [&'static str; 15] = [
        "—",
        "LFO 1",
        "LFO 2",
        "Pitch-Hüllk.",
        "Filter-Hüllk.",
        "Amp-Hüllk.",
        "Anschlag",
        "Anschlag inv.",
        "Tonhöhe",
        "Pitchbend",
        "Modwheel",
        "Aftertouch",
        "Expression",
        "Zufall",
        "Maximum",
    ];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Self::Aus)
    }
}

/// Modulationsziel (für LFO 1/2 und Mod-Matrix).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModZiel {
    #[default]
    Aus,
    Pitch,
    PitchFein,
    FilterCutoff,
    FilterReso,
    FilterDrive,
    AmpPegel,
    AmpPan,
    SampleStart,
    SampleEnde,
    LoopStart,
    LoopLaenge,
    LoopPosition,
    Lfo1Rate,
    Lfo2Rate,
    Lfo1Tiefe,
    Lfo2Tiefe,
}

impl ModZiel {
    pub const ALLE: [ModZiel; 17] = [
        Self::Aus,
        Self::Pitch,
        Self::PitchFein,
        Self::FilterCutoff,
        Self::FilterReso,
        Self::FilterDrive,
        Self::AmpPegel,
        Self::AmpPan,
        Self::SampleStart,
        Self::SampleEnde,
        Self::LoopStart,
        Self::LoopLaenge,
        Self::LoopPosition,
        Self::Lfo1Rate,
        Self::Lfo2Rate,
        Self::Lfo1Tiefe,
        Self::Lfo2Tiefe,
    ];
    pub const NAMEN: [&'static str; 17] = [
        "—",
        "Pitch",
        "Pitch Fein",
        "Filter Cutoff",
        "Filter Reso",
        "Filter Drive",
        "Amp Lautstärke",
        "Amp Pan",
        "Sample Start",
        "Sample Ende",
        "Loop Start",
        "Loop Länge",
        "Loop Position",
        "LFO 1 Rate",
        "LFO 2 Rate",
        "LFO 1 Tiefe",
        "LFO 2 Tiefe",
    ];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(Self::Aus)
    }
}

/// Hüllkurven-Einstellungen (Pitch, Filter, Amp).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SamplerHuellkurve {
    #[serde(default)]
    pub modus: HuellkurvenModus,
    #[serde(default)]
    pub attack_ms: f64,
    #[serde(default)]
    pub hold_ms: f64,
    #[serde(default)]
    pub decay_ms: f64,
    #[serde(default = "eins")]
    pub sustain: f64,
    #[serde(default)]
    pub release_ms: f64,
    /// Pitch/Filter: 0…1 (Anteil); Amp: 0…48 (dB Dynamikumfang)
    #[serde(default)]
    pub vel: f64,
    /// Krümmung −1 (konkav) … 0 (linear) … +1 (konvex)
    #[serde(default)]
    pub attack_kurve: f64,
    #[serde(default = "kurve_std")]
    pub decay_kurve: f64,
    #[serde(default = "kurve_std")]
    pub release_kurve: f64,
}

fn eins() -> f64 {
    1.0
}

fn wahr() -> bool {
    true
}

fn kurve_std() -> f64 {
    -0.5
}

impl Default for SamplerHuellkurve {
    fn default() -> Self {
        Self::amp_standard()
    }
}

impl SamplerHuellkurve {
    pub fn pitch_standard() -> Self {
        SamplerHuellkurve {
            modus: HuellkurvenModus::Ad,
            attack_ms: 0.0,
            hold_ms: 0.0,
            decay_ms: 51.0,
            sustain: 0.0,
            release_ms: 0.0,
            vel: 0.0,
            attack_kurve: 0.0,
            decay_kurve: -0.5,
            release_kurve: -0.5,
        }
    }

    pub fn filter_standard() -> Self {
        SamplerHuellkurve {
            modus: HuellkurvenModus::Adsr,
            attack_ms: 0.0,
            hold_ms: 0.0,
            decay_ms: 109.0,
            sustain: 0.608,
            release_ms: 0.0,
            vel: 0.0,
            attack_kurve: 0.0,
            decay_kurve: -0.5,
            release_kurve: -0.5,
        }
    }

    pub fn amp_standard() -> Self {
        SamplerHuellkurve {
            modus: HuellkurvenModus::Adsr,
            attack_ms: 0.0,
            hold_ms: 0.0,
            decay_ms: 0.0,
            sustain: 1.0,
            release_ms: 131.0,
            vel: 24.0,
            attack_kurve: 0.0,
            decay_kurve: -0.5,
            release_kurve: -0.5,
        }
    }
}

/// Einstellungen eines LFO (LFO 1 oder LFO 2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SamplerLfo {
    #[serde(default)]
    pub an: bool,
    #[serde(default = "lfo_rate_std")]
    pub rate_hz: f64,
    #[serde(default)]
    pub sync: bool,
    #[serde(default)]
    pub sync_rate: LfoSyncRate,
    /// positiv = Fade In (ms), negativ = Fade Out (ms), 0 = sofort voll
    #[serde(default)]
    pub fade_ms: f64,
    /// Startphase 0…360°
    #[serde(default)]
    pub phase_grad: f64,
    #[serde(default)]
    pub welle: LfoWelle,
    #[serde(default = "wahr")]
    pub bipolar: bool,
    #[serde(default)]
    pub modus: LfoModus,
    #[serde(default = "wahr")]
    pub key_trigger: bool,
    /// direkte Modulationstiefe −1…+1
    #[serde(default)]
    pub tiefe: f64,
    #[serde(default)]
    pub via: ModQuelle,
    #[serde(default)]
    pub ziel: ModZiel,
}

fn lfo_rate_std() -> f64 {
    2.0
}

impl Default for SamplerLfo {
    fn default() -> Self {
        SamplerLfo {
            an: false,
            rate_hz: 2.0,
            sync: false,
            sync_rate: LfoSyncRate::Viertel,
            fade_ms: 0.0,
            phase_grad: 0.0,
            welle: LfoWelle::Sinus,
            bipolar: true,
            modus: LfoModus::Poly,
            key_trigger: true,
            tiefe: 0.0,
            via: ModQuelle::Aus,
            ziel: ModZiel::Aus,
        }
    }
}

/// Eine Zeile der Modulations-Matrix.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModSlot {
    #[serde(default)]
    pub quelle: ModQuelle,
    #[serde(default)]
    pub via: ModQuelle,
    #[serde(default)]
    pub ziel: ModZiel,
    /// Modulationstiefe (bzw. Maximum bei aktivem `via`), −1…+1
    #[serde(default)]
    pub tiefe: f64,
    /// Minimum bei aktivem `via`, −1…+1
    #[serde(default)]
    pub via_min: f64,
}

/// Vollständiger Zustand einer OSYNTH-Sampler-Instanz im Projektmodell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SamplerEinstellung {
    // --- Sample im Projektspeicher ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample: Option<SampleVerweis>,
    #[serde(default)]
    pub import_art: ImportArt,
    /// Länge des Original-Samples in Frames (für Anzeige & Marker-Umrechnung)
    #[serde(default)]
    pub sample_frames: u64,
    /// Original-Abtastrate des Samples
    #[serde(default = "rate_std")]
    pub sample_rate: u32,
    /// Erkanntes oder gesetztes Originaltempo in BPM (für Follow Tempo / Raster-Slices)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quell_tempo: Option<f64>,
    /// Nicht-destruktive Sample-Lautstärke (z. B. durch „Optimiert“), −24…+24 dB
    #[serde(default)]
    pub sample_gain_db: f64,
    /// Slice-Positionen normiert 0…1, aufsteigend (für Manuell & exakte Wiederherstellung)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slices: Vec<f64>,

    // --- Modus & Wiedergabe ---
    #[serde(default)]
    pub modus: SamplerModus,
    #[serde(default)]
    pub snap: SnapModus,
    /// Sample-Start (0…1)
    #[serde(default)]
    pub start: f64,
    /// Sample-Ende (0…1)
    #[serde(default = "eins")]
    pub ende: f64,
    /// Fade-In als Anteil der Sample-Länge (0…0,5)
    #[serde(default)]
    pub fade_in: f64,
    /// Fade-Out als Anteil der Sample-Länge (0…0,5)
    #[serde(default)]
    pub fade_out: f64,
    /// Grundton (MIDI 0…127; Standard 60 = C3)
    #[serde(default = "root_key_std")]
    pub root_key: u8,
    /// Feinabstimmung des Samples in Cent (−50…+50)
    #[serde(default)]
    pub root_tune_cent: f64,
    #[serde(default)]
    pub richtung: WiedergabeRichtung,
    #[serde(default)]
    pub loop_modus: LoopModus,
    #[serde(default = "loop_start_std")]
    pub loop_start: f64,
    #[serde(default = "loop_ende_std")]
    pub loop_ende: f64,
    /// Loop-Crossfade als Anteil der Loop-Länge (0…0,5)
    #[serde(default = "loop_xfade_std")]
    pub loop_xfade: f64,
    #[serde(default)]
    pub flex: bool,
    #[serde(default)]
    pub folgt_tempo: bool,
    #[serde(default)]
    pub speed: FlexSpeed,

    // --- Slice ---
    #[serde(default)]
    pub slice_art: SliceArt,
    #[serde(default = "halb")]
    pub slice_empfindlichkeit: f64,
    #[serde(default)]
    pub slice_raster: SliceRaster,
    #[serde(default = "slice_anzahl_std")]
    pub slice_anzahl: u8,
    #[serde(default)]
    pub slice_gate: bool,
    #[serde(default)]
    pub slice_bis_ende: bool,
    /// Erste MIDI-Taste für Slice 1 (Standard 36 = C1)
    #[serde(default = "slice_start_std")]
    pub slice_start_taste: u8,

    // --- Recorder ---
    #[serde(default)]
    pub rec_eingang_erster: u16,
    #[serde(default = "wahr")]
    pub rec_eingang_stereo: bool,
    #[serde(default)]
    pub rec_start: AufnahmeStart,
    #[serde(default = "rec_schwelle_std")]
    pub rec_schwelle_db: f64,

    // --- Modulation ---
    #[serde(default)]
    pub lfo: [SamplerLfo; 2],
    #[serde(default)]
    pub mod_matrix: [ModSlot; SAMPLER_MOD_SLOTS],

    // --- Pitch ---
    #[serde(default)]
    pub pitch_grob: f64,
    #[serde(default)]
    pub pitch_fein: f64,
    #[serde(default)]
    pub pitch_glide_ms: f64,
    #[serde(default)]
    pub pitch_env_tiefe: f64,
    #[serde(default = "wahr")]
    pub pitch_key_tracking: bool,
    #[serde(default = "bend_std")]
    pub pitch_bend_bereich: u8,
    #[serde(default = "SamplerHuellkurve::pitch_standard")]
    pub pitch_env: SamplerHuellkurve,

    // --- Filter ---
    #[serde(default)]
    pub filter_an: bool,
    #[serde(default)]
    pub filter_typ: SamplerFilterTyp,
    #[serde(default = "cutoff_std")]
    pub filter_cutoff_hz: f64,
    #[serde(default)]
    pub filter_reso: f64,
    #[serde(default)]
    pub filter_drive: f64,
    #[serde(default)]
    pub filter_env_tiefe: f64,
    #[serde(default)]
    pub filter_keyscale: f64,
    #[serde(default = "SamplerHuellkurve::filter_standard")]
    pub filter_env: SamplerHuellkurve,

    // --- Amp ---
    #[serde(default)]
    pub amp_pan: f64,
    #[serde(default)]
    pub amp_polyphonie: PolyphonieWahl,
    #[serde(default)]
    pub amp_pegel_db: f64,
    #[serde(default = "SamplerHuellkurve::amp_standard")]
    pub amp_env: SamplerHuellkurve,
}

fn rate_std() -> u32 {
    48_000
}
fn root_key_std() -> u8 {
    60
}
fn loop_start_std() -> f64 {
    0.25
}
fn loop_ende_std() -> f64 {
    0.75
}
fn loop_xfade_std() -> f64 {
    0.02
}
fn halb() -> f64 {
    0.5
}
fn slice_anzahl_std() -> u8 {
    8
}
fn slice_start_std() -> u8 {
    36
}
fn rec_schwelle_std() -> f64 {
    -30.0
}
fn bend_std() -> u8 {
    2
}
fn cutoff_std() -> f64 {
    20_000.0
}

impl Default for SamplerEinstellung {
    fn default() -> Self {
        SamplerEinstellung {
            sample: None,
            import_art: ImportArt::Original,
            sample_frames: 0,
            sample_rate: 48_000,
            quell_tempo: None,
            sample_gain_db: 0.0,
            slices: Vec::new(),
            modus: SamplerModus::Classic,
            snap: SnapModus::Aus,
            start: 0.0,
            ende: 1.0,
            fade_in: 0.0,
            fade_out: 0.0,
            root_key: 60,
            root_tune_cent: 0.0,
            richtung: WiedergabeRichtung::Vorwaerts,
            loop_modus: LoopModus::Aus,
            loop_start: 0.25,
            loop_ende: 0.75,
            loop_xfade: 0.02,
            flex: false,
            folgt_tempo: false,
            speed: FlexSpeed::Eins,
            slice_art: SliceArt::Transienten,
            slice_empfindlichkeit: 0.5,
            slice_raster: SliceRaster::Achtel,
            slice_anzahl: 8,
            slice_gate: false,
            slice_bis_ende: false,
            slice_start_taste: 36,
            rec_eingang_erster: 0,
            rec_eingang_stereo: true,
            rec_start: AufnahmeStart::Sofort,
            rec_schwelle_db: -30.0,
            lfo: [SamplerLfo::default(), SamplerLfo::default()],
            mod_matrix: std::array::from_fn(|_| ModSlot::default()),
            pitch_grob: 0.0,
            pitch_fein: 0.0,
            pitch_glide_ms: 0.0,
            pitch_env_tiefe: 0.0,
            pitch_key_tracking: true,
            pitch_bend_bereich: 2,
            pitch_env: SamplerHuellkurve::pitch_standard(),
            filter_an: false,
            filter_typ: SamplerFilterTyp::Lp12Sanft,
            filter_cutoff_hz: 20_000.0,
            filter_reso: 0.0,
            filter_drive: 0.0,
            filter_env_tiefe: 0.0,
            filter_keyscale: 0.0,
            filter_env: SamplerHuellkurve::filter_standard(),
            amp_pan: 0.0,
            amp_polyphonie: PolyphonieWahl::Stimmen16,
            amp_pegel_db: 0.0,
            amp_env: SamplerHuellkurve::amp_standard(),
        }
    }
}

/// MIDI-Notennummer als Name (Logic-Konvention: MIDI 60 = „C 3“, MIDI 36 = „C 1“).
pub fn notenname(midi: u8) -> String {
    const TOENE: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    let ton = TOENE[(midi % 12) as usize];
    let okt = (midi as i32 / 12) - 2;
    format!("{ton} {okt}")
}

/// Parameter-IDs und -Bereiche des OSYNTH Samplers.
pub mod sampler_param {
    use super::*;

    pub const MODUS: u32 = 0;
    pub const START: u32 = 1;
    pub const ENDE: u32 = 2;
    pub const FADE_IN: u32 = 3;
    pub const FADE_OUT: u32 = 4;
    pub const ROOT_KEY: u32 = 5;
    pub const ROOT_TUNE: u32 = 6;
    pub const RICHTUNG: u32 = 7;
    pub const LOOP_MODUS: u32 = 8;
    pub const LOOP_START: u32 = 9;
    pub const LOOP_ENDE: u32 = 10;
    pub const LOOP_XFADE: u32 = 11;
    pub const FLEX: u32 = 12;
    pub const FOLGT_TEMPO: u32 = 13;
    pub const SPEED: u32 = 14;
    pub const SAMPLE_GAIN: u32 = 15;
    pub const SLICE_ART: u32 = 16;
    pub const SLICE_EMPFINDLICHKEIT: u32 = 17;
    pub const SLICE_RASTER: u32 = 18;
    pub const SLICE_ANZAHL: u32 = 19;
    pub const SLICE_GATE: u32 = 20;
    pub const SLICE_BIS_ENDE: u32 = 21;
    pub const SLICE_START_TASTE: u32 = 22;

    pub const PITCH_GROB: u32 = 23;
    pub const PITCH_FEIN: u32 = 24;
    pub const PITCH_GLIDE: u32 = 25;
    pub const PITCH_ENV_TIEFE: u32 = 26;
    pub const PITCH_KEY_TRACK: u32 = 27;
    pub const PITCH_BEND_BEREICH: u32 = 28;

    pub const FILTER_AN: u32 = 29;
    pub const FILTER_TYP: u32 = 30;
    pub const FILTER_CUTOFF: u32 = 31;
    pub const FILTER_RESO: u32 = 32;
    pub const FILTER_DRIVE: u32 = 33;
    pub const FILTER_ENV_TIEFE: u32 = 34;
    pub const FILTER_KEYSCALE: u32 = 35;

    pub const AMP_PAN: u32 = 36;
    pub const AMP_POLYPHONIE: u32 = 37;
    pub const AMP_PEGEL: u32 = 38;

    // 3 Hüllkurven je 10 Parameter: Pitch (0), Filter (1), Amp (2)
    pub const ENV_BASIS: u32 = 39;
    pub const ENV_SCHRITT: u32 = 10;
    pub const ENV_MODUS: u32 = 0;
    pub const ENV_ATTACK: u32 = 1;
    pub const ENV_HOLD: u32 = 2;
    pub const ENV_DECAY: u32 = 3;
    pub const ENV_SUSTAIN: u32 = 4;
    pub const ENV_RELEASE: u32 = 5;
    pub const ENV_VEL: u32 = 6;
    pub const ENV_ATTACK_KURVE: u32 = 7;
    pub const ENV_DECAY_KURVE: u32 = 8;
    pub const ENV_RELEASE_KURVE: u32 = 9;

    pub const fn env(nr: usize, feld: u32) -> u32 {
        ENV_BASIS + (nr as u32) * ENV_SCHRITT + feld
    }

    // 2 LFOs je 13 Parameter
    pub const LFO_BASIS: u32 = 69;
    pub const LFO_SCHRITT: u32 = 13;
    pub const LFO_AN: u32 = 0;
    pub const LFO_RATE_HZ: u32 = 1;
    pub const LFO_SYNC: u32 = 2;
    pub const LFO_SYNC_RATE: u32 = 3;
    pub const LFO_FADE: u32 = 4;
    pub const LFO_PHASE: u32 = 5;
    pub const LFO_WELLE: u32 = 6;
    pub const LFO_BIPOLAR: u32 = 7;
    pub const LFO_MODUS: u32 = 8;
    pub const LFO_KEY_TRIGGER: u32 = 9;
    pub const LFO_TIEFE: u32 = 10;
    pub const LFO_VIA: u32 = 11;
    pub const LFO_ZIEL: u32 = 12;

    pub const fn lfo(nr: usize, feld: u32) -> u32 {
        LFO_BASIS + (nr as u32) * LFO_SCHRITT + feld
    }

    // 8 Mod-Matrix-Slots je 5 Parameter
    pub const MOD_BASIS: u32 = 95;
    pub const MOD_SCHRITT: u32 = 5;
    pub const MOD_QUELLE: u32 = 0;
    pub const MOD_VIA: u32 = 1;
    pub const MOD_ZIEL: u32 = 2;
    pub const MOD_TIEFE: u32 = 3;
    pub const MOD_VIA_MIN: u32 = 4;

    pub const fn mod_slot(nr: usize, feld: u32) -> u32 {
        MOD_BASIS + (nr as u32) * MOD_SCHRITT + feld
    }

    pub const SNAP: u32 = 135;
    pub const REC_START: u32 = 136;
    pub const REC_SCHWELLE: u32 = 137;

    pub const ANZAHL: u32 = 138;

    /// Stützpunkte für Hüllkurvenzeiten (0 ms … 10 s): fein im Bereich 0…200 ms.
    const ZEIT_STUTZEN: [(f64, f64); 6] = [
        (0.0, 0.0),
        (0.20, 10.0),
        (0.45, 100.0),
        (0.70, 500.0),
        (0.88, 2500.0),
        (1.0, 10_000.0),
    ];

    /// Stützpunkte für Glide (0 ms … 5 s).
    const GLIDE_STUTZEN: [(f64, f64); 5] = [(0.0, 0.0), (0.25, 25.0), (0.55, 200.0), (0.80, 1000.0), (1.0, 5000.0)];

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        Some(match id {
            MODUS => ParamBereich::auswahl(&SamplerModus::NAMEN, 0),
            START => ParamBereich::linear(0.0, 1.0, 0.0, Prozent),
            ENDE => ParamBereich::linear(0.0, 1.0, 1.0, Prozent),
            FADE_IN => ParamBereich::linear(0.0, 0.5, 0.0, Prozent),
            FADE_OUT => ParamBereich::linear(0.0, 0.5, 0.0, Prozent),
            ROOT_KEY => ParamBereich { min: 0.0, max: 127.0, standard: 60.0, skala: ParamSkala::Stufen, einheit: Keine },
            ROOT_TUNE => ParamBereich::linear(-50.0, 50.0, 0.0, Keine),
            RICHTUNG => ParamBereich::auswahl(&WiedergabeRichtung::NAMEN, 0),
            LOOP_MODUS => ParamBereich::auswahl(&LoopModus::NAMEN, 0),
            LOOP_START => ParamBereich::linear(0.0, 1.0, 0.25, Prozent),
            LOOP_ENDE => ParamBereich::linear(0.0, 1.0, 0.75, Prozent),
            LOOP_XFADE => ParamBereich::linear(0.0, 0.5, 0.02, Prozent),
            FLEX => ParamBereich::schalter(false),
            FOLGT_TEMPO => ParamBereich::schalter(false),
            SPEED => ParamBereich::auswahl(&FlexSpeed::NAMEN, 3),
            SAMPLE_GAIN => ParamBereich::linear(-24.0, 24.0, 0.0, Db),
            SLICE_ART => ParamBereich::auswahl(&SliceArt::NAMEN, 0),
            SLICE_EMPFINDLICHKEIT => ParamBereich::linear(0.0, 1.0, 0.5, Prozent),
            SLICE_RASTER => ParamBereich::auswahl(&SliceRaster::NAMEN, 4),
            SLICE_ANZAHL => ParamBereich { min: 2.0, max: 64.0, standard: 8.0, skala: ParamSkala::Stufen, einheit: Keine },
            SLICE_GATE => ParamBereich::schalter(false),
            SLICE_BIS_ENDE => ParamBereich::schalter(false),
            SLICE_START_TASTE => ParamBereich { min: 0.0, max: 127.0, standard: 36.0, skala: ParamSkala::Stufen, einheit: Keine },

            PITCH_GROB => ParamBereich { min: -36.0, max: 36.0, standard: 0.0, skala: ParamSkala::Stufen, einheit: Keine },
            PITCH_FEIN => ParamBereich::linear(-50.0, 50.0, 0.0, Keine),
            PITCH_GLIDE => ParamBereich::stuetzen(&GLIDE_STUTZEN, 0.0, Ms),
            PITCH_ENV_TIEFE => ParamBereich::linear(-48.0, 48.0, 0.0, Keine),
            PITCH_KEY_TRACK => ParamBereich::schalter(true),
            PITCH_BEND_BEREICH => ParamBereich { min: 0.0, max: 24.0, standard: 2.0, skala: ParamSkala::Stufen, einheit: Keine },

            FILTER_AN => ParamBereich::schalter(false),
            FILTER_TYP => ParamBereich::auswahl(&SamplerFilterTyp::NAMEN, 0),
            FILTER_CUTOFF => ParamBereich::log(20.0, 20_000.0, 20_000.0, Hz),
            FILTER_RESO => ParamBereich::linear(0.0, 1.0, 0.0, Prozent),
            FILTER_DRIVE => ParamBereich::linear(0.0, 1.0, 0.0, Prozent),
            FILTER_ENV_TIEFE => ParamBereich::linear(-1.0, 1.0, 0.0, Prozent),
            FILTER_KEYSCALE => ParamBereich::linear(0.0, 1.0, 0.0, Prozent),

            AMP_PAN => ParamBereich::linear(-1.0, 1.0, 0.0, Prozent),
            AMP_POLYPHONIE => ParamBereich::auswahl(&PolyphonieWahl::NAMEN, 7),
            AMP_PEGEL => ParamBereich::linear(-60.0, 12.0, 0.0, Db),

            id if (ENV_BASIS..ENV_BASIS + 3 * ENV_SCHRITT).contains(&id) => {
                let nr = (id - ENV_BASIS) / ENV_SCHRITT;
                let f = (id - ENV_BASIS) % ENV_SCHRITT;
                let (m_std, d_std, s_std, r_std) = match nr {
                    0 => (0usize, 51.0, 0.0, 0.0),
                    1 => (3usize, 109.0, 0.608, 0.0),
                    _ => (3usize, 0.0, 1.0, 131.0),
                };
                match f {
                    ENV_MODUS => ParamBereich::auswahl(&HuellkurvenModus::NAMEN, m_std),
                    ENV_ATTACK => ParamBereich::stuetzen(&ZEIT_STUTZEN, 0.0, Ms),
                    ENV_HOLD => ParamBereich::stuetzen(&ZEIT_STUTZEN, 0.0, Ms),
                    ENV_DECAY => ParamBereich::stuetzen(&ZEIT_STUTZEN, d_std, Ms),
                    ENV_SUSTAIN => ParamBereich::linear(0.0, 1.0, s_std, Prozent),
                    ENV_RELEASE => ParamBereich::stuetzen(&ZEIT_STUTZEN, r_std, Ms),
                    ENV_VEL => {
                        if nr == 2 {
                            ParamBereich::linear(0.0, 48.0, 24.0, Db)
                        } else {
                            ParamBereich::linear(0.0, 1.0, 0.0, Prozent)
                        }
                    }
                    ENV_ATTACK_KURVE => ParamBereich::linear(-1.0, 1.0, 0.0, Prozent),
                    ENV_DECAY_KURVE | ENV_RELEASE_KURVE => ParamBereich::linear(-1.0, 1.0, -0.5, Prozent),
                    _ => return None,
                }
            }
            id if (LFO_BASIS..LFO_BASIS + 2 * LFO_SCHRITT).contains(&id) => {
                let f = (id - LFO_BASIS) % LFO_SCHRITT;
                match f {
                    LFO_AN => ParamBereich::schalter(false),
                    LFO_RATE_HZ => ParamBereich::log(0.01, 40.0, 2.0, Hz),
                    LFO_SYNC => ParamBereich::schalter(false),
                    LFO_SYNC_RATE => ParamBereich::auswahl(&LfoSyncRate::NAMEN, 8),
                    LFO_FADE => ParamBereich::linear(-10_000.0, 10_000.0, 0.0, Ms),
                    LFO_PHASE => ParamBereich::linear(0.0, 360.0, 0.0, Keine),
                    LFO_WELLE => ParamBereich::auswahl(&LfoWelle::NAMEN, 0),
                    LFO_BIPOLAR => ParamBereich::schalter(true),
                    LFO_MODUS => ParamBereich::auswahl(&LfoModus::NAMEN, 0),
                    LFO_KEY_TRIGGER => ParamBereich::schalter(true),
                    LFO_TIEFE => ParamBereich::linear(-1.0, 1.0, 0.0, Prozent),
                    LFO_VIA => ParamBereich::auswahl(&ModQuelle::NAMEN, 0),
                    LFO_ZIEL => ParamBereich::auswahl(&ModZiel::NAMEN, 0),
                    _ => return None,
                }
            }
            id if (MOD_BASIS..MOD_BASIS + (SAMPLER_MOD_SLOTS as u32) * MOD_SCHRITT).contains(&id) => {
                let f = (id - MOD_BASIS) % MOD_SCHRITT;
                match f {
                    MOD_QUELLE | MOD_VIA => ParamBereich::auswahl(&ModQuelle::NAMEN, 0),
                    MOD_ZIEL => ParamBereich::auswahl(&ModZiel::NAMEN, 0),
                    MOD_TIEFE | MOD_VIA_MIN => ParamBereich::linear(-1.0, 1.0, 0.0, Prozent),
                    _ => return None,
                }
            }
            SNAP => ParamBereich::auswahl(&SnapModus::NAMEN, 0),
            REC_START => ParamBereich::auswahl(&AufnahmeStart::NAMEN, 0),
            REC_SCHWELLE => ParamBereich::linear(-60.0, 0.0, -30.0, Db),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<String> {
        let s: String = match id {
            MODUS => "Modus".into(),
            START => "Sample Start".into(),
            ENDE => "Sample Ende".into(),
            FADE_IN => "Fade-In".into(),
            FADE_OUT => "Fade-Out".into(),
            ROOT_KEY => "Grundton".into(),
            ROOT_TUNE => "Grundton Cent".into(),
            RICHTUNG => "Richtung".into(),
            LOOP_MODUS => "Loop-Modus".into(),
            LOOP_START => "Loop Start".into(),
            LOOP_ENDE => "Loop Ende".into(),
            LOOP_XFADE => "Loop Crossfade".into(),
            FLEX => "Flex".into(),
            FOLGT_TEMPO => "Tempo folgen".into(),
            SPEED => "Geschwindigkeit".into(),
            SAMPLE_GAIN => "Sample-Pegel".into(),
            SLICE_ART => "Slice-Art".into(),
            SLICE_EMPFINDLICHKEIT => "Slice Empfindlichkeit".into(),
            SLICE_RASTER => "Slice Raster".into(),
            SLICE_ANZAHL => "Slice Anzahl".into(),
            SLICE_GATE => "Slice Gate".into(),
            SLICE_BIS_ENDE => "Slice bis Ende".into(),
            SLICE_START_TASTE => "Slice Starttaste".into(),

            PITCH_GROB => "Pitch Grob".into(),
            PITCH_FEIN => "Pitch Fein".into(),
            PITCH_GLIDE => "Pitch Glide".into(),
            PITCH_ENV_TIEFE => "Pitch Hüllk.-Tiefe".into(),
            PITCH_KEY_TRACK => "Pitch Key-Tracking".into(),
            PITCH_BEND_BEREICH => "Pitchbend-Bereich".into(),

            FILTER_AN => "Filter Ein".into(),
            FILTER_TYP => "Filter Typ".into(),
            FILTER_CUTOFF => "Filter Cutoff".into(),
            FILTER_RESO => "Filter Resonanz".into(),
            FILTER_DRIVE => "Filter Drive".into(),
            FILTER_ENV_TIEFE => "Filter Hüllk.-Tiefe".into(),
            FILTER_KEYSCALE => "Filter Keyscale".into(),

            AMP_PAN => "Amp Pan".into(),
            AMP_POLYPHONIE => "Polyphonie".into(),
            AMP_PEGEL => "Amp Lautstärke".into(),

            id if (ENV_BASIS..ENV_BASIS + 3 * ENV_SCHRITT).contains(&id) => {
                let nr = (id - ENV_BASIS) / ENV_SCHRITT;
                let f = (id - ENV_BASIS) % ENV_SCHRITT;
                let p = match nr {
                    0 => "Pitch-Hüllk.",
                    1 => "Filter-Hüllk.",
                    _ => "Amp-Hüllk.",
                };
                let t = match f {
                    ENV_MODUS => "Modus",
                    ENV_ATTACK => "Attack",
                    ENV_HOLD => "Hold",
                    ENV_DECAY => "Decay",
                    ENV_SUSTAIN => "Sustain",
                    ENV_RELEASE => "Release",
                    ENV_VEL => "Anschlag",
                    ENV_ATTACK_KURVE => "Attack-Kurve",
                    ENV_DECAY_KURVE => "Decay-Kurve",
                    ENV_RELEASE_KURVE => "Release-Kurve",
                    _ => return None,
                };
                format!("{p} {t}")
            }
            id if (LFO_BASIS..LFO_BASIS + 2 * LFO_SCHRITT).contains(&id) => {
                let nr = (id - LFO_BASIS) / LFO_SCHRITT + 1;
                let f = (id - LFO_BASIS) % LFO_SCHRITT;
                let t = match f {
                    LFO_AN => "Ein",
                    LFO_RATE_HZ => "Rate",
                    LFO_SYNC => "Tempo-Sync",
                    LFO_SYNC_RATE => "Sync-Rate",
                    LFO_FADE => "Fade",
                    LFO_PHASE => "Phase",
                    LFO_WELLE => "Wellenform",
                    LFO_BIPOLAR => "Bipolar",
                    LFO_MODUS => "Modus",
                    LFO_KEY_TRIGGER => "Key-Trigger",
                    LFO_TIEFE => "Tiefe",
                    LFO_VIA => "Via",
                    LFO_ZIEL => "Ziel",
                    _ => return None,
                };
                format!("LFO {nr} {t}")
            }
            id if (MOD_BASIS..MOD_BASIS + (SAMPLER_MOD_SLOTS as u32) * MOD_SCHRITT).contains(&id) => {
                let nr = (id - MOD_BASIS) / MOD_SCHRITT + 1;
                let f = (id - MOD_BASIS) % MOD_SCHRITT;
                let t = match f {
                    MOD_QUELLE => "Quelle",
                    MOD_VIA => "Via",
                    MOD_ZIEL => "Ziel",
                    MOD_TIEFE => "Tiefe",
                    MOD_VIA_MIN => "Via-Min",
                    _ => return None,
                };
                format!("Mod {nr} {t}")
            }
            SNAP => "Snap".into(),
            REC_START => "Aufnahme Start".into(),
            REC_SCHWELLE => "Aufnahme Schwelle".into(),
            _ => return None,
        };
        Some(s)
    }
}

impl SamplerEinstellung {
    fn env_ref(&self, nr: u32) -> &SamplerHuellkurve {
        match nr {
            0 => &self.pitch_env,
            1 => &self.filter_env,
            _ => &self.amp_env,
        }
    }

    fn env_mut(&mut self, nr: u32) -> &mut SamplerHuellkurve {
        match nr {
            0 => &mut self.pitch_env,
            1 => &mut self.filter_env,
            _ => &mut self.amp_env,
        }
    }

    pub fn wert(&self, id: u32) -> Option<f64> {
        use sampler_param::*;
        Some(match id {
            MODUS => self.modus as u8 as f64,
            START => self.start,
            ENDE => self.ende,
            FADE_IN => self.fade_in,
            FADE_OUT => self.fade_out,
            ROOT_KEY => self.root_key as f64,
            ROOT_TUNE => self.root_tune_cent,
            RICHTUNG => self.richtung as u8 as f64,
            LOOP_MODUS => self.loop_modus as u8 as f64,
            LOOP_START => self.loop_start,
            LOOP_ENDE => self.loop_ende,
            LOOP_XFADE => self.loop_xfade,
            FLEX => if self.flex { 1.0 } else { 0.0 },
            FOLGT_TEMPO => if self.folgt_tempo { 1.0 } else { 0.0 },
            SPEED => self.speed as u8 as f64,
            SAMPLE_GAIN => self.sample_gain_db,
            SLICE_ART => self.slice_art as u8 as f64,
            SLICE_EMPFINDLICHKEIT => self.slice_empfindlichkeit,
            SLICE_RASTER => self.slice_raster as u8 as f64,
            SLICE_ANZAHL => self.slice_anzahl as f64,
            SLICE_GATE => if self.slice_gate { 1.0 } else { 0.0 },
            SLICE_BIS_ENDE => if self.slice_bis_ende { 1.0 } else { 0.0 },
            SLICE_START_TASTE => self.slice_start_taste as f64,

            PITCH_GROB => self.pitch_grob,
            PITCH_FEIN => self.pitch_fein,
            PITCH_GLIDE => self.pitch_glide_ms,
            PITCH_ENV_TIEFE => self.pitch_env_tiefe,
            PITCH_KEY_TRACK => if self.pitch_key_tracking { 1.0 } else { 0.0 },
            PITCH_BEND_BEREICH => self.pitch_bend_bereich as f64,

            FILTER_AN => if self.filter_an { 1.0 } else { 0.0 },
            FILTER_TYP => self.filter_typ as u8 as f64,
            FILTER_CUTOFF => self.filter_cutoff_hz,
            FILTER_RESO => self.filter_reso,
            FILTER_DRIVE => self.filter_drive,
            FILTER_ENV_TIEFE => self.filter_env_tiefe,
            FILTER_KEYSCALE => self.filter_keyscale,

            AMP_PAN => self.amp_pan,
            AMP_POLYPHONIE => self.amp_polyphonie as u8 as f64,
            AMP_PEGEL => self.amp_pegel_db,

            id if (ENV_BASIS..ENV_BASIS + 3 * ENV_SCHRITT).contains(&id) => {
                let nr = (id - ENV_BASIS) / ENV_SCHRITT;
                let f = (id - ENV_BASIS) % ENV_SCHRITT;
                let e = self.env_ref(nr);
                match f {
                    ENV_MODUS => e.modus as u8 as f64,
                    ENV_ATTACK => e.attack_ms,
                    ENV_HOLD => e.hold_ms,
                    ENV_DECAY => e.decay_ms,
                    ENV_SUSTAIN => e.sustain,
                    ENV_RELEASE => e.release_ms,
                    ENV_VEL => e.vel,
                    ENV_ATTACK_KURVE => e.attack_kurve,
                    ENV_DECAY_KURVE => e.decay_kurve,
                    ENV_RELEASE_KURVE => e.release_kurve,
                    _ => return None,
                }
            }
            id if (LFO_BASIS..LFO_BASIS + 2 * LFO_SCHRITT).contains(&id) => {
                let nr = ((id - LFO_BASIS) / LFO_SCHRITT) as usize;
                let f = (id - LFO_BASIS) % LFO_SCHRITT;
                let l = &self.lfo[nr];
                match f {
                    LFO_AN => if l.an { 1.0 } else { 0.0 },
                    LFO_RATE_HZ => l.rate_hz,
                    LFO_SYNC => if l.sync { 1.0 } else { 0.0 },
                    LFO_SYNC_RATE => l.sync_rate as u8 as f64,
                    LFO_FADE => l.fade_ms,
                    LFO_PHASE => l.phase_grad,
                    LFO_WELLE => l.welle as u8 as f64,
                    LFO_BIPOLAR => if l.bipolar { 1.0 } else { 0.0 },
                    LFO_MODUS => l.modus as u8 as f64,
                    LFO_KEY_TRIGGER => if l.key_trigger { 1.0 } else { 0.0 },
                    LFO_TIEFE => l.tiefe,
                    LFO_VIA => l.via as u8 as f64,
                    LFO_ZIEL => l.ziel as u8 as f64,
                    _ => return None,
                }
            }
            id if (MOD_BASIS..MOD_BASIS + (SAMPLER_MOD_SLOTS as u32) * MOD_SCHRITT).contains(&id) => {
                let nr = ((id - MOD_BASIS) / MOD_SCHRITT) as usize;
                let f = (id - MOD_BASIS) % MOD_SCHRITT;
                let m = &self.mod_matrix[nr];
                match f {
                    MOD_QUELLE => m.quelle as u8 as f64,
                    MOD_VIA => m.via as u8 as f64,
                    MOD_ZIEL => m.ziel as u8 as f64,
                    MOD_TIEFE => m.tiefe,
                    MOD_VIA_MIN => m.via_min,
                    _ => return None,
                }
            }
            SNAP => self.snap as u8 as f64,
            REC_START => self.rec_start as u8 as f64,
            REC_SCHWELLE => self.rec_schwelle_db,
            _ => return None,
        })
    }

    pub fn setzen(&mut self, id: u32, w: f64) {
        use sampler_param::*;
        let idx = w.round().max(0.0) as usize;
        match id {
            MODUS => self.modus = SamplerModus::aus_index(idx),
            START => self.start = w,
            ENDE => self.ende = w,
            FADE_IN => self.fade_in = w,
            FADE_OUT => self.fade_out = w,
            ROOT_KEY => self.root_key = idx.min(127) as u8,
            ROOT_TUNE => self.root_tune_cent = w,
            RICHTUNG => self.richtung = WiedergabeRichtung::aus_index(idx),
            LOOP_MODUS => self.loop_modus = LoopModus::aus_index(idx),
            LOOP_START => self.loop_start = w,
            LOOP_ENDE => self.loop_ende = w,
            LOOP_XFADE => self.loop_xfade = w,
            FLEX => self.flex = w >= 0.5,
            FOLGT_TEMPO => self.folgt_tempo = w >= 0.5,
            SPEED => self.speed = FlexSpeed::aus_index(idx),
            SAMPLE_GAIN => self.sample_gain_db = w,
            SLICE_ART => self.slice_art = SliceArt::aus_index(idx),
            SLICE_EMPFINDLICHKEIT => self.slice_empfindlichkeit = w,
            SLICE_RASTER => self.slice_raster = SliceRaster::aus_index(idx),
            SLICE_ANZAHL => self.slice_anzahl = idx.clamp(2, 64) as u8,
            SLICE_GATE => self.slice_gate = w >= 0.5,
            SLICE_BIS_ENDE => self.slice_bis_ende = w >= 0.5,
            SLICE_START_TASTE => self.slice_start_taste = idx.min(127) as u8,

            PITCH_GROB => self.pitch_grob = w.round(),
            PITCH_FEIN => self.pitch_fein = w,
            PITCH_GLIDE => self.pitch_glide_ms = w,
            PITCH_ENV_TIEFE => self.pitch_env_tiefe = w,
            PITCH_KEY_TRACK => self.pitch_key_tracking = w >= 0.5,
            PITCH_BEND_BEREICH => self.pitch_bend_bereich = idx.min(24) as u8,

            FILTER_AN => self.filter_an = w >= 0.5,
            FILTER_TYP => self.filter_typ = SamplerFilterTyp::aus_index(idx),
            FILTER_CUTOFF => self.filter_cutoff_hz = w,
            FILTER_RESO => self.filter_reso = w,
            FILTER_DRIVE => self.filter_drive = w,
            FILTER_ENV_TIEFE => self.filter_env_tiefe = w,
            FILTER_KEYSCALE => self.filter_keyscale = w,

            AMP_PAN => self.amp_pan = w,
            AMP_POLYPHONIE => self.amp_polyphonie = PolyphonieWahl::aus_index(idx),
            AMP_PEGEL => self.amp_pegel_db = w,

            id if (ENV_BASIS..ENV_BASIS + 3 * ENV_SCHRITT).contains(&id) => {
                let nr = (id - ENV_BASIS) / ENV_SCHRITT;
                let f = (id - ENV_BASIS) % ENV_SCHRITT;
                let e = self.env_mut(nr);
                match f {
                    ENV_MODUS => e.modus = HuellkurvenModus::aus_index(idx),
                    ENV_ATTACK => e.attack_ms = w,
                    ENV_HOLD => e.hold_ms = w,
                    ENV_DECAY => e.decay_ms = w,
                    ENV_SUSTAIN => e.sustain = w,
                    ENV_RELEASE => e.release_ms = w,
                    ENV_VEL => e.vel = w,
                    ENV_ATTACK_KURVE => e.attack_kurve = w,
                    ENV_DECAY_KURVE => e.decay_kurve = w,
                    ENV_RELEASE_KURVE => e.release_kurve = w,
                    _ => {}
                }
            }
            id if (LFO_BASIS..LFO_BASIS + 2 * LFO_SCHRITT).contains(&id) => {
                let nr = ((id - LFO_BASIS) / LFO_SCHRITT) as usize;
                let f = (id - LFO_BASIS) % LFO_SCHRITT;
                let l = &mut self.lfo[nr];
                match f {
                    LFO_AN => l.an = w >= 0.5,
                    LFO_RATE_HZ => l.rate_hz = w,
                    LFO_SYNC => l.sync = w >= 0.5,
                    LFO_SYNC_RATE => l.sync_rate = LfoSyncRate::aus_index(idx),
                    LFO_FADE => l.fade_ms = w,
                    LFO_PHASE => l.phase_grad = w,
                    LFO_WELLE => l.welle = LfoWelle::aus_index(idx),
                    LFO_BIPOLAR => l.bipolar = w >= 0.5,
                    LFO_MODUS => l.modus = LfoModus::aus_index(idx),
                    LFO_KEY_TRIGGER => l.key_trigger = w >= 0.5,
                    LFO_TIEFE => l.tiefe = w,
                    LFO_VIA => l.via = ModQuelle::aus_index(idx),
                    LFO_ZIEL => l.ziel = ModZiel::aus_index(idx),
                    _ => {}
                }
            }
            id if (MOD_BASIS..MOD_BASIS + (SAMPLER_MOD_SLOTS as u32) * MOD_SCHRITT).contains(&id) => {
                let nr = ((id - MOD_BASIS) / MOD_SCHRITT) as usize;
                let f = (id - MOD_BASIS) % MOD_SCHRITT;
                let m = &mut self.mod_matrix[nr];
                match f {
                    MOD_QUELLE => m.quelle = ModQuelle::aus_index(idx),
                    MOD_VIA => m.via = ModQuelle::aus_index(idx),
                    MOD_ZIEL => m.ziel = ModZiel::aus_index(idx),
                    MOD_TIEFE => m.tiefe = w,
                    MOD_VIA_MIN => m.via_min = w,
                    _ => {}
                }
            }
            SNAP => self.snap = SnapModus::aus_index(idx),
            REC_START => self.rec_start = AufnahmeStart::aus_index(idx),
            REC_SCHWELLE => self.rec_schwelle_db = w,
            _ => {}
        }
    }
}
