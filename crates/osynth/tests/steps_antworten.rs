//! Stevens Antworten vom 1.12.2026 zum Step-Sequencer (OSY-26, Auftrag 0282), durch die echte
//! App mit simulierter Maus und Tastatur. Engine ohne Audio-Gerät, nie hörbar; was klingt, steht
//! im Mitschnitt des Masters und wird dort gemessen.
//!
//! * st-m-02: Der Stift zeichnet immer MIDI-Clips. Muster kommen aus der Leiste „Steps“ oder
//!   über das Rechtsklick-Menü der Spurfläche („Leeres Muster hier anlegen“).
//! * st-m-04: Stop schneidet die Drums nicht ab, eine lange 808 klingt aus.
//! * st-m-05: Klick auf den Zeilennamen spielt die Zeile als Note über die Spur (Fader, Pan).
//! * st-m-07: Ein Sample auf einer vorhandenen Zeile ersetzt deren Klang.
//! * st-o-03: Ein Muster lässt sich nur löschen, wenn kein Clip es benutzt.
//! * st-o-04: „Eigenständig machen“ nennt die Kopie „Beat A (Kopie)“.
mod pruefhilfe;
use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use osynth::aktion::Ziehgut;
use osynth::bearbeiten as b;
use osynth::steps::{self, MENUE_LEERES_MUSTER};
use osynth_modell::*;
use pruefhilfe::*;
use std::path::{Path, PathBuf};

fn lesen(pfad: &Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(|s| s.unwrap()).collect()
}

fn werkzeug(pr: &mut Pr, name: &str) {
    pr.klick_auf("Linksklick-Werkzeug");
    pr.klick_auf(name);
}

/// Spur „Drums“ mit Drum-Kit, einem Klang je Datei (Name, Ton) und einem Muster-Clip über einen
/// Takt ab Schlag 0; der Step-Sequencer ist offen. Liefert (Clip, Muster).
fn drums(pr: &mut Pr, klaenge: &[(&Path, &str, u8)]) -> (String, String) {
    let (clip, muster) = {
        let s = pr.h.state_mut().sitzung_mut();
        let i = steps::drum_spur_anlegen(&mut s.projekt);
        let id = s.projekt.spuren[i].id.clone();
        for (datei, name, ton) in klaenge {
            s.kit_klang_importieren(&id, datei, name, Some(*ton)).unwrap();
        }
        let mid = steps::leeres_muster(&mut s.projekt, i).unwrap();
        let takt = s.projekt.taktart.schlaege_pro_takt();
        (s.projekt.muster_clip_anlegen(i, &mid, 0.0, takt).unwrap(), mid)
    };
    pr.schritte(3);
    pr.h.state_mut().editor_oeffnen(&clip);
    pr.schritte(4);
    (clip, muster)
}

/// Zusammenhängende Stücke mit Ton im Mitschnitt (Stereo verschachtelt): (erstes, letztes
/// Sample), getrennt durch mindestens 0,1 s Stille.
fn stuecke(mit: &[f32]) -> Vec<(usize, usize)> {
    let mut v: Vec<(usize, usize)> = Vec::new();
    for (i, c) in mit.chunks(2).enumerate() {
        if c[0].abs() < 1e-6 && c[1].abs() < 1e-6 {
            continue;
        }
        match v.last_mut() {
            Some((_, e)) if i - *e < SR as usize / 10 => *e = i,
            _ => v.push((i, i)),
        }
    }
    v
}

