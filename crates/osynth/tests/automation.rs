//! Bedientests zur Automation (OSY-21) durch die echte App mit simulierter Maus und Tastatur
//! (Engine ohne Audio-Gerät, nie hörbar): Taste A und der Knopf „A  Automation“, Unterspur
//! über „+ Parameter“ anlegen, Punkte setzen, ziehen und löschen, Rückgängig, Modus im
//! Spurkopf umschalten, die Werkzeuge Stift, Automation-Auswahl und Automation-Kurve, Fader
//! folgt bei Read der Kurve, Touch-Aufzeichnung mit gezogenem Fader bei laufender Wiedergabe.
mod hilfe;
use eframe::egui::{Key, Modifiers, Pos2, Rect, pos2};
use hilfe::*;
use osynth::arrangement::Werkzeug;
use osynth::automation::kurvenpunkte::{wert_von, y_von};
use osynth::automation::unterspuren::KNOPF_NAME;
use osynth_modell::{AutomationsModus, AutomationsZiel, Kurve, Kurvenform, Punkt, Skala};

const L: AutomationsZiel = AutomationsZiel::Lautstaerke;

/// Doppelklick: zwei Klicks ohne Pause, mit Abstand zu Klicks davor (braucht eine Probe mit
/// kleinem Zeitschritt, `app_mit_schritt`).
fn doppelklick(a: &mut Probe, p: Pos2) {
    a.h.event(eframe::egui::Event::PointerMoved(p));
    a.schritte(40);
    for _ in 0..2 {
        a.druecken(p, true, Modifiers::NONE);
        a.druecken(p, false, Modifiers::NONE);
    }
    a.schritte(3);
}

/// Ziehen mit gedrückten Modifikatoren wie in der echten App (RawInput und Ereignis).
fn ziehen_mit(a: &mut Probe, von: Pos2, nach: Pos2, mods: Modifiers) {
    use eframe::egui::{Event, PointerButton};
    a.h.event(Event::ModifiersChanged(mods));
    a.h.event(Event::PointerMoved(von));
    a.h.event(Event::PointerButton { pos: von, button: PointerButton::Primary, pressed: true, modifiers: mods });
    a.h.step();
    for i in 1..=8 {
        a.h.event(Event::PointerMoved(von + (nach - von) * (i as f32 / 8.0)));
        a.h.step();
    }
    a.h.event(Event::PointerButton { pos: nach, button: PointerButton::Primary, pressed: false, modifiers: mods });
    a.h.step();
    a.h.event(Event::ModifiersChanged(Modifiers::NONE));
    a.schritte(3);
}

fn kurve(a: &Probe, ziel: &AutomationsZiel) -> Kurve {
    a.app().projekt().spuren[0].kanal.automation.kurve(ziel).cloned().unwrap_or_else(|| panic!("keine Kurve {ziel:?}"))
}

/// Fläche der Kurve einer Unterspur (wie der Editor sie benutzt)
fn flaeche(a: &Probe, ziel: &AutomationsZiel) -> Rect {
    let l = a.app().arrangement().automation().lagen().iter().find(|l| l.ziel.as_ref() == Some(ziel)).cloned().unwrap_or_else(|| panic!("Unterspur {ziel:?} fehlt"));
    Rect::from_min_max(l.flaeche.min, pos2(l.flaeche.max.x, l.flaeche.max.y - 1.0))
}

/// Bildschirmlage eines Punkts (Schlag, Wert) in der Unterspur
fn lage(a: &Probe, ziel: &AutomationsZiel, schlag: f64, wert: f64) -> Pos2 {
    let r = flaeche(a, ziel);
    pos2(a.app().arrangement().x_von(schlag), y_von(r, wert))
}

