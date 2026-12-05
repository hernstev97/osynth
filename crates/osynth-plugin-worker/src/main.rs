//! OSYNTH Plugin-Prozess.
//!
//! Aufruf (von der Engine): `osynth-plugin-worker <clap|vst3|echo> <pfad> [plugin-id]`
//! Geerbte Dateideskriptoren: 3 = gemeinsamer Speicher (memfd), 4 = Steuer-Socket.
//! `plugin-id` ist bei CLAP die Plugin-ID, bei VST3 die Klassen-ID (32 Hex-Zeichen).
//!
//! Suche: `osynth-plugin-worker scan <clap|vst3> <pfad>` lädt das Bundle, liest die
//! enthaltenen Plugins aus und schreibt eine Zeile `OSYNTH-SCAN {json}` auf stdout.
//! Ein eigener Prozess, damit ein abstürzendes Plugin die Suche nicht mitreißt.
//!
//! Hauptthread: Steuerbefehle (Zustand holen/setzen, Fenster öffnen) und die Ereignisschleife
//! für Plugin-Fenster (X11 über XWayland, Timer und Dateideskriptoren des Plugins).
//! Audio-Thread: wartet per Futex auf einen Block, rechnet das Plugin, meldet fertig.
mod clap_host;
mod clap_regler;
mod runloop;
mod scan;
mod vst3_host;
mod x11win;

use osynth_ipc::{Ev, Header, OutEv, Reply, Request, Shm, futex_wake, now_ns, worker_notify_done, worker_wait_req};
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
    fn process(&mut self, h: &Header, nframes: usize);
    /// Parameter-Abgleich ohne Audio (CLAP `params.flush`), im Audio-Thread zwischen zwei Blöcken
    fn flush(&mut self, _h: &Header) {}
    /// Seit einer Weile kommen keine Blöcke (CLAP: `stop_processing`). Das Plugin meldet
    /// Änderungen aus dem Fenster dann über `request_flush` statt über `process`.
    fn schlafen(&mut self) {}
    /// Erster Block nach dem Schlafen (CLAP: `start_processing`)
    fn wecken(&mut self) {}
    /// Zwischen den Blöcken und vor jedem Block: Übergaben mit dem Hauptthread
    /// (CLAP-Neuaktivierung). Echtzeitfest.
    fn pflege(&mut self, _h: &Header) {}
}

/// so lange ohne Block, dann schläft der Plugin-Audio-Thread
const SCHLAF_NACH_NS: u64 = 200_000_000;
/// beim Schlafen so oft `params.flush`
const FLUSH_ALLE_NS: u64 = 50_000_000;

static SHM: std::sync::OnceLock<&'static Shm> = std::sync::OnceLock::new();
static MELDE_SPERRE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Der gemeinsame Speicherblock (im Scan-Modus `None`).
pub fn header() -> Option<&'static Header> {
    SHM.get().map(|s| s.header())
}

/// Der gemeinsame Speicherblock selbst (Kanal-Vorrat der Neben-Busse).
pub fn shm() -> Option<&'static Shm> {
    SHM.get().copied()
}

/// Neben-Busse des Plugins in den Speicherblock schreiben (beim Laden, vor `ready`).
/// `ein`/`aus` = Kanalzahl je Neben-Eingang bzw. -Ausgang in Plugin-Reihenfolge.
pub fn neben_melden(ein: &[u32], aus: &[u32]) {
    if let Some(s) = shm() {
        s.neben_beschreiben(ein, aus);
        log(&format!("Neben-Eingänge {ein:?}, Neben-Ausgänge {aus:?} (Vorrat {} Kanäle)", s.header().neben_vorrat));
    }
}

/// Zeiger auf Kanal `c` des Neben-Eingangs `bus` für diesen Block, falls die Engine ihn gefüllt
/// hat und er im Vorrat liegt; sonst `None` (das Plugin bekommt Stille). Echtzeitfest.
pub fn neben_ein_kanal(h: &Header, bus: usize, c: usize) -> Option<*mut f32> {
    if bus >= 32 {
        return None;
    }
    let d = h.neben_ein_bus(bus)?;
    if h.neben_ein_gefuellt.load(Ordering::Acquire) & (1 << bus) == 0 {
        return None;
    }
    if c as u32 >= d.im_vorrat {
        return None;
    }
    let idx = (d.erster as usize).checked_add(c)?;
    shm()?.neben_kanal(idx).map(|k| k.as_mut_ptr())
}

