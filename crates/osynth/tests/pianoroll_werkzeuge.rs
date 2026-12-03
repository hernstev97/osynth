//! OSY-133: Pianoroll – Noten-Split (Schere & Strg+T), Einzelnoten-Mute & Noten-Kleben
//! inklusive Serde-Rückwärtskompatibilität, Undo/Redo und echter Oberflächen-Bedienung.
mod hilfe;

use eframe::egui::{Event, Key, Modifiers, pos2};
use osynth::zustand::UntenReiter;
use osynth::bearbeiten as b;
use osynth::pianoroll::RollWerkzeug;
use osynth_modell::{ClipInhalt, MidiClip, Note, SpurArt};

const STRG_UMSCHALT: Modifiers = Modifiers { alt: false, ctrl: true, shift: true, mac_cmd: false, command: true };
const ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: false };

fn noten_von(a: &hilfe::Probe, clip_id: &str) -> Vec<Note> {
    let c = b::clip(a.app().projekt(), clip_id).expect("Clip existiert");
    let ClipInhalt::Midi(m) = &c.inhalt else { panic!("kein MIDI-Clip") };
    m.noten.clone()
}

fn roll_vorbereiten(noten: Vec<Note>) -> (hilfe::Probe, String) {
    let mut a = hilfe::app();
    let mut clip_id = String::new();
    a.h.state_mut().einstellen(|p, aus, reiter| {
        p.spuren.clear();
        let s = p.spur_hinzufuegen("Synth", SpurArt::Midi);
        let sid = s.id.clone();
        clip_id = s.clip_hinzufuegen("Melodie", 0.0, 8.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() })).id.clone();
        aus.spur = Some(sid);
        aus.clips = vec![clip_id.clone()];
        *reiter = UntenReiter::Editor;
    });
    a.schritte(3);
    // Editor öffnen per Taste E (falls unten zu oder Clip wechseln)
    if !a.app().unten_offen() || a.app().pianoroll().clip.as_deref() != Some(clip_id.as_str()) {
        a.taste(Key::E, Modifiers::NONE);
        a.schritte(3);
    }
    assert_eq!(a.app().pianoroll().clip.as_deref(), Some(clip_id.as_str()), "MIDI-Clip in Pianoroll offen");
    // Fokus in die Pianoroll setzen (Klick ins leere Gitter innerhalb des sichtbaren Bereichs)
    let p_fokus = a.app().pianoroll().punkt(62, 6.0);
    assert!(a.app().pianoroll().gitter().contains(p_fokus), "Fokuspunkt liegt im Pianoroll-Gitter");
    a.klick(p_fokus);
    a.schritte(2);
    (a, clip_id)
}

#[test]
fn note_stumm_serde_rueckwaertskompatibel() {
    let alt_json = r#"{"tonhoehe":60,"start":1.0,"laenge":0.5,"anschlag":100,"kanal":0}"#;
    let n: Note = serde_json::from_str(alt_json).expect("altes Note-JSON lesbar");
    assert!(!n.stumm, "Default für stumm ist false");
    let neu_json = serde_json::to_string(&n).unwrap();
    assert!(!neu_json.contains("stumm"), "stumm=false wird nicht ins JSON geschrieben");

    let mut stumm_note = n;
    stumm_note.stumm = true;
    let s_json = serde_json::to_string(&stumm_note).unwrap();
    assert!(s_json.contains("\"stumm\":true"));
    let geladen: Note = serde_json::from_str(&s_json).unwrap();
    assert!(geladen.stumm);
}

