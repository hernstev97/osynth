//! Sample-Metadaten, Klanganalyse und konservative Loop-Erkennung.
//!
//! Gemeinsame Grundlage für:
//! * **Bibliothek-Vorschau (Teil A):** Länge, BPM, Tonart, Loop-Erkennung (konservativ: bei
//!   unsicheren Fällen aus) und Stretch-Modus („Rhythmisch“ für Drums).
//! * **Splice-Import (Teil B):** Einordnung nach Ordner, Dateiname und Klangmerkmalen
//!   (Länge, Hüllkurve, Transienten, 6-Band-Spektrum).
use crate::schlagworte::SampleEintrag;
use std::f32::consts::TAU;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Untere und obere Dauergrenze für einen echten Loop (Sekunden).
pub const LOOP_MIN_S: f64 = 0.8;
pub const LOOP_MAX_S: f64 = 68.0;

/// Gelesener `acid`-Chunk einer WAV-Datei (ACID / Sony / Splice).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AcidInfo {
    pub flags: u32,
    pub root_note: u16,
    pub beats: u32,
    pub meter_num: u16,
    pub meter_den: u16,
    pub tempo: f32,
}

impl AcidInfo {
    /// Bit 0 = One-Shot-Markierung im ACID-Header.
    pub fn ist_oneshot(&self) -> bool {
        (self.flags & 0x01) != 0
    }

    /// ACID-Loop mit plausibler Schlagzahl und Tempo.
    pub fn ist_loop(&self) -> bool {
        !self.ist_oneshot() && self.beats >= 2 && self.tempo.is_finite() && (40.0..=300.0).contains(&self.tempo)
    }
}

/// Schnelle WAV-Kopfdaten (ohne Audiodaten zu dekodieren).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WavMeta {
    pub abtastrate: u32,
    pub kanaele: u16,
    pub bits: u16,
    pub dauer_s: f64,
    pub acid: Option<AcidInfo>,
}

/// Liest `fmt `, `data` (geklemmt auf die echte Dateigröße!) und optional `acid` einer WAV-Datei.
pub fn wav_meta(pfad: &Path) -> Option<WavMeta> {
    let mut f = File::open(pfad).ok()?;
    let datei_len = f.metadata().ok()?.len();
    if datei_len < 12 {
        return None;
    }
    let mut kopf = [0u8; 12];
    f.read_exact(&mut kopf).ok()?;
    if &kopf[0..4] != b"RIFF" || &kopf[8..12] != b"WAVE" {
        return None;
    }
    let mut pos: u64 = 12;
    let mut rate = 0u32;
    let mut kanaele = 0u16;
    let mut bits = 0u16;
    let mut block_align = 0u16;
    let mut byte_rate = 0u32;
    let mut data_bytes: Option<u64> = None;
    let mut acid: Option<AcidInfo> = None;

    while pos + 8 <= datei_len {
        f.seek(SeekFrom::Start(pos)).ok()?;
        let mut ch = [0u8; 8];
        if f.read_exact(&mut ch).is_err() {
            break;
        }
        let cid = &ch[0..4];
        let csz = u32::from_le_bytes([ch[4], ch[5], ch[6], ch[7]]) as u64;
        let daten_start = pos + 8;
        let verfuegbar = datei_len.saturating_sub(daten_start);
        match cid {
            b"fmt " if csz >= 16 && verfuegbar >= 16 => {
                let mut b = [0u8; 16];
                if f.read_exact(&mut b).is_ok() {
                    kanaele = u16::from_le_bytes([b[2], b[3]]);
                    rate = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
                    byte_rate = u32::from_le_bytes([b[8], b[9], b[10], b[11]]);
                    block_align = u16::from_le_bytes([b[12], b[13]]);
                    bits = u16::from_le_bytes([b[14], b[15]]);
                }
            }
            b"data" => {
                // Streaming-WAVs tragen manchmal 0xFFFF_FFFF ein: immer auf echte Dateigröße klemmen
                data_bytes = Some(csz.min(verfuegbar));
            }
            b"acid" if csz >= 24 && verfuegbar >= 24 => {
                let mut b = [0u8; 24];
                if f.read_exact(&mut b).is_ok() {
                    acid = Some(AcidInfo {
                        flags: u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                        root_note: u16::from_le_bytes([b[4], b[5]]),
                        beats: u32::from_le_bytes([b[12], b[13], b[14], b[15]]),
                        meter_den: u16::from_le_bytes([b[16], b[17]]),
                        meter_num: u16::from_le_bytes([b[18], b[19]]),
                        tempo: f32::from_le_bytes([b[20], b[21], b[22], b[23]]),
                    });
                }
            }
            _ => {}
        }
        let weiter = csz.saturating_add(csz & 1);
        let naechste = daten_start.saturating_add(weiter);
        if naechste <= pos {
            break;
        }
        pos = naechste;
    }

    if rate == 0 || rate > MAX_AUDIO_SAMPLE_RATE || kanaele == 0 || (kanaele as usize) > MAX_AUDIO_CHANNELS {
        return None;
    }
    let db = data_bytes?;
    let dauer_s = if block_align > 0 {
        (db / block_align as u64) as f64 / rate as f64
    } else if byte_rate > 0 {
        db as f64 / byte_rate as f64
    } else {
        return None;
    };
    Some(WavMeta { abtastrate: rate, kanaele, bits, dauer_s, acid })
}

/// Gekürzte Audiodauer (WAV schnell + geklemmt, sonst `sitzung::audio_dauer`).
pub fn schnelle_dauer(pfad: &Path) -> Option<f64> {
    if pfad.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("wav") || e.eq_ignore_ascii_case("wave"))
        && let Some(m) = wav_meta(pfad)
        && m.dauer_s.is_finite()
        && m.dauer_s > 0.0
    {
        return Some(m.dauer_s);
    }
    crate::sitzung::audio_dauer(pfad).ok().filter(|d| d.is_finite() && *d > 0.0)
}

/// Klangmerkmale aus der Audio-Analyse (bis zu den ersten 12 s).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KlangMerkmale {
    pub dauer_s: f64,
    pub abtastrate: u32,
    pub spitze: f32,
    /// RMS je Viertel der analysierten Länge (0 = Anfang … 3 = Ende)
    pub viertel_rms: [f32; 4],
    /// Verhältnis End-Viertel zu lautestem Viertel (0…1)
    pub ausklang_verhaeltnis: f32,
    /// Zeit in ms vom Einsatz (>5 % Spitze) bis 80 % der Spitze
    pub anstieg_ms: f32,
    /// Spektrale Bandanteile (Summe ≈ 1,0): Sub (20–90), Low (90–250), LowMid (250–800),
    /// Mid (800–2500), HighMid (2500–6000), High (6000–20000 Hz)
    pub baender: [f32; 6],
    /// Spektraler Schwerpunkt in Hz
    pub schwerpunkt_hz: f32,
    /// Nulldurchgangsrate (0…1)
    pub zcr: f32,
    /// Merkmale aus `osynth-stretch`
    pub flachheit: f64,
    pub einsaetze_pro_s: f64,
    pub pegeltiefe_db: f64,
    pub rhythmisch: bool,
}

