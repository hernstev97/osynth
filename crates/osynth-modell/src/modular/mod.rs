//! OSYNTH Modular (`OSY-233`, Welle 1): Analoger Eurorack-Synthesizer mit freien Patchkabeln
//! und 11 frei hinzufügbaren, verschiebbaren und beliebig verkabelbaren Kern-Modulen.
//!
//! Reine Daten im Projektmodell (`EigenGeraet::Modular(Box<ModularEinstellung>)`).
//! Die Architektur ist für Welle 2 (Wavefolder, Ringmod, Step-Sequencer, BBD-Delay, Quantizer)
//! erweiterbar über [`ModulArt`] und die zugehörigen Metadaten-Tabellen.
//!
//! ## Signalstandard
//! * **Einheitliches Signalmodell:** Audio und CV nutzen dieselbe interne Fließkomma-Skala
//!   (Audio nominal ±1,0 ≙ ±5 V; Gate 0,0 / +1,0; Trigger +1,0-Impuls; LFO bipolar −1…+1 oder
//!   unipolar 0…+1; ADSR 0…+1 bzw. invertiert −1…0). Jede Ausgangsbuchse lässt sich frei mit jeder
//!   Eingangsbuchse verbinden (Audio-Rate-FM, Filter-FM, Self-Patching, Feedback).
//! * **1 V/Oktave:** `0.0` = C4 (MIDI-Note 60, `261,6255653 Hz`), `+1.0` = C5, `−1.0` = C3.
use crate::geraete::{ParamBereich, ParamEinheit};
use serde::{Deserialize, Serialize};

pub mod presets;

pub use presets::{
    MODULAR_WERKS_GRUPPEN, MODULAR_WERKS_PRESETS, ModularWerksPresetInfo, modular_werks_preset,
};

/// `Plugin::plugin_id` von OSYNTH Modular (`OSY-233`).
pub const MODULAR_KENNUNG: &str = "osynth.modular";
/// Anzeigename von OSYNTH Modular.
pub const MODULAR_NAME: &str = "OSYNTH Modular";

/// Feste Obergrenze an Modulen pro Instanz (Zero-Alloc-Pool im Audio-Thread).
pub const MODULAR_MAX_MODULE: usize = 32;
/// Feste Obergrenze an Patchkabeln pro Instanz.
pub const MODULAR_MAX_KABEL: usize = 96;
/// Höchstzahl paralleler Stimmen (polyphone Patchkabel je Stimme).
pub const MODULAR_MAX_STIMMEN: usize = 8;
/// Maximale Anzahl Ein- oder Ausgänge pro Modul.
pub const MODULAR_MAX_PORTS: usize = 8;
/// Maximale Anzahl Parameter pro Modul.
pub const MODULAR_MAX_PARAMS: usize = 8;
/// Anzahl der Eurorack-Kabelfarben.
pub const MODULAR_KABEL_FARBEN: usize = 8;

/// Kategorien für den Modul-Browser („+ Modul hinzufügen“).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModulKategorie {
    Quellen,
    Filter,
    Dynamik,
    Modulation,
    Utility,
    Ausgang,
}

impl ModulKategorie {
    pub const ALLE: [ModulKategorie; 6] = [
        ModulKategorie::Quellen,
        ModulKategorie::Filter,
        ModulKategorie::Dynamik,
        ModulKategorie::Modulation,
        ModulKategorie::Utility,
        ModulKategorie::Ausgang,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            ModulKategorie::Quellen => "Quellen",
            ModulKategorie::Filter => "Filter",
            ModulKategorie::Dynamik => "Dynamik",
            ModulKategorie::Modulation => "Modulation",
            ModulKategorie::Utility => "Utility",
            ModulKategorie::Ausgang => "Ausgang",
        }
    }
}

/// Beschreibung einer Patch-Buchse (Eingang oder Ausgang).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortInfo {
    /// Kurzer Aufdruck auf der Eurorack-Frontplatte (z. B. `"1V/O"`, `"FM"`, `"LP"`).
    pub kurz: &'static str,
    /// Voller Name für Tooltips und Zugänglichkeit.
    pub name: &'static str,
    /// Ist die Buchse vorrangig ein Audio-Signal (nur visuelle/Farb-Hilfe; elektrisch frei kombinierbar)?
    pub ist_audio: bool,
}

/// Beschreibung eines Modul-Parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModulParamInfo {
    /// Kurzer Aufdruck am Regler/Schalter.
    pub kurz: &'static str,
    /// Voller Name für Tooltip und Vergleich.
    pub name: &'static str,
    /// Wertebereich, Skala und Einheit.
    pub bereich: ParamBereich,
    /// Bipolare Darstellung (Mittelpunkt bei 0, z. B. Attenuverter, Tune, Pan).
    pub bipolar: bool,
}

/// Die 11 Kern-Module von OSYNTH Modular (Welle 1).
/// Neue Module in Welle 2 (Wavefolder, Ringmod, Step-Sequencer, BBD-Delay, Quantizer) werden
/// einfach als weitere Varianten ergänzt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModulArt {
    /// 1. MIDI→CV (1V/Oct, Gate, Trigger, Velocity, Modwheel, Pitchbend, Aftertouch, Ext-Audio)
    MidiCv,
    /// 2. Analog-VCO (PolyBLEP/PolyBLAMP, Sinus/Dreieck/Säge/Puls+PWM/Sub, TZFM/Exp-FM, Sync, Drift)
    AnalogVco,
    /// 3. 24-dB-Ladder-VCF (ZDF 4-Pol mit Selbstoszillation, Sättigung, 2× CV-Attenuverter)
    LadderVcf,
    /// 4. 12-dB-SVF-VCF (ZDF State-Variable-Filter mit parallelen LP/BP/HP/Notch-Ausgängen)
    SvfVcf,
    /// 5. Dual-VCA (2 unabhängige oder Stereo-gekoppelte VCAs, Lin/Exp, analoge Wärme)
    DualVca,
    /// 6. ADSR (analog-exponentielle Hüllkurve mit Retrigger, Loop-Modus, Env & Inv)
    Adsr,
    /// 7. LFO (Frei Hz / Tempo-Sync, 5 Wellenformen, Rate-CV, Bipolar/Unipolar, Reset, Clock-Out)
    Lfo,
    /// 8. Noise + S&H + Slew (Weiß/Rosa, Sample&Hold mit internem/externem Takt, Rise/Fall-Slew)
    NoiseShSlew,
    /// 9. 4-Kanal-Mixer / Attenuverter (4 bipolare Eingänge, Master-Offset, Summe & Inv)
    Mixer4,
    /// 10. Mini-Scope (Live-Oszilloskop Dual-Trace / X-Y, Zeitbasis, Trigger, Thru-Buchsen)
    MiniScope,
    /// 11. Stereo-Output (L/R mono-normalisiert, Pan + CV, Master, ADAA1-Soft-Clip, DC-Blocker)
    StereoOutput,
}

