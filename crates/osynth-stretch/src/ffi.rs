//! Rohe FFI: Rubber Band (C-API der Systembibliothek) und Signalsmith Stretch (über
//! `cpp/signalsmith.cpp`). Übernommen aus `stretch-lab`, nur die beiden Verfahren von OSYNTH.
#![allow(dead_code)]

use std::ffi::{c_double, c_float, c_int, c_long, c_uint, c_void};

// ---------------- Rubber Band ----------------
pub type RubberBandState = *mut c_void;

pub const RB_PROCESS_OFFLINE: c_int = 0x0000_0000;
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
    pub fn rubberband_get_samples_required(s: RubberBandState) -> c_uint;
    pub fn rubberband_set_max_process_size(s: RubberBandState, samples: c_uint);
    pub fn rubberband_set_time_ratio(s: RubberBandState, ratio: c_double);
    pub fn rubberband_set_expected_input_duration(s: RubberBandState, samples: c_uint);
    pub fn rubberband_set_key_frame_map(s: RubberBandState, count: c_uint, from: *mut c_uint, to: *mut c_uint);
    pub fn rubberband_study(s: RubberBandState, input: *const *const c_float, samples: c_uint, final_: c_int);
    pub fn rubberband_process(s: RubberBandState, input: *const *const c_float, samples: c_uint, final_: c_int);
    pub fn rubberband_available(s: RubberBandState) -> c_int;
    pub fn rubberband_retrieve(s: RubberBandState, output: *const *mut c_float, samples: c_uint) -> c_uint;
}

// ---------------- Signalsmith Stretch (Shim) ----------------
unsafe extern "C" {
    pub fn osynth_ss_new(channels: c_int, sample_rate: c_float, seed: c_long) -> *mut c_void;
    pub fn osynth_ss_delete(h: *mut c_void);
    pub fn osynth_ss_set_transpose_semitones(h: *mut c_void, semitones: c_float);
    pub fn osynth_ss_input_latency(h: *mut c_void) -> c_int;
    pub fn osynth_ss_output_latency(h: *mut c_void) -> c_int;
    pub fn osynth_ss_output_seek_length(h: *mut c_void, rate: c_float) -> c_int;
    pub fn osynth_ss_output_seek(h: *mut c_void, input: *const *const c_float, input_length: c_int);
    pub fn osynth_ss_process(
        h: *mut c_void,
        input: *const *const c_float,
        in_n: c_int,
        output: *const *mut c_float,
        out_n: c_int,
    );
    pub fn osynth_ss_flush(h: *mut c_void, output: *const *mut c_float, out_n: c_int, rate: c_float);
}
