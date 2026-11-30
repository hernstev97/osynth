//! Bilder einzelner Ansichten ohne Fenster (egui_kittest/wgpu), für Prüfung und Doku.
//!
//! `cargo run --release -p osynth --example ansicht -- <ordner> <breite> <hoehe> <ppp> <szene>`
//! Szenen: `plugin-menue` (Geräte-Reiter, Plugin-Suche offen), `mixer`, `geraete`,
//! `eingang-audio`, `eingang-midi`, `eingang-kein-audio` (OSY-17), `einstellungen-audio`,
//! `-midi`, `-kuerzel`, `-allgemein`, `-ausgang`, `-kein-audio` (OSY-16).
//! Ergebnis: `<ordner>/<szene>-<breite>x<hoehe>@<ppp>.png` (physische Pixel).
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::theme;
use std::path::PathBuf;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let aus = PathBuf::from(&a[1]);
    let (b, h, ppp): (f32, f32, f32) = (a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap());
    let szene = a[5].clone();
    std::fs::create_dir_all(&aus).unwrap();
    let projekt = aus.join(format!("projekt-{szene}-{b}x{h}"));
    let _ = std::fs::remove_dir_all(&projekt);
    let app = App::aufbauen(&egui::Context::default(), None, Start::Vorfuehrung { ordner: projekt, mitschnitt: aus.join("leer.wav") });
    let mut hh = Harness::builder()
        .with_size(vec2(b, h))
        .with_pixels_per_point(ppp)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .wgpu()
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    for _ in 0..5 {
        hh.step();
    }
    let klick = |hh: &mut Harness<App>, name: &str| {
        hh.step();
        let p = hh.query_all_by_label(name).last().map(|n| n.rect().center()).unwrap_or_else(|| panic!("{name} fehlt"));
        hh.event(Event::PointerMoved(p));
        hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        hh.step();
        hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        for _ in 0..4 {
            hh.step();
        }
    };
    // eine MIDI-Spur, damit Geräte und Mixer etwas zeigen
    klick(&mut hh, "Spur hinzufügen");
    klick(&mut hh, "MIDI-Spur");
    match szene.as_str() {
        "plugin-menue" => {
            klick(&mut hh, "Geräte");
            klick(&mut hh, "Gerät hinzufügen");
            // Plugin-Liste kommt im Hintergrund: kurz warten
            for _ in 0..60 {
                hh.step();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        "geraete" => klick(&mut hh, "Geräte"),
        // OSY-16: Einstellungen (Stevens Entscheidung B), Geräteliste wie auf Stevens Rechner
        "einstellungen-audio" | "einstellungen-midi" | "einstellungen-kuerzel" | "einstellungen-allgemein" | "einstellungen-kein-audio" | "einstellungen-ausgang" => {
            if szene != "einstellungen-kein-audio" {
                osynth::eingangswahl::vorgeben(&hh.ctx, osynth::eingangswahl::beispiel_geraete());
            }
            let reiter = match szene.as_str() {
                "einstellungen-midi" => Some("MIDI"),
                "einstellungen-kuerzel" => Some("Kürzel"),
                "einstellungen-allgemein" => Some("Allgemein"),
                _ => None,
            };
            // über die Kopfzeile öffnen (Reiter Audio), dann ggf. den Reiter wechseln
            hh.step();
            let p = hh.query_all_by_label_contains("Audio-Einstellungen").last().map(|n| n.rect().center()).expect("Kopfzeile");
            hh.event(Event::PointerMoved(p));
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            for _ in 0..4 {
                hh.step();
            }
            if let Some(r) = reiter {
                klick(&mut hh, r);
            }
            if szene == "einstellungen-kuerzel" {
                // ein Kürzel wartet auf eine Taste, wie beim Umbelegen
                hh.step();
                let p = hh.query_all_by_label_contains("Kürzel Metronom").last().map(|n| n.rect().center()).unwrap();
                hh.event(Event::PointerMoved(p));
                hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                hh.step();
                hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
                hh.step();
            }
            if szene == "einstellungen-ausgang" {
                hh.step();
                let p = hh.query_all_by_label_contains("Ausgang: ").last().map(|n| n.rect().center()).unwrap();
                hh.event(Event::PointerMoved(p));
                hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                hh.step();
                hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
                for _ in 0..3 {
                    hh.step();
                }
            }
            // Maus aus dem Dialog nehmen (kein Hover)
            hh.event(Event::PointerMoved(egui::pos2(b - 40.0, h - 40.0)));
            for _ in 0..3 {
                hh.step();
            }
        }
        // OSY-17: Eingang wählen, Geräteliste wie auf Stevens Rechner (ohne Audio-Gerät)
        "eingang-midi" | "eingang-audio" | "eingang-kein-audio" => {
            if szene != "eingang-kein-audio" {
                osynth::eingangswahl::vorgeben(&hh.ctx, osynth::eingangswahl::beispiel_geraete());
            }
            if szene == "eingang-audio" {
                klick(&mut hh, "Spur hinzufügen");
                klick(&mut hh, "Audiospur");
            }
            klick(&mut hh, "Geräte");
            hh.step();
            let p = hh.query_all_by_label_contains("Eingang: ").last().map(|n| n.rect().center()).expect("Eingangsfeld");
            hh.event(Event::PointerMoved(p));
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            for _ in 0..4 {
                hh.step();
            }
            if szene == "eingang-midi" {
                // Maus über einen Eintrag, wie beim Wählen
                hh.step();
                let p = hh.query_all_by_label_contains("Komplete Audio 6 MK2 · MIDI 1").last().map(|n| n.rect().center()).unwrap();
                hh.event(Event::PointerMoved(p));
                hh.step();
            }
        }
        "startmarker" => {
            // Marker bei Takt 3 setzen, abspielen, nach gut 1 s fotografieren
            hh.step();
            let p = egui::pos2(hh.state().arrangement().x_von(8.0), hh.state().arrangement().lineal_y());
            hh.event(Event::PointerMoved(p));
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            hh.event(Event::PointerMoved(egui::pos2(5.0, 600.0)));
            for gedrueckt in [true, false] {
                hh.event(Event::Key { key: Key::Space, physical_key: None, pressed: gedrueckt, repeat: false, modifiers: Modifiers::NONE });
                hh.step();
            }
            let t = std::time::Instant::now();
            while t.elapsed() < std::time::Duration::from_millis(1800) {
                hh.step();
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        }
        _ => {
            hh.event(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
            hh.step();
        }
    }
    let img = hh.render().unwrap();
    let ziel = aus.join(format!("{szene}-{b}x{h}@{ppp}.png"));
    img.save(&ziel).unwrap();
    println!("{}", ziel.display());
}
