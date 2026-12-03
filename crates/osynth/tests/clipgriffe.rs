//! Paket K (OSY-10, OSY-11): Griffe am Clip mit simulierter Maus (egui_kittest, ohne Ton).
//! Blenden an den oberen Ecken, Clip-Lautstärke oben in der Mitte (auch Mehrfachauswahl),
//! Loop an der oberen rechten Kante, Länge eines Durchgangs; die alten Griffe (Länge unten
//! rechts, Verschieben in der Mitte) bleiben, jedes Ziehen ist ein Undo-Schritt.
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use osynth::aktion::Aktion;
use osynth::arrangement::{ArrDaten, Arrangement};
use osynth::clipgriffe::{ECKE, kopf_h};
use osynth::verlauf::Verlauf;
use osynth::wellenform::Wellenformen;
use osynth::zustand::Auswahl;
use osynth::{bearbeiten as b, theme};
use osynth_engine::Status;
use osynth_modell::{AudioClip, ClipInhalt, Inhalt, MidiClip, Note, Projekt, SampleVerweis, SpurArt};

struct Bild {
    arr: Arrangement,
    p: Projekt,
    st: Status,
    auswahl: Auswahl,
    aktionen: Vec<Aktion>,
    wellen: Wellenformen,
    verlauf: Verlauf,
    eingerichtet: bool,
    rect: Rect,
}

/// Spur 0: Audio mit zwei Clips (4..12 und 16..24), Spur 1: MIDI-Clip 16..24.
fn projekt() -> (Projekt, String, String, String) {
    let mut p = Projekt::neu("Griffe", 120.0);
    let s = SampleVerweis { datei: "gibt-es-nicht.wav".into(), inhalt: Inhalt::von_bytes(b"x"), bytes: 1 };
    let a = p.spur_hinzufuegen("Audio", SpurArt::Audio);
    let a1 = a.clip_hinzufuegen("Loop", 4.0, 8.0, ClipInhalt::Audio(AudioClip::neu(s.clone()))).id.clone();
    let a2 = a.clip_hinzufuegen("Loop", 16.0, 8.0, ClipInhalt::Audio(AudioClip::neu(s))).id.clone();
    let noten = vec![Note { tonhoehe: 60, start: 0.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false }];
    let m = p.spur_hinzufuegen("Synth", SpurArt::Midi).clip_hinzufuegen("Hook", 16.0, 8.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() })).id.clone();
    (p, a1, a2, m)
}

