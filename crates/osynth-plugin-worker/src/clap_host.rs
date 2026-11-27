//! CLAP-Hosting über clack-host (sichere Rust-Hülle um die CLAP-C-Schnittstelle).
use crate::runloop::{ClapFired, RunLoopRef, Target};
use crate::x11win::X11Window;
use crate::{AudioProc, MainSide};
use clack_extensions::audio_ports::{AudioPortInfoBuffer, HostAudioPorts, HostAudioPortsImpl, PluginAudioPorts, AudioPortRescanFlags};
use clack_extensions::gui::{GuiApiType, GuiConfiguration, GuiSize, HostGui, HostGuiImpl, PluginGui, Window as ClapWindow};
use clack_extensions::latency::{HostLatency, HostLatencyImpl, PluginLatency};
use clack_extensions::log::{HostLog, HostLogImpl, LogSeverity};
use clack_extensions::note_ports::{HostNotePorts, HostNotePortsImpl, NoteDialects, NotePortRescanFlags};
use clack_extensions::params::{HostParams, HostParamsImplMainThread, HostParamsImplShared, ParamClearFlags, ParamInfoBuffer, ParamRescanFlags, PluginParams};
use clack_extensions::posix_fd::{FdFlags, HostPosixFd, HostPosixFdImpl, PluginPosixFd};
use clack_extensions::state::{HostState, HostStateImpl, PluginState};
use clack_extensions::timer::{HostTimer, HostTimerImpl, PluginTimer, TimerId};
use clack_host::events::event_types::{MidiEvent, ParamValueEvent};
use clack_host::prelude::*;
use osynth_ipc::Header;
use std::cell::RefCell;
use std::ffi::CString;
use std::os::fd::RawFd;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct OsHost;

pub struct Shared {
    callback: AtomicBool,
}
impl<'a> SharedHandler<'a> for Shared {
    fn request_restart(&self) {}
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
    fn request_flush(&self) {}
}
impl HostGuiImpl for Shared {
    fn resize_hints_changed(&self) {}
    fn request_resize(&self, _s: GuiSize) -> Result<(), HostError> {
        Ok(())
    }
    fn request_show(&self) -> Result<(), HostError> {
        Ok(())
    }
    fn request_hide(&self) -> Result<(), HostError> {
        Ok(())
    }
    fn closed(&self, _d: bool) {}
}

pub struct MainThread {
    rl: RunLoopRef,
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
    fn mark_dirty(&self) {}
}
impl HostLatencyImpl for MainThread {
    fn changed(&self) {}
}
impl HostParamsImplMainThread for MainThread {
    fn rescan(&self, _f: ParamRescanFlags) {}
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

pub struct ClapMain {
    instance: Rc<RefCell<PluginInstance<OsHost>>>,
    _entry: PluginEntry,
    name: String,
    id: String,
    rl: RunLoopRef,
    win: Option<X11Window>,
    gui_open: bool,
    ports: (Vec<u32>, Vec<u32>),
    latency: u32,
}

pub struct ClapAudio {
    proc_: PluginAudioProcessor<OsHost>,
    ev_in: EventBuffer,
    ev_out: EventBuffer,
    in_ports: AudioPorts,
    out_ports: AudioPorts,
    ports: (Vec<u32>, Vec<u32>),
    scratch_in: Vec<Vec<f32>>,
    scratch_out: Vec<Vec<f32>>,
    steady: u64,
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
        |_| Shared { callback: AtomicBool::new(false) },
        move |_| MainThread { rl: rl2 },
        &entry,
        &pid,
        &host_info,
    )
    .map_err(|e| format!("Instanz: {e:?}"))?;

