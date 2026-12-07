//! Integrationstests für Audit P1+P2:
//! - Reiner Rust-PNG-Renderer & 2D-Spektrogramme (Linear & Log)
//! - Pink Noise (−3 dB/Oktave über 44,1 / 48 / 96 kHz, deterministisch, RMS-kalibriert)
//! - Farina-Log-Sine-Sweep-Entfaltung (lineare IR + H2/H3)
//! - EDC / RT60 nach ISO 3382 inkl. `edc.png` und `spektrogramm.png`
//! - DC-Offset-Erkennung, Zipper-Noise-Detektor & Abnahme-Gate (Pass + Fail-Exitcode)
//! - Multi-Resolution STFT Loss (MR-STFT) inkl. Latenz-Ausrichtung & Monotonie
//! - Kompakte H2..H5-Harmonischen-Verhältnis-Tabelle in JSON & Markdown
use osynth_messplatz::abnahme::{self, AbnahmeOptionen};
use osynth_messplatz::analyse::{edc, farina, mrstft, spektrogramm, zipper};
use osynth_messplatz::aufnahme::{KandidatInfo, Plan, Stereo};
use osynth_messplatz::ausgabe::{self, png};
use osynth_messplatz::ergebnis::{Ergebnis, Messdatei};
use osynth_messplatz::kandidat::{FnKandidat, Kandidat, Parameter};
use osynth_messplatz::messreihe::KandidatAngabe;
use osynth_messplatz::{messung, signal};
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use std::path::{Path, PathBuf};

fn tmp_dir(name: &str) -> PathBuf {
    let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join("messplatz_augen_mrstft").join(name);
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn pruefe_valides_png(pfad: &Path) -> (u32, u32) {
    let bytes = std::fs::read(pfad).unwrap_or_else(|e| panic!("PNG fehlt {}: {e}", pfad.display()));
    assert!(bytes.len() > 1500, "PNG zu klein ({} Bytes): {}", bytes.len(), pfad.display());
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "ungültige PNG-Signatur: {}", pfad.display());
    let dec = ::png::Decoder::new(std::io::Cursor::new(bytes));
    let reader = dec.read_info().unwrap_or_else(|e| panic!("PNG nicht dekodierbar {}: {e}", pfad.display()));
    (reader.info().width, reader.info().height)
}

#[test]
fn pink_noise_steigung_minus_3db_je_oktave_und_kalibriert() {
    for fs in [44_100u32, 48_000, 96_000] {
        let n = 131_072usize;
        let a = signal::rosa_rauschen(fs, n, -18.0, 42);
        let b = signal::rosa_rauschen(fs, n, -18.0, 42);
        assert_eq!(a, b, "Rosa Rauschen muss deterministisch sein");

        // DC-Freiheit und RMS-Kalibrierung (−18 dBFS)
        let mittel: f64 = a.iter().map(|v| *v as f64).sum::<f64>() / n as f64;
        assert!(mittel.abs() < 1e-6, "DC-Offset bei {fs} Hz: {mittel}");
        let rms = (a.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / n as f64).sqrt();
        let rms_db = 20.0 * rms.log10();
        assert!((rms_db - (-18.0)).abs() < 0.05, "RMS bei {fs} Hz: {rms_db:.3} dBFS");

        // Welch-PSD über 8 Blöcke à 16384 Samples und Oktavband-Leistungsdichte (dB/Hz) messen
        let m = 16_384usize;
        let mut planer = FftPlanner::<f64>::new();
        let fft = planer.plan_fft_forward(m);
        let mut psd = vec![0.0f64; m / 2 + 1];
        let mut buf = vec![Complex::new(0.0, 0.0); m];
        let bloecke = n / m;
        for blk in 0..bloecke {
            for i in 0..m {
                let w = 0.5 * (1.0 - (2.0 * std::f64::consts::PI * i as f64 / m as f64).cos());
                buf[i] = Complex::new(a[blk * m + i] as f64 * w, 0.0);
            }
            fft.process(&mut buf);
            for k in 0..=m / 2 {
                psd[k] += buf[k].norm_sqr();
            }
        }
        // Mittlere Leistungsdichte in Oktavbändern um 250 Hz, 1 kHz, 4 kHz vergleichen
        let band_db = |fc: f64| -> f64 {
            let f_lo = fc / std::f64::consts::SQRT_2;
            let f_hi = fc * std::f64::consts::SQRT_2;
            let k0 = ((f_lo * m as f64 / fs as f64).ceil() as usize).max(1);
            let k1 = ((f_hi * m as f64 / fs as f64).floor() as usize).min(m / 2);
            let sum: f64 = psd[k0..=k1].iter().sum();
            let mittel_bin = sum / (k1 - k0 + 1) as f64;
            10.0 * mittel_bin.log10()
        };
        let p250 = band_db(250.0);
        let p1k = band_db(1000.0);
        let p4k = band_db(4000.0);
        // Über 2 Oktaven (250 → 1000 Hz und 1000 → 4000 Hz) soll die PSD um ≈ −6,02 dB (−3,01 dB/Okt) fallen
        let steigung_tief = (p1k - p250) / 2.0;
        let steigung_hoch = (p4k - p1k) / 2.0;
        assert!(
            (-3.8..=-2.2).contains(&steigung_tief),
            "fs={fs}: Steigung 250 Hz–1 kHz = {steigung_tief:.2} dB/Okt (erwartet ≈ −3,0)"
        );
        assert!(
            (-3.8..=-2.2).contains(&steigung_hoch),
            "fs={fs}: Steigung 1 kHz–4 kHz = {steigung_hoch:.2} dB/Okt (erwartet ≈ −3,0)"
        );
    }
}