/// Spitze links und rechts im Stück `s`.
fn spitzen(mit: &[f32], s: (usize, usize)) -> (f32, f32) {
    mit[2 * s.0..2 * (s.1 + 1)].chunks(2).fold((0f32, 0f32), |(l, r), c| (l.max(c[0].abs()), r.max(c[1].abs())))
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

// ---------------------------------------------------------------------------------------
// st-m-02
// ---------------------------------------------------------------------------------------

#[test]
fn st_m_02_stift_zeichnet_midi_und_muster_kommen_ueber_rechtsklick() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten(tmp.path());
    pr.spur("Spur mit Drum-Kit");
    pr.spur("MIDI-Spur");
    pr.spur("Audiospur");
    assert_eq!(pr.projekt().spuren.iter().map(|s| (s.art, s.drumkit.is_some())).collect::<Vec<_>>(), vec![(SpurArt::Midi, true), (SpurArt::Midi, false), (SpurArt::Audio, false)]);

    // Stift auf der Spur mit Drum-Kit: ziehen und klicken ergeben MIDI-Clips, kein Muster
    werkzeug(&mut pr, "Stift");
    let (a, e) = (pr.in_spur(0, 0.05), pr.in_spur(0, 7.95));
    pr.ziehen(a, e);
    let ziel = pr.in_spur(0, 9.0);
    pr.klick(ziel);
    {
        let p = pr.projekt();
        let clips: Vec<_> = p.spuren[0].clips.iter().map(|c| (matches!(c.inhalt, ClipInhalt::Midi(_)), c.position, c.laenge)).collect();
        assert_eq!(clips, vec![(true, 0.0, 8.0), (true, 8.0, 4.0)], "der Stift zeichnet auch auf der Drum-Kit-Spur MIDI-Clips");
        assert!(p.muster.is_empty(), "kein Muster entstanden");
    }
    // auch mit offener Leiste „Steps“ auf einer gewöhnlichen MIDI-Spur: MIDI-Clip, kein Kit
    pr.klick_auf("Steps");
    assert_eq!(pr.app().leiste().offen, Some(osynth::leiste::Liste::Steps));
    let (a, e) = (pr.in_spur(1, 0.05), pr.in_spur(1, 3.95));
    pr.ziehen(a, e);
    {
        let p = pr.projekt();
        assert!(matches!(p.spuren[1].clips[0].inhalt, ClipInhalt::Midi(_)), "Leiste „Steps“ offen: trotzdem ein MIDI-Clip");
        assert!(p.spuren[1].drumkit.is_none() && p.muster.is_empty());
    }
    pr.klick_auf("Steps");

    // Rechtsklick in die leere Spurfläche: „Leeres Muster hier anlegen“, an der gerasterten
    // Klickstelle (Raster 1/16), ein Takt lang wie ein neuer Clip des Stifts
    werkzeug(&mut pr, "Zeiger");
    let ziel = pr.in_spur(0, 13.3);
    pr.rechtsklick(ziel);
    assert!(pr.gibt_es("Audiodatei importieren …"), "Menü der leeren Spurfläche");
    pr.klick_auf(MENUE_LEERES_MUSTER);
    let clip = {
        let p = pr.projekt();
        assert_eq!(p.muster.len(), 1, "ein Muster angelegt");
        let c = p.spuren[0].clips.last().unwrap();
        assert!(matches!(&c.inhalt, ClipInhalt::Muster(mc) if mc.muster == p.muster[0].id));
        assert_eq!((c.name.as_str(), c.position, c.laenge), ("Muster 1", 13.25, 4.0));
        assert_eq!(p.muster[0].steps(), 16, "ein Takt");
        assert_eq!(pr.app().auswahl().clips, vec![c.id.clone()], "der neue Clip ist gewählt");
        c.id.clone()
    };
    // ein Schritt im Verlauf
    pr.taste(Key::Z, STRG);
    assert!(pr.projekt().muster.is_empty() && pr.projekt().spuren[0].clips.len() == 2, "Strg+Z nimmt Clip und Muster zurück");
    pr.taste(Key::Z, STRG_UMSCHALT);
    assert!(b::clip(pr.projekt(), &clip).is_some() && pr.projekt().muster.len() == 1);

    // gewöhnliche MIDI-Spur: ebenso, die Spur ohne Instrument bekommt dabei das Drum-Kit
    let ziel = pr.in_spur(1, 8.0);
    pr.rechtsklick(ziel);
    pr.klick_auf(MENUE_LEERES_MUSTER);
    {
        let p = pr.projekt();
        assert_eq!(p.muster.len(), 2);
        assert!(matches!(p.spuren[1].clips.last().unwrap().inhalt, ClipInhalt::Muster(_)));
        assert!(p.spuren[1].drumkit.is_some(), "Spur ohne Instrument bekommt das Drum-Kit");
    }
    // Audiospur: der Eintrag steht da, ist aber gesperrt
    let ziel = pr.in_spur(2, 4.0);
    pr.rechtsklick(ziel);
    assert!(pr.gibt_es(MENUE_LEERES_MUSTER));
    pr.klick_auf(MENUE_LEERES_MUSTER);
    {
        let p = pr.projekt();
        assert!(p.spuren[2].clips.is_empty() && p.muster.len() == 2, "auf einer Audiospur entsteht kein Muster");
    }
    pr.taste(Key::Escape, Modifiers::NONE);
    // auf einem Clip gibt es den Eintrag nicht (dort steht das Clip-Menü)
    let ziel = pr.in_spur(0, 2.0);
    pr.rechtsklick(ziel);
    assert!(pr.gibt_es("Im Editor öffnen") && !pr.gibt_es(MENUE_LEERES_MUSTER));
}

