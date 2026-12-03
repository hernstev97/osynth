//! Tests für Alt-Fein-Trim ohne Raster & ohne Mindestschrittweite (OSY-226):
//! - Arrangement: Clip-Anfang & Clip-Ende mit Alt bei starkem Zoom stufenlos trimmen (auch < MIN_CLIP),
//!   Audio-Samplegrenze (`versatz_s >= 0`) wahren, kein Duplizieren an Kanten, Undo/Redo.
//! - Pianoroll: MIDI-Noten Anfangs- & Endkante mit Alt völlig frei zwischen Rasterlinien trimmen
//!   (auch < Raster-Schrittweite & < MIN_NOTE), Undo/Redo.
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use osynth::aktion::Aktion;
use osynth::arrangement::{ArrDaten, Arrangement};
use osynth::pianoroll::{Pianoroll, RollDaten};
use osynth::raster::Raster;
use osynth::verlauf::Verlauf;
use osynth::wellenform::Wellenformen;
use osynth::zustand::Auswahl;
use osynth::{bearbeiten as b, theme};
use osynth_engine::Status;
use osynth_modell::{AudioClip, ClipInhalt, Inhalt, MidiClip, Note, Projekt, SampleVerweis, SpurArt};

struct Bild {
    arr: Arrangement,
    roll: Pianoroll,
    p: Projekt,
    st: Status,
    auswahl: Auswahl,
    aktionen: Vec<Aktion>,
    wellen: Wellenformen,
    verlauf: Verlauf,
    rolle: bool,
    rect: Rect,
}

fn harness(rolle: bool) -> (Harness<'static, Bild>, String) {
    let mut p = Projekt::neu("FeinTrim", 120.0);
    let sa = p.spur_hinzufuegen("Audio", SpurArt::Audio);
    let mut ac = AudioClip::neu(SampleVerweis { datei: "kick.wav".into(), inhalt: Inhalt::von_bytes(b"audio"), bytes: 1000 });
    ac.versatz_s = 0.5;
    let audio_id = sa.clip_hinzufuegen("Kick", 4.0, 2.0, ClipInhalt::Audio(ac)).id.clone();

    let sm = p.spur_hinzufuegen("Synth", SpurArt::Midi);
    let noten = vec![Note { tonhoehe: 60, start: 1.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false }];
    let midi_id = sm.clip_hinzufuegen("Lead", 4.0, 4.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() })).id.clone();

    let mut arr = Arrangement::default();
    arr.raster.an = true;
    arr.raster.wert = Raster::Viertel; // grobes 1/4-Raster, damit Raster-Umgehung eindeutig auffällt
    arr.achse.px_pro_schlag = 400.0; // starker Zoom!
    arr.achse.links = 3.5;

    let mut roll = Pianoroll::default();
    roll.oeffnen(&midi_id);
    roll.raster.an = true;
    roll.raster.wert = Raster::Viertel;
    roll.achse.px_pro_schlag = 400.0;
    roll.achse.links = 4.0;

    let bild = Bild {
        arr,
        roll,
        verlauf: Verlauf::neu(&p),
        p,
        st: Status::default(),
        auswahl: Auswahl::default(),
        aktionen: Vec::new(),
        wellen: Wellenformen::default(),
        rolle,
        rect: Rect::NOTHING,
    };
    let mut h = Harness::builder().with_size(vec2(1600.0, 700.0)).with_context_setup(|ctx| theme::einrichten(ctx)).build_ui_state(
        |ui, b: &mut Bild| {
            let rect = ui.max_rect();
            b.rect = rect;
            if b.rolle {
                b.roll.zeichnen(ui, rect, RollDaten { projekt: &mut b.p, status: &b.st, aktionen: &mut b.aktionen });
            } else {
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
            }
            let haelt = ui.input(|i| i.pointer.any_down());
            b.verlauf.bild_ende(&b.p, haelt);
        },
        bild,
    );
    h.run_steps(3);
    (h, if rolle { midi_id } else { audio_id })
}

fn ziehen_mit(h: &mut Harness<Bild>, von: Pos2, nach: Pos2, mods: Modifiers) {
    h.event(Event::ModifiersChanged(mods));
    h.event(Event::PointerMoved(von));
    h.step();
    h.event(Event::PointerButton { pos: von, button: PointerButton::Primary, pressed: true, modifiers: mods });
    h.step();
    for i in 1..=10 {
        h.event(Event::PointerMoved(von + (nach - von) * (i as f32 / 10.0)));
        h.step();
    }
    h.event(Event::PointerButton { pos: nach, button: PointerButton::Primary, pressed: false, modifiers: mods });
    h.step();
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(2);
}

fn arr_punkt(h: &Harness<Bild>, spur: usize, s: f64, y_offset: f32) -> Pos2 {
    let a = &h.state().arr;
    let o = h.state().rect.min;
    let x0 = o.x + 1.0 + theme::SPURKOPF_B;
    let y0 = o.y + 1.0 + theme::WERKZEUG_H + theme::LINEAL_H;
    pos2(x0 + a.achse.x(s), y0 + spur as f32 * theme::SPUR_H + y_offset)
}

fn roll_punkt(h: &Harness<Bild>, s: f64, ton: u8) -> Pos2 {
    let r = &h.state().roll;
    let o = h.state().rect.min;
    let x0 = o.x + osynth::pianoroll::KLAVIATUR_B;
    let y0 = o.y + osynth::pianoroll::LINEAL_H;
    pos2(x0 + r.achse.x(s), y0 + (r.oben - ton as f32 - 1.0) * r.zeile_h + r.zeile_h / 2.0)
}

