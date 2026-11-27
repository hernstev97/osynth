//! Gemeinsamer Speicher (memfd + mmap) zwischen Engine und Plugin-Prozess.
//!
//! Ablauf pro Audio-Block (synchron, ohne zusätzliche Latenz):
//! 1. Engine schreibt Eingangsaudio und MIDI in den Block, erhöht `req` und weckt den Worker (FUTEX_WAKE).
//! 2. Worker rechnet das Plugin und setzt `done = req`, weckt die Engine.
//! 3. Engine wartet mit Frist (kurz aktiv, dann FUTEX_WAIT mit Timeout). Läuft die Frist ab
//!    oder ist der Prozess tot, wird der Block ohne dieses Plugin gespielt.
//!
//! Alles hier ist frei von Speicherreservierung und Sperren, also im Audio-Thread erlaubt.
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

pub const MAGIC: u32 = 0x4F53_594E; // "OSYN"
pub const MAX_FRAMES: usize = 4096;
pub const CHANNELS: usize = 2;
pub const MAX_EVENTS: usize = 256;

/// Ein Ereignis für das Plugin: MIDI (status/d1/d2) oder Parameteränderung.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Ev {
    pub offset: u32,
    /// 0 = MIDI, 1 = Parameter (id, value)
    pub kind: u32,
    pub status: u8,
    pub d1: u8,
    pub d2: u8,
    pub _pad: u8,
    pub param_id: u32,
    pub value: f64,
}

/// Transportzustand am Anfang des Blocks.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Transport {
    /// 1 = spielt
    pub playing: u32,
    /// 1 = nimmt auf
    pub recording: u32,
    /// 1 = Loop aktiv
    pub looping: u32,
    pub ts_num: u32,
    pub ts_den: u32,
    pub _pad: u32,
    pub tempo: f64,
    /// Position in Schlägen (Viertelnoten) ab Songanfang
    pub song_pos_beats: f64,
    /// Anfang des aktuellen Takts in Schlägen
    pub bar_start_beats: f64,
    pub loop_start_beats: f64,
    pub loop_end_beats: f64,
    /// Position in Samples ab Songanfang
    pub song_pos_samples: i64,
}

#[repr(C)]
pub struct Header {
    pub magic: u32,
    pub sample_rate: u32,
    pub max_frames: u32,
    /// Futex-Wort, auf das der Worker wartet (Engine erhöht es pro Block).
    pub req: AtomicU32,
    /// Futex-Wort, auf das die Engine wartet (Worker setzt es auf den erledigten `req`).
    pub done: AtomicU32,
    pub nframes: AtomicU32,
    pub n_events: AtomicU32,
    /// 1 = Worker soll beenden
    pub shutdown: AtomicU32,
    /// Rechenzeit des Plugins im letzten Block, in Nanosekunden (vom Worker gemessen)
    pub plugin_ns: AtomicU64,
    /// vom Plugin gemeldete Latenz in Samples
    pub plugin_latency: AtomicU32,
    /// Worker setzt 1, sobald sein Audio-Thread läuft
    pub ready: AtomicU32,
    /// Speicherreservierungen im Audio-Thread des Workers (assert_no_alloc, Zählmodus), kumuliert:
    /// im Host-Code des Workers bzw. im Plugin selbst
    pub host_allocs: AtomicU32,
    pub plugin_allocs: AtomicU32,
    /// Anzahl gerechneter Blöcke
    pub blocks: AtomicU64,
    /// Transport für das Plugin (Tempo-Sync, LFOs, Arpeggiatoren), pro Block von der Engine gesetzt
    pub transport: Transport,
    pub events: [Ev; MAX_EVENTS],
    pub input: [[f32; MAX_FRAMES]; CHANNELS],
    pub output: [[f32; MAX_FRAMES]; CHANNELS],
}

pub struct Shm {
    ptr: *mut Header,
    fd: OwnedFd,
}
unsafe impl Send for Shm {}
unsafe impl Sync for Shm {}

impl Shm {
    /// Legt einen neuen Block an (Engine-Seite).
    pub fn create(name: &str, sample_rate: u32) -> std::io::Result<Self> {
        let cname = std::ffi::CString::new(name).unwrap();
        let fd = unsafe { libc::memfd_create(cname.as_ptr(), libc::MFD_CLOEXEC) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        let size = std::mem::size_of::<Header>();
        if unsafe { libc::ftruncate(fd.as_raw_fd(), size as i64) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let shm = Self::map(fd)?;
        let h = shm.header_mut();
        h.magic = MAGIC;
        h.sample_rate = sample_rate;
        h.max_frames = MAX_FRAMES as u32;
        Ok(shm)
    }

    /// Öffnet einen geerbten Block (Worker-Seite).
    pub fn from_fd(fd: RawFd) -> std::io::Result<Self> {
        let shm = Self::map(unsafe { OwnedFd::from_raw_fd(fd) })?;
        assert_eq!(shm.header().magic, MAGIC, "falscher Speicherblock");
        Ok(shm)
    }

    fn map(fd: OwnedFd) -> std::io::Result<Self> {
        let size = std::mem::size_of::<Header>();
        let p = unsafe {
            libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd.as_raw_fd(), 0)
        };
        if p == libc::MAP_FAILED {
            return Err(std::io::Error::last_os_error());
        }
        // Seiten sofort einlagern und sperren, damit im Audio-Thread kein Page-Fault passiert.
        unsafe {
            let _ = libc::mlock(p, size);
        }
        Ok(Self { ptr: p as *mut Header, fd })
    }

    pub fn raw_fd(&self) -> RawFd {
        self.fd.as_raw_fd()
    }
    pub fn header(&self) -> &Header {
        unsafe { &*self.ptr }
    }
    #[allow(clippy::mut_from_ref)]
    pub fn header_mut(&self) -> &mut Header {
        unsafe { &mut *self.ptr }
    }
}

impl Drop for Shm {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.ptr as *mut _, std::mem::size_of::<Header>()) };
    }
}

