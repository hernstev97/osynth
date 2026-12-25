//! Rückfalltests für DSP-Robustheit:
//! - K5: Ein einzelnes NaN/Inf auf Eingang oder Sidechain vergiftet Filter/Hüllkurven nicht.
//! - W6a: Stetiges DC-Signal durch den Sidechain-Hochpass des Kompressors erzeugt kein Pumpen.
//! - W6b: Nach einem lauten Transienten erzeugt die Färbung keinen Kammfilter-Gewinnfehler auf
//!   einem nachfolgenden leisen Ton.
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::*;

const SR: f64 = 48_000.0;

#[test]
fn kompressor_ueberlebt_nan_und_inf_auf_eingang_und_sidechain() {
    for typ in KompTyp::ALLE {
        let mut g = EigenArt::Kompressor.standard();
        assert!(g.setzen(komp_param::TYP, typ as u8 as f64));
        assert!(g.setzen(komp_param::SCHWELLE, -24.0));
        assert!(g.setzen(komp_param::RATIO, 4.0));
        assert!(g.setzen(komp_param::VERZERRUNG, 1.0));
        assert!(g.setzen(komp_param::SC_FILTER, 1.0));
        let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 256);

        // 1) NaN / Inf auf einem einzelnen Eingangskanal
        let mut l = vec![0.25f32; 256];
        let mut r = vec![0.25f32; 256];
        l[10] = f32::NAN;
        r[50] = f32::INFINITY;
        inst.prozess(&mut l, &mut r, None);
        assert!(l.iter().chain(&r).all(|x| x.is_finite()), "{typ:?}: Eingang-NaN/Inf durchgelassen");

        // 2) NaN auf der externen Sidechain
        let mut sc_l = vec![0.1f32; 256];
        let sc_r = vec![0.1f32; 256];
        sc_l[20] = f32::NAN;
        let mut l2 = vec![0.2f32; 256];
        let mut r2 = vec![0.2f32; 256];
        inst.prozess(&mut l2, &mut r2, Some([&sc_l, &sc_r]));
        assert!(l2.iter().chain(&r2).all(|x| x.is_finite()), "{typ:?}: Sidechain-NaN durchgelassen");

        // 3) Folgeblock mit sauberem Signal bleibt endlich und liefert Signal
        let mut l3: Vec<f32> = (0..256).map(|i| (std::f64::consts::TAU * 440.0 * i as f64 / SR).sin() as f32 * 0.3).collect();
        let mut r3 = l3.clone();
        inst.prozess(&mut l3, &mut r3, None);
        assert!(l3.iter().chain(&r3).all(|x| x.is_finite()), "{typ:?}: Filter nach NaN vergiftet");
        assert!(l3.iter().any(|x| x.abs() > 0.05), "{typ:?}: nach NaN dauerhaft stumm");
    }
}

#[test]
fn eq_ueberlebt_nan_und_inf_auf_eingang_und_sidechain() {
    let mut g = EigenArt::KanalEq.standard();
    assert!(g.setzen(eq_param::band(0, eq_param::TYP), EqTyp::Hochpass as u8 as f64));
    assert!(g.setzen(eq_param::band(0, eq_param::FREQUENZ), 80.0));
    assert!(g.setzen(eq_param::band(1, eq_param::TYP), EqTyp::Glocke as u8 as f64));
    assert!(g.setzen(eq_param::band(1, eq_param::FREQUENZ), 1000.0));
    assert!(g.setzen(eq_param::band(1, eq_param::GAIN), 4.0));
    assert!(g.setzen(eq_param::band(1, eq_param::DYNAMIK), -6.0));
    assert!(g.setzen(eq_param::band(1, eq_param::DYN_QUELLE), 1.0));
    let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 256);

    let mut l = vec![0.2f32; 256];
    let mut r = vec![0.2f32; 256];
    l[7] = f32::NAN;
    r[9] = f32::NEG_INFINITY;
    let mut sc_l = vec![0.1f32; 256];
    let sc_r = vec![0.1f32; 256];
    sc_l[15] = f32::NAN;
    inst.prozess(&mut l, &mut r, Some([&sc_l, &sc_r]));
    assert!(l.iter().chain(&r).all(|x| x.is_finite()), "EQ: NaN/Inf durchgelassen");

    let mut l2: Vec<f32> = (0..256).map(|i| (std::f64::consts::TAU * 1000.0 * i as f64 / SR).sin() as f32 * 0.3).collect();
    let mut r2 = l2.clone();
    inst.prozess(&mut l2, &mut r2, None);
    assert!(l2.iter().chain(&r2).all(|x| x.is_finite()), "EQ: nach NaN vergiftet");
    assert!(l2.iter().any(|x| x.abs() > 0.05), "EQ: nach NaN stumm");
}

