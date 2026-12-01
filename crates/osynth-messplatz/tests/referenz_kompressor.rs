//! Kompressor-Prüfgerät gegen Kennlinie und Zeitverhalten (OSY-63, Paket Referenz).
//!
//! * Statisch: Sinus der Prüffrequenz (Periode P) bei mehreren Pegeln, eingeschwungen; der
//!   Ausgangspegel steht gegen `soll::kennlinie`, Grenze 0,001 dB.
//! * Zeitverhalten: Nach einem Pegelsprung läuft die Pegelminderung exponentiell. Die
//!   Zeitkonstante wird aus den Samples zurückgerechnet (Grenze ± 0,1 %), der Verlauf steht
//!   gegen `soll::minderung_nach_sprung`.
//!
//! Grenzen aus `docs/messplatz-toleranzen.md`, Abschnitt 5.
use osynth_messplatz::aufnahme::Stereo;
use osynth_messplatz::kandidat::Kandidat;
use osynth_messplatz::referenz::{Referenz, ReferenzKandidat};
use osynth_messplatz::soll;
use std::f64::consts::PI;

const FS: u32 = 48000;
/// Prüffrequenz 1 kHz bei 48 kHz
const P: usize = 48;

fn kompressor(schwelle_db: f64, ratio: f64, knie_db: f64, attack_s: f64, release_s: f64, aufholung_db: f64) -> Referenz {
    Referenz::Kompressor { schwelle_db, ratio, knie_db, attack_s, release_s, aufholung_db, periode: P as u32 }
}

/// Sinus der Prüffrequenz, Phase 0 bei Sample 0, Amplitude je Abschnitt (Länge in Samples,
/// Pegel in dBFS). Die Grenzen sind Vielfache von P, die Sprünge liegen also in Nulldurchgängen.
fn ton(abschnitte: &[(usize, f64)]) -> Vec<f32> {
    let mut v = Vec::new();
    for (laenge, pegel) in abschnitte {
        assert_eq!(laenge % P, 0);
        let a = 10f64.powf(pegel / 20.0);
        let start = v.len();
        v.extend((start..start + laenge).map(|n| (a * (2.0 * PI * (n % P) as f64 / P as f64).sin()) as f32));
    }
    v
}

fn rechnen(geraet: &Referenz, x: &[f32]) -> Vec<f32> {
    let mut k = ReferenzKandidat::versuchen(geraet.clone(), FS, 512).unwrap();
    let aus = k.rechnen(&Stereo::doppelt(x.to_vec())).unwrap();
    assert_eq!(aus.l, aus.r, "beide Kanäle rechnen dasselbe");
    aus.l
}

/// Pegel des Tons im Fenster in dBFS: c = (2/F)·Σ w[n]·e^(−j2πn/P), 20·log10 |c|.
fn pegel(w: &[f32], start: usize) -> f64 {
    assert_eq!(w.len() % P, 0);
    let (mut re, mut im) = (0.0, 0.0);
    for (i, x) in w.iter().enumerate() {
        let (s, c) = (2.0 * PI * ((start + i) % P) as f64 / P as f64).sin_cos();
        re += *x as f64 * c;
        im -= *x as f64 * s;
    }
    20.0 * (2.0 * re.hypot(im) / w.len() as f64).log10()
}

/// Die Einstellungen der Prüfung: Schwelle −30 und −18 dB, Ratio 2, 4, 20, Knie 0, 6, 12 dB,
/// Attack 1/10/100 ms, Release 50/500 ms.
fn einstellungen() -> Vec<Referenz> {
    vec![
        kompressor(-30.0, 2.0, 0.0, 0.001, 0.05, 0.0),
        kompressor(-18.0, 4.0, 6.0, 0.01, 0.5, 0.0),
        kompressor(-18.0, 20.0, 12.0, 0.1, 0.05, 0.0),
        kompressor(-30.0, 4.0, 12.0, 0.001, 0.5, 6.0),
        kompressor(-18.0, 2.0, 6.0, 0.01, 0.05, -3.5),
        kompressor(-30.0, 20.0, 0.0, 0.1, 0.5, 12.0),
    ]
}