impl KlangMerkmale {
    /// Klingt der Klang über mehrere Viertel durch (kein einzelner kurzer Schlag mit langer Stille)?
    pub fn haelt_durch(&self) -> bool {
        let max_q = self.viertel_rms.iter().copied().fold(0.0f32, f32::max);
        if max_q <= 1e-5 {
            return false;
        }
        let aktiv = self.viertel_rms.iter().filter(|&&q| q >= max_q * 0.08).count();
        aktiv >= 3 && self.viertel_rms[3] >= max_q * 0.04
    }

    /// Steigende Hüllkurve (typisch für Riser/Uplifter).
    pub fn steigend(&self) -> bool {
        let q = self.viertel_rms;
        q[3] > q[0] * 2.5 && q[2] >= q[0] * 1.4 && q[3] > 0.01
    }
}

/// Analysiert höchstens die ersten 12 s einer Audiodatei (gestreamt, schnell).
pub fn klang_analysieren(pfad: &Path) -> Option<KlangMerkmale> {
    const MAX_ANALYSE_S: f64 = 12.0;
    let gesamt_dauer = schnelle_dauer(pfad);
    let (rate, mono, gelesene_dauer) = mono_anfang_lesen(pfad, MAX_ANALYSE_S)?;
    if mono.is_empty() || rate == 0 {
        return None;
    }
    let dauer_s = gesamt_dauer.unwrap_or(gelesene_dauer).max(gelesene_dauer);

    // 1. Spitze, ZCR, 4-Viertel-RMS, Anstieg
    let n = mono.len();
    let mut spitze = 0.0f32;
    let mut zc = 0usize;
    let mut prev = mono[0];
    for &x in &mono {
        let a = x.abs();
        if a > spitze {
            spitze = a;
        }
        if (x >= 0.0) != (prev >= 0.0) {
            zc += 1;
        }
        prev = x;
    }
    let zcr = zc as f32 / n.max(1) as f32;

    let mut viertel_rms = [0.0f32; 4];
    let q_len = (n / 4).max(1);
    for (qi, slot) in viertel_rms.iter_mut().enumerate() {
        let a = (qi * q_len).min(n);
        let b = if qi == 3 { n } else { ((qi + 1) * q_len).min(n) };
        if b > a {
            let sum: f64 = mono[a..b].iter().map(|&x| (x as f64) * (x as f64)).sum();
            *slot = (sum / (b - a) as f64).sqrt() as f32;
        }
    }
    let max_q = viertel_rms.iter().copied().fold(0.0f32, f32::max);
    let ausklang_verhaeltnis = if max_q > 1e-6 { viertel_rms[3] / max_q } else { 0.0 };

    // Anstieg: erste Stelle > 5 % Spitze bis erste Stelle > 80 % Spitze (Fenster-Hüllkurve 5 ms)
    let win = ((rate as f32 * 0.005).round() as usize).max(1);
    let mut start_idx = None;
    let mut peak_idx = None;
    let schwelle_start = spitze * 0.05;
    let schwelle_peak = spitze * 0.80;
    for (i, &x) in mono.iter().enumerate() {
        let a = x.abs();
        if start_idx.is_none() && a >= schwelle_start {
            start_idx = Some(i);
        }
        if start_idx.is_some() && a >= schwelle_peak {
            peak_idx = Some(i);
            break;
        }
    }
    let _ = win;
    let anstieg_ms = match (start_idx, peak_idx) {
        (Some(a), Some(b)) if b >= a => (b - a) as f32 * 1000.0 / rate as f32,
        _ => 0.0,
    };

    // 2. 6-Band-Spektrum + Schwerpunkt via Radix-2 FFT (2048 Punkte, bis zu 32 Fenster)
    let (baender, schwerpunkt_hz) = spektrum_analysieren(&mono, rate);

    // 3. osynth-stretch Merkmale (Flachheit, Einsätze/s, Pegeltiefe, Rhythmisch)
    let stereo = [mono.clone(), mono];
    let m = osynth_stretch::merkmale(&stereo, rate);

    Some(KlangMerkmale {
        dauer_s,
        abtastrate: rate,
        spitze,
        viertel_rms,
        ausklang_verhaeltnis,
        anstieg_ms,
        baender,
        schwerpunkt_hz,
        zcr,
        flachheit: m.flachheit,
        einsaetze_pro_s: m.einsaetze_pro_s,
        pegeltiefe_db: m.pegeltiefe_db,
        rhythmisch: m.rhythmisch(),
    })
}

/// Liest die ersten `max_s` Sekunden als Mono-`f32` (WAV über `hound`, sonst `symphonia`).
fn mono_anfang_lesen(pfad: &Path, max_s: f64) -> Option<(u32, Vec<f32>, f64)> {
    let ist_wav = pfad.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("wav") || e.eq_ignore_ascii_case("wave"));
    if ist_wav && let Some(r) = wav_mono_lesen(pfad, max_s) {
        return Some(r);
    }
    symphonia_mono_lesen(pfad, max_s)
}

const MAX_AUDIO_SAMPLE_RATE: u32 = 768_000;
const MAX_AUDIO_CHANNELS: usize = 64;
const MAX_AUDIO_FRAMES: usize = 120_000_000;
const MAX_AUDIO_SAMPLES: usize = MAX_AUDIO_FRAMES * 2;
const MAX_ANALYSE_FRAMES: usize = 12 * 192_000;
const MAX_INITIAL_CAPACITY: usize = 65_536;

fn sample_puffer_bereiten<'a>(
    puf: &'a mut Option<symphonia::core::audio::SampleBuffer<f32>>,
    b: &symphonia::core::audio::AudioBufferRef<'_>,
    k: usize,
) -> Option<&'a mut symphonia::core::audio::SampleBuffer<f32>> {
    let spec = *b.spec();
    let benoetigte_frames = b.capacity().max(b.frames());
    if benoetigte_frames > MAX_AUDIO_FRAMES {
        return None;
    }
    let benoetigte_samples = benoetigte_frames.checked_mul(k).filter(|&n| n <= MAX_AUDIO_SAMPLES)?;
    if puf.as_ref().is_none_or(|sb| sb.capacity() < benoetigte_samples) {
        *puf = Some(symphonia::core::audio::SampleBuffer::<f32>::new(benoetigte_frames as u64, spec));
    }
    puf.as_mut()
}

