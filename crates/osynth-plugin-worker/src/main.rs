//! OSYNTH Plugin-Prozess.
//!
//! Aufruf (von der Engine): `osynth-plugin-worker <clap|vst3|echo> <pfad> [plugin-id]`
//! Geerbte Dateideskriptoren: 3 = gemeinsamer Speicher (memfd), 4 = Steuer-Socket.
//!
//! Hauptthread: Steuerbefehle (Zustand holen/setzen, Fenster öffnen) und die Ereignisschleife
//! für Plugin-Fenster (X11 über XWayland, Timer und Dateideskriptoren des Plugins).
//! Audio-Thread: wartet per Futex auf einen Block, rechnet das Plugin, meldet fertig.
mod clap_host;
mod runloop;
mod vst3_host;
mod x11win;

use osynth_ipc::{Ev, Header, Reply, Request, Shm, futex_wait, futex_wake, now_ns};
use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::net::UnixStream;
use std::sync::atomic::Ordering;

/// Zählt Speicherreservierungen in markierten Echtzeit-Abschnitten (assert_no_alloc).
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// Führt `f` aus und zählt Reservierungen, die darin passieren (für die Plugin-Aufrufe).
pub fn count_plugin_allocs<T>(h: &Header, f: impl FnOnce() -> T) -> T {
    let before = assert_no_alloc::violation_count();
    let r = f();
    let d = assert_no_alloc::violation_count() - before;
    if d > 0 {
        h.plugin_allocs.fetch_add(d, Ordering::Relaxed);
    }
    r
}

/// Teil des Plugins, der im Audio-Thread läuft.
pub trait AudioProc: Send {
    /// Wird einmal im Audio-Thread vor dem ersten Block aufgerufen.
    fn start(&mut self) {}
    fn process(&mut self, h: &mut Header, nframes: usize);
}

/// Teil des Plugins, der im Hauptthread lebt.
pub trait MainSide {
    fn info(&mut self) -> serde_json::Value;
    fn get_state(&mut self) -> Result<Vec<u8>, String>;
    fn set_state(&mut self, data: &[u8]) -> Result<(), String>;
    fn open_gui(&mut self, rl: &runloop::RunLoopRef) -> Result<serde_json::Value, String>;
    fn close_gui(&mut self) {}
    /// regelmäßig im Hauptthread (z. B. CLAP on_main_thread)
    fn idle(&mut self) {}
    /// X11-Ereignis des eigenen Fensters
    fn x11_event(&mut self) {}
}

fn log(msg: &str) {
    eprintln!("[worker {}] {}", std::process::id(), msg);
}

fn set_realtime(prio: i32) -> bool {
    let p = libc::sched_param { sched_priority: prio };
    unsafe { libc::pthread_setschedparam(libc::pthread_self(), libc::SCHED_FIFO, &p) == 0 }
}

/// Durchreichen ohne Plugin, optional mit künstlicher Last, für die reine IPC-Messung.
struct Echo {
    load_ns: u64,
}
impl AudioProc for Echo {
    fn process(&mut self, h: &mut Header, n: usize) {
        let t0 = now_ns();
        for c in 0..2 {
            let (i, o) = (&h.input[c][..n], &mut h.output[c][..n]);
            o.copy_from_slice(i);
        }
        while now_ns() - t0 < self.load_ns {
            std::hint::spin_loop();
        }
    }
}
struct EchoMain;
impl MainSide for EchoMain {
    fn info(&mut self) -> serde_json::Value {
        serde_json::json!({"name": "Echo (ohne Plugin)", "format": "echo"})
    }
    fn get_state(&mut self) -> Result<Vec<u8>, String> {
        Ok(b"echo".to_vec())
    }
    fn set_state(&mut self, _: &[u8]) -> Result<(), String> {
        Ok(())
    }
    fn open_gui(&mut self, _: &runloop::RunLoopRef) -> Result<serde_json::Value, String> {
        Err("kein Fenster".into())
    }
}

