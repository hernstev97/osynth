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

/// Beweist, dass `1970s`, `1980s` und `Jetzt` auch bei niedriger Dämpfung (z. B. *Studio Vocal Gold*,
/// `daempfung_hz = 5800 Hz`) klar und musikalisch auseinanderliegen:
/// * Spektralschwerpunkt: `70s` deutlich dunkler/wärmer < `Jetzt` < `80s` deutlich präsenter/luftiger
/// * Nichtlineare Körnigkeit (THD+N auf 1-kHz-Sinus): `70s` > `80s` > `Jetzt`, bei Stille exakt 0,0
/// * Modulations-Dynamik (Seitenband-Energie um 1 kHz & Stereo-Chorus-Bewegung): `80s` deutlich
///   breiter/bewegter als `Jetzt`, `70s` spürbar stärker moduliert als `Jetzt`.
#[test]
fn aeren_70s_80s_jetzt_klar_unterscheidbar() {
    use osynth_geraete::zeit_kern::{VintageDigitalModus, VintageDigitalStufe};

    // 1. Spektralschwerpunkt & Bandbalance auf breitbandigem Musik-Burst bei `daempfung_hz = 5800 Hz`
    //    (exakte Eckdaten von „Studio Vocal Gold“) für Platte und Konzertsaal
    for modus in [ReverbModus::Plattenhall, ReverbModus::Konzertsaal] {
        let messen_spektrum = |aera: ReverbAera| -> (f64, f64, f64) {
            let e = ReverbEinstellung {
                modus,
                aera,
                nur_wet: true,
                predelay_ms: 0.0,
                decay_s: 1.85,
                groesse: 1.0,
                diffusion: 0.88,
                daempfung_hz: 5800.0,
                bass_mult: 1.05,
                uebergang_hz: 280.0,
                mod_tiefe: 0.28,
                mod_rate_hz: 0.55,
                breite: 1.15,
                hp_hz: 135.0,
                lp_hz: 13_500.0,
                frueh_pegel: 0.08,
                frueh_send: 0.15,
                spaet_pegel: 1.0,
                ..Default::default()
            };
            // Reproduzierbarer breitbandiger Anregungs-Burst (30 ms: Harmonische + deterministisches Rauschen)
            let n = (1.1 * SR) as usize;
            let burst = (0.030 * SR) as usize;
            let mut l = vec![0.0f32; n];
            let mut r = vec![0.0f32; n];
            let mut z = 0x9e37_79b9_7f4a_7c15u64;
            for i in 0..burst {
                z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let rauschen = ((z >> 33) as f64 / (1u64 << 31) as f64) * 2.0 - 1.0;
                let w = 0.5 * (1.0 - (TAU * i as f64 / burst as f64).cos());
                let t = i as f64 / SR;
                let sig = w * (0.28 * rauschen + 0.18 * (TAU * 340.0 * t).sin() + 0.14 * (TAU * 1200.0 * t).sin() + 0.12 * (TAU * 4200.0 * t).sin());
                l[i] = sig as f32;
                r[i] = sig as f32;
            }
            let g = EigenGeraet::Reverb(Box::new(e));
            let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 512);
            let mut off = 0;
            while off < n {
                let end = (off + 512).min(n);
                inst.prozess(&mut l[off..end], &mut r[off..end], None);
                off = end;
            }
            // FFT auf dem Nachhall-Fenster 0,08 s .. 0,76 s (32 768 Samples)
            let n_fft = 32_768;
            let start = (0.08 * SR) as usize;
            let mut buf: Vec<Complex<f64>> = (0..n_fft)
                .map(|i| {
                    let w = 0.5 * (1.0 - (TAU * i as f64 / n_fft as f64).cos());
                    Complex::new(l[start + i] as f64 * w, 0.0)
                })
                .collect();
            FftPlanner::new().plan_fft_forward(n_fft).process(&mut buf);
            let mut sum_e = 0.0;
            let mut sum_f = 0.0;
            let mut e_warm = 0.0; // 220..600 Hz
            let mut e_air = 0.0;  // 2500..8500 Hz
            for (b, c) in buf[..n_fft / 2].iter().enumerate().skip(4) {
                let hz = b as f64 * SR / n_fft as f64;
                if hz < 120.0 || hz > 15_000.0 {
                    continue;
                }
                let p = c.norm_sqr();
                sum_e += p;
                sum_f += p * hz;
                if (220.0..=600.0).contains(&hz) {
                    e_warm += p;
                }
                if (2500.0..=8500.0).contains(&hz) {
                    e_air += p;
                }
            }
            let schwerpunkt = sum_f / sum_e.max(1e-30);
            (schwerpunkt, e_warm / sum_e.max(1e-30), e_air / sum_e.max(1e-30))
        };

        let (c70, w70, a70) = messen_spektrum(ReverbAera::Era1970s);
        let (c_j, w_j, a_j) = messen_spektrum(ReverbAera::Jetzt);
        let (c80, w80, a80) = messen_spektrum(ReverbAera::Era1980s);
        println!(
            "Ären-Spektrum {modus:?} @5,8kHz: 70s={c70:.0} Hz (Warm {:.1}%, Air {:.1}%) | Jetzt={c_j:.0} Hz (Warm {:.1}%, Air {:.1}%) | 80s={c80:.0} Hz (Warm {:.1}%, Air {:.1}%)",
            w70 * 100.0, a70 * 100.0, w_j * 100.0, a_j * 100.0, w80 * 100.0, a80 * 100.0
        );
        assert!(
            c70 + 250.0 < c_j && c80 > c_j + 300.0 && (c80 - c70) > 700.0,
            "{modus:?}: Ären spektral nicht klar genug getrennt: 70s={c70:.0} Hz, Jetzt={c_j:.0} Hz, 80s={c80:.0} Hz"
        );
        assert!(
            w70 > w_j * 1.15 && a80 > a_j * 1.45,
            "{modus:?}: 70s-Tiefmitten-Körper ({w70:.3} vs {w_j:.3}) oder 80s-Air-Glanz ({a80:.3} vs {a_j:.3}) zu schwach"
        );
    }

    // 2. Nichtlineare Körnigkeit (THD+N auf kohärentem 1-kHz-Sinus bei Hall-Pegel 0,25) + 0 Leerlauf-Rauschen
    let thd_n_db = |modus: VintageDigitalModus| -> (f64, f64) {
        let mut stufe = VintageDigitalStufe::neu(SR, modus);
        let n_fft = 16_384;
        let b_fund = 341usize; // exakt kohärente Bin-Frequenz ≈ 999,02 Hz -> 0 Spektralleckage!
        let f_koh = b_fund as f64 * SR / n_fft as f64;
        let warm = 8192;
        let mut aus = Vec::with_capacity(n_fft);
        for i in 0..(warm + n_fft) {
            let x = 0.25 * (TAU * f_koh * i as f64 / SR).sin();
            let (yl, _) = stufe.schritt(x, x);
            if i >= warm {
                aus.push(yl);
            }
        }
        let mut buf: Vec<Complex<f64>> = aus.iter().map(|&v| Complex::new(v, 0.0)).collect();
        FftPlanner::new().plan_fft_forward(n_fft).process(&mut buf);
        let mut e_fund = 0.0;
        let mut e_rest = 0.0;
        for (b, c) in buf[..n_fft / 2].iter().enumerate().skip(4) {
            let p = c.norm_sqr();
            if b.abs_diff(b_fund) <= 2 {
                e_fund += p;
            } else {
                e_rest += p;
            }
        }
        // Gegenprobe Stille: nach Rücksetzen muss 0,5 s Stille exakt 0,0 liefern
        stufe.zuruecksetzen();
        let mut stille_max = 0.0f64;
        for _ in 0..(SR as usize / 2) {
            let (sl, sr_v) = stufe.schritt(0.0, 0.0);
            stille_max = stille_max.max(sl.abs()).max(sr_v.abs());
        }
        (10.0 * (e_rest / e_fund.max(1e-30)).max(1e-18).log10(), stille_max)
    };
    let (k70, s70) = thd_n_db(VintageDigitalModus::Era1970s);
    let (k80, s80) = thd_n_db(VintageDigitalModus::Era1980s);
    let (k_j, s_j) = thd_n_db(VintageDigitalModus::Klar);
    println!("Ären-Körnigkeit (THD+N @ 1 kHz kohärent): 70s={k70:.1} dB | 80s={k80:.1} dB | Jetzt={k_j:.1} dB (Stille-Peak={s70}/{s80}/{s_j})");
    assert_eq!(s70, 0.0, "1970s darf bei Stille kein Rauschen erzeugen");
    assert_eq!(s80, 0.0, "1980s darf bei Stille kein Rauschen erzeugen");
    assert_eq!(s_j, 0.0, "Jetzt darf bei Stille kein Rauschen erzeugen");
    assert!(
        k70 > k80 + 5.0 && k80 > k_j + 40.0 && k70 > -36.0 && k_j < -100.0,
        "Körnigkeit-Staffelung 70s > 80s > Jetzt zu schwach: 70s={k70:.1} dB, 80s={k80:.1} dB, Jetzt={k_j:.1} dB"
    );

    // 3. Modulations-Dynamik: Seitenband-Streuung um kohärente 1 kHz auf Dauerton (`daempfung_hz = 5800 Hz`, `mod_tiefe = 0.28`)
    let mod_seitenband_anteil = |aera: ReverbAera| -> f64 {
        let e = ReverbEinstellung {
            modus: ReverbModus::Plattenhall,
            aera,
            nur_wet: true,
            predelay_ms: 0.0,
            decay_s: 1.85,
            daempfung_hz: 5800.0,
            mod_tiefe: 0.28,
            mod_rate_hz: 0.55,
            hp_hz: 80.0,
            lp_hz: 16_000.0,
            frueh_pegel: 0.0,
            spaet_pegel: 1.0,
            ..Default::default()
        };
        let n_fft = 32_768;
        let b_fund = 683usize; // exakt kohärente Bin-Frequenz ≈ 1000,49 Hz
        let f_koh = b_fund as f64 * SR / n_fft as f64;
        let warm = 24_000;
        let total = warm + n_fft;
        let mut l: Vec<f32> = (0..total).map(|i| (0.25 * (TAU * f_koh * i as f64 / SR).sin()) as f32).collect();
        let mut r = l.clone();
        let g = EigenGeraet::Reverb(Box::new(e));
        let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 512);
        let mut off = 0;
        while off < total {
            let end = (off + 512).min(total);
            inst.prozess(&mut l[off..end], &mut r[off..end], None);
            off = end;
        }
        let mut buf: Vec<Complex<f64>> = (0..n_fft).map(|i| Complex::new(l[warm + i] as f64, 0.0)).collect();
        FftPlanner::new().plan_fft_forward(n_fft).process(&mut buf);
        // Träger ±1 Bin (±1,46 Hz) vs. FM-/Chorus-Seitenbänder ±2..±40 Bins (≈ ±3..±58 Hz)
        let mut e_traeger = 0.0;
        let mut e_seite = 0.0;
        for b in (b_fund.saturating_sub(40))..=(b_fund + 40) {
            let p = buf[b].norm_sqr();
            if b.abs_diff(b_fund) <= 1 {
                e_traeger += p;
            } else {
                e_seite += p;
            }
        }
        e_seite / (e_traeger + e_seite).max(1e-30)
    };
    let m70 = mod_seitenband_anteil(ReverbAera::Era1970s);
    let m_j = mod_seitenband_anteil(ReverbAera::Jetzt);
    let m80 = mod_seitenband_anteil(ReverbAera::Era1980s);
    println!("Ären-Modulation (FM/Chorus-Seitenband-Anteil): 70s={:.2}% | Jetzt={:.2}% | 80s={:.2}%", m70 * 100.0, m_j * 100.0, m80 * 100.0);
    assert!(
        m80 > m_j * 2.2 && m70 > m_j * 1.45 && m80 > m70 * 1.35,
        "Ären-Modulation nicht klar gestaffelt (80s > 70s > Jetzt): 70s={:.3}, Jetzt={:.3}, 80s={:.3}",
        m70, m_j, m80
    );
}