/// App mit einer MIDI-Spur, Unterspuren eingeblendet, Unterspur „Lautstärke“ über das Menü angelegt
fn mit_unterspur() -> Probe {
    let mut a = app_mit_schritt(Some(1.0 / 60.0));
    a.spur("MIDI-Spur");
    a.taste(Key::A, Modifiers::NONE);
    assert!(a.app().arrangement().automation().sichtbar, "A blendet die Unterspuren ein");
    a.klick_auf("+ Parameter");
    a.klick_auf("Lautstärke");
    a.schritte(2);
    assert_eq!(a.app().projekt().spuren[0].kanal.automation.kurven.len(), 1, "Unterspur angelegt");
    a
}

#[test]
fn taste_a_knopf_und_unterspur() {
    let mut a = app();
    a.spur("MIDI-Spur");
    let hoehe = |a: &Probe| a.app().arrangement().spur_lage(0).unwrap().height();
    let h0 = hoehe(&a);
    assert!(!a.app().arrangement().automation().sichtbar);
    assert!(a.app().arrangement().automation().lagen().is_empty());
    // Taste A blendet ein: unter der Spur steht „+ Parameter“, die Spur selbst bleibt gleich hoch
    a.taste(Key::A, Modifiers::NONE);
    assert!(a.app().arrangement().automation().sichtbar);
    assert_eq!(hoehe(&a), h0, "die Clips behalten ihre Höhe");
    let lagen = a.app().arrangement().automation().lagen().to_vec();
    assert_eq!(lagen.len(), 1);
    assert!(lagen[0].ziel.is_none());
    assert!((lagen[0].flaeche.min.y - a.app().arrangement().spur_lage(0).unwrap().max.y).abs() < 1.0, "direkt unter den Clips");
    // der Knopf in der Leiste schaltet genauso
    a.klick_auf(KNOPF_NAME);
    assert!(!a.app().arrangement().automation().sichtbar);
    a.klick_auf(KNOPF_NAME);
    assert!(a.app().arrangement().automation().sichtbar);
    // „+ Parameter“ → Pan: Unterspur mit Kopf, leere Kurve, kein Einfluss auf den Klang
    a.klick_auf("+ Parameter");
    a.klick_auf("Pan");
    let au = a.app().projekt().spuren[0].kanal.automation.clone();
    assert_eq!(au.kurven.len(), 1);
    assert_eq!(au.kurven[0].ziel, AutomationsZiel::Pan);
    assert!(au.kurven[0].punkte.is_empty());
    assert_eq!(a.app().arrangement().automation().lagen().len(), 2, "Unterspur und „+ Parameter“");
    // Parameterwahl im Kopf: Pan → Stumm; dann entfernen
    a.klick_auf("Unterspur: Pan");
    a.klick_auf("Stumm");
    assert_eq!(a.app().projekt().spuren[0].kanal.automation.kurven[0].ziel, AutomationsZiel::Stumm);
    a.klick_auf("Unterspur: Stumm");
    a.klick_auf("Unterspur entfernen");
    assert!(a.app().projekt().spuren[0].kanal.automation.kurven.is_empty());
    // Rückgängig holt sie zurück
    a.taste(Key::Z, STRG);
    assert_eq!(a.app().projekt().spuren[0].kanal.automation.kurven.len(), 1);
    // ein Clip lässt sich mit eingeblendeter Automation weiter zeichnen und wählen
    a.midi_clip(0, 4.0);
    assert_eq!(a.clips(), 1, "Clips bleiben bedienbar");
}

