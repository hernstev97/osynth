//! 18 musikalische Werks-Presets für OSYNTH Modular (`OSY-233`, Welle 1).
//!
//! Jedes einzelne Preset wird ausschließlich über echte Eurorack-Module und Patchkabel
//! aufgebaut — kein versteckter Hardcode im DSP!
use super::{ModulArt, ModularEinstellung, ModularStimmen};

/// Metadaten eines Werks-Presets (für den 2-Spalten-Preset-Browser).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModularWerksPresetInfo {
    pub name: &'static str,
    pub kurz: &'static str,
    pub gruppe: &'static str,
    pub hinweis: &'static str,
}

pub const MODULAR_WERKS_GRUPPEN: [&str; 6] = [
    "Basis & Bass",
    "Lead",
    "Pad",
    "Keys & Pluck",
    "Perc & FX",
    "Drone & Generativ",
];

pub const MODULAR_WERKS_PRESETS: &[ModularWerksPresetInfo] = &[
    // Basis & Bass
    ModularWerksPresetInfo {
        name: "Init Patch",
        kurz: "Init Patch",
        gruppe: "Basis & Bass",
        hinweis: "Klassischer 1-VCO-Startpatch (Säge → Ladder → VCA + Scope)",
    },
    ModularWerksPresetInfo {
        name: "East-Coast Bass",
        kurz: "East-Coast Bass",
        gruppe: "Basis & Bass",
        hinweis: "2× VCO (Säge + Sub) → 24-dB-Ladder mit knackiger Filter-ADSR",
    },
    ModularWerksPresetInfo {
        name: "Acid 303 Squelch",
        kurz: "Acid 303",
        gruppe: "Basis & Bass",
        hinweis: "Mono-Glide, hohe Ladder-Resonanz, Drive & bissige Decay-Hüllkurve",
    },
    ModularWerksPresetInfo {
        name: "Sub-Bass Monolith",
        kurz: "Sub Monolith",
        gruppe: "Basis & Bass",
        hinweis: "Sinus + Sub-Oktave durch warmen Ladder-Tiefpass",
    },
    // Lead
    ModularWerksPresetInfo {
        name: "Sync Lead",
        kurz: "Sync Lead",
        gruppe: "Lead",
        hinweis: "Hard-Sync-Slave mit ADSR- & LFO-Sweep durch 12-dB-SVF",
    },
    ModularWerksPresetInfo {
        name: "PWM Mono Lead",
        kurz: "PWM Lead",
        gruppe: "Lead",
        hinweis: "LFO-modulierte Pulsbreite + Sub durch resonanten Ladder-VCF",
    },
    ModularWerksPresetInfo {
        name: "SVF Vocal Lead",
        kurz: "Vocal Lead",
        gruppe: "Lead",
        hinweis: "Bandpass-Resonanz mit Vibrato-LFO & Glide",
    },
    // Pad
    ModularWerksPresetInfo {
        name: "Warmer Poly-Pad",
        kurz: "Poly-Pad",
        gruppe: "Pad",
        hinweis: "6-stimmig: 2 verstimmte VCOs, PWM-LFO & weicher Ladder-Swell",
    },
    ModularWerksPresetInfo {
        name: "SVF Glass Pad",
        kurz: "Glass Pad",
        gruppe: "Pad",
        hinweis: "6-stimmiges Stereo-SVF (LP links, BP rechts) mit langsamem LFO",
    },
    // Keys & Pluck
    ModularWerksPresetInfo {
        name: "Brass Stab",
        kurz: "Brass Stab",
        gruppe: "Keys & Pluck",
        hinweis: "4-stimmiger Analog-Brass mit leicht verzögertem Filter-Attack",
    },
    ModularWerksPresetInfo {
        name: "Thru-Zero FM Bell",
        kurz: "TZFM Bell",
        gruppe: "Keys & Pluck",
        hinweis: "6-stimmige Thru-Zero-FM-Glocke (Modulator → VCA → Carrier-TZFM)",
    },
    ModularWerksPresetInfo {
        name: "Analog Pluck",
        kurz: "Analog Pluck",
        gruppe: "Keys & Pluck",
        hinweis: "6-stimmiger Pluck mit kurzer Filter-Decay & Velocity-Tracking",
    },
    ModularWerksPresetInfo {
        name: "Dub Chord",
        kurz: "Dub Chord",
        gruppe: "Keys & Pluck",
        hinweis: "4-stimmiger Quinte-Akkord durch resonanten SVF-Bandpass/LP-Mix",
    },
    // Perc & FX
    ModularWerksPresetInfo {
        name: "Self-Osc Kick",
        kurz: "Self-Osc Kick",
        gruppe: "Perc & FX",
        hinweis: "Selbstoszillierender 24-dB-Ladder mit ultrakurzer Pitch-ADSR",
    },
    ModularWerksPresetInfo {
        name: "S&H Sci-Fi Computer",
        kurz: "S&H Sci-Fi",
        gruppe: "Perc & FX",
        hinweis: "Interner S&H-Takt + Slew auf VCO-Pitch & resonanten SVF-BP",
    },
    ModularWerksPresetInfo {
        name: "Feedback Monster",
        kurz: "Feedback Monster",
        gruppe: "Perc & FX",
        hinweis: "Echte 1-Sample-Rückkopplung von Ladder-Out in VCO-ExpFM & Cutoff",
    },
    // Drone & Generativ
    ModularWerksPresetInfo {
        name: "Ambient Drone",
        kurz: "Ambient Drone",
        gruppe: "Drone & Generativ",
        hinweis: "Läuft frei mit oder ohne MIDI: Quinten-Drone, Slew-Drift & Auto-Pan",
    },
    ModularWerksPresetInfo {
        name: "Krell Self-Patch",
        kurz: "Krell Patch",
        gruppe: "Drone & Generativ",
        hinweis: "Selbstspielend ohne MIDI: Loop-ADSR + S&H-Melodie + SVF-Modulation",
    },
];

