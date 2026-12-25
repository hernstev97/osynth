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
        // f64 hat 53 Bit Mantisse: y ± 0.5 + Truncation ist bitgleich zu f32::round(),
        // vermeidet aber libm::roundf()-Aufrufe pro Sample.
        let y = (x * 32_767.0 + d).clamp(-32_768.0, 32_767.0) as f64;
        (y + 0.5f64.copysign(y)) as i16
    }
    /// Springt den LCG deterministisch in O(log steps) um `steps` Aufrufe von `u()` weiter
    /// (bitgleich zu sequentiellem Dithering für parallele FLAC-Frame-Kodierung).
    fn springen(&mut self, mut steps: u64) {
        let mut cur_mult = 1_664_525u32;
        let mut cur_plus = 1_013_904_223u32;
        let mut acc_mult = 1u32;
        let mut acc_plus = 0u32;
        while steps > 0 {
            if steps & 1 != 0 {
                acc_mult = acc_mult.wrapping_mul(cur_mult);
                acc_plus = acc_plus.wrapping_mul(cur_mult).wrapping_add(cur_plus);
            }
            cur_plus = cur_mult.wrapping_add(1).wrapping_mul(cur_plus);
            cur_mult = cur_mult.wrapping_mul(cur_mult);
            steps >>= 1;
        }
        self.0 = self.0.wrapping_mul(acc_mult).wrapping_add(acc_plus);
    }
}

#[inline]
fn f32_zu_i24(x: f32) -> i32 {
    let y = (x.clamp(-1.0, 1.0) * 8_388_607.0) as f64;
    (y + 0.5f64.copysign(y)) as i32
}

