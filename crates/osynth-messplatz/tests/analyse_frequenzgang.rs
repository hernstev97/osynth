//! Frequenzgang (Verfahren 1 und 2) gegen Geräte mit bekannter Antwort: Durchleitung,
//! Verzögerung, Biquad. Die Geräte stehen hier im Test und rechnen in 64 Bit.
use osynth_messplatz::analyse::auswerten;
use osynth_messplatz::aufnahme::Plan;
use osynth_messplatz::ergebnis::{Ergebnis, Frequenzgang};
use osynth_messplatz::kandidat::FnKandidat;
use osynth_messplatz::messung::{aufnehmen, plan_impuls, plan_impuls_laenge, plan_sweep, plan_sweep_dauer};
use osynth_messplatz::wickeln;
use rustfft::num_complex::Complex;
use std::collections::VecDeque;
use std::f64::consts::PI;

type Geraet = Box<dyn FnMut(&mut [f32], &mut [f32])>;

/// Kandidat aus einer Rechnung je Sample mit eigenem Zustand je Kanal.
fn kandidat<S: 'static>(fs: u32, latenz: u32, neu: impl Fn() -> S + 'static, schritt: impl Fn(&mut S, f64) -> f64 + Clone + 'static) -> FnKandidat<Geraet> {
    FnKandidat::neu(
        fs,
        512,
        latenz,
        Box::new(move || {
            let (mut links, mut rechts) = (neu(), neu());
            let schritt = schritt.clone();
            Box::new(move |l: &mut [f32], r: &mut [f32]| {
                for v in l.iter_mut() {
                    *v = schritt(&mut links, *v as f64) as f32;
                }
                for v in r.iter_mut() {
                    *v = schritt(&mut rechts, *v as f64) as f32;
                }
            }) as Geraet
        }),
    )
}

fn durchleitung(fs: u32) -> FnKandidat<Geraet> {
    kandidat(fs, 0, || (), |_, x| x)
}

/// y[n] = x[n − N], meldet `gemeldet` Samples Latenz.
fn verzoegerung(fs: u32, n: usize, gemeldet: u32) -> FnKandidat<Geraet> {
    kandidat(
        fs,
        gemeldet,
        move || VecDeque::from(vec![0.0f64; n]),
        |speicher, x| {
            speicher.push_back(x);
            speicher.pop_front().unwrap()
        },
    )
}

/// Biquad, Koeffizienten b0 b1 b2 a1 a2 (a0 = 1).
#[derive(Clone, Copy)]
struct Biquad([f64; 5]);

impl Biquad {
    /// „peakingEQ“ aus dem Audio EQ Cookbook
    fn glocke(fs: f64, f0: f64, q: f64, gain_db: f64) -> Biquad {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * f0 / fs;
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        Biquad([(1.0 + alpha * a) / a0, -2.0 * w0.cos() / a0, (1.0 - alpha * a) / a0, -2.0 * w0.cos() / a0, (1.0 - alpha / a) / a0])
    }
    /// „LPF“ aus dem Audio EQ Cookbook
    fn tiefpass(fs: f64, f0: f64, q: f64) -> Biquad {
        let w0 = 2.0 * PI * f0 / fs;
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b1 = (1.0 - w0.cos()) / a0;
        Biquad([b1 / 2.0, b1, b1 / 2.0, -2.0 * w0.cos() / a0, (1.0 - alpha) / a0])
    }
    /// H(e^(jω)) aus den Koeffizienten
    fn h(&self, fs: f64, f: f64) -> Complex<f64> {
        let [b0, b1, b2, a1, a2] = self.0;
        let z1 = Complex::from_polar(1.0, -2.0 * PI * f / fs);
        let z2 = z1 * z1;
        (b0 + b1 * z1 + b2 * z2) / (1.0 + a1 * z1 + a2 * z2)
    }
    /// transponierte Direktform II in 64 Bit
    fn kandidat(self, fs: u32) -> FnKandidat<Geraet> {
        kandidat(
            fs,
            0,
            || (0.0f64, 0.0f64),
            move |z, x| {
                let [b0, b1, b2, a1, a2] = self.0;
                let y = b0 * x + z.0;
                z.0 = b1 * x - a1 * y + z.1;
                z.1 = b2 * x - a2 * y;
                y
            },
        )
    }
}