fn set(e: &mut ModularEinstellung, id: u32, p: usize, v: f64) {
    if let Some(m) = e.modul_mut(id) {
        m.setzen(p, v);
    }
}

/// Klassischer spielbarer Startpatch (`Init Patch`).
pub fn init_patch() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "Init Patch".to_string();
    e.stimmen = ModularStimmen::Vier;

    // Reihe 0: Audio-Hauptpfad
    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let vcf = e.modul_hinzufuegen(ModulArt::LadderVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    // Reihe 1: Modulation & Scope
    let adsr = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let lfo = e.modul_hinzufuegen(ModulArt::Lfo, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, vcf, 0, 1800.0);
    set(&mut e, vcf, 1, 0.25);
    set(&mut e, vcf, 2, 0.15);
    set(&mut e, vcf, 3, 0.65);
    set(&mut e, vcf, 4, 2.2);
    set(&mut e, adsr, 0, 6.0);
    set(&mut e, adsr, 1, 320.0);
    set(&mut e, adsr, 2, 0.65);
    set(&mut e, adsr, 3, 280.0);
    set(&mut e, lfo, 0, 3.2);

    // Pitch & Gate
    e.kabel_verbinden(midi, 0, vco, 0);
    e.kabel_verbinden(midi, 0, vcf, 1);
    e.kabel_verbinden(midi, 1, adsr, 0);
    e.kabel_verbinden(midi, 2, adsr, 1);
    // Audio: VCO Säge -> Ladder -> VCA -> Scope -> Stereo-Out
    e.kabel_verbinden(vco, 2, vcf, 0);
    e.kabel_verbinden(vcf, 0, vca, 0);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(scope, 0, out, 0);
    // Modulation: ADSR -> VCA & Ladder CV2, ADSR -> Scope Y
    e.kabel_verbinden(adsr, 0, vca, 1);
    e.kabel_verbinden(adsr, 0, vcf, 2);
    e.kabel_verbinden(adsr, 0, scope, 1);
    e
}

fn east_coast_bass() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "East-Coast Bass".to_string();
    e.stimmen = ModularStimmen::Mono;

    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vco1 = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let vco2 = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let mix = e.modul_hinzufuegen(ModulArt::Mixer4, 0).unwrap();
    let vcf = e.modul_hinzufuegen(ModulArt::LadderVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let adsr_f = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let adsr_a = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, midi, 1, -1.0); // -1 Oktave
    set(&mut e, midi, 2, 18.0); // subtiles Glide
    set(&mut e, vco1, 1, -6.0);
    set(&mut e, vco2, 1, 7.0);
    set(&mut e, mix, 0, 0.72);
    set(&mut e, mix, 1, 0.65);
    set(&mut e, mix, 2, 0.55); // Sub-Oktave
    set(&mut e, vcf, 0, 260.0);
    set(&mut e, vcf, 1, 0.42);
    set(&mut e, vcf, 2, 0.45);
    set(&mut e, vcf, 3, 0.5);
    set(&mut e, vcf, 4, 3.8);
    set(&mut e, vcf, 5, 0.55);
    set(&mut e, adsr_f, 0, 2.0);
    set(&mut e, adsr_f, 1, 190.0);
    set(&mut e, adsr_f, 2, 0.12);
    set(&mut e, adsr_f, 3, 140.0);
    set(&mut e, adsr_a, 0, 1.5);
    set(&mut e, adsr_a, 1, 320.0);
    set(&mut e, adsr_a, 2, 0.75);
    set(&mut e, adsr_a, 3, 120.0);
    set(&mut e, vca, 6, 0.3);
    set(&mut e, out, 0, -4.0);
    set(&mut e, out, 2, 0.35);

    e.kabel_verbinden(midi, 0, vco1, 0);
    e.kabel_verbinden(midi, 0, vco2, 0);
    e.kabel_verbinden(midi, 0, vcf, 1);
    e.kabel_verbinden(midi, 1, adsr_f, 0);
    e.kabel_verbinden(midi, 2, adsr_f, 1);
    e.kabel_verbinden(midi, 1, adsr_a, 0);
    e.kabel_verbinden(midi, 2, adsr_a, 1);

    e.kabel_verbinden(vco1, 2, mix, 0);
    e.kabel_verbinden(vco2, 3, mix, 1);
    e.kabel_verbinden(vco1, 4, mix, 2);
    e.kabel_verbinden(mix, 0, vcf, 0);
    e.kabel_verbinden(vcf, 0, vca, 0);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(scope, 0, out, 0);
    e.kabel_verbinden(adsr_f, 0, vcf, 2);
    e.kabel_verbinden(adsr_f, 0, scope, 1);
    e.kabel_verbinden(adsr_a, 0, vca, 1);
    e
}

