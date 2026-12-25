//! VST3-Hosting in Rust über die `vst3`-Bindings (aus den offiziellen SDK-Headern erzeugt).
//! Umgesetzt ist, was für Serum 2 und ähnliche Plugins nötig ist: Modul laden, Komponente und
//! Controller anlegen und verbinden, Busse, Noten-Ereignisse, Parameteränderungen, Zustand,
//! Editor in einem X11-Fenster mit Linux-IRunLoop.
use crate::runloop::{RunLoopRef, Target};
use crate::x11win::X11Window;
use crate::{AudioProc, MainSide};
use osynth_ipc::Header;
use std::cell::{Cell, RefCell, UnsafeCell};
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::rc::Rc;
use vst3::Steinberg::Linux::*;
use vst3::Steinberg::Vst::*;
use vst3::Steinberg::*;
use vst3::{Class, ComPtr, ComWrapper, Interface};

const MAX_EVENTS: usize = 512;
const MAX_PARAM_QUEUES: usize = 64;
const MAX_POINTS: usize = 32;
/// Obergrenze für VST3-Stream- und Binär-Attribute (64 MiB): schützt vor OOM durch fehlerhafte Plugins.
const MAX_STREAM_BYTES: usize = 64 * 1024 * 1024;

fn guid_eq(a: *const c_char, b: &[u8; 16]) -> bool {
    if a.is_null() {
        return false;
    }
    let s = unsafe { std::slice::from_raw_parts(a as *const u8, 16) };
    s == b
}

fn str128(s: &String128) -> String {
    let end = s.iter().position(|c| *c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..end])
}

fn cstr_arr(s: &[c_char]) -> String {
    let b: Vec<u8> = s.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
    String::from_utf8_lossy(&b).into_owned()
}

// ------------------------------------------------------------------ Host-Objekte

/// Host-Kontext. Serum 2 verlangt, dass er auch eine globale IRunLoop anbietet.
struct HostApp {
    rl: RunLoopRef,
}
impl Class for HostApp {
    type Interfaces = (IHostApplication, IRunLoop);
}
impl IRunLoopTrait for HostApp {
    unsafe fn registerEventHandler(&self, h: *mut IEventHandler, fd: FileDescriptor) -> tresult {
        unsafe { rl_register_fd(&self.rl, h, fd) }
    }
    unsafe fn unregisterEventHandler(&self, h: *mut IEventHandler) -> tresult {
        self.rl.remove_fd_vst3(h);
        kResultOk
    }
    unsafe fn registerTimer(&self, h: *mut ITimerHandler, ms: TimerInterval) -> tresult {
        unsafe { rl_register_timer(&self.rl, h, ms) }
    }
    unsafe fn unregisterTimer(&self, h: *mut ITimerHandler) -> tresult {
        self.rl.remove_timer_vst3(h);
        kResultOk
    }
}

unsafe fn rl_register_fd(rl: &RunLoopRef, h: *mut IEventHandler, fd: FileDescriptor) -> tresult {
    if h.is_null() || fd < 0 {
        return kInvalidArgument;
    }
    unsafe {
        vst3::com_scrape_types::Unknown::add_ref(h);
        if let Some(p) = ComPtr::from_raw(h) {
            rl.add_fd(fd, Target::Vst3Fd(p));
        }
    }
    kResultOk
}
unsafe fn rl_register_timer(rl: &RunLoopRef, h: *mut ITimerHandler, ms: TimerInterval) -> tresult {
    if h.is_null() {
        return kInvalidArgument;
    }
    unsafe {
        vst3::com_scrape_types::Unknown::add_ref(h);
        if let Some(p) = ComPtr::from_raw(h) {
            rl.add_timer(ms, Target::Vst3Timer(p));
        }
    }
    kResultOk
}
impl IHostApplicationTrait for HostApp {
    unsafe fn getName(&self, name: *mut String128) -> tresult {
        if name.is_null() {
            return kInvalidArgument;
        }
        let n: Vec<u16> = "OSYNTH".encode_utf16().collect();
        let dst = unsafe { &mut *name };
        dst.fill(0);
        dst[..n.len()].copy_from_slice(&n);
        kResultOk
    }
    unsafe fn createInstance(&self, cid: *mut TUID, _iid: *mut TUID, obj: *mut *mut c_void) -> tresult {
        if obj.is_null() {
            return kInvalidArgument;
        }
        let cid = cid as *const c_char;
        unsafe {
            if guid_eq(cid, &IMessage::IID) {
                let m = ComWrapper::new(Message { id: RefCell::new(CString::default()), attrs: ComWrapper::new(AttrList::default()) });
                *obj = m.to_com_ptr::<IMessage>().unwrap().into_raw() as *mut c_void;
                return kResultOk;
            }
            if guid_eq(cid, &IAttributeList::IID) {
                let a = ComWrapper::new(AttrList::default());
                *obj = a.to_com_ptr::<IAttributeList>().unwrap().into_raw() as *mut c_void;
                return kResultOk;
            }
            *obj = std::ptr::null_mut();
        }
        kNotImplemented
    }
}

struct Message {
    id: RefCell<CString>,
    attrs: ComWrapper<AttrList>,
}
impl Class for Message {
    type Interfaces = (IMessage,);
}
impl IMessageTrait for Message {
    unsafe fn getMessageID(&self) -> FIDString {
        self.id.borrow().as_ptr()
    }
    unsafe fn setMessageID(&self, id: FIDString) {
        if !id.is_null() {
            *self.id.borrow_mut() = unsafe { CStr::from_ptr(id) }.to_owned();
        }
    }
    unsafe fn getAttributes(&self) -> *mut IAttributeList {
        // geliehener Zeiger ohne zusätzliche Referenz (wie im SDK)
        self.attrs.as_com_ref::<IAttributeList>().unwrap().as_ptr()
    }
}

#[derive(Clone)]
enum AttrVal {
    Int(i64),
    Float(f64),
    Str(Vec<u16>),
    Bin(Vec<u8>),
}
#[derive(Default)]
struct AttrList {
    m: RefCell<HashMap<Vec<u8>, AttrVal>>,
}
impl Class for AttrList {
    type Interfaces = (IAttributeList,);
}
fn key(id: *const c_char) -> Option<Vec<u8>> {
    if id.is_null() {
        return None;
    }
    Some(unsafe { CStr::from_ptr(id) }.to_bytes().to_vec())
}
impl IAttributeListTrait for AttrList {
    unsafe fn setInt(&self, id: IAttributeList_::AttrID, value: int64) -> tresult {
        let Some(k) = key(id) else { return kInvalidArgument };
        self.m.borrow_mut().insert(k, AttrVal::Int(value));
        kResultOk
    }
    unsafe fn getInt(&self, id: IAttributeList_::AttrID, value: *mut int64) -> tresult {
        let Some(k) = key(id) else { return kInvalidArgument };
        if value.is_null() {
            return kInvalidArgument;
        }
        match self.m.borrow().get(&k) {
            Some(AttrVal::Int(v)) => {
                unsafe { *value = *v };
                kResultOk
            }
            _ => kResultFalse,
        }
    }
    unsafe fn setFloat(&self, id: IAttributeList_::AttrID, value: f64) -> tresult {
        let Some(k) = key(id) else { return kInvalidArgument };
        self.m.borrow_mut().insert(k, AttrVal::Float(value));
        kResultOk
    }
    unsafe fn getFloat(&self, id: IAttributeList_::AttrID, value: *mut f64) -> tresult {
        let Some(k) = key(id) else { return kInvalidArgument };
        if value.is_null() {
            return kInvalidArgument;
        }
        match self.m.borrow().get(&k) {
            Some(AttrVal::Float(v)) => {
                unsafe { *value = *v };
                kResultOk
            }
            _ => kResultFalse,
        }
    }
    unsafe fn setString(&self, id: IAttributeList_::AttrID, s: *const TChar) -> tresult {
        let Some(k) = key(id) else { return kInvalidArgument };
        if s.is_null() {
            return kInvalidArgument;
        }
        let mut v = Vec::new();
        let mut p = s;
        unsafe {
            while *p != 0 {
                v.push(*p);
                p = p.add(1);
            }
        }
        self.m.borrow_mut().insert(k, AttrVal::Str(v));
        kResultOk
    }
    unsafe fn getString(&self, id: IAttributeList_::AttrID, s: *mut TChar, size: uint32) -> tresult {
        let Some(k) = key(id) else { return kInvalidArgument };
        if s.is_null() || size < std::mem::size_of::<TChar>() as uint32 {
            return kInvalidArgument;
        }
        match self.m.borrow().get(&k) {
            Some(AttrVal::Str(v)) => {
                let max = (size as usize / std::mem::size_of::<TChar>()).saturating_sub(1);
                let n = v.len().min(max);
                unsafe {
                    for (i, c) in v[..n].iter().enumerate() {
                        *s.add(i) = *c as TChar;
                    }
                    *s.add(n) = 0;
                }
                kResultOk
            }
            _ => kResultFalse,
        }
    }
    unsafe fn setBinary(&self, id: IAttributeList_::AttrID, data: *const c_void, size: uint32) -> tresult {
        let Some(k) = key(id) else { return kInvalidArgument };
        if size as usize > MAX_STREAM_BYTES {
            return kOutOfMemory;
        }
        let v = if size == 0 {
            Vec::new()
        } else {
            if data.is_null() {
                return kInvalidArgument;
            }
            unsafe { std::slice::from_raw_parts(data as *const u8, size as usize) }.to_vec()
        };
        self.m.borrow_mut().insert(k, AttrVal::Bin(v));
        kResultOk
    }
    unsafe fn getBinary(&self, id: IAttributeList_::AttrID, data: *mut *const c_void, size: *mut uint32) -> tresult {
        let Some(k) = key(id) else { return kInvalidArgument };
        if data.is_null() || size.is_null() {
            return kInvalidArgument;
        }
        let m = self.m.borrow();
        match m.get(&k) {
            Some(AttrVal::Bin(v)) => {
                unsafe {
                    *data = v.as_ptr() as *const c_void;
                    *size = v.len() as u32;
                }
                kResultOk
            }
            _ => kResultFalse,
        }
    }
}

