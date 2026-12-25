//! Kodierer und Normalisierung für den erweiterten Export (OSY-35):
//! - Normalisieren (Aus, Spitze, Nur Übersteuerung)
//! - WAV (16/24/32f mit TPDF-Dither bei 16 Bit)
//! - FLAC (reines Rust nach RFC 9639, verlustfrei 16/24 Bit Stereo, Fixed-LPC + Rice2 + MD5 + CRC-8/16)
//! - MP3 (über `lame` bzw. `ffmpeg` als Fallback, 128–320 kbit/s CBR)
use crate::{ExportFormat, Normalisieren};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

/// Spitzenpegel in linearer Amplitude (`>= 0.0`, NaN/Inf ignoriert).
pub(crate) fn spitze_linear(l: &[f32], r: &[f32]) -> f32 {
    let mut m = 0.0f32;
    for &x in l.iter().chain(r.iter()) {
        if x.is_finite() {
            m = m.max(x.abs());
        }
    }
    m
}

/// Lineare Amplitude in dBFS (`-inf` bei 0).
pub(crate) fn linear_zu_db(a: f32) -> f32 {
    if a > 0.0 && a.is_finite() { 20.0 * a.log10() } else { f32::NEG_INFINITY }
}

/// Normalisierung auf einen Stereo-Puffer anwenden; gibt den resultierenden Spitzenpegel in dBFS zurück.
pub(crate) fn normalisieren_anwenden(l: &mut [f32], r: &mut [f32], modus: Normalisieren) -> f32 {
    let peak = spitze_linear(l, r);
    if peak <= 1e-9 {
        return f32::NEG_INFINITY;
    }
    let faktor = match modus {
        Normalisieren::Aus => 1.0f64,
        Normalisieren::Spitze { ziel_db } => {
            let ziel = 10.0f64.powf(ziel_db.clamp(-24.0, 0.0) / 20.0);
            ziel / peak as f64
        }
        Normalisieren::Uebersteuerung { ziel_db } => {
            let ziel = 10.0f64.powf(ziel_db.clamp(-24.0, 0.0) / 20.0);
            if peak as f64 > ziel { ziel / peak as f64 } else { 1.0 }
        }
    };
    if (faktor - 1.0).abs() > 1e-9 {
        let f = faktor as f32;
        for x in l.iter_mut() {
            *x *= f;
        }
        for x in r.iter_mut() {
            *x *= f;
        }
    }
    linear_zu_db(spitze_linear(l, r))
}

/// Atomares Schreiben einer kodierten Audiodatei (`.teil` → `rename`).
pub(crate) fn datei_schreiben(ziel: &Path, sr: u32, format: ExportFormat, l: &[f32], r: &[f32]) -> Result<(), String> {
    if let Some(d) = ziel.parent()
        && !d.as_os_str().is_empty()
    {
        std::fs::create_dir_all(d).map_err(|e| format!("Export: {}: {e}", d.display()))?;
    }
    let mut teil_os = ziel.as_os_str().to_os_string();
    teil_os.push(".teil");
    let teil = PathBuf::from(teil_os);

    let ergebnis = match format {
        ExportFormat::Wav { bits } => wav_schreiben(&teil, sr, bits, l, r),
        ExportFormat::Flac { bits } => flac_schreiben(&teil, sr, bits, l, r),
        ExportFormat::Mp3 { kbps } => mp3_schreiben(&teil, sr, kbps, l, r),
    };
    if let Err(e) = ergebnis {
        let _ = std::fs::remove_file(&teil);
        return Err(e);
    }
    std::fs::rename(&teil, ziel).map_err(|e| {
        let _ = std::fs::remove_file(&teil);
        format!("Export: {}: {e}", ziel.display())
    })?;
    Ok(())
}

// ---------------------------------------------------------------------------
// WAV (16 / 24 / 32 float, TPDF-Dither bei 16 Bit)
// ---------------------------------------------------------------------------

