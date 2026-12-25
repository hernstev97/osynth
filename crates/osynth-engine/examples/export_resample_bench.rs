//! Reproduzierbarer Offline-Benchmark für Stem-Export, Abtastratenwandlung,
//! Bandmaschinen-Varispeed (RT) und FLAC/WAV-Kodierung (stumm, deterministisch).
//!
//! Aufruf:
//! `OSYNTH_THIRD_PARTY=./third_party cargo run --release -p osynth-engine --example export_resample_bench`
use assert_no_alloc::{AllocDisabler, assert_no_alloc, violation_count};
use osynth_engine::bench_intern::{BenchBandlauf, datei_schreiben, sample_umrechnen, sample_umrechnen_um};
use osynth_engine::{
    Engine, ExportFormat, ExportOptionen, ExportQuelle, Normalisieren, SampleQuelle, StemZiel, sample_lesen,
};
use osynth_modell::{
    AudioClip, Ausgang, ClipInhalt, EigenGeraet, EqBand, EqEinstellung, EqTyp, Inhalt, KompEinstellung,
    KompTyp, Projekt, SampleVerweis, Send as ModellSend, SpurArt, neue_id,
};
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

struct TempSamples(HashMap<Inhalt, PathBuf>);
impl SampleQuelle for TempSamples {
    fn pfad(&self, sample: &SampleVerweis) -> PathBuf {
        self.0.get(&sample.inhalt).cloned().unwrap_or_default()
    }
}

