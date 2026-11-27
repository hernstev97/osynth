//! Eigener „Beats“-Modus nach dem Vorbild von Abletons Warp-Modus Beats.
//!
//! 1. Transienten erkennen (spektraler Fluss, danach samplegenau auf den Anstieg verfeinert).
//! 2. An den Transienten in Slices schneiden.
//! 3. Tempo: Jeder Slice startet an seiner neuen Zeit (Originalzeit × Stretch). Der Slice selbst
//!    wird NICHT gedehnt, er klingt im Originaltempo.
//!    - Schneller: Slice wird an der nächsten Transiente abgeschnitten (kurze Ausblende).
//!    - Langsamer: Die Lücke wird gefüllt, indem das Ende des Slices geloopt wird (mit Überblendung)
//!      und dabei mit der gemessenen Abklingrate des Slices weiter leiser wird.
//!      Begründung: Stille (Gate) klingt bei Becken, Raum und gehaltenen Tönen abgehackt; ein
//!      Loop ohne Abklingen klingt nach „Brummen“/Stottern. Das weiter abklingende Loop-Ende kommt
//!      dem natürlichen Ausklingen am nächsten (entspricht in Ableton etwa Loop Forward + Envelope).
//! 4. Pitch: Jeder Slice wird resampelt (höher = kürzer, tiefer = länger) und an seiner
//!    Originalposition gestartet. Zu kurz → wie oben verlängert, zu lang → abgeschnitten.
//!
//! Die Analyse passiert einmal beim Anlegen (in einer DAW: beim Import/Warpen). Das Abspielen
//! selbst ist dann nur noch Mischen von fertigen Slices, also sehr billig.

use crate::dsp::{Resampler, Stereo};
use crate::engines::{Engine, Latency, Params};
use rustfft::{FftPlanner, num_complex::Complex32};

/// Erkennt Transienten. Rückgabe: Sample-Positionen (aufsteigend).
pub fn detect_onsets(x: &[f32], sr: u32, sensitivity: f32) -> Vec<usize> {
    let n = 1024;
    let hop = 128;
    if x.len() < n {
        return vec![];
    }
    let win: Vec<f32> = (0..n)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos())
        .collect();
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);
    let frames = (x.len() - n) / hop + 1;
    let mut prev = vec![0.0f32; n / 2];
    let mut flux = Vec::with_capacity(frames);
    let mut buf = vec![Complex32::new(0.0, 0.0); n];
    for f in 0..frames {
        for i in 0..n {
            buf[i] = Complex32::new(x[f * hop + i] * win[i], 0.0);
        }
        fft.process(&mut buf);
        let mut sum = 0.0;
        for k in 1..n / 2 {
            let m = (1.0 + 100.0 * buf[k].norm()).ln();
            sum += (m - prev[k]).max(0.0);
            prev[k] = m;
        }
        flux.push(sum);
    }
    if !flux.is_empty() {
        flux[0] = 0.0;
    }
    let maxf = flux.iter().cloned().fold(0.0f32, f32::max).max(1e-9);
    let flux: Vec<f32> = flux.iter().map(|v| v / maxf).collect();
    let min_dist = (0.05 * sr as f32 / hop as f32) as usize; // 50 ms
    let mut peaks = Vec::new();
    for i in 1..flux.len().saturating_sub(1) {
        let lo = i.saturating_sub(10);
        let hi = (i + 10).min(flux.len() - 1);
        let mean: f32 = flux[lo..=hi].iter().sum::<f32>() / (hi - lo + 1) as f32;
        let is_max = flux[lo..=hi].iter().all(|&v| v <= flux[i]);
        if is_max && flux[i] > mean * 1.4 + sensitivity {
            if let Some(&last) = peaks.last() {
                if i - last < min_dist {
                    continue;
                }
            }
            peaks.push(i);
        }
    }
    // Samplegenau verfeinern: steilsten Anstieg der log. Energie (0,25-ms-Hüllkurve) suchen und
    // von dort zurück bis zum Beginn des Anstiegs gehen; davor 0,5 ms Luft lassen.
    let e = envelope(x, 12);
    let le: Vec<f32> = e.iter().map(|v| (v + 1e-12).log10()).collect();
    let ms = |v: f32| (v * sr as f32 / 1000.0) as isize;
    let rise = ms(0.5) as usize;
    let mut out: Vec<usize> = Vec::new();
    for p in peaks {
        let c = (p * hop + n / 2) as isize;
        let a = (c - ms(15.0)).max(ms(3.0)) as usize;
        let b = ((c + ms(10.0)).max(0) as usize).min(x.len().saturating_sub(rise + 1));
        if a >= b {
            continue;
        }
        let (mut imax, mut rmax) = (a, f32::MIN);
        for i in a..b {
            let r = le[i + rise] - le[i];
            if r > rmax {
                rmax = r;
                imax = i;
            }
        }
        // zurück bis zum lokalen Minimum (höchstens 3 ms)
        let mut on = imax;
        let lim = imax.saturating_sub(ms(3.0) as usize);
        while on > lim && le[on - 1] <= le[on] + 0.02 {
            on -= 1;
        }
        let on = on.saturating_sub(ms(0.5) as usize);
        if out.last().is_none_or(|&l| on > l + ms(20.0) as usize) {
            out.push(on);
        }
    }
    out
}

