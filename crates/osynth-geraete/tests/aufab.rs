//! Dreiband-Kompressor auf- und abwärts (OSY-110): Summe der Bänder bei Tiefe 0, Kennlinie je
//! Band, Zeit, Bandpegel, Anzeige.
mod klein_hilfe;

use klein_hilfe::*;
use osynth_geraete::aufab::{AUF_MAX_DB, BAENDER};
use osynth_modell::aufab_param as ap;
use osynth_modell::*;

fn geraet(tiefe: f64) -> Pruefling {
    Pruefling::neu(EigenGeraet::AufAb(AufAbEinstellung { tiefe, ..Default::default() }))
}

/// Gewichte der drei Bänder bei `f` Hz: zwei Linkwitz-Riley-Kanten mit 24 dB/Okt hintereinander
/// (Tiefpass `1 / (1 + (f/fc)⁴)`, Hochpass der Rest), alle in Phase. Die Filter sind digital
/// (bilinear, an der Eckfrequenz vorverzerrt): Das Verhältnis der Frequenzen ist das ihrer
/// Tangens.
fn gewichte(f: f64) -> [f64; 3] {
    let t = |hz: f64| (std::f64::consts::PI * hz / SR).tan();
    let tief = |fc: f64| 1.0 / (1.0 + (t(f) / t(fc)).powi(4));
    let (t1, t2) = (tief(AUFAB_TRENNUNG_HZ[0]), tief(AUFAB_TRENNUNG_HZ[1]));
    [t1, (1.0 - t1) * t2, (1.0 - t1) * (1.0 - t2)]
}

/// Was das ganze Gerät aus einem stehenden Ton macht: je Band Gewicht mal Pegeländerung des
/// Bands beim Pegel, den das Band sieht, alles in Phase summiert. In dB bezogen auf den Eingang.
fn soll_db(f: f64, pegel_db: f64, e: &AufAbEinstellung) -> f64 {
    let mut summe = 0.0;
    for (b, w) in gewichte(f).iter().enumerate() {
        let im_band = pegel_db + e.eingang_db + db(*w);
        let band = e.band(b);
        let g = BAENDER[b].kennlinie_db(im_band, e.tiefe, band.auf, band.ab) + band.pegel_db;
        summe += w * 10f64.powf(g / 20.0);
    }
    db(summe) + e.eingang_db + e.ausgang_db
}

/// Pegeländerung eines stehenden Tons am Gerät, eingeschwungen, in dB.
fn gemessen_db(p: &mut Pruefling, f: f64, pegel_db: f64) -> f64 {
    let amp = 10f64.powf(pegel_db / 20.0);
    // ganze Perioden im Messstück
    let n = 24_000;
    let y = p.lauf(&sinus(f, amp, 96_000 + n));
    db(amplitude(&y[96_000..], f) / amp)
}

#[test]
fn tiefe_null_ist_im_betrag_neutral() {
    let mut p = geraet(0.0);
    assert_eq!(p.latenz(), 0, "keine Latenz");
    let mut max = 0.0f64;
    for f in [30.0, 60.0, 88.0, 120.0, 500.0, 1000.0, 2500.0, 4000.0, 10_000.0, 18_000.0] {
        let d = gemessen_db(&mut p, f, -12.0);
        max = max.max(d.abs());
        assert!(d.abs() < 0.01, "Summe der Bänder bei {f} Hz: {d} dB");
    }
    eprintln!("Summe der Bänder bei Tiefe 0: größte Abweichung {max:.5} dB");
    // auch bei jedem Pegel: Ohne Tiefe wird nichts geregelt
    for pegel in [-70.0, -40.0, 0.0] {
        assert!(gemessen_db(&mut p, 500.0, pegel).abs() < 0.01);
    }
}