    // Audio-Ports abfragen
    let mut ports = (Vec::new(), Vec::new());
    {
        let h = instance.plugin_handle();
        if let Some(ap) = h.get_extension::<PluginAudioPorts>() {
            let mut buf = AudioPortInfoBuffer::new();
            for is_in in [true, false] {
                for i in 0..ap.count(&h, is_in) {
                    let ch = ap.get(&h, i, is_in, &mut buf).map(|p| p.channel_count).unwrap_or(2);
                    if is_in { ports.0.push(ch) } else { ports.1.push(ch) }
                }
            }
        }
    }
    let cfg = PluginAudioConfiguration { sample_rate: sr, min_frames_count: 1, max_frames_count: osynth_ipc::MAX_FRAMES as u32 };
    let stopped = instance.activate(|_, _| (), cfg).map_err(|e| format!("Aktivieren: {e:?}"))?;
    let latency = {
        let h = instance.plugin_handle();
        h.get_extension::<PluginLatency>().map(|l| l.get(&h)).unwrap_or(0)
    };
    let tin: usize = ports.0.iter().map(|c| *c as usize).sum();
    let tout: usize = ports.1.iter().map(|c| *c as usize).sum();
    let audio = ClapAudio {
        proc_: stopped.into(),
        ev_in: EventBuffer::with_capacity(512),
        ev_out: EventBuffer::with_capacity(512),
        in_ports: AudioPorts::with_capacity(tin.max(2), ports.0.len().max(1)),
        out_ports: AudioPorts::with_capacity(tout.max(2), ports.1.len().max(1)),
        scratch_in: (0..tin.max(2)).map(|_| vec![0.0; osynth_ipc::MAX_FRAMES]).collect(),
        scratch_out: (0..tout.max(2)).map(|_| vec![0.0; osynth_ipc::MAX_FRAMES]).collect(),
        ports: ports.clone(),
        steady: 0,
    };
    let main = ClapMain {
        instance: Rc::new(RefCell::new(instance)),
        _entry: entry,
        name,
        id: pid.to_string_lossy().to_string(),
        rl,
        win: None,
        gui_open: false,
        ports,
        latency,
    };
    Ok((Box::new(main), Box::new(audio)))
}

