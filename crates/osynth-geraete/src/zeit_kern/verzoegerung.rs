//! Fraktionelle Delay-Lines (4-Punkt-Hermite & 4-Punkt-Lagrange) und knackfreies
//! Zeitänderungs-Handling (`BandRepitch` vs. `SanftCrossfade`).
//!
//! Echtzeit-Vertrag: Reserviert ausschließlich in `neu`; alle Lese-/Schreibmethoden sind
//! allokationsfrei, 64-Bit-genau, denormalgeschützt und selbstheilend gegen `NaN`/`Inf`.
use std::f64::consts::PI;

/// Schwelle, unter der kleine Zustände auf 0 gerastet werden (Schutz gegen Denormale auch ohne FTZ).
const RUHE: f64 = 1.0e-30;

#[inline]
pub(crate) fn bereinigen(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < RUHE { 0.0 } else { x }
}

/// Zweierpotenz-Ringpuffer mit 4-Punkt-Hermite- und 4-Punkt-Lagrange-Interpolation.
///
/// `(B)` 4-Punkt-Hermite (Catmull-Rom) nach Niemitalo (2001): C¹-stetig über Samplegrenzen,
/// ideal für glatte, zipperfreie Modulation in Hall-Tanks, Tape-Wow/Flutter, Chorus & Flanger.
#[derive(Clone, Debug)]
pub struct Verzoegerung {
    puffer: Box<[f64]>,
    maske: usize,
    schreib: usize,
    max_verz: usize,
    /// Zahl möglicherweise noch nicht mit `0.0` überschriebener Ringplätze (0 = komplett leer)
    unrein: usize,
}

impl Verzoegerung {
    /// Legt eine Delay-Line für mindestens `max_samples` Verzögerung an (außerhalb des Audio-Threads).
    /// Alle Speicherseiten werden vorab physisch berührt (Pre-Faulting), damit der Audio-Thread
    /// beim ersten Umlauf über große Delay-Puffer (bis 4 s) keine Seitenfehler (Minor Page Faults) auslöst.
    pub fn neu(max_samples: usize) -> Self {
        let benoetigt = max_samples.max(8) + 8;
        let laenge = benoetigt.next_power_of_two();
        let mut puffer = vec![0.0f64; laenge].into_boxed_slice();
        // Eine 4-KiB-Seite fasst 512 f64-Werte: jede Seite auf dem Steuer-Thread einmal beschreiben
        for i in (0..laenge).step_by(512) {
            // SAFETY: `i < laenge`, gültige ausgerichtete Referenz im eigenen Heap-Puffer.
            unsafe { std::ptr::write_volatile(&mut puffer[i], 0.0) };
        }
        if let Some(letztes) = puffer.last_mut() {
            unsafe { std::ptr::write_volatile(letztes, 0.0) };
        }
        Verzoegerung {
            puffer,
            maske: laenge - 1,
            schreib: 0,
            max_verz: laenge - 4,
            unrein: 0,
        }
    }

    /// Größte zulässige Verzögerung in Samples.
    #[inline]
    pub fn max_samples(&self) -> usize {
        self.max_verz
    }

    /// Schreibt ein Sample in den Ringpuffer und rückt den Schreibzeiger um 1 weiter.
    #[inline]
    pub fn schreiben(&mut self, x: f64) {
        self.puffer[self.schreib] = bereinigen(x);
        self.schreib = (self.schreib + 1) & self.maske;
    }

    /// Markiert den Ring als potenziell belegt (einmal je aktivem Block statt je Sample).
    #[inline]
    pub fn markieren_unrein(&mut self) {
        self.unrein = self.puffer.len();
    }

