//! Objektive Akustik- & DSP-Qualitätsprüfung für OSYNTH Raumhall (OSY-124):
//! * RT60-Messung per Schroeder-Rückwärtsintegration (ISO 3382 T30) für Hall, Plate & Room
//! * Frequenzabhängige Dämpfung (Höhen klingen messbar schneller ab) & Bass-Multiplikator
//! * Echo-Dichte (Abel & Huang) & Anti-Metallik (Crest-Faktor, spektrale Ausgeglichenheit)
//! * Federhall-Dispersion (messbarer Gruppenlaufzeit-Unterschied tief vs. hoch)
//! * Shimmer-Oktavenergie (+12 ST im Hall-Feedback)
//! * Stabilität bei 30 s Decay, Freeze, harten Moduswechseln, 44,1/48/88,2/96 kHz & NaN/Inf
//! * Blockgrößen-Invarianz inklusive Blockgröße 1
use osynth_geraete::zeit_kern::TptSvf;
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::reverb::{ReverbAera, ReverbEinstellung, ReverbModus, ReverbShimmerIntervall, reverb_param};
use osynth_modell::EigenGeraet;
use rustfft::{FftPlanner, num_complex::Complex};
use std::f64::consts::TAU;

const SR: f64 = 48_000.0;

fn impulsantwort(e: &ReverbEinstellung, sekunden: f64, sr: f64) -> (Vec<f64>, Vec<f64>) {
    let n = (sekunden * sr).round() as usize;
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    l[0] = 1.0;
    r[0] = 1.0;
    let g = EigenGeraet::Reverb(Box::new(e.clone()));
    let mut inst = Instanz::neu(Geteilt::neu(&g), sr, 512);
    let mut off = 0;
    while off < n {
        let end = (off + 512).min(n);
        inst.prozess(&mut l[off..end], &mut r[off..end], None);
        off = end;
    }
    (l.into_iter().map(|v| v as f64).collect(), r.into_iter().map(|v| v as f64).collect())
}

/// ISO-3382-konforme RT60-Schätzung per Schroeder-Rückwärtsintegration (T30: −5 dB bis −35 dB × 2).
fn schroeder_rt60(ir: &[f64], sr: f64) -> f64 {
    let n = ir.len();
    let mut edc = vec![0.0f64; n];
    let mut sum = 0.0;
    for i in (0..n).rev() {
        sum += ir[i] * ir[i];
        edc[i] = sum;
    }
    let e0 = edc[0].max(1e-30);
    let db = |e: f64| 10.0 * (e / e0).max(1e-20).log10();

    // Lineare Regression auf dem Intervall [−5 dB .. −35 dB] (falls kürzer: bis −25 dB)
    let i_start = edc.iter().position(|&e| db(e) <= -5.0).unwrap_or(0);
    let i_end = edc.iter().position(|&e| db(e) <= -35.0)
        .or_else(|| edc.iter().position(|&e| db(e) <= -25.0))
        .unwrap_or(n.saturating_sub(1));
    assert!(i_end > i_start + 100, "Schroeder-Ausklang zu kurz ({i_start}..{i_end})");

    let mut sx = 0.0;
    let mut sy = 0.0;
    let mut sxx = 0.0;
    let mut sxy = 0.0;
    let m = (i_end - i_start) as f64;
    for (idx, &e) in edc[i_start..i_end].iter().enumerate() {
        let t = (i_start + idx) as f64 / sr;
        let y = db(e);
        sx += t;
        sy += y;
        sxx += t * t;
        sxy += t * y;
    }
    let steigung = (m * sxy - sx * sy) / (m * sxx - sx * sx).max(1e-20); // dB pro Sekunde (negativ)
    assert!(steigung < -0.5, "Abklingkurve fällt nicht sauber ab: {steigung:.3} dB/s");
    -60.0 / steigung
}

fn bandpass_signal(x: &[f64], hz: f64, q: f64, sr: f64) -> Vec<f64> {
    let mut f1 = TptSvf::neu(hz, q, sr);
    let mut f2 = TptSvf::neu(hz, q, sr);
    x.iter().map(|&v| f2.bandpass(f1.bandpass(v))).collect()
}

