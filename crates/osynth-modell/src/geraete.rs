//! Eigene Geräte von OSYNTH (OSY-29 Kanal-EQ, OSY-58 Kompressor): Einstellungen als reine Daten.
//!
//! Ein eigenes Gerät steht wie ein fremdes Plugin als [`Plugin`](crate::Plugin) in der
//! Geräte-Kette, mit `format == PluginFormat::Eigen` und den Einstellungen in `Plugin::eigen`.
//! Es läuft in der Engine selbst (Crate `osynth-geraete`), nicht in einem eigenen Prozess, und
//! hat keinen opaken Zustand: **Die Einstellungen im Modell sind die Wahrheit.** Speichern,
//! Versionen und Undo wirken damit ohne Zutun.
//!
//! ## Parameter
//! Jede automatisierbare Einstellung hat eine feste **Parameter-ID** (`u32`) und einen
//! [`ParamBereich`] (natürlicher Wertebereich, Skala, Einheit). Darüber sprechen Automation,
//! Makros und der Audio-Thread mit dem Gerät:
//!
//! * [`EigenGeraet::wert`] / [`EigenGeraet::setzen`]: natürlicher Wert (dB, Hz, ms, Stufe …).
//! * [`ParamBereich::normiert`] / [`ParamBereich::wert`]: Umrechnung auf 0…1 wie bei fremden
//!   Plugins (`AutomationsZiel::Parameter`, `Befehl::PluginParameter`).
//! * [`param_bereich`] ist frei von Speicherreservierung (Audio-Thread).
//!
//! IDs sind Vertrag und bleiben für immer: neue Parameter bekommen neue Nummern.
//!
//! ## Namen
//! Eigene Namen, keine von Apple oder FabFilter. Alle sichtbaren Namen stehen in diesem Modul
//! an einer Stelle (`name()`-Funktionen) und sind leicht zu ändern.
use serde::{Deserialize, Serialize};

/// `Plugin::plugin_id` des Kanal-EQ
pub const EQ_KENNUNG: &str = "osynth.kanal-eq";
/// `Plugin::plugin_id` des Kompressors
pub const KOMP_KENNUNG: &str = "osynth.kompressor";
/// `Plugin::plugin_id` des Kanal-Werkzeugs (OSY-30)
pub const WERKZEUG_KENNUNG: &str = "osynth.werkzeug";
/// `Plugin::plugin_id` des Limiters (OSY-60)
pub const LIMITER_KENNUNG: &str = "osynth.limiter";
/// `Plugin::plugin_id` der Multiband-Dynamik (OSY-61)
pub const MULTIBAND_KENNUNG: &str = "osynth.multiband";
/// `Plugin::plugin_id` des OSYNTH Samplers (OSY-99)
pub use crate::sampler::{SAMPLER_KENNUNG, SamplerEinstellung, sampler_param};
/// Clipper (OSY-108), Transient-Shaper (OSY-109), Dreiband-Kompressor auf- und abwärts (OSY-110)
pub use crate::klein::{
    AUFAB_BAENDER, AUFAB_BAND_NAMEN, AUFAB_KENNUNG, AUFAB_NAME, AUFAB_TRENNUNG_HZ, AufAbBand, AufAbEinstellung, CLIPPER_KENNUNG, ClipEinstellung, ClipUeberabtastung, TRANSIENT_ATTACK_MAX_DB,
    TRANSIENT_KENNUNG, TRANSIENT_SUSTAIN_MAX_DB, TransientEinstellung, aufab_param, clip_kennlinie, clip_param, transient_param,
};
/// OSYNTH L-Faux (OSY-112): Kurvenformer, Trance-Gate, Filter- und Pan-Modulator
pub use crate::lfo::{
    LFO_KENNUNG, LFO_MAX_PUNKTE, LFO_NAME, LFO_WERKS_GRUPPEN, LFO_WERKS_PRESETS, LfoEinstellung, LfoFilterTyp, LfoPunkt, LfoRate, LfoTriggerModus,
    LfoWerksPresetInfo, lfo_krumm_aus_mitte, lfo_kurve_bereinigen, lfo_kurve_wert, lfo_kurve_wert_geklemmt, lfo_param, lfo_preset_kanonisch,
    lfo_segment_faktor, lfo_swing_phase, lfo_werks_preset,
};
/// OSYNTH Raumhall (OSY-124): Flaggschiff-Reverb mit 5 Topologien und 3 Ären
pub use crate::reverb::{
    REVERB_KENNUNG, REVERB_NAME, REVERB_WERKS_GRUPPEN, REVERB_WERKS_PRESETS, ReverbAera, ReverbEinstellung, ReverbModus, ReverbPreDelayNote,
    ReverbShimmerIntervall, ReverbWerksPresetInfo, reverb_param, reverb_werks_preset,
};
/// OSYNTH Echo (OSY-125): Flaggschiff-Delay mit 5 Klang-Charakteren inkl. Tape, BBD, Lo-Fi & Freq-Shift
pub use crate::delay::{
    DELAY_KENNUNG, DELAY_NAME, DELAY_WERKS_GRUPPEN, DELAY_WERKS_PRESETS, DelayCharakter, DelayEinstellung, DelayNote, DelayStereoModus,
    DelayWerksPresetInfo, DelayZeitWechsel, delay_param, delay_werks_preset,
};
/// OSYNTH Modulations-FX (OSY-139): Chorus, Flanger & Phaser
pub use crate::chorus::{
    CHORUS_KENNUNG, CHORUS_NAME, CHORUS_WERKS_GRUPPEN, CHORUS_WERKS_PRESETS, ChorusCharakter, ChorusEinstellung,
    ChorusModus, ChorusWerksPresetInfo, chorus_param, chorus_werks_preset,
};
pub use crate::flanger::{
    FLANGER_KENNUNG, FLANGER_NAME, FLANGER_TZF_LATENZ_S, FLANGER_WERKS_GRUPPEN, FLANGER_WERKS_PRESETS,
    FlangerEinstellung, FlangerModus, FlangerWerksPresetInfo, flanger_param, flanger_werks_preset,
};
pub use crate::modulation::ModNote;
pub use crate::phaser::{
    PHASER_KENNUNG, PHASER_NAME, PHASER_WERKS_GRUPPEN, PHASER_WERKS_PRESETS, PhaserCharakter, PhaserEinstellung,
    PhaserModus, PhaserWerksPresetInfo, phaser_param, phaser_werks_preset,
};
/// OSYNTH Analyse (OSY-111): Modulares Metering- & Visualisierungs-Plugin
pub use crate::analyse::{
    ANALYSE_KENNUNG, ANALYSE_NAME, ANALYSE_WERKS_GRUPPEN, ANALYSE_WERKS_PRESETS, AnalyseAbhoeren,
    AnalyseEinstellung, AnalyseLayout, AnalyseModul, AnalyseRackBreite, AnalyseWerksPresetInfo,
    GoniometerModus, GoniometerTrail, LautheitZiel, OszilloskopKanal, OszilloskopModus,
    OszilloskopTeilung, SpektrogrammQuelle, SpektrumAbfall, SpektrumFft, SpektrumGlaettung,
    SpektrumKanal, SpektrumNeigung, analyse_param, analyse_werks_preset,
};
/// OSYNTH Modular (OSY-233, Welle 1): Analoger Eurorack-Synthesizer mit freien Patchkabeln
pub use crate::modular::{
    MODULAR_KENNUNG, MODULAR_NAME, MODULAR_WERKS_GRUPPEN, MODULAR_WERKS_PRESETS, ModulArt,
    ModulInstanz, ModulKategorie, ModularEinstellung, ModularStimmen, PatchKabel, modular_param,
    modular_werks_preset,
};
/// OSYNTH Opto-2A (OSY-231): Röhren-Opto-Leveler mit T4B-Gedächtnis-Zelle & R37-Emphasis
pub use crate::opto2a::{
    OPTO2A_KENNUNG, OPTO2A_NAME, OPTO2A_WERKS_GRUPPEN, OPTO2A_WERKS_PRESETS, Opto2aEinstellung,
    Opto2aModus, Opto2aStereoModus, Opto2aVuModus, Opto2aWerksPresetInfo, opto2a_param,
    opto2a_werks_preset,
};
/// OSYNTH Passiv-EQ 1A (OSY-232): Passiver LC/RC-Programm-EQ mit Röhren-/Übertrager-Aufholstufe
pub use crate::passiv_eq1a::{
    PASSIV_EQ1A_KENNUNG, PASSIV_EQ1A_NAME, PASSIV_EQ1A_WERKS_GRUPPEN, PASSIV_EQ1A_WERKS_PRESETS,
    PassivAttenFreq, PassivEq1aEinstellung, PassivEq1aWerksPresetInfo, PassivHighFreq,
    PassivKanalModus, PassivLowFreq, PassivRoehreModus, passiv_eq1a_param,
    passiv_eq1a_werks_preset,
};
/// `Plugin::hersteller` der eigenen Geräte
pub const EIGEN_HERSTELLER: &str = "OSYNTH";

/// Verlustfreier Bypass-Platzhalter für ein unbekanntes oder aus einer neueren OSYNTH-Version
/// stammendes eigenes Gerät (z. B. unbekanntes `"art"` oder neuere Feld-/Enum-Varianten).
///
/// Beim Speichern wird `roh` unverändert zurückgeschrieben, sodass keine Einstellungen verloren
/// gehen, während die Engine das Gerät latenzfrei umgeht.
#[derive(Clone, Debug, PartialEq)]
pub struct UnbekanntesEigenGeraet {
    /// Originales `"art"`-Feld aus dem Projekt-JSON (z. B. `"lfo_tool"`, `"neuer_synth"`)
    pub art: String,
    /// Vollständiges Original-JSON-Objekt für verlustfreie Rückspeicherung
    pub roh: serde_json::Value,
    /// Optionale Diagnose, falls `"art"` bekannt war, aber innere Felder nicht passten
    pub ursache: Option<String>,
}

/// Einstellungen eines eigenen Geräts.
#[derive(Clone, Debug, PartialEq)]
pub enum EigenGeraet {
    KanalEq(EqEinstellung),
    Kompressor(KompEinstellung),
    Werkzeug(WerkzeugEinstellung),
    Limiter(LimiterEinstellung),
    Multiband(MbEinstellung),
    Sampler(Box<SamplerEinstellung>),
    Clipper(ClipEinstellung),
    Transient(TransientEinstellung),
    AufAb(AufAbEinstellung),
    LfoTool(Box<LfoEinstellung>),
    /// OSYNTH Raumhall (OSY-124)
    Reverb(Box<ReverbEinstellung>),
    /// OSYNTH Echo (OSY-125)
    Delay(Box<DelayEinstellung>),
    /// OSYNTH Chorus (OSY-139)
    Chorus(Box<ChorusEinstellung>),
    /// OSYNTH Flanger (OSY-139)
    Flanger(Box<FlangerEinstellung>),
    /// OSYNTH Phaser (OSY-139)
    Phaser(Box<PhaserEinstellung>),
    /// OSYNTH Analyse (OSY-111)
    Analyse(Box<AnalyseEinstellung>),
    /// OSYNTH Modular (OSY-233, Welle 1)
    Modular(Box<ModularEinstellung>),
    /// OSYNTH Opto-2A (OSY-231)
    Opto2a(Box<Opto2aEinstellung>),
    /// OSYNTH Passiv-EQ 1A (OSY-232)
    PassivEq1a(Box<PassivEq1aEinstellung>),
    /// Vorwärtskompatibler Bypass-Platzhalter (verlustfrei)
    Unbekannt(Box<UnbekanntesEigenGeraet>),
}

#[derive(Deserialize)]
#[serde(tag = "art", rename_all = "snake_case")]
enum EigenGeraetBekannt {
    KanalEq(EqEinstellung),
    Kompressor(KompEinstellung),
    Werkzeug(WerkzeugEinstellung),
    Limiter(LimiterEinstellung),
    Multiband(MbEinstellung),
    Sampler(Box<SamplerEinstellung>),
    Clipper(ClipEinstellung),
    Transient(TransientEinstellung),
    AufAb(AufAbEinstellung),
    #[serde(alias = "l_faux")]
    LfoTool(Box<LfoEinstellung>),
    #[serde(alias = "raumhall")]
    Reverb(Box<ReverbEinstellung>),
    #[serde(alias = "echo")]
    Delay(Box<DelayEinstellung>),
    Chorus(Box<ChorusEinstellung>),
    Flanger(Box<FlangerEinstellung>),
    Phaser(Box<PhaserEinstellung>),
    #[serde(alias = "osynth_analyse")]
    Analyse(Box<AnalyseEinstellung>),
    #[serde(alias = "osynth_modular")]
    Modular(Box<ModularEinstellung>),
    #[serde(alias = "opto_2a")]
    Opto2a(Box<Opto2aEinstellung>),
    #[serde(alias = "passiv_eq")]
    PassivEq1a(Box<PassivEq1aEinstellung>),
}

