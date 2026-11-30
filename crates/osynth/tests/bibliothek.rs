//! Bibliothek und Vorhören in der echten App mit simulierter Maus (OSY-5, OSY-19, OSY-20):
//! Ziehen in Ordner (kopieren, verschieben), Ziehen von außen auf eine Spur legt eine Kopie in
//! „Ablage“, Ablegen von außen auf einen Ordner, Vorhören an/aus, Länge von FLAC-Samples.
//! Bibliothek nur in Temp-Ordnern, Engine ohne Audio-Gerät (nie hörbar).
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::bibliothek::Bibliothek;
use osynth::{testaudio, theme};
use osynth_modell::ClipInhalt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn schritte(h: &mut Harness<App>, s: f64) {
    let ende = Instant::now() + Duration::from_secs_f64(s);
    while Instant::now() < ende {
        h.step();
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn druecken(h: &mut Harness<App>, pos: Pos2, an: bool) {
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: an, modifiers: Modifiers::NONE });
    h.step();
}

fn klick(h: &mut Harness<App>, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.step();
    druecken(h, pos, true);
    druecken(h, pos, false);
    h.event(Event::PointerMoved(pos2(1900.0, 1070.0)));
    h.run_steps(2);
}

fn ziehen(h: &mut Harness<App>, von: Pos2, nach: Pos2) {
    h.event(Event::PointerMoved(von));
    h.step();
    druecken(h, von, true);
    for i in 1..=10 {
        h.event(Event::PointerMoved(von + (nach - von) * (i as f32 / 10.0)));
        h.step();
    }
    druecken(h, nach, false);
    h.event(Event::PointerMoved(pos2(1900.0, 1070.0)));
    h.run_steps(3);
}

fn mitte(h: &mut Harness<App>, name: &str) -> Pos2 {
    h.step();
    h.query_all_by_label(name).last().map(|n| n.rect().center()).unwrap_or_else(|| panic!("„{name}“ fehlt in der Leiste"))
}

/// Mitte der Spur `i` im Arrangement bei Schlag `s`.
fn spur_punkt(h: &Harness<App>, i: usize, s: f64) -> Pos2 {
    let a = h.state().arrangement();
    pos2(a.x_von(s), a.lineal_y() + theme::LINEAL_H / 2.0 + i as f32 * theme::SPUR_H + theme::SPUR_H / 2.0)
}

/// Tempo-Frage nach dem ersten Import mit „Nein“ schließen, falls sie da ist.
fn tempo_frage_weg(h: &mut Harness<App>) {
    h.step();
    if let Some(p) = h.query_all_by_label("Nein").last().map(|n| n.rect().center()) {
        klick(h, p);
    }
}

fn aufbauen(tmp: &Path) -> (Harness<'static, App>, Bibliothek) {
    let bib = Bibliothek::oeffnen(&tmp.join("Bibliothek")).unwrap();
    let mut app = App::aufbauen(&egui::Context::default(), None, Start::Vorfuehrung { ordner: tmp.join("Projekt"), mitschnitt: tmp.join("ton.wav") });
    // Vorführung öffnet ohne OSYNTH_BIBLIOTHEK keine Bibliothek; hier die aus dem Temp-Ordner
    app.leiste_mut().bibliothek_oeffnen(Some(bib.wurzel()));
    let mut h = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_context_setup(theme::einrichten)
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    schritte(&mut h, 0.2);
    (h, bib)
}

fn sinus(pfad: &Path, sek: f64) -> PathBuf {
    std::fs::create_dir_all(pfad.parent().unwrap()).unwrap();
    testaudio::wav(pfad, 48_000, (sek * 48_000.0) as usize, testaudio::sinus(48_000, 330.0, 0.3));
    pfad.to_path_buf()
}