/// KSDATAFORMAT_SUBTYPE_PCM (WAVE_FORMAT_EXTENSIBLE)
const WAV_GUID_PCM: [u8; 16] = [
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];
/// KSDATAFORMAT_SUBTYPE_IEEE_FLOAT (WAVE_FORMAT_EXTENSIBLE)
const WAV_GUID_IEEE_FLOAT: [u8; 16] = [
    0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

fn wav_schreiben(pfad: &Path, sr: u32, bits: u16, l: &[f32], r: &[f32]) -> Result<(), String> {
    if ![16, 24, 32].contains(&bits) {
        return Err(format!("WAV-Export: {bits} Bit wird nicht unterstützt (16, 24 oder 32 Float)"));
    }
    let n = l.len().min(r.len());
    let bps_bytes = (bits / 8) as u64;
    let frame_bytes = 2 * bps_bytes;
    let data_bytes = (n as u64)
        .checked_mul(frame_bytes)
        .filter(|&b| b <= u32::MAX as u64 - 68)
        .ok_or_else(|| "WAV-Export überschreitet die 4-GiB-Grenze des RIFF-Formats".to_string())?;
    let data_u32 = data_bytes as u32;
    let byte_rate = sr.saturating_mul(frame_bytes as u32);
    let block_align = frame_bytes as u16;

    let mut f = std::fs::File::create(pfad).map_err(|e| format!("Export: {}: {e}", pfad.display()))?;
    // Header identisch zu `hound::WavWriter`: 16-Bit als PCM (44 B), 24/32-Bit als WAVE_FORMAT_EXTENSIBLE (68 B)
    if bits == 16 {
        let mut hdr = [0u8; 44];
        hdr[0..4].copy_from_slice(b"RIFF");
        hdr[4..8].copy_from_slice(&(36u32 + data_u32).to_le_bytes());
        hdr[8..12].copy_from_slice(b"WAVE");
        hdr[12..16].copy_from_slice(b"fmt ");
        hdr[16..20].copy_from_slice(&16u32.to_le_bytes());
        hdr[20..22].copy_from_slice(&1u16.to_le_bytes()); // WAVE_FORMAT_PCM
        hdr[22..24].copy_from_slice(&2u16.to_le_bytes());
        hdr[24..28].copy_from_slice(&sr.to_le_bytes());
        hdr[28..32].copy_from_slice(&byte_rate.to_le_bytes());
        hdr[32..34].copy_from_slice(&block_align.to_le_bytes());
        hdr[34..36].copy_from_slice(&bits.to_le_bytes());
        hdr[36..40].copy_from_slice(b"data");
        hdr[40..44].copy_from_slice(&data_u32.to_le_bytes());
        f.write_all(&hdr).map_err(|e| format!("Export: {e}"))?;
    } else {
        let mut hdr = [0u8; 68];
        hdr[0..4].copy_from_slice(b"RIFF");
        hdr[4..8].copy_from_slice(&(60u32 + data_u32).to_le_bytes());
        hdr[8..12].copy_from_slice(b"WAVE");
        hdr[12..16].copy_from_slice(b"fmt ");
        hdr[16..20].copy_from_slice(&40u32.to_le_bytes());
        hdr[20..22].copy_from_slice(&0xFFFEu16.to_le_bytes()); // WAVE_FORMAT_EXTENSIBLE
        hdr[22..24].copy_from_slice(&2u16.to_le_bytes());
        hdr[24..28].copy_from_slice(&sr.to_le_bytes());
        hdr[28..32].copy_from_slice(&byte_rate.to_le_bytes());
        hdr[32..34].copy_from_slice(&block_align.to_le_bytes());
        hdr[34..36].copy_from_slice(&bits.to_le_bytes());
        hdr[36..38].copy_from_slice(&22u16.to_le_bytes());
        hdr[38..40].copy_from_slice(&bits.to_le_bytes());
        hdr[40..44].copy_from_slice(&3u32.to_le_bytes()); // dwChannelMask (Front Left | Front Right)
        hdr[44..60].copy_from_slice(if bits == 32 { &WAV_GUID_IEEE_FLOAT } else { &WAV_GUID_PCM });
        hdr[60..64].copy_from_slice(b"data");
        hdr[64..68].copy_from_slice(&data_u32.to_le_bytes());
        f.write_all(&hdr).map_err(|e| format!("Export: {e}"))?;
    }

    // `match bits` außerhalb der Schleife, Block-Pufferung (~48–64 KiB je Schreibaufruf)
    const CHUNK_FRAMES: usize = 8192;
    let l = &l[..n];
    let r = &r[..n];
    match bits {
        32 => {
            let mut buf = vec![0u8; CHUNK_FRAMES * 8];
            for (lc, rc) in l.chunks(CHUNK_FRAMES).zip(r.chunks(CHUNK_FRAMES)) {
                let mut p = 0usize;
                for (&xl, &xr) in lc.iter().zip(rc.iter()) {
                    buf[p..p + 4].copy_from_slice(&xl.to_le_bytes());
                    buf[p + 4..p + 8].copy_from_slice(&xr.to_le_bytes());
                    p += 8;
                }
                f.write_all(&buf[..p]).map_err(|e| format!("Export: {e}"))?;
            }
        }
        24 => {
            let mut buf = vec![0u8; CHUNK_FRAMES * 6];
            for (lc, rc) in l.chunks(CHUNK_FRAMES).zip(r.chunks(CHUNK_FRAMES)) {
                let mut p = 0usize;
                for (&xl, &xr) in lc.iter().zip(rc.iter()) {
                    let a = f32_zu_i24(xl).to_le_bytes();
                    let b = f32_zu_i24(xr).to_le_bytes();
                    buf[p] = a[0];
                    buf[p + 1] = a[1];
                    buf[p + 2] = a[2];
                    buf[p + 3] = b[0];
                    buf[p + 4] = b[1];
                    buf[p + 5] = b[2];
                    p += 6;
                }
                f.write_all(&buf[..p]).map_err(|e| format!("Export: {e}"))?;
            }
        }
        _ => {
            let mut dither = Tpdf::neu();
            let mut buf = vec![0u8; CHUNK_FRAMES * 4];
            for (lc, rc) in l.chunks(CHUNK_FRAMES).zip(r.chunks(CHUNK_FRAMES)) {
                let mut p = 0usize;
                for (&xl, &xr) in lc.iter().zip(rc.iter()) {
                    let a = dither.i16(xl).to_le_bytes();
                    let b = dither.i16(xr).to_le_bytes();
                    buf[p] = a[0];
                    buf[p + 1] = a[1];
                    buf[p + 2] = b[0];
                    buf[p + 3] = b[1];
                    p += 4;
                }
                f.write_all(&buf[..p]).map_err(|e| format!("Export: {e}"))?;
            }
        }
    }
    f.flush().map_err(|e| format!("Export: {e}"))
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

/// Wiederverwendeter Arbeitsspeicher für alle Frames eines FLAC-Exports (null Allokationen je Frame/Subframe).
struct FlacScratch {
    ql: [i32; FLAC_BLOCK],
    qr: [i32; FLAC_BLOCK],
    md5_buf: [u8; FLAC_BLOCK * 6],
    /// Gefaltete Residuen `fold_signed(r)` für Fixed-LPC-Ordnung 0..=4 (`max |r4| <= 2^27` → passt in `u32`).
    u: [[u32; FLAC_BLOCK]; 5],
    bw: BitWriter,
}

impl FlacScratch {
    fn neu() -> Box<Self> {
        Box::new(FlacScratch {
            ql: [0; FLAC_BLOCK],
            qr: [0; FLAC_BLOCK],
            md5_buf: [0; FLAC_BLOCK * 6],
            u: [[0; FLAC_BLOCK]; 5],
            bw: BitWriter::neu(),
        })
    }
}

fn flac_quantisieren_block(
    bits: u16,
    ls: &[f32],
    rs: &[f32],
    dither: &mut Tpdf,
    ql: &mut [i32],
    qr: &mut [i32],
    md5_buf: Option<&mut [u8]>,
) -> usize {
    let bs = ls.len();
    if bits == 16 {
        if let Some(mb) = md5_buf {
            let mut p = 0usize;
            for i in 0..bs {
                let a = dither.i16(ls[i]);
                let b = dither.i16(rs[i]);
                ql[i] = a as i32;
                qr[i] = b as i32;
                let ab = a.to_le_bytes();
                let bb = b.to_le_bytes();
                mb[p] = ab[0];
                mb[p + 1] = ab[1];
                mb[p + 2] = bb[0];
                mb[p + 3] = bb[1];
                p += 4;
            }
            p
        } else {
            for i in 0..bs {
                ql[i] = dither.i16(ls[i]) as i32;
                qr[i] = dither.i16(rs[i]) as i32;
            }
            0
        }
    } else if let Some(mb) = md5_buf {
        let mut p = 0usize;
        for i in 0..bs {
            let a = f32_zu_i24(ls[i]);
            let b = f32_zu_i24(rs[i]);
            ql[i] = a;
            qr[i] = b;
            let ab = a.to_le_bytes();
            let bb = b.to_le_bytes();
            mb[p] = ab[0];
            mb[p + 1] = ab[1];
            mb[p + 2] = ab[2];
            mb[p + 3] = bb[0];
            mb[p + 4] = bb[1];
            mb[p + 5] = bb[2];
            p += 6;
        }
        p
    } else {
        for i in 0..bs {
            ql[i] = f32_zu_i24(ls[i]);
            qr[i] = f32_zu_i24(rs[i]);
        }
        0
    }
}

fn flac_md5_berechnen(bits: u16, l: &[f32], r: &[f32]) -> [u8; 16] {
    let n = l.len().min(r.len());
    let mut md5 = Md5::neu();
    let mut buf = vec![0u8; FLAC_BLOCK * 6];
    let mut pos = 0usize;
    if bits == 16 {
        let mut dither = Tpdf::neu();
        while pos < n {
            let bs = (n - pos).min(FLAC_BLOCK);
            let ls = &l[pos..pos + bs];
            let rs = &r[pos..pos + bs];
            let mut p = 0usize;
            for i in 0..bs {
                let ab = dither.i16(ls[i]).to_le_bytes();
                let bb = dither.i16(rs[i]).to_le_bytes();
                buf[p] = ab[0];
                buf[p + 1] = ab[1];
                buf[p + 2] = bb[0];
                buf[p + 3] = bb[1];
                p += 4;
            }
            md5.update(&buf[..p]);
            pos += bs;
        }
    } else {
        while pos < n {
            let bs = (n - pos).min(FLAC_BLOCK);
            let ls = &l[pos..pos + bs];
            let rs = &r[pos..pos + bs];
            let mut p = 0usize;
            for i in 0..bs {
                let ab = f32_zu_i24(ls[i]).to_le_bytes();
                let bb = f32_zu_i24(rs[i]).to_le_bytes();
                buf[p] = ab[0];
                buf[p + 1] = ab[1];
                buf[p + 2] = ab[2];
                buf[p + 3] = bb[0];
                buf[p + 4] = bb[1];
                buf[p + 5] = bb[2];
                p += 6;
            }
            md5.update(&buf[..p]);
            pos += bs;
        }
    }
    md5.finalize()
}

fn flac_streaminfo_header(sr: u32, bits: u16, n: usize, digest: &[u8; 16]) -> [u8; 42] {
    let mut hdr = [0u8; 42];
    hdr[0..4].copy_from_slice(b"fLaC");
    // STREAMINFO Metadata-Block (last=1, type=0, length=34)
    hdr[4..8].copy_from_slice(&[0x80, 0x00, 0x00, 0x22]);
    let min_bs = (n.min(FLAC_BLOCK)).max(16) as u16;
    let max_bs = FLAC_BLOCK as u16;
    hdr[8..10].copy_from_slice(&min_bs.to_be_bytes());
    hdr[10..12].copy_from_slice(&max_bs.to_be_bytes());
    // min_frame_size / max_frame_size = 0 (unbekannt)
    let packed: u64 = ((sr as u64 & 0xF_FFFF) << 44)
        | (1u64 << 41) // channels - 1 = 1 (Stereo)
        | (((bits as u64 - 1) & 0x1F) << 36)
        | (n as u64 & 0xF_FFFF_FFFF);
    hdr[18..26].copy_from_slice(&packed.to_be_bytes());
    hdr[26..42].copy_from_slice(digest);
    hdr
}

fn flac_schreiben(pfad: &Path, sr: u32, bits: u16, l: &[f32], r: &[f32]) -> Result<(), String> {
    if ![16, 24].contains(&bits) {
        return Err(format!("FLAC-Export: {bits} Bit wird nicht unterstützt (16 oder 24 Bit)"));
    }
    if !(1..=655_350).contains(&sr) {
        return Err(format!("FLAC-Export: Abtastrate {sr} Hz außerhalb des gültigen Bereichs"));
    }
    let n = l.len().min(r.len());
    let l = &l[..n];
    let r = &r[..n];
    let n_frames = n.div_ceil(FLAC_BLOCK);
    let n_threads = if n_frames >= 8 {
        std::thread::available_parallelism().map(|t| t.get()).unwrap_or(1).clamp(1, 8).min(n_frames / 2)
    } else {
        1
    };

    if n_threads <= 1 {
        let mut out = Vec::with_capacity(n * (bits as usize / 4) + 1024);
        out.extend_from_slice(&[0u8; 42]);
        let mut dither = Tpdf::neu();
        let mut md5 = Md5::neu();
        let mut scratch = FlacScratch::neu();
        let mut frame_nr = 0u64;
        let mut pos = 0usize;
        while pos < n {
            let bs = (n - pos).min(FLAC_BLOCK);
            let mlen = flac_quantisieren_block(
                bits,
                &l[pos..pos + bs],
                &r[pos..pos + bs],
                &mut dither,
                &mut scratch.ql[..bs],
                &mut scratch.qr[..bs],
                Some(&mut scratch.md5_buf),
            );
            md5.update(&scratch.md5_buf[..mlen]);
            flac_frame(&mut out, &mut scratch, frame_nr, sr, bits, bs);
            pos += bs;
            frame_nr += 1;
        }
        let digest = md5.finalize();
        out[..42].copy_from_slice(&flac_streaminfo_header(sr, bits, n, &digest));
        let mut f = std::fs::File::create(pfad).map_err(|e| format!("FLAC-Export: {}: {e}", pfad.display()))?;
        f.write_all(&out).map_err(|e| format!("FLAC-Export: {e}"))?;
        f.sync_all().map_err(|e| format!("FLAC-Export: {e}"))?;
        return Ok(());
    }

    // Parallele Frame-Kodierung über unabhängige 4096-Sample-Blöcke (MD5 läuft überlappt auf
    // dem Haupt-Thread; deterministisch bitgleich zur sequentiellen Kodierung).
    let (digest, teile) = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(n_threads);
        for tid in 0..n_threads {
            let f0 = tid * n_frames / n_threads;
            let f1 = (tid + 1) * n_frames / n_threads;
            handles.push(scope.spawn(move || {
                let mut scratch = FlacScratch::neu();
                let mut dither = Tpdf::neu();
                if bits == 16 && f0 > 0 {
                    // 2 Kanäle × 2 u()-Aufrufe je Stereo-Frame = 4 LCG-Schritte je Frame
                    dither.springen((f0 * FLAC_BLOCK) as u64 * 4);
                }
                let est_bytes = (f1 - f0) * FLAC_BLOCK * (bits as usize / 4) + 1024;
                let mut local = Vec::with_capacity(est_bytes);
                for frame_nr in f0..f1 {
                    let pos = frame_nr * FLAC_BLOCK;
                    let bs = (n - pos).min(FLAC_BLOCK);
                    flac_quantisieren_block(
                        bits,
                        &l[pos..pos + bs],
                        &r[pos..pos + bs],
                        &mut dither,
                        &mut scratch.ql[..bs],
                        &mut scratch.qr[..bs],
                        None,
                    );
                    flac_frame(&mut local, &mut scratch, frame_nr as u64, sr, bits, bs);
                }
                local
            }));
        }
        let digest = flac_md5_berechnen(bits, l, r);
        let teile: Vec<Vec<u8>> = handles.into_iter().map(|h| h.join().expect("FLAC-Worker")).collect();
        (digest, teile)
    });

    let hdr = flac_streaminfo_header(sr, bits, n, &digest);
    let mut f = std::fs::File::create(pfad).map_err(|e| format!("FLAC-Export: {}: {e}", pfad.display()))?;
    f.write_all(&hdr).map_err(|e| format!("FLAC-Export: {e}"))?;
    for teil in &teile {
        f.write_all(teil).map_err(|e| format!("FLAC-Export: {e}"))?;
    }
    f.sync_all().map_err(|e| format!("FLAC-Export: {e}"))?;
    Ok(())
}