struct Tpdf(u32);
impl Tpdf {
    fn neu() -> Self {
        Tpdf(0x1234_5678)
    }
    #[inline]
    fn u(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
    #[inline]
    fn i16(&mut self, x: f32) -> i16 {
        let d = self.u() - self.u();
        (x * 32_767.0 + d).round().clamp(-32_768.0, 32_767.0) as i16
    }
}

#[inline]
fn f32_zu_i24(x: f32) -> i32 {
    (x.clamp(-1.0, 1.0) * 8_388_607.0).round().clamp(-8_388_608.0, 8_388_607.0) as i32
}

fn wav_schreiben(pfad: &Path, sr: u32, bits: u16, l: &[f32], r: &[f32]) -> Result<(), String> {
    if ![16, 24, 32].contains(&bits) {
        return Err(format!("WAV-Export: {bits} Bit wird nicht unterstützt (16, 24 oder 32 Float)"));
    }
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: sr,
        bits_per_sample: bits,
        sample_format: if bits == 32 { hound::SampleFormat::Float } else { hound::SampleFormat::Int },
    };
    let mut w = hound::WavWriter::create(pfad, spec).map_err(|e| format!("Export: {}: {e}", pfad.display()))?;
    let mut dither = Tpdf::neu();
    for i in 0..l.len() {
        for x in [l[i], r[i]] {
            match bits {
                32 => w.write_sample(x).map_err(|e| format!("Export: {e}"))?,
                24 => w.write_sample(f32_zu_i24(x)).map_err(|e| format!("Export: {e}"))?,
                _ => w.write_sample(dither.i16(x)).map_err(|e| format!("Export: {e}"))?,
            }
        }
    }
    w.finalize().map_err(|e| format!("Export: {e}"))
}

// ---------------------------------------------------------------------------
// MP3 (über `lame`, Fallback `ffmpeg`, 128..320 kbit/s CBR)
// ---------------------------------------------------------------------------

/// Formatiert den Zielpfad für `lame`, sodass relative Namen weder als Option (`-flag`)
/// noch als Standardausgabe (`-`) fehlinterpretiert werden können.
pub(crate) fn lame_ziel_arg(pfad: &Path) -> OsString {
    if pfad.is_absolute() {
        return pfad.as_os_str().to_os_string();
    }
    match pfad.components().next() {
        Some(Component::CurDir | Component::ParentDir) => pfad.as_os_str().to_os_string(),
        _ => {
            let mut out = OsString::from("./");
            out.push(pfad.as_os_str());
            out
        }
    }
}

/// Formatiert den Zielpfad für `ffmpeg` stets mit `file:`-Präfix, sodass weder
/// CLI-Optionen (`-flag`) noch URL-Protokolle (`http://…`, `tcp://…`, `pipe:…`) greifen.
pub(crate) fn ffmpeg_ziel_arg(pfad: &Path) -> OsString {
    let mut out = OsString::from("file:");
    out.push(pfad.as_os_str());
    out
}