#[test]
fn schere_teilt_note_am_raster_und_per_alt_frei_und_playhead_mit_undo() {
    let (mut a, cid) = roll_vorbereiten(vec![
        Note { tonhoehe: 60, start: 0.0, laenge: 4.0, anschlag: 96, kanal: 2, stumm: false },
    ]);

    // 1. Schere über die Pianoroll-Werkzeugleiste wählen (Standardraster 1/16 = 0.25)
    a.klick_auf("Schere: Noten teilen (Alt ohne Raster)");
    assert_eq!(a.app().pianoroll().werkzeug, RollWerkzeug::Schere);

    // Klick bei 2.04 rastet auf 2.0
    let pt = a.app().pianoroll().punkt(60, 2.04);
    a.klick(pt);
    a.schritte(3);
    let mut ns = noten_von(&a, &cid);
    ns.sort_by(|x, y| x.start.total_cmp(&y.start));
    assert_eq!(ns.len(), 2, "Note wurde mit der Schere geteilt");
    assert!((ns[0].start - 0.0).abs() < 1e-6 && (ns[0].laenge - 2.0).abs() < 1e-6);
    assert!((ns[1].start - 2.0).abs() < 1e-6 && (ns[1].laenge - 2.0).abs() < 1e-6);
    assert_eq!((ns[1].anschlag, ns[1].kanal, ns[1].stumm), (96, 2, false));

    // 2. Schere mit Alt ohne Raster: rechte Hälfte bei 2.37 (zwischen 2.25 und 2.50) teilen
    a.h.event(Event::ModifiersChanged(ALT));
    let pt_alt = a.app().pianoroll().punkt(60, 2.37);
    a.klick_mit(pt_alt, ALT);
    a.h.event(Event::ModifiersChanged(Modifiers::NONE));
    a.schritte(3);
    let mut ns = noten_von(&a, &cid);
    ns.sort_by(|x, y| x.start.total_cmp(&y.start));
    assert_eq!(ns.len(), 3, "Alt+Schere teilt zwischen den Rasterlinien");
    assert!((ns[1].start - 2.0).abs() < 1e-6 && (ns[1].laenge - 0.37).abs() < 0.06, "freie Schnittposition: {:?}", ns[1]);

    // 3. Playhead auf 1.0 setzen (Klick ins Editor-Lineal) und Strg+T (TeilenAmPlayhead)
    let p_leer = a.app().pianoroll().punkt(62, 6.0);
    assert!(a.app().pianoroll().gitter().contains(p_leer));
    a.klick(p_leer);
    let x_1 = a.app().pianoroll().punkt(60, 1.0).x;
    let y_lineal = a.app().pianoroll().gitter().min.y - 10.0;
    a.klick(pos2(x_1, y_lineal));
    a.warten(0.06);
    assert!((a.app().status().position - 1.0).abs() < 0.05, "Playhead auf 1.0: {}", a.app().status().position);
    // Fokus zurück in Gitter und Strg+T
    a.klick(p_leer);
    a.taste(Key::T, hilfe::STRG);
    a.schritte(3);
    let mut ns = noten_von(&a, &cid);
    ns.sort_by(|x, y| x.start.total_cmp(&y.start));
    assert_eq!(ns.len(), 4, "Strg+T teilt Note am Playhead");
    assert!((ns[0].laenge - 1.0).abs() < 1e-6 && (ns[1].start - 1.0).abs() < 1e-6 && (ns[1].laenge - 1.0).abs() < 1e-6);

    // 4. Undo / Redo
    a.taste(Key::Z, hilfe::STRG);
    a.schritte(3);
    assert_eq!(noten_von(&a, &cid).len(), 3, "Undo macht Playhead-Split rückgängig");
    a.taste(Key::Z, STRG_UMSCHALT);
    a.schritte(3);
    assert_eq!(noten_von(&a, &cid).len(), 4, "Redo stellt Playhead-Split wieder her");
}

