//! Sidechain-Feld in der Geräte-Kette (OSY-1, Stevens Entscheidung 25) mit simulierter Maus:
//! Feld öffnen, Quellen an- und ausschalten, Abgriff ändern, gesperrte Quelle (Schleife),
//! „Kein Sidechain“, Strg+Z. Echte App, Engine ohne Audio-Gerät (nie hörbar), das eigene
//! CLAP-Test-Plugin läuft in einem echten Plugin-Prozess.
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::theme;
use osynth::zustand::UntenReiter;
use osynth_modell::{Abgriff, Ausgang, PluginFormat, SpurArt};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Test-Plugin und Worker bauen (schnell, wenn aktuell); Pfad des Bundles.
fn testplugin() -> String {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let ok = std::process::Command::new(cargo)
        .args(["build", "-p", "osynth-testplugin", "-p", "osynth-plugin-worker"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .status()
        .expect("cargo")
        .success();
    assert!(ok, "Test-Plugin oder Worker ließ sich nicht bauen");
    let so = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/libosynth_testplugin.so");
    so.canonicalize().expect("libosynth_testplugin.so").to_string_lossy().to_string()
}

fn schritte(h: &mut Harness<App>, s: f64) {
    let ende = Instant::now() + Duration::from_secs_f64(s);
    while Instant::now() < ende {
        h.step();
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn klick_bei(h: &mut Harness<App>, p: Pos2) {
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    for _ in 0..4 {
        h.step();
    }
}

/// Element mit dieser Beschriftung anklicken (das zuletzt gezeichnete, also im Menü obenauf).
fn klick(h: &mut Harness<App>, name: &str) {
    h.step();
    let p = h.query_all_by_label(name).last().map(|n| n.rect().center()).unwrap_or_else(|| panic!("„{name}“ fehlt"));
    klick_bei(h, p);
}

fn quellen(h: &Harness<App>, plugin: &str) -> Vec<(String, Abgriff)> {
    let p = h.state().projekt();
    let name = |id: &str| p.spur(id).map(|s| s.name.clone()).or_else(|| p.bus(id).map(|b| b.name.clone())).unwrap_or_default();
    p.plugins().find(|(_, g)| g.id == plugin).map(|(_, g)| g.sidechain.iter().map(|q| (name(&q.kanal), q.abgriff)).collect()).unwrap_or_default()
}

#[test]
fn sidechain_feld_bedienen() {
    let so = testplugin();
    let tmp = tempfile::tempdir().unwrap();
    let app = App::aufbauen(&egui::Context::default(), None, Start::Vorfuehrung { ordner: tmp.path().join("Projekt"), mitschnitt: tmp.path().join("ton.wav") });
    let mut h = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    schritte(&mut h, 0.2);
    // Kick und Snare auf den Bus „Drums“, Bass mit Ducker hängt am Bus „Drums“ (darf ihn also
    // nicht hören)
    let mut comp = String::new();
    h.state_mut().einstellen(|p, auswahl, reiter| {
        let drums = p.bus_hinzufuegen("Drums").id.clone();
        for n in ["Kick", "Snare"] {
            p.spur_hinzufuegen(n, SpurArt::Audio).kanal.ausgang = Ausgang::Bus(drums.clone());
        }
        let bass = p.spur_hinzufuegen("Bass", SpurArt::Audio);
        bass.kanal.ausgang = Ausgang::Bus(drums.clone());
        comp = bass.kanal.plugin_hinzufuegen(PluginFormat::Clap, &so, "osynth.test.ducker", "Ducker").id.clone();
        auswahl.spur = Some(bass.id.clone());
        *reiter = UntenReiter::Geraete;
    });
    // Plugin lädt im eigenen Prozess; danach meldet die Engine den Neben-Eingang
    let t0 = Instant::now();
    while !h.state().status().neben_eingaenge.iter().any(|(id, v)| *id == comp && !v.is_empty()) {
        assert!(t0.elapsed() < Duration::from_secs(30), "Neben-Eingang des Test-Plugins nicht gemeldet");
        schritte(&mut h, 0.05);
    }
    schritte(&mut h, 0.1);

    // 1. Feld öffnen, Kick wählen: Quelle vor dem Fader
    klick(&mut h, "Sidechain");
    klick(&mut h, "Kick");
    assert_eq!(quellen(&h, &comp), vec![("Kick".to_string(), Abgriff::VorFader)]);
    // 2. Menü bleibt offen: Snare dazu (zwei Quellen gleichzeitig)
    klick(&mut h, "Snare");
    assert_eq!(quellen(&h, &comp).len(), 2);
    // 3. Abgriff der Kick: „nach dem Fader“
    let abgriff_knopf = h.query_all_by_label("vor Fader").next().map(|n| n.rect().center()).expect("Abgriff-Knopf");
    klick_bei(&mut h, abgriff_knopf);
    klick(&mut h, "nach dem Fader");
    assert_eq!(quellen(&h, &comp)[0], ("Kick".to_string(), Abgriff::NachFader));
    // 4. Gesperrte Quelle (Bass fließt in Drums): Klick ändert nichts
    if !h.query_all_by_label("Sidechain").any(|_| true) {
        panic!("Feld verschwunden");
    }
    if h.query_all_by_label("Drums").last().is_none() {
        klick(&mut h, "Sidechain");
    }
    klick(&mut h, "Drums");
    assert_eq!(quellen(&h, &comp).len(), 2, "gesperrte Quelle ließ sich wählen");
    // 5. Snare wieder aus
    klick(&mut h, "Snare");
    assert_eq!(quellen(&h, &comp), vec![("Kick".to_string(), Abgriff::NachFader)]);
    // 6. „Kein Sidechain“ leert die Liste, Strg+Z holt sie zurück
    klick(&mut h, "Kein Sidechain");
    assert!(quellen(&h, &comp).is_empty());
    h.event(Event::PointerMoved(Pos2::new(900.0, 300.0)));
    schritte(&mut h, 0.6);
    for gedrueckt in [true, false] {
        h.event(Event::Key { key: Key::Z, physical_key: None, pressed: gedrueckt, repeat: false, modifiers: Modifiers::COMMAND });
        h.step();
    }
    schritte(&mut h, 0.2);
    assert_eq!(quellen(&h, &comp), vec![("Kick".to_string(), Abgriff::NachFader)], "Strg+Z stellt die Quelle nicht wieder her");
}