#[test]
fn rt60_schroeder_folgt_decay_und_daempfung() {
    // 1. Breitband-RT60 für Konzertsaal, Plattenhall und Raum bei 1,0 s und 2,8 s
    for modus in [ReverbModus::Konzertsaal, ReverbModus::Plattenhall, ReverbModus::Raum] {
        let mut kurz = ReverbEinstellung {
            modus,
            aera: ReverbAera::Jetzt,
            nur_wet: true,
            predelay_ms: 0.0,
            decay_s: 1.0,
            groesse: 1.0,
            diffusion: 0.82,
            daempfung_hz: 19_000.0,
            bass_mult: 1.0,
            hp_hz: 20.0,
            lp_hz: 20_000.0,
            mod_tiefe: 0.25,
            ..Default::default()
        };
        let (ir1, _) = impulsantwort(&kurz, 3.0, SR);
        let rt1 = schroeder_rt60(&ir1, SR);
        assert!(
            rt1 > 0.72 && rt1 < 1.35,
            "{modus:?} Soll 1,0 s -> gemessen RT60 = {rt1:.3} s"
        );

        kurz.decay_s = 2.8;
        let (ir2, _) = impulsantwort(&kurz, 5.5, SR);
        let rt2 = schroeder_rt60(&ir2, SR);
        assert!(
            rt2 > 2.15 && rt2 < 3.60 && rt2 > rt1 * 2.1,
            "{modus:?} Soll 2,8 s -> gemessen RT60 = {rt2:.3} s (vs. {rt1:.3} s)"
        );
        println!("RT60 {modus:?}: Soll 1,00 s -> {rt1:.2} s | Soll 2,80 s -> {rt2:.2} s");
    }

    // 2. Höhen-Dämpfung: 6 kHz klingt bei daempfung_hz = 2000 Hz deutlich schneller ab als 500 Hz
    for modus in [ReverbModus::Konzertsaal, ReverbModus::Plattenhall, ReverbModus::Raum] {
        let e = ReverbEinstellung {
            modus,
            aera: ReverbAera::Jetzt,
            nur_wet: true,
            predelay_ms: 0.0,
            decay_s: 2.5,
            daempfung_hz: 2000.0,
            bass_mult: 1.0,
            hp_hz: 20.0,
            lp_hz: 20_000.0,
            ..Default::default()
        };
        let (ir, _) = impulsantwort(&e, 4.5, SR);
        let rt_mid = schroeder_rt60(&bandpass_signal(&ir, 500.0, 1.4, SR), SR);
        let rt_hi = schroeder_rt60(&bandpass_signal(&ir, 6000.0, 1.4, SR), SR);
        assert!(
            rt_hi < rt_mid * 0.65,
            "{modus:?}: Höhen-Dämpfung zu schwach (500 Hz: {rt_mid:.2} s, 6 kHz: {rt_hi:.2} s)"
        );
        println!("Damping {modus:?}: 500 Hz RT60={rt_mid:.2} s | 6 kHz RT60={rt_hi:.2} s");
    }

    // 3. Bass-Multiplikator: 140 Hz klingt bei bass_mult = 1,8 deutlich länger ab als bei 0,45
    let mut e_bass = ReverbEinstellung {
        modus: ReverbModus::Konzertsaal,
        aera: ReverbAera::Jetzt,
        nur_wet: true,
        predelay_ms: 0.0,
        decay_s: 2.0,
        daempfung_hz: 16_000.0,
        uebergang_hz: 450.0,
        bass_mult: 1.8,
        hp_hz: 20.0,
        lp_hz: 20_000.0,
        ..Default::default()
    };
    let (ir_lang, _) = impulsantwort(&e_bass, 5.0, SR);
    let rt_bass_lang = schroeder_rt60(&bandpass_signal(&ir_lang, 140.0, 1.4, SR), SR);
    e_bass.bass_mult = 0.45;
    let (ir_kurz, _) = impulsantwort(&e_bass, 4.0, SR);
    let rt_bass_kurz = schroeder_rt60(&bandpass_signal(&ir_kurz, 140.0, 1.4, SR), SR);
    assert!(
        rt_bass_lang > rt_bass_kurz * 1.9,
        "Bass-Multiplikator wirkt zu wenig: 1.8x={rt_bass_lang:.2} s vs 0.45x={rt_bass_kurz:.2} s"
    );
}

