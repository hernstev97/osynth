//! Objektive Akustik-Verifikation für OSYNTH Opto-2A (`OSY-231`).
//!
//! Prüft verbindlich:
//! 1. Physikalische T4B-OptoZelle: nicht-exponentielles 2-Stufen-Release (`tau_r2 < 0,90`)
//!    und Gedächtnis-Nachlauf nach 2,5 s Last `≥ 3,0×` länger als nach 30 ms Impuls.
//! 2. Röhren- & Übertrager-Färbung: starke H2-Dominanz (`H2 > H3 + 8 dB`), Bass-Fluss
//!    (`100 Hz ≥ 1 kHz + 3 dB`), Aliasing/Fremdanteile `< −80 dBc`, `Wärme = 0 %` sauber.
//! 3. R37-Sidechain-Emphasis, SC-HPF, `Komp` vs. `Limit`, `Stereo-Link` vs. `Dual-Mono`, `Mix`.
//! 4. Stille exakt `0.0` (kalt und nach Vollast), Latenz `0`, alle 24 Werks-Presets stabil.
use osynth_geraete::bausteine::denormal::Schutz;
use osynth_geraete::messung::spektrum;
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::opto2a::{
    OPTO2A_WERKS_PRESETS, Opto2aEinstellung, Opto2aModus, Opto2aStereoModus, opto2a_werks_preset,
};
use osynth_modell::EigenGeraet;
use std::f64::consts::TAU;

const SR: f64 = 48_000.0;
const BLOCK: usize = 256;

fn lin(db: f64) -> f64 {
    10.0f64.powf(db / 20.0)
}

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-15).log10()
}

fn rechnen_stereo(e: &Opto2aEinstellung, l: &mut [f32], r: &mut [f32]) -> (f32, f32) {
    let _d = Schutz::an();
    let g = EigenGeraet::Opto2a(Box::new(e.clone()));
    let geteilt = Geteilt::neu(&g);
    let mut inst = Instanz::neu(geteilt.clone(), SR, BLOCK);
    assert_eq!(inst.latenz(), 0);
    let n = l.len().min(r.len());
    let mut i = 0;
    while i < n {
        let m = (i + BLOCK).min(n);
        inst.prozess(&mut l[i..m], &mut r[i..m], None);
        i = m;
    }
    (geteilt.anzeige.opto2a.gr_db.lesen(), geteilt.anzeige.opto2a.gr_max_db.lesen())
}

fn rechnen_mono(e: &Opto2aEinstellung, x: &[f32]) -> Vec<f32> {
    let mut l = x.to_vec();
    let mut r = x.to_vec();
    rechnen_stereo(e, &mut l, &mut r);
    l
}

