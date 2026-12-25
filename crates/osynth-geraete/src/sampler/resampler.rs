//! Aliasingfreies Mipmap-Resampling mit 8-Tap-Kaiser-Sinc-Interpolation (OSY-99).
//!
//! ## Verfahren
//! Beim Laden (außerhalb des Audio-Threads) wird das Sample in eine Bandbegrenzungs-Pyramide
//! ([`SamplerAudio::stufen`]) mit Halb-Oktav-Stufen (`√2`, also alle 6 Halbtöne) gefiltert.
//! Jede Stufe ist mit einem symmetrischen Kaiser-Tiefpass (β = 8,0; > 80 dB Sperrdämpfung)
//! auf ihre maximale Transpositionsrate bandbegrenzt (Polyphasen-Faltung + SIMD).
//!
//! Mono-Samples (`SamplerAudio::mono == true`) speichern nur einen Kanal (halber RAM-Bedarf)
//! und nutzen den echten 1-Kanal-Resampling-Pfad (`lesen_mono_mit`, `lesen_stueck_mono`).
//!
//! Im Audio-Thread wählt [`SamplerAudio::lesen`] anhand der aktuellen Schrittweite `rate`
//! (Sample-Fortschritt je Ausgabesample) die passende Stufe in O(1) und blendet bei gleitendem
//! Pitch weich zwischen Nachbarstufen über. Innerhalb jeder Stufe interpoliert eine tabellierte
//! 8-Tap-Kaiser-Sinc-Tabelle (β = 6,5; 256 Phasen, DC-normiert, vorberechnete Phasen-Differenz).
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

/// Eine Tabellenzeile der 8-Tap-Sinc-Tabelle (64 Bytes = genau 1 Cache-Line!):
/// `w` = Gewichte bei Phase `p`, `dw` = `w[p + 1] - w[p]` (spart 8 Subtraktionen je Sample).
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug)]
pub struct SincZeile {
    w: [f32; SINC_TAPS],
    dw: [f32; SINC_TAPS],
}

/// Vorab aufgelöste Sinc-Tabelle für heißen Stimmen-Loop ohne wiederholte `OnceLock`-Prüfung.
pub type SincTabelle = [SincZeile; SINC_PHASEN];