fn acid_303() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "Acid 303 Squelch".to_string();
    e.stimmen = ModularStimmen::Mono;

    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let vcf = e.modul_hinzufuegen(ModulArt::LadderVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let adsr_f = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let adsr_a = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, midi, 1, -1.0);
    set(&mut e, midi, 2, 55.0);
    set(&mut e, midi, 3, 0.0); // Legato-Slide!
    set(&mut e, vcf, 0, 240.0);
    set(&mut e, vcf, 1, 0.88);
    set(&mut e, vcf, 2, 0.65);
    set(&mut e, vcf, 3, 0.75);
    set(&mut e, vcf, 4, 4.4);
    set(&mut e, vcf, 5, 0.2);
    set(&mut e, adsr_f, 0, 1.0);
    set(&mut e, adsr_f, 1, 145.0);
    set(&mut e, adsr_f, 2, 0.05);
    set(&mut e, adsr_f, 3, 120.0);
    set(&mut e, adsr_a, 0, 1.0);
    set(&mut e, adsr_a, 1, 220.0);
    set(&mut e, adsr_a, 2, 0.6);
    set(&mut e, adsr_a, 3, 80.0);
    set(&mut e, out, 0, -5.0);
    set(&mut e, out, 2, 0.55);

    e.kabel_verbinden(midi, 0, vco, 0);
    e.kabel_verbinden(midi, 0, vcf, 1);
    e.kabel_verbinden(midi, 1, adsr_f, 0);
    e.kabel_verbinden(midi, 2, adsr_f, 1);
    e.kabel_verbinden(midi, 1, adsr_a, 0);
    e.kabel_verbinden(vco, 2, vcf, 0);
    e.kabel_verbinden(vcf, 0, vca, 0);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(scope, 0, out, 0);
    e.kabel_verbinden(adsr_f, 0, vcf, 2);
    e.kabel_verbinden(adsr_f, 0, scope, 1);
    e.kabel_verbinden(adsr_a, 0, vca, 1);
    e
}

fn sub_bass_monolith() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "Sub-Bass Monolith".to_string();
    e.stimmen = ModularStimmen::Mono;

    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let mix = e.modul_hinzufuegen(ModulArt::Mixer4, 0).unwrap();
    let vcf = e.modul_hinzufuegen(ModulArt::LadderVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();
    let adsr = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, midi, 1, -1.0);
    set(&mut e, midi, 2, 25.0);
    set(&mut e, vco, 7, 0.05);
    set(&mut e, mix, 0, 0.85);
    set(&mut e, mix, 1, 0.55);
    set(&mut e, vcf, 0, 190.0);
    set(&mut e, vcf, 1, 0.15);
    set(&mut e, vcf, 2, 0.35);
    set(&mut e, vcf, 3, 1.0);
    set(&mut e, vcf, 4, 1.2);
    set(&mut e, adsr, 0, 4.0);
    set(&mut e, adsr, 1, 350.0);
    set(&mut e, adsr, 2, 0.85);
    set(&mut e, adsr, 3, 180.0);
    set(&mut e, out, 0, -3.0);

    e.kabel_verbinden(midi, 0, vco, 0);
    e.kabel_verbinden(midi, 0, vcf, 1);
    e.kabel_verbinden(midi, 1, adsr, 0);
    e.kabel_verbinden(vco, 0, mix, 0);
    e.kabel_verbinden(vco, 4, mix, 1);
    e.kabel_verbinden(mix, 0, vcf, 0);
    e.kabel_verbinden(vcf, 0, vca, 0);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(scope, 0, out, 0);
    e.kabel_verbinden(adsr, 0, vca, 1);
    e.kabel_verbinden(adsr, 0, vcf, 2);
    e
}

fn sync_lead() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "Sync Lead".to_string();
    e.stimmen = ModularStimmen::Mono;

    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let master = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let slave = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let svf = e.modul_hinzufuegen(ModulArt::SvfVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let adsr = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let lfo = e.modul_hinzufuegen(ModulArt::Lfo, 1).unwrap();
    let mix_cv = e.modul_hinzufuegen(ModulArt::Mixer4, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, midi, 2, 35.0);
    set(&mut e, slave, 0, 7.0); // Slave +7 Halbtöne Start
    set(&mut e, slave, 4, 0.65); // Exp-FM für Sync-Sweep!
    set(&mut e, svf, 0, 4200.0);
    set(&mut e, svf, 1, 0.35);
    set(&mut e, svf, 3, 1.5);
    set(&mut e, adsr, 0, 12.0);
    set(&mut e, adsr, 1, 480.0);
    set(&mut e, adsr, 2, 0.35);
    set(&mut e, adsr, 3, 240.0);
    set(&mut e, lfo, 0, 5.2);
    set(&mut e, mix_cv, 0, 0.85);
    set(&mut e, mix_cv, 1, 0.18);

    e.kabel_verbinden(midi, 0, master, 0);
    e.kabel_verbinden(midi, 0, slave, 0);
    e.kabel_verbinden(midi, 1, adsr, 0);
    e.kabel_verbinden(midi, 2, adsr, 1);
    // Hard-Sync: Master Säge -> Slave Sync
    e.kabel_verbinden(master, 2, slave, 4);
    // Sync-Pitch-Sweep: ADSR + LFO -> Mixer -> Slave ExpFM
    e.kabel_verbinden(adsr, 0, mix_cv, 0);
    e.kabel_verbinden(lfo, 0, mix_cv, 1);
    e.kabel_verbinden(mix_cv, 0, slave, 2);
    // Audio
    e.kabel_verbinden(slave, 2, svf, 0);
    e.kabel_verbinden(svf, 0, vca, 0);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(scope, 0, out, 0);
    e.kabel_verbinden(adsr, 0, vca, 1);
    e.kabel_verbinden(adsr, 0, svf, 2);
    e.kabel_verbinden(master, 2, scope, 1);
    e
}