/// Was der Controller (Plugin-Fenster) über `IComponentHandler` meldet.
/// Plugins rufen das meist im Hauptthread auf, manche aus eigenen Threads; daher Sperre und Atomics.
struct HandlerState {
    /// Fenster-Änderungen an den Prozessor (nächster Block, Offset 0)
    to_audio: std::sync::Mutex<rtrb::Producer<(u32, f64)>>,
    latency_changed: std::sync::atomic::AtomicBool,
}
struct Handler {
    st: std::sync::Arc<HandlerState>,
}
impl Class for Handler {
    type Interfaces = (IComponentHandler, IComponentHandler2);
}
impl IComponentHandlerTrait for Handler {
    unsafe fn beginEdit(&self, id: ParamID) -> tresult {
        crate::melde(osynth_ipc::OUT_GESTE_BEGINN, id, 0.0);
        kResultOk
    }
    unsafe fn performEdit(&self, id: ParamID, v: ParamValue) -> tresult {
        if let Ok(mut p) = self.st.to_audio.lock() {
            let _ = p.push((id, v));
        }
        crate::melde(osynth_ipc::OUT_PARAM, id, v);
        kResultOk
    }
    unsafe fn endEdit(&self, id: ParamID) -> tresult {
        crate::melde(osynth_ipc::OUT_GESTE_ENDE, id, 0.0);
        kResultOk
    }
    unsafe fn restartComponent(&self, flags: int32) -> tresult {
        use RestartFlags_::*;
        if flags & kLatencyChanged != 0 {
            self.st.latency_changed.store(true, std::sync::atomic::Ordering::Release);
        }
        if flags & (kParamValuesChanged | kParamTitlesChanged) != 0 {
            crate::melde(osynth_ipc::OUT_PARAMS_NEU, 0, 0.0);
        }
        crate::melde(osynth_ipc::OUT_ZUSTAND, 0, 0.0);
        kResultOk
    }
}
impl IComponentHandler2Trait for Handler {
    unsafe fn setDirty(&self, state: TBool) -> tresult {
        if state != 0 {
            crate::melde(osynth_ipc::OUT_ZUSTAND, 0, 0.0);
        }
        kResultOk
    }
    unsafe fn requestOpenEditor(&self, _name: FIDString) -> tresult {
        kNotImplemented
    }
    unsafe fn startGroupEdit(&self) -> tresult {
        kResultOk
    }
    unsafe fn finishGroupEdit(&self) -> tresult {
        kResultOk
    }
}

/// Speicher-Stream für getState/setState
struct Stream {
    data: RefCell<Vec<u8>>,
    pos: Cell<usize>,
}
impl Class for Stream {
    type Interfaces = (IBStream,);
}
impl IBStreamTrait for Stream {
    unsafe fn read(&self, buf: *mut c_void, n: int32, nread: *mut int32) -> tresult {
        if n < 0 || (n > 0 && buf.is_null()) {
            return kInvalidArgument;
        }
        let d = self.data.borrow();
        let p = self.pos.get();
        let k = (n as usize).min(d.len().saturating_sub(p));
        unsafe {
            if k > 0 {
                std::ptr::copy_nonoverlapping(d.as_ptr().add(p), buf as *mut u8, k);
            }
            if !nread.is_null() {
                *nread = k as i32;
            }
        }
        self.pos.set(p + k);
        kResultOk
    }
    unsafe fn write(&self, buf: *mut c_void, n: int32, nwritten: *mut int32) -> tresult {
        if n < 0 || (n > 0 && buf.is_null()) {
            return kInvalidArgument;
        }
        let mut d = self.data.borrow_mut();
        let p = self.pos.get();
        let n = n as usize;
        let Some(ende) = p.checked_add(n) else { return kOutOfMemory };
        if ende > MAX_STREAM_BYTES {
            return kOutOfMemory;
        }
        if d.len() < ende {
            d.resize(ende, 0);
        }
        unsafe {
            if n > 0 {
                std::ptr::copy_nonoverlapping(buf as *const u8, d.as_mut_ptr().add(p), n);
            }
            if !nwritten.is_null() {
                *nwritten = n as i32;
            }
        }
        self.pos.set(ende);
        kResultOk
    }
    unsafe fn seek(&self, pos: int64, mode: int32, result: *mut int64) -> tresult {
        let len = self.data.borrow().len() as i64;
        let base = match mode as u32 {
            x if x == IBStream_::IStreamSeekMode_::kIBSeekSet => 0,
            x if x == IBStream_::IStreamSeekMode_::kIBSeekCur => self.pos.get() as i64,
            _ => len,
        };
        let np = base.saturating_add(pos).clamp(0, len);
        self.pos.set(np as usize);
        if !result.is_null() {
            unsafe { *result = np };
        }
        kResultOk
    }
    unsafe fn tell(&self, pos: *mut int64) -> tresult {
        if !pos.is_null() {
            unsafe { *pos = self.pos.get() as i64 };
        }
        kResultOk
    }
}
fn new_stream(data: Vec<u8>) -> ComWrapper<Stream> {
    ComWrapper::new(Stream { data: RefCell::new(data), pos: Cell::new(0) })
}

/// Rahmen für den Editor: Größenänderung + Linux-RunLoop.
struct Frame {
    rl: RunLoopRef,
    win: Rc<RefCell<Option<X11Window>>>,
}
impl Class for Frame {
    type Interfaces = (IPlugFrame, IRunLoop);
}
impl IPlugFrameTrait for Frame {
    unsafe fn resizeView(&self, view: *mut IPlugView, r: *mut ViewRect) -> tresult {
        if view.is_null() || r.is_null() {
            return kInvalidArgument;
        }
        let r = unsafe { &mut *r };
        let breite = r.right.saturating_sub(r.left).max(1) as u32;
        let hoehe = r.bottom.saturating_sub(r.top).max(1) as u32;
        if let Some(w) = self.win.borrow().as_ref() {
            w.resize(breite, hoehe);
        }
        unsafe { ((*(*view).vtbl).onSize)(view, r) };
        kResultOk
    }
}
impl IRunLoopTrait for Frame {
    unsafe fn registerEventHandler(&self, h: *mut IEventHandler, fd: FileDescriptor) -> tresult {
        unsafe { rl_register_fd(&self.rl, h, fd) }
    }
    unsafe fn unregisterEventHandler(&self, h: *mut IEventHandler) -> tresult {
        self.rl.remove_fd_vst3(h);
        kResultOk
    }
    unsafe fn registerTimer(&self, h: *mut ITimerHandler, ms: TimerInterval) -> tresult {
        unsafe { rl_register_timer(&self.rl, h, ms) }
    }
    unsafe fn unregisterTimer(&self, h: *mut ITimerHandler) -> tresult {
        self.rl.remove_timer_vst3(h);
        kResultOk
    }
}

// ------------------------------------------------------------------ Echtzeit-Objekte (ohne Reservierung)