#[test]
fn ziehen_in_ordner_und_ablage() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut h, bib) = aufbauen(tmp.path());
    let aussen = sinus(&tmp.path().join("Dolphin/Bass Hit.wav"), 0.7);

    // 1. Von außen direkt auf das Arrangement: Clip im Projekt und Kopie in „Ablage“
    let p = spur_punkt(&h, 0, 4.0);
    h.state_mut().extern_ablegen(vec![aussen.clone()], p);
    tempo_frage_weg(&mut h);
    assert_eq!(h.state().projekt().samples().count(), 1, "Import ins Projekt");
    assert!(bib.samples().join("Ablage/Bass Hit.wav").is_file(), "keine Kopie in der Ablage");
    assert!(aussen.is_file(), "Quelle bleibt");

    // 2. Liste „Samples“ öffnen, Projekt aufklappen, Projekt-Sample auf „Bass“ ziehen: kopieren
    let s = mitte(&mut h, "Samples");
    klick(&mut h, s);
    let projekt = h.state().projekt().titel.clone();
    let pr = mitte(&mut h, &projekt);
    klick(&mut h, pr);
    let von = mitte(&mut h, "Bass Hit.wav");
    let nach = mitte(&mut h, "Bass");
    ziehen(&mut h, von, nach);
    let kopie = bib.samples().join("Bass/Bass Hit.wav");
    assert!(kopie.is_file(), "nicht in „Bass“ kopiert");
    assert_eq!(std::fs::read(&kopie).unwrap(), std::fs::read(&aussen).unwrap());
    assert!(bib.samples().join("Ablage/Bass Hit.wav").is_file(), "Ablage bleibt");

    // 3. Datei der Bibliothek in einen anderen Ordner ziehen: verschieben auf der Platte
    // „Bass“ ist nach dem Ablegen aufgeklappt: Projekt-Zeile oben, Bibliotheks-Zeile darunter
    schritte(&mut h, 0.1);
    let alle: Vec<Pos2> = h.query_all_by_label("Bass Hit.wav").map(|n| n.rect().center()).collect();
    assert_eq!(alle.len(), 2, "Ordner „Bass“ nach dem Ablegen nicht aufgeklappt");
    let datei = alle.iter().copied().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    let synths = mitte(&mut h, "Synths");
    ziehen(&mut h, datei, synths);
    assert!(bib.samples().join("Synths/Bass Hit.wav").is_file(), "nicht verschoben");
    assert!(!kopie.exists(), "Original liegt noch in „Bass“");

    // 4. Von außen auf einen Ordner der Leiste: nur kopieren, kein neuer Clip
    let clips_vorher: usize = h.state().projekt().spuren.iter().map(|s| s.clips.len()).sum();
    let fx = mitte(&mut h, "FX");
    let riser = sinus(&tmp.path().join("Dolphin/Riser.wav"), 0.4);
    h.state_mut().extern_ablegen(vec![riser.clone()], fx);
    schritte(&mut h, 0.1);
    assert!(bib.samples().join("FX/Riser.wav").is_file());
    let clips: usize = h.state().projekt().spuren.iter().map(|s| s.clips.len()).sum();
    assert_eq!(clips, clips_vorher, "Ablegen auf einen Ordner legt keinen Clip an");
    assert!(!bib.samples().join("Ablage/Riser.wav").exists());

    // 5. Aus der Bibliothek auf eine Spur ziehen: Import, keine Kopie in die Ablage
    let r = mitte(&mut h, "Riser.wav"); // „FX“ ist nach dem Ablegen aufgeklappt
    let ziel = spur_punkt(&h, 0, 12.0);
    ziehen(&mut h, r, ziel);
    tempo_frage_weg(&mut h);
    assert_eq!(h.state().projekt().samples().map(|(_, s)| s.inhalt.clone()).collect::<std::collections::HashSet<_>>().len(), 2);
    assert!(!bib.samples().join("Ablage/Riser.wav").exists(), "Bibliotheksdateien kommen nicht in die Ablage");
}

