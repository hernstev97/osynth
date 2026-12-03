//! OSY-149: Slip-Editing (Clip-Inhalt bei festen Clip-Grenzen verschieben) für Audio-,
//! MIDI- (inkl. CCs) und Loop-Clips über das Slip-Werkzeug und Alt+Umschalt-Ziehen mit Undo/Redo.
mod hilfe;

use eframe::egui::{Event, Key, Modifiers, Pos2};
use osynth::arrangement::Werkzeug;
use osynth::bearbeiten as b;
use osynth_modell::{AudioClip, ClipInhalt, MidiClip, Note, ReglerArt, ReglerPunkt, ReglerSpur, Schleife, SpurArt};

const STRG_ALT: Modifiers = Modifiers { alt: true, ctrl: true, shift: false, mac_cmd: false, command: true };
const ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: false };
const STRG_UMSCHALT: Modifiers = Modifiers { alt: false, ctrl: true, shift: true, mac_cmd: false, command: true };

fn test_wav_schreiben(pfad: &std::path::Path, sekunden: f64, sr: u32) {
    let spec = hound::WavSpec { channels: 1, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(pfad, spec).unwrap();
    let n = (sekunden * sr as f64).round() as usize;
    for i in 0..n {
        let t = i as f32 / sr as f32;
        w.write_sample((t * 440.0 * std::f32::consts::TAU).sin() * 0.25).unwrap();
    }
    w.finalize().unwrap();
}

fn ziehen_mit(a: &mut hilfe::Probe, von: Pos2, nach: Pos2, mods: Modifiers) {
    a.h.event(Event::ModifiersChanged(mods));
    a.druecken(von, true, mods);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        a.hin(von + (nach - von) * t);
    }
    a.druecken(nach, false, mods);
    a.h.event(Event::ModifiersChanged(Modifiers::NONE));
    a.schritte(3);
}

#[test]
fn audio_slip_editing_ueber_slip_werkzeug_mit_begrenzung_und_undo() {
    let mut a = hilfe::app();
    let wav = a.app().sitzung().ordner().join("slip_test.wav");
    test_wav_schreiben(&wav, 4.0, 48_000);
    let info = a.h.state_mut().sitzung_mut().sample_importieren(&wav).unwrap();
    let _ = std::fs::remove_file(&wav);

    let mut clip_id = String::new();
    a.h.state_mut().einstellen(|p, aus, _| {
        p.tempo = 120.0; // 0,5 s pro Schlag
        p.spuren.clear();
        let s = p.spur_hinzufuegen("Audio", SpurArt::Audio);
        let sid = s.id.clone();
        let mut ac = AudioClip::neu(info.sample);
        ac.quell_tempo = Some(120.0);
        ac.folgt_tempo = true;
        ac.versatz_s = 1.0; // startet bei 1,0 s im 4,0-s-Sample
        // Clip 2 Schläge (= 1,0 s) bei Position 4..6
        clip_id = s.clip_hinzufuegen("Drumloop", 4.0, 2.0, ClipInhalt::Audio(ac)).id.clone();
        aus.spur_setzen(sid);
        aus.clips = vec![clip_id.clone()];
    });
    a.warten(0.08); // Wellenform-Übersicht berechnen lassen

    // Slip-Werkzeug wählen (auch über T-Menü / Werkzeugleiste erreichbar)
    a.werkzeug("Slip");
    assert_eq!(a.app().arrangement().werkzeug, Werkzeug::Slip);

    // Inhalt um +1,0 Schlag nach rechts ziehen -> versatz_s sinkt von 1,0 s auf 0,5 s, Grenzen 4..6 bleiben fest
    let von = a.in_spur(0, 5.0);
    let nach = a.in_spur(0, 6.0);
    ziehen_mit(&mut a, von, nach, Modifiers::NONE);

    let c = b::clip(a.app().projekt(), &clip_id).unwrap();
    assert!((c.position - 4.0).abs() < 1e-6 && (c.laenge - 2.0).abs() < 1e-6, "Clip-Grenzen bleiben fest: pos={}, len={}", c.position, c.laenge);
    let ClipInhalt::Audio(ac) = &c.inhalt else { panic!() };
    assert!((ac.versatz_s - 0.5).abs() < 0.08, "versatz_s sank auf ~0,5 s, ist {}", ac.versatz_s);

    // Weit nach rechts ziehen -> sauber bei 0,0 s geklemmt
    let von = a.in_spur(0, 5.0);
    let weit_rechts = a.in_spur(0, 12.0);
    ziehen_mit(&mut a, von, weit_rechts, Modifiers::NONE);
    let ClipInhalt::Audio(ac) = &b::clip(a.app().projekt(), &clip_id).unwrap().inhalt else { panic!() };
    assert!((ac.versatz_s - 0.0).abs() < 1e-6, "versatz_s nie negativ, ist {}", ac.versatz_s);

    // Undo stellt ~0,5 s wieder her, zweites Undo stellt 1,0 s wieder her
    a.taste(Key::Z, hilfe::STRG);
    a.schritte(2);
    let ClipInhalt::Audio(ac) = &b::clip(a.app().projekt(), &clip_id).unwrap().inhalt else { panic!() };
    assert!((ac.versatz_s - 0.5).abs() < 0.08, "erstes Undo auf ~0,5 s: {}", ac.versatz_s);

    a.taste(Key::Z, hilfe::STRG);
    a.schritte(2);
    let ClipInhalt::Audio(ac) = &b::clip(a.app().projekt(), &clip_id).unwrap().inhalt else { panic!() };
    assert!((ac.versatz_s - 1.0).abs() < 1e-6, "zweites Undo zurück auf 1,0 s: {}", ac.versatz_s);

    // Redo stellt ~0,5 s wieder her
    a.taste(Key::Z, STRG_UMSCHALT);
    a.schritte(2);
    let ClipInhalt::Audio(ac) = &b::clip(a.app().projekt(), &clip_id).unwrap().inhalt else { panic!() };
    assert!((ac.versatz_s - 0.5).abs() < 0.08, "Redo auf ~0,5 s: {}", ac.versatz_s);
}