// ---------------------------------------------------------------------------------------
// st-m-04
// ---------------------------------------------------------------------------------------

#[test]
fn st_m_04_stop_laesst_die_808_ausklingen() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten(tmp.path());
    // „808“: 55 Hz, 2 s lang, Spitze 0,5
    let datei = tmp.path().join("808.wav");
    wav_sinus(&datei, 55.0, 0.5, 2.0);
    let (_, muster) = drums(&mut pr, &[(&datei, "808", 36)]);
    let spur = pr.projekt().spuren[0].id.clone();
    pr.h.state_mut().einstellen(|p, _, _| {
        p.metronom.an = false;
        p.muster_mut(&muster).unwrap().zeilen[0].setzen(0, Some(127));
    });
    pr.warten(0.5);

    // abspielen, nach einer halben Sekunde stoppen
    pr.taste(Key::Enter, Modifiers::NONE);
    pr.taste(Key::Space, Modifiers::NONE);
    pr.bis(5.0, "Wiedergabe", |a| a.status().spielt);
    pr.warten(0.5);
    pr.taste(Key::Space, Modifiers::NONE);
    pr.bis(5.0, "Stop", |a| !a.status().spielt);
    // eine halbe Sekunde nach dem Stop klingt die Spur noch (früher: nach 12 ms still)
    pr.warten(0.5);
    let pegel = |a: &osynth::app::App| a.status().pegel.iter().find(|(id, _)| id == &spur).map(|(_, p)| p.spitze[0]).unwrap_or(0.0);
    assert!(!pr.app().status().spielt, "der Transport steht");
    assert!(pegel(pr.app()) > 0.2, "die 808 klingt nach dem Stop weiter: Spitze {}", pegel(pr.app()));
    // … und läuft zu Ende, danach ist die Spur still
    pr.warten(2.0);
    assert!(pegel(pr.app()) < 1e-4, "am Ende des Samples ist Schluss: {}", pegel(pr.app()));

    // im Mitschnitt des Masters: ein Stück von 2 s (das ganze Sample), ohne Knacken
    let wurzel = pr.beenden();
    let mit = lesen(&wurzel.join("mitschnitt.wav"));
    let s = stuecke(&mit);
    assert_eq!(s.len(), 1, "ein Anschlag: {s:?}");
    let laenge = (s[0].1 - s[0].0) as f64 / SR as f64;
    assert!((laenge - 2.0).abs() < 0.02, "die 808 klingt 2 s (das ganze Sample), nicht nur bis zum Stop: {laenge} s");
    // Pegel: 0,5 durch den Kopfhörer-Deckel (−12 dB); größter Sprung = Steigung des Sinus
    let (l, r) = spitzen(&mit, s[0]);
    assert!((db(l) - db(0.5) + 12.0).abs() < 0.2 && l == r, "Spitze {} dBFS", db(l));
    let steigung = l * (std::f32::consts::TAU * 55.0 / SR as f32);
    let sprung = (s[0].0 + 1..=s[0].1).map(|i| (mit[2 * i] - mit[2 * i - 2]).abs()).fold(0f32, f32::max);
    assert!(sprung < steigung * 1.2, "nichts abgeschnitten, kein Knacken: Sprung {sprung}, Sinus {steigung}");
}

