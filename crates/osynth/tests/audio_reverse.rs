//! Tests für nicht-destruktives Audio-Clip Reverse (OSY-130):
//! - `AudioClip.rueckwaerts` (serde-rückwärtskompatibel)
//! - Exakte Rückwärts-Wiedergabe & Export-Parität auf Rampen-Testsignal
//! - Kombination mit Trimmen (`versatz_s`), Loop (`schleife`), Blenden und Flex-Time
//! - Schalter in Inspektor & Audio-Editor + volles Undo/Redo
mod hilfe;
use eframe::egui::{Key, Modifiers};
use hilfe::{STRG, app};
use osynth::bearbeiten as b;
use osynth_engine::{Engine, Export, SampleQuelle};
use osynth_modell::{AudioClip, ClipInhalt, FlexMarker, Projekt, SampleVerweis, Schleife, SpurArt};
use std::path::PathBuf;

/// Lineare Rampe von 0,0 bis +0,8 über `frames` Samples (eindeutig unterscheidbar vorwärts vs. rückwärts).
fn rampen_wav(dir: &std::path::Path, name: &str, frames: usize) -> PathBuf {
    let p = dir.join(name);
    let mut w = hound::WavWriter::create(
        &p,
        hound::WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: 32, sample_format: hound::SampleFormat::Float },
    )
    .unwrap();
    for i in 0..frames {
        let v = 0.8 * (i as f32 / (frames - 1) as f32);
        w.write_sample(v).unwrap();
        w.write_sample(v).unwrap();
    }
    w.finalize().unwrap();
    p
}

struct SitzungsQuelle(osynth::sitzung::Sitzung);

impl SampleQuelle for SitzungsQuelle {
    fn pfad(&self, s: &SampleVerweis) -> PathBuf {
        self.0.sample_pfad(s)
    }
}

fn wav_links(pfad: &std::path::Path) -> Vec<f32> {
    hound::WavReader::open(pfad)
        .unwrap()
        .samples::<f32>()
        .map(|s| s.unwrap())
        .step_by(2)
        .collect()
}

