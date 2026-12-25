//! Samples: dekodieren, auf die Engine-Rate umrechnen, dehnen/verschieben, zwischenspeichern.
//!
//! Alles hier läuft in Hintergrund-Threads ([`Werkstatt`]). Ergebnis ist ein
//! [`Gerendert`] je (Inhalt, Zeitfaktor, Halbtöne, Modus, Rate, Flex-Marker). Bis es fertig ist, spielt
//! der Clip still; danach tauscht die Steuerung die Clip-Liste der Spur atomar aus.
use crate::clips::Gerendert;
use osynth_modell::{Inhalt, StretchModus};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};

/// Dekodiertes Sample in Originalrate, nicht verschränkt.
pub(crate) struct Roh {
    pub kanaele: Vec<Vec<f32>>,
    pub rate: u32,
}

/// Datei dekodieren. WAV über `hound` (sicher, alle PCM- und Float-Formate), sonst `symphonia`
/// (FLAC, MP3, OGG/Vorbis, AIFF und WAV als Rückfall). NaN/Inf im Inhalt werden zu 0.
pub(crate) fn dekodieren(pfad: &Path) -> Result<Roh, String> {
    let ist_wav = pfad.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("wav")).unwrap_or(false);
    let mut roh = if ist_wav {
        match wav_lesen(pfad) {
            Ok(r) => r,
            Err(_) => symphonia_lesen(pfad)?,
        }
    } else {
        symphonia_lesen(pfad)?
    };
    // symphonia 0.5.5 liefert bei AIFF zwei Frames zu viel: Länge aus dem COMM-Block nehmen
    if let Some(n) = aiff_frames(pfad) {
        for k in roh.kanaele.iter_mut() {
            k.truncate(n);
        }
    }
    for k in roh.kanaele.iter_mut() {
        for x in k.iter_mut() {
            if !x.is_finite() {
                *x = 0.0;
            }
        }
    }
    if roh.kanaele.is_empty() || roh.rate == 0 {
        return Err(format!("{}: keine Audiodaten", pfad.display()));
    }
    Ok(roh)
}

/// Anzahl der Sample-Frames aus dem COMM-Block einer AIFF/AIFC-Datei.
fn aiff_frames(pfad: &Path) -> Option<usize> {
    use std::io::Read;
    let mut f = std::fs::File::open(pfad).ok()?;
    let mut kopf = [0u8; 12];
    f.read_exact(&mut kopf).ok()?;
    if &kopf[0..4] != b"FORM" || !(&kopf[8..12] == b"AIFF" || &kopf[8..12] == b"AIFC") {
        return None;
    }
    // COMM steht praktisch immer vorn; höchstens 64 KiB durchsuchen
    let mut rest = Vec::new();
    f.take(65536).read_to_end(&mut rest).ok()?;
    let mut i = 0;
    while i + 8 <= rest.len() {
        let id = &rest[i..i + 4];
        let groesse = u32::from_be_bytes(rest[i + 4..i + 8].try_into().ok()?) as usize;
        if id == b"COMM" {
            let d = rest.get(i + 8..i + 14)?;
            return Some(u32::from_be_bytes(d[2..6].try_into().ok()?) as usize);
        }
        i += 8 + groesse + (groesse & 1);
    }
    None
}

fn wav_lesen(pfad: &Path) -> Result<Roh, String> {
    let mut r = hound::WavReader::open(pfad).map_err(|e| e.to_string())?;
    let spec = r.spec();
    let k = spec.channels.max(1) as usize;
    let werte: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().collect::<Result<_, _>>().map_err(|e| e.to_string())?,
        hound::SampleFormat::Int => {
            let skala = 1.0 / (1u64 << (spec.bits_per_sample.clamp(1, 32) - 1)) as f32;
            r.samples::<i32>().map(|s| s.map(|v| v as f32 * skala)).collect::<Result<_, _>>().map_err(|e| e.to_string())?
        }
    };
    let mut kanaele = vec![Vec::with_capacity(werte.len() / k); k];
    for (i, v) in werte.into_iter().enumerate() {
        kanaele[i % k].push(v);
    }
    Ok(Roh { kanaele, rate: spec.sample_rate })
}

fn symphonia_lesen(pfad: &Path) -> Result<Roh, String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
    use symphonia::core::errors::Error;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let datei = std::fs::File::open(pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    let mss = MediaSourceStream::new(Box::new(datei), Default::default());
    let mut hint = Hint::new();
    if let Some(e) = pfad.extension().and_then(|e| e.to_str()) {
        hint.with_extension(e);
    }
    let probe = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| format!("{}: Format nicht erkannt ({e})", pfad.display()))?;
    let mut format = probe.format;
    let spur = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| format!("{}: keine Audiospur", pfad.display()))?;
    let spur_id = spur.id;
    let mut rate = spur.codec_params.sample_rate.unwrap_or(0);
    let mut dec = symphonia::default::get_codecs()
        .make(&spur.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("{}: Codec ({e})", pfad.display()))?;
    let mut kanaele: Vec<Vec<f32>> = Vec::new();
    let mut puf: Option<SampleBuffer<f32>> = None;
    loop {
        let paket = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(e) => return Err(format!("{}: {e}", pfad.display())),
        };
        if paket.track_id() != spur_id {
            continue;
        }
        match dec.decode(&paket) {
            Ok(b) => {
                let spec = *b.spec();
                rate = spec.rate;
                let k = spec.channels.count().max(1);
                if kanaele.len() != k {
                    kanaele = vec![Vec::new(); k];
                }
                let sb = match &mut puf {
                    Some(sb) if sb.capacity() >= b.capacity() => sb,
                    _ => puf.insert(SampleBuffer::<f32>::new(b.capacity() as u64, spec)),
                };
                sb.copy_interleaved_ref(b);
                for (i, v) in sb.samples().iter().enumerate() {
                    kanaele[i % k].push(*v);
                }
            }
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(format!("{}: {e}", pfad.display())),
        }
    }
    Ok(Roh { kanaele, rate })
}

const RESAMPLE_Z: usize = 32;
const RESAMPLE_BETA: f64 = 9.0;
const MAX_UMRECHNEN_SAMPLES: usize = 64_000_000;
const MAX_RATIONAL_UP: u32 = 1024;

/// 1D-Kaiser-Sinc-Basistabelle (`O = 1024` Stützstellen je Nullstelle) für schnellen Bau von
/// Polyphasen-Tabellen beliebiger Verhältnisse.
const RESAMPLE_TAB_O: usize = 1024;

fn resample_basis_tab() -> &'static [f64] {
    static TAB: std::sync::OnceLock<Box<[f64]>> = std::sync::OnceLock::new();
    TAB.get_or_init(|| {
        let i0b = bessel_i0(RESAMPLE_BETA);
        (0..=RESAMPLE_Z * RESAMPLE_TAB_O + 1)
            .map(|i| {
                let t = i as f64 / RESAMPLE_TAB_O as f64;
                let sinc = if t == 0.0 { 1.0 } else { (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t) };
                let u = t / RESAMPLE_Z as f64;
                let w = if u >= 1.0 { 0.0 } else { bessel_i0(RESAMPLE_BETA * (1.0 - u * u).sqrt()) / i0b };
                sinc * w
            })
            .collect::<Vec<f64>>()
            .into_boxed_slice()
    })
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// Zusammenhängende Polyphasen-FIR-Bank für exakte rationale Abtastratenverhältnisse (`down / up`).
/// Jede Phase hat `taps` Koeffizienten (Vielfaches von 8, `fc` bereits eingerechnet) für
/// verzweigungsfreie SIMD-Skalarprodukte.
struct PolyphaseBank {
    down: u32,
    up: u32,
    half: usize,
    taps: usize,
    coeffs: Box<[f32]>,
}

