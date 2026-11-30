//! Prüfstand für das Plugin-Hosting, ohne JACK und ohne Ton.
//!
//! Ein Takt-Thread stößt alle Plätze im Echtzeittempo an und holt sie ab (wie der Audio-Thread
//! der Engine), unter `assert_no_alloc`. Ausgegeben wird nichts; gemessen werden Blöcke, Pegel
//! (RMS je Sekunde) und Reservierungen.
//!
//! ```text
//! cargo build --release -p osynth-plugin-worker -p osynth-plugin-host --features pruefstand
//! target/release/osynth-plugin-pruefstand absturz   [--aus docs/messungen/m1-plugin-host]
//! target/release/osynth-plugin-pruefstand parameter
//! target/release/osynth-plugin-pruefstand fenster [--skalierung 1.7] [--sekunden 20]
//! target/release/osynth-plugin-pruefstand robust
//! target/release/osynth-plugin-pruefstand suche [--neu]
//! target/release/osynth-plugin-pruefstand proq4
//! target/release/osynth-plugin-pruefstand zustand
//! target/release/osynth-plugin-pruefstand liste [--plugin serum|hall|room|spectral|proq4]
//! ```
use osynth_ipc::{Ev, Transport};
use osynth_modell::{Plugin, PluginFormat};
use osynth_plugin_host::{Host, HostEreignis, InstanzZustand, PluginPlatz};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

// ------------------------------------------------------------------ Takt (wie der Audio-Thread)

const SEKUNDEN_LOG: usize = 900;

struct PlatzStat {
    /// RMS je Sekunde (f64-Bits)
    rms: Vec<AtomicU64>,
    max_warte_ns: AtomicU64,
    nicht_endlich: AtomicU64,
}

struct TaktGeteilt {
    stop: AtomicBool,
    bloecke: AtomicU64,
    /// Reservierungen im Takt-Thread innerhalb assert_no_alloc
    allocs: AtomicU64,
    stats: Vec<PlatzStat>,
    /// Parameter, die der Takt im nächsten Block mitschickt: (Platz, id, Wert), über rtrb
    zu_spaet: AtomicU64,
}

struct Takt {
    g: Arc<TaktGeteilt>,
    cmds: rtrb::Producer<(usize, u32, f64)>,
    join: Option<std::thread::JoinHandle<()>>,
    t0: Instant,
}

