//! DSP- und Echtzeit-Tests für das Kanal-Werkzeug (OSY-30).
use assert_no_alloc::assert_no_alloc;
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::{EigenArt, EigenGeraet, WerkzeugEinstellung, werkzeug_param};
use std::f64::consts::PI;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const SR: f64 = 48_000.0;

fn rechnen(e: WerkzeugEinstellung, mut l: Vec<f32>, mut r: Vec<f32>) -> (Vec<f32>, Vec<f32>, f32) {
    let g = Geteilt::neu(&EigenGeraet::Werkzeug(e));
    let mut inst = Instanz::neu(g.clone(), SR, l.len().max(64));
    inst.prozess(&mut l, &mut r, None);
    let korr = g.anzeige.korrelation.lesen();
    (l, r, korr)
}

#[test]
fn durchlass_gain_stille_und_phase_ausloeschung() {
    let n = 1024;
    let l: Vec<f32> = (0..n).map(|i| (2.0 * PI * 440.0 * i as f64 / SR).sin() as f32 * 0.5).collect();
    let r: Vec<f32> = (0..n).map(|i| (2.0 * PI * 660.0 * i as f64 / SR).sin() as f32 * 0.4).collect();

    // Werkseinstellung: bitgenau unverändert
    let (ol, or, _) = rechnen(WerkzeugEinstellung::default(), l.clone(), r.clone());
    for i in 0..n {
        assert!((ol[i] - l[i]).abs() < 1e-6);
        assert!((or[i] - r[i]).abs() < 1e-6);
    }

    // +6,0206 dB ≈ ×2
    let (ol, or, _) = rechnen(WerkzeugEinstellung { gain_db: 6.020599913, ..Default::default() }, l.clone(), r.clone());
    for i in 0..n {
        assert!((ol[i] - 2.0 * l[i]).abs() < 1e-5);
        assert!((or[i] - 2.0 * r[i]).abs() < 1e-5);
    }

    // −96 dB = exakte Stille
    let (ol, or, _) = rechnen(WerkzeugEinstellung { gain_db: -96.0, ..Default::default() }, l.clone(), r.clone());
    assert!(ol.iter().chain(&or).all(|&x| x == 0.0));

    // Phase L + Phase R umkehren: Summe mit Original löscht sich exakt aus
    let (ol, or, _) = rechnen(WerkzeugEinstellung { phase_l: true, phase_r: true, ..Default::default() }, l.clone(), r.clone());
    for i in 0..n {
        assert!((ol[i] + l[i]).abs() < 1e-6);
        assert!((or[i] + r[i]).abs() < 1e-6);
    }

    // L/R tauschen
    let (ol, or, _) = rechnen(WerkzeugEinstellung { tausch: true, ..Default::default() }, l.clone(), r.clone());
    for i in 0..n {
        assert!((ol[i] - r[i]).abs() < 1e-6);
        assert!((or[i] - l[i]).abs() < 1e-6);
    }
}

#[test]
fn mono_breite_balance_und_korrelation() {
    let n = 24_000;
    let l: Vec<f32> = (0..n).map(|i| (2.0 * PI * 440.0 * i as f64 / SR).sin() as f32 * 0.5).collect();
    let r: Vec<f32> = (0..n).map(|i| (2.0 * PI * 440.0 * i as f64 / SR).cos() as f32 * 0.5).collect();

    // Mono-Schalter: L == R == (l + r) / 2, Korrelation = +1
    let (ol, or, korr) = rechnen(WerkzeugEinstellung { mono: true, ..Default::default() }, l.clone(), r.clone());
    for i in 0..n {
        let erw = 0.5 * (l[i] + r[i]);
        assert!((ol[i] - erw).abs() < 1e-5);
        assert!((or[i] - erw).abs() < 1e-5);
    }
    assert!(korr > 0.99, "Mono-Korrelation muss +1 sein, war {korr}");

    // Gegenphasig: Korrelation = −1
    let (_, _, korr_neg) = rechnen(WerkzeugEinstellung { phase_r: true, ..Default::default() }, l.clone(), l.clone());
    assert!(korr_neg < -0.99, "Gegenphasig muss −1 sein, war {korr_neg}");

    // Breite 200 %: L' = M + 2S, R' = M − 2S
    let (ol, or, _) = rechnen(WerkzeugEinstellung { breite: 2.0, ..Default::default() }, l.clone(), r.clone());
    for i in 0..n {
        let m = 0.5 * (l[i] + r[i]);
        let s = 0.5 * (l[i] - r[i]);
        assert!((ol[i] - (m + 2.0 * s)).abs() < 1e-5);
        assert!((or[i] - (m - 2.0 * s)).abs() < 1e-5);
    }

    // Balance ganz rechts (+1): links stumm, rechts voll
    let (ol, or, _) = rechnen(WerkzeugEinstellung { balance: 1.0, ..Default::default() }, l.clone(), r.clone());
    assert!(ol.iter().all(|&x| x.abs() < 1e-6));
    for i in 0..n {
        assert!((or[i] - r[i]).abs() < 1e-6);
    }
}