const MIDI_BEND_BEREICH: ParamBereich = ParamBereich::linear(1.0, 24.0, 2.0, ParamEinheit::Keine);
const MIDI_OKTAVE: ParamBereich = ParamBereich::linear(-3.0, 3.0, 0.0, ParamEinheit::Keine);
const MIDI_GLIDE_MS: ParamBereich = ParamBereich::linear(0.0, 1000.0, 0.0, ParamEinheit::Ms);
const MIDI_RETRIG: ParamBereich = ParamBereich::schalter(true);

const VCO_COARSE: ParamBereich = ParamBereich::linear(-24.0, 24.0, 0.0, ParamEinheit::Keine);
const VCO_FINE: ParamBereich = ParamBereich::linear(-100.0, 100.0, 0.0, ParamEinheit::Keine);
const VCO_PW: ParamBereich = ParamBereich::linear(0.05, 0.95, 0.5, ParamEinheit::Prozent);
const VCO_FM_AMT: ParamBereich = ParamBereich::linear(-1.0, 1.0, 0.0, ParamEinheit::Prozent);
const VCO_TZFM_MODUS: ParamBereich = ParamBereich::auswahl(&["Lin", "TZFM"], 1);
const VCO_DRIFT: ParamBereich = ParamBereich::linear(0.0, 1.0, 0.15, ParamEinheit::Prozent);

const VCF_CUTOFF: ParamBereich = ParamBereich::log(20.0, 20_000.0, 2400.0, ParamEinheit::Hz);
const SVF_CUTOFF: ParamBereich = ParamBereich::log(20.0, 20_000.0, 3200.0, ParamEinheit::Hz);
const LADDER_RESO: ParamBereich = ParamBereich::linear(0.0, 1.15, 0.25, ParamEinheit::Prozent);
const SVF_RESO: ParamBereich = ParamBereich::linear(0.0, 1.0, 0.2, ParamEinheit::Prozent);
const VCF_DRIVE: ParamBereich = ParamBereich::linear(0.0, 1.0, 0.15, ParamEinheit::Prozent);
const SVF_DRIVE: ParamBereich = ParamBereich::linear(0.0, 1.0, 0.0, ParamEinheit::Prozent);
const VCF_CV1: ParamBereich = ParamBereich::linear(-5.0, 5.0, 1.0, ParamEinheit::Keine);
const VCF_CV2: ParamBereich = ParamBereich::linear(-5.0, 5.0, 2.5, ParamEinheit::Keine);
const VCF_BASS_KOMP: ParamBereich = ParamBereich::linear(0.0, 1.0, 0.35, ParamEinheit::Prozent);

const VCA_PEGEL: ParamBereich = ParamBereich::linear(0.0, 1.0, 1.0, ParamEinheit::Prozent);
const VCA_OFFSET: ParamBereich = ParamBereich::linear(0.0, 1.0, 0.0, ParamEinheit::Prozent);
const VCA_KURVE: ParamBereich = ParamBereich::auswahl(&["Lin", "Exp"], 1);
const VCA_LINK: ParamBereich = ParamBereich::schalter(false);
const VCA_WAERME: ParamBereich = ParamBereich::linear(0.0, 1.0, 0.15, ParamEinheit::Prozent);

const ADSR_ATTACK: ParamBereich = ParamBereich::log(0.5, 5000.0, 8.0, ParamEinheit::Ms);
const ADSR_DECAY: ParamBereich = ParamBereich::log(2.0, 8000.0, 280.0, ParamEinheit::Ms);
const ADSR_SUSTAIN: ParamBereich = ParamBereich::linear(0.0, 1.0, 0.65, ParamEinheit::Prozent);
const ADSR_RELEASE: ParamBereich = ParamBereich::log(2.0, 10_000.0, 320.0, ParamEinheit::Ms);
const ADSR_RETRIG: ParamBereich = ParamBereich::schalter(true);
const ADSR_LOOP: ParamBereich = ParamBereich::schalter(false);

pub const LFO_SYNC_NAMEN: [&str; 11] = [
    "4/1", "2/1", "1/1", "1/2", "1/4", "1/8", "1/16", "1/32", "1/4T", "1/8T", "1/8.",
];
pub const LFO_WELLE_NAMEN: [&str; 5] = ["Sinus", "Dreieck", "Säge", "Rechteck", "S&H"];

const LFO_RATE_HZ: ParamBereich = ParamBereich::log(0.05, 40.0, 2.0, ParamEinheit::Hz);
const LFO_SYNC: ParamBereich = ParamBereich::schalter(false);
const LFO_TEILUNG: ParamBereich = ParamBereich::auswahl(&LFO_SYNC_NAMEN, 4);
const LFO_WELLE: ParamBereich = ParamBereich::auswahl(&LFO_WELLE_NAMEN, 0);
const LFO_RATE_CV: ParamBereich = ParamBereich::linear(-2.0, 2.0, 0.5, ParamEinheit::Keine);
const LFO_POLAR: ParamBereich = ParamBereich::auswahl(&["± Bi", "+ Uni"], 0);
const LFO_PHASE: ParamBereich = ParamBereich::linear(0.0, 1.0, 0.0, ParamEinheit::Prozent);

const NOISE_TAKT: ParamBereich = ParamBereich::log(0.2, 30.0, 4.0, ParamEinheit::Hz);
const SLEW_ZEIT: ParamBereich = ParamBereich::log(0.5, 2000.0, 40.0, ParamEinheit::Ms);
const SLEW_FALL: ParamBereich = ParamBereich::log(0.5, 2000.0, 60.0, ParamEinheit::Ms);
const NOISE_PEGEL: ParamBereich = ParamBereich::linear(0.0, 1.0, 0.8, ParamEinheit::Prozent);

const MIX_CH12: ParamBereich = ParamBereich::linear(-1.0, 1.0, 0.75, ParamEinheit::Prozent);
const MIX_CH34: ParamBereich = ParamBereich::linear(-1.0, 1.0, 0.0, ParamEinheit::Prozent);
const MIX_OFFSET: ParamBereich = ParamBereich::linear(-1.0, 1.0, 0.0, ParamEinheit::Prozent);

pub const SCOPE_ZEIT_NAMEN: [&str; 5] = ["1 ms", "2 ms", "5 ms", "10 ms", "25 ms"];
const SCOPE_MODUS: ParamBereich = ParamBereich::auswahl(&["Dual", "X/Y"], 0);
const SCOPE_ZEIT: ParamBereich = ParamBereich::auswahl(&SCOPE_ZEIT_NAMEN, 2);
const SCOPE_TRIG: ParamBereich = ParamBereich::auswahl(&["Frei", "Steig.", "Fall."], 1);
const SCOPE_SKALA: ParamBereich = ParamBereich::linear(0.25, 4.0, 1.0, ParamEinheit::Keine);

const OUT_PEGEL_DB: ParamBereich = ParamBereich::linear(-60.0, 12.0, -6.0, ParamEinheit::Db);
const OUT_PAN: ParamBereich = ParamBereich::linear(-1.0, 1.0, 0.0, ParamEinheit::Prozent);
const OUT_DRIVE: ParamBereich = ParamBereich::linear(0.0, 1.0, 0.15, ParamEinheit::Prozent);
const OUT_DC_BLOCK: ParamBereich = ParamBereich::schalter(true);

