//! Reproducible `--release` benchmark for `osynth-messplatz` analysis bottlenecks:
//! - Bench 1: True-Peak (`spitzen::genau` & `Plan::Spitzen` via `analyse::auswerten`) on
//!   (a) 10s 48 kHz brickwall-limited stereo & dual-mono signals (`480,000` samples), and
//!   (b) 30s 96 kHz brickwall-limited stereo signal (`2,880,000` samples, Bad Condition).
//! - Bench 2: MR-STFT (`mrstft::berechnen_stereo_mit_versatz`) on 10s 48 kHz stereo (`480,000` samples).
//! - Bench 3: Vorecho (`Plan::Vorecho` via `analyse::auswerten`) 10 consecutive calls at `N = 262,144`.
//! - Bench 4: Kennlinie (`10× kennlinie::anpassen`), Aliasprofil (multi-tone FFT suite), and Farina sweep deconvolution.
//!
//! Run offline & silent:
//! `cargo run --release -p osynth-messplatz --example analyse_bench`
use osynth_messplatz::analyse::{self, anpassen, farina, modell, mrstft, spitzen};
use osynth_messplatz::aufnahme::{Aufnahme, Fall, KandidatInfo, Plan, Quelle, SCHEMA, Stereo};
use osynth_messplatz::ergebnis::Ergebnis;
use osynth_messplatz::pruefreihe::faelle;
use osynth_messplatz::signal;
use std::f64::consts::PI;
use std::hint::black_box;
use std::time::Instant;

fn brickwall_limit(src: &[f32], fs: u32, drive: f64, ceiling_dbtp: f64) -> Vec<f32> {
    // True-Peak zero-overshoot smooth lookahead brickwall limiter (2 passes so both 48 kHz and
    // 96 kHz mastered signals hug `ceiling_dbtp` tightly and saturate `KANDIDATEN_MAX = 1024`).
    use std::collections::VecDeque;
    let ceil = 10f64.powf(ceiling_dbtp / 20.0);
    let n = src.len();
    let look = ((fs as usize) / 750).max(32);
    let smooth = look / 2;
    let mut sig: Vec<f32> = src.iter().map(|&v| (v as f64 * drive) as f32).collect();

    for _pass in 0..2 {
        let y4 = spitzen::bs1770_ueberabtasten(&sig);
        let mut tp = vec![ceil; n];
        for i in 0..n {
            let base = 4 * (i + 6);
            let mut p = (sig[i] as f64).abs().max(ceil);
            for k in 0..4 {
                if base + k < y4.len() {
                    p = p.max(y4[base + k].abs());
                }
            }
            tp[i] = p;
        }

        let mut deque: VecDeque<(usize, f64)> = VecDeque::with_capacity(2 * look + 2);
        let mut win_max = vec![ceil; n];
        let push = |dq: &mut VecDeque<(usize, f64)>, idx: usize, val: f64| {
            while dq.back().is_some_and(|&(_, v)| v <= val) {
                dq.pop_back();
            }
            dq.push_back((idx, val));
        };
        for (j, &v) in tp.iter().enumerate().take(look.min(n)) {
            push(&mut deque, j, v);
        }
        for i in 0..n {
            if i + look < n {
                push(&mut deque, i + look, tp[i + look]);
            }
            while deque.front().is_some_and(|&(idx, _)| idx + look < i) {
                deque.pop_front();
            }
            win_max[i] = deque.front().map(|&(_, v)| v).unwrap_or(ceil);
        }

        let mut prefix = Vec::with_capacity(n + 1);
        prefix.push(0.0f64);
        let mut acc = 0.0f64;
        for &v in &win_max {
            acc += v;
            prefix.push(acc);
        }
        for (i, s) in sig.iter_mut().enumerate().take(n) {
            let lo = i.saturating_sub(smooth);
            let hi = (i + smooth + 1).min(n);
            let env = (prefix[hi] - prefix[lo]) / (hi - lo) as f64;
            *s = (*s as f64 * (ceil / env)) as f32;
        }
    }
    sig
}

