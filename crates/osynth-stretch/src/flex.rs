//! Flex Time (OSY-55): Dehnen mit wechselndem Faktor nach einer [`FlexAbbildung`].
//!
//! Beide Verfahren rechnen den Clip **in einem Zug**, ohne Nähte zwischen den Bereichen
//! (Nähte mit Überblendung geben bei gehaltenen Tönen Phasenlöcher):
//!
//! * **Signalsmith** mit wechselnder Rate: Ein Ausgangs-Frame `o` gibt den Eingang wieder,
//!   der `outputLatency` Frames vorher bei `Lesekopf − inputLatency` lag. Damit `o` die Stelle
//!   `g(o)` des Eingangs zeigt (`g` = Umkehrung der Abbildung), steht der Lesekopf nach
//!   Ausgang `t` bei `g(t + outputLatency) + inputLatency`. So wird in kleinen Stücken
//!   gefüttert; der Vorlauf (`outputSeek`) bekommt `inputLatency + g(outputLatency)`.
//! * **Rubber Band R3** im Echtzeitbetrieb wie beim gewöhnlichen Dehnen; vor jedem Stück
//!   Eingang wird der Faktor auf die Steigung der Abbildung gesetzt, und zwar für die Stelle
//!   [`RB_VORHALT_48K`] Frames vor dem Stück (so weit läuft R3 intern nach). Rubber Bands
//!   Offline-Betrieb mit Keyframe-Map lag im Klick-Test bis 17 ms daneben und scheidet aus.
//!
//! Gemessen (`tests/flex.rs`, Klicks, Zeitfaktor 0,8 … 1,25, −3 … +4 Halbtöne, Marker 60 bis
//! 150 ms verschoben): Signalsmith höchstens 1,2 ms neben der Zielstelle, Rubber Band höchstens
//! 2,5 ms (der Rest kommt bei starkem Stauchen, Faktor unter 0,5, und bleibt danach als
//! Versatz; bei gewöhnlichen Verschiebungen unter 1 ms).
use osynth_modell::FlexAbbildung;

use crate::ffi::*;
use crate::{Stereo, StretchModus, Verfahren, verfahren};

/// Ausgangs-Frames je Stück bei Signalsmith (so genau folgt die Rate der Abbildung)
const STUECK: usize = 128;
const RB_BLOCK: usize = 4096;
const SEED: i64 = 12345;

/// Abbildung in Frames: Stützpunkte `(eingang, ausgang)`, streng steigend, mit (0, 0) und
/// dem Ende des Eingangs. Dahinter läuft sie mit der Steigung des letzten Stücks weiter.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameAbbildung {
    pub punkte: Vec<(f64, f64)>,
}

impl FrameAbbildung {
    /// Aus der Flex-Abbildung (Sekunden), dem Zeitfaktor (Projekttempo) und der Länge des
    /// Eingangs. Marker hinter dem Ende oder nicht streng monotone Punkte fallen weg.
    pub fn neu(flex: &FlexAbbildung, abtastrate: u32, zeitfaktor: f64, n_in: usize) -> FrameAbbildung {
        let sr = crate::abtastrate_bereinigen(abtastrate) as f64;
        let zeitfaktor = crate::faktor_bereinigen(zeitfaktor);
        let n = n_in as f64;
        let mut punkte = vec![(0.0, 0.0)];
        for p in &flex.punkte {
            let e = p.quelle_s * sr;
            let a = p.ziel_s * sr * zeitfaktor;
            let &(prev_e, prev_a) = punkte.last().expect("nie leer");
            if e.is_finite() && a.is_finite() && e < n - 1.0 && e > prev_e + 1e-6 && a > prev_a + 1e-6 {
                punkte.push((e, a));
            }
        }
        let &(prev_e, prev_a) = punkte.last().expect("nie leer");
        let ende_a = (flex.ziel(n / sr) * sr * zeitfaktor).max(prev_a + 1.0);
        if n > prev_e + 1e-6 && ende_a.is_finite() {
            punkte.push((n, ende_a));
        }
        FrameAbbildung { punkte }
    }

