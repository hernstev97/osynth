//! # OSYNTH Sampler (OSY-99)
//!
//! Polyphoner Sampler nach dem Vorbild von Logic Pro Quick Sampler (`docs/sampler-recherche.md`):
//! - 4 Modi: Classic, One Shot, Slice (Transienten/Raster/Gleich/Manuell), Recorder (über Engine)
//! - Aliasingfreies Mipmap-Resampling (Halb-Oktav-Pyramide + 8-Tap-Kaiser-Sinc)
//! - 12 64-Bit-Filtermodelle (TPT-SVF & 4-Pol-ZDF-Ladder) mit 2×-Überabtastung + ADAA1-Drive
//! - 3 klickfreie Multimode-Hüllkurven (Pitch, Filter, Amp: AD/AR/AHD/ADSR/AHDSR)
//! - 2 LFOs (7 Wellenformen, Tempo-Sync, Fade, Phase, Poly/Mono, Key Trigger) + 8-Slot-Mod-Matrix
//! - Vollständiges MIDI (Note On/Off, Velocity, Pitchbend, Sustain CC64, Modwheel CC1, CC11, AT)
//!
//! Alle Audio-Methoden laufen ohne Speicherreservierung, ohne Sperren und ohne I/O.
use crate::{Anzeige, AtomF32, Geraet};
use osynth_modell::sampler::{
    FlexSpeed, HuellkurvenModus, LfoModus, LfoSyncRate, LfoWelle, LoopModus, ModQuelle, ModZiel, PolyphonieWahl, SAMPLER_MAX_STIMMEN,
    SAMPLER_MOD_SLOTS, SamplerFilterTyp, SamplerModus, SliceArt, SliceRaster, WiedergabeRichtung, sampler_param,
};
use std::any::Any;
use std::f64::consts::FRAC_PI_2;
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};

pub mod analyse;
pub mod filter;
pub mod mod_gen;
pub mod resampler;

pub use analyse::{OptimierungErgebnis, loop_suchen, nulldurchgang_suchen, optimieren, pegel_optimieren, slices_berechnen, stille_abschneiden, tempo_aus_loop_laenge, tonhoehe_erkennen};
pub use resampler::SamplerAudio;

use filter::{BatchFc, StereoFilter};
use mod_gen::{
    EnvParam, Huellkurve, LfoParam, LfoZustand, MOD_ZIEL_AMP, MOD_ZIEL_CUTOFF, MOD_ZIEL_DRIVE, MOD_ZIEL_LOOP, MOD_ZIEL_PAN,
    MOD_ZIEL_PITCH, MOD_ZIEL_RESO, ModQuellenWerte, ModSlotParam, exp2_schnell, fc_aus_oktaven_stueck, mod_auswerten, mod_ziel_bit,
};

/// Anzahl sichtbarer Abspielköpfe für die Wellenform-Anzeige in der Oberfläche.
pub const SAMPLER_KOEPFE_N: usize = 16;

/// Unveränderliche Sample- und Slice-Daten, die die Steuerung im Hintergrund vorbereitet
/// und lockfrei über [`SamplerBruecke`] an den Audio-Thread übergibt.
#[derive(Clone, Debug)]
pub struct SamplerDaten {
    /// Vorbereitetes Stereo-Audio (mit Mipmaps, auf Engine-Rate, ggf. über `osynth-stretch` gedehnt)
    pub audio: Arc<SamplerAudio>,
    /// Normierte Slice-Anfänge (0…1, aufsteigend)
    pub slices: Box<[f64]>,
    /// Ob `audio` bereits tempo-gedehnt vorliegt (`Follow Tempo` / `Speed`)
    pub gedehnt: bool,
}

/// Lockfreie Ein-Slot-Brücke für Sample- und Slice-Daten (Steuerung → Audio-Thread).
///
/// * Steuerung ruft [`Self::setzen`] auf: tauscht den Zeiger atomar; ein noch nicht abgeholter
///   Vorgänger wird direkt auf dem Nicht-Audio-Thread freigegeben.
/// * Audio-Thread ruft [`Self::holen`] auf: holt den Zeiger atomar ohne Allokation; der bisher
///   laufende Datensatz wandert über [`Geraet::muell_abholen`] zurück aus dem Audio-Thread.
pub struct SamplerBruecke {
    wartend: AtomicPtr<SamplerDaten>,
    generation: AtomicU32,
}

impl SamplerBruecke {
    pub fn neu() -> Self {
        SamplerBruecke { wartend: AtomicPtr::new(ptr::null_mut()), generation: AtomicU32::new(0) }
    }

    /// Steuerung (Nicht-Audio-Thread): neue Daten bereitstellen (`None` = Sample entladen).
    pub fn setzen(&self, daten: Option<SamplerDaten>) {
        let neu = match daten {
            Some(d) => Box::into_raw(Box::new(d)),
            None => Box::into_raw(Box::new(SamplerDaten {
                audio: Arc::new(SamplerAudio::neu(&[], &[], 48_000)),
                slices: Box::new([]),
                gedehnt: false,
            })),
        };
        let alt = self.wartend.swap(neu, Ordering::AcqRel);
        self.generation.fetch_add(1, Ordering::Release);
        if !alt.is_null() {
            // SAFETY: `alt` stammt aus `Box::into_raw` oben und wurde vom Audio-Thread nicht abgeholt.
            unsafe {
                drop(Box::from_raw(alt));
            }
        }
    }

    /// Audio-Thread: wartende Daten ohne Reservierung übernehmen.
    #[inline]
    pub fn holen(&self) -> Option<Box<SamplerDaten>> {
        let p = self.wartend.swap(ptr::null_mut(), Ordering::AcqRel);
        if p.is_null() {
            None
        } else {
            // SAFETY: `p` stammt aus `Box::into_raw` in `setzen`, gehört ab jetzt exklusiv hierher.
            Some(unsafe { Box::from_raw(p) })
        }
    }

    pub fn generation(&self) -> u32 {
        self.generation.load(Ordering::Acquire)
    }
}

impl Default for SamplerBruecke {
    fn default() -> Self {
        Self::neu()
    }
}

impl Drop for SamplerBruecke {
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

/// Echtzeit-Anzeige des Samplers (Audio-Thread schreibt, Oberfläche liest).
pub struct SamplerAnzeige {
    /// Normierte Abspielpositionen der aktiven Stimmen (0…1), `< 0` = frei
    pub abspielkoepfe: [AtomF32; SAMPLER_KOEPFE_N],
    /// Anzahl aktuell klingender Stimmen
    pub stimmen_aktiv: AtomicU32,
    /// Momentanwerte von LFO 1 und LFO 2 (−1…+1)
    pub lfo_wert: [AtomF32; 2],
    /// Eingangspegel im Recorder-Modus (links/rechts, linear)
    pub rec_pegel: [AtomF32; 2],
    /// Recorder-Zustand: 0 = aus, 1 = wartet auf Schwelle, 2 = nimmt auf
    pub rec_zustand: AtomicU32,
    /// Bisher aufgenommene Frames im laufenden Take
    pub rec_frames: AtomicU32,
}

impl SamplerAnzeige {
    pub fn neu() -> Self {
        SamplerAnzeige {
            abspielkoepfe: std::array::from_fn(|_| AtomF32::neu(-1.0)),
            stimmen_aktiv: AtomicU32::new(0),
            lfo_wert: [AtomF32::neu(0.0), AtomF32::neu(0.0)],
            rec_pegel: [AtomF32::neu(0.0), AtomF32::neu(0.0)],
            rec_zustand: AtomicU32::new(0),
            rec_frames: AtomicU32::new(0),
        }
    }
}

impl Default for SamplerAnzeige {
    fn default() -> Self {
        Self::neu()
    }
}

/// Kurze Entknack-Rampe (2,5 ms), wenn eine Stimme gestohlen oder hart abgeschnitten wird.
#[derive(Clone, Copy, Debug, Default)]
struct Entknack {
    l: f64,
    r: f64,
    rest: u32,
    gesamt: u32,
}

/// Eine Stimme im festen Stimmenpool (`SAMPLER_MAX_STIMMEN = 64`).
#[derive(Clone, Copy, Debug)]
struct Stimme {
    aktiv: bool,
    /// MIDI-Note, die diese Stimme ausgelöst hat
    note: u8,
    /// Taste noch gehalten (unabhängig vom Sustain-Pedal)
    taste_unten: bool,
    /// Durch Sustain-Pedal (CC64) gehalten, obwohl Taste losgelassen
    sustain_haelt: bool,
    /// Note wurde losgelassen (für LoopModus::Ausklang)
    losgelassen: bool,
    /// Alter (monoton steigender Zähler beim Auslösen) für Voice-Stealing
    alter: u64,
    /// Anschlagstärke 0…1
    anschlag: f64,
    /// Zufallswert dieser Note (−1…+1) für Mod-Matrix-Quelle „Zufall“
    zufall: f64,
    /// Aktuelle Position im Sample in Original-Frames
    pos: f64,
    /// Abspielrichtung (+1,0 vorwärts, −1,0 rückwärts; wechselt bei Ping-Pong)
    dir: f64,
    /// Effektive Start-/Endgrenzen dieser Stimme (normiert 0…1; im Slice-Modus der gewählte Slice)
    bereich_start: f64,
    bereich_ende: f64,
    /// Im Slice-Modus: spielt Slice ohne chromatische Tonhöhen-Transposition
    ist_slice: bool,
    /// Aktueller geglittener Pitch in Halbtönen relativ zu `root_key`
    pitch_aktuell: f64,
    pitch_ziel: f64,
    /// Hüllkurven
    pitch_env: Huellkurve,
    filter_env: Huellkurve,
    amp_env: Huellkurve,
    /// Poly-LFOs dieser Stimme
    lfo: [LfoZustand; 2],
    /// Stereo-Filter
    filter: StereoFilter,
    /// Letztes Ausgabesample (für klickfreies Stehlen)
    letztes_l: f64,
    letztes_r: f64,
    /// Gecachte Transzendent-Werte je Stimme (vermeidet `exp2`/`powf` bei unveränderten Werten)
    cache_ht: f64,
    cache_rate_rel: f64,
    cache_fc_okt: f64,
    cache_fc_mul: f64,
    cache_amp_db: f64,
    cache_amp_mul: f64,
}

impl Stimme {
    fn neu(idx: usize) -> Self {
        Stimme {
            aktiv: false,
            note: 60,
            taste_unten: false,
            sustain_haelt: false,
            losgelassen: false,
            alter: 0,
            anschlag: 1.0,
            zufall: 0.0,
            pos: 0.0,
            dir: 1.0,
            bereich_start: 0.0,
            bereich_ende: 1.0,
            ist_slice: false,
            pitch_aktuell: 0.0,
            pitch_ziel: 0.0,
            pitch_env: Huellkurve::default(),
            filter_env: Huellkurve::default(),
            amp_env: Huellkurve::default(),
            lfo: [LfoZustand::neu((idx as u64 + 1) * 101), LfoZustand::neu((idx as u64 + 1) * 313)],
            filter: StereoFilter::default(),
            letztes_l: 0.0,
            letztes_r: 0.0,
            cache_ht: f64::NAN,
            cache_rate_rel: 1.0,
            cache_fc_okt: f64::NAN,
            cache_fc_mul: 1.0,
            cache_amp_db: f64::NAN,
            cache_amp_mul: 1.0,
        }
    }
}

/// Alle gecachten Parameter des Samplers im Audio-Thread (keine Allokationen, schnelles Lesen).
#[derive(Clone, Debug)]
struct Parameter {
    modus: SamplerModus,
    start: f64,
    ende: f64,
    fade_in: f64,
    fade_out: f64,
    root_key: u8,
    root_tune_cent: f64,
    richtung: WiedergabeRichtung,
    loop_modus: LoopModus,
    loop_start: f64,
    loop_ende: f64,
    loop_xfade: f64,
    flex: bool,
    folgt_tempo: bool,
    speed: FlexSpeed,
    sample_gain_db: f64,
    slice_art: SliceArt,
    slice_empfindlichkeit: f64,
    slice_raster: SliceRaster,
    slice_anzahl: u8,
    slice_gate: bool,
    slice_bis_ende: bool,
    slice_start_taste: u8,