struct EventList {
    ev: UnsafeCell<Vec<Event>>,
}
unsafe impl Send for EventList {}
unsafe impl Sync for EventList {}
impl Class for EventList {
    type Interfaces = (IEventList,);
}
impl IEventListTrait for EventList {
    unsafe fn getEventCount(&self) -> int32 {
        unsafe { (*self.ev.get()).len() as i32 }
    }
    unsafe fn getEvent(&self, i: int32, e: *mut Event) -> tresult {
        if e.is_null() {
            return kInvalidArgument;
        }
        let v = unsafe { &*self.ev.get() };
        match usize::try_from(i).ok().and_then(|idx| v.get(idx)) {
            Some(x) => {
                unsafe { *e = *x };
                kResultOk
            }
            None => kResultFalse,
        }
    }
    unsafe fn addEvent(&self, e: *mut Event) -> tresult {
        if e.is_null() {
            return kInvalidArgument;
        }
        let v = unsafe { &mut *self.ev.get() };
        if v.len() < v.capacity() {
            v.push(unsafe { *e });
            kResultOk
        } else {
            kOutOfMemory
        }
    }
}

struct Queue {
    id: Cell<ParamID>,
    pts: UnsafeCell<Vec<(i32, f64)>>,
}
unsafe impl Send for Queue {}
unsafe impl Sync for Queue {}
impl Class for Queue {
    type Interfaces = (IParamValueQueue,);
}
impl IParamValueQueueTrait for Queue {
    unsafe fn getParameterId(&self) -> ParamID {
        self.id.get()
    }
    unsafe fn getPointCount(&self) -> int32 {
        unsafe { (*self.pts.get()).len() as i32 }
    }
    unsafe fn getPoint(&self, i: int32, off: *mut int32, v: *mut ParamValue) -> tresult {
        if off.is_null() || v.is_null() {
            return kInvalidArgument;
        }
        match usize::try_from(i).ok().and_then(|idx| unsafe { (&*self.pts.get()).get(idx) }) {
            Some((o, x)) => {
                unsafe {
                    *off = *o;
                    *v = *x;
                }
                kResultOk
            }
            None => kResultFalse,
        }
    }
    unsafe fn addPoint(&self, off: int32, v: ParamValue, idx: *mut int32) -> tresult {
        let p = unsafe { &mut *self.pts.get() };
        if p.len() >= p.capacity() {
            return kResultFalse;
        }
        p.push((off, v));
        if !idx.is_null() {
            unsafe { *idx = p.len() as i32 - 1 };
        }
        kResultOk
    }
}

struct ParamChanges {
    queues: Vec<ComWrapper<Queue>>,
    used: Cell<usize>,
}
unsafe impl Send for ParamChanges {}
unsafe impl Sync for ParamChanges {}
impl Class for ParamChanges {
    type Interfaces = (IParameterChanges,);
}
impl ParamChanges {
    fn new() -> Self {
        let queues = (0..MAX_PARAM_QUEUES)
            .map(|_| ComWrapper::new(Queue { id: Cell::new(0), pts: UnsafeCell::new(Vec::with_capacity(MAX_POINTS)) }))
            .collect();
        Self { queues, used: Cell::new(0) }
    }
    fn reset(&self) {
        for q in &self.queues[..self.used.get()] {
            unsafe { (*q.pts.get()).clear() };
        }
        self.used.set(0);
    }
    fn queue_ptr(&self, i: usize) -> *mut IParamValueQueue {
        self.queues[i].as_com_ref::<IParamValueQueue>().unwrap().as_ptr()
    }
    fn add(&self, id: ParamID) -> Option<usize> {
        for (i, q) in self.queues[..self.used.get()].iter().enumerate() {
            if q.id.get() == id {
                return Some(i);
            }
        }
        let u = self.used.get();
        if u >= self.queues.len() {
            return None;
        }
        self.queues[u].id.set(id);
        self.used.set(u + 1);
        Some(u)
    }
}
impl IParameterChangesTrait for ParamChanges {
    unsafe fn getParameterCount(&self) -> int32 {
        self.used.get() as i32
    }
    unsafe fn getParameterData(&self, i: int32) -> *mut IParamValueQueue {
        if i >= 0 && (i as usize) < self.used.get() { self.queue_ptr(i as usize) } else { std::ptr::null_mut() }
    }
    unsafe fn addParameterData(&self, id: *const ParamID, idx: *mut int32) -> *mut IParamValueQueue {
        if id.is_null() {
            return std::ptr::null_mut();
        }
        match self.add(unsafe { *id }) {
            Some(i) => {
                if !idx.is_null() {
                    unsafe { *idx = i as i32 };
                }
                self.queue_ptr(i)
            }
            None => std::ptr::null_mut(),
        }
    }
}

// ------------------------------------------------------------------ Laden

struct Module {
    handle: *mut c_void,
}
impl Drop for Module {
    fn drop(&mut self) {
        unsafe {
            let exit = libc::dlsym(self.handle, c"ModuleExit".as_ptr());
            if !exit.is_null() {
                let f: extern "C" fn() -> bool = std::mem::transmute(exit);
                f();
            }
        }
    }
}

/// Pfad der Linux-Bibliothek im Bundle: `Contents/x86_64-linux/<Name>.so`, sonst die erste `.so` dort.
pub fn so_path(bundle: &str) -> Result<String, String> {
    let name = std::path::Path::new(bundle).file_stem().ok_or("kein Bundle-Name")?.to_string_lossy().to_string();
    let dir = format!("{bundle}/Contents/x86_64-linux");
    let so = format!("{dir}/{name}.so");
    if std::path::Path::new(&so).exists() {
        return Ok(so);
    }
    let rd = std::fs::read_dir(&dir).map_err(|e| format!("{dir}: {e}"))?;
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().map(|x| x == "so").unwrap_or(false) {
            return Ok(p.to_string_lossy().to_string());
        }
    }
    Err(format!("keine .so in {dir}"))
}

fn parse_cid(s: &str) -> Option<TUID> {
    let s = s.trim();
    if s.len() != 32 || !s.is_ascii() {
        return None;
    }
    let mut t: TUID = [0; 16];
    for (i, b) in t.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()? as c_char;
    }
    Some(t)
}

/// MIDI-Controller-Zuordnung (IMidiMapping), vorab für alle 16 Kanäle und 130 Controller
/// (128 CC, 128 = Aftertouch, 129 = Pitchbend) abgefragt, damit der Audio-Thread nur nachschlägt.
const MIDI_CTRLS: usize = 130;
const KEIN_PARAM: u32 = u32::MAX;

pub struct Vst3Main {
    // Drop-Reihenfolge (Deklarationsreihenfolge): erst View/Frame/Fenster, dann COM-Objekte des
    // Plugins, dann Host/RunLoop, ganz zum Schluss `_module` (ruft `ModuleExit()` auf).
    view: Option<ComPtr<IPlugView>>,
    frame: Option<ComWrapper<Frame>>,
    win: Rc<RefCell<Option<X11Window>>>,
    controller: Option<ComPtr<IEditController>>,
    processor_main: ComPtr<IAudioProcessor>,
    component: ComPtr<IComponent>,
    _handler_obj: ComWrapper<Handler>,
    handler: std::sync::Arc<HandlerState>,
    _host: ComWrapper<HostApp>,
    rl: RunLoopRef,
    name: String,
    vendor: String,
    params: Vec<(u32, String)>,
    latency: u32,
    in_buses: Vec<i32>,
    out_buses: Vec<i32>,
    /// Werte, die der Prozessor bekommen hat (Engine, MIDI-CC, eigene Ausgaben): an den Controller
    from_audio: rtrb::Consumer<(u32, f64)>,
    /// Einheiten je Parameter-ID, beim ersten `param_text` gelesen
    einheiten: Option<HashMap<u32, String>>,
    /// MUSS letztes Feld bleiben, damit `ModuleExit()` erst nach dem Drop aller COM-Interfaces läuft.
    _module: Rc<Module>,
}

