//! Objektive Akustik- & Blind-Unterscheidbarkeits-Suite für `OSYNTH Kompressor` (`OSY-72`, P3):
//!
//! Prüft alle 6 verbindlichen Messdimensionen aus Recherche `0308`, Abschnitt 2.3 P3:
//! 1. **THD & H2/H3-Signatur** (1 kHz & 100 Hz bei 8 dB GR + Bass-Fluss + Aliasing < −80 dB).
//! 2. **Step-Response & Ballistik** (Attack-Spreizung über alle Typen, Opto-T4B-`tau_r2 < 0,90`
//!    und Gedächtnis-Release ≥ 3× nach 2,5 s Last vs. 30 ms Impuls, typ-spezifisches Auto-Release).
//! 3. **Attack-Überschwinger / Transienten-Snap** (10-ms-Burst-Crest-Staffelung).
//! 4. **Frequenzgang & Detektor-Voicing** (Digital `< 0,001 dB` flach, Analog-Voicing-Konturen,
//!    BusVca Sub-HPF im Detektor, Opto R37-Präsenz im Detektor).
//! 5. **Paarweiser Blind-Abstand** über ALLE 21 Typ-Paare (`7×6/2`): `Δ_rms > 0,12` auf einem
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
fn dimension_1_thd_h2_h3_bassfluss_und_aliasing() {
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

    let mut thd_1k = [0.0f64; 7];
    for typ in KompTyp::ALLE {
        let k1 = messen(typ, 1000.0);
        let k100 = messen(typ, 100.0);
        thd_1k[typ as usize] = k1.thd_db();
        println!(
            "Dim 1 {:11?}: 1kHz THD={:6.1} dBc (H2={:6.1}, H3={:6.1}, H5={:6.1}, fremd={:6.1}) | 100Hz THD={:6.1} dBc",
            typ,
            k1.thd_db(),
            k1.h_db(2),
            k1.h_db(3),
            k1.h_db(5),
            k1.fremd_db(),
            k100.thd_db()
        );
        assert!(k1.fremd_db() < -80.0, "{typ:?} @ 1 kHz: Aliasing {:.1} dBc >= −80 dBc", k1.fremd_db());
    }

    // 1. Digital: klinisch rein
    assert!(thd_1k[KompTyp::Digital as usize] < -140.0);

    // 2. Opto: stark H2-dominant (H2 > H3 + 8 dB, H2 ∈ [−36, −26] dBc)
    let opto = messen(KompTyp::Opto, 1000.0);
    assert!(opto.h_db(2) > opto.h_db(3) + 8.0, "Opto H2={} vs H3={}", opto.h_db(2), opto.h_db(3));
    assert!(opto.h_db(2) >= -36.0 && opto.h_db(2) <= -26.0, "Opto H2={:.1} dBc außerhalb [-36, -26]", opto.h_db(2));

    // 3. VintageFet: höchster Klirr aller Typen, THD ∈ [−30, −22] dBc, H2 & H3 beide > −34 dBc
    let vfet = messen(KompTyp::VintageFet, 1000.0);
    assert!(vfet.thd_db() >= -30.0 && vfet.thd_db() <= -22.0, "VintageFet THD={:.1}", vfet.thd_db());
    assert!(vfet.h_db(2) > -34.0 && vfet.h_db(3) > -34.0, "VintageFet H2={:.1}, H3={:.1}", vfet.h_db(2), vfet.h_db(3));
    for typ in KompTyp::ALLE.into_iter().filter(|t| *t != KompTyp::VintageFet) {
        assert!(vfet.thd_db() > thd_1k[typ as usize] + 1.5, "VintageFet muss am stärksten färben ({:.1} vs {typ:?} {:.1})", vfet.thd_db(), thd_1k[typ as usize]);
    }

    // 4. BusVca & StudioVca: H3 > H2 + 6 dB
    for typ in [KompTyp::BusVca, KompTyp::StudioVca] {
        let k = messen(typ, 1000.0);
        assert!(k.h_db(3) > k.h_db(2) + 6.0, "{typ:?} H3={:.1} vs H2={:.1}", k.h_db(3), k.h_db(2));
    }

    // 5. Bass-Fluss: 100 Hz erzeugt bei Opto, VintageFet und BusVca ≥ +3 dB mehr Klirr als 1 kHz
    for typ in [KompTyp::Opto, KompTyp::VintageFet, KompTyp::BusVca] {
        let k1 = messen(typ, 1000.0);
        let k100 = messen(typ, 100.0);
        assert!(k100.thd_db() >= k1.thd_db() + 3.0, "{typ:?} Bass-Fluss: 100 Hz {:.1} vs 1 kHz {:.1}", k100.thd_db(), k1.thd_db());
    }

    // 6. Aliasing-Prüfung bei 7 kHz (bis 20 kHz < −80 dBc)
    for typ in KompTyp::ALLE {
        let k7 = messen(typ, 7000.0);
        assert!(k7.fremd_db() < -80.0, "{typ:?} @ 7 kHz: Aliasing {:.1} dBc", k7.fremd_db());
    }
}

