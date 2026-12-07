//! Gemeinsame Helfer für die Tests und die Messung des Kompressors (`tests/kompressor*.rs`,
//! `examples/messung_kompressor.rs`): Prüfling aufbauen, Testsignale, Pegel, Klirr.
#![allow(dead_code)]
use osynth_geraete::bausteine::denormal::Schutz;
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::{EigenGeraet, KompEinstellung, KompTyp};
use rustfft::{FftPlanner, num_complex::Complex};
use std::sync::Arc;

pub const SR: f64 = 48_000.0;
/// Länge der Spektren (Zweierpotenz); Testtöne liegen genau auf einer Linie
pub const N: usize = 65_536;

/// Ein Kompressor wie im Audio-Graphen: Modell, geteilter Zustand, Instanz.
pub struct Pruefling {
    pub modell: EigenGeraet,
    pub geteilt: Arc<Geteilt>,
    pub inst: Instanz,
    pub block: usize,
}

impl Pruefling {
    pub fn neu(e: &KompEinstellung) -> Pruefling {
        Pruefling::bei(e, SR)
    }

    pub fn bei(e: &KompEinstellung, abtastrate: f64) -> Pruefling {
        let modell = EigenGeraet::Kompressor(e.clone());
        let geteilt = Geteilt::neu(&modell);
        let inst = Instanz::neu(geteilt.clone(), abtastrate, 1024);
        Pruefling { modell, geteilt, inst, block: 256 }
    }

    pub fn einstellung(&self) -> &KompEinstellung {
        match &self.modell {
            EigenGeraet::Kompressor(k) => k,
            _ => unreachable!(),
        }
    }

    /// Parameter im Modell setzen und abgleichen (wie die Oberfläche)
    pub fn setzen(&mut self, id: u32, wert: f64) {
        self.modell.setzen(id, wert);
        self.geteilt.abgleichen(&self.modell);
    }

    /// Stereo rechnen, optional mit externer Sidechain; liefert die Ausgänge.
    pub fn lauf_stereo(&mut self, l: &[f32], r: &[f32], sc: Option<(&[f32], &[f32])>) -> (Vec<f32>, Vec<f32>) {
        let _schutz = Schutz::an();
        let (mut al, mut ar) = (l.to_vec(), r.to_vec());
        let mut pos = 0;
        while pos < al.len() {
            let ende = (pos + self.block).min(al.len());
            let seite = sc.map(|(a, b)| [&a[pos..ende], &b[pos..ende]]);
            self.inst.prozess(&mut al[pos..ende], &mut ar[pos..ende], seite);
            pos = ende;
        }
        (al, ar)
    }

    /// Mono (beide Kanäle gleich), liefert den linken Ausgang
    pub fn lauf(&mut self, x: &[f32]) -> Vec<f32> {
        self.lauf_stereo(x, x, None).0
    }
}

pub fn einstellung(typ: KompTyp) -> KompEinstellung {
    KompEinstellung { typ, ..Default::default() }
}

pub fn db(linear: f64) -> f64 {
    20.0 * linear.max(1.0e-20).log10()
}

pub fn linear(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// Frequenz der FFT-Linie `k` bei der Länge [`N`]
pub fn linie_hz(k: usize) -> f64 {
    k as f64 * SR / N as f64
}

/// Die ungerade FFT-Linie, die `hz` am nächsten liegt (ungerade: teilerfremd zu N, damit
/// Harmonische und Aliasing nie auf dieselbe Linie fallen wie ein Vielfaches der Blockrate)
pub fn linie_bei(hz: f64) -> usize {
    let k = (hz * N as f64 / SR).round() as usize;
    if k.is_multiple_of(2) { k + 1 } else { k }
}

/// Sinus mit Spitzenpegel `spitze_db` (dBFS), `n` Samples
pub fn sinus(hz: f64, spitze_db: f64, n: usize) -> Vec<f32> {
    sinus_bei(hz, spitze_db, n, SR)
}

pub fn sinus_bei(hz: f64, spitze_db: f64, n: usize, abtastrate: f64) -> Vec<f32> {
    let a = linear(spitze_db);
    (0..n).map(|i| (a * (std::f64::consts::TAU * hz * i as f64 / abtastrate).sin()) as f32).collect()
}

pub fn spitze(x: &[f32]) -> f64 {
    x.iter().fold(0.0f64, |a, v| a.max(v.abs() as f64))
}

pub fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

/// Amplitude des Anteils bei `hz` (Korrelation mit Sinus und Kosinus)
pub fn anteil(x: &[f32], hz: f64, abtastrate: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, v) in x.iter().enumerate() {
        let w = std::f64::consts::TAU * hz * i as f64 / abtastrate;
        re += *v as f64 * w.cos();
        im += *v as f64 * w.sin();
    }
    (re * re + im * im).sqrt() * 2.0 / x.len() as f64
}