fn frequenzgang(kandidat: &mut FnKandidat<Geraet>, plan: Plan) -> Frequenzgang {
    let aufnahme = aufnehmen(kandidat, "test", plan, None).unwrap();
    match auswerten(&aufnahme).unwrap() {
        Ergebnis::Frequenzgang(f) => f,
        anderes => panic!("Frequenzgang erwartet, bekommen: {}", anderes.art()),
    }
}

fn gleich_lang(f: &Frequenzgang) {
    let n = f.bin.len();
    assert!(n > 0);
    assert_eq!(f.frequenz_hz.len(), n);
    assert_eq!(f.betrag_db.len(), n);
    assert_eq!(f.phase_grad.len(), n);
    assert_eq!(f.gruppenlaufzeit_samples.len(), n);
    assert!(f.bin.windows(2).all(|w| w[0] < w[1]));
}

fn groesster(werte: impl Iterator<Item = f64>) -> f64 {
    werte.fold(0.0f64, |a, v| a.max(v.abs()))
}

fn im_hoerbereich(f: &Frequenzgang) -> impl Iterator<Item = usize> + '_ {
    (0..f.bin.len()).filter(|i| f.frequenz_hz[*i] >= 20.0 && f.frequenz_hz[*i] <= 20000.0)
}

#[test]
fn durchleitung_impuls_ist_exakt() {
    for fs in [44100u32, 48000, 96000] {
        let f = frequenzgang(&mut durchleitung(fs), plan_impuls_laenge(fs, fs as usize / 2));
        gleich_lang(&f);
        assert_eq!(f.verfahren, "impuls");
        assert_eq!(f.fft_laenge, (fs as usize / 2).next_power_of_two());
        assert!(f.betrag_db.iter().all(|v| *v == 0.0), "{fs}: Betrag nicht exakt 0 dB");
        assert!(f.phase_grad.iter().all(|v| *v == 0.0), "{fs}: Phase nicht exakt 0°");
        assert!(f.gruppenlaufzeit_samples.iter().all(|v| *v == 0.0), "{fs}: Gruppenlaufzeit nicht exakt 0");
        assert_eq!(f.latenz_spitze, Some(0));
        assert_eq!(f.latenz_bezug, 0);
        assert_eq!(f.abkling_db, Some(-400.0));
        assert_eq!(f.rechts_abweichung_dbfs, -400.0);
        assert_eq!(f.impulsantwort.len(), 2048);
        assert_eq!(f.impulsantwort[0], 1.0);
        assert!(f.impulsantwort[1..].iter().all(|v| *v == 0.0));
        // Raster: erster Punkt bei 10 Hz, Frequenz = k · fs / N
        assert!((f.frequenz_hz[0] - 10.0).abs() < fs as f64 / f.fft_laenge as f64);
        for (k, hz) in f.bin.iter().zip(&f.frequenz_hz) {
            assert_eq!(*hz, *k as f64 * fs as f64 / f.fft_laenge as f64);
        }
        assert!((*f.bin.last().unwrap() as usize) < f.fft_laenge / 2);
    }
}