#[derive(Serialize)]
#[serde(tag = "art", rename_all = "snake_case")]
enum EigenGeraetRef<'a> {
    KanalEq(&'a EqEinstellung),
    Kompressor(&'a KompEinstellung),
    Werkzeug(&'a WerkzeugEinstellung),
    Limiter(&'a LimiterEinstellung),
    Multiband(&'a MbEinstellung),
    Sampler(&'a SamplerEinstellung),
    Clipper(&'a ClipEinstellung),
    Transient(&'a TransientEinstellung),
    AufAb(&'a AufAbEinstellung),
    LfoTool(&'a LfoEinstellung),
    Reverb(&'a ReverbEinstellung),
    Delay(&'a DelayEinstellung),
    Chorus(&'a ChorusEinstellung),
    Flanger(&'a FlangerEinstellung),
    Phaser(&'a PhaserEinstellung),
    Analyse(&'a AnalyseEinstellung),
    Modular(&'a ModularEinstellung),
    Opto2a(&'a Opto2aEinstellung),
    PassivEq1a(&'a PassivEq1aEinstellung),
}

impl Serialize for EigenGeraet {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            EigenGeraet::KanalEq(v) => EigenGeraetRef::KanalEq(v).serialize(serializer),
            EigenGeraet::Kompressor(v) => EigenGeraetRef::Kompressor(v).serialize(serializer),
            EigenGeraet::Werkzeug(v) => EigenGeraetRef::Werkzeug(v).serialize(serializer),
            EigenGeraet::Limiter(v) => EigenGeraetRef::Limiter(v).serialize(serializer),
            EigenGeraet::Multiband(v) => EigenGeraetRef::Multiband(v).serialize(serializer),
            EigenGeraet::Sampler(v) => EigenGeraetRef::Sampler(v).serialize(serializer),
            EigenGeraet::Clipper(v) => EigenGeraetRef::Clipper(v).serialize(serializer),
            EigenGeraet::Transient(v) => EigenGeraetRef::Transient(v).serialize(serializer),
            EigenGeraet::AufAb(v) => EigenGeraetRef::AufAb(v).serialize(serializer),
            EigenGeraet::LfoTool(v) => EigenGeraetRef::LfoTool(v).serialize(serializer),
            EigenGeraet::Reverb(v) => EigenGeraetRef::Reverb(v).serialize(serializer),
            EigenGeraet::Delay(v) => EigenGeraetRef::Delay(v).serialize(serializer),
            EigenGeraet::Chorus(v) => EigenGeraetRef::Chorus(v).serialize(serializer),
            EigenGeraet::Flanger(v) => EigenGeraetRef::Flanger(v).serialize(serializer),
            EigenGeraet::Phaser(v) => EigenGeraetRef::Phaser(v).serialize(serializer),
            EigenGeraet::Analyse(v) => EigenGeraetRef::Analyse(v).serialize(serializer),
            EigenGeraet::Modular(v) => EigenGeraetRef::Modular(v).serialize(serializer),
            EigenGeraet::Opto2a(v) => EigenGeraetRef::Opto2a(v).serialize(serializer),
            EigenGeraet::PassivEq1a(v) => EigenGeraetRef::PassivEq1a(v).serialize(serializer),
            EigenGeraet::Unbekannt(u) => u.roh.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for EigenGeraet {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let val = serde_json::Value::deserialize(deserializer)?;
        let Some(art) = val
            .as_object()
            .and_then(|o| o.get("art"))
            .and_then(|a| a.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string)
        else {
            return Err(serde::de::Error::custom(
                "EigenGeraet erwartet ein JSON-Objekt mit nicht-leerem Feld \"art\"",
            ));
        };
        match serde_json::from_value::<EigenGeraetBekannt>(val.clone()) {
            Ok(EigenGeraetBekannt::KanalEq(v)) => Ok(EigenGeraet::KanalEq(v)),
            Ok(EigenGeraetBekannt::Kompressor(v)) => Ok(EigenGeraet::Kompressor(v)),
            Ok(EigenGeraetBekannt::Werkzeug(v)) => Ok(EigenGeraet::Werkzeug(v)),
            Ok(EigenGeraetBekannt::Limiter(v)) => Ok(EigenGeraet::Limiter(v)),
            Ok(EigenGeraetBekannt::Multiband(v)) => Ok(EigenGeraet::Multiband(v)),
            Ok(EigenGeraetBekannt::Sampler(v)) => Ok(EigenGeraet::Sampler(v)),
            Ok(EigenGeraetBekannt::Clipper(v)) => Ok(EigenGeraet::Clipper(v)),
            Ok(EigenGeraetBekannt::Transient(v)) => Ok(EigenGeraet::Transient(v)),
            Ok(EigenGeraetBekannt::AufAb(v)) => Ok(EigenGeraet::AufAb(v)),
            Ok(EigenGeraetBekannt::LfoTool(v)) => Ok(EigenGeraet::LfoTool(v)),
            Ok(EigenGeraetBekannt::Reverb(v)) => Ok(EigenGeraet::Reverb(v)),
            Ok(EigenGeraetBekannt::Delay(v)) => Ok(EigenGeraet::Delay(v)),
            Ok(EigenGeraetBekannt::Chorus(v)) => Ok(EigenGeraet::Chorus(v)),
            Ok(EigenGeraetBekannt::Flanger(v)) => Ok(EigenGeraet::Flanger(v)),
            Ok(EigenGeraetBekannt::Phaser(v)) => Ok(EigenGeraet::Phaser(v)),
            Ok(EigenGeraetBekannt::Analyse(v)) => Ok(EigenGeraet::Analyse(v)),
            Ok(EigenGeraetBekannt::Modular(v)) => Ok(EigenGeraet::Modular(v)),
            Ok(EigenGeraetBekannt::Opto2a(v)) => Ok(EigenGeraet::Opto2a(v)),
            Ok(EigenGeraetBekannt::PassivEq1a(v)) => Ok(EigenGeraet::PassivEq1a(v)),
            Err(err) => Ok(EigenGeraet::Unbekannt(Box::new(UnbekanntesEigenGeraet {
                art,
                roh: val,
                ursache: Some(err.to_string()),
            }))),
        }
    }
}

/// Art eines eigenen Geräts ohne Einstellungen (für Tabellen und den Audio-Thread).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EigenArt {
    KanalEq,
    Kompressor,
    Werkzeug,
    Limiter,
    Multiband,
    Sampler,
    /// Clipper (OSY-108)
    Clipper,
    /// Transient-Shaper (OSY-109)
    Transient,
    /// Dreiband-Kompressor auf- und abwärts (OSY-110)
    AufAb,
    /// L-Faux: Kurvenformer, Trance-Gate, Sidechain, Filter & Auto-Pan (OSY-112)
    LfoTool,
    /// Raumhall: Flaggschiff-Reverb mit 5 Hall-Topologien (OSY-124)
    Reverb,
    /// Echo: Flaggschiff-Delay mit 5 Charakteren inkl. Tape, BBD, Lo-Fi & Freq-Shift (OSY-125)
    Delay,
    /// Chorus: Klassisch, 3-Phasen-Ensemble, Dimension & Juno-BBD (OSY-139)
    Chorus,
    /// Flanger: Klassisch, Through-Zero (PDC), Tape & Jet-BBD (OSY-139)
    Flanger,
    /// Phaser: 2/4/6/8/12 Allpass-Stufen & Endlos-Barberpole (OSY-139)
    Phaser,
    /// Analyse: Modulares Metering- & Visualisierungs-Plugin (OSY-111)
    Analyse,
    /// Modular: Analoger Eurorack-Synthesizer mit freien Patchkabeln (OSY-233)
    Modular,
    /// Opto-2A: Röhren-Opto-Leveler mit T4B-Gedächtnis-Zelle & R37-Emphasis (OSY-231)
    Opto2a,
    /// Passiv-EQ 1A: Passiver LC/RC-Programm-EQ mit Röhren-/Übertrager-Stufe (OSY-232)
    PassivEq1a,
}

impl EigenArt {
    pub const ALLE: [EigenArt; 19] = [
        EigenArt::KanalEq,
        EigenArt::Kompressor,
        EigenArt::Werkzeug,
        EigenArt::Limiter,
        EigenArt::Multiband,
        EigenArt::Sampler,
        EigenArt::Clipper,
        EigenArt::Transient,
        EigenArt::AufAb,
        EigenArt::LfoTool,
        EigenArt::Reverb,
        EigenArt::Delay,
        EigenArt::Chorus,
        EigenArt::Flanger,
        EigenArt::Phaser,
        EigenArt::Analyse,
        EigenArt::Modular,
        EigenArt::Opto2a,
        EigenArt::PassivEq1a,
    ];

    /// Ist dieses eigene Gerät ein Instrument (nimmt MIDI an, sitzt vorn auf einer MIDI-Spur)?
    pub const fn ist_instrument(self) -> bool {
        matches!(self, EigenArt::Sampler | EigenArt::Modular)
    }

    /// Bekommt dieses eigene Gerät MIDI-Ereignisse seiner Spur (Instrumente sowie MIDI-retriggerbare Effekte wie L-Faux)?
    pub const fn empfaengt_midi(self) -> bool {
        matches!(self, EigenArt::Sampler | EigenArt::Modular | EigenArt::LfoTool)
    }

    pub fn kennung(self) -> &'static str {
        match self {
            EigenArt::KanalEq => EQ_KENNUNG,
            EigenArt::Kompressor => KOMP_KENNUNG,
            EigenArt::Werkzeug => WERKZEUG_KENNUNG,
            EigenArt::Limiter => LIMITER_KENNUNG,
            EigenArt::Multiband => MULTIBAND_KENNUNG,
            EigenArt::Sampler => SAMPLER_KENNUNG,
            EigenArt::Clipper => CLIPPER_KENNUNG,
            EigenArt::Transient => TRANSIENT_KENNUNG,
            EigenArt::AufAb => AUFAB_KENNUNG,
            EigenArt::LfoTool => LFO_KENNUNG,
            EigenArt::Reverb => REVERB_KENNUNG,
            EigenArt::Delay => DELAY_KENNUNG,
            EigenArt::Chorus => CHORUS_KENNUNG,
            EigenArt::Flanger => FLANGER_KENNUNG,
            EigenArt::Phaser => PHASER_KENNUNG,
            EigenArt::Analyse => ANALYSE_KENNUNG,
            EigenArt::Modular => MODULAR_KENNUNG,
            EigenArt::Opto2a => OPTO2A_KENNUNG,
            EigenArt::PassivEq1a => PASSIV_EQ1A_KENNUNG,
        }
    }

    pub fn aus_kennung(k: &str) -> Option<EigenArt> {
        if k == "osynth.l-faux" {
            return Some(EigenArt::LfoTool);
        }
        EigenArt::ALLE.into_iter().find(|a| a.kennung() == k)
    }

    /// Anzeigename (Plugin-Menü, Gerätekopf, Insert).
    pub fn name(self) -> &'static str {
        match self {
            EigenArt::KanalEq => "Kanal-EQ",
            EigenArt::Kompressor => "Kompressor",
            EigenArt::Werkzeug => "Kanal-Werkzeug",
            EigenArt::Limiter => "Limiter",
            EigenArt::Multiband => MB_NAME,
            EigenArt::Sampler => "OSYNTH Sampler",
            EigenArt::Clipper => "Clipper",
            EigenArt::Transient => "Transient-Shaper",
            EigenArt::AufAb => AUFAB_NAME,
            EigenArt::LfoTool => LFO_NAME,
            EigenArt::Reverb => REVERB_NAME,
            EigenArt::Delay => DELAY_NAME,
            EigenArt::Chorus => CHORUS_NAME,
            EigenArt::Flanger => FLANGER_NAME,
            EigenArt::Phaser => PHASER_NAME,
            EigenArt::Analyse => ANALYSE_NAME,
            EigenArt::Modular => MODULAR_NAME,
            EigenArt::Opto2a => OPTO2A_NAME,
            EigenArt::PassivEq1a => PASSIV_EQ1A_NAME,
        }
    }

    /// Gerät mit Werkseinstellungen.
    pub fn standard(self) -> EigenGeraet {
        match self {
            EigenArt::KanalEq => EigenGeraet::KanalEq(EqEinstellung::default()),
            EigenArt::Kompressor => EigenGeraet::Kompressor(KompEinstellung::default()),
            EigenArt::Werkzeug => EigenGeraet::Werkzeug(WerkzeugEinstellung::default()),
            EigenArt::Limiter => EigenGeraet::Limiter(LimiterEinstellung::default()),
            EigenArt::Multiband => EigenGeraet::Multiband(MbEinstellung::default()),
            EigenArt::Sampler => EigenGeraet::Sampler(Box::new(SamplerEinstellung::default())),
            EigenArt::Clipper => EigenGeraet::Clipper(ClipEinstellung::default()),
            EigenArt::Transient => EigenGeraet::Transient(TransientEinstellung::default()),
            EigenArt::AufAb => EigenGeraet::AufAb(AufAbEinstellung::default()),
            EigenArt::LfoTool => EigenGeraet::LfoTool(Box::new(LfoEinstellung::default())),
            EigenArt::Reverb => EigenGeraet::Reverb(Box::new(ReverbEinstellung::default())),
            EigenArt::Delay => EigenGeraet::Delay(Box::new(DelayEinstellung::default())),
            EigenArt::Chorus => EigenGeraet::Chorus(Box::new(ChorusEinstellung::default())),
            EigenArt::Flanger => EigenGeraet::Flanger(Box::new(FlangerEinstellung::default())),
            EigenArt::Phaser => EigenGeraet::Phaser(Box::new(PhaserEinstellung::default())),
            EigenArt::Analyse => EigenGeraet::Analyse(Box::new(AnalyseEinstellung::default())),
            EigenArt::Modular => EigenGeraet::Modular(Box::new(ModularEinstellung::default())),
            EigenArt::Opto2a => EigenGeraet::Opto2a(Box::new(Opto2aEinstellung::default())),
            EigenArt::PassivEq1a => EigenGeraet::PassivEq1a(Box::new(PassivEq1aEinstellung::default())),
        }
    }

    /// Anzahl der Parameter-IDs (IDs sind `0..anzahl`, nicht jede ist belegt: siehe [`param_bereich`]).
    pub fn param_anzahl(self) -> u32 {
        match self {
            EigenArt::KanalEq => eq_param::ANZAHL,
            EigenArt::Kompressor => komp_param::ANZAHL,
            EigenArt::Werkzeug => werkzeug_param::ANZAHL,
            EigenArt::Limiter => limiter_param::ANZAHL,
            EigenArt::Multiband => multiband_param::ANZAHL,
            EigenArt::Sampler => sampler_param::ANZAHL,
            EigenArt::Clipper => clip_param::ANZAHL,
            EigenArt::Transient => transient_param::ANZAHL,
            EigenArt::AufAb => aufab_param::ANZAHL,
            EigenArt::LfoTool => lfo_param::ANZAHL,
            EigenArt::Reverb => reverb_param::ANZAHL,
            EigenArt::Delay => delay_param::ANZAHL,
            EigenArt::Chorus => chorus_param::ANZAHL,
            EigenArt::Flanger => flanger_param::ANZAHL,
            EigenArt::Phaser => phaser_param::ANZAHL,
            EigenArt::Analyse => analyse_param::ANZAHL,
            EigenArt::Modular => modular_param::ANZAHL,
            EigenArt::Opto2a => opto2a_param::ANZAHL,
            EigenArt::PassivEq1a => passiv_eq1a_param::ANZAHL,
        }
    }
}

impl EigenGeraet {
    /// Bekannte Geräteart oder `None` bei einem vorwärtskompatiblen [`EigenGeraet::Unbekannt`]-Platzhalter.
    pub fn art(&self) -> Option<EigenArt> {
        match self {
            EigenGeraet::KanalEq(_) => Some(EigenArt::KanalEq),
            EigenGeraet::Kompressor(_) => Some(EigenArt::Kompressor),
            EigenGeraet::Werkzeug(_) => Some(EigenArt::Werkzeug),
            EigenGeraet::Limiter(_) => Some(EigenArt::Limiter),
            EigenGeraet::Multiband(_) => Some(EigenArt::Multiband),
            EigenGeraet::Sampler(_) => Some(EigenArt::Sampler),
            EigenGeraet::Clipper(_) => Some(EigenArt::Clipper),
            EigenGeraet::Transient(_) => Some(EigenArt::Transient),
            EigenGeraet::AufAb(_) => Some(EigenArt::AufAb),
            EigenGeraet::LfoTool(_) => Some(EigenArt::LfoTool),
            EigenGeraet::Reverb(_) => Some(EigenArt::Reverb),
            EigenGeraet::Delay(_) => Some(EigenArt::Delay),
            EigenGeraet::Chorus(_) => Some(EigenArt::Chorus),
            EigenGeraet::Flanger(_) => Some(EigenArt::Flanger),
            EigenGeraet::Phaser(_) => Some(EigenArt::Phaser),
            EigenGeraet::Analyse(_) => Some(EigenArt::Analyse),
            EigenGeraet::Modular(_) => Some(EigenArt::Modular),
            EigenGeraet::Opto2a(_) => Some(EigenArt::Opto2a),
            EigenGeraet::PassivEq1a(_) => Some(EigenArt::PassivEq1a),
            EigenGeraet::Unbekannt(_) => None,
        }
    }

    pub fn unbekannt(&self) -> Option<&UnbekanntesEigenGeraet> {
        match self {
            EigenGeraet::Unbekannt(u) => Some(u),
            _ => None,
        }
    }

    /// Parst ein eigenes Gerät aus JSON (inkl. verlustfreiem Bypass-Platzhalter bei unbekannter `art`).
    pub fn aus_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }

    /// Natürlicher Wert eines Parameters (dB, Hz, ms, Stufe, 0/1). `None` = ID nicht belegt.
    /// Parameter eines nicht angelegten EQ-Bands liefern die Werkseinstellung des Bands.
    pub fn wert(&self, id: u32) -> Option<f64> {
        match self {
            EigenGeraet::KanalEq(e) => e.wert(id),
            EigenGeraet::Kompressor(k) => k.wert(id),
            EigenGeraet::Werkzeug(w) => w.wert(id),
            EigenGeraet::Limiter(l) => l.wert(id),
            EigenGeraet::Multiband(m) => m.wert(id),
            EigenGeraet::Sampler(s) => s.wert(id),
            EigenGeraet::Clipper(c) => c.wert(id),
            EigenGeraet::Transient(t) => t.wert(id),
            EigenGeraet::AufAb(a) => a.wert(id),
            EigenGeraet::LfoTool(l) => l.wert(id),
            EigenGeraet::Reverb(r) => r.wert(id),
            EigenGeraet::Delay(d) => d.wert(id),
            EigenGeraet::Chorus(c) => c.wert(id),
            EigenGeraet::Flanger(f) => f.wert(id),
            EigenGeraet::Phaser(p) => p.wert(id),
            EigenGeraet::Analyse(a) => a.wert(id),
            EigenGeraet::Modular(m) => m.wert(id),
            EigenGeraet::Opto2a(o) => o.wert(id),
            EigenGeraet::PassivEq1a(p) => p.wert(id),
            EigenGeraet::Unbekannt(_) => None,
        }
    }

    /// Parameter setzen (natürlicher Wert, wird auf den Bereich begrenzt, Stufen gerundet).
    /// Liefert `false`, wenn die ID nicht belegt ist. Beim EQ legt das Setzen eines
    /// Band-Parameters das Band an, falls es fehlt (außer bei [`eq_param::BENUTZT`] = 0).
    pub fn setzen(&mut self, id: u32, wert: f64) -> bool {
        let Some(art) = self.art() else { return false };
        let Some(b) = param_bereich(art, id) else { return false };
        let w = b.begrenzen(wert);
        match self {
            EigenGeraet::KanalEq(e) => e.setzen(id, w),
            EigenGeraet::Kompressor(k) => k.setzen(id, w),
            EigenGeraet::Werkzeug(g) => g.setzen(id, w),
            EigenGeraet::Limiter(l) => l.setzen(id, w),
            EigenGeraet::Multiband(m) => m.setzen(id, w),
            EigenGeraet::Sampler(s) => s.setzen(id, w),
            EigenGeraet::Clipper(c) => c.setzen(id, w),
            EigenGeraet::Transient(t) => t.setzen(id, w),
            EigenGeraet::AufAb(a) => a.setzen(id, w),
            EigenGeraet::LfoTool(l) => l.setzen(id, w),
            EigenGeraet::Reverb(r) => r.setzen(id, w),
            EigenGeraet::Delay(d) => d.setzen(id, w),
            EigenGeraet::Chorus(c) => c.setzen(id, w),
            EigenGeraet::Flanger(f) => f.setzen(id, w),
            EigenGeraet::Phaser(p) => p.setzen(id, w),
            EigenGeraet::Analyse(a) => a.setzen(id, w),
            EigenGeraet::Modular(m) => m.setzen(id, w),
            EigenGeraet::Opto2a(o) => o.setzen(id, w),
            EigenGeraet::PassivEq1a(p) => p.setzen(id, w),
            EigenGeraet::Unbekannt(_) => return false,
        }
        true
    }

    /// Normierter Wert 0…1 eines Parameters (wie ein fremdes Plugin ihn meldet).
    pub fn normiert(&self, id: u32) -> Option<f64> {
        let b = param_bereich(self.art()?, id)?;
        Some(b.normiert(self.wert(id)?))
    }

    pub fn setzen_normiert(&mut self, id: u32, n: f64) -> bool {
        let Some(art) = self.art() else { return false };
        match param_bereich(art, id) {
            Some(b) => self.setzen(id, b.wert(n)),
            None => false,
        }
    }

    /// Alle belegten Parameter mit Namen, in der Reihenfolge der IDs. Beim EQ nur die globalen
    /// und die der angelegten Bänder (für die Parameterwahl der Automation).
    pub fn parameter(&self) -> Vec<ParamBeschreibung> {
        let Some(art) = self.art() else { return Vec::new() };
        (0..art.param_anzahl())
            .filter(|&id| match self {
                EigenGeraet::KanalEq(e) => match (eq_param::zerlegen(id), eq_param::zerlegen_ext(id)) {
                    (Some((band, _)), _) => e.band(band).is_some(),
                    // der Rechenstand ist kein Regler (er hält alte Projekte klanggleich)
                    (_, Some((band, k))) => e.band(band).is_some() && k != eq_param::STAND,
                    _ => true,
                },
                EigenGeraet::Multiband(m) => match multiband_param::zerlegen(id) {
                    Some((band, _)) => m.band(band).is_some(),
                    None => true,
                },
                EigenGeraet::Kompressor(_)
                | EigenGeraet::Werkzeug(_)
                | EigenGeraet::Limiter(_)
                | EigenGeraet::Sampler(_)
                | EigenGeraet::Clipper(_)
                | EigenGeraet::Transient(_)
                | EigenGeraet::AufAb(_)
                | EigenGeraet::LfoTool(_)
                | EigenGeraet::Reverb(_)
                | EigenGeraet::Delay(_)
                | EigenGeraet::Chorus(_)
                | EigenGeraet::Flanger(_)
                | EigenGeraet::Phaser(_)
                | EigenGeraet::Analyse(_)
                | EigenGeraet::Modular(_)
                | EigenGeraet::Opto2a(_)
                | EigenGeraet::PassivEq1a(_) => true,
                EigenGeraet::Unbekannt(_) => false,
            })
            .filter_map(|id| Some(ParamBeschreibung { id, name: param_name(art, id)?, bereich: param_bereich(art, id)? }))
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Parameter: Bereich, Skala, Einheit
// ---------------------------------------------------------------------------

/// Wie der natürliche Wert auf 0…1 liegt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamSkala {
    Linear,
    /// logarithmisch (nur für `min > 0`)
    Log,
    /// ganze Stufen `min..=max` (Auswahl, Schalter)
    Stufen,
    /// stückweise linear über Stützpunkte `(normiert, wert)`, beide aufsteigend, erster bei 0,
    /// letzter bei 1. So liegen Reglerwege wie am Gerät (z. B. Ratio 1 … 30).
    Stuetzen(&'static [(f64, f64)]),
}

/// Einheit für die Anzeige.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamEinheit {
    Keine,
    Db,
    Hz,
    Ms,
    Prozent,
    /// Winkel in Grad („90°“)
    Grad,
    /// „4:1“
    Verhaeltnis,
    /// dB je Oktave
    DbProOktave,
    /// Auswahl mit Namen je Stufe
    Auswahl(&'static [&'static str]),
    /// Aus / An
    Schalter,
}

/// Wertebereich eines Parameters. `Copy`, ohne Speicherreservierung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamBereich {
    pub min: f64,
    pub max: f64,
    pub standard: f64,
    pub skala: ParamSkala,
    pub einheit: ParamEinheit,
}

impl ParamBereich {
    pub const fn linear(min: f64, max: f64, standard: f64, einheit: ParamEinheit) -> ParamBereich {
        ParamBereich { min, max, standard, skala: ParamSkala::Linear, einheit }
    }

    pub const fn log(min: f64, max: f64, standard: f64, einheit: ParamEinheit) -> ParamBereich {
        ParamBereich { min, max, standard, skala: ParamSkala::Log, einheit }
    }

    pub const fn schalter(standard: bool) -> ParamBereich {
        ParamBereich { min: 0.0, max: 1.0, standard: if standard { 1.0 } else { 0.0 }, skala: ParamSkala::Stufen, einheit: ParamEinheit::Schalter }
    }

    pub const fn auswahl(namen: &'static [&'static str], standard: usize) -> ParamBereich {
        ParamBereich { min: 0.0, max: (namen.len() - 1) as f64, standard: standard as f64, skala: ParamSkala::Stufen, einheit: ParamEinheit::Auswahl(namen) }
    }

    pub const fn stuetzen(punkte: &'static [(f64, f64)], standard: f64, einheit: ParamEinheit) -> ParamBereich {
        ParamBereich { min: punkte[0].1, max: punkte[punkte.len() - 1].1, standard, skala: ParamSkala::Stuetzen(punkte), einheit }
    }

    /// Auf den Bereich begrenzen, Stufen runden, NaN → Standard.
    pub fn begrenzen(&self, wert: f64) -> f64 {
        if !wert.is_finite() {
            return self.standard;
        }
        let w = wert.clamp(self.min, self.max);
        if self.skala == ParamSkala::Stufen { w.round() } else { w }
    }

    /// Natürlicher Wert → 0…1.
    pub fn normiert(&self, wert: f64) -> f64 {
        let w = self.begrenzen(wert);
        let n = match self.skala {
            ParamSkala::Linear | ParamSkala::Stufen => {
                if self.max > self.min { (w - self.min) / (self.max - self.min) } else { 0.0 }
            }
            ParamSkala::Log => (w / self.min).ln() / (self.max / self.min).ln(),
            ParamSkala::Stuetzen(p) => {
                let mut n = 1.0;
                for i in 1..p.len() {
                    if w <= p[i].1 {
                        let (a, b) = (p[i - 1], p[i]);
                        n = if b.1 > a.1 { a.0 + (w - a.1) / (b.1 - a.1) * (b.0 - a.0) } else { a.0 };
                        break;
                    }
                }
                n
            }
        };
        n.clamp(0.0, 1.0)
    }

    /// 0…1 → natürlicher Wert.
    pub fn wert(&self, normiert: f64) -> f64 {
        let n = if normiert.is_finite() { normiert.clamp(0.0, 1.0) } else { return self.standard };
        let w = match self.skala {
            ParamSkala::Linear => self.min + n * (self.max - self.min),
            ParamSkala::Stufen => (self.min + n * (self.max - self.min)).round(),
            ParamSkala::Log => self.min * (self.max / self.min).powf(n),
            ParamSkala::Stuetzen(p) => {
                let mut w = p[p.len() - 1].1;
                for i in 1..p.len() {
                    if n <= p[i].0 {
                        let (a, b) = (p[i - 1], p[i]);
                        w = if b.0 > a.0 { a.1 + (n - a.0) / (b.0 - a.0) * (b.1 - a.1) } else { a.1 };
                        break;
                    }
                }
                w
            }
        };
        w.clamp(self.min, self.max)
    }

    /// Anzahl Stufen (0 = stufenlos), wie `ParamInfo::stufen` fremder Plugins.
    pub fn stufen(&self) -> u32 {
        if self.skala == ParamSkala::Stufen { (self.max - self.min).round() as u32 + 1 } else { 0 }
    }

    /// Wert als Text mit Einheit, deutsches Komma, echtes Minuszeichen („−12,0 dB“, „1,80 kHz“).
    pub fn text(&self, wert: f64) -> String {
        let w = self.begrenzen(wert);
        let zahl = |x: f64, stellen: usize| format!("{x:.stellen$}").replace('.', ",").replace('-', "−");
        match self.einheit {
            ParamEinheit::Keine => zahl(w, 2),
            ParamEinheit::Db => format!("{} dB", zahl(w, 1)),
            ParamEinheit::Hz => {
                let aw = w.abs();
                if aw >= 10_000.0 {
                    format!("{} kHz", zahl(w / 1000.0, 1))
                } else if aw >= 1000.0 {
                    format!("{} kHz", zahl(w / 1000.0, 2))
                } else if aw >= 100.0 {
                    format!("{} Hz", zahl(w, 0))
                } else {
                    format!("{} Hz", zahl(w, 1))
                }
            }
            ParamEinheit::Ms => {
                let aw = w.abs();
                if aw >= 1000.0 {
                    format!("{} s", zahl(w / 1000.0, 2))
                } else if aw >= 100.0 {
                    format!("{} ms", zahl(w, 0))
                } else {
                    format!("{} ms", zahl(w, 1))
                }
            }
            ParamEinheit::Prozent => format!("{} %", zahl(w * 100.0, 0)),
            ParamEinheit::Grad => format!("{}°", zahl(w, 0)),
            ParamEinheit::Verhaeltnis => format!("{}:1", zahl(w, if w < 10.0 { 1 } else { 0 })),
            // stufenlose Flanken (Multiband) mit einer Nachkommastelle, glatte Werte ohne
            ParamEinheit::DbProOktave => format!("{} dB/Okt", zahl(w, if (w - w.round()).abs() < 0.05 { 0 } else { 1 })),
            ParamEinheit::Auswahl(namen) => namen.get(w as usize).copied().unwrap_or("?").to_string(),
            ParamEinheit::Schalter => if w >= 0.5 { "An" } else { "Aus" }.to_string(),
        }
    }
}

/// Ein Parameter mit Namen (für Listen in der Oberfläche).
#[derive(Clone, Debug, PartialEq)]
pub struct ParamBeschreibung {
    pub id: u32,
    pub name: String,
    pub bereich: ParamBereich,
}

/// Bereich eines Parameters; `None` = ID nicht belegt. Ohne Speicherreservierung.
pub fn param_bereich(art: EigenArt, id: u32) -> Option<ParamBereich> {
    match art {
        EigenArt::KanalEq => eq_param::bereich(id),
        EigenArt::Kompressor => komp_param::bereich(id),
        EigenArt::Werkzeug => werkzeug_param::bereich(id),
        EigenArt::Limiter => limiter_param::bereich(id),
        EigenArt::Multiband => multiband_param::bereich(id),
        EigenArt::Sampler => sampler_param::bereich(id),
        EigenArt::Clipper => clip_param::bereich(id),
        EigenArt::Transient => transient_param::bereich(id),
        EigenArt::AufAb => aufab_param::bereich(id),
        EigenArt::LfoTool => lfo_param::bereich(id),
        EigenArt::Reverb => reverb_param::bereich(id),
        EigenArt::Delay => delay_param::bereich(id),
        EigenArt::Chorus => chorus_param::bereich(id),
        EigenArt::Flanger => flanger_param::bereich(id),
        EigenArt::Phaser => phaser_param::bereich(id),
        EigenArt::Analyse => analyse_param::bereich(id),
        EigenArt::Modular => modular_param::bereich(id),
        EigenArt::Opto2a => opto2a_param::bereich(id),
        EigenArt::PassivEq1a => passiv_eq1a_param::bereich(id),
    }
}

/// Lässt sich der Parameter automatisieren? Nicht, wenn er die Latenz des Geräts ändert
/// ([`eq_param::automatisierbar`]).
pub fn param_automatisierbar(art: EigenArt, id: u32) -> bool {
    match art {
        EigenArt::KanalEq => eq_param::automatisierbar(id),
        // Modus, Überabtastung und der Lookahead-Schalter ändern die Latenz; eine laufende
        // Instanz übernimmt sie nicht (die Engine baut neu)
        EigenArt::Multiband => !matches!(id, multiband_param::MODUS | multiband_param::UEBERABTASTUNG | multiband_param::LOOKAHEAD_AN),
        // die Überabtastung des Clippers bestimmt seine Latenz
        EigenArt::Clipper => id != clip_param::UEBERABTASTUNG,
        // Through-Zero-Modus des Flangers ändert die PDC-Latenz (0 vs. 5 ms)
        EigenArt::Flanger => id != flanger_param::MODUS,
        _ => true,
    }
}

/// Name eines Parameters („Band 3 Frequenz“, „Schwelle“); `None` = ID nicht belegt.
pub fn param_name(art: EigenArt, id: u32) -> Option<String> {
    match art {
        EigenArt::KanalEq => eq_param::name(id),
        EigenArt::Kompressor => komp_param::name(id).map(str::to_string),
        EigenArt::Werkzeug => werkzeug_param::name(id).map(str::to_string),
        EigenArt::Limiter => limiter_param::name(id).map(str::to_string),
        EigenArt::Multiband => multiband_param::name(id),
        EigenArt::Sampler => sampler_param::name(id),
        EigenArt::Clipper => clip_param::name(id).map(str::to_string),
        EigenArt::Transient => transient_param::name(id).map(str::to_string),
        EigenArt::AufAb => aufab_param::name(id),
        EigenArt::LfoTool => lfo_param::name(id).map(str::to_string),
        EigenArt::Reverb => reverb_param::name(id).map(str::to_string),
        EigenArt::Delay => delay_param::name(id).map(str::to_string),
        EigenArt::Chorus => chorus_param::name(id).map(str::to_string),
        EigenArt::Flanger => flanger_param::name(id).map(str::to_string),
        EigenArt::Phaser => phaser_param::name(id).map(str::to_string),
        EigenArt::Analyse => analyse_param::name(id).map(str::to_string),
        EigenArt::Modular => modular_param::name(id).map(str::to_string),
        EigenArt::Opto2a => opto2a_param::name(id).map(str::to_string),
        EigenArt::PassivEq1a => passiv_eq1a_param::name(id).map(str::to_string),
    }
}

fn wahr() -> bool {
    true
}

fn ist_wahr(b: &bool) -> bool {
    *b
}

fn ist_null(x: &f64) -> bool {
    *x == 0.0
}

fn ist_eins(x: &f64) -> bool {
    *x == 1.0
}

fn ist_standard<T: Default + PartialEq>(x: &T) -> bool {
    *x == T::default()
}

// ---------------------------------------------------------------------------
// Kanal-EQ
// ---------------------------------------------------------------------------

/// Höchstzahl der Bänder (Plätze 0…23). Fest, weil jede Parameter-ID einen Platz nennt.
pub const EQ_BAENDER: usize = 24;

/// Filterart eines Bands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EqTyp {
    /// Glocke (Bell, Peak)
    #[default]
    Glocke,
    /// Tiefen-Kuhschwanz (Low Shelf)
    TiefenRegal,
    /// Höhen-Kuhschwanz (High Shelf)
    HoehenRegal,
    /// Hochpass (Low Cut): schneidet die Tiefen ab
    Hochpass,
    /// Tiefpass (High Cut): schneidet die Höhen ab
    Tiefpass,
    /// Kerbe (Notch)
    Kerbe,
    /// Bandpass
    Bandpass,
    /// Kippe (Tilt) mit fester Flanke von 6 dB/Okt: unterhalb −Gain, oberhalb +Gain. Seit OSY-59
    /// gibt es dieselbe Form mit wählbarer Flanke als [`EqTyp::KippRegal`]; die Kippe bleibt für
    /// alte Projekte und ist das Kipp-Shelf mit 6 dB/Okt.
    Kippe,
    /// Kipp-Shelf (Tilt Shelf): Höhen-Shelf mit doppeltem Gain, um −Gain verschoben; unterhalb
    /// −Gain, oberhalb +Gain, bei der Bandfrequenz 0 dB. Flanke 6 … 96 dB/Okt.
    KippRegal,
    /// Flache Kippe (Flat Tilt): gleichmäßige Neigung über das ganze Spektrum, Gain / 5 dB je
    /// Oktave, bei der Bandfrequenz 0 dB. Ohne Q und ohne Flanke.
    FlachKippe,
    /// Allpass: ändert nur die Phase. Ordnung = Flanke / 6 dB.
    Allpass,
}

impl EqTyp {
    pub const ALLE: [EqTyp; 11] = [
        EqTyp::Glocke,
        EqTyp::TiefenRegal,
        EqTyp::HoehenRegal,
        EqTyp::Hochpass,
        EqTyp::Tiefpass,
        EqTyp::Kerbe,
        EqTyp::Bandpass,
        EqTyp::Kippe,
        EqTyp::KippRegal,
        EqTyp::FlachKippe,
        EqTyp::Allpass,
    ];
    pub const NAMEN: [&'static str; 11] =
        ["Glocke", "Tiefen-Shelf", "Höhen-Shelf", "Hochpass", "Tiefpass", "Kerbe", "Bandpass", "Kippe", "Kipp-Shelf", "Flache Kippe", "Allpass"];
    /// Die Arten, die es bis r521 gab: Stufen des alten Parameters [`eq_param::TYP`] (seine
    /// Stufenzahl bleibt, damit Automation aus alten Projekten dieselbe Art trifft).
    pub const NAMEN_ALT: [&'static str; 8] = ["Glocke", "Tiefen-Shelf", "Höhen-Shelf", "Hochpass", "Tiefpass", "Kerbe", "Bandpass", "Kippe"];
    const FLANKEN_BAND: [u32; 7] = [12, 18, 24, 36, 48, 72, 96];

    pub fn name(self) -> &'static str {
        EqTyp::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> EqTyp {
        EqTyp::ALLE[i.min(EqTyp::ALLE.len() - 1)]
    }

    /// Hat die Art einen Gain (Glocke, Shelf, Kippen)? Sonst wirkt `gain_db` nicht.
    pub fn hat_gain(self) -> bool {
        matches!(self, EqTyp::Glocke | EqTyp::TiefenRegal | EqTyp::HoehenRegal | EqTyp::Kippe | EqTyp::KippRegal | EqTyp::FlachKippe)
    }

    /// Ist Q bei dieser Art die Überhöhung an der Eckfrequenz eines Filters nach Butterworth
    /// (Shelf, Kipp-Shelf, Hoch- und Tiefpass, Allpass; 0,707 = ohne)? Sonst ist Q die Bandbreite
    /// (Glocke, Kerbe, Bandpass; 1 = Standard) oder wirkt nicht (Kippe, flache Kippe).
    pub fn hat_flanke(self) -> bool {
        matches!(self, EqTyp::TiefenRegal | EqTyp::HoehenRegal | EqTyp::Hochpass | EqTyp::Tiefpass | EqTyp::KippRegal | EqTyp::Allpass)
    }

    /// Wirkt Q bei dieser Art überhaupt?
    pub fn hat_guete(self) -> bool {
        !matches!(self, EqTyp::Kippe | EqTyp::FlachKippe)
    }

    /// Die wählbaren Flanken in dB je Oktave (leer: die Art hat keine Wahl). Glocke und Kerbe
    /// beginnen bei 12 dB/Okt (ihr Vorbild ist ein Shelf bzw. Tiefpass der halben Ordnung, auf
    /// die Bandfrequenz transformiert); Bandpass und die übrigen haben alle Stufen aus
    /// [`EQ_FLANKEN`].
    pub fn flanken(self) -> &'static [u32] {
        match self {
            EqTyp::Glocke | EqTyp::Kerbe => &EqTyp::FLANKEN_BAND,
            EqTyp::Kippe | EqTyp::FlachKippe => &[],
            _ => &EQ_FLANKEN,
        }
    }

    /// Gibt es die Art als Steilwand (Brickwall)? Nur Hoch- und Tiefpass.
    pub fn hat_steilwand(self) -> bool {
        matches!(self, EqTyp::Hochpass | EqTyp::Tiefpass)
    }

    /// Kann das Band dynamisch sein (Gain folgt dem Pegel)? Glocke und Shelf, wie bei Pro-Q.
    pub fn kann_dynamik(self) -> bool {
        matches!(self, EqTyp::Glocke | EqTyp::TiefenRegal | EqTyp::HoehenRegal)
    }
}

/// Flankensteilheiten in dB je Oktave (Stufen des Parameters [`eq_param::FLANKE`]).
pub const EQ_FLANKEN: [u32; 8] = [6, 12, 18, 24, 36, 48, 72, 96];
const EQ_FLANKEN_NAMEN: [&str; 8] = ["6 dB/Okt", "12 dB/Okt", "18 dB/Okt", "24 dB/Okt", "36 dB/Okt", "48 dB/Okt", "72 dB/Okt", "96 dB/Okt"];

/// Auf welchen Teil des Stereosignals ein Band wirkt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EqKanal {
    #[default]
    Stereo,
    Links,
    Rechts,
    Mitte,
    Seite,
}

impl EqKanal {
    pub const ALLE: [EqKanal; 5] = [EqKanal::Stereo, EqKanal::Links, EqKanal::Rechts, EqKanal::Mitte, EqKanal::Seite];
    pub const NAMEN: [&'static str; 5] = ["Stereo", "Links", "Rechts", "Mitte", "Seite"];

    pub fn name(self) -> &'static str {
        EqKanal::NAMEN[self as usize]
    }
}

/// Worauf ein dynamisches Band hört.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DynQuelle {
    /// das eigene Signal des Kanals
    #[default]
    Eigen,
    /// die externe Sidechain des Geräts (`Plugin::sidechain`)
    Sidechain,
}

impl DynQuelle {
    pub const NAMEN: [&'static str; 2] = ["Eigenes Signal", "Sidechain"];
}

/// Wie die Dynamik eines Bands rechnet (OSY-59, Paket Q2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DynModus {
    /// wie vor OSY-59: eigener Entwurf, Attack und Release in Millisekunden (`attack_ms`,
    /// `release_ms`). Bänder aus alten Projekten stehen hier und klingen unverändert.
    #[default]
    Klassisch,
    /// der Gain des ganzen Bands folgt dem Pegel, Kennlinie und Zeiten nach Messung am Vorbild;
    /// Attack und Release in Prozent (`dyn_attack`, `dyn_release`)
    Band,
    /// spektral: Im Band werden nur die Frequenzen geregelt, die über der Schwelle liegen
    Spektral,
}

impl DynModus {
    pub const ALLE: [DynModus; 3] = [DynModus::Klassisch, DynModus::Band, DynModus::Spektral];
    pub const NAMEN: [&'static str; 3] = ["Klassisch", "Band", "Spektral"];
}

/// Welchen Frequenzbereich der Auslöser eines dynamischen Bands hört.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DynAusloeser {
    /// den Frequenzbereich des Bands
    #[default]
    Band,
    /// den Bereich zwischen `ausloeser_tief` und `ausloeser_hoch`
    Frei,
}

impl DynAusloeser {
    pub const NAMEN: [&'static str; 2] = ["Band", "Frei"];
}

/// Ein Band des Kanal-EQ.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqBand {
    /// Platz 0…23, eindeutig im Gerät. Bestimmt die Parameter-IDs des Bands und bleibt beim
    /// Löschen anderer Bänder stehen (Automation zeigt weiter auf dasselbe Band).
    pub platz: u8,
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub an: bool,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub typ: EqTyp,
    /// Hz
    pub frequenz: f64,
    /// dB (nur Glocke, Shelf, Kippe)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub gain_db: f64,
    /// Güte. Glocke, Kerbe, Bandpass: Bandbreite. Shelf, Hoch- und Tiefpass: Überhöhung an der
    /// Eckfrequenz, 0,707 = ohne (Butterworth).
    #[serde(default = "q_standard")]
    pub q: f64,
    /// Flankensteilheit in dB je Oktave (einer aus [`EQ_FLANKEN`]); nur Shelf, Hoch- und Tiefpass
    #[serde(default = "flanke_standard", skip_serializing_if = "ist_flanke_standard")]
    pub flanke: u32,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub kanal: EqKanal,
    /// Dynamik in dB, 0 = statisches Band. Über der Schwelle wandert der Gain des Bands bis zu
    /// `gain_db + dynamik_db`: negativ = das Band senkt ab, wenn es laut wird (wie ein
    /// Kompressor nur für dieses Band), positiv = es hebt an (Expander).
    #[serde(default, skip_serializing_if = "ist_null")]
    pub dynamik_db: f64,
    /// Schwelle in dBFS, ab der die Dynamik einsetzt (nur ohne `schwelle_auto`)
    #[serde(default = "schwelle_standard", skip_serializing_if = "ist_schwelle_standard")]
    pub schwelle_db: f64,
    /// Schwelle automatisch aus dem Pegel im Band wählen
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub schwelle_auto: bool,
    /// Ansprechzeit der Dynamik, ms
    #[serde(default = "dyn_attack_standard", skip_serializing_if = "ist_dyn_attack_standard")]
    pub attack_ms: f64,
    /// Rücklaufzeit der Dynamik, ms
    #[serde(default = "dyn_release_standard", skip_serializing_if = "ist_dyn_release_standard")]
    pub release_ms: f64,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub dyn_quelle: DynQuelle,
    /// Wie die Dynamik rechnet. Fehlt das Feld (Projekte vor OSY-59), gilt
    /// [`DynModus::Klassisch`]; neu angelegte Bänder bekommen [`DynModus::Band`].
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub dyn_modus: DynModus,
    /// Ansprechen der Dynamik, 0 … 1 (0,5 = wie von selbst, darunter schneller, darüber
    /// langsamer). Gilt in den Modi Band und Spektral.
    #[serde(default = "halb", skip_serializing_if = "ist_halb")]
    pub dyn_attack: f64,
    /// Rücklauf der Dynamik, 0 … 1 (wie `dyn_attack`)
    #[serde(default = "halb", skip_serializing_if = "ist_halb")]
    pub dyn_release: f64,
    /// Frequenzbereich des Auslösers (Modi Band und Spektral)
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub dyn_ausloeser: DynAusloeser,
    /// untere Grenze des freien Auslösers in Hz
    #[serde(default = "ausloeser_tief_standard", skip_serializing_if = "ist_ausloeser_tief_standard")]
    pub ausloeser_tief: f64,
    /// obere Grenze des freien Auslösers in Hz
    #[serde(default = "ausloeser_hoch_standard", skip_serializing_if = "ist_ausloeser_hoch_standard")]
    pub ausloeser_hoch: f64,
    /// Spektral: wie eng geregelt wird, 0 (breite Bereiche) … 1 (sehr schmale)
    #[serde(default = "halb", skip_serializing_if = "ist_halb")]
    pub spektral_dichte: f64,
    /// Spektral: das Auslöse-Spektrum um 3 dB je Oktave neigen (Höhen lösen eher aus)
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub spektral_neigung: bool,
    /// Dynamik umgehen: Das Band bleibt mit seinem eingestellten Gain, die Dynamik ruht (wie am
    /// Vorbild). Ändert weder Modus noch Latenz.
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub dyn_umgehen: bool,
    /// Steilwand (Brickwall) statt der Flanke; nur Hoch- und Tiefpass
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub steilwand: bool,
    /// Rechenstand des Bands: [`EQ_STAND_R521`] (fehlt im Projekt) rechnet wie bis r521,
    /// [`EQ_STAND`] wie seit OSY-59. Unterschiede: Flanke bei Glocke, Kerbe und Bandpass (alt:
    /// immer 12 dB/Okt) und wie Q bei Shelf, Hoch- und Tiefpass auf die Teilfilter wirkt. Neue
    /// Bänder haben den neuen Stand; ein altes Band bekommt ihn, sobald man seine Art oder
    /// Flanke ändert ([`EqBand::form_setzen`], [`EqBand::flanke_setzen`]).
    #[serde(default, skip_serializing_if = "ist_stand_alt")]
    pub stand: u8,
}

/// Flanke in dB je Oktave, mit der ein Band der Art `typ` mit der eingestellten Flanke `flanke`
/// im Rechenstand `stand` rechnet (siehe [`EqBand::wirksame_flanke`]).
pub fn eq_wirksame_flanke(typ: EqTyp, flanke: u32, stand: u8) -> u32 {
    match typ {
        EqTyp::Kippe => 6,
        EqTyp::FlachKippe => 0,
        EqTyp::Glocke | EqTyp::Kerbe | EqTyp::Bandpass if stand == EQ_STAND_R521 => 12,
        t => {
            let stufen = t.flanken();
            stufen.iter().rev().find(|&&f| f <= flanke).or(stufen.first()).copied().unwrap_or(12)
        }
    }
}

/// Rechenstand der Bänder bis r521 (vor OSY-59)
pub const EQ_STAND_R521: u8 = 0;
/// Aktueller Rechenstand neuer Bänder
pub const EQ_STAND: u8 = 1;

fn ist_stand_alt(x: &u8) -> bool {
    *x == EQ_STAND_R521
}

fn halb() -> f64 {
    0.5
}
fn ist_halb(x: &f64) -> bool {
    *x == 0.5
}
fn ausloeser_tief_standard() -> f64 {
    eq_param::AUSLOESER_MIN
}
fn ist_ausloeser_tief_standard(x: &f64) -> bool {
    *x == eq_param::AUSLOESER_MIN
}
fn ausloeser_hoch_standard() -> f64 {
    eq_param::AUSLOESER_MAX
}
fn ist_ausloeser_hoch_standard(x: &f64) -> bool {
    *x == eq_param::AUSLOESER_MAX
}

fn q_standard() -> f64 {
    1.0
}
fn flanke_standard() -> u32 {
    12
}
fn ist_flanke_standard(x: &u32) -> bool {
    *x == 12
}
fn schwelle_standard() -> f64 {
    -30.0
}
fn ist_schwelle_standard(x: &f64) -> bool {
    *x == -30.0
}
fn dyn_attack_standard() -> f64 {
    20.0
}
fn ist_dyn_attack_standard(x: &f64) -> bool {
    *x == 20.0
}
fn dyn_release_standard() -> f64 {
    150.0
}
fn ist_dyn_release_standard(x: &f64) -> bool {
    *x == 150.0
}

impl EqBand {
    /// Neues Band mit Werkseinstellungen (Glocke, 0 dB, Q 1) auf `platz` bei `frequenz`.
    pub fn neu(platz: u8, frequenz: f64) -> EqBand {
        EqBand {
            platz,
            an: true,
            typ: EqTyp::Glocke,
            frequenz,
            gain_db: 0.0,
            q: q_standard(),
            flanke: flanke_standard(),
            kanal: EqKanal::Stereo,
            dynamik_db: 0.0,
            schwelle_db: schwelle_standard(),
            schwelle_auto: true,
            attack_ms: dyn_attack_standard(),
            release_ms: dyn_release_standard(),
            dyn_quelle: DynQuelle::Eigen,
            dyn_modus: DynModus::Band,
            dyn_attack: 0.5,
            dyn_release: 0.5,
            dyn_ausloeser: DynAusloeser::Band,
            ausloeser_tief: ausloeser_tief_standard(),
            ausloeser_hoch: ausloeser_hoch_standard(),
            spektral_dichte: 0.5,
            spektral_neigung: true,
            dyn_umgehen: false,
            steilwand: false,
            stand: EQ_STAND,
        }
    }

    /// Flanke in dB je Oktave, mit der das Band wirklich rechnet: die eingestellte, auf die
    /// nächste wählbare Stufe der Art nach unten gerundet ([`EqTyp::flanken`]). Kippe 6, flache
    /// Kippe 0. Im alten Rechenstand haben Glocke, Kerbe und Bandpass immer 12 dB/Okt.
    pub fn wirksame_flanke(&self) -> u32 {
        eq_wirksame_flanke(self.typ, self.flanke, self.stand)
    }

    /// Ordnung des Filters aus der wirksamen Flanke (6 dB/Okt je Ordnung), 1…16.
    pub fn ordnung(&self) -> usize {
        ((self.wirksame_flanke() as usize + 3) / 6).clamp(1, 16)
    }

    /// Rechnet das Band als Steilwand (Brickwall)?
    pub fn ist_steilwand(&self) -> bool {
        self.steilwand && self.typ.hat_steilwand() && self.stand != EQ_STAND_R521
    }

    /// Art ändern (Bedienung): Das Band rechnet danach im aktuellen Stand.
    pub fn form_setzen(&mut self, typ: EqTyp) {
        self.typ = typ;
        self.stand = EQ_STAND;
    }

    /// Flanke in dB je Oktave ändern (Bedienung): Das Band rechnet danach im aktuellen Stand.
    pub fn flanke_setzen(&mut self, db_okt: u32) {
        self.flanke = db_okt;
        self.stand = EQ_STAND;
    }

    /// Steilwand ein- oder ausschalten (Bedienung): Das Band rechnet danach im aktuellen Stand.
    pub fn steilwand_setzen(&mut self, an: bool) {
        self.steilwand = an;
        self.stand = EQ_STAND;
    }

    /// Ist das Band dynamisch (Dynamik gesetzt und die Art kann es)?
    pub fn dynamisch(&self) -> bool {
        self.dynamik_db != 0.0 && self.typ.kann_dynamik()
    }

    /// Regelt das Band spektral (dynamisch, an, im Modus Spektral)? Dann meldet der EQ dafür
    /// zusätzliche Latenz ([`EqEinstellung::spektral_fenster`]).
    pub fn spektral(&self) -> bool {
        self.an && self.dynamisch() && self.dyn_modus == DynModus::Spektral
    }
}

/// Wie der Kanal-EQ rechnet (OSY-59). Der Modus bestimmt die Latenz ([`eq_latenz`]); die Engine
/// baut den Graphen neu, wenn er wechselt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EqPhasenmodus {
    /// Minimalphasig, ohne Latenz. Betrag wie das analoge Vorbild bis kurz vor die halbe
    /// Abtastrate; die Phase weicht dort ab.
    #[default]
    OhneLatenz,
    /// Betrag und Phase wie das analoge Vorbild bis 0,96 · halbe Abtastrate; kurze Latenz.
    Natuerlich,
    /// Lineare Phase: ändert nur den Betrag. Latenz nach [`EqAufloesung`].
    Linear,
}

impl EqPhasenmodus {
    pub const ALLE: [EqPhasenmodus; 3] = [EqPhasenmodus::OhneLatenz, EqPhasenmodus::Natuerlich, EqPhasenmodus::Linear];
    pub const NAMEN: [&'static str; 3] = ["Ohne Latenz", "Natürliche Phase", "Lineare Phase"];

    pub fn name(self) -> &'static str {
        EqPhasenmodus::NAMEN[self as usize]
    }
}

/// Auflösung der linearen Phase: Länge des Filterkerns. Mehr Auflösung trifft tiefe, schmale
/// Kurven genauer, kostet Latenz und schwingt länger vor (Vor-Echo).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EqAufloesung {
    Niedrig,
    #[default]
    Mittel,
    Hoch,
    SehrHoch,
    Maximal,
}

impl EqAufloesung {
    pub const ALLE: [EqAufloesung; 5] = [EqAufloesung::Niedrig, EqAufloesung::Mittel, EqAufloesung::Hoch, EqAufloesung::SehrHoch, EqAufloesung::Maximal];
    pub const NAMEN: [&'static str; 5] = ["Niedrig", "Mittel", "Hoch", "Sehr hoch", "Maximal"];

    pub fn name(self) -> &'static str {
        EqAufloesung::NAMEN[self as usize]
    }

    /// Halbe Länge des Filterkerns in Samples bei 44,1 und 48 kHz (M: am Vorbild gemessen).
    pub fn halbe_laenge(self) -> usize {
        [2048, 4096, 8192, 16_384, 65_536][self as usize]
    }
}

/// Faktor auf Kern- und Blocklänge der Phasenmodi nach Abtastrate: 1 bis 48 kHz, 2 bis 96 kHz,
/// 4 darüber. So bleiben Auflösung im Bass und Latenz in Millisekunden etwa gleich.
pub fn eq_raten_faktor(abtastrate: f64) -> usize {
    if abtastrate > 100_000.0 {
        4
    } else if abtastrate > 50_000.0 {
        2
    } else {
        1
    }
}

/// Blocklänge der Faltung im Modus „Lineare Phase“ bei 44,1 und 48 kHz
pub const EQ_LINEAR_BLOCK: usize = 1024;
/// Latenz im Modus „Natürliche Phase“ in Samples, bei jeder Abtastrate (M: wie das Vorbild)
pub const EQ_NATUERLICH_LATENZ: usize = 320;

/// Länge des Analysefensters der spektralen Dynamik (Q2) für Auflösung und Abtastrate.
pub fn eq_spektral_fenster(aufloesung: EqAufloesung, abtastrate: f64) -> usize {
    aufloesung.halbe_laenge().min(8192) * eq_raten_faktor(abtastrate)
}

/// Latenz des Kanal-EQ in Samples für Modus, Auflösung und Abtastrate (M: die Zahlen des
/// Vorbilds, 48 kHz: 0 / 320 / 3072 / 5120 / 9216 / 17 408 / 66 560).
pub fn eq_latenz(modus: EqPhasenmodus, aufloesung: EqAufloesung, abtastrate: f64) -> usize {
    match modus {
        EqPhasenmodus::OhneLatenz => 0,
        EqPhasenmodus::Natuerlich => EQ_NATUERLICH_LATENZ,
        EqPhasenmodus::Linear => (aufloesung.halbe_laenge() + EQ_LINEAR_BLOCK) * eq_raten_faktor(abtastrate),
    }
}

/// Latenz der Klangfärbung in Samples: „Dezent“ und „Warm“ rechnen überabgetastet und melden
/// wie das Vorbild 3 Samples; „Sauber“ hat keine. (M)
pub const EQ_CHARAKTER_LATENZ: usize = 3;

/// Klangfärbung des Kanal-EQ (OSY-59). Eigene Namen; die Vorbilder heißen Clean, Subtle, Warm.
/// Der Wechsel von und zu „Sauber“ ändert die Latenz ([`EqCharakter::latenz`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EqCharakter {
    /// keine Färbung: Der EQ rechnet Bit für Bit wie ohne diese Stufe
    #[default]
    Sauber,
    /// kaum merkliche Sättigung, erst nahe der Vollaussteuerung und vor allem im Bass
    Dezent,
    /// zweite Harmonische wie bei einer Röhrenstufe, dazu die Sättigung
    Warm,
}

impl EqCharakter {
    pub const ALLE: [EqCharakter; 3] = [EqCharakter::Sauber, EqCharakter::Dezent, EqCharakter::Warm];
    pub const NAMEN: [&'static str; 3] = ["Sauber", "Dezent", "Warm"];

    pub fn name(self) -> &'static str {
        EqCharakter::NAMEN[self as usize]
    }

    /// Latenz der Färbung in Samples (bei jeder Abtastrate).
    pub fn latenz(self) -> usize {
        if self == EqCharakter::Sauber { 0 } else { EQ_CHARAKTER_LATENZ }
    }
}

/// Worauf die Balance am Ausgang wirkt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EqBalanceArt {
    #[default]
    LinksRechts,
    MitteSeite,
}

impl EqBalanceArt {
    pub const NAMEN: [&'static str; 2] = ["Links/Rechts", "Mitte/Seite"];
}

/// Wie Q gezählt wird (OSY-83). Innen (Projekt, Parameter, DSP) gilt immer die eigene Zählung;
/// die Wahl ändert nur Anzeige und Eingabe.
///
/// * `Eigen`: Glocke, Kerbe, Bandpass: Q = Mittenfrequenz / Bandbreite; Shelf, Hoch- und
///   Tiefpass: 0,707 = Butterworth.
/// * `Vorbild`: wie Pro-Q 4, angezeigtes Q = inneres Q · √2 (M: am Vorbild gemessen, gilt für
///   alle Arten gleich). Q 1 ist dort die Standardbreite und der Butterworth-Verlauf.
///
/// „Für alle Arten gleich“ gilt im aktuellen Rechenstand ([`EQ_STAND`]): Dort steckt die
/// Eigenheit des Shelfs im Filter selbst (seine Güte wirkt mit dem Exponenten
/// [`EQ_GUETE_SHELF`]; Kurve bei Q 0,5, 1 und 4 auf 0,0001 dB am Vorbild). Ein Shelf aus einem
/// alten Projekt ([`EQ_STAND_R521`]) ist dagegen der klassische Shelf, dessen Q unmittelbar die
/// Güte des Teilfilters ist; dieselbe Kurve heißt beim Vorbild `(Q / 0,7071)^(1/0,47)`, also
/// rund `(Q / 0,7071)²`. Wer die Zählung des Vorbilds für ein bestimmtes Band braucht, nimmt
/// deshalb [`EqGueteZaehlung::anzeige_band`] und [`EqGueteZaehlung::innen_band`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EqGueteZaehlung {
    #[default]
    Eigen,
    Vorbild,
}

/// Exponent, mit dem die Güte auf dem schärfsten Teilfilter eines Shelfs wirkt (aktueller
/// Rechenstand): `Q_teil = Q_Butterworth · (Q · √2)^EQ_GUETE_SHELF`. (M) Am Vorbild bestimmt.
pub const EQ_GUETE_SHELF: f64 = 0.469_757_151_453_728_4;

impl EqGueteZaehlung {
    pub const NAMEN: [&'static str; 2] = ["Eigene Zählung", "Wie das Vorbild (Q · √2)"];

    /// Angezeigtes Q je innerem Q.
    pub fn faktor(self) -> f64 {
        match self {
            EqGueteZaehlung::Eigen => 1.0,
            EqGueteZaehlung::Vorbild => std::f64::consts::SQRT_2,
        }
    }

    /// Inneres Q → angezeigtes Q.
    pub fn anzeige(self, q_innen: f64) -> f64 {
        q_innen * self.faktor()
    }

    /// Angezeigtes Q → inneres Q, auf den Bereich des Parameters begrenzt.
    pub fn innen(self, q_anzeige: f64) -> f64 {
        (q_anzeige / self.faktor()).clamp(eq_param::Q_MIN, eq_param::Q_MAX)
    }

    /// Inneres Q → angezeigtes Q für ein Band der Art `typ` im Rechenstand `stand`
    /// ([`EqBand::stand`]). Unterscheidet sich von [`EqGueteZaehlung::anzeige`] nur beim Shelf
    /// aus einem alten Projekt.
    pub fn anzeige_band(self, typ: EqTyp, stand: u8, q_innen: f64) -> f64 {
        if self == EqGueteZaehlung::Vorbild && stand == EQ_STAND_R521 && matches!(typ, EqTyp::TiefenRegal | EqTyp::HoehenRegal) {
            (q_innen.max(0.0) / std::f64::consts::FRAC_1_SQRT_2).powf(1.0 / EQ_GUETE_SHELF)
        } else {
            self.anzeige(q_innen)
        }
    }

    /// Angezeigtes Q → inneres Q für ein Band der Art `typ` im Rechenstand `stand`, auf den
    /// Bereich des Parameters begrenzt. Kehrwert von [`EqGueteZaehlung::anzeige_band`].
    pub fn innen_band(self, typ: EqTyp, stand: u8, q_anzeige: f64) -> f64 {
        if self == EqGueteZaehlung::Vorbild && stand == EQ_STAND_R521 && matches!(typ, EqTyp::TiefenRegal | EqTyp::HoehenRegal) {
            (std::f64::consts::FRAC_1_SQRT_2 * q_anzeige.max(0.0).powf(EQ_GUETE_SHELF)).clamp(eq_param::Q_MIN, eq_param::Q_MAX)
        } else {
            self.innen(q_anzeige)
        }
    }

    /// Kleinstes und größtes angezeigtes Q.
    pub fn bereich(self) -> (f64, f64) {
        (self.anzeige(eq_param::Q_MIN), self.anzeige(eq_param::Q_MAX))
    }

    /// Angezeigtes Q als Text („0,71“, „1,00“) für das innere Q.
    pub fn text(self, q_innen: f64) -> String {
        format!("{:.2}", self.anzeige(q_innen)).replace('.', ",")
    }
}

/// Was der Analyzer des EQ zeigt, dazu die übrige Ansicht des großen Fensters (Ansicht, kein
/// Klang; wird mit dem Projekt gespeichert und wechselt nicht mit dem Preset).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqAnalyzer {
    /// Spektrum vor dem EQ
    pub vor: bool,
    /// Spektrum nach dem EQ
    pub nach: bool,
    /// Spektrum der externen Sidechain bzw. der gewählten anderen Instanz
    pub sidechain: bool,
    /// Bereich der Pegelskala in dB (60, 90 oder 120)
    #[serde(default = "analyzer_bereich_standard", skip_serializing_if = "ist_analyzer_bereich_standard")]
    pub bereich_db: f64,
    /// Auflösung: 0 = 1024, 1 = 2048, 2 = 4096, 3 = 8192 Punkte
    #[serde(default = "analyzer_aufloesung_standard", skip_serializing_if = "ist_analyzer_aufloesung_standard")]
    pub aufloesung: u8,
    /// Abfallgeschwindigkeit: 0 = sehr langsam … 4 = sehr schnell
    #[serde(default = "analyzer_tempo_standard", skip_serializing_if = "ist_analyzer_tempo_standard")]
    pub tempo: u8,
    /// Neigung der Anzeige um 1 kHz in dB je Oktave
    #[serde(default = "analyzer_neigung_standard", skip_serializing_if = "ist_analyzer_neigung_standard")]
    pub neigung: f64,
    /// Spitzen im Spektrum greifen: Ruht die Maus über dem Spektrum, friert es ein
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub greifen: bool,
    /// Kollisionen mit dem externen Spektrum anzeigen
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub kollision: bool,
    /// Klaviatur statt der Frequenzzahlen
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub klaviatur: bool,
    /// Pegelanzeige des Ausgangs rechts im Fenster
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub pegel: bool,
}

/// Bereiche der Pegelskala des Analyzers in dB
pub const EQ_ANALYZER_BEREICHE: [f64; 3] = [60.0, 90.0, 120.0];
/// FFT-Längen des Analyzers je Stufe von [`EqAnalyzer::aufloesung`]
pub const EQ_ANALYZER_PUNKTE: [usize; 4] = [1024, 2048, 4096, 8192];
/// Abfall der Anzeige in dB je Sekunde je Stufe von [`EqAnalyzer::tempo`]
pub const EQ_ANALYZER_ABFALL: [f64; 5] = [6.0, 12.0, 24.0, 48.0, 96.0];
/// Neigungen des Analyzers in dB je Oktave
pub const EQ_ANALYZER_NEIGUNGEN: [f64; 5] = [0.0, 1.5, 3.0, 4.5, 6.0];

fn analyzer_bereich_standard() -> f64 {
    90.0
}
fn ist_analyzer_bereich_standard(x: &f64) -> bool {
    *x == 90.0
}
fn analyzer_aufloesung_standard() -> u8 {
    3
}
fn ist_analyzer_aufloesung_standard(x: &u8) -> bool {
    *x == 3
}
fn analyzer_tempo_standard() -> u8 {
    2
}
fn ist_analyzer_tempo_standard(x: &u8) -> bool {
    *x == 2
}
fn analyzer_neigung_standard() -> f64 {
    4.5
}
fn ist_analyzer_neigung_standard(x: &f64) -> bool {
    *x == 4.5
}

impl Default for EqAnalyzer {
    fn default() -> Self {
        EqAnalyzer {
            vor: true,
            nach: true,
            sidechain: true,
            bereich_db: analyzer_bereich_standard(),
            aufloesung: analyzer_aufloesung_standard(),
            tempo: analyzer_tempo_standard(),
            neigung: analyzer_neigung_standard(),
            greifen: true,
            kollision: false,
            klaviatur: false,
            pegel: true,
        }
    }
}

/// Einstellungen des Kanal-EQ.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqEinstellung {
    /// Angelegte Bänder, nach `platz` aufsteigend, jeder Platz höchstens einmal
    #[serde(default)]
    pub baender: Vec<EqBand>,
    /// Ausgangspegel in dB
    #[serde(default, skip_serializing_if = "ist_null")]
    pub ausgang_db: f64,
    /// Skaliert die Gains aller Bänder (0 … 2, 1 = wie eingestellt)
    #[serde(default = "eins", skip_serializing_if = "ist_eins")]
    pub skalierung: f64,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub analyzer: EqAnalyzer,
    /// Anzeigebereich der Kurve in dB (±3, ±6, ±12, ±30); nur Ansicht
    #[serde(default = "eq_bereich_standard", skip_serializing_if = "ist_eq_bereich_standard")]
    pub bereich_db: f64,
    /// Phasenmodus (bestimmt die Latenz)
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub phasenmodus: EqPhasenmodus,
    /// Auflösung im Modus „Lineare Phase“
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub aufloesung: EqAufloesung,
    /// Klangfärbung
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub charakter: EqCharakter,
    /// Pegel nach dem EQ aus den Einstellungen schätzen und ausgleichen
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub auto_gain: bool,
    /// Balance am Ausgang, −1 (nur links bzw. Mitte) … +1 (nur rechts bzw. Seite), 0 = beide voll
    #[serde(default, skip_serializing_if = "ist_null")]
    pub balance: f64,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub balance_art: EqBalanceArt,
    /// Polarität am Ausgang drehen
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub phase_drehen: bool,
    /// Gespeicherte Bezugsspektren für den EQ-Angleich (kein Klang; die Oberfläche legt sie an
    /// und liest sie, auch aus den anderen Kanal-EQs des Projekts)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bezugsspektren: Vec<EqBezugsspektrum>,
}

/// Ein gespeichertes Langzeitspektrum als Bezug für den EQ-Angleich: Pegel in dB je Punkt des
/// Rasters aus `osynth_geraete::eq::angleich` (24 Punkte je Oktave ab 20 Hz).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqBezugsspektrum {
    pub name: String,
    pub db: Vec<f64>,
}

impl EqBezugsspektrum {
    /// Tiefster und höchster Pegel, der gespeichert wird
    pub const BODEN_DB: f64 = -200.0;
    pub const DECKEL_DB: f64 = 60.0;

    /// Aus Pegeln in dB: nicht endliche Werte werden zum Boden, alles auf Hundertstel gerundet
    /// und begrenzt (im Projekt steht nie `NaN` oder `Inf`).
    pub fn neu(name: &str, db: &[f64]) -> EqBezugsspektrum {
        let sauber = |v: f64| if v.is_finite() { (v.clamp(Self::BODEN_DB, Self::DECKEL_DB) * 100.0).round() / 100.0 } else { Self::BODEN_DB };
        EqBezugsspektrum { name: name.to_string(), db: db.iter().copied().map(sauber).collect() }
    }
}

fn eins() -> f64 {
    1.0
}
fn eq_bereich_standard() -> f64 {
    12.0
}
fn ist_eq_bereich_standard(x: &f64) -> bool {
    *x == 12.0
}

impl Default for EqEinstellung {
    fn default() -> Self {
        EqEinstellung {
            baender: Vec::new(),
            ausgang_db: 0.0,
            skalierung: 1.0,
            analyzer: EqAnalyzer::default(),
            bereich_db: eq_bereich_standard(),
            phasenmodus: EqPhasenmodus::OhneLatenz,
            aufloesung: EqAufloesung::Mittel,
            charakter: EqCharakter::Sauber,
            auto_gain: false,
            balance: 0.0,
            balance_art: EqBalanceArt::LinksRechts,
            phase_drehen: false,
            bezugsspektren: Vec::new(),
        }
    }
}

impl EqEinstellung {
    pub fn band(&self, platz: u8) -> Option<&EqBand> {
        self.baender.iter().find(|b| b.platz == platz)
    }

    pub fn band_mut(&mut self, platz: u8) -> Option<&mut EqBand> {
        self.baender.iter_mut().find(|b| b.platz == platz)
    }

    /// Kleinster freier Platz, `None` wenn alle 24 belegt sind.
    pub fn freier_platz(&self) -> Option<u8> {
        (0..EQ_BAENDER as u8).find(|p| self.band(*p).is_none())
    }

    /// Band auf dem kleinsten freien Platz anlegen. Liefert den Platz.
    pub fn band_anlegen(&mut self, frequenz: f64) -> Option<u8> {
        let platz = self.freier_platz()?;
        self.baender.push(EqBand::neu(platz, frequenz));
        self.baender.sort_by_key(|b| b.platz);
        Some(platz)
    }

    pub fn band_entfernen(&mut self, platz: u8) -> Option<EqBand> {
        let i = self.baender.iter().position(|b| b.platz == platz)?;
        Some(self.baender.remove(i))
    }

    fn band_oder_anlegen(&mut self, platz: u8) -> &mut EqBand {
        if self.band(platz).is_none() {
            self.baender.push(EqBand::neu(platz, 1000.0));
            self.baender.sort_by_key(|b| b.platz);
        }
        self.band_mut(platz).expect("gerade angelegt")
    }

    /// Regelt mindestens ein Band spektral (Q2)?
    pub fn spektral(&self) -> bool {
        self.baender.iter().any(|b| b.spektral())
    }

    /// Länge des Analysefensters der spektralen Dynamik in Samples: 2048, 4096 oder 8192 je
    /// nach Auflösung (über „Hoch“ bleibt es bei 8192), mal dem Faktor der Abtastrate. Um so
    /// viel verzögert die spektrale Stufe.
    pub fn spektral_fenster(&self, abtastrate: f64) -> usize {
        eq_spektral_fenster(self.aufloesung, abtastrate)
    }

    /// Latenz in Samples bei dieser Abtastrate: Phasenmodus ([`eq_latenz`]) plus Klangfärbung
    /// ([`EqCharakter::latenz`]) und, wenn ein Band spektral regelt, dazu ein Analysefenster der
    /// spektralen Stufe.
    pub fn latenz(&self, abtastrate: f64) -> usize {
        eq_latenz(self.phasenmodus, self.aufloesung, abtastrate) + self.charakter.latenz() + if self.spektral() { self.spektral_fenster(abtastrate) } else { 0 }
    }

    fn wert(&self, id: u32) -> Option<f64> {
        use eq_param::*;
        if let Some((platz, k)) = zerlegen_ext(id) {
            bereich(id)?;
            let standard = EqBand::neu(platz, 1000.0);
            let b = self.band(platz).unwrap_or(&standard);
            return Some(match k {
                FORM => b.typ as u8 as f64,
                STEILWAND => b.steilwand as u8 as f64,
                STAND => b.stand as f64,
                DYN_MODUS => b.dyn_modus as u8 as f64,
                DYN_ATTACK => b.dyn_attack,
                DYN_RELEASE => b.dyn_release,
                DYN_AUSLOESER => b.dyn_ausloeser as u8 as f64,
                AUSLOESER_TIEF => b.ausloeser_tief,
                AUSLOESER_HOCH => b.ausloeser_hoch,
                SPEKTRAL_DICHTE => b.spektral_dichte,
                SPEKTRAL_NEIGUNG => b.spektral_neigung as u8 as f64,
                DYN_UMGEHEN => b.dyn_umgehen as u8 as f64,
                _ => return None,
            });
        }
        if let Some((platz, k)) = zerlegen(id) {
            bereich(id)?;
            let standard = EqBand::neu(platz, 1000.0);
            let b = self.band(platz);
            if k == BENUTZT {
                return Some(if b.is_some() { 1.0 } else { 0.0 });
            }
            let b = b.unwrap_or(&standard);
            return Some(match k {
                AN => b.an as u8 as f64,
                // der alte Parameter kennt nur die alten Arten; die Art selbst steht in FORM
                TYP => (b.typ as u8 as f64).min((EqTyp::NAMEN_ALT.len() - 1) as f64),
                FREQUENZ => b.frequenz,
                GAIN => b.gain_db,
                Q => b.q,
                FLANKE => EQ_FLANKEN.iter().position(|&f| f == b.flanke).unwrap_or(1) as f64,
                KANAL => b.kanal as u8 as f64,
                DYNAMIK => b.dynamik_db,
                SCHWELLE => b.schwelle_db,
                SCHWELLE_AUTO => b.schwelle_auto as u8 as f64,
                ATTACK => b.attack_ms,
                RELEASE => b.release_ms,
                DYN_QUELLE => b.dyn_quelle as u8 as f64,
                _ => return None,
            });
        }
        match id {
            AUSGANG => Some(self.ausgang_db),
            SKALIERUNG => Some(self.skalierung),
            PHASENMODUS => Some(self.phasenmodus as u8 as f64),
            AUFLOESUNG => Some(self.aufloesung as u8 as f64),
            CHARAKTER => Some(self.charakter as u8 as f64),
            AUTO_GAIN => Some(self.auto_gain as u8 as f64),
            BALANCE => Some(self.balance),
            BALANCE_ART => Some(self.balance_art as u8 as f64),
            PHASE_DREHEN => Some(self.phase_drehen as u8 as f64),
            _ => None,
        }
    }

    /// `w` ist schon begrenzt und gerundet.
    fn setzen(&mut self, id: u32, w: f64) {
        use eq_param::*;
        if let Some((platz, k)) = zerlegen_ext(id) {
            let b = self.band_oder_anlegen(platz);
            match k {
                FORM => b.form_setzen(EqTyp::aus_index(w as usize)),
                STEILWAND => b.steilwand_setzen(w >= 0.5),
                STAND => b.stand = w as u8,
                DYN_MODUS => b.dyn_modus = DynModus::ALLE[(w as usize).min(DynModus::ALLE.len() - 1)],
                DYN_ATTACK => b.dyn_attack = w,
                DYN_RELEASE => b.dyn_release = w,
                DYN_AUSLOESER => b.dyn_ausloeser = if w >= 0.5 { DynAusloeser::Frei } else { DynAusloeser::Band },
                AUSLOESER_TIEF => b.ausloeser_tief = w,
                AUSLOESER_HOCH => b.ausloeser_hoch = w,
                SPEKTRAL_DICHTE => b.spektral_dichte = w,
                SPEKTRAL_NEIGUNG => b.spektral_neigung = w >= 0.5,
                DYN_UMGEHEN => b.dyn_umgehen = w >= 0.5,
                _ => {}
            }
            return;
        }
        if let Some((platz, k)) = zerlegen(id) {
            if k == BENUTZT {
                if w >= 0.5 {
                    self.band_oder_anlegen(platz);
                } else {
                    self.band_entfernen(platz);
                }
                return;
            }
            let b = self.band_oder_anlegen(platz);
            match k {
                AN => b.an = w >= 0.5,
                TYP => b.form_setzen(EqTyp::aus_index(w as usize)),
                FREQUENZ => b.frequenz = w,
                GAIN => b.gain_db = w,
                Q => b.q = w,
                FLANKE => b.flanke_setzen(EQ_FLANKEN[(w as usize).min(EQ_FLANKEN.len() - 1)]),
                KANAL => b.kanal = EqKanal::ALLE[(w as usize).min(EqKanal::ALLE.len() - 1)],
                DYNAMIK => b.dynamik_db = w,
                SCHWELLE => b.schwelle_db = w,
                SCHWELLE_AUTO => b.schwelle_auto = w >= 0.5,
                ATTACK => b.attack_ms = w,
                RELEASE => b.release_ms = w,
                DYN_QUELLE => b.dyn_quelle = if w >= 0.5 { DynQuelle::Sidechain } else { DynQuelle::Eigen },
                _ => {}
            }
            return;
        }
        match id {
            AUSGANG => self.ausgang_db = w,
            SKALIERUNG => self.skalierung = w,
            PHASENMODUS => self.phasenmodus = EqPhasenmodus::ALLE[(w as usize).min(2)],
            AUFLOESUNG => self.aufloesung = EqAufloesung::ALLE[(w as usize).min(4)],
            CHARAKTER => self.charakter = EqCharakter::ALLE[(w as usize).min(2)],
            AUTO_GAIN => self.auto_gain = w >= 0.5,
            BALANCE => self.balance = w,
            BALANCE_ART => self.balance_art = if w >= 0.5 { EqBalanceArt::MitteSeite } else { EqBalanceArt::LinksRechts },
            PHASE_DREHEN => self.phase_drehen = w >= 0.5,
            _ => {}
        }
    }
}

/// Parameter-IDs des Kanal-EQ. Global: `0..16`. Band auf Platz `p`: `16 + p·16 + k` mit den
/// Konstanten `k` unten ([`eq_param::band`]). Seit OSY-59 dazu je Band ein zweiter Block ab
/// [`eq_param::EXT_BASIS`]: `400 + p·16 + k` ([`eq_param::band_ext`]).
///
/// Aufteilung (Auftrag 0291): global 2 … 9 Filter und Phase, 10 … 15 Dynamik und Spektral; im
/// zweiten Block k 0 … 7 Filter und Phase, k 8 … 15 Dynamik und Spektral.
pub mod eq_param {
    use super::*;

    pub const AUSGANG: u32 = 0;
    pub const SKALIERUNG: u32 = 1;
    /// Phasenmodus ([`EqPhasenmodus`]). Ändert die Latenz: Die Engine baut den Graphen neu;
    /// ein laufendes Gerät behält seinen Modus (nicht automatisierbar).
    pub const PHASENMODUS: u32 = 2;
    /// Auflösung der linearen Phase ([`EqAufloesung`]); wie der Phasenmodus nicht automatisierbar
    pub const AUFLOESUNG: u32 = 3;
    /// Klangfärbung ([`EqCharakter`]). Von und zu „Sauber“ ändert sich die Latenz: wie der
    /// Phasenmodus nicht automatisierbar
    pub const CHARAKTER: u32 = 4;
    pub const AUTO_GAIN: u32 = 5;
    /// Balance am Ausgang, −1 … +1
    pub const BALANCE: u32 = 6;
    pub const BALANCE_ART: u32 = 7;
    pub const PHASE_DREHEN: u32 = 8;
    /// erste Band-ID
    pub const BAND_BASIS: u32 = 16;
    /// IDs je Band (nicht alle belegt)
    pub const JE_BAND: u32 = 16;
    /// erste ID des zweiten Blocks je Band
    pub const EXT_BASIS: u32 = 400;
    pub const ANZAHL: u32 = EXT_BASIS + JE_BAND * EQ_BAENDER as u32;

    // --- zweiter Block je Band ---
    /// Art des Bands mit allen Formen ([`EqTyp::ALLE`]). Der alte Parameter [`TYP`] behält
    /// seine acht Stufen, damit Automation aus alten Projekten dieselbe Art trifft.
    pub const FORM: u32 = 0;
    /// Steilwand (Brickwall) statt der Flanke; nur Hoch- und Tiefpass
    pub const STEILWAND: u32 = 1;
    /// Rechenstand des Bands ([`EqBand::stand`]); kein Regler, steht nicht in der Parameterliste
    pub const STAND: u32 = 2;
    /// Dynamik des Bands umgehen (Q2). Liegt auf dem freien Platz unter dem Block k 8 … 15,
    /// der voll ist.
    pub const DYN_UMGEHEN: u32 = 7;
    // zweiter Block, Q2 (k 8 … 15): Dynamik
    /// Wie die Dynamik rechnet ([`DynModus`])
    pub const DYN_MODUS: u32 = 8;
    pub const DYN_ATTACK: u32 = 9;
    pub const DYN_RELEASE: u32 = 10;
    pub const DYN_AUSLOESER: u32 = 11;
    pub const AUSLOESER_TIEF: u32 = 12;
    pub const AUSLOESER_HOCH: u32 = 13;
    pub const SPEKTRAL_DICHTE: u32 = 14;
    pub const SPEKTRAL_NEIGUNG: u32 = 15;
    /// Grenzen des freien Auslösers in Hz
    pub const AUSLOESER_MIN: f64 = 10.0;
    pub const AUSLOESER_MAX: f64 = 20_000.0;

    /// 1 = Band angelegt
    pub const BENUTZT: u32 = 0;
    pub const AN: u32 = 1;
    pub const TYP: u32 = 2;
    pub const FREQUENZ: u32 = 3;
    pub const GAIN: u32 = 4;
    pub const Q: u32 = 5;
    pub const FLANKE: u32 = 6;
    pub const KANAL: u32 = 7;
    pub const DYNAMIK: u32 = 8;
    pub const SCHWELLE: u32 = 9;
    pub const SCHWELLE_AUTO: u32 = 10;
    pub const ATTACK: u32 = 11;
    pub const RELEASE: u32 = 12;
    pub const DYN_QUELLE: u32 = 13;
    /// belegte IDs je Band
    pub const BELEGT: u32 = 14;

    pub const FREQ_MIN: f64 = 10.0;
    pub const FREQ_MAX: f64 = 30_000.0;
    pub const GAIN_MAX: f64 = 30.0;
    pub const Q_MIN: f64 = 0.025;
    pub const Q_MAX: f64 = 40.0;

    /// Parameter-ID des Parameters `k` von Band `platz`.
    pub const fn band(platz: u8, k: u32) -> u32 {
        BAND_BASIS + platz as u32 * JE_BAND + k
    }

    /// Parameter-ID des Parameters `k` im zweiten Block von Band `platz`.
    pub const fn band_ext(platz: u8, k: u32) -> u32 {
        EXT_BASIS + platz as u32 * JE_BAND + k
    }

    /// ID → (Platz, Parameter im zweiten Block); `None` für alle anderen IDs.
    pub fn zerlegen_ext(id: u32) -> Option<(u8, u32)> {
        if (EXT_BASIS..ANZAHL).contains(&id) {
            let r = id - EXT_BASIS;
            Some(((r / JE_BAND) as u8, r % JE_BAND))
        } else {
            None
        }
    }

    /// ID → (Platz, Parameter im Band); `None` für globale IDs, den zweiten Block und außerhalb.
    pub fn zerlegen(id: u32) -> Option<(u8, u32)> {
        if (BAND_BASIS..EXT_BASIS).contains(&id) {
            let r = id - BAND_BASIS;
            Some(((r / JE_BAND) as u8, r % JE_BAND))
        } else {
            None
        }
    }

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        if let Some((_, k)) = zerlegen_ext(id) {
            return Some(match k {
                FORM => ParamBereich::auswahl(&EqTyp::NAMEN, 0),
                STEILWAND => ParamBereich::schalter(false),
                STAND => ParamBereich { min: 0.0, max: EQ_STAND as f64, standard: EQ_STAND as f64, skala: ParamSkala::Stufen, einheit: Keine },
                // Vorgabe „Band“: Ein Band, das über seine Parameter entsteht, ist neu
                DYN_MODUS => ParamBereich::auswahl(&DynModus::NAMEN, 1),
                DYN_ATTACK | DYN_RELEASE | SPEKTRAL_DICHTE => ParamBereich::linear(0.0, 1.0, 0.5, Prozent),
                DYN_AUSLOESER => ParamBereich::auswahl(&DynAusloeser::NAMEN, 0),
                AUSLOESER_TIEF => ParamBereich::log(AUSLOESER_MIN, AUSLOESER_MAX, AUSLOESER_MIN, Hz),
                AUSLOESER_HOCH => ParamBereich::log(AUSLOESER_MIN, AUSLOESER_MAX, AUSLOESER_MAX, Hz),
                SPEKTRAL_NEIGUNG => ParamBereich::schalter(true),
                DYN_UMGEHEN => ParamBereich::schalter(false),
                _ => return None,
            });
        }
        if let Some((_, k)) = zerlegen(id) {
            return Some(match k {
                BENUTZT => ParamBereich::schalter(false),
                AN => ParamBereich::schalter(true),
                TYP => ParamBereich::auswahl(&EqTyp::NAMEN_ALT, 0),
                FREQUENZ => ParamBereich::log(FREQ_MIN, FREQ_MAX, 1000.0, Hz),
                GAIN => ParamBereich::linear(-GAIN_MAX, GAIN_MAX, 0.0, Db),
                Q => ParamBereich::log(Q_MIN, Q_MAX, 1.0, Keine),
                FLANKE => ParamBereich::auswahl(&EQ_FLANKEN_NAMEN, 1),
                KANAL => ParamBereich::auswahl(&EqKanal::NAMEN, 0),
                DYNAMIK => ParamBereich::linear(-GAIN_MAX, GAIN_MAX, 0.0, Db),
                SCHWELLE => ParamBereich::linear(-80.0, 0.0, -30.0, Db),
                SCHWELLE_AUTO => ParamBereich::schalter(true),
                ATTACK => ParamBereich::log(0.1, 500.0, 20.0, Ms),
                RELEASE => ParamBereich::log(5.0, 5000.0, 150.0, Ms),
                DYN_QUELLE => ParamBereich::auswahl(&DynQuelle::NAMEN, 0),
                _ => return None,
            });
        }
        match id {
            AUSGANG => Some(ParamBereich::linear(-36.0, 36.0, 0.0, Db)),
            SKALIERUNG => Some(ParamBereich::linear(0.0, 2.0, 1.0, Prozent)),
            PHASENMODUS => Some(ParamBereich::auswahl(&EqPhasenmodus::NAMEN, 0)),
            AUFLOESUNG => Some(ParamBereich::auswahl(&EqAufloesung::NAMEN, 1)),
            CHARAKTER => Some(ParamBereich::auswahl(&EqCharakter::NAMEN, 0)),
            AUTO_GAIN => Some(ParamBereich::schalter(false)),
            BALANCE => Some(ParamBereich::linear(-1.0, 1.0, 0.0, Keine)),
            BALANCE_ART => Some(ParamBereich::auswahl(&EqBalanceArt::NAMEN, 0)),
            PHASE_DREHEN => Some(ParamBereich::schalter(false)),
            _ => None,
        }
    }

    /// Lässt sich der Parameter im Lauf ändern (Automation, zeitgenaue Änderung)? Phasenmodus,
    /// Auflösung, Charakter und der Dynamik-Modus eines Bands (Spektral) nicht: Sie bestimmen
    /// die Latenz, und die steht für ein Gerät fest; ändert man sie im Projekt, baut die Engine
    /// den Graphen neu.
    pub fn automatisierbar(id: u32) -> bool {
        !matches!(id, PHASENMODUS | AUFLOESUNG | CHARAKTER) && !matches!(zerlegen_ext(id), Some((_, DYN_MODUS)))
    }

    /// Text des Parameters Q in der gewählten Zählung (OSY-83): `wert` ist das innere Q.
    pub fn q_text(zaehlung: EqGueteZaehlung, wert: f64) -> String {
        zaehlung.text(wert.clamp(Q_MIN, Q_MAX))
    }

    pub fn name(id: u32) -> Option<String> {
        if let Some((platz, k)) = zerlegen_ext(id) {
            let n = match k {
                FORM => "Form",
                STEILWAND => "Steilwand",
                STAND => "Rechenstand",
                DYN_MODUS => "Dynamik-Modus",
                DYN_ATTACK => "Dynamik Attack",
                DYN_RELEASE => "Dynamik Release",
                DYN_AUSLOESER => "Auslöser",
                AUSLOESER_TIEF => "Auslöser von",
                AUSLOESER_HOCH => "Auslöser bis",
                SPEKTRAL_DICHTE => "Spektral Dichte",
                SPEKTRAL_NEIGUNG => "Spektral Neigung",
                DYN_UMGEHEN => "Dynamik umgehen",
                _ => return None,
            };
            return Some(format!("Band {} {n}", platz + 1));
        }
        if let Some((platz, k)) = zerlegen(id) {
            let n = match k {
                BENUTZT => "angelegt",
                AN => "an",
                TYP => "Art",
                FREQUENZ => "Frequenz",
                GAIN => "Gain",
                Q => "Q",
                FLANKE => "Flanke",
                KANAL => "Kanal",
                DYNAMIK => "Dynamik",
                SCHWELLE => "Schwelle",
                SCHWELLE_AUTO => "Schwelle automatisch",
                ATTACK => "Attack",
                RELEASE => "Release",
                DYN_QUELLE => "Dynamik-Quelle",
                _ => return None,
            };
            return Some(format!("Band {} {n}", platz + 1));
        }
        match id {
            AUSGANG => Some("Ausgang".into()),
            SKALIERUNG => Some("Gain-Skalierung".into()),
            PHASENMODUS => Some("Phasenmodus".into()),
            AUFLOESUNG => Some("Auflösung".into()),
            CHARAKTER => Some("Charakter".into()),
            AUTO_GAIN => Some("Auto Gain".into()),
            BALANCE => Some("Balance".into()),
            BALANCE_ART => Some("Balance-Art".into()),
            PHASE_DREHEN => Some("Phase drehen".into()),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Kompressor
// ---------------------------------------------------------------------------

/// Stil des Kompressors (OSY-62). Eigene Namen; die Reihenfolge ist die der Tasten am Gerät.
/// Die Stile sind an Black-Box-Messungen eines modernen Studio-Kompressors ausgerichtet
/// (`docs/messungen/geraete/kompressor/proc3-vergleich.md`).
///
/// **Rückwärtskompatibilität:** Projekte vor OSY-62 speichern die sieben Schaltungen nach
/// Logic-Vorbild. Die Serde-Aliase laden jede davon in den nächstliegenden Stil:
///
/// | alt (JSON) | neu |
/// |---|---|
/// | `digital` (Klar Digital) | `klar` |
/// | `studio_vca` (VCA Studio, rückgekoppelt) | `klassik` |
/// | `studio_fet` (FET Studio) | `punch` |
/// | `klassik_vca` (VCA Klassik, dbx-160-Punch) | `punch` |
/// | `bus_vca` (VCA Bus) | `bus` |
/// | `vintage_fet` (FET Vintage, aggressiv) | `pumpen` |
/// | `opto` (Opto Röhre) | `opto` |
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KompTyp {
    /// neutral und durchsichtig, Allzweck
    #[default]
    #[serde(alias = "digital")]
    Klar,
    /// knackig, hartes Knie, kurzes festes Release
    #[serde(alias = "studio_fet", alias = "klassik_vca")]
    Punch,
    /// rückgekoppelt, festes Knie, stark programmabhängiges Release
    #[serde(alias = "studio_vca")]
    Klassik,
    /// Optozelle: weicher Einsatz, Detektor hört die Höhen etwas lauter
    Opto,
    /// sehr breites Knie mit hoher wirksamer Ratio, langsamer Attack, Release folgt dem Programm
    Gesang,
    /// genaue Kennlinie, langes, ruhiges Release, verzerrungsfrei
    Master,
    /// schneller Attack, programmabhängiges Release, Bass im Detektor leicht zurückgenommen
    #[serde(alias = "bus_vca")]
    Bus,
    /// sehr schneller Attack, festes Release: hörbares Atmen
    #[serde(alias = "vintage_fet")]
    Pumpen,
}

impl KompTyp {
    pub const ALLE: [KompTyp; 8] =
        [KompTyp::Klar, KompTyp::Punch, KompTyp::Klassik, KompTyp::Opto, KompTyp::Gesang, KompTyp::Master, KompTyp::Bus, KompTyp::Pumpen];
    /// Namen der Tasten am Gerät: erste Zeile (Stil), zweite Zeile (Charakter). **Die eine
    /// Stelle für die Namen.**
    pub const NAMEN_ZEILEN: [(&'static str, &'static str); 8] = [
        ("Klar", "Neutral"),
        ("Punch", "Knackig"),
        ("Klassik", "Feedback"),
        ("Opto", "Weich"),
        ("Gesang", "Vocal"),
        ("Master", "Summe"),
        ("Bus", "Kleber"),
        ("Pumpen", "Atmen"),
    ];
    /// Namen in einer Zeile (Parameterlisten, Automation, Versionsvergleich)
    pub const NAMEN: [&'static str; 8] = ["Klar", "Punch", "Klassik", "Opto", "Gesang", "Master", "Bus", "Pumpen"];

    pub fn name(self) -> &'static str {
        KompTyp::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> KompTyp {
        KompTyp::ALLE[i.min(KompTyp::ALLE.len() - 1)]
    }
}

/// Auto Gain: Lautheit nach der Kompression automatisch ausgleichen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoGain {
    #[default]
    Aus,
    /// gleicht auf 0 dBFS aus
    NullDb,
    /// gleicht auf −12 dBFS aus
    Minus12Db,
}

impl AutoGain {
    pub const ALLE: [AutoGain; 3] = [AutoGain::Aus, AutoGain::NullDb, AutoGain::Minus12Db];
    pub const NAMEN: [&'static str; 3] = ["Aus", "0 dB", "−12 dB"];
}

/// Verzerrung hinter der Kompression.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verzerrung {
    #[default]
    Aus,
    Weich,
    Hart,
    Clip,
}

impl Verzerrung {
    pub const ALLE: [Verzerrung; 4] = [Verzerrung::Aus, Verzerrung::Weich, Verzerrung::Hart, Verzerrung::Clip];
    pub const NAMEN: [&'static str; 4] = ["Aus", "Weich", "Hart", "Clip"];
}

/// Wie der Detektor Stereo zusammenfasst.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Erkennung {
    /// der lautere Kanal bestimmt
    #[default]
    Max,
    /// die Summe beider Kanäle bestimmt
    Summe,
}

impl Erkennung {
    pub const NAMEN: [&'static str; 2] = ["Max", "Summe"];
}

/// Peak oder RMS im Detektor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Messart {
    #[default]
    Peak,
    Rms,
}

impl Messart {
    pub const NAMEN: [&'static str; 2] = ["Peak", "RMS"];
}

/// Filter im Sidechain-Weg des Kompressors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScFilterTyp {
    Tiefpass,
    Bandpass,
    #[default]
    Hochpass,
    /// parametrische Glocke
    Glocke,
    /// Höhen-Shelf
    HoehenRegal,
}

impl ScFilterTyp {
    pub const ALLE: [ScFilterTyp; 5] = [ScFilterTyp::Tiefpass, ScFilterTyp::Bandpass, ScFilterTyp::Hochpass, ScFilterTyp::Glocke, ScFilterTyp::HoehenRegal];
    pub const NAMEN: [&'static str; 5] = ["Tiefpass", "Bandpass", "Hochpass", "Glocke", "Höhen-Shelf"];
}

/// Was die große Anzeige des Kompressors zeigt (Ansicht, kein Klang).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KompAnzeige {
    /// Zeigerinstrument für die Pegelminderung
    #[default]
    Zeiger,
    /// Kennlinie mit Verlauf
    Kurve,
}

/// Welche Seite des rechten Bedienfelds offen ist (Ansicht, kein Klang).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KompSeite {
    Sidechain,
    #[default]
    Ausgang,
}

/// Einstellungen des Kompressors. Wertebereiche: [`komp_param::bereich`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KompEinstellung {
    pub typ: KompTyp,
    /// dBFS
    pub schwelle_db: f64,
    /// 1 … 30 (:1)
    pub ratio: f64,
    /// dB
    pub makeup_db: f64,
    /// 0 = hartes Knie … 1 = weichstes
    pub knee: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub auto_release: bool,
    pub auto_gain: AutoGain,
    /// Pegel vor der Kompression, dB
    pub eingang_db: f64,
    /// Pegel am Ausgang, dB
    pub ausgang_db: f64,
    /// 0 = nur Eingang (trocken), 1 = nur komprimiert
    pub mix: f64,
    pub limiter: bool,
    /// dBFS
    pub limiter_schwelle_db: f64,
    pub verzerrung: Verzerrung,
    pub erkennung: Erkennung,
    pub messart: Messart,
    pub sc_filter: bool,
    pub sc_filter_typ: ScFilterTyp,
    /// Hz
    pub sc_frequenz: f64,
    pub sc_q: f64,
    /// dB (nur Glocke und Höhen-Shelf)
    pub sc_gain_db: f64,
    /// Sidechain abhören: Am Ausgang liegt das Signal, auf das der Detektor hört
    pub abhoeren: bool,
    pub anzeige: KompAnzeige,
    pub seite: KompSeite,
}

impl Default for KompEinstellung {
    fn default() -> Self {
        KompEinstellung {
            typ: KompTyp::Klar,
            schwelle_db: -20.0,
            ratio: 2.0,
            makeup_db: 0.0,
            knee: 0.7,
            attack_ms: 10.0,
            release_ms: 50.0,
            auto_release: false,
            auto_gain: AutoGain::Aus,
            eingang_db: 0.0,
            ausgang_db: 0.0,
            mix: 1.0,
            limiter: false,
            limiter_schwelle_db: 0.0,
            verzerrung: Verzerrung::Aus,
            erkennung: Erkennung::Max,
            messart: Messart::Peak,
            sc_filter: false,
            sc_filter_typ: ScFilterTyp::Hochpass,
            sc_frequenz: 100.0,
            sc_q: 0.71,
            sc_gain_db: 0.0,
            abhoeren: false,
            anzeige: KompAnzeige::Zeiger,
            seite: KompSeite::Ausgang,
        }
    }
}

impl KompEinstellung {
    fn wert(&self, id: u32) -> Option<f64> {
        use komp_param::*;
        Some(match id {
            TYP => self.typ as u8 as f64,
            SCHWELLE => self.schwelle_db,
            RATIO => self.ratio,
            MAKEUP => self.makeup_db,
            KNEE => self.knee,
            ATTACK => self.attack_ms,
            RELEASE => self.release_ms,
            AUTO_RELEASE => self.auto_release as u8 as f64,
            AUTO_GAIN => self.auto_gain as u8 as f64,
            EINGANG => self.eingang_db,
            AUSGANG => self.ausgang_db,
            MIX => self.mix,
            LIMITER => self.limiter as u8 as f64,
            LIMITER_SCHWELLE => self.limiter_schwelle_db,
            VERZERRUNG => self.verzerrung as u8 as f64,
            ERKENNUNG => self.erkennung as u8 as f64,
            MESSART => self.messart as u8 as f64,
            SC_FILTER => self.sc_filter as u8 as f64,
            SC_FILTER_TYP => self.sc_filter_typ as u8 as f64,
            SC_FREQUENZ => self.sc_frequenz,
            SC_Q => self.sc_q,
            SC_GAIN => self.sc_gain_db,
            ABHOEREN => self.abhoeren as u8 as f64,
            _ => return None,
        })
    }

    /// `w` ist schon begrenzt und gerundet.
    fn setzen(&mut self, id: u32, w: f64) {
        use komp_param::*;
        let i = w as usize;
        match id {
            TYP => self.typ = KompTyp::aus_index(i),
            SCHWELLE => self.schwelle_db = w,
            RATIO => self.ratio = w,
            MAKEUP => self.makeup_db = w,
            KNEE => self.knee = w,
            ATTACK => self.attack_ms = w,
            RELEASE => self.release_ms = w,
            AUTO_RELEASE => self.auto_release = w >= 0.5,
            AUTO_GAIN => self.auto_gain = AutoGain::ALLE[i.min(2)],
            EINGANG => self.eingang_db = w,
            AUSGANG => self.ausgang_db = w,
            MIX => self.mix = w,
            LIMITER => self.limiter = w >= 0.5,
            LIMITER_SCHWELLE => self.limiter_schwelle_db = w,
            VERZERRUNG => self.verzerrung = Verzerrung::ALLE[i.min(3)],
            ERKENNUNG => self.erkennung = if w >= 0.5 { Erkennung::Summe } else { Erkennung::Max },
            MESSART => self.messart = if w >= 0.5 { Messart::Rms } else { Messart::Peak },
            SC_FILTER => self.sc_filter = w >= 0.5,
            SC_FILTER_TYP => self.sc_filter_typ = ScFilterTyp::ALLE[i.min(4)],
            SC_FREQUENZ => self.sc_frequenz = w,
            SC_Q => self.sc_q = w,
            SC_GAIN => self.sc_gain_db = w,
            ABHOEREN => self.abhoeren = w >= 0.5,
            _ => {}
        }
    }
}

/// Parameter-IDs des Kompressors.
pub mod komp_param {
    use super::*;

    pub const TYP: u32 = 0;
    pub const SCHWELLE: u32 = 1;
    pub const RATIO: u32 = 2;
    pub const MAKEUP: u32 = 3;
    pub const KNEE: u32 = 4;
    pub const ATTACK: u32 = 5;
    pub const RELEASE: u32 = 6;
    pub const AUTO_RELEASE: u32 = 7;
    pub const AUTO_GAIN: u32 = 8;
    pub const EINGANG: u32 = 9;
    pub const AUSGANG: u32 = 10;
    pub const MIX: u32 = 11;
    pub const LIMITER: u32 = 12;
    pub const LIMITER_SCHWELLE: u32 = 13;
    pub const VERZERRUNG: u32 = 14;
    pub const ERKENNUNG: u32 = 15;
    pub const MESSART: u32 = 16;
    pub const SC_FILTER: u32 = 17;
    pub const SC_FILTER_TYP: u32 = 18;
    pub const SC_FREQUENZ: u32 = 19;
    pub const SC_Q: u32 = 20;
    pub const SC_GAIN: u32 = 21;
    pub const ABHOEREN: u32 = 22;
    pub const ANZAHL: u32 = 23;

    /// Reglerweg der Ratio wie am Gerät: 1 · 1,4 · 2 · 3 · 5 · 8 · 12 · 20 · 30 in gleichen Schritten
    pub const RATIO_WEG: [(f64, f64); 9] =
        [(0.0, 1.0), (0.125, 1.4), (0.25, 2.0), (0.375, 3.0), (0.5, 5.0), (0.625, 8.0), (0.75, 12.0), (0.875, 20.0), (1.0, 30.0)];
    /// Make-up: −20 · −15 · −10 · −5 · 0 · 5 · 10 · 15 · 20 · 30 · 40 · 50 dB in gleichen Schritten
    pub const MAKEUP_WEG: [(f64, f64); 12] = [
        (0.0, -20.0),
        (1.0 / 11.0, -15.0),
        (2.0 / 11.0, -10.0),
        (3.0 / 11.0, -5.0),
        (4.0 / 11.0, 0.0),
        (5.0 / 11.0, 5.0),
        (6.0 / 11.0, 10.0),
        (7.0 / 11.0, 15.0),
        (8.0 / 11.0, 20.0),
        (9.0 / 11.0, 30.0),
        (10.0 / 11.0, 40.0),
        (1.0, 50.0),
    ];
    /// Attack: 0 · 5 · 10 · 15 · 20 · 50 · 80 · 120 · 160 · 200 ms in gleichen Schritten
    pub const ATTACK_WEG: [(f64, f64); 10] = [
        (0.0, 0.0),
        (1.0 / 9.0, 5.0),
        (2.0 / 9.0, 10.0),
        (3.0 / 9.0, 15.0),
        (4.0 / 9.0, 20.0),
        (5.0 / 9.0, 50.0),
        (6.0 / 9.0, 80.0),
        (7.0 / 9.0, 120.0),
        (8.0 / 9.0, 160.0),
        (1.0, 200.0),
    ];
    /// Release: 5 · 10 · 20 · 50 · 100 · 200 · 500 · 1000 · 2000 · 5000 ms in gleichen Schritten
    pub const RELEASE_WEG: [(f64, f64); 10] = [
        (0.0, 5.0),
        (1.0 / 9.0, 10.0),
        (2.0 / 9.0, 20.0),
        (3.0 / 9.0, 50.0),
        (4.0 / 9.0, 100.0),
        (5.0 / 9.0, 200.0),
        (6.0 / 9.0, 500.0),
        (7.0 / 9.0, 1000.0),
        (8.0 / 9.0, 2000.0),
        (1.0, 5000.0),
    ];

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        let d = KompEinstellung::default();
        Some(match id {
            TYP => ParamBereich::auswahl(&KompTyp::NAMEN, 0),
            SCHWELLE => ParamBereich::linear(-50.0, 0.0, d.schwelle_db, Db),
            RATIO => ParamBereich::stuetzen(&RATIO_WEG, d.ratio, Verhaeltnis),
            MAKEUP => ParamBereich::stuetzen(&MAKEUP_WEG, d.makeup_db, Db),
            KNEE => ParamBereich::linear(0.0, 1.0, d.knee, Keine),
            ATTACK => ParamBereich::stuetzen(&ATTACK_WEG, d.attack_ms, Ms),
            RELEASE => ParamBereich::stuetzen(&RELEASE_WEG, d.release_ms, Ms),
            AUTO_RELEASE => ParamBereich::schalter(d.auto_release),
            AUTO_GAIN => ParamBereich::auswahl(&AutoGain::NAMEN, 0),
            EINGANG => ParamBereich::linear(-30.0, 30.0, 0.0, Db),
            AUSGANG => ParamBereich::linear(-30.0, 30.0, 0.0, Db),
            MIX => ParamBereich::linear(0.0, 1.0, 1.0, Prozent),
            LIMITER => ParamBereich::schalter(false),
            LIMITER_SCHWELLE => ParamBereich::linear(-10.0, 0.0, 0.0, Db),
            VERZERRUNG => ParamBereich::auswahl(&Verzerrung::NAMEN, 0),
            ERKENNUNG => ParamBereich::auswahl(&Erkennung::NAMEN, 0),
            MESSART => ParamBereich::auswahl(&Messart::NAMEN, 0),
            SC_FILTER => ParamBereich::schalter(false),
            SC_FILTER_TYP => ParamBereich::auswahl(&ScFilterTyp::NAMEN, 2),
            SC_FREQUENZ => ParamBereich::log(20.0, 20_000.0, d.sc_frequenz, Hz),
            SC_Q => ParamBereich::log(0.1, 10.0, d.sc_q, Keine),
            SC_GAIN => ParamBereich::linear(-18.0, 18.0, 0.0, Db),
            ABHOEREN => ParamBereich::schalter(false),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            TYP => "Stil",
            SCHWELLE => "Schwelle",
            RATIO => "Ratio",
            MAKEUP => "Make-up",
            KNEE => "Knie",
            ATTACK => "Attack",
            RELEASE => "Release",
            AUTO_RELEASE => "Release automatisch",
            AUTO_GAIN => "Auto Gain",
            EINGANG => "Eingang",
            AUSGANG => "Ausgang",
            MIX => "Mix",
            LIMITER => "Limiter",
            LIMITER_SCHWELLE => "Limiter Schwelle",
            VERZERRUNG => "Verzerrung",
            ERKENNUNG => "Erkennung",
            MESSART => "Messart",
            SC_FILTER => "Sidechain-Filter",
            SC_FILTER_TYP => "Sidechain-Filter Art",
            SC_FREQUENZ => "Sidechain-Filter Frequenz",
            SC_Q => "Sidechain-Filter Q",
            SC_GAIN => "Sidechain-Filter Gain",
            ABHOEREN => "Sidechain abhören",
            _ => return None,
        })
    }
}

// ---------------------------------------------------------------------------
// Kanal-Werkzeug (OSY-30): Gain, Stereo-Breite, Mono, Phase, Balance, DC
// ---------------------------------------------------------------------------

fn bass_mono_hz_std() -> f64 {
    120.0
}

fn ist_bass_mono_hz_std(x: &f64) -> bool {
    *x == 120.0
}

fn breite_std() -> f64 {
    1.0
}

/// Einstellungen des Kanal-Werkzeugs (OSY-30).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WerkzeugEinstellung {
    /// Verstärkung in dB (−96…+24 dB; ≤ −95,9 dB = Stille)
    #[serde(skip_serializing_if = "ist_null")]
    pub gain_db: f64,
    /// Stereo-Breite als Faktor: 0 = Mono, 1 = Original (100 %), 2 = doppelt breit (200 %)
    #[serde(default = "breite_std", skip_serializing_if = "ist_eins")]
    pub breite: f64,
    /// Stereo-Balance: −1 = ganz links, 0 = Mitte, +1 = ganz rechts
    #[serde(skip_serializing_if = "ist_null")]
    pub balance: f64,
    /// Mono-Schalter (summiert L+R zu Mitte, behält die eingestellte Breite zum Zurückschalten)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub mono: bool,
    /// Polarität linker Kanal umkehren (× −1)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub phase_l: bool,
    /// Polarität rechter Kanal umkehren (× −1)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub phase_r: bool,
    /// Linken und rechten Kanal tauschen
    #[serde(skip_serializing_if = "ist_falsch")]
    pub tausch: bool,
    /// Gleichspannungs-Filter (~5 Hz Hochpass 1. Ordnung)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub dc_filter: bool,
    /// Tiefen unterhalb von `bass_mono_hz` auf Mono bündeln (Hochpass im Seitensignal)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub bass_mono: bool,
    /// Trennfrequenz für Bass-Mono in Hz (20…500 Hz)
    #[serde(default = "bass_mono_hz_std", skip_serializing_if = "ist_bass_mono_hz_std")]
    pub bass_mono_hz: f64,
}

fn ist_falsch(b: &bool) -> bool {
    !*b
}

impl Default for WerkzeugEinstellung {
    fn default() -> Self {
        WerkzeugEinstellung {
            gain_db: 0.0,
            breite: 1.0,
            balance: 0.0,
            mono: false,
            phase_l: false,
            phase_r: false,
            tausch: false,
            dc_filter: false,
            bass_mono: false,
            bass_mono_hz: 120.0,
        }
    }
}

impl WerkzeugEinstellung {
    fn wert(&self, id: u32) -> Option<f64> {
        use werkzeug_param::*;
        Some(match id {
            GAIN => self.gain_db,
            BREITE => self.breite,
            BALANCE => self.balance,
            MONO => self.mono as u8 as f64,
            PHASE_L => self.phase_l as u8 as f64,
            PHASE_R => self.phase_r as u8 as f64,
            TAUSCH => self.tausch as u8 as f64,
            DC_FILTER => self.dc_filter as u8 as f64,
            BASS_MONO => self.bass_mono as u8 as f64,
            BASS_MONO_HZ => self.bass_mono_hz,
            _ => return None,
        })
    }

    fn setzen(&mut self, id: u32, w: f64) {
        use werkzeug_param::*;
        match id {
            GAIN => self.gain_db = w,
            BREITE => self.breite = w,
            BALANCE => self.balance = w,
            MONO => self.mono = w >= 0.5,
            PHASE_L => self.phase_l = w >= 0.5,
            PHASE_R => self.phase_r = w >= 0.5,
            TAUSCH => self.tausch = w >= 0.5,
            DC_FILTER => self.dc_filter = w >= 0.5,
            BASS_MONO => self.bass_mono = w >= 0.5,
            BASS_MONO_HZ => self.bass_mono_hz = w,
            _ => {}
        }
    }
}

/// Parameter-IDs des Kanal-Werkzeugs (OSY-30).
pub mod werkzeug_param {
    use super::*;

    pub const GAIN: u32 = 0;
    pub const BREITE: u32 = 1;
    pub const BALANCE: u32 = 2;
    pub const MONO: u32 = 3;
    pub const PHASE_L: u32 = 4;
    pub const PHASE_R: u32 = 5;
    pub const TAUSCH: u32 = 6;
    pub const DC_FILTER: u32 = 7;
    pub const BASS_MONO: u32 = 8;
    pub const BASS_MONO_HZ: u32 = 9;
    pub const ANZAHL: u32 = 10;

    /// Reglerweg für Gain: Mitte (0,5) = 0 dB, fein zwischen −24 und +24 dB, ganz links −96 dB (Stille).
    pub const GAIN_WEG: [(f64, f64); 5] = [(0.0, -96.0), (0.25, -24.0), (0.5, 0.0), (0.75, 12.0), (1.0, 24.0)];

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        let d = WerkzeugEinstellung::default();
        Some(match id {
            GAIN => ParamBereich::stuetzen(&GAIN_WEG, d.gain_db, Db),
            BREITE => ParamBereich::linear(0.0, 2.0, d.breite, Prozent),
            BALANCE => ParamBereich::linear(-1.0, 1.0, d.balance, Prozent),
            MONO => ParamBereich::schalter(d.mono),
            PHASE_L => ParamBereich::schalter(d.phase_l),
            PHASE_R => ParamBereich::schalter(d.phase_r),
            TAUSCH => ParamBereich::schalter(d.tausch),
            DC_FILTER => ParamBereich::schalter(d.dc_filter),
            BASS_MONO => ParamBereich::schalter(d.bass_mono),
            BASS_MONO_HZ => ParamBereich::log(20.0, 500.0, d.bass_mono_hz, Hz),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            GAIN => "Gain",
            BREITE => "Breite",
            BALANCE => "Balance",
            MONO => "Mono",
            PHASE_L => "Phase L",
            PHASE_R => "Phase R",
            TAUSCH => "L/R tauschen",
            DC_FILTER => "DC-Filter",
            BASS_MONO => "Bass-Mono",
            BASS_MONO_HZ => "Bass-Mono Frequenz",
            _ => return None,
        })
    }
}

// ---------------------------------------------------------------------------
// Limiter (OSY-60): True-Peak-Lookahead-Limiter mit eigenen Charakter-Stilen
// ---------------------------------------------------------------------------

/// Charakter-Stil des Limiters (OSY-60, eigene Namen).
///
/// Die Reihenfolge der Varianten ist die Stufe des Parameters [`limiter_param::STIL`] und
/// bleibt: Neue Stile kommen hinten dazu. Die ersten fünf gab es schon vor dem Ausbau; sie
/// laden aus alten Projekten unter demselben Namen. Für die Anzeige gibt es
/// [`LimiterStil::REIHENFOLGE`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterStil {
    /// Der Allzweck-Stil: sehr sauber, sehr laut, auch mit fast keinem Lookahead
    #[default]
    Klar,
    /// Bleibt dem Klang treu, vermeidet Pumpen und Färbung
    Transparent,
    /// Hebt Transienten vor der Begrenzung an: erhält Druck und Klarheit
    Druckvoll,
    /// Begrenzt angriffslustig, nah am Clipping
    Laut,
    /// Nie Verzerrung: für leise, akustische Musik und einzelne Instrumente
    Sanft,
    /// Deutlich hörbar: kernig, pumpt etwas, für einzelne Spuren und Beats
    Wuchtig,
    /// Guter Mittelweg zwischen Lautheit und Durchsichtigkeit
    Ausgewogen,
    /// Für Gruppen und einzelne Spuren: klebt, pumpt, drückt zusammen
    Gruppe,
}

