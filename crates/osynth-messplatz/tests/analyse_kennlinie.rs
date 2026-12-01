//! Statische Kennlinie (Verfahren 4) gegen einen Kompressor mit exakter Kennlinie. Sein
//! Detektor bildet den Betrag aus dem Sample und dem um eine Viertelperiode verzögerten Sample;
//! für den Prüfton ist der Pegel damit konstant (Verfahren, Abschnitt „Prüfgeräte“).
use osynth_messplatz::analyse::auswerten;
use osynth_messplatz::aufnahme::Plan;
use osynth_messplatz::ergebnis::{Ergebnis, Kennlinie};
use osynth_messplatz::kandidat::FnKandidat;
use osynth_messplatz::messung::{aufnehmen, periode_fuer, plan_kennlinie};
use std::collections::VecDeque;

type Geraet = Box<dyn FnMut(&mut [f32], &mut [f32])>;

#[derive(Clone, Copy, Debug)]
struct Kompressor {
    schwelle_db: f64,
    ratio: f64,
    knie_db: f64,
    /// 0 = ohne Glättung
    attack_s: f64,
    release_s: f64,
    aufholung_db: f64,
    periode: usize,
}

impl Kompressor {
    /// Kennlinie ohne Aufholverstärkung, wörtlich nach Verfahren 4.
    fn kennlinie(&self, x: f64) -> f64 {
        let (t, w, s) = (self.schwelle_db, self.knie_db, 1.0 / self.ratio);
        if x <= t - w / 2.0 {
            x
        } else if x < t + w / 2.0 {
            x + (s - 1.0) * (x - t + w / 2.0).powi(2) / (2.0 * w)
        } else {
            t + s * (x - t)
        }
    }

    /// Kandidat: Verzögerung um `latenz` Samples (auch gemeldet), dahinter der Kompressor.
    fn kandidat(self, fs: u32, latenz: usize) -> FnKandidat<Geraet> {
        FnKandidat::neu(
            fs,
            512,
            latenz as u32,
            Box::new(move || {
                let glaettung = |zeit_s: f64| if zeit_s > 0.0 { (-1.0 / (zeit_s * fs as f64)).exp() } else { 0.0 };
                let (alpha_attack, alpha_release) = (glaettung(self.attack_s), glaettung(self.release_s));
                // je Kanal: Verzögerung, Viertelperiode des Detektors, Minderung g in dB
                let neu = || (VecDeque::from(vec![0.0f32; latenz]), VecDeque::from(vec![0.0f64; self.periode / 4]), 0.0f64);
                let mut zustand = [neu(), neu()];
                Box::new(move |l: &mut [f32], r: &mut [f32]| {
                    for (kanal, puffer) in [l, r].into_iter().enumerate() {
                        let (verzoegerung, viertel, g) = &mut zustand[kanal];
                        for v in puffer.iter_mut() {
                            verzoegerung.push_back(*v);
                            let x = verzoegerung.pop_front().unwrap() as f64;
                            viertel.push_back(x);
                            let x_alt = viertel.pop_front().unwrap();
                            let e2 = x * x + x_alt * x_alt;
                            let p = if e2 > 0.0 { (10.0 * e2.log10()).max(-200.0) } else { -200.0 };
                            let c = self.kennlinie(p) - p;
                            let alpha = if c < *g { alpha_attack } else { alpha_release };
                            *g = alpha * *g + (1.0 - alpha) * c;
                            *v = (x * 10f64.powf((*g + self.aufholung_db) / 20.0)) as f32;
                        }
                    }
                }) as Geraet
            }),
        )
    }
}

fn kennlinie(kandidat: &mut FnKandidat<Geraet>, plan: Plan) -> Kennlinie {
    let aufnahme = aufnehmen(kandidat, "test", plan, None).unwrap();
    match auswerten(&aufnahme).unwrap() {
        Ergebnis::Kennlinie(k) => k,
        anderes => panic!("Kennlinie erwartet, bekommen: {}", anderes.art()),
    }
}

