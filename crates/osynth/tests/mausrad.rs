//! OSY-56 (Steven, 30.11.): Strg+Rad zoomt waagrecht, Strg+Alt+Rad (und Strg+Umschalt+Rad)
//! zoomt senkrecht, in Arrangement und Pianoroll. Die Ereignisse gehen durch egui wie in der
//! echten App (dort wird aus Strg+Rad ein Zoomfaktor). Engine ohne Audio-Gerät, nie hörbar.
mod hilfe;
use eframe::egui::{self, Event, Key, Modifiers, Pos2, vec2};
use hilfe::{STRG, app};

fn rad(a: &mut hilfe::Probe, p: Pos2, mods: Modifiers) {
    rad_um(a, p, mods, 1.0);
}

fn rad_um(a: &mut hilfe::Probe, p: Pos2, mods: Modifiers, dy: f32) {
    a.hin(p);
    // gedrückte Tasten wie in der echten App (egui-winit setzt sie im RawInput)
    a.ereignis(Event::ModifiersChanged(mods));
    for _ in 0..3 {
        a.ereignis(Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, dy), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: mods });
    }
    // geglättetes Rad: ein paar Bilder laufen lassen
    a.schritte(20);
    a.ereignis(Event::ModifiersChanged(Modifiers::NONE));
    a.schritte(2);
}

const STRG_ALT: Modifiers = Modifiers { alt: true, ..STRG };
const STRG_UMSCHALT: Modifiers = Modifiers { shift: true, ..STRG };

#[test]
fn arrangement_strg_rad_zoomt_waagrecht_mit_alt_senkrecht() {
    let mut a = app();
    a.spur("MIDI-Spur");
    let p = a.in_spur(0, 6.0);
    let (x0, v0) = (a.app().arrangement().achse.px_pro_schlag, a.app().arrangement().v_zoom);
    rad(&mut a, p, STRG);
    let (x1, v1) = (a.app().arrangement().achse.px_pro_schlag, a.app().arrangement().v_zoom);
    assert!(x1 > x0 * 1.05, "Strg+Rad zoomt nicht waagrecht: {x0} → {x1}");
    assert_eq!(v1, v0, "Strg+Rad darf nicht senkrecht zoomen");
    rad(&mut a, p, STRG_ALT);
    let (x2, v2) = (a.app().arrangement().achse.px_pro_schlag, a.app().arrangement().v_zoom);
    assert!(v2 > v1 * 1.05, "Strg+Alt+Rad zoomt nicht senkrecht: {v1} → {v2}");
    assert_eq!(x2, x1, "Strg+Alt+Rad darf nicht waagrecht zoomen");
    rad(&mut a, p, STRG_UMSCHALT);
    let (x3, v3) = (a.app().arrangement().achse.px_pro_schlag, a.app().arrangement().v_zoom);
    assert!(v3 > v2 * 1.02 || v3 == osynth::arrangement::V_ZOOM_MAX, "Strg+Umschalt+Rad zoomt nicht senkrecht: {v2} → {v3}");
    assert_eq!(x3, x2);
}

#[test]
fn pianoroll_strg_rad_zoomt_waagrecht_mit_alt_senkrecht() {
    let mut a = app();
    a.spur("MIDI-Spur");
    a.midi_clip(0, 1.0);
    a.taste(Key::P, Modifiers::NONE);
    a.schritte(4);
    let g = a.app().pianoroll().gitter();
    let p = g.center();
    let (x0, z0) = (a.app().pianoroll().achse.px_pro_schlag, a.app().pianoroll().zeile_h);
    rad(&mut a, p, STRG);
    let (x1, z1) = (a.app().pianoroll().achse.px_pro_schlag, a.app().pianoroll().zeile_h);
    assert!(x1 > x0 * 1.05, "Strg+Rad zoomt in der Pianoroll nicht waagrecht: {x0} → {x1}");
    assert_eq!(z1, z0);
    rad(&mut a, p, STRG_ALT);
    let (x2, z2) = (a.app().pianoroll().achse.px_pro_schlag, a.app().pianoroll().zeile_h);
    assert!(z2 > z1 * 1.05, "Strg+Alt+Rad zoomt in der Pianoroll nicht senkrecht: {z1} → {z2}");
    assert_eq!(x2, x1);
}

/// Ohne Strg scrollt das Rad (bisher kam über der Spurfläche gar kein Rad an).
#[test]
fn arrangement_rad_scrollt() {
    let mut a = app();
    a.spur("MIDI-Spur");
    for _ in 0..6 {
        a.taste(Key::ArrowRight, STRG);
    }
    let p = a.in_spur(0, 2.0);
    let l0 = a.app().arrangement().achse.links;
    rad_um(&mut a, p, Modifiers::SHIFT, -3.0);
    let l1 = a.app().arrangement().achse.links;
    assert!(l1 > l0, "Umschalt+Rad scrollt nicht waagrecht: {l0} → {l1}");
}
