//! Sicherheits- und Regressionstests für Audio-Dekoder (SECH-4):
//! - Symphonia-SampleBuffer-Panic bei variabler Blockgröße (Stereo FLAC)
//! - 44-Byte-WAV OOM-Bombe (`sample_rate = u32::MAX`)
//! - Bit-Shift-Überlauf (`bits_per_sample = 128`)
//! - Dekompressionsbomben / unbegrenzte Abtastraten & Frames
use std::path::Path;

fn flac_crc8(d: &[u8]) -> u8 {
    let mut c = 0u8;
    for &b in d {
        c ^= b;
        for _ in 0..8 {
            c = if c & 0x80 != 0 { (c << 1) ^ 0x07 } else { c << 1 };
        }
    }
    c
}

fn flac_crc16(d: &[u8]) -> u16 {
    let mut c = 0u16;
    for &b in d {
        c ^= (b as u16) << 8;
        for _ in 0..8 {
            c = if c & 0x8000 != 0 { (c << 1) ^ 0x8005 } else { c << 1 };
        }
    }
    c
}

fn flac_utf8_u64(n: u64, aus: &mut Vec<u8>) {
    if n < 0x80 {
        aus.push(n as u8);
    } else if n < 0x800 {
        aus.push(0xC0 | (n >> 6) as u8);
        aus.push(0x80 | (n & 0x3F) as u8);
    } else if n < 0x1_0000 {
        aus.push(0xE0 | (n >> 12) as u8);
        aus.push(0x80 | ((n >> 6) & 0x3F) as u8);
        aus.push(0x80 | (n & 0x3F) as u8);
    } else if n < 0x20_0000 {
        aus.push(0xF0 | (n >> 18) as u8);
        aus.push(0x80 | ((n >> 12) & 0x3F) as u8);
        aus.push(0x80 | ((n >> 6) & 0x3F) as u8);
        aus.push(0x80 | (n & 0x3F) as u8);
    } else if n < 0x400_0000 {
        aus.push(0xF8 | (n >> 24) as u8);
        aus.push(0x80 | ((n >> 18) & 0x3F) as u8);
        aus.push(0x80 | ((n >> 12) & 0x3F) as u8);
        aus.push(0x80 | ((n >> 6) & 0x3F) as u8);
        aus.push(0x80 | (n & 0x3F) as u8);
    } else {
        aus.push(0xFC | (n >> 30) as u8);
        aus.push(0x80 | ((n >> 24) & 0x3F) as u8);
        aus.push(0x80 | ((n >> 18) & 0x3F) as u8);
        aus.push(0x80 | ((n >> 12) & 0x3F) as u8);
        aus.push(0x80 | ((n >> 6) & 0x3F) as u8);
        aus.push(0x80 | (n & 0x3F) as u8);
    }
}

/// Gültige Stereo-FLAC-Datei (~71 Bytes) mit variabler Blockgröße:
/// Frame 1 = 1024 Frames, Frame 2 = 2048 Frames (insgesamt 3072 Stereo-Frames, 16 Bit, 48 kHz).
fn variable_blocksize_stereo_flac() -> Vec<u8> {
    let mut d = Vec::new();
    d.extend_from_slice(b"fLaC");
    d.extend_from_slice(&[0x80, 0x00, 0x00, 0x22]); // STREAMINFO (last=1, len=34)
    d.extend_from_slice(&1024u16.to_be_bytes()); // min_blocksize
    d.extend_from_slice(&2048u16.to_be_bytes()); // max_blocksize
    d.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
    let packed: u64 = (48_000u64 << 44) | (1u64 << 41) | (15u64 << 36) | 3072u64;
    d.extend_from_slice(&packed.to_be_bytes());
    d.extend_from_slice(&[0u8; 16]);

    let mut frame = |bs_code: u8, sample_nr: u64, l_val: i16, r_val: i16| {
        let start = d.len();
        d.extend_from_slice(&[0xFF, 0xF9]); // sync + variable blocksize
        d.push((bs_code << 4) | 0b1010); // bs_code + 48 kHz
        d.push(0x18); // Stereo unabhängig (0001), 16 Bit (100), 0
        flac_utf8_u64(sample_nr, &mut d);
        let c8 = flac_crc8(&d[start..]);
        d.push(c8);
        d.push(0x00); // Constant subframe L
        d.extend_from_slice(&l_val.to_be_bytes());
        d.push(0x00); // Constant subframe R
        d.extend_from_slice(&r_val.to_be_bytes());
        let c16 = flac_crc16(&d[start..]);
        d.extend_from_slice(&c16.to_be_bytes());
    };
    frame(0b1010, 0, 4096, -4096); // 1024 Frames
    frame(0b1011, 1024, 8192, -8192); // 2048 Frames
    d
}

