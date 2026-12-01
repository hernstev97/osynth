//! Statische Verzerrer gegen ihr Sollspektrum (OSY-63, Paket Referenz).
//!
//! Ein Ton a·sin(2π·k0·n/M) mit M = 65536 und ungeradem k0 läuft durch das Gerät. Eine direkte
//! Fourier-Summe an den Punkten der ersten Obertöne und an vorhergesagten Alias-Punkten ergibt
//! die Sinus-Amplituden mit Vorzeichen, die gegen `soll::spektrum` stehen. Grenzen aus
//! `docs/messplatz-toleranzen.md`, Abschnitt 4: 0,001 dB für Anteile ab −100 dBFS, absolut 10⁻⁸
//! für alle. Dazu einmal das ganze Spektrum per FFT gegen das Soll, und der Beleg für die
//! numerische Integration beim Tanh.
use osynth_messplatz::aufnahme::Stereo;
use osynth_messplatz::kandidat::Kandidat;
use osynth_messplatz::referenz::{Referenz, ReferenzKandidat};
use osynth_messplatz::soll;
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use std::f64::consts::PI;

const M: usize = 65536;
/// rund 1 kHz bei 48 kHz: alle Obertöne bis zur 23. Ordnung liegen unter fs/2
const K_1K: usize = 1365;
/// rund 5 kHz: ab der 7. Ordnung faltet es
const K_5K: usize = 6827;
/// rund 10 kHz: schon die 5. Ordnung faltet
const K_10K: usize = 13653;

fn db(x: f64) -> f64 {
    20.0 * x.abs().log10()
}

/// Ein Fenster des Tons durch das Gerät (statische Geräte brauchen kein Einschwingen).
fn antwort(geraet: &Referenz, a: f64, k0: usize) -> Vec<f32> {
    let ton: Vec<f32> = (0..M).map(|n| (a * (2.0 * PI * ((k0 * n) % M) as f64 / M as f64).sin()) as f32).collect();
    let mut k = ReferenzKandidat::versuchen(geraet.clone(), 48000, 512).unwrap();
    let aus = k.rechnen(&Stereo::doppelt(ton)).unwrap();
    assert_eq!(aus.l, aus.r);
    aus.l
}

/// Sinus- und Cosinus-Amplitude am Punkt j: (2/M)·Σ w[n]·sin bzw. cos(2π·j·n/M).
fn punkt(w: &[f32], j: usize) -> (f64, f64) {
    let (mut s, mut c) = (0.0, 0.0);
    for (n, x) in w.iter().enumerate() {
        let (sn, cs) = (2.0 * PI * ((j * n) % M) as f64 / M as f64).sin_cos();
        s += *x as f64 * sn;
        c += *x as f64 * cs;
    }
    (2.0 * s / M as f64, 2.0 * c / M as f64)
}

/// Punkt, auf dem Ordnung m landet, und ob sie gefaltet ist.
fn lage(m: usize, k0: usize) -> (usize, bool) {
    let j = (m * k0) % M;
    if j > M / 2 { (M - j, true) } else { (j, m * k0 > M / 2) }
}

#[derive(Default)]
struct Abweichung {
    db: f64,
    absolut: f64,
    punkte: usize,
    gefaltet: usize,
}

/// Prüft das Gerät an den Punkten der Ordnungen 1 bis 9 (auch der geraden, dort ist das Soll 0)
/// und an den zwei stärksten gefalteten Anteilen ab Ordnung 11.
fn pruefen(geraet: &Referenz, a: f64, k0: usize, ab: &mut Abweichung) {
    let soll = soll::spektrum(geraet, a, k0, M).expect("statisches Gerät");
    assert_eq!(soll.len(), M / 2 + 1);
    let w = antwort(geraet, a, k0);
    let mut punkte: Vec<usize> = (1..=9).map(|m| lage(m, k0).0).collect();
    // vorhergesagte Alias-Punkte: die zwei stärksten Sollwerte unter den gefalteten Ordnungen
    let mut alias: Vec<usize> = (3..512).step_by(2).filter(|m| lage(*m, k0).1).map(|m| lage(m, k0).0).filter(|j| !punkte.contains(j)).collect();
    alias.sort_by(|x, y| soll[*y].abs().total_cmp(&soll[*x].abs()));
    alias.dedup();
    let alias: Vec<usize> = alias.into_iter().filter(|j| soll[*j] != 0.0).take(2).collect();
    ab.gefaltet += alias.len() + (1..=9).filter(|m| lage(*m, k0).1 && soll[lage(*m, k0).0] != 0.0).count();
    punkte.extend(&alias);
    for j in punkte {
        let (s, c) = punkt(&w, j);
        let fehler = (s - soll[j]).abs();
        assert!(fehler <= 1e-8, "{geraet:?} a={a} k0={k0} Punkt {j}: gemessen {s:e}, Soll {:e}", soll[j]);
        assert!(c.abs() <= 1e-8, "{geraet:?} a={a} k0={k0} Punkt {j}: Cosinus-Anteil {c:e}");
        ab.absolut = ab.absolut.max(fehler).max(c.abs());
        if soll[j].abs() >= 1e-5 {
            assert!(s * soll[j] > 0.0, "{geraet:?} a={a} k0={k0} Punkt {j}: Vorzeichen");
            let d = (db(s) - db(soll[j])).abs();
            assert!(d <= 0.001, "{geraet:?} a={a} k0={k0} Punkt {j}: {d:e} dB");
            ab.db = ab.db.max(d);
            ab.punkte += 1;
        }
    }
}

