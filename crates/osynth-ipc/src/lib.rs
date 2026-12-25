//! Gemeinsamer Speicher (memfd + mmap) zwischen Engine und Plugin-Prozess.
//!
//! Ablauf pro Audio-Block (synchron, ohne zusätzliche Latenz):
//! 1. Engine schreibt Eingangsaudio und MIDI in den Block, erhöht `req` und weckt den Worker (FUTEX_WAKE).
//! 2. Worker rechnet das Plugin und setzt `done = req`, weckt die Engine.
//! 3. Engine wartet mit Frist (kurz aktiv, dann FUTEX_WAIT mit Timeout). Läuft die Frist ab
//!    oder ist der Prozess tot, wird der Block ohne dieses Plugin gespielt.
//!
//! Alles hier ist frei von Speicherreservierung und Sperren, also im Audio-Thread erlaubt.
//!
//! ## Neben-Busse (OSY-1, vorbereitet für Multi-Out OSY-34)
//! Außer dem Haupt-Ein- und -Ausgang (Stereo, `input`/`output`) kann ein Plugin weitere
//! Audio-Busse haben: Neben-Eingänge (Sidechain, VST3 Aux-Eingangsbus, CLAP Neben-Eingangsport)
//! und Neben-Ausgänge (Multi-Out). Ihre Kanäle liegen in einem **Kanal-Vorrat** direkt hinter dem
//! [`Header`] im selben Speicherblock; seine Größe setzt die Engine beim Anlegen
//! (`Header::neben_vorrat`, Standard [`NEBEN_VORRAT_STANDARD`]). Der Worker trägt beim Laden in
//! `neben_ein`/`neben_aus` ein, welche Busse das Plugin hat und welche Vorrats-Kanäle sie belegen
//! (erst alle Eingänge, dann die Ausgänge), bevor er `ready` setzt. Die Engine füllt je Block die
//! Neben-Eingänge, die eine Quelle haben, und setzt dafür das Bit in `neben_ein_gefuellt`;
//! die übrigen bekommt das Plugin als Stille.
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

pub const MAGIC: u32 = 0x4F53_594E; // "OSYN"
/// Exit-Code des Plugin-Prozesses, wenn sein Layout nicht zur Engine passt.
pub const EXIT_LAYOUT: i32 = 3;
/// Text der Meldung bei falschem Layout.
pub const LAYOUT_FEHLER: &str = "Plugin-Prozess passt nicht zur Engine (osynth-plugin-worker neu bauen)";
pub const MAX_FRAMES: usize = 4096;
pub const CHANNELS: usize = 2;
pub const MAX_EVENTS: usize = 256;
/// Höchstzahl Neben-Busse je Richtung, die beschrieben werden
pub const MAX_NEBEN_BUSSE: usize = 16;
/// Kanäle im Vorrat für Neben-Busse, wenn die Engine nichts anderes verlangt (z. B. zwei
/// Stereo-Sidechains und zwei Stereo-Neben-Ausgänge)
pub const NEBEN_VORRAT_STANDARD: usize = 8;
/// Kanäle im Vorrat für Instrumente (Multi-Out OSY-34: bis zu 16 Stereo-Neben-Ausgänge
/// zusätzlich zum Hauptausgang, z. B. Kontakt-Drums Out 3–4 bis Out 33–34)
pub const NEBEN_VORRAT_INSTRUMENT: usize = 32;

/// Ein Neben-Bus des Plugins (vom Worker beim Laden beschrieben).
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct NebenBus {
    /// Kanalzahl, wie das Plugin sie meldet
    pub kanaele: u32,
    /// erster Kanal im Vorrat
    pub erster: u32,
    /// wie viele Kanäle davon im Vorrat liegen (passt der Bus nicht ganz hinein, weniger;
    /// die übrigen bekommt das Plugin als Stille bzw. sie gehen verloren)
    pub im_vorrat: u32,
    pub _pad: u32,
}

/// `Ev::kind`: MIDI (status/d1/d2)
pub const EV_MIDI: u32 = 0;
/// `Ev::kind`: Parameter (param_id, value normiert 0…1)
pub const EV_PARAM: u32 = 1;
/// `Ev::flags`: Das Ereignis kommt aus einer Automationskurve (OSY-21), nicht von einem Regler.
/// Der Plugin-Prozess zählt es dann nicht als „Zustand geändert“ (`Header::param_seq`), sonst
/// würde die Aufsicht bei laufender Automation ständig den Zustand des Plugins sichern.
/// `Ev::flags`: Wert stammt aus einer Automationskurve (nicht vom Benutzer-Regler)
pub const EV_FLAG_AUTOMATION: u8 = 1;
/// `Ev::flags`: `EV_MIDI` Note-On trägt pro-Step-Pan (Low-Byte `param_id` als `i8`) und
/// pro-Step-Halbtöne (Byte 1 `param_id` als `i8`) für das eingebaute Drum-Kit (OSY-69).
/// Fremde Plugins ignorieren dieses Flag vollständig.
pub const EV_FLAG_STEP_MOD: u8 = 2;