// ---------------------------------------------------------------------------------------
// st-m-05
// ---------------------------------------------------------------------------------------

#[test]
fn st_m_05_zeilenname_spielt_ueber_die_spur() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten(tmp.path());
    // Klang: 1 kHz, 0,4 s, Spitze 0,5 (Stereo)
    let datei = tmp.path().join("Ton.wav");
    wav_sinus(&datei, 1000.0, 0.5, 0.4);
    drums(&mut pr, &[(&datei, "Ton", 36)]);
    let spur = pr.projekt().spuren[0].id.clone();
    pr.warten(0.5);
    let name = pr.app().steps().lage().name_rect(0).center();
    let pegel = |a: &osynth::app::App| a.status().pegel.iter().find(|(id, _)| id == &spur).map(|(_, p)| p.spitze).unwrap_or_default();

    // 1. Fader 0 dB, Mitte: Klick auf den Namen wählt die Zeile und spielt sie über die Spur
    pr.hin(name);
    pr.maus(name, eframe::egui::PointerButton::Primary, true, Modifiers::NONE);
    pr.maus(name, eframe::egui::PointerButton::Primary, false, Modifiers::NONE);
    assert_eq!(pr.app().steps().zeile, Some(pr.projekt().muster[0].zeilen[0].id.clone()), "Zeile gewählt");
    assert_eq!(pr.app().steps().angespielt(), Some((spur.as_str(), 36)), "die Note der Zeile klingt auf der Spur");
    let mut spitze = [0f32; 2];
    let mut vorhoeren = false;
    let ende = std::time::Instant::now() + std::time::Duration::from_secs_f64(0.9);
    while std::time::Instant::now() < ende {
        pr.h.step();
        let p = pegel(pr.app());
        spitze = [spitze[0].max(p[0]), spitze[1].max(p[1])];
        vorhoeren |= pr.app().status().vorhoeren.is_some();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(spitze[0] > 0.2 && spitze[1] > 0.2, "die Spur zeigt Pegel: {spitze:?}");
    assert!(!vorhoeren, "nichts läuft über das Vorhören");
    assert_eq!(pr.app().steps().angespielt(), None, "Note-Aus ist geschickt (ein Step lang)");
    assert!(!pr.app().status().spielt, "der Transport bleibt stehen");

    // 2. Fader der Spur −12 dB
    pr.h.state_mut().einstellen(|p, _, _| p.spuren[0].kanal.lautstaerke_db = -12.0);
    pr.warten(0.4);
    pr.klick(name);
    pr.warten(0.9);
    // 3. Fader wieder 0 dB, Pan der Spur ganz links
    pr.h.state_mut().einstellen(|p, _, _| {
        p.spuren[0].kanal.lautstaerke_db = 0.0;
        p.spuren[0].kanal.pan = -1.0;
    });
    pr.warten(0.4);
    pr.klick(name);
    pr.warten(0.9);
    // 4. Pan Mitte, Klang im Kit −6 dB (Regler der Zeile)
    pr.h.state_mut().einstellen(|p, _, _| {
        p.spuren[0].kanal.pan = 0.0;
        p.spuren[0].drumkit.as_mut().unwrap().klang_mut(36).unwrap().lautstaerke_db = -6.0;
    });
    pr.warten(0.4);
    pr.klick(name);
    pr.warten(0.9);

    // Mitschnitt des Masters: vier Stücke von je 0,4 s
    let wurzel = pr.beenden();
    let mit = lesen(&wurzel.join("mitschnitt.wav"));
    let s = stuecke(&mit);
    assert_eq!(s.len(), 4, "vier Klicks, vier Klänge: {s:?}");
    for x in &s {
        let laenge = (x.1 - x.0) as f64 / SR as f64;
        assert!((laenge - 0.4).abs() < 0.01, "jeder Klang spielt sein Sample aus (0,4 s): {laenge}");
    }
    // 1: Spitze 0,5 · (100/127)² (Anschlag eines neuen Steps) · Kopfhörer-Deckel −12 dB, beide Seiten
    let soll = db(0.5 * (100.0f32 / 127.0).powi(2)) - 12.0;
    let (l1, r1) = spitzen(&mit, s[0]);
    assert!((db(l1) - soll).abs() < 0.2 && (db(r1) - soll).abs() < 0.2, "volle Spurlautstärke unter dem Kopfhörer-Deckel: {} / {} dBFS, soll {soll}", db(l1), db(r1));
    // 2: Fader −12 dB → 12 dB weniger
    let (l2, r2) = spitzen(&mit, s[1]);
    assert!((db(l2) - db(l1) + 12.0).abs() < 0.2 && (db(r2) - db(r1) + 12.0).abs() < 0.2, "Fader −12 dB: {} dB", db(l2) - db(l1));
    // 3: Pan links → rechts still, links da
    let (l3, r3) = spitzen(&mit, s[2]);
    assert!(r3 < 1e-5, "Pan links: rechts still ({r3})");
    assert!(l3 > 0.5 * l1, "links klingt es: {l3}");
    // 4: Klang −6 dB
    let (l4, _) = spitzen(&mit, s[3]);
    assert!((db(l4) - db(l1) + 6.0).abs() < 0.2, "Lautstärke des Klangs −6 dB: {} dB", db(l4) - db(l1));
}

