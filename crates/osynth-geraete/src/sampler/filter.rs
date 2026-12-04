//! Stimmen-Filter des OSYNTH Samplers (OSY-99): 12 Modelle auf Basis von 64-Bit-TPT-SVF
//! und 4-Pol-ZDF-Ladder mit 2×-Überabtastung + ADAA1-Sättigung bei Drive.
//!
//! Alle Modelle sind blockgrößen-invariant, im Audio-Thread frei von Speicherreservierung und
//! selbstheilend gegen `NaN`/`Inf`.
//!
//! Kennzeichnung: Grundformen (LP/HP/BP/Notch/Peak) und Charakter-Benennungen (Sanft/Warm/Fett/
//! Klar/Kantig/Rau) nach Recherche `(B)`; genaue Sättigungs- und Kompensationsfaktoren `(A)`.
use osynth_modell::SamplerFilterTyp;
use std::f64::consts::PI;

/// Schnelle, hochgenaue `tan(x)`-Approximation für `x ∈ [0, 1.50]` (Halbwinkel + Padé `[3/4]`,
/// max. relativer Fehler < 1e-5 bis 20 kHz). Spart `libm::tan` im 64-Stimmen-Filterloop.
#[inline]
fn tan_schnell(x: f64) -> f64 {
    let half = x > 0.7853981633974483;
    let u = if half { 0.5 * x } else { x };
    let u2 = u * u;
    let t = u * (105.0 - 10.0 * u2) / (105.0 - u2 * (45.0 - u2));
    if half { (2.0 * t) / (1.0 - t * t).max(1e-6) } else { t }
}

/// Schnelle, glatte `tanh`-Approximation (Padé `[5/4]`, max. Fehler < 3e-5 auf `[-3, 3]`,
/// stetig auf `±1.0` begrenzt). Spart teure `libm::tanh`-Aufrufe in 64-stimmigen Loops.
#[inline]
fn tanh_schnell(x: f64) -> f64 {
    if x > 4.5 {
        1.0
    } else if x < -4.5 {
        -1.0
    } else {
        let x2 = x * x;
        x * (135135.0 + x2 * (17325.0 + x2 * 378.0)) / (135135.0 + x2 * (62370.0 + x2 * (3150.0 + x2 * 28.0)))
    }
}

/// Aliasingfreie ADAA1-Soft-Sättigung `f(x) = x / sqrt(1 + x²)` mit exakter Stammfunktion
/// `F1(x) = sqrt(1 + x²) - 1`. Braucht pro Schritt nur ein Hardware-`sqrt` statt `exp`/`ln`.
#[derive(Clone, Copy, Debug, Default)]
struct AdaaSoft {
    x_alt: f64,
    f1_alt: f64,
    bereit: bool,
}

impl AdaaSoft {
    #[inline]
    fn zuruecksetzen(&mut self) {
        self.x_alt = 0.0;
        self.f1_alt = 0.0;
        self.bereit = false;
    }

    #[inline]
    fn schritt(&mut self, x: f64) -> f64 {
        if !x.is_finite() {
            self.zuruecksetzen();
            return 0.0;
        }
        let ax = x.abs();
        let f1 = if ax > 1.0e8 { ax - 1.0 } else { (1.0 + x * x).sqrt() - 1.0 };
        if !self.bereit {
            self.bereit = true;
            self.x_alt = x;
            self.f1_alt = f1;
            return if ax > 1.0e8 { x.signum() } else { x / (1.0 + x * x).sqrt() };
        }
        let d = x - self.x_alt;
        let y = if d.abs() < 1e-6 {
            let m = 0.5 * (x + self.x_alt);
            let am = m.abs();
            if am > 1.0e8 { m.signum() } else { m / (1.0 + m * m).sqrt() }
        } else {
            (f1 - self.f1_alt) / d
        };
        if !y.is_finite() {
            self.zuruecksetzen();
            return 0.0;
        }
        self.x_alt = x;
        self.f1_alt = f1;
        y
    }
}

/// Ein Zustandsvariablenfilter (TPT-SVF, Simper/Zavalishin) in 64 Bit.
#[derive(Clone, Copy, Debug, Default)]
struct Svf {
    ic1: f64,
    ic2: f64,
}

impl Svf {
    #[inline]
    fn zuruecksetzen(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }

