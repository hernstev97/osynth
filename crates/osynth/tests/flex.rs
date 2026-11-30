//! Flex Time (OSY-55) im Audio-Editor mit simulierter Maus (egui_kittest, ohne Ton):
//! Schalter „Flex“, Klick oben an einer Transiente (Marker plus Anker), Klick unten (ein
//! Marker), Ziehen mit Raster und mit Alt+Umschalt frei, Grenzen an den Nachbarn, Anker an den
//! Clipkanten, Doppelklick entfernt, alles rückgängig zu machen.
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::aktion::Aktion;
use osynth::audioeditor::AudioEditor;
use osynth::flex::{SampleTransienten, transienten_eintragen};
use osynth::verlauf::Verlauf;
use osynth::wellenform::Wellenformen;
use osynth::{bearbeiten as b, theme};
use osynth_engine::Status;
use osynth_modell::{AudioClip, ClipInhalt, FlexMarker, Inhalt, Projekt, SampleVerweis, SpurArt};

const KOPF: f32 = 40.0;

struct Ed {
    ed: AudioEditor,
    p: Projekt,
    id: String,
    wellen: Wellenformen,
    verlauf: Verlauf,
    aktionen: Vec<Aktion>,
    eingerichtet: bool,
    flaeche: Rect,
}

/// Clip 8 Schläge ab Schlag 4, 120 BPM (0,5 s je Schlag), Transienten auf jedem Schlag
/// (0,5 … 3,5 s). `versatz_s` = Anfang im Sample.
fn harness(versatz_s: f64, flex: bool) -> Harness<'static, Ed> {
    let mut p = Projekt::neu("Flex", 120.0);
    let s = SampleVerweis { datei: "gibt-es-nicht.wav".into(), inhalt: Inhalt::von_bytes(b"flex"), bytes: 1 };
    let mut a = AudioClip::neu(s);
    a.quell_tempo = Some(120.0);
    a.versatz_s = versatz_s;
    a.flex = flex;
    let id = p.spur_hinzufuegen("Drums", SpurArt::Audio).clip_hinzufuegen("Beat", 4.0, 8.0, ClipInhalt::Audio(a)).id.clone();
    let ed = Ed { ed: AudioEditor::default(), verlauf: Verlauf::neu(&p), p, id, wellen: Wellenformen::default(), aktionen: Vec::new(), eingerichtet: false, flaeche: Rect::NOTHING };
    let mut h = Harness::builder().with_size(vec2(1600.0, 400.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, e: &mut Ed| {
            if !e.eingerichtet {
                theme::einrichten(ui.ctx());
                let stellen = (1..8).map(|i| (i as f64 * 0.5, 0.8)).collect();
                transienten_eintragen(ui.ctx(), Inhalt::von_bytes(b"flex"), SampleTransienten { dauer_s: 6.0, stellen });
                e.eingerichtet = true;
            }
            let r = ui.max_rect();
            let kopf = Rect::from_min_max(r.min, pos2(r.max.x - 10.0, r.min.y + KOPF));
            e.ed.kopfleiste(ui, kopf, &mut e.p, &e.id, &[]);
            let flaeche = Rect::from_min_max(pos2(r.min.x, r.min.y + KOPF), r.max);
            e.flaeche = flaeche;
            let pfad = |s: &SampleVerweis| std::path::PathBuf::from(&s.datei);
            let mut kind = ui.new_child(eframe::egui::UiBuilder::new().max_rect(flaeche));
            e.ed.zeichnen(&mut kind, flaeche, &mut e.p, &Status::default(), &e.id.clone(), &mut e.wellen, &pfad, &mut e.aktionen);
            let haelt = ui.input(|i| i.pointer.any_down());
            e.verlauf.bild_ende(&e.p, haelt);
        },
        ed,
    );
    h.run_steps(3);
    h
}

fn audio(h: &Harness<Ed>) -> AudioClip {
    match &b::clip(&h.state().p, &h.state().id).unwrap().inhalt {
        ClipInhalt::Audio(a) => a.clone(),
        _ => unreachable!(),
    }
}

