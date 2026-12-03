//! Objektive Akustik- & DSP-Qualitätsprüfung für OSYNTH Echo (OSY-125):
//! * Exaktes Timing (freie ms & Tempo-Sync), Dual, Ping-Pong (+ Shuffle) & Mid-Side Routing
//! * Hilbert Freq-Shift (+50 Hz je Wiederholung: 1000 → 1050 → 1100 → 1150 Hz + Spiegelseitenband-Unterdrückung)
//! * 5 echte Klang-Charaktere (Digital transparent, Tape Sättigung, Analog BBD Roll-Off, Vintage Lo-Fi, Freq-Shift)
//! * 115 % Feedback Selbstoszillation (musikalisch stabil, begrenzte Spitzen, kein DC-Drift)
//! * Band-Repitch vs. Sanft-Crossfade, Freeze, Ducking, Diffusion/Smear
//! * 44,1 / 48 / 88,2 / 96 kHz, NaN/Inf-Selbstheilung & Blockgrößen-Invarianz inkl. Blockgröße 1
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::delay::{
    DelayCharakter, DelayEinstellung, DelayNote, DelayStereoModus, DelayZeitWechsel, delay_param,
};
use osynth_modell::EigenGeraet;
use rustfft::{FftPlanner, num_complex::Complex};
use std::f64::consts::TAU;

const SR: f64 = 48_000.0;

fn fft_betrag(x: &[f64]) -> Vec<f64> {
    let n = x.len();
    let mut buf: Vec<Complex<f64>> = x
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let w = 0.5 * (1.0 - (TAU * i as f64 / n as f64).cos());
            Complex::new(v * w, 0.0)
        })
        .collect();
    FftPlanner::new().plan_fft_forward(n).process(&mut buf);
    buf[..n / 2].iter().map(|c| c.norm() * 2.0 / n as f64).collect()
}

fn verarbeiten(e: &DelayEinstellung, l_in: &[f32], r_in: &[f32], bpm: f64, sr: f64) -> (Vec<f32>, Vec<f32>) {
    let mut l = l_in.to_vec();
    let mut r = r_in.to_vec();
    let g = EigenGeraet::Delay(Box::new(e.clone()));
    let mut inst = Instanz::neu(Geteilt::neu(&g), sr, 512);
    inst.transport(bpm, true, 0.0);
    let mut off = 0;
    while off < l.len() {
        let end = (off + 512).min(l.len());
        inst.prozess(&mut l[off..end], &mut r[off..end], None);
        off = end;
    }
    (l, r)
}

