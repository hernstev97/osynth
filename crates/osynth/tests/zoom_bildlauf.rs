//! Paket S, OSY-3: Zoom und Bildlauf im Arrangement. Strg+↓/↑ zoomt senkrecht hinein/heraus (Logic), Z zoomt auf
//! die Auswahl bzw. das ganze Projekt (noch einmal Z: zurück), Bildlaufleisten, Mitlaufen.
//! af-09 (Stevens Antwort vom 1.12., wie macOS): Die Leisten liegen über der Spurfläche und
//! sind nur zu sehen, wenn gescrollt wird oder die Maus am Rand steht.
//! Echte App, Engine ohne Audio-Gerät, simulierte Maus und Tastatur.
mod hilfe;
use eframe::egui::{Key, Modifiers, pos2};
use hilfe::{STRG, app, app_mit_schritt};
use egui_kittest::kittest::Queryable;
use eframe::egui::{self, Event, vec2};
use osynth::widgets::{BILDLAUF_BLENDE, BILDLAUF_RAND_VERZUG, BILDLAUF_STEHZEIT};

/// Sichtbare Bildlaufleisten des Arrangements (waagrecht, senkrecht). Eine Leiste ist nur als
/// Bedienelement da, solange sie zu sehen ist (af-09).
fn leisten(a: &mut hilfe::Probe) -> (bool, bool) {
    a.h.step();
    let (w, s) = a.app().arrangement().bildlauf_lage();
    let da = |a: &hilfe::Probe, name: &str, lage: egui::Rect| a.h.query_all_by_label(name).any(|n| lage.expand(1.0).contains_rect(n.rect()));
    (da(a, "Bildlauf waagrecht", w), da(a, "Bildlauf senkrecht", s))
}

/// Maus in den Randstreifen stellen und warten, bis die Leiste von allein erscheint
/// (`dt` = Zeitschritt der Probe).
fn rand_anfahren(a: &mut hilfe::Probe, p: egui::Pos2, dt: f64) {
    a.hin(p);
    a.schritte((BILDLAUF_RAND_VERZUG / dt).ceil() as usize + 2);
}

/// Wann egui das nächste Bild von sich aus zeichnet (0 = sofort).
fn naechstes_bild(a: &hilfe::Probe) -> std::time::Duration {
    a.h.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay
}

const STRG_ALT: Modifiers = Modifiers { alt: true, ctrl: true, shift: false, mac_cmd: false, command: true };

fn zoom_rad(a: &mut hilfe::Probe, rasten: f32, mods: Modifiers) {
    let r = a.app().arrangement().spur_lage(0).expect("Spur");
    // exakt bei Takt 1 (x_von(0.0)) zoomen, damit `achse.links == 0.0` bleibt
    let p = pos2(r.min.x, r.center().y);
    a.hin(p);
    a.h.event(Event::ModifiersChanged(mods));
    for _ in 0..3 {
        a.h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, rasten),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: mods,
        });
        a.h.step();
    }
    a.schritte(16);
    a.h.event(Event::ModifiersChanged(Modifiers::NONE));
    a.schritte(2);
}

