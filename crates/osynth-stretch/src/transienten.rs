//! Transienten für Flex Time (OSY-55): wo ein Schlag oder Ton einsetzt.
//!
//! Verfahren wie der Beats-Modus aus dem Durchstich (`stretch-lab/src/beats.rs`, dort am
//! Drum-Loop geprüft):
//! 1. Spektraler Fluss (FFT 1024, Hop 128, Hann, logarithmische Beträge), auf das Maximum
//!    normiert. Spitze = lokales Maximum über ±10 Fenster, über 1,4 × dem Mittel dort plus
//!    [`EMPFINDLICHKEIT`], mindestens 50 ms Abstand.
//! 2. Sample-genau verfeinern auf der logarithmischen Energie der ersten Differenz (Hochpass,
//!    0,25 ms geglättet; der Ausklang eines Kicks zählt so kaum): Anfang des steilsten
//!    Anstiegs über 1 ms im Bereich −15 … +10 ms um die Spitze, höchstens 2 ms weiter zurück,
//!    solange die Energie davor noch fällt, davor 0,5 ms Luft. Ein Marker dort schneidet also
//!    nicht in den Schlag.
//!
//! Läuft im Hintergrund (Oberfläche: beim ersten Anzeigen eines Clips mit Flex), nie im
//! Audio-Thread.
use rustfft::FftPlanner;
use rustfft::num_complex::Complex32;

use crate::Stereo;

/// Schwelle über dem örtlichen Mittel (0 … 1 des größten Flusses). 0,05 findet im Drum-Loop
/// alle Schläge samt Ghost-Notes, aber keine Ausklänge.
pub const EMPFINDLICHKEIT: f32 = 0.05;

/// Eine erkannte Transiente.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transiente {
    /// Frame im Original (Abtastrate des Samples), kurz vor dem Einsatz
    pub frame: usize,
    /// Stärke 0 … 1 (normierter spektraler Fluss)
    pub staerke: f32,
}

/// Transienten eines Samples, aufsteigend. Kanäle werden gemittelt; NaN/Inf zählen als Stille.
pub fn transienten(eingang: &Stereo, abtastrate: u32) -> Vec<Transiente> {
    let n = eingang[0].len().max(eingang[1].len());
    let wert = |k: &Vec<f32>, i: usize| -> f32 {
        let s = k.get(i).copied().unwrap_or(0.0);
        if s.is_finite() { s } else { 0.0 }
    };
    let mono: Vec<f32> = (0..n).map(|i| 0.5 * (wert(&eingang[0], i) + wert(&eingang[1], i))).collect();
    transienten_mono(&mono, abtastrate.max(1), EMPFINDLICHKEIT)
}

pub(crate) fn transienten_mono(x: &[f32], sr: u32, empfindlichkeit: f32) -> Vec<Transiente> {
    let n = 1024;
    let hop = 128;
    if x.len() < n {
        return vec![];
    }
    let fenster: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos()).collect();
    let fft = FftPlanner::<f32>::new().plan_fft_forward(n);
    let frames = (x.len() - n) / hop + 1;
    let mut vorher = vec![0.0f32; n / 2];
    let mut fluss = Vec::with_capacity(frames);
    let mut puf = vec![Complex32::new(0.0, 0.0); n];
    for f in 0..frames {
        for i in 0..n {
            puf[i] = Complex32::new(x[f * hop + i] * fenster[i], 0.0);
        }
        fft.process(&mut puf);
        let mut summe = 0.0;
        for k in 1..n / 2 {
            let m = (1.0 + 100.0 * puf[k].norm()).ln();
            summe += (m - vorher[k]).max(0.0);
            vorher[k] = m;
        }
        fluss.push(summe);
    }
    fluss[0] = 0.0;
    let max = fluss.iter().cloned().fold(0.0f32, f32::max);
    if max <= 1e-6 {
        return vec![];
    }
    let fluss: Vec<f32> = fluss.iter().map(|v| v / max).collect();
    let abstand = (0.05 * sr as f32 / hop as f32) as usize;
    let mut spitzen: Vec<usize> = Vec::new();
    for i in 1..fluss.len().saturating_sub(1) {
        let lo = i.saturating_sub(10);
        let hi = (i + 10).min(fluss.len() - 1);
        let mittel: f32 = fluss[lo..=hi].iter().sum::<f32>() / (hi - lo + 1) as f32;
        let ist_max = fluss[lo..=hi].iter().all(|&v| v <= fluss[i]);
        if ist_max && fluss[i] > mittel * 1.4 + empfindlichkeit && spitzen.last().is_none_or(|&l| i - l >= abstand) {
            spitzen.push(i);
        }
    }
    let le = log_huellkurve(x, sr);
    let ms = |v: f32| (v * sr as f32 / 1000.0) as isize;
    let mut aus: Vec<Transiente> = Vec::new();
    for p in spitzen {
        let c = (p * hop + n / 2) as isize;
        let a = (c - ms(15.0)).max(0) as usize;
        let b = ((c + ms(10.0)).max(0) as usize).min(x.len());
        if let Some(ein) = einsatz(&le, a, b, sr) {
            let ein = ein.saturating_sub(ms(0.5) as usize);
            if aus.last().is_none_or(|l| ein > l.frame + ms(20.0) as usize) {
                aus.push(Transiente { frame: ein, staerke: fluss[p] });
            }
        }
    }
    aus
}

