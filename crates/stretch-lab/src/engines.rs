//! Einheitliche Streaming-Schnittstelle über alle Verfahren.
//!
//! Jedes Verfahren wird so betrieben, wie eine DAW es beim Abspielen täte: Die Audio-Engine
//! fordert Blöcke fester Größe (hier 512 Frames) an, das Verfahren holt sich dafür so viel
//! Eingang, wie es braucht. Die Eingabe liegt komplett im Speicher (wie ein Clip in der DAW).

use crate::beats::Beats;
use crate::dsp::Stereo;
use crate::ffi::*;
use std::ffi::CStr;
use std::ptr;

pub const BLOCK: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize)]
pub enum Kind {
    RubberBand,
    Signalsmith,
    Bungee,
    Beats,
    SoundTouch,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::RubberBand, Kind::Signalsmith, Kind::Bungee, Kind::Beats, Kind::SoundTouch];
    pub fn id(self) -> &'static str {
        match self {
            Kind::RubberBand => "rubberband-r3",
            Kind::Signalsmith => "signalsmith",
            Kind::Bungee => "bungee",
            Kind::Beats => "beats",
            Kind::SoundTouch => "soundtouch",
        }
    }
    pub fn label(self) -> String {
        match self {
            Kind::RubberBand => format!("Rubber Band {} (R3 „finer“)", env!("RUBBERBAND_VERSION")),
            Kind::Signalsmith => {
                let mut v = [0i32; 3];
                unsafe { ss_version(v.as_mut_ptr()) };
                format!("Signalsmith Stretch 1.4.0 (intern {}.{}.{})", v[0], v[1], v[2])
            }
            Kind::Bungee => {
                let f = unsafe { &*getFunctionsBungeeBasic() };
                let v = unsafe { CStr::from_ptr((f.version)()) }.to_string_lossy().into_owned();
                let e = unsafe { CStr::from_ptr((f.edition)()) }.to_string_lossy().into_owned();
                format!("Bungee {e} {v}")
            }
            Kind::Beats => "Beats-Modus (eigen)".into(),
            Kind::SoundTouch => {
                let v = unsafe { CStr::from_ptr(st_version()) }.to_string_lossy().into_owned();
                format!("SoundTouch {v} (Anker)")
            }
        }
    }
}

/// Parameter einer Variante: `stretch` = Ausgangslänge / Eingangslänge, `semitones` = Tonhöhe.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub stretch: f64,
    pub semitones: f64,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Latency {
    /// Algorithmische Latenz in Millisekunden (bei Tempo 1,0), soweit die API sie angibt.
    pub ms: f64,
    /// Woher die Zahl kommt.
    pub source: String,
}

pub trait Engine {
    /// Schreibt die nächsten `n` Ausgangs-Frames nach out[c][..n].
    fn next_block(&mut self, out: &mut [Vec<f32>; 2], n: usize);
    /// So viele Ausgangs-Frames muss man am Anfang verwerfen, damit Ausgang und Eingang
    /// zeitlich übereinanderliegen (laut API).
    fn output_delay(&self) -> usize;
    fn latency(&self) -> Latency;
}

/// Liest nacheinander aus dem Eingangspuffer, nach dem Ende kommen Nullen.
struct Cursor<'a> {
    input: &'a Stereo,
    pos: usize,
    tmp: [Vec<f32>; 2],
}
impl<'a> Cursor<'a> {
    fn new(input: &'a Stereo) -> Self {
        Self { input, pos: 0, tmp: [Vec::new(), Vec::new()] }
    }
    fn take(&mut self, n: usize) -> &[Vec<f32>; 2] {
        for c in 0..2 {
            self.tmp[c].clear();
            let src = &self.input.ch[c];
            let end = (self.pos + n).min(src.len());
            if self.pos < end {
                self.tmp[c].extend_from_slice(&src[self.pos..end]);
            }
            self.tmp[c].resize(n, 0.0);
        }
        self.pos += n;
        &self.tmp
    }
}

pub fn make<'a>(kind: Kind, input: &'a Stereo, p: Params) -> Box<dyn Engine + 'a> {
    match kind {
        Kind::RubberBand => Box::new(RubberBand::new(input, p)),
        Kind::Signalsmith => Box::new(Signalsmith::new(input, p)),
        Kind::Bungee => Box::new(Bungee::new(input, p)),
        Kind::Beats => Box::new(Beats::new(input, p)),
        Kind::SoundTouch => Box::new(SoundTouch::new(input, p)),
    }
}