fn wav_mono_lesen(pfad: &Path, max_s: f64) -> Option<(u32, Vec<f32>, f64)> {
    if !(max_s.is_finite() && max_s > 0.0) {
        return None;
    }
    let mut r = hound::WavReader::open(pfad).ok()?;
    let spec = r.spec();
    let rate = spec.sample_rate;
    let k = spec.channels as usize;
    if rate == 0 || rate > MAX_AUDIO_SAMPLE_RATE || k == 0 || k > MAX_AUDIO_CHANNELS {
        return None;
    }
    let bytes_per_sample = match spec.sample_format {
        hound::SampleFormat::Float => {
            if spec.bits_per_sample != 32 {
                return None;
            }
            4usize
        }
        hound::SampleFormat::Int => {
            if spec.bits_per_sample == 0 || spec.bits_per_sample > 32 {
                return None;
            }
            (spec.bits_per_sample as usize).div_ceil(8).max(1)
        }
    };
    let max_frames = ((max_s * rate as f64).ceil() as usize).min(MAX_ANALYSE_FRAMES);
    if max_frames == 0 {
        return None;
    }
    let bytes_per_frame = k.saturating_mul(bytes_per_sample).max(1);
    let datei_frames = std::fs::metadata(pfad).map(|m| m.len() as usize / bytes_per_frame).unwrap_or(0);
    let anfang_kap = max_frames.min(r.duration() as usize).min(datei_frames).min(MAX_INITIAL_CAPACITY);
    let mut mono = Vec::with_capacity(anfang_kap);
    let mut sum = 0.0f32;
    let mut ch = 0usize;
    let inv_k = 1.0 / k as f32;
    match spec.sample_format {
        hound::SampleFormat::Float => {
            for s in r.samples::<f32>() {
                let v = match s {
                    Ok(v) if v.is_finite() => v,
                    Ok(_) => 0.0,
                    Err(_) => break,
                };
                sum += v;
                ch += 1;
                if ch == k {
                    mono.push(sum * inv_k);
                    sum = 0.0;
                    ch = 0;
                    if mono.len() >= max_frames {
                        break;
                    }
                }
            }
        }
        hound::SampleFormat::Int => {
            let skala = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
            for s in r.samples::<i32>() {
                let v = match s {
                    Ok(v) => v as f32 * skala,
                    Err(_) => break,
                };
                sum += v;
                ch += 1;
                if ch == k {
                    mono.push(sum * inv_k);
                    sum = 0.0;
                    ch = 0;
                    if mono.len() >= max_frames {
                        break;
                    }
                }
            }
        }
    }
    if mono.is_empty() {
        return None;
    }
    let d = mono.len() as f64 / rate as f64;
    Some((rate, mono, d))
}

fn symphonia_mono_lesen(pfad: &Path, max_s: f64) -> Option<(u32, Vec<f32>, f64)> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
    use symphonia::core::errors::Error;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    if !(max_s.is_finite() && max_s > 0.0) {
        return None;
    }
    let datei = File::open(pfad).ok()?;
    let mss = MediaSourceStream::new(Box::new(datei), Default::default());
    let mut hint = Hint::new();
    if let Some(e) = pfad.extension().and_then(|e| e.to_str()) {
        hint.with_extension(e);
    }
    let probe = symphonia::default::get_probe().format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default()).ok()?;
    let mut format = probe.format;
    let spur = format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL)?;
    let spur_id = spur.id;
    if let Some(r) = spur.codec_params.sample_rate
        && (r == 0 || r > MAX_AUDIO_SAMPLE_RATE)
    {
        return None;
    }
    if let Some(c) = spur.codec_params.channels
        && (c.count() == 0 || c.count() > MAX_AUDIO_CHANNELS)
    {
        return None;
    }
    let mut rate = spur.codec_params.sample_rate.unwrap_or(48_000);
    let mut dec = symphonia::default::get_codecs().make(&spur.codec_params, &DecoderOptions::default()).ok()?;
    let mut mono = Vec::new();
    let mut puf: Option<SampleBuffer<f32>> = None;
    loop {
        let paket = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) | Err(_) => break,
        };
        if paket.track_id() != spur_id {
            continue;
        }
        match dec.decode(&paket) {
            Ok(b) => {
                let spec = *b.spec();
                if spec.rate == 0 || spec.rate > MAX_AUDIO_SAMPLE_RATE {
                    return None;
                }
                let k = spec.channels.count();
                if k == 0 || k > MAX_AUDIO_CHANNELS {
                    return None;
                }
                rate = spec.rate;
                if b.frames() == 0 {
                    continue;
                }
                let max_frames = ((max_s * rate as f64).ceil() as usize).min(MAX_ANALYSE_FRAMES);
                if max_frames == 0 {
                    return None;
                }
                let sb = sample_puffer_bereiten(&mut puf, &b, k)?;
                sb.copy_interleaved_ref(b);
                let inv_k = 1.0 / k as f32;
                for frame in sb.samples().chunks_exact(k) {
                    let s: f32 = frame.iter().map(|&v| if v.is_finite() { v } else { 0.0 }).sum::<f32>() * inv_k;
                    mono.push(s);
                    if mono.len() >= max_frames {
                        let d = mono.len() as f64 / rate as f64;
                        return Some((rate, mono, d));
                    }
                }
            }
            Err(Error::DecodeError(_)) => continue,
            Err(_) => break,
        }
    }
    if mono.is_empty() {
        return None;
    }
    let d = mono.len() as f64 / rate as f64;
    Some((rate, mono, d))
}

/// 6-Band-Energieanteile und spektraler Schwerpunkt per Radix-2 FFT (2048 Punkte).
fn spektrum_analysieren(mono: &[f32], rate: u32) -> ([f32; 6], f32) {
    const N: usize = 2048;
    const GRENZEN: [f32; 7] = [20.0, 90.0, 250.0, 800.0, 2500.0, 6000.0, 20000.0];
    if mono.is_empty() || rate == 0 {
        return ([0.0; 6], 0.0);
    }
    let mut hann = [0.0f32; N];
    for (i, h) in hann.iter_mut().enumerate() {
        *h = 0.5 - 0.5 * (TAU * i as f32 / N as f32).cos();
    }
    let n_fenster = if mono.len() <= N { 1 } else { ((mono.len() - N) / (N / 2) + 1).min(32) };
    let schritt = if n_fenster <= 1 { 0 } else { (mono.len() - N) / (n_fenster - 1) };

    let mut re = [0.0f32; N];
    let mut im = [0.0f32; N];
    let mut band_sum = [0.0f64; 6];
    let mut gew_freq = 0.0f64;
    let mut gesamt_mag = 0.0f64;
    let df = rate as f32 / N as f32;

    for w in 0..n_fenster {
        let start = w * schritt;
        re.fill(0.0);
        im.fill(0.0);
        let ende = (start + N).min(mono.len());
        let mut e_win = 0.0f32;
        for (i, &s) in mono[start..ende].iter().enumerate() {
            let v = s * hann[i];
            re[i] = v;
            e_win += v * v;
        }
        if e_win < 1e-10 {
            continue;
        }
        fft_inplace(&mut re, &mut im);
        for k in 1..(N / 2) {
            let f = k as f32 * df;
            if f < GRENZEN[0] || f > GRENZEN[6] {
                continue;
            }
            let pwr = (re[k] as f64) * (re[k] as f64) + (im[k] as f64) * (im[k] as f64);
            let mag = pwr.sqrt();
            gew_freq += f as f64 * mag;
            gesamt_mag += mag;
            for b in 0..6 {
                if f >= GRENZEN[b] && f < GRENZEN[b + 1] {
                    band_sum[b] += pwr;
                    break;
                }
            }
        }
    }
    let total: f64 = band_sum.iter().sum();
    let mut baender = [0.0f32; 6];
    if total > 0.0 {
        for b in 0..6 {
            baender[b] = (band_sum[b] / total) as f32;
        }
    }
    let schwerpunkt = if gesamt_mag > 0.0 { (gew_freq / gesamt_mag) as f32 } else { 0.0 };
    (baender, schwerpunkt)
}

