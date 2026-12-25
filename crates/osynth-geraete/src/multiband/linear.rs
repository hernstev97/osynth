//! Modus „Linear“: linearphasige Bandfilter als FIR, gerechnet als gleichmäßig geteilte
//! Faltung im Frequenzbereich.
//!
//! ```text
//! Ausgang = Eingang (verzögert) + Σ (Gain_i − 1) · Band_i
//! ```
//!
//! Jedes Bandfilter hat einen reellen, nicht negativen Frequenzgang (Phase 0 bis auf die
//! Verzögerung) mit dem am Vorbild gemessenen Betrag (M: Abweichung dort unter 0,07 dB):
//! `Hochpass-Gewicht(untere Kante) · Tiefpass-Gewicht(obere Kante)` mit dem Tiefpass-Gewicht
//! `1 / (1 + (f/fc)^(Flanke/6))`. Bei Gain 1 fällt das Band heraus: Die Summe ist exakt der
//! verzögerte Eingang, gleich wie gut das FIR sein Ziel trifft.
//!
//! ## Rechenweg
//! Verzögerung `6·P` Samples (P = Teillänge: 512 bis 50 kHz, 1024 bis 100 kHz, 2048 darüber;
//! bei 48 kHz 3072 Samples wie am Vorbild gemessen (M)). Das FIR ist `10·P` lang und liegt
//! mittig bei `5·P`; dazu kommt ein Block `P`, weil die Faltung blockweise rechnet
//! (Overlap-Save mit FFT der Länge `2·P`, zehn Teilspektren je Band). Entworfen wird durch
//! Abtasten des Ziels auf `16·P` Punkten, Rücktransformation und Hann-Fenster ((A): das Fenster;
//! es löst tiefe Kanten am feinsten auf).
//!
//! Die Arbeit fällt alle `P` Samples auf einmal an. Speicher wird nur beim Anlegen reserviert.
use super::filter::Kante;
use osynth_modell::MB_BAENDER;
use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;

/// Teilspektren je Band (FIR-Länge `TEILE · P`)
pub const TEILE: usize = 10;
/// Verzögerung in Teillängen
pub const VERZ_TEILE: usize = 6;

/// Teillänge `P` zur Abtastrate.
pub fn teillaenge(abtastrate: f64) -> usize {
    if abtastrate <= 50_000.0 {
        512
    } else if abtastrate <= 100_000.0 {
        1024
    } else if abtastrate <= 200_000.0 {
        2048
    } else {
        4096
    }
}

/// Verzögerung des linearphasigen Modus in Samples bei dieser Abtastrate (ohne Überabtastung;
/// mit ihr bleibt die Verzögerung in Samples des Geräts dieselbe).
pub fn latenz(abtastrate: f64) -> usize {
    VERZ_TEILE * teillaenge(abtastrate)
}

/// Form eines Bands: Kanten mit Eckfrequenz (`None` = offen).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bandform {
    pub unten: Option<(Kante, f64)>,
    pub oben: Option<(Kante, f64)>,
}

impl Bandform {
    /// Soll-Betrag des Bandfilters bei `f` Hz (0 … 1).
    pub fn soll(&self, f: f64) -> f64 {
        let u = self.unten.map_or(1.0, |(k, fc)| 1.0 - k.gewicht_tief(f, fc));
        let o = self.oben.map_or(1.0, |(k, fc)| k.gewicht_tief(f, fc));
        u * o
    }
}

type C = Complex<f64>;
const NULL: C = C { re: 0.0, im: 0.0 };

pub struct Faltung {
    p: usize,
    abtastrate: f64,
    vor: Arc<dyn Fft<f64>>,
    rueck: Arc<dyn Fft<f64>>,
    entwurf_rueck: Arc<dyn Fft<f64>>,
    notiz: Vec<C>,
    arbeit: Vec<C>,
    /// Zusatzpuffer für gekoppelte Stereo-IFFT (`L + i·R` in einer Transformation, 50 % weniger FFTs)
    arbeit_r: Vec<C>,
    entwurf: Vec<C>,
    fir: Vec<f64>,
    /// je Kanal: voriger Block | laufender Block
    ein: [Vec<f64>; 2],
    /// Eingangsspektren `[Kanal][Teil][0..=P]` als Ring über die Teile
    x: Vec<C>,
    x_pos: usize,
    /// Filterspektren `[Band][Teil][0..=P]`
    h: Vec<C>,
    aktiv: [bool; MB_BAENDER],
    /// Bandausgänge des laufenden Blocks `[Band][Kanal][P]`
    aus: Vec<f64>,
    /// verzögerter Eingang: Ring der Länge `6·P` je Kanal
    trocken: [Vec<f64>; 2],
    t_pos: usize,
    pos: usize,
}

