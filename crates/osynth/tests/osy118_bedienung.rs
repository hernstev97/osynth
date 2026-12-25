//! End-to-End-Bedientests für OSY-118 bis OSY-123 durch die echte App (ohne Audio-Gerät, stumm,
//! ohne fremde Plugin-Dateien).
//!
//! * OSY-118: Alle 9 eigenen Geräte direkt im Geräte-Bereich bedienbar, beim Einfügen kommt der
//!   Geräte-Reiter ohne schwebendes Fenster nach vorn, Popout-Knopf öffnet Detailfenster nur wo
//!   nötig, fremde Plugins bleiben unverändert.
//! * OSY-119: Fester Inspektor links (gewählte Spur + Ziel/Send-Bus), Leiste rechts daneben,
//!   Drag & Drop und durchsuchbares Plugin-Menü am leeren Insert, Taste `B` und Leistenknopf.
//! * OSY-120: Inserts überall (Mixer, Inspektor, Geräte-Bereich): Alt+Klick entfernt mit Undo
//!   (inkl. Zustand), Strg+Klick schaltet um, Rechtsklick „Ersetzen …“, Alt+Ziehen kopiert
//!   oberhalb der Ziehschwelle.
//! * OSY-121: Kürzel `E` (Editor: Pianoroll bei MIDI, Audio-Editor bei Audio), `D` (Geräte), `P`.
//! * OSY-122: Mehrfachauswahl-Loop sowohl über den Loop-Griff als auch über Umschalten (`L`,
//!   Kontextmenü, Inspektor).
//! * OSY-123: `Strg+↑/↓` (±1 Oktave) und `Umschalt+↑/↓` (±1 Halbton) für MIDI- und Audioclips
//!   sowie Noten in der Pianoroll; Pfeiltasten zoomen nicht mehr.
mod pruefhilfe;

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::kittest::Queryable;
use osynth::bearbeiten as b;
use osynth::eigen;
use osynth::geraete;
use osynth::mixer::KanalId;
use osynth::zustand::UntenReiter;
use osynth_modell::*;
use osynth_plugin_host::PluginInfo;
use pruefhilfe::{Pr, STRG, STRG_UMSCHALT, starten_mit};

const ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: false };
const UMSCHALT: Modifiers = Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: false, command: false };
const DP2: egui::Vec2 = vec2(2259.0, 1271.0);

fn rect_von(pr: &mut Pr, label: &str) -> Rect {
    pr.h.step();
    pr.h.query_all_by_label(label)
        .last()
        .map(|n| n.rect())
        .unwrap_or_else(|| panic!("„{label}“ fehlt"))
}

fn klick_mit(pr: &mut Pr, p: Pos2, mods: Modifiers) {
    pr.hin(p);
    pr.h.event(Event::ModifiersChanged(mods));
    pr.maus(p, PointerButton::Primary, true, mods);
    pr.maus(p, PointerButton::Primary, false, mods);
    pr.h.event(Event::ModifiersChanged(Modifiers::NONE));
    pr.schritte(24);
}

fn ziehen_mit(pr: &mut Pr, von: Pos2, nach: Pos2, mods: Modifiers) {
    pr.hin(von);
    pr.h.event(Event::ModifiersChanged(mods));
    pr.maus(von, PointerButton::Primary, true, mods);
    for i in 1..=12 {
        let p = von + (nach - von) * (i as f32 / 12.0);
        pr.h.event(Event::ModifiersChanged(mods));
        pr.hin(p);
    }
    pr.h.event(Event::ModifiersChanged(mods));
    pr.maus(nach, PointerButton::Primary, false, mods);
    pr.h.event(Event::ModifiersChanged(Modifiers::NONE));
    pr.schritte(16);
}

fn fake_audio_clip(name: &str, position: f64, laenge: f64) -> Clip {
    let sample = SampleVerweis { datei: format!("{name}.wav"), inhalt: Inhalt::von_bytes(name.as_bytes()), bytes: 1024 };
    Clip {
        id: neue_id("c"),
        name: name.into(),
        position,
        laenge,
        farbe: None,
        stumm: false,
        inhalt: ClipInhalt::Audio(AudioClip::neu(sample)),
        schleife: None,
    }
}

fn fake_midi_clip(name: &str, position: f64, laenge: f64, noten: &[(u8, f64, f64)]) -> Clip {
    Clip {
        id: neue_id("c"),
        name: name.into(),
        position,
        laenge,
        farbe: None,
        stumm: false,
        inhalt: ClipInhalt::Midi(MidiClip {
            noten: noten.iter().map(|&(t, s, l)| Note { tonhoehe: t, start: s, laenge: l, anschlag: 100, kanal: 0, stumm: false }).collect(),
            regler: Vec::new(),
            skala: None,
        }),
        schleife: None,
    }
}

