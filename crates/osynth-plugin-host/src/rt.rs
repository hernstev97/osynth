//! Echtzeit-Seite eines Plugin-Platzes. Alles hier darf im Audio-Thread laufen:
//! keine Speicherreservierung, keine Sperre, kein I/O, Warten nur mit Frist.
//!
//! ## Tausch des Speicherblocks nach einem Neustart
//!
//! Ein Platz zeigt auf den Speicherblock des laufenden Plugin-Prozesses. Startet die Aufsicht
//! den Prozess neu, hängt sie den neuen Block mit [`PluginPlatz::einhaengen`] ein. Der alte Block
//! darf erst freigegeben (munmap) werden, wenn der Audio-Thread ihn sicher nicht mehr benutzt.
//!
//! Dafür zählt `benutzung`: Der Audio-Thread erhöht den Zähler in `anstossen` **bevor** er den
//! Zeiger liest (Zähler wird ungerade) und erhöht ihn noch einmal, wenn er fertig ist (Ende von
//! `abholen`, oder sofort, wenn `anstossen` nichts anstößt). Der Hauptthread tauscht erst den
//! Zeiger und liest dann den Zähler, alles `SeqCst`:
//!
//! * Zähler gerade: Es läuft gerade keine Benutzung. Jede spätere beginnt mit ihrer Erhöhung, die
//!   in der SeqCst-Gesamtordnung nach unserem Lesen liegt, also nach unserem Tausch; ihr Lesen
//!   des Zeigers sieht den neuen Block. Der alte ist frei.
//! * Zähler ungerade (Wert `c`): Eine Benutzung läuft und hat vielleicht noch den alten Zeiger.
//!   Wir warten, bis der Zähler nicht mehr `c` ist (ihre Abschluss-Erhöhung). Jede danach
//!   beginnende Benutzung sieht wie oben den neuen Zeiger.
//!
//! Der Audio-Thread wartet dabei nie und nimmt keine Sperre; nur der Hauptthread wartet (höchstens
//! eine Blockdauer). Hält der Audio-Thread länger als 2 s eine Anfrage fest (die Engine hat
//! `abholen` nie aufgerufen), wird der alte Block absichtlich nicht freigegeben (kleines Leck statt
//! Zugriff auf freigegebenen Speicher).
use osynth_ipc::{Ev, MAX_FRAMES, MAX_NEBEN_BUSSE, NebenBus, Outcome, Shm, Transport, engine_send};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Prozesslokaler, beim Einhängen einmalig validierter Schnappschuss des aktiven SHM-Blocks
/// samt seiner Neben-Bus-Tabelle. Der Audio-Thread liest Neben-Bus-Metadaten niemals erneut aus
/// dem vom Worker beschreibbaren Shared Memory (Zero-Trust-IPC, null RT-Allokation).
struct Eingehaengt {
    shm: Arc<Shm>,
    n_neben_ein: usize,
    n_neben_aus: usize,
    neben_ein: [NebenBus; MAX_NEBEN_BUSSE],
    neben_aus: [NebenBus; MAX_NEBEN_BUSSE],
}

fn validiere_neben_bus(d: NebenBus, vorrat: usize) -> NebenBus {
    let erster = d.erster as usize;
    let verfuegbar = vorrat.saturating_sub(erster);
    let im_vorrat = (d.im_vorrat as usize).min(d.kanaele as usize).min(verfuegbar) as u32;
    let erster = if im_vorrat == 0 { 0 } else { d.erster };
    NebenBus { kanaele: d.kanaele, erster, im_vorrat, _pad: 0 }
}

/// Ein angestoßener Block, den der Audio-Thread später mit [`PluginPlatz::abholen`] einsammelt.
/// Zu jedem `Some(Anfrage)` aus `anstossen` gehört genau ein `abholen` (oder `loslassen`).
#[derive(Clone, Copy, Debug)]
pub struct Anfrage {
    seq: u32,
    t0: u64,
    n: u32,
    aktiv: *const Eingehaengt,
}

