//! OSY-35: UI-Test des erweiterten Export-Dialogs (FLAC, MP3, Stems je Spur/Bus, Normalisieren).
//! Echte App, Engine ohne Audio-Gerät, offline, nie hörbar.
mod hilfe;
use eframe::egui::{Key, Modifiers};
use hilfe::{STRG, app};
use osynth_modell::{AudioClip, ClipInhalt};
use std::f64::consts::TAU;

#[test]
fn osy35_export_dialog_format_normalisieren_und_stems() {
    let mut a = app();
    let tmp = tempfile::tempdir().unwrap();
    let wav_pfad = tmp.path().join("ton.wav");
    {
        let spec = hound::WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
        let mut w = hound::WavWriter::create(&wav_pfad, spec).unwrap();
        for i in 0..24_000 {
            let v = 0.25 * (TAU * 440.0 * i as f64 / 48_000.0).sin() as f32;
            w.write_sample(v).unwrap();
            w.write_sample(v).unwrap();
        }
        w.finalize().unwrap();
    }
    let info = a.h.state_mut().sitzung_mut().sample_importieren(&wav_pfad).unwrap();
    a.spur("Audiospur");
    a.spur("Audiospur");
    {
        let p = &mut a.h.state_mut().sitzung_mut().projekt;
        p.spuren[0].name = "Kick".into();
        p.spuren[1].name = "Synth".into();
        let bus_id = p.bus_hinzufuegen("MixBus").id.clone();
        p.spuren[0].kanal.ausgang = osynth_modell::Ausgang::Bus(bus_id);
        let mk_clip = || {
            ClipInhalt::Audio(AudioClip {
                sample: info.sample.clone(),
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
            })
        };
        p.spuren[0].clip_hinzufuegen("K", 0.0, 1.0, mk_clip());
        p.spuren[1].clip_hinzufuegen("S", 0.0, 1.0, mk_clip());
    }
    a.schritte(3);

    // Export-Dialog mit Strg+B öffnen
    a.taste(Key::B, STRG);
    assert!(a.app().export_ziel().unwrap().extension().and_then(|e| e.to_str()) == Some("wav"));

    // Format auf FLAC umstellen → Dateiendung wechselt automatisch auf .flac
    a.klick_auf("FLAC");
    assert_eq!(a.app().export_ziel().unwrap().extension().and_then(|e| e.to_str()), Some("flac"));

    // Format auf MP3 umstellen → Dateiendung wechselt auf .mp3
    a.klick_auf("MP3");
    assert_eq!(a.app().export_ziel().unwrap().extension().and_then(|e| e.to_str()), Some("mp3"));

    // Zurück auf FLAC, Quelle auf Spuren & Busse, Normalisieren auf Spitze, Ausklang auf aus
    a.klick_auf("FLAC");
    a.klick_auf("Spuren & Busse");
    a.klick_auf("Spitze");
    a.klick_auf("aus");
    // Synth abwählen → nur Kick + Bus MixBus werden als Stems exportiert
    a.klick_auf("Stem Synth");
    let stem_ordner = a.app().export_ziel().unwrap().to_path_buf();

    // Echten Stem-Export über die Oberfläche starten und auf Abschluss warten
    a.klick_auf("Exportieren");
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(15) {
        a.schritte(2);
        let eintraege: Vec<_> = std::fs::read_dir(&stem_ordner)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("flac"))
            .collect();
        if eintraege.len() == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }

    let mut namen: Vec<String> = std::fs::read_dir(&stem_ordner)
        .expect("Stem-Ordner angelegt")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.ends_with(".flac"))
        .collect();
    namen.sort();
    assert_eq!(namen, vec!["01 - Kick.flac", "02 - Bus MixBus.flac"], "nur gewählte Stems exportiert");
    a.taste(Key::Escape, Modifiers::NONE);
}