fn make_spitzen_aufnahme(name: &str, fs: u32, stimulus: Stereo, antwort: Stereo, deckel_dbtp: f64) -> Aufnahme {
    let laenge = stimulus.len();
    Aufnahme {
        fall: Fall {
            schema: SCHEMA,
            name: name.to_string(),
            abtastrate: fs,
            blockgroesse: 512,
            latenz_gemeldet: 0,
            kandidat: KandidatInfo { name: "BenchLimiter".into(), spec: "bench".into(), ..Default::default() },
            plan: Plan::Spitzen {
                quelle: Quelle::Datei { name: "bench.wav".into(), laenge, sha256: "0".repeat(64) },
                deckel_dbtp: Some(deckel_dbtp),
            },
            soll: None,
            kanaele: None,
            ausgang: None,
            neutral: false,
            teile: Vec::new(),
        },
        stimulus,
        antwort,
    }
}

fn bench_spitzen_case(label: &str, fs: u32, stimulus: Stereo, antwort: Stereo, deckel_dbtp: f64) {
    let auf = make_spitzen_aufnahme(label, fs, stimulus, antwort, deckel_dbtp);

    let t0 = Instant::now();
    let erg = analyse::auswerten(black_box(&auf)).unwrap();
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let Ergebnis::Spitzen(s) = erg else { panic!("expected Spitzen") };
    let u = s.ueber.as_ref().unwrap();
    println!("[{label}] elapsed = {elapsed_ms:.2} ms");
    println!(
        "  ein_gesamt: sample={:.15} tp={:.15} genau={:.15}",
        s.ein_gesamt.sample_dbfs, s.ein_gesamt.true_peak_dbtp, s.ein_gesamt.genau_dbtp
    );
    println!(
        "  aus_gesamt: sample={:.15} tp={:.15} genau={:.15}",
        s.aus_gesamt.sample_dbfs, s.aus_gesamt.true_peak_dbtp, s.aus_gesamt.genau_dbtp
    );
    for (idx, k) in s.aus.iter().enumerate() {
        println!(
            "  aus[{idx}]: genau_dbtp={:.15} genau_lage_s={:.15} tp_dbtp={:.15} tp_lage_s={:.15} kandidaten={} begrenzt={}",
            k.genau_dbtp, k.genau_lage_s, k.true_peak_dbtp, k.true_peak_lage_s, k.kandidaten, k.begrenzt
        );
    }
    println!(
        "  ueber: ueberschreitung_db={:.15} ueberschreitung_genau_db={:.15} anzahl={} dauer_s={:.15}",
        u.ueberschreitung_db, u.ueberschreitung_genau_db, u.anzahl, u.dauer_s
    );
}

