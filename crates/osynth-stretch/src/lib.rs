//! # osynth-stretch – Time-Stretch und Pitch für Audioclips
//!
//! Zwei Modi aus Stevens Blindtest (Durchstich, Abschnitt 3):
//! * **Rhythmisch**: Signalsmith Stretch (MIT), für Drums und Perkussives.
//! * **Tonal**: Rubber Band R3 (GPL), für Melodisches und jede Tonhöhenänderung.
//!
//! Welche Bibliothek tatsächlich rechnet, entscheidet [`verfahren`]: Jede Tonhöhenänderung
//! geht über Rubber Band (im Blindtest bei Pitch klar vorn, auch bei Drums im Mittel). Nur
//! „Rhythmisch“ ohne Tonhöhenänderung nimmt Signalsmith.
//!
//! Clips werden **nicht** im Audio-Thread gedehnt, sondern im Hintergrund vorab gerendert
//! (Rubber Band R3 braucht etwa 9 % eines Kerns pro Spur). Die Engine spielt bis zum Ende
//! des Renderns die ungedehnte Fassung bzw. Stille und tauscht dann atomar.
//!
//! ## Zeitrichtigkeit
//! Das Ergebnis ist **zeitrichtig**: Ein Ereignis bei Eingangs-Frame `i` liegt im Ergebnis bei
//! `i × zeitfaktor` (per Klick-Test auf ±1 ms geprüft, siehe `tests/stretch.rs`). Die Latenz
//! der Bibliotheken ist ausgeglichen. Die API-Angaben allein lagen im Durchstich bis 6 ms
//! daneben, bei Rubber Band mit großen Faktoren sogar bis 10 ms; deshalb misst
//! [`korrektur`] den Rest nach (Einzelheiten in `src/latenz.rs`).
//!
//! Faktor 1 und 0 Halbtöne liefern den Eingang **bitgleich** zurück.
//!
//! ## Flex Time (OSY-55)
//! [`rendern_flex`] dehnt mit wechselndem Faktor nach Flex-Markern, in einem Zug ohne Nähte
//! (Einzelheiten in `src/flex.rs`). [`transienten`] findet die Einsätze, an denen die
//! Oberfläche Marker anbietet.
pub use osynth_modell::StretchModus;

mod analyse;
mod ffi;
mod flex;
mod latenz;
mod rubberband;
mod signalsmith;
mod transienten;

pub use analyse::{Merkmale, merkmale, modus_vorschlag};
pub use flex::{FrameAbbildung, rendern_abbildung, rendern_abbildung_mit, rendern_flex, rendern_flex_mit};
#[doc(hidden)]
pub use flex::rubberband_vorhalt;
pub use osynth_modell::{FlexAbbildung, FlexMarker};
pub use transienten::{EMPFINDLICHKEIT, Transiente, transienten};
#[doc(hidden)]
pub use transienten::einsatz_bei;
#[doc(hidden)]
pub use latenz::{klick_versatz, klick_versatz_mit};
pub use latenz::korrektur;

/// Stereo-Audio, nicht verschachtelt: `[links, rechts]`, gleich lang.
pub type Stereo = [Vec<f32>; 2];

/// Die Bibliothek, die tatsächlich rechnet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Verfahren {
    /// Signalsmith Stretch 1.4, `presetDefault`
    Signalsmith,
    /// Rubber Band 4, R3-Engine („finer“), Echtzeitbetrieb wie im Blindtest
    RubberBand,
}

impl Verfahren {
    pub fn name(self) -> &'static str {
        match self {
            Verfahren::Signalsmith => "Signalsmith Stretch",
            Verfahren::RubberBand => "Rubber Band R3",
        }
    }
}

/// Welche Bibliothek für diesen Clip rechnet. Regel aus Stevens Blindtest (Entscheidung
/// vom 27.11.2026, docs/m1-plan.md Punkt 21):
/// * „Tonal“ → immer Rubber Band R3.
/// * „Rhythmisch“ → Signalsmith für Tempo und Tieferstimmen (Drums −5 HT: 89 zu 71),
///   Rubber Band R3 für Höherstimmen (Drums +5 HT: 72 zu 32).
pub fn verfahren(modus: StretchModus, halbtoene: f64) -> Verfahren {
    match modus {
        StretchModus::Tonal => Verfahren::RubberBand,
        StretchModus::Rhythmisch if halbtoene > 0.0 && halbtoene.is_finite() => Verfahren::RubberBand,
        StretchModus::Rhythmisch => Verfahren::Signalsmith,
    }
}

