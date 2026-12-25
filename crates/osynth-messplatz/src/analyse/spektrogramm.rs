//! 2D-Spektrogramm (STFT in 64 Bit) für visuelle Inspektion von Aliasing-Faltungen,
//! metallischem Nachhall-Ringing und Zipper-Noise bei Parameterfahrten.
use crate::analyse::fft_plan_vorwaerts;
use crate::{DB_BODEN, db};
use rustfft::num_complex::Complex;
use std::f64::consts::PI;

/// Frequenzachse des Spektrogramms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrequenzSkala {
    Linear,
    Log,
}

/// Einstellungen für die STFT-Berechnung und Darstellung.
#[derive(Clone, Debug, PartialEq)]
pub struct SpektrogrammOptionen {
    /// FFT-Fenstergröße (Zweierpotenz, Vorgabe 2048)
    pub fft_groesse: usize,
    /// Schrittweite zwischen Rahmen in Samples (Vorgabe `fft_groesse / 4`)
    pub sprung: usize,
    /// Untergrenze der Farbskala in dBFS (Vorgabe −120 dBFS)
    pub db_min: f64,
    /// Obergrenze der Farbskala in dBFS (Vorgabe 0 dBFS)
    pub db_max: f64,
    /// Frequenzachse: linear (ideal für Aliasing-Faltungen) oder logarithmisch (ideal für Hall/Ringing)
    pub skala: FrequenzSkala,
    /// Untere Frequenzgrenze in Hz (bei `Log` mindestens 20 Hz)
    pub f_min_hz: f64,
    /// Obere Frequenzgrenze in Hz (`None` = Nyquist `fs / 2`)
    pub f_max_hz: Option<f64>,
}

impl Default for SpektrogrammOptionen {
    fn default() -> Self {
        Self { fft_groesse: 2048, sprung: 512, db_min: -120.0, db_max: 0.0, skala: FrequenzSkala::Log, f_min_hz: 20.0, f_max_hz: None }
    }
}

impl SpektrogrammOptionen {
    /// Voreinstellung für lineare Frequenzachse (zeigt Aliasing-Faltungen als gerade Linien).
    pub fn linear() -> Self {
        Self { skala: FrequenzSkala::Linear, f_min_hz: 0.0, ..Self::default() }
    }

    /// Voreinstellung für logarithmische Frequenzachse (20 Hz bis Nyquist).
    pub fn logarithmisch() -> Self {
        Self { skala: FrequenzSkala::Log, f_min_hz: 20.0, ..Self::default() }
    }
}

/// Berechnetes 2D-Spektrogramm in dBFS (kalibriert: Vollaussteuerungs-Sinus = 0 dBFS).
#[derive(Clone, Debug, PartialEq)]
pub struct Spektrogramm {
    pub abtastrate: u32,
    pub fft_groesse: usize,
    pub sprung: usize,
    pub rahmen: usize,
    pub bins: usize,
    /// Mittenzeit jedes Zeitrahmens in Sekunden
    pub zeiten_s: Vec<f64>,
    /// Frequenz jedes Bins 0 ..= N/2 in Hz
    pub frequenzen_hz: Vec<f64>,
    /// Pegel in dBFS, zeilenweise `[rahmen * bins + bin]`
    pub pegel_db: Vec<f64>,
}

impl Spektrogramm {
    /// Pegel in dBFS an `(rahmen, bin)`.
    #[inline]
    pub fn pegel_bei(&self, rahmen: usize, bin: usize) -> f64 {
        self.pegel_db[rahmen * self.bins + bin]
    }

    /// Gesamtdauer des Signals, das vom Spektrogramm abgedeckt wird, in Sekunden.
    pub fn dauer_s(&self) -> f64 {
        if self.zeiten_s.is_empty() {
            0.0
        } else {
            let letzter = *self.zeiten_s.last().unwrap_or(&0.0);
            let halb = 0.5 * self.fft_groesse as f64 / self.abtastrate.max(1) as f64;
            (letzter + halb).max(letzter)
        }
    }
}

