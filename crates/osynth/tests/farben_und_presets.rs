//! OSY-48 (Clip-Farben: Kontextmenü, Mehrfachauswahl, „Wie Spur“, Editor-Farbpunkt, Undo, Neustart)
//! und OSY-41 (Geräte-Presets und komplette Geräte-Ketten sichern, laden, anhängen, löschen, Undo).
//! Echte App, Engine ohne Audio-Gerät, nie hörbar.
mod hilfe;
use eframe::egui::{Event, Key, Modifiers};
use hilfe::{STRG, app};
use osynth_modell::{ClipInhalt, EigenArt, EigenGeraet, MidiClip, Note};

fn temp_preset_dir(tag: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("osynth-test-presets-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn osy48_clip_farben_kontext_mehrfach_editor_undo_neustart() {
    let mut a = app();
    a.spur("MIDI-Spur");
    {
        let s = &mut a.h.state_mut().sitzung_mut().projekt.spuren[0];
        s.farbe = 0; // Rot
        let noten = vec![Note { tonhoehe: 60, start: 0.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false }];
        s.clip_hinzufuegen("Clip A", 0.0, 4.0, ClipInhalt::Midi(MidiClip { noten: noten.clone(), ..Default::default() }));
        s.clip_hinzufuegen("Clip B", 4.0, 4.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
    }
    a.schritte(3);
    assert_eq!(a.app().projekt().spuren[0].clips[0].farbe, None);
    assert_eq!(a.app().projekt().spuren[0].clips[1].farbe, None);

    // Rechtsklick auf Clip A → Farbe Blau (Index 3)
    let p_a = a.in_spur(0, 2.0);
    a.rechtsklick(p_a);
    a.klick_auf("Farbe Blau");
    assert_eq!(a.app().projekt().spuren[0].clips[0].farbe, Some(3), "Clip A bekommt eigene Farbe Blau");
    assert_eq!(a.app().projekt().spuren[0].clips[1].farbe, None, "Clip B bleibt bei Spurfarbe");

    // Rückgängig und Wiederholen
    a.taste(Key::Z, STRG);
    assert_eq!(a.app().projekt().spuren[0].clips[0].farbe, None, "Strg+Z setzt Clip-Farbe zurück");
    a.taste(Key::Z, Modifiers { ctrl: true, shift: true, ..Modifiers::NONE });
    assert_eq!(a.app().projekt().spuren[0].clips[0].farbe, Some(3), "Strg+Umschalt+Z stellt Clip-Farbe wieder her");

    // Beide Clips auswählen (Strg+A) → Rechtsklick → Farbe Grün (Index 6) färbt beide
    a.taste(Key::A, STRG);
    a.rechtsklick(p_a);
    a.klick_auf("Farbe Grün");
    assert_eq!(a.app().projekt().spuren[0].clips[0].farbe, Some(6));
    assert_eq!(a.app().projekt().spuren[0].clips[1].farbe, Some(6));

    // „Wie Spur“ setzt beide zurück auf None
    a.rechtsklick(p_a);
    a.klick_auf("Wie Spur");
    assert_eq!(a.app().projekt().spuren[0].clips[0].farbe, None);
    assert_eq!(a.app().projekt().spuren[0].clips[1].farbe, None);

    // Über den Editor-Farbpunkt färben (Clip A im Editor öffnen)
    a.rechtsklick(p_a);
    a.klick_auf("Im Editor öffnen");
    a.klick_auf("Clip-Farbe");
    a.klick_auf("Farbe Rosa");
    assert_eq!(a.app().projekt().spuren[0].clips[0].farbe, Some(5));

    // Sichern und Neu-Öffnen erhält die Clip-Farbe
    let tmp = tempfile::tempdir().unwrap();
    let ziel = tmp.path().join("projekt");
    let mut s2 = osynth::sitzung::Sitzung::neu(&ziel, "Farbtest").unwrap();
    s2.projekt = a.app().projekt().clone();
    s2.speichern(Some("mit clip-farbe")).unwrap();
    drop(s2);
    let geladen = osynth::sitzung::Sitzung::oeffnen(&ziel).unwrap();
    assert_eq!(geladen.projekt.spuren[0].clips[0].farbe, Some(5));
    assert_eq!(geladen.projekt.spuren[0].clips[1].farbe, None);
}

#[test]
fn osy41_presets_und_geraete_ketten_sichern_laden_undo() {
    let preset_dir = temp_preset_dir("app");
    osynth::presets::ordner_vorgeben(Some(preset_dir.clone()));

    let mut a = app();
    a.spur("Audiospur");
    a.spur("Audiospur");
    // Auf Spur 0 Kanal-EQ + Kompressor mit eigenen Werten anlegen
    let eq_id = {
        let s = &mut a.h.state_mut().sitzung_mut().projekt.spuren[0];
        let eq = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        if let Some(EigenGeraet::KanalEq(e)) = &mut eq.eigen {
            e.ausgang_db = -4.5;
        }
        let eq_id = eq.id.clone();
        let komp = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
        if let Some(EigenGeraet::Kompressor(k)) = &mut komp.eigen {
            k.schwelle_db = -22.0;
        }
        eq_id
    };
    a.schritte(3);

    // 1) Einzel-Preset im Fensterkopf des Kanal-EQ sichern, zurücksetzen, wieder laden
    osynth::eigen::oeffnen(&a.h.ctx, &eq_id);
    a.schritte(3);
    a.klick_auf("Preset: Standard");
    a.klick_auf("Preset-Name");
    a.h.event(Event::Text("Warm EQ".into()));
    a.schritte(2);
    a.klick_auf("Sichern");
    a.schritte(2);

    // Auf Werkseinstellung zurücksetzen
    a.klick_auf("Preset: Warm EQ");
    a.klick_auf("Standard (Werkseinstellung)");
    a.schritte(2);
    let eq_wert_standard = match a.app().projekt().spuren[0].kanal.geraete[0].eigen.as_ref().unwrap() {
        EigenGeraet::KanalEq(e) => e.ausgang_db,
        _ => unreachable!(),
    };
    assert_eq!(eq_wert_standard, 0.0);

    // Gesichertes Preset wieder laden
    a.klick_auf("Preset: Standard");
    a.klick_auf("Preset laden: Warm EQ");
    a.schritte(2);
    let eq_wert_geladen = match a.app().projekt().spuren[0].kanal.geraete[0].eigen.as_ref().unwrap() {
        EigenGeraet::KanalEq(e) => e.ausgang_db,
        _ => unreachable!(),
    };
    assert_eq!(eq_wert_geladen, -4.5, "EQ-Preset wurde exakt wiederhergestellt");
    osynth::eigen::schliessen(&a.h.ctx, &eq_id);
    a.schritte(2);

    // 2) Ganze Geräte-Kette von Spur 0 sichern und auf Spur 1 laden
    let kopf0 = a.app().arrangement().kopf_lage(0).unwrap().center();
    a.klick(kopf0);
    a.klick_auf("Geräte");
    a.klick_auf("Geräte-Ketten");
    a.klick_auf("Ketten-Name");
    a.h.event(Event::Text("Vocal Strip".into()));
    a.schritte(2);
    a.klick_auf("Sichern");
    a.schritte(3);

    // Spur 1 wählen (hat 0 Geräte) und Kette laden
    let kopf1 = a.app().arrangement().kopf_lage(1).unwrap().center();
    a.klick(kopf1);
    assert_eq!(a.app().projekt().spuren[1].kanal.geraete.len(), 0);
    a.klick_auf("Geräte-Ketten");
    a.klick_auf("Kette laden: Vocal Strip");
    a.schritte(3);

    let g1 = &a.app().projekt().spuren[1].kanal.geraete;
    assert_eq!(g1.len(), 2, "Spur 1 hat jetzt beide Geräte der Kette");
    assert_ne!(g1[0].id, eq_id, "neue Instanz-ID auf Spur 1");
    assert!(matches!(&g1[0].eigen, Some(EigenGeraet::KanalEq(e)) if (e.ausgang_db - -4.5).abs() < 1e-9));
    assert!(matches!(&g1[1].eigen, Some(EigenGeraet::Kompressor(k)) if (k.schwelle_db - -22.0).abs() < 1e-9));

    // Strg+Z macht das Laden der Kette rückgängig
    a.taste(Key::Z, STRG);
    assert_eq!(a.app().projekt().spuren[1].kanal.geraete.len(), 0);

    osynth::presets::ordner_vorgeben(None);
    let _ = std::fs::remove_dir_all(&preset_dir);
}
