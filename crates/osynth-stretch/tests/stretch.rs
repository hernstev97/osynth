//! Länge, Zeitrichtigkeit (Klick-Test), Tonhöhe, Abbrechen, keine NaN.
//! Alles offline, nichts wird abgespielt.

use std::cell::Cell;
use std::f64::consts::TAU;

use osynth_stretch::{
    StretchModus, Stereo, Verfahren, klick_versatz_mit, korrektur, rendern, rendern_mit, verfahren,
};

const SR: u32 = 48_000;
const BEIDE: [Verfahren; 2] = [Verfahren::Signalsmith, Verfahren::RubberBand];

fn sinus(freq: f64, sekunden: f64) -> Stereo {
    let n = (sekunden * SR as f64) as usize;
    let v: Vec<f32> = (0..n).map(|i| (0.5 * (TAU * freq * i as f64 / SR as f64).sin()) as f32).collect();
    [v.clone(), v]
}

fn rauschen(n: usize, mut z: u32) -> Vec<f32> {
    (0..n)
        .map(|_| {
            z = z.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            ((z >> 16) as f32 / 32_768.0 - 1.0) * 0.5
        })
        .collect()
}

/// Grundfrequenz über Nulldurchgänge (aufsteigend, linear interpoliert) in der Mitte.
fn frequenz(x: &[f32]) -> f64 {
    let von = x.len() / 4;
    let bis = 3 * x.len() / 4;
    let mut durchgaenge = Vec::new();
    for i in von..bis {
        if x[i] <= 0.0 && x[i + 1] > 0.0 {
            let f = x[i] as f64 / (x[i] as f64 - x[i + 1] as f64);
            durchgaenge.push(i as f64 + f);
        }
    }
    let n = durchgaenge.len() - 1;
    n as f64 * SR as f64 / (durchgaenge[n] - durchgaenge[0])
}

#[test]
fn regel_fuer_das_verfahren() {
    assert_eq!(verfahren(StretchModus::Rhythmisch, 0.0), Verfahren::Signalsmith);
    assert_eq!(verfahren(StretchModus::Tonal, 0.0), Verfahren::RubberBand);
    // Rhythmisch: höher über Rubber Band, tiefer über Signalsmith (Blindtest)
    assert_eq!(verfahren(StretchModus::Rhythmisch, 3.0), Verfahren::RubberBand);
    assert_eq!(verfahren(StretchModus::Rhythmisch, -0.5), Verfahren::Signalsmith);
    assert_eq!(verfahren(StretchModus::Tonal, -5.0), Verfahren::RubberBand);
}

#[test]
fn faktor_eins_ist_bitgleich() {
    let mut ein = sinus(330.0, 0.5);
    ein[1] = rauschen(ein[0].len(), 3);
    for modus in [StretchModus::Rhythmisch, StretchModus::Tonal] {
        assert_eq!(rendern(&ein, SR, modus, 1.0, 0.0, &|| false).unwrap(), ein);
    }
}

#[test]
fn laenge_ist_gerundet_eingang_mal_faktor() {
    for v in BEIDE {
        for &n in &[0usize, 1, 100, 4_801, 48_000, 100_003] {
            for &f in &[0.5, 0.8, 1.0, 1.25, 1.333_333, 2.0] {
                let ein: Stereo = [rauschen(n, 1), rauschen(n, 2)];
                let aus = rendern_mit(v, &ein, SR, f, 0.0, &|| false).unwrap();
                let soll = (n as f64 * f).round() as usize;
                assert_eq!(aus[0].len(), soll, "{v:?} n={n} f={f}");
                assert_eq!(aus[1].len(), soll, "{v:?} n={n} f={f}");
            }
        }
    }
    // über `rendern` mit Tonhöhe ebenso
    let ein = sinus(220.0, 0.3);
    let aus = rendern(&ein, SR, StretchModus::Rhythmisch, 1.5, 4.0, &|| false).unwrap();
    assert_eq!(aus[0].len(), (ein[0].len() as f64 * 1.5).round() as usize);
}

/// Klicks an derselben Stelle (±1 ms = 48 Frames), geprüft mit einem eigenen Klickzug
/// (40 Klicks, andere Abstände als die Kalibrierung).
#[test]
fn latenz_ist_ausgeglichen() {
    let faelle: &[(f64, f64)] = &[
        (0.5, 0.0),
        (0.8, 0.0),
        (1.0, 0.0),
        (1.25, 0.0),
        (2.0, 0.0),
        (1.0, 5.0),
        (1.0, -5.0),
        (1.0, 12.0),
        (1.0, -12.0),
        (0.8, 3.0),
        (1.5, -7.0),
    ];
    let mut fehler = Vec::new();
    for v in BEIDE {
        for &(f, ht) in faelle {
            let rest = klick_versatz_mit(v, SR, f, ht, true, 40, 0.15);
            println!("{v:?} Faktor {f} Halbtöne {ht}: Rest {rest:+.1} Frames ({:+.2} ms)", rest / 48.0);
            if rest.abs() > 48.0 {
                fehler.push(format!("{v:?} f={f} ht={ht}: {rest:+.1}"));
            }
        }
    }
    assert!(fehler.is_empty(), "Klick nicht innerhalb ±1 ms: {fehler:?}");
}

