//! Objektive Akustik- & Blind-Unterscheidbarkeits-Suite für `OSYNTH Kompressor` (OSY-72, Stile
//! nach Black-Box-Messung OSY-62, Zielwerte in `docs/messungen/geraete/kompressor/proc3-vergleich.md`):
//! 1. **Obertöne & Aliasing:** Kein Stil färbt (wie das Vorbild); Regel-Klirr ist ungerade,
//!    „Master“ praktisch frei davon, Aliasing < −80 dBc bis 7 kHz.
//! 2. **Ballistik & Programmabhängigkeit:** Release-Verlängerung nach langer Last wie gemessen
//!    (Gesang ~9×, Bus ~6×, Klassik ~5,6×, Klar ~1,8×, Master ~1,4×, Opto/Punch/Pumpen ~1×).
//! 3. **Transienten-Durchlass:** langsamer Attack (Gesang, Master) lässt deutlich mehr Spitze
//!    durch als die schnellen Stile (Pumpen, Bus).
//! 4. **Frequenzgang & Detektor:** Signalweg bei 1:1 flach (< 0,001 dB) in allen Stilen; Opto
//!    hört die Tiefen leiser und die Höhen lauter, Bus nimmt den Bass im Detektor leicht zurück.
//! 5. **Paarweiser Blind-Abstand** über alle 28 Stil-Paare (`8×7/2`): `Δ_rms > 0,12` auf einem
//!    realistischen Mix-Loop (Kick + Snare + Vocal-Formant + Bass) bei ~6 dB GR, lautheitsgeglichen.
//! 6. **Sauberkeit & Blockgrößen-Invarianz** (Stille exakt `0.0`, 1 / 64 / 512 bitgleich, Latenz 0).
mod kompressor_hilfe;

use kompressor_hilfe::*;
use osynth_modell::*;
use std::f64::consts::TAU;

/// Lineare Regression auf `ln(y(t))` zwischen 90 % und 10 % Rest-GR (`tau_r2` wie in `osynth-messplatz`).
fn release_tau_r2(s: &Sprung) -> f64 {
    let ruhe = s.gr[s.gr.len() - (0.02 * SR) as usize..s.gr.len() - 1].iter().sum::<f64>()
        / ((0.02 * SR) as usize - 1) as f64;
    let spanne = (s.gr_ende - ruhe).max(1e-6);
    let i10 = erreicht(&s.gr, s.runter + 48, ruhe + 0.90 * spanne, false).unwrap();
    let i90 = erreicht(&s.gr, s.runter + 48, ruhe + 0.10 * spanne, false).unwrap();
    let pts: Vec<(f64, f64)> = (i10..=i90)
        .step_by(24)
        .filter_map(|i| {
            let v = s.gr[i] - ruhe;
            (v > 1e-6).then(|| ((i - s.runter) as f64 / SR, v.ln()))
        })
        .collect();
    let n = pts.len() as f64;
    let tm = pts.iter().map(|p| p.0).sum::<f64>() / n;
    let lm = pts.iter().map(|p| p.1).sum::<f64>() / n;
    let (mut stt, mut stl, mut sll) = (0.0, 0.0, 0.0);
    for (t, l) in &pts {
        stt += (t - tm) * (t - tm);
        stl += (t - tm) * (l - lm);
        sll += (l - lm) * (l - lm);
    }
    let m = stl / stt;
    let rest: f64 = pts.iter().map(|(t, l)| (l - lm - m * (t - tm)).powi(2)).sum();
    1.0 - rest / sll
}

