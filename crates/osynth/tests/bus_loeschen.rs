//! Bus löschen (OSY-12) mit simulierter Maus und Tastatur: Rechtsklick auf den Busnamen im
//! Mixer → „Bus löschen“; Ausgänge fallen auf den Master zurück, Sends und Sidechain-Quellen
//! auf den Bus verschwinden. Dazu Entf bei ausgewähltem Bus und Strg+Z in der echten App.
//!
//! af-41 (Steven 1.12.): Sind noch Spuren oder Busse auf den Bus geleitet (Ausgang oder Send
//! mit Pegel), fragt OSYNTH vorher nach: „Löschen“ (Eingabe) oder „Abbrechen“ (Esc). Ein Bus,
//! auf den nichts geleitet ist, verschwindet weiter sofort.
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
    let bus_loeschen = |hh: &mut Harness<Zustand>, name: Pos2| {
        klick(hh, name, PointerButton::Secondary);
        let eintrag = hh.query_all_by_label("Bus löschen").last().map(|n| n.rect().center()).expect("„Bus löschen“ im Kontextmenü");
        klick(hh, eintrag, PointerButton::Primary);
    };
    let frage_offen = |hh: &Harness<Zustand>| hh.query_by_label_contains("löschen?").is_some();
    let vorher = hh.state().p.clone();

    // af-41: Auf „Drums“ sind die Kick (Ausgang und Send) und der Bus „Hall“ geleitet: Rückfrage
    bus_loeschen(&mut hh, name_drums);
    assert!(hh.state().p.bus(&drums).is_some(), "Bus ohne Rückfrage gelöscht");
    assert!(hh.query_by_label("Bus „Drums“ löschen?").is_some(), "Rückfrage fehlt");
    assert!(hh.query_by_label_contains("1 Spur und 1 Bus sind auf ihn geleitet und gehen danach auf den Master.").is_some(), "Text der Rückfrage");
    assert!(hh.query_by_label_contains("1 Kanal sendet auf ihn").is_some(), "Send mit Pegel zählt mit");
    // Esc = Abbrechen: nichts geändert
    hh.key_press(Key::Escape);
    hh.step();
    hh.step();
    assert!(!frage_offen(&hh), "Esc schließt die Rückfrage nicht");
    assert_eq!(hh.state().p, vorher, "Abbrechen ändert das Projekt");
    // Knopf „Abbrechen“
    bus_loeschen(&mut hh, name_drums);
    let abbrechen = hh.query_by_label("Abbrechen").expect("Knopf „Abbrechen“").rect().center();
    klick(&mut hh, abbrechen, PointerButton::Primary);
    assert!(!frage_offen(&hh));
    assert_eq!(hh.state().p, vorher);
    // Knopf „Löschen“
    bus_loeschen(&mut hh, name_drums);
    let loeschen = hh.query_by_label("Löschen").expect("Knopf „Löschen“").rect().center();
    klick(&mut hh, loeschen, PointerButton::Primary);
    assert!(!frage_offen(&hh));
    let p = &hh.state().p;
    assert!(p.bus(&drums).is_none(), "Bus nicht gelöscht");
    assert_eq!(p.busse.len(), 1);
    let kick = p.spur_nach_name("Kick").unwrap();
    assert_eq!(kick.kanal.ausgang, Ausgang::Master);
    assert!(kick.kanal.sends.is_empty());
    assert!(p.spur_nach_name("Bass").unwrap().kanal.geraete[0].sidechain.is_empty());
    assert_eq!(p.busse[0].kanal.ausgang, Ausgang::Master, "Hall ging auf Drums");
    assert!(p.bus(&hall).is_some());

    // Auf „Hall“ ist nichts geleitet (kein Ausgang, kein Send): weiter sofort, ohne Rückfrage
    let name_hall = pos2(2.5 * theme::KANAL_B, h - 13.0);
    bus_loeschen(&mut hh, name_hall);
    assert!(!frage_offen(&hh), "Rückfrage, obwohl nichts auf den Bus geleitet ist");
    assert!(hh.state().p.bus(&hall).is_none(), "Bus ohne Spuren nicht sofort gelöscht");
}

