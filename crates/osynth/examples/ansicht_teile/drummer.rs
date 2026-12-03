//! Szenen für den Drummer (OSY-27), eingebunden von `ansicht.rs`:
//! `drummer` (wie der Entwurf: Leiste „Drummer“, Drums mit zwei Drummer-Clips, Editor offen),
//! `drummer-spielt` (Wiedergabe läuft, der laufende Step leuchtet, die Ansicht ist mitgeblättert),
//! `drummer-trap` (Stil in 1/32: schmalere Steps, Swing ruht), `drummer-aus` (nach „Von Hand
//! weiter“: der gewöhnliche Step-Sequencer mit dem Schalter „Drummer“), `drummer-ziehen` (ein
//! Stil wird auf eine Spur gezogen), `drummer-kitmenue` („+“ über den Spurköpfen mit den
//! Werks-Kits), `drummer-zeilenmenue` („+ Zeile“ mit den Werks-Klängen), `drummer-kopfmenue`
//! (Rechtsklick auf den Spurkopf: Werks-Kit laden). Alternativen zu den Fragen an Steven:
//! `drummer-zwei-fills` (zwei Drehregler für die Fills), `drummer-grundmuster` (Grundmuster als
//! eigene Auswahl unter dem Stil).
use eframe::egui::{self, Event, Modifiers, PointerButton};
use egui_kittest::Harness;
use osynth::app::App;
use osynth::drummer;
use osynth::werkskit::KitModus;
use osynth_modell::drummer::{KitArt, Stil};
use osynth_modell::{ClipInhalt, MidiClip, Note, SpurArt};

fn schritte(hh: &mut Harness<App>, n: usize) {
    for _ in 0..n {
        hh.step();
    }
}