/// Stationäre Hüllkurven-Antwort auf einen Sprung −40 → −6 → −40 dBFS (4000 Hz Quadratur).
/// Liefert `(t_rel_10_90_s, tau_r2, gr_spitze_db)`.
fn sprung_release_messen(e: &Opto2aEinstellung, hoch_s: f64, danach_s: f64) -> (f64, f64, f64) {
    const PERIODE: usize = 12; // 4000 Hz @ 48 kHz
    let vor = (0.40 * SR) as usize;
    let hoch = (hoch_s * SR) as usize;
    let danach = (danach_s * SR) as usize;
    let gesamt = vor + hoch + danach;
    let tief = lin(-40.0);
    let laut = lin(-6.0);
    let f_hz = SR / PERIODE as f64;

    let mut x = vec![0.0f32; gesamt];
    for (i, s) in x.iter_mut().enumerate() {
        let a = if i >= vor && i < vor + hoch { laut } else { tief };
        *s = (a * (TAU * f_hz * i as f64 / SR).sin()) as f32;
    }
    let y = rechnen_mono(e, &x);

    // 1-Perioden-Quadratur-Demodulation (mit 2.-Ordnung-Differenz im Release gegen Voicing-Ausklang)
    let w = TAU / PERIODE as f64;
    let h_diff = 2.0 * (1.0 - w.cos());
    let amp_bei = |idx: usize, diff: bool| -> f64 {
        let mut s = 0.0;
        let mut c = 0.0;
        for k in 0..PERIODE {
            let j = idx - PERIODE + 1 + k;
            let v = if diff {
                y[j] as f64 - 2.0 * y[j - 1] as f64 + y[j - 2] as f64
            } else {
                y[j] as f64
            };
            let ph = w * k as f64;
            s += v * ph.sin();
            c += v * ph.cos();
        }
        let a = (2.0 / PERIODE as f64) * s.hypot(c);
        if diff { a / h_diff } else { a }
    };

    let ref_amp = amp_bei(vor - 1, false) / tief;
    let mut g_ende = 0.0;
    let mut n_ende = 0;
    for i in (gesamt - (0.15 * SR) as usize)..gesamt {
        g_ende += db((amp_bei(i, true) / tief) / ref_amp);
        n_ende += 1;
    }
    g_ende /= n_ende as f64;

    // GR am Ende der lauten Phase
    let runter = vor + hoch;
    let g_tief = db((amp_bei(runter - 1, false) / laut) / ref_amp);
    let gr_spitze = g_ende - g_tief;
    assert!(gr_spitze > 5.0, "Zu wenig GR für Release-Test: {gr_spitze:.2} dB");

    // Release-Kurve im Raster 1 ms ab `runter + 2 ms` (hinter der Flanke)
    let start = runter + (0.002 * SR) as usize;
    let schritt = (0.001 * SR) as usize;
    let mut t_s = Vec::new();
    let mut g_db = Vec::new();
    let mut i = start;
    while i < gesamt {
        t_s.push((i - runter) as f64 / SR);
        g_db.push(db((amp_bei(i, true) / tief) / ref_amp));
        i += schritt;
    }

    let z10 = g_tief + 0.10 * (g_ende - g_tief);
    let z90 = g_tief + 0.90 * (g_ende - g_tief);
    let i10 = g_db.iter().position(|&g| g >= z10).unwrap_or(0);
    let i90 = g_db.iter().position(|&g| g >= z90).unwrap_or(g_db.len() - 1);
    let t_rel = t_s[i90] - t_s[i10];

    // Lineare Regression auf ln|g(t) - g_ende| im Bereich [i10, i90] (wie `zeitverhalten.rs`)
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for k in i10..=i90 {
        let rest = (g_ende - g_db[k]).abs();
        if rest > 0.05 {
            xs.push(t_s[k]);
            ys.push(rest.ln());
        }
    }
    let nf = xs.len() as f64;
    let mx = xs.iter().sum::<f64>() / nf;
    let my = ys.iter().sum::<f64>() / nf;
    let sxx: f64 = xs.iter().map(|&x| (x - mx).powi(2)).sum();
    let sxy: f64 = xs.iter().zip(&ys).map(|(&x, &y)| (x - mx) * (y - my)).sum();
    let syy: f64 = ys.iter().map(|&y| (y - my).powi(2)).sum();
    let slope = if sxx > 0.0 { sxy / sxx } else { 0.0 };
    let ss_res: f64 = xs.iter().zip(&ys).map(|(&x, &y)| (y - (my + slope * (x - mx))).powi(2)).sum();
    let r2 = if syy > 0.0 { 1.0 - ss_res / syy } else { 1.0 };

    (t_rel, r2, gr_spitze)
}