#[test]
fn statische_kennlinie() {
    let mut groesste = 0f64;
    let mut punkte = 0;
    for geraet in einstellungen() {
        let (attack, _) = soll::zeitkonstanten(&geraet).unwrap();
        // 25 Zeitkonstanten einschwingen (von g = 0 aus läuft nur der Attack), dann 20 Perioden messen
        let einschwingen = ((25.0 * attack * FS as f64 / P as f64).ceil() as usize + 2) * P;
        let fenster = 20 * P;
        // von −60 bis 0 dBFS in Schritten von 3 dB, dazu Punkte genau an den Knie-Grenzen
        let Referenz::Kompressor { schwelle_db, knie_db, .. } = geraet else { unreachable!() };
        let mut pegel_ein: Vec<f64> = (0..=20).map(|i| -60.0 + 3.0 * i as f64).collect();
        pegel_ein.extend([schwelle_db - knie_db / 2.0, schwelle_db, schwelle_db + knie_db / 2.0, schwelle_db + 0.25]);
        for ein in pegel_ein {
            let y = rechnen(&geraet, &ton(&[(einschwingen + fenster, ein)]));
            let aus = pegel(&y[einschwingen..], einschwingen);
            let soll = soll::kennlinie(&geraet, ein).unwrap();
            let d = (aus - soll).abs();
            groesste = groesste.max(d);
            punkte += 1;
            assert!(d <= 0.001, "{geraet:?} bei {ein} dBFS: Ausgang {aus:.6} dBFS, Soll {soll:.6} dBFS");
            // eingeschwungen: beide Hälften des Fensters ergeben denselben Pegel
            let drift = pegel(&y[einschwingen + fenster / 2..], einschwingen + fenster / 2) - pegel(&y[einschwingen..einschwingen + fenster / 2], einschwingen);
            assert!(drift.abs() <= 1e-5, "{geraet:?} bei {ein} dBFS: Drift {drift:e} dB");
        }
    }
    println!("Kompressor Kennlinie: größte Abweichung Gerät gegen Soll {groesste:.3e} dB ({punkte} Punkte)");
}

/// Die Kennlinie selbst an Stellen, die man von Hand nachrechnen kann.
#[test]
fn kennlinie_eckwerte() {
    let g = kompressor(-18.0, 4.0, 6.0, 0.01, 0.1, 2.0);
    // unter dem Knie: nur Aufholverstärkung
    assert_eq!(soll::kennlinie(&g, -40.0), Some(-38.0));
    assert_eq!(soll::kennlinie(&g, -21.0), Some(-19.0));
    // über dem Knie: T + (x − T)/R + M
    assert_eq!(soll::kennlinie(&g, -6.0), Some(-18.0 + 12.0 / 4.0 + 2.0));
    assert_eq!(soll::kennlinie(&g, -15.0), Some(-18.0 + 3.0 / 4.0 + 2.0));
    // Mitte des Knies: x + (1/R − 1)·(W/2)²/(2W) + M = −18 − 0,75·9/12 + 2
    assert!((soll::kennlinie(&g, -18.0).unwrap() - (-18.0 - 0.5625 + 2.0)).abs() < 1e-14);
    assert_eq!(soll::sollminderung(&g, -6.0), Some(-9.0));
    // ohne Knie knickt die Kennlinie genau an der Schwelle
    let hart = kompressor(-30.0, 2.0, 0.0, 0.01, 0.1, 0.0);
    assert_eq!(soll::kennlinie(&hart, -30.0), Some(-30.0));
    assert_eq!(soll::kennlinie(&hart, -20.0), Some(-25.0));
    assert_eq!(soll::zeitkonstanten(&hart), Some((0.01, 0.1)));
    assert_eq!(soll::kennlinie(&Referenz::Durch, -20.0), None);
    assert_eq!(soll::minderung_nach_sprung(&Referenz::Kubik, FS, 0.0, -6.0, 10), None);
}

/// Pegelminderung in dB (ohne Aufholverstärkung) aus Ausgang und Eingang, punktweise, an den
/// Samples mit |x| ≥ 0,25 · Amplitude (wie die Messung „punktweise“ im Verfahren).
fn minderung(x: &[f32], y: &[f32], n: usize, amplitude: f64, aufholung_db: f64) -> Option<f64> {
    ((x[n] as f64).abs() >= 0.25 * amplitude).then(|| 20.0 * (y[n] as f64 / x[n] as f64).abs().log10() - aufholung_db)
}

struct Sprung {
    tau_gemessen: f64,
    tau_soll: f64,
    groesste_abweichung_db: f64,
    stuetzstellen: usize,
}

