//! OSYNTH L-Faux (OSY-112): Echtzeit-DSP für Kurvenformer, Trance-Gate, Filter- & Pan-Modulation.
//!
//! Eigenschaften:
//! * Strikt **Zero-Alloc** im Audio-Thread (`prozess`, `parameter`, `midi`, `transport`, `zuruecksetzen`).
//! * Lockfreie Kurvenübergabe (`LfoKurveBruecke` mit `AtomicPtr`, alte Daten über `muell_abholen`).
//! * Exakter Tempo-Sync (`4 Takte` … `1/32` inkl. punktiert/triolisch), freie Hz-Rate, Phase, Swing,
//!   MIDI-Retrigger & One-Shot, blockgrößen-invariant bis Blockgröße 1.
//! * Anti-Klick-Glättung (`glaettung_ms`) auf dem Hüllkurvensignal gegen Knacken an harten Gate-Sprüngen.
//! * 64-Bit-TPT-SVF (Simper/Zavalishin) für LP/HP/BP, unbedingt stabil unter schneller LFO-Modulation.
//! * Selbstheilung bei `NaN`/`Inf`, Denormal-Schutz im Block.
use crate::bausteine::denormal;
use crate::bausteine::glaettung::{LogRampe, Rampe};
use crate::{Anzeige, AtomF32, Geraet};
use osynth_modell::lfo::{
    LFO_MAX_PUNKTE, LfoEinstellung, LfoFilterTyp, LfoPunkt, LfoRate, LfoTriggerModus, lfo_kurve_bereinigen, lfo_kurve_wert, lfo_kurve_wert_geklemmt,
    lfo_param, lfo_swing_phase,
};
use std::any::Any;
use std::f64::consts::{FRAC_PI_2, PI};
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, Ordering};

/// Fest dimensionierter Kurvenschnappschuss für die lockfreie Übergabe an den Audio-Thread.
#[derive(Clone, Debug)]
pub struct LfoKurveDaten {
    pub punkte: [LfoPunkt; LFO_MAX_PUNKTE],
    pub anzahl: usize,
}

impl LfoKurveDaten {
    pub fn aus_punkten(punkte: &[LfoPunkt]) -> Self {
        let mut sauber = punkte.to_vec();
        lfo_kurve_bereinigen(&mut sauber);
        let mut arr = [LfoPunkt::neu(0.0, 1.0, 0.0); LFO_MAX_PUNKTE];
        let n = sauber.len().min(LFO_MAX_PUNKTE);
        arr[..n].copy_from_slice(&sauber[..n]);
        LfoKurveDaten { punkte: arr, anzahl: n }
    }

    #[inline]
    pub fn slice(&self) -> &[LfoPunkt] {
        &self.punkte[..self.anzahl]
    }
}

impl Default for LfoKurveDaten {
    fn default() -> Self {
        let std_e = LfoEinstellung::default();
        Self::aus_punkten(&std_e.punkte)
    }
}

/// FNV-1a-Prüfsumme über eine Punktliste, damit `Geteilt::abgleichen` bei unveränderter Kurve
/// keinen Heap-Block neu anlegt.
fn kurve_hash(punkte: &[LfoPunkt]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut mix = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(0x100000001b3);
    };
    mix(punkte.len() as u64);
    for p in punkte {
        mix(p.x.to_bits());
        mix(p.y.to_bits());
        mix(p.krumm.to_bits());
    }
    h
}

/// Lockfreie Ein-Slot-Brücke für Kurvendaten (Steuerung → Audio-Thread).
pub struct LfoKurveBruecke {
    wartend: AtomicPtr<LfoKurveDaten>,
    letzter_hash: AtomicU64,
    hat_hash: AtomicBool,
}

impl LfoKurveBruecke {
    pub fn neu() -> Self {
        LfoKurveBruecke { wartend: AtomicPtr::new(ptr::null_mut()), letzter_hash: AtomicU64::new(0), hat_hash: AtomicBool::new(false) }
    }