/// Ein Ereignis für das Plugin: MIDI (status/d1/d2) oder Parameteränderung, mit Sample-Versatz
/// im Block (`offset`).
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Ev {
    pub offset: u32,
    /// [`EV_MIDI`] oder [`EV_PARAM`]
    pub kind: u32,
    pub status: u8,
    pub d1: u8,
    pub d2: u8,
    /// Bits `EV_FLAG_*` (früher ungenutztes Füllbyte, das Layout ist unverändert)
    pub flags: u8,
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

#[repr(C, align(64))]
pub struct Header {
    // --- Gruppe 1: nach Initialisierung unveränderlich (eigene Cache-Zeile) ---
    pub magic: u32,
    pub sample_rate: u32,
    pub max_frames: u32,
    /// Kanäle im Vorrat hinter dem Header (von der Engine beim Anlegen gesetzt; Host nutzt
    /// zur Grenzprüfung ausschließlich seine eigene lokale Mapping-Größe `Shm::vorrat`)
    pub neben_vorrat: u32,
    _pad_init: [u8; 48],

    // --- Gruppe 2: von der Engine je Block geschrieben (eigene Cache-Zeile) ---
    /// Futex-Wort, auf das der Worker wartet (Engine erhöht es pro Block).
    pub req: AtomicU32,
    pub nframes: AtomicU32,
    pub n_events: AtomicU32,
    /// 1 = Worker soll beenden
    pub shutdown: AtomicU32,
    /// Zeitpunkt, zu dem die Engine den laufenden Block angestoßen hat (`now_ns`, dieselbe
    /// monotone Uhr in beiden Prozessen). Nur für die Messung der Weckzeit (OSY-90).
    pub send_ns: AtomicU64,
    /// Bit b = Neben-Eingang b hat in diesem Block Daten von der Engine; sonst Stille
    pub neben_ein_gefuellt: AtomicU32,
    /// 1 = Engine schläft gerade in `futex_wait(&h.done)` (spart `futex_wake`-Syscall im Worker)
    pub engine_waiting: AtomicU32,
    _pad_engine: [u8; 32],

    // --- Gruppe 3: vom Worker je Block geschrieben (eigene Cache-Zeile) ---
    /// Futex-Wort, auf das die Engine wartet (Worker setzt es auf den erledigten `req`).
    pub done: AtomicU32,
    /// vom Plugin gemeldete Latenz in Samples
    pub plugin_latency: AtomicU32,
    /// Rechenzeit des Plugins im letzten Block, in Nanosekunden (vom Worker gemessen)
    pub plugin_ns: AtomicU64,
    /// Weckzeit des letzten Blocks: vom Anstoßen bis der Audio-Thread des Workers zu rechnen
    /// beginnt, ns (vom Worker gemessen; der Host liest das nur als Messwert)
    pub wach_ns: AtomicU64,
    /// Anzahl gerechneter Blöcke
    pub blocks: AtomicU64,
    /// Worker setzt 1, sobald sein Audio-Thread läuft
    pub ready: AtomicU32,
    /// Speicherreservierungen im Audio-Thread des Workers (assert_no_alloc, Zählmodus), kumuliert:
    /// im Host-Code des Workers bzw. im Plugin selbst
    pub host_allocs: AtomicU32,
    pub plugin_allocs: AtomicU32,
    /// Zählt jede Parameteränderung im Plugin (von der Engine oder aus dem Fenster) und jedes
    /// „Zustand geändert“ des Plugins. Der Host sichert den Zustand, wenn sich das ändert.
    pub param_seq: AtomicU32,
    /// 1 = Plugin möchte einen Parameter-Abgleich (CLAP `request_flush`); der Audio-Thread des
    /// Workers ruft dann `params.flush` auf, falls gerade kein Block kommt.
    pub flush_req: AtomicU32,
    /// 1 = Plugin wird gerade neu aktiviert (CLAP `request_restart`); die Engine stößt nicht an,
    /// die Spur spielt diese Blöcke ohne Plugin
    pub pausiert: AtomicU32,
    /// 1 = Worker nutzt `worker_awake`-Protokoll und ist gerade wach (spart `futex_wake` in Engine)
    pub worker_awake: AtomicU32,
    _pad_worker: [u8; 4],

    // --- Gruppe 4: Nutzdaten & Ringe ---
    /// Transport für das Plugin (Tempo-Sync, LFOs, Arpeggiatoren), pro Block von der Engine gesetzt
    transport: std::cell::UnsafeCell<Transport>,
    /// Rückmeldungen des Workers an den Host aus seinem Audio-Thread (Ausgabe-Ereignisse in `process`).
    pub ring_rt: EvRing,
    /// Rückmeldungen aus dem Hauptthread des Workers (Fenster, `performEdit`, `params.flush`, Latenz).
    pub ring_main: EvRing,
    events: std::cell::UnsafeCell<[Ev; MAX_EVENTS]>,
    input: std::cell::UnsafeCell<[[f32; MAX_FRAMES]; CHANNELS]>,
    output: std::cell::UnsafeCell<[[f32; MAX_FRAMES]; CHANNELS]>,
    /// Anzahl beschriebener Neben-Eingänge/-Ausgänge (vom Worker vor `ready` gesetzt)
    n_neben_ein: std::cell::UnsafeCell<u32>,
    n_neben_aus: std::cell::UnsafeCell<u32>,
    neben_ein: std::cell::UnsafeCell<[NebenBus; MAX_NEBEN_BUSSE]>,
    neben_aus: std::cell::UnsafeCell<[NebenBus; MAX_NEBEN_BUSSE]>,
}

impl Header {
    /// Rohzeiger auf Eingangskanal `c` (`0` = L, `1` = R).
    #[inline]
    pub fn input_ptr(&self, c: usize) -> *mut f32 {
        debug_assert!(c < CHANNELS);
        unsafe { (*self.input.get())[c].as_mut_ptr() }
    }

    /// Rohzeiger auf Ausgangskanal `c` (`0` = L, `1` = R).
    #[inline]
    pub fn output_ptr(&self, c: usize) -> *mut f32 {
        debug_assert!(c < CHANNELS);
        unsafe { (*self.output.get())[c].as_mut_ptr() }
    }

    /// Eingangskanal `c` lesen (nur in Phasen ohne parallelen Schreiber).
    #[inline]
    pub unsafe fn input_slice(&self, c: usize, n: usize) -> &[f32] {
        let n = n.min(MAX_FRAMES);
        unsafe { std::slice::from_raw_parts((*self.input.get())[c].as_ptr(), n) }
    }

    /// Eingangskanal `c` beschreiben (Engine vor `engine_send`).
    #[inline]
    pub unsafe fn input_mut(&self, c: usize, n: usize) -> &mut [f32] {
        let n = n.min(MAX_FRAMES);
        unsafe { std::slice::from_raw_parts_mut((*self.input.get())[c].as_mut_ptr(), n) }
    }

    /// Ausgangskanal `c` lesen (Engine nach `done`).
    #[inline]
    pub unsafe fn output_slice(&self, c: usize, n: usize) -> &[f32] {
        let n = n.min(MAX_FRAMES);
        unsafe { std::slice::from_raw_parts((*self.output.get())[c].as_ptr(), n) }
    }

    /// Ausgangskanal `c` beschreiben (Worker während `process`).
    #[inline]
    pub unsafe fn output_mut(&self, c: usize, n: usize) -> &mut [f32] {
        let n = n.min(MAX_FRAMES);
        unsafe { std::slice::from_raw_parts_mut((*self.output.get())[c].as_mut_ptr(), n) }
    }

    /// Beide Ausgangskanäle nullen (Worker vor `process`).
    #[inline]
    pub unsafe fn clear_output(&self, n: usize) {
        let n = n.min(MAX_FRAMES);
        unsafe {
            let out = &mut *self.output.get();
            out[0][..n].fill(0.0);
            out[1][..n].fill(0.0);
        }
    }

    /// Mono-Ausgang: linken Ausgangskanal auf den rechten kopieren.
    #[inline]
    pub unsafe fn output_copy_l_to_r(&self, n: usize) {
        let n = n.min(MAX_FRAMES);
        unsafe {
            let (l, r) = (*self.output.get()).split_at_mut(1);
            r[0][..n].copy_from_slice(&l[0][..n]);
        }
    }

    /// Eingang direkt in den Ausgang kopieren (Bypass / Echo).
    #[inline]
    pub unsafe fn copy_input_to_output(&self, n: usize) {
        let n = n.min(MAX_FRAMES);
        unsafe {
            let inp = &*self.input.get();
            let out = &mut *self.output.get();
            out[0][..n].copy_from_slice(&inp[0][..n]);
            out[1][..n].copy_from_slice(&inp[1][..n]);
        }
    }

    #[inline]
    pub unsafe fn transport(&self) -> Transport {
        unsafe { *self.transport.get() }
    }

    #[inline]
    pub unsafe fn set_transport(&self, t: Transport) {
        unsafe { *self.transport.get() = t };
    }

    #[inline]
    pub unsafe fn event(&self, i: usize) -> Ev {
        debug_assert!(i < MAX_EVENTS);
        unsafe { (*self.events.get())[i] }
    }

    #[inline]
    pub unsafe fn set_event(&self, i: usize, e: Ev) {
        debug_assert!(i < MAX_EVENTS);
        unsafe { (*self.events.get())[i] = e };
    }

    #[inline]
    pub unsafe fn events_copy_from(&self, src: &[Ev]) -> usize {
        let n = src.len().min(MAX_EVENTS);
        unsafe {
            std::ptr::copy_nonoverlapping(src.as_ptr(), self.events.get() as *mut Ev, n);
        }
        n
    }

    #[inline]
    pub fn neben_ein_anzahl(&self) -> usize {
        (unsafe { *self.n_neben_ein.get() } as usize).min(MAX_NEBEN_BUSSE)
    }

    #[inline]
    pub fn neben_aus_anzahl(&self) -> usize {
        (unsafe { *self.n_neben_aus.get() } as usize).min(MAX_NEBEN_BUSSE)
    }

    #[inline]
    pub fn neben_ein_bus(&self, b: usize) -> Option<NebenBus> {
        (b < self.neben_ein_anzahl()).then(|| unsafe { (*self.neben_ein.get())[b] })
    }

    #[inline]
    pub fn neben_aus_bus(&self, b: usize) -> Option<NebenBus> {
        (b < self.neben_aus_anzahl()).then(|| unsafe { (*self.neben_aus.get())[b] })
    }
}

/// Größe des Speicherblocks bei `vorrat` Kanälen für Neben-Busse.
pub fn block_groesse(vorrat: usize) -> usize {
    std::mem::size_of::<Header>() + vorrat * MAX_FRAMES * std::mem::size_of::<f32>()
}

/// Neben-Busse aufteilen: je Bus (Kanalzahl) erster Vorrats-Kanal und belegte Kanäle.
/// Erst die Eingänge, dann die Ausgänge, jeweils der Reihe nach, bis der Vorrat voll ist.
pub fn neben_aufteilen(ein: &[u32], aus: &[u32], vorrat: usize) -> (Vec<NebenBus>, Vec<NebenBus>) {
    let mut frei = 0usize;
    let mut teile = |v: &[u32]| -> Vec<NebenBus> {
        v.iter()
            .take(MAX_NEBEN_BUSSE)
            .map(|&k| {
                let n = (k as usize).min(vorrat - frei.min(vorrat));
                let b = NebenBus { kanaele: k, erster: frei as u32, im_vorrat: n as u32, _pad: 0 };
                frei += n;
                b
            })
            .collect()
    };
    let e = teile(ein);
    let a = teile(aus);
    (e, a)
}

/// Rückmeldung vom Plugin an den Host.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct OutEv {
    /// eine der `OUT_*`-Konstanten
    pub art: u32,
    pub id: u32,
    pub wert: f64,
}