impl Takt {
    fn starten(plaetze: Vec<Arc<PluginPlatz>>, sr: u32, n: usize, echtzeit: bool) -> Takt {
        let g = Arc::new(TaktGeteilt {
            stop: AtomicBool::new(false),
            bloecke: AtomicU64::new(0),
            allocs: AtomicU64::new(0),
            stats: (0..plaetze.len())
                .map(|_| PlatzStat { rms: (0..SEKUNDEN_LOG).map(|_| AtomicU64::new(0)).collect(), max_warte_ns: AtomicU64::new(0), nicht_endlich: AtomicU64::new(0) })
                .collect(),
            zu_spaet: AtomicU64::new(0),
        });
        let (p, c) = rtrb::RingBuffer::new(256);
        let g2 = g.clone();
        let join = std::thread::Builder::new().name("takt".into()).spawn(move || takt_schleife(plaetze, sr, n, echtzeit, g2, c)).unwrap();
        Takt { g, cmds: p, join: Some(join), t0: Instant::now() }
    }
    fn param(&mut self, platz: usize, id: u32, wert: f64) {
        let _ = self.cmds.push((platz, id, wert));
    }
    fn stoppen(&mut self) {
        self.g.stop.store(true, Ordering::Release);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
    fn rms(&self, platz: usize, sekunde: usize) -> f64 {
        f64::from_bits(self.g.stats[platz].rms[sekunde.min(SEKUNDEN_LOG - 1)].load(Ordering::Relaxed))
    }
    fn sekunde(&self) -> usize {
        self.t0.elapsed().as_secs() as usize
    }
}

fn set_realtime(prio: i32) -> bool {
    let p = libc::sched_param { sched_priority: prio };
    unsafe { libc::pthread_setschedparam(libc::pthread_self(), libc::SCHED_FIFO, &p) == 0 }
}

fn takt_schleife(plaetze: Vec<Arc<PluginPlatz>>, sr: u32, n: usize, echtzeit: bool, g: Arc<TaktGeteilt>, mut cmds: rtrb::Consumer<(usize, u32, f64)>) {
    if echtzeit {
        set_realtime(70);
    }
    let k = plaetze.len();
    let periode_ns = (n as u64 * 1_000_000_000) / sr as u64;
    // Echtzeit: 60 % der Blockdauer wie die Engine; offline großzügig
    let frist = if echtzeit { periode_ns * 6 / 10 } else { 2_000_000_000 };
    // alles vorab reservieren
    let mut ein_l = vec![0.0f32; n];
    let mut ein_r = vec![0.0f32; n];
    let mut aus: Vec<(Vec<f32>, Vec<f32>)> = (0..k).map(|_| (vec![0.0; n], vec![0.0; n])).collect();
    let mut evs: Vec<Vec<Ev>> = (0..k).map(|_| Vec::with_capacity(64)).collect();
    let mut anfragen: Vec<Option<osynth_plugin_host::Anfrage>> = vec![None; k];
    let mut quadrat: Vec<f64> = vec![0.0; k];
    let mut pos: i64 = 0;
    let mut sek_samples = 0usize;
    let mut sekunde = 0usize;
    let tempo = 120.0;
    let achtel = (sr as f64 * 60.0 / tempo / 2.0) as i64;
    let noten = [48u8, 55, 60, 63, 67, 70, 72, 75];
    let mut naechst = osynth_ipc::now_ns();
    let mut rausch: u32 = 12345;
    while !g.stop.load(Ordering::Acquire) {
        let before = assert_no_alloc::violation_count();
        assert_no_alloc::assert_no_alloc(|| {
            for e in evs.iter_mut() {
                e.clear();
            }
            while let Ok((p, id, w)) = cmds.pop() {
                if p < k && evs[p].len() < evs[p].capacity() {
                    evs[p].push(Ev { offset: 0, kind: 1, param_id: id, value: w, ..Default::default() });
                }
            }
            // Eingang: kurzer Klick alle 0,5 s plus leises Rauschen (für Effekte)
            for i in 0..n {
                rausch = rausch.wrapping_mul(1664525).wrapping_add(1013904223);
                let r = ((rausch >> 9) as f32 / (1 << 23) as f32 - 0.5) * 0.02;
                let t = (pos + i as i64) % (sr as i64 / 2);
                let klick = if t < 64 { 0.5 * (1.0 - t as f32 / 64.0) } else { 0.0 };
                ein_l[i] = r + klick;
                ein_r[i] = r + klick;
            }
            // Noten: Achtel-Arpeggio für Instrumente (Note-On, nach einer Sechzehntel Note-Off)
            for i in 0..n as i64 {
                let s = pos + i;
                if s % achtel == 0 || s % achtel == achtel / 2 {
                    let schritt = (s / achtel) as usize;
                    let note = noten[schritt % noten.len()];
                    let an = s % achtel == 0;
                    for (p, pl) in plaetze.iter().enumerate() {
                        if pl.instrument && evs[p].len() < evs[p].capacity() {
                            evs[p].push(Ev { offset: i as u32, kind: 0, status: if an { 0x90 } else { 0x80 }, d1: note, d2: if an { 100 } else { 0 }, ..Default::default() });
                        }
                    }
                }
            }
            let beats = pos as f64 / sr as f64 * tempo / 60.0;
            let tr = Transport {
                playing: 1,
                ts_num: 4,
                ts_den: 4,
                tempo,
                song_pos_beats: beats,
                bar_start_beats: (beats / 4.0).floor() * 4.0,
                song_pos_samples: pos,
                ..Default::default()
            };
            for (p, pl) in plaetze.iter().enumerate() {
                anfragen[p] = pl.anstossen([&ein_l, &ein_r], &evs[p], &tr, n);
            }
            for (p, pl) in plaetze.iter().enumerate() {
                let (l, r) = &mut aus[p];
                let ok = match anfragen[p].take() {
                    Some(a) => {
                        let t = osynth_ipc::now_ns();
                        let ok = pl.abholen(a, [l.as_mut_slice(), r.as_mut_slice()], frist);
                        let w = osynth_ipc::now_ns() - t;
                        g.stats[p].max_warte_ns.fetch_max(w, Ordering::Relaxed);
                        ok
                    }
                    None => false,
                };
                if !ok {
                    // ohne Plugin: Effekt reicht durch, Instrument schweigt
                    if pl.instrument {
                        l.fill(0.0);
                        r.fill(0.0);
                    } else {
                        l.copy_from_slice(&ein_l);
                        r.copy_from_slice(&ein_r);
                    }
                }
                let mut q = 0.0f64;
                for i in 0..n {
                    let (a, b) = (l[i], r[i]);
                    if !a.is_finite() || !b.is_finite() {
                        g.stats[p].nicht_endlich.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                    q += (a * a + b * b) as f64 * 0.5;
                }
                quadrat[p] += q;
            }
            pos += n as i64;
            sek_samples += n;
            if sek_samples >= sr as usize {
                for p in 0..k {
                    let rms = (quadrat[p] / sek_samples as f64).sqrt();
                    g.stats[p].rms[sekunde.min(SEKUNDEN_LOG - 1)].store(rms.to_bits(), Ordering::Relaxed);
                    quadrat[p] = 0.0;
                }
                sek_samples = 0;
                sekunde += 1;
            }
        });
        let d = assert_no_alloc::violation_count() - before;
        if d > 0 {
            g.allocs.fetch_add(d as u64, Ordering::Relaxed);
        }
        g.bloecke.fetch_add(1, Ordering::Relaxed);
        if echtzeit {
            naechst += periode_ns;
            let jetzt = osynth_ipc::now_ns();
            if jetzt > naechst + periode_ns {
                g.zu_spaet.fetch_add(1, Ordering::Relaxed);
                naechst = jetzt;
            } else {
                let ts = libc::timespec { tv_sec: (naechst / 1_000_000_000) as _, tv_nsec: (naechst % 1_000_000_000) as _ };
                unsafe { libc::clock_nanosleep(libc::CLOCK_MONOTONIC, libc::TIMER_ABSTIME, &ts, std::ptr::null_mut()) };
            }
        }
    }
}

// ------------------------------------------------------------------ Plugins

fn plugin(id: &str, name: &str, format: PluginFormat, pfad: &str, plugin_id: &str, instrument: bool) -> Plugin {
    Plugin {
        id: id.into(),
        format,
        pfad: pfad.into(),
        plugin_id: plugin_id.into(),
        name: name.into(),
        hersteller: String::new(),
        instrument,
        umgangen: false,
        parameter: Vec::new(),
        makros: Vec::new(),
        zustand: None,
        sidechain: Vec::new(),
        eigen: None,
    }
}
fn serum() -> Plugin {
    plugin("serum", "Serum 2", PluginFormat::Vst3, "~/.vst3/Serum2.vst3", "56534558667350736572756D20320000", true)
}
fn dragonfly_hall() -> Plugin {
    plugin("hall", "Dragonfly Hall Reverb", PluginFormat::Clap, "~/.clap/DragonflyHallReverb.clap", "michaelwillis.dragonfly.hall", false)
}
fn dragonfly_room_vst3() -> Plugin {
    plugin("room", "Dragonfly Room Reverb", PluginFormat::Vst3, "~/.vst3/DragonflyRoomReverb.vst3", "", false)
}
fn spectral_clap() -> Plugin {
    plugin("spectral", "Spectral Shift", PluginFormat::Clap, "~/.clap/Spectral Shift.clap", "com.trencrumb.SpectralShift", false)
}
fn proq4() -> Plugin {
    plugin("proq4", "Pro-Q 4", PluginFormat::Vst3, "~/.vst3/yabridge/FabFilter Pro-Q 4.vst3", "ED57BD725C60467EA64DD2F400758B6F", false)
}

// ------------------------------------------------------------------ Hilfen

struct Log {
    t0: Instant,
    zeilen: Vec<String>,
}
impl Log {
    fn neu() -> Log {
        Log { t0: Instant::now(), zeilen: Vec::new() }
    }
    fn z(&mut self, s: impl AsRef<str>) {
        let l = format!("[{:7.2} s] {}", self.t0.elapsed().as_secs_f64(), s.as_ref());
        println!("{l}");
        self.zeilen.push(l);
    }
}

fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned())
}
fn flag(name: &str) -> bool {
    std::env::args().any(|x| x == name)
}
fn aus_ordner() -> std::path::PathBuf {
    let p = arg("--aus").map(std::path::PathBuf::from).unwrap_or_else(|| "docs/messungen/m1-plugin-host".into());
    let _ = std::fs::create_dir_all(&p);
    p
}