    /// Steuerung (Nicht-Audio-Thread): aktualisiert die Kurve nur, wenn sie sich geändert hat.
    pub fn abgleichen(&self, punkte: &[LfoPunkt]) {
        let h = kurve_hash(punkte);
        if self.hat_hash.load(Ordering::Relaxed) && self.letzter_hash.load(Ordering::Relaxed) == h {
            return;
        }
        self.letzter_hash.store(h, Ordering::Relaxed);
        self.hat_hash.store(true, Ordering::Relaxed);
        let neu = Box::into_raw(Box::new(LfoKurveDaten::aus_punkten(punkte)));
        let alt = self.wartend.swap(neu, Ordering::AcqRel);
        if !alt.is_null() {
            // SAFETY: `alt` stammt aus `Box::into_raw` oben und wurde vom Audio-Thread nicht abgeholt.
            unsafe {
                drop(Box::from_raw(alt));
            }
        }
    }

    /// Audio-Thread: wartende Kurve ohne Allokation übernehmen.
    #[inline]
    pub fn holen(&self) -> Option<Box<LfoKurveDaten>> {
        let p = self.wartend.swap(ptr::null_mut(), Ordering::AcqRel);
        if p.is_null() {
            None
        } else {
            // SAFETY: `p` stammt aus `Box::into_raw` in `abgleichen` und gehört jetzt exklusiv hierher.
            Some(unsafe { Box::from_raw(p) })
        }
    }
}

impl Default for LfoKurveBruecke {
    fn default() -> Self {
        Self::neu()
    }
}

impl Drop for LfoKurveBruecke {
    fn drop(&mut self) {
        let p = self.wartend.swap(ptr::null_mut(), Ordering::AcqRel);
        if !p.is_null() {
            // SAFETY: nicht abgeholter Zeiger aus `Box::into_raw`.
            unsafe {
                drop(Box::from_raw(p));
            }
        }
    }
}

/// Live-Anzeige von L-Faux für den Kurveneditor (Audio-Thread schreibt, UI liest).
pub struct LfoAnzeige {
    /// Aktuelle Position des Playheads auf der Kurve (`0.0..=1.0`)
    pub phase: AtomF32,
    /// Aktueller geglätteter Modulationswert (`0.0..=1.0`)
    pub wert: AtomF32,
    /// Läuft der LFO-Playhead gerade aktiv (für 0-Hz-Idle in der Oberfläche)?
    pub aktiv: AtomicBool,
}

impl LfoAnzeige {
    pub fn neu() -> Self {
        LfoAnzeige { phase: AtomF32::neu(0.0), wert: AtomF32::neu(1.0), aktiv: AtomicBool::new(false) }
    }
}

impl Default for LfoAnzeige {
    fn default() -> Self {
        Self::neu()
    }
}

/// 64-Bit-TPT-SVF (Simper/Zavalishin): unbedingt stabil bei schneller LFO-Frequenzmodulation.
#[derive(Clone, Copy, Default)]
struct SvfKanal {
    ic1: f64,
    ic2: f64,
}

impl SvfKanal {
    #[inline]
    fn zuruecksetzen(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }

    #[inline]
    fn schritt_k(&mut self, x: f64, a1: f64, a2: f64, a3: f64, k: f64, typ: LfoFilterTyp) -> f64 {
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        match typ {
            LfoFilterTyp::Tiefpass => v2,
            LfoFilterTyp::Bandpass => v1,
            LfoFilterTyp::Hochpass => x - k * v1 - v2,
        }
    }

    #[inline]
    fn heilen(&mut self) {
        if !self.ic1.is_finite() || !self.ic2.is_finite() || self.ic1.abs() > 1e6 || self.ic2.abs() > 1e6 {
            self.zuruecksetzen();
        }
    }
}

/// Glättungszeit für Parameteränderungen in Sekunden (verhindert Zipper-Noise).
const PARAM_GLATT_S: f64 = 0.010;
/// Maximale Oktavenmodulation der Filter-Cutoff-Frequenz bei `filter_mod = ±1.0`.
const FILTER_MOD_OKTAVEN: f64 = 4.0;