fn bench_1_spitzen() {
    println!("=== BENCH 1: True-Peak (spitzen::genau & spitzen::auswerten) ===");
    // Warm up static kernel tables once before timing
    let _ = black_box(spitzen::genau(&[0.0f32; 64]));
    let deckel = -1.0;

    // 1a: 10s @ 48 kHz = 480,000 samples (true stereo + dual-mono)
    let fs_48 = 48_000u32;
    let n_48 = 10 * fs_48 as usize;
    let stim_48 = signal::quelle_erzeugen(&Quelle::Programm { laenge: n_48, pegel_db: 0.0, saat: 42 }, fs_48);
    let ant_48 = Stereo { l: brickwall_limit(&stim_48.l, fs_48, 12.0, deckel), r: brickwall_limit(&stim_48.r, fs_48, 12.0, deckel) };

    // Single-channel spitzen::genau on 10s 48 kHz brickwall-limited signal
    let t0 = Instant::now();
    let (val, pos, kand, begr) = spitzen::genau(black_box(&ant_48.l));
    let ms_genau_48 = t0.elapsed().as_secs_f64() * 1000.0;
    println!(
        "[spitzen::genau 10s@48kHz brickwall 1ch] elapsed = {ms_genau_48:.2} ms | val={val:.15} pos={pos:.15} kand={kand} begr={begr}"
    );

    // Full Plan::Spitzen stereo (L != R)
    bench_spitzen_case("spitzen 10s@48kHz stereo", fs_48, stim_48.clone(), ant_48.clone(), deckel);

    // Full Plan::Spitzen dual-mono (L == R)
    let stim_dm = Stereo::doppelt(stim_48.l.clone());
    let ant_dm = Stereo::doppelt(ant_48.l.clone());
    bench_spitzen_case("spitzen 10s@48kHz dual-mono", fs_48, stim_dm, ant_dm, deckel);

    // 1b (Bad Condition): 30s @ 96 kHz = 2,880,000 samples stereo brickwall-limited
    let fs_96 = 96_000u32;
    let n_96 = 30 * fs_96 as usize;
    let stim_96 = signal::quelle_erzeugen(&Quelle::Programm { laenge: n_96, pegel_db: 0.0, saat: 7 }, fs_96);
    let ant_96 = Stereo { l: brickwall_limit(&stim_96.l, fs_96, 12.0, deckel), r: brickwall_limit(&stim_96.r, fs_96, 12.0, deckel) };

    let t0 = Instant::now();
    let (val96, pos96, kand96, begr96) = spitzen::genau(black_box(&ant_96.l));
    let ms_genau_96 = t0.elapsed().as_secs_f64() * 1000.0;
    println!(
        "[spitzen::genau 30s@96kHz brickwall 1ch] elapsed = {ms_genau_96:.2} ms | val={val96:.15} pos={pos96:.15} kand={kand96} begr={begr96}"
    );

    bench_spitzen_case("spitzen 30s@96kHz stereo", fs_96, stim_96, ant_96, deckel);
}

fn bench_2_mrstft() {
    println!("\n=== BENCH 2: MR-STFT (10s @ 48 kHz stereo) ===");
    let fs = 48_000u32;
    let n = 10 * fs as usize;
    let ref_sig = signal::rosa_rauschen_stereo(fs, n, -12.0, 17);
    let dist = |x: &[f32], k2: f64, k3: f64| -> Vec<f32> {
        x.iter().map(|&v| {
            let s = v as f64;
            (0.95 * s + k2 * s * s + k3 * s * s * s) as f32
        }).collect()
    };
    let test_sig = Stereo { l: dist(&ref_sig.l, 0.03, -0.05), r: dist(&ref_sig.r, -0.02, 0.04) };

    let t0 = Instant::now();
    let erg = mrstft::berechnen_stereo_mit_versatz(black_box(&ref_sig), black_box(&test_sig), 0).unwrap();
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!("[mrstft 10s@48kHz stereo] elapsed = {ms:.2} ms");
    println!(
        "  sc_mittel={:.15} mag_l1_mittel={:.15} verlust_gesamt={:.15}",
        erg.sc_mittel, erg.mag_l1_mittel, erg.verlust_gesamt
    );
    for a in &erg.aufloesungen {
        println!(
            "  fft={:4} rahmen={:5} sc={:.15} l1={:.15}",
            a.fft_groesse, a.rahmen, a.spectral_convergence, a.log_mag_l1
        );
    }
}