/// Parameter `id` hat jetzt den normierten Wert `wert` (0…1)
pub const OUT_PARAM: u32 = 1;
/// Nutzer fasst Parameter `id` an (Geste beginnt)
pub const OUT_GESTE_BEGINN: u32 = 2;
/// Nutzer lässt Parameter `id` los
pub const OUT_GESTE_ENDE: u32 = 3;
/// Plugin-Fenster wurde geschlossen (vom Nutzer oder vom Plugin)
pub const OUT_FENSTER_ZU: u32 = 4;
/// neue Latenz, `wert` = Samples
pub const OUT_LATENZ: u32 = 5;
/// Plugin meldet geänderten Zustand (Preset gewechselt o. ä.)
pub const OUT_ZUSTAND: u32 = 6;
/// Plugin meldet neue Parameterliste (Namen, Bereiche)
pub const OUT_PARAMS_NEU: u32 = 7;

pub const RING_SLOTS: usize = 1024;
/// Maximale von einem Worker akzeptierte Latenz in Samples (2 s bei 48 kHz; deckungsgleich mit Engine `MAX_LATENZ`).
pub const MAX_PLUGIN_LATENZ: u32 = 96_000;

/// Ring mit genau einem Schreiber und einem Leser, über Prozessgrenzen hinweg, ohne Sperre.
/// Ist er voll, geht die Meldung verloren und `verloren` zählt hoch (der Host liest alle 10 ms).
/// Schreiber- und Leser-Zeiger liegen auf getrennten 64-Byte-Cache-Zeilen (kein False Sharing).
#[repr(C, align(64))]
pub struct EvRing {
    schreib: AtomicU32,
    pub verloren: AtomicU32,
    _pad_w: [u8; 56],
    lies: AtomicU32,
    _pad_r: [u8; 60],
    slots: std::cell::UnsafeCell<[OutEv; RING_SLOTS]>,
}

