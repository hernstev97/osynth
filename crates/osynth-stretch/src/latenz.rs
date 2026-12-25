//! Latenzausgleich durch Messung.
//!
//! Der Durchstich hat gezeigt, dass die Latenzangaben der Bibliotheken nicht reichen.
//! Messung mit Klickzügen (je Klick das Maximum der Energie, Median über 80 Klicks, 48 kHz,
//! positiv = zu spät; `cargo test -p osynth-stretch --release -- --ignored --nocapture`):
//!
//! * **Signalsmith** im `exact()`-Ablauf (`outputSeek` + `process` + `flush`): höchstens
//!   ±0,4 ms über Faktor 0,5…2 und ±12 Halbtöne (Faktor 3: −1,2 ms). Keine Korrektur nötig.
//! * **Rubber Band R3** im Echtzeitbetrieb nach `getPreferredStartPad`/`getStartDelay`: Der
//!   Rest hängt vom internen Dehnverhältnis (Zeitfaktor × Tonhöhenfaktor) ab: −0,1 ms bei
//!   Faktor 1, −5,5 ms bei Faktor 2, −2,8 ms bei +12 Halbtönen, −9,8 ms bei Faktor 2 mit
//!   +12 Halbtönen. Keine einfache Formel, und bei großen Faktoren setzt Rubber Band einen
//!   Klick je nach Lage zum internen Raster bis ±2 ms verschieden. Deshalb misst [`korrektur`]
//!   den Rest für jede Einstellung einmal selbst (16 Klicks mit unregelmäßigem Abstand, je nach
//!   Faktor 3–5 s Audio, rund 0,3 s Rechenzeit) und merkt ihn sich für die Laufzeit des
//!   Programms. Danach: höchstens ±0,6 ms über Faktor 0,5…2 und ±12 Halbtöne (Faktor 3:
//!   −1,4 ms).

use std::collections::HashMap;
use std::sync::Mutex;

use crate::{Verfahren, rubberband, signalsmith};

/// (Abtastrate, Faktor × 10⁴, Halbtöne × 100) → Restversatz in Frames
type Messungen = HashMap<(u32, i64, i64), i64>;
static GEMESSEN: Mutex<Option<Messungen>> = Mutex::new(None);
/// Obergrenze des Caches, damit Ziehen an Tempo/Flex nicht unbegrenzt RAM belegt (W11).
const MAX_CACHE: usize = 256;
/// Obergrenze des Klick-Abstands in Sekunden, damit extreme Dehnungen (`faktor = 1/64`)
/// keine Minuten an Testaudio rendern (W11).
const MAX_ABSTAND_S: f64 = 0.5;

/// Restversatz in Frames, der nach dem Latenzausgleich laut API übrig bleibt
/// (positiv = Ergebnis kommt zu spät, so viele Frames werden zusätzlich verworfen).
pub fn korrektur(verfahren: Verfahren, abtastrate: u32, faktor: f64, halbtoene: f64) -> i64 {
    korrektur_abbrechbar(verfahren, abtastrate, faktor, halbtoene, &|| false).unwrap_or(0)
}

/// Wie [`korrektur`], bricht aber sauber mit `None` ab, wenn `abbrechen()` `true` liefert (W11).
pub fn korrektur_abbrechbar(
    verfahren: Verfahren,
    abtastrate: u32,
    faktor: f64,
    halbtoene: f64,
    abbrechen: &dyn Fn() -> bool,
) -> Option<i64> {
    match verfahren {
        Verfahren::Signalsmith => Some(0),
        Verfahren::RubberBand => {
            if abbrechen() {
                return None;
            }
            let abtastrate = crate::abtastrate_bereinigen(abtastrate);
            let faktor = crate::faktor_bereinigen(faktor);
            let halbtoene = crate::halbtoene_bereinigen(halbtoene);
            // Der Rest ändert sich stetig: auf 0,01 % bzw. 0,01 Halbtöne genau reicht.
            let schluessel = (abtastrate, (faktor * 1e4).round() as i64, (halbtoene * 100.0).round() as i64);
            if let Some(k) = GEMESSEN.lock().ok().and_then(|m| m.as_ref()?.get(&schluessel).copied()) {
                return Some(k);
            }
            let k = klick_versatz_abbrechbar(verfahren, abtastrate, faktor, halbtoene, false, KLICKS, ABSTAND_S, abbrechen)?
                .round() as i64;
            if let Ok(mut m) = GEMESSEN.lock() {
                let map = m.get_or_insert_with(HashMap::new);
                if map.len() >= MAX_CACHE {
                    map.clear();
                }
                map.insert(schluessel, k);
            }
            Some(k)
        }
    }
}