/// Winzige (~32 KiB) gültige Stereo-FLAC-Dekompressionsbombe mit > 120_000_000 Frames
/// (Konstant-Unterrahmen à 65535 Frames, `total_samples = 0` im STREAMINFO).
fn flac_decompression_bomb(anzahl_rahmen: u64) -> Vec<u8> {
    const BS: usize = 65_535;
    let mut d = Vec::new();
    d.extend_from_slice(b"fLaC");
    d.extend_from_slice(&[0x80, 0x00, 0x00, 0x22]);
    d.extend_from_slice(&(BS as u16).to_be_bytes());
    d.extend_from_slice(&(BS as u16).to_be_bytes());
    d.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
    // total_samples = 0 (unbekannt), 48 kHz, Stereo, 16 Bit
    let packed: u64 = (48_000u64 << 44) | (1u64 << 41) | (15u64 << 36);
    d.extend_from_slice(&packed.to_be_bytes());
    d.extend_from_slice(&[0u8; 16]);

    for nr in 0..anzahl_rahmen {
        let start = d.len();
        d.extend_from_slice(&[0xFF, 0xF8]); // fixed blocksize
        d.push(0b0111_1010); // 16-bit explicit blocksize, 48 kHz
        d.push(0x18); // 2 ch, 16-bit
        flac_utf8_u64(nr, &mut d);
        d.extend_from_slice(&((BS - 1) as u16).to_be_bytes());
        let c8 = flac_crc8(&d[start..]);
        d.push(c8);
        d.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x00]); // 2x Constant 0
        let c16 = flac_crc16(&d[start..]);
        d.extend_from_slice(&c16.to_be_bytes());
    }
    d
}

fn wav_44(fmt_tag: u16, channels: u16, sample_rate: u32, bits_per_sample: u16, data_len: u32) -> Vec<u8> {
    let block_align = channels.saturating_mul(bits_per_sample / 8).max(1);
    let byte_rate = sample_rate.saturating_mul(block_align as u32);
    let mut d = Vec::with_capacity(44);
    d.extend_from_slice(b"RIFF");
    d.extend_from_slice(&36u32.saturating_add(data_len).to_le_bytes());
    d.extend_from_slice(b"WAVEfmt ");
    d.extend_from_slice(&16u32.to_le_bytes());
    d.extend_from_slice(&fmt_tag.to_le_bytes());
    d.extend_from_slice(&channels.to_le_bytes());
    d.extend_from_slice(&sample_rate.to_le_bytes());
    d.extend_from_slice(&byte_rate.to_le_bytes());
    d.extend_from_slice(&block_align.to_le_bytes());
    d.extend_from_slice(&bits_per_sample.to_le_bytes());
    d.extend_from_slice(b"data");
    d.extend_from_slice(&data_len.to_le_bytes());
    assert_eq!(d.len(), 44);
    d
}

fn schreiben(dir: &Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, bytes).unwrap();
    p
}

#[test]
fn variable_blocksize_stereo_flac_kein_panic_in_sampler() {
    let tmp = tempfile::tempdir().unwrap();
    let flac = schreiben(tmp.path(), "varbs.flac", &variable_blocksize_stereo_flac());
    let (rate, l, r) = osynth::eigen::sampler::datei_zu_pcm(&flac).expect("Sampler-Dekoder muss variable Stereo-FLAC lesen");
    assert_eq!(rate, 48_000);
    assert_eq!(l.len(), 3072);
    assert_eq!(r.len(), 3072);
    assert!((l[0] - 4096.0 / 32768.0).abs() < 1e-4);
    assert!((r[0] + 4096.0 / 32768.0).abs() < 1e-4);
    assert!((l[1024] - 8192.0 / 32768.0).abs() < 1e-4);
    assert!((r[1024] + 8192.0 / 32768.0).abs() < 1e-4);
}

#[test]
fn variable_blocksize_stereo_flac_kein_panic_in_wellenform() {
    let tmp = tempfile::tempdir().unwrap();
    let flac = schreiben(tmp.path(), "varbs.flac", &variable_blocksize_stereo_flac());
    let u = osynth::wellenform::berechnen(&flac).expect("Wellenform-Dekoder muss variable Stereo-FLAC lesen");
    assert_eq!(u.abtastrate, 48_000);
    assert_eq!(u.frames, 3072);
}

#[test]
fn variable_blocksize_stereo_flac_kein_panic_in_sample_info() {
    let tmp = tempfile::tempdir().unwrap();
    let flac = schreiben(tmp.path(), "varbs.flac", &variable_blocksize_stereo_flac());
    let m = osynth::sample_info::klang_analysieren(&flac).expect("Sample-Info muss variable Stereo-FLAC analysieren");
    assert_eq!(m.abtastrate, 48_000);
    assert!((m.dauer_s - 3072.0 / 48_000.0).abs() < 1e-4);
}