/// Einfache, allokationsfreie Cooley-Tukey-FFT (Radix-2, `re.len()` = Zweierpotenz).
fn fft_inplace(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let ang = -TAU / len as f32;
        let wlen_r = ang.cos();
        let wlen_i = ang.sin();
        let half = len / 2;
        let mut i = 0;
        while i < n {
            let (mut wr, mut wi) = (1.0f32, 0.0f32);
            for k in 0..half {
                let u_r = re[i + k];
                let u_i = im[i + k];
                let v_r = re[i + k + half] * wr - im[i + k + half] * wi;
                let v_i = re[i + k + half] * wi + im[i + k + half] * wr;
                re[i + k] = u_r + v_r;
                im[i + k] = u_i + v_i;
                re[i + k + half] = u_r - v_r;
                im[i + k + half] = u_i - v_i;
                let nwr = wr * wlen_r - wi * wlen_i;
                wi = wr * wlen_i + wi * wlen_r;
                wr = nwr;
            }
            i += len;
        }
        len <<= 1;
    }
}

// ---------------------------------------------------------------------------
// BPM, Tonart, Loop-Erkennung
// ---------------------------------------------------------------------------

/// Vollständige Einordnung eines Samples fürs Vorhören (Teil A) und für Tags.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SampleInfo {
    pub dauer_s: f64,
    pub bpm: Option<f64>,
    pub tonart: Option<String>,
    /// Nur `true`, wenn das Sample verlässlich ein echter Loop ist (bei Zweifel `false`).
    pub ist_loop: bool,
    /// Ganze Takte (4/4) oder 0,5 bei explizitem 2-Schlag-Loop, wenn `ist_loop`
    pub takte: Option<f64>,
    /// Länge in Schlägen (z. B. 4, 8, 16), wenn `ist_loop`
    pub schlaege: Option<f64>,
    /// Drums / Percussion → Stretch-Modus „Rhythmisch“
    pub ist_drums: bool,
    pub pack: Option<String>,
}

/// Zerlegt einen Pfad/Dateinamen in kleingeschriebene Wörter (trennt auch CamelCase und
/// Buchstaben↔Ziffern, z. B. „BongoHigh02“ → `["bongo", "high", "02"]`, „HiHatMult“ → `["hi", "hat", "mult"]`).
pub fn woerter(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for grob in text.split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()) {
        let klein = grob.to_lowercase();
        let chars: Vec<char> = grob.chars().collect();
        let mut start = 0usize;
        let mut teile = Vec::new();
        for i in 1..chars.len() {
            let prev = chars[i - 1];
            let cur = chars[i];
            let next = chars.get(i + 1).copied();
            let camel = (prev.is_lowercase() && cur.is_uppercase())
                || (prev.is_uppercase() && cur.is_uppercase() && next.is_some_and(char::is_lowercase));
            let zahl_wechsel = prev.is_ascii_digit() != cur.is_ascii_digit();
            if camel || zahl_wechsel {
                teile.push(chars[start..i].iter().collect::<String>().to_lowercase());
                start = i;
            }
        }
        teile.push(chars[start..].iter().collect::<String>().to_lowercase());
        if teile.len() > 1 {
            // Sowohl zusammengesetztes Wort (z. B. „hihat“, „drumloop“, „808s“) als auch Teilwörter behalten
            out.push(klein);
            for t in teile {
                if !t.is_empty() {
                    out.push(t);
                }
            }
        } else {
            out.push(klein);
        }
    }
    out
}

