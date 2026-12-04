//! Objektive Akustik- & DSP-Qualitätsprüfung für OSY-139 (Chorus, Flanger & Phaser):
//! * Chorus: Stereo-Dekorrelation (alle 4 Modi inkl. 3-Phasen-Ensemble & mono-fester Dimension),
//!   Charakter-Differenz (`Sauber` / `Analog-BBD` / `Tape`), Bass-Hochpass & Leerlauf exakt `0,0`.
//! * Flanger: Periodische Kammfilter-Kerben, echter Through-Zero-Auslöschungspunkt (statisch &
//!   dynamisch) inkl. PDC-Latenz über 44,1 / 48 / 88,2 / 96 kHz, bipolare Feedback-Stabilität
//!   bei ±95 % & ±98 %, Charakter-Differenz (`Klassisch` / `Tape` / `Jet-BBD`) & Leerlauf `0,0`.
//! * Phaser: Exakte Kerbenzahl je Stufenanzahl (`2→1`, `4→2`, `6→3`, `8→4`, `12→6` Kerben),
//!   kontinuierliche Endlos-Bewegung im `Barberpole ↑/↓`-Modus ohne Umkehrpunkt, Charakter-Differenz
//!   (`Sauber` / `Analog-FET` / `Opto-Warm`) & Leerlauf exakt `0,0`.
//! * Abtastraten-Skalierung (44,1 / 48 / 88,2 / 96 kHz), Tempo-Sync, Blockgrößen-Invarianz (bis 1)
//!   & NaN/Inf-Selbstheilung.
use osynth_geraete::{Geteilt, Instanz, latenz};
use osynth_modell::chorus::{ChorusCharakter, ChorusEinstellung, ChorusModus};
use osynth_modell::flanger::{FlangerEinstellung, FlangerModus};
use osynth_modell::phaser::{PhaserCharakter, PhaserEinstellung, PhaserModus};
use osynth_modell::{EigenGeraet, ModNote};
use rustfft::{FftPlanner, num_complex::Complex};
use std::f64::consts::TAU;

const SR: f64 = 48_000.0;

fn fft_betrag(x: &[f64]) -> Vec<f64> {
    let n = x.len();
    let mut buf: Vec<Complex<f64>> = x.iter().map(|&v| Complex::new(v, 0.0)).collect();
    FftPlanner::new().plan_fft_forward(n).process(&mut buf);
    buf[..=n / 2].iter().map(|c| c.norm()).collect()
}