fn fnv1a_bytes(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn fnv1a_f32(data: &[f32]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &x in data {
        for b in x.to_bits().to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

/// Exakte Referenz-Implementierung des Kaiser-gefensterten Sinc (beta=9, Z=32, fc=min(1,r)*0.97)
/// zur Genauigkeitsprüfung (< 1e-5).
fn referenz_kaiser_sinc(x: &[f32], r: f64, indices: &[usize]) -> Vec<f32> {
    fn bessel_i0(x: f64) -> f64 {
        let mut s = 1.0;
        let mut t = 1.0;
        for k in 1..60 {
            t *= (x / 2.0) / k as f64;
            s += t * t;
        }
        s
    }
    const Z: f64 = 32.0;
    let beta = 9.0;
    let i0b = bessel_i0(beta);
    let fc = r.min(1.0) * 0.97;
    let breite = Z / fc;
    let last = x.len() as i64 - 1;
    let mut out = Vec::with_capacity(indices.len());
    for &j in indices {
        let t = j as f64 / r;
        let k0 = ((t - breite).ceil() as i64).max(0);
        let k1 = ((t + breite).floor() as i64).min(last);
        let mut s = 0.0f64;
        for k in k0..=k1 {
            let d = (t - k as f64).abs() * fc;
            if d >= Z {
                continue;
            }
            let sinc = if d == 0.0 { 1.0 } else { (std::f64::consts::PI * d).sin() / (std::f64::consts::PI * d) };
            let u = d / Z;
            let w = bessel_i0(beta * (1.0 - u * u).sqrt()) / i0b;
            s += x[k as usize] as f64 * sinc * w;
        }
        out.push((s * fc) as f32);
    }
    out
}

fn wav_schreiben_44k(pfad: &Path, freq: f64, dauer_s: f64) -> SampleVerweis {
    let sr = 44_100u32;
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: sr,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(pfad, spec).expect("wav");
    let n = (dauer_s * sr as f64).round() as usize;
    for i in 0..n {
        let t = i as f64 / sr as f64;
        let env = (t * 20.0).min(1.0) * (1.0 - (t / dauer_s) * 0.25);
        let l = (0.30 * (TAU * freq * t).sin() + 0.12 * (TAU * freq * 2.01 * t).sin()) * env;
        let r = (0.28 * (TAU * freq * 1.003 * t).sin() + 0.10 * (TAU * freq * 3.01 * t).sin()) * env;
        w.write_sample((l.clamp(-1.0, 1.0) * 32_000.0) as i16).unwrap();
        w.write_sample((r.clamp(-1.0, 1.0) * 32_000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
    let bytes = std::fs::read(pfad).unwrap();
    SampleVerweis {
        datei: pfad.file_name().unwrap().to_string_lossy().into_owned(),
        inhalt: Inhalt::von_bytes(&bytes),
        bytes: bytes.len() as u64,
    }
}

fn eq_preset(f1: f64, f2: f64) -> EigenGeraet {
    let mut b0 = EqBand::neu(0, 60.0);
    b0.typ = EqTyp::Hochpass;
    let mut b1 = EqBand::neu(1, f1);
    b1.gain_db = -2.0;
    let mut b2 = EqBand::neu(2, f2);
    b2.gain_db = 1.5;
    EigenGeraet::KanalEq(EqEinstellung { baender: vec![b0, b1, b2], ..Default::default() })
}

fn komp_preset() -> EigenGeraet {
    EigenGeraet::Kompressor(KompEinstellung {
        typ: KompTyp::default(),
        schwelle_db: -18.0,
        ratio: 3.0,
        attack_ms: 10.0,
        release_ms: 80.0,
        ..Default::default()
    })
}

fn bench1_stem_export(root: &Path) {
    println!("=== Bench 1: Stem Export (32 tracks, 44.1 kHz -> 48 kHz, 2 FX/track + 2 return buses, 4s) ===");
    let sample_dir = root.join("bench1_samples");
    std::fs::create_dir_all(&sample_dir).unwrap();

    let mut p = Projekt::neu("StemBench32", 120.0);
    let mut pfade = HashMap::new();

    // 2 Return-Busse mit je 2 eigenen Effekten
    let ret1 = {
        let b = p.bus_hinzufuegen("Return A");
        b.ist_return = true;
        b.kanal.lautstaerke_db = -6.0;
        let g1 = b.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq);
        g1.eigen = Some(eq_preset(300.0, 4500.0));
        let g2 = b.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::Kompressor);
        g2.eigen = Some(komp_preset());
        b.id.clone()
    };
    let ret2 = {
        let b = p.bus_hinzufuegen("Return B");
        b.ist_return = true;
        b.kanal.lautstaerke_db = -8.0;
        let g1 = b.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq);
        g1.eigen = Some(eq_preset(500.0, 6000.0));
        let g2 = b.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::Kompressor);
        g2.eigen = Some(komp_preset());
        b.id.clone()
    };

    let mut spur_ziele = Vec::with_capacity(32);
    for i in 0..32usize {
        let freq = 110.0 + (i as f64) * 23.0;
        let wav_pfad = sample_dir.join(format!("track_{i:02}.wav"));
        let sv = wav_schreiben_44k(&wav_pfad, freq, 4.0);
        pfade.insert(sv.inhalt.clone(), wav_pfad);

        let sp = p.spur_hinzufuegen(&format!("Track {:02}", i + 1), SpurArt::Audio);
        sp.kanal.ausgang = Ausgang::Master;
        sp.kanal.lautstaerke_db = -6.0;
        sp.kanal.pan = ((i % 5) as f64 - 2.0) * 0.2;
        let g1 = sp.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq);
        g1.eigen = Some(eq_preset(200.0 + i as f64 * 15.0, 3000.0 + i as f64 * 40.0));
        let g2 = sp.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::Kompressor);
        g2.eigen = Some(komp_preset());
        // Jede Spur sendet an einen der beiden Return-Busse
        let ret = if i % 2 == 0 { ret1.clone() } else { ret2.clone() };
        sp.kanal.sends.push(ModellSend {
            id: neue_id("send"),
            ziel: ret,
            pegel_db: -12.0,
            vor_fader: false,
            aus: false,
        });
        let mut clip = AudioClip::neu(sv);
        clip.ohne_kantenblende = true;
        // 4 s bei 120 BPM = 8 Schläge
        sp.clip_hinzufuegen(&format!("Clip {i:02}"), 0.0, 8.0, ClipInhalt::Audio(clip));
        spur_ziele.push(StemZiel::Spur(sp.id.clone()));
    }
    let quelle = TempSamples(pfade);

    // 1a: Alle 32 Spur-Stems (mit_master_fx: false)
    let out_32 = root.join("bench1_out_32");
    let _ = std::fs::remove_dir_all(&out_32);
    let t0 = Instant::now();
    let erg = Engine::exportieren_erweitert(
        &p,
        &quelle,
        &ExportOptionen {
            ziel: out_32.clone(),
            bereich: Some((0.0, 8.0)),
            abtastrate: 48_000,
            format: ExportFormat::Wav { bits: 24 },
            ausklang_s: 0.0,
            normalisieren: Normalisieren::Aus,
            quelle: ExportQuelle::Stems { ziele: spur_ziele.clone(), mit_master_fx: false },
        },
        &mut |_| {},
    )
    .expect("Stem-Export 32");
    let dt_32 = t0.elapsed();
    assert_eq!(erg.dateien.len(), 32);
    let mut sum_peak = 0.0f64;
    let mut hash_32 = 0xcbf2_9ce4_8422_2325u64;
    for (pfad, db) in &erg.dateien {
        sum_peak += *db as f64;
        let bytes = std::fs::read(pfad).unwrap();
        hash_32 ^= fnv1a_bytes(&bytes);
        hash_32 = hash_32.wrapping_mul(0x0100_0000_01b3);
    }
    println!(
        "  1a) 32 track stems (24-bit WAV, 4s @ 48kHz): {:8.2} ms  ({:.2} ms/stem)  mean_peak={:.3} dBFS  hash={:#018x}",
        dt_32.as_secs_f64() * 1e3,
        dt_32.as_secs_f64() * 1e3 / 32.0,
        sum_peak / 32.0,
        hash_32
    );

    // 1b: Alle 32 Spuren + 2 Return-Busse (34 Stems — prüft Sample-Cache über Bus-Stems)
    let mut alle_ziele = spur_ziele;
    alle_ziele.push(StemZiel::Bus(ret1));
    alle_ziele.push(StemZiel::Bus(ret2));
    let out_34 = root.join("bench1_out_34");
    let _ = std::fs::remove_dir_all(&out_34);
    let t0 = Instant::now();
    let erg34 = Engine::exportieren_erweitert(
        &p,
        &quelle,
        &ExportOptionen {
            ziel: out_34.clone(),
            bereich: Some((0.0, 8.0)),
            abtastrate: 48_000,
            format: ExportFormat::Wav { bits: 24 },
            ausklang_s: 0.0,
            normalisieren: Normalisieren::Aus,
            quelle: ExportQuelle::Stems { ziele: alle_ziele, mit_master_fx: false },
        },
        &mut |_| {},
    )
    .expect("Stem-Export 34");
    let dt_34 = t0.elapsed();
    assert_eq!(erg34.dateien.len(), 34);
    println!(
        "  1b) 34 stems (32 tracks + 2 return buses):   {:8.2} ms  ({:.2} ms/stem)",
        dt_34.as_secs_f64() * 1e3,
        dt_34.as_secs_f64() * 1e3 / 34.0,
    );
}