/// Echtzeit-L-Faux (`osynth-geraete`).
pub struct LfoTool {
    abtastrate: f64,
    bruecke: Option<Arc<LfoKurveBruecke>>,
    kurve: LfoKurveDaten,
    /// Abgelöste Box zur Freigabe außerhalb des Audio-Threads (`VonKern::Muell`)
    muell: Option<Box<LfoKurveDaten>>,

    // Parameter (Ziele & Rampen)
    sync: bool,
    rate_sync: LfoRate,
    rate_hz: f64,
    phase_offset: f64,
    swing: f64,
    glaettung_ms: f64,
    trigger: LfoTriggerModus,
    filter_typ: LfoFilterTyp,

    tiefe: Rampe,
    mix: Rampe,
    vol_an: Rampe,
    vol_tiefe: Rampe,
    filter_an: Rampe,
    filter_cutoff: LogRampe,
    filter_reso: Rampe,
    filter_mod: Rampe,
    pan_an: Rampe,
    pan_tiefe: Rampe,

    // Laufzeit-Phasenzustand
    transport_empfangen: bool,
    bpm: f64,
    spielt: bool,
    transport_schlag: f64,
    transport_neu: bool,
    phase_schlaege: f64,
    frei_phase: f64,
    midi_phase: f64,
    midi_aktiv: bool,

    // Geglätteter Kurvenausgang (Anti-Klick)
    env_glatt: f64,
    env_init: bool,

    // Stereo-Filter (64-Bit TPT-SVF)
    svf: [SvfKanal; 2],
}

impl LfoTool {
    pub fn neu(abtastrate: f64, bruecke: Option<Arc<LfoKurveBruecke>>) -> Self {
        let sr = abtastrate.max(1.0);
        let d = LfoEinstellung::default();
        let mut g = LfoTool {
            abtastrate: sr,
            bruecke,
            kurve: LfoKurveDaten::aus_punkten(&d.punkte),
            muell: None,
            sync: d.sync,
            rate_sync: d.rate_sync,
            rate_hz: d.rate_hz,
            phase_offset: d.phase,
            swing: d.swing,
            glaettung_ms: d.glaettung_ms,
            trigger: d.trigger,
            filter_typ: d.filter_typ,
            tiefe: Rampe::neu(d.tiefe, PARAM_GLATT_S, sr),
            mix: Rampe::neu(d.mix, PARAM_GLATT_S, sr),
            vol_an: Rampe::neu(if d.vol_an { 1.0 } else { 0.0 }, PARAM_GLATT_S, sr),
            vol_tiefe: Rampe::neu(d.vol_tiefe, PARAM_GLATT_S, sr),
            filter_an: Rampe::neu(if d.filter_an { 1.0 } else { 0.0 }, PARAM_GLATT_S, sr),
            filter_cutoff: LogRampe::neu(d.filter_cutoff_hz, PARAM_GLATT_S, sr),
            filter_reso: Rampe::neu(d.filter_resonanz, PARAM_GLATT_S, sr),
            filter_mod: Rampe::neu(d.filter_mod, PARAM_GLATT_S, sr),
            pan_an: Rampe::neu(if d.pan_an { 1.0 } else { 0.0 }, PARAM_GLATT_S, sr),
            pan_tiefe: Rampe::neu(d.pan_tiefe, PARAM_GLATT_S, sr),
            transport_empfangen: false,
            bpm: 120.0,
            spielt: true,
            transport_schlag: 0.0,
            transport_neu: false,
            phase_schlaege: 0.0,
            frei_phase: 0.0,
            midi_phase: 0.0,
            midi_aktiv: false,
            env_glatt: 1.0,
            env_init: false,
            svf: [SvfKanal::default(); 2],
        };
        // Initiale Kurve direkt beim Anlegen (außerhalb des Audio-Threads) übernehmen
        g.kurve_abholen_initial();
        g
    }

    fn kurve_abholen_initial(&mut self) {
        if let Some(b) = &self.bruecke
            && let Some(neu) = b.holen()
        {
            self.kurve = *neu;
        }
    }

