//! Vorschlag für den Stretch-Modus beim Import (Steven entscheidet, wie bei Logics Flex-Modi).
//!
//! Bewusst einfach, drei Merkmale aus einer Kurzzeit-FFT (2048 Punkte, Hop 512, Hann,
//! höchstens die ersten 30 s, Kanäle gemittelt):
//!
//! * **Spektrale Flachheit** (geometrisches / arithmetisches Mittel des Leistungsspektrums,
//!   50 Hz bis 16 kHz, Median über alle hörbaren Fenster). Rauschartiges (Becken, Snare,
//!   Hi-Hats) liegt hoch, Töne mit klaren Obertönen tief.
//! * **Transientendichte**: Einsätze pro Sekunde aus dem relativen spektralen Fluss
//!   (positiver Anstieg der Beträge geteilt durch ihre Summe; Schwelle 0,3 bzw. das 1,5-Fache
//!   des Medians über ±10 Fenster; mindestens 50 ms Abstand).
//! * **Pegeltiefe**: Abstand in dB zwischen lauten (90. Perzentil) und leisen Fenstern
//!   (20. Perzentil) der Energie. Schläge klingen zwischen den Einsätzen tief ab, gehaltene
//!   Klänge nicht.
//!
//! Regel ([`Merkmale::rhythmisch`]): perkussiv, wenn das Material rauschartig ist
//! (Flachheit ≥ 0,03) und Einsätze hat (≥ 1/s), oder wenn es dicht einsetzt (≥ 1,5/s) und
//! dazwischen tief abklingt (≥ 15 dB, z. B. Kick-Loops ohne Becken). Kalibriert an den Loops
//! aus `material/` und synthetischen Signalen (`tests/analyse.rs`): Drum-Loop 0,056 / 6,3/s /
//! 21 dB, Keys-Loop 0,000 / 1,8/s / 5 dB.

use rustfft::FftPlanner;
use rustfft::num_complex::Complex;

use crate::{Stereo, StretchModus};

const N: usize = 2048;
const HOP: usize = 512;
const MAX_SEKUNDEN: f64 = 30.0;
/// relativer Fluss, ab dem ein Fenster als Einsatz zählt
const EINSATZ_SCHWELLE: f64 = 0.3;

/// Gemessene Merkmale eines Samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Merkmale {
    /// 0 … 1, Median über die hörbaren Fenster
    pub flachheit: f64,
    /// Einsätze pro Sekunde
    pub einsaetze_pro_s: f64,
    /// dB zwischen lauten und leisen Fenstern
    pub pegeltiefe_db: f64,
    /// analysierte Dauer in Sekunden
    pub dauer_s: f64,
}

impl Merkmale {
    pub fn rhythmisch(&self) -> bool {
        let rauschartig = self.flachheit >= 0.03 && self.einsaetze_pro_s >= 1.0;
        let schlaege = self.einsaetze_pro_s >= 1.5 && self.pegeltiefe_db >= 15.0;
        rauschartig || schlaege
    }
}