/// Gleitender Mittelwert der Energie über `w` Samples, zentriert.
pub fn envelope(x: &[f32], w: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; x.len()];
    let mut acc = 0.0f64;
    let half = w / 2;
    for i in 0..x.len() + half {
        if i < x.len() {
            acc += (x[i] as f64).powi(2);
        }
        if i >= w && i - w < x.len() {
            acc -= (x[i - w] as f64).powi(2);
        }
        if i >= half {
            out[i - half] = (acc.max(0.0) / w as f64) as f32;
        }
    }
    out
}

struct Slice {
    out_start: usize,
    audio: [Vec<f32>; 2],
}

pub struct Beats {
    slices: Vec<Slice>,
    next: usize,
    active: Vec<usize>,
    pos: usize,
}

/// Abklingrate in dB/s, aus der RMS-Kurve (10-ms-Fenster) ab dem lautesten Fenster geschätzt.
fn decay_db_per_s(mono: &[f32], sr: u32) -> f64 {
    let w = (sr / 100) as usize;
    let rms: Vec<f64> = mono
        .chunks(w)
        .filter(|c| c.len() == w)
        .map(|c| 10.0 * ((c.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / w as f64).max(1e-14)).log10())
        .collect();
    if rms.len() < 3 {
        return -60.0;
    }
    let ipk = rms.iter().enumerate().fold(0, |b, (i, v)| if *v > rms[b] { i } else { b });
    let ys = &rms[ipk..];
    if ys.len() < 3 {
        return -60.0;
    }
    let n = ys.len() as f64;
    let mx = (n - 1.0) / 2.0;
    let my = ys.iter().sum::<f64>() / n;
    let (mut sxy, mut sxx) = (0.0, 0.0);
    for (i, y) in ys.iter().enumerate() {
        sxy += (i as f64 - mx) * (y - my);
        sxx += (i as f64 - mx).powi(2);
    }
    let slope = sxy / sxx * 100.0; // pro Sekunde
    slope.clamp(-400.0, -6.0)
}

/// Verlängert `y` auf `len` Samples: Ende loopen (Überblendung), dabei weiter abklingen lassen.
fn extend_tail(y: &mut [Vec<f32>; 2], len: usize, sr: u32) {
    let have = y[0].len();
    if have >= len {
        return;
    }
    let mono: Vec<f32> = y[0].iter().zip(&y[1]).map(|(a, b)| 0.5 * (a + b)).collect();
    let slope = decay_db_per_s(&mono, sr);
    let ms = sr as usize / 1000;
    let lseg = (have / 4).clamp(10 * ms, 80 * ms).min(have / 2);
    let x = (lseg / 2).min(10 * ms);
    if lseg < 2 * ms || x == 0 {
        for c in y.iter_mut() {
            c.resize(len, 0.0);
        }
        return;
    }
    for c in 0..2 {
        let src = y[c].clone();
        let out = &mut y[c];
        // Wiederholung k: Ausgang i ← Quelle j = i − k·lseg. Weil die Quelle k·lseg früher (und damit
        // lauter) liegt, wird sie um genau so viel abgesenkt, wie der Klang in dieser Zeit abgeklungen
        // wäre. Die ersten x Samples jeder Wiederholung werden mit dem bisherigen Ende überblendet.
        let mut k = 1;
        while out.len() < len {
            let shift = k * lseg;
            let g = 10f64.powf(slope * (shift as f64 / sr as f64) / 20.0) as f32;
            let from = have + (k - 1) * lseg - x;
            for i in from..have + k * lseg {
                let v = src[i - shift] * g;
                if i < out.len() {
                    let t = (i - from) as f32 / x as f32;
                    let (fo, fi) = (((1.0 - t) * std::f32::consts::FRAC_PI_2).sin(), (t * std::f32::consts::FRAC_PI_2).sin());
                    out[i] = out[i] * fo + v * fi;
                } else {
                    out.push(v);
                }
            }
            k += 1;
        }
        out.truncate(len);
    }
}