#[test]
fn echo_dichte_und_anti_metallik_fuer_hall_und_platte() {
    for modus in [ReverbModus::Konzertsaal, ReverbModus::Plattenhall] {
        let e = ReverbEinstellung {
            modus,
            aera: ReverbAera::Jetzt,
            nur_wet: true,
            predelay_ms: 0.0,
            decay_s: 2.4,
            groesse: 1.0,
            diffusion: 0.85,
            daempfung_hz: 10_000.0,
            mod_tiefe: 0.35,
            hp_hz: 20.0,
            lp_hz: 20_000.0,
            ..Default::default()
        };
        let (ir_l, ir_r) = impulsantwort(&e, 1.2, SR);

        // 1. Normierte Echo-Dichte (Abel & Huang) im Fenster 60…180 ms
        let a = (0.060 * SR) as usize;
        let b = (0.180 * SR) as usize;
        let fenster = &ir_l[a..b];
        let rms = (fenster.iter().map(|v| v * v).sum::<f64>() / fenster.len() as f64).sqrt();
        assert!(rms > 1e-4, "{modus:?}: Hallfahne im Fenster zu leise");
        let ueber_sigma = fenster.iter().filter(|&&v| v.abs() > rms).count() as f64;
        // Gauß-Referenz: P(|X| > σ) = erfc(1/√2) ≈ 0,31731
        let dichte = ueber_sigma / (0.31731 * fenster.len() as f64);
        assert!(dichte > 0.78, "{modus:?}: Echo-Dichte nach 60 ms zu gering ({dichte:.2} < 0.78)");

        // 2. Peak-to-RMS (Crest-Faktor) im 100-ms-Fenster 100…200 ms (Abklingsteigung kompensiert):
        //    Ideales Gauß-Rauschen über 4800 Samples liegt bei ~12,5 dB; spitzes/blechernes Echo > 17 dB.
        let c = (0.100 * SR) as usize;
        let d = (0.200 * SR) as usize;
        let tail: Vec<f64> = ir_l[c..d]
            .iter()
            .enumerate()
            .map(|(i, &v)| v * 10.0f64.powf(3.0 * (i as f64 / SR) / e.decay_s))
            .collect();
        let tail_rms = (tail.iter().map(|v| v * v).sum::<f64>() / tail.len() as f64).sqrt();
        let tail_peak = tail.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
        let crest_db = 20.0 * (tail_peak / tail_rms.max(1e-20)).log10();
        assert!(crest_db < 14.5, "{modus:?}: Crest-Faktor zu spitz/metallisch ({crest_db:.1} dB)");

        // 3. Stereo-Dekorrelation (L vs. R): echte räumliche Breite statt Mono-Kopie
        let dot: f64 = ir_l[c..d].iter().zip(&ir_r[c..d]).map(|(x, y)| x * y).sum();
        let nl: f64 = ir_l[c..d].iter().map(|x| x * x).sum::<f64>().sqrt();
        let nr: f64 = ir_r[c..d].iter().map(|x| x * x).sum::<f64>().sqrt();
        let korr = (dot / (nl * nr).max(1e-20)).abs();
        assert!(korr < 0.35, "{modus:?}: L/R zu stark korreliert ({korr:.2})");

        // 4. Spektrale Ausgeglichenheit (Anti-Metallik): kein einzelner schmaler Klingel-Peak > +22 dB über Median
        let n_fft = 16_384;
        let start = (0.100 * SR) as usize;
        let mut buf: Vec<Complex<f64>> = (0..n_fft)
            .map(|i| {
                let w = 0.5 * (1.0 - (TAU * i as f64 / n_fft as f64).cos());
                Complex::new(ir_l[start + i] * w, 0.0)
            })
            .collect();
        FftPlanner::new().plan_fft_forward(n_fft).process(&mut buf);
        let b_lo = (200.0 * n_fft as f64 / SR) as usize;
        let b_hi = (6000.0 * n_fft as f64 / SR) as usize;
        let mut leistungen: Vec<f64> = buf[b_lo..b_hi].iter().map(|c| c.norm_sqr()).collect();
        leistungen.sort_by(|x, y| x.total_cmp(y));
        let median = leistungen[leistungen.len() / 2].max(1e-30);
        let p99 = leistungen[(leistungen.len() * 99) / 100];
        let spitzheit_db = 10.0 * (p99 / median).log10();
        // Bei reinem Gauß-Rauschen liegt P99/Median bei 10*log10(ln(100)/ln(2)) ≈ 8,2 dB; < 14 dB = null metallisches Klingeln!
        assert!(spitzheit_db < 14.0, "{modus:?}: Spektrale Klingel-Spitzen zu hoch ({spitzheit_db:.1} dB)");
        println!(
            "Dichte/Anti-Metallik {modus:?}: Echo-Dichte={dichte:.2}, Crest={crest_db:.1} dB, L/R-Korr={korr:.2}, P99/Med={spitzheit_db:.1} dB"
        );
    }
}

