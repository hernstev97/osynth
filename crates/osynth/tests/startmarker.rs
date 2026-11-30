//! Startmarker (Stevens Entscheidung 30.11.): Klick ins Lineal setzt ihn, Play beginnt dort,
//! Stop kehrt dorthin zurück, Klick während der Wiedergabe springt mit, Stop im Stillstand
//! setzt ihn an den Anfang. Echte App, Engine ohne Audio-Gerät (nie hörbar).
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use osynth::app::{App, Start};
use osynth::theme;
use std::time::{Duration, Instant};

fn schritte(h: &mut Harness<App>, s: f64) {
    let ende = Instant::now() + Duration::from_secs_f64(s);
    while Instant::now() < ende {
        h.step();
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn klick(h: &mut Harness<App>, p: Pos2) {
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.step();
    // Zeiger aus dem Lineal nehmen
    h.event(Event::PointerMoved(Pos2::new(5.0, 500.0)));
    schritte(h, 0.2);
}

fn leertaste(h: &mut Harness<App>) {
    for gedrueckt in [true, false] {
        h.event(Event::Key { key: Key::Space, physical_key: None, pressed: gedrueckt, repeat: false, modifiers: Modifiers::NONE });
        h.step();
    }
    schritte(h, 0.15);
}

fn position(h: &Harness<App>) -> f64 {
    h.state().status().position
}

#[test]
fn startmarker_bedienung() {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::aufbauen(
        &egui::Context::default(),
        None,
        Start::Vorfuehrung { ordner: tmp.path().join("Projekt"), mitschnitt: tmp.path().join("ton.wav") },
    );
    let mut h = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    schritte(&mut h, 0.3);
    let lineal = |h: &Harness<App>, schlag: f64| Pos2::new(h.state().arrangement().x_von(schlag), h.state().arrangement().lineal_y());

    // 1. Klick ins Lineal bei Takt 5 (Schlag 16): Marker und Playhead dort
    let p = lineal(&h, 16.0);
    klick(&mut h, p);
    assert!((h.state().startmarker() - 16.0).abs() < 0.3, "Marker {}", h.state().startmarker());
    let marker = h.state().startmarker();
    assert!((position(&h) - marker).abs() < 0.01, "Playhead {} statt {marker}", position(&h));

    // 2. Play läuft vom Marker los
    leertaste(&mut h);
    schritte(&mut h, 0.8);
    assert!(h.state().status().spielt);
    assert!(position(&h) > marker + 0.3, "spielt nicht vom Marker los: {}", position(&h));

    // 3. Stop: zurück zum Marker, Marker unverändert
    leertaste(&mut h);
    schritte(&mut h, 0.3);
    assert!(!h.state().status().spielt);
    assert!((position(&h) - marker).abs() < 0.01, "Stop nicht am Marker: {}", position(&h));
    assert_eq!(h.state().startmarker(), marker);

    // 4. Play wieder vom Marker (nicht von dort, wo gestoppt wurde)
    leertaste(&mut h);
    schritte(&mut h, 0.3);
    let p4 = position(&h);
    assert!(p4 >= marker && p4 < marker + 1.5, "zweites Play nicht vom Marker: {p4}");

    // 5. Klick ins Lineal während der Wiedergabe: Marker neu, Wiedergabe springt mit
    let p = lineal(&h, 32.0);
    klick(&mut h, p);
    let marker2 = h.state().startmarker();
    assert!((marker2 - 32.0).abs() < 0.3, "Marker {marker2}");
    schritte(&mut h, 0.3);
    assert!(h.state().status().spielt, "Klick hat die Wiedergabe angehalten");
    assert!(position(&h) >= marker2 && position(&h) < marker2 + 1.5, "nicht mitgesprungen: {}", position(&h));

    // 6. Stop → Marker; Stop im Stillstand → Anfang
    leertaste(&mut h);
    schritte(&mut h, 0.3);
    assert!((position(&h) - marker2).abs() < 0.01);
    // Leertaste im Stillstand wäre Play, daher der Stop-Knopf der Kopfzeile
    use egui_kittest::kittest::Queryable;
    h.step();
    let stop = h.query_all_by_label("Stop").last().map(|n| n.rect().center()).expect("Stop-Knopf");
    klick(&mut h, stop);
    schritte(&mut h, 0.3);
    assert_eq!(h.state().startmarker(), 0.0);
    assert!(position(&h).abs() < 0.01, "doppeltes Stop nicht am Anfang: {}", position(&h));
}