/// Clipkörper und Bildschirm-x einer Stelle im Clip (Sekunden Inhalt).
fn cr(h: &Harness<Ed>) -> Rect {
    let e = h.state();
    e.ed.clip_rect(e.flaeche, 4.0, 8.0)
}

fn x_von(h: &Harness<Ed>, inhalt_s: f64) -> f32 {
    let a = audio(h);
    let r = cr(h);
    r.min.x + ((inhalt_s - a.versatz_s) / 0.5 * h.state().ed.achse.px_pro_schlag) as f32
}

fn oben(h: &Harness<Ed>, x: f32) -> Pos2 {
    pos2(x, cr(h).min.y + 12.0)
}

fn unten(h: &Harness<Ed>, x: f32) -> Pos2 {
    pos2(x, cr(h).max.y - 12.0)
}

fn maus(h: &mut Harness<Ed>, p: Pos2, an: bool, mods: Modifiers) {
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: an, modifiers: mods });
    h.step();
}

fn klick(h: &mut Harness<Ed>, p: Pos2) {
    h.event(Event::PointerMoved(p));
    h.step();
    maus(h, p, true, Modifiers::NONE);
    maus(h, p, false, Modifiers::NONE);
    h.run_steps(2);
}

fn ziehen(h: &mut Harness<Ed>, a: Pos2, z: Pos2, mods: Modifiers) {
    if mods != Modifiers::NONE {
        h.event(Event::ModifiersChanged(mods));
    }
    h.event(Event::PointerMoved(a));
    h.step();
    maus(h, a, true, mods);
    for i in 1..=8 {
        h.event(Event::PointerMoved(a + (z - a) * (i as f32 / 8.0)));
        h.step();
    }
    maus(h, z, false, mods);
    if mods != Modifiers::NONE {
        h.event(Event::ModifiersChanged(Modifiers::NONE));
    }
    h.run_steps(2);
}

fn doppelklick(h: &mut Harness<Ed>, p: Pos2) {
    h.run_steps(40); // Abstand zu Klicks davor
    h.event(Event::PointerMoved(p));
    h.step();
    for _ in 0..2 {
        maus(h, p, true, Modifiers::NONE);
        maus(h, p, false, Modifiers::NONE);
    }
    h.run_steps(2);
}

fn paare(a: &AudioClip) -> Vec<(f64, f64)> {
    a.flex_marker.iter().map(|m| ((m.quelle_s * 1e4).round() / 1e4, (m.ziel_s * 1e4).round() / 1e4)).collect()
}

fn zurueck(h: &mut Harness<Ed>) {
    let e = h.state_mut();
    e.verlauf.zurueck(&mut e.p);
    h.run_steps(2);
}

/// Schalter „Flex“ in der Leiste schaltet Flex am Clip; Klick in die obere Hälfte nahe einer
/// Transiente legt dort einen Marker und Anker an den Nachbartransienten an. Ziehen rastet auf
/// 1/16 ein, die Nachbarbereiche werden gestreckt/gestaucht. Jeder Schritt ist rückgängig.
#[test]
fn schalter_marker_oben_und_ziehen_mit_raster() {
    let mut h = harness(0.0, false);
    let knopf = h.query_by_label("Flex").expect("Schalter Flex").rect().center();
    klick(&mut h, knopf);
    assert!(audio(&h).flex, "Flex an");
    // 4 px neben der Transiente bei 1,5 s (Schlag 3 im Clip)
    let x = x_von(&h, 1.5) + 4.0;
    let p = oben(&h, x);
    klick(&mut h, p);
    assert_eq!(paare(&audio(&h)), vec![(1.0, 1.0), (1.5, 1.5), (2.0, 2.0)], "Marker an der Transiente, Anker an den Nachbarn");
    // nach rechts ziehen, um gut eine Sechzehntel: rastet auf 1,625 s (Schlag 3,25)
    let px = h.state().ed.achse.px_pro_schlag as f32;
    let von = oben(&h, x_von(&h, 1.5));
    ziehen(&mut h, von, von + vec2(0.3 * px, 0.0), Modifiers::NONE);
    assert_eq!(paare(&audio(&h)), vec![(1.0, 1.0), (1.5, 1.625), (2.0, 2.0)]);
    // Rückgängig: erst das Ziehen, dann das Anlegen, dann der Schalter
    zurueck(&mut h);
    assert_eq!(paare(&audio(&h)), vec![(1.0, 1.0), (1.5, 1.5), (2.0, 2.0)]);
    zurueck(&mut h);
    assert!(audio(&h).flex_marker.is_empty());
    zurueck(&mut h);
    assert!(!audio(&h).flex);
}