#[test]
fn kompressor_kein_dc_pumpen_durch_still_reset() {
    let mut g = EigenArt::Kompressor.standard();
    assert!(g.setzen(komp_param::TYP, KompTyp::Digital as u8 as f64));
    assert!(g.setzen(komp_param::SCHWELLE, -40.0));
    assert!(g.setzen(komp_param::RATIO, 8.0));
    assert!(g.setzen(komp_param::SC_FILTER, 1.0));
    assert!(g.setzen(komp_param::SC_FREQUENZ, 120.0));
    let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 256);

    // Konstantes DC-Signal (0,5): nach dem Einschwingen des SC-Hochpasses muss die
    // Sidechain-Erkennung ruhig bei 0 bleiben – kein periodischer Filter-Reset!
    let mut l = vec![0.5f32; 256];
    let mut r = vec![0.5f32; 256];
    for _ in 0..400 {
        l.fill(0.5);
        r.fill(0.5);
        inst.prozess(&mut l, &mut r, None);
    }
    let mut min_wert = f32::INFINITY;
    let mut max_wert = f32::NEG_INFINITY;
    for _ in 0..40 {
        l.fill(0.5);
        r.fill(0.5);
        inst.prozess(&mut l, &mut r, None);
        for &x in &l {
            min_wert = min_wert.min(x);
            max_wert = max_wert.max(x);
        }
    }
    assert!(
        (max_wert - min_wert) < 1e-4 && (min_wert - 0.5).abs() < 1e-3,
        "DC-Pumpen erkannt: min={min_wert}, max={max_wert}"
    );
}

#[test]
fn faerbung_kein_pegelfehler_auf_leisem_ton_nach_transient() {
    for typ in KompTyp::ALLE {
        for &freq in &[1000.0, 4000.0] {
            let mut g = EigenArt::Kompressor.standard();
            assert!(g.setzen(komp_param::TYP, typ as u8 as f64));
            assert!(g.setzen(komp_param::SCHWELLE, 0.0));
            assert!(g.setzen(komp_param::RATIO, 1.0));
            assert!(g.setzen(komp_param::MAKEUP, 0.0));
            assert!(g.setzen(komp_param::AUTO_GAIN, 0.0));
            assert!(g.setzen(komp_param::VERZERRUNG, 0.0));
            let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 256);

            // 1) Lauter Transient (0,2 s, Amplitude 0,9) hebt die Hüllkurve der Färbung an
            let n_laut = 9600;
            let mut l: Vec<f32> = (0..n_laut).map(|i| (std::f64::consts::TAU * freq * i as f64 / SR).sin() as f32 * 0.9).collect();
            let mut r = l.clone();
            for c in 0..n_laut / 256 {
                let a = c * 256;
                inst.prozess(&mut l[a..a + 256], &mut r[a..a + 256], None);
            }

            // 2) Direkt danach 0,3 s leiser Sinus (-30 dBFS ≈ 0,0316): darf nicht durch den
            // linearen Chebyshev-Rest (-3·h3 + 5·h5) um >0,3 dB angehoben/abgesenkt werden
            let amp = 0.0316f32;
            let n_leise = 14400;
            let mut l2: Vec<f32> = (0..n_leise).map(|i| (std::f64::consts::TAU * freq * i as f64 / SR).sin() as f32 * amp).collect();
            let mut r2 = l2.clone();
            for c in 0..n_leise / 256 {
                let a = c * 256;
                inst.prozess(&mut l2[a..a + 256], &mut r2[a..a + 256], None);
            }
            // Nach 100 ms muss der Pegel des leisen Tons sehr nah an `amp` liegen (kein +15%-Kammfilter)
            let rms_soll = amp as f64 / std::f64::consts::SQRT_2;
            let ausschnitt = &l2[4800..];
            let rms_ist = (ausschnitt.iter().map(|&x| (x as f64) * (x as f64)).sum::<f64>() / ausschnitt.len() as f64).sqrt();
            let abw_db = 20.0 * (rms_ist / rms_soll).log10();
            assert!(
                abw_db.abs() < 0.3,
                "{typ:?} ({freq} Hz): Färbung verschiebt Pegel nach Transient um {abw_db:+.2} dB (Grenze ±0,3 dB)"
            );
        }
    }
}