/// Vorberechnete 8-Tap-Kaiser-Sinc-Tabelle (DC-Summe exakt 1.0).
fn sinc_tabelle() -> &'static SincTabelle {
    static TAB: OnceLock<Box<SincTabelle>> = OnceLock::new();
    TAB.get_or_init(|| {
        let beta = 6.5;
        let i0b = bessel_i0(beta);
        let mut punkte = vec![[0.0f32; SINC_TAPS]; SINC_PHASEN + 1];
        for (p, zeile) in punkte.iter_mut().enumerate() {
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
        let mut tab = Vec::with_capacity(SINC_PHASEN);
        for p in 0..SINC_PHASEN {
            let w = punkte[p];
            let mut dw = [0.0f32; SINC_TAPS];
            for k in 0..SINC_TAPS {
                dw[k] = punkte[p + 1][k] - w[k];
            }
            tab.push(SincZeile { w, dw });
        }
        tab.into_boxed_slice().try_into().expect("feste Tabellenlänge")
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
/// Bei Mono-Samples bleibt `r` leer (0 Bytes statt doppeltem RAM).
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

#[inline]
pub fn sinc_tabelle_holen() -> &'static SincTabelle {
    sinc_tabelle()
}

/// Vorbereitetes Stereo- oder Mono-Sample mit Bandbegrenzungs-Mipmaps (erzeugt außerhalb des Audio-Threads).
#[derive(Clone, Debug)]
pub struct SamplerAudio {
    pub rate: u32,
    pub frames: usize,
    /// `true`, wenn links und rechts identisch sind: `MipStufe::r` ist leer (halber RAM),
    /// Resampling und Stimmenfilter rechnen nur 1 Kanal.
    pub mono: bool,
    stufen: Box<[MipStufe]>,
}

/// Bereinigt ein Quell-Slice (NaN/Inf → 0) und füllt ggf. auf `frames` auf.
fn kanal_bereinigen(src: &[f32], frames: usize) -> Vec<f32> {
    let m = src.len().min(frames);
    let mut v = Vec::with_capacity(frames);
    v.extend_from_slice(&src[..m]);
    if m < frames {
        v.resize(frames, 0.0);
    }
    // Schneller Bit-Check auf Exponent == 0xFF (NaN/Inf); bei regulärem Audio null Schreibzugriffe
    let mut hat_ungueltig = false;
    for &s in &v[..m] {
        hat_ungueltig |= (s.to_bits() & 0x7F80_0000) == 0x7F80_0000;
    }
    if hat_ungueltig {
        for s in &mut v[..m] {
            if !s.is_finite() {
                *s = 0.0;
            }
        }
    }
    v
}

/// Prüft ohne Vorab-Allokation, ob `r_ein` (bereinigt) identisch zu `l0` ist; liefert nur
/// bei echtem Stereo `Some(r0)`.
fn pruefe_und_bereinige_rechts(l0: &[f32], l_ein: &[f32], r_ein: &[f32], frames: usize) -> Option<Vec<f32>> {
    if l_ein.len() == r_ein.len() && l_ein.as_ptr() == r_ein.as_ptr() {
        return None;
    }
    let m = r_ein.len().min(frames);
    for i in 0..m {
        let s = r_ein[i];
        let v = if s.is_finite() { s } else { 0.0 };
        if v != l0[i] {
            let mut r0 = Vec::with_capacity(frames);
            r0.extend_from_slice(&l0[..i]);
            r0.push(v);
            r0.extend(r_ein[i + 1..m].iter().map(|&x| if x.is_finite() { x } else { 0.0 }));
            if m < frames {
                r0.resize(frames, 0.0);
            }
            return Some(r0);
        }
    }
    for i in m..frames {
        if l0[i] != 0.0 {
            let mut r0 = Vec::with_capacity(frames);
            r0.extend_from_slice(&l0[..m]);
            r0.resize(frames, 0.0);
            return Some(r0);
        }
    }
    None
}

impl SamplerAudio {
    /// Baut das Audio samt Bandbegrenzungs-Pyramide (außerhalb des Audio-Threads aufrufen).
    /// NaN/Inf werden zu 0 gesäubert.
    pub fn neu(l_ein: &[f32], r_ein: &[f32], rate: u32) -> Self {
        let frames = l_ein.len().max(r_ein.len());
        if frames == 0 {
            return SamplerAudio { rate: rate.max(1), frames: 0, mono: true, stufen: Box::new([]) };
        }
        let l0 = kanal_bereinigen(l_ein, frames);
        let r0_opt = pruefe_und_bereinige_rechts(&l0, l_ein, r_ein, frames);
        let mono = r0_opt.is_none();

        // Halb-Oktav-Stufen für normale Samples (≤ 30 s bei 48 kHz = 1,44 Mio Frames);
        // für sehr lange Samples Oktav-Stufen, damit der Speicherbedarf ≤ 2× bleibt.
        let lang = frames > 1_500_000;
        let plan: &[(f64, usize, f64)] = if lang {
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

        let mut stufen: Vec<MipStufe> = Vec::with_capacity(plan.len());
        // Stufe 0: Original direkt verschieben (kein 2×-Klon von l0/r0!)
        stufen.push(MipStufe {
            inv_dezim: 1.0,
            max_rate: 1.0,
            l: l0.into_boxed_slice(),
            r: match r0_opt {
                Some(r0) => r0.into_boxed_slice(),
                None => Box::new([]),
            },
        });

        // Kaskadierte 2×-Dezimierungen ohne unnötige Kopien: hält Besitz am aktuellen Dezim-Puffer
        // nur solange er nicht direkt in `stufen` verschoben werden kann.
        let mut halb_l_opt: Option<Box<[f32]>> = None;
        let mut halb_r_opt: Option<Box<[f32]>> = None;
        let mut halb_in_stufe: usize = 0; // Index in `stufen`, wenn `halb_*_opt` `None` ist
        let mut akt_dezim = 1usize;

        for &(max_rate, ziel_dezim, fc_basis) in &plan[1..] {
            while akt_dezim < ziel_dezim {
                let cur_len = match &halb_l_opt {
                    Some(b) => b.len(),
                    None => stufen[halb_in_stufe].l.len(),
                };
                if cur_len < 8 {
                    break;
                }
                let nl = {
                    let src_l: &[f32] = match &halb_l_opt {
                        Some(b) => b,
                        None => &stufen[halb_in_stufe].l,
                    };
                    dezimieren_2x(src_l).into_boxed_slice()
                };
                let nr = if mono {
                    Box::new([])
                } else {
                    let src_r: &[f32] = match &halb_r_opt {
                        Some(b) => b,
                        None => &stufen[halb_in_stufe].r,
                    };
                    dezimieren_2x(src_r).into_boxed_slice()
                };
                halb_l_opt = Some(nl);
                halb_r_opt = Some(nr);
                akt_dezim *= 2;
            }
            let fc_lokal = (fc_basis * akt_dezim as f64).clamp(0.05, 0.45);
            let cur_len = match &halb_l_opt {
                Some(b) => b.len(),
                None => stufen[halb_in_stufe].l.len(),
            };
            let braucht_tp = fc_lokal < 0.42 && cur_len >= 16;

            let (fl, fr) = if braucht_tp {
                let fl = {
                    let src_l: &[f32] = match &halb_l_opt {
                        Some(b) => b,
                        None => &stufen[halb_in_stufe].l,
                    };
                    tiefpass_kaiser(src_l, fc_lokal, 31).into_boxed_slice()
                };
                let fr = if mono {
                    Box::new([])
                } else {
                    let src_r: &[f32] = match &halb_r_opt {
                        Some(b) => b,
                        None => &stufen[halb_in_stufe].r,
                    };
                    tiefpass_kaiser(src_r, fc_lokal, 31).into_boxed_slice()
                };
                (fl, fr)
            } else if let Some(hl) = halb_l_opt.take() {
                // Direkt verschieben: null Kopie, und die nächste Dezimierung liest einfach aus `stufen[idx]`!
                let hr = halb_r_opt.take().unwrap_or_else(|| Box::new([]));
                halb_in_stufe = stufen.len();
                (hl, hr)
            } else {
                let fl = stufen[halb_in_stufe].l.clone();
                let fr = if mono { Box::new([]) } else { stufen[halb_in_stufe].r.clone() };
                (fl, fr)
            };
            stufen.push(MipStufe { inv_dezim: 1.0 / akt_dezim as f64, max_rate, l: fl, r: fr });
        }

        // Sinc-Tabelle schon außerhalb des Audio-Threads anlegen
        let _ = sinc_tabelle();

        SamplerAudio { rate: rate.max(1), frames, mono, stufen: stufen.into_boxed_slice() }
    }

    pub fn ist_leer(&self) -> bool {
        self.frames == 0 || self.stufen.is_empty()
    }

    /// Basis-Kanäle (Stufe 0) für Wellenform-Vorschau oder Analyse.
    pub fn basis(&self) -> (&[f32], &[f32]) {
        match self.stufen.first() {
            Some(s) if self.mono => (&s.l, &s.l),
            Some(s) => (&s.l, &s.r),
            None => (&[], &[]),
        }
    }

    /// Wählt die passende Mipmap-Stufe `hi` und ggf. Überblendfaktor `t > 0` zu `hi + 1` in O(1).
    #[inline(always)]
    fn stufe_waehlen(&self, rate_abs: f64) -> (usize, Option<(usize, f64)>) {
        let r = rate_abs.max(0.0);
        if r <= 1.0 || self.stufen.len() == 1 {
            return (0, None);
        }
        let mut hi = self.stufen.len() - 1;
        for (i, s) in self.stufen.iter().enumerate() {
            if r <= s.max_rate {
                hi = i;
                break;
            }
        }
        if hi + 1 < self.stufen.len() {
            let grenze = self.stufen[hi].max_rate;
            let start_blende = grenze * 0.88;
            if r > start_blende {
                let t = ((r - start_blende) / (grenze - start_blende)).clamp(0.0, 1.0);
                return (hi, Some((hi + 1, t)));
            }
        }
        (hi, None)
    }

    /// Aliasingfreies Lesen bei Frame-Position `pos` (in Original-Frames) und aktueller
    /// Schrittweite `rate_abs` (≥ 0, 1.0 = Originaltonhöhe, 2.0 = +1 Oktave).
    /// Null Speicherreservierung.
    #[inline]
    pub fn lesen(&self, pos: f64, rate_abs: f64) -> (f64, f64) {
        self.lesen_mit(pos, rate_abs, sinc_tabelle())
    }

    /// Mono-Schnellpfad: liest ausschließlich Kanal L (halbe Arbeit für `self.mono == true`).
    #[inline]
    pub fn lesen_mono_mit(&self, pos: f64, rate_abs: f64, tab: &SincTabelle) -> f64 {
        if self.stufen.is_empty() || self.frames == 0 {
            return 0.0;
        }
        let (hi, blende) = self.stufe_waehlen(rate_abs);
        let l0 = stufe_lesen_mono(&self.stufen[hi], pos, tab);
        if let Some((hi2, t)) = blende {
            let l1 = stufe_lesen_mono(&self.stufen[hi2], pos, tab);
            l0 + (l1 - l0) * t
        } else {
            l0
        }
    }

    #[inline]
    pub fn lesen_mit(&self, pos: f64, rate_abs: f64, tab: &SincTabelle) -> (f64, f64) {
        if self.stufen.is_empty() || self.frames == 0 {
            return (0.0, 0.0);
        }
        if self.mono {
            let v = self.lesen_mono_mit(pos, rate_abs, tab);
            return (v, v);
        }
        let (hi, blende) = self.stufe_waehlen(rate_abs);
        let (l0, r0) = stufe_lesen_stereo(&self.stufen[hi], pos, tab);
        if let Some((hi2, t)) = blende {
            let (l1, r1) = stufe_lesen_stereo(&self.stufen[hi2], pos, tab);
            (l0 + (l1 - l0) * t, r0 + (r1 - r0) * t)
        } else {
            (l0, r0)
        }
    }

    /// Stückweises Mono-Resampling bei konstanter Schrittweite `pos_step` (`±rate_abs`).
    /// Wählt die Mipmap-Stufe **einmal** für das ganze Stück und nutzt im sicheren Innenbereich
    /// eine branchlose 8-Tap-Sinc-Schleife ohne Grenzen-Clamping. Liefert die fortgeschaltete `pos`.
    #[inline]
    pub fn lesen_stueck_mono(&self, pos_start: f64, pos_step: f64, rate_abs: f64, out: &mut [f64], tab: &SincTabelle) -> f64 {
        let m = out.len();
        if m == 0 || self.stufen.is_empty() || self.frames == 0 {
            out.fill(0.0);
            return pos_start;
        }
        let (hi, blende) = self.stufe_waehlen(rate_abs);
        let st0 = &self.stufen[hi];
        let mut pos = pos_start;
        match blende {
            None => {
                if ist_innenbereich(st0, pos_start, pos_step, m) {
                    pos = stufe_lesen_innen_mono(st0, pos_start, pos_step, out, tab);
                } else {
                    for slot in out.iter_mut() {
                        *slot = stufe_lesen_mono(st0, pos, tab);
                        pos += pos_step;
                    }
                }
            }
            Some((hi2, t)) => {
                let st1 = &self.stufen[hi2];
                if ist_innenbereich(st0, pos_start, pos_step, m) && ist_innenbereich(st1, pos_start, pos_step, m) {
                    let mut tmp = [0.0f64; 64];
                    if m <= 64 {
                        pos = stufe_lesen_innen_mono(st0, pos_start, pos_step, out, tab);
                        let _ = stufe_lesen_innen_mono(st1, pos_start, pos_step, &mut tmp[..m], tab);
                        for i in 0..m {
                            out[i] += (tmp[i] - out[i]) * t;
                        }
                    } else {
                        for slot in out.iter_mut() {
                            let a = stufe_lesen_mono(st0, pos, tab);
                            let b = stufe_lesen_mono(st1, pos, tab);
                            *slot = a + (b - a) * t;
                            pos += pos_step;
                        }
                    }
                } else {
                    for slot in out.iter_mut() {
                        let a = stufe_lesen_mono(st0, pos, tab);
                        let b = stufe_lesen_mono(st1, pos, tab);
                        *slot = a + (b - a) * t;
                        pos += pos_step;
                    }
                }
            }
        }
        pos
    }

    /// Stückweises Stereo-Resampling bei konstanter Schrittweite `pos_step`.
    /// Liefert die fortgeschaltete `pos` (bit-identisch zu wiederholtem `pos += pos_step`).
    #[inline]
    pub fn lesen_stueck_stereo(&self, pos_start: f64, pos_step: f64, rate_abs: f64, out_l: &mut [f64], out_r: &mut [f64], tab: &SincTabelle) -> f64 {
        let m = out_l.len().min(out_r.len());
        if m == 0 || self.stufen.is_empty() || self.frames == 0 {
            out_l[..m].fill(0.0);
            out_r[..m].fill(0.0);
            return pos_start;
        }
        if self.mono {
            let pos = self.lesen_stueck_mono(pos_start, pos_step, rate_abs, &mut out_l[..m], tab);
            out_r[..m].copy_from_slice(&out_l[..m]);
            return pos;
        }
        let (hi, blende) = self.stufe_waehlen(rate_abs);
        let st0 = &self.stufen[hi];
        let mut pos = pos_start;
        match blende {
            None => {
                if ist_innenbereich(st0, pos_start, pos_step, m) {
                    pos = stufe_lesen_innen_stereo(st0, pos_start, pos_step, &mut out_l[..m], &mut out_r[..m], tab);
                } else {
                    for i in 0..m {
                        let (l, r) = stufe_lesen_stereo(st0, pos, tab);
                        out_l[i] = l;
                        out_r[i] = r;
                        pos += pos_step;
                    }
                }
            }
            Some((hi2, t)) => {
                let st1 = &self.stufen[hi2];
                if m <= 64 && ist_innenbereich(st0, pos_start, pos_step, m) && ist_innenbereich(st1, pos_start, pos_step, m) {
                    let mut tmp_l = [0.0f64; 64];
                    let mut tmp_r = [0.0f64; 64];
                    pos = stufe_lesen_innen_stereo(st0, pos_start, pos_step, &mut out_l[..m], &mut out_r[..m], tab);
                    let _ = stufe_lesen_innen_stereo(st1, pos_start, pos_step, &mut tmp_l[..m], &mut tmp_r[..m], tab);
                    for i in 0..m {
                        out_l[i] += (tmp_l[i] - out_l[i]) * t;
                        out_r[i] += (tmp_r[i] - out_r[i]) * t;
                    }
                } else {
                    for i in 0..m {
                        let (l0, r0) = stufe_lesen_stereo(st0, pos, tab);
                        let (l1, r1) = stufe_lesen_stereo(st1, pos, tab);
                        out_l[i] = l0 + (l1 - l0) * t;
                        out_r[i] = r0 + (r1 - r0) * t;
                        pos += pos_step;
                    }
                }
            }
        }
        pos
    }
}

/// Prüft, ob alle `m` Lesezugriffe ab `pos_start` mit Schritt `pos_step` sicher innerhalb des
/// unbegrenzten 8-Tap-Innenbereichs von `st` liegen (kein Clamping, kein `pos < 0`).
#[inline(always)]
fn ist_innenbereich(st: &MipStufe, pos_start: f64, pos_step: f64, m: usize) -> bool {
    let n = st.l.len();
    if n < SINC_TAPS + 2 || m == 0 || !pos_start.is_finite() || !pos_step.is_finite() {
        return false;
    }
    let p0 = pos_start * st.inv_dezim;
    let p1 = (pos_start + pos_step * (m - 1) as f64) * st.inv_dezim;
    let lo = p0.min(p1);
    let hi = p0.max(p1);
    // `start = floor(p) - 3 >= 0` und `start + 8 <= n`  <=>  `floor(p) >= 3` und `floor(p) <= n - 5`
    lo >= (SINC_HALB as f64) && hi < (n - SINC_HALB - 1) as f64
}

/// 8-Tap-Skalarprodukt mit 4-Wege-Baumreduktion (vektorisiert sauber zu SSE2 `mulps`/`addps`).
#[inline(always)]
fn sinc_dot8_mono(ls: &[f32; SINC_TAPS], z: &SincZeile, p_t: f32) -> f64 {
    let mut w = [0.0f32; SINC_TAPS];
    for k in 0..SINC_TAPS {
        w[k] = z.w[k] + z.dw[k] * p_t;
    }
    let s0 = ls[0] * w[0] + ls[4] * w[4];
    let s1 = ls[1] * w[1] + ls[5] * w[5];
    let s2 = ls[2] * w[2] + ls[6] * w[6];
    let s3 = ls[3] * w[3] + ls[7] * w[7];
    ((s0 + s2) + (s1 + s3)) as f64
}

#[inline(always)]
fn sinc_dot8_stereo(ls: &[f32; SINC_TAPS], rs: &[f32; SINC_TAPS], z: &SincZeile, p_t: f32) -> (f64, f64) {
    let mut w = [0.0f32; SINC_TAPS];
    for k in 0..SINC_TAPS {
        w[k] = z.w[k] + z.dw[k] * p_t;
    }
    let l0 = ls[0] * w[0] + ls[4] * w[4];
    let l1 = ls[1] * w[1] + ls[5] * w[5];
    let l2 = ls[2] * w[2] + ls[6] * w[6];
    let l3 = ls[3] * w[3] + ls[7] * w[7];
    let r0 = rs[0] * w[0] + rs[4] * w[4];
    let r1 = rs[1] * w[1] + rs[5] * w[5];
    let r2 = rs[2] * w[2] + rs[6] * w[6];
    let r3 = rs[3] * w[3] + rs[7] * w[7];
    (((l0 + l2) + (l1 + l3)) as f64, ((r0 + r2) + (r1 + r3)) as f64)
}

/// Exaktes `floor` ohne `libm::floor`-Aufruf auf Baseline-x86-64 (für endliche Werte im Samplebereich).
#[inline(always)]
fn floor_isize(x: f64) -> isize {
    let i = x as isize;
    if (i as f64) > x { i - 1 } else { i }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn hsum8_avx(v: std::arch::x86_64::__m256) -> f32 {
    use std::arch::x86_64::*;
    let hi = _mm256_extractf128_ps::<1>(v);
    let lo = _mm256_castps256_ps128(v);
    let s4 = _mm_add_ps(lo, hi);
    let shuf = _mm_movehl_ps(s4, s4);
    let s2 = _mm_add_ps(s4, shuf);
    let s1 = _mm_add_ss(s2, _mm_shuffle_ps::<0x55>(s2, s2));
    _mm_cvtss_f32(s1)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn stufe_lesen_innen_mono_avx2(st: &MipStufe, pos_start: f64, pos_step: f64, out: &mut [f64], tab: &SincTabelle) -> f64 {
    use std::arch::x86_64::*;
    let l_ptr = st.l.as_ptr();
    let inv_dezim = st.inv_dezim;
    let mut pos = pos_start;
    // SAFETY: `ist_innenbereich` garantiert `base + 8 <= st.l.len()` für alle `out.len()` Schritte.
    unsafe {
        for slot in out.iter_mut() {
            let p = pos * inv_dezim;
            let i0 = p as usize;
            let frac = p - i0 as f64;
            let p_f = frac * SINC_PHASEN as f64;
            let p_i = (p_f as usize).min(SINC_PHASEN - 1);
            let p_t = (p_f - p_i as f64) as f32;
            let z = tab.get_unchecked(p_i);
            let vw = _mm256_fmadd_ps(_mm256_loadu_ps(z.dw.as_ptr()), _mm256_set1_ps(p_t), _mm256_loadu_ps(z.w.as_ptr()));
            let base = i0 - (SINC_HALB - 1);
            let vl = _mm256_mul_ps(_mm256_loadu_ps(l_ptr.add(base)), vw);
            *slot = hsum8_avx(vl) as f64;
            pos += pos_step;
        }
    }
    pos
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn stufe_lesen_innen_stereo_avx2(
    st: &MipStufe,
    pos_start: f64,
    pos_step: f64,
    out_l: &mut [f64],
    out_r: &mut [f64],
    tab: &SincTabelle,
) -> f64 {
    use std::arch::x86_64::*;
    let l_ptr = st.l.as_ptr();
    let r_ptr = st.r.as_ptr();
    let inv_dezim = st.inv_dezim;
    let mut pos = pos_start;
    let m = out_l.len().min(out_r.len());
    // SAFETY: `ist_innenbereich` garantiert `base + 8 <= st.l.len() == st.r.len()` für alle `m` Schritte.
    unsafe {
        for i in 0..m {
            let p = pos * inv_dezim;
            let i0 = p as usize;
            let frac = p - i0 as f64;
            let p_f = frac * SINC_PHASEN as f64;
            let p_i = (p_f as usize).min(SINC_PHASEN - 1);
            let p_t = (p_f - p_i as f64) as f32;
            let z = tab.get_unchecked(p_i);
            let vw = _mm256_fmadd_ps(_mm256_loadu_ps(z.dw.as_ptr()), _mm256_set1_ps(p_t), _mm256_loadu_ps(z.w.as_ptr()));
            let base = i0 - (SINC_HALB - 1);
            let vl = _mm256_mul_ps(_mm256_loadu_ps(l_ptr.add(base)), vw);
            let vr = _mm256_mul_ps(_mm256_loadu_ps(r_ptr.add(base)), vw);
            *out_l.get_unchecked_mut(i) = hsum8_avx(vl) as f64;
            *out_r.get_unchecked_mut(i) = hsum8_avx(vr) as f64;
            pos += pos_step;
        }
    }
    pos
}

/// Branchlose Innenbereichs-Schleife (Mono), ohne Clamping und ohne `libm::floor`.
#[inline]
fn stufe_lesen_innen_mono(st: &MipStufe, pos_start: f64, pos_step: f64, out: &mut [f64], tab: &SincTabelle) -> f64 {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
        // SAFETY: `avx2` und `fma` geprüft; Aufrufer hat `ist_innenbereich` geprüft.
        return unsafe { stufe_lesen_innen_mono_avx2(st, pos_start, pos_step, out, tab) };
    }
    let l = &st.l;
    let inv_dezim = st.inv_dezim;
    let mut pos = pos_start;
    for slot in out.iter_mut() {
        let p = pos * inv_dezim;
        let i0 = p as usize; // p >= SINC_HALB >= 4 > 0 garantiert!
        let frac = p - i0 as f64;
        let p_f = frac * SINC_PHASEN as f64;
        let p_i = (p_f as usize).min(SINC_PHASEN - 1);
        let p_t = (p_f - p_i as f64) as f32;
        let base = i0 - (SINC_HALB - 1);
        let ls: &[f32; SINC_TAPS] = l[base..base + SINC_TAPS].try_into().unwrap();
        *slot = sinc_dot8_mono(ls, &tab[p_i], p_t);
        pos += pos_step;
    }
    pos
}

/// Branchlose Innenbereichs-Schleife (Stereo), geteilte Sinc-Gewichte, ohne Clamping und ohne `libm::floor`.
#[inline]
fn stufe_lesen_innen_stereo(st: &MipStufe, pos_start: f64, pos_step: f64, out_l: &mut [f64], out_r: &mut [f64], tab: &SincTabelle) -> f64 {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
        // SAFETY: `avx2` und `fma` geprüft; Aufrufer hat `ist_innenbereich` geprüft.
        return unsafe { stufe_lesen_innen_stereo_avx2(st, pos_start, pos_step, out_l, out_r, tab) };
    }
    let l = &st.l;
    let r = &st.r;
    let inv_dezim = st.inv_dezim;
    let mut pos = pos_start;
    let m = out_l.len().min(out_r.len());
    for i in 0..m {
        let p = pos * inv_dezim;
        let i0 = p as usize;
        let frac = p - i0 as f64;
        let p_f = frac * SINC_PHASEN as f64;
        let p_i = (p_f as usize).min(SINC_PHASEN - 1);
        let p_t = (p_f - p_i as f64) as f32;
        let base = i0 - (SINC_HALB - 1);
        let ls: &[f32; SINC_TAPS] = l[base..base + SINC_TAPS].try_into().unwrap();
        let rs: &[f32; SINC_TAPS] = r[base..base + SINC_TAPS].try_into().unwrap();
        let (vl, vr) = sinc_dot8_stereo(ls, rs, &tab[p_i], p_t);
        out_l[i] = vl;
        out_r[i] = vr;
        pos += pos_step;
    }
    pos
}

#[inline]
fn stufe_lesen_mono(st: &MipStufe, pos_basis: f64, tab: &SincTabelle) -> f64 {
    let n = st.l.len();
    if n == 0 {
        return 0.0;
    }
    let pos = pos_basis * st.inv_dezim;
    if !pos.is_finite() {
        return 0.0;
    }
    if pos < -(SINC_TAPS as f64) {
        return st.l[0] as f64;
    }
    if pos > (n + SINC_TAPS) as f64 {
        return st.l[n - 1] as f64;
    }
    let i0 = floor_isize(pos);
    let frac = pos - i0 as f64;
    let p_f = frac * SINC_PHASEN as f64;
    let p_i = (p_f as usize).min(SINC_PHASEN - 1);
    let p_t = (p_f - p_i as f64) as f32;
    let z = &tab[p_i];

    let start = i0 - (SINC_HALB as isize - 1);
    if start >= 0 && (start as usize) + SINC_TAPS <= n {
        let base = start as usize;
        let ls: &[f32; SINC_TAPS] = st.l[base..base + SINC_TAPS].try_into().unwrap();
        sinc_dot8_mono(ls, z, p_t)
    } else {
        let last = (n - 1) as isize;
        let mut ls = [0.0f32; SINC_TAPS];
        for k in 0..SINC_TAPS {
            ls[k] = st.l[(start + k as isize).clamp(0, last) as usize];
        }
        sinc_dot8_mono(&ls, z, p_t)
    }
}

#[inline]
fn stufe_lesen_stereo(st: &MipStufe, pos_basis: f64, tab: &SincTabelle) -> (f64, f64) {
    let n = st.l.len();
    if n == 0 {
        return (0.0, 0.0);
    }
    let pos = pos_basis * st.inv_dezim;
    if !pos.is_finite() {
        return (0.0, 0.0);
    }
    if pos < -(SINC_TAPS as f64) {
        return (st.l[0] as f64, st.r[0] as f64);
    }
    if pos > (n + SINC_TAPS) as f64 {
        return (st.l[n - 1] as f64, st.r[n - 1] as f64);
    }
    let i0 = floor_isize(pos);
    let frac = pos - i0 as f64;
    let p_f = frac * SINC_PHASEN as f64;
    let p_i = (p_f as usize).min(SINC_PHASEN - 1);
    let p_t = (p_f - p_i as f64) as f32;
    let z = &tab[p_i];

    let start = i0 - (SINC_HALB as isize - 1);
    if start >= 0 && (start as usize) + SINC_TAPS <= n {
        let base = start as usize;
        let ls: &[f32; SINC_TAPS] = st.l[base..base + SINC_TAPS].try_into().unwrap();
        let rs: &[f32; SINC_TAPS] = st.r[base..base + SINC_TAPS].try_into().unwrap();
        sinc_dot8_stereo(ls, rs, z, p_t)
    } else {
        let last = (n - 1) as isize;
        let mut ls = [0.0f32; SINC_TAPS];
        let mut rs = [0.0f32; SINC_TAPS];
        for k in 0..SINC_TAPS {
            let idx = (start + k as isize).clamp(0, last) as usize;
            ls[k] = st.l[idx];
            rs[k] = st.r[idx];
        }
        sinc_dot8_stereo(&ls, &rs, z, p_t)
    }
}

// =================================================================================================
// Offline Mipmap-FIR (symmetrische Faltung + Polyphasen-Kachelung + AVX2/FMA & SSE2-Fallback)
// =================================================================================================

const DEZIM_HALB: usize = 47;
const DEZIM_EVEN_N: usize = DEZIM_HALB / 2; // 23 gerade symmetrische Paare (k = 2, 4, ..., 46)
const DEZIM_ODD_N: usize = DEZIM_HALB.div_ceil(2); // 24 ungerade symmetrische Paare (k = 1, 3, ..., 47)
const FIR_KACHEL: usize = 256;

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn dezim_kachel_avx2(
    even: &[f32],
    odd: &[f32],
    aus: &mut [f32],
    h0: f32,
    h_even: &[f32; DEZIM_EVEN_N],
    h_odd: &[f32; DEZIM_ODD_N],
) {
    use std::arch::x86_64::*;
    let count = aus.len();
    let mut t = 0usize;
    let vh0 = _mm256_set1_ps(h0);
    // 32 Ausgabesamples gleichzeitig (4 × 8-fach AVX2-Akkumulatoren halbieren Broadcasts & verstecken Latenz)
    // SAFETY: Caller garantiert gültige Randbreiten in `even`/`odd` für `count` Ausgaben.
    unsafe {
        while t + 32 <= count {
            let base_e = t + DEZIM_EVEN_N;
            let mut a0 = _mm256_mul_ps(_mm256_loadu_ps(even.as_ptr().add(base_e)), vh0);
            let mut a1 = _mm256_mul_ps(_mm256_loadu_ps(even.as_ptr().add(base_e + 8)), vh0);
            let mut a2 = _mm256_mul_ps(_mm256_loadu_ps(even.as_ptr().add(base_e + 16)), vh0);
            let mut a3 = _mm256_mul_ps(_mm256_loadu_ps(even.as_ptr().add(base_e + 24)), vh0);
            for m in 1..=DEZIM_EVEN_N {
                let vh = _mm256_set1_ps(h_even[m - 1]);
                let lo = even.as_ptr().add(base_e - m);
                let hi = even.as_ptr().add(base_e + m);
                a0 = _mm256_fmadd_ps(_mm256_add_ps(_mm256_loadu_ps(lo), _mm256_loadu_ps(hi)), vh, a0);
                a1 = _mm256_fmadd_ps(_mm256_add_ps(_mm256_loadu_ps(lo.add(8)), _mm256_loadu_ps(hi.add(8))), vh, a1);
                a2 = _mm256_fmadd_ps(_mm256_add_ps(_mm256_loadu_ps(lo.add(16)), _mm256_loadu_ps(hi.add(16))), vh, a2);
                a3 = _mm256_fmadd_ps(_mm256_add_ps(_mm256_loadu_ps(lo.add(24)), _mm256_loadu_ps(hi.add(24))), vh, a3);
            }
            let base_o_lo = t + (DEZIM_ODD_N - 1);
            let base_o_hi = t + DEZIM_ODD_N;
            for m in 0..DEZIM_ODD_N {
                let vh = _mm256_set1_ps(h_odd[m]);
                let lo = odd.as_ptr().add(base_o_lo - m);
                let hi = odd.as_ptr().add(base_o_hi + m);
                a0 = _mm256_fmadd_ps(_mm256_add_ps(_mm256_loadu_ps(lo), _mm256_loadu_ps(hi)), vh, a0);
                a1 = _mm256_fmadd_ps(_mm256_add_ps(_mm256_loadu_ps(lo.add(8)), _mm256_loadu_ps(hi.add(8))), vh, a1);
                a2 = _mm256_fmadd_ps(_mm256_add_ps(_mm256_loadu_ps(lo.add(16)), _mm256_loadu_ps(hi.add(16))), vh, a2);
                a3 = _mm256_fmadd_ps(_mm256_add_ps(_mm256_loadu_ps(lo.add(24)), _mm256_loadu_ps(hi.add(24))), vh, a3);
            }
            let out_p = aus.as_mut_ptr().add(t);
            _mm256_storeu_ps(out_p, a0);
            _mm256_storeu_ps(out_p.add(8), a1);
            _mm256_storeu_ps(out_p.add(16), a2);
            _mm256_storeu_ps(out_p.add(24), a3);
            t += 32;
        }
        while t + 16 <= count {
            let base_e = t + DEZIM_EVEN_N;
            let mut a0 = _mm256_mul_ps(_mm256_loadu_ps(even.as_ptr().add(base_e)), vh0);
            let mut a1 = _mm256_mul_ps(_mm256_loadu_ps(even.as_ptr().add(base_e + 8)), vh0);
            for m in 1..=DEZIM_EVEN_N {
                let vh = _mm256_set1_ps(h_even[m - 1]);
                let s0 = _mm256_add_ps(
                    _mm256_loadu_ps(even.as_ptr().add(base_e - m)),
                    _mm256_loadu_ps(even.as_ptr().add(base_e + m)),
                );
                let s1 = _mm256_add_ps(
                    _mm256_loadu_ps(even.as_ptr().add(base_e + 8 - m)),
                    _mm256_loadu_ps(even.as_ptr().add(base_e + 8 + m)),
                );
                a0 = _mm256_fmadd_ps(s0, vh, a0);
                a1 = _mm256_fmadd_ps(s1, vh, a1);
            }
            let base_o_lo = t + (DEZIM_ODD_N - 1);
            let base_o_hi = t + DEZIM_ODD_N;
            for m in 0..DEZIM_ODD_N {
                let vh = _mm256_set1_ps(h_odd[m]);
                let s0 = _mm256_add_ps(
                    _mm256_loadu_ps(odd.as_ptr().add(base_o_lo - m)),
                    _mm256_loadu_ps(odd.as_ptr().add(base_o_hi + m)),
                );
                let s1 = _mm256_add_ps(
                    _mm256_loadu_ps(odd.as_ptr().add(base_o_lo + 8 - m)),
                    _mm256_loadu_ps(odd.as_ptr().add(base_o_hi + 8 + m)),
                );
                a0 = _mm256_fmadd_ps(s0, vh, a0);
                a1 = _mm256_fmadd_ps(s1, vh, a1);
            }
            _mm256_storeu_ps(aus.as_mut_ptr().add(t), a0);
            _mm256_storeu_ps(aus.as_mut_ptr().add(t + 8), a1);
            t += 16;
        }
        while t + 8 <= count {
            let base_e = t + DEZIM_EVEN_N;
            let mut a0 = _mm256_mul_ps(_mm256_loadu_ps(even.as_ptr().add(base_e)), vh0);
            for m in 1..=DEZIM_EVEN_N {
                let vh = _mm256_set1_ps(h_even[m - 1]);
                let s0 = _mm256_add_ps(
                    _mm256_loadu_ps(even.as_ptr().add(base_e - m)),
                    _mm256_loadu_ps(even.as_ptr().add(base_e + m)),
                );
                a0 = _mm256_fmadd_ps(s0, vh, a0);
            }
            let base_o_lo = t + (DEZIM_ODD_N - 1);
            let base_o_hi = t + DEZIM_ODD_N;
            for m in 0..DEZIM_ODD_N {
                let vh = _mm256_set1_ps(h_odd[m]);
                let s0 = _mm256_add_ps(
                    _mm256_loadu_ps(odd.as_ptr().add(base_o_lo - m)),
                    _mm256_loadu_ps(odd.as_ptr().add(base_o_hi + m)),
                );
                a0 = _mm256_fmadd_ps(s0, vh, a0);
            }
            _mm256_storeu_ps(aus.as_mut_ptr().add(t), a0);
            t += 8;
        }
    }
    for i in t..count {
        let base_e = i + DEZIM_EVEN_N;
        let mut s = even[base_e] * h0;
        for m in 1..=DEZIM_EVEN_N {
            s += (even[base_e - m] + even[base_e + m]) * h_even[m - 1];
        }
        let base_o_lo = i + (DEZIM_ODD_N - 1);
        let base_o_hi = i + DEZIM_ODD_N;
        for m in 0..DEZIM_ODD_N {
            s += (odd[base_o_lo - m] + odd[base_o_hi + m]) * h_odd[m];
        }
        aus[i] = s;
    }
}

/// Portable symmetrische 8-fach-Kachel (auto-vektorisiert sauber zu SSE2 `mulps`/`addps`).
fn dezim_kachel_portabel(
    even: &[f32],
    odd: &[f32],
    aus: &mut [f32],
    h0: f32,
    h_even: &[f32; DEZIM_EVEN_N],
    h_odd: &[f32; DEZIM_ODD_N],
) {
    let count = aus.len();
    let mut t = 0usize;
    while t + 8 <= count {
        let base_e = t + DEZIM_EVEN_N;
        let mut acc = [0.0f32; 8];
        for lane in 0..8 {
            acc[lane] = even[base_e + lane] * h0;
        }
        for m in 1..=DEZIM_EVEN_N {
            let h = h_even[m - 1];
            let lo = &even[base_e - m..base_e - m + 8];
            let hi = &even[base_e + m..base_e + m + 8];
            for lane in 0..8 {
                acc[lane] += (lo[lane] + hi[lane]) * h;
            }
        }
        let base_o_lo = t + (DEZIM_ODD_N - 1);
        let base_o_hi = t + DEZIM_ODD_N;
        for m in 0..DEZIM_ODD_N {
            let h = h_odd[m];
            let lo = &odd[base_o_lo - m..base_o_lo - m + 8];
            let hi = &odd[base_o_hi + m..base_o_hi + m + 8];
            for lane in 0..8 {
                acc[lane] += (lo[lane] + hi[lane]) * h;
            }
        }
        aus[t..t + 8].copy_from_slice(&acc);
        t += 8;
    }
    for i in t..count {
        let base_e = i + DEZIM_EVEN_N;
        let mut s = even[base_e] * h0;
        for m in 1..=DEZIM_EVEN_N {
            s += (even[base_e - m] + even[base_e + m]) * h_even[m - 1];
        }
        let base_o_lo = i + (DEZIM_ODD_N - 1);
        let base_o_hi = i + DEZIM_ODD_N;
        for m in 0..DEZIM_ODD_N {
            s += (odd[base_o_lo - m] + odd[base_o_hi + m]) * h_odd[m];
        }
        aus[i] = s;
    }
}

struct DezimKern {
    kern_f64: Vec<f64>,
    h0: f32,
    h_even: [f32; DEZIM_EVEN_N],
    h_odd: [f32; DEZIM_ODD_N],
}

fn dezim_kern_holen() -> &'static DezimKern {
    static KERN: OnceLock<DezimKern> = OnceLock::new();
    KERN.get_or_init(|| {
        let kern_f64 = kaiser_tiefpass_kern(0.212, DEZIM_HALB, 8.0);
        let h0 = kern_f64[DEZIM_HALB] as f32;
        let mut h_even = [0.0f32; DEZIM_EVEN_N];
        for m in 1..=DEZIM_EVEN_N {
            h_even[m - 1] = kern_f64[DEZIM_HALB - 2 * m] as f32;
        }
        let mut h_odd = [0.0f32; DEZIM_ODD_N];
        for m in 0..DEZIM_ODD_N {
            h_odd[m] = kern_f64[DEZIM_HALB - (2 * m + 1)] as f32;
        }
        DezimKern { kern_f64, h0, h_even, h_odd }
    })
}

/// AVX2-Deinterleaving: trennt `src[0..2*n]` in 8-er Paketen in `even[0..n]` und `odd[0..n]`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn deinterleave_avx2(src: &[f32], even: &mut [f32], odd: &mut [f32], n: usize) {
    use std::arch::x86_64::*;
    let mut i = 0usize;
    // SAFETY: Caller garantiert `src.len() >= 2*n`, `even.len() >= n`, `odd.len() >= n`.
    unsafe {
        while i + 8 <= n {
            let v0 = _mm256_loadu_ps(src.as_ptr().add(2 * i));
            let v1 = _mm256_loadu_ps(src.as_ptr().add(2 * i + 8));
            // v0 = [e0,o0,e1,o1 | e2,o2,e3,o3], v1 = [e4,o4,e5,o5 | e6,o6,e7,o7]
            let ev_mix = _mm256_shuffle_ps::<0x88>(v0, v1); // [e0,e1,e4,e5 | e2,e3,e6,e7]
            let od_mix = _mm256_shuffle_ps::<0xDD>(v0, v1); // [o0,o1,o4,o5 | o2,o3,o6,o7]
            let ev = _mm256_castsi256_ps(_mm256_permute4x64_epi64::<0xD8>(_mm256_castps_si256(ev_mix)));
            let od = _mm256_castsi256_ps(_mm256_permute4x64_epi64::<0xD8>(_mm256_castps_si256(od_mix)));
            _mm256_storeu_ps(even.as_mut_ptr().add(i), ev);
            _mm256_storeu_ps(odd.as_mut_ptr().add(i), od);
            i += 8;
        }
    }
    for q in i..n {
        even[q] = src[2 * q];
        odd[q] = src[2 * q + 1];
    }
}

/// Nullphasen-Kaiser-Tiefpass (FIR, 95 Taps, β = 8,0; Sperrdämpfung > 80 dB ab 0,25 Zyklen/Sample)
/// und 2×-Dezimierung mit symmetrischer Polyphasen-Faltung (halbiert Multiplikationen) + SIMD.
fn dezimieren_2x(x: &[f32]) -> Vec<f32> {
    let dk = dezim_kern_holen();
    let kern = &dk.kern_f64;
    let n_aus = x.len().div_ceil(2);
    if n_aus == 0 {
        return Vec::new();
    }
    let last = (x.len() as isize - 1).max(0);
    let h0 = dk.h0;
    let h_even = &dk.h_even;
    let h_odd = &dk.h_odd;

    let mut aus = Vec::with_capacity(n_aus);
    // SAFETY: jeder Index `0..n_aus` wird vor Rückgabe genau einmal beschrieben.
    let aus_slice: &mut [f32] = unsafe {
        aus.set_len(n_aus);
        &mut aus[..]
    };

    // Sicherer Innenbereich: `2*j >= 47` (`j >= 24`) und `2*j + 47 <= x.len() - 1`
    let j_start = DEZIM_ODD_N.min(n_aus);
    let j_end = if x.len() > DEZIM_HALB {
        (((x.len() - 1 - DEZIM_HALB) / 2) + 1).min(n_aus).max(j_start)
    } else {
        j_start
    };

    let rand_rechnen = |j: usize| -> f32 {
        let c = (j * 2) as isize;
        let mut s = x[c.clamp(0, last) as usize] as f64 * kern[DEZIM_HALB];
        for k in 1..=DEZIM_HALB {
            let a = x[(c - k as isize).clamp(0, last) as usize] as f64;
            let b = x[(c + k as isize).clamp(0, last) as usize] as f64;
            s += (a + b) * kern[DEZIM_HALB - k];
        }
        s as f32
    };

    // Linker Rand
    for j in 0..j_start {
        aus_slice[j] = rand_rechnen(j);
    }

    // Innenbereich in L1-Cache-Kacheln (AVX2-Deinterleave + symmetrische Polyphasen-SIMD!)
    if j_start < j_end {
        #[cfg(target_arch = "x86_64")]
        let nutze_avx2 = std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma");
        // even[0] = x[2*(j0 - 24)] (1 Extrapunkt links!), even[1..] = eigentliche even-Kachel ab 2*(j0 - 23)
        // odd[0..] = x[2*(j0 - 24) + 1 ..] -> damit teilen even und odd exakt den gleichen Paar-Start `j0 - 24`!
        let mut even_pad = [0.0f32; FIR_KACHEL + 2 * DEZIM_ODD_N];
        let mut odd = [0.0f32; FIR_KACHEL + 2 * DEZIM_ODD_N];
        let mut j0 = j_start;
        while j0 < j_end {
            let count = (j_end - j0).min(FIR_KACHEL);
            let pair_n = count + 2 * DEZIM_ODD_N - 1;
            let src_base = 2 * (j0 - DEZIM_ODD_N);
            #[cfg(target_arch = "x86_64")]
            if nutze_avx2 {
                // SAFETY: `avx2` und `fma` geprüft; `src_base + 2*pair_n <= x.len()`.
                unsafe {
                    deinterleave_avx2(&x[src_base..], &mut even_pad[..pair_n], &mut odd[..pair_n], pair_n);
                    dezim_kachel_avx2(&even_pad[1..pair_n], &odd[..pair_n], &mut aus_slice[j0..j0 + count], h0, h_even, h_odd);
                }
            } else {
                for q in 0..pair_n {
                    even_pad[q] = x[src_base + 2 * q];
                    odd[q] = x[src_base + 2 * q + 1];
                }
                dezim_kachel_portabel(&even_pad[1..pair_n], &odd[..pair_n], &mut aus_slice[j0..j0 + count], h0, h_even, h_odd);
            }
            #[cfg(not(target_arch = "x86_64"))]
            {
                for q in 0..pair_n {
                    even_pad[q] = x[src_base + 2 * q];
                    odd[q] = x[src_base + 2 * q + 1];
                }
                dezim_kachel_portabel(&even_pad[1..pair_n], &odd[..pair_n], &mut aus_slice[j0..j0 + count], h0, h_even, h_odd);
            }
            j0 += count;
        }
    }

    // Rechter Rand
    for j in j_end..n_aus {
        aus_slice[j] = rand_rechnen(j);
    }
    aus
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn tiefpass_innen_avx2(x: &[f32], aus: &mut [f32], halb: usize, h0: f32, h_sym: &[f32]) {
    use std::arch::x86_64::*;
    let i_end = x.len() - halb;
    let vh0 = _mm256_set1_ps(h0);
    let mut i = halb;
    // SAFETY: Caller garantiert `x.len() > 2 * halb` und `aus.len() == x.len()`.
    unsafe {
        while i + 16 <= i_end {
            let mut a0 = _mm256_mul_ps(_mm256_loadu_ps(x.as_ptr().add(i)), vh0);
            let mut a1 = _mm256_mul_ps(_mm256_loadu_ps(x.as_ptr().add(i + 8)), vh0);
            for k in 1..=halb {
                let vh = _mm256_set1_ps(h_sym[k - 1]);
                let s0 = _mm256_add_ps(_mm256_loadu_ps(x.as_ptr().add(i - k)), _mm256_loadu_ps(x.as_ptr().add(i + k)));
                let s1 = _mm256_add_ps(_mm256_loadu_ps(x.as_ptr().add(i + 8 - k)), _mm256_loadu_ps(x.as_ptr().add(i + 8 + k)));
                a0 = _mm256_fmadd_ps(s0, vh, a0);
                a1 = _mm256_fmadd_ps(s1, vh, a1);
            }
            _mm256_storeu_ps(aus.as_mut_ptr().add(i), a0);
            _mm256_storeu_ps(aus.as_mut_ptr().add(i + 8), a1);
            i += 16;
        }
        while i + 8 <= i_end {
            let mut a0 = _mm256_mul_ps(_mm256_loadu_ps(x.as_ptr().add(i)), vh0);
            for k in 1..=halb {
                let vh = _mm256_set1_ps(h_sym[k - 1]);
                let s0 = _mm256_add_ps(_mm256_loadu_ps(x.as_ptr().add(i - k)), _mm256_loadu_ps(x.as_ptr().add(i + k)));
                a0 = _mm256_fmadd_ps(s0, vh, a0);
            }
            _mm256_storeu_ps(aus.as_mut_ptr().add(i), a0);
            i += 8;
        }
    }
    for idx in i..i_end {
        let mut s = x[idx] * h0;
        for k in 1..=halb {
            s += (x[idx - k] + x[idx + k]) * h_sym[k - 1];
        }
        aus[idx] = s;
    }
}

fn tiefpass_innen_portabel(x: &[f32], aus: &mut [f32], halb: usize, h0: f32, h_sym: &[f32]) {
    let i_end = x.len() - halb;
    let mut i = halb;
    while i + 8 <= i_end {
        let mut acc = [0.0f32; 8];
        for lane in 0..8 {
            acc[lane] = x[i + lane] * h0;
        }
        for k in 1..=halb {
            let h = h_sym[k - 1];
            let lo = &x[i - k..i - k + 8];
            let hi = &x[i + k..i + k + 8];
            for lane in 0..8 {
                acc[lane] += (lo[lane] + hi[lane]) * h;
            }
        }
        aus[i..i + 8].copy_from_slice(&acc);
        i += 8;
    }
    for idx in i..i_end {
        let mut s = x[idx] * h0;
        for k in 1..=halb {
            s += (x[idx - k] + x[idx + k]) * h_sym[k - 1];
        }
        aus[idx] = s;
    }
}

/// Nullphasen-Kaiser-Tiefpass ohne Dezimierung (`fc` in Zyklen je Sample, 0…0,5),
/// symmetrisch gefaltet + SIMD.
fn tiefpass_kaiser(x: &[f32], fc: f64, halb: usize) -> Vec<f32> {
    let n = x.len();
    if n == 0 {
        return Vec::new();
    }
    let kern = kaiser_tiefpass_kern(fc, halb, 8.0);
    let h0 = kern[halb] as f32;
    let h_sym: Vec<f32> = (1..=halb).map(|k| kern[halb - k] as f32).collect();
    let last = (n as isize - 1).max(0);
    let mut aus = vec![0.0f32; n];

    let rand_rechnen = |i: usize| -> f32 {
        let c = i as isize;
        let mut s = x[i] as f64 * kern[halb];
        for k in 1..=halb {
            let a = x[(c - k as isize).clamp(0, last) as usize] as f64;
            let b = x[(c + k as isize).clamp(0, last) as usize] as f64;
            s += (a + b) * kern[halb - k];
        }
        s as f32
    };

    if n <= 2 * halb {
        for i in 0..n {
            aus[i] = rand_rechnen(i);
        }
        return aus;
    }

    for i in 0..halb {
        aus[i] = rand_rechnen(i);
    }
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
        // SAFETY: `avx2` und `fma` geprüft; `n > 2 * halb` garantiert gültigen Innenbereich.
        unsafe {
            tiefpass_innen_avx2(x, &mut aus, halb, h0, &h_sym);
        }
    } else {
        tiefpass_innen_portabel(x, &mut aus, halb, h0, &h_sym);
    }
    #[cfg(not(target_arch = "x86_64"))]
    tiefpass_innen_portabel(x, &mut aus, halb, h0, &h_sym);

    for i in (n - halb)..n {
        aus[i] = rand_rechnen(i);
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
        assert!(a.mono);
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

    #[test]
    fn mono_spart_rechten_kanal_und_stueck_lesen_exakt() {
        let sr = 48_000u32;
        let n = 4096;
        let x: Vec<f32> = (0..n).map(|i| (2.0 * PI * 440.0 * i as f64 / sr as f64).sin() as f32 * 0.7).collect();
        let y: Vec<f32> = (0..n).map(|i| (2.0 * PI * 660.0 * i as f64 / sr as f64).sin() as f32 * 0.6).collect();

        // Mono (gleicher Zeiger & verschiedene Puffer mit gleichem Inhalt)
        let am1 = SamplerAudio::neu(&x, &x, sr);
        let am2 = SamplerAudio::neu(&x, &x.clone(), sr);
        assert!(am1.mono && am2.mono);
        assert!(am1.stufen.iter().all(|s| s.r.is_empty()), "Mono darf keinen R-Puffer duplizieren");
        assert_eq!(am1.basis().0, am1.basis().1);

        // Stereo
        let ast = SamplerAudio::neu(&x, &y, sr);
        assert!(!ast.mono);

        // Stück-Lesen vs Einzellesen (verschiedene Raten inkl. Mipmap-Übergangszone)
        let tab = sinc_tabelle_holen();
        for &rate in &[0.75, 1.0, 1.35, 2.0, 3.85] {
            let mut m_buf = [0.0f64; 64];
            let p_end = am1.lesen_stueck_mono(250.3, rate, rate, &mut m_buf, tab);
            let mut p = 250.3;
            for i in 0..64 {
                let (rl, rr) = am1.lesen_mit(p, rate, tab);
                assert_eq!(rl, rr);
                assert!((m_buf[i] - rl).abs() < 1e-6, "Mono rate={rate} @ {i}: {} vs {}", m_buf[i], rl);
                p += rate;
            }
            assert_eq!(p_end.to_bits(), p.to_bits());

            let mut sl = [0.0f64; 64];
            let mut sr_b = [0.0f64; 64];
            let p_end2 = ast.lesen_stueck_stereo(250.3, rate, rate, &mut sl, &mut sr_b, tab);
            let mut p2 = 250.3;
            for i in 0..64 {
                let (rl, rr) = ast.lesen_mit(p2, rate, tab);
                assert!((sl[i] - rl).abs() < 1e-6, "Stereo L rate={rate} @ {i}: {} vs {}", sl[i], rl);
                assert!((sr_b[i] - rr).abs() < 1e-6, "Stereo R rate={rate} @ {i}: {} vs {}", sr_b[i], rr);
                p2 += rate;
            }
            assert_eq!(p_end2.to_bits(), p2.to_bits());
        }
    }

    #[test]
    fn symmetrische_fir_stimmt_mit_f64_referenz_ueberein() {
        let n = 1029usize; // ungerade Länge inkl. Kachel-Rest testen
        let x: Vec<f32> = (0..n)
            .map(|i| ((2.0 * PI * 0.07 * i as f64).sin() * 0.5 + (2.0 * PI * 0.37 * i as f64).cos() * 0.4) as f32)
            .collect();

        // Referenz dezimieren_2x in f64
        let kern95 = kaiser_tiefpass_kern(0.212, DEZIM_HALB, 8.0);
        let last = (n as isize - 1).max(0);
        let got_d = dezimieren_2x(&x);
        assert_eq!(got_d.len(), n.div_ceil(2));
        for (j, &g) in got_d.iter().enumerate() {
            let c = (j * 2) as isize;
            let mut s = 0.0f64;
            for (m, &k) in kern95.iter().enumerate() {
                let idx = (c + m as isize - DEZIM_HALB as isize).clamp(0, last) as usize;
                s += x[idx] as f64 * k;
            }
            assert!((g - s as f32).abs() < 2e-6, "dezimieren_2x @ {j}: got={g} ref={}", s as f32);
        }

        // Referenz tiefpass_kaiser in f64
        let halb = 31usize;
        let kern63 = kaiser_tiefpass_kern(0.31, halb, 8.0);
        let got_tp = tiefpass_kaiser(&x, 0.31, halb);
        assert_eq!(got_tp.len(), n);
        for (i, &g) in got_tp.iter().enumerate() {
            let c = i as isize;
            let mut s = 0.0f64;
            for (m, &k) in kern63.iter().enumerate() {
                let idx = (c + m as isize - halb as isize).clamp(0, last) as usize;
                s += x[idx] as f64 * k;
            }
            assert!((g - s as f32).abs() < 2e-6, "tiefpass_kaiser @ {i}: got={g} ref={}", s as f32);
        }
    }
}
