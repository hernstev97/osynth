//! Reproduzierbarer Schwerlast- und Schlechtfall-DSP-Benchmark (Release-Profil, offline, stumm).
//!
//! Aufruf:
//! `cargo run --release -p osynth-geraete --example dsp_heavy_bench`
//!
//! Misst ns/Sample, p99/Max-Blockzeit und Anteil eines Echtzeit-Kerns inkl. `assert_no_alloc`:
//! * Multiband 6B Dyn 4x @ 48 kHz (Block 256) & 96 kHz (20 ms Lookahead, 48 dB/Okt, Block 64)
//! * Limiter 8x OS & 32x OS + TruePeak (aktiv −6 dB Limiting, aktiv unter Deckel, Stille; Block 64 & 256)
//! * Clipper 8x OS & 32x OS (aktiv & Stille)
//! * Realistischer 40-Spuren-DAW-Mix (10 aktive + 30 stille Spuren mit EQ + Multiband + FX + Limiter)
use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use osynth_geraete::bausteine::denormal::Schutz;
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::{
    AufAbEinstellung, ChorusEinstellung, ChorusModus, ClipEinstellung, ClipUeberabtastung,
    DelayCharakter, DelayEinstellung, EigenGeraet, EqBand, EqEinstellung, EqPhasenmodus, EqTyp,
    FlangerEinstellung, FlangerModus, LimiterEinstellung, LimiterUeberabtastung, MbBand,
    MbEinstellung, MbModus, MbUeberabtastung, PhaserEinstellung, PhaserModus,
};
use std::hint::black_box;
use std::time::Instant;

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

fn test_signal(sr: f64, n: usize, skala: f64) -> (Vec<f32>, Vec<f32>) {
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f64 / sr;
        let a = ((2.0 * std::f64::consts::PI * 110.0 * t).sin() * 0.35
            + (2.0 * std::f64::consts::PI * 443.0 * t).sin() * 0.25
            + (2.0 * std::f64::consts::PI * 2317.0 * t).sin() * 0.15
            + (2.0 * std::f64::consts::PI * 7821.0 * t).sin() * 0.08)
            * skala;
        let b = ((2.0 * std::f64::consts::PI * 110.5 * t).sin() * 0.35
            + (2.0 * std::f64::consts::PI * 511.0 * t).sin() * 0.25
            + (2.0 * std::f64::consts::PI * 2689.0 * t).sin() * 0.15
            + (2.0 * std::f64::consts::PI * 8431.0 * t).sin() * 0.08)
            * skala;
        l[i] = a as f32;
        r[i] = b as f32;
    }
    (l, r)
}

fn mb_6band(os: MbUeberabtastung, flanke: f64, lookahead_ms: f64) -> EigenGeraet {
    let grenzen = [
        (20.0, 90.0),
        (90.0, 260.0),
        (260.0, 850.0),
        (850.0, 2600.0),
        (2600.0, 7500.0),
        (7500.0, 20_000.0),
    ];
    let baender = grenzen
        .iter()
        .enumerate()
        .map(|(i, &(a, b))| {
            let mut band = MbBand::neu(i as u8, a, b);
            band.schwelle_db = -24.0;
            band.ratio = 3.0;
            band.flanke_unten = flanke;
            band.flanke_oben = flanke;
            band.lookahead_ms = lookahead_ms;
            band
        })
        .collect();
    EigenGeraet::Multiband(MbEinstellung {
        baender,
        modus: MbModus::Dynamisch,
        ueberabtastung: os,
        lookahead_an: true,
        ..Default::default()
    })
}

fn eq_8band_dyn() -> EigenGeraet {
    let freqs = [60.0, 140.0, 320.0, 750.0, 1600.0, 3400.0, 7200.0, 13000.0];
    let baender = freqs
        .iter()
        .enumerate()
        .map(|(i, &f)| {
            let mut b = EqBand::neu(i as u8, f);
            b.typ = match i {
                0 => EqTyp::Hochpass,
                7 => EqTyp::HoehenRegal,
                _ => EqTyp::Glocke,
            };
            b.gain_db = if i % 2 == 0 { 2.5 } else { -2.0 };
            b.dynamik_db = if (1..=4).contains(&i) { -4.0 } else { 0.0 };
            b
        })
        .collect();
    EigenGeraet::KanalEq(EqEinstellung {
        baender,
        phasenmodus: EqPhasenmodus::OhneLatenz,
        ..Default::default()
    })
}