/// OSY-106: Clipper, Transient-Shaper und Dreiband-Kompressor heilen sich nach NaN und Inf auf
/// einem oder beiden Kanälen selbst, in jeder Betriebsart.
#[test]
fn kleine_geraete_ueberleben_nan_und_inf() {
    let mut geraete: Vec<(String, EigenGeraet)> = Vec::new();
    for u in ClipUeberabtastung::ALLE {
        geraete.push((format!("Clipper {u:?}"), EigenGeraet::Clipper(ClipEinstellung { ueberabtastung: u, eingang_db: 6.0, weichheit: 0.5, ..Default::default() })));
    }
    geraete.push(("Transient-Shaper".into(), EigenGeraet::Transient(TransientEinstellung { attack: 1.0, sustain: 1.0, ..Default::default() })));
    geraete.push(("Dreiband-Kompressor".into(), EigenGeraet::AufAb(AufAbEinstellung { tiefe: 1.0, zeit: 0.1, ..Default::default() })));
    for (name, g) in geraete {
        let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 256);
        let ton = |n: usize| -> Vec<f32> { (0..n).map(|i| (std::f64::consts::TAU * 440.0 * i as f64 / SR).sin() as f32 * 0.3).collect() };
        // einschwingen
        let (mut l, mut r) = (ton(256), ton(256));
        inst.prozess(&mut l, &mut r, None);
        // 1) einseitig NaN, auf der anderen Seite Inf, dazu ein Block nur aus NaN
        for fall in 0..3 {
            let (mut l, mut r) = (ton(256), ton(256));
            match fall {
                0 => l[10] = f32::NAN,
                1 => {
                    l[3] = f32::INFINITY;
                    r[200] = f32::NEG_INFINITY;
                }
                _ => {
                    l.fill(f32::NAN);
                    r.fill(f32::NAN);
                }
            }
            inst.prozess(&mut l, &mut r, None);
            assert!(l.iter().chain(&r).all(|x| x.is_finite()), "{name}: NaN/Inf durchgelassen (Fall {fall})");
        }
        // 2) danach ein sauberer Ton: endlich, hörbar, nicht übersteuert. Lang genug für die
        //    längste Latenz (Clipper 32×) und das Abklingen der Regelung.
        let mut letzter = Vec::new();
        for _ in 0..40 {
            let (mut l, mut r) = (ton(256), ton(256));
            inst.prozess(&mut l, &mut r, None);
            assert!(l.iter().chain(&r).all(|x| x.is_finite() && x.abs() < 8.0), "{name}: nach NaN vergiftet");
            letzter = l;
        }
        assert!(letzter.iter().any(|x| x.abs() > 0.05), "{name}: nach NaN dauerhaft stumm");
    }
}

