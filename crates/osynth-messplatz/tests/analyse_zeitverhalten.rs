//! Zeitverhalten bei Pegelsprüngen (Verfahren 5) gegen Geräte, deren Verstärkung in dB exakt
//! exponentiell läuft: ein Verstärker mit Zeitplan und der Kompressor aus dem Verfahren.
use osynth_messplatz::analyse::auswerten;
use osynth_messplatz::aufnahme::Plan;
use osynth_messplatz::ergebnis::{Ergebnis, Zeitverhalten};
use osynth_messplatz::kandidat::FnKandidat;
use osynth_messplatz::messung::{aufnehmen, plan_sprung};
use std::collections::VecDeque;
use std::f64::consts::PI;

type Geraet = Box<dyn FnMut(&mut [f32], &mut [f32])>;

/// Wie die Verstärkung nach einem Schaltpunkt läuft.
#[derive(Clone, Copy)]
struct Schaltpunkt {
    /// Sample, ab dem das neue Ziel gilt
    lage: usize,
    ziel_db: f64,
    tau_s: f64,
    /// 0 = rein exponentiell; sonst schwingt die Abweichung mit dieser Periode (Samples) um das Ziel
    schwingung: f64,
}

/// Verstärker, dessen Verstärkung in dB ab jedem Schaltpunkt exponentiell auf das Ziel läuft:
/// g[lage + k] = Ziel + (g[lage] − Ziel) · e^(−k / (tau · fs)) (· cos(2πk / schwingung)).
/// Davor optional ein Allpass erster Ordnung (dreht die Phase) und eine Verzögerung.
#[derive(Clone)]
struct Verstaerker {
    schaltpunkte: Vec<Schaltpunkt>,
    allpass: Option<f64>,
    latenz: usize,
}

impl Verstaerker {
    fn kandidat(&self, fs: u32) -> FnKandidat<Geraet> {
        let bauplan = self.clone();
        FnKandidat::neu(
            fs,
            512,
            self.latenz as u32,
            Box::new(move || {
                let v = bauplan.clone();
                // je Kanal: Zähler, Verzögerung, Allpass-Speicher (x[n−1], y[n−1])
                let neu = || (0usize, VecDeque::from(vec![0.0f32; v.latenz]), (0.0f64, 0.0f64));
                let mut zustand = [neu(), neu()];
                Box::new(move |l: &mut [f32], r: &mut [f32]| {
                    for (kanal, puffer) in [l, r].into_iter().enumerate() {
                        let (n, verzoegerung, allpass) = &mut zustand[kanal];
                        for wert in puffer.iter_mut() {
                            verzoegerung.push_back(*wert);
                            let mut x = verzoegerung.pop_front().unwrap() as f64;
                            if let Some(c) = v.allpass {
                                let y = c * x + allpass.0 - c * allpass.1;
                                *allpass = (x, y);
                                x = y;
                            }
                            *wert = (x * 10f64.powf(v.verstaerkung_db(*n, fs as f64) / 20.0)) as f32;
                            *n += 1;
                        }
                    }
                }) as Geraet
            }),
        )
    }

    /// Verstärkung am Sample `n` (gezählt am Eingang des Geräts), geschlossen ausgerechnet.
    fn verstaerkung_db(&self, n: usize, fs: f64) -> f64 {
        let mut g = 0.0f64;
        for (i, s) in self.schaltpunkte.iter().enumerate() {
            let lage = s.lage + self.latenz;
            if n < lage {
                break;
            }
            let naechste = self.schaltpunkte.get(i + 1).map(|s| s.lage + self.latenz).unwrap_or(usize::MAX);
            let k = (n.min(naechste) - lage) as f64;
            let schwingung = if s.schwingung > 0.0 { (2.0 * PI * k / s.schwingung).cos() } else { 1.0 };
            g = s.ziel_db + (g - s.ziel_db) * (-k / (s.tau_s * fs)).exp() * schwingung;
        }
        g
    }
}