/// Ereignisse sammeln, bis `pred` passt oder die Frist abläuft. Ereignisse nach dem passenden
/// bleiben für den nächsten Aufruf liegen.
fn warte_auf(host: &Host, log: &mut Log, alle: &mut Vec<HostEreignis>, frist: Duration, pred: impl Fn(&HostEreignis) -> bool) -> Option<HostEreignis> {
    thread_local! {
        static LIEGEN: std::cell::RefCell<std::collections::VecDeque<HostEreignis>> = Default::default();
    }
    let t0 = Instant::now();
    loop {
        let neu = host.ereignisse();
        LIEGEN.with(|l| l.borrow_mut().extend(neu));
        while let Some(e) = LIEGEN.with(|l| l.borrow_mut().pop_front()) {
            if !matches!(e, HostEreignis::ParameterGeaendert { .. }) {
                log.z(format!("Ereignis: {e:?}"));
            }
            alle.push(e.clone());
            if pred(&e) {
                return Some(e);
            }
        }
        if t0.elapsed() >= frist {
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn param_id(host: &Host, inst: &str, name: &str) -> Option<(u32, f64)> {
    host.parameter(inst).ok()?.into_iter().find(|p| p.name == name).map(|p| (p.id, p.wert))
}
fn param_wert(host: &Host, inst: &str, id: u32) -> Option<f64> {
    match host.parameter(inst) {
        Ok(l) => l.into_iter().find(|p| p.id == id).map(|p| p.wert),
        Err(e) => {
            eprintln!("parameter({inst}): {e}");
            None
        }
    }
}

fn ohne(pl: &PluginPlatz) -> u64 {
    pl.bloecke_ohne.load(Ordering::Relaxed)
}

fn kill9(pid: u32) {
    unsafe { libc::kill(pid as i32, libc::SIGKILL) };
}

// ------------------------------------------------------------------ Szenario: Absturz

fn absturz() {
    let mut log = Log::neu();
    let sr = 48000;
    let n = 128;
    let host = Host::neu(sr);
    let plugins = [serum(), dragonfly_hall(), dragonfly_room_vst3()];
    let mut plaetze = Vec::new();
    for p in &plugins {
        let t = Instant::now();
        let pl = host.laden(p, None).unwrap_or_else(|e| panic!("{}: {e}", p.name));
        log.z(format!("geladen: {} ({:?}) in {} ms, pid {:?}, Latenz {}", p.name, p.format, t.elapsed().as_millis(), host.pid(&p.id), pl.latenz.load(Ordering::Relaxed)));
        plaetze.push(pl);
    }
    let mut alle = Vec::new();
    let mut takt = Takt::starten(plaetze.clone(), sr, n, true);
    std::thread::sleep(Duration::from_millis(1500));

    // Parameter setzen (über den Echtzeitpfad, Ev kind 1)
    let (vol_id, vol_alt) = param_id(&host, "serum", "Main Vol").expect("Serum: Main Vol");
    let (size_id, size_alt) = param_id(&host, "hall", "Size").expect("Dragonfly: Size");
    let vol_neu = 0.42;
    let size_neu = 0.3;
    takt.param(0, vol_id, vol_neu);
    takt.param(1, size_id, size_neu);
    log.z(format!("Parameter gesetzt über Ev: Serum 'Main Vol' (id {vol_id}) {vol_alt:.3} -> {vol_neu}, Dragonfly 'Size' (id {size_id}) {size_alt:.3} -> {size_neu}"));
    std::thread::sleep(Duration::from_millis(1500));
    let vol_ist = param_wert(&host, "serum", vol_id).unwrap_or(-1.0);
    let size_ist = param_wert(&host, "hall", size_id).unwrap_or(-1.0);
    log.z(format!("im Plugin angekommen: Main Vol = {vol_ist:.4}, Size = {size_ist:.4}"));

    let mut ergebnisse = Vec::new();
    for (idx, inst) in [(0usize, "serum"), (1usize, "hall")] {
        std::thread::sleep(Duration::from_millis(1200)); // mindestens eine regelmäßige Sicherung
        let t = Instant::now();
        let vorher = host.zustand_holen(inst).expect("zustand");
        let sicher_ms = t.elapsed().as_secs_f64() * 1000.0;
        let andere: Vec<usize> = (0..plaetze.len()).filter(|i| *i != idx).collect();
        let ohne_vorher: Vec<u64> = andere.iter().map(|i| ohne(&plaetze[*i])).collect();
        let pid = host.pid(inst).unwrap();
        let sek_kill = takt.sekunde();
        log.z(format!(">> kill -9 {pid} ({}) – Absturz simulieren; Zustand vorher {} Bytes (GetState {sicher_ms:.1} ms)", plugins[idx].name, vorher.len()));
        let t_kill = Instant::now();
        kill9(pid);
        let ab = warte_auf(&host, &mut log, &mut alle, Duration::from_secs(5), |e| matches!(e, HostEreignis::Abgestuerzt { plugin_id, .. } if plugin_id == inst));
        let erkannt_ms = t_kill.elapsed().as_millis();
        let neu = warte_auf(&host, &mut log, &mut alle, Duration::from_secs(30), |e| matches!(e, HostEreignis::NeuGestartet { plugin_id, .. } if plugin_id == inst));
        let gesamt_ms = t_kill.elapsed().as_millis();
        std::thread::sleep(Duration::from_millis(500));
        let nachher = host.zustand_holen(inst).unwrap_or_default();
        let (pid_param, soll) = if idx == 0 { (vol_id, vol_neu) } else { (size_id, size_neu) };
        let ist = param_wert(&host, inst, pid_param).unwrap_or(-1.0);
        let ohne_nachher: Vec<u64> = andere.iter().map(|i| ohne(&plaetze[*i])).collect();
        let andere_verpasst: Vec<u64> = ohne_vorher.iter().zip(&ohne_nachher).map(|(a, b)| b - a).collect();
        let bytegleich = vorher == nachher;
        log.z(format!(
            "   {} neu gestartet (pid {:?}): erkannt nach {erkannt_ms} ms, wieder da nach {gesamt_ms} ms, Zustand bytegleich: {bytegleich} ({} Bytes), Parameter soll {soll} ist {ist:.4}, andere Plätze verpasst: {andere_verpasst:?}",
            plugins[idx].name,
            host.pid(inst),
            nachher.len()
        ));
        std::thread::sleep(Duration::from_millis(1500));
        let rms_vor = takt.rms(idx, sek_kill.saturating_sub(1));
        let rms_nach = takt.rms(idx, takt.sekunde().saturating_sub(1));
        ergebnisse.push(serde_json::json!({
            "plugin": plugins[idx].name, "pid_alt": pid, "pid_neu": host.pid(inst),
            "abgestuerzt_gemeldet": ab.is_some(), "neu_gestartet_gemeldet": neu.as_ref().map(|e| format!("{e:?}")),
            "erkannt_ms": erkannt_ms, "wieder_da_ms": gesamt_ms,
            "zustand_bytes": vorher.len(), "zustand_bytegleich": bytegleich, "getstate_ms": sicher_ms,
            "parameter": {"id": pid_param, "soll": soll, "ist": ist, "erhalten": (ist - soll).abs() < 1e-3},
            "andere_plaetze_verpasste_bloecke": andere_verpasst,
            "rms_vorher": rms_vor, "rms_nachher": rms_nach,
        }));
    }

    // Wiederholte Abstürze: Dragonfly Room dreimal in kurzer Folge
    log.z("Wiederholte Abstürze: Dragonfly Room (VST3) dreimal hintereinander");
    let mut serie = Vec::new();
    for k in 1..=3 {
        let t = Instant::now();
        while host.zustand("room") != Some(InstanzZustand::Laeuft) && t.elapsed() < Duration::from_secs(10) {
            let _ = warte_auf(&host, &mut log, &mut alle, Duration::from_millis(50), |_| false);
        }
        let Some(pid) = host.pid("room") else { break };
        log.z(format!(">> kill -9 {pid} (Dragonfly Room, {k}. Mal)"));
        let tk = Instant::now();
        kill9(pid);
        let e = warte_auf(&host, &mut log, &mut alle, Duration::from_secs(10), |e| matches!(e, HostEreignis::NeuGestartet { plugin_id, .. } | HostEreignis::Fehler { plugin_id, .. } if plugin_id == "room"));
        serie.push(serde_json::json!({"nr": k, "ms": tk.elapsed().as_millis(), "ereignis": e.map(|e| format!("{e:?}")), "zustand": format!("{:?}", host.zustand("room"))}));
    }
    let room_ende = host.zustand("room");
    log.z(format!("Zustand Dragonfly Room danach: {room_ende:?}"));
    std::thread::sleep(Duration::from_millis(1000));
    takt.stoppen();
    let _ = warte_auf(&host, &mut log, &mut alle, Duration::from_millis(100), |_| false);

    let mut plaetze_json = Vec::new();
    for (i, pl) in plaetze.iter().enumerate() {
        let rms: Vec<f64> = (0..takt.sekunde().min(SEKUNDEN_LOG)).map(|s| takt.rms(i, s)).collect();
        plaetze_json.push(serde_json::json!({
            "plugin": plugins[i].name, "bloecke_ok": pl.bloecke_ok.load(Ordering::Relaxed), "bloecke_ohne": ohne(pl),
            "einhaengungen": pl.einhaengungen.load(Ordering::Relaxed), "worker_host_allocs": pl.worker_host_allocs(),
            "max_warte_us": takt.g.stats[i].max_warte_ns.load(Ordering::Relaxed) as f64 / 1000.0,
            "nicht_endliche_samples": takt.g.stats[i].nicht_endlich.load(Ordering::Relaxed), "rms_je_sekunde": rms,
        }));
    }
    let bericht = serde_json::json!({
        "abtastrate": sr, "block": n, "bloecke": takt.g.bloecke.load(Ordering::Relaxed),
        "takt_zu_spaet": takt.g.zu_spaet.load(Ordering::Relaxed),
        "allocs_takt_thread": takt.g.allocs.load(Ordering::Relaxed),
        "parameter_vor_absturz": {"serum_main_vol": {"soll": vol_neu, "ist": vol_ist}, "dragonfly_size": {"soll": size_neu, "ist": size_ist}},
        "abstuerze": ergebnisse, "serie_room": serie, "room_zustand_ende": format!("{room_ende:?}"), "plaetze": plaetze_json,
        "ereignisse": alle.iter().filter(|e| !matches!(e, HostEreignis::ParameterGeaendert{..})).map(|e| format!("{e:?}")).collect::<Vec<_>>(),
    });
    log.z(format!("Blöcke {}, Reservierungen Takt-Thread {}, Worker-Host-Code {:?}", takt.g.bloecke.load(Ordering::Relaxed), takt.g.allocs.load(Ordering::Relaxed), plaetze.iter().map(|p| p.worker_host_allocs()).collect::<Vec<_>>()));
    let o = aus_ordner();
    std::fs::write(o.join("absturz.json"), serde_json::to_string_pretty(&bericht).unwrap()).unwrap();
    std::fs::write(o.join("absturz.txt"), log.zeilen.join("\n") + "\n").unwrap();
    println!("Bericht: {}", o.join("absturz.json").display());
}

// ------------------------------------------------------------------ Szenario: Parameter

fn parameter() {
    let mut log = Log::neu();
    let sr = 48000;
    let host = Host::neu(sr);
    let plugins = [dragonfly_hall(), serum(), dragonfly_room_vst3()];
    let plaetze: Vec<_> = plugins.iter().map(|p| host.laden(p, None).unwrap()).collect();
    let mut takt = Takt::starten(plaetze.clone(), sr, 128, true);
    let mut alle = Vec::new();
    let mut ergebnis = serde_json::Map::new();
    for (i, p) in plugins.iter().enumerate() {
        let liste = host.parameter(&p.id).unwrap();
        log.z(format!("{}: {} Parameter, z. B. {:?}", p.name, liste.len(), liste.iter().take(3).map(|x| (x.id, &x.name, x.wert, &x.text, x.stufen)).collect::<Vec<_>>()));
        // ein stufenloser, automatisierbarer Parameter, dessen Wert nicht schon 0,25 ist
        let Some(q) = liste.iter().find(|x| x.stufen == 0 && x.automatisierbar && (x.wert - 0.25).abs() > 0.05) else { continue };
        takt.param(i, q.id, 0.25);
        std::thread::sleep(Duration::from_millis(300));
        let neu = param_wert(&host, &p.id, q.id).unwrap_or(-1.0);
        let text = host.parameter(&p.id).unwrap().into_iter().find(|x| x.id == q.id).map(|x| x.text).unwrap_or_default();
        log.z(format!("   Engine setzt '{}' (id {}) {:.3} -> 0.25: im Plugin {:.4} ('{}')", q.name, q.id, q.wert, neu, text));
        ergebnis.insert(p.name.clone(), serde_json::json!({"anzahl": liste.len(), "param": q.name, "id": q.id, "vorher": q.wert, "soll": 0.25, "ist": neu, "text": text, "beispiele": liste.iter().take(8).map(|x| serde_json::json!({"id": x.id, "name": x.name, "wert": x.wert, "standard": x.standard, "text": x.text, "stufen": x.stufen})).collect::<Vec<_>>() }));
    }
    let _ = warte_auf(&host, &mut log, &mut alle, Duration::from_millis(300), |_| false);
    let rueck: Vec<_> = alle.iter().filter(|e| matches!(e, HostEreignis::ParameterGeaendert { .. })).map(|e| format!("{e:?}")).collect();
    log.z(format!("ParameterGeaendert aus dem Plugin (Engine-Änderungen werden nicht zurückgemeldet): {}", rueck.len()));

    // Rückweg aus dem Fenster: Dragonfly-Fenster öffnen, per XSendEvent an einem Regler ziehen (tools/x11_regler_ziehen.py)
    let mut fenster = serde_json::Value::Null;
    if !flag("--ohne-maus") {
        match host.fenster_oeffnen_titel("hall", 1.0, "Dragonfly Hall Reverb – Prüfstand") {
            Ok(()) => {
                std::thread::sleep(Duration::from_millis(1500));
                let info = host.info("hall").unwrap_or_default();
                log.z(format!("Fenster offen: {}", info["gui_api"]));

                let st = std::process::Command::new("python3").args(["tools/x11_regler_ziehen.py", "Dragonfly Hall Reverb", "25", "50", "60"]).output();
                let out = st.map(|o| String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr)).unwrap_or_default();
                log.z(format!("x11_regler_ziehen: {}", out.trim()));
                let e = warte_auf(&host, &mut log, &mut alle, Duration::from_secs(3), |e| matches!(e, HostEreignis::ParameterGeaendert { plugin_id, .. } if plugin_id == "hall"));
                let n_ev = alle.iter().filter(|e| matches!(e, HostEreignis::ParameterGeaendert { plugin_id, .. } if plugin_id == "hall")).count();
                log.z(format!("aus dem Fenster zurück: {:?} ({} Ereignisse)", e, n_ev));
                fenster = serde_json::json!({"x11_regler_ziehen": out.trim(), "erstes_ereignis": e.map(|e| format!("{e:?}")), "ereignisse": n_ev});
                // restliche Ereignisse des ersten Zugs einsammeln
                let _ = warte_auf(&host, &mut log, &mut alle, Duration::from_millis(1500), |_| false);
                let n_ev = alle.iter().filter(|e| matches!(e, HostEreignis::ParameterGeaendert { plugin_id, .. } if plugin_id == "hall")).count();
                let letzter = alle.iter().rev().find(|e| matches!(e, HostEreignis::ParameterGeaendert { plugin_id, .. } if plugin_id == "hall")).map(|e| format!("{e:?}"));
                log.z(format!("erster Zug insgesamt: {n_ev} Ereignisse, letztes {letzter:?}; im Plugin {:?}", param_wert(&host, "hall", 3)));
                fenster["ereignisse"] = serde_json::json!(n_ev);
                fenster["letztes_ereignis"] = serde_json::json!(letzter);
                // Rückweg ohne Blöcke: Takt anhalten, noch einmal ziehen → CLAP params.flush
                takt.stoppen();
                let _ = warte_auf(&host, &mut log, &mut alle, Duration::from_millis(500), |_| false);
                let vorher = alle.len();
                let st = std::process::Command::new("python3").args(["tools/x11_regler_ziehen.py", "Dragonfly Hall Reverb", "25", "50", "40"]).output();
                let _ = st;
                let e2 = warte_auf(&host, &mut log, &mut alle, Duration::from_secs(3), |e| matches!(e, HostEreignis::ParameterGeaendert { plugin_id, .. } if plugin_id == "hall"));
                let size_jetzt = param_wert(&host, "hall", 3);
                log.z(format!("ohne Audio-Blöcke (params.flush): {:?}, {} neue Ereignisse; 'Size' im Plugin jetzt {:?}", e2, alle.len() - vorher, size_jetzt));
                fenster["size_im_plugin_nach_zweitem_zug"] = serde_json::json!(size_jetzt);
                fenster["ohne_bloecke_flush"] = serde_json::json!(e2.map(|e| format!("{e:?}")));
                host.fenster_schliessen("hall");
            }
            Err(e) => log.z(format!("Fenster: {e}")),
        }
    }
    takt.stoppen();
    let o = aus_ordner();
    let b = serde_json::json!({"engine_setzt": ergebnis, "rueckweg_fenster": fenster, "allocs_takt_thread": takt.g.allocs.load(Ordering::Relaxed), "worker_host_allocs": plaetze.iter().map(|p| p.worker_host_allocs()).collect::<Vec<_>>()});
    std::fs::write(o.join("parameter.json"), serde_json::to_string_pretty(&b).unwrap()).unwrap();
    std::fs::write(o.join("parameter.txt"), log.zeilen.join("\n") + "\n").unwrap();
}

// ------------------------------------------------------------------ Szenario: Fenster

fn fenster() {
    let mut log = Log::neu();
    let skalierung: f64 = arg("--skalierung").and_then(|s| s.parse().ok()).unwrap_or(1.7);
    let sekunden: u64 = arg("--sekunden").and_then(|s| s.parse().ok()).unwrap_or(20);
    let welches = arg("--plugin").unwrap_or_else(|| "serum".into());
    let p = match welches.as_str() {
        "hall" => dragonfly_hall(),
        "spectral" => spectral_clap(),
        "proq4" => proq4(),
        _ => serum(),
    };
    let host = Host::neu(48000);
    let pl = host.laden(&p, None).unwrap();
    let mut takt = Takt::starten(vec![pl.clone()], 48000, 128, true);
    let titel = osynth_plugin_host::fenstertitel(&p.name, "Bass");
    let t = Instant::now();
    let r = host.fenster_oeffnen_titel(&p.id, skalierung, &titel);
    log.z(format!("fenster_oeffnen('{titel}', {skalierung}): {:?} in {} ms", r, t.elapsed().as_millis()));
    let mut alle = Vec::new();
    // optional: einen Regler ziehen (x%, y%), z. B. --ziehen 94.2,4
    if let Some(z) = arg("--ziehen") {
        std::thread::sleep(Duration::from_millis(1500));
        let (x, y) = z.split_once(',').unwrap_or(("50", "50"));
        let anfang = titel.split(" – ").next().unwrap_or(&titel).to_string();
        let o = std::process::Command::new("python3").args(["tools/x11_regler_ziehen.py", &anfang, x, y, "40"]).output();
        log.z(format!("ziehen: {}", o.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()));
    }
    if flag("--absturz") {
        std::thread::sleep(Duration::from_millis(1500));
        let pid = host.pid(&p.id).unwrap();
        log.z(format!(">> kill -9 {pid} bei offenem Fenster"));
        kill9(pid);
        let n = warte_auf(&host, &mut log, &mut alle, Duration::from_secs(30), |e| matches!(e, HostEreignis::NeuGestartet { .. }));
        std::thread::sleep(Duration::from_millis(500));
        let anfang = titel.split(" – ").next().unwrap_or(&titel).to_string();
        let fenster = std::process::Command::new("xdotool").args(["search", "--name", &anfang]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        log.z(format!("nach Neustart ({:?}): X11-Fenster mit '{anfang}': [{fenster}] (leer = nicht wieder geöffnet)", n.is_some()));
    }
    let e = warte_auf(&host, &mut log, &mut alle, Duration::from_secs(sekunden), |e| matches!(e, HostEreignis::FensterGeschlossen { .. }));
    let params: Vec<_> = alle.iter().filter(|e| matches!(e, HostEreignis::ParameterGeaendert { .. })).collect();
    log.z(format!("ParameterGeaendert: {} (erste: {:?})", params.len(), params.iter().take(5).collect::<Vec<_>>()));
    log.z(format!("Ende: {:?}", e));
    takt.stoppen();
    host.fenster_schliessen(&p.id);
    let o = aus_ordner();
    let name = if flag("--absturz") { format!("fenster-{welches}-absturz.txt") } else { format!("fenster-{welches}.txt") };
    std::fs::write(o.join(name), log.zeilen.join("\n") + "\n").unwrap();
}

// ------------------------------------------------------------------ Szenario: Robustheit

fn robust() {
    let mut log = Log::neu();
    let mut zeilen = Vec::new();
    for sr in [44100u32, 48000, 96000] {
        let host = Host::neu(sr);
        let plugins = [serum(), dragonfly_hall(), dragonfly_room_vst3(), spectral_clap()];
        let plaetze: Vec<_> = plugins.iter().map(|p| host.laden(p, None).unwrap_or_else(|e| panic!("{}: {e}", p.name))).collect();
        for n in [16usize, 32, 64, 128, 256, 512, 1024, 2048, 4096] {
            let vorher: Vec<(u64, u64)> = plaetze.iter().map(|p| (p.bloecke_ok.load(Ordering::Relaxed), ohne(p))).collect();
            // offline: so schnell wie möglich, 1,5 s Material
            let mut takt = Takt::starten(plaetze.clone(), sr, n, false);
            while takt.g.bloecke.load(Ordering::Relaxed) * (n as u64) < (sr as u64 * 3 / 2) {
                std::thread::sleep(Duration::from_millis(2));
            }
            takt.stoppen();
            let mut z = serde_json::json!({"abtastrate": sr, "block": n});
            let mut text = format!("{sr} Hz, Block {n:4}:");
            for (i, p) in plaetze.iter().enumerate() {
                let ok = p.bloecke_ok.load(Ordering::Relaxed) - vorher[i].0;
                let oh = ohne(p) - vorher[i].1;
                let rms = takt.rms(i, 0);
                let ne = takt.g.stats[i].nicht_endlich.load(Ordering::Relaxed);
                text += &format!("  {} ok {ok} ohne {oh} rms {:.4}{}", plugins[i].id, rms, if ne > 0 { format!(" NaN/Inf {ne}") } else { String::new() });
                z[&plugins[i].id] = serde_json::json!({"ok": ok, "ohne": oh, "rms_erste_sekunde": rms, "nicht_endlich": ne, "allocs": p.worker_host_allocs()});
            }
            z["allocs_takt"] = serde_json::json!(takt.g.allocs.load(Ordering::Relaxed));
            log.z(text);
            zeilen.push(z);
        }
        for p in &plugins {
            log.z(format!("   {}: Zustand {:?}, Info Busse {:?}", p.name, host.zustand(&p.id), host.info(&p.id).map(|v| (v["audio_in_buses"].clone(), v["audio_out_buses"].clone(), v["audio_ports_in"].clone(), v["audio_ports_out"].clone(), v["latency_samples"].clone())).ok()));
        }
    }
    let o = aus_ordner();
    std::fs::write(o.join("robust.json"), serde_json::to_string_pretty(&zeilen).unwrap()).unwrap();
    std::fs::write(o.join("robust.txt"), log.zeilen.join("\n") + "\n").unwrap();
}

// ------------------------------------------------------------------ Szenario: Suche

fn suche() {
    let mut opt = osynth_plugin_host::SuchOptionen { alles_neu: flag("--neu"), ..Default::default() };
    if let Some(c) = arg("--cache") {
        opt.cache = Some(c.into());
    }
    let b = osynth_plugin_host::suchen_mit(&opt);
    println!("{} Bundles, {} aus dem Zwischenspeicher, {} neu geprüft, {} ms", b.bundles, b.aus_cache, b.neu_geprueft, b.ms);
    for p in &b.plugins {
        println!("  {:<28} {:<32} {:?}  {}  {}{}", p.name, p.hersteller, p.format, if p.instrument { "Instrument" } else { "Effekt    " }, p.plugin_id, if p.yabridge { "  [yabridge]" } else { "" });
    }
    for (p, f) in &b.fehler {
        println!("  FEHLER {p}: {f}");
    }
    let o = aus_ordner();
    let name = if flag("--neu") { "suche-neu.json" } else { "suche-cache.json" };
    std::fs::write(o.join(name), serde_json::to_string_pretty(&b).unwrap()).unwrap();
}

// ------------------------------------------------------------------ Szenario: Pro-Q 4 über yabridge

fn proq4_lauf() {
    let mut log = Log::neu();
    let sr = 48000;
    let host = Host::neu(sr);
    let t = Instant::now();
    let pl = host.laden(&proq4(), None).expect("Pro-Q 4");
    log.z(format!("Pro-Q 4 (yabridge) geladen in {} ms, Latenz {}", t.elapsed().as_millis(), pl.latenz.load(Ordering::Relaxed)));
    let liste = host.parameter("proq4").unwrap_or_default();
    log.z(format!("{} Parameter, z. B. {:?}", liste.len(), liste.iter().take(4).map(|p| (&p.name, &p.text)).collect::<Vec<_>>()));
    let z = host.zustand_holen("proq4").map(|z| z.len());
    log.z(format!("Zustand: {:?} Bytes", z));
    let mut takt = Takt::starten(vec![pl.clone()], sr, 128, true);
    std::thread::sleep(Duration::from_secs(6));
    takt.stoppen();
    let ok = pl.bloecke_ok.load(Ordering::Relaxed);
    let oh = ohne(&pl);
    let rms: Vec<f64> = (0..5).map(|s| takt.rms(0, s)).collect();
    log.z(format!("6 s bei 128 Samples: {ok} Blöcke gerechnet, {oh} ohne Plugin, Rechenzeit letzter Block {} µs, max Wartezeit {} µs, RMS je Sekunde {:?}", pl.rechenzeit_ns.load(Ordering::Relaxed) / 1000, takt.g.stats[0].max_warte_ns.load(Ordering::Relaxed) / 1000, rms));
    let o = aus_ordner();
    let b = serde_json::json!({"laden_ms": t.elapsed().as_millis(), "parameter": liste.len(), "zustand_bytes": z.ok(), "bloecke_ok": ok, "bloecke_ohne": oh, "rms_je_sekunde": rms, "worker_host_allocs": pl.worker_host_allocs(), "allocs_takt": takt.g.allocs.load(Ordering::Relaxed)});
    std::fs::write(o.join("proq4.json"), serde_json::to_string_pretty(&b).unwrap()).unwrap();
    std::fs::write(o.join("proq4.txt"), log.zeilen.join("\n") + "\n").unwrap();
}

// ------------------------------------------------------------------ Szenario: Laden mit Zustand

fn zustand() {
    let mut log = Log::neu();
    let host = Host::neu(48000);
    let mut ergebnis = Vec::new();
    for (a, pname) in [(serum(), "Main Vol"), (dragonfly_hall(), "Size")] {
        let pl = host.laden(&a, None).unwrap();
        let (id, alt) = param_id(&host, &a.id, pname).unwrap();
        let mut takt = Takt::starten(vec![pl.clone()], 48000, 128, true);
        takt.param(0, id, 0.42);
        std::thread::sleep(Duration::from_millis(300));
        takt.stoppen();
        let z = host.zustand_holen(&a.id).unwrap();
        // zweite Instanz mit diesem Zustand; noch kein Block gerechnet
        let mut b = a.clone();
        b.id = format!("{}-kopie", a.id);
        let t = Instant::now();
        let plb = host.laden(&b, Some(&z)).unwrap();
        let ms = t.elapsed().as_millis();
        let bloecke = plb.bloecke_ok.load(Ordering::Relaxed);
        let wert = param_wert(&host, &b.id, id).unwrap_or(-1.0);
        let zb = host.zustand_holen(&b.id).unwrap();
        log.z(format!("{}: '{pname}' {alt:.3} -> 0.42, Zustand {} Bytes; Kopie geladen in {ms} ms mit Zustand, Blöcke bisher {bloecke}, '{pname}' = {wert:.4}, Zustand bytegleich: {}", a.name, z.len(), z == zb));
        ergebnis.push(serde_json::json!({"plugin": a.name, "param": pname, "soll": 0.42, "ist_vor_erstem_block": wert, "bloecke_bei_pruefung": bloecke, "zustand_bytes": z.len(), "bytegleich": z == zb, "laden_ms": ms}));
    }
    let o = aus_ordner();
    std::fs::write(o.join("zustand.json"), serde_json::to_string_pretty(&ergebnis).unwrap()).unwrap();
    std::fs::write(o.join("zustand.txt"), log.zeilen.join("\n") + "\n").unwrap();
}

// ------------------------------------------------------------------ Szenario: viele Neustarts hintereinander

fn schleife() {
    let mut log = Log::neu();
    let runden: usize = arg("--runden").and_then(|s| s.parse().ok()).unwrap_or(10);
    let host = Host::neu(48000);
    let pl = host.laden(&serum(), None).unwrap();
    let mut takt = Takt::starten(vec![pl.clone()], 48000, 128, true);
    let mut alle = Vec::new();
    let mut fehler = 0;
    for r in 0..runden {
        let soll = 0.2 + 0.05 * (r % 10) as f64;
        takt.param(0, 0, soll);
        std::thread::sleep(Duration::from_millis(400));
        let pid = host.pid("serum").unwrap();
        kill9(pid);
        let e = warte_auf(&host, &mut log, &mut alle, Duration::from_secs(10), |e| matches!(e, HostEreignis::NeuGestartet { .. }));
        let ist = param_wert(&host, "serum", 0);
        let ok = e.is_some() && ist.map(|v| (v - soll).abs() < 1e-3).unwrap_or(false);
        if !ok {
            fehler += 1;
        }
        log.z(format!("Runde {r}: neu gestartet {}, Main Vol soll {soll:.2} ist {ist:?} {}", e.is_some(), if ok { "ok" } else { "FEHLER" }));
        // Abstand, damit die Absturzgrenze (3 in 30 s) nicht greift
        std::thread::sleep(Duration::from_millis(15_500));
    }
    takt.stoppen();
    log.z(format!("{runden} Runden, {fehler} Fehler, Reservierungen Takt {}, Worker {}", takt.g.allocs.load(Ordering::Relaxed), pl.worker_host_allocs()));
}

// ------------------------------------------------------------------ Szenario: großer Zustand

/// Ein großer Zustand (mehrere MB, wie bei Kontakt) muss vollständig über den Steuerkanal kommen.
/// Dragonfly lehnt den Unsinn ab; wichtig ist, dass die Ablehnung vom Plugin kommt und nicht
/// eine Zeitüberschreitung ist.
fn grosszustand() {
    let host = Host::neu(48000);
    let z = vec![b'x'; 4_000_000];
    let t = Instant::now();
    let r = host.laden(&dragonfly_hall(), Some(&z));
    let ev = host.ereignisse();
    println!("laden mit 4 MB Zustand: {:?} in {} ms, Ereignisse {:?}", r.as_ref().map(|_| "ok"), t.elapsed().as_millis(), ev);
    // echter großer Zustand: Serum-Zustand holen und mehrfach setzen klappt nur bei vollständiger Übertragung
    let t = Instant::now();
    let r = host.zustand_holen("hall");
    println!("zustand_holen danach: {:?} in {} ms", r.map(|z| z.len()), t.elapsed().as_millis());
}

// ------------------------------------------------------------------ Szenario: Neu starten nach Fehler, Laedt

fn neustarten() {
    let mut log = Log::neu();
    let host = Arc::new(Host::neu(48000));
    let pl = host.laden(&dragonfly_room_vst3(), None).unwrap();
    let mut takt = Takt::starten(vec![pl.clone()], 48000, 128, true);
    let mut alle = Vec::new();
    let (id, alt) = param_id(&host, "room", "Size").unwrap();
    takt.param(0, id, 0.37);
    std::thread::sleep(Duration::from_millis(1500));
    log.z(format!("Dragonfly Room: 'Size' {alt:.3} -> 0.37, im Plugin {:?}", param_wert(&host, "room", id)));
    for k in 1..=3 {
        let t = Instant::now();
        while host.zustand("room") != Some(InstanzZustand::Laeuft) && t.elapsed() < Duration::from_secs(10) {
            let _ = warte_auf(&host, &mut log, &mut alle, Duration::from_millis(20), |_| false);
        }
        let pid = host.pid("room").unwrap();
        log.z(format!(">> kill -9 {pid} ({k}. Mal)"));
        kill9(pid);
        let _ = warte_auf(&host, &mut log, &mut alle, Duration::from_secs(5), |e| matches!(e, HostEreignis::NeuGestartet { .. } | HostEreignis::Fehler { .. }));
    }
    let z_fehler = host.zustand("room");
    log.z(format!("Zustand: {z_fehler:?}, Platz lebt: {}", pl.lebt()));
    let t = Instant::now();
    let r = host.neu_starten("room");
    let ms = t.elapsed().as_millis();
    let _ = warte_auf(&host, &mut log, &mut alle, Duration::from_millis(300), |_| false);
    let wert = param_wert(&host, "room", id);
    let ok_vor = pl.bloecke_ok.load(Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(500));
    let ok_nach = pl.bloecke_ok.load(Ordering::Relaxed) - ok_vor;
    log.z(format!("neu_starten: {r:?} in {ms} ms, Zustand {:?}, 'Size' {wert:?}, Blöcke in 0,5 s danach {ok_nach}, derselbe Platz: lebt {}", host.zustand("room"), pl.lebt()));
    // Zähler zurückgesetzt: der nächste Absturz startet sofort neu
    let pid = host.pid("room").unwrap();
    log.z(format!(">> kill -9 {pid} (nach neu_starten)"));
    kill9(pid);
    let e = warte_auf(&host, &mut log, &mut alle, Duration::from_secs(5), |e| matches!(e, HostEreignis::NeuGestartet { .. } | HostEreignis::Fehler { .. }));
    log.z(format!("danach: {e:?}, Zustand {:?}", host.zustand("room")));
    // neu_starten bei laufendem Prozess: zählt nicht als Absturz
    let r2 = host.neu_starten("room");
    std::thread::sleep(Duration::from_millis(300));
    let n_abst = host.ereignisse().iter().filter(|e| matches!(e, HostEreignis::Abgestuerzt { .. })).count();
    log.z(format!("neu_starten bei laufendem Prozess: {r2:?}, Abgestuerzt-Meldungen dabei: {n_abst}, Zustand {:?}", host.zustand("room")));
    takt.stoppen();

    // Laedt: yabridge-Plugin in einem Hintergrund-Thread laden und den Zustand beobachten
    let h2 = host.clone();
    let t = Instant::now();
    let lader = std::thread::spawn(move || h2.laden(&proq4(), None).map(|_| ()));
    let mut gesehen = Vec::new();
    while !lader.is_finished() {
        let z = host.zustand("proq4");
        if gesehen.last() != Some(&z) {
            log.z(format!("   zustand(proq4) = {z:?}"));
            gesehen.push(z);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let r = lader.join().unwrap();
    log.z(format!("Pro-Q 4 geladen: {r:?} in {} ms, danach {:?}", t.elapsed().as_millis(), host.zustand("proq4")));
    let o = aus_ordner();
    std::fs::write(o.join("neustarten.txt"), log.zeilen.join("\n") + "\n").unwrap();
}

// ------------------------------------------------------------------ Szenario: CLAP neu aktivieren

fn neuaktivieren() {
    let mut log = Log::neu();
    let host = Host::neu(48000);
    let plugins = [dragonfly_hall(), spectral_clap(), serum()];
    let plaetze: Vec<_> = plugins.iter().map(|p| host.laden(p, None).unwrap()).collect();
    let mut takt = Takt::starten(plaetze.clone(), 48000, 128, true);
    let (id, _) = param_id(&host, "hall", "Size").unwrap();
    takt.param(0, id, 0.44);
    std::thread::sleep(Duration::from_millis(1000));
    let mut runden = Vec::new();
    for r in 0..5 {
        for (i, p) in plugins.iter().enumerate().take(2) {
            let pl = &plaetze[i];
            let (ok0, ohne0) = (pl.bloecke_ok.load(Ordering::Relaxed), ohne(pl));
            let andere0: Vec<u64> = plaetze.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, q)| ohne(q)).collect();
            let t = Instant::now();
            host.neu_aktivieren(&p.id).unwrap();
            // warten, bis wieder Blöcke durchkommen
            let mut bis_ok = None;
            while t.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(Duration::from_millis(1));
                if ohne(pl) > ohne0 && pl.bloecke_ok.load(Ordering::Relaxed) > ok0 + (t.elapsed().as_millis() as u64 * 48 / 128) / 2 && bis_ok.is_none() {
                    bis_ok = Some(t.elapsed().as_millis());
                }
                if bis_ok.is_some() && t.elapsed() > Duration::from_millis(300) {
                    break;
                }
            }
            let ohne_d = ohne(pl) - ohne0;
            let andere: Vec<u64> = plaetze.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, q)| ohne(q)).zip(&andere0).map(|(a, b)| a - b).collect();
            log.z(format!("Runde {r}: {} neu aktiviert, Blöcke ohne Plugin {ohne_d} (~{:.1} ms), andere verpasst {andere:?}, Latenz {}", p.name, ohne_d as f64 * 128.0 / 48.0, pl.latenz.load(Ordering::Relaxed)));
            runden.push(serde_json::json!({"plugin": p.name, "bloecke_ohne": ohne_d, "andere_verpasst": andere, "latenz": pl.latenz.load(Ordering::Relaxed)}));
        }
    }
    let wert = param_wert(&host, "hall", id);
    takt.stoppen();
    let allocs: Vec<u32> = plaetze.iter().map(|p| p.worker_host_allocs()).collect();
    let z: Vec<_> = plugins.iter().map(|p| format!("{:?}", host.zustand(&p.id))).collect();
    log.z(format!("'Size' danach {wert:?} (soll 0.44), Zustände {z:?}, Reservierungen Takt {}, Worker-Host-Code {allocs:?}, max Wartezeit µs {:?}", takt.g.allocs.load(Ordering::Relaxed), (0..3).map(|i| takt.g.stats[i].max_warte_ns.load(Ordering::Relaxed) / 1000).collect::<Vec<_>>()));
    let o = aus_ordner();
    std::fs::write(o.join("neuaktivieren.json"), serde_json::to_string_pretty(&serde_json::json!({"runden": runden, "size": wert, "allocs_takt": takt.g.allocs.load(Ordering::Relaxed), "worker_host_allocs": allocs})).unwrap()).unwrap();
    std::fs::write(o.join("neuaktivieren.txt"), log.zeilen.join("\n") + "\n").unwrap();
}