/// Größte Fehler über alle Einstellungen: Punkt, Schwelle, Ratio (relativ), Knie, Aufholung.
#[derive(Default, Debug)]
struct Fehler {
    punkt_db: f64,
    schwelle_db: f64,
    ratio_relativ: f64,
    knie_db: f64,
    aufholung_db: f64,
}

fn pruefen(fs: u32, k: Kompressor, einschwingen_s: f64, fehler: &mut Fehler) -> Kennlinie {
    let ergebnis = kennlinie(&mut k.kandidat(fs, 0), plan_kennlinie(fs, k.periode, -60.0, 0.0, 0.5, einschwingen_s, 0.004));
    assert_eq!(ergebnis.periode as usize, k.periode);
    assert_eq!(ergebnis.frequenz_hz, fs as f64 / k.periode as f64);
    assert_eq!(ergebnis.punkte.len(), 121);
    assert_eq!(ergebnis.rechts_abweichung_dbfs, -400.0);
    for (i, p) in ergebnis.punkte.iter().enumerate() {
        let ein = -60.0 + 0.5 * i as f64;
        assert!((p.ein_dbfs - ein).abs() < 1e-12);
        let soll = k.kennlinie(ein) + k.aufholung_db;
        fehler.punkt_db = fehler.punkt_db.max((p.aus_dbfs - soll).abs());
        assert!((p.aus_dbfs - soll).abs() <= 0.001, "{k:?}: Punkt {ein} dBFS: {} statt {soll}", p.aus_dbfs);
        assert_eq!(p.verstaerkung_db, p.aus_dbfs - p.ein_dbfs);
        assert!(p.drift_db.abs() <= 0.001, "{k:?}: Punkt {ein} dBFS driftet um {} dB", p.drift_db);
    }
    let a = ergebnis.anpassung.clone().expect("Anpassung");
    fehler.schwelle_db = fehler.schwelle_db.max((a.schwelle_db - k.schwelle_db).abs());
    fehler.ratio_relativ = fehler.ratio_relativ.max((a.ratio / k.ratio - 1.0).abs());
    fehler.knie_db = fehler.knie_db.max((a.knie_db - k.knie_db).abs());
    fehler.aufholung_db = fehler.aufholung_db.max((a.aufholung_db - k.aufholung_db).abs());
    assert!((a.schwelle_db - k.schwelle_db).abs() <= 0.01, "{k:?}: Schwelle {}", a.schwelle_db);
    assert!((a.ratio / k.ratio - 1.0).abs() <= 0.001, "{k:?}: Ratio {}", a.ratio);
    assert!((a.knie_db - k.knie_db).abs() <= 0.05, "{k:?}: Knie {}", a.knie_db);
    assert!((a.aufholung_db - k.aufholung_db).abs() <= 0.001, "{k:?}: Aufholung {}", a.aufholung_db);
    assert!(a.rest_rms_db <= 1e-4 && a.rest_max_db <= 1e-3, "{k:?}: Rest {} / {}", a.rest_rms_db, a.rest_max_db);
    ergebnis
}

#[test]
fn anpassung_findet_die_einstellung() {
    let mut fehler = Fehler::default();
    let ohne_glaettung = |schwelle_db, ratio, knie_db, aufholung_db, periode| Kompressor { schwelle_db, ratio, knie_db, attack_s: 0.0, release_s: 0.0, aufholung_db, periode };
    for fs in [44100u32, 48000, 96000] {
        let p = periode_fuer(fs, 1000.0);
        for k in [
            ohne_glaettung(-20.0, 4.0, 0.0, 0.0, p),
            ohne_glaettung(-20.0, 4.0, 6.0, 0.0, p),
            ohne_glaettung(-18.3, 2.0, 12.0, 4.5, p),
            ohne_glaettung(-30.0, 20.0, 0.0, 6.0, p),
            ohne_glaettung(-24.7, 20.0, 3.0, 0.0, p),
            ohne_glaettung(-12.25, 8.0, 0.0, -2.0, p),
            ohne_glaettung(-36.0, 1.5, 24.0, 0.0, p),
            ohne_glaettung(-10.0, 1000.0, 0.0, 0.0, p),
            ohne_glaettung(-15.0, 10.0, 1.0, 0.0, 4 * p),
        ] {
            pruefen(fs, k, 0.004, &mut fehler);
        }
    }
    println!("MESSWERT Kennlinie ohne Glättung: {fehler:?}");
}