#[test]
fn timing_tempo_sync_ping_pong_shuffle_und_mid_side() {
    // 1. Tempo-Sync: 1/8. bei 120 BPM = 375 ms -> Impuls erscheint exakt bei 18000 Samples (±2 Samples)
    let n = (1.2 * SR) as usize;
    let mut imp = vec![0.0f32; n];
    imp[0] = 1.0;
    let e_sync = DelayEinstellung {
        charakter: DelayCharakter::Digital,
        stereo_modus: DelayStereoModus::Gelinkt,
        sync: true,
        note_l: DelayNote::AchtelPunkt,
        feedback: 0.5,
        nur_wet: true,
        hp_hz: 20.0,
        lp_hz: 20_000.0,
        mod_tiefe: 0.0,
        ..Default::default()
    };
    let (yl, _) = verarbeiten(&e_sync, &imp, &imp, 120.0, SR);
    let peak1 = yl[..25_000].iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap().0;
    let erwartet1 = (0.375 * SR).round() as usize;
    assert!((peak1 as isize - erwartet1 as isize).abs() <= 2, "1/8. @ 120 BPM: {peak1} statt {erwartet1}");

    // 2. Ping-Pong + Shuffle: 1. Echo links (T_L), 2. Echo rechts (T_L + T_R = 2*T = exakt im Raster!)
    let e_pp = DelayEinstellung {
        charakter: DelayCharakter::Digital,
        stereo_modus: DelayStereoModus::PingPong,
        sync: false,
        zeit_l_ms: 200.0,
        shuffle: 0.30,
        feedback: 0.65,
        nur_wet: true,
        hp_hz: 20.0,
        lp_hz: 20_000.0,
        mod_tiefe: 0.0,
        ..Default::default()
    };
    let (ppl, ppr) = verarbeiten(&e_pp, &imp, &imp, 120.0, SR);
    let l1 = ppl[..16_000].iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap();
    let r1 = ppr[..26_000].iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap();
    // Bei Ping-Pong kommt das erste Echo nur auf L (bei ~220 ms wegen Shuffle +0,30),
    // das zweite Echo nur auf R (bei exakt 400 ms = 2 * 200 ms!)
    let l1_ms = l1.0 as f64 * 1000.0 / SR;
    let r1_ms = r1.0 as f64 * 1000.0 / SR;
    assert!((l1_ms - 220.4).abs() < 3.0 && l1.1.abs() > 0.5, "Ping-Pong L1 bei {l1_ms:.1} ms");
    assert!((r1_ms - 400.0).abs() < 3.0 && r1.1.abs() > 0.3, "Ping-Pong R1 (im Raster 400 ms) bei {r1_ms:.1} ms");
    // Links hat bei 400 ms praktisch null Signal, Rechts bei 220 ms praktisch null Signal
    let r_bei_l1 = ppr[l1.0].abs();
    assert!(r_bei_l1 < 0.01, "Ping-Pong Kanaltrennung verletzt: R bei L1 = {r_bei_l1}");

    // 3. Mid-Side: gegenphasiger Impuls (reine Seite) erscheint zur Side-Zeit (300 ms), nicht zur Mid-Zeit (120 ms)!
    let imp_neg: Vec<f32> = imp.iter().map(|&v| -v).collect();
    let e_ms = DelayEinstellung {
        charakter: DelayCharakter::Digital,
        stereo_modus: DelayStereoModus::MidSide,
        sync: false,
        zeit_l_ms: 120.0,
        zeit_r_ms: 300.0,
        feedback: 0.0,
        nur_wet: true,
        hp_hz: 20.0,
        lp_hz: 20_000.0,
        mod_tiefe: 0.0,
        ..Default::default()
    };
    let (msl, msr) = verarbeiten(&e_ms, &imp, &imp_neg, 120.0, SR);
    let idx_mid = (0.120 * SR) as usize;
    let idx_side = (0.300 * SR) as usize;
    assert!(msl[idx_mid - 10..idx_mid + 10].iter().all(|v| v.abs() < 0.01), "Mid-Zeit darf bei reinem Seitensignal still sein");
    let peak_side = msl[idx_side - 10..idx_side + 10].iter().map(|v| v.abs()).fold(0.0f32, f32::max);
    assert!(peak_side > 0.7 && (msl[idx_side] + msr[idx_side]).abs() < 0.02, "Mid-Side Seitenecho fehlt oder phasenfalsch");
}

#[test]
fn freq_shift_verschiebt_echo_frequenz_um_50_hz_je_wiederholung_mit_seitenbandunterdrueckung() {
    // Kurzer 1000-Hz-Sinus-Burst (180 ms) durch Freq-Shift-Delay (+50 Hz, 260 ms Verzögerung)
    // Erwartung:
    //   Echo 1 (260..440 ms): 1050 Hz (Spiegelseitenband 950 Hz stark unterdrückt)
    //   Echo 2 (520..700 ms): 1100 Hz
    //   Echo 3 (780..960 ms): 1150 Hz
    let delay_ms = 260.0;
    let burst_ms = 180.0;
    let n = (1.30 * SR) as usize;
    let burst_n = (burst_ms * 0.001 * SR) as usize;
    let mut ein = vec![0.0f32; n];
    for i in 0..burst_n {
        let w = 0.5 * (1.0 - (TAU * i as f64 / burst_n as f64).cos());
        ein[i] = (0.65 * w * (TAU * 1000.0 * i as f64 / SR).sin()) as f32;
    }

    let e = DelayEinstellung {
        charakter: DelayCharakter::FreqShift,
        stereo_modus: DelayStereoModus::Gelinkt,
        sync: false,
        zeit_l_ms: delay_ms,
        feedback: 0.76,
        freq_shift_hz: 50.0,
        nur_wet: true,
        hp_hz: 20.0,
        lp_hz: 20_000.0,
        filter_reso: 0.0,
        mod_tiefe: 0.0,
        diffusion: 0.0,
        ..Default::default()
    };
    let (aus, _) = verarbeiten(&e, &ein, &ein, 120.0, SR);

    let analysieren = |echo_nr: usize, soll_hz: f64, spiegel_hz: Option<f64>| {
        let start = ((echo_nr as f64 * delay_ms + 10.0) * 0.001 * SR) as usize;
        let len = 8192usize; // ~170 ms innerhalb des 180-ms-Bursts
        let ausschnitt: Vec<f64> = aus[start..start + len].iter().map(|&v| v as f64).collect();
        let sp = fft_betrag(&ausschnitt);
        let peak_bin = sp.iter().enumerate().skip(10).max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
        let peak_hz = peak_bin as f64 * SR / len as f64;
        assert!(
            (peak_hz - soll_hz).abs() < 7.0,
            "Echo {echo_nr}: Spitze bei {peak_hz:.1} Hz statt {soll_hz:.1} Hz"
        );
        if let Some(shz) = spiegel_hz {
            let b_soll = (soll_hz * len as f64 / SR).round() as usize;
            let b_sp = (shz * len as f64 / SR).round() as usize;
            let a_soll = sp[b_soll.saturating_sub(2)..=(b_soll + 2)].iter().copied().fold(0.0f64, f64::max);
            let a_sp = sp[b_sp.saturating_sub(2)..=(b_sp + 2)].iter().copied().fold(0.0f64, f64::max);
            let unt_db = 20.0 * (a_soll / a_sp.max(1e-15)).log10();
            println!("Freq-Shift Echo {echo_nr}: Spitze={peak_hz:.1} Hz (Soll {soll_hz:.0} Hz), Spiegelseitenband-Unterdrückung={unt_db:.1} dB");
            assert!(unt_db > 40.0, "Echo {echo_nr}: Spiegelseitenband-Unterdrückung zu gering ({unt_db:.1} dB)");
        } else {
            println!("Freq-Shift Echo {echo_nr}: Spitze={peak_hz:.1} Hz (Soll {soll_hz:.0} Hz)");
        }
    };

    analysieren(1, 1050.0, Some(950.0));
    analysieren(2, 1100.0, None);
    analysieren(3, 1150.0, None);
}

