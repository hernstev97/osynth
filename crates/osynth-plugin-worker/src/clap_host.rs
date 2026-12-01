//! CLAP-Hosting über clack-host (sichere Rust-Hülle um die CLAP-C-Schnittstelle).
//!
//! Parameter: Die Engine spricht normiert (0…1), CLAP in „plain“-Werten zwischen `min` und `max`.
//! Die Umrechnung steht in [`ParamTable`] (vorab angelegt, im Audio-Thread nur Nachschlagen).
use crate::runloop::{ClapFired, RunLoopRef, Target};
use crate::x11win::X11Window;
use crate::{AudioProc, MainSide};
use clack_extensions::audio_ports::{AudioPortFlags, AudioPortInfoBuffer, AudioPortRescanFlags, HostAudioPorts, HostAudioPortsImpl, PluginAudioPorts};
use clack_extensions::gui::{GuiApiType, GuiConfiguration, GuiSize, HostGui, HostGuiImpl, PluginGui, Window as ClapWindow};
use clack_extensions::latency::{HostLatency, HostLatencyImpl, PluginLatency};
use clack_extensions::log::{HostLog, HostLogImpl, LogSeverity};
use clack_extensions::note_ports::{HostNotePorts, HostNotePortsImpl, NoteDialect, NoteDialects, NotePortInfoBuffer, NotePortRescanFlags, PluginNotePorts};
use clack_extensions::params::{HostParams, HostParamsImplMainThread, HostParamsImplShared, ParamClearFlags, ParamInfoBuffer, ParamInfoFlags, ParamRescanFlags, PluginParams};
use clack_extensions::posix_fd::{FdFlags, HostPosixFd, HostPosixFdImpl, PluginPosixFd};
use clack_extensions::state::{HostState, HostStateImpl, PluginState};
use clack_extensions::timer::{HostTimer, HostTimerImpl, PluginTimer, TimerId};
use clack_host::events::event_types::{MidiEvent, NoteExpressionEvent, NoteOffEvent, NoteOnEvent, ParamValueEvent, TransportEvent, TransportFlags};
use clack_host::events::{EventFlags, EventHeader, Match};
use clack_host::prelude::*;
use clack_host::utils::{BeatTime, SecondsTime};
use osynth_ipc::Header;
use std::cell::{Cell, RefCell};
use std::ffi::CString;
use std::os::fd::RawFd;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub struct OsHost;

pub struct Shared {
    callback: AtomicBool,
    /// Plugin möchte neue Fenstergröße (Breite << 32 | Höhe), 0 = nichts
    resize_req: AtomicU64,
    /// schwebendes Plugin-Fenster wurde geschlossen
    gui_closed: AtomicBool,
    restart_req: AtomicBool,
}
impl<'a> SharedHandler<'a> for Shared {
    fn request_restart(&self) {
        self.restart_req.store(true, Ordering::Release);
    }
    fn request_process(&self) {}
    fn request_callback(&self) {
        self.callback.store(true, Ordering::Release);
    }
}
impl HostLogImpl for Shared {
    fn log(&self, severity: LogSeverity, message: &str) {
        eprintln!("[clap-plugin {severity:?}] {message}");
    }
}
impl HostParamsImplShared for Shared {
    /// Plugin hat Parameter geändert (meist im Fenster) und will sie loswerden. Ist das Plugin
    /// aktiv, gehört `flush` in den Audio-Thread: wir wecken ihn. Kommen ohnehin Blöcke, erledigt
    /// `process` den Abgleich.
    fn request_flush(&self) {
        if let Some(h) = crate::header() {
            h.flush_req.store(1, Ordering::Release);
            osynth_ipc::futex_wake(&h.req);
        }
    }
}
impl HostGuiImpl for Shared {
    fn resize_hints_changed(&self) {}
    fn request_resize(&self, s: GuiSize) -> Result<(), HostError> {
        self.resize_req.store(((s.width as u64) << 32) | s.height as u64, Ordering::Release);
        Ok(())
    }
    fn request_show(&self) -> Result<(), HostError> {
        Ok(())
    }
    fn request_hide(&self) -> Result<(), HostError> {
        Ok(())
    }
    fn closed(&self, _was_destroyed: bool) {
        self.gui_closed.store(true, Ordering::Release);
    }
}

pub struct MainThread {
    rl: RunLoopRef,
    latency_changed: Cell<bool>,
}
impl<'a> MainThreadHandler<'a> for MainThread {}
impl HostTimerImpl for MainThread {
    fn register_timer(&self, period_ms: u32) -> Result<TimerId, HostError> {
        let id = self.rl.next_clap_timer_id();
        self.rl.add_timer(period_ms as u64, Target::ClapTimer(id));
        Ok(TimerId(id))
    }
    fn unregister_timer(&self, id: TimerId) -> Result<(), HostError> {
        self.rl.remove_timer(id.0);
        Ok(())
    }
}
impl HostPosixFdImpl for MainThread {
    fn register_fd(&self, fd: RawFd, _f: FdFlags) -> Result<(), HostError> {
        self.rl.add_fd(fd, Target::ClapFd);
        Ok(())
    }
    fn modify_fd(&self, _fd: RawFd, _f: FdFlags) -> Result<(), HostError> {
        Ok(())
    }
    fn unregister_fd(&self, fd: RawFd) -> Result<(), HostError> {
        self.rl.remove_fd(fd);
        Ok(())
    }
}
impl HostStateImpl for MainThread {
    fn mark_dirty(&self) {
        crate::melde(osynth_ipc::OUT_ZUSTAND, 0, 0.0);
    }
}
impl HostLatencyImpl for MainThread {
    fn changed(&self) {
        self.latency_changed.set(true);
    }
}
impl HostParamsImplMainThread for MainThread {
    fn rescan(&self, _f: ParamRescanFlags) {
        crate::melde(osynth_ipc::OUT_PARAMS_NEU, 0, 0.0);
    }
    fn clear(&self, _id: ClapId, _f: ParamClearFlags) {}
}
impl HostAudioPortsImpl for MainThread {
    fn is_rescan_flag_supported(&self, _f: AudioPortRescanFlags) -> bool {
        false
    }
    fn rescan(&self, _f: AudioPortRescanFlags) {}
}
impl HostNotePortsImpl for MainThread {
    fn supported_dialects(&self) -> NoteDialects {
        NoteDialects::CLAP | NoteDialects::MIDI
    }
    fn rescan(&self, _f: NotePortRescanFlags) {}
}

