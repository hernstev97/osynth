//! OSYNTH Durchstich-Engine.
//!
//! Befehle:
//!   osynth-probe info <serum|dragonfly|spectral|echo>
//!   osynth-probe gui <plugin> [sekunden]
//!   osynth-probe run [--plugins serum,dragonfly] [--secs 20] [--report r.json] [--wav a.wav]
//!                    [--crash] [--hoeren] [--alloc-test]
//! `run` braucht JACK; unter PipeWire: `pw-jack -p 128 osynth-probe run ...`
use assert_no_alloc::assert_no_alloc;
use osynth_engine_probe::{PluginSpec, Worker, cpu_seconds};
use osynth_ipc::{Ev, Header, Outcome, Request, Shm, engine_roundtrip, engine_send, engine_wait, now_ns};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const MAX_SLOTS: usize = 16;
const BPM: f64 = 120.0;

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Instrument,
    Effect,
}

/// Was der Audio-Thread über einen Plugin-Platz weiß. Kein Mutex, nur Atomics.
struct RtSlot {
    shm: AtomicPtr<Shm>,
    alive: AtomicBool,
    role: Role,
    ok: AtomicU64,
    late: AtomicU64,
    busy: AtomicU64,
    dead: AtomicU64,
}

#[derive(Clone, Copy, Default)]
struct Stat {
    slot: u8,
    outcome: u8,
    rtt_ns: u32,
    plugin_ns: u32,
}

struct Shared {
    slots: Vec<RtSlot>,
    xruns: AtomicU32,
    cb_count: AtomicU64,
    alloc_violations: AtomicU32,
    alloc_test: AtomicBool,
    peak: [AtomicU32; MAX_SLOTS + 1],
}

struct Engine {
    shared: Arc<Shared>,
    out_l: jack::Port<jack::AudioOut>,
    out_r: jack::Port<jack::AudioOut>,
    stats: rtrb::Producer<Stat>,
    cb_times: rtrb::Producer<u32>,
    rec: Option<rtrb::Producer<f32>>,
    params: rtrb::Consumer<(u8, u32, f64)>,
    pending: [[Ev; 8]; MAX_SLOTS],
    pending_n: [usize; MAX_SLOTS],
    pos: u64,
    sr: f64,
    // Puffer, einmal angelegt
    drums: Vec<f32>,
    track: Vec<[Vec<f32>; 2]>,
    rng: u32,
    deadline_frac: f64,
    parallel: bool,
}

fn note_pattern(step: u64) -> Option<(u8, u8)> {
    // 8 Achtel pro Takt, Akkordtöne a-Moll / F / C / G als Arpeggio
    let chords: [[u8; 4]; 4] = [[57, 60, 64, 69], [53, 57, 60, 65], [48, 52, 55, 60], [55, 59, 62, 67]];
    let bar = (step / 8) % 4;
    let i = (step % 8) as usize;
    let order = [0, 1, 2, 3, 2, 1, 2, 3];
    Some((chords[bar as usize][order[i]], 100))
}

