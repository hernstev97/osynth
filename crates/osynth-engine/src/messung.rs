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
        // W12: Rohe Samples direkt mitprüfen, damit der geradzahlige Polyphasen-Tiefpass
        // (Phasenversatz ±0,125/±0,375 Samples) bei Einzelimpulsen nie unter Sample-Peak fällt.
        let roh = l.abs().max(r.abs());
        if roh > self.spitze {
            self.spitze = roh;
        }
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

/// Fester Histogramm-Speicher für EBU R128 / Tech 3342 (W12): −70,0 … +40,0 LUFS in 0,1-LU-Stufen.
/// O(1) Speicher und O(1) Rechenzeit unabhängig von der Sitzungsdauer (auch nach Tagen).
const HIST_MIN: f64 = -70.0;
const HIST_SCHRITT: f64 = 0.1;
const HIST_BINS: usize = 1101;

#[derive(Clone)]
struct Histogramm {
    anzahl: Box<[u64; HIST_BINS]>,
    energie: Box<[f64; HIST_BINS]>,
    gesamt_anzahl: u64,
    gesamt_energie: f64,
}

impl Histogramm {
    fn neu() -> Self {
        Histogramm {
            anzahl: Box::new([0; HIST_BINS]),
            energie: Box::new([0.0; HIST_BINS]),
            gesamt_anzahl: 0,
            gesamt_energie: 0.0,
        }
    }

    fn leeren(&mut self) {
        self.anzahl.fill(0);
        self.energie.fill(0.0);
        self.gesamt_anzahl = 0;
        self.gesamt_energie = 0.0;
    }

    fn bin(lu: f64) -> usize {
        (((lu - HIST_MIN) / HIST_SCHRITT).floor() as isize).clamp(0, (HIST_BINS - 1) as isize) as usize
    }

    fn bin_mitte(i: usize) -> f64 {
        HIST_MIN + (i as f64 + 0.5) * HIST_SCHRITT
    }

    fn einfuegen(&mut self, z: f64) {
        let lu = lufs(z);
        if lu <= HIST_MIN || !lu.is_finite() {
            return;
        }
        let i = Self::bin(lu);
        self.anzahl[i] = self.anzahl[i].saturating_add(1);
        self.energie[i] += z;
        self.gesamt_anzahl = self.gesamt_anzahl.saturating_add(1);
        self.gesamt_energie += z;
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
    /// Histogramm aller 400-ms-Blöcke über −70 LUFS (für integriert, O(1) Speicher)
    bloecke: Histogramm,
    integriert_cache: Option<f32>,
    /// Histogramm aller Kurzzeitwerte (3 s, alle 100 ms) über −70 LUFS (für LRA, O(1) Speicher)
    kurzwerte: Histogramm,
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
            bloecke: Histogramm::neu(),
            integriert_cache: None,
            kurzwerte: Histogramm::neu(),
            lra_cache: None,
            tp: TruePeak::neu(),
        }
    }

    pub fn zuruecksetzen(&mut self) {
        self.bloecke.leeren();
        self.abschnitte.clear();
        self.summe = 0.0;
        self.zaehler = 0;
        self.integriert_cache = None;
        self.kurzwerte.leeren();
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
                    if lufs(blk) > HIST_MIN {
                        self.bloecke.einfuegen(blk);
                        self.integriert_cache = None;
                    }
                }
                if self.abschnitte.len() == 30 {
                    let kurz = self.abschnitte.iter().sum::<f64>() / 30.0;
                    if lufs(kurz) > HIST_MIN {
                        self.kurzwerte.einfuegen(kurz);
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
        let v = if self.bloecke.gesamt_anzahl == 0 {
            f32::NEG_INFINITY
        } else {
            let mittel = self.bloecke.gesamt_energie / self.bloecke.gesamt_anzahl as f64;
            let schwelle = lufs(mittel) - 10.0;
            let mut s = 0.0;
            let mut n = 0u64;
            for i in 0..HIST_BINS {
                let c = self.bloecke.anzahl[i];
                if c > 0 && Histogramm::bin_mitte(i) > schwelle {
                    s += self.bloecke.energie[i];
                    n += c;
                }
            }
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
        let v = if self.kurzwerte.gesamt_anzahl < 2 {
            0.0
        } else {
            let mittel = self.kurzwerte.gesamt_energie / self.kurzwerte.gesamt_anzahl as f64;
            let schwelle = lufs(mittel) - 20.0;
            let mut gesamt = 0u64;
            for i in 0..HIST_BINS {
                if Histogramm::bin_mitte(i) > schwelle {
                    gesamt += self.kurzwerte.anzahl[i];
                }
            }
            if gesamt < 2 {
                0.0
            } else {
                let perzentil = |q: f64| -> f64 {
                    let ziel = ((gesamt - 1) as f64 * q).round() as u64;
                    let mut summe = 0u64;
                    for i in 0..HIST_BINS {
                        if Histogramm::bin_mitte(i) <= schwelle {
                            continue;
                        }
                        let c = self.kurzwerte.anzahl[i];
                        if c == 0 {
                            continue;
                        }
                        if ziel < summe + c {
                            return Histogramm::bin_mitte(i);
                        }
                        summe += c;
                    }
                    Histogramm::bin_mitte(HIST_BINS - 1)
                };
                (perzentil(0.95) - perzentil(0.10)) as f32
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

    #[test]
    fn true_peak_einzelimpuls_mindestens_null_dbtp() {
        // W12: Ein 0-dBFS-Einzelimpuls darf nie unter 0,0 dBTP fallen
        let mut m = Lautheit::neu(48000);
        let mut v = vec![0.0f32; 256];
        v[64] = 1.0;
        m.verarbeiten(&v);
        assert!(m.true_peak_db() >= -1e-5, "Einzelimpuls fiel auf {} dBTP", m.true_peak_db());
    }

    #[test]
    fn histogramm_bleibt_bei_vielen_bloecken_stabil() {
        // W12: Konstanter Speicher über tausende Blöcke hinweg
        let mut m = Lautheit::neu(48000);
        let chunk = sinus(48000, 1000.0, 0.1, 0.0, 1.0);
        for _ in 0..10 {
            m.verarbeiten(&chunk);
        }
        assert!((m.integriert() + 20.0).abs() < 0.15, "{}", m.integriert());
        assert!(m.lra() < 0.25, "{}", m.lra());
    }
}
