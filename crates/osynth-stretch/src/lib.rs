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
/// Höchste erlaubte Frame-Anzahl (Eingang wie Ausgang) beim Rendern (~512 MB für Stereo-f32,
/// deckungsgleich mit `samples::MAX_UMRECHNEN_SAMPLES`). Größere Anfragen liefern sauber `None`.
pub const MAX_STRETCH_FRAMES: usize = 64_000_000;
/// Sicherer Abtastratenbereich für die C++-Stretcher (Signalsmith `presetDefault` dividiert
/// sonst bei ≤ 33 Hz durch 0 und wirft bei extremen Raten `std::bad_alloc`).
pub const ABTASTRATE_MIN: u32 = 8_000;
pub const ABTASTRATE_MAX: u32 = 384_000;

pub(crate) const FAKTOR_MIN: f64 = 1.0 / 64.0;
pub(crate) const FAKTOR_MAX: f64 = 64.0;
pub(crate) const HALBTOENE_MIN: f64 = -48.0;
pub(crate) const HALBTOENE_MAX: f64 = 48.0;

pub fn faktor_bereinigen(zeitfaktor: f64) -> f64 {
    if zeitfaktor.is_finite() && zeitfaktor > 0.0 {
        zeitfaktor.clamp(FAKTOR_MIN, FAKTOR_MAX)
    } else {
        1.0
    }
}

pub fn halbtoene_bereinigen(halbtoene: f64) -> f64 {
    if halbtoene.is_finite() {
        halbtoene.clamp(HALBTOENE_MIN, HALBTOENE_MAX)
    } else {
        0.0
    }
}

pub(crate) fn abtastrate_bereinigen(abtastrate: u32) -> u32 {
    abtastrate.clamp(ABTASTRATE_MIN, ABTASTRATE_MAX)
}