fn harness() -> (Harness<'static, Bild>, String, String, String) {
    let (p, a1, a2, m) = projekt();
    let bild = Bild {
        arr: Arrangement::default(),
        verlauf: Verlauf::neu(&p),
        p,
        st: Status::default(),
        auswahl: Auswahl::default(),
        aktionen: Vec::new(),
        wellen: Wellenformen::default(),
        eingerichtet: false,
        rect: Rect::NOTHING,
    };
    let mut h = Harness::builder().with_size(vec2(1600.0, 700.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, b: &mut Bild| {
            if !b.eingerichtet {
                theme::einrichten(ui.ctx());
                b.eingerichtet = true;
            }
            let rect = ui.max_rect();
            b.rect = rect;
            let pfad = |s: &SampleVerweis| std::path::PathBuf::from(&s.datei);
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
            let haelt = ui.input(|i| i.pointer.any_down());
            b.verlauf.bild_ende(&b.p, haelt);
        },
        bild,
    );
    h.run_steps(3);
    (h, a1, a2, m)
}

/// Rechteck eines Clips auf dem Bildschirm (wie im Arrangement: 1 Punkt Abstand seitlich, 4 oben/unten).
fn clip_rect(h: &Harness<Bild>, id: &str) -> Rect {
    let st = h.state();
    let (si, _) = b::clip_finden(&st.p, id).unwrap();
    let c = b::clip(&st.p, id).unwrap();
    let o = st.rect.min;
    let x0 = o.x + 1.0 + theme::SPURKOPF_B;
    let y = o.y + 1.0 + theme::WERKZEUG_H + theme::LINEAL_H + si as f32 * theme::SPUR_H;
    Rect::from_min_max(pos2(x0 + st.arr.achse.x(c.position) + 1.0, y + 4.0), pos2(x0 + st.arr.achse.x(c.position + c.laenge) - 1.0, y + theme::SPUR_H - 5.0))
}

fn px(h: &Harness<Bild>) -> f32 {
    h.state().arr.achse.px_pro_schlag as f32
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

fn klick(h: &mut Harness<Bild>, pos: Pos2, mods: Modifiers) {
    h.event(Event::ModifiersChanged(mods));
    h.event(Event::PointerMoved(pos));
    h.step();
    druecken(h, pos, true, mods);
    druecken(h, pos, false, mods);
    h.event(Event::ModifiersChanged(Modifiers::default()));
    h.run_steps(2);
}

fn doppelklick(h: &mut Harness<Bild>, pos: Pos2) {
    // Abstand zum letzten Klick, sonst zählt egui einen Dreifachklick
    h.run_steps(30);
    h.event(Event::PointerMoved(pos));
    h.step();
    for _ in 0..2 {
        druecken(h, pos, true, Modifiers::default());
        druecken(h, pos, false, Modifiers::default());
    }
    h.run_steps(2);
}

fn audio(h: &Harness<Bild>, id: &str) -> AudioClip {
    match &b::clip(&h.state().p, id).unwrap().inhalt {
        ClipInhalt::Audio(a) => a.clone(),
        _ => panic!("kein Audioclip"),
    }
}

/// Oberkante des Clipkörpers (unter dem Kopf mit dem Namen): dort sitzen Blenden- und Pegelgriff.
fn koerper_oben(cr: Rect) -> f32 {
    cr.min.y + kopf_h(cr)
}

#[test]
fn ausblende_ziehen_und_rueckgaengig() {
    let (mut h, a1, _, _) = harness();
    let cr = clip_rect(&h, &a1);
    let von = pos2(cr.max.x - ECKE, koerper_oben(cr));
    let nach = von - vec2(2.0 * px(&h), 0.0);
    ziehen(&mut h, von, nach, Modifiers::default());
    let a = audio(&h, &a1);
    assert!((a.ausblenden - 2.0).abs() < 0.05, "Ausblenden {}", a.ausblenden);
    assert_eq!(a.einblenden, 0.0);
    let c = b::clip(&h.state().p, &a1).unwrap();
    assert_eq!((c.position, c.laenge), (4.0, 8.0), "Lage und Länge bleiben");
    assert_eq!(h.state().verlauf.schritte().0, 1, "Ziehen = ein Undo-Schritt");
    let st = h.state_mut();
    assert!(st.verlauf.zurueck(&mut st.p));
    assert_eq!(audio(&h, &a1).ausblenden, 0.0, "rückgängig");
}

#[test]
fn einblende_ziehen_doppelklick_entfernt() {
    let (mut h, a1, _, _) = harness();
    let cr = clip_rect(&h, &a1);
    let von = pos2(cr.min.x + ECKE, koerper_oben(cr));
    let q = px(&h);
    ziehen(&mut h, von, von + vec2(1.5 * q, 0.0), Modifiers::default());
    let a = audio(&h, &a1);
    assert!((a.einblenden - 1.5).abs() < 0.05, "Einblenden {}", a.einblenden);
    // der Griff sitzt jetzt am Ende der Blende; Doppelklick entfernt sie
    let cr = clip_rect(&h, &a1);
    let griff = pos2(cr.min.x + a.einblenden as f32 * px(&h), koerper_oben(cr));
    doppelklick(&mut h, griff);
    assert_eq!(audio(&h, &a1).einblenden, 0.0);
    assert!(h.state().aktionen.iter().all(|a| !matches!(a, Aktion::EditorOeffnen(_))), "Doppelklick auf den Griff öffnet nicht den Editor");
}

#[test]
fn pegel_ziehen_mehrfachauswahl_relativ() {
    let (mut h, a1, a2, m) = harness();
    // zweiten Clip vorher auf −4 dB, dann beide auswählen (Klick, Umschalt-Klick)
    if let ClipInhalt::Audio(a) = &mut b::clip_mut(&mut h.state_mut().p, &a2).unwrap().inhalt {
        a.pegel_db = -4.0;
    }
    let (c1, c2) = (clip_rect(&h, &a1), clip_rect(&h, &a2));
    klick(&mut h, pos2(c1.center().x, c1.max.y - 8.0), Modifiers::default());
    klick(&mut h, pos2(c2.center().x, c2.max.y - 8.0), Modifiers { shift: true, ..Default::default() });
    assert_eq!(h.state().auswahl.clips.len(), 2);
    let schritte = h.state().verlauf.schritte().0;
    // Pegelgriff oben in der Mitte: 24 Punkte nach unten = −6 dB
    let von = pos2(c1.center().x, koerper_oben(c1));
    ziehen(&mut h, von, von + vec2(0.0, 24.0), Modifiers::default());
    assert_eq!(audio(&h, &a1).pegel_db, -6.0);
    assert_eq!(audio(&h, &a2).pegel_db, -10.0, "relativ zum eigenen Wert");
    assert_eq!(h.state().verlauf.schritte().0, schritte + 1);
    let c = b::clip(&h.state().p, &a1).unwrap();
    assert_eq!((c.position, c.laenge), (4.0, 8.0), "Pegelgriff verschiebt nicht");
    // MIDI-Clip hat keinen Pegelgriff: dort verschiebt das Ziehen wie bisher
    let mc = clip_rect(&h, &m);
    let von = pos2(mc.center().x, koerper_oben(mc));
    let q = px(&h);
    ziehen(&mut h, von, von + vec2(4.0 * q, 0.0), Modifiers::default());
    assert_eq!(b::clip(&h.state().p, &m).unwrap().position, 20.0);
    // Doppelklick auf den Pegelgriff: 0 dB (der Klick wählt den Clip allein aus, wie in Logic)
    doppelklick(&mut h, pos2(c2.center().x, koerper_oben(c2)));
    assert_eq!((audio(&h, &a1).pegel_db, audio(&h, &a2).pegel_db), (-6.0, 0.0));
}

#[test]
fn loop_oben_rechts_laenge_unten_rechts() {
    let (mut h, _, _, m) = harness();
    let cr = clip_rect(&h, &m);
    // obere Hälfte der rechten Kante: Loop über zwei weitere Durchgänge (8 → 24 Schläge)
    let von = pos2(cr.max.x - 2.0, cr.min.y + 6.0);
    let q = px(&h);
    ziehen(&mut h, von, von + vec2(16.0 * q, 0.0), Modifiers::default());
    let c = b::clip(&h.state().p, &m).unwrap().clone();
    assert_eq!(c.laenge, 24.0, "auf das Raster gezogen");
    assert_eq!(c.schleife.map(|s| (s.laenge, s.versatz)), Some((8.0, 0.0)));
    assert_eq!(c.inhalt, projekt().0.spuren[1].clips[0].inhalt, "Inhalt nicht kopiert");
    assert_eq!(h.state().verlauf.schritte().0, 1);
    // untere Hälfte bleibt die Länge: kürzen schneidet Wiederholungen ab, der Loop bleibt
    let cr = clip_rect(&h, &m);
    let von = pos2(cr.max.x - 2.0, cr.max.y - 6.0);
    let q = px(&h);
    ziehen(&mut h, von, von - vec2(4.0 * q, 0.0), Modifiers::default());
    let c = b::clip(&h.state().p, &m).unwrap().clone();
    assert_eq!((c.laenge, c.schleife.map(|s| s.laenge)), (20.0, Some(8.0)));
    // Länge eines Durchgangs an der ersten Grenze (Schlag 24) unten: auf 4 Schläge
    let cr = clip_rect(&h, &m);
    let grenze = cr.min.x + 8.0 * px(&h);
    let von = pos2(grenze, cr.max.y - 6.0);
    let q = px(&h);
    ziehen(&mut h, von, von - vec2(4.0 * q, 0.0), Modifiers::default());
    let c = b::clip(&h.state().p, &m).unwrap().clone();
    assert_eq!((c.position, c.laenge, c.schleife.map(|s| s.laenge)), (16.0, 20.0, Some(4.0)));
    // Loop-Griff zurück an das Ende des ersten Durchgangs: Loop aufgehoben
    let cr = clip_rect(&h, &m);
    let von = pos2(cr.max.x - 2.0, cr.min.y + 6.0);
    let q = px(&h);
    ziehen(&mut h, von, pos2(cr.min.x + 4.0 * q, von.y), Modifiers::default());
    let c = b::clip(&h.state().p, &m).unwrap().clone();
    assert_eq!((c.laenge, c.schleife), (4.0, None));
    assert_eq!(h.state().verlauf.schritte().0, 4);
}

#[test]
fn audio_loop_und_blende_zusammen() {
    let (mut h, a1, _, _) = harness();
    let cr = clip_rect(&h, &a1);
    // Loop an der oberen rechten Kante, unterhalb des Blendengriffs gegriffen
    let von = pos2(cr.max.x - 2.0, koerper_oben(cr) + 10.0);
    assert!(von.y < cr.center().y);
    let q = px(&h);
    ziehen(&mut h, von, von + vec2(4.0 * q, 0.0), Modifiers::default());
    let c = b::clip(&h.state().p, &a1).unwrap().clone();
    assert_eq!((c.laenge, c.schleife.map(|s| s.laenge)), (12.0, Some(8.0)));
    // Ausblende am Ende des ganzen Clips (nach den Wiederholungen)
    let cr = clip_rect(&h, &a1);
    let von = pos2(cr.max.x - ECKE, koerper_oben(cr));
    let q = px(&h);
    ziehen(&mut h, von, von - vec2(1.0 * q, 0.0), Modifiers::default());
    assert!((audio(&h, &a1).ausblenden - 1.0).abs() < 0.05);
    assert_eq!(b::clip(&h.state().p, &a1).unwrap().laenge, 12.0);
}

/// Doppelklick in die Clipmitte öffnet weiter den Editor (die Griffe stören nicht).
#[test]
fn doppelklick_mitte_oeffnet_editor() {
    let (mut h, a1, _, _) = harness();
    let cr = clip_rect(&h, &a1);
    doppelklick(&mut h, pos2(cr.center().x, cr.max.y - 8.0));
    assert!(h.state().aktionen.iter().any(|a| matches!(a, Aktion::EditorOeffnen(id) if *id == a1)));
}

/// Feld „Lautstärke“ im unteren Reiter „Editor“: senkrecht ziehen ändert alle gewählten
/// Audioclips relativ, Anzeige mit echtem Minus, Doppelklick 0 dB.
#[test]
fn lautstaerke_feld_im_editor() {
    use egui_kittest::kittest::Queryable;
    use osynth::audioeditor::AudioEditor;
    struct Ed {
        ed: AudioEditor,
        p: Projekt,
        id: String,
        auswahl: Vec<String>,
        eingerichtet: bool,
    }
    let (mut p, a1, a2, _) = projekt();
    if let ClipInhalt::Audio(a) = &mut b::clip_mut(&mut p, &a2).unwrap().inhalt {
        a.pegel_db = -4.0;
    }
    let ed = Ed { ed: AudioEditor::default(), p, id: a1.clone(), auswahl: vec![a1.clone(), a2.clone()], eingerichtet: false };
    let mut h = Harness::builder().with_size(vec2(1600.0, 60.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, e: &mut Ed| {
            if !e.eingerichtet {
                theme::einrichten(ui.ctx());
                e.eingerichtet = true;
            }
            let r = ui.max_rect();
            e.ed.kopfleiste(ui, r, &mut e.p, &e.id, &e.auswahl);
        },
        ed,
    );
    h.run_steps(2);
    let db = |h: &Harness<Ed>, id: &str| match &b::clip(&h.state().p, id).unwrap().inhalt {
        ClipInhalt::Audio(a) => a.pegel_db,
        _ => unreachable!(),
    };
    let feld = h.query_by_label("0,0 dB").expect("Feld mit 0,0 dB").rect().center();
    // 12 Punkte nach unten = 6 Schritte à 0,5 dB
    h.event(Event::PointerMoved(feld));
    h.step();
    h.event(Event::PointerButton { pos: feld, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    for i in 1..=6 {
        h.event(Event::PointerMoved(feld + vec2(0.0, 2.0 * i as f32)));
        h.step();
    }
    let unten = feld + vec2(0.0, 12.0);
    h.event(Event::PointerButton { pos: unten, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
    let (x1, x2) = (db(&h, &a1), db(&h, &a2));
    assert!(x1 < -1.0 && x1 >= -3.0, "erster Clip {x1}");
    assert!((x2 - (-4.0 + x1)).abs() < 1e-9, "relativ: {x2} statt {}", -4.0 + x1);
    let text = osynth::clipgriffe::pegel_text(x1);
    assert!(text.starts_with('−'), "echtes Minus: {text}");
    let feld = h.query_by_label(&text).expect("Anzeige folgt").rect().center();
    // Doppelklick: 0 dB für beide
    h.run_steps(30);
    for _ in 0..2 {
        for an in [true, false] {
            h.event(Event::PointerButton { pos: feld, button: PointerButton::Primary, pressed: an, modifiers: Modifiers::NONE });
            h.step();
        }
    }
    h.run_steps(2);
    assert_eq!((db(&h, &a1), db(&h, &a2)), (0.0, 0.0));
}
