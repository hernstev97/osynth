//! OSY-52: C setzt den Cycle auf die gewählten Clips (MIDI und Audio, Loop-Clips mit ganzer
//! Länge), im Editor auf die gewählten Noten bzw. den Clip; ohne Auswahl bleibt C ein
//! Schalter. Echte App, Engine ohne Audio-Gerät (nie hörbar), simulierte Maus und Tastatur.
mod hilfe;
use eframe::egui::{Event, Key, Modifiers, Pos2};
use hilfe::{Probe, STRG, app};
use osynth_modell::{AudioClip, ClipInhalt, Inhalt, LoopBereich, Note, SampleVerweis, Schleife, SpurArt};

fn cycle(a: &Probe) -> LoopBereich {
    a.app().projekt().loop_bereich
}

fn c(a: &mut Probe) {
    a.taste(Key::C, Modifiers::NONE);
}

/// Klick mit Pause danach, damit der nächste Klick kein Doppelklick wird.
fn klick(a: &mut Probe, p: Pos2) {
    a.klick(p);
    a.schritte(2);
}

/// Klick mit gehaltener Umschalttaste (egui liest Umschalt aus dem Eingabezustand).
fn umschalt_klick(a: &mut Probe, p: Pos2) {
    a.h.event(Event::ModifiersChanged(Modifiers::SHIFT));
    a.klick_mit(p, Modifiers::SHIFT);
    a.h.event(Event::ModifiersChanged(Modifiers::NONE));
    a.schritte(2);
}

/// Projekt: Spur 0 MIDI mit Clip 4..12 (Noten bei 1..2 und 3..3,5 im Clip), Spur 1 Audio
/// mit Clip 16..24 und Loop-Clip 32..48 (Durchgang 4 Schläge).
fn aufbauen() -> (Probe, String, String, String) {
    let mut a = app();
    let mut ids = (String::new(), String::new(), String::new());
    a.h.state_mut().einstellen(|p, _, _| {
        let noten = vec![Note { tonhoehe: 60, start: 1.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false }, Note { tonhoehe: 64, start: 3.0, laenge: 0.5, anschlag: 100, kanal: 0, stumm: false }];
        ids.0 = p.spur_hinzufuegen("Synth", SpurArt::Midi).clip_hinzufuegen("Hook", 4.0, 8.0, ClipInhalt::Midi(osynth_modell::MidiClip { noten, ..Default::default() })).id.clone();
        let s = SampleVerweis { datei: "gibt-es-nicht.wav".into(), inhalt: Inhalt::von_bytes(b"x"), bytes: 1 };
        let spur = p.spur_hinzufuegen("Loop", SpurArt::Audio);
        ids.1 = spur.clip_hinzufuegen("Loop", 16.0, 8.0, ClipInhalt::Audio(AudioClip::neu(s.clone()))).id.clone();
        let l = spur.clip_hinzufuegen("Loop lang", 32.0, 16.0, ClipInhalt::Audio(AudioClip::neu(s)));
        l.schleife = Some(Schleife { laenge: 4.0, versatz: 0.0 });
        ids.2 = l.id.clone();
    });
    a.schritte(4);
    (a, ids.0, ids.1, ids.2)
}

