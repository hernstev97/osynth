//! Objektive Messungen gegen die ideale Referenz (neu eingespielter Loop) und Spektrogramme.

use crate::beats::{detect_onsets, envelope};
use crate::dsp::{Stereo, db};
use rustfft::{FftPlanner, num_complex::Complex32};
use std::path::Path;

/// Onset-Stärke in 1-ms-Rahmen (positive Ableitung der log. Energie), für die Ausrichtung.
fn onset_strength(x: &[f32], sr: u32) -> Vec<f32> {
    let hop = sr as usize / 1000;
    let e = envelope(x, 2 * hop);
    let frames: Vec<f32> = e.chunks(hop).map(|c| (c.iter().sum::<f32>() / c.len() as f32 + 1e-10).log10()).collect();
    let mut d = vec![0.0; frames.len()];
    for i in 1..frames.len() {
        d[i] = (frames[i] - frames[i - 1]).max(0.0);
    }
    d
}

/// Zeitversatz (in Samples) von `cand` gegenüber `ideal`, per zirkulärer Kreuzkorrelation der
/// Onset-Stärke (Auflösung 1 ms, danach per Sample-Kreuzkorrelation der Hüllkurve verfeinert).
/// Positiver Wert: `cand` ist verspätet.
pub fn measure_lag(ideal: &Stereo, cand: &Stereo, max_ms: usize) -> isize {
    let sr = ideal.sr;
    let a = onset_strength(&ideal.mono(), sr);
    let b = onset_strength(&cand.mono(), sr);
    let n = a.len().min(b.len());
    let mut best = (0isize, f32::MIN);
    for lag in -(max_ms as isize)..=(max_ms as isize) {
        let mut s = 0.0;
        for i in 0..n {
            let j = (i as isize + lag).rem_euclid(n as isize) as usize;
            s += a[i] * b[j];
        }
        if s > best.1 {
            best = (lag, s);
        }
    }
    // Verfeinern auf Sample-Ebene (±1,5 ms) mit der 0,5-ms-Energiehüllkurve
    let hop = (sr / 1000) as isize;
    let ea = envelope(&ideal.mono(), 24);
    let eb = envelope(&cand.mono(), 24);
    let len = ea.len().min(eb.len()) as isize;
    let mut fine = (best.0 * hop, f64::MIN);
    for d in -(hop * 3 / 2)..=(hop * 3 / 2) {
        let lag = best.0 * hop + d;
        let mut s = 0.0f64;
        for i in (0..len).step_by(2) {
            let j = (i + lag).rem_euclid(len);
            s += (ea[i as usize] as f64).sqrt() * (eb[j as usize] as f64).sqrt();
        }
        if s > fine.1 {
            fine = (lag, s);
        }
    }
    fine.0
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Metrics {
    /// Median der Differenz der „zeitlichen Breite“ der Schläge gegenüber dem Ideal, in ms.
    /// Breite = Standardabweichung der Zeit, gewichtet mit der Hochton-Energie, im Fenster −15…+40 ms.
    /// Größer = Schlag ist zeitlich verschmiert.
    pub spread_ms: f64,
    /// Median der Pegeldifferenz der Schläge (Spitze 0–15 ms nach Transiente) zum Ideal, in dB. Negativ = flacher.
    pub hit_peak_db: f64,
    /// Median der Energiedifferenz kurz VOR den Schlägen (−20…−2 ms) zum Ideal, in dB. Positiv = Vorecho/Verschmierung.
    pub pre_echo_db: f64,
    /// Mittlere spektrale Abweichung (log. Spektraldistanz, 48 Bänder) zum Ideal in dB. Kleiner = näher.
    pub spectral_db: f64,
    /// Scheitelfaktor (Spitze/RMS) minus Scheitelfaktor des Ideals, in dB.
    pub crest_db: f64,
    pub onsets: usize,
}

fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { 0.5 * (v[n / 2 - 1] + v[n / 2]) }
}

