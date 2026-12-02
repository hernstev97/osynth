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
fn sauber_ist_bitgleich_und_ohne_latenz_die_faerbung_meldet_drei_samples() {
    let fs = 48_000.0;
    let x = rauschen(48_000, 0.9, 5);
    let (_g, mut inst) = instanz(&mit(EqCharakter::Sauber, &[]), fs);
    let (mut l, mut r) = (x.clone(), x.clone());
    durchlauf(&mut inst, &mut l, &mut r, None, 512);
    assert_eq!(l, x, "Sauber: das Signal kommt Bit für Bit heraus");
    assert_eq!(inst.latenz(), 0);
    // (M) wie das Vorbild: Dezent und Warm melden 3 Samples, bei jeder Abtastrate und mit jedem Phasenmodus obendrauf
    for charakter in [EqCharakter::Dezent, EqCharakter::Warm] {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let e = mit(charakter, &[]);
            let (_g, inst) = instanz(&e, rate);
            assert_eq!((inst.latenz(), osynth_geraete::latenz(&EigenGeraet::KanalEq(e), rate)), (3, 3), "{charakter:?} bei {rate}");
        }
        let e = EqEinstellung { phasenmodus: osynth_modell::EqPhasenmodus::Natuerlich, ..mit(charakter, &[]) };
        let (_g, inst) = instanz(&e, fs);
        assert_eq!((inst.latenz(), osynth_geraete::latenz(&EigenGeraet::KanalEq(e), fs)), (323, 323));
    }
}

#[test]
fn unter_dem_knie_ist_die_faerbung_linear_und_um_drei_samples_verzoegert() {
    // Dezent unter dem Knie: kein Oberton, Betrag flach, und das Signal
    // liegt um die gemeldeten 3 Samples später (die Halbbänder brauchen 2,9 bis 3,0 Samples
    // bis 5 kHz); in den Höhen dreht die Phase weiter wie beim Vorbild.
    let fs = 48_000.0;
    let e = mit(EqCharakter::Dezent, &[]);
    for (f, grenze_grad) in [(50.0, 0.1), (1000.0, 1.0), (5000.0, 3.0), (10_000.0, 35.0)] {
        // 0,7 der Vollaussteuerung: auch im Bass (den der Sättiger 3 dB stärker sieht) unter dem Knie
        let y = ton(&e, fs, f, 0.7);
        assert!((20.0 * (pegel(&y, fs, f) / 0.7).log10()).abs() < 0.001, "{f} Hz: Pegel");
        assert!(dbc(&y, fs, f, 2.0) < -140.0 && dbc(&y, fs, f, 3.0) < -140.0, "{f} Hz: Obertöne");
        // Phase gegen den um 3 Samples verzögerten Eingang
        let w = 2.0 * PI * f / fs;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in y.iter().enumerate() {
            let t = (i + fs as usize) as f64 - 3.0;
            re += *v as f64 * (w * t).sin();
            im += *v as f64 * (w * t).cos();
        }
        let grad = im.atan2(re).to_degrees().abs();
        assert!(grad < grenze_grad, "{f} Hz: {grad:.2}° neben 3 Samples Laufzeit");
    }
}