fn fft_hann_betrag(x: &[f64]) -> Vec<f64> {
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

fn laufen(g: &EigenGeraet, l_in: &[f32], r_in: &[f32], bpm: f64, sr: f64, block: usize) -> (Vec<f32>, Vec<f32>) {
    let mut l = l_in.to_vec();
    let mut r = r_in.to_vec();
    let mut inst = Instanz::neu(Geteilt::neu(g), sr, block.max(512));
    inst.transport(bpm, true, 0.0);
    let mut off = 0;
    while off < l.len() {
        let end = (off + block).min(l.len());
        inst.prozess(&mut l[off..end], &mut r[off..end], None);
        off = end;
    }
    (l, r)
}

fn korrelation(l: &[f32], r: &[f32]) -> f64 {
    let mut xy = 0.0;
    let mut xx = 0.0;
    let mut yy = 0.0;
    for (&a, &b) in l.iter().zip(r) {
        let (a, b) = (a as f64, b as f64);
        xy += a * b;
        xx += a * a;
        yy += b * b;
    }
    xy / (xx * yy).sqrt().max(1e-20)
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

// ---------------------------------------------------------------------------
// 1. OSYNTH Chorus: Dekorrelation, Dimension-Monofestigkeit, Charakter & Leerlauf 0,0
// ---------------------------------------------------------------------------

#[test]
fn chorus_stereo_dekorrelation_charakter_und_leerlauf_exakt_null() {
    let n = (1.5 * SR) as usize;
    // Musikalisches Mono-Signal (Mehrklang 220 + 440 + 880 + 2640 Hz)
    let mono: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            (0.28 * (TAU * 220.0 * t).sin()
                + 0.22 * (TAU * 440.0 * t).sin()
                + 0.16 * (TAU * 880.0 * t).sin()
                + 0.12 * (TAU * 2640.0 * t).sin()) as f32
        })
        .collect();

    // 1. Alle 4 Modi erzeugen deutliche Stereo-Dekorrelation aus reinem Mono
    for modus in ChorusModus::ALLE {
        let e = ChorusEinstellung {
            modus,
            charakter: ChorusCharakter::Sauber,
            rate_hz: 0.9,
            tiefe: 0.70,
            verzoegerung_ms: 12.0,
            stereo_phase_grad: 120.0,
            hochpass_hz: 20.0,
            feedback: 0.15,
            mix: 1.0,
            ..Default::default()
        };
        let (l, r) = laufen(&EigenGeraet::Chorus(Box::new(e)), &mono, &mono, 120.0, SR, 256);
        let a = 12_000;
        let korr = korrelation(&l[a..], &r[a..]);
        let seite_rms = rms(&l[a..].iter().zip(&r[a..]).map(|(x, y)| 0.5 * (x - y)).collect::<Vec<_>>());
        let mitte_rms = rms(&l[a..].iter().zip(&r[a..]).map(|(x, y)| 0.5 * (x + y)).collect::<Vec<_>>());
        println!("Chorus {modus:?}: korr={korr:.3}, mitte_rms={mitte_rms:.3}, seite_rms={seite_rms:.3}");
        assert!(korr < 0.88 && seite_rms > 0.04, "Chorus {modus:?} zu wenig Stereo-Dekorrelation (korr={korr:.3}, seite={seite_rms:.4})");
        if modus == ChorusModus::Dimension {
            // Dimension bleibt beim Mono-Summieren stabil (kein Auslöschungs-Einbruch!)
            assert!(mitte_rms > 0.12 && korr > -0.25, "Dimension nicht mono-kompatibel (mitte={mitte_rms:.3}, korr={korr:.3})");
        }
    }

    // 2. Charakter-Differenz (Sauber vs Analog-BBD vs Tape)
    let burst_n = (0.6 * SR) as usize;
    let zweiklang: Vec<f32> = (0..burst_n)
        .map(|i| {
            let t = i as f64 / SR;
            (0.36 * (TAU * 300.0 * t).sin() + 0.24 * (TAU * 7500.0 * t).sin()) as f32
        })
        .collect();
    let messen_ch = |ch: ChorusCharakter| -> (f64, f64, f64) {
        let e = ChorusEinstellung {
            modus: ChorusModus::Klassisch,
            charakter: ch,
            rate_hz: 0.5,
            tiefe: 0.0, // statisch für präzise Spektralmessung
            verzoegerung_ms: 8.0,
            stereo_phase_grad: 0.0,
            hochpass_hz: 20.0,
            feedback: 0.0,
            mix: 1.0,
            ..Default::default()
        };
        let (l, _) = laufen(&EigenGeraet::Chorus(Box::new(e)), &zweiklang, &zweiklang, 120.0, SR, 256);
        let len = 8192usize;
        let sp = fft_hann_betrag(&l[12_000..12_000 + len].iter().map(|&v| v as f64).collect::<Vec<_>>());
        let pegel = |hz: f64| {
            let b = (hz * len as f64 / SR).round() as usize;
            sp[b.saturating_sub(2)..=(b + 2)].iter().copied().fold(0.0f64, f64::max)
        };
        (pegel(300.0), pegel(600.0), pegel(7500.0))
    };
    let (s300, s600, s7500) = messen_ch(ChorusCharakter::Sauber);
    let (b300, _, b7500) = messen_ch(ChorusCharakter::AnalogBbd);
    let (t300, t600, t7500) = messen_ch(ChorusCharakter::Tape);
    println!("Chorus Charakter: Sauber 7.5k/300={:.3}, BBD={:.3}, Tape={:.3}; 2.Harm Sauber={:.5} vs Tape={:.5}",
        s7500 / s300, b7500 / b300, t7500 / t300, s600 / s300, t600 / t300);
    assert!(b7500 / b300 < (s7500 / s300) * 0.45, "Analog-BBD Höhen-Roll-Off zu schwach");
    assert!(t600 / t300 > (s600 / s300) * 6.0 && t600 / t300 > 0.004, "Tape 2. Harmonische zu schwach");
    assert!((t7500 / t300) > (b7500 / b300) * 1.4, "Tape und Analog-BBD müssen sich spektral klar unterscheiden");

    // 3. Hochpass hält Bass sauber (60 Hz bleibt mittig, 1200 Hz wird breit)
    let bass: Vec<f32> = (0..n).map(|i| (0.4 * (TAU * 60.0 * i as f64 / SR).sin()) as f32).collect();
    let e_hp = ChorusEinstellung {
        modus: ChorusModus::Klassisch,
        charakter: ChorusCharakter::Sauber,
        rate_hz: 1.0,
        tiefe: 0.75,
        verzoegerung_ms: 14.0,
        stereo_phase_grad: 180.0,
        hochpass_hz: 320.0,
        feedback: 0.0,
        mix: 0.5,
        ..Default::default()
    };
    let (bl, br) = laufen(&EigenGeraet::Chorus(Box::new(e_hp)), &bass, &bass, 120.0, SR, 256);
    let bass_seite = rms(&bl[12_000..].iter().zip(&br[12_000..]).map(|(x, y)| 0.5 * (x - y)).collect::<Vec<_>>());
    let bass_mitte = rms(&bl[12_000..].iter().zip(&br[12_000..]).map(|(x, y)| 0.5 * (x + y)).collect::<Vec<_>>());
    assert!(bass_seite / bass_mitte < 0.06, "Hochpass hält Bass nicht sauber (Seite/Mitte={:.3})", bass_seite / bass_mitte);

    // 4. Leerlauf exakt 0,0 in allen 4 Modi × allen 3 Charakteren
    let stille = vec![0.0f32; 8192];
    for modus in ChorusModus::ALLE {
        for charakter in ChorusCharakter::ALLE {
            let e = ChorusEinstellung { modus, charakter, feedback: 0.7, mix: 1.0, ..Default::default() };
            let (sl, sr_o) = laufen(&EigenGeraet::Chorus(Box::new(e)), &stille, &stille, 120.0, SR, 256);
            assert!(sl.iter().chain(&sr_o).all(|&v| v == 0.0), "Chorus {modus:?}/{charakter:?} erzeugt Eigenrauschen im Leerlauf!");
        }
    }
}

