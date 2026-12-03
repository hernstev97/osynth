//! OSY-92 (Werkzeug-Kürzel: T, Umschalt+T, Ziffern 1–9, Strg+T bleibt Teilen) und
//! OSY-93 (Übersicht aller Tastenkürzel als Overlay, live aus der änderbaren Belegung).
//! Echte App, Engine ohne Audio-Gerät, nie hörbar.
mod hilfe;
use eframe::egui::{Key, Modifiers, pos2};
use egui_kittest::kittest::Queryable;
use hilfe::{STRG, app};
use osynth::arrangement::Werkzeug;
use osynth::arrangement::werkzeuge::{MENUE, MenueZiel, ZIFFERN};
use osynth::einstellungen_dialog::Reiter;
use osynth_modell::{ClipInhalt, MidiClip, Note};

const UMSCHALT: Modifiers = Modifiers { shift: true, ..Modifiers::NONE };

#[test]
fn osy92_t_und_umschalt_t_mit_ziffern_1_bis_9() {
    let mut a = app();
    a.spur("MIDI-Spur");
    let p = a.in_spur(0, 4.0);
    a.hin(p);

    // T öffnet das Linksklick-Werkzeugmenü; Ziffern 1..9 wählen direkt
    let ursprung_strg = a.app().arrangement().werkzeug_strg;
    for (idx, key) in ZIFFERN.into_iter().enumerate() {
        a.taste(Key::T, Modifiers::NONE);
        assert_eq!(a.app().arrangement().t_menue_ziel(), Some(MenueZiel::Links), "T öffnet Linksklick-Menü");
        a.taste(key, Modifiers::NONE);
        assert_eq!(a.app().arrangement().werkzeug, MENUE[idx], "Ziffer {} wählt {}", idx + 1, MENUE[idx].name());
        assert_eq!(a.app().arrangement().werkzeug_strg, ursprung_strg, "Strg-Werkzeug bleibt unverändert");
        assert!(!a.app().arrangement().werkzeugmenue_offen(), "Menü schließt nach Wahl");
    }

    // Umschalt+T öffnet das Strg+Klick-Werkzeugmenü; Ziffern 1..9 wählen direkt
    let ursprung_links = a.app().arrangement().werkzeug;
    for (idx, key) in ZIFFERN.into_iter().enumerate() {
        a.taste(Key::T, UMSCHALT);
        assert_eq!(a.app().arrangement().t_menue_ziel(), Some(MenueZiel::Strg), "Umschalt+T öffnet Strg+Klick-Menü");
        a.taste(key, Modifiers::NONE);
        assert_eq!(a.app().arrangement().werkzeug_strg, MENUE[idx], "Ziffer {} wählt Strg-Werkzeug {}", idx + 1, MENUE[idx].name());
        assert_eq!(a.app().arrangement().werkzeug, ursprung_links, "Linksklick-Werkzeug bleibt unverändert");
        assert!(!a.app().arrangement().werkzeugmenue_offen(), "Menü schließt nach Wahl");
    }

    // Auch in den beiden Werkzeugleisten-Menüs wählen Ziffern 1–9 direkt
    a.klick_auf("Linksklick-Werkzeug");
    a.taste(Key::Num3, Modifiers::NONE);
    assert_eq!(a.app().arrangement().werkzeug, Werkzeug::Schere);

    a.klick_auf("Strg+Klick-Werkzeug");
    a.taste(Key::Num6, Modifiers::NONE);
    assert_eq!(a.app().arrangement().werkzeug_strg, Werkzeug::Stumm);
}

#[test]
fn osy92_strg_t_bleibt_teilen() {
    let mut a = app();
    a.spur("MIDI-Spur");
    {
        let s = &mut a.h.state_mut().sitzung_mut().projekt.spuren[0];
        let noten = vec![Note { tonhoehe: 60, start: 0.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false }];
        s.clip_hinzufuegen("Clip", 0.0, 8.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
    }
    a.schritte(3);
    // Clip per Klick auswählen, dann Playhead auf Schlag 4 setzen und Strg+T drücken
    let clip_p = a.in_spur(0, 2.0);
    a.klick(clip_p);
    let lin_p = pos2(a.app().arrangement().x_von(4.0), a.app().arrangement().lineal_y());
    a.klick(lin_p);
    a.schritte(2);
    a.taste(Key::T, STRG);
    assert!(!a.app().arrangement().werkzeugmenue_offen(), "Strg+T öffnet kein Werkzeugmenü");
    assert_eq!(a.app().projekt().spuren[0].clips.len(), 2, "Strg+T teilt den Clip am Playhead");
}

#[test]
fn osy93_kuerzel_overlay_liest_live_belegung_und_wechselt_in_einstellungen() {
    let mut a = app();
    assert!(!a.app().kuerzel_overlay_offen());

    // F1 öffnet das Overlay
    a.taste(Key::F1, Modifiers::NONE);
    assert!(a.app().kuerzel_overlay_offen(), "F1 öffnet die Tastenkürzel-Übersicht");

    // Standard-Eintrag sichtbar (z. B. Metronom = K, Strg+Klick-Werkzeugmenü = Umschalt+T)
    assert!(a.h.query_by_label("Metronom an/aus: K").is_some());
    assert!(a.h.query_by_label("Strg+Klick-Werkzeugmenü: Umschalt+T").is_some());

    // Leertaste startet bei offenem Overlay nicht die Wiedergabe
    a.taste(Key::Space, Modifiers::NONE);
    assert!(!a.app().status().spielt);

    // „Kürzel ändern …“ springt direkt in Einstellungen › Kürzel
    a.klick_auf("Kürzel ändern …");
    assert!(!a.app().kuerzel_overlay_offen());
    assert_eq!(a.app().einstellungen_dialog(), Some(Reiter::Kuerzel));

    // Metronom von K auf Strg+M umbelegen
    a.klick_auf("Kürzel Metronom an/aus: K");
    a.taste(Key::M, STRG);
    a.taste(Key::Escape, Modifiers::NONE);
    assert_eq!(a.app().einstellungen_dialog(), None);

    // Overlay erneut öffnen: zeigt sofort die geänderte Belegung Strg+M
    a.taste(Key::F1, Modifiers::NONE);
    assert!(a.app().kuerzel_overlay_offen());
    assert!(a.h.query_by_label("Metronom an/aus: Strg+M").is_some(), "Overlay zeigt sofort geänderte Belegung");

    // Erneutes F1 schließt wieder
    a.taste(Key::F1, Modifiers::NONE);
    assert!(!a.app().kuerzel_overlay_offen(), "F1 schließt das Overlay wieder");

    // Auch über das Projektmenü erreichbar und mit Esc schließbar
    let titel = a.app().projekt().titel.clone();
    a.klick_auf(&format!("Projektmenü: {titel}"));
    a.klick_auf("Tastenkürzel …");
    assert!(a.app().kuerzel_overlay_offen());
    a.taste(Key::Escape, Modifiers::NONE);
    assert!(!a.app().kuerzel_overlay_offen());

    // Thread-lokale Belegung für weitere Tests sauber zurücksetzen
    osynth::kuerzel::anwenden(&Default::default());
}