impl HostHandlers for OsHost {
    type Shared<'a> = Shared;
    type MainThread<'a> = MainThread;
    type AudioProcessor<'a> = ();
    fn declare_extensions(builder: &mut HostExtensions<Self>, _shared: &Self::Shared<'_>) {
        builder
            .register::<HostLog>()
            .register::<HostTimer>()
            .register::<HostPosixFd>()
            .register::<HostState>()
            .register::<HostLatency>()
            .register::<HostParams>()
            .register::<HostGui>()
            .register::<HostAudioPorts>()
            .register::<HostNotePorts>();
    }
}

/// Wertebereiche aller Parameter, nach ID sortiert (Nachschlagen ohne Reservierung).
#[derive(Clone, Default)]
pub struct ParamTable(Arc<Vec<(u32, f64, f64)>>);
impl ParamTable {
    fn range(&self, id: u32) -> Option<(f64, f64)> {
        self.0.binary_search_by_key(&id, |p| p.0).ok().map(|i| (self.0[i].1, self.0[i].2))
    }
    fn to_plain(&self, id: u32, norm: f64) -> f64 {
        match self.range(id) {
            Some((lo, hi)) => lo + norm.clamp(0.0, 1.0) * (hi - lo),
            None => norm,
        }
    }
    fn to_norm(&self, id: u32, plain: f64) -> f64 {
        match self.range(id) {
            Some((lo, hi)) if hi > lo => ((plain - lo) / (hi - lo)).clamp(0.0, 1.0),
            _ => plain,
        }
    }
}

pub struct ClapMain {
    instance: Rc<RefCell<PluginInstance<OsHost>>>,
    _entry: PluginEntry,
    name: String,
    id: String,
    rl: RunLoopRef,
    win: Option<X11Window>,
    gui_open: bool,
    gui_floating: bool,
    ports: (Vec<u32>, Vec<u32>),
    latency: u32,
    table: ParamTable,
    neu: NeuMain,
    sr: f64,
}

/// Neuaktivierung (CLAP `request_restart`): der Prozessor wandert über zwei vorab angelegte
/// Ringe vom Audio-Thread zum Hauptthread (deactivate/activate) und zurück. Ohne Sperre und
/// ohne Reservierung im Audio-Thread.
struct NeuMain {
    abgeben: Arc<AtomicBool>,
    von_audio: rtrb::Consumer<StoppedPluginAudioProcessor<OsHost>>,
    zum_audio: rtrb::Producer<StoppedPluginAudioProcessor<OsHost>>,
    laeuft: bool,
    t0: u64,
}
struct NeuAudio {
    abgeben: Arc<AtomicBool>,
    zum_main: rtrb::Producer<StoppedPluginAudioProcessor<OsHost>>,
    von_main: rtrb::Consumer<StoppedPluginAudioProcessor<OsHost>>,
}

pub struct ClapAudio {
    /// `None` während einer Neuaktivierung
    proc_: Option<PluginAudioProcessor<OsHost>>,
    neu: NeuAudio,
    params: Option<PluginParams>,
    table: ParamTable,
    ev_in: EventBuffer,
    ev_out: EventBuffer,
    in_ports: AudioPorts,
    out_ports: AudioPorts,
    ports: (Vec<u32>, Vec<u32>),
    main_in: Option<usize>,
    main_out: Option<usize>,
    /// Noten im CLAP-Dialekt senden (sonst als MIDI)
    clap_notes: bool,
    has_note_port: bool,
    /// Noten-Eingang ohne MIDI-Dialekt: Regler als Noten-Expression, Pedal nachgebildet (OSY-24)
    nur_clap: bool,
    regler: crate::clap_regler::Uebersetzer,
    scratch_in: Vec<Vec<f32>>,
    scratch_out: Vec<Vec<f32>>,
    /// Vorab allokierte Zeiger-Vektoren für alle Ein-/Ausgangskanäle (auch > 32 Kanäle, K6; null RT-Allokation).
    in_ptr: Vec<usize>,
    out_ptr: Vec<usize>,
    steady: u64,
    sort_buf: Box<[osynth_ipc::Ev; osynth_ipc::MAX_EVENTS]>,
    sr: f64,
    own_pos: i64,
}

fn param_table(inst: &mut PluginInstance<OsHost>) -> ParamTable {
    let h = inst.plugin_handle();
    let mut v = Vec::new();
    if let Some(p) = h.get_extension::<PluginParams>() {
        let mut buf = ParamInfoBuffer::new();
        for i in 0..p.count(&h) {
            if let Some(info) = p.get_info(&h, i, &mut buf) {
                v.push((info.id.get(), info.min_value, info.max_value));
            }
        }
    }
    v.sort_by_key(|p| p.0);
    ParamTable(Arc::new(v))
}