    /// Bereinigte Kopie mit ausschließlich endlichen, nicht-negativen, streng steigenden
    /// Stützpunkten (schützt vor manuell mit `NaN`/`Inf`/nicht-monotonen Werten gebauten
    /// `FrameAbbildung`-Instanzen).
    pub(crate) fn bereinigen(&self) -> FrameAbbildung {
        let mut punkte = Vec::with_capacity(self.punkte.len());
        for &(e, a) in &self.punkte {
            if !(e.is_finite() && a.is_finite() && e >= 0.0 && a >= 0.0) {
                continue;
            }
            match punkte.last().copied() {
                None => punkte.push((e, a)),
                Some((prev_e, prev_a)) if e > prev_e && a > prev_a => punkte.push((e, a)),
                _ => {}
            }
        }
        FrameAbbildung { punkte }
    }

    /// Ausgangslänge
    pub fn n_aus(&self) -> usize {
        self.punkte
            .last()
            .filter(|p| p.1.is_finite() && p.1 >= 0.0)
            .map(|p| p.1.round().min(usize::MAX as f64) as usize)
            .unwrap_or(0)
    }

    /// Ausgang → Eingang (`g`), linear weiter über beide Enden hinaus.
    pub fn eingang(&self, aus: f64) -> f64 {
        if !aus.is_finite() {
            return 0.0;
        }
        let p = &self.punkte;
        if p.len() < 2 {
            return aus;
        }
        let i = p.partition_point(|q| q.1 <= aus).clamp(1, p.len() - 1);
        let (a, b) = (p[i - 1], p[i]);
        let dy = b.1 - a.1;
        let res = if !dy.is_finite() || dy.abs() <= 1e-12 {
            a.0
        } else {
            a.0 + (aus - a.1) * (b.0 - a.0) / dy
        };
        if res.is_finite() { res } else { 0.0 }
    }

    /// Eingang → Ausgang.
    pub fn ausgang(&self, ein: f64) -> f64 {
        if !ein.is_finite() {
            return 0.0;
        }
        let p = &self.punkte;
        if p.len() < 2 {
            return ein;
        }
        let i = p.partition_point(|q| q.0 <= ein).clamp(1, p.len() - 1);
        let (a, b) = (p[i - 1], p[i]);
        let dx = b.0 - a.0;
        let res = if !dx.is_finite() || dx.abs() <= 1e-12 {
            a.1
        } else {
            a.1 + (ein - a.0) * (b.1 - a.1) / dx
        };
        if res.is_finite() { res } else { 0.0 }
    }
}

/// Wie [`crate::rendern`], dazu die Flex-Abbildung. Ohne wirksame Marker genau wie
/// [`crate::rendern`] (Faktor 1 und 0 Halbtöne also bitgleich). Ergebnislänge =
/// round(Zeitfaktor × Abbildung(Ende) × Rate); die Stelle `u` des Originals liegt im Ergebnis
/// bei Zeitfaktor × Abbildung(u).
pub fn rendern_flex(
    eingang: &Stereo,
    abtastrate: u32,
    modus: StretchModus,
    zeitfaktor: f64,
    halbtoene: f64,
    flex: &FlexAbbildung,
    abbrechen: &dyn Fn() -> bool,
) -> Option<Stereo> {
    if !flex.wirksam() {
        return crate::rendern(eingang, abtastrate, modus, zeitfaktor, halbtoene, abbrechen);
    }
    let faktor = crate::faktor_bereinigen(zeitfaktor);
    let halbtoene = crate::halbtoene_bereinigen(halbtoene);
    rendern_flex_mit(verfahren(modus, halbtoene), eingang, abtastrate, faktor, halbtoene, flex, abbrechen)
}

