//! Charakter-Modi des Kanal-EQ (OSY-59): „Sauber“ bleibt Bit für Bit sauber, „Dezent“ und
//! „Warm“ erzeugen die am Vorbild gemessenen Obertöne, ohne Aliasing, ohne Knacken beim
//! Umschalten. Am echten Gerät über `Instanz::prozess`.
mod eq_hilfe;
use eq_hilfe::*;
use osynth_modell::{EigenGeraet, EqCharakter, EqEinstellung, EqTyp};
use std::f64::consts::PI;

fn mit(charakter: EqCharakter, baender: &[osynth_modell::EqBand]) -> EqEinstellung {
    EqEinstellung { charakter, ..eq(baender) }
}

/// Ton mit `f` Hz (auf ein Raster von 1 Hz gelegt) und Spitze `amp` durch den EQ; liefert die
/// eingeschwungene letzte Sekunde.
fn ton(e: &EqEinstellung, fs: f64, f: f64, amp: f64) -> Vec<f32> {
    let n = 2 * fs as usize;
    let mut l: Vec<f32> = (0..n).map(|i| (amp * (2.0 * PI * f * i as f64 / fs).sin()) as f32).collect();
    let mut r = l.clone();
    let (_g, mut inst) = instanz(e, fs);
    durchlauf(&mut inst, &mut l, &mut r, None, 256);
    assert_eq!(l, r);
    l[fs as usize..].to_vec()
}

/// Spitze der Teilschwingung bei `f` Hz in einer Sekunde Signal (ganzzahlige Frequenz).
fn pegel(x: &[f32], fs: f64, f: f64) -> f64 {
    let w = 2.0 * PI * f / fs;
    let (mut re, mut im) = (0.0, 0.0);
    for (i, v) in x.iter().enumerate() {
        re += *v as f64 * (w * i as f64).cos();
        im += *v as f64 * (w * i as f64).sin();
    }
    2.0 * re.hypot(im) / x.len() as f64
}

fn dbc(x: &[f32], fs: f64, f: f64, ordnung: f64) -> f64 {
    20.0 * (pegel(x, fs, f * ordnung).max(1e-12) / pegel(x, fs, f)).log10()
}

#[test]
fn sauber_ist_bitgleich_und_dezent_bis_kurz_unter_die_vollaussteuerung_auch() {
    let fs = 48_000.0;
    let x = rauschen(48_000, 0.9, 5);
    for charakter in [EqCharakter::Sauber, EqCharakter::Dezent] {
        let (_g, mut inst) = instanz(&mit(charakter, &[]), fs);
        let (mut l, mut r) = (x.clone(), x.clone());
        durchlauf(&mut inst, &mut l, &mut r, None, 512);
        assert_eq!(l, x, "{charakter:?}: bis 0,9 der Vollaussteuerung kommt das Signal unverändert heraus");
        assert_eq!(inst.latenz(), 0);
    }
}

#[test]
fn dezent_saettigt_erst_an_der_vollaussteuerung_und_im_bass_zuerst() {
    let fs = 48_000.0;
    let e = mit(EqCharakter::Dezent, &[]);
    // (M) Vorbild bei 0 dBFS: 50 und 100 Hz rund −45 dBc (2. bis 5.), 1 kHz −92 dBc, 5 kHz nichts
    for f in [50.0, 100.0] {
        let y = ton(&e, fs, f, 1.0);
        let (h2, h3) = (dbc(&y, fs, f, 2.0), dbc(&y, fs, f, 3.0));
        assert!((-56.0..-40.0).contains(&h2) && (-56.0..-40.0).contains(&h3), "{f} Hz bei 0 dBFS: H2 {h2:.1}, H3 {h3:.1} dBc");
        // bei −6 dBFS nichts
        let y = ton(&e, fs, f, 0.5);
        assert!(dbc(&y, fs, f, 2.0) < -140.0 && dbc(&y, fs, f, 3.0) < -140.0);
    }
    let y = ton(&e, fs, 1000.0, 1.0);
    assert!(dbc(&y, fs, 1000.0, 3.0) < -75.0, "1 kHz bei 0 dBFS: H3 {:.1} dBc", dbc(&y, fs, 1000.0, 3.0));
    let y = ton(&e, fs, 5000.0, 1.0);
    assert!(dbc(&y, fs, 5000.0, 3.0) < -140.0);
    // mit einem Band, das den Ausgang über die Vollaussteuerung hebt, sättigt auch 5 kHz (M: −33 dBc)
    let hoch = mit(EqCharakter::Dezent, &[band(EqTyp::HoehenRegal, 5000.0, 12.0, std::f64::consts::FRAC_1_SQRT_2, 12)]);
    let y = ton(&hoch, fs, 5000.0, 1.0);
    let h3 = dbc(&y, fs, 5000.0, 3.0);
    assert!((-45.0..-15.0).contains(&h3), "5 kHz bei +6 dBFS: H3 {h3:.1} dBc");
}