#[test]
fn variable_blocksize_stereo_flac_kein_panic_in_sitzung() {
    let tmp = tempfile::tempdir().unwrap();
    let flac = schreiben(tmp.path(), "varbs.flac", &variable_blocksize_stereo_flac());
    let mut s = osynth::sitzung::Sitzung::neu(&tmp.path().join("proj"), "VarBs").unwrap();
    let info = s.sample_importieren(&flac).expect("Sitzung muss variable Stereo-FLAC importieren");
    assert_eq!(info.abtastrate, 48_000);
    assert_eq!(info.kanaele, 2);
    assert!((info.dauer_s - 3072.0 / 48_000.0).abs() < 1e-4);
}

#[test]
fn wav_44_bytes_rate_u32_max_kein_oom_in_sample_info() {
    let tmp = tempfile::tempdir().unwrap();
    // 8-Bit Mono PCM: block_align = 1, byte_rate = u32::MAX (gültig für hound!)
    let wav = schreiben(tmp.path(), "oom_rate.wav", &wav_44(1, 1, u32::MAX, 8, 0));
    let start = std::time::Instant::now();
    assert!(osynth::sample_info::klang_analysieren(&wav).is_none());
    assert!(start.elapsed().as_millis() < 200, "darf nicht lange blockieren");
    assert!(osynth::eigen::sampler::datei_zu_pcm(&wav).is_err());
    assert!(osynth::wellenform::berechnen(&wav).is_err());
    let mut s = osynth::sitzung::Sitzung::neu(&tmp.path().join("proj_rate"), "Rate").unwrap();
    assert!(s.sample_importieren(&wav).is_err());
}

#[test]
fn wav_44_bytes_bits_128_kein_shift_panic_in_sampler() {
    let tmp = tempfile::tempdir().unwrap();
    let wav = schreiben(tmp.path(), "bps128.wav", &wav_44(1, 1, 48_000, 128, 0));
    assert!(osynth::eigen::sampler::datei_zu_pcm(&wav).is_err());
    assert!(osynth::wellenform::berechnen(&wav).is_err());
    assert!(osynth::sample_info::klang_analysieren(&wav).is_none());
}

#[test]
fn wav_zu_viele_kanaele_abgelehnt() {
    let tmp = tempfile::tempdir().unwrap();
    let wav = schreiben(tmp.path(), "ch65.wav", &wav_44(1, 65, 48_000, 16, 0));
    assert!(osynth::eigen::sampler::datei_zu_pcm(&wav).is_err());
    assert!(osynth::wellenform::berechnen(&wav).is_err());
    assert!(osynth::sample_info::klang_analysieren(&wav).is_none());
}

#[test]
fn flac_dekompressionsbombe_wird_abgelehnt() {
    let tmp = tempfile::tempdir().unwrap();
    // 1) Deklarierte Überlänge in STREAMINFO (> 120_000_000 Frames) -> sofortige Ablehnung ohne Dekodierung
    let mut decl = Vec::new();
    decl.extend_from_slice(b"fLaC");
    decl.extend_from_slice(&[0x80, 0x00, 0x00, 0x22]);
    decl.extend_from_slice(&1024u16.to_be_bytes());
    decl.extend_from_slice(&1024u16.to_be_bytes());
    decl.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
    let packed_decl: u64 = (48_000u64 << 44) | (1u64 << 41) | (15u64 << 36) | 120_000_001u64;
    decl.extend_from_slice(&packed_decl.to_be_bytes());
    decl.extend_from_slice(&[0u8; 16]);
    let p_decl = schreiben(tmp.path(), "bomb_decl.flac", &decl);
    assert!(osynth::eigen::sampler::datei_zu_pcm(&p_decl).is_err());
    assert!(osynth::wellenform::berechnen(&p_decl).is_err());
    let mut s = osynth::sitzung::Sitzung::neu(&tmp.path().join("proj_bomb_decl"), "BombDecl").unwrap();
    assert!(s.sample_importieren(&p_decl).is_err());

    // 2) Unangekündigte Streaming-Bombe (total_samples = 0, 1835 * 65535 = 120_256_725 Frames, ~32 KiB)
    let bomb = schreiben(tmp.path(), "bomb_stream.flac", &flac_decompression_bomb(1835));
    assert!(osynth::wellenform::berechnen(&bomb).is_err());
    let mut s2 = osynth::sitzung::Sitzung::neu(&tmp.path().join("proj_bomb"), "Bomb").unwrap();
    assert!(s2.sample_importieren(&bomb).is_err());
}