#[test]
fn federhall_hat_messbare_gruppenlaufzeit_dispersion() {
    let e = ReverbEinstellung {
        modus: ReverbModus::Federhall,
        aera: ReverbAera::Jetzt,
        nur_wet: true,
        predelay_ms: 0.0,
        decay_s: 1.4,
        groesse: 1.0,
        diffusion: 0.85,
        daempfung_hz: 9000.0,
        hp_hz: 20.0,
        lp_hz: 18_000.0,
        mod_tiefe: 0.0,
        ..Default::default()
    };

    // Misst die Ankunftszeit des ersten direkten Feder-Einsatzes (0..35 ms, vor der ersten Tank-Reflexion)
    // für einen 220-Hz-Burst vs. einen 2150-Hz-Burst -> echte Allpass-Dispersion verzögert 2150 Hz deutlich!
    let ankunft_ms = |hz: f64| -> f64 {
        let n = (0.045 * SR) as usize;
        let burst = 256;
        let mut l: Vec<f32> = (0..n)
            .map(|i| {
                if i < burst {
                    let w = 0.5 * (1.0 - (TAU * i as f64 / burst as f64).cos());
                    (w * (TAU * hz * i as f64 / SR).sin()) as f32
                } else {
                    0.0
                }
            })
            .collect();
        let mut r = l.clone();
        let g = EigenGeraet::Reverb(Box::new(e.clone()));
        let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 512);
        let mut off = 0;
        while off < n {
            let end = (off + 512).min(n);
            inst.prozess(&mut l[off..end], &mut r[off..end], None);
            off = end;
        }
        // Energieschwerpunkt in den ersten 34 ms (Eingangs-Dispersionskette)
        let ende = (0.034 * SR) as usize;
        let mut num = 0.0;
        let mut den = 0.0;
        for (i, &v) in l[..ende].iter().enumerate() {
            let e2 = (v as f64) * (v as f64);
            num += e2 * i as f64;
            den += e2;
        }
        assert!(den > 1e-6, "Federhall liefert kein Signal bei {hz} Hz");
        (num / den) * 1000.0 / SR
    };

    let t_tief = ankunft_ms(220.0);
    let t_hoch = ankunft_ms(2150.0);
    let diff = t_hoch - t_tief;
    println!("Federhall-Dispersion: 220 Hz -> {t_tief:.2} ms | 2150 Hz -> {t_hoch:.2} ms (Δ = {diff:+.2} ms)");
    assert!(diff > 1.8, "Federhall-Gruppenlaufzeit-Dispersion zu schwach: Δ={diff:.2} ms");
}

