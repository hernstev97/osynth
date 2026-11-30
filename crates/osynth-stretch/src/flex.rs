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
    /// Eingangs. Marker hinter dem Ende fallen weg.
    pub fn neu(flex: &FlexAbbildung, abtastrate: u32, zeitfaktor: f64, n_in: usize) -> FrameAbbildung {
        let sr = abtastrate.max(1) as f64;
        let n = n_in as f64;
        let mut punkte = vec![(0.0, 0.0)];
        for p in &flex.punkte {
            let e = p.quelle_s * sr;
            if e < n - 1.0 {
                punkte.push((e, p.ziel_s * sr * zeitfaktor));
            }
        }
        punkte.push((n, flex.ziel(n / sr) * sr * zeitfaktor));
        FrameAbbildung { punkte }
    }

    /// Ausgangslänge
    pub fn n_aus(&self) -> usize {
        self.punkte.last().map(|p| p.1.round().max(0.0) as usize).unwrap_or(0)
    }

    /// Ausgang → Eingang (`g`), linear weiter über beide Enden hinaus.
    pub fn eingang(&self, aus: f64) -> f64 {
        let p = &self.punkte;
        if p.len() < 2 {
            return aus;
        }
        let i = p.partition_point(|q| q.1 <= aus).clamp(1, p.len() - 1);
        let (a, b) = (p[i - 1], p[i]);
        a.0 + (aus - a.1) * (b.0 - a.0) / (b.1 - a.1)
    }

    /// Eingang → Ausgang.
    pub fn ausgang(&self, ein: f64) -> f64 {
        let p = &self.punkte;
        if p.len() < 2 {
            return ein;
        }
        let i = p.partition_point(|q| q.0 <= ein).clamp(1, p.len() - 1);
        let (a, b) = (p[i - 1], p[i]);
        a.1 + (ein - a.0) * (b.1 - a.1) / (b.0 - a.0)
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
    let faktor = if zeitfaktor.is_finite() && zeitfaktor > 0.0 { zeitfaktor } else { 1.0 };
    let halbtoene = if halbtoene.is_finite() { halbtoene } else { 0.0 };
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
    let halbtoene = if halbtoene.is_finite() { halbtoene } else { 0.0 };
    let n_in = eingang[0].len().max(eingang[1].len());
    // mittlerer Zeitfaktor: Bezug für die gemessene Restkorrektur von Rubber Band
    let mittel = if n_in > 0 { (abb.n_aus() as f64 / n_in as f64).clamp(1.0 / 64.0, 64.0) } else { 1.0 };
    rendern_abbildung_mit(verfahren(modus, halbtoene), eingang, abtastrate, mittel, halbtoene, abb, abbrechen)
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
    let n_in = eingang[0].len().max(eingang[1].len());
    let n_out = abb.n_aus();
    if n_in == 0 || n_out == 0 {
        return Some([vec![0.0; n_out], vec![0.0; n_out]]);
    }
    let abtastrate = abtastrate.max(1);
    let sauber = |k: &Vec<f32>| -> Vec<f32> {
        let mut v: Vec<f32> = k.iter().map(|&s| if s.is_finite() { s } else { 0.0 }).collect();
        v.resize(n_in, 0.0);
        v
    };
    let links = sauber(&eingang[0]);
    let mono = eingang[0] == eingang[1];
    let kanaele: Vec<Vec<f32>> = if mono { vec![links] } else { vec![links, sauber(&eingang[1])] };
    let mut aus = match verfahren {
        Verfahren::Signalsmith => signalsmith(&kanaele, abtastrate, halbtoene, abb, n_out, abbrechen)?,
        Verfahren::RubberBand => rubberband(&kanaele, abtastrate, zeitfaktor, halbtoene, abb, n_out, abbrechen)?,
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
    let h = SsHandle(unsafe { osynth_ss_new(c as i32, abtastrate as f32, SEED as _) });
    if halbtoene != 0.0 {
        unsafe { osynth_ss_set_transpose_semitones(h.0, halbtoene as f32) };
    }
    let il = unsafe { osynth_ss_input_latency(h.0) } as f64;
    let ol = unsafe { osynth_ss_output_latency(h.0) } as f64;
    // Lesekopf nach Ausgang t
    let kopf = |t: f64| -> usize { (abb.eingang(t + ol) + il).round().max(0.0) as usize };
    // Eingang mit Stille verlängern, so weit der Lesekopf am Ende reicht
    let n_ein = kopf(n_out as f64) + STUECK;
    let ein: Vec<Vec<f32>> = kanaele
        .iter()
        .map(|k| {
            let mut v = k.clone();
            v.resize(v.len().max(n_ein), 0.0);
            v
        })
        .collect();
    let mut aus: Vec<Vec<f32>> = vec![vec![0.0f32; n_out]; c];
    let zeiger_ein = |ab: usize| -> Vec<*const f32> { ein.iter().map(|k| k[ab..].as_ptr()).collect() };
    let vorlauf = kopf(0.0);
    unsafe { osynth_ss_output_seek(h.0, zeiger_ein(0).as_ptr(), vorlauf as i32) };
    let mut gelesen = vorlauf;
    let mut o = 0usize;
    let mut runden = 0usize;
    while o < n_out {
        runden += 1;
        if runden.is_multiple_of(64) && abbrechen() {
            return None;
        }
        let o_ende = (o + STUECK).min(n_out);
        let bis = kopf(o_ende as f64).max(gelesen);
        let zi = zeiger_ein(gelesen);
        let za: Vec<*mut f32> = aus.iter_mut().map(|k| k[o..].as_mut_ptr()).collect();
        unsafe { osynth_ss_process(h.0, zi.as_ptr(), (bis - gelesen) as i32, za.as_ptr(), (o_ende - o) as i32) };
        gelesen = bis;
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
    let n_in = kanaele[0].len();
    let optionen = RB_PROCESS_REALTIME | RB_ENGINE_FINER | RB_THREADING_NEVER | RB_PITCH_HIGH_QUALITY | RB_TRANSIENTS_CRISP;
    let steigung = |a: f64, b: f64| ((abb.ausgang(b) - abb.ausgang(a)) / (b - a)).clamp(1.0 / 64.0, 64.0);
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
    for a in aus.iter_mut() {
        a.resize((-korrektur).max(0) as usize, 0.0);
    }
    let mut puffer: Vec<Vec<f32>> = vec![vec![0.0f32; RB_BLOCK]; c];
    let mut stueck: Vec<Vec<f32>> = vec![vec![0.0f32; RB_BLOCK]; c];
    let mut pos = 0usize;
    let mut runden = 0usize;
    while aus[0].len() < n_out {
        runden += 1;
        if runden.is_multiple_of(8) && abbrechen() {
            return None;
        }
        let verfuegbar = unsafe { rubberband_available(st.0) };
        if verfuegbar > 0 {
            let n = (verfuegbar as usize).min(RB_BLOCK);
            let za: Vec<*mut f32> = puffer.iter_mut().map(|k| k.as_mut_ptr()).collect();
            let n = unsafe { rubberband_retrieve(st.0, za.as_ptr(), n as u32) } as usize;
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
        let zi: Vec<*const f32> = stueck.iter().map(|k| k.as_ptr()).collect();
        unsafe { rubberband_process(st.0, zi.as_ptr(), noetig as u32, 0) };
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
