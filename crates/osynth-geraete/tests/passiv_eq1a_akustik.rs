//! Objektive Akustik-Verifikation für OSYNTH Passiv-EQ 1A (`OSY-232`).
//!
//! Prüft verbindlich:
//! 1. **Gekoppelter Passiv-Trick bei 60 Hz (`Boost 6 + Atten 5`):** messbarer Sub-Bass-Boost
//!    `< 70 Hz` **und** gleichzeitiger Tiefmitten-Dip `≥ 1,5 dB` im Bereich `120–280 Hz`!
//! 2. **Kein Nyquist-Cramping bei `16 kHz @ 44,1 kHz` und `48 kHz`:** voller Vicanek-Glocken-Peak
//!    bei 16 kHz ohne Zusammenbruch Richtung Nyquist.
//! 3. **`Bandwidth` (`Sharp ↔ Broad`) & `High Atten` (`5 / 10 / 20 kHz`)** messbar.
//! 4. **`EQ Ein = false`** schaltet nur das passive Filter-Netzwerk ab — Röhre & Übertrager
//!    bleiben aktiv (Flat-Wärme + H2/H3 messbar).
//! 5. **Röhren- & Übertrager-Färbung (`Aus / Warm / Heiß`):** `Aus` klirrfrei `< −135 dBc`,
//!    `Warm` & `Heiß` messbare H2+H3 + Bass-Fluss (`100 Hz ≥ 1 kHz + 3 dB`), Aliasing `< −85 dBc`.
//! 6. **M/S-Trennung (`Stereo / Mitte / Seite`)**, Stille exakt `0.0`, Latenz `0`, alle 24 Presets.
use osynth_geraete::bausteine::denormal::Schutz;
use osynth_geraete::messung::spektrum;
use osynth_geraete::passiv_eq1a::frequenzgang_db;
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::passiv_eq1a::{
    PASSIV_EQ1A_WERKS_PRESETS, PassivAttenFreq, PassivEq1aEinstellung, PassivHighFreq,
    PassivKanalModus, PassivLowFreq, PassivRoehreModus, passiv_eq1a_werks_preset,
};
use osynth_modell::EigenGeraet;
use std::f64::consts::TAU;

const BLOCK: usize = 256;

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-15).log10()
}

fn rechnen_stereo_sr(e: &PassivEq1aEinstellung, sr: f64, l: &mut [f32], r: &mut [f32]) {
    let _d = Schutz::an();
    let g = EigenGeraet::PassivEq1a(Box::new(e.clone()));
    let geteilt = Geteilt::neu(&g);
    let mut inst = Instanz::neu(geteilt, sr, BLOCK);
    assert_eq!(inst.latenz(), 0);
    let n = l.len().min(r.len());
    let mut i = 0;
    while i < n {
        let m = (i + BLOCK).min(n);
        inst.prozess(&mut l[i..m], &mut r[i..m], None);
        i = m;
    }
}

/// Misst den tatsächlichen Amplitudengang durch Impulsantwort + FFT (linearer Bereich, Röhre Aus).
fn impuls_db(e: &PassivEq1aEinstellung, sr: f64, hz: f64) -> f64 {
    const N: usize = 32_768;
    let mut l = vec![0.0f32; N];
    let mut r = vec![0.0f32; N];
    l[0] = 1.0;
    r[0] = 1.0;
    rechnen_stereo_sr(e, sr, &mut l, &mut r);
    // Exakte DFT an der Frequenz `hz`
    let w = TAU * hz / sr;
    let mut re = 0.0;
    let mut im = 0.0;
    for (k, &v) in l.iter().enumerate() {
        let ph = w * k as f64;
        re += v as f64 * ph.cos();
        im -= v as f64 * ph.sin();
    }
    db(re.hypot(im))
}