/// BPM aus Dateinamen und ggf. Elternordner / ACID-Chunk erkennen.
pub fn bpm_erkennen(pfad: &Path, dauer_s: f64, acid: Option<AcidInfo>) -> Option<(f64, BpmQuelle)> {
    let stamm = pfad.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    // 1. Explizites „bpm“ im Dateinamen („128bpm“, „BPM185“, „120_BPM“, „87,5bpm“)
    if let Some(t) = crate::sitzung::tempo::aus_bpm(&stamm) {
        return Some((t, BpmQuelle::NameBpm));
    }
    // 2. Freistehende Zahl 60..=200 im Dateinamen (unter Ausschluss typischer Gerätenummern)
    let kandidaten = bpm_zahlen(&stamm);
    if !kandidaten.is_empty() {
        // Erst Zahl bevorzugen, die sauber auf ganze Takte / Schläge zur Dauer passt
        if let Some(&t) = kandidaten.iter().find(|&&t| passt_takte(t, dauer_s, 0.12).is_some()) {
            return Some((t, BpmQuelle::NameZahlPasst));
        }
        // Bei genau einem Kandidaten auch ohne Takt-Treffer als Hinweis (z. B. One-Shot mit Tempo)
        if kandidaten.len() == 1 && !stamm.to_lowercase().contains("808") {
            let t = kandidaten[0];
            if passt_schlaege(t, dauer_s) {
                return Some((t, BpmQuelle::NameZahl));
            }
        }
    }
    // 3. Explizites Einzel-BPM in einem Elternordner (z. B. „Turbine_120bpm“, keine Spanne „150_-_170_BPM“)
    for komp in pfad.parent().into_iter().flat_map(|p| p.components()).rev().take(3) {
        let s = komp.as_os_str().to_string_lossy();
        if s.contains("_-_") || s.contains('-') && bpm_zahlen(&s).len() > 1 {
            continue;
        }
        if let Some(t) = crate::sitzung::tempo::aus_bpm(&s)
            && passt_takte(t, dauer_s, 0.15).is_some()
        {
            return Some((t, BpmQuelle::OrdnerBpm));
        }
    }
    // 4. ACID-Chunk (nur wenn als Loop markiert und zur Dauer passend)
    if let Some(a) = acid
        && a.ist_loop()
    {
        let t = a.tempo as f64;
        if passt_takte(t, dauer_s, 0.15).is_some() {
            return Some((t, BpmQuelle::Acid));
        }
    }
    // 5. Nur aus exakter Länge (70–180 BPM ganzzahlig auf ±0,005 BPM genau)
    if let Some(t) = crate::sitzung::tempo::aus_laenge(dauer_s) {
        return Some((t, BpmQuelle::Laenge));
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BpmQuelle {
    NameBpm,
    NameZahlPasst,
    NameZahl,
    OrdnerBpm,
    Acid,
    Laenge,
    Schlagwort,
}

fn bpm_zahlen(name: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let teile: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()).collect();
    for (idx, t) in teile.iter().enumerate() {
        if !t.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Ok(v) = t.parse::<u32>() else { continue };
        // Typische Gerätenamen / Jahreszahlen ausschließen
        if !(60..=200).contains(&v) || matches!(v, 101) {
            continue;
        }
        // Direkt nach „vol“, „v“, „no“, „nr“, „take“, „kit“, „bar“, „bars“, „pt“, „part“ ist es keine BPM
        if idx > 0 {
            let vor = teile[idx - 1].to_lowercase();
            if matches!(vor.as_str(), "vol" | "v" | "no" | "nr" | "take" | "kit" | "pt" | "part" | "bw" | "hv") {
                continue;
            }
        }
        out.push(v as f64);
    }
    out
}

fn passt_schlaege(tempo: f64, dauer_s: f64) -> bool {
    if !(tempo.is_finite() && tempo > 0.0 && dauer_s.is_finite() && dauer_s >= LOOP_MIN_S) {
        return false;
    }
    let schlaege = dauer_s * tempo / 60.0;
    schlaege >= 2.0 - 0.1 && (schlaege - schlaege.round()).abs() <= 0.08
}

/// Prüft, ob `dauer_s` bei `tempo` auf ganze Takte (4/4) aufgeht; gibt `(takte, schlaege)` zurück.
pub fn passt_takte(tempo: f64, dauer_s: f64, toleranz_schlaege: f64) -> Option<(f64, f64)> {
    if !(tempo.is_finite() && tempo >= 40.0 && tempo <= 300.0 && dauer_s.is_finite() && (LOOP_MIN_S..=LOOP_MAX_S).contains(&dauer_s)) {
        return None;
    }
    let schlaege = dauer_s * tempo / 60.0;
    // Standard-Taktlängen (4/4): 1, 2, 3, 4, 6, 8, 12, 16, 24, 32 Takte
    let kandidat_takte = (schlaege / 4.0).round();
    if (1.0..=32.0).contains(&kandidat_takte) {
        let soll_schlaege = kandidat_takte * 4.0;
        let tol = toleranz_schlaege.max(soll_schlaege * 0.008).min(0.25);
        if (schlaege - soll_schlaege).abs() <= tol {
            return Some((kandidat_takte, soll_schlaege));
        }
    }
    // Halber Takt (2 Schläge) nur wenn exakt
    if (schlaege - 2.0).abs() <= toleranz_schlaege.min(0.06) && dauer_s >= LOOP_MIN_S {
        return Some((0.5, 2.0));
    }
    None
}

/// Erkennt eine musikalische Tonart im Dateinamen (z. B. `Dm`, `F#m`, `Cmaj`, `Eb`, `G#`, `C`).
/// Gibt eine normierte Darstellung zurück (`C`, `Dm`, `F#m`, `Eb` …).
pub fn tonart_erkennen(dateiname: &str) -> Option<String> {
    let stamm = Path::new(dateiname).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| dateiname.to_string());
    // Tokens an Trennzeichen (aber `#` behalten!)
    let tokens: Vec<&str> = stamm
        .split(|c: char| matches!(c, '_' | '-' | ' ' | '.' | '(' | ')' | '[' | ']' | ',' | '/'))
        .filter(|s| !s.is_empty())
        .collect();

    // 1. Durchgang: explizite Moll/Dur-Angabe oder Vorzeichen (#/b), z. B. „Dm“, „F#min“, „D#maj“, „Bb“, „G#“
    //    Von hinten nach vorne suchen: bei Splice steht die Tonart fast immer am Ende!
    for i in (0..tokens.len()).rev() {
        let tok = tokens[i];
        // Zweiteilige Angabe: z. B. „C_minor“, „F#_maj“, „Eb_min“, „G_major“, „bb-min“
        if i + 1 < tokens.len()
            && let Some(qual) = tonart_zusatz(tokens[i + 1])
            && let Some(grund) = grundton_einzeln(tok, true)
        {
            return Some(format!("{grund}{qual}"));
        }
        if let Some(k) = tonart_token(tok, true, i == 0) {
            return Some(k);
        }
    }

    // 2. Durchgang: einzelner Großbuchstabe A..G als Grundton (z. B. „_C“, „_G“, „_F“, „_E_v2“)
    //    Konservativ: nicht bei „D_n_B“, „R_B“, „A_B“, nicht am Wortanfang von Phrasen.
    for i in (0..tokens.len()).rev() {
        let tok = tokens[i];
        if tok.len() != 1 {
            continue;
        }
        let b = tok.as_bytes()[0];
        if !(b'A'..=b'G').contains(&b) {
            continue;
        }
        // Nachbar-Schutz gegen „D n B“, „R B“, „A B“, „F X“
        let prev = i.checked_sub(1).and_then(|j| tokens.get(j)).map(|s| s.to_lowercase());
        let next = tokens.get(i + 1).map(|s| s.to_lowercase());
        if prev.as_deref() == Some("r") && b == b'B' {
            continue;
        }
        if prev.as_deref() == Some("n") && b == b'B' {
            continue;
        }
        if next.as_deref() == Some("n") && b == b'D' {
            continue;
        }
        if next.as_deref() == Some("x") && b == b'F' {
            continue;
        }
        // Nur am Ende oder vor typischen End-Markern („wet“, „dry“, „v2“, „1“, „loop“, „bpm“ …)
        let am_ende = i + 1 == tokens.len()
            || next.as_deref().is_some_and(|n| {
                matches!(n, "wet" | "dry" | "loop" | "shot" | "oneshot" | "v1" | "v2" | "v3" | "alt" | "clean" | "raw" | "full" | "var")
                    || n.ends_with("bpm")
                    || n.chars().all(|c| c.is_ascii_digit())
            });
        // Oder direkt nach BPM / „tonal“ / „key“ / „note“
        let nach_kontext = prev.as_deref().is_some_and(|p| {
            matches!(p, "key" | "note" | "tonal" | "pitch" | "tuned" | "root" | "808" | "chord" | "bass" | "synth" | "pad" | "lead")
                || p.ends_with("bpm")
                || (p.chars().all(|c| c.is_ascii_digit()) && p.parse::<u32>().is_ok_and(|v| (60..=200).contains(&v)))
        });
        if (am_ende || nach_kontext) && i > 0 {
            return Some((b as char).to_string());
        }
    }
    None
}

fn tonart_zusatz(s: &str) -> Option<&'static str> {
    match s.to_lowercase().as_str() {
        "m" | "min" | "minor" | "moll" => Some("m"),
        "maj" | "major" | "dur" => Some(""),
        _ => None,
    }
}

