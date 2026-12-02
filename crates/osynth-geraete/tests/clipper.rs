//! Clipper (OSY-108): Kennlinie, Decke, Überabtastung und Aliasing, Latenz, Anzeige.
mod klein_hilfe;

use klein_hilfe::*;
use osynth_geraete::limiter::spitzen::wahre_spitze_anhang2;
use osynth_modell::clip_param as cp;
use osynth_modell::*;
use std::sync::atomic::Ordering;

fn clipper(ueberabtastung: ClipUeberabtastung) -> Pruefling {
    clipper_mit(ClipEinstellung { ueberabtastung, ..Default::default() })
}

/// Clipper, der mit diesen Einstellungen beginnt (nichts gleitet mehr).
fn clipper_mit(e: ClipEinstellung) -> Pruefling {
    Pruefling::neu(EigenGeraet::Clipper(e))
}

/// Musikähnliches Signal mit Spitzen weit über 0 dBFS (für die Decke).
fn laut(n: usize) -> Vec<f32> {
    let w = std::f64::consts::TAU / SR;
    (0..n)
        .map(|i| {
            let t = i as f64;
            let puls = (-((i % 4800) as f64) / 300.0).exp();
            (2.5 * (w * 61.0 * t).sin() * puls + 1.2 * (w * 2777.0 * t).sin() + 0.8 * (w * 9100.0 * t).sin() * (0.5 + 0.5 * (w * 7.0 * t).sin()) + if i % 1111 < 40 { 3.0 } else { 0.0 }) as f32
        })
        .collect()
}

#[test]
fn werkseinstellung_laesst_alles_unter_der_decke_durch() {
    // ohne Überabtastung: bitgenau, ohne Latenz
    let mut p = clipper(ClipUeberabtastung::Aus);
    assert_eq!(p.latenz(), 0);
    let x = sinus(1000.0, 0.9, 4800);
    assert_eq!(p.lauf(&x), x, "unter der Decke bitgenau");
    // mit Überabtastung: dasselbe Signal, um die gemeldete Latenz verzögert, im Nutzband flach
    for u in &ClipUeberabtastung::ALLE[1..] {
        let mut p = clipper(*u);
        let lat = p.latenz();
        assert!(lat > 110 && lat < 320, "{u:?}: Latenz {lat}");
        for f in [50.0, 1000.0, 10_000.0, 19_000.0] {
            let n = 9600;
            let x = sinus(f, 0.5, n + lat + 2400);
            let y = p.lauf(&x);
            let mut max = 0.0f64;
            // eingeschwungen vergleichen: Ausgang gegen den um die Latenz verzögerten Eingang
            for i in 2400..2400 + n {
                max = max.max((y[i + lat] as f64 - x[i] as f64).abs());
            }
            // ADAA und Ausgleich lassen 0,056 Samples der hohen Rate Laufzeit übrig: Das ist
            // die Abweichung vom genau verzögerten Eingang, bei hohen Tönen am größten
            let rest = 0.07 / u.faktor() as f64;
            let grenze = 0.5 * std::f64::consts::TAU * f / SR * rest + 0.0005;
            assert!(max < grenze, "{u:?} bei {f} Hz: Abweichung {max} vom verzögerten Eingang (Grenze {grenze})");
            let a = amplitude(&y[2400 + lat..2400 + lat + n], f);
            eprintln!("{u:?} {f} Hz: Pegel {:+.4} dB, Abweichung {max:.5}", db(a / 0.5));
            assert!(db(a / 0.5).abs() < if *u == ClipUeberabtastung::X2 { 0.05 } else { 0.02 }, "{u:?} bei {f} Hz: Pegel {} dB", db(a / 0.5));
        }
    }
}

