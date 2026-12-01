//! OSY-18: Beenden mit ungesicherten Änderungen legt still eine Version „Automatisch beim
//! Beenden“ an, kein Dialog; nach dem Neustart keine Wiederherstellen-Frage. Echte App,
//! Engine ohne Audio-Gerät (nie hörbar), simulierte Tastatur und Close-Request.
use eframe::egui::{self, Event, Key, Modifiers, ViewportCommand, ViewportEvent, ViewportId, vec2};
use egui_kittest::Harness;
use osynth::app::{App, Start};
use osynth::sitzung::Sitzung;
use osynth::theme;
use std::path::Path;
use std::time::{Duration, Instant};

fn app(ordner: &Path) -> Harness<'static, App> {
    let app = App::aufbauen(
        &egui::Context::default(),
        None,
        Start::Vorfuehrung { ordner: ordner.join("Projekt"), mitschnitt: ordner.join("ton.wav") },
    );
    let mut h = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    h.step();
    h
}

/// Taste drücken und loslassen; `true`, wenn dabei das Fenster geschlossen wurde.
fn taste(h: &mut Harness<App>, key: Key, modifiers: Modifiers) -> bool {
    let mut close = false;
    for gedrueckt in [true, false] {
        h.event(Event::Key { key, physical_key: None, pressed: gedrueckt, repeat: false, modifiers });
        h.step();
        close |= befehle(h).contains(&ViewportCommand::Close);
    }
    close
}

fn befehle(h: &Harness<App>) -> Vec<ViewportCommand> {
    h.output().viewport_output.get(&ViewportId::ROOT).map(|v| v.commands.clone()).unwrap_or_default()
}

