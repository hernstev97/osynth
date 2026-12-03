//! OSY-26: Step-Sequencer über Speichern, Neustart und Export, von Ende zu Ende und ohne Ton.
//!
//! Ein Projekt mit Drum-Kit (Samples aus Dateien importiert), Mustern (Swing, Anschläge,
//! stumme Zeile) und Muster-Clips (mehrfach, wiederholt, mit Versatz) wird gesichert und
//! exportiert. Dann verschwinden die Quelldateien, die Sitzung wird geschlossen und wie beim
//! Programmstart neu geöffnet: Das Projekt ist bytegleich wieder da, die Samples des Kits
//! liegen im Projekt, und Export und Wiedergabe ergeben Sample für Sample dasselbe wie vorher.
use osynth::sitzung::Sitzung;
use osynth::testaudio;
use osynth_engine::{Befehl, Engine, Export, Pruefstand};
use osynth_modell::*;
use std::path::Path;

const SR: u32 = 48_000;

fn klang(pfad: &Path, hz: f32, sek: f32, rate: u32) {
    let n = (rate as f32 * sek) as usize;
    testaudio::wav(pfad, rate, n, move |i| {
        let t = i as f32 / rate as f32;
        let x = (t * hz * std::f32::consts::TAU).sin() * 0.5 * (1.0 - i as f32 / n as f32);
        (x, x * 0.8)
    });
}

fn lesen(pfad: &Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(|s| s.unwrap()).collect()
}

fn exportieren(s: &Sitzung, ziel: &Path) -> Vec<f32> {
    let e = Export { ziel: ziel.to_path_buf(), bereich: None, abtastrate: SR, bits: 32, ausklang_s: 0.5 };
    Engine::exportieren(&s.projekt, &*s.sample_quelle(), &e, &mut |_| {}).unwrap();
    lesen(ziel)
}