fn pwm_mono_lead() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "PWM Mono Lead".to_string();
    e.stimmen = ModularStimmen::Mono;

    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let mix = e.modul_hinzufuegen(ModulArt::Mixer4, 0).unwrap();
    let vcf = e.modul_hinzufuegen(ModulArt::LadderVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let adsr = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let lfo = e.modul_hinzufuegen(ModulArt::Lfo, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, midi, 2, 28.0);
    set(&mut e, vco, 2, 0.5);
    set(&mut e, vco, 5, 0.72); // kräftige PWM!
    set(&mut e, mix, 0, 0.8);
    set(&mut e, mix, 1, 0.35);
    set(&mut e, vcf, 0, 1400.0);
    set(&mut e, vcf, 1, 0.45);
    set(&mut e, vcf, 2, 0.25);
    set(&mut e, vcf, 4, 2.5);
    set(&mut e, lfo, 0, 1.8);
    set(&mut e, adsr, 0, 5.0);
    set(&mut e, adsr, 1, 350.0);
    set(&mut e, adsr, 2, 0.7);
    set(&mut e, adsr, 3, 220.0);

    e.kabel_verbinden(midi, 0, vco, 0);
    e.kabel_verbinden(midi, 0, vcf, 1);
    e.kabel_verbinden(midi, 1, adsr, 0);
    e.kabel_verbinden(lfo, 0, vco, 3); // PWM
    e.kabel_verbinden(vco, 3, mix, 0);
    e.kabel_verbinden(vco, 4, mix, 1);
    e.kabel_verbinden(mix, 0, vcf, 0);
    e.kabel_verbinden(vcf, 0, vca, 0);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(scope, 0, out, 0);
    e.kabel_verbinden(adsr, 0, vca, 1);
    e.kabel_verbinden(adsr, 0, vcf, 2);
    e.kabel_verbinden(lfo, 0, scope, 1);
    e
}

fn svf_vocal_lead() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "SVF Vocal Lead".to_string();
    e.stimmen = ModularStimmen::Mono;

    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let svf = e.modul_hinzufuegen(ModulArt::SvfVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let adsr = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let lfo = e.modul_hinzufuegen(ModulArt::Lfo, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, midi, 2, 40.0);
    set(&mut e, vco, 4, 0.03); // subtiles Vibrato
    set(&mut e, svf, 0, 950.0);
    set(&mut e, svf, 1, 0.72);
    set(&mut e, svf, 2, 0.9);
    set(&mut e, svf, 3, 2.0);
    set(&mut e, svf, 4, 0.35);
    set(&mut e, lfo, 0, 5.6);
    set(&mut e, adsr, 0, 14.0);
    set(&mut e, adsr, 1, 400.0);
    set(&mut e, adsr, 2, 0.65);
    set(&mut e, adsr, 3, 250.0);

    e.kabel_verbinden(midi, 0, vco, 0);
    e.kabel_verbinden(midi, 0, svf, 1);
    e.kabel_verbinden(midi, 1, adsr, 0);
    e.kabel_verbinden(lfo, 0, vco, 2);
    e.kabel_verbinden(vco, 2, svf, 0);
    e.kabel_verbinden(svf, 1, vca, 0); // Bandpass!
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(scope, 0, out, 0);
    e.kabel_verbinden(adsr, 0, vca, 1);
    e.kabel_verbinden(adsr, 0, svf, 2);
    e
}

fn warmer_poly_pad() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "Warmer Poly-Pad".to_string();
    e.stimmen = ModularStimmen::Sechs;

    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vco1 = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let vco2 = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let mix = e.modul_hinzufuegen(ModulArt::Mixer4, 0).unwrap();
    let vcf = e.modul_hinzufuegen(ModulArt::LadderVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let adsr_f = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let adsr_a = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let lfo = e.modul_hinzufuegen(ModulArt::Lfo, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, vco1, 1, -9.0);
    set(&mut e, vco1, 5, 0.55);
    set(&mut e, vco1, 7, 0.35);
    set(&mut e, vco2, 1, 9.0);
    set(&mut e, vco2, 7, 0.35);
    set(&mut e, mix, 0, 0.55);
    set(&mut e, mix, 1, 0.55);
    set(&mut e, vcf, 0, 480.0);
    set(&mut e, vcf, 1, 0.32);
    set(&mut e, vcf, 2, 0.2);
    set(&mut e, vcf, 3, 0.7);
    set(&mut e, vcf, 4, 2.8);
    set(&mut e, adsr_f, 0, 420.0);
    set(&mut e, adsr_f, 1, 1400.0);
    set(&mut e, adsr_f, 2, 0.55);
    set(&mut e, adsr_f, 3, 1200.0);
    set(&mut e, adsr_a, 0, 380.0);
    set(&mut e, adsr_a, 1, 900.0);
    set(&mut e, adsr_a, 2, 0.8);
    set(&mut e, adsr_a, 3, 1400.0);
    set(&mut e, lfo, 0, 0.45);
    set(&mut e, out, 0, -6.0);

    e.kabel_verbinden(midi, 0, vco1, 0);
    e.kabel_verbinden(midi, 0, vco2, 0);
    e.kabel_verbinden(midi, 0, vcf, 1);
    e.kabel_verbinden(midi, 1, adsr_f, 0);
    e.kabel_verbinden(midi, 1, adsr_a, 0);
    e.kabel_verbinden(lfo, 0, vco1, 3); // PWM
    e.kabel_verbinden(vco1, 3, mix, 0);
    e.kabel_verbinden(vco2, 2, mix, 1);
    e.kabel_verbinden(mix, 0, vcf, 0);
    e.kabel_verbinden(vcf, 0, vca, 0);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(scope, 0, out, 0);
    e.kabel_verbinden(adsr_f, 0, vcf, 2);
    e.kabel_verbinden(adsr_a, 0, vca, 1);
    e.kabel_verbinden(lfo, 0, out, 2); // leichtes Stereo-Schweben
    e
}