#[test]
fn punkt_setzen_ziehen_loeschen_rueckgaengig() {
    let mut a = mit_unterspur();
    // Klick setzt einen Punkt, eingerastet auf Schlag 4
    let r = flaeche(&a, &L);
    let m = pos2(a.app().arrangement().x_von(4.02), r.center().y);
    a.klick(m);
    let k = kurve(&a, &L);
    assert_eq!(k.punkte.len(), 1, "{:?}", k.punkte);
    assert_eq!(k.punkte[0].schlag, 4.0, "eingerastet");
    assert!((k.punkte[0].wert - wert_von(r, m.y)).abs() < 1e-5);
    // zweiter Punkt bei Schlag 8, weiter oben
    let p2 = lage(&a, &L, 8.0, 0.8);
    a.klick(p2);
    assert_eq!(kurve(&a, &L).punkte.len(), 2);
    // Ziehen verschiebt: Punkt 1 von Schlag 4 nach 6 und nach oben
    let von = lage(&a, &L, 4.0, k.punkte[0].wert);
    let nach = lage(&a, &L, 6.0, 0.9);
    a.ziehen(von, nach, 8);
    let k2 = kurve(&a, &L);
    assert_eq!(k2.punkte.len(), 2);
    assert_eq!(k2.punkte[0].schlag, 6.0);
    assert!((k2.punkte[0].wert - 0.9).abs() < 0.03, "{}", k2.punkte[0].wert);
    // ein Punkt überholt seinen Nachbarn nicht
    let von = lage(&a, &L, 6.0, k2.punkte[0].wert);
    a.ziehen(von, lage(&a, &L, 12.0, 0.5), 8);
    assert_eq!(kurve(&a, &L).punkte[0].schlag, 8.0, "bleibt am Nachbarn stehen");
    a.taste(Key::Z, STRG);
    assert_eq!(kurve(&a, &L).punkte[0].schlag, 6.0, "Rückgängig: ein Ziehen ist ein Schritt");
    // Alt+Umschalt: ohne Raster
    let frei = Modifiers { alt: true, shift: true, ..Default::default() };
    let von = lage(&a, &L, 6.0, kurve(&a, &L).punkte[0].wert);
    let nach = pos2(a.app().arrangement().x_von(6.33), von.y);
    ziehen_mit(&mut a, von, nach, frei);
    let s = kurve(&a, &L).punkte[0].schlag;
    assert!((s - 6.33).abs() < 0.05 && (s * 4.0).fract().abs() > 0.01, "frei gezogen: {s}");
    // Gummiband wählt beide, Entf löscht sie
    let r = flaeche(&a, &L);
    a.ziehen(pos2(a.app().arrangement().x_von(5.0), r.min.y + 1.0), pos2(a.app().arrangement().x_von(9.0), r.max.y - 1.0), 6);
    let (_, ziel, auswahl) = a.app().arrangement().automation().auswahl().expect("Auswahl");
    assert_eq!((ziel, auswahl.len()), (&L, 2));
    a.taste(Key::Delete, Modifiers::NONE);
    assert!(kurve(&a, &L).punkte.is_empty(), "Entf löscht die gewählten Punkte");
    a.taste(Key::Z, STRG);
    assert_eq!(kurve(&a, &L).punkte.len(), 2);
    // Doppelklick löscht einen Punkt
    let k = kurve(&a, &L);
    let p = lage(&a, &L, k.punkte[1].schlag, k.punkte[1].wert);
    doppelklick(&mut a, p);
    assert_eq!(kurve(&a, &L).punkte.len(), 1, "Doppelklick löscht");
    // Klick auf die Linie setzt den Punkt genau auf sie
    a.h.state_mut().einstellen(|p, _, _| {
        p.spuren[0].kanal.automation.kurven[0].punkte = vec![Punkt::neu(0.0, 0.2), Punkt::neu(8.0, 0.6)];
    });
    a.schritte(2);
    a.klick(lage(&a, &L, 4.0, 0.4) + eframe::egui::vec2(0.0, 2.0));
    let k = kurve(&a, &L);
    assert_eq!(k.punkte.len(), 3);
    assert!((k.punkte[1].wert - 0.4).abs() < 1e-6, "auf der Linie: {}", k.punkte[1].wert);
}