#[test]
fn hohe_latenz_schneidet_impulsantwort_und_abklingen_ab_latenz() {
    // W9a: Auch bei Latenz >= 2048 oder Latenz > 0,9 · laenge muss `impulsantwort[0]` die
    // Impulsspitze (ab L) zeigen und `abkling_db` -400 dB melden (kein Fehlalarm).
    let fs = 48000u32;
    let plan = plan_impuls_laenge(fs, 16384);
    for latenz in [4096u32, 15000u32] {
        let mut k = osynth_messplatz::referenz::ReferenzKandidat::neu(
            osynth_messplatz::referenz::Referenz::Verzoegerung { samples: latenz },
            fs,
            512,
        );
        let auf = aufnehmen(&mut k, "latenz", plan.clone(), None).unwrap();
        let f = match auswerten(&auf).unwrap() {
            Ergebnis::Frequenzgang(f) => f,
            anderes => panic!("Frequenzgang erwartet, bekommen: {}", anderes.art()),
        };
        assert_eq!(f.latenz_bezug, latenz);
        assert_eq!(f.latenz_spitze, Some(latenz));
        assert_eq!(f.abkling_db, Some(-400.0), "Latenz {latenz}: falscher Abkling-Wert");
        assert_eq!(f.impulsantwort.len(), 2048);
        assert!((f.impulsantwort[0] - 1.0).abs() < 1e-6, "Latenz {latenz}: Spitze fehlt in impulsantwort[0]");
        assert!(f.impulsantwort[1..].iter().all(|v| v.abs() < 1e-6));
    }
}

#[test]
fn durchleitung_sweep() {
    let fs = 48000;
    let f = frequenzgang(&mut durchleitung(fs), plan_sweep(fs));
    gleich_lang(&f);
    assert_eq!(f.verfahren, "sweep");
    assert_eq!(f.latenz_spitze, None);
    assert_eq!(f.abkling_db, None);
    assert!(f.impulsantwort.is_empty());
    let betrag = groesster(f.betrag_db.iter().copied());
    let phase = groesster(f.phase_grad.iter().copied());
    let laufzeit = groesster(f.gruppenlaufzeit_samples.iter().copied());
    println!("MESSWERT Durchleitung Sweep: Betrag {betrag:e} dB, Phase {phase:e} °, Gruppenlaufzeit {laufzeit:e} Samples, {} Punkte", f.bin.len());
    assert!(betrag <= 1e-6 && phase <= 1e-6 && laufzeit <= 1e-6);
    // Der Sweep endet bei 0,49 · fs: darüber hat das Testsignal keine Energie, die Punkte fallen weg.
    let mit_impuls = frequenzgang(&mut durchleitung(fs), plan_impuls_laenge(fs, f.fft_laenge));
    assert_eq!(mit_impuls.fft_laenge, f.fft_laenge);
    assert!(f.bin.len() < mit_impuls.bin.len(), "kein Punkt ist aus dem Raster gefallen");
    assert!(f.bin.iter().all(|k| mit_impuls.bin.contains(k)));
    assert!(*f.frequenz_hz.last().unwrap() > 20000.0 && *f.frequenz_hz.last().unwrap() < 0.4901 * fs as f64);
    assert!(f.frequenz_hz[0] < 20.0);
}

#[test]
fn verzoegerung_impuls() {
    let (mut phase_max, mut laufzeit_max, mut betrag_max, mut gerade_max) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for fs in [44100u32, 48000, 96000] {
        for n in [1usize, 64, 1000, 4097] {
            let f = frequenzgang(&mut verzoegerung(fs, n, n as u32), plan_impuls_laenge(fs, 16384));
            gleich_lang(&f);
            assert_eq!(f.latenz_bezug, n as u32);
            assert_eq!(f.latenz_spitze, Some(n as u32), "{fs} Hz, {n} Samples");
            assert_eq!(f.fft_laenge, (16384 + n).next_power_of_two());
            betrag_max = betrag_max.max(groesster(f.betrag_db.iter().copied()));
            phase_max = phase_max.max(groesster(im_hoerbereich(&f).map(|i| f.phase_grad[i])));
            laufzeit_max = laufzeit_max.max(groesster(im_hoerbereich(&f).map(|i| f.gruppenlaufzeit_samples[i] - n as f64)));

            // Dasselbe Gerät ohne gemeldete Latenz: die Phase ist die Gerade −360° · f · N / fs.
            let ohne = frequenzgang(&mut verzoegerung(fs, n, 0), plan_impuls_laenge(fs, 16384 + n));
            assert_eq!(ohne.latenz_spitze, Some(n as u32));
            assert_eq!(ohne.fft_laenge, f.fft_laenge);
            gerade_max = gerade_max.max(groesster(im_hoerbereich(&ohne).map(|i| {
                let rest = (ohne.bin[i] as u64 * n as u64) % ohne.fft_laenge as u64;
                wickeln(ohne.phase_grad[i] + 360.0 * rest as f64 / ohne.fft_laenge as f64)
            })));
        }
    }
    println!("MESSWERT Verzögerung Impuls: Betrag {betrag_max:e} dB, Phase nach Abzug {phase_max:e} °, Phase gegen Gerade {gerade_max:e} °, Gruppenlaufzeit {laufzeit_max:e} Samples");
    assert!(betrag_max <= 1e-9, "Betrag {betrag_max:e}");
    assert!(phase_max <= 1e-6, "Phase {phase_max:e}");
    assert!(gerade_max <= 1e-6, "Gerade {gerade_max:e}");
    assert!(laufzeit_max <= 1e-6, "Gruppenlaufzeit {laufzeit_max:e}");
}

