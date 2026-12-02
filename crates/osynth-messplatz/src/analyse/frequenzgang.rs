//! Verfahren 1 und 2: Frequenzgang aus der Impulsantwort und aus einem Sweep.
use super::{Komplex, fft_reell, rechts_abweichung};
use crate::aufnahme::Aufnahme;
use crate::ergebnis::Frequenzgang;
use crate::{db, db_leistung, runden, wickeln};
use std::f64::consts::PI;

/// Unter diesem Betrag von H steht die Gruppenlaufzeit auf 0.
const H_BODEN: f64 = 1e-10;

/// Frequenzpunkte: f_i = 10 Hz · 2^(i/48), solange f_i < fs/2, auf den nächsten Punkt der FFT
/// gerundet. Behalten werden 1 ≤ k ≤ N/2 − 1, doppelte fallen weg.
fn raster(abtastrate: f64, n: usize) -> Vec<usize> {
    let mut punkte: Vec<usize> = Vec::new();
    let mut i = 0u32;
    loop {
        let f = 10.0 * 2f64.powf(i as f64 / 48.0);
        if f >= abtastrate / 2.0 {
            break;
        }
        let k = runden(f * n as f64 / abtastrate);
        if k >= 1.0 && k + 1.0 <= (n / 2) as f64 && punkte.last() != Some(&(k as usize)) {
            punkte.push(k as usize);
        }
        i += 1;
    }
    punkte
}

/// Winkel von h · e^(+j2πkL/N) in Grad, gewickelt. Der Drehwinkel entsteht aus (k·L) mod N,
/// damit er auch bei großer Latenz genau bleibt.
fn phase_ohne_latenz(h: Komplex, k: usize, latenz: usize, n: usize) -> f64 {
    let rest = (k as u64 * latenz as u64) % n as u64;
    let winkel = 2.0 * PI * rest as f64 / n as f64;
    let gedreht = h * Komplex::new(winkel.cos(), winkel.sin());
    wickeln(gedreht.im.atan2(gedreht.re).to_degrees())
}

/// Re(G / H), 0 wo |H| unter dem Boden liegt.
fn laufzeit(g: Komplex, h: Komplex) -> f64 {
    if h.norm() < H_BODEN { 0.0 } else { (g / h).re }
}

pub(super) fn impuls(aufnahme: &Aufnahme, vorlauf: usize, hoehe: f64, laenge: usize) -> Frequenzgang {
    let fall = &aufnahme.fall;
    let fs = fall.abtastrate as f64;
    let latenz = fall.latenz_gemeldet as usize;
    let h: Vec<f64> = aufnahme.antwort.l[vorlauf..vorlauf + laenge + latenz].iter().map(|v| *v as f64 / hoehe).collect();
    let n = h.len().next_power_of_two();
    let hh = fft_reell(h.iter().copied(), n);
    let gg = fft_reell(h.iter().enumerate().map(|(i, v)| i as f64 * v), n);

    let punkte = raster(fs, n);
    let mut ergebnis = leer("impuls", n, fall.latenz_gemeldet, rechts_abweichung(&aufnahme.antwort));
    for &k in &punkte {
        ergebnis.bin.push(k as u32);
        ergebnis.frequenz_hz.push(k as f64 * fs / n as f64);
        ergebnis.betrag_db.push(db(hh[k].norm()));
        ergebnis.phase_grad.push(phase_ohne_latenz(hh[k], k, latenz, n));
        ergebnis.gruppenlaufzeit_samples.push(laufzeit(gg[k], hh[k]));
    }

    let mut spitze = 0usize;
    for (i, v) in h.iter().enumerate() {
        if v.abs() > h[spitze].abs() {
            spitze = i;
        }
    }
    ergebnis.latenz_spitze = Some(spitze as u32);

    // W9a: Abkling-Prüfung und Impulsantwort-Ausschnitt beginnen ab der gemeldeten Latenz `L`
    // (dort liegt t = 0 des Impulses), nicht bei 0 (sonst liegt bei L >= 2048 die Spitze
    // außerhalb des Ausschnitts und bei L > 0,9·laenge landet sie im End-Zehntel).
    let energie = |werte: &[f64]| werte.iter().map(|v| v * v).sum::<f64>();
    let nach = &h[latenz.min(h.len())..];
    let fenster = &nach[..laenge.min(nach.len())];
    let gesamt = energie(fenster);
    let schluss = fenster.len() / 10;
    let ende = energie(&fenster[fenster.len() - schluss..]);
    ergebnis.abkling_db = Some(if gesamt > 0.0 { db_leistung(ende / gesamt) } else { crate::DB_BODEN });
    ergebnis.impulsantwort = nach.iter().take(2048).copied().collect();
    if fall.neutral {
        ergebnis.neutral = Some(neutral(&ergebnis));
    }
    ergebnis
}

