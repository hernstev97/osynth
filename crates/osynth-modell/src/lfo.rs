//! OSYNTH LFO-Tool (OSY-112): tempo-synchroner Kurvenformer, Trance-Gate, Sidechain-Pumper,
//! Filter- und Pan-Modulator nach dem Vorbild von Xfer LFO Tool.
//!
//! Reine Daten, Kurvenauswertung und Werks-Presets – kein I/O, keine Oberfläche.
//! Die Kurvenauswertung [`lfo_kurve_wert`] ist allokationsfrei und wird identisch in
//! `osynth-geraete` (Audio-Thread) und `osynth` (Kurveneditor) benutzt.
use crate::geraete::{ParamBereich, ParamEinheit};
use serde::{Deserialize, Serialize};

/// `Plugin::plugin_id` des LFO-Tools (OSY-112).
pub const LFO_KENNUNG: &str = "osynth.lfo-tool";
/// Anzeigename des LFO-Tools.
pub const LFO_NAME: &str = "LFO-Tool";
/// Höchstzahl der Stützpunkte einer LFO-Kurve (feste Obergrenze für Zero-Alloc im Audio-Thread).
pub const LFO_MAX_PUNKTE: usize = 64;

fn ist_null(x: &f64) -> bool {
    *x == 0.0
}

fn ist_eins(x: &f64) -> bool {
    *x == 1.0
}

fn eins() -> f64 {
    1.0
}

fn wahr() -> bool {
    true
}

fn ist_wahr(b: &bool) -> bool {
    *b
}

fn ist_falsch(b: &bool) -> bool {
    !*b
}

/// Ein Stützpunkt der LFO-Kurve (X = Phase 0…1, Y = Modulationswert 0…1, Krümmung −1…+1 zum
/// nächsten Punkt).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LfoPunkt {
    /// Normierte Position im Zyklus (`0.0..=1.0`, aufsteigend; zwei gleiche `x` bilden eine
    /// senkrechte Kante z. B. für harte Trance-Gates)
    pub x: f64,
    /// Modulationswert (`0.0` = unten/zu/leise, `1.0` = oben/offen/voll)
    pub y: f64,
    /// Krümmung des Segments bis zum nächsten Punkt (`−1.0` = hohl/schnell fallend bzw. langsam
    /// steigend, `0.0` = gerade, `+1.0` = bauchig)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub krumm: f64,
}

impl LfoPunkt {
    pub const fn neu(x: f64, y: f64, krumm: f64) -> Self {
        LfoPunkt { x, y, krumm }
    }
}

/// Tempo-Sync-Teilung des LFO-Tools (`4 Takte` bis `1/32`, inkl. punktiert und triolisch).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LfoRate {
    Takte4,
    Takte2,
    Takt1,
    HalbePunkt,
    Halbe,
    HalbeTriole,
    ViertelPunkt,
    #[default]
    Viertel,
    ViertelTriole,
    AchtelPunkt,
    Achtel,
    AchtelTriole,
    SechzehntelPunkt,
    Sechzehntel,
    SechzehntelTriole,
    Zweiunddreissigstel,
}

impl LfoRate {
    pub const ALLE: [LfoRate; 16] = [
        LfoRate::Takte4,
        LfoRate::Takte2,
        LfoRate::Takt1,
        LfoRate::HalbePunkt,
        LfoRate::Halbe,
        LfoRate::HalbeTriole,
        LfoRate::ViertelPunkt,
        LfoRate::Viertel,
        LfoRate::ViertelTriole,
        LfoRate::AchtelPunkt,
        LfoRate::Achtel,
        LfoRate::AchtelTriole,
        LfoRate::SechzehntelPunkt,
        LfoRate::Sechzehntel,
        LfoRate::SechzehntelTriole,
        LfoRate::Zweiunddreissigstel,
    ];

    pub const NAMEN: [&'static str; 16] = [
        "4 Takte", "2 Takte", "1 Takt", "1/2.", "1/2", "1/2 T", "1/4.", "1/4", "1/4 T", "1/8.", "1/8", "1/8 T", "1/16.", "1/16", "1/16 T", "1/32",
    ];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(LfoRate::Viertel)
    }

    /// Dauer eines vollen LFO-Durchlaufs in Viertelschlägen (Beats).
    pub const fn schlaege(self) -> f64 {
        match self {
            LfoRate::Takte4 => 16.0,
            LfoRate::Takte2 => 8.0,
            LfoRate::Takt1 => 4.0,
            LfoRate::HalbePunkt => 3.0,
            LfoRate::Halbe => 2.0,
            LfoRate::HalbeTriole => 4.0 / 3.0,
            LfoRate::ViertelPunkt => 1.5,
            LfoRate::Viertel => 1.0,
            LfoRate::ViertelTriole => 2.0 / 3.0,
            LfoRate::AchtelPunkt => 0.75,
            LfoRate::Achtel => 0.5,
            LfoRate::AchtelTriole => 1.0 / 3.0,
            LfoRate::SechzehntelPunkt => 0.375,
            LfoRate::Sechzehntel => 0.25,
            LfoRate::SechzehntelTriole => 1.0 / 6.0,
            LfoRate::Zweiunddreissigstel => 0.125,
        }
    }
}

/// Filtertyp der integrierten 64-Bit-TPT-SVF-Filterstufe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LfoFilterTyp {
    #[default]
    Tiefpass,
    Hochpass,
    Bandpass,
}

impl LfoFilterTyp {
    pub const ALLE: [LfoFilterTyp; 3] = [LfoFilterTyp::Tiefpass, LfoFilterTyp::Hochpass, LfoFilterTyp::Bandpass];
    pub const NAMEN: [&'static str; 3] = ["LP", "HP", "BP"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(LfoFilterTyp::Tiefpass)
    }
}