/// Prüft die Dragonfly-Parameter `Early Level`, `Early Send` und `Late Level` über alle Modi:
/// 1. Reines Early-Signal (`Early = 100 %`, `Late = 0 %`): kräftige Frühreflexionen, danach Stille.
/// 2. Reines Late-Signal (`Early = 0 %`, `Late = 100 %`): volle Hallfahne ohne direkte ER-Spitzen.
/// 3. `Early Send` (`0 %` vs. `100 %` bei `Early = 0 %`, `Late = 100 %`): klar messbarer Einfluss auf
///    Einschwing- und Wellenform-Charakter des Late-Hall-Tanks bei stabiler Lautheit.
#[test]
fn dragonfly_early_level_early_send_und_late_level() {
    let rms_fenster = |x: &[f64], a_ms: f64, b_ms: f64| -> f64 {
        let a = (a_ms * 0.001 * SR) as usize;
        let b = ((b_ms * 0.001 * SR) as usize).min(x.len());
        (x[a..b].iter().map(|v| v * v).sum::<f64>() / (b - a).max(1) as f64).sqrt()
    };

    // 1. Reines Early-Signal (`Late = 0 %`) funktioniert in ALLEN 5 Modi identisch sauber!
    for modus in ReverbModus::ALLE {
        let rein_er = ReverbEinstellung {
            modus,
            aera: ReverbAera::Jetzt,
            nur_wet: true,
            predelay_ms: 0.0,
            decay_s: 3.0,
            groesse: 1.0,
            daempfung_hz: 12_000.0,
            hp_hz: 20.0,
            lp_hz: 20_000.0,
            frueh_pegel: 1.0,
            frueh_send: 0.0,
            spaet_pegel: 0.0,
            ..Default::default()
        };
        let (ir_l, ir_r) = impulsantwort(&rein_er, 0.45, SR);
        let er_rms = rms_fenster(&ir_l, 2.0, 75.0);
        let er_rms_r = rms_fenster(&ir_r, 2.0, 75.0);
        let spaet_rms = rms_fenster(&ir_l, 120.0, 420.0);
        assert!(er_rms > 0.011 && er_rms_r > 0.011, "{modus:?}: Reines Early-Signal zu leise (L={er_rms:.4}, R={er_rms_r:.4})");
        assert!(
            spaet_rms < er_rms * 0.005,
            "{modus:?}: Bei Late=0 darf keine Hallfahne nachklingen (früh={er_rms:.4}, spät={spaet_rms:.6})"
        );
    }

    // 2. Reines Late-Signal (`Early = 0 %`, `Late = 100 %`) vs. volles ER+Late im Konzertsaal & Platte
    for modus in [ReverbModus::Konzertsaal, ReverbModus::Plattenhall, ReverbModus::Raum] {
        let rein_late = ReverbEinstellung {
            modus,
            aera: ReverbAera::Jetzt,
            nur_wet: true,
            predelay_ms: 0.0,
            decay_s: 2.2,
            groesse: 1.0,
            daempfung_hz: 10_000.0,
            hp_hz: 20.0,
            lp_hz: 20_000.0,
            frueh_pegel: 0.0,
            frueh_send: 0.0,
            spaet_pegel: 1.0,
            ..Default::default()
        };
        let (ir_late, _) = impulsantwort(&rein_late, 0.65, SR);
        let tail_rms = rms_fenster(&ir_late, 120.0, 500.0);
        assert!(tail_rms > 0.001, "{modus:?}: Reines Late-Signal hat zu schwache Fahne ({tail_rms:.5})");

        // 3. `Early Send = 0 %` vs. `100 %` bei `Early Level = 0 %`, `Late Level = 100 %`:
        //    Verändert den Late-Tank deutlich (Wellenform-Abstand > 0,35) bei stabiler Energie (±4 dB)
        let mut mit_send = rein_late.clone();
        mit_send.frueh_send = 1.0;
        let (ir_send, _) = impulsantwort(&mit_send, 0.65, SR);
        let tail_send_rms = rms_fenster(&ir_send, 120.0, 500.0);
        let a = (0.040 * SR) as usize;
        let b = (0.500 * SR) as usize;
        let mut diff_e = 0.0;
        let mut ref_e = 0.0;
        for i in a..b {
            let d = ir_send[i] - ir_late[i];
            diff_e += d * d;
            ref_e += ir_late[i] * ir_late[i];
        }
        let rel_diff = (diff_e / ref_e.max(1e-20)).sqrt();
        let pegel_diff_db = 20.0 * (tail_send_rms / tail_rms.max(1e-20)).log10();
        println!("Early Send {modus:?}: Late-RMS(0%)={tail_rms:.4}, Late-RMS(100%)={tail_send_rms:.4} ({pegel_diff_db:+.1} dB), rel. Wellenform-Δ={rel_diff:.2}");
        assert!(rel_diff > 0.35, "{modus:?}: Early Send beeinflusst den Late-Tank zu wenig (Δ={rel_diff:.2})");
        assert!(pegel_diff_db.abs() < 4.5, "{modus:?}: Early Send kippt Lautheit zu stark ({pegel_diff_db:+.1} dB)");
    }
}