#[test]
fn gekoppelter_passiv_trick_bei_60hz_erzeugt_sub_boost_und_tiefmitten_dip() {
    let sr = 48_000.0;
    let e = PassivEq1aEinstellung {
        low_freq: PassivLowFreq::Hz60,
        low_boost: 6.0,
        low_atten: 5.0,
        roehre: PassivRoehreModus::Aus,
        ..Default::default()
    };

    let g30 = impuls_db(&e, sr, 30.0);
    let g50 = impuls_db(&e, sr, 50.0);
    let g60 = impuls_db(&e, sr, 60.0);
    let mut dip_min = 0.0f64;
    let mut dip_hz = 120.0;
    for f in (120..=280).step_by(10) {
        let g = impuls_db(&e, sr, f as f64);
        if g < dip_min {
            dip_min = g;
            dip_hz = f as f64;
        }
    }
    let g2k = impuls_db(&e, sr, 2_000.0);
    let analytisch_200 = frequenzgang_db(&e, 200.0, sr);
    let gemessen_200 = impuls_db(&e, sr, 200.0);

    eprintln!(
        "Passiv-EQ 1A Trick (60Hz Boost 6 + Atten 5): 30Hz={g30:+.2}dB, 50Hz={g50:+.2}dB, 60Hz={g60:+.2}dB | Dip={dip_min:+.2}dB @ {dip_hz:.0}Hz | 2kHz={g2k:+.2}dB"
    );

    assert!(g30 > 2.0 && g50 > 1.0, "Messbarer Sub-Boost < 70 Hz erwartet: 30Hz={g30:+.2}, 50Hz={g50:+.2}");
    assert!(dip_min <= -1.5, "Tiefmitten-Dip >= 1,5 dB in 120–280 Hz erwartet, gemessen: {dip_min:+.2} dB @ {dip_hz:.0} Hz");
    assert!(g2k.abs() < 0.25, "Mitten bei 2 kHz sollen neutral bleiben: {g2k:+.2} dB");
    assert!((analytisch_200 - gemessen_200).abs() < 0.05, "Analytische Kurve weicht von Impuls ab");

    // Flach (0 / 0, Röhre Aus) ist exakt 0,000 dB
    let flach = PassivEq1aEinstellung { roehre: PassivRoehreModus::Aus, ..Default::default() };
    for f in [30.0, 200.0, 1_000.0, 10_000.0, 18_000.0] {
        let g = impuls_db(&flach, sr, f);
        assert!(g.abs() < 0.001, "Flach bei {f} Hz nicht neutral: {g} dB");
    }

    // Reiner Boost 10 und reiner Atten 10 erreichen volle Hardware-Reichweite
    let boost_voll = PassivEq1aEinstellung { low_freq: PassivLowFreq::Hz60, low_boost: 10.0, roehre: PassivRoehreModus::Aus, ..Default::default() };
    let atten_voll = PassivEq1aEinstellung { low_freq: PassivLowFreq::Hz60, low_atten: 10.0, roehre: PassivRoehreModus::Aus, ..Default::default() };
    assert!(impuls_db(&boost_voll, sr, 25.0) > 12.0, "Low Boost 10 zu schwach");
    assert!(impuls_db(&atten_voll, sr, 25.0) < -15.0, "Low Atten 10 zu schwach");
}