/// Trigger-Quelle für den Phasenverlauf des LFO-Tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LfoTriggerModus {
    /// Synchron zum DAW-Transport (bzw. Freilauf bei freier Hz-Rate)
    #[default]
    Transport,
    /// MIDI Note-On startet Phase auf 0 neu und läuft periodisch weiter
    MidiRetrigger,
    /// MIDI Note-On löst genau einen Durchlauf aus (One-Shot-Hüllkurve)
    MidiOneShot,
}

impl LfoTriggerModus {
    pub const ALLE: [LfoTriggerModus; 3] = [LfoTriggerModus::Transport, LfoTriggerModus::MidiRetrigger, LfoTriggerModus::MidiOneShot];
    pub const NAMEN: [&'static str; 3] = ["Sync", "MIDI", "1-Shot"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(LfoTriggerModus::Transport)
    }
}

fn rate_hz_std() -> f64 {
    2.0
}

fn ist_rate_hz_std(x: &f64) -> bool {
    *x == 2.0
}

fn glaettung_std() -> f64 {
    4.0
}

fn ist_glaettung_std(x: &f64) -> bool {
    *x == 4.0
}

fn cutoff_std() -> f64 {
    2400.0
}

fn ist_cutoff_std(x: &f64) -> bool {
    *x == 2400.0
}

fn reso_std() -> f64 {
    0.2
}

fn ist_reso_std(x: &f64) -> bool {
    *x == 0.2
}

fn filter_mod_std() -> f64 {
    0.75
}

fn ist_filter_mod_std(x: &f64) -> bool {
    *x == 0.75
}

fn pan_tiefe_std() -> f64 {
    0.8
}

fn ist_pan_tiefe_std(x: &f64) -> bool {
    *x == 0.8
}

fn raster_std() -> u8 {
    16
}

fn ist_raster_std(v: &u8) -> bool {
    *v == 16
}

const PRESET_STD: &str = "Sidechain · 1/4 Classic Pump";

fn preset_std() -> String {
    PRESET_STD.to_string()
}

fn ist_preset_std(s: &String) -> bool {
    s == PRESET_STD
}

fn standard_punkte() -> Vec<LfoPunkt> {
    // Klassische 1/4-Sidechain-Ducking-Kurve als sofort musikalische Werkseinstellung
    vec![
        LfoPunkt::neu(0.0, 0.0, -0.35),
        LfoPunkt::neu(0.68, 1.0, 0.0),
        LfoPunkt::neu(0.96, 1.0, 0.25),
        LfoPunkt::neu(1.0, 0.0, 0.0),
    ]
}

/// Einstellungen des LFO-Tools (OSY-112).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LfoEinstellung {
    /// Kurvenpunkte (X 0…1, Y 0…1, Krümmung −1…+1)
    pub punkte: Vec<LfoPunkt>,
    /// Optionales Raster im Kurveneditor (0 = Aus, 4, 8, 16, 32 Schritte)
    #[serde(default = "raster_std", skip_serializing_if = "ist_raster_std")]
    pub raster_schritte: u8,
    /// `true` = Tempo-Sync (`rate_sync`), `false` = freie Frequenz (`rate_hz`)
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub sync: bool,
    /// Tempo-Sync-Teilung
    #[serde(default)]
    pub rate_sync: LfoRate,
    /// Freie Frequenz in Hz (`0.05..=40.0`)
    #[serde(default = "rate_hz_std", skip_serializing_if = "ist_rate_hz_std")]
    pub rate_hz: f64,
    /// Phasenversatz (`0.0..=1.0`)
    #[serde(skip_serializing_if = "ist_null")]
    pub phase: f64,
    /// Swing / Timing-Offset (`-0.5..=0.5`, verschiebt die Zyklusmitte rhythmisch)
    #[serde(skip_serializing_if = "ist_null")]
    pub swing: f64,
    /// Gesamttiefe der Modulation (`0.0..=1.0`)
    #[serde(default = "eins", skip_serializing_if = "ist_eins")]
    pub tiefe: f64,
    /// Anti-Klick-Glättung in Millisekunden (`0.0..=50.0`, Standard 4 ms)
    #[serde(default = "glaettung_std", skip_serializing_if = "ist_glaettung_std")]
    pub glaettung_ms: f64,
    /// Dry/Wet-Anteil (`0.0..=1.0`)
    #[serde(default = "eins", skip_serializing_if = "ist_eins")]
    pub mix: f64,
    /// Ziel 1: Lautstärke / Gate aktiv
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub vol_an: bool,
    /// Lautstärke-Modulationstiefe (`0.0..=1.0`)
    #[serde(default = "eins", skip_serializing_if = "ist_eins")]
    pub vol_tiefe: f64,
    /// Ziel 2: Filter aktiv
    #[serde(skip_serializing_if = "ist_falsch")]
    pub filter_an: bool,
    /// Filtertyp (LP / HP / BP)
    #[serde(default)]
    pub filter_typ: LfoFilterTyp,
    /// Filter-Grundfrequenz in Hz (`20.0..=20000.0`)
    #[serde(default = "cutoff_std", skip_serializing_if = "ist_cutoff_std")]
    pub filter_cutoff_hz: f64,
    /// Filter-Resonanz (`0.0..=0.95`)
    #[serde(default = "reso_std", skip_serializing_if = "ist_reso_std")]
    pub filter_resonanz: f64,
    /// Filter-Modulationshub (`-1.0..=1.0`, bipolar in Oktaven)
    #[serde(default = "filter_mod_std", skip_serializing_if = "ist_filter_mod_std")]
    pub filter_mod: f64,
    /// Ziel 3: Stereo-Pan aktiv
    #[serde(skip_serializing_if = "ist_falsch")]
    pub pan_an: bool,
    /// Pan-Modulationstiefe (`-1.0..=1.0`, bipolar: Kurve 0…1 → Links…Rechts)
    #[serde(default = "pan_tiefe_std", skip_serializing_if = "ist_pan_tiefe_std")]
    pub pan_tiefe: f64,
    /// Transport-Sync oder MIDI-Retrigger / One-Shot
    #[serde(default)]
    pub trigger: LfoTriggerModus,
    /// Zuletzt geladenes Werks-Preset (nur für Anzeige; leeres Feld = eigene Kurve)
    #[serde(default = "preset_std", skip_serializing_if = "ist_preset_std")]
    pub preset_name: String,
}