// --- Buchsen-Tabellen ---
const PORTS_LEER: &[PortInfo] = &[];

const MIDI_AUS: &[PortInfo] = &[
    PortInfo { kurz: "1V/O", name: "Tonhöhe (1V/Oct, 0 = C4)", ist_audio: false },
    PortInfo { kurz: "Gate", name: "Gate (+1 solange Taste gehalten)", ist_audio: false },
    PortInfo { kurz: "Trig", name: "Trigger (1-ms-Impuls bei Note-On)", ist_audio: false },
    PortInfo { kurz: "Vel", name: "Anschlagstärke (0…1)", ist_audio: false },
    PortInfo { kurz: "Mod", name: "Modwheel (CC 1)", ist_audio: false },
    PortInfo { kurz: "Bend", name: "Pitchbend (−1…+1)", ist_audio: false },
    PortInfo { kurz: "AT", name: "Aftertouch (0…1)", ist_audio: false },
    PortInfo { kurz: "Ext", name: "Spur-Audio-Eingang (Mono-Summe)", ist_audio: true },
];

const VCO_EIN: &[PortInfo] = &[
    PortInfo { kurz: "1V/O", name: "Tonhöhe (1V/Oct)", ist_audio: false },
    PortInfo { kurz: "TZFM", name: "Lineare / Thru-Zero-FM", ist_audio: true },
    PortInfo { kurz: "ExpFM", name: "Exponentielle FM", ist_audio: false },
    PortInfo { kurz: "PWM", name: "Pulsweiten-Modulation", ist_audio: false },
    PortInfo { kurz: "Sync", name: "Hard-Sync-Eingang", ist_audio: true },
];
const VCO_AUS: &[PortInfo] = &[
    PortInfo { kurz: "Sin", name: "Sinus", ist_audio: true },
    PortInfo { kurz: "Tri", name: "Dreieck (PolyBLAMP)", ist_audio: true },
    PortInfo { kurz: "Säge", name: "Sägezahn (PolyBLEP)", ist_audio: true },
    PortInfo { kurz: "Puls", name: "Puls / PWM (PolyBLEP)", ist_audio: true },
    PortInfo { kurz: "Sub", name: "Sub-Oktave (−1 Okt)", ist_audio: true },
];

const VCF_EIN: &[PortInfo] = &[
    PortInfo { kurz: "In", name: "Audio-Eingang", ist_audio: true },
    PortInfo { kurz: "CV 1", name: "Cutoff-CV 1 (z. B. 1V/Oct Keytrack)", ist_audio: false },
    PortInfo { kurz: "CV 2", name: "Cutoff-CV 2 (z. B. ADSR / Audio-FM)", ist_audio: false },
];
const LADDER_AUS: &[PortInfo] = &[
    PortInfo { kurz: "LP24", name: "24-dB-Tiefpass-Ausgang", ist_audio: true },
];
const SVF_AUS: &[PortInfo] = &[
    PortInfo { kurz: "LP", name: "12-dB-Tiefpass", ist_audio: true },
    PortInfo { kurz: "BP", name: "12-dB-Bandpass", ist_audio: true },
    PortInfo { kurz: "HP", name: "12-dB-Hochpass", ist_audio: true },
    PortInfo { kurz: "Notch", name: "12-dB-Kerbfilter", ist_audio: true },
];

const VCA_EIN: &[PortInfo] = &[
    PortInfo { kurz: "In 1", name: "Kanal 1 Eingang", ist_audio: true },
    PortInfo { kurz: "CV 1", name: "Kanal 1 CV", ist_audio: false },
    PortInfo { kurz: "In 2", name: "Kanal 2 Eingang", ist_audio: true },
    PortInfo { kurz: "CV 2", name: "Kanal 2 CV", ist_audio: false },
];
const VCA_AUS: &[PortInfo] = &[
    PortInfo { kurz: "Out 1", name: "Kanal 1 Ausgang", ist_audio: true },
    PortInfo { kurz: "Out 2", name: "Kanal 2 Ausgang", ist_audio: true },
];

const ADSR_EIN: &[PortInfo] = &[
    PortInfo { kurz: "Gate", name: "Gate-Eingang", ist_audio: false },
    PortInfo { kurz: "Trig", name: "Retrigger-Eingang", ist_audio: false },
];
const ADSR_AUS: &[PortInfo] = &[
    PortInfo { kurz: "Env", name: "Hüllkurve (0…+1)", ist_audio: false },
    PortInfo { kurz: "Inv", name: "Invertierte Hüllkurve (−1…0)", ist_audio: false },
];

const LFO_EIN: &[PortInfo] = &[
    PortInfo { kurz: "Rate", name: "Frequenz-CV", ist_audio: false },
    PortInfo { kurz: "Rst", name: "Phase-Reset (Trigger)", ist_audio: false },
];
const LFO_AUS: &[PortInfo] = &[
    PortInfo { kurz: "Out", name: "LFO-Ausgang", ist_audio: false },
    PortInfo { kurz: "Clk", name: "Takt-Impuls bei Zyklusstart", ist_audio: false },
];

const NOISE_EIN: &[PortInfo] = &[
    PortInfo { kurz: "S&H", name: "Sample-&-Hold-Eingang (norm. Weiß)", ist_audio: false },
    PortInfo { kurz: "Clk", name: "Takt-Eingang (norm. interner Takt)", ist_audio: false },
    PortInfo { kurz: "Slew", name: "Slew-Eingang (norm. S&H-Ausgang)", ist_audio: false },
];
const NOISE_AUS: &[PortInfo] = &[
    PortInfo { kurz: "Weiß", name: "Weißes Rauschen", ist_audio: true },
    PortInfo { kurz: "Rosa", name: "Rosa Rauschen (−3 dB/Okt)", ist_audio: true },
    PortInfo { kurz: "S&H", name: "Sample-&-Hold-Ausgang", ist_audio: false },
    PortInfo { kurz: "Slew", name: "Slew-Limiter-Ausgang", ist_audio: false },
];

const MIX4_EIN: &[PortInfo] = &[
    PortInfo { kurz: "In 1", name: "Eingang 1", ist_audio: true },
    PortInfo { kurz: "In 2", name: "Eingang 2", ist_audio: true },
    PortInfo { kurz: "In 3", name: "Eingang 3", ist_audio: true },
    PortInfo { kurz: "In 4", name: "Eingang 4", ist_audio: true },
];
const MIX4_AUS: &[PortInfo] = &[
    PortInfo { kurz: "Sum", name: "Misch-Summe", ist_audio: true },
    PortInfo { kurz: "Inv", name: "Invertierte Summe", ist_audio: true },
];