    #[inline]
    fn kurve_abholen_rt(&mut self) {
        if self.muell.is_some() {
            return;
        }
        if let Some(b) = &self.bruecke
            && let Some(mut neu) = b.holen()
        {
            std::mem::swap(&mut self.kurve, &mut *neu);
            self.muell = Some(neu);
        }
    }

    #[inline]
    fn glatt_alpha(&self) -> f64 {
        let ms = self.glaettung_ms.clamp(0.0, 50.0);
        if ms <= 1e-4 {
            1.0
        } else {
            let tau = ms * 0.001 * 0.35;
            1.0 - (-1.0 / (tau * self.abtastrate)).exp()
        }
    }

    #[inline]
    fn aktuelle_phase_und_wert(&self) -> (f64, f64) {
        match self.trigger {
            LfoTriggerModus::Transport => {
                let p_roh = if self.sync {
                    let zyklus = self.rate_sync.schlaege().max(1e-6);
                    (self.phase_schlaege / zyklus + self.phase_offset).rem_euclid(1.0)
                } else {
                    (self.frei_phase + self.phase_offset).rem_euclid(1.0)
                };
                let p = lfo_swing_phase(p_roh, self.swing);
                (p, lfo_kurve_wert(self.kurve.slice(), p))
            }
            LfoTriggerModus::MidiRetrigger => {
                let p_roh = (self.midi_phase + self.phase_offset).rem_euclid(1.0);
                let p = lfo_swing_phase(p_roh, self.swing);
                (p, lfo_kurve_wert(self.kurve.slice(), p))
            }
            LfoTriggerModus::MidiOneShot => {
                let p_roh = (self.midi_phase + self.phase_offset).clamp(0.0, 1.0);
                let p = if p_roh >= 1.0 { 1.0 } else { lfo_swing_phase(p_roh, self.swing) };
                (p, lfo_kurve_wert_geklemmt(self.kurve.slice(), p))
            }
        }
    }

    #[inline]
    fn phase_vorruecken(&mut self) {
        let laeuft = self.spielt || !self.transport_empfangen;
        match self.trigger {
            LfoTriggerModus::Transport => {
                if self.sync {
                    if laeuft {
                        self.phase_schlaege += self.bpm / (60.0 * self.abtastrate);
                    }
                } else if laeuft {
                    self.frei_phase = (self.frei_phase + self.rate_hz / self.abtastrate).rem_euclid(1.0);
                }
            }
            LfoTriggerModus::MidiRetrigger => {
                if self.midi_aktiv {
                    let dp = if self.sync {
                        self.bpm / (60.0 * self.abtastrate * self.rate_sync.schlaege().max(1e-6))
                    } else {
                        self.rate_hz / self.abtastrate
                    };
                    self.midi_phase = (self.midi_phase + dp).rem_euclid(1.0);
                }
            }
            LfoTriggerModus::MidiOneShot => {
                if self.midi_aktiv {
                    let dp = if self.sync {
                        self.bpm / (60.0 * self.abtastrate * self.rate_sync.schlaege().max(1e-6))
                    } else {
                        self.rate_hz / self.abtastrate
                    };
                    self.midi_phase += dp;
                    if self.midi_phase >= 1.0 {
                        self.midi_phase = 1.0;
                        self.midi_aktiv = false;
                    }
                }
            }
        }
    }
}

