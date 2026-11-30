//! Bilder einzelner Ansichten ohne Fenster (egui_kittest/wgpu), für Prüfung und Doku.
//!
//! `cargo run --release -p osynth --example ansicht -- <ordner> <breite> <hoehe> <ppp> <szene>`
//! Szenen: `plugin-menue` (Geräte-Reiter, Plugin-Suche offen), `mixer`, `geraete`,
//! `bibliothek` (Leiste „Samples“ mit Projekt und Bibliothek, ein Sample klingt),
//! `bibliothek-ziehen` (Sample wird auf den Ordner „Bass“ gezogen), `bibliothek-plugins`
//! (Leiste „Plugins“ mit Plugin-Ordnern). Die Bibliothek-Szenen legen eine Bibliothek mit
//! erzeugten Samples unter `<ordner>/bibliothek-…` an (nie die echte).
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
    let bibliothek = szene.starts_with("bibliothek").then(|| bibliothek_anlegen(&aus.join(format!("bibliothek-{szene}-{b}x{h}"))));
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
    let warten = |hh: &mut Harness<App>, ms: u64| {
        let t = std::time::Instant::now();
        while t.elapsed() < std::time::Duration::from_millis(ms) {
            hh.step();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    };
    if let Some(bib) = &bibliothek {
        // zwei Samples im Projekt (wie aus Dolphin auf das Arrangement gezogen)
        let pfade = vec![bib.join("Samples/Loops/Drums 120bpm.wav"), bib.join("Samples/Bass/Sub Bass C.wav")];
        let p = egui::pos2(hh.state().arrangement().x_von(0.0) + 40.0, 300.0);
        hh.state_mut().extern_ablegen(pfade, p);
        warten(&mut hh, 300);
        klick(&mut hh, "Nein"); // Tempo-Frage nach dem ersten Import
    }
    match szene.as_str() {
        "bibliothek" | "bibliothek-ziehen" => {
            klick(&mut hh, "Samples");
            hh.state_mut().leiste_mut().aufklappen("s:Kicks", true);
            warten(&mut hh, 400);
            klick(&mut hh, "Kick_808_Long.wav");
            warten(&mut hh, 150);
            if szene == "bibliothek-ziehen" {
                // Kick_Tight drücken und auf „Bass“ ziehen, ohne loszulassen
                hh.step();
                let von = hh.query_all_by_label("Kick_Tight.wav").last().map(|n| n.rect().center()).expect("Kick_Tight");
                let nach = hh.query_all_by_label("Bass").last().map(|n| n.rect().center()).expect("Bass");
                hh.event(Event::PointerMoved(von));
                hh.event(Event::PointerButton { pos: von, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                hh.step();
                for i in 1..=12 {
                    let t = i as f32 / 12.0;
                    hh.event(Event::PointerMoved(von + (nach - von) * t + vec2(40.0 * t, 0.0)));
                    hh.step();
                }
                warten(&mut hh, 100);
            } else {
                hh.event(Event::PointerMoved(egui::pos2(b - 20.0, h - 20.0)));
                hh.step();
            }
        }
        "bibliothek-plugins" => {
            klick(&mut hh, "Plugins");
            for _ in 0..100 {
                hh.step();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            hh.state_mut().leiste_mut().aufklappen("p:Synths", true);
            hh.state_mut().leiste_mut().aufklappen("alle:effekte", false);
            hh.event(Event::PointerMoved(egui::pos2(b - 20.0, h - 20.0)));
            warten(&mut hh, 300);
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

/// Bibliothek mit erzeugten Samples (Sinus mit Hüllkurve) und Plugin-Ordnern. Setzt
/// `OSYNTH_BIBLIOTHEK`, damit die App genau diese öffnet.
fn bibliothek_anlegen(wurzel: &std::path::Path) -> PathBuf {
    use osynth::testaudio;
    let _ = std::fs::remove_dir_all(wurzel);
    // SAFETY: am Anfang von `main`, bevor weitere Threads laufen
    unsafe { std::env::set_var(osynth::bibliothek::UMGEBUNG, wurzel) };
    let b = osynth::bibliothek::Bibliothek::oeffnen(wurzel).unwrap();
    let rate = 48_000u32;
    let ton = |hz: f32, abkling: f32| {
        move |i: usize| {
            let t = i as f32 / rate as f32;
            let x = (t * hz * std::f32::consts::TAU).sin() * (-t * abkling).exp() * 0.5;
            (x, x)
        }
    };
    let dateien: [(&str, &str, f64, f32); 14] = [
        ("Kicks", "Kick_808_Long.wav", 1.2, 50.0),
        ("Kicks", "Kick_Punch_A.wav", 0.4, 60.0),
        ("Kicks", "Kick_Tight.wav", 0.3, 70.0),
        ("Kicks", "Kick_Sub_C.flac", 0.9, 45.0),
        ("Snares und Claps", "Snare_Rim.wav", 0.3, 220.0),
        ("Snares und Claps", "Clap_Wide.wav", 0.5, 900.0),
        ("Hi-Hats und Becken", "Hat_Closed.wav", 0.1, 6000.0),
        ("Hi-Hats und Becken", "Ride_Bell.wav", 2.1, 3200.0),
        ("Bass", "Sub Bass C.wav", 1.5, 65.0),
        ("Synths", "Pad_Warm_Am.wav", 4.0, 220.0),
        ("Loops", "Drums 120bpm.wav", 4.0, 110.0),
        ("FX", "Riser_8bars.wav", 8.0, 400.0),
        ("Vocals", "Vox_Hey.wav", 0.6, 300.0),
        ("Ablage", "Perc_Shaker.wav", 0.2, 5000.0),
    ];
    for (ordner, name, sek, hz) in dateien {
        let ziel = b.samples().join(ordner).join(name);
        let n = (sek * rate as f64) as usize;
        if name.ends_with(".flac") {
            testaudio::flac(&ziel, rate, n, ton(hz, 3.0));
        } else {
            testaudio::wav(&ziel, rate, n, ton(hz, 3.0));
        }
    }
    b.ordner_anlegen(std::path::Path::new(""), Some("Eigene Loops")).unwrap();
    // Plugin-Ordner mit den ersten gefundenen Plugins (nur Einträge)
    let plugins = osynth_plugin_host::suchen();
    b.plugin_ordner_anlegen(Some("Synths")).unwrap();
    b.plugin_ordner_anlegen(Some("Mix")).unwrap();
    for i in plugins.iter().filter(|i| i.instrument).take(2) {
        b.plugin_einsortieren("Synths", &i.plugin_id).unwrap();
    }
    for i in plugins.iter().filter(|i| !i.instrument).take(3) {
        b.plugin_einsortieren("Mix", &i.plugin_id).unwrap();
    }
    wurzel.to_path_buf()
}
