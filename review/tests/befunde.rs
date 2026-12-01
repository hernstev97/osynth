//! Nachtests für alle behobenen Befunde aus `docs/review-neon-2026-12-01.md`.
//!
//! Ursprünglich bewiesen diese Tests den fehlerhaften Zustand vor der Behebung (Commit `a3742e4`).
//! Nach der Behebung sichern sie ab, dass keiner der Befunde zurückkehrt.
//! Alle Tests laufen offline ohne Audio-Ausgabe und ausschließlich in temporären Verzeichnissen.

use osynth::bibliothek::Bibliothek;
use osynth_engine::{Befehl, Ereignis, PruefOptionen, Pruefstand, Schutz};
use osynth_geraete::kompressor::faerbung::Faerbung;
use osynth_geraete::{Geteilt, Instanz};
use osynth_messplatz::analyse::auswerten;
use osynth_messplatz::ergebnis::Ergebnis;
use osynth_messplatz::messung::{aufnehmen, plan_impuls_laenge};
use osynth_messplatz::referenz::{Referenz, ReferenzKandidat};
use osynth_modell::geraete::{
    AutoGain, EigenGeraet, KompEinstellung, KompTyp, Verzerrung,
};
use osynth_modell::varispeed::{Varispeed, VarispeedModus};
use osynth_modell::{
    AudioClip, ClipInhalt, Eingang, Inhalt, Projekt, SampleVerweis, SpurArt,
};
use projektstand::Projektspeicher;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn sample_verweis_fuer(pfad: &Path) -> SampleVerweis {
    let bytes = std::fs::read(pfad).unwrap();
    SampleVerweis {
        datei: pfad.file_name().unwrap().to_string_lossy().into_owned(),
        inhalt: Inhalt::von_bytes(&bytes),
        bytes: bytes.len() as u64,
    }
}

