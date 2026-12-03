//! Echte App- und Export-Tests für OSY-30 Kanal-Werkzeug.
mod hilfe;

use eframe::egui::Key;
use hilfe::{STRG, app};
use osynth_engine::{Engine, Export};
use osynth_modell::{AudioClip, ClipInhalt, EigenArt, EigenGeraet, Inhalt, SampleVerweis, SpurArt};
use std::f64::consts::TAU;

#[test]
fn osy30_werkzeug_fenster_bedienung_undo_neustart_und_export() {
    let mut a = app();
    a.spur("Audiospur");
    let wid = {
        let p = &mut a.h.state_mut().sitzung_mut().projekt;
        p.spuren[0].name = "Synth".into();
        let w = p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
        w.id.clone()
    };
    a.schritte(3);

    // Fenster öffnen
    osynth::eigen::oeffnen(&a.h.ctx, &wid);
    a.schritte(4);
    assert!(osynth::eigen::ist_offen(&a.h.ctx, &wid));

    // Schalter im Fenster klicken: Mono, Phase L, Bass-Mono, DC
    a.klick_auf("Mono");
    a.klick_auf("Phase Links umkehren");
    a.klick_auf("Bass-Mono");
    a.klick_auf("DC-Filter (5 Hz)");
    a.schritte(3);

    let lesen = |a: &hilfe::Probe| {
        let g = a.app().projekt().spuren[0].kanal.geraete[0].eigen.clone().unwrap();
        let EigenGeraet::Werkzeug(w) = g else { panic!("erwartete Werkzeug") };
        w
    };
    let w = lesen(&a);
    assert!(w.mono);
    assert!(w.phase_l);
    assert!(w.bass_mono);
    assert!(w.dc_filter);

    // Rückgängig (DC-Filter zurück)
    a.taste(Key::Z, STRG);
    a.schritte(2);
    assert!(!lesen(&a).dc_filter);

    // Speichern & in frischer Sitzung neu öffnen
    let kopie = a.app().projekt().clone();
    let ordner = tempfile::tempdir().unwrap();
    let mut s = osynth::sitzung::Sitzung::neu(ordner.path(), "Werkzeug").unwrap();
    s.projekt = kopie;
    s.speichern(Some("Werkzeug")).unwrap();
    drop(s);
    let neu = osynth::sitzung::Sitzung::oeffnen(ordner.path()).unwrap();
    let g_neu = neu.projekt.spuren[0].kanal.geraete[0].eigen.clone().unwrap();
    let EigenGeraet::Werkzeug(w_neu) = g_neu else { panic!("Werkzeug nach Neustart fehlt") };
    assert!(w_neu.mono && w_neu.phase_l && w_neu.bass_mono && !w_neu.dc_filter);

    // Export-Nachweis: Phase L+R umkehren invertiert eine Welle exakt
    let wav_dir = tempfile::tempdir().unwrap();
    let wav_pfad = wav_dir.path().join("ton.wav");
    let sr = 48_000u32;
    {
        let mut wr = hound::WavWriter::create(&wav_pfad, hound::WavSpec { channels: 2, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float }).unwrap();
        for i in 0..24_000 {
            let v = (TAU * 440.0 * i as f64 / sr as f64).sin() as f32 * 0.25;
            wr.write_sample(v).unwrap();
            wr.write_sample(v * 0.6).unwrap();
        }
        wr.finalize().unwrap();
    }
    let mut basis = osynth_modell::Projekt::neu("PhaseTest", 120.0);
    let sp = basis.spur_hinzufuegen("Ton", SpurArt::Audio);
    sp.clip_hinzufuegen(
        "c1",
        0.0,
        1.0,
        ClipInhalt::Audio(AudioClip {
            sample: SampleVerweis { datei: "ton.wav".into(), inhalt: Inhalt::von_bytes(b"ton"), bytes: 0 },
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
            rueckwaerts: false,
        }),
    );
    struct Q(std::path::PathBuf);
    impl osynth_engine::SampleQuelle for Q {
        fn pfad(&self, _v: &SampleVerweis) -> std::path::PathBuf {
            self.0.clone()
        }
    }
    let q = Q(wav_pfad);
    let out_orig = wav_dir.path().join("orig.wav");
    let out_inv = wav_dir.path().join("inv.wav");
    let exp = |ziel: std::path::PathBuf| Export {
        ziel,
        bereich: Some((0.0, 1.0)),
        abtastrate: sr,
        bits: 32,
        ausklang_s: 0.0,
    };
    Engine::exportieren(&basis, &q, &exp(out_orig.clone()), &mut |_| {}).unwrap();

    let mut inv = basis.clone();
    let w = inv.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
    if let Some(EigenGeraet::Werkzeug(e)) = &mut w.eigen {
        e.phase_l = true;
        e.phase_r = true;
    }
    Engine::exportieren(&inv, &q, &exp(out_inv.clone()), &mut |_| {}).unwrap();

    let s1: Vec<f32> = hound::WavReader::open(&out_orig).unwrap().samples::<f32>().map(|x| x.unwrap()).collect();
    let s2: Vec<f32> = hound::WavReader::open(&out_inv).unwrap().samples::<f32>().map(|x| x.unwrap()).collect();
    assert_eq!(s1.len(), s2.len());
    let max_summe = s1.iter().zip(&s2).map(|(a, b)| (a + b).abs()).fold(0.0f32, f32::max);
    let max_orig = s1.iter().map(|a| a.abs()).fold(0.0f32, f32::max);
    assert!(max_orig > 0.1, "Original war stumm");
    assert!(max_summe < 1e-4, "Invertiertes Signal löscht sich nicht aus: {max_summe}");
}