fn svf_glass_pad() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "SVF Glass Pad".to_string();
    e.stimmen = ModularStimmen::Sechs;

    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let svf = e.modul_hinzufuegen(ModulArt::SvfVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let adsr = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let lfo = e.modul_hinzufuegen(ModulArt::Lfo, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, vco, 7, 0.25);
    set(&mut e, svf, 0, 1200.0);
    set(&mut e, svf, 1, 0.52);
    set(&mut e, svf, 2, 1.2);
    set(&mut e, svf, 3, 2.0);
    set(&mut e, vca, 5, 1.0); // Stereo-gekoppelt!
    set(&mut e, adsr, 0, 500.0);
    set(&mut e, adsr, 1, 1200.0);
    set(&mut e, adsr, 2, 0.72);
    set(&mut e, adsr, 3, 1500.0);
    set(&mut e, lfo, 0, 0.35);
    set(&mut e, scope, 0, 1.0); // X/Y Lissajous!

    e.kabel_verbinden(midi, 0, vco, 0);
    e.kabel_verbinden(midi, 1, adsr, 0);
    e.kabel_verbinden(vco, 2, svf, 0);
    e.kabel_verbinden(lfo, 0, svf, 1);
    e.kabel_verbinden(adsr, 0, svf, 2);
    // Stereo-Split: LP -> VCA 1 -> L, BP -> VCA 2 -> R
    e.kabel_verbinden(svf, 0, vca, 0);
    e.kabel_verbinden(svf, 1, vca, 2);
    e.kabel_verbinden(adsr, 0, vca, 1);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(vca, 1, scope, 1);
    e.kabel_verbinden(scope, 0, out, 0);
    e.kabel_verbinden(scope, 1, out, 1);
    e
}

fn brass_stab() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "Brass Stab".to_string();
    e.stimmen = ModularStimmen::Vier;

    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vco1 = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let vco2 = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let mix = e.modul_hinzufuegen(ModulArt::Mixer4, 0).unwrap();
    let vcf = e.modul_hinzufuegen(ModulArt::LadderVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let adsr_f = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let adsr_a = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, vco1, 1, -7.0);
    set(&mut e, vco2, 1, 7.0);
    set(&mut e, mix, 0, 0.65);
    set(&mut e, mix, 1, 0.65);
    set(&mut e, vcf, 0, 520.0);
    set(&mut e, vcf, 1, 0.3);
    set(&mut e, vcf, 2, 0.3);
    set(&mut e, vcf, 3, 0.8);
    set(&mut e, vcf, 4, 3.4);
    set(&mut e, adsr_f, 0, 55.0);
    set(&mut e, adsr_f, 1, 420.0);
    set(&mut e, adsr_f, 2, 0.45);
    set(&mut e, adsr_f, 3, 280.0);
    set(&mut e, adsr_a, 0, 18.0);
    set(&mut e, adsr_a, 1, 350.0);
    set(&mut e, adsr_a, 2, 0.78);
    set(&mut e, adsr_a, 3, 260.0);

    e.kabel_verbinden(midi, 0, vco1, 0);
    e.kabel_verbinden(midi, 0, vco2, 0);
    e.kabel_verbinden(midi, 0, vcf, 1);
    e.kabel_verbinden(midi, 1, adsr_f, 0);
    e.kabel_verbinden(midi, 1, adsr_a, 0);
    e.kabel_verbinden(vco1, 2, mix, 0);
    e.kabel_verbinden(vco2, 2, mix, 1);
    e.kabel_verbinden(mix, 0, vcf, 0);
    e.kabel_verbinden(vcf, 0, vca, 0);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(scope, 0, out, 0);
    e.kabel_verbinden(adsr_f, 0, vcf, 2);
    e.kabel_verbinden(adsr_a, 0, vca, 1);
    e
}

fn tzfm_bell() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "Thru-Zero FM Bell".to_string();
    e.stimmen = ModularStimmen::Sechs;

    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let mod_vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let car_vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let adsr_mod = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let adsr_amp = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    // Modulator 3:1 (+19 st) für metallisch-glockiges Spektrum
    set(&mut e, mod_vco, 0, 19.0);
    set(&mut e, mod_vco, 1, 2.0);
    set(&mut e, mod_vco, 7, 0.05);
    set(&mut e, car_vco, 3, 0.72); // TZFM-Tiefe!
    set(&mut e, car_vco, 6, 1.0); // Thru-Zero-Modus!
    set(&mut e, car_vco, 7, 0.05);
    set(&mut e, adsr_mod, 0, 1.0);
    set(&mut e, adsr_mod, 1, 650.0);
    set(&mut e, adsr_mod, 2, 0.06);
    set(&mut e, adsr_mod, 3, 500.0);
    set(&mut e, adsr_amp, 0, 1.5);
    set(&mut e, adsr_amp, 1, 1400.0);
    set(&mut e, adsr_amp, 2, 0.0);
    set(&mut e, adsr_amp, 3, 1200.0);

    e.kabel_verbinden(midi, 0, mod_vco, 0);
    e.kabel_verbinden(midi, 0, car_vco, 0);
    e.kabel_verbinden(midi, 1, adsr_mod, 0);
    e.kabel_verbinden(midi, 2, adsr_mod, 1);
    e.kabel_verbinden(midi, 1, adsr_amp, 0);
    e.kabel_verbinden(midi, 2, adsr_amp, 1);
    // Modulator Sinus -> VCA Ch1 (Mod-Index) -> Carrier TZFM
    e.kabel_verbinden(mod_vco, 0, vca, 0);
    e.kabel_verbinden(adsr_mod, 0, vca, 1);
    e.kabel_verbinden(vca, 0, car_vco, 1);
    // Carrier Sinus -> VCA Ch2 (Amp) -> Scope -> Out
    e.kabel_verbinden(car_vco, 0, vca, 2);
    e.kabel_verbinden(adsr_amp, 0, vca, 3);
    e.kabel_verbinden(vca, 1, scope, 0);
    e.kabel_verbinden(vca, 0, scope, 1);
    e.kabel_verbinden(scope, 0, out, 0);
    e
}

