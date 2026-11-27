//! stretch-lab: Durchstich Teil 3 – Time-Stretch/Pitch-Verfahren vergleichen.
//!
//! Unterbefehle:
//!   make-loops [--vcsl DIR] [--out DIR]           Test-Loops aus CC0-Samples bauen
//!   render     [--vcsl DIR] [--material DIR] --out DIR [--figures DIR]
//!                                                 alle Varianten rendern, ausrichten, Lautheit angleichen,
//!                                                 messen, manifest.json schreiben
//!   bench      [--material DIR] [--json FILE] [--core N] [--seconds S]
//!                                                 Latenz und CPU im Streaming-Betrieb messen
//!   info                                          Versionen der Bibliotheken ausgeben

mod analysis;
mod beats;
mod dsp;
mod engines;
mod ffi;
mod loops;

use dsp::{Stereo, db, loudness_lufs, read_wav, write_wav};
use engines::{BLOCK, Kind, Params};
use loops::{LoopKind, SR};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Clone, Copy, Debug)]
struct Variant {
    id: &'static str,
    label: &'static str,
    stretch: f64,
    semitones: f64,
    ideal_bpm: f64,
}

const VARIANTS: [Variant; 4] = [
    Variant { id: "tempo+20", label: "Tempo +20 %", stretch: 1.0 / 1.2, semitones: 0.0, ideal_bpm: 144.0 },
    Variant { id: "tempo-20", label: "Tempo −20 %", stretch: 1.0 / 0.8, semitones: 0.0, ideal_bpm: 96.0 },
    Variant { id: "pitch+5", label: "Pitch +5 Halbtöne", stretch: 1.0, semitones: 5.0, ideal_bpm: 120.0 },
    Variant { id: "pitch-5", label: "Pitch −5 Halbtöne", stretch: 1.0, semitones: -5.0, ideal_bpm: 120.0 },
];

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = repo_root();
    let vcsl = arg(&args, "--vcsl").map(PathBuf::from).unwrap_or(root.join("third_party/vcsl"));
    let material = arg(&args, "--material").map(PathBuf::from).unwrap_or(root.join("material"));
    match args.get(1).map(String::as_str) {
        Some("make-loops") => {
            let out = arg(&args, "--out").map(PathBuf::from).unwrap_or(material);
            make_loops(&vcsl, &out)
        }
        Some("render") => {
            let out = PathBuf::from(arg(&args, "--out").expect("--out DIR fehlt"));
            let figs = arg(&args, "--figures").map(PathBuf::from);
            render_all(&vcsl, &material, &out, figs.as_deref())
        }
        Some("bench") => {
            let json = arg(&args, "--json").map(PathBuf::from);
            let core: usize = arg(&args, "--core").map(|s| s.parse().unwrap()).unwrap_or(3);
            let secs: f64 = arg(&args, "--seconds").map(|s| s.parse().unwrap()).unwrap_or(20.0);
            bench(&material, json.as_deref(), core, secs)
        }
        Some("info") => {
            for k in Kind::ALL {
                println!("{:<14} {}", k.id(), k.label());
            }
        }
        _ => {
            eprintln!("Aufruf: stretch-lab <make-loops|render|bench|info> [Optionen]  (Details: src/main.rs)");
            std::process::exit(2);
        }
    }
}

fn make_loops(vcsl: &Path, out: &Path) {
    let lib = loops::Library::load(vcsl);
    for kind in LoopKind::ALL {
        let mut a = lib.render(kind, loops::BPM, 0.0);
        a.gain(loops::master_gain(&a));
        let p = out.join(kind.file_name());
        write_wav(&p, &a, false);
        println!(
            "{}: {:.3} s, {} Frames, {:.1} LUFS, Spitze {:.1} dBFS",
            p.display(),
            a.len() as f64 / SR as f64,
            a.len(),
            loudness_lufs(&a),
            db(a.peak() as f64)
        );
    }
}

// ------------------------------------------------------------------------------------------------

#[derive(Serialize)]
struct Item {
    loop_id: String,
    variant: String,
    engine: String,
    label: String,
    file: String,
    /// Restversatz nach Latenzausgleich laut API (gemessen gegen Ideal), ms. Wird ausgeglichen.
    lag_ms: f64,
    lufs_raw: f64,
    gain_db: f64,
    peak_dbfs: f64,
    metrics: Option<analysis::Metrics>,
}

