//! Spezial-Bausteine für den Feedback-Weg:
//! * [`HilbertFreqShifter`]: Einseitenband-Frequenzschieber in Hz (Vorbild Sonic Charge Echobode)
//!   auf Basis des elliptischen 12-Stufen-Polyphasen-Hilbert-Transformators ([`Phasenteiler`]).
//! * [`DualWindowPitchShifter`]: Gekreuzter Dual-Hann-Fenster-Pitch-Shifter für seidigen
//!   Shimmer-Hall (+12 ST / +7 ST / −12 ST).
use super::verzoegerung::{Verzoegerung, bereinigen};
use crate::bausteine::phasenteiler::Phasenteiler;
use std::f64::consts::{FRAC_PI_2, TAU};

/// Einseitenband-Frequenzschieber (Stereo, in Hz, bipolar ±).
///
/// `(B)` Nutzt OSYNTHs elliptischen 12-Stufen-IIR-Hilbert-Transformator ([`Phasenteiler`],
/// Ansari 1987) mit > 50 dB Spiegelseitenband-Unterdrückung über das gesamte hörbare Band
/// oberhalb von ~35 Hz, gekoppelt mit einem 64-Bit-Quadratur-Oszillator:
///
/// Für `x(t) = cos(ωt)` liefert [`Phasenteiler`] ein analytisches Paar `(I, Q)` mit 90°
/// Phasenversatz. Durch komplexe Mischung `y = I · cos(ω_s t) ∓ Q · sin(ω_s t)` entsteht eine
/// echte Frequenzverschiebung `ω → ω + ω_s` bei Unterdrückung des Spiegelseitenbands `ω − ω_s`.
#[derive(Clone, Debug)]
pub struct HilbertFreqShifter {
    hilbert: [Phasenteiler; 2],
    phase: f64,
    abtastrate: f64,
}

impl HilbertFreqShifter {
    pub fn neu(abtastrate: f64) -> Self {
        let sr = abtastrate.max(1000.0);
        // 30 Hz Übergangsgrenze: > 50 dB Spiegelseitenband-Unterdrückung von 40 Hz bis 20 kHz
        HilbertFreqShifter {
            hilbert: [Phasenteiler::neu(30.0, sr), Phasenteiler::neu(30.0, sr)],
            phase: 0.0,
            abtastrate: sr,
        }
    }

    /// Verschiebt ein Stereo-Sample um `shift_hz` (bipolar, z. B. `−500…+500 Hz`).
    /// `stereo_versatz_rad`: optionaler Quadratur-Phasenversatz zwischen L und R (z. B. `0.0` für
    /// phasengleiche Verschiebung oder `0.4` für breite Stereo-Spiralen).
    #[inline]
    pub fn schritt(&mut self, l: f64, r: f64, shift_hz: f64, stereo_versatz_rad: f64) -> (f64, f64) {
        let f = if shift_hz.is_finite() { shift_hz.clamp(-2000.0, 2000.0) } else { 0.0 };
        let (il, ql) = self.hilbert[0].schritt(bereinigen(l));
        let (ir, qr) = self.hilbert[1].schritt(bereinigen(r));
        let (sin_l, cos_l) = (TAU * self.phase).sin_cos();
        let (sin_r, cos_r) = if stereo_versatz_rad.abs() < 1e-9 {
            (sin_l, cos_l)
        } else {
            (TAU * self.phase + stereo_versatz_rad).sin_cos()
        };
        // Vorzeichenwahl für Phasenteiler (Ansari: `z -> -j z`, Q liegt um +90° vor bzw. −90° nach I):
        // Bei `x = sin(wt)` eilt Q um −90° nach (`cos(wt)` -> I = sin, Q = -cos):
        // `I*cos(ws*t) - Q*sin(ws*t) = sin(wt)*cos(ws*t) + cos(wt)*sin(ws*t) = sin((w + ws)*t)`!
        let yl = bereinigen(il * cos_l - ql * sin_l);
        let yr = bereinigen(ir * cos_r - qr * sin_r);

        let inc = f / self.abtastrate;
        self.phase = (self.phase + inc).rem_euclid(1.0);
        (yl, yr)
    }

    /// Hilfsfunktion: 90°-Stereo-Spirale (`FRAC_PI_2` Versatz).
    #[inline]
    pub fn schritt_spirale(&mut self, l: f64, r: f64, shift_hz: f64, breite: f64) -> (f64, f64) {
        self.schritt(l, r, shift_hz, breite.clamp(0.0, 1.0) * FRAC_PI_2)
    }

    pub fn zuruecksetzen(&mut self) {
        self.hilbert[0].zuruecksetzen();
        self.hilbert[1].zuruecksetzen();
        self.phase = 0.0;
    }
}