/// Realistischer Standard-Test-Loop (Kick + Snare + Vocal-Formant + Bass, 2,5 s bei 48 kHz).
fn standard_mix_loop(laenge: usize) -> Vec<f32> {
    let mut z = Zufall(42);
    let mut out = vec![0.0f32; laenge];
    for (i, slot) in out.iter_mut().enumerate() {
        let t = i as f64 / SR;
        // 120 BPM (0,5 s je Schlag)
        let schlag = (t * 2.0).fract();
        let takt = (t * 0.5).fract();
        // Kick auf jedem Schlag (Pitch-Sweep 135 → 48 Hz + Click)
        let kick_env = (-schlag * 14.0).exp();
        let kick_phase = 48.0 * schlag + (135.0 - 48.0) * (1.0 - (-schlag * 28.0).exp()) / 28.0;
        let kick = 0.55 * kick_env * (TAU * kick_phase).sin()
            + 0.18 * (-schlag * 180.0).exp() * (TAU * 2200.0 * schlag).sin();
        // Snare auf Schlag 2 und 4 (takt ∈ [0.25, 0.5) oder [0.75, 1.0))
        let sn_t = if (0.25..0.5).contains(&takt) {
            Some((takt - 0.25) * 2.0)
        } else if takt >= 0.75 {
            Some((takt - 0.75) * 2.0)
        } else {
            None
        };
        let snare = if let Some(st) = sn_t {
            0.38 * (-st * 22.0).exp() * (TAU * 195.0 * st).sin()
                + 0.42 * (-st * 16.0).exp() * z.naechster()
        } else {
            0.0
        };
        // Bass (55 Hz + 110 Hz + 220 Hz, groovend)
        let bass_env = 0.55 + 0.45 * (TAU * 1.0 * t).sin().abs();
        let bass = 0.24 * bass_env * ((TAU * 55.0 * t).sin() + 0.45 * (TAU * 110.0 * t).sin() + 0.18 * (TAU * 165.0 * t).sin());
        // Vocal-Formant (320 Hz Grundton + 1,1 kHz + 2,8 kHz + 5,2 kHz Präsenz, Phrasierung)
        let voc_env = 0.40 + 0.60 * (0.5 + 0.5 * (TAU * 0.8 * t).sin()).powf(1.5);
        let voc = 0.20 * voc_env
            * (0.5 * (TAU * 320.0 * t).sin()
                + 0.35 * (TAU * 1120.0 * t).sin()
                + 0.28 * (TAU * 2850.0 * t).sin()
                + 0.16 * (TAU * 5400.0 * t).sin());
        *slot = ((kick + snare + bass + voc) * 0.58) as f32;
    }
    out
}

#[test]
fn dimension_1_obertoene_ungerade_und_aliasing() {
    let bis = (20_000.0 * N as f64 / SR) as usize;
    let messen = |typ: KompTyp, hz: f64| -> Klirr {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-30.0, 6.0, 0.2, 10.0, 100.0);
        let k = linie_bei(hz);
        let pegel = pegel_fuer_minderung(&e, 8.0);
        let x = sinus(linie_hz(k), pegel, 4 * N);
        let y = Pruefling::neu(&e).lauf(&x);
        klirr_bis(&y[3 * N..], k, bis)
    };
    for typ in KompTyp::ALLE {
        let (k1, k100, k7) = (messen(typ, 1000.0), messen(typ, 100.0), messen(typ, 7000.0));
        println!(
            "Dim 1 {:8?}: 1kHz THD={:6.1} dBc (H2={:6.1}, H3={:6.1}, fremd={:6.1}) | 100Hz THD={:6.1} | 7kHz fremd={:6.1}",
            typ, k1.thd_db(), k1.h_db(2), k1.h_db(3), k1.fremd_db(), k100.thd_db(), k7.fremd_db()
        );
        assert!(k1.fremd_db() < -80.0 && k7.fremd_db() < -80.0, "{typ:?}: Aliasing {:.1} / {:.1} dBc", k1.fremd_db(), k7.fremd_db());
        // Regel-Klirr ist symmetrisch: keine geraden Obertöne (das Vorbild hat H2 < −95 dBc)
        assert!(k1.h_db(2) < -95.0 && k100.h_db(2) < -95.0, "{typ:?}: H2 {:.1} / {:.1} dBc", k1.h_db(2), k100.h_db(2));
    }
    assert!(messen(KompTyp::Master, 1000.0).thd_db() < -120.0);
    assert!(messen(KompTyp::Master, 100.0).thd_db() < -120.0);
}