// ---- Futex (prozessübergreifend, daher ohne FUTEX_PRIVATE_FLAG) ----

pub fn futex_wake(word: &AtomicU32) {
    unsafe {
        libc::syscall(libc::SYS_futex, word as *const AtomicU32, libc::FUTEX_WAKE, i32::MAX, 0usize, 0usize, 0u32);
    }
}

/// Wartet, solange `*word == expected`, höchstens `timeout`. Kein Speicher, keine Sperre.
pub fn futex_wait(word: &AtomicU32, expected: u32, timeout: Option<Duration>) {
    let ts = timeout.map(|t| libc::timespec { tv_sec: t.as_secs() as _, tv_nsec: t.subsec_nanos() as _ });
    let tsp = ts.as_ref().map(|t| t as *const libc::timespec).unwrap_or(std::ptr::null());
    unsafe {
        libc::syscall(libc::SYS_futex, word as *const AtomicU32, libc::FUTEX_WAIT, expected, tsp, 0usize, 0u32);
    }
}

/// Monotone Uhr in Nanosekunden (vDSO, kein Systemaufruf im Normalfall).
#[inline]
pub fn now_ns() -> u64 {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

/// Ergebnis eines Blocks aus Sicht der Engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    /// Frist abgelaufen: Block ohne Plugin gespielt
    Late,
    /// Worker hängt noch am vorigen Block: gar nicht erst angefragt
    Busy,
}

/// Engine-Seite, Schritt 1: Block anstoßen (ohne zu warten). Gibt (Sequenz, Startzeit) zurück,
/// oder None, wenn der Worker noch am vorigen Block hängt.
pub fn engine_send(h: &Header, nframes: u32) -> Option<(u32, u64)> {
    let prev = h.req.load(Ordering::Acquire);
    if h.done.load(Ordering::Acquire) != prev {
        return None;
    }
    let seq = prev.wrapping_add(1);
    h.nframes.store(nframes, Ordering::Relaxed);
    let t0 = now_ns();
    h.req.store(seq, Ordering::Release);
    futex_wake(&h.req);
    Some((seq, t0))
}

/// Engine-Seite, Schritt 2: auf das Ergebnis warten, höchstens bis `t0 + deadline_ns`.
pub fn engine_wait(h: &Header, seq: u32, t0: u64, deadline_ns: u64) -> (Outcome, u64) {
    let spin_until = now_ns() + 15_000;
    loop {
        let d = h.done.load(Ordering::Acquire);
        if d == seq {
            return (Outcome::Ok, now_ns() - t0);
        }
        let now = now_ns();
        if now >= t0 + deadline_ns {
            return (Outcome::Late, now - t0);
        }
        if now < spin_until {
            std::hint::spin_loop();
            continue;
        }
        futex_wait(&h.done, d, Some(Duration::from_nanos(t0 + deadline_ns - now)));
    }
}

/// Engine-Seite: einen Block anfragen und mit Frist auf das Ergebnis warten.
/// `deadline_ns` ist die maximale Wartezeit. Gibt die Wartezeit (Rundlauf) in ns zurück.
pub fn engine_roundtrip(h: &Header, nframes: u32, deadline_ns: u64) -> (Outcome, u64) {
    let prev = h.req.load(Ordering::Acquire);
    if h.done.load(Ordering::Acquire) != prev {
        return (Outcome::Busy, 0);
    }
    let seq = prev.wrapping_add(1);
    h.nframes.store(nframes, Ordering::Relaxed);
    let t0 = now_ns();
    h.req.store(seq, Ordering::Release);
    futex_wake(&h.req);
    // kurz aktiv warten (spart den Schlaf/Aufwach-Weg bei schnellen Plugins)
    let spin_until = t0 + 15_000;
    loop {
        let d = h.done.load(Ordering::Acquire);
        if d == seq {
            return (Outcome::Ok, now_ns() - t0);
        }
        let now = now_ns();
        if now >= t0 + deadline_ns {
            return (Outcome::Late, now - t0);
        }
        if now < spin_until {
            std::hint::spin_loop();
            continue;
        }
        futex_wait(&h.done, d, Some(Duration::from_nanos(t0 + deadline_ns - now)));
    }
}

// ---- Steuerkanal (nicht Echtzeit): JSON-Zeilen über Unix-Socket ----

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Request {
    Info,
    GetState,
    SetState { state_b64: String },
    OpenGui,
    CloseGui,
    Quit,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Default)]
pub struct Reply {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_b64: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub info: Option<serde_json::Value>,
}

impl Reply {
    pub fn ok() -> Self {
        Self { ok: true, ..Default::default() }
    }
    pub fn err(e: impl ToString) -> Self {
        Self { ok: false, error: Some(e.to_string()), ..Default::default() }
    }
}