const SCOPE_EIN: &[PortInfo] = &[
    PortInfo { kurz: "X / 1", name: "Kanal 1 (X)", ist_audio: true },
    PortInfo { kurz: "Y / 2", name: "Kanal 2 (Y)", ist_audio: true },
];
const SCOPE_AUS: &[PortInfo] = &[
    PortInfo { kurz: "Thru 1", name: "Durchschliff Kanal 1", ist_audio: true },
    PortInfo { kurz: "Thru 2", name: "Durchschliff Kanal 2", ist_audio: true },
];

const OUT_EIN: &[PortInfo] = &[
    PortInfo { kurz: "L (M)", name: "Linker Eingang (Mono-normalisiert)", ist_audio: true },
    PortInfo { kurz: "R", name: "Rechter Eingang (norm. auf L)", ist_audio: true },
    PortInfo { kurz: "Pan", name: "Panorama-CV (−1…+1)", ist_audio: false },
];

// --- Parameter-Tabellen ---
const MIDI_PARAMS: &[ModulParamInfo] = &[
    ModulParamInfo { kurz: "Bend", name: "Pitchbend-Bereich (Halbtöne)", bereich: MIDI_BEND_BEREICH, bipolar: false },
    ModulParamInfo { kurz: "Okt", name: "Oktavlage", bereich: MIDI_OKTAVE, bipolar: true },
    ModulParamInfo { kurz: "Glide", name: "Portamento / Glide", bereich: MIDI_GLIDE_MS, bipolar: false },
    ModulParamInfo { kurz: "Retrig", name: "Retrigger bei Legato", bereich: MIDI_RETRIG, bipolar: false },
];

const VCO_PARAMS: &[ModulParamInfo] = &[
    ModulParamInfo { kurz: "Grob", name: "Grobstimmung (Halbtöne)", bereich: VCO_COARSE, bipolar: true },
    ModulParamInfo { kurz: "Fein", name: "Feinstimmung (Cent)", bereich: VCO_FINE, bipolar: true },
    ModulParamInfo { kurz: "PW", name: "Pulsbreite", bereich: VCO_PW, bipolar: false },
    ModulParamInfo { kurz: "TZFM", name: "Lin/TZ-FM-Tiefe", bereich: VCO_FM_AMT, bipolar: true },
    ModulParamInfo { kurz: "ExpFM", name: "Exp-FM-Tiefe", bereich: VCO_FM_AMT, bipolar: true },
    ModulParamInfo { kurz: "PWM", name: "PWM-Tiefe", bereich: VCO_FM_AMT, bipolar: true },
    ModulParamInfo { kurz: "FM-Art", name: "FM-Betriebsart (Linear / Thru-Zero)", bereich: VCO_TZFM_MODUS, bipolar: false },
    ModulParamInfo { kurz: "Drift", name: "Analoge Tonhöhen-Drift", bereich: VCO_DRIFT, bipolar: false },
];

const LADDER_PARAMS: &[ModulParamInfo] = &[
    ModulParamInfo { kurz: "Cutoff", name: "Grenzfrequenz", bereich: VCF_CUTOFF, bipolar: false },
    ModulParamInfo { kurz: "Reso", name: "Resonanz (Selbstoszillation > 92 %)", bereich: LADDER_RESO, bipolar: false },
    ModulParamInfo { kurz: "Drive", name: "Sättigungs-Antrieb", bereich: VCF_DRIVE, bipolar: false },
    ModulParamInfo { kurz: "CV 1", name: "CV-1-Attenuverter (Okt/V)", bereich: VCF_CV1, bipolar: true },
    ModulParamInfo { kurz: "CV 2", name: "CV-2-Attenuverter (Okt/V)", bereich: VCF_CV2, bipolar: true },
    ModulParamInfo { kurz: "Bass", name: "Bass-Kompensation", bereich: VCF_BASS_KOMP, bipolar: false },
];

const SVF_PARAMS: &[ModulParamInfo] = &[
    ModulParamInfo { kurz: "Cutoff", name: "Grenzfrequenz", bereich: SVF_CUTOFF, bipolar: false },
    ModulParamInfo { kurz: "Reso", name: "Resonanz", bereich: SVF_RESO, bipolar: false },
    ModulParamInfo { kurz: "CV 1", name: "CV-1-Attenuverter (Okt/V)", bereich: VCF_CV1, bipolar: true },
    ModulParamInfo { kurz: "CV 2", name: "CV-2-Attenuverter (Okt/V)", bereich: VCF_CV2, bipolar: true },
    ModulParamInfo { kurz: "Drive", name: "Interne Sättigung", bereich: SVF_DRIVE, bipolar: false },
];

const VCA_PARAMS: &[ModulParamInfo] = &[
    ModulParamInfo { kurz: "Pegel 1", name: "Kanal 1 CV-Tiefe", bereich: VCA_PEGEL, bipolar: false },
    ModulParamInfo { kurz: "Offs 1", name: "Kanal 1 Offset (Vorspannung)", bereich: VCA_OFFSET, bipolar: false },
    ModulParamInfo { kurz: "Pegel 2", name: "Kanal 2 CV-Tiefe", bereich: VCA_PEGEL, bipolar: false },
    ModulParamInfo { kurz: "Offs 2", name: "Kanal 2 Offset (Vorspannung)", bereich: VCA_OFFSET, bipolar: false },
    ModulParamInfo { kurz: "Kurve", name: "VCA-Kennlinie (Linear / Exponentiell)", bereich: VCA_KURVE, bipolar: false },
    ModulParamInfo { kurz: "Stereo", name: "Stereo-Kopplung (CV 1 steuert beide)", bereich: VCA_LINK, bipolar: false },
    ModulParamInfo { kurz: "Wärme", name: "Analoge Ausgangs-Sättigung", bereich: VCA_WAERME, bipolar: false },
];

const ADSR_PARAMS: &[ModulParamInfo] = &[
    ModulParamInfo { kurz: "A", name: "Attack", bereich: ADSR_ATTACK, bipolar: false },
    ModulParamInfo { kurz: "D", name: "Decay", bereich: ADSR_DECAY, bipolar: false },
    ModulParamInfo { kurz: "S", name: "Sustain", bereich: ADSR_SUSTAIN, bipolar: false },
    ModulParamInfo { kurz: "R", name: "Release", bereich: ADSR_RELEASE, bipolar: false },
    ModulParamInfo { kurz: "Retrig", name: "Retrigger", bereich: ADSR_RETRIG, bipolar: false },
    ModulParamInfo { kurz: "Loop", name: "Loop-Modus (zyklischer LFO)", bereich: ADSR_LOOP, bipolar: false },
];

const LFO_PARAMS: &[ModulParamInfo] = &[
    ModulParamInfo { kurz: "Rate", name: "Frequenz (Hz)", bereich: LFO_RATE_HZ, bipolar: false },
    ModulParamInfo { kurz: "Sync", name: "Tempo-Synchronisation", bereich: LFO_SYNC, bipolar: false },
    ModulParamInfo { kurz: "Teilung", name: "Notenwert (Tempo-Sync)", bereich: LFO_TEILUNG, bipolar: false },
    ModulParamInfo { kurz: "Welle", name: "Wellenform", bereich: LFO_WELLE, bipolar: false },
    ModulParamInfo { kurz: "RateCV", name: "Rate-CV-Tiefe (Okt/V)", bereich: LFO_RATE_CV, bipolar: true },
    ModulParamInfo { kurz: "Polar", name: "Bipolar / Unipolar", bereich: LFO_POLAR, bipolar: false },
    ModulParamInfo { kurz: "Phase", name: "Startphase", bereich: LFO_PHASE, bipolar: false },
];

