//! Offline-Analyse für den OSYNTH Sampler (OSY-99): „Optimiert“-Import, Grundtonerkennung,
//! Stille abschneiden, Pegelangleichung, Loop-Suche, Nulldurchgang-Snap und Slice-Berechnung.
//!
//! Alles hier läuft außerhalb des Audio-Threads (beim Laden oder im Zahnrad-Menü).
//! Verfahren entsprechen den Annahmen `(A)` in `docs/sampler-recherche.md` Abschnitt 3.
use osynth_modell::{LoopModus, SliceArt, SliceRaster};
use rustfft::{Fft, FftPlanner, num_complex::Complex};
use std::cell::RefCell;
use std::sync::{Arc, OnceLock};

/// Ergebnis einer „Optimiert“-Analyse.
#[derive(Clone, Debug, PartialEq)]
pub struct OptimierungErgebnis {
    /// Normierter Sample-Start (0…1)
    pub start: f64,
    /// Normiertes Sample-Ende (0…1)
    pub ende: f64,
    /// Nicht-destruktive Lautstärke-Anhebung in dB (Spitze auf −1 dBFS, max +24 dB)
    pub sample_gain_db: f64,
    /// Erkannter Grundton (MIDI-Note, Cent-Abweichung −50…+50), `None` bei Perkussivem/Geräusch
    pub stimmung: Option<(u8, f64)>,
    /// Gefundener Loop (Modus, Start 0…1, Ende 0…1, Crossfade-Anteil), `None` bei kurzen One-Shots
    pub schleife: Option<(LoopModus, f64, f64, f64)>,
}

/// Führt alle vier Schritte von „Optimiert“ aus: Stille abschneiden, Pegel angleichen,
/// Stimmung erkennen und (bei gehaltenem Klang) Loop-Punkte suchen.
pub fn optimieren(l: &[f32], r: &[f32], sr: u32) -> OptimierungErgebnis {
    let (start, ende) = stille_abschneiden(l, r, sr);
    let sample_gain_db = pegel_optimieren(l, r);
    let stimmung = tonhoehe_erkennen(l, r, sr, start, ende);
    let schleife = loop_suchen(l, r, sr, start, ende).map(|(a, b, xf)| (LoopModus::Vorwaerts, a, b, xf));
    OptimierungErgebnis { start, ende, sample_gain_db, stimmung, schleife }
}

#[inline]
fn mono_wert(l: &[f32], r: &[f32], i: usize) -> f32 {
    let a = l.get(i).copied().unwrap_or(0.0);
    let b = r.get(i).copied().unwrap_or(a);
    let a = if a.is_finite() { a } else { 0.0 };
    let b = if b.is_finite() { b } else { 0.0 };
    0.5 * (a + b)
}

#[inline]
fn spitze_bei(l: &[f32], r: &[f32], i: usize) -> f32 {
    let a = l.get(i).copied().unwrap_or(0.0).abs();
    let b = r.get(i).copied().unwrap_or(0.0).abs();
    let a = if a.is_finite() { a } else { 0.0 };
    let b = if b.is_finite() { b } else { 0.0 };
    a.max(b)
}

/// Stille am Anfang und Ende abschneiden (`−60 dBFS`), Start auf Nulldurchgang gerastet.
pub fn stille_abschneiden(l: &[f32], r: &[f32], sr: u32) -> (f64, f64) {
    let n = l.len().max(r.len());
    if n < 16 {
        return (0.0, 1.0);
    }
    let schwelle = 1e-3f32; // −60 dBFS (A)
    let vorlauf = ((sr as f64 * 0.0005) as usize).max(1);
    let nachlauf = ((sr as f64 * 0.005) as usize).max(1);

    let erster = (0..n).find(|&i| spitze_bei(l, r, i) >= schwelle);
    let letzter = (0..n).rev().find(|&i| spitze_bei(l, r, i) >= schwelle);
    let (Some(a), Some(b)) = (erster, letzter) else {
        return (0.0, 1.0);
    };
    let start_f = nulldurchgang_suchen(l, r, a.saturating_sub(vorlauf), vorlauf * 4);
    let ende_f = (b + nachlauf).min(n);
    if ende_f <= start_f + 4 {
        return (0.0, 1.0);
    }
    (start_f as f64 / n as f64, ende_f as f64 / n as f64)
}

