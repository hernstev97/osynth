//! Modus-Vorschlag an echtem Material (`material/`) und synthetischen Signalen.

use osynth_stretch::{Stereo, StretchModus, merkmale, modus_vorschlag};

fn wav(name: &str) -> (Stereo, u32) {
    let pfad = format!("{}/../../material/{name}", env!("CARGO_MANIFEST_DIR"));
    let mut r = hound::WavReader::open(pfad).unwrap();
    let spec = r.spec();
    let werte: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().map(Result::unwrap).collect(),
        hound::SampleFormat::Int => {
            let skala = (1i64 << (spec.bits_per_sample - 1)) as f32;
            r.samples::<i32>().map(|s| s.unwrap() as f32 / skala).collect()
        }
    };
    let c = spec.channels as usize;
    let l: Vec<f32> = werte.iter().step_by(c).copied().collect();
    let rr: Vec<f32> = if c > 1 { werte.iter().skip(1).step_by(c).copied().collect() } else { l.clone() };
    ([l, rr], spec.sample_rate)
}

const SR: u32 = 48_000;

fn mono(f: impl Fn(f64) -> f64, sekunden: f64) -> Stereo {
    let n = (sekunden * SR as f64) as usize;
    let v: Vec<f32> = (0..n).map(|i| f(i as f64 / SR as f64) as f32).collect();
    [v.clone(), v]
}

fn rauschen(mut z: u32) -> impl FnMut() -> f64 {
    move || {
        z = z.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (z >> 16) as f64 / 32_768.0 - 1.0
    }
}

fn faelle() -> Vec<(&'static str, Stereo, u32, StretchModus)> {
    use std::f64::consts::TAU;
    let (d, sr_d) = wav("drums_120bpm.wav");
    let (k, sr_k) = wav("keys_120bpm.wav");
    let sinus = mono(|t| 0.5 * (TAU * 220.0 * t).sin(), 4.0);
    let akkord = mono(|t| [220.0, 277.18, 329.63, 440.0].iter().map(|f| 0.15 * (TAU * f * t).sin()).sum(), 4.0);
    // Pad mit langsamem Ein- und Ausblenden je Akkord (2 s)
    let pad = mono(
        |t| {
            let a = (std::f64::consts::PI * (t % 2.0) / 2.0).sin();
            let g = if t % 4.0 < 2.0 { [220.0, 261.63, 329.63] } else { [196.0, 246.94, 293.66] };
            g.iter().map(|f| 0.2 * a * (TAU * f * t).sin()).sum()
        },
        8.0,
    );
    // Kick-Loop ohne Becken: abklingender 50-Hz-Ton mit Pitch-Hüllkurve, Viertel bei 120 BPM
    let kick = mono(|t| {
        let tt = t % 0.5;
        0.8 * (TAU * (50.0 + 120.0 * (-tt * 30.0).exp()) * tt).sin() * (-tt * 8.0).exp()
    }, 4.0);
    // Hi-Hats: Rauschstöße in Achteln
    let mut r = rauschen(7);
    let hats_v: Vec<f32> = (0..4 * SR as usize)
        .map(|i| {
            let tt = (i as f64 / SR as f64) % 0.25;
            (0.5 * r() * (-tt * 60.0).exp()) as f32
        })
        .collect();
    let hats = [hats_v.clone(), hats_v];
    // Melodie: kurze Töne mit Anschlag, aber tonal (Marimba-artig, 4 pro Sekunde)
    let melodie = mono(
        |t| {
            let noten = [261.63, 329.63, 392.0, 523.25, 392.0, 329.63];
            let i = (t * 4.0) as usize % noten.len();
            let tt = t % 0.25;
            0.5 * (TAU * noten[i] * t).sin() * (-tt * 6.0).exp()
        },
        6.0,
    );
    vec![
        ("Drum-Loop (material)", d, sr_d, StretchModus::Rhythmisch),
        ("Keys-Loop (material)", k, sr_k, StretchModus::Tonal),
        ("Sinus", sinus, SR, StretchModus::Tonal),
        ("Akkord", akkord, SR, StretchModus::Tonal),
        ("Pad", pad, SR, StretchModus::Tonal),
        ("Kick-Loop", kick, SR, StretchModus::Rhythmisch),
        ("Hi-Hats", hats, SR, StretchModus::Rhythmisch),
        ("Melodie mit Anschlag", melodie, SR, StretchModus::Tonal),
    ]
}

#[test]
fn modus_vorschlag_trifft() {
    let mut falsch = Vec::new();
    for (name, s, sr, erwartet) in faelle() {
        let m = merkmale(&s, sr);
        println!(
            "{name:<24} Flachheit {:.3}  Einsätze/s {:.2}  Pegeltiefe {:.1} dB",
            m.flachheit, m.einsaetze_pro_s, m.pegeltiefe_db
        );
        if modus_vorschlag(&s, sr) != erwartet {
            falsch.push(name);
        }
    }
    assert!(falsch.is_empty(), "falscher Vorschlag für {falsch:?}");
}

#[test]
fn stille_und_kurz() {
    assert_eq!(modus_vorschlag(&[vec![0.0; 48_000], vec![0.0; 48_000]], SR), StretchModus::Tonal);
    assert_eq!(modus_vorschlag(&[vec![0.1; 100], vec![0.1; 100]], SR), StretchModus::Tonal);
    assert_eq!(modus_vorschlag(&[vec![], vec![]], SR), StretchModus::Tonal);
}