#[test]
fn kein_sample_liegt_ueber_der_decke() {
    let x = laut(24_000);
    for u in ClipUeberabtastung::ALLE {
        for weich in [0.0, 0.3, 1.0] {
            for (decke_db, eingang_db) in [(0.0, 0.0), (-6.0, 12.0), (-24.0, 24.0)] {
                let mut p = clipper_mit(ClipEinstellung { ueberabtastung: u, weichheit: weich, decke_db, eingang_db, ..Default::default() });
                let (l, r) = p.lauf_stereo(&x, &x.iter().map(|v| -0.7 * v).collect::<Vec<_>>());
                let decke = 10f64.powf(decke_db / 20.0);
                let max = spitze(&l).max(spitze(&r));
                assert!(max <= decke * (1.0 + 1.0e-6), "{u:?}, Weichheit {weich}, Decke {decke_db} dB: Spitze {max} über {decke}");
                assert!(max > decke * 0.9, "{u:?}, Weichheit {weich}: die Decke wird erreicht ({max})");
            }
        }
    }
    // „Ausgang“ wirkt hinter der Decke
    let mut p = clipper_mit(ClipEinstellung { eingang_db: 12.0, ausgang_db: -3.0, ..Default::default() });
    let y = p.lauf(&x);
    assert!((db(spitze(&y)) + 3.0).abs() < 0.01, "Spitze {} dB", db(spitze(&y)));
}

#[test]
fn kennlinie_von_hart_bis_weich() {
    // ohne Überabtastung ist das Gerät die Kennlinie, Punkt für Punkt
    for weich in [0.0, 0.25, 0.6, 1.0] {
        for decke_db in [0.0, -9.0] {
            let mut p = clipper_mit(ClipEinstellung { ueberabtastung: ClipUeberabtastung::Aus, weichheit: weich, decke_db, ..Default::default() });
            let e = match &p.modell {
                EigenGeraet::Clipper(e) => e.clone(),
                _ => unreachable!(),
            };
            let x: Vec<f32> = (0..2001).map(|i| -2.5 + i as f32 * 0.0025).collect();
            let y = p.lauf(&x);
            for (a, b) in x.iter().zip(&y) {
                let soll = e.kennlinie(*a as f64);
                assert!((*b as f64 - soll).abs() < 1.0e-6, "Weichheit {weich}, Decke {decke_db}: f({a}) = {b}, soll {soll}");
            }
        }
    }
    // mit Überabtastung trifft ein langsamer Ton dieselbe Kennlinie: Spitze des Ausgangs
    for weich in [0.0, 0.5, 1.0] {
        let mut p = clipper_mit(ClipEinstellung { ueberabtastung: ClipUeberabtastung::X8, weichheit: weich, ..Default::default() });
        let y = p.lauf(&sinus(100.0, 1.6, 9600));
        let soll = clip_kennlinie(1.6, weich);
        assert!((spitze(&y[4800..]) - soll).abs() < 0.01, "Weichheit {weich}: Spitze {} statt {soll}", spitze(&y[4800..]));
    }
}

/// Aliasing eines hart abgeschnittenen Tons (4133 Hz, 12 dB über der Decke) je Stufe der
/// Überabtastung. Die Zahlen stehen auch im Bericht.
#[test]
fn ueberabtastung_senkt_das_aliasing() {
    let f = 4133.0;
    let mut werte = Vec::new();
    for u in ClipUeberabtastung::ALLE {
        let mut p = clipper_mit(ClipEinstellung { ueberabtastung: u, eingang_db: 12.0, ..Default::default() });
        let x = sinus(f, 1.0, 48_000 + 4800);
        let y = p.lauf(&x);
        // eine Sekunde, eingeschwungen: 4133 ganze Perioden
        let a = aliasing_dbc(&y[4800..], f);
        werte.push((u, a));
    }
    eprintln!("Aliasing hart, 4133 Hz, +12 dB: {werte:?}");
    let wert = |u: ClipUeberabtastung| werte.iter().find(|w| w.0 == u).unwrap().1;
    assert!(wert(ClipUeberabtastung::Aus) > -40.0, "ohne Überabtastung faltet das Abschneiden hörbar zurück");
    assert!(wert(ClipUeberabtastung::X2) < -45.0);
    assert!(wert(ClipUeberabtastung::X4) < -60.0, "4× (Werkseinstellung): {}", wert(ClipUeberabtastung::X4));
    assert!(wert(ClipUeberabtastung::X8) < -75.0);
    // darüber bleibt, was die Wachstufe beim Absenken der Überschwinger erzeugt (rund −83 dB)
    assert!(wert(ClipUeberabtastung::X32) < -80.0);
    // jede Stufe ist besser als die davor
    for w in werte.windows(2) {
        assert!(w[1].1 < w[0].1 + 1.0, "{:?} ({}) nicht besser als {:?} ({})", w[1].0, w[1].1, w[0].0, w[0].1);
    }
    // weich abgeschnitten ist bei gleicher Stufe sauberer als hart
    let mut p = clipper_mit(ClipEinstellung { eingang_db: 12.0, weichheit: 1.0, ..Default::default() });
    let y = p.lauf(&sinus(f, 1.0, 48_000 + 4800));
    let weich = aliasing_dbc(&y[4800..], f);
    eprintln!("Aliasing weich, 4×: {weich}");
    assert!(weich < wert(ClipUeberabtastung::X4));
}