/// Nicht-destruktive Spitzen-Normalisierung auf −1,0 dBFS (höchstens +24 dB, mind. −24 dB).
pub fn pegel_optimieren(l: &[f32], r: &[f32]) -> f64 {
    let n = l.len().max(r.len());
    let mut sp = 0.0f32;
    for i in 0..n {
        sp = sp.max(spitze_bei(l, r, i));
    }
    if sp < 1e-5 {
        return 0.0;
    }
    let ziel = 10.0f64.powf(-1.0 / 20.0); // −1 dBFS (A)
    (20.0 * (ziel / sp as f64).log10()).clamp(-24.0, 24.0)
}

/// Nächstgelegener Nulldurchgang um `frame` innerhalb von ±`max_such` Frames.
pub fn nulldurchgang_suchen(l: &[f32], r: &[f32], frame: usize, max_such: usize) -> usize {
    let n = l.len().max(r.len());
    if n < 2 {
        return 0;
    }
    let c = frame.min(n - 1);
    let mut best = c;
    let mut best_dist = usize::MAX;
    let lo = c.saturating_sub(max_such).max(1);
    let hi = (c + max_such).min(n - 1);
    for i in lo..=hi {
        let a = mono_wert(l, r, i - 1);
        let b = mono_wert(l, r, i);
        if (a <= 0.0 && b >= 0.0) || (a >= 0.0 && b <= 0.0) {
            let d = i.abs_diff(c);
            if d < best_dist {
                best_dist = d;
                best = i;
            }
        }
    }
    best
}

/// YIN-Grundtonerkennung (CMNDF + Parabel-Interpolation) im Bereich 40…2000 Hz (A).
/// Liefert `Some((midi_note, cent))` nur bei eindeutiger Periodizität (YIN-Schwelle < 0,20).
pub fn tonhoehe_erkennen(l: &[f32], r: &[f32], sr: u32, start_norm: f64, ende_norm: f64) -> Option<(u8, f64)> {
    let n = l.len().max(r.len());
    let sr_f = sr.max(8000) as f64;
    let a = ((start_norm.clamp(0.0, 1.0) * n as f64) as usize).min(n);
    let b = ((ende_norm.clamp(0.0, 1.0) * n as f64) as usize).min(n);
    if b <= a {
        return None;
    }
    let laenge = b - a;
    // Einschwingen (erste 15 ms, aber max 15 % der Länge) überspringen
    let ueberspringen = ((sr_f * 0.015) as usize).min(laenge / 6);
    let fenster_start = a + ueberspringen;
    let tau_min = (sr_f / 2000.0).floor().max(8.0) as usize;
    let tau_max = (sr_f / 40.0).ceil() as usize;
    let w = (tau_max + 256).min(2048);
    if fenster_start + w + tau_max >= b {
        // Kurzes Sample: kleineres Fenster ab `a` probieren
        let verfuegbar = b.saturating_sub(a);
        if verfuegbar < tau_min * 4 {
            return None;
        }
        let tau_max_k = (verfuegbar / 2).min(tau_max);
        let w_k = verfuegbar - tau_max_k;
        return yin_fenster(l, r, a, w_k, tau_min, tau_max_k, sr_f);
    }
    // Bis zu 3 Fenster über den Kernbereich mitteln / bestes wählen (Puffer thread-lokal wiederverwendet,
    // und die 2. FFT der ersten beiden Fenster wird in eine einzige komplexe FFT gepackt!).
    let schritt = ((b - fenster_start - w - tau_max) / 3).max(1);
    let mut starts = [0usize; 3];
    let mut n_fenster = 0usize;
    for k in 0..3 {
        let pos = fenster_start + k * schritt;
        if pos + w + tau_max > b {
            break;
        }
        starts[n_fenster] = pos;
        n_fenster += 1;
    }
    if n_fenster == 0 {
        return None;
    }
    let beste = YIN_ARBEIT.with(|cell| {
        let mut arbeit = cell.borrow_mut();
        yin_fenster_mehrfach(l, r, &starts[..n_fenster], w, tau_min, tau_max, sr_f, &mut arbeit)
    });
    let (_, hz) = beste?;
    hz_zu_midi_cent(hz)
}

fn yin_fenster(l: &[f32], r: &[f32], start: usize, w: usize, tau_min: usize, tau_max: usize, sr: f64) -> Option<(u8, f64)> {
    let (_, hz) = YIN_ARBEIT.with(|cell| {
        let mut arbeit = cell.borrow_mut();
        yin_fenster_roh(l, r, start, w, tau_min, tau_max, sr, &mut arbeit)
    })?;
    hz_zu_midi_cent(hz)
}