impl MainSide for ClapMain {
    fn info(&mut self) -> serde_json::Value {
        let mut inst = self.instance.borrow_mut();
        let h = inst.plugin_handle();
        let mut params = Vec::new();
        if let Some(p) = h.get_extension::<PluginParams>() {
            let mut buf = ParamInfoBuffer::new();
            for i in 0..p.count(&h) {
                if let Some(info) = p.get_info(&h, i, &mut buf) {
                    let id = info.id;
                    let name = String::from_utf8_lossy(info.name).trim_end_matches('\0').to_string();
                    let (min, max) = (info.min_value, info.max_value);
                    let v = p.get_value(&h, id);
                    params.push(serde_json::json!({"id": id.get(), "name": name, "value": v, "min": min, "max": max}));
                }
            }
        }
        let gui = h.get_extension::<PluginGui>().map(|g| {
            let mut m = serde_json::Map::new();
            for (api, n) in [(GuiApiType::X11, "x11"), (GuiApiType::WAYLAND, "wayland")] {
                for floating in [false, true] {
                    let k = format!("{n}_{}", if floating { "schwebend" } else { "eingebettet" });
                    m.insert(k, serde_json::json!(g.is_api_supported(&h, GuiConfiguration { api_type: api, is_floating: floating })));
                }
            }
            serde_json::Value::Object(m)
        });
        serde_json::json!({
            "format": "clap", "name": self.name, "id": self.id, "latency_samples": self.latency,
            "audio_ports_in": self.ports.0, "audio_ports_out": self.ports.1,
            "params": params, "gui_api": gui,
        })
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
        st.load(&h, &mut r).map_err(|e| format!("{e:?}"))
    }
    fn open_gui(&mut self, rl: &RunLoopRef) -> Result<serde_json::Value, String> {
        let mut inst = self.instance.borrow_mut();
        let h = inst.plugin_handle();
        let g = h.get_extension::<PluginGui>().ok_or("Plugin hat kein Fenster")?;
        // Wayland ist nur schwebend vorgesehen; wenn das Plugin es kann, nehmen wir es.
        let wl = GuiConfiguration { api_type: GuiApiType::WAYLAND, is_floating: true };
        if g.is_api_supported(&h, wl) {
            g.create(&h, wl).map_err(|e| format!("{e:?}"))?;
            let title = CString::new(format!("OSYNTH · {} (Wayland, schwebend)", self.name)).unwrap();
            g.suggest_title(&h, &title);
            g.show(&h).map_err(|e| format!("{e:?}"))?;
            self.gui_open = true;
            return Ok(serde_json::json!({"api": "wayland", "floating": true}));
        }
        let x11 = GuiConfiguration { api_type: GuiApiType::X11, is_floating: false };
        if !g.is_api_supported(&h, x11) {
            return Err("weder Wayland (schwebend) noch X11 (eingebettet)".into());
        }
        g.create(&h, x11).map_err(|e| format!("create: {e:?}"))?;
        let scale: f64 = std::env::var("OSYNTH_PLUGIN_SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let scale_ok = if scale > 0.0 { Some(g.set_scale(&h, scale).is_ok()) } else { None };
        let size = g.get_size(&h).unwrap_or(GuiSize { width: 600, height: 400 });
        let title = format!("OSYNTH · {} · eigener Plugin-Prozess {} (X11 über XWayland)", self.name, std::process::id());
        let win = X11Window::new(&title, size.width as u16, size.height as u16)?;
        rl.add_extra_fd(win.fd());
        unsafe { g.set_parent(&h, ClapWindow::from_x11_handle(win.window as _)) }.map_err(|e| format!("set_parent: {e:?}"))?;
        g.show(&h).ok();
        let wid = win.window;
        self.win = Some(win);
        self.gui_open = true;
        Ok(serde_json::json!({"api": "x11", "floating": false, "x11_window": wid, "size": [size.width, size.height], "scale": scale, "scale_accepted": scale_ok, "title": title}))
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
        self.win = None;
    }
    fn idle(&mut self) {
        let fired = self.rl.take_clap_fired();
        let mut inst = self.instance.borrow_mut();
        let cb = inst.access_shared_handler(|s: &Shared| s.callback.swap(false, Ordering::AcqRel));
        if cb {
            inst.call_on_main_thread_callback();
        }
        if fired.is_empty() {
            return;
        }
        let mut h = inst.plugin_handle();
        for f in fired {
            match f {
                ClapFired::Timer(id) => {
                    if let Some(t) = h.get_extension::<PluginTimer>() {
                        t.on_timer(&mut h, TimerId(id));
                    }
                }
                ClapFired::Fd(fd) => {
                    if let Some(p) = h.get_extension::<PluginPosixFd>() {
                        p.on_fd(&mut h, fd, FdFlags::READ);
                    }
                }
            }
        }
    }
    fn x11_event(&mut self) {
        let closed = match self.win.as_mut() {
            Some(w) => {
                w.pump();
                w.closed
            }
            None => false,
        };
        if closed {
            self.close_gui();
        }
        let _ = self.rl.take_extra_ready();
    }
}

impl AudioProc for ClapAudio {
    fn start(&mut self) {
        let _ = self.proc_.start_processing();
    }
    fn process(&mut self, h: &mut Header, n: usize) {
        self.ev_in.clear();
        self.ev_out.clear();
        for e in crate::events(h) {
            match e.kind {
                0 => self.ev_in.push(&MidiEvent::new(e.offset, 0, [e.status, e.d1, e.d2])),
                1 => self.ev_in.push(&ParamValueEvent::new(e.offset, ClapId::new(e.param_id), Pckn::match_all(), e.value)),
                _ => {}
            }
        }
        // Port 0 = unser Stereo-Kanal, weitere Ports = Ablage. Zeiger vorab sammeln (keine Reservierung).
        let mut in_ptr: [*mut f32; 32] = [std::ptr::null_mut(); 32];
        let mut out_ptr: [*mut f32; 32] = [std::ptr::null_mut(); 32];
        let (mut k, mut si) = (0usize, 0usize);
        for (p, ch) in self.ports.0.iter().enumerate() {
            for c in 0..*ch as usize {
                if k < 32 {
                    in_ptr[k] = if p == 0 && c < 2 { h.input[c].as_mut_ptr() } else { let q = self.scratch_in[si].as_mut_ptr(); si += 1; q };
                    k += 1;
                }
            }
        }
        let (mut k2, mut so) = (0usize, 0usize);
        for (p, ch) in self.ports.1.iter().enumerate() {
            for c in 0..*ch as usize {
                if k2 < 32 {
                    out_ptr[k2] = if p == 0 && c < 2 { h.output[c].as_mut_ptr() } else { let q = self.scratch_out[so].as_mut_ptr(); so += 1; q };
                    k2 += 1;
                }
            }
        }
        let mut base_in = 0usize;
        let in_bufs = self.in_ports.with_input_buffers(self.ports.0.iter().map(|ch| {
            let b = base_in;
            base_in += *ch as usize;
            AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f32_input_only((0..*ch as usize).map(move |c| {
                    InputChannel::variable(unsafe { std::slice::from_raw_parts_mut(in_ptr[(b + c).min(31)], n) })
                })),
            }
        }));
        let mut base_out = 0usize;
        let mut out_bufs = self.out_ports.with_output_buffers(self.ports.1.iter().map(|ch| {
            let b = base_out;
            base_out += *ch as usize;
            AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f32_output_only((0..*ch as usize).map(move |c| unsafe { std::slice::from_raw_parts_mut(out_ptr[(b + c).min(31)], n) })),
            }
        }));
        let hh: &Header = unsafe { &*(h as *const Header) };
        if let Ok(started) = self.proc_.as_started_mut() {
            let (ev_in, ev_out, steady) = (&self.ev_in, &mut self.ev_out, self.steady);
            crate::count_plugin_allocs(hh, || {
                let _ = started.process(&in_bufs, &mut out_bufs, &InputEvents::from_buffer(ev_in), &mut OutputEvents::from_buffer(ev_out), Some(steady), None);
            });
        }
        self.steady += n as u64;
    }
}