impl LimiterStil {
    pub const ALLE: [LimiterStil; 8] = [
        LimiterStil::Klar,
        LimiterStil::Transparent,
        LimiterStil::Druckvoll,
        LimiterStil::Laut,
        LimiterStil::Sanft,
        LimiterStil::Wuchtig,
        LimiterStil::Ausgewogen,
        LimiterStil::Gruppe,
    ];
    pub const NAMEN: [&'static str; 8] = ["Klar", "Transparent", "Druckvoll", "Laut", "Sanft", "Wuchtig", "Ausgewogen", "Gruppe"];
    /// Die fünf Stile vor OSY-60 (Stufen des alten Parameters [`limiter_param::STIL`])
    pub const NAMEN_ALT: [&'static str; 5] = ["Klar", "Transparent", "Druckvoll", "Laut", "Sanft"];
    /// Reihenfolge für die Auswahl in der Oberfläche: erst die vier klassischen Stile (die
    /// Transientenstufe regelt jede Halbwelle), dann die vier klirrarmen.
    pub const REIHENFOLGE: [LimiterStil; 8] = [
        LimiterStil::Transparent,
        LimiterStil::Wuchtig,
        LimiterStil::Druckvoll,
        LimiterStil::Ausgewogen,
        LimiterStil::Laut,
        LimiterStil::Klar,
        LimiterStil::Gruppe,
        LimiterStil::Sanft,
    ];

    pub fn name(self) -> &'static str {
        LimiterStil::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> LimiterStil {
        LimiterStil::ALLE[i.min(LimiterStil::ALLE.len() - 1)]
    }

    /// Ein Satz für die Oberfläche (Tooltip, Auswahlliste).
    pub fn beschreibung(self) -> &'static str {
        match self {
            LimiterStil::Klar => "Allzweck: sehr sauber und laut, auch mit fast keinem Lookahead",
            LimiterStil::Transparent => "Bleibt dem Klang treu, ohne Pumpen und Färbung",
            LimiterStil::Druckvoll => "Hebt Transienten vor der Begrenzung an, erhält Druck und Klarheit",
            LimiterStil::Laut => "Angriffslustig, nah am Clipping, für dichte Master",
            LimiterStil::Sanft => "Nie Verzerrung: für akustische Musik und einzelne Instrumente",
            LimiterStil::Wuchtig => "Kernig und hörbar, pumpt etwas: für Spuren und Beats",
            LimiterStil::Ausgewogen => "Mittelweg zwischen Lautheit und Durchsichtigkeit",
            LimiterStil::Gruppe => "Für Gruppen: klebt, pumpt, drückt zusammen",
        }
    }

    /// Klirrarme Stile: Die Minderung bleibt über die Schwingung eines Tons konstant, auch im
    /// Bass. Die anderen vier regeln jede Halbwelle (lauter, kantiger, mehr Klirr bei tiefen Tönen).
    pub fn klirrarm(self) -> bool {
        matches!(self, LimiterStil::Klar | LimiterStil::Laut | LimiterStil::Sanft | LimiterStil::Gruppe)
    }
}

/// Überabtastung im Limiter. Neue Stufen kommen hinten dazu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterUeberabtastung {
    #[default]
    Aus,
    X2,
    X4,
    X8,
    X16,
    X32,
}