impl Geraet for LfoTool {
    fn parameter(&mut self, id: u32, wert: f64) {
        use lfo_param::*;
        if !wert.is_finite() {
            return;
        }
        match id {
            SYNC => self.sync = wert >= 0.5,
            RATE_SYNC => self.rate_sync = LfoRate::aus_index(wert.round() as usize),
            RATE_HZ => self.rate_hz = wert.clamp(0.05, 40.0),
            PHASE => self.phase_offset = wert.clamp(0.0, 1.0),
            SWING => self.swing = wert.clamp(-0.5, 0.5),
            TIEFE => self.tiefe.ziel(wert.clamp(0.0, 1.0)),
            GLAETTUNG => self.glaettung_ms = wert.clamp(0.0, 50.0),
            MIX => self.mix.ziel(wert.clamp(0.0, 1.0)),
            VOL_AN => self.vol_an.ziel(if wert >= 0.5 { 1.0 } else { 0.0 }),
            VOL_TIEFE => self.vol_tiefe.ziel(wert.clamp(0.0, 1.0)),
            FILTER_AN => self.filter_an.ziel(if wert >= 0.5 { 1.0 } else { 0.0 }),
            FILTER_TYP => self.filter_typ = LfoFilterTyp::aus_index(wert.round() as usize),
            FILTER_CUTOFF => self.filter_cutoff.ziel(wert.clamp(20.0, 20_000.0)),
            FILTER_RESO => self.filter_reso.ziel(wert.clamp(0.0, 0.95)),
            FILTER_MOD => self.filter_mod.ziel(wert.clamp(-1.0, 1.0)),
            PAN_AN => self.pan_an.ziel(if wert >= 0.5 { 1.0 } else { 0.0 }),
            PAN_TIEFE => self.pan_tiefe.ziel(wert.clamp(-1.0, 1.0)),
            TRIGGER => self.trigger = LfoTriggerModus::aus_index(wert.round() as usize),
            _ => {}
        }
    }

    fn einrasten(&mut self) {
        self.kurve_abholen_initial();
        self.tiefe.einrasten();
        self.mix.einrasten();
        self.vol_an.einrasten();
        self.vol_tiefe.einrasten();
        self.filter_an.einrasten();
        self.filter_cutoff.einrasten();
        self.filter_reso.einrasten();
        self.filter_mod.einrasten();
        self.pan_an.einrasten();
        self.pan_tiefe.einrasten();
        let (_, w) = self.aktuelle_phase_und_wert();
        self.env_glatt = w;
        self.env_init = true;
    }

    fn transport(&mut self, bpm: f64, spielt: bool, schlag: f64) {
        self.transport_empfangen = true;
        if bpm.is_finite() && bpm > 0.0 {
            self.bpm = bpm.clamp(20.0, 999.0);
        }
        self.spielt = spielt;
        if schlag.is_finite() {
            self.transport_schlag = schlag.max(0.0);
            self.transport_neu = true;
        }
    }

    fn midi(&mut self, daten: [u8; 3]) {
        let status = daten[0] & 0xF0;
        let velocity = daten[2];
        if status == 0x90 && velocity > 0 {
            self.midi_phase = 0.0;
            self.midi_aktiv = true;
        }
    }

    fn alle_noten_aus(&mut self) {
        if self.trigger == LfoTriggerModus::MidiRetrigger {
            self.midi_aktiv = false;
        }
    }

    fn zuruecksetzen(&mut self) {
        self.svf[0].zuruecksetzen();
        self.svf[1].zuruecksetzen();
        self.env_init = false;
        self.midi_aktiv = false;
        self.midi_phase = 0.0;
    }

    fn muell_abholen(&mut self) -> Option<Box<dyn Any + Send>> {
        self.muell.take().map(|b| b as Box<dyn Any + Send>)
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], _sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        let _denorm = denormal::Schutz::an();
        self.kurve_abholen_rt();
        if self.transport_neu {
            self.phase_schlaege = self.transport_schlag;
            self.transport_neu = false;
        }

        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let alpha = self.glatt_alpha();
        let max_f = (0.45 * self.abtastrate).max(40.0);
        let pi_ueber_sr = PI / self.abtastrate;
        let mut letzte_phase = 0.0f64;
        let mut svf_last_f = -1.0f64;
        let mut svf_last_k = -1.0f64;
        let mut svf_a1 = 0.0f64;
        let mut svf_a2 = 0.0f64;
        let mut svf_a3 = 0.0f64;