fn analog_pluck() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "Analog Pluck".to_string();
    e.stimmen = ModularStimmen::Sechs;

    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let mix = e.modul_hinzufuegen(ModulArt::Mixer4, 0).unwrap();
    let vcf = e.modul_hinzufuegen(ModulArt::LadderVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let adsr_f = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let adsr_a = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, vco, 2, 0.32);
    set(&mut e, mix, 0, 0.65);
    set(&mut e, mix, 1, 0.55);
    set(&mut e, vcf, 0, 320.0);
    set(&mut e, vcf, 1, 0.35);
    set(&mut e, vcf, 3, 1.5); // Velocity auf Cutoff!
    set(&mut e, vcf, 4, 4.0);
    set(&mut e, adsr_f, 0, 0.8);
    set(&mut e, adsr_f, 1, 140.0);
    set(&mut e, adsr_f, 2, 0.04);
    set(&mut e, adsr_f, 3, 180.0);
    set(&mut e, adsr_a, 0, 1.0);
    set(&mut e, adsr_a, 1, 340.0);
    set(&mut e, adsr_a, 2, 0.08);
    set(&mut e, adsr_a, 3, 280.0);

    e.kabel_verbinden(midi, 0, vco, 0);
    e.kabel_verbinden(midi, 3, vcf, 1); // Velocity -> Cutoff CV1
    e.kabel_verbinden(midi, 1, adsr_f, 0);
    e.kabel_verbinden(midi, 2, adsr_f, 1);
    e.kabel_verbinden(midi, 1, adsr_a, 0);
    e.kabel_verbinden(midi, 2, adsr_a, 1);
    e.kabel_verbinden(vco, 2, mix, 0);
    e.kabel_verbinden(vco, 3, mix, 1);
    e.kabel_verbinden(mix, 0, vcf, 0);
    e.kabel_verbinden(vcf, 0, vca, 0);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(scope, 0, out, 0);
    e.kabel_verbinden(adsr_f, 0, vcf, 2);
    e.kabel_verbinden(adsr_a, 0, vca, 1);
    e
}

fn dub_chord() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "Dub Chord".to_string();
    e.stimmen = ModularStimmen::Vier;

    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vco1 = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let vco2 = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let mix = e.modul_hinzufuegen(ModulArt::Mixer4, 0).unwrap();
    let svf = e.modul_hinzufuegen(ModulArt::SvfVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let adsr = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let lfo = e.modul_hinzufuegen(ModulArt::Lfo, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, vco2, 0, 7.0); // Quinte
    set(&mut e, vco2, 1, -5.0);
    set(&mut e, mix, 0, 0.65);
    set(&mut e, mix, 1, 0.55);
    set(&mut e, svf, 0, 420.0);
    set(&mut e, svf, 1, 0.62);
    set(&mut e, svf, 2, 0.6);
    set(&mut e, svf, 3, 3.2);
    set(&mut e, vca, 5, 1.0); // Stereo-Link
    set(&mut e, adsr, 0, 4.0);
    set(&mut e, adsr, 1, 260.0);
    set(&mut e, adsr, 2, 0.08);
    set(&mut e, adsr, 3, 450.0);
    set(&mut e, lfo, 0, 0.5);

    e.kabel_verbinden(midi, 0, vco1, 0);
    e.kabel_verbinden(midi, 0, vco2, 0);
    e.kabel_verbinden(midi, 1, adsr, 0);
    e.kabel_verbinden(vco1, 2, mix, 0);
    e.kabel_verbinden(vco2, 1, mix, 1);
    e.kabel_verbinden(mix, 0, svf, 0);
    e.kabel_verbinden(lfo, 0, svf, 1);
    e.kabel_verbinden(adsr, 0, svf, 2);
    e.kabel_verbinden(svf, 0, vca, 0); // LP links
    e.kabel_verbinden(svf, 1, vca, 2); // BP rechts
    e.kabel_verbinden(adsr, 0, vca, 1);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(vca, 1, scope, 1);
    e.kabel_verbinden(scope, 0, out, 0);
    e.kabel_verbinden(scope, 1, out, 1);
    e
}

fn self_osc_kick() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "Self-Osc Kick".to_string();
    e.stimmen = ModularStimmen::Mono;

    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vcf = e.modul_hinzufuegen(ModulArt::LadderVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let adsr_p = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let adsr_a = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    // Ladder bei ~48 Hz in voller Selbstoszillation!
    set(&mut e, vcf, 0, 48.0);
    set(&mut e, vcf, 1, 1.05);
    set(&mut e, vcf, 2, 0.35);
    set(&mut e, vcf, 3, 3.6); // Pitch-Drop von ~580 Hz auf 48 Hz
    set(&mut e, vcf, 5, 0.6);
    set(&mut e, adsr_p, 0, 0.5);
    set(&mut e, adsr_p, 1, 42.0);
    set(&mut e, adsr_p, 2, 0.0);
    set(&mut e, adsr_p, 3, 40.0);
    set(&mut e, adsr_a, 0, 0.6);
    set(&mut e, adsr_a, 1, 240.0);
    set(&mut e, adsr_a, 2, 0.0);
    set(&mut e, adsr_a, 3, 180.0);
    set(&mut e, out, 0, -2.0);
    set(&mut e, out, 2, 0.4);

    // Trigger pingt den selbstoszillierenden Ladder an!
    e.kabel_verbinden(midi, 2, vcf, 0);
    e.kabel_verbinden(midi, 1, adsr_p, 0);
    e.kabel_verbinden(midi, 2, adsr_p, 1);
    e.kabel_verbinden(midi, 1, adsr_a, 0);
    e.kabel_verbinden(midi, 2, adsr_a, 1);
    e.kabel_verbinden(adsr_p, 0, vcf, 1);
    e.kabel_verbinden(vcf, 0, vca, 0);
    e.kabel_verbinden(adsr_a, 0, vca, 1);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(adsr_p, 0, scope, 1);
    e.kabel_verbinden(scope, 0, out, 0);
    e
}