/// Rendert `out_len` zeitrichtige Frames (Latenz laut API schon abgezogen).
pub fn render(engine: &mut dyn Engine, out_len: usize, sr: u32) -> Stereo {
    let mut out = Stereo::silent(sr, 0);
    let mut buf = [vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]];
    let mut skip = engine.output_delay();
    while out.len() < out_len {
        engine.next_block(&mut buf, BLOCK);
        let from = skip.min(BLOCK);
        skip -= from;
        for c in 0..2 {
            out.ch[c].extend_from_slice(&buf[c][from..BLOCK]);
        }
    }
    for c in 0..2 {
        out.ch[c].truncate(out_len);
    }
    out
}

// ============================== Rubber Band ==============================
pub struct RubberBand<'a> {
    st: RubberBandState,
    cur: Cursor<'a>,
    delay: usize,
    sr: u32,
}

impl<'a> RubberBand<'a> {
    pub fn options() -> i32 {
        RB_PROCESS_REALTIME | RB_ENGINE_FINER | RB_THREADING_NEVER | RB_PITCH_HIGH_QUALITY | RB_TRANSIENTS_CRISP
    }
    pub fn new(input: &'a Stereo, p: Params) -> Self {
        let pitch = 2f64.powf(p.semitones / 12.0);
        let st = unsafe { rubberband_new(input.sr, 2, Self::options(), p.stretch, pitch) };
        assert_eq!(unsafe { rubberband_get_engine_version(st) }, 3, "R3-Engine erwartet");
        unsafe { rubberband_set_max_process_size(st, 4096) };
        // Empfohlenes Vorlauf-Polster aus Nullen, danach liefert getStartDelay die zu verwerfenden Frames.
        let pad = unsafe { rubberband_get_preferred_start_pad(st) } as usize;
        let zeros = vec![0.0f32; pad.max(1)];
        let ptrs = [zeros.as_ptr(), zeros.as_ptr()];
        let mut left = pad;
        while left > 0 {
            let n = left.min(4096);
            unsafe { rubberband_process(st, ptrs.as_ptr(), n as u32, 0) };
            left -= n;
        }
        let delay = unsafe { rubberband_get_start_delay(st) } as usize;
        Self { st, cur: Cursor::new(input), delay, sr: input.sr }
    }
}

impl Engine for RubberBand<'_> {
    fn next_block(&mut self, out: &mut [Vec<f32>; 2], n: usize) {
        while (unsafe { rubberband_available(self.st) }) < n as i32 {
            let req = (unsafe { rubberband_get_samples_required(self.st) } as usize).clamp(1, 4096);
            let inp = self.cur.take(req);
            let ptrs = [inp[0].as_ptr(), inp[1].as_ptr()];
            unsafe { rubberband_process(self.st, ptrs.as_ptr(), req as u32, 0) };
        }
        let ptrs = [out[0].as_mut_ptr(), out[1].as_mut_ptr()];
        let got = unsafe { rubberband_retrieve(self.st, ptrs.as_ptr(), n as u32) } as usize;
        debug_assert_eq!(got, n);
    }
    fn output_delay(&self) -> usize {
        self.delay
    }
    fn latency(&self) -> Latency {
        // Für die Latenz bei Tempo 1 eine eigene Instanz ohne Stretch abfragen.
        let st = unsafe { rubberband_new(self.sr, 2, Self::options(), 1.0, 1.0) };
        let start_delay = unsafe { rubberband_get_start_delay(st) } as f64;
        let pad = unsafe { rubberband_get_preferred_start_pad(st) } as f64;
        unsafe { rubberband_delete(st) };
        Latency {
            ms: start_delay * 1000.0 / self.sr as f64,
            source: format!("getStartDelay() = {start_delay} Frames (getPreferredStartPad() = {pad})"),
        }
    }
}
impl Drop for RubberBand<'_> {
    fn drop(&mut self) {
        unsafe { rubberband_delete(self.st) }
    }
}

// ============================== Signalsmith ==============================
pub struct Signalsmith<'a> {
    h: *mut std::ffi::c_void,
    cur: Cursor<'a>,
    rate_acc: f64,
    stretch: f64,
    sr: u32,
}

