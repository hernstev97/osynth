//! Lineare Prüfgeräte gegen ihre Sollkurve (OSY-63, Paket Referenz).
//!
//! Das Gerät rechnet seine Impulsantwort im Zeitbereich (32 Bit am Ausgang). Eine direkte
//! Fourier-Summe an 20 Frequenzen im Hörbereich ergibt den gemessenen Frequenzgang, der gegen
//! `soll::frequenzgang` (Übertragungsfunktion der Koeffizienten) steht. Grenzen aus
//! `docs/messplatz-toleranzen.md`, Abschnitt 3: 0,001 dB und 0,01° (wo Soll ≥ −40 dB),
//! absolut 10⁻⁶ überall.
//!
//! Dazu zwei Proben der Sollkurve selbst, auf Wegen ohne die Biquad-Koeffizienten:
//! die geschlossene Betragsformel des bilinear transformierten Butterworth und die Rechnung über
//! Pole und Nullstellen, wie `scipy.signal.butter` sie macht.
use osynth_messplatz::aufnahme::Stereo;
use osynth_messplatz::kandidat::Kandidat;
use osynth_messplatz::referenz::filter::kette;
use osynth_messplatz::referenz::{Referenz, ReferenzKandidat};
use osynth_messplatz::soll;
use rustfft::num_complex::Complex;
use std::f64::consts::PI;

type C = Complex<f64>;

const RATEN: [u32; 3] = [44100, 48000, 96000];

/// 20 Frequenzen von 20 Hz bis 20 kHz, gleichmäßig im Logarithmus.
fn frequenzen() -> Vec<f64> {
    (0..20).map(|i| 20.0 * 1000f64.powf(i as f64 / 19.0)).collect()
}

/// Impulsantwort des Geräts, so lang gerechnet, bis sie abgeklungen ist: Die letzten 10 % tragen
/// höchstens −140 dB der Gesamtenergie (Grenze aus den Toleranzen).
fn impulsantwort(geraet: &Referenz, abtastrate: u32) -> Vec<f32> {
    let mut k = ReferenzKandidat::versuchen(geraet.clone(), abtastrate, 4096).expect("gültiges Gerät");
    let stueck = 16384;
    let mut h: Vec<f32> = Vec::new();
    loop {
        let mut ein = Stereo::stille(stueck);
        if h.is_empty() {
            ein.l[0] = 1.0;
            ein.r[0] = 1.0;
        }
        let aus = k.rechnen(&ein).unwrap();
        assert_eq!(aus.l, aus.r, "beide Kanäle rechnen dasselbe");
        h.extend_from_slice(&aus.l);
        let energie = |v: &[f32]| v.iter().map(|x| (*x as f64).powi(2)).sum::<f64>();
        let ende = energie(&h[h.len() - h.len() / 10..]);
        if ende <= 1e-14 * energie(&h) && h.len() >= 2 * stueck {
            return h;
        }
        assert!(h.len() < 1 << 22, "Impulsantwort von {geraet:?} klingt nicht ab");
    }
}

/// Σ h[n]·e^(−jωn) bei ω = 2π·f/fs, von hinten nach vorn aufsummiert (Horner).
fn fourier(h: &[f32], f: f64, abtastrate: u32) -> C {
    let w = 2.0 * PI * f / abtastrate as f64;
    let z1 = C::new(w.cos(), -w.sin());
    h.iter().rev().fold(C::new(0.0, 0.0), |acc, x| acc * z1 + *x as f64)
}

fn db(x: f64) -> f64 {
    20.0 * x.log10()
}

fn winkel_differenz(a: C, b: C) -> f64 {
    (a * b.conj()).arg().to_degrees()
}

#[derive(Default, Clone, Copy)]
struct Abweichung {
    db: f64,
    grad: f64,
    absolut: f64,
    punkte: usize,
}

impl Abweichung {
    fn dazu(&mut self, o: Abweichung) {
        self.db = self.db.max(o.db);
        self.grad = self.grad.max(o.grad);
        self.absolut = self.absolut.max(o.absolut);
        self.punkte += o.punkte;
    }
}