#[test]
fn dc_filter_und_bass_mono() {
    // DC-Filter entfernt Gleichanteil
    let n = 48_000;
    let l = vec![0.4f32; n];
    let r = vec![-0.3f32; n];
    let (ol, or, _) = rechnen(WerkzeugEinstellung { dc_filter: true, ..Default::default() }, l, r);
    assert!(ol[n - 1].abs() < 0.005, "DC links nicht abgebaut: {}", ol[n - 1]);
    assert!(or[n - 1].abs() < 0.005, "DC rechts nicht abgebaut: {}", or[n - 1]);

    // Bass-Mono: 40 Hz reines Seitensignal wird stark gedämpft, 2 kHz Seitensignal bleibt erhalten
    let seite = |hz: f64| -> (Vec<f32>, Vec<f32>) {
        let sig: Vec<f32> = (0..n).map(|i| (2.0 * PI * hz * i as f64 / SR).sin() as f32 * 0.5).collect();
        let neg: Vec<f32> = sig.iter().map(|&x| -x).collect();
        (sig, neg)
    };
    let rms_seite = |a: &[f32], b: &[f32]| -> f64 {
        let tail = a.len() / 2;
        let sum: f64 = a[tail..].iter().zip(&b[tail..]).map(|(&x, &y)| {
            let s = 0.5 * (x as f64 - y as f64);
            s * s
        }).sum();
        (sum / (a.len() - tail) as f64).sqrt()
    };
    let (bl, br) = seite(40.0);
    let (obl, obr, _) = rechnen(WerkzeugEinstellung { bass_mono: true, bass_mono_hz: 150.0, ..Default::default() }, bl, br);
    let (hl, hr) = seite(2000.0);
    let (ohl, ohr, _) = rechnen(WerkzeugEinstellung { bass_mono: true, bass_mono_hz: 150.0, ..Default::default() }, hl, hr);
    let rms_tief = rms_seite(&obl, &obr);
    let rms_hoch = rms_seite(&ohl, &ohr);
    assert!(rms_tief < 0.04, "40-Hz-Seite hätte gedämpft sein müssen: {rms_tief}");
    assert!(rms_hoch > 0.34, "2-kHz-Seite hätte bleiben müssen: {rms_hoch}");
}

#[test]
fn blockgroessen_invarianz_nan_selbstheilung_und_zero_alloc() {
    let n = 2048;
    let l0: Vec<f32> = (0..n).map(|i| (2.0 * PI * 310.0 * i as f64 / SR).sin() as f32 * 0.5).collect();
    let r0: Vec<f32> = (0..n).map(|i| (2.0 * PI * 520.0 * i as f64 / SR).sin() as f32 * 0.4).collect();
    let e = WerkzeugEinstellung { gain_db: -3.0, breite: 1.4, balance: -0.25, phase_r: true, dc_filter: true, bass_mono: true, bass_mono_hz: 130.0, ..Default::default() };

    // Referenz in einem Block
    let (ref_l, ref_r, _) = rechnen(e.clone(), l0.clone(), r0.clone());

    // Blockgröße 1 (inkl. Echtzeit-Nachweis assert_no_alloc)
    let g = Geteilt::neu(&EigenGeraet::Werkzeug(e));
    let mut inst = Instanz::neu(g.clone(), SR, 512);
    let mut l1 = l0.clone();
    let mut r1 = r0.clone();
    assert_no_alloc(|| {
        for i in 0..n {
            inst.prozess(&mut l1[i..i + 1], &mut r1[i..i + 1], None);
        }
    });
    for i in 0..n {
        assert!((l1[i] - ref_l[i]).abs() < 1e-6, "Blockgröße 1 wich ab bei {i}: {} vs {}", l1[i], ref_l[i]);
        assert!((r1[i] - ref_r[i]).abs() < 1e-6, "Blockgröße 1 wich ab bei {i}: {} vs {}", r1[i], ref_r[i]);
    }

    // Selbstheilung gegen einseitiges wie beidseitiges NaN/Inf + Parameterfahrten ohne Alloc
    let mut l_kaputt = l0[..512].to_vec();
    let mut r_kaputt = r0[..512].to_vec();
    l_kaputt[10] = f32::NAN;
    r_kaputt[20] = f32::INFINITY;
    l_kaputt[30] = f32::NEG_INFINITY;
    r_kaputt[30] = f32::NAN;
    let mut modell = EigenArt::Werkzeug.standard();
    assert_no_alloc(|| {
        inst.parameter_normiert(werkzeug_param::GAIN, 0.4);
        inst.parameter_normiert(werkzeug_param::MONO, 1.0);
        inst.prozess(&mut l_kaputt, &mut r_kaputt, None);
    });
    assert!(l_kaputt.iter().chain(&r_kaputt).all(|x| x.is_finite()), "NaN/Inf nicht ausgeheilt");
    modell.setzen(werkzeug_param::BREITE, 0.5);
    g.abgleichen(&modell);
    let mut l_danach = l0[..64].to_vec();
    let mut r_danach = r0[..64].to_vec();
    assert_no_alloc(|| {
        inst.prozess(&mut l_danach, &mut r_danach, None);
    });
    assert!(l_danach.iter().chain(&r_danach).all(|x| x.is_finite()));
}
