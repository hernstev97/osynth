//! Fester Echtzeit-Thread-Pool für parallele Kanal-Verarbeitung in einer DAG-Ebene.
//!
//! Eigenschaften:
//! * Strikt **Zero-Alloc** bei [`DspPool::ausfuehren`] (kein Heap, keine Locks, keine Condvars).
//! * Der aufrufende Audio-Thread arbeitet selbst als Worker 0 mit (kein Leerlauf, kein Hängen).
//! * 100 % ABA-frei über atomares `(generation: u32, verbleibend: u32)`-Paket in `AtomicU64`.
//! * Kurzes adaptives Spin-Warten (~60 µs nach einem Job für aufeinanderfolgende DAG-Ebenen),
//!   danach `FUTEX_WAIT_PRIVATE` (0 % Leerlauf-CPU).
//! * Jeder Worker setzt `SCHED_FIFO` (geklemmt auf `RLIMIT_RTPRIO`, ignoriert `EPERM`) und hält
//!   während jedes Jobs [`osynth_geraete::bausteine::denormal::Schutz::an`] (FTZ/DAZ).
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::thread::JoinHandle;

/// Spin-Dauer (ns) der Worker nach erledigter Arbeit, bevor sie in `FUTEX_WAIT` gehen.
/// Überbrückt die kurze sequentielle Mischphase (~20–40 µs) zwischen zwei DAG-Ebenen desselben Blocks.
const WORKER_SPIN_NS: u64 = 60_000;

/// Maximale Anzahl zusätzlicher DSP-Worker-Threads (zusammen mit Audio-Thread bis zu 8 Threads).
const MAX_WORKER: usize = 7;

#[repr(C, align(64))]
struct PoolZustand {
    // --- Cache-Zeile 1: Veröffentlichungs- & Futex-Steuerung ---
    /// `(generation << 32) | verbleibend` (0 im unteren Wort = kein offener Auftrag)
    gen_rem: AtomicU64,
    /// Futex-Wort (untere 32 Bit der Generation)
    gen_futex: AtomicU32,
    /// Anzahl Worker, die gerade in `futex_wait_private` schlafen (oder eintreten)
    schlafend: AtomicU32,
    /// Beenden-Signal für `Drop`
    beenden: AtomicBool,
    _pad1: [u8; 47],

    // --- Cache-Zeile 2: Unveränderliche Auftragsdaten während eines offenen Batches ---
    job_total: AtomicUsize,
    job_fn: AtomicPtr<()>,
    job_ctx: AtomicPtr<()>,
    _pad2: [u8; 40],

    // --- Cache-Zeile 3: Abschlusszähler ---
    erledigt: AtomicUsize,
    _pad3: [u8; 56],
}

impl PoolZustand {
    fn neu() -> Self {
        PoolZustand {
            gen_rem: AtomicU64::new(0),
            gen_futex: AtomicU32::new(0),
            schlafend: AtomicU32::new(0),
            beenden: AtomicBool::new(false),
            _pad1: [0; 47],
            job_total: AtomicUsize::new(0),
            job_fn: AtomicPtr::new(std::ptr::null_mut()),
            job_ctx: AtomicPtr::new(std::ptr::null_mut()),
            _pad2: [0; 40],
            erledigt: AtomicUsize::new(0),
            _pad3: [0; 56],
        }
    }

    /// Beansprucht und bearbeitet so viele Jobs des laufenden Batches wie verfügbar.
    /// Liefert `true`, wenn mindestens ein Job bearbeitet wurde.
    #[inline]
    fn mitarbeiten(&self) -> bool {
        let mut getan = false;
        loop {
            let cur = self.gen_rem.load(Ordering::Acquire);
            let rem = (cur & 0xFFFF_FFFF) as usize;
            if rem == 0 {
                return getan;
            }
            if self
                .gen_rem
                .compare_exchange_weak(cur, cur - 1, Ordering::Acquire, Ordering::Relaxed)
                .is_ok()
            {
                // Nach erfolgreichem Acquire-CAS mit `rem >= 1` ist garantiert:
                // 1. `job_total`, `job_fn` und `job_ctx` sind vollständig veröffentlicht und live.
                // 2. Der Aufrufer wartet auf `erledigt == job_total`, bevor `ausfuehren` zurückkehrt.
                let total = self.job_total.load(Ordering::Relaxed);
                let idx = total - rem;
                let fn_ptr = self.job_fn.load(Ordering::Relaxed);
                let ctx_ptr = self.job_ctx.load(Ordering::Relaxed) as *const ();
                // SAFETY: `fn_ptr` wurde in `ausfuehren` aus `trampolin::<F>` gecastet.
                let f: fn(*const (), usize) = unsafe { std::mem::transmute(fn_ptr) };
                f(ctx_ptr, idx);
                self.erledigt.fetch_add(1, Ordering::AcqRel);
                getan = true;
            }
        }
    }
}