impl EvRing {
    /// Nur vom einen Schreiber aufrufen. Echtzeitfest.
    pub fn push(&self, e: OutEv) -> bool {
        let w = self.schreib.load(Ordering::Relaxed);
        let r = self.lies.load(Ordering::Acquire);
        if w.wrapping_sub(r) as usize >= RING_SLOTS {
            self.verloren.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        unsafe { (*self.slots.get())[w as usize % RING_SLOTS] = e };
        self.schreib.store(w.wrapping_add(1), Ordering::Release);
        true
    }
    /// Nur vom einen Leser aufrufen.
    pub fn pop(&self) -> Option<OutEv> {
        let mut r = self.lies.load(Ordering::Relaxed);
        self.pop_lokal(&mut r)
    }
    /// Null-Vertrauen-Variante für den Host: nutzt einen prozesslokalen Lesezeiger `lokal_lies`,
    /// sodass ein korrupter Worker `lies` im SHM nicht zurücksetzen kann, um Endlosschleifen zu
    /// erzwingen. Schreibt den neuen Stand nur beratend für den Worker ins SHM zurück.
    pub fn pop_lokal(&self, lokal_lies: &mut u32) -> Option<OutEv> {
        let r = *lokal_lies;
        let w = self.schreib.load(Ordering::Acquire);
        let offen = w.wrapping_sub(r) as usize;
        if offen == 0 {
            return None;
        }
        // Korrupter/übersprungener Schreibzeiger: direkt auf gültiges Fenster aufholen
        if offen > RING_SLOTS {
            *lokal_lies = w;
            self.lies.store(w, Ordering::Release);
            return None;
        }
        let e = unsafe { (*self.slots.get())[r as usize % RING_SLOTS] };
        let neu = r.wrapping_add(1);
        *lokal_lies = neu;
        self.lies.store(neu, Ordering::Release);
        Some(e)
    }
}

pub struct Shm {
    ptr: *mut Header,
    fd: OwnedFd,
    groesse: usize,
    /// Prozesslokal aus `groesse` berechnete Kanalzahl für Neben-Busse.
    /// Wird niemals aus dem gemeinsamen (vom Worker beschreibbaren) Header gelesen (K2).
    vorrat: usize,
    /// `mlock` ist gelungen: Die Seiten bleiben im Arbeitsspeicher (kein Seitenfehler im
    /// Audio-Thread). Scheitert es (Grenze `RLIMIT_MEMLOCK`), läuft der Block ungesperrt weiter.
    gesperrt: bool,
}
unsafe impl Send for Shm {}
unsafe impl Sync for Shm {}

impl Shm {
    /// Legt einen neuen Block an (Engine-Seite), mit dem Standard-Vorrat für Neben-Busse.
    pub fn create(name: &str, sample_rate: u32) -> std::io::Result<Self> {
        Self::create_mit_vorrat(name, sample_rate, NEBEN_VORRAT_STANDARD)
    }

