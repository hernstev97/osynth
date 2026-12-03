//! Prüfdurchgang 1.12.2026 (Auftrag 0280), OSY-78: Passen alle 128 Tonhöhen in die Pianoroll
//! (großer Monitor, Editor hochgezogen, Zeilen klein gezoomt), darf das Mausrad nichts kaputt
//! machen. Vorher brach `f32::clamp` ab, weil die untere Grenze über der oberen lag.
//! Echte App, Engine ohne Audio-Gerät, nie hörbar.
mod pruefhilfe;
use eframe::egui::{self, Key, Modifiers, pos2, vec2};
use osynth_modell::*;
use pruefhilfe::*;

/// Auf dem großen Monitor (DP-2, 2259 × 1271 Punkte) den Editor ganz hochziehen, die Zeilen der
/// Pianoroll ganz klein zoomen: Alle 128 Tonhöhen sind zu sehen. Dann am Mausrad drehen.
#[test]
fn pianoroll_mit_allen_tonhoehen_und_mausrad() {
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten_mit(tmp.path(), vec2(2259.0, 1271.0));
    a.spur("MIDI-Spur");
    a.h.state_mut().einstellen(|p, _, _| {
        let noten = vec![Note { tonhoehe: 60, start: 0.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false }];
        p.spuren[0].clip_hinzufuegen("Clip", 0.0, 8.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
    });
    a.schritte(2);
    let p = a.in_spur(0, 2.0);
    a.doppelklick(p);
    assert!(a.app().pianoroll().clip.is_some(), "Editor offen");
    // Trenner zwischen Arrangement und Editor suchen (dort zeigt der Zeiger „Höhe ändern“) und
    // ganz nach oben ziehen
    let editor_mitte = pos2(1200.0, 1100.0);
    let trenner = (100..420).map(|i| 3.0 * i as f32).find(|y| {
        a.hin(pos2(1200.0, *y));
        a.schritte(1);
        a.h.output().platform_output.cursor_icon == egui::CursorIcon::ResizeVertical
    });
    let y = trenner.expect("Trenner zwischen Arrangement und Editor");
    a.ziehen(pos2(1200.0, y + 1.0), pos2(1200.0, 80.0));
    // Zeilen ganz klein zoomen (Strg+Umschalt+Rad), dann ohne Taste drehen
    for _ in 0..30 {
        a.mausrad(editor_mitte, -3.0, STRG_UMSCHALT);
    }
    assert!(a.app().pianoroll().zeile_h <= osynth::pianoroll::ZEILE_MIN + 0.01, "Zeilenhöhe am Anschlag: {}", a.app().pianoroll().zeile_h);
    for zeilen in [-3.0, 3.0, -1.0, 1.0] {
        a.mausrad(editor_mitte, zeilen, Modifiers::NONE);
    }
    a.taste(Key::Z, Modifiers::NONE);
    a.mausrad(editor_mitte, 3.0, Modifiers::SHIFT);
    assert!(a.app().pianoroll().clip.is_some());
}