#[test]
fn modus_im_spurkopf_und_im_mixer() {
    let mut a = app();
    a.spur("MIDI-Spur");
    assert_eq!(a.app().projekt().spuren[0].kanal.automation.modus, AutomationsModus::Read, "Logic-Standard");
    // Spurkopf: das erste Feld gehört zur Spur im Arrangement
    a.h.step();
    use egui_kittest::kittest::Queryable;
    let kopf = a.app().arrangement().kopf_lage(0).unwrap();
    let feld = a.h.query_all_by_label("Automation: Read").map(|n| n.rect()).find(|r| kopf.contains(r.center())).expect("Modusfeld im Spurkopf");
    a.klick(feld.center());
    a.klick_auf("Touch");
    assert_eq!(a.app().projekt().spuren[0].kanal.automation.modus, AutomationsModus::Touch);
    a.taste(Key::Z, STRG);
    assert_eq!(a.app().projekt().spuren[0].kanal.automation.modus, AutomationsModus::Read);
    // Mixer: der Master hat sein Feld im Kanalzug
    let master = a.h.query_all_by_label("Automation: Read").map(|n| n.rect()).filter(|r| !kopf.contains(r.center())).last().expect("Modusfeld im Mixer");
    a.klick(master.center());
    a.klick_auf("Latch");
    assert_eq!(a.app().projekt().master.automation.modus, AutomationsModus::Latch);
    // gespeichert wird nur, was vom Standard abweicht
    let j = a.app().projekt().als_json();
    assert_eq!(j.matches("\"automation\"").count(), 1, "{j}");
    // Busse und Master haben keine Unterspur: ihre Kurven löscht das Menü im Mixer
    a.h.state_mut().einstellen(|p, _, _| p.master.automation.kurve_oder_neu(&L).punkte = vec![Punkt::neu(0.0, 0.5)]);
    a.schritte(2);
    let master = a.h.query_all_by_label("Automation: Latch").map(|n| n.rect()).last().expect("Modusfeld des Masters");
    a.klick(master.center());
    a.klick_auf("1 Kurve löschen");
    assert!(a.app().projekt().master.automation.kurven.is_empty());
    assert_eq!(a.app().projekt().master.automation.modus, AutomationsModus::Latch, "der Modus bleibt");
}

#[test]
fn werkzeuge_stift_auswahl_kurve() {
    let mut a = mit_unterspur();
    // Stift: Ziehen zeichnet eine Linie aus Punkten, Umschalt+Ziehen eine Gerade
    a.werkzeug("Stift");
    a.ziehen(lage(&a, &L, 2.0, 0.2), lage(&a, &L, 6.0, 0.8), 16);
    let k = kurve(&a, &L);
    assert!(k.punkte.len() >= 2 && k.punkte.len() <= 8, "gezeichnet und ausgedünnt: {:?}", k.punkte);
    assert_eq!(k.punkte[0].schlag, 2.0);
    assert_eq!(k.punkte.last().unwrap().schlag, 6.0);
    assert!((k.wert_bei(4.0).unwrap() - 0.5).abs() < 0.06, "{:?}", k.wert_bei(4.0));
    let um = Modifiers { shift: true, ..Default::default() };
    let (von, nach) = (lage(&a, &L, 8.0, 0.9), lage(&a, &L, 12.0, 0.1));
    ziehen_mit(&mut a, von, nach, um);
    let k = kurve(&a, &L);
    let gerade: Vec<&Punkt> = k.punkte.iter().filter(|p| p.schlag >= 8.0).collect();
    assert_eq!(gerade.len(), 2, "Gerade aus zwei Punkten: {:?}", k.punkte);
    assert!((gerade[0].wert - 0.9).abs() < 0.03 && (gerade[1].wert - 0.1).abs() < 0.03);
    // Automation-Kurve: an der Strecke 8…12 nach oben ziehen biegt sie
    a.werkzeug("Automation-Kurve");
    assert_eq!(a.app().arrangement().werkzeug, Werkzeug::AutomationKurve, "seit OSY-21 wählbar");
    let mitte = lage(&a, &L, 10.0, 0.5);
    a.ziehen(mitte, mitte + eframe::egui::vec2(0.0, -30.0), 6);
    let k = kurve(&a, &L);
    let i = k.punkte.iter().position(|p| p.schlag == 8.0).unwrap();
    let Kurvenform::Bogen { biegung } = k.punkte[i].form else { panic!("gebogen erwartet: {:?}", k.punkte[i]) };
    // fallende Strecke nach oben gewölbt: sie fällt erst spät
    assert!(biegung > 0.3, "{biegung}");
    assert!(k.wert_bei(10.0).unwrap() > 0.6, "{:?}", k.wert_bei(10.0));
    // Doppelklick macht sie wieder gerade
    let m = lage(&a, &L, 10.0, k.wert_bei(10.0).unwrap());
    doppelklick(&mut a, m);
    assert_eq!(kurve(&a, &L).punkte[i].form, Kurvenform::Linear);
    // Automation-Auswahl: Zeitbereich 7…13 wählt die beiden Punkte, Ziehen verschiebt sie gemeinsam
    a.werkzeug("Automation-Auswahl");
    let r = flaeche(&a, &L);
    a.ziehen(pos2(a.app().arrangement().x_von(7.0), r.center().y), pos2(a.app().arrangement().x_von(13.0), r.center().y), 6);
    assert_eq!(a.app().arrangement().automation().auswahl().unwrap().2.len(), 2);
    let vorher = kurve(&a, &L);
    a.ziehen(lage(&a, &L, 8.0, 0.9), lage(&a, &L, 9.0, 0.9), 6);
    let k = kurve(&a, &L);
    let n = k.punkte.len();
    assert_eq!((k.punkte[n - 2].schlag, k.punkte[n - 1].schlag), (9.0, 13.0), "beide um einen Schlag: {:?}", k.punkte);
    assert_eq!(k.punkte[..n - 2], vorher.punkte[..n - 2], "die übrigen bleiben");
    a.taste(Key::Delete, Modifiers::NONE);
    assert_eq!(kurve(&a, &L).punkte.len(), n - 2);
}

