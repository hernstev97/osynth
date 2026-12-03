//! Bedienung ohne Bildschirm: Arrangement und Pianoroll mit simulierter Maus (egui_kittest).
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use osynth::aktion::Aktion;
use osynth::arrangement::{ArrDaten, Arrangement, Werkzeug};
use osynth::pianoroll::{Pianoroll, RollDaten, RollWerkzeug};
use osynth::verlauf::Verlauf;
use osynth::wellenform::Wellenformen;
use osynth::zustand::Auswahl;
use osynth::{bearbeiten as b, theme};
use osynth_engine::{Befehl, Status};
use osynth_modell::{ClipInhalt, MidiClip, Note, Projekt, SpurArt};

struct Bild {
    arr: Arrangement,
    roll: Pianoroll,
    p: Projekt,
    st: Status,
    auswahl: Auswahl,
    aktionen: Vec<Aktion>,
    wellen: Wellenformen,
    verlauf: Verlauf,
    eingerichtet: bool,
    rolle: bool,
    rect: egui::Rect,
}

fn projekt() -> (Projekt, String) {
    let mut p = Projekt::neu("Test", 120.0);
    p.spur_hinzufuegen("Audio", SpurArt::Audio);
    let s = p.spur_hinzufuegen("Synth", SpurArt::Midi);
    let noten = vec![Note { tonhoehe: 60, start: 0.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false }];
    let id = s.clip_hinzufuegen("Hook", 16.0, 16.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() })).id.clone();
    (p, id)
}

fn harness(rolle: bool) -> (Harness<'static, Bild>, String) {
    let (p, id) = projekt();
    let mut roll = Pianoroll::default();
    roll.oeffnen(&id);
    let bild = Bild {
        arr: Arrangement::default(),
        roll,
        verlauf: Verlauf::neu(&p),
        p,
        st: Status::default(),
        auswahl: Auswahl::default(),
        aktionen: Vec::new(),
        wellen: Wellenformen::default(),
        eingerichtet: false,
        rolle,
        rect: egui::Rect::NOTHING,
    };
    let mut h = Harness::builder().with_size(vec2(1600.0, 700.0)).build_ui_state(
        |ui, b: &mut Bild| {
            if !b.eingerichtet {
                theme::einrichten(ui.ctx());
                b.eingerichtet = true;
            }
            let rect = ui.max_rect();
            b.rect = rect;
            if b.rolle {
                b.roll.zeichnen(ui, rect, RollDaten { projekt: &mut b.p, status: &b.st, aktionen: &mut b.aktionen });
            } else {
                let pfad = |s: &osynth_modell::SampleVerweis| std::path::PathBuf::from(&s.datei);
                b.arr.zeichnen(
                    ui,
                    rect,
                    ArrDaten {
                        projekt: &mut b.p,
                        status: &b.st,
                        auswahl: &mut b.auswahl,
                        aktionen: &mut b.aktionen,
                        wellen: &mut b.wellen,
                        sample_pfad: &pfad,
                        extern_ziehen: None,
                        aufnahme: None,
                        startmarker: 0.0,
                    },
                );
            }
            let haelt = ui.input(|i| i.pointer.any_down());
            b.verlauf.bild_ende(&b.p, haelt);
        },
        bild,
    );
    h.run_steps(3);
    (h, id)
}

/// Mitte einer Spur bei Schlag `s` im Arrangement.
fn punkt(h: &Harness<Bild>, spur: usize, s: f64) -> Pos2 {
    let a = &h.state().arr;
    let o = h.state().rect.min;
    let x0 = o.x + 1.0 + theme::SPURKOPF_B;
    let y0 = o.y + 1.0 + theme::WERKZEUG_H + theme::LINEAL_H;
    pos2(x0 + a.achse.x(s), y0 + spur as f32 * theme::SPUR_H + theme::SPUR_H / 2.0 + 6.0)
}

fn druecken(h: &mut Harness<Bild>, pos: Pos2, an: bool, mods: Modifiers) {
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: an, modifiers: mods });
    h.step();
}

fn ziehen(h: &mut Harness<Bild>, von: Pos2, nach: Pos2, mods: Modifiers) {
    h.event(Event::ModifiersChanged(mods));
    h.event(Event::PointerMoved(von));
    h.step();
    druecken(h, von, true, mods);
    for i in 1..=8 {
        h.event(Event::PointerMoved(von + (nach - von) * (i as f32 / 8.0)));
        h.step();
    }
    druecken(h, nach, false, mods);
    h.event(Event::ModifiersChanged(Modifiers::default()));
    h.run_steps(2);
}

