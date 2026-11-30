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