#[test]
fn c_setzt_cycle_auf_gewaehlte_clips() {
    let (mut a, midi, audio, lang) = aufbauen();
    let vorher = cycle(&a);
    assert!(!vorher.an);

    // ohne Auswahl: Schalter wie bisher, Bereich bleibt
    c(&mut a);
    assert!(cycle(&a).an, "C ohne Auswahl schaltet nicht an");
    assert_eq!((cycle(&a).start, cycle(&a).ende), (vorher.start, vorher.ende));
    c(&mut a);
    assert!(!cycle(&a).an, "C ohne Auswahl schaltet nicht aus");

    // MIDI-Clip wählen, C: Cycle genau auf dem Clip, an
    let p = a.in_spur(0, 6.0);
    klick(&mut a, p);
    assert_eq!(a.app().auswahl().clips, std::slice::from_ref(&midi));
    c(&mut a);
    assert_eq!(cycle(&a), LoopBereich { an: true, start: 4.0, ende: 12.0 }, "MIDI-Clip");
    // noch einmal C: aus, Bereich bleibt (C bleibt ein Schalter)
    c(&mut a);
    assert_eq!(cycle(&a), LoopBereich { an: false, start: 4.0, ende: 12.0 }, "zweites C");
    // Strg+Z bringt den Cycle wieder an
    a.taste(Key::Z, STRG);
    assert_eq!(cycle(&a), LoopBereich { an: true, start: 4.0, ende: 12.0 }, "Rückgängig");

    // Audioclip wählen: Cycle springt auf ihn und bleibt an
    let p = a.in_spur(1, 20.0);
    klick(&mut a, p);
    assert_eq!(a.app().auswahl().clips, std::slice::from_ref(&audio));
    c(&mut a);
    assert_eq!(cycle(&a), LoopBereich { an: true, start: 16.0, ende: 24.0 }, "Audioclip");

    // Loop-Clip: die ganze Länge im Arrangement
    let p = a.in_spur(1, 34.0);
    klick(&mut a, p);
    assert_eq!(a.app().auswahl().clips, std::slice::from_ref(&lang));
    c(&mut a);
    assert_eq!(cycle(&a), LoopBereich { an: true, start: 32.0, ende: 48.0 }, "Loop-Clip");

    // mehrere Clips (Umschalt-Klick): vom ersten Anfang bis zum letzten Ende
    let p = a.in_spur(0, 6.0);
    umschalt_klick(&mut a, p);
    assert_eq!(a.app().auswahl().clips.len(), 2, "Mehrfachauswahl: {:?}", a.app().auswahl().clips);
    c(&mut a);
    assert_eq!(cycle(&a), LoopBereich { an: true, start: 4.0, ende: 48.0 }, "zwei Clips");

    // Auswahl aufheben (Esc): wieder Schalter
    a.taste(Key::Escape, Modifiers::NONE);
    assert!(a.app().auswahl().clips.is_empty());
    c(&mut a);
    assert_eq!(cycle(&a), LoopBereich { an: false, start: 4.0, ende: 48.0 }, "Schalter nach Esc");
}

#[test]
fn c_im_editor_auf_noten_sonst_auf_den_clip() {
    let (mut a, midi, _, _) = aufbauen();
    // Clip wählen, P öffnet den Editor, Klick in eine freie Stelle der Pianoroll gibt ihm
    // den Fokus
    let p = a.in_spur(0, 6.0);
    klick(&mut a, p);
    a.taste(Key::P, Modifiers::NONE);
    assert_eq!(a.app().pianoroll().clip.as_deref(), Some(midi.as_str()), "Editor nicht offen");
    let g = a.app().pianoroll().gitter();
    klick(&mut a, g.right_top() + eframe::egui::vec2(-10.0, 10.0));

    // alle Noten wählen (Strg+A im Editor), C: Cycle auf die Noten (Clip 4 + 1 … 4 + 3,5)
    a.taste(Key::A, STRG);
    assert_eq!(a.app().pianoroll().auswahl.len(), 2);
    c(&mut a);
    assert_eq!(cycle(&a), LoopBereich { an: true, start: 5.0, ende: 7.5 }, "Noten");
    c(&mut a);
    assert!(!cycle(&a).an, "zweites C auf denselben Noten");

    // Notenauswahl aufheben: C nimmt den Clip
    a.taste(Key::Escape, Modifiers::NONE);
    assert!(a.app().pianoroll().auswahl.is_empty());
    c(&mut a);
    assert_eq!(cycle(&a), LoopBereich { an: true, start: 4.0, ende: 12.0 }, "Clip im Editor");
}