fn zeitverhalten(kandidat: &mut FnKandidat<Geraet>, plan: Plan) -> Zeitverhalten {
    let aufnahme = aufnehmen(kandidat, "test", plan, None).unwrap();
    match auswerten(&aufnahme).unwrap() {
        Ergebnis::Zeitverhalten(z) => z,
        anderes => panic!("Zeitverhalten erwartet, bekommen: {}", anderes.art()),
    }
}

fn starts(plan: &Plan) -> Vec<usize> {
    let Plan::Sprung { abschnitte, .. } = plan else { panic!() };
    abschnitte.iter().map(|a| a.start).collect()
}

/// Zwei Sprünge: 0 dB → −12 dB mit 10 ms, dann −12 dB → 0 dB mit 50 ms.
fn zwei_spruenge(fs: u32, periode: usize) -> (Plan, Verstaerker) {
    let plan = plan_sprung(fs, periode, &[-30.0, -10.0, -30.0], &[0.1, 0.4, 1.5]);
    let lage = starts(&plan);
    let schaltpunkte = vec![Schaltpunkt { lage: lage[1], ziel_db: -12.0, tau_s: 0.010, schwingung: 0.0 }, Schaltpunkt { lage: lage[2], ziel_db: 0.0, tau_s: 0.050, schwingung: 0.0 }];
    (plan, Verstaerker { schaltpunkte, allpass: None, latenz: 0 })
}

#[test]
fn exponentieller_verlauf_punktweise() {
    let (mut tau_max, mut t63_max, mut t1090_max, mut ende_max) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for (fs, periode) in [(44100u32, 44usize), (48000, 48), (96000, 96), (48000, 480)] {
        let (plan, verstaerker) = zwei_spruenge(fs, periode);
        let lage = starts(&plan);
        let z = zeitverhalten(&mut verstaerker.kandidat(fs), plan);
        assert_eq!(z.verfahren, "punktweise");
        assert!(z.streuung_db <= 1e-5, "Streuung {}", z.streuung_db);
        assert_eq!(z.periode as usize, periode);
        assert_eq!(z.frequenz_hz, fs as f64 / periode as f64);
        assert_eq!(z.rechts_abweichung_dbfs, -400.0);
        assert_eq!(z.spruenge.len(), 2);
        assert_eq!(z.verlauf.zeit_s.len(), z.verlauf.verstaerkung_db.len());
        assert!(z.verlauf.zeit_s.windows(2).all(|w| w[0] < w[1]));
        for (i, (tau, start_db, ende_db)) in [(0.010, 0.0, -12.0), (0.050, -12.0, 0.0)].into_iter().enumerate() {
            let s = &z.spruenge[i];
            assert_eq!(s.zeit_s, lage[i + 1] as f64 / fs as f64);
            assert!((s.von_dbfs - if i == 0 { -30.0 } else { -10.0 }).abs() < 1e-12 && (s.nach_dbfs - if i == 0 { -10.0 } else { -30.0 }).abs() < 1e-12);
            ende_max = ende_max.max((s.g_start_db - start_db).abs()).max((s.g_ende_db - ende_db).abs());
            let (t63, t1090, tau_gemessen) = (s.t63_s.unwrap(), s.t10_90_s.unwrap(), s.tau_s.unwrap());
            tau_max = tau_max.max((tau_gemessen / tau - 1.0).abs());
            // exakt: Fortschritt 1 − e^(−t/tau), also t63 = tau und t10–90 = tau · ln 9
            t63_max = t63_max.max((t63 / tau - 1.0).abs());
            t1090_max = t1090_max.max((t1090 / (tau * 9f64.ln()) - 1.0).abs());
            assert!((tau_gemessen / tau - 1.0).abs() <= 1e-3, "{fs}/{periode} Sprung {i}: tau {tau_gemessen}");
            assert!((t63 / tau - 1.0).abs() <= 1e-3, "{fs}/{periode} Sprung {i}: t63 {t63}");
            assert!((t1090 / (tau * 9f64.ln()) - 1.0).abs() <= 1e-3, "{fs}/{periode} Sprung {i}: t10-90 {t1090}");
            assert!(s.tau_r2.unwrap() > 0.999_999, "r² {}", s.tau_r2.unwrap());
            assert!(s.ueberschwingen_db <= 1e-5, "Überschwingen {}", s.ueberschwingen_db);
        }
    }
    println!("MESSWERT Sprung punktweise: tau {tau_max:e} relativ, t63 {t63_max:e} relativ, t10–90 {t1090_max:e} relativ, Start- und Endwert {ende_max:e} dB");
    assert!(ende_max <= 1e-4);
}