#[test]
fn arrangement_clip_alt_fein_trim_links_und_rechts_ohne_raster_und_mindestschritt() {
    let (mut h, id) = harness(false);
    // Clip bei [4.0, 6.0], Magnet = 1/4 AN, starker Zoom = 400 px/Schlag
    // 1. Rechte Kante mit Alt von 6.0 auf 4.03 ziehen (weniger als MIN_CLIP = 0.0625 UND weit neben 1/4-Raster!)
    let von = arr_punkt(&h, 0, 6.0, theme::SPUR_H * 0.75) - vec2(2.0, 0.0);
    let nach = arr_punkt(&h, 0, 4.03, theme::SPUR_H * 0.75);
    ziehen_mit(&mut h, von, nach, Modifiers::ALT);
    let c = b::clip(&h.state().p, &id).unwrap();
    assert_eq!(h.state().p.spuren[0].clips.len(), 1, "Alt-Trim an Kante darf Clip nicht kopieren");
    assert!(c.laenge < b::MIN_CLIP, "Alt-Fein-Trim muss künstliche MIN_CLIP-Grenze aufheben: {}", c.laenge);
    assert!((c.laenge - 0.03).abs() < 0.01, "Erwartet ~0.03 Schläge, erhalten {}", c.laenge);

    // Undo stellt ursprüngliche Cliplänge (2.0) wieder her
    {
        let st = h.state_mut();
        assert!(st.verlauf.zurueck(&mut st.p));
    }
    h.run_steps(2);
    assert!((b::clip(&h.state().p, &id).unwrap().laenge - 2.0).abs() < 1e-6);

    // 2. Linke Kante mit Alt von 4.0 auf 4.073 ziehen (neben 1/4-Raster)
    let von_l = arr_punkt(&h, 0, 4.0, theme::SPUR_H * 0.5) + vec2(2.0, 0.0);
    let nach_l = arr_punkt(&h, 0, 4.073, theme::SPUR_H * 0.5);
    ziehen_mit(&mut h, von_l, nach_l, Modifiers::ALT);
    let c = b::clip(&h.state().p, &id).unwrap();
    assert!((c.position - 4.073).abs() < 0.01, "Linke Kante mit Alt stufenlos: {}", c.position);
    assert!((c.position + c.laenge - 6.0).abs() < 1e-6, "Ende bleibt stehen");
    if let ClipInhalt::Audio(a) = &c.inhalt {
        assert!(a.versatz_s > 0.5, "Sample-Versatz wandert mit: {}", a.versatz_s);
    }

    // 3. Audio-Grenze (versatz_s >= 0) bleibt gewahrt, auch beim Alt-Trim weit nach links
    let mut c_test = b::clip(&h.state().p, &id).unwrap().clone();
    b::anfang_setzen_fein(&mut c_test, 0.0, 120.0);
    if let ClipInhalt::Audio(a) = &c_test.inhalt {
        assert!(a.versatz_s >= 0.0, "versatz_s darf nie negativ werden");
    }
}

#[test]
fn pianoroll_note_alt_fein_trim_links_und_rechts_ohne_raster() {
    let (mut h, id) = harness(true);
    // Clip beginnt bei Schlag 4.0; Note bei Clip-Zeit [1.0, 2.0] = absolut [5.0, 6.0]; Magnet = 1/4 AN
    // 1. Rechte Kante mit Alt (Griff 2 px = 0.005 Schläge links vom Rand -> Ziel 5.004 ergibt ~0.009 < MIN_NOTE!)
    let von_r = roll_punkt(&h, 6.0, 60) - vec2(2.0, 0.0);
    let nach_r = roll_punkt(&h, 5.004, 60);
    ziehen_mit(&mut h, von_r, nach_r, Modifiers::ALT);
    let n = match &b::clip(&h.state().p, &id).unwrap().inhalt {
        ClipInhalt::Midi(m) => {
            assert_eq!(m.noten.len(), 1, "Alt-Trim an Notenkante darf Note nicht kopieren");
            m.noten[0]
        }
        _ => panic!(),
    };
    assert!(n.laenge < b::MIN_NOTE, "Alt-Fein-Trim muss kürzer als MIN_NOTE erlauben: {}", n.laenge);
    assert!((n.laenge - 0.009).abs() < 0.006, "Erwartet ~0.009 Schläge, erhalten {}", n.laenge);

    // Undo stellt ursprüngliche Note [1.0, 1.0] wieder her
    {
        let st = h.state_mut();
        assert!(st.verlauf.zurueck(&mut st.p));
    }
    h.run_steps(2);
    let n0 = match &b::clip(&h.state().p, &id).unwrap().inhalt {
        ClipInhalt::Midi(m) => m.noten[0],
        _ => panic!(),
    };
    assert!((n0.laenge - 1.0).abs() < 1e-6);

    // 2. Linke Kante mit Alt von absolut 5.0 auf 5.137 ziehen (frei zwischen 1/4-Rasterlinien)
    let von_l = roll_punkt(&h, 5.0, 60) + vec2(2.0, 0.0);
    let nach_l = roll_punkt(&h, 5.137, 60);
    ziehen_mit(&mut h, von_l, nach_l, Modifiers::ALT);
    let n = match &b::clip(&h.state().p, &id).unwrap().inhalt {
        ClipInhalt::Midi(m) => m.noten[0],
        _ => panic!(),
    };
    assert!((n.start - 1.137).abs() < 0.01, "Noten-Anfang mit Alt frei zwischen Linien: {}", n.start);
    assert!(((n.start + n.laenge) - 2.0).abs() < 1e-6, "Noten-Ende bleibt fest");
}
