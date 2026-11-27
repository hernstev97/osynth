//! Lautheit nach EBU R128 / ITU-R BS.1770 (K-Filter, Gating) und True Peak (4× überabgetastet).
//!
//! Läuft außerhalb des Audio-Threads: der Kern schiebt den Master über einen Ring hierher.
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, Default)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    #[inline]
    fn rechnen(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// K-Filter (Hochton-Kuhschwanz + RLB-Hochpass) für beliebige Abtastraten
/// (Koeffizienten wie in libebur128 aus den analogen Kennwerten).
fn k_filter(sr: f64) -> [Biquad; 2] {
    let f0 = 1681.974450955533;
    let g = 3.999843853973347;
    let q = 0.7071752369554196;
    let k = (std::f64::consts::PI * f0 / sr).tan();
    let vh = 10f64.powf(g / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0 = 1.0 + k / q + k * k;
    let stufe1 = Biquad {
        b0: (vh + vb * k / q + k * k) / a0,
        b1: 2.0 * (k * k - vh) / a0,
        b2: (vh - vb * k / q + k * k) / a0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
        ..Default::default()
    };
    let f0 = 38.13547087602444;
    let q = 0.5003270373238773;
    let k = (std::f64::consts::PI * f0 / sr).tan();
    let a0 = 1.0 + k / q + k * k;
    let stufe2 = Biquad {
        b0: 1.0,
        b1: -2.0,
        b2: 1.0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
        ..Default::default()
    };
    [stufe1, stufe2]
}

const PHASEN: usize = 4;
const TAPS: usize = 12;

/// True Peak: 4× Überabtastung mit einem Polyphasen-Tiefpass (Kaiser-gefensterter Sinc, 48 Taps).
pub(crate) struct TruePeak {
    h: [[f64; TAPS]; PHASEN],
    verlauf: [[f64; TAPS]; 2],
    pos: usize,
    pub spitze: f64,
}

fn bessel_i0(x: f64) -> f64 {
    let mut s = 1.0;
    let mut t = 1.0;
    for k in 1..50 {
        t *= (x / 2.0) / k as f64;
        s += t * t;
    }
    s
}

impl TruePeak {
    pub fn neu() -> Self {
        let n = PHASEN * TAPS;
        let mitte = (n as f64 - 1.0) / 2.0;
        let beta = 7.0;
        let mut h = [[0.0; TAPS]; PHASEN];
        for i in 0..n {
            let t = (i as f64 - mitte) / PHASEN as f64;
            let sinc = if t.abs() < 1e-12 { 1.0 } else { (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t) };
            let w = bessel_i0(beta * (1.0 - ((i as f64 - mitte) / mitte).powi(2)).max(0.0).sqrt()) / bessel_i0(beta);
            h[i % PHASEN][i / PHASEN] = sinc * w;
        }
        TruePeak { h, verlauf: [[0.0; TAPS]; 2], pos: 0, spitze: 0.0 }
    }

    fn rechnen(&mut self, l: f64, r: f64) {
        self.pos = (self.pos + TAPS - 1) % TAPS;
        self.verlauf[0][self.pos] = l;
        self.verlauf[1][self.pos] = r;
        for k in 0..2 {
            let v = &self.verlauf[k];
            for ph in &self.h {
                let mut y = 0.0;
                for (j, c) in ph.iter().enumerate() {
                    y += c * v[(self.pos + j) % TAPS];
                }
                let a = y.abs();
                if a > self.spitze {
                    self.spitze = a;
                }
            }
        }
    }
}

/// Lautheitsmessung am Master.
pub(crate) struct Lautheit {
    filter: [[Biquad; 2]; 2],
    /// Samples pro 100-ms-Abschnitt
    abschnitt: usize,
    summe: f64,
    zaehler: usize,
    /// Energie (Mittel der Quadrate, Kanäle summiert) der letzten 30 Abschnitte (3 s)
    abschnitte: VecDeque<f64>,
    /// Energie aller 400-ms-Blöcke über −70 LUFS (für integriert)
    bloecke: Vec<f64>,
    integriert_cache: Option<f32>,
    /// Kurzzeit-Energien (3-s-Fenster, alle 100 ms) über −70 LUFS, für den Lautheitsumfang
    kurzwerte: Vec<f64>,
    lra_cache: Option<f32>,
    pub tp: TruePeak,
}

fn lufs(z: f64) -> f64 {
    if z <= 0.0 { f64::NEG_INFINITY } else { -0.691 + 10.0 * z.log10() }
}

impl Lautheit {
    pub fn neu(sr: u32) -> Self {
        let f = k_filter(sr as f64);
        Lautheit {
            filter: [f, f],
            abschnitt: (sr as usize / 10).max(1),
            summe: 0.0,
            zaehler: 0,
            abschnitte: VecDeque::with_capacity(31),
            bloecke: Vec::new(),
            integriert_cache: None,
            kurzwerte: Vec::new(),
            lra_cache: None,
            tp: TruePeak::neu(),
        }
    }

    pub fn zuruecksetzen(&mut self) {
        self.bloecke.clear();
        self.abschnitte.clear();
        self.summe = 0.0;
        self.zaehler = 0;
        self.integriert_cache = None;
        self.kurzwerte.clear();
        self.lra_cache = None;
        self.tp.spitze = 0.0;
    }

    /// Verschränkte Stereo-Samples einrechnen.
    pub fn verarbeiten(&mut self, lr: &[f32]) {
        for p in lr.as_chunks::<2>().0 {
            let (l, r) = (p[0] as f64, p[1] as f64);
            if !l.is_finite() || !r.is_finite() {
                continue;
            }
            self.tp.rechnen(l, r);
            let mut e = 0.0;
            for (k, x) in [l, r].into_iter().enumerate() {
                let v = self.filter[k][0].rechnen(x);
                let y = self.filter[k][1].rechnen(v);
                e += y * y;
            }
            self.summe += e;
            self.zaehler += 1;
            if self.zaehler == self.abschnitt {
                let z = self.summe / self.abschnitt as f64;
                self.summe = 0.0;
                self.zaehler = 0;
                if self.abschnitte.len() == 30 {
                    self.abschnitte.pop_front();
                }
                self.abschnitte.push_back(z);
                if self.abschnitte.len() >= 4 {
                    let n = self.abschnitte.len();
                    let blk: f64 = self.abschnitte.range(n - 4..).sum::<f64>() / 4.0;
                    if lufs(blk) > -70.0 {
                        self.bloecke.push(blk);
                        self.integriert_cache = None;
                    }
                }
                if self.abschnitte.len() == 30 {
                    let kurz = self.abschnitte.iter().sum::<f64>() / 30.0;
                    if lufs(kurz) > -70.0 {
                        self.kurzwerte.push(kurz);
                        self.lra_cache = None;
                    }
                }
            }
        }
    }

    /// Kurzzeit-Lautheit (3 s), LUFS
    pub fn kurz(&self) -> f32 {
        if self.abschnitte.is_empty() {
            return f32::NEG_INFINITY;
        }
        let z = self.abschnitte.iter().sum::<f64>() / self.abschnitte.len() as f64;
        lufs(z) as f32
    }

    /// Momentan-Lautheit (400 ms), LUFS
    #[allow(dead_code)]
    pub fn momentan(&self) -> f32 {
        let n = self.abschnitte.len();
        if n == 0 {
            return f32::NEG_INFINITY;
        }
        let k = n.min(4);
        lufs(self.abschnitte.range(n - k..).sum::<f64>() / k as f64) as f32
    }

    /// Integrierte Lautheit (absolutes Gate −70 LUFS, relatives Gate −10 LU), LUFS
    pub fn integriert(&mut self) -> f32 {
        if let Some(v) = self.integriert_cache {
            return v;
        }
        let v = if self.bloecke.is_empty() {
            f32::NEG_INFINITY
        } else {
            let mittel = self.bloecke.iter().sum::<f64>() / self.bloecke.len() as f64;
            let schwelle = lufs(mittel) - 10.0;
            let (s, n) = self.bloecke.iter().filter(|&&z| lufs(z) > schwelle).fold((0.0, 0usize), |(s, n), z| (s + z, n + 1));
            if n == 0 { f32::NEG_INFINITY } else { lufs(s / n as f64) as f32 }
        };
        self.integriert_cache = Some(v);
        v
    }

    /// Lautheitsumfang (LRA) nach EBU Tech 3342: Kurzzeitwerte (3 s, alle 100 ms) über −70 LUFS,
    /// relatives Gate −20 LU unter ihrem Mittel, dann Abstand zwischen 10. und 95. Perzentil. LU
    pub fn lra(&mut self) -> f32 {
        if let Some(v) = self.lra_cache {
            return v;
        }
        let v = if self.kurzwerte.is_empty() {
            0.0
        } else {
            let mittel = self.kurzwerte.iter().sum::<f64>() / self.kurzwerte.len() as f64;
            let schwelle = lufs(mittel) - 20.0;
            let mut l: Vec<f64> = self.kurzwerte.iter().map(|&z| lufs(z)).filter(|&x| x > schwelle).collect();
            if l.len() < 2 {
                0.0
            } else {
                l.sort_by(f64::total_cmp);
                let p = |q: f64| l[((l.len() - 1) as f64 * q).round() as usize];
                (p(0.95) - p(0.10)) as f32
            }
        };
        self.lra_cache = Some(v);
        v
    }

    pub fn true_peak_db(&self) -> f32 {
        if self.tp.spitze <= 0.0 { f32::NEG_INFINITY } else { (20.0 * self.tp.spitze.log10()) as f32 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sinus(sr: u32, f: f64, a: f64, phase: f64, sek: f64) -> Vec<f32> {
        let n = (sr as f64 * sek) as usize;
        let mut v = Vec::with_capacity(2 * n);
        for i in 0..n {
            let x = (a * (std::f64::consts::TAU * f * i as f64 / sr as f64 + phase).sin()) as f32;
            v.push(x);
            v.push(x);
        }
        v
    }

    #[test]
    fn lufs_sinus_1khz() {
        // 1 kHz Sinus mit −20 dBFS Spitze auf beiden Kanälen: −20 + 3,01 (beide Kanäle) − 3,01 (Sinus-RMS) ≈ −20 LUFS
        for sr in [44100, 48000, 96000] {
            let mut m = Lautheit::neu(sr);
            m.verarbeiten(&sinus(sr, 997.0, 0.1, 0.0, 5.0));
            assert!((m.kurz() + 20.0).abs() < 0.15, "{sr}: kurz {}", m.kurz());
            assert!((m.integriert() + 20.0).abs() < 0.15, "{sr}: int {}", m.integriert());
        }
    }

    #[test]
    fn gating_ignoriert_stille() {
        let mut m = Lautheit::neu(48000);
        m.verarbeiten(&sinus(48000, 997.0, 0.1, 0.0, 3.0));
        m.verarbeiten(&vec![0.0; 48000 * 2 * 10]);
        // die drei Blöcke am Übergang zur Stille liegen über dem relativen Gate und ziehen leicht runter
        assert!((m.integriert() + 20.0).abs() < 0.4, "{}", m.integriert());
    }

    #[test]
    fn lra_nach_tech_3342() {
        // Testsignal aus EBU Tech 3342: 20 s bei −20 LUFS, dann 20 s bei −30 LUFS → LRA 10 ± 1
        let mut m = Lautheit::neu(48000);
        m.verarbeiten(&sinus(48000, 1000.0, 0.1, 0.0, 20.0));
        m.verarbeiten(&sinus(48000, 1000.0, 0.1 / 10f64.powf(0.5), 0.0, 20.0));
        assert!((m.lra() - 10.0).abs() < 1.0, "LRA {}", m.lra());
        // gleichmäßiges Signal: LRA ≈ 0
        let mut m = Lautheit::neu(48000);
        m.verarbeiten(&sinus(48000, 1000.0, 0.1, 0.0, 10.0));
        assert!(m.lra() < 0.2, "{}", m.lra());
    }

    #[test]
    fn true_peak_zwischen_den_samples() {
        // fs/4 mit 45° Phase: Samples bei ±0,707, echte Spitze 1,0
        let mut m = Lautheit::neu(48000);
        let v = sinus(48000, 12000.0, 1.0, std::f64::consts::FRAC_PI_4, 0.5);
        let sample_spitze = v.iter().fold(0f32, |a, x| a.max(x.abs()));
        assert!((sample_spitze - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.001);
        m.verarbeiten(&v);
        assert!(m.true_peak_db().abs() < 0.3, "TP {}", m.true_peak_db());
    }
}
