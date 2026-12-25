//! Rubber Band 4 mit R3-Engine, im Echtzeitbetrieb mit denselben Einstellungen wie im
//! Blindtest (`ProcessRealTime`, `EngineFiner`, `ThreadingNever`, `PitchHighQuality`,
//! `TransientsCrisp`). Vorlauf nach `getPreferredStartPad()`, Ausgleich nach
//! `getStartDelay()`, dazu die gemessene Restkorrektur.

use crate::ffi::*;

const MAX_BLOCK: usize = 4096;

fn optionen() -> i32 {
    RB_PROCESS_REALTIME | RB_ENGINE_FINER | RB_THREADING_NEVER | RB_PITCH_HIGH_QUALITY | RB_TRANSIENTS_CRISP
}

struct Zustand(RubberBandState);
impl Drop for Zustand {
    fn drop(&mut self) {
        unsafe { rubberband_delete(self.0) }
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
    if c == 0 || c > 64 || n_out > crate::MAX_STRETCH_FRAMES || kanaele[0].len() > crate::MAX_STRETCH_FRAMES {
        return None;
    }
    let abtastrate = crate::abtastrate_bereinigen(abtastrate);
    let faktor = crate::faktor_bereinigen(faktor);
    let halbtoene = crate::halbtoene_bereinigen(halbtoene);
    let tonhoehe = 2f64.powf(halbtoene / 12.0);
    let st = Zustand(unsafe { rubberband_new(abtastrate, c as u32, optionen(), faktor, tonhoehe) });
    if st.0.is_null() {
        return None;
    }
    debug_assert_eq!(unsafe { rubberband_get_engine_version(st.0) }, 3, "R3-Engine erwartet");
    unsafe { rubberband_set_max_process_size(st.0, MAX_BLOCK as u32) };

    let stille = vec![0.0f32; MAX_BLOCK];
    let stille_zeiger: Vec<*const f32> = (0..c).map(|_| stille.as_ptr()).collect();
    let mut vorlauf = unsafe { rubberband_get_preferred_start_pad(st.0) } as usize;
    while vorlauf > 0 {
        let n = vorlauf.min(MAX_BLOCK);
        unsafe { rubberband_process(st.0, stille_zeiger.as_ptr(), n as u32, 0) };
        vorlauf -= n;
    }
    let mut verwerfen = unsafe { rubberband_get_start_delay(st.0) } as usize;

    let n_in = kanaele[0].len();
    let mut pos = 0usize;
    let mut aus: Vec<Vec<f32>> = vec![Vec::with_capacity(n_out); c];
    let mut puffer: Vec<Vec<f32>> = vec![vec![0.0f32; MAX_BLOCK]; c];
    let mut stueck: Vec<Vec<f32>> = vec![vec![0.0f32; MAX_BLOCK]; c];
    let mut za_buf: Vec<*mut f32> = Vec::with_capacity(c);
    let mut zi_buf: Vec<*const f32> = Vec::with_capacity(c);
    let mut runden = 0usize;
    while aus[0].len() < n_out {
        runden += 1;
        if runden.is_multiple_of(8) && abbrechen() {
            return None;
        }
        let verfuegbar = unsafe { rubberband_available(st.0) };
        if verfuegbar < 0 {
            break;
        }
        if verfuegbar > 0 {
            let n = (verfuegbar as usize).min(MAX_BLOCK);
            za_buf.clear();
            za_buf.extend(puffer.iter_mut().map(|k| k.as_mut_ptr()));
            let n = (unsafe { rubberband_retrieve(st.0, za_buf.as_ptr(), n as u32) } as usize).min(MAX_BLOCK);
            let weg = verwerfen.min(n);
            verwerfen -= weg;
            for (a, p) in aus.iter_mut().zip(&puffer) {
                a.extend_from_slice(&p[weg..n]);
            }
            continue;
        }
        let noetig = (unsafe { rubberband_get_samples_required(st.0) } as usize).clamp(1, MAX_BLOCK);
        if pos + noetig <= n_in {
            zi_buf.clear();
            zi_buf.extend(kanaele.iter().map(|k| k[pos..].as_ptr()));
            unsafe { rubberband_process(st.0, zi_buf.as_ptr(), noetig as u32, 0) };
        } else {
            // Ende des Clips: Rest plus Stille, damit der Ausklang herauskommt
            let rest = n_in.saturating_sub(pos);
            for (s, k) in stueck.iter_mut().zip(kanaele) {
                s[..noetig].fill(0.0);
                if rest > 0 {
                    s[..rest].copy_from_slice(&k[pos..pos + rest]);
                }
            }
            zi_buf.clear();
            zi_buf.extend(stueck.iter().map(|k| k.as_ptr()));
            unsafe { rubberband_process(st.0, zi_buf.as_ptr(), noetig as u32, 0) };
        }
        pos += noetig;
    }
    for k in aus.iter_mut() {
        k.truncate(n_out);
    }
    Some(aus)
}