/// Wie [`rendern_flex`], mit fest gewähltem Verfahren (für Messungen).
pub fn rendern_flex_mit(
    verfahren: Verfahren,
    eingang: &Stereo,
    abtastrate: u32,
    zeitfaktor: f64,
    halbtoene: f64,
    flex: &FlexAbbildung,
    abbrechen: &dyn Fn() -> bool,
) -> Option<Stereo> {
    let zeitfaktor = crate::faktor_bereinigen(zeitfaktor);
    let halbtoene = crate::halbtoene_bereinigen(halbtoene);
    let abtastrate = crate::abtastrate_bereinigen(abtastrate);
    let n_in = eingang[0].len().max(eingang[1].len());
    let abb = FrameAbbildung::neu(flex, abtastrate, zeitfaktor, n_in);
    rendern_abbildung_mit(verfahren, eingang, abtastrate, zeitfaktor, halbtoene, &abb, abbrechen)
}

/// Dehnen nach einer beliebigen [`FrameAbbildung`] (OSY-23: Audioclips, die der Tempo-Karte
/// über einen Tempowechsel oder eine Rampe folgen, auch zusammen mit Flex). In einem Zug wie
/// [`rendern_flex`]: Die Stelle `e` des Eingangs liegt im Ergebnis bei `abb.ausgang(e)`.
/// Ergebnislänge = `abb.n_aus()`.
pub fn rendern_abbildung(
    eingang: &Stereo,
    abtastrate: u32,
    modus: StretchModus,
    halbtoene: f64,
    abb: &FrameAbbildung,
    abbrechen: &dyn Fn() -> bool,
) -> Option<Stereo> {
    let halbtoene = crate::halbtoene_bereinigen(halbtoene);
    let abtastrate = crate::abtastrate_bereinigen(abtastrate);
    let abb = abb.bereinigen();
    let n_in = eingang[0].len().max(eingang[1].len());
    let n_aus = abb.n_aus();
    // mittlerer Zeitfaktor: Bezug für die gemessene Restkorrektur von Rubber Band
    let mittel = if n_in > 0 && n_aus > 0 { crate::faktor_bereinigen(n_aus as f64 / n_in as f64) } else { 1.0 };
    rendern_abbildung_mit(verfahren(modus, halbtoene), eingang, abtastrate, mittel, halbtoene, &abb, abbrechen)
}

/// Wie [`rendern_abbildung`], mit fest gewähltem Verfahren und dem Zeitfaktor, für den die
/// Restkorrektur von Rubber Band gilt.
pub fn rendern_abbildung_mit(
    verfahren: Verfahren,
    eingang: &Stereo,
    abtastrate: u32,
    zeitfaktor: f64,
    halbtoene: f64,
    abb: &FrameAbbildung,
    abbrechen: &dyn Fn() -> bool,
) -> Option<Stereo> {
    if abbrechen() {
        return None;
    }
    let zeitfaktor = crate::faktor_bereinigen(zeitfaktor);
    let halbtoene = crate::halbtoene_bereinigen(halbtoene);
    let abtastrate = crate::abtastrate_bereinigen(abtastrate);
    let abb = abb.bereinigen();
    let n_in = eingang[0].len().max(eingang[1].len());
    let n_out = abb.n_aus();
    if n_in > crate::MAX_STRETCH_FRAMES || n_out > crate::MAX_STRETCH_FRAMES {
        return None;
    }
    if n_in == 0 || n_out == 0 {
        return Some([vec![0.0; n_out], vec![0.0; n_out]]);
    }
    let sauber = |k: &Vec<f32>| -> Vec<f32> {
        let mut v: Vec<f32> = k.iter().map(|&s| if s.is_finite() { s } else { 0.0 }).collect();
        v.resize(n_in, 0.0);
        v
    };
    let links = sauber(&eingang[0]);
    let mono = eingang[0] == eingang[1];
    let kanaele: Vec<Vec<f32>> = if mono { vec![links] } else { vec![links, sauber(&eingang[1])] };
    let mut aus = match verfahren {
        Verfahren::Signalsmith => signalsmith(&kanaele, abtastrate, halbtoene, &abb, n_out, abbrechen)?,
        Verfahren::RubberBand => rubberband(&kanaele, abtastrate, zeitfaktor, halbtoene, &abb, n_out, abbrechen)?,
    };
    for k in aus.iter_mut() {
        k.resize(n_out, 0.0);
        for s in k.iter_mut() {
            if !s.is_finite() {
                *s = 0.0;
            }
        }
    }
    let mut it = aus.into_iter();
    let l = it.next().unwrap_or_else(|| vec![0.0; n_out]);
    let r = it.next().unwrap_or_else(|| l.clone());
    Some([l, r])
}