/// Gerät gegen Soll an allen Frequenzen unter fs/2; prüft die Grenzen und gibt die größten
/// Abweichungen zurück.
fn vergleichen(geraet: &Referenz, abtastrate: u32) -> Abweichung {
    let f: Vec<f64> = frequenzen().into_iter().filter(|f| *f < abtastrate as f64 / 2.0).collect();
    let soll = soll::frequenzgang(geraet, abtastrate, &f).expect("lineares Gerät");
    let h = impulsantwort(geraet, abtastrate);
    let mut a = Abweichung::default();
    for (f, s) in f.iter().zip(&soll) {
        let s = C::new(s.0, s.1);
        let m = fourier(&h, *f, abtastrate);
        let absolut = (m - s).norm();
        assert!(absolut <= 1e-6, "{geraet:?} bei {abtastrate} Hz, {f:.1} Hz: absoluter Fehler {absolut:e}");
        a.absolut = a.absolut.max(absolut);
        if db(s.norm()) >= -40.0 {
            let d = (db(m.norm()) - db(s.norm())).abs();
            let g = winkel_differenz(m, s).abs();
            assert!(d <= 0.001, "{geraet:?} bei {abtastrate} Hz, {f:.1} Hz: Betrag weicht {d:e} dB ab");
            assert!(g <= 0.01, "{geraet:?} bei {abtastrate} Hz, {f:.1} Hz: Phase weicht {g:e}° ab");
            a.db = a.db.max(d);
            a.grad = a.grad.max(g);
            a.punkte += 1;
        }
    }
    a
}

fn bericht(name: &str, a: Abweichung) {
    println!("{name:<14} größte Abweichung Gerät gegen Soll: {:.3e} dB, {:.3e}°, absolut {:.3e} ({} Punkte ab −40 dB)", a.db, a.grad, a.absolut, a.punkte);
}

#[test]
fn durchleitung_und_verzoegerung() {
    let mut gesamt = Abweichung::default();
    for fs in RATEN {
        for geraet in [Referenz::Durch, Referenz::Verzoegerung { samples: 1 }, Referenz::Verzoegerung { samples: 64 }, Referenz::Verzoegerung { samples: 1000 }, Referenz::Verzoegerung { samples: 4097 }] {
            let a = vergleichen(&geraet, fs);
            assert!(a.db <= 1e-9 && a.absolut <= 1e-9, "{geraet:?} bei {fs} Hz: {:e} dB, absolut {:e}", a.db, a.absolut);
            gesamt.dazu(a);
            // die Impulsantwort ist genau ein Sample an der Stelle N
            let h = impulsantwort(&geraet, fs);
            let n = geraet.latenz() as usize;
            assert!(h.iter().enumerate().all(|(i, x)| *x == if i == n { 1.0 } else { 0.0 }), "{geraet:?}");
        }
    }
    bericht("Verzögerung", gesamt);
}

#[test]
fn glocke() {
    let mut gesamt = Abweichung::default();
    for fs in RATEN {
        for (f0, q, gain_db) in [(1000.0, 0.71, 6.0), (100.0, 4.0, -12.0), (8000.0, 2.0, 12.0), (30.0, 1.0, 3.0), (15000.0, 8.0, -18.0)] {
            gesamt.dazu(vergleichen(&Referenz::Glocke { f0, q, gain_db }, fs));
        }
    }
    bericht("Glocke", gesamt);
}

#[test]
fn tiefen_shelf() {
    let mut gesamt = Abweichung::default();
    for fs in RATEN {
        for (f0, q, gain_db) in [(200.0, 0.71, 6.0), (1000.0, 1.0, -9.0), (5000.0, 0.5, 12.0), (60.0, 1.2, -15.0)] {
            gesamt.dazu(vergleichen(&Referenz::TiefenShelf { f0, q, gain_db }, fs));
        }
    }
    bericht("Tiefen-Shelf", gesamt);
}

#[test]
fn hoehen_shelf() {
    let mut gesamt = Abweichung::default();
    for fs in RATEN {
        for (f0, q, gain_db) in [(200.0, 0.71, 6.0), (1000.0, 1.0, -9.0), (5000.0, 0.5, 12.0), (12000.0, 1.2, -15.0)] {
            gesamt.dazu(vergleichen(&Referenz::HoehenShelf { f0, q, gain_db }, fs));
        }
    }
    bericht("Höhen-Shelf", gesamt);
}

#[test]
fn hochpass_alle_ordnungen() {
    let mut gesamt = Abweichung::default();
    for fs in RATEN {
        for f0 in [40.0, 1000.0, 10000.0] {
            for ordnung in [1, 2, 4, 8] {
                gesamt.dazu(vergleichen(&Referenz::Hochpass { f0, ordnung }, fs));
            }
        }
    }
    bericht("Hochpass", gesamt);
}