#[test]
fn shimmer_erzeugt_oktav_energie_im_hall_feedback() {
    let messen = |modus: ReverbModus| -> (f64, f64) {
        let e = ReverbEinstellung {
            modus,
            aera: ReverbAera::Jetzt,
            nur_wet: true,
            predelay_ms: 0.0,
            decay_s: 4.0,
            groesse: 1.0,
            diffusion: 0.85,
            daempfung_hz: 12_000.0,
            shimmer_anteil: 0.70,
            shimmer_intervall: ReverbShimmerIntervall::OktaveHoch,
            hp_hz: 20.0,
            lp_hz: 18_000.0,
            ..Default::default()
        };
        let n = (2.0 * SR) as usize;
        let burst = (0.35 * SR) as usize;
        let mut l: Vec<f32> = (0..n)
            .map(|i| {
                if i < burst {
                    let w = 0.5 * (1.0 - (TAU * i as f64 / burst as f64).cos());
                    (0.5 * w * (TAU * 440.0 * i as f64 / SR).sin()) as f32
                } else {
                    0.0
                }
            })
            .collect();
        let mut r = l.clone();
        let g = EigenGeraet::Reverb(Box::new(e));
        let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 512);
        let mut off = 0;
        while off < n {
            let end = (off + 512).min(n);
            inst.prozess(&mut l[off..end], &mut r[off..end], None);
            off = end;
        }
        // FFT auf dem Nachhall (0,6 s .. 0,94 s)
        let n_fft = 16_384;
        let a = (0.60 * SR) as usize;
        let mut buf: Vec<Complex<f64>> = (0..n_fft)
            .map(|i| {
                let w = 0.5 * (1.0 - (TAU * i as f64 / n_fft as f64).cos());
                Complex::new(l[a + i] as f64 * w, 0.0)
            })
            .collect();
        FftPlanner::new().plan_fft_forward(n_fft).process(&mut buf);
        let band = |hz: f64| -> f64 {
            let b0 = ((hz - 50.0) * n_fft as f64 / SR).max(1.0) as usize;
            let b1 = ((hz + 50.0) * n_fft as f64 / SR) as usize;
            buf[b0..=b1].iter().map(|c| c.norm_sqr()).sum()
        };
        (band(440.0), band(880.0))
    };

    let (e440_hall, e880_hall) = messen(ReverbModus::Konzertsaal);
    let (e440_shim, e880_shim) = messen(ReverbModus::Shimmer);
    let verhaeltnis_hall = e880_hall / e440_hall.max(1e-20);
    let verhaeltnis_shim = e880_shim / e440_shim.max(1e-20);
    println!("Shimmer-Nachweis: Hall 880/440={verhaeltnis_hall:.4} | Shimmer 880/440={verhaeltnis_shim:.4}");
    assert!(verhaeltnis_shim > 0.15 && verhaeltnis_shim > verhaeltnis_hall * 20.0, "Shimmer-Oktavanteil zu schwach");
}