fn bench2_resampler() {
    println!("=== Bench 2: Sample-Rate Resampling (3 min stereo) ===");
    // 2a: 44.1 kHz -> 48 kHz (7,938,000 frames × 2 ch)
    let n44 = 7_938_000usize;
    let mut x44_l = Vec::with_capacity(n44);
    let mut x44_r = Vec::with_capacity(n44);
    for i in 0..n44 {
        let t = i as f64 / 44_100.0;
        let a = (0.4 * (TAU * 997.0 * t).sin() + 0.25 * (TAU * 6311.0 * t).cos() + 0.15 * (TAU * 14_713.0 * t).sin()) as f32;
        let b = (0.35 * (TAU * 443.0 * t).sin() + 0.20 * (TAU * 8191.0 * t).sin()) as f32;
        x44_l.push(a);
        x44_r.push(b);
    }
    let t0 = Instant::now();
    let y48_l = sample_umrechnen(&x44_l, 44_100, 48_000);
    let y48_r = sample_umrechnen(&x44_r, 44_100, 48_000);
    let dt_44_48 = t0.elapsed();
    assert_eq!(y48_l.len(), 8_640_000);
    assert_eq!(y48_r.len(), 8_640_000);

    // Genauigkeitsprüfung gegen analytischen Kaiser-Sinc an 2000 deterministischen Stellen
    let test_idx: Vec<usize> = (0..2000).map(|k| 1000 + k * 4111).filter(|&i| i + 1000 < y48_l.len()).collect();
    let ref_44_48 = referenz_kaiser_sinc(&x44_l, 48_000.0 / 44_100.0, &test_idx);
    let err_44_48 = test_idx
        .iter()
        .zip(&ref_44_48)
        .map(|(&idx, &r)| (y48_l[idx] - r).abs())
        .fold(0.0f32, f32::max);
    println!(
        "  2a) 44.1 -> 48 kHz (3 min stereo, 7.938M x 2): {:8.2} ms  ({:.1} M samples/s)  max_err={:.2e}",
        dt_44_48.as_secs_f64() * 1e3,
        (2 * y48_l.len()) as f64 / dt_44_48.as_secs_f64() / 1e6,
        err_44_48
    );
    assert!(err_44_48 < 1e-5, "44.1->48 max_err={err_44_48}");

    // 2b: 96 kHz -> 48 kHz (3 min stereo = 17,280,000 frames × 2 ch)
    let n96 = 17_280_000usize;
    let mut x96_l = Vec::with_capacity(n96);
    let mut x96_r = Vec::with_capacity(n96);
    for i in 0..n96 {
        let t = i as f64 / 96_000.0;
        let a = (0.4 * (TAU * 997.0 * t).sin() + 0.25 * (TAU * 12_347.0 * t).cos() + 0.15 * (TAU * 31_000.0 * t).sin()) as f32;
        let b = (0.35 * (TAU * 443.0 * t).sin() + 0.20 * (TAU * 28_000.0 * t).sin()) as f32;
        x96_l.push(a);
        x96_r.push(b);
    }
    let t0 = Instant::now();
    let y48b_l = sample_umrechnen(&x96_l, 96_000, 48_000);
    let y48b_r = sample_umrechnen(&x96_r, 96_000, 48_000);
    let dt_96_48 = t0.elapsed();
    assert_eq!(y48b_l.len(), 8_640_000);
    assert_eq!(y48b_r.len(), 8_640_000);

    let ref_96_48 = referenz_kaiser_sinc(&x96_l, 48_000.0 / 96_000.0, &test_idx);
    let err_96_48 = test_idx
        .iter()
        .zip(&ref_96_48)
        .map(|(&idx, &r)| (y48b_l[idx] - r).abs())
        .fold(0.0f32, f32::max);
    println!(
        "  2b) 96 -> 48 kHz   (3 min stereo, 17.28M x 2): {:8.2} ms  ({:.1} M samples/s)  max_err={:.2e}",
        dt_96_48.as_secs_f64() * 1e3,
        (2 * y48b_l.len()) as f64 / dt_96_48.as_secs_f64() / 1e6,
        err_96_48
    );
    assert!(err_96_48 < 1e-5, "96->48 max_err={err_96_48}");

    // 2c: Beliebiges Verhältnis (umrechnen_um, z. B. Varispeed r = 1 / 1.137, 1 min stereo)
    let n_arb = 48_000 * 60;
    let r_arb = 1.0 / 1.137;
    let x_arb = &y48_l[..n_arb];
    let t0 = Instant::now();
    let y_arb_l = sample_umrechnen_um(x_arb, r_arb);
    let y_arb_r = sample_umrechnen_um(&y48_r[..n_arb], r_arb);
    let dt_arb = t0.elapsed();
    let arb_idx: Vec<usize> = (0..1000).map(|k| 500 + k * 2111).filter(|&i| i + 500 < y_arb_l.len()).collect();
    let ref_arb = referenz_kaiser_sinc(x_arb, r_arb, &arb_idx);
    let err_arb = arb_idx
        .iter()
        .zip(&ref_arb)
        .map(|(&idx, &r)| (y_arb_l[idx] - r).abs())
        .fold(0.0f32, f32::max);
    println!(
        "  2c) Arbitrary r=1/1.137 (1 min stereo):        {:8.2} ms  ({:.1} M samples/s)  max_err={:.2e}",
        dt_arb.as_secs_f64() * 1e3,
        (y_arb_l.len() + y_arb_r.len()) as f64 / dt_arb.as_secs_f64() / 1e6,
        err_arb
    );
    assert!(err_arb < 1e-5, "arbitrary max_err={err_arb}");
}