impl Default for LfoEinstellung {
    fn default() -> Self {
        LfoEinstellung {
            punkte: standard_punkte(),
            raster_schritte: 16,
            sync: true,
            rate_sync: LfoRate::Viertel,
            rate_hz: 2.0,
            phase: 0.0,
            swing: 0.0,
            tiefe: 1.0,
            glaettung_ms: 4.0,
            mix: 1.0,
            vol_an: true,
            vol_tiefe: 1.0,
            filter_an: false,
            filter_typ: LfoFilterTyp::Tiefpass,
            filter_cutoff_hz: 2400.0,
            filter_resonanz: 0.2,
            filter_mod: 0.75,
            pan_an: false,
            pan_tiefe: 0.8,
            trigger: LfoTriggerModus::Transport,
            preset_name: "Sidechain · 1/4 Classic Pump".to_string(),
        }
    }
}

impl LfoEinstellung {
    pub(crate) fn wert(&self, id: u32) -> Option<f64> {
        use lfo_param::*;
        Some(match id {
            SYNC => self.sync as u8 as f64,
            RATE_SYNC => self.rate_sync as u8 as f64,
            RATE_HZ => self.rate_hz,
            PHASE => self.phase,
            SWING => self.swing,
            TIEFE => self.tiefe,
            GLAETTUNG => self.glaettung_ms,
            MIX => self.mix,
            VOL_AN => self.vol_an as u8 as f64,
            VOL_TIEFE => self.vol_tiefe,
            FILTER_AN => self.filter_an as u8 as f64,
            FILTER_TYP => self.filter_typ as u8 as f64,
            FILTER_CUTOFF => self.filter_cutoff_hz,
            FILTER_RESO => self.filter_resonanz,
            FILTER_MOD => self.filter_mod,
            PAN_AN => self.pan_an as u8 as f64,
            PAN_TIEFE => self.pan_tiefe,
            TRIGGER => self.trigger as u8 as f64,
            _ => return None,
        })
    }

    pub(crate) fn setzen(&mut self, id: u32, w: f64) {
        use lfo_param::*;
        match id {
            SYNC => self.sync = w >= 0.5,
            RATE_SYNC => self.rate_sync = LfoRate::aus_index(w.round() as usize),
            RATE_HZ => self.rate_hz = w,
            PHASE => self.phase = w,
            SWING => self.swing = w,
            TIEFE => self.tiefe = w,
            GLAETTUNG => self.glaettung_ms = w,
            MIX => self.mix = w,
            VOL_AN => self.vol_an = w >= 0.5,
            VOL_TIEFE => self.vol_tiefe = w,
            FILTER_AN => self.filter_an = w >= 0.5,
            FILTER_TYP => self.filter_typ = LfoFilterTyp::aus_index(w.round() as usize),
            FILTER_CUTOFF => self.filter_cutoff_hz = w,
            FILTER_RESO => self.filter_resonanz = w,
            FILTER_MOD => self.filter_mod = w,
            PAN_AN => self.pan_an = w >= 0.5,
            PAN_TIEFE => self.pan_tiefe = w,
            TRIGGER => self.trigger = LfoTriggerModus::aus_index(w.round() as usize),
            _ => {}
        }
    }

    /// Bereinigt die Stützpunkte (Grenzen, Sortierung, Maximalanzahl).
    pub fn kurve_bereinigen(&mut self) {
        lfo_kurve_bereinigen(&mut self.punkte);
    }

    /// Wertet die Kurve an Position `phase` (periodisch 0…1) aus.
    #[inline]
    pub fn wert_bei(&self, phase: f64) -> f64 {
        lfo_kurve_wert(&self.punkte, phase)
    }

    /// Kurve vertikal spiegeln (`y -> 1 - y`).
    pub fn kurve_spiegeln(&mut self) {
        for p in &mut self.punkte {
            p.y = (1.0 - p.y).clamp(0.0, 1.0);
        }
        self.preset_name.clear();
    }

    /// Kurve horizontal verschieben (zyklisch um `delta` in `−1..1`).
    pub fn kurve_verschieben(&mut self, delta: f64) {
        self.phase = (self.phase + delta).rem_euclid(1.0);
    }
}

/// Parameter-IDs des LFO-Tools (OSY-112).
pub mod lfo_param {
    use super::*;