/// Untere Hälfte: ein einzelner Marker an der Maus. Ziehen mit Alt+Umschalt ohne Raster; ohne
/// Nachbarn setzt das Ziehen Anker an Clipanfang und -ende (der Rest des Samples bleibt).
/// Ziehen über einen Nachbarn hinaus bleibt davor stehen.
#[test]
fn marker_unten_frei_ziehen_und_grenzen() {
    let mut h = harness(0.5, true);
    let px = h.state().ed.achse.px_pro_schlag as f32;
    // untere Hälfte bei 1,3 s (keine Transiente nötig)
    let x = x_von(&h, 1.3);
    let q = audio(&h).versatz_s + ((x - cr(&h).min.x) / px) as f64 * 0.5;
    let (a, z) = (unten(&h, x), unten(&h, x + 0.37 * px));
    ziehen(&mut h, a, z, Modifiers { alt: true, shift: true, ..Modifiers::NONE });
    let a = audio(&h);
    let p = paare(&a);
    assert_eq!(p.len(), 3, "Marker und zwei Randanker: {p:?}");
    assert_eq!(p[0], (0.5, 0.5), "Anker am Clipanfang (Versatz 0,5 s)");
    assert_eq!(p[2], (4.5, 4.5), "Anker am Clipende (0,5 s + 8 Schläge)");
    let m = a.flex_marker[1];
    assert!((m.quelle_s - q).abs() < 1e-3, "Marker an der Maus: {} statt {q}", m.quelle_s);
    let frei = m.ziel_s - m.quelle_s;
    assert!((frei - 0.185).abs() < 0.01, "frei gezogen (0,37 Schläge = 0,185 s): {frei}");
    assert!(((m.ziel_s / 0.125).round() * 0.125 - m.ziel_s).abs() > 1e-4, "nicht auf dem Raster: {}", m.ziel_s);
    // weit nach rechts: bleibt vor dem rechten Anker stehen
    let von = unten(&h, x_von(&h, m.ziel_s));
    ziehen(&mut h, von, von + vec2(20.0 * px, 0.0), Modifiers::NONE);
    let z = audio(&h).flex_marker[1].ziel_s;
    assert!(z < 4.5 && z > 4.4, "vor dem Anker bei 4,5 s: {z}");
}

/// Doppelklick auf einen Marker entfernt ihn; Doppelklick auf eine leere Stelle in der oberen
/// Hälfte lässt nichts zurück (der erste Klick legt an, der Doppelklick nimmt alles wieder weg).
#[test]
fn doppelklick_entfernt() {
    let mut h = harness(0.0, true);
    let p = oben(&h, x_von(&h, 2.0));
    klick(&mut h, p);
    assert_eq!(audio(&h).flex_marker.len(), 3);
    let p = oben(&h, x_von(&h, 2.5));
    doppelklick(&mut h, p);
    assert_eq!(paare(&audio(&h)), vec![(1.5, 1.5), (2.0, 2.0)], "Anker bei 2,5 s entfernt");
    let p = oben(&h, x_von(&h, 3.0));
    doppelklick(&mut h, p);
    assert_eq!(paare(&audio(&h)), vec![(1.5, 1.5), (2.0, 2.0)], "neuer Marker samt Ankern wieder weg");
}

/// Mit Flex aus legt ein Klick in den Clip nichts an (er setzt wie bisher die Abspielposition).
#[test]
fn ohne_flex_keine_marker() {
    let mut h = harness(0.0, false);
    let p = oben(&h, x_von(&h, 1.5));
    klick(&mut h, p);
    assert!(audio(&h).flex_marker.is_empty());
    assert!(h.state().aktionen.iter().any(|a| matches!(a, Aktion::Engine(osynth_engine::Befehl::Springen(_)))));
    let _ = FlexMarker { quelle_s: 0.0, ziel_s: 0.0 };
}