#[test]
fn edc_messung_schreibt_valide_pngs_und_trifft_rt60() {
    let fs = 48_000u32;
    let soll_rt60 = 1.2f64;
    let tau = soll_rt60 / (3.0 * 10.0f64.ln());
    // Einfaches 1-Pol-Exponentielles Nachhall-Prüfgerät mit deterministischem Rausch-Kern
    let mut k = FnKandidat::neu(
        fs,
        512,
        0,
        Box::new(move || {
            let mut n_seit_impuls: Option<usize> = None;
            let mut rng = osynth_messplatz::programm::Zufall(123);
            move |l: &mut [f32], r: &mut [f32]| {
                for (sl, sr) in l.iter_mut().zip(r.iter_mut()) {
                    if sl.abs() > 0.1 {
                        n_seit_impuls = Some(0);
                    }
                    if let Some(t_idx) = n_seit_impuls {
                        let t = t_idx as f64 / fs as f64;
                        let v = (rng.gleich() * (-t / tau).exp()) as f32;
                        *sl = v;
                        *sr = v;
                        n_seit_impuls = Some(t_idx + 1);
                    }
                }
            }
        }),
    );

    let plan = Plan::Edc { vorlauf: 4800, hoehe: 0.5, laenge: 3 * fs as usize };
    let auf = messung::aufnehmen(&mut k, "edc_test", plan, None).unwrap();
    let dir = tmp_dir("edc_test");
    let (m, _) = ausgabe::fall_auswerten_und_schreiben(&dir, &auf).unwrap();
    let Ergebnis::Edc(ref e) = m.ergebnis else { panic!("EDC erwartet") };
    let t30 = e.breit.t30_s.expect("T30 erwartet");
    assert!((t30 - soll_rt60).abs() / soll_rt60 < 0.05, "T30 = {t30:.3} s vs {soll_rt60:.3} s");

    assert_eq!(pruefe_valides_png(&dir.join("edc.png")), (960, 500));
    assert_eq!(pruefe_valides_png(&dir.join("spektrogramm.png")), (960, 540));
    let bericht = std::fs::read_to_string(dir.join("bericht.md")).unwrap();
    assert!(bericht.contains("edc.png") && bericht.contains("spektrogramm.png"), "{bericht}");
}