    /// Bitgleich zu `n`-maligem `schreiben(0.0)`: bei bereits leerem Puffer (`unrein == 0`) O(1)
    /// ohne Speicherzugriff; sonst werden höchstens `min(n, unrein)` Slots per `slice::fill(0.0)`
    /// genullt (keine RT-Spitzen!).
    #[inline]
    pub fn stille_vorruecken(&mut self, n: usize) {
        if self.unrein == 0 || n == 0 {
            return;
        }
        let len = self.puffer.len();
        let m = n.min(self.unrein);
        if m >= len {
            self.puffer.fill(0.0);
            self.schreib = (self.schreib + n) & self.maske;
            self.unrein = 0;
            return;
        }
        let erster = m.min(len - self.schreib);
        self.puffer[self.schreib..self.schreib + erster].fill(0.0);
        let rest = m - erster;
        if rest > 0 {
            self.puffer[..rest].fill(0.0);
        }
        self.schreib = (self.schreib + m) & self.maske;
        self.unrein -= m;
    }

    /// Liest das Sample `verzoegerung` Samples vor dem zuletzt geschriebenen (`1` = letztes Sample).
    #[inline]
    pub fn lesen_ganz(&self, verzoegerung: usize) -> f64 {
        let d = verzoegerung.clamp(1, self.max_verz);
        self.puffer[self.schreib.wrapping_sub(d) & self.maske]
    }

    /// Lineare Interpolation für schnelle Hilfsabgriffe.
    #[inline]
    pub fn lesen_linear(&self, verzoegerung: f64) -> f64 {
        let d = if verzoegerung.is_finite() {
            verzoegerung.clamp(1.0, (self.max_verz - 1) as f64)
        } else {
            1.0
        };
        let d0 = d.floor() as usize;
        let t = d - d0 as f64;
        let y0 = self.puffer[self.schreib.wrapping_sub(d0) & self.maske];
        let y1 = self.puffer[self.schreib.wrapping_sub(d0 + 1) & self.maske];
        y0 + (y1 - y0) * t
    }

    /// 4-Punkt-Hermite-Interpolation (3. Ordnung, Catmull-Rom) für samtige Modulation ohne Zipper.
    ///
    /// Nutzt die vier Stützpunkte `d0 − 1`, `d0`, `d0 + 1`, `d0 + 2` (für `d ≥ 2`).
    #[inline]
    pub fn lesen_hermite(&self, verzoegerung: f64) -> f64 {
        let d = if verzoegerung.is_finite() {
            verzoegerung.clamp(2.0, (self.max_verz - 2) as f64)
        } else {
            2.0
        };
        let d0 = d.floor() as usize;
        let t = d - d0 as f64;
        let m = self.maske;
        let w = self.schreib;
        let ym1 = self.puffer[w.wrapping_sub(d0 - 1) & m];
        let y0 = self.puffer[w.wrapping_sub(d0) & m];
        let y1 = self.puffer[w.wrapping_sub(d0 + 1) & m];
        let y2 = self.puffer[w.wrapping_sub(d0 + 2) & m];
        let c0 = y0;
        let c1 = 0.5 * (y1 - ym1);
        let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
        let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
        ((c3 * t + c2) * t + c1) * t + c0
    }

    /// 4-Punkt-Lagrange-Interpolation (3. Ordnung, maximal flach im Tieftonbereich).
    #[inline]
    pub fn lesen_lagrange(&self, verzoegerung: f64) -> f64 {
        let d = if verzoegerung.is_finite() {
            verzoegerung.clamp(2.0, (self.max_verz - 2) as f64)
        } else {
            2.0
        };
        let d0 = d.floor() as usize;
        let t = d - d0 as f64;
        let m = self.maske;
        let w = self.schreib;
        let ym1 = self.puffer[w.wrapping_sub(d0 - 1) & m];
        let y0 = self.puffer[w.wrapping_sub(d0) & m];
        let y1 = self.puffer[w.wrapping_sub(d0 + 1) & m];
        let y2 = self.puffer[w.wrapping_sub(d0 + 2) & m];
        let tm1 = t + 1.0;
        let t0 = t;
        let t1 = t - 1.0;
        let t2 = t - 2.0;
        let lm1 = -(t0 * t1 * t2) * (1.0 / 6.0);
        let l0 = (tm1 * t1 * t2) * 0.5;
        let l1 = -(tm1 * t0 * t2) * 0.5;
        let l2 = (tm1 * t0 * t1) * (1.0 / 6.0);
        lm1 * ym1 + l0 * y0 + l1 * y1 + l2 * y2
    }