impl<'a> Signalsmith<'a> {
    pub fn new(input: &'a Stereo, p: Params) -> Self {
        let h = unsafe { ss_new(2, input.sr as f32, 12345) };
        unsafe { ss_set_transpose_semitones(h, p.semitones as f32) };
        Self { h, cur: Cursor::new(input), rate_acc: 0.0, stretch: p.stretch, sr: input.sr }
    }
}
impl Engine for Signalsmith<'_> {
    fn next_block(&mut self, out: &mut [Vec<f32>; 2], n: usize) {
        self.rate_acc += n as f64 / self.stretch;
        let k = self.rate_acc.floor() as usize;
        self.rate_acc -= k as f64;
        let inp = self.cur.take(k);
        let ip = [inp[0].as_ptr(), inp[1].as_ptr()];
        let op = [out[0].as_mut_ptr(), out[1].as_mut_ptr()];
        unsafe { ss_process(self.h, ip.as_ptr(), k as i32, op.as_ptr(), n as i32) };
    }
    fn output_delay(&self) -> usize {
        let il = unsafe { ss_input_latency(self.h) } as f64;
        let ol = unsafe { ss_output_latency(self.h) } as f64;
        (ol + il * self.stretch).round() as usize
    }
    fn latency(&self) -> Latency {
        let il = unsafe { ss_input_latency(self.h) };
        let ol = unsafe { ss_output_latency(self.h) };
        let bs = unsafe { ss_block_samples(self.h) };
        let iv = unsafe { ss_interval_samples(self.h) };
        Latency {
            ms: (il + ol) as f64 * 1000.0 / self.sr as f64,
            source: format!(
                "inputLatency() {il} + outputLatency() {ol} Frames (presetDefault: Block {bs}, Intervall {iv})"
            ),
        }
    }
}
impl Drop for Signalsmith<'_> {
    fn drop(&mut self) {
        unsafe { ss_delete(self.h) }
    }
}

// ============================== SoundTouch ==============================
pub struct SoundTouch<'a> {
    h: *mut std::ffi::c_void,
    cur: Cursor<'a>,
    inter: Vec<f32>,
    sr: u32,
}

impl<'a> SoundTouch<'a> {
    pub fn new(input: &'a Stereo, p: Params) -> Self {
        let h = unsafe { st_new(input.sr as i32, 2) };
        unsafe {
            st_set_tempo(h, 1.0 / p.stretch);
            st_set_pitch_semitones(h, p.semitones);
        }
        Self { h, cur: Cursor::new(input), inter: Vec::new(), sr: input.sr }
    }
}
impl Engine for SoundTouch<'_> {
    fn next_block(&mut self, out: &mut [Vec<f32>; 2], n: usize) {
        while (unsafe { st_available(self.h) } as usize) < n {
            let inp = self.cur.take(BLOCK);
            self.inter.clear();
            for i in 0..BLOCK {
                self.inter.push(inp[0][i]);
                self.inter.push(inp[1][i]);
            }
            unsafe { st_put(self.h, self.inter.as_ptr(), BLOCK as u32) };
        }
        self.inter.resize(2 * n, 0.0);
        let got = unsafe { st_receive(self.h, self.inter.as_mut_ptr(), n as u32) } as usize;
        debug_assert_eq!(got, n);
        for i in 0..n {
            out[0][i] = self.inter[2 * i];
            out[1][i] = self.inter[2 * i + 1];
        }
    }
    fn output_delay(&self) -> usize {
        0
    }
    fn latency(&self) -> Latency {
        let h = unsafe { st_new(self.sr as i32, 2) };
        unsafe { st_set_tempo(h, 1.0) };
        let il = unsafe { st_get_setting(h, ST_SETTING_INITIAL_LATENCY) };
        unsafe { st_delete(h) };
        Latency {
            ms: il as f64 * 1000.0 / self.sr as f64,
            source: format!("getSetting(SETTING_INITIAL_LATENCY) = {il} Frames"),
        }
    }
}
impl Drop for SoundTouch<'_> {
    fn drop(&mut self) {
        unsafe { st_delete(self.h) }
    }
}

// ============================== Bungee ==============================
/// Bungee arbeitet „granular“: Es fragt pro Korn einen Eingangsausschnitt an (wahlfreier Zugriff
/// auf den Clip) und liefert Ausgangsstücke variabler Länge. Wir puffern diese und geben
/// Blöcke fester Größe heraus.
pub struct Bungee {
    f: &'static BungeeFunctions,
    st: *mut std::ffi::c_void,
    req: BungeeRequest,
    planar: Vec<f32>, // [L | R], jeweils mit Polster vorne/hinten
    stride: usize,
    pad: usize,
    fifo: [std::collections::VecDeque<f32>; 2],
    sr: u32,
    lookahead: f64,
}