#[test]
fn kein_nyquist_cramping_bei_16khz_fuer_44100_und_48000_hz() {
    for sr in [44_100.0, 48_000.0] {
        let e_scharf = PassivEq1aEinstellung {
            high_freq: PassivHighFreq::Khz16,
            high_boost: 7.0,
            bandwidth: 0.0,
            roehre: PassivRoehreModus::Aus,
            ..Default::default()
        };
        let e_breit = PassivEq1aEinstellung { bandwidth: 1.0, ..e_scharf.clone() };

        // Analytischer Zielwert der analogen Induktor-Glocke bei genau f = f_h (16 kHz):
        // H(j*1) = (k_den + g_peak) / k_den
        let hb = (7.0f64 / 10.0).powf(1.20);
        let ziel_scharf = db((0.45 + hb * 3.15) / 0.45);
        let ziel_breit = db((2.00 + hb * 4.70) / 2.00);

        let g16_scharf = impuls_db(&e_scharf, sr, 16_000.0);
        let g16_breit = impuls_db(&e_breit, sr, 16_000.0);
        let g8_scharf = impuls_db(&e_scharf, sr, 8_000.0);
        let g8_breit = impuls_db(&e_breit, sr, 8_000.0);
        let g19_scharf = impuls_db(&e_scharf, sr, 19_000.0);

        eprintln!(
            "Passiv-EQ 1A @ {sr:.0}Hz (16kHz Boost 7): Scharf 16k={g16_scharf:+.2}dB (Ziel {ziel_scharf:+.2}), 19k={g19_scharf:+.2}, 8k={g8_scharf:+.2} | Breit 16k={g16_breit:+.2}dB (Ziel {ziel_breit:+.2}), 8k={g8_breit:+.2}"
        );

        assert!((g16_scharf - ziel_scharf).abs() < 0.5, "{sr}Hz: Cramping bei 16kHz Scharf: {g16_scharf:.2} vs {ziel_scharf:.2}");
        assert!((g16_breit - ziel_breit).abs() < 0.5, "{sr}Hz: Cramping bei 16kHz Breit: {g16_breit:.2} vs {ziel_breit:.2}");
        // Bei 19 kHz darf die Kurve nicht wie bei bilinearer Transformation gegen 0 dB kollabieren!
        assert!(g19_scharf > g16_scharf * 0.55, "{sr}Hz: Flanke oberhalb 16kHz bricht Richtung Nyquist weg: 19k={g19_scharf:.2}");
        // Scharf hat höheren Peak bei 16 kHz, Breit greift bei 8 kHz breiter aus
        assert!(g16_scharf > g16_breit + 3.0, "Scharf muss höheren Spitzen-Gain haben als Breit");
        assert!(g8_breit > g8_scharf + 0.8, "Breit muss bei 8 kHz breiter anheben als Scharf");
    }

    // High Atten: 5 / 10 / 20 kHz messbar gestaffelt
    let sr = 48_000.0;
    let g_5k = impuls_db(&PassivEq1aEinstellung { atten_freq: PassivAttenFreq::Khz5, high_atten: 6.0, roehre: PassivRoehreModus::Aus, ..Default::default() }, sr, 10_000.0);
    let g_10k = impuls_db(&PassivEq1aEinstellung { atten_freq: PassivAttenFreq::Khz10, high_atten: 6.0, roehre: PassivRoehreModus::Aus, ..Default::default() }, sr, 10_000.0);
    let g_20k = impuls_db(&PassivEq1aEinstellung { atten_freq: PassivAttenFreq::Khz20, high_atten: 6.0, roehre: PassivRoehreModus::Aus, ..Default::default() }, sr, 10_000.0);
    eprintln!("High Atten 6 @ 10kHz: 5k={g_5k:+.2}dB, 10k={g_10k:+.2}dB, 20k={g_20k:+.2}dB");
    assert!(g_5k < g_10k - 1.5 && g_10k < g_20k - 1.0 && g_20k < -0.8);
}