/// OSY-118: Alle 9 eigenen Geräte erscheinen beim Einfügen zuerst im Geräte-Bereich (Geräte-Reiter
/// kommt nach vorn, kein schwebendes Fenster), sind direkt inline bedienbar, Popout existiert nur
/// für Geräte mit Detailfenster (EQ, Kompressor, Limiter, Multiband, Sampler) und fremde Plugins
/// bleiben unverändert.
#[test]
fn osy118_alle_neun_eigenen_geraete_im_geraete_bereich_und_popout() {
    pruefhilfe::sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten_mit(tmp.path(), DP2);

    let (audio_id, midi_id) = {
        let p = &mut pr.h.state_mut().sitzung_mut().projekt;
        p.spuren.clear();
        let a = p.spur_hinzufuegen("Audio 1", SpurArt::Audio).id.clone();
        let m = p.spur_hinzufuegen("MIDI 1", SpurArt::Midi).id.clone();
        (a, m)
    };
    let fremd = PluginInfo {
        name: "Fremd Hall".into(),
        hersteller: "Test".into(),
        format: PluginFormat::Clap,
        pfad: "/nicht/vorhanden/hall.clap".into(),
        plugin_id: "test.fremd.hall".into(),
        instrument: false,
        yabridge: false,
    };
    geraete::plugin_liste_setzen(&pr.h.ctx, vec![fremd]);
    pr.schritte(6);

    // Alle 9 eigenen Geräte prüfen
    let faelle: &[(EigenArt, bool, bool, &str)] = &[
        (EigenArt::KanalEq, false, true, "Kanal-EQ Kurve"),
        (EigenArt::Kompressor, false, true, "Kette Schwelle"),
        (EigenArt::Werkzeug, false, false, "Mono"),
        (EigenArt::Limiter, false, true, "Kette Verstärkung"),
        (EigenArt::Multiband, false, true, "Kette Band hinzufügen"),
        (EigenArt::Sampler, true, true, "Kette Filter"),
        (EigenArt::Clipper, false, false, "Clipper Verlauf"),
        (EigenArt::Transient, false, false, "Transient-Shaper Verlauf"),
        (EigenArt::AufAb, false, false, "Tiefe"),
    ];

    for &(art, ist_midi, erwartet_popout, inline_label) in faelle {
        let name = art.name();
        let spur_id = if ist_midi { &midi_id } else { &audio_id };
        let spur_name = if ist_midi { "MIDI 1" } else { "Audio 1" };
        pr.h.state_mut().einstellen(|p, auswahl, reiter| {
            p.spur_mut(spur_id).unwrap().kanal.geraete.clear();
            if ist_midi {
                // Drum-Kit abschalten, damit die MIDI-Spur ein Instrument aufnehmen kann
                p.spur_mut(spur_id).unwrap().drumkit = None;
            }
            KanalId::Spur(spur_id.clone()).auswaehlen(auswahl);
            *reiter = UntenReiter::Mixer;
        });
        pr.schritte(4);

        // Über leeren Insert im Inspektor einfügen
        pr.klick_auf(&format!("Inspektor Insert hinzufügen ({spur_name})"));
        pr.schritte(4);
        pr.klick_auf(name);
        pr.schritte(6);

        let g = pr.projekt().spur(spur_id).unwrap().kanal.geraete.first().expect("Gerät eingefügt").clone();
        assert_eq!(g.eigen_art(), Some(art), "{name}: falsche EigenArt");
        assert_eq!(pr.app().unten_reiter(), UntenReiter::Geraete, "{name}: Geräte-Reiter kam nicht nach vorn");
        assert!(pr.app().unten_offen(), "{name}: unterer Bereich ist nicht offen");
        assert!(!eigen::ist_offen(&pr.h.ctx, &g.id), "{name}: beim Einfügen darf kein schwebendes Fenster aufgehen");

        // Direkte Inline-Bedienung im Geräte-Bereich vorhanden
        assert!(pr.gibt_es(inline_label), "{name}: Inline-Element „{inline_label}“ fehlt im Geräte-Bereich");

        // Beispielhaft direkte Inline-Interaktion prüfen
        match art {
            EigenArt::KanalEq => {
                pr.klick_auf("Kette Band hinzufügen");
                pr.schritte(3);
                if let Some(EigenGeraet::KanalEq(e)) = &pr.projekt().spur(spur_id).unwrap().kanal.geraete[0].eigen {
                    assert_eq!(e.baender.len(), 1, "Kanal-EQ Inline '+ Band' legt kein Band an");
                }
            }
            EigenArt::Werkzeug => {
                pr.klick_auf("Mono");
                pr.schritte(3);
                if let Some(EigenGeraet::Werkzeug(w)) = &pr.projekt().spur(spur_id).unwrap().kanal.geraete[0].eigen {
                    assert!(w.mono, "Werkzeug Inline 'Mono' schaltet nicht um");
                }
            }
            EigenArt::Kompressor => {
                pr.klick_auf("Kette Limiter");
                pr.schritte(3);
                if let Some(EigenGeraet::Kompressor(k)) = &pr.projekt().spur(spur_id).unwrap().kanal.geraete[0].eigen {
                    assert!(k.limiter, "Kompressor Inline 'Limiter' schaltet nicht um");
                }
            }
            EigenArt::Limiter => {
                let vorher = match &pr.projekt().spur(spur_id).unwrap().kanal.geraete[0].eigen {
                    Some(EigenGeraet::Limiter(l)) => l.true_peak,
                    _ => unreachable!(),
                };
                pr.klick_auf("Kette True Peak");
                pr.schritte(3);
                if let Some(EigenGeraet::Limiter(l)) = &pr.projekt().spur(spur_id).unwrap().kanal.geraete[0].eigen {
                    assert_ne!(l.true_peak, vorher, "Limiter Inline 'TP' schaltet nicht um");
                }
            }
            EigenArt::Multiband => {
                let n0 = match &pr.projekt().spur(spur_id).unwrap().kanal.geraete[0].eigen {
                    Some(EigenGeraet::Multiband(m)) => m.baender.len(),
                    _ => unreachable!(),
                };
                pr.klick_auf("Kette Band hinzufügen");
                pr.schritte(3);
                if let Some(EigenGeraet::Multiband(m)) = &pr.projekt().spur(spur_id).unwrap().kanal.geraete[0].eigen {
                    assert_eq!(m.baender.len(), n0 + 1, "Multiband Inline '+ Band' legt kein Band an");
                }
            }
            _ => {}
        }

        // Popout-Knopf nur dort, wo eine ausführliche Ansicht nötig ist
        let popout_label = format!("Fenster öffnen: {}", g.name);
        if erwartet_popout {
            assert!(pr.gibt_es(&popout_label), "{name}: Popout-Knopf fehlt");
            pr.klick_auf(&popout_label);
            pr.schritte(4);
            assert!(eigen::ist_offen(&pr.h.ctx, &g.id), "{name}: Popout öffnet kein Fenster");
            eigen::schliessen(&pr.h.ctx, &g.id);
            pr.schritte(3);
        } else {
            assert!(!pr.gibt_es(&popout_label), "{name}: voll-inline Gerät braucht keinen Popout-Knopf");
        }
    }

    // Fremdes Plugin bleibt unverändert: wechselt beim Einfügen im Mixer nicht in den Geräte-Reiter
    pr.h.state_mut().einstellen(|p, auswahl, reiter| {
        p.spur_mut(&audio_id).unwrap().kanal.geraete.clear();
        KanalId::Spur(audio_id.clone()).auswaehlen(auswahl);
        *reiter = UntenReiter::Mixer;
    });
    pr.schritte(4);
    pr.klick_auf("Insert hinzufügen (Audio 1)");
    pr.schritte(4);
    pr.h.event(Event::Text("Fremd".into()));
    pr.schritte(4);
    pr.klick_auf("Fremd Hall");
    pr.schritte(6);
    assert_eq!(pr.projekt().spur(&audio_id).unwrap().kanal.geraete.len(), 1);
    assert!(pr.projekt().spur(&audio_id).unwrap().kanal.geraete[0].eigen.is_none());
    assert_eq!(pr.app().unten_reiter(), UntenReiter::Mixer, "Fremdes Plugin darf nicht ungefragt auf Geräte umschalten");
}

