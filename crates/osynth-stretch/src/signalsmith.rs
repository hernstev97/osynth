//! Signalsmith Stretch, offline wie `SignalsmithStretch::exact()`, aber stückweise, damit
//! zwischendurch abgebrochen werden kann:
//! 1. `outputSeek` mit dem Anfang des Eingangs: Der erste Ausgangs-Frame liegt danach genau
//!    auf Eingangs-Frame 0 (Vorlauf schon herausgerechnet).
//! 2. `process` über den Rest, in Stücken mit gleichem Verhältnis Eingang/Ausgang.
//! 3. `flush` für das letzte Stück, damit der Ausklang nicht abgeschnitten wird.

use std::ffi::c_void;

use crate::ffi::*;

/// Fester Zufalls-Seed wie im Blindtest: gleiches Material ergibt bitgleiches Ergebnis.
const SEED: i64 = 12345;
/// Ausgangs-Frames pro Stück
const STUECK: usize = 16_384;

struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { osynth_ss_delete(self.0) }
    }
}

pub(crate) fn rendern(
    kanaele: &[Vec<f32>],
    abtastrate: u32,
    faktor: f64,
    halbtoene: f64,
    n_out: usize,
    abbrechen: &dyn Fn() -> bool,
) -> Option<Vec<Vec<f32>>> {
    let c = kanaele.len();
    let h = Handle(unsafe { osynth_ss_new(c as i32, abtastrate as f32, SEED as _) });
    if halbtoene != 0.0 {
        unsafe { osynth_ss_set_transpose_semitones(h.0, halbtoene as f32) };
    }
    let il = unsafe { osynth_ss_input_latency(h.0) } as usize;
    let ol = unsafe { osynth_ss_output_latency(h.0) } as usize;

    // Eingang so lang machen, dass `outputSeek` genug Vorlauf hat. Kurze Clips bekommen
    // Stille angehängt; das Ergebnis wird hinterher auf `n_out` gekürzt.
    let n_in = kanaele[0].len();
    let rate_soll = 1.0 / faktor;
    let mindest = il + ((ol as f64) * (rate_soll + 1.0)).ceil() as usize + 2 * ol + 1;
    let n_in_p = n_in.max(mindest);
    // Ausgangslänge passend zum (ggf. verlängerten) Eingang, mindestens n_out
    let n_out_p = ((n_in_p as f64 * faktor).round() as usize).max(n_out);
    let ein: Vec<Vec<f32>> = kanaele
        .iter()
        .map(|k| {
            let mut v = k.clone();
            v.resize(n_in_p, 0.0);
            v
        })
        .collect();
    let mut aus: Vec<Vec<f32>> = vec![vec![0.0f32; n_out_p]; c];

    let rate = n_in_p as f32 / n_out_p as f32;
    let seek = (unsafe { osynth_ss_output_seek_length(h.0, rate) } as usize).min(n_in_p);
    let zeiger_ein = |ab: usize| -> Vec<*const f32> { ein.iter().map(|k| k[ab..].as_ptr()).collect() };
    unsafe { osynth_ss_output_seek(h.0, zeiger_ein(0).as_ptr(), seek as i32) };

    // wie exact(): int outputIndex = outputSamples - seekLength/playbackRate
    let ausgang_index = ((n_out_p as f32 - seek as f32 / rate) as i64).clamp(0, n_out_p as i64) as usize;
    let ein_rest = n_in_p - seek;
    let mut o = 0usize;
    let mut i = 0usize;
    while o < ausgang_index {
        if abbrechen() {
            return None;
        }
        let o_ende = (o + STUECK).min(ausgang_index);
        let i_ende = ((ein_rest as f64) * (o_ende as f64) / (ausgang_index as f64)).round() as usize;
        let i_ende = i_ende.min(ein_rest);
        let zi = zeiger_ein(seek + i);
        let za: Vec<*mut f32> = aus.iter_mut().map(|k| k[o..].as_mut_ptr()).collect();
        unsafe {
            osynth_ss_process(h.0, zi.as_ptr(), (i_ende - i) as i32, za.as_ptr(), (o_ende - o) as i32)
        };
        o = o_ende;
        i = i_ende;
    }
    if abbrechen() {
        return None;
    }
    let za: Vec<*mut f32> = aus.iter_mut().map(|k| k[ausgang_index..].as_mut_ptr()).collect();
    unsafe { osynth_ss_flush(h.0, za.as_ptr(), (n_out_p - ausgang_index) as i32, rate) };

    for k in aus.iter_mut() {
        k.truncate(n_out);
    }
    Some(aus)
}
