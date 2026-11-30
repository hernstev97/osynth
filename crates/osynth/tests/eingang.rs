//! OSY-17: Eingang je Spur im Kanalzug des Reiters „Geräte“ wählen, mit simulierter Maus.
//! Engine ohne Audio-Gerät (nie hörbar); die Geräteliste ist vorgegeben (Stevens Rechner).
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::zustand::Auswahl;
use osynth::{eingangswahl, geraete, theme};
use osynth_engine::{Engine, Konfig, Status};
use osynth_modell::{Eingang, Projekt, SpurArt};

struct Zustand {
    projekt: Projekt,
    engine: Engine,
    auswahl: Auswahl,
}

fn aufbauen(art: SpurArt, geraete_da: bool) -> Harness<'static, Zustand> {
    let mut projekt = Projekt::neu("T", 120.0);
    let id = projekt.spur_hinzufuegen("Gitarre", art).id.clone();
    let engine = Engine::ohne_audio(
        Konfig { client_name: "test".into(), verbinden: false, ausgang_db: -30.0, ..Default::default() },
        Box::new(|_s: &osynth_modell::SampleVerweis| std::path::PathBuf::new()),
    );
    let auswahl = Auswahl { spur: Some(id), ..Default::default() };
    let mut h = Harness::builder()
        .with_size(vec2(1400.0, 420.0))
        .with_context_setup(move |ctx| {
            theme::einrichten(ctx);
            if geraete_da {
                eingangswahl::vorgeben(ctx, eingangswahl::beispiel_geraete());
            }
        })
        .build_ui_state(|ui, z: &mut Zustand| geraete::geraete(ui, &mut z.projekt, &Status::default(), &z.engine, &mut z.auswahl), Zustand { projekt, engine, auswahl });
    h.step();
    h
}

fn klick(h: &mut Harness<Zustand>, p: Pos2) {
    h.event(Event::PointerMoved(p));
    h.step();
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.step();
    h.step();
}

fn knopf(h: &Harness<Zustand>, text: &str) -> Pos2 {
    h.query_by_label_contains(text).unwrap_or_else(|| panic!("„{text}“ nicht gefunden")).rect().center()
}

fn eingang(h: &Harness<Zustand>) -> Eingang {
    h.state().projekt.spuren[0].eingang.clone()
}

#[test]
fn ohne_audio_zeigt_kein_audio() {
    let mut h = aufbauen(SpurArt::Audio, false);
    let p = knopf(&h, "Eingang: Kein Audio");
    klick(&mut h, p);
    assert!(h.query_by_label_contains("nicht mit dem Audio-Server").is_some(), "Hinweis statt leerer Liste");
    assert_eq!(eingang(&h), Eingang::Standard, "nichts verändert");
}

#[test]
fn audio_eingang_waehlen() {
    let mut h = aufbauen(SpurArt::Audio, true);
    // Standard = Eingang 1–2 (am Komplete Audio 6, nicht am Onboard-Audio)
    let p = knopf(&h, "Eingang: Eingang 1–2");
    klick(&mut h, p);
    // Menü: Gerätegruppen, Stereopaare und einzelne Eingänge
    assert!(h.query_by_label("Eingang 5–6").is_some());
    assert!(h.query_by_label("Eingang 8").is_some(), "Onboard-Audio steht hinten");
    let p = h.query_by_label("Eingang 3").expect("Eingang 3").rect().center();
    klick(&mut h, p);
    assert_eq!(eingang(&h), Eingang::Audio { erster: 2, stereo: false });
    assert!(h.query_by_label("Eingang: Eingang 3").is_some(), "Feld zeigt die Wahl");
    // wieder ein Paar
    let p = knopf(&h, "Eingang: Eingang 3");
    klick(&mut h, p);
    let p = knopf(&h, "Eingang 7–8");
    klick(&mut h, p);
    assert_eq!(eingang(&h), Eingang::Audio { erster: 6, stereo: true });
}

#[test]
fn midi_port_und_kanal_waehlen() {
    let mut h = aufbauen(SpurArt::Midi, true);
    let p = knopf(&h, "Eingang: Alle MIDI");
    klick(&mut h, p);
    // ausgeschalteter Eingang ist nicht wählbar
    let virt = knopf(&h, "Virtual Raw MIDI");
    klick(&mut h, virt);
    assert_eq!(eingang(&h), Eingang::Standard);
    let p = knopf(&h, "Komplete Audio 6 MK2 · MIDI 1");
    klick(&mut h, p);
    assert_eq!(eingang(&h), Eingang::Midi { port: "Midi-Bridge:Komplete Audio 6 MK2: MIDI 1 (capture)".into(), kanal: None });
    // Kanal 10 dazu
    let p = knopf(&h, "Eingang: Komplete Audio 6 MK2 · MIDI 1");
    klick(&mut h, p);
    let zehn = h.query_all_by_label("10").last().expect("Kanal 10").rect().center();
    klick(&mut h, zehn);
    assert_eq!(eingang(&h), Eingang::Midi { port: "Midi-Bridge:Komplete Audio 6 MK2: MIDI 1 (capture)".into(), kanal: Some(10) });
    // zurück auf alle Ports, Kanal bleibt
    let alle = knopf(&h, "Alle MIDI-Eingänge");
    klick(&mut h, alle);
    assert_eq!(eingang(&h), Eingang::Midi { port: String::new(), kanal: Some(10) });
    let p = knopf(&h, "Eingang: Alle MIDI · K10");
    klick(&mut h, p);
    let alle_k = h.query_all_by_label("Alle").last().expect("Kanal Alle").rect().center();
    klick(&mut h, alle_k);
    assert_eq!(eingang(&h), Eingang::Standard);
}