/// OSY-119: Fester Inspektor links (gewählte Spur + Ziel bzw. Send-Bus), Leiste öffnet rechts
/// daneben, Ziehen aus der Plugins-Leiste in Inspektor-Inserts, Klick auf leeren Insert öffnet
/// durchsuchbares Plugin-Menü, Taste `B` und Leisten-Knopf schalten den Inspektor ein und aus.
#[test]
fn osy119_inspektor_zwei_kanalzuege_send_leiste_rechts_dnd_und_taste_b() {
    pruefhilfe::sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten_mit(tmp.path(), DP2);

    let (bass_id, grp_id, hall_id) = {
        let p = &mut pr.h.state_mut().sitzung_mut().projekt;
        p.spuren.clear();
        let bass = p.spur_hinzufuegen("Bass", SpurArt::Audio).id.clone();
        let grp = p.bus_hinzufuegen("Drums Bus").id.clone();
        let hall = p.bus_hinzufuegen("Hall").id.clone();
        p.busse.iter_mut().find(|b| b.id == hall).unwrap().ist_return = true;
        (bass, grp, hall)
    };
    pr.h.state_mut().einstellen(|_, auswahl, reiter| {
        KanalId::Spur(bass_id.clone()).auswaehlen(auswahl);
        *reiter = UntenReiter::Mixer;
    });
    pr.schritte(6);

    // 1. Inspektor ist standardmäßig links offen und zeigt Bass + Master
    assert!(pr.app().inspektor().offen);
    let r_bass = rect_von(&mut pr, "Inspektor Fader Bass");
    let r_master = rect_von(&mut pr, "Inspektor Fader Master");
    assert!(r_bass.left() < r_master.left(), "Gewählte Spur muss links vom Ziel stehen");

    // 2. Ausgang von Bass auf Gruppen-Bus umstellen → rechts erscheint Drums Bus
    pr.h.state_mut().einstellen(|p, _, _| {
        p.spur_mut(&bass_id).unwrap().kanal.ausgang = Ausgang::Bus(grp_id.clone());
    });
    pr.schritte(4);
    let r_grp = rect_von(&mut pr, "Inspektor Fader Drums Bus");
    assert!(r_bass.left() < r_grp.left());

    // 3. Klick auf Send „Hall“ im linken Kanalzug → rechts erscheint der Send-Bus „Hall“
    pr.klick_auf("Inspektor Send Bass: Hall");
    pr.schritte(4);
    assert!(pr.gibt_es("Inspektor Fader Hall"), "Klick auf Send zeigt den Send-Bus nicht rechts");
    assert!(pr.gibt_es("Inspektor Ausgang zeigen"), "Zurück-Knopf zum Ausgang fehlt");
    // Klick auf Zurück-Knopf stellt den Ausgangs-Bus wieder her
    pr.klick_auf("Inspektor Ausgang zeigen");
    pr.schritte(4);
    assert!(pr.gibt_es("Inspektor Fader Drums Bus"));

    // 4. Plugins-Leiste öffnet rechts neben dem Inspektor
    pr.klick_auf("Plugins");
    pr.schritte(8);
    let r_clipper_liste = rect_von(&mut pr, "Clipper");
    let r_grp = rect_von(&mut pr, "Inspektor Fader Drums Bus");
    assert!(
        r_clipper_liste.left() >= r_grp.right(),
        "Leiste muss rechts neben dem Inspektor öffnen: Liste links {} < Inspektor rechts {}",
        r_clipper_liste.left(),
        r_grp.right()
    );

    // 5. Plugin aus der Leiste direkt in den Inspektor-Insert ziehen
    let r_slot = rect_von(&mut pr, "Inspektor Insert hinzufügen (Bass)");
    ziehen_mit(&mut pr, r_clipper_liste.center(), r_slot.center(), Modifiers::NONE);
    assert_eq!(pr.projekt().spur(&bass_id).unwrap().kanal.geraete.len(), 1, "Ziehen in Inspektor-Insert fügt nicht ein");
    assert_eq!(pr.projekt().spur(&bass_id).unwrap().kanal.geraete[0].eigen_art(), Some(EigenArt::Clipper));

    // 6. Leiste schließen und Klick auf leeren Insert im Inspektor öffnet durchsuchbare Plugin-Liste am Platz
    pr.klick_auf("Plugins");
    pr.schritte(6);
    pr.klick_auf("Inspektor Insert hinzufügen (Bass)");
    pr.schritte(4);
    pr.h.event(Event::Text("Transient".into()));
    pr.schritte(4);
    pr.klick_auf("Transient-Shaper");
    pr.schritte(6);
    assert_eq!(pr.projekt().spur(&bass_id).unwrap().kanal.geraete.len(), 2);
    assert_eq!(pr.projekt().spur(&bass_id).unwrap().kanal.geraete[1].eigen_art(), Some(EigenArt::Transient));

    // 7. Taste `B` blendet den Inspektor aus und wieder ein (und `I` bleibt Mithören!)
    pr.taste(Key::B, Modifiers::NONE);
    pr.schritte(4);
    assert!(!pr.app().inspektor().offen, "B blendet Inspektor nicht aus");
    assert!(!pr.gibt_es("Inspektor Fader Bass"));
    pr.taste(Key::B, Modifiers::NONE);
    pr.schritte(4);
    assert!(pr.app().inspektor().offen, "B blendet Inspektor nicht wieder ein");
    assert!(pr.gibt_es("Inspektor Fader Bass"));

    // Auch der Leistenknopf „Inspektor“ schaltet um
    pr.klick_auf("Inspektor");
    pr.schritte(4);
    assert!(!pr.app().inspektor().offen);
    let _ = hall_id;
}