#[test]
fn phasendrehung_schaltet_auf_traeger() {
    let (fs, periode) = (48000u32, 48usize);
    let (plan, mut verstaerker) = zwei_spruenge(fs, periode);
    verstaerker.allpass = Some(0.5);
    let z = zeitverhalten(&mut verstaerker.kandidat(fs), plan);
    assert_eq!(z.verfahren, "traeger");
    assert!(z.streuung_db > 1.0, "Streuung {}", z.streuung_db);
    let (mut tau_max, mut t63_max, mut ende_max) = (0.0f64, 0.0f64, 0.0f64);
    for (i, (tau, start_db, ende_db)) in [(0.010, 0.0, -12.0), (0.050, -12.0, 0.0)].into_iter().enumerate() {
        let s = &z.spruenge[i];
        // der Allpass hat Betrag 1: Start- und Endwert bleiben
        ende_max = ende_max.max((s.g_start_db - start_db).abs()).max((s.g_ende_db - ende_db).abs());
        tau_max = tau_max.max((s.tau_s.unwrap() / tau - 1.0).abs());
        let t63_fehler = (s.t63_s.unwrap() - tau).abs();
        t63_max = t63_max.max(t63_fehler * fs as f64);
        // Grenze aus den Toleranzen: Viertelperiode + 2 Samples + 1 % der Zeitkonstante
        assert!(t63_fehler <= (periode as f64 / 4.0 + 2.0) / fs as f64 + 0.01 * tau, "Sprung {i}: t63 {}", s.t63_s.unwrap());
        assert!((s.tau_s.unwrap() / tau - 1.0).abs() <= 0.02, "Sprung {i}: tau {}", s.tau_s.unwrap());
        assert!((s.t10_90_s.unwrap() / (tau * 9f64.ln()) - 1.0).abs() <= 0.02);
    }
    println!("MESSWERT Sprung Träger (hinter Allpass): tau {tau_max:e} relativ, t63 {t63_max:.3} Samples, Start- und Endwert {ende_max:e} dB, Streuung {:.2} dB", z.streuung_db);
    assert!(ende_max <= 1e-3);
    // der Träger-Verlauf steht immer in der Datei: Viertelperioden-Raster, Fenster über Grenzen fehlen
    assert!((z.verlauf.zeit_s[1] - z.verlauf.zeit_s[0] - periode as f64 / 4.0 / fs as f64).abs() < 1e-12);
    assert_eq!(z.verlauf.zeit_s[0], periode as f64 / 2.0 / fs as f64);
}

#[test]
fn traeger_verlauf_ist_derselbe_bei_beiden_verfahren() {
    let (fs, periode) = (48000u32, 48usize);
    let (plan, verstaerker) = zwei_spruenge(fs, periode);
    let Plan::Sprung { abschnitte, .. } = plan.clone() else { panic!() };
    let z = zeitverhalten(&mut verstaerker.kandidat(fs), plan);
    assert_eq!(z.verfahren, "punktweise");
    // je Abschnitt (Länge − Periode) / (Periode / 4) + 1 Fenster
    let fenster: usize = abschnitte.iter().map(|a| (a.laenge - periode) / (periode / 4) + 1).sum();
    assert_eq!(z.verlauf.zeit_s.len(), fenster);
    // eingeschwungen zeigt der Träger dieselbe Verstärkung
    assert!((z.verlauf.verstaerkung_db.last().unwrap() - 0.0).abs() <= 1e-4);
    let mitte = z.verlauf.zeit_s.iter().position(|t| *t >= 0.45).unwrap();
    assert!((z.verlauf.verstaerkung_db[mitte] + 12.0).abs() <= 1e-4);
}