        for i in 0..n {
            let (phase, roh) = self.aktuelle_phase_und_wert();
            letzte_phase = phase;
            if !self.env_init {
                self.env_glatt = roh;
                self.env_init = true;
            } else {
                self.env_glatt += alpha * (roh - self.env_glatt);
            }
            let env = self.env_glatt.clamp(0.0, 1.0);

            let tiefe = self.tiefe.weiter();
            let mix = self.mix.weiter();
            let vol_an = self.vol_an.weiter();
            let vol_tiefe = self.vol_tiefe.weiter();
            let filter_an = self.filter_an.weiter();
            let cutoff_basis = self.filter_cutoff.weiter();
            let reso = self.filter_reso.weiter();
            let filter_mod = self.filter_mod.weiter();
            let pan_an = self.pan_an.weiter();
            let pan_tiefe = self.pan_tiefe.weiter();

            let x_l = if l[i].is_finite() { l[i] as f64 } else { 0.0 };
            let x_r = if r[i].is_finite() { r[i] as f64 } else { 0.0 };
            let mut y_l = x_l;
            let mut y_r = x_r;

            // 1. Filter (64-Bit TPT-SVF, knackfrei überblendet bei Ein/Aus)
            if filter_an > 1e-6 {
                let oktaven = filter_mod * tiefe * (env * 2.0 - 1.0) * FILTER_MOD_OKTAVEN;
                let f = if oktaven == 0.0 {
                    cutoff_basis.clamp(20.0, max_f)
                } else {
                    (cutoff_basis * (oktaven * std::f64::consts::LN_2).exp()).clamp(20.0, max_f)
                };
                let k = (2.0 - 2.0 * reso).max(0.08);
                if (f - svf_last_f).abs() > 1e-6 || (k - svf_last_k).abs() > 1e-9 {
                    let g = (pi_ueber_sr * f).tan();
                    svf_a1 = 1.0 / (1.0 + g * (g + k));
                    svf_a2 = g * svf_a1;
                    svf_a3 = g * svf_a2;
                    svf_last_f = f;
                    svf_last_k = k;
                }
                let fl = self.svf[0].schritt_k(y_l, svf_a1, svf_a2, svf_a3, k, self.filter_typ);
                let fr = self.svf[1].schritt_k(y_r, svf_a1, svf_a2, svf_a3, k, self.filter_typ);
                y_l += (fl - y_l) * filter_an;
                y_r += (fr - y_r) * filter_an;
            } else {
                self.svf[0].zuruecksetzen();
                self.svf[1].zuruecksetzen();
            }

            // 2. Lautstärke / Gate
            if vol_an > 1e-6 {
                let eff_vol = (vol_tiefe * tiefe * vol_an).clamp(0.0, 1.0);
                let gain = 1.0 - eff_vol * (1.0 - env);
                y_l *= gain;
                y_r *= gain;
            }

            // 3. Stereo-Pan (konstante Leistung / Balance, Kurve 0 = links, 0,5 = Mitte, 1 = rechts)
            if pan_an > 1e-6 {
                let pan = ((env * 2.0 - 1.0) * pan_tiefe * tiefe * pan_an).clamp(-1.0, 1.0);
                if pan != 0.0 {
                    // Konstante Leistung mit Mittelpegel 1,0 (bei pan = 0 unverändert)
                    let winkel = (pan + 1.0) * (0.5 * FRAC_PI_2);
                    let (sin_w, cos_w) = winkel.sin_cos();
                    let bl = (cos_w * std::f64::consts::SQRT_2).min(1.0);
                    let br = (sin_w * std::f64::consts::SQRT_2).min(1.0);
                    y_l *= bl;
                    y_r *= br;
                }
            }

            // 4. Dry/Wet-Mix + Selbstheilung
            let out_l = x_l + (y_l - x_l) * mix;
            let out_r = x_r + (y_r - x_r) * mix;
            l[i] = if out_l.is_finite() { out_l as f32 } else { 0.0 };
            r[i] = if out_r.is_finite() { out_r as f32 } else { 0.0 };

            self.phase_vorruecken();
        }

        self.svf[0].heilen();
        self.svf[1].heilen();

        let laeuft = match self.trigger {
            LfoTriggerModus::Transport => self.spielt || !self.transport_empfangen,
            LfoTriggerModus::MidiRetrigger | LfoTriggerModus::MidiOneShot => self.midi_aktiv,
        };
        anzeige.lfo.phase.setzen(letzte_phase as f32);
        anzeige.lfo.wert.setzen(self.env_glatt as f32);
        anzeige.lfo.aktiv.store(laeuft, Ordering::Relaxed);
    }
}