/// OSY-120: Inserts überall (Mixer, Inspektor, Geräte-Bereich):
/// - Strg+Klick schaltet umgangen ein/aus.
/// - Alt+Klick entfernt mit Undo (inkl. geänderter Geräte-Einstellungen).
/// - Rechtsklick „Ersetzen …“ ersetzt das Plugin an derselben Stelle mit Undo.
/// - Alt+Ziehen oberhalb der Ziehschwelle kopiert statt zu entfernen.
#[test]
fn osy120_inserts_ueberall_alt_klick_strg_klick_ersetzen_und_alt_ziehen() {
    pruefhilfe::sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten_mit(tmp.path(), DP2);

    let spur_id = {
        let p = &mut pr.h.state_mut().sitzung_mut().projekt;
        p.spuren.clear();
        let s = p.spur_hinzufuegen("Synth", SpurArt::Audio);
        let eq = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        if let Some(EigenGeraet::KanalEq(e)) = &mut eq.eigen {
            e.ausgang_db = 3.75;
        }
        s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Clipper);
        s.id.clone()
    };
    pr.h.state_mut().einstellen(|_, auswahl, reiter| {
        KanalId::Spur(spur_id.clone()).auswaehlen(auswahl);
        *reiter = UntenReiter::Mixer;
    });
    pr.schritte(6);

    // --- 1. MIXER: Strg+Klick (Umgehen), Alt+Klick (Entfernen + Undo), Rechtsklick Ersetzen + Undo
    let r_mix_eq = rect_von(&mut pr, "Insert Synth: Kanal-EQ");
    klick_mit(&mut pr, r_mix_eq.center(), STRG);
    assert!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete[0].umgangen, "Mixer Strg+Klick schaltet nicht aus");
    klick_mit(&mut pr, r_mix_eq.center(), STRG);
    assert!(!pr.projekt().spur(&spur_id).unwrap().kanal.geraete[0].umgangen, "Mixer Strg+Klick schaltet nicht wieder an");

    klick_mit(&mut pr, r_mix_eq.center(), ALT);
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete.len(), 1, "Mixer Alt+Klick entfernt nicht");
    pr.taste(Key::Z, STRG);
    pr.schritte(4);
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete.len(), 2, "Undo nach Mixer Alt+Klick fehlgeschlagen");
    match &pr.projekt().spur(&spur_id).unwrap().kanal.geraete[0].eigen {
        Some(EigenGeraet::KanalEq(e)) => assert!((e.ausgang_db - 3.75).abs() < 1e-6, "Undo hat EQ-Zustand verloren"),
        other => panic!("unerwartetes Gerät nach Undo: {other:?}"),
    }

    let r_mix_eq = rect_von(&mut pr, "Insert Synth: Kanal-EQ");
    pr.rechtsklick(r_mix_eq.center());
    pr.klick_auf("Ersetzen …");
    pr.schritte(4);
    pr.klick_auf("Limiter");
    pr.schritte(6);
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete.len(), 2, "Ersetzen darf Kette nicht verlängern");
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete[0].eigen_art(), Some(EigenArt::Limiter), "Mixer Ersetzen fehlgeschlagen");
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete[1].eigen_art(), Some(EigenArt::Clipper));
    pr.taste(Key::Z, STRG);
    pr.schritte(4);
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete[0].eigen_art(), Some(EigenArt::KanalEq), "Undo nach Ersetzen fehlgeschlagen");

    // --- 2. INSPEKTOR: Strg+Klick, Alt+Ziehen (kopiert!), Alt+Klick (entfernt + Undo), Rechtsklick Ersetzen
    let r_insp_eq = rect_von(&mut pr, "Inspektor Insert Synth: Kanal-EQ");
    klick_mit(&mut pr, r_insp_eq.center(), STRG);
    assert!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete[0].umgangen, "Inspektor Strg+Klick schaltet nicht aus");
    klick_mit(&mut pr, r_insp_eq.center(), STRG);
    assert!(!pr.projekt().spur(&spur_id).unwrap().kanal.geraete[0].umgangen);

    // Alt+Ziehen oberhalb der Ziehschwelle kopiert statt zu entfernen
    let r_insp_plus = rect_von(&mut pr, "Inspektor Insert hinzufügen (Synth)");
    ziehen_mit(&mut pr, r_insp_eq.center(), r_insp_plus.center(), ALT);
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete.len(), 3, "Inspektor Alt+Ziehen muss kopieren, nicht entfernen");
    pr.taste(Key::Z, STRG);
    pr.schritte(4);
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete.len(), 2);

    // Alt+Klick im Inspektor entfernt und Undo holt zurück
    let r_insp_eq = rect_von(&mut pr, "Inspektor Insert Synth: Kanal-EQ");
    klick_mit(&mut pr, r_insp_eq.center(), ALT);
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete.len(), 1, "Inspektor Alt+Klick entfernt nicht");
    pr.taste(Key::Z, STRG);
    pr.schritte(4);
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete.len(), 2);

    // Rechtsklick „Ersetzen …“ im Inspektor
    let r_insp_clip = rect_von(&mut pr, "Inspektor Insert Synth: Clipper");
    pr.rechtsklick(r_insp_clip.center());
    pr.klick_auf("Ersetzen …");
    pr.schritte(4);
    pr.klick_auf("Überdreht");
    pr.schritte(6);
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete[1].eigen_art(), Some(EigenArt::AufAb), "Inspektor Ersetzen fehlgeschlagen");

    // --- 3. GERÄTE-BEREICH: Strg+Klick, Alt+Ziehen (kopiert), Alt+Klick (entfernt + Undo), Rechtsklick Ersetzen
    pr.h.state_mut().einstellen(|_, _, reiter| *reiter = UntenReiter::Geraete);
    pr.schritte(6);
    let r_kopf_eq = rect_von(&mut pr, "Gerätekopf: Kanal-EQ");
    klick_mit(&mut pr, r_kopf_eq.center(), STRG);
    assert!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete[0].umgangen, "Geräte-Bereich Strg+Klick schaltet nicht aus");
    klick_mit(&mut pr, r_kopf_eq.center(), STRG);
    assert!(!pr.projekt().spur(&spur_id).unwrap().kanal.geraete[0].umgangen);

    // Alt+Ziehen am Gerätekopf kopiert weiterhin
    let r_kopf_aufab = rect_von(&mut pr, "Gerätekopf: Überdreht");
    ziehen_mit(&mut pr, r_kopf_eq.center(), pos2(r_kopf_aufab.right() - 10.0, r_kopf_aufab.center().y), ALT);
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete.len(), 3, "Geräte-Bereich Alt+Ziehen muss kopieren");
    pr.taste(Key::Z, STRG);
    pr.schritte(4);
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete.len(), 2);

    // Alt+Klick am Gerätekopf entfernt mit Undo
    let r_kopf_eq = rect_von(&mut pr, "Gerätekopf: Kanal-EQ");
    klick_mit(&mut pr, r_kopf_eq.center(), ALT);
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete.len(), 1, "Geräte-Bereich Alt+Klick entfernt nicht");
    pr.taste(Key::Z, STRG);
    pr.schritte(4);
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete.len(), 2);

    // Rechtsklick „Ersetzen …“ am Gerätekopf
    let r_kopf_eq = rect_von(&mut pr, "Gerätekopf: Kanal-EQ");
    pr.rechtsklick(r_kopf_eq.center());
    pr.klick_auf("Ersetzen …");
    pr.schritte(4);
    pr.klick_auf("Transient-Shaper");
    pr.schritte(6);
    assert_eq!(pr.projekt().spur(&spur_id).unwrap().kanal.geraete[0].eigen_art(), Some(EigenArt::Transient), "Geräte-Bereich Ersetzen fehlgeschlagen");
}