/// Amplituden je FFT-Linie (ein Sinus mit Amplitude 1 auf einer Linie ergibt 1). Rechteckfenster:
/// nur für Signale, deren Anteile auf Linien liegen.
pub fn spektrum(x: &[f32]) -> Vec<f64> {
    let n = x.len();
    let mut puffer: Vec<Complex<f64>> = x.iter().map(|v| Complex::new(*v as f64, 0.0)).collect();
    FftPlanner::new().plan_fft_forward(n).process(&mut puffer);
    puffer[..n / 2].iter().map(|c| c.norm() * 2.0 / n as f64).collect()
}

/// Klirr eines Tons auf der FFT-Linie `k`.
#[derive(Clone, Debug)]
pub struct Klirr {
    /// Amplitude der Grundwelle
    pub grund: f64,
    /// Zweite bis zehnte Harmonische relativ zur Grundwelle (linear); 0, wo sie über der
    /// halben Abtastrate läge
    pub harmonische: [f64; 9],
    /// Summe aller Harmonischen unterhalb der halben Abtastrate, relativ (linear)
    pub thd: f64,
    /// alles, was weder Gleichanteil noch Grundwelle noch Harmonische ist (Aliasing,
    /// Modulationsprodukte, Rauschen), relativ zur Grundwelle (linear)
    pub fremd: f64,
    /// größte einzelne Fremdlinie relativ zur Grundwelle und ihre Frequenz
    pub fremd_spitze: (f64, f64),
}

impl Klirr {
    pub fn thd_db(&self) -> f64 {
        db(self.thd)
    }
    pub fn fremd_db(&self) -> f64 {
        db(self.fremd)
    }
    pub fn h_db(&self, ordnung: usize) -> f64 {
        db(self.harmonische[ordnung - 2])
    }
}

pub fn klirr(x: &[f32], k: usize) -> Klirr {
    klirr_bis(x, k, x.len() / 2)
}

/// Wie [`klirr`], wertet aber nur Linien unterhalb von `bis` aus (z. B. das hörbare Band)
pub fn klirr_bis(x: &[f32], k: usize, bis: usize) -> Klirr {
    let s = spektrum(x);
    let bis = bis.min(s.len());
    let grund = s[k];
    let mut harmonische = [0.0; 9];
    let (mut thd2, mut fremd2, mut fremd_spitze) = (0.0, 0.0, (0.0f64, 0.0));
    for (i, a) in s.iter().enumerate().take(bis).skip(1) {
        if i == k {
            continue;
        }
        if i % k == 0 {
            let ordnung = i / k;
            if (2..=10).contains(&ordnung) {
                harmonische[ordnung - 2] = a / grund;
            }
            thd2 += a * a;
        } else {
            fremd2 += a * a;
            if a / grund > fremd_spitze.0 {
                fremd_spitze = (a / grund, i as f64 * SR / x.len() as f64);
            }
        }
    }
    Klirr { grund, harmonische, thd: thd2.sqrt() / grund, fremd: fremd2.sqrt() / grund, fremd_spitze }
}

/// Faktor (Ausgang / Eingang) je Sample für ein Gleichsignal- oder Sprung-Testsignal, in dB
/// als Pegelminderung (positiv = leiser). Nur sinnvoll, wo der Eingang nicht 0 ist.
pub fn faktor_db(ein: &[f32], aus: &[f32]) -> Vec<f64> {
    ein.iter().zip(aus).map(|(e, a)| if e.abs() > 1.0e-9 { -db((*a as f64 / *e as f64).abs()) } else { 0.0 }).collect()
}

/// Gleichsignal mit Pegelstufen: `(pegel_db, dauer_s)` nacheinander
pub fn stufen(folge: &[(f64, f64)]) -> Vec<f32> {
    let mut x = Vec::new();
    for (pegel, dauer) in folge {
        x.extend(std::iter::repeat_n(linear(*pegel) as f32, (dauer * SR).round() as usize));
    }
    x
}

/// Erster Index ab `von`, an dem `kurve` den Wert `grenze` in Richtung `steigend` erreicht
pub fn erreicht(kurve: &[f64], von: usize, grenze: f64, steigend: bool) -> Option<usize> {
    kurve[von..].iter().position(|v| if steigend { *v >= grenze } else { *v <= grenze }).map(|i| i + von)
}

/// Einfacher, wiederholbarer Zufall in −1 … 1
pub struct Zufall(pub u64);

impl Zufall {
    pub fn naechster(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f64 / (1u64 << 31) as f64) - 1.0
    }
}

