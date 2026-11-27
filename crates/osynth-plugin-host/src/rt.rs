//! Echtzeit-Seite eines Plugin-Platzes. Alles hier darf im Audio-Thread laufen:
//! keine Speicherreservierung, keine Sperre, kein I/O, Warten nur mit Frist.
//!
//! Erste Fassung (Gerüst): ein Platz hält genau einen Speicherblock. Das Umhängen auf
//! einen neuen Block nach einem Neustart (ohne dass der Audio-Thread einen freigegebenen
//! Block anfasst) gehört zum Paket Plugin-Hosting.
use osynth_ipc::{Ev, MAX_EVENTS, MAX_FRAMES, Outcome, Shm, Transport, engine_send, engine_wait};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, Ordering};

/// Ein angestoßener Block, den der Audio-Thread später mit [`PluginPlatz::abholen`] einsammelt.
#[derive(Clone, Copy, Debug)]
pub struct Anfrage {
    seq: u32,
    t0: u64,
    n: u32,
    shm: *const Shm,
}

/// Ein Gerät in einer Geräte-Kette, aus Sicht des Audio-Threads.
pub struct PluginPlatz {
    shm: AtomicPtr<Shm>,
    /// Besitz des aktuellen Blocks (nur der Hauptthread fasst das an)
    _halter: std::sync::Mutex<Option<Arc<Shm>>>,
    lebt: AtomicBool,
    pub umgangen: AtomicBool,
    pub instrument: bool,
    /// gemeldete Latenz in Samples
    pub latenz: AtomicU32,
    pub bloecke_ok: AtomicU64,
    pub bloecke_ohne: AtomicU64,
    /// Rechenzeit des Plugins im letzten Block, ns
    pub rechenzeit_ns: AtomicU64,
}

unsafe impl Send for PluginPlatz {}
unsafe impl Sync for PluginPlatz {}

impl PluginPlatz {
    pub fn neu(instrument: bool) -> Self {
        PluginPlatz {
            shm: AtomicPtr::new(std::ptr::null_mut()),
            _halter: std::sync::Mutex::new(None),
            lebt: AtomicBool::new(false),
            umgangen: AtomicBool::new(false),
            instrument,
            latenz: AtomicU32::new(0),
            bloecke_ok: AtomicU64::new(0),
            bloecke_ohne: AtomicU64::new(0),
            rechenzeit_ns: AtomicU64::new(0),
        }
    }

    /// Hauptthread: Speicherblock eines (neu) gestarteten Prozesses einhängen.
    pub fn einhaengen(&self, shm: Arc<Shm>) {
        let p = Arc::as_ptr(&shm) as *mut Shm;
        self.latenz.store(shm.header().plugin_latency.load(Ordering::Relaxed), Ordering::Relaxed);
        *self._halter.lock().unwrap() = Some(shm);
        self.shm.store(p, Ordering::Release);
        self.lebt.store(true, Ordering::Release);
    }

    /// Hauptthread: Prozess ist tot. Der Audio-Thread spielt ab jetzt ohne Plugin.
    pub fn als_tot_markieren(&self) {
        self.lebt.store(false, Ordering::Release);
    }

    pub fn lebt(&self) -> bool {
        self.lebt.load(Ordering::Acquire)
    }

    /// Audio-Thread: Block anstoßen. `None` = Plugin fehlt in diesem Block
    /// (tot, umgangen oder noch am vorigen Block).
    pub fn anstossen(&self, eingang: [&[f32]; 2], ereignisse: &[Ev], transport: &Transport, n: usize) -> Option<Anfrage> {
        if !self.lebt.load(Ordering::Acquire) || self.umgangen.load(Ordering::Relaxed) {
            return None;
        }
        let p = self.shm.load(Ordering::Acquire);
        if p.is_null() || n > MAX_FRAMES {
            return None;
        }
        let h = unsafe { (*p).header_mut() };
        h.input[0][..n].copy_from_slice(&eingang[0][..n]);
        h.input[1][..n].copy_from_slice(&eingang[1][..n]);
        let ne = ereignisse.len().min(MAX_EVENTS);
        h.events[..ne].copy_from_slice(&ereignisse[..ne]);
        h.n_events.store(ne as u32, Ordering::Release);
        h.transport = *transport;
        let (seq, t0) = engine_send(h, n as u32)?;
        Some(Anfrage { seq, t0, n: n as u32, shm: p })
    }

    /// Audio-Thread: Ergebnis abholen, höchstens bis `t0 + frist_ns`.
    /// `true` = `ausgang` enthält das Plugin-Ergebnis. `false` = nichts geschrieben.
    pub fn abholen(&self, a: Anfrage, ausgang: [&mut [f32]; 2], frist_ns: u64) -> bool {
        let h = unsafe { (*a.shm).header() };
        let (o, _) = engine_wait(h, a.seq, a.t0, frist_ns);
        if o != Outcome::Ok {
            self.bloecke_ohne.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        let n = a.n as usize;
        let [l, r] = ausgang;
        l[..n].copy_from_slice(&h.output[0][..n]);
        r[..n].copy_from_slice(&h.output[1][..n]);
        self.rechenzeit_ns.store(h.plugin_ns.load(Ordering::Relaxed), Ordering::Relaxed);
        self.bloecke_ok.fetch_add(1, Ordering::Relaxed);
        true
    }
}