    /// Wie [`Shm::create`], mit `vorrat` Kanälen für Neben-Busse (Sidechain, Multi-Out).
    pub fn create_mit_vorrat(name: &str, sample_rate: u32, vorrat: usize) -> std::io::Result<Self> {
        // Linux memfd_create akzeptiert höchstens 249 Bytes ohne NUL-Byte: sicher bereinigen.
        let mut sauber = String::with_capacity(name.len().min(200));
        for ch in name.chars() {
            if ch == '\0' {
                continue;
            }
            if sauber.len() + ch.len_utf8() > 200 {
                break;
            }
            sauber.push(ch);
        }
        if sauber.is_empty() {
            sauber.push_str("osynth-shm");
        }
        let cname = std::ffi::CString::new(sauber)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
        let fd = unsafe { libc::memfd_create(cname.as_ptr(), libc::MFD_CLOEXEC) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        let size = block_groesse(vorrat);
        if unsafe { libc::ftruncate(fd.as_raw_fd(), size as i64) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let shm = Self::map(fd, size)?;
        // Initialisierung vor Weitergabe an andere Threads/Prozesse (einziger Eigentümer).
        unsafe {
            let h = &mut *shm.ptr;
            h.magic = MAGIC;
            h.sample_rate = sample_rate;
            h.max_frames = MAX_FRAMES as u32;
            h.neben_vorrat = vorrat as u32;
        }
        Ok(shm)
    }

    /// Öffnet einen geerbten Block aus einem bereits besessenen Dateideskriptor (Worker-Seite).
    pub fn from_owned_fd(fd: OwnedFd) -> std::io::Result<Self> {
        // Engine und Plugin-Prozess müssen dasselbe Layout haben. Ein veralteter Worker
        // (nach einer Änderung an `Header` nicht neu gebaut) scheitert hier laut statt still.
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        if unsafe { libc::fstat(fd.as_raw_fd(), &mut st) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let falsch = |erwartet: usize| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("{LAYOUT_FEHLER}: Speicherblock hat {} Bytes, dieser Plugin-Prozess erwartet {erwartet}", st.st_size),
            )
        };
        let Ok(groesse) = usize::try_from(st.st_size) else {
            return Err(falsch(block_groesse(NEBEN_VORRAT_STANDARD)));
        };
        if groesse < std::mem::size_of::<Header>() {
            return Err(falsch(block_groesse(NEBEN_VORRAT_STANDARD)));
        }
        let shm = Self::map(fd, groesse)?;
        let h = shm.header();
        // Der Vorrat steht im Header; Größe muss genau dazu passen (sonst anderes Layout)
        let erwartet = (h.neben_vorrat as usize)
            .checked_mul(MAX_FRAMES * std::mem::size_of::<f32>())
            .and_then(|b| std::mem::size_of::<Header>().checked_add(b));
        if h.magic != MAGIC || erwartet != Some(groesse) {
            return Err(falsch(erwartet.unwrap_or(usize::MAX)));
        }
        Ok(shm)
    }

    /// Öffnet einen geerbten Block anhand eines rohen Dateideskriptors (Worker-Seite).
    ///
    /// # Safety
    /// `fd` muss ein gültiger, offener Dateideskriptor sein, dessen alleiniges Eigentum an
    /// diesen Aufruf übergeben wird (kein doppeltes Schließen, kein fremder FD).
    pub unsafe fn from_fd(fd: RawFd) -> std::io::Result<Self> {
        if fd < 0 {
            return Err(std::io::Error::from_raw_os_error(libc::EBADF));
        }
        let owned = unsafe { OwnedFd::from_raw_fd(fd) };
        Self::from_owned_fd(owned)
    }

    fn map(fd: OwnedFd, size: usize) -> std::io::Result<Self> {
        let p = unsafe {
            libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd.as_raw_fd(), 0)
        };
        if p == libc::MAP_FAILED {
            return Err(std::io::Error::last_os_error());
        }
        // Seiten sofort einlagern und sperren, damit im Audio-Thread kein Page-Fault passiert.
        // Scheitert das an der Grenze des Prozesses (`RLIMIT_MEMLOCK`, oft 8 MB: reicht für etwa
        // 35 Blöcke), läuft der Block ungesperrt; `gesperrt()` sagt es, der Host meldet es.
        let gesperrt = unsafe { libc::mlock(p, size) } == 0;
        let vorrat = size.saturating_sub(std::mem::size_of::<Header>()) / (MAX_FRAMES * std::mem::size_of::<f32>());
        Ok(Self { ptr: p as *mut Header, fd, groesse: size, vorrat, gesperrt })
    }

    /// Sind die Seiten dieses Blocks im Arbeitsspeicher gesperrt (`mlock` gelungen)?
    pub fn gesperrt(&self) -> bool {
        self.gesperrt
    }

    /// Prozesslokale Kanalanzahl für Neben-Busse (aus der eigenen Mapping-Größe berechnet).
    #[inline]
    pub fn neben_vorrat(&self) -> usize {
        self.vorrat
    }

    /// Rohzeiger auf Kanal `i` des Vorrats für Neben-Busse (`None` außerhalb von `self.vorrat`).
    /// Echtzeitfest; erzeugt keine `&mut`-Referenz (kein Aliasing-UB).
    /// Prüft ausschließlich gegen die prozesslokale Mapping-Größe, niemals gegen `header.neben_vorrat` (K2).
    #[inline]
    pub fn neben_kanal_ptr(&self, i: usize) -> Option<*mut f32> {
        if i >= self.vorrat {
            return None;
        }
        unsafe {
            let basis = (self.ptr as *mut u8).add(std::mem::size_of::<Header>()) as *mut [f32; MAX_FRAMES];
            Some(basis.add(i) as *mut f32)
        }
    }