fn mp3_schreiben(pfad: &Path, sr: u32, kbps: u16, l: &[f32], r: &[f32]) -> Result<(), String> {
    if ![128, 192, 256, 320].contains(&kbps) {
        return Err(format!("MP3-Export: Bitrate {kbps} kbit/s wird nicht unterstützt (128, 192, 256 oder 320)"));
    }
    // MP3 (MPEG-1 Layer III) unterstützt bis 48 kHz; höhere Raten weist lame sauber ab bzw. resampled
    let sr_khz = format!("{:.3}", sr as f64 / 1000.0);
    // 16-Bit-Little-Endian-PCM mit TPDF-Dither an `lame` streamen (keine temporäre WAV nötig)
    let mut pcm = Vec::with_capacity(l.len() * 4);
    let mut dither = Tpdf::neu();
    for i in 0..l.len() {
        pcm.extend_from_slice(&dither.i16(l[i]).to_le_bytes());
        pcm.extend_from_slice(&dither.i16(r[i]).to_le_bytes());
    }

    let lame_versuch = Command::new("lame")
        .args([
            "--silent",
            "-r",
            "-s",
            &sr_khz,
            "--bitwidth",
            "16",
            "--signed",
            "--little-endian",
            "-m",
            "j",
            "-b",
            &kbps.to_string(),
            "-q",
            "2",
            "-",
        ])
        .arg(lame_ziel_arg(pfad))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn();

    match lame_versuch {
        Ok(mut kind) => {
            if let Some(mut stdin) = kind.stdin.take() {
                stdin.write_all(&pcm).map_err(|e| format!("MP3-Export (lame): {e}"))?;
            }
            let out = kind.wait_with_output().map_err(|e| format!("MP3-Export (lame): {e}"))?;
            if out.status.success() {
                return Ok(());
            }
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("MP3-Export (lame) fehlgeschlagen: {}", err.trim()));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("MP3-Export (lame): {e}")),
    }

    // Fallback: ffmpeg mit libmp3lame
    let mut kind = Command::new("ffmpeg")
        .args([
            "-y",
            "-v",
            "error",
            "-f",
            "s16le",
            "-ar",
            &sr.to_string(),
            "-ac",
            "2",
            "-i",
            "pipe:0",
            "-c:a",
            "libmp3lame",
            "-b:a",
            &format!("{kbps}k"),
            "-f",
            "mp3",
        ])
        .arg(ffmpeg_ziel_arg(pfad))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "MP3-Export benötigt `lame` oder `ffmpeg` im PATH".to_string())?;
    if let Some(mut stdin) = kind.stdin.take() {
        stdin.write_all(&pcm).map_err(|e| format!("MP3-Export (ffmpeg): {e}"))?;
    }
    let out = kind.wait_with_output().map_err(|e| format!("MP3-Export (ffmpeg): {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("MP3-Export (ffmpeg) fehlgeschlagen: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

// ---------------------------------------------------------------------------
// Reiner Rust-FLAC-Kodierer (RFC 9639, verlustfrei 16/24 Bit Stereo)
// ---------------------------------------------------------------------------

const FLAC_BLOCK: usize = 4096;

fn flac_schreiben(pfad: &Path, sr: u32, bits: u16, l: &[f32], r: &[f32]) -> Result<(), String> {
    if ![16, 24].contains(&bits) {
        return Err(format!("FLAC-Export: {bits} Bit wird nicht unterstützt (16 oder 24 Bit)"));
    }
    if !(1..=655_350).contains(&sr) {
        return Err(format!("FLAC-Export: Abtastrate {sr} Hz außerhalb des gültigen Bereichs"));
    }
    let n = l.len();
    let mut ql = Vec::with_capacity(n);
    let mut qr = Vec::with_capacity(n);
    let mut dither = Tpdf::neu();
    let mut md5 = Md5::neu();
    let mut md5_buf = Vec::with_capacity(4096 * 6);

    for i in 0..n {
        let (sl, sr_s) = if bits == 16 {
            let a = dither.i16(l[i]);
            let b = dither.i16(r[i]);
            md5_buf.extend_from_slice(&a.to_le_bytes());
            md5_buf.extend_from_slice(&b.to_le_bytes());
            (a as i32, b as i32)
        } else {
            let a = f32_zu_i24(l[i]);
            let b = f32_zu_i24(r[i]);
            let ab = a.to_le_bytes();
            let bb = b.to_le_bytes();
            md5_buf.extend_from_slice(&ab[..3]);
            md5_buf.extend_from_slice(&bb[..3]);
            (a, b)
        };
        ql.push(sl);
        qr.push(sr_s);
        if md5_buf.len() >= 16_384 {
            md5.update(&md5_buf);
            md5_buf.clear();
        }
    }
    if !md5_buf.is_empty() {
        md5.update(&md5_buf);
    }
    let digest = md5.finalize();

    let mut out = Vec::with_capacity(n * (bits as usize / 4) + 1024);
    out.extend_from_slice(b"fLaC");
    // STREAMINFO Metadata-Block (last=1, type=0, length=34)
    out.extend_from_slice(&[0x80, 0x00, 0x00, 0x22]);
    let min_bs = (n.min(FLAC_BLOCK)).max(16) as u16;
    let max_bs = FLAC_BLOCK as u16;
    out.extend_from_slice(&min_bs.to_be_bytes());
    out.extend_from_slice(&max_bs.to_be_bytes());
    out.extend_from_slice(&[0, 0, 0]); // min_frame_size unbekannt
    out.extend_from_slice(&[0, 0, 0]); // max_frame_size unbekannt
    let packed: u64 = ((sr as u64 & 0xF_FFFF) << 44)
        | (1u64 << 41) // channels - 1 = 1 (Stereo)
        | (((bits as u64 - 1) & 0x1F) << 36)
        | (n as u64 & 0xF_FFFF_FFFF);
    out.extend_from_slice(&packed.to_be_bytes());
    out.extend_from_slice(&digest);

    // Frames kodieren
    let mut frame_nr = 0u64;
    let mut pos = 0usize;
    while pos < n {
        let bs = (n - pos).min(FLAC_BLOCK);
        flac_frame(&mut out, frame_nr, sr, bits, &ql[pos..pos + bs], &qr[pos..pos + bs]);
        pos += bs;
        frame_nr += 1;
    }

    let mut f = std::fs::File::create(pfad).map_err(|e| format!("FLAC-Export: {}: {e}", pfad.display()))?;
    f.write_all(&out).map_err(|e| format!("FLAC-Export: {e}"))?;
    f.sync_all().map_err(|e| format!("FLAC-Export: {e}"))?;
    Ok(())
}

fn flac_frame(out: &mut Vec<u8>, frame_nr: u64, sr: u32, bits: u16, l: &[i32], r: &[i32]) {
    let start = out.len();
    let bs = l.len();
    // Sync 0x3FFE (14b) + reserved 0 + fixed blocksize 0 → 0xFF 0xF8
    out.push(0xFF);
    out.push(0xF8);
    let bs_code: u8 = if bs == 4096 { 0b1100 } else { 0b0111 };
    let sr_code: u8 = match sr {
        44_100 => 0b1001,
        48_000 => 0b1010,
        96_000 => 0b1011,
        _ => 0b0000, // aus STREAMINFO
    };
    out.push((bs_code << 4) | sr_code);
    let bps_code: u8 = if bits == 16 { 0b100 } else { 0b110 };
    // Channel assignment = 0b0001 (2 unabhängige Kanäle)
    out.push((0b0001 << 4) | (bps_code << 1));
    utf8_zahl(out, frame_nr);
    if bs_code == 0b0111 {
        out.extend_from_slice(&((bs - 1) as u16).to_be_bytes());
    }
    let crc8 = flac_crc8(&out[start..]);
    out.push(crc8);

    let mut bw = BitWriter::neu();
    flac_subframe(&mut bw, bits, l);
    flac_subframe(&mut bw, bits, r);
    bw.flush_byte();
    out.extend_from_slice(&bw.bytes);

    let crc16 = flac_crc16(&out[start..]);
    out.extend_from_slice(&crc16.to_be_bytes());
}

fn utf8_zahl(out: &mut Vec<u8>, v: u64) {
    if v < 0x80 {
        out.push(v as u8);
    } else if v < 0x800 {
        out.push((0xC0 | (v >> 6)) as u8);
        out.push((0x80 | (v & 0x3F)) as u8);
    } else if v < 0x1_0000 {
        out.push((0xE0 | (v >> 12)) as u8);
        out.push((0x80 | ((v >> 6) & 0x3F)) as u8);
        out.push((0x80 | (v & 0x3F)) as u8);
    } else if v < 0x20_0000 {
        out.push((0xF0 | (v >> 18)) as u8);
        out.push((0x80 | ((v >> 12) & 0x3F)) as u8);
        out.push((0x80 | ((v >> 6) & 0x3F)) as u8);
        out.push((0x80 | (v & 0x3F)) as u8);
    } else {
        out.push((0xF8 | (v >> 24)) as u8);
        out.push((0x80 | ((v >> 18) & 0x3F)) as u8);
        out.push((0x80 | ((v >> 12) & 0x3F)) as u8);
        out.push((0x80 | ((v >> 6) & 0x3F)) as u8);
        out.push((0x80 | (v & 0x3F)) as u8);
    }
}

fn flac_subframe(bw: &mut BitWriter, bits: u16, s: &[i32]) {
    let n = s.len();
    let bps = bits as u32;
    // 1) Constant?
    if s.iter().all(|&x| x == s[0]) {
        bw.write_bits(0, 8); // pad 0, type 000000 (Constant), wasted 0
        bw.write_signed(s[0] as i64, bps);
        return;
    }

    // 2) Beste Fixed-LPC-Ordnung (0..=4) gegen Verbatim abwägen
    let verbatim_bits = 8 + (n as u64) * (bps as u64);
    let mut best_bits = verbatim_bits;
    let mut best_order: Option<(usize, u32)> = None;
    let mut res = vec![0i64; n];
    let mut best_res = Vec::new();

    for order in 0..=4usize {
        if n <= order {
            continue;
        }
        let m = n - order;
        let mut sum_u: u128 = 0;
        let mut max_u: u64 = 0;
        for i in order..n {
            let x0 = s[i] as i64;
            let pred = match order {
                0 => 0,
                1 => s[i - 1] as i64,
                2 => 2 * s[i - 1] as i64 - s[i - 2] as i64,
                3 => 3 * s[i - 1] as i64 - 3 * s[i - 2] as i64 + s[i - 3] as i64,
                _ => 4 * s[i - 1] as i64 - 6 * s[i - 2] as i64 + 4 * s[i - 3] as i64 - s[i - 4] as i64,
            };
            let r = x0 - pred;
            res[i - order] = r;
            let u = fold_signed(r);
            sum_u += u as u128;
            if u > max_u {
                max_u = u;
            }
        }
        // Optimaler Rice2-Parameter p in 0..=30
        let avg = (sum_u / m as u128).max(1) as u64;
        let p = (63 - avg.leading_zeros()).min(30);
        // Schutz vor extremen Quotienten bei Ausreißern
        if (max_u >> p) > 4096 {
            continue;
        }
        let mut est: u64 = 8 + (order as u64) * (bps as u64) + 2 + 4 + 5;
        for &r in &res[..m] {
            let u = fold_signed(r);
            est += (u >> p) + 1 + p as u64;
            if est >= best_bits {
                break;
            }
        }
        if est < best_bits {
            best_bits = est;
            best_order = Some((order, p));
            best_res.clear();
            best_res.extend_from_slice(&res[..m]);
        }
    }

    if let Some((order, p)) = best_order {
        // Subframe-Header: 0 | (001000 | order) | 0
        let hdr = ((0b001000u64 | order as u64) << 1) & 0x7F;
        bw.write_bits(hdr, 8);
        for &w in &s[..order] {
            bw.write_signed(w as i64, bps);
        }
        // Residual Coding Method 01 (RICE2, 5-Bit-Parameter), Partition Order 0
        bw.write_bits(0b01, 2);
        bw.write_bits(0, 4);
        bw.write_bits(p as u64, 5);
        let mask = if p == 0 { 0 } else { (1u64 << p) - 1 };
        for &r in &best_res {
            let u = fold_signed(r);
            let q = u >> p;
            bw.write_unary(q);
            if p > 0 {
                bw.write_bits(u & mask, p);
            }
        }
    } else {
        // Verbatim: 0 | 000001 | 0 = 0x02
        bw.write_bits(0x02, 8);
        for &v in s {
            bw.write_signed(v as i64, bps);
        }
    }
}

#[inline]
fn fold_signed(r: i64) -> u64 {
    if r >= 0 { (r as u64) << 1 } else { (((-r - 1) as u64) << 1) | 1 }
}

struct BitWriter {
    bytes: Vec<u8>,
    acc: u64,
    nbits: u32,
}

impl BitWriter {
    fn neu() -> Self {
        BitWriter { bytes: Vec::with_capacity(4096), acc: 0, nbits: 0 }
    }
    #[inline]
    fn write_bits(&mut self, val: u64, bits: u32) {
        if bits == 0 {
            return;
        }
        let mask = if bits >= 64 { u64::MAX } else { (1u64 << bits) - 1 };
        self.acc = (self.acc << bits) | (val & mask);
        self.nbits += bits;
        while self.nbits >= 8 {
            self.nbits -= 8;
            self.bytes.push((self.acc >> self.nbits) as u8);
        }
    }
    #[inline]
    fn write_signed(&mut self, val: i64, bits: u32) {
        self.write_bits(val as u64, bits);
    }
    #[inline]
    fn write_unary(&mut self, mut zeros: u64) {
        while zeros >= 32 {
            self.write_bits(0, 32);
            zeros -= 32;
        }
        if zeros > 0 {
            self.write_bits(0, zeros as u32);
        }
        self.write_bits(1, 1);
    }
    fn flush_byte(&mut self) {
        if self.nbits > 0 {
            self.bytes.push((self.acc << (8 - self.nbits)) as u8);
            self.acc = 0;
            self.nbits = 0;
        }
    }
}

fn flac_crc8(data: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &b in data {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 { (crc << 1) ^ 0x07 } else { crc << 1 };
        }
    }
    crc
}

fn flac_crc16(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x8005 } else { crc << 1 };
        }
    }
    crc
}