/// Zeitliche Breite (ms) eines Schlags: gewichtete Standardabweichung der Zeit mit der
/// Energie des Hochpass-Signals (erste Differenz) als Gewicht, Fenster −15…+40 ms.
fn spread_ms(hp: &[f32], t: usize, sr: u32) -> f64 {
    let ms = sr as usize / 1000;
    let a = t - 15 * ms;
    let b = (t + 40 * ms).min(hp.len());
    let (mut w, mut m1, mut m2) = (0.0f64, 0.0f64, 0.0f64);
    for (i, v) in hp[a..b].iter().enumerate() {
        let e = (*v as f64).powi(2);
        let ti = i as f64;
        w += e;
        m1 += e * ti;
        m2 += e * ti * ti;
    }
    if w <= 0.0 {
        return 0.0;
    }
    let mean = m1 / w;
    (m2 / w - mean * mean).max(0.0).sqrt() * 1000.0 / sr as f64
}

fn band_energies(x: &[f32], sr: u32) -> Vec<Vec<f64>> {
    let n = 2048;
    let hop = 512;
    let bands = 48;
    let win: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos()).collect();
    let fft = FftPlanner::<f32>::new().plan_fft_forward(n);
    // logarithmisch verteilte Bänder 40 Hz – 18 kHz
    let edges: Vec<usize> = (0..=bands)
        .map(|b| {
            let f = 40.0 * (18000.0f64 / 40.0).powf(b as f64 / bands as f64);
            ((f / sr as f64 * n as f64).round() as usize).clamp(1, n / 2)
        })
        .collect();
    let mut out = Vec::new();
    let mut buf = vec![Complex32::new(0.0, 0.0); n];
    let mut pos = 0;
    while pos + n <= x.len() {
        for i in 0..n {
            buf[i] = Complex32::new(x[pos + i] * win[i], 0.0);
        }
        fft.process(&mut buf);
        let mut e = Vec::with_capacity(bands);
        for b in 0..bands {
            let (lo, hi) = (edges[b], edges[b + 1].max(edges[b] + 1));
            let s: f64 = buf[lo..hi].iter().map(|c| c.norm_sqr() as f64).sum::<f64>() / (hi - lo) as f64;
            e.push(s);
        }
        out.push(e);
        pos += hop;
    }
    out
}