#[test]
fn dimension_2_step_response_attack_spreizung_opto_t4b_und_auto_release() {
    // 1. Attack-Spreizung bei Regler 10 ms, 4:1, Sprung −40 → −6 dBFS (Schwelle −26 dB)
    let mut attacks = [0.0f64; 7];
    for typ in KompTyp::ALLE {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-26.0, 4.0, 0.0, 10.0, 100.0);
        let s = sprung_messen(&e, -40.0, -6.0, 0.5, 0.6);
        attacks[typ as usize] = s.attack_63;
        println!("Dim 2 Attack {:11?}: attack_63={:.2} ms, release_63={:.1} ms", typ, s.attack_63, s.release_63);
    }
    assert!(attacks[KompTyp::VintageFet as usize] < 1.0, "VintageFet Attack {:.2} ms", attacks[KompTyp::VintageFet as usize]);
    assert!(attacks[KompTyp::StudioFet as usize] < 1.0, "StudioFet Attack {:.2} ms", attacks[KompTyp::StudioFet as usize]);
    assert!((2.0..=4.5).contains(&attacks[KompTyp::StudioVca as usize]), "StudioVca Attack {:.2} ms", attacks[KompTyp::StudioVca as usize]);
    assert!((7.5..=11.5).contains(&attacks[KompTyp::BusVca as usize]), "BusVca Attack {:.2} ms", attacks[KompTyp::BusVca as usize]);
    assert!((8.0..=11.5).contains(&attacks[KompTyp::Digital as usize]), "Digital Attack {:.2} ms", attacks[KompTyp::Digital as usize]);
    assert!(attacks[KompTyp::Opto as usize] > 14.0, "Opto Attack {:.2} ms muss > 14 ms sein", attacks[KompTyp::Opto as usize]);

    // 2. Opto-Zweistufen-Beweis (T4B): tau_r2 < 0,90 und 10-90-%-Release nach 2,5 s Last ≥ 3× länger als nach 30 ms Impuls
    let mut e_opto = einstellung(KompTyp::Opto);
    (e_opto.schwelle_db, e_opto.ratio, e_opto.knee, e_opto.attack_ms, e_opto.release_ms) = (-26.0, 4.0, 0.0, 10.0, 100.0);
    let s_kurz = sprung_messen(&e_opto, -40.0, -6.0, 0.030, 1.5);
    let s_lang = sprung_messen(&e_opto, -40.0, -6.0, 2.500, 4.5);
    let r2 = release_tau_r2(&s_lang);
    let faktor = s_lang.release_90_10 / s_kurz.release_90_10;
    println!(
        "Dim 2 Opto-T4B: kurz 90-10={:.0} ms | lang 90-10={:.0} ms ({:.2}×) | tau_r2={:.4}",
        s_kurz.release_90_10, s_lang.release_90_10, faktor, r2
    );
    assert!(r2 < 0.90, "Opto T4B tau_r2={r2:.4} muss < 0,90 sein");
    assert!(faktor >= 3.0, "Opto Gedächtnis-Release Faktor {faktor:.2}× muss ≥ 3,0× sein");

    // 3. Auto-Release-Differenzierung: BusVca ≠ Opto ≠ Digital (≥ 25 % Abstand in t63_s nach 2,0 s Last)
    let auto_t63 = |typ: KompTyp| -> f64 {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms, e.auto_release) = (-30.0, 4.0, 0.0, 10.0, 100.0, true);
        sprung_messen(&e, -45.0, -6.0, 2.0, 4.5).release_63
    };
    let (r_dig, r_bus, r_opto) = (auto_t63(KompTyp::Digital), auto_t63(KompTyp::BusVca), auto_t63(KompTyp::Opto));
    println!("Dim 2 Auto-Release t63: Digital={r_dig:.1} ms | BusVca={r_bus:.1} ms | Opto={r_opto:.1} ms");
    let abstand = |a: f64, b: f64| (a - b).abs() / a.min(b).max(1e-6);
    assert!(abstand(r_dig, r_bus) >= 0.25, "Digital vs BusVca Auto-Release zu nah: {r_dig:.1} vs {r_bus:.1}");
    assert!(abstand(r_dig, r_opto) >= 0.25, "Digital vs Opto Auto-Release zu nah: {r_dig:.1} vs {r_opto:.1}");
    assert!(abstand(r_bus, r_opto) >= 0.25, "BusVca vs Opto Auto-Release zu nah: {r_bus:.1} vs {r_opto:.1}");
}

