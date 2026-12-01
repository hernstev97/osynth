//! Obertöne, THD und Aliasing (Verfahren 3) gegen statische Verzerrer mit geschlossener Formel:
//! y = x − x³/3 und harter Clip. Die Sollwerte stehen im Verfahren, Abschnitt „Sollwerte“.
use osynth_messplatz::analyse::auswerten;
use osynth_messplatz::aufnahme::Plan;
use osynth_messplatz::ergebnis::{Ergebnis, Harmonische, Ton};
use osynth_messplatz::kandidat::FnKandidat;
use osynth_messplatz::messung::{aufnehmen, plan_ton, plan_ton_frei};
use osynth_messplatz::{db, wickeln};
use std::collections::VecDeque;
use std::f64::consts::PI;

type Geraet = Box<dyn FnMut(&mut [f32], &mut [f32])>;

/// Statische Kennlinie in 64 Bit, davor eine Verzögerung um `latenz` Samples (auch gemeldet).
fn verzerrer(fs: u32, latenz: usize, kennlinie: impl Fn(f64) -> f64 + Clone + 'static) -> FnKandidat<Geraet> {
    FnKandidat::neu(
        fs,
        512,
        latenz as u32,
        Box::new(move || {
            let kennlinie = kennlinie.clone();
            let mut speicher = [VecDeque::from(vec![0.0f32; latenz]), VecDeque::from(vec![0.0f32; latenz])];
            Box::new(move |l: &mut [f32], r: &mut [f32]| {
                for (kanal, puffer) in [l, r].into_iter().enumerate() {
                    for v in puffer.iter_mut() {
                        speicher[kanal].push_back(*v);
                        let x = speicher[kanal].pop_front().unwrap() as f64;
                        *v = kennlinie(x) as f32;
                    }
                }
            }) as Geraet
        }),
    )
}

fn kubik(x: f64) -> f64 {
    x - x * x * x / 3.0
}

fn harmonische(kandidat: &mut FnKandidat<Geraet>, plan: Plan) -> Harmonische {
    let aufnahme = aufnehmen(kandidat, "test", plan, None).unwrap();
    match auswerten(&aufnahme).unwrap() {
        Ergebnis::Harmonische(h) => h,
        anderes => panic!("Harmonische erwartet, bekommen: {}", anderes.art()),
    }
}

#[test]
fn durchleitung_hat_keine_obertoene() {
    let fs = 48000;
    let h = harmonische(&mut verzerrer(fs, 0, |x| x), plan_ton(fs, &[997.0], &[0.0, -20.0, -40.0, -60.0]));
    assert_eq!(h.fenster, 65536);
    assert_eq!(h.rechts_abweichung_dbfs, -400.0);
    for t in &h.toene {
        println!(
            "MESSWERT Durchleitung {:.0} Hz bei {:.0} dBFS: Verstärkung {:e} dB, Phase {:e} °, THD {:.1} dB, THD+N {:.1} dB, höchste Spitze {:.1} dBFS",
            t.frequenz_hz, t.pegel_ein_dbfs, t.verstaerkung_db, t.grundton_phase_grad, t.thd_db, t.thd_n_db, t.spitzen[0].pegel_dbfs
        );
        assert_eq!(t.bin, 1361);
        assert_eq!(t.frequenz_hz, 1361.0 * 48000.0 / 65536.0);
        assert!(t.verstaerkung_db.abs() <= 1e-6, "{}", t.verstaerkung_db);
        assert!(t.grundton_phase_grad.abs() <= 1e-6, "{}", t.grundton_phase_grad);
        assert!(t.thd_n_db <= -150.0, "THD+N {}", t.thd_n_db);
        assert!(t.thd_db <= t.thd_n_db && t.rest_db <= t.thd_n_db && t.alias_db <= t.rest_db);
        assert_eq!(t.spitzen.len(), 8);
        assert!(t.spitzen.windows(2).all(|w| w[0].pegel_dbfs >= w[1].pegel_dbfs));
        // Obertöne: alle Ordnungen mit h · k0 < M/2
        assert_eq!(t.harmonische.len(), 32768 / 1361 - 1);
        assert_eq!(t.harmonische[0].ordnung, 2);
        assert_eq!(t.harmonische[0].frequenz_hz, 2.0 * t.frequenz_hz);
    }
}

