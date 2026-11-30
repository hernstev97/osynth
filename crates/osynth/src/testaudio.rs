//! Testdateien für Tests, ohne Systempakete (kein ffmpeg): WAV über `hound`, FLAC und MP3
//! von Hand geschrieben.
//!
//! * FLAC: Rahmen mit VERBATIM-Unterrahmen (unkomprimiert, aber gültiges FLAC mit CRC).
//! * MP3: MPEG-1 Layer III, 48 kHz, Mono, 128 kbit/s, stille Rahmen (Seiteninfo null).
//!   Ohne Xing-Kopf: Die Länge steht nirgends im Kopf, ein Leser muss die Rahmen zählen.
use std::path::Path;

/// 16-Bit-WAV, Stereo.
pub fn wav(pfad: &Path, rate: u32, frames: usize, f: impl Fn(usize) -> (f32, f32)) {
    let spec = hound::WavSpec { channels: 2, sample_rate: rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(pfad, spec).expect("WAV anlegen");
    for i in 0..frames {
        let (l, r) = f(i);
        w.write_sample((l.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
        w.write_sample((r.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}

/// Sinus-Hilfe: Stereo-Sinus mit Frequenz `hz` und Spitze `spitze`.
pub fn sinus(rate: u32, hz: f32, spitze: f32) -> impl Fn(usize) -> (f32, f32) {
    move |i| {
        let x = (i as f32 / rate as f32 * hz * std::f32::consts::TAU).sin() * spitze;
        (x, x)
    }
}

fn crc8(d: &[u8]) -> u8 {
    let mut c = 0u8;
    for &b in d {
        c ^= b;
        for _ in 0..8 {
            c = if c & 0x80 != 0 { (c << 1) ^ 0x07 } else { c << 1 };
        }
    }
    c
}

fn crc16(d: &[u8]) -> u16 {
    let mut c = 0u16;
    for &b in d {
        c ^= (b as u16) << 8;
        for _ in 0..8 {
            c = if c & 0x8000 != 0 { (c << 1) ^ 0x8005 } else { c << 1 };
        }
    }
    c
}

/// Rahmennummer im FLAC-UTF-8-Format (bis 2¹⁶ reicht für Tests).
fn utf8_zahl(n: u32, aus: &mut Vec<u8>) {
    if n < 0x80 {
        aus.push(n as u8);
    } else if n < 0x800 {
        aus.push(0xC0 | (n >> 6) as u8);
        aus.push(0x80 | (n & 0x3F) as u8);
    } else {
        assert!(n < 0x10000);
        aus.push(0xE0 | (n >> 12) as u8);
        aus.push(0x80 | ((n >> 6) & 0x3F) as u8);
        aus.push(0x80 | (n & 0x3F) as u8);
    }
}

/// 16-Bit-FLAC, Stereo (Rahmen zu 4096 Frames, unkomprimiert).
pub fn flac(pfad: &Path, rate: u32, frames: usize, f: impl Fn(usize) -> (f32, f32)) {
    const BLOCK: usize = 4096;
    let s16 = |x: f32| (x.clamp(-1.0, 1.0) * 32767.0) as i16;
    let mut d = Vec::new();
    d.extend_from_slice(b"fLaC");
    // STREAMINFO, letzter Metadatenblock
    d.push(0x80);
    d.extend_from_slice(&[0, 0, 34]);
    let mut si = Vec::new();
    si.extend_from_slice(&(BLOCK as u16).to_be_bytes());
    si.extend_from_slice(&(BLOCK as u16).to_be_bytes());
    si.extend_from_slice(&[0, 0, 0, 0, 0, 0]); // Rahmengrößen unbekannt
    // 20 Bit Rate, 3 Bit Kanäle−1, 5 Bit Bits−1, 36 Bit Frames
    let x: u64 = ((rate as u64) << 44) | (1u64 << 41) | (15u64 << 36) | (frames as u64 & 0xF_FFFF_FFFF);
    si.extend_from_slice(&x.to_be_bytes());
    si.extend_from_slice(&[0u8; 16]); // MD5 unbekannt
    d.extend_from_slice(&si);
    let mut nr = 0u32;
    let mut i = 0usize;
    while i < frames {
        let n = (frames - i).min(BLOCK);
        let start = d.len();
        d.extend_from_slice(&[0xFF, 0xF8]);
        // Blockgröße: 16 Bit am Ende des Kopfs; Rate aus STREAMINFO
        d.push(0x70);
        // Kanäle: 2 unabhängig (0001), 16 Bit (100), 0
        d.push(0x18);
        utf8_zahl(nr, &mut d);
        d.extend_from_slice(&((n - 1) as u16).to_be_bytes());
        let c = crc8(&d[start..]);
        d.push(c);
        for k in 0..2 {
            d.push(0x02); // VERBATIM, keine verschwendeten Bits
            for j in 0..n {
                let (l, r) = f(i + j);
                d.extend_from_slice(&s16(if k == 0 { l } else { r }).to_be_bytes());
            }
        }
        let c = crc16(&d[start..]);
        d.extend_from_slice(&c.to_be_bytes());
        i += n;
        nr += 1;
    }
    std::fs::write(pfad, d).expect("FLAC schreiben");
}

/// Stilles MP3 (48 kHz, Mono), `rahmen` × 1152 Frames lang, ohne Xing-Kopf.
pub fn mp3_still(pfad: &Path, rahmen: usize) {
    // 144 × 128000 / 48000 = 384 Bytes je Rahmen, ohne Auffüllung
    let mut r = vec![0u8; 384];
    r[..4].copy_from_slice(&[0xFF, 0xFB, 0x94, 0xC0]);
    let mut d = Vec::with_capacity(384 * rahmen);
    for _ in 0..rahmen {
        d.extend_from_slice(&r);
    }
    std::fs::write(pfad, d).expect("MP3 schreiben");
}