/// Thread-lokal wiederverwendete Arbeitspuffer für Offline-YIN (spart wiederholte Groß-Allokationen).
#[derive(Default)]
struct YinArbeit {
    x: Vec<f64>,
    pref: Vec<f64>,
    pref2: Vec<f64>,
    d: Vec<f64>,
    cmnd: Vec<f64>,
    fft_buf: Vec<Complex<f64>>,
    fft_buf2: Vec<Complex<f64>>,
    fft_scratch: Vec<Complex<f64>>,
}

thread_local! {
    static YIN_ARBEIT: RefCell<YinArbeit> = RefCell::new(YinArbeit::default());
}

/// Feste Auswahl glatter `2^a * 3^b`-FFT-Längen (bis zu 44 % kleiner als nächste Zweierpotenz,
/// z. B. 3072 statt 4096 bei 48 kHz und 4608 statt 8192 bei 96 kHz; `rustfft` nutzt schnelle Radix-2/3-Kerne).
const YIN_FFT_GROESSEN: [usize; 14] = [
    256, 384, 512, 768, 1024, 1536, 2048, 3072, 4096, 4608, 6144, 8192, 12288, 16384,
];

#[inline]
fn yin_fft_laenge(min_n: usize) -> usize {
    for &g in &YIN_FFT_GROESSEN {
        if g >= min_n {
            return g;
        }
    }
    min_n.next_power_of_two()
}

/// Gecachter Vorwärts-FFT-Plan für glatte `2^a * 3^b`-Längen (thread-sicher, einmalig geplant).
fn yin_fft_plan(n_fft: usize) -> Arc<dyn Fft<f64>> {
    static PLAENE: [OnceLock<Arc<dyn Fft<f64>>>; YIN_FFT_GROESSEN.len()] = [const { OnceLock::new() }; YIN_FFT_GROESSEN.len()];
    if let Some(idx) = YIN_FFT_GROESSEN.iter().position(|&g| g == n_fft) {
        PLAENE[idx]
            .get_or_init(|| FftPlanner::<f64>::new().plan_fft_forward(n_fft))
            .clone()
    } else {
        FftPlanner::<f64>::new().plan_fft_forward(n_fft)
    }
}

/// Entpackt `Z = FFT(a + i·b)` in-place zu `C[m] = A[m] · B[m]*`.
#[inline]
fn yin_spektrum_kreuzleistung(fft_buf: &mut [Complex<f64>]) {
    let n_fft = fft_buf.len();
    let half = n_fft / 2;
    let z0 = fft_buf[0];
    fft_buf[0] = Complex::new(z0.re * z0.im, 0.0);
    let zh = fft_buf[half];
    fft_buf[half] = Complex::new(zh.re * zh.im, 0.0);
    for m in 1..half {
        let q = n_fft - m;
        let p = fft_buf[m];
        let r = fft_buf[q];
        let a_re = 0.5 * (p.re + r.re);
        let a_im = 0.5 * (p.im - r.im);
        let b_re = 0.5 * (p.im + r.im);
        let b_im = 0.5 * (r.re - p.re);
        let c_re = a_re * b_re + a_im * b_im;
        let c_im = a_im * b_re - a_re * b_im;
        fft_buf[m] = Complex::new(c_re, c_im);
        fft_buf[q] = Complex::new(c_re, -c_im);
    }
}

/// Berechnet die exakte YIN-Differenzfunktion `d[tau] = sum_{j=0}^{w-1} (x[j] - x[j+tau])^2`
/// für `tau = 1..=tau_max` in O(N log N) mittels Präfix-Energie + 2 gepackten reellen FFTs:
/// `d(tau) = E(0) + E(tau) - 2·r(tau)`. Mathematisch identisch zur Direktsumme (< 1e-10).
fn yin_differenz_berechnen(x: &[f64], pref: &[f64], w: usize, tau_max: usize, d: &mut Vec<f64>, fft_buf: &mut Vec<Complex<f64>>, fft_scratch: &mut Vec<Complex<f64>>) {
    d.clear();
    d.resize(tau_max + 1, 0.0);

    // Für sehr kleine Fenster ist die Direktsumme schneller als eine FFT
    if tau_max * w < 4096 {
        for tau in 1..=tau_max {
            let mut s = 0.0;
            for j in 0..w {
                let diff = x[j] - x[j + tau];
                s += diff * diff;
            }
            d[tau] = s;
        }
        return;
    }

    let n_fft = yin_fft_laenge(w + tau_max);
    let plan = yin_fft_plan(n_fft);
    fft_buf.resize(n_fft, Complex::new(0.0, 0.0));
    let scratch_len = plan.get_inplace_scratch_len();
    if fft_scratch.len() < scratch_len {
        fft_scratch.resize(scratch_len, Complex::new(0.0, 0.0));
    }

    let b_len = w + tau_max;
    for j in 0..w {
        fft_buf[j] = Complex::new(x[j], x[j]);
    }
    for j in w..b_len {
        fft_buf[j] = Complex::new(0.0, x[j]);
    }
    fft_buf[b_len..n_fft].fill(Complex::new(0.0, 0.0));

    plan.process_with_scratch(&mut fft_buf[..n_fft], &mut fft_scratch[..scratch_len]);
    yin_spektrum_kreuzleistung(&mut fft_buf[..n_fft]);
    plan.process_with_scratch(&mut fft_buf[..n_fft], &mut fft_scratch[..scratch_len]);

    let inv_n = 1.0 / n_fft as f64;
    let e0 = pref[w];
    for tau in 1..=tau_max {
        let e_tau = pref[w + tau] - pref[tau];
        let r_tau = fft_buf[tau].re * inv_n;
        d[tau] = (e0 + e_tau - 2.0 * r_tau).max(0.0);
    }
}