impl LimiterUeberabtastung {
    pub const ALLE: [LimiterUeberabtastung; 6] =
        [LimiterUeberabtastung::Aus, LimiterUeberabtastung::X2, LimiterUeberabtastung::X4, LimiterUeberabtastung::X8, LimiterUeberabtastung::X16, LimiterUeberabtastung::X32];
    pub const NAMEN: [&'static str; 6] = ["Aus", "2×", "4×", "8×", "16×", "32×"];
    /// Die vier Stufen vor OSY-60 (alter Parameter [`limiter_param::UEBERABTASTUNG`])
    pub const NAMEN_ALT: [&'static str; 4] = ["Aus", "2×", "4×", "8×"];

    pub fn faktor(self) -> usize {
        1 << (self as usize)
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE[i.min(Self::ALLE.len() - 1)]
    }
}

/// Wortbreite, auf die der Ausgang gerundet wird (mit TPDF-Dither). Die Reihenfolge der
/// Varianten ist die Stufe des Parameters und bleibt; für die Anzeige gibt es
/// [`LimiterDither::REIHENFOLGE`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterDither {
    #[default]
    Aus,
    Bit16,
    Bit24,
    Bit18,
    Bit20,
    Bit22,
}

impl LimiterDither {
    pub const ALLE: [LimiterDither; 6] = [LimiterDither::Aus, LimiterDither::Bit16, LimiterDither::Bit24, LimiterDither::Bit18, LimiterDither::Bit20, LimiterDither::Bit22];
    pub const NAMEN: [&'static str; 6] = ["Aus", "16 Bit", "24 Bit", "18 Bit", "20 Bit", "22 Bit"];
    /// Die drei Stufen vor OSY-60 (alter Parameter [`limiter_param::DITHER`])
    pub const NAMEN_ALT: [&'static str; 3] = ["Aus", "16 Bit", "24 Bit"];
    /// Reihenfolge für die Auswahl in der Oberfläche
    pub const REIHENFOLGE: [LimiterDither; 6] = [LimiterDither::Aus, LimiterDither::Bit24, LimiterDither::Bit22, LimiterDither::Bit20, LimiterDither::Bit18, LimiterDither::Bit16];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE[i.min(Self::ALLE.len() - 1)]
    }

    /// Wortbreite in Bit; `None` = kein Dither, kein Runden.
    pub fn bits(self) -> Option<u32> {
        match self {
            LimiterDither::Aus => None,
            LimiterDither::Bit16 => Some(16),
            LimiterDither::Bit18 => Some(18),
            LimiterDither::Bit20 => Some(20),
            LimiterDither::Bit22 => Some(22),
            LimiterDither::Bit24 => Some(24),
        }
    }

    pub fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }
}

/// Rauschformung des Dithers: verschiebt das Rundungsrauschen dorthin, wo das Ohr es weniger hört.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterDitherForm {
    /// keine Formung: weißes Rauschen
    Flach,
    /// senkt das Rauschen im Ganzen um ein paar dB, hebt es über etwa 6 kHz
    Einfach,
    /// stärker: noch weniger Rauschen im Ganzen, über etwa 10 kHz deutlich mehr
    #[default]
    Optimiert,
    /// nach der Empfindlichkeit des Ohrs bei leisem Hören gewichtet (gedacht für 44,1 kHz)
    Gewichtet,
}