    pub const SYNC: u32 = 0;
    pub const RATE_SYNC: u32 = 1;
    pub const RATE_HZ: u32 = 2;
    pub const PHASE: u32 = 3;
    pub const SWING: u32 = 4;
    pub const TIEFE: u32 = 5;
    pub const GLAETTUNG: u32 = 6;
    pub const MIX: u32 = 7;
    pub const VOL_AN: u32 = 8;
    pub const VOL_TIEFE: u32 = 9;
    pub const FILTER_AN: u32 = 10;
    pub const FILTER_TYP: u32 = 11;
    pub const FILTER_CUTOFF: u32 = 12;
    pub const FILTER_RESO: u32 = 13;
    pub const FILTER_MOD: u32 = 14;
    pub const PAN_AN: u32 = 15;
    pub const PAN_TIEFE: u32 = 16;
    pub const TRIGGER: u32 = 17;
    pub const ANZAHL: u32 = 18;

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        // Wichtig: kein `LfoEinstellung::default()` (würde Vec/String reservieren; läuft im Audio-Thread!)
        Some(match id {
            SYNC => ParamBereich::schalter(true),
            RATE_SYNC => ParamBereich::auswahl(&LfoRate::NAMEN, LfoRate::Viertel as usize),
            RATE_HZ => ParamBereich::log(0.05, 40.0, 2.0, Hz),
            PHASE => ParamBereich::linear(0.0, 1.0, 0.0, Prozent),
            SWING => ParamBereich::linear(-0.5, 0.5, 0.0, Prozent),
            TIEFE => ParamBereich::linear(0.0, 1.0, 1.0, Prozent),
            GLAETTUNG => ParamBereich::linear(0.0, 50.0, 4.0, Ms),
            MIX => ParamBereich::linear(0.0, 1.0, 1.0, Prozent),
            VOL_AN => ParamBereich::schalter(true),
            VOL_TIEFE => ParamBereich::linear(0.0, 1.0, 1.0, Prozent),
            FILTER_AN => ParamBereich::schalter(false),
            FILTER_TYP => ParamBereich::auswahl(&LfoFilterTyp::NAMEN, LfoFilterTyp::Tiefpass as usize),
            FILTER_CUTOFF => ParamBereich::log(20.0, 20_000.0, 2400.0, Hz),
            FILTER_RESO => ParamBereich::linear(0.0, 0.95, 0.2, Prozent),
            FILTER_MOD => ParamBereich::linear(-1.0, 1.0, 0.75, Prozent),
            PAN_AN => ParamBereich::schalter(false),
            PAN_TIEFE => ParamBereich::linear(-1.0, 1.0, 0.8, Prozent),
            TRIGGER => ParamBereich::auswahl(&LfoTriggerModus::NAMEN, LfoTriggerModus::Transport as usize),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            SYNC => "Tempo-Sync",
            RATE_SYNC => "Rate (Sync)",
            RATE_HZ => "Rate (Hz)",
            PHASE => "Phase",
            SWING => "Swing",
            TIEFE => "Tiefe",
            GLAETTUNG => "Smooth",
            MIX => "Mix",
            VOL_AN => "Lautstärke an",
            VOL_TIEFE => "Lautstärke",
            FILTER_AN => "Filter an",
            FILTER_TYP => "Filtertyp",
            FILTER_CUTOFF => "Cutoff",
            FILTER_RESO => "Resonanz",
            FILTER_MOD => "Filter-Mod",
            PAN_AN => "Pan an",
            PAN_TIEFE => "Pan",
            TRIGGER => "Trigger",
            _ => return None,
        })
    }
}

// ---------------------------------------------------------------------------
// Kurvenmathematik (identisch für DSP und UI, allokationsfrei)
// ---------------------------------------------------------------------------

/// Krümmungsfunktion auf einem Segment `u ∈ [0, 1]` mit `krumm ∈ [-1, 1]`.
/// `krumm == 0` ist linear, `krumm > 0` wölbt nach oben, `krumm < 0` wölbt nach unten.
#[inline]
pub fn lfo_segment_faktor(u: f64, krumm: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    let k = if krumm.is_finite() { krumm.clamp(-1.0, 1.0) } else { 0.0 };
    if k.abs() < 1e-9 {
        u
    } else {
        u.powf(4.0f64.powf(-k))
    }
}

/// Umkehrung von [`lfo_segment_faktor`] am Mittelpunkt `u = 0.5`: berechnet die Krümmung `krumm`,
/// sodass die Kurve bei `u = 0.5` den normierten Wert `s_mitte ∈ (0, 1)` trifft.
#[inline]
pub fn lfo_krumm_aus_mitte(s_mitte: f64) -> f64 {
    let s = s_mitte.clamp(0.02, 0.98);
    // 0.5^(4^-k) = s  =>  4^-k = ln(s) / ln(0.5)  =>  k = -log4(ln(s)/ln(0.5))
    let exp = s.ln() / 0.5f64.ln();
    if exp <= 0.0 {
        return 0.0;
    }
    (-exp.ln() / 4.0f64.ln()).clamp(-1.0, 1.0)
}

/// Bereinigt eine Punktliste: endliche Werte, aufsteigende X-Werte (stabile Sortierung erhält
/// senkrechte Kanten), erster Punkt bei `x = 0.0`, letzter bei `x = 1.0`, höchstens `LFO_MAX_PUNKTE`.
pub fn lfo_kurve_bereinigen(punkte: &mut Vec<LfoPunkt>) {
    punkte.retain(|p| p.x.is_finite() && p.y.is_finite());
    for p in punkte.iter_mut() {
        p.x = p.x.clamp(0.0, 1.0);
        p.y = p.y.clamp(0.0, 1.0);
        p.krumm = if p.krumm.is_finite() { p.krumm.clamp(-1.0, 1.0) } else { 0.0 };
    }
    if punkte.len() < 2 {
        *punkte = standard_punkte();
        return;
    }
    // Stabile Sortierung nach x, damit senkrechte Schritte (gleiches x) ihre Reihenfolge behalten
    punkte.sort_by(|a, b| a.x.total_cmp(&b.x));
    if punkte.len() > LFO_MAX_PUNKTE {
        punkte.truncate(LFO_MAX_PUNKTE);
    }
    punkte[0].x = 0.0;
    let last = punkte.len() - 1;
    punkte[last].x = 1.0;
}