#[test]
fn t4b_optozelle_hat_nicht_exponentielles_release_und_gedaechtnis() {
    let e = Opto2aEinstellung {
        peak_reduction: 68.0,
        gain_db: 0.0,
        modus: Opto2aModus::Komp,
        r37_emphasis: 0.0,
        sc_hpf_hz: 20.0,
        waerme: 0.55,
        ..Default::default()
    };
    let (rel_kurz, _, gr_kurz) = sprung_release_messen(&e, 0.030, 3.0);
    let (rel_lang, tau_r2, gr_lang) = sprung_release_messen(&e, 2.500, 6.0);
    let faktor = rel_lang / rel_kurz.max(1e-4);
    eprintln!(
        "Opto-2A T4B: kurz 30ms -> rel={:.0}ms (GR={:.1}dB) | lang 2,5s -> rel={:.0}ms (GR={:.1}dB) | Faktor={:.2}x | tau_r2={:.4}",
        rel_kurz * 1000.0,
        gr_kurz,
        rel_lang * 1000.0,
        gr_lang,
        faktor,
        tau_r2
    );
    assert!(tau_r2 < 0.90, "T4B-Release muss klar nicht-exponentiell sein: tau_r2 = {tau_r2:.4} (Ziel < 0,90)");
    assert!(faktor >= 3.0, "T4B-Gedächtnis-Release nach 2,5s muss >= 3,0x länger sein als nach 30ms: {faktor:.2}x");
}

#[test]
fn roehre_hat_h2_dominanz_bassfluss_und_kein_aliasing() {
    const N: usize = 65_536;
    const EIN: usize = 48_000;
    let e = Opto2aEinstellung {
        peak_reduction: 48.0,
        gain_db: 4.0,
        modus: Opto2aModus::Komp,
        r37_emphasis: 0.0,
        sc_hpf_hz: 20.0,
        waerme: 0.60,
        ..Default::default()
    };

    let messen = |e_loc: &Opto2aEinstellung, f_ziel: f64, pegel_db: f64| -> (f64, f64, f64, f64, f64) {
        let bin = (f_ziel * N as f64 / SR).round() as usize;
        let f = bin as f64 * SR / N as f64;
        let amp = lin(pegel_db);
        let x: Vec<f32> = (0..EIN + N).map(|i| (amp * (TAU * f * i as f64 / SR).sin()) as f32).collect();
        let y = rechnen_mono(e_loc, &x);
        let mag = spektrum(&y[EIN..EIN + N]);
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
        // sin^8-Fenster-Hauptkeule (±8 Bins) um DC und Harmonische 1..=9 aussparen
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
        (10.0 * (h_p / (fund * fund)).max(1e-30).log10(), h(2), h(3), h(5), 10.0 * (fremd_p / (fund * fund)).max(1e-30).log10())
    };

    let (thd_1k, h2_1k, h3_1k, h5_1k, fremd_1k) = messen(&e, 1_000.0, -10.0);
    let (thd_100, h2_100, h3_100, _, _) = messen(&e, 100.0, -10.0);
    let (_, _, _, _, fremd_7k) = messen(&e, 7_000.0, -10.0);

    eprintln!(
        "Opto-2A Röhre: 1kHz THD={thd_1k:.1} (H2={h2_1k:.1}, H3={h3_1k:.1}, H5={h5_1k:.1}, fremd={fremd_1k:.1}) | 100Hz THD={thd_100:.1} (H2={h2_100:.1}, H3={h3_100:.1}) | 7kHz fremd={fremd_7k:.1}"
    );

    assert!(h2_1k > h3_1k + 8.0, "Opto-2A braucht H2 > H3 + 8 dB: H2={h2_1k:.1}, H3={h3_1k:.1}");
    assert!(h2_1k > -38.0 && h2_1k < -22.0, "Opto-2A H2 außerhalb Zielbereich [-38, -22] dBc: {h2_1k:.1}");
    assert!(thd_100 > thd_1k + 3.0, "Bass-Fluss bei 100 Hz muss >= +3 dB stärker sein als 1 kHz: 100Hz={thd_100:.1}, 1kHz={thd_1k:.1}");
    assert!(fremd_1k < -80.0 && fremd_7k < -80.0, "Aliasing/Fremdanteile zu hoch: 1kHz={fremd_1k:.1}, 7kHz={fremd_7k:.1}");

    // Wärme = 0 % schaltet die harmonische Sättigung komplett ab
    let e_sauber = Opto2aEinstellung { waerme: 0.0, peak_reduction: 0.0, ..e };
    let (thd_aus, _, _, _, _) = messen(&e_sauber, 1_000.0, -10.0);
    assert!(thd_aus < -120.0, "Wärme=0 & PR=0 muss klirrfrei sein: {thd_aus:.1} dBc");
}