#[test]
fn tiefpass_alle_ordnungen() {
    let mut gesamt = Abweichung::default();
    for fs in RATEN {
        for f0 in [40.0, 1000.0, 10000.0] {
            for ordnung in [1, 2, 4, 8] {
                gesamt.dazu(vergleichen(&Referenz::Tiefpass { f0, ordnung }, fs));
            }
        }
    }
    bericht("Tiefpass", gesamt);
}

/// Frequenzen des Messrasters aus dem Verfahren (24 je Oktave ab 10 Hz) bis unter fs/2.
fn raster(abtastrate: u32) -> Vec<f64> {
    (0..).map(|i| 10.0 * 2f64.powf(i as f64 / 24.0)).take_while(|f| *f < abtastrate as f64 / 2.0).collect()
}

/// 1 dB als relative Änderung des Betrags: 20/ln 10.
const DB_JE_RELATIV: f64 = 8.685889638065035;

/// Wie weit die Sollkurve (aus den gerundeten 64-Bit-Koeffizienten der Biquads) von der idealen
/// Butterworth-Kurve abweichen darf, als relativer Fehler.
///
/// Bei tiefem f0 liegen die Pole dicht bei z = 1: a1 ist fast −2, a2 fast 1, und der Nenner
/// 1 + a1 + a2 = 4K²/a0 mit K = tan(π·f0/fs) ist winzig gegen die Koeffizienten. Die Rundung von
/// a1 und a2 auf 64 Bit (etwa 10⁻¹⁶) verschiebt die Kurve deshalb um etwa 10⁻¹⁶/K². Das ist
/// keine Ungenauigkeit der Sollrechnung, sondern die Antwort, die das Gerät mit diesen
/// Koeffizienten wirklich hat. Gemessen: bis 5 · 10⁻¹⁷/K²; die Grenze lässt Faktor 6 Luft.
fn rundungsgrenze(f0: f64, abtastrate: u32) -> f64 {
    let k = (PI * f0 / abtastrate as f64).tan();
    1e-12 + 3e-16 / (k * k)
}

/// Sollkurve gegen die geschlossene Betragsformel des bilinear transformierten Butterworth:
/// |H|² = 1 / (1 + (tan(ω/2)/tan(ωc/2))^(2n)) für den Tiefpass, Kehrwert des Arguments für den
/// Hochpass. Die Formel kennt keine Koeffizienten.
#[test]
fn butterworth_gegen_betragsformel() {
    let mut groesste = 0f64;
    for fs in RATEN {
        for f0 in [20.0, 40.0, 100.0, 1000.0, 10000.0, 20000.0] {
            for ordnung in [1u32, 2, 4, 8] {
                for hochpass in [false, true] {
                    let geraet = if hochpass { Referenz::Hochpass { f0, ordnung } } else { Referenz::Tiefpass { f0, ordnung } };
                    let f = raster(fs);
                    let soll = soll::frequenzgang(&geraet, fs, &f).unwrap();
                    for (f, s) in f.iter().zip(&soll) {
                        let verhaeltnis = (PI * f / fs as f64).tan() / (PI * f0 / fs as f64).tan();
                        let verhaeltnis = if hochpass { 1.0 / verhaeltnis } else { verhaeltnis };
                        let formel_db = -10.0 * (1.0 + verhaeltnis.powi(2 * ordnung as i32)).log10();
                        if formel_db < -200.0 {
                            continue;
                        }
                        let d = (db(s.0.hypot(s.1)) - formel_db).abs();
                        groesste = groesste.max(d);
                        let grenze = rundungsgrenze(f0, fs) * DB_JE_RELATIV;
                        assert!(d <= grenze, "{geraet:?} bei {fs} Hz, {f:.2} Hz: Soll {:.12} dB, Formel {formel_db:.12} dB (Grenze {grenze:e} dB)", db(s.0.hypot(s.1)));
                    }
                }
            }
        }
    }
    println!("Butterworth    Sollkurve gegen Betragsformel: größte Abweichung {groesste:.3e} dB (Soll ≥ −200 dB)");
}