fn bench_3_vorecho() {
    println!("\n=== BENCH 3: Vorecho (10 consecutive calls at N = 262,144) ===");
    let fs = 48_000u32;
    let vorlauf = 64usize;
    let laenge = 131_000usize; // 2 * 131,000 = 262,000 -> next_power_of_two() = 262,144
    let hoehe = 0.25f64;

    // Build 10 slightly different linear-phase windowed-sinc FIR impulse responses (preset sweep)
    let aufnahmen: Vec<Aufnahme> = (0..10)
        .map(|idx| {
            let fc = 400.0 + idx as f64 * 350.0;
            let half = 512usize;
            let mut resp = vec![0.0f32; vorlauf + laenge];
            let mut sum = 0.0f64;
            let mut ir = vec![0.0f64; 2 * half + 1];
            let norm_fc = fc / fs as f64;
            for (i, slot) in ir.iter_mut().enumerate() {
                let t = i as f64 - half as f64;
                let sinc = if t == 0.0 { 2.0 * norm_fc } else { (2.0 * PI * norm_fc * t).sin() / (PI * t) };
                let win = 0.5 * (1.0 + (PI * t / (half + 1) as f64).cos());
                *slot = sinc * win;
                sum += *slot;
            }
            for (i, v) in ir.iter().enumerate() {
                resp[vorlauf + i] = (hoehe * v / sum) as f32;
            }
            let mut stim = vec![0.0f32; vorlauf + laenge];
            stim[vorlauf] = hoehe as f32;
            Aufnahme {
                fall: Fall {
                    schema: SCHEMA,
                    name: format!("vorecho-{idx}"),
                    abtastrate: fs,
                    blockgroesse: 512,
                    latenz_gemeldet: 0,
                    kandidat: KandidatInfo { name: "BenchFir".into(), spec: "bench".into(), ..Default::default() },
                    plan: Plan::Vorecho { vorlauf, hoehe, laenge },
                    soll: None,
                    kanaele: None,
                    ausgang: None,
                    neutral: false,
                    teile: Vec::new(),
                },
                stimulus: Stereo::doppelt(stim),
                antwort: Stereo::doppelt(resp),
            }
        })
        .collect();

    let t0 = Instant::now();
    let mut ergebnisse = Vec::with_capacity(aufnahmen.len());
    for auf in &aufnahmen {
        let Ergebnis::Vorecho(v) = analyse::auswerten(black_box(auf)).unwrap() else { panic!() };
        ergebnisse.push(v);
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!("[vorecho 10x N=262144] elapsed = {ms:.2} ms ({:.2} ms/call)", ms / 10.0);
    let v0 = &ergebnisse[0];
    let v9 = &ergebnisse[9];
    println!(
        "  call[0]: spitze={} breit_vor={:.15} breit_nach={:.15} baender={}",
        v0.spitze, v0.breit.vor_energie_db, v0.breit.nach_energie_db, v0.baender.len()
    );
    if let Some(b) = v0.baender.first() {
        println!(
            "  call[0].band[0]: fc={} versatz={} vor_db={:.15} nach_db={:.15} eigen={:.15}",
            b.mitte_hz, b.spitze_versatz, b.schwingen.vor_energie_db, b.schwingen.nach_energie_db, b.eigen_s[0]
        );
    }
    println!(
        "  call[9]: spitze={} breit_vor={:.15} breit_nach={:.15} baender={}",
        v9.spitze, v9.breit.vor_energie_db, v9.breit.nach_energie_db, v9.baender.len()
    );
    if let Some(b) = v9.baender.last() {
        println!(
            "  call[9].band[last]: fc={} versatz={} vor_db={:.15} nach_db={:.15} eigen={:.15}",
            b.mitte_hz, b.spitze_versatz, b.schwingen.vor_energie_db, b.schwingen.nach_energie_db, b.eigen_s[0]
        );
    }
}

fn bench_4_kennlinie_und_fft() {
    println!("\n=== BENCH 4: Kennlinie (10x) & Aliasprofil / Farina FFT Suite ===");
    // 4a: 10x kennlinie::anpassen
    let x: Vec<f64> = (0..=120).map(|i| -60.0 + 0.5 * i as f64).collect();
    let curves: Vec<Vec<f64>> = (0..10)
        .map(|k| {
            let t = -28.0 + k as f64 * 1.7;
            let s = 1.0 / (2.0 + k as f64 * 0.9);
            let w = if k % 3 == 0 { 0.0 } else { 2.0 + k as f64 * 1.3 };
            let m = -1.5 + k as f64 * 0.4;
            x.iter().enumerate().map(|(i, &xv)| modell(xv, t, s, w, m) + 0.004 * (i as f64 * 0.73 + k as f64).sin()).collect()
        })
        .collect();

    let t0 = Instant::now();
    let mut fits = Vec::with_capacity(curves.len());
    for y in &curves {
        fits.push(anpassen(black_box(&x), black_box(y)).unwrap());
    }
    let ms_kenn = t0.elapsed().as_secs_f64() * 1000.0;
    println!("[kennlinie 10x anpassen] elapsed = {ms_kenn:.2} ms ({:.2} ms/call)", ms_kenn / 10.0);
    for (idx, a) in fits.iter().enumerate().take(3) {
        println!(
            "  fit[{idx}]: T={:.15} R={:.15} W={:.15} M={:.15} rms={:.15}",
            a.schwelle_db, a.ratio, a.knie_db, a.aufholung_db, a.rest_rms_db
        );
    }

    // 4b: Aliasprofil multi-tone FFT suite (4 levels × alias_frequenzen @ 16384 FFT)
    let fs = 48_000u32;
    let plan = faelle::plan_aliasprofil(fs, 16_384, &faelle::alias_frequenzen(fs), &[-18.0, -12.0, -6.0, 0.0]);
    let stim_mono = signal::erzeugen(&plan, fs, 0);
    let ant_mono: Vec<f32> = stim_mono.iter().map(|&v| {
        let s = v as f64;
        (s - s * s * s / 3.0) as f32
    }).collect();
    let auf_alias = Aufnahme {
        fall: Fall {
            schema: SCHEMA,
            name: "alias-bench".into(),
            abtastrate: fs,
            blockgroesse: 512,
            latenz_gemeldet: 0,
            kandidat: KandidatInfo { name: "BenchKubik".into(), spec: "bench".into(), ..Default::default() },
            plan,
            soll: None,
            kanaele: None,
            ausgang: None,
            neutral: false,
            teile: Vec::new(),
        },
        stimulus: Stereo::doppelt(stim_mono),
        antwort: Stereo::doppelt(ant_mono),
    };

    let t0 = Instant::now();
    let mut last_alias = None;
    for _ in 0..5 {
        let Ergebnis::Aliasprofil(ap) = analyse::auswerten(black_box(&auf_alias)).unwrap() else { panic!() };
        last_alias = Some(ap);
    }
    let ms_alias = t0.elapsed().as_secs_f64() * 1000.0;
    let ap = last_alias.unwrap();
    let n_tones: usize = ap.pegel.iter().map(|p| p.frequenz_hz.len()).sum();
    let sum_alias_db: f64 = ap.pegel.iter().flat_map(|p| p.alias_db.iter()).sum();
    let sum_thd_db: f64 = ap.pegel.iter().flat_map(|p| p.thd_db.iter()).sum();
    println!(
        "[aliasprofil 5x ({n_tones} tones @ 16384 FFT)] elapsed = {ms_alias:.2} ms | sum_alias_db={sum_alias_db:.15} sum_thd_db={sum_thd_db:.15}"
    );

    // 4c: Farina sweep deconvolution (5x @ 2.0s 48 kHz -> N_fft = 262,144)
    let fplan = farina::FarinaPlan::standard(fs, 2.0, -6.0);
    let sweep = farina::sweep_erzeugen(fs, &fplan, 0);
    let resp: Vec<f32> = sweep.iter().map(|&v| {
        let s = v as f64;
        (s + 0.05 * s * s + 0.02 * s * s * s) as f32
    }).collect();
    let t0 = Instant::now();
    let mut last_f = None;
    for _ in 0..5 {
        last_f = Some(farina::entfalten(black_box(&resp), fs, black_box(&fplan), 5, 1024));
    }
    let ms_farina = t0.elapsed().as_secs_f64() * 1000.0;
    let fe = last_f.unwrap();
    println!(
        "[farina 5x 2s@48kHz N=262144] elapsed = {ms_farina:.2} ms | spitze={:.15} h2={:.15} h3={:.15}",
        fe.lineare_spitze, fe.harmonische[0].energie_dbc, fe.harmonische[1].energie_dbc
    );
}

fn main() {
    bench_1_spitzen();
    bench_2_mrstft();
    bench_3_vorecho();
    bench_4_kennlinie_und_fft();
}
