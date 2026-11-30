//! Bus löschen (OSY-12) mit simulierter Maus und Tastatur: Rechtsklick auf den Busnamen im
//! Mixer → „Bus löschen“; Ausgänge fallen auf den Master zurück, Sends und Sidechain-Quellen
//! auf den Bus verschwinden. Dazu Entf bei ausgewähltem Bus und Strg+Z in der echten App.
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::zustand::{Auswahl, UntenReiter};
use osynth::{mixer, theme};
use osynth_engine::{Engine, Konfig, Status};
use osynth_modell::{Abgriff, Ausgang, PluginFormat, Projekt, SidechainQuelle, SpurArt};
use std::time::{Duration, Instant};

struct Zustand {
    p: Projekt,
    auswahl: Auswahl,
    engine: Engine,
    status: Status,
}

fn engine() -> Engine {
    // ohne Audio-Gerät: Tests spielen nie hörbar
    Engine::ohne_audio(
        Konfig { client_name: "test".into(), verbinden: false, ausgang_db: -30.0, ..Default::default() },
        Box::new(|_s: &osynth_modell::SampleVerweis| std::path::PathBuf::new()),
    )
}

fn klick(h: &mut Harness<Zustand>, p: Pos2, knopf: PointerButton) {
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: knopf, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: p, button: knopf, pressed: false, modifiers: Modifiers::NONE });
    for _ in 0..3 {
        h.step();
    }
}

#[test]
fn bus_loeschen_im_kontextmenue() {
    let mut p = Projekt::neu("T", 120.0);
    let drums = p.bus_hinzufuegen("Drums").id.clone();
    let hall = p.bus_hinzufuegen("Hall").id.clone();
    p.busse[1].ist_return = true;
    let kick = p.spur_hinzufuegen("Kick", SpurArt::Audio);
    kick.kanal.ausgang = Ausgang::Bus(drums.clone());
    kick.kanal.sends.push(osynth_modell::Send { id: osynth_modell::neue_id("send"), ziel: drums.clone(), pegel_db: -6.0, vor_fader: false, aus: false });
    let bass = p.spur_hinzufuegen("Bass", SpurArt::Audio);
    let comp = bass.kanal.plugin_hinzufuegen(PluginFormat::Clap, "/gibt/es/nicht.clap", "x", "Comp");
    comp.sidechain.push(SidechainQuelle { kanal: drums.clone(), abgriff: Abgriff::VorFader });
    p.busse[1].kanal.ausgang = Ausgang::Bus(drums.clone());
    let st = Zustand { p, auswahl: Auswahl::default(), engine: engine(), status: Status::default() };
    let (b, h) = (1600.0, 560.0);
    let mut hh = Harness::builder()
        .with_size(vec2(b, h))
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, z: &mut Zustand| mixer::mixer(ui, &mut z.p, &z.status, &z.engine, &mut z.auswahl), st);
    hh.step();
    // Kanalzüge: Kick, Bass, Drums, Hall (je 104 breit); Name unten, 26 hoch
    let name_drums = pos2(2.5 * theme::KANAL_B, h - 13.0);
    klick(&mut hh, name_drums, PointerButton::Secondary);
    let eintrag = hh.query_all_by_label("Bus löschen").last().map(|n| n.rect().center()).expect("„Bus löschen“ im Kontextmenü");
    klick(&mut hh, eintrag, PointerButton::Primary);
    let p = &hh.state().p;
    assert!(p.bus(&drums).is_none(), "Bus nicht gelöscht");
    assert_eq!(p.busse.len(), 1);
    let kick = p.spur_nach_name("Kick").unwrap();
    assert_eq!(kick.kanal.ausgang, Ausgang::Master);
    assert!(kick.kanal.sends.is_empty());
    assert!(p.spur_nach_name("Bass").unwrap().kanal.geraete[0].sidechain.is_empty());
    assert_eq!(p.busse[0].kanal.ausgang, Ausgang::Master, "Hall ging auf Drums");
    assert!(p.bus(&hall).is_some());
}

fn schritte(h: &mut Harness<App>, s: f64) {
    let ende = Instant::now() + Duration::from_secs_f64(s);
    while Instant::now() < ende {
        h.step();
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn taste(h: &mut Harness<App>, key: Key, modifiers: Modifiers) {
    for gedrueckt in [true, false] {
        h.event(Event::Key { key, physical_key: None, pressed: gedrueckt, repeat: false, modifiers });
        h.step();
    }
}

#[test]
fn entf_und_rueckgaengig_in_der_app() {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::aufbauen(&egui::Context::default(), None, Start::Vorfuehrung { ordner: tmp.path().join("Projekt"), mitschnitt: tmp.path().join("ton.wav") });
    let mut h = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    schritte(&mut h, 0.2);
    let mut bus = String::new();
    h.state_mut().einstellen(|p, _, reiter| {
        bus = p.bus_hinzufuegen("Drums").id.clone();
        p.spur_hinzufuegen("Kick", SpurArt::Audio).kanal.ausgang = Ausgang::Bus(bus.clone());
        *reiter = UntenReiter::Mixer;
    });
    schritte(&mut h, 0.6);
    // Bus im Mixer anklicken (wählt aus, Fokus unten), dann Entf. Geklickt wird in den leeren
    // Send-Bereich über Ausgang und Pan (dort liegt kein Regler).
    h.step();
    let zug = h.query_all_by_label("Fader Drums").last().map(|n| n.rect()).expect("Kanalzug Drums");
    let leer = pos2(zug.center().x, zug.top() - 100.0);
    h.event(Event::PointerMoved(leer));
    h.event(Event::PointerButton { pos: leer, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: leer, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    schritte(&mut h, 0.2);
    assert_eq!(h.state().auswahl().bus.as_deref(), Some(bus.as_str()), "Bus nicht ausgewählt");
    taste(&mut h, Key::Delete, Modifiers::NONE);
    schritte(&mut h, 0.6);
    assert!(h.state().projekt().bus(&bus).is_none(), "Entf hat den Bus nicht gelöscht");
    assert_eq!(h.state().projekt().spuren[0].kanal.ausgang, Ausgang::Master);
    taste(&mut h, Key::Z, Modifiers::COMMAND);
    schritte(&mut h, 0.2);
    assert!(h.state().projekt().bus(&bus).is_some(), "Strg+Z holt den Bus nicht zurück");
    assert_eq!(h.state().projekt().spuren[0].kanal.ausgang, Ausgang::Bus(bus.clone()));
}