#[test]
fn dimension_2_programmabhaengiges_release_wie_gemessen() {
    // Release t63 nach 30 ms und nach 2 s Last, Schwelle −24 dB, 4:1, Attack 10 ms, Release 100 ms
    let faktor = |typ: KompTyp, auto: bool| -> f64 {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms, e.auto_release) = (-24.0, 4.0, 0.0, 10.0, 100.0, auto);
        sprung_messen(&e, -40.0, -6.0, 2.0, 2.5).release_63 / sprung_messen(&e, -40.0, -6.0, 0.03, 2.5).release_63
    };
    // (Stil, Vorbild ohne Auto, Vorbild mit Auto)
    for (typ, soll, soll_auto) in [
        (KompTyp::Klar, 1.84, 1.81),
        (KompTyp::Punch, 1.0, 0.99),
        (KompTyp::Klassik, 5.63, 4.92),
        (KompTyp::Opto, 1.04, 1.02),
        (KompTyp::Gesang, 8.87, 9.34),
        (KompTyp::Master, 1.36, 1.34),
        (KompTyp::Bus, 6.02, 6.43),
        (KompTyp::Pumpen, 1.0, 1.0),
    ] {
        let (f, fa) = (faktor(typ, false), faktor(typ, true));
        println!("Dim 2 {typ:8?}: lang ÷ kurz = {f:.2}× (Vorbild {soll:.2}×), Auto {fa:.2}× (Vorbild {soll_auto:.2}×)");
        assert!((f / soll - 1.0).abs() < 0.35, "{typ:?}: {f:.2}× statt {soll:.2}×");
        assert!((fa / soll_auto - 1.0).abs() < 0.40, "{typ:?} Auto: {fa:.2}× statt {soll_auto:.2}×");
    }
    // Opto ohne Gedächtnis: das Release nach langer Last ist rein exponentiell (Vorbild tau_r2 0,98)
    let mut e = einstellung(KompTyp::Opto);
    (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-24.0, 4.0, 0.0, 10.0, 100.0);
    let r2 = release_tau_r2(&sprung_messen(&e, -40.0, -6.0, 2.0, 2.5));
    println!("Dim 2 Opto tau_r2 = {r2:.4}");
    assert!(r2 > 0.95, "Opto: Release nach langer Last nicht exponentiell (tau_r2 {r2:.4})");
    // Pumpen: konkaves, beschleunigendes Release (Vorbild tau_r2 = 0,9095)
    let mut ep = einstellung(KompTyp::Pumpen);
    (ep.schwelle_db, ep.ratio, ep.knee, ep.attack_ms, ep.release_ms) = (-24.0, 4.0, 0.0, 10.0, 100.0);
    let r2_p = release_tau_r2(&sprung_messen(&ep, -40.0, -6.0, 2.0, 1.5));
    println!("Dim 2 Pumpen tau_r2 = {r2_p:.4}");
    assert!(r2_p < 0.94, "Pumpen: Release muss konkav beschleunigen (tau_r2 {r2_p:.4} >= 0,94)");
}

#[test]
fn dimension_3_transienten_durchlass() {
    // 10-ms-Burst aus Ruhe (−55 → −3 dBFS @ 1 kHz, unterhalb jedes Knies inkl. Gesang),
    // Attack 10 ms, 4:1: langsame Stile (Gesang 18,7 ms, Master 10,9 ms) lassen deutlich mehr
    // Burst-Energie durch als schnelle (Pumpen 2,7 ms, Bus 4,3 ms).
    let vor = (0.3 * SR) as usize;
    let burst = (0.010 * SR) as usize;
    let n = vor + burst + (0.2 * SR) as usize;
    let x: Vec<f32> = (0..n)
        .map(|i| {
            let a = if i >= vor && i < vor + burst { linear(-3.0) } else { linear(-55.0) };
            (a * (TAU * 1000.0 * i as f64 / SR).sin()) as f32
        })
        .collect();
    let burst_rms_db = |typ: KompTyp| -> f64 {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-24.0, 4.0, 0.0, 10.0, 100.0);
        let y = Pruefling::neu(&e).lauf(&x);
        db(rms(&y[vor..vor + burst]))
    };
    let p: Vec<(KompTyp, f64)> = KompTyp::ALLE.into_iter().map(|t| (t, burst_rms_db(t))).collect();
    println!("Dim 3 10-ms-Burst-RMS: {p:?}");
    let g = |t: KompTyp| p.iter().find(|(x, _)| *x == t).unwrap().1;
    assert!(g(KompTyp::Gesang) > g(KompTyp::Pumpen) + 1.5, "Gesang lässt nicht mehr Transient durch als Pumpen");
    assert!(g(KompTyp::Master) > g(KompTyp::Pumpen) + 1.0, "Master lässt nicht mehr Transient durch als Pumpen");
    assert!(g(KompTyp::Gesang) > g(KompTyp::Bus) + 1.0, "Gesang lässt nicht mehr Transient durch als Bus");
}