impl LimiterDitherForm {
    pub const ALLE: [LimiterDitherForm; 4] = [LimiterDitherForm::Flach, LimiterDitherForm::Einfach, LimiterDitherForm::Optimiert, LimiterDitherForm::Gewichtet];
    pub const NAMEN: [&'static str; 4] = ["Flach", "Einfach", "Optimiert", "Gewichtet"];
    /// Kennbuchstabe neben der Wortbreite („16 Bit (O)“)
    pub const KUERZEL: [&'static str; 4] = ["F", "E", "O", "G"];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE[i.min(Self::ALLE.len() - 1)]
    }

    pub fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }
}

/// Ziel der Lautheitsanzeige (integrierte Lautheit in LUFS).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterLautheitsZiel {
    /// −9 LUFS: üblich für Audio-CDs
    Cd,
    /// −14 LUFS: etwa das Ziel der Streaming-Dienste
    #[default]
    Streaming,
    /// −23 LUFS: EBU R 128 (Rundfunk)
    Ebu,
    /// −24 LUFS: ATSC A/85, TR-B32
    Atsc,
    /// freier Wert, siehe [`LimiterLautheit::ziel_eigen_lufs`]
    Eigen,
}

impl LimiterLautheitsZiel {
    pub const ALLE: [LimiterLautheitsZiel; 5] = [LimiterLautheitsZiel::Cd, LimiterLautheitsZiel::Streaming, LimiterLautheitsZiel::Ebu, LimiterLautheitsZiel::Atsc, LimiterLautheitsZiel::Eigen];
    pub const NAMEN: [&'static str; 5] = ["−9 (CD)", "−14 (Streaming)", "−23 (EBU R 128)", "−24 (ATSC A/85)", "Eigenes Ziel"];

    pub fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    /// Fester Zielwert in LUFS; `None` bei [`LimiterLautheitsZiel::Eigen`].
    pub fn lufs(self) -> Option<f64> {
        match self {
            LimiterLautheitsZiel::Cd => Some(-9.0),
            LimiterLautheitsZiel::Streaming => Some(-14.0),
            LimiterLautheitsZiel::Ebu => Some(-23.0),
            LimiterLautheitsZiel::Atsc => Some(-24.0),
            LimiterLautheitsZiel::Eigen => None,
        }
    }

    /// Deckel in dBTP, den die Norm oder der Dienst zu diesem Ziel verlangt oder empfiehlt
    /// (CD −0,1, Streaming und EBU R 128 −1, ATSC A/85 −2); `None` beim eigenen Ziel.
    pub fn deckel_dbtp(self) -> Option<f64> {
        match self {
            LimiterLautheitsZiel::Cd => Some(-0.1),
            LimiterLautheitsZiel::Streaming | LimiterLautheitsZiel::Ebu => Some(-1.0),
            LimiterLautheitsZiel::Atsc => Some(-2.0),
            LimiterLautheitsZiel::Eigen => None,
        }
    }
}

/// Skala der Lautheitsanzeige: so viele LU über dem Ziel reicht sie (nach unten das Doppelte,
/// wie die Skalen „EBU +9“ und „EBU +18“ aus EBU Tech 3341).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterLautheitsSkala {
    #[default]
    Plus9,
    Plus18,
}

impl LimiterLautheitsSkala {
    pub const ALLE: [LimiterLautheitsSkala; 2] = [LimiterLautheitsSkala::Plus9, LimiterLautheitsSkala::Plus18];
    pub const NAMEN: [&'static str; 2] = ["Ziel +9", "Ziel +18"];

    /// (LU unter dem Ziel, LU über dem Ziel)
    pub fn bereich_lu(self) -> (f64, f64) {
        match self {
            LimiterLautheitsSkala::Plus9 => (-18.0, 9.0),
            LimiterLautheitsSkala::Plus18 => (-36.0, 18.0),
        }
    }
}

/// Welche Lautheit die Anzeige groß zeigt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterLautheitsZeit {
    /// 400 ms
    Momentan,
    /// 3 s
    #[default]
    Kurzzeit,
    /// alles seit dem Zurücksetzen, mit beiden Toren
    Integriert,
}

impl LimiterLautheitsZeit {
    pub const ALLE: [LimiterLautheitsZeit; 3] = [LimiterLautheitsZeit::Momentan, LimiterLautheitsZeit::Kurzzeit, LimiterLautheitsZeit::Integriert];
    pub const NAMEN: [&'static str; 3] = ["Momentan", "Kurzzeit", "Integriert"];
}

/// Wie die laufende Pegelanzeige des Limiters läuft (Vorbild: Slow Down, Fast, Slow, Infinite,
/// Off). Ansicht, kein Klang.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterAnzeigeart {
    /// Das Bild läuft langsam; das Signal schreibt sich nach rechts vor, am Rand springt das
    /// Bild zurück
    LangsamBisVoll,
    /// gleichmäßig schnell
    #[default]
    Schnell,
    /// gleichmäßig langsam (passt zur Kurzzeit-Lautheit)
    Langsam,
    /// alles seit dem Einschalten dieser Art; verdichtet sich bei jedem Füllen
    Alles,
    Aus,
}

impl LimiterAnzeigeart {
    pub const ALLE: [LimiterAnzeigeart; 5] = [LimiterAnzeigeart::LangsamBisVoll, LimiterAnzeigeart::Schnell, LimiterAnzeigeart::Langsam, LimiterAnzeigeart::Alles, LimiterAnzeigeart::Aus];
    pub const NAMEN: [&'static str; 5] = ["Langsam bis voll", "Schnell", "Langsam", "Alles", "Aus"];

    pub fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }
}

/// Maßstab von Verlauf und Metern des Limiters (Vorbild: 16 dB, 32 dB, 48 dB, K-12, K-14, K-20,
/// Loudness). Ansicht, kein Klang.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterMassstab {
    Db16,
    Db32,
    Db48,
    K12,
    K14,
    K20,
    /// mit dem Lautheitsfeld rechts
    #[default]
    Lautheit,
}

impl LimiterMassstab {
    pub const ALLE: [LimiterMassstab; 7] = [LimiterMassstab::Db16, LimiterMassstab::Db32, LimiterMassstab::Db48, LimiterMassstab::K12, LimiterMassstab::K14, LimiterMassstab::K20, LimiterMassstab::Lautheit];
    pub const NAMEN: [&'static str; 7] = ["16 dB", "32 dB", "48 dB", "K-12", "K-14", "K-20", "Lautheit"];
    /// Text im Knopf
    pub const KURZ: [&'static str; 7] = ["−16 dB", "−32 dB", "−48 dB", "K-12", "K-14", "K-20", "Lautheit"];

    pub fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    /// Bei den K-Maßstäben: so viele dB unter Vollaussteuerung liegt ihre 0.
    pub fn k_db(self) -> Option<f64> {
        match self {
            LimiterMassstab::K12 => Some(12.0),
            LimiterMassstab::K14 => Some(14.0),
            LimiterMassstab::K20 => Some(20.0),
            _ => None,
        }
    }
}

/// Ansicht des großen Fensters des Limiters: Anzeigeart der laufenden Pegelanzeige, Maßstab,
/// Messart des Ausgangsmeters. Kein Klang; wird mit dem Projekt gespeichert, hat keine
/// Parameter-ID und wechselt nicht mit dem Preset (wie [`MbAnsicht`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LimiterAnsicht {
    #[serde(skip_serializing_if = "ist_standard")]
    pub anzeigeart: LimiterAnzeigeart,
    #[serde(skip_serializing_if = "ist_standard")]
    pub massstab: LimiterMassstab,
    /// Das Ausgangsmeter misst wahre Spitzen (Knopf „TP“); begrenzt wird davon unabhängig
    /// ([`LimiterEinstellung::true_peak`]).
    #[serde(skip_serializing_if = "ist_wahr")]
    pub tp_messen: bool,
}

impl Default for LimiterAnsicht {
    fn default() -> Self {
        LimiterAnsicht { anzeigeart: LimiterAnzeigeart::default(), massstab: LimiterMassstab::default(), tp_messen: true }
    }
}

fn lim_ziel_eigen_std() -> f64 {
    -16.0
}
fn ist_lim_ziel_eigen_std(x: &f64) -> bool {
    *x == -16.0
}

/// Einstellungen der Lautheitsanzeige des Limiters. Reine Anzeige: ändert den Klang nicht und
/// hat keine Parameter-ID. Gemessen wird immer alles (siehe `osynth_geraete::limiter::LimiterAnzeige`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LimiterLautheit {
    #[serde(skip_serializing_if = "ist_standard")]
    pub ziel: LimiterLautheitsZiel,
    /// Zielwert in LUFS bei [`LimiterLautheitsZiel::Eigen`] (−60…0)
    #[serde(default = "lim_ziel_eigen_std", skip_serializing_if = "ist_lim_ziel_eigen_std")]
    pub ziel_eigen_lufs: f64,
    #[serde(skip_serializing_if = "ist_standard")]
    pub skala: LimiterLautheitsSkala,
    /// Werte bezogen auf das Ziel zeigen (LU, das Ziel ist 0) statt in LUFS
    #[serde(skip_serializing_if = "ist_falsch")]
    pub relativ: bool,
    #[serde(skip_serializing_if = "ist_standard")]
    pub zeit: LimiterLautheitsZeit,
    /// Bei „Integriert“: als Höchstwert den der Kurzzeit-Lautheit zeigen (sonst den momentanen)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub hoechstwert_kurzzeit: bool,
    /// Die Messung beginnt bei jedem Start der Wiedergabe neu (wie im Vorbild, abschaltbar).
    /// Die Anwendung setzt sie dann zurück; der Rechenkern selbst sieht den Transport nicht.
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub auto_reset: bool,
}

impl Default for LimiterLautheit {
    fn default() -> Self {
        LimiterLautheit { ziel: LimiterLautheitsZiel::default(), ziel_eigen_lufs: -16.0, skala: LimiterLautheitsSkala::default(), relativ: false, zeit: LimiterLautheitsZeit::default(), hoechstwert_kurzzeit: false, auto_reset: true }
    }
}

impl LimiterLautheit {
    /// Zielwert in LUFS
    pub fn ziel_lufs(&self) -> f64 {
        self.ziel.lufs().unwrap_or(self.ziel_eigen_lufs.clamp(-60.0, 0.0))
    }

    /// Bereich der Skala in LUFS (unten, oben)
    pub fn bereich_lufs(&self) -> (f64, f64) {
        let (u, o) = self.skala.bereich_lu();
        (self.ziel_lufs() + u, self.ziel_lufs() + o)
    }

    /// Gibt es zur Messung eine Toleranz der Norm? EBU R 128: ±1 LU um das Ziel (für
    /// Live-Programm; ±0,5 LU sonst).
    pub fn toleranz_lu(&self) -> f64 {
        1.0
    }
}

fn lim_deckel_std() -> f64 { -1.0 }
fn ist_lim_deckel_std(x: &f64) -> bool { *x == -1.0 }
fn lim_lookahead_std() -> f64 { 1.5 }
fn ist_lim_lookahead_std(x: &f64) -> bool { *x == 1.5 }
fn lim_attack_std() -> f64 { 250.0 }
fn ist_lim_attack_std(x: &f64) -> bool { *x == 250.0 }
fn lim_release_std() -> f64 { 200.0 }
fn ist_lim_release_std(x: &f64) -> bool { *x == 200.0 }

