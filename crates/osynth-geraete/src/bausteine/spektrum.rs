//! Spektrum für den Analyzer, auf der Seite der Oberfläche (nicht im Audio-Thread): holt die
//! neuesten Samples aus einem [`Abgriff`], rechnet eine gefensterte FFT und glättet über die Zeit.
//!
//! Darstellung wie bei gängigen Analyzern (z. B. FabFilter Pro-Q): Pegel in dBFS je Frequenz,
//! mit Anzeigeneigung von [`NEIGUNG_DB_OKT`] (4,5 dB/Okt um 1 kHz; rosa Rauschen fällt mit
//! 3,0 dB/Okt, steigt also leicht an), schneller Anstieg, langsamer Abfall.
use super::abgriff::Abgriff;
use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;

/// Neigung der Anzeige in dB je Oktave um 1 kHz
pub const NEIGUNG_DB_OKT: f32 = 4.5;
/// Abfall der Anzeige in dB je Sekunde
pub const ABFALL_DB_S: f32 = 24.0;
/// unterer Rand der Anzeige
pub const BODEN_DB: f32 = -120.0;

pub struct Spektrum {
    fft: Arc<dyn Fft<f32>>,
    fenster: Vec<f32>,
    /// Korrektur der Fensterverluste (kohärenter Gain), damit ein Sinus mit Spitze 1 bei 0 dB liegt
    norm: f32,
    zeit: Vec<f32>,
    arbeit: Vec<Complex32>,
    /// geglätteter Pegel je Bin in dB (ohne Neigung)
    db: Vec<f32>,
    stand: u64,
    abtastrate: f32,
}

impl Spektrum {
    /// `groesse`: FFT-Länge (Zweierpotenz, 2048 … 16384). 8192 ist ein guter Standard.
    pub fn neu(groesse: usize) -> Spektrum {
        let n = groesse.next_power_of_two().clamp(256, super::abgriff::ABGRIFF_LAENGE / 2);
        let fenster: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos()).collect();
        let norm = 2.0 / fenster.iter().sum::<f32>();
        Spektrum {
            fft: FftPlanner::new().plan_fft_forward(n),
            fenster,
            norm,
            zeit: vec![0.0; n],
            arbeit: vec![Complex32::default(); n],
            db: vec![BODEN_DB; n / 2 + 1],
            stand: 0,
            abtastrate: 48_000.0,
        }
    }

    /// Neuen Stand holen. `dt`: Zeit seit dem letzten Aufruf in Sekunden (für den Abfall).
    /// Liefert `true`, wenn seit dem letzten Aufruf neue Samples kamen.
    pub fn aktualisieren(&mut self, abgriff: &Abgriff, abtastrate: f32, dt: f32) -> bool {
        self.abtastrate = abtastrate.max(1.0);
        let stand = abgriff.stand();
        let neu = stand != self.stand;
        self.stand = stand;
        let abfall = ABFALL_DB_S * dt.clamp(0.0, 1.0);
        if !neu {
            for d in self.db.iter_mut() {
                *d = (*d - abfall).max(BODEN_DB);
            }
            return false;
        }
        abgriff.lesen(&mut self.zeit);
        for ((a, z), f) in self.arbeit.iter_mut().zip(&self.zeit).zip(&self.fenster) {
            *a = Complex32::new(z * f, 0.0);
        }
        self.fft.process(&mut self.arbeit);
        for (d, a) in self.db.iter_mut().zip(&self.arbeit) {
            let jetzt = (20.0 * (a.norm() * self.norm).max(1e-9).log10()).max(BODEN_DB);
            *d = jetzt.max(*d - abfall);
        }
        true
    }

    /// Pegel in dB bei der Frequenz `f` (zwischen den Bins interpoliert, mit Neigung).
    pub fn db(&self, f: f32) -> f32 {
        let n = (self.db.len() - 1) * 2;
        let x = (f.max(0.0) * n as f32 / self.abtastrate).min((self.db.len() - 1) as f32);
        let i = (x.floor() as usize).min(self.db.len() - 2);
        let t = x - i as f32;
        let roh = self.db[i] + (self.db[i + 1] - self.db[i]) * t;
        roh + NEIGUNG_DB_OKT * (f.max(1.0) / 1000.0).log2()
    }

    /// Größter Pegel in dB im Bereich `von..bis` Hz (für schmale Bildspalten in den Höhen, wo
    /// viele Bins auf einen Bildpunkt fallen), mit Neigung zur Mitte des Bereichs.
    pub fn db_bereich(&self, von: f32, bis: f32) -> f32 {
        let n = (self.db.len() - 1) * 2;
        let a = (von.max(0.0) * n as f32 / self.abtastrate).floor() as usize;
        let b = (bis.max(0.0) * n as f32 / self.abtastrate).ceil() as usize;
        if b <= a + 1 {
            return self.db((von + bis) * 0.5);
        }
        let b = b.min(self.db.len() - 1);
        let a = a.min(b);
        let roh = self.db[a..=b].iter().copied().fold(BODEN_DB, f32::max);
        roh + NEIGUNG_DB_OKT * (((von + bis) * 0.5).max(1.0) / 1000.0).log2()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sinus_liegt_bei_seinem_pegel() {
        let a = Abgriff::neu();
        let sr = 48_000.0f32;
        // genau auf einem Bin (171 · 48000 / 8192), damit das Fenster nichts abzieht
        let f = 171.0 * sr / 8192.0;
        let s: Vec<f32> = (0..20_000).map(|i| 0.5 * (std::f64::consts::TAU * f as f64 * i as f64 / sr as f64).sin() as f32).collect();
        a.schreiben(&s, &s);
        let mut sp = Spektrum::neu(8192);
        assert!(sp.aktualisieren(&a, sr, 0.0));
        // bei 1 kHz ist die Neigung 0: Pegel −6 dB
        assert!((sp.db(f) + 6.02).abs() < 0.1, "{}", sp.db(f));
        assert!(sp.db(5000.0) < -80.0);
        // ohne neue Samples fällt die Anzeige ab
        assert!(!sp.aktualisieren(&a, sr, 0.5));
        assert!((sp.db(f) + 6.02 + 12.0).abs() < 0.1);
    }
}