#[inline]
fn futex_wake_private(word: &AtomicU32, anzahl: i32) {
    unsafe {
        libc::syscall(
            libc::SYS_futex,
            word as *const AtomicU32,
            libc::FUTEX_WAKE | libc::FUTEX_PRIVATE_FLAG,
            anzahl,
            0usize,
            0usize,
            0u32,
        );
    }
}

#[inline]
fn futex_wait_private(word: &AtomicU32, erwartet: u32) {
    unsafe {
        libc::syscall(
            libc::SYS_futex,
            word as *const AtomicU32,
            libc::FUTEX_WAIT | libc::FUTEX_PRIVATE_FLAG,
            erwartet,
            0usize,
            0usize,
            0u32,
        );
    }
}

/// Setzt `SCHED_FIFO` geklemmt an `RLIMIT_RTPRIO` (ignoriert fehlende Berechtigung lautlos).
fn rt_prio_setzen(ziel: i32) {
    let mut lim = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    if unsafe { libc::getrlimit(libc::RLIMIT_RTPRIO, &mut lim) } == 0 && lim.rlim_cur > 0 {
        let prio = ziel.clamp(1, lim.rlim_cur.min(99) as i32);
        let param = libc::sched_param { sched_priority: prio };
        unsafe {
            let _ = libc::pthread_setschedparam(libc::pthread_self(), libc::SCHED_FIFO, &param);
        }
    }
}

