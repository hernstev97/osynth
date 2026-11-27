//! # osynth-stretch – Time-Stretch und Pitch für Audioclips
//!
//! Zwei Modi aus Stevens Blindtest (Durchstich, Abschnitt 3):
//! * **Rhythmisch**: Signalsmith Stretch (MIT), für Drums und Perkussives.
//! * **Tonal**: Rubber Band R3 (GPL), für Melodisches und jede Tonhöhenänderung.
//!
//! Clips werden **nicht** im Audio-Thread gedehnt, sondern im Hintergrund vorab gerendert
//! (Rubber Band R3 braucht etwa 9 % eines Kerns pro Spur). Die Engine spielt bis zum Ende
//! des Renderns die ungedehnte Fassung bzw. Stille und tauscht dann atomar.
//!
//! **Gerüst:** Die Signatur ist der Vertrag. Die Umsetzung ist vorläufig ein einfaches
//! Umrechnen per linearer Interpolation (ändert Tempo *und* Tonhöhe) ohne die Bibliotheken.
pub use osynth_modell::StretchModus;

/// Stereo-Audio, nicht verschachtelt: `[links, rechts]`, gleich lang.
pub type Stereo = [Vec<f32>; 2];

/// Dehnt `eingang` um `zeitfaktor` (Ausgabelänge / Eingabelänge, 1,25 = 25 % langsamer)
/// und verschiebt die Tonhöhe um `halbtoene`. Ergebnislänge ≈ Eingabelänge × zeitfaktor,
/// ohne Vorlauf (die Latenz des Verfahrens ist schon ausgeglichen).
/// `abbrechen` wird zwischendurch abgefragt; liefert es `true`, endet das Rendern mit `None`.
pub fn rendern(
    eingang: &Stereo,
    abtastrate: u32,
    modus: StretchModus,
    zeitfaktor: f64,
    halbtoene: f64,
    abbrechen: &dyn Fn() -> bool,
) -> Option<Stereo> {
    let _ = (abtastrate, modus, halbtoene);
    let n_in = eingang[0].len();
    let n_out = ((n_in as f64) * zeitfaktor).round() as usize;
    let mut aus: Stereo = [vec![0.0; n_out], vec![0.0; n_out]];
    for (k, kanal) in aus.iter_mut().enumerate() {
        for (i, s) in kanal.iter_mut().enumerate() {
            if i % 65536 == 0 && abbrechen() {
                return None;
            }
            let x = i as f64 / zeitfaktor;
            let j = x.floor() as usize;
            let f = (x - j as f64) as f32;
            let a = eingang[k].get(j).copied().unwrap_or(0.0);
            let b = eingang[k].get(j + 1).copied().unwrap_or(0.0);
            *s = a + (b - a) * f;
        }
    }
    Some(aus)
}