fn bench3_bandlauf_rt() {
    println!("=== Bench 3: RT Tape Varispeed Bandlauf::ausgeben (10,000 blocks x 256 frames, zero-alloc) ===");
    const BLOECKE: usize = 10_000;
    const BLOCK: usize = 256;
    // Vorab erzeugter zyklischer Quellpuffer (keine sin()-Kosten in der Messschleife)
    let sr = 48_000.0;
    let quelle_len = 65_536usize;
    let mut quelle_l = vec![0.0f32; quelle_len];
    let mut quelle_r = vec![0.0f32; quelle_len];
    for i in 0..quelle_len {
        let t = i as f64 / sr;
        quelle_l[i] = (0.4 * (TAU * 440.0 * t).sin() + 0.15 * (TAU * 1320.0 * t).cos()) as f32;
        quelle_r[i] = (0.4 * (TAU * 550.0 * t).sin() - 0.15 * (TAU * 1650.0 * t).cos()) as f32;
    }

    for faktor in [2.0f64, 1.25f64] {
        let mut band = BenchBandlauf::neu();
        band.faktor_setzen(faktor);
        let mut out_l = vec![0.0f32; BLOCK];
        let mut out_r = vec![0.0f32; BLOCK];
        let mut qpos = 0usize;
        let mut total_ausgeben_ns = 0u128;
        let mut checksum = 0.0f64;

        let vorher = violation_count();
        for _ in 0..BLOECKE {
            assert_no_alloc(|| {
                let m = band.bedarf(BLOCK);
                band.fuellen(m, |l, r| {
                    let mut done = 0;
                    while done < m {
                        let chunk = (m - done).min(quelle_len - qpos);
                        l[done..done + chunk].copy_from_slice(&quelle_l[qpos..qpos + chunk]);
                        r[done..done + chunk].copy_from_slice(&quelle_r[qpos..qpos + chunk]);
                        done += chunk;
                        qpos = (qpos + chunk) & (quelle_len - 1);
                    }
                });
                let t0 = Instant::now();
                band.ausgeben(&mut out_l, &mut out_r);
                total_ausgeben_ns += t0.elapsed().as_nanos();
            });
            checksum += out_l[128] as f64 + out_r[128] as f64;
        }
        let allocs = violation_count() - vorher;
        assert_eq!(allocs, 0, "Heap-Allokation in Bandlauf::ausgeben bei faktor={faktor}");
        let total_ms = total_ausgeben_ns as f64 / 1e6;
        let us_per_block = total_ausgeben_ns as f64 / BLOECKE as f64 / 1e3;
        println!(
            "  3) faktor={faktor:<4}: {:8.2} ms total  ({:6.2} us/block of 256, {:.2}% of 5.33ms RT budget)  allocs={allocs}  chk={checksum:.4}",
            total_ms,
            us_per_block,
            us_per_block / 5333.333 * 100.0
        );
    }
}

