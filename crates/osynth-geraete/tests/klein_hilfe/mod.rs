//! Gemeinsame Helfer für die Tests der drei kleinen Geräte (OSY-108 Clipper, OSY-109
//! Transient-Shaper, OSY-110 Dreiband-Kompressor): Prüfling aufbauen, Testsignale, Pegel.
#![allow(dead_code)]
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::EigenGeraet;
use std::sync::Arc;

pub const SR: f64 = 48_000.0;

/// Ein Gerät wie im Audio-Graphen: Modell, geteilter Zustand, Instanz.
pub struct Pruefling {
    pub modell: EigenGeraet,
    pub geteilt: Arc<Geteilt>,
    pub inst: Instanz,
    pub block: usize,
}

impl Pruefling {
    pub fn neu(modell: EigenGeraet) -> Pruefling {
        Pruefling::bei(modell, SR)
    }

    pub fn bei(modell: EigenGeraet, abtastrate: f64) -> Pruefling {
        let geteilt = Geteilt::neu(&modell);
        let inst = Instanz::neu(geteilt.clone(), abtastrate, 1024);
        Pruefling { modell, geteilt, inst, block: 256 }
    }

    /// Parameter im Modell setzen und abgleichen (wie die Oberfläche).
    pub fn setzen(&mut self, id: u32, wert: f64) {
        assert!(self.modell.setzen(id, wert), "Parameter {id} gibt es nicht");
        self.geteilt.abgleichen(&self.modell);
    }

    pub fn latenz(&self) -> usize {
        self.inst.latenz()
    }

    /// Stereo rechnen; liefert die Ausgänge.
    pub fn lauf_stereo(&mut self, l: &[f32], r: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let (mut al, mut ar) = (l.to_vec(), r.to_vec());
        let mut pos = 0;
        while pos < al.len() {
            let ende = (pos + self.block).min(al.len());
            self.inst.prozess(&mut al[pos..ende], &mut ar[pos..ende], None);
            pos = ende;
        }
        (al, ar)
    }

    /// Mono (beide Kanäle gleich) rechnen; liefert den linken Ausgang.
    pub fn lauf(&mut self, x: &[f32]) -> Vec<f32> {
        self.lauf_stereo(x, x).0
    }
}

/// Sinus mit der Spitze `amp`, `n` Samples, bei 48 kHz.
pub fn sinus(f: f64, amp: f64, n: usize) -> Vec<f32> {
    (0..n).map(|i| (amp * (std::f64::consts::TAU * f * i as f64 / SR).sin()) as f32).collect()
}

pub fn db(x: f64) -> f64 {
    20.0 * x.max(1.0e-12).log10()
}

pub fn spitze(x: &[f32]) -> f64 {
    x.iter().fold(0.0f64, |a, v| a.max(v.abs() as f64))
}

/// Amplitude (Spitze) des Anteils bei `f` Hz in `x` (Projektion auf Sinus und Kosinus). `x`
/// sollte eine ganze Zahl von Perioden lang sein.
pub fn amplitude(x: &[f32], f: f64) -> f64 {
    let w = std::f64::consts::TAU * f / SR;
    let (mut s, mut c) = (0.0f64, 0.0f64);
    for (i, v) in x.iter().enumerate() {
        let p = w * i as f64;
        s += *v as f64 * p.sin();
        c += *v as f64 * p.cos();
    }
    2.0 * (s * s + c * c).sqrt() / x.len() as f64
}

/// Leistung von `x` (Mittel der Quadrate).
pub fn leistung(x: &[f32]) -> f64 {
    x.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / x.len().max(1) as f64
}

/// Anteil von `x`, der weder die Grundwelle `f` noch eine ihrer echten Harmonischen unter der
/// halben Abtastrate ist, in dB bezogen auf die Grundwelle: Aliasing (und Rauschen). `x` muss
/// eine ganze Zahl von Perioden lang sein.
pub fn aliasing_dbc(x: &[f32], f: f64) -> f64 {
    let gesamt = leistung(x);
    let mut harmonisch = 0.0;
    let mut k = 1.0;
    while k * f < SR / 2.0 {
        let a = amplitude(x, k * f);
        harmonisch += 0.5 * a * a;
        k += 1.0;
    }
    let grund = amplitude(x, f);
    10.0 * ((gesamt - harmonisch).max(1.0e-30) / (0.5 * grund * grund)).log10()
}

/// Gesamter Klirr (Harmonische 2 bis unter die halbe Abtastrate) in dB bezogen auf die Grundwelle.
pub fn thd_db(x: &[f32], f: f64) -> f64 {
    let grund = amplitude(x, f);
    let mut summe = 0.0;
    let mut k = 2.0;
    while k * f < SR / 2.0 {
        let a = amplitude(x, k * f);
        summe += a * a;
        k += 1.0;
    }
    10.0 * (summe.max(1.0e-30) / (grund * grund)).log10()
}