#[test]
fn korrektur_wird_gemerkt() {
    let t = std::time::Instant::now();
    let a = korrektur(Verfahren::RubberBand, SR, 1.17, 0.0);
    let erste = t.elapsed();
    let t = std::time::Instant::now();
    let b = korrektur(Verfahren::RubberBand, SR, 1.17, 0.0);
    assert_eq!(a, b);
    assert!(t.elapsed() < erste / 10, "zweiter Aufruf misst nicht neu");
    assert_eq!(korrektur(Verfahren::Signalsmith, SR, 1.17, 0.0), 0);
}

#[test]
fn oktave_hoeher_verdoppelt_die_grundfrequenz() {
    let ein = sinus(220.0, 1.0);
    for (modus, ht, soll) in [
        (StretchModus::Tonal, 12.0, 440.0),
        (StretchModus::Rhythmisch, 12.0, 440.0),
        (StretchModus::Tonal, -12.0, 110.0),
        (StretchModus::Rhythmisch, -12.0, 110.0),
        (StretchModus::Tonal, 7.0, 220.0 * 2f64.powf(7.0 / 12.0)),
    ] {
        let aus = rendern(&ein, SR, modus, 1.0, ht, &|| false).unwrap();
        let f = frequenz(&aus[0]);
        assert!((f / soll - 1.0).abs() < 0.005, "{modus:?} {ht} HT: {f:.2} Hz statt {soll:.2}");
        assert_eq!(aus[0].len(), ein[0].len());
    }
    // Signalsmith kann es auch (nur ohne Regel aufgerufen)
    let aus = rendern_mit(Verfahren::Signalsmith, &ein, SR, 1.0, 12.0, &|| false).unwrap();
    assert!((frequenz(&aus[0]) / 440.0 - 1.0).abs() < 0.005);
}

#[test]
fn tempo_aendert_die_tonhoehe_nicht() {
    let ein = sinus(330.0, 1.0);
    for modus in [StretchModus::Rhythmisch, StretchModus::Tonal] {
        for f in [0.8, 1.25] {
            let aus = rendern(&ein, SR, modus, f, 0.0, &|| false).unwrap();
            let fr = frequenz(&aus[0]);
            assert!((fr / 330.0 - 1.0).abs() < 0.005, "{modus:?} Faktor {f}: {fr:.2} Hz");
            // Pegel bleibt in der Mitte ungefähr gleich (kein Einbruch)
            let mitte = &aus[0][aus[0].len() / 4..3 * aus[0].len() / 4];
            let rms = (mitte.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / mitte.len() as f64).sqrt();
            assert!((rms / (0.5 / 2f64.sqrt()) - 1.0).abs() < 0.2, "{modus:?} Faktor {f}: RMS {rms:.3}");
        }
    }
}

#[test]
fn kanaele_bleiben_getrennt() {
    let n = SR as usize;
    let links = sinus(440.0, 1.0)[0].clone();
    let ein: Stereo = [links, vec![0.0; n]];
    for v in BEIDE {
        let aus = rendern_mit(v, &ein, SR, 1.2, 0.0, &|| false).unwrap();
        let spitze_r = aus[1].iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let spitze_l = aus[0].iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(spitze_l > 0.3, "{v:?}");
        assert!(spitze_r < 1e-3, "{v:?}: rechts {spitze_r}");
    }
}

#[test]
fn abbrechen() {
    let ein: Stereo = [rauschen(5 * SR as usize, 4), rauschen(5 * SR as usize, 5)];
    for v in BEIDE {
        // sofort
        assert!(rendern_mit(v, &ein, SR, 1.3, 0.0, &|| true).is_none(), "{v:?}");
        // mittendrin: nach der dritten Abfrage
        let zaehler = Cell::new(0);
        let r = rendern_mit(v, &ein, SR, 1.3, 2.0, &|| {
            zaehler.set(zaehler.get() + 1);
            zaehler.get() > 3
        });
        assert!(r.is_none(), "{v:?}");
        assert_eq!(zaehler.get(), 4, "{v:?}: bricht bei der ersten Antwort „ja“ ab");
    }
}