#[test]
fn saettigung_in_den_hoehen_senkt_den_pegel_wie_beim_vorbild() {
    // Der Fehler des ersten Baus: Der Zusatz der Sättigung kam 3 Samples nach dem trockenen
    // Signal, bei 5 kHz also mit 130° Phase, und der Grundton wurde lauter (+0,65 dB) statt
    // leiser. (M) Vorbild „Subtle“, Höhen-Shelf 5 kHz +12 dB, Ton 5 kHz bei 0 dBFS (am Ausgang
    // +6 dBFS): Pegel −0,32 dB gegen linear, H3 −32,8 dBc, H2 −36,9 dBc.
    let fs = 48_000.0;
    let baender = [band(EqTyp::HoehenRegal, 5000.0, 12.0, std::f64::consts::FRAC_1_SQRT_2, 12)];
    let linear = pegel(&ton(&mit(EqCharakter::Sauber, &baender), fs, 5000.0, 1.0), fs, 5000.0);
    let y = ton(&mit(EqCharakter::Dezent, &baender), fs, 5000.0, 1.0);
    let aenderung = 20.0 * (pegel(&y, fs, 5000.0) / linear).log10();
    assert!((-1.2..-0.05).contains(&aenderung), "Dezent bei 5 kHz und +6 dBFS: Pegel {aenderung:+.3} dB gegen linear (Vorbild −0,32 dB)");
    // auch bei 10 kHz und in „Warm“ wird der Grundton durch die Begrenzung nie lauter
    for (charakter, f, amp) in [(EqCharakter::Dezent, 10_000.0, 1.6), (EqCharakter::Warm, 5000.0, 1.0), (EqCharakter::Warm, 8000.0, 2.0)] {
        let ohne = pegel(&ton(&mit(EqCharakter::Sauber, &baender), fs, f, amp), fs, f) * if charakter == EqCharakter::Warm { 10f64.powf(0.55 / 20.0) } else { 1.0 };
        let mit_c = pegel(&ton(&mit(charakter, &baender), fs, f, amp), fs, f);
        assert!(mit_c <= ohne * 1.002, "{charakter:?} {f} Hz: {:+.3} dB", 20.0 * (mit_c / ohne).log10());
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
fn ein_ton_knapp_unter_der_nyquist_frequenz_bleibt_sauber() {
    // Der Fehler bis zum zweiten Schritt: Ein Halbband ist bei der halben Abtastrate erst 3 dB
    // unten. Ein Ton bei 23,5 kHz schwebte hinter dem Hochtasten mit seinem Spiegelbild bei
    // 24,5 kHz, die Summe traf den Sättiger schon bei 0 dBFS, und es entstand ein Differenzton
    // bei 1 kHz (−56 dBc im Aliasprofil; Vorbild −111 dBc). Die Kerbe vor dem Sättiger nimmt
    // beide weg.
    let fs = 48_000.0;
    for (f, amp) in [(23_500.0, 1.0), (22_560.0, 1.0), (23_500.0, 1.4), (23_900.0, 1.0)] {
        let y = ton(&mit(EqCharakter::Dezent, &[]), fs, f, amp);
        let grund = pegel(&y, fs, f);
        let rand = fs - 2.0 * f;
        for stoer in [rand, 2.0 * rand, 3.0 * rand, f - rand, f - 2.0 * rand] {
            let db = 20.0 * (pegel(&y, fs, stoer).max(1e-12) / grund).log10();
            assert!(db < -110.0, "Dezent, {f} Hz mit Spitze {amp}: {db:.1} dBc bei {stoer} Hz");
        }
    }
    // „Warm“: Dort bildet das Quadrat denselben Differenzton; mit Kerbe bleibt er unter −70 dBc
    // (ohne Kerbe −28 dBc)
    let y = ton(&mit(EqCharakter::Warm, &[]), fs, 23_500.0, 1.0);
    let db = 20.0 * (pegel(&y, fs, 1000.0).max(1e-12) / pegel(&y, fs, 23_500.0)).log10();
    assert!(db < -70.0, "Warm, 23,5 kHz: Differenzton {db:.1} dBc");
}

#[test]
fn in_den_hoehen_setzt_die_saettigung_spaeter_ein_wie_beim_vorbild() {
    // (M) „Subtle“: Obertöne beginnen bei 1 kHz an der Vollaussteuerung, bei 5 kHz 1 dB, bei
    // 10 kHz 1,7 dB darüber, im Bass 3 dB darunter. Bis zum zweiten Schritt setzte die Stufe
    // bei 10 kHz 1,3 dB zu früh ein und hob die Obertöne in den Höhen wieder an (bei 10 kHz
    // und +6 dBFS −33 statt −44,6 dBc).
    let fs = 48_000.0;
    let e = mit(EqCharakter::Dezent, &[]);
    let db = |x: f64| 10f64.powf(x / 20.0);
    // knapp unter dem Einsatz nichts, 1 dB darüber deutlich
    for (f, einsatz) in [(100.0, -3.0), (1000.0, 0.0), (5000.0, 1.0), (10_000.0, 1.7)] {
        let h2 = dbc(&ton(&e, fs, f, db(einsatz - 0.3)), fs, f, 2.0);
        assert!(h2 < -120.0, "{f} Hz, 0,3 dB unter dem Einsatz: H2 {h2:.1} dBc");
        let h2 = dbc(&ton(&e, fs, f, db(einsatz + 1.0)), fs, f, 2.0);
        assert!((-74.0..-60.0).contains(&h2), "{f} Hz, 1 dB über dem Einsatz: H2 {h2:.1} dBc (Vorbild rund −67)");
    }
    // (M) Pegelreihe mit +6 dB davor, Ausgang +6 dBFS: (Frequenz, Pegeländerung, H2, H3)
    for (f, v, h2, h3) in [(100.0, -1.74, -31.7, -17.6), (1000.0, -0.38, -31.7, -31.7), (5000.0, -0.32, -36.9, -32.8), (10_000.0, -0.31, -44.6, f64::NAN)] {
        let y = ton(&e, fs, f, db(6.0));
        let aenderung = 20.0 * (pegel(&y, fs, f) / db(6.0)).log10();
        assert!((aenderung - v).abs() < 0.2, "{f} Hz bei +6 dBFS: Pegel {aenderung:+.3} statt {v} dB");
        let ist = dbc(&y, fs, f, 2.0);
        assert!((ist - h2).abs() < 5.5, "{f} Hz bei +6 dBFS: H2 {ist:.1} statt {h2} dBc");
        if h3.is_finite() {
            let ist = dbc(&y, fs, f, 3.0);
            assert!((ist - h3).abs() < 4.0, "{f} Hz bei +6 dBFS: H3 {ist:.1} statt {h3} dBc");
        }
    }
}

#[test]
fn warm_ueber_der_vollaussteuerung_wie_das_vorbild() {
    // (M) „Warm“ mit +6 dB davor, Eingang 0 dBFS: Bei 100 Hz bleibt die 2. Harmonische bei
    // −22,2 dBc stehen (bis zum zweiten Schritt wuchs sie hier auf −14 dBc), H3 −21,9 dBc, Pegel
    // −1,0 dB; bei 1 kHz wächst H2 weiter mit dem Pegel (−21,7 dBc), die Begrenzung beginnt erst.
    let fs = 48_000.0;
    let e = mit(EqCharakter::Warm, &[]);
    let amp = 10f64.powf(5.93 / 20.0);
    let y = ton(&e, fs, 100.0, amp);
    let (v, h2, h3) = (20.0 * (pegel(&y, fs, 100.0) / amp).log10() - 0.55, dbc(&y, fs, 100.0, 2.0), dbc(&y, fs, 100.0, 3.0));
    assert!((v + 1.0).abs() < 0.2, "100 Hz: Pegel {v:+.3} statt −1,0 dB");
    assert!((h2 + 22.2).abs() < 2.5 && (h3 + 21.9).abs() < 1.5, "100 Hz: H2 {h2:.1} (−22,2), H3 {h3:.1} (−21,9) dBc");
    // darunter, wo der Sättiger eben einsetzt: H2 −20,3 dBc
    let y = ton(&e, fs, 100.0, 10f64.powf(1.93 / 20.0));
    let h2 = dbc(&y, fs, 100.0, 2.0);
    assert!((h2 + 20.3).abs() < 1.5, "100 Hz bei +2 dBFS: H2 {h2:.1} statt −20,3 dBc");
    for (f, soll) in [(1000.0, -21.7), (5000.0, -22.2), (10_000.0, -22.2)] {
        let y = ton(&e, fs, f, amp);
        let h2 = dbc(&y, fs, f, 2.0);
        assert!((h2 - soll).abs() < 1.2, "{f} Hz: H2 {h2:.1} statt {soll} dBc");
    }
}

#[test]
fn umschalten_des_charakters_knackt_nicht_und_ist_blockunabhaengig() {
    let fs = 48_000.0;
    let n = 48_000;
    let mut erster: Option<Vec<f32>> = None;
    for block in [1usize, 64, 333] {
        let mut e = mit(EqCharakter::Dezent, &[band(EqTyp::Glocke, 300.0, 4.0, 1.0, 12)]);
        let (g, mut inst) = instanz(&e, fs);
        let mut l: Vec<f32> = (0..n).map(|i| (0.8 * (2.0 * PI * 200.0 * i as f64 / fs).sin()) as f32).collect();
        let mut r = l.clone();
        let mut pos = 0;
        while pos < n {
            let naechste = ((pos / 6000) + 1) * 6000;
            let bis = (pos + block).min(n).min(naechste);
            if pos % 6000 == 0 {
                // „Sauber“ nimmt ein laufendes Gerät nicht an (das ändert die Latenz): Es bleibt, wie es ist.
                e.charakter = [EqCharakter::Dezent, EqCharakter::Warm, EqCharakter::Dezent, EqCharakter::Sauber, EqCharakter::Warm][(pos / 6000) % 5];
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
        assert_eq!(inst.latenz(), 3, "die Latenz bleibt, was auch immer im Lauf gewählt wird");
        match &erster {
            None => erster = Some(l),
            Some(e) => assert!(*e == l, "Block {block} rechnet anders"),
        }
    }
    // Ein Gerät, das „Sauber“ angelegt wurde, bleibt sauber und ohne Latenz, auch wenn im Lauf
    // „Warm“ kommt; das Modell meldet die neue Latenz, und die Engine legt ein neues Gerät an.
    let mut e = mit(EqCharakter::Sauber, &[]);
    let (g, mut inst) = instanz(&e, fs);
    e.charakter = EqCharakter::Warm;
    let geraet = EigenGeraet::KanalEq(e);
    g.abgleichen(&geraet);
    let x = rauschen(4096, 0.5, 77);
    let (mut l, mut r) = (x.clone(), x.clone());
    durchlauf(&mut inst, &mut l, &mut r, None, 256);
    assert_eq!((l, inst.latenz()), (x, 0));
    assert_eq!(osynth_geraete::latenz(&geraet, fs), 3);
    assert_eq!(osynth_geraete::Instanz::neu(g.clone(), fs, BLOCK).latenz(), 3);
}

#[test]
fn umgehen_bleibt_mit_faerbung_latenzgleich() {
    use std::sync::atomic::Ordering;
    let (g, mut inst) = instanz(&mit(EqCharakter::Warm, &[]), 48_000.0);
    g.umgangen.store(true, Ordering::Relaxed);
    let x = rauschen(6000, 0.5, 8);
    let (mut l, mut r) = (x.clone(), x.clone());
    durchlauf(&mut inst, &mut l, &mut r, None, 64);
    for i in 2000..6000 {
        assert_eq!(l[i], x[i - 3], "umgangen: das Signal ist um die 3 Samples verzögert, Sample {i}");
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