/// Klickzug: Einzel-Frame-Impulse, Anfang nach 0,25 s. Die Abstände schwanken nach dem
/// goldenen Schnitt zwischen `abstand` und `2 × abstand`, damit die Klicks über alle Lagen
/// zum internen Raster der Bibliothek verteilt sind. Sonst misst man bei großen Faktoren
/// immer dieselbe Phase (Rubber Band setzt einen Klick je nach Lage bis ±2 ms anders).
fn klickzug(abtastrate: u32, anzahl: usize, abstand_s: f64) -> (Vec<f32>, Vec<usize>) {
    const PHI: f64 = 0.618_033_988_749_895;
    let sr = abtastrate as f64;
    let mut t = 0.25;
    let mut pos = Vec::with_capacity(anzahl);
    for k in 0..anzahl {
        pos.push((t * sr) as usize);
        t += abstand_s * (1.0 + ((k as f64 + 1.0) * PHI).fract());
    }
    let n = ((t + 0.25) * sr) as usize;
    let mut v = vec![0.0f32; n];
    for &p in &pos {
        v[p] = 0.9;
    }
    (v, pos)
}

/// Misst, wie weit die Klicks im Ergebnis von `position × faktor` abweichen (Frames,
/// positiv = zu spät): je Klick das Maximum der über ±0,5 ms geglätteten Energie im
/// Fenster ±50 ms, davon der Median. `korrigiert = false` misst den Rest ohne Korrektur.
#[doc(hidden)]
pub fn klick_versatz(verfahren: Verfahren, abtastrate: u32, faktor: f64, halbtoene: f64, korrigiert: bool) -> f64 {
    klick_versatz_mit(verfahren, abtastrate, faktor, halbtoene, korrigiert, KLICKS, ABSTAND_S)
}

const KLICKS: usize = 16;
const ABSTAND_S: f64 = 0.12;

#[doc(hidden)]
pub fn klick_versatz_mit(
    verfahren: Verfahren,
    abtastrate: u32,
    faktor: f64,
    halbtoene: f64,
    korrigiert: bool,
    klicks: usize,
    abstand_min_s: f64,
) -> f64 {
    klick_versatz_abbrechbar(verfahren, abtastrate, faktor, halbtoene, korrigiert, klicks, abstand_min_s, &|| false)
        .unwrap_or(0.0)
}

fn klick_versatz_abbrechbar(
    verfahren: Verfahren,
    abtastrate: u32,
    faktor: f64,
    halbtoene: f64,
    korrigiert: bool,
    klicks: usize,
    abstand_min_s: f64,
    abbrechen: &dyn Fn() -> bool,
) -> Option<f64> {
    if abbrechen() {
        return None;
    }
    let abtastrate = crate::abtastrate_bereinigen(abtastrate);
    let faktor = crate::faktor_bereinigen(faktor);
    let halbtoene = crate::halbtoene_bereinigen(halbtoene);
    let sr = abtastrate as f64;
    let abstand_s = abstand_min_s.max((0.1 / faktor).min(MAX_ABSTAND_S));
    let (ein, pos) = klickzug(abtastrate, klicks, abstand_s);
    let n_out_f = (ein.len() as f64 * faktor).round();
    if !n_out_f.is_finite() || ein.len() > crate::MAX_STRETCH_FRAMES || n_out_f > crate::MAX_STRETCH_FRAMES as f64 {
        return Some(0.0);
    }
    let n_out = n_out_f as usize;
    let kanaele = vec![ein];
    let aus = if korrigiert {
        let st = [kanaele[0].clone(), kanaele[0].clone()];
        let [l, _] = crate::rendern_mit(verfahren, &st, abtastrate, faktor, halbtoene, abbrechen)?;
        l
    } else {
        let r = match verfahren {
            Verfahren::Signalsmith => signalsmith::rendern(&kanaele, abtastrate, faktor, halbtoene, n_out, abbrechen)?,
            Verfahren::RubberBand => rubberband::rendern(&kanaele, abtastrate, faktor, halbtoene, n_out, abbrechen)?,
        };
        r.into_iter().next().unwrap_or_default()
    };
    if aus.is_empty() {
        return Some(0.0);
    }
    let g = ((0.0005 * sr) as usize).max(1) as isize;
    let quadrat: Vec<f64> = aus.iter().map(|&s| (s as f64) * (s as f64)).collect();
    let mut summe = vec![0.0; quadrat.len() + 1];
    for (i, q) in quadrat.iter().enumerate() {
        summe[i + 1] = summe[i] + q;
    }
    let len = quadrat.len() as isize;
    let energie = |i: isize| summe[(i + g + 1).clamp(0, len) as usize] - summe[(i - g).clamp(0, len) as usize];
    let fenster = ((abstand_s * faktor * 0.45).min(0.05) * sr) as isize;
    let mut versaetze: Vec<f64> = pos
        .iter()
        .map(|&p| {
            let mitte = (p as f64 * faktor).round() as isize;
            let mut best = (f64::MIN, 0isize);
            for lag in -fenster..=fenster {
                let e = energie(mitte + lag);
                if e > best.0 {
                    best = (e, lag);
                }
            }
            best.1 as f64
        })
        .collect();
    versaetze.sort_by(f64::total_cmp);
    let m = versaetze.len();
    if m == 0 {
        return Some(0.0);
    }
    Some(0.5 * (versaetze[(m - 1) / 2] + versaetze[m / 2]))
}