/// Bilder laufen lassen, bis das Fenster zu darf; gibt zurück, ob dabei `Close` kam.
fn bis_geschlossen(h: &mut Harness<App>, schon: bool) -> bool {
    let ende = Instant::now() + Duration::from_secs(5);
    let mut close = schon;
    while Instant::now() < ende {
        h.step();
        close |= befehle(h).contains(&ViewportCommand::Close);
        if h.state().darf_schliessen() && close {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

fn pruefen_nach_neustart(ordner: &Path, metronom: bool) {
    let s = Sitzung::oeffnen(&ordner.join("Projekt")).expect("öffnen nach dem Beenden");
    assert!(s.wiederherstellbar().is_none(), "nach sauberem Beenden keine Wiederherstellen-Frage");
    let v = s.versionen();
    assert_eq!(v[0].name.as_deref(), Some("Automatisch beim Beenden"), "{v:?}");
    assert_eq!(s.projekt.metronom.an, metronom, "Änderung ist in der Version");
    assert!(!s.ungespeichert());
}

#[test]
fn strg_q_sichert_still() {
    let tmp = tempfile::tempdir().unwrap();
    let mut h = app(tmp.path());
    let vorher = h.state().projekt().metronom.an;
    assert!(!taste(&mut h, Key::K, Modifiers::NONE)); // Metronom umschalten = Änderung
    assert!(h.state().sitzung().ungespeichert());
    let c = taste(&mut h, Key::Q, Modifiers::CTRL);
    assert!(bis_geschlossen(&mut h, c), "Strg+Q schließt nicht");
    drop(h); // Programm zu: Sperre frei
    pruefen_nach_neustart(tmp.path(), !vorher);
}

#[test]
fn fenster_schliessen_wird_aufgehalten_bis_gesichert() {
    let tmp = tempfile::tempdir().unwrap();
    let mut h = app(tmp.path());
    let vorher = h.state().projekt().metronom.an;
    assert!(!taste(&mut h, Key::K, Modifiers::NONE));
    // Close-Request wie vom Fenstermanager (Schließen-Knopf, Alt+F4, Abmelden in Plasma)
    h.input_mut().viewports.entry(ViewportId::ROOT).or_default().events.push(ViewportEvent::Close);
    h.step();
    let b = befehle(&h);
    // erst aufhalten (CancelClose), ohne Plugins im selben Bild gesichert und wieder Close
    assert!(b.contains(&ViewportCommand::CancelClose), "{b:?}");
    let c = b.contains(&ViewportCommand::Close);
    assert!(bis_geschlossen(&mut h, c));
    assert!(!h.state().sitzung().ungespeichert());
    drop(h);
    pruefen_nach_neustart(tmp.path(), !vorher);
}

#[test]
fn ohne_aenderung_keine_neue_version() {
    let tmp = tempfile::tempdir().unwrap();
    let mut h = app(tmp.path());
    assert!(!taste(&mut h, Key::K, Modifiers::NONE));
    assert!(!taste(&mut h, Key::S, Modifiers::CTRL)); // v1 von Hand
    for _ in 0..5 {
        h.step();
    }
    assert!(!h.state().sitzung().ungespeichert());
    let c = taste(&mut h, Key::Q, Modifiers::CTRL);
    assert!(bis_geschlossen(&mut h, c));
    drop(h);
    let s = Sitzung::oeffnen(&tmp.path().join("Projekt")).unwrap();
    assert_eq!(s.versionen().len(), 1, "keine leere Version beim Beenden");
    assert_eq!(s.versionen()[0].name, None);
    assert!(s.wiederherstellbar().is_none());
}

fn klick(h: &mut Harness<App>, p: egui::Pos2) {
    h.event(Event::PointerMoved(p));
    h.step();
    for gedrueckt in [true, false] {
        h.event(Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: gedrueckt, modifiers: Modifiers::NONE });
        h.step();
    }
    for _ in 0..3 {
        h.step();
    }
}

fn eintrag(h: &mut Harness<App>, name: &str) -> egui::Rect {
    use egui_kittest::kittest::Queryable;
    h.step();
    h.query_all_by_label(name).last().map(|n| n.rect()).unwrap_or_else(|| panic!("„{name}“ fehlt im Projektmenü"))
}

/// af-30 (OSY-16/OSY-18): „OSYNTH beenden“ steht ganz unten im Projektmenü, zeigt das Kürzel
/// und geht denselben Weg wie Strg+Q: still sichern, dann schließen.
#[test]
fn menue_eintrag_beendet_wie_strg_q() {
    let tmp = tempfile::tempdir().unwrap();
    let mut h = app(tmp.path());
    let vorher = h.state().projekt().metronom.an;
    assert!(!taste(&mut h, Key::K, Modifiers::NONE)); // Metronom umschalten = Änderung
    assert!(h.state().sitzung().ungespeichert());
    // Projektmenü: Klick auf den Projektnamen links oben
    klick(&mut h, egui::pos2(142.0, theme::KOPF_H / 2.0));
    let beenden = eintrag(&mut h, "OSYNTH beenden");
    // ganz unten: unter allen anderen Einträgen und unter dem Namensfeld
    for anderer in ["Neues Projekt …", "Öffnen …", "Als WAV exportieren …", "Einstellungen …"] {
        assert!(eintrag(&mut h, anderer).max.y <= beenden.min.y, "„{anderer}“ steht nicht über „OSYNTH beenden“");
    }
    assert_eq!(osynth::tasten::text(osynth::tasten::Taste::Beenden), "Strg+Q", "Kürzel, das der Eintrag rechts zeigt");
    assert!(!h.state().darf_schliessen());
    // Klick auf den Eintrag: derselbe Weg wie Strg+Q
    h.event(Event::PointerMoved(beenden.center()));
    h.step();
    let mut c = false;
    for gedrueckt in [true, false] {
        h.event(Event::PointerButton { pos: beenden.center(), button: egui::PointerButton::Primary, pressed: gedrueckt, modifiers: Modifiers::NONE });
        h.step();
        c |= befehle(&h).contains(&ViewportCommand::Close);
    }
    assert!(bis_geschlossen(&mut h, c), "„OSYNTH beenden“ schließt nicht");
    assert!(!h.state().sitzung().ungespeichert());
    drop(h);
    pruefen_nach_neustart(tmp.path(), !vorher);
}