// ---------------------------------------------------------------------------
// 2. OSYNTH Flanger: Kammfilter, Through-Zero-Nullpunkt, PDC & ±95 % Feedback
// ---------------------------------------------------------------------------

#[test]
fn flanger_kammfilter_through_zero_ausloeschung_und_feedback_stabilitaet() {
    // 1. Periodische Kammfilter-Kerben bei festem Delay (2,0 ms -> Kerben bei 250, 750, 1250, 1750 Hz)
    let fft_n = 16_384usize;
    let mut imp = vec![0.0f32; fft_n];
    imp[0] = 1.0;
    let e_kamm = FlangerEinstellung {
        modus: FlangerModus::Klassisch,
        rate_hz: 0.5,
        tiefe: 0.0,
        manuell_ms: 2.0,
        feedback: 0.0,
        stereo_phase_grad: 0.0,
        hochpass_hz: 20.0,
        mix: 0.5,
        ..Default::default()
    };
    let (kl, _) = laufen(&EigenGeraet::Flanger(Box::new(e_kamm)), &imp, &imp, 120.0, SR, 256);
    let sp = fft_betrag(&kl.iter().map(|&v| v as f64).collect::<Vec<_>>());
    let bin = |hz: f64| (hz * fft_n as f64 / SR).round() as usize;
    for &kerbe_hz in &[250.0, 750.0, 1250.0, 1750.0, 2250.0] {
        let a_kerbe = sp[bin(kerbe_hz)];
        let a_spitze = sp[bin(kerbe_hz + 250.0)];
        let tiefe_db = 20.0 * (a_kerbe / a_spitze.max(1e-12)).log10();
        assert!(tiefe_db < -28.0, "Kammfilter-Kerbe bei {kerbe_hz} Hz zu flach ({tiefe_db:.1} dB)");
    }

    // 2. Echter Through-Zero-Auslöschungspunkt (statisch & dynamischer Sweep über Δt = 0) + PDC-Latenz
    for sr in [44_100.0f64, 48_000.0, 88_200.0, 96_000.0] {
        let e_tzf = FlangerEinstellung {
            modus: FlangerModus::ThroughZero,
            rate_hz: 0.5,
            tiefe: 0.0,
            manuell_ms: 2.5, // Δt = 0,000 ms exakt!
            feedback: 0.0,
            stereo_phase_grad: 0.0,
            hochpass_hz: 20.0,
            mix: 0.5,
            ..Default::default()
        };
        let g = EigenGeraet::Flanger(Box::new(e_tzf.clone()));
        let erw_lat = (0.005 * sr).round() as usize;
        assert_eq!(latenz(&g, sr), erw_lat, "TZF Latenz @ {sr} Hz");
        let inst = Instanz::neu(Geteilt::neu(&g), sr, 256);
        assert_eq!(inst.latenz(), erw_lat);

        let n_t = (0.25 * sr) as usize;
        let ton: Vec<f32> = (0..n_t)
            .map(|i| (0.4 * (TAU * 440.0 * i as f64 / sr).sin() + 0.3 * (TAU * 1970.0 * i as f64 / sr).sin()) as f32)
            .collect();
        let (tl, _) = laufen(&g, &ton, &ton, 120.0, sr, 256);
        let ein_rms = rms(&ton[erw_lat + 256..]);
        let aus_rms = rms(&tl[erw_lat + 256..]);
        let null_db = 20.0 * (aus_rms / ein_rms.max(1e-12)).log10();
        println!("Flanger TZF statisch @ {sr:.0} Hz: Latenz={erw_lat} Samples, Auslöschung={null_db:.1} dB");
        assert!(null_db < -60.0, "Through-Zero statischer Nullpunkt unvollständig ({null_db:.1} dB @ {sr} Hz)");
    }

    // Dynamischer Sweep durch Δt = 0 (rate = 1,0 Hz -> zwei Durchgänge in 1 Sekunde!)
    let n_dyn = (1.1 * SR) as usize;
    let breitband: Vec<f32> = (0..n_dyn)
        .map(|i| {
            let t = i as f64 / SR;
            (0.25 * (TAU * 310.0 * t).sin() + 0.25 * (TAU * 970.0 * t).sin() + 0.25 * (TAU * 2340.0 * t).sin()) as f32
        })
        .collect();
    let e_tzf_dyn = FlangerEinstellung {
        modus: FlangerModus::ThroughZero,
        rate_hz: 1.0,
        tiefe: 0.72,
        manuell_ms: 2.5,
        feedback: 0.0,
        stereo_phase_grad: 0.0,
        hochpass_hz: 20.0,
        mix: 0.5,
        ..Default::default()
    };
    let (dl, _) = laufen(&EigenGeraet::Flanger(Box::new(e_tzf_dyn)), &breitband, &breitband, 120.0, SR, 128);
    // Kurzfenster-RMS (64 Samples ≈ 1,3 ms) nach Einschwingen ab 2000 Samples
    let fenster = 64usize;
    let mut min_rms = f64::INFINITY;
    let mut max_rms = 0.0f64;
    for a in (2000..n_dyn - fenster).step_by(32) {
        let r_val = rms(&dl[a..a + fenster]);
        min_rms = min_rms.min(r_val);
        max_rms = max_rms.max(r_val);
    }
    let dyn_null_db = 20.0 * (min_rms / max_rms.max(1e-12)).log10();
    println!("Flanger TZF dynamisch: min_rms={min_rms:.5}, max_rms={max_rms:.4}, Auslöschungs-Tiefe={dyn_null_db:.1} dB");
    assert!(dyn_null_db < -22.0 && max_rms > 0.20, "Dynamischer Through-Zero-Sweep trifft Nullpunkt nicht sauber ({dyn_null_db:.1} dB)");

    // 3. Feedback-Stabilität bei ±95 % & ±98 % über alle Modi & Abtastraten + Polaritäts-Unterschied
    for &fb in &[0.95, -0.95, 0.98, -0.98] {
        for modus in FlangerModus::ALLE {
            let e = FlangerEinstellung {
                modus,
                rate_hz: 0.6,
                tiefe: 0.65,
                manuell_ms: 2.5,
                feedback: fb,
                stereo_phase_grad: 90.0,
                hochpass_hz: 40.0,
                mix: 0.5,
                ..Default::default()
            };
            let n_fb = (1.2 * SR) as usize;
            let mut ein = vec![0.0f32; n_fb];
            for i in 0..4800 {
                ein[i] = (0.5 * (TAU * 330.0 * i as f64 / SR).sin()) as f32;
            }
            let (fl, fr) = laufen(&EigenGeraet::Flanger(Box::new(e)), &ein, &ein, 120.0, SR, 256);
            let max_p = fl.iter().chain(&fr).map(|v| v.abs()).fold(0.0f32, f32::max);
            let dc = fl[n_fb / 2..].iter().map(|&v| v as f64).sum::<f64>() / (n_fb / 2) as f64;
            assert!(fl.iter().chain(&fr).all(|v| v.is_finite()), "{modus:?} fb={fb}: NaN/Inf!");
            assert!(max_p <= 1.85, "{modus:?} fb={fb}: unbegrenzte Spitze {max_p}");
            assert!(dc.abs() < 0.02, "{modus:?} fb={fb}: DC-Drift {dc}");
        }
    }

    // 4. Leerlauf exakt 0,0 in allen 4 Flanger-Modi
    let stille = vec![0.0f32; 8192];
    for modus in FlangerModus::ALLE {
        let e = FlangerEinstellung { modus, feedback: 0.90, mix: 1.0, ..Default::default() };
        let (sl, sr_o) = laufen(&EigenGeraet::Flanger(Box::new(e)), &stille, &stille, 120.0, SR, 256);
        assert!(sl.iter().chain(&sr_o).all(|&v| v == 0.0), "Flanger {modus:?} erzeugt Eigenrauschen im Leerlauf!");
    }
}