impl PolyphaseBank {
    fn neu(down: u32, up: u32) -> Self {
        let r = up as f64 / down as f64;
        let fc = r.min(1.0) * 0.97;
        let breite = RESAMPLE_Z as f64 / fc;
        let half = breite.ceil() as usize;
        let taps = (2 * half + 2 + 7) & !7;
        let i0b = bessel_i0(RESAMPLE_BETA);
        let up_u = up as usize;
        let mut coeffs = vec![0.0f32; up_u * taps];
        for phase in 0..up_u {
            let frac = phase as f64 / up as f64;
            let row = &mut coeffs[phase * taps..(phase + 1) * taps];
            for (tap, slot) in row.iter_mut().enumerate() {
                let k_rel = tap as isize - half as isize;
                let d = (frac - k_rel as f64).abs() * fc;
                if d < RESAMPLE_Z as f64 {
                    let sinc = if d == 0.0 { 1.0 } else { (std::f64::consts::PI * d).sin() / (std::f64::consts::PI * d) };
                    let u = d / RESAMPLE_Z as f64;
                    let w = bessel_i0(RESAMPLE_BETA * (1.0 - u * u).sqrt()) / i0b;
                    *slot = (fc * sinc * w) as f32;
                }
            }
        }
        PolyphaseBank { down, up, half, taps, coeffs: coeffs.into_boxed_slice() }
    }
}

fn rational_bank(down: u32, up: u32) -> Arc<PolyphaseBank> {
    static BANKS: std::sync::OnceLock<Mutex<HashMap<(u32, u32), Arc<PolyphaseBank>>>> = std::sync::OnceLock::new();
    let map = BANKS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(b) = map.lock().unwrap_or_else(|e| e.into_inner()).get(&(down, up)).cloned() {
        return b;
    }
    let neu = Arc::new(PolyphaseBank::neu(down, up));
    let mut g = map.lock().unwrap_or_else(|e| e.into_inner());
    if g.len() > 64 {
        g.clear();
    }
    g.entry((down, up)).or_insert_with(|| neu.clone()).clone()
}

/// Polyphasen-Tabelle für beliebige Verhältnisse (`phases + 1` Zeilen × `taps`, linear zwischen
/// benachbarten Phasen interpoliert).
struct PolyphaseInterp {
    phases: usize,
    half: usize,
    taps: usize,
    coeffs: Box<[f32]>,
}

impl PolyphaseInterp {
    fn neu(fc: f64) -> Self {
        let breite = RESAMPLE_Z as f64 / fc;
        let half = breite.ceil() as usize;
        let taps = (2 * half + 2 + 7) & !7;
        let phases = ((512.0 * fc).ceil() as usize).clamp(64, 512).next_power_of_two().min(512);
        let tab = resample_basis_tab();
        let max_i = RESAMPLE_Z * RESAMPLE_TAB_O;
        let mut coeffs = vec![0.0f32; (phases + 1) * taps];
        let inv_p = 1.0 / phases as f64;
        for phase in 0..=phases {
            let frac = phase as f64 * inv_p;
            let row = &mut coeffs[phase * taps..(phase + 1) * taps];
            for (tap, slot) in row.iter_mut().enumerate() {
                let k_rel = tap as isize - half as isize;
                let p = (frac - k_rel as f64).abs() * fc * RESAMPLE_TAB_O as f64;
                let idx = p as usize;
                if idx < max_i {
                    let f = p - idx as f64;
                    *slot = ((tab[idx] + (tab[idx + 1] - tab[idx]) * f) * fc) as f32;
                }
            }
        }
        PolyphaseInterp { phases, half, taps, coeffs: coeffs.into_boxed_slice() }
    }
}

fn upsample_poly() -> &'static PolyphaseInterp {
    static UP: std::sync::OnceLock<PolyphaseInterp> = std::sync::OnceLock::new();
    UP.get_or_init(|| PolyphaseInterp::neu(0.97))
}

#[inline]
fn dot_f32_scalar(a: &[f32], b: &[f32]) -> f32 {
    let mut s0 = 0.0f32;
    let mut s1 = 0.0f32;
    let mut s2 = 0.0f32;
    let mut s3 = 0.0f32;
    for (ca, cb) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        s0 += ca[0] * cb[0];
        s1 += ca[1] * cb[1];
        s2 += ca[2] * cb[2];
        s3 += ca[3] * cb[3];
    }
    (s0 + s1) + (s2 + s3)
}

