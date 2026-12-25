//! Varispeed wie eine Bandmaschine (OSY-22): Der Kern rechnet intern unverändert weiter, nur
//! eben mehr oder weniger Samples je Block, und sein Ausgang wird auf die Blocklänge des
//! Audio-Geräts umgerechnet. Dadurch laufen Tempo **und** Tonhöhe gemeinsam, für alles, was
//! im Kern klingt: Audioclips, Plugin-Instrumente, Effekte, Metronom.
//!
//! Umrechnung: bandbegrenzte Interpolation (Kaiser-gefensterter Sinc, 12 Nullstellen je Seite,
//! tabelliert). Beim Schnellerstellen liegt die Grenzfrequenz entsprechend tiefer, damit nichts
//! spiegelt. Der Kern läuft dem Ausgang um die halbe Filterbreite voraus; der Ausgang selbst
//! hat keine Verzögerung.
//!
//! Alles hier läuft im Audio-Thread: fester Speicher, keine Reservierung.
use crate::gemeinsam::{MAX_BLOCK, MAX_EINGAENGE, MAX_MIDI_EIN, MidiEin};

/// Nullstellen des Sinc je Seite und Stützstellen je Nullstelle in der Tabelle.
const Z: usize = 12;
const O: usize = 256;
/// Polyphasen-Auflösung der vorberechneten FIR-Tabelle (Null-Allokation im Audio-Thread).
const PHASES: usize = 256;
/// Größte Tap-Anzahl je Phase (bei `FAKTOR_MAX = 2.0`: `half = 25`, `2*25 + 2 = 52`, auf 8 aufgerundet = 56).
const TAPS_MAX: usize = 56;
/// Größte halbe Filterbreite in Frames (bei doppelter Geschwindigkeit).
const W_MAX: usize = 32;
/// Grenzen der Geschwindigkeit (wie `osynth_modell::varispeed`: −50 % … +100 %).
pub(crate) const FAKTOR_MIN: f64 = 0.5;
pub(crate) const FAKTOR_MAX: f64 = 2.0;

pub(crate) struct Bandlauf {
    /// Geschwindigkeit, 1 = aus
    faktor: f64,
    tab: Box<[f32]>,
    /// Zusammenhängende Polyphasen-Tabelle `(PHASES + 1) * TAPS_MAX`, vorallokiert in `neu()`.
    poly: Box<[f32]>,
    poly_fc: f64,
    poly_half: usize,
    poly_taps: usize,
    avx2_fma: bool,
    /// interner Ausgang des Kerns: Rest vom letzten Block (linker Rand des Filters) und Neues
    l: Vec<f32>,
    r: Vec<f32>,
    gefuellt: usize,
    /// Lesestelle für das nächste Ausgangs-Sample
    pos: f64,
    /// läuft seit dem letzten Einschalten (sonst beginnt der Verlauf neu)
    laeuft: bool,
    /// Eingänge und MIDI des Blocks, auf die interne Länge umgerechnet
    ein: Vec<Vec<f32>>,
    /// phasenstetiger Vorlaufpuffer für Audio-Eingänge (W3d: kein Blockgrenzen-Knacken)
    ein_roh: Vec<Vec<f32>>,
    ein_gefuellt: usize,
    ein_pos: f64,
    midi: Vec<MidiEin>,
}

