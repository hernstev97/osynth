//! Transient-Shaper (OSY-109): Anschlag, Ausklang, Pegelunabhängigkeit, Verzerrung, Latenz.
mod klein_hilfe;

use klein_hilfe::*;
use osynth_geraete::transient::latenz_samples;
use osynth_modell::transient_param as tp;
use osynth_modell::*;

fn shaper(attack: f64, sustain: f64) -> Pruefling {
    Pruefling::neu(EigenGeraet::Transient(TransientEinstellung { attack, sustain, ..Default::default() }))
}

/// Schläge: Ton von 220 Hz, der alle `abstand` Samples hart einsetzt und mit `tau_s` abklingt.
fn schlaege(amp: f64, abstand: usize, tau_s: f64, n: usize) -> Vec<f32> {
    let w = std::f64::consts::TAU * 220.0 / SR;
    (0..n)
        .map(|i| {
            let t = (i % abstand) as f64;
            (amp * (-t / (tau_s * SR)).exp() * (w * t + 0.5).sin()) as f32
        })
        .collect()
}

/// Pegeländerung in dB je Sample: Ausgang gegen den um die Latenz verzögerten Eingang, über
/// kurze Stücke gemittelt (Effektivwert über `fenster` Samples).
fn pegelaenderung(x: &[f32], y: &[f32], lat: usize, von: usize, fenster: usize) -> f64 {
    let ein = leistung(&x[von..von + fenster]);
    let aus = leistung(&y[von + lat..von + lat + fenster]);
    10.0 * (aus / ein.max(1.0e-30)).log10()
}

#[test]
fn ohne_regler_ist_es_eine_verzoegerte_kopie() {
    let mut p = shaper(0.0, 0.0);
    let lat = p.latenz();
    assert_eq!(lat, 72);
    assert_eq!(lat, osynth_geraete::latenz(&p.modell, SR));
    let x = schlaege(0.8, 12_000, 0.05, 48_000);
    let (l, r) = p.lauf_stereo(&x, &x.iter().map(|v| -0.5 * v).collect::<Vec<_>>());
    for i in 0..x.len() - lat {
        assert_eq!(l[i + lat], x[i], "links bei {i}: bitgenau der Eingang, {lat} Samples später");
        assert_eq!(r[i + lat], -0.5 * x[i]);
    }
    assert!(l[..lat].iter().all(|v| *v == 0.0));
}