/// Extrahiert Mono-Ausschnitt & kumulative Energie-Präfixsumme; liefert `false` bei Stille.
fn yin_ausschnitt_laden(l: &[f32], r: &[f32], start: usize, gesamt: usize, x: &mut Vec<f64>, pref: &mut Vec<f64>) -> bool {
    x.clear();
    x.reserve(gesamt);
    pref.clear();
    pref.reserve(gesamt + 1);
    pref.push(0.0);
    let mut energie = 0.0f64;
    if start + gesamt <= l.len() && l.len() == r.len() && l.as_ptr() == r.as_ptr() {
        for &raw in &l[start..start + gesamt] {
            let v = if raw.is_finite() { raw as f64 } else { 0.0 };
            energie += v * v;
            x.push(v);
            pref.push(energie);
        }
    } else if start + gesamt <= l.len() && start + gesamt <= r.len() {
        let sl = &l[start..start + gesamt];
        let sr_s = &r[start..start + gesamt];
        for i in 0..gesamt {
            let a = if sl[i].is_finite() { sl[i] } else { 0.0 };
            let b = if sr_s[i].is_finite() { sr_s[i] } else { 0.0 };
            let v = (0.5 * (a + b)) as f64;
            energie += v * v;
            x.push(v);
            pref.push(energie);
        }
    } else {
        for i in 0..gesamt {
            let v = mono_wert(l, r, start + i) as f64;
            energie += v * v;
            x.push(v);
            pref.push(energie);
        }
    }
    energie / (gesamt as f64) >= 1e-8
}

/// Berechnet CMNDF + parabolische Interpolation aus fertigem `d[1..=tau_max]`.
fn yin_auswerten_d(d: &[f64], cmnd: &mut Vec<f64>, tau_min: usize, tau_max: usize, sr: f64) -> Option<(f64, f64)> {
    cmnd.clear();
    cmnd.resize(tau_max + 1, 1.0);
    let mut lauf = 0.0;
    for tau in 1..=tau_max {
        lauf += d[tau];
        cmnd[tau] = if lauf > 1e-18 { d[tau] * tau as f64 / lauf } else { 1.0 };
    }
    let schwelle = 0.20;
    let mut best_tau = None;
    let mut t = tau_min;
    while t < tau_max {
        if cmnd[t] < schwelle {
            while t + 1 < tau_max && cmnd[t + 1] < cmnd[t] {
                t += 1;
            }
            best_tau = Some(t);
            break;
        }
        t += 1;
    }
    let tau = best_tau?;
    let guete = cmnd[tau];
    let genau = if tau > 1 && tau < tau_max {
        let s0 = cmnd[tau - 1];
        let s1 = cmnd[tau];
        let s2 = cmnd[tau + 1];
        let nenner = 2.0 * (s0 - 2.0 * s1 + s2);
        if nenner.abs() > 1e-12 { tau as f64 + (s0 - s2) / nenner } else { tau as f64 }
    } else {
        tau as f64
    };
    if genau <= 0.0 { None } else { Some((guete, sr / genau)) }
}