#[test]
fn verzoegerung_sweep_mit_latenz() {
    let fs = 48000;
    let n = 1000usize;
    let f = frequenzgang(&mut verzoegerung(fs, n, n as u32), plan_sweep_dauer(fs, fs as usize, fs as usize / 4));
    gleich_lang(&f);
    assert_eq!(f.latenz_bezug, n as u32);
    let betrag = groesster(im_hoerbereich(&f).map(|i| f.betrag_db[i]));
    let phase = groesster(im_hoerbereich(&f).map(|i| f.phase_grad[i]));
    let laufzeit = groesster(im_hoerbereich(&f).map(|i| f.gruppenlaufzeit_samples[i] - n as f64));
    println!("MESSWERT Verzögerung Sweep (L = {n}): Betrag {betrag:e} dB, Phase {phase:e} °, Gruppenlaufzeit {laufzeit:e} Samples");
    assert!(betrag <= 1e-6 && phase <= 1e-6 && laufzeit <= 1e-6);
}

/// Größte Abweichung von Betrag (dB) und Phase (°) gegen H aus den Koeffizienten, im
/// Hörbereich und nur wo das Soll ≥ −40 dB ist; dazu der größte absolute Fehler |H − Soll|.
fn gegen_soll(f: &Frequenzgang, filter: &Biquad, fs: f64) -> (f64, f64, f64) {
    let (mut betrag, mut phase, mut absolut) = (0.0f64, 0.0f64, 0.0f64);
    let mut gezaehlt = 0;
    for i in im_hoerbereich(f) {
        let soll = filter.h(fs, f.frequenz_hz[i]);
        let gemessen = Complex::from_polar(10f64.powf(f.betrag_db[i] / 20.0), f.phase_grad[i].to_radians());
        absolut = absolut.max((gemessen - soll).norm());
        if 20.0 * soll.norm().log10() >= -40.0 {
            betrag = betrag.max((f.betrag_db[i] - 20.0 * soll.norm().log10()).abs());
            phase = phase.max(wickeln(f.phase_grad[i] - soll.arg().to_degrees()).abs());
            gezaehlt += 1;
        }
    }
    assert!(gezaehlt > 100);
    (betrag, phase, absolut)
}