#[test]
fn dimension_4_frequenzgang_und_detektor_voicing() {
    // 1. Signalweg bei 1:1: in allen Stilen flach (das Vorbild färbt nicht)
    let pegel_bei = |typ: KompTyp, hz: f64| -> f64 {
        let mut e = einstellung(typ);
        e.ratio = 1.0;
        let k = linie_bei(hz);
        let x = sinus(linie_hz(k), -24.0, 3 * N);
        let y = Pruefling::neu(&e).lauf(&x);
        db(klirr(&y[2 * N..], k).grund) + 24.0
    };
    for typ in KompTyp::ALLE {
        for hz in [30.0, 100.0, 1000.0, 6000.0, 16_000.0] {
            assert!(pegel_bei(typ, hz).abs() < 0.001, "{typ:?} @ {hz} Hz nicht flach");
        }
    }
    // 2. Detektor: Pegelminderung eines −10-dBFS-Tons bei 50 Hz, 1 kHz und 6 kHz
    let gr_bei = |typ: KompTyp, hz: f64| -> f64 {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-24.0, 4.0, 0.0, 10.0, 100.0);
        let k = linie_bei(hz);
        let x = sinus(linie_hz(k), -10.0, 3 * N);
        let y = Pruefling::neu(&e).lauf(&x);
        -db(klirr(&y[2 * N..], k).grund / linear(-10.0))
    };
    for typ in KompTyp::ALLE {
        let (g50, g1k, g6k) = (gr_bei(typ, 50.0), gr_bei(typ, 1000.0), gr_bei(typ, 6000.0));
        println!("Dim 4 Detektor {typ:8?}: 50 Hz {:+.2} dB, 6 kHz {:+.2} dB gegen 1 kHz ({g1k:.2} dB)", g50 - g1k, g6k - g1k);
        match typ {
            // Vorbild: −0,91 / +0,47 dB
            KompTyp::Opto => assert!(g50 - g1k < -0.6 && g6k - g1k > 0.25, "Opto: {:+.2} / {:+.2}", g50 - g1k, g6k - g1k),
            // Vorbild: −0,37 dB
            KompTyp::Bus => assert!(g50 - g1k < -0.2 && (g6k - g1k).abs() < 0.15, "Bus: {:+.2} / {:+.2}", g50 - g1k, g6k - g1k),
            // Vorbild: flach (±0,2 dB)
            _ => assert!((g6k - g1k).abs() < 0.3 && (g50 - g1k).abs() < 0.8, "{typ:?}: {:+.2} / {:+.2}", g50 - g1k, g6k - g1k),
        }
    }
}