    pitch_grob: f64,
    pitch_fein: f64,
    pitch_glide_ms: f64,
    pitch_env_tiefe: f64,
    pitch_key_tracking: bool,
    pitch_bend_bereich: u8,

    filter_an: bool,
    filter_typ: SamplerFilterTyp,
    filter_cutoff_hz: f64,
    filter_reso: f64,
    filter_drive: f64,
    filter_env_tiefe: f64,
    filter_keyscale: f64,

    amp_pan: f64,
    amp_polyphonie: PolyphonieWahl,
    amp_pegel_db: f64,

    env: [EnvParam; 3],
    lfo: [LfoParam; 2],
    mod_slots: [ModSlotParam; SAMPLER_MOD_SLOTS],
}

impl Default for Parameter {
    fn default() -> Self {
        let mut p = Parameter {
            modus: SamplerModus::Classic,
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
            sample_gain_db: 0.0,
            slice_art: SliceArt::Transienten,
            slice_empfindlichkeit: 0.5,
            slice_raster: SliceRaster::Achtel,
            slice_anzahl: 8,
            slice_gate: false,
            slice_bis_ende: false,
            slice_start_taste: 36,
            pitch_grob: 0.0,
            pitch_fein: 0.0,
            pitch_glide_ms: 0.0,
            pitch_env_tiefe: 0.0,
            pitch_key_tracking: true,
            pitch_bend_bereich: 2,
            filter_an: false,
            filter_typ: SamplerFilterTyp::Lp12Sanft,
            filter_cutoff_hz: 20_000.0,
            filter_reso: 0.0,
            filter_drive: 0.0,
            filter_env_tiefe: 0.0,
            filter_keyscale: 0.0,
            amp_pan: 0.0,
            amp_polyphonie: PolyphonieWahl::Stimmen16,
            amp_pegel_db: 0.0,
            env: [EnvParam::default(); 3],
            lfo: [LfoParam::default(); 2],
            mod_slots: [ModSlotParam::default(); SAMPLER_MOD_SLOTS],
        };
        // Standard-Hüllkurven wie in `SamplerEinstellung::default()`
        p.env[0] = EnvParam { modus: HuellkurvenModus::Ad, decay_ms: 51.0, sustain: 0.0, release_ms: 0.0, ..Default::default() };
        p.env[1] = EnvParam { modus: HuellkurvenModus::Adsr, decay_ms: 109.0, sustain: 0.608, release_ms: 0.0, ..Default::default() };
        p.env[2] = EnvParam { modus: HuellkurvenModus::Adsr, decay_ms: 0.0, sustain: 1.0, release_ms: 131.0, vel: 24.0, ..Default::default() };
        p
    }
}

/// Laufzeit-Instanz des OSYNTH Samplers im Audio-Thread.
pub struct Sampler {
    sr: f64,
    param: Parameter,
    /// Verbindung zur Steuerung für Sample- und Slice-Updates (optional in reinen DSP-Tests)
    bruecke: Option<Arc<SamplerBruecke>>,
    daten: Option<Box<SamplerDaten>>,
    /// Abgelöste `SamplerDaten` für die Freigabe außerhalb des Audio-Threads (`muell_abholen`)
    muell: [Option<Box<SamplerDaten>>; 8],
    /// Fester Stimmenpool
    stimmen: Box<[Stimme; SAMPLER_MAX_STIMMEN]>,
    /// Kurze Entknack-Rampen für gestohlene Stimmen
    entknack: [Entknack; 8],
    entknack_idx: usize,
    /// Globale Mono-LFOs
    mono_lfo: [LfoZustand; 2],
    /// Geglättete globale Parameter (gegen Reißverschluss-Geräusche bei Automation)
    pegel_lin: f64,
    pegel_ziel: f64,
    pan_akt: f64,
    cutoff_akt: f64,
    glaett_a: f64,
    /// Aktive MIDI-Controller
    pitchbend: f64,   // −1…+1
    modwheel: f64,    // 0…1
    expression: f64,  // 0…1 (Standard 1,0)
    aftertouch: f64,  // 0…1
    sustain_an: bool,
    /// Zuletzt gespielter Pitch für Portamento/Glide
    letzter_pitch: Option<f64>,
    /// Monotoner Zähler für Stimmen-Alter & deterministischen Note-Zufall
    noten_zaehler: u64,
    rng: u64,
    /// Transport-Tempo (BPM) für LFO-Sync
    bpm: f64,
    /// Vorberechnetes Flag: ist mindestens ein Mod-Matrix-Slot belegt?
    hat_mod_matrix: bool,
    /// Bitmaske aller aktiven Modulationsziele (LFO 1/2 Direktziele + Mod-Matrix-Slots)
    mod_ziele: u32,
}

impl Sampler {
    pub fn neu(abtastrate: f64, bruecke: Option<Arc<SamplerBruecke>>) -> Self {
        let sr = abtastrate.max(8000.0);
        let stimmen: Vec<Stimme> = (0..SAMPLER_MAX_STIMMEN).map(Stimme::neu).collect();
        let stimmen: Box<[Stimme; SAMPLER_MAX_STIMMEN]> = stimmen.into_boxed_slice().try_into().expect("feste Stimmenzahl");
        let glaett_a = 1.0 - (-1.0 / (0.008 * sr)).exp(); // 8 ms Glättung
        Sampler {
            sr,
            param: Parameter::default(),
            bruecke,
            daten: None,
            muell: Default::default(),
            stimmen,
            entknack: [Entknack::default(); 8],
            entknack_idx: 0,
            mono_lfo: [LfoZustand::neu(17), LfoZustand::neu(43)],
            pegel_lin: 1.0,
            pegel_ziel: 1.0,
            pan_akt: 0.0,
            cutoff_akt: 20_000.0,
            glaett_a,
            pitchbend: 0.0,
            modwheel: 0.0,
            expression: 1.0,
            aftertouch: 0.0,
            sustain_an: false,
            letzter_pitch: None,
            noten_zaehler: 0,
            rng: 0x9e37_79b9_7f4a_7c15,
            bpm: 120.0,
            hat_mod_matrix: false,
            mod_ziele: 0,
        }
    }

    /// Direktes Setzen von Sample-Daten (für Tests / Messplatz ohne Brücke).
    pub fn daten_setzen(&mut self, daten: SamplerDaten) {
        self.daten = Some(Box::new(daten));
    }

    #[inline]
    fn naechster_zufall(&mut self) -> f64 {
        self.rng = self.rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let u = ((self.rng >> 33) as f64) / ((1u64 << 31) as f64);
        u * 2.0 - 1.0
    }

    #[inline]
    fn entknack_hinzufuegen(&mut self, l: f64, r: f64) {
        if l.abs() < 1e-6 && r.abs() < 1e-6 {
            return;
        }
        let gesamt = ((self.sr * 0.0025) as u32).max(8);
        self.entknack[self.entknack_idx] = Entknack { l, r, rest: gesamt, gesamt };
        self.entknack_idx = (self.entknack_idx + 1) % self.entknack.len();
    }

    fn daten_pruefen(&mut self) {
        let Some(bruecke) = &self.bruecke else { return };
        if let Some(neu) = bruecke.holen() {
            let alt = self.daten.replace(neu);
            if let Some(alt_box) = alt {
                if let Some(slot) = self.muell.iter_mut().find(|s| s.is_none()) {
                    *slot = Some(alt_box);
                } else {
                    // Nie im Audio-Thread freigeben
                    std::mem::forget(alt_box);
                }
            }
            // Laufende Stimmen weich abschließen, falls das neue Sample leer oder anders lang ist
            for idx in 0..self.stimmen.len() {
                if self.stimmen[idx].aktiv {
                    let (ll, lr) = (self.stimmen[idx].letztes_l, self.stimmen[idx].letztes_r);
                    self.stimmen[idx].aktiv = false;
                    self.entknack_hinzufuegen(ll, lr);
                }
            }
        }
    }

    fn pegel_aktualisieren(&mut self) {
        let gesamt_db = self.param.amp_pegel_db + self.param.sample_gain_db;
        self.pegel_ziel = if self.param.amp_pegel_db <= -59.9 { 0.0 } else { 10.0f64.powf(gesamt_db / 20.0) };
    }

    fn mod_flags_aktualisieren(&mut self) {
        self.hat_mod_matrix = false;
        let mut ziele = 0u32;
        for s in &self.param.mod_slots {
            if s.quelle != ModQuelle::Aus && s.ziel != ModZiel::Aus {
                self.hat_mod_matrix = true;
                ziele |= mod_ziel_bit(s.ziel);
            }
        }
        for lp in &self.param.lfo {
            if lp.an && lp.ziel != ModZiel::Aus {
                ziele |= mod_ziel_bit(lp.ziel);
            }
        }
        self.mod_ziele = ziele;
    }