#[test]
fn latenz_ist_die_laufzeit_eines_impulses() {
    for u in ClipUeberabtastung::ALLE {
        let mut p = clipper(u);
        let mut x = vec![0.0f32; 2048];
        x[100] = 0.5;
        let y = p.lauf(&x);
        let (wo, _) = y.iter().enumerate().fold((0, 0.0f32), |a, (i, v)| if v.abs() > a.1 { (i, v.abs()) } else { a });
        assert_eq!(wo - 100, p.latenz(), "{u:?}: Spitze der Impulsantwort");
        assert_eq!(p.latenz(), osynth_geraete::latenz(&p.modell, SR), "{u:?}: gemeldet wie von außen berechnet");
    }
}

#[test]
fn laufende_instanz_behaelt_ihre_latenz() {
    // Die Überabtastung ändert die Latenz: Eine laufende Instanz nimmt den Wechsel nicht an,
    // die Engine legt eine neue an.
    let mut p = clipper(ClipUeberabtastung::X4);
    let lat = p.latenz();
    p.setzen(cp::UEBERABTASTUNG, ClipUeberabtastung::X16 as u8 as f64);
    let _ = p.lauf(&sinus(1000.0, 0.5, 512));
    assert_eq!(p.latenz(), lat);
    assert_ne!(osynth_geraete::latenz(&p.modell, SR), lat, "von außen gesehen hat sich die Latenz geändert");
    assert!(!param_automatisierbar(EigenArt::Clipper, cp::UEBERABTASTUNG));
    assert!(param_automatisierbar(EigenArt::Clipper, cp::EINGANG));
    // auch nicht über die Automation
    p.inst.parameter_normiert(cp::UEBERABTASTUNG, 0.0);
    let _ = p.lauf(&sinus(1000.0, 0.5, 512));
    assert_eq!(p.latenz(), lat);
}

#[test]
fn pegel_angleichen_nimmt_den_eingang_am_ausgang_weg() {
    let x = sinus(1000.0, 0.05, 9600);
    let mut p = clipper(ClipUeberabtastung::Aus);
    p.setzen(cp::EINGANG, 18.0);
    let ohne = p.lauf(&x);
    assert!((db(amplitude(&ohne[4800..], 1000.0) / 0.05) - 18.0).abs() < 0.01);
    p.setzen(cp::ANGLEICHEN, 1.0);
    let mit = p.lauf(&x);
    assert!(db(amplitude(&mit[4800..], 1000.0) / 0.05).abs() < 0.01, "Leises kommt so laut heraus, wie es hineinging");
    // „Ausgang“ wirkt zusätzlich
    p.setzen(cp::AUSGANG, -6.0);
    let mit = p.lauf(&x);
    assert!((db(amplitude(&mit[4800..], 1000.0) / 0.05) + 6.0).abs() < 0.01);
}