/// OSY-124 / OSY-125: Raumhall und Echo überleben NaN/Inf auf Eingang und externer Sidechain.
#[test]
fn reverb_und_delay_ueberleben_nan_und_inf_auf_eingang_und_sidechain() {
    let mut geraete: Vec<(String, EigenGeraet)> = Vec::new();
    for m in ReverbModus::ALLE {
        geraete.push((
            format!("Reverb {m:?}"),
            EigenGeraet::Reverb(Box::new(ReverbEinstellung {
                modus: m,
                ducking: 0.6,
                mix: 0.6,
                ..Default::default()
            })),
        ));
    }
    for ch in DelayCharakter::ALLE {
        geraete.push((
            format!("Delay {ch:?}"),
            EigenGeraet::Delay(Box::new(DelayEinstellung {
                charakter: ch,
                sync: false,
                zeit_l_ms: 40.0,
                feedback: 0.7,
                ducking: 0.6,
                mix: 0.6,
                ..Default::default()
            })),
        ));
    }
    let ton = |n: usize| -> Vec<f32> {
        (0..n).map(|i| (std::f64::consts::TAU * 440.0 * i as f64 / SR).sin() as f32 * 0.3).collect()
    };
    for (name, g) in geraete {
        let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 256);
        let (mut l, mut r) = (ton(256), ton(256));
        l[11] = f32::NAN;
        r[44] = f32::NEG_INFINITY;
        let mut sc_l = ton(256);
        let sc_r = ton(256);
        sc_l[19] = f32::NAN;
        inst.prozess(&mut l, &mut r, Some([&sc_l, &sc_r]));
        assert!(l.iter().chain(&r).all(|x| x.is_finite()), "{name}: NaN/Inf durchgelassen");

        let mut letzter = Vec::new();
        for _ in 0..24 {
            let (mut l2, mut r2) = (ton(256), ton(256));
            inst.prozess(&mut l2, &mut r2, None);
            assert!(l2.iter().chain(&r2).all(|x| x.is_finite() && x.abs() < 4.0), "{name}: nach NaN vergiftet");
            letzter = l2;
        }
        assert!(letzter.iter().any(|x| x.abs() > 0.05), "{name}: nach NaN dauerhaft stumm");
    }
}

/// OSY-139: Chorus, Flanger und Phaser heilen sich nach NaN und Inf auf einem oder beiden Kanälen.
#[test]
fn chorus_flanger_phaser_ueberleben_nan_und_inf() {
    let mut geraete: Vec<(String, EigenGeraet)> = Vec::new();
    for m in ChorusModus::ALLE {
        for c in ChorusCharakter::ALLE {
            geraete.push((
                format!("Chorus {m:?}/{c:?}"),
                EigenGeraet::Chorus(Box::new(ChorusEinstellung { modus: m, charakter: c, feedback: 0.65, mix: 0.6, ..Default::default() })),
            ));
        }
    }
    for m in FlangerModus::ALLE {
        geraete.push((
            format!("Flanger {m:?}"),
            EigenGeraet::Flanger(Box::new(FlangerEinstellung { modus: m, feedback: 0.88, mix: 0.5, ..Default::default() })),
        ));
    }
    for m in PhaserModus::ALLE {
        for c in PhaserCharakter::ALLE {
            geraete.push((
                format!("Phaser {m:?}/{c:?}"),
                EigenGeraet::Phaser(Box::new(PhaserEinstellung { modus: m, charakter: c, feedback: 0.85, mix: 0.55, ..Default::default() })),
            ));
        }
    }
    let ton = |n: usize| -> Vec<f32> {
        (0..n).map(|i| (std::f64::consts::TAU * 440.0 * i as f64 / SR).sin() as f32 * 0.3).collect()
    };
    for (name, g) in geraete {
        let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 256);
        let (mut l, mut r) = (ton(256), ton(256));
        l[13] = f32::NAN;
        r[77] = f32::NEG_INFINITY;
        inst.prozess(&mut l, &mut r, None);
        assert!(l.iter().chain(&r).all(|x| x.is_finite()), "{name}: NaN/Inf durchgelassen");

        let mut letzter = Vec::new();
        for _ in 0..24 {
            let (mut l2, mut r2) = (ton(256), ton(256));
            inst.prozess(&mut l2, &mut r2, None);
            assert!(l2.iter().chain(&r2).all(|x| x.is_finite() && x.abs() < 4.0), "{name}: nach NaN vergiftet");
            letzter = l2;
        }
        assert!(letzter.iter().any(|x| x.abs() > 0.03), "{name}: nach NaN dauerhaft stumm");
    }
}