/// Wertet 1–3 YIN-Fenster gleicher Größe aus und packt die 2. FFT zweier Fenster zusammen
/// (`FFT(C0 + i·C1) = r0 + i·r1` — 5 statt 6 FFTs für 3 Fenster, mathematisch exakt!).
fn yin_fenster_mehrfach(
    l: &[f32],
    r: &[f32],
    starts: &[usize],
    w: usize,
    tau_min: usize,
    tau_max: usize,
    sr: f64,
    arbeit: &mut YinArbeit,
) -> Option<(f64, f64)> {
    if tau_max <= tau_min + 2 || w < 32 {
        return None;
    }
    if starts.len() == 1 || tau_max * w < 4096 {
        let mut beste: Option<(f64, f64)> = None;
        for &st in starts {
            if let Some((g, hz)) = yin_fenster_roh(l, r, st, w, tau_min, tau_max, sr, arbeit) {
                if beste.is_none_or(|(bg, _)| g < bg) {
                    beste = Some((g, hz));
                }
            }
        }
        return beste;
    }

    let gesamt = w + tau_max + 1;
    let b_len = w + tau_max;
    let n_fft = yin_fft_laenge(b_len);
    let plan = yin_fft_plan(n_fft);
    let scratch_len = plan.get_inplace_scratch_len();
    if arbeit.fft_scratch.len() < scratch_len {
        arbeit.fft_scratch.resize(scratch_len, Complex::new(0.0, 0.0));
    }
    arbeit.fft_buf.resize(n_fft, Complex::new(0.0, 0.0));
    arbeit.fft_buf2.resize(n_fft, Complex::new(0.0, 0.0));
    arbeit.d.resize(tau_max + 1, 0.0);

    let inv_n = 1.0 / n_fft as f64;
    let mut beste: Option<(f64, f64)> = None;
    let mut idx = 0usize;
    while idx < starts.len() {
        // Versuche ein Paar aktiver Fenster zu bündeln (2 Vorwärts-FFTs + 1 gemeinsame Rück-FFT = 3 statt 4)
        let ok0 = yin_ausschnitt_laden(l, r, starts[idx], gesamt, &mut arbeit.x, &mut arbeit.pref);
        if !ok0 {
            idx += 1;
            continue;
        }
        for j in 0..w {
            arbeit.fft_buf[j] = Complex::new(arbeit.x[j], arbeit.x[j]);
        }
        for j in w..b_len {
            arbeit.fft_buf[j] = Complex::new(0.0, arbeit.x[j]);
        }
        arbeit.fft_buf[b_len..n_fft].fill(Complex::new(0.0, 0.0));
        plan.process_with_scratch(&mut arbeit.fft_buf[..n_fft], &mut arbeit.fft_scratch[..scratch_len]);
        yin_spektrum_kreuzleistung(&mut arbeit.fft_buf[..n_fft]);

        if idx + 1 < starts.len() && yin_ausschnitt_laden(l, r, starts[idx + 1], gesamt, &mut arbeit.x, &mut arbeit.pref2) {
            for j in 0..w {
                arbeit.fft_buf2[j] = Complex::new(arbeit.x[j], arbeit.x[j]);
            }
            for j in w..b_len {
                arbeit.fft_buf2[j] = Complex::new(0.0, arbeit.x[j]);
            }
            arbeit.fft_buf2[b_len..n_fft].fill(Complex::new(0.0, 0.0));
            plan.process_with_scratch(&mut arbeit.fft_buf2[..n_fft], &mut arbeit.fft_scratch[..scratch_len]);
            yin_spektrum_kreuzleistung(&mut arbeit.fft_buf2[..n_fft]);

            // C0 + i * C1 -> nach FFT: Re = N * r0, Im = N * r1 (beide Kreuzkorrelationen sind rein reell!)
            for m in 0..n_fft {
                let c0 = arbeit.fft_buf[m];
                let c1 = arbeit.fft_buf2[m];
                arbeit.fft_buf[m] = Complex::new(c0.re - c1.im, c0.im + c1.re);
            }
            plan.process_with_scratch(&mut arbeit.fft_buf[..n_fft], &mut arbeit.fft_scratch[..scratch_len]);

            let e0_a = arbeit.pref[w];
            for tau in 1..=tau_max {
                let e_tau = arbeit.pref[w + tau] - arbeit.pref[tau];
                arbeit.d[tau] = (e0_a + e_tau - 2.0 * (arbeit.fft_buf[tau].re * inv_n)).max(0.0);
            }
            if let Some((g, hz)) = yin_auswerten_d(&arbeit.d, &mut arbeit.cmnd, tau_min, tau_max, sr) {
                if beste.is_none_or(|(bg, _)| g < bg) {
                    beste = Some((g, hz));
                }
            }

            let e0_b = arbeit.pref2[w];
            for tau in 1..=tau_max {
                let e_tau = arbeit.pref2[w + tau] - arbeit.pref2[tau];
                arbeit.d[tau] = (e0_b + e_tau - 2.0 * (arbeit.fft_buf[tau].im * inv_n)).max(0.0);
            }
            if let Some((g, hz)) = yin_auswerten_d(&arbeit.d, &mut arbeit.cmnd, tau_min, tau_max, sr) {
                if beste.is_none_or(|(bg, _)| g < bg) {
                    beste = Some((g, hz));
                }
            }
            idx += 2;
        } else {
            plan.process_with_scratch(&mut arbeit.fft_buf[..n_fft], &mut arbeit.fft_scratch[..scratch_len]);
            let e0_a = arbeit.pref[w];
            for tau in 1..=tau_max {
                let e_tau = arbeit.pref[w + tau] - arbeit.pref[tau];
                arbeit.d[tau] = (e0_a + e_tau - 2.0 * (arbeit.fft_buf[tau].re * inv_n)).max(0.0);
            }
            if let Some((g, hz)) = yin_auswerten_d(&arbeit.d, &mut arbeit.cmnd, tau_min, tau_max, sr) {
                if beste.is_none_or(|(bg, _)| g < bg) {
                    beste = Some((g, hz));
                }
            }
            idx += 1;
        }
    }
    beste
}

