//! Bilder einzelner Ansichten ohne Fenster (egui_kittest/wgpu), für Prüfung und Doku.
//!
//! `cargo run --release -p osynth --example ansicht -- <ordner> <breite> <hoehe> <ppp> <szene>`
//! Szenen: `plugin-menue` (Geräte-Reiter, Plugin-Suche offen), `mixer`, `geraete`,
//! `arrangement` (Demo „Nachtfahrt“), `pianoroll` (Demo, Editor mit dem Bass-Clip),
//! `magnet` (Knopfgruppe Raster heute und mit Magnet-Knopf, Vorschlag OSY-4).
//! Die Rastervariante kommt aus `OSYNTH_RASTER` (a, b, c; sonst das heutige Raster).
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
    if szene == "magnet" {
        return magnet(&aus, b, h, ppp);
    }
    // Arrangement und Pianoroll mit der Demo (Engine ohne Audio-Gerät, nie hörbar)
    let demo = matches!(szene.as_str(), "arrangement" | "pianoroll");
    let start = match szene.as_str() {
        "arrangement" => Start::Demo(None),
        "pianoroll" => Start::Demo(Some("editor".into())),
        _ => Start::Vorfuehrung { ordner: projekt, mitschnitt: aus.join("leer.wav") },
    };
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
        "arrangement" | "pianoroll" => {
            // Maus aus dem Bild, damit keine Hervorhebung stört
            hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
            for _ in 0..4 {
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

/// Knopfgruppe „Raster“ der Werkzeugleiste: heute und als Vorschlag mit Magnet-Knopf
/// (Einrasten an/aus) davor, je einmal an und aus.
fn magnet(aus: &std::path::Path, b: f32, h: f32, ppp: f32) {
    use osynth::malen::{self, GrpArt, Icon, Segment};
    let mut hh = Harness::builder()
        .with_size(vec2(b, h))
        .with_pixels_per_point(ppp)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .wgpu()
        .build_ui(|ui| {
            let pa = ui.painter().clone();
            pa.rect_filled(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(4000.0, 4000.0)), 0.0, theme::HEAD);
            let zeile = |ui: &mut egui::Ui, y: f32, titel: &str, segs: &[Segment]| {
                pa.text(egui::pos2(16.0, y), egui::Align2::LEFT_CENTER, titel, theme::schrift(12.0), theme::T_2);
                malen::grp(ui, egui::Id::unique(titel), egui::pos2(190.0, y), GrpArt::Klein, segs);
            };
            let heute = Segment { icon: Some(Icon::Magnet), text: Some("Raster 1/16".into()), chevron: true, ..Default::default() };
            zeile(ui, 22.0, "heute", &[heute]);
            // aus: Magnet gedimmt, Knopf ohne Hinterlegung
            let magnet = |an: bool| Segment { icon: Some(Icon::Magnet), an, farbe: (!an).then_some(theme::T_3), min_b: Some(30.0), ..Default::default() };
            let wert = Segment { text: Some("1/16".into()), chevron: true, ..Default::default() };
            zeile(ui, 56.0, "Vorschlag, Einrasten an", &[magnet(true), wert.clone()]);
            zeile(ui, 90.0, "Vorschlag, Einrasten aus", &[magnet(false), wert]);
        });
    hh.step();
    hh.step();
    let img = hh.render().unwrap();
    let ziel = aus.join(format!("magnet-{b}x{h}@{ppp}.png"));
    img.save(&ziel).unwrap();
    println!("{}", ziel.display());
}