#[test]
fn senkrecht_zoomen_mit_strg_alt_rad_und_pfeile_zoomen_nicht() {
    let mut a = app();
    a.spur("MIDI-Spur");
    let v0 = a.app().arrangement().v_zoom;
    let h0 = a.app().arrangement().spur_lage(0).unwrap().height();
    // OSY-123: Strg+↑/↓ zoomt nicht mehr (ist jetzt Transponieren)
    a.taste(Key::ArrowDown, STRG);
    a.taste(Key::ArrowUp, STRG);
    assert_eq!(a.app().arrangement().v_zoom, v0, "Strg+↑/↓ darf nicht mehr zoomen");
    // Strg+Alt+Rad zoomt senkrecht hinein und heraus
    zoom_rad(&mut a, 2.0, STRG_ALT);
    let v1 = a.app().arrangement().v_zoom;
    assert!(v1 > v0 * 1.1, "Strg+Alt+Rad zoomt nicht hinein: {v0} → {v1}");
    assert!(a.app().arrangement().spur_lage(0).unwrap().height() > h0);
    zoom_rad(&mut a, -4.0, STRG_ALT);
    assert!(a.app().arrangement().v_zoom < v0, "Strg+Alt+Rad zoomt nicht heraus");
    // Grenzen
    for _ in 0..25 {
        zoom_rad(&mut a, 2.0, STRG_ALT);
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
    // (die Leiste liegt über der Spurfläche: deren unterer Rand ist der der Leiste)
    let (w, _) = ar.bildlauf_lage();
    assert!(unten <= w.max.y + 1.0, "letzte Spur nicht sichtbar: {unten} > {}", w.max.y);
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
    for _ in 0..6 {
        zoom_rad(&mut a, 1.0, STRG_ALT);
    }
    for _ in 0..10 {
        zoom_rad(&mut a, 1.0, STRG);
    }
    let (w, s) = a.app().arrangement().bildlauf_lage();
    assert_eq!(a.app().arrangement().achse.links, 0.0);

    // waagerecht: Maus an den unteren Rand (die Leiste erscheint), Griff am Anfang greifen
    // und nach rechts ziehen
    let von = pos2(w.min.x + 8.0, w.center().y);
    rand_anfahren(&mut a, von, 0.25);
    assert!(leisten(&mut a).0, "waagerechte Leiste erscheint nicht");
    a.ziehen(von, von + eframe::egui::vec2(w.width() * 0.25, 0.0), 6);
    let links = a.app().arrangement().achse.links;
    assert!(links > 4.0, "waagerecht nicht geblättert: {links}");
    // Klick links neben den Griff: eine Seite zurück
    a.klick(pos2(w.min.x + 3.0, w.center().y));
    assert!(a.app().arrangement().achse.links < links, "Seite zurück");

    // senkrecht: oben greifen, nach unten ziehen
    let y0 = a.app().arrangement().spur_lage(0).unwrap().min.y;
    let von = pos2(s.center().x, s.min.y + 8.0);
    rand_anfahren(&mut a, von, 0.25);
    assert!(leisten(&mut a).1, "senkrechte Leiste erscheint nicht");
    a.ziehen(von, von + eframe::egui::vec2(0.0, s.height() * 0.3), 6);
    let y1 = a.app().arrangement().spur_lage(0).unwrap().min.y;
    assert!(y1 < y0 - 20.0, "senkrecht nicht geblättert: {y0} → {y1}");
}

#[test]
fn mitlaufen_an_und_aus() {
    let mut a = app();
    a.spur("MIDI-Spur");
    // stark hineinzoomen: nur gut zwei Schläge sichtbar
    for _ in 0..24 {
        zoom_rad(&mut a, 1.0, STRG);
    }
    assert!(a.app().arrangement().mitlaufen, "Mitlaufen ist anfangs an (Logic)");
    a.taste(Key::Space, Modifiers::NONE);
    // af-09: Das Mitlaufen ist kein Scrollen des Nutzers, die Leiste bleibt dabei aus
    a.schritte(8);
    let ende = std::time::Instant::now() + std::time::Duration::from_secs_f64(2.2);
    while std::time::Instant::now() < ende {
        assert_eq!(leisten(&mut a), (false, false), "Leiste erscheint beim Mitlaufen (links = {})", a.app().arrangement().achse.links);
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    a.taste(Key::Space, Modifiers::NONE);
    assert!(a.app().arrangement().achse.links > 0.5, "Ansicht folgt dem Playhead nicht");

    // aus: Knopf in der Werkzeugleiste
    a.klick_auf("Mitlaufen");
    assert!(!a.app().arrangement().mitlaufen);
    a.taste(Key::Enter, Modifiers::NONE);
    // Ansicht an den Anfang (Bildlauf ganz links)
    let (w, _) = a.app().arrangement().bildlauf_lage();
    rand_anfahren(&mut a, w.center(), 0.25);
    a.ziehen(pos2(w.center().x, w.center().y), pos2(w.min.x - 200.0, w.center().y), 6);
    let links = a.app().arrangement().achse.links;
    a.taste(Key::Space, Modifiers::NONE);
    a.warten(2.2);
    a.taste(Key::Space, Modifiers::NONE);
    assert_eq!(a.app().arrangement().achse.links, links, "Mitlaufen aus, Ansicht bewegt sich trotzdem");
}

/// Probe mit feinem Zeitschritt (1/60 s), sechs Spuren, hineingezoomt: Es gibt in beiden
/// Richtungen etwas zu verschieben. Danach Ruhe, bis die Leisten vom Zoomen wieder aus sind.
fn gezoomt() -> hilfe::Probe {
    let mut a = app_mit_schritt(Some(1.0 / 60.0));
    for _ in 0..6 {
        a.spur("Audiospur");
    }
    for _ in 0..6 {
        zoom_rad(&mut a, 1.0, STRG_ALT);
    }
    for _ in 0..10 {
        zoom_rad(&mut a, 1.0, STRG);
    }
    a.hin(pos2(700.0, 30.0));
    a.schritte(bilder(BILDLAUF_STEHZEIT + BILDLAUF_BLENDE) + 10);
    a
}

fn bilder(s: f64) -> usize {
    (s * 60.0).round() as usize
}

/// af-09: kein eigener Streifen mehr, die Leisten liegen über der Spurfläche; sie erscheinen
/// beim Scrollen und wenn die Maus am Rand steht, und blenden danach aus, ohne dass egui
/// dauernd neu zeichnet.
#[test]
fn bildlaufleisten_ueberlagern_die_spurflaeche_und_blenden_aus() {
    let mut a = gezoomt();
    assert_eq!(leisten(&mut a), (false, false), "ohne Anlass ist keine Leiste zu sehen");
    assert!(naechstes_bild(&a) >= std::time::Duration::from_millis(100), "in Ruhe zeichnet die Leiste nicht neu: {:?}", naechstes_bild(&a));

    // die Spurzeilen reichen bis an den rechten Rand des Arrangements, unter die Leiste
    let ar = a.app().arrangement();
    let (w, s) = ar.bildlauf_lage();
    let zeile = ar.spur_lage(0).unwrap();
    assert!((zeile.max.x - s.max.x).abs() < 0.5 && s.min.x > zeile.min.x, "senkrechte Leiste liegt nicht über den Spuren: {s:?}, Zeile {zeile:?}");
    assert!(a.h.ctx.content_rect().max.x - zeile.max.x < 16.0, "rechts neben den Spuren ist noch ein Streifen frei: {}", zeile.max.x);
    // unten liegt die Leiste über der Spur, die dort gerade zu sehen ist
    let unten = (0..6).filter_map(|i| ar.spur_lage(i)).any(|z| z.min.y < w.min.y && z.max.y > w.min.y + 2.0);
    assert!(unten, "waagerechte Leiste liegt nicht über einer Spur: {w:?}");

    // Mausrad senkrecht: die senkrechte Leiste erscheint sofort, die waagerechte nicht
    let mitte = a.in_spur(1, 2.0);
    let y0 = a.app().arrangement().spur_lage(1).unwrap().min.y;
    a.hin(mitte);
    a.h.event(Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, -2.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE });
    a.h.step();
    assert_eq!(leisten(&mut a), (false, true), "nach dem Scrollen (waagerecht, senkrecht)");
    // … bleibt, solange der Bildlauf nachläuft, und danach etwa eine Sekunde
    let lage = |a: &hilfe::Probe| a.app().arrangement().spur_lage(1).map(|r| r.min.y);
    let mut y = lage(&a);
    for _ in 0..200 {
        a.h.step();
        if lage(&a) == y {
            break;
        }
        y = lage(&a);
    }
    assert!(y.is_none_or(|y| y < y0 - 10.0), "Rad scrollt nicht: {y0} → {y:?}");
    a.schritte(bilder(BILDLAUF_STEHZEIT) - 8);
    assert!(leisten(&mut a).1, "Leiste ist vor Ablauf der Stehzeit weg");
    a.schritte(bilder(BILDLAUF_BLENDE / 2.0) + 8);
    assert!(leisten(&mut a).1, "Leiste blendet nicht weich aus");
    assert_eq!(naechstes_bild(&a), std::time::Duration::ZERO, "während der Blende muss neu gezeichnet werden");
    a.schritte(bilder(BILDLAUF_BLENDE) + 8);
    assert_eq!(leisten(&mut a), (false, false), "Leiste blendet nicht aus");
    assert!(naechstes_bild(&a) >= std::time::Duration::from_millis(100), "nach der Blende zeichnet die Leiste weiter neu: {:?}", naechstes_bild(&a));

    // Maus am unteren Rand: erst nach kurzem Verzug, dann solange die Maus dort steht
    let am_rand = pos2(w.center().x, w.center().y);
    a.hin(am_rand);
    a.schritte(2);
    assert!(!leisten(&mut a).0, "Leiste blitzt schon beim Überqueren des Rands auf");
    rand_anfahren(&mut a, am_rand, 1.0 / 60.0);
    assert_eq!(leisten(&mut a), (true, false), "Maus am unteren Rand (waagerecht, senkrecht)");
    a.schritte(bilder(3.0 * (BILDLAUF_STEHZEIT + BILDLAUF_BLENDE)));
    assert!(leisten(&mut a).0, "Leiste verschwindet unter der Maus");
    // weiter greifbar: Klick in die Bahn rechts vom Griff blättert eine Seite
    let links = a.app().arrangement().achse.links;
    a.klick(pos2(w.max.x - 6.0, w.center().y));
    assert!(a.app().arrangement().achse.links > links + 1.0, "Klick in die Bahn blättert nicht");
    // Maus weg: nach Stehzeit und Blende ist sie wieder aus
    a.hin(pos2(700.0, 30.0));
    a.schritte(bilder(BILDLAUF_STEHZEIT + BILDLAUF_BLENDE) + 8);
    assert_eq!(leisten(&mut a), (false, false));
}

/// af-09: Unter der ausgeblendeten Leiste bleibt alles bedienbar. Ein Clip, der bis an den
/// rechten Rand reicht, lässt sich dort anklicken, und am unteren Rand zeichnet der Stift
/// einen Clip; erst wenn die Leiste zu sehen ist, gehört der Streifen ihr.
#[test]
fn clips_unter_der_ausgeblendeten_bildlaufleiste_bleiben_bedienbar() {
    let mut a = app_mit_schritt(Some(1.0 / 60.0));
    a.spur("MIDI-Spur");
    for _ in 0..5 {
        a.spur("MIDI-Spur");
    }
    a.midi_clip(0, 1.0);
    // hineinzoomen, bis der Clip (Takt 1) rechts aus dem Bild läuft und die Spuren unten
    for _ in 0..6 {
        zoom_rad(&mut a, 1.0, STRG_ALT);
    }
    for _ in 0..30 {
        let (_, s) = a.app().arrangement().bildlauf_lage();
        if a.app().arrangement().x_von(4.0) > s.max.x + 20.0 {
            break;
        }
        zoom_rad(&mut a, 1.0, STRG);
    }
    a.taste(Key::Escape, Modifiers::NONE);
    a.hin(pos2(700.0, 30.0));
    a.schritte(bilder(BILDLAUF_STEHZEIT + BILDLAUF_BLENDE) + 10);
    assert_eq!(leisten(&mut a), (false, false));
    assert!(a.app().auswahl().clips.is_empty());
    let (w, s) = a.app().arrangement().bildlauf_lage();
    assert!(a.app().arrangement().x_von(4.0) > s.max.x, "Clip läuft nicht aus dem Bild");

    // rechter Rand: Klick im Streifen der Leiste trifft den Clip darunter
    let auf_clip = pos2(s.center().x, a.in_spur(0, 1.0).y);
    assert!(s.contains(auf_clip));
    a.klick(auf_clip);
    assert_eq!(a.app().auswahl().clips.len(), 1, "Klick am rechten Rand erreicht den Clip nicht");
    // solange dort am Inhalt gearbeitet wird, drängt sich die Leiste nicht dazwischen
    a.schritte(60);
    assert_eq!(leisten(&mut a), (false, false), "Leiste erscheint über dem Clip, der gerade bedient wird");

    // unterer Rand: Der Stift zeichnet im Streifen der Leiste einen Clip auf die Spur dort
    let clips = a.clips();
    a.werkzeug("Stift");
    let unten = pos2(a.app().arrangement().x_von(0.5), w.center().y);
    assert!(w.contains(unten));
    a.klick(unten);
    assert_eq!(a.clips(), clips + 1, "Klick am unteren Rand erreicht die Spur nicht");
    a.werkzeug("Zeiger");

    // Maus aus dem Streifen und wieder hinein: jetzt erscheint die Leiste, und der Klick an
    // derselben Stelle gehört ihr (blättert), nicht mehr dem Clip
    a.taste(Key::Escape, Modifiers::NONE);
    assert!(a.app().auswahl().clips.is_empty());
    a.hin(pos2(700.0, 30.0));
    a.schritte(4);
    let in_bahn = pos2(s.center().x, s.max.y - 6.0);
    rand_anfahren(&mut a, in_bahn, 1.0 / 60.0);
    assert!(leisten(&mut a).1, "Leiste erscheint nicht");
    let y0 = a.app().arrangement().spur_lage(1).map(|r| r.min.y);
    let clips = a.clips();
    a.klick(in_bahn);
    assert_ne!(a.app().arrangement().spur_lage(1).map(|r| r.min.y), y0, "Klick in die Bahn blättert nicht");
    assert!(a.app().auswahl().clips.is_empty(), "Klick auf die sichtbare Leiste wählt einen Clip");
    assert_eq!(a.clips(), clips);
}