struct SsHandle(*mut std::ffi::c_void);
impl Drop for SsHandle {
    fn drop(&mut self) {
        unsafe { osynth_ss_delete(self.0) }
    }
}

fn signalsmith(
    kanaele: &[Vec<f32>],
    abtastrate: u32,
    halbtoene: f64,
    abb: &FrameAbbildung,
    n_out: usize,
    abbrechen: &dyn Fn() -> bool,
) -> Option<Vec<Vec<f32>>> {
    let c = kanaele.len();
    if c == 0 || c > 64 || n_out > crate::MAX_STRETCH_FRAMES || kanaele[0].len() > crate::MAX_STRETCH_FRAMES {
        return None;
    }
    let abtastrate = crate::abtastrate_bereinigen(abtastrate);
    let halbtoene = crate::halbtoene_bereinigen(halbtoene);
    let h = SsHandle(unsafe { osynth_ss_new(c as i32, abtastrate as f32, SEED as _) });
    if h.0.is_null() {
        return None;
    }
    if halbtoene != 0.0 {
        unsafe { osynth_ss_set_transpose_semitones(h.0, halbtoene as f32) };
    }
    let il = unsafe { osynth_ss_input_latency(h.0) }.max(0) as f64;
    let ol = unsafe { osynth_ss_output_latency(h.0) }.max(0) as f64;
    // Lesekopf nach Ausgang t
    let kopf_f = |t: f64| -> f64 { abb.eingang(t + ol) + il };
    let vorlauf_f = kopf_f(0.0);
    let ende_f = kopf_f(n_out as f64);
    if !vorlauf_f.is_finite() || !ende_f.is_finite() {
        return None;
    }
    let vorlauf_roh_f = vorlauf_f.round().max(0.0);
    let ende_roh_f = ende_f.round().max(0.0);
    let n_ein_f = ende_roh_f.max(vorlauf_roh_f) + STUECK as f64;
    if !n_ein_f.is_finite() || n_ein_f > crate::MAX_STRETCH_FRAMES as f64 {
        return None;
    }
    let vorlauf_roh = vorlauf_roh_f as usize;
    let n_ein = n_ein_f as usize;
    let kopf = |t: f64| -> usize {
        let v = kopf_f(t);
        if v.is_finite() { v.round().clamp(0.0, crate::MAX_STRETCH_FRAMES as f64) as usize } else { 0 }
    };
    let ein: Vec<Vec<f32>> = kanaele
        .iter()
        .map(|k| {
            let mut v = k.clone();
            v.resize(v.len().max(n_ein), 0.0);
            v
        })
        .collect();
    let ein_len = ein[0].len();
    let mut aus: Vec<Vec<f32>> = vec![vec![0.0f32; n_out]; c];
    let mut zi_buf: Vec<*const f32> = Vec::with_capacity(c);
    let mut za_buf: Vec<*mut f32> = Vec::with_capacity(c);
    let vorlauf = vorlauf_roh.min(ein_len);
    zi_buf.extend(ein.iter().map(|k| k.as_ptr()));
    unsafe { osynth_ss_output_seek(h.0, zi_buf.as_ptr(), vorlauf.min(i32::MAX as usize) as i32) };
    let mut gelesen = vorlauf;
    let mut o = 0usize;
    let mut runden = 0usize;
    while o < n_out {
        runden += 1;
        if runden.is_multiple_of(64) && abbrechen() {
            return None;
        }
        let o_ende = (o + STUECK).min(n_out);
        let bis = kopf(o_ende as f64).clamp(gelesen, ein_len);
        let in_n = (bis - gelesen).min(i32::MAX as usize);
        zi_buf.clear();
        zi_buf.extend(ein.iter().map(|k| k[gelesen..].as_ptr()));
        za_buf.clear();
        za_buf.extend(aus.iter_mut().map(|k| k[o..].as_mut_ptr()));
        unsafe { osynth_ss_process(h.0, zi_buf.as_ptr(), in_n as i32, za_buf.as_ptr(), (o_ende - o) as i32) };
        gelesen = gelesen + in_n;
        o = o_ende;
    }
    Some(aus)
}