/// Einstellungen des Limiters (OSY-60).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LimiterEinstellung {
    /// Eingangsverstärkung in dB (0…+30 dB)
    #[serde(skip_serializing_if = "ist_null")]
    pub verstaerkung_db: f64,
    /// Ausgangsdeckel in dBTP (−30…0 dB, Standard −1,0 dBTP)
    #[serde(default = "lim_deckel_std", skip_serializing_if = "ist_lim_deckel_std")]
    pub deckel_db: f64,
    /// Charakter-Stil
    #[serde(skip_serializing_if = "ist_standard")]
    pub stil: LimiterStil,
    /// Vorausschau der Transientenstufe in ms (0…5 ms). Ändert die Latenz nicht.
    #[serde(default = "lim_lookahead_std", skip_serializing_if = "ist_lim_lookahead_std")]
    pub lookahead_ms: f64,
    /// Attack der Hüllstufe in ms (0…10 s): wie schnell sie nach einer Überschreitung einsetzt
    #[serde(default = "lim_attack_std", skip_serializing_if = "ist_lim_attack_std")]
    pub attack_ms: f64,
    /// Release der Hüllstufe in ms (0…10 s)
    #[serde(default = "lim_release_std", skip_serializing_if = "ist_lim_release_std")]
    pub release_ms: f64,
    /// Stereo-Kopplung der Transientenstufe (0 = getrennt, 1 = 100 % gekoppelt)
    #[serde(default = "breite_std", skip_serializing_if = "ist_eins")]
    pub kopplung_transienten: f64,
    /// Stereo-Kopplung der Hüllstufe (0 = getrennt, 1 = 100 % gekoppelt)
    #[serde(default = "breite_std", skip_serializing_if = "ist_eins")]
    pub kopplung_release: f64,
    /// Interne Überabtastung (Aus, 2× … 32×)
    #[serde(skip_serializing_if = "ist_standard")]
    pub ueberabtastung: LimiterUeberabtastung,
    /// True-Peak-Begrenzung: der Deckel gilt auch zwischen den Samples (Standard An)
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub true_peak: bool,
    /// DC-Filter (1,46 Hz Hochpass 1. Ordnung)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub dc_filter: bool,
    /// Wortbreite des Ausgangs (TPDF-Dither und Runden)
    #[serde(skip_serializing_if = "ist_standard")]
    pub dither: LimiterDither,
    /// 1:1 Abhören: nimmt die Verstärkung am Ausgang wieder weg, zum Vergleich bei gleicher Lautstärke
    #[serde(skip_serializing_if = "ist_falsch")]
    pub einheit_abhoeren: bool,
    /// Differenz abhören: nur das, was der Limiter wegnimmt
    #[serde(skip_serializing_if = "ist_falsch")]
    pub differenz_abhoeren: bool,
    /// Rauschformung des Dithers
    #[serde(skip_serializing_if = "ist_standard")]
    pub dither_form: LimiterDitherForm,
    /// Die externe Sidechain löst die Begrenzung aus (statt des eigenen Signals), z. B. für Stems
    #[serde(skip_serializing_if = "ist_falsch")]
    pub sidechain_ausloeser: bool,
    /// Lautheitsanzeige: Ziel, Skala, Zeitmaß (ohne Einfluss auf den Klang)
    #[serde(skip_serializing_if = "ist_standard")]
    pub lautheit: LimiterLautheit,
    /// Ansicht des großen Fensters (Anzeigeart, Maßstab, Messart des Ausgangsmeters); kein Klang
    #[serde(skip_serializing_if = "ist_standard")]
    pub ansicht: LimiterAnsicht,
}

impl Default for LimiterEinstellung {
    fn default() -> Self {
        LimiterEinstellung {
            verstaerkung_db: 0.0,
            deckel_db: -1.0,
            stil: LimiterStil::Klar,
            lookahead_ms: 1.5,
            attack_ms: 250.0,
            release_ms: 200.0,
            kopplung_transienten: 1.0,
            kopplung_release: 1.0,
            ueberabtastung: LimiterUeberabtastung::Aus,
            true_peak: true,
            dc_filter: false,
            dither: LimiterDither::Aus,
            einheit_abhoeren: false,
            differenz_abhoeren: false,
            dither_form: LimiterDitherForm::default(),
            sidechain_ausloeser: false,
            lautheit: LimiterLautheit::default(),
            ansicht: LimiterAnsicht::default(),
        }
    }
}

impl LimiterEinstellung {
    fn wert(&self, id: u32) -> Option<f64> {
        use limiter_param::*;
        Some(match id {
            VERSTAERKUNG => self.verstaerkung_db,
            // Die alten Parameter kennen nur ihren alten Bereich; der Wert selbst steht in den
            // neuen (`…_VOLL`), siehe `limiter_param`
            DECKEL => self.deckel_db.max(DECKEL_ALT_MIN_DB),
            STIL => (self.stil as u8 as f64).min((LimiterStil::NAMEN_ALT.len() - 1) as f64),
            LOOKAHEAD => self.lookahead_ms,
            ATTACK => self.attack_ms.clamp(ZEIT_ALT_MS.0, ZEIT_ALT_MS.1),
            RELEASE => self.release_ms.clamp(ZEIT_ALT_MS.0, ZEIT_ALT_MS.1),
            KOPPLUNG_TRANSIENTEN => self.kopplung_transienten,
            KOPPLUNG_RELEASE => self.kopplung_release,
            UEBERABTASTUNG => (self.ueberabtastung as u8 as f64).min((LimiterUeberabtastung::NAMEN_ALT.len() - 1) as f64),
            TRUE_PEAK => self.true_peak as u8 as f64,
            DC_FILTER => self.dc_filter as u8 as f64,
            // 18, 20 und 22 Bit kennt der alte Parameter nicht: Er zeigt dann die nächste alte Stufe
            DITHER => match self.dither {
                LimiterDither::Aus => 0.0,
                LimiterDither::Bit16 | LimiterDither::Bit18 => 1.0,
                LimiterDither::Bit24 | LimiterDither::Bit20 | LimiterDither::Bit22 => 2.0,
            },
            EINHEIT => self.einheit_abhoeren as u8 as f64,
            DIFFERENZ => self.differenz_abhoeren as u8 as f64,
            DITHER_FORM => self.dither_form as u8 as f64,
            SIDECHAIN => self.sidechain_ausloeser as u8 as f64,
            STIL_VOLL => self.stil as u8 as f64,
            UEBERABTASTUNG_VOLL => self.ueberabtastung as u8 as f64,
            DITHER_VOLL => self.dither as u8 as f64,
            DECKEL_VOLL => self.deckel_db,
            ATTACK_VOLL => self.attack_ms,
            RELEASE_VOLL => self.release_ms,
            _ => return None,
        })
    }

    fn setzen(&mut self, id: u32, w: f64) {
        use limiter_param::*;
        let i = w as usize;
        match id {
            VERSTAERKUNG => self.verstaerkung_db = w,
            DECKEL | DECKEL_VOLL => self.deckel_db = w,
            STIL | STIL_VOLL => self.stil = LimiterStil::aus_index(i),
            LOOKAHEAD => self.lookahead_ms = w,
            ATTACK | ATTACK_VOLL => self.attack_ms = w,
            RELEASE | RELEASE_VOLL => self.release_ms = w,
            KOPPLUNG_TRANSIENTEN => self.kopplung_transienten = w,
            KOPPLUNG_RELEASE => self.kopplung_release = w,
            UEBERABTASTUNG | UEBERABTASTUNG_VOLL => self.ueberabtastung = LimiterUeberabtastung::aus_index(i),
            TRUE_PEAK => self.true_peak = w >= 0.5,
            DC_FILTER => self.dc_filter = w >= 0.5,
            DITHER | DITHER_VOLL => self.dither = LimiterDither::aus_index(i),
            EINHEIT => self.einheit_abhoeren = w >= 0.5,
            DIFFERENZ => self.differenz_abhoeren = w >= 0.5,
            DITHER_FORM => self.dither_form = LimiterDitherForm::aus_index(i),
            SIDECHAIN => self.sidechain_ausloeser = w >= 0.5,
            _ => {}
        }
    }
}

/// Parameter-IDs des Limiters (OSY-60). IDs 0 bis 12 gab es schon vor dem Ausbau; sie behalten
/// Stufenzahl und Bereich von damals. Die vollen Listen und Bereiche tragen die IDs ab 16.
pub mod limiter_param {
    use super::*;

    pub const VERSTAERKUNG: u32 = 0;
    pub const DECKEL: u32 = 1;
    pub const STIL: u32 = 2;
    pub const LOOKAHEAD: u32 = 3;
    pub const ATTACK: u32 = 4;
    pub const RELEASE: u32 = 5;
    pub const KOPPLUNG_TRANSIENTEN: u32 = 6;
    pub const KOPPLUNG_RELEASE: u32 = 7;
    pub const UEBERABTASTUNG: u32 = 8;
    pub const TRUE_PEAK: u32 = 9;
    pub const DC_FILTER: u32 = 10;
    pub const DITHER: u32 = 11;
    pub const EINHEIT: u32 = 12;
    /// Differenz abhören (nur was der Limiter wegnimmt)
    pub const DIFFERENZ: u32 = 13;
    /// Rauschformung des Dithers
    pub const DITHER_FORM: u32 = 14;
    /// Die externe Sidechain löst aus
    pub const SIDECHAIN: u32 = 15;
    // --- Parameter mit den vollen Listen und Bereichen (OSY-60) ---------------------------------
    // Automation liegt normiert (0 … 1) im Projekt. Die alten Parameter 1, 2, 4, 5, 8 und 11
    // behalten deshalb Stufenzahl und Bereich von vor OSY-60: Eine Spur aus einem alten Projekt
    // trifft dieselben Stufen und Werte wie damals. Die Oberfläche und neue Automation benutzen
    // die folgenden; beide schreiben dasselbe Feld der Einstellung.
    /// Stil, alle acht ([`LimiterStil::ALLE`]); statt [`STIL`]
    pub const STIL_VOLL: u32 = 16;
    /// Überabtastung Aus bis 32×; statt [`UEBERABTASTUNG`]
    pub const UEBERABTASTUNG_VOLL: u32 = 17;
    /// Dither mit allen Wortbreiten ([`LimiterDither::ALLE`]); statt [`DITHER`]
    pub const DITHER_VOLL: u32 = 18;
    /// Deckel −30 … 0 dB; statt [`DECKEL`] (−12 … 0 dB)
    pub const DECKEL_VOLL: u32 = 19;
    /// Attack 0 … 10 s auf dem Reglerweg [`ATTACK_WEG`]; statt [`ATTACK`] (10 … 1000 ms, logarithmisch)
    pub const ATTACK_VOLL: u32 = 20;
    /// Release 0 … 10 s auf dem Reglerweg [`RELEASE_WEG`]; statt [`RELEASE`] (10 … 1000 ms, logarithmisch)
    pub const RELEASE_VOLL: u32 = 21;
    pub const ANZAHL: u32 = 22;

    /// Unteres Ende des alten Parameters [`DECKEL`] in dB
    pub const DECKEL_ALT_MIN_DB: f64 = -12.0;
    /// Bereich der alten Parameter [`ATTACK`] und [`RELEASE`] in ms
    pub const ZEIT_ALT_MS: (f64, f64) = (10.0, 1000.0);

    /// Die alten Parameter mit ihrem Nachfolger: `(alt, voll)`.
    pub const NACHFOLGER: [(u32, u32); 6] =
        [(DECKEL, DECKEL_VOLL), (STIL, STIL_VOLL), (ATTACK, ATTACK_VOLL), (RELEASE, RELEASE_VOLL), (UEBERABTASTUNG, UEBERABTASTUNG_VOLL), (DITHER, DITHER_VOLL)];

    /// Reglerweg von Attack: `10 s · n⁴` an den Stützstellen (0 ms, 1 ms, 16 ms, 81 ms, 256 ms,
    /// 625 ms, 1,3 s, 2,4 s, 4,1 s, 6,6 s, 10 s), dazwischen gerade.
    pub static ATTACK_WEG: [(f64, f64); 11] =
        [(0.0, 0.0), (0.1, 1.0), (0.2, 16.0), (0.3, 81.0), (0.4, 256.0), (0.5, 625.0), (0.6, 1296.0), (0.7, 2401.0), (0.8, 4096.0), (0.9, 6561.0), (1.0, 10000.0)];
    /// Reglerweg von Release: `(19 · n)³ ms` an den Stützstellen bis n = 0,9 (5 s), dann gerade
    /// bis 10 s.
    pub static RELEASE_WEG: [(f64, f64); 11] =
        [(0.0, 0.0), (0.1, 6.859), (0.2, 54.872), (0.3, 185.193), (0.4, 438.976), (0.5, 857.375), (0.6, 1481.544), (0.7, 2352.637), (0.8, 3511.808), (0.9, 5000.211), (1.0, 10000.0)];

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        let d = LimiterEinstellung::default();
        Some(match id {
            VERSTAERKUNG => ParamBereich::linear(0.0, 30.0, d.verstaerkung_db, Db),
            DECKEL => ParamBereich::linear(DECKEL_ALT_MIN_DB, 0.0, d.deckel_db, Db),
            STIL => ParamBereich::auswahl(&LimiterStil::NAMEN_ALT, 0),
            LOOKAHEAD => ParamBereich::linear(0.0, 5.0, d.lookahead_ms, Ms),
            ATTACK => ParamBereich::log(ZEIT_ALT_MS.0, ZEIT_ALT_MS.1, d.attack_ms, Ms),
            RELEASE => ParamBereich::log(ZEIT_ALT_MS.0, ZEIT_ALT_MS.1, d.release_ms, Ms),
            KOPPLUNG_TRANSIENTEN => ParamBereich::linear(0.0, 1.0, d.kopplung_transienten, Prozent),
            KOPPLUNG_RELEASE => ParamBereich::linear(0.0, 1.0, d.kopplung_release, Prozent),
            UEBERABTASTUNG => ParamBereich::auswahl(&LimiterUeberabtastung::NAMEN_ALT, 0),
            TRUE_PEAK => ParamBereich::schalter(d.true_peak),
            DC_FILTER => ParamBereich::schalter(d.dc_filter),
            DITHER => ParamBereich::auswahl(&LimiterDither::NAMEN_ALT, 0),
            EINHEIT => ParamBereich::schalter(d.einheit_abhoeren),
            DIFFERENZ => ParamBereich::schalter(d.differenz_abhoeren),
            DITHER_FORM => ParamBereich::auswahl(&LimiterDitherForm::NAMEN, LimiterDitherForm::Optimiert as usize),
            SIDECHAIN => ParamBereich::schalter(d.sidechain_ausloeser),
            STIL_VOLL => ParamBereich::auswahl(&LimiterStil::NAMEN, 0),
            UEBERABTASTUNG_VOLL => ParamBereich::auswahl(&LimiterUeberabtastung::NAMEN, 0),
            DITHER_VOLL => ParamBereich::auswahl(&LimiterDither::NAMEN, 0),
            DECKEL_VOLL => ParamBereich::linear(-30.0, 0.0, d.deckel_db, Db),
            ATTACK_VOLL => ParamBereich::stuetzen(&ATTACK_WEG, d.attack_ms, Ms),
            RELEASE_VOLL => ParamBereich::stuetzen(&RELEASE_WEG, d.release_ms, Ms),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            VERSTAERKUNG => "Verstärkung",
            DECKEL => "Deckel (alt, bis −12 dB)",
            STIL => "Stil (alt, fünf Stile)",
            LOOKAHEAD => "Lookahead",
            ATTACK => "Attack (alt, 10 ms bis 1 s)",
            RELEASE => "Release (alt, 10 ms bis 1 s)",
            KOPPLUNG_TRANSIENTEN => "Kopplung Transienten",
            KOPPLUNG_RELEASE => "Kopplung Release",
            UEBERABTASTUNG => "Überabtastung (alt, bis 8×)",
            TRUE_PEAK => "True Peak",
            DC_FILTER => "DC-Filter",
            DITHER => "Dithering (alt, 16 und 24 Bit)",
            EINHEIT => "1:1 Abhören",
            DIFFERENZ => "Differenz abhören",
            DITHER_FORM => "Rauschformung",
            SIDECHAIN => "Sidechain löst aus",
            STIL_VOLL => "Stil",
            UEBERABTASTUNG_VOLL => "Überabtastung",
            DITHER_VOLL => "Dithering",
            DECKEL_VOLL => "Deckel",
            ATTACK_VOLL => "Attack",
            RELEASE_VOLL => "Release",
            _ => return None,
        })
    }
}

// ---------------------------------------------------------------------------
// Multiband-Dynamik (OSY-61): bis zu sechs frei gesetzte Bänder
// ---------------------------------------------------------------------------

/// Anzeigename der Multiband-Dynamik. **Die eine Stelle für den Namen** (Frage an Steven).
pub const MB_NAME: &str = "Multiband";

/// Höchstzahl der Bänder (Plätze 0…5). Fest, weil jede Parameter-ID einen Platz nennt.
pub const MB_BAENDER: usize = 6;

/// Wie die Bänder getrennt werden.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MbModus {
    /// ohne Aufteilung: Jedes Band ist ein minimalphasiges Filter, dessen Gain dem Pegel folgt.
    /// Ohne Pegeländerung ist das Gerät in Betrag und Phase neutral; Latenz nur der Lookahead.
    #[default]
    Dynamisch,
    /// linearphasige Bandfilter (FIR): keine Phasenänderung, dafür zusätzliche Latenz
    Linear,
    /// klassische Frequenzweiche: Die Summe der Bänder ist ein Allpass
    Minimal,
}

impl MbModus {
    pub const ALLE: [MbModus; 3] = [MbModus::Dynamisch, MbModus::Linear, MbModus::Minimal];
    pub const NAMEN: [&'static str; 3] = ["Dynamisch", "Linear", "Minimal"];

    pub fn name(self) -> &'static str {
        MbModus::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> MbModus {
        MbModus::ALLE[i.min(2)]
    }
}

/// Überabtastung der Multiband-Dynamik (linearphasig).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MbUeberabtastung {
    #[default]
    Aus,
    X2,
    X4,
}

impl MbUeberabtastung {
    pub const ALLE: [MbUeberabtastung; 3] = [MbUeberabtastung::Aus, MbUeberabtastung::X2, MbUeberabtastung::X4];
    pub const NAMEN: [&'static str; 3] = ["Aus", "2×", "4×"];

    pub fn faktor(self) -> usize {
        1 << (self as usize)
    }

    pub fn aus_index(i: usize) -> MbUeberabtastung {
        MbUeberabtastung::ALLE[i.min(2)]
    }
}

/// Kompression oder Expansion. Zusammen mit dem Vorzeichen des Bereichs ergeben sich vier
/// Arbeitsweisen: Kompression mit negativem Bereich senkt ab, was über der Schwelle liegt
/// (abwärts); mit positivem hebt sie an, was darunter liegt (aufwärts). Expansion mit negativem
/// Bereich senkt ab, was unter der Schwelle liegt (abwärts, Gate); mit positivem hebt sie an,
/// was darüber liegt (aufwärts).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MbArt {
    #[default]
    Kompression,
    Expansion,
}

impl MbArt {
    pub const NAMEN: [&'static str; 2] = ["Kompression", "Expansion"];
}

/// Welchen Teil des Stereosignals ein Band bearbeitet, wenn die Kopplung über 100 % steht.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MbKanal {
    #[default]
    Mitte,
    Seite,
}

impl MbKanal {
    pub const NAMEN: [&'static str; 2] = ["Mitte", "Seite"];
}

/// Ein Band der Multiband-Dynamik. Wertebereiche: [`multiband_param::bereich`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MbBand {
    /// Platz 0…5, eindeutig im Gerät; bestimmt die Parameter-IDs des Bands
    pub platz: u8,
    /// Band arbeitet (aus = neutral, bleibt aber angelegt)
    #[serde(skip_serializing_if = "ist_wahr")]
    pub an: bool,
    /// untere Bandgrenze in Hz; an der unteren Bereichsgrenze (30 Hz) reicht das Band bis 0 Hz
    pub von_hz: f64,
    /// obere Bandgrenze in Hz; an der oberen Bereichsgrenze (30 kHz) reicht es bis ganz oben
    pub bis_hz: f64,
    /// Flankensteilheit der unteren Grenze in dB je Oktave (6 … 48, stufenlos; der Modus
    /// „Minimal“ rechnet wie das Vorbild in Stufen von 12 dB/Okt)
    pub flanke_unten: f64,
    /// Flankensteilheit der oberen Grenze in dB je Oktave
    pub flanke_oben: f64,
    #[serde(skip_serializing_if = "ist_standard")]
    pub art: MbArt,
    /// dBFS
    pub schwelle_db: f64,
    /// größte Pegeländerung in dB; das Vorzeichen wählt abwärts (−) oder aufwärts (+), 0 = aus
    pub bereich_db: f64,
    /// 1 … 100 (:1)
    pub ratio: f64,
    /// Kniebreite in dB
    pub knie_db: f64,
    /// 0 … 1 (Anzeige in Prozent): die Zeiten hängen vom Programm ab
    pub attack: f64,
    /// 0 … 1
    pub release: f64,
    /// ms, wirkt nur mit [`MbEinstellung::lookahead_an`]
    pub lookahead_ms: f64,
    /// Pegel des Bands in dB
    pub pegel_db: f64,
    /// Balance des Bandpegels zwischen Mitte und Seite: −1 = nur Mitte … 0 … +1 = nur Seite
    #[serde(skip_serializing_if = "ist_null")]
    pub balance: f64,
    /// Stereo-Kopplung: 0 = Kanäle getrennt … 1 = voll gekoppelt … 2 = nur Mitte bzw. Seite
    /// ([`MbBand::kanal`]) wird bearbeitet
    #[serde(skip_serializing_if = "ist_eins")]
    pub kopplung: f64,
    #[serde(skip_serializing_if = "ist_standard")]
    pub kanal: MbKanal,
    /// worauf das Band hört
    #[serde(skip_serializing_if = "ist_standard")]
    pub quelle: DynQuelle,
    /// eigener Frequenzbereich für die Erkennung (sonst der des Bands)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub sc_frei: bool,
    pub sc_von_hz: f64,
    pub sc_bis_hz: f64,
    #[serde(skip_serializing_if = "ist_falsch")]
    pub solo: bool,
    #[serde(skip_serializing_if = "ist_falsch")]
    pub stumm: bool,
    /// Abhören: Am Ausgang liegt das Signal, auf das das Band hört
    #[serde(skip_serializing_if = "ist_falsch")]
    pub abhoeren: bool,
}

impl Default for MbBand {
    fn default() -> Self {
        MbBand::neu(0, 200.0, 2000.0)
    }
}

impl MbBand {
    /// Neues Band mit Werkseinstellungen (Bereich 0 dB: neutral) auf `platz`.
    pub fn neu(platz: u8, von_hz: f64, bis_hz: f64) -> MbBand {
        MbBand {
            platz,
            an: true,
            von_hz,
            bis_hz,
            flanke_unten: 24.0,
            flanke_oben: 24.0,
            art: MbArt::Kompression,
            schwelle_db: -18.0,
            bereich_db: 0.0,
            ratio: 4.0,
            knie_db: 24.0,
            attack: 0.2,
            release: 0.2,
            lookahead_ms: 1.0,
            pegel_db: 0.0,
            balance: 0.0,
            kopplung: 1.0,
            kanal: MbKanal::Mitte,
            quelle: DynQuelle::Eigen,
            sc_frei: false,
            sc_von_hz: multiband_param::FREQ_MIN,
            sc_bis_hz: multiband_param::FREQ_MAX,
            solo: false,
            stumm: false,
            abhoeren: false,
        }
    }
}

/// Anzeigebereiche der gelben Skala im Fenster der Multiband-Dynamik in dB
pub const MB_ANZEIGEBEREICHE: [f64; 4] = [3.0, 6.0, 12.0, 30.0];

/// Ansicht des großen Fensters der Multiband-Dynamik (Ansicht, kein Klang; wird mit dem Projekt
/// gespeichert, hat keine Parameter-ID und wechselt nicht mit dem Preset).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MbAnsicht {
    /// Anzeigebereich der gelben Skala in dB (±3, ±6, ±12, ±30)
    pub bereich_db: f64,
    /// der Anzeigebereich wächst nicht von selbst, wenn eine Kurve hinausreicht
    #[serde(skip_serializing_if = "ist_falsch")]
    pub bereich_fest: bool,
    /// Expertenteil des Band-Bedienfelds offen (für alle Bänder gemeinsam)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub experte: bool,
    /// gezoomter Ausschnitt der Frequenzachse in Hz (von, bis); `None` = ganz
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zoom: Option<(f64, f64)>,
}

impl Default for MbAnsicht {
    fn default() -> Self {
        MbAnsicht { bereich_db: 12.0, bereich_fest: false, experte: false, zoom: None }
    }
}

impl MbAnsicht {
    /// Dieselbe Ansicht mit gültigen Werten: Anzeigebereich eine der vier Stufen, Zoom endlich,
    /// aufsteigend und mindestens eine Oktave breit (sonst ganz). Für Werte aus einer Datei.
    pub fn gueltig(self) -> MbAnsicht {
        let bereich_db = MB_ANZEIGEBEREICHE.iter().copied().find(|b| self.bereich_db.is_finite() && *b >= self.bereich_db - 1.0e-9).unwrap_or(if self.bereich_db.is_finite() { 30.0 } else { 12.0 });
        let zoom = self.zoom.filter(|(a, b)| a.is_finite() && b.is_finite() && *a > 0.0 && *b >= *a * 2.0);
        MbAnsicht { bereich_db, zoom, ..self }
    }
}

/// Einstellungen der Multiband-Dynamik.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MbEinstellung {
    /// Angelegte Bänder, nach `platz` aufsteigend, jeder Platz höchstens einmal
    pub baender: Vec<MbBand>,
    #[serde(skip_serializing_if = "ist_standard")]
    pub modus: MbModus,
    #[serde(skip_serializing_if = "ist_standard")]
    pub ueberabtastung: MbUeberabtastung,
    /// Lookahead für alle Bänder (20 ms Latenz); aus = keine Latenz, die Werte der Bänder ruhen
    #[serde(skip_serializing_if = "ist_wahr")]
    pub lookahead_an: bool,
    /// skaliert die Pegeländerung aller Bänder (0 … 2, 1 = wie eingestellt)
    #[serde(skip_serializing_if = "ist_eins")]
    pub mix: f64,
    /// Pegel vor der Bearbeitung, dB
    #[serde(skip_serializing_if = "ist_null")]
    pub eingang_db: f64,
    /// Pegel am Ausgang, dB
    #[serde(skip_serializing_if = "ist_null")]
    pub ausgang_db: f64,
    /// was der Analyzer zeigt (Ansicht, kein Klang)
    #[serde(skip_serializing_if = "ist_standard")]
    pub analyzer: EqAnalyzer,
    /// Ansicht des großen Fensters (Anzeigebereich, Expertenteil, Zoom); kein Klang
    #[serde(skip_serializing_if = "ist_standard")]
    pub ansicht: MbAnsicht,
}

impl Default for MbEinstellung {
    fn default() -> Self {
        MbEinstellung {
            baender: Vec::new(),
            modus: MbModus::Dynamisch,
            ueberabtastung: MbUeberabtastung::Aus,
            lookahead_an: true,
            mix: 1.0,
            eingang_db: 0.0,
            ausgang_db: 0.0,
            analyzer: EqAnalyzer::default(),
            ansicht: MbAnsicht::default(),
        }
    }
}

impl MbEinstellung {
    pub fn band(&self, platz: u8) -> Option<&MbBand> {
        self.baender.iter().find(|b| b.platz == platz)
    }

    pub fn band_mut(&mut self, platz: u8) -> Option<&mut MbBand> {
        self.baender.iter_mut().find(|b| b.platz == platz)
    }

    /// Kleinster freier Platz, `None` wenn alle sechs belegt sind.
    pub fn freier_platz(&self) -> Option<u8> {
        (0..MB_BAENDER as u8).find(|p| self.band(*p).is_none())
    }

    /// Band auf dem kleinsten freien Platz anlegen. Liefert den Platz.
    pub fn band_anlegen(&mut self, von_hz: f64, bis_hz: f64) -> Option<u8> {
        let platz = self.freier_platz()?;
        self.baender.push(MbBand::neu(platz, von_hz, bis_hz));
        self.baender.sort_by_key(|b| b.platz);
        Some(platz)
    }

    pub fn band_entfernen(&mut self, platz: u8) -> Option<MbBand> {
        let i = self.baender.iter().position(|b| b.platz == platz)?;
        Some(self.baender.remove(i))
    }

    fn band_oder_anlegen(&mut self, platz: u8) -> &mut MbBand {
        if self.band(platz).is_none() {
            self.baender.push(MbBand::neu(platz, 200.0, 2000.0));
            self.baender.sort_by_key(|b| b.platz);
        }
        self.band_mut(platz).expect("gerade angelegt")
    }

    fn wert(&self, id: u32) -> Option<f64> {
        use multiband_param::*;
        if let Some((platz, k)) = zerlegen(id) {
            bereich(id)?;
            let standard = MbBand::neu(platz, 200.0, 2000.0);
            let b = self.band(platz);
            if k == BENUTZT {
                return Some(if b.is_some() { 1.0 } else { 0.0 });
            }
            let b = b.unwrap_or(&standard);
            return Some(match k {
                AN => b.an as u8 as f64,
                VON => b.von_hz,
                BIS => b.bis_hz,
                FLANKE_UNTEN => b.flanke_unten,
                FLANKE_OBEN => b.flanke_oben,
                ART => b.art as u8 as f64,
                SCHWELLE => b.schwelle_db,
                BEREICH => b.bereich_db,
                RATIO => b.ratio,
                KNIE => b.knie_db,
                ATTACK => b.attack,
                RELEASE => b.release,
                LOOKAHEAD => b.lookahead_ms,
                PEGEL => b.pegel_db,
                BALANCE => b.balance,
                KOPPLUNG => b.kopplung,
                KANAL => b.kanal as u8 as f64,
                QUELLE => b.quelle as u8 as f64,
                SC_FREI => b.sc_frei as u8 as f64,
                SC_VON => b.sc_von_hz,
                SC_BIS => b.sc_bis_hz,
                SOLO => b.solo as u8 as f64,
                STUMM => b.stumm as u8 as f64,
                ABHOEREN => b.abhoeren as u8 as f64,
                _ => return None,
            });
        }
        Some(match id {
            MODUS => self.modus as u8 as f64,
            UEBERABTASTUNG => self.ueberabtastung as u8 as f64,
            LOOKAHEAD_AN => self.lookahead_an as u8 as f64,
            MIX => self.mix,
            EINGANG => self.eingang_db,
            AUSGANG => self.ausgang_db,
            _ => return None,
        })
    }