/// Version der gelinkten Rubber-Band-Bibliothek (laut pkg-config beim Bauen).
pub const RUBBERBAND_VERSION: &str = env!("OSYNTH_RUBBERBAND_VERSION");

/// Dehnt `eingang` um `zeitfaktor` (Ausgabelänge / Eingabelänge, 1,25 = 25 % langsamer)
/// und verschiebt die Tonhöhe um `halbtoene`. Ergebnislänge = round(Eingabelänge × zeitfaktor),
/// ohne Vorlauf (die Latenz des Verfahrens ist schon ausgeglichen).
/// `abbrechen` wird zwischendurch abgefragt; liefert es `true`, endet das Rendern mit `None`.
///
/// Ungültige Werte (Faktor ≤ 0, NaN) werden wie 1 bzw. 0 behandelt. NaN/Inf im Eingang
/// werden als Stille gelesen, das Ergebnis enthält nie NaN oder Inf.
pub fn rendern(
    eingang: &Stereo,
    abtastrate: u32,
    modus: StretchModus,
    zeitfaktor: f64,
    halbtoene: f64,
    abbrechen: &dyn Fn() -> bool,
) -> Option<Stereo> {
    let faktor = if zeitfaktor.is_finite() && zeitfaktor > 0.0 { zeitfaktor } else { 1.0 };
    let halbtoene = if halbtoene.is_finite() { halbtoene } else { 0.0 };
    if faktor == 1.0 && halbtoene == 0.0 {
        let n = eingang[0].len().max(eingang[1].len());
        let sauber = |k: &Vec<f32>| -> Vec<f32> {
            let mut v: Vec<f32> = k.iter().map(|&s| if s.is_finite() { s } else { 0.0 }).collect();
            v.resize(n, 0.0);
            v
        };
        return Some([sauber(&eingang[0]), sauber(&eingang[1])]);
    }
    rendern_mit(verfahren(modus, halbtoene), eingang, abtastrate, faktor, halbtoene, abbrechen)
}

/// Wie [`rendern`], aber mit fest gewähltem Verfahren (für Messungen und Vergleiche).
pub fn rendern_mit(
    verfahren: Verfahren,
    eingang: &Stereo,
    abtastrate: u32,
    faktor: f64,
    halbtoene: f64,
    abbrechen: &dyn Fn() -> bool,
) -> Option<Stereo> {
    if abbrechen() {
        return None;
    }
    let n_in = eingang[0].len().max(eingang[1].len());
    let n_out = (n_in as f64 * faktor).round() as usize;
    if n_in == 0 || n_out == 0 {
        return Some([vec![0.0; n_out], vec![0.0; n_out]]);
    }
    let abtastrate = abtastrate.max(1);

    // Eingang säubern (NaN/Inf würden den Zustand der FFTs dauerhaft vergiften) und auf
    // gleiche Länge bringen. Gleiche Kanäle (Mono-Sample) nur einmal rechnen.
    let sauber = |k: &Vec<f32>| -> Vec<f32> {
        let mut v: Vec<f32> = k.iter().map(|&s| if s.is_finite() { s } else { 0.0 }).collect();
        v.resize(n_in, 0.0);
        v
    };
    let links = sauber(&eingang[0]);
    let mono = eingang[0] == eingang[1];
    let kanaele: Vec<Vec<f32>> = if mono { vec![links] } else { vec![links, sauber(&eingang[1])] };

    // Restkorrektur: positiv = zusätzlich verwerfen, negativ = Stille voranstellen (abbrechbar, W11).
    let korrektur = latenz::korrektur_abbrechbar(verfahren, abtastrate, faktor, halbtoene, abbrechen)?;
    let vorne_verwerfen = korrektur.max(0) as usize;
    let vorne_stille = (-korrektur).max(0) as usize;
    let n_render = n_out + vorne_verwerfen;

    let mut aus = match verfahren {
        Verfahren::Signalsmith => {
            signalsmith::rendern(&kanaele, abtastrate, faktor, halbtoene, n_render, abbrechen)?
        }
        Verfahren::RubberBand => {
            rubberband::rendern(&kanaele, abtastrate, faktor, halbtoene, n_render, abbrechen)?
        }
    };
    for k in aus.iter_mut() {
        k.drain(..vorne_verwerfen.min(k.len()));
        if vorne_stille > 0 {
            k.splice(0..0, std::iter::repeat_n(0.0, vorne_stille));
        }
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