/// Kennlinie je Band am ganzen Gerät, gegen die Rechnung aus Bandgewichten und Kennlinien.
#[test]
fn kennlinie_je_band_am_geraet() {
    let e = AufAbEinstellung { tiefe: 1.0, ..Default::default() };
    for (b, f) in [(0usize, 40.0), (1, 500.0), (2, 9000.0)] {
        let mut zeile = Vec::new();
        for pegel in [-70.0, -60.0, -50.0, -42.0, -36.0, -30.0, -20.0, -10.0, 0.0] {
            let mut p = Pruefling::neu(EigenGeraet::AufAb(e.clone()));
            let ist = gemessen_db(&mut p, f, pegel);
            let soll = soll_db(f, pegel, &e);
            zeile.push(format!("{pegel:.0}: {ist:+.2} (soll {soll:+.2})"));
            assert!((ist - soll).abs() < 0.25, "{} bei {f} Hz, {pegel} dBFS: {ist:.3} dB statt {soll:.3} dB", AUFAB_BAND_NAMEN[b]);
        }
        eprintln!("{} ({f} Hz): {}", AUFAB_BAND_NAMEN[b], zeile.join(", "));
    }
    // Leises wird angehoben, Lautes abgesenkt: unter dem Strich landet alles nah beieinander
    let mut p = Pruefling::neu(EigenGeraet::AufAb(e.clone()));
    let leise = -60.0 + gemessen_db(&mut p, 500.0, -60.0);
    let mut p = Pruefling::neu(EigenGeraet::AufAb(e));
    let laut = gemessen_db(&mut p, 500.0, 0.0);
    assert!(laut - leise < 25.0, "60 dB Unterschied am Eingang werden zu {} dB", laut - leise);
}

#[test]
fn tiefe_skaliert_die_wirkung_in_db() {
    let voll = soll_db(500.0, -60.0, &AufAbEinstellung { tiefe: 1.0, ..Default::default() });
    for tiefe in [0.25, 0.5, 1.0] {
        let e = AufAbEinstellung { tiefe, ..Default::default() };
        let mut p = Pruefling::neu(EigenGeraet::AufAb(e.clone()));
        let ist = gemessen_db(&mut p, 500.0, -60.0);
        assert!((ist - soll_db(500.0, -60.0, &e)).abs() < 0.25);
        // mitten im Band, weit weg von den Kanten: die Wirkung ist die Tiefe mal die volle
        assert!((ist - tiefe * voll).abs() < 0.4, "Tiefe {tiefe}: {ist} dB, voll {voll} dB");
    }
}

#[test]
fn auf_und_ab_wirken_getrennt_je_band() {
    // Mitten ohne Aufwärts: Leises bekommt nur noch den Bandpegel der Voreinstellung
    let mut e = AufAbEinstellung { tiefe: 1.0, ..Default::default() };
    e.mitten.auf = 0.0;
    let mut p = Pruefling::neu(EigenGeraet::AufAb(e.clone()));
    let leise = gemessen_db(&mut p, 500.0, -60.0);
    assert!((leise - soll_db(500.0, -60.0, &e)).abs() < 0.25);
    // (was daneben in Tiefen und Höhen durchsickert, wird dort weiter angehoben)
    let mit = soll_db(500.0, -60.0, &AufAbEinstellung { tiefe: 1.0, ..Default::default() });
    assert!(leise < mit - 10.0 && leise > BAENDER[1].pegel_db - 0.1, "ohne Aufwärts: {leise} dB, mit {mit} dB");
    // Mitten ohne Abwärts: Lautes bleibt laut
    let mut e = AufAbEinstellung { tiefe: 1.0, ..Default::default() };
    e.mitten.ab = 0.0;
    let mut p = Pruefling::neu(EigenGeraet::AufAb(e.clone()));
    let laut = gemessen_db(&mut p, 500.0, -6.0);
    assert!((laut - soll_db(500.0, -6.0, &e)).abs() < 0.25);
    assert!(laut > BAENDER[1].pegel_db - 0.5, "ohne Abwärts: {laut} dB");
    // die anderen Bänder merken davon nichts
    let voll = AufAbEinstellung { tiefe: 1.0, ..Default::default() };
    let mut p = Pruefling::neu(EigenGeraet::AufAb(e));
    let hoehen = gemessen_db(&mut p, 9000.0, -6.0);
    assert!((hoehen - soll_db(9000.0, -6.0, &voll)).abs() < 0.25);
}