    /// Kanal `i` des Vorrats für Neben-Busse (`None` außerhalb von `self.vorrat`). Echtzeitfest.
    /// Prüft ausschließlich gegen die prozesslokale Mapping-Größe, niemals gegen `header.neben_vorrat` (K2).
    ///
    /// # Safety
    /// Der Aufrufer muss sicherstellen, dass während der Lebensdauer der zurückgegebenen Referenz
    /// keine weitere Referenz (`&` oder `&mut`) auf Kanal `i` im eigenen Prozess besteht und der
    /// Partnerprozess nicht gleichzeitig auf Kanal `i` zugreift.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn neben_kanal(&self, i: usize) -> Option<&mut [f32; MAX_FRAMES]> {
        if i >= self.vorrat {
            return None;
        }
        unsafe {
            let basis = (self.ptr as *mut u8).add(std::mem::size_of::<Header>()) as *mut [f32; MAX_FRAMES];
            Some(&mut *basis.add(i))
        }
    }

    /// Kanal `i` des Vorrats nur lesend (`None` außerhalb von `self.vorrat`). Echtzeitfest.
    /// Prüft ausschließlich gegen die prozesslokale Mapping-Größe, niemals gegen `header.neben_vorrat` (K2).
    ///
    /// # Safety
    /// Der Aufrufer muss sicherstellen, dass während der Lebensdauer der zurückgegebenen Referenz
    /// kein gleichzeitiger Schreiber (eigener Prozess oder Partnerprozess) auf Kanal `i` existiert.
    pub unsafe fn neben_kanal_lesen(&self, i: usize) -> Option<&[f32; MAX_FRAMES]> {
        if i >= self.vorrat {
            return None;
        }
        unsafe {
            let basis = (self.ptr as *const u8).add(std::mem::size_of::<Header>()) as *const [f32; MAX_FRAMES];
            Some(&*basis.add(i))
        }
    }

    /// Neben-Eingänge des Plugins (beschrieben vom Worker vor `ready`).
    pub fn neben_eingaenge(&self) -> Vec<NebenBus> {
        let h = self.header();
        (0..h.neben_ein_anzahl()).filter_map(|b| h.neben_ein_bus(b)).collect()
    }

    /// Neben-Ausgänge des Plugins (beschrieben vom Worker vor `ready`).
    pub fn neben_ausgaenge(&self) -> Vec<NebenBus> {
        let h = self.header();
        (0..h.neben_aus_anzahl()).filter_map(|b| h.neben_aus_bus(b)).collect()
    }

    /// Worker: Neben-Busse beschreiben (vor `ready`). Kanalzahlen je Bus, wie das Plugin sie meldet.
    pub fn neben_beschreiben(&self, ein: &[u32], aus: &[u32]) {
        let h = self.header();
        let (e, a) = neben_aufteilen(ein, aus, self.vorrat);
        unsafe {
            std::ptr::copy_nonoverlapping(e.as_ptr(), h.neben_ein.get() as *mut NebenBus, e.len());
            std::ptr::copy_nonoverlapping(a.as_ptr(), h.neben_aus.get() as *mut NebenBus, a.len());
            *h.n_neben_ein.get() = e.len() as u32;
            *h.n_neben_aus.get() = a.len() as u32;
        }
    }

    pub fn raw_fd(&self) -> RawFd {
        self.fd.as_raw_fd()
    }

    /// Gemeinsamer Header als geteilte Referenz (kein `&mut Header`-Aliasing-UB, K2).
    pub fn header(&self) -> &Header {
        unsafe { &*self.ptr }
    }
}

impl Drop for Shm {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.ptr as *mut _, self.groesse) };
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
    h.send_ns.store(t0, Ordering::Relaxed);
    h.req.store(seq, Ordering::SeqCst);
    if h.worker_awake.load(Ordering::SeqCst) == 0 {
        futex_wake(&h.req);
    }
    Some((seq, t0))
}

/// Worker-Seite: auf neuen Block warten (mit Dekker-Flag gegen unnötige `futex_wake`-Syscalls).
#[inline]
pub fn worker_wait_req(h: &Header, last: u32, timeout: Duration) -> u32 {
    h.worker_awake.store(0, Ordering::SeqCst);
    let cur = h.req.load(Ordering::SeqCst);
    if cur != last || h.shutdown.load(Ordering::Acquire) != 0 {
        h.worker_awake.store(1, Ordering::Relaxed);
        return cur;
    }
    futex_wait(&h.req, last, Some(timeout));
    h.worker_awake.store(1, Ordering::Relaxed);
    h.req.load(Ordering::Acquire)
}

/// Worker-Seite: fertigen Block melden und die Engine nur wecken, wenn sie im Futex wartet.
#[inline]
pub fn worker_notify_done(h: &Header, seq: u32) {
    h.done.store(seq, Ordering::SeqCst);
    if h.engine_waiting.load(Ordering::SeqCst) != 0 {
        futex_wake(&h.done);
    }
}

/// Engine-Seite, Schritt 2: auf das Ergebnis warten, höchstens bis `t0 + deadline_ns`.
pub fn engine_wait(h: &Header, seq: u32, t0: u64, deadline_ns: u64) -> (Outcome, u64) {
    let deadline = t0.saturating_add(deadline_ns);
    let spin_until = t0.saturating_add(15_000).min(deadline);
    loop {
        let d = h.done.load(Ordering::Acquire);
        if d == seq {
            return (Outcome::Ok, now_ns().saturating_sub(t0));
        }
        let now = now_ns();
        if now >= deadline {
            return (Outcome::Late, now.saturating_sub(t0));
        }
        if now < spin_until {
            std::hint::spin_loop();
            continue;
        }
        h.engine_waiting.store(1, Ordering::SeqCst);
        let d2 = h.done.load(Ordering::SeqCst);
        if d2 == seq {
            h.engine_waiting.store(0, Ordering::Relaxed);
            return (Outcome::Ok, now_ns().saturating_sub(t0));
        }
        futex_wait(&h.done, d2, Some(Duration::from_nanos(deadline.saturating_sub(now))));
        h.engine_waiting.store(0, Ordering::Relaxed);
    }
}