/// OSY-121: `E` öffnet den passenden Editor (Pianoroll bei MIDI, Audio-Editor bei Audio),
/// `D` öffnet den Geräte-Reiter, `P` bleibt erhalten.
#[test]
fn osy121_kuerzel_e_d_und_p() {
    pruefhilfe::sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten_mit(tmp.path(), DP2);

    let (midi_clip_id, audio_clip_id) = {
        let p = &mut pr.h.state_mut().sitzung_mut().projekt;
        p.spuren.clear();
        let m = p.spur_hinzufuegen("Lead", SpurArt::Midi);
        let mc = fake_midi_clip("Lead Clip", 0.0, 4.0, &[(60, 0.0, 1.0)]);
        let mcid = mc.id.clone();
        m.clips.push(mc);
        let a = p.spur_hinzufuegen("Vocal", SpurArt::Audio);
        let ac = fake_audio_clip("Vocal Clip", 0.0, 4.0);
        let acid = ac.id.clone();
        a.clips.push(ac);
        (mcid, acid)
    };
    pr.h.state_mut().einstellen(|_, auswahl, reiter| {
        auswahl.clips = vec![midi_clip_id.clone()];
        *reiter = UntenReiter::Mixer;
    });
    pr.schritte(4);

    // E bei MIDI-Clip → Pianoroll
    pr.taste(Key::E, Modifiers::NONE);
    pr.schritte(4);
    assert_eq!(pr.app().unten_reiter(), UntenReiter::Editor);
    assert!(pr.app().unten_offen());
    assert_eq!(pr.app().pianoroll().clip.as_deref(), Some(midi_clip_id.as_str()));

    // Auf Audio-Clip wechseln und E drücken → Audio-Editor (wechselt auf Audio-Clip statt zu schließen)
    pr.h.state_mut().einstellen(|_, auswahl, _| {
        auswahl.clips = vec![audio_clip_id.clone()];
    });
    pr.schritte(2);
    pr.taste(Key::E, Modifiers::NONE);
    pr.schritte(4);
    assert_eq!(pr.app().unten_reiter(), UntenReiter::Editor);
    assert!(pr.app().unten_offen());
    assert_eq!(pr.app().pianoroll().clip.as_deref(), Some(audio_clip_id.as_str()));

    // Nochmal E auf demselben Clip schließt den Editor
    pr.taste(Key::E, Modifiers::NONE);
    pr.schritte(4);
    assert!(!pr.app().unten_offen());

    // D öffnet den Geräte-Reiter und schaltet ihn wieder zu
    pr.taste(Key::D, Modifiers::NONE);
    pr.schritte(4);
    assert_eq!(pr.app().unten_reiter(), UntenReiter::Geraete);
    assert!(pr.app().unten_offen());
    pr.taste(Key::D, Modifiers::NONE);
    pr.schritte(4);
    assert!(!pr.app().unten_offen());

    // P öffnet weiter den Editor (Pianoroll)
    pr.h.state_mut().einstellen(|_, auswahl, _| {
        auswahl.clips = vec![midi_clip_id.clone()];
    });
    pr.taste(Key::P, Modifiers::NONE);
    pr.schritte(4);
    assert_eq!(pr.app().unten_reiter(), UntenReiter::Editor);
    assert!(pr.app().unten_offen());
    assert_eq!(pr.app().pianoroll().clip.as_deref(), Some(midi_clip_id.as_str()));
}