#[test]
fn einzelnoten_mute_und_noten_kleben_mit_undo_redo() {
    let (mut a, cid) = roll_vorbereiten(vec![
        Note { tonhoehe: 60, start: 0.0, laenge: 1.0, anschlag: 110, kanal: 1, stumm: false },
        Note { tonhoehe: 60, start: 1.5, laenge: 1.0, anschlag: 80, kanal: 1, stumm: false },
        Note { tonhoehe: 64, start: 0.0, laenge: 1.0, anschlag: 90, kanal: 0, stumm: false },
        Note { tonhoehe: 60, start: 4.0, laenge: 1.0, anschlag: 70, kanal: 1, stumm: false },
    ]);

    // 1. Stumm-Werkzeug über Werkzeugleiste wählen: einzelne Note per Klick stummschalten
    a.klick_auf("Noten-Mute: einzelne Noten stummschalten, Ziehen über mehrere Noten");
    assert_eq!(a.app().pianoroll().werkzeug, RollWerkzeug::Stumm);
    let p_c3 = a.app().pianoroll().punkt(60, 0.5);
    a.klick(p_c3);
    a.schritte(3);
    assert!(noten_von(&a, &cid)[0].stumm, "erste Note stummgeschaltet");
    assert!(!noten_von(&a, &cid)[1].stumm, "zweite Note bleibt aktiv");

    // Undo / Redo für Einzelnoten-Mute
    a.taste(Key::Z, hilfe::STRG);
    a.schritte(3);
    assert!(!noten_von(&a, &cid)[0].stumm, "Undo hebt Einzelnoten-Mute auf");
    a.taste(Key::Z, STRG_UMSCHALT);
    a.schritte(3);
    assert!(noten_von(&a, &cid)[0].stumm, "Redo stellt Einzelnoten-Mute wieder her");

    // 2. Erste drei Noten wählen (Zeiger + Umschalt+Klick), dann Kleben-Werkzeug auf C3 klicken
    a.klick_auf("Zeiger: auswählen, verschieben, Länge am rechten Rand, Alt kopiert, Doppelklick legt Note an");
    let p0 = a.app().pianoroll().punkt(60, 0.5);
    let p1 = a.app().pianoroll().punkt(60, 2.0);
    let p2 = a.app().pianoroll().punkt(64, 0.5);
    a.klick(p0);
    a.h.event(Event::ModifiersChanged(Modifiers::SHIFT));
    a.klick_mit(p1, Modifiers::SHIFT);
    a.klick_mit(p2, Modifiers::SHIFT);
    a.h.event(Event::ModifiersChanged(Modifiers::NONE));
    assert_eq!(a.app().pianoroll().auswahl.len(), 3);

    a.klick_auf("Noten kleben: ausgewählte Noten derselben Tonhöhe verbinden");
    assert_eq!(a.app().pianoroll().werkzeug, RollWerkzeug::Kleben);
    a.klick(p0);
    a.schritte(3);

    let ns = noten_von(&a, &cid);
    assert_eq!(ns.len(), 3, "zwei gewählte C3-Noten zu einer geklebt; E3 und unselektierte C3 bleiben");
    let geklebt = ns.iter().find(|n| n.tonhoehe == 60 && (n.start - 0.0).abs() < 1e-6).expect("geklebte C3-Note");
    assert!((geklebt.laenge - 2.5).abs() < 1e-6, "Länge 0..2.5: {}", geklebt.laenge);
    assert_eq!(geklebt.anschlag, 110, "Anschlag der frühesten Note übernommen");
    assert!(!geklebt.stumm, "mindestens eine aktive Note -> geklebte Note ist aktiv");
    assert!(ns.iter().any(|n| n.tonhoehe == 64 && (n.laenge - 1.0).abs() < 1e-6), "andere Tonhöhe bleibt getrennt");
    assert!(ns.iter().any(|n| n.tonhoehe == 60 && (n.start - 4.0).abs() < 1e-6), "nicht gewählte C3-Note bleibt unberührt");

    // Undo / Redo nach Kleben
    a.taste(Key::Z, hilfe::STRG);
    a.schritte(3);
    assert_eq!(noten_von(&a, &cid).len(), 4, "Undo trennt geklebte Noten wieder");
    a.taste(Key::Z, STRG_UMSCHALT);
    a.schritte(3);
    assert_eq!(noten_von(&a, &cid).len(), 3, "Redo klebt Noten wieder zusammen");
}