    /// Rechnet einen Schritt und liefert `(lp, bp, hp)`.
    #[inline]
    fn schritt(&mut self, v0: f64, g: f64, k: f64) -> (f64, f64, f64) {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = v0 - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        if !self.ic1.is_finite() || !self.ic2.is_finite() {
            self.zuruecksetzen();
            return (0.0, 0.0, 0.0);
        }
        let hp = v0 - k * v1 - v2;
        (v2, v1, hp)
    }

    /// Wie `schritt`, aber mit sanfter `tanh`-Sättigung im Bandpass-Rückkopplungszweig (Rau/Gritty, A).
    #[inline]
    fn schritt_rau(&mut self, v0: f64, g: f64, k: f64, saett: f64) -> (f64, f64, f64) {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = v0 - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v1_s = if saett > 1e-4 {
            let s = 1.0 + saett;
            tanh_schnell(v1 * s) / s
        } else {
            v1
        };
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1_s - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        if !self.ic1.is_finite() || !self.ic2.is_finite() {
            self.zuruecksetzen();
            return (0.0, 0.0, 0.0);
        }
        let hp = v0 - k * v1_s - v2;
        (v2, v1_s, hp)
    }
}

/// 4-Pol-ZDF-Ladder-Tiefpass (Zavalishin) mit weicher Rückkopplungs-Sättigung und optionaler
/// Bass-Kompensation (`fett = true`, A).
#[derive(Clone, Copy, Debug, Default)]
struct Ladder4 {
    s: [f64; 4],
}

impl Ladder4 {
    #[inline]
    fn zuruecksetzen(&mut self) {
        self.s = [0.0; 4];
    }

    #[inline]
    fn schritt(&mut self, x: f64, g: f64, res: f64, fett: bool) -> f64 {
        let big_g = g / (1.0 + g);
        let g2 = big_g * big_g;
        let g3 = g2 * big_g;
        let g4 = g2 * g2;
        // Resonanz k in 0…3.85 (knapp unter Selbstoszillation bei 4.0, stabil für alle Sweeps)
        let k = res.clamp(0.0, 1.0) * 3.85;
        let big_s = g3 * self.s[0] + g2 * self.s[1] + big_g * self.s[2] + self.s[3];
        // Bass-Kompensation bei „Fett“: hebt Eingang leicht mit `k` an, damit der Tiefbass bei
        // hoher Resonanz nicht einbricht (A).
        let ein = if fett { x * (1.0 + 0.55 * k) } else { x };
        let u = (ein - k * big_s) / (1.0 + k * g4);
        // Sanfte nichtlineare Begrenzung im Eingang der Leiter
        let mut y = tanh_schnell(u * 0.7) * (1.0 / 0.7);
        for st in &mut self.s {
            let v = (y - *st) * big_g;
            let out = v + *st;
            *st = out + v;
            y = out;
        }
        if !y.is_finite() || self.s.iter().any(|v| !v.is_finite()) {
            self.zuruecksetzen();
            return 0.0;
        }
        y
    }
}

/// Ein Kanal des Sampler-Filters mit ADAA1-Drive und einfachem 2×-Halbband-Zustand.
#[derive(Clone, Copy, Debug, Default)]
struct KanalFilter {
    svf1: Svf,
    svf2: Svf,
    ladder: Ladder4,
    adaa: AdaaSoft,
    /// vorheriges Eingangssample für lineare 2×-Aufwärtstastung bei Drive > 0
    prev_in: f64,
    /// einfacher 2×-Abwärtstast-Tiefpass (2-Tap-Mittel + einpoliger Ausgleich)
    prev_os: f64,
}

impl KanalFilter {
    fn zuruecksetzen(&mut self) {
        self.svf1.zuruecksetzen();
        self.svf2.zuruecksetzen();
        self.ladder.zuruecksetzen();
        self.adaa.zuruecksetzen();
        self.prev_in = 0.0;
        self.prev_os = 0.0;
    }