#[test]
fn roehre_h2_h3_bassfluss_und_eq_bypass_haelt_roehre_aktiv() {
    const SR: f64 = 48_000.0;
    const N: usize = 65_536;
    const EIN: usize = 24_000;

    let messen = |e: &PassivEq1aEinstellung, f_ziel: f64| -> (f64, f64, f64, f64) {
        let bin = (f_ziel * N as f64 / SR).round() as usize;
        let f = bin as f64 * SR / N as f64;
        let amp = 0.25; // -12 dBFS
        let mut l: Vec<f32> = (0..EIN + N).map(|i| (amp * (TAU * f * i as f64 / SR).sin()) as f32).collect();
        let mut r = l.clone();
        rechnen_stereo_sr(e, SR, &mut l, &mut r);
        let mag = spektrum(&l[EIN..EIN + N]);
        let fund = mag[bin].max(1e-15);
        let h = |k: usize| -> f64 {
            let kb = k * bin;
            if kb < mag.len() { db(mag[kb] / fund) } else { -200.0 }
        };
        let mut h_p = 0.0f64;
        for k in 2..=9 {
            let kb = k * bin;
            if kb < mag.len() {
                h_p += mag[kb] * mag[kb];
            }
        }
        let mut fremd_p = 0.0f64;
        for (b, &m) in mag.iter().enumerate() {
            if b <= 8 {
                continue;
            }
            let nah_harm = (1..=9).any(|k| b.abs_diff(k * bin) <= 8);
            if !nah_harm {
                fremd_p += m * m;
            }
        }
        (10.0 * (h_p / (fund * fund)).max(1e-30).log10(), h(2), h(3), 10.0 * (fremd_p / (fund * fund)).max(1e-30).log10())
    };

    let e_aus = PassivEq1aEinstellung { roehre: PassivRoehreModus::Aus, ..Default::default() };
    let e_warm = PassivEq1aEinstellung { roehre: PassivRoehreModus::Warm, ..Default::default() };
    let e_heiss = PassivEq1aEinstellung { roehre: PassivRoehreModus::Heiss, ..Default::default() };
    let e_bypass_warm = PassivEq1aEinstellung {
        low_boost: 8.0,
        high_boost: 8.0,
        eq_ein: false,
        roehre: PassivRoehreModus::Warm,
        ..Default::default()
    };

    let (thd_aus, _, _, _) = messen(&e_aus, 1_000.0);
    let (thd_w_1k, h2_w, h3_w, fremd_w) = messen(&e_warm, 1_000.0);
    let (thd_w_100, _, _, _) = messen(&e_warm, 100.0);
    let (thd_h_1k, h2_h, h3_h, fremd_h) = messen(&e_heiss, 1_000.0);
    let (_, _, _, fremd_7k) = messen(&e_heiss, 7_000.0);
    let (thd_byp, h2_byp, h3_byp, _) = messen(&e_bypass_warm, 1_000.0);

    eprintln!(
        "Passiv-EQ Röhre: Aus={thd_aus:.1} | Warm 1k={thd_w_1k:.1} (H2={h2_w:.1}, H3={h3_w:.1}, fremd={fremd_w:.1}) 100Hz={thd_w_100:.1} | Heiß 1k={thd_h_1k:.1} (H2={h2_h:.1}, H3={h3_h:.1}, 7k fremd={fremd_7k:.1}) | EQ-Aus+Warm={thd_byp:.1}"
    );

    assert!(thd_aus < -135.0, "Röhre Aus muss klirrfrei sein: {thd_aus:.1} dBc");
    assert!(h2_w > -48.0 && h3_w > -56.0 && h2_w > h3_w + 4.0, "Warm braucht messbare H2/H3-Röhrenwärme");
    assert!(thd_h_1k > thd_w_1k + 6.0, "Heiß muss deutlich kräftiger sättigen als Warm");
    assert!(thd_w_100 > thd_w_1k + 3.0, "Übertrager-Bass-Fluss bei 100 Hz erwartet");
    assert!(fremd_w < -85.0 && fremd_h < -85.0 && fremd_7k < -85.0, "Aliasing zu hoch");

    // EQ-Bypass (eq_ein = false): EQ-Kurve ist flach (keine 8er-Boosts!), aber Röhre bleibt aktiv!
    assert!((thd_byp - thd_w_1k).abs() < 0.5 && (h2_byp - h2_w).abs() < 0.5 && (h3_byp - h3_w).abs() < 0.5);
    let e_byp_aus = PassivEq1aEinstellung { roehre: PassivRoehreModus::Aus, ..e_bypass_warm };
    assert!(impuls_db(&e_byp_aus, SR, 40.0).abs() < 0.001 && impuls_db(&e_byp_aus, SR, 8_000.0).abs() < 0.001);
}