const NOISE_PARAMS: &[ModulParamInfo] = &[
    ModulParamInfo { kurz: "Takt", name: "Interner S&H-Takt", bereich: NOISE_TAKT, bipolar: false },
    ModulParamInfo { kurz: "Rise", name: "Slew-Anstiegszeit", bereich: SLEW_ZEIT, bipolar: false },
    ModulParamInfo { kurz: "Fall", name: "Slew-Abfallzeit", bereich: SLEW_FALL, bipolar: false },
    ModulParamInfo { kurz: "Pegel", name: "Rausch-Pegel", bereich: NOISE_PEGEL, bipolar: false },
];

const MIX4_PARAMS: &[ModulParamInfo] = &[
    ModulParamInfo { kurz: "Ch 1", name: "Kanal 1 Attenuverter", bereich: MIX_CH12, bipolar: true },
    ModulParamInfo { kurz: "Ch 2", name: "Kanal 2 Attenuverter", bereich: MIX_CH12, bipolar: true },
    ModulParamInfo { kurz: "Ch 3", name: "Kanal 3 Attenuverter", bereich: MIX_CH34, bipolar: true },
    ModulParamInfo { kurz: "Ch 4", name: "Kanal 4 Attenuverter", bereich: MIX_CH34, bipolar: true },
    ModulParamInfo { kurz: "Offset", name: "Master-Gleichspannungsoffset", bereich: MIX_OFFSET, bipolar: true },
];

const SCOPE_PARAMS: &[ModulParamInfo] = &[
    ModulParamInfo { kurz: "Modus", name: "Darstellung (Dual-Trace / X-Y)", bereich: SCOPE_MODUS, bipolar: false },
    ModulParamInfo { kurz: "Zeit", name: "Zeitbasis", bereich: SCOPE_ZEIT, bipolar: false },
    ModulParamInfo { kurz: "Trig", name: "Trigger-Modus", bereich: SCOPE_TRIG, bipolar: false },
    ModulParamInfo { kurz: "Zoom", name: "Vertikale Skalierung", bereich: SCOPE_SKALA, bipolar: false },
];

const OUT_PARAMS: &[ModulParamInfo] = &[
    ModulParamInfo { kurz: "Pegel", name: "Ausgangspegel", bereich: OUT_PEGEL_DB, bipolar: false },
    ModulParamInfo { kurz: "Pan", name: "Panorama", bereich: OUT_PAN, bipolar: true },
    ModulParamInfo { kurz: "Clip", name: "ADAA1-Soft-Clipper / Wärme", bereich: OUT_DRIVE, bipolar: false },
    ModulParamInfo { kurz: "DC", name: "DC-Blocker (< −80 dBFS)", bereich: OUT_DC_BLOCK, bipolar: false },
];

impl ModulArt {
    pub const ALLE: [ModulArt; 11] = [
        ModulArt::MidiCv,
        ModulArt::AnalogVco,
        ModulArt::LadderVcf,
        ModulArt::SvfVcf,
        ModulArt::DualVca,
        ModulArt::Adsr,
        ModulArt::Lfo,
        ModulArt::NoiseShSlew,
        ModulArt::Mixer4,
        ModulArt::MiniScope,
        ModulArt::StereoOutput,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            ModulArt::MidiCv => "MIDI→CV",
            ModulArt::AnalogVco => "Analog-VCO",
            ModulArt::LadderVcf => "24-dB-Ladder",
            ModulArt::SvfVcf => "12-dB-SVF",
            ModulArt::DualVca => "Dual-VCA",
            ModulArt::Adsr => "ADSR",
            ModulArt::Lfo => "LFO",
            ModulArt::NoiseShSlew => "Noise·S&H·Slew",
            ModulArt::Mixer4 => "4-Ch Mixer",
            ModulArt::MiniScope => "Mini-Scope",
            ModulArt::StereoOutput => "Stereo-Out",
        }
    }

    pub const fn beschreibung(self) -> &'static str {
        match self {
            ModulArt::MidiCv => "1V/Oct, Gate, Trigger, Velocity, Mod, Bend, AT",
            ModulArt::AnalogVco => "PolyBLEP Sin/Tri/Säge/PWM/Sub, TZFM, Sync, Drift",
            ModulArt::LadderVcf => "ZDF 4-Pol-Ladder mit Selbstoszillation & Drive",
            ModulArt::SvfVcf => "ZDF State-Variable-Filter mit LP/BP/HP/Notch",
            ModulArt::DualVca => "2× VCA (Lin/Exp), Stereo-Link, analoge Wärme",
            ModulArt::Adsr => "Exponentielle Hüllkurve mit Retrigger & Loop",
            ModulArt::Lfo => "Frei / Tempo-Sync, 5 Wellen, Rate-CV, Clock",
            ModulArt::NoiseShSlew => "Weiß/Rosa, Sample-&-Hold, Rise/Fall-Slew",
            ModulArt::Mixer4 => "4 bipolare Attenuverter + Offset (Audio & CV)",
            ModulArt::MiniScope => "Live-Oszilloskop (Dual-Trace & X/Y-Lissajous)",
            ModulArt::StereoOutput => "Stereo-Ausgang mit Pan, ADAA1-Clip & DC-Blocker",
        }
    }

    pub const fn kategorie(self) -> ModulKategorie {
        match self {
            ModulArt::MidiCv | ModulArt::AnalogVco => ModulKategorie::Quellen,
            ModulArt::LadderVcf | ModulArt::SvfVcf => ModulKategorie::Filter,
            ModulArt::DualVca => ModulKategorie::Dynamik,
            ModulArt::Adsr | ModulArt::Lfo | ModulArt::NoiseShSlew => ModulKategorie::Modulation,
            ModulArt::Mixer4 | ModulArt::MiniScope => ModulKategorie::Utility,
            ModulArt::StereoOutput => ModulKategorie::Ausgang,
        }
    }

    /// Eurorack-Breite in HP-Einheiten (1 HP ≈ 13,5 pt).
    pub const fn hp(self) -> u8 {
        match self {
            ModulArt::MidiCv => 10,
            ModulArt::AnalogVco => 15,
            ModulArt::LadderVcf => 13,
            ModulArt::SvfVcf => 13,
            ModulArt::DualVca => 13,
            ModulArt::Adsr => 12,
            ModulArt::Lfo => 13,
            ModulArt::NoiseShSlew => 14,
            ModulArt::Mixer4 => 12,
            ModulArt::MiniScope => 17,
            ModulArt::StereoOutput => 12,
        }
    }

    pub const fn eingaenge(self) -> &'static [PortInfo] {
        match self {
            ModulArt::MidiCv => PORTS_LEER,
            ModulArt::AnalogVco => VCO_EIN,
            ModulArt::LadderVcf => VCF_EIN,
            ModulArt::SvfVcf => VCF_EIN,
            ModulArt::DualVca => VCA_EIN,
            ModulArt::Adsr => ADSR_EIN,
            ModulArt::Lfo => LFO_EIN,
            ModulArt::NoiseShSlew => NOISE_EIN,
            ModulArt::Mixer4 => MIX4_EIN,
            ModulArt::MiniScope => SCOPE_EIN,
            ModulArt::StereoOutput => OUT_EIN,
        }
    }

    pub const fn ausgaenge(self) -> &'static [PortInfo] {
        match self {
            ModulArt::MidiCv => MIDI_AUS,
            ModulArt::AnalogVco => VCO_AUS,
            ModulArt::LadderVcf => LADDER_AUS,
            ModulArt::SvfVcf => SVF_AUS,
            ModulArt::DualVca => VCA_AUS,
            ModulArt::Adsr => ADSR_AUS,
            ModulArt::Lfo => LFO_AUS,
            ModulArt::NoiseShSlew => NOISE_AUS,
            ModulArt::Mixer4 => MIX4_AUS,
            ModulArt::MiniScope => SCOPE_AUS,
            ModulArt::StereoOutput => PORTS_LEER,
        }
    }

    pub const fn parameter(self) -> &'static [ModulParamInfo] {
        match self {
            ModulArt::MidiCv => MIDI_PARAMS,
            ModulArt::AnalogVco => VCO_PARAMS,
            ModulArt::LadderVcf => LADDER_PARAMS,
            ModulArt::SvfVcf => SVF_PARAMS,
            ModulArt::DualVca => VCA_PARAMS,
            ModulArt::Adsr => ADSR_PARAMS,
            ModulArt::Lfo => LFO_PARAMS,
            ModulArt::NoiseShSlew => NOISE_PARAMS,
            ModulArt::Mixer4 => MIX4_PARAMS,
            ModulArt::MiniScope => SCOPE_PARAMS,
            ModulArt::StereoOutput => OUT_PARAMS,
        }
    }

    pub fn standard_werte(self) -> Vec<f64> {
        self.parameter().iter().map(|p| p.bereich.standard).collect()
    }
}