impl Beats {
    pub fn new(input: &Stereo, p: Params) -> Self {
        let sr = input.sr;
        let ms = sr as usize / 1000;
        let mono = input.mono();
        let mut onsets = detect_onsets(&mono, sr, 0.06);
        if onsets.first() != Some(&0) {
            onsets.insert(0, 0);
        }
        let r = 2f64.powf(p.semitones / 12.0);
        let rs = Resampler::new(24, 512, 9.0);
        let fade_in = ms / 2;
        let ext = ms; // so weit darf ein Slice über seine Grenze hinaus ausblenden
        let fade_out = 3 * ms;
        let mut slices = Vec::with_capacity(onsets.len());
        for (i, &on) in onsets.iter().enumerate() {
            let end = onsets.get(i + 1).copied().unwrap_or(input.len());
            let src_end = (end + ((ext as f64 * r).ceil() as usize)).min(input.len());
            let d = ((end - on) as f64 * p.stretch).round() as usize;
            let out_start = (on as f64 * p.stretch).round() as usize;
            let mut audio: [Vec<f32>; 2] = [input.ch[0][on..src_end].to_vec(), input.ch[1][on..src_end].to_vec()];
            if (r - 1.0).abs() > 1e-9 {
                let out_len = ((src_end - on) as f64 / r).floor() as usize;
                for c in audio.iter_mut() {
                    *c = rs.stretch_by_rate(c, r, out_len);
                }
            }
            let target = d + ext;
            let core = (((end - on) as f64) / r).floor() as usize; // Länge bis zur nächsten Transiente
            if core < d {
                // Zu kurz → nur den Kern behalten (minus 2 ms Sicherheitsabstand, damit kein Anfang
                // der nächsten Transiente mitgeloopt wird) und das Ende verlängern
                let keep = core.saturating_sub(2 * ms).max(core / 2);
                for c in audio.iter_mut() {
                    c.truncate(keep);
                }
                extend_tail(&mut audio, target, sr);
            } else {
                for c in audio.iter_mut() {
                    c.truncate(target);
                }
            }
            let len = audio[0].len();
            for c in audio.iter_mut() {
                for k in 0..fade_in.min(len) {
                    c[k] *= k as f32 / fade_in as f32;
                }
                let fstart = len.saturating_sub(fade_out + ext.min(len));
                let fl = len - fstart;
                for k in 0..fl {
                    let g = 0.5 + 0.5 * (std::f32::consts::PI * (k as f32 + 0.5) / fl as f32).cos();
                    c[fstart + k] *= g;
                }
            }
            slices.push(Slice { out_start, audio });
        }
        Self { slices, next: 0, active: Vec::new(), pos: 0 }
    }
}

impl Engine for Beats {
    fn next_block(&mut self, out: &mut [Vec<f32>; 2], n: usize) {
        for c in out.iter_mut() {
            c[..n].fill(0.0);
        }
        let end = self.pos + n;
        while self.next < self.slices.len() && self.slices[self.next].out_start < end {
            self.active.push(self.next);
            self.next += 1;
        }
        let pos = self.pos;
        self.active.retain(|&i| {
            let s = &self.slices[i];
            let len = s.audio[0].len();
            let a = s.out_start.max(pos);
            let b = (s.out_start + len).min(end);
            for t in a..b {
                for c in 0..2 {
                    out[c][t - pos] += s.audio[c][t - s.out_start];
                }
            }
            s.out_start + len > end
        });
        self.pos = end;
    }
    fn output_delay(&self) -> usize {
        0
    }
    fn latency(&self) -> Latency {
        Latency { ms: 0.0, source: "keine (Slices liegen fertig vor, Analyse beim Import)".into() }
    }
}