fn bench4_encoder(root: &Path) {
    println!("=== Bench 4: FLAC & WAV 24-bit Stereo Export Encoding (48 kHz) ===");
    let enc_dir = root.join("bench4_enc");
    std::fs::create_dir_all(&enc_dir).unwrap();
    let sr = 48_000u32;

    // 300s Stereo-Signal (komplexes, realistisches Audio mit mehreren Obertönen + Hüllkurve)
    let n300 = 300 * sr as usize;
    let mut l300 = Vec::with_capacity(n300);
    let mut r300 = Vec::with_capacity(n300);
    let mut rng = 0x1234_5678u32;
    for i in 0..n300 {
        let t = i as f64 / sr as f64;
        rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = ((rng >> 9) as f32 / (1u32 << 23) as f32 - 1.0) * 0.002;
        let env = 0.5 + 0.4 * (TAU * 0.5 * t).sin();
        let sl = (env * (0.35 * (TAU * 220.0 * t).sin() + 0.18 * (TAU * 441.3 * t).cos() + 0.08 * (TAU * 1760.0 * t).sin())) as f32 + noise;
        let sr_v = (env * (0.32 * (TAU * 330.0 * t).sin() + 0.15 * (TAU * 661.7 * t).cos() + 0.07 * (TAU * 2217.0 * t).sin())) as f32 - noise;
        l300.push(sl);
        r300.push(sr_v);
    }

    for sek in [60usize, 300usize] {
        let n = sek * sr as usize;
        let l = &l300[..n];
        let r = &r300[..n];

        // WAV 24-bit
        let wav_pfad = enc_dir.join(format!("out_{sek}s.wav"));
        let t0 = Instant::now();
        datei_schreiben(&wav_pfad, sr, ExportFormat::Wav { bits: 24 }, l, r).expect("wav");
        let dt_wav = t0.elapsed();
        let wav_bytes = std::fs::read(&wav_pfad).unwrap();
        let wav_hash = fnv1a_bytes(&wav_bytes);
        if sek == 60 {
            let (ch, rate) = sample_lesen(&wav_pfad).expect("wav decode");
            assert_eq!(rate, sr);
            assert_eq!(ch.len(), 2);
            assert_eq!(ch[0].len(), n);
            let max_err = ch[0].iter().zip(l).step_by(997).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
            assert!(max_err < 2e-6, "WAV 24-bit err={max_err}");
        }
        println!(
            "  4) WAV  24-bit {:3}s: {:8.2} ms  ({:6.1} MB/s)  size={:9} B  hash={:#018x}",
            sek,
            dt_wav.as_secs_f64() * 1e3,
            wav_bytes.len() as f64 / dt_wav.as_secs_f64() / 1e6,
            wav_bytes.len(),
            wav_hash
        );

        // FLAC 24-bit
        let flac_pfad = enc_dir.join(format!("out_{sek}s.flac"));
        let t0 = Instant::now();
        datei_schreiben(&flac_pfad, sr, ExportFormat::Flac { bits: 24 }, l, r).expect("flac");
        let dt_flac = t0.elapsed();
        let flac_bytes = std::fs::read(&flac_pfad).unwrap();
        let flac_hash = fnv1a_bytes(&flac_bytes);
        if sek == 60 {
            let (ch, rate) = sample_lesen(&flac_pfad).expect("flac decode");
            assert_eq!(rate, sr);
            assert_eq!(ch.len(), 2);
            assert_eq!(ch[0].len(), n);
            let max_err = ch[0].iter().zip(l).step_by(997).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
            assert!(max_err < 2e-6, "FLAC 24-bit err={max_err}");
            if let Ok(st) = std::process::Command::new("flac").args(["-t", "--totally-silent"]).arg(&flac_pfad).status() {
                assert!(st.success(), "flac -t failed");
            }
        }
        println!(
            "  4) FLAC 24-bit {:3}s: {:8.2} ms  ({:6.1} MB/s raw)  size={:9} B  hash={:#018x}",
            sek,
            dt_flac.as_secs_f64() * 1e3,
            (n * 6) as f64 / dt_flac.as_secs_f64() / 1e6,
            flac_bytes.len(),
            flac_hash
        );
        let _ = std::fs::remove_file(&wav_pfad);
        let _ = std::fs::remove_file(&flac_pfad);
    }
    let _ = fnv1a_f32(&[]);
}

fn main() {
    let filter = std::env::args().nth(1);
    let run = |name: &str| filter.as_deref().is_none_or(|f| f == "all" || f == name);
    let root = std::env::temp_dir().join(format!("osynth-export-resample-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();

    if run("bench1") {
        bench1_stem_export(&root);
    }
    if run("bench2") {
        bench2_resampler();
    }
    if run("bench3") {
        bench3_bandlauf_rt();
    }
    if run("bench4") {
        bench4_encoder(&root);
    }

    let _ = std::fs::remove_dir_all(&root);
}