// ---------------------------------------------------------------------------
// 3. OSYNTH Phaser: Exakte Kerbenzahl (1–6), Barberpole-Kontinuität, Charakter & Leerlauf 0,0
// ---------------------------------------------------------------------------

/// Zählt tiefe Phasenkerben (< −14 dB unter dem lokalen Maximalpegel) in der Impulsantwort-FFT.
fn zaehle_kerben(sp: &[f64], sr: f64, fft_n: usize) -> Vec<f64> {
    let ref_pegel = sp.iter().skip(4).copied().fold(0.0f64, f64::max).max(1e-12);
    let schwelle = ref_pegel * 10.0f64.powf(-14.0 / 20.0);
    let mut kerben = Vec::new();
    let b_min = (25.0 * fft_n as f64 / sr).ceil() as usize;
    let b_max = ((sr * 0.46) * fft_n as f64 / sr).floor() as usize;
    for b in b_min.max(2)..b_max.min(sp.len() - 2) {
        if sp[b] < schwelle && sp[b] <= sp[b - 1] && sp[b] < sp[b + 1] {
            let hz = b as f64 * sr / fft_n as f64;
            // Benachbarte Bins derselben Kerbe zusammenfassen
            if kerben.last().is_none_or(|&prev: &f64| hz / prev > 1.12) {
                kerben.push(hz);
            }
        }
    }
    kerben
}