    fn note_an(&mut self, note: u8, velocity: u8) {
        let Some(daten) = self.daten.as_ref() else { return };
        if daten.audio.ist_leer() {
            return;
        }
        let frames = daten.audio.frames as f64;
        let (bereich_start, bereich_ende, ist_slice) = match self.param.modus {
            SamplerModus::Slice => {
                let start_taste = self.param.slice_start_taste as isize;
                let idx = note as isize - start_taste;
                if idx < 0 || (idx as usize) >= daten.slices.len() {
                    return;
                }
                let raw_s0 = daten.slices[idx as usize];
                let s0 = if raw_s0.is_finite() { raw_s0.clamp(0.0, 0.9999) } else { 0.0 };
                let s1_min = (s0 + 1e-4).min(1.0);
                let raw_s1 = if self.param.slice_bis_ende {
                    self.param.ende
                } else {
                    daten.slices.get(idx as usize + 1).copied().unwrap_or(self.param.ende)
                };
                let s1 = if raw_s1.is_finite() { raw_s1.clamp(s1_min, 1.0) } else { 1.0 };
                (s0, s1, true)
            }
            SamplerModus::Recorder => return,
            SamplerModus::Classic | SamplerModus::OneShot => {
                let a = self.param.start.clamp(0.0, 0.9999);
                let b = self.param.ende.clamp((a + 1e-4).min(1.0), 1.0);
                (a, b, false)
            }
        };

        let anschlag = (velocity as f64 / 127.0).clamp(0.0, 1.0);
        let ziel_pitch = if !ist_slice && self.param.pitch_key_tracking {
            note as f64 - self.param.root_key as f64
        } else {
            0.0
        };

        // Mono / Legato prüfen: läuft schon eine gehaltene Stimme?
        if self.param.amp_polyphonie.ist_legato() {
            if let Some(st) = self.stimmen.iter_mut().find(|s| s.aktiv && (s.taste_unten || s.sustain_haelt)) {
                st.note = note;
                st.taste_unten = true;
                st.sustain_haelt = false;
                st.losgelassen = false;
                st.anschlag = anschlag;
                st.pitch_ziel = ziel_pitch;
                if self.param.pitch_glide_ms <= 0.1 {
                    st.pitch_aktuell = ziel_pitch;
                }
                self.letzter_pitch = Some(ziel_pitch);
                return;
            }
        }

        // Mono-LFOs bei Bedarf neu triggern (nur wenn keine andere Taste gehalten wird)
        let irgendeine_unten = self.stimmen.iter().any(|s| s.aktiv && s.taste_unten);
        if !irgendeine_unten {
            for i in 0..2 {
                if self.param.lfo[i].modus == LfoModus::Mono {
                    self.mono_lfo[i].ausloesen(&self.param.lfo[i]);
                }
            }
        }

        let max_st = self.param.amp_polyphonie.max_stimmen().clamp(1, SAMPLER_MAX_STIMMEN);
        // Freien Platz in `0..max_st` suchen, sonst klug stehlen (erst ausklingende, dann älteste)
        let platz = (0..max_st)
            .find(|&i| !self.stimmen[i].aktiv)
            .unwrap_or_else(|| {
                let mut bester = 0usize;
                let mut bester_rang = (2u8, f64::INFINITY, u64::MAX);
                for i in 0..max_st {
                    let s = &self.stimmen[i];
                    let gruppe = if !s.taste_unten && !s.sustain_haelt { 0u8 } else { 1u8 };
                    let rang = (gruppe, s.amp_env.wert(), s.alter);
                    if rang < bester_rang {
                        bester_rang = rang;
                        bester = i;
                    }
                }
                bester
            });

        // Falls wir eine laufende Stimme überschreiben: kurzes Entknacken einplanen
        if self.stimmen[platz].aktiv {
            let (ll, lr) = (self.stimmen[platz].letztes_l, self.stimmen[platz].letztes_r);
            self.entknack_hinzufuegen(ll, lr);
        }

        // Start-Modulation (z. B. Velocity/Random -> Sample Start) beim Anschlag auswerten
        self.noten_zaehler = self.noten_zaehler.wrapping_add(1);
        let zufall = self.naechster_zufall();
        let start_q = ModQuellenWerte {
            anschlag,
            tonhoehe: (note as f64 - 60.0) / 60.0,
            pitchbend: self.pitchbend,
            modwheel: self.modwheel,
            aftertouch: self.aftertouch,
            expression: self.expression,
            zufall,
            ..Default::default()
        };
        let start_mod = if self.hat_mod_matrix {
            mod_auswerten(&start_q, &self.param.lfo, &self.param.mod_slots)
        } else {
            Default::default()
        };
        let eff_start = (bereich_start + start_mod.sample_start * (bereich_ende - bereich_start)).clamp(bereich_start, (bereich_ende - 1e-4).max(bereich_start));
        let eff_ende = (bereich_ende + start_mod.sample_ende * (bereich_ende - bereich_start)).clamp((eff_start + 1e-4).min(1.0), 1.0);

        let rueckwaerts = self.param.richtung == WiedergabeRichtung::Rueckwaerts;
        let start_pos = if rueckwaerts { (eff_ende * frames - 1.0).max(eff_start * frames) } else { eff_start * frames };
        let start_pitch = if self.param.pitch_glide_ms > 0.1 {
            self.letzter_pitch.unwrap_or(ziel_pitch)
        } else {
            ziel_pitch
        };
        self.letzter_pitch = Some(ziel_pitch);

        let st = &mut self.stimmen[platz];
        st.aktiv = true;
        st.note = note;
        st.taste_unten = true;
        st.sustain_haelt = false;
        st.losgelassen = false;
        st.alter = self.noten_zaehler;
        st.anschlag = anschlag;
        st.zufall = zufall;
        st.pos = start_pos;
        st.dir = if rueckwaerts { -1.0 } else { 1.0 };
        st.bereich_start = eff_start;
        st.bereich_ende = eff_ende;
        st.ist_slice = ist_slice;
        st.pitch_aktuell = start_pitch;
        st.pitch_ziel = ziel_pitch;
        st.filter.zuruecksetzen();
        st.pitch_env.zuruecksetzen();
        st.filter_env.zuruecksetzen();
        st.amp_env.zuruecksetzen();
        st.pitch_env.ausloesen();
        st.filter_env.ausloesen();
        st.amp_env.ausloesen();
        st.lfo[0].ausloesen(&self.param.lfo[0]);
        st.lfo[1].ausloesen(&self.param.lfo[1]);
        st.letztes_l = 0.0;
        st.letztes_r = 0.0;
    }

    fn note_aus(&mut self, note: u8) {
        // One Shot und Slice ohne Gate ignorieren Note-Off (spielen vollständig zu Ende)
        let ignoriert = self.param.modus == SamplerModus::OneShot || (self.param.modus == SamplerModus::Slice && !self.param.slice_gate);
        for st in self.stimmen.iter_mut() {
            if st.aktiv && st.note == note && st.taste_unten {
                st.taste_unten = false;
                if ignoriert {
                    continue;
                }
                if self.sustain_an {
                    st.sustain_haelt = true;
                } else {
                    st.losgelassen = true;
                    st.pitch_env.loslassen(&self.param.env[0]);
                    st.filter_env.loslassen(&self.param.env[1]);
                    st.amp_env.loslassen(&self.param.env[2]);
                }
            }
        }
    }

    fn sustain_setzen(&mut self, an: bool) {
        let war_an = self.sustain_an;
        self.sustain_an = an;
        if war_an && !an {
            let ignoriert = self.param.modus == SamplerModus::OneShot || (self.param.modus == SamplerModus::Slice && !self.param.slice_gate);
            for st in self.stimmen.iter_mut() {
                if st.aktiv && st.sustain_haelt {
                    st.sustain_haelt = false;
                    if !ignoriert {
                        st.losgelassen = true;
                        st.pitch_env.loslassen(&self.param.env[0]);
                        st.filter_env.loslassen(&self.param.env[1]);
                        st.amp_env.loslassen(&self.param.env[2]);
                    }
                }
            }
        }
    }
}

/// Equal-Power-Überblendung (gleiche Leistung: cos² + sin² = 1).
#[inline]
fn gleichleistung(t: f64) -> (f64, f64) {
    let a = t.clamp(0.0, 1.0) * FRAC_PI_2;
    (a.cos(), a.sin())
}

impl Geraet for Sampler {
    fn parameter(&mut self, id: u32, w: f64) {
        use sampler_param::*;
        if !w.is_finite() {
            return;
        }
        let idx = w.round().max(0.0) as usize;
        match id {
            MODUS => self.param.modus = SamplerModus::aus_index(idx),
            START => self.param.start = w.clamp(0.0, 1.0),
            ENDE => self.param.ende = w.clamp(0.0, 1.0),
            FADE_IN => self.param.fade_in = w.clamp(0.0, 0.5),
            FADE_OUT => self.param.fade_out = w.clamp(0.0, 0.5),
            ROOT_KEY => self.param.root_key = idx.min(127) as u8,
            ROOT_TUNE => self.param.root_tune_cent = w.clamp(-50.0, 50.0),
            RICHTUNG => self.param.richtung = WiedergabeRichtung::aus_index(idx),
            LOOP_MODUS => self.param.loop_modus = LoopModus::aus_index(idx),
            LOOP_START => self.param.loop_start = w.clamp(0.0, 1.0),
            LOOP_ENDE => self.param.loop_ende = w.clamp(0.0, 1.0),
            LOOP_XFADE => self.param.loop_xfade = w.clamp(0.0, 0.5),
            FLEX => self.param.flex = w >= 0.5,
            FOLGT_TEMPO => self.param.folgt_tempo = w >= 0.5,
            SPEED => self.param.speed = FlexSpeed::aus_index(idx),
            SAMPLE_GAIN => {
                self.param.sample_gain_db = w.clamp(-24.0, 24.0);
                self.pegel_aktualisieren();
            }
            SLICE_ART => self.param.slice_art = SliceArt::aus_index(idx),
            SLICE_EMPFINDLICHKEIT => self.param.slice_empfindlichkeit = w.clamp(0.0, 1.0),
            SLICE_RASTER => self.param.slice_raster = SliceRaster::aus_index(idx),
            SLICE_ANZAHL => self.param.slice_anzahl = idx.clamp(2, 64) as u8,
            SLICE_GATE => self.param.slice_gate = w >= 0.5,
            SLICE_BIS_ENDE => self.param.slice_bis_ende = w >= 0.5,
            SLICE_START_TASTE => self.param.slice_start_taste = idx.min(127) as u8,

            PITCH_GROB => self.param.pitch_grob = w.round().clamp(-36.0, 36.0),
            PITCH_FEIN => self.param.pitch_fein = w.clamp(-50.0, 50.0),
            PITCH_GLIDE => self.param.pitch_glide_ms = w.clamp(0.0, 5000.0),
            PITCH_ENV_TIEFE => self.param.pitch_env_tiefe = w.clamp(-48.0, 48.0),
            PITCH_KEY_TRACK => self.param.pitch_key_tracking = w >= 0.5,
            PITCH_BEND_BEREICH => self.param.pitch_bend_bereich = idx.min(24) as u8,

            FILTER_AN => self.param.filter_an = w >= 0.5,
            FILTER_TYP => self.param.filter_typ = SamplerFilterTyp::aus_index(idx),
            FILTER_CUTOFF => self.param.filter_cutoff_hz = w.clamp(20.0, 20_000.0),
            FILTER_RESO => self.param.filter_reso = w.clamp(0.0, 1.0),
            FILTER_DRIVE => self.param.filter_drive = w.clamp(0.0, 1.0),
            FILTER_ENV_TIEFE => self.param.filter_env_tiefe = w.clamp(-1.0, 1.0),
            FILTER_KEYSCALE => self.param.filter_keyscale = w.clamp(0.0, 1.0),

            AMP_PAN => self.param.amp_pan = w.clamp(-1.0, 1.0),
            AMP_POLYPHONIE => {
                self.param.amp_polyphonie = PolyphonieWahl::aus_index(idx);
                let max_st = self.param.amp_polyphonie.max_stimmen();
                for st in self.stimmen[max_st..].iter_mut() {
                    if st.aktiv {
                        st.amp_env.schnell_aus();
                    }
                }
            }
            AMP_PEGEL => {
                self.param.amp_pegel_db = w.clamp(-60.0, 12.0);
                self.pegel_aktualisieren();
            }

            id if (ENV_BASIS..ENV_BASIS + 3 * ENV_SCHRITT).contains(&id) => {
                let nr = ((id - ENV_BASIS) / ENV_SCHRITT) as usize;
                let f = (id - ENV_BASIS) % ENV_SCHRITT;
                let e = &mut self.param.env[nr];
                match f {
                    ENV_MODUS => e.modus = HuellkurvenModus::aus_index(idx),
                    ENV_ATTACK => e.attack_ms = w.clamp(0.0, 10_000.0),
                    ENV_HOLD => e.hold_ms = w.clamp(0.0, 10_000.0),
                    ENV_DECAY => e.decay_ms = w.clamp(0.0, 10_000.0),
                    ENV_SUSTAIN => e.sustain = w.clamp(0.0, 1.0),
                    ENV_RELEASE => e.release_ms = w.clamp(0.0, 10_000.0),
                    ENV_VEL => e.vel = if nr == 2 { w.clamp(0.0, 48.0) } else { w.clamp(0.0, 1.0) },
                    ENV_ATTACK_KURVE => e.set_attack_kurve(w),
                    ENV_DECAY_KURVE => e.set_decay_kurve(w),
                    ENV_RELEASE_KURVE => e.set_release_kurve(w),
                    _ => {}
                }
            }
            id if (LFO_BASIS..LFO_BASIS + 2 * LFO_SCHRITT).contains(&id) => {
                let nr = ((id - LFO_BASIS) / LFO_SCHRITT) as usize;
                let f = (id - LFO_BASIS) % LFO_SCHRITT;
                let l = &mut self.param.lfo[nr];
                match f {
                    LFO_AN => l.an = w >= 0.5,
                    LFO_RATE_HZ => l.rate_hz = w.clamp(0.01, 40.0),
                    LFO_SYNC => l.sync = w >= 0.5,
                    LFO_SYNC_RATE => l.sync_rate = LfoSyncRate::aus_index(idx),
                    LFO_FADE => l.fade_ms = w.clamp(-10_000.0, 10_000.0),
                    LFO_PHASE => l.phase_grad = w.clamp(0.0, 360.0),
                    LFO_WELLE => l.welle = LfoWelle::aus_index(idx),
                    LFO_BIPOLAR => l.bipolar = w >= 0.5,
                    LFO_MODUS => l.modus = LfoModus::aus_index(idx),
                    LFO_KEY_TRIGGER => l.key_trigger = w >= 0.5,
                    LFO_TIEFE => l.tiefe = w.clamp(-1.0, 1.0),
                    LFO_VIA => l.via = ModQuelle::aus_index(idx),
                    LFO_ZIEL => l.ziel = ModZiel::aus_index(idx),
                    _ => {}
                }
                self.mod_flags_aktualisieren();
            }
            id if (MOD_BASIS..MOD_BASIS + (SAMPLER_MOD_SLOTS as u32) * MOD_SCHRITT).contains(&id) => {
                let nr = ((id - MOD_BASIS) / MOD_SCHRITT) as usize;
                let f = (id - MOD_BASIS) % MOD_SCHRITT;
                let m = &mut self.param.mod_slots[nr];
                match f {
                    MOD_QUELLE => m.quelle = ModQuelle::aus_index(idx),
                    MOD_VIA => m.via = ModQuelle::aus_index(idx),
                    MOD_ZIEL => m.ziel = ModZiel::aus_index(idx),
                    MOD_TIEFE => m.tiefe = w.clamp(-1.0, 1.0),
                    MOD_VIA_MIN => m.via_min = w.clamp(-1.0, 1.0),
                    _ => {}
                }
                self.mod_flags_aktualisieren();
            }
            _ => {}
        }
    }