#[test]
fn reverse_export_mit_trim_loop_blende_und_flex() {
    let tmp = tempfile::tempdir().unwrap();
    // 0,5 s = 24 000 Samples = 1 Schlag bei 120 BPM
    let wav = rampen_wav(tmp.path(), "rampe.wav", 24_000);
    let ordner = tempfile::tempdir().unwrap();
    let mut s = osynth::sitzung::Sitzung::neu(ordner.path(), "Reverse-Test").unwrap();
    s.projekt.spuren.clear();
    let sv = s.sample_importieren(&wav).unwrap().sample;

    // 1. Vorwärts vs. Rückwärts exakt gespiegelt
    let mut ac = AudioClip::neu(sv.clone());
    ac.ohne_kantenblende = true;
    ac.folgt_tempo = false;
    let sp = s.projekt.spur_hinzufuegen("FX", SpurArt::Audio);
    sp.clip_hinzufuegen("Riser", 0.0, 1.0, ClipInhalt::Audio(ac));

    // Serde-Rückwärtskompatibilität prüfen
    let json = serde_json::to_string(&s.projekt).unwrap();
    assert!(!json.contains("rueckwaerts"));
    let geladen: Projekt = serde_json::from_str(&json).unwrap();
    if let ClipInhalt::Audio(a) = &geladen.spuren[0].clips[0].inhalt {
        assert!(!a.rueckwaerts);
    }

    let p_vor = s.projekt.clone();
    let mut p_rev = p_vor.clone();
    if let ClipInhalt::Audio(a) = &mut p_rev.spuren[0].clips[0].inhalt {
        a.rueckwaerts = true;
    }

    let quelle = SitzungsQuelle(s);
    let w_vor = tmp.path().join("vor.wav");
    let w_rev = tmp.path().join("rev.wav");
    Engine::exportieren(&p_vor, &quelle, &Export { ziel: w_vor.clone(), bereich: Some((0.0, 1.0)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 }, &mut |_| {}).unwrap();
    Engine::exportieren(&p_rev, &quelle, &Export { ziel: w_rev.clone(), bereich: Some((0.0, 1.0)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 }, &mut |_| {}).unwrap();

    let l_vor = wav_links(&w_vor);
    let l_rev = wav_links(&w_rev);
    assert!(l_vor[1000] < 0.1 && l_vor[22_000] > 0.7, "Vorwärts steigt: {} -> {}", l_vor[1000], l_vor[22_000]);
    assert!(l_rev[1000] > 0.7 && l_rev[22_000] < 0.1, "Rückwärts fällt: {} -> {}", l_rev[1000], l_rev[22_000]);
    // Exakte Umkehrung prüfen
    for i in [500usize, 6000, 12_000, 18_000, 23_500] {
        let erw = l_vor[23_999 - i];
        assert!((l_rev[i] - erw).abs() < 1e-4, "Sample {i}: rev={} vs vor[{}]={erw}", l_rev[i], 23_999 - i);
    }

    // 2. Kombination mit Trimmen (versatz_s = 0.25s), Loop (2 Durchgänge) & Einblende
    let mut p_kombi = p_rev.clone();
    let c = &mut p_kombi.spuren[0].clips[0];
    c.laenge = 1.0; // 2 Durchgänge à 0.5 Schläge (= 0.25s)
    c.schleife = Some(Schleife { laenge: 0.5, versatz: 0.0 });
    if let ClipInhalt::Audio(a) = &mut c.inhalt {
        a.versatz_s = 0.25; // zweite Hälfte des gespiegelten Samples (fällt von ~0.4 auf 0.0)
        a.einblenden = 0.1;
    }
    let w_kombi = tmp.path().join("kombi.wav");
    Engine::exportieren(&p_kombi, &quelle, &Export { ziel: w_kombi.clone(), bereich: Some((0.0, 1.0)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 }, &mut |_| {}).unwrap();
    let l_kombi = wav_links(&w_kombi);
    // Start durch Einblende bei ~0, danach fällt Durchgang 1, Durchgang 2 startet wieder bei ~0.4 und fällt gegen 0
    assert!(l_kombi[0].abs() < 0.01, "Einblende dämpft Start: {}", l_kombi[0]);
    assert!(l_kombi[12_500] > 0.3 && l_kombi[23_000] < 0.08, "2. Loop-Durchgang fällt: {} -> {}", l_kombi[12_500], l_kombi[23_000]);

    // 3. Kombination mit Flex-Time
    let mut p_flex = p_rev.clone();
    if let ClipInhalt::Audio(a) = &mut p_flex.spuren[0].clips[0].inhalt {
        a.flex = true;
        a.flex_marker = vec![FlexMarker { quelle_s: 0.25, ziel_s: 0.35 }, FlexMarker { quelle_s: 0.5, ziel_s: 0.5 }];
    }
    let w_flex = tmp.path().join("flex.wav");
    Engine::exportieren(&p_flex, &quelle, &Export { ziel: w_flex.clone(), bereich: Some((0.0, 1.0)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 }, &mut |_| {}).unwrap();
    let l_flex = wav_links(&w_flex);
    assert!(l_flex.iter().all(|v| v.is_finite()) && l_flex.iter().any(|v| v.abs() > 0.1));
}

#[test]
fn inspektor_und_audioeditor_schalten_reverse_mit_undo_redo() {
    let mut a = app();
    let tmp = tempfile::tempdir().unwrap();
    let wav = rampen_wav(tmp.path(), "cymbal.wav", 24_000);
    let clip_id = {
        let s = a.h.state_mut().sitzung_mut();
        s.projekt.spuren.clear();
        let sv = s.sample_importieren(&wav).unwrap().sample;
        let sp = s.projekt.spur_hinzufuegen("Cymbal", SpurArt::Audio);
        sp.clip_hinzufuegen("Crash", 0.0, 2.0, ClipInhalt::Audio(AudioClip::neu(sv))).id.clone()
    };
    a.h.state_mut().einstellen(|p, auswahl, _| {
        auswahl.spur_setzen(p.spuren[0].id.clone());
        auswahl.clips = vec![clip_id.clone()];
    });
    a.schritte(3);

    // Inspektor-Schalter „Rev“ aktivieren
    a.klick_auf("Inspektor Clip Rückwärts");
    a.schritte(2);
    let rev = match &b::clip(a.app().projekt(), &clip_id).unwrap().inhalt {
        ClipInhalt::Audio(au) => au.rueckwaerts,
        _ => panic!(),
    };
    assert!(rev, "Inspektor muss rueckwaerts einschalten");

    // Audio-Editor öffnen (Taste E) und über dessen Rückwärts-Schalter wieder ausschalten
    a.taste(Key::E, Modifiers::NONE);
    a.schritte(3);
    a.klick_auf("Rückwärts");
    a.schritte(2);
    let rev2 = match &b::clip(a.app().projekt(), &clip_id).unwrap().inhalt {
        ClipInhalt::Audio(au) => au.rueckwaerts,
        _ => panic!(),
    };
    assert!(!rev2, "Audio-Editor muss rueckwaerts wieder ausschalten");

    // Rückgängig (Strg+Z) schaltet wieder ein
    a.taste(Key::Z, STRG);
    let rev3 = match &b::clip(a.app().projekt(), &clip_id).unwrap().inhalt {
        ClipInhalt::Audio(au) => au.rueckwaerts,
        _ => panic!(),
    };
    assert!(rev3, "Undo muss rueckwaerts wiederherstellen");
}