#[test]
fn dimension_3_transienten_snap_und_crest_staffelung() {
    // 10-ms-Burst (−30 → −3 dBFS @ 1 kHz), Attack 10 ms, 4:1:
    // KlassikVca & Opto lassen > +3 dB mehr Initial-Transient durch als StudioFet / VintageFet.
    let vor = (0.3 * SR) as usize;
    let burst = (0.010 * SR) as usize;
    let nach = (0.2 * SR) as usize;
    let n = vor + burst + nach;
    let x: Vec<f32> = (0..n)
        .map(|i| {
            let a = if i >= vor && i < vor + burst { linear(-3.0) } else { linear(-30.0) };
            (a * (TAU * 1000.0 * i as f64 / SR).sin()) as f32
        })
        .collect();

    let burst_spitze_db = |typ: KompTyp| -> f64 {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-24.0, 4.0, 0.0, 10.0, 100.0);
        let y = Pruefling::neu(&e).lauf(&x);
        db(spitze(&y[vor..vor + burst]))
    };

    let (p_kl, p_op, p_sf, p_vf) = (
        burst_spitze_db(KompTyp::KlassikVca),
        burst_spitze_db(KompTyp::Opto),
        burst_spitze_db(KompTyp::StudioFet),
        burst_spitze_db(KompTyp::VintageFet),
    );
    println!("Dim 3 10-ms-Burst-Spitze: KlassikVca={p_kl:+.2} | Opto={p_op:+.2} | StudioFet={p_sf:+.2} | VintageFet={p_vf:+.2} dBFS");
    assert!(p_kl > p_sf + 3.0 && p_kl > p_vf + 3.0, "KlassikVca Transient-Durchlass zu klein");
    assert!(p_op > p_sf + 3.0 && p_op > p_vf + 3.0, "Opto Transient-Durchlass zu klein");
}

#[test]
fn dimension_4_frequenzgang_und_detektor_voicing() {
    // 1. Flach-Durchgang (Ratio 1:1): Digital < 0,001 dB über 30 Hz – 16 kHz;
    //    jeder Analog-Typ trifft seine Ziel-Kontur innerhalb ±0,3 dB.
    let pegel_bei = |typ: KompTyp, hz: f64| -> f64 {
        let mut e = einstellung(typ);
        e.ratio = 1.0;
        let k = linie_bei(hz);
        let x = sinus(linie_hz(k), -24.0, 3 * N);
        let y = Pruefling::neu(&e).lauf(&x);
        db(klirr(&y[2 * N..], k).grund) + 24.0
    };
    for hz in [30.0, 100.0, 220.0, 1000.0, 2000.0, 3200.0, 6000.0, 10_000.0, 16_000.0] {
        assert!(pegel_bei(KompTyp::Digital, hz).abs() < 0.001, "Digital @ {hz} Hz nicht flach");
    }
    assert!((pegel_bei(KompTyp::Opto, 220.0) - 1.3).abs() < 0.3, "Opto @ 220 Hz: {:.2} dB", pegel_bei(KompTyp::Opto, 220.0));
    assert!((pegel_bei(KompTyp::VintageFet, 2000.0) - 1.6).abs() < 0.3, "VintageFet @ 2 kHz: {:.2} dB", pegel_bei(KompTyp::VintageFet, 2000.0));
    assert!((pegel_bei(KompTyp::StudioFet, 3200.0) - 0.9).abs() < 0.3, "StudioFet @ 3,2 kHz: {:.2} dB", pegel_bei(KompTyp::StudioFet, 3200.0));
    assert!((pegel_bei(KompTyp::KlassikVca, 100.0) - 0.8).abs() < 0.3, "KlassikVca @ 100 Hz: {:.2} dB", pegel_bei(KompTyp::KlassikVca, 100.0));
    assert!((pegel_bei(KompTyp::BusVca, 14_000.0) - 0.65).abs() < 0.3, "BusVca @ 14 kHz: {:.2} dB", pegel_bei(KompTyp::BusVca, 14_000.0));
    assert!((pegel_bei(KompTyp::StudioVca, 12_000.0) - 0.55).abs() < 0.3, "StudioVca @ 12 kHz: {:.2} dB", pegel_bei(KompTyp::StudioVca, 12_000.0));

    // 2. Detektor-Kurve:
    //    - BusVca reduziert bei 50 Hz ≥ 2,5 dB WENIGER als bei 1 kHz (Sub-HPF gegen Kick-Pumpen!)
    //    - Opto reduziert bei 4 kHz ≥ 1,5 dB MEHR als bei 500 Hz (R37-Präsenz-Geist!)
    let gr_bei = |typ: KompTyp, hz: f64| -> f64 {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-26.0, 4.0, 0.0, 10.0, 150.0);
        let k = linie_bei(hz);
        let x = sinus(linie_hz(k), -10.0, 3 * N);
        let mut p = Pruefling::neu(&e);
        p.lauf(&x);
        p.geteilt.anzeige.minderung_db.lesen() as f64
    };
    let (bus_50, bus_1k) = (gr_bei(KompTyp::BusVca, 50.0), gr_bei(KompTyp::BusVca, 1000.0));
    let (opto_500, opto_4k) = (gr_bei(KompTyp::Opto, 500.0), gr_bei(KompTyp::Opto, 4000.0));
    println!("Dim 4 Detektor: BusVca 50Hz={bus_50:.2} vs 1kHz={bus_1k:.2} dB | Opto 500Hz={opto_500:.2} vs 4kHz={opto_4k:.2} dB");
    assert!(bus_1k - bus_50 >= 2.5, "BusVca Sub-HPF im Detektor zu schwach ({bus_50:.2} vs {bus_1k:.2})");
    assert!(opto_4k - opto_500 >= 1.5, "Opto R37-Präsenz im Detektor zu schwach ({opto_500:.2} vs {opto_4k:.2})");
}

