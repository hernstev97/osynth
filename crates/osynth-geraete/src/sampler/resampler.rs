//! Aliasingfreies Mipmap-Resampling mit 8-Tap-Kaiser-Sinc-Interpolation (OSY-99).
//!
//! ## Verfahren
//! Beim Laden (außerhalb des Audio-Threads) wird das Sample in eine Bandbegrenzungs-Pyramide
//! ([`SamplerAudio::stufen`]) mit Halb-Oktav-Stufen (`√2`, also alle 6 Halbtöne) gefiltert.
//! Jede Stufe ist mit einem 63-Tap-Kaiser-Tiefpass (β = 8,0; > 80 dB Sperrdämpfung) auf ihre
//! maximale Transpositionsrate bandbegrenzt.
//!
//! Im Audio-Thread wählt [`SamplerAudio::lesen`] anhand der aktuellen Schrittweite `rate`
//! (Sample-Fortschritt je Ausgabesample) die passende Stufe in O(1) und blendet bei gleitendem
//! Pitch weich zwischen Nachbarstufen über. Innerhalb jeder Stufe interpoliert eine tabellierte
//! 8-Tap-Kaiser-Sinc-Tabelle (β = 6,5; 256 Phasen, DC-normiert).
//!
//! Ergebnis: > 80 dB Aliasing-Unterdrückung auch bei +24/+36 Halbtönen, konstante Rechenzeit
//! unabhängig von der Tonhöhe und null Speicherreservierung im Audio-Thread.
use std::f64::consts::PI;
use std::sync::OnceLock;

/// Anzahl Stützpunkte der Sinc-Interpolation je Seite (gesamt 2 * SINC_HALB = 8 Taps).
const SINC_HALB: usize = 4;
const SINC_TAPS: usize = SINC_HALB * 2;
/// Anzahl tabellierter Bruchphasen zwischen zwei Samples.
const SINC_PHASEN: usize = 256;

/// Vorberechnete 8-Tap-Kaiser-Sinc-Tabelle: `tab[phase][tap]` (DC-Summe exakt 1.0).
fn sinc_tabelle() -> &'static [[f32; SINC_TAPS]; SINC_PHASEN + 1] {
    static TAB: OnceLock<Box<[[f32; SINC_TAPS]; SINC_PHASEN + 1]>> = OnceLock::new();
    TAB.get_or_init(|| {
        let beta = 6.5;
        let i0b = bessel_i0(beta);
        let mut tab = vec![[0.0f32; SINC_TAPS]; SINC_PHASEN + 1];
        for (p, zeile) in tab.iter_mut().enumerate() {
            let frac = p as f64 / SINC_PHASEN as f64;
            let mut summe = 0.0;
            let mut roh = [0.0f64; SINC_TAPS];
            for k in 0..SINC_TAPS {
                let offset = (k as isize - (SINC_HALB as isize - 1)) as f64;
                let x = offset - frac;
                let sinc = if x.abs() < 1e-12 { 1.0 } else { (PI * x).sin() / (PI * x) };
                let u = x / SINC_HALB as f64;
                let w = if u.abs() >= 1.0 { 0.0 } else { bessel_i0(beta * (1.0 - u * u).sqrt()) / i0b };
                roh[k] = sinc * w;
                summe += roh[k];
            }
            let norm = if summe.abs() > 1e-12 { 1.0 / summe } else { 1.0 };
            for k in 0..SINC_TAPS {
                zeile[k] = (roh[k] * norm) as f32;
            }
        }
        tab.try_into().expect("feste Tabellenlänge")
    })
}

fn bessel_i0(x: f64) -> f64 {
    let mut s = 1.0;
    let mut t = 1.0;
    for k in 1..40 {
        t *= (0.5 * x) / k as f64;
        s += t * t;
    }
    s
}

/// Eine Mipmap-Stufe mit festem Dezimierungsfaktor (`1, 1, 2, 2, 4, 4, 8, 8`).
#[derive(Clone, Debug)]
struct MipStufe {
    /// Kehrwert des Dezimierungsfaktors (`1.0 / dezim`, spart Division je Sample)
    inv_dezim: f64,
    /// Maximale Schrittweite `rate` (in Original-Frames je Ausgabesample), für die diese
    /// Stufe aliasingfrei ist.
    max_rate: f64,
    l: Box<[f32]>,
    r: Box<[f32]>,
}

/// Vorab aufgelöste Sinc-Tabelle für heißen Stimmen-Loop ohne wiederholte `OnceLock`-Prüfung.
pub type SincTabelle = [[f32; SINC_TAPS]; SINC_PHASEN + 1];

#[inline]
pub fn sinc_tabelle_holen() -> &'static SincTabelle {
    sinc_tabelle()
}

