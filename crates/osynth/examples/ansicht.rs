//! Bilder einzelner Ansichten ohne Fenster (egui_kittest/wgpu), für Prüfung und Doku.
//!
//! `cargo run --release -p osynth --example ansicht -- <ordner> <breite> <hoehe> <ppp> <szene>`
//! Szenen: `plugin-menue` (Geräte-Reiter, Plugin-Suche offen), `mixer`, `geraete`.
//! Mit dem Demo-Projekt „Nachtfahrt“: `mixer-demo` (Mixer im Ausgangszustand, OSY-50),
//! `sidechain-zu` und `sidechain-offen` (OSY-1: Pro-C 3 auf „Bass“ hört auf „Kick“; ohne
//! Pro-C 3 das eigene Test-Plugin; braucht `cargo build --release -p osynth-plugin-worker
//! -p osynth-testplugin`).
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
    let demo = szene == "mixer-demo" || szene.starts_with("sidechain");
    let start = if demo { Start::Demo(None) } else { Start::Vorfuehrung { ordner: projekt, mitschnitt: aus.join("leer.wav") } };
    let app = App::aufbauen(&egui::Context::default(), None, start);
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
    if !demo {
        klick(&mut hh, "Spur hinzufügen");
        klick(&mut hh, "MIDI-Spur");
    }
    match szene.as_str() {
        "mixer-demo" => {
            // Mixer-Reiter im Ausgangszustand (wie im Screenshot zu OSY-50)
            hh.state_mut().einstellen(|_, _, reiter| *reiter = osynth::zustand::UntenReiter::Mixer);
            hh.event(Event::PointerMoved(egui::pos2(5.0, 5.0)));
            for _ in 0..10 {
                hh.step();
            }
        }
        s if s.starts_with("sidechain") => {
            sidechain_szene(&mut hh, s == "sidechain-offen");
            if s == "sidechain-offen" {
                klick(&mut hh, "Sidechain");
            }
            hh.event(Event::PointerMoved(egui::pos2(5.0, 5.0)));
            for _ in 0..4 {
                hh.step();
            }
        }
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

/// Pro-C 3 (oder das Test-Plugin) hinter Serum 2 auf „Bass“, Sidechain von „Kick“ (vor dem
/// Fader); mit `zwei` zusätzlich „Snare & Clap“ nach dem Fader. Wartet, bis das Plugin geladen
/// ist und seinen Neben-Eingang gemeldet hat.
fn sidechain_szene(hh: &mut Harness<App>, zwei: bool) {
    use osynth_modell::{Abgriff, PluginFormat, SidechainQuelle};
    let pro_c = "~/.vst3/yabridge/FabFilter Pro-C 3.vst3";
    let test = std::env::current_exe().unwrap().ancestors().nth(2).unwrap().join("libosynth_testplugin.so");
    let (format, pfad, id, name, hersteller) = if osynth_engine::heim_aufloesen(pro_c).exists() {
        (PluginFormat::Vst3, pro_c.to_string(), String::new(), "Pro-C 3", "FabFilter")
    } else {
        (PluginFormat::Clap, test.to_string_lossy().to_string(), "osynth.test.ducker".to_string(), "Ducker", "OSYNTH Test")
    };
    let mut comp = String::new();
    hh.state_mut().einstellen(|p, auswahl, reiter| {
        let id_von = |n: &str| p.spur_nach_name(n).map(|s| s.id.clone()).unwrap_or_default();
        let (kick, snare) = (id_von("Kick"), id_von("Snare & Clap"));
        let bass = p.spuren.iter_mut().find(|s| s.name == "Bass").expect("Bass");
        let g = bass.kanal.plugin_hinzufuegen(format, &pfad, &id, name);
        g.hersteller = hersteller.into();
        g.sidechain.push(SidechainQuelle { kanal: kick, abgriff: Abgriff::VorFader });
        if zwei {
            g.sidechain.push(SidechainQuelle { kanal: snare, abgriff: Abgriff::NachFader });
        }
        comp = g.id.clone();
        auswahl.spur = Some(bass.id.clone());
        auswahl.bus = None;
        *reiter = osynth::zustand::UntenReiter::Geraete;
    });
    let t0 = std::time::Instant::now();
    while !hh.state().status().neben_eingaenge.iter().any(|(i, v)| *i == comp && !v.is_empty()) {
        if t0.elapsed() > std::time::Duration::from_secs(90) {
            eprintln!("{name} hat keinen Neben-Eingang gemeldet");
            break;
        }
        hh.step();
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    for _ in 0..6 {
        hh.step();
    }
}