/// Sollkurve gegen die Rechnung über Pole und Nullstellen, wie `scipy.signal.butter` sie macht
/// (`buttap`, Vorverzerrung, `lp2lp_zpk`/`lp2hp_zpk`, `bilinear_zpk`): analoge Pole
/// −e^(jπm/(2n)) für m = −n+1, −n+3, …, n−1; mit K = tan(π·f0/fs) liegen die digitalen Pole beim
/// Tiefpass auf (1 + K·p)/(1 − K·p), beim Hochpass auf (p + K)/(p − K); n Nullstellen bei −1
/// bzw. +1; Verstärkung 1 bei 0 Hz bzw. fs/2.
#[test]
fn butterworth_gegen_pole_und_nullstellen() {
    let mut groesste_db = 0f64;
    let mut groesste_grad = 0f64;
    // dasselbe ohne die Fälle mit sehr tiefem f0 (K < 0,002, also unter 61 Hz bei 96 kHz)
    let mut groesste_db_normal = 0f64;
    let mut groesste_grad_normal = 0f64;
    for fs in RATEN {
        for f0 in [20.0, 40.0, 100.0, 1000.0, 10000.0, 20000.0] {
            for n in [1u32, 2, 4, 8] {
                for hochpass in [false, true] {
                    let geraet = if hochpass { Referenz::Hochpass { f0, ordnung: n } } else { Referenz::Tiefpass { f0, ordnung: n } };
                    let k = (PI * f0 / fs as f64).tan();
                    let pole: Vec<C> = (0..n)
                        .map(|i| {
                            let m = 2.0 * i as f64 - n as f64 + 1.0;
                            let p = -C::from_polar(1.0, PI * m / (2.0 * n as f64));
                            if hochpass { (p + k) / (p - k) } else { (1.0 + k * p) / (1.0 - k * p) }
                        })
                        .collect();
                    let nullstelle = if hochpass { 1.0 } else { -1.0 };
                    // Verstärkung 1 am Bezugspunkt z = −nullstelle
                    let bezug = C::new(-nullstelle, 0.0);
                    let verstaerkung = pole.iter().fold(C::new(1.0, 0.0), |a, p| a * (bezug - p) / (bezug - nullstelle));
                    let f = raster(fs);
                    let soll = soll::frequenzgang(&geraet, fs, &f).unwrap();
                    for (f, s) in f.iter().zip(&soll) {
                        let x = f / fs as f64;
                        let z = C::from_polar(1.0, 2.0 * PI * x);
                        // z − 1 und z + 1 aus dem halben Winkel, damit die Probe selbst nichts auslöscht
                        let (sh, ch) = (PI * x).sin_cos();
                        let abstand = if hochpass { C::new(-2.0 * sh * sh, 2.0 * sh * ch) } else { C::new(2.0 * ch * ch, 2.0 * sh * ch) };
                        let h = pole.iter().fold(verstaerkung, |a, p| a * abstand / (z - p));
                        if db(h.norm()) < -200.0 {
                            continue;
                        }
                        let s = C::new(s.0, s.1);
                        let d = (db(s.norm()) - db(h.norm())).abs();
                        let g = winkel_differenz(s, h).abs();
                        groesste_db = groesste_db.max(d);
                        groesste_grad = groesste_grad.max(g);
                        let grenze = rundungsgrenze(f0, fs);
                        assert!(d <= grenze * DB_JE_RELATIV && g <= grenze.to_degrees(), "{geraet:?} bei {fs} Hz, {f:.2} Hz: {d:e} dB, {g:e}° (Grenze {grenze:e} relativ)");
                        if k >= 0.002 {
                            groesste_db_normal = groesste_db_normal.max(d);
                            groesste_grad_normal = groesste_grad_normal.max(g);
                        }
                    }
                }
            }
        }
    }
    println!("Butterworth    Sollkurve gegen Pole und Nullstellen: größte Abweichung {groesste_db:.3e} dB, {groesste_grad:.3e}° (Soll ≥ −200 dB)");
    println!("Butterworth    dasselbe ohne sehr tiefes f0 (tan(π·f0/fs) ≥ 0,002): {groesste_db_normal:.3e} dB, {groesste_grad_normal:.3e}°");
    assert!(groesste_db_normal <= 1e-9 && groesste_grad_normal <= 1e-9, "Grenze Rust gegen scipy aus den Toleranzen (10⁻⁹ dB, 10⁻⁹°)");
}