/// OSY-111: OSYNTH Analyse heilt einseitige wie beidseitige NaN/Inf in allen 4 Abhör-Modi und
/// hält alle Messwerte (Korrelation, Balance, True Peak, LUFS) endlich.
#[test]
fn analyse_ueberlebt_nan_und_inf() {
    let ton = |n: usize| -> Vec<f32> {
        (0..n).map(|i| (std::f64::consts::TAU * 440.0 * i as f64 / SR).sin() as f32 * 0.35).collect()
    };
    for abhoeren in AnalyseAbhoeren::ALLE {
        let g = EigenGeraet::Analyse(Box::new(AnalyseEinstellung { abhoeren, ..Default::default() }));
        let geteilt = Geteilt::neu(&g);
        let mut inst = Instanz::neu(geteilt.clone(), SR, 256);

        // Einseitig NaN, Gegenseite Inf, dann voller NaN-Block
        for fall in 0..3 {
            let mut l = ton(256);
            let mut r = ton(256).into_iter().map(|x| -x * 0.5).collect::<Vec<_>>();
            match fall {
                0 => l[11] = f32::NAN,
                1 => {
                    l[5] = f32::INFINITY;
                    r[99] = f32::NEG_INFINITY;
                }
                _ => {
                    l.fill(f32::NAN);
                    r.fill(f32::INFINITY);
                }
            }
            inst.prozess(&mut l, &mut r, None);
            assert!(l.iter().chain(&r).all(|x| x.is_finite()), "Analyse {abhoeren:?}: NaN/Inf durchgelassen");
        }

        // Nachfolgendes sauberes Signal (mit L != R, damit auch Side Signal trägt) läuft wieder normal
        let mut l2 = ton(256);
        let mut r2: Vec<f32> = ton(256).into_iter().map(|x| -x * 0.4).collect();
        inst.prozess(&mut l2, &mut r2, None);
        assert!(l2.iter().chain(&r2).all(|x| x.is_finite()), "Analyse {abhoeren:?}: nach NaN vergiftet");
        assert!(l2.iter().any(|x| x.abs() > 0.05), "Analyse {abhoeren:?}: nach NaN stumm");
        assert!(geteilt.anzeige.analyse.korrelation.lesen().is_finite());
        assert!(geteilt.anzeige.analyse.balance.lesen().is_finite());
    }
}

#[test]
fn multiband_negative_sidechain_frequenzen_kein_audio_dos() {
    let mut band = MbBand::neu(0, 100.0, 4000.0);
    band.bereich_db = -6.0;
    band.schwelle_db = -45.0;
    band.sc_frei = true;
    band.sc_von_hz = -100.0;
    band.sc_bis_hz = -50.0;
    let e = MbEinstellung { baender: vec![band], ..Default::default() };
    let geteilt = Geteilt::neu(&EigenGeraet::Multiband(e));
    // Zentrale Parameterbegrenzung muss negative SC-Frequenzen auf FREQ_MIN kappen
    let sc_von = geteilt.soll(multiband_param::band(0, multiband_param::SC_VON)).unwrap();
    let sc_bis = geteilt.soll(multiband_param::band(0, multiband_param::SC_BIS)).unwrap();
    assert!(sc_von >= multiband_param::FREQ_MIN, "Multiband SC_VON unbegrenzt: {sc_von}");
    assert!(sc_bis >= multiband_param::FREQ_MIN, "Multiband SC_BIS unbegrenzt: {sc_bis}");

    let mut inst = Instanz::neu(geteilt, SR, 256);
    let mut letzter = Vec::new();
    for b in 0..24 {
        let base = b * 256;
        let mut l: Vec<f32> = (0..256).map(|i| (std::f64::consts::TAU * 100.0 * (base + i) as f64 / SR).sin() as f32 * 0.5).collect();
        let mut r = l.clone();
        inst.prozess(&mut l, &mut r, None);
        assert!(l.iter().chain(&r).all(|x| x.is_finite()), "Multiband: nicht-endliche Ausgabe bei negativen SC-Frequenzen");
        letzter = l;
    }
    let spitze = letzter.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
    assert!(spitze > 0.05, "Multiband Audio-DoS: Ausgang auf {spitze} zusammengebrochen");

    // Extremer Ausgangspegel aus JSON (1e6 dB) darf ebenfalls keinen Audio-DoS auslösen
    let e_gain = MbEinstellung { ausgang_db: 1e6, ..Default::default() };
    let mut inst_gain = Instanz::neu(Geteilt::neu(&EigenGeraet::Multiband(e_gain)), SR, 256);
    let mut letzter_gain = Vec::new();
    for b in 0..16 {
        let base = b * 256;
        let mut l: Vec<f32> = (0..256).map(|i| (std::f64::consts::TAU * 1000.0 * (base + i) as f64 / SR).sin() as f32 * 0.01).collect();
        let mut r = l.clone();
        inst_gain.prozess(&mut l, &mut r, None);
        assert!(l.iter().chain(&r).all(|x| x.is_finite()), "Multiband: nicht-endliche Ausgabe bei extremem ausgang_db");
        letzter_gain = l;
    }
    let spitze_gain = letzter_gain.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
    assert!(spitze_gain > 0.1, "Multiband Audio-DoS bei ausgang_db=1e6: Ausgang auf {spitze_gain} zusammengebrochen");
}