// ---------------------------------------------------------------------------------------
// st-m-07
// ---------------------------------------------------------------------------------------

#[test]
fn st_m_07_sample_auf_zeile_ersetzt_den_klang() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten(tmp.path());
    let datei = |name: &str, hz: f64| -> PathBuf {
        let p = tmp.path().join(name);
        wav_sinus(&p, hz, 0.4, 0.2);
        p
    };
    let (kick, snare) = (datei("Kick.wav", 60.0), datei("Snare.wav", 200.0));
    let (clip, muster) = drums(&mut pr, &[(&kick, "Kick", 36), (&snare, "Snare", 38)]);
    // Werte des Klangs und der Zeile, die bleiben müssen; ein zweites Muster auf derselben Spur
    pr.h.state_mut().einstellen(|p, _, _| {
        let k = p.spuren[0].drumkit.as_mut().unwrap().klang_mut(36).unwrap();
        (k.lautstaerke_db, k.pan, k.halbtoene, k.choke) = (-6.5, 0.3, 2.0, 3);
        let m = p.muster_mut(&muster).unwrap();
        for nr in [0, 4, 8, 12] {
            m.zeilen[0].setzen(nr, Some(90));
        }
        m.zeilen[0].stumm = true;
        let zweites = steps::leeres_muster(p, 0).unwrap();
        p.muster_clip_anlegen(0, &zweites, 8.0, 4.0).unwrap();
    });
    pr.schritte(3);
    let (alt_sample, alt_id) = {
        let k = pr.projekt().spuren[0].drumkit.as_ref().unwrap().klang(36).unwrap();
        (k.sample.clone(), k.id.clone())
    };
    let zeile0 = pr.projekt().muster(&muster).unwrap().zeilen[0].id.clone();
    let zeile1 = pr.projekt().muster(&muster).unwrap().zeilen[1].id.clone();
    let lage = pr.app().steps().lage();
    let (auf_name, auf_steps) = (lage.name_rect(0).center(), lage.step_rect(0, 9).center());
    let leer = lage.plus_rect().center() + vec2(200.0, 60.0);

    // die Ablage weiß, was an welcher Stelle passiert: Zeile = ersetzen, leerer Bereich = neue Zeile
    assert_eq!(pr.app().steps().ablage_bei(auf_name), Some((clip.clone(), Some(zeile0.clone()))));
    assert_eq!(pr.app().steps().ablage_bei(auf_steps), Some((clip.clone(), Some(zeile0.clone()))), "die ganze Zeile zählt, auch über den Steps");
    assert_eq!(pr.app().steps().ablage_bei(lage.name_rect(1).center()), Some((clip.clone(), Some(zeile1.clone()))));
    assert_eq!(pr.app().steps().ablage_bei(leer), Some((clip.clone(), None)));
    assert_eq!(pr.app().steps().ablage_bei(lage.plus_rect().center()), Some((clip.clone(), None)), "„+ Zeile“ ist keine Zeile");

    // 1. Sample (wie aus der Leiste „Samples“) auf die Zeile „Kick“: ihr Klang wird ersetzt
    let neu = datei("Kick Tief.wav", 45.0);
    pr.ablegen(Ziehgut::Datei(neu.clone()), auf_steps);
    {
        let p = pr.projekt();
        let kit = p.spuren[0].drumkit.as_ref().unwrap();
        assert_eq!(kit.klaenge.len(), 2, "kein neuer Klang");
        let k = kit.klang(36).unwrap();
        assert_eq!(k.sample.datei, "Kick Tief.wav");
        assert_ne!(k.sample.inhalt, alt_sample.inhalt, "das Sample ist ersetzt");
        assert!(pr.app().sitzung().sample_pfad(&k.sample).is_file(), "das Projekt hat seine Kopie");
        assert_eq!(k.id, alt_id, "derselbe Klang");
        assert_eq!((k.lautstaerke_db, k.pan, k.halbtoene, k.choke), (-6.5, 0.3, 2.0, 3), "Lautstärke, Pan, Tonhöhe, Choke bleiben");
        assert_eq!(k.name, "Kick Tief", "der Name folgt dem neuen Sample (er kam vom alten)");
        let m = p.muster(&muster).unwrap();
        assert_eq!(m.zeilen.len(), 2, "keine neue Zeile");
        let z = &m.zeilen[0];
        assert_eq!((z.id.as_str(), z.name.as_str(), z.ton, z.stumm), (zeile0.as_str(), "Kick Tief", 36, true));
        assert_eq!(z.steps.iter().map(|s| (s.nr, s.anschlag)).collect::<Vec<_>>(), vec![(0, 90), (4, 90), (8, 90), (12, 90)], "Steps bleiben");
        assert_eq!(pr.app().steps().zeile.as_deref(), Some(zeile0.as_str()), "die Zeile ist gewählt");
        // der Klang gehört dem Kit: Das zweite Muster der Spur spielt ihn auch
        assert_eq!(p.muster[1].zeilen.iter().map(|z| z.ton).collect::<Vec<_>>(), vec![36, 38]);
    }
    // ein Schritt im Verlauf
    pr.taste(Key::Z, STRG);
    {
        let k = pr.projekt().spuren[0].drumkit.as_ref().unwrap().klang(36).unwrap();
        assert_eq!((k.sample.clone(), k.name.as_str()), (alt_sample.clone(), "Kick"), "Strg+Z holt Sample und Name zurück");
    }
    pr.taste(Key::Z, STRG_UMSCHALT);
    assert_eq!(pr.projekt().spuren[0].drumkit.as_ref().unwrap().klang(36).unwrap().name, "Kick Tief");

    // 2. von Hand umbenannte Zeile: der Name bleibt, wenn das Sample ersetzt wird
    let name = pr.app().steps().lage().name_rect(1).center();
    pr.doppelklick(name);
    pr.h.event(eframe::egui::Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: STRG });
    pr.h.step();
    pr.h.event(eframe::egui::Event::Text("Meine Snare".into()));
    pr.h.step();
    pr.taste(Key::Enter, Modifiers::NONE);
    assert_eq!(pr.projekt().spuren[0].drumkit.as_ref().unwrap().klang(38).unwrap().name, "Meine Snare");
    // Datei von außen (wie aus Dolphin) auf die Zeile
    let clap = datei("Clap 909.wav", 900.0);
    let auf_zeile1 = pr.app().steps().lage().step_rect(1, 3).center();
    pr.h.state_mut().extern_ablegen(vec![clap], auf_zeile1);
    pr.schritte(3);
    {
        let p = pr.projekt();
        let k = p.spuren[0].drumkit.as_ref().unwrap().klang(38).unwrap();
        assert_eq!((k.sample.datei.as_str(), k.name.as_str()), ("Clap 909.wav", "Meine Snare"), "Sample ersetzt, eigener Name bleibt");
        assert_eq!(p.muster(&muster).unwrap().zeilen[1].name, "Meine Snare");
        assert_eq!(p.spuren[0].drumkit.as_ref().unwrap().klaenge.len(), 2);
        assert_eq!(p.spuren.len(), 1, "keine Audiospur");
    }

    // 3. im leeren Bereich unter den Zeilen: weiter eine neue Zeile
    let hat = datei("Hat zu.wav", 5000.0);
    let leer = pr.app().steps().lage().plus_rect().center() + vec2(200.0, 60.0);
    pr.ablegen(Ziehgut::Datei(hat), leer);
    {
        let p = pr.projekt();
        let kit = p.spuren[0].drumkit.as_ref().unwrap();
        assert_eq!(kit.klaenge.iter().map(|k| (k.name.as_str(), k.ton)).collect::<Vec<_>>(), vec![("Kick Tief", 36), ("Meine Snare", 38), ("Hat zu", 42)]);
        assert_eq!(p.muster(&muster).unwrap().zeilen.len(), 3, "neue Zeile");
    }
    // 4. Sample, das schon im Projekt liegt (Leiste „Samples“ → Projekt), auf eine Zeile
    let auf_hat = pr.app().steps().lage().name_rect(2).center();
    pr.ablegen(Ziehgut::Sample(alt_sample.clone()), auf_hat);
    {
        let k = pr.projekt().spuren[0].drumkit.as_ref().unwrap().klang(42).unwrap();
        assert_eq!((k.sample.clone(), k.name.as_str(), k.choke), (alt_sample.clone(), "Kick", 1), "ersetzt; die Choke-Gruppe der Hat bleibt");
        assert_eq!(pr.projekt().muster(&muster).unwrap().zeilen.len(), 3);
    }
}