    fn einrasten(&mut self) {
        self.pegel_aktualisieren();
        self.pegel_lin = self.pegel_ziel;
        self.pan_akt = self.param.amp_pan;
        self.cutoff_akt = self.param.filter_cutoff_hz;
        self.mod_flags_aktualisieren();
    }

    fn midi(&mut self, d: [u8; 3]) {
        self.daten_pruefen();
        let status = d[0] & 0xF0;
        match status {
            0x90 => {
                let note = d[1] & 0x7F;
                let vel = d[2] & 0x7F;
                if vel == 0 {
                    self.note_aus(note);
                } else {
                    self.note_an(note, vel);
                }
            }
            0x80 => {
                self.note_aus(d[1] & 0x7F);
            }
            0xB0 => {
                let cc = d[1] & 0x7F;
                let val = d[2] & 0x7F;
                match cc {
                    1 => self.modwheel = val as f64 / 127.0,
                    11 => self.expression = val as f64 / 127.0,
                    64 => self.sustain_setzen(val >= 64),
                    120 => self.zuruecksetzen(), // All Sound Off
                    123 => self.alle_noten_aus(), // All Notes Off
                    _ => {}
                }
            }
            0xD0 => {
                self.aftertouch = (d[1] & 0x7F) as f64 / 127.0;
            }
            0xE0 => {
                let raw = ((d[2] & 0x7F) as i32) << 7 | (d[1] & 0x7F) as i32;
                self.pitchbend = ((raw - 8192) as f64 / 8192.0).clamp(-1.0, 1.0);
            }
            _ => {}
        }
    }

    fn transport(&mut self, bpm: f64, _spielt: bool, _schlag: f64) {
        if bpm.is_finite() && bpm > 1.0 {
            self.bpm = bpm;
        }
    }

    fn alle_noten_aus(&mut self) {
        self.sustain_an = false;
        for st in self.stimmen.iter_mut() {
            if st.aktiv {
                st.taste_unten = false;
                st.sustain_haelt = false;
                st.losgelassen = true;
                st.amp_env.schnell_aus();
                st.filter_env.schnell_aus();
                st.pitch_env.schnell_aus();
            }
        }
    }

    fn zuruecksetzen(&mut self) {
        self.sustain_an = false;
        self.pitchbend = 0.0;
        self.letzter_pitch = None;
        for st in self.stimmen.iter_mut() {
            st.aktiv = false;
            st.taste_unten = false;
            st.sustain_haelt = false;
            st.filter.zuruecksetzen();
            st.amp_env.zuruecksetzen();
            st.filter_env.zuruecksetzen();
            st.pitch_env.zuruecksetzen();
            st.letztes_l = 0.0;
            st.letztes_r = 0.0;
        }
        for e in self.entknack.iter_mut() {
            e.rest = 0;
        }
    }

    fn muell_abholen(&mut self) -> Option<Box<dyn Any + Send>> {
        for slot in self.muell.iter_mut() {
            if let Some(alt) = slot.take() {
                return Some(alt);
            }
        }
        None
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], _sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        self.daten_pruefen();
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        // Instrument erzeugt seinen eigenen Ausgang (Puffer vorher leeren)
        l[..n].fill(0.0);
        r[..n].fill(0.0);

        let hat_audio = self.daten.as_ref().is_some_and(|d| !d.audio.ist_leer());
        let sr = self.sr;
        let bpm = self.bpm;
        let max_st = self.param.amp_polyphonie.max_stimmen().clamp(1, SAMPLER_MAX_STIMMEN);
        let hat_aktive_stimmen = hat_audio && self.stimmen[..max_st].iter().any(|s| s.aktiv);
        let hat_entknack = self.entknack.iter().any(|e| e.rest > 0);
        // Leerlauf-Schnellpfad: keine Stimme aktiv und keine Ausblende mehr offen
        if !hat_aktive_stimmen && !hat_entknack {
            let lfo_an = [self.param.lfo[0].an, self.param.lfo[1].an];
            for _ in 0..n {
                self.pegel_lin += (self.pegel_ziel - self.pegel_lin) * self.glaett_a;
                self.pan_akt += (self.param.amp_pan - self.pan_akt) * self.glaett_a;
                self.cutoff_akt += (self.param.filter_cutoff_hz - self.cutoff_akt) * self.glaett_a;
                if lfo_an[0] && self.param.lfo[0].modus == LfoModus::Mono {
                    let _ = self.mono_lfo[0].schritt(&self.param.lfo[0], sr, bpm, 0.0);
                }
                if lfo_an[1] && self.param.lfo[1].modus == LfoModus::Mono {
                    let _ = self.mono_lfo[1].schritt(&self.param.lfo[1], sr, bpm, 0.0);
                }
            }
            anzeige.sampler.stimmen_aktiv.store(0, Ordering::Relaxed);
            for k in 0..2 {
                let w = if self.param.lfo[k].modus == LfoModus::Mono { self.mono_lfo[k].wert as f32 } else { 0.0 };
                anzeige.sampler.lfo_wert[k].setzen(w);
            }
            for slot in anzeige.sampler.abspielkoepfe.iter() {
                slot.setzen(-1.0);
            }
            return;
        }
        let sinc_tab = resampler::sinc_tabelle_holen();
        let glide_coeff = if self.param.pitch_glide_ms > 0.1 {
            1.0 - (-1.0 / (self.param.pitch_glide_ms * 0.001 * sr)).exp()
        } else {
            1.0
        };
        let speed_faktor = if (self.param.flex || self.param.folgt_tempo) && !self.daten.as_ref().is_some_and(|d| d.gedehnt) {
            self.param.speed.faktor()
        } else {
            1.0
        };
        let lfo_an = [self.param.lfo[0].an, self.param.lfo[1].an];
        let lfo_hat_mod = (lfo_an[0] && self.param.lfo[0].ziel != ModZiel::Aus) || (lfo_an[1] && self.param.lfo[1].ziel != ModZiel::Aus);
        let mod_aktiv = self.hat_mod_matrix || lfo_hat_mod;
        let mod_ziele = self.mod_ziele;
        // Direkt-LFO-Schnellpfad: keine Mod-Matrix-Slots aktiv und kein zeitvariantes LFO-Via
        let lfo_via_einfach = |lp: &LfoParam| -> bool {
            !matches!(
                lp.via,
                ModQuelle::Lfo1 | ModQuelle::Lfo2 | ModQuelle::PitchEnv | ModQuelle::FilterEnv | ModQuelle::AmpEnv
            )
        };
        let nur_direkt_lfo = !self.hat_mod_matrix && lfo_hat_mod && lfo_via_einfach(&self.param.lfo[0]) && lfo_via_einfach(&self.param.lfo[1]);

        // In 64-Sample-Stücken rechnen: gestufte Stack-Puffer (streng null Heap, L1-Cache-freundlich,
        // exakt blockgrößen-invariant bis Blockgröße 1).
        const STUECK: usize = 64;
        let mut g_pegel = [0.0f64; STUECK];
        let mut g_pan = [0.0f64; STUECK];
        let mut g_pan_l = [0.0f64; STUECK];
        let mut g_pan_r = [0.0f64; STUECK];
        let mut g_cutoff = [0.0f64; STUECK];
        let mut g_mono0 = [0.0f64; STUECK];
        let mut g_mono1 = [0.0f64; STUECK];
        let mut akk_l = [0.0f64; STUECK];
        let mut akk_r = [0.0f64; STUECK];

        // Wiederverwendete Stimmen-Stack-Puffer (bleiben im L1-Cache; Batch von bis zu 4 Mono- bzw. 2 Stereo-Stimmen)
        let mut f_env_buf = [0.0f64; STUECK];
        let mut p_env_buf = [0.0f64; STUECK];
        let mut lfo0_buf = [0.0f64; STUECK];
        let mut lfo1_buf = [0.0f64; STUECK];
        let mut okt_buf = [0.0f64; STUECK];
        let mut reso_buf = [0.0f64; STUECK];
        let mut drive_buf = [0.0f64; STUECK];
        let mut mod_pitch = [0.0f64; STUECK];
        let mut mod_cutoff = [0.0f64; STUECK];
        let mut mod_reso = [0.0f64; STUECK];
        let mut mod_drive = [0.0f64; STUECK];
        let mut mod_amp = [0.0f64; STUECK];
        let mut mod_pan = [0.0f64; STUECK];
        let mut mod_ls = [0.0f64; STUECK];
        let mut mod_llen = [0.0f64; STUECK];
        let mut mod_lpos = [0.0f64; STUECK];

        let mut b_a_env = [[0.0f64; STUECK]; 4];
        let mut b_sig_l = [[0.0f64; STUECK]; 4];
        let mut b_sig_r = [[0.0f64; STUECK]; 2];
        let mut b_fc_buf = [[0.0f64; STUECK]; 4];
        let mut b_fc_konst = [false; 4];
        let mut b_fc_val = [0.0f64; 4];
        let mut b_amp = [1.0f64; 4];
        let mut b_idx = [0usize; 4];
        let mut b_beendet = [false; 4];