/// Seidiger Dual-Window-Pitch-Shifter (Stereo) mit exakt konstanter Hann-Überlappungssumme (`COLA = 1`).
///
/// `(B)` Zwei um 180° phasenversetzte Leseköpfe fahren mit Geschwindigkeit `2^(st/12)` durch einen
/// gemeinsamen Ringpuffer (Fenster ~52 ms, 4-Punkt-Hermite-Interpolation). Da
/// `hann(p) + hann(p + 0,5) ≡ 1` gilt, entstehen keinerlei Amplituden-Rippel oder Klicks.
#[derive(Clone, Debug)]
pub struct DualWindowPitchShifter {
    puffer: [Verzoegerung; 2],
    fenster: f64,
    phase: f64,
    /// Zweite optionale Stimme für Akkord-Shimmer (+12 & +7 ST gleichzeitig ohne Zusatz-Allokation!)
    phase_b: f64,
}

impl DualWindowPitchShifter {
    /// Legt einen Stereo-Pitch-Shifter mit musikalischem ~80-ms-Hann-Fenster an.
    pub fn neu(abtastrate: f64) -> Self {
        let sr = abtastrate.max(1000.0);
        let fenster = (0.080 * sr).round().clamp(512.0, 12_288.0);
        let max_s = (fenster as usize) + 64;
        DualWindowPitchShifter {
            puffer: [Verzoegerung::neu(max_s), Verzoegerung::neu(max_s)],
            fenster,
            phase: 0.0,
            phase_b: 0.25,
        }
    }

    #[inline]
    fn hann(ph: f64) -> f64 {
        0.5 * (1.0 - (TAU * ph).cos())
    }

    #[inline]
    fn lesen_stimme(buf: &Verzoegerung, fenster: f64, phase: f64) -> f64 {
        let p0 = phase;
        let p1 = if p0 >= 0.5 { p0 - 0.5 } else { p0 + 0.5 };
        let d0 = 3.0 + p0 * fenster;
        let d1 = 3.0 + p1 * fenster;
        let w0 = Self::hann(p0);
        let w1 = Self::hann(p1);
        buf.lesen_hermite(d0) * w0 + buf.lesen_hermite(d1) * w1
    }

    /// Schreibt das Stereo-Sample und liefert das um `halbtoene` verschobene Stereo-Sample.
    #[inline]
    pub fn schritt(&mut self, l: f64, r: f64, halbtoene: f64) -> (f64, f64) {
        self.puffer[0].schreiben(l);
        self.puffer[1].schreiben(r);
        let st = if halbtoene.is_finite() { halbtoene.clamp(-24.0, 24.0) } else { 0.0 };
        let verhaeltnis = 2.0f64.powf(st / 12.0);
        // Verzögerungs-Änderung je Sample: `1 - ratio` (für +12 ST = -1 Sample/Sample -> Phase läuft rückwärts)
        let delta_p = (1.0 - verhaeltnis) / self.fenster;
        self.phase = (self.phase + delta_p).rem_euclid(1.0);
        // Leichter Phasenversatz auf dem rechten Kanal für noch breiteren, natürlicheren Shimmer
        let ph_r = (self.phase + 0.17).rem_euclid(1.0);
        let yl = Self::lesen_stimme(&self.puffer[0], self.fenster, self.phase);
        let yr = Self::lesen_stimme(&self.puffer[1], self.fenster, ph_r);
        (bereinigen(yl), bereinigen(yr))
    }

    /// Zweistimmiger Akkord-Shimmer (z. B. `+12 ST` und `+7 ST` gemischt aus demselben Ringpuffer).
    #[inline]
    pub fn schritt_zweiklang(&mut self, l: f64, r: f64, st_a: f64, st_b: f64, misch_b: f64) -> (f64, f64) {
        self.puffer[0].schreiben(l);
        self.puffer[1].schreiben(r);
        let ra = 2.0f64.powf(st_a.clamp(-24.0, 24.0) / 12.0);
        let rb = 2.0f64.powf(st_b.clamp(-24.0, 24.0) / 12.0);
        self.phase = (self.phase + (1.0 - ra) / self.fenster).rem_euclid(1.0);
        self.phase_b = (self.phase_b + (1.0 - rb) / self.fenster).rem_euclid(1.0);
        let ph_ar = (self.phase + 0.17).rem_euclid(1.0);
        let ph_br = (self.phase_b + 0.31).rem_euclid(1.0);
        let mb = misch_b.clamp(0.0, 1.0);
        let ma = 1.0 - mb;
        let yl = ma * Self::lesen_stimme(&self.puffer[0], self.fenster, self.phase)
            + mb * Self::lesen_stimme(&self.puffer[0], self.fenster, self.phase_b);
        let yr = ma * Self::lesen_stimme(&self.puffer[1], self.fenster, ph_ar)
            + mb * Self::lesen_stimme(&self.puffer[1], self.fenster, ph_br);
        (bereinigen(yl), bereinigen(yr))
    }

    pub fn zuruecksetzen(&mut self) {
        self.puffer[0].zuruecksetzen();
        self.puffer[1].zuruecksetzen();
        self.phase = 0.0;
        self.phase_b = 0.25;
    }
}