#[test]
fn biquad_impuls_und_sweep() {
    for fs in [44100u32, 48000, 96000] {
        let filter = [
            ("Glocke 1 kHz +6 dB Q 1,4", Biquad::glocke(fs as f64, 1000.0, 1.4, 6.0)),
            ("Glocke 100 Hz −12 dB Q 4", Biquad::glocke(fs as f64, 100.0, 4.0, -12.0)),
            ("Tiefpass 1 kHz Q 0,707", Biquad::tiefpass(fs as f64, 1000.0, std::f64::consts::FRAC_1_SQRT_2)),
        ];
        for (name, b) in filter {
            let impuls = frequenzgang(&mut b.kandidat(fs), plan_impuls_laenge(fs, fs as usize));
            gleich_lang(&impuls);
            let (betrag, phase, absolut) = gegen_soll(&impuls, &b, fs as f64);
            println!("MESSWERT {fs} Hz {name}, Impuls: Betrag {betrag:e} dB, Phase {phase:e} °, absolut {absolut:e}, Abklingen {:.1} dB", impuls.abkling_db.unwrap());
            assert!(betrag <= 0.001 && phase <= 0.01 && absolut <= 1e-6, "{fs} {name} Impuls: {betrag:e} dB, {phase:e} °, {absolut:e}");
            assert!(impuls.abkling_db.unwrap() <= -140.0, "{fs} {name}: Antwort abgeschnitten ({} dB)", impuls.abkling_db.unwrap());

            // Gruppenlaufzeit gegen die Ableitung der Sollphase (Differenz über einen kleinen Schritt)
            let laufzeit = groesster(im_hoerbereich(&impuls).filter(|i| impuls.betrag_db[*i] >= -40.0).map(|i| {
                let hz = impuls.frequenz_hz[i];
                let schritt = 1e-3;
                let d_phase = (b.h(fs as f64, hz + schritt) / b.h(fs as f64, hz - schritt)).arg();
                let soll = -d_phase / (2.0 * PI * 2.0 * schritt / fs as f64);
                impuls.gruppenlaufzeit_samples[i] - soll
            }));
            println!("MESSWERT {fs} Hz {name}, Impuls: Gruppenlaufzeit {laufzeit:e} Samples");
            assert!(laufzeit <= 1e-3, "{fs} {name}: Gruppenlaufzeit {laufzeit:e}");

            if fs == 48000 {
                let sweep = frequenzgang(&mut b.kandidat(fs), plan_sweep_dauer(fs, 2 * fs as usize, fs as usize));
                gleich_lang(&sweep);
                let (betrag, phase, absolut) = gegen_soll(&sweep, &b, fs as f64);
                println!("MESSWERT {fs} Hz {name}, Sweep: Betrag {betrag:e} dB, Phase {phase:e} °, absolut {absolut:e}");
                assert!(betrag <= 0.001 && phase <= 0.01 && absolut <= 1e-6, "{fs} {name} Sweep: {betrag:e} dB, {phase:e} °, {absolut:e}");
            }
        }
    }
}

#[test]
fn rechter_kanal_weicht_ab() {
    // rechts anderthalbmal so laut: rechts_abweichung nennt den größten Unterschied der Antworten
    let fs = 48000;
    let mut k: FnKandidat<Geraet> = FnKandidat::neu(
        fs,
        512,
        0,
        Box::new(|| {
            Box::new(|_l: &mut [f32], r: &mut [f32]| {
                for v in r.iter_mut() {
                    *v *= 1.5;
                }
            }) as Geraet
        }),
    );
    let f = frequenzgang(&mut k, plan_impuls_laenge(fs, 4096));
    // links 0,25, rechts 0,375: Unterschied 0,125 = −18,06 dBFS
    assert!((f.rechts_abweichung_dbfs - 20.0 * 0.125f64.log10()).abs() < 1e-12);
    assert!(f.betrag_db.iter().all(|v| *v == 0.0));
}

#[test]
fn impuls_vier_sekunden_bei_96_khz_ist_schnell() {
    let fs = 96000;
    let aufnahme = aufnehmen(&mut durchleitung(fs), "test", plan_impuls(fs), None).unwrap();
    let beginn = std::time::Instant::now();
    let ergebnis = auswerten(&aufnahme).unwrap();
    let dauer = beginn.elapsed().as_secs_f64();
    println!("MESSWERT Impuls 4 s bei 96 kHz auswerten: {dauer:.3} s");
    let Ergebnis::Frequenzgang(f) = ergebnis else { panic!() };
    assert_eq!(f.fft_laenge, 524288);
    assert!(f.betrag_db.iter().all(|v| *v == 0.0));
    // großzügig, damit ein voll belasteter Rechner den Test nicht kippt
    assert!(dauer < 20.0, "{dauer} s");
}