impl Faltung {
    /// Anlegen (reserviert alles). Außerhalb des Audio-Threads. `p`: Teillänge in Samples
    /// dieser Abtastrate ([`teillaenge`] der Abtastrate des Geräts mal Überabtastung).
    pub fn neu(abtastrate: f64, p: usize) -> Faltung {
        let p = p.max(16);
        let mut planer = FftPlanner::<f64>::new();
        let vor = planer.plan_fft_forward(2 * p);
        let rueck = planer.plan_fft_inverse(2 * p);
        let entwurf_rueck = planer.plan_fft_inverse(16 * p);
        let notiz = vor.get_inplace_scratch_len().max(rueck.get_inplace_scratch_len()).max(entwurf_rueck.get_inplace_scratch_len());
        let bins = p + 1;
        Faltung {
            p,
            abtastrate,
            vor,
            rueck,
            entwurf_rueck,
            notiz: vec![NULL; notiz],
            arbeit: vec![NULL; 2 * p],
            arbeit_r: vec![NULL; bins],
            entwurf: vec![NULL; 16 * p],
            fir: vec![0.0; TEILE * p],
            ein: [vec![0.0; 2 * p], vec![0.0; 2 * p]],
            x: vec![NULL; 2 * TEILE * bins],
            x_pos: 0,
            h: vec![NULL; MB_BAENDER * TEILE * bins],
            aktiv: [false; MB_BAENDER],
            aus: vec![0.0; MB_BAENDER * 2 * p],
            trocken: [vec![0.0; VERZ_TEILE * p], vec![0.0; VERZ_TEILE * p]],
            t_pos: 0,
            pos: 0,
        }
    }

    pub fn latenz(&self) -> usize {
        VERZ_TEILE * self.p
    }