fn bericht(name: &str, a: &Abweichung) {
    println!("{name:<8} größte Abweichung Gerät gegen Soll: {:.3e} dB ({} Anteile ab −100 dBFS), absolut {:.3e}; davon gefaltete Anteile geprüft: {}", a.db, a.punkte, a.absolut, a.gefaltet);
}

#[test]
fn kubik() {
    let mut ab = Abweichung::default();
    for k0 in [K_1K, K_5K, K_10K] {
        for a in [0.1, 0.5, 1.0] {
            pruefen(&Referenz::Kubik, a, k0, &mut ab);
            // Grundton a − a³/4, dritter Oberton +a³/12, sonst nichts
            let soll = soll::spektrum(&Referenz::Kubik, a, k0, M).unwrap();
            assert!((soll[k0] - (a - a * a * a / 4.0)).abs() < 1e-16);
            let (j3, gefaltet) = lage(3, k0);
            assert!((soll[j3] - if gefaltet { -1.0 } else { 1.0 } * a * a * a / 12.0).abs() < 1e-16);
            assert_eq!(soll.iter().filter(|x| **x != 0.0).count(), 2);
        }
    }
    // bei rund 10 kHz liegt der dritte Oberton über fs/2 und kommt mit umgekehrtem Vorzeichen zurück
    assert!(lage(3, K_10K).1 && ab.gefaltet >= 3);
    bericht("Kubik", &ab);
}

#[test]
fn clip() {
    let geraet = Referenz::Clip { schwelle: 0.5 };
    let mut ab = Abweichung::default();
    for k0 in [K_1K, K_5K, K_10K] {
        for a in [0.25, 0.75, 1.0] {
            pruefen(&geraet, a, k0, &mut ab);
        }
    }
    // unter der Schwelle ist der Ausgang gleich dem Eingang
    let soll = soll::spektrum(&geraet, 0.25, K_1K, M).unwrap();
    assert_eq!(soll[K_1K], 0.25);
    assert_eq!(soll.iter().filter(|x| **x != 0.0).count(), 1);
    assert!(ab.gefaltet >= 12);
    bericht("Clip", &ab);
}

#[test]
fn tanh() {
    let mut ab = Abweichung::default();
    for drive in [1.0, 4.0] {
        for k0 in [K_1K, K_5K, K_10K] {
            for a in [0.1, 0.5, 1.0] {
                pruefen(&Referenz::Tanh { drive }, a, k0, &mut ab);
            }
        }
    }
    assert!(ab.gefaltet >= 12);
    bericht("Tanh", &ab);
}

#[test]
fn durchleitung() {
    let mut ab = Abweichung::default();
    pruefen(&Referenz::Durch, 0.5, K_1K, &mut ab);
    assert!(ab.db <= 1e-6);
}