/// Wie [`engine_wait`], endet aber sofort mit `Late`, sobald `lebt` falsch wird
/// (Plugin-Prozess tot). Die Aufsicht setzt `lebt` und weckt `done` per `futex_wake`,
/// damit ein Export mit langer Frist nicht bis zum Fristende hängt.
pub fn engine_wait_solange(h: &Header, seq: u32, t0: u64, deadline_ns: u64, lebt: &std::sync::atomic::AtomicBool) -> (Outcome, u64) {
    let deadline = t0.saturating_add(deadline_ns);
    // Nur in den ersten 15 µs nach `engine_send` aktiv warten (vermeidet N × 15 µs Spin bei mehreren Plugins)
    let spin_until = t0.saturating_add(15_000).min(deadline);
    loop {
        let d = h.done.load(Ordering::Acquire);
        if d == seq {
            return (Outcome::Ok, now_ns().saturating_sub(t0));
        }
        let now = now_ns();
        if now >= deadline || !lebt.load(Ordering::Acquire) {
            return (Outcome::Late, now.saturating_sub(t0));
        }
        if now < spin_until {
            std::hint::spin_loop();
            continue;
        }
        h.engine_waiting.store(1, Ordering::SeqCst);
        let d2 = h.done.load(Ordering::SeqCst);
        if d2 == seq {
            h.engine_waiting.store(0, Ordering::Relaxed);
            return (Outcome::Ok, now_ns().saturating_sub(t0));
        }
        if !lebt.load(Ordering::Acquire) {
            h.engine_waiting.store(0, Ordering::Relaxed);
            return (Outcome::Late, now_ns().saturating_sub(t0));
        }
        // höchstens 50 ms am Stück schlafen: falls das Wecken verloren geht, merkt die
        // Schleife den Tod trotzdem bald
        let rest = deadline.saturating_sub(now).min(50_000_000);
        futex_wait(&h.done, d2, Some(Duration::from_nanos(rest)));
        h.engine_waiting.store(0, Ordering::Relaxed);
    }
}

