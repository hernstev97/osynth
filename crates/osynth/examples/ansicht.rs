//! Bilder einzelner Ansichten ohne Fenster (egui_kittest/wgpu), für Prüfung und Doku.
//!
//! `cargo run --release -p osynth --example ansicht -- <ordner> <breite> <hoehe> <ppp> <szene>`
//! Szenen: `plugin-menue` (Geräte-Reiter, Plugin-Suche offen), `mixer`, `geraete`,
//! `arrangement` (Demo „Nachtfahrt“), `pianoroll-demo` (Demo, Editor mit dem Clip „Bass Drop“),
//! `magnet` (Knopfgruppe `[Magnet | 1/16 ⌄]`, OSY-4: Einrasten an und aus),
//! `pianoroll` (Bassfigur mit Anschlag-Spur), `pianoroll-quantisieren` (dazu das
//! Aufklappfeld „Quantisieren“ offen),
//! `startmarker`; Paket S (Arbeitsfluss): `ablage-spur`, `ablage-neu`, `ablage-mixer`,
//! `umsortieren`, `bildlauf`, `spurmenue`.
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
    if szene == "magnet" {
        return magnet(&aus, b, h, ppp);
    }
    // Arrangement und Pianoroll mit der Demo (Engine ohne Audio-Gerät, nie hörbar)
    let demo = matches!(szene.as_str(), "arrangement" | "pianoroll-demo");
    let start = match szene.as_str() {
        "arrangement" => Start::Demo(None),
        "pianoroll-demo" => Start::Demo(Some("editor".into())),
        _ => Start::Vorfuehrung { ordner: projekt, mitschnitt: aus.join("leer.wav") },
    };
    let app = App::aufbauen(&egui::Context::default(), None, start);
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
    if !demo {
        klick(&mut hh, "Spur hinzufügen");
        klick(&mut hh, "MIDI-Spur");
        // Paket S: ein paar Spuren mit Clips, damit Ziehen, Zoom und Bildlauf etwas zeigen
        if ["ablage-spur", "ablage-neu", "ablage-mixer", "umsortieren", "bildlauf", "spurmenue"].contains(&szene.as_str()) {
            spuren_mit_clips(&mut hh, &klick);
        }
    }
    match szene.as_str() {
        "ablage-spur" => {
            // Serum 2 aus der Leiste über den Kopf der zweiten MIDI-Spur ziehen (nicht loslassen)
            let i = hh.state().projekt().spuren.iter().enumerate().filter(|(_, s)| s.art == osynth_modell::SpurArt::Midi).nth(1).unwrap().0;
            let r = hh.state().arrangement().kopf_lage(i).unwrap();
            ziehgut_halten(&mut hh, serum(), egui::pos2(r.min.x + 170.0, r.center().y));
        }
        "ablage-neu" => {
            let a = hh.state().arrangement();
            let n = hh.state().projekt().spuren.len();
            let r = a.spur_lage(n - 1).unwrap();
            let ziel = egui::pos2(a.x_von(14.0), r.max.y + 30.0);
            ziehgut_halten(&mut hh, serum(), ziel);
        }
        "ablage-mixer" => {
            let tab = hh.query_all_by_label("Mixer").last().unwrap().rect().center();
            ziehgut_halten(&mut hh, serum(), egui::pos2(b * 0.8, tab.y + 160.0));
        }
        "umsortieren" => {
            let a = hh.state().arrangement();
            let von = a.kopf_lage(0).unwrap();
            let nach = a.kopf_lage(3).unwrap();
            let start = egui::pos2(von.min.x + 170.0, von.min.y + 14.0);
            hh.event(Event::PointerMoved(start));
            hh.event(Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            let ziel = egui::pos2(start.x, nach.max.y - 10.0);
            for i in 1..=8 {
                hh.event(Event::PointerMoved(start + (ziel - start) * (i as f32 / 8.0)));
                hh.step();
            }
        }
        "bildlauf" => {
            // hineinzoomen und etwas nach rechts und unten blättern: Griffe in der Mitte
            for _ in 0..4 {
                taste(&mut hh, Key::ArrowRight, ctrl());
                taste(&mut hh, Key::ArrowDown, ctrl());
            }
            let (w, s) = hh.state().arrangement().bildlauf_lage();
            for (von, nach) in [(egui::pos2(w.min.x + 30.0, w.center().y), egui::pos2(w.min.x + 30.0 + w.width() * 0.3, w.center().y)), (egui::pos2(s.center().x, s.min.y + 20.0), egui::pos2(s.center().x, s.min.y + 20.0 + s.height() * 0.3))] {
                hh.event(Event::PointerMoved(von));
                hh.event(Event::PointerButton { pos: von, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                hh.step();
                for i in 1..=6 {
                    hh.event(Event::PointerMoved(von + (nach - von) * (i as f32 / 6.0)));
                    hh.step();
                }
                hh.event(Event::PointerButton { pos: nach, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
                hh.step();
            }
            // Maus über die waagerechte Leiste: Griff hell
            hh.event(Event::PointerMoved(egui::pos2(w.center().x, w.center().y)));
            hh.step();
        }
        "spurmenue" => {
            let r = hh.state().arrangement().kopf_lage(1).unwrap();
            let p = egui::pos2(r.min.x + 170.0, r.min.y + 14.0);
            hh.event(Event::PointerMoved(p));
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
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
        "arrangement" | "pianoroll-demo" => {
            // Maus aus dem Bild, damit keine Hervorhebung stört
            hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
            for _ in 0..4 {
                hh.step();
            }
        }
        "pianoroll" | "pianoroll-quantisieren" => {
            pianoroll_szene(&mut hh, &klick);
            if szene == "pianoroll-quantisieren" {
                klick(&mut hh, "Quantisieren einstellen");
                klick(&mut hh, "1/8");
                // Swing etwa 60 %
                let sw = hh.query_by_label("Swing").expect("Swing").rect();
                let p = egui::pos2(sw.min.x + sw.width() * 0.4, sw.center().y);
                maus(&mut hh, p, true);
                maus(&mut hh, p, false);
                hh.event(Event::PointerMoved(egui::pos2(5.0, 300.0)));
                for _ in 0..4 {
                    hh.step();
                }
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

fn ctrl() -> Modifiers {
    Modifiers { ctrl: true, command: true, ..Modifiers::NONE }
}

/// Knopfgruppe `[Magnet | 1/16 ⌄]` der Werkzeugleisten (OSY-4), Einrasten an und aus,
/// gezeichnet mit derselben Funktion wie in Arrangement und Pianoroll.
fn magnet(aus: &std::path::Path, b: f32, h: f32, ppp: f32) {
    use osynth::malen;
    use osynth::raster::{Raster, RasterWahl};
    let mut hh = Harness::builder()
        .with_size(vec2(b, h))
        .with_pixels_per_point(ppp)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .wgpu()
        .build_ui(|ui| {
            let pa = ui.painter().clone();
            pa.rect_filled(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(4000.0, 4000.0)), 0.0, theme::HEAD);
            let zeile = |ui: &mut egui::Ui, y: f32, titel: &str, mut wahl: RasterWahl| {
                pa.text(egui::pos2(16.0, y), egui::Align2::LEFT_CENTER, titel, theme::schrift(12.0), theme::T_2);
                malen::raster_knopf(ui, titel, egui::pos2(190.0, y), false, &mut wahl);
            };
            zeile(ui, 22.0, "Einrasten an", RasterWahl::default());
            zeile(ui, 56.0, "Einrasten aus", RasterWahl { an: false, ..Default::default() });
            zeile(ui, 90.0, "an, Wert 1/8 T", RasterWahl { wert: Raster::AchtelTriole, an: true });
        });
    hh.step();
    hh.step();
    let img = hh.render().unwrap();
    let ziel = aus.join(format!("magnet-{b}x{h}@{ppp}.png"));
    img.save(&ziel).unwrap();
    println!("{}", ziel.display());
}

fn maus(hh: &mut Harness<App>, p: egui::Pos2, an: bool) {
    hh.event(Event::PointerMoved(p));
    hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: an, modifiers: Modifiers::NONE });
    hh.step();
}

fn ziehen(hh: &mut Harness<App>, von: egui::Pos2, nach: egui::Pos2) {
    hh.event(Event::PointerMoved(von));
    hh.step();
    maus(hh, von, true);
    for i in 1..=6 {
        hh.event(Event::PointerMoved(von + (nach - von) * (i as f32 / 6.0)));
        hh.step();
    }
    maus(hh, nach, false);
    hh.step();
}

fn taste(hh: &mut Harness<App>, key: Key, mods: Modifiers) {
    for gedrueckt in [true, false] {
        hh.event(Event::Key { key, physical_key: None, pressed: gedrueckt, repeat: false, modifiers: mods });
        hh.step();
    }
}

/// MIDI-Clip über vier Takte mit einer Bassfigur, Anschläge mit dem Stift in der
/// Anschlag-Spur gezeichnet, drei Noten gewählt.
fn pianoroll_szene(hh: &mut Harness<App>, klick: &dyn Fn(&mut Harness<App>, &str)) {
    klick(hh, "Stift: neuen MIDI-Clip zeichnen");
    let r = hh.state().arrangement().spur_lage(0).expect("Spur");
    let (a, e) = (hh.state().arrangement().x_von(0.05), hh.state().arrangement().x_von(15.95));
    ziehen(hh, egui::pos2(a, r.center().y), egui::pos2(e, r.center().y));
    klick(hh, "Zeiger: auswählen, verschieben, Länge ändern, mit Alt kopieren");
    taste(hh, Key::P, Modifiers::NONE);
    klick(hh, "Stift: Noten zeichnen");
    // Fokus in den Editor (Klick in die Klaviatur-Ecke), senkrecht herauszoomen, damit die
    // Figur auch auf 1920 × 1080 ganz ins Bild passt
    let g = hh.state().pianoroll().gitter();
    hh.event(Event::PointerMoved(egui::pos2(g.min.x - 30.0, g.min.y - 12.0)));
    maus(hh, egui::pos2(g.min.x - 30.0, g.min.y - 12.0), true);
    maus(hh, egui::pos2(g.min.x - 30.0, g.min.y - 12.0), false);
    taste(hh, Key::ArrowUp, Modifiers::COMMAND);
    taste(hh, Key::ArrowUp, Modifiers::COMMAND);
    let takt: [(u8, f64, f64); 12] = [
        (60, 0.0, 0.5), (63, 0.5, 0.5), (60, 1.0, 0.5), (67, 1.5, 0.25), (60, 1.75, 0.25), (65, 2.0, 0.5),
        (60, 2.5, 0.5), (63, 3.0, 1.0), (58, 4.0, 0.5), (60, 4.5, 0.5), (67, 6.0, 1.0), (65, 7.0, 1.0),
    ];
    for wdh in [0.0, 8.0] {
        for &(t, s, l) in &takt {
            let a = hh.state().pianoroll().punkt(t, wdh + s + 0.02);
            let e = hh.state().pianoroll().punkt(t, wdh + s + l - 0.02);
            ziehen(hh, a, e);
        }
    }
    // alles zeigen (Strg+A, Z), dann Anschläge als zwei Bögen mit dem Stift
    taste(hh, Key::A, Modifiers::COMMAND);
    taste(hh, Key::Z, Modifiers::NONE);
    let sp = hh.state().pianoroll().anschlagspur().expect("Anschlag-Spur");
    for (s0, v0, s1, v1) in [(0.0, 118u8, 3.9, 58u8), (4.0, 70, 7.9, 122), (8.0, 112, 11.9, 64), (12.0, 80, 15.9, 104)] {
        let x = |s: f64| sp.rect.min.x + sp.achse.x(sp.clip_pos + s);
        ziehen(hh, egui::pos2(x(s0) + 1.0, sp.y(v0)), egui::pos2(x(s1), sp.y(v1)));
    }
    klick(hh, "Zeiger: auswählen, verschieben, Länge am rechten Rand, Alt kopiert, Doppelklick legt Note an");
    taste(hh, Key::Escape, Modifiers::NONE);
    // drei Noten wählen (Umschalt-Klick)
    for (i, (t, s)) in [(67u8, 1.6), (60, 1.8), (65, 2.2)].into_iter().enumerate() {
        let p = hh.state().pianoroll().punkt(t, s);
        let m = if i == 0 { Modifiers::NONE } else { Modifiers::SHIFT };
        hh.event(Event::ModifiersChanged(m));
        hh.event(Event::PointerMoved(p));
        hh.step();
        hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: m });
        hh.step();
        hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: m });
        hh.step();
        hh.event(Event::ModifiersChanged(Modifiers::NONE));
        hh.step();
        hh.step();
    }
    hh.event(Event::PointerMoved(egui::pos2(5.0, 300.0)));
    for _ in 0..4 {
        hh.step();
    }
}

fn serum() -> osynth::aktion::Ziehgut {
    osynth::aktion::Ziehgut::Plugin(osynth_plugin_host::PluginInfo {
        name: "Serum 2".into(),
        hersteller: "Xfer Records".into(),
        format: osynth_modell::PluginFormat::Vst3,
        pfad: "/nicht/vorhanden/Serum2.vst3".into(),
        plugin_id: "ansicht.serum".into(),
        instrument: true,
        yabridge: false,
    })
}

/// Wie aus der Leiste ziehen: drücken, Nutzlast setzen, hinziehen, gedrückt halten.
fn ziehgut_halten(hh: &mut Harness<App>, gut: osynth::aktion::Ziehgut, ziel: egui::Pos2) {
    let start = egui::pos2(30.0, ziel.y.min(600.0));
    hh.event(Event::PointerMoved(start));
    hh.event(Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    hh.step();
    egui::DragAndDrop::set_payload(&hh.ctx, gut);
    for i in 1..=8 {
        hh.event(Event::PointerMoved(start + (ziel - start) * (i as f32 / 8.0)));
        hh.step();
    }
}

/// Vier Spuren (Audio, MIDI, Audio, MIDI) und je ein paar MIDI-Clips mit dem Stift.
fn spuren_mit_clips(hh: &mut Harness<App>, klick: &dyn Fn(&mut Harness<App>, &str)) {
    klick(hh, "Spur hinzufügen");
    klick(hh, "Audiospur");
    klick(hh, "Spur hinzufügen");
    klick(hh, "MIDI-Spur");
    klick(hh, "Spur hinzufügen");
    klick(hh, "Audiospur");
    klick(hh, "Spur hinzufügen");
    klick(hh, "MIDI-Spur");
    klick(hh, "Stift: neuen MIDI-Clip zeichnen");
    let n = hh.state().projekt().spuren.len();
    for i in 0..n {
        if hh.state().projekt().spuren[i].art != osynth_modell::SpurArt::Midi {
            continue;
        }
        for (k, schlag) in [0.0, 8.0, 16.0, 28.0].into_iter().enumerate() {
            if (i + k) % 3 == 2 {
                continue;
            }
            let a = hh.state().arrangement();
            let r = a.spur_lage(i).unwrap();
            let p = egui::pos2(a.x_von(schlag + 1.0), r.center().y);
            hh.event(Event::PointerMoved(p));
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            hh.step();
        }
    }
    klick(hh, "Zeiger: auswählen, verschieben, Länge ändern, mit Alt kopieren");
    hh.event(Event::PointerMoved(egui::pos2(5.0, 300.0)));
    hh.step();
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