/// Bildschirm-x des Mini-Faders im Spurkopf für einen Pegel (wie `spurkopf.rs`)
fn fader_im_kopf(a: &Probe, db: f64) -> Pos2 {
    let r = a.app().arrangement().kopf_lage(0).unwrap();
    let innen_l = r.min.x + 16.0;
    let innen_r = r.max.x - 12.0 - osynth::automation::MODUSFELD_B - 8.0;
    let (l, re) = (innen_l + 62.0, innen_r - 62.0);
    pos2(l + (re - l) * osynth::widgets::db_zu_weg(db), r.min.y + 47.0)
}

#[test]
fn read_bewegt_den_fader_und_halten_gibt_ihn_frei() {
    let mut a = app();
    a.spur("Audiospur");
    let id = a.app().projekt().spuren[0].id.clone();
    a.h.state_mut().einstellen(|p, _, _| {
        // konstant −12 dB, der feste Fader steht auf 0 dB
        p.spuren[0].kanal.automation.kurve_oder_neu(&L).punkte = vec![Punkt::neu(0.0, Skala::Pegel.normiert(-12.0))];
    });
    a.schritte(3);
    // der Fader zeigt den Wert der Kurve, das Modell behält seinen festen Wert
    let gezeigt = osynth::automation::regler::zeigen(&a.h.ctx, &id, &L, 0.0);
    assert_eq!(gezeigt, -12.0);
    assert_eq!(a.app().projekt().spuren[0].kanal.lautstaerke_db, 0.0);
    // Fader anfassen (an der Stelle, die er zeigt): gehalten, der feste Wert übernimmt den Stand
    let griff = fader_im_kopf(&a, -12.0);
    a.druecken(griff, true, Modifiers::NONE);
    a.schritte(2);
    assert_eq!(a.app().automation().gehalten(), vec![(id.clone(), L)], "gehaltener Regler ist der Engine gemeldet");
    assert_eq!(a.app().projekt().spuren[0].kanal.lautstaerke_db, -12.0, "kein Sprung beim Anfassen");
    // Read schreibt nichts
    a.hin(griff + eframe::egui::vec2(30.0, 0.0));
    a.schritte(2);
    assert!(a.app().projekt().spuren[0].kanal.lautstaerke_db > -12.0);
    a.druecken(griff + eframe::egui::vec2(30.0, 0.0), false, Modifiers::NONE);
    a.schritte(3);
    assert!(a.app().automation().gehalten().is_empty());
    assert_eq!(kurve(&a, &L).punkte.len(), 1, "Read zeichnet nicht auf");
    assert_eq!(osynth::automation::regler::zeigen(&a.h.ctx, &id, &L, 0.0), -12.0, "losgelassen: wieder die Kurve");
    // Modus Aus: der Fader zeigt wieder den festen Wert
    a.h.state_mut().einstellen(|p, _, _| p.spuren[0].kanal.automation.modus = AutomationsModus::Aus);
    a.schritte(2);
    assert_eq!(osynth::automation::regler::zeigen(&a.h.ctx, &id, &L, 0.0), 0.0);
}