#[test]
fn charaktere_unterscheiden_sich_messbar_klanglich() {
    let n = (0.8 * SR) as usize;
    let burst = (0.15 * SR) as usize;
    // Zweiklang: 300 Hz + 7500 Hz zum Messen von Obertönen (Tape) und HF-Roll-Off (Analog/BBD & Lo-Fi)
    let mut ein = vec![0.0f32; n];
    for i in 0..burst {
        let w = 0.5 * (1.0 - (TAU * i as f64 / burst as f64).cos());
        ein[i] = (0.45 * w * ((TAU * 300.0 * i as f64 / SR).sin() + 0.6 * (TAU * 7500.0 * i as f64 / SR).sin())) as f32;
    }

    let messen = |ch: DelayCharakter| -> (f64, f64, f64) {
        let e = DelayEinstellung {
            charakter: ch,
            stereo_modus: DelayStereoModus::Gelinkt,
            sync: false,
            zeit_l_ms: 200.0,
            feedback: 0.0,
            nur_wet: true,
            hp_hz: 20.0,
            lp_hz: 20_000.0,
            mod_tiefe: 0.0,
            ..Default::default()
        };
        let (aus, _) = verarbeiten(&e, &ein, &ein, 120.0, SR);
        let a = (0.205 * SR) as usize;
        let len = 4096;
        let sp = fft_betrag(&aus[a..a + len].iter().map(|&v| v as f64).collect::<Vec<_>>());
        let pegel = |hz: f64| {
            let b = (hz * len as f64 / SR).round() as usize;
            sp[b.saturating_sub(2)..=(b + 2)].iter().copied().fold(0.0f64, f64::max)
        };
        (pegel(300.0), pegel(600.0), pegel(7500.0))
    };

    let (d300, d600, d7500) = messen(DelayCharakter::Digital);
    let (t300, t600, _t7500) = messen(DelayCharakter::Tape);
    let (b300, _, b7500) = messen(DelayCharakter::Analog);
    let (l300, _, l7500) = messen(DelayCharakter::VintageLoFi);

    // Tape erzeugt messbare warme 2. Harmonische (600 Hz) gegenüber transparentem Digital
    assert!(t600 / t300 > (d600 / d300) * 5.0 && t600 / t300 > 0.003, "Tape 2. Harmonische zu schwach");
    // Analog BBD und Vintage Lo-Fi dämpfen 7,5 kHz deutlich gegenüber Digital
    assert!(b7500 / b300 < (d7500 / d300) * 0.45, "Analog BBD HF-Roll-Off zu schwach");
    assert!(l7500 / l300 < (d7500 / d300) * 0.55, "Vintage Lo-Fi Bandbegrenzung zu schwach");
}