fn grundton_einzeln(tok: &str, erlaube_klein_vorzeichen: bool) -> Option<String> {
    let b = tok.as_bytes();
    if b.is_empty() || b.len() > 2 {
        return None;
    }
    let c0 = b[0] as char;
    let gross = matches!(c0, 'A'..='G');
    let klein = erlaube_klein_vorzeichen && matches!(c0, 'a'..='g');
    if !gross && !klein {
        return None;
    }
    let note = c0.to_ascii_uppercase();
    if b.len() == 1 {
        return Some(note.to_string());
    }
    match b[1] as char {
        '#' => Some(format!("{note}#")),
        'b' if gross || erlaube_klein_vorzeichen => Some(format!("{note}b")),
        _ => None,
    }
}

fn tonart_token(tok: &str, nur_explizit: bool, am_anfang: bool) -> Option<String> {
    let b = tok.as_bytes();
    if b.len() < 2 || b.len() > 8 {
        return None;
    }
    let c0 = b[0] as char;
    if !matches!(c0, 'A'..='G' | 'a'..='g') {
        return None;
    }
    let gross = matches!(c0, 'A'..='G');
    let note = c0.to_ascii_uppercase();
    let (acc, rest) = match b.get(1).copied().map(|x| x as char) {
        Some('#') => ("#", &tok[2..]),
        Some('b') if gross && (tok.len() == 2 || matches!(tok[2..].to_lowercase().as_str(), "m" | "min" | "minor" | "maj" | "major")) => ("b", &tok[2..]),
        _ => ("", &tok[1..]),
    };
    let rest_klein = rest.to_lowercase();
    let qual = match rest_klein.as_str() {
        "" => {
            if nur_explizit && acc.is_empty() {
                return None;
            }
            // „Ab“, „Eb“, „Bb“, „Db“, „Gb“ (nur großgeschrieben, damit engl. „ab“ nicht matcht)
            if acc == "b" && !gross {
                return None;
            }
            // „AB_…“ ganz am Anfang ist fast immer ein Pack-Kürzel (AudeoBox u. ä.), am Ende aber Tonart Ab
            if acc == "b" && note == 'A' && am_anfang {
                return None;
            }
            ""
        }
        "m" => {
            // „Am“, „Dm“, „Em“ nur wenn erster Buchstabe groß ODER mit Vorzeichen (#/b), sonst englisches „am“
            if !gross && acc.is_empty() {
                return None;
            }
            "m"
        }
        "min" | "minor" => "m",
        "maj" | "major" => "",
        _ => return None,
    };
    Some(format!("{note}{acc}{qual}"))
}