/// Sprung von `von` auf `nach` dBFS: Zeitkonstante aus den Samples (Gerade durch ln |g − c| über
/// alle Stützstellen zwischen 10 % und 90 % des Wegs) und größte Abweichung des Verlaufs von
/// `soll::minderung_nach_sprung`.
fn sprung(geraet: &Referenz, von: f64, nach: f64) -> Sprung {
    let Referenz::Kompressor { aufholung_db, periode, .. } = *geraet else { unreachable!() };
    let (attack, release) = soll::zeitkonstanten(geraet).unwrap();
    let laengste = attack.max(release);
    let vorher = ((25.0 * laengste * FS as f64 / P as f64).ceil() as usize + 2) * P;
    let nachher = ((12.0 * laengste * FS as f64 / P as f64).ceil() as usize + 2) * P;
    let x = ton(&[(vorher, von), (nachher, nach)]);
    let y = rechnen(geraet, &x);
    let amplitude = 10f64.powf(nach / 20.0);
    // der Detektor sieht den neuen Pegel vollständig ab einer Viertelperiode nach dem Sprung
    let n0 = vorher + periode as usize / 4;
    let c = soll::sollminderung(geraet, nach).unwrap();
    // g am letzten Sample davor; dort steht der Sinus kurz vor seinem Scheitel
    let g_start = minderung(&x, &y, n0 - 1, amplitude, aufholung_db).expect("Sample vor dem Scheitel ist groß genug");
    let tau_soll = if c < g_start { attack } else { release };
    let weg = c - g_start;
    assert!(weg.abs() > 0.5, "{geraet:?}: Sprung {von} → {nach} dBFS bewegt die Minderung kaum ({weg} dB)");
    let (mut sx, mut sy, mut sxx, mut sxy, mut k) = (0.0, 0.0, 0.0, 0.0, 0usize);
    let mut groesste = 0f64;
    for n in n0..x.len() {
        let Some(g) = minderung(&x, &y, n, amplitude, aufholung_db) else { continue };
        let soll = soll::minderung_nach_sprung(geraet, FS, g_start, nach, n - (n0 - 1)).unwrap();
        groesste = groesste.max((g - soll).abs());
        let fortschritt = (g - g_start) / weg;
        if (0.1..=0.9).contains(&fortschritt) {
            let (t, l) = ((n - n0) as f64 / FS as f64, (g - c).abs().ln());
            sx += t;
            sy += l;
            sxx += t * t;
            sxy += t * l;
            k += 1;
        }
    }
    assert!(k >= 3, "{geraet:?}: zu wenige Stützstellen ({k})");
    let steigung = (k as f64 * sxy - sx * sy) / (k as f64 * sxx - sx * sx);
    Sprung { tau_gemessen: -1.0 / steigung, tau_soll, groesste_abweichung_db: groesste, stuetzstellen: k }
}

#[test]
fn zeitverhalten_nach_pegelsprung() {
    let mut groesste_tau = 0f64;
    let mut groesste_verlauf = 0f64;
    for geraet in einstellungen() {
        let (attack, release) = soll::zeitkonstanten(&geraet).unwrap();
        // nach oben über die Schwelle: Attack; zurück nach unten: Release
        for (von, nach, erwartet) in [(-50.0, -6.0, attack), (-6.0, -50.0, release), (-12.0, -3.0, attack), (-3.0, -12.0, release)] {
            let s = sprung(&geraet, von, nach);
            assert_eq!(s.tau_soll, erwartet, "{geraet:?} {von} → {nach}: falscher Zweig");
            let fehler = (s.tau_gemessen / s.tau_soll - 1.0).abs();
            assert!(fehler <= 0.001, "{geraet:?} {von} → {nach} dBFS: tau {:.6e} s, eingestellt {:.6e} s ({:.4} %, {} Stützstellen)", s.tau_gemessen, s.tau_soll, 100.0 * fehler, s.stuetzstellen);
            assert!(s.groesste_abweichung_db <= 1e-4, "{geraet:?} {von} → {nach} dBFS: Verlauf weicht {:e} dB vom Soll ab", s.groesste_abweichung_db);
            groesste_tau = groesste_tau.max(fehler);
            groesste_verlauf = groesste_verlauf.max(s.groesste_abweichung_db);
        }
    }
    println!("Kompressor Zeitverhalten: Zeitkonstante weicht höchstens {:.3e} % ab, Verlauf höchstens {groesste_verlauf:.3e} dB vom Soll", 100.0 * groesste_tau);
}

/// Die Hüllkurve eines Sinus der Prüffrequenz ist exakt konstant: eingeschwungen ist der Ausgang
/// der Eingang mal einer festen Zahl, ohne Welligkeit.
#[test]
fn keine_welligkeit() {
    let geraet = kompressor(-18.0, 4.0, 6.0, 0.001, 0.05, 0.0);
    let einschwingen = 4800;
    let x = ton(&[(einschwingen + 20 * P, -6.0)]);
    let y = rechnen(&geraet, &x);
    let amplitude = 10f64.powf(-6.0 / 20.0);
    let g: Vec<f64> = (einschwingen..x.len()).filter_map(|n| minderung(&x, &y, n, amplitude, 0.0)).collect();
    let spanne = g.iter().cloned().fold(f64::MIN, f64::max) - g.iter().cloned().fold(f64::MAX, f64::min);
    assert!(spanne <= 2e-6, "Streuung der punktweisen Verstärkung {spanne:e} dB");
    let soll = soll::sollminderung(&geraet, -6.0).unwrap();
    assert!((g[0] - soll).abs() <= 1e-5, "Minderung {} dB, Soll {soll} dB", g[0]);
}