#[test]
fn keine_nan_und_kein_inf() {
    let n = SR as usize;
    let mut l = rauschen(n, 6);
    let mut r = rauschen(n, 7);
    l[1000] = f32::NAN;
    l[2000] = f32::INFINITY;
    r[3000] = f32::NEG_INFINITY;
    r[4000] = f32::NAN;
    l[5000] = 1e30; // absurd laut, aber endlich
    let ein: Stereo = [l, r];
    for v in BEIDE {
        for &(f, ht) in &[(0.7, 0.0), (1.4, 0.0), (1.0, 5.0), (2.0, -12.0)] {
            let aus = rendern_mit(v, &ein, SR, f, ht, &|| false).unwrap();
            assert!(aus.iter().flatten().all(|s| s.is_finite()), "{v:?} f={f} ht={ht}");
        }
    }
    // ungültige Parameter: wie Faktor 1 / 0 Halbtöne
    let ein = sinus(100.0, 0.1);
    assert_eq!(rendern(&ein, SR, StretchModus::Tonal, f64::NAN, f64::NAN, &|| false).unwrap(), ein);
    assert_eq!(rendern(&ein, SR, StretchModus::Tonal, -2.0, 0.0, &|| false).unwrap(), ein);
}

#[test]
fn gleiches_material_gleiches_ergebnis() {
    let ein: Stereo = [rauschen(SR as usize, 8), rauschen(SR as usize, 9)];
    for v in BEIDE {
        let a = rendern_mit(v, &ein, SR, 1.1, 0.0, &|| false).unwrap();
        let b = rendern_mit(v, &ein, SR, 1.1, 0.0, &|| false).unwrap();
        assert_eq!(a, b, "{v:?}");
    }
}

#[test]
fn bypass_bereinigt_nan_und_gleicht_kanaele_an() {
    let mut l = vec![0.25f32; 128];
    let mut r = vec![0.5f32; 96];
    l[5] = f32::NAN;
    r[7] = f32::INFINITY;
    let ein: Stereo = [l, r];
    let aus = rendern(&ein, SR, StretchModus::Rhythmisch, 1.0, 0.0, &|| false).unwrap();
    assert_eq!(aus[0].len(), aus[1].len());
    assert_eq!(aus[0].len(), 128);
    assert!(aus.iter().flatten().all(|x| x.is_finite()), "Bypass hat NaN/Inf durchgelassen");
    assert_eq!(aus[0][5], 0.0);
    assert_eq!(aus[1][7], 0.0);
}

#[test]
fn abbrechen_bricht_auch_die_erste_latenzmessung_bei_extremem_faktor_ab() {
    let ein = sinus(440.0, 0.25);
    let t0 = std::time::Instant::now();
    // Neuer, ungemessener extremer Faktor: sofortiges Abbrechen muss auch die Latenzmessung stoppen
    let res = rendern(&ein, SR, StretchModus::Tonal, 5.23, 0.0, &|| true);
    assert!(res.is_none(), "Abbruch muss None liefern");
    assert!(t0.elapsed() < std::time::Duration::from_secs(2), "Abbruch dauerte zu lang: {:?}", t0.elapsed());
}

// ---------------------------------------------------------------------------
// Messungen zum Nachvollziehen (nicht im normalen Testlauf):
// cargo test -p osynth-stretch --release -- --ignored --nocapture
// ---------------------------------------------------------------------------

/// Rest nach dem Ausgleich laut API (ohne Korrektur) und nach Korrektur, für ein Raster.
#[test]
#[ignore = "Messung"]
fn latenz_messen() {
    for v in BEIDE {
        for &(f, ht) in &[
            (0.5, 0.0), (0.67, 0.0), (0.8, 0.0), (1.0, 0.0), (1.25, 0.0), (1.5, 0.0), (2.0, 0.0), (3.0, 0.0),
            (1.0, -12.0), (1.0, -5.0), (1.0, 5.0), (1.0, 12.0), (2.0, 12.0), (0.5, -12.0), (1.5, 7.0),
        ] {
            let roh = klick_versatz_mit(v, SR, f, ht, false, 80, 0.12);
            let rest = klick_versatz_mit(v, SR, f, ht, true, 40, 0.15);
            println!(
                "{v:>12?} Faktor {f:<4} HT {ht:<5}: ohne Korrektur {roh:+7.1} ({:+6.2} ms), mit {rest:+6.1} ({:+5.2} ms)",
                roh / 48.0,
                rest / 48.0
            );
        }
    }
}

/// Rechenzeit pro Sekunde Stereo-Audio.
#[test]
#[ignore = "Messung"]
fn rechenzeit() {
    let ein: Stereo = [rauschen(10 * SR as usize, 1), rauschen(10 * SR as usize, 2)];
    for v in BEIDE {
        for &(f, ht) in &[(1.25, 0.0), (0.8, 0.0), (1.0, 5.0)] {
            korrektur(v, SR, f, ht);
            let t = std::time::Instant::now();
            rendern_mit(v, &ein, SR, f, ht, &|| false).unwrap();
            println!("{v:>12?} Faktor {f} HT {ht}: {:.1} ms pro Sekunde", t.elapsed().as_secs_f64() * 100.0);
        }
    }
}