pub fn load(path: &str, id: Option<&str>, sr: f64, rl: RunLoopRef) -> Result<(Box<dyn MainSide>, Box<dyn AudioProc>), String> {
    let entry = unsafe { PluginEntry::load(path) }.map_err(|e| format!("Laden: {e:?}"))?;
    let factory = entry.get_plugin_factory().ok_or("keine Plugin-Factory")?;
    let mut chosen: Option<(CString, String)> = None;
    for d in factory.plugin_descriptors() {
        let pid = d.id().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let name = d.name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        if id.map(|x| x == pid).unwrap_or(true) {
            chosen = Some((CString::new(pid).unwrap(), name));
            break;
        }
    }
    let (pid, name) = chosen.ok_or("Plugin-ID nicht gefunden")?;
    let host_info = HostInfo::new("OSYNTH", "Steven", "https://localhost", "0.1").map_err(|e| format!("{e:?}"))?;
    let rl2 = rl.clone();
    let mut instance = PluginInstance::<OsHost>::new(
        |_| Shared { callback: AtomicBool::new(false), resize_req: AtomicU64::new(0), gui_closed: AtomicBool::new(false), restart_req: AtomicBool::new(false) },
        move |_| MainThread { rl: rl2, latency_changed: Cell::new(false) },
        &entry,
        &pid,
        &host_info,
    )
    .map_err(|e| format!("Instanz: {e:?}"))?;

    // Audio-Ports abfragen; je Richtung den Haupt-Port (IS_MAIN, sonst den ersten) nutzen
    let mut ports = (Vec::new(), Vec::new());
    let (mut main_in, mut main_out) = (None, None);
    let (mut clap_notes, mut has_note_port, mut nur_clap) = (false, false, false);
    {
        let h = instance.plugin_handle();
        if let Some(ap) = h.get_extension::<PluginAudioPorts>() {
            let mut buf = AudioPortInfoBuffer::new();
            for is_in in [true, false] {
                for i in 0..ap.count(&h, is_in) {
                    let (ch, main) = ap.get(&h, i, is_in, &mut buf).map(|p| (p.channel_count, p.flags.contains(AudioPortFlags::IS_MAIN))).unwrap_or((2, i == 0));
                    let (list, m) = if is_in { (&mut ports.0, &mut main_in) } else { (&mut ports.1, &mut main_out) };
                    if main && m.is_none() {
                        *m = Some(list.len());
                    }
                    list.push(ch);
                }
            }
        }
        if main_in.is_none() && !ports.0.is_empty() {
            main_in = Some(0);
        }
        if main_out.is_none() && !ports.1.is_empty() {
            main_out = Some(0);
        }
        if let Some(np) = h.get_extension::<PluginNotePorts>() {
            let mut buf = NotePortInfoBuffer::new();
            if np.count(&h, true) > 0 {
                has_note_port = true;
                if let Some(info) = np.get(&h, 0, true, &mut buf) {
                    clap_notes = info.supported_dialects.supports(NoteDialect::Clap) && (info.preferred_dialect != Some(NoteDialect::Midi) || !info.supported_dialects.supports(NoteDialect::Midi));
                    nur_clap = clap_notes && !info.supported_dialects.supports(NoteDialect::Midi) && !info.supported_dialects.supports(NoteDialect::MidiMpe);
                }
            }
        }
    }
    let table = param_table(&mut instance);
    let params_ext = instance.plugin_handle().get_extension::<PluginParams>();
    let cfg = PluginAudioConfiguration { sample_rate: sr, min_frames_count: 1, max_frames_count: osynth_ipc::MAX_FRAMES as u32 };
    let stopped = instance.activate(|_, _| (), cfg).map_err(|e| format!("Aktivieren: {e:?}"))?;
    let latency = {
        let h = instance.plugin_handle();
        h.get_extension::<PluginLatency>().map(|l| l.get(&h)).unwrap_or(0)
    };
    if let Some(h) = crate::header() {
        h.plugin_latency.store(latency, Ordering::Release);
    }
    // Neben-Busse (alle Ports außer dem Haupt-Port, in Plugin-Reihenfolge) melden
    let neben = |v: &[u32], m: Option<usize>| -> Vec<u32> { v.iter().enumerate().filter(|(i, _)| Some(*i) != m).map(|(_, c)| *c).collect() };
    crate::neben_melden(&neben(&ports.0, main_in), &neben(&ports.1, main_out));
    let tin: usize = ports.0.iter().map(|c| *c as usize).sum();
    let tout: usize = ports.1.iter().map(|c| *c as usize).sum();
    let abgeben = Arc::new(AtomicBool::new(false));
    let (zum_main, von_audio) = rtrb::RingBuffer::new(1);
    let (zum_audio, von_main) = rtrb::RingBuffer::new(1);
    let audio = ClapAudio {
        proc_: Some(stopped.into()),
        neu: NeuAudio { abgeben: abgeben.clone(), zum_main, von_main },
        params: params_ext,
        table: table.clone(),
        ev_in: EventBuffer::with_capacity(1024),
        ev_out: EventBuffer::with_capacity(1024),
        in_ports: AudioPorts::with_capacity(tin.max(2), ports.0.len().max(1)),
        out_ports: AudioPorts::with_capacity(tout.max(2), ports.1.len().max(1)),
        scratch_in: (0..tin.max(2)).map(|_| vec![0.0; osynth_ipc::MAX_FRAMES]).collect(),
        scratch_out: (0..tout.max(2)).map(|_| vec![0.0; osynth_ipc::MAX_FRAMES]).collect(),
        in_ptr: vec![0usize; tin.max(2)],
        out_ptr: vec![0usize; tout.max(2)],
        ports: ports.clone(),
        main_in,
        main_out,
        clap_notes,
        has_note_port,
        nur_clap,
        regler: Default::default(),
        steady: 0,
        sort_buf: Box::new([osynth_ipc::Ev::default(); osynth_ipc::MAX_EVENTS]),
        sr,
        own_pos: 0,
    };
    let main = ClapMain {
        instance: Rc::new(RefCell::new(instance)),
        _entry: entry,
        name,
        id: pid.to_string_lossy().to_string(),
        rl,
        win: None,
        gui_open: false,
        gui_floating: false,
        ports,
        latency,
        table,
        neu: NeuMain { abgeben, von_audio, zum_audio, laeuft: false, t0: 0 },
        sr,
    };
    Ok((Box::new(main), Box::new(audio)))
}