#[test]
fn midi_slip_editing_mit_noten_cc_alt_umschalt_und_loop() {
    let mut a = hilfe::app();
    let mut midi_id = String::new();
    let mut loop_id = String::new();
    a.h.state_mut().einstellen(|p, aus, _| {
        p.tempo = 120.0;
        p.spuren.clear();
        let s = p.spur_hinzufuegen("Synth", SpurArt::Midi);
        let sid = s.id.clone();
        let mut cc = ReglerSpur::neu(ReglerArt::Cc(1), 0);
        cc.punkte = vec![ReglerPunkt { zeit: 0.5, wert: 32 }, ReglerPunkt { zeit: 2.0, wert: 115 }];
        let mc = MidiClip {
            noten: vec![
                Note { tonhoehe: 60, start: 0.5, laenge: 0.5, anschlag: 100, kanal: 0, stumm: false },
                Note { tonhoehe: 64, start: 1.5, laenge: 0.5, anschlag: 90, kanal: 0, stumm: false },
            ],
            regler: vec![cc],
            skala: None,
        };
        midi_id = s.clip_hinzufuegen("Arp", 2.0, 4.0, ClipInhalt::Midi(mc)).id.clone();
        let lc = s.clip_hinzufuegen(
            "LoopClip",
            10.0,
            8.0,
            ClipInhalt::Midi(MidiClip {
                noten: vec![Note { tonhoehe: 67, start: 0.0, laenge: 0.5, anschlag: 100, kanal: 0, stumm: false }],
                ..Default::default()
            }),
        );
        lc.schleife = Some(Schleife { laenge: 4.0, versatz: 0.0 });
        loop_id = lc.id.clone();
        aus.spur_setzen(sid);
        aus.clips = vec![midi_id.clone()];
    });
    a.schritte(3);
    assert_eq!(a.app().arrangement().werkzeug, Werkzeug::Zeiger);

    // 1. Im Zeiger-Werkzeug: Strg+Alt-Ziehen auf Clip-Körper verschiebt Noten + CCs (kopiert NICHT!)
    let von = a.in_spur(0, 4.0);
    let nach = a.in_spur(0, 5.0);
    ziehen_mit(&mut a, von, nach, STRG_ALT);

    assert_eq!(a.app().projekt().spuren[0].clips.len(), 2, "Strg+Alt-Slip legt keine Kopie an");
    let c = b::clip(a.app().projekt(), &midi_id).unwrap();
    assert!((c.position - 2.0).abs() < 1e-6 && (c.laenge - 4.0).abs() < 1e-6, "MIDI-Clip-Grenzen bleiben fest");
    let ClipInhalt::Midi(m) = &c.inhalt else { panic!() };
    assert!((m.noten[0].start - 1.5).abs() < 0.08, "Note 0 um +1 Schlag verschoben: {}", m.noten[0].start);
    assert!((m.noten[1].start - 2.5).abs() < 0.08, "Note 1 um +1 Schlag verschoben: {}", m.noten[1].start);
    assert!((m.regler[0].punkte[0].zeit - 1.5).abs() < 0.08, "CC-Punkt 0 mitverschoben: {}", m.regler[0].punkte[0].zeit);
    assert!((m.regler[0].punkte[1].zeit - 3.0).abs() < 0.08, "CC-Punkt 1 mitverschoben: {}", m.regler[0].punkte[1].zeit);

    // Undo holt Noten und CCs als einen Schritt zurück
    a.taste(Key::Z, hilfe::STRG);
    a.schritte(2);
    let ClipInhalt::Midi(m) = &b::clip(a.app().projekt(), &midi_id).unwrap().inhalt else { panic!() };
    assert!((m.noten[0].start - 0.5).abs() < 1e-6 && (m.regler[0].punkte[0].zeit - 0.5).abs() < 1e-6, "Undo setzt Noten & CCs zurück");

    // 2. Geloopter Clip: Slip rotiert Schleife::versatz modulo Durchgangslänge
    a.h.state_mut().einstellen(|_, aus, _| aus.clips = vec![loop_id.clone()]);
    a.schritte(2);
    let von = a.in_spur(0, 14.0);
    let nach = a.in_spur(0, 15.0);
    ziehen_mit(&mut a, von, nach, STRG_ALT);
    let lc = b::clip(a.app().projekt(), &loop_id).unwrap();
    assert!((lc.position - 10.0).abs() < 1e-6 && (lc.laenge - 8.0).abs() < 1e-6);
    let sv = lc.schleife.unwrap().versatz;
    assert!((sv - 3.0).abs() < 0.08, "Loop-Versatz um +1 Schlag rotiert -> ~3.0, ist {sv}");

    // 3. Reines Alt-Ziehen (ohne Umschalt) kopiert weiterhin normal
    a.h.state_mut().einstellen(|_, aus, _| aus.clips = vec![midi_id.clone()]);
    a.schritte(2);
    let von = a.in_spur(0, 4.0);
    let nach = a.in_spur(0, 6.0);
    ziehen_mit(&mut a, von, nach, ALT);
    assert_eq!(a.app().projekt().spuren[0].clips.len(), 3, "Alt-Ziehen ohne Umschalt kopiert weiterhin");
}