fn klick(h: &mut Harness<Bild>, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.step();
    druecken(h, pos, true, Modifiers::default());
    druecken(h, pos, false, Modifiers::default());
    h.run_steps(2);
}

#[test]
fn clip_verschieben_rastet_ein_und_ist_ein_schritt() {
    let (mut h, id) = harness(false);
    // Clip bei Schlag 16 (Takt 5); in der Mitte greifen, 8 Schläge (plus Krümel) nach rechts
    let von = punkt(&h, 1, 24.0);
    let nach = punkt(&h, 1, 32.07);
    ziehen(&mut h, von, nach, Modifiers::default());
    let c = b::clip(&h.state().p, &id).unwrap();
    assert!((c.position - 24.0).abs() < 1e-9, "Position {}", c.position);
    assert_eq!(h.state().verlauf.schritte().0, 1, "Ziehen = ein Undo-Schritt");
}

#[test]
fn alt_ziehen_kopiert() {
    let (mut h, id) = harness(false);
    let von = punkt(&h, 1, 20.0);
    let nach = punkt(&h, 1, 36.0);
    ziehen(&mut h, von, nach, Modifiers { alt: true, ..Default::default() });
    let p = &h.state().p;
    assert_eq!(p.spuren[1].clips.len(), 2);
    assert_eq!(b::clip(p, &id).unwrap().position, 16.0, "Original bleibt");
    assert!(p.spuren[1].clips.iter().any(|c| c.position == 32.0), "Kopie bei 32");
}

#[test]
fn rechter_rand_aendert_laenge() {
    let (mut h, id) = harness(false);
    let mut von = punkt(&h, 1, 32.0);
    von.x -= 2.0;
    let nach = punkt(&h, 1, 40.0);
    ziehen(&mut h, von, nach, Modifiers::default());
    let c = b::clip(&h.state().p, &id).unwrap();
    assert!((c.laenge - 24.0).abs() < 1e-9, "Länge {}", c.laenge);
    assert_eq!(c.position, 16.0);
}

#[test]
fn clip_nicht_auf_falsche_spurart() {
    let (mut h, id) = harness(false);
    let von = punkt(&h, 1, 24.0);
    let nach = punkt(&h, 0, 24.0);
    ziehen(&mut h, von, nach, Modifiers::default());
    assert_eq!(b::clip_finden(&h.state().p, &id).unwrap().0, 1, "MIDI-Clip bleibt auf der MIDI-Spur");
}

#[test]
fn stift_legt_midi_clip_an() {
    let (mut h, _) = harness(false);
    h.state_mut().arr.werkzeug = Werkzeug::Stift;
    let pos = punkt(&h, 1, 5.3);
    klick(&mut h, pos);
    let s = &h.state().p.spuren[1];
    assert_eq!(s.clips.len(), 2);
    let neu = s.clips.iter().find(|c| c.name != "Hook").unwrap();
    assert_eq!((neu.position, neu.laenge), (4.0, 4.0), "Takt 2, ein Takt lang");
    // auf der Audiospur legt der Stift nichts an
    let pos = punkt(&h, 0, 5.3);
    klick(&mut h, pos);
    assert!(h.state().p.spuren[0].clips.is_empty());
}

#[test]
fn schere_teilt() {
    let (mut h, id) = harness(false);
    h.state_mut().arr.werkzeug = Werkzeug::Schere;
    let pos = punkt(&h, 1, 20.0);
    klick(&mut h, pos);
    let p = &h.state().p;
    assert_eq!(p.spuren[1].clips.len(), 2);
    assert_eq!(b::clip(p, &id).unwrap().laenge, 4.0);
}

#[test]
fn lineal_setzt_position_und_loop() {
    let (mut h, _) = harness(false);
    let o = h.state().rect.min;
    let x = o.x + 1.0 + theme::SPURKOPF_B + h.state().arr.achse.x(8.0);
    let y = o.y + 1.0 + theme::WERKZEUG_H + 10.0;
    klick(&mut h, pos2(x, y));
    assert!(h.state().aktionen.iter().any(|a| matches!(a, Aktion::Engine(Befehl::Springen(s)) if (*s - 8.0).abs() < 1e-9)));
    // im unteren Streifen ziehen: neuer Loop-Bereich von Takt 3 bis 5
    let y = o.y + 1.0 + theme::WERKZEUG_H + 36.0;
    let a = o.x + 1.0 + theme::SPURKOPF_B + h.state().arr.achse.x(8.0);
    let e = o.x + 1.0 + theme::SPURKOPF_B + h.state().arr.achse.x(16.0);
    ziehen(&mut h, pos2(a, y), pos2(e, y), Modifiers::default());
    let l = h.state().p.loop_bereich;
    assert!(l.an);
    assert_eq!((l.start, l.ende), (8.0, 16.0));
}