#[test]
fn dimension_5_paarweiser_blind_abstand_alle_21_paare_ueber_012() {
    // Standard-Mix-Loop (Kick + Snare + Vocal-Formant + Bass), 2,5 s, ~6 dB mittlere GR je Typ,
    // exakt lautheitsgeglichen (RMS ±0,001 dB). Jedes der 21 Typ-Paare muss Δ_rms > 0,12 erreichen!
    let x = standard_mix_loop((2.5 * SR) as usize);
    let anfang = (0.3 * SR) as usize; // Einschwingzeit überspringen

    let mut spuren: Vec<(KompTyp, Vec<f64>)> = Vec::with_capacity(7);
    for typ in KompTyp::ALLE {
        // Schwelle per Bisektion auf exakt ~6,0 dB mittlere RMS-Reduktion kalibrieren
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
        // Exakter RMS-Pegelausgleich auf 1,0 im Auswertefenster
        let teil = &best_y[anfang..];
        let r = rms(teil).max(1e-12);
        let norm: Vec<f64> = teil.iter().map(|&v| v as f64 / r).collect();
        spuren.push((typ, norm));
    }

    let mut min_delta = f64::MAX;
    let mut min_paar = (KompTyp::Digital, KompTyp::Digital);
    let mut paare = 0usize;
    let mut zu_nah = Vec::new();
    for i in 0..7 {
        for j in (i + 1)..7 {
            paare += 1;
            let (ta, a) = &spuren[i];
            let (tb, b) = &spuren[j];
            let diff_e: f64 = a.iter().zip(b).map(|(u, v)| (u - v) * (u - v)).sum();
            let delta = (diff_e / a.len() as f64).sqrt();
            println!("Dim 5 Blind-Abstand {:11?} vs {:11?}: Δ_rms = {:.3} ({:+.1} dB)", ta, tb, delta, db(delta));
            if delta < min_delta {
                min_delta = delta;
                min_paar = (*ta, *tb);
            }
            if delta <= 0.12 {
                zu_nah.push(format!("{ta:?} vs {tb:?} = {delta:.4}"));
            }
        }
    }
    assert_eq!(paare, 21);
    println!("Dim 5 Zusammenfassung: 21/21 Paare · kleinster Abstand: {:?} vs {:?} = {:.3}", min_paar.0, min_paar.1, min_delta);
    assert!(zu_nah.is_empty(), "Folgende Paare sind im Blindtest zu ähnlich (SOLL > 0,12): {}", zu_nah.join(", "));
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