pub fn szene(hh: &mut Harness<App>, szene: &str) {
    let stil = if szene == "drummer-trap" { Stil::Trap } else { Stil::Techno };
    let (erster, zweiter);
    {
        let app = hh.state_mut();
        let s = app.sitzung_mut();
        s.projekt.spuren.clear();
        s.projekt.tempo = if stil == Stil::Trap { 140.0 } else { 132.0 };
        let drums = {
            let d = s.projekt.spur_hinzufuegen("Drums", SpurArt::Midi);
            d.farbe = 0;
            d.kanal.lautstaerke_db = -3.2;
            d.id.clone()
        };
        s.werkskit_laden(&drums, stil.kit(), KitModus::Ersetzen).expect("Werks-Kit");
        let p = &mut s.projekt;
        let mut auswahl = osynth::zustand::Auswahl::default();
        erster = drummer::clip_anlegen(p, &mut auswahl, 0, 0.0, stil, 4).expect("Drummer-Clip");
        osynth::bearbeiten::clip_mut(p, &erster).unwrap().laenge = 16.0;
        zweiter = drummer::clip_anlegen(p, &mut auswahl, 0, 16.0, stil, 9).expect("Drummer-Clip");
        let m1 = p.muster_von(osynth::bearbeiten::clip(p, &erster).unwrap()).unwrap().id.clone();
        let m2 = p.muster_von(osynth::bearbeiten::clip(p, &zweiter).unwrap()).unwrap().id.clone();
        drummer::laengen_abgleichen(p);
        // Feld und Regler wie im Entwurf: eher laut, etwas rechts der Mitte, Percussion aus
        drummer::einstellen(p, &m1, |e| {
            e.laut = 0.66;
            e.komplex = 0.64;
            e.kick.menge = 0.55;
            e.snare_clap.menge = 0.4;
            e.hats.menge = 0.75;
            e.percussion.menge = 0.25;
            e.percussion.an = false;
            e.ghosts = 0.2;
            if e.stil != Stil::Trap {
                e.swing = 0.18;
            }
        })
        .unwrap();
        drummer::einstellen(p, &m2, |e| {
            e.laut = 0.85;
            e.komplex = 0.8;
            e.fills = e.fills.mit_regler(0.8);
        })
        .unwrap();
        // Bass als MIDI-Clip daneben (wie im Entwurf)
        let noten = [(0.0, 1.5, 38u8), (2.0, 1.5, 38), (3.5, 1.0, 41), (5.0, 1.5, 38), (7.0, 1.5, 38), (8.5, 0.75, 43), (10.0, 1.5, 38), (12.0, 1.5, 38), (13.5, 1.0, 41), (15.0, 1.75, 36)]
            .iter()
            .map(|&(start, laenge, tonhoehe)| Note { tonhoehe, start, laenge, anschlag: 100, kanal: 0, stumm: false })
            .collect();
        let bass = p.spur_hinzufuegen("Bass", SpurArt::Midi);
        bass.farbe = 3;
        bass.kanal.lautstaerke_db = -4.8;
        bass.clip_hinzufuegen("Bass A", 0.0, 16.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
        if szene == "drummer-aus" {
            drummer::abschalten(p, &m1);
        }
    }
    schritte(hh, 5);
    hh.state_mut().leiste_mut().offen = Some(osynth::leiste::Liste::Drummer);
    let id = erster.clone();
    hh.state_mut().einstellen(|_, auswahl, reiter| {
        auswahl.clips = vec![id];
        *reiter = osynth::zustand::UntenReiter::Editor;
    });
    hh.state_mut().editor_oeffnen(&erster);
    schritte(hh, 6);
    let klick = |hh: &mut Harness<App>, p: egui::Pos2, taste: PointerButton| {
        hh.event(Event::PointerMoved(p));
        hh.event(Event::PointerButton { pos: p, button: taste, pressed: true, modifiers: Modifiers::NONE });
        hh.step();
        hh.event(Event::PointerButton { pos: p, button: taste, pressed: false, modifiers: Modifiers::NONE });
        schritte(hh, 4);
    };
    match szene {
        "drummer-spielt" => {
            // vom dritten Takt an abspielen (Engine ohne Audio-Gerät, nie hörbar)
            hh.state_mut().editor_oeffnen(&zweiter);
            schritte(hh, 3);
            hh.event(Event::Key { key: egui::Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::Key { key: egui::Key::Space, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
            let t = std::time::Instant::now();
            while t.elapsed() < std::time::Duration::from_millis(11_300) {
                hh.step();
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        "drummer-ziehen" => {
            let ziel = {
                let a = hh.state().arrangement();
                // unter die Spuren: neue Spur mit Drum-Kit
                egui::pos2(a.x_von(16.0), a.spur_lage(1).expect("Spur").max.y + 30.0)
            };
            let ctx = hh.ctx.clone();
            egui::DragAndDrop::set_payload(&ctx, osynth::aktion::Ziehgut::Stil(Stil::UkGarage));
            hh.event(Event::PointerMoved(ziel));
            hh.event(Event::PointerButton { pos: ziel, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            for _ in 0..3 {
                hh.event(Event::PointerMoved(ziel + egui::vec2(2.0, 1.0)));
                hh.step();
            }
        }
        "drummer-zwei-fills" => {
            hh.state_mut().drummer_mut().fill_regler = drummer::FillRegler::Zwei;
            schritte(hh, 3);
        }
        "drummer-grundmuster" => {
            hh.state_mut().leiste_mut().drummer.grundmuster_waehlbar = true;
            schritte(hh, 3);
        }
        "drummer-kopfmenue" => {
            let p = {
                let r = hh.state().arrangement().kopf_lage(0).expect("Spurkopf");
                egui::pos2(r.min.x + 160.0, r.min.y + 14.0)
            };
            klick(hh, p, PointerButton::Secondary);
        }
        "drummer-kitmenue" => {
            use egui_kittest::kittest::Queryable;
            let p = hh.query_all_by_label("Spur hinzufügen").last().map(|n| n.rect().center()).expect("+");
            klick(hh, p, PointerButton::Primary);
        }
        "drummer-zeilenmenue" => {
            // gewöhnlicher Step-Sequencer (Drummer aus), „+ Zeile“ offen
            hh.state_mut().einstellen(|p, _, _| {
                let m = p.muster[0].id.clone();
                drummer::abschalten(p, &m);
            });
            hh.state_mut().steps_mut().werk = KitArt::Rund;
            schritte(hh, 4);
            let l = hh.state().steps().lage();
            let p = egui::pos2(l.plus_rect().min.x + 30.0, l.plus_rect().center().y);
            klick(hh, p, PointerButton::Primary);
        }
        _ => {
            // Maus weg von allem
            hh.event(Event::PointerMoved(egui::pos2(900.0, 120.0)));
            schritte(hh, 2);
        }
    }
}