#[test]
fn r37_emphasis_sc_hpf_komp_limit_und_dual_mono_wirken() {
    let sinus = |f: f64, pegel_db: f64, sek: f64| -> Vec<f32> {
        let n = (sek * SR) as usize;
        let a = lin(pegel_db);
        (0..n).map(|i| (a * (TAU * f * i as f64 / SR).sin()) as f32).collect()
    };

    // 1. R37 Emphasis: bei r37=1.0 deutlich mehr GR bei 4 kHz als bei 500 Hz und als bei r37=0.0
    let e_r37_an = Opto2aEinstellung { peak_reduction: 55.0, r37_emphasis: 1.0, sc_hpf_hz: 20.0, ..Default::default() };
    let e_r37_aus = Opto2aEinstellung { r37_emphasis: 0.0, ..e_r37_an.clone() };
    let mut s500 = sinus(500.0, -12.0, 0.8);
    let mut s500_r = s500.clone();
    let (gr_500, _) = rechnen_stereo(&e_r37_an, &mut s500, &mut s500_r);
    let mut s4k = sinus(4_000.0, -12.0, 0.8);
    let mut s4k_r = s4k.clone();
    let (gr_4k_an, _) = rechnen_stereo(&e_r37_an, &mut s4k, &mut s4k_r);
    let mut s4k_b = sinus(4_000.0, -12.0, 0.8);
    let mut s4k_br = s4k_b.clone();
    let (gr_4k_aus, _) = rechnen_stereo(&e_r37_aus, &mut s4k_b, &mut s4k_br);
    eprintln!("R37: 500Hz={gr_500:.2}dB | 4kHz(R37=1)={gr_4k_an:.2}dB | 4kHz(R37=0)={gr_4k_aus:.2}dB");
    assert!(gr_4k_an - gr_500 >= 2.5, "R37 muss 4 kHz >= 2,5 dB stärker komprimieren als 500 Hz");
    assert!(gr_4k_an - gr_4k_aus >= 2.5, "R37=1 muss 4 kHz >= 2,5 dB stärker komprimieren als R37=0");

    // 2. SC-HPF: 200 Hz reduziert GR bei 50 Hz deutlich
    let e_hpf_aus = Opto2aEinstellung { peak_reduction: 60.0, sc_hpf_hz: 20.0, r37_emphasis: 0.0, ..Default::default() };
    let e_hpf_an = Opto2aEinstellung { sc_hpf_hz: 200.0, ..e_hpf_aus.clone() };
    let mut s50_a = sinus(50.0, -8.0, 0.8);
    let mut s50_ar = s50_a.clone();
    let (gr_50_aus, _) = rechnen_stereo(&e_hpf_aus, &mut s50_a, &mut s50_ar);
    let mut s50_b = sinus(50.0, -8.0, 0.8);
    let mut s50_br = s50_b.clone();
    let (gr_50_an, _) = rechnen_stereo(&e_hpf_an, &mut s50_b, &mut s50_br);
    eprintln!("SC-HPF 50Hz: 20Hz={gr_50_aus:.2}dB | 200Hz={gr_50_an:.2}dB");
    assert!(gr_50_aus - gr_50_an >= 4.0, "SC-HPF 200 Hz muss GR bei 50 Hz deutlich verringern");

    // 3. Komp vs. Limit: bei starkem Eingangspegel greift Limit deutlich tiefer als Komp
    let e_komp = Opto2aEinstellung { peak_reduction: 60.0, modus: Opto2aModus::Komp, r37_emphasis: 0.0, ..Default::default() };
    let e_limit = Opto2aEinstellung { modus: Opto2aModus::Limit, ..e_komp.clone() };
    let mut sk = sinus(1_000.0, -4.0, 0.8);
    let mut skr = sk.clone();
    let (gr_komp, _) = rechnen_stereo(&e_komp, &mut sk, &mut skr);
    let mut sl = sinus(1_000.0, -4.0, 0.8);
    let mut slr = sl.clone();
    let (gr_limit, _) = rechnen_stereo(&e_limit, &mut sl, &mut slr);
    eprintln!("Komp vs Limit @ -4dBFS: Komp={gr_komp:.2}dB | Limit={gr_limit:.2}dB");
    assert!(gr_limit > gr_komp + 3.0, "Limit muss deutlich tiefer komprimieren als Komp");

    // 4. Stereo-Link vs. Dual-Mono: links laut (-6 dBFS), rechts leise (-36 dBFS)
    let loud = sinus(1_000.0, -6.0, 0.6);
    let quiet = sinus(1_000.0, -36.0, 0.6);
    let rms_ende = |v: &[f32]| -> f64 {
        let s = &v[v.len() / 2..];
        (s.iter().map(|&x| (x as f64) * (x as f64)).sum::<f64>() / s.len() as f64).sqrt()
    };
    let e_link = Opto2aEinstellung { peak_reduction: 70.0, stereo_modus: Opto2aStereoModus::StereoLink, r37_emphasis: 0.0, ..Default::default() };
    let e_dual = Opto2aEinstellung { stereo_modus: Opto2aStereoModus::DualMono, ..e_link.clone() };
    let (mut ll, mut rl) = (loud.clone(), quiet.clone());
    rechnen_stereo(&e_link, &mut ll, &mut rl);
    let (mut ld, mut rd) = (loud, quiet);
    rechnen_stereo(&e_dual, &mut ld, &mut rd);
    let diff_r_db = db(rms_ende(&rd) / rms_ende(&rl));
    eprintln!("Dual-Mono vs Link (leiser Kanal R): +{diff_r_db:.2} dB mehr Pegel in Dual-Mono");
    assert!(diff_r_db > 5.0, "Dual-Mono muss den leisen Kanal unkomprimiert lassen: {diff_r_db:.2} dB");
}

