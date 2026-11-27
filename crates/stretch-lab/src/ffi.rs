//! Rohe FFI-Deklarationen: Rubber Band (C-API, System), Bungee (C-Funktionstabelle, selbst gebaut),
//! Signalsmith Stretch und SoundTouch (über cpp/shims.cpp).
#![allow(non_camel_case_types, dead_code)]

use std::ffi::{c_char, c_double, c_float, c_int, c_long, c_uint, c_void};

// ---------------- Rubber Band ----------------
pub type RubberBandState = *mut c_void;

pub const RB_PROCESS_REALTIME: c_int = 0x0000_0001;
pub const RB_TRANSIENTS_CRISP: c_int = 0x0000_0000;
pub const RB_THREADING_NEVER: c_int = 0x0001_0000;
pub const RB_PITCH_HIGH_QUALITY: c_int = 0x0200_0000;
pub const RB_ENGINE_FINER: c_int = 0x2000_0000;

#[link(name = "rubberband")]
unsafe extern "C" {
    pub fn rubberband_new(
        sample_rate: c_uint,
        channels: c_uint,
        options: c_int,
        initial_time_ratio: c_double,
        initial_pitch_scale: c_double,
    ) -> RubberBandState;
    pub fn rubberband_delete(s: RubberBandState);
    pub fn rubberband_get_engine_version(s: RubberBandState) -> c_int;
    pub fn rubberband_get_preferred_start_pad(s: RubberBandState) -> c_uint;
    pub fn rubberband_get_start_delay(s: RubberBandState) -> c_uint;
    pub fn rubberband_get_latency(s: RubberBandState) -> c_uint;
    pub fn rubberband_get_samples_required(s: RubberBandState) -> c_uint;
    pub fn rubberband_set_max_process_size(s: RubberBandState, samples: c_uint);
    pub fn rubberband_process(s: RubberBandState, input: *const *const c_float, samples: c_uint, final_: c_int);
    pub fn rubberband_available(s: RubberBandState) -> c_int;
    pub fn rubberband_retrieve(s: RubberBandState, output: *const *mut c_float, samples: c_uint) -> c_uint;
}

// ---------------- Signalsmith + SoundTouch (Shim) ----------------
unsafe extern "C" {
    pub fn ss_new(channels: c_int, sample_rate: c_float, seed: c_long) -> *mut c_void;
    pub fn ss_delete(h: *mut c_void);
    pub fn ss_set_transpose_semitones(h: *mut c_void, semitones: c_float);
    pub fn ss_input_latency(h: *mut c_void) -> c_int;
    pub fn ss_output_latency(h: *mut c_void) -> c_int;
    pub fn ss_block_samples(h: *mut c_void) -> c_int;
    pub fn ss_interval_samples(h: *mut c_void) -> c_int;
    pub fn ss_process(h: *mut c_void, input: *const *const c_float, in_n: c_int, output: *const *mut c_float, out_n: c_int);
    pub fn ss_version(v: *mut c_int);

    pub fn st_new(sample_rate: c_int, channels: c_int) -> *mut c_void;
    pub fn st_delete(h: *mut c_void);
    pub fn st_set_tempo(h: *mut c_void, tempo: c_double);
    pub fn st_set_pitch_semitones(h: *mut c_void, st: c_double);
    pub fn st_put(h: *mut c_void, interleaved: *const c_float, frames: c_uint);
    pub fn st_receive(h: *mut c_void, interleaved: *mut c_float, max_frames: c_uint) -> c_uint;
    pub fn st_available(h: *mut c_void) -> c_uint;
    pub fn st_get_setting(h: *mut c_void, id: c_int) -> c_int;
    pub fn st_version() -> *const c_char;
}
pub const ST_SETTING_INITIAL_LATENCY: c_int = 8;
pub const ST_SETTING_NOMINAL_INPUT_SEQUENCE: c_int = 6;
pub const ST_SETTING_NOMINAL_OUTPUT_SEQUENCE: c_int = 7;

#[link(name = "SoundTouch")]
unsafe extern "C" {}

// ---------------- Bungee (C-Funktionstabelle aus bungee/Bungee.h) ----------------
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct BungeeRequest {
    pub position: c_double,
    pub speed: c_double,
    pub pitch: c_double,
    pub reset: bool,
    pub resample_mode: c_int, // 0 = autoOut
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct BungeeInputChunk {
    pub begin: c_int,
    pub end: c_int,
}

#[repr(C)]
#[derive(Debug)]
pub struct BungeeOutputChunk {
    pub data: *mut c_float,
    pub frame_count: c_int,
    pub channel_stride: isize,
    pub request: [*const BungeeRequest; 2],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct BungeeSampleRates {
    pub input: c_int,
    pub output: c_int,
}

#[repr(C)]
pub struct BungeeFunctions {
    pub edition: unsafe extern "C" fn() -> *const c_char,
    pub version: unsafe extern "C" fn() -> *const c_char,
    pub create: unsafe extern "C" fn(BungeeSampleRates, c_int, c_int) -> *mut c_void,
    pub destroy: unsafe extern "C" fn(*mut c_void),
    pub enable_instrumentation: unsafe extern "C" fn(*mut c_void, c_int),
    pub max_input_frame_count: unsafe extern "C" fn(*const c_void) -> c_int,
    pub preroll: unsafe extern "C" fn(*const c_void, *mut BungeeRequest),
    pub next: unsafe extern "C" fn(*const c_void, *mut BungeeRequest),
    pub specify_grain: unsafe extern "C" fn(*mut c_void, *const BungeeRequest, c_double) -> BungeeInputChunk,
    pub analyse_grain: unsafe extern "C" fn(*mut c_void, *const c_float, isize, c_int, c_int),
    pub synthesise_grain: unsafe extern "C" fn(*mut c_void, *mut BungeeOutputChunk),
    pub is_flushed: unsafe extern "C" fn(*const c_void) -> bool,
}

unsafe extern "C" {
    pub fn getFunctionsBungeeBasic() -> *const BungeeFunctions;
}