/// Zeiger auf Kanal `c` des Neben-Ausgangs `bus` im Vorrat (Multi-Out, OSY-34); sonst `None`.
pub fn neben_aus_kanal(h: &Header, bus: usize, c: usize) -> Option<*mut f32> {
    let d = h.neben_aus_bus(bus)?;
    if c as u32 >= d.im_vorrat {
        return None;
    }
    let idx = (d.erster as usize).checked_add(c)?;
    shm()?.neben_kanal(idx).map(|k| k.as_mut_ptr())
}

/// Rückmeldung aus dem Hauptthread (oder einem anderen Nicht-Audio-Thread) an den Host.
/// Mehrere Schreiber sind möglich (manche Plugins melden aus eigenen Threads), daher die Sperre.
pub fn melde(art: u32, id: u32, wert: f64) {
    if let Some(h) = header() {
        let _g = MELDE_SPERRE.lock().unwrap_or_else(|e| e.into_inner());
        h.ring_main.push(OutEv { art, id, wert });
        if matches!(art, osynth_ipc::OUT_PARAM | osynth_ipc::OUT_ZUSTAND | osynth_ipc::OUT_GESTE_ENDE) {
            h.param_seq.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Rückmeldung aus dem Audio-Thread (einziger Schreiber von `ring_rt`). Echtzeitfest.
pub fn melde_rt(h: &Header, art: u32, id: u32, wert: f64) {
    h.ring_rt.push(OutEv { art, id, wert });
    if art == osynth_ipc::OUT_PARAM {
        h.param_seq.fetch_add(1, Ordering::Relaxed);
    }
}

/// Teil des Plugins, der im Hauptthread lebt.
pub trait MainSide {
    fn info(&mut self) -> serde_json::Value;
    fn get_state(&mut self) -> Result<Vec<u8>, String>;
    fn set_state(&mut self, data: &[u8]) -> Result<(), String>;
    /// Fenster schwebend öffnen. `scale` = Skalierungsfaktor des Monitors (0 = keiner),
    /// `title` = Fenstertitel. Ist es schon offen, nach vorn holen.
    fn open_window(&mut self, rl: &runloop::RunLoopRef, scale: f64, title: &str) -> Result<serde_json::Value, String>;
    fn open_gui(&mut self, rl: &runloop::RunLoopRef) -> Result<serde_json::Value, String> {
        let scale: f64 = std::env::var("OSYNTH_PLUGIN_SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let title = format!("OSYNTH · {} · eigener Plugin-Prozess {} (X11 über XWayland)", self.info()["name"].as_str().unwrap_or("Plugin"), std::process::id());
        self.open_window(rl, scale, &title)
    }
    fn close_gui(&mut self) {}
    /// Parameterliste: id, name, value (normiert), default, text, steps, automatable
    fn params(&mut self) -> Vec<serde_json::Value> {
        Vec::new()
    }
    /// Anzeige für den normierten Wert `value` (0…1), ohne den Parameter zu ändern
    fn param_text(&mut self, _id: u32, _value: f64) -> Result<String, String> {
        Err("keine Parameter".into())
    }
    /// Anzeigetext in einen normierten Wert umrechnen, ohne den Parameter zu ändern
    fn param_value(&mut self, _id: u32, _text: &str) -> Result<f64, String> {
        Err("keine Parameter".into())
    }
    /// Neu aktivieren anstoßen (wie CLAP `request_restart`); erledigt sich in `idle`
    fn reactivate(&mut self) -> Result<(), String> {
        Err("nur für CLAP".into())
    }
    /// regelmäßig im Hauptthread (z. B. CLAP on_main_thread)
    fn idle(&mut self) {}
    /// X11-Ereignis des eigenen Fensters
    fn x11_event(&mut self) {}
}

pub fn log(msg: &str) {
    eprintln!("[worker {}] {}", std::process::id(), msg);
}

fn set_realtime(ziel_prio: i32) -> (bool, i32) {
    let mut lim = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    let prio = if unsafe { libc::getrlimit(libc::RLIMIT_RTPRIO, &mut lim) } == 0 && lim.rlim_cur > 0 {
        let max_p = (lim.rlim_cur.min(99)) as i32;
        ziel_prio.clamp(1, max_p)
    } else {
        ziel_prio.clamp(1, 99)
    };
    let p = libc::sched_param { sched_priority: prio };
    (unsafe { libc::pthread_setschedparam(libc::pthread_self(), libc::SCHED_FIFO, &p) == 0 }, prio)
}

/// FTZ/DAZ-Schutz für den Plugin-Audio-Thread (wie `osynth-geraete::bausteine::denormal::Schutz`).
struct DenormalSchutz {
    #[cfg(target_arch = "x86_64")]
    alt: u32,
}

impl DenormalSchutz {
    fn an() -> Self {
        #[cfg(target_arch = "x86_64")]
        unsafe {
            let mut alt = 0u32;
            std::arch::asm!("stmxcsr [{}]", in(reg) &mut alt, options(nostack, preserves_flags));
            // Bit 15 = FTZ, Bit 6 = DAZ
            let neu = alt | 0x8040;
            std::arch::asm!("ldmxcsr [{}]", in(reg) &neu, options(nostack, preserves_flags));
            Self { alt }
        }
        #[cfg(not(target_arch = "x86_64"))]
        Self {}
    }
}

impl Drop for DenormalSchutz {
    fn drop(&mut self) {
        #[cfg(target_arch = "x86_64")]
        unsafe {
            std::arch::asm!("ldmxcsr [{}]", in(reg) &self.alt, options(nostack, preserves_flags));
        }
    }
}

/// Durchreichen ohne Plugin, optional mit künstlicher Last, für die reine IPC-Messung.
struct Echo {
    load_ns: u64,
}
impl AudioProc for Echo {
    fn process(&mut self, h: &Header, n: usize) {
        let t0 = now_ns();
        unsafe { h.copy_input_to_output(n) };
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
    fn open_window(&mut self, _: &runloop::RunLoopRef, _: f64, _: &str) -> Result<serde_json::Value, String> {
        Err("kein Fenster".into())
    }
}

/// Echtzeit-Abschnitt unter assert_no_alloc: Reservierungen außerhalb der Plugin-Aufrufe
/// (`count_plugin_allocs`) zählen als Fehler im Host-Code.
fn rt_abschnitt(h: &Header, f: impl FnOnce(&Header)) {
    let before = assert_no_alloc::violation_count();
    let plugin_before = h.plugin_allocs.load(Ordering::Relaxed);
    assert_no_alloc::assert_no_alloc(|| f(h));
    let total = assert_no_alloc::violation_count() - before;
    let in_plugin = h.plugin_allocs.load(Ordering::Relaxed) - plugin_before;
    if total > in_plugin {
        h.host_allocs.fetch_add(total - in_plugin, Ordering::Relaxed);
    }
}

fn audio_thread(shm: &'static Shm, mut proc_: Box<dyn AudioProc>) {
    let _denormal = DenormalSchutz::an();
    let (rt, prio) = set_realtime(80);
    log(&format!("Audio-Thread gestartet, SCHED_FIFO {prio}: {}", if rt { "ja" } else { "nein" }));
    proc_.start();
    let h = shm.header();
    let mut last = h.req.load(Ordering::Acquire);
    // erledigte Blöcke vor unserem Start gelten als erledigt; erst danach „bereit“ melden,
    // damit kein Block zwischen beiden Schritten verloren geht
    h.done.store(last, Ordering::Release);
    h.ready.store(1, Ordering::Release);
    let mut letzter_block = now_ns();
    let mut letzter_flush = 0u64;
    let mut schlaeft = false;
    loop {
        let mut cur = h.req.load(Ordering::Acquire);
        while cur == last {
            if h.shutdown.load(Ordering::Acquire) != 0 {
                return;
            }
            rt_abschnitt(h, |h| proc_.pflege(h));
            if !schlaeft && now_ns() - letzter_block > SCHLAF_NACH_NS {
                schlaeft = true;
                rt_abschnitt(h, |_| proc_.schlafen());
            }
            // Schläft das Plugin, gleichen wir regelmäßig selbst ab: manche Plugins (DPF) melden
            // Fenster-Änderungen nicht per request_flush, sondern warten auf process/flush.
            let flush_faellig = schlaeft && now_ns() - letzter_flush > FLUSH_ALLE_NS;
            if h.flush_req.swap(0, Ordering::AcqRel) != 0 || flush_faellig {
                letzter_flush = now_ns();
                rt_abschnitt(h, |h| proc_.flush(h));
            }
            cur = worker_wait_req(h, last, std::time::Duration::from_millis(if schlaeft { 50 } else { 200 }));
        }
        // ein Block ersetzt den Abgleich (CLAP: process gleicht Parameter in beide Richtungen ab)
        h.flush_req.store(0, Ordering::Relaxed);
        rt_abschnitt(h, |h| proc_.pflege(h));
        if schlaeft {
            schlaeft = false;
            rt_abschnitt(h, |_| proc_.wecken());
        }
        let n = (h.nframes.load(Ordering::Relaxed) as usize).min(osynth_ipc::MAX_FRAMES);
        let t0 = now_ns();
        // Weckzeit (OSY-90): vom Anstoßen der Engine bis hier
        h.wach_ns.store(t0.saturating_sub(h.send_ns.load(Ordering::Relaxed)), Ordering::Relaxed);
        rt_abschnitt(h, |h| proc_.process(h, n));
        letzter_block = now_ns();
        h.plugin_ns.store(letzter_block - t0, Ordering::Relaxed);
        h.blocks.fetch_add(1, Ordering::Relaxed);
        last = cur;
        worker_notify_done(h, cur);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("scan") {
        scan::main(args.get(2).map(|s| s.as_str()).unwrap_or(""), args.get(3).map(|s| s.as_str()).unwrap_or(""));
    }
    let format = args.get(1).cloned().unwrap_or_default();
    let path = args.get(2).cloned().unwrap_or_default();
    let plugin_id = args.get(3).cloned();

    // FD_CLOEXEC sofort nach Übernahme auf FD 3 (SHM) und FD 4 (Steuer-Socket) setzen,
    // damit Kindprozesse (z. B. yabridge/Wine oder Hilfsprogramme eines Plugins) weder SHM noch
    // Steuer-Socket erben und bei einem Worker-Absturz offenhalten können.
    unsafe {
        libc::fcntl(3, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(4, libc::F_SETFD, libc::FD_CLOEXEC);
    }
    let shm = match Shm::from_fd(3) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[worker {}] {e}", std::process::id());
            std::process::exit(osynth_ipc::EXIT_LAYOUT);
        }
    };
    let shm: &'static Shm = Box::leak(Box::new(shm));
    let _ = SHM.set(shm);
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
        "vst3" => match vst3_host::load(&path, plugin_id.as_deref(), sr, rl.clone()) {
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
    // Anfragen kommen zeilenweise; eine große Anfrage (SetState mit vielen MB) kann in mehreren
    // Stücken ankommen. Was schon da ist, bleibt im Puffer, bis die Zeile vollständig ist.
    let mut line: Vec<u8> = Vec::new();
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
            match reader.read_until(b'\n', &mut line) {
                Ok(0) => {
                    log("Engine weg, beende");
                    shm.header().shutdown.store(1, Ordering::Release);
                    futex_wake(&shm.header().req);
                    let _ = audio_join.join();
                    std::process::exit(0);
                }
                Ok(_) if line.last() != Some(&b'\n') => continue,
                Ok(_) => {}
                // Rest der Zeile kommt später; Puffer behalten
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    log(&format!("Steuerkanal: {e}"));
                    std::process::exit(1);
                }
            }
            let anfrage = serde_json::from_slice::<Request>(line.trim_ascii());
            line.clear();
            let reply = match anfrage {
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
                Ok(Request::OpenWindow { scale, title, above }) => match {
                    x11win::UEBER_ALLEM.store(above, Ordering::Relaxed);
                    main_side.open_window(&rl, scale, &title)
                } {
                    Ok(v) => Reply { ok: true, info: Some(v), ..Default::default() },
                    Err(e) => Reply::err(e),
                },
                Ok(Request::Params) => {
                    let mut r = Reply::ok();
                    r.info = Some(serde_json::json!({ "params": main_side.params() }));
                    r
                }
                Ok(Request::Reactivate) => match main_side.reactivate() {
                    Ok(()) => Reply::ok(),
                    Err(e) => Reply::err(e),
                },
                Ok(Request::ParamText { id, value }) => match main_side.param_text(id, value) {
                    Ok(t) => Reply { ok: true, info: Some(serde_json::json!({ "text": t })), ..Default::default() },
                    Err(e) => Reply::err(e),
                },
                Ok(Request::ParamValue { id, text }) => match main_side.param_value(id, &text) {
                    Ok(v) => Reply { ok: true, info: Some(serde_json::json!({ "value": v })), ..Default::default() },
                    Err(e) => Reply::err(e),
                },
                Ok(Request::CloseGui) => {
                    main_side.close_gui();
                    Reply::ok()
                }
                Ok(Request::Quit) => {
                    antworten(&mut writer, &Reply::ok());
                    shm.header().shutdown.store(1, Ordering::Release);
                    futex_wake(&shm.header().req);
                    let _ = audio_join.join();
                    std::process::exit(0);
                }
            };
            antworten(&mut writer, &reply);
        }
    }
}

/// Antwort vollständig schreiben. Der Socket ist zum Lesen nicht blockierend; große Antworten
/// (Serum: tausende Parameter, Zustände) passen nicht in den Socket-Puffer, daher blockierend schreiben.
fn antworten(w: &mut UnixStream, r: &Reply) {
    let _ = w.set_nonblocking(false);
    let _ = writeln!(w, "{}", serde_json::to_string(r).unwrap());
    let _ = w.flush();
    let _ = w.set_nonblocking(true);
}

/// Hilfsfunktion für beide Formate: Ereignisse aus dem Speicherblock lesen, stabil nach
/// Sample-Offset sortiert und auf den Block begrenzt (Plugins verlangen aufsteigende Zeiten).
/// Ohne Reservierung: sortiert in den vom Aufrufer gehaltenen Puffer.
pub fn events_sorted<'a>(h: &Header, n: usize, buf: &'a mut [Ev; osynth_ipc::MAX_EVENTS]) -> &'a [Ev] {
    let k = (h.n_events.load(Ordering::Acquire) as usize).min(osynth_ipc::MAX_EVENTS);
    let last = n.saturating_sub(1) as u32;
    for i in 0..k {
        let mut e = unsafe { h.event(i) };
        e.offset = e.offset.min(last);
        // Einfügen (stabil): bei wenigen Ereignissen pro Block schneller als alles andere
        let mut j = i;
        while j > 0 && buf[j - 1].offset > e.offset {
            buf[j] = buf[j - 1];
            j -= 1;
        }
        buf[j] = e;
    }
    &buf[..k]
}

/// Speicherblock mit Ausgabe nullen (Hauptausgang und alle Neben-Ausgänge, OSY-34). Für beide Formate.
pub fn clear_output(h: &Header, n: usize) {
    unsafe { h.clear_output(n) };
    if let Some(s) = shm() {
        for b in 0..h.neben_aus_anzahl() {
            let Some(d) = h.neben_aus_bus(b) else { break };
            for c in 0..d.im_vorrat as usize {
                if let Some(idx) = (d.erster as usize).checked_add(c)
                    && let Some(k) = s.neben_kanal(idx)
                {
                    k[..n].fill(0.0);
                }
            }
        }
    }
}