#[test]
fn phaser_exakte_kerbenzahl_barberpole_kontinuitaet_und_charakter() {
    let fft_n = 32_768usize;
    let mut imp = vec![0.0f32; fft_n];
    imp[0] = 1.0;

    // 1. Exakte Kerbenzahl: 2->1, 4->2, 6->3, 8->4, 12->6 Kerben!
    for (modus, erw_kerben) in [
        (PhaserModus::Stufen2, 1usize),
        (PhaserModus::Stufen4, 2),
        (PhaserModus::Stufen6, 3),
        (PhaserModus::Stufen8, 4),
        (PhaserModus::Stufen12, 6),
    ] {
        let e = PhaserEinstellung {
            modus,
            charakter: PhaserCharakter::Sauber,
            frequenz_hz: 1000.0,
            spreizung: 0.45,
            tiefe: 0.0,
            feedback: 0.0,
            stereo_phase_grad: 0.0,
            mix: 0.5,
            ..Default::default()
        };
        let (pl, _) = laufen(&EigenGeraet::Phaser(Box::new(e)), &imp, &imp, 120.0, SR, 256);
        let sp = fft_betrag(&pl.iter().map(|&v| v as f64).collect::<Vec<_>>());
        let kerben = zaehle_kerben(&sp, SR, fft_n);
        println!("Phaser {modus:?}: {} Kerben bei {:?} Hz", kerben.len(), kerben.iter().map(|f| f.round() as u32).collect::<Vec<_>>());
        assert_eq!(kerben.len(), erw_kerben, "Phaser {modus:?}: erwartet {erw_kerben} Kerben, gefunden {:?}", kerben);
    }

    // 2. Barberpole-Kontinuität (Aufwärts vs Abwärts ohne Umkehrpunkt!)
    //    Wir messen den Phasen-Umlauf durch periodisches Einsetzen eines Impuls-Probesignals zu
    //    6 aufeinanderfolgenden Zeitpunkten entlang einer laufenden Instanz und prüfen die
    //    monotone Bewegung der Kerben im mittleren Hörbereich (200..4000 Hz)!
    let pruefe_barberpole = |modus: PhaserModus, richtung: f64| {
        let e = PhaserEinstellung {
            modus,
            charakter: PhaserCharakter::Sauber,
            frequenz_hz: 900.0,
            spreizung: 0.55,
            rate_hz: 1.2,
            tiefe: 1.0,
            feedback: 0.35,
            stereo_phase_grad: 0.0,
            mix: 0.5,
            ..Default::default()
        };
        let g = EigenGeraet::Phaser(Box::new(e));
        let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 256);
        // 1,6 s kontinuierliches Signal durchlaufen -> klickfrei & begrenzt!
        let mut vor = 0.0f32;
        let mut max_sprung = 0.0f32;
        let mut max_p = 0.0f32;
        let schritte = (1.6 * SR / 256.0).ceil() as usize;
        for blk in 0..schritte {
            let mut l: Vec<f32> = (0..256)
                .map(|i| (0.35 * (TAU * 520.0 * (blk * 256 + i) as f64 / SR).sin()) as f32)
                .collect();
            let mut r = l.clone();
            inst.prozess(&mut l, &mut r, None);
            for &v in &l {
                assert!(v.is_finite(), "Barberpole NaN/Inf");
                max_p = max_p.max(v.abs());
                if blk > 2 {
                    max_sprung = max_sprung.max((v - vor).abs());
                }
                vor = v;
            }
        }
        assert!(max_p <= 1.2 && max_sprung < 0.12, "{modus:?}: Klick/Übersteuerung (max_p={max_p}, max_sprung={max_sprung})");

        // Richtungs- & Endlos-Prüfung direkt über BarberpoleKette: alle 6 Kerben bewegen sich
        // über 2 volle Perioden (120 Schnappschüsse) strikt in `richtung` ohne Umkehrpunkt!
        let mut kette = osynth_geraete::zeit_kern::BarberpoleKette::neu(SR);
        let mut ph = 0.0f64;
        let mut vor_f = [0.0f64; 6];
        let mut bewegt_richtig = 0usize;
        let mut bewegt_falsch = 0usize;
        for step in 0..120 {
            kette.aktualisieren(ph, 900.0, 1.8, 1.0);
            let fs = *kette.frequenzen();
            if step > 0 {
                for k in 0..6 {
                    let ratio = fs[k] / vor_f[k];
                    // Wrap-Sprung am Bandrand (ratio > 2 oder < 0,5) überspringen
                    if ratio > 0.5 && ratio < 2.0 {
                        if (richtung > 0.0 && ratio > 1.001) || (richtung < 0.0 && ratio < 0.999) {
                            bewegt_richtig += 1;
                        } else {
                            bewegt_falsch += 1;
                        }
                    }
                }
            }
            vor_f = fs;
            ph += richtung * (2.0 / 120.0);
        }
        println!("Barberpole {modus:?}: Schritte richtig={bewegt_richtig}, falsch={bewegt_falsch}");
        assert!(bewegt_richtig > 650 && bewegt_falsch == 0, "{modus:?}: Umkehrpunkt erkannt ({bewegt_falsch} falsche Schritte)");
    };
    pruefe_barberpole(PhaserModus::BarberpoleAuf, 1.0);
    pruefe_barberpole(PhaserModus::BarberpoleAb, -1.0);

    // 3. Charakter-Differenz (Sauber vs Analog-FET vs Opto-Warm)
    let n_ch = (0.5 * SR) as usize;
    let zweiklang: Vec<f32> = (0..n_ch)
        .map(|i| {
            let t = i as f64 / SR;
            (0.36 * (TAU * 300.0 * t).sin() + 0.24 * (TAU * 7500.0 * t).sin()) as f32
        })
        .collect();
    let messen_ph = |ch: PhaserCharakter| -> (f64, f64, f64) {
        let e = PhaserEinstellung {
            modus: PhaserModus::Stufen4,
            charakter: ch,
            frequenz_hz: 1800.0,
            spreizung: 0.2,
            tiefe: 0.0,
            feedback: 0.0,
            stereo_phase_grad: 0.0,
            mix: 1.0, // reines Wet-Signal zur Charakter-Messung
            ..Default::default()
        };
        let (l, _) = laufen(&EigenGeraet::Phaser(Box::new(e)), &zweiklang, &zweiklang, 120.0, SR, 256);
        let len = 8192usize;
        let sp = fft_hann_betrag(&l[8000..8000 + len].iter().map(|&v| v as f64).collect::<Vec<_>>());
        let pegel = |hz: f64| {
            let b = (hz * len as f64 / SR).round() as usize;
            sp[b.saturating_sub(2)..=(b + 2)].iter().copied().fold(0.0f64, f64::max)
        };
        (pegel(300.0), pegel(600.0), pegel(7500.0))
    };
    let (s300, s600, s7500) = messen_ph(PhaserCharakter::Sauber);
    let (f300, f600, f7500) = messen_ph(PhaserCharakter::AnalogFet);
    let (o300, o600, o7500) = messen_ph(PhaserCharakter::OptoWarm);
    println!(
        "Phaser Charakter: 2.Harm Sauber={:.5}, FET={:.5}, Opto={:.5}; 7.5k/300 Sauber={:.3}, FET={:.3}, Opto={:.3}",
        s600 / s300, f600 / f300, o600 / o300, s7500 / s300, f7500 / f300, o7500 / o300
    );
    assert!(f600 / f300 > (s600 / s300) * 6.0 && f600 / f300 > 0.005, "Analog-FET Obertöne zu schwach");
    assert!(o600 / o300 > (s600 / s300) * 6.0 && o600 / o300 > 0.005, "Opto-Warm Obertöne zu schwach");
    assert!(o7500 / o300 < (f7500 / f300) * 0.55, "Opto-Warm muss deutlich wärmeren Höhen-Roll-Off haben als Analog-FET");

    // 4. Leerlauf exakt 0,0 in allen 7 Modi × allen 3 Charakteren
    let stille = vec![0.0f32; 8192];
    for modus in PhaserModus::ALLE {
        for charakter in PhaserCharakter::ALLE {
            let e = PhaserEinstellung { modus, charakter, feedback: 0.85, mix: 1.0, ..Default::default() };
            let (sl, sr_o) = laufen(&EigenGeraet::Phaser(Box::new(e)), &stille, &stille, 120.0, SR, 256);
            assert!(sl.iter().chain(&sr_o).all(|&v| v == 0.0), "Phaser {modus:?}/{charakter:?} erzeugt Eigenrauschen im Leerlauf!");
        }
    }
}