#[test]
fn vorhoeren_an_und_aus() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut h, bib) = aufbauen(tmp.path());
    let lang = sinus(&bib.samples().join("Synths/Pad.wav"), 6.0);
    let anderes = sinus(&bib.samples().join("Synths/Pluck.wav"), 6.0);
    let s = mitte(&mut h, "Samples");
    klick(&mut h, s);
    let o = mitte(&mut h, "Synths");
    klick(&mut h, o);
    let warten_auf = |h: &mut Harness<App>, soll: Option<&Path>| {
        let ende = Instant::now() + Duration::from_secs(5);
        while h.state().status().vorhoeren.as_deref() != soll && Instant::now() < ende {
            schritte(h, 0.05);
        }
        assert_eq!(h.state().status().vorhoeren.as_deref(), soll);
    };
    // Klick: spielt; der Transport bleibt stehen
    let pad = mitte(&mut h, "Pad.wav");
    klick(&mut h, pad);
    warten_auf(&mut h, Some(&lang));
    assert!(!h.state().status().spielt);
    // anderes Sample ersetzt das laufende
    let pluck = mitte(&mut h, "Pluck.wav");
    klick(&mut h, pluck);
    warten_auf(&mut h, Some(&anderes));
    // zweiter Klick: Stopp
    let pluck = mitte(&mut h, "Pluck.wav");
    klick(&mut h, pluck);
    warten_auf(&mut h, None);
    // Lautstärke per Doppelklick zurück auf −12 dB, Ziehen ändert sie
    let pegel = mitte(&mut h, "Vorhör-Lautstärke −12 dB");
    ziehen(&mut h, pegel, pegel + vec2(0.0, 40.0));
    assert!(h.state().leiste().vorhoer_db < -12.0, "{}", h.state().leiste().vorhoer_db);
    // Projekttempo-Schalter
    let sw = mitte(&mut h, "im Projekttempo vorhören");
    klick(&mut h, sw);
    assert!(h.state().leiste().vorhoer_tempo);
}

/// OSY-19 in der App: ein FLAC-Sample aus der Liste „Samples“ auf eine Spur gezogen bekommt
/// seine echte Länge, nicht 4 s.
#[test]
fn flac_aus_der_liste_hat_echte_laenge() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut h, _bib) = aufbauen(tmp.path());
    let flac = tmp.path().join("Dolphin/Stab.flac");
    std::fs::create_dir_all(flac.parent().unwrap()).unwrap();
    testaudio::flac(&flac, 44_100, (44_100.0 * 1.3) as usize, testaudio::sinus(44_100, 440.0, 0.3));
    let p = spur_punkt(&h, 0, 0.0);
    h.state_mut().extern_ablegen(vec![flac], p);
    tempo_frage_weg(&mut h);
    let s = mitte(&mut h, "Samples");
    klick(&mut h, s);
    let projekt = h.state().projekt().titel.clone();
    let pr = mitte(&mut h, &projekt);
    klick(&mut h, pr);
    let von = mitte(&mut h, "Stab.flac");
    let spur = h.state().projekt().spuren.iter().position(|s| s.clips.iter().any(|c| matches!(c.inhalt, ClipInhalt::Audio(_)))).unwrap();
    let ziel = spur_punkt(&h, spur, 16.0);
    ziehen(&mut h, von, ziel);
    let tempo = h.state().projekt().tempo;
    let clips: Vec<f64> = h.state().projekt().spuren[spur].clips.iter().map(|c| c.laenge).collect();
    assert_eq!(clips.len(), 2, "zweiter Clip fehlt: {clips:?}");
    let soll = 1.3 * tempo / 60.0;
    for l in clips {
        assert!((l - soll).abs() < 0.01, "Clip {l} Schläge statt {soll} (4 s wären {})", 4.0 * tempo / 60.0);
    }
}

/// „+ Ordner“ legt einen Ordner an und öffnet gleich das Namensfeld (Logic); Rechtsklick
/// „Umbenennen“ benennt ihn um.
#[test]
fn ordner_anlegen_und_umbenennen() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut h, bib) = aufbauen(tmp.path());
    let s = mitte(&mut h, "Samples");
    klick(&mut h, s);
    let neu = mitte(&mut h, "Ordner"); // „+ Ordner“ oben rechts
    klick(&mut h, neu);
    assert!(bib.samples().join("Neuer Ordner").is_dir());
    schritte(&mut h, 0.1);
    let tippen = |h: &mut Harness<App>, text: &str| {
        h.event(Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
        h.step();
        h.event(Event::Text(text.into()));
        h.step();
        h.event(Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
        h.run_steps(3);
    };
    tippen(&mut h, "Meine Kicks");
    assert!(bib.samples().join("Meine Kicks").is_dir(), "nicht umbenannt");
    assert!(!bib.samples().join("Neuer Ordner").exists());
    // Rechtsklick → Umbenennen
    let o = mitte(&mut h, "Meine Kicks");
    h.event(Event::PointerMoved(o));
    h.event(Event::PointerButton { pos: o, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: o, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
    let u = mitte(&mut h, "Umbenennen");
    klick(&mut h, u);
    schritte(&mut h, 0.1);
    tippen(&mut h, "Bassdrums");
    assert!(bib.samples().join("Bassdrums").is_dir(), "Rechtsklick-Umbenennen fehlgeschlagen");
}