    /// Löscht alle gespeicherten Samples.
    pub fn zuruecksetzen(&mut self) {
        self.puffer.fill(0.0);
        self.schreib = 0;
        self.unrein = 0;
    }
}

/// Verhalten bei Änderung der Verzögerungszeit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ZeitWechselModus {
    /// Weiches Pitch-Gliding wie bei einer Bandmaschine oder H-Delay (mit Slew-Begrenzung).
    #[default]
    BandRepitch,
    /// Dual-Tap-Cosinus-Überblendung: knackfreies Umschalten ohne Pitch-Wobble.
    SanftCrossfade,
}

/// Fraktionelle Delay-Line mit umschaltbarem Zeitänderungs-Handling (`BandRepitch` / `SanftCrossfade`)
/// sowie externem Modulations-Offset (z. B. Tape-Wow/Flutter, LFO-Modulation).
#[derive(Clone, Debug)]
pub struct GleitVerzoegerung {
    verz: Verzoegerung,
    modus: ZeitWechselModus,
    ziel: f64,
    /// Aktuelle Position im Modus `BandRepitch`
    band_pos: f64,
    band_koeff: f64,
    band_max_slew: f64,
    /// Dual-Tap-Crossfade-Zustand im Modus `SanftCrossfade`
    tap_a: f64,
    tap_b: f64,
    fade_pos: u32,
    fade_laenge: u32,
    fade_aktiv: bool,
}

impl GleitVerzoegerung {
    /// Legt eine gleitende Delay-Line für `max_samples` bei `abtastrate` an.
    pub fn neu(max_samples: usize, abtastrate: f64, modus: ZeitWechselModus) -> Self {
        let sr = abtastrate.max(1000.0);
        let tau_s = 0.045;
        let band_koeff = 1.0 - (-1.0 / (tau_s * sr)).exp();
        let fade_laenge = (0.028 * sr).round().clamp(64.0, 8192.0) as u32;
        GleitVerzoegerung {
            verz: Verzoegerung::neu(max_samples),
            modus,
            ziel: 2.0,
            band_pos: 2.0,
            band_koeff,
            // Maximal ±55 % Geschwindigkeitsabweichung für musikalisches Tape-Glide ohne harsches Aliasing
            band_max_slew: 0.55,
            tap_a: 2.0,
            tap_b: 2.0,
            fade_pos: 0,
            fade_laenge,
            fade_aktiv: false,
        }
    }

    #[inline]
    pub fn max_samples(&self) -> usize {
        self.verz.max_samples()
    }

    /// Zeitänderungs-Modus umschalten; übernimmt die aktuelle Position nahtlos.
    pub fn modus_setzen(&mut self, modus: ZeitWechselModus) {
        if self.modus == modus {
            return;
        }
        match modus {
            ZeitWechselModus::BandRepitch => {
                self.band_pos = if self.fade_aktiv { self.tap_b } else { self.tap_a };
                self.fade_aktiv = false;
            }
            ZeitWechselModus::SanftCrossfade => {
                self.tap_a = self.band_pos;
                self.tap_b = self.band_pos;
                self.fade_aktiv = false;
                self.fade_pos = 0;
            }
        }
        self.modus = modus;
    }

    /// Neue Zielverzögerung in Samples setzen.
    #[inline]
    pub fn ziel_setzen(&mut self, samples: f64) {
        if !samples.is_finite() {
            return;
        }
        let max_d = (self.verz.max_samples().saturating_sub(4)) as f64;
        self.ziel = samples.clamp(2.0, max_d.max(2.0));
    }

    /// Rastet sofort auf der Zielverzögerung ein (Initialisierung / Reset).
    pub fn einrasten(&mut self) {
        self.band_pos = self.ziel;
        self.tap_a = self.ziel;
        self.tap_b = self.ziel;
        self.fade_aktiv = false;
        self.fade_pos = 0;
    }

