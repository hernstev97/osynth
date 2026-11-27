//! Zeitachse und Mixer-Rechnung.
//!
//! ## Zeit
//! Der Kern zählt die Abspielposition in **Samples der Zeitachse** (`i64`). Schläge und Samples
//! hängen über einen Anker zusammen: `sample(b) = anker_sample + round((b − anker_schlag) · spb)`.
//! Jedes Ereignis (Note, Clip-Anfang, Klick) bekommt so genau ein Sample, egal wie die Blöcke
//! liegen. Ändert sich das Tempo, wird an der aktuellen Position neu verankert.
//!
//! ## Pan
//! * **Mono-Quellen** (Audiospur mit nur Mono-Samples bzw. Mono-Eingang): Gesetz mit gleicher
//!   Leistung, Mitte −3 dB je Seite (`cos`/`sin`). Ganz links: links 0 dB, rechts still.
//! * **Stereo-Quellen** (Instrumente, Stereo-Samples, Busse, Master): **Balance** wie in Logic.
//!   Mitte 0 dB auf beiden Seiten, Drehen dämpft nur die Gegenseite (Sinus-Verlauf, halb
//!   gedreht −3 dB, ganz gedreht still). So ändert ein Stereo-Signal in der Mitte seinen Pegel nicht.
use std::f32::consts::FRAC_PI_2;
use std::f32::consts::FRAC_PI_4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Zeitachse {
    pub anker_schlag: f64,
    pub anker_sample: i64,
    /// Samples pro Schlag
    pub spb: f64,
}

impl Zeitachse {
    pub fn neu(abtastrate: f64, tempo: f64) -> Self {
        Zeitachse { anker_schlag: 0.0, anker_sample: 0, spb: abtastrate * 60.0 / tempo }
    }

    #[inline]
    pub fn sample(&self, schlag: f64) -> i64 {
        self.anker_sample + ((schlag - self.anker_schlag) * self.spb).round() as i64
    }

    #[inline]
    pub fn schlag(&self, sample: i64) -> f64 {
        self.anker_schlag + (sample - self.anker_sample) as f64 / self.spb
    }

    /// Neues Tempo ab der Position `jetzt` (Sample der Zeitachse).
    pub fn tempo_setzen(&mut self, abtastrate: f64, tempo: f64, jetzt: i64) {
        let b = self.schlag(jetzt);
        self.anker_schlag = b;
        self.anker_sample = jetzt;
        self.spb = abtastrate * 60.0 / tempo;
    }
}

/// Pan-Faktoren (links, rechts) für `pan` in −1…+1.
#[inline]
pub(crate) fn pan_faktoren(pan: f32, mono: bool) -> (f32, f32) {
    let p = if pan.is_finite() { pan.clamp(-1.0, 1.0) } else { 0.0 };
    if mono {
        let w = (p + 1.0) * FRAC_PI_4;
        (w.cos(), w.sin())
    } else if p > 0.0 {
        ((p * FRAC_PI_2).cos(), 1.0)
    } else {
        (1.0, (-p * FRAC_PI_2).cos())
    }
}

/// `x *= g`, linear von `von` nach `nach` über den Block.
#[inline]
pub(crate) fn rampe_anwenden(x: &mut [f32], von: f32, nach: f32) {
    let n = x.len();
    if n == 0 {
        return;
    }
    if von == nach {
        if nach != 1.0 {
            for v in x {
                *v *= nach;
            }
        }
        return;
    }
    let d = (nach - von) / n as f32;
    for (i, v) in x.iter_mut().enumerate() {
        *v *= von + d * (i + 1) as f32;
    }
}

/// `ziel += quelle · g`, linear von `von` nach `nach` über den Block.
#[inline]
pub(crate) fn rampe_addieren(quelle: &[f32], ziel: &mut [f32], von: f32, nach: f32) {
    let n = quelle.len().min(ziel.len());
    if n == 0 || (von == 0.0 && nach == 0.0) {
        return;
    }
    if von == nach {
        for i in 0..n {
            ziel[i] += quelle[i] * nach;
        }
        return;
    }
    let d = (nach - von) / n as f32;
    for i in 0..n {
        ziel[i] += quelle[i] * (von + d * (i + 1) as f32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeitachse_eindeutig() {
        let mut z = Zeitachse::neu(48000.0, 120.0);
        assert_eq!(z.sample(1.0), 24000);
        assert_eq!(z.sample(0.25), 6000);
        assert!((z.schlag(36000) - 1.5).abs() < 1e-12);
        z.tempo_setzen(48000.0, 60.0, 48000);
        // bei Schlag 2 verankert, jetzt 48000 Samples pro Schlag
        assert_eq!(z.sample(2.0), 48000);
        assert_eq!(z.sample(3.0), 96000);
    }

    #[test]
    fn pan_gesetze() {
        let (l, r) = pan_faktoren(0.0, true);
        assert!((20.0 * l.log10() + 3.0103).abs() < 0.01);
        assert!((l - r).abs() < 1e-6);
        let (l, r) = pan_faktoren(-1.0, true);
        assert!((l - 1.0).abs() < 1e-6 && r.abs() < 1e-6);
        assert_eq!(pan_faktoren(0.0, false), (1.0, 1.0));
        let (l, r) = pan_faktoren(1.0, false);
        assert!(l.abs() < 1e-6 && r == 1.0);
        let (l, r) = pan_faktoren(-0.5, false);
        assert_eq!(l, 1.0);
        assert!((20.0 * r.log10() + 3.0103).abs() < 0.01);
    }
}
