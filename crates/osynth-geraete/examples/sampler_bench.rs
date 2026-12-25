//! Reproduzierbarer DSP- und Offline-Benchmark für den OSYNTH Sampler (Release-Profil).
//!
//! Aufruf:
//! `cargo run --release -p osynth-geraete --example sampler_bench`
//!
//! Offline und stumm. Prüft `assert_no_alloc` in allen Echtzeit-Fällen und misst:
//! - Bench 1 (Realistisch): 32 Stimmen Stereo + Lp24Warm + Env/LFO-Mod + gekrümmte ADSR (k=0.3), Block 256
//! - Bench 2 (Schlechtfall): 64 und 128 Stimmen (Stereo & Mono) + Lp24Warm + Drive + Filter-Env + LFO + gekrümmte ADSR, Block 256 & 64
//! - Bench 3 (Offline YIN): Grundtonerkennung (`tonhoehe_erkennen`) bei 48 kHz und 96 kHz
//! - Bench 4 (Offline Mipmap): `SamplerAudio::neu` auf 30 s @ 96 kHz (Stereo & Mono)
use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use osynth_geraete::bausteine::denormal::Schutz;
use osynth_geraete::sampler::{SamplerAudio, SamplerDaten, tonhoehe_erkennen};
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::EigenGeraet;
use osynth_modell::sampler::{LoopModus, ModZiel, PolyphonieWahl, SamplerEinstellung, SamplerFilterTyp};
use std::f64::consts::TAU;
use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

const SR: f64 = 48_000.0;
const NS_PRO_SAMPLE_48K: f64 = 1e9 / SR;

fn erstelle_sample(frames: usize, sr: u32, mono: bool) -> Arc<SamplerAudio> {
    let mut sl = vec![0.0f32; frames];
    let sr_f = sr as f64;
    for (i, v) in sl.iter_mut().enumerate() {
        let t = i as f64 / sr_f;
        *v = ((TAU * 220.0 * t).sin() * 0.45 + (TAU * 660.0 * t).sin() * 0.15) as f32;
    }
    if mono {
        Arc::new(SamplerAudio::neu(&sl, &sl, sr))
    } else {
        let mut sr_ch = vec![0.0f32; frames];
        for (i, v) in sr_ch.iter_mut().enumerate() {
            let t = i as f64 / sr_f;
            *v = ((TAU * 221.0 * t).sin() * 0.45 + (TAU * 663.0 * t).sin() * 0.15) as f32;
        }
        Arc::new(SamplerAudio::neu(&sl, &sr_ch, sr))
    }
}

fn sampler_konfig(poly: PolyphonieWahl, drive: f64, mit_mod: bool, filter_typ: SamplerFilterTyp) -> SamplerEinstellung {
    let mut e = SamplerEinstellung::default();
    e.amp_polyphonie = poly;
    e.loop_modus = LoopModus::Vorwaerts;
    e.loop_start = 0.10;
    e.loop_ende = 0.90;
    e.loop_xfade = 0.02;
    e.filter_an = true;
    e.filter_typ = filter_typ;
    e.filter_cutoff_hz = 1800.0;
    e.filter_reso = 0.40;
    e.filter_drive = drive;
    // Lange gekrümmte Decay-Phasen, damit kurve(t, ±0.3) während des gesamten Benchmarks aktiv läuft
    e.amp_env.attack_ms = 5.0;
    e.amp_env.decay_ms = 12_000.0;
    e.amp_env.sustain = 0.5;
    e.amp_env.release_ms = 2000.0;
    e.amp_env.attack_kurve = 0.3;
    e.amp_env.decay_kurve = -0.3;
    e.amp_env.release_kurve = 0.3;

    if mit_mod {
        e.filter_env_tiefe = 0.45;
        e.filter_env.attack_ms = 5.0;
        e.filter_env.decay_ms = 12_000.0;
        e.filter_env.sustain = 0.25;
        e.filter_env.attack_kurve = 0.3;
        e.filter_env.decay_kurve = -0.3;
        e.filter_env.release_kurve = 0.3;

        e.lfo[0].an = true;
        e.lfo[0].rate_hz = 3.5;
        e.lfo[0].ziel = ModZiel::FilterCutoff;
        e.lfo[0].tiefe = 0.25;
    } else {
        e.filter_env_tiefe = 0.0;
    }
    e
}

fn baue_instanzen(
    instanzen: usize,
    stimmen_je_instanz: usize,
    poly: PolyphonieWahl,
    audio: Arc<SamplerAudio>,
    block: usize,
    drive: f64,
    mit_mod: bool,
    filter_typ: SamplerFilterTyp,
) -> Vec<Instanz> {
    let mut liste = Vec::with_capacity(instanzen);
    for inst_i in 0..instanzen {
        let e = sampler_konfig(poly, drive, mit_mod, filter_typ);
        let g = Geteilt::neu(&EigenGeraet::Sampler(Box::new(e)));
        if let Some(br) = &g.sampler_bruecke {
            br.setzen(Some(SamplerDaten { audio: audio.clone(), slices: Box::new([]), gedehnt: false }));
        }
        let mut inst = Instanz::neu(g, SR, block);
        let mut z0 = vec![0.0f32; block];
        let mut z1 = vec![0.0f32; block];
        inst.prozess(&mut z0, &mut z1, None);
        for v in 0..stimmen_je_instanz {
            let note = 36u8.saturating_add(((v + inst_i * 7) % 48) as u8);
            inst.midi([0x90, note, 110]);
        }
        liste.push(inst);
    }
    liste
}