fn messen_fall(
    name: &str,
    g: &EigenGeraet,
    sr: f64,
    block: usize,
    skala: f64,
    stille: bool,
    bloecke: usize,
) {
    let _schutz = Schutz::an();
    let (sig_l, sig_r) = test_signal(sr, (sr as usize).max(block * 4), skala);
    let mut inst = Instanz::neu(Geteilt::neu(g), sr, block);
    let mut l = vec![0.0f32; block];
    let mut r = vec![0.0f32; block];

    // Einschwingen
    let warm = if stille { 64 } else { 48 };
    for b in 0..warm {
        if stille {
            l.fill(0.0);
            r.fill(0.0);
        } else {
            let off = (b * block) % (sig_l.len() - block);
            l.copy_from_slice(&sig_l[off..off + block]);
            r.copy_from_slice(&sig_r[off..off + block]);
        }
        inst.prozess(&mut l, &mut r, None);
    }

    let mut best_ns = f64::INFINITY;
    let mut best_p99_us = f64::INFINITY;
    let mut best_max_us = f64::INFINITY;
    let mut acc = 0.0f64;
    let mut zeiten_us = Vec::with_capacity(bloecke);

    for _ in 0..3 {
        zeiten_us.clear();
        let t_ges = Instant::now();
        for b in 0..bloecke {
            if stille {
                l.fill(0.0);
                r.fill(0.0);
            } else {
                let off = (b * block) % (sig_l.len() - block);
                l.copy_from_slice(&sig_l[off..off + block]);
                r.copy_from_slice(&sig_r[off..off + block]);
            }
            let tb = Instant::now();
            assert_no_alloc(|| {
                inst.prozess(&mut l, &mut r, None);
            });
            zeiten_us.push(tb.elapsed().as_secs_f64() * 1e6);
            acc += l[0] as f64 + r[block - 1] as f64;
        }
        let ns_smp = t_ges.elapsed().as_nanos() as f64 / (bloecke * block) as f64;
        zeiten_us.sort_by(|a, b| a.total_cmp(b));
        let p99 = zeiten_us[(zeiten_us.len() * 99) / 100];
        let mx = *zeiten_us.last().unwrap();
        if ns_smp < best_ns {
            best_ns = ns_smp;
            best_p99_us = p99;
            best_max_us = mx;
        }
    }
    black_box(acc);
    let rt_pct = best_ns / (1e9 / sr) * 100.0;
    println!(
        "{:<46} {:7.1} ns/smp ({:5.2} % RT) | p99 {:6.1} µs | max {:6.1} µs",
        name, best_ns, rt_pct, best_p99_us, best_max_us
    );
}

struct SpurKette {
    aktiv: bool,
    geraete: Vec<Instanz>,
}