#[test]
fn speichern_schliessen_oeffnen_klingt_gleich() {
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("Beat");
    let quelle = tmp.path().join("Downloads");
    std::fs::create_dir_all(&quelle).unwrap();
    klang(&quelle.join("Kick 909.wav"), 55.0, 0.4, 48_000);
    klang(&quelle.join("Hat zu.wav"), 5200.0, 0.06, 44_100);
    klang(&quelle.join("Hat offen.wav"), 4800.0, 0.5, 48_000);

    let mut s = Sitzung::neu(&ordner, "Beat").unwrap();
    s.projekt.tempo = 126.0;
    let drums = s.projekt.spur_hinzufuegen("Drums", SpurArt::Midi).id.clone();
    // Kit über die öffentliche Stelle füllen (dieselbe, die der Drummer benutzt)
    assert_eq!(s.kit_klang_importieren(&drums, &quelle.join("Kick 909.wav"), "Kick 909", None).unwrap(), 36);
    assert_eq!(s.kit_klang_importieren(&drums, &quelle.join("Hat zu.wav"), "Hat zu", None).unwrap(), 42);
    assert_eq!(s.kit_klang_importieren(&drums, &quelle.join("Hat offen.wav"), "Hat offen", Some(46)).unwrap(), 46);
    let (a, b) = {
        let p = &mut s.projekt;
        let kit = p.spuren[0].drumkit.as_mut().unwrap();
        kit.klang_mut(36).unwrap().halbtoene = -2.0;
        kit.klang_mut(42).unwrap().pan = -0.3;
        kit.klang_mut(46).unwrap().lautstaerke_db = -4.0;
        assert_eq!(kit.klang(46).unwrap().choke, 1);
        let kit = kit.clone();
        let mut m = Muster::neu("Beat A");
        m.zeilen_aus_kit(&kit);
        m.swing = 0.35;
        for nr in [0, 4, 7, 8, 12] {
            m.zeilen[0].setzen(nr, Some(if nr == 7 { 60 } else { 120 }));
        }
        for nr in [2, 3, 6, 10, 14, 15] {
            m.zeilen[1].setzen(nr, Some(90));
        }
        m.zeilen[2].setzen(6, Some(100));
        m.zeilen[2].setzen(14, Some(100));
        let a = m.id.clone();
        p.muster_setzen(m);
        let mut f = Muster::neu("Fill");
        f.zeilen_aus_kit(&kit);
        f.schritt = Schrittweite::SechzehntelTriole;
        f.laenge = 24;
        f.zeilen[0].fuellen(3, 24);
        f.zeilen[1].fuellen(2, 24);
        f.zeilen[2].stumm = true;
        f.zeilen[2].fuellen(8, 24);
        let b = f.id.clone();
        p.muster_setzen(f);
        p.muster_clip_anlegen(0, &a, 0.0, 8.0).unwrap();
        p.muster_clip_anlegen(0, &b, 8.0, 4.0).unwrap();
        let c = p.muster_clip_anlegen(0, &a, 12.0, 5.0).unwrap();
        p.spuren[0].clips.iter_mut().find(|x| x.id == c).unwrap().schleife = Some(Schleife { laenge: 4.0, versatz: 1.5 });
        p.muster_clips_abgleichen();
        (a, b)
    };
    assert_eq!(s.speichern(Some("Beat steht")).unwrap(), Some(1));
    let vorher = s.projekt.clone();
    let datei = std::fs::read_to_string(s.speicher().projektdatei()).unwrap();
    assert!(datei.contains("\"art\": \"muster\"") && datei.contains("\"drumkit\""));
    let erst = exportieren(&s, &tmp.path().join("vorher.wav"));
    assert!(erst.iter().any(|x| x.abs() > 0.05), "es klingt etwas");
    // die Samples des Kits liegen im Projekt, nicht mehr dort, wo sie herkamen
    let verweise: Vec<SampleVerweis> = s.projekt.samples().map(|(_, v)| v.clone()).collect();
    assert_eq!(verweise.len(), 3);
    for v in &verweise {
        assert!(s.sample_pfad(v).starts_with(&ordner), "{}", s.sample_pfad(v).display());
    }
    std::fs::remove_dir_all(&quelle).unwrap();
    drop(s);

    // Neustart
    let s = Sitzung::oeffnen(&ordner).unwrap();
    assert_eq!(s.projekt, vorher, "Projekt nach dem Neu-Öffnen");
    assert_eq!(s.projekt.als_json(), datei, "Datei bytegleich");
    assert!(!s.ungespeichert());
    assert_eq!(s.projekt.muster.iter().map(|m| m.id.clone()).collect::<Vec<_>>(), vec![a, b]);
    for v in &verweise {
        assert!(s.sample_pfad(v).is_file(), "Sample des Drum-Kits fehlt nach dem Neu-Öffnen: {}", v.datei);
    }
    let danach = exportieren(&s, &tmp.path().join("danach.wav"));
    assert_eq!(danach.len(), erst.len());
    let ungleich = (0..erst.len()).find(|&i| erst[i] != danach[i]);
    assert_eq!(ungleich, None, "Export nach dem Neu-Öffnen weicht ab");
    // Wiedergabe (derselbe Kern wie im Echtbetrieb, offline) nach dem Neu-Öffnen = Export von vorher
    let mut ps = Pruefstand::mit(SR, s.sample_quelle(), osynth_engine::PruefOptionen { metronom: false, ..Default::default() });
    ps.projekt(&s.projekt);
    ps.warten(std::time::Duration::from_secs(30)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let [l, r] = ps.rendern(erst.len() / 2, 256);
    let ungleich = (0..l.len()).find(|&i| erst[2 * i] != l[i] || erst[2 * i + 1] != r[i]);
    assert_eq!(ungleich, None, "Wiedergabe nach dem Neu-Öffnen weicht vom Export ab");
}

/// Ein Projekt ohne Muster und ohne Drum-Kit wird geschrieben wie vor OSY-26: keine neuen
/// Felder in der Datei, und Öffnen plus Sichern ändert nichts.
#[test]
fn projekt_ohne_muster_bleibt_wie_es_war() {
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("Alt");
    let mut s = Sitzung::neu(&ordner, "Alt").unwrap();
    let noten = vec![Note { tonhoehe: 48, start: 0.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false }];
    s.projekt.spur_hinzufuegen("Bass", SpurArt::Midi).clip_hinzufuegen("Bass", 0.0, 4.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
    s.projekt.spur_hinzufuegen("Audio", SpurArt::Audio);
    s.speichern(None).unwrap();
    let datei = std::fs::read_to_string(s.speicher().projektdatei()).unwrap();
    assert!(!datei.contains("muster") && !datei.contains("drumkit") && !datei.contains("\"schleife\""), "{datei}");
    drop(s);
    let mut s = Sitzung::oeffnen(&ordner).unwrap();
    // ein Bild der Oberfläche gleicht die Muster-Clips ab: ohne Muster ändert das nichts
    assert!(!s.projekt.muster_clips_abgleichen());
    assert_eq!(s.projekt.als_json(), datei);
    assert_eq!(s.speichern(None).unwrap(), None, "nichts geändert, keine neue Version");
}