/// Wählbare Stimmenzahl (alle Patchkabel arbeiten transparent polyphon je Stimme).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModularStimmen {
    Mono,
    Zwei,
    #[default]
    Vier,
    Sechs,
    Acht,
}

impl ModularStimmen {
    pub const ALLE: [ModularStimmen; 5] = [
        ModularStimmen::Mono,
        ModularStimmen::Zwei,
        ModularStimmen::Vier,
        ModularStimmen::Sechs,
        ModularStimmen::Acht,
    ];
    pub const NAMEN: [&'static str; 5] = ["Mono", "2", "4", "6", "8"];

    pub const fn anzahl(self) -> usize {
        match self {
            ModularStimmen::Mono => 1,
            ModularStimmen::Zwei => 2,
            ModularStimmen::Vier => 4,
            ModularStimmen::Sechs => 6,
            ModularStimmen::Acht => 8,
        }
    }

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(ModularStimmen::Vier)
    }
}

/// Eine einzelne Modul-Instanz im Eurorack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModulInstanz {
    pub id: u32,
    pub art: ModulArt,
    /// Rack-Reihe (`0` = oben, `1` = unten)
    #[serde(default)]
    pub reihe: u8,
    /// Reihenfolge innerhalb der Reihe
    #[serde(default)]
    pub spalte: u16,
    /// Parameterwerte in Reihenfolge von `art.parameter()`
    #[serde(default)]
    pub werte: Vec<f64>,
}

impl ModulInstanz {
    pub fn neu(id: u32, art: ModulArt, reihe: u8, spalte: u16) -> Self {
        ModulInstanz {
            id,
            art,
            reihe: reihe.min(1),
            spalte,
            werte: art.standard_werte(),
        }
    }

    /// Liest einen Parameterwert sicher begrenzt (Standardwert bei fehlendem Index oder `NaN`).
    pub fn wert(&self, idx: usize) -> f64 {
        let Some(info) = self.art.parameter().get(idx) else {
            return 0.0;
        };
        let roh = self.werte.get(idx).copied().unwrap_or(info.bereich.standard);
        info.bereich.begrenzen(roh)
    }

    /// Setzt einen Parameterwert sicher begrenzt.
    pub fn setzen(&mut self, idx: usize, wert: f64) -> bool {
        let params = self.art.parameter();
        let Some(info) = params.get(idx) else {
            return false;
        };
        if self.werte.len() < params.len() {
            let start = self.werte.len();
            for p in &params[start..] {
                self.werte.push(p.bereich.standard);
            }
        }
        self.werte[idx] = info.bereich.begrenzen(wert);
        true
    }
}

/// Ein Patchkabel von einer Ausgangsbuchse zu einer Eingangsbuchse.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PatchKabel {
    pub id: u32,
    pub quelle_modul: u32,
    pub quelle_port: u8,
    pub ziel_modul: u32,
    pub ziel_port: u8,
    /// Farbindex `0..MODULAR_KABEL_FARBEN`
    #[serde(default)]
    pub farbe: u8,
}

fn standard_transparenz() -> f64 {
    0.85
}

fn ist_standard_transparenz(v: &f64) -> bool {
    (*v - 0.85).abs() < 1e-9
}

fn ist_null_f64(v: &f64) -> bool {
    *v == 0.0
}

/// Vollständiger, serialisierbarer Zustand eines **OSYNTH Modular**-Instruments.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModularEinstellung {
    #[serde(default)]
    pub stimmen: ModularStimmen,
    /// Globaler Master-Pegel (dB, zusätzlich zum `Stereo-Out`-Modul; in Inline-Karte & Automation)
    #[serde(default, skip_serializing_if = "ist_null_f64")]
    pub master_db: f64,
    /// Sichtbarkeit der Bezier-Patchkabel (`0.15..=1.0`, reine Ansichtseinstellung)
    #[serde(default = "standard_transparenz", skip_serializing_if = "ist_standard_transparenz")]
    pub kabel_transparenz: f64,
    /// Name des zuletzt geladenen Werks-Presets (nur Anzeige)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub preset_name: String,
    #[serde(default)]
    pub module: Vec<ModulInstanz>,
    #[serde(default)]
    pub kabel: Vec<PatchKabel>,
    #[serde(default = "eins_u32")]
    pub naechste_modul_id: u32,
    #[serde(default = "eins_u32")]
    pub naechste_kabel_id: u32,
}

fn eins_u32() -> u32 {
    1
}

impl Default for ModularEinstellung {
    fn default() -> Self {
        presets::init_patch()
    }
}