/// Abweichung von „neutral“ im Hörbereich: größter |Betrag| und größte |Phase nach Abzug der
/// Latenz| (nur wo der Betrag ≥ −60 dB ist), jeweils der erste Punkt mit dem größten Wert.
pub fn neutral(f: &Frequenzgang) -> crate::ergebnis::Neutral {
    let mut n = crate::ergebnis::Neutral { betrag_max_db: 0.0, betrag_bei_hz: 0.0, phase_max_grad: 0.0, phase_bei_hz: 0.0 };
    for i in 0..f.frequenz_hz.len() {
        let hz = f.frequenz_hz[i];
        if !(20.0..=20_000.0).contains(&hz) {
            continue;
        }
        if f.betrag_db[i].abs() > n.betrag_max_db {
            n.betrag_max_db = f.betrag_db[i].abs();
            n.betrag_bei_hz = hz;
        }
        if f.betrag_db[i] >= -60.0 && f.phase_grad[i].abs() > n.phase_max_grad {
            n.phase_max_grad = f.phase_grad[i].abs();
            n.phase_bei_hz = hz;
        }
    }
    n
}

pub(super) fn sweep(aufnahme: &Aufnahme) -> Frequenzgang {
    let fall = &aufnahme.fall;
    let fs = fall.abtastrate as f64;
    let latenz = fall.latenz_gemeldet as usize;
    let x = &aufnahme.stimulus.l;
    let y = &aufnahme.antwort.l;
    let n = x.len().next_power_of_two();
    let xx = fft_reell(x.iter().map(|v| *v as f64), n);
    let yy = fft_reell(y.iter().map(|v| *v as f64), n);
    let xn = fft_reell(x.iter().enumerate().map(|(i, v)| i as f64 * *v as f64), n);
    let yn = fft_reell(y.iter().enumerate().map(|(i, v)| i as f64 * *v as f64), n);

    let groesste = xx.iter().fold(0.0f64, |a, v| a.max(v.norm()));
    let grenze = 1e-3 * groesste;
    let mut ergebnis = leer("sweep", n, fall.latenz_gemeldet, rechts_abweichung(&aufnahme.antwort));
    for k in raster(fs, n) {
        let betrag_x = xx[k].norm();
        if betrag_x < grenze || betrag_x == 0.0 {
            continue;
        }
        let h = yy[k] / xx[k];
        ergebnis.bin.push(k as u32);
        ergebnis.frequenz_hz.push(k as f64 * fs / n as f64);
        ergebnis.betrag_db.push(db(h.norm()));
        ergebnis.phase_grad.push(phase_ohne_latenz(h, k, latenz, n));
        let laufzeit_gesamt = if h.norm() < H_BODEN { 0.0 } else { (yn[k] / yy[k]).re - (xn[k] / xx[k]).re };
        ergebnis.gruppenlaufzeit_samples.push(laufzeit_gesamt);
    }
    if fall.neutral {
        ergebnis.neutral = Some(neutral(&ergebnis));
    }
    ergebnis
}

fn leer(verfahren: &str, n: usize, latenz: u32, rechts_abweichung_dbfs: f64) -> Frequenzgang {
    Frequenzgang {
        verfahren: verfahren.into(),
        fft_laenge: n,
        bin: Vec::new(),
        frequenz_hz: Vec::new(),
        betrag_db: Vec::new(),
        phase_grad: Vec::new(),
        gruppenlaufzeit_samples: Vec::new(),
        latenz_bezug: latenz,
        latenz_spitze: None,
        abkling_db: None,
        rechts_abweichung_dbfs,
        impulsantwort: Vec::new(),
        neutral: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raster_hat_48_punkte_je_oktave_ohne_doppelte() {
        let n = 1 << 19;
        let punkte = raster(48000.0, n);
        assert!(punkte.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(punkte[0], runden(10.0 * n as f64 / 48000.0) as usize);
        assert!(*punkte.last().unwrap() < n / 2);
        // 10 Hz bis 24 kHz sind gut 11,2 Oktaven
        assert_eq!(punkte.len(), 539);
        // kleine FFT: unten fallen doppelte Punkte weg, k = 0 gibt es nicht
        let klein = raster(48000.0, 1024);
        assert!(klein.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(klein[0], 1);
    }
}