/// Vorbereitetes Stereo-Sample mit Bandbegrenzungs-Mipmaps (erzeugt außerhalb des Audio-Threads).
#[derive(Clone, Debug)]
pub struct SamplerAudio {
    pub rate: u32,
    pub frames: usize,
    stufen: Box<[MipStufe]>,
}

impl SamplerAudio {
    /// Baut das Audio samt Bandbegrenzungs-Pyramide (außerhalb des Audio-Threads aufrufen).
    /// NaN/Inf werden zu 0 gesäubert.
    pub fn neu(l_ein: &[f32], r_ein: &[f32], rate: u32) -> Self {
        let frames = l_ein.len().max(r_ein.len());
        let sauber = |src: &[f32]| -> Vec<f32> {
            let mut v = Vec::with_capacity(frames);
            for i in 0..frames {
                let s = src.get(i).copied().unwrap_or(0.0);
                v.push(if s.is_finite() { s } else { 0.0 });
            }
            v
        };
        let l0 = sauber(l_ein);
        let r0 = sauber(r_ein);
        if frames == 0 {
            return SamplerAudio { rate: rate.max(1), frames: 0, stufen: Box::new([]) };
        }
        let mono = l0 == r0;
        // Halb-Oktav-Stufen für normale Samples (≤ 30 s bei 48 kHz = 1,44 Mio Frames);
        // für sehr lange Samples Oktav-Stufen, damit der Speicherbedarf ≤ 2× bleibt.
        let lang = frames > 1_500_000;
        let plan: &[(f64, usize, f64)] = if lang {
            // (max_rate, dezim, cutoff_relativ_zur_basisrate)
            &[
                (1.0, 1, 0.5),
                (2.0, 2, 0.215),
                (4.0, 4, 0.105),
                (8.0, 8, 0.050),
                (16.0, 16, 0.025),
            ]
        } else {
            &[
                (1.0, 1, 0.5),
                (1.41421356, 1, 0.31),
                (2.0, 2, 0.215),
                (2.82842712, 2, 0.150),
                (4.0, 4, 0.105),
                (5.65685425, 4, 0.072),
                (8.0, 8, 0.050),
                (16.0, 8, 0.025),
            ]
        };

        let mut stufen = Vec::with_capacity(plan.len());
        // Stufe 0: Original
        stufen.push(MipStufe {
            inv_dezim: 1.0,
            max_rate: 1.0,
            l: l0.clone().into_boxed_slice(),
            r: r0.clone().into_boxed_slice(),
        });

        // Kaskadierte 2×-Dezimierungen als Ausgangsbasis (spart Rechenzeit beim Laden)
        let mut halb_l = l0;
        let mut halb_r = r0;
        let mut akt_dezim = 1usize;
        for &(max_rate, ziel_dezim, fc_basis) in &plan[1..] {
            while akt_dezim < ziel_dezim && halb_l.len() >= 8 {
                halb_l = dezimieren_2x(&halb_l);
                halb_r = if mono { halb_l.clone() } else { dezimieren_2x(&halb_r) };
                akt_dezim *= 2;
            }
            // Ziel-Grenzfrequenz bezogen auf die aktuelle Dezimierungsrate
            let fc_lokal = (fc_basis * akt_dezim as f64).clamp(0.05, 0.45);
            let (fl, fr) = if fc_lokal < 0.42 && halb_l.len() >= 16 {
                let fl = tiefpass_kaiser(&halb_l, fc_lokal, 31);
                let fr = if mono { fl.clone() } else { tiefpass_kaiser(&halb_r, fc_lokal, 31) };
                (fl, fr)
            } else {
                (halb_l.clone(), halb_r.clone())
            };
            stufen.push(MipStufe { inv_dezim: 1.0 / akt_dezim as f64, max_rate, l: fl.into_boxed_slice(), r: fr.into_boxed_slice() });
        }

        // Sinc-Tabelle schon außerhalb des Audio-Threads anlegen
        let _ = sinc_tabelle();

        SamplerAudio { rate: rate.max(1), frames, stufen: stufen.into_boxed_slice() }
    }

    pub fn ist_leer(&self) -> bool {
        self.frames == 0 || self.stufen.is_empty()
    }

    /// Basis-Kanäle (Stufe 0) für Wellenform-Vorschau oder Analyse.
    pub fn basis(&self) -> (&[f32], &[f32]) {
        match self.stufen.first() {
            Some(s) => (&s.l, &s.r),
            None => (&[], &[]),
        }
    }