pub struct Vst3Audio {
    processor: ComPtr<IAudioProcessor>,
    events: ComWrapper<EventList>,
    pin: ComWrapper<ParamChanges>,
    pout: ComWrapper<ParamChanges>,
    in_buses: Vec<i32>,
    out_buses: Vec<i32>,
    /// Index des Haupt-Busses (kMain) für Ein- und Ausgang
    main_in: Option<usize>,
    main_out: Option<usize>,
    scratch: Vec<Vec<f32>>,
    /// Vorab allokierte Bus-Strukturen (K6: beliebig viele Busse/Kanäle z. B. Kontakt 8, null RT-Allokation).
    ins_buf: Vec<AudioBusBuffers>,
    outs_buf: Vec<AudioBusBuffers>,
    in_ptrs: Vec<Vec<*mut f32>>,
    out_ptrs: Vec<Vec<*mut f32>>,
    ctx: ProcessContext,
    sr: f64,
    midi_map: Box<[u32]>,
    from_main: rtrb::Consumer<(u32, f64)>,
    to_main: rtrb::Producer<(u32, f64)>,
    sort_buf: Box<[osynth_ipc::Ev; osynth_ipc::MAX_EVENTS]>,
    /// nur lesbare Parameter (Pegelanzeigen): nicht als Änderung an den Host melden
    read_only: Vec<u32>,
}
unsafe impl Send for Vst3Audio {}

