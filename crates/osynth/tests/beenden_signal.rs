//! OSY-18: SIGTERM (z. B. beim Abmelden) sichert wie Strg+Q. Eigene Testdatei, weil das
//! Abfangen der Signale für den ganzen Prozess gilt. Das Signal geht nur an diesen Testprozess.
use eframe::egui::{self, Event, Key, Modifiers, ViewportCommand, ViewportId, vec2};
use egui_kittest::Harness;
use osynth::app::{App, Start};
use osynth::sitzung::Sitzung;
use osynth::theme;
use std::time::{Duration, Instant};

#[test]
fn sigterm_sichert_und_schliesst() {
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("Projekt");
    let ctx = egui::Context::default();
    let app = App::aufbauen(&ctx, None, Start::Vorfuehrung { ordner: ordner.clone(), mitschnitt: tmp.path().join("ton.wav") });
    let mut h = Harness::builder()
        .with_size(vec2(1600.0, 1000.0))
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    h.step();
    let vorher = h.state().projekt().metronom.an;
    for gedrueckt in [true, false] {
        h.event(Event::Key { key: Key::K, physical_key: None, pressed: gedrueckt, repeat: false, modifiers: Modifiers::NONE });
        h.step();
    }
    assert!(h.state().sitzung().ungespeichert());

    osynth::beenden::signale_abfangen().unwrap();
    // SAFETY: Signal an den eigenen Prozess; signal-hook hat den Handler installiert
    assert_eq!(unsafe { libc::kill(libc::getpid(), libc::SIGTERM) }, 0);

    let ende = Instant::now() + Duration::from_secs(5);
    let mut close = false;
    while Instant::now() < ende && !(close && h.state().darf_schliessen()) {
        h.step();
        close |= h.output().viewport_output.get(&ViewportId::ROOT).is_some_and(|v| v.commands.contains(&ViewportCommand::Close));
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(close && h.state().darf_schliessen(), "SIGTERM hat nicht gesichert und geschlossen");
    drop(h);
    let s = Sitzung::oeffnen(&ordner).unwrap();
    assert!(s.wiederherstellbar().is_none());
    assert_eq!(s.versionen()[0].name.as_deref(), Some("Automatisch beim Beenden"));
    assert_eq!(s.projekt.metronom.an, !vorher);
}