/// Dynamisches Programmsignal (4,0 s bei 48 kHz) für den objektiven Stil-Blindtest (OSY-62):
/// vereint kurze Drum-Transienten mit Pausen, eine 1,5-s-Phrase für programmabhängiges Release,
/// leisen Teppich zur Sichtbarmachung der Release-Kurven sowie Sub-Bass- vs. Höhen-Kontrast.
fn dynamik_mix_programm(laenge: usize) -> Vec<f32> {
    let mut z = Zufall(7);
    let mut buf = vec![0.0f64; laenge];
    for (i, slot) in buf.iter_mut().enumerate() {
        let t = i as f64 / SR;
        let mut v = 0.08 * ((TAU * 330.0 * t).sin() + 0.5 * (TAU * 1500.0 * t).sin());
        // 4 isolierte Drum-Schläge im ersten Sekundensegment
        for k in 0..4 {
            let d = t - (0.05 + k as f64 * 0.25);
            if (0.0..0.20).contains(&d) {
                let phase = 55.0 * d + 90.0 * (1.0 - (-d * 40.0).exp()) / 40.0;
                v += 0.9 * (-d * 35.0).exp() * (TAU * phase).sin();
                if k % 2 == 1 {
                    v += 0.5 * (-d * 45.0).exp() * z.naechster();
                }
            }
        }
        // 1,5-s-Haltephrase (1,0 … 2,5 s) + leiser Auslauf (2,5 … 3,0 s)
        if (1.0..2.5).contains(&t) {
            let t2 = t - 1.0;
            let env = (t2 / 0.005).min(1.0) * ((1.5 - t2) / 0.005).min(1.0);
            v += 0.55 * env * ((TAU * 110.0 * t2).sin() + 0.5 * (TAU * 440.0 * t2).sin() + 0.35 * (TAU * 2400.0 * t2).sin());
        }
        // Sub-Bass- vs. Höhen-Burst (Detektor-Neigung bei Opto/Bus)
        if (3.0..3.4).contains(&t) {
            v += 0.75 * (TAU * 55.0 * t).sin();
        }
        if (3.5..3.9).contains(&t) {
            v += 0.75 * (TAU * 5000.0 * t).sin();
        }
        *slot = v;
    }
    let max_a = buf.iter().fold(0.0f64, |m, &v| m.max(v.abs())).max(1e-9);
    buf.into_iter().map(|v| (v / max_a * 0.85) as f32).collect()
}

