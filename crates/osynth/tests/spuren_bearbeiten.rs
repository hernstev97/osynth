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

#[test]
fn spur_duplizieren() {
    let mut a = app();
    a.spur("MIDI-Spur");
    a.spur("Audiospur");
    a.midi_clip(0, 4.0);
    let p = a.kopf(0);
    a.klick(p);
    assert_eq!(a.app().auswahl().spur.as_deref(), Some(a.app().projekt().spuren[0].id.as_str()));

    // Strg+D: Kopie ohne Clips direkt darunter, ausgewählt
    a.taste(Key::D, STRG);
    assert_eq!(a.spurnamen(), ["MIDI 1", "MIDI 1 (Kopie)", "Audio 1"]);
    let p0 = a.app().projekt().spuren[0].clone();
    let p1 = a.app().projekt().spuren[1].clone();
    assert!(p1.clips.is_empty());
    assert_ne!(p1.id, p0.id);
    assert_eq!(p1.art, p0.art);
    assert_eq!(p1.kanal, p0.kanal, "Einstellungen (ohne Plugins) gleich");
    assert_eq!(a.app().auswahl().spur.as_deref(), Some(p1.id.as_str()));

    // Rechtsklick auf den Spurkopf: „Spur mit Clips duplizieren“
    let p = a.kopf(0);
    a.rechtsklick(p);
    a.klick_auf("Spur mit Clips duplizieren");
    assert_eq!(a.spurnamen(), ["MIDI 1", "MIDI 1 (Kopie 2)", "MIDI 1 (Kopie)", "Audio 1"]);
    let k = &a.app().projekt().spuren[1];
    assert_eq!(k.clips.len(), 1);
    assert_ne!(k.clips[0].id, a.app().projekt().spuren[0].clips[0].id);

    // Rückgängig nimmt die Kopie wieder weg
    a.taste(Key::Z, STRG);
    assert_eq!(a.spurnamen(), ["MIDI 1", "MIDI 1 (Kopie)", "Audio 1"]);
}

#[test]
fn spuren_umsortieren() {
    let mut a = app();
    for _ in 0..3 {
        a.spur("Audiospur");
    }
    a.spur("MIDI-Spur");
    // „+“ legt hinter der gewählten Spur an: Reihenfolge prüfen
    let start = a.spurnamen();
    assert_eq!(start.len(), 4);

    // Spur 0 am Kopf in die untere Hälfte von Spur 2 ziehen → landet hinter Spur 2
    let von = a.kopf(0);
    let ziel_r = a.app().arrangement().kopf_lage(2).unwrap();
    let ziel = eframe::egui::pos2(von.x, ziel_r.max.y - 8.0);
    a.ziehen(von, ziel, 8);
    assert_eq!(a.spurnamen(), [start[1].clone(), start[2].clone(), start[0].clone(), start[3].clone()], "Reihenfolge nach dem Ziehen");
    // Mixer-Reihenfolge = Projektreihenfolge (mixer.rs zeichnet projekt.spuren in Reihenfolge)

    // Rückgängig in einem Schritt
    a.taste(Key::Z, STRG);
    assert_eq!(a.spurnamen(), start, "Rückgängig");

    // Ziehen am Fader des Spurkopfs verschiebt keine Spur, sondern ändert die Lautstärke
    let r = a.app().arrangement().kopf_lage(0).unwrap();
    let fader = eframe::egui::pos2(r.center().x, r.min.y + 46.0);
    let db_vorher = a.app().projekt().spuren[0].kanal.lautstaerke_db;
    a.ziehen(fader, fader + eframe::egui::vec2(-40.0, 140.0), 6);
    assert_eq!(a.spurnamen(), start, "Fader-Ziehen hat die Spur verschoben");
    assert_ne!(a.app().projekt().spuren[0].kanal.lautstaerke_db, db_vorher, "Fader hat sich nicht bewegt");

    // Ziehen am unteren Rand ändert die Höhe, nicht die Reihenfolge
    let r = a.app().arrangement().kopf_lage(1).unwrap();
    let rand = eframe::egui::pos2(r.min.x + 100.0, r.max.y - 1.0);
    a.ziehen(rand, rand + eframe::egui::vec2(0.0, 30.0), 6);
    assert_eq!(a.spurnamen(), start, "Höhe ziehen hat die Spur verschoben");
    assert!(a.app().projekt().spuren[1].hoehe.is_some_and(|h| h > 80.0), "Höhe: {:?}", a.app().projekt().spuren[1].hoehe);

    // ganz nach oben ziehen
    let von = a.kopf(3);
    let oben = a.app().arrangement().kopf_lage(0).unwrap();
    a.ziehen(von, eframe::egui::pos2(von.x, oben.min.y + 4.0), 8);
    assert_eq!(a.spurnamen()[0], start[3]);
    let _ = Modifiers::NONE;
}