#[test]
fn warm_hat_die_zweite_harmonische_des_vorbilds() {
    let fs = 48_000.0;
    let e = mit(EqCharakter::Warm, &[]);
    // (M) H2 wächst genau mit dem Pegel: 1 kHz −27,9 dBc bei 0 dBFS, −39,9 bei −12, −63,9 bei −36
    for (db, soll) in [(0.0, -27.9), (-12.0, -39.9), (-36.0, -63.9)] {
        let y = ton(&e, fs, 1000.0, 10f64.powf(db / 20.0));
        let h2 = dbc(&y, fs, 1000.0, 2.0);
        assert!((h2 - soll).abs() < 1.0, "1 kHz bei {db} dBFS: H2 {h2:.2} statt {soll} dBc");
        // (M) Pegel +0,55 dB
        let v = 20.0 * (pegel(&y, fs, 1000.0) / 10f64.powf(db / 20.0)).log10();
        assert!((v - 0.55).abs() < 0.03, "Pegel {v:.3} dB");
    }
    // (M) im Bass 6 dB stärker (−21,9 dBc), bei 5 kHz −28,5 dBc
    for (f, soll, grenze) in [(50.0, -22.1, 1.5), (100.0, -21.9, 1.5), (5000.0, -28.5, 1.0)] {
        let y = ton(&e, fs, f, 1.0);
        let h2 = dbc(&y, fs, f, 2.0);
        assert!((h2 - soll).abs() < grenze, "{f} Hz bei 0 dBFS: H2 {h2:.2} statt {soll} dBc");
    }
    // kein Gleichanteil (der Hochpass hinter dem Quadrat)
    let y = ton(&e, fs, 1000.0, 1.0);
    let mittel = y.iter().map(|v| *v as f64).sum::<f64>() / y.len() as f64;
    assert!(mittel.abs() < 1e-4, "Gleichanteil {mittel}");
}

#[test]
fn kein_aliasing_durch_die_obertoene() {
    // 15 kHz bei 48 kHz: Die 2. Harmonische (30 kHz) liegt über der halben Abtastrate und
    // fiele ohne Überabtastung auf 18 kHz zurück, die 3. (45 kHz) auf 3 kHz.
    let fs = 48_000.0;
    let y = ton(&mit(EqCharakter::Warm, &[]), fs, 15_000.0, 1.0);
    let grund = pegel(&y, fs, 15_000.0);
    for f in [18_000.0, 3000.0, 12_000.0, 9000.0] {
        let alias = 20.0 * (pegel(&y, fs, f).max(1e-12) / grund).log10();
        assert!(alias < -80.0, "Warm: Aliasing bei {f} Hz {alias:.1} dBc");
    }
    // Dezent mit hartem Antrieb (+6 dBFS bei 6 kHz): Obertöne 12, 18 kHz echt; 30 kHz → 18 kHz? nein, 5·6 = 30 kHz → 18 kHz
    let laut = mit(EqCharakter::Dezent, &[band(EqTyp::Glocke, 6000.0, 9.0, 1.0, 12)]);
    let y = ton(&laut, fs, 6000.0, 1.0);
    let grund = pegel(&y, fs, 6000.0);
    // 7·6 = 42 kHz → 6 kHz (auf dem Grundton), 6·6 = 36 → 12 kHz, 9·6 = 54 → 6; frei von echten Obertönen sind 3 und 9 kHz
    for f in [3000.0, 9000.0, 15_000.0, 21_000.0] {
        let alias = 20.0 * (pegel(&y, fs, f).max(1e-12) / grund).log10();
        assert!(alias < -70.0, "Dezent: Aliasing bei {f} Hz {alias:.1} dBc");
    }
}

#[test]
fn umschalten_des_charakters_knackt_nicht_und_ist_blockunabhaengig() {
    let fs = 48_000.0;
    let n = 48_000;
    let mut erster: Option<Vec<f32>> = None;
    for block in [1usize, 64, 333] {
        let mut e = mit(EqCharakter::Sauber, &[band(EqTyp::Glocke, 300.0, 4.0, 1.0, 12)]);
        let (g, mut inst) = instanz(&e, fs);
        let mut l: Vec<f32> = (0..n).map(|i| (0.8 * (2.0 * PI * 200.0 * i as f64 / fs).sin()) as f32).collect();
        let mut r = l.clone();
        let mut pos = 0;
        while pos < n {
            let naechste = ((pos / 6000) + 1) * 6000;
            let bis = (pos + block).min(n).min(naechste);
            if pos % 6000 == 0 {
                e.charakter = [EqCharakter::Sauber, EqCharakter::Warm, EqCharakter::Dezent, EqCharakter::Warm][(pos / 6000) % 4];
                g.abgleichen(&EigenGeraet::KanalEq(e.clone()));
            }
            inst.prozess(&mut l[pos..bis], &mut r[pos..bis], None);
            pos = bis;
        }
        // 200 Hz mit höchstens 0,8 · 1,6 · 1,07: Schritt je Sample höchstens 2π·200/48000 · Amplitude (+ Obertöne)
        let grenze = 2.0 * PI * 200.0 / fs * 0.8 * 1.6 * 1.07 * 1.6;
        for i in 2000..n {
            assert!(((l[i] - l[i - 1]).abs() as f64) < grenze, "Block {block}: Sprung bei {i}: {}", l[i] - l[i - 1]);
        }
        match &erster {
            None => erster = Some(l),
            Some(e) => assert!(*e == l, "Block {block} rechnet anders"),
        }
    }
}

#[test]
fn nan_heilt_auch_mit_charakter() {
    let (_g, mut inst) = instanz(&mit(EqCharakter::Warm, &[band(EqTyp::Glocke, 1000.0, 6.0, 1.0, 12)]), 48_000.0);
    let mut l = rauschen(20_000, 0.3, 9);
    let mut r = l.clone();
    l[300] = f32::NAN;
    r[310] = f32::INFINITY;
    durchlauf(&mut inst, &mut l, &mut r, None, 128);
    assert!(l.iter().chain(&r).all(|v| v.is_finite()));
    assert!(l[15_000..].iter().any(|v| v.abs() > 0.01));
}