/// Merkmale messen. Sehr kurze oder stille Samples ergeben Nullwerte.
pub fn merkmale(eingang: &Stereo, abtastrate: u32) -> Merkmale {
    let rate = abtastrate.max(1) as f64;
    let n = eingang[0].len().max(eingang[1].len()).min((MAX_SEKUNDEN * rate) as usize);
    let wert = |k: &Vec<f32>, i: usize| -> f64 {
        let s = k.get(i).copied().unwrap_or(0.0) as f64;
        if s.is_finite() { s } else { 0.0 }
    };
    let mono: Vec<f64> = (0..n).map(|i| 0.5 * (wert(&eingang[0], i) + wert(&eingang[1], i))).collect();
    let dauer_s = n as f64 / rate;
    let leer = Merkmale { flachheit: 0.0, einsaetze_pro_s: 0.0, pegeltiefe_db: 0.0, dauer_s };
    if n < N {
        return leer;
    }

    let fenster: Vec<f64> = (0..N)
        .map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / N as f64).cos())
        .collect();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(N);
    let k_min = ((50.0 * N as f64 / rate).ceil() as usize).max(1);
    let k_max = ((16_000.0 * N as f64 / rate).floor() as usize).min(N / 2);
    if k_max <= k_min + 8 {
        return leer;
    }

    let mut energien = Vec::new();
    let mut flachheiten = Vec::new();
    let mut fluss = Vec::new();
    let mut vorher: Option<Vec<f64>> = None;
    let mut puffer = vec![Complex::new(0.0, 0.0); N];
    let mut start = 0;
    while start + N <= n {
        for (i, c) in puffer.iter_mut().enumerate() {
            *c = Complex::new(mono[start + i] * fenster[i], 0.0);
        }
        fft.process(&mut puffer);
        let leistung: Vec<f64> = puffer[k_min..k_max].iter().map(|c| c.norm_sqr()).collect();
        let summe: f64 = leistung.iter().sum();
        let mittel = summe / leistung.len() as f64;
        let log_mittel = leistung.iter().map(|p| (p + 1e-20).ln()).sum::<f64>() / leistung.len() as f64;
        energien.push(summe);
        flachheiten.push(if mittel > 0.0 { log_mittel.exp() / mittel } else { 0.0 });
        let betrag: Vec<f64> = leistung.iter().map(|p| p.sqrt()).collect();
        // relativer Fluss: Anstieg der Beträge im Verhältnis zur Summe der Beträge, also
        // unabhängig vom Pegel. 1 = alles neu, 0 = nichts kam dazu.
        let gesamt: f64 = betrag.iter().sum();
        fluss.push(match &vorher {
            Some(v) if gesamt > 0.0 => betrag.iter().zip(v).map(|(a, b)| (a - b).max(0.0)).sum::<f64>() / gesamt,
            _ => 0.0,
        });
        vorher = Some(betrag);
        start += HOP;
    }

    let max_e = energien.iter().cloned().fold(0.0, f64::max);
    if max_e <= 1e-12 {
        return leer;
    }
    // hörbar = höchstens 50 dB unter dem lautesten Fenster
    let hoerbar: Vec<usize> = (0..energien.len()).filter(|&i| energien[i] > max_e * 1e-5).collect();
    let mut fl: Vec<f64> = hoerbar.iter().map(|&i| flachheiten[i]).collect();
    let flachheit = median(&mut fl);

    let mut db: Vec<f64> = energien.iter().map(|e| 10.0 * (e.max(max_e * 1e-8)).log10()).collect();
    db.sort_by(f64::total_cmp);
    let perz = |p: f64| db[((db.len() - 1) as f64 * p).round() as usize];
    let pegeltiefe_db = perz(0.9) - perz(0.2);

    // Einsätze: relativer Fluss über fester und adaptiver Schwelle, lokales Maximum,
    // hörbares Fenster, ≥ 50 ms Abstand
    let mut einsaetze = 0usize;
    let mut letzter: Option<usize> = None;
    let abstand = ((0.05 * rate) / HOP as f64).ceil() as usize;
    for i in 1..fluss.len().saturating_sub(1) {
        let von = i.saturating_sub(10);
        let bis = (i + 10).min(fluss.len() - 1);
        let mut umgebung: Vec<f64> = fluss[von..=bis].to_vec();
        let schwelle = (1.5 * median(&mut umgebung)).max(EINSATZ_SCHWELLE);
        let spitze = fluss[i] > schwelle
            && fluss[i] >= fluss[i - 1]
            && fluss[i] >= fluss[i + 1]
            && energien[i] > max_e * 1e-4;
        if spitze && letzter.is_none_or(|l| i - l >= abstand) {
            einsaetze += 1;
            letzter = Some(i);
        }
    }
    Merkmale { flachheit, einsaetze_pro_s: einsaetze as f64 / dauer_s, pegeltiefe_db, dauer_s }
}

/// Vorschlag „Rhythmisch“ für perkussives Material, sonst „Tonal“.
pub fn modus_vorschlag(eingang: &Stereo, abtastrate: u32) -> StretchModus {
    if merkmale(eingang, abtastrate).rhythmisch() {
        StretchModus::Rhythmisch
    } else {
        StretchModus::Tonal
    }
}

fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}