#[test]
fn eingeschwungener_ton_bleibt_unberuehrt_und_klirrt_nicht() {
    // volle Regler in alle Richtungen: Ein stehender Ton hat keinen Anschlag und keinen
    // Ausklang, also ändert sich nichts, und es entsteht kein Klirr
    for (a, s) in [(1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        for f in [30.0, 40.0, 50.0, 100.0, 1000.0, 5000.0] {
            let mut p = shaper(a, s);
            let lat = p.latenz();
            let n = 48_000;
            let x = sinus(f, 0.5, 2 * n + lat);
            let y = p.lauf(&x);
            let stueck = &y[n + lat..2 * n + lat];
            let pegel = db(amplitude(stueck, f) / 0.5);
            let klirr = thd_db(stueck, f);
            eprintln!("Anschlag {a}, Ausklang {s}, {f} Hz: Pegel {pegel:+.4} dB, Klirr {klirr:.1} dB");
            // der Klirr ist der eines 32-Bit-Gleitkomma-Signals: Der Ton ist bitgenau der Eingang
            assert!(pegel.abs() < 0.001, "Anschlag {a}, Ausklang {s}, {f} Hz: Pegel {pegel} dB");
            assert!(klirr < -140.0, "Anschlag {a}, Ausklang {s}, {f} Hz: Klirr {klirr} dB");
        }
    }
}

#[test]
fn anschlag_hebt_und_senkt_den_einsatz() {
    let x = schlaege(0.5, 24_000, 0.08, 96_000);
    let lat = latenz_samples(SR);
    // der dritte Schlag (eingeschwungen): die ersten 5 ms und ein Stück 150 ms später
    let einsatz = 48_000;
    let mut werte = Vec::new();
    for a in [1.0, 0.5, -0.5, -1.0] {
        let mut p = shaper(a, 0.0);
        let y = p.lauf(&x);
        let vorn = pegelaenderung(&x, &y, lat, einsatz, 240);
        let hinten = pegelaenderung(&x, &y, lat, einsatz + 7200, 960);
        eprintln!("Anschlag {a}: erste 5 ms {vorn:+.2} dB, nach 150 ms {hinten:+.2} dB");
        werte.push((a, vorn, hinten));
        assert!(hinten.abs() < 0.3, "Anschlag {a}: der Ausklang bleibt unberührt ({hinten} dB)");
    }
    let vorn = |a: f64| werte.iter().find(|w| w.0 == a).unwrap().1;
    assert!(vorn(1.0) > 9.0 && vorn(1.0) <= TRANSIENT_ATTACK_MAX_DB + 0.1, "+100 %: {} dB", vorn(1.0));
    assert!(vorn(-1.0) < -9.0 && vorn(-1.0) >= -TRANSIENT_ATTACK_MAX_DB - 0.1, "−100 %: {} dB", vorn(-1.0));
    // halbe Regler: die halbe Wirkung in dB
    assert!((vorn(0.5) - 0.5 * vorn(1.0)).abs() < 0.3);
    assert!((vorn(-0.5) - 0.5 * vorn(-1.0)).abs() < 0.3);
    // dank Vorausschau schon am allerersten Sample des Schlags da (erste 0,5 ms)
    let mut p = shaper(1.0, 0.0);
    let y = p.lauf(&x);
    let erste = pegelaenderung(&x, &y, lat, einsatz, 24);
    assert!(erste > 9.0, "die Anhebung steht schon beim Einsatz: {erste} dB");
}

#[test]
fn ausklang_verlaengert_und_verkuerzt() {
    // Schlag mit 80 ms Abklingzeit, alle 0,5 s
    let x = schlaege(0.5, 24_000, 0.08, 96_000);
    let lat = latenz_samples(SR);
    let einsatz = 48_000;
    let mut werte = Vec::new();
    for s in [1.0, -1.0] {
        let mut p = shaper(0.0, s);
        let y = p.lauf(&x);
        let vorn = pegelaenderung(&x, &y, lat, einsatz, 240);
        let nach_100 = pegelaenderung(&x, &y, lat, einsatz + 4800, 480);
        let nach_250 = pegelaenderung(&x, &y, lat, einsatz + 12_000, 480);
        eprintln!("Ausklang {s}: Einsatz {vorn:+.2} dB, nach 100 ms {nach_100:+.2} dB, nach 250 ms {nach_250:+.2} dB");
        assert!(vorn.abs() < 0.5, "Ausklang {s}: der Einsatz bleibt unberührt ({vorn} dB)");
        werte.push((s, nach_100, nach_250));
    }
    // +100 %: je länger es klingt, desto mehr wird angehoben; −100 % spiegelt das
    assert!(werte[0].1 > 4.0 && werte[0].2 > werte[0].1 + 3.0, "{:?}", werte[0]);
    assert!(werte[1].1 < -4.0 && werte[1].2 < werte[1].1 - 3.0, "{:?}", werte[1]);
    assert!(werte[0].2 <= TRANSIENT_SUSTAIN_MAX_DB + 0.1 && werte[1].2 >= -TRANSIENT_SUSTAIN_MAX_DB - 0.1);
    assert!((werte[0].1 + werte[1].1).abs() < 0.5 && (werte[0].2 + werte[1].2).abs() < 1.0, "auf und ab spiegeln sich: {werte:?}");
}

#[test]
fn die_wirkung_haengt_nicht_am_pegel() {
    let lat = latenz_samples(SR);
    let einsatz = 48_000;
    let mut vorn = Vec::new();
    let mut hinten = Vec::new();
    for amp in [1.0, 0.25, 0.03] {
        let x = schlaege(amp, 24_000, 0.08, 96_000);
        let mut p = shaper(0.7, -0.7);
        let y = p.lauf(&x);
        vorn.push(pegelaenderung(&x, &y, lat, einsatz, 240));
        hinten.push(pegelaenderung(&x, &y, lat, einsatz + 6000, 480));
    }
    eprintln!("0 / −12 / −30 dBFS: Einsatz {vorn:?}, Ausklang {hinten:?}");
    for i in 1..3 {
        assert!((vorn[i] - vorn[0]).abs() < 0.5, "Einsatz bei verschiedenen Pegeln: {vorn:?}");
        assert!((hinten[i] - hinten[0]).abs() < 0.5, "Ausklang bei verschiedenen Pegeln: {hinten:?}");
    }
    assert!(vorn[0] > 5.0 && hinten[0] < -3.0);
}

#[test]
fn mix_und_ausgang() {
    let x = schlaege(0.5, 24_000, 0.08, 72_000);
    let lat = latenz_samples(SR);
    // Mix 0: nur das Original, bitgenau verzögert, auch mit vollen Reglern
    let mut p = Pruefling::neu(EigenGeraet::Transient(TransientEinstellung { attack: 1.0, sustain: 1.0, ausgang_db: 0.0, mix: 0.0 }));
    let y = p.lauf(&x);
    for i in 0..x.len() - lat {
        assert_eq!(y[i + lat], x[i]);
    }
    // Mix 50 %: die Mitte zwischen Original und bearbeitet, Sample für Sample
    let voll = shaper(1.0, 0.0).lauf(&x);
    let halb = Pruefling::neu(EigenGeraet::Transient(TransientEinstellung { attack: 1.0, sustain: 0.0, ausgang_db: 0.0, mix: 0.5 })).lauf(&x);
    for i in lat..x.len() {
        let soll = 0.5 * (voll[i] as f64 + x[i - lat] as f64);
        assert!((halb[i] as f64 - soll).abs() < 2.0e-6, "bei {i}: {} statt {soll}", halb[i]);
    }
    // Ausgang: −6 dB auf alles
    let leise = Pruefling::neu(EigenGeraet::Transient(TransientEinstellung { attack: 1.0, sustain: 0.0, ausgang_db: -6.0, mix: 1.0 })).lauf(&x);
    let f = 10f64.powf(-6.0 / 20.0);
    for i in lat..x.len() {
        assert!((leise[i] as f64 - voll[i] as f64 * f).abs() < 2.0e-6);
    }
}

#[test]
fn anzeige_zeigt_die_pegelaenderung_ueber_die_zeit() {
    let x = schlaege(0.5, 12_000, 0.05, 48_000);
    let mut p = shaper(1.0, -1.0);
    let _ = p.lauf(&x);
    let az = &p.geteilt.anzeige.transient;
    let mut v = [(0.0f32, 0.0f32, 0.0f32); osynth_geraete::LIMITER_VERLAUF_N];
    az.verlauf.lesen(&mut v);
    // 1 s bei 60 Punkten je Sekunde
    let gefuellt: Vec<_> = v.iter().filter(|p| p.0 > 0.0 || p.1 > 0.0).collect();
    assert!(gefuellt.len() >= 55 && gefuellt.len() <= 61, "{} Punkte", gefuellt.len());
    let max = v.iter().fold(0.0f32, |a, p| a.max(p.2));
    let min = v.iter().fold(0.0f32, |a, p| a.min(p.2));
    assert!(max > 6.0 && min < -6.0, "Anhebung am Einsatz {max} dB, Absenkung im Ausklang {min} dB");
    assert!((az.gain_max_db.tauschen(0.0) - max).abs() < 0.01 && (az.gain_min_db.tauschen(0.0) - min).abs() < 0.01);
    assert_eq!(az.gain_max_db.lesen(), 0.0);
    // die Spitzen im Verlauf: Eingang 0,5, Ausgang am Einsatz höher
    assert!(v.iter().any(|p| (p.0 - 0.5).abs() < 0.05));
    assert!(v.iter().any(|p| p.1 > 1.0));
}

#[test]
fn stille_bleibt_stille_und_leises_rauschen_wird_nicht_hochgezogen() {
    let mut p = shaper(1.0, 1.0);
    let y = p.lauf(&vec![0.0f32; 9600]);
    assert!(y.iter().all(|v| *v == 0.0));
    // Rauschen bei −110 dBFS (unter dem Boden von −90 dBFS): praktisch unverändert
    let mut z = 7u64;
    let x: Vec<f32> = (0..48_000)
        .map(|_| {
            z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (((z >> 33) as f64 / (1u64 << 31) as f64) - 0.5) as f32 * 6.0e-6
        })
        .collect();
    let y = p.lauf(&x);
    let lat = p.latenz();
    let d = 10.0 * (leistung(&y[24_000 + lat..]) / leistung(&x[24_000..x.len() - lat])).log10();
    assert!(d.abs() < 1.5, "Rauschen unter dem Boden: {d} dB");
}

#[test]
fn regler_gleiten_ohne_sprung() {
    let x = sinus(80.0, 0.5, 48_000);
    let mut p = shaper(0.0, 0.0);
    p.block = 64;
    let mut y = Vec::new();
    for (b, stueck) in x.chunks(480).enumerate() {
        match b % 4 {
            0 => p.setzen(tp::ATTACK, if (b / 4) % 2 == 0 { 1.0 } else { -1.0 }),
            1 => p.setzen(tp::SUSTAIN, if (b / 4) % 2 == 0 { -1.0 } else { 1.0 }),
            2 => p.setzen(tp::AUSGANG, if (b / 4) % 2 == 0 { 6.0 } else { -6.0 }),
            _ => p.setzen(tp::MIX, if (b / 4) % 2 == 0 { 0.3 } else { 1.0 }),
        }
        y.extend(p.lauf(stueck));
    }
    let mut max = 0.0f32;
    for w in y.windows(2) {
        max = max.max((w[1] - w[0]).abs());
    }
    // der Ton selbst steigt je Sample um höchstens 0,5 · 2π · 80 / 48000 · 2 (Ausgang +6 dB) = 0,0105
    assert!(max < 0.03, "Sprung {max}");
}