impl ClapMain {
    /// Kanalzahlen der Neben-Ein- und -Ausgänge (alle Ports außer dem Haupt-Port)
    fn neben(&self) -> (Vec<u32>, Vec<u32>) {
        match crate::shm() {
            Some(s) => (
                s.neben_eingaenge().into_iter().map(|b| b.kanaele).collect(),
                s.neben_ausgaenge().into_iter().map(|b| b.kanaele).collect(),
            ),
            None => (Vec::new(), Vec::new()),
        }
    }

    fn gui_supported(&mut self) -> Option<serde_json::Value> {
        let mut inst = self.instance.borrow_mut();
        let h = inst.plugin_handle();
        h.get_extension::<PluginGui>().map(|g| {
            let mut m = serde_json::Map::new();
            for (api, n) in [(GuiApiType::X11, "x11"), (GuiApiType::WAYLAND, "wayland")] {
                for floating in [false, true] {
                    let k = format!("{n}_{}", if floating { "schwebend" } else { "eingebettet" });
                    m.insert(k, serde_json::json!(g.is_api_supported(&h, GuiConfiguration { api_type: api, is_floating: floating })));
                }
            }
            serde_json::Value::Object(m)
        })
    }
}

impl MainSide for ClapMain {
    fn info(&mut self) -> serde_json::Value {
        let gui = self.gui_supported();
        let mut inst = self.instance.borrow_mut();
        let h = inst.plugin_handle();
        let mut params = Vec::new();
        if let Some(p) = h.get_extension::<PluginParams>() {
            let mut buf = ParamInfoBuffer::new();
            for i in 0..p.count(&h).min(200) {
                if let Some(info) = p.get_info(&h, i, &mut buf) {
                    let id = info.id;
                    let name = String::from_utf8_lossy(info.name).trim_end_matches('\0').to_string();
                    let (min, max) = (info.min_value, info.max_value);
                    let v = p.get_value(&h, id);
                    params.push(serde_json::json!({"id": id.get(), "name": name, "value": v, "min": min, "max": max}));
                }
            }
        }
        serde_json::json!({
            "format": "clap", "name": self.name, "id": self.id, "latency_samples": self.latency,
            "audio_ports_in": self.ports.0, "audio_ports_out": self.ports.1,
            "neben_eingaenge": self.neben().0, "neben_ausgaenge": self.neben().1,
            "params": params, "gui_api": gui,
        })
    }
    fn params(&mut self) -> Vec<serde_json::Value> {
        let mut inst = self.instance.borrow_mut();
        let h = inst.plugin_handle();
        let mut out = Vec::new();
        let Some(p) = h.get_extension::<PluginParams>() else { return out };
        let mut buf = ParamInfoBuffer::new();
        let mut tbuf = [0u8; 256];
        for i in 0..p.count(&h) {
            let Some(info) = p.get_info(&h, i, &mut buf) else { continue };
            if info.flags.contains(ParamInfoFlags::IS_HIDDEN) {
                continue;
            }
            let id = info.id;
            let name = String::from_utf8_lossy(info.name).trim_end_matches('\0').to_string();
            let (lo, hi) = (info.min_value, info.max_value);
            let norm = |x: f64| if hi > lo { ((x - lo) / (hi - lo)).clamp(0.0, 1.0) } else { x };
            let plain = p.get_value(&h, id).unwrap_or(info.default_value);
            let text = p.value_to_text(&h, id, plain, &mut tbuf).map(|b| String::from_utf8_lossy(b).trim_end_matches('\0').to_string()).unwrap_or_default();
            let steps = if info.flags.contains(ParamInfoFlags::IS_STEPPED) { (hi - lo).round().max(0.0) as u32 } else { 0 };
            out.push(serde_json::json!({
                "id": id.get(), "name": name, "value": norm(plain), "default": norm(info.default_value),
                "text": text, "steps": steps, "automatable": info.flags.contains(ParamInfoFlags::IS_AUTOMATABLE),
                "min": lo, "max": hi,
            }));
        }
        out
    }
    fn param_text(&mut self, id: u32, value: f64) -> Result<String, String> {
        let (lo, hi) = self.table.range(id).ok_or(format!("Parameter {id} gibt es nicht"))?;
        let cid = ClapId::from_raw(id).ok_or("ungültige Parameter-ID")?;
        let mut inst = self.instance.borrow_mut();
        let h = inst.plugin_handle();
        let p = h.get_extension::<PluginParams>().ok_or("Plugin hat keine Parameter")?;
        let plain = lo + value.clamp(0.0, 1.0) * (hi - lo);
        let mut tbuf = [0u8; 256];
        p.value_to_text(&h, cid, plain, &mut tbuf)
            .map(|b| String::from_utf8_lossy(b).trim_end_matches('\0').to_string())
            .map_err(|_| format!("Plugin liefert keine Anzeige für Parameter {id}"))
    }
    fn param_value(&mut self, id: u32, text: &str) -> Result<f64, String> {
        self.table.range(id).ok_or(format!("Parameter {id} gibt es nicht"))?;
        let cid = ClapId::from_raw(id).ok_or("ungültige Parameter-ID")?;
        let ctext = CString::new(text.replace('\0', "")).map_err(|e| e.to_string())?;
        let mut inst = self.instance.borrow_mut();
        let h = inst.plugin_handle();
        let p = h.get_extension::<PluginParams>().ok_or("Plugin hat keine Parameter")?;
        let plain = p.text_to_value(&h, cid, &ctext).ok_or(format!("Plugin kann „{text}“ nicht in einen Wert umrechnen"))?;
        Ok(self.table.to_norm(id, plain))
    }
    fn get_state(&mut self) -> Result<Vec<u8>, String> {
        let mut inst = self.instance.borrow_mut();
        let h = inst.plugin_handle();
        let st = h.get_extension::<PluginState>().ok_or("Plugin hat keine state-Erweiterung")?;
        let mut out = Vec::new();
        st.save(&h, &mut out).map_err(|e| format!("{e:?}"))?;
        Ok(out)
    }
    fn set_state(&mut self, d: &[u8]) -> Result<(), String> {
        let mut inst = self.instance.borrow_mut();
        let h = inst.plugin_handle();
        let st = h.get_extension::<PluginState>().ok_or("Plugin hat keine state-Erweiterung")?;
        let mut r: &[u8] = d;
        st.load(&h, &mut r).map_err(|e| format!("{e:?}"))?;
        // W1: Latenz nach dem Laden eines Presets sofort neu abfragen (z. B. Linear Phase / Oversampling)
        if let Some(lat_ext) = h.get_extension::<PluginLatency>() {
            let l = lat_ext.get(&h);
            if l != self.latency {
                self.latency = l;
                if let Some(sh) = crate::header() {
                    sh.plugin_latency.store(l, Ordering::Release);
                }
                crate::melde(osynth_ipc::OUT_LATENZ, 0, l as f64);
            }
        }
        Ok(())
    }
    fn open_window(&mut self, rl: &RunLoopRef, scale: f64, title: &str) -> Result<serde_json::Value, String> {
        if self.gui_open {
            if let Some(w) = &self.win {
                w.raise();
            } else {
                let mut inst = self.instance.borrow_mut();
                let h = inst.plugin_handle();
                if let Some(g) = h.get_extension::<PluginGui>() {
                    let _ = g.show(&h);
                }
            }
            return Ok(serde_json::json!({"schon_offen": true}));
        }
        let mut inst = self.instance.borrow_mut();
        let h = inst.plugin_handle();
        let g = h.get_extension::<PluginGui>().ok_or("Plugin hat kein Fenster")?;
        let ctitle = CString::new(title.replace('\0', "")).unwrap();
        // Wayland ist nur schwebend vorgesehen; wenn das Plugin es kann, nehmen wir es.
        let wl = GuiConfiguration { api_type: GuiApiType::WAYLAND, is_floating: true };
        if g.is_api_supported(&h, wl) {
            g.create(&h, wl).map_err(|e| format!("{e:?}"))?;
            if scale > 0.0 {
                let _ = g.set_scale(&h, scale);
            }
            g.suggest_title(&h, &ctitle);
            g.show(&h).map_err(|e| format!("{e:?}"))?;
            self.gui_open = true;
            self.gui_floating = true;
            return Ok(serde_json::json!({"api": "wayland", "floating": true, "title": title}));
        }
        let x11 = GuiConfiguration { api_type: GuiApiType::X11, is_floating: false };
        if !g.is_api_supported(&h, x11) {
            return Err("weder Wayland (schwebend) noch X11 (eingebettet)".into());
        }
        g.create(&h, x11).map_err(|e| format!("create: {e:?}"))?;
        let scale_ok = if scale > 0.0 { Some(g.set_scale(&h, scale).is_ok()) } else { None };
        let size = g.get_size(&h).unwrap_or(GuiSize { width: 600, height: 400 });
        let resizable = g.can_resize(&h);
        let win = X11Window::new(title, size.width as u16, size.height as u16, resizable)?;
        rl.add_extra_fd(win.fd());
        if let Err(e) = unsafe { g.set_parent(&h, ClapWindow::from_x11_handle(win.window as _)) } {
            rl.remove_extra_fd(win.fd());
            return Err(format!("set_parent: {e:?}"));
        }
        g.show(&h).ok();
        let wid = win.window;
        self.win = Some(win);
        self.gui_open = true;
        self.gui_floating = false;
        Ok(serde_json::json!({"api": "x11", "floating": false, "x11_window": wid, "size": [size.width, size.height], "scale": scale, "scale_accepted": scale_ok, "resizable": resizable, "title": title}))
    }
    fn close_gui(&mut self) {
        if self.gui_open {
            let mut inst = self.instance.borrow_mut();
            let h = inst.plugin_handle();
            if let Some(g) = h.get_extension::<PluginGui>() {
                g.destroy(&h);
            }
            self.gui_open = false;
        }
        // K1: X11-FD vor dem Schließen aus der RunLoop entfernen (sonst 100 % CPU POLLNVAL-Spin)
        if let Some(w) = self.win.take() {
            self.rl.remove_extra_fd(w.fd());
        }
    }
    fn idle(&mut self) {
        let fired = self.rl.take_clap_fired();
        let (cb, resize, closed, restart) = {
            let inst = self.instance.borrow();
            inst.access_shared_handler(|s: &Shared| {
                (s.callback.swap(false, Ordering::AcqRel), s.resize_req.swap(0, Ordering::AcqRel), s.gui_closed.swap(false, Ordering::AcqRel), s.restart_req.swap(false, Ordering::AcqRel))
            })
        };
        if cb {
            self.instance.borrow_mut().call_on_main_thread_callback();
        }
        if restart && !self.neu.laeuft {
            // Prozessor vom Audio-Thread anfordern; der Platz spielt solange ohne Plugin
            self.neu.laeuft = true;
            self.neu.t0 = osynth_ipc::now_ns();
            self.neu.abgeben.store(true, Ordering::Release);
            if let Some(h) = crate::header() {
                osynth_ipc::futex_wake(&h.req);
            }
        }
        if let Ok(stopped) = self.neu.von_audio.pop() {
            let cfg = PluginAudioConfiguration { sample_rate: self.sr, min_frames_count: 1, max_frames_count: osynth_ipc::MAX_FRAMES as u32 };
            let mut inst = self.instance.borrow_mut();
            inst.deactivate(stopped);
            match inst.activate(|_, _| (), cfg) {
                Ok(neu) => {
                    let _ = self.neu.zum_audio.push(neu);
                    // Audio-Thread wecken: während der Pause kommen keine Blöcke, die ihn wecken würden
                    if let Some(h) = crate::header() {
                        osynth_ipc::futex_wake(&h.req);
                    }
                    let ms = (osynth_ipc::now_ns() - self.neu.t0) as f64 / 1e6;
                    crate::log(&format!("neu aktiviert in {ms:.1} ms"));
                }
                Err(e) => {
                    // ohne Prozessor bliebe der Platz pausiert; Prozess beenden, die Aufsicht startet neu
                    // (Exitcode 4 ≠ EXIT_LAYOUT=3, L1)
                    crate::log(&format!("Neuaktivierung fehlgeschlagen: {e:?}, beende Prozess"));
                    std::process::exit(4);
                }
            }
            drop(inst);
            self.neu.laeuft = false;
            // Latenz darf sich nur jetzt ändern
            self.instance.borrow().access_handler(|m: &MainThread| m.latency_changed.set(true));
        }
        let lat_changed = self.instance.borrow().access_handler(|m: &MainThread| m.latency_changed.replace(false));
        if lat_changed {
            let mut inst = self.instance.borrow_mut();
            let h = inst.plugin_handle();
            if let Some(l) = h.get_extension::<PluginLatency>().map(|l| l.get(&h))
                && l != self.latency {
                    self.latency = l;
                    if let Some(hd) = crate::header() {
                        hd.plugin_latency.store(l, Ordering::Release);
                    }
                    crate::melde(osynth_ipc::OUT_LATENZ, 0, l as f64);
                }
        }
        if resize != 0 && self.gui_open {
            let size = GuiSize { width: (resize >> 32) as u32, height: (resize & 0xFFFF_FFFF) as u32 };
            if let Some(w) = &self.win {
                w.resize(size.width, size.height);
            }
            let mut inst = self.instance.borrow_mut();
            let h = inst.plugin_handle();
            if let Some(g) = h.get_extension::<PluginGui>() {
                let _ = g.set_size(&h, size);
            }
        }
        if closed && self.gui_open {
            self.close_gui();
            crate::melde(osynth_ipc::OUT_FENSTER_ZU, 0, 0.0);
        }
        if fired.is_empty() {
            return;
        }
        let mut inst = self.instance.borrow_mut();
        let h = inst.plugin_handle();
        for f in fired {
            match f {
                ClapFired::Timer(id) => {
                    if let Some(t) = h.get_extension::<PluginTimer>() {
                        t.on_timer(&h, TimerId(id));
                    }
                }
                ClapFired::Fd(fd) => {
                    if let Some(p) = h.get_extension::<PluginPosixFd>() {
                        p.on_fd(&h, fd, FdFlags::READ);
                    }
                }
            }
        }
    }
    fn reactivate(&mut self) -> Result<(), String> {
        let inst = self.instance.borrow();
        inst.access_shared_handler(|s: &Shared| s.restart_req.store(true, Ordering::Release));
        Ok(())
    }
    fn x11_event(&mut self) {
        let (closed, size) = match self.win.as_mut() {
            Some(w) => {
                let s = w.pump();
                (w.closed, s)
            }
            None => (false, None),
        };
        if closed {
            self.close_gui();
            crate::melde(osynth_ipc::OUT_FENSTER_ZU, 0, 0.0);
        } else if let Some((w, hgt)) = size {
            // Nutzer zieht das Fenster (nur bei Plugins, die das können)
            let mut inst = self.instance.borrow_mut();
            let h = inst.plugin_handle();
            if let Some(g) = h.get_extension::<PluginGui>()
                && g.can_resize(&h) {
                    let want = GuiSize { width: w, height: hgt };
                    let s = g.adjust_size(&h, want).unwrap_or(want);
                    let _ = g.set_size(&h, s);
                }
        }
        let _ = self.rl.take_extra_ready();
        let _ = &self.table;
    }
}