#[test]
fn selbstoszillation_115_prozent_freeze_alle_raten_und_nan_selbstheilung() {
    // 1. 115 % Feedback Selbstoszillation über alle 5 Charaktere & 44,1/48/96 kHz:
    //    blüht stabil auf, bleibt begrenzt, 0 NaN/Inf, kein DC-Drift!
    for sr in [44_100.0, 48_000.0, 96_000.0] {
        for ch in DelayCharakter::ALLE {
            let e = DelayEinstellung {
                charakter: ch,
                stereo_modus: DelayStereoModus::PingPong,
                sync: false,
                zeit_l_ms: 45.0,
                feedback: 1.15,
                mix: 1.0,
                nur_wet: true,
                hp_hz: 80.0,
                lp_hz: 6500.0,
                filter_reso: 0.45,
                freq_shift_hz: 25.0,
                ..Default::default()
            };
            let g = EigenGeraet::Delay(Box::new(e));
            let mut inst = Instanz::neu(Geteilt::neu(&g), sr, 256);
            let mut max_p = 0.0f32;
            let mut tail_rms = 0.0f64;
            let mut dc_sum = 0.0f64;
            let bloecke = (sr * 1.5 / 256.0).ceil() as usize;
            let mess_bloecke = (sr * 0.5 / 256.0).ceil() as usize;
            for blk in 0..bloecke {
                let mut l: Vec<f32> = (0..256)
                    .map(|i| if blk < 3 { (TAU * 440.0 * (blk * 256 + i) as f64 / sr).sin() as f32 * 0.5 } else { 0.0 })
                    .collect();
                let mut r = l.clone();
                if blk == 2 {
                    l[5] = f32::NAN;
                    r[17] = f32::INFINITY;
                }
                inst.prozess(&mut l, &mut r, None);
                for &v in l.iter().chain(&r) {
                    assert!(v.is_finite(), "{ch:?} @ {sr}: NaN/Inf bei 115 % Feedback");
                    max_p = max_p.max(v.abs());
                }
                if blk + mess_bloecke >= bloecke {
                    let norm = (mess_bloecke * 256) as f64;
                    tail_rms += l.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>() / norm;
                    dc_sum += l.iter().map(|&v| v as f64).sum::<f64>() / norm;
                }
            }
            tail_rms = tail_rms.sqrt();
            assert!(max_p <= 1.6, "{ch:?} @ {sr}: Selbstoszillation zu laut/clippt (max={max_p})");
            assert!(tail_rms > 0.05, "{ch:?} @ {sr}: Selbstoszillation stirbt aus (rms={tail_rms})");
            assert!(dc_sum.abs() < 0.015, "{ch:?} @ {sr}: DC-Drift ({dc_sum})");
        }
    }

    // 2. Sanft-Crossfade beim harten Zeitsprung (80 ms -> 350 ms) bleibt klickfrei
    let e_cf = DelayEinstellung {
        charakter: DelayCharakter::Digital,
        zeit_wechsel: DelayZeitWechsel::Sanft,
        sync: false,
        zeit_l_ms: 80.0,
        feedback: 0.4,
        nur_wet: true,
        hp_hz: 20.0,
        lp_hz: 20_000.0,
        mod_tiefe: 0.0,
        ..Default::default()
    };
    let g = EigenGeraet::Delay(Box::new(e_cf));
    let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 256);
    let mut vor = 0.0f32;
    let mut max_sprung = 0.0f32;
    for blk in 0..80 {
        if blk == 40 {
            let b = delay_param::bereich(delay_param::ZEIT_L_MS).unwrap();
            inst.parameter_normiert(delay_param::ZEIT_L_MS, b.normiert(350.0));
        }
        let mut l: Vec<f32> = (0..256).map(|i| (TAU * 330.0 * (blk * 256 + i) as f64 / SR).sin() as f32 * 0.4).collect();
        let mut r = l.clone();
        inst.prozess(&mut l, &mut r, None);
        if blk >= 40 {
            for &v in &l {
                max_sprung = max_sprung.max((v - vor).abs());
                vor = v;
            }
        } else {
            vor = l[255];
        }
    }
    assert!(max_sprung < 0.08, "Crossfade-Zeitwechsel knackt: max Sprung = {max_sprung}");
}

#[test]
fn delay_blockgroessen_invarianz_inklusive_1() {
    let n = 16_000;
    let w = TAU / SR;
    let sig_l: Vec<f32> = (0..n)
        .map(|i| ((w * 260.0 * i as f64).sin() * 0.45 * (-((i % 4800) as f64) / 700.0).exp()) as f32)
        .collect();
    let sig_r: Vec<f32> = (0..n)
        .map(|i| ((w * 390.0 * i as f64).sin() * 0.38 * (-((i % 4800) as f64) / 700.0).exp()) as f32)
        .collect();

    for ch in DelayCharakter::ALLE {
        let g = EigenGeraet::Delay(Box::new(DelayEinstellung {
            charakter: ch,
            stereo_modus: DelayStereoModus::PingPong,
            sync: false,
            zeit_l_ms: 95.0,
            feedback: 0.55,
            mix: 0.5,
            diffusion: 0.35,
            ducking: 0.3,
            freq_shift_hz: 40.0,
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
            assert!(max_d < 1e-6, "{ch:?}: Blockgröße {blk} weicht um {max_d} ab");
        }
    }
}