        let mut offset = 0usize;
        while offset < n {
            let m = (n - offset).min(STUECK);

            // 1. Globale Parameter & Mono-LFOs für dieses Stück vorrechnen
            if self.pegel_lin == self.pegel_ziel && self.pan_akt == self.param.amp_pan && self.cutoff_akt == self.param.filter_cutoff_hz {
                g_pegel[..m].fill(self.pegel_lin);
                g_pan[..m].fill(self.pan_akt);
                let w = (self.pan_akt.clamp(-1.0, 1.0) + 1.0) * 0.5 * FRAC_PI_2;
                g_pan_l[..m].fill(w.cos() * std::f64::consts::SQRT_2);
                g_pan_r[..m].fill(w.sin() * std::f64::consts::SQRT_2);
                g_cutoff[..m].fill(self.cutoff_akt);
            } else {
                let mut last_pan = f64::NAN;
                let mut last_pl = 1.0f64;
                let mut last_pr = 1.0f64;
                for i in 0..m {
                    self.pegel_lin += (self.pegel_ziel - self.pegel_lin) * self.glaett_a;
                    self.pan_akt += (self.param.amp_pan - self.pan_akt) * self.glaett_a;
                    self.cutoff_akt += (self.param.filter_cutoff_hz - self.cutoff_akt) * self.glaett_a;
                    g_pegel[i] = self.pegel_lin;
                    g_pan[i] = self.pan_akt;
                    if !last_pan.is_finite() || (self.pan_akt - last_pan).abs() > 1e-9 {
                        last_pan = self.pan_akt;
                        let w = (self.pan_akt.clamp(-1.0, 1.0) + 1.0) * 0.5 * FRAC_PI_2;
                        last_pl = w.cos() * std::f64::consts::SQRT_2;
                        last_pr = w.sin() * std::f64::consts::SQRT_2;
                    }
                    g_pan_l[i] = last_pl;
                    g_pan_r[i] = last_pr;
                    g_cutoff[i] = self.cutoff_akt;
                }
            }
            let g_cutoff_konst = g_cutoff[0] == g_cutoff[m - 1];
            if lfo_an[0] && self.param.lfo[0].modus == LfoModus::Mono {
                self.mono_lfo[0].schritt_stueck(&self.param.lfo[0], sr, bpm, &mut g_mono0[..m]);
            } else {
                g_mono0[..m].fill(0.0);
            }
            if lfo_an[1] && self.param.lfo[1].modus == LfoModus::Mono {
                self.mono_lfo[1].schritt_stueck(&self.param.lfo[1], sr, bpm, &mut g_mono1[..m]);
            } else {
                g_mono1[..m].fill(0.0);
            }
            akk_l[..m].fill(0.0);
            akk_r[..m].fill(0.0);

            // 2. Aktive Stimmen gestuft über das Stück rechnen (L1-Cache & echte Mono-Spur!)
            if hat_audio {
                let daten = self.daten.as_ref().expect("geprüft");
                let audio = &*daten.audio;
                let ist_mono = audio.mono;
                let frames_f = audio.frames as f64;
                let sr_ratio = audio.rate as f64 / sr;
                let rate_basis_mul = sr_ratio * speed_faktor;
                let pitch_global = self.param.pitch_grob
                    + (self.param.pitch_fein + self.param.root_tune_cent) * 0.01
                    + self.pitchbend * self.param.pitch_bend_bereich as f64;
                let filter_an = self.param.filter_an;
                let filter_typ = self.param.filter_typ;
                let hat_pitch_env = self.param.pitch_env_tiefe.abs() > 1e-6;
                let hat_filter_env = self.param.filter_env_tiefe.abs() > 1e-6;
                let loop_moeglich = self.param.modus == SamplerModus::Classic && self.param.loop_modus != LoopModus::Aus;
                let hat_mod_cut = (mod_ziele & MOD_ZIEL_CUTOFF) != 0;
                let hat_mod_reso = (mod_ziele & MOD_ZIEL_RESO) != 0;
                let hat_mod_drv = (mod_ziele & MOD_ZIEL_DRIVE) != 0;
                let hat_mod_amp = (mod_ziele & MOD_ZIEL_AMP) != 0;
                let hat_mod_pan = (mod_ziele & MOD_ZIEL_PAN) != 0;
                let kann_batchen = filter_an && !hat_mod_reso && !hat_mod_drv && !hat_mod_amp && !hat_mod_pan;
                let batch_ziel = if ist_mono { 4usize } else { 2usize };
                let mut b_len = 0usize;

                let reso_p = self.param.filter_reso;
                let drive_p = self.param.filter_drive;

                for st_idx in 0..max_st {
                    if !self.stimmen[st_idx].aktiv {
                        continue;
                    }
                    let slot = if kann_batchen { b_len } else { 0 };

                    // --- Stufe 1: Hüllkurven & Modulatoren für `0..m_eff` ---
                    let m_eff = self.stimmen[st_idx].amp_env.schritt_stueck_amp(&self.param.env[2], sr, &mut b_a_env[slot][..m]);
                    if m_eff == 0 {
                        let st = &mut self.stimmen[st_idx];
                        st.aktiv = false;
                        st.letztes_l = 0.0;
                        st.letztes_r = 0.0;
                        continue;
                    }
                    let amp_beendet = m_eff < m;

                    let p_env_konst = if hat_pitch_env || (mod_aktiv && !nur_direkt_lfo) {
                        self.stimmen[st_idx].pitch_env.schritt_stueck(&self.param.env[0], sr, &mut p_env_buf[..m_eff])
                    } else {
                        true
                    };
                    let f_env_konst = if (filter_an && hat_filter_env) || (mod_aktiv && !nur_direkt_lfo) {
                        self.stimmen[st_idx].filter_env.schritt_stueck(&self.param.env[1], sr, &mut f_env_buf[..m_eff])
                    } else {
                        true
                    };

                    let (s_anf, s_end, fade_in_f, fade_out_f, pitch_vel, f_vel, key_okt, vel_db, tonhoehe_norm, loop_aktiv) = {
                        let st = &self.stimmen[st_idx];
                        let s_anf = (st.bereich_start * frames_f).clamp(0.0, (frames_f - 1.0).max(0.0));
                        let s_end = (st.bereich_ende * frames_f).clamp((s_anf + 1.0).min(frames_f), frames_f);
                        let spanne = (s_end - s_anf).max(1.0);
                        let fade_in_f = (self.param.fade_in * frames_f).max(12.0).min(spanne * 0.5);
                        let fade_out_f = (self.param.fade_out * frames_f).max(12.0).min(spanne * 0.5);
                        let pitch_vel = 1.0 - self.param.env[0].vel * (1.0 - st.anschlag);
                        let f_vel = 1.0 - self.param.env[1].vel * (1.0 - st.anschlag);
                        let key_okt = (st.note as f64 - 60.0) / 12.0 * self.param.filter_keyscale;
                        let vel_db = -self.param.env[2].vel * (1.0 - st.anschlag);
                        let tonhoehe_norm = (st.note as f64 - 60.0) / 60.0;
                        let loop_aktiv = loop_moeglich && (s_end - s_anf) >= 4.0 && !(self.param.loop_modus == LoopModus::Ausklang && st.losgelassen);
                        (s_anf, s_end, fade_in_f, fade_out_f, pitch_vel, f_vel, key_okt, vel_db, tonhoehe_norm, loop_aktiv)
                    };

                    // LFOs & aktive Modulations-Ziele füllen
                    if mod_aktiv {
                        if lfo_an[0] {
                            if self.param.lfo[0].modus == LfoModus::Mono {
                                lfo0_buf[..m_eff].copy_from_slice(&g_mono0[..m_eff]);
                            } else {
                                self.stimmen[st_idx].lfo[0].schritt_stueck(&self.param.lfo[0], sr, bpm, &mut lfo0_buf[..m_eff]);
                            }
                        } else {
                            lfo0_buf[..m_eff].fill(0.0);
                        }
                        if lfo_an[1] {
                            if self.param.lfo[1].modus == LfoModus::Mono {
                                lfo1_buf[..m_eff].copy_from_slice(&g_mono1[..m_eff]);
                            } else {
                                self.stimmen[st_idx].lfo[1].schritt_stueck(&self.param.lfo[1], sr, bpm, &mut lfo1_buf[..m_eff]);
                            }
                        } else {
                            lfo1_buf[..m_eff].fill(0.0);
                        }

                        if nur_direkt_lfo {
                            if (mod_ziele & MOD_ZIEL_PITCH) != 0 {
                                mod_pitch[..m_eff].fill(0.0);
                            }
                            if hat_mod_cut {
                                mod_cutoff[..m_eff].fill(0.0);
                            }
                            if hat_mod_reso {
                                mod_reso[..m_eff].fill(0.0);
                            }
                            if hat_mod_drv {
                                mod_drive[..m_eff].fill(0.0);
                            }
                            if hat_mod_amp {
                                mod_amp[..m_eff].fill(0.0);
                            }
                            if hat_mod_pan {
                                mod_pan[..m_eff].fill(0.0);
                            }
                            if (mod_ziele & MOD_ZIEL_LOOP) != 0 {
                                mod_ls[..m_eff].fill(0.0);
                                mod_llen[..m_eff].fill(0.0);
                                mod_lpos[..m_eff].fill(0.0);
                            }
                            let konst_q = ModQuellenWerte {
                                anschlag: self.stimmen[st_idx].anschlag,
                                tonhoehe: tonhoehe_norm,
                                pitchbend: self.pitchbend,
                                modwheel: self.modwheel,
                                aftertouch: self.aftertouch,
                                expression: self.expression,
                                zufall: self.stimmen[st_idx].zufall,
                                ..Default::default()
                            };
                            for k in 0..2 {
                                let lp = &self.param.lfo[k];
                                if !lp.an || lp.ziel == ModZiel::Aus {
                                    continue;
                                }
                                let via_f = if lp.via == ModQuelle::Aus { 1.0 } else { konst_q.wert(lp.via).clamp(0.0, 1.0) };
                                let tiefe = lp.tiefe * via_f;
                                if tiefe.abs() <= 1e-6 {
                                    continue;
                                }
                                let src = if k == 0 { &lfo0_buf[..m_eff] } else { &lfo1_buf[..m_eff] };
                                match lp.ziel {
                                    ModZiel::Pitch => {
                                        let sc = tiefe * 24.0;
                                        for i in 0..m_eff {
                                            mod_pitch[i] += src[i] * sc;
                                        }
                                    }
                                    ModZiel::PitchFein => {
                                        for i in 0..m_eff {
                                            mod_pitch[i] += src[i] * tiefe;
                                        }
                                    }
                                    ModZiel::FilterCutoff => {
                                        let sc = tiefe * 5.0;
                                        for i in 0..m_eff {
                                            mod_cutoff[i] += src[i] * sc;
                                        }
                                    }
                                    ModZiel::FilterReso => {
                                        for i in 0..m_eff {
                                            mod_reso[i] += src[i] * tiefe;
                                        }
                                    }
                                    ModZiel::FilterDrive => {
                                        for i in 0..m_eff {
                                            mod_drive[i] += src[i] * tiefe;
                                        }
                                    }
                                    ModZiel::AmpPegel => {
                                        let sc = tiefe * 24.0;
                                        for i in 0..m_eff {
                                            mod_amp[i] += src[i] * sc;
                                        }
                                    }
                                    ModZiel::AmpPan => {
                                        for i in 0..m_eff {
                                            mod_pan[i] += src[i] * tiefe;
                                        }
                                    }
                                    ModZiel::LoopStart => {
                                        for i in 0..m_eff {
                                            mod_ls[i] += src[i] * tiefe;
                                        }
                                    }
                                    ModZiel::LoopLaenge => {
                                        for i in 0..m_eff {
                                            mod_llen[i] += src[i] * tiefe;
                                        }
                                    }
                                    ModZiel::LoopPosition => {
                                        for i in 0..m_eff {
                                            mod_lpos[i] += src[i] * tiefe;
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        } else {
                            let st_anschlag = self.stimmen[st_idx].anschlag;
                            let st_zufall = self.stimmen[st_idx].zufall;
                            for i in 0..m_eff {
                                let q = ModQuellenWerte {
                                    lfo1: lfo0_buf[i],
                                    lfo2: lfo1_buf[i],
                                    pitch_env: p_env_buf[i],
                                    filter_env: f_env_buf[i],
                                    amp_env: b_a_env[slot][i],
                                    anschlag: st_anschlag,
                                    tonhoehe: tonhoehe_norm,
                                    pitchbend: self.pitchbend,
                                    modwheel: self.modwheel,
                                    aftertouch: self.aftertouch,
                                    expression: self.expression,
                                    zufall: st_zufall,
                                };
                                let mods = mod_auswerten(&q, &self.param.lfo, &self.param.mod_slots);
                                if (mod_ziele & MOD_ZIEL_PITCH) != 0 {
                                    mod_pitch[i] = mods.pitch_ht;
                                }
                                if hat_mod_cut {
                                    mod_cutoff[i] = mods.filter_cutoff_okt;
                                }
                                if hat_mod_reso {
                                    mod_reso[i] = mods.filter_reso;
                                }
                                if hat_mod_drv {
                                    mod_drive[i] = mods.filter_drive;
                                }
                                if hat_mod_amp {
                                    mod_amp[i] = mods.amp_db;
                                }
                                if hat_mod_pan {
                                    mod_pan[i] = mods.amp_pan;
                                }
                                if (mod_ziele & MOD_ZIEL_LOOP) != 0 {
                                    mod_ls[i] = mods.loop_start;
                                    mod_llen[i] = mods.loop_laenge;
                                    mod_lpos[i] = mods.loop_pos;
                                }
                            }
                        }
                    }

                    // --- Stufe 2: Resampling, Loop & Kantenblenden (`0..m_play`) ---
                    let st = &mut self.stimmen[st_idx];
                    let hat_mod_pitch = (mod_ziele & MOD_ZIEL_PITCH) != 0;
                    let hat_mod_loop = (mod_ziele & MOD_ZIEL_LOOP) != 0;
                    let pitch_konst = (!hat_pitch_env || p_env_konst)
                        && !hat_mod_pitch
                        && (glide_coeff == 1.0 || (st.pitch_ziel - st.pitch_aktuell).abs() == 0.0);

                    let mut m_play = m_eff;
                    let mut sample_beendet = false;
                    let mut innen_schnell = false;

                    if pitch_konst && !hat_mod_loop {
                        st.pitch_aktuell = st.pitch_ziel;
                        let p_val = if hat_pitch_env { p_env_buf[0] * self.param.pitch_env_tiefe * pitch_vel } else { 0.0 };
                        let gesamt_ht = (st.pitch_aktuell + pitch_global + p_val).clamp(-72.0, 72.0);
                        if !st.cache_ht.is_finite() || (gesamt_ht - st.cache_ht).abs() > 1e-7 {
                            st.cache_ht = gesamt_ht;
                            st.cache_rate_rel = exp2_schnell(gesamt_ht * (1.0 / 12.0));
                        }
                        let rate = st.cache_rate_rel * rate_basis_mul;
                        let step = st.dir * rate;

                        let (ls_f, le_f) = if loop_aktiv {
                            let base_ls = self.param.loop_start.clamp(st.bereich_start, st.bereich_ende.max(st.bereich_start));
                            let base_len = (self.param.loop_ende - self.param.loop_start).max(0.002);
                            let ls = (base_ls * frames_f).clamp(s_anf, (s_end - 4.0).max(s_anf));
                            let le = ((base_ls + base_len) * frames_f).clamp((ls + 4.0).min(s_end), s_end);
                            (ls, le)
                        } else {
                            (s_anf, s_end)
                        };

                        let pos_last_read = st.pos + step * (m_eff - 1) as f64;
                        let pos_after = st.pos + step * m_eff as f64;
                        let lo_read = st.pos.min(pos_last_read);
                        let hi_read = st.pos.max(pos_last_read);
                        let lo_all = lo_read.min(pos_after);
                        let hi_all = hi_read.max(pos_after);

                        let sauber = if lo_read >= s_anf + fade_in_f + 1e-6 {
                            if loop_aktiv {
                                let xf = if self.param.loop_xfade > 1e-4 {
                                    let x = ((le_f - ls_f) * self.param.loop_xfade).clamp(0.0, ((le_f - ls_f) * 0.5).max(0.0));
                                    if x >= 2.0 { x } else { 0.0 }
                                } else {
                                    0.0
                                };
                                let lo_grenze = ls_f + if self.param.loop_modus == LoopModus::Rueckwaerts { xf } else { 0.0 } + 1e-6;
                                let hi_grenze = le_f
                                    - if matches!(self.param.loop_modus, LoopModus::Vorwaerts | LoopModus::Ausklang) { xf } else { 0.0 }
                                    - 1e-6;
                                lo_all > lo_grenze && hi_all < hi_grenze
                            } else {
                                hi_read <= s_end - fade_out_f - 1e-6 && lo_all >= s_anf + 1e-6 && hi_all < s_end - 1e-6
                            }
                        } else {
                            false
                        };

                        if sauber {
                            innen_schnell = true;
                            if ist_mono {
                                st.pos = audio.lesen_stueck_mono(st.pos, step, rate, &mut b_sig_l[slot][..m_eff], sinc_tab);
                            } else {
                                st.pos = audio.lesen_stueck_stereo(st.pos, step, rate, &mut b_sig_l[slot][..m_eff], &mut b_sig_r[slot][..m_eff], sinc_tab);
                            }
                        }
                    }

                    if !innen_schnell {
                        for i in 0..m_eff {
                            st.pitch_aktuell += (st.pitch_ziel - st.pitch_aktuell) * glide_coeff;
                            let p_val = if hat_pitch_env { p_env_buf[i] * self.param.pitch_env_tiefe * pitch_vel } else { 0.0 };
                            let m_ht = if hat_mod_pitch { mod_pitch[i] } else { 0.0 };
                            let gesamt_ht = (st.pitch_aktuell + pitch_global + p_val + m_ht).clamp(-72.0, 72.0);
                            if !st.cache_ht.is_finite() || (gesamt_ht - st.cache_ht).abs() > 1e-7 {
                                st.cache_ht = gesamt_ht;
                                st.cache_rate_rel = exp2_schnell(gesamt_ht * (1.0 / 12.0));
                            }
                            let rate = st.cache_rate_rel * rate_basis_mul;

                            let (ls_f, le_f) = if loop_aktiv {
                                let (mls, mllen, mlpos) = if hat_mod_loop { (mod_ls[i], mod_llen[i], mod_lpos[i]) } else { (0.0, 0.0, 0.0) };
                                let base_ls = (self.param.loop_start + mls + mlpos).clamp(st.bereich_start, st.bereich_ende.max(st.bereich_start));
                                let base_len = (self.param.loop_ende - self.param.loop_start).max(0.002) * (1.0 + mllen).clamp(0.05, 4.0);
                                let ls = (base_ls * frames_f).clamp(s_anf, (s_end - 4.0).max(s_anf));
                                let le = ((base_ls + base_len) * frames_f).clamp((ls + 4.0).min(s_end), s_end);
                                (ls, le)
                            } else {
                                (s_anf, s_end)
                            };

                            if ist_mono {
                                let mut sl = audio.lesen_mono_mit(st.pos, rate, sinc_tab);
                                if loop_aktiv && self.param.loop_xfade > 1e-4 {
                                    let xf = ((le_f - ls_f) * self.param.loop_xfade).clamp(0.0, ((le_f - ls_f) * 0.5).max(0.0));
                                    if xf >= 2.0 {
                                        match self.param.loop_modus {
                                            LoopModus::Vorwaerts | LoopModus::Ausklang if st.dir > 0.0 && st.pos >= le_f - xf && st.pos < le_f => {
                                                let t = (st.pos - (le_f - xf)) / xf;
                                                let in_pos = if ls_f >= xf { ls_f - xf + (st.pos - (le_f - xf)) } else { ls_f + (st.pos - (le_f - xf)) };
                                                let il = audio.lesen_mono_mit(in_pos, rate, sinc_tab);
                                                let (go, gi) = gleichleistung(t);
                                                sl = sl * go + il * gi;
                                            }
                                            LoopModus::Rueckwaerts if st.dir < 0.0 && st.pos <= ls_f + xf && st.pos > ls_f => {
                                                let t = (ls_f + xf - st.pos) / xf;
                                                let in_pos = (le_f + xf - (ls_f + xf - st.pos)).min(frames_f - 1.0);
                                                let il = audio.lesen_mono_mit(in_pos, rate, sinc_tab);
                                                let (go, gi) = gleichleistung(t);
                                                sl = sl * go + il * gi;
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                                let rel_a = st.pos - s_anf;
                                if rel_a < fade_in_f {
                                    sl *= (rel_a / fade_in_f).clamp(0.0, 1.0);
                                }
                                if !loop_aktiv {
                                    let rel_b = s_end - st.pos;
                                    if rel_b < fade_out_f {
                                        sl *= (rel_b / fade_out_f).clamp(0.0, 1.0);
                                    }
                                }
                                b_sig_l[slot][i] = sl;
                            } else {
                                let (mut sl, mut sr_ch) = audio.lesen_mit(st.pos, rate, sinc_tab);
                                if loop_aktiv && self.param.loop_xfade > 1e-4 {
                                    let xf = ((le_f - ls_f) * self.param.loop_xfade).clamp(0.0, ((le_f - ls_f) * 0.5).max(0.0));
                                    if xf >= 2.0 {
                                        match self.param.loop_modus {
                                            LoopModus::Vorwaerts | LoopModus::Ausklang if st.dir > 0.0 && st.pos >= le_f - xf && st.pos < le_f => {
                                                let t = (st.pos - (le_f - xf)) / xf;
                                                let in_pos = if ls_f >= xf { ls_f - xf + (st.pos - (le_f - xf)) } else { ls_f + (st.pos - (le_f - xf)) };
                                                let (il, ir) = audio.lesen_mit(in_pos, rate, sinc_tab);
                                                let (go, gi) = gleichleistung(t);
                                                sl = sl * go + il * gi;
                                                sr_ch = sr_ch * go + ir * gi;
                                            }
                                            LoopModus::Rueckwaerts if st.dir < 0.0 && st.pos <= ls_f + xf && st.pos > ls_f => {
                                                let t = (ls_f + xf - st.pos) / xf;
                                                let in_pos = (le_f + xf - (ls_f + xf - st.pos)).min(frames_f - 1.0);
                                                let (il, ir) = audio.lesen_mit(in_pos, rate, sinc_tab);
                                                let (go, gi) = gleichleistung(t);
                                                sl = sl * go + il * gi;
                                                sr_ch = sr_ch * go + ir * gi;
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                                let rel_a = st.pos - s_anf;
                                if rel_a < fade_in_f {
                                    let k = (rel_a / fade_in_f).clamp(0.0, 1.0);
                                    sl *= k;
                                    sr_ch *= k;
                                }
                                if !loop_aktiv {
                                    let rel_b = s_end - st.pos;
                                    if rel_b < fade_out_f {
                                        let k = (rel_b / fade_out_f).clamp(0.0, 1.0);
                                        sl *= k;
                                        sr_ch *= k;
                                    }
                                }
                                b_sig_l[slot][i] = sl;
                                b_sig_r[slot][i] = sr_ch;
                            }

                            // Position weiterschalten & Loop / Sample-Ende prüfen
                            st.pos += st.dir * rate;
                            if loop_aktiv {
                                let loop_len = (le_f - ls_f).max(1.0);
                                match self.param.loop_modus {
                                    LoopModus::Vorwaerts | LoopModus::Ausklang => {
                                        if st.dir > 0.0 && st.pos >= le_f {
                                            st.pos = ls_f + (st.pos - le_f) % loop_len;
                                        } else if st.dir < 0.0 && st.pos < ls_f {
                                            st.pos = le_f - (ls_f - st.pos) % loop_len;
                                        }
                                    }
                                    LoopModus::Rueckwaerts => {
                                        if st.pos >= le_f {
                                            st.dir = -1.0;
                                            st.pos = le_f - (st.pos - le_f).min(loop_len - 1e-6);
                                        } else if st.pos <= ls_f {
                                            st.dir = -1.0;
                                            st.pos = le_f - (ls_f - st.pos) % loop_len;
                                        }
                                    }
                                    LoopModus::Wechselnd => {
                                        if st.pos >= le_f {
                                            st.dir = -1.0;
                                            st.pos = (le_f - (st.pos - le_f)).clamp(ls_f, le_f);
                                        } else if st.pos <= ls_f {
                                            st.dir = 1.0;
                                            st.pos = (ls_f + (ls_f - st.pos)).clamp(ls_f, le_f);
                                        }
                                    }
                                    LoopModus::Aus => {}
                                }
                            } else if (st.dir > 0.0 && st.pos >= s_end) || (st.dir < 0.0 && st.pos < s_anf) {
                                m_play = i + 1;
                                sample_beendet = true;
                                break;
                            }
                        }
                    }

                    // --- Stufe 3 & 4: Batch-Pfad (4 Mono- bzw. 2 Stereo-Stimmen gleichzeitig per AVX2+FMA) ---
                    if kann_batchen && m_play == m {
                        let cutoff_konst = g_cutoff_konst && (!hat_filter_env || f_env_konst) && !hat_mod_cut;
                        if cutoff_konst {
                            let env_okt = if hat_filter_env { f_env_buf[0] * self.param.filter_env_tiefe * 5.0 * f_vel } else { 0.0 };
                            let tot_okt = (key_okt + env_okt).clamp(-8.0, 8.0);
                            if !st.cache_fc_okt.is_finite() || (tot_okt - st.cache_fc_okt).abs() > 1e-7 {
                                st.cache_fc_okt = tot_okt;
                                st.cache_fc_mul = exp2_schnell(tot_okt);
                            }
                            b_fc_konst[slot] = true;
                            b_fc_val[slot] = (g_cutoff[0] * st.cache_fc_mul).clamp(20.0, 20_000.0);
                        } else {
                            b_fc_konst[slot] = false;
                            let env_scale = self.param.filter_env_tiefe * 5.0 * f_vel;
                            if !hat_filter_env && !hat_mod_cut {
                                let tot_okt = key_okt.clamp(-8.0, 8.0);
                                if !st.cache_fc_okt.is_finite() || (tot_okt - st.cache_fc_okt).abs() > 1e-7 {
                                    st.cache_fc_okt = tot_okt;
                                    st.cache_fc_mul = exp2_schnell(tot_okt);
                                }
                                let mul = st.cache_fc_mul;
                                for i in 0..m {
                                    b_fc_buf[slot][i] = (g_cutoff[i] * mul).clamp(20.0, 20_000.0);
                                }
                            } else {
                                if !hat_mod_cut {
                                    for i in 0..m {
                                        okt_buf[i] = key_okt + f_env_buf[i] * env_scale;
                                    }
                                } else if !hat_filter_env {
                                    for i in 0..m {
                                        okt_buf[i] = key_okt + mod_cutoff[i];
                                    }
                                } else {
                                    for i in 0..m {
                                        okt_buf[i] = key_okt + f_env_buf[i] * env_scale + mod_cutoff[i];
                                    }
                                }
                                fc_aus_oktaven_stueck(&g_cutoff[..m], &okt_buf[..m], &mut b_fc_buf[slot][..m]);
                            }
                        }
                        if !st.cache_amp_db.is_finite() || (vel_db - st.cache_amp_db).abs() > 1e-6 {
                            st.cache_amp_db = vel_db;
                            st.cache_amp_mul = (vel_db * (std::f64::consts::LN_10 / 20.0)).exp();
                        }
                        b_amp[slot] = st.cache_amp_mul;
                        b_idx[slot] = st_idx;
                        b_beendet[slot] = amp_beendet || sample_beendet;
                        b_len += 1;

                        if b_len == batch_ziel {
                            if ist_mono {
                                if let Ok([s0, s1, s2, s3]) = self.stimmen.get_disjoint_mut([b_idx[0], b_idx[1], b_idx[2], b_idx[3]]) {
                                    let [l0, l1, l2, l3] = b_sig_l.each_mut();
                                    let fc0 = if b_fc_konst[0] { BatchFc::Konst(b_fc_val[0]) } else { BatchFc::Mod(&b_fc_buf[0][..m]) };
                                    let fc1 = if b_fc_konst[1] { BatchFc::Konst(b_fc_val[1]) } else { BatchFc::Mod(&b_fc_buf[1][..m]) };
                                    let fc2 = if b_fc_konst[2] { BatchFc::Konst(b_fc_val[2]) } else { BatchFc::Mod(&b_fc_buf[2][..m]) };
                                    let fc3 = if b_fc_konst[3] { BatchFc::Konst(b_fc_val[3]) } else { BatchFc::Mod(&b_fc_buf[3][..m]) };
                                    filter::prozess_4mono(
                                        [&mut s0.filter, &mut s1.filter, &mut s2.filter, &mut s3.filter],
                                        [&mut l0[..m], &mut l1[..m], &mut l2[..m], &mut l3[..m]],
                                        filter_typ,
                                        [fc0, fc1, fc2, fc3],
                                        reso_p,
                                        drive_p,
                                        sr,
                                    );
                                    let a0 = b_amp[0];
                                    let a1 = b_amp[1];
                                    let a2 = b_amp[2];
                                    let a3 = b_amp[3];
                                    for i in 0..m {
                                        let s = (l0[i] * b_a_env[0][i] * a0 + l1[i] * b_a_env[1][i] * a1)
                                            + (l2[i] * b_a_env[2][i] * a2 + l3[i] * b_a_env[3][i] * a3);
                                        let sg = s * g_pegel[i];
                                        akk_l[i] += sg * g_pan_l[i];
                                        akk_r[i] += sg * g_pan_r[i];
                                    }
                                    let last = m - 1;
                                    let gl = g_pegel[last] * g_pan_l[last];
                                    let gr = g_pegel[last] * g_pan_r[last];
                                    let ss = [s0, s1, s2, s3];
                                    let ls = [l0[last], l1[last], l2[last], l3[last]];
                                    for k in 0..4 {
                                        if b_beendet[k] {
                                            ss[k].aktiv = false;
                                            ss[k].letztes_l = 0.0;
                                            ss[k].letztes_r = 0.0;
                                        } else {
                                            let v = ls[k] * b_a_env[k][last] * b_amp[k];
                                            ss[k].letztes_l = v * gl;
                                            ss[k].letztes_r = v * gr;
                                        }
                                    }
                                }
                            } else if let Ok([s0, s1]) = self.stimmen.get_disjoint_mut([b_idx[0], b_idx[1]]) {
                                let [l0, l1, _, _] = b_sig_l.each_mut();
                                let [r0, r1] = b_sig_r.each_mut();
                                let fc0 = if b_fc_konst[0] { BatchFc::Konst(b_fc_val[0]) } else { BatchFc::Mod(&b_fc_buf[0][..m]) };
                                let fc1 = if b_fc_konst[1] { BatchFc::Konst(b_fc_val[1]) } else { BatchFc::Mod(&b_fc_buf[1][..m]) };
                                filter::prozess_2stereo(
                                    &mut s0.filter,
                                    &mut s1.filter,
                                    &mut l0[..m],
                                    &mut r0[..m],
                                    &mut l1[..m],
                                    &mut r1[..m],
                                    filter_typ,
                                    fc0,
                                    fc1,
                                    reso_p,
                                    drive_p,
                                    sr,
                                );
                                let a0 = b_amp[0];
                                let a1 = b_amp[1];
                                for i in 0..m {
                                    let g0 = b_a_env[0][i] * a0;
                                    let g1 = b_a_env[1][i] * a1;
                                    let sl = l0[i] * g0 + l1[i] * g1;
                                    let sr_v = r0[i] * g0 + r1[i] * g1;
                                    let pg = g_pegel[i];
                                    akk_l[i] += sl * (pg * g_pan_l[i]);
                                    akk_r[i] += sr_v * (pg * g_pan_r[i]);
                                }
                                let last = m - 1;
                                let gl = g_pegel[last] * g_pan_l[last];
                                let gr = g_pegel[last] * g_pan_r[last];
                                if b_beendet[0] {
                                    s0.aktiv = false;
                                    s0.letztes_l = 0.0;
                                    s0.letztes_r = 0.0;
                                } else {
                                    let g0 = b_a_env[0][last] * a0;
                                    s0.letztes_l = l0[last] * g0 * gl;
                                    s0.letztes_r = r0[last] * g0 * gr;
                                }
                                if b_beendet[1] {
                                    s1.aktiv = false;
                                    s1.letztes_l = 0.0;
                                    s1.letztes_r = 0.0;
                                } else {
                                    let g1 = b_a_env[1][last] * a1;
                                    s1.letztes_l = l1[last] * g1 * gl;
                                    s1.letztes_r = r1[last] * g1 * gr;
                                }
                            }
                            b_len = 0;
                        }
                        continue;
                    }

                    // --- Einzelstimmen-Stufe 3: Filter (für ungefilterte / teil-endende / reso-/drive-modulierte Stimmen) ---
                    if filter_an {
                        let cutoff_konst = g_cutoff_konst && (!hat_filter_env || f_env_konst) && !hat_mod_cut;
                        if cutoff_konst && !hat_mod_reso && !hat_mod_drv {
                            let env_okt = if hat_filter_env { f_env_buf[0] * self.param.filter_env_tiefe * 5.0 * f_vel } else { 0.0 };
                            let tot_okt = (key_okt + env_okt).clamp(-8.0, 8.0);
                            if !st.cache_fc_okt.is_finite() || (tot_okt - st.cache_fc_okt).abs() > 1e-7 {
                                st.cache_fc_okt = tot_okt;
                                st.cache_fc_mul = exp2_schnell(tot_okt);
                            }
                            let fc = (g_cutoff[0] * st.cache_fc_mul).clamp(20.0, 20_000.0);
                            if ist_mono {
                                st.filter.prozess_mono_konst(&mut b_sig_l[slot][..m_play], filter_typ, fc, reso_p, drive_p, sr);
                            } else {
                                st.filter.prozess_stereo_konst(
                                    &mut b_sig_l[slot][..m_play],
                                    &mut b_sig_r[slot][..m_play],
                                    filter_typ,
                                    fc,
                                    reso_p,
                                    drive_p,
                                    sr,
                                );
                            }
                        } else {
                            let env_scale = self.param.filter_env_tiefe * 5.0 * f_vel;
                            if !hat_filter_env && !hat_mod_cut {
                                let tot_okt = key_okt.clamp(-8.0, 8.0);
                                if !st.cache_fc_okt.is_finite() || (tot_okt - st.cache_fc_okt).abs() > 1e-7 {
                                    st.cache_fc_okt = tot_okt;
                                    st.cache_fc_mul = exp2_schnell(tot_okt);
                                }
                                let mul = st.cache_fc_mul;
                                for i in 0..m_play {
                                    b_fc_buf[slot][i] = (g_cutoff[i] * mul).clamp(20.0, 20_000.0);
                                }
                            } else {
                                if !hat_mod_cut {
                                    for i in 0..m_play {
                                        okt_buf[i] = key_okt + f_env_buf[i] * env_scale;
                                    }
                                } else if !hat_filter_env {
                                    for i in 0..m_play {
                                        okt_buf[i] = key_okt + mod_cutoff[i];
                                    }
                                } else {
                                    for i in 0..m_play {
                                        okt_buf[i] = key_okt + f_env_buf[i] * env_scale + mod_cutoff[i];
                                    }
                                }
                                fc_aus_oktaven_stueck(&g_cutoff[..m_play], &okt_buf[..m_play], &mut b_fc_buf[slot][..m_play]);
                            }
                            let reso_var = if hat_mod_reso {
                                for i in 0..m_play {
                                    reso_buf[i] = (reso_p + mod_reso[i]).clamp(0.0, 1.0);
                                }
                                Some(&reso_buf[..m_play])
                            } else {
                                None
                            };
                            let drive_var = if hat_mod_drv {
                                for i in 0..m_play {
                                    drive_buf[i] = (drive_p + mod_drive[i]).clamp(0.0, 1.0);
                                }
                                Some(&drive_buf[..m_play])
                            } else {
                                None
                            };
                            if ist_mono {
                                st.filter.prozess_mono_mod(
                                    &mut b_sig_l[slot][..m_play],
                                    filter_typ,
                                    &b_fc_buf[slot][..m_play],
                                    reso_p,
                                    reso_var,
                                    drive_p,
                                    drive_var,
                                    sr,
                                );
                            } else {
                                st.filter.prozess_stereo_mod(
                                    &mut b_sig_l[slot][..m_play],
                                    &mut b_sig_r[slot][..m_play],
                                    filter_typ,
                                    &b_fc_buf[slot][..m_play],
                                    reso_p,
                                    reso_var,
                                    drive_p,
                                    drive_var,
                                    sr,
                                );
                            }
                        }
                    }

                    // --- Einzelstimmen-Stufe 4: Amp, Pan & Akkumulation ---
                    if !hat_mod_amp && !hat_mod_pan {
                        if !st.cache_amp_db.is_finite() || (vel_db - st.cache_amp_db).abs() > 1e-6 {
                            st.cache_amp_db = vel_db;
                            st.cache_amp_mul = (vel_db * (std::f64::consts::LN_10 / 20.0)).exp();
                        }
                        let amp_mul = st.cache_amp_mul;
                        if ist_mono {
                            for i in 0..m_play {
                                let s = b_sig_l[slot][i] * (b_a_env[slot][i] * amp_mul * g_pegel[i]);
                                akk_l[i] += s * g_pan_l[i];
                                akk_r[i] += s * g_pan_r[i];
                            }
                            if amp_beendet || sample_beendet {
                                st.aktiv = false;
                                st.letztes_l = 0.0;
                                st.letztes_r = 0.0;
                            } else {
                                let last = m_play - 1;
                                let s = b_sig_l[slot][last] * (b_a_env[slot][last] * amp_mul * g_pegel[last]);
                                st.letztes_l = s * g_pan_l[last];
                                st.letztes_r = s * g_pan_r[last];
                            }
                        } else {
                            for i in 0..m_play {
                                let g = b_a_env[slot][i] * amp_mul * g_pegel[i];
                                akk_l[i] += b_sig_l[slot][i] * (g * g_pan_l[i]);
                                akk_r[i] += b_sig_r[slot][i] * (g * g_pan_r[i]);
                            }
                            if amp_beendet || sample_beendet {
                                st.aktiv = false;
                                st.letztes_l = 0.0;
                                st.letztes_r = 0.0;
                            } else {
                                let last = m_play - 1;
                                let g = b_a_env[slot][last] * amp_mul * g_pegel[last];
                                st.letztes_l = b_sig_l[slot][last] * (g * g_pan_l[last]);
                                st.letztes_r = b_sig_r[slot][last] * (g * g_pan_r[last]);
                            }
                        }
                    } else {
                        let mut out_l = 0.0f64;
                        let mut out_r = 0.0f64;
                        for i in 0..m_play {
                            let tot_db = vel_db + if hat_mod_amp { mod_amp[i] } else { 0.0 };
                            if !st.cache_amp_db.is_finite() || (tot_db - st.cache_amp_db).abs() > 1e-6 {
                                st.cache_amp_db = tot_db;
                                st.cache_amp_mul = exp2_schnell(tot_db * (std::f64::consts::LOG2_10 / 20.0));
                            }
                            let amp_gain = b_a_env[slot][i] * st.cache_amp_mul * g_pegel[i];
                            let m_pan = if hat_mod_pan { mod_pan[i] } else { 0.0 };
                            let (pl, pr) = if m_pan.abs() > 1e-6 {
                                let pan = (g_pan[i] + m_pan).clamp(-1.0, 1.0);
                                let w = (pan + 1.0) * 0.5 * FRAC_PI_2;
                                (w.cos() * std::f64::consts::SQRT_2 * amp_gain, w.sin() * std::f64::consts::SQRT_2 * amp_gain)
                            } else {
                                (g_pan_l[i] * amp_gain, g_pan_r[i] * amp_gain)
                            };
                            let sl = b_sig_l[slot][i];
                            let sr_v = if ist_mono { sl } else { b_sig_r[slot][i] };
                            out_l = sl * pl;
                            out_r = sr_v * pr;
                            akk_l[i] += out_l;
                            akk_r[i] += out_r;
                        }
                        if amp_beendet || sample_beendet {
                            st.aktiv = false;
                            st.letztes_l = 0.0;
                            st.letztes_r = 0.0;
                        } else {
                            st.letztes_l = out_l;
                            st.letztes_r = out_r;
                        }
                    }
                }

                // Restliche 1..(batch_ziel-1) gebatchte Stimmen ausspülen
                for k in 0..b_len {
                    let st = &mut self.stimmen[b_idx[k]];
                    if ist_mono {
                        if b_fc_konst[k] {
                            st.filter.prozess_mono_konst(&mut b_sig_l[k][..m], filter_typ, b_fc_val[k], reso_p, drive_p, sr);
                        } else {
                            st.filter.prozess_mono_mod(&mut b_sig_l[k][..m], filter_typ, &b_fc_buf[k][..m], reso_p, None, drive_p, None, sr);
                        }
                        let amp_mul = b_amp[k];
                        for i in 0..m {
                            let s = b_sig_l[k][i] * (b_a_env[k][i] * amp_mul * g_pegel[i]);
                            akk_l[i] += s * g_pan_l[i];
                            akk_r[i] += s * g_pan_r[i];
                        }
                        if b_beendet[k] {
                            st.aktiv = false;
                            st.letztes_l = 0.0;
                            st.letztes_r = 0.0;
                        } else {
                            let last = m - 1;
                            let s = b_sig_l[k][last] * (b_a_env[k][last] * amp_mul * g_pegel[last]);
                            st.letztes_l = s * g_pan_l[last];
                            st.letztes_r = s * g_pan_r[last];
                        }
                    } else {
                        if b_fc_konst[k] {
                            st.filter.prozess_stereo_konst(&mut b_sig_l[k][..m], &mut b_sig_r[k][..m], filter_typ, b_fc_val[k], reso_p, drive_p, sr);
                        } else {
                            st.filter.prozess_stereo_mod(
                                &mut b_sig_l[k][..m],
                                &mut b_sig_r[k][..m],
                                filter_typ,
                                &b_fc_buf[k][..m],
                                reso_p,
                                None,
                                drive_p,
                                None,
                                sr,
                            );
                        }
                        let amp_mul = b_amp[k];
                        for i in 0..m {
                            let g = b_a_env[k][i] * amp_mul * g_pegel[i];
                            akk_l[i] += b_sig_l[k][i] * (g * g_pan_l[i]);
                            akk_r[i] += b_sig_r[k][i] * (g * g_pan_r[i]);
                        }
                        if b_beendet[k] {
                            st.aktiv = false;
                            st.letztes_l = 0.0;
                            st.letztes_r = 0.0;
                        } else {
                            let last = m - 1;
                            let g = b_a_env[k][last] * amp_mul * g_pegel[last];
                            st.letztes_l = b_sig_l[k][last] * (g * g_pan_l[last]);
                            st.letztes_r = b_sig_r[k][last] * (g * g_pan_r[last]);
                        }
                    }
                }
            }

            // 3. Entknack-Rampen & Ausgabe schreiben
            for i in 0..m {
                let mut sum_l = akk_l[i];
                let mut sum_r = akk_r[i];
                for e in self.entknack.iter_mut() {
                    if e.rest > 0 {
                        let g = e.rest as f64 / e.gesamt.max(1) as f64;
                        sum_l += e.l * g;
                        sum_r += e.r * g;
                        e.rest -= 1;
                    }
                }
                l[offset + i] = if sum_l.is_finite() { sum_l as f32 } else { 0.0 };
                r[offset + i] = if sum_r.is_finite() { sum_r as f32 } else { 0.0 };
            }
            offset += m;
        }

        // Anzeige für die Oberfläche aktualisieren (einmal je Block, lockfrei)
        let frames_inv = self.daten.as_ref().map(|d| if d.audio.frames > 0 { 1.0 / d.audio.frames as f32 } else { 0.0 }).unwrap_or(0.0);
        let mut aktiv_n = 0u32;
        let mut kopf_i = 0usize;
        let mut lfo_anzeige = [0.0f32; 2];
        for k in 0..2 {
            if self.param.lfo[k].modus == LfoModus::Mono {
                lfo_anzeige[k] = self.mono_lfo[k].wert as f32;
            }
        }
        for st in self.stimmen[..max_st].iter() {
            if st.aktiv {
                aktiv_n += 1;
                if kopf_i < SAMPLER_KOEPFE_N {
                    anzeige.sampler.abspielkoepfe[kopf_i].setzen((st.pos as f32 * frames_inv).clamp(0.0, 1.0));
                    kopf_i += 1;
                }
                if aktiv_n == 1 {
                    for k in 0..2 {
                        if self.param.lfo[k].modus == LfoModus::Poly {
                            lfo_anzeige[k] = st.lfo[k].wert as f32;
                        }
                    }
                }
            }
        }
        while kopf_i < SAMPLER_KOEPFE_N {
            anzeige.sampler.abspielkoepfe[kopf_i].setzen(-1.0);
            kopf_i += 1;
        }
        anzeige.sampler.stimmen_aktiv.store(aktiv_n, Ordering::Relaxed);
        anzeige.sampler.lfo_wert[0].setzen(lfo_anzeige[0]);
        anzeige.sampler.lfo_wert[1].setzen(lfo_anzeige[1]);
    }
}
