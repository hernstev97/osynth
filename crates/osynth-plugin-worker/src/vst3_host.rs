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
    unsafe {
        vst3::com_scrape_types::Unknown::add_ref(h);
        if let Some(p) = ComPtr::from_raw(h) {
            rl.add_fd(fd, Target::Vst3Fd(p));
        }
    }
    kResultOk
}
unsafe fn rl_register_timer(rl: &RunLoopRef, h: *mut ITimerHandler, ms: TimerInterval) -> tresult {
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
        let n: Vec<u16> = "OSYNTH".encode_utf16().collect();
        let dst = unsafe { &mut *name };
        dst.fill(0);
        dst[..n.len()].copy_from_slice(&n);
        kResultOk
    }
    unsafe fn createInstance(&self, cid: *mut TUID, _iid: *mut TUID, obj: *mut *mut c_void) -> tresult {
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
fn key(id: *const c_char) -> Vec<u8> {
    unsafe { CStr::from_ptr(id) }.to_bytes().to_vec()
}
impl IAttributeListTrait for AttrList {
    unsafe fn setInt(&self, id: IAttributeList_::AttrID, value: int64) -> tresult {
        self.m.borrow_mut().insert(key(id), AttrVal::Int(value));
        kResultOk
    }
    unsafe fn getInt(&self, id: IAttributeList_::AttrID, value: *mut int64) -> tresult {
        match self.m.borrow().get(&key(id)) {
            Some(AttrVal::Int(v)) => {
                unsafe { *value = *v };
                kResultOk
            }
            _ => kResultFalse,
        }
    }
    unsafe fn setFloat(&self, id: IAttributeList_::AttrID, value: f64) -> tresult {
        self.m.borrow_mut().insert(key(id), AttrVal::Float(value));
        kResultOk
    }
    unsafe fn getFloat(&self, id: IAttributeList_::AttrID, value: *mut f64) -> tresult {
        match self.m.borrow().get(&key(id)) {
            Some(AttrVal::Float(v)) => {
                unsafe { *value = *v };
                kResultOk
            }
            _ => kResultFalse,
        }
    }
    unsafe fn setString(&self, id: IAttributeList_::AttrID, s: *const TChar) -> tresult {
        let mut v = Vec::new();
        let mut p = s;
        unsafe {
            while *p != 0 {
                v.push(*p as u16);
                p = p.add(1);
            }
        }
        self.m.borrow_mut().insert(key(id), AttrVal::Str(v));
        kResultOk
    }
    unsafe fn getString(&self, id: IAttributeList_::AttrID, s: *mut TChar, size: uint32) -> tresult {
        match self.m.borrow().get(&key(id)) {
            Some(AttrVal::Str(v)) => {
                let max = (size as usize / 2).saturating_sub(1);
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
        let v = unsafe { std::slice::from_raw_parts(data as *const u8, size as usize) }.to_vec();
        self.m.borrow_mut().insert(key(id), AttrVal::Bin(v));
        kResultOk
    }
    unsafe fn getBinary(&self, id: IAttributeList_::AttrID, data: *mut *const c_void, size: *mut uint32) -> tresult {
        let m = self.m.borrow();
        match m.get(&key(id)) {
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

struct Handler;
impl Class for Handler {
    type Interfaces = (IComponentHandler,);
}
impl IComponentHandlerTrait for Handler {
    unsafe fn beginEdit(&self, _id: ParamID) -> tresult {
        kResultOk
    }
    unsafe fn performEdit(&self, _id: ParamID, _v: ParamValue) -> tresult {
        kResultOk
    }
    unsafe fn endEdit(&self, _id: ParamID) -> tresult {
        kResultOk
    }
    unsafe fn restartComponent(&self, _flags: int32) -> tresult {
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
        let d = self.data.borrow();
        let p = self.pos.get();
        let k = (n.max(0) as usize).min(d.len().saturating_sub(p));
        unsafe {
            std::ptr::copy_nonoverlapping(d.as_ptr().add(p), buf as *mut u8, k);
            if !nread.is_null() {
                *nread = k as i32;
            }
        }
        self.pos.set(p + k);
        kResultOk
    }
    unsafe fn write(&self, buf: *mut c_void, n: int32, nwritten: *mut int32) -> tresult {
        let mut d = self.data.borrow_mut();
        let p = self.pos.get();
        let n = n.max(0) as usize;
        if d.len() < p + n {
            d.resize(p + n, 0);
        }
        unsafe {
            std::ptr::copy_nonoverlapping(buf as *const u8, d.as_mut_ptr().add(p), n);
            if !nwritten.is_null() {
                *nwritten = n as i32;
            }
        }
        self.pos.set(p + n);
        kResultOk
    }
    unsafe fn seek(&self, pos: int64, mode: int32, result: *mut int64) -> tresult {
        let len = self.data.borrow().len() as i64;
        let base = match mode as u32 {
            x if x == IBStream_::IStreamSeekMode_::kIBSeekSet as u32 => 0,
            x if x == IBStream_::IStreamSeekMode_::kIBSeekCur as u32 => self.pos.get() as i64,
            _ => len,
        };
        let np = (base + pos).clamp(0, len);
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
        let r = unsafe { &mut *r };
        if let Some(w) = self.win.borrow().as_ref() {
            w.resize((r.right - r.left) as u32, (r.bottom - r.top) as u32);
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
        let v = unsafe { &*self.ev.get() };
        match v.get(i as usize) {
            Some(x) => {
                unsafe { *e = *x };
                kResultOk
            }
            None => kResultFalse,
        }
    }
    unsafe fn addEvent(&self, e: *mut Event) -> tresult {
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
        match unsafe { (&*self.pts.get()).get(i as usize) } {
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
        if (i as usize) < self.used.get() { self.queue_ptr(i as usize) } else { std::ptr::null_mut() }
    }
    unsafe fn addParameterData(&self, id: *const ParamID, idx: *mut int32) -> *mut IParamValueQueue {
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

pub struct Vst3Main {
    _module: Rc<Module>,
    _host: ComWrapper<HostApp>,
    component: ComPtr<IComponent>,
    controller: Option<ComPtr<IEditController>>,
    name: String,
    vendor: String,
    params: Vec<(u32, String)>,
    view: Option<ComPtr<IPlugView>>,
    frame: Option<ComWrapper<Frame>>,
    win: Rc<RefCell<Option<X11Window>>>,
    latency: u32,
    in_buses: Vec<i32>,
    out_buses: Vec<i32>,
}

pub struct Vst3Audio {
    processor: ComPtr<IAudioProcessor>,
    events: ComWrapper<EventList>,
    pin: ComWrapper<ParamChanges>,
    pout: ComWrapper<ParamChanges>,
    in_buses: Vec<i32>,
    out_buses: Vec<i32>,
    scratch: Vec<Vec<f32>>,
    ctx: ProcessContext,
    sr: f64,
}
unsafe impl Send for Vst3Audio {}

pub fn load(bundle: &str, sr: f64, rl: RunLoopRef) -> Result<(Box<dyn MainSide>, Box<dyn AudioProc>), String> {
    let name = std::path::Path::new(bundle).file_stem().unwrap().to_string_lossy().to_string();
    let so = format!("{bundle}/Contents/x86_64-linux/{name}.so");
    let cso = CString::new(so.clone()).unwrap();
    let handle = unsafe { libc::dlopen(cso.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if handle.is_null() {
        return Err(format!("dlopen {so}: {}", unsafe { CStr::from_ptr(libc::dlerror()) }.to_string_lossy()));
    }
    let module = Rc::new(Module { handle });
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

        let mut cid: Option<TUID> = None;
        let mut cname = String::new();
        for i in 0..factory.countClasses() {
            let mut info: PClassInfo = std::mem::zeroed();
            factory.getClassInfo(i, &mut info);
            if cstr_arr(&info.category) == "Audio Module Class" {
                cid = Some(info.cid);
                cname = cstr_arr(&info.name);
                break;
            }
        }
        let cid = cid.ok_or("keine Audio-Klasse")?;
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
        let handler = ComWrapper::new(Handler);
        if let Some(c) = &controller {
            c.setComponentHandler(handler.to_com_ptr::<IComponentHandler>().unwrap().into_raw());
            if separate {
                if let (Some(a), Some(b)) = (component.cast::<IConnectionPoint>(), c.cast::<IConnectionPoint>()) {
                    a.connect(b.as_ptr());
                    b.connect(a.as_ptr());
                }
            }
        }
        std::mem::forget(handler);

        // Busse: Haupt-Audio-Ein/Ausgang und Ereignis-Eingang aktivieren
        let bus_channels = |dir| -> Vec<i32> {
            (0..component.getBusCount(MediaTypes_::kAudio as i32, dir))
                .map(|i| {
                    let mut bi: BusInfo = std::mem::zeroed();
                    component.getBusInfo(MediaTypes_::kAudio as i32, dir, i, &mut bi);
                    bi.channelCount
                })
                .collect()
        };
        let in_buses = bus_channels(BusDirections_::kInput as i32);
        let out_buses = bus_channels(BusDirections_::kOutput as i32);
        for (i, _) in in_buses.iter().enumerate() {
            component.activateBus(MediaTypes_::kAudio as i32, BusDirections_::kInput as i32, i as i32, (i == 0) as u8);
        }
        for (i, _) in out_buses.iter().enumerate() {
            component.activateBus(MediaTypes_::kAudio as i32, BusDirections_::kOutput as i32, i as i32, (i == 0) as u8);
        }
        if component.getBusCount(MediaTypes_::kEvent as i32, BusDirections_::kInput as i32) > 0 {
            component.activateBus(MediaTypes_::kEvent as i32, BusDirections_::kInput as i32, 0, 1);
        }
        let processor = component.cast::<IAudioProcessor>().ok_or("kein IAudioProcessor")?;
        let mut ins: Vec<SpeakerArrangement> = in_buses.iter().map(|_| 3u64).collect();
        let mut outs: Vec<SpeakerArrangement> = out_buses.iter().map(|_| 3u64).collect();
        processor.setBusArrangements(ins.as_mut_ptr(), ins.len() as i32, outs.as_mut_ptr(), outs.len() as i32);
        let in_buses = bus_channels(BusDirections_::kInput as i32);
        let out_buses = bus_channels(BusDirections_::kOutput as i32);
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
        if let Some(c) = &controller {
            for i in 0..c.getParameterCount().min(4000) {
                let mut pi: ParameterInfo = std::mem::zeroed();
                c.getParameterInfo(i, &mut pi);
                params.push((pi.id, str128(&pi.title)));
            }
        }
        let mut fi: PFactoryInfo = std::mem::zeroed();
        factory.getFactoryInfo(&mut fi);

        let max_ch = in_buses.iter().chain(out_buses.iter()).map(|c| *c as usize).sum::<usize>() + 4;
        let mut ctx: ProcessContext = std::mem::zeroed();
        ctx.sampleRate = sr;
        ctx.tempo = 120.0;
        ctx.timeSigNumerator = 4;
        ctx.timeSigDenominator = 4;
        let audio = Vst3Audio {
            processor,
            events: ComWrapper::new(EventList { ev: UnsafeCell::new(Vec::with_capacity(MAX_EVENTS)) }),
            pin: ComWrapper::new(ParamChanges::new()),
            pout: ComWrapper::new(ParamChanges::new()),
            in_buses: in_buses.clone(),
            out_buses: out_buses.clone(),
            scratch: (0..max_ch).map(|_| vec![0.0; osynth_ipc::MAX_FRAMES]).collect(),
            ctx,
            sr,
        };
        let main = Vst3Main {
            _module: module,
            _host: host,
            component,
            controller,
            name: cname,
            vendor: cstr_arr(&fi.vendor),
            params,
            view: None,
            frame: None,
            win: Rc::new(RefCell::new(None)),
            latency: latency.max(0) as u32,
            in_buses,
            out_buses,
        };
        Ok((Box::new(main), Box::new(audio)))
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
        })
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
        }
        Ok(())
    }
    fn open_gui(&mut self, rl: &RunLoopRef) -> Result<serde_json::Value, String> {
        let c = self.controller.as_ref().ok_or("kein Controller")?;
        unsafe {
            let view = ComPtr::from_raw(c.createView(c"editor".as_ptr())).ok_or("Plugin liefert kein Fenster")?;
            let x11 = view.isPlatformTypeSupported(kPlatformTypeX11EmbedWindowID) == kResultOk;
            let wl = view.isPlatformTypeSupported(c"WaylandSurfaceID".as_ptr()) == kResultOk;
            if !x11 {
                return Err("Plugin unterstützt kein X11EmbedWindowID".into());
            }
            let scale: f32 = std::env::var("OSYNTH_PLUGIN_SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let mut scale_ok = None;
            if scale > 0.0 {
                if let Some(cs) = view.cast::<IPlugViewContentScaleSupport>() {
                    scale_ok = Some(cs.setContentScaleFactor(scale) == kResultOk);
                }
            }
            let frame = ComWrapper::new(Frame { rl: rl.clone(), win: self.win.clone() });
            view.setFrame(frame.as_com_ref::<IPlugFrame>().unwrap().as_ptr());
            let mut r: ViewRect = std::mem::zeroed();
            view.getSize(&mut r);
            let (w, h) = ((r.right - r.left).max(100) as u16, (r.bottom - r.top).max(100) as u16);
            let title = format!("OSYNTH · {} · eigener Plugin-Prozess {} (X11 über XWayland)", self.name, std::process::id());
            let win = X11Window::new(&title, w, h)?;
            rl.add_extra_fd(win.fd());
            let wid = win.window;
            *self.win.borrow_mut() = Some(win);
            let res = view.attached(wid as usize as *mut c_void, kPlatformTypeX11EmbedWindowID);
            if res != kResultOk {
                return Err(format!("attached: {res}"));
            }
            self.view = Some(view);
            self.frame = Some(frame);
            let (nfd, nt) = rl.counts();
            Ok(serde_json::json!({
                "api": "X11EmbedWindowID", "wayland_supported": wl, "x11_window": wid,
                "size": [w, h], "content_scale": scale, "content_scale_accepted": scale_ok,
                "runloop_fds": nfd, "runloop_timers": nt, "title": title,
            }))
        }
    }
    fn close_gui(&mut self) {
        if let Some(v) = self.view.take() {
            unsafe { v.removed() };
        }
        *self.win.borrow_mut() = None;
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
            return;
        }
        if let (Some((w, h)), Some(v)) = (size, &self.view) {
            let mut r = ViewRect { left: 0, top: 0, right: w as i32, bottom: h as i32 };
            unsafe { v.onSize(&mut r) };
        }
    }
}

impl AudioProc for Vst3Audio {
    fn start(&mut self) {
        unsafe { self.processor.setProcessing(1) };
    }
    fn process(&mut self, h: &mut Header, n: usize) {
        // Ereignisse übertragen (nur innerhalb der vorab reservierten Kapazität)
        let ev = unsafe { &mut *self.events.ev.get() };
        ev.clear();
        self.pin.reset();
        self.pout.reset();
        for e in crate::events(h) {
            match e.kind {
                0 => {
                    let st = e.status & 0xF0;
                    let mut x: Event = unsafe { std::mem::zeroed() };
                    x.sampleOffset = e.offset as i32;
                    if st == 0x90 && e.d2 > 0 {
                        x.r#type = Event_::EventTypes_::kNoteOnEvent as u16;
                        x.__field0.noteOn = NoteOnEvent { channel: (e.status & 0xF) as i16, pitch: e.d1 as i16, tuning: 0.0, velocity: e.d2 as f32 / 127.0, length: 0, noteId: -1 };
                    } else if st == 0x80 || st == 0x90 {
                        x.r#type = Event_::EventTypes_::kNoteOffEvent as u16;
                        x.__field0.noteOff = NoteOffEvent { channel: (e.status & 0xF) as i16, pitch: e.d1 as i16, velocity: 0.0, noteId: -1, tuning: 0.0 };
                    } else {
                        continue;
                    }
                    if ev.len() < ev.capacity() {
                        ev.push(x);
                    }
                }
                1 => {
                    if let Some(i) = self.pin.add(e.param_id) {
                        let q = &self.pin.queues[i];
                        let p = unsafe { &mut *q.pts.get() };
                        if p.len() < p.capacity() {
                            p.push((e.offset as i32, e.value));
                        }
                    }
                }
                _ => {}
            }
        }
        // Puffer verdrahten: Bus 0 = unser Stereo-Kanal, weitere Busse = Ablage
        let mut si = 0;
        let mut ins: [AudioBusBuffers; 8] = unsafe { std::mem::zeroed() };
        let mut outs: [AudioBusBuffers; 8] = unsafe { std::mem::zeroed() };
        let mut in_ptrs: [[*mut f32; 8]; 8] = [[std::ptr::null_mut(); 8]; 8];
        let mut out_ptrs: [[*mut f32; 8]; 8] = [[std::ptr::null_mut(); 8]; 8];
        let nin = self.in_buses.len().min(8);
        let nout = self.out_buses.len().min(8);
        for b in 0..nin {
            let ch = (self.in_buses[b] as usize).min(8);
            for c in 0..ch {
                in_ptrs[b][c] = if b == 0 && c < 2 {
                    h.input[c].as_mut_ptr()
                } else {
                    let p = self.scratch[si].as_mut_ptr();
                    self.scratch[si][..n].fill(0.0);
                    si += 1;
                    p
                };
            }
            ins[b].numChannels = ch as i32;
            ins[b].__field0.channelBuffers32 = in_ptrs[b].as_mut_ptr();
        }
        for b in 0..nout {
            let ch = (self.out_buses[b] as usize).min(8);
            for c in 0..ch {
                out_ptrs[b][c] = if b == 0 && c < 2 {
                    h.output[c].as_mut_ptr()
                } else {
                    let p = self.scratch[si].as_mut_ptr();
                    si += 1;
                    p
                };
            }
            outs[b].numChannels = ch as i32;
            outs[b].__field0.channelBuffers32 = out_ptrs[b].as_mut_ptr();
        }
        self.ctx.state = (ProcessContext_::StatesAndFlags_::kPlaying | ProcessContext_::StatesAndFlags_::kTempoValid | ProcessContext_::StatesAndFlags_::kProjectTimeMusicValid) as u32;
        self.ctx.projectTimeMusic = self.ctx.projectTimeSamples as f64 / self.sr * self.ctx.tempo / 60.0;
        let mut data = ProcessData {
            processMode: ProcessModes_::kRealtime as i32,
            symbolicSampleSize: SymbolicSampleSizes_::kSample32 as i32,
            numSamples: n as i32,
            numInputs: nin as i32,
            numOutputs: nout as i32,
            inputs: ins.as_mut_ptr(),
            outputs: outs.as_mut_ptr(),
            inputParameterChanges: self.pin.as_com_ref::<IParameterChanges>().unwrap().as_ptr(),
            outputParameterChanges: self.pout.as_com_ref::<IParameterChanges>().unwrap().as_ptr(),
            inputEvents: self.events.as_com_ref::<IEventList>().unwrap().as_ptr(),
            outputEvents: std::ptr::null_mut(),
            processContext: &mut self.ctx,
        };
        let proc_ = &self.processor;
        crate::count_plugin_allocs(h, || unsafe { proc_.process(&mut data) });
        self.ctx.projectTimeSamples += n as i64;
        self.ctx.continousTimeSamples += n as i64;
    }
}