pub fn load(bundle: &str, cid_hex: Option<&str>, sr: f64, rl: RunLoopRef) -> Result<(Box<dyn MainSide>, Box<dyn AudioProc>), String> {
    let so = so_path(bundle)?;
    let cso = CString::new(so.clone()).map_err(|e| format!("Ungültiger Bibliothekspfad: {e}"))?;
    let handle = unsafe { libc::dlopen(cso.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if handle.is_null() {
        return Err(format!("dlopen {so}: {}", unsafe { CStr::from_ptr(libc::dlerror()) }.to_string_lossy()));
    }
    let module = Rc::new(Module { handle });
    let want = cid_hex.and_then(parse_cid);
    unsafe {
        let entry = libc::dlsym(handle, c"ModuleEntry".as_ptr());
        if !entry.is_null() {
            let f: extern "C" fn(*mut c_void) -> bool = std::mem::transmute(entry);
            if !f(handle) {
                return Err("ModuleEntry fehlgeschlagen".into());
            }
        }
        let gpf = libc::dlsym(handle, c"GetPluginFactory".as_ptr());
        if gpf.is_null() {
            return Err("GetPluginFactory fehlt".into());
        }
        let gpf: extern "C" fn() -> *mut IPluginFactory = std::mem::transmute(gpf);
        let factory = ComPtr::from_raw(gpf()).ok_or("keine Factory")?;

        let host = ComWrapper::new(HostApp { rl: rl.clone() });
        let host_unk = host.as_com_ref::<IHostApplication>().unwrap().as_ptr() as *mut FUnknown;
        // Factory3: Host-Kontext setzen (manche Plugins brauchen das)
        if let Some(f3) = factory.cast::<IPluginFactory3>() {
            f3.setHostContext(host_unk);
        }

        // Klasse wählen: die verlangte Klassen-ID, sonst die erste Audio-Klasse
        // (Serum2.vst3 enthält „Serum 2“ und „Serum 2 FX“).
        let mut cid: Option<TUID> = None;
        let mut cname = String::new();
        for i in 0..factory.countClasses() {
            let mut info: PClassInfo = std::mem::zeroed();
            factory.getClassInfo(i, &mut info);
            if cstr_arr(&info.category) != "Audio Module Class" {
                continue;
            }
            if want.map(|w| w == info.cid).unwrap_or(true) {
                cid = Some(info.cid);
                cname = cstr_arr(&info.name);
                break;
            }
        }
        let cid = cid.ok_or(if want.is_some() { "Klassen-ID nicht im Bundle" } else { "keine Audio-Klasse" })?;
        let mut obj: *mut c_void = std::ptr::null_mut();
        let r = factory.createInstance(cid.as_ptr(), IComponent::IID.as_ptr() as *const c_char, &mut obj);
        let component = ComPtr::from_raw(obj as *mut IComponent).ok_or(format!("createInstance: {r}"))?;
        if component.initialize(host_unk) != kResultOk {
            return Err("IComponent::initialize".into());
        }
        let mut controller = component.cast::<IEditController>();
        let separate = controller.is_none();
        if separate {
            let mut ccid: TUID = [0; 16];
            if component.getControllerClassId(&mut ccid) == kResultOk {
                let mut obj: *mut c_void = std::ptr::null_mut();
                factory.createInstance(ccid.as_ptr(), IEditController::IID.as_ptr() as *const c_char, &mut obj);
                controller = ComPtr::from_raw(obj as *mut IEditController);
                if let Some(c) = &controller {
                    c.initialize(host_unk);
                }
            }
        }
        let (to_audio_p, from_main_c) = rtrb::RingBuffer::<(u32, f64)>::new(4096);
        let (to_main_p, from_audio_c) = rtrb::RingBuffer::<(u32, f64)>::new(4096);
        let hstate = std::sync::Arc::new(HandlerState {
            to_audio: std::sync::Mutex::new(to_audio_p),
            latency_changed: std::sync::atomic::AtomicBool::new(false),
        });
        let handler = ComWrapper::new(Handler { st: hstate.clone() });
        if let Some(c) = &controller {
            c.setComponentHandler(handler.as_com_ref::<IComponentHandler>().unwrap().as_ptr());
            if separate
                && let (Some(a), Some(b)) = (component.cast::<IConnectionPoint>(), c.cast::<IConnectionPoint>()) {
                    a.connect(b.as_ptr());
                    b.connect(a.as_ptr());
                }
        }

        // Busse: Haupt-Bus und Neben-Eingänge (Sidechain, OSY-1) sowie Neben-Ausgänge
        // (Multi-Out, OSY-34) aktivieren, soweit sie im Vorrat Platz finden.
        let bus_infos = |dir| -> Vec<BusInfo> {
            (0..component.getBusCount(MediaTypes_::kAudio as i32, dir))
                .map(|i| {
                    let mut bi: BusInfo = std::mem::zeroed();
                    component.getBusInfo(MediaTypes_::kAudio as i32, dir, i, &mut bi);
                    bi
                })
                .collect()
        };
        let main_of = |v: &[BusInfo]| v.iter().position(|b| b.busType == BusTypes_::kMain as i32).or(if v.is_empty() { None } else { Some(0) });
        let ins_i = bus_infos(BusDirections_::kInput as i32);
        let outs_i = bus_infos(BusDirections_::kOutput as i32);
        let main_in = main_of(&ins_i);
        let main_out = main_of(&outs_i);
        for i in 0..ins_i.len() {
            component.activateBus(MediaTypes_::kAudio as i32, BusDirections_::kInput as i32, i as i32, 1);
        }
        let mut neben_aktiv = 0usize;
        for i in 0..outs_i.len() {
            let an = Some(i) == main_out || neben_aktiv < osynth_ipc::MAX_NEBEN_BUSSE;
            if Some(i) != main_out && an {
                neben_aktiv += 1;
            }
            component.activateBus(MediaTypes_::kAudio as i32, BusDirections_::kOutput as i32, i as i32, an as u8);
        }
        if component.getBusCount(MediaTypes_::kEvent as i32, BusDirections_::kInput as i32) > 0 {
            component.activateBus(MediaTypes_::kEvent as i32, BusDirections_::kInput as i32, 0, 1);
        }
        let processor = component.cast::<IAudioProcessor>().ok_or("kein IAudioProcessor")?;
        // Stereo verlangen (3 = L|R); lehnt das Plugin ab (Mono-Plugins), bleibt seine eigene Anordnung.
        let mut ins: Vec<SpeakerArrangement> = ins_i.iter().map(|_| 3u64).collect();
        let mut outs: Vec<SpeakerArrangement> = outs_i.iter().map(|_| 3u64).collect();
        if processor.setBusArrangements(ins.as_mut_ptr(), ins.len() as i32, outs.as_mut_ptr(), outs.len() as i32) != kResultOk {
            crate::log("setBusArrangements(Stereo) abgelehnt, Plugin behält seine Kanalzahl");
        }
        let in_buses: Vec<i32> = bus_infos(BusDirections_::kInput as i32).iter().map(|b| b.channelCount).collect();
        let out_buses: Vec<i32> = bus_infos(BusDirections_::kOutput as i32).iter().map(|b| b.channelCount).collect();
        let neben = |v: &[i32], m: Option<usize>| -> Vec<u32> { v.iter().enumerate().filter(|(i, _)| Some(*i) != m).map(|(_, c)| (*c).max(0) as u32).collect() };
        crate::neben_melden(&neben(&in_buses, main_in), &neben(&out_buses, main_out));
        let mut setup = ProcessSetup {
            processMode: ProcessModes_::kRealtime as i32,
            symbolicSampleSize: SymbolicSampleSizes_::kSample32 as i32,
            maxSamplesPerBlock: osynth_ipc::MAX_FRAMES as i32,
            sampleRate: sr,
        };
        if processor.setupProcessing(&mut setup) != kResultOk {
            return Err("setupProcessing".into());
        }
        if component.setActive(1) != kResultOk {
            return Err("setActive".into());
        }
        let latency = processor.getLatencySamples();

        // Komponentenzustand an Controller geben
        if let Some(c) = &controller {
            let s = new_stream(Vec::new());
            let sp = s.as_com_ref::<IBStream>().unwrap().as_ptr();
            if component.getState(sp) == kResultOk {
                s.pos.set(0);
                c.setComponentState(sp);
            }
        }
        let mut params = Vec::new();
        let mut read_only = Vec::new();
        if let Some(c) = &controller {
            for i in 0..c.getParameterCount() {
                let mut pi: ParameterInfo = std::mem::zeroed();
                c.getParameterInfo(i, &mut pi);
                params.push((pi.id, str128(&pi.title)));
                if pi.flags & ParameterInfo_::ParameterFlags_::kIsReadOnly != 0 {
                    read_only.push(pi.id);
                }
            }
        }
        read_only.sort_unstable();
        // MIDI-CC-Zuordnung vorab abfragen
        let mut midi_map = vec![KEIN_PARAM; 16 * MIDI_CTRLS].into_boxed_slice();
        if let Some(mm) = controller.as_ref().and_then(|c| c.cast::<IMidiMapping>()) {
            for ch in 0..16i16 {
                for cc in 0..MIDI_CTRLS as i16 {
                    let mut id: ParamID = 0;
                    if mm.getMidiControllerAssignment(0, ch, cc, &mut id) == kResultOk {
                        midi_map[ch as usize * MIDI_CTRLS + cc as usize] = id;
                    }
                }
            }
        }
        let mut fi: PFactoryInfo = std::mem::zeroed();
        factory.getFactoryInfo(&mut fi);

        let max_ch = in_buses.iter().chain(out_buses.iter()).map(|c| (*c).max(0) as usize).sum::<usize>() + 4;
        let in_ptrs: Vec<Vec<*mut f32>> = in_buses.iter().map(|c| vec![std::ptr::null_mut(); (*c).max(0) as usize]).collect();
        let out_ptrs: Vec<Vec<*mut f32>> = out_buses.iter().map(|c| vec![std::ptr::null_mut(); (*c).max(0) as usize]).collect();
        let ins_buf: Vec<AudioBusBuffers> = (0..in_buses.len()).map(|_| std::mem::zeroed()).collect();
        let outs_buf: Vec<AudioBusBuffers> = (0..out_buses.len()).map(|_| std::mem::zeroed()).collect();
        let mut ctx: ProcessContext = std::mem::zeroed();
        ctx.sampleRate = sr;
        ctx.tempo = 120.0;
        ctx.timeSigNumerator = 4;
        ctx.timeSigDenominator = 4;
        let processor_main = processor.clone();
        let audio = Vst3Audio {
            processor,
            events: ComWrapper::new(EventList { ev: UnsafeCell::new(Vec::with_capacity(MAX_EVENTS)) }),
            pin: ComWrapper::new(ParamChanges::new()),
            pout: ComWrapper::new(ParamChanges::new()),
            in_buses: in_buses.clone(),
            out_buses: out_buses.clone(),
            main_in,
            main_out,
            scratch: (0..max_ch).map(|_| vec![0.0; osynth_ipc::MAX_FRAMES]).collect(),
            ins_buf,
            outs_buf,
            in_ptrs,
            out_ptrs,
            ctx,
            sr,
            midi_map,
            from_main: from_main_c,
            to_main: to_main_p,
            sort_buf: Box::new([osynth_ipc::Ev::default(); osynth_ipc::MAX_EVENTS]),
            read_only,
        };
        let main = Vst3Main {
            _module: module,
            _host: host,
            component,
            controller,
            processor_main,
            name: cname,
            vendor: cstr_arr(&fi.vendor),
            params,
            view: None,
            frame: None,
            rl,
            win: Rc::new(RefCell::new(None)),
            latency: latency as u32,
            in_buses,
            out_buses,
            handler: hstate,
            _handler_obj: handler,
            from_audio: from_audio_c,
            einheiten: None,
        };
        Ok((Box::new(main), Box::new(audio)))
    }
}

impl Vst3Main {
    /// Einheit eines Parameters (`ParameterInfo::units`), einmal für alle gelesen: Der Messplatz
    /// fragt die Anzeige eines Parameters oft hintereinander ab.
    fn einheit(&mut self, id: u32) -> Result<String, String> {
        if self.einheiten.is_none() {
            let c = self.controller.as_ref().ok_or("kein Controller")?;
            let mut m = HashMap::new();
            unsafe {
                for i in 0..c.getParameterCount() {
                    let mut pi: ParameterInfo = std::mem::zeroed();
                    if c.getParameterInfo(i, &mut pi) == kResultOk {
                        m.insert(pi.id, str128(&pi.units));
                    }
                }
            }
            self.einheiten = Some(m);
        }
        self.einheiten.as_ref().and_then(|m| m.get(&id).cloned()).ok_or(format!("Parameter {id} gibt es nicht"))
    }
}

impl MainSide for Vst3Main {
    fn info(&mut self) -> serde_json::Value {
        let c = self.controller.clone();
        let sample: Vec<_> = self
            .params
            .iter()
            .take(60)
            .map(|(id, t)| {
                let v = c.as_ref().map(|c| unsafe { c.getParamNormalized(*id) });
                serde_json::json!([id, t, v])
            })
            .collect();
        serde_json::json!({
            "format": "vst3", "name": self.name, "vendor": self.vendor,
            "latency_samples": self.latency, "param_count": self.params.len(), "params_first": sample,
            "audio_in_buses": self.in_buses, "audio_out_buses": self.out_buses,
            "neben_eingaenge": crate::shm().map(|s| s.neben_eingaenge().into_iter().map(|b| b.kanaele).collect::<Vec<_>>()).unwrap_or_default(),
            "neben_ausgaenge": crate::shm().map(|s| s.neben_ausgaenge().into_iter().map(|b| b.kanaele).collect::<Vec<_>>()).unwrap_or_default(),
        })
    }
    fn params(&mut self) -> Vec<serde_json::Value> {
        let Some(c) = &self.controller else { return Vec::new() };
        let mut out = Vec::new();
        unsafe {
            for i in 0..c.getParameterCount() {
                let mut pi: ParameterInfo = std::mem::zeroed();
                if c.getParameterInfo(i, &mut pi) != kResultOk {
                    continue;
                }
                if pi.flags & ParameterInfo_::ParameterFlags_::kIsHidden != 0 {
                    continue;
                }
                let v = c.getParamNormalized(pi.id);
                let mut txt: String128 = [0; 128];
                let text = if c.getParamStringByValue(pi.id, v, &mut txt) == kResultOk { str128(&txt) } else { String::new() };
                let units = str128(&pi.units);
                let text = if !units.is_empty() && !text.is_empty() { format!("{text} {units}") } else { text };
                out.push(serde_json::json!({
                    "id": pi.id, "name": str128(&pi.title), "value": v, "default": pi.defaultNormalizedValue,
                    "text": text, "steps": pi.stepCount.max(0),
                    "automatable": pi.flags & ParameterInfo_::ParameterFlags_::kCanAutomate != 0,
                }));
            }
        }
        out
    }
    fn param_text(&mut self, id: u32, value: f64) -> Result<String, String> {
        let einheit = self.einheit(id)?;
        let c = self.controller.as_ref().ok_or("kein Controller")?;
        let mut txt: String128 = [0; 128];
        if unsafe { c.getParamStringByValue(id, value.clamp(0.0, 1.0), &mut txt) } != kResultOk {
            return Err(format!("Plugin liefert keine Anzeige für Parameter {id}"));
        }
        let text = str128(&txt);
        // wie in `params`: Einheit anhängen
        Ok(if !einheit.is_empty() && !text.is_empty() { format!("{text} {einheit}") } else { text })
    }
    fn param_value(&mut self, id: u32, text: &str) -> Result<f64, String> {
        let einheit = self.einheit(id)?;
        let c = self.controller.as_ref().ok_or("kein Controller")?;
        // erst der Text wie gegeben, dann ohne die angehängte Einheit
        let mut versuche = vec![text.trim()];
        if !einheit.is_empty()
            && let Some(ohne) = text.trim().strip_suffix(einheit.as_str())
        {
            versuche.push(ohne.trim());
        }
        for t in versuche {
            let mut w: Vec<u16> = t.encode_utf16().chain(std::iter::once(0)).collect();
            let mut v: ParamValue = 0.0;
            if unsafe { c.getParamValueByString(id, w.as_mut_ptr() as *mut TChar, &mut v) } == kResultOk && v.is_finite() {
                return Ok(v.clamp(0.0, 1.0));
            }
        }
        Err(format!("Plugin kann „{text}“ nicht in einen Wert umrechnen"))
    }
    fn get_state(&mut self) -> Result<Vec<u8>, String> {
        // Format: [len_comp u32][comp][ctrl]
        let sc = new_stream(Vec::new());
        let r = unsafe { self.component.getState(sc.as_com_ref::<IBStream>().unwrap().as_ptr()) };
        if r != kResultOk {
            return Err(format!("getState: {r}"));
        }
        let comp = sc.data.borrow().clone();
        let mut ctrl = Vec::new();
        if let Some(c) = &self.controller {
            let s2 = new_stream(Vec::new());
            if unsafe { c.getState(s2.as_com_ref::<IBStream>().unwrap().as_ptr()) } == kResultOk {
                ctrl = s2.data.borrow().clone();
            }
        }
        let mut out = (comp.len() as u32).to_le_bytes().to_vec();
        out.extend_from_slice(&comp);
        out.extend_from_slice(&ctrl);
        Ok(out)
    }
    fn set_state(&mut self, d: &[u8]) -> Result<(), String> {
        if d.len() < 4 {
            return Err("Zustand zu kurz".into());
        }
        let n = u32::from_le_bytes(d[..4].try_into().unwrap()) as usize;
        if d.len() < 4 + n {
            return Err("Zustand beschädigt".into());
        }
        let (comp, ctrl) = (&d[4..4 + n], &d[4 + n..]);
        unsafe {
            let s = new_stream(comp.to_vec());
            let r = self.component.setState(s.as_com_ref::<IBStream>().unwrap().as_ptr());
            if r != kResultOk {
                return Err(format!("setState: {r}"));
            }
            if let Some(c) = &self.controller {
                let s = new_stream(comp.to_vec());
                c.setComponentState(s.as_com_ref::<IBStream>().unwrap().as_ptr());
                if !ctrl.is_empty() {
                    let s = new_stream(ctrl.to_vec());
                    c.setState(s.as_com_ref::<IBStream>().unwrap().as_ptr());
                }
            }
            // W1: Latenz nach dem Laden eines Presets sofort neu abfragen
            let l = self.processor_main.getLatencySamples();
            if l != self.latency {
                self.latency = l;
                if let Some(h) = crate::header() {
                    h.plugin_latency.store(l, std::sync::atomic::Ordering::Release);
                }
                crate::melde(osynth_ipc::OUT_LATENZ, 0, l as f64);
            }
        }
        Ok(())
    }
    fn open_window(&mut self, rl: &RunLoopRef, scale: f64, title: &str) -> Result<serde_json::Value, String> {
        if let Some(w) = self.win.borrow().as_ref() {
            w.raise();
            return Ok(serde_json::json!({"api": "X11EmbedWindowID", "x11_window": w.window, "schon_offen": true}));
        }
        let c = self.controller.as_ref().ok_or("kein Controller")?;
        unsafe {
            let view = ComPtr::from_raw(c.createView(c"editor".as_ptr())).ok_or("Plugin liefert kein Fenster")?;
            let x11 = view.isPlatformTypeSupported(kPlatformTypeX11EmbedWindowID) == kResultOk;
            let wl = view.isPlatformTypeSupported(c"WaylandSurfaceID".as_ptr()) == kResultOk;
            if !x11 {
                return Err("Plugin unterstützt kein X11EmbedWindowID".into());
            }
            let mut scale_ok = None;
            if scale > 0.0
                && let Some(cs) = view.cast::<IPlugViewContentScaleSupport>() {
                    scale_ok = Some(cs.setContentScaleFactor(scale as f32) == kResultOk);
                }
            let frame = ComWrapper::new(Frame { rl: rl.clone(), win: self.win.clone() });
            view.setFrame(frame.as_com_ref::<IPlugFrame>().unwrap().as_ptr());
            let mut r: ViewRect = std::mem::zeroed();
            view.getSize(&mut r);
            let (w, h) = (
                r.right.saturating_sub(r.left).clamp(100, u16::MAX as i32) as u16,
                r.bottom.saturating_sub(r.top).clamp(100, u16::MAX as i32) as u16,
            );
            let resizable = view.canResize() == kResultOk;
            let win = X11Window::new(title, w, h, resizable)?;
            let wfd = win.fd();
            rl.add_extra_fd(wfd);
            let wid = win.window;
            *self.win.borrow_mut() = Some(win);
            let res = view.attached(wid as usize as *mut c_void, kPlatformTypeX11EmbedWindowID);
            if res != kResultOk {
                rl.remove_extra_fd(wfd);
                *self.win.borrow_mut() = None;
                return Err(format!("attached: {res}"));
            }
            self.view = Some(view);
            self.frame = Some(frame);
            let (nfd, nt) = rl.counts();
            Ok(serde_json::json!({
                "api": "X11EmbedWindowID", "wayland_supported": wl, "x11_window": wid,
                "size": [w, h], "content_scale": scale, "content_scale_accepted": scale_ok, "resizable": resizable,
                "runloop_fds": nfd, "runloop_timers": nt, "title": title,
            }))
        }
    }
    fn close_gui(&mut self) {
        if let Some(v) = self.view.take() {
            unsafe {
                v.removed();
                v.setFrame(std::ptr::null_mut());
            }
        }
        self.frame = None;
        // K1: X11-FD vor dem Schließen aus der RunLoop entfernen (sonst 100 % CPU POLLNVAL-Spin)
        if let Some(w) = self.win.borrow_mut().take() {
            self.rl.remove_extra_fd(w.fd());
        }
    }
    fn idle(&mut self) {
        // Werte, die der Prozessor bekommen hat, im Controller nachziehen (Fenster zeigt sie an)
        if let Some(c) = &self.controller {
            while let Ok((id, v)) = self.from_audio.pop() {
                unsafe { c.setParamNormalized(id, v) };
            }
        }
        if self.handler.latency_changed.swap(false, std::sync::atomic::Ordering::AcqRel) {
            let l = unsafe { self.processor_main.getLatencySamples() };
            if l != self.latency {
                self.latency = l;
                if let Some(h) = crate::header() {
                    h.plugin_latency.store(l, std::sync::atomic::Ordering::Release);
                }
                crate::melde(osynth_ipc::OUT_LATENZ, 0, l as f64);
            }
        }
    }
    fn x11_event(&mut self) {
        let mut size = None;
        let mut closed = false;
        if let Some(w) = self.win.borrow_mut().as_mut() {
            size = w.pump();
            closed = w.closed;
        }
        if closed {
            self.close_gui();
            crate::melde(osynth_ipc::OUT_FENSTER_ZU, 0, 0.0);
            return;
        }
        if let (Some((w, h)), Some(v)) = (size, &self.view) {
            let mut r = ViewRect { left: 0, top: 0, right: w as i32, bottom: h as i32 };
            unsafe { v.onSize(&mut r) };
        }
    }
}

fn push_param(pin: &ParamChanges, id: u32, off: i32, v: f64) {
    if let Some(i) = pin.add(id) {
        let p = unsafe { &mut *pin.queues[i].pts.get() };
        if p.len() < p.capacity() {
            p.push((off, v));
        }
    }
}

impl AudioProc for Vst3Audio {
    fn start(&mut self) {
        unsafe { self.processor.setProcessing(1) };
        if let Some(h) = crate::header() {
            h.plugin_latency.store(unsafe { self.processor.getLatencySamples() }, std::sync::atomic::Ordering::Release);
        }
    }
    fn process(&mut self, h: &Header, n: usize) {
        // Ereignisse übertragen (nur innerhalb der vorab reservierten Kapazität)
        let ev = unsafe { &mut *self.events.ev.get() };
        ev.clear();
        self.pin.reset();
        self.pout.reset();
        // Änderungen aus dem Plugin-Fenster zuerst (Offset 0), danach die der Engine
        while let Ok((id, v)) = self.from_main.pop() {
            push_param(&self.pin, id, 0, v);
        }
        for e in crate::events_sorted(h, n, &mut self.sort_buf) {
            match e.kind {
                0 => {
                    let st = e.status & 0xF0;
                    let ch = (e.status & 0xF) as i16;
                    let mut x: Event = unsafe { std::mem::zeroed() };
                    x.sampleOffset = e.offset as i32;
                    x.busIndex = 0;
                    // Note-ID aus Kanal und Taste: Note-Off trifft so sicher die passende Note-On
                    let note_id = ch as i32 * 128 + e.d1 as i32;
                    match st {
                        0x90 if e.d2 > 0 => {
                            x.r#type = Event_::EventTypes_::kNoteOnEvent as u16;
                            x.__field0.noteOn = NoteOnEvent { channel: ch, pitch: e.d1 as i16, tuning: 0.0, velocity: e.d2 as f32 / 127.0, length: 0, noteId: note_id };
                        }
                        0x80 | 0x90 => {
                            x.r#type = Event_::EventTypes_::kNoteOffEvent as u16;
                            let vel = if st == 0x80 { e.d2 as f32 / 127.0 } else { 0.0 };
                            x.__field0.noteOff = NoteOffEvent { channel: ch, pitch: e.d1 as i16, velocity: vel, noteId: note_id, tuning: 0.0 };
                        }
                        0xA0 => {
                            x.r#type = Event_::EventTypes_::kPolyPressureEvent as u16;
                            x.__field0.polyPressure = PolyPressureEvent { channel: ch, pitch: e.d1 as i16, pressure: e.d2 as f32 / 127.0, noteId: note_id };
                        }
                        0xB0 | 0xD0 | 0xE0 => {
                            // VST3 kennt keine CC-Ereignisse: über IMidiMapping auf Parameter
                            let (ctrl, v) = match st {
                                0xB0 => (e.d1 as usize & 0x7F, e.d2 as f64 / 127.0),
                                0xD0 => (128, e.d1 as f64 / 127.0),
                                _ => (129, (((e.d2 as u32) << 7) | e.d1 as u32) as f64 / 16383.0),
                            };
                            let id = self.midi_map[ch as usize * MIDI_CTRLS + ctrl];
                            if id != KEIN_PARAM {
                                push_param(&self.pin, id, e.offset as i32, v);
                                let _ = self.to_main.push((id, v));
                            }
                            continue;
                        }
                        _ => continue,
                    }
                    if ev.len() < ev.capacity() {
                        ev.push(x);
                    }
                }
                1 => {
                    push_param(&self.pin, e.param_id, e.offset as i32, e.value);
                    let _ = self.to_main.push((e.param_id, e.value));
                    // Automation (OSY-21) ist keine Zustandsänderung: nicht jedes Mal sichern
                    if e.flags & osynth_ipc::EV_FLAG_AUTOMATION == 0 {
                        h.param_seq.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                }
                _ => {}
            }
        }
        // Puffer verdrahten: Haupt-Bus = unser Stereo-Kanal, alle weiteren Busse = eigene Ablagen (K6: kein 8-Bus-Limit)
        crate::clear_output(h, n);
        let mut si = 0usize;
        let nin = self.in_buses.len();
        let nout = self.out_buses.len();
        let mut neben = 0usize;
        for b in 0..nin {
            let ch = self.in_ptrs[b].len();
            let main = Some(b) == self.main_in;
            let bus = neben;
            if !main {
                neben += 1;
            }
            for c in 0..ch {
                let sc = if main { None } else { crate::neben_ein_kanal(h, bus, c) };
                self.in_ptrs[b][c] = if let Some(q) = sc {
                    q
                } else if main && ch == 1 {
                    let p = &mut self.scratch[si];
                    let in_l = unsafe { h.input_slice(0, n) };
                    let in_r = unsafe { h.input_slice(1, n) };
                    for i in 0..n {
                        p[i] = 0.5 * (in_l[i] + in_r[i]);
                    }
                    si += 1;
                    p.as_mut_ptr()
                } else if main && c < 2 {
                    h.input_ptr(c)
                } else {
                    let p = self.scratch[si].as_mut_ptr();
                    self.scratch[si][..n].fill(0.0);
                    si += 1;
                    p
                };
            }
            self.ins_buf[b].numChannels = ch as i32;
            self.ins_buf[b].silenceFlags = 0;
            self.ins_buf[b].__field0.channelBuffers32 = if ch > 0 { self.in_ptrs[b].as_mut_ptr() } else { std::ptr::null_mut() };
        }
        let mut neben_aus = 0usize;
        for b in 0..nout {
            let ch = self.out_ptrs[b].len();
            let main = Some(b) == self.main_out;
            let bus = neben_aus;
            if !main {
                neben_aus += 1;
            }
            for c in 0..ch {
                let aus = if main { None } else { crate::neben_aus_kanal(h, bus, c) };
                self.out_ptrs[b][c] = if let Some(q) = aus {
                    q
                } else if main && c < 2 {
                    h.output_ptr(c)
                } else {
                    let p = self.scratch[si].as_mut_ptr();
                    si += 1;
                    p
                };
            }
            self.outs_buf[b].numChannels = ch as i32;
            self.outs_buf[b].silenceFlags = 0;
            self.outs_buf[b].__field0.channelBuffers32 = if ch > 0 { self.out_ptrs[b].as_mut_ptr() } else { std::ptr::null_mut() };
        }
        // Transport der Engine; ohne Transport (Tempo 0) eigene Uhr mit 120 BPM, gestoppt
        let t = unsafe { h.transport() };
        {
            use ProcessContext_::StatesAndFlags_::*;
            let mut st = kContTimeValid | kSystemTimeValid | kTempoValid | kTimeSigValid | kProjectTimeMusicValid | kBarPositionValid;
            if t.tempo > 0.0 {
                self.ctx.tempo = t.tempo;
                self.ctx.projectTimeSamples = t.song_pos_samples;
                self.ctx.projectTimeMusic = t.song_pos_beats;
                self.ctx.barPositionMusic = t.bar_start_beats;
                if t.ts_num > 0 && t.ts_den > 0 {
                    self.ctx.timeSigNumerator = t.ts_num as i32;
                    self.ctx.timeSigDenominator = t.ts_den as i32;
                }
                if t.playing != 0 {
                    st |= kPlaying;
                }
                if t.recording != 0 {
                    st |= kRecording;
                }
                if t.looping != 0 {
                    st |= kCycleActive | kCycleValid;
                    self.ctx.cycleStartMusic = t.loop_start_beats;
                    self.ctx.cycleEndMusic = t.loop_end_beats;
                }
            } else {
                self.ctx.projectTimeMusic = self.ctx.projectTimeSamples as f64 / self.sr * self.ctx.tempo / 60.0;
                let bar = self.ctx.timeSigNumerator as f64 * 4.0 / self.ctx.timeSigDenominator.max(1) as f64;
                self.ctx.barPositionMusic = (self.ctx.projectTimeMusic / bar).floor() * bar;
            }
            self.ctx.state = st;
            self.ctx.systemTime = osynth_ipc::now_ns() as i64;
        }
        let mut data = ProcessData {
            processMode: ProcessModes_::kRealtime as i32,
            symbolicSampleSize: SymbolicSampleSizes_::kSample32 as i32,
            numSamples: n as i32,
            numInputs: nin as i32,
            numOutputs: nout as i32,
            inputs: if nin > 0 { self.ins_buf.as_mut_ptr() } else { std::ptr::null_mut() },
            outputs: if nout > 0 { self.outs_buf.as_mut_ptr() } else { std::ptr::null_mut() },
            inputParameterChanges: self.pin.as_com_ref::<IParameterChanges>().unwrap().as_ptr(),
            outputParameterChanges: self.pout.as_com_ref::<IParameterChanges>().unwrap().as_ptr(),
            inputEvents: self.events.as_com_ref::<IEventList>().unwrap().as_ptr(),
            outputEvents: std::ptr::null_mut(),
            processContext: &mut self.ctx,
        };
        let proc_ = &self.processor;
        crate::count_plugin_allocs(h, || unsafe { proc_.process(&mut data) });
        // Mono-Ausgang auf beide Seiten
        if let Some(b) = self.main_out {
            if self.out_buses.get(b).copied() == Some(1) {
                unsafe { h.output_copy_l_to_r(n) };
            }
        } else {
            crate::clear_output(h, n);
        }
        // Ausgabe-Parameter des Prozessors (Anzeigen, Pegel, interne Automation): an Controller und Host
        for i in 0..self.pout.used.get() {
            let q = &self.pout.queues[i];
            let pts = unsafe { &*q.pts.get() };
            if let Some((_, v)) = pts.last() {
                let _ = self.to_main.push((q.id.get(), *v));
                if self.read_only.binary_search(&q.id.get()).is_err() {
                    crate::melde_rt(h, osynth_ipc::OUT_PARAM, q.id.get(), *v);
                }
            }
        }
        if t.tempo <= 0.0 {
            self.ctx.projectTimeSamples += n as i64;
        }
        self.ctx.continousTimeSamples += n as i64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_cid_mehrbyte_utf8_ohne_panik() {
        // 1 + 2 + 29 = 32 Bytes, aber kein ASCII: darf nicht beim Slicing paniken.
        let non_ascii_32b = format!("aä{}", "a".repeat(29));
        assert_eq!(non_ascii_32b.len(), 32);
        assert_eq!(parse_cid(&non_ascii_32b), None);

        // Gültige 32-Hex-Zeichen-CID bleibt unverändert funktionsfähig.
        let valid = "0123456789abcdefABCDEF0123456789";
        assert!(parse_cid(valid).is_some());
    }

    #[test]
    fn attr_get_string_kleine_groesse_schreibt_nicht_oob() {
        let attrs = AttrList::default();
        let k = c"name";
        let val: [u16; 3] = [b'O' as u16, b'K' as u16, 0];
        unsafe {
            assert_eq!(attrs.setString(k.as_ptr(), val.as_ptr() as *const TChar), kResultOk);
            let mut canary: [TChar; 2] = [0x1234, 0x5678];
            let r0 = attrs.getString(k.as_ptr(), canary.as_mut_ptr(), 0);
            assert_eq!(r0, kInvalidArgument, "size == 0 muss kInvalidArgument liefern");
            assert_eq!(canary, [0x1234, 0x5678], "size == 0 darf Puffer nicht überschreiben");
            let r1 = attrs.getString(k.as_ptr(), canary.as_mut_ptr(), 1);
            assert_eq!(r1, kInvalidArgument, "size == 1 muss kInvalidArgument liefern");
            assert_eq!(canary, [0x1234, 0x5678], "size == 1 darf Puffer nicht überschreiben");
        }
    }

    #[test]
    fn stream_seek_ueberlauf_panict_nicht() {
        let s = Stream { data: RefCell::new(vec![1, 2, 3, 4]), pos: Cell::new(2) };
        let mut res: int64 = -1;
        let r = unsafe { s.seek(i64::MAX, IBStream_::IStreamSeekMode_::kIBSeekCur as int32, &mut res) };
        assert_eq!(r, kResultOk);
        assert_eq!(res, 4);
    }

    #[test]
    fn rl_register_fd_null_stuerzt_nicht_ab() {
        // Im Kindprozess ausführen, damit ein Null-Dereferenz-SIGSEGV als Testfehler statt Prozessabbruch sichtbar wird
        let pid = unsafe { libc::fork() };
        assert!(pid >= 0);
        if pid == 0 {
            let rl = crate::runloop::RunLoop::new();
            let r = unsafe { rl_register_fd(&rl, std::ptr::null_mut(), 0) };
            let code = if r == kInvalidArgument { 0 } else { 1 };
            unsafe { libc::_exit(code) };
        }
        let mut status = 0;
        assert_eq!(unsafe { libc::waitpid(pid, &mut status, 0) }, pid);
        assert!(
            libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0,
            "rl_register_fd(null) muss kInvalidArgument liefern statt abzustürzen (status={status}, sig={})",
            if libc::WIFSIGNALED(status) { libc::WTERMSIG(status) } else { 0 }
        );
    }

    #[test]
    fn com_callbacks_weisen_nullzeiger_und_grenzen_sauber_ab() {
        let rl = crate::runloop::RunLoop::new();
        let host = HostApp { rl: rl.clone() };
        let attrs = AttrList::default();
        let stream = Stream { data: RefCell::new(vec![10, 20, 30]), pos: Cell::new(0) };
        let frame = Frame { rl: rl.clone(), win: Rc::new(RefCell::new(None)) };
        let evs = EventList { ev: UnsafeCell::new(Vec::with_capacity(4)) };
        let queue = Queue { id: Cell::new(1), pts: UnsafeCell::new(Vec::with_capacity(4)) };
        let pc = ParamChanges::new();
        let k = c"test";
        let mut out_i = 0i64;
        let mut out_f = 0.0f64;
        let mut out_p: *const c_void = std::ptr::null();
        let mut out_sz = 0u32;
        let mut out_n = -1i32;

        unsafe {
            // RunLoop & HostApp
            assert_eq!(rl_register_fd(&rl, std::ptr::null_mut(), 0), kInvalidArgument);
            assert_eq!(rl_register_timer(&rl, std::ptr::null_mut(), 10), kInvalidArgument);
            assert_eq!(host.getName(std::ptr::null_mut()), kInvalidArgument);
            assert_eq!(host.createInstance(std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()), kInvalidArgument);

            // AttrList
            assert_eq!(attrs.setInt(std::ptr::null(), 1), kInvalidArgument);
            assert_eq!(attrs.getInt(std::ptr::null(), &mut out_i), kInvalidArgument);
            assert_eq!(attrs.getInt(k.as_ptr(), std::ptr::null_mut()), kInvalidArgument);
            assert_eq!(attrs.setFloat(std::ptr::null(), 1.0), kInvalidArgument);
            assert_eq!(attrs.getFloat(std::ptr::null(), &mut out_f), kInvalidArgument);
            assert_eq!(attrs.getFloat(k.as_ptr(), std::ptr::null_mut()), kInvalidArgument);
            assert_eq!(attrs.setString(std::ptr::null(), std::ptr::null()), kInvalidArgument);
            assert_eq!(attrs.setString(k.as_ptr(), std::ptr::null()), kInvalidArgument);
            assert_eq!(attrs.getString(std::ptr::null(), std::ptr::null_mut(), 8), kInvalidArgument);
            assert_eq!(attrs.getString(k.as_ptr(), std::ptr::null_mut(), 8), kInvalidArgument);
            // setBinary mit size==0 und null-Pointer: erlaubt (leerer Puffer, kein from_raw_parts UB)
            assert_eq!(attrs.setBinary(k.as_ptr(), std::ptr::null(), 0), kResultOk);
            // setBinary mit size>0 und null-Pointer: abgelehnt
            assert_eq!(attrs.setBinary(k.as_ptr(), std::ptr::null(), 4), kInvalidArgument);
            assert_eq!(attrs.setBinary(k.as_ptr(), [1u8].as_ptr() as *const c_void, (MAX_STREAM_BYTES + 1) as u32), kOutOfMemory);
            assert_eq!(attrs.getBinary(std::ptr::null(), &mut out_p, &mut out_sz), kInvalidArgument);
            assert_eq!(attrs.getBinary(k.as_ptr(), std::ptr::null_mut(), &mut out_sz), kInvalidArgument);
            assert_eq!(attrs.getBinary(k.as_ptr(), &mut out_p, std::ptr::null_mut()), kInvalidArgument);

            // Stream: Nullzeiger, Länge 0, Obergrenze 64 MiB
            assert_eq!(stream.read(std::ptr::null_mut(), 0, &mut out_n), kResultOk);
            assert_eq!(out_n, 0);
            assert_eq!(stream.read(std::ptr::null_mut(), 4, &mut out_n), kInvalidArgument);
            assert_eq!(stream.read(&mut out_i as *mut _ as *mut c_void, -1, &mut out_n), kInvalidArgument);
            assert_eq!(stream.write(std::ptr::null_mut(), 0, &mut out_n), kResultOk);
            assert_eq!(out_n, 0);
            assert_eq!(stream.write(std::ptr::null_mut(), 4, &mut out_n), kInvalidArgument);
            assert_eq!(stream.write(&mut out_i as *mut _ as *mut c_void, -1, &mut out_n), kInvalidArgument);
            assert_eq!(stream.write(&mut out_i as *mut _ as *mut c_void, (MAX_STREAM_BYTES + 1) as int32, &mut out_n), kOutOfMemory);

            // Frame, EventList, Queue, ParamChanges
            let mut rect = ViewRect { left: 100, top: 100, right: 50, bottom: 50 };
            assert_eq!(frame.resizeView(std::ptr::null_mut(), &mut rect), kInvalidArgument);
            assert_eq!(frame.resizeView(std::ptr::null_mut(), std::ptr::null_mut()), kInvalidArgument);
            assert_eq!(evs.getEvent(0, std::ptr::null_mut()), kInvalidArgument);
            assert_eq!(evs.addEvent(std::ptr::null_mut()), kInvalidArgument);
            assert_eq!(queue.getPoint(0, std::ptr::null_mut(), &mut out_f), kInvalidArgument);
            assert_eq!(queue.getPoint(0, &mut out_n, std::ptr::null_mut()), kInvalidArgument);
            assert!(pc.addParameterData(std::ptr::null(), std::ptr::null_mut()).is_null());
            assert!(pc.getParameterData(-1).is_null());
        }
    }
}