/// Berechnet ein deterministisches 64-Bit-Hann-STFT-Spektrogramm aus einem Mono-Signal.
///
/// Ein stationärer Sinus mit Amplitude 1,0 auf einer Bin-Frequenz ergibt exakt 0,0 dBFS.
pub fn berechnen(signal: &[f32], abtastrate: u32, opt: &SpektrogrammOptionen) -> Spektrogramm {
    let fs = abtastrate.max(1) as f64;
    let n = opt.fft_groesse.max(16).next_power_of_two();
    let sprung = opt.sprung.max(1).min(n);
    let bins = n / 2 + 1;
    let frequenzen_hz: Vec<f64> = (0..bins).map(|k| k as f64 * fs / n as f64).collect();

    if signal.is_empty() {
        return Spektrogramm { abtastrate, fft_groesse: n, sprung, rahmen: 0, bins, zeiten_s: Vec::new(), frequenzen_hz, pegel_db: Vec::new() };
    }

    // Periodisches Hann-Fenster (kohärente Verstärkung = 0,5)
    let fenster: Vec<f64> = (0..n).map(|i| 0.5 * (1.0 - (2.0 * PI * i as f64 / n as f64).cos())).collect();
    let fenster_summe: f64 = fenster.iter().sum();
    let skala_innen = 2.0 / fenster_summe;
    let skala_rand = 1.0 / fenster_summe;

    let rahmen = if signal.len() <= n { 1 } else { (signal.len() - n) / sprung + 1 };
    let mut zeiten_s = Vec::with_capacity(rahmen);
    let mut pegel_db = Vec::with_capacity(rahmen * bins);

    let fft = fft_plan_vorwaerts(n);
    let mut puffer = vec![Complex::new(0.0, 0.0); n];
    let mut scratch = vec![Complex::new(0.0, 0.0); fft.get_inplace_scratch_len()];

    for r in 0..rahmen {
        let start = r * sprung;
        zeiten_s.push((start as f64 + 0.5 * n as f64) / fs);
        for i in 0..n {
            let x = signal.get(start + i).copied().unwrap_or(0.0) as f64;
            puffer[i] = Complex::new(if x.is_finite() { x * fenster[i] } else { 0.0 }, 0.0);
        }
        fft.process_with_scratch(&mut puffer, &mut scratch);
        for (k, c) in puffer.iter().take(bins).enumerate() {
            let s = if k == 0 || k == n / 2 { skala_rand } else { skala_innen };
            let amp = c.norm_sqr().sqrt() * s;
            pegel_db.push(if amp > 0.0 { db(amp) } else { DB_BODEN });
        }
    }

    Spektrogramm { abtastrate, fft_groesse: n, sprung, rahmen, bins, zeiten_s, frequenzen_hz, pegel_db }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sinus_trifft_null_dbfs_auf_seinem_bin() {
        let fs = 48_000u32;
        let n = 1024usize;
        let bin = 64usize; // 3000 Hz exakt auf Bin 64
        let signal: Vec<f32> = (0..4096).map(|i| (2.0 * PI * bin as f64 * i as f64 / n as f64).sin() as f32).collect();
        let opt = SpektrogrammOptionen { fft_groesse: n, sprung: 256, ..SpektrogrammOptionen::linear() };
        let s = berechnen(&signal, fs, &opt);
        assert!(s.rahmen > 0);
        let p = s.pegel_bei(s.rahmen / 2, bin);
        assert!(p.abs() < 0.05, "Sinus bei Amplitude 1,0 soll 0 dBFS liefern, ist {p:.3} dBFS");
        let fern = s.pegel_bei(s.rahmen / 2, bin + 40);
        assert!(fern < -80.0, "Nebenbins müssen ruhig sein, ist {fern:.1} dBFS");
    }
}
