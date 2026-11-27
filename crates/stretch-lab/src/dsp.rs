//! Grundbausteine: Stereo-Puffer, WAV lesen/schreiben, Sinc-Resampler, Lautheit (EBU R128 / BS.1770).

use std::f64::consts::PI;
use std::path::Path;

/// Planarer Stereo-Puffer (immer 2 Kanäle).
#[derive(Clone, Debug)]
pub struct Stereo {
    pub sr: u32,
    pub ch: [Vec<f32>; 2],
}

impl Stereo {
    pub fn silent(sr: u32, len: usize) -> Self {
        Self { sr, ch: [vec![0.0; len], vec![0.0; len]] }
    }
    pub fn len(&self) -> usize {
        self.ch[0].len()
    }
    /// Hängt den Puffer `n`-mal hintereinander (für zirkuläres Rendern von Loops).
    pub fn repeat(&self, n: usize) -> Self {
        let mut out = Self::silent(self.sr, 0);
        for c in 0..2 {
            for _ in 0..n {
                out.ch[c].extend_from_slice(&self.ch[c]);
            }
        }
        out
    }
    pub fn slice(&self, start: usize, len: usize) -> Self {
        Self {
            sr: self.sr,
            ch: [
                self.ch[0][start..start + len].to_vec(),
                self.ch[1][start..start + len].to_vec(),
            ],
        }
    }
    /// Zirkuläre Verschiebung: out[i] = in[(i + shift) mod len]
    pub fn rotate(&self, shift: isize) -> Self {
        let n = self.len() as isize;
        let mut out = self.clone();
        for c in 0..2 {
            for i in 0..n {
                out.ch[c][i as usize] = self.ch[c][(i + shift).rem_euclid(n) as usize];
            }
        }
        out
    }
    pub fn gain(&mut self, g: f32) {
        for c in &mut self.ch {
            for s in c.iter_mut() {
                *s *= g;
            }
        }
    }
    pub fn peak(&self) -> f32 {
        self.ch.iter().flat_map(|c| c.iter()).fold(0.0f32, |m, s| m.max(s.abs()))
    }
    pub fn mono(&self) -> Vec<f32> {
        self.ch[0].iter().zip(&self.ch[1]).map(|(a, b)| 0.5 * (a + b)).collect()
    }
}

pub fn read_wav(path: &Path) -> Stereo {
    let mut r = hound::WavReader::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let spec = r.spec();
    let nch = spec.channels as usize;
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().map(|s| s.unwrap()).collect(),
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
            r.samples::<i32>().map(|s| s.unwrap() as f32 * scale).collect()
        }
    };
    let frames = samples.len() / nch;
    let mut out = Stereo::silent(spec.sample_rate, frames);
    for i in 0..frames {
        let l = samples[i * nch];
        let rr = if nch > 1 { samples[i * nch + 1] } else { l };
        out.ch[0][i] = l;
        out.ch[1][i] = rr;
    }
    out
}

/// Schreibt 24-Bit-PCM (für den Blindtest) oder 32-Bit-Float.
pub fn write_wav(path: &Path, a: &Stereo, float: bool) {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).unwrap();
    }
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: a.sr,
        bits_per_sample: if float { 32 } else { 24 },
        sample_format: if float { hound::SampleFormat::Float } else { hound::SampleFormat::Int },
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    let max = ((1i32 << 23) - 1) as f32;
    for i in 0..a.len() {
        for c in 0..2 {
            let s = a.ch[c][i];
            if float {
                w.write_sample(s).unwrap();
            } else {
                w.write_sample((s.clamp(-1.0, 1.0) * max).round() as i32).unwrap();
            }
        }
    }
    w.finalize().unwrap();
}

// ---------------------------------------------------------------------------------------------
// Resampler: Kaiser-gefensterter Sinc, tabelliert. Gut genug für Material-Aufbau und Beats-Modus.

pub struct Resampler {
    half: usize, // Nullstellen pro Seite
    ovs: usize,  // Tabellen-Überabtastung
    table: Vec<f32>,
}

fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let y = x * x / 4.0;
    for k in 1..50 {
        term *= y / (k as f64 * k as f64);
        sum += term;
        if term < 1e-12 * sum {
            break;
        }
    }
    sum
}

impl Default for Resampler {
    fn default() -> Self {
        Self::new(32, 1024, 10.0)
    }
}

impl Resampler {
    pub fn new(half: usize, ovs: usize, beta: f64) -> Self {
        let n = half * ovs;
        let mut table = vec![0.0f32; n + 2];
        let i0b = bessel_i0(beta);
        for (i, t) in table.iter_mut().enumerate() {
            let x = i as f64 / ovs as f64; // in Nullstellen
            if x >= half as f64 {
                continue;
            }
            let sinc = if x == 0.0 { 1.0 } else { (PI * x).sin() / (PI * x) };
            let r = x / half as f64;
            let w = bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / i0b;
            *t = (sinc * w) as f32;
        }
        Self { half, ovs, table }
    }