    /// Bandfilter entwerfen (`None` = Band weg). Ohne Speicherreservierung; kostet eine
    /// Rücktransformation mit `16·P` Punkten und zehn Transformationen mit `2·P`.
    pub fn band_entwerfen(&mut self, band: usize, form: Option<&Bandform>) {
        let Some(form) = form else {
            self.aktiv[band] = false;
            return;
        };
        let (p, n) = (self.p, 16 * self.p);
        // Soll abtasten (reell und gerade: Phase 0)
        for i in 0..=n / 2 {
            let f = i as f64 * self.abtastrate / n as f64;
            let v = C { re: form.soll(f), im: 0.0 };
            self.entwurf[i] = v;
            if i > 0 && i < n / 2 {
                self.entwurf[n - i] = v;
            }
        }
        self.entwurf_rueck.process_with_scratch(&mut self.entwurf, &mut self.notiz);
        // um 5·P verschieben, Hann-Fenster über 0 … 10·P (an beiden Enden 0)
        let lang = TEILE * p;
        let mitte = lang / 2;
        for (i, h) in self.fir.iter_mut().enumerate() {
            let quelle = (i + n - mitte) % n;
            let fenster = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / lang as f64).cos();
            *h = self.entwurf[quelle].re / n as f64 * fenster;
        }
        let bins = p + 1;
        for t in 0..TEILE {
            for (i, a) in self.arbeit.iter_mut().enumerate() {
                *a = if i < p { C { re: self.fir[t * p + i], im: 0.0 } } else { NULL };
            }
            self.vor.process_with_scratch(&mut self.arbeit, &mut self.notiz);
            let ab = (band * TEILE + t) * bins;
            self.h[ab..ab + bins].copy_from_slice(&self.arbeit[..bins]);
        }
        self.aktiv[band] = true;
    }

    /// Betrag des entworfenen Bandfilters bei `f` Hz (für Tests und die Anzeige; nicht im
    /// Audio-Thread nötig).
    pub fn band_betrag(&self, band: usize, f: f64) -> f64 {
        if !self.aktiv[band] {
            return 0.0;
        }
        let (p, bins) = (self.p, self.p + 1);
        // Summe der Teilspektren mit ihrer Verzögerung, auf dem Raster der FFT ausgewertet
        let bin = (f / self.abtastrate * (2 * p) as f64).round().clamp(0.0, p as f64) as usize;
        let mut s = NULL;
        for t in 0..TEILE {
            let dreh = -std::f64::consts::TAU * bin as f64 * (t * p) as f64 / (2 * p) as f64;
            s += self.h[(band * TEILE + t) * bins + bin] * C::from_polar(1.0, dreh);
        }
        s.norm()
    }

    /// Ein Sample hinein. Liefert den um [`Faltung::latenz`] verzögerten Eingang; die
    /// Bandsignale desselben Zeitpunkts liest [`Faltung::band`].
    #[inline]
    pub fn schritt(&mut self, x: [f64; 2]) -> [f64; 2] {
        let p = self.p;
        if self.pos == p {
            self.block();
            self.pos = 0;
        }
        self.ein[0][p + self.pos] = x[0];
        self.ein[1][p + self.pos] = x[1];
        let alt = [self.trocken[0][self.t_pos], self.trocken[1][self.t_pos]];
        self.trocken[0][self.t_pos] = x[0];
        self.trocken[1][self.t_pos] = x[1];
        self.t_pos += 1;
        if self.t_pos == VERZ_TEILE * p {
            self.t_pos = 0;
        }
        self.pos += 1;
        alt
    }

    /// Signal von Band `band` zum Zeitpunkt des zuletzt gelieferten verzögerten Eingangs.
    #[inline]
    pub fn band(&self, band: usize) -> [f64; 2] {
        if !self.aktiv[band] {
            return [0.0; 2];
        }
        let i = self.pos - 1;
        let ab = band * 2 * self.p;
        [self.aus[ab + i], self.aus[ab + self.p + i]]
    }

    /// Einen vollen Block falten (Stereo `L + i·R` in einer komplexen Vorwärts- und je einer
    /// Rückwärts-FFT pro Band gepackt → halbiert die FFT-Zahl bei identischer 64-Bit-Genauigkeit).
    #[inline(never)]
    fn block(&mut self) {
        let (p, bins) = (self.p, self.p + 1);
        let n2 = 2 * p;
        self.x_pos = (self.x_pos + TEILE - 1) % TEILE;
        // 1. Gemeinsame Vorwärts-FFT: Dual-Mono (L == R) rein reell & bitgleich, sonst `L + i·R`
        let ab0 = self.x_pos * bins;
        let ab1 = (TEILE + self.x_pos) * bins;
        let mono_ein = self.ein[0] == self.ein[1];
        if mono_ein {
            for (a, &el) in self.arbeit.iter_mut().zip(&self.ein[0]) {
                *a = C { re: el, im: 0.0 };
            }
            self.vor.process_with_scratch(&mut self.arbeit, &mut self.notiz);
            self.x[ab0..ab0 + bins].copy_from_slice(&self.arbeit[..bins]);
            self.x[ab1..ab1 + bins].copy_from_slice(&self.arbeit[..bins]);
        } else {
            for ((a, &el), &er) in self.arbeit.iter_mut().zip(&self.ein[0]).zip(&self.ein[1]) {
                *a = C { re: el, im: er };
            }
            self.vor.process_with_scratch(&mut self.arbeit, &mut self.notiz);
            // DC (k = 0) und Nyquist (k = p) sind für reelle Signale rein reell
            self.x[ab0] = C { re: self.arbeit[0].re, im: 0.0 };
            self.x[ab1] = C { re: self.arbeit[0].im, im: 0.0 };
            self.x[ab0 + p] = C { re: self.arbeit[p].re, im: 0.0 };
            self.x[ab1 + p] = C { re: self.arbeit[p].im, im: 0.0 };
            for k in 1..p {
                let a = self.arbeit[k];
                let b = self.arbeit[n2 - k];
                self.x[ab0 + k] = C { re: 0.5 * (a.re + b.re), im: 0.5 * (a.im - b.im) };
                self.x[ab1 + k] = C { re: 0.5 * (a.im + b.im), im: 0.5 * (b.re - a.re) };
            }
        }
        self.ein[0].copy_within(p.., 0);
        self.ein[1].copy_within(p.., 0);

        // 2. Je aktives Band: Spektren L und R falten, eine IFFT (Dual-Mono rein reell, sonst `Y_L + i·Y_R`)
        let skala = 1.0 / n2 as f64;
        for band in 0..MB_BAENDER {
            if !self.aktiv[band] {
                continue;
            }
            self.arbeit[..bins].fill(NULL);
            self.arbeit_r[..bins].fill(NULL);
            for t in 0..TEILE {
                let teil = (self.x_pos + t) % TEILE;
                let xa0 = teil * bins;
                let xa1 = (TEILE + teil) * bins;
                let ha = (band * TEILE + t) * bins;
                let xs0 = &self.x[xa0..xa0 + bins];
                let xs1 = &self.x[xa1..xa1 + bins];
                let hs = &self.h[ha..ha + bins];
                for (((al, ar), (&x0, &x1)), &h) in self.arbeit[..bins].iter_mut().zip(self.arbeit_r.iter_mut()).zip(xs0.iter().zip(xs1.iter())).zip(hs) {
                    *al += x0 * h;
                    *ar += x1 * h;
                }
            }
            let ab_l = band * 2 * p;
            let (aus_l, aus_r) = self.aus[ab_l..ab_l + 2 * p].split_at_mut(p);
            if self.arbeit[..bins] == self.arbeit_r[..bins] {
                for k in 1..p {
                    self.arbeit[n2 - k] = self.arbeit[k].conj();
                }
                self.rueck.process_with_scratch(&mut self.arbeit, &mut self.notiz);
                for ((zl, zr), &a) in aus_l.iter_mut().zip(aus_r.iter_mut()).zip(&self.arbeit[p..]) {
                    let y = a.re * skala;
                    *zl = y;
                    *zr = y;
                }
            } else {
                // Y[k] = Y_L[k] + i·Y_R[k], Y[2p - k] = conj(Y_L[k]) + i·conj(Y_R[k])
                let l0 = self.arbeit[0];
                let r0 = self.arbeit_r[0];
                self.arbeit[0] = C { re: l0.re - r0.im, im: l0.im + r0.re };
                let lp = self.arbeit[p];
                let rp = self.arbeit_r[p];
                self.arbeit[p] = C { re: lp.re - rp.im, im: lp.im + rp.re };
                for k in 1..p {
                    let yl = self.arbeit[k];
                    let yr = self.arbeit_r[k];
                    self.arbeit[k] = C { re: yl.re - yr.im, im: yl.im + yr.re };
                    self.arbeit[n2 - k] = C { re: yl.re + yr.im, im: yr.re - yl.im };
                }
                self.rueck.process_with_scratch(&mut self.arbeit, &mut self.notiz);
                for ((zl, zr), &a) in aus_l.iter_mut().zip(aus_r.iter_mut()).zip(&self.arbeit[p..]) {
                    *zl = a.re * skala;
                    *zr = a.im * skala;
                }
            }
        }
    }

    pub fn zuruecksetzen(&mut self) {
        for c in 0..2 {
            self.ein[c].fill(0.0);
            self.trocken[c].fill(0.0);
        }
        self.x.fill(NULL);
        self.aus.fill(0.0);
        self.pos = 0;
        self.t_pos = 0;
        self.x_pos = 0;
    }

    /// Zustand auf exact 0 leeren, aber Blockposition `pos` behalten (für blockgrößen-invarianten Stille-Übergang).
    pub fn leise_leeren(&mut self) {
        for c in 0..2 {
            self.ein[c].fill(0.0);
            self.trocken[c].fill(0.0);
        }
        self.x.fill(NULL);
        self.aus.fill(0.0);
        self.t_pos = 0;
        self.x_pos = 0;
    }

    /// O(1)-Fortschritt der Blockposition `pos` über `n` stille Samples bei leeren Puffern (bitgleich).
    #[inline]
    pub fn vorruecken_stille(&mut self, n: usize) {
        if n == 0 {
            return;
        }
        let p = self.p;
        if self.pos + n <= p {
            self.pos += n;
        } else {
            self.pos = ((self.pos + n - 1) % p) + 1;
        }
    }

    pub fn teillaenge_p(&self) -> usize {
        self.p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn impulsantwort(f: &mut Faltung, band: usize, n: usize) -> Vec<f64> {
        f.zuruecksetzen();
        (0..n)
            .map(|i| {
                f.schritt([if i == 0 { 1.0 } else { 0.0 }, 0.0]);
                f.band(band)[0]
            })
            .collect()
    }

    fn betrag_bei(h: &[f64], f: f64, fs: f64, mitte: usize) -> (f64, f64) {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in h.iter().enumerate() {
            let w = std::f64::consts::TAU * f * (i as f64 - mitte as f64) / fs;
            re += v * w.cos();
            im -= v * w.sin();
        }
        ((re * re + im * im).sqrt(), im.atan2(re))
    }

    #[test]
    fn bandfilter_trifft_das_ziel_und_ist_linearphasig() {
        let fs = 48_000.0;
        let mut f = Faltung::neu(fs, teillaenge(fs));
        assert_eq!(f.latenz(), 3072);
        for (m_u, m_o) in [(4.0, 4.0), (1.0, 1.0), (2.0, 8.0), (8.0, 8.0), (2.5, 4.5)] {
            let form = Bandform { unten: Some((Kante { m: m_u }, 200.0)), oben: Some((Kante { m: m_o }, 2000.0)) };
            f.band_entwerfen(0, Some(&form));
            let h = impulsantwort(&mut f, 0, 8192);
            // vor dem Block nichts, symmetrisch um die Latenz
            for i in 1..2000 {
                assert!((h[3072 - i] - h[3072 + i]).abs() < 1e-12, "Symmetrie bei {i}");
            }
            for hz in [20.0, 100.0, 200.0, 400.0, 632.0, 1000.0, 2000.0, 5000.0, 20_000.0] {
                let (b, ph) = betrag_bei(&h, hz, fs, 3072);
                let soll = form.soll(hz);
                assert!((b - soll).abs() < 0.004, "Flanken {m_u}/{m_o} bei {hz} Hz: {b} statt {soll}");
                assert!(ph.abs() < 1e-6 || b < 1e-3, "Phase bei {hz} Hz: {ph}");
            }
        }
        // offene Kanten: nur Tiefpass-Gewicht bzw. reine Verzögerung
        f.band_entwerfen(1, Some(&Bandform { unten: None, oben: None }));
        let h = impulsantwort(&mut f, 1, 4096);
        assert!((h[3072] - 1.0).abs() < 1e-12 && h.iter().enumerate().all(|(i, v)| i == 3072 || v.abs() < 1e-12));
        // abgeschaltetes Band schweigt
        f.band_entwerfen(1, None);
        assert_eq!(f.band(1), [0.0; 2]);
    }

    #[test]
    fn trockener_weg_ist_um_die_latenz_verzoegert() {
        let mut f = Faltung::neu(96_000.0, teillaenge(96_000.0));
        assert_eq!(f.latenz(), 6144);
        for i in 0..20_000usize {
            let aus = f.schritt([i as f64, -(i as f64)]);
            if i >= 6144 {
                assert_eq!(aus, [(i - 6144) as f64, -((i - 6144) as f64)]);
            } else {
                assert_eq!(aus, [0.0; 2]);
            }
        }
    }

    #[test]
    fn nebeneinander_liegende_baender_ergaenzen_sich() {
        // geteilte Kante mit derselben Flanke: Summe der Gewichte 1 zwischen den Außenkanten
        let fs = 48_000.0;
        let mut f = Faltung::neu(fs, teillaenge(fs));
        let k = Kante { m: 4.0 };
        f.band_entwerfen(0, Some(&Bandform { unten: None, oben: Some((k, 1000.0)) }));
        f.band_entwerfen(1, Some(&Bandform { unten: Some((k, 1000.0)), oben: None }));
        let a = impulsantwort(&mut f, 0, 8192);
        let b = impulsantwort(&mut f, 1, 8192);
        for i in 0..8192 {
            let soll = if i == 3072 { 1.0 } else { 0.0 };
            assert!((a[i] + b[i] - soll).abs() < 1e-9, "bei {i}: {}", a[i] + b[i]);
        }
    }
}