fn sh_scifi() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "S&H Sci-Fi Computer".to_string();
    e.stimmen = ModularStimmen::Mono;

    let noise = e.modul_hinzufuegen(ModulArt::NoiseShSlew, 0).unwrap();
    let vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let svf = e.modul_hinzufuegen(ModulArt::SvfVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let lfo = e.modul_hinzufuegen(ModulArt::Lfo, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, noise, 0, 8.5); // flinker S&H-Takt
    set(&mut e, noise, 1, 18.0);
    set(&mut e, noise, 2, 22.0);
    set(&mut e, vco, 0, 5.0);
    set(&mut e, svf, 0, 1400.0);
    set(&mut e, svf, 1, 0.78);
    set(&mut e, svf, 2, 2.2);
    set(&mut e, svf, 3, 1.5);
    set(&mut e, vca, 1, 0.65); // Offset offen: läuft direkt!
    set(&mut e, vca, 0, 0.35);
    set(&mut e, lfo, 0, 2.2);
    set(&mut e, lfo, 5, 1.0); // Unipolar
    set(&mut e, out, 0, -7.0);

    e.kabel_verbinden(noise, 2, vco, 0); // gestufter S&H -> Pitch
    e.kabel_verbinden(noise, 3, svf, 1); // geglätteter Slew -> Filter
    e.kabel_verbinden(lfo, 0, svf, 2);
    e.kabel_verbinden(vco, 3, svf, 0);
    e.kabel_verbinden(svf, 1, vca, 0); // Bandpass
    e.kabel_verbinden(lfo, 0, vca, 1);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(noise, 2, scope, 1);
    e.kabel_verbinden(scope, 0, out, 0);
    e.kabel_verbinden(noise, 3, out, 2); // Random Pan
    e
}

fn feedback_monster() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "Feedback Monster".to_string();
    e.stimmen = ModularStimmen::Mono;

    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let vcf = e.modul_hinzufuegen(ModulArt::LadderVcf, 0).unwrap();
    let mix = e.modul_hinzufuegen(ModulArt::Mixer4, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let adsr = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, midi, 1, -1.0);
    set(&mut e, vco, 4, 0.38); // Feedback-ExpFM!
    set(&mut e, vcf, 0, 920.0);
    set(&mut e, vcf, 1, 0.72);
    set(&mut e, vcf, 2, 0.65);
    set(&mut e, vcf, 3, 2.2);
    set(&mut e, vcf, 4, 1.4); // Audio-Rate Feedback in Cutoff!
    set(&mut e, mix, 0, 0.85);
    set(&mut e, mix, 1, 0.45);
    set(&mut e, adsr, 0, 5.0);
    set(&mut e, adsr, 1, 420.0);
    set(&mut e, adsr, 2, 0.65);
    set(&mut e, adsr, 3, 280.0);
    set(&mut e, out, 0, -6.0);
    set(&mut e, out, 2, 0.45);

    e.kabel_verbinden(midi, 0, vco, 0);
    e.kabel_verbinden(midi, 1, adsr, 0);
    e.kabel_verbinden(vco, 2, vcf, 0);
    e.kabel_verbinden(adsr, 0, vcf, 1);
    e.kabel_verbinden(vcf, 0, mix, 0);
    e.kabel_verbinden(vco, 4, mix, 1);
    // ECHTE 1-Sample-Feedback-Schleifen!
    e.kabel_verbinden(mix, 0, vco, 2); // Mixer -> VCO ExpFM
    e.kabel_verbinden(vcf, 0, vcf, 2); // Self-Filter-FM!
    // Ausgang
    e.kabel_verbinden(mix, 0, vca, 0);
    e.kabel_verbinden(adsr, 0, vca, 1);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(vcf, 0, scope, 1);
    e.kabel_verbinden(scope, 0, out, 0);
    e
}