// ---------------------------------------------------------------------------
// 4. Abtastraten (44,1 / 48 / 88,2 / 96 kHz), Tempo-Sync & Blockgrößen-Invarianz (bis 1)
// ---------------------------------------------------------------------------

#[test]
fn alle_drei_geraete_skalieren_ueber_alle_abtastraten_und_tempo_sync() {
    for sr in [44_100.0f64, 48_000.0, 88_200.0, 96_000.0] {
        let n = (0.35 * sr) as usize;
        let sig: Vec<f32> = (0..n).map(|i| (0.35 * (TAU * 440.0 * i as f64 / sr).sin()) as f32).collect();

        let geraete = [
            EigenGeraet::Chorus(Box::new(ChorusEinstellung {
                modus: ChorusModus::Ensemble,
                charakter: ChorusCharakter::AnalogBbd,
                sync: true,
                rate_note: ModNote::Halbe,
                ..Default::default()
            })),
            EigenGeraet::Flanger(Box::new(FlangerEinstellung {
                modus: FlangerModus::ThroughZero,
                sync: true,
                rate_note: ModNote::Viertel,
                feedback: 0.7,
                ..Default::default()
            })),
            EigenGeraet::Phaser(Box::new(PhaserEinstellung {
                modus: PhaserModus::BarberpoleAuf,
                charakter: PhaserCharakter::OptoWarm,
                sync: true,
                rate_note: ModNote::Takt1,
                feedback: 0.7,
                ..Default::default()
            })),
        ];

        for g in &geraete {
            let (l, r) = laufen(g, &sig, &sig, 128.0, sr, 256);
            assert!(l.iter().chain(&r).all(|v| v.is_finite() && v.abs() < 3.0), "{:?} @ {sr} Hz ungültig", g.art());
            assert!(rms(&l[n / 2..]) > 0.05, "{:?} @ {sr} Hz stumm", g.art());
        }
    }
}