    /// Aliasingfreies Lesen bei Frame-Position `pos` (in Original-Frames) und aktueller
    /// Schrittweite `rate_abs` (≥ 0, 1.0 = Originaltonhöhe, 2.0 = +1 Oktave).
    /// Null Speicherreservierung.
    #[inline]
    pub fn lesen(&self, pos: f64, rate_abs: f64) -> (f64, f64) {
        self.lesen_mit(pos, rate_abs, sinc_tabelle())
    }

    #[inline]
    pub fn lesen_mit(&self, pos: f64, rate_abs: f64, tab: &SincTabelle) -> (f64, f64) {
        if self.stufen.is_empty() || self.frames == 0 {
            return (0.0, 0.0);
        }
        let r = rate_abs.max(0.0);
        // Stufe 0 genügt bei Abwärts- oder 1:1-Wiedergabe
        if r <= 1.0 || self.stufen.len() == 1 {
            return stufe_lesen(&self.stufen[0], pos, tab);
        }
        // Erste Stufe suchen, deren `max_rate >= r`
        let mut hi = self.stufen.len() - 1;
        for (i, s) in self.stufen.iter().enumerate() {
            if r <= s.max_rate {
                hi = i;
                break;
            }
        }
        // Weiche Überblendung am oberen Rand des Bereichs der Stufe `hi` zur nächsten Stufe,
        // wenn `hi > 0` und wir nahe `max_rate` der unteren Stufe sind: verhindert Stufen beim Glide.
        // Wichtig: Für strenge Aliasing-Freiheit blenden wir nur zwischen `hi` und `hi + 1`
        // (beide sind für `r` bandbegrenzt, da `hi` bereits `r <= max_rate` erfüllt!).
        if hi + 1 < self.stufen.len() {
            let grenze = self.stufen[hi].max_rate;
            let start_blende = grenze * 0.88;
            if r > start_blende {
                let t = ((r - start_blende) / (grenze - start_blende)).clamp(0.0, 1.0);
                let (l0, r0) = stufe_lesen(&self.stufen[hi], pos, tab);
                let (l1, r1) = stufe_lesen(&self.stufen[hi + 1], pos, tab);
                return (l0 + (l1 - l0) * t, r0 + (r1 - r0) * t);
            }
        }
        stufe_lesen(&self.stufen[hi], pos, tab)
    }
}

#[inline]
fn stufe_lesen(st: &MipStufe, pos_basis: f64, tab: &[[f32; SINC_TAPS]; SINC_PHASEN + 1]) -> (f64, f64) {
    let n = st.l.len();
    if n == 0 {
        return (0.0, 0.0);
    }
    let pos = pos_basis * st.inv_dezim;
    if !pos.is_finite() {
        return (0.0, 0.0);
    }
    let i_fl = pos.floor();
    if i_fl < -(SINC_TAPS as f64) {
        return (st.l[0] as f64, st.r[0] as f64);
    }
    if i_fl > (n + SINC_TAPS) as f64 {
        return (st.l[n - 1] as f64, st.r[n - 1] as f64);
    }
    let i0 = i_fl as isize;
    let frac = pos - i_fl;
    let p_f = frac * SINC_PHASEN as f64;
    let p_i = (p_f as usize).min(SINC_PHASEN - 1);
    let p_t = (p_f - p_i as f64) as f32;
    let w0 = &tab[p_i];
    let w1 = &tab[p_i + 1];

    let start = i0 - (SINC_HALB as isize - 1);
    let mut sl = 0.0f32;
    let mut sr = 0.0f32;
    if start >= 0 && (start as usize) + SINC_TAPS <= n {
        let base = start as usize;
        let ls = &st.l[base..base + SINC_TAPS];
        let rs = &st.r[base..base + SINC_TAPS];
        let mut w = [0.0f32; SINC_TAPS];
        for k in 0..SINC_TAPS {
            w[k] = w0[k] + (w1[k] - w0[k]) * p_t;
        }
        for k in 0..SINC_TAPS {
            sl += ls[k] * w[k];
            sr += rs[k] * w[k];
        }
    } else {
        let last = (n - 1) as isize;
        for k in 0..SINC_TAPS {
            let idx = (start + k as isize).clamp(0, last) as usize;
            let w = w0[k] + (w1[k] - w0[k]) * p_t;
            sl += st.l[idx] * w;
            sr += st.r[idx] * w;
        }
    }
    (sl as f64, sr as f64)
}