fn messe_rt(
    name: &str,
    instanzen: usize,
    stimmen_je_instanz: usize,
    poly: PolyphonieWahl,
    audio: Arc<SamplerAudio>,
    block: usize,
    drive: f64,
    mit_mod: bool,
    filter_typ: SamplerFilterTyp,
) {
    let _schutz = Schutz::an();
    let warm_samples = 4096usize;
    let mess_samples = 24_576usize; // 0,512 s Audio je Lauf
    let warm_bloecke = (warm_samples / block).max(4);
    let mess_bloecke = (mess_samples / block).max(16);

    let mut l = vec![0.0f32; block];
    let mut r = vec![0.0f32; block];
    let mut best_ns = f64::INFINITY;
    let mut checksum = 0.0f64;

    for runde in 0..3 {
        let mut insts = baue_instanzen(instanzen, stimmen_je_instanz, poly, audio.clone(), block, drive, mit_mod, filter_typ);
        let mut acc = 0.0f64;
        let dt_ns = assert_no_alloc(|| {
            for b in 0..warm_bloecke {
                let schlag = (b * block) as f64 / SR * 128.0 / 60.0;
                for inst in &mut insts {
                    inst.transport(128.0, true, schlag);
                    inst.prozess(&mut l, &mut r, None);
                }
            }
            let t0 = Instant::now();
            for b in 0..mess_bloecke {
                let schlag = ((warm_bloecke + b) * block) as f64 / SR * 128.0 / 60.0;
                for inst in &mut insts {
                    inst.transport(128.0, true, schlag);
                    inst.prozess(&mut l, &mut r, None);
                    acc += l[0] as f64 + r[block - 1] as f64;
                }
            }
            t0.elapsed().as_nanos() as f64 / (mess_bloecke * block) as f64
        });
        if runde == 0 {
            checksum = acc;
        }
        if dt_ns < best_ns {
            best_ns = dt_ns;
        }
    }
    black_box(checksum);
    let rt_pct = best_ns / NS_PRO_SAMPLE_48K * 100.0;
    println!(
        "{:<54} {:8.1} ns/smp ({:6.2} % RT) | sum={:+.4}",
        name, best_ns, rt_pct, checksum
    );
}