#[test]
fn ueberschwingen() {
    // Die Abweichung vom Ziel schwingt gedämpft: g = Ziel + Δ₀ · e^(−k/(tau·fs)) · cos(2πk/K).
    let (fs, periode) = (48000u32, 48usize);
    let plan = plan_sprung(fs, periode, &[-30.0, -10.0], &[0.1, 0.5]);
    let lage = starts(&plan);
    let (tau, schwingung) = (0.010, 960.0);
    let verstaerker = Verstaerker { schaltpunkte: vec![Schaltpunkt { lage: lage[1], ziel_db: -12.0, tau_s: tau, schwingung }], allpass: None, latenz: 0 };
    let z = zeitverhalten(&mut verstaerker.kandidat(fs), plan);
    assert_eq!(z.verfahren, "punktweise");
    let s = &z.spruenge[0];
    // größte Unterschreitung des Ziels: Minimum von 12 · e^(−k/480) · cos(2πk/960) über k
    let soll = (0..2000).map(|k| -12.0 * (-(k as f64) / (tau * fs as f64)).exp() * (2.0 * PI * k as f64 / schwingung).cos()).fold(0.0f64, f64::max);
    println!("MESSWERT Überschwingen: {} dB, Soll {soll} dB", s.ueberschwingen_db);
    assert!(soll > 1.0);
    assert!((s.ueberschwingen_db - soll).abs() <= 0.002, "{} statt {soll}", s.ueberschwingen_db);
    assert!(s.t63_s.unwrap() > 0.0 && s.t63_s.unwrap() < tau);
}

#[test]
fn kleiner_sprung_bleibt_ohne_zeiten() {
    let (fs, periode) = (48000u32, 48usize);
    let plan = plan_sprung(fs, periode, &[-30.0, -10.0, -20.0], &[0.1, 0.2, 0.2]);
    let lage = starts(&plan);
    // erster Sprung: 0,05 dB (unter 0,1 dB), zweiter: nichts
    let verstaerker = Verstaerker { schaltpunkte: vec![Schaltpunkt { lage: lage[1], ziel_db: -0.05, tau_s: 0.005, schwingung: 0.0 }], allpass: None, latenz: 0 };
    let z = zeitverhalten(&mut verstaerker.kandidat(fs), plan);
    for s in &z.spruenge {
        assert_eq!((s.t63_s, s.t10_90_s, s.tau_s, s.tau_r2), (None, None, None, None));
        assert!(s.ueberschwingen_db <= 1e-5);
    }
    assert!((z.spruenge[0].g_ende_db + 0.05).abs() <= 1e-5);
    assert!((z.spruenge[1].g_ende_db - z.spruenge[1].g_start_db).abs() <= 1e-5);
    // null ist gültiges JSON, NaN wäre es nicht
    let json = serde_json::to_string(&z).unwrap();
    assert!(json.contains("\"t63_s\":null") && !json.contains("NaN"));
}

#[test]
fn latenz_verschiebt_die_antwort() {
    // Dasselbe Gerät um 501 Samples verzögert und mit gemeldeter Latenz: dieselben Samples,
    // dieselben Zeiten, also dasselbe Ergebnis bis aufs Bit.
    let (fs, periode) = (48000u32, 48usize);
    let (plan, verstaerker) = zwei_spruenge(fs, periode);
    let ohne = zeitverhalten(&mut verstaerker.kandidat(fs), plan.clone());
    let mit = zeitverhalten(&mut Verstaerker { latenz: 501, ..verstaerker.clone() }.kandidat(fs), plan.clone());
    assert_eq!(ohne, mit);
    assert!((mit.spruenge[0].tau_s.unwrap() / 0.010 - 1.0).abs() <= 1e-3);
    // Verschweigt das Gerät die Latenz, liegt die Antwort gegen das Testsignal verschoben:
    // punktweise passt nichts mehr zusammen, die Auswertung nimmt den Träger.
    let mut verschwiegen = Verstaerker { latenz: 501, ..verstaerker }.kandidat(fs);
    verschwiegen.latenz = 0;
    let falsch = zeitverhalten(&mut verschwiegen, plan);
    assert_eq!(falsch.verfahren, "traeger");
}