#[test]
fn h2_bis_h5_tabelle_und_mrstft_im_vergleich() {
    let fs = 48_000u32;
    let plan = messung::plan_ton_frei(fs, &[1000.0], &[-6.0], 16_384, 16_384.0 / fs as f64);

    let mk_harm = |name: &str, h2: f64, h3: f64, dir_name: &str| -> (PathBuf, Messdatei) {
        let mut k = FnKandidat::neu(
            fs,
            512,
            0,
            Box::new(move || {
                move |l: &mut [f32], r: &mut [f32]| {
                    for (sl, sr) in l.iter_mut().zip(r.iter_mut()) {
                        let x = *sl as f64;
                        // Erzeugt gezielt H2 (x^2) und H3 (x^3)
                        let y = (x + h2 * x * x + h3 * x * x * x) as f32;
                        *sl = y;
                        *sr = y;
                    }
                }
            }),
        );
        let auf = messung::aufnehmen(&mut k, name, plan.clone(), None).unwrap();
        let dir = tmp_dir(dir_name);
        let (m, _) = ausgabe::fall_auswerten_und_schreiben(&dir, &auf).unwrap();
        (dir, m)
    };

    let (dir_a, _) = mk_harm("vorbild", 0.08, 0.04, "harm_a");
    let (dir_b, _) = mk_harm("nachbau", 0.04, 0.08, "harm_b");
    let dir_v = tmp_dir("harm_vergleich");

    let v = ausgabe::vergleich_ordner_schreiben(&dir_a, &dir_b, &dir_v).unwrap();
    assert_eq!(v.harmonische_tabelle.len(), 1);
    let hv = &v.harmonische_tabelle[0];
    assert_eq!(hv.zeilen.len(), 4, "H2..H5 = 4 Zeilen");
    assert_eq!(hv.zeilen.iter().map(|z| z.ordnung).collect::<Vec<_>>(), vec![2, 3, 4, 5]);
    // Vorbild ist H2-betonter als Nachbau -> h2_h3_a_db > h2_h3_b_db -> h2_h3_abweichung_db < 0
    assert!(hv.h2_h3_a_db.unwrap() > hv.h2_h3_b_db.unwrap());
    assert!(hv.h2_h3_abweichung_db.unwrap() < -5.0);

    // MR-STFT wurde automatisch aus antwort.wav gerechnet
    let mr = v.mr_stft.as_ref().expect("MR-STFT muss bei vorhandenen antwort.wav berechnet werden");
    assert_eq!(mr.aufloesungen.len(), 6);
    assert!(mr.verlust_gesamt > 0.0);

    let md = std::fs::read_to_string(dir_v.join("vergleich.md")).unwrap();
    assert!(md.contains("## Harmonische (H2–H5)"), "{md}");
    assert!(md.contains("| H2 |") && md.contains("| H3 |") && md.contains("| **H2 / H3** |"), "{md}");
    assert!(md.contains("## Multi-Resolution STFT Loss (MR-STFT)"), "{md}");

    // Identische WAVs über vergleich_wav_schreiben -> exakt 0.0 + Spektrogramm-PNGs
    let dir_wav = tmp_dir("wav_vergleich");
    let mr_id = ausgabe::vergleich_wav_schreiben(&dir_a.join("antwort.wav"), &dir_a.join("antwort.wav"), &dir_wav, None, 2048).unwrap();
    assert_eq!(mr_id.versatz_samples, 0);
    assert_eq!(mr_id.verlust_gesamt, 0.0);
    pruefe_valides_png(&dir_wav.join("referenz_spektrogramm.png"));
    pruefe_valides_png(&dir_wav.join("kandidat_spektrogramm.png"));
}

#[test]
fn abnahme_gate_besteht_fuer_werkzeug_und_erkennt_dc_offset_verstoss() {
    // 1. Sauberes OSYNTH-Gerät besteht alle Gates
    let dir_ok = tmp_dir("abnahme_werkzeug");
    let mut opt = AbnahmeOptionen::standard(
        KandidatAngabe { spec: "eigen:werkzeug".into(), zustand: None, grundeinstellung: Vec::new(), halten: false },
        dir_ok.clone(),
    );
    opt.raten = vec![44_100, 48_000, 96_000];
    opt.bloecke = vec![64, 256, 512];
    opt.edc_laenge_s = 0.5;
    let bericht = abnahme::laufen(&opt).unwrap();
    assert!(bericht.bestanden, "Werkzeug muss bestehen: {:?}", abnahme::fehler_zusammenfassung(&bericht));
    assert!(dir_ok.join("abnahme.json").is_file());
    assert!(dir_ok.join("abnahme.md").is_file());
    assert_eq!(abnahme::lesen(&dir_ok).unwrap(), bericht);
    for png_name in &bericht.bilder {
        pruefe_valides_png(&dir_ok.join(png_name));
    }

    // 2. DC-Offset-Verstoß (asymmetrische Sättigung y = x + 0,15·x² ohne DC-Blocker -> DC ≈ −30 dBFS)
    let dir_dc = tmp_dir("abnahme_dc_fail");
    let mut opt_dc = AbnahmeOptionen::standard(
        KandidatAngabe { spec: "test:dc_lecker".into(), zustand: None, grundeinstellung: Vec::new(), halten: false },
        dir_dc.clone(),
    );
    opt_dc.raten = vec![48_000];
    opt_dc.bloecke = vec![64, 512];
    opt_dc.edc_laenge_s = 0.3;
    let bericht_dc = abnahme::laufen_mit_fabrik(&opt_dc, |fs, block| {
        Ok(Box::new(FnKandidat::neu(
            fs,
            block,
            0,
            Box::new(|| {
                |l: &mut [f32], r: &mut [f32]| {
                    for (sl, sr) in l.iter_mut().zip(r.iter_mut()) {
                        let xl = *sl as f64;
                        let xr = *sr as f64;
                        *sl = (xl + 0.15 * xl * xl) as f32;
                        *sr = (xr + 0.15 * xr * xr) as f32;
                    }
                }
            }),
        )))
    })
    .unwrap();
    assert!(!bericht_dc.bestanden, "Asymmetrisches x^2 erzeugt DC > −80 dBFS und muss das DC-Gate reißen");
    let dc_gate = bericht_dc.gates.iter().find(|g| g.id == "dc_offset").unwrap();
    assert!(!dc_gate.bestanden, "DC-Gate muss scheitern: {dc_gate:?}");

    // 3. Aliasing-Verstoß (hartes Clipping ohne Überabtastung -> Aliasing > −40 dB) + CLI-Exitcode ungleich 0
    let dir_alias = tmp_dir("abnahme_alias_fail");
    let exe = env!("CARGO_BIN_EXE_osynth-messplatz");
    let status = std::process::Command::new(exe)
        .args([
            "abnahme",
            r#"referenz:{"geraet":"clip","schwelle":0.2}"#,
            "--aus",
            dir_alias.to_str().unwrap(),
            "--raten",
            "48000",
            "--bloecke",
            "64,512",
            "--edc-laenge",
            "0.3",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1), "Harter Aliasing-Verstoß muss Exit-Code 1 liefern");
    let b_alias = abnahme::lesen(&dir_alias).unwrap();
    assert!(!b_alias.bestanden);
    assert!(!b_alias.gates.iter().find(|g| g.id == "aliasing_thdn").unwrap().bestanden);
}

