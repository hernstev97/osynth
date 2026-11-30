//! Paket S, OSY-3: Zoom und Bildlauf im Arrangement. Strg+↓/↑ zoomt senkrecht hinein/heraus (Logic), Z zoomt auf
//! die Auswahl bzw. das ganze Projekt (noch einmal Z: zurück), Bildlaufleisten, Mitlaufen.
//! Echte App, Engine ohne Audio-Gerät, simulierte Maus und Tastatur.
mod hilfe;
use eframe::egui::{Key, Modifiers, pos2};
use hilfe::{STRG, app};

#[test]
fn senkrecht_zoomen_mit_strg_pfeil() {
    let mut a = app();
    a.spur("MIDI-Spur");
    let v0 = a.app().arrangement().v_zoom;
    let h0 = a.app().arrangement().spur_lage(0).unwrap().height();
    a.taste(Key::ArrowDown, STRG);
    let v1 = a.app().arrangement().v_zoom;
    assert!(v1 > v0 * 1.2, "Strg+↓ zoomt nicht hinein: {v0} → {v1}");
    assert!(a.app().arrangement().spur_lage(0).unwrap().height() > h0);
    a.taste(Key::ArrowUp, STRG);
    a.taste(Key::ArrowUp, STRG);
    assert!(a.app().arrangement().v_zoom < v0, "Strg+↑ zoomt nicht heraus");
    // Grenzen
    for _ in 0..20 {
        a.taste(Key::ArrowDown, STRG);
    }
    assert_eq!(a.app().arrangement().v_zoom, osynth::arrangement::V_ZOOM_MAX);
    // ↓ ohne Strg wählt weiter die Spur (kein Zoom)
    let v = a.app().arrangement().v_zoom;
    a.taste(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(a.app().arrangement().v_zoom, v);
}

#[test]
fn z_zoomt_auf_auswahl_und_zurueck() {
    let mut a = app();
    a.spur("MIDI-Spur");
    a.spur("MIDI-Spur");
    a.spur("MIDI-Spur");
    a.midi_clip(1, 21.0);
    a.midi_clip(0, 1.0);
    let vorher = (a.app().arrangement().achse, a.app().arrangement().v_zoom);

    // Clip auf Spur 1 (Takt 6) auswählen, Z: der Clip füllt fast die ganze Breite
    let p = a.in_spur(1, 22.0);
    a.klick(p);
    let clips: Vec<_> = a.app().projekt().spuren.iter().map(|s| s.clips.iter().map(|c| (c.position, c.laenge)).collect::<Vec<_>>()).collect();
    assert_eq!(a.app().auswahl().clips.len(), 1, "Clips {clips:?}");
    a.taste(Key::Z, Modifiers::NONE);
    let ar = a.app().arrangement();
    let flaeche = ar.spur_lage(1).unwrap();
    let (x0, x1) = (ar.x_von(20.0), ar.x_von(24.0));
    assert!(x0 > flaeche.min.x && x0 < flaeche.min.x + 0.05 * flaeche.width(), "Clip-Anfang links: {x0} in {flaeche:?}");
    assert!(x1 < flaeche.max.x && x1 > flaeche.max.x - 0.05 * flaeche.width(), "Clip-Ende rechts: {x1} in {flaeche:?}");
    // senkrecht füllt die Spur des Clips die Höhe (bis zur Grenze des Zooms)
    assert!(ar.v_zoom > vorher.1, "senkrecht nicht gezoomt: {}", ar.v_zoom);
    assert!(ar.spur_lage(1).unwrap().min.y <= flaeche.min.y + 1.0);

    // noch einmal Z: zurück zur Ansicht davor
    a.taste(Key::Z, Modifiers::NONE);
    assert_eq!((a.app().arrangement().achse, a.app().arrangement().v_zoom), vorher, "Z kehrt nicht zurück");

    // ohne Auswahl: ganzes Projekt (Takt 1 bis Ende des letzten Clips, auf Takte gerundet)
    a.taste(Key::Escape, Modifiers::NONE);
    assert!(a.app().auswahl().clips.is_empty());
    a.taste(Key::Z, Modifiers::NONE);
    let ar = a.app().arrangement();
    let f = ar.spur_lage(0).unwrap();
    assert!(ar.x_von(0.0) >= f.min.x - 0.5 && ar.x_von(0.0) < f.min.x + 0.05 * f.width());
    assert!(ar.x_von(24.0) <= f.max.x && ar.x_von(24.0) > f.max.x - 0.05 * f.width(), "Projektende {} in {f:?}", ar.x_von(24.0));
    // alle drei Spuren sichtbar
    let unten = ar.spur_lage(2).unwrap().max.y;
    let (w, _) = ar.bildlauf_lage();
    assert!(unten <= w.min.y + 1.0, "letzte Spur nicht sichtbar: {unten} > {}", w.min.y);
}

#[test]
fn z_im_editor_geht_an_die_pianoroll() {
    let mut a = app();
    a.spur("MIDI-Spur");
    a.midi_clip(0, 4.0);
    // Clip wählen, P öffnet die Pianoroll; Klick hinein gibt dem Editor den Fokus
    let p = a.in_spur(0, 5.0);
    a.klick(p);
    a.taste(Key::P, Modifiers::NONE);
    a.schritte(2);
    let tab = a.wo("Mixer");
    a.klick(pos2(900.0, tab.y + 200.0));
    let vorher = (a.app().arrangement().achse, a.app().arrangement().v_zoom);
    a.taste(Key::Z, Modifiers::NONE);
    a.taste(Key::ArrowUp, STRG);
    assert_eq!((a.app().arrangement().achse, a.app().arrangement().v_zoom), vorher, "Kürzel landeten im Arrangement statt in der Pianoroll");
    // Klick ins Arrangement: Fokus zurück, Z wirkt dort
    let p = a.in_spur(0, 30.0);
    a.klick(p);
    a.taste(Key::Z, Modifiers::NONE);
    assert_ne!(a.app().arrangement().achse, vorher.0);
}

#[test]
fn bildlaufleisten() {
    let mut a = app();
    for _ in 0..6 {
        a.spur("Audiospur");
    }
    for _ in 0..3 {
        a.taste(Key::ArrowDown, STRG);
    }
    for _ in 0..6 {
        a.taste(Key::ArrowRight, STRG);
    }
    let (w, s) = a.app().arrangement().bildlauf_lage();
    assert_eq!(a.app().arrangement().achse.links, 0.0);

    // waagerecht: Griff am Anfang greifen und nach rechts ziehen
    let von = pos2(w.min.x + 8.0, w.center().y);
    a.ziehen(von, von + eframe::egui::vec2(w.width() * 0.25, 0.0), 6);
    let links = a.app().arrangement().achse.links;
    assert!(links > 4.0, "waagerecht nicht geblättert: {links}");
    // Klick links neben den Griff: eine Seite zurück
    a.klick(pos2(w.min.x + 3.0, w.center().y));
    assert!(a.app().arrangement().achse.links < links, "Seite zurück");

    // senkrecht: oben greifen, nach unten ziehen
    let y0 = a.app().arrangement().spur_lage(0).unwrap().min.y;
    let von = pos2(s.center().x, s.min.y + 8.0);
    a.ziehen(von, von + eframe::egui::vec2(0.0, s.height() * 0.3), 6);
    let y1 = a.app().arrangement().spur_lage(0).unwrap().min.y;
    assert!(y1 < y0 - 20.0, "senkrecht nicht geblättert: {y0} → {y1}");
}

#[test]
fn mitlaufen_an_und_aus() {
    let mut a = app();
    a.spur("MIDI-Spur");
    // stark hineinzoomen: nur gut zwei Schläge sichtbar
    for _ in 0..14 {
        a.taste(Key::ArrowRight, STRG);
    }
    assert!(a.app().arrangement().mitlaufen, "Mitlaufen ist anfangs an (Logic)");
    a.taste(Key::Space, Modifiers::NONE);
    a.warten(2.2);
    a.taste(Key::Space, Modifiers::NONE);
    assert!(a.app().arrangement().achse.links > 0.5, "Ansicht folgt dem Playhead nicht");

    // aus: Knopf in der Werkzeugleiste
    a.klick_auf("Mitlaufen");
    assert!(!a.app().arrangement().mitlaufen);
    a.taste(Key::Enter, Modifiers::NONE);
    // Ansicht an den Anfang (Bildlauf ganz links)
    let (w, _) = a.app().arrangement().bildlauf_lage();
    a.ziehen(pos2(w.center().x, w.center().y), pos2(w.min.x - 200.0, w.center().y), 6);
    let links = a.app().arrangement().achse.links;
    a.taste(Key::Space, Modifiers::NONE);
    a.warten(2.2);
    a.taste(Key::Space, Modifiers::NONE);
    assert_eq!(a.app().arrangement().achse.links, links, "Mitlaufen aus, Ansicht bewegt sich trotzdem");
}