fn yin_fenster_roh(
    l: &[f32],
    r: &[f32],
    start: usize,
    w: usize,
    tau_min: usize,
    tau_max: usize,
    sr: f64,
    arbeit: &mut YinArbeit,
) -> Option<(f64, f64)> {
    if tau_max <= tau_min + 2 || w < 32 {
        return None;
    }
    let gesamt = w + tau_max + 1;
    if !yin_ausschnitt_laden(l, r, start, gesamt, &mut arbeit.x, &mut arbeit.pref) {
        return None;
    }
    yin_differenz_berechnen(&arbeit.x, &arbeit.pref, w, tau_max, &mut arbeit.d, &mut arbeit.fft_buf, &mut arbeit.fft_scratch);
    yin_auswerten_d(&arbeit.d, &mut arbeit.cmnd, tau_min, tau_max, sr)
}

fn hz_zu_midi_cent(hz: f64) -> Option<(u8, f64)> {
    if !(20.0..=5000.0).contains(&hz) {
        return None;
    }
    let midi_f = 69.0 + 12.0 * (hz / 440.0).log2();
    let midi = midi_f.round();
    if !(0.0..=127.0).contains(&midi) {
        return None;
    }
    let cent = ((midi_f - midi) * 100.0).clamp(-50.0, 50.0);
    Some((midi as u8, cent))
}

/// Sucht im stationären Teil eines gehaltenen Samples nahtlose Loop-Punkte (steigender
/// Nulldurchgang + höchste Kreuzkorrelation). Kurze perkussive Samples ergeben `None`.
pub fn loop_suchen(l: &[f32], r: &[f32], sr: u32, start_norm: f64, ende_norm: f64) -> Option<(f64, f64, f64)> {
    let n = l.len().max(r.len());
    let sr_f = sr.max(8000) as f64;
    let a = ((start_norm.clamp(0.0, 1.0) * n as f64) as usize).min(n);
    let b = ((ende_norm.clamp(0.0, 1.0) * n as f64) as usize).min(n);
    let laenge = b.saturating_sub(a);
    // Mindestens 0,4 s Nutzlänge für einen automatischen Loop
    if laenge < (sr_f * 0.4) as usize {
        return None;
    }
    // Sustain-Prüfung: hinteres Drittel muss noch signifikante Energie haben (> Peak − 24 dB)
    let mut peak = 0.0f32;
    for i in a..b {
        peak = peak.max(spitze_bei(l, r, i));
    }
    if peak < 1e-4 {
        return None;
    }
    let drittel_a = a + (laenge * 2) / 3;
    let mut rms2 = 0.0f64;
    let cnt = (b - drittel_a).max(1);
    for i in drittel_a..b {
        let v = mono_wert(l, r, i) as f64;
        rms2 += v * v;
    }
    let tail_rms = (rms2 / cnt as f64).sqrt();
    if tail_rms < peak as f64 * 0.06 {
        return None; // perkussiver Ausklang -> kein automatischer Loop
    }

    // Loop-Start bei ~30 % auf steigendem Nulldurchgang
    let ls_ziel = a + (laenge * 3) / 10;
    let mut ls = ls_ziel;
    let such_start = (sr_f * 0.03) as usize;
    for d in 0..such_start.min(ls_ziel.saturating_sub(a + 2)) {
        let i = ls_ziel + d;
        if i > 0 && i < b && mono_wert(l, r, i - 1) <= 0.0 && mono_wert(l, r, i) > 0.0 {
            ls = i;
            break;
        }
    }
    // Loop-Ende zwischen 65 % und 90 %: steigender Nulldurchgang mit bester Korrelation über 64 Samples
    let le_min = (a + (laenge * 65) / 100).max(ls + (sr_f * 0.08) as usize);
    let le_max = (a + (laenge * 90) / 100).min(b.saturating_sub(128));
    if le_max <= le_min {
        return None;
    }
    let k_len = 64usize;
    let mut best_le = le_min;
    let mut best_score = f64::NEG_INFINITY;
    let mut ls_norm = 0.0f64;
    for k in 0..k_len {
        let v = mono_wert(l, r, ls + k) as f64;
        ls_norm += v * v;
    }
    let ls_norm = ls_norm.sqrt().max(1e-9);
    // Max 200 Kandidaten prüfen (schnell auch bei langen Samples)
    let schritt = ((le_max - le_min) / 2000).max(1);
    let mut i = le_min;
    while i < le_max {
        if mono_wert(l, r, i - 1) <= 0.0 && mono_wert(l, r, i) > 0.0 {
            let mut dot = 0.0;
            let mut en = 0.0;
            for k in 0..k_len {
                let va = mono_wert(l, r, ls + k) as f64;
                let vb = mono_wert(l, r, i + k) as f64;
                dot += va * vb;
                en += vb * vb;
            }
            let corr = dot / (ls_norm * en.sqrt().max(1e-9));
            if corr > best_score {
                best_score = corr;
                best_le = i;
            }
            i += 16; // nächsten Zyklus anpeilen
        } else {
            i += schritt;
        }
    }
    let xf_frames = (sr_f * 0.015).min((best_le - ls) as f64 * 0.25);
    let xfade = (xf_frames / (best_le - ls).max(1) as f64).clamp(0.005, 0.25);
    Some((ls as f64 / n as f64, best_le as f64 / n as f64, xfade))
}