impl ClapAudio {
    /// Ausgabe-Ereignisse des Plugins (Parameter aus dem Fenster, Gesten) an den Host
    fn report_out(&mut self, h: &Header) {
        for e in self.ev_out.iter() {
            match e.as_core_event() {
                Some(clack_host::events::spaces::CoreEventSpace::ParamValue(p)) => {
                    if let Some(id) = p.param_id() {
                        crate::melde_rt(h, osynth_ipc::OUT_PARAM, id.get(), self.table.to_norm(id.get(), p.value()));
                    }
                }
                Some(clack_host::events::spaces::CoreEventSpace::ParamGestureBegin(p)) => {
                    if let Some(id) = p.param_id() {
                        crate::melde_rt(h, osynth_ipc::OUT_GESTE_BEGINN, id.get(), 0.0);
                    }
                }
                Some(clack_host::events::spaces::CoreEventSpace::ParamGestureEnd(p)) => {
                    if let Some(id) = p.param_id() {
                        crate::melde_rt(h, osynth_ipc::OUT_GESTE_ENDE, id.get(), 0.0);
                    }
                }
                _ => {}
            }
        }
        self.ev_out.clear();
    }

    fn transport(&mut self, h: &Header, n: usize) -> TransportEvent {
        let t = unsafe { h.transport() };
        let mut flags = TransportFlags::HAS_TEMPO | TransportFlags::HAS_BEATS_TIMELINE | TransportFlags::HAS_SECONDS_TIMELINE | TransportFlags::HAS_TIME_SIGNATURE;
        let (tempo, beats, bar, samples, num, den) = if t.tempo > 0.0 {
            if t.playing != 0 {
                flags |= TransportFlags::IS_PLAYING;
            }
            if t.recording != 0 {
                flags |= TransportFlags::IS_RECORDING;
            }
            if t.looping != 0 {
                flags |= TransportFlags::IS_LOOP_ACTIVE;
            }
            let (num, den) = if t.ts_num > 0 && t.ts_den > 0 { (t.ts_num, t.ts_den) } else { (4, 4) };
            (t.tempo, t.song_pos_beats, t.bar_start_beats, t.song_pos_samples, num, den)
        } else {
            // Ohne Transport der Engine: eigene Uhr, 120 BPM, gestoppt
            let beats = self.own_pos as f64 / self.sr * 2.0;
            ((120.0), beats, (beats / 4.0).floor() * 4.0, self.own_pos, 4, 4)
        };
        if t.tempo <= 0.0 {
            self.own_pos += n as i64;
        }
        let spb = 60.0 / tempo;
        let bar_len = num as f64 * 4.0 / den as f64;
        TransportEvent {
            header: EventHeader::new_core(0, EventFlags::empty()),
            flags,
            song_pos_beats: BeatTime::from_float(beats),
            song_pos_seconds: SecondsTime::from_float(samples as f64 / self.sr),
            tempo,
            tempo_inc: 0.0,
            loop_start_beats: BeatTime::from_float(t.loop_start_beats),
            loop_end_beats: BeatTime::from_float(t.loop_end_beats),
            loop_start_seconds: SecondsTime::from_float(t.loop_start_beats * spb),
            loop_end_seconds: SecondsTime::from_float(t.loop_end_beats * spb),
            bar_start: BeatTime::from_float(bar),
            bar_number: (bar / bar_len).round() as i32,
            time_signature_numerator: num as u16,
            time_signature_denominator: den as u16,
        }
    }
}