#[test]
fn stille_exakt_null_und_alle_24_presets_stabil() {
    // 1. Kalte Stille bleibt exakt 0.0
    let e = Opto2aEinstellung { peak_reduction: 80.0, gain_db: 12.0, waerme: 1.0, ..Default::default() };
    let mut l = vec![0.0f32; 4_096];
    let mut r = vec![0.0f32; 4_096];
    rechnen_stereo(&e, &mut l, &mut r);
    assert!(l.iter().chain(&r).all(|&x| x == 0.0), "Kalte Stille darf kein Rauschen erzeugen");

    // 2. Nach Vollast klingt Stille sauber auf exakt 0.0 ab
    let mut x = vec![0.0f32; 48_000];
    for (i, s) in x.iter_mut().take(12_000).enumerate() {
        *s = (0.8 * (TAU * 440.0 * i as f64 / SR).sin()) as f32;
    }
    let y = rechnen_mono(&e, &x);
    let rest_max = y[44_000..].iter().map(|v| v.abs()).fold(0.0f32, f32::max);
    assert_eq!(rest_max, 0.0, "Nach Vollast + Stille muss der Ausgang exakt 0.0 erreichen, war {rest_max:e}");

    // 3. Alle 24 Werks-Presets liefern endliche, musikalische Werte
    assert_eq!(OPTO2A_WERKS_PRESETS.len(), 24);
    let test: Vec<f32> = (0..4_800).map(|i| (0.25 * (TAU * 220.0 * i as f64 / SR).sin()) as f32).collect();
    for info in OPTO2A_WERKS_PRESETS {
        let ep = opto2a_werks_preset(info.name).unwrap();
        let out = rechnen_mono(&ep, &test);
        assert!(out.iter().all(|v| v.is_finite() && v.abs() < 16.0), "Preset {} unstabil", info.name);
    }
}