impl ModularEinstellung {
    /// Leeres Rack ohne Module und Kabel (für den Aufbau eigener Presets).
    pub fn leer() -> Self {
        ModularEinstellung {
            stimmen: ModularStimmen::Vier,
            master_db: 0.0,
            kabel_transparenz: 0.85,
            preset_name: String::new(),
            module: Vec::new(),
            kabel: Vec::new(),
            naechste_modul_id: 1,
            naechste_kabel_id: 1,
        }
    }

    /// Modul nach ID suchen.
    pub fn modul(&self, id: u32) -> Option<&ModulInstanz> {
        self.module.iter().find(|m| m.id == id)
    }

    /// Modul nach ID veränderlich suchen.
    pub fn modul_mut(&mut self, id: u32) -> Option<&mut ModulInstanz> {
        self.module.iter_mut().find(|m| m.id == id)
    }

    /// Neues Modul in der angegebenen Reihe (`0` oder `1`) hinten anfügen.
    pub fn modul_hinzufuegen(&mut self, art: ModulArt, reihe: u8) -> Option<u32> {
        if self.module.len() >= MODULAR_MAX_MODULE {
            return None;
        }
        let reihe = reihe.min(1);
        let max_spalte = self
            .module
            .iter()
            .filter(|m| m.reihe == reihe)
            .map(|m| m.spalte)
            .max()
            .map(|s| s.saturating_add(1))
            .unwrap_or(0);
        let id = self.naechste_modul_id.max(1);
        self.naechste_modul_id = id.saturating_add(1);
        self.module.push(ModulInstanz::neu(id, art, reihe, max_spalte));
        self.spalten_normalisieren();
        Some(id)
    }

    /// Modul entfernen und alle daran angeschlossenen Patchkabel sauber mitlöschen.
    pub fn modul_entfernen(&mut self, modul_id: u32) -> bool {
        let vorher = self.module.len();
        self.module.retain(|m| m.id != modul_id);
        if self.module.len() == vorher {
            return false;
        }
        self.kabel
            .retain(|k| k.quelle_modul != modul_id && k.ziel_modul != modul_id);
        self.spalten_normalisieren();
        true
    }

    /// Modul innerhalb seiner Reihe um `schritt` (−1 links, +1 rechts) verschieben.
    pub fn modul_verschieben(&mut self, modul_id: u32, schritt: i32) -> bool {
        let Some(reihe) = self.modul(modul_id).map(|m| m.reihe) else {
            return false;
        };
        let mut ids: Vec<u32> = self
            .module
            .iter()
            .filter(|m| m.reihe == reihe)
            .map(|m| (m.spalte, m.id))
            .collect::<Vec<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .into_iter()
            .map(|(_, id)| id)
            .collect();
        // Nach Spalte sortieren
        ids.sort_by_key(|id| {
            let m = self.modul(*id).unwrap();
            (m.spalte, m.id)
        });
        let Some(pos) = ids.iter().position(|&id| id == modul_id) else {
            return false;
        };
        let ziel = (pos as i32 + schritt).clamp(0, (ids.len() as i32 - 1).max(0)) as usize;
        if ziel == pos {
            return false;
        }
        let elem = ids.remove(pos);
        ids.insert(ziel, elem);
        for (sp, id) in ids.into_iter().enumerate() {
            if let Some(m) = self.modul_mut(id) {
                m.spalte = sp as u16;
            }
        }
        true
    }

    /// Modul in die andere Rack-Reihe (`0` ↔ `1`) verschieben.
    pub fn modul_reihe_wechseln(&mut self, modul_id: u32, ziel_reihe: u8) -> bool {
        let ziel_reihe = ziel_reihe.min(1);
        let Some(akt) = self.modul(modul_id).map(|m| m.reihe) else {
            return false;
        };
        if akt == ziel_reihe {
            return false;
        }
        let max_spalte = self
            .module
            .iter()
            .filter(|m| m.reihe == ziel_reihe)
            .map(|m| m.spalte)
            .max()
            .map(|s| s.saturating_add(1))
            .unwrap_or(0);
        if let Some(m) = self.modul_mut(modul_id) {
            m.reihe = ziel_reihe;
            m.spalte = max_spalte;
        }
        self.spalten_normalisieren();
        true
    }

    /// Spaltennummern je Reihe lückenlos auf `0, 1, 2, …` bringen.
    pub fn spalten_normalisieren(&mut self) {
        for r in 0..=1u8 {
            let mut reihe_ids: Vec<(u16, u32)> = self
                .module
                .iter()
                .filter(|m| m.reihe == r)
                .map(|m| (m.spalte, m.id))
                .collect();
            reihe_ids.sort();
            for (idx, (_, id)) in reihe_ids.into_iter().enumerate() {
                if let Some(m) = self.modul_mut(id) {
                    m.spalte = idx as u16;
                }
            }
        }
    }

    /// Module einer Reihe in Anzeige-Reihenfolge (`spalte`, dann `id`).
    pub fn reihe_module(&self, reihe: u8) -> Vec<u32> {
        let mut v: Vec<(u16, u32)> = self
            .module
            .iter()
            .filter(|m| m.reihe == reihe)
            .map(|m| (m.spalte, m.id))
            .collect();
        v.sort();
        v.into_iter().map(|(_, id)| id).collect()
    }

    /// Patchkabel zwischen einer Ausgangsbuchse und einer Eingangsbuchse verbinden.
    /// Multi-Out (mehrere Kabel am Ausgang), Summierung (mehrere Kabel am Eingang) und
    /// Rückkopplungen (Feedback-Schleifen) sind ausdrücklich erlaubt; identische Duplikate werden
    /// vermieden.
    pub fn kabel_verbinden(
        &mut self,
        quelle_modul: u32,
        quelle_port: u8,
        ziel_modul: u32,
        ziel_port: u8,
    ) -> Option<u32> {
        if self.kabel.len() >= MODULAR_MAX_KABEL {
            return None;
        }
        let qm = self.modul(quelle_modul)?;
        let zm = self.modul(ziel_modul)?;
        if usize::from(quelle_port) >= qm.art.ausgaenge().len()
            || usize::from(ziel_port) >= zm.art.eingaenge().len()
        {
            return None;
        }
        if self.kabel.iter().any(|k| {
            k.quelle_modul == quelle_modul
                && k.quelle_port == quelle_port
                && k.ziel_modul == ziel_modul
                && k.ziel_port == ziel_port
        }) {
            return None;
        }
        let id = self.naechste_kabel_id.max(1);
        self.naechste_kabel_id = id.saturating_add(1);
        let farbe = ((id - 1) as usize % MODULAR_KABEL_FARBEN) as u8;
        self.kabel.push(PatchKabel {
            id,
            quelle_modul,
            quelle_port,
            ziel_modul,
            ziel_port,
            farbe,
        });
        Some(id)
    }

    /// Ein einzelnes Kabel per ID abziehen.
    pub fn kabel_trennen(&mut self, kabel_id: u32) -> bool {
        let n = self.kabel.len();
        self.kabel.retain(|k| k.id != kabel_id);
        self.kabel.len() < n
    }