#[test]
fn kubik_grundton_und_dritter_oberton() {
    let (mut grund_max, mut dritter_max, mut thd_max, mut fremd_max, mut rest_max) = (0.0f64, 0.0f64, 0.0f64, -400.0f64, -400.0f64);
    for fs in [44100u32, 48000, 96000] {
        let pegel = [0.0, -6.0, -20.0];
        let h = harmonische(&mut verzerrer(fs, 0, kubik), plan_ton(fs, &[100.0, 1000.0, 5000.0], &pegel));
        assert_eq!(h.toene.len(), 9);
        for (i, t) in h.toene.iter().enumerate() {
            let a = 10f64.powf(pegel[i % 3] / 20.0);
            let grund = a - a * a * a / 4.0;
            let dritter = a * a * a / 12.0;
            assert_eq!(t.pegel_ein_dbfs, db(a));
            grund_max = grund_max.max((t.grundton_dbfs - db(grund)).abs());
            assert!((t.verstaerkung_db - (db(grund) - db(a))).abs() <= 0.001);
            assert!(t.grundton_phase_grad.abs() <= 1e-4, "Phase Grundton {}", t.grundton_phase_grad);
            let o3 = t.harmonische.iter().find(|o| o.ordnung == 3).expect("dritter Oberton unter fs/2");
            dritter_max = dritter_max.max((o3.pegel_dbfs - db(dritter)).abs());
            assert!((o3.pegel_dbc - (db(dritter) - db(grund))).abs() <= 0.001);
            // y enthält +a³/12 · sin 3θ: in Phase mit dem Testton
            assert!(o3.phase_grad.abs() <= 1e-3, "Phase 3. Oberton {}", o3.phase_grad);
            assert_eq!(o3.frequenz_hz, 3.0 * t.frequenz_hz);
            thd_max = thd_max.max((t.thd_db - db(dritter / grund)).abs());
            assert!((t.thd_n_db - db(dritter / grund)).abs() <= 0.01);
            // sonst nichts: kein anderer Oberton und kein anderer Punkt über −150 dBFS
            for o in t.harmonische.iter().filter(|o| o.ordnung != 3) {
                fremd_max = fremd_max.max(o.pegel_dbfs);
            }
            fremd_max = fremd_max.max(t.spitzen[0].pegel_dbfs).max(t.dc_dbfs);
            assert!(t.alias.is_empty(), "{fs} Hz, Ton {i}: Alias-Anteile {:?}", t.alias);
            // Summe über alle übrigen Punkte: das Rundungsrauschen der 32-Bit-Samples
            rest_max = rest_max.max(t.rest_db);
            assert!(t.rest_db <= -145.0 && t.alias_db <= -150.0, "{fs} Hz, Ton {i}: Rest {} dB, Alias {} dB", t.rest_db, t.alias_db);
        }
    }
    println!("MESSWERT Kubik: Grundton {grund_max:e} dB, 3. Oberton {dritter_max:e} dB, THD {thd_max:e} dB, stärkster fremder Anteil {fremd_max:.1} dBFS, größter Rest {rest_max:.1} dB");
    assert!(grund_max <= 0.001 && dritter_max <= 0.001 && thd_max <= 0.001);
    assert!(fremd_max <= -150.0, "{fremd_max}");
}

/// Sollspektrum des Clips für a · sin(2π · k0 · n / M): Sinus-Amplitude mit Vorzeichen je Punkt
/// 0 … M/2, alle Ordnungen bis 4M dorthin gefaltet, wo sie abgetastet landen.
fn clip_soll(a: f64, schwelle: f64, k0: usize, m: usize) -> Vec<f64> {
    let mut soll = vec![0.0f64; m / 2 + 1];
    if a <= schwelle {
        soll[k0] = a;
        return soll;
    }
    let theta = (schwelle / a).asin();
    for ordnung in (1..=4 * m).step_by(2) {
        let o = ordnung as f64;
        let b = if ordnung == 1 {
            2.0 * a / PI * (theta + theta.sin() * theta.cos())
        } else {
            4.0 / PI * (a * (((o - 1.0) * theta).sin() / (2.0 * (o - 1.0)) - ((o + 1.0) * theta).sin() / (2.0 * (o + 1.0))) + schwelle * (o * theta).cos() / o)
        };
        let j = (ordnung * k0) % m;
        if j > m / 2 {
            soll[m - j] -= b;
        } else if j != 0 && j != m / 2 {
            soll[j] += b;
        }
    }
    soll
}

/// Punkt, auf dem Ordnung `ordnung` abgetastet landet.
fn gefaltet(ordnung: usize, k0: usize, m: usize) -> usize {
    let j = (ordnung * k0) % m;
    if j > m / 2 { m - j } else { j }
}