/// Für Messungen in Tests: Einsatz (wie bei der Erkennung, ohne die 0,5 ms Luft) im Bereich
/// −`fenster_s` … +`fenster_s` um den Frame `um` eines Mono-Signals.
#[doc(hidden)]
pub fn einsatz_bei(x: &[f32], sr: u32, um: usize, fenster_s: f64) -> Option<usize> {
    let w = (fenster_s * sr as f64) as usize;
    let von = um.saturating_sub(w + sr as usize / 100);
    let bis = (um + w + sr as usize / 100).min(x.len());
    let le = log_huellkurve(&x[von..bis], sr);
    einsatz(&le, um.saturating_sub(w) - von, (um + w).min(bis) - von, sr).map(|i| i + von)
}

/// Logarithmische Energie der ersten Differenz (Hochpass mit 6 dB je Oktave), 0,25 ms
/// geglättet. Die Differenz hebt den Anschlag hervor; der Ausklang tiefer Töne (Kick) zählt
/// kaum noch und schwankt nicht mehr im Takt seiner Schwingung.
fn log_huellkurve(x: &[f32], sr: u32) -> Vec<f32> {
    let d: Vec<f32> = std::iter::once(0.0).chain(x.windows(2).map(|w| w[1] - w[0])).collect();
    huellkurve(&d, ((sr as f32 * 0.00025) as usize).max(2)).iter().map(|v| (v + 1e-14).log10()).collect()
}

/// Einsatz in `le` (logarithmische Energie) zwischen `a` und `b`: Anfang des steilsten
/// Anstiegs über 1 ms, von dort höchstens 2 ms weiter zurück, solange die Energie davor noch
/// fällt. `None`, wenn der Bereich zu kurz ist oder nichts ansteigt.
pub(crate) fn einsatz(le: &[f32], a: usize, b: usize, sr: u32) -> Option<usize> {
    let anstieg = ((sr as f32 * 0.001) as usize).max(1);
    let b = b.min(le.len().saturating_sub(anstieg + 1));
    if a >= b {
        return None;
    }
    let (mut imax, mut rmax) = (a, f32::MIN);
    for i in a..b {
        let r = le[i + anstieg] - le[i];
        if r > rmax {
            rmax = r;
            imax = i;
        }
    }
    if rmax < 0.5 {
        return None; // weniger als 5 dB in 1 ms: kein Einsatz
    }
    let mut ein = imax;
    let grenze = imax.saturating_sub((sr as f32 * 0.002) as usize);
    while ein > grenze && le[ein - 1] < le[ein] - 0.001 {
        ein -= 1;
    }
    Some(ein)
}

/// Gleitender Mittelwert der Energie über `w` Samples, zentriert.
fn huellkurve(x: &[f32], w: usize) -> Vec<f32> {
    let mut aus = vec![0.0f32; x.len()];
    let mut summe = 0.0f64;
    let halb = w / 2;
    for i in 0..x.len() + halb {
        if i < x.len() {
            summe += (x[i] as f64).powi(2);
        }
        if i >= w && i - w < x.len() {
            summe -= (x[i - w] as f64).powi(2);
        }
        if i >= halb {
            aus[i - halb] = (summe.max(0.0) / w as f64) as f32;
        }
    }
    aus
}