/// Ein Gerät in einer Geräte-Kette, aus Sicht des Audio-Threads.
pub struct PluginPlatz {
    aktiv: AtomicPtr<Eingehaengt>,
    /// Besitz des aktuellen Blocks samt Schnappschuss (nur der Hauptthread fasst das an)
    halter: std::sync::Mutex<Option<Arc<Eingehaengt>>>,
    /// Gecachte Neben-Eingänge/-Ausgänge (einmal beim Einhängen gelesen; vermeidet Mutex+Vec in status())
    neben_cache: std::sync::Mutex<(Vec<u32>, Vec<u32>)>,
    /// ungerade = der Audio-Thread benutzt gerade einen Block (siehe Moduldoku)
    benutzung: AtomicU64,
    lebt: AtomicBool,
    pub umgangen: AtomicBool,
    pub instrument: bool,
    /// gemeldete Latenz in Samples (wird bei Änderung durch das Plugin aktualisiert)
    pub latenz: AtomicU32,
    pub bloecke_ok: AtomicU64,
    pub bloecke_ohne: AtomicU64,
    /// Rechenzeit des Plugins im letzten Block, ns
    pub rechenzeit_ns: AtomicU64,
    /// Höchstwerte seit [`PluginPlatz::spitzen_holen`] (OSY-90), ns: Rechenzeit des Plugins,
    /// Weckzeit des Plugin-Prozesses (Anstoßen bis Rechenbeginn), Rundlauf aus Sicht der Engine
    /// (Anstoßen bis das Ergebnis abgeholt ist)
    rechenzeit_max_ns: AtomicU64,
    weckzeit_max_ns: AtomicU64,
    rundlauf_max_ns: AtomicU64,
    /// Speicherreservierungen im Host-Code des Plugin-Prozesses (assert_no_alloc), über Neustarts summiert
    worker_allocs_basis: AtomicU32,
    worker_allocs_aktuell: AtomicU32,
    /// wie oft ein neuer Block eingehängt wurde (1 = erster Start)
    pub einhaengungen: AtomicU32,
}

unsafe impl Send for PluginPlatz {}
unsafe impl Sync for PluginPlatz {}

impl PluginPlatz {
    pub fn neu(instrument: bool) -> Self {
        PluginPlatz {
            aktiv: AtomicPtr::new(std::ptr::null_mut()),
            halter: std::sync::Mutex::new(None),
            neben_cache: std::sync::Mutex::new((Vec::new(), Vec::new())),
            benutzung: AtomicU64::new(0),
            lebt: AtomicBool::new(false),
            umgangen: AtomicBool::new(false),
            instrument,
            latenz: AtomicU32::new(0),
            bloecke_ok: AtomicU64::new(0),
            bloecke_ohne: AtomicU64::new(0),
            rechenzeit_ns: AtomicU64::new(0),
            rechenzeit_max_ns: AtomicU64::new(0),
            weckzeit_max_ns: AtomicU64::new(0),
            rundlauf_max_ns: AtomicU64::new(0),
            worker_allocs_basis: AtomicU32::new(0),
            worker_allocs_aktuell: AtomicU32::new(0),
            einhaengungen: AtomicU32::new(0),
        }
    }