/// Engine-Seite: einen Block anfragen und mit Frist auf das Ergebnis warten.
/// `deadline_ns` ist die maximale Wartezeit. Gibt die Wartezeit (Rundlauf) in ns zurück.
pub fn engine_roundtrip(h: &Header, nframes: u32, deadline_ns: u64) -> (Outcome, u64) {
    let Some((seq, t0)) = engine_send(h, nframes) else {
        return (Outcome::Busy, 0);
    };
    engine_wait(h, seq, t0, deadline_ns)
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
    /// Fenster schwebend öffnen, mit Skalierungsfaktor des Monitors und Fenstertitel
    /// `above`: Fenster über allen anderen halten (`_NET_WM_STATE_ABOVE`); nur ohne KWin-Skript
    OpenWindow {
        scale: f64,
        title: String,
        #[serde(default)]
        above: bool,
    },
    /// Parameterliste mit Name, Wert, Standard, Text, Stufen (in `info.params`)
    Params,
    /// Plugin neu aktivieren wie bei CLAP `request_restart` (deactivate/activate); für Tests
    Reactivate,
    /// Anzeige eines Parameters für den normierten Wert `value` (0…1), ohne den Parameter zu
    /// ändern. Antwort in `info.text`, bei VST3 mit Einheit wie in [`Request::Params`].
    /// Für den Messplatz (OSY-63).
    ParamText { id: u32, value: f64 },
    /// Anzeigetext in einen normierten Wert umrechnen, ohne den Parameter zu ändern. Antwort in
    /// `info.value`; Fehler, wenn das Plugin Text nicht umrechnen kann. Für den Messplatz (OSY-63).
    ParamValue { id: u32, text: String },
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falsches_layout_scheitert_laut() {
        let name = std::ffi::CString::new("osynth-test").unwrap();
        let fd = unsafe { libc::memfd_create(name.as_ptr(), 0) };
        assert!(fd >= 0);
        assert_eq!(unsafe { libc::ftruncate(fd, 4096) }, 0);
        let e = unsafe { Shm::from_fd(fd) }.err().expect("muss scheitern");
        assert!(e.to_string().contains("neu bauen"), "{e}");
    }

    #[test]
    fn from_fd_weist_negativen_fd_ab() {
        let e = unsafe { Shm::from_fd(-1) }.err().expect("negativer FD muss scheitern");
        assert_eq!(e.raw_os_error(), Some(libc::EBADF));
    }

    /// OSY-90: Ein Block meldet, ob `mlock` gelungen ist. Vorher wurde das Ergebnis verworfen
    /// und der Block lief still ungesperrt weiter. Mit der üblichen Grenze (8 MB) gelingt es;
    /// der Fall „Grenze erschöpft“ läuft in einem eigenen Prozess, damit die auf null gesetzte
    /// Grenze die anderen Tests nicht trifft.
    #[test]
    fn mlock_ergebnis_wird_gemeldet() {
        let mut r = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
        assert_eq!(unsafe { libc::getrlimit(libc::RLIMIT_MEMLOCK, &mut r) }, 0);
        if r.rlim_cur >= block_groesse(NEBEN_VORRAT_STANDARD) as u64 {
            assert!(Shm::create("osynth-test-mlock", 48000).unwrap().gesperrt(), "Grenze reicht, mlock muss gelingen");
        }
        // Kindprozess: Grenze 0, dann darf `gesperrt()` nicht „ja“ sagen
        let pid = unsafe { libc::fork() };
        assert!(pid >= 0);
        if pid == 0 {
            let null = libc::rlimit { rlim_cur: 0, rlim_max: r.rlim_max };
            let code = if unsafe { libc::setrlimit(libc::RLIMIT_MEMLOCK, &null) } != 0 {
                2
            } else {
                match Shm::create("osynth-test-mlock-0", 48000) {
                    Ok(s) if !s.gesperrt() => 0,
                    Ok(_) => 1,
                    Err(_) => 3,
                }
            };
            unsafe { libc::_exit(code) };
        }
        let mut status = 0;
        assert_eq!(unsafe { libc::waitpid(pid, &mut status, 0) }, pid);
        assert!(libc::WIFEXITED(status));
        // 1 nur, wenn der Prozess trotz Grenze 0 sperren darf (CAP_IPC_LOCK, z. B. als root)
        let code = libc::WEXITSTATUS(status);
        let darf_immer = unsafe { libc::geteuid() } == 0;
        assert!(code == 0 || (code == 1 && darf_immer), "Kindprozess endete mit {code}");
    }

    #[test]
    fn neben_busse_aufteilen() {
        // Sidechain stereo + mono, dann 3 Stereo-Ausgänge in 8 Kanälen
        let (e, a) = neben_aufteilen(&[2, 1], &[2, 2, 2], 8);
        assert_eq!(e.iter().map(|b| (b.erster, b.im_vorrat)).collect::<Vec<_>>(), [(0, 2), (2, 1)]);
        assert_eq!(a.iter().map(|b| (b.erster, b.im_vorrat)).collect::<Vec<_>>(), [(3, 2), (5, 2), (7, 1)]);
        assert_eq!(a[2].kanaele, 2);
        let (_, a) = neben_aufteilen(&[], &[2], 0);
        assert_eq!(a[0].im_vorrat, 0);
    }

    #[test]
    fn vorrat_im_block() {
        let a = Shm::create_mit_vorrat("osynth-test", 48000, 4).unwrap();
        a.neben_beschreiben(&[2], &[2]);
        unsafe { a.neben_kanal(3).unwrap()[5] = 0.25 };
        assert!(unsafe { a.neben_kanal(4) }.is_none());
        assert!(a.neben_kanal_ptr(3).is_some());
        assert!(a.neben_kanal_ptr(4).is_none());
        let fd = unsafe { libc::dup(a.raw_fd()) };
        let b = unsafe { Shm::from_fd(fd) }.unwrap();
        assert_eq!(b.neben_eingaenge().len(), 1);
        assert_eq!(b.neben_ausgaenge()[0].erster, 2);
        assert_eq!(unsafe { b.neben_kanal_lesen(3).unwrap()[5] }, 0.25);
    }

    #[test]
    fn passendes_layout_geht() {
        let a = Shm::create("osynth-test", 48000).unwrap();
        let fd = unsafe { libc::dup(a.raw_fd()) };
        let b = Shm::from_owned_fd(unsafe { OwnedFd::from_raw_fd(fd) }).unwrap();
        assert_eq!(b.header().sample_rate, 48000);
    }

    #[test]
    fn neben_vorrat_manipulation_ausgesperrt() {
        // K2: Ein fehlerhafter Worker überschreibt `neben_vorrat` im gemeinsamen Header.
        // Der Host darf diesem Feld nicht vertrauen und muss weiterhin gegen `self.vorrat` prüfen.
        let shm = Shm::create_mit_vorrat("osynth-test-k2", 48000, 1).unwrap();
        assert_eq!(shm.neben_vorrat(), 1);
        assert!(unsafe { shm.neben_kanal(0) }.is_some());
        assert!(unsafe { shm.neben_kanal(1) }.is_none());
        assert!(shm.neben_kanal_ptr(0).is_some());
        assert!(shm.neben_kanal_ptr(1).is_none());
        unsafe {
            let p = shm.header() as *const Header as *mut Header;
            (*p).neben_vorrat = 4096;
        }
        assert!(unsafe { shm.neben_kanal(1) }.is_none());
        assert!(unsafe { shm.neben_kanal(2048) }.is_none());
        assert!(shm.neben_kanal_ptr(1).is_none());
        assert!(shm.neben_kanal_ptr(2048).is_none());
    }

    #[test]
    fn evring_ueberlebt_korrupte_indizes() {
        let shm = Shm::create_mit_vorrat("osynth-test-evring", 48000, 0).unwrap();
        let ring = &shm.header().ring_main;
        let mut lokal = 0u32;
        assert!(ring.push(OutEv { art: OUT_PARAM, id: 1, wert: 0.5 }));
        assert_eq!(ring.pop_lokal(&mut lokal).map(|e| e.id), Some(1));
        assert!(ring.pop_lokal(&mut lokal).is_none());

        // Bösartiger Worker verstellt `schreib` weit nach vorn (Überlauf > RING_SLOTS)
        ring.schreib.store(u32::MAX, Ordering::Release);
        let mut anzahl = 0usize;
        while ring.pop_lokal(&mut lokal).is_some() {
            anzahl += 1;
            assert!(anzahl <= RING_SLOTS + 2, "Endlosschleife bei korruptem EvRing!");
        }
        assert!(anzahl <= RING_SLOTS);
    }

    #[test]
    fn shm_name_mit_nul_und_ueberlaenge() {
        let langer_name = format!("osynth\0test-{}", "ä".repeat(200));
        let shm = Shm::create_mit_vorrat(&langer_name, 48000, 0).expect("sanitisierter SHM-Name muss klappen");
        assert_eq!(shm.header().sample_rate, 48000);
    }
}