// ------------------------------------------------------------------ Szenario: Ladezeit (Wine kalt/warm)

fn ladezeit() {
    let host = Host::neu(48000);
    let t = Instant::now();
    let r = host.laden(&proq4(), None).map(|_| ());
    let ms = t.elapsed().as_millis();
    let p = host.parameter("proq4").map(|l| l.len());
    println!("Pro-Q 4 laden: {r:?} in {ms} ms, Parameter {p:?}");
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("absturz") => absturz(),
        Some("parameter") => parameter(),
        Some("fenster") => fenster(),
        Some("robust") => robust(),
        Some("suche") => suche(),
        Some("proq4") => proq4_lauf(),
        Some("zustand") => zustand(),
        Some("schleife") => schleife(),
        Some("grosszustand") => grosszustand(),
        Some("neustarten") => neustarten(),
        Some("neuaktivieren") => neuaktivieren(),
        Some("ladezeit") => ladezeit(),
        Some("liste") => {
            let p = match arg("--plugin").as_deref() {
                Some("hall") => dragonfly_hall(),
                Some("room") => dragonfly_room_vst3(),
                Some("spectral") => spectral_clap(),
                Some("proq4") => proq4(),
                _ => serum(),
            };
            let host = Host::neu(48000);
            host.laden(&p, None).unwrap();
            match host.parameter(&p.id) {
                Ok(l) => {
                    println!("{} Parameter", l.len());
                    for x in l.iter().take(arg("--n").and_then(|s| s.parse().ok()).unwrap_or(40)) {
                        println!("  {:6} {:<30} wert {:.4} standard {:.4} text '{}' stufen {} auto {}", x.id, x.name, x.wert, x.standard, x.text, x.stufen, x.automatisierbar);
                    }
                }
                Err(e) => println!("Fehler: {e}"),
            }
            println!("{}", host.info(&p.id).map(|v| v.to_string()).unwrap_or_default().chars().take(600).collect::<String>());
        }
        _ => eprintln!("Aufruf: osynth-plugin-pruefstand <absturz|parameter|fenster|robust|suche|proq4> [Optionen]"),
    }
}