/// Kompressor nach dem Verfahren (Abschnitt „Prüfgeräte“), Kennlinie mit Knie, Glättung in dB.
#[derive(Clone, Copy)]
struct Kompressor {
    schwelle_db: f64,
    ratio: f64,
    knie_db: f64,
    attack_s: f64,
    release_s: f64,
    aufholung_db: f64,
    periode: usize,
}

impl Kompressor {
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

    fn kandidat(self, fs: u32) -> FnKandidat<Geraet> {
        FnKandidat::neu(
            fs,
            512,
            0,
            Box::new(move || {
                let alpha_attack = (-1.0 / (self.attack_s * fs as f64)).exp();
                let alpha_release = (-1.0 / (self.release_s * fs as f64)).exp();
                let neu = || (VecDeque::from(vec![0.0f64; self.periode / 4]), 0.0f64);
                let mut zustand = [neu(), neu()];
                Box::new(move |l: &mut [f32], r: &mut [f32]| {
                    for (kanal, puffer) in [l, r].into_iter().enumerate() {
                        let (viertel, g) = &mut zustand[kanal];
                        for v in puffer.iter_mut() {
                            let x = *v as f64;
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

#[test]
fn kompressor_attack_und_release() {
    let (mut tau_max, mut t63_max, mut ende_max) = (0.0f64, 0.0f64, 0.0f64);
    for (fs, periode) in [(44100u32, 44usize), (48000, 48), (96000, 96)] {
        let k = Kompressor { schwelle_db: -20.0, ratio: 4.0, knie_db: 6.0, attack_s: 0.010, release_s: 0.100, aufholung_db: 3.0, periode };
        let z = zeitverhalten(&mut k.kandidat(fs), plan_sprung(fs, periode, &[-30.0, -5.0, -30.0], &[0.3, 0.5, 2.5]));
        assert_eq!(z.verfahren, "punktweise");
        assert!(z.streuung_db <= 1e-4, "Streuung {}", z.streuung_db);
        // Minderung im eingeschwungenen Zustand nach der Kennlinie, dazu die Aufholverstärkung
        let laut = k.kennlinie(-5.0) + 5.0 + k.aufholung_db;
        let leise = k.kennlinie(-30.0) + 30.0 + k.aufholung_db;
        assert_eq!((laut, leise), (-8.25, 3.0));
        for (i, (tau, start_db, ende_db)) in [(k.attack_s, leise, laut), (k.release_s, laut, leise)].into_iter().enumerate() {
            let s = &z.spruenge[i];
            ende_max = ende_max.max((s.g_start_db - start_db).abs()).max((s.g_ende_db - ende_db).abs());
            tau_max = tau_max.max((s.tau_s.unwrap() / tau - 1.0).abs());
            let t63_fehler = (s.t63_s.unwrap() - tau).abs();
            t63_max = t63_max.max(t63_fehler * fs as f64);
            assert!((s.tau_s.unwrap() / tau - 1.0).abs() <= 1e-3, "{fs} Sprung {i}: tau {}", s.tau_s.unwrap());
            assert!(t63_fehler <= (periode as f64 / 4.0 + 2.0) / fs as f64 + 0.01 * tau, "{fs} Sprung {i}: t63 {}", s.t63_s.unwrap());
            assert!((s.g_ende_db - ende_db).abs() <= 0.001, "{fs} Sprung {i}: Endwert {}", s.g_ende_db);
            assert!(s.ueberschwingen_db <= 1e-4);
        }
    }
    println!("MESSWERT Sprung Kompressor: tau {tau_max:e} relativ, t63 {t63_max:.3} Samples neben tau, Start- und Endwert {ende_max:e} dB");
}