fn messen_daw_40_spuren() {
    let _schutz = Schutz::an();
    const SR: f64 = 48_000.0;
    const BLOCK: usize = 256;
    const BLOECKE: usize = 200;

    let (sig_l, sig_r) = test_signal(SR, SR as usize, 0.8);
    let eq_cfg = eq_8band_dyn();
    let mb_cfg = mb_6band(MbUeberabtastung::X4, 24.0, 10.0);
    let lim_cfg = EigenGeraet::Limiter(LimiterEinstellung {
        verstaerkung_db: 6.0,
        ueberabtastung: LimiterUeberabtastung::X8,
        true_peak: true,
        ..Default::default()
    });
    let clip_cfg = EigenGeraet::Clipper(ClipEinstellung {
        eingang_db: 4.0,
        ueberabtastung: ClipUeberabtastung::X8,
        ..Default::default()
    });
    let delay_cfg = EigenGeraet::Delay(Box::new(DelayEinstellung {
        charakter: DelayCharakter::Tape,
        ducking: 0.3,
        ..Default::default()
    }));
    let chorus_cfg = EigenGeraet::Chorus(Box::new(ChorusEinstellung {
        modus: ChorusModus::Ensemble,
        ..Default::default()
    }));
    let flanger_cfg = EigenGeraet::Flanger(Box::new(FlangerEinstellung {
        modus: FlangerModus::Tape,
        ..Default::default()
    }));
    let phaser_cfg = EigenGeraet::Phaser(Box::new(PhaserEinstellung {
        modus: PhaserModus::Stufen12,
        ..Default::default()
    }));
    let aufab_cfg = EigenGeraet::AufAb(AufAbEinstellung {
        tiefe: 0.6,
        ..Default::default()
    });

    // 40 Spuren: 10 aktive + 30 stille Spuren (EQ + Multiband/FX + Limiter/Clipper)
    let mut spuren = Vec::with_capacity(40);
    for i in 0..40usize {
        let aktiv = i < 10;
        let mut geraete = Vec::new();
        geraete.push(Instanz::neu(Geteilt::neu(&eq_cfg), SR, BLOCK));
        if i % 4 == 0 {
            geraete.push(Instanz::neu(Geteilt::neu(&mb_cfg), SR, BLOCK));
        }
        match i % 5 {
            0 => geraete.push(Instanz::neu(Geteilt::neu(&delay_cfg), SR, BLOCK)),
            1 => geraete.push(Instanz::neu(Geteilt::neu(&chorus_cfg), SR, BLOCK)),
            2 => geraete.push(Instanz::neu(Geteilt::neu(&flanger_cfg), SR, BLOCK)),
            3 => geraete.push(Instanz::neu(Geteilt::neu(&phaser_cfg), SR, BLOCK)),
            _ => geraete.push(Instanz::neu(Geteilt::neu(&aufab_cfg), SR, BLOCK)),
        }
        if i % 2 == 0 {
            geraete.push(Instanz::neu(Geteilt::neu(&lim_cfg), SR, BLOCK));
        } else {
            geraete.push(Instanz::neu(Geteilt::neu(&clip_cfg), SR, BLOCK));
        }
        spuren.push(SpurKette { aktiv, geraete });
    }

    let mut l = vec![0.0f32; BLOCK];
    let mut r = vec![0.0f32; BLOCK];
    let mut bus_l = vec![0.0f32; BLOCK];
    let mut bus_r = vec![0.0f32; BLOCK];

    // Warmup
    for b in 0..48 {
        let off = (b * BLOCK) % (sig_l.len() - BLOCK);
        for s in spuren.iter_mut() {
            if s.aktiv {
                l.copy_from_slice(&sig_l[off..off + BLOCK]);
                r.copy_from_slice(&sig_r[off..off + BLOCK]);
            } else {
                l.fill(0.0);
                r.fill(0.0);
            }
            for g in s.geraete.iter_mut() {
                g.prozess(&mut l, &mut r, None);
            }
        }
    }

    let mut zeiten_us = Vec::with_capacity(BLOECKE);
    let mut acc = 0.0f64;
    let t_ges = Instant::now();
    for b in 0..BLOECKE {
        let off = (b * BLOCK) % (sig_l.len() - BLOCK);
        bus_l.fill(0.0);
        bus_r.fill(0.0);
        let tb = Instant::now();
        assert_no_alloc(|| {
            for s in spuren.iter_mut() {
                if s.aktiv {
                    l.copy_from_slice(&sig_l[off..off + BLOCK]);
                    r.copy_from_slice(&sig_r[off..off + BLOCK]);
                } else {
                    l.fill(0.0);
                    r.fill(0.0);
                }
                for g in s.geraete.iter_mut() {
                    g.prozess(&mut l, &mut r, None);
                }
                for j in 0..BLOCK {
                    bus_l[j] += l[j];
                    bus_r[j] += r[j];
                }
            }
        });
        zeiten_us.push(tb.elapsed().as_secs_f64() * 1e6);
        acc += bus_l[0] as f64 + bus_r[BLOCK - 1] as f64;
    }
    let ges_us = t_ges.elapsed().as_secs_f64() * 1e6 / BLOECKE as f64;
    black_box(acc);
    zeiten_us.sort_by(|a, b| a.total_cmp(b));
    let budget_us = BLOCK as f64 / SR * 1e6;
    let p50 = zeiten_us[zeiten_us.len() / 2];
    let p99 = zeiten_us[(zeiten_us.len() * 99) / 100];
    let mx = *zeiten_us.last().unwrap();
    println!(
        "{:<46} Mittel {:7.1} µs ({:5.1} % Budget) | p50 {:7.1} µs | p99 {:7.1} µs | max {:7.1} µs",
        "40-Track Mix (10 aktiv + 30 still, Block 256)",
        ges_us,
        ges_us / budget_us * 100.0,
        p50,
        p99,
        mx
    );
}

