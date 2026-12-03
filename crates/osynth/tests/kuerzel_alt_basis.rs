//! OSY-169: Alt-Modifier in Custom-Bindings (inkl. Konfliktprüfung) & Basis-Shortcuts
//! (Spur M/S/R, Clip/Note-Mute, Clip/Note-Kleben, Marker-Sprung) inkl. F1-Overlay.
mod hilfe;

use eframe::egui::{Event, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use osynth::bearbeiten as b;
use osynth::einstellungen_dialog::Reiter;
use osynth::zustand::UntenReiter;
use osynth_modell::{ClipInhalt, Marker, MidiClip, Note, SpurArt, neue_id};

const ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: false };
const UMSCHALT: Modifiers = Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: false, command: false };
const STRG_ALT: Modifiers = Modifiers { alt: true, ctrl: true, shift: false, mac_cmd: false, command: true };

#[test]
fn basis_shortcuts_spur_clip_noten_marker_und_f1_overlay() {
    osynth::kuerzel::anwenden(&Default::default());
    let mut a = hilfe::app();
    let mut c1_id = String::new();
    let mut c2_id = String::new();
    a.h.state_mut().einstellen(|p, aus, _| {
        p.spuren.clear();
        let s = p.spur_hinzufuegen("Lead", SpurArt::Midi);
        let sid = s.id.clone();
        c1_id = s
            .clip_hinzufuegen(
                "A",
                0.0,
                2.0,
                ClipInhalt::Midi(MidiClip {
                    noten: vec![
                        Note { tonhoehe: 60, start: 0.0, laenge: 0.5, anschlag: 100, kanal: 0, stumm: false },
                        Note { tonhoehe: 60, start: 1.0, laenge: 0.5, anschlag: 90, kanal: 0, stumm: false },
                    ],
                    ..Default::default()
                }),
            )
            .id
            .clone();
        c2_id = s
            .clip_hinzufuegen(
                "B",
                2.0,
                2.0,
                ClipInhalt::Midi(MidiClip {
                    noten: vec![Note { tonhoehe: 64, start: 0.0, laenge: 0.5, anschlag: 95, kanal: 0, stumm: false }],
                    ..Default::default()
                }),
            )
            .id
            .clone();
        p.marker = vec![
            Marker { id: neue_id("m"), name: "Intro".into(), position: 4.0 },
            Marker { id: neue_id("m"), name: "Drop".into(), position: 12.0 },
        ];
        aus.spur_setzen(sid);
        aus.clips = vec![c1_id.clone()];
    });
    a.schritte(3);

    // 1. Spur M / S / Umschalt+R
    assert!(!a.app().projekt().spuren[0].kanal.stumm);
    a.taste(Key::M, Modifiers::NONE);
    assert!(a.app().projekt().spuren[0].kanal.stumm, "M schaltet ausgewählte Spur stumm");
    a.taste(Key::M, Modifiers::NONE);
    assert!(!a.app().projekt().spuren[0].kanal.stumm, "erneutes M hebt Spur-Mute auf");

    a.taste(Key::S, Modifiers::NONE);
    assert!(a.app().projekt().spuren[0].kanal.solo, "S schaltet Spur auf Solo");
    a.taste(Key::S, Modifiers::NONE);
    assert!(!a.app().projekt().spuren[0].kanal.solo);

    a.taste(Key::R, UMSCHALT);
    assert!(a.app().projekt().spuren[0].aufnahme, "Umschalt+R schaltet Spur aufnahmebereit");
    assert!(!a.app().status().nimmt_auf, "Umschalt+R startet keine globale Aufnahme");
    a.taste(Key::R, UMSCHALT);
    assert!(!a.app().projekt().spuren[0].aufnahme);

    // 2. Marker-Sprung Alt+. und Alt+,
    a.taste(Key::Period, ALT);
    a.warten(0.06);
    assert!((a.app().status().position - 4.0).abs() < 0.05, "Alt+. springt zum ersten Marker (4.0), ist {}", a.app().status().position);
    a.taste(Key::Period, ALT);
    a.warten(0.06);
    assert!((a.app().status().position - 12.0).abs() < 0.05, "Alt+. springt zum zweiten Marker (12.0), ist {}", a.app().status().position);
    a.taste(Key::Comma, ALT);
    a.warten(0.06);
    assert!((a.app().status().position - 4.0).abs() < 0.05, "Alt+, springt zurück zum ersten Marker (4.0), ist {}", a.app().status().position);
    a.taste(Key::Comma, ALT);
    a.warten(0.06);
    assert!(a.app().status().position.abs() < 0.05, "Alt+, vor erstem Marker springt auf 0.0, ist {}", a.app().status().position);

    // 3. Clip-Mute (Alt+M) im Arrangement
    assert!(!b::clip(a.app().projekt(), &c1_id).unwrap().stumm);
    a.taste(Key::M, ALT);
    assert!(b::clip(a.app().projekt(), &c1_id).unwrap().stumm, "Alt+M schaltet gewählten Clip stumm");
    a.taste(Key::M, ALT);
    assert!(!b::clip(a.app().projekt(), &c1_id).unwrap().stumm, "erneutes Alt+M hebt Clip-Mute auf");

    // 4. In der Pianoroll: Alt+M schaltet Einzelnoten stumm, Strg+J klebt Noten gleicher Tonhöhe
    a.h.state_mut().einstellen(|_, aus, reiter| {
        aus.clips = vec![c1_id.clone()];
        *reiter = UntenReiter::Editor;
    });
    a.schritte(2);
    if !a.app().unten_offen() || a.app().pianoroll().clip.as_deref() != Some(c1_id.as_str()) {
        a.taste(Key::E, Modifiers::NONE);
        a.schritte(3);
    }
    let p_n0 = a.app().pianoroll().punkt(60, 0.25);
    let p_n1 = a.app().pianoroll().punkt(60, 1.25);
    a.klick(p_n0);
    a.taste(Key::M, ALT);
    let ClipInhalt::Midi(m) = &b::clip(a.app().projekt(), &c1_id).unwrap().inhalt else { panic!() };
    assert!(m.noten[0].stumm && !m.noten[1].stumm, "Alt+M in Pianoroll mutet nur gewählte Note");

    a.h.event(Event::ModifiersChanged(Modifiers::SHIFT));
    a.klick_mit(p_n1, Modifiers::SHIFT);
    a.h.event(Event::ModifiersChanged(Modifiers::NONE));
    assert_eq!(a.app().pianoroll().auswahl.len(), 2);
    a.taste(Key::J, hilfe::STRG);
    let ClipInhalt::Midi(m) = &b::clip(a.app().projekt(), &c1_id).unwrap().inhalt else { panic!() };
    assert_eq!(m.noten.len(), 1, "Strg+J in Pianoroll klebt gewählte Noten gleicher Tonhöhe");
    assert!((m.noten[0].laenge - 1.5).abs() < 1e-6);

    // 5. Zurück im Arrangement: Strg+J klebt gewählte Clips zusammen
    let kopf = a.kopf(0);
    a.klick(kopf);
    a.h.state_mut().einstellen(|_, aus, _| {
        aus.clips = vec![c1_id.clone(), c2_id.clone()];
    });
    a.schritte(2);
    a.taste(Key::J, hilfe::STRG);
    a.schritte(2);
    assert_eq!(a.app().projekt().spuren[0].clips.len(), 1, "Strg+J klebt beide MIDI-Clips im Arrangement");
    assert!((a.app().projekt().spuren[0].clips[0].laenge - 4.0).abs() < 1e-6);

    // 6. Alle neuen Basis-Kürzel erscheinen automatisch im F1-Overlay
    a.taste(Key::F1, Modifiers::NONE);
    assert!(a.app().kuerzel_overlay_offen());
    for eintrag in [
        "Spur stummschalten: M",
        "Spur Solo: S",
        "Spur aufnahmebereit: Umschalt+R",
        "Clip / Note stummschalten: Alt+M",
        "Clips / Noten kleben: Strg+J",
        "Vorheriger Marker: Alt+,",
        "Nächster Marker: Alt+.",
        "Versteckte Spuren ein/aus: H",
    ] {
        assert!(a.h.query_by_label(eintrag).is_some(), "F1-Overlay enthält „{eintrag}“");
    }
    a.taste(Key::Escape, Modifiers::NONE);
}

