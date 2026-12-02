//! Hüllkurven (AD, AR, AHD, ADSR, AHDSR), LFOs (7 Wellenformen, Tempo-Sync, Fade, Phase)
//! und Modulations-Matrix für den OSYNTH Sampler (OSY-99).
//!
//! Alles rechnet im Audio-Thread ohne Speicherreservierung in `f64`.
use osynth_modell::{HuellkurvenModus, LfoModus, LfoSyncRate, LfoWelle, ModQuelle, ModZiel, SAMPLER_MOD_SLOTS};

/// Minimale Rampenzeit gegen Klicks (0,3 ms ≈ 14 Samples bei 48 kHz, A).
const MIN_RAMPE_S: f64 = 0.0003;

/// Laufzeit-Parameter einer Hüllkurve.
#[derive(Clone, Copy, Debug)]
pub struct EnvParam {
    pub modus: HuellkurvenModus,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub decay_ms: f64,
    pub sustain: f64,
    pub release_ms: f64,
    pub vel: f64,
    pub attack_kurve: f64,
    pub decay_kurve: f64,
    pub release_kurve: f64,
}

impl Default for EnvParam {
    fn default() -> Self {
        EnvParam {
            modus: HuellkurvenModus::Adsr,
            attack_ms: 0.0,
            hold_ms: 0.0,
            decay_ms: 0.0,
            sustain: 1.0,
            release_ms: 131.0,
            vel: 0.0,
            attack_kurve: 0.0,
            decay_kurve: -0.5,
            release_kurve: -0.5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EnvPhase {
    Aus,
    Attack,
    Hold,
    Decay,
    Sustain,
    Release,
}

/// Klickfreie Multimode-Hüllkurve (AD, AR, AHD, ADSR, AHDSR) mit Kurvenformung.
#[derive(Clone, Copy, Debug)]
pub struct Huellkurve {
    phase: EnvPhase,
    /// Fortschritt 0…1 innerhalb der aktuellen Phase
    fortschritt: f64,
    /// Startpegel der aktuellen Phase (für weiches Retrigger / Release von beliebigem Punkt)
    start_wert: f64,
    /// Aktueller Ausgangswert 0…1
    wert: f64,
}

impl Default for Huellkurve {
    fn default() -> Self {
        Huellkurve { phase: EnvPhase::Aus, fortschritt: 0.0, start_wert: 0.0, wert: 0.0 }
    }
}

/// Krümmung `k` (−1 = konkav/schnell abfallend, 0 = linear, +1 = konvex) auf `t` ∈ [0, 1].
#[inline]
fn kurve(t: f64, k: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let k = k.clamp(-1.0, 1.0);
    if k.abs() < 1e-4 {
        t
    } else if (k + 0.5).abs() < 1e-4 {
        let u = 1.0 - t;
        1.0 - u * u
    } else if (k - 0.5).abs() < 1e-4 {
        t * t
    } else if k < 0.0 {
        let p = (2.0 * -k).exp2();
        1.0 - (1.0 - t).powf(p)
    } else {
        let p = (2.0 * k).exp2();
        t.powf(p)
    }
}

impl Huellkurve {
    #[inline]
    pub fn ausloesen(&mut self) {
        self.start_wert = self.wert;
        self.fortschritt = 0.0;
        self.phase = EnvPhase::Attack;
    }

    #[inline]
    pub fn loslassen(&mut self, p: &EnvParam) {
        if self.phase == EnvPhase::Aus || self.phase == EnvPhase::Release {
            return;
        }
        // AD und AHD laufen unabhängig von Note-Off durch ihren Decay
        if matches!(p.modus, HuellkurvenModus::Ad | HuellkurvenModus::Ahd) {
            return;
        }
        self.start_wert = self.wert;
        self.fortschritt = 0.0;
        self.phase = EnvPhase::Release;
    }

    /// Hartes, aber klickfreies schnelles Ausblenden (z. B. Voice-Stealing / All Notes Off).
    #[inline]
    pub fn schnell_aus(&mut self) {
        if self.phase != EnvPhase::Aus {
            self.start_wert = self.wert;
            self.fortschritt = 0.0;
            self.phase = EnvPhase::Release;
        }
    }

    #[inline]
    pub fn zuruecksetzen(&mut self) {
        *self = Self::default();
    }

    #[inline]
    pub fn ist_aus(&self) -> bool {
        self.phase == EnvPhase::Aus
    }

    #[inline]
    pub fn wert(&self) -> f64 {
        self.wert
    }

    #[inline]
    pub fn schritt(&mut self, p: &EnvParam, sr: f64, erzwinge_release_ms: Option<f64>) -> f64 {
        match self.phase {
            EnvPhase::Aus => {
                self.wert = 0.0;
            }
            EnvPhase::Attack => {
                let dauer = (p.attack_ms * 0.001).max(MIN_RAMPE_S);
                self.fortschritt += 1.0 / (dauer * sr);
                if self.fortschritt >= 1.0 {
                    self.wert = 1.0;
                    self.fortschritt = 0.0;
                    self.start_wert = 1.0;
                    self.phase = if p.modus.hat_hold() && p.hold_ms > 0.0 {
                        EnvPhase::Hold
                    } else if p.modus.hat_decay() {
                        EnvPhase::Decay
                    } else {
                        EnvPhase::Sustain
                    };
                } else {
                    let s = kurve(self.fortschritt, p.attack_kurve);
                    self.wert = self.start_wert + (1.0 - self.start_wert) * s;
                }
            }
            EnvPhase::Hold => {
                self.wert = 1.0;
                let dauer = (p.hold_ms * 0.001).max(1e-6);
                self.fortschritt += 1.0 / (dauer * sr);
                if self.fortschritt >= 1.0 {
                    self.fortschritt = 0.0;
                    self.start_wert = 1.0;
                    self.phase = if p.modus.hat_decay() { EnvPhase::Decay } else { EnvPhase::Sustain };
                }
            }
            EnvPhase::Decay => {
                let ziel = if p.modus.hat_sustain() { p.sustain.clamp(0.0, 1.0) } else { 0.0 };
                let dauer = (p.decay_ms * 0.001).max(MIN_RAMPE_S);
                self.fortschritt += 1.0 / (dauer * sr);
                if self.fortschritt >= 1.0 {
                    self.wert = ziel;
                    self.fortschritt = 0.0;
                    self.phase = if p.modus.hat_sustain() { EnvPhase::Sustain } else { EnvPhase::Aus };
                } else {
                    let s = kurve(self.fortschritt, p.decay_kurve);
                    self.wert = self.start_wert + (ziel - self.start_wert) * s;
                }
            }
            EnvPhase::Sustain => {
                self.wert = if p.modus.hat_sustain() { p.sustain.clamp(0.0, 1.0) } else { 1.0 };
            }
            EnvPhase::Release => {
                let rel_ms = erzwinge_release_ms.unwrap_or(p.release_ms);
                let dauer = (rel_ms * 0.001).max(MIN_RAMPE_S);
                self.fortschritt += 1.0 / (dauer * sr);
                if self.fortschritt >= 1.0 {
                    self.wert = 0.0;
                    self.phase = EnvPhase::Aus;
                } else {
                    let s = kurve(self.fortschritt, p.release_kurve);
                    self.wert = self.start_wert * (1.0 - s);
                }
            }
        }
        self.wert
    }
}

/// Laufzeit-Parameter eines LFO.
#[derive(Clone, Copy, Debug)]
pub struct LfoParam {
    pub an: bool,
    pub rate_hz: f64,
    pub sync: bool,
    pub sync_rate: LfoSyncRate,
    pub fade_ms: f64,
    pub phase_grad: f64,
    pub welle: LfoWelle,
    pub bipolar: bool,
    pub modus: LfoModus,
    pub key_trigger: bool,
    pub tiefe: f64,
    pub via: ModQuelle,
    pub ziel: ModZiel,
}

impl Default for LfoParam {
    fn default() -> Self {
        LfoParam {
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

/// Schnelle Sinus-Approximation für `phase ∈ [0, 1)` (Fehler < 1e-3, null `libm::sin`).
#[inline]
fn sin_phase_schnell(phase: f64) -> f64 {
    let x = if phase < 0.5 { phase * 2.0 } else { (phase - 1.0) * 2.0 };
    let y = 4.0 * x * (1.0 - x.abs());
    0.225 * (y * y.abs() - y) + y
}

/// Laufzeit-Zustand eines LFO (Poly je Stimme oder Mono global).
#[derive(Clone, Copy, Debug)]
pub struct LfoZustand {
    phase: f64,
    fade_pos: f64,
    rng: u64,
    zufall_alt: f64,
    zufall_neu: f64,
    pub wert: f64,
}

impl LfoZustand {
    pub fn neu(saat: u64) -> Self {
        let mut s = LfoZustand {
            phase: 0.0,
            fade_pos: 1.0,
            rng: saat.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) | 1,
            zufall_alt: 0.0,
            zufall_neu: 0.0,
            wert: 0.0,
        };
        s.zufall_alt = s.naechster_zufall();
        s.zufall_neu = s.naechster_zufall();
        s
    }

    #[inline]
    fn naechster_zufall(&mut self) -> f64 {
        self.rng = self.rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let u = ((self.rng >> 33) as f64) / ((1u64 << 31) as f64);
        u * 2.0 - 1.0
    }

    #[inline]
    pub fn ausloesen(&mut self, p: &LfoParam) {
        if p.key_trigger {
            self.phase = (p.phase_grad / 360.0).rem_euclid(1.0);
            self.zufall_alt = self.zufall_neu;
            self.zufall_neu = self.naechster_zufall();
        }
        self.fade_pos = if p.fade_ms > 0.5 { 0.0 } else { 1.0 };
    }

    #[inline]
    pub fn schritt(&mut self, p: &LfoParam, sr: f64, bpm: f64, rate_mod_okt: f64) -> f64 {
        if !p.an {
            self.wert = 0.0;
            return 0.0;
        }
        let basis_hz = if p.sync { p.sync_rate.frequenz_hz(bpm) } else { p.rate_hz };
        let hz = if rate_mod_okt.abs() > 1e-6 {
            (basis_hz * rate_mod_okt.clamp(-4.0, 4.0).exp2()).clamp(0.005, 80.0)
        } else {
            basis_hz.clamp(0.005, 80.0)
        };
        let inc = hz / sr;
        let ph = self.phase;
        let mut w = match p.welle {
            LfoWelle::Sinus => sin_phase_schnell(ph),
            LfoWelle::Dreieck => {
                if ph < 0.25 {
                    ph * 4.0
                } else if ph < 0.75 {
                    2.0 - ph * 4.0
                } else {
                    ph * 4.0 - 4.0
                }
            }
            LfoWelle::SaegeAuf => 2.0 * ph - 1.0,
            LfoWelle::SaegeAb => 1.0 - 2.0 * ph,
            LfoWelle::Rechteck => if ph < 0.5 { 1.0 } else { -1.0 },
            LfoWelle::Zufall => self.zufall_neu,
            LfoWelle::ZufallWeich => {
                // Kosinus-Interpolation zwischen zufall_alt und zufall_neu
                let t = 0.5 - 0.5 * (ph * std::f64::consts::PI).cos();
                self.zufall_alt + (self.zufall_neu - self.zufall_alt) * t
            }
        };
        if !p.bipolar {
            w = 0.5 * (w + 1.0);
        }
        // Fade-In (>0) oder Fade-Out (<0)
        if p.fade_ms > 0.5 {
            self.fade_pos = (self.fade_pos + 1.0 / (p.fade_ms * 0.001 * sr)).min(1.0);
        } else if p.fade_ms < -0.5 {
            self.fade_pos = (self.fade_pos - 1.0 / (-p.fade_ms * 0.001 * sr)).max(0.0);
        } else {
            self.fade_pos = 1.0;
        }
        self.phase += inc;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
            self.zufall_alt = self.zufall_neu;
            self.zufall_neu = self.naechster_zufall();
        }
        self.wert = w * self.fade_pos;
        self.wert
    }
}

/// Laufzeit-Zustand eines Mod-Matrix-Slots.
#[derive(Clone, Copy, Debug, Default)]
pub struct ModSlotParam {
    pub quelle: ModQuelle,
    pub via: ModQuelle,
    pub ziel: ModZiel,
    pub tiefe: f64,
    pub via_min: f64,
}

/// Aktuelle Werte aller Modulationsquellen für eine Stimme.
#[derive(Clone, Copy, Debug, Default)]
pub struct ModQuellenWerte {
    pub lfo1: f64,
    pub lfo2: f64,
    pub pitch_env: f64,
    pub filter_env: f64,
    pub amp_env: f64,
    pub anschlag: f64,
    pub tonhoehe: f64, // −1…+1 relativ zu C3
    pub pitchbend: f64, // −1…+1
    pub modwheel: f64, // 0…1
    pub aftertouch: f64, // 0…1
    pub expression: f64, // 0…1
    pub zufall: f64, // −1…+1 je Note
}

impl ModQuellenWerte {
    #[inline]
    pub fn wert(&self, q: ModQuelle) -> f64 {
        match q {
            ModQuelle::Aus => 0.0,
            ModQuelle::Lfo1 => self.lfo1,
            ModQuelle::Lfo2 => self.lfo2,
            ModQuelle::PitchEnv => self.pitch_env,
            ModQuelle::FilterEnv => self.filter_env,
            ModQuelle::AmpEnv => self.amp_env,
            ModQuelle::Anschlag => self.anschlag,
            ModQuelle::AnschlagInv => 1.0 - self.anschlag,
            ModQuelle::Tonhoehe => self.tonhoehe,
            ModQuelle::Pitchbend => self.pitchbend,
            ModQuelle::Modwheel => self.modwheel,
            ModQuelle::Aftertouch => self.aftertouch,
            ModQuelle::Expression => self.expression,
            ModQuelle::Zufall => self.zufall,
            ModQuelle::Max => 1.0,
        }
    }
}

/// Aufsummierte Modulations-Versätze aller aktiven Routings (LFO 1/2 + 8 Matrix-Slots).
#[derive(Clone, Copy, Debug, Default)]
pub struct ModSummen {
    /// Halbtöne (±24 HT bei Tiefe 1,0)
    pub pitch_ht: f64,
    /// Oktaven (±5 Okt bei Tiefe 1,0)
    pub filter_cutoff_okt: f64,
    /// Resonanz-Versatz (±1,0)
    pub filter_reso: f64,
    /// Drive-Versatz (±1,0)
    pub filter_drive: f64,
    /// Pegel-Versatz in dB (±24 dB)
    pub amp_db: f64,
    /// Pan-Versatz (±1,0)
    pub amp_pan: f64,
    /// Sample-Start-Versatz (normiert ±1,0)
    pub sample_start: f64,
    /// Sample-Ende-Versatz (normiert ±1,0)
    pub sample_ende: f64,
    /// Loop-Start-Versatz (normiert ±1,0)
    pub loop_start: f64,
    /// Loop-Längen-Versatz (normiert ±1,0)
    pub loop_laenge: f64,
    /// Loop-Positions-Versatz (normiert ±1,0)
    pub loop_pos: f64,
    /// LFO-Rate-Versatz in Oktaven (±4 Okt)
    pub lfo_rate_okt: [f64; 2],
    /// LFO-Tiefe-Skalierung (additiv ±1,0)
    pub lfo_tiefe: [f64; 2],
}

impl ModSummen {
    #[inline]
    fn addieren(&mut self, ziel: ModZiel, v: f64) {
        match ziel {
            ModZiel::Aus => {}
            ModZiel::Pitch => self.pitch_ht += v * 24.0,
            ModZiel::PitchFein => self.pitch_ht += v * 1.0,
            ModZiel::FilterCutoff => self.filter_cutoff_okt += v * 5.0,
            ModZiel::FilterReso => self.filter_reso += v,
            ModZiel::FilterDrive => self.filter_drive += v,
            ModZiel::AmpPegel => self.amp_db += v * 24.0,
            ModZiel::AmpPan => self.amp_pan += v,
            ModZiel::SampleStart => self.sample_start += v,
            ModZiel::SampleEnde => self.sample_ende += v,
            ModZiel::LoopStart => self.loop_start += v,
            ModZiel::LoopLaenge => self.loop_laenge += v,
            ModZiel::LoopPosition => self.loop_pos += v,
            ModZiel::Lfo1Rate => self.lfo_rate_okt[0] += v * 4.0,
            ModZiel::Lfo2Rate => self.lfo_rate_okt[1] += v * 4.0,
            ModZiel::Lfo1Tiefe => self.lfo_tiefe[0] += v,
            ModZiel::Lfo2Tiefe => self.lfo_tiefe[1] += v,
        }
    }
}

/// Wertet zuerst die 8 Mod-Matrix-Slots und danach die Direkt-Ziele von LFO 1 und LFO 2 aus.
#[inline]
pub fn mod_auswerten(q: &ModQuellenWerte, lfo: &[LfoParam; 2], slots: &[ModSlotParam; SAMPLER_MOD_SLOTS]) -> ModSummen {
    let mut s = ModSummen::default();
    for slot in slots {
        if slot.quelle == ModQuelle::Aus || slot.ziel == ModZiel::Aus {
            continue;
        }
        let src = q.wert(slot.quelle);
        let tiefe = if slot.via == ModQuelle::Aus {
            slot.tiefe
        } else {
            let v = q.wert(slot.via).clamp(0.0, 1.0);
            slot.via_min + (slot.tiefe - slot.via_min) * v
        };
        if tiefe.abs() > 1e-6 {
            s.addieren(slot.ziel, src * tiefe);
        }
    }
    for (idx, lp) in lfo.iter().enumerate() {
        if !lp.an || lp.ziel == ModZiel::Aus {
            continue;
        }
        let src = if idx == 0 { q.lfo1 } else { q.lfo2 };
        let via_faktor = if lp.via == ModQuelle::Aus { 1.0 } else { q.wert(lp.via).clamp(0.0, 1.0) };
        let tiefe = (lp.tiefe + s.lfo_tiefe[idx]) * via_faktor;
        if tiefe.abs() > 1e-6 {
            s.addieren(lp.ziel, src * tiefe);
        }
    }
    s
}