#[derive(Serialize)]
struct LoopInfo {
    id: String,
    label: String,
    bpm: f64,
    frames: usize,
    reference: String,
    lufs_target: f64,
}

#[derive(Serialize)]
struct Manifest {
    sample_rate: u32,
    loops: Vec<LoopInfo>,
    variants: Vec<HashMap<&'static str, String>>,
    engines: Vec<HashMap<&'static str, String>>,
    items: Vec<Item>,
}

/// Rendert einen Loop zirkulär: 4× hintereinander einspeisen, die dritte Runde ausschneiden.
/// So hört man den eingeschwungenen Zustand und der Loop bleibt nahtlos.
fn render_loop(kind: Kind, lp: &Stereo, v: &Variant) -> Stereo {
    let l = lp.len();
    let lout = (l as f64 * v.stretch).round() as usize;
    let input = lp.repeat(4);
    let mut e = engines::make(kind, &input, Params { stretch: v.stretch, semitones: v.semitones });
    let out = engines::render(e.as_mut(), 3 * lout, SR);
    out.slice(2 * lout, lout)
}

fn render_all(vcsl: &Path, material: &Path, out: &Path, figures: Option<&Path>) {
    let lib = loops::Library::load(vcsl);
    std::fs::create_dir_all(out).unwrap();
    let mut items = Vec::new();
    let mut loops_info = Vec::new();
    // Versatz wird am Drum-Loop gemessen (klare Transienten) und für den Melodie-Loop übernommen;
    // bei gehaltenen Akkorden ist die Kreuzkorrelation mehrdeutig.
    let mut drum_lags: HashMap<(String, String), isize> = HashMap::new();
    for lk in LoopKind::ALL {
        let orig = read_wav(&material.join(lk.file_name()));
        assert_eq!(orig.sr, SR);
        // Ideal mit demselben Pegelfaktor wie das Original (das Original wurde so gemastert)
        let lib_orig = lib.render(lk, loops::BPM, 0.0);
        let g = loops::master_gain(&lib_orig);
        let mut set: Vec<(String, String, String, Stereo, f64)> = Vec::new(); // (variant, engine, label, audio, lag)
        for v in &VARIANTS {
            let mut ideal = lib.render(lk, v.ideal_bpm, v.semitones);
            ideal.gain(g);
            let lout = (orig.len() as f64 * v.stretch).round() as usize;
            assert_eq!(ideal.len(), lout, "Ideal-Länge passt nicht");
            set.push((v.id.into(), "ideal".into(), "Ideal (neu eingespielt, versteckte Referenz)".into(), ideal.clone(), 0.0));
            for k in Kind::ALL {
                let t = Instant::now();
                let a = render_loop(k, &orig, v);
                let key = (v.id.to_string(), k.id().to_string());
                let lag = match lk {
                    LoopKind::Drums => {
                        let l = analysis::measure_lag(&ideal, &a, 60);
                        drum_lags.insert(key, l);
                        l
                    }
                    LoopKind::Keys => drum_lags[&key],
                };
                let a = a.rotate(lag);
                eprintln!(
                    "{:>5} {:>8} {:<14} Versatz {:+6.2} ms  ({:.0} ms)",
                    lk.id(),
                    v.id,
                    k.id(),
                    lag as f64 * 1000.0 / SR as f64,
                    t.elapsed().as_secs_f64() * 1000.0
                );
                set.push((v.id.into(), k.id().into(), k.label(), a, lag as f64 * 1000.0 / SR as f64));
            }
        }
        // Lautheit angleichen: alle Dateien dieses Loops auf dieselbe integrierte Lautheit.
        // Ziel = höchstens −16 LUFS, aber so leise, dass keine Datei über −1 dBFS Spitze kommt.
        let lufs_orig = loudness_lufs(&orig);
        let mut target: f64 = -16.0;
        target = target.min(-1.0 - db(orig.peak() as f64) + lufs_orig);
        for (_, _, _, a, _) in &set {
            target = target.min(-1.0 - db(a.peak() as f64) + loudness_lufs(a));
        }
        target = (target * 2.0).floor() / 2.0;
        let mut reference = orig.clone();
        reference.gain(10f64.powf((target - lufs_orig) / 20.0) as f32);
        let ref_rel = format!("{}/reference.wav", lk.id());
        write_wav(&out.join(&ref_rel), &reference, false);
        loops_info.push(LoopInfo {
            id: lk.id().into(),
            label: lk.label().into(),
            bpm: loops::BPM,
            frames: orig.len(),
            reference: ref_rel,
            lufs_target: target,
        });
        let mut ideals: HashMap<String, Stereo> = HashMap::new();
        for (vid, eng, label, mut a, lag) in set {
            let raw = loudness_lufs(&a);
            let gain_db = target - raw;
            a.gain(10f64.powf(gain_db / 20.0) as f32);
            let rel = format!("{}/{}/{}.wav", lk.id(), vid, eng);
            write_wav(&out.join(&rel), &a, false);
            let metrics = if eng == "ideal" {
                ideals.insert(vid.clone(), a.clone());
                None
            } else {
                Some(analysis::compare(&ideals[&vid], &a))
            };
            if let Some(figs) = figures {
                let pick = (lk == LoopKind::Drums && vid == "tempo-20") || (lk == LoopKind::Keys && vid == "pitch+5");
                if pick {
                    std::fs::create_dir_all(figs).unwrap();
                    let (s, d) = if lk == LoopKind::Drums { (0.0, 1.25) } else { (0.0, 2.0) };
                    let p = figs.join(format!("spek-{}-{}-{}.png", lk.id(), vid, eng));
                    analysis::spectrogram_png(&a, &p, s, d, 960, 280, -6.0);
                }
            }
            items.push(Item {
                loop_id: lk.id().into(),
                variant: vid,
                engine: eng,
                label,
                file: rel,
                lag_ms: lag,
                lufs_raw: raw,
                gain_db,
                peak_dbfs: db(a.peak() as f64),
                metrics,
            });
        }
        if let Some(figs) = figures {
            let (s, d) = if lk == LoopKind::Drums { (0.0, 1.0) } else { (0.0, 2.0) };
            analysis::spectrogram_png(&reference, &figs.join(format!("spek-{}-original.png", lk.id())), s, d, 960, 280, -6.0);
        }
    }
    let manifest = Manifest {
        sample_rate: SR,
        loops: loops_info,
        variants: VARIANTS
            .iter()
            .map(|v| HashMap::from([("id", v.id.to_string()), ("label", v.label.to_string())]))
            .collect(),
        engines: std::iter::once(HashMap::from([
            ("id", "ideal".to_string()),
            ("label", "Ideal (neu eingespielt, versteckte Referenz)".to_string()),
        ]))
        .chain(Kind::ALL.iter().map(|k| HashMap::from([("id", k.id().to_string()), ("label", k.label())])))
        .collect(),
        items,
    };
    let p = out.join("manifest.json");
    std::fs::write(&p, serde_json::to_string_pretty(&manifest).unwrap()).unwrap();
    println!("{} geschrieben", p.display());
}