/// Wertet die LFO-Kurve an Position `x ∈ [0, 1]` aus (nicht-periodisch geklemmt, für Anzeige und
/// One-Shot-Ende). Allokationsfrei, sicher für den Audio-Thread.
#[inline]
pub fn lfo_kurve_wert_geklemmt(punkte: &[LfoPunkt], x: f64) -> f64 {
    if punkte.is_empty() {
        return 1.0;
    }
    if punkte.len() == 1 {
        return punkte[0].y.clamp(0.0, 1.0);
    }
    let t = if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 };
    if t >= 1.0 {
        return punkte[punkte.len() - 1].y.clamp(0.0, 1.0);
    }
    // Letztes nicht-entartetes Segment finden, das `t` enthält
    for i in 0..punkte.len() - 1 {
        let p0 = punkte[i];
        let p1 = punkte[i + 1];
        let dx = p1.x - p0.x;
        if dx <= 1e-12 {
            // Senkrechter Sprung: für t >= p1.x direkt ins nächste Segment springen
            continue;
        }
        if t < p1.x || i + 1 == punkte.len() - 1 {
            let u = ((t - p0.x) / dx).clamp(0.0, 1.0);
            let s = lfo_segment_faktor(u, p0.krumm);
            return (p0.y + (p1.y - p0.y) * s).clamp(0.0, 1.0);
        }
    }
    punkte[punkte.len() - 1].y.clamp(0.0, 1.0)
}

/// Wertet die LFO-Kurve an periodischer Phase `phase` (`rem_euclid(1.0)`) aus. Allokationsfrei.
#[inline]
pub fn lfo_kurve_wert(punkte: &[LfoPunkt], phase: f64) -> f64 {
    let p = if phase.is_finite() { phase.rem_euclid(1.0) } else { 0.0 };
    lfo_kurve_wert_geklemmt(punkte, p)
}

/// Wendet Swing (`-0.5..=0.5`) auf eine normierte Phase `0..1` an:
/// verschiebt den Mittelpunkt `0.5` nach `m = 0.5 + swing * 0.45` stückweise linear.
#[inline]
pub fn lfo_swing_phase(phase: f64, swing: f64) -> f64 {
    let p = phase.rem_euclid(1.0);
    let sw = if swing.is_finite() { swing.clamp(-0.5, 0.5) } else { 0.0 };
    if sw.abs() < 1e-9 {
        return p;
    }
    let m = (0.5 + sw * 0.45).clamp(0.15, 0.85);
    if p < m { 0.5 * p / m } else { 0.5 + 0.5 * (p - m) / (1.0 - m) }
}

// ---------------------------------------------------------------------------
// Werks-Presets (14 musikalische Vorlagen inkl. 7 Trance-Gates)
// ---------------------------------------------------------------------------

/// Beschreibung eines eingebauten LFO-Tool-Werks-Presets.
#[derive(Clone, Copy, Debug)]
pub struct LfoWerksPresetInfo {
    pub name: &'static str,
    pub gruppe: &'static str,
    pub kurz: &'static str,
}

/// Alle 14 Werks-Presets in sinnvoller Reihenfolge (Trance Gates zuerst!).
pub const LFO_WERKS_PRESETS: &[LfoWerksPresetInfo] = &[
    LfoWerksPresetInfo { name: "Trance Gate · 1/16 Klassik", gruppe: "Trance Gates", kurz: "1/16 Klassik" },
    LfoWerksPresetInfo { name: "Trance Gate · 1/16 Uplift", gruppe: "Trance Gates", kurz: "1/16 Uplift" },
    LfoWerksPresetInfo { name: "Trance Gate · 1/8 Offbeat", gruppe: "Trance Gates", kurz: "1/8 Offbeat" },
    LfoWerksPresetInfo { name: "Trance Gate · 1/8T Triolen", gruppe: "Trance Gates", kurz: "1/8T Triolen" },
    LfoWerksPresetInfo { name: "Trance Gate · Stutter Build", gruppe: "Trance Gates", kurz: "Stutter Build" },
    LfoWerksPresetInfo { name: "Trance Gate · Melodic Pad", gruppe: "Trance Gates", kurz: "Melodic Pad" },
    LfoWerksPresetInfo { name: "Trance Gate · Filter-Gate", gruppe: "Trance Gates", kurz: "Filter-Gate" },
    LfoWerksPresetInfo { name: "Sidechain · 1/4 Classic Pump", gruppe: "Sidechain", kurz: "1/4 Classic" },
    LfoWerksPresetInfo { name: "Sidechain · 1/8 Tight Pump", gruppe: "Sidechain", kurz: "1/8 Tight" },
    LfoWerksPresetInfo { name: "Sidechain · Sanfter Sub-Duck", gruppe: "Sidechain", kurz: "Sanfter Sub" },
    LfoWerksPresetInfo { name: "Filter · 1/2 Acid Sweep", gruppe: "Filter", kurz: "1/2 Acid Sweep" },
    LfoWerksPresetInfo { name: "Filter · 1/4 Wobble", gruppe: "Filter", kurz: "1/4 Wobble" },
    LfoWerksPresetInfo { name: "Auto-Pan · 1/2 Weit", gruppe: "Auto-Pan", kurz: "1/2 Weit" },
    LfoWerksPresetInfo { name: "Auto-Pan · 1/8 Ping-Pong", gruppe: "Auto-Pan", kurz: "1/8 Ping-Pong" },
];