#[test]
fn alt_modifier_in_custom_bindings_und_konfliktpruefung() {
    osynth::kuerzel::anwenden(&Default::default());
    let mut a = hilfe::app();

    // Einstellungen › Kürzel über F1 -> „Kürzel ändern …“ öffnen
    a.taste(Key::F1, Modifiers::NONE);
    a.klick_auf("Kürzel ändern …");
    assert_eq!(a.app().einstellungen_dialog(), Some(Reiter::Kuerzel));

    // 1. Freie Alt-Kombination (Strg+Alt+K) auf Metronom legen
    a.klick_auf("Kürzel Metronom an/aus: K");
    a.taste(Key::K, STRG_ALT);
    assert!(a.h.query_by_label("Kürzel Metronom an/aus: Strg+Alt+K").is_some(), "Alt-Kombination aufgenommen");

    // 2. Bereits belegte Alt-Kombination (Alt+, gehört Vorheriger Marker) auf Metronom -> Konfliktfrage
    a.klick_auf("Kürzel Metronom an/aus: Strg+Alt+K");
    a.taste(Key::Comma, ALT);
    // Konflikt-Ersetzen bestätigen
    a.klick_auf("Ersetzen");
    assert!(a.h.query_by_label("Kürzel Metronom an/aus: Alt+,").is_some(), "Alt-Konflikt ersetzt");
    assert!(a.h.query_by_label("Kürzel Vorheriger Marker: –").is_some(), "bisheriger Besitzer freigegeben");

    // Einstellungen schließen und neues Alt-Kürzel live auslösen
    a.taste(Key::Escape, Modifiers::NONE);
    assert_eq!(a.app().einstellungen_dialog(), None);
    let vorher = a.app().projekt().metronom.an;
    a.taste(Key::Comma, ALT);
    assert_eq!(a.app().projekt().metronom.an, !vorher, "neu belegtes Alt-Kürzel wirkt live");

    // Thread-lokale Belegung sauber zurücksetzen
    osynth::kuerzel::anwenden(&Default::default());
}