fn main() {
    println!("=== OSYNTH DSP-Schwerlast- & Schlechtfall-Benchmark (Release, assert_no_alloc) ===");

    // 1. Multiband 6B Dyn 4x @ 48 kHz & 96 kHz (20 ms Lookahead, 48 dB/Okt, Block 64)
    let mb_48 = mb_6band(MbUeberabtastung::X4, 24.0, 20.0);
    messen_fall("MB 6B Dyn 4x @48k B256 (aktiv)", &mb_48, 48_000.0, 256, 1.0, false, 160);
    messen_fall("MB 6B Dyn 4x @48k B256 (stille)", &mb_48, 48_000.0, 256, 0.0, true, 160);

    let mb_96 = mb_6band(MbUeberabtastung::X4, 48.0, 20.0);
    messen_fall("MB 6B Dyn 4x @96k 48dB 20ms B64 (aktiv)", &mb_96, 96_000.0, 64, 1.0, false, 400);
    messen_fall("MB 6B Dyn 4x @96k 48dB 20ms B64 (stille)", &mb_96, 96_000.0, 64, 0.0, true, 400);

    // 2. Limiter 8x & 32x OS + TruePeak (aktiv -6 dB Limiting, unter Deckel, Stille; Block 64 & 256)
    for (label_os, os) in [("8x", LimiterUeberabtastung::X8), ("32x", LimiterUeberabtastung::X32)] {
        let lim_aktiv = EigenGeraet::Limiter(LimiterEinstellung {
            verstaerkung_db: 6.0,
            deckel_db: -0.5,
            ueberabtastung: os,
            true_peak: true,
            ..Default::default()
        });
        let lim_leise = EigenGeraet::Limiter(LimiterEinstellung {
            verstaerkung_db: 0.0,
            deckel_db: -0.5,
            ueberabtastung: os,
            true_peak: true,
            ..Default::default()
        });
        let bl256 = if os == LimiterUeberabtastung::X32 { 100 } else { 160 };
        let bl64 = bl256 * 2;
        messen_fall(&format!("Limiter {label_os} TP B256 (aktiv -6dB)"), &lim_aktiv, 48_000.0, 256, 1.0, false, bl256);
        messen_fall(&format!("Limiter {label_os} TP B64  (aktiv -6dB)"), &lim_aktiv, 48_000.0, 64, 1.0, false, bl64);
        messen_fall(&format!("Limiter {label_os} TP B256 (unter Deckel)"), &lim_leise, 48_000.0, 256, 0.2, false, bl256);
        messen_fall(&format!("Limiter {label_os} TP B256 (stille)"), &lim_aktiv, 48_000.0, 256, 0.0, true, bl256);
    }

    // 3. Clipper 8x & 32x OS (aktiv & Stille)
    for (label_os, os) in [("8x", ClipUeberabtastung::X8), ("32x", ClipUeberabtastung::X32)] {
        let clip = EigenGeraet::Clipper(ClipEinstellung {
            eingang_db: 4.0,
            ueberabtastung: os,
            ..Default::default()
        });
        let bl = if os == ClipUeberabtastung::X32 { 120 } else { 200 };
        messen_fall(&format!("Clipper {label_os} B256 (aktiv)"), &clip, 48_000.0, 256, 1.0, false, bl);
        messen_fall(&format!("Clipper {label_os} B256 (stille)"), &clip, 48_000.0, 256, 0.0, true, bl);
    }

    // 4. 40-Spuren-DAW-Mix
    println!("--------------------------------------------------------------------------------");
    messen_daw_40_spuren();
}