    /// Hauptthread: Speicherblock eines (neu) gestarteten Prozesses einhängen. Gibt den alten
    /// Block erst frei, wenn der Audio-Thread ihn nicht mehr benutzt (siehe Moduldoku).
    pub fn einhaengen(&self, shm: Arc<Shm>) {
        let lat = shm.header().plugin_latency.load(Ordering::Acquire).min(osynth_ipc::MAX_PLUGIN_LATENZ);
        self.latenz.store(lat, Ordering::Relaxed);
        let vorrat = shm.neben_vorrat();
        let roh_ein = shm.neben_eingaenge();
        let roh_aus = shm.neben_ausgaenge();
        let mut neben_ein = [NebenBus::default(); MAX_NEBEN_BUSSE];
        let n_neben_ein = roh_ein.len().min(MAX_NEBEN_BUSSE);
        for (dst, &src) in neben_ein[..n_neben_ein].iter_mut().zip(&roh_ein[..n_neben_ein]) {
            *dst = validiere_neben_bus(src, vorrat);
        }
        let mut neben_aus = [NebenBus::default(); MAX_NEBEN_BUSSE];
        let n_neben_aus = roh_aus.len().min(MAX_NEBEN_BUSSE);
        for (dst, &src) in neben_aus[..n_neben_aus].iter_mut().zip(&roh_aus[..n_neben_aus]) {
            *dst = validiere_neben_bus(src, vorrat);
        }
        let ein: Vec<u32> = neben_ein[..n_neben_ein].iter().map(|b| b.kanaele).collect();
        let aus: Vec<u32> = neben_aus[..n_neben_aus].iter().map(|b| b.kanaele).collect();
        *self.neben_cache.lock().unwrap_or_else(|e| e.into_inner()) = (ein, aus);
        let neu = Arc::new(Eingehaengt { shm, n_neben_ein, n_neben_aus, neben_ein, neben_aus });
        let p = Arc::as_ptr(&neu) as *mut Eingehaengt;
        let mut halter = self.halter.lock().unwrap_or_else(|e| e.into_inner());
        self.aktiv.swap(p, Ordering::SeqCst);
        let alt = halter.replace(neu);
        drop(halter);
        // `alt` wird am Ende dieses `if` freigegeben (munmap), außer der Audio-Thread hält eine
        // Anfrage seit über 2 s: dann lieber nie freigeben
        if let Some(alt) = alt
            && !self.warten_bis_frei()
        {
            std::mem::forget(alt);
        }
        let a = self.worker_allocs_aktuell.swap(0, Ordering::Relaxed);
        self.worker_allocs_basis.fetch_add(a, Ordering::Relaxed);
        self.einhaengungen.fetch_add(1, Ordering::Relaxed);
        self.lebt.store(true, Ordering::Release);
    }

    fn warten_bis_frei(&self) -> bool {
        let c = self.benutzung.load(Ordering::SeqCst);
        if c.is_multiple_of(2) {
            return true;
        }
        let t0 = Instant::now();
        while self.benutzung.load(Ordering::SeqCst) == c {
            if t0.elapsed() > Duration::from_secs(2) {
                return false;
            }
            std::thread::sleep(Duration::from_micros(200));
        }
        true
    }

    /// Hauptthread: Prozess ist tot. Der Audio-Thread spielt ab jetzt ohne Plugin.
    pub fn als_tot_markieren(&self) {
        self.lebt.store(false, Ordering::Release);
        // Ein `abholen`, das gerade auf diesen Block wartet, sofort wecken (es prüft `lebt`).
        // Der Block gehört weiter `halter`, ist also noch gültig.
        let halter = self.halter.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(e) = halter.as_ref() {
            osynth_ipc::futex_wake(&e.shm.header().done);
        }
    }

    pub fn lebt(&self) -> bool {
        self.lebt.load(Ordering::Acquire)
    }

    /// Speicherreservierungen im Host-Code der Plugin-Prozesse dieses Platzes (sollte 0 sein).
    pub fn worker_host_allocs(&self) -> u32 {
        self.worker_allocs_basis.load(Ordering::Relaxed) + self.worker_allocs_aktuell.load(Ordering::Relaxed)
    }

    /// Höchstwerte seit dem letzten Aufruf holen und zurücksetzen, ns:
    /// (Rechenzeit des Plugins, Weckzeit des Plugin-Prozesses, Rundlauf). Nicht im Audio-Thread.
    pub fn spitzen_holen(&self) -> (u64, u64, u64) {
        (self.rechenzeit_max_ns.swap(0, Ordering::Relaxed), self.weckzeit_max_ns.swap(0, Ordering::Relaxed), self.rundlauf_max_ns.swap(0, Ordering::Relaxed))
    }

    #[inline]
    fn freigeben(&self) {
        self.benutzung.fetch_add(1, Ordering::SeqCst);
    }

    /// Audio-Thread: Block anstoßen. `None` = Plugin fehlt in diesem Block
    /// (tot, umgangen oder noch am vorigen Block).
    pub fn anstossen(&self, eingang: [&[f32]; 2], ereignisse: &[Ev], transport: &Transport, n: usize) -> Option<Anfrage> {
        self.anstossen_neben(eingang, &[], ereignisse, transport, n)
    }