// ---------------------------------------------------------------------------------------
// st-o-03 und st-o-04
// ---------------------------------------------------------------------------------------

#[test]
fn st_o_03_muster_loeschen_nur_ohne_clips() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten(tmp.path());
    pr.spur("Spur mit Drum-Kit");
    pr.klick_auf("Steps");
    pr.klick_auf("+ Leeres Muster");
    let mid = pr.projekt().muster[0].id.clone();
    let zeile = |pr: &Pr| pr.app().leiste().steps.zeile_lage(Some(&mid)).expect("Muster in der Liste").center();
    // drei Clips desselben Musters
    for schlag in [0.0, 4.0, 8.0] {
        let (von, ziel) = (zeile(&pr), pr.in_spur(0, schlag) + vec2(2.0, 0.0));
        pr.ziehen(von, ziel);
    }
    assert_eq!(pr.projekt().muster_clips(&mid), 3);
    assert_eq!(steps::loesch_sperre(pr.projekt(), &mid).as_deref(), Some("Wird von 3 Clips benutzt"));

    // Rechtsklick auf das Muster: „Löschen“ steht da, ist aber gesperrt
    let z = zeile(&pr);
    pr.rechtsklick(z);
    assert!(pr.gibt_es("Umbenennen") && pr.gibt_es("Duplizieren"));
    pr.h.step();
    let gesperrt = pr.h.query_all_by_label("Löschen").any(|n| n.accesskit_node().is_disabled());
    assert!(gesperrt, "„Löschen“ ist gesperrt, solange Clips das Muster benutzen");
    pr.klick_auf("Löschen");
    {
        let p = pr.projekt();
        assert!(p.muster(&mid).is_some(), "das Muster bleibt");
        assert_eq!(p.spuren[0].clips.len(), 3, "und seine Clips auch");
    }
    pr.taste(Key::Escape, Modifiers::NONE);
    let neben = pr.in_spur(0, 20.0);
    pr.klick(neben);

    // zwei Clips löschen: noch gesperrt („einem Clip“)
    for schlag in [5.0, 9.0] {
        let c = pr.in_spur(0, schlag);
        pr.klick(c);
        pr.taste(Key::Delete, Modifiers::NONE);
    }
    assert_eq!(steps::loesch_sperre(pr.projekt(), &mid).as_deref(), Some("Wird von einem Clip benutzt"));
    let z = zeile(&pr);
    pr.rechtsklick(z);
    pr.klick_auf("Löschen");
    assert!(pr.projekt().muster(&mid).is_some());
    pr.taste(Key::Escape, Modifiers::NONE);
    pr.klick(neben);
    // den letzten Clip löschen: jetzt ist der Eintrag frei
    let c = pr.in_spur(0, 1.0);
    pr.klick(c);
    pr.taste(Key::Delete, Modifiers::NONE);
    assert_eq!(pr.projekt().muster_clips(&mid), 0);
    assert_eq!(steps::loesch_sperre(pr.projekt(), &mid), None);
    let z = zeile(&pr);
    pr.rechtsklick(z);
    pr.h.step();
    assert!(pr.h.query_all_by_label("Löschen").all(|n| !n.accesskit_node().is_disabled()), "ohne Clips ist „Löschen“ frei");
    pr.klick_auf("Löschen");
    assert!(pr.projekt().muster.is_empty(), "das Muster ist gelöscht");
    // Strg+Z holt es zurück
    pr.taste(Key::Z, STRG);
    assert!(pr.projekt().muster(&mid).is_some());
}