fn worker_schleife(st: Arc<PoolZustand>) {
    rt_prio_setzen(75);
    let _denorm = osynth_geraete::bausteine::denormal::Schutz::an();
    let mut spin_bis = 0u64;
    loop {
        if st.mitarbeiten() {
            spin_bis = osynth_ipc::now_ns().saturating_add(WORKER_SPIN_NS);
            continue;
        }
        if st.beenden.load(Ordering::Acquire) {
            return;
        }
        if spin_bis != 0 && osynth_ipc::now_ns() < spin_bis {
            std::hint::spin_loop();
            continue;
        }
        spin_bis = 0;
        // Dekker-Protokoll gegen verlorene Wakeups:
        // erst `schlafend` erhöhen (SeqCst), dann `gen_rem` und `beenden` neu prüfen.
        let erwartete_gen = st.gen_futex.load(Ordering::SeqCst);
        st.schlafend.fetch_add(1, Ordering::SeqCst);
        let offen = (st.gen_rem.load(Ordering::SeqCst) & 0xFFFF_FFFF) != 0;
        let neu_gen = st.gen_futex.load(Ordering::SeqCst) != erwartete_gen;
        let stop = st.beenden.load(Ordering::SeqCst);
        if !offen && !neu_gen && !stop {
            futex_wait_private(&st.gen_futex, erwartete_gen);
        }
        st.schlafend.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Fester Echtzeit-Worker-Pool eines [`crate::kern::Kern`].
pub(crate) struct DspPool {
    zustand: Arc<PoolZustand>,
    n_worker: usize,
    worker: Vec<JoinHandle<()>>,
}

impl DspPool {
    /// Legt den Pool mit passender Worker-Anzahl an (`OSYNTH_DSP_THREADS` erlaubt gezieltes
    /// Überschreiben für Benchmarks/Diagnose, `1` = nur Audio-Thread ohne Worker).
    pub fn neu() -> Self {
        let gesamt = std::env::var("OSYNTH_DSP_THREADS")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or_else(|| std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1));
        let n_worker = gesamt.saturating_sub(1).min(MAX_WORKER);
        let zustand = Arc::new(PoolZustand::neu());
        let mut worker = Vec::with_capacity(n_worker);
        for idx in 0..n_worker {
            let st = zustand.clone();
            if let Ok(h) = std::thread::Builder::new()
                .name(format!("osynth-dsp-{}", idx + 1))
                .spawn(move || worker_schleife(st))
            {
                worker.push(h);
            }
        }
        let n_worker = worker.len();
        DspPool { zustand, n_worker, worker }
    }

    /// Pool ohne Hintergrund-Threads (für kleine Offline-Graphen wie beschnittene Stems).
    pub fn ohne_worker() -> Self {
        DspPool { zustand: Arc::new(PoolZustand::neu()), n_worker: 0, worker: Vec::new() }
    }

    #[inline]
    pub fn verfuegbar(&self) -> bool {
        self.n_worker > 0
    }

    /// Führt `f(0..anzahl)` parallel über Worker-Pool und aufrufenden Audio-Thread aus.
    /// Strikt Zero-Alloc, wartet erst nach Abschluss aller `anzahl` Jobs zurück.
    #[inline]
    pub fn ausfuehren<F>(&self, anzahl: usize, f: F)
    where
        F: Fn(usize) + Sync,
    {
        if anzahl == 0 {
            return;
        }
        if anzahl < 2 || self.n_worker == 0 || anzahl >= u32::MAX as usize {
            for i in 0..anzahl {
                f(i);
            }
            return;
        }
        fn trampolin<F: Fn(usize) + Sync>(ctx: *const (), idx: usize) {
            // SAFETY: `ctx` zeigt auf das Stack-`f` in `ausfuehren`, das bis nach der
            // Abschlussbarriere (`erledigt == anzahl`) gültig bleibt.
            let f = unsafe { &*(ctx as *const F) };
            f(idx);
        }

        let st = &*self.zustand;
        st.job_fn.store(trampolin::<F> as *const () as *mut (), Ordering::Relaxed);
        st.job_ctx.store(&f as *const F as *mut (), Ordering::Relaxed);
        st.job_total.store(anzahl, Ordering::Relaxed);
        st.erledigt.store(0, Ordering::Relaxed);

        let neue_gen = st.gen_futex.load(Ordering::Relaxed).wrapping_add(1);
        let paket = ((neue_gen as u64) << 32) | (anzahl as u64);
        st.gen_rem.store(paket, Ordering::SeqCst);
        st.gen_futex.store(neue_gen, Ordering::SeqCst);

        // Nur wecken, wenn Worker schlafen – und höchstens so viele wie nötig (`anzahl - 1`)
        if st.schlafend.load(Ordering::SeqCst) > 0 {
            let wecken = (anzahl - 1).min(self.n_worker) as i32;
            futex_wake_private(&st.gen_futex, wecken);
        }

        // Audio-Thread arbeitet selbst als Worker 0 mit
        let _ = st.mitarbeiten();

        // Abschlussbarriere (Acquire macht alle Schreibzugriffe der Worker sichtbar)
        while st.erledigt.load(Ordering::Acquire) < anzahl {
            std::hint::spin_loop();
        }
    }
}

impl Drop for DspPool {
    fn drop(&mut self) {
        self.zustand.beenden.store(true, Ordering::SeqCst);
        self.zustand.gen_futex.fetch_add(1, Ordering::SeqCst);
        futex_wake_private(&self.zustand.gen_futex, i32::MAX);
        for h in self.worker.drain(..) {
            let _ = h.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_arbeitet_alle_jobs_exakt_einmal_ab() {
        let pool = DspPool::neu();
        for runde in 0..64 {
            let n = (runde % 37) + 1;
            let zaehler: Vec<AtomicU32> = (0..n).map(|_| AtomicU32::new(0)).collect();
            pool.ausfuehren(n, |i| {
                zaehler[i].fetch_add(1, Ordering::Relaxed);
            });
            for (i, z) in zaehler.iter().enumerate() {
                assert_eq!(z.load(Ordering::Relaxed), 1, "Runde {runde}, Index {i}");
            }
        }
    }
}