/// af-41: Ein Return-Bus, auf den nur Sends gehen. Ein Send mit Pegel löst die Rückfrage aus,
/// ein Send auf −∞ oder ein ausgeschalteter nicht. Eingabe = Löschen.
#[test]
fn rueckfrage_bei_sends_mit_pegel() {
    let mut p = Projekt::neu("T", 120.0);
    let hall = p.bus_hinzufuegen("Hall").id.clone();
    let echo = p.bus_hinzufuegen("Echo").id.clone();
    p.busse[0].ist_return = true;
    p.busse[1].ist_return = true;
    let send = |ziel: &str, db: f64, aus: bool| osynth_modell::Send { id: osynth_modell::neue_id("send"), ziel: ziel.to_string(), pegel_db: db, vor_fader: false, aus };
    let a = p.spur_hinzufuegen("A", SpurArt::Audio);
    a.kanal.sends.push(send(&hall, -12.0, false));
    a.kanal.sends.push(send(&echo, f64::NEG_INFINITY, false));
    let b = p.spur_hinzufuegen("B", SpurArt::Audio);
    b.kanal.sends.push(send(&hall, -3.0, false));
    b.kanal.sends.push(send(&echo, -6.0, true));
    let st = Zustand { p, auswahl: Auswahl::default(), engine: engine(), status: Status::default() };
    let (breite, h) = (1600.0, 560.0);
    let mut hh = Harness::builder()
        .with_size(vec2(breite, h))
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, z: &mut Zustand| mixer::mixer(ui, &mut z.p, &z.status, &z.engine, &mut z.auswahl), st);
    hh.step();
    let loeschen = |hh: &mut Harness<Zustand>, zug: f32| {
        klick(hh, pos2(zug * theme::KANAL_B, h - 13.0), PointerButton::Secondary);
        let eintrag = hh.query_all_by_label("Bus löschen").last().map(|n| n.rect().center()).expect("„Bus löschen“ im Kontextmenü");
        klick(hh, eintrag, PointerButton::Primary);
    };
    // Kanalzüge: A, B, Hall, Echo. „Echo“ bekommt nur stille Sends: sofort weg
    loeschen(&mut hh, 3.5);
    assert!(hh.query_by_label_contains("löschen?").is_none());
    assert!(hh.state().p.bus(&echo).is_none());
    // „Hall“ bekommt zwei Sends mit Pegel: Rückfrage, Eingabe löscht
    loeschen(&mut hh, 2.5);
    assert!(hh.query_by_label("Bus „Hall“ löschen?").is_some());
    assert!(hh.query_by_label_contains("2 Kanäle senden auf ihn; ihre Sends fallen weg.").is_some());
    assert!(hh.state().p.bus(&hall).is_some());
    hh.key_press(Key::Enter);
    hh.step();
    hh.step();
    assert!(hh.state().p.bus(&hall).is_none(), "Eingabe löscht nicht");
    assert!(hh.state().p.spuren.iter().all(|s| s.kanal.sends.is_empty()));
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
    let frage_offen = |h: &mut Harness<App>| {
        h.step();
        h.query_by_label("Bus „Drums“ löschen?").is_some()
    };
    // af-41: Die Kick ist auf den Bus geleitet, Entf fragt erst nach
    taste(&mut h, Key::Delete, Modifiers::NONE);
    schritte(&mut h, 0.3);
    assert!(h.state().projekt().bus(&bus).is_some(), "Entf hat den Bus ohne Rückfrage gelöscht");
    assert!(frage_offen(&mut h), "Rückfrage fehlt");
    assert!(h.query_by_label_contains("1 Spur ist auf ihn geleitet und geht danach auf den Master.").is_some());
    // solange die Rückfrage offen ist, gehen keine Kürzel durch (K = Metronom)
    let metronom = h.state().projekt().metronom.an;
    taste(&mut h, Key::K, Modifiers::NONE);
    assert_eq!(h.state().projekt().metronom.an, metronom, "Kürzel wirkt hinter der Rückfrage");
    // Esc = Abbrechen
    taste(&mut h, Key::Escape, Modifiers::NONE);
    schritte(&mut h, 0.2);
    assert!(!frage_offen(&mut h));
    assert!(h.state().projekt().bus(&bus).is_some(), "Esc hat gelöscht");
    assert_eq!(h.state().auswahl().bus.as_deref(), Some(bus.as_str()), "Bus bleibt ausgewählt");
    // noch einmal Entf, Eingabe = Löschen
    taste(&mut h, Key::Delete, Modifiers::NONE);
    schritte(&mut h, 0.3);
    assert!(frage_offen(&mut h));
    taste(&mut h, Key::Enter, Modifiers::NONE);
    schritte(&mut h, 0.6);
    assert!(!frage_offen(&mut h));
    assert!(h.state().projekt().bus(&bus).is_none(), "Eingabe hat den Bus nicht gelöscht");
    assert_eq!(h.state().projekt().spuren[0].kanal.ausgang, Ausgang::Master);
    // Strg+Z holt weiter alles zurück, in einem Schritt
    taste(&mut h, Key::Z, Modifiers::COMMAND);
    schritte(&mut h, 0.2);
    assert!(h.state().projekt().bus(&bus).is_some(), "Strg+Z holt den Bus nicht zurück");
    assert_eq!(h.state().projekt().spuren[0].kanal.ausgang, Ausgang::Bus(bus.clone()));

    // ein Bus, auf den nichts geleitet ist: Entf löscht weiter sofort
    h.state_mut().einstellen(|p, auswahl, _| {
        p.spuren[0].kanal.ausgang = Ausgang::Master;
        auswahl.spur = None;
        auswahl.bus = Some(bus.clone());
    });
    schritte(&mut h, 0.6);
    taste(&mut h, Key::Delete, Modifiers::NONE);
    schritte(&mut h, 0.3);
    assert!(!frage_offen(&mut h), "Rückfrage, obwohl nichts auf den Bus geleitet ist");
    assert!(h.state().projekt().bus(&bus).is_none(), "Entf löscht den freien Bus nicht sofort");
}