#[test]
fn st_o_04_eigenstaendige_muster_heissen_kopie() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten(tmp.path());
    pr.spur("Spur mit Drum-Kit");
    // Muster „Beat A“ mit drei Clips
    let (mid, clips) = {
        let p = &mut pr.h.state_mut().sitzung_mut().projekt;
        let mid = steps::leeres_muster(p, 0).unwrap();
        steps::muster_umbenennen(p, &mid, "Beat A");
        let clips: Vec<String> = [0.0, 4.0, 8.0].into_iter().map(|s| p.muster_clip_anlegen(0, &mid, s, 4.0).unwrap()).collect();
        (mid, clips)
    };
    pr.schritte(4);
    let muster_von = |pr: &Pr, clip: &str| -> (String, String) {
        let p = pr.projekt();
        let c = b::clip(p, clip).unwrap();
        (p.muster_von(c).unwrap().name.clone(), c.name.clone())
    };
    // Rechtsklick auf den zweiten Clip → „Eigenständig machen“
    let c = pr.in_spur(0, 5.0);
    pr.rechtsklick(c);
    pr.klick_auf("Eigenständig machen");
    assert_eq!(muster_von(&pr, &clips[1]), ("Beat A (Kopie)".to_string(), "Beat A (Kopie)".to_string()), "wie bei duplizierten Spuren; der Clip heißt mit");
    assert_eq!(pr.projekt().muster.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), vec!["Beat A", "Beat A (Kopie)"], "die Kopie steht hinter dem Original");
    // der dritte Clip: den Namen gibt es schon → „(Kopie 2)“
    let c = pr.in_spur(0, 9.0);
    pr.rechtsklick(c);
    pr.klick_auf("Eigenständig machen");
    assert_eq!(muster_von(&pr, &clips[2]).0, "Beat A (Kopie 2)");
    assert_eq!(muster_von(&pr, &clips[0]).0, "Beat A", "das Original behält seinen Namen");
    // aus einer Kopie wird keine Kopie der Kopie: zweiter Clip der Kopie, eigenständig → „(Kopie 3)“
    let kopie = pr.projekt().muster.iter().find(|m| m.name == "Beat A (Kopie)").unwrap().id.clone();
    let vierter = {
        let p = &mut pr.h.state_mut().sitzung_mut().projekt;
        p.muster_clip_anlegen(0, &kopie, 12.0, 4.0).unwrap()
    };
    pr.schritte(4);
    let c = pr.in_spur(0, 13.0);
    pr.rechtsklick(c);
    pr.klick_auf("Eigenständig machen");
    assert_eq!(muster_von(&pr, &vierter).0, "Beat A (Kopie 3)");
    // „Duplizieren“ in der Leiste „Steps“ folgt derselben Regel
    pr.klick_auf("Steps");
    let z = pr.app().leiste().steps.zeile_lage(Some(&mid)).expect("Beat A in der Liste").center();
    pr.rechtsklick(z);
    pr.klick_auf("Duplizieren");
    let namen: Vec<String> = pr.projekt().muster.iter().map(|m| m.name.clone()).collect();
    assert!(namen.contains(&"Beat A (Kopie 4)".to_string()), "{namen:?}");
    assert_eq!(namen.len(), 5);
}