/// Baut eine knackige Trance-Gate-Kurve aus einem Schrittmuster (`0` = zu, `1` = offen, `2` = halb/Akzent).
/// `gate_anteil`: wie viel jedes offenen Schritts offen bleibt (z. B. `0.78`), `abfall`: Krümmung des Ausklangs.
fn gate_muster_punkte(muster: &[u8], gate_anteil: f64, abfall_krumm: f64) -> Vec<LfoPunkt> {
    let n = muster.len().max(1);
    let mut pts = Vec::with_capacity(n * 4 + 2);
    let step = 1.0 / n as f64;
    let g = gate_anteil.clamp(0.25, 0.96);
    for (i, &m) in muster.iter().enumerate() {
        let x0 = i as f64 * step;
        let x1 = ((i + 1) as f64 * step).min(1.0);
        let y_hi = match m {
            0 => 0.0,
            2 => 0.68,
            _ => 1.0,
        };
        if y_hi <= 0.0 {
            if pts.is_empty() {
                pts.push(LfoPunkt::neu(0.0, 0.0, 0.0));
            } else if pts.last().is_some_and(|p| p.y > 0.0) {
                pts.push(LfoPunkt::neu(x0, 0.0, 0.0));
            }
            if i + 1 == n {
                pts.push(LfoPunkt::neu(1.0, 0.0, 0.0));
            }
        } else {
            let x_hold = x0 + step * (g * 0.65);
            let x_end = x0 + step * g;
            if pts.is_empty() {
                pts.push(LfoPunkt::neu(0.0, y_hi, 0.0));
            } else {
                if pts.last().is_some_and(|p| (p.x - x0).abs() > 1e-9) {
                    pts.push(LfoPunkt::neu(x0, 0.0, 0.0));
                }
                pts.push(LfoPunkt::neu(x0, y_hi, 0.0));
            }
            pts.push(LfoPunkt::neu(x_hold, y_hi, abfall_krumm));
            pts.push(LfoPunkt::neu(x_end.min(x1), 0.0, 0.0));
            if i + 1 == n && (x_end - 1.0).abs() > 1e-9 {
                pts.push(LfoPunkt::neu(1.0, 0.0, 0.0));
            }
        }
    }
    lfo_kurve_bereinigen(&mut pts);
    pts
}

/// Baut eine sanft atmende Pad-Gate-Kurve aus einem Schrittmuster.
fn pad_gate_punkte(muster: &[u8]) -> Vec<LfoPunkt> {
    let n = muster.len().max(1);
    let step = 1.0 / n as f64;
    let mut pts = Vec::with_capacity(n * 3 + 2);
    for (i, &m) in muster.iter().enumerate() {
        let x0 = i as f64 * step;
        let x1 = ((i + 1) as f64 * step).min(1.0);
        let y_hi = match m {
            0 => 0.14,
            2 => 0.72,
            _ => 1.0,
        };
        if m == 0 {
            if pts.is_empty() {
                pts.push(LfoPunkt::neu(0.0, 0.14, 0.0));
            }
            pts.push(LfoPunkt::neu(x1, 0.14, 0.0));
        } else {
            if pts.is_empty() {
                pts.push(LfoPunkt::neu(0.0, 0.18, 0.35));
            } else {
                pts.push(LfoPunkt::neu(x0, 0.16, 0.35));
            }
            pts.push(LfoPunkt::neu(x0 + step * 0.25, y_hi, -0.25));
            pts.push(LfoPunkt::neu(x1, 0.16, 0.0));
        }
    }
    lfo_kurve_bereinigen(&mut pts);
    pts
}