/// Behoben K3: `Inhalt::Deserialize` prüft strikt über `Inhalt::aus_hex` (64 Kleinbuchstaben-Hex).
/// Path-Traversal, absolute Pfade, zu kurze Strings und Nicht-ASCII werden bereits beim Parsen
/// abgelehnt.
#[test]
fn behoben_k3_inhalt_path_traversal_und_panic_ausgesperrt() {
    let dir = tempfile::tempdir().unwrap();
    let geheim = dir.path().join("ausserhalb.txt");
    let abs_json = serde_json::to_string(&format!("00{}", geheim.display())).unwrap();
    assert!(serde_json::from_str::<Inhalt>(&abs_json).is_err());
    assert!(serde_json::from_str::<Inhalt>(r#""..../ausserhalb.txt""#).is_err());
    assert!(serde_json::from_str::<Inhalt>(r#""a""#).is_err());
    assert!(serde_json::from_str::<Inhalt>(r#""aä""#).is_err());
    assert!(serde_json::from_str::<Inhalt>(r#""0000000000000000000000000000000000000000000000000000000000000000""#).is_ok());
}

/// Behoben K2: Manipulation von `header.neben_vorrat` durch den Worker führt nicht mehr zu
/// Out-of-Bounds / SIGSEGV; `Shm::neben_kanal` prüft gegen den unveränderlichen lokalen Vorrat.
#[test]
fn behoben_k2_shm_neben_kanal_immun_gegen_worker_manipulation() {
    let exe = env!("CARGO_BIN_EXE_shm_oob_probe");
    let out = std::process::Command::new(exe)
        .output()
        .expect("shm_oob_probe starten");
    assert!(
        out.status.success(),
        "shm_oob_probe muss sauber mit Exit 0 enden (status={:?}, stderr={})",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Behoben K4: Zwei aufnahmebereite Spuren mit gleichem bereinigtem Namen („Audio 1“ und „Audio_1“)
/// erhalten eindeutige WAV-Dateien und überschreiben sich nicht mehr.
#[test]
fn behoben_k4_aufnahme_trennt_gleichnamige_spuren() {
    let dir = tempfile::tempdir().unwrap();
    let sr = 48_000;
    let mut opt = PruefOptionen::default();
    opt.eingaenge = 2;
    opt.aufnahme_ordner = Some(dir.path().to_path_buf());
    opt.metronom = false;

    let mut p = Projekt::neu("Kollision", 120.0);
    p.metronom.einzaehler_takte = 0;
    {
        let s1 = p.spur_hinzufuegen("Audio 1", SpurArt::Audio);
        s1.eingang = Eingang::Audio { erster: 0, stereo: false };
        s1.aufnahme = true;
    }
    {
        let s2 = p.spur_hinzufuegen("Audio_1", SpurArt::Audio);
        s2.eingang = Eingang::Audio { erster: 1, stereo: false };
        s2.aufnahme = true;
    }

    let mut ps = Pruefstand::mit(sr, Box::new(|_: &SampleVerweis| PathBuf::new()), opt);
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    ps.befehl(Befehl::Aufnahme);
    ps.pflegen();

    let ein0 = vec![0.5f32; 256];
    let ein1 = vec![-0.25f32; 256];
    let mut aus_l = vec![0.0f32; 256];
    let mut aus_r = vec![0.0f32; 256];
    for _ in 0..40 {
        ps.block_mit(&[&ein0, &ein1], &[], &mut aus_l, &mut aus_r);
    }
    ps.befehl(Befehl::Stop);

    let mut aufnahmen = Vec::new();
    let frist = Instant::now() + Duration::from_secs(3);
    while aufnahmen.len() < 2 && Instant::now() < frist {
        ps.block_mit(&[&ein0, &ein1], &[], &mut aus_l, &mut aus_r);
        ps.pflegen();
        for e in ps.ereignisse() {
            if let Ereignis::AudioAufgenommen { spur_id, datei, .. } = e {
                aufnahmen.push((spur_id, datei));
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }

    assert_eq!(aufnahmen.len(), 2);
    assert_ne!(aufnahmen[0].1, aufnahmen[1].1, "beide Spuren müssen eigene WAV-Dateien erhalten");
    for (spur_id, pfad) in &aufnahmen {
        let mut r = hound::WavReader::open(pfad).unwrap();
        let samples: Vec<f32> = r.samples::<f32>().map(|s| s.unwrap()).collect();
        let soll = if *spur_id == p.spuren[0].id { 0.5 } else { -0.25 };
        assert!(!samples.is_empty() && samples.iter().all(|&x| (x - soll).abs() < 1e-4));
    }
}

/// Behoben K5: Einzelkanal-NaN vergiftet die Filter/Zustände des Kompressors nicht mehr dauerhaft.
#[test]
fn behoben_k5_kompressor_einzelkanal_nan_vergiftet_nicht() {
    let sr = 48_000.0;
    let einstellung = KompEinstellung {
        typ: KompTyp::StudioFet,
        verzerrung: Verzerrung::Weich,
        ..KompEinstellung::default()
    };
    let geteilt = Geteilt::neu(&EigenGeraet::Kompressor(einstellung));
    let mut inst = Instanz::neu(geteilt, sr, 256);

    let mut l = vec![0.0f32; 256];
    let mut r = vec![0.0f32; 256];
    for i in 0..256 {
        let s = 0.25 * (2.0 * std::f64::consts::PI * 440.0 * i as f64 / sr).sin() as f32;
        l[i] = if i == 0 { f32::NAN } else { s };
        r[i] = s;
    }
    inst.prozess(&mut l, &mut r, None);
    assert!(l.iter().chain(&r).all(|x| x.is_finite()));

    for b in 1..=10usize {
        for i in 0..256 {
            let t = (b * 256 + i) as f64 / sr;
            let s = 0.25 * (2.0 * std::f64::consts::PI * 440.0 * t).sin() as f32;
            l[i] = s;
            r[i] = s;
        }
        inst.prozess(&mut l, &mut r, None);
    }
    assert!(l.iter().all(|x| x.is_finite()) && r.iter().all(|x| x.is_finite()));
    assert!(l.iter().any(|x| x.abs() > 0.05));
}

/// Behoben W6a: Ohne `still()`-Filter-Reset kein DC-Pumpen und identisches Ergebnis bei 256 vs. 64.
#[test]
fn behoben_w6a_kompressor_kein_dc_pumpen_und_blockgroessen_treu() {
    let sr = 48_000.0;
    let einstellung = KompEinstellung {
        typ: KompTyp::Digital,
        schwelle_db: -24.0,
        ratio: 10.0,
        attack_ms: 0.5,
        release_ms: 50.0,
        auto_gain: AutoGain::Aus,
        sc_filter: true,
        sc_frequenz: 500.0,
        ..KompEinstellung::default()
    };
    let n = 48_000;
    let quelle = vec![0.5f32; n];

    let mut g256 = Instanz::neu(Geteilt::neu(&EigenGeraet::Kompressor(einstellung.clone())), sr, 256);
    let mut l256 = quelle.clone();
    let mut r256 = quelle.clone();
    for c in 0..(n / 256) {
        let s = c * 256;
        g256.prozess(&mut l256[s..s + 256], &mut r256[s..s + 256], None);
    }

    let mut g64 = Instanz::neu(Geteilt::neu(&EigenGeraet::Kompressor(einstellung)), sr, 256);
    let mut l64 = quelle.clone();
    let mut r64 = quelle.clone();
    for c in 0..(n / 64) {
        let s = c * 64;
        g64.prozess(&mut l64[s..s + 64], &mut r64[s..s + 64], None);
    }

    let min_256 = l256[n / 2..].iter().copied().fold(f32::INFINITY, f32::min);
    let max_diff = l256[n / 2..]
        .iter()
        .zip(&l64[n / 2..])
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!((min_256 - 0.5).abs() < 1e-3, "DC-Pumpen: min={min_256}");
    assert!(max_diff < 1e-6, "Blockgrößen-Abweichung: {max_diff}");
}

/// Behoben W6b: Amplitudenskalierte Chebyshev-Färbung erzeugt nach Transienten keinen Kammfilter.
#[test]
fn behoben_w6b_kompressor_faerbung_ohne_kammfilter() {
    let sr = 48_000.0;
    let (h3, h5) = (0.03, 0.012);

    let messe_db = |freq_hz: f64| -> f64 {
        let mut f = Faerbung::neu(sr);
        for _ in 0..64 {
            let _ = f.schritt(1.0, h3, h5);
        }
        // Kurze Ausschwingzeit (100 ms) für die lokale Leistungsschätzung
        let amp = 0.01;
        let warm = 4800;
        let n = 960;
        let mut re = 0.0;
        let mut im = 0.0;
        for k in 0..(warm + n) {
            let w = 2.0 * std::f64::consts::PI * freq_hz * k as f64 / sr;
            let x = amp * w.sin();
            let y = x + f.schritt(x, h3, h5);
            if k >= warm + n / 2 {
                re += y * w.sin();
                im += y * w.cos();
            }
        }
        let m = (n / 2) as f64;
        let mag = (re * re + im * im).sqrt() * 2.0 / m;
        20.0 * (mag / amp).log10()
    };

    let mut min_db = f64::INFINITY;
    let mut max_db = f64::NEG_INFINITY;
    for &freq in &[100.0, 500.0, 1000.0, 2000.0, 3500.0, 5000.0, 7000.0, 10_000.0] {
        let g = messe_db(freq);
        min_db = min_db.min(g);
        max_db = max_db.max(g);
    }
    let welligkeit_db = max_db - min_db;
    assert!(welligkeit_db < 0.2, "Rest-Welligkeit zu groß: {welligkeit_db:.3} dB");
}

/// Behoben W3 & W12:
/// (a) Bandmaschinen-Overshoot hinter dem Sinc-Resampler löst den Ausgangsschutz aus.
/// (b) `TruePeak` meldet einen 0-dBFS-Einzelimpuls mit >= 0,0 dBTP.
#[test]
fn behoben_w3_w12_bandmaschine_schutz_und_true_peak_impuls() {
    let dir = tempfile::tempdir().unwrap();
    let sr = 48_000;

    let sprung_wav = dir.path().join("sprung.wav");
    {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(&sprung_wav, spec).unwrap();
        for i in 0..8192 {
            let v = if (i / 64) % 2 == 0 { 1.90f32 } else { -1.90f32 };
            w.write_sample(v).unwrap();
            w.write_sample(v).unwrap();
        }
        w.finalize().unwrap();
    }
    let sv_sprung = sample_verweis_fuer(&sprung_wav);

    let mut p = Projekt::neu("BandOvershoot", 120.0);
    p.varispeed = Varispeed {
        an: true,
        modus: VarispeedModus::Band,
        prozent: 37.0,
        ..Varispeed::default()
    };
    let s = p.spur_hinzufuegen("Audio", SpurArt::Audio);
    let mut a = AudioClip::neu(sv_sprung);
    a.folgt_tempo = false;
    a.ohne_kantenblende = true;
    s.clip_hinzufuegen("Sprung", 0.0, 2.0, ClipInhalt::Audio(a));

    let mut opt = PruefOptionen::default();
    opt.metronom = false;
    opt.schutz_grenze_db = 6.0;
    let pfad_a = sprung_wav.clone();
    let mut ps = Pruefstand::mit(sr, Box::new(move |_: &SampleVerweis| pfad_a.clone()), opt);
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let [aus_l, _] = ps.rendern(4096, 256);
    let spitze = aus_l.iter().map(|x| x.abs()).fold(0.0f32, f32::max);
    let schutz_grenze = 10f32.powf(6.0 / 20.0);
    assert!(spitze <= schutz_grenze + 1e-4, "Ausgang überschritt Schutzgrenze: {spitze}");
    assert!(matches!(ps.status().schutz, Schutz::Ausgeloest { .. }));

    // Teil B: TruePeak für 0-dBFS-Einzelimpuls
    let impuls_wav = dir.path().join("impuls.wav");
    {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(&impuls_wav, spec).unwrap();
        for i in 0..4800 {
            let v = if i == 100 { 1.0f32 } else { 0.0f32 };
            w.write_sample(v).unwrap();
            w.write_sample(v).unwrap();
        }
        w.finalize().unwrap();
    }
    let sv_imp = sample_verweis_fuer(&impuls_wav);
    let mut p2 = Projekt::neu("TruePeak", 120.0);
    let s2 = p2.spur_hinzufuegen("Impuls", SpurArt::Audio);
    let mut a2 = AudioClip::neu(sv_imp);
    a2.folgt_tempo = false;
    a2.ohne_kantenblende = true;
    s2.clip_hinzufuegen("Imp", 0.0, 2.0, ClipInhalt::Audio(a2));

    let mut opt2 = PruefOptionen::default();
    opt2.metronom = false;
    let pfad_b = impuls_wav.clone();
    let mut ps2 = Pruefstand::mit(sr, Box::new(move |_: &SampleVerweis| pfad_b.clone()), opt2);
    ps2.projekt(&p2);
    ps2.warten(Duration::from_secs(5)).unwrap();
    ps2.befehl(Befehl::Abspielen);
    ps2.pflegen();
    let _ = ps2.rendern(4800, 256);
    std::thread::sleep(Duration::from_millis(50));
    ps2.pflegen();
    assert!(ps2.status().true_peak_db >= -1e-4, "TruePeak {} dBTP", ps2.status().true_peak_db);
}

/// Behoben W9: `osynth-messplatz` schneidet `impulsantwort` und `abkling_db` ab `latenz`.
#[test]
fn behoben_w9_messplatz_impulsantwort_und_abkling_ab_latenz() {
    let sr = 48_000;
    let plan = plan_impuls_laenge(sr, 16_384);

    let mut k1 = ReferenzKandidat::neu(Referenz::Verzoegerung { samples: 4096 }, sr, 256);
    let a1 = aufnehmen(&mut k1, "latenz-4096", plan.clone(), None).unwrap();
    let Ergebnis::Frequenzgang(fg1) = auswerten(&a1).unwrap() else { panic!() };
    assert_eq!(fg1.latenz_spitze, Some(4096));
    assert!((fg1.impulsantwort[0] - 1.0).abs() < 1e-6);

    let mut k2 = ReferenzKandidat::neu(Referenz::Verzoegerung { samples: 15_000 }, sr, 256);
    let a2 = aufnehmen(&mut k2, "latenz-15000", plan, None).unwrap();
    let Ergebnis::Frequenzgang(fg2) = auswerten(&a2).unwrap() else { panic!() };
    assert_eq!(fg2.latenz_spitze, Some(15_000));
    assert_eq!(fg2.abkling_db, Some(-400.0));
}

/// Behoben K7: Symlink-Verschieben erhält das Original; kaputte `Plugins.json` wird gesichert.
#[test]
fn behoben_k7_bibliothek_symlink_und_plugins_json_gesichert() {
    let dir = tempfile::tempdir().unwrap();
    let bib = Bibliothek::oeffnen(dir.path()).unwrap();
    let original = dir.path().join("Samples").join("Kicks").join("Kick.wav");
    std::fs::write(&original, b"RIFF-ECHTES-AUDIO-SAMPLE").unwrap();

    let link = dir.path().join("Samples").join("Ablage").join("Kick.wav");
    std::os::unix::fs::symlink(Path::new("../Kicks/Kick.wav"), &link).unwrap();

    let erg = bib.verschieben(&original, Path::new("Ablage")).unwrap();
    assert_eq!(erg.pfad, link);
    assert!(erg.pfad.exists());
    assert_eq!(std::fs::read(&erg.pfad).unwrap(), b"RIFF-ECHTES-AUDIO-SAMPLE");

    let pjson = dir.path().join("Plugins.json");
    std::fs::write(&pjson, "{ \"ordner\": [kaputt").unwrap();
    assert!(bib.plugin_ordner_anlegen(Some("Neu")).is_err());
    assert!(dir.path().join("Plugins.json.kaputt").exists());
}

/// Behoben W13: `als_json_geprueft` / `Projektspeicher` weist NaN zurück; unbekannte
/// `rechte_maustaste` verwirft `einstellungen.json` nicht mehr.
#[test]
fn behoben_w13_projekt_nan_geprueft_und_rechte_maustaste_nachsichtig() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Projekt::neu("NaNTest", 120.0);
    p.tempo = f64::NAN;
    assert!(p.als_json_geprueft().is_err());
    let sp = Projektspeicher::anlegen(&dir.path().join("proj"), &Projekt::neu("Sauber", 120.0)).unwrap();
    assert!(sp.arbeitsstand_schreiben(&p).is_err());

    let f2 = dir.path().join("ok_durch_rmb.json");
    std::fs::write(
        &f2,
        r#"{ "kuerzel": { "transport.start": ["F9"] }, "rechte_maustaste": "Zukunftswerkzeug" }"#,
    )
    .unwrap();
    let (e2, hinweis2) = osynth::einstellungen::laden(&f2);
    assert!(hinweis2.is_none());
    assert_eq!(e2.kuerzel.get("transport.start"), Some(&vec!["F9".to_string()]));
    assert_eq!(e2.rechte_maustaste, None);
}