#[test]
fn touch_aufzeichnung_mit_gezogenem_fader() {
    let mut a = app();
    a.spur("Audiospur");
    let id = a.app().projekt().spuren[0].id.clone();
    a.h.state_mut().einstellen(|p, _, _| p.spuren[0].kanal.automation.modus = AutomationsModus::Touch);
    a.schritte(2);
    assert!(a.app().projekt().spuren[0].kanal.automation.kurven.is_empty());
    // Wiedergabe läuft
    a.taste(Key::Space, Modifiers::NONE);
    a.warten(0.4);
    assert!(a.app().status().spielt);
    // Fader von 0 dB langsam nach links ziehen und halten
    let von = fader_im_kopf(&a, 0.0);
    let nach = von + eframe::egui::vec2(-60.0, 0.0);
    a.druecken(von, true, Modifiers::NONE);
    let p0 = a.app().status().position;
    for i in 1..=30 {
        a.hin(von + (nach - von) * (i as f32 / 30.0));
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    assert!(a.app().automation().schreibt(), "Touch schreibt, solange der Fader gehalten wird");
    assert_eq!(a.app().automation().gehalten(), vec![(id.clone(), L)]);
    a.warten(0.4);
    let unten_db = a.app().projekt().spuren[0].kanal.lautstaerke_db;
    assert!(unten_db < -6.0, "Fader steht jetzt bei {unten_db} dB");
    let p1 = a.app().status().position;
    a.druecken(nach, false, Modifiers::NONE);
    a.warten(0.4);
    assert!(!a.app().automation().schreibt(), "losgelassen: Touch schreibt nicht mehr");
    a.taste(Key::Space, Modifiers::NONE);
    a.warten(0.2);
    // die Unterspur ist von selbst entstanden, aus der Fahrt sind wenige Punkte geworden
    let k = kurve(&a, &L);
    assert!(k.punkte.len() >= 3 && k.punkte.len() <= 14, "{} Punkte: {:?}", k.punkte.len(), k.punkte);
    let null = Skala::Pegel.normiert(0.0);
    let unten = Skala::Pegel.normiert(unten_db);
    assert!((k.wert_bei((p0 - 0.2).max(0.0)).unwrap() - null).abs() < 1e-5, "vor dem Anfassen 0 dB");
    assert!((k.wert_bei(p1 - 0.05).unwrap() - unten).abs() < 0.02, "während des Haltens der gezogene Wert");
    assert!((k.wert_bei(p1 + 2.0).unwrap() - null).abs() < 1e-5, "nach dem Loslassen zurück auf den alten Wert");
    assert!(k.punkte.windows(2).all(|w| w[0].schlag <= w[1].schlag));
    // ein Rückgängig-Schritt nimmt die ganze Aufzeichnung zurück
    a.taste(Key::Z, STRG);
    assert!(a.app().projekt().spuren[0].kanal.automation.kurve(&L).is_none_or(|k| k.punkte.is_empty()), "Rückgängig nimmt die Aufzeichnung zurück");
}