#[test]
fn gummiband_waehlt_aus() {
    let (mut h, id) = harness(false);
    let von = punkt(&h, 1, 10.0) - vec2(0.0, 20.0);
    let nach = punkt(&h, 1, 20.0) + vec2(0.0, 20.0);
    ziehen(&mut h, von, nach, Modifiers::default());
    assert_eq!(h.state().auswahl.clips, vec![id]);
}

// ---------------------------------------------------------------------------------------
// Pianoroll
// ---------------------------------------------------------------------------------------

fn noten(h: &Harness<Bild>, id: &str) -> Vec<Note> {
    match &b::clip(&h.state().p, id).unwrap().inhalt {
        ClipInhalt::Midi(m) => m.noten.clone(),
        _ => panic!(),
    }
}

/// Bildschirmpunkt für Schlag `s` (absolut) und Tonhöhe `ton` in der Pianoroll.
fn roll_punkt(h: &Harness<Bild>, s: f64, ton: u8) -> Pos2 {
    let r = &h.state().roll;
    let o = h.state().rect.min;
    let x0 = o.x + osynth::pianoroll::KLAVIATUR_B;
    let y0 = o.y + osynth::pianoroll::LINEAL_H;
    pos2(x0 + r.achse.x(s), y0 + (r.oben - ton as f32 - 1.0) * r.zeile_h + r.zeile_h / 2.0)
}

#[test]
fn stift_zeichnet_note_und_hoert_vor() {
    let (mut h, id) = harness(true);
    h.state_mut().roll.werkzeug = RollWerkzeug::Stift;
    let pos = roll_punkt(&h, 16.0 + 2.1, 64);
    klick(&mut h, pos);
    let n = noten(&h, &id);
    assert_eq!(n.len(), 2);
    let neu = n.iter().find(|x| x.tonhoehe == 64).expect("Note auf E3");
    assert!((neu.start - 2.0).abs() < 1e-9, "Start {}", neu.start);
    let vorhoeren: Vec<_> = h.state().aktionen.iter().filter(|a| matches!(a, Aktion::Engine(Befehl::NoteVorhoeren { .. }))).collect();
    assert!(vorhoeren.iter().any(|a| matches!(a, Aktion::Engine(Befehl::NoteVorhoeren { tonhoehe: 64, an: true, .. }))));
    assert!(vorhoeren.iter().any(|a| matches!(a, Aktion::Engine(Befehl::NoteVorhoeren { an: false, .. }))), "Vorhören endet wieder");
}

#[test]
fn note_verschieben_und_laenge() {
    let (mut h, id) = harness(true);
    // Note C3 bei Schlag 0–1 des Clips: in der Mitte greifen, 1 Schlag nach rechts, 2 Halbtöne hoch
    let von = roll_punkt(&h, 16.4, 60);
    let nach = roll_punkt(&h, 17.4, 62);
    ziehen(&mut h, von, nach, Modifiers::default());
    let n = noten(&h, &id)[0];
    assert_eq!((n.tonhoehe, n.start), (62, 1.0));
    // rechter Rand: Länge auf 2 Schläge
    let mut von = roll_punkt(&h, 18.0, 62);
    von.x -= 2.0;
    let nach = roll_punkt(&h, 19.0, 62);
    ziehen(&mut h, von, nach, Modifiers::default());
    let n = noten(&h, &id)[0];
    assert!((n.laenge - 2.0).abs() < 1e-9, "Länge {}", n.laenge);
}

#[test]
fn anschlag_werkzeug() {
    let (mut h, id) = harness(true);
    h.state_mut().roll.werkzeug = RollWerkzeug::Anschlag;
    let von = roll_punkt(&h, 16.5, 60);
    ziehen(&mut h, von, von - vec2(0.0, 40.0), Modifiers::default());
    assert_eq!(noten(&h, &id)[0].anschlag, 120);
}

#[test]
fn tastenkuerzel_werden_abgeholt() {
    use osynth::tasten::{self, Taste};
    let mut gefunden: Vec<Taste> = Vec::new();
    let mut h = Harness::builder().build_ui_state(
        |ui, g: &mut Vec<Taste>| {
            g.extend(tasten::abholen(ui.ctx()));
        },
        Vec::new(),
    );
    h.key_press(egui::Key::Space);
    h.step();
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::S);
    h.step();
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, egui::Key::Z);
    h.step();
    h.key_press(egui::Key::C);
    h.step();
    gefunden.extend(h.state().iter().copied());
    assert_eq!(gefunden, vec![Taste::PlayStop, Taste::Sichern, Taste::Wiederholen, Taste::Cycle]);
}