fn ambient_drone() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "Ambient Drone".to_string();
    e.stimmen = ModularStimmen::Mono;

    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vco1 = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let vco2 = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let mix = e.modul_hinzufuegen(ModulArt::Mixer4, 0).unwrap();
    let vcf = e.modul_hinzufuegen(ModulArt::LadderVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let lfo1 = e.modul_hinzufuegen(ModulArt::Lfo, 1).unwrap();
    let lfo2 = e.modul_hinzufuegen(ModulArt::Lfo, 1).unwrap();
    let noise = e.modul_hinzufuegen(ModulArt::NoiseShSlew, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, midi, 1, -1.0);
    set(&mut e, vco1, 0, -12.0);
    set(&mut e, vco1, 7, 0.45);
    set(&mut e, vco2, 0, -5.0); // Quinte über Bass-Grundton
    set(&mut e, vco2, 1, 6.0);
    set(&mut e, vco2, 5, 0.45);
    set(&mut e, vco2, 7, 0.45);
    set(&mut e, mix, 0, 0.6);
    set(&mut e, mix, 1, 0.5);
    set(&mut e, mix, 2, 0.35); // Sub
    set(&mut e, mix, 3, 0.08); // Hauch Rosa Rauschen
    set(&mut e, vcf, 0, 520.0);
    set(&mut e, vcf, 1, 0.48);
    set(&mut e, vcf, 2, 0.25);
    set(&mut e, vcf, 3, 1.4);
    set(&mut e, vcf, 4, 1.1);
    set(&mut e, vca, 1, 0.72); // Offset offen → klingt auch ohne MIDI!
    set(&mut e, vca, 0, 0.2);
    set(&mut e, lfo1, 0, 0.14);
    set(&mut e, lfo2, 0, 0.23);
    set(&mut e, noise, 0, 0.35);
    set(&mut e, noise, 1, 1400.0);
    set(&mut e, noise, 2, 1600.0);
    set(&mut e, out, 0, -6.0);

    e.kabel_verbinden(midi, 0, vco1, 0);
    e.kabel_verbinden(midi, 0, vco2, 0);
    e.kabel_verbinden(vco1, 2, mix, 0);
    e.kabel_verbinden(vco2, 3, mix, 1);
    e.kabel_verbinden(vco1, 4, mix, 2);
    e.kabel_verbinden(noise, 1, mix, 3);
    e.kabel_verbinden(mix, 0, vcf, 0);
    e.kabel_verbinden(lfo1, 0, vcf, 1);
    e.kabel_verbinden(noise, 3, vcf, 2);
    e.kabel_verbinden(lfo2, 0, vco2, 3);
    e.kabel_verbinden(vcf, 0, vca, 0);
    e.kabel_verbinden(lfo1, 0, vca, 1);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(lfo1, 0, scope, 1);
    e.kabel_verbinden(scope, 0, out, 0);
    e.kabel_verbinden(lfo2, 0, out, 2); // Auto-Pan
    e
}

fn krell_self_patch() -> ModularEinstellung {
    let mut e = ModularEinstellung::leer();
    e.preset_name = "Krell Self-Patch".to_string();
    e.stimmen = ModularStimmen::Mono;

    let noise = e.modul_hinzufuegen(ModulArt::NoiseShSlew, 0).unwrap();
    let vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let svf = e.modul_hinzufuegen(ModulArt::SvfVcf, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();

    let adsr = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let lfo = e.modul_hinzufuegen(ModulArt::Lfo, 1).unwrap();
    let scope = e.modul_hinzufuegen(ModulArt::MiniScope, 1).unwrap();

    set(&mut e, lfo, 0, 1.6);
    set(&mut e, lfo, 4, 0.8);
    set(&mut e, noise, 0, 1.8);
    set(&mut e, noise, 1, 80.0);
    set(&mut e, noise, 2, 120.0);
    set(&mut e, adsr, 0, 45.0);
    set(&mut e, adsr, 1, 340.0);
    set(&mut e, adsr, 2, 0.0);
    set(&mut e, adsr, 3, 280.0);
    set(&mut e, adsr, 5, 1.0); // Loop-Modus an → selbstspielend!
    set(&mut e, svf, 0, 750.0);
    set(&mut e, svf, 1, 0.58);
    set(&mut e, svf, 2, 1.8);
    set(&mut e, svf, 3, 2.8);
    set(&mut e, out, 0, -6.0);

    // LFO Clock taktet S&H; S&H moduliert VCO Pitch, LFO Rate & Pan; Loop-ADSR öffnet VCA & Filter
    e.kabel_verbinden(lfo, 1, noise, 1);
    e.kabel_verbinden(noise, 2, vco, 0);
    e.kabel_verbinden(noise, 3, lfo, 0);
    e.kabel_verbinden(noise, 3, svf, 1);
    e.kabel_verbinden(adsr, 0, svf, 2);
    e.kabel_verbinden(adsr, 0, vca, 1);
    e.kabel_verbinden(vco, 1, svf, 0); // Dreieck
    e.kabel_verbinden(svf, 0, vca, 0);
    e.kabel_verbinden(vca, 0, scope, 0);
    e.kabel_verbinden(adsr, 0, scope, 1);
    e.kabel_verbinden(scope, 0, out, 0);
    e.kabel_verbinden(noise, 2, out, 2);
    e
}

/// Lädt eines der 18 Werks-Presets nach exaktem Namen.
pub fn modular_werks_preset(name: &str) -> Option<ModularEinstellung> {
    match name {
        "Init Patch" => Some(init_patch()),
        "East-Coast Bass" => Some(east_coast_bass()),
        "Acid 303 Squelch" => Some(acid_303()),
        "Sub-Bass Monolith" => Some(sub_bass_monolith()),
        "Sync Lead" => Some(sync_lead()),
        "PWM Mono Lead" => Some(pwm_mono_lead()),
        "SVF Vocal Lead" => Some(svf_vocal_lead()),
        "Warmer Poly-Pad" => Some(warmer_poly_pad()),
        "SVF Glass Pad" => Some(svf_glass_pad()),
        "Brass Stab" => Some(brass_stab()),
        "Thru-Zero FM Bell" => Some(tzfm_bell()),
        "Analog Pluck" => Some(analog_pluck()),
        "Dub Chord" => Some(dub_chord()),
        "Self-Osc Kick" => Some(self_osc_kick()),
        "S&H Sci-Fi Computer" => Some(sh_scifi()),
        "Feedback Monster" => Some(feedback_monster()),
        "Ambient Drone" => Some(ambient_drone()),
        "Krell Self-Patch" => Some(krell_self_patch()),
        _ => None,
    }
}