// ---------------------------------------------------------------------------
// Messungen (von den Tests mit Grenzwert geprüft, vom Messprogramm als Zahlen abgelegt)
// ---------------------------------------------------------------------------

use osynth_geraete::kompressor::{Schaltung, minderung_db};
use osynth_modell::Messart;

/// Misst der Typ mit diesen Einstellungen RMS?
pub fn misst_rms(e: &KompEinstellung) -> bool {
    Schaltung::von(e.typ).rms_s(e.messart == Messart::Rms).is_some()
}

/// Pegel am Detektor für einen Sinus mit dem Spitzenpegel `spitze_db` (RMS: −3,01 dB; Mischung
/// aus Spitze und RMS nach `Schaltung::spitze_anteil`; ohne Detektor-Voicing)
pub fn detektor_pegel(e: &KompEinstellung, spitze_db: f64) -> f64 {
    if misst_rms(e) {
        return spitze_db - 3.0103;
    }
    let a = Schaltung::von(e.typ).spitze_anteil;
    spitze_db + 10.0 * (a + 0.5 * (1.0 - a)).log10()
}

/// Spitzenpegel eines Sinus, bei dem die statische Kennlinie `gr_db` Pegelminderung ergibt
pub fn pegel_fuer_minderung(e: &KompEinstellung, gr_db: f64) -> f64 {
    let (mut unten, mut oben) = (-80.0, 40.0);
    for _ in 0..60 {
        let mitte = 0.5 * (unten + oben);
        if minderung_db(e, detektor_pegel(e, mitte)) < gr_db { unten = mitte } else { oben = mitte }
    }
    0.5 * (unten + oben)
}

/// Statische Kennlinie: Ausgangspegel (Grundwelle) eines eingeschwungenen 1-kHz-Sinus
pub fn kennlinie_messen(e: &KompEinstellung, spitze_db: f64) -> f64 {
    let k = linie_bei(1000.0);
    let x = sinus(linie_hz(k), spitze_db, 3 * N);
    let y = Pruefling::neu(e).lauf(&x);
    db(klirr(&y[2 * N..], k).grund)
}

/// Klirr eines eingeschwungenen Sinus nahe `hz` mit dem Spitzenpegel `spitze_db`
pub fn klirr_messen(e: &KompEinstellung, hz: f64, spitze_db: f64) -> Klirr {
    let k = linie_bei(hz);
    let x = sinus(linie_hz(k), spitze_db, 4 * N);
    let y = Pruefling::neu(e).lauf(&x);
    klirr(&y[3 * N..], k)
}

/// Verlauf der Pegelminderung bei einem Pegelsprung.
pub struct Sprung {
    /// Pegelminderung in dB je Sample (aus Ausgang / Eingang)
    pub gr: Vec<f64>,
    /// Sample, an dem der Pegel hochspringt bzw. wieder fällt
    pub hoch: usize,
    pub runter: usize,
    /// eingeschwungene Pegelminderung vor dem Zurückspringen
    pub gr_ende: f64,
    /// Zeit bis 63 % der Pegelminderung nach dem Sprung nach oben, ms
    pub attack_63: f64,
    /// Zeit von 10 % auf 90 %, ms
    pub attack_10_90: f64,
    /// Zeit, bis die Pegelminderung nach dem Sprung nach unten auf 37 % gefallen ist, ms
    pub release_63: f64,
    /// Zeit von 90 % auf 10 %, ms
    pub release_90_10: f64,
    /// größte Pegelminderung im Verlauf (Überschwingen, wenn größer als `gr_ende`)
    pub gr_max: f64,
}