fn flac_frame(out: &mut Vec<u8>, scratch: &mut FlacScratch, frame_nr: u64, sr: u32, bits: u16, bs: usize) {
    let start = out.len();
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

    scratch.bw.clear();
    flac_subframe(&mut scratch.bw, &mut scratch.u, bits, &scratch.ql[..bs]);
    flac_subframe(&mut scratch.bw, &mut scratch.u, bits, &scratch.qr[..bs]);
    scratch.bw.flush_byte();
    out.extend_from_slice(&scratch.bw.bytes);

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

fn flac_subframe(bw: &mut BitWriter, u_bufs: &mut [[u32; FLAC_BLOCK]; 5], bits: u16, s: &[i32]) {
    let n = s.len();
    let bps = bits as u32;
    // 1) Constant?
    let s0 = s[0];
    if s.iter().all(|&x| x == s0) {
        bw.write_bits(0, 8); // pad 0, type 000000 (Constant), wasted 0
        bw.write_signed(s0 as i64, bps);
        return;
    }

    // 2) Alle 5 Fixed-LPC-Ordnungen (0..=4) in einem einzigen laufenden Differenz-Durchlauf
    //    berechnen und direkt gefaltet ablegen (spart 5x Schleifen, 3x fold_signed und 0 Heap-Allocs).
    let mut sum_u = [0u64; 5];
    let mut max_u = [0u32; 5];
    let (mut p0, mut p1, mut p2, mut p3) = (0i32, 0i32, 0i32, 0i32);

    let vorlauf = n.min(4);
    for (i, &x) in s[..vorlauf].iter().enumerate() {
        let r0 = x;
        let u0 = fold_signed_i32(r0);
        u_bufs[0][i] = u0;
        sum_u[0] += u0 as u64;
        max_u[0] = max_u[0].max(u0);

        let r1 = r0 - p0;
        p0 = r0;
        if i >= 1 {
            let u1 = fold_signed_i32(r1);
            u_bufs[1][i - 1] = u1;
            sum_u[1] += u1 as u64;
            max_u[1] = max_u[1].max(u1);

            let r2 = r1 - p1;
            p1 = r1;
            if i >= 2 {
                let u2 = fold_signed_i32(r2);
                u_bufs[2][i - 2] = u2;
                sum_u[2] += u2 as u64;
                max_u[2] = max_u[2].max(u2);

                let r3 = r2 - p2;
                p2 = r2;
                if i >= 3 {
                    let u3 = fold_signed_i32(r3);
                    u_bufs[3][i - 3] = u3;
                    sum_u[3] += u3 as u64;
                    max_u[3] = max_u[3].max(u3);
                    p3 = r3;
                }
            }
        }
    }

    if n > 4 {
        let [b0, b1, b2, b3, b4] = u_bufs;
        for i in 4..n {
            let r0 = s[i];
            let r1 = r0 - p0;
            p0 = r0;
            let r2 = r1 - p1;
            p1 = r1;
            let r3 = r2 - p2;
            p2 = r2;
            let r4 = r3 - p3;
            p3 = r3;

            let u0 = fold_signed_i32(r0);
            let u1 = fold_signed_i32(r1);
            let u2 = fold_signed_i32(r2);
            let u3 = fold_signed_i32(r3);
            let u4 = fold_signed_i32(r4);

            b0[i] = u0;
            b1[i - 1] = u1;
            b2[i - 2] = u2;
            b3[i - 3] = u3;
            b4[i - 4] = u4;

            sum_u[0] += u0 as u64;
            sum_u[1] += u1 as u64;
            sum_u[2] += u2 as u64;
            sum_u[3] += u3 as u64;
            sum_u[4] += u4 as u64;

            max_u[0] = max_u[0].max(u0);
            max_u[1] = max_u[1].max(u1);
            max_u[2] = max_u[2].max(u2);
            max_u[3] = max_u[3].max(u3);
            max_u[4] = max_u[4].max(u4);
        }
    }

    let verbatim_bits = 8 + (n as u64) * (bps as u64);
    let mut best_bits = verbatim_bits;
    let mut best_order: Option<(usize, u32)> = None;

    for order in 0..=4usize {
        if n <= order {
            continue;
        }
        let m = n - order;
        let avg = (sum_u[order] / m as u64).max(1);
        let p = (63 - avg.leading_zeros()).min(30);
        if ((max_u[order] as u64) >> p) > 4096 {
            continue;
        }
        let base_est: u64 = 8 + (order as u64) * (bps as u64) + 2 + 4 + 5 + (m as u64) * (1 + p as u64);
        if base_est >= best_bits {
            continue;
        }
        let q_sum: u64 = u_bufs[order][..m].iter().map(|&u| (u >> p) as u64).sum();
        let est = base_est + q_sum;
        if est < best_bits {
            best_bits = est;
            best_order = Some((order, p));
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
        let m = n - order;
        for &u in &u_bufs[order][..m] {
            bw.write_rice(u as u64, p, mask);
        }
    } else {
        // Verbatim: 0 | 000001 | 0 = 0x02
        bw.write_bits(0x02, 8);
        for &v in s {
            bw.write_signed(v as i64, bps);
        }
    }
}

/// Verzweigungsfreie Zigzag-Faltung für `|r| <= 2^27` (bitgleich zu `r >= 0 ? 2r : -2r - 1`).
#[inline]
fn fold_signed_i32(r: i32) -> u32 {
    ((r << 1) ^ (r >> 31)) as u32
}

struct BitWriter {
    bytes: Vec<u8>,
    acc: u64,
    nbits: u32,
}

impl BitWriter {
    fn neu() -> Self {
        BitWriter { bytes: Vec::with_capacity(FLAC_BLOCK * 8), acc: 0, nbits: 0 }
    }
    #[inline]
    fn clear(&mut self) {
        self.bytes.clear();
        self.acc = 0;
        self.nbits = 0;
    }
    #[inline]
    fn write_bits(&mut self, val: u64, bits: u32) {
        if bits == 0 {
            return;
        }
        let mask = if bits >= 64 { u64::MAX } else { (1u64 << bits) - 1 };
        self.acc = (self.acc << bits) | (val & mask);
        self.nbits += bits;
        if self.nbits >= 32 {
            self.nbits -= 32;
            let word = (self.acc >> self.nbits) as u32;
            self.bytes.extend_from_slice(&word.to_be_bytes());
        }
    }
    #[inline]
    fn write_signed(&mut self, val: i64, bits: u32) {
        self.write_bits(val as u64, bits);
    }
    #[inline]
    fn write_rice(&mut self, u: u64, p: u32, mask: u64) {
        let q = u >> p;
        let total = q + 1 + p as u64;
        if total <= 32 {
            let bits = total as u32;
            let val = (1u64 << p) | (u & mask);
            self.acc = (self.acc << bits) | val;
            self.nbits += bits;
            if self.nbits >= 32 {
                self.nbits -= 32;
                let word = (self.acc >> self.nbits) as u32;
                self.bytes.extend_from_slice(&word.to_be_bytes());
            }
        } else {
            self.write_unary(q);
            if p > 0 {
                self.write_bits(u & mask, p);
            }
        }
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
        while self.nbits >= 8 {
            self.nbits -= 8;
            self.bytes.push((self.acc >> self.nbits) as u8);
        }
        if self.nbits > 0 {
            self.bytes.push((self.acc << (8 - self.nbits)) as u8);
            self.acc = 0;
            self.nbits = 0;
        }
    }
}

const FLAC_CRC8_TAB: [u8; 256] = {
    let mut tab = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u8;
        let mut b = 0;
        while b < 8 {
            c = if c & 0x80 != 0 { (c << 1) ^ 0x07 } else { c << 1 };
            b += 1;
        }
        tab[i] = c;
        i += 1;
    }
    tab
};

const FLAC_CRC16_TAB: [[u16; 256]; 8] = {
    let mut tab = [[0u16; 256]; 8];
    let mut i = 0usize;
    while i < 256 {
        let mut c = (i as u16) << 8;
        let mut b = 0;
        while b < 8 {
            c = if c & 0x8000 != 0 { (c << 1) ^ 0x8005 } else { c << 1 };
            b += 1;
        }
        tab[0][i] = c;
        i += 1;
    }
    let mut t = 1usize;
    while t < 8 {
        let mut j = 0usize;
        while j < 256 {
            let prev = tab[t - 1][j];
            tab[t][j] = (prev << 8) ^ tab[0][(prev >> 8) as usize];
            j += 1;
        }
        t += 1;
    }
    tab
};

#[inline]
fn flac_crc8(data: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &b in data {
        crc = FLAC_CRC8_TAB[(crc ^ b) as usize];
    }
    crc
}

#[inline]
fn flac_crc16(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    let chunks = data.chunks_exact(8);
    let rem = chunks.remainder();
    for c in chunks {
        crc = FLAC_CRC16_TAB[7][(c[0] ^ (crc >> 8) as u8) as usize]
            ^ FLAC_CRC16_TAB[6][(c[1] ^ (crc & 0xFF) as u8) as usize]
            ^ FLAC_CRC16_TAB[5][c[2] as usize]
            ^ FLAC_CRC16_TAB[4][c[3] as usize]
            ^ FLAC_CRC16_TAB[3][c[4] as usize]
            ^ FLAC_CRC16_TAB[2][c[5] as usize]
            ^ FLAC_CRC16_TAB[1][c[6] as usize]
            ^ FLAC_CRC16_TAB[0][c[7] as usize];
    }
    for &b in rem {
        crc = (crc << 8) ^ FLAC_CRC16_TAB[0][(((crc >> 8) as u8) ^ b) as usize];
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
        for i in 0..16 {
            let f = (b & c) | ((!b) & d);
            let tmp = d;
            d = c;
            c = b;
            b = b.wrapping_add(a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[i]).rotate_left(S[i]));
            a = tmp;
        }
        for i in 16..32 {
            let f = (d & b) | ((!d) & c);
            let g = (5 * i + 1) & 15;
            let tmp = d;
            d = c;
            c = b;
            b = b.wrapping_add(a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]).rotate_left(S[i]));
            a = tmp;
        }
        for i in 32..48 {
            let f = b ^ c ^ d;
            let g = (3 * i + 5) & 15;
            let tmp = d;
            d = c;
            c = b;
            b = b.wrapping_add(a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]).rotate_left(S[i]));
            a = tmp;
        }
        for i in 48..64 {
            let f = c ^ (b | (!d));
            let g = (7 * i) & 15;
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

    #[test]
    fn crc_und_quantisierung_und_tpdf_sprung_bitgleich() {
        // 1) CRC-8 und CRC-16 gegen Bit-für-Bit-Referenz
        fn ref_crc8(data: &[u8]) -> u8 {
            let mut crc = 0u8;
            for &b in data {
                crc ^= b;
                for _ in 0..8 {
                    crc = if crc & 0x80 != 0 { (crc << 1) ^ 0x07 } else { crc << 1 };
                }
            }
            crc
        }
        fn ref_crc16(data: &[u8]) -> u16 {
            let mut crc = 0u16;
            for &b in data {
                crc ^= (b as u16) << 8;
                for _ in 0..8 {
                    crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x8005 } else { crc << 1 };
                }
            }
            crc
        }
        let mut muster = Vec::with_capacity(2051);
        let mut x = 0xCAFE_BABEu32;
        for _ in 0..2051 {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            muster.push((x >> 24) as u8);
        }
        for len in [0usize, 1, 2, 7, 8, 9, 15, 16, 17, 63, 64, 513, 2051] {
            assert_eq!(flac_crc8(&muster[..len]), ref_crc8(&muster[..len]), "CRC8 len={len}");
            assert_eq!(flac_crc16(&muster[..len]), ref_crc16(&muster[..len]), "CRC16 len={len}");
        }

        // 2) f32_zu_i24 bitgleich zu f32::round() inkl. Grenzfällen
        let grenz = [
            0.0f32,
            -0.0,
            1.0,
            -1.0,
            1.5,
            -1.5,
            0.5 / 8_388_607.0,
            -0.5 / 8_388_607.0,
            0.49999997 / 8_388_607.0,
            -0.49999997 / 8_388_607.0,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ];
        for &v in &grenz {
            let ref_i24 = (v.clamp(-1.0, 1.0) * 8_388_607.0).round().clamp(-8_388_608.0, 8_388_607.0) as i32;
            assert_eq!(f32_zu_i24(v), ref_i24, "f32_zu_i24({v:?})");
        }

        // 3) Tpdf::springen exakt gleich zu sequentiellen Schritten
        let mut seq = Tpdf::neu();
        for steps in [0u64, 1, 2, 3, 7, 16, 1024, 16_384, 65_537] {
            let mut spr = Tpdf::neu();
            spr.springen(steps);
            let mut tmp = Tpdf::neu();
            for _ in 0..steps {
                let _ = tmp.u();
            }
            assert_eq!(spr.0, tmp.0, "Tpdf::springen({steps})");
        }
        let _ = seq.u();

        // 4) Paralleler 16- und 24-Bit-FLAC-Export (> 8 Blöcke = 40_000 Frames) exakt dekodierbar + flac -t
        let sr = 48_000u32;
        let n = 40_000usize;
        let l: Vec<f32> = (0..n).map(|i| (0.55 * (TAU * 330.0 * i as f64 / sr as f64).sin()) as f32).collect();
        let r: Vec<f32> = (0..n).map(|i| (0.45 * (TAU * 550.0 * i as f64 / sr as f64).cos()) as f32).collect();
        let dir = std::env::temp_dir().join(format!("osynth-flac-par-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for bits in [16u16, 24u16] {
            let pfad = dir.join(format!("par-{bits}.flac"));
            datei_schreiben(&pfad, sr, ExportFormat::Flac { bits }, &l, &r).unwrap();
            let roh = crate::samples::dekodieren(&pfad).unwrap();
            assert_eq!(roh.kanaele[0].len(), n);
            let tol = if bits == 16 { 1.5e-4 } else { 2e-6 };
            let max_err = roh.kanaele[0].iter().zip(&l).chain(roh.kanaele[1].iter().zip(&r)).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
            assert!(max_err < tol, "Paralleles FLAC {bits}-Bit Abweichung {max_err}");
            if let Ok(st) = Command::new("flac").args(["-t", "--totally-silent"]).arg(&pfad).status() {
                assert!(st.success(), "flac -t lehnte parallele {bits}-Bit-Datei ab");
            }
        }
        // 5) WAV 16/24/32f exakt bitgleich zu hound::WavWriter
        for bits in [16u16, 24u16, 32u16] {
            let p_neu = dir.join(format!("neu-{bits}.wav"));
            let p_ref = dir.join(format!("ref-{bits}.wav"));
            wav_schreiben(&p_neu, sr, bits, &l[..2048], &r[..2048]).unwrap();
            let spec = hound::WavSpec {
                channels: 2,
                sample_rate: sr,
                bits_per_sample: bits,
                sample_format: if bits == 32 { hound::SampleFormat::Float } else { hound::SampleFormat::Int },
            };
            let mut w = hound::WavWriter::create(&p_ref, spec).unwrap();
            let mut d = Tpdf::neu();
            for i in 0..2048 {
                for x in [l[i], r[i]] {
                    match bits {
                        32 => w.write_sample(x).unwrap(),
                        24 => w.write_sample(f32_zu_i24(x)).unwrap(),
                        _ => w.write_sample(d.i16(x)).unwrap(),
                    }
                }
            }
            w.finalize().unwrap();
            let b_neu = std::fs::read(&p_neu).unwrap();
            let b_ref = std::fs::read(&p_ref).unwrap();
            assert_eq!(b_neu.len(), b_ref.len(), "WAV {bits}-Bit Länge");
            let diff_pos = b_neu.iter().zip(&b_ref).position(|(a, b)| a != b);
            assert_eq!(diff_pos, None, "WAV {bits}-Bit Byte-Unterschied bei Offset {:?}: neu={:?} ref={:?}", diff_pos, &b_neu[..b_neu.len().min(68)], &b_ref[..b_ref.len().min(68)]);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