fn clip_pruefen(fs: u32, t: &Ton, a: f64, schwelle: f64, m: usize) -> (f64, f64, f64, f64) {
    let k0 = t.bin as usize;
    let soll = clip_soll(a, schwelle, k0, m);
    let (mut db_max, mut abs_max) = (0.0f64, 0.0f64);
    let mut vergleichen = |pegel_dbfs: f64, j: usize| {
        let gemessen = 10f64.powf(pegel_dbfs / 20.0);
        abs_max = abs_max.max((gemessen - soll[j].abs()).abs());
        if db(soll[j].abs()) >= -100.0 {
            db_max = db_max.max((pegel_dbfs - db(soll[j].abs())).abs());
        }
    };
    vergleichen(t.grundton_dbfs, k0);
    assert!(t.grundton_phase_grad.abs() <= 1e-3);
    let ordnungen = (m / 2 - 1) / k0;
    assert_eq!(t.harmonische.len(), ordnungen - 1, "{fs}: Zahl der Obertöne");
    let mut p_obertoene = 0.0f64;
    for o in &t.harmonische {
        let j = o.ordnung as usize * k0;
        vergleichen(o.pegel_dbfs, j);
        p_obertoene += soll[j] * soll[j];
        if o.ordnung % 2 == 0 {
            // gerade Ordnungen gibt es nicht, und kein Alias-Anteil kann dort landen
            assert!(o.pegel_dbfs <= -150.0, "{fs}: Ordnung {} bei {} dBFS", o.ordnung, o.pegel_dbfs);
        } else if db(soll[j].abs()) >= -100.0 {
            // Vorzeichen des Anteils: 0° bei positivem, 180° bei negativem Koeffizienten
            let phase_soll = if soll[j] > 0.0 { 0.0 } else { 180.0 };
            assert!(wickeln(o.phase_grad - phase_soll).abs() <= 0.01, "{fs}: Ordnung {} Phase {} statt {phase_soll}", o.ordnung, o.phase_grad);
        }
    }
    let thd_fehler = (t.thd_db - db(p_obertoene.sqrt() / soll[k0].abs())).abs();

    // Alias-Anteile: an den vorhergesagten Punkten, mit den vorhergesagten Pegeln
    assert!(!t.alias.is_empty(), "{fs}: keine Alias-Anteile gefunden");
    assert!(t.alias.windows(2).all(|w| w[0].ordnung < w[1].ordnung));
    let mut gelistet = vec![false; m / 2 + 1];
    for al in &t.alias {
        let j = al.bin as usize;
        assert!(al.ordnung as usize > ordnungen && al.ordnung <= 512);
        assert_eq!(j, gefaltet(al.ordnung as usize, k0, m), "{fs}: Ordnung {} liegt nicht am vorhergesagten Punkt", al.ordnung);
        assert_eq!(al.frequenz_hz, j as f64 * fs as f64 / m as f64);
        assert!(al.pegel_dbfs >= -160.0);
        assert!(!gelistet[j], "{fs}: Punkt {j} doppelt");
        gelistet[j] = true;
        vergleichen(al.pegel_dbfs, j);
    }
    // Summe über genau die Punkte, die das Verfahren zum Aliasing zählt
    let mut gezaehlt = vec![false; m / 2 + 1];
    let (mut p_alias, mut erwartet_in_liste) = (0.0f64, 0usize);
    for ordnung in ordnungen + 1..=512 {
        let j = gefaltet(ordnung, k0, m);
        if j == 0 || j == k0 || (j.is_multiple_of(k0) && j / k0 <= ordnungen) || gezaehlt[j] {
            continue;
        }
        gezaehlt[j] = true;
        p_alias += soll[j] * soll[j];
        if db(soll[j].abs()) >= -159.9 {
            erwartet_in_liste += 1;
            assert!(gelistet[j], "{fs}: Alias-Anteil der Ordnung {ordnung} bei Punkt {j} fehlt ({} dBFS)", db(soll[j].abs()));
        }
    }
    // 100 Hz bei 96 kHz hat Obertöne bis Ordnung 474; darüber bleiben 19 ungerade Ordnungen
    assert!(erwartet_in_liste >= 19, "{fs}: nur {erwartet_in_liste} Alias-Anteile vorhergesagt");
    let alias_fehler = (t.alias_db - db(p_alias.sqrt() / soll[k0].abs())).abs();
    let p_alles: f64 = (1..=m / 2).filter(|j| *j != k0).map(|j| soll[j] * soll[j]).sum();
    let thd_n_fehler = (t.thd_n_db - db(p_alles.sqrt() / soll[k0].abs())).abs();
    assert!(thd_n_fehler <= 0.01, "{fs}: THD+N {} gegen {}", t.thd_n_db, db(p_alles.sqrt() / soll[k0].abs()));
    assert!(alias_fehler <= 0.01, "{fs}: Alias-Summe {} gegen {}", t.alias_db, db(p_alias.sqrt() / soll[k0].abs()));
    // die stärkste Spitze außerhalb der Obertöne ist ein vorhergesagter Punkt
    let spitze = &t.spitzen[0];
    assert!((10f64.powf(spitze.pegel_dbfs / 20.0) - soll[spitze.bin as usize].abs()).abs() <= 1e-8);
    (db_max, abs_max, thd_fehler, alias_fehler.max(thd_n_fehler))
}