#[test]
fn bandpegel_wirkt_unabhaengig_von_der_tiefe() {
    let mut e = AufAbEinstellung { tiefe: 0.0, ..Default::default() };
    e.mitten.pegel_db = 6.0;
    e.hoehen.pegel_db = -12.0;
    let mut p = Pruefling::neu(EigenGeraet::AufAb(e.clone()));
    assert!((gemessen_db(&mut p, 500.0, -20.0) - 6.0).abs() < 0.05);
    assert!((gemessen_db(&mut p, 12_000.0, -20.0) + 12.0).abs() < 0.05);
    assert!(gemessen_db(&mut p, 30.0, -20.0).abs() < 0.2);
    // Eingang und Ausgang
    let e = AufAbEinstellung { tiefe: 0.0, eingang_db: 4.0, ausgang_db: -10.0, ..Default::default() };
    let mut p = Pruefling::neu(EigenGeraet::AufAb(e));
    assert!((gemessen_db(&mut p, 1000.0, -20.0) + 6.0).abs() < 0.02);
}

/// Der Eingang schiebt das Signal gegen die festen Schwellen: wie eine Schwelle für alles.
#[test]
fn eingang_schiebt_gegen_die_schwellen() {
    let e = AufAbEinstellung { tiefe: 1.0, eingang_db: 12.0, ..Default::default() };
    let mut p = Pruefling::neu(EigenGeraet::AufAb(e.clone()));
    let ist = gemessen_db(&mut p, 500.0, -36.0);
    assert!((ist - soll_db(500.0, -36.0, &e)).abs() < 0.25);
    // −36 dBFS + 12 dB = −24 dBFS im Band: 6,2 dB über der oberen Schwelle, wird abgesenkt
    let ohne = soll_db(500.0, -36.0, &AufAbEinstellung { tiefe: 1.0, ..Default::default() });
    assert!(ist < ohne + 12.0 - 5.0, "mit Eingang {ist} dB, ohne {ohne} dB");
}

/// Zeit streckt Attack und Release. Gemessen am Pegelsprung eines Tons im Mittenband: Zeit,
/// bis die Absenkung 63 % ihres Wegs zurückgelegt hat.
#[test]
fn zeit_streckt_attack_und_release() {
    let f = 1000.0;
    let mut t63 = Vec::new();
    for zeit in [0.5, 1.0, 2.0, 4.0] {
        let mut p = Pruefling::neu(EigenGeraet::AufAb(AufAbEinstellung { tiefe: 1.0, zeit, ..Default::default() }));
        // 1 s bei −36 dBFS (zwischen den Schwellen), dann Sprung auf −6 dBFS
        let leise = sinus(f, 10f64.powf(-36.0 / 20.0), 48_000);
        let laut = sinus(f, 10f64.powf(-6.0 / 20.0), 48_000);
        let _ = p.lauf(&leise);
        let y = p.lauf(&laut);
        // Verstärkung über die Zeit in Stücken von 1 ms (eine Periode von 1 kHz)
        let g: Vec<f64> = y.chunks(48).zip(laut.chunks(48)).map(|(a, b)| db(amplitude(a, f) / amplitude(b, f))).collect();
        let (anfang, ende) = (g[0], g[g.len() - 1]);
        let ziel = anfang + 0.63 * (ende - anfang);
        let wo = g.iter().position(|v| *v <= ziel).unwrap();
        t63.push(wo as f64);
        assert!(ende < anfang - 15.0, "Zeit {zeit}: Absenkung von {anfang} auf {ende} dB");
    }
    eprintln!("Zeit 50 / 100 / 200 / 400 %: 63 % der Absenkung nach {t63:?} ms");
    for i in 1..t63.len() {
        let verhaeltnis = t63[i] / t63[i - 1];
        assert!((1.5..2.6).contains(&verhaeltnis), "doppelte Zeit, etwa doppelt so lang: {t63:?}");
    }
}