// ---------------------------------------------------------------------------
// Kompaktes RFC-1321-MD5 (für FLAC STREAMINFO-Prüfsumme, keine Fremdkrate nötig)
// ---------------------------------------------------------------------------

struct Md5 {
    a: u32,
    b: u32,
    c: u32,
    d: u32,
    len: u64,
    buf: [u8; 64],
    pos: usize,
}

impl Md5 {
    fn neu() -> Self {
        Md5 { a: 0x6745_2301, b: 0xEFCD_AB89, c: 0x98BA_DCFE, d: 0x1032_5476, len: 0, buf: [0; 64], pos: 0 }
    }
    fn update(&mut self, data: &[u8]) {
        self.len += data.len() as u64;
        let mut i = 0;
        if self.pos > 0 {
            let take = (64 - self.pos).min(data.len());
            self.buf[self.pos..self.pos + take].copy_from_slice(&data[..take]);
            self.pos += take;
            i += take;
            if self.pos == 64 {
                let block = self.buf;
                self.compress(&block);
                self.pos = 0;
            }
        }
        while i + 64 <= data.len() {
            let block: [u8; 64] = data[i..i + 64].try_into().unwrap();
            self.compress(&block);
            i += 64;
        }
        if i < data.len() {
            let rest = data.len() - i;
            self.buf[..rest].copy_from_slice(&data[i..]);
            self.pos = rest;
        }
    }
    fn finalize(mut self) -> [u8; 16] {
        let bit_len = self.len.wrapping_mul(8);
        self.update(&[0x80]);
        if self.pos > 56 {
            let pad = [0u8; 64];
            let n = 64 - self.pos;
            self.update(&pad[..n]);
        }
        let pad = [0u8; 56];
        let n = 56 - self.pos;
        self.update(&pad[..n]);
        self.update(&bit_len.to_le_bytes());
        let mut out = [0u8; 16];
        out[0..4].copy_from_slice(&self.a.to_le_bytes());
        out[4..8].copy_from_slice(&self.b.to_le_bytes());
        out[8..12].copy_from_slice(&self.c.to_le_bytes());
        out[12..16].copy_from_slice(&self.d.to_le_bytes());
        out
    }
    fn compress(&mut self, block: &[u8; 64]) {
        const S: [u32; 64] = [
            7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
            5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
            4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
            6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
        ];
        const K: [u32; 64] = [
            0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
            0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
            0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
            0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
            0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
            0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
            0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
            0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
        ];
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
        }
        let (mut a, mut b, mut c, mut d) = (self.a, self.b, self.c, self.d);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) & 15),
                32..=47 => (b ^ c ^ d, (3 * i + 5) & 15),
                _ => (c ^ (b | (!d)), (7 * i) & 15),
            };
            let tmp = d;
            d = c;
            c = b;
            b = b.wrapping_add(a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]).rotate_left(S[i]));
            a = tmp;
        }
        self.a = self.a.wrapping_add(a);
        self.b = self.b.wrapping_add(b);
        self.c = self.c.wrapping_add(c);
        self.d = self.d.wrapping_add(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn normalisieren_modi_exakt() {
        let mut l = vec![0.25f32, -0.5, 0.1];
        let mut r = vec![0.0f32, 0.25, -0.1];
        // Spitze -1.0 dBFS → Faktor hebt Peak 0.5 auf 10^(-1/20) ≈ 0.89125
        let db = normalisieren_anwenden(&mut l, &mut r, Normalisieren::Spitze { ziel_db: -1.0 });
        assert!((db - -1.0).abs() < 0.01, "db={db}");

        // Uebersteuerung senkt leises Signal nicht ab / hebt es nicht an
        let mut l2 = vec![0.25f32, -0.25];
        let mut r2 = vec![0.1f32, -0.1];
        let db2 = normalisieren_anwenden(&mut l2, &mut r2, Normalisieren::Uebersteuerung { ziel_db: -1.0 });
        assert!((db2 - linear_zu_db(0.25)).abs() < 0.01);

        // Uebersteuerung senkt übersteuerndes Signal (+3 dB) auf -1.0 dBFS ab
        let mut l3 = vec![1.41f32, -0.5];
        let mut r3 = vec![0.2f32, -0.2];
        let db3 = normalisieren_anwenden(&mut l3, &mut r3, Normalisieren::Uebersteuerung { ziel_db: -1.0 });
        assert!((db3 - -1.0).abs() < 0.01);

        // Stille bleibt Stille (kein NaN)
        let mut l4 = vec![0.0f32; 8];
        let mut r4 = vec![0.0f32; 8];
        assert_eq!(normalisieren_anwenden(&mut l4, &mut r4, Normalisieren::Spitze { ziel_db: -1.0 }), f32::NEG_INFINITY);
        assert!(l4.iter().all(|x| *x == 0.0));
    }

    #[test]
    fn flac_16_und_24_bit_verlustfrei_und_gueltig() {
        let sr = 48_000u32;
        let n = 6000usize; // > 4096 → prüft Vollblock + Teilblock
        let mut l = Vec::with_capacity(n);
        let mut r = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f64 / sr as f64;
            l.push((0.6 * (TAU * 440.0 * t).sin() + 0.1 * (TAU * 1320.0 * t).cos()) as f32);
            r.push(if i < 500 { 0.0 } else { (0.4 * (TAU * 220.0 * t).sin()) as f32 });
        }
        let dir = std::env::temp_dir().join(format!("osynth-flac-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        for bits in [16u16, 24u16] {
            let pfad = dir.join(format!("test-{bits}.flac"));
            datei_schreiben(&pfad, sr, ExportFormat::Flac { bits }, &l, &r).unwrap();

            // 1) Gegen symphonia dekodieren (im selben Crate!)
            let roh = crate::samples::dekodieren(&pfad).unwrap();
            assert_eq!(roh.rate, sr);
            assert_eq!(roh.kanaele.len(), 2);
            let (dl, dr) = (&roh.kanaele[0], &roh.kanaele[1]);
            assert_eq!(dl.len(), n);
            assert_eq!(dr.len(), n);
            let tol = if bits == 16 { 1.5e-4 } else { 2e-6 };
            let max_err = dl
                .iter()
                .zip(&l)
                .chain(dr.iter().zip(&r))
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f32, f32::max);
            assert!(max_err < tol, "FLAC {bits}-Bit Abweichung {max_err} >= {tol}");

            // 2) Offizieller `flac -t` Prüfer (falls im System vorhanden) prüft MD5 & CRC exakt
            if let Ok(st) = Command::new("flac").args(["-t", "--totally-silent"]).arg(&pfad).status() {
                assert!(st.success(), "flac -t lehnte {bits}-Bit-Datei ab");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mp3_320_kodiert_und_dekodiert_sauber() {
        let sr = 48_000u32;
        let n = 12_000usize;
        let mut l = Vec::with_capacity(n);
        let mut r = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f64 / sr as f64;
            l.push((0.5 * (TAU * 1000.0 * t).sin()) as f32);
            r.push((0.5 * (TAU * 1000.0 * t).sin()) as f32);
        }
        let dir = std::env::temp_dir().join(format!("osynth-mp3-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pfad = dir.join("test-320.mp3");
        datei_schreiben(&pfad, sr, ExportFormat::Mp3 { kbps: 320 }, &l, &r).unwrap();

        let roh = crate::samples::dekodieren(&pfad).unwrap();
        assert_eq!(roh.rate, sr);
        assert_eq!(roh.kanaele.len(), 2);
        let (dl, dr) = (&roh.kanaele[0], &roh.kanaele[1]);
        assert!(dl.len() >= n - 2048 && dr.len() == dl.len(), "MP3-Länge {}", dl.len());
        let rms: f32 = (dl.iter().map(|x| x * x).sum::<f32>() / dl.len() as f32).sqrt();
        assert!(rms > 0.25 && rms < 0.45, "MP3-Signalpegel unerwartet: rms={rms}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mp3_ziel_args_verhindern_option_und_protokoll_injektion() {
        assert_eq!(lame_ziel_arg(Path::new("-v.mp3")), OsString::from("./-v.mp3"));
        assert_eq!(lame_ziel_arg(Path::new("-")), OsString::from("./-"));
        assert_eq!(lame_ziel_arg(Path::new("-dir/a.mp3")), OsString::from("./-dir/a.mp3"));
        assert_eq!(lame_ziel_arg(Path::new("http://x/a.mp3")), OsString::from("./http://x/a.mp3"));
        assert_eq!(lame_ziel_arg(Path::new("file:a.mp3")), OsString::from("./file:a.mp3"));
        assert_eq!(lame_ziel_arg(Path::new("out.mp3")), OsString::from("./out.mp3"));
        assert_eq!(lame_ziel_arg(Path::new("sub/out.mp3")), OsString::from("./sub/out.mp3"));
        assert_eq!(lame_ziel_arg(Path::new("./out.mp3")), OsString::from("./out.mp3"));
        assert_eq!(lame_ziel_arg(Path::new("../out.mp3")), OsString::from("../out.mp3"));
        assert_eq!(lame_ziel_arg(Path::new("/tmp/out.mp3")), OsString::from("/tmp/out.mp3"));

        assert_eq!(ffmpeg_ziel_arg(Path::new("-v.mp3")), OsString::from("file:-v.mp3"));
        assert_eq!(ffmpeg_ziel_arg(Path::new("-")), OsString::from("file:-"));
        assert_eq!(ffmpeg_ziel_arg(Path::new("http://x/a.mp3")), OsString::from("file:http://x/a.mp3"));
        assert_eq!(ffmpeg_ziel_arg(Path::new("file:a.mp3")), OsString::from("file:file:a.mp3"));
        assert_eq!(ffmpeg_ziel_arg(Path::new("out.mp3")), OsString::from("file:out.mp3"));
        assert_eq!(ffmpeg_ziel_arg(Path::new("sub/out.mp3")), OsString::from("file:sub/out.mp3"));
        assert_eq!(ffmpeg_ziel_arg(Path::new("./out.mp3")), OsString::from("file:./out.mp3"));
        assert_eq!(ffmpeg_ziel_arg(Path::new("/tmp/out.mp3")), OsString::from("file:/tmp/out.mp3"));
    }
}