#[test]
fn hartes_knie_ergibt_knie_null() {
    let mut fehler = Fehler::default();
    for schwelle_db in [-20.0, -20.25, -33.1] {
        let k = Kompressor { schwelle_db, ratio: 20.0, knie_db: 0.0, attack_s: 0.0, release_s: 0.0, aufholung_db: 0.0, periode: 48 };
        let ergebnis = pruefen(48000, k, 0.004, &mut fehler);
        assert_eq!(ergebnis.anpassung.unwrap().knie_db, 0.0);
    }
}

#[test]
fn mit_glaettung_nach_dem_einschwingen() {
    // Attack 1 ms, Release 5 ms, je Pegel 50 ms warten: die Minderung steht, die Drift ist 0.
    let mut fehler = Fehler::default();
    let k = Kompressor { schwelle_db: -24.0, ratio: 4.0, knie_db: 6.0, attack_s: 0.001, release_s: 0.005, aufholung_db: 3.0, periode: 48 };
    pruefen(48000, k, 0.05, &mut fehler);
    println!("MESSWERT Kennlinie mit Glättung: {fehler:?}");
}

#[test]
fn nicht_eingeschwungen_zeigt_drift() {
    // Attack 50 ms, aber nur 4 ms Wartezeit: über der Schwelle läuft die Minderung noch.
    let k = Kompressor { schwelle_db: -24.0, ratio: 4.0, knie_db: 0.0, attack_s: 0.05, release_s: 0.05, aufholung_db: 0.0, periode: 48 };
    let ergebnis = kennlinie(&mut k.kandidat(48000, 0), plan_kennlinie(48000, 48, -60.0, 0.0, 6.0, 0.004, 0.004));
    assert!(ergebnis.punkte[..6].iter().all(|p| p.drift_db.abs() < 1e-6), "unter der Schwelle driftet nichts");
    assert!(ergebnis.punkte.last().unwrap().drift_db < -0.01, "Drift {}", ergebnis.punkte.last().unwrap().drift_db);
}

#[test]
fn latenz_verschiebt_das_fenster() {
    let fs = 48000;
    let k = Kompressor { schwelle_db: -20.0, ratio: 4.0, knie_db: 6.0, attack_s: 0.001, release_s: 0.005, aufholung_db: 2.0, periode: 48 };
    let plan = || plan_kennlinie(fs, 48, -40.0, 0.0, 1.0, 0.02, 0.004);
    let ohne = kennlinie(&mut k.kandidat(fs, 0), plan());
    let mit = kennlinie(&mut k.kandidat(fs, 333), plan());
    assert_eq!(ohne, mit);
    let a = mit.anpassung.unwrap();
    assert!((a.schwelle_db + 20.0).abs() <= 0.01 && (a.ratio - 4.0).abs() <= 0.004 && (a.knie_db - 6.0).abs() <= 0.05 && (a.aufholung_db - 2.0).abs() <= 0.001, "{a:?}");
}

#[test]
fn durchleitung_ist_eine_gerade() {
    let fs = 48000;
    let mut durch: FnKandidat<Geraet> = FnKandidat::neu(fs, 512, 0, Box::new(|| Box::new(|_: &mut [f32], _: &mut [f32]| {}) as Geraet));
    let ergebnis = kennlinie(&mut durch, plan_kennlinie(fs, 48, -60.0, 0.0, 2.0, 0.004, 0.004));
    let groesste = ergebnis.punkte.iter().fold(0.0f64, |a, p| a.max(p.verstaerkung_db.abs()));
    println!("MESSWERT Kennlinie Durchleitung: größte Verstärkung {groesste:e} dB");
    assert!(groesste <= 1e-6);
    assert!(ergebnis.punkte.iter().all(|p| p.drift_db.abs() <= 1e-9));
    let a = ergebnis.anpassung.unwrap();
    assert!((a.ratio - 1.0).abs() <= 1e-6 && a.aufholung_db.abs() <= 1e-6 && a.rest_max_db <= 1e-6, "{a:?}");
}