/// Die Cookbook-Filter haben bei f0 genau die verlangte Verstärkung: Glocke `gain_db`, Shelves
/// die Hälfte; weit weg von f0 ist die Glocke 0 dB, der Shelf 0 dB bzw. `gain_db`.
#[test]
fn cookbook_eckwerte() {
    for fs in RATEN {
        for (f0, q, gain_db) in [(1000.0, 0.71, 6.0), (300.0, 2.0, -12.0)] {
            let bei = |g: &Referenz, f: f64| {
                let h = soll::frequenzgang(g, fs, &[f]).unwrap()[0];
                db(h.0.hypot(h.1))
            };
            let glocke = Referenz::Glocke { f0, q, gain_db };
            assert!((bei(&glocke, f0) - gain_db).abs() < 1e-10);
            assert!(bei(&glocke, 1e-3).abs() < 1e-6);
            let tief = Referenz::TiefenShelf { f0, q, gain_db };
            assert!((bei(&tief, f0) - gain_db / 2.0).abs() < 1e-10);
            assert!((bei(&tief, 1e-3) - gain_db).abs() < 1e-6);
            let hoch = Referenz::HoehenShelf { f0, q, gain_db };
            assert!((bei(&hoch, f0) - gain_db / 2.0).abs() < 1e-10);
            assert!(bei(&hoch, 1e-3).abs() < 1e-6);
            assert!((bei(&hoch, fs as f64 / 2.0 - 1e-3) - gain_db).abs() < 1e-6);
        }
    }
}

/// Nichtlineare Geräte haben keinen Frequenzgang, ungültige auch nicht.
#[test]
fn frequenzgang_nur_fuer_lineare_geraete() {
    let f = [1000.0];
    assert!(soll::frequenzgang(&Referenz::Kubik, 48000, &f).is_none());
    assert!(soll::frequenzgang(&Referenz::Clip { schwelle: 0.5 }, 48000, &f).is_none());
    assert!(soll::frequenzgang(&Referenz::Tanh { drive: 1.0 }, 48000, &f).is_none());
    assert!(soll::frequenzgang(&Referenz::Tiefpass { f0: 30000.0, ordnung: 2 }, 48000, &f).is_none());
    assert!(soll::frequenzgang(&Referenz::Tiefpass { f0: 1000.0, ordnung: 3 }, 48000, &f).is_none());
    assert_eq!(soll::frequenzgang(&Referenz::Durch, 48000, &f), Some(vec![(1.0, 0.0)]));
}

/// Bekannte Zahlen aus der Dokumentation von scipy: `butter(2, 0.5)` (Grenzfrequenz fs/4) ergibt
/// b = [0.29289322, 0.58578644, 0.29289322], a = [1, 0, 0.17157288]; als Hochpass dieselben
/// Zahlen mit b1 negativ; `butter(1, 0.5)` ergibt b = [0.5, 0.5], a = [1, 0].
#[test]
fn butterworth_koeffizienten_wie_scipy() {
    let b0 = 1.0 / (2.0 + 2f64.sqrt());
    let a2 = (2.0 - 2f64.sqrt()) / (2.0 + 2f64.sqrt());
    assert!((b0 - 0.29289322).abs() < 5e-9 && (a2 - 0.17157288).abs() < 5e-9);
    let nah = |x: f64, y: f64| (x - y).abs() < 1e-15;
    let k = kette(&Referenz::Tiefpass { f0: 12000.0, ordnung: 2 }, 48000).unwrap().unwrap();
    let [a] = k.abschnitte() else { panic!("ein Abschnitt") };
    assert!(nah(a.b0, b0) && nah(a.b1, 2.0 * b0) && nah(a.b2, b0) && nah(a.a1, 0.0) && nah(a.a2, a2), "{a:?}");
    let k = kette(&Referenz::Hochpass { f0: 12000.0, ordnung: 2 }, 48000).unwrap().unwrap();
    let [a] = k.abschnitte() else { panic!("ein Abschnitt") };
    assert!(nah(a.b0, b0) && nah(a.b1, -2.0 * b0) && nah(a.b2, b0) && nah(a.a1, 0.0) && nah(a.a2, a2), "{a:?}");
    let k = kette(&Referenz::Tiefpass { f0: 12000.0, ordnung: 1 }, 48000).unwrap().unwrap();
    let [a] = k.abschnitte() else { panic!("ein Abschnitt") };
    assert!(nah(a.b0, 0.5) && nah(a.b1, 0.5) && a.b2 == 0.0 && nah(a.a1, 0.0) && a.a2 == 0.0, "{a:?}");
    // Anzahl der Abschnitte je Ordnung; kein Filter, keine Kette
    for (ordnung, n) in [(1, 1), (2, 1), (4, 2), (8, 4)] {
        assert_eq!(kette(&Referenz::Hochpass { f0: 1000.0, ordnung }, 48000).unwrap().unwrap().abschnitte().len(), n);
    }
    assert_eq!(kette(&Referenz::Kubik, 48000), Ok(None));
    assert!(kette(&Referenz::Hochpass { f0: 1000.0, ordnung: 3 }, 48000).is_err());
}