#[test]
fn mid_side_stille_exakt_null_und_alle_24_presets_stabil() {
    const SR: f64 = 48_000.0;
    const N: usize = 8_192;

    // M/S-Trennung: reines Seiten-Signal (L = +x, R = -x) bleibt im Mitte-Modus unberührt,
    // wird im Seite-Modus aber voll geboostet!
    let base: Vec<f32> = (0..N).map(|i| (0.25 * (TAU * 50.0 * i as f64 / SR).sin()) as f32).collect();
    let e_mitte = PassivEq1aEinstellung {
        low_freq: PassivLowFreq::Hz60,
        low_boost: 8.0,
        roehre: PassivRoehreModus::Aus,
        kanal: PassivKanalModus::Mitte,
        ..Default::default()
    };
    let e_seite = PassivEq1aEinstellung { kanal: PassivKanalModus::Seite, ..e_mitte.clone() };

    let mut lm = base.clone();
    let mut rm: Vec<f32> = base.iter().map(|&v| -v).collect();
    rechnen_stereo_sr(&e_mitte, SR, &mut lm, &mut rm);
    let mut ls = base.clone();
    let mut rs: Vec<f32> = base.iter().map(|&v| -v).collect();
    rechnen_stereo_sr(&e_seite, SR, &mut ls, &mut rs);

    let rms = |v: &[f32]| -> f64 {
        let s = &v[N / 2..];
        (s.iter().map(|&x| (x as f64) * (x as f64)).sum::<f64>() / s.len() as f64).sqrt()
    };
    let rms_in = rms(&base);
    assert!((db(rms(&lm) / rms_in)).abs() < 0.05, "Mitte-Modus darf reines Seiten-Signal nicht verändern");
    assert!(db(rms(&ls) / rms_in) > 6.0, "Seite-Modus muss reines Seiten-Signal anheben");

    // Stille kalt und nach Vollast exakt 0.0
    let e_heiss = PassivEq1aEinstellung { low_boost: 6.0, low_atten: 5.0, high_boost: 6.0, roehre: PassivRoehreModus::Heiss, ..Default::default() };
    let mut sl = vec![0.0f32; 4_096];
    let mut sr_b = vec![0.0f32; 4_096];
    rechnen_stereo_sr(&e_heiss, SR, &mut sl, &mut sr_b);
    assert!(sl.iter().chain(&sr_b).all(|&v| v == 0.0), "Kalte Stille nicht exakt 0.0");

    let mut xl = vec![0.0f32; 48_000];
    for (i, s) in xl.iter_mut().take(12_000).enumerate() {
        *s = (0.6 * (TAU * 120.0 * i as f64 / SR).sin()) as f32;
    }
    let mut xr = xl.clone();
    rechnen_stereo_sr(&e_heiss, SR, &mut xl, &mut xr);
    let rest = xl[44_000..].iter().chain(&xr[44_000..]).map(|v| v.abs()).fold(0.0f32, f32::max);
    assert_eq!(rest, 0.0, "Stille nach Vollast nicht exakt 0.0, war {rest:e}");

    // Alle 24 Werks-Presets stabil
    assert_eq!(PASSIV_EQ1A_WERKS_PRESETS.len(), 24);
    for info in PASSIV_EQ1A_WERKS_PRESETS {
        let ep = passiv_eq1a_werks_preset(info.name).unwrap();
        let mut tl = base.clone();
        let mut tr = base.clone();
        rechnen_stereo_sr(&ep, SR, &mut tl, &mut tr);
        assert!(tl.iter().chain(&tr).all(|v| v.is_finite() && v.abs() < 32.0), "Preset {} unstabil", info.name);
    }
}