// ------------------------------------------------------------------------------------------------

#[derive(Serialize, Clone)]
struct BenchRow {
    engine: String,
    label: String,
    latency_ms: f64,
    latency_source: String,
    /// je Variante: CPU-Millisekunden pro 1 s Ausgangs-Audio (Median aus 3 Läufen, Mittel über beide Loops)
    cpu_ms_per_s: Vec<(String, f64)>,
    /// längste Einzelblock-Rechenzeit (512 Frames) in ms über alle Läufe/Varianten
    max_block_ms: f64,
    /// Zeit zum Anlegen (inkl. Beats-Analyse) in ms für einen Clip der Bench-Länge, je Variante (Maximum der Läufe)
    setup_ms: Vec<(String, f64)>,
}

fn pin_to_core(core: usize) {
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        libc::CPU_SET(core, &mut set);
        let r = libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set);
        if r != 0 {
            eprintln!("Warnung: konnte nicht an Kern {core} binden");
        }
    }
}

fn bench(material: &Path, json: Option<&Path>, core: usize, secs: f64) {
    pin_to_core(core);
    let loops: Vec<Stereo> = LoopKind::ALL.iter().map(|lk| read_wav(&material.join(lk.file_name()))).collect();
    let mut rows = Vec::new();
    for k in Kind::ALL {
        let mut cpu = Vec::new();
        let mut max_block: f64 = 0.0;
        let mut setups = Vec::new();
        let mut latency = None;
        for v in &VARIANTS {
            let mut setup: f64 = 0.0;
            let mut per_loop = Vec::new();
            for lp in &loops {
                let reps = (secs * SR as f64 / lp.len() as f64).ceil() as usize + 1;
                let input = lp.repeat(reps);
                let out_len = (secs * SR as f64).round() as usize;
                let mut totals = Vec::new();
                for _run in 0..3 {
                    let t0 = Instant::now();
                    let mut e = engines::make(k, &input, Params { stretch: v.stretch, semitones: v.semitones });
                    setup = setup.max(t0.elapsed().as_secs_f64() * 1000.0);
                    if latency.is_none() {
                        latency = Some(e.latency());
                    }
                    let mut buf = [vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]];
                    let mut done = 0;
                    let mut total = 0.0;
                    let mut sink = 0.0f32;
                    while done < out_len {
                        let t = Instant::now();
                        e.next_block(&mut buf, BLOCK);
                        let dt = t.elapsed().as_secs_f64() * 1000.0;
                        total += dt;
                        max_block = max_block.max(dt);
                        sink += buf[0][BLOCK / 2];
                        done += BLOCK;
                    }
                    std::hint::black_box(sink);
                    totals.push(total / (done as f64 / SR as f64));
                }
                totals.sort_by(|a, b| a.partial_cmp(b).unwrap());
                per_loop.push(totals[1]);
            }
            let mean = per_loop.iter().sum::<f64>() / per_loop.len() as f64;
            eprintln!("{:<14} {:<9} {:7.2} ms/s  (Loops: {:?})", k.id(), v.id, mean, per_loop);
            cpu.push((v.id.to_string(), mean));
            setups.push((v.id.to_string(), setup));
        }
        let lat = latency.unwrap();
        rows.push(BenchRow {
            engine: k.id().into(),
            label: k.label(),
            latency_ms: lat.ms,
            latency_source: lat.source,
            cpu_ms_per_s: cpu,
            max_block_ms: max_block,
            setup_ms: setups,
        });
    }
    // Markdown-Tabelle
    let budget = BLOCK as f64 * 1000.0 / SR as f64;
    println!(
        "| Verfahren | Latenz (ms) | CPU Tempo +20 % | CPU Tempo −20 % | CPU Pitch +5 | CPU Pitch −5 | Echtzeitfaktor (schlechtester Fall) | längster Block (ms, Budget {:.1}) | Anlegen {:.0}-s-Clip, Tempo / Pitch (ms) |",
        budget, secs
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    for r in &rows {
        let worst = r.cpu_ms_per_s.iter().map(|x| x.1).fold(0.0, f64::max);
        let cells: Vec<String> = r.cpu_ms_per_s.iter().map(|x| format!("{:.1} ms", x.1)).collect();
        let st = |ids: [&str; 2]| r.setup_ms.iter().filter(|x| ids.contains(&x.0.as_str())).map(|x| x.1).fold(0.0, f64::max);
        println!(
            "| {} | {:.1} | {} | {:.0}× | {:.2} | {:.1} / {:.1} |",
            r.label,
            r.latency_ms,
            cells.join(" | "),
            1000.0 / worst,
            r.max_block_ms,
            st(["tempo+20", "tempo-20"]),
            st(["pitch+5", "pitch-5"])
        );
    }
    println!();
    for r in &rows {
        println!("- {}: {}", r.label, r.latency_source);
    }
    if let Some(p) = json {
        std::fs::write(p, serde_json::to_string_pretty(&rows).unwrap()).unwrap();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn onsets_drums() {
        let root = super::repo_root();
        for f in ["drums_120bpm.wav", "keys_120bpm.wav"] {
            let a = crate::dsp::read_wav(&root.join("material").join(f));
            let on = crate::beats::detect_onsets(&a.mono(), a.sr, 0.06);
            let ms: Vec<String> = on.iter().map(|&o| format!("{:.1}", o as f64 / 48.0)).collect();
            eprintln!("{f}: {} Onsets: {}", on.len(), ms.join(" "));
        }
    }
}