/// Ist dieses Sample laut Pfad/Name/Analyse perkussiv (Drums → Stretch-Modus „Rhythmisch“)?
pub fn ist_drums(pfad: &Path, eintrag: Option<&SampleEintrag>, klang: Option<&KlangMerkmale>) -> bool {
    let gesamt = pfad.to_string_lossy().to_lowercase();
    let w = woerter(&gesamt);
    if w.iter().any(|t| {
        matches!(
            t.as_str(),
            "drum" | "drums" | "kick" | "kicks" | "snare" | "snares" | "clap" | "claps" | "hat" | "hats" | "hihat" | "hihats" | "perc" | "percussion" | "top" | "toploop" | "break" | "breaks" | "beat" | "beats" | "shaker" | "tom" | "toms" | "cymbal" | "cymbals" | "becken" | "rim" | "cowbell" | "bongo" | "conga" | "fill" | "fills" | "beatbox" | "groove"
        )
    }) {
        // Ausnahme: „drum & bass“ Packname bei einem Vocal/Synth-Loop nicht als Drums werten
        let datei_w = woerter(&pfad.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
        let tonal_im_name = datei_w.iter().any(|t| matches!(t.as_str(), "vocal" | "vox" | "synth" | "pad" | "piano" | "keys" | "guitar" | "bass" | "melody" | "melodic" | "chord" | "chords" | "lead" | "arp"));
        if !tonal_im_name {
            return true;
        }
    }
    if let Some(e) = eintrag
        && e.schlagworte.iter().any(|s| matches!(s.to_lowercase().as_str(), "drums" | "drum-loop" | "percussion" | "kicks" | "snares" | "hi-hats"))
    {
        return true;
    }
    klang.is_some_and(|k| k.rhythmisch)
}

/// Konservative Analyse eines Samples für die Bibliothek-Vorschau.
/// `mit_audio`: führt bei Bedarf eine schnelle Audio-Analyse durch (nur im Hintergrund-Thread!).
pub fn analysieren(pfad: &Path, eintrag: Option<&SampleEintrag>, mit_audio: bool) -> SampleInfo {
    analysieren_mit_name(pfad, None, eintrag, mit_audio)
}

/// Wie [`analysieren`], erlaubt aber einen abweichenden Anzeigenamen (z. B. Projekt-Samples,
/// deren Datei auf der Platte nach ihrem BLAKE3-Inhalt heißt).
pub fn analysieren_mit_name(pfad: &Path, anzeigename: Option<&str>, eintrag: Option<&SampleEintrag>, mit_audio: bool) -> SampleInfo {
    let wav = pfad.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("wav") || e.eq_ignore_ascii_case("wave")).then(|| wav_meta(pfad)).flatten().or_else(|| wav_meta(pfad));
    let acid = wav.and_then(|w| w.acid);
    let dauer_s = wav.map(|w| w.dauer_s).or_else(|| eintrag.and_then(|e| e.dauer_s)).or_else(|| schnelle_dauer(pfad)).unwrap_or(0.0);

    let dateiname = anzeigename
        .map(String::from)
        .or_else(|| pfad.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_default();
    let name_pfad = match anzeigename {
        Some(n) => pfad.parent().map(|p| p.join(n)).unwrap_or_else(|| std::path::PathBuf::from(n)),
        None => pfad.to_path_buf(),
    };
    let datei_w = woerter(&dateiname);

    let bpm_fund = eintrag
        .and_then(|e| e.bpm)
        .filter(|b| b.is_finite() && (40.0..=300.0).contains(b))
        .map(|b| (b, BpmQuelle::Schlagwort))
        .or_else(|| bpm_erkennen(&name_pfad, dauer_s, acid));

    let tonart = eintrag.and_then(|e| e.tonart.clone()).or_else(|| tonart_erkennen(&dateiname));

    // Hinweise auf Loop bzw. One-Shot aus Name, Ordner und Tags
    let tag_loop = eintrag.and_then(|e| e.art.as_deref()).is_some_and(|a| a.eq_ignore_ascii_case("loop"));
    let tag_oneshot = eintrag.and_then(|e| e.art.as_deref()).is_some_and(|a| a.eq_ignore_ascii_case("one-shot") || a.eq_ignore_ascii_case("oneshot") || a.eq_ignore_ascii_case("fx"));

    let name_oneshot = ist_oneshot_name(&datei_w);
    let name_loop = !name_oneshot && ist_loop_name(&datei_w);
    let ordner_loop = !name_oneshot && ordner_ist_loop(pfad);
    let ordner_oneshot = !name_loop && ordner_ist_oneshot(pfad);
    let acid_oneshot = acid.is_some_and(|a| a.ist_oneshot());
    let acid_loop = acid.is_some_and(|a| a.ist_loop()) && !name_oneshot && !ordner_oneshot;

    // Audio-Analyse nur wenn nötig (unklarer Loop-Fall oder Drums-Bestimmung bei erkanntem Loop)
    let brauch_audio = mit_audio && (LOOP_MIN_S..=LOOP_MAX_S).contains(&dauer_s);
    let mut klang_cache: Option<KlangMerkmale> = None;
    let mut hole_klang = || -> Option<KlangMerkmale> {
        if klang_cache.is_none() && brauch_audio {
            klang_cache = klang_analysieren(pfad);
        }
        klang_cache
    };

    // Konservative Loop-Entscheidung („bei unsicheren Fällen lieber aus“)
    let mut ist_loop = false;
    let mut takte = None;
    let mut schlaege = None;
    let mut end_bpm = bpm_fund.map(|(b, _)| b);

    if (LOOP_MIN_S..=LOOP_MAX_S).contains(&dauer_s) && !tag_oneshot && !name_oneshot && !ordner_oneshot && !acid_oneshot {
        if let Some((bpm, quelle)) = bpm_fund {
            let explizit_loop = tag_loop || name_loop || ordner_loop || acid_loop;
            let tol = if explizit_loop { 0.14 } else { 0.06 };
            if let Some((t, s)) = passt_takte(bpm, dauer_s, tol) {
                let erlaubt = match quelle {
                    // Expliziter Loop (Tag, „loop“ im Namen, Ordner „Loops“, ACID-Loop) + ganze Takte → ja!
                    _ if explizit_loop => true,
                    // Explizites „120bpm“ im Namen (ohne One-Shot-Hinweis) + exakte Takte (1,2,4,8,16,32):
                    // Audio-Prüfung stellt sicher, dass es kein einzelner Schlag mit langer Stille ist.
                    BpmQuelle::NameBpm | BpmQuelle::NameZahlPasst | BpmQuelle::OrdnerBpm => {
                        let zweier = matches!(t as u32, 1 | 2 | 4 | 8 | 16 | 32);
                        zweier && (!brauch_audio || hole_klang().is_some_and(|k| k.haelt_durch() && !k.steigend()))
                    }
                    // Nur aus exakter Länge erraten (kein Name, kein Ordner, kein ACID): sehr streng!
                    BpmQuelle::Laenge => {
                        let zweier = matches!(t as u32, 1 | 2 | 4 | 8);
                        zweier && brauch_audio && hole_klang().is_some_and(|k| k.haelt_durch() && k.einsaetze_pro_s >= 1.8 && !k.steigend())
                    }
                    _ => false,
                };
                if erlaubt {
                    ist_loop = true;
                    takte = Some(t);
                    schlaege = Some(s);
                    end_bpm = Some(bpm);
                }
            }
        }
    }

    // Bei One-Shots kein erratenes Längen-Tempo anzeigen (verwirrt nur!)
    if !ist_loop && matches!(bpm_fund, Some((_, BpmQuelle::Laenge))) {
        end_bpm = None;
    }

    let klang_ref = if ist_loop { hole_klang() } else { klang_cache };
    let drums = ist_drums(&name_pfad, eintrag, klang_ref.as_ref());

    SampleInfo {
        dauer_s,
        bpm: end_bpm,
        tonart,
        ist_loop,
        takte,
        schlaege,
        ist_drums: drums,
        pack: eintrag.and_then(|e| e.pack.clone()),
    }
}

fn ist_oneshot_name(w: &[String]) -> bool {
    let hat_loop = w.iter().any(|t| matches!(t.as_str(), "loop" | "loops" | "toploop" | "drumloop" | "looper"));
    if hat_loop {
        return false;
    }
    // „one_shot“ / „oneshot“ / „shot“ / „hit“ / „riser“ / „impact“ …
    for i in 0..w.len() {
        let t = w[i].as_str();
        if t == "one" && w.get(i + 1).map(String::as_str) == Some("shot") {
            return true;
        }
        if matches!(
            t,
            "oneshot" | "oneshots" | "shot" | "shots" | "hit" | "hits" | "stab" | "stabs" | "riser" | "risers" | "impact" | "impacts" | "downer" | "downers" | "uplifter" | "downlifter" | "sweep" | "sweeps" | "whoosh" | "sfx" | "foley" | "swell" | "drop" | "tail" | "stinger" | "transition"
        ) {
            return true;
        }
    }
    false
}

fn ist_loop_name(w: &[String]) -> bool {
    w.iter().any(|t| matches!(t.as_str(), "loop" | "loops" | "toploop" | "drumloop" | "breakbeat" | "groove" | "vocalloops" | "drumloops" | "bassloops" | "synthloops" | "percloops"))
}

fn ordner_ist_loop(pfad: &Path) -> bool {
    for komp in pfad.parent().into_iter().flat_map(|p| p.components()).rev().take(4) {
        let w = woerter(&komp.as_os_str().to_string_lossy());
        // Nächster Ordner gewinnt: liegt „One_Shots“ näher als „Loops“, ist es kein Loop!
        if w.iter().any(|t| matches!(t.as_str(), "oneshot" | "oneshots" | "shot" | "shots" | "hits")) {
            return false;
        }
        if w.iter().any(|t| matches!(t.as_str(), "loop" | "loops" | "drumloops" | "toploops" | "breaks")) {
            return true;
        }
    }
    false
}

fn ordner_ist_oneshot(pfad: &Path) -> bool {
    for komp in pfad.parent().into_iter().flat_map(|p| p.components()).rev().take(3) {
        let s = komp.as_os_str().to_string_lossy();
        let w = woerter(&s);
        if w.iter().any(|t| matches!(t.as_str(), "loop" | "loops")) {
            return false;
        }
        if matches!(
            s.as_ref(),
            "Kicks" | "Snares und Claps" | "Snares" | "Claps und Snaps" | "Hi-Hats und Becken" | "Hi-Hats" | "Becken" | "Percussion" | "FX" | "Risers und Impacts" | "Atmos und Drones" | "Geräusche und Foley" | "Glitch und Sonstige" | "One-Shots" | "808" | "Beatbox"
        ) || w.iter().any(|t| matches!(t.as_str(), "oneshot" | "oneshots" | "shots" | "hits" | "foley" | "risers" | "impacts"))
        {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testaudio;

    #[test]
    fn tonart_aus_dateinamen() {
        assert_eq!(tonart_erkennen("OLIVERA_vocal_do_about_it_dry_80_Dm.wav").as_deref(), Some("Dm"));
        assert_eq!(tonart_erkennen("UKZ_150_Jazz_Progression_Grand_Piano_3_D#min.wav").as_deref(), Some("D#m"));
        assert_eq!(tonart_erkennen("ASO_tonal_loop_cute_01_178_D#maj.wav").as_deref(), Some("D#"));
        assert_eq!(tonart_erkennen("EX_WS_120_perc_loop_whale_low_tonal_G.wav").as_deref(), Some("G"));
        assert_eq!(tonart_erkennen("RKU_TDC_percussion_hit_one_shot_waaaa_G#.wav").as_deref(), Some("G#"));
        assert_eq!(tonart_erkennen("sp_synth_used_C.wav").as_deref(), Some("C"));
        assert_eq!(tonart_erkennen("JK_hardstyle_kick_note_05_05_E_v2.wav").as_deref(), Some("E"));
        assert_eq!(tonart_erkennen("AB_Drill_Trap_SVGAR_HiHat_Loop_Tried_150BPM.wav"), None);
        assert_eq!(tonart_erkennen("Drum_n_Bass_Loop_174.wav"), None);
        assert_eq!(tonart_erkennen("Alt_R_B_Loop_90.wav"), None);
        assert_eq!(tonart_erkennen("shs_mr_tape_snare_hater.wav"), None);
    }

    #[test]
    fn loop_erkennung_konservativ() {
        let tmp = tempfile::tempdir().unwrap();
        let sr = 48_000u32;
        // 1. Echter 2-Takt-Drum-Loop (4,0 s bei 120 BPM)
        let loop_p = tmp.path().join("Loops/Drums/Break_120bpm_Am.wav");
        std::fs::create_dir_all(loop_p.parent().unwrap()).unwrap();
        testaudio::wav(&loop_p, sr, sr as usize * 4, testaudio::sinus(sr, 220.0, 0.4));
        let info = analysieren(&loop_p, None, true);
        assert!(info.ist_loop, "echter Loop nicht erkannt: {info:?}");
        assert_eq!(info.bpm, Some(120.0));
        assert_eq!(info.takte, Some(2.0));
        assert_eq!(info.schlaege, Some(8.0));
        assert_eq!(info.tonart.as_deref(), Some("Am"));
        assert!(info.ist_drums);

        // 2. Kurzer Kick One-Shot (0,4 s) → niemals Loop
        let kick_p = tmp.path().join("Kicks/Kick_120bpm.wav");
        std::fs::create_dir_all(kick_p.parent().unwrap()).unwrap();
        testaudio::wav(&kick_p, sr, (sr as f64 * 0.4) as usize, testaudio::sinus(sr, 60.0, 0.5));
        let info_k = analysieren(&kick_p, None, true);
        assert!(!info_k.ist_loop, "kurzer Kick darf kein Loop sein");

        // 3. Gepaddeter One-Shot (2,0 s lang, aber nur erste 0,2 s Klang, Rest Stille) im neutralen Ordner
        let pad_shot = tmp.path().join("Ablage/Hit_120bpm.wav");
        std::fs::create_dir_all(pad_shot.parent().unwrap()).unwrap();
        testaudio::wav(&pad_shot, sr, sr as usize * 2, move |i| {
            if i < sr as usize / 5 {
                let x = (i as f32 / sr as f32 * 100.0 * TAU).sin() * 0.5;
                (x, x)
            } else {
                (0.0, 0.0)
            }
        });
        let info_p = analysieren(&pad_shot, None, true);
        assert!(!info_p.ist_loop, "gepaddeter One-Shot mit Stille darf kein Loop sein: {info_p:?}");

        // 4. Langer Song (90 s) → kein Loop
        let song = tmp.path().join("Ablage/Track_120bpm.wav");
        testaudio::wav(&song, 8000, 8000 * 90, testaudio::sinus(8000, 440.0, 0.2));
        let info_s = analysieren(&song, None, false);
        assert!(!info_s.ist_loop, "90-s-Track darf kein Loop sein");
    }

    #[test]
    fn wav_meta_klemmt_kaputte_data_groesse() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("stream.wav");
        testaudio::wav(&p, 48_000, 48_000, testaudio::sinus(48_000, 440.0, 0.2));
        // data-Chunk-Größe absichtlich auf 0xFFFF_FFFF überschreiben
        let mut bytes = std::fs::read(&p).unwrap();
        let pos = bytes.windows(4).position(|w| w == b"data").unwrap();
        bytes[pos + 4..pos + 8].copy_from_slice(&u32::MAX.to_le_bytes());
        std::fs::write(&p, &bytes).unwrap();
        let m = wav_meta(&p).unwrap();
        assert!((m.dauer_s - 1.0).abs() < 0.01, "Dauer nicht geklemmt: {}", m.dauer_s);
    }

    #[test]
    fn spektrum_trennt_tief_und_hoch() {
        let sr = 48_000u32;
        let tief: Vec<f32> = (0..sr as usize).map(|i| (i as f32 / sr as f32 * 55.0 * TAU).sin()).collect();
        let hoch: Vec<f32> = (0..sr as usize).map(|i| (i as f32 / sr as f32 * 9000.0 * TAU).sin()).collect();
        let (bt, ct) = spektrum_analysieren(&tief, sr);
        let (bh, ch) = spektrum_analysieren(&hoch, sr);
        assert!(bt[0] > 0.8 && ct < 150.0, "Sub-Band: {bt:?}, centroid={ct}");
        assert!(bh[5] > 0.8 && ch > 7000.0, "High-Band: {bh:?}, centroid={ch}");
    }

    #[test]
    fn sample_puffer_waechst_bei_stereo_blockgroessenwechsel() {
        use symphonia::core::audio::{AudioBuffer, AudioBufferRef, Channels, Signal, SignalSpec};
        let spec = SignalSpec::new(48_000, Channels::FRONT_LEFT | Channels::FRONT_RIGHT);
        let mut puf = None;

        let mut b1 = AudioBuffer::<f32>::new(1024, spec);
        b1.render_reserved(Some(1024));
        let r1 = AudioBufferRef::F32(std::borrow::Cow::Borrowed(&b1));
        let sb1 = sample_puffer_bereiten(&mut puf, &r1, 2).unwrap();
        assert_eq!(sb1.capacity(), 2048);
        sb1.copy_interleaved_ref(r1);

        let mut b2 = AudioBuffer::<f32>::new(2048, spec);
        b2.render_reserved(Some(2048));
        let r2 = AudioBufferRef::F32(std::borrow::Cow::Borrowed(&b2));
        let sb2 = sample_puffer_bereiten(&mut puf, &r2, 2).unwrap();
        assert!(sb2.capacity() >= 4096);
        sb2.copy_interleaved_ref(r2);
        assert_eq!(sb2.samples().len(), 4096);
    }
}
