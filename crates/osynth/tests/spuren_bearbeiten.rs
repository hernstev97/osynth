//! Paket S, Bedientests: Ausschneiden (OSY-7), Spuren umsortieren (OSY-8), Spuren
//! duplizieren (OSY-9). Echte App, Engine ohne Audio-Gerät, simulierte Maus und Tastatur.
mod hilfe;
use eframe::egui::{Event, Key, Modifiers};
use hilfe::{STRG, app};

#[test]
fn ausschneiden_mit_strg_x() {
    let mut a = app();
    a.spur("MIDI-Spur");
    a.midi_clip(0, 4.0);
    assert_eq!(a.clips(), 1);
    let p = a.in_spur(0, 5.0);
    a.klick(p);
    assert_eq!(a.app().auswahl().clips.len(), 1, "Clip nicht ausgewählt");

    // Strg+X so, wie egui-winit es meldet (Ereignis „Cut“): Clip weg
    a.ereignis(Event::Cut);
    assert_eq!(a.clips(), 0, "Strg+X hat nicht ausgeschnitten");
    assert!(a.app().auswahl().clips.is_empty());

    // Strg+V fügt ihn am Playhead (Anfang) wieder ein
    a.ereignis(Event::Paste("OSYNTH: 1 Clip".into()));
    assert_eq!(a.clips(), 1, "Einfügen nach Ausschneiden");
    assert_eq!(a.app().projekt().spuren[0].clips[0].position, 0.0);

    // als Taste (Strg+X) geht es auch; Strg+Z bringt den Clip zurück
    a.taste(Key::X, STRG);
    assert_eq!(a.clips(), 0, "Strg+X als Taste");
    a.taste(Key::Z, STRG);
    assert_eq!(a.clips(), 1, "Rückgängig nach Ausschneiden");

    // X allein bleibt der Mixer und schneidet nichts aus
    let p = a.in_spur(0, 0.5);
    a.klick(p);
    a.taste(Key::X, Modifiers::NONE);
    assert_eq!(a.clips(), 1, "X allein darf nicht ausschneiden");
}