fn messe_yin(sr: u32) {
    let freqs: &[(f64, &str)] = &[
        (82.4069, "E2 82.4Hz"),
        (220.0, "A3 220Hz"),
        (261.6256 * 2.0f64.powf(15.0 / 1200.0), "C4+15c"),
        (440.0, "A4 440Hz"),
    ];
    let n = sr as usize; // 1 s Sample
    let signale: Vec<Vec<f32>> = freqs
        .iter()
        .map(|&(f, _)| {
            (0..n)
                .map(|i| {
                    let t = i as f64 / sr as f64;
                    ((TAU * f * t).sin() * 0.55 + (TAU * 2.0 * f * t).sin() * 0.20 + (TAU * 3.0 * f * t).sin() * 0.10) as f32
                })
                .collect()
        })
        .collect();

    // Aufwärmen + Ergebnisse prüfen
    let mut ergebnisse = Vec::with_capacity(freqs.len());
    for sig in &signale {
        ergebnisse.push(tonhoehe_erkennen(sig, sig, sr, 0.0, 1.0));
    }

    let wiederholungen = if sr >= 96_000 { 5 } else { 10 };
    let mut best_ms = f64::INFINITY;
    for _ in 0..3 {
        let t0 = Instant::now();
        for _ in 0..wiederholungen {
            for sig in &signale {
                black_box(tonhoehe_erkennen(sig, sig, sr, 0.0, 1.0));
            }
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / (wiederholungen * signale.len()) as f64;
        if ms < best_ms {
            best_ms = ms;
        }
    }

    print!("YIN tonhoehe_erkennen @ {:5} Hz: {:7.3} ms/call |", sr, best_ms);
    for ((_, lbl), res) in freqs.iter().zip(ergebnisse.iter()) {
        match res {
            Some((m, c)) => print!(" {}->({},{:+.2}c)", lbl, m, c),
            None => print!(" {}->None", lbl),
        }
    }
    println!();
}

fn messe_mipmap(sekunden: usize, sr: u32, mono: bool) {
    let frames = sekunden * sr as usize;
    let mut l = vec![0.0f32; frames];
    let sr_f = sr as f64;
    for (i, v) in l.iter_mut().enumerate() {
        let t = i as f64 / sr_f;
        *v = ((TAU * 440.0 * t).sin() * 0.4 + (TAU * 12_000.0 * t).sin() * 0.25) as f32;
    }
    let r = if mono {
        l.clone()
    } else {
        let mut rv = vec![0.0f32; frames];
        for (i, v) in rv.iter_mut().enumerate() {
            let t = i as f64 / sr_f;
            *v = ((TAU * 441.0 * t).sin() * 0.4 + (TAU * 13_000.0 * t).sin() * 0.25) as f32;
        }
        rv
    };

    let mut best_ms = f64::INFINITY;
    let mut stichprobe = (0.0f64, 0.0f64);
    for runde in 0..3 {
        let t0 = Instant::now();
        let audio = SamplerAudio::neu(&l, &r, sr);
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        if runde == 0 {
            let (a1, b1) = audio.lesen(10_000.3, 1.0);
            let (a2, b2) = audio.lesen(10_000.3, 2.0);
            let (a4, b4) = audio.lesen(10_000.3, 4.0);
            stichprobe = (a1 + a2 + a4, b1 + b2 + b4);
        }
        black_box(&audio);
        if ms < best_ms {
            best_ms = ms;
        }
    }
    let art = if mono { "Mono  " } else { "Stereo" };
    println!(
        "Mipmap SamplerAudio::neu ({} s @ {} Hz, {}): {:8.2} ms | probe=({:+.5}, {:+.5})",
        sekunden, sr, art, best_ms, stichprobe.0, stichprobe.1
    );
}

fn main() {
    println!("=== OSYNTH Sampler Benchmark (Release, 48 kHz RT, assert_no_alloc aktiv) ===");
    let stereo_48k = erstelle_sample(48_000, 48_000, false);
    let mono_48k = erstelle_sample(48_000, 48_000, true);

    println!("\n--- Bench 1: Realistisch (32 Stimmen, Block 256) ---");
    messe_rt(
        "B1a · 32v Stereo Lp24Warm + Env/LFO + k=0.3 (blk 256)",
        1,
        32,
        PolyphonieWahl::Stimmen32,
        stereo_48k.clone(),
        256,
        0.25,
        true,
        SamplerFilterTyp::Lp24Warm,
    );
    messe_rt(
        "B1b · 32v Stereo Lp24Warm statisch + k=0.3  (blk 256)",
        1,
        32,
        PolyphonieWahl::Stimmen32,
        stereo_48k.clone(),
        256,
        0.25,
        false,
        SamplerFilterTyp::Lp24Warm,
    );
    messe_rt(
        "B1c · 32v Mono   Lp24Warm + Env/LFO + k=0.3 (blk 256)",
        1,
        32,
        PolyphonieWahl::Stimmen32,
        mono_48k.clone(),
        256,
        0.25,
        true,
        SamplerFilterTyp::Lp24Warm,
    );
    messe_rt(
        "B1d · 32v Stereo Lp12Klar + Env/LFO + k=0.3 (blk 256)",
        1,
        32,
        PolyphonieWahl::Stimmen32,
        stereo_48k.clone(),
        256,
        0.0,
        true,
        SamplerFilterTyp::Lp12Klar,
    );

    println!("\n--- Bench 2: Schlechtfall (64 & 128 Stimmen, Lp24Warm + Drive + Env/LFO + k=0.3) ---");
    for &(blk, lbl) in &[(256usize, "blk 256"), (64usize, "blk  64")] {
        messe_rt(
            &format!("B2  ·  64v Stereo ({lbl})"),
            1,
            64,
            PolyphonieWahl::Stimmen64,
            stereo_48k.clone(),
            blk,
            0.35,
            true,
            SamplerFilterTyp::Lp24Warm,
        );
        messe_rt(
            &format!("B2  ·  64v Mono   ({lbl})"),
            1,
            64,
            PolyphonieWahl::Stimmen64,
            mono_48k.clone(),
            blk,
            0.35,
            true,
            SamplerFilterTyp::Lp24Warm,
        );
        messe_rt(
            &format!("B2  · 128v Stereo (2x64v, {lbl})"),
            2,
            64,
            PolyphonieWahl::Stimmen64,
            stereo_48k.clone(),
            blk,
            0.35,
            true,
            SamplerFilterTyp::Lp24Warm,
        );
        messe_rt(
            &format!("B2  · 128v Mono   (2x64v, {lbl})"),
            2,
            64,
            PolyphonieWahl::Stimmen64,
            mono_48k.clone(),
            blk,
            0.35,
            true,
            SamplerFilterTyp::Lp24Warm,
        );
    }

    println!("\n--- Bench 3: Offline YIN Grundtonerkennung (48 kHz & 96 kHz) ---");
    messe_yin(48_000);
    messe_yin(96_000);

    println!("\n--- Bench 4: Offline Mipmap-Aufbau (30 s @ 96 kHz, Stereo & Mono) ---");
    messe_mipmap(30, 96_000, false);
    messe_mipmap(30, 96_000, true);
}