pub fn rendern(
    eingang: &Stereo,
    abtastrate: u32,
    modus: StretchModus,
    zeitfaktor: f64,
    halbtoene: f64,
    abbrechen: &dyn Fn() -> bool,
) -> Option<Stereo> {
    let faktor = faktor_bereinigen(zeitfaktor);
    let halbtoene = halbtoene_bereinigen(halbtoene);
    if faktor == 1.0 && halbtoene == 0.0 {
        let n = eingang[0].len().max(eingang[1].len());
        if n > MAX_STRETCH_FRAMES {
            return None;
        }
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
    let faktor = faktor_bereinigen(faktor);
    let halbtoene = halbtoene_bereinigen(halbtoene);
    let n_in = eingang[0].len().max(eingang[1].len());
    if n_in > MAX_STRETCH_FRAMES {
        return None;
    }
    let n_out_f = (n_in as f64 * faktor).round();
    if !n_out_f.is_finite() || n_out_f < 0.0 || n_out_f > MAX_STRETCH_FRAMES as f64 {
        return None;
    }
    let n_out = n_out_f as usize;
    if n_in == 0 || n_out == 0 {
        return Some([vec![0.0; n_out], vec![0.0; n_out]]);
    }
    let abtastrate = abtastrate_bereinigen(abtastrate);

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
    let vorne_stille = ((-korrektur).max(0) as usize).min(n_out);
    let n_render = n_out.checked_add(vorne_verwerfen)?;
    if n_render > MAX_STRETCH_FRAMES {
        return None;
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extremwerte_und_kaputte_flex_abbildung_panicken_nicht() {
        let sig: Vec<f32> = (0..2048).map(|i| (i as f32 * 0.05).sin() * 0.4).collect();
        let mut gift = sig.clone();
        gift[10] = f32::NAN;
        gift[20] = f32::INFINITY;
        gift[30] = f32::NEG_INFINITY;

        // Extrem-Faktoren & Halbtöne inkl. NaN/Inf/0/negativ
        for &modus in &[StretchModus::Rhythmisch, StretchModus::Tonal] {
            for &(faktor, ht) in &[
                (f64::NAN, 0.0),
                (f64::INFINITY, f64::NAN),
                (0.0, -1000.0),
                (-5.0, 1000.0),
                (1.0e-9, 0.0),
                (0.25, -24.0),
                (4.0, 24.0),
            ] {
                let aus = rendern(&[gift.clone(), gift.clone()], 48_000, modus, ht, faktor, &|| false).expect("nicht abgebrochen");
                assert!(aus[0].iter().chain(&aus[1]).all(|v| v.is_finite()), "nicht-endlich bei ({modus:?}, {faktor}, {ht})");
            }
            // Leerer Eingang
            let leer = rendern(&[Vec::new(), Vec::new()], 48_000, modus, 2.0, 1.5, &|| false).expect("nicht abgebrochen");
            assert!(leer[0].is_empty() && leer[1].is_empty());
        }

        // Entartete / nicht-monotone FlexAbbildung
        let flex = FlexAbbildung {
            punkte: vec![
                FlexMarker { quelle_s: 0.01, ziel_s: 0.01 },
                FlexMarker { quelle_s: 0.01, ziel_s: 0.01 },
                FlexMarker { quelle_s: 0.005, ziel_s: 0.002 },
                FlexMarker { quelle_s: f64::NAN, ziel_s: 0.02 },
                FlexMarker { quelle_s: 0.02, ziel_s: 0.025 },
            ],
        };
        let abb = FrameAbbildung::neu(&flex, 48_000, 1.0, sig.len());
        assert!(abb.punkte.windows(2).all(|w| w[1].0 > w[0].0 && w[1].1 > w[0].1));
        assert!(abb.eingang(0.0).is_finite());
        assert!(abb.eingang(10_000.0).is_finite());

        let aus = rendern_abbildung(&[gift.clone(), gift], 48_000, StretchModus::Rhythmisch, 0.0, &abb, &|| false).expect("nicht abgebrochen");
        assert!(aus[0].iter().chain(&aus[1]).all(|v| v.is_finite()));
    }

    #[test]
    fn signalsmith_cpp_shim_weist_ungueltige_parameter_ab() {
        unsafe {
            assert!(ffi::osynth_ss_new(0, 48_000.0, 1).is_null());
            assert!(ffi::osynth_ss_new(-1, 48_000.0, 1).is_null());
            assert!(ffi::osynth_ss_new(65, 48_000.0, 1).is_null());
            for sr in [0.0f32, -48_000.0, 1.0, 8.0, 33.0, 999.0, 768_001.0, f32::NAN, f32::INFINITY, f32::MAX] {
                assert!(ffi::osynth_ss_new(2, sr, 1).is_null(), "sr={sr} hätte abgelehnt werden müssen");
            }
            // Null-Handle und ungültige Argumente dürfen nie abstürzen
            ffi::osynth_ss_delete(std::ptr::null_mut());
            ffi::osynth_ss_set_transpose_semitones(std::ptr::null_mut(), f32::NAN);
            assert_eq!(ffi::osynth_ss_input_latency(std::ptr::null_mut()), 0);
            assert_eq!(ffi::osynth_ss_output_latency(std::ptr::null_mut()), 0);
            assert_eq!(ffi::osynth_ss_output_seek_length(std::ptr::null_mut(), 1.0), 0);
            ffi::osynth_ss_output_seek(std::ptr::null_mut(), std::ptr::null(), -1);
            ffi::osynth_ss_process(std::ptr::null_mut(), std::ptr::null(), -1, std::ptr::null(), -1);
            ffi::osynth_ss_flush(std::ptr::null_mut(), std::ptr::null(), -1, f32::NAN);

            // Gültiger Handle mit ungültigen Folgerufen
            let h = ffi::osynth_ss_new(1, 48_000.0, 1);
            assert!(!h.is_null());
            ffi::osynth_ss_set_transpose_semitones(h, f32::NAN);
            ffi::osynth_ss_set_transpose_semitones(h, 10_000.0);
            assert_eq!(ffi::osynth_ss_output_seek_length(h, f32::NAN), 0);
            assert_eq!(ffi::osynth_ss_output_seek_length(h, -1.0), 0);
            ffi::osynth_ss_output_seek(h, std::ptr::null(), 10);
            ffi::osynth_ss_process(h, std::ptr::null(), 10, std::ptr::null(), 10);
            ffi::osynth_ss_flush(h, std::ptr::null(), 10, 1.0);
            ffi::osynth_ss_delete(h);
        }
    }

    #[test]
    fn extreme_abtastraten_ohne_absturz_oder_haenger() {
        let sig: Vec<f32> = (0..1024).map(|i| (i as f32 * 0.05).sin() * 0.4).collect();
        let ein = [sig.clone(), sig];
        for &sr in &[0u32, 1, 8, 33, 1_000_000, u32::MAX] {
            for &modus in &[StretchModus::Rhythmisch, StretchModus::Tonal] {
                if let Some(aus) = rendern(&ein, sr, modus, 1.25, 0.0, &|| false) {
                    assert_eq!(aus[0].len(), 1280, "sr={sr} modus={modus:?}");
                    assert!(
                        aus[0].iter().chain(&aus[1]).all(|v| v.is_finite()),
                        "nicht-endliche Ausgabe bei sr={sr} modus={modus:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn feindliche_flex_marker_und_rahmenlimits_liefern_none_ohne_oom() {
        let sig = vec![0.1f32; 48_000];
        let ein = [sig.clone(), sig];
        let flex = FlexAbbildung::aus_markern(&[FlexMarker { quelle_s: 0.5, ziel_s: 1e10 }]);
        for &modus in &[StretchModus::Rhythmisch, StretchModus::Tonal] {
            assert!(
                rendern_flex(&ein, 48_000, modus, 1.0, 0.0, &flex, &|| false).is_none(),
                "feindlicher FlexMarker muss sauber None liefern ({modus:?})"
            );
        }
        // rendern_mit über MAX_STRETCH_FRAMES (1_000_001 * 64 = 64_000_064 > 64_000_000)
        let mittel = vec![0.0f32; 1_000_001];
        let ein_mittel = [mittel.clone(), mittel];
        for &v in &[Verfahren::Signalsmith, Verfahren::RubberBand] {
            assert!(
                rendern_mit(v, &ein_mittel, 48_000, 64.0, 0.0, &|| false).is_none(),
                "rendern_mit über MAX_STRETCH_FRAMES muss None liefern ({v:?})"
            );
        }
        // Signalsmith n_ein-Explosion bei kleiner Ausgangslänge, aber winziger Endsteigung
        let klein = vec![0.1f32; 2048];
        let abb_ein_explosion = FrameAbbildung {
            punkte: vec![(0.0, 0.0), (1000.0, 1000.0), (1e9, 1000.001)],
        };
        assert!(
            rendern_abbildung_mit(Verfahren::Signalsmith, &[klein.clone(), klein], 48_000, 1.0, 0.0, &abb_ein_explosion, &|| false).is_none(),
            "Signalsmith n_ein > MAX_STRETCH_FRAMES muss None liefern"
        );
    }

    #[test]
    fn rendern_abbildung_bereinigt_halbtoene_zeitfaktor_und_nan_punkte() {
        let sig: Vec<f32> = (0..2048).map(|i| (i as f32 * 0.05).sin() * 0.4).collect();
        let ein = [sig.clone(), sig];
        let abbs = [
            FrameAbbildung { punkte: vec![(0.0, 0.0), (2048.0, 2048.0)] },
            FrameAbbildung { punkte: vec![(0.0, 0.0), (f64::NAN, 1000.0), (2048.0, 2048.0)] },
            FrameAbbildung { punkte: vec![(0.0, 0.0), (1024.0, f64::INFINITY), (2048.0, 2048.0)] },
            FrameAbbildung { punkte: vec![(f64::NAN, f64::NAN)] },
        ];
        for abb in &abbs {
            for &ht in &[f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -20_000.0, 10_000.0] {
                for &modus in &[StretchModus::Rhythmisch, StretchModus::Tonal] {
                    if let Some(aus) = rendern_abbildung(&ein, 48_000, modus, ht, abb, &|| false) {
                        assert!(aus[0].iter().chain(&aus[1]).all(|v| v.is_finite()));
                    }
                }
                for &v in &[Verfahren::Signalsmith, Verfahren::RubberBand] {
                    for &zf in &[f64::NAN, f64::INFINITY, -5.0, 0.0, 1e9] {
                        if let Some(aus) = rendern_abbildung_mit(v, &ein, 48_000, zf, ht, abb, &|| false) {
                            assert!(aus[0].iter().chain(&aus[1]).all(|v| v.is_finite()));
                        }
                    }
                }
            }
        }
        // Alle vier gekappten Extrem-Ecken (Faktor 1/64..64 × Halbtöne -48..+48)
        let kurz: Vec<f32> = (0..512).map(|i| (i as f32 * 0.1).sin() * 0.4).collect();
        let ein_kurz = [kurz.clone(), kurz];
        for &v in &[Verfahren::Signalsmith, Verfahren::RubberBand] {
            for &(f, ht) in &[(FAKTOR_MIN, HALBTOENE_MIN), (FAKTOR_MIN, HALBTOENE_MAX), (FAKTOR_MAX, HALBTOENE_MIN), (FAKTOR_MAX, HALBTOENE_MAX)] {
                let aus = rendern_mit(v, &ein_kurz, 48_000, f, ht, &|| false).expect("Ecke darf nicht abbrechen");
                assert!(aus[0].iter().chain(&aus[1]).all(|x| x.is_finite()), "nicht-endlich bei ({v:?}, {f}, {ht})");
            }
        }
    }
}