    /// `w` ist schon begrenzt und gerundet.
    fn setzen(&mut self, id: u32, w: f64) {
        use multiband_param::*;
        let an = w >= 0.5;
        if let Some((platz, k)) = zerlegen(id) {
            if k == BENUTZT {
                if an {
                    self.band_oder_anlegen(platz);
                } else {
                    self.band_entfernen(platz);
                }
                return;
            }
            let b = self.band_oder_anlegen(platz);
            match k {
                AN => b.an = an,
                VON => b.von_hz = w,
                BIS => b.bis_hz = w,
                FLANKE_UNTEN => b.flanke_unten = w,
                FLANKE_OBEN => b.flanke_oben = w,
                ART => b.art = if an { MbArt::Expansion } else { MbArt::Kompression },
                SCHWELLE => b.schwelle_db = w,
                BEREICH => b.bereich_db = w,
                RATIO => b.ratio = w,
                KNIE => b.knie_db = w,
                ATTACK => b.attack = w,
                RELEASE => b.release = w,
                LOOKAHEAD => b.lookahead_ms = w,
                PEGEL => b.pegel_db = w,
                BALANCE => b.balance = w,
                KOPPLUNG => b.kopplung = w,
                KANAL => b.kanal = if an { MbKanal::Seite } else { MbKanal::Mitte },
                QUELLE => b.quelle = if an { DynQuelle::Sidechain } else { DynQuelle::Eigen },
                SC_FREI => b.sc_frei = an,
                SC_VON => b.sc_von_hz = w,
                SC_BIS => b.sc_bis_hz = w,
                SOLO => b.solo = an,
                STUMM => b.stumm = an,
                ABHOEREN => b.abhoeren = an,
                _ => {}
            }
            return;
        }
        match id {
            MODUS => self.modus = MbModus::aus_index(w as usize),
            UEBERABTASTUNG => self.ueberabtastung = MbUeberabtastung::aus_index(w as usize),
            LOOKAHEAD_AN => self.lookahead_an = an,
            MIX => self.mix = w,
            EINGANG => self.eingang_db = w,
            AUSGANG => self.ausgang_db = w,
            _ => {}
        }
    }
}

/// Parameter-IDs der Multiband-Dynamik. Global: `0..16`. Band auf Platz `p`:
/// `16 + p·32 + k` mit den Konstanten `k` unten ([`multiband_param::band`]).
pub mod multiband_param {
    use super::*;

    /// Auswahl [`MbModus`]. Ändert die Latenz: Die Engine baut neu, ein laufendes Gerät übernimmt
    /// den Wert nicht (auch nicht aus der Automation).
    pub const MODUS: u32 = 0;
    /// Auswahl [`MbUeberabtastung`]; ändert die Latenz wie [`MODUS`]
    pub const UEBERABTASTUNG: u32 = 1;
    /// Schalter; ändert die Latenz wie [`MODUS`]
    pub const LOOKAHEAD_AN: u32 = 2;
    pub const MIX: u32 = 3;
    pub const EINGANG: u32 = 4;
    pub const AUSGANG: u32 = 5;
    /// erste Band-ID
    pub const BAND_BASIS: u32 = 16;
    /// IDs je Band (nicht alle belegt)
    pub const JE_BAND: u32 = 32;
    pub const ANZAHL: u32 = BAND_BASIS + JE_BAND * MB_BAENDER as u32;

    /// 1 = Band angelegt
    pub const BENUTZT: u32 = 0;
    pub const AN: u32 = 1;
    pub const VON: u32 = 2;
    pub const BIS: u32 = 3;
    pub const FLANKE_UNTEN: u32 = 4;
    pub const FLANKE_OBEN: u32 = 5;
    pub const ART: u32 = 6;
    pub const SCHWELLE: u32 = 7;
    pub const BEREICH: u32 = 8;
    pub const RATIO: u32 = 9;
    pub const KNIE: u32 = 10;
    pub const ATTACK: u32 = 11;
    pub const RELEASE: u32 = 12;
    pub const LOOKAHEAD: u32 = 13;
    pub const PEGEL: u32 = 14;
    pub const BALANCE: u32 = 15;
    pub const KOPPLUNG: u32 = 16;
    pub const KANAL: u32 = 17;
    pub const QUELLE: u32 = 18;
    pub const SC_FREI: u32 = 19;
    pub const SC_VON: u32 = 20;
    pub const SC_BIS: u32 = 21;
    pub const SOLO: u32 = 22;
    pub const STUMM: u32 = 23;
    pub const ABHOEREN: u32 = 24;
    /// belegte IDs je Band
    pub const BELEGT: u32 = 25;

    pub const FREQ_MIN: f64 = 30.0;
    pub const FREQ_MAX: f64 = 30_000.0;
    pub const FLANKE_MIN: f64 = 6.0;
    pub const FLANKE_MAX: f64 = 48.0;
    pub const BEREICH_MAX: f64 = 30.0;
    pub const KNIE_MAX: f64 = 48.0;
    pub const LOOKAHEAD_MAX_MS: f64 = 20.0;

    /// Reglerweg der Schwelle: unten grob (−90 … −45 dB im ersten Viertel), darüber 6 dB je Zehntel
    pub const SCHWELLE_WEG: [(f64, f64); 3] = [(0.0, -90.0), (0.25, -45.0), (1.0, 0.0)];
    /// Reglerweg der Ratio: 1 · 1,1 · 1,38 · 2 · 2,75 · 4 · 7 · 10 · 100
    pub const RATIO_WEG: [(f64, f64); 9] =
        [(0.0, 1.0), (0.1, 1.1), (0.25, 1.38), (0.4, 2.0), (0.5, 2.75), (0.6, 4.0), (0.75, 7.0), (0.9, 10.0), (1.0, 100.0)];

    /// Parameter-ID des Parameters `k` von Band `platz`.
    pub const fn band(platz: u8, k: u32) -> u32 {
        BAND_BASIS + platz as u32 * JE_BAND + k
    }

