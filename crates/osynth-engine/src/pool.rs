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

    // --- Cache-Zeile 3: Abschlusszähler & Panik-Merker ---
    erledigt: AtomicUsize,
    panik: AtomicBool,
    _pad3: [u8; 55],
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
            panik: AtomicBool::new(false),
            _pad3: [0; 55],
        }
    }

    /// Storniert noch unbeanspruchte Jobs des laufenden Batches atomar und zählt sie direkt als
    /// erledigt, damit die Abschlussbarriere nur noch auf bereits laufende Worker wartet.
    #[inline]
    fn rest_stornieren(&self) {
        let mut cur = self.gen_rem.load(Ordering::Acquire);
        loop {
            let rem = (cur & 0xFFFF_FFFF) as usize;
            if rem == 0 {
                return;
            }
            match self.gen_rem.compare_exchange_weak(
                cur,
                cur & !0xFFFF_FFFF,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    self.erledigt.fetch_add(rem, Ordering::AcqRel);
                    return;
                }
                Err(neu) => cur = neu,
            }
        }
    }

    /// Beansprucht und bearbeitet so viele Jobs des laufenden Batches wie verfügbar.
    /// Liefert `true`, wenn mindestens ein Job bearbeitet wurde.
    #[inline]
    fn mitarbeiten<const IST_WORKER: bool>(&self) -> bool {
        struct ErledigtWache<'a>(&'a AtomicUsize);
        impl Drop for ErledigtWache<'_> {
            #[inline]
            fn drop(&mut self) {
                self.0.fetch_add(1, Ordering::AcqRel);
            }
        }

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
                // 2. Der Aufrufer wartet (auch beim Unwind über `AbschlussWache`) auf
                //    `erledigt == job_total`, bevor `ausfuehren` zurückkehrt oder `f` zerstört.
                // 3. `ErledigtWache` erhöht `erledigt` auch bei Panik zuverlässig (kein Deadlock).
                let _wache = ErledigtWache(&self.erledigt);
                let total = self.job_total.load(Ordering::Relaxed);
                let idx = total - rem;
                let fn_ptr = self.job_fn.load(Ordering::Relaxed);
                let ctx_ptr = self.job_ctx.load(Ordering::Relaxed) as *const ();
                // SAFETY: `fn_ptr` wurde in `ausfuehren` aus `trampolin::<F>` gecastet.
                let f: fn(*const (), usize) = unsafe { std::mem::transmute(fn_ptr) };
                if IST_WORKER {
                    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(ctx_ptr, idx))).is_err() {
                        // Erst `panik` veröffentlichen und offene Jobs stornieren, danach zählt
                        // `_wache::drop` mit `AcqRel` hoch → Aufrufer sieht `panik == true` sicher.
                        self.panik.store(true, Ordering::Release);
                        self.rest_stornieren();
                    }
                } else {
                    f(ctx_ptr, idx);
                }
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
        if st.mitarbeiten::<true>() {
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
        Self::mit_workern(n_worker)
    }

    fn mit_workern(n_worker: usize) -> Self {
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
    /// Strikt Zero-Alloc, wartet (auch im Panikfall) erst nach Abschluss aller laufenden Jobs
    /// zurück. Erfordert `&mut self`, sodass niemals zwei Batches gleichzeitig `job_fn`/`job_ctx`
    /// überschreiben können.
    #[inline]
    pub fn ausfuehren<F>(&mut self, anzahl: usize, f: F)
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
            // SAFETY: `ctx` zeigt auf das Stack-`f` in `ausfuehren`, das wegen `AbschlussWache`
            // auch im Panik-/Unwind-Fall erst nach `erledigt == anzahl` zerstört wird.
            let f = unsafe { &*(ctx as *const F) };
            f(idx);
        }

        struct AbschlussWache<'a> {
            st: &'a PoolZustand,
            anzahl: usize,
            abbruch: bool,
        }

        impl Drop for AbschlussWache<'_> {
            #[inline]
            fn drop(&mut self) {
                if self.abbruch {
                    self.st.rest_stornieren();
                }
                // Abschlussbarriere (Acquire macht alle Schreibzugriffe der Worker sichtbar und
                // verhindert Stack-UAF auf `&f` beim Unwind).
                while self.st.erledigt.load(Ordering::Acquire) < self.anzahl {
                    std::hint::spin_loop();
                }
                self.st.job_ctx.store(std::ptr::null_mut(), Ordering::Relaxed);
                self.st.job_fn.store(std::ptr::null_mut(), Ordering::Relaxed);
            }
        }

        let st = &*self.zustand;
        st.job_fn.store(trampolin::<F> as *const () as *mut (), Ordering::Relaxed);
        st.job_ctx.store(&f as *const F as *mut (), Ordering::Relaxed);
        st.job_total.store(anzahl, Ordering::Relaxed);
        st.erledigt.store(0, Ordering::Relaxed);
        st.panik.store(false, Ordering::Relaxed);

        let neue_gen = st.gen_futex.load(Ordering::Relaxed).wrapping_add(1);
        let paket = ((neue_gen as u64) << 32) | (anzahl as u64);
        st.gen_rem.store(paket, Ordering::SeqCst);
        let mut abschluss = AbschlussWache { st, anzahl, abbruch: true };
        st.gen_futex.store(neue_gen, Ordering::SeqCst);

        // Nur wecken, wenn Worker schlafen – und höchstens so viele wie nötig (`anzahl - 1`)
        if st.schlafend.load(Ordering::SeqCst) > 0 {
            let wecken = (anzahl - 1).min(self.n_worker) as i32;
            futex_wake_private(&st.gen_futex, wecken);
        }

        // Audio-Thread arbeitet selbst als Worker 0 mit
        let _ = st.mitarbeiten::<false>();
        abschluss.abbruch = false;
        drop(abschluss);

        if st.panik.load(Ordering::Acquire) {
            panic!("DspPool: Panik in einem Worker-Thread");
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
        let mut pool = DspPool::neu();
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

    #[test]
    fn pool_worker_panik_kein_deadlock_und_weiter_nutzbar() {
        let (tx, rx) = std::sync::mpsc::channel();
        let t = std::thread::spawn(move || {
            let mut pool = DspPool::mit_workern(3);
            let caller = std::thread::current().id();
            let once = AtomicBool::new(false);
            let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                pool.ausfuehren(8, |_| {
                    if std::thread::current().id() == caller {
                        std::thread::sleep(std::time::Duration::from_millis(30));
                    } else if !once.swap(true, Ordering::AcqRel) {
                        panic!("absichtliche Worker-Panik");
                    }
                });
            }));
            assert!(err.is_err(), "Worker-Panik muss am Aufrufer ankommen");

            // Nachfolgender regulärer Batch auf demselben Pool läuft sauber und vollständig durch.
            let zaehler: Vec<AtomicU32> = (0..16).map(|_| AtomicU32::new(0)).collect();
            pool.ausfuehren(16, |i| {
                zaehler[i].fetch_add(1, Ordering::Relaxed);
            });
            for (i, z) in zaehler.iter().enumerate() {
                assert_eq!(z.load(Ordering::Relaxed), 1, "Nachfolge-Batch Index {i}");
            }
            let _ = tx.send(());
        });
        rx.recv_timeout(std::time::Duration::from_secs(5))
            .expect("DspPool darf nach Worker-Panik nicht hängen");
        t.join().unwrap();
    }

    #[test]
    fn pool_aufrufer_panik_kein_stack_uaf_und_weiter_nutzbar() {
        struct StackWaechter {
            zerstoert: Arc<AtomicBool>,
        }
        impl Drop for StackWaechter {
            fn drop(&mut self) {
                self.zerstoert.store(true, Ordering::Release);
            }
        }

        let mut pool = DspPool::mit_workern(3);
        let zerstoert = Arc::new(AtomicBool::new(false));
        let worker_gestartet = Arc::new(AtomicBool::new(false));
        let worker_hat_uaf_gesehen = Arc::new(AtomicBool::new(false));
        let worker_fertig = Arc::new(AtomicBool::new(false));
        let caller = std::thread::current().id();

        let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let waechter = StackWaechter { zerstoert: zerstoert.clone() };
            pool.ausfuehren(8, |_| {
                if std::thread::current().id() == caller {
                    // Kurz warten, bis ein Worker wirklich in `f` läuft, dann auf dem Aufrufer paniken.
                    let start = std::time::Instant::now();
                    while !worker_gestartet.load(Ordering::Acquire)
                        && start.elapsed() < std::time::Duration::from_millis(500)
                    {
                        std::thread::yield_now();
                    }
                    panic!("absichtliche Aufrufer-Panik");
                } else {
                    worker_gestartet.store(true, Ordering::Release);
                    std::thread::sleep(std::time::Duration::from_millis(40));
                    // `waechter` (Teil von `f` auf dem Stack des Aufrufers) MUSS noch leben!
                    if waechter.zerstoert.load(Ordering::Acquire) {
                        worker_hat_uaf_gesehen.store(true, Ordering::Release);
                    }
                    worker_fertig.store(true, Ordering::Release);
                }
            });
        }));

        assert!(err.is_err(), "Aufrufer-Panik muss durchgereicht werden");
        assert!(worker_gestartet.load(Ordering::Acquire), "Worker muss angelaufen sein");
        assert!(worker_fertig.load(Ordering::Acquire), "Worker muss vor Drop von `f` fertig gewesen sein");
        assert!(!worker_hat_uaf_gesehen.load(Ordering::Acquire), "Stack-UAF: `f` wurde gedroppt während Worker noch lief");
        assert!(zerstoert.load(Ordering::Acquire), "`f` muss nach dem Unwind gedroppt worden sein");

        // Nachfolgender Batch auf demselben Pool muss fehlerfrei durchlaufen.
        let zaehler: Vec<AtomicU32> = (0..12).map(|_| AtomicU32::new(0)).collect();
        pool.ausfuehren(12, |i| {
            zaehler[i].fetch_add(1, Ordering::Relaxed);
        });
        for (i, z) in zaehler.iter().enumerate() {
            assert_eq!(z.load(Ordering::Relaxed), 1, "Nachfolge-Batch Index {i}");
        }
    }
}