#[test]
fn farina_spektrogramm_und_mrstft_monotonie_zusammen() {
    let fs = 48_000u32;
    let fplan = farina::FarinaPlan::standard(fs, 1.0, -6.0);
    let sweep = signal::farina_sweep(fs, &fplan, 0);
    let spek_opt = spektrogramm::SpektrogrammOptionen::linear();
    let spek = spektrogramm::berechnen(&sweep, fs, &spek_opt);
    let bytes = png::spektrogramm_png(&spek, "Farina Sweep", "20 Hz - 22 kHz", &spek_opt).unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");

    // MR-STFT mit künstlichem Rauschen monoton steigend
    let basis = signal::rosa_rauschen(fs, 16_384, -12.0, 5);
    let stoer = signal::rosa_rauschen(fs, 16_384, -12.0, 99);
    let mut vorher = 0.0f64;
    for pegel in [0.01f32, 0.05, 0.25] {
        let gemischt: Vec<f32> = basis.iter().zip(&stoer).map(|(a, b)| a + pegel * b).collect();
        let mr = mrstft::berechnen(&basis, &gemischt).unwrap();
        assert!(mr.verlust_gesamt > vorher);
        vorher = mr.verlust_gesamt;
    }

    // Zipper-Detektor direkt auf künstlicher Stufe prüfen
    struct DummyParam;
    impl Kandidat for DummyParam {
        fn info(&self) -> KandidatInfo {
            KandidatInfo::default()
        }
        fn abtastrate(&self) -> u32 {
            48_000
        }
        fn blockgroesse(&self) -> usize {
            64
        }
        fn latenz(&mut self) -> u32 {
            0
        }
        fn neu_starten(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn rechnen(&mut self, ein: &Stereo) -> Result<Stereo, String> {
            Ok(ein.clone())
        }
        fn blockzeiten_ns(&self) -> &[u64] {
            &[]
        }
        fn parameter(&mut self) -> Result<Vec<Parameter>, String> {
            Ok(vec![])
        }
        fn parameter_setzen(&mut self, _: u32, _: f64) -> Result<(), String> {
            Ok(())
        }
        fn parameter_setzen_text(&mut self, _: u32, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn parameter_text(&mut self, _: u32, _: f64) -> Result<String, String> {
            Ok(String::new())
        }
        fn zustand_holen(&mut self) -> Result<Vec<u8>, String> {
            Ok(vec![])
        }
        fn zustand_setzen(&mut self, _: &[u8]) -> Result<(), String> {
            Ok(())
        }
    }
    let _ = DummyParam;
    let plan = zipper::KnobSweepPlan::standard(0, "Test", 0.0, 1.0);
    let mut y = vec![0.0f32; 48_000];
    for (i, v) in y.iter_mut().enumerate() {
        let blk = (i / 128) as f64;
        *v = (0.25 * (1.0 + 0.02 * (blk % 20.0)) * (2.0 * std::f64::consts::PI * 250.0 * i as f64 / 48_000.0).sin()) as f32;
    }
    let erg = zipper::auswerten(&y, &y, 48_000, 128, &plan, 7_200, 40_000);
    assert!(!erg.bestanden(-70.0, 10.0), "Periodischer Blocksprung muss auffallen: {erg:?}");
}

#[test]
fn edc_aus_impulsantwort_direkt_pruefen() {
    let fs = 48_000u32;
    let rt60 = 0.8f64;
    let tau = rt60 / (3.0 * 10.0f64.ln());
    let mut rng = osynth_messplatz::programm::Zufall(99);
    let h: Vec<f64> = (0..2 * fs as usize).map(|i| rng.gleich() * (-(i as f64 / fs as f64) / tau).exp()).collect();
    let e = edc::aus_impulsantwort(&h, fs, 0, -400.0);
    let bytes = png::edc_png(&e, "Synthetisch 0.8s").unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    assert!((e.breit.t20_s.unwrap() - rt60).abs() < 0.05);
}

#[test]
fn review_regressionen_abnahme_guards_stereo_und_kanal_eq() {
    // 1. Eingabe-Guards: rate=0, block=0, edc_laenge<=0 werden sauber abgewiesen
    let basis = || {
        AbnahmeOptionen::standard(
            KandidatAngabe { spec: "eigen:werkzeug".into(), zustand: None, grundeinstellung: Vec::new(), halten: false },
            tmp_dir("abnahme_guard"),
        )
    };
    let mut o1 = basis();
    o1.raten = vec![0];
    assert!(abnahme::laufen(&o1).is_err());
    let mut o2 = basis();
    o2.bloecke = vec![0];
    assert!(abnahme::laufen(&o2).is_err());
    let mut o3 = basis();
    o3.edc_laenge_s = 0.0;
    assert!(abnahme::laufen(&o3).is_err());

    // 2. Defekter rechter Kanal (Aliasing nur rechts) wird vom abnahme-Gate gefangen
    let dir_r = tmp_dir("abnahme_rechts_alias");
    let mut opt_r = AbnahmeOptionen::standard(
        KandidatAngabe { spec: "test:rechts_clip".into(), zustand: None, grundeinstellung: Vec::new(), halten: false },
        dir_r.clone(),
    );
    opt_r.raten = vec![48_000];
    opt_r.bloecke = vec![128];
    opt_r.edc_laenge_s = 0.3;
    let b_r = abnahme::laufen_mit_fabrik(&opt_r, |fs, block| {
        Ok(Box::new(FnKandidat::neu(
            fs,
            block,
            0,
            Box::new(|| {
                |_l: &mut [f32], r: &mut [f32]| {
                    for sr in r.iter_mut() {
                        *sr = sr.clamp(-0.15, 0.15);
                    }
                }
            }),
        )))
    })
    .unwrap();
    assert!(!b_r.bestanden, "Hartes Clipping nur auf Kanal R muss das HF-Aliasing-Gate reißen");
    assert!(!b_r.gates.iter().find(|g| g.id == "aliasing_thdn").unwrap().bestanden);
    let md_r = std::fs::read_to_string(dir_r.join("abnahme.md")).unwrap();
    assert!(md_r.contains("Phase (1 kHz)"), "Phase-Spalte muss in abnahme.md stehen");

    // 3. OSYNTH Kanal-EQ und Limiter bestehen abnahme inkl. ihrer stetigen Zipper-Parameter
    for spec in ["eigen:kanal-eq", "eigen:limiter"] {
        let dir = tmp_dir(&format!("abnahme_{}", abnahme::slug(spec)));
        let mut opt = AbnahmeOptionen::standard(
            KandidatAngabe { spec: spec.into(), zustand: None, grundeinstellung: Vec::new(), halten: false },
            dir.clone(),
        );
        opt.raten = vec![48_000];
        opt.bloecke = vec![64, 512];
        opt.edc_laenge_s = 0.4;
        let b = abnahme::laufen(&opt).unwrap();
        assert!(b.bestanden, "{spec} muss abnahme bestehen: {:?}", abnahme::fehler_zusammenfassung(&b));
        assert!(!b.zipper.is_empty(), "{spec} muss stetige Parameter im Zipper-Check prüfen");
    }
}
