//! Bausteine der Drum-Synthese: Rauschen, Filter, Oszillatoren, Abschluss.
//! Gerechnet wird in `f64`, erst der fertige Klang wird zu `f32`.

use std::f64::consts::{PI, TAU};

/// Abtastrate aller Werks-Klänge.
pub(crate) const SR: f64 = 48_000.0;

/// Zahl der Samples für eine Dauer in Sekunden.
pub(crate) fn samples(sekunden: f64) -> usize {
    (sekunden * SR).round() as usize
}

/// Weißes Rauschen aus einer festen Saat (xorshift64*), Werte in [-1, 1).
pub(crate) struct Rauschen(u64);

impl Rauschen {
    pub(crate) fn neu(saat: u64) -> Self {
        Rauschen(saat.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub(crate) fn naechster(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        let bits = x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        bits as f64 / (1u64 << 52) as f64 - 1.0
    }

    pub(crate) fn puffer(saat: u64, laenge: usize) -> Vec<f64> {
        let mut r = Rauschen::neu(saat);
        (0..laenge).map(|_| r.naechster()).collect()
    }
}

/// Zustandsvariables Filter (trapezförmig integriert, nach Simper/Zavalishin).
/// Stabil bis kurz unter die halbe Abtastrate, liefert Tief-, Band- und Hochpass.
pub(crate) struct Svf {
    k: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    ic1: f64,
    ic2: f64,
}

/// Ausgänge eines Filterschritts.
pub(crate) struct SvfAus {
    pub tief: f64,
    /// Bandpass mit Verstärkung 1 bei der Mittenfrequenz.
    pub band: f64,
    pub hoch: f64,
}

impl Svf {
    pub(crate) fn neu(frequenz: f64, guete: f64) -> Self {
        let g = (PI * frequenz.min(SR * 0.45) / SR).tan();
        let k = 1.0 / guete;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        Svf {
            k,
            a1,
            a2,
            a3,
            ic1: 0.0,
            ic2: 0.0,
        }
    }

    pub(crate) fn schritt(&mut self, x: f64) -> SvfAus {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        SvfAus {
            tief: v2,
            band: self.k * v1,
            hoch: x - self.k * v1 - v2,
        }
    }
}

const BUTTERWORTH: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// Hochpass 2. Ordnung über den ganzen Puffer.
pub(crate) fn hochpass(x: &mut [f64], frequenz: f64) {
    let mut f = Svf::neu(frequenz, BUTTERWORTH);
    for s in x {
        *s = f.schritt(*s).hoch;
    }
}

/// Tiefpass 2. Ordnung über den ganzen Puffer.
pub(crate) fn tiefpass(x: &mut [f64], frequenz: f64) {
    let mut f = Svf::neu(frequenz, BUTTERWORTH);
    for s in x {
        *s = f.schritt(*s).tief;
    }
}

/// Bandpass über den ganzen Puffer.
pub(crate) fn bandpass(x: &mut [f64], frequenz: f64, guete: f64) {
    let mut f = Svf::neu(frequenz, guete);
    for s in x {
        *s = f.schritt(*s).band;
    }
}

/// Rechteck-Oszillator ohne hörbare Spiegelfrequenzen (PolyBLEP).
pub(crate) struct Rechteck {
    phase: f64,
    schritt: f64,
}

impl Rechteck {
    pub(crate) fn neu(frequenz: f64, phase: f64) -> Self {
        Rechteck {
            phase: phase.fract(),
            schritt: frequenz / SR,
        }
    }

    pub(crate) fn naechster(&mut self) -> f64 {
        let dt = self.schritt;
        let p = self.phase;
        let mut wert = if p < 0.5 { 1.0 } else { -1.0 };
        wert += poly_blep(p, dt);
        wert -= poly_blep((p + 0.5).fract(), dt);
        self.phase = (p + dt).fract();
        wert
    }
}

fn poly_blep(t: f64, dt: f64) -> f64 {
    if t < dt {
        let t = t / dt;
        2.0 * t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + 2.0 * t + 1.0
    } else {
        0.0
    }
}

/// Sinus mit laufender Phase, damit sich die Frequenz ohne Sprung ändern kann.
pub(crate) struct Sinus {
    phase: f64,
}

impl Sinus {
    pub(crate) fn neu() -> Self {
        Sinus { phase: 0.0 }
    }

    pub(crate) fn naechster(&mut self, frequenz: f64) -> f64 {
        let wert = (TAU * self.phase).sin();
        self.phase = (self.phase + frequenz / SR).fract();
        wert
    }
}

/// Abklingen mit Zeitkonstante `tau` (Sekunden): 1 bei t = 0, nach `tau` noch 37 %.
pub(crate) fn abklingen(t: f64, tau: f64) -> f64 {
    (-t / tau).exp()
}

/// Weiche Sättigung, auf Spitze 1 normiert. `staerke` 0 lässt das Signal unberührt.
pub(crate) fn saettigen(x: f64, staerke: f64) -> f64 {
    if staerke <= 0.0 {
        x
    } else {
        (x * staerke).tanh() / staerke.tanh()
    }
}

/// Sättigt einen ganzen Puffer. Er wird vorher auf Spitze 1 gebracht, damit
/// `staerke` unabhängig vom Pegel des Rohsignals dasselbe bedeutet.
pub(crate) fn saettigen_puffer(x: &mut [f64], staerke: f64) {
    let sp = spitze(x);
    if staerke <= 0.0 || sp <= 0.0 {
        return;
    }
    for s in x {
        *s = saettigen(*s / sp, staerke);
    }
}

pub(crate) fn spitze(x: &[f64]) -> f64 {
    x.iter().fold(0.0, |m, s| m.max(s.abs()))
}

/// Macht aus dem Rohsignal einen fertigen Klang:
/// 1. Gleichanteil und Rumpeln unter 20 Hz entfernen,
/// 2. Stille am Ende abschneiden (unter −72 dB der Spitze),
/// 3. Anfang und Ende blenden, damit nichts knackt (Ende genau 0),
/// 4. Rest-Gleichanteil abziehen und auf `ziel_dbfs` Spitze normieren.
pub(crate) fn abschluss(mut x: Vec<f64>, ziel_dbfs: f64) -> Vec<f32> {
    hochpass(&mut x, 20.0);

    let sp = spitze(&x);
    if sp <= 0.0 {
        return vec![0.0; x.len().min(64)];
    }
    let grenze = sp * 10f64.powf(-72.0 / 20.0);
    let letzter = x.iter().rposition(|s| s.abs() > grenze).unwrap_or(0);
    let ausblende = samples(0.008);
    x.truncate((letzter + ausblende).min(x.len()));

    let einblende = samples(0.0003).min(x.len() / 4);
    let ausblende = ausblende.min(x.len() / 2);
    blenden(&mut x, einblende, ausblende);

    // Der Mittelwert eines endlichen Ausschnitts ist nie genau 0. Den Rest unter
    // demselben Fenster abziehen, damit Anfang und Ende bei 0 bleiben.
    let mut fenster = vec![1.0; x.len()];
    blenden(&mut fenster, einblende, ausblende);
    let summe: f64 = x.iter().sum();
    let flaeche: f64 = fenster.iter().sum();
    if flaeche > 0.0 {
        let versatz = summe / flaeche;
        for (s, f) in x.iter_mut().zip(&fenster) {
            *s -= versatz * f;
        }
    }

    let faktor = 10f64.powf(ziel_dbfs / 20.0) / spitze(&x).max(1e-12);
    x.iter().map(|s| (s * faktor) as f32).collect()
}

/// Blendet Anfang (linear) und Ende (Kosinus) ein und aus.
fn blenden(x: &mut [f64], ein: usize, aus: usize) {
    let n = x.len();
    for (i, s) in x.iter_mut().take(ein).enumerate() {
        *s *= i as f64 / ein as f64;
    }
    for i in 0..aus.min(n) {
        // Letztes Sample bekommt genau 0.
        let w = 0.5 - 0.5 * (PI * i as f64 / aus as f64).cos();
        x[n - 1 - i] *= w;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messung;

    /// Ein Rohsignal mit allem, was der Abschluss beseitigen soll: Gleichanteil
    /// über die ganze Länge, ausklingendes Rumpeln bei 4 Hz, harter Einsatz,
    /// langes leeres Ende.
    fn schmutzig() -> Vec<f64> {
        (0..samples(1.5))
            .map(|i| {
                let t = i as f64 / SR;
                let ton = (TAU * 1000.0 * t).cos() * abklingen(t, 0.05);
                ton + 0.3 + 0.05 * (TAU * 4.0 * t).sin() * abklingen(t, 0.3)
            })
            .collect()
    }

    #[test]
    fn abschluss_entfernt_gleichanteil_und_rumpeln() {
        let x = abschluss(schmutzig(), -6.0);
        assert!(messung::gleichanteil(&x).abs() < 1e-6);
        let unten = messung::band_anteil(&x, 48_000, 0.0, 15.0);
        assert!(unten < 0.01, "{:.1} % unter 15 Hz", unten * 100.0);
        let ton = messung::band_anteil(&x, 48_000, 900.0, 1100.0);
        assert!(ton > 0.95, "nur {:.1} % beim Ton", ton * 100.0);
    }

    #[test]
    fn abschluss_blendet_normiert_und_kuerzt() {
        let x = abschluss(schmutzig(), -6.0);
        assert_eq!(x[0], 0.0);
        assert_eq!(*x.last().unwrap(), 0.0);
        assert!((messung::spitze_dbfs(&x) + 6.0).abs() < 0.01);
        // Der Ton ist nach 0,05 · ln(4000) ≈ 0,41 s unter −72 dB; der Rest fällt weg.
        // Ohne den Hochpass hielte der Gleichanteil den Klang auf voller Länge.
        let dauer = x.len() as f64 / SR;
        assert!((0.3..0.8).contains(&dauer), "Dauer {dauer:.2} s");
    }

    #[test]
    fn abschluss_von_stille_bleibt_stille() {
        let x = abschluss(vec![0.0; 1000], -3.0);
        assert!(x.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn rauschen_ist_fest_und_gleichmaessig() {
        let a = Rauschen::puffer(5, 20_000);
        assert_eq!(a, Rauschen::puffer(5, 20_000));
        assert_ne!(a, Rauschen::puffer(6, 20_000));
        assert!(a.iter().all(|s| (-1.0..1.0).contains(s)));
        let mittel = a.iter().sum::<f64>() / a.len() as f64;
        let streuung = (a.iter().map(|s| s * s).sum::<f64>() / a.len() as f64).sqrt();
        assert!(mittel.abs() < 0.02, "Mittel {mittel}");
        // Gleichverteilt in ±1: Effektivwert 1/√3.
        assert!((streuung - 0.577).abs() < 0.02, "Effektivwert {streuung}");
    }

    #[test]
    fn filter_lassen_durch_und_sperren() {
        let ton = |f: f64| -> Vec<f64> {
            (0..9600).map(|i| (TAU * f * i as f64 / SR).sin()).collect()
        };
        let pegel = |x: &[f64]| spitze(&x[4800..]);
        let mut tief = ton(100.0);
        hochpass(&mut tief, 2000.0);
        assert!(pegel(&tief) < 0.01);
        let mut hoch = ton(8000.0);
        hochpass(&mut hoch, 2000.0);
        assert!(pegel(&hoch) > 0.95);
        let mut hoch = ton(8000.0);
        tiefpass(&mut hoch, 500.0);
        assert!(pegel(&hoch) < 0.01);
        let mut mitte = ton(1000.0);
        bandpass(&mut mitte, 1000.0, 2.0);
        assert!((pegel(&mitte) - 1.0).abs() < 0.03, "Bandpass in der Mitte {}", pegel(&mitte));
        let mut daneben = ton(8000.0);
        bandpass(&mut daneben, 1000.0, 2.0);
        assert!(pegel(&daneben) < 0.1);
    }
}