/// Erzeugt die vollständigen Einstellungen für das Werks-Preset mit dem Namen `name`.
pub fn lfo_werks_preset(name: &str) -> Option<LfoEinstellung> {
    let mut e = LfoEinstellung { preset_name: name.to_string(), ..LfoEinstellung::default() };
    match name {
        // 1. Klassisches 16tel-Trance-Gate (1 Takt): sofort erkennbarer 90er/2000er-Trance-Groove
        "Trance Gate · 1/16 Klassik" => {
            e.rate_sync = LfoRate::Takt1;
            e.raster_schritte = 16;
            e.glaettung_ms = 4.0;
            e.punkte = gate_muster_punkte(&[1, 0, 1, 1, 0, 1, 0, 1, 1, 0, 1, 1, 0, 1, 2, 0], 0.76, -0.25);
        }
        // 2. Synkopiertes Uplifting-Trance-Gate
        "Trance Gate · 1/16 Uplift" => {
            e.rate_sync = LfoRate::Takt1;
            e.raster_schritte = 16;
            e.glaettung_ms = 3.5;
            e.punkte = gate_muster_punkte(&[1, 0, 0, 1, 0, 1, 1, 0, 1, 0, 1, 0, 1, 1, 0, 2], 0.78, -0.3);
        }
        // 3. Treibender 1/8-Offbeat-Chopper
        "Trance Gate · 1/8 Offbeat" => {
            e.rate_sync = LfoRate::Halbe;
            e.raster_schritte = 8;
            e.glaettung_ms = 4.0;
            e.punkte = gate_muster_punkte(&[0, 1, 0, 1, 0, 1, 2, 1], 0.80, -0.2);
        }
        // 4. Rollendes Triolen-Trance-Gate (1/8T über 1/2 Note = 6 Triolen)
        "Trance Gate · 1/8T Triolen" => {
            e.rate_sync = LfoRate::Halbe;
            e.raster_schritte = 12;
            e.glaettung_ms = 3.5;
            e.punkte = gate_muster_punkte(&[1, 0, 1, 1, 0, 2, 1, 0, 1, 0, 1, 1], 0.75, -0.25);
        }
        // 5. Stutter / Build-Up-Gate (beschleunigt von 1/4 über 1/8 zu 1/16)
        "Trance Gate · Stutter Build" => {
            e.rate_sync = LfoRate::Takt1;
            e.raster_schritte = 16;
            e.glaettung_ms = 3.0;
            e.punkte = vec![
                // Beat 1: langes 1/4-Gate
                LfoPunkt::neu(0.0, 1.0, 0.0),
                LfoPunkt::neu(0.18, 1.0, -0.2),
                LfoPunkt::neu(0.22, 0.0, 0.0),
                // Beat 2: zwei 1/8-Gates
                LfoPunkt::neu(0.25, 0.0, 0.0),
                LfoPunkt::neu(0.25, 1.0, 0.0),
                LfoPunkt::neu(0.34, 1.0, -0.2),
                LfoPunkt::neu(0.36, 0.0, 0.0),
                LfoPunkt::neu(0.375, 0.0, 0.0),
                LfoPunkt::neu(0.375, 1.0, 0.0),
                LfoPunkt::neu(0.46, 1.0, -0.2),
                LfoPunkt::neu(0.48, 0.0, 0.0),
                // Beat 3 & 4: schnelle 1/16-Stutter-Salve
                LfoPunkt::neu(0.50, 0.0, 0.0),
                LfoPunkt::neu(0.50, 1.0, 0.0),
                LfoPunkt::neu(0.545, 0.0, 0.0),
                LfoPunkt::neu(0.5625, 0.0, 0.0),
                LfoPunkt::neu(0.5625, 1.0, 0.0),
                LfoPunkt::neu(0.605, 0.0, 0.0),
                LfoPunkt::neu(0.625, 0.0, 0.0),
                LfoPunkt::neu(0.625, 1.0, 0.0),
                LfoPunkt::neu(0.67, 0.0, 0.0),
                LfoPunkt::neu(0.6875, 0.0, 0.0),
                LfoPunkt::neu(0.6875, 1.0, 0.0),
                LfoPunkt::neu(0.73, 0.0, 0.0),
                LfoPunkt::neu(0.75, 0.0, 0.0),
                LfoPunkt::neu(0.75, 1.0, 0.0),
                LfoPunkt::neu(0.795, 0.0, 0.0),
                LfoPunkt::neu(0.8125, 0.0, 0.0),
                LfoPunkt::neu(0.8125, 1.0, 0.0),
                LfoPunkt::neu(0.855, 0.0, 0.0),
                LfoPunkt::neu(0.875, 0.0, 0.0),
                LfoPunkt::neu(0.875, 1.0, 0.0),
                LfoPunkt::neu(0.92, 0.0, 0.0),
                LfoPunkt::neu(0.9375, 0.0, 0.0),
                LfoPunkt::neu(0.9375, 1.0, 0.0),
                LfoPunkt::neu(0.98, 0.0, 0.0),
                LfoPunkt::neu(1.0, 0.0, 0.0),
            ];
            e.kurve_bereinigen();
        }
        // 6. Melodic Pad Gate: weiche Hüllkurven + leichter Tiefpass-Glanz
        "Trance Gate · Melodic Pad" => {
            e.rate_sync = LfoRate::Takt1;
            e.raster_schritte = 8;
            e.glaettung_ms = 6.0;
            e.vol_tiefe = 0.85;
            e.filter_an = true;
            e.filter_typ = LfoFilterTyp::Tiefpass;
            e.filter_cutoff_hz = 1600.0;
            e.filter_resonanz = 0.28;
            e.filter_mod = 0.55;
            e.punkte = pad_gate_punkte(&[1, 0, 1, 2, 1, 0, 2, 1]);
        }
        // 7. Filter-Trance-Gate: 1/16 Gate mit resonanter Tiefpass-Modulation
        "Trance Gate · Filter-Gate" => {
            e.rate_sync = LfoRate::Takt1;
            e.raster_schritte = 16;
            e.glaettung_ms = 3.5;
            e.vol_an = true;
            e.vol_tiefe = 0.82;
            e.filter_an = true;
            e.filter_typ = LfoFilterTyp::Tiefpass;
            e.filter_cutoff_hz = 950.0;
            e.filter_resonanz = 0.48;
            e.filter_mod = 0.85;
            e.punkte = gate_muster_punkte(&[1, 0, 1, 2, 0, 1, 1, 0, 1, 2, 0, 1, 1, 0, 2, 1], 0.80, -0.35);
        }
        // 8. Klassischer 1/4-Sidechain-Pumper
        "Sidechain · 1/4 Classic Pump" => {
            e.rate_sync = LfoRate::Viertel;
            e.raster_schritte = 16;
            e.glaettung_ms = 3.5;
            e.punkte = standard_punkte();
        }
        // 9. Knackiger 1/8-Tight-Pump
        "Sidechain · 1/8 Tight Pump" => {
            e.rate_sync = LfoRate::Achtel;
            e.raster_schritte = 8;
            e.glaettung_ms = 2.5;
            e.vol_tiefe = 0.95;
            e.punkte = vec![
                LfoPunkt::neu(0.0, 0.0, -0.45),
                LfoPunkt::neu(0.55, 1.0, 0.0),
                LfoPunkt::neu(0.95, 1.0, 0.3),
                LfoPunkt::neu(1.0, 0.0, 0.0),
            ];
        }
        // 10. Sanfter Sub-Duck
        "Sidechain · Sanfter Sub-Duck" => {
            e.rate_sync = LfoRate::Viertel;
            e.raster_schritte = 8;
            e.tiefe = 0.70;
            e.glaettung_ms = 6.0;
            e.punkte = vec![
                LfoPunkt::neu(0.0, 0.15, -0.2),
                LfoPunkt::neu(0.50, 1.0, 0.0),
                LfoPunkt::neu(0.92, 1.0, 0.25),
                LfoPunkt::neu(1.0, 0.15, 0.0),
            ];
        }
        // 11. Resonanter 1/2-Acid-Filter-Sweep
        "Filter · 1/2 Acid Sweep" => {
            e.rate_sync = LfoRate::Halbe;
            e.raster_schritte = 8;
            e.glaettung_ms = 4.0;
            e.vol_an = false;
            e.filter_an = true;
            e.filter_typ = LfoFilterTyp::Tiefpass;
            e.filter_cutoff_hz = 850.0;
            e.filter_resonanz = 0.62;
            e.filter_mod = 0.90;
            e.punkte = vec![
                LfoPunkt::neu(0.0, 0.95, -0.45),
                LfoPunkt::neu(0.85, 0.10, 0.35),
                LfoPunkt::neu(1.0, 0.95, 0.0),
            ];
        }
        // 12. 1/4-Wobble-Filter
        "Filter · 1/4 Wobble" => {
            e.rate_sync = LfoRate::Viertel;
            e.raster_schritte = 8;
            e.glaettung_ms = 3.0;
            e.vol_an = true;
            e.vol_tiefe = 0.35;
            e.filter_an = true;
            e.filter_typ = LfoFilterTyp::Tiefpass;
            e.filter_cutoff_hz = 900.0;
            e.filter_resonanz = 0.55;
            e.filter_mod = 0.85;
            e.punkte = vec![
                LfoPunkt::neu(0.0, 0.05, 0.35),
                LfoPunkt::neu(0.42, 1.0, -0.35),
                LfoPunkt::neu(1.0, 0.05, 0.0),
            ];
        }
        // 13. Weiter 1/2-Auto-Pan-Sweep
        "Auto-Pan · 1/2 Weit" => {
            e.rate_sync = LfoRate::Halbe;
            e.raster_schritte = 8;
            e.glaettung_ms = 5.0;
            e.vol_an = false;
            e.pan_an = true;
            e.pan_tiefe = 0.85;
            e.punkte = vec![
                LfoPunkt::neu(0.0, 0.5, 0.30),
                LfoPunkt::neu(0.25, 1.0, -0.30),
                LfoPunkt::neu(0.5, 0.5, 0.30),
                LfoPunkt::neu(0.75, 0.0, -0.30),
                LfoPunkt::neu(1.0, 0.5, 0.0),
            ];
        }
        // 14. 1/8-Ping-Pong-Auto-Pan
        "Auto-Pan · 1/8 Ping-Pong" => {
            e.rate_sync = LfoRate::Viertel;
            e.raster_schritte = 8;
            e.glaettung_ms = 5.0;
            e.vol_an = false;
            e.pan_an = true;
            e.pan_tiefe = 0.95;
            e.punkte = vec![
                LfoPunkt::neu(0.0, 0.05, 0.0),
                LfoPunkt::neu(0.48, 0.05, 0.0),
                LfoPunkt::neu(0.50, 0.95, 0.0),
                LfoPunkt::neu(0.98, 0.95, 0.0),
                LfoPunkt::neu(1.0, 0.05, 0.0),
            ];
        }
        _ => return None,
    }
    Some(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_werks_presets_gueltig_und_unterschiedlich() {
        assert!(LFO_WERKS_PRESETS.len() >= 14);
        let mut trance_count = 0;
        for info in LFO_WERKS_PRESETS {
            let p = lfo_werks_preset(info.name).unwrap_or_else(|| panic!("Preset fehlt: {}", info.name));
            assert!(p.punkte.len() >= 2 && p.punkte.len() <= LFO_MAX_PUNKTE, "{}", info.name);
            assert_eq!(p.punkte.first().unwrap().x, 0.0, "{}", info.name);
            assert_eq!(p.punkte.last().unwrap().x, 1.0, "{}", info.name);
            for x in [0.0, 0.125, 0.25, 0.5, 0.75, 0.999] {
                let y = p.wert_bei(x);
                assert!(y.is_finite() && (0.0..=1.0).contains(&y), "{} bei {x}: {y}", info.name);
            }
            if info.gruppe == "Trance Gates" {
                trance_count += 1;
            }
        }
        assert!(trance_count >= 7, "mindestens 7 Trance-Gate-Presets");
    }

    #[test]
    fn senkrechte_gate_kante_und_kruemmung_exakt() {
        let pts = vec![
            LfoPunkt::neu(0.0, 1.0, 0.0),
            LfoPunkt::neu(0.5, 1.0, 0.0),
            LfoPunkt::neu(0.5, 0.0, 0.0),
            LfoPunkt::neu(1.0, 0.0, 0.0),
        ];
        assert!((lfo_kurve_wert(&pts, 0.25) - 1.0).abs() < 1e-9);
        assert!((lfo_kurve_wert(&pts, 0.4999) - 1.0).abs() < 1e-9);
        assert!((lfo_kurve_wert(&pts, 0.5) - 0.0).abs() < 1e-9);
        assert!((lfo_kurve_wert(&pts, 0.75) - 0.0).abs() < 1e-9);

        // Krümmung invertierbar am Mittelpunkt
        for k in [-0.8, -0.4, 0.0, 0.4, 0.8] {
            let mid = lfo_segment_faktor(0.5, k);
            let k2 = lfo_krumm_aus_mitte(mid);
            assert!((k - k2).abs() < 1e-6, "k={k} -> mid={mid} -> k2={k2}");
        }
    }

    #[test]
    fn json_rundreise_und_rueckwaertskompatibel() {
        let p = lfo_werks_preset("Trance Gate · Filter-Gate").unwrap();
        let json = serde_json::to_string(&p).unwrap();
        let p2: LfoEinstellung = serde_json::from_str(&json).unwrap();
        assert_eq!(p, p2);
        // Leeres JSON fällt auf Default zurück
        let leer: LfoEinstellung = serde_json::from_str("{}").unwrap();
        assert_eq!(leer, LfoEinstellung::default());
    }
}