/// OSY-122: Sind mehrere Clips markiert, gilt Loop für alle markierten – sowohl beim Umschalten
/// (`L`, Kontextmenü, Inspektor) als auch beim Aufziehen des Loop-Griffs.
#[test]
fn osy122_mehrfachauswahl_loop_griff_und_umschalten() {
    pruefhilfe::sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten_mit(tmp.path(), DP2);

    let (c1_id, c2_id) = {
        let p = &mut pr.h.state_mut().sitzung_mut().projekt;
        p.spuren.clear();
        let s1 = p.spur_hinzufuegen("MIDI", SpurArt::Midi);
        let c1 = fake_midi_clip("M1", 0.0, 4.0, &[(60, 0.0, 1.0)]);
        let id1 = c1.id.clone();
        s1.clips.push(c1);
        let s2 = p.spur_hinzufuegen("Audio", SpurArt::Audio);
        let c2 = fake_audio_clip("A1", 0.0, 4.0);
        let id2 = c2.id.clone();
        s2.clips.push(c2);
        (id1, id2)
    };
    pr.h.state_mut().einstellen(|_, auswahl, _| {
        auswahl.clips = vec![c1_id.clone(), c2_id.clone()];
    });
    pr.schritte(4);

    // 1. Taste L schaltet Loop für alle markierten Clips ein und wieder aus
    pr.taste(Key::L, Modifiers::NONE);
    pr.schritte(4);
    let c1 = b::clip(pr.projekt(), &c1_id).unwrap();
    let c2 = b::clip(pr.projekt(), &c2_id).unwrap();
    assert!(b::clip_geloopt(c1) && b::clip_geloopt(c2), "L muss beide Clips loopen: c1={}, c2={}", c1.laenge, c2.laenge);
    assert!((c1.laenge - 8.0).abs() < 1e-6 && (c2.laenge - 8.0).abs() < 1e-6);

    pr.taste(Key::L, Modifiers::NONE);
    pr.schritte(4);
    let c1 = b::clip(pr.projekt(), &c1_id).unwrap();
    let c2 = b::clip(pr.projekt(), &c2_id).unwrap();
    assert!(!b::clip_geloopt(c1) && !b::clip_geloopt(c2), "L muss Loop bei beiden Clips aufheben");

    // 2. Inspektor-Knopf „Loop“ schaltet alle markierten Clips
    pr.klick_auf("Inspektor Clip Loop");
    pr.schritte(4);
    assert!(b::clip_geloopt(b::clip(pr.projekt(), &c1_id).unwrap()));
    assert!(b::clip_geloopt(b::clip(pr.projekt(), &c2_id).unwrap()));
    pr.klick_auf("Inspektor Clip Loop");
    pr.schritte(4);
    assert!(!b::clip_geloopt(b::clip(pr.projekt(), &c1_id).unwrap()));
    assert!(!b::clip_geloopt(b::clip(pr.projekt(), &c2_id).unwrap()));

    // 3. Rechtsklick → „Loop“ im Clip-Kontextmenü gilt für alle markierten Clips
    let mitte1 = pr.in_spur(0, 2.0);
    pr.rechtsklick(mitte1);
    pr.klick_auf("Loop");
    pr.schritte(4);
    assert!(b::clip_geloopt(b::clip(pr.projekt(), &c1_id).unwrap()));
    assert!(b::clip_geloopt(b::clip(pr.projekt(), &c2_id).unwrap()));
    pr.taste(Key::L, Modifiers::NONE);
    pr.schritte(4);

    // 4. Loop-Griff an einem Clip ziehen (oben rechts im Clip): zieht beide Clips auf!
    let spur0 = pr.app().arrangement().spur_lage(0).expect("Spur 0");
    let x_ende = pr.app().arrangement().x_von(4.0);
    let griff = pos2(x_ende - 4.0, spur0.top() + 8.0);
    let ziel = pos2(pr.app().arrangement().x_von(8.0), spur0.top() + 8.0);
    pr.ziehen(griff, ziel);
    let c1 = b::clip(pr.projekt(), &c1_id).unwrap();
    let c2 = b::clip(pr.projekt(), &c2_id).unwrap();
    assert!(c1.laenge > 7.5 && b::clip_geloopt(c1), "Clip 1 nicht geloopt gezogen: {}", c1.laenge);
    assert!(c2.laenge > 7.5 && b::clip_geloopt(c2), "Clip 2 muss beim Loop-Ziehen mitziehen: {}", c2.laenge);
    // Ein Undo nimmt beide zurück
    pr.taste(Key::Z, STRG);
    pr.schritte(4);
    assert!(!b::clip_geloopt(b::clip(pr.projekt(), &c1_id).unwrap()));
    assert!(!b::clip_geloopt(b::clip(pr.projekt(), &c2_id).unwrap()));
}

