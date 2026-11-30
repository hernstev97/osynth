//! Bilder einzelner Ansichten ohne Fenster (egui_kittest/wgpu), für Prüfung und Doku.
//!
//! `cargo run --release -p osynth --example ansicht -- <ordner> <breite> <hoehe> <ppp> <szene>`
//! Szenen: `plugin-menue` (Geräte-Reiter, Plugin-Suche offen), `mixer`, `geraete`,
//! `clips` (Paket K: Audioclip mit Blenden, Lautstärke und Loop, MIDI-Loop, Editor offen).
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
        .with_step_dt(1.0 / 60.0)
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
        "clips" => clips_szene(&mut hh),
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

/// Paket K (OSY-10, OSY-11): Drums-Loop mit Einblende, Ausblende, −4,5 dB und drei
/// Wiederholungen; Keys mit Blenden; MIDI-Bass als Loop. Der Drums-Clip ist im Editor offen,
/// die Maus steht auf seinem Lautstärke-Griff (Griffe und Wert sichtbar).
fn clips_szene(hh: &mut Harness<App>) {
    use osynth_modell::{AudioClip, ClipInhalt, MidiClip, Note, Schleife, SpurArt};
    let material = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../material");
    {
        let s = hh.state_mut().sitzung_mut();
        // die MIDI-Spur aus dem Anfang weg, eigene Spuren in Ruhe aufbauen
        s.projekt.spuren.clear();
        let drums = s.sample_importieren(&material.join("drums_120bpm.wav")).expect("drums");
        let keys = s.sample_importieren(&material.join("keys_120bpm.wav")).expect("keys");
        let p = &mut s.projekt;
        let mut a = AudioClip::neu(drums.sample);
        a.quell_tempo = drums.tempo_vorschlag;
        a.modus = drums.modus_vorschlag;
        a.einblenden = 1.0;
        a.ausblenden = 3.0;
        a.pegel_db = -4.5;
        let laenge = drums.dauer_s * drums.tempo_vorschlag.unwrap_or(120.0) / 60.0;
        let d = p.spur_hinzufuegen("Drums", SpurArt::Audio);
        d.farbe = 1;
        d.clip_hinzufuegen("Drums", 4.0, laenge * 3.0, ClipInhalt::Audio(a)).schleife = Some(Schleife { laenge, versatz: 0.0 });
        let mut k = AudioClip::neu(keys.sample);
        k.quell_tempo = keys.tempo_vorschlag;
        k.modus = keys.modus_vorschlag;
        k.einblenden = 2.0;
        k.ausblenden = 4.0;
        k.pegel_db = 2.0;
        let kl = keys.dauer_s * keys.tempo_vorschlag.unwrap_or(120.0) / 60.0;
        let ks = p.spur_hinzufuegen("Keys", SpurArt::Audio);
        ks.farbe = 6;
        ks.clip_hinzufuegen("Keys", 12.0, kl, ClipInhalt::Audio(k));
        let noten = [(0.0, 0.75, 36u8), (1.0, 0.5, 36), (1.5, 0.5, 43), (2.5, 0.5, 41), (3.0, 1.0, 39)]
            .iter()
            .map(|&(start, laenge, tonhoehe)| Note { tonhoehe, start, laenge, anschlag: 100, kanal: 0 })
            .collect();
        let b = p.spur_hinzufuegen("Bass", SpurArt::Midi);
        b.farbe = 4;
        b.clip_hinzufuegen("Bass", 4.0, 16.0, ClipInhalt::Midi(MidiClip { noten })).schleife = Some(Schleife { laenge: 4.0, versatz: 0.0 });
    }
    for _ in 0..5 {
        hh.step();
    }
    let cr = {
        let app = hh.state();
        let c = &app.projekt().spuren[0].clips[0];
        let spur = app.arrangement().spur_lage(0).expect("Spur");
        let a = app.arrangement();
        egui::Rect::from_min_max(egui::pos2(a.x_von(c.position) + 1.0, spur.min.y + 4.0), egui::pos2(a.x_von(c.position + c.laenge) - 1.0, spur.max.y - 5.0))
    };
    // Doppelklick in den Clip öffnet den Editor (Abstand zu den Klicks davor, sonst Dreifachklick)
    for _ in 0..30 {
        hh.step();
    }
    let mitte = egui::pos2(cr.min.x + 40.0, cr.max.y - 8.0);
    for _ in 0..2 {
        for an in [true, false] {
            hh.event(Event::PointerMoved(mitte));
            hh.event(Event::PointerButton { pos: mitte, button: PointerButton::Primary, pressed: an, modifiers: Modifiers::NONE });
            hh.step();
        }
    }
    // Wellenformen laden im Hintergrund
    let t = std::time::Instant::now();
    while t.elapsed() < std::time::Duration::from_millis(1500) {
        hh.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // Maus auf den Lautstärke-Griff (oben in der Mitte des Clipkörpers)
    let griff = egui::pos2(cr.center().x, cr.min.y + osynth::clipgriffe::kopf_h(cr));
    hh.event(Event::PointerMoved(griff));
    for _ in 0..3 {
        hh.step();
    }
}