struct RbHandle(RubberBandState);
impl Drop for RbHandle {
    fn drop(&mut self) {
        unsafe { rubberband_delete(self.0) }
    }
}

/// Wie weit Rubber Band R3 den Faktor intern nachlaufen lässt, in Eingangs-Frames bei 48 kHz:
/// Der Faktor für das Stück ab Eingang `p` gilt für die Stelle `p − VORHALT`. Gemessen mit dem
/// Klick-Test (`tests/flex.rs`, `vorhalt_messen`): 1664 ergibt die kleinste Abweichung.
const RB_VORHALT_48K: f64 = 1664.0;

fn rubberband(
    kanaele: &[Vec<f32>],
    abtastrate: u32,
    zeitfaktor: f64,
    halbtoene: f64,
    abb: &FrameAbbildung,
    n_out: usize,
    abbrechen: &dyn Fn() -> bool,
) -> Option<Vec<Vec<f32>>> {
    rubberband_mit(kanaele, abtastrate, zeitfaktor, halbtoene, abb, n_out, RB_VORHALT_48K * abtastrate as f64 / 48_000.0, abbrechen)
}

/// Rubber Band R3 im Echtzeitbetrieb wie beim gewöhnlichen Dehnen (gleiche Einstellungen,
/// gleicher Klang), der Faktor folgt der Abbildung Stück für Stück. Vorlauf und Ausgleich wie
/// in `rubberband.rs`, dazu die gemessene Restkorrektur des Zeitfaktors.
#[allow(clippy::too_many_arguments)]
fn rubberband_mit(
    kanaele: &[Vec<f32>],
    abtastrate: u32,
    zeitfaktor: f64,
    halbtoene: f64,
    abb: &FrameAbbildung,
    n_out: usize,
    vorhalt: f64,
    abbrechen: &dyn Fn() -> bool,
) -> Option<Vec<Vec<f32>>> {
    let c = kanaele.len();
    if c == 0 || c > 64 || n_out > crate::MAX_STRETCH_FRAMES || kanaele[0].len() > crate::MAX_STRETCH_FRAMES {
        return None;
    }
    let abtastrate = crate::abtastrate_bereinigen(abtastrate);
    let zeitfaktor = crate::faktor_bereinigen(zeitfaktor);
    let halbtoene = crate::halbtoene_bereinigen(halbtoene);
    let n_in = kanaele[0].len();
    let optionen = RB_PROCESS_REALTIME | RB_ENGINE_FINER | RB_THREADING_NEVER | RB_PITCH_HIGH_QUALITY | RB_TRANSIENTS_CRISP;
    let steigung = |a: f64, b: f64| {
        let db = b - a;
        let raw = if db.is_finite() && db.abs() > 1e-12 {
            (abb.ausgang(b) - abb.ausgang(a)) / db
        } else {
            1.0
        };
        if raw.is_finite() && raw > 0.0 {
            raw.clamp(crate::FAKTOR_MIN, crate::FAKTOR_MAX)
        } else {
            1.0
        }
    };
    let st = RbHandle(unsafe { rubberband_new(abtastrate, c as u32, optionen, steigung(0.0, 1024.0), 2f64.powf(halbtoene / 12.0)) });
    if st.0.is_null() {
        return None;
    }
    unsafe { rubberband_set_max_process_size(st.0, RB_BLOCK as u32) };
    let korrektur = crate::korrektur(Verfahren::RubberBand, abtastrate, zeitfaktor, halbtoene);
    let stille = vec![0.0f32; RB_BLOCK];
    let stille_zeiger: Vec<*const f32> = (0..c).map(|_| stille.as_ptr()).collect();
    let mut vorlauf = unsafe { rubberband_get_preferred_start_pad(st.0) } as usize;
    while vorlauf > 0 {
        let n = vorlauf.min(RB_BLOCK);
        unsafe { rubberband_process(st.0, stille_zeiger.as_ptr(), n as u32, 0) };
        vorlauf -= n;
    }
    let mut verwerfen = (unsafe { rubberband_get_start_delay(st.0) } as i64 + korrektur).max(0) as usize;
    let mut aus: Vec<Vec<f32>> = vec![Vec::with_capacity(n_out); c];
    let vorne_stille = ((-korrektur).max(0) as usize).min(n_out);
    for a in aus.iter_mut() {
        a.resize(vorne_stille, 0.0);
    }
    let mut puffer: Vec<Vec<f32>> = vec![vec![0.0f32; RB_BLOCK]; c];
    let mut stueck: Vec<Vec<f32>> = vec![vec![0.0f32; RB_BLOCK]; c];
    let mut za_buf: Vec<*mut f32> = Vec::with_capacity(c);
    let mut zi_buf: Vec<*const f32> = Vec::with_capacity(c);
    let mut pos = 0usize;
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
            let n = (verfuegbar as usize).min(RB_BLOCK);
            za_buf.clear();
            za_buf.extend(puffer.iter_mut().map(|k| k.as_mut_ptr()));
            let n = (unsafe { rubberband_retrieve(st.0, za_buf.as_ptr(), n as u32) } as usize).min(RB_BLOCK);
            let weg = verwerfen.min(n);
            verwerfen -= weg;
            for (a, p) in aus.iter_mut().zip(&puffer) {
                a.extend_from_slice(&p[weg..n]);
            }
            continue;
        }
        let noetig = (unsafe { rubberband_get_samples_required(st.0) } as usize).clamp(1, RB_BLOCK);
        let a = pos as f64 - vorhalt;
        unsafe { rubberband_set_time_ratio(st.0, steigung(a, a + noetig as f64)) };
        let rest = n_in.saturating_sub(pos).min(noetig);
        for (s, k) in stueck.iter_mut().zip(kanaele) {
            s[..noetig].fill(0.0);
            if rest > 0 {
                s[..rest].copy_from_slice(&k[pos..pos + rest]);
            }
        }
        zi_buf.clear();
        zi_buf.extend(stueck.iter().map(|k| k.as_ptr()));
        unsafe { rubberband_process(st.0, zi_buf.as_ptr(), noetig as u32, 0) };
        pos += noetig;
    }
    for k in aus.iter_mut() {
        k.truncate(n_out);
    }
    Some(aus)
}

/// Für den Klick-Test: Rubber Band mit frei gewähltem Vorhalt.
#[doc(hidden)]
pub fn rubberband_vorhalt(eingang: &[f32], abtastrate: u32, zeitfaktor: f64, halbtoene: f64, flex: &FlexAbbildung, vorhalt: f64) -> Vec<f32> {
    let abb = FrameAbbildung::neu(flex, abtastrate, zeitfaktor, eingang.len());
    rubberband_mit(&[eingang.to_vec()], abtastrate, zeitfaktor, halbtoene, &abb, abb.n_aus(), vorhalt, &|| false)
        .and_then(|mut v| v.pop())
        .unwrap_or_default()
}
