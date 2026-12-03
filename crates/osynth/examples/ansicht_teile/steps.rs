//! Szenen für den Step-Sequencer (OSY-26), eingebunden von `ansicht.rs`:
//! `steps` (wie der Entwurf: Leiste „Steps“, Drums mit Muster-Clips, Step-Sequencer offen),
//! `steps-anschlag` (Anschlag-Bereich offen, Zeile „Rim“ gewählt, Wiedergabe läuft),
//! `steps-ziehen` (ein Sample aus der Leiste wird in den Step-Sequencer gezogen),
//! `steps-menue` (Rechtsklick-Menü einer Zeile), `steps-leer` (neues Muster ohne Zeilen),
//! `steps-drei-regler` (Alternative zur Frage an Steven: Lautstärke, Pan und Tonhöhe je Zeile),
//! `steps-lang` (32 Steps in 1/16 und Swing, Triolen-Muster daneben).
//!
//! Stevens Antworten vom 1.12.2026: `steps-flaeche-menue` (Rechtsklick-Menü der Spurfläche mit
//! „Leeres Muster hier anlegen“, st-m-02), `steps-ziehen-ersetzen` (ein Sample über einer Zeile:
//! ihr Klang wird ersetzt, st-m-07; `steps-ziehen` zeigt daneben den leeren Bereich = neue
//! Zeile), `steps-loeschen-gesperrt` (Leiste „Steps“, „Löschen“ gesperrt, st-o-03),
//! `steps-kopie` (nach „Eigenständig machen“: „Beat A (Kopie)“, st-o-04).
use eframe::egui::{self, Event, Modifiers, PointerButton};
use egui_kittest::Harness;
use osynth::app::App;
use osynth::testaudio;
use osynth_modell::{ClipInhalt, MidiClip, Muster, Note, SpurArt};

const RATE: u32 = 48_000;

/// Kurzer Klang: abklingender Sinus (nur damit das Kit echte Samples hat; klingt nie hörbar).
fn klang(ordner: &std::path::Path, name: &str, hz: f32, dauer_s: f32) -> std::path::PathBuf {
    let ziel = ordner.join(format!("{name}.wav"));
    let n = (RATE as f32 * dauer_s) as usize;
    testaudio::wav(&ziel, RATE, n, move |i| {
        let t = i as f32 / RATE as f32;
        let x = (t * hz * std::f32::consts::TAU).sin() * 0.6 * (1.0 - i as f32 / n as f32).powi(2);
        (x, x)
    });
    ziel
}

fn zeile(m: &mut Muster, ton: u8, bild: &str) {
    let Some(z) = m.zeilen.iter_mut().find(|z| z.ton == ton) else { return };
    for (nr, c) in bild.chars().enumerate() {
        match c {
            'x' => z.setzen(nr as u16, Some(110)),
            'o' => z.setzen(nr as u16, Some(40)),
            _ => {}
        }
    }
}

