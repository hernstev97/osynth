//! Notenskalaquantisierung im MIDI-Editor (Pianoroll), Entscheidung E vom 1.12.2026:
//! - Übernimmt die Projekt-Tonart automatisch.
//! - Knopf „In Skala“ bewegt bestehende Noten in die aktive Skala (mit Rückgängig).
//! - Knopf „Skala“ rastet neu bewegte (Ziehen & Pfeiltasten) und neu gezeichnete Noten in die Skala ein.
//! - Eigene Skala für Clip oder Spur unabhängig von der Projekt-Tonart, überlebt Sichern & Neustart.
//! Läuft durch die echte App mit `pruefhilfe`, ohne Audio-Gerät (nie hörbar).
mod pruefhilfe;
use eframe::egui::{Key, Modifiers};
use osynth::sitzung::Sitzung;
use osynth_modell::*;
use pruefhilfe::*;

fn noten_im_clip(pr: &Pr) -> Vec<u8> {
    let ClipInhalt::Midi(m) = &pr.projekt().spuren[0].clips[0].inhalt else { panic!("kein MIDI-Clip") };
    m.noten.iter().map(|n| n.tonhoehe).collect()
}

#[test]
fn notenskalaquantisierung_im_midi_editor() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let projekt_ordner = tmp.path().join("Projekt");

    // Projekt mit Tonart C-Dur und einem MIDI-Clip mit skalenfremden Tönen (C#4=61, D#4=63, F#4=66, C4=60)
    let clip_id = {
        let mut s = Sitzung::neu(&projekt_ordner, "Skala").unwrap();
        s.projekt.tonart = Some("C-Dur".into());
        let spur = s.projekt.spur_hinzufuegen("Synth", SpurArt::Midi);
        let noten = vec![
            Note { tonhoehe: 60, start: 0.0, laenge: 0.5, anschlag: 100, kanal: 0, stumm: false },
            Note { tonhoehe: 61, start: 1.0, laenge: 0.5, anschlag: 100, kanal: 0, stumm: false },
            Note { tonhoehe: 63, start: 2.0, laenge: 0.5, anschlag: 100, kanal: 0, stumm: false },
            Note { tonhoehe: 66, start: 3.0, laenge: 0.5, anschlag: 100, kanal: 0, stumm: false },
        ];
        let id = spur.clip_hinzufuegen("Melodie", 0.0, 4.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() })).id.clone();
        s.speichern(Some("Start")).unwrap();
        id
    };

    let mut pr = starten(tmp.path());
    // Clip im MIDI-Editor öffnen (Doppelklick auf den Clip im Arrangement)
    let clip_pos = pr.in_spur(0, 1.0);
    pr.doppelklick(clip_pos);
    pr.bis(3.0, "Pianoroll offen", |a| a.pianoroll().clip.as_deref() == Some(clip_id.as_str()));

    let c_dur = Notenskala::neu(0, TonleiterArt::Dur);
    assert_eq!(pr.app().pianoroll().aktive_skala(pr.projekt()), Some(c_dur));
    assert!(!pr.app().pianoroll().skala_einrasten);

    // 1. Ein-Klick „In Skala“: alle bestehenden Noten landen in C-Dur, Strg+Z holt Original zurück
    pr.klick_auf("In Skala");
    let danach = noten_im_clip(&pr);
    assert!(danach.iter().all(|&t| c_dur.enthaelt(t)), "nicht alle Noten in C-Dur: {danach:?}");
    assert_ne!(danach, vec![60, 61, 63, 66]);
    pr.taste(Key::Z, STRG);
    assert_eq!(noten_im_clip(&pr), vec![60, 61, 63, 66], "Rückgängig stellt Originalnoten wieder her");

    // 2. Knopf „Skala“ aktivieren: neu bewegte Noten (Ziehen & Pfeiltaste) + neu gezeichnete Noten
    //    richten sich nach C-Dur
    pr.klick_auf("Skala");
    assert!(pr.app().pianoroll().skala_einrasten, "Skalen-Einrasten nicht aktiv");

    // Erste Note (C4 = 60 bei Schlag 0,25) um einen Halbton auf C#4 (61) hochziehen → muss in C-Dur bleiben!
    let von = pr.app().pianoroll().punkt(60, 0.25);
    let nach = pr.app().pianoroll().punkt(61, 0.25);
    pr.ziehen(von, nach);
    let t0 = noten_im_clip(&pr)[0];
    assert!(c_dur.enthaelt(t0), "gezogene Note landete außerhalb C-Dur auf {t0}");

    // Pfeil hoch auf ausgewählter Note (C4=60): springt direkt eine Skalenstufe hoch (auf D4=62, nicht C#4=61!)
    // Erst sicherstellen, dass Note 0 auf 60 liegt und gewählt ist
    pr.klick(pr.app().pianoroll().punkt(t0, 0.25));
    let vor_hoch = noten_im_clip(&pr)[0];
    pr.taste(Key::ArrowUp, Modifiers::NONE);
    let nach_hoch = noten_im_clip(&pr)[0];
    assert!(nach_hoch > vor_hoch && c_dur.enthaelt(nach_hoch), "Pfeil hoch ging von {vor_hoch} auf {nach_hoch}");
    assert_eq!(nach_hoch, c_dur.schritt(vor_hoch, 1));

    // Doppelklick auf leere skalenfremde Zeile (F#4 = 66 bei Schlag 0,5) → neue Note rastet in C-Dur ein
    let anzahl_vorher = noten_im_clip(&pr).len();
    let leer = pr.app().pianoroll().punkt(66, 0.5);
    pr.doppelklick(leer);
    let noten_neu = noten_im_clip(&pr);
    assert_eq!(noten_neu.len(), anzahl_vorher + 1, "neue Note wurde nicht angelegt");
    let neu_ton = *noten_neu.last().unwrap();
    assert!(c_dur.enthaelt(neu_ton), "neu gezeichnete Note auf 66 landete außerhalb C-Dur: {neu_ton}");

    // 3. Eigene Skala für diesen Clip wählen (D-Dorisch), Projekt-Tonart bleibt C-Dur!
    pr.klick_auf("Skala einstellen");
    pr.klick_auf("Clip");
    pr.klick_auf("Grundton D");
    pr.klick_auf("Dorisch");
    // Popup schließen
    pr.taste(Key::Escape, Modifiers::NONE);

    let d_dorisch = Notenskala::neu(2, TonleiterArt::Dorisch);
    assert_eq!(pr.projekt().tonart.as_deref(), Some("C-Dur"), "Projekt-Tonart darf nicht verändert sein");
    assert_eq!(pr.app().pianoroll().aktive_skala(pr.projekt()), Some(d_dorisch));
    // Auswahl aufheben (Klick ins leere Gitter) und alle Noten des Clips in D-Dorisch einpassen
    let leer_gitter = pr.app().pianoroll().punkt(50, 3.5);
    pr.klick(leer_gitter);
    pr.klick_auf("In Skala");
    let in_dorisch = noten_im_clip(&pr);
    assert!(in_dorisch.iter().all(|&t| d_dorisch.enthaelt(t)), "nicht alle Noten in D-Dorisch: {in_dorisch:?}");

    // 4. Eigene Skala für die Spur wählen (F-Moll), Clip-Skala zurücksetzen → Spur-Skala greift!
    pr.klick_auf("Skala einstellen");
    pr.klick_auf("Spur");
    pr.klick_auf("Grundton F");
    pr.klick_auf("Moll");
    pr.klick_auf("Clip");
    pr.klick_auf("Wie Spur");
    pr.taste(Key::Escape, Modifiers::NONE);

    let f_moll = Notenskala::neu(5, TonleiterArt::Moll);
    assert_eq!(pr.projekt().tonart.as_deref(), Some("C-Dur"), "Projekt-Tonart bleibt C-Dur");
    assert_eq!(pr.projekt().spuren[0].skala, Some(f_moll));
    assert_eq!(pr.app().pianoroll().aktive_skala(pr.projekt()), Some(f_moll));

    // 5. Sichern & Neustart: Spur-Skala überlebt im Projektformat
    pr.sichern();
    let wurzel = pr.beenden();
    let pr2 = starten(&wurzel);
    assert_eq!(pr2.projekt().tonart.as_deref(), Some("C-Dur"));
    assert_eq!(pr2.projekt().spuren[0].skala, Some(f_moll));
}