#[test]
fn anzeige_zeigt_abgeschnittene_spitzen_und_die_wahre_spitze() {
    let mut p = clipper(ClipUeberabtastung::X4);
    p.geteilt.anzeige.analyzer_an.store(true, Ordering::Relaxed);
    let geteilt = p.geteilt.clone();
    let az = &geteilt.anzeige.clipper;
    // unter der Decke: nichts abgeschnitten
    let _ = p.inst.prozess(&mut sinus(997.0, 0.5, 9600), &mut sinus(997.0, 0.5, 9600), None);
    assert_eq!(az.abgeschnitten_max_db.tauschen(0.0), 0.0);
    let mut v = [(0.0f32, 0.0f32, 0.0f32); osynth_geraete::LIMITER_VERLAUF_N];
    az.verlauf.lesen(&mut v);
    let letzter = v[osynth_geraete::LIMITER_VERLAUF_N - 1];
    assert!((letzter.0 - 0.5).abs() < 0.01 && (letzter.1 - 0.5).abs() < 0.01 && letzter.2 == 0.0, "{letzter:?}");
    assert!((az.tp_db.tauschen(-200.0) as f64 - db(0.5)).abs() < 0.1);
    // 6 dB in die Decke geschoben: 6 dB abgeschnitten
    p.setzen(cp::EINGANG, 6.0);
    let mut l = sinus(997.0, 1.0, 9600);
    let mut r = l.clone();
    p.inst.prozess(&mut l, &mut r, None);
    let ab = az.abgeschnitten_max_db.tauschen(0.0) as f64;
    assert!((ab - 6.02).abs() < 0.1, "abgeschnitten {ab} dB");
    az.verlauf.lesen(&mut v);
    let letzter = v[osynth_geraete::LIMITER_VERLAUF_N - 1];
    assert!((letzter.0 as f64 - 1.995).abs() < 0.02 && (letzter.1 - 1.0).abs() < 0.01 && (letzter.2 as f64 - 6.02).abs() < 0.1, "{letzter:?}");
    assert_eq!(az.decke.lesen(), 1.0);
    // wahre Spitze: wie die Gegenprobe nach BS.1770-4 Anhang 2 über dasselbe Stück
    let tp = az.tp_db.tauschen(-200.0) as f64;
    let soll = db(wahre_spitze_anhang2(&l[2400..]));
    assert!((tp - soll).abs() < 0.15, "wahre Spitze {tp} dBTP, Gegenprobe {soll}");
    assert!(tp > -0.01, "die wahre Spitze eines abgeschnittenen Tons liegt nicht unter der Decke ({tp})");
    // ohne Überabtastung und ohne offenes Fenster wird die wahre Spitze nicht gerechnet
    let mut p = clipper(ClipUeberabtastung::Aus);
    let _ = p.lauf(&sinus(997.0, 1.0, 4800));
    assert_eq!(p.geteilt.anzeige.clipper.tp_db.tauschen(-200.0), -200.0);
    p.geteilt.anzeige.analyzer_an.store(true, Ordering::Relaxed);
    let y = p.lauf(&sinus(997.0, 1.6, 4800));
    let tp = p.geteilt.anzeige.clipper.tp_db.tauschen(-200.0) as f64;
    assert!((tp - db(wahre_spitze_anhang2(&y))).abs() < 0.15, "ohne Überabtastung: wahre Spitze {tp} dBTP");
    assert!(tp > 0.05, "ein hart abgeschnittener Ton liegt zwischen den Samples über der Decke ({tp} dBTP)");
}

#[test]
fn fahrten_knacken_nicht() {
    // Weichheit, Decke und Eingang fahren unter einem lauten tiefen Ton: Der Ausgang macht
    // keinen Sprung, der größer ist als der des Tons selbst zulässt
    for u in [ClipUeberabtastung::Aus, ClipUeberabtastung::X4] {
        let mut p = clipper(u);
        p.block = 64;
        let x = sinus(55.0, 1.5, 48_000);
        let mut y = Vec::new();
        for (b, stueck) in x.chunks(480).enumerate() {
            match b % 4 {
                0 => p.setzen(cp::WEICHHEIT, if (b / 4) % 2 == 0 { 1.0 } else { 0.0 }),
                1 => p.setzen(cp::DECKE, if (b / 4) % 2 == 0 { -6.0 } else { 0.0 }),
                2 => p.setzen(cp::EINGANG, if (b / 4) % 2 == 0 { 9.0 } else { -3.0 }),
                _ => {}
            }
            y.extend(p.lauf(stueck));
        }
        let mut max = 0.0f32;
        for w in y.windows(2) {
            max = max.max((w[1] - w[0]).abs());
        }
        // der Ton selbst steigt je Sample um höchstens 1,5 · 2π · 55 / 48000 · 2,8 (Eingang +9 dB) = 0,03
        assert!(max < 0.06, "{u:?}: Sprung {max}");
        assert!(y.iter().all(|v| v.is_finite()));
    }
}