    /// Aktuelle effektive Verzögerung (ohne Modulations-Offset) in Samples.
    #[inline]
    pub fn aktuelle_verzoegerung(&self) -> f64 {
        match self.modus {
            ZeitWechselModus::BandRepitch => self.band_pos,
            ZeitWechselModus::SanftCrossfade => {
                if self.fade_aktiv {
                    let t = self.fade_pos as f64 / self.fade_laenge as f64;
                    self.tap_a + (self.tap_b - self.tap_a) * t
                } else {
                    self.tap_a
                }
            }
        }
    }

    /// Schreibt ein Sample in den Ringpuffer.
    #[inline]
    pub fn schreiben(&mut self, x: f64) {
        self.verz.schreiben(x);
    }

    /// Liest das verzögerte Sample (mit optionalem Modulations-Offset in Samples) und führt die
    /// Zeit-Nachführung um genau ein Sample weiter.
    #[inline]
    pub fn lesen_und_weiter(&mut self, mod_samples: f64) -> f64 {
        let m = if mod_samples.is_finite() { mod_samples } else { 0.0 };
        let max_d = (self.verz.max_samples().saturating_sub(3)) as f64;
        match self.modus {
            ZeitWechselModus::BandRepitch => {
                let diff = self.ziel - self.band_pos;
                if diff.abs() <= 1.0e-5 {
                    self.band_pos = self.ziel;
                } else {
                    let delta = (diff * self.band_koeff).clamp(-self.band_max_slew, self.band_max_slew);
                    self.band_pos += delta;
                }
                let d = (self.band_pos + m).clamp(2.0, max_d.max(2.0));
                self.verz.lesen_hermite(d)
            }
            ZeitWechselModus::SanftCrossfade => {
                if !self.fade_aktiv && (self.ziel - self.tap_a).abs() > 0.15 {
                    self.tap_b = self.ziel;
                    self.fade_pos = 0;
                    self.fade_aktiv = true;
                }
                if self.fade_aktiv {
                    let da = (self.tap_a + m).clamp(2.0, max_d.max(2.0));
                    let db = (self.tap_b + m).clamp(2.0, max_d.max(2.0));
                    let ya = self.verz.lesen_hermite(da);
                    let yb = self.verz.lesen_hermite(db);
                    let t = self.fade_pos as f64 / self.fade_laenge as f64;
                    // Raised-Cosine-Überblendung: C¹-glatt an beiden Rändern
                    let w = 0.5 * (1.0 - (PI * t).cos());
                    self.fade_pos += 1;
                    if self.fade_pos >= self.fade_laenge {
                        self.tap_a = self.tap_b;
                        self.fade_aktiv = false;
                        self.fade_pos = 0;
                    }
                    ya + (yb - ya) * w
                } else {
                    let da = (self.tap_a + m).clamp(2.0, max_d.max(2.0));
                    self.verz.lesen_hermite(da)
                }
            }
        }
    }

    /// Steht die Verzögerung ruhig auf ihrem Ziel (kein Glide, kein aktiver Crossfade)?
    #[inline]
    pub fn ruht(&self) -> bool {
        match self.modus {
            ZeitWechselModus::BandRepitch => (self.ziel - self.band_pos).abs() <= 1.0e-5,
            ZeitWechselModus::SanftCrossfade => !self.fade_aktiv && (self.ziel - self.tap_a).abs() <= 0.15,
        }
    }

    /// O(1)-Stille-Fortschritt (blockgrößen-invariant, löscht ausklingende Ringplätze scheibenweise).
    #[inline]
    pub fn stille_vorruecken(&mut self, n: usize) {
        self.verz.stille_vorruecken(n);
    }

    #[inline]
    pub fn markieren_unrein(&mut self) {
        self.verz.markieren_unrein();
    }

    /// Löscht den Pufferinhalt und rastet die Verzögerung ein.
    pub fn zuruecksetzen(&mut self) {
        self.verz.zuruecksetzen();
        self.einrasten();
    }
}
