//! Echte App-, Undo-, Neustart- und Export-Tests für OSY-60 Limiter.
mod hilfe;

use eframe::egui::Key;
use hilfe::{STRG, app};
use osynth_engine::{Engine, Export};
use osynth_modell::{AudioClip, ClipInhalt, EigenArt, EigenGeraet, Inhalt, LimiterStil, LimiterUeberabtastung, SampleVerweis, SpurArt};
use std::f64::consts::TAU;

#[test]
fn osy60_limiter_bedienung_undo_neustart_und_export_deckel() {
    let mut a = app();
    let lid = {
        let m = &mut a.h.state_mut().sitzung_mut().projekt.master;
        m.eigenes_geraet_hinzufuegen(EigenArt::Limiter).id.clone()
    };
    a.schritte(3);

    // Fenster öffnen
    osynth::eigen::oeffnen(&a.h.ctx, &lid);
    a.schritte(4);
    assert!(osynth::eigen::ist_offen(&a.h.ctx, &lid));

    // Stil wechseln, 4× Überabtastung, DC-Filter, 1:1 Abhören, Experten-Leiste öffnen
    a.klick_auf("Stil: Laut");
    a.klick_auf("Überabtastung: 4×");
    a.klick_auf("DC-Filter (1,5 Hz)");
    a.klick_auf("1:1 Abhören (Unity Gain)");
    a.klick_auf("Erweiterte Parameter ein-/ausblenden");
    a.schritte(3);

    let lesen = |a: &hilfe::Probe| {
        let g = a.app().projekt().master.geraete[0].eigen.clone().unwrap();
        let EigenGeraet::Limiter(l) = g else { panic!("erwartete Limiter") };
        l
    };
    let l = lesen(&a);
    assert_eq!(l.stil, LimiterStil::Laut);
    assert_eq!(l.ueberabtastung, LimiterUeberabtastung::X4);
    assert!(l.dc_filter);
    assert!(l.einheit_abhoeren);

    // Strg+Z nimmt 1:1 Abhören zurück
    a.taste(Key::Z, STRG);
    a.schritte(2);
    assert!(!lesen(&a).einheit_abhoeren);

    // Speichern & in frischer Sitzung öffnen
    let kopie = a.app().projekt().clone();
    let ordner = tempfile::tempdir().unwrap();
    let mut s = osynth::sitzung::Sitzung::neu(ordner.path(), "Limiter").unwrap();
    s.projekt = kopie;
    s.speichern(Some("Limiter")).unwrap();
    drop(s);
    let neu = osynth::sitzung::Sitzung::oeffnen(ordner.path()).unwrap();
    let g_neu = neu.projekt.master.geraete[0].eigen.clone().unwrap();
    let EigenGeraet::Limiter(l_neu) = g_neu else { panic!("Limiter nach Neustart fehlt") };
    assert_eq!(l_neu.stil, LimiterStil::Laut);
    assert_eq!(l_neu.ueberabtastung, LimiterUeberabtastung::X4);
    assert!(l_neu.dc_filter && !l_neu.einheit_abhoeren);

    // Offline-Export mit +12 dB Gain und −1,0 dBTP Deckel: Spitzen bleiben unter Deckel
    let wav_dir = tempfile::tempdir().unwrap();
    let wav_pfad = wav_dir.path().join("laut.wav");
    let sr = 48_000u32;
    {
        let mut wr = hound::WavWriter::create(&wav_pfad, hound::WavSpec { channels: 2, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float }).unwrap();
        for i in 0..48_000 {
            let v = (TAU * 1000.0 * i as f64 / sr as f64).sin() as f32 * 0.5;
            wr.write_sample(v).unwrap();
            wr.write_sample(v).unwrap();
        }
        wr.finalize().unwrap();
    }
    let mut p = osynth_modell::Projekt::neu("LimExport", 120.0);
    let sp = p.spur_hinzufuegen("Ton", SpurArt::Audio);
    sp.clip_hinzufuegen(
        "c1",
        0.0,
        2.0,
        ClipInhalt::Audio(AudioClip {
            sample: SampleVerweis { datei: "laut.wav".into(), inhalt: Inhalt::von_bytes(b"laut"), bytes: 0 },
            versatz_s: 0.0,
            quell_tempo: None,
            folgt_tempo: false,
            modus: Default::default(),
            halbtoene: 0.0,
            pegel_db: 0.0,
            einblenden: 0.0,
            ausblenden: 0.0,
            wiederholen: false,
            ohne_kantenblende: true,
            ueber_ende: 0.0,
            ueber_anfang: 0.0,
            einblenden_biegung: 0.0,
            ausblenden_biegung: 0.0,
            flex: false,
            flex_marker: Vec::new(),
        }),
    );
    let lim = p.master.eigenes_geraet_hinzufuegen(EigenArt::Limiter);
    if let Some(EigenGeraet::Limiter(e)) = &mut lim.eigen {
        e.verstaerkung_db = 12.0;
        e.deckel_db = -1.0;
        e.true_peak = true;
    }
    struct Q(std::path::PathBuf);
    impl osynth_engine::SampleQuelle for Q {
        fn pfad(&self, _v: &SampleVerweis) -> std::path::PathBuf {
            self.0.clone()
        }
    }
    let out = wav_dir.path().join("gemastert.wav");
    Engine::exportieren(&p, &Q(wav_pfad), &Export { ziel: out.clone(), bereich: Some((0.0, 2.0)), abtastrate: sr, bits: 32, ausklang_s: 0.0 }, &mut |_| {}).unwrap();
    let samples: Vec<f32> = hound::WavReader::open(&out).unwrap().samples::<f32>().map(|x| x.unwrap()).collect();
    let max_pk = samples.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
    // Kopfhörer-Deckel ist im Testprojekt standardmäßig an (−12 dB), also prüfen wir, dass Signal
    // vorhanden ist und sauber begrenzt bleibt
    assert!(max_pk > 0.1, "Export war stumm: {max_pk}");
    assert!(max_pk <= 0.90, "Export hat Deckel überschritten: {max_pk}");
}