#[test]
fn kanal_eq_extremer_ausgang_db_kein_audio_dos() {
    let e = EqEinstellung { ausgang_db: 1e6, ..Default::default() };
    let mut inst = Instanz::neu(Geteilt::neu(&EigenGeraet::KanalEq(e)), SR, 256);

    let mut l: Vec<f32> = (0..256).map(|i| (std::f64::consts::TAU * 1000.0 * i as f64 / SR).sin() as f32 * 0.01).collect();
    let mut r = l.clone();
    inst.prozess(&mut l, &mut r, None);
    assert!(l.iter().chain(&r).all(|x| x.is_finite()), "KanalEq: nicht-endliche Ausgabe bei extremem ausgang_db");
    let spitze = l.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
    assert!(spitze > 0.1, "KanalEq Audio-DoS: Ausgang auf {spitze} zusammengebrochen");
}

#[test]
fn kanal_werkzeug_extremer_gain_db_keine_inf_ausgabe() {
    let e = WerkzeugEinstellung { gain_db: 6000.0, ..Default::default() };
    let mut inst = Instanz::neu(Geteilt::neu(&EigenGeraet::Werkzeug(e)), SR, 256);

    let mut l: Vec<f32> = (0..256).map(|i| (std::f64::consts::TAU * 440.0 * i as f64 / SR).sin() as f32 * 0.25).collect();
    let mut r = l.clone();
    inst.prozess(&mut l, &mut r, None);
    assert!(l.iter().chain(&r).all(|x| x.is_finite()), "KanalWerkzeug: nicht-endliche Ausgabe (+INF) bei gain_db = 6000.0");
    let spitze = l.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
    assert!(spitze > 0.5 && spitze <= 4.5, "KanalWerkzeug: erwartete auf +24 dB begrenzte Spitze, war {spitze}");

    // Auch direkter Geraet::parameter-Aufruf am KanalWerkzeug begrenzt GAIN defensiv
    let mut direkt = osynth_geraete::geraet_bauen(EigenArt::Werkzeug, SR, 256);
    direkt.parameter(werkzeug_param::GAIN, 6000.0);
    direkt.einrasten();
    let geteilt = Geteilt::neu(&EigenArt::Werkzeug.standard());
    let mut l2: Vec<f32> = (0..256).map(|i| (std::f64::consts::TAU * 440.0 * i as f64 / SR).sin() as f32 * 0.25).collect();
    let mut r2 = l2.clone();
    direkt.prozess(&mut l2, &mut r2, None, &geteilt.anzeige);
    assert!(l2.iter().chain(&r2).all(|x| x.is_finite()), "KanalWerkzeug direkt: nicht-endliche Ausgabe bei GAIN = 6000.0");
    let spitze2 = l2.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
    assert!(spitze2 > 0.5 && spitze2 <= 4.5, "KanalWerkzeug direkt: erwartete auf +24 dB begrenzte Spitze, war {spitze2}");
}