    /// Neben-Eingänge (Sidechain) des laufenden Plugin-Prozesses: Kanalzahl je Bus, wie das
    /// Plugin sie meldet. Leer = keiner (oder noch nicht geladen). Nicht für den Audio-Thread.
    pub fn neben_eingaenge(&self) -> Vec<u32> {
        self.neben_cache.lock().unwrap_or_else(|e| e.into_inner()).0.clone()
    }

    /// Neben-Ausgänge (Multi-Out, OSY-34) des laufenden Plugin-Prozesses. Nicht für den Audio-Thread.
    pub fn neben_ausgaenge(&self) -> Vec<u32> {
        self.neben_cache.lock().unwrap_or_else(|e| e.into_inner()).1.clone()
    }

    /// Wie [`PluginPlatz::anstossen`], dazu je Neben-Eingang des Plugins ein Stereo-Signal
    /// (`neben[b]` → Neben-Eingang `b`). Mono-Busse bekommen die Mitte aus L und R, weitere Kanäle
    /// Stille. Neben-Eingänge ohne Eintrag bekommen Stille. Echtzeitfest.
    pub fn anstossen_neben(&self, eingang: [&[f32]; 2], neben: &[[&[f32]; 2]], ereignisse: &[Ev], transport: &Transport, n: usize) -> Option<Anfrage> {
        if !self.lebt.load(Ordering::Acquire) || self.umgangen.load(Ordering::Relaxed) || n > MAX_FRAMES {
            return None;
        }
        // Benutzung beginnt (ungerade), erst danach den Zeiger lesen
        self.benutzung.fetch_add(1, Ordering::SeqCst);
        let p = self.aktiv.load(Ordering::SeqCst);
        if p.is_null() {
            self.freigeben();
            return None;
        }
        let aktiv = unsafe { &*p };
        let shm = &aktiv.shm;
        let h = shm.header();
        // Erst prüfen, ob der Prozess den vorigen Block fertig hat; sonst nichts überschreiben.
        // Während einer Neuaktivierung (CLAP request_restart) gar nicht anstoßen.
        if h.done.load(Ordering::Acquire) != h.req.load(Ordering::Acquire) || h.pausiert.load(Ordering::Acquire) != 0 {
            self.bloecke_ohne.fetch_add(1, Ordering::Relaxed);
            self.freigeben();
            return None;
        }
        unsafe {
            h.input_mut(0, n).copy_from_slice(&eingang[0][..n]);
            h.input_mut(1, n).copy_from_slice(&eingang[1][..n]);
        }
        let mut gefuellt = 0u32;
        for (b, q) in neben.iter().enumerate().take(aktiv.n_neben_ein) {
            let d = aktiv.neben_ein[b];
            for c in 0..d.im_vorrat as usize {
                let Some(idx) = (d.erster as usize).checked_add(c) else { break };
                let Some(k) = (unsafe { shm.neben_kanal(idx) }) else { break };
                let k = &mut k[..n];
                match (d.kanaele, c) {
                    (1, 0) => {
                        for (i, z) in k.iter_mut().enumerate() {
                            *z = 0.5 * (q[0][i] + q[1][i]);
                        }
                    }
                    (_, 0 | 1) => k.copy_from_slice(&q[c][..n]),
                    _ => k.fill(0.0),
                }
            }
            gefuellt |= 1 << b;
        }
        h.neben_ein_gefuellt.store(gefuellt, Ordering::Release);
        let ne = unsafe { h.events_copy_from(ereignisse) };
        h.n_events.store(ne as u32, Ordering::Release);
        unsafe { h.set_transport(*transport) };
        match engine_send(h, n as u32) {
            Some((seq, t0)) => Some(Anfrage { seq, t0, n: n as u32, aktiv: p }),
            None => {
                self.bloecke_ohne.fetch_add(1, Ordering::Relaxed);
                self.freigeben();
                None
            }
        }
    }