impl AudioProc for ClapAudio {
    fn start(&mut self) {
        if let Some(p) = &mut self.proc_ {
            let _ = p.start_processing();
        }
    }
    fn schlafen(&mut self) {
        if let Some(p) = &mut self.proc_
            && p.is_started()
        {
            let _ = p.stop_processing();
        }
    }
    fn wecken(&mut self) {
        if let Some(p) = &mut self.proc_ {
            let _ = p.ensure_processing_started();
        }
    }
    fn pflege(&mut self, h: &Header) {
        if self.neu.abgeben.swap(false, Ordering::AcqRel)
            && let Some(p) = self.proc_.take()
        {
            h.pausiert.store(1, Ordering::Release);
            // stop_processing gehört in den Audio-Thread
            let stopped = crate::count_plugin_allocs(h, || p.into_stopped());
            if let Err(e) = self.neu.zum_main.push(stopped) {
                // kann nicht passieren (Ring hat Platz für genau diesen einen); zurücknehmen
                let rtrb::PushError::Full(p) = e;
                self.proc_ = Some(p.into());
                h.pausiert.store(0, Ordering::Release);
            }
        }
        if self.proc_.is_none()
            && let Ok(p) = self.neu.von_main.pop()
        {
            self.proc_ = Some(p.into());
            h.pausiert.store(0, Ordering::Release);
        }
    }
    fn flush(&mut self, h: &Header) {
        let Some(params) = self.params else { return };
        self.ev_in.clear();
        self.ev_out.clear();
        let (ev_in, ev_out) = (&self.ev_in, &mut self.ev_out);
        // aktiv (gestartet oder angehalten): flush gehört in den Audio-Thread
        let mut handle = match &mut self.proc_ {
            Some(PluginAudioProcessor::Started(s)) => s.plugin_handle(),
            Some(PluginAudioProcessor::Stopped(s)) => s.plugin_handle(),
            #[allow(unreachable_patterns)]
            _ => return,
        };
        crate::count_plugin_allocs(h, || {
            params.flush_active(&mut handle, &InputEvents::from_buffer(ev_in), &mut OutputEvents::from_buffer(ev_out));
        });
        self.report_out(h);
    }
    fn process(&mut self, h: &Header, n: usize) {
        self.ev_in.clear();
        self.ev_out.clear();
        for e in crate::events_sorted(h, n, &mut self.sort_buf) {
            match e.kind {
                0 => {
                    let st = e.status & 0xF0;
                    let ch = (e.status & 0x0F) as u16;
                    let is_note = st == 0x90 || st == 0x80;
                    if !self.has_note_port {
                        continue;
                    }
                    if self.nur_clap {
                        // kein MIDI-Dialekt: Regler als Noten-Expression, Pedal nachgebildet
                        let (ev_in, off) = (&mut self.ev_in, e.offset);
                        self.regler.midi(e.status, e.d1, e.d2, &mut |a| {
                            use crate::clap_regler::Aus;
                            match a {
                                Aus::NoteAn { kanal, ton, anschlag } => {
                                    ev_in.push(&NoteOnEvent::new(off, Pckn::new(0u16, kanal as u16, ton as u16, Match::All), anschlag));
                                }
                                Aus::NoteAus { kanal, ton: Some(ton), anschlag } => {
                                    ev_in.push(&NoteOffEvent::new(off, Pckn::new(0u16, kanal as u16, ton as u16, Match::All), anschlag));
                                }
                                Aus::NoteAus { kanal, ton: None, anschlag } => {
                                    ev_in.push(&NoteOffEvent::new(off, Pckn::new(0u16, kanal as u16, Match::All, Match::All), anschlag));
                                }
                                Aus::Ausdruck { kanal, art, wert } => {
                                    ev_in.push(&NoteExpressionEvent::new(off, Pckn::new(0u16, kanal as u16, Match::All, Match::All), art, wert));
                                }
                            }
                        });
                    } else if is_note && self.clap_notes {
                        let pckn = Pckn::new(0u16, ch, e.d1 as u16, Match::All);
                        if st == 0x90 && e.d2 > 0 {
                            self.ev_in.push(&NoteOnEvent::new(e.offset, pckn, e.d2 as f64 / 127.0));
                        } else {
                            let vel = if st == 0x80 { e.d2 as f64 / 127.0 } else { 0.0 };
                            self.ev_in.push(&NoteOffEvent::new(e.offset, pckn, vel));
                        }
                    } else {
                        // CC, Pitchbend, Druck (und Noten, falls das Plugin nur MIDI kann)
                        self.ev_in.push(&MidiEvent::new(e.offset, 0, [e.status, e.d1, e.d2]));
                    }
                }
                1 => {
                    if let Some(cid) = ClapId::from_raw(e.param_id) {
                        let v = self.table.to_plain(e.param_id, e.value);
                        self.ev_in.push(&ParamValueEvent::new(e.offset, cid, Pckn::match_all(), v));
                        // Automation (OSY-21) ist keine Zustandsänderung: nicht jedes Mal sichern
                        if e.flags & osynth_ipc::EV_FLAG_AUTOMATION == 0 {
                            h.param_seq.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
                _ => {}
            }
        }
        crate::clear_output(h, n);
        let transport = self.transport(h, n);
        // Haupt-Port = unser Stereo-Kanal, weitere Ports = eigene Ablagepuffer (K6: beliebig viele Kanäle, kein Aliasing).
        let (mut k, mut si) = (0usize, 0usize);
        let mut neben = 0usize;
        for (p, ch) in self.ports.0.iter().enumerate() {
            let main = Some(p) == self.main_in;
            let bus = neben;
            if !main {
                neben += 1;
            }
            for c in 0..*ch as usize {
                if k < self.in_ptr.len() {
                    let sc = if main { None } else { crate::neben_ein_kanal(h, bus, c) };
                    let ptr: *mut f32 = if let Some(q) = sc {
                        q
                    } else if main && *ch == 1 {
                        let q = &mut self.scratch_in[si];
                        let in_l = unsafe { h.input_slice(0, n) };
                        let in_r = unsafe { h.input_slice(1, n) };
                        for i in 0..n {
                            q[i] = 0.5 * (in_l[i] + in_r[i]);
                        }
                        si += 1;
                        q.as_mut_ptr()
                    } else if main && c < 2 {
                        h.input_ptr(c)
                    } else {
                        let q = &mut self.scratch_in[si];
                        q[..n].fill(0.0);
                        si += 1;
                        q.as_mut_ptr()
                    };
                    self.in_ptr[k] = ptr as usize;
                    k += 1;
                }
            }
        }
        let (mut k2, mut so) = (0usize, 0usize);
        let mut neben = 0usize;
        for (p, ch) in self.ports.1.iter().enumerate() {
            let main = Some(p) == self.main_out;
            let bus = neben;
            if !main {
                neben += 1;
            }
            for c in 0..*ch as usize {
                if k2 < self.out_ptr.len() {
                    let aus = if main { None } else { crate::neben_aus_kanal(h, bus, c) };
                    let ptr: *mut f32 = if let Some(q) = aus {
                        q
                    } else if main && c < 2 {
                        h.output_ptr(c)
                    } else {
                        let q = self.scratch_out[so].as_mut_ptr();
                        so += 1;
                        q
                    };
                    self.out_ptr[k2] = ptr as usize;
                    k2 += 1;
                }
            }
        }
        let in_ptrs = &self.in_ptr;
        let mut base_in = 0usize;
        let in_bufs = self.in_ports.with_input_buffers(self.ports.0.iter().map(|ch| {
            let b = base_in;
            base_in += *ch as usize;
            AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f32_input_only((0..*ch as usize).map(move |c| {
                    InputChannel::variable(unsafe { std::slice::from_raw_parts_mut(in_ptrs[b + c] as *mut f32, n) })
                })),
            }
        }));
        let out_ptrs = &self.out_ptr;
        let mut base_out = 0usize;
        let mut out_bufs = self.out_ports.with_output_buffers(self.ports.1.iter().map(|ch| {
            let b = base_out;
            base_out += *ch as usize;
            AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f32_output_only((0..*ch as usize).map(move |c| unsafe {
                    std::slice::from_raw_parts_mut(out_ptrs[b + c] as *mut f32, n)
                })),
            }
        }));
        if self.proc_.is_none() {
            // Neuaktivierung läuft (Block kam noch vor `pausiert`): Effekt reicht durch
            unsafe { h.copy_input_to_output(n) };
            return;
        }
        if let Some(Ok(started)) = self.proc_.as_mut().map(|p| p.ensure_processing_started()) {
            let (ev_in, ev_out, steady) = (&self.ev_in, &mut self.ev_out, self.steady);
            crate::count_plugin_allocs(h, || {
                let _ = started.process(&in_bufs, &mut out_bufs, &InputEvents::from_buffer(ev_in), &mut OutputEvents::from_buffer(ev_out), Some(steady), Some(&transport));
            });
        }
        // Mono-Ausgang auf beide Seiten; ohne Ausgang Stille
        match self.main_out {
            Some(p) if self.ports.1[p] == 1 => unsafe { h.output_copy_l_to_r(n) },
            None => crate::clear_output(h, n),
            _ => {}
        }
        self.report_out(h);
        self.steady += n as u64;
    }
}
