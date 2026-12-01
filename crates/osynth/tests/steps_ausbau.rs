//! OSY-69: Step-Sequencer Erweiterung (Notenlänge je Zeile, Pan & Tonhöhe je Step, AHDR-Hüllkurve im Drum-Kit).
//! Echte App, Engine ohne Audio-Gerät, offline, nie hörbar.
mod hilfe;
use eframe::egui::Key;
use hilfe::{STRG, app};
use osynth_engine::{Engine, Export};
use osynth_modell::{DrumKit, Inhalt, Klang, KlangHuellkurve, Muster, SampleVerweis, SpurArt};

#[test]
fn osy69_notenlaenge_step_pan_tonhoehe_huellkurve_undo_neustart_und_export() {
    let mut a = app();
    let wav_dir = tempfile::tempdir().unwrap();
    let wav_pfad = wav_dir.path().join("ton.wav");
    let sr = 48_000u32;
    {
        let mut wr = hound::WavWriter::create(&wav_pfad, hound::WavSpec { channels: 2, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float }).unwrap();
        for _ in 0..24_000 {
            wr.write_sample(0.4f32).unwrap();
            wr.write_sample(0.4f32).unwrap();
        }
        wr.finalize().unwrap();
    }
    let info = a.h.state_mut().sitzung_mut().sample_importieren(&wav_pfad).unwrap();
    let (mid, cid) = {
        let p = &mut a.h.state_mut().sitzung_mut().projekt;
        let sp = p.spur_hinzufuegen("Drums", SpurArt::Midi);
        let mut kit = DrumKit::default();
        kit.klang_setzen(Klang::neu("Kick", 36, info.sample.clone()));
        sp.drumkit = Some(kit);
        let si = p.spuren.len() - 1;
        let mut m = Muster::neu("Pattern 1");
        m.laenge = 16;
        let zid = m.zeile_hinzufuegen("Kick", 36, 0);
        if let Some(z) = m.zeile_mut(&zid) {
            z.setzen(0, Some(120));
            z.setzen(4, Some(120));
            z.notenlaenge = 2.0;
        }
        let mid = m.id.clone();
        p.muster.push(m);
        let cid = p.muster_clip_anlegen(si, &mid, 0.0, 4.0).unwrap();
        (mid, cid)
    };
    a.schritte(3);
    a.h.state_mut().editor_oeffnen(&cid);
    a.schritte(3);

    // Zeile wählen und Graph-Editor auf Pan umschalten, Step 0 nach rechts ziehen
    let nr = a.app().steps().lage().name_rect(0).center();
    a.klick(nr);
    a.klick_auf("Anschlag");
    a.klick_auf("Graph Pan");
    let s0_x = a.app().steps().lage().step_rect(0, 0).center().x;
    let fl_y = a.h.ctx.content_rect().max.y - 72.0;
    a.klick(eframe::egui::pos2(s0_x, fl_y));
    let pan0 = a.app().projekt().muster(&mid).unwrap().zeilen[0].step(0).unwrap().pan;
    assert!(pan0 > 20, "Klick oben im Pan-Graph muss positiven Pan setzen, war {pan0}");

    // Auf Tonhöhe umschalten und Step 4 nach oben klicken
    a.klick_auf("Graph Tonhöhe");
    let s4_x = a.app().steps().lage().step_rect(0, 4).center().x;
    a.klick(eframe::egui::pos2(s4_x, fl_y));
    let ht4 = a.app().projekt().muster(&mid).unwrap().zeilen[0].step(4).unwrap().halbtoene;
    assert!(ht4 > 4, "Klick oben im Tonhöhen-Graph muss positive Halbtöne setzen, war {ht4}");

    // Rechtsklick auf Zeile → Hüllkurve aktivieren
    a.rechtsklick(nr);
    a.klick_auf("Hüllkurve aktiv");
    assert!(a.app().projekt().spuren[0].drumkit.as_ref().unwrap().klang(36).unwrap().huellkurve.an);

    // Undo nimmt Hüllkurve zurück, Redo stellt wieder her
    a.taste(Key::Z, STRG);
    assert!(!a.app().projekt().spuren[0].drumkit.as_ref().unwrap().klang(36).unwrap().huellkurve.an);
    a.taste(Key::Z, eframe::egui::Modifiers { ctrl: true, shift: true, ..Default::default() });
    assert!(a.app().projekt().spuren[0].drumkit.as_ref().unwrap().klang(36).unwrap().huellkurve.an);

    // Speichern & Neustart erhält alle neuen Felder
    let kopie = a.app().projekt().clone();
    let ordner = tempfile::tempdir().unwrap();
    let mut s = osynth::sitzung::Sitzung::neu(ordner.path(), "Steps69").unwrap();
    let _ = s.sample_importieren(&wav_pfad).unwrap();
    s.projekt = kopie;
    s.speichern(Some("Steps69")).unwrap();
    drop(s);
    let neu = osynth::sitzung::Sitzung::oeffnen(ordner.path()).unwrap();
    let z_neu = &neu.projekt.muster(&mid).unwrap().zeilen[0];
    assert_eq!(z_neu.notenlaenge, 2.0);
    assert_eq!(z_neu.step(0).unwrap().pan, pan0);
    assert_eq!(z_neu.step(4).unwrap().halbtoene, ht4);
    assert!(neu.projekt.spuren[0].drumkit.as_ref().unwrap().klang(36).unwrap().huellkurve.an);

    // WAV-Export-Nachweis: Step 0 ganz links (−100 %) ergibt im Export hörbares Links und stilles Rechts
    let mut ep = osynth_modell::Projekt::neu("StepsExport", 120.0);
    let sp = ep.spur_hinzufuegen("Drums", SpurArt::Midi);
    let mut kit = DrumKit::default();
    let mut kl = Klang::neu("Kick", 36, SampleVerweis { datei: "ton.wav".into(), inhalt: Inhalt::von_bytes(b"ton"), bytes: 1 });
    kl.huellkurve = KlangHuellkurve { an: true, attack_ms: 0.0, hold_ms: 20.0, decay_ms: 30.0, note_aus: false };
    kit.klang_setzen(kl);
    sp.drumkit = Some(kit);
    let mut m = Muster::neu("ExportMuster");
    m.laenge = 16;
    let zid = m.zeile_hinzufuegen("Kick", 36, 0);
    m.zeile_mut(&zid).unwrap().setzen(0, Some(127));
    m.zeile_mut(&zid).unwrap().step_pan_setzen(0, -100);
    let mid2 = m.id.clone();
    ep.muster.push(m);
    ep.muster_clip_anlegen(0, &mid2, 0.0, 1.0).unwrap();

    struct Q(std::path::PathBuf);
    impl osynth_engine::SampleQuelle for Q {
        fn pfad(&self, _v: &SampleVerweis) -> std::path::PathBuf {
            self.0.clone()
        }
    }
    let out = wav_dir.path().join("steps.wav");
    Engine::exportieren(&ep, &Q(wav_pfad), &Export { ziel: out.clone(), bereich: Some((0.0, 1.0)), abtastrate: sr, bits: 32, ausklang_s: 0.0 }, &mut |_| {}).unwrap();
    let samples: Vec<f32> = hound::WavReader::open(&out).unwrap().samples::<f32>().map(|x| x.unwrap()).collect();
    let max_l = samples.iter().step_by(2).fold(0.0f32, |m, &x| m.max(x.abs()));
    let max_r = samples.iter().skip(1).step_by(2).fold(0.0f32, |m, &x| m.max(x.abs()));
    assert!(max_l > 0.05, "Linker Kanal im Export zu leise: {max_l}");
    assert!(max_r < 1e-4, "Rechter Kanal muss bei Step-Pan −100 % still sein: {max_r}");
}