    /// Audio-Thread: Ergebnis abholen, höchstens bis `t0 + frist_ns`.
    /// `true` = `ausgang` enthält das Plugin-Ergebnis. `false` = nichts geschrieben.
    pub fn abholen(&self, a: Anfrage, ausgang: [&mut [f32]; 2], frist_ns: u64) -> bool {
        self.abholen_mit_neben(a, ausgang, |_, _, _| {}, frist_ns)
    }

    /// Audio-Thread: Hauptausgang und alle im Shared-Memory-Vorrat liegenden Neben-Ausgänge
    /// (Multi-Out, OSY-34) abholen. `neben(bus_index, l, r)` wird je Neben-Ausgang im selben
    /// geschützten `benutzung`-Fenster aufgerufen (kein Speicher, keine Sperre, Grenzprüfung
    /// ausschließlich gegen die lokale Mapping-Größe `Shm::vorrat`).
    pub fn abholen_mit_neben(
        &self,
        a: Anfrage,
        ausgang: [&mut [f32]; 2],
        mut neben: impl FnMut(usize, &[f32], &[f32]),
        frist_ns: u64,
    ) -> bool {
        let aktiv = unsafe { &*a.aktiv };
        let shm = &aktiv.shm;
        let h = shm.header();
        let (o, rundlauf) = osynth_ipc::engine_wait_solange(h, a.seq, a.t0, frist_ns, &self.lebt);
        let ok = o == Outcome::Ok;
        self.rundlauf_max_ns.fetch_max(rundlauf, Ordering::Relaxed);
        if ok {
            let n = a.n as usize;
            let [l, r] = ausgang;
            unsafe {
                l[..n].copy_from_slice(h.output_slice(0, n));
                r[..n].copy_from_slice(h.output_slice(1, n));
            }
            for (b, &d) in aktiv.neben_aus[..aktiv.n_neben_aus].iter().enumerate() {
                if d.im_vorrat == 0 {
                    continue;
                }
                let Some(nl) = (unsafe { shm.neben_kanal_lesen(d.erster as usize) }) else { continue };
                if d.im_vorrat >= 2 {
                    if let Some(idx1) = (d.erster as usize).checked_add(1)
                        && let Some(nr) = (unsafe { shm.neben_kanal_lesen(idx1) })
                    {
                        neben(b, &nl[..n], &nr[..n]);
                    }
                } else {
                    neben(b, &nl[..n], &nl[..n]);
                }
            }
            let rechenzeit = h.plugin_ns.load(Ordering::Relaxed);
            self.rechenzeit_ns.store(rechenzeit, Ordering::Relaxed);
            self.rechenzeit_max_ns.fetch_max(rechenzeit, Ordering::Relaxed);
            self.weckzeit_max_ns.fetch_max(h.wach_ns.load(Ordering::Relaxed), Ordering::Relaxed);
            self.bloecke_ok.fetch_add(1, Ordering::Relaxed);
        } else {
            self.bloecke_ohne.fetch_add(1, Ordering::Relaxed);
        }
        self.worker_allocs_aktuell.store(h.host_allocs.load(Ordering::Relaxed), Ordering::Relaxed);
        let lat = h.plugin_latency.load(Ordering::Relaxed).min(osynth_ipc::MAX_PLUGIN_LATENZ);
        if lat != self.latenz.load(Ordering::Relaxed) {
            self.latenz.store(lat, Ordering::Relaxed);
        }
        // Benutzung zu Ende: ab hier darf der Hauptthread den Block freigeben
        self.freigeben();
        ok
    }

    /// Audio-Thread: eine Anfrage aufgeben, ohne auf das Ergebnis zu warten.
    pub fn loslassen(&self, a: Anfrage) {
        let _ = a;
        self.bloecke_ohne.fetch_add(1, Ordering::Relaxed);
        self.freigeben();
    }