fn bessel_i0(x: f64) -> f64 {
    let mut s = 1.0;
    let mut t = 1.0;
    for k in 1..40 {
        t *= (x / 2.0) / k as f64;
        s += t * t;
    }
    s
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn hsum4_256_ps(
    a: std::arch::x86_64::__m256,
    b: std::arch::x86_64::__m256,
    c: std::arch::x86_64::__m256,
    d: std::arch::x86_64::__m256,
) -> [f32; 4] {
    use std::arch::x86_64::*;
    let ab = _mm256_hadd_ps(a, b);
    let cd = _mm256_hadd_ps(c, d);
    let abcd = _mm256_hadd_ps(ab, cd);
    let sum4 = _mm_add_ps(_mm256_castps256_ps128(abcd), _mm256_extractf128_ps(abcd, 1));
    let mut out = [0.0f32; 4];
    unsafe {
        _mm_storeu_ps(out.as_mut_ptr(), sum4);
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[allow(clippy::too_many_arguments)]
unsafe fn band_ausgeben_avx2(
    src_l: &[f32],
    src_r: &[f32],
    poly: &[f32],
    aus_l: &mut [f32],
    aus_r: &mut [f32],
    n: usize,
    pos0: f64,
    faktor: f64,
    half: usize,
    taps: usize,
) {
    use std::arch::x86_64::*;
    let lp = src_l.as_ptr();
    let rp = src_r.as_ptr();
    let cp = poly.as_ptr();
    let phases_f = PHASES as f64;
    let max_phase = PHASES - 1;
    for i in 0..n {
        let t = pos0 + i as f64 * faktor;
        let base = t as usize;
        let pf = (t - base as f64) * phases_f;
        let phase = (pf as usize).min(max_phase);
        let alpha = (pf - phase as f64) as f32;
        let start = base - half;
        let l_ptr = unsafe { lp.add(start) };
        let r_ptr = unsafe { rp.add(start) };
        let h0_ptr = unsafe { cp.add(phase * taps) };
        let h1_ptr = unsafe { h0_ptr.add(taps) };
        let mut l0 = _mm256_setzero_ps();
        let mut l1 = _mm256_setzero_ps();
        let mut r0 = _mm256_setzero_ps();
        let mut r1 = _mm256_setzero_ps();
        let mut k = 0usize;
        while k + 8 <= taps {
            unsafe {
                let vh0 = _mm256_loadu_ps(h0_ptr.add(k));
                let vh1 = _mm256_loadu_ps(h1_ptr.add(k));
                let vl = _mm256_loadu_ps(l_ptr.add(k));
                let vr = _mm256_loadu_ps(r_ptr.add(k));
                l0 = _mm256_fmadd_ps(vl, vh0, l0);
                l1 = _mm256_fmadd_ps(vl, vh1, l1);
                r0 = _mm256_fmadd_ps(vr, vh0, r0);
                r1 = _mm256_fmadd_ps(vr, vh1, r1);
            }
            k += 8;
        }
        let [sl0, sl1, sr0, sr1] = unsafe { hsum4_256_ps(l0, l1, r0, r1) };
        aus_l[i] = sl0 + (sl1 - sl0) * alpha;
        aus_r[i] = sr0 + (sr1 - sr0) * alpha;
    }
}

#[allow(clippy::too_many_arguments)]
fn band_ausgeben_scalar(
    src_l: &[f32],
    src_r: &[f32],
    poly: &[f32],
    aus_l: &mut [f32],
    aus_r: &mut [f32],
    n: usize,
    pos0: f64,
    faktor: f64,
    half: usize,
    taps: usize,
) {
    let phases_f = PHASES as f64;
    let max_phase = PHASES - 1;
    for i in 0..n {
        let t = pos0 + i as f64 * faktor;
        let base = t as usize;
        let pf = (t - base as f64) * phases_f;
        let phase = (pf as usize).min(max_phase);
        let alpha = (pf - phase as f64) as f32;
        let start = base - half;
        let sl = &src_l[start..start + taps];
        let sr = &src_r[start..start + taps];
        let h0 = &poly[phase * taps..(phase + 1) * taps];
        let h1 = &poly[(phase + 1) * taps..(phase + 2) * taps];
        let (mut l0, mut l1, mut r0, mut r1) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for (((cl, cr), c0), c1) in sl
            .chunks_exact(4)
            .zip(sr.chunks_exact(4))
            .zip(h0.chunks_exact(4))
            .zip(h1.chunks_exact(4))
        {
            l0 += cl[0] * c0[0] + cl[1] * c0[1] + cl[2] * c0[2] + cl[3] * c0[3];
            l1 += cl[0] * c1[0] + cl[1] * c1[1] + cl[2] * c1[2] + cl[3] * c1[3];
            r0 += cr[0] * c0[0] + cr[1] * c0[1] + cr[2] * c0[2] + cr[3] * c0[3];
            r1 += cr[0] * c1[0] + cr[1] * c1[1] + cr[2] * c1[2] + cr[3] * c1[3];
        }
        aus_l[i] = l0 + (l1 - l0) * alpha;
        aus_r[i] = r0 + (r1 - r0) * alpha;
    }
}

/// Vorlauf des phasenstetigen Eingangs-Puffers in Geräte-Samples (deckt `bedarf` für alle
/// Faktoren `FAKTOR_MIN..=FAKTOR_MAX` einschließlich dynamischer Wechsel ab).
const EIN_VORLAUF: usize = 72;

impl Bandlauf {
    /// Reserviert allen Speicher (beim Bauen des Kerns, nicht im Audio-Thread).
    pub fn neu() -> Bandlauf {
        let beta = 8.0;
        let i0b = bessel_i0(beta);
        let tab: Vec<f32> = (0..=Z * O + 1)
            .map(|i| {
                let t = i as f64 / O as f64;
                let sinc = if t == 0.0 { 1.0 } else { (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t) };
                let u = t / Z as f64;
                let w = if u >= 1.0 { 0.0 } else { bessel_i0(beta * (1.0 - u * u).sqrt()) / i0b };
                (sinc * w) as f32
            })
            .collect();
        let n = Bandlauf::platz();
        #[cfg(target_arch = "x86_64")]
        let avx2_fma = std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma");
        #[cfg(not(target_arch = "x86_64"))]
        let avx2_fma = false;
        let mut b = Bandlauf {
            faktor: 1.0,
            tab: tab.into_boxed_slice(),
            poly: vec![0.0f32; (PHASES + 1) * TAPS_MAX].into_boxed_slice(),
            poly_fc: 0.0,
            poly_half: 0,
            poly_taps: 0,
            avx2_fma,
            l: vec![0.0; n],
            r: vec![0.0; n],
            gefuellt: 0,
            pos: 0.0,
            laeuft: false,
            ein: (0..MAX_EINGAENGE).map(|_| vec![0.0; 2 * MAX_BLOCK + 2 * W_MAX + 8]).collect(),
            ein_roh: (0..MAX_EINGAENGE).map(|_| vec![0.0; n]).collect(),
            ein_gefuellt: 0,
            ein_pos: 0.0,
            midi: Vec::with_capacity(MAX_MIDI_EIN),
        };
        b.poly_aktualisieren(0.97);
        b
    }

    /// Füllt die vorallokierte Polyphasen-Tabelle für Grenzfrequenz `fc` an Ort und Stelle
    /// (streng Zero-Alloc, darf auch bei Faktorwechsel im Audio-Thread laufen).
    fn poly_aktualisieren(&mut self, fc: f64) {
        if (fc - self.poly_fc).abs() <= 1e-12 && self.poly_taps > 0 {
            return;
        }
        let w = Z as f64 / fc;
        let half = w.ceil() as usize;
        let taps = ((2 * half + 2 + 7) & !7).min(TAPS_MAX);
        let skala = fc as f32;
        let inv_p = 1.0 / PHASES as f64;
        let max_j = Z * O;
        for phase in 0..=PHASES {
            let frac = phase as f64 * inv_p;
            let row = &mut self.poly[phase * taps..(phase + 1) * taps];
            for (tap, slot) in row.iter_mut().enumerate() {
                let k_rel = tap as isize - half as isize;
                let p = (frac - k_rel as f64).abs() * fc * O as f64;
                let j = p as usize;
                if j < max_j {
                    let f = (p - j as f64) as f32;
                    *slot = (self.tab[j] + (self.tab[j + 1] - self.tab[j]) * f) * skala;
                } else {
                    *slot = 0.0;
                }
            }
        }
        self.poly_fc = fc;
        self.poly_half = half;
        self.poly_taps = taps;
    }

    /// Verlauf leeren (z. B. nach Auslösung des Ausgangsschutzes, damit nichts Altes nachläuft).
    pub fn zuruecksetzen(&mut self) {
        self.laeuft = false;
        self.gefuellt = 0;
        self.pos = 0.0;
        self.ein_gefuellt = 0;
        self.ein_pos = 0.0;
    }

    fn platz() -> usize {
        2 * MAX_BLOCK + 6 * W_MAX + 64
    }

    pub fn faktor_setzen(&mut self, v: f64) {
        self.faktor = if v.is_finite() { v.clamp(FAKTOR_MIN, FAKTOR_MAX) } else { 1.0 };
        let (fc, _) = self.filter();
        self.poly_aktualisieren(fc);
    }

    /// Bandmaschine aus: Der Kern rechnet direkt in den Ausgang.
    pub fn aus(&mut self) -> bool {
        if self.faktor == 1.0 {
            self.laeuft = false;
            self.ein_gefuellt = 0;
            self.ein_pos = 0.0;
            true
        } else {
            false
        }
    }

    /// Grenzfrequenz (Anteil der halben Abtastrate) und halbe Filterbreite in Frames.
    fn filter(&self) -> (f64, f64) {
        let fc = (1.0 / self.faktor).min(1.0) * 0.97;
        (fc, Z as f64 / fc)
    }

    /// Vor einem Block: Wie viele interne Frames muss der Kern noch rechnen, damit `n`
    /// Ausgangs-Samples entstehen können?
    pub fn bedarf(&mut self, n: usize) -> usize {
        let (fc, w) = self.filter();
        self.poly_aktualisieren(fc);
        if !self.laeuft {
            // Verlauf beginnt mit Stille in halber Filterbreite: das erste Ausgangs-Sample ist
            // das erste Sample des Kerns
            let vor = self.poly_half;
            self.l[..vor].fill(0.0);
            self.r[..vor].fill(0.0);
            self.gefuellt = vor;
            self.pos = vor as f64;
            for k in &mut self.ein_roh {
                k[..EIN_VORLAUF].fill(0.0);
            }
            self.ein_gefuellt = EIN_VORLAUF;
            self.ein_pos = 0.0;
            self.laeuft = true;
        }
        let bis = (self.pos + n as f64 * self.faktor + w).floor() as usize + 2;
        bis.saturating_sub(self.gefuellt).min(self.l.len() - self.gefuellt)
    }

    /// Platz für `m` neue interne Frames (links, rechts); danach [`Self::angehaengt`].
    #[cfg(test)]
    pub fn ziel(&mut self, m: usize) -> (&mut [f32], &mut [f32]) {
        let a = self.gefuellt;
        (&mut self.l[a..a + m], &mut self.r[a..a + m])
    }

    /// Wie [`Self::ziel`], dazu die umgerechneten Eingänge und das MIDI des Blocks (getrennt
    /// ausleihbar, während der Kern in die Puffer rechnet).
    pub fn teile(&mut self, m: usize) -> (&mut [f32], &mut [f32], &[Vec<f32>], &[MidiEin]) {
        let a = self.gefuellt;
        (&mut self.l[a..a + m], &mut self.r[a..a + m], &self.ein, &self.midi)
    }

    pub fn angehaengt(&mut self, m: usize) {
        self.gefuellt += m;
    }

    /// `aus_l`/`aus_r` aus dem Verlauf rechnen und den verbrauchten Teil wegschieben.
    pub fn ausgeben(&mut self, aus_l: &mut [f32], aus_r: &mut [f32]) {
        let n = aus_l.len().min(aus_r.len());
        if n == 0 {
            return;
        }
        let (fc, _) = self.filter();
        self.poly_aktualisieren(fc);
        let half = self.poly_half;
        let taps = self.poly_taps;
        let guard = 8usize.min(self.l.len().saturating_sub(self.gefuellt));
        if guard > 0 {
            self.l[self.gefuellt..self.gefuellt + guard].fill(0.0);
            self.r[self.gefuellt..self.gefuellt + guard].fill(0.0);
        }
        let gefuellt_pad = self.gefuellt + guard;
        let t_ende = self.pos + (n - 1) as f64 * self.faktor;
        let base_start = self.pos as usize;
        let base_ende = t_ende as usize;
        let innen_ok = self.pos >= half as f64 && base_start >= half && (base_ende - half) + taps <= gefuellt_pad;

        if innen_ok {
            if self.avx2_fma {
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    band_ausgeben_avx2(&self.l, &self.r, &self.poly, aus_l, aus_r, n, self.pos, self.faktor, half, taps);
                }
            } else {
                band_ausgeben_scalar(&self.l, &self.r, &self.poly, aus_l, aus_r, n, self.pos, self.faktor, half, taps);
            }
        } else {
            // Randfall (z. B. erster Block direkt nach Faktor-Sprung aufwärts): grenzengeprüfte Polyphase
            let phases_f = PHASES as f64;
            let max_phase = PHASES - 1;
            let lim = self.gefuellt as isize;
            for i in 0..n {
                let t = self.pos + i as f64 * self.faktor;
                let base = t.floor() as isize;
                let pf = (t - base as f64) * phases_f;
                let phase = (pf as usize).min(max_phase);
                let alpha = (pf - phase as f64) as f32;
                let h0 = &self.poly[phase * taps..(phase + 1) * taps];
                let h1 = &self.poly[(phase + 1) * taps..(phase + 2) * taps];
                let k_start = base - half as isize;
                let t0 = (-k_start).max(0) as usize;
                let t1 = ((lim - k_start).clamp(0, taps as isize)) as usize;
                let (mut l0, mut l1, mut r0, mut r1) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                for tap in t0..t1 {
                    let idx = (k_start + tap as isize) as usize;
                    let vl = self.l[idx];
                    let vr = self.r[idx];
                    l0 += vl * h0[tap];
                    l1 += vl * h1[tap];
                    r0 += vr * h0[tap];
                    r1 += vr * h1[tap];
                }
                aus_l[i] = l0 + (l1 - l0) * alpha;
                aus_r[i] = r0 + (r1 - r0) * alpha;
            }
        }
        self.pos += n as f64 * self.faktor;
        // linken Rand (`half` Frames) des Filters behalten, den Rest nach vorn schieben
        let weg = ((self.pos.floor().max(0.0) as usize).saturating_sub(half)).min(self.gefuellt);
        self.l.copy_within(weg..self.gefuellt, 0);
        self.r.copy_within(weg..self.gefuellt, 0);
        self.gefuellt -= weg;
        self.pos -= weg as f64;
    }

    /// Eingänge (`n` Frames vom Audio-Gerät) und MIDI auf `m` interne Frames umrechnen: Was
    /// der Kern aufnimmt und mithört, läuft phasenstetig mit dem Band (linear interpoliert, W3d).
    pub fn eingang_umrechnen(&mut self, n: usize, m: usize, eingang: &[&[f32]], midi: &[MidiEin]) {
        let platz = self.ein_roh.first().map(|v| v.len()).unwrap_or(0);
        let hinzu = n.min(platz.saturating_sub(self.ein_gefuellt));
        let start = self.ein_gefuellt;
        let k_aktiv = eingang.len().min(self.ein_roh.len());
        for (c, roh) in self.ein_roh.iter_mut().enumerate().take(k_aktiv) {
            let q = eingang[c];
            let kopie = hinzu.min(q.len());
            roh[start..start + kopie].copy_from_slice(&q[..kopie]);
            if kopie < hinzu {
                roh[start + kopie..start + hinzu].fill(0.0);
            }
        }
        self.ein_gefuellt += hinzu;
        let schritt = 1.0 / self.faktor;
        let max_pos = self.ein_gefuellt.saturating_sub(1) as f64;
        for c in 0..k_aktiv {
            let roh = &self.ein_roh[c];
            let ziel = &mut self.ein[c];
            let m_c = m.min(ziel.len());
            for (i, z) in ziel[..m_c].iter_mut().enumerate() {
                let x = (self.ein_pos + i as f64 * schritt).min(max_pos);
                let j = x as usize;
                let f = (x - j as f64) as f32;
                let a = roh[j];
                let b = roh.get(j + 1).copied().unwrap_or(a);
                *z = a + (b - a) * f;
            }
        }
        self.ein_pos = (self.ein_pos + m as f64 * schritt).min(max_pos);
        let weg = (self.ein_pos.floor().max(0.0) as usize).min(self.ein_gefuellt.saturating_sub(1));
        if weg > 0 {
            for roh in self.ein_roh.iter_mut().take(k_aktiv) {
                roh.copy_within(weg..self.ein_gefuellt, 0);
            }
            self.ein_gefuellt -= weg;
            self.ein_pos -= weg as f64;
        }
        self.midi.clear();
        if m > 0 {
            for e in midi {
                if self.midi.len() < self.midi.capacity() {
                    let o = ((e.offset as f64 * self.faktor).round() as usize).min(m - 1) as u32;
                    self.midi.push(MidiEin { offset: o, ..*e });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sinus durch das Band: Dauer und Tonhöhe folgen der Geschwindigkeit.
    fn lauf(faktor: f64, hz: f64, n_aus: usize, block: usize) -> Vec<f32> {
        let sr = 48000.0;
        let mut b = Bandlauf::neu();
        b.faktor_setzen(faktor);
        let mut erzeugt = 0usize;
        let mut aus = Vec::new();
        while aus.len() < n_aus {
            let m = b.bedarf(block);
            let (l, r) = b.ziel(m);
            for i in 0..m {
                let x = (std::f64::consts::TAU * hz * (erzeugt + i) as f64 / sr).sin() as f32 * 0.5;
                l[i] = x;
                r[i] = -x;
            }
            erzeugt += m;
            b.angehaengt(m);
            let (mut l, mut r) = (vec![0f32; block], vec![0f32; block]);
            b.ausgeben(&mut l, &mut r);
            for i in 0..block {
                assert_eq!(l[i], -r[i]);
            }
            aus.extend_from_slice(&l);
        }
        // der Kern läuft nur um die halbe Filterbreite voraus
        let soll = aus.len() as f64 * faktor;
        assert!((erzeugt as f64 - soll).abs() < 70.0, "{erzeugt} interne Frames für {} am Ausgang", aus.len());
        aus
    }

    #[test]
    fn tonhoehe_und_pegel() {
        for (faktor, block) in [(1.25, 256usize), (0.5, 100), (2.0, 1024), (0.8, 37), (1.0595, 4096)] {
            let aus = lauf(faktor, 440.0, 48000, block);
            // Soll: Sinus mit 440 · Faktor Hz, Phase 0 am Anfang
            let mut fehler = 0f64;
            for (i, v) in aus.iter().enumerate().skip(200).take(40000) {
                let soll = (std::f64::consts::TAU * 440.0 * faktor * i as f64 / 48000.0).sin() * 0.5;
                fehler = fehler.max((*v as f64 - soll).abs());
            }
            assert!(fehler < 2e-3, "Faktor {faktor}: größter Fehler {fehler}");
        }
    }

    /// Schneller: was über der neuen halben Abtastrate läge, wird weggefiltert statt gespiegelt.
    #[test]
    fn kein_spiegeln() {
        // 15 kHz bei doppelter Geschwindigkeit wären 30 kHz: muss still sein
        let aus = lauf(2.0, 15000.0, 24000, 512);
        let spitze = aus.iter().skip(500).fold(0f32, |m, x| m.max(x.abs()));
        assert!(spitze < 0.01, "Spitze {spitze}");
        // 8 kHz werden 16 kHz: bleibt
        let aus = lauf(2.0, 8000.0, 24000, 512);
        let spitze = aus.iter().skip(500).fold(0f32, |m, x| m.max(x.abs()));
        // (16 kHz bei 48 kHz: drei Samples je Schwingung, die größten liegen bei 0,5 · sin 60°)
        assert!(spitze > 0.42, "Spitze {spitze}");
    }

    /// W3d: `eingang_umrechnen` ist über Blockgrenzen hinweg phasenstetig (keine Sprünge).
    #[test]
    fn eingang_phasenstetig_ueber_bloecke() {
        let sr = 48000.0;
        let mut b = Bandlauf::neu();
        b.faktor_setzen(1.25);
        let mut gesamt = Vec::new();
        let mut t = 0usize;
        for _ in 0..40 {
            let n = 128;
            let ein: Vec<f32> = (0..n).map(|i| (std::f64::consts::TAU * 440.0 * (t + i) as f64 / sr).sin() as f32 * 0.5).collect();
            t += n;
            let m = b.bedarf(n);
            b.eingang_umrechnen(n, m, &[&ein], &[]);
            let (_, _, ein_aus, _) = b.teile(m);
            gesamt.extend_from_slice(&ein_aus[0][..m]);
            b.angehaengt(m);
            let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
            b.ausgeben(&mut l, &mut r);
        }
        // Nach dem Vorlauf darf es keinen Blockgrenzen-Sprung geben (440 Hz / 1,25 = 352 Hz → max Schritt ≈ 0,023)
        let max_sprung = gesamt[200..].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
        assert!(max_sprung < 0.04, "Sprung im umgerechneten Eingang: {max_sprung}");
    }
}