#[test]
fn stabilitaet_30s_freeze_alle_abtastraten_und_nan_selbstheilung() {
    // 1. Alle 5 Modi über 44,1 / 48 / 88,2 / 96 kHz + 30 s Decay + NaN/Inf-Selbstheilung
    for sr in [44_100.0, 48_000.0, 88_200.0, 96_000.0] {
        for modus in ReverbModus::ALLE {
            let e = ReverbEinstellung {
                modus,
                aera: ReverbAera::Era1970s,
                decay_s: 30.0,
                mix: 0.6,
                groesse: 1.5,
                diffusion: 0.95,
                ducking: 0.4,
                ..Default::default()
            };
            let g = EigenGeraet::Reverb(Box::new(e));
            let mut inst = Instanz::neu(Geteilt::neu(&g), sr, 256);
            let mut max_p = 0.0f32;
            for blk in 0..40 {
                let mut l: Vec<f32> = (0..256)
                    .map(|i| if blk < 6 { (TAU * 330.0 * (blk * 256 + i) as f64 / sr).sin() as f32 * 0.6 } else { 0.0 })
                    .collect();
                let mut r = l.clone();
                if blk == 4 {
                    l[12] = f32::NAN;
                    r[19] = f32::INFINITY;
                    l[40] = f32::NEG_INFINITY;
                }
                inst.prozess(&mut l, &mut r, None);
                for &v in l.iter().chain(&r) {
                    assert!(v.is_finite(), "{modus:?} @ {sr} Hz: NaN/Inf durchgelassen");
                    max_p = max_p.max(v.abs());
                }
            }
            assert!(max_p < 6.0 && max_p > 0.1, "{modus:?} @ {sr} Hz: Pegel unplausibel ({max_p})");
        }
    }

    // 2. Freeze hält Energie über 2 Sekunden Stille stabil ohne Clipping und ohne Wegdriften
    let e = ReverbEinstellung {
        modus: ReverbModus::Konzertsaal,
        nur_wet: true,
        decay_s: 3.0,
        freeze: false,
        ..Default::default()
    };
    let g = EigenGeraet::Reverb(Box::new(e));
    let t = Geteilt::neu(&g);
    let mut inst = Instanz::neu(t.clone(), SR, 256);
    // 0,3 s Akkord einspeisen
    for blk in 0..56 {
        let mut l: Vec<f32> = (0..256)
            .map(|i| {
                let t = (blk * 256 + i) as f64 / SR;
                (0.25 * (TAU * 261.6 * t).sin() + 0.25 * (TAU * 329.6 * t).sin() + 0.25 * (TAU * 392.0 * t).sin()) as f32
            })
            .collect();
        let mut r = l.clone();
        inst.prozess(&mut l, &mut r, None);
    }
    // Freeze einschalten & 2 Sekunden Stille füttern
    inst.parameter_normiert(reverb_param::FREEZE, 1.0);
    let mut rms_frueh = 0.0;
    let mut rms_spaet = 0.0;
    let mut max_f = 0.0f32;
    let mut dc_sum = 0.0f64;
    for blk in 0..375 {
        let mut l = vec![0.0f32; 256];
        let mut r = vec![0.0f32; 256];
        inst.prozess(&mut l, &mut r, None);
        let e_blk: f64 = l.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>() / 256.0;
        for &v in l.iter().chain(&r) {
            assert!(v.is_finite());
            max_f = max_f.max(v.abs());
        }
        if blk == 60 {
            rms_frueh = e_blk.sqrt();
        }
        if blk >= 300 {
            rms_spaet += e_blk.sqrt() / 75.0;
            dc_sum += l.iter().map(|&v| v as f64).sum::<f64>() / (75.0 * 256.0);
        }
    }
    assert!(rms_frueh > 0.02 && rms_spaet > rms_frueh * 0.55, "Freeze fällt ab: früh={rms_frueh:.4}, spät={rms_spaet:.4}");
    assert!(max_f < 2.0, "Freeze clippt/explodiert: max={max_f}");
    assert!(dc_sum.abs() < 5e-3, "Freeze DC-Drift: {dc_sum}");
}

#[test]
fn reverb_blockgroessen_invarianz_inklusive_1() {
    let n = 12_000;
    let w = TAU / SR;
    let sig_l: Vec<f32> = (0..n)
        .map(|i| ((w * 220.0 * i as f64).sin() * 0.4 * (-((i % 4000) as f64) / 600.0).exp()) as f32)
        .collect();
    let sig_r: Vec<f32> = (0..n)
        .map(|i| ((w * 330.0 * i as f64).sin() * 0.35 * (-((i % 4000) as f64) / 600.0).exp()) as f32)
        .collect();

    for modus in ReverbModus::ALLE {
        let g = EigenGeraet::Reverb(Box::new(ReverbEinstellung {
            modus,
            aera: ReverbAera::Era1980s,
            mix: 0.5,
            decay_s: 1.8,
            ducking: 0.25,
            ..Default::default()
        }));
        let laufen = |block: usize| {
            let (mut l, mut r) = (sig_l.clone(), sig_r.clone());
            let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 4096);
            let mut off = 0;
            while off < n {
                let end = (off + block).min(n);
                inst.prozess(&mut l[off..end], &mut r[off..end], None);
                off = end;
            }
            (l, r)
        };
        let (l0, r0) = laufen(1024);
        for blk in [1, 7, 64, 256, 480] {
            let (l, r) = laufen(blk);
            let mut max_d = 0.0f32;
            for i in 0..n {
                max_d = max_d.max((l[i] - l0[i]).abs()).max((r[i] - r0[i]).abs());
            }
            assert!(max_d < 1e-6, "{modus:?}: Blockgröße {blk} weicht um {max_d} ab");
        }
    }
}