    /// ID → (Platz, Parameter im Band); `None` für globale IDs und außerhalb.
    pub fn zerlegen(id: u32) -> Option<(u8, u32)> {
        if (BAND_BASIS..ANZAHL).contains(&id) {
            let r = id - BAND_BASIS;
            Some(((r / JE_BAND) as u8, r % JE_BAND))
        } else {
            None
        }
    }

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        if let Some((_, k)) = zerlegen(id) {
            return Some(match k {
                BENUTZT => ParamBereich::schalter(false),
                AN => ParamBereich::schalter(true),
                VON => ParamBereich::log(FREQ_MIN, FREQ_MAX, 200.0, Hz),
                BIS => ParamBereich::log(FREQ_MIN, FREQ_MAX, 2000.0, Hz),
                FLANKE_UNTEN | FLANKE_OBEN => ParamBereich::linear(FLANKE_MIN, FLANKE_MAX, 24.0, DbProOktave),
                ART => ParamBereich::auswahl(&MbArt::NAMEN, 0),
                SCHWELLE => ParamBereich::stuetzen(&SCHWELLE_WEG, -18.0, Db),
                BEREICH => ParamBereich::linear(-BEREICH_MAX, BEREICH_MAX, 0.0, Db),
                RATIO => ParamBereich::stuetzen(&RATIO_WEG, 4.0, Verhaeltnis),
                KNIE => ParamBereich::linear(0.0, KNIE_MAX, 24.0, Db),
                ATTACK | RELEASE => ParamBereich::linear(0.0, 1.0, 0.2, Prozent),
                LOOKAHEAD => ParamBereich::linear(0.0, LOOKAHEAD_MAX_MS, 1.0, Ms),
                PEGEL => ParamBereich::linear(-30.0, 30.0, 0.0, Db),
                BALANCE => ParamBereich::linear(-1.0, 1.0, 0.0, Prozent),
                KOPPLUNG => ParamBereich::linear(0.0, 2.0, 1.0, Prozent),
                KANAL => ParamBereich::auswahl(&MbKanal::NAMEN, 0),
                QUELLE => ParamBereich::auswahl(&DynQuelle::NAMEN, 0),
                SC_FREI => ParamBereich::schalter(false),
                SC_VON => ParamBereich::log(FREQ_MIN, FREQ_MAX, FREQ_MIN, Hz),
                SC_BIS => ParamBereich::log(FREQ_MIN, FREQ_MAX, FREQ_MAX, Hz),
                SOLO | STUMM | ABHOEREN => ParamBereich::schalter(false),
                _ => return None,
            });
        }
        Some(match id {
            MODUS => ParamBereich::auswahl(&MbModus::NAMEN, 0),
            UEBERABTASTUNG => ParamBereich::auswahl(&MbUeberabtastung::NAMEN, 0),
            LOOKAHEAD_AN => ParamBereich::schalter(true),
            MIX => ParamBereich::linear(0.0, 2.0, 1.0, Prozent),
            EINGANG | AUSGANG => ParamBereich::linear(-36.0, 36.0, 0.0, Db),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<String> {
        if let Some((platz, k)) = zerlegen(id) {
            let n = match k {
                BENUTZT => "angelegt",
                AN => "an",
                VON => "von",
                BIS => "bis",
                FLANKE_UNTEN => "Flanke unten",
                FLANKE_OBEN => "Flanke oben",
                ART => "Art",
                SCHWELLE => "Schwelle",
                BEREICH => "Bereich",
                RATIO => "Ratio",
                KNIE => "Knie",
                ATTACK => "Attack",
                RELEASE => "Release",
                LOOKAHEAD => "Lookahead",
                PEGEL => "Pegel",
                BALANCE => "Balance Mitte/Seite",
                KOPPLUNG => "Kopplung",
                KANAL => "Kanal",
                QUELLE => "Quelle",
                SC_FREI => "Erkennung frei",
                SC_VON => "Erkennung von",
                SC_BIS => "Erkennung bis",
                SOLO => "Solo",
                STUMM => "Stumm",
                ABHOEREN => "Abhören",
                _ => return None,
            };
            return Some(format!("Band {} {n}", platz + 1));
        }
        Some(
            match id {
                MODUS => "Modus",
                UEBERABTASTUNG => "Überabtastung",
                LOOKAHEAD_AN => "Lookahead",
                MIX => "Mix",
                EINGANG => "Eingang",
                AUSGANG => "Ausgang",
                _ => return None,
            }
            .to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bereiche_hin_und_zurueck() {
        for art in EigenArt::ALLE {
            for id in 0..art.param_anzahl() {
                let Some(b) = param_bereich(art, id) else { continue };
                assert!(param_name(art, id).is_some(), "{art:?} {id} ohne Namen");
                assert!(b.min <= b.standard && b.standard <= b.max, "{art:?} {id}: Standard außerhalb");
                for i in 0..=20 {
                    let n = i as f64 / 20.0;
                    let w = b.wert(n);
                    assert!(w >= b.min && w <= b.max);
                    if b.stufen() == 0 {
                        assert!((b.normiert(w) - n).abs() < 1e-9, "{art:?} {id}: {n} → {w} → {}", b.normiert(w));
                    }
                }
                assert_eq!(b.wert(0.0), b.min);
                assert_eq!(b.wert(1.0), b.max);
                assert_eq!(b.begrenzen(f64::NAN), b.standard);
                assert!(!b.text(b.standard).is_empty());
            }
        }
    }

    #[test]
    fn werte_lesen_und_setzen() {
        for art in EigenArt::ALLE {
            let mut g = art.standard();
            for id in 0..art.param_anzahl() {
                let Some(b) = param_bereich(art, id) else {
                    assert_eq!(g.wert(id), None);
                    assert!(!g.setzen(id, 1.0));
                    continue;
                };
                for n in [0.0, 0.3, 1.0] {
                    assert!(g.setzen_normiert(id, n));
                    let w = g.wert(id).unwrap();
                    assert!((w - b.wert(n)).abs() < 1e-9, "{art:?} {id}: gesetzt {} gelesen {w}", b.wert(n));
                }
            }
        }
    }

    #[test]
    fn eq_baender_und_plaetze() {
        let mut e = EqEinstellung::default();
        assert_eq!(e.band_anlegen(100.0), Some(0));
        assert_eq!(e.band_anlegen(1000.0), Some(1));
        assert_eq!(e.band_anlegen(5000.0), Some(2));
        e.band_entfernen(1);
        // Band 3 bleibt auf Platz 2, das nächste neue nimmt den freien Platz 1
        assert_eq!(e.baender.iter().map(|b| b.platz).collect::<Vec<_>>(), vec![0, 2]);
        assert_eq!(e.band_anlegen(300.0), Some(1));
        assert_eq!(e.baender.iter().map(|b| b.platz).collect::<Vec<_>>(), vec![0, 1, 2]);
        let mut g = EigenGeraet::KanalEq(e);
        // Parameter eines Bands setzen legt es an, BENUTZT = 0 löscht es
        assert!(g.setzen(eq_param::band(7, eq_param::GAIN), 6.0));
        assert_eq!(g.wert(eq_param::band(7, eq_param::BENUTZT)), Some(1.0));
        assert_eq!(g.wert(eq_param::band(7, eq_param::GAIN)), Some(6.0));
        assert!(g.setzen(eq_param::band(7, eq_param::BENUTZT), 0.0));
        assert_eq!(g.wert(eq_param::band(7, eq_param::BENUTZT)), Some(0.0));
        let EigenGeraet::KanalEq(e) = &g else { unreachable!() };
        assert!(e.band(7).is_none());
        // Parameterliste: nur globale und angelegte Bänder
        let liste = g.parameter();
        // global 9, je Band 14 im ersten Block und Form und Steilwand im zweiten (ohne Rechenstand)
        // je Band 14 im ersten Block, 2 von Q1 und 8 von Q2 im zweiten
        assert_eq!(liste.len(), 9 + 3 * (eq_param::BELEGT as usize + 2 + 9));
        assert_eq!(liste.last().unwrap().name, "Band 3 Spektral Neigung");
        assert!(!liste.iter().any(|p| p.name.contains("Rechenstand")));
        assert_eq!((liste[2].name.as_str(), liste[9].name.as_str()), ("Phasenmodus", "Band 1 angelegt"));
        // voll: kein Platz mehr
        let mut voll = EqEinstellung::default();
        for _ in 0..EQ_BAENDER {
            assert!(voll.band_anlegen(1000.0).is_some());
        }
        assert_eq!(voll.band_anlegen(1000.0), None);
    }

    #[test]
    fn multiband_baender_parameter_und_json() {
        use multiband_param as mp;
        let mut g = EigenArt::Multiband.standard();
        assert_eq!(EigenArt::aus_kennung("osynth.multiband"), Some(EigenArt::Multiband));
        // Werkseinstellung: kein Band, schlankes JSON
        assert_eq!(serde_json::to_string(&g).unwrap(), r#"{"art":"multiband","baender":[]}"#);
        assert_eq!(g.parameter().len(), 6);
        // ein Band-Parameter legt das Band an (neutral: Bereich 0 dB)
        assert!(g.setzen(mp::band(2, mp::BEREICH), -12.0));
        assert_eq!(g.wert(mp::band(2, mp::BENUTZT)), Some(1.0));
        assert_eq!(g.wert(mp::band(2, mp::SCHWELLE)), Some(-18.0));
        assert_eq!(g.wert(mp::band(0, mp::BENUTZT)), Some(0.0));
        assert_eq!(g.parameter().len(), 6 + mp::BELEGT as usize);
        assert_eq!(param_name(EigenArt::Multiband, mp::band(2, mp::FLANKE_OBEN)).as_deref(), Some("Band 3 Flanke oben"));
        // Reglerwege wie am Vorbild gemessen: Ratio 0,6 = 4:1, Schwelle 0,7 = −18 dB
        let r = mp::bereich(mp::band(0, mp::RATIO)).unwrap();
        assert!((r.wert(0.6) - 4.0).abs() < 1e-12 && (r.wert(1.0) - 100.0).abs() < 1e-12);
        assert!((mp::bereich(mp::band(0, mp::SCHWELLE)).unwrap().wert(0.7) + 18.0).abs() < 1e-9);
        assert_eq!(mp::bereich(mp::band(0, mp::FLANKE_UNTEN)).unwrap().text(24.0), "24 dB/Okt");
        // Rundlauf, fehlende Felder = Werkseinstellung, altes JSON ohne das Gerät bleibt lesbar
        g.setzen(mp::MODUS, 1.0);
        g.setzen(mp::band(2, mp::STUMM), 1.0);
        let j = serde_json::to_string(&g).unwrap();
        assert_eq!(serde_json::from_str::<EigenGeraet>(&j).unwrap(), g);
        let k: EigenGeraet = serde_json::from_str(r#"{"art":"multiband","baender":[{"platz":1,"bereich_db":-6.0}]}"#).unwrap();
        let EigenGeraet::Multiband(m) = &k else { unreachable!() };
        assert_eq!(m.baender[0], MbBand { platz: 1, bereich_db: -6.0, ..MbBand::neu(1, 200.0, 2000.0) });
        assert!(m.lookahead_an && m.modus == MbModus::Dynamisch);
        // stufenlose Flanken: eine Nachkommastelle, wo nötig
        assert_eq!(mp::bereich(mp::band(0, mp::FLANKE_UNTEN)).unwrap().text(19.5), "19,5 dB/Okt");
        // Ansicht des Fensters: steht im Projekt, fehlt in alten Projekten (Vorgabe), hat keine Parameter-ID
        assert_eq!(m.ansicht, MbAnsicht::default());
        assert!(!j.contains("ansicht"), "die Vorgabe wird nicht geschrieben: {j}");
        let mut mit = m.clone();
        mit.ansicht = MbAnsicht { bereich_db: 30.0, bereich_fest: true, experte: true, zoom: Some((200.0, 2000.0)) };
        let j = serde_json::to_string(&EigenGeraet::Multiband(mit.clone())).unwrap();
        assert_eq!(serde_json::from_str::<EigenGeraet>(&j).unwrap(), EigenGeraet::Multiband(mit.clone()));
        let nur: EigenGeraet = serde_json::from_str(r#"{"art":"multiband","ansicht":{"experte":true}}"#).unwrap();
        let EigenGeraet::Multiband(n) = &nur else { unreachable!() };
        assert_eq!(n.ansicht, MbAnsicht { experte: true, ..MbAnsicht::default() });
        for id in 0..mp::ANZAHL {
            assert_eq!(EigenGeraet::Multiband(mit.clone()).wert(id), EigenGeraet::Multiband(MbEinstellung { ansicht: MbAnsicht::default(), ..mit.clone() }).wert(id), "die Ansicht darf keinen Parameter ändern");
        }
        // unbrauchbare Werte aus einer Datei: nächste Stufe, kein Zoom
        let krumm = MbAnsicht { bereich_db: 7.0, zoom: Some((500.0, 600.0)), ..MbAnsicht::default() }.gueltig();
        assert_eq!((krumm.bereich_db, krumm.zoom), (12.0, None));
        assert_eq!(MbAnsicht { bereich_db: f64::NAN, zoom: Some((f64::NAN, 9.0)), ..MbAnsicht::default() }.gueltig(), MbAnsicht::default());
        assert_eq!(MbAnsicht { bereich_db: 30.0, zoom: Some((100.0, 1000.0)), ..MbAnsicht::default() }.gueltig().zoom, Some((100.0, 1000.0)));
        // BENUTZT = 0 löscht, voll = kein Platz
        assert!(g.setzen(mp::band(2, mp::BENUTZT), 0.0));
        let EigenGeraet::Multiband(m) = &mut g else { unreachable!() };
        assert!(m.baender.is_empty());
        for _ in 0..MB_BAENDER {
            assert!(m.band_anlegen(100.0, 200.0).is_some());
        }
        assert_eq!(m.band_anlegen(100.0, 200.0), None);
    }

    #[test]
    fn eq_dynamik_alte_projekte_bleiben_klassisch_neue_baender_sind_neu() {
        // Projekt vor OSY-59: kein `dyn_modus` → klassische Dynamik mit ihren Millisekunden
        let alt = r#"{"art":"kanal_eq","baender":[{"platz":2,"frequenz":800.0,"q":2.0,"dynamik_db":-6.0,"schwelle_auto":false,"attack_ms":5.0}]}"#;
        let g: EigenGeraet = serde_json::from_str(alt).unwrap();
        let EigenGeraet::KanalEq(e) = &g else { unreachable!() };
        let b = e.band(2).unwrap();
        assert_eq!((b.dyn_modus, b.attack_ms, b.release_ms), (DynModus::Klassisch, 5.0, 150.0));
        assert_eq!((b.dyn_attack, b.dyn_release, b.dyn_ausloeser, b.spektral_dichte, b.spektral_neigung), (0.5, 0.5, DynAusloeser::Band, 0.5, true));
        assert_eq!(g.wert(eq_param::band_ext(2, eq_param::DYN_MODUS)), Some(0.0));
        // unverändert zurückgeschrieben: kein neues Feld
        assert_eq!(serde_json::to_string(&g).unwrap(), alt);
        assert!(!e.spektral());
        // neu angelegt: Modus „Band“; über Parameter gesetzt und zurückgelesen
        let mut neu = EigenGeraet::KanalEq(EqEinstellung::default());
        let id = |k| eq_param::band_ext(4, k);
        assert_eq!(neu.wert(id(eq_param::DYN_MODUS)), Some(1.0), "Werkseinstellung eines Bands, das es noch nicht gibt");
        assert!(neu.setzen(id(eq_param::DYN_ATTACK), 0.25));
        assert!(neu.setzen(id(eq_param::DYN_AUSLOESER), 1.0));
        assert!(neu.setzen(id(eq_param::AUSLOESER_TIEF), 400.0));
        assert!(neu.setzen(id(eq_param::AUSLOESER_HOCH), 99_000.0));
        assert!(neu.setzen(id(eq_param::SPEKTRAL_NEIGUNG), 0.0));
        let EigenGeraet::KanalEq(e) = &neu else { unreachable!() };
        let b = e.band(4).unwrap();
        assert_eq!((b.dyn_modus, b.dyn_attack, b.dyn_ausloeser, b.ausloeser_tief, b.ausloeser_hoch, b.spektral_neigung), (DynModus::Band, 0.25, DynAusloeser::Frei, 400.0, 20_000.0, false));
        // spektral zählt nur ein dynamisches, eingeschaltetes Band einer Art, die Dynamik kann
        assert!(neu.setzen(id(eq_param::DYN_MODUS), 2.0));
        let spektral = |g: &EigenGeraet| matches!(g, EigenGeraet::KanalEq(e) if e.spektral());
        assert!(!spektral(&neu), "ohne Dynamik kein spektrales Band");
        assert!(neu.setzen(eq_param::band(4, eq_param::DYNAMIK), -9.0));
        assert!(spektral(&neu));
        assert!(neu.setzen(eq_param::band(4, eq_param::AN), 0.0));
        assert!(!spektral(&neu));
        // IDs: zweiter Block ab 400, 16 je Band; die Blöcke überschneiden sich nicht
        assert_eq!((eq_param::EXT_BASIS, eq_param::band_ext(0, 8), eq_param::band_ext(23, 15), eq_param::ANZAHL), (400, 408, 783, 784));
        assert_eq!((eq_param::zerlegen(399), eq_param::zerlegen(400), eq_param::zerlegen_ext(400), eq_param::zerlegen_ext(399)), (Some((23, 15)), None, Some((0, 0)), None));
        assert_eq!(eq_param::name(id(eq_param::SPEKTRAL_DICHTE)).unwrap(), "Band 5 Spektral Dichte");
        // Latenz: Phasenmodus plus, mit spektralem Band, ein Analysefenster
        assert!(neu.setzen(eq_param::band(4, eq_param::AN), 1.0));
        let EigenGeraet::KanalEq(e) = &mut neu else { unreachable!() };
        assert_eq!((e.spektral_fenster(48_000.0), e.latenz(48_000.0)), (4096, 4096));
        e.aufloesung = EqAufloesung::Maximal;
        assert_eq!(e.spektral_fenster(96_000.0), 16_384, "über „Hoch“ bleibt das Fenster bei 8192, mal 2 bei 96 kHz");
        e.aufloesung = EqAufloesung::Niedrig;
        e.phasenmodus = EqPhasenmodus::Linear;
        assert_eq!(e.latenz(48_000.0), 3072 + 2048);
        e.phasenmodus = EqPhasenmodus::Natuerlich;
        assert_eq!(e.latenz(48_000.0), 320 + 2048);
        e.baender[0].dyn_modus = DynModus::Band;
        assert_eq!(e.latenz(48_000.0), 320);
    }

    /// „Dynamik umgehen“ (Q2): eigener Parameter je Band, steht nur gesetzt im Projekt, fehlt in
    /// alten Projekten (= aus), ändert die Latenz eines spektralen Bands nicht.
    #[test]
    fn eq_dynamik_umgehen_als_parameter_und_im_projekt() {
        let mut b = EqBand::neu(0, 1000.0);
        b.dynamik_db = -6.0;
        b.dyn_modus = DynModus::Spektral;
        let mut g = EigenGeraet::KanalEq(EqEinstellung { baender: vec![b], ..EqEinstellung::default() });
        let id = eq_param::band_ext(0, eq_param::DYN_UMGEHEN);
        assert_eq!(eq_param::name(id).unwrap(), "Band 1 Dynamik umgehen");
        assert!(eq_param::automatisierbar(id));
        assert_eq!(g.wert(id), Some(0.0));
        assert!(!serde_json::to_string(&g).unwrap().contains("dyn_umgehen"));
        let latenz = |g: &EigenGeraet| match g {
            EigenGeraet::KanalEq(e) => e.latenz(48_000.0),
            _ => 0,
        };
        let vorher = latenz(&g);
        assert!(vorher > 0);
        assert!(g.setzen(id, 1.0));
        let json = serde_json::to_string(&g).unwrap();
        assert!(json.contains("\"dyn_umgehen\":true"), "{json}");
        assert_eq!(latenz(&g), vorher, "umgangen bleibt die Latenz");
        let zurueck: EigenGeraet = serde_json::from_str(&json).unwrap();
        assert_eq!(zurueck.wert(id), Some(1.0));
        let alt: EigenGeraet = serde_json::from_str(&json.replace(",\"dyn_umgehen\":true", "")).unwrap();
        assert_eq!(alt.wert(id), Some(0.0));
    }

    #[test]
    fn json_schlank_und_rundlauf() {
        let mut e = EqEinstellung::default();
        e.band_anlegen(120.0);
        let g = EigenGeraet::KanalEq(e);
        let j = serde_json::to_string(&g).unwrap();
        assert_eq!(j, r#"{"art":"kanal_eq","baender":[{"platz":0,"frequenz":120.0,"q":1.0,"dyn_modus":"band","stand":1}]}"#);
        assert_eq!(serde_json::from_str::<EigenGeraet>(&j).unwrap(), g);
        let k = EigenGeraet::Kompressor(KompEinstellung { typ: KompTyp::Opto, ratio: 4.0, ..Default::default() });
        let j = serde_json::to_string(&k).unwrap();
        assert_eq!(serde_json::from_str::<EigenGeraet>(&j).unwrap(), k);
        // fehlende Felder: Werkseinstellung
        let k: EigenGeraet = serde_json::from_str(r#"{"art":"kompressor","ratio":8.0}"#).unwrap();
        assert_eq!(k, EigenGeraet::Kompressor(KompEinstellung { ratio: 8.0, ..Default::default() }));
    }

    /// OSY-62: Projekte mit den sieben alten Schaltungen (vor der Umbenennung) laden in den
    /// nächstliegenden neuen Stil; gespeichert wird danach der neue Name.
    #[test]
    fn alte_kompressor_schaltungen_laden_in_neue_stile() {
        for (alt, neu, json_neu) in [
            ("digital", KompTyp::Klar, "klar"),
            ("studio_vca", KompTyp::Klassik, "klassik"),
            ("studio_fet", KompTyp::Punch, "punch"),
            ("klassik_vca", KompTyp::Punch, "punch"),
            ("bus_vca", KompTyp::Bus, "bus"),
            ("vintage_fet", KompTyp::Pumpen, "pumpen"),
            ("opto", KompTyp::Opto, "opto"),
        ] {
            let j = format!(r#"{{"art":"kompressor","typ":"{alt}","schwelle_db":-17.9,"ratio":2.8}}"#);
            let g: EigenGeraet = serde_json::from_str(&j).unwrap_or_else(|e| panic!("{alt}: {e}"));
            let EigenGeraet::Kompressor(k) = &g else { panic!("{alt}: kein Kompressor, sondern {g:?}") };
            assert_eq!((k.typ, k.schwelle_db, k.ratio), (neu, -17.9, 2.8), "{alt}");
            let wieder = serde_json::to_string(&g).unwrap();
            assert!(wieder.contains(&format!(r#""typ":"{json_neu}""#)), "{alt}: {wieder}");
        }
        // jeder neue Stil kommt unverändert zurück
        for t in KompTyp::ALLE {
            let g = EigenGeraet::Kompressor(KompEinstellung { typ: t, ..Default::default() });
            assert_eq!(serde_json::from_str::<EigenGeraet>(&serde_json::to_string(&g).unwrap()).unwrap(), g);
        }
        assert_eq!(KompTyp::NAMEN.len(), KompTyp::ALLE.len());
        assert_eq!(KompTyp::NAMEN_ZEILEN.len(), KompTyp::ALLE.len());
    }

    #[test]
    fn texte() {
        let b = komp_param::bereich(komp_param::SCHWELLE).unwrap();
        assert_eq!(b.text(-12.0), "−12,0 dB");
        assert_eq!(komp_param::bereich(komp_param::RATIO).unwrap().text(4.0), "4,0:1");
        assert_eq!(komp_param::bereich(komp_param::RELEASE).unwrap().text(2000.0), "2,00 s");
        assert_eq!(eq_param::bereich(eq_param::band(0, eq_param::FREQUENZ)).unwrap().text(1800.0), "1,80 kHz");
        assert_eq!(eq_param::bereich(eq_param::band(0, eq_param::TYP)).unwrap().text(3.0), "Hochpass");
        // Reglerweg der Ratio: Mitte = 5:1
        assert!((komp_param::bereich(komp_param::RATIO).unwrap().wert(0.5) - 5.0).abs() < 1e-12);
    }
    #[test]
    fn bezugsspektren_ohne_nan_und_alte_projekte_laden() {
        // nicht endliche Pegel werden zum Boden, alles andere begrenzt und auf Hundertstel gerundet
        let b = EqBezugsspektrum::neu("Stimme 1", &[f64::NAN, f64::NEG_INFINITY, f64::INFINITY, -300.0, 99.0, -12.3456]);
        assert_eq!(b.db, [-200.0, -200.0, -200.0, -200.0, 60.0, -12.35]);
        // im Projekt: beim Gerät, ohne NaN/Inf, und es kommt gleich wieder heraus
        let mut e = EqEinstellung::default();
        e.bezugsspektren.push(b);
        let g = EigenGeraet::KanalEq(e);
        let j = serde_json::to_string(&g).unwrap();
        assert!(j.contains("bezugsspektren") && !j.contains("null"), "{j}");
        assert_eq!(serde_json::from_str::<EigenGeraet>(&j).unwrap(), g);
        // ohne gespeichertes Spektrum steht das Feld nicht im Projekt; alte Projekte laden leer
        let j = serde_json::to_string(&EigenGeraet::KanalEq(EqEinstellung::default())).unwrap();
        assert!(!j.contains("bezugsspektren"), "{j}");
        let EigenGeraet::KanalEq(alt) = serde_json::from_str::<EigenGeraet>(r#"{"art":"kanal_eq","baender":[]}"#).unwrap() else { panic!("Kanal-EQ") };
        assert!(alt.bezugsspektren.is_empty());
    }

    #[test]
    fn alte_projekte_behalten_ihren_rechenstand() {
        // Ein Band aus r521 hat kein Feld „stand“: Es rechnet wie bisher, bis man Art oder Flanke ändert.
        let j = r#"{"art":"kanal_eq","baender":[{"platz":0,"frequenz":120.0,"q":2.0,"flanke":24},{"platz":1,"typ":"kippe","frequenz":900.0,"gain_db":3.0,"q":1.0}]}"#;
        let mut g: EigenGeraet = serde_json::from_str(j).unwrap();
        let EigenGeraet::KanalEq(e) = &g else { unreachable!() };
        assert_eq!((e.baender[0].stand, e.baender[1].stand), (EQ_STAND_R521, EQ_STAND_R521));
        // Glocke mit gespeicherter Flanke 24: im alten Stand bleibt sie bei 12 dB/Okt
        assert_eq!((e.baender[0].wirksame_flanke(), e.baender[0].ordnung()), (12, 2));
        assert_eq!((e.phasenmodus, e.charakter, e.auto_gain, e.balance, e.phase_drehen), (EqPhasenmodus::OhneLatenz, EqCharakter::Sauber, false, 0.0, false));
        assert_eq!(g.wert(eq_param::band_ext(0, eq_param::STAND)), Some(0.0));
        // unverändert gespeichert: wieder ohne die neuen Felder
        assert_eq!(serde_json::to_string(&g).unwrap(), j);
        // Q, Gain, Frequenz ändern den Stand nicht
        g.setzen(eq_param::band(0, eq_param::Q), 3.0);
        assert_eq!(g.wert(eq_param::band_ext(0, eq_param::STAND)), Some(0.0));
        // Flanke oder Art ändern: aktueller Stand, die Flanke wirkt
        g.setzen(eq_param::band(0, eq_param::FLANKE), 3.0);
        let EigenGeraet::KanalEq(e) = &g else { unreachable!() };
        assert_eq!((e.baender[0].stand, e.baender[0].wirksame_flanke(), e.baender[0].ordnung()), (EQ_STAND, 24, 4));
        g.setzen(eq_param::band_ext(1, eq_param::FORM), EqTyp::KippRegal as u8 as f64);
        assert_eq!(g.wert(eq_param::band_ext(1, eq_param::STAND)), Some(1.0));
    }

    #[test]
    fn neue_formen_flanken_und_alte_parameter() {
        let mut g = EigenGeraet::KanalEq(EqEinstellung::default());
        // die neue Form: alle elf Arten; der alte Parameter zeigt höchstens „Kippe“
        assert!(g.setzen(eq_param::band_ext(0, eq_param::FORM), EqTyp::Allpass as u8 as f64));
        assert_eq!(g.wert(eq_param::band_ext(0, eq_param::FORM)), Some(10.0));
        assert_eq!(g.wert(eq_param::band(0, eq_param::TYP)), Some(7.0));
        assert_eq!(eq_param::bereich(eq_param::band(0, eq_param::TYP)).unwrap().stufen(), 8, "alte Automation trifft dieselbe Art");
        assert_eq!(eq_param::bereich(eq_param::band(0, eq_param::FLANKE)).unwrap().stufen(), 8);
        assert_eq!(eq_param::bereich(eq_param::band_ext(0, eq_param::FORM)).unwrap().stufen(), 11);
        assert_eq!(eq_param::name(eq_param::band_ext(2, eq_param::STEILWAND)).unwrap(), "Band 3 Steilwand");
        assert_eq!(eq_param::band_ext(3, 9), 400 + 16 * 3 + 9);
        assert_eq!(eq_param::zerlegen_ext(eq_param::band_ext(23, 15)), Some((23, 15)));
        assert_eq!(eq_param::zerlegen(eq_param::band_ext(0, 0)), None);
        assert_eq!(eq_param::zerlegen(eq_param::band(23, 15)), Some((23, 15)));
        assert_eq!(eq_param::ANZAHL, 784);
        // wirksame Flanke je Art
        let mut b = EqBand::neu(0, 1000.0);
        b.flanke = 6;
        assert_eq!(b.wirksame_flanke(), 12, "Glocke: ab 12 dB/Okt");
        b.flanke = 18;
        assert_eq!((b.wirksame_flanke(), b.ordnung()), (18, 3));
        assert_eq!(EqTyp::Bandpass.flanken(), &EQ_FLANKEN);
        b.flanke = 96;
        assert_eq!((b.wirksame_flanke(), b.ordnung()), (96, 16));
        b.typ = EqTyp::KippRegal;
        b.flanke = 18;
        assert_eq!(b.wirksame_flanke(), 18);
        b.typ = EqTyp::Kippe;
        assert_eq!((b.wirksame_flanke(), b.ordnung()), (6, 1));
        b.typ = EqTyp::FlachKippe;
        assert_eq!(b.wirksame_flanke(), 0);
        // Steilwand nur bei Hoch- und Tiefpass
        b.steilwand = true;
        assert!(!b.ist_steilwand());
        b.typ = EqTyp::Tiefpass;
        assert!(b.ist_steilwand());
        assert!(EqTyp::FlachKippe.hat_gain() && EqTyp::KippRegal.hat_gain() && !EqTyp::Allpass.hat_gain() && !EqTyp::FlachKippe.hat_guete());
        assert_eq!(EqTyp::Glocke.flanken(), &[12, 18, 24, 36, 48, 72, 96]);
        assert_eq!(serde_json::to_string(&EqTyp::KippRegal).unwrap(), r#""kipp_regal""#);
        assert_eq!(serde_json::to_string(&EqTyp::Kippe).unwrap(), r#""kippe""#);
    }

    #[test]
    fn phasenmodus_latenz_und_globale_parameter() {
        use EqAufloesung::*;
        // M: die am Vorbild gemessenen Latenzen
        let lat = |m, a, fs| eq_latenz(m, a, fs);
        assert_eq!(lat(EqPhasenmodus::OhneLatenz, Maximal, 48_000.0), 0);
        assert_eq!(lat(EqPhasenmodus::Natuerlich, Mittel, 44_100.0), 320);
        assert_eq!(lat(EqPhasenmodus::Natuerlich, Mittel, 96_000.0), 320);
        assert_eq!([Niedrig, Mittel, Hoch, SehrHoch, Maximal].map(|a| lat(EqPhasenmodus::Linear, a, 48_000.0)), [3072, 5120, 9216, 17_408, 66_560]);
        assert_eq!([Niedrig, Mittel, Maximal].map(|a| lat(EqPhasenmodus::Linear, a, 44_100.0)), [3072, 5120, 66_560]);
        assert_eq!([Niedrig, Mittel, Maximal].map(|a| lat(EqPhasenmodus::Linear, a, 96_000.0)), [6144, 10_240, 133_120]);
        assert_eq!(lat(EqPhasenmodus::Linear, Mittel, 192_000.0), 20_480);
        let mut g = EigenGeraet::KanalEq(EqEinstellung::default());
        for (id, w) in [(eq_param::PHASENMODUS, 2.0), (eq_param::AUFLOESUNG, 4.0), (eq_param::CHARAKTER, 1.0), (eq_param::AUTO_GAIN, 1.0), (eq_param::BALANCE, -0.5), (eq_param::BALANCE_ART, 1.0), (eq_param::PHASE_DREHEN, 1.0)] {
            assert!(g.setzen(id, w));
            assert_eq!(g.wert(id), Some(w), "{id}");
        }
        let EigenGeraet::KanalEq(e) = &g else { unreachable!() };
        assert_eq!((e.phasenmodus, e.aufloesung, e.charakter, e.balance_art), (EqPhasenmodus::Linear, EqAufloesung::Maximal, EqCharakter::Dezent, EqBalanceArt::MitteSeite));
        // Lineare Phase, Maximal, dazu die Färbung „Dezent“ mit 3 Samples
        assert_eq!(e.latenz(48_000.0), 66_560 + 3);
        assert_eq!([EqCharakter::Sauber, EqCharakter::Dezent, EqCharakter::Warm].map(|c| EqEinstellung { charakter: c, ..Default::default() }.latenz(44_100.0)), [0, 3, 3]);
        // was die Latenz ändert, ist nicht automatisierbar
        for id in [eq_param::PHASENMODUS, eq_param::AUFLOESUNG, eq_param::CHARAKTER] {
            assert!(!param_automatisierbar(EigenArt::KanalEq, id));
        }
        assert!(param_automatisierbar(EigenArt::KanalEq, eq_param::AUTO_GAIN) && param_automatisierbar(EigenArt::KanalEq, eq_param::band(3, eq_param::GAIN)));
        assert!(param_automatisierbar(EigenArt::Kompressor, 4));
        let j = serde_json::to_string(&g).unwrap();
        assert!(j.contains(r#""phasenmodus":"linear""#) && j.contains(r#""aufloesung":"maximal""#) && j.contains(r#""charakter":"dezent""#), "{j}");
        assert_eq!(serde_json::from_str::<EigenGeraet>(&j).unwrap(), g);
        assert_eq!(eq_param::bereich(eq_param::PHASENMODUS).unwrap().text(1.0), "Natürliche Phase");
        assert_eq!(eq_param::bereich(9), None);
    }

    #[test]
    fn guete_zaehlung_rechnet_hin_und_zurueck() {
        let (e, v) = (EqGueteZaehlung::Eigen, EqGueteZaehlung::Vorbild);
        assert_eq!(e.anzeige(0.7), 0.7);
        // inneres Q 0,7071 (Butterworth) heißt beim Vorbild Q 1; inneres Q 1 heißt 1,414
        assert!((v.anzeige(std::f64::consts::FRAC_1_SQRT_2) - 1.0).abs() < 1e-12);
        assert!((v.innen(1.0) - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
        for q in [0.025, 0.3, 1.0, 7.5, 28.0] {
            assert!((v.innen(v.anzeige(q)) - q).abs() < 1e-12 && (e.innen(e.anzeige(q)) - q).abs() < 1e-12);
        }
        // Eingabe außerhalb: auf den inneren Bereich begrenzt
        assert_eq!(v.innen(1000.0), eq_param::Q_MAX);
        assert_eq!(v.innen(0.0), eq_param::Q_MIN);
        assert_eq!(v.bereich(), (eq_param::Q_MIN * std::f64::consts::SQRT_2, eq_param::Q_MAX * std::f64::consts::SQRT_2));
        assert_eq!((eq_param::q_text(e, 1.0), eq_param::q_text(v, 1.0), eq_param::q_text(v, std::f64::consts::FRAC_1_SQRT_2)), ("1,00".to_string(), "1,41".to_string(), "1,00".to_string()));
    }

    #[test]
    fn limiter_alte_projekte_laden_unveraendert() {
        // So stand ein Limiter in Projekten vor dem Ausbau (Stand r521): fünf Stile, Überabtastung
        // bis 8×, Dither 16/24 Bit. Alles lädt mit denselben Werten; was neu ist, hat seine Vorgabe.
        let alt = r#"{"art":"limiter","verstaerkung_db":6.5,"deckel_db":-0.3,"stil":"laut","lookahead_ms":2.0,"attack_ms":120.0,"release_ms":80.0,"kopplung_transienten":0.5,"kopplung_release":0.75,"ueberabtastung":"x8","true_peak":false,"dc_filter":true,"dither":"bit16","einheit_abhoeren":true}"#;
        let EigenGeraet::Limiter(l) = serde_json::from_str::<EigenGeraet>(alt).unwrap() else { panic!("kein Limiter") };
        assert_eq!((l.verstaerkung_db, l.deckel_db, l.lookahead_ms, l.attack_ms, l.release_ms), (6.5, -0.3, 2.0, 120.0, 80.0));
        assert_eq!((l.kopplung_transienten, l.kopplung_release), (0.5, 0.75));
        assert_eq!((l.stil, l.ueberabtastung, l.dither), (LimiterStil::Laut, LimiterUeberabtastung::X8, LimiterDither::Bit16));
        assert!(!l.true_peak && l.dc_filter && l.einheit_abhoeren);
        assert!(!l.differenz_abhoeren && !l.sidechain_ausloeser);
        assert_eq!(l.dither_form, LimiterDitherForm::Optimiert);
        assert_eq!(l.lautheit, LimiterLautheit::default());
        // alle fünf alten Stile und Stufen tragen ihre alten Namen und Nummern
        for (name, stil, nr) in [("klar", LimiterStil::Klar, 0), ("transparent", LimiterStil::Transparent, 1), ("druckvoll", LimiterStil::Druckvoll, 2), ("laut", LimiterStil::Laut, 3), ("sanft", LimiterStil::Sanft, 4)] {
            assert_eq!(serde_json::from_str::<LimiterStil>(&format!("\"{name}\"")).unwrap(), stil);
            assert_eq!(stil as usize, nr);
            assert_eq!(LimiterStil::aus_index(nr), stil);
        }
        for (name, stufe, nr) in [("aus", LimiterUeberabtastung::Aus, 0), ("x2", LimiterUeberabtastung::X2, 1), ("x4", LimiterUeberabtastung::X4, 2), ("x8", LimiterUeberabtastung::X8, 3)] {
            assert_eq!(serde_json::from_str::<LimiterUeberabtastung>(&format!("\"{name}\"")).unwrap(), stufe);
            assert_eq!(stufe as usize, nr);
        }
        for (name, d, nr) in [("aus", LimiterDither::Aus, 0), ("bit16", LimiterDither::Bit16, 1), ("bit24", LimiterDither::Bit24, 2)] {
            assert_eq!(serde_json::from_str::<LimiterDither>(&format!("\"{name}\"")).unwrap(), d);
            assert_eq!(d as usize, nr);
        }
        // die Parameter-IDs 0 bis 12 bedeuten dasselbe wie vorher, neue stehen dahinter
        use limiter_param::*;
        assert_eq!([VERSTAERKUNG, DECKEL, STIL, LOOKAHEAD, ATTACK, RELEASE, KOPPLUNG_TRANSIENTEN, KOPPLUNG_RELEASE, UEBERABTASTUNG, TRUE_PEAK, DC_FILTER, DITHER, EINHEIT], [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
        assert_eq!([DIFFERENZ, DITHER_FORM, SIDECHAIN], [13, 14, 15]);
        assert_eq!([STIL_VOLL, UEBERABTASTUNG_VOLL, DITHER_VOLL, DECKEL_VOLL, ATTACK_VOLL, RELEASE_VOLL, ANZAHL], [16, 17, 18, 19, 20, 21, 22]);
        let g = EigenGeraet::Limiter(l);
        assert_eq!(g.wert(STIL), Some(3.0));
        assert_eq!(g.wert(UEBERABTASTUNG), Some(3.0));
        assert_eq!(g.wert(DITHER), Some(1.0));
        // ein unveränderter Limiter bleibt im Projekt eine Zeile, und ein neuer Rundlauf stimmt
        assert_eq!(serde_json::to_string(&EigenArt::Limiter.standard()).unwrap(), r#"{"art":"limiter"}"#);
        let neu = EigenGeraet::Limiter(LimiterEinstellung {
            stil: LimiterStil::Gruppe,
            ueberabtastung: LimiterUeberabtastung::X32,
            dither: LimiterDither::Bit20,
            dither_form: LimiterDitherForm::Gewichtet,
            differenz_abhoeren: true,
            sidechain_ausloeser: true,
            lautheit: LimiterLautheit { ziel: LimiterLautheitsZiel::Eigen, ziel_eigen_lufs: -11.5, skala: LimiterLautheitsSkala::Plus18, relativ: true, zeit: LimiterLautheitsZeit::Integriert, hoechstwert_kurzzeit: true, auto_reset: false },
            ansicht: LimiterAnsicht { anzeigeart: LimiterAnzeigeart::Alles, massstab: LimiterMassstab::K14, tp_messen: false },
            ..Default::default()
        });
        let j = serde_json::to_string(&neu).unwrap();
        assert_eq!(serde_json::from_str::<EigenGeraet>(&j).unwrap(), neu);
        assert!(j.contains(r#""stil":"gruppe""#) && j.contains(r#""ueberabtastung":"x32""#) && j.contains(r#""dither":"bit20""#) && j.contains(r#""dither_form":"gewichtet""#));
        // Ansicht und Auto-Reset: stehen im Projekt, haben keine Parameter-ID, und was fehlt, hat
        // seine Vorgabe (Schnell, Lautheit, TP-Messung an, Auto-Reset an)
        assert!(j.contains(r#""ansicht":{"anzeigeart":"alles","massstab":"k14","tp_messen":false}"#) && j.contains(r#""auto_reset":false"#), "{j}");
        let nur_art = r#"{"art":"limiter","ansicht":{"anzeigeart":"langsam_bis_voll"}}"#;
        let EigenGeraet::Limiter(l) = serde_json::from_str::<EigenGeraet>(nur_art).unwrap() else { panic!("kein Limiter") };
        assert_eq!(l.ansicht, LimiterAnsicht { anzeigeart: LimiterAnzeigeart::LangsamBisVoll, massstab: LimiterMassstab::Lautheit, tp_messen: true });
        assert!(l.lautheit.auto_reset);
        let ohne = EigenGeraet::Limiter(LimiterEinstellung { ansicht: LimiterAnsicht::default(), lautheit: LimiterLautheit::default(), ..l.clone() });
        for id in 0..limiter_param::ANZAHL {
            assert_eq!(EigenGeraet::Limiter(l.clone()).wert(id), ohne.wert(id), "Parameter {id} hängt an der Ansicht");
        }
        assert_eq!(LimiterMassstab::ALLE.map(|m| m.k_db()), [None, None, None, Some(12.0), Some(14.0), Some(20.0), None]);
        assert_eq!(LimiterAnzeigeart::Alles.name(), "Alles");
    }

    #[test]
    fn limiter_alte_automation_trifft_die_alten_stufen_und_werte() {
        // Automation liegt normiert im Projekt. So bildeten die Parameter vor OSY-60 ab (Stand
        // r521): Stil fünf Stufen, Überabtastung vier, Dither drei, Deckel −12 … 0 dB linear,
        // Attack und Release 10 … 1000 ms logarithmisch. Dieselben normierten Werte treffen
        // heute dieselben Stufen und Werte.
        use limiter_param::*;
        let mut g = EigenArt::Limiter.standard();
        let limiter = |g: &EigenGeraet| -> LimiterEinstellung {
            let EigenGeraet::Limiter(l) = g else { panic!("kein Limiter") };
            l.clone()
        };
        for (n, stil) in [(0.0, LimiterStil::Klar), (0.25, LimiterStil::Transparent), (0.5, LimiterStil::Druckvoll), (0.75, LimiterStil::Laut), (1.0, LimiterStil::Sanft)] {
            assert!(g.setzen_normiert(STIL, n));
            assert_eq!(limiter(&g).stil, stil, "Stil bei {n}");
            assert_eq!(g.normiert(STIL), Some(n));
        }
        for (n, stufe) in [(0.0, LimiterUeberabtastung::Aus), (1.0 / 3.0, LimiterUeberabtastung::X2), (2.0 / 3.0, LimiterUeberabtastung::X4), (1.0, LimiterUeberabtastung::X8)] {
            g.setzen_normiert(UEBERABTASTUNG, n);
            assert_eq!(limiter(&g).ueberabtastung, stufe, "Überabtastung bei {n}");
        }
        for (n, d) in [(0.0, LimiterDither::Aus), (0.5, LimiterDither::Bit16), (1.0, LimiterDither::Bit24)] {
            g.setzen_normiert(DITHER, n);
            assert_eq!(limiter(&g).dither, d, "Dither bei {n}");
        }
        for (n, db) in [(0.0, -12.0), (0.5, -6.0), (0.75, -3.0), (1.0, 0.0)] {
            g.setzen_normiert(DECKEL, n);
            assert!((limiter(&g).deckel_db - db).abs() < 1e-9, "Deckel bei {n}: {}", limiter(&g).deckel_db);
        }
        for (n, ms) in [(0.0, 10.0), (0.25, 31.622_776_6), (0.5, 100.0), (1.0, 1000.0)] {
            g.setzen_normiert(ATTACK, n);
            g.setzen_normiert(RELEASE, n);
            let l = limiter(&g);
            assert!((l.attack_ms - ms).abs() < 1e-6 && (l.release_ms - ms).abs() < 1e-6, "Zeiten bei {n}: {} und {}", l.attack_ms, l.release_ms);
        }
        // die alten Bereiche stehen unverändert da
        let b = |id| bereich(id).unwrap();
        assert_eq!((b(STIL).stufen(), b(UEBERABTASTUNG).stufen(), b(DITHER).stufen()), (5, 4, 3));
        assert_eq!((b(DECKEL).min, b(DECKEL).max, b(DECKEL).skala), (-12.0, 0.0, ParamSkala::Linear));
        assert_eq!((b(ATTACK).min, b(ATTACK).max, b(ATTACK).skala), (10.0, 1000.0, ParamSkala::Log));
        assert_eq!((b(RELEASE).min, b(RELEASE).max, b(RELEASE).skala), (10.0, 1000.0, ParamSkala::Log));
        // Jeder alte Parameter hat einen Nachfolger mit dem vollen Bereich; beide schreiben
        // dasselbe Feld, und der alte zeigt Werte außerhalb seines Bereichs an dessen Rand
        for (alt, voll) in NACHFOLGER {
            assert!(b(voll).stufen() >= b(alt).stufen() && b(voll).min <= b(alt).min && b(voll).max >= b(alt).max, "{alt} → {voll}");
            assert_ne!(name(alt), name(voll));
            assert!(name(alt).unwrap().contains("(alt"), "{:?}", name(alt));
        }
        g.setzen(STIL_VOLL, LimiterStil::Gruppe as u8 as f64);
        g.setzen(UEBERABTASTUNG_VOLL, 5.0);
        g.setzen(DITHER_VOLL, LimiterDither::Bit20 as u8 as f64);
        g.setzen(DECKEL_VOLL, -24.0);
        g.setzen(ATTACK_VOLL, 0.0);
        g.setzen(RELEASE_VOLL, 10_000.0);
        let l = limiter(&g);
        assert_eq!((l.stil, l.ueberabtastung, l.dither), (LimiterStil::Gruppe, LimiterUeberabtastung::X32, LimiterDither::Bit20));
        assert_eq!((l.deckel_db, l.attack_ms, l.release_ms), (-24.0, 0.0, 10_000.0));
        assert_eq!([g.wert(STIL), g.wert(UEBERABTASTUNG), g.wert(DITHER)], [Some(4.0), Some(3.0), Some(2.0)]);
        assert_eq!([g.wert(DECKEL), g.wert(ATTACK), g.wert(RELEASE)], [Some(-12.0), Some(10.0), Some(1000.0)]);
        assert_eq!([g.wert(STIL_VOLL), g.wert(UEBERABTASTUNG_VOLL), g.wert(DITHER_VOLL)], [Some(7.0), Some(5.0), Some(4.0)]);
        assert_eq!([g.wert(DECKEL_VOLL), g.wert(ATTACK_VOLL), g.wert(RELEASE_VOLL)], [Some(-24.0), Some(0.0), Some(10_000.0)]);
        // alle Parameter bleiben automatisierbar (keiner ändert die Latenz)
        assert!((0..ANZAHL).all(|id| param_automatisierbar(EigenArt::Limiter, id)));
    }

    #[test]
    fn limiter_listen_bereiche_und_lautheitsziele() {
        // acht Stile, jeder mit Namen und Beschreibung; die Anzeige-Reihenfolge nennt jeden einmal
        assert_eq!(LimiterStil::ALLE.len(), 8);
        let mut gesehen = [false; 8];
        for s in LimiterStil::REIHENFOLGE {
            assert!(!s.name().is_empty() && !s.beschreibung().is_empty());
            assert!(!std::mem::replace(&mut gesehen[s as usize], true), "{s:?} doppelt");
        }
        assert_eq!(LimiterStil::ALLE.iter().filter(|s| s.klirrarm()).count(), 4);
        assert_eq!(LimiterStil::default(), LimiterStil::Klar);
        // Überabtastung bis 32×
        assert_eq!(LimiterUeberabtastung::ALLE.map(|u| u.faktor()), [1, 2, 4, 8, 16, 32]);
        assert_eq!(LimiterUeberabtastung::NAMEN[5], "32×");
        // Wortbreiten 16 bis 24 Bit, vier Formen
        assert_eq!(LimiterDither::REIHENFOLGE.map(|d| d.bits()), [None, Some(24), Some(22), Some(20), Some(18), Some(16)]);
        assert_eq!(LimiterDither::Bit18.name(), "18 Bit");
        assert_eq!(LimiterDitherForm::ALLE.map(|f| f.name()), ["Flach", "Einfach", "Optimiert", "Gewichtet"]);
        // Bereiche wie das Vorbild: Lookahead 0…5 ms, Attack und Release 0…10 s, Deckel −30…0 dB
        use limiter_param::*;
        let b = |id| bereich(id).unwrap();
        assert_eq!((b(LOOKAHEAD).min, b(LOOKAHEAD).max), (0.0, 5.0));
        assert_eq!((b(ATTACK_VOLL).min, b(ATTACK_VOLL).max, b(ATTACK_VOLL).standard), (0.0, 10_000.0, 250.0));
        assert_eq!((b(RELEASE_VOLL).min, b(RELEASE_VOLL).max, b(RELEASE_VOLL).standard), (0.0, 10_000.0, 200.0));
        assert_eq!((b(DECKEL_VOLL).min, b(DECKEL_VOLL).max, b(DECKEL_VOLL).standard), (-30.0, 0.0, -1.0));
        assert_eq!((b(VERSTAERKUNG).min, b(VERSTAERKUNG).max), (0.0, 30.0));
        // Reglerweg von Attack: 10 s · n⁴ (Mitte 625 ms, Viertel 39 ms wie am Vorbild abgelesen)
        assert!((b(ATTACK_VOLL).wert(0.5) - 625.0).abs() < 1e-9);
        assert!((b(ATTACK_VOLL).wert(0.25) - 48.5).abs() < 0.01, "zwischen den Stützstellen gerade: {}", b(ATTACK_VOLL).wert(0.25));
        assert!((b(ATTACK_VOLL).normiert(250.0) - 0.3976).abs() < 0.003);
        // Reglerweg von Release: (19 · n)³ ms (Mitte 857 ms), Ende 10 s
        assert!((b(RELEASE_VOLL).wert(0.5) - 857.375).abs() < 1e-9);
        assert_eq!(b(RELEASE_VOLL).wert(1.0), 10_000.0);
        assert_eq!(b(ATTACK_VOLL).text(0.0), "0,0 ms");
        assert_eq!(b(RELEASE_VOLL).text(10_000.0), "10,00 s");
        assert_eq!(b(STIL_VOLL).stufen(), 8);
        assert_eq!(b(UEBERABTASTUNG_VOLL).stufen(), 6);
        assert_eq!(b(DITHER_VOLL).stufen(), 6);
        assert_eq!(b(DITHER_FORM).standard, 2.0);
        // Lautheitsziele: −9, −14, −23, −24 LUFS und ein eigenes
        assert_eq!(LimiterLautheitsZiel::ALLE.map(|z| z.lufs()), [Some(-9.0), Some(-14.0), Some(-23.0), Some(-24.0), None]);
        assert_eq!(LimiterLautheitsZiel::Ebu.deckel_dbtp(), Some(-1.0));
        assert_eq!(LimiterLautheitsZiel::Atsc.deckel_dbtp(), Some(-2.0));
        let mut l = LimiterLautheit::default();
        assert_eq!((l.ziel, l.ziel_lufs(), l.zeit), (LimiterLautheitsZiel::Streaming, -14.0, LimiterLautheitsZeit::Kurzzeit));
        assert_eq!(l.bereich_lufs(), (-32.0, -5.0));
        l.ziel = LimiterLautheitsZiel::Ebu;
        l.skala = LimiterLautheitsSkala::Plus18;
        assert_eq!(l.bereich_lufs(), (-59.0, -5.0));
        l.ziel = LimiterLautheitsZiel::Eigen;
        l.ziel_eigen_lufs = -90.0;
        assert_eq!(l.ziel_lufs(), -60.0, "eigenes Ziel bleibt im Bereich −60…0");
        assert!(!LimiterLautheitsZiel::NAMEN.iter().chain(&LimiterLautheitsSkala::NAMEN).chain(&LimiterLautheitsZeit::NAMEN).any(|n| n.is_empty()));
    }
}