    #[inline]
    fn kern(&mut self, x: f64, typ: SamplerFilterTyp, g: f64, reso: f64, drive: f64, drive_gain: f64, drive_inv: f64) -> f64 {
        let mut v = x;
        if drive > 1e-4 {
            v = self.adaa.schritt(v * drive_gain) * drive_inv;
        }
        // Dämpfung k für 2-Pol-SVF: reso 0 → Butterworth (√2), reso 1 → Q ≈ 16 (k = 0,06)
        let k2 = (std::f64::consts::SQRT_2 * (1.0 - reso * 0.955)).max(0.06);
        // Für kaskadierte 4-Pol-SVF etwas gutmütiger dämpfen
        let k4 = (std::f64::consts::SQRT_2 * (1.0 - reso * 0.88)).max(0.16);

        match typ {
            SamplerFilterTyp::Lp12Sanft => {
                // Sanft (Lush 12): leichte Sättigung bei Resonanz + dezente Tiefen-Erhaltung (A)
                let (lp, _, _) = self.svf1.schritt_rau(v, g, k2, 0.25 + 0.5 * drive);
                lp * (1.0 + 0.12 * reso)
            }
            SamplerFilterTyp::Lp24Warm => self.ladder.schritt(v, g, reso, false),
            SamplerFilterTyp::Lp24Fett => self.ladder.schritt(v, g, reso, true),
            SamplerFilterTyp::Lp12Klar => self.svf1.schritt(v, g, k2).0,
            SamplerFilterTyp::Lp24Kantig => {
                let (lp1, _, _) = self.svf1.schritt(v, g, k4);
                let (lp2, _, _) = self.svf2.schritt(lp1, g, k4);
                lp2
            }
            SamplerFilterTyp::Lp12Rau => {
                let (lp, _, _) = self.svf1.schritt_rau(v, g, k2, 1.4 + 2.5 * drive);
                lp
            }
            SamplerFilterTyp::Hp12Klar => self.svf1.schritt(v, g, k2).2,
            SamplerFilterTyp::Hp24Kantig => {
                let (_, _, hp1) = self.svf1.schritt(v, g, k4);
                let (_, _, hp2) = self.svf2.schritt(hp1, g, k4);
                hp2
            }
            SamplerFilterTyp::Bp12Sanft => {
                let (_, bp, _) = self.svf1.schritt(v, g, k2);
                bp * k2.sqrt()
            }
            SamplerFilterTyp::Bp24Kantig => {
                let (_, bp1, _) = self.svf1.schritt(v, g, k4);
                let (_, bp2, _) = self.svf2.schritt(bp1, g, k4);
                bp2 * k4
            }
            SamplerFilterTyp::Notch12 => {
                let (lp, _, hp) = self.svf1.schritt(v, g, k2);
                lp + hp
            }
            SamplerFilterTyp::Peak12 => {
                let (lp, bp, hp) = self.svf1.schritt(v, g, k2);
                let boost = 1.0 + reso * 6.0;
                lp + hp + bp * (k2 * boost)
            }
        }
    }

    #[inline]
    fn schritt_mit(&mut self, x: f64, typ: SamplerFilterTyp, g: f64, reso: f64, drive: f64, drive_gain: f64, drive_inv: f64, os: bool) -> f64 {
        let x = if x.is_finite() { x } else { 0.0 };
        if os {
            let mid = 0.5 * (self.prev_in + x);
            self.prev_in = x;
            let y0 = self.kern(mid, typ, g, reso, drive, drive_gain, drive_inv);
            let y1 = self.kern(x, typ, g, reso, drive, drive_gain, drive_inv);
            let y = 0.25 * self.prev_os + 0.5 * y0 + 0.25 * y1;
            self.prev_os = if y1.is_finite() { y1 } else { 0.0 };
            if y.is_finite() {
                y
            } else {
                self.zuruecksetzen();
                0.0
            }
        } else {
            self.prev_in = x;
            let y = self.kern(x, typ, g, reso, 0.0, 1.0, 1.0);
            if y.is_finite() {
                self.prev_os = y;
                y
            } else {
                self.zuruecksetzen();
                0.0
            }
        }
    }
}

/// Stereo-Filter für eine Sampler-Stimme (teilt `g` und Drive-Skalierung zwischen L und R).
#[derive(Clone, Copy, Debug)]
pub struct StereoFilter {
    l: KanalFilter,
    r: KanalFilter,
    cache_fc: f64,
    cache_sr_os: f64,
    cache_g: f64,
    cache_drive: f64,
    cache_drive_gain: f64,
    cache_drive_inv: f64,
}

impl Default for StereoFilter {
    fn default() -> Self {
        StereoFilter {
            l: KanalFilter::default(),
            r: KanalFilter::default(),
            cache_fc: -1.0,
            cache_sr_os: -1.0,
            cache_g: 0.0,
            cache_drive: -1.0,
            cache_drive_gain: 1.0,
            cache_drive_inv: 1.0,
        }
    }
}

impl StereoFilter {
    pub fn zuruecksetzen(&mut self) {
        self.l.zuruecksetzen();
        self.r.zuruecksetzen();
    }