#[test]
fn clip_obertoene_und_aliasing() {
    let schwelle = 0.5;
    let (mut db_max, mut abs_max, mut thd_max, mut summen_max) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for fs in [44100u32, 48000, 96000] {
        let pegel = [0.0, -3.0];
        let h = harmonische(&mut verzerrer(fs, 0, move |x| x.clamp(-schwelle, schwelle)), plan_ton(fs, &[100.0, 1000.0, 5000.0, 10000.0], &pegel));
        for (i, t) in h.toene.iter().enumerate() {
            let a = 10f64.powf(pegel[i % 2] / 20.0);
            let (d, abs, thd, summen) = clip_pruefen(fs, t, a, schwelle, h.fenster);
            db_max = db_max.max(d);
            abs_max = abs_max.max(abs);
            thd_max = thd_max.max(thd);
            summen_max = summen_max.max(summen);
        }
    }
    println!("MESSWERT Clip: Anteile ab −100 dBFS {db_max:e} dB, alle Anteile absolut {abs_max:e}, THD {thd_max:e} dB, THD+N und Alias-Summe {summen_max:e} dB");
    assert!(db_max <= 0.001, "{db_max:e}");
    assert!(abs_max <= 1e-8, "{abs_max:e}");
    assert!(thd_max <= 0.001, "{thd_max:e}");
}

#[test]
fn clip_unter_der_schwelle_ist_sauber() {
    let fs = 48000;
    let h = harmonische(&mut verzerrer(fs, 0, |x| x.clamp(-0.5, 0.5)), plan_ton(fs, &[1000.0], &[-6.1, -20.0]));
    for t in &h.toene {
        println!("MESSWERT Clip unter der Schwelle bei {:.1} dBFS: THD+N {:.1} dB, höchste Spitze {:.1} dBFS", t.pegel_ein_dbfs, t.thd_n_db, t.spitzen[0].pegel_dbfs);
        assert!(t.verstaerkung_db.abs() <= 1e-6);
        assert!(t.harmonische.iter().all(|o| o.pegel_dbfs <= -150.0));
        assert!(t.spitzen[0].pegel_dbfs <= -150.0);
        assert!(t.alias.is_empty());
    }
}

#[test]
fn latenz_verschiebt_das_fenster() {
    // Dasselbe Gerät mit 0 und mit 777 Samples Verzögerung: die Fenster enthalten dieselben
    // Samples, also sind die Ergebnisse gleich bis aufs Bit.
    let fs = 48000;
    let plan = || plan_ton_frei(fs, &[1000.0, 3000.0], &[0.0, -12.0], 16384, 0.1);
    let ohne = harmonische(&mut verzerrer(fs, 0, kubik), plan());
    let mit = harmonische(&mut verzerrer(fs, 777, kubik), plan());
    assert_eq!(ohne, mit);
    assert!((ohne.toene[0].grundton_dbfs - db(0.75)).abs() <= 0.001);
    // Meldet das Gerät die Latenz nicht, liegt das Fenster falsch und die Phase dreht sich weg.
    let mut verschwiegen = verzerrer(fs, 777, kubik);
    verschwiegen.latenz = 0;
    let falsch = harmonische(&mut verschwiegen, plan());
    assert!(falsch.toene[0].grundton_phase_grad.abs() > 1.0);
}

#[test]
fn stille_ergibt_endliche_werte() {
    // Ein Gerät, das nichts durchlässt: kein Wert darf NaN oder unendlich werden.
    let fs = 48000;
    let h = harmonische(&mut verzerrer(fs, 0, |_| 0.0), plan_ton_frei(fs, &[1000.0], &[0.0], 4096, 0.0));
    let t = &h.toene[0];
    assert_eq!(t.grundton_dbfs, -400.0);
    assert_eq!(t.verstaerkung_db, -400.0);
    assert_eq!((t.thd_db, t.thd_n_db, t.rest_db, t.alias_db), (-400.0, -400.0, -400.0, -400.0));
    let json = serde_json::to_string(&h).unwrap();
    assert!(!json.contains("null"), "{json}");
}
