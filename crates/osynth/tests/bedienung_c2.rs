//! Bedienung von Spurkopf, Mixer und Geräte-Kette ohne Bildschirm: egui-Kontext mit
//! simulierten Mausereignissen.
use eframe::egui::{self, Event, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use osynth::zustand::Auswahl;
use osynth::{geraete, mixer, spurkopf, theme};
use osynth_engine::{Engine, Konfig, Status};
use osynth_modell::{Projekt, SpurArt};

fn engine() -> Engine {
    // ohne Audio-Gerät: Tests spielen nie hörbar
    Engine::ohne_audio(
        Konfig { client_name: "test".into(), verbinden: false, ausgang_db: -30.0, ..Default::default() },
        Box::new(|_s: &osynth_modell::SampleVerweis| std::path::PathBuf::new()),
    )
}

fn eingabe(events: Vec<Event>, t: f64) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0))),
        time: Some(t),
        events,
        ..Default::default()
    }
}

fn knopf(pos: Pos2, gedrueckt: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed: gedrueckt, modifiers: Default::default() }
}

/// Ausgabe verwerfen (ohne Renderer werden Texturen nie hochgeladen).
fn fertig(mut out: egui::FullOutput) {
    out.textures_delta.clear();
}

/// Spielt eine Folge von Ereignissen ab; je Eintrag ein Bild.
fn abspielen(ctx: &egui::Context, folge: Vec<Vec<Event>>, mut bild: impl FnMut(&mut egui::Ui)) {
    for (i, ev) in folge.into_iter().enumerate() {
        fertig(ctx.run_ui(eingabe(ev, i as f64 * 0.05), |ui| bild(ui)));
    }
}

#[test]
fn mini_fader_ziehen_macht_lauter() {
    let ctx = egui::Context::default();
    theme::einrichten(&ctx);
    let mut p = Projekt::neu("T", 120.0);
    p.spur_hinzufuegen("Bass", SpurArt::Midi).kanal.lautstaerke_db = -12.0;
    let status = Status::default();
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(theme::SPURKOPF_B, theme::SPUR_H));
    // Fader-Zeile liegt bei y ≈ 47, waagerecht zwischen x 78 und 298
    let a = pos2(150.0, 47.0);
    let b = pos2(200.0, 47.0);
    let folge = vec![
        vec![Event::PointerMoved(a)],
        vec![knopf(a, true)],
        vec![Event::PointerMoved(pos2(170.0, 47.0))],
        vec![Event::PointerMoved(b)],
        vec![knopf(b, false)],
        vec![],
    ];
    let Projekt { spuren, busse, .. } = &mut p;
    abspielen(&ctx, folge, |ui| {
        spurkopf::spurkopf(ui, rect, &mut spuren[0], busse, &status, false);
    });
    let db = p.spuren[0].kanal.lautstaerke_db;
    assert!(db > -12.0, "Fader nicht bewegt: {db}");
    assert!(db <= 6.0);
}

#[test]
fn mixer_fader_doppelklick_auf_null() {
    let ctx = egui::Context::default();
    theme::einrichten(&ctx);
    let mut p = Projekt::neu("T", 120.0);
    p.spur_hinzufuegen("Kick", SpurArt::Audio).kanal.lautstaerke_db = -20.0;
    let e = engine();
    let status = Status::default();
    let mut auswahl = Auswahl::default();
    // Bahn des ersten Kanalzugs: x = Mitte (52) − 67/2 + 35 … + 38 → ≈ 54; Fader-Zone ab y ≈ 220
    let q = pos2(54.0, 330.0);
    let folge = vec![
        vec![Event::PointerMoved(q)],
        vec![knopf(q, true)],
        vec![knopf(q, false)],
        vec![knopf(q, true)],
        vec![knopf(q, false)],
        vec![],
    ];
    abspielen(&ctx, folge, |ui| {
        let r = Rect::from_min_size(Pos2::ZERO, vec2(1900.0, 460.0));
        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(r));
        mixer::mixer(&mut kind, &mut p, &status, &e, &mut auswahl);
    });
    assert_eq!(p.spuren[0].kanal.lautstaerke_db, 0.0);
}

#[test]
fn mixer_und_kette_mit_40_spuren() {
    let ctx = egui::Context::default();
    theme::einrichten(&ctx);
    let mut p = Projekt::neu("T", 120.0);
    for n in 0..40 {
        p.spur_hinzufuegen(&format!("Spur {n}"), SpurArt::Audio);
    }
    mixer::bus_anlegen(&mut p);
    let erste = p.spuren[0].id.clone();
    let e = engine();
    let status = Status::default();
    let mut auswahl = Auswahl { spur: Some(erste), ..Default::default() };
    for _ in 0..3 {
        fertig(ctx.run_ui(eingabe(vec![], 0.0), |ui| {
            let r = Rect::from_min_size(Pos2::ZERO, vec2(1900.0, 460.0));
            let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(r));
            mixer::mixer(&mut kind, &mut p, &status, &e, &mut auswahl);
            let r = Rect::from_min_size(pos2(0.0, 500.0), vec2(1900.0, 340.0));
            let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(r));
            geraete::geraete(&mut kind, &mut p, &status, &e, &mut auswahl);
        }));
    }
    // Klick auf den Namen des zweiten Kanalzugs wählt ihn aus (Name unten, 26 hoch)
    let name = pos2(104.0 + 52.0, 460.0 - 13.0);
    abspielen(&ctx, vec![vec![Event::PointerMoved(name)], vec![knopf(name, true)], vec![knopf(name, false)], vec![]], |ui| {
        let r = Rect::from_min_size(Pos2::ZERO, vec2(1900.0, 460.0));
        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(r));
        mixer::mixer(&mut kind, &mut p, &status, &e, &mut auswahl);
    });
    assert_eq!(auswahl.spur.as_deref(), Some(p.spuren[1].id.as_str()));
}