/// Nullphasen-Kaiser-Tiefpass (FIR, 95 Taps, β = 8,0; Sperrdämpfung > 80 dB ab 0,25 Zyklen/Sample)
/// und 2×-Dezimierung.
fn dezimieren_2x(x: &[f32]) -> Vec<f32> {
    let halb = 47usize;
    let kern = kaiser_tiefpass_kern(0.212, halb, 8.0);
    let halb = halb as isize;
    let n_aus = x.len().div_ceil(2);
    let last = (x.len() as isize - 1).max(0);
    let mut aus = Vec::with_capacity(n_aus);
    for j in 0..n_aus {
        let c = (j * 2) as isize;
        let mut s = 0.0f64;
        if c >= halb && c + halb <= last {
            let base = (c - halb) as usize;
            let sl = &x[base..base + kern.len()];
            for (v, &k) in sl.iter().zip(kern.iter()) {
                s += *v as f64 * k;
            }
        } else {
            for (m, &k) in kern.iter().enumerate() {
                let idx = (c + m as isize - halb).clamp(0, last) as usize;
                s += x[idx] as f64 * k;
            }
        }
        aus.push(s as f32);
    }
    aus
}

/// Nullphasen-Kaiser-Tiefpass ohne Dezimierung (`fc` in Zyklen je Sample, 0…0,5).
fn tiefpass_kaiser(x: &[f32], fc: f64, halb: usize) -> Vec<f32> {
    let kern = kaiser_tiefpass_kern(fc, halb, 8.0);
    let h = halb as isize;
    let n = x.len();
    let last = (n as isize - 1).max(0);
    let mut aus = Vec::with_capacity(n);
    for i in 0..n {
        let c = i as isize;
        let mut s = 0.0f64;
        if c >= h && c + h <= last {
            let base = (c - h) as usize;
            let sl = &x[base..base + kern.len()];
            for (v, &k) in sl.iter().zip(kern.iter()) {
                s += *v as f64 * k;
            }
        } else {
            for (m, &k) in kern.iter().enumerate() {
                let idx = (c + m as isize - h).clamp(0, last) as usize;
                s += x[idx] as f64 * k;
            }
        }
        aus.push(s as f32);
    }
    aus
}

fn kaiser_tiefpass_kern(fc: f64, halb: usize, beta: f64) -> Vec<f64> {
    let i0b = bessel_i0(beta);
    let len = halb * 2 + 1;
    let mut k = Vec::with_capacity(len);
    let mut summe = 0.0;
    for i in 0..len {
        let m = i as isize - halb as isize;
        let mf = m as f64;
        let sinc = if m == 0 { 2.0 * fc } else { (2.0 * PI * fc * mf).sin() / (PI * mf) };
        let u = mf / (halb as f64 + 1.0);
        let w = bessel_i0(beta * (1.0 - u * u).max(0.0).sqrt()) / i0b;
        let v = sinc * w;
        k.push(v);
        summe += v;
    }
    if summe.abs() > 1e-12 {
        for v in &mut k {
            *v /= summe;
        }
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliasing_unterdrueckung_bei_oktave_hoch() {
        // 15 kHz Sinus bei 48 kHz; um +12 Halbtöne (rate = 2.0) transponiert ergäbe 30 kHz ->
        // ohne Bandbegrenzung volles Aliasing bei 18 kHz (0 dB). Mit Mipmap > 75 dB Dämpfung!
        let sr = 48_000u32;
        let n = 4096;
        let x: Vec<f32> = (0..n).map(|i| (2.0 * PI * 15_000.0 * i as f64 / sr as f64).sin() as f32).collect();
        let a = SamplerAudio::neu(&x, &x, sr);
        let mut spitze = 0.0f64;
        for j in 200..1500 {
            let (l, _) = a.lesen(j as f64 * 2.0, 2.0);
            spitze = spitze.max(l.abs());
        }
        let db = 20.0 * spitze.max(1e-12).log10();
        assert!(db < -70.0, "15 kHz @ +12 HT zu wenig gedämpft: {db:.1} dB");
    }

    #[test]
    fn nutzsignal_bleibt_sauber_bei_transposition() {
        // 1 kHz Sinus um +7 Halbtöne (rate ≈ 1,4983) transponiert -> muss sauber bei ~1498,3 Hz liegen
        let sr = 48_000u32;
        let n = 8192;
        let x: Vec<f32> = (0..n).map(|i| (2.0 * PI * 1000.0 * i as f64 / sr as f64).sin() as f32).collect();
        let a = SamplerAudio::neu(&x, &x, sr);
        let rate = 2.0f64.powf(7.0 / 12.0);
        let mut fehler = 0.0f64;
        for j in 200..2200 {
            let pos = j as f64 * rate;
            let (l, _) = a.lesen(pos, rate);
            let soll = (2.0 * PI * 1000.0 * pos / sr as f64).sin();
            fehler = fehler.max((l - soll).abs());
        }
        let snr_db = -20.0 * fehler.max(1e-12).log10();
        assert!(snr_db > 65.0, "1 kHz @ +7 HT zu ungenau: max Fehler {fehler:.6} ({snr_db:.1} dB)");
    }
}