#[inline]
fn dot_f32_dual_scalar(x: &[f32], h0: &[f32], h1: &[f32]) -> (f32, f32) {
    let (mut a0, mut a1, mut a2, mut a3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let (mut b0, mut b1, mut b2, mut b3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for ((cx, c0), c1) in x.chunks_exact(4).zip(h0.chunks_exact(4)).zip(h1.chunks_exact(4)) {
        a0 += cx[0] * c0[0];
        b0 += cx[0] * c1[0];
        a1 += cx[1] * c0[1];
        b1 += cx[1] * c1[1];
        a2 += cx[2] * c0[2];
        b2 += cx[2] * c1[2];
        a3 += cx[3] * c0[3];
        b3 += cx[3] * c1[3];
    }
    ((a0 + a1) + (a2 + a3), (b0 + b1) + (b2 + b3))
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn hsum256_ps(v: std::arch::x86_64::__m256) -> f32 {
    use std::arch::x86_64::*;
    let hi = _mm256_extractf128_ps(v, 1);
    let lo = _mm256_castps256_ps128(v);
    let sum128 = _mm_add_ps(lo, hi);
    let shuf = _mm_movehdup_ps(sum128);
    let sums = _mm_add_ps(sum128, shuf);
    let shuf2 = _mm_movehl_ps(shuf, sums);
    _mm_cvtss_f32(_mm_add_ss(sums, shuf2))
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn resample_rational_innen_avx2(
    x: &[f32],
    coeffs: &[f32],
    aus: &mut [f32],
    mut base: usize,
    mut phase: usize,
    up: usize,
    q_step: usize,
    r_step: usize,
    half: usize,
    taps: usize,
) -> (usize, usize) {
    use std::arch::x86_64::*;
    let x_ptr = x.as_ptr();
    let c_ptr = coeffs.as_ptr();
    for dst in aus.iter_mut() {
        let start = base - half;
        let a = unsafe { x_ptr.add(start) };
        let b = unsafe { c_ptr.add(phase * taps) };
        let mut acc0 = _mm256_setzero_ps();
        let mut acc1 = _mm256_setzero_ps();
        let mut acc2 = _mm256_setzero_ps();
        let mut acc3 = _mm256_setzero_ps();
        let mut k = 0usize;
        while k + 32 <= taps {
            unsafe {
                acc0 = _mm256_fmadd_ps(_mm256_loadu_ps(a.add(k)), _mm256_loadu_ps(b.add(k)), acc0);
                acc1 = _mm256_fmadd_ps(_mm256_loadu_ps(a.add(k + 8)), _mm256_loadu_ps(b.add(k + 8)), acc1);
                acc2 = _mm256_fmadd_ps(_mm256_loadu_ps(a.add(k + 16)), _mm256_loadu_ps(b.add(k + 16)), acc2);
                acc3 = _mm256_fmadd_ps(_mm256_loadu_ps(a.add(k + 24)), _mm256_loadu_ps(b.add(k + 24)), acc3);
            }
            k += 32;
        }
        while k + 8 <= taps {
            unsafe {
                acc0 = _mm256_fmadd_ps(_mm256_loadu_ps(a.add(k)), _mm256_loadu_ps(b.add(k)), acc0);
            }
            k += 8;
        }
        let sum = _mm256_add_ps(_mm256_add_ps(acc0, acc1), _mm256_add_ps(acc2, acc3));
        *dst = unsafe { hsum256_ps(sum) };
        base += q_step;
        phase += r_step;
        if phase >= up {
            phase -= up;
            base += 1;
        }
    }
    (base, phase)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn resample_interp_innen_avx2(
    x: &[f32],
    coeffs: &[f32],
    aus: &mut [f32],
    j_start: usize,
    inv_r: f64,
    phases: usize,
    half: usize,
    taps: usize,
) {
    use std::arch::x86_64::*;
    let x_ptr = x.as_ptr();
    let c_ptr = coeffs.as_ptr();
    let phases_f = phases as f64;
    let max_phase = phases - 1;
    for (off, dst) in aus.iter_mut().enumerate() {
        let t = (j_start + off) as f64 * inv_r;
        let base = t as usize;
        let pf = (t - base as f64) * phases_f;
        let phase = (pf as usize).min(max_phase);
        let alpha = (pf - phase as f64) as f32;
        let start = base - half;
        let xp = unsafe { x_ptr.add(start) };
        let h0p = unsafe { c_ptr.add(phase * taps) };
        let h1p = unsafe { h0p.add(taps) };
        let mut a0 = _mm256_setzero_ps();
        let mut a1 = _mm256_setzero_ps();
        let mut b0 = _mm256_setzero_ps();
        let mut b1 = _mm256_setzero_ps();
        let mut k = 0usize;
        while k + 16 <= taps {
            unsafe {
                let vx0 = _mm256_loadu_ps(xp.add(k));
                a0 = _mm256_fmadd_ps(vx0, _mm256_loadu_ps(h0p.add(k)), a0);
                b0 = _mm256_fmadd_ps(vx0, _mm256_loadu_ps(h1p.add(k)), b0);
                let vx1 = _mm256_loadu_ps(xp.add(k + 8));
                a1 = _mm256_fmadd_ps(vx1, _mm256_loadu_ps(h0p.add(k + 8)), a1);
                b1 = _mm256_fmadd_ps(vx1, _mm256_loadu_ps(h1p.add(k + 8)), b1);
            }
            k += 16;
        }
        while k + 8 <= taps {
            unsafe {
                let vx = _mm256_loadu_ps(xp.add(k));
                a0 = _mm256_fmadd_ps(vx, _mm256_loadu_ps(h0p.add(k)), a0);
                b0 = _mm256_fmadd_ps(vx, _mm256_loadu_ps(h1p.add(k)), b0);
            }
            k += 8;
        }
        let s0 = unsafe { hsum256_ps(_mm256_add_ps(a0, a1)) };
        let s1 = unsafe { hsum256_ps(_mm256_add_ps(b0, b1)) };
        *dst = s0 + (s1 - s0) * alpha;
    }
}

fn umrechnen_rational(x: &[f32], bank: &PolyphaseBank) -> Vec<f32> {
    let r = bank.up as f64 / bank.down as f64;
    let n_f = (x.len() as f64 * r).round();
    if !(n_f > 0.0 && n_f <= MAX_UMRECHNEN_SAMPLES as f64) {
        return Vec::new();
    }
    let n_aus = n_f as usize;
    let mut aus = vec![0.0f32; n_aus];
    let up = bank.up as usize;
    let down = bank.down as usize;
    let q_step = down / up;
    let r_step = down % up;
    let half = bank.half;
    let taps = bank.taps;
    let x_len = x.len();

    let rand_sample = |base: usize, phase: usize| -> f32 {
        let row = &bank.coeffs[phase * taps..(phase + 1) * taps];
        let k_start = base as isize - half as isize;
        let t0 = (-k_start).max(0) as usize;
        let t1 = ((x_len as isize - k_start).clamp(0, taps as isize)) as usize;
        let mut s = 0.0f32;
        for tap in t0..t1 {
            s += x[(k_start + tap as isize) as usize] * row[tap];
        }
        s
    };

    let mut j = 0usize;
    let mut base = 0usize;
    let mut phase = 0usize;

    // Linker Rand (`base < half`)
    while j < n_aus && base < half {
        aus[j] = rand_sample(base, phase);
        j += 1;
        base += q_step;
        phase += r_step;
        if phase >= up {
            phase -= up;
            base += 1;
        }
    }

    // Innenbereich: garantiert `base >= half` und `base - half + taps <= x_len`
    let j_innen_ende = if x_len >= taps {
        let max_base = x_len - (taps - half);
        let lim = (((max_base as u64 + 1) * bank.up as u64 - 1) / bank.down as u64 + 1) as usize;
        lim.min(n_aus)
    } else {
        j
    };

    if j < j_innen_ende {
        #[cfg(target_arch = "x86_64")]
        let benutzt_avx2 = std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma");
        #[cfg(not(target_arch = "x86_64"))]
        let benutzt_avx2 = false;

        if benutzt_avx2 {
            #[cfg(target_arch = "x86_64")]
            {
                let (nb, np) = unsafe {
                    resample_rational_innen_avx2(
                        x,
                        &bank.coeffs,
                        &mut aus[j..j_innen_ende],
                        base,
                        phase,
                        up,
                        q_step,
                        r_step,
                        half,
                        taps,
                    )
                };
                base = nb;
                phase = np;
            }
        } else {
            for dst in &mut aus[j..j_innen_ende] {
                let start = base - half;
                *dst = dot_f32_scalar(&x[start..start + taps], &bank.coeffs[phase * taps..(phase + 1) * taps]);
                base += q_step;
                phase += r_step;
                if phase >= up {
                    phase -= up;
                    base += 1;
                }
            }
        }
        j = j_innen_ende;
    }

    // Rechter Rand
    while j < n_aus {
        aus[j] = rand_sample(base, phase);
        j += 1;
        base += q_step;
        phase += r_step;
        if phase >= up {
            phase -= up;
            base += 1;
        }
    }
    aus
}

fn umrechnen_poly_interp(x: &[f32], r: f64, poly: &PolyphaseInterp) -> Vec<f32> {
    let n_f = (x.len() as f64 * r).round();
    if !(n_f > 0.0 && n_f <= MAX_UMRECHNEN_SAMPLES as f64) {
        return Vec::new();
    }
    let n_aus = n_f as usize;
    let mut aus = vec![0.0f32; n_aus];
    let inv_r = 1.0 / r;
    let phases = poly.phases;
    let phases_f = phases as f64;
    let max_phase = phases - 1;
    let half = poly.half;
    let taps = poly.taps;
    let x_len = x.len();

    let rand_sample = |j: usize| -> f32 {
        let t = j as f64 * inv_r;
        let base = t as usize;
        let pf = (t - base as f64) * phases_f;
        let phase = (pf as usize).min(max_phase);
        let alpha = (pf - phase as f64) as f32;
        let h0 = &poly.coeffs[phase * taps..(phase + 1) * taps];
        let h1 = &poly.coeffs[(phase + 1) * taps..(phase + 2) * taps];
        let k_start = base as isize - half as isize;
        let t0 = (-k_start).max(0) as usize;
        let t1 = ((x_len as isize - k_start).clamp(0, taps as isize)) as usize;
        let (mut s0, mut s1) = (0.0f32, 0.0f32);
        for tap in t0..t1 {
            let v = x[(k_start + tap as isize) as usize];
            s0 += v * h0[tap];
            s1 += v * h1[tap];
        }
        s0 + (s1 - s0) * alpha
    };

    let mut j = 0usize;
    while j < n_aus && ((j as f64 * inv_r) as usize) < half {
        aus[j] = rand_sample(j);
        j += 1;
    }

    let j_innen_ende = if x_len >= taps {
        let max_base = x_len - (taps - half);
        let mut e = (((max_base + 1) as f64 * r).floor() as usize).min(n_aus);
        while e > j && (((e - 1) as f64 * inv_r) as usize) > max_base {
            e -= 1;
        }
        e
    } else {
        j
    };

    if j < j_innen_ende {
        #[cfg(target_arch = "x86_64")]
        let benutzt_avx2 = std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma");
        #[cfg(not(target_arch = "x86_64"))]
        let benutzt_avx2 = false;

        if benutzt_avx2 {
            #[cfg(target_arch = "x86_64")]
            unsafe {
                resample_interp_innen_avx2(x, &poly.coeffs, &mut aus[j..j_innen_ende], j, inv_r, phases, half, taps);
            }
        } else {
            for (off, dst) in aus[j..j_innen_ende].iter_mut().enumerate() {
                let t = (j + off) as f64 * inv_r;
                let base = t as usize;
                let pf = (t - base as f64) * phases_f;
                let phase = (pf as usize).min(max_phase);
                let alpha = (pf - phase as f64) as f32;
                let start = base - half;
                let (s0, s1) = dot_f32_dual_scalar(
                    &x[start..start + taps],
                    &poly.coeffs[phase * taps..(phase + 1) * taps],
                    &poly.coeffs[(phase + 1) * taps..(phase + 2) * taps],
                );
                *dst = s0 + (s1 - s0) * alpha;
            }
        }
        j = j_innen_ende;
    }

    while j < n_aus {
        aus[j] = rand_sample(j);
        j += 1;
    }
    aus
}

/// Bandbegrenzte Abtastratenwandlung (Kaiser-gefensterter Sinc, 32 Nullstellen je Seite,
/// zusammenhängende Polyphasen-FIR-Bank mit AVX2-FMA). Für die Vorbereitung im Hintergrund,
/// nicht für den Audio-Thread.
pub(crate) fn umrechnen(x: &[f32], von: u32, nach: u32) -> Vec<f32> {
    if von == nach || x.is_empty() || von == 0 || nach == 0 {
        return x.to_vec();
    }
    let g = gcd_u32(von, nach);
    let down = von / g;
    let up = nach / g;
    let r = nach as f64 / von as f64;
    if up <= MAX_RATIONAL_UP && r >= 0.05 {
        let bank = rational_bank(down, up);
        return umrechnen_rational(x, &bank);
    }
    umrechnen_um(x, r)
}

/// Wie [`umrechnen`], mit freiem Verhältnis `r` = Ausgangslänge / Eingangslänge (Varispeed
/// wie ein Band: `r` < 1 ist schneller und höher).
pub(crate) fn umrechnen_um(x: &[f32], r: f64) -> Vec<f32> {
    if x.is_empty() || !(r.is_finite() && r > 0.0) || r == 1.0 {
        return x.to_vec();
    }
    if r >= 1.0 {
        return umrechnen_poly_interp(x, r, upsample_poly());
    }
    if r >= 0.05 {
        let poly = PolyphaseInterp::neu(r * 0.97);
        return umrechnen_poly_interp(x, r, &poly);
    }
    // Extremes Herunterrechnen (r < 0.05): skalarer Rückfall ohne große Polyphasen-Tabelle
    let tab = resample_basis_tab();
    let fc = r * 0.97;
    let breite = RESAMPLE_Z as f64 / fc;
    let n_f = (x.len() as f64 * r).round();
    if !(n_f > 0.0 && n_f <= MAX_UMRECHNEN_SAMPLES as f64) {
        return Vec::new();
    }
    let n_aus = n_f as usize;
    let mut aus = Vec::with_capacity(n_aus);
    let last = x.len() as i64 - 1;
    let max_i = RESAMPLE_Z * RESAMPLE_TAB_O;
    for j in 0..n_aus {
        let t = j as f64 / r;
        let k0 = ((t - breite).ceil() as i64).max(0);
        let k1 = ((t + breite).floor() as i64).min(last);
        let mut s = 0.0;
        for k in k0..=k1 {
            let p = (t - k as f64).abs() * fc * RESAMPLE_TAB_O as f64;
            let i = p as usize;
            if i >= max_i {
                continue;
            }
            let f = p - i as f64;
            s += x[k as usize] as f64 * (tab[i] + (tab[i + 1] - tab[i]) * f);
        }
        aus.push((s * fc) as f32);
    }
    aus
}

fn bessel_i0(x: f64) -> f64 {
    let mut s = 1.0;
    let mut t = 1.0;
    for k in 1..60 {
        t *= (x / 2.0) / k as f64;
        s += t * t;
    }
    s
}

/// Schlüssel des Render-Caches.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct RenderSchluessel {
    pub inhalt: Inhalt,
    /// Zeitfaktor × 10⁹
    pub zeitfaktor: i64,
    /// Halbtöne × 10⁶
    pub halbtoene: i64,
    /// 0 = Rhythmisch, 1 = Tonal; bei Faktor 1, 0 Halbtönen und ohne Flex immer 0 (keine Dehnung)
    pub modus: u8,
    pub rate: u32,
    /// Flex Time (OSY-55): wirksame Marker als (Original, Ziel) in Mikrosekunden; leer = kein Flex
    pub flex: Vec<(i64, i64)>,
    /// Entlang der Tempo-Karte gedehnt (OSY-23) statt mit festem Zeitfaktor
    pub karte: Option<KartenSchluessel>,
    /// Danach wie ein Band umgerechnet (OSY-22): Geschwindigkeit × 10⁹, 10⁹ = unverändert
    pub band: i64,
    /// Nicht-destruktiv rückwärts (OSY-130): spiegelt das Quell-Audio vor Dehnung/Flex/Trim
    pub rueckwaerts: bool,
}

/// Ausschnitt der Tempo-Karte, entlang dessen ein Clip gedehnt wird. Alles in Millionsteln,
/// damit gleiche Karten gleiche Schlüssel geben.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct KartenSchluessel {
    /// Schlag, an dem der Inhalt bei 0 s steht
    pub b0: i64,
    /// Originaltempo des Clips
    pub qt: i64,
    /// Stücke `(von, bis, Tempo am Anfang, Tempo am Ende)`
    pub stuecke: Vec<(i64, i64, i64, i64)>,
}

const EINS: i64 = 1_000_000_000;

impl RenderSchluessel {
    /// Festes Projekttempo `tempo`, ohne Varispeed.
    #[allow(dead_code)] // Tests
    pub fn neu(a: &osynth_modell::AudioClip, tempo: f64, rate: u32) -> Self {
        RenderSchluessel::fest(a, a.zeitfaktor(tempo), None, rate)
    }

    /// Entlang der Tempo-Karte: Inhalt 0 bei Schlag `b0`, Originaltempo `qt`.
    pub fn karte(a: &osynth_modell::AudioClip, b0: f64, qt: f64, stuecke: &[osynth_modell::TempoStueck], band: Option<f64>, rate: u32) -> Self {
        let mio = |x: f64| (x * 1e6).round() as i64;
        let mut k = RenderSchluessel::fest(a, 1.0, band, rate);
        k.karte = Some(KartenSchluessel { b0: mio(b0), qt: mio(qt), stuecke: stuecke.iter().map(|s| (mio(s.von), mio(s.bis), mio(s.bpm_von), mio(s.bpm_bis))).collect() });
        k.modus = match a.modus {
            StretchModus::Rhythmisch => 0,
            StretchModus::Tonal => 1,
        };
        k
    }

    /// Die Lage des Inhalts aus dem Schlüssel (dieselbe, mit der gerendert wird).
    pub fn warp(&self) -> Option<crate::tempoclips::Warp> {
        let k = self.karte.as_ref()?;
        let mut stuecke: Vec<osynth_modell::TempoStueck> = k
            .stuecke
            .iter()
            .map(|&(von, bis, a, e)| osynth_modell::TempoStueck { von: von as f64 / 1e6, bis: bis as f64 / 1e6, bpm_von: a as f64 / 1e6, bpm_bis: e as f64 / 1e6, sek_von: 0.0 })
            .filter(|s| s.bis > s.von && s.bpm_von > 0.0 && s.bpm_bis > 0.0)
            .collect();
        let mut sek = 0.0;
        for s in stuecke.iter_mut() {
            s.sek_von = sek;
            sek += s.sekunden_bis(s.bis);
        }
        Some(crate::tempoclips::Warp { b0: k.b0 as f64 / 1e6, qt: (k.qt as f64 / 1e6).max(1.0), stuecke })
    }

    fn band(&self) -> Option<f64> {
        (self.band != EINS && self.band > 0).then(|| self.band as f64 / 1e9)
    }

    /// Fester Zeitfaktor `zeitfaktor`; `band` = danach wie ein Band auf diese Geschwindigkeit.
    pub fn fest(a: &osynth_modell::AudioClip, zeitfaktor: f64, band: Option<f64>, rate: u32) -> Self {
        let zf = (zeitfaktor * 1e9).round() as i64;
        let ht = if a.halbtoene.is_finite() { (a.halbtoene * 1e6).round() as i64 } else { 0 };
        let abb = a.flex_abbildung();
        let flex: Vec<(i64, i64)> = if abb.wirksam() {
            abb.punkte.iter().map(|p| ((p.quelle_s * 1e6).round() as i64, (p.ziel_s * 1e6).round() as i64)).collect()
        } else {
            Vec::new()
        };
        let modus = if zf == 1_000_000_000 && ht == 0 && flex.is_empty() {
            0
        } else {
            match a.modus {
                StretchModus::Rhythmisch => 0,
                StretchModus::Tonal => 1,
            }
        };
        let band = band.filter(|v| v.is_finite() && *v > 0.0).map(|v| (v * 1e9).round() as i64).unwrap_or(EINS);
        RenderSchluessel { inhalt: a.sample.inhalt.clone(), zeitfaktor: zf, halbtoene: ht, modus, rate, flex, karte: None, band, rueckwaerts: a.rueckwaerts }
    }

    /// Die Flex-Abbildung aus dem Schlüssel (dieselbe, mit der gerendert wird).
    fn flex_abbildung(&self) -> osynth_modell::FlexAbbildung {
        let marker: Vec<osynth_modell::FlexMarker> = self
            .flex
            .iter()
            .map(|&(q, z)| osynth_modell::FlexMarker { quelle_s: q as f64 / 1e6, ziel_s: z as f64 / 1e6 })
            .collect();
        osynth_modell::FlexAbbildung::aus_markern(&marker)
    }

    fn zeitfaktor(&self) -> f64 {
        self.zeitfaktor as f64 / 1e9
    }

    #[cfg_attr(not(feature = "stretch"), allow(dead_code))]
    fn halbtoene(&self) -> f64 {
        self.halbtoene as f64 / 1e6
    }

    #[cfg_attr(not(feature = "stretch"), allow(dead_code))]
    fn modus(&self) -> StretchModus {
        if self.modus == 1 { StretchModus::Tonal } else { StretchModus::Rhythmisch }
    }

    fn gedehnt(&self) -> bool {
        self.zeitfaktor != 1_000_000_000 || self.halbtoene != 0 || !self.flex.is_empty() || self.karte.is_some()
    }

    /// Stützpunkte `(Eingangs-Frame, Ausgangs-Frame)` der Dehnung entlang der Karte, mit Flex
    /// zusammengesetzt: Original → Clipinhalt (Flex) → Zeit auf der Karte. Streng steigend,
    /// mit (0, 0) und dem Ende des Eingangs.
    fn karten_abbildung(&self, n_in: usize) -> Option<Vec<(f64, f64)>> {
        let w = self.warp()?;
        let flex = self.flex_abbildung();
        let sr = self.rate.max(1) as f64;
        let ende_s = n_in as f64 / sr;
        let inhalt_ende = flex.ziel(ende_s);
        // Stützstellen im Original: Flex-Marker und die Grenzen der Karte
        let mut q: Vec<f64> = flex.punkte.iter().map(|p| p.quelle_s).collect();
        q.extend(w.stuetzen(inhalt_ende).into_iter().map(|(inhalt, _)| flex.quelle(inhalt)));
        q.retain(|x| x.is_finite() && *x > 0.0 && *x < ende_s);
        q.sort_by(|a, b| a.total_cmp(b));
        let mut punkte = vec![(0.0, 0.0)];
        for x in q.into_iter().chain(std::iter::once(ende_s)) {
            let p = (x * sr, w.sekunden(flex.ziel(x)) * sr);
            let v = *punkte.last().expect("nie leer");
            if p.0 > v.0 + 0.5 && p.1 > v.1 + 1e-3 {
                punkte.push(p);
            } else if x == ende_s && punkte.len() > 1 {
                // Ende fällt auf den letzten Stützpunkt: der bleibt
            }
        }
        // das Ende des Eingangs gehört immer dazu
        if punkte.last().map(|p| p.0) != Some(n_in as f64) {
            let aus = w.sekunden(inhalt_ende) * sr;
            let v = *punkte.last().expect("nie leer");
            if n_in as f64 > v.0 && aus > v.1 {
                punkte.push((n_in as f64, aus));
            }
        }
        Some(punkte)
    }
}

struct Auftrag {
    schluessel: RenderSchluessel,
    pfad: PathBuf,
    abbrechen: Arc<AtomicBool>,
}

pub(crate) struct Ergebnis {
    pub schluessel: RenderSchluessel,
    pub daten: Result<Arc<Gerendert>, String>,
    /// Länge des Originals in Frames der Engine-Rate
    pub original_frames: usize,
}

type Dekodiert = Arc<Mutex<HashMap<(Inhalt, u32), Arc<Gerendert>>>>;

/// Geteilter Cache für dekodierte und fertig gerenderte Samples (z. B. über alle Stems eines
/// Stem-Exports hinweg, sodass jede Datei höchstens einmal dekodiert, umgerechnet und gedehnt wird).
#[derive(Clone, Default)]
pub(crate) struct GeteilterSampleCache {
    dekodiert: Dekodiert,
    gerendert: Arc<Mutex<HashMap<RenderSchluessel, (Arc<Gerendert>, usize)>>>,
}

/// Hintergrund-Threads für Dekodieren und Rendern (starten erst beim ersten Auftrag).
pub(crate) struct Werkstatt {
    anzahl: usize,
    unbegrenzt: bool,
    dekodiert: Dekodiert,
    schlange: Arc<(Mutex<(VecDeque<Auftrag>, bool)>, Condvar)>,
    threads: Vec<std::thread::JoinHandle<()>>,
    tx: mpsc::Sender<Ergebnis>,
    pub ergebnisse: mpsc::Receiver<Ergebnis>,
}

impl Werkstatt {
    pub fn neu(anzahl: usize) -> Werkstatt {
        Werkstatt::neu_mit_dekodiert(anzahl, Arc::new(Mutex::new(HashMap::new())), false)
    }

    pub fn neu_mit_dekodiert(anzahl: usize, dekodiert: Dekodiert, unbegrenzt: bool) -> Werkstatt {
        let schlange: Arc<(Mutex<(VecDeque<Auftrag>, bool)>, Condvar)> = Arc::new((Mutex::new((VecDeque::new(), false)), Condvar::new()));
        let (tx, rx) = mpsc::channel();
        Werkstatt {
            anzahl: anzahl.max(1),
            unbegrenzt,
            dekodiert,
            schlange,
            threads: Vec::new(),
            tx,
            ergebnisse: rx,
        }
    }

    fn starten_falls_noetig(&mut self) {
        if !self.threads.is_empty() {
            return;
        }
        let unbegrenzt = self.unbegrenzt;
        self.threads = (0..self.anzahl)
            .map(|i| {
                let s = self.schlange.clone();
                let tx = self.tx.clone();
                let dek = self.dekodiert.clone();
                std::thread::Builder::new()
                    .name(format!("osynth-samples-{i}"))
                    .spawn(move || {
                        loop {
                            let a = {
                                let (m, cv) = &*s;
                                let mut q = m.lock().unwrap_or_else(|e| e.into_inner());
                                loop {
                                    if q.1 {
                                        return;
                                    }
                                    if let Some(a) = q.0.pop_front() {
                                        break a;
                                    }
                                    q = cv.wait(q).unwrap_or_else(|e| e.into_inner());
                                }
                            };
                            if a.abbrechen.load(Ordering::Relaxed) {
                                continue;
                            }
                            let mut original_frames = 0;
                            if let Some(daten) = rendern(&a, &dek, unbegrenzt, &mut original_frames) {
                                let _ = tx.send(Ergebnis { schluessel: a.schluessel, daten, original_frames });
                            }
                        }
                    })
                    .expect("Thread")
            })
            .collect();
    }

    fn auftrag(&mut self, a: Auftrag) {
        self.starten_falls_noetig();
        let (m, cv) = &*self.schlange;
        m.lock().unwrap_or_else(|e| e.into_inner()).0.push_back(a);
        cv.notify_one();
    }
}

impl Drop for Werkstatt {
    fn drop(&mut self) {
        if self.threads.is_empty() {
            return;
        }
        {
            let (m, cv) = &*self.schlange;
            m.lock().unwrap_or_else(|e| e.into_inner()).1 = true;
            cv.notify_all();
        }
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

/// `None` = abgebrochen.
fn rendern(a: &Auftrag, dek: &Dekodiert, unbegrenzt: bool, original_frames: &mut usize) -> Option<Result<Arc<Gerendert>, String>> {
    let k = &a.schluessel;
    let basis = {
        let vorhanden = dek.lock().unwrap_or_else(|e| e.into_inner()).get(&(k.inhalt.clone(), k.rate)).cloned();
        match vorhanden {
            Some(b) => b,
            None => {
                let roh = match dekodieren(&a.pfad) {
                    Ok(r) => r,
                    Err(e) => return Some(Err(e)),
                };
                if a.abbrechen.load(Ordering::Relaxed) {
                    return None;
                }
                if roh.kanaele.is_empty() || roh.kanaele[0].is_empty() || roh.rate == 0 {
                    return Some(Err("Audio-Datei enthält keine gültigen Frames".into()));
                }
                let mono = roh.kanaele.len() == 1;
                let l = umrechnen(&roh.kanaele[0], roh.rate, k.rate);
                let r = if mono { l.clone() } else { umrechnen(&roh.kanaele[1], roh.rate, k.rate) };
                let b = Arc::new(Gerendert { l, r, mono, zeitfaktor: 1.0, warp: None, band: None });
                let mut d = dek.lock().unwrap_or_else(|e| e.into_inner());
                // nur wenige dekodierte Originale behalten (außer im geteilten Export-Cache)
                if !unbegrenzt && d.len() > 16 {
                    d.clear();
                }
                d.insert((k.inhalt.clone(), k.rate), b.clone());
                b
            }
        }
    };
    *original_frames = basis.l.len().min(basis.r.len());
    if !k.gedehnt() && k.band().is_none() && !k.rueckwaerts {
        return Some(Ok(basis));
    }
    let mut eingang = [basis.l.clone(), basis.r.clone()];
    if k.rueckwaerts {
        // OSY-130: Quell-Audio vor Flex, Stretch, Tempo-Karte und Varispeed spiegeln,
        // damit Trimmen (`versatz_s`), Loops, Blenden und Flex-Marker exakt zusammenpassen.
        eingang[0].reverse();
        eingang[1].reverse();
    }
    let abbrechen = a.abbrechen.clone();
    let flex = k.flex_abbildung();
    let karte = k.karten_abbildung(eingang[0].len().max(eingang[1].len()));
    let aus = if !k.gedehnt() {
        eingang
    } else if let Some(punkte) = karte {
        entlang_der_karte(k, &eingang, punkte, &abbrechen)?
    } else {
        #[cfg(feature = "stretch")]
        let aus = {
            let abbrechen = abbrechen.clone();
            osynth_stretch::rendern_flex(&eingang, k.rate, k.modus(), k.zeitfaktor(), k.halbtoene(), &flex, &move || abbrechen.load(Ordering::Relaxed))?
        };
        #[cfg(not(feature = "stretch"))]
        let aus = ohne_stretch(&eingang, k.rate, k.zeitfaktor(), &flex, &abbrechen)?;
        aus
    };
    let [mut l, mut r] = aus;
    // Band (OSY-22): schneller = kürzer und höher, reine Umrechnung der fertigen Fassung
    if let Some(v) = k.band() {
        if abbrechen.load(Ordering::Relaxed) {
            return None;
        }
        r = if basis.mono { Vec::new() } else { umrechnen_um(&r, 1.0 / v) };
        l = umrechnen_um(&l, 1.0 / v);
        if basis.mono {
            r = l.clone();
        }
    }
    Some(Ok(Arc::new(Gerendert { l, r, mono: basis.mono, zeitfaktor: k.zeitfaktor(), warp: k.warp(), band: k.band() })))
}

/// Dehnen nach Stützpunkten `(Eingangs-Frame, Ausgangs-Frame)`.
fn entlang_der_karte(k: &RenderSchluessel, eingang: &[Vec<f32>; 2], punkte: Vec<(f64, f64)>, abbrechen: &Arc<AtomicBool>) -> Option<[Vec<f32>; 2]> {
    #[cfg(feature = "stretch")]
    {
        let abb = osynth_stretch::FrameAbbildung { punkte };
        let abbrechen = abbrechen.clone();
        osynth_stretch::rendern_abbildung(eingang, k.rate, k.modus(), k.halbtoene(), &abb, &move || abbrechen.load(Ordering::Relaxed))
    }
    #[cfg(not(feature = "stretch"))]
    {
        // Ersatz ohne Stretch-Bibliotheken: lineare Umrechnung entlang der Stützpunkte
        let _ = k;
        let n = punkte.last().map(|p| p.1.round().max(0.0) as usize).unwrap_or(0);
        let ein = |o: f64| -> f64 {
            let i = punkte.partition_point(|q| q.1 <= o).clamp(1, punkte.len().max(2) - 1);
            let (a, b) = (punkte[i - 1], punkte[i.min(punkte.len() - 1)]);
            if b.1 > a.1 { a.0 + (o - a.1) * (b.0 - a.0) / (b.1 - a.1) } else { a.0 }
        };
        let mut aus = [vec![0f32; n], vec![0f32; n]];
        for (c, a) in aus.iter_mut().enumerate() {
            for (i, s) in a.iter_mut().enumerate() {
                if i % 65536 == 0 && abbrechen.load(Ordering::Relaxed) {
                    return None;
                }
                let x = ein(i as f64).max(0.0);
                let j = x.floor() as usize;
                let f = (x - j as f64) as f32;
                let p = eingang[c].get(j).copied().unwrap_or(0.0);
                let q = eingang[c].get(j + 1).copied().unwrap_or(0.0);
                *s = p + (q - p) * f;
            }
        }
        Some(aus)
    }
}

/// Ersatz ohne Stretch-Bibliotheken: lineare Umrechnung (Tempo und Tonhöhe gekoppelt),
/// mit Flex stückweise nach der Abbildung.
#[cfg(not(feature = "stretch"))]
fn ohne_stretch(e: &[Vec<f32>; 2], rate: u32, zf: f64, flex: &osynth_modell::FlexAbbildung, abbrechen: &Arc<AtomicBool>) -> Option<[Vec<f32>; 2]> {
    let sr = rate.max(1) as f64;
    let n = (flex.ziel(e[0].len() as f64 / sr) * sr * zf).round() as usize;
    let mut aus = [vec![0f32; n], vec![0f32; n]];
    for (k, a) in aus.iter_mut().enumerate() {
        for (i, s) in a.iter_mut().enumerate() {
            if i % 65536 == 0 && abbrechen.load(Ordering::Relaxed) {
                return None;
            }
            let x = flex.quelle(i as f64 / zf / sr) * sr;
            let j = x.floor() as usize;
            let f = (x - j as f64) as f32;
            let p = e[k].get(j).copied().unwrap_or(0.0);
            let q = e[k].get(j + 1).copied().unwrap_or(0.0);
            *s = p + (q - p) * f;
        }
    }
    Some(aus)
}

/// Cache der gerenderten Samples (Steuerungs-Seite).
pub(crate) struct Samples {
    #[allow(dead_code)]
    pub rate: u32,
    gerendert: HashMap<RenderSchluessel, Arc<Gerendert>>,
    laufend: HashMap<RenderSchluessel, Arc<AtomicBool>>,
    pub fehler: HashMap<RenderSchluessel, String>,
    pfade: HashMap<Inhalt, PathBuf>,
    mono: HashMap<Inhalt, bool>,
    dauer: HashMap<Inhalt, f64>,
    /// zuletzt fertig gerenderte Fassungen je Sample (neueste zuerst): spielen weiter,
    /// solange eine neue Fassung (anderes Tempo, andere Tonhöhe) noch rendert
    letzte: HashMap<Inhalt, Vec<RenderSchluessel>>,
    werkstatt: Werkstatt,
    geteilt: Option<GeteilterSampleCache>,
}

impl Samples {
    #[allow(dead_code)]
    pub fn neu(rate: u32) -> Samples {
        Samples::neu_mit_cache(rate, None)
    }

    pub fn neu_mit_cache(rate: u32, geteilt: Option<GeteilterSampleCache>) -> Samples {
        let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 4) / 2;
        let werkstatt = match &geteilt {
            Some(c) => Werkstatt::neu_mit_dekodiert(n.max(1), c.dekodiert.clone(), true),
            None => Werkstatt::neu(n.max(1)),
        };
        Samples {
            rate,
            gerendert: HashMap::new(),
            laufend: HashMap::new(),
            fehler: HashMap::new(),
            pfade: HashMap::new(),
            mono: HashMap::new(),
            dauer: HashMap::new(),
            letzte: HashMap::new(),
            werkstatt,
            geteilt,
        }
    }

    pub fn pfad_merken(&mut self, inhalt: &Inhalt, pfad: PathBuf) {
        self.pfade.insert(inhalt.clone(), pfad);
    }

    /// Fertiges Sample zu einem Schlüssel holen oder das Rendern anstoßen.
    pub fn holen(&mut self, k: &RenderSchluessel) -> Option<Arc<Gerendert>> {
        if let Some(g) = self.gerendert.get(k) {
            return Some(g.clone());
        }
        if let Some(c) = &self.geteilt {
            let treffer = c.gerendert.lock().unwrap_or_else(|e| e.into_inner()).get(k).cloned();
            if let Some((d, original_frames)) = treffer {
                self.mono.insert(k.inhalt.clone(), d.mono);
                if original_frames > 0 && k.rate > 0 {
                    self.dauer.insert(k.inhalt.clone(), original_frames as f64 / k.rate as f64);
                }
                self.gerendert.insert(k.clone(), d.clone());
                let v = self.letzte.entry(k.inhalt.clone()).or_default();
                v.retain(|x| x != k);
                v.insert(0, k.clone());
                v.truncate(4);
                return Some(d);
            }
        }
        if !self.laufend.contains_key(k) && !self.fehler.contains_key(k)
            && let Some(pfad) = self.pfade.get(&k.inhalt).cloned() {
                let abbrechen = Arc::new(AtomicBool::new(false));
                self.laufend.insert(k.clone(), abbrechen.clone());
                self.werkstatt.auftrag(Auftrag { schluessel: k.clone(), pfad, abbrechen });
            }
        self.ersatz(k)
    }

    /// Länge des Samples in Sekunden (Original), sobald irgendeine Fassung fertig ist.
    pub fn dauer(&self, inhalt: &Inhalt) -> Option<f64> {
        self.dauer.get(inhalt).copied()
    }

    /// Vorige Fassung desselben Samples, bevorzugt mit gleicher Tonhöhe und gleichem Modus.
    fn ersatz(&self, k: &RenderSchluessel) -> Option<Arc<Gerendert>> {
        let v = self.letzte.get(&k.inhalt)?;
        let passend = v.iter().find(|x| x.halbtoene == k.halbtoene && x.modus == k.modus && x.rate == k.rate);
        passend
            .or_else(|| v.iter().find(|x| x.rate == k.rate))
            .and_then(|x| self.gerendert.get(x))
            .cloned()
    }

    pub fn mono(&self, inhalt: &Inhalt) -> Option<bool> {
        self.mono.get(inhalt).copied()
    }

    /// Fertige Ergebnisse einsammeln. Liefert die Schlüssel, die neu fertig (oder fehlerhaft) sind.
    pub fn einsammeln(&mut self) -> Vec<(RenderSchluessel, Option<String>)> {
        let mut neu = Vec::new();
        while let Ok(e) = self.werkstatt.ergebnisse.try_recv() {
            if self.laufend.remove(&e.schluessel).is_none() {
                continue; // abgebrochen und nicht mehr gebraucht
            }
            match e.daten {
                Ok(d) => {
                    if let Some(c) = &self.geteilt {
                        c.gerendert
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .insert(e.schluessel.clone(), (d.clone(), e.original_frames));
                    }
                    self.mono.insert(e.schluessel.inhalt.clone(), d.mono);
                    if e.original_frames > 0 && e.schluessel.rate > 0 {
                        self.dauer.insert(e.schluessel.inhalt.clone(), e.original_frames as f64 / e.schluessel.rate as f64);
                    }
                    self.gerendert.insert(e.schluessel.clone(), d);
                    let v = self.letzte.entry(e.schluessel.inhalt.clone()).or_default();
                    v.retain(|x| x != &e.schluessel);
                    v.insert(0, e.schluessel.clone());
                    v.truncate(4);
                    neu.push((e.schluessel, None));
                }
                Err(f) => {
                    self.fehler.insert(e.schluessel.clone(), f.clone());
                    neu.push((e.schluessel, Some(f)));
                }
            }
        }
        neu
    }

    /// Nicht mehr gebrauchte Aufträge abbrechen und alte Ergebnisse vergessen.
    pub fn aufraeumen(&mut self, gebraucht: &HashSet<RenderSchluessel>) {
        self.laufend.retain(|k, ab| {
            let behalten = gebraucht.contains(k);
            if !behalten {
                ab.store(true, Ordering::Relaxed);
            }
            behalten
        });
        // Ersatzfassungen der gebrauchten Samples bleiben, bis die neue fertig ist
        let inhalte: HashSet<&Inhalt> = gebraucht.iter().map(|k| &k.inhalt).collect();
        self.letzte.retain(|i, _| inhalte.contains(i));
        let ersatz: HashSet<RenderSchluessel> = self.letzte.values().flat_map(|v| v.iter().cloned()).collect();
        if self.gerendert.len() > gebraucht.len() + 8 {
            self.gerendert.retain(|k, _| gebraucht.contains(k) || ersatz.contains(k));
        }
        self.fehler.retain(|k, _| gebraucht.contains(k));
    }

    pub fn beschaeftigt(&self) -> bool {
        !self.laufend.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn umrechnen_erhaelt_sinus() {
        let von = 44100;
        let nach = 48000;
        let f = 1000.0;
        let x: Vec<f32> = (0..44100).map(|i| (std::f64::consts::TAU * f * i as f64 / von as f64).sin() as f32 * 0.5).collect();
        let y = umrechnen(&x, von, nach);
        assert_eq!(y.len(), 48000);
        let mut fehler = 0f64;
        for (j, v) in y.iter().enumerate().skip(200).take(47000) {
            let soll = (std::f64::consts::TAU * f * j as f64 / nach as f64).sin() * 0.5;
            fehler = fehler.max((*v as f64 - soll).abs());
        }
        assert!(fehler < 1e-3, "max. Fehler {fehler}");
    }

    #[test]
    fn polyphase_resampler_genauigkeit_und_stopband() {
        fn ref_kaiser(x: &[f32], r: f64, idx: &[usize]) -> Vec<f32> {
            let i0b = bessel_i0(RESAMPLE_BETA);
            let fc = r.min(1.0) * 0.97;
            let breite = RESAMPLE_Z as f64 / fc;
            let last = x.len() as i64 - 1;
            idx.iter()
                .map(|&j| {
                    let t = j as f64 / r;
                    let k0 = ((t - breite).ceil() as i64).max(0);
                    let k1 = ((t + breite).floor() as i64).min(last);
                    let mut s = 0.0f64;
                    for k in k0..=k1 {
                        let d = (t - k as f64).abs() * fc;
                        if d >= RESAMPLE_Z as f64 {
                            continue;
                        }
                        let sinc = if d == 0.0 { 1.0 } else { (std::f64::consts::PI * d).sin() / (std::f64::consts::PI * d) };
                        let u = d / RESAMPLE_Z as f64;
                        let w = bessel_i0(RESAMPLE_BETA * (1.0 - u * u).sqrt()) / i0b;
                        s += x[k as usize] as f64 * sinc * w;
                    }
                    (s * fc) as f32
                })
                .collect()
        }

        // Standard-Ratenpaare (rationale Polyphasen-Bank)
        for (von, nach) in [(44_100u32, 48_000u32), (48_000, 44_100), (96_000, 48_000), (48_000, 96_000), (44_100, 96_000), (88_200, 48_000)] {
            let n = 4096usize;
            let x: Vec<f32> = (0..n)
                .map(|i| {
                    let t = i as f64 / von as f64;
                    (0.4 * (std::f64::consts::TAU * 997.0 * t).sin() + 0.25 * (std::f64::consts::TAU * 7123.0 * t).cos()) as f32
                })
                .collect();
            let y = umrechnen(&x, von, nach);
            let r = nach as f64 / von as f64;
            assert_eq!(y.len(), (n as f64 * r).round() as usize);
            let punkte: Vec<usize> = (0..y.len()).step_by(17).collect();
            let soll = ref_kaiser(&x, r, &punkte);
            let max_err = punkte.iter().zip(&soll).map(|(&j, &s)| (y[j] - s).abs()).fold(0.0f32, f32::max);
            assert!(max_err < 1e-5, "{von}->{nach}: max_err={max_err}");
        }

        // Beliebige Verhältnisse (`umrechnen_um`) inkl. Aufwärts, Abwärts und Extremfall (< 0.05)
        let x: Vec<f32> = (0..4096)
            .map(|i| (0.45 * (std::f64::consts::TAU * 1100.0 * i as f64 / 48_000.0).sin() + 0.2 * (std::f64::consts::TAU * 5300.0 * i as f64 / 48_000.0).cos()) as f32)
            .collect();
        for r in [1.0 / 1.137, 1.2345, 0.37, 0.03] {
            let y = umrechnen_um(&x, r);
            let punkte: Vec<usize> = (0..y.len()).step_by(13).collect();
            let soll = ref_kaiser(&x, r, &punkte);
            let max_err = punkte.iter().zip(&soll).map(|(&j, &s)| (y[j] - s).abs()).fold(0.0f32, f32::max);
            assert!(max_err < 1e-5, "r={r}: max_err={max_err}");
        }

        // Stopband-Dämpfung 96 -> 48 kHz: 30 kHz muss um > 80 dB gedämpft sein
        let x96: Vec<f32> = (0..16_384).map(|i| (std::f64::consts::TAU * 30_000.0 * i as f64 / 96_000.0).sin() as f32).collect();
        let y48 = umrechnen(&x96, 96_000, 48_000);
        let spitze = y48[256..y48.len() - 256].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(spitze < 1e-4, "Stopband 30 kHz bei 96->48 kHz zu laut: {spitze}");

        // Kurze Puffer (Ränder ohne Innenbereich) dürfen nicht panicken
        for len in [1usize, 2, 5, 32, 65, 130] {
            let short = vec![0.25f32; len];
            let _ = umrechnen(&short, 44_100, 48_000);
            let _ = umrechnen(&short, 96_000, 48_000);
            let _ = umrechnen_um(&short, 0.87);
        }
    }

    #[test]
    fn wav_dekodieren() {
        let d = std::env::temp_dir().join(format!("osynth-dek-{}.wav", std::process::id()));
        let spec = hound::WavSpec { channels: 2, sample_rate: 44100, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&d, spec).unwrap();
        for i in 0..100 {
            w.write_sample(i * 1000).unwrap();
            w.write_sample(-i * 1000).unwrap();
        }
        w.finalize().unwrap();
        let r = dekodieren(&d).unwrap();
        assert_eq!(r.rate, 44100);
        assert_eq!(r.kanaele.len(), 2);
        assert!((r.kanaele[0][10] - 10000.0 / 8388608.0).abs() < 1e-7);
        assert!((r.kanaele[1][10] + 10000.0 / 8388608.0).abs() < 1e-7);
        let _ = std::fs::remove_file(d);
    }
}

#[cfg(test)]
mod aiff_tests {
    use super::*;

    #[test]
    fn aiff_genaue_laenge() {
        let d = std::env::temp_dir().join(format!("osynth-aiff-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let wav = d.join("q.wav");
        let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&wav, spec).unwrap();
        for i in 0..12345 {
            w.write_sample(((i % 100) * 100) as i16).unwrap();
        }
        w.finalize().unwrap();
        let aiff = d.join("q.aiff");
        let ok = std::process::Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-i"])
            .arg(&wav)
            .arg(&aiff)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            eprintln!("ffmpeg fehlt, übersprungen");
            return;
        }
        let roh = symphonia_lesen(&aiff).unwrap();
        eprintln!("symphonia allein: {} Frames", roh.kanaele[0].len());
        assert_eq!(aiff_frames(&aiff), Some(12345));
        assert_eq!(dekodieren(&aiff).unwrap().kanaele[0].len(), 12345);
        let _ = std::fs::remove_dir_all(d);
    }
}