impl jack::ProcessHandler for Engine {
    fn process(&mut self, _c: &jack::Client, ps: &jack::ProcessScope) -> jack::Control {
        let t_start = now_ns();
        let n = ps.n_frames() as usize;
        let period_ns = (n as f64 / self.sr * 1e9) as u64;
        let deadline = (period_ns as f64 * self.deadline_frac) as u64;
        let sh = self.shared.clone();
        let mut l = std::mem::take(&mut self.drums); // Platzhalter, wird unten zurückgelegt
        // Ab hier gilt Echtzeit: RealtimeSanitizer meldet jede blockierende oder reservierende Funktion
        rtsan_standalone::realtime_enter();
        assert_no_alloc(|| {
            if sh.alloc_test.load(Ordering::Relaxed) {
                // Gegenprobe: absichtlich reservieren, muss gezählt werden
                let v: Vec<u8> = Vec::with_capacity(64);
                std::hint::black_box(&v);
                sh.alloc_test.store(false, Ordering::Relaxed);
            }
            // 1) interne Drum-Spur (Kick + Hi-Hat), damit man hört, dass andere Spuren weiterlaufen
            let spb = self.sr * 60.0 / BPM;
            for i in 0..n {
                let t = (self.pos + i as u64) as f64;
                let beat_pos = (t % spb) / self.sr;
                let kick = (-beat_pos * 14.0).exp() * (std::f64::consts::TAU * (50.0 + 90.0 * (-beat_pos * 30.0).exp()) * beat_pos).sin();
                let half = ((t + spb / 2.0) % spb) / self.sr;
                self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = (self.rng >> 9) as f64 / (1u32 << 23) as f64 * 2.0 - 1.0;
                let hat = (-half * 70.0).exp() * noise * 0.25;
                l[i] = (kick * 0.6 + hat) as f32;
            }
            // 2) MIDI für Instrumente (Achtel-Arpeggio), Parameter-Befehle aus dem Hauptthread
            let step_len = (spb / 2.0) as u64;
            let mut midi: [Ev; 4] = [Ev::default(); 4];
            let mut nm = 0;
            for i in 0..n as u64 {
                let p = self.pos + i;
                if p % step_len == 0 {
                    let step = p / step_len;
                    if step > 0 {
                        if let Some((note, _)) = note_pattern(step - 1) {
                            if nm < 4 {
                                midi[nm] = Ev { offset: i as u32, kind: 0, status: 0x80, d1: note, d2: 0, ..Default::default() };
                                nm += 1;
                            }
                        }
                    }
                    if let Some((note, vel)) = note_pattern(step) {
                        if nm < 4 {
                            midi[nm] = Ev { offset: i as u32, kind: 0, status: 0x90, d1: note, d2: vel, ..Default::default() };
                            nm += 1;
                        }
                    }
                }
            }
            while let Ok((slot, id, value)) = self.params.pop() {
                let s = slot as usize;
                if s < MAX_SLOTS && self.pending_n[s] < 8 {
                    self.pending[s][self.pending_n[s]] = Ev { offset: 0, kind: 1, param_id: id, value, ..Default::default() };
                    self.pending_n[s] += 1;
                }
            }
            // 3) jedes Plugin in seinem Prozess rechnen lassen.
            //    Erst alle anstoßen (laufen parallel auf verschiedenen Kernen), dann alle einsammeln.
            let mut sent: [Option<(u32, u64)>; MAX_SLOTS] = [None; MAX_SLOTS];
            let mut outcome = [3u8; MAX_SLOTS]; // 3 = tot
            for (k, slot) in sh.slots.iter().enumerate() {
                let shm_ptr = slot.shm.load(Ordering::Acquire);
                if !slot.alive.load(Ordering::Acquire) || shm_ptr.is_null() {
                    slot.dead.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                let h: &Header = unsafe { (*shm_ptr).header() };
                unsafe {
                    if slot.role == Role::Effect {
                        h.input_mut(0, n).copy_from_slice(&l[..n]);
                        h.input_mut(1, n).copy_from_slice(&l[..n]);
                    } else {
                        h.input_mut(0, n).fill(0.0);
                        h.input_mut(1, n).fill(0.0);
                    }
                }
                let mut ne = 0;
                if slot.role == Role::Instrument {
                    for e in &midi[..nm] {
                        unsafe { h.set_event(ne, *e) };
                        ne += 1;
                    }
                }
                for e in &self.pending[k][..self.pending_n[k]] {
                    unsafe { h.set_event(ne, *e) };
                    ne += 1;
                }
                h.n_events.store(ne as u32, Ordering::Release);
                if self.parallel {
                    sent[k] = engine_send(h, n as u32);
                    if sent[k].is_none() {
                        outcome[k] = 2;
                        slot.busy.fetch_add(1, Ordering::Relaxed);
                    }
                } else {
                    let (o, t) = engine_roundtrip(h, n as u32, deadline);
                    outcome[k] = match o { Outcome::Ok => 0, Outcome::Late => 1, Outcome::Busy => 2 };
                    sent[k] = Some((0, t)); // t = Rundlauf
                }
            }
            for (k, slot) in sh.slots.iter().enumerate() {
                let out = &mut self.track[k];
                let mut rtt = 0u64;
                let mut pns = 0u64;
                let shm_ptr = slot.shm.load(Ordering::Acquire);
                if let Some((seq, t)) = sent[k] {
                    let h: &Header = unsafe { (*shm_ptr).header() };
                    if self.parallel {
                        let (o, r) = engine_wait(h, seq, t, deadline);
                        outcome[k] = match o { Outcome::Ok => 0, Outcome::Late => 1, Outcome::Busy => 2 };
                        rtt = r;
                    } else {
                        rtt = t;
                    }
                    match outcome[k] {
                        0 => {
                            self.pending_n[k] = 0;
                            pns = h.plugin_ns.load(Ordering::Relaxed);
                            unsafe {
                                out[0][..n].copy_from_slice(h.output_slice(0, n));
                                out[1][..n].copy_from_slice(h.output_slice(1, n));
                            }
                            slot.ok.fetch_add(1, Ordering::Relaxed);
                        }
                        1 => {
                            slot.late.fetch_add(1, Ordering::Relaxed);
                        }
                        _ => {
                            slot.busy.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
                if outcome[k] != 0 {
                    // Plugin fehlt in diesem Block: Spur still (Instrument) bzw. Effekt-Rückweg still
                    out[0][..n].fill(0.0);
                    out[1][..n].fill(0.0);
                }
                let _ = self.stats.push(Stat { slot: k as u8, outcome: outcome[k], rtt_ns: rtt.min(u32::MAX as u64) as u32, plugin_ns: pns.min(u32::MAX as u64) as u32 });
            }
            // 4) Mischen + Pegel + Aufnahme
            let ol = self.out_l.as_mut_slice(ps);
            let or = self.out_r.as_mut_slice(ps);
            let ns = sh.slots.len();
            let mut pk = [0f32; MAX_SLOTS + 1];
            for i in 0..n {
                let mut a = l[i] * 0.5;
                let mut b = l[i] * 0.5;
                pk[0] = pk[0].max(l[i].abs());
                for k in 0..ns {
                    let g = if sh.slots[k].role == Role::Instrument { 0.35 } else { 0.5 };
                    let (x, y) = (self.track[k][0][i] * g, self.track[k][1][i] * g);
                    a += x;
                    b += y;
                    pk[k + 1] = pk[k + 1].max(x.abs().max(y.abs()));
                }
                // Sicherheitsstufe light: NaN/Inf und extreme Pegel stummschalten
                if !a.is_finite() || !b.is_finite() || a.abs() > 4.0 || b.abs() > 4.0 {
                    a = 0.0;
                    b = 0.0;
                }
                ol[i] = a;
                or[i] = b;
                if let Some(r) = self.rec.as_mut() {
                    if r.slots() >= 3 + ns {
                        let _ = r.push(a);
                        let _ = r.push(b);
                        let _ = r.push(l[i] * 0.5);
                        for k in 0..ns {
                            let _ = r.push((self.track[k][0][i] + self.track[k][1][i]) * 0.5);
                        }
                    }
                }
            }
            for (k, p) in pk.iter().enumerate().take(ns + 1) {
                let old = f32::from_bits(sh.peak[k].load(Ordering::Relaxed));
                sh.peak[k].store(old.max(*p).to_bits(), Ordering::Relaxed);
            }
            self.pos += n as u64;
            sh.cb_count.fetch_add(1, Ordering::Relaxed);
        });
        rtsan_standalone::realtime_exit();
        self.drums = l;
        let v = assert_no_alloc::violation_count();
        sh.alloc_violations.store(v, Ordering::Relaxed);
        let _ = self.cb_times.push((now_ns() - t_start).min(u32::MAX as u64) as u32);
        jack::Control::Continue
    }
}

struct Notify {
    shared: Arc<Shared>,
}
impl jack::NotificationHandler for Notify {
    fn xrun(&mut self, _: &jack::Client) -> jack::Control {
        self.shared.xruns.fetch_add(1, Ordering::Relaxed);
        jack::Control::Continue
    }
}

fn pct(v: &mut [u32], p: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_unstable();
    let i = ((v.len() as f64 - 1.0) * p).round() as usize;
    v[i] as f64 / 1000.0
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn log(t0: Instant, msg: &str) {
    println!("[{:6.2} s] {msg}", t0.elapsed().as_secs_f64());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("info") => {
            let spec = PluginSpec::parse(args.get(2).map(|s| s.as_str()).unwrap_or("serum"));
            let mut w = Worker::spawn(&spec, 48000).expect("Start");
            println!("{}", serde_json::to_string_pretty(&w.info().unwrap()).unwrap());
            let st = w.get_state();
            println!("Zustand: {} Bytes (base64)", st.map(|s| s.len()).unwrap_or(0));
            let _ = w.request(&Request::Quit);
        }
        Some("gui") => {
            let spec = PluginSpec::parse(args.get(2).map(|s| s.as_str()).unwrap_or("serum"));
            let secs: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(20);
            let mut w = Worker::spawn(&spec, 48000).expect("Start");
            let r = w.request(&Request::OpenGui).unwrap();
            println!("{}", serde_json::to_string_pretty(&r).unwrap());
            std::thread::sleep(Duration::from_secs(secs));
            let _ = w.request(&Request::Quit);
        }
        Some("run") => run(&args),
        _ => eprintln!("Befehle: info | gui | run (siehe Quelltext)"),
    }
}

fn run(args: &[String]) {
    let plugin_names = arg(args, "--plugins").unwrap_or("serum,dragonfly".into());
    let secs: f64 = arg(args, "--secs").and_then(|s| s.parse().ok()).unwrap_or(20.0);
    let crash = args.iter().any(|a| a == "--crash");
    let hoeren = args.iter().any(|a| a == "--hoeren");
    let alloc_test = args.iter().any(|a| a == "--alloc-test");
    let deadline_frac: f64 = arg(args, "--frist").and_then(|s| s.parse().ok()).unwrap_or(0.6);
    let report_path = arg(args, "--report");
    let wav_path = arg(args, "--wav");
    let project_path = arg(args, "--projekt").unwrap_or("target/osynth-probe/projekt.json".into());
    let t0 = Instant::now();
    // Energiespar-Tiefschlaf der CPU verbieten, solange die Engine läuft (wie es DAWs tun sollten).
    // /dev/cpu_dma_latency gehört der Gruppe audio; der Wert gilt, solange die Datei offen ist.
    let _pm_qos = arg(args, "--pm-qos").map(|us| {
        use std::io::Write;
        let v: i32 = us.parse().unwrap();
        let mut f = std::fs::OpenOptions::new().write(true).open("/dev/cpu_dma_latency").expect("/dev/cpu_dma_latency");
        f.write_all(&v.to_ne_bytes()).unwrap();
        log(t0, &format!("CPU-Tiefschlaf begrenzt: höchstens {v} µs Aufwachzeit (PM QoS)"));
        f
    });

    let (client, _) = jack::Client::new("OSYNTH", jack::ClientOptions::NO_START_SERVER).expect("JACK/PipeWire nicht erreichbar (mit pw-jack starten)");
    let sr = client.sample_rate() as u32;
    let bs = client.buffer_size();
    log(t0, &format!("JACK über PipeWire: {sr} Hz, Puffer {bs} Samples = {:.2} ms", bs as f64 / sr as f64 * 1000.0));

    // Plugins in eigenen Prozessen starten
    let specs: Vec<PluginSpec> = plugin_names.split(',').filter(|s| !s.is_empty()).map(PluginSpec::parse).collect();
    let mut workers: Vec<Worker> = Vec::new();
    let mut infos = Vec::new();
    for s in &specs {
        let t = Instant::now();
        let mut w = Worker::spawn(s, sr).unwrap_or_else(|e| panic!("{}: {e}", s.label));
        let info = w.info().unwrap_or_default();
        log(t0, &format!("{} geladen in eigenem Prozess pid {} ({} ms)", s.label, w.pid(), t.elapsed().as_millis()));
        infos.push(info);
        workers.push(w);
    }
    // Instrument = Plugin ohne Audio-Eingang (Serum 2), sonst Effekt
    let roles: Vec<Role> = infos
        .iter()
        .map(|i| {
            let no_in = i["audio_in_buses"].as_array().map(|a| a.is_empty()).unwrap_or(false)
                || i["audio_ports_in"].as_array().map(|a| a.is_empty()).unwrap_or(false);
            if no_in { Role::Instrument } else { Role::Effect }
        })
        .collect();
    let shared = Arc::new(Shared {
        slots: workers
            .iter()
            .zip(&roles)
            .map(|(w, r)| RtSlot {
                shm: AtomicPtr::new(Arc::as_ptr(&w.shm) as *mut Shm),
                alive: AtomicBool::new(true),
                role: *r,
                ok: AtomicU64::new(0),
                late: AtomicU64::new(0),
                busy: AtomicU64::new(0),
                dead: AtomicU64::new(0),
            })
            .collect(),
        xruns: AtomicU32::new(0),
        cb_count: AtomicU64::new(0),
        alloc_violations: AtomicU32::new(0),
        alloc_test: AtomicBool::new(false),
        peak: std::array::from_fn(|_| AtomicU32::new(0)),
    });
    // alte Speicherblöcke am Leben halten, bis der Audio-Thread sie sicher nicht mehr sieht
    let mut graveyard: Vec<(Instant, Arc<Shm>)> = Vec::new();

    let (stat_p, mut stat_c) = rtrb::RingBuffer::<Stat>::new(1 << 18);
    let (cbt_p, mut cbt_c) = rtrb::RingBuffer::<u32>::new(1 << 16);
    let (mut par_p, par_c) = rtrb::RingBuffer::<(u8, u32, f64)>::new(256);
    let channels = 3 + specs.len();
    let (rec_p, rec_c) = if wav_path.is_some() {
        let (p, c) = rtrb::RingBuffer::<f32>::new(sr as usize * channels * 4);
        (Some(p), Some(c))
    } else {
        (None, None)
    };
    let out_l = client.register_port("out_L", jack::AudioOut::default()).unwrap();
    let out_r = client.register_port("out_R", jack::AudioOut::default()).unwrap();
    let max = osynth_ipc::MAX_FRAMES;
    let engine = Engine {
        shared: shared.clone(),
        out_l,
        out_r,
        stats: stat_p,
        cb_times: cbt_p,
        rec: rec_p,
        params: par_c,
        pending: [[Ev::default(); 8]; MAX_SLOTS],
        pending_n: [0; MAX_SLOTS],
        pos: 0,
        sr: sr as f64,
        drums: vec![0.0; max],
        track: (0..specs.len()).map(|_| [vec![0.0; max], vec![0.0; max]]).collect(),
        rng: 1,
        deadline_frac,
        parallel: !args.iter().any(|a| a == "--nacheinander"),
    };
    let active = client.activate_async(Notify { shared: shared.clone() }, engine).unwrap();
    if hoeren {
        let c = active.as_client();
        let play: Vec<String> = c.ports(None, Some("32 bit float mono audio"), jack::PortFlags::IS_INPUT | jack::PortFlags::IS_PHYSICAL);
        if play.len() >= 2 {
            c.connect_ports_by_name("OSYNTH:out_L", &play[0]).ok();
            c.connect_ports_by_name("OSYNTH:out_R", &play[1]).ok();
            log(t0, &format!("verbunden mit {} / {}", play[0], play[1]));
        }
    }

    // Aufnahme-Thread
    let rec_done = Arc::new(AtomicBool::new(false));
    let rec_join = rec_c.zip(wav_path.clone()).map(|(mut c, path)| {
        let done = rec_done.clone();
        std::thread::spawn(move || {
            let spec = hound::WavSpec { channels: channels as u16, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
            let mut w = hound::WavWriter::create(&path, spec).unwrap();
            loop {
                let mut any = false;
                while let Ok(x) = c.pop() {
                    w.write_sample(x).unwrap();
                    any = true;
                }
                if !any {
                    if done.load(Ordering::Acquire) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            w.finalize().unwrap();
        })
    });

    // Projektstand: Plugin-Zustände, regelmäßig gesichert (Autosave)
    let mut project: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let save_project = |project: &BTreeMap<String, serde_json::Value>| {
        if let Some(d) = std::path::Path::new(&project_path).parent() {
            std::fs::create_dir_all(d).ok();
        }
        let tmp = format!("{project_path}.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(project).unwrap()).unwrap();
        std::fs::rename(&tmp, &project_path).unwrap();
    };
    let fetch_states = |workers: &mut Vec<Worker>, alive: &[bool], project: &mut BTreeMap<String, serde_json::Value>| {
        for (k, w) in workers.iter_mut().enumerate() {
            if !alive[k] {
                continue;
            }
            if let Ok(s) = w.get_state() {
                project.insert(format!("slot{k}"), serde_json::json!({"plugin": w.spec, "state_b64": s}));
            }
        }
    };

    let mut cpu_samples: Vec<f32> = Vec::new();
    let mut stats_all: Vec<Vec<(u8, u32, u32)>> = vec![Vec::new(); specs.len()];
    let mut cb_all: Vec<u32> = Vec::new();
    let pids0: Vec<u32> = workers.iter().map(|w| w.pid()).collect();
    let my_pid = std::process::id();
    let mut cpu_start: Vec<(u32, f64)> = Vec::new();
    let mut alive: Vec<bool> = vec![true; specs.len()];
    let mut events: Vec<serde_json::Value> = Vec::new();
    let mut last_autosave = Instant::now();
    let mut crash_plan: Vec<(f64, &str, usize)> = Vec::new();
    // Für den Absturztest: Parameter ändern, sichern, Prozess abschießen, neu starten, prüfen
    let serum_idx = specs.iter().position(|s| s.label.starts_with("Serum"));
    let fx_idx = specs.iter().position(|s| s.format == "clap");
    if crash {
        if let Some(i) = fx_idx {
            crash_plan.push((2.0, "param", i));
        }
        if let Some(i) = serum_idx {
            crash_plan.push((2.0, "param", i));
        }
        crash_plan.push((3.0, "save", 0));
        if let Some(i) = serum_idx {
            crash_plan.push((5.0, "kill", i));
        }
        if let Some(i) = fx_idx {
            crash_plan.push((9.0, "kill", i));
        }
    }
    let mut changed_param: BTreeMap<usize, (u32, String, f64)> = BTreeMap::new();
    let mut restarts: Vec<serde_json::Value> = Vec::new();
    let mut death_seen: BTreeMap<usize, Instant> = BTreeMap::new();
    let measure_from = 1.0; // erste Sekunde (Einschwingen) nicht messen
    let mut measuring = false;
    let mut alloc_test_done = false;

    while t0.elapsed().as_secs_f64() < secs {
        std::thread::sleep(Duration::from_millis(10));
        let now = t0.elapsed().as_secs_f64();
        if !measuring && now >= measure_from {
            measuring = true;
            cpu_start = std::iter::once(my_pid).chain(pids0.iter().copied()).map(|p| (p, cpu_seconds(p).unwrap_or(0.0))).collect();
            while stat_c.pop().is_ok() {}
            while cbt_c.pop().is_ok() {}
            shared.xruns.store(0, Ordering::Relaxed);
        }
        if alloc_test && !alloc_test_done && now > secs / 2.0 {
            shared.alloc_test.store(true, Ordering::Relaxed);
            alloc_test_done = true;
            log(t0, "Gegenprobe: Audio-Thread reserviert jetzt absichtlich einmal Speicher");
        }
        while let Ok(s) = stat_c.pop() {
            if measuring {
                stats_all[s.slot as usize].push((s.outcome, s.rtt_ns, s.plugin_ns));
            }
        }
        while let Ok(t) = cbt_c.pop() {
            if measuring {
                cb_all.push(t);
            }
        }
        cpu_samples.push(active.as_client().cpu_load());

        // Aufsicht: abgestürzte Plugin-Prozesse erkennen und neu starten
        for k in 0..workers.len() {
            if alive[k] && !workers[k].is_alive() {
                alive[k] = false;
                shared.slots[k].alive.store(false, Ordering::Release);
                let st = workers[k].child.try_wait().ok().flatten();
                log(t0, &format!("!! {} (pid {}) ist abgestürzt: {:?}. Spur wird ohne Plugin weitergespielt.", workers[k].spec.label, workers[k].pid(), st));
                events.push(serde_json::json!({"t": now, "event": "absturz_erkannt", "plugin": workers[k].spec.label}));
                death_seen.insert(k, Instant::now());
            }
            if !alive[k] {
                if let Some(ts) = death_seen.get(&k) {
                    if ts.elapsed() >= Duration::from_millis(1000) {
                        // Neustart mit dem letzten gesicherten Zustand
                        let t = Instant::now();
                        let spec = workers[k].spec.clone();
                        match Worker::spawn(&spec, sr) {
                            Ok(mut nw) => {
                                let saved = project.get(&format!("slot{k}")).and_then(|v| v["state_b64"].as_str().map(|s| s.to_string()));
                                let restored = saved.as_ref().map(|s| nw.set_state(s).is_ok()).unwrap_or(false);
                                // Prüfung: ist der Zustand wieder da?
                                let after = nw.get_state().unwrap_or_default();
                                let same_bytes = saved.as_deref() == Some(after.as_str());
                                let mut param_check = serde_json::Value::Null;
                                if let Some((id, name, val)) = changed_param.get(&k) {
                                    let info = nw.info().unwrap_or_default();
                                    let now_val = param_value(&info, *id);
                                    param_check = serde_json::json!({"param": name, "id": id, "soll": val, "ist": now_val});
                                }
                                let ms = t.elapsed().as_millis();
                                let old = std::mem::replace(&mut workers[k], nw);
                                drop(old);
                                let new_shm = workers[k].shm.clone();
                                let prev = shared.slots[k].shm.swap(Arc::as_ptr(&new_shm) as *mut Shm, Ordering::AcqRel);
                                let _ = prev;
                                graveyard.push((Instant::now(), new_shm));
                                shared.slots[k].alive.store(true, Ordering::Release);
                                alive[k] = true;
                                death_seen.remove(&k);
                                log(t0, &format!("   {} neu gestartet (pid {}) in {ms} ms, Zustand gesetzt: {restored}, Zustand bytegleich: {same_bytes}, Parameterprüfung: {param_check}", spec.label, workers[k].pid()));
                                restarts.push(serde_json::json!({"t": now, "plugin": spec.label, "neustart_ms": ms, "zustand_gesetzt": restored, "bytegleich": same_bytes, "parameter": param_check}));
                            }
                            Err(e) => log(t0, &format!("Neustart fehlgeschlagen: {e}")),
                        }
                    }
                }
            }
        }
        graveyard.retain(|(t, _)| t.elapsed() < Duration::from_secs(3600));

        // Ablaufplan des Absturztests
        while let Some(&(t, what, k)) = crash_plan.first() {
            if now < t {
                break;
            }
            crash_plan.remove(0);
            match what {
                "param" => {
                    if let Some((id, name, val)) = pick_param(&infos[k]) {
                        let _ = par_p.push((k as u8, id, val));
                        changed_param.insert(k, (id, name.clone(), val));
                        log(t0, &format!("Parameter geändert: {} · '{name}' (id {id}) auf {val:.3}", specs[k].label));
                    }
                }
                "save" => {
                    fetch_states(&mut workers, &alive, &mut project);
                    save_project(&project);
                    log(t0, &format!("Projekt gesichert ({project_path}), Plugin-Zustände: {}", project.len()));
                }
                "kill" => {
                    let pid = workers[k].pid();
                    log(t0, &format!(">> kill -9 {pid} ({}) – Absturz simulieren", specs[k].label));
                    unsafe { libc::kill(pid as i32, libc::SIGKILL) };
                    events.push(serde_json::json!({"t": now, "event": "kill", "plugin": specs[k].label}));
                }
                _ => {}
            }
        }
        // Autosave jede Sekunde (nicht während des Absturztest-Plans vor dem ersten Speichern)
        if last_autosave.elapsed() > Duration::from_secs(1) && (!crash || now > 3.5) {
            fetch_states(&mut workers, &alive, &mut project);
            save_project(&project);
            last_autosave = Instant::now();
        }
    }
    let wall = (t0.elapsed().as_secs_f64() - measure_from).max(0.001);
    let cpu_end: Vec<(u32, f64)> = cpu_start.iter().map(|(p, _)| (*p, cpu_seconds(*p).unwrap_or(0.0))).collect();
    let alloc_v = shared.alloc_violations.load(Ordering::Relaxed);
    let cbs = shared.cb_count.load(Ordering::Relaxed);
    let xruns = shared.xruns.load(Ordering::Relaxed);
    let worker_allocs: Vec<serde_json::Value> = workers
        .iter()
        .map(|w| {
            let h = w.shm.header();
            serde_json::json!({"plugin": w.spec.label, "bloecke": h.blocks.load(Ordering::Relaxed), "reservierungen_host_code": h.host_allocs.load(Ordering::Relaxed), "reservierungen_im_plugin": h.plugin_allocs.load(Ordering::Relaxed)})
        })
        .collect();
    for w in workers.iter_mut() {
        let _ = w.request(&Request::Quit);
    }
    drop(active);
    rec_done.store(true, Ordering::Release);
    if let Some(j) = rec_join {
        j.join().unwrap();
    }

    let period_us = bs as f64 / sr as f64 * 1e6;
    let mut per_slot = Vec::new();
    for (k, s) in stats_all.iter().enumerate() {
        let mut rtt: Vec<u32> = s.iter().filter(|x| x.0 == 0).map(|x| x.1).collect();
        let mut pl: Vec<u32> = s.iter().filter(|x| x.0 == 0).map(|x| x.2).collect();
        let mut ov: Vec<u32> = s.iter().filter(|x| x.0 == 0).map(|x| x.1.saturating_sub(x.2)).collect();
        let cnt = |o: u8| s.iter().filter(|x| x.0 == o).count();
        per_slot.push(serde_json::json!({
            "plugin": specs[k].label,
            "bloecke": s.len(), "ok": cnt(0), "zu_spaet": cnt(1), "noch_beschaeftigt": cnt(2), "prozess_tot": cnt(3),
            "rundlauf_us": {"p50": pct(&mut rtt, 0.5), "p99": pct(&mut rtt, 0.99), "p999": pct(&mut rtt, 0.999), "max": pct(&mut rtt, 1.0)},
            "plugin_rechenzeit_us": {"p50": pct(&mut pl, 0.5), "p99": pct(&mut pl, 0.99), "max": pct(&mut pl, 1.0)},
            "mehraufwand_trennung_us": {"p50": pct(&mut ov, 0.5), "p99": pct(&mut ov, 0.99), "max": pct(&mut ov, 1.0)},
            "plugin_latenz_samples": infos[k].get("latency_samples"),
        }));
    }
    let cpu: Vec<serde_json::Value> = cpu_start
        .iter()
        .zip(&cpu_end)
        .enumerate()
        .map(|(i, ((p, a), (_, b)))| {
            let name = if i == 0 { "Engine (osynth-probe)".to_string() } else { specs[i - 1].label.clone() };
            serde_json::json!({"prozess": name, "pid": p, "cpu_prozent_eines_kerns": ((b - a) / wall * 1000.0).round() / 10.0})
        })
        .collect();
    let mut cpu_sorted = cpu_samples.clone();
    cpu_sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let report = serde_json::json!({
        "puffer_samples": bs, "samplerate": sr, "pm_qos_us": arg(args, "--pm-qos"), "parallel": !args.iter().any(|a| a == "--nacheinander"), "periode_us": period_us, "frist_anteil": deadline_frac,
        "dauer_s": wall, "callbacks": cbs, "xruns": xruns,
        "callback_dauer_us": {"p50": pct(&mut cb_all.clone(), 0.5), "p99": pct(&mut cb_all.clone(), 0.99), "max": pct(&mut cb_all.clone(), 1.0)},
        "jack_dsp_last_prozent": {"mittel": cpu_samples.iter().sum::<f32>() / cpu_samples.len().max(1) as f32, "max": cpu_sorted.last().copied().unwrap_or(0.0)},
        "cpu": cpu, "plugins": per_slot,
        "reservierungen_engine_audio_thread": alloc_v,
        "reservierungen_worker": worker_allocs,
        "ereignisse": events, "neustarts": restarts,
        "projektdatei": project_path,
    });
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    if let Some(p) = report_path {
        std::fs::write(p, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    }
}

/// Wählt einen gut prüfbaren Parameter: bei Serum die Hauptlautstärke o. ä., bei Dragonfly die Raumgröße.
fn pick_param(info: &serde_json::Value) -> Option<(u32, String, f64)> {
    if let Some(ps) = info["params"].as_array() {
        // CLAP: {id,name,value,min,max}
        let want = ["Size", "Width", "Decay", "Dry"];
        for w in want {
            if let Some(p) = ps.iter().find(|p| p["name"].as_str().map(|n| n.contains(w)).unwrap_or(false)) {
                let (min, max) = (p["min"].as_f64()?, p["max"].as_f64()?);
                let v = min + (max - min) * 0.73;
                return Some((p["id"].as_u64()? as u32, p["name"].as_str()?.to_string(), (v * 100.0).round() / 100.0));
            }
        }
    }
    if let Some(ps) = info["params_first"].as_array() {
        // VST3: [id, titel, normiert]
        for w in ["Main Vol", "Master Vol", "Volume", "Vol", "Cutoff"] {
            if let Some(p) = ps.iter().find(|p| p[1].as_str().map(|n| n.contains(w)).unwrap_or(false)) {
                return Some((p[0].as_u64()? as u32, p[1].as_str()?.to_string(), 0.42));
            }
        }
    }
    None
}

fn param_value(info: &serde_json::Value, id: u32) -> Option<f64> {
    if let Some(ps) = info["params"].as_array() {
        return ps.iter().find(|p| p["id"].as_u64() == Some(id as u64)).and_then(|p| p["value"].as_f64());
    }
    if let Some(ps) = info["params_first"].as_array() {
        return ps.iter().find(|p| p[0].as_u64() == Some(id as u64)).and_then(|p| p[2].as_f64());
    }
    None
}