    /// Audio-Thread: verpassten Block zählen, wenn die Blockfrist schon vor dem Anstoßen abgelaufen war.
    pub fn verpasst_zaehlen(&self) {
        self.bloecke_ohne.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_ipc::{futex_wait, futex_wake};
    use std::sync::atomic::AtomicU32;

    struct ShmPtr(*const Shm);
    unsafe impl Send for ShmPtr {}

    /// Ein „Plugin-Prozess“ als Thread: Ausgang = Eingang × Generation.
    /// Hält nur einen rohen Zeiger, damit der Block wirklich frei wird, wenn der Platz ihn loslässt.
    fn falscher_worker(shm: &Arc<Shm>, generation: f32) -> std::thread::JoinHandle<()> {
        let p = ShmPtr(Arc::as_ptr(shm));
        // Startwert vor dem Einhängen lesen (wie der echte Worker, der erst danach `ready` meldet)
        let mut last = shm.header().req.load(Ordering::Acquire);
        std::thread::spawn(move || {
            let p = p;
            let h = unsafe { (*p.0).header() };
            loop {
                while h.req.load(Ordering::Acquire) == last {
                    if h.shutdown.load(Ordering::Acquire) != 0 {
                        return;
                    }
                    futex_wait(&h.req, last, Some(Duration::from_millis(5)));
                }
                let cur = h.req.load(Ordering::Acquire);
                let n = h.nframes.load(Ordering::Relaxed) as usize;
                for c in 0..2 {
                    unsafe {
                        let inp = h.input_slice(c, n);
                        let out = h.output_mut(c, n);
                        for i in 0..n {
                            out[i] = inp[i] * generation;
                        }
                    }
                }
                last = cur;
                h.done.store(cur, Ordering::Release);
                futex_wake(&h.done);
            }
        })
    }

    /// Viele Neustarts, während ein Audio-Thread ohne Pause anstößt und abholt.
    /// Würde der Audio-Thread einen freigegebenen Block anfassen, gäbe es einen Speicherzugriffsfehler.
    #[test]
    fn tausch_unter_last() {
        let platz = Arc::new(PluginPlatz::neu(false));
        let stop = Arc::new(AtomicBool::new(false));
        let gen_gesehen = Arc::new(AtomicU32::new(0));
        let mut shm = Arc::new(Shm::create("test", 48000).unwrap());
        let mut w = falscher_worker(&shm, 1.0);
        platz.einhaengen(shm.clone());
        let audio = {
            let (platz, stop, gen_gesehen) = (platz.clone(), stop.clone(), gen_gesehen.clone());
            std::thread::spawn(move || {
                let ein = [1.0f32; 64];
                let (mut l, mut r) = ([0.0f32; 64], [0.0f32; 64]);
                let mut ok = 0u64;
                while !stop.load(Ordering::Acquire) {
                    if let Some(a) = platz.anstossen([&ein, &ein], &[], &Transport::default(), 64) {
                        if platz.abholen(a, [&mut l, &mut r], 2_000_000) {
                            ok += 1;
                            gen_gesehen.fetch_max(l[0] as u32, Ordering::Relaxed);
                        }
                    }
                }
                ok
            })
        };
        let runden = 300u32;
        for g in 2..=runden {
            // Prozess „stirbt“: Thread beenden, Platz tot markieren
            shm.header().shutdown.store(1, Ordering::Release);
            futex_wake(&shm.header().req);
            platz.als_tot_markieren();
            w.join().unwrap();
            // Neustart: neuer Block, neuer Worker, einhängen (alter Block wird hier frei)
            let neu = Arc::new(Shm::create("test", 48000).unwrap());
            w = falscher_worker(&neu, g as f32);
            drop(std::mem::replace(&mut shm, neu));
            platz.einhaengen(shm.clone());
            std::thread::sleep(Duration::from_micros(300));
        }
        std::thread::sleep(Duration::from_millis(20));
        stop.store(true, Ordering::Release);
        let ok = audio.join().unwrap();
        shm.header().shutdown.store(1, Ordering::Release);
        futex_wake(&shm.header().req);
        w.join().unwrap();
        assert!(ok > 1000, "zu wenige Blöcke: {ok}");
        assert_eq!(gen_gesehen.load(Ordering::Relaxed), runden, "letzter Block kam nicht vom neuesten Worker");
        assert_eq!(platz.einhaengungen.load(Ordering::Relaxed), runden);
        // nur noch der Platz und unser `shm` halten den aktuellen Block
        assert_eq!(Arc::strong_count(&shm), 2);
    }

    #[test]
    fn einhaengen_begrenzt_latenz() {
        let shm = Arc::new(Shm::create_mit_vorrat("osynth-test-rt-lat", 48000, 4).unwrap());
        shm.header().plugin_latency.store(u32::MAX, Ordering::Release);

        let platz = PluginPlatz::neu(false);
        platz.einhaengen(shm);

        assert_eq!(
            platz.latenz.load(Ordering::Relaxed),
            osynth_ipc::MAX_PLUGIN_LATENZ,
            "einhaengen muss plugin_latency auf MAX_PLUGIN_LATENZ begrenzen"
        );
    }

    #[test]
    fn einhaengen_ignoriert_spaetere_nebenbus_manipulation() {
        let shm = Arc::new(Shm::create_mit_vorrat("osynth-test-rt-neben", 48000, 4).unwrap());
        shm.neben_beschreiben(&[2], &[2]);
        let platz = PluginPlatz::neu(false);
        platz.einhaengen(shm.clone());

        // Bösartiger Worker überschreibt nach einhaengen die SHM-Tabelle:
        // Jetzt meldet SHM keine Neben-Eingänge mehr (oder andere Indizes).
        shm.neben_beschreiben(&[], &[2]);
        for i in 0..4 {
            unsafe { shm.neben_kanal(i).unwrap()[..16].fill(0.0) };
        }

        let main_in = [0.1f32; 16];
        let sc_l = [0.75f32; 16];
        let sc_r = [-0.5f32; 16];
        let a = platz
            .anstossen_neben([&main_in, &main_in], &[[&sc_l, &sc_r]], &[], &Transport::default(), 16)
            .expect("Anstoß muss gelingen");
        // Audio-Thread muss den beim Einhängen gesicherten Snapshot (Kanal 0 und 1) beschrieben haben,
        // nicht die nachträglich manipulierte SHM-Tabelle!
        assert_eq!(unsafe { shm.neben_kanal_lesen(0).unwrap()[0] }, 0.75, "Sidechain L muss über Snapshot in Kanal 0 landen");
        assert_eq!(unsafe { shm.neben_kanal_lesen(1).unwrap()[0] }, -0.5, "Sidechain R muss über Snapshot in Kanal 1 landen");

        // Auch abholen_mit_neben muss den beim Einhängen gesicherten Snapshot für Neben-Ausgänge nutzen:
        // SHM hat oben auf &[2] ohne Eingänge überschrieben (erster=0 statt 2), Snapshot hat noch erster=2!
        unsafe {
            shm.neben_kanal(2).unwrap()[..16].fill(0.33);
            shm.neben_kanal(3).unwrap()[..16].fill(-0.22);
        }
        let req = shm.header().req.load(Ordering::Acquire);
        shm.header().done.store(req, Ordering::Release);
        let (mut out_l, mut out_r) = ([0.0f32; 16], [0.0f32; 16]);
        let mut gesehen = Vec::new();
        assert!(platz.abholen_mit_neben(
            a,
            [&mut out_l, &mut out_r],
            |b, l, r| gesehen.push((b, l[0], r[0])),
            1_000_000,
        ));
        assert_eq!(gesehen, vec![(0, 0.33, -0.22)]);
    }

    #[test]
    fn validiere_neben_bus_begrenzt_ausserhalb_vorrat() {
        let b1 = validiere_neben_bus(NebenBus { kanaele: 2, erster: u32::MAX, im_vorrat: 2, _pad: 0 }, 8);
        assert_eq!((b1.erster, b1.im_vorrat), (0, 0));

        let b2 = validiere_neben_bus(NebenBus { kanaele: 2, erster: 7, im_vorrat: 2, _pad: 0 }, 8);
        assert_eq!((b2.erster, b2.im_vorrat), (7, 1));

        let b3 = validiere_neben_bus(NebenBus { kanaele: 1, erster: 0, im_vorrat: 8, _pad: 0 }, 8);
        assert_eq!((b3.erster, b3.im_vorrat), (0, 1));
    }
}