pub fn compare(ideal: &Stereo, cand: &Stereo) -> Metrics {
    let sr = ideal.sr;
    let ms = sr as usize / 1000;
    let mi = ideal.mono();
    let mc = cand.mono();
    let n = mi.len().min(mc.len());
    let onsets: Vec<usize> = detect_onsets(&mi, sr, 0.06)
        .into_iter()
        .filter(|&t| t > 25 * ms && t + 25 * ms < n)
        .collect();
    let hpi: Vec<f32> = mi.windows(2).map(|w| w[1] - w[0]).collect();
    let hpc: Vec<f32> = mc.windows(2).map(|w| w[1] - w[0]).collect();
    let mut spread = Vec::new();
    let mut peak = Vec::new();
    let mut pre = Vec::new();
    // „Schlag“ = 1 ms nach der verfeinerten Onset-Position (die liegt 1 ms vor dem Anstieg)
    for &t0 in &onsets {
        let t = t0 + ms;
        spread.push(spread_ms(&hpc, t, sr) - spread_ms(&hpi, t, sr));
        let pk = |x: &[f32]| x[t - 2 * ms..t + 15 * ms].iter().fold(0.0f32, |m, v| m.max(v.abs())) as f64;
        peak.push(db(pk(&mc)) - db(pk(&mi)));
        let en = |x: &[f32]| x[t - 20 * ms..t - 2 * ms].iter().map(|v| (*v as f64).powi(2)).sum::<f64>() + 1e-12;
        pre.push(10.0 * (en(&mc) / en(&mi)).log10());
    }
    let bi = band_energies(&mi[..n], sr);
    let bc = band_energies(&mc[..n], sr);
    // Untergrenze 60 dB unter dem lautesten Band des Ideals, damit leise Pausen nicht dominieren
    let floor = bi.iter().flatten().cloned().fold(0.0f64, f64::max) * 1e-6;
    let mut lsd = 0.0;
    let mut cnt = 0;
    for (fi, fc) in bi.iter().zip(&bc) {
        let mut s = 0.0;
        for (a, b) in fi.iter().zip(fc) {
            let d = 10.0 * ((b.max(floor)) / (a.max(floor))).log10();
            s += d * d;
        }
        lsd += (s / fi.len() as f64).sqrt();
        cnt += 1;
    }
    let crest = |x: &[f32]| {
        let pk = x.iter().fold(0.0f32, |m, v| m.max(v.abs())) as f64;
        let rms = (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
        db(pk / rms)
    };
    Metrics {
        spread_ms: median(spread),
        hit_peak_db: median(peak),
        pre_echo_db: median(pre),
        spectral_db: lsd / cnt.max(1) as f64,
        crest_db: crest(&mc[..n]) - crest(&mi[..n]),
        onsets: onsets.len(),
    }
}

/// Farbskala (dunkel → violett → orange → hellgelb), x in [0, 1].
fn colormap(x: f32) -> [u8; 3] {
    const C: [[f32; 3]; 6] = [
        [0.0, 0.0, 0.016],
        [0.23, 0.06, 0.44],
        [0.55, 0.16, 0.51],
        [0.87, 0.32, 0.36],
        [0.99, 0.65, 0.36],
        [0.99, 0.99, 0.75],
    ];
    let x = x.clamp(0.0, 1.0) * 5.0;
    let i = (x.floor() as usize).min(4);
    let f = x - i as f32;
    let mut o = [0u8; 3];
    for k in 0..3 {
        o[k] = ((C[i][k] * (1.0 - f) + C[i + 1][k] * f) * 255.0) as u8;
    }
    o
}

/// Spektrogramm als PNG: log. Frequenzachse 80 Hz–20 kHz, 70 dB Dynamik, `ref_db` = 0-dB-Bezug.
pub fn spectrogram_png(a: &Stereo, path: &Path, start_s: f64, dur_s: f64, width: usize, height: usize, ref_db: f64) {
    let sr = a.sr as f64;
    let x = a.mono();
    let n = 1024;
    let fft = FftPlanner::<f32>::new().plan_fft_forward(n);
    let win: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos()).collect();
    let s0 = start_s * sr;
    let span = dur_s * sr;
    let mut img = vec![0u8; width * height * 3];
    let mut buf = vec![Complex32::new(0.0, 0.0); n];
    for col in 0..width {
        let center = (s0 + span * col as f64 / width as f64) as isize;
        for i in 0..n {
            let j = center - n as isize / 2 + i as isize;
            let v = if j >= 0 && (j as usize) < x.len() { x[j as usize] } else { 0.0 };
            buf[i] = Complex32::new(v * win[i], 0.0);
        }
        fft.process(&mut buf);
        for row in 0..height {
            let fr = 1.0 - (row as f64 + 0.5) / height as f64;
            let f = 80.0 * (20000.0f64 / 80.0).powf(fr);
            let bin = f / sr * n as f64;
            let b0 = bin.floor() as usize;
            let t = (bin - b0 as f64) as f32;
            let m = buf[b0].norm() * (1.0 - t) + buf[(b0 + 1).min(n / 2)].norm() * t;
            let lv = db(m as f64 / (n as f64 / 4.0)) - ref_db;
            let c = colormap(((lv + 70.0) / 70.0) as f32);
            let o = (row * width + col) * 3;
            img[o..o + 3].copy_from_slice(&c);
        }
    }
    let file = std::fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), width as u32, height as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&img).unwrap();
}