/// Tempo aus der Länge eines Loops ableiten: sucht eine Zweierpotenz-Taktzahl (½, 1, 2, 4, 8, 16),
/// deren Tempo am nächsten am `projekt_bpm` (Bereich 60…190 BPM) liegt.
pub fn tempo_aus_loop_laenge(dauer_s: f64, projekt_bpm: f64) -> f64 {
    if !(dauer_s.is_finite() && dauer_s > 0.05) {
        return projekt_bpm.clamp(40.0, 240.0);
    }
    let ziel = if projekt_bpm.is_finite() && projekt_bpm > 20.0 { projekt_bpm } else { 120.0 };
    let mut best = 120.0;
    let mut best_abstand = f64::INFINITY;
    for &schlaege in &[1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0] {
        let bpm = 60.0 * schlaege / dauer_s;
        if (55.0..=200.0).contains(&bpm) {
            let abstand = (bpm - ziel).abs();
            if abstand < best_abstand {
                best_abstand = abstand;
                best = bpm;
            }
        }
    }
    (best * 10.0).round() / 10.0
}

/// Berechnet aufsteigende Slice-Positionen (normiert 0…1) innerhalb `[start, ende]`.
/// `transienten`: erkannte Flex-Transienten als `(normierte_position, staerke 0…1)`.
pub fn slices_berechnen(
    art: SliceArt,
    start: f64,
    ende: f64,
    dauer_s: f64,
    bpm: f64,
    empfindlichkeit: f64,
    raster: SliceRaster,
    anzahl: u8,
    transienten: &[(f64, f32)],
    manuell: &[f64],
) -> Vec<f64> {
    let a = start.clamp(0.0, 0.999);
    let b = ende.clamp(a + 1e-4, 1.0);
    let mut pos: Vec<f64> = Vec::new();
    match art {
        SliceArt::Gleich => {
            let n = (anzahl as usize).clamp(2, 64);
            for i in 0..n {
                pos.push(a + (b - a) * (i as f64 / n as f64));
            }
        }
        SliceArt::Raster => {
            let bpm = if bpm.is_finite() && bpm > 20.0 { bpm } else { 120.0 };
            let schritt_s = raster.schlaege() * 60.0 / bpm;
            let schritt_n = if dauer_s > 1e-4 { schritt_s / dauer_s } else { 0.125 };
            let mut x = a;
            while x < b - 1e-4 && pos.len() < 128 {
                pos.push(x);
                x += schritt_n.max(1e-3);
            }
        }
        SliceArt::Transienten => {
            pos.push(a);
            // Höhere Empfindlichkeit -> niedrigere Stärkeschwelle -> mehr Slices
            let schwelle = (1.0 - empfindlichkeit.clamp(0.0, 1.0)).powf(1.5) as f32 * 0.85;
            for &(p, staerke) in transienten {
                if p > a + 0.005 && p < b - 0.005 && staerke >= schwelle {
                    pos.push(p);
                }
            }
        }
        SliceArt::Manuell => {
            if manuell.is_empty() {
                pos.push(a);
            } else {
                for &p in manuell {
                    if p >= a && p < b {
                        pos.push(p);
                    }
                }
                if pos.is_empty() {
                    pos.push(a);
                }
            }
        }
    }
    pos.sort_by(|x, y| x.total_cmp(y));
    pos.dedup_by(|x, y| (*x - *y).abs() < 1e-5);
    pos.truncate(128);
    pos
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn yin_erkennt_440_hz_und_c3() {
        let sr = 48_000u32;
        // A4 = 440 Hz = MIDI 69
        let a4: Vec<f32> = (0..sr as usize).map(|i| (TAU * 440.0 * i as f64 / sr as f64).sin() as f32 * 0.5).collect();
        let (midi, cent) = tonhoehe_erkennen(&a4, &a4, sr, 0.0, 1.0).expect("A4 erkannt");
        assert_eq!(midi, 69);
        assert!(cent.abs() < 2.0, "Cent-Abweichung zu groß: {cent}");

        // C3 = MIDI 60 = 261,6256 Hz (+15 Cent verstimmt)
        let f = 261.625565 * 2.0f64.powf(15.0 / 1200.0);
        let c3: Vec<f32> = (0..sr as usize).map(|i| (TAU * f * i as f64 / sr as f64).sin() as f32 * 0.5).collect();
        let (midi, cent) = tonhoehe_erkennen(&c3, &c3, sr, 0.0, 1.0).expect("C3 erkannt");
        assert_eq!(midi, 60);
        assert!((cent - 15.0).abs() < 3.0, "Cent erwartet ~+15, erhalten {cent}");
    }

    #[test]
    fn stille_und_pegel_optimieren() {
        let sr = 48_000u32;
        let mut x = vec![0.0f32; sr as usize];
        for i in 12_000..36_000 {
            x[i] = (TAU * 220.0 * i as f64 / sr as f64).sin() as f32 * 0.1; // −20 dBFS
        }
        let res = optimieren(&x, &x, sr);
        assert!(res.start > 0.20 && res.start < 0.26, "Start {}", res.start);
        assert!(res.ende > 0.74 && res.ende < 0.80, "Ende {}", res.ende);
        assert!((res.sample_gain_db - 19.0).abs() < 0.5, "Gain {}", res.sample_gain_db);
        assert!(res.schleife.is_some(), "gehaltenes Signal bekommt Loop");
    }

    #[test]
    fn kurzer_percussion_hit_bekommt_keinen_loop() {
        let sr = 48_000u32;
        let n = sr as usize;
        let x: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f64 / sr as f64;
                ((-t * 40.0).exp() * (TAU * 80.0 * t).sin()) as f32
            })
            .collect();
        assert!(loop_suchen(&x, &x, sr, 0.0, 1.0).is_none());
    }

    #[test]
    fn yin_fft_differenz_identisch_zur_direktsumme() {
        for &(w, tau_max) in &[(1456usize, 1200usize), (2048, 2400), (513, 333)] {
            let gesamt = w + tau_max + 1;
            let x: Vec<f64> = (0..gesamt)
                .map(|i| {
                    let t = i as f64 / 48_000.0;
                    (TAU * 137.3 * t).sin() * 0.5 + (TAU * 274.6 * t).cos() * 0.25 + ((i * 37) % 19) as f64 * 0.01
                })
                .collect();
            let mut pref = Vec::with_capacity(gesamt + 1);
            pref.push(0.0);
            let mut e = 0.0;
            for &v in &x {
                e += v * v;
                pref.push(e);
            }
            let mut d_fft = Vec::new();
            let mut buf = Vec::new();
            let mut scratch = Vec::new();
            yin_differenz_berechnen(&x, &pref, w, tau_max, &mut d_fft, &mut buf, &mut scratch);

            let mut max_diff = 0.0f64;
            for tau in 1..=tau_max {
                let mut ref_s = 0.0;
                for j in 0..w {
                    let diff = x[j] - x[j + tau];
                    ref_s += diff * diff;
                }
                max_diff = max_diff.max((d_fft[tau] - ref_s).abs());
            }
            assert!(max_diff < 1e-10, "FFT-YIN weicht für w={w}, tau_max={tau_max} ab: {max_diff:e}");
        }
    }
}