    /// Das zuletzt gesteckte Kabel an einer Buchse abziehen (Rechtsklick auf Buchse).
    pub fn buchse_trennen_letztes(&mut self, modul_id: u32, ist_ausgang: bool, port: u8) -> bool {
        let pos = self.kabel.iter().rposition(|k| {
            if ist_ausgang {
                k.quelle_modul == modul_id && k.quelle_port == port
            } else {
                k.ziel_modul == modul_id && k.ziel_port == port
            }
        });
        if let Some(i) = pos {
            self.kabel.remove(i);
            true
        } else {
            false
        }
    }

    /// Alle Kabel an einer Buchse abziehen (Umschalt+Rechtsklick).
    pub fn buchse_alle_trennen(&mut self, modul_id: u32, ist_ausgang: bool, port: u8) -> usize {
        let vorher = self.kabel.len();
        self.kabel.retain(|k| {
            if ist_ausgang {
                !(k.quelle_modul == modul_id && k.quelle_port == port)
            } else {
                !(k.ziel_modul == modul_id && k.ziel_port == port)
            }
        });
        vorher - self.kabel.len()
    }

    /// Parameter-Abfrage für die globale `EigenGeraet`-Parameter-Schnittstelle.
    pub fn wert(&self, id: u32) -> Option<f64> {
        match id {
            modular_param::MASTER_DB => Some(self.master_db),
            modular_param::STIMMEN => Some(self.stimmen as usize as f64),
            _ => None,
        }
    }

    /// Parameter setzen für die globale `EigenGeraet`-Parameter-Schnittstelle.
    pub fn setzen(&mut self, id: u32, wert: f64) {
        match id {
            modular_param::MASTER_DB => self.master_db = wert.clamp(-60.0, 12.0),
            modular_param::STIMMEN => self.stimmen = ModularStimmen::aus_index(wert.round() as usize),
            _ => {}
        }
    }
}

/// Feste globale Parameter-IDs von OSYNTH Modular (Automation, Messplatz & Inline-Karte).
pub mod modular_param {
    use super::ModularStimmen;
    use crate::geraete::{ParamBereich, ParamEinheit};

    /// Globaler Master-Pegel (−60…+12 dB)
    pub const MASTER_DB: u32 = 0;
    /// Stimmenzahl (`Mono`, `2`, `4`, `6`, `8`)
    pub const STIMMEN: u32 = 1;
    /// Anzahl der globalen Parameter-IDs
    pub const ANZAHL: u32 = 2;

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        match id {
            MASTER_DB => Some(ParamBereich::linear(-60.0, 12.0, 0.0, ParamEinheit::Db)),
            STIMMEN => Some(ParamBereich::auswahl(&ModularStimmen::NAMEN, 2)),
            _ => None,
        }
    }

    pub fn name(id: u32) -> Option<&'static str> {
        match id {
            MASTER_DB => Some("Master-Pegel"),
            STIMMEN => Some("Stimmen"),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EigenArt, EigenGeraet};

    #[test]
    fn alle_module_haben_gueltige_metadaten() {
        for art in ModulArt::ALLE {
            assert!(!art.name().is_empty());
            assert!(!art.beschreibung().is_empty());
            assert!(art.eingaenge().len() <= MODULAR_MAX_PORTS);
            assert!(art.ausgaenge().len() <= MODULAR_MAX_PORTS);
            assert!(art.parameter().len() <= MODULAR_MAX_PARAMS);
            assert!(art.hp() >= 8);
            let std_w = art.standard_werte();
            assert_eq!(std_w.len(), art.parameter().len());
            for (p, w) in art.parameter().iter().zip(std_w.iter()) {
                assert!(w.is_finite());
                assert_eq!(p.bereich.begrenzen(*w), *w);
            }
        }
    }

    #[test]
    fn modul_hinzufuegen_verschieben_verkabeln_und_entfernen() {
        let mut e = ModularEinstellung::leer();
        let m_midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
        let m_vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
        let m_vcf = e.modul_hinzufuegen(ModulArt::LadderVcf, 0).unwrap();
        let m_out = e.modul_hinzufuegen(ModulArt::StereoOutput, 1).unwrap();

        assert_eq!(e.reihe_module(0), vec![m_midi, m_vco, m_vcf]);
        assert_eq!(e.reihe_module(1), vec![m_out]);

        assert!(e.modul_verschieben(m_vcf, -1));
        assert_eq!(e.reihe_module(0), vec![m_midi, m_vcf, m_vco]);

        // Multi-Out + Feedback + reguläre Verbindung
        let k1 = e.kabel_verbinden(m_midi, 0, m_vco, 0).unwrap();
        let k2 = e.kabel_verbinden(m_midi, 0, m_vcf, 1).unwrap(); // Multi-Out!
        assert_ne!(k1, k2);
        // Duplikat abgewiesen
        assert!(e.kabel_verbinden(m_midi, 0, m_vco, 0).is_none());
        // Feedback erlaubt
        let k_fb = e.kabel_verbinden(m_vcf, 0, m_vco, 2).unwrap();
        assert!(k_fb > 0);

        // Entfernen des VCO räumt dessen Kabel mit ab
        assert!(e.modul_entfernen(m_vco));
        assert!(e.kabel.iter().all(|k| k.quelle_modul != m_vco && k.ziel_modul != m_vco));
        assert_eq!(e.kabel.len(), 1);
    }

    #[test]
    fn alle_werks_presets_sind_valide_und_roundtrip_faehig() {
        assert!(
            MODULAR_WERKS_PRESETS.len() >= 16,
            "Mindestens 16 Werks-Presets gefordert, vorhanden: {}",
            MODULAR_WERKS_PRESETS.len()
        );
        for info in MODULAR_WERKS_PRESETS {
            let p = modular_werks_preset(info.name).unwrap_or_else(|| panic!("Preset fehlt: {}", info.name));
            assert_eq!(p.preset_name, info.name);
            assert!(!p.module.is_empty(), "Preset {} ohne Module", info.name);
            assert!(!p.kabel.is_empty(), "Preset {} ohne Kabel", info.name);
            assert!(
                p.module.iter().any(|m| m.art == ModulArt::StereoOutput),
                "Preset {} hat keinen Stereo-Out",
                info.name
            );
            // Alle Kabel zeigen auf gültige Module & Ports
            for k in &p.kabel {
                let q = p.modul(k.quelle_modul).expect("Quell-Modul fehlt");
                let z = p.modul(k.ziel_modul).expect("Ziel-Modul fehlt");
                assert!((k.quelle_port as usize) < q.art.ausgaenge().len());
                assert!((k.ziel_port as usize) < z.art.eingaenge().len());
            }
            // JSON-Roundtrip über EigenGeraet::Modular
            let eg = EigenGeraet::Modular(Box::new(p.clone()));
            let json = serde_json::to_string(&eg).unwrap();
            let wieder = EigenGeraet::aus_json(&json).unwrap();
            assert_eq!(wieder, eg, "Roundtrip fehlgeschlagen für {}", info.name);
            assert_eq!(wieder.art(), Some(EigenArt::Modular));
        }
    }
}