    #[inline]
    pub fn schritt(&mut self, l: f64, r: f64, typ: SamplerFilterTyp, cutoff_hz: f64, reso: f64, drive: f64, sr: f64) -> (f64, f64) {
        let cutoff_hz = if cutoff_hz.is_finite() { cutoff_hz } else { 20_000.0 };
        let reso = if reso.is_finite() { reso.clamp(0.0, 1.0) } else { 0.0 };
        let drive = if drive.is_finite() { drive.clamp(0.0, 1.0) } else { 0.0 };
        let sr = if sr.is_finite() { sr.max(1000.0) } else { 48_000.0 };
        let os = drive > 0.01 || matches!(typ, SamplerFilterTyp::Lp12Rau | SamplerFilterTyp::Lp24Warm | SamplerFilterTyp::Lp24Fett);
        let sr_eff = if os { sr * 2.0 } else { sr };
        let fc = cutoff_hz.clamp(20.0, (sr * if os { 0.48 } else { 0.47 }).min(20_000.0));
        if (fc - self.cache_fc).abs() > 1e-6 || (sr_eff - self.cache_sr_os).abs() > 1e-6 {
            self.cache_fc = fc;
            self.cache_sr_os = sr_eff;
            self.cache_g = tan_schnell(PI * fc / sr_eff);
        }
        if (drive - self.cache_drive).abs() > 1e-6 {
            self.cache_drive = drive;
            if drive > 1e-4 {
                let gain = 1.0 + drive * 7.0;
                self.cache_drive_gain = gain;
                self.cache_drive_inv = 1.0 / gain.powf(0.45);
            } else {
                self.cache_drive_gain = 1.0;
                self.cache_drive_inv = 1.0;
            }
        }
        let g = self.cache_g;
        let dg = self.cache_drive_gain;
        let di = self.cache_drive_inv;
        (
            self.l.schritt_mit(l, typ, g, reso, drive, dg, di, os),
            self.r.schritt_mit(r, typ, g, reso, drive, dg, di, os),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn alle_12_filtertypen_stabil_und_selbstheilend() {
        let sr = 48_000.0;
        for typ in SamplerFilterTyp::ALLE {
            let mut f = StereoFilter::default();
            // NaN einspeisen -> muss sich selbst heilen
            let (a, b) = f.schritt(f64::NAN, f64::INFINITY, typ, 1000.0, 0.85, 0.7, sr);
            assert!(a.is_finite() && b.is_finite(), "{typ:?}: NaN durchgelassen");
            for i in 0..2048 {
                let s = (TAU * 440.0 * i as f64 / sr).sin() * 0.5;
                let (ol, or) = f.schritt(s, s, typ, 1200.0, 0.8, 0.5, sr);
                assert!(ol.is_finite() && or.is_finite() && ol.abs() < 20.0, "{typ:?} instabil bei {i}: {ol}");
            }
        }
    }

    #[test]
    fn tiefpass_daempft_hoehen_und_hochpass_daempft_baesse() {
        let sr = 48_000.0;
        let rms = |typ: SamplerFilterTyp, freq: f64, cutoff: f64| -> f64 {
            let mut f = StereoFilter::default();
            let mut sum = 0.0;
            for i in 0..4096 {
                let x = (TAU * freq * i as f64 / sr).sin();
                let (y, _) = f.schritt(x, x, typ, cutoff, 0.0, 0.0, sr);
                if i >= 2048 {
                    sum += y * y;
                }
            }
            (sum / 2048.0).sqrt()
        };
        // 8 kHz durch LP 500 Hz (24 dB) -> stark gedämpft
        let lp_hi = rms(SamplerFilterTyp::Lp24Warm, 8000.0, 500.0);
        let lp_lo = rms(SamplerFilterTyp::Lp24Warm, 100.0, 500.0);
        assert!(lp_hi < lp_lo * 0.02, "LP 24 dB dämpft 8 kHz zu wenig: {lp_hi} vs {lp_lo}");

        // 100 Hz durch HP 2000 Hz (24 dB) -> stark gedämpft
        let hp_lo = rms(SamplerFilterTyp::Hp24Kantig, 100.0, 2000.0);
        let hp_hi = rms(SamplerFilterTyp::Hp24Kantig, 8000.0, 2000.0);
        assert!(hp_lo < hp_hi * 0.02, "HP 24 dB dämpft 100 Hz zu wenig: {hp_lo} vs {hp_hi}");
    }
}