/// Das ganze Spektrum, nicht nur einzelne Punkte: FFT des Ausgangs gegen das Soll an allen
/// M/2 + 1 Punkten, absolut 10⁻⁸. Zeigt, dass die Faltung jeden Anteil an die richtige Stelle
/// legt und nichts fehlt.
#[test]
fn ganzes_spektrum() {
    let fft = FftPlanner::<f64>::new().plan_fft_forward(M);
    let mut groesste = 0f64;
    for (geraet, a, k0) in [
        (Referenz::Kubik, 1.0, K_10K),
        (Referenz::Clip { schwelle: 0.5 }, 1.0, K_1K),
        (Referenz::Clip { schwelle: 0.5 }, 0.75, K_5K),
        (Referenz::Clip { schwelle: 0.5 }, 1.0, K_10K),
        (Referenz::Tanh { drive: 4.0 }, 1.0, K_5K),
        (Referenz::Tanh { drive: 1.0 }, 0.5, K_10K),
    ] {
        let soll = soll::spektrum(&geraet, a, k0, M).unwrap();
        let mut puffer: Vec<Complex<f64>> = antwort(&geraet, a, k0).iter().map(|x| Complex::new(*x as f64, 0.0)).collect();
        fft.process(&mut puffer);
        for j in 0..=M / 2 {
            // Σ w·e^(−j2πjn/M) = (M/2)·(c − j·s) für 0 < j < M/2
            let teiler = if j == 0 || j == M / 2 { M as f64 } else { M as f64 / 2.0 };
            let (s, c) = (-puffer[j].im / teiler, puffer[j].re / teiler);
            let fehler = (s - soll[j]).abs().max(c.abs());
            groesste = groesste.max(fehler);
            assert!(fehler <= 1e-8, "{geraet:?} a={a} k0={k0} Punkt {j}: Sinus {s:e} (Soll {:e}), Cosinus {c:e}", soll[j]);
        }
    }
    println!("Verzerrer ganzes Spektrum (32769 Punkte je Fall): größter absoluter Fehler {groesste:.3e}");
}

/// Beleg für die numerische Integration beim Tanh: Mit doppelt so vielen Stützstellen ändert
/// sich kein Koeffizient um mehr als 10⁻¹⁴, und die Koeffizienten setzen die Kennlinie wieder
/// zusammen.
#[test]
fn tanh_integration_ist_genau() {
    let mut groesste = 0f64;
    let mut groesste_reihe = 0f64;
    for ga in [0.05, 0.1, 0.5, 1.0, 2.0, 4.0, 10.0, 40.0] {
        let k = soll::tanh_stuetzstellen(ga);
        let b = soll::tanh_koeffizienten(ga, k);
        let doppelt = soll::tanh_koeffizienten(ga, 2 * k);
        assert_eq!(b.len(), k);
        for m in 0..k {
            let d = (b[m] - doppelt[m]).abs();
            groesste = groesste.max(d);
            assert!(d < 1e-14, "ga={ga}, K={k}, Ordnung {m}: {:e} gegen {:e}", b[m], doppelt[m]);
        }
        // jenseits von K ist nichts mehr da
        assert!(doppelt[k..].iter().all(|x| x.abs() < 1e-14), "ga={ga}: Koeffizienten jenseits von K={k}");
        // Probe an der Kennlinie selbst: Σ b_m·sin(mθ) = tanh(ga·sin θ)
        for i in 1..40 {
            let t = PI * i as f64 / 40.3;
            let reihe: f64 = (1..k).step_by(2).map(|m| b[m] * (m as f64 * t).sin()).sum();
            let d = (reihe - (ga * t.sin()).tanh()).abs();
            groesste_reihe = groesste_reihe.max(d);
            assert!(d < 1e-12, "ga={ga}, θ={t}: Reihe {reihe}, Kennlinie {}", (ga * t.sin()).tanh());
        }
    }
    println!("Tanh     Verdoppeln der Stützstellen ändert die Koeffizienten um höchstens {groesste:.3e}; Reihe gegen Kennlinie höchstens {groesste_reihe:.3e}");
    // kleiner Pegel: b1 ≈ ga, b3 ≈ ga³/12 (Reihe von tanh)
    let b = soll::tanh_koeffizienten(0.01, soll::tanh_stuetzstellen(0.01));
    assert!((b[1] - (0.01 - 0.01f64.powi(3) / 4.0)).abs() < 1e-11);
    assert!((b[3] - 0.01f64.powi(3) / 12.0).abs() < 1e-11);
}

/// Geräte mit Gedächtnis haben kein Sollspektrum.
#[test]
fn spektrum_nur_fuer_statische_geraete() {
    assert!(soll::spektrum(&Referenz::Glocke { f0: 1000.0, q: 1.0, gain_db: 6.0 }, 1.0, K_1K, M).is_none());
    assert!(soll::spektrum(&Referenz::Verzoegerung { samples: 3 }, 1.0, K_1K, M).is_none());
    assert!(soll::spektrum(&Referenz::Kompressor { schwelle_db: -18.0, ratio: 4.0, knie_db: 6.0, attack_s: 0.01, release_s: 0.1, aufholung_db: 0.0, periode: 48 }, 1.0, K_1K, M).is_none());
}