/// OSY-123: `Strg+↑/↓` verschiebt gewählte Clips um eine Oktave, `Umschalt+↑/↓` um einen Halbton
/// (MIDI-Noten + Audio-Tonhöhe), ebenso in der Pianoroll; Pfeiltasten zoomen nicht mehr.
#[test]
fn osy123_transponieren_pfeiltasten_midi_audio_und_pianoroll() {
    pruefhilfe::sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten_mit(tmp.path(), DP2);

    let (midi_id, audio_id) = {
        let p = &mut pr.h.state_mut().sitzung_mut().projekt;
        p.spuren.clear();
        let s1 = p.spur_hinzufuegen("MIDI", SpurArt::Midi);
        let c1 = fake_midi_clip("Lead", 0.0, 4.0, &[(60, 0.0, 1.0), (64, 1.0, 1.0)]);
        let id1 = c1.id.clone();
        s1.clips.push(c1);
        let s2 = p.spur_hinzufuegen("Audio", SpurArt::Audio);
        let c2 = fake_audio_clip("Loop", 0.0, 4.0);
        let id2 = c2.id.clone();
        s2.clips.push(c2);
        (id1, id2)
    };
    pr.h.state_mut().einstellen(|_, auswahl, _| {
        auswahl.clips = vec![midi_id.clone(), audio_id.clone()];
    });
    pr.schritte(4);

    let v0 = pr.app().arrangement().v_zoom;
    let px0 = pr.app().arrangement().achse.px_pro_schlag;

    let midi_noten = |p: &Projekt| -> Vec<u8> {
        match &b::clip(p, &midi_id).unwrap().inhalt {
            ClipInhalt::Midi(m) => m.noten.iter().map(|n| n.tonhoehe).collect(),
            _ => unreachable!(),
        }
    };
    let audio_ht = |p: &Projekt| -> f64 {
        match &b::clip(p, &audio_id).unwrap().inhalt {
            ClipInhalt::Audio(a) => a.halbtoene,
            _ => unreachable!(),
        }
    };

    // Umschalt+↑: +1 Halbton
    pr.taste(Key::ArrowUp, UMSCHALT);
    assert_eq!(midi_noten(pr.projekt()), vec![61, 65]);
    assert!((audio_ht(pr.projekt()) - 1.0).abs() < 1e-9);

    // Strg+↑: +1 Oktave
    pr.taste(Key::ArrowUp, STRG);
    assert_eq!(midi_noten(pr.projekt()), vec![73, 77]);
    assert!((audio_ht(pr.projekt()) - 13.0).abs() < 1e-9);

    // Strg+↓: -1 Oktave
    pr.taste(Key::ArrowDown, STRG);
    assert_eq!(midi_noten(pr.projekt()), vec![61, 65]);
    assert!((audio_ht(pr.projekt()) - 1.0).abs() < 1e-9);

    // Umschalt+↓: -1 Halbton
    pr.taste(Key::ArrowDown, UMSCHALT);
    assert_eq!(midi_noten(pr.projekt()), vec![60, 64]);
    assert!(audio_ht(pr.projekt()).abs() < 1e-9);

    // Strg+←/→ zoomt ebenfalls nicht mehr
    pr.taste(Key::ArrowLeft, STRG);
    pr.taste(Key::ArrowRight, STRG);
    assert_eq!(pr.app().arrangement().v_zoom, v0, "Pfeiltasten dürfen senkrecht nicht zoomen");
    assert_eq!(pr.app().arrangement().achse.px_pro_schlag, px0, "Pfeiltasten dürfen waagerecht nicht zoomen");

    // Undo / Redo
    pr.taste(Key::Z, STRG);
    assert_eq!(midi_noten(pr.projekt()), vec![61, 65]);
    pr.taste(Key::Z, STRG_UMSCHALT);
    assert_eq!(midi_noten(pr.projekt()), vec![60, 64]);

    // In der Pianoroll: Umschalt+↑/↓ = ±1 Halbton, Strg+↑/↓ = ±1 Oktave
    pr.h.state_mut().einstellen(|_, auswahl, _| {
        auswahl.clips = vec![midi_id.clone()];
    });
    pr.taste(Key::E, Modifiers::NONE);
    pr.schritte(4);
    let g = pr.app().pianoroll().gitter();
    pr.klick(g.center());
    pr.taste(Key::A, STRG); // alle Noten im Clip wählen
    let zh0 = pr.app().pianoroll().zeile_h;
    pr.taste(Key::ArrowUp, UMSCHALT);
    assert_eq!(midi_noten(pr.projekt()), vec![61, 65]);
    pr.taste(Key::ArrowUp, STRG);
    assert_eq!(midi_noten(pr.projekt()), vec![73, 77]);
    pr.taste(Key::ArrowDown, STRG);
    assert_eq!(midi_noten(pr.projekt()), vec![61, 65]);
    pr.taste(Key::ArrowDown, UMSCHALT);
    assert_eq!(midi_noten(pr.projekt()), vec![60, 64]);
    assert_eq!(pr.app().pianoroll().zeile_h, zh0, "Strg+↑/↓ darf in der Pianoroll nicht zoomen");
}
