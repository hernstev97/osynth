//! OSY-54 Kleben von Audioclips: Die Clips werden offline (mit derselben Engine wie Wiedergabe
//! und Export) in eine neue Audiodatei im Projekt gerendert und durch einen Clip ersetzt. Beleg:
//! Der Export vorher und nachher ist (bis auf die 2-ms-Kantenblende ganz am Anfang und Ende)
//! gleich, mit Stretch, Clip-Lautstärke, Blenden und Loop. Nie hörbar, alles in Temp-Ordnern.
use osynth::arrangement::werkzeuge::{audio_kleben_rendern, kleben};
use osynth::sitzung::Sitzung;
use osynth_engine::{Engine, Export};
use osynth_modell::{AudioClip, ClipInhalt, Schleife, SpurArt};

const SR: u32 = 48_000;

fn wav_schreiben(pfad: &std::path::Path, sek: f64) {
    let spec = hound::WavSpec { channels: 2, sample_rate: SR, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(pfad, spec).unwrap();
    let n = (SR as f64 * sek) as usize;
    for i in 0..n {
        let t = i as f64 / SR as f64;
        w.write_sample((0.4 * (std::f64::consts::TAU * 220.0 * t).sin()) as f32).unwrap();
        w.write_sample((0.3 * (std::f64::consts::TAU * 331.0 * t).sin() * (1.0 - t / sek)) as f32).unwrap();
    }
    w.finalize().unwrap();
}

fn exportieren(s: &Sitzung, ziel: &std::path::Path) -> (Vec<f32>, Vec<f32>) {
    let e = Export { ziel: ziel.to_path_buf(), bereich: Some((0.0, 6.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&s.projekt, &*s.sample_quelle(), &e, &mut |_| {}).unwrap();
    let mut r = hound::WavReader::open(ziel).unwrap();
    let alle: Vec<f32> = r.samples::<f32>().map(|x| x.unwrap()).collect();
    (alle.iter().step_by(2).copied().collect(), alle.iter().skip(1).step_by(2).copied().collect())
}

#[test]
fn audio_kleben_rendert_wie_vorher() {
    let tmp = tempfile::tempdir().unwrap();
    let wav = tmp.path().join("ton.wav");
    wav_schreiben(&wav, 3.0);
    let mut s = Sitzung::neu(&tmp.path().join("Projekt"), "Kleben").unwrap();
    s.projekt.tempo = 120.0;
    let info = s.sample_importieren(&wav).unwrap();
    let spur = s.projekt.spur_hinzufuegen("Audio", SpurArt::Audio);
    spur.kanal.pan = 0.3; // wirkt weiter auf der Spur, nicht im gerenderten Clip
    // A: im Tempo 100 aufgenommen (wird gedehnt), −3 dB, Einblende
    let mut a = AudioClip::neu(info.sample.clone());
    a.quell_tempo = Some(100.0);
    a.pegel_db = -3.0;
    a.einblenden = 0.25;
    let ida = spur.clip_hinzufuegen("A", 0.0, 2.0, ClipInhalt::Audio(a)).id.clone();
    // B: anderer Versatz, Loop über einen Schlag, Ausblende
    let mut b = AudioClip::neu(info.sample);
    b.versatz_s = 0.5;
    b.ausblenden = 0.5;
    let c = spur.clip_hinzufuegen("B", 2.5, 3.0, ClipInhalt::Audio(b));
    c.schleife = Some(Schleife { laenge: 1.0, versatz: 0.0 });
    let idb = c.id.clone();

    let (l0, r0) = exportieren(&s, &tmp.path().join("vorher.wav"));
    // Kleben: muss gerendert werden (verschiedene Einstellungen, Lücke, Loop)
    let g = kleben(&mut s.projekt, &[ida.clone(), idb.clone()]);
    assert!(g.neu.is_empty());
    assert_eq!(g.rendern, vec![vec![ida.clone(), idb.clone()]]);
    let neu = audio_kleben_rendern(&mut s, &g.rendern[0], SR).unwrap();
    let spur = &s.projekt.spuren[0];
    assert_eq!(spur.clips.len(), 1);
    let c = &spur.clips[0];
    assert_eq!((c.id.as_str(), c.position, c.laenge, c.name.as_str()), (neu.as_str(), 0.0, 5.5, "A"));
    let ClipInhalt::Audio(x) = &c.inhalt else { panic!() };
    assert_eq!((x.pegel_db, x.einblenden, x.ausblenden, x.quell_tempo), (0.0, 0.0, 0.0, Some(120.0)));
    // die neue Datei liegt im Projekt, die Temp-Datei ist weg
    assert!(s.sample_pfad(&x.sample).exists());
    assert!(!std::fs::read_dir(s.ordner()).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with(".kleben-")));

    let (l1, r1) = exportieren(&s, &tmp.path().join("nachher.wav"));
    assert_eq!(l0.len(), l1.len());
    let kante = (0.002 * SR as f64) as usize + 2;
    let ende = (5.5 * 0.5 * SR as f64) as usize; // Clipende in Samples
    let mut max_d = 0f32;
    for i in kante..ende - kante {
        max_d = max_d.max((l0[i] - l1[i]).abs()).max((r0[i] - r1[i]).abs());
    }
    assert!(max_d < 1e-4, "gerendert klingt anders: größte Abweichung {max_d}");
    let pegel = l0[kante..ende].iter().fold(0f32, |m, x| m.max(x.abs()));
    assert!(pegel > 0.1, "es klingt überhaupt etwas: {pegel}");
    // nach dem Clipende still
    assert!(l1[ende + 10..].iter().all(|x| x.abs() < 1e-6));
}

fn groesste_abweichung(x: &(Vec<f32>, Vec<f32>), y: &(Vec<f32>, Vec<f32>), von: usize, bis: usize) -> f32 {
    (von..bis).map(|i| (x.0[i] - y.0[i]).abs().max((x.1[i] - y.1[i]).abs())).fold(0f32, f32::max)
}

fn spitze(x: &[f32]) -> f32 {
    x.iter().fold(0f32, |m, v| m.max(v.abs()))
}

/// af-53 (Stevens Antwort vom 1.12.): Ein stummer Clip der Gruppe klingt im gerenderten Clip
/// wieder mit, als wäre er nicht stumm. Beleg: Der Export nach dem Kleben gleicht dem Export
/// desselben Projekts, in dem der Clip vorher nicht stumm war.
#[test]
fn audio_kleben_nimmt_stumme_clips_mit() {
    let tmp = tempfile::tempdir().unwrap();
    let wav = tmp.path().join("ton.wav");
    wav_schreiben(&wav, 3.0);
    let mut s = Sitzung::neu(&tmp.path().join("Projekt"), "Kleben").unwrap();
    s.projekt.tempo = 120.0;
    let info = s.sample_importieren(&wav).unwrap();
    let spur = s.projekt.spur_hinzufuegen("Audio", SpurArt::Audio);
    let ida = spur.clip_hinzufuegen("A", 0.0, 2.0, ClipInhalt::Audio(AudioClip::neu(info.sample.clone()))).id.clone();
    // B: stumm, mit Lücke davor, anderer Pegel und Ausblende (muss gerendert werden)
    let mut b = AudioClip::neu(info.sample);
    b.versatz_s = 0.5;
    b.pegel_db = -6.0;
    b.ausblenden = 0.5;
    let c = spur.clip_hinzufuegen("B", 2.5, 3.0, ClipInhalt::Audio(b));
    c.stumm = true;
    let idb = c.id.clone();

    let kante = (0.002 * SR as f64) as usize + 2;
    let (b_anfang, ende) = ((2.5 * 0.5 * SR as f64) as usize, (5.5 * 0.5 * SR as f64) as usize);
    // vorher: B ist stumm, in seinem Bereich ist Stille
    let stumm = exportieren(&s, &tmp.path().join("stumm.wav"));
    assert!(spitze(&stumm.0[b_anfang..ende]) < 1e-6, "ein stummer Clip klingt nicht");
    // Vergleich: dasselbe Projekt, B nicht stumm
    s.projekt.spuren[0].clips[1].stumm = false;
    let soll = exportieren(&s, &tmp.path().join("soll.wav"));
    assert!(spitze(&soll.0[b_anfang + kante..ende - kante]) > 0.05, "B klingt, wenn er nicht stumm ist");
    s.projekt.spuren[0].clips[1].stumm = true;

    let g = kleben(&mut s.projekt, &[ida.clone(), idb.clone()]);
    assert_eq!(g.rendern, vec![vec![ida, idb]]);
    let neu = audio_kleben_rendern(&mut s, &g.rendern[0], SR).unwrap();
    let c = &s.projekt.spuren[0].clips[0];
    assert_eq!((s.projekt.spuren[0].clips.len(), c.id.as_str(), c.position, c.laenge), (1, neu.as_str(), 0.0, 5.5));
    assert!(!c.stumm, "der geklebte Clip ist nicht stumm");
    let ist = exportieren(&s, &tmp.path().join("ist.wav"));
    let d = groesste_abweichung(&soll, &ist, kante, ende - kante);
    assert!(d < 1e-4, "der vorher stumme Clip klingt im geklebten Clip wie nicht stumm: größte Abweichung {d}");
    assert!(spitze(&ist.0[b_anfang + kante..ende - kante]) > 0.05, "im Bereich des vorher stummen Clips ist Ton");
}

/// af-53: Sind alle Clips der Gruppe stumm, gilt derselbe Weg, das Ergebnis klingt. Hier der Weg
/// ohne Rendern (geteilter Clip, beide Teile stumm): Es bleibt ein Clip über die ganze Länge,
/// nicht stumm, keine neue Datei.
#[test]
fn audio_kleben_alle_stumm_klingt() {
    let tmp = tempfile::tempdir().unwrap();
    let wav = tmp.path().join("ton.wav");
    wav_schreiben(&wav, 3.0);
    let mut s = Sitzung::neu(&tmp.path().join("Projekt"), "Kleben").unwrap();
    s.projekt.tempo = 120.0;
    let info = s.sample_importieren(&wav).unwrap();
    let spur = s.projekt.spur_hinzufuegen("Audio", SpurArt::Audio);
    let ida = spur.clip_hinzufuegen("A", 0.0, 4.0, ClipInhalt::Audio(AudioClip::neu(info.sample.clone()))).id.clone();
    let soll = exportieren(&s, &tmp.path().join("soll.wav"));
    let idb = osynth::bearbeiten::clip_teilen(&mut s.projekt, &ida, 2.0).unwrap();
    for c in &mut s.projekt.spuren[0].clips {
        c.stumm = true;
    }
    let ende = (4.0 * 0.5 * SR as f64) as usize;
    let stumm = exportieren(&s, &tmp.path().join("stumm.wav"));
    assert!(spitze(&stumm.0[..ende]) < 1e-6, "zwei stumme Clips: Stille");
    let g = kleben(&mut s.projekt, &[ida, idb]);
    assert_eq!((g.neu.len(), g.rendern.len()), (1, 0), "geteilt und wieder geklebt braucht keine neue Datei");
    let c = &s.projekt.spuren[0].clips[0];
    assert_eq!((s.projekt.spuren[0].clips.len(), c.position, c.laenge, c.stumm), (1, 0.0, 4.0, false));
    let ist = exportieren(&s, &tmp.path().join("ist.wav"));
    let kante = (0.002 * SR as f64) as usize + 2;
    let d = groesste_abweichung(&soll, &ist, kante, ende - kante);
    assert!(d < 1e-4, "klingt wie der ungeteilte, nicht stumme Clip: größte Abweichung {d}");
    assert!(spitze(&ist.0[kante..ende - kante]) > 0.1);
}