impl Bungee {
    pub fn new(input: &Stereo, p: Params) -> Self {
        let f = unsafe { &*getFunctionsBungeeBasic() };
        let sr = input.sr as i32;
        let st = unsafe { (f.create)(BungeeSampleRates { input: sr, output: sr }, 2, 0) };
        let mut req = BungeeRequest {
            position: 0.0,
            speed: 1.0 / p.stretch,
            pitch: 2f64.powf(p.semitones / 12.0),
            reset: true,
            resample_mode: 0,
        };
        unsafe { (f.preroll)(st, &mut req) };
        let maxin = unsafe { (f.max_input_frame_count)(st) } as usize;
        let pad = (-req.position).max(0.0).ceil() as usize + 2 * maxin + 16;
        let stride = input.len() + 2 * pad;
        let mut planar = vec![0.0f32; 2 * stride];
        for c in 0..2 {
            planar[c * stride + pad..c * stride + pad + input.len()].copy_from_slice(&input.ch[c]);
        }
        Self {
            f,
            st,
            req,
            planar,
            stride,
            pad,
            fifo: [Default::default(), Default::default()],
            sr: input.sr,
            lookahead: 0.0,
        }
    }

    fn grain(&mut self) {
        let f = self.f;
        let chunk = unsafe { (f.specify_grain)(self.st, &self.req, 0.0) };
        let begin = chunk.begin as isize + self.pad as isize;
        let end = chunk.end as isize + self.pad as isize;
        let (mute_head, mute_tail) = (
            (-begin).max(0) as i32,
            (end - self.stride as isize).max(0) as i32,
        );
        assert!(mute_head == 0 && mute_tail == 0, "Bungee-Polster zu klein");
        unsafe {
            (f.analyse_grain)(
                self.st,
                self.planar.as_ptr().offset(begin),
                self.stride as isize,
                mute_head,
                mute_tail,
            )
        };
        let mut oc = BungeeOutputChunk {
            data: ptr::null_mut(),
            frame_count: 0,
            channel_stride: 0,
            request: [ptr::null(), ptr::null()],
        };
        unsafe { (f.synthesise_grain)(self.st, &mut oc) };
        let n = oc.frame_count.max(0) as usize;
        if n > 0 && !oc.request[0].is_null() && !oc.request[1].is_null() {
            let p0 = unsafe { (*oc.request[0]).position };
            let p1 = unsafe { (*oc.request[1]).position };
            // Wie weit muss der Eingang über die gerade ausgegebene Position hinaus bekannt sein?
            if p1.is_finite() {
                self.lookahead = self.lookahead.max(chunk.end as f64 - p1);
            }
            for i in 0..n {
                // Position (in Eingangs-Frames) dieses Ausgangs-Frames; alles vor 0 ist Vorlauf.
                let pos = p0 + (p1 - p0) * i as f64 / n as f64;
                if !pos.is_finite() || pos < -1e-6 {
                    continue;
                }
                for c in 0..2 {
                    let s = unsafe { *oc.data.offset(c as isize * oc.channel_stride + i as isize) };
                    self.fifo[c].push_back(s);
                }
            }
        }
        unsafe { (f.next)(self.st, &mut self.req) };
        self.req.reset = false;
    }
}
impl Engine for Bungee {
    fn next_block(&mut self, out: &mut [Vec<f32>; 2], n: usize) {
        while self.fifo[0].len() < n {
            self.grain();
        }
        for c in 0..2 {
            for o in out[c][..n].iter_mut() {
                *o = self.fifo[c].pop_front().unwrap();
            }
        }
    }
    fn output_delay(&self) -> usize {
        0 // Bungee meldet pro Ausgangsstück die zugehörige Eingangsposition, wir richten direkt danach aus.
    }
    fn latency(&self) -> Latency {
        // Eigene Instanz bei Tempo 1: Vorausschau = Ende des angeforderten Eingangs minus aktuell
        // ausgegebene Position. Das entspricht Bungee::Stream::latency() im Push-Betrieb.
        let tmp = Stereo::silent(self.sr, self.sr as usize * 2);
        let mut b = Bungee::new(&tmp, Params { stretch: 1.0, semitones: 0.0 });
        let mut buf = [vec![0.0; BLOCK], vec![0.0; BLOCK]];
        for _ in 0..40 {
            b.next_block(&mut buf, BLOCK);
        }
        let la = b.lookahead;
        let maxin = unsafe { (self.f.max_input_frame_count)(self.st) };
        Latency {
            ms: la * 1000.0 / self.sr as f64,
            source: format!(
                "Vorausschau aus specifyGrain()/OutputChunk: {la:.0} Frames (maxInputFrameCount {maxin})"
            ),
        }
    }
}
impl Drop for Bungee {
    fn drop(&mut self) {
        unsafe { (self.f.destroy)(self.st) }
    }
}