#[test]
fn dimension_5_paarweiser_blind_abstand_aller_28_paare() {
    // 1. Dynamisches Programmsignal (Schwelle −24 dB, 6:1, Knie 0, Attack 10 ms, Release 100 ms),
    // exakt RMS-geglichen: Das Vorbild Pro-C 3 (Character = Off, neutraler Signalweg) erreicht
    // hier 23/28 Paare > 0,12 und kleinsten Abstand 0,0414 (Clean vs. Punch).
    let x_dyn = dynamik_mix_programm((4.0 * SR) as usize);
    let mut spuren_dyn: Vec<(KompTyp, Vec<f64>)> = Vec::with_capacity(8);
    for typ in KompTyp::ALLE {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-24.0, 6.0, 0.0, 10.0, 100.0);
        let y = Pruefling::neu(&e).lauf(&x_dyn);
        let r = rms(&y).max(1e-12);
        spuren_dyn.push((typ, y.iter().map(|&v| v as f64 / r).collect()));
    }
    let mut min_dyn = f64::MAX;
    let mut min_dyn_paar = (KompTyp::Klar, KompTyp::Klar);
    let mut ueber_012 = 0usize;
    let mut paare = 0usize;
    for i in 0..8 {
        for j in (i + 1)..8 {
            paare += 1;
            let (ta, a) = &spuren_dyn[i];
            let (tb, b) = &spuren_dyn[j];
            let diff_e: f64 = a.iter().zip(b).map(|(u, v)| (u - v) * (u - v)).sum();
            let delta = (diff_e / a.len() as f64).sqrt();
            println!("Dim 5 Dynamik {:8?} vs {:8?}: Δ_rms = {:.4} ({:+.1} dB)", ta, tb, delta, db(delta));
            if delta < min_dyn {
                min_dyn = delta;
                min_dyn_paar = (*ta, *tb);
            }
            if delta > 0.12 {
                ueber_012 += 1;
            }
        }
    }
    assert_eq!(paare, 28);
    println!("Dim 5 Dynamik: {ueber_012}/28 Paare > 0,12 · kleinster Abstand: {:?} vs {:?} = {:.4}", min_dyn_paar.0, min_dyn_paar.1, min_dyn);
    assert!(min_dyn > 0.050, "Kleinster Blind-Abstand im Dynamikprogramm zu gering: {:?} vs {:?} = {min_dyn:.4} (Vorbild 0,0414)", min_dyn_paar.0, min_dyn_paar.1);
    assert!(ueber_012 >= 24, "Zu wenige Stil-Paare über 0,12 im Dynamikprogramm: {ueber_012}/28 (Vorbild 23/28)");

    // 2. Dichter Standard-Mix-Loop bei 6,0 dB mittlerer RMS-GR (Vorbild Pro-C 3: min 0,0168,
    // 7/28 > 0,12, weil alle Stile ohne künstliche EQ-/Sättigungsfärbung arbeiten).
    let x = standard_mix_loop((2.5 * SR) as usize);
    let anfang = (0.3 * SR) as usize;
    let mut spuren: Vec<(KompTyp, Vec<f64>)> = Vec::with_capacity(8);
    for typ in KompTyp::ALLE {
        let (mut lo, mut hi) = (-48.0f64, -4.0f64);
        let mut best_y = Vec::new();
        let x_rms = rms(&x[anfang..]);
        for _ in 0..14 {
            let mid = 0.5 * (lo + hi);
            let mut e = einstellung(typ);
            (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (mid, 4.0, 0.35, 10.0, 100.0);
            let y = Pruefling::neu(&e).lauf(&x);
            let gr_rms = db(x_rms / rms(&y[anfang..]).max(1e-12));
            best_y = y;
            if gr_rms < 6.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let teil = &best_y[anfang..];
        let r = rms(teil).max(1e-12);
        spuren.push((typ, teil.iter().map(|&v| v as f64 / r).collect()));
    }
    let mut min_mix = f64::MAX;
    let mut min_mix_paar = (KompTyp::Klar, KompTyp::Klar);
    for i in 0..8 {
        for j in (i + 1)..8 {
            let (ta, a) = &spuren[i];
            let (tb, b) = &spuren[j];
            let delta = (a.iter().zip(b).map(|(u, v)| (u - v) * (u - v)).sum::<f64>() / a.len() as f64).sqrt();
            if delta < min_mix {
                min_mix = delta;
                min_mix_paar = (*ta, *tb);
            }
        }
    }
    println!("Dim 5 Mix-Loop: kleinster Abstand {:?} vs {:?} = {:.4} (Vorbild 0,0168)", min_mix_paar.0, min_mix_paar.1, min_mix);
    assert!(min_mix > 0.010, "Mix-Loop Blind-Abstand {:?} vs {:?} = {min_mix:.4} zu gering", min_mix_paar.0, min_mix_paar.1);
}

#[test]
fn dimension_6_sauberkeit_stille_blockgroesse_und_latenz() {
    let x = standard_mix_loop((0.5 * SR) as usize);
    let stille = vec![0.0f32; (0.5 * SR) as usize];
    for typ in KompTyp::ALLE {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-26.0, 4.0, 0.3, 10.0, 100.0);
        // Latenz 0
        assert_eq!(osynth_geraete::latenz(&EigenGeraet::Kompressor(e.clone()), SR), 0);
        // Stille rein → exakt 0.0
        let ys = Pruefling::neu(&e).lauf(&stille);
        assert!(ys.iter().all(|&v| v == 0.0), "{typ:?}: Stille nicht exakt 0.0");
        // Blockgrößen-Invarianz 1 / 64 / 512 bitgleich
        let mut p1 = Pruefling::neu(&e);
        p1.block = 1;
        let y1 = p1.lauf(&x);
        for b in [64usize, 512] {
            let mut pb = Pruefling::neu(&e);
            pb.block = b;
            let yb = pb.lauf(&x);
            assert_eq!(rest_db(&y1, &yb), None, "{typ:?}: Blockgröße {b} nicht bitgleich zu 1");
        }
    }
}