fn audio_thread(shm: &'static Shm, mut proc_: Box<dyn AudioProc>) {
    let rt = set_realtime(80);
    log(&format!("Audio-Thread gestartet, SCHED_FIFO 80: {}", if rt { "ja" } else { "nein" }));
    proc_.start();
    let h = shm.header_mut();
    h.ready.store(1, Ordering::Release);
    let mut last = h.req.load(Ordering::Acquire);
    // erledigte Blöcke vor unserem Start gelten als erledigt
    h.done.store(last, Ordering::Release);
    loop {
        let mut cur = h.req.load(Ordering::Acquire);
        while cur == last {
            if h.shutdown.load(Ordering::Acquire) != 0 {
                return;
            }
            futex_wait(&h.req, last, Some(std::time::Duration::from_millis(200)));
            cur = h.req.load(Ordering::Acquire);
        }
        let n = (h.nframes.load(Ordering::Relaxed) as usize).min(osynth_ipc::MAX_FRAMES);
        let t0 = now_ns();
        let before = assert_no_alloc::violation_count();
        let plugin_before = h.plugin_allocs.load(Ordering::Relaxed);
        assert_no_alloc::assert_no_alloc(|| proc_.process(h, n));
        let total = assert_no_alloc::violation_count() - before;
        let in_plugin = h.plugin_allocs.load(Ordering::Relaxed) - plugin_before;
        if total > in_plugin {
            h.host_allocs.fetch_add(total - in_plugin, Ordering::Relaxed);
        }
        h.plugin_ns.store(now_ns() - t0, Ordering::Relaxed);
        h.blocks.fetch_add(1, Ordering::Relaxed);
        last = cur;
        h.done.store(cur, Ordering::Release);
        futex_wake(&h.done);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let format = args.get(1).cloned().unwrap_or_default();
    let path = args.get(2).cloned().unwrap_or_default();
    let plugin_id = args.get(3).cloned();

    let shm: &'static Shm = Box::leak(Box::new(Shm::from_fd(3).expect("Speicherblock fd 3")));
    let sock = unsafe { UnixStream::from_raw_fd(4) };
    let sr = shm.header().sample_rate as f64;
    log(&format!("lade {format} {path} bei {sr} Hz"));

    let rl = runloop::RunLoop::new();
    let (main_side, audio): (Box<dyn MainSide>, Box<dyn AudioProc>) = match format.as_str() {
        "clap" => match clap_host::load(&path, plugin_id.as_deref(), sr, rl.clone()) {
            Ok(x) => x,
            Err(e) => {
                log(&format!("Fehler: {e}"));
                std::process::exit(2)
            }
        },
        "vst3" => match vst3_host::load(&path, sr, rl.clone()) {
            Ok(x) => x,
            Err(e) => {
                log(&format!("Fehler: {e}"));
                std::process::exit(2)
            }
        },
        "echo" => {
            let load_ns = plugin_id.and_then(|s| s.parse().ok()).unwrap_or(0);
            (Box::new(EchoMain), Box::new(Echo { load_ns }))
        }
        _ => {
            log("unbekanntes Format");
            std::process::exit(2)
        }
    };
    let mut main_side = main_side;
    let audio_join = std::thread::Builder::new()
        .name("osynth-plugin-audio".into())
        .spawn(move || audio_thread(shm, audio))
        .unwrap();

    // Steuerkanal + Fenster-Ereignisse im Hauptthread
    sock.set_nonblocking(true).unwrap();
    let mut reader = BufReader::new(sock.try_clone().unwrap());
    let mut writer = sock;
    let mut line = String::new();
    loop {
        // Ereignisschleife: Steuer-Socket + Dateideskriptoren/Timer des Plugins
        let ctrl_ready = rl.poll_once(writer.as_raw_fd(), 10);
        rl.dispatch();
        main_side.idle();
        main_side.x11_event();
        if !ctrl_ready {
            continue;
        }
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => {
                    log("Engine weg, beende");
                    shm.header().shutdown.store(1, Ordering::Release);
                    futex_wake(&shm.header().req);
                    let _ = audio_join.join();
                    std::process::exit(0);
                }
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) => {
                    log(&format!("Steuerkanal: {e}"));
                    std::process::exit(1);
                }
            }
            let reply = match serde_json::from_str::<Request>(line.trim()) {
                Err(e) => Reply::err(format!("ungültige Anfrage: {e}")),
                Ok(Request::Info) => {
                    let mut r = Reply::ok();
                    let mut info = main_side.info();
                    info["pid"] = serde_json::json!(std::process::id());
                    r.info = Some(info);
                    r
                }
                Ok(Request::GetState) => match main_side.get_state() {
                    Ok(d) => {
                        use base64::Engine;
                        Reply { ok: true, state_b64: Some(base64::engine::general_purpose::STANDARD.encode(d)), ..Default::default() }
                    }
                    Err(e) => Reply::err(e),
                },
                Ok(Request::SetState { state_b64 }) => {
                    use base64::Engine;
                    match base64::engine::general_purpose::STANDARD.decode(state_b64) {
                        Ok(d) => match main_side.set_state(&d) {
                            Ok(()) => Reply::ok(),
                            Err(e) => Reply::err(e),
                        },
                        Err(e) => Reply::err(e),
                    }
                }
                Ok(Request::OpenGui) => match main_side.open_gui(&rl) {
                    Ok(v) => Reply { ok: true, info: Some(v), ..Default::default() },
                    Err(e) => Reply::err(e),
                },
                Ok(Request::CloseGui) => {
                    main_side.close_gui();
                    Reply::ok()
                }
                Ok(Request::Quit) => {
                    let _ = writeln!(writer, "{}", serde_json::to_string(&Reply::ok()).unwrap());
                    shm.header().shutdown.store(1, Ordering::Release);
                    futex_wake(&shm.header().req);
                    let _ = audio_join.join();
                    std::process::exit(0);
                }
            };
            let _ = writeln!(writer, "{}", serde_json::to_string(&reply).unwrap());
        }
    }
}

/// Hilfsfunktion für beide Formate: Ereignisse aus dem Speicherblock lesen.
pub fn events(h: &Header) -> &[Ev] {
    let n = (h.n_events.load(Ordering::Acquire) as usize).min(osynth_ipc::MAX_EVENTS);
    &h.events[..n]
}
