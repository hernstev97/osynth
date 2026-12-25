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
    if c == 0 || c > 64 || n_out > crate::MAX_STRETCH_FRAMES {
        return None;
    }
    let n_in = kanaele[0].len();
    if n_in > crate::MAX_STRETCH_FRAMES {
        return None;
    }
    let abtastrate = crate::abtastrate_bereinigen(abtastrate);
    let faktor = crate::faktor_bereinigen(faktor);
    let halbtoene = crate::halbtoene_bereinigen(halbtoene);
    let h = Handle(unsafe { osynth_ss_new(c as i32, abtastrate as f32, SEED as _) });
    if h.0.is_null() {
        return None;
    }
    if halbtoene != 0.0 {
        unsafe { osynth_ss_set_transpose_semitones(h.0, halbtoene as f32) };
    }
    let il = unsafe { osynth_ss_input_latency(h.0) }.max(0) as usize;
    let ol = unsafe { osynth_ss_output_latency(h.0) }.max(0) as usize;

    // Eingang so lang machen, dass `outputSeek` genug Vorlauf hat. Kurze Clips bekommen
    // Stille angehängt; das Ergebnis wird hinterher auf `n_out` gekürzt.
    let rate_soll = (1.0 / faktor).clamp(crate::FAKTOR_MIN, crate::FAKTOR_MAX);
    let mindest = il.saturating_add(((ol as f64) * (rate_soll + 1.0)).ceil() as usize).saturating_add(2 * ol + 1);
    let n_in_p = n_in.max(mindest);
    let n_out_p_f = (n_in_p as f64 * faktor).round();
    if n_in_p > crate::MAX_STRETCH_FRAMES || !n_out_p_f.is_finite() || n_out_p_f > crate::MAX_STRETCH_FRAMES as f64 {
        return None;
    }
    // Ausgangslänge passend zum (ggf. verlängerten) Eingang, mindestens n_out
    let n_out_p = (n_out_p_f as usize).max(n_out).max(1);
    if n_out_p > crate::MAX_STRETCH_FRAMES {
        return None;
    }
    let ein: Vec<Vec<f32>> = kanaele
        .iter()
        .map(|k| {
            let mut v = k.clone();
            v.resize(n_in_p, 0.0);
            v
        })
        .collect();
    let mut aus: Vec<Vec<f32>> = vec![vec![0.0f32; n_out_p]; c];

    let rate = (n_in_p as f32 / n_out_p as f32).max(1e-6);
    let seek = (unsafe { osynth_ss_output_seek_length(h.0, rate) }.max(0) as usize).min(n_in_p);
    let mut zi_buf: Vec<*const f32> = Vec::with_capacity(c);
    let mut za_buf: Vec<*mut f32> = Vec::with_capacity(c);
    zi_buf.extend(ein.iter().map(|k| k.as_ptr()));
    unsafe { osynth_ss_output_seek(h.0, zi_buf.as_ptr(), seek as i32) };

    // wie exact(): int outputIndex = outputSamples - seekLength/playbackRate
    let ausgang_index = ((n_out_p as f32 - seek as f32 / rate) as i64).clamp(0, n_out_p as i64) as usize;
    let ein_rest = n_in_p.saturating_sub(seek);
    let mut o = 0usize;
    let mut i = 0usize;
    while o < ausgang_index {
        if abbrechen() {
            return None;
        }
        let o_ende = (o + STUECK).min(ausgang_index);
        let i_ende = ((ein_rest as f64) * (o_ende as f64) / (ausgang_index as f64)).round() as usize;
        let i_ende = i_ende.clamp(i, ein_rest);
        zi_buf.clear();
        zi_buf.extend(ein.iter().map(|k| k[seek + i..].as_ptr()));
        za_buf.clear();
        za_buf.extend(aus.iter_mut().map(|k| k[o..].as_mut_ptr()));
        unsafe {
            osynth_ss_process(h.0, zi_buf.as_ptr(), (i_ende - i) as i32, za_buf.as_ptr(), (o_ende - o) as i32)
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