#[test]
fn stehender_ton_klirrt_auch_bei_kurzer_zeit_nicht() {
    // kürzeste Zeit (10 %): Attack 2,2 ms im Mittenband. Die Hüllkurve eines stehenden Tons ist
    // glatt, die Regelung moduliert ihn nicht.
    for (f, pegel) in [(100.0, -12.0), (500.0, -12.0), (500.0, -60.0), (6000.0, -12.0)] {
        let mut p = Pruefling::neu(EigenGeraet::AufAb(AufAbEinstellung { tiefe: 1.0, zeit: 0.1, ..Default::default() }));
        let amp = 10f64.powf(pegel / 20.0);
        let y = p.lauf(&sinus(f, amp, 96_000 + 48_000));
        let klirr = thd_db(&y[96_000..], f);
        eprintln!("Zeit 10 %, {f} Hz bei {pegel} dBFS: Klirr {klirr:.1} dB");
        assert!(klirr < -70.0, "{f} Hz bei {pegel} dBFS: Klirr {klirr} dB");
    }
}

#[test]
fn anzeige_je_band() {
    let mut p = geraet(1.0);
    // lauter Ton in den Mitten: Mitten werden abgesenkt, Höhen und Tiefen sehen nur den Rest
    let _ = p.lauf(&sinus(500.0, 0.5, 96_000));
    let az = &p.geteilt.anzeige.aufab;
    let mitten = &az.band[1];
    assert!((mitten.pegel_db.lesen() as f64 - db(0.5)).abs() < 0.2, "Pegel am Detektor {}", mitten.pegel_db.lesen());
    let soll = BAENDER[1].abwaerts_db(db(0.5));
    assert!((mitten.gain_db.lesen() as f64 - soll).abs() < 0.2, "Absenkung {} dB, soll {soll}", mitten.gain_db.lesen());
    assert!((mitten.gain_min_db.tauschen(0.0) as f64 - soll).abs() < 0.3);
    assert_eq!(mitten.gain_min_db.lesen(), 0.0);
    // die Höhen sehen den Ton 56 dB leiser und heben an
    let hoehen = &az.band[2];
    assert!(hoehen.gain_db.lesen() > 5.0 && hoehen.gain_db.lesen() as f64 <= AUF_MAX_DB, "Höhen {} dB", hoehen.gain_db.lesen());
    assert!(hoehen.gain_max_db.tauschen(0.0) > 5.0);
    // Tiefe 0: keine Regelung in der Anzeige
    let mut p = geraet(0.0);
    let _ = p.lauf(&sinus(500.0, 0.5, 24_000));
    for b in &p.geteilt.anzeige.aufab.band {
        assert_eq!(b.gain_db.lesen(), 0.0);
    }
}

#[test]
fn stille_bleibt_stille() {
    let mut p = geraet(1.0);
    let y = p.lauf(&vec![0.0f32; 24_000]);
    assert!(y.iter().all(|v| *v == 0.0));
    // danach ein Ton: endlich und da
    let y = p.lauf(&sinus(1000.0, 0.1, 4800));
    assert!(y.iter().all(|v| v.is_finite()) && spitze(&y) > 0.05);
}

#[test]
fn regler_gleiten_ohne_sprung() {
    let x = sinus(200.0, 0.2, 48_000);
    let mut p = geraet(0.5);
    p.block = 64;
    let mut y = Vec::new();
    for (b, stueck) in x.chunks(480).enumerate() {
        let hin = (b / 5) % 2 == 0;
        match b % 5 {
            0 => p.setzen(ap::TIEFE, if hin { 1.0 } else { 0.0 }),
            1 => p.setzen(ap::band(1, ap::PEGEL), if hin { 6.0 } else { -6.0 }),
            2 => p.setzen(ap::band(1, ap::AB), if hin { 0.0 } else { 1.0 }),
            3 => p.setzen(ap::AUSGANG, if hin { -6.0 } else { 0.0 }),
            _ => p.setzen(ap::ZEIT, if hin { 0.1 } else { 10.0 }),
        }
        y.extend(p.lauf(stueck));
    }
    let mut max = 0.0f32;
    let spitze = spitze(&y) as f32;
    for w in y.windows(2) {
        max = max.max((w[1] - w[0]).abs());
    }
    // ein Ton von 200 Hz ändert sich je Sample um höchstens 2π · 200 / 48000 = 2,6 % seiner Spitze
    assert!(max < spitze * 0.06, "Sprung {max} bei Spitze {spitze}");
}