/// Pegelsprung: ein Sinus (6 kHz = exakt 8 Samples je Periode bei 48 kHz) springt von
/// `unten_db` auf `oben_db`, bleibt `dauer_s` und springt zurück. Die Träger-Amplitude wird
/// über eine volle Periode (0,167 ms Auflösung) nach einer 2.-Ordnungs-Differenz abgelesen:
/// das unterdrückt Gleichanteil, Tiefton-Voicing-Ausklingen (> 115 dB) und alle Harmonischen
/// exakt, ohne Phasengang-Fehler.
pub fn sprung_messen(e: &KompEinstellung, unten_db: f64, oben_db: f64, dauer_s: f64, nachlauf_s: f64) -> Sprung {
    const PERIODE: usize = 12; // 4000 Hz exakt ganzzahlig bei 48 kHz (erstes volles Fenster bei hoch + 11 = 0,229 ms)
    let hz = SR / PERIODE as f64;
    let vorlauf = (0.3 * SR) as usize;
    let hoch = vorlauf;
    let runter = vorlauf + (dauer_s * SR) as usize;
    let n = runter + (nachlauf_s * SR) as usize;
    let (a0, a1) = (linear(unten_db), linear(oben_db));
    let x: Vec<f32> = (0..n)
        .map(|i| {
            let a = if i >= hoch && i < runter { a1 } else { a0 };
            (a * (std::f64::consts::TAU * hz * i as f64 / SR).sin()) as f32
        })
        .collect();
    let y = Pruefling::neu(e).lauf(&x);
    let mut gr = vec![0.0; n];
    let mut cos_t = [0.0f64; PERIODE];
    let mut sin_t = [0.0f64; PERIODE];
    for p in 0..PERIODE {
        let w = std::f64::consts::TAU * p as f64 / PERIODE as f64;
        cos_t[p] = w.cos();
        sin_t[p] = w.sin();
    }
    // Im Release (nach bis zu −83 dB Sprung) unterdrückt die 2.-Ordnungs-Differenz Tiefton-Voicing-
    // Ausklingen um > 115 dB; im Attack (lautes Signal) reicht direkte 1-Perioden-Quadratur.
    let d2_gain = 4.0 * (std::f64::consts::PI / PERIODE as f64).sin().powi(2);
    let mut letzter = 0.0;
    for i in 0..n {
        let a = if i >= hoch && i < runter { a1 } else { a0 };
        let im_release = i >= runter;
        let frisch = (i >= hoch && i + 1 < hoch + PERIODE) || (i >= runter && i < runter + 48);
        if !frisch && i >= PERIODE + 2 {
            let mut re = 0.0;
            let mut im = 0.0;
            let start = i + 1 - PERIODE;
            for j in 0..PERIODE {
                let idx = start + j;
                let s = if im_release {
                    y[idx] as f64 - 2.0 * y[idx - 1] as f64 + y[idx - 2] as f64
                } else {
                    y[idx] as f64
                };
                let p = idx % PERIODE;
                re += s * cos_t[p];
                im += s * sin_t[p];
            }
            let norm = if im_release { PERIODE as f64 * d2_gain } else { PERIODE as f64 };
            let amp = (re * re + im * im).sqrt() * 2.0 / norm;
            letzter = -db(amp / a);
        }
        gr[i] = letzter;
    }
    let mittel = |von: usize, bis: usize| gr[von..bis].iter().sum::<f64>() / (bis - von) as f64;
    let gr_ende = mittel(runter - (0.02 * SR) as usize, runter - 8);
    let gr_start = mittel(hoch - (0.02 * SR) as usize, hoch - 8);
    let ms = |i: Option<usize>, ab: usize| i.map(|i| (i - ab) as f64 / SR * 1000.0).unwrap_or(f64::NAN);
    let auf = |anteil: f64| erreicht(&gr, hoch, gr_start + anteil * (gr_ende - gr_start), true);
    let ruhe = mittel(n - (0.02 * SR) as usize, n - 1);
    let ab = |anteil: f64| erreicht(&gr, runter + 48, ruhe + anteil * (gr_ende - ruhe), false);
    Sprung {
        hoch,
        runter,
        gr_ende,
        attack_63: ms(auf(1.0 - (-1.0f64).exp()), hoch),
        attack_10_90: ms(auf(0.9), hoch) - ms(auf(0.1), hoch),
        release_63: ms(ab((-1.0f64).exp()), runter),
        release_90_10: ms(ab(0.1), runter) - ms(ab(0.9), runter),
        gr_max: gr[hoch..runter].iter().fold(0.0f64, |a, v| a.max(*v)),
        gr,
    }
}

/// Sind zwei Signale Bit für Bit gleich? Sonst der Pegel des Rests in dBFS (Spitze).
pub fn rest_db(a: &[f32], b: &[f32]) -> Option<f64> {
    if a.iter().zip(b).all(|(p, q)| p.to_bits() == q.to_bits()) {
        return None;
    }
    Some(db(a.iter().zip(b).fold(0.0f64, |m, (p, q)| m.max((*p as f64 - *q as f64).abs()))))
}

/// Musikähnliches Testsignal: tiefer Ton, Akkord und Schläge mit Rauschanteil, Spitze etwa
/// `spitze_db`.
pub fn musik(n: usize, spitze_db: f64) -> Vec<f32> {
    let mut z = Zufall(7);
    let a = linear(spitze_db);
    (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            let schlag = (t * 2.0).fract();
            let h = (-schlag * 18.0).exp();
            let ton = 0.35 * (std::f64::consts::TAU * 55.0 * t).sin() + 0.2 * (std::f64::consts::TAU * 220.0 * t).sin() + 0.15 * (std::f64::consts::TAU * 329.6 * t).sin();
            (a * (0.6 * ton + 0.4 * h * (0.7 * z.naechster() + 0.3 * (std::f64::consts::TAU * 180.0 * t).sin()))) as f32
        })
        .collect()
}