    #[inline]
    fn kernel(&self, x: f64) -> f32 {
        let ax = x.abs() * self.ovs as f64;
        let i = ax as usize;
        if i >= self.table.len() - 1 {
            return 0.0;
        }
        let f = (ax - i as f64) as f32;
        self.table[i] * (1.0 - f) + self.table[i + 1] * f
    }

    /// Liest `src` an der (gebrochenen) Position `pos`, mit Tiefpass `cutoff` (1.0 = Nyquist).
    #[inline]
    pub fn read(&self, src: &[f32], pos: f64, cutoff: f64) -> f32 {
        let scale = cutoff.min(1.0);
        let width = (self.half as f64 / scale).ceil() as isize;
        let center = pos.floor() as isize;
        let mut acc = 0.0f32;
        for k in (center - width + 1)..=(center + width) {
            if k < 0 || k as usize >= src.len() {
                continue;
            }
            let d = (pos - k as f64) * scale;
            acc += src[k as usize] * self.kernel(d);
        }
        acc * scale as f32
    }

    /// Resampling um den Faktor `step` (Eingangs-Samples pro Ausgangs-Sample).
    /// step > 1: schneller/höher (kürzer), step < 1: langsamer/tiefer (länger).
    pub fn stretch_by_rate(&self, src: &[f32], step: f64, out_len: usize) -> Vec<f32> {
        let cutoff = if step > 1.0 { 0.97 / step } else { 0.97 };
        (0..out_len).map(|i| self.read(src, i as f64 * step, cutoff)).collect()
    }

    pub fn resample_stereo(&self, a: &Stereo, step: f64, out_sr: u32) -> Stereo {
        let out_len = (a.len() as f64 / step).floor() as usize;
        Stereo {
            sr: out_sr,
            ch: [
                self.stretch_by_rate(&a.ch[0], step, out_len),
                self.stretch_by_rate(&a.ch[1], step, out_len),
            ],
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Lautheit nach ITU-R BS.1770-4 (integriert, mit Gating), Koeffizienten für 48 kHz.

struct Biquad {
    b: [f64; 3],
    a: [f64; 3],
    z: [f64; 2],
}
impl Biquad {
    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[1] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[2] * y;
        y
    }
}

/// Integrierte Lautheit in LUFS. Der Puffer wird als Loop behandelt (eine Runde Vorlauf),
/// damit das Einschwingen der Filter das Ergebnis nicht verfälscht.
pub fn loudness_lufs(a: &Stereo) -> f64 {
    assert_eq!(a.sr, 48000, "Lautheitsfilter sind für 48 kHz ausgelegt");
    let n = a.len();
    let mut power = [vec![0.0f64; n], vec![0.0f64; n]];
    for c in 0..2 {
        let mut s1 = Biquad {
            b: [1.53512485958697, -2.69169618940638, 1.19839281085285],
            a: [1.0, -1.69065929318241, 0.73248077421585],
            z: [0.0; 2],
        };
        let mut s2 = Biquad { b: [1.0, -2.0, 1.0], a: [1.0, -1.99004745483398, 0.99007225036621], z: [0.0; 2] };
        for pass in 0..2 {
            for i in 0..n {
                let y = s2.run(s1.run(a.ch[c][i] as f64));
                if pass == 1 {
                    power[c][i] = y * y;
                }
            }
        }
    }
    // 400-ms-Blöcke, 75 % Überlappung, zirkulär
    let block = 19200usize;
    let hop = 4800usize;
    let nblocks = (n / hop).max(1);
    let mut z = Vec::with_capacity(nblocks);
    for b in 0..nblocks {
        let mut sum = 0.0;
        for k in 0..block {
            let i = (b * hop + k) % n;
            sum += power[0][i] + power[1][i];
        }
        z.push(sum / block as f64);
    }
    let l = |p: f64| -0.691 + 10.0 * p.max(1e-20).log10();
    let abs: Vec<f64> = z.iter().copied().filter(|&p| l(p) > -70.0).collect();
    if abs.is_empty() {
        return -100.0;
    }
    let rel = l(abs.iter().sum::<f64>() / abs.len() as f64) - 10.0;
    let gated: Vec<f64> = abs.iter().copied().filter(|&p| l(p) > rel).collect();
    l(gated.iter().sum::<f64>() / gated.len() as f64)
}

pub fn db(x: f64) -> f64 {
    20.0 * x.max(1e-12).log10()
}