pub fn szene(hh: &mut Harness<App>, szene: &str, aus: &std::path::Path) {
    let klaenge = aus.join(format!("steps-klaenge-{szene}"));
    std::fs::create_dir_all(&klaenge).unwrap();
    let mut erster;
    {
        let s = hh.state_mut().sitzung_mut();
        s.projekt.spuren.clear();
        s.projekt.tempo = 126.0;
        let drums = {
            let d = s.projekt.spur_hinzufuegen("Drums", SpurArt::Midi);
            d.farbe = 0;
            d.kanal.lautstaerke_db = -3.2;
            d.id.clone()
        };
        if szene != "steps-leer" {
            for (name, hz, dauer) in [("Kick 909", 55.0, 0.35), ("Clap Tight", 900.0, 0.18), ("Hat zu", 6000.0, 0.05), ("Hat offen", 5200.0, 0.4), ("Rim", 1700.0, 0.08)] {
                s.kit_klang_importieren(&drums, &klang(&klaenge, name, hz, dauer), name, None).expect("Klang");
            }
        }
        let p = &mut s.projekt;
        let kit = p.spuren[0].drumkit_mut().unwrap().clone();
        let neu = |name: &str, bilder: [&str; 5]| {
            let mut m = Muster::neu(name);
            m.zeilen_aus_kit(&kit);
            for (ton, bild) in [36u8, 39, 42, 46, 37].into_iter().zip(bilder) {
                zeile(&mut m, ton, bild);
            }
            m
        };
        let mut a = neu("Beat A", ["x...x...x...x...", "....x.......x..o", "..x...x...x...x.", "..........x.....", "...o..x....o..x."]);
        let fill = neu("Beat A Fill", ["x..x..x...x.x...", "....x.......x.xx", "xoxoxoxoxoxoxoxo", "..........x.....", "...o..x....o..x."]);
        let mut b = neu("Beat B", ["x..x..x...x.x...", "....x.......x...", "xoxoxoxoxoxoxoxo", "..........x.....", "...o..x....o..x."]);
        if szene == "steps-lang" {
            a.laenge = 32;
            a.swing = 0.54;
            zeile(&mut a, 36, "................x..x..x...x.x...");
            zeile(&mut a, 42, "................xoxoxoxoxoxoxoxo");
            zeile(&mut a, 39, "....................x.......x.xx");
            b.schritt = osynth_modell::Schrittweite::AchtelTriole;
            b.laenge = 12;
        }
        let (ia, ifi, ib) = (a.id.clone(), fill.id.clone(), b.id.clone());
        if szene == "steps-leer" {
            let id = p.muster_anlegen("Muster 1");
            erster = p.muster_clip_anlegen(0, &id, 0.0, 4.0).unwrap();
        } else {
            p.muster_setzen(a);
            p.muster_setzen(fill);
            p.muster_setzen(b);
            erster = p.muster_clip_anlegen(0, &ia, 0.0, 8.0).unwrap();
            let zweiter = p.muster_clip_anlegen(0, &ia, 8.0, 4.0).unwrap();
            if szene == "steps-loeschen-gesperrt" {
                // ein dritter Clip von „Beat A“ hinter „Beat B“
                p.muster_clip_anlegen(0, &ia, 24.0, 4.0).unwrap();
            }
            if szene == "steps-kopie" {
                // st-o-04: der zweite Clip bekommt seine eigene Kopie des Musters
                p.muster_eigenstaendig(&zweiter);
                erster = zweiter;
            }
            p.muster_clip_anlegen(0, &ifi, 12.0, 4.0).unwrap();
            p.muster_clip_anlegen(0, &ib, 16.0, 8.0).unwrap();
        }
        // Bass als MIDI-Clip daneben (wie im Entwurf)
        let noten = [(0.0, 1.5, 38u8), (2.0, 1.5, 38), (3.5, 1.0, 41), (5.0, 1.5, 38), (7.0, 1.5, 38), (8.5, 0.75, 43), (10.0, 1.5, 38), (12.0, 1.5, 38), (13.5, 1.0, 41), (15.0, 1.75, 36)]
            .iter()
            .map(|&(start, laenge, tonhoehe)| Note { tonhoehe, start, laenge, anschlag: 100, kanal: 0, stumm: false })
            .collect();
        let bass = p.spur_hinzufuegen("Bass", SpurArt::Midi);
        bass.farbe = 3;
        bass.kanal.lautstaerke_db = -4.8;
        bass.clip_hinzufuegen("Bass A", 0.0, 16.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
        let _ = (ifi, ib);
    }
    for _ in 0..5 {
        hh.step();
    }
    // Leiste „Steps“ öffnen, Clip im Step-Sequencer
    if szene != "steps-ziehen" {
        hh.state_mut().leiste_mut().offen = Some(osynth::leiste::Liste::Steps);
    }
    let id = erster.clone();
    hh.state_mut().einstellen(|_, auswahl, reiter| {
        auswahl.clips = vec![id];
        *reiter = osynth::zustand::UntenReiter::Editor;
    });
    hh.state_mut().editor_oeffnen(&erster);
    let im_editor = hh.state().projekt().spuren.iter().flat_map(|s| s.clips.iter()).find(|c| c.id == erster).and_then(|c| hh.state().projekt().muster_von(c)).map(|m| m.id.clone());
    if let Some(m) = im_editor.or_else(|| hh.state().projekt().muster.first().map(|m| m.id.clone())) {
        hh.state_mut().leiste_mut().steps.gewaehlt = Some(m);
    }
    for _ in 0..6 {
        hh.step();
    }
    let zeile_id = |hh: &Harness<App>, ton: u8| hh.state().projekt().muster.first().and_then(|m| m.zeile_fuer_ton(ton)).map(|z| z.id.clone());
    match szene {
        "steps-anschlag" => {
            hh.state_mut().steps_mut().anschlag_an = true;
            hh.state_mut().steps_mut().zeile = zeile_id(hh, 37);
            for _ in 0..3 {
                hh.step();
            }
            // Wiedergabe: der laufende Step leuchtet (Engine ohne Audio-Gerät, nie hörbar)
            hh.event(Event::Key { key: egui::Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::Key { key: egui::Key::Space, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
            let t = std::time::Instant::now();
            while t.elapsed() < std::time::Duration::from_millis(1250) {
                hh.step();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        "steps-drei-regler" => {
            hh.state_mut().steps_mut().regler = osynth::steps::ZeilenRegler::Drei;
            hh.state_mut().einstellen(|p, _, _| {
                let kit = p.spuren[0].drumkit.as_mut().unwrap();
                kit.klang_mut(36).unwrap().halbtoene = -3.0;
                kit.klang_mut(42).unwrap().pan = -0.35;
                kit.klang_mut(46).unwrap().pan = 0.4;
                kit.klang_mut(39).unwrap().lautstaerke_db = -4.0;
            });
            for _ in 0..3 {
                hh.step();
            }
        }
        "steps-menue" => {
            let l = hh.state().steps().lage();
            let p = l.name_rect(1).center();
            hh.event(Event::PointerMoved(p));
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
            for _ in 0..4 {
                hh.step();
            }
        }
        "steps-flaeche-menue" => {
            // st-m-02: Rechtsklick in die leere Fläche der Drums-Spur, Zeiger auf dem neuen Eintrag
            let a = hh.state().arrangement();
            let p = egui::pos2(a.x_von(26.3), a.spur_lage(0).expect("Drums").center().y - 6.0);
            rechtsklick(hh, p);
            zeigen_auf(hh, osynth::steps::MENUE_LEERES_MUSTER);
        }
        "steps-loeschen-gesperrt" => {
            // st-o-03: Rechtsklick auf „Beat A“ in der Leiste „Steps“ (drei Clips benutzen es)
            let id = hh.state().projekt().muster[0].id.clone();
            let p = hh.state().leiste().steps.zeile_lage(Some(&id)).expect("Beat A in der Liste").center();
            rechtsklick(hh, p);
            zeigen_auf(hh, "Löschen");
        }
        "steps-ziehen" | "steps-ziehen-ersetzen" => {
            // Sample des Projekts aus der Leiste „Samples“ über den Step-Sequencer halten: im
            // leeren Bereich (neue Zeile) bzw. über der Zeile „Clap Tight“ (ihr Klang wird ersetzt)
            hh.state_mut().leiste_mut().offen = Some(osynth::leiste::Liste::Samples);
            for _ in 0..4 {
                hh.step();
            }
            let sample = hh.state().projekt().samples().next().map(|(_, s)| s.clone()).expect("Sample");
            let l = hh.state().steps().lage();
            let ziel = if szene == "steps-ziehen" { egui::pos2(l.flaeche.center().x, l.plus_rect().center().y + 30.0) } else { l.step_rect(1, 6).center() + egui::vec2(4.0, 3.0) };
            let ctx = hh.ctx.clone();
            egui::DragAndDrop::set_payload(&ctx, osynth::aktion::Ziehgut::Sample(osynth_modell::SampleVerweis { datei: "Snare Crisp.wav".into(), ..sample }));
            hh.event(Event::PointerMoved(ziel));
            hh.event(Event::PointerButton { pos: ziel, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            for _ in 0..3 {
                hh.event(Event::PointerMoved(ziel + egui::vec2(2.0, 1.0)));
                hh.step();
            }
        }
        _ => {
            // Maus weg von allem
            hh.event(Event::PointerMoved(egui::pos2(900.0, 120.0)));
            for _ in 0..2 {
                hh.step();
            }
        }
    }
}

fn rechtsklick(hh: &mut Harness<App>, p: egui::Pos2) {
    hh.event(Event::PointerMoved(p));
    hh.step();
    hh.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE });
    hh.step();
    hh.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
    for _ in 0..4 {
        hh.step();
    }
}

/// Zeiger auf den Menüeintrag mit dieser Beschriftung stellen.
fn zeigen_auf(hh: &mut Harness<App>, name: &str) {
    use egui_kittest::kittest::Queryable;
    hh.step();
    let r = hh.query_all_by_label(name).last().map(|n| n.rect()).unwrap_or_else(|| panic!("„{name}“ fehlt"));
    // unten in der Zeile und rechts vom Text, damit der Zeiger nichts verdeckt
    let breite = r.width().min(64.0 + 8.0 * name.chars().count() as f32);
    hh.event(Event::PointerMoved(egui::pos2(r.min.x + breite, r.max.y - 5.0)));
    for _ in 0..3 {
        hh.step();
    }
}
