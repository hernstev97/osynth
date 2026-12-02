//! OSY-95 (mehr Insert-Plätze, Mausrad-Scrollen, Faderweg auf DP-2 & HDMI-A-1) und
//! OSY-96 (Plugin-Reihenfolge per Drag & Drop, Kanalwechsel, Drum-Kit-Zeilen, Alt+Kopie inkl.
//! laufendem Fremd-Plugin-Zustand, Undo/Redo) mit der echten App über `pruefhilfe`.
mod pruefhilfe;

use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use osynth::mixer;
use osynth_engine::{Befehl, PluginZustand};
use osynth_modell::*;
use pruefhilfe::{Pr, STRG, STRG_UMSCHALT, starten_mit};
use std::time::{Duration, Instant};

const ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: false };
const DP2: eframe::egui::Vec2 = vec2(2259.0, 1271.0);
const HDMI: eframe::egui::Vec2 = vec2(1920.0, 1080.0);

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
    pr.schritte(12);
}

fn rect_von(pr: &mut Pr, label: &str) -> eframe::egui::Rect {
    pr.h.step();
    pr.h.query_all_by_label(label)
        .last()
        .map(|n| n.rect())
        .unwrap_or_else(|| panic!("„{label}“ fehlt"))
}

fn dummy_sample() -> SampleVerweis {
    SampleVerweis { datei: "k.wav".into(), inhalt: Inhalt::von_bytes(b"k"), bytes: 1 }
}

/// OSY-95 auf DP-2 (2259 × 1271) und HDMI-A-1 (1920 × 1080):
/// - Keine feste Obergrenze, kein „+N weitere“, immer ein leerer „+“-Platz unter dem letzten Gerät.
/// - Mausrad scrollt den Insert-Bereich; dezente Pfeile oben/unten erscheinen und funktionieren.
/// - Fader behält seinen vollen Weg (gleich hoch mit 0 und mit 7 Geräten).
/// - Master und aufgeklappte Drum-Kit-Zeile verhalten sich genauso.
#[test]
fn osy95_unbegrenzte_inserts_scrollen_und_faderweg_dp2_und_hdmi() {
    for (name, groesse, min_fader_h, erwartete_sichtbar) in [
        ("DP-2", DP2, 110.0f32, 4usize),
        ("HDMI-A-1", HDMI, 80.0f32, 2usize),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let mut pr = starten_mit(tmp.path(), groesse);

        // Zwei Spuren + Drum-Kit mit Kick-Zeile; Audio 1 leer, um Fader-Referenzhöhe zu messen
        let (a1_id, drums_id, kick_id) = {
            let p = &mut pr.h.state_mut().sitzung_mut().projekt;
            p.spuren.clear();
            let a1 = p.spur_hinzufuegen("Audio 1", SpurArt::Audio).id.clone();
            let _a2 = p.spur_hinzufuegen("Audio 2", SpurArt::Audio).id.clone();
            let d = p.spur_hinzufuegen("Drums", SpurArt::Midi);
            let kit = d.drumkit_mut().unwrap();
            kit.aufgeklappt = true;
            kit.klang_hinzufuegen("Kick", dummy_sample());
            let kid = kit.klaenge[0].id.clone();
            let did = d.id.clone();
            (a1, did, kid)
        };
        pr.schritte(4);

        let fader_leer_h = rect_von(&mut pr, "Fader Audio 1").height();
        assert!(
            fader_leer_h >= min_fader_h,
            "{name}: Fader-Höhe zu klein ({fader_leer_h:.1} < {min_fader_h})"
        );
        assert!(pr.gibt_es("Insert hinzufügen (Audio 1)"), "{name}: leerer +-Platz fehlt");

        // 6 Geräte auf Audio 1, 5 Geräte auf Master, 5 Geräte auf Kick-Zeile
        pr.h.state_mut().einstellen(|p, _, _| {
            let arten = [
                EigenArt::KanalEq,
                EigenArt::Kompressor,
                EigenArt::Limiter,
                EigenArt::Werkzeug,
                EigenArt::KanalEq,
                EigenArt::Kompressor,
            ];
            for (i, &art) in arten.iter().enumerate() {
                let g = p.spur_mut(&a1_id).unwrap().kanal.eigenes_geraet_hinzufuegen(art);
                g.name = format!("Slot {}", i + 1);
            }
            for i in 0..5 {
                let g = p.master.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
                g.name = format!("Master FX {}", i + 1);
                let kg = p.kit_klang_mut(&drums_id, &kick_id).unwrap().kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
                kg.name = format!("Kick FX {}", i + 1);
            }
        });
        pr.schritte(4);

        // Fader behält exakt denselben Weg!
        let fader_voll_h = rect_von(&mut pr, "Fader Audio 1").height();
        assert!(
            (fader_voll_h - fader_leer_h).abs() < 0.5,
            "{name}: Fader hat Weg verloren ({fader_leer_h:.1} -> {fader_voll_h:.1})"
        );
        // Kein „+N weitere“-Überlauf
        assert!(!pr.gibt_es("+3 weitere") && !pr.gibt_es("+4 weitere") && !pr.gibt_es("+5 weitere"));
        assert_eq!(mixer::insert_scroll_versatz(&pr.h.ctx, &a1_id), 0);
        assert!(!pr.gibt_es("Weitere Inserts oben (Audio 1)"), "{name}: oben sollte noch kein Pfeil stehen");
        assert!(pr.gibt_es("Weitere Inserts unten (Audio 1)"), "{name}: unten fehlt der Hinweis-Pfeil");
        assert!(pr.gibt_es("Weitere Inserts unten (Master)"), "{name}: Master braucht Hinweis-Pfeil unten");
        assert!(pr.gibt_es("Weitere Inserts unten (Kick)"), "{name}: Drum-Kit-Zeile braucht Hinweis-Pfeil unten");

        // Per Mausrad nach unten bis zum leeren „+“-Platz unter Slot 6 scrollen
        let ziel_max = (6 + 1) - erwartete_sichtbar;
        let slot1 = rect_von(&mut pr, "Insert Audio 1: Slot 1").center();
        for _ in 0..ziel_max {
            pr.mausrad(slot1, -1.0, Modifiers::NONE);
        }
        assert_eq!(
            mixer::insert_scroll_versatz(&pr.h.ctx, &a1_id),
            ziel_max,
            "{name}: Mausrad scrollt Inserts nicht bis ganz nach unten"
        );
        assert!(pr.gibt_es("Weitere Inserts oben (Audio 1)"), "{name}: oben fehlt der Hinweis-Pfeil nach dem Scrollen");
        assert!(!pr.gibt_es("Weitere Inserts unten (Audio 1)"), "{name}: unten darf am Ende kein Pfeil mehr stehen");
        assert!(pr.gibt_es("Insert hinzufügen (Audio 1)"), "{name}: leerer +-Platz unter Slot 6 fehlt");

        // 7. Gerät über den echten „+“-Platz einfügen (Plugin-Menü)
        pr.klick_auf("Insert hinzufügen (Audio 1)");
        pr.schritte(4);
        pr.klick_auf("Limiter");
        pr.schritte(6);
        assert_eq!(pr.projekt().spur(&a1_id).unwrap().kanal.geraete.len(), 7, "{name}: 7. Gerät nicht eingefügt");
        // OSY-118: Eigenes Gerät bringt den Geräte-Reiter nach vorn, ohne schwebendes Fenster;
        // zurück in den Mixer, um Auto-Scroll und oberen Pfeil zu prüfen
        let neu_lim_id = pr.projekt().spur(&a1_id).unwrap().kanal.geraete[6].id.clone();
        assert!(!osynth::eigen::ist_offen(&pr.h.ctx, &neu_lim_id), "{name}: beim Einfügen kein schwebendes Fenster");
        pr.klick_auf("Mixer");
        pr.schritte(4);
        // INSERT_AUTO_SCROLL: der neue leere Platz darunter ist sofort sichtbar
        if mixer::INSERT_AUTO_SCROLL {
            assert_eq!(mixer::insert_scroll_versatz(&pr.h.ctx, &a1_id), ziel_max + 1);
            assert!(pr.gibt_es("Insert hinzufügen (Audio 1)"), "{name}: neuer leerer +-Platz nach Auto-Scroll fehlt");
        }

        // Klick auf oberen Pfeil scrollt um einen Platz hoch
        let vor_klick = mixer::insert_scroll_versatz(&pr.h.ctx, &a1_id);
        pr.klick_auf("Weitere Inserts oben (Audio 1)");
        assert_eq!(mixer::insert_scroll_versatz(&pr.h.ctx, &a1_id), vor_klick - 1, "{name}: Klick auf oberen Pfeil wirkt nicht");

        // Auch auf der Drum-Kit-Zeile Kick lässt sich mit dem Mausrad bis zum „+“-Platz scrollen
        let kick_slot = rect_von(&mut pr, "Insert Kick: Kick FX 1").center();
        for _ in 0..6 {
            pr.mausrad(kick_slot, -1.0, Modifiers::NONE);
        }
        assert!(pr.gibt_es("Insert hinzufügen (Kick)"), "{name}: leerer +-Platz auf Drum-Kit-Zeile nicht erreichbar");
        assert!(pr.gibt_es("Weitere Inserts oben (Kick)"), "{name}: oberer Pfeil auf Drum-Kit-Zeile fehlt");
    }
}

/// OSY-96 mit echter Mausbedienung:
/// - Umsortieren im selben Kanal, Verschieben auf andere Spur, Bus, Master und Drum-Kit-Zeilen.
/// - Alt+Ziehen kopiert eigenes Gerät mit geänderten Einstellungen.
/// - Esc bricht einen laufenden Zug sauber ab.
/// - Strg+Z / Strg+Umschalt+Z holt jeden einzelnen Schritt zurück und stellt ihn wieder her.
#[test]
fn osy96_umsortieren_kanalwechsel_drumkit_und_undo() {
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten_mit(tmp.path(), DP2);

    let (a1_id, a2_id, drums_id, kick_id, snare_id, bus_id, eq_id, komp_id, lim_id) = {
        let p = &mut pr.h.state_mut().sitzung_mut().projekt;
        p.spuren.clear();
        let a1 = p.spur_hinzufuegen("Audio 1", SpurArt::Audio);
        let eq = a1.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        if let Some(EigenGeraet::KanalEq(e)) = &mut eq.eigen {
            e.ausgang_db = 5.5;
            e.skalierung = 1.4;
        }
        let eq_id = eq.id.clone();
        let komp_id = a1.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor).id.clone();
        let lim_id = a1.kanal.eigenes_geraet_hinzufuegen(EigenArt::Limiter).id.clone();
        let a1_id = a1.id.clone();

        let a2_id = p.spur_hinzufuegen("Audio 2", SpurArt::Audio).id.clone();
        let d = p.spur_hinzufuegen("Drums", SpurArt::Midi);
        let kit = d.drumkit_mut().unwrap();
        kit.klang_hinzufuegen("Kick", dummy_sample());
        kit.klang_hinzufuegen("Snare", dummy_sample());
        let kick_id = kit.klaenge[0].id.clone();
        let snare_id = kit.klaenge[1].id.clone();
        let drums_id = d.id.clone();
        let bus_id = p.bus_hinzufuegen("Bus 1").id.clone();
        (a1_id, a2_id, drums_id, kick_id, snare_id, bus_id, eq_id, komp_id, lim_id)
    };
    pr.schritte(6);

    // 1) Im selben Kanal umsortieren: Kanal-EQ unter den Limiter ziehen
    let r_eq = rect_von(&mut pr, "Insert Audio 1: Kanal-EQ");
    let r_lim = rect_von(&mut pr, "Insert Audio 1: Limiter");
    ziehen_mit(&mut pr, r_eq.center(), pos2(r_lim.center().x, r_lim.bottom() - 2.0), Modifiers::NONE);
    assert_eq!(
        pr.projekt().spur(&a1_id).unwrap().kanal.geraete.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(),
        [komp_id.as_str(), lim_id.as_str(), eq_id.as_str()],
        "Umsortieren im selben Kanal fehlgeschlagen"
    );
    // Strg+Z holt zurück, Strg+Umschalt+Z stellt wieder her
    pr.taste(Key::Z, STRG);
    assert_eq!(
        pr.projekt().spur(&a1_id).unwrap().kanal.geraete.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(),
        [eq_id.as_str(), komp_id.as_str(), lim_id.as_str()],
        "Undo nach Umsortieren fehlgeschlagen"
    );
    pr.taste(Key::Z, STRG_UMSCHALT);
    assert_eq!(
        pr.projekt().spur(&a1_id).unwrap().kanal.geraete.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(),
        [komp_id.as_str(), lim_id.as_str(), eq_id.as_str()],
        "Redo nach Umsortieren fehlgeschlagen"
    );

    // 2) Verschieben auf andere Spur (Limiter -> Audio 2) und weiter auf Bus 1 und Master
    let r_lim = rect_von(&mut pr, "Insert Audio 1: Limiter");
    let r_a2 = rect_von(&mut pr, "Insert hinzufügen (Audio 2)");
    ziehen_mit(&mut pr, r_lim.center(), r_a2.center(), Modifiers::NONE);
    assert_eq!(pr.projekt().spur(&a1_id).unwrap().kanal.geraete.len(), 2);
    assert_eq!(pr.projekt().spur(&a2_id).unwrap().kanal.geraete[0].id, lim_id);

    let r_lim_a2 = rect_von(&mut pr, "Insert Audio 2: Limiter");
    let r_bus = rect_von(&mut pr, "Insert hinzufügen (Bus 1)");
    ziehen_mit(&mut pr, r_lim_a2.center(), r_bus.center(), Modifiers::NONE);
    assert!(pr.projekt().spur(&a2_id).unwrap().kanal.geraete.is_empty());
    assert_eq!(pr.projekt().bus(&bus_id).unwrap().kanal.geraete[0].id, lim_id);

    let r_lim_bus = rect_von(&mut pr, "Insert Bus 1: Limiter");
    let r_mst = rect_von(&mut pr, "Insert hinzufügen (Master)");
    ziehen_mit(&mut pr, r_lim_bus.center(), r_mst.center(), Modifiers::NONE);
    assert!(pr.projekt().bus(&bus_id).unwrap().kanal.geraete.is_empty());
    assert_eq!(pr.projekt().master.geraete[0].id, lim_id);

    // 3) Drum-Kit aufklappen, Alt+Ziehen mit geänderten EQ-Einstellungen auf Kick-Zeile,
    //    dann von Kick auf Snare verschieben, dann Alt+Kopie von Snare auf Audio 2
    pr.klick_auf("Drum-Kit-Zeilen aufklappen (2)");
    pr.schritte(4);
    let r_eq = rect_von(&mut pr, "Insert Audio 1: Kanal-EQ");
    let r_kick = rect_von(&mut pr, "Insert hinzufügen (Kick)");
    ziehen_mit(&mut pr, r_eq.center(), r_kick.center(), ALT);
    assert_eq!(pr.projekt().spur(&a1_id).unwrap().kanal.geraete.len(), 2, "Original muss bei Alt+Ziehen bleiben");
    let kick_eq = &pr.projekt().kit_klang(&drums_id, &kick_id).unwrap().kanal.geraete[0];
    let kick_eq_id = kick_eq.id.clone();
    assert_ne!(kick_eq_id, eq_id, "Alt-Kopie braucht eine eigene ID");
    match &kick_eq.eigen {
        Some(EigenGeraet::KanalEq(e)) => {
            assert!((e.ausgang_db - 5.5).abs() < 1e-6 && (e.skalierung - 1.4).abs() < 1e-6);
        }
        other => panic!("unerwartete EQ-Kopie: {other:?}"),
    }

    // Von Kick-Zeile auf Snare-Zeile verschieben
    let r_kick_eq = rect_von(&mut pr, "Insert Kick: Kanal-EQ");
    let r_snare = rect_von(&mut pr, "Insert hinzufügen (Snare)");
    ziehen_mit(&mut pr, r_kick_eq.center(), r_snare.center(), Modifiers::NONE);
    assert!(pr.projekt().kit_klang(&drums_id, &kick_id).unwrap().kanal.geraete.is_empty());
    assert_eq!(pr.projekt().kit_klang(&drums_id, &snare_id).unwrap().kanal.geraete[0].id, kick_eq_id);

    // Esc während des Ziehens bricht sauber ab
    let r_snare_eq = rect_von(&mut pr, "Insert Snare: Kanal-EQ");
    let r_a2 = rect_von(&mut pr, "Insert hinzufügen (Audio 2)");
    pr.hin(r_snare_eq.center());
    pr.maus(r_snare_eq.center(), PointerButton::Primary, true, Modifiers::NONE);
    pr.hin(r_a2.center());
    pr.h.event(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    pr.h.step();
    pr.h.event(Event::Key { key: Key::Escape, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
    pr.maus(r_a2.center(), PointerButton::Primary, false, Modifiers::NONE);
    pr.schritte(8);
    assert!(pr.projekt().spur(&a2_id).unwrap().kanal.geraete.is_empty(), "Esc muss den Zug abbrechen");
    assert_eq!(pr.projekt().kit_klang(&drums_id, &snare_id).unwrap().kanal.geraete.len(), 1);

    // Undo holt Snare->Kick zurück, dann Kick-Kopie zurück, dann Master->Bus zurück
    pr.taste(Key::Z, STRG);
    assert!(pr.projekt().kit_klang(&drums_id, &snare_id).unwrap().kanal.geraete.is_empty());
    assert_eq!(pr.projekt().kit_klang(&drums_id, &kick_id).unwrap().kanal.geraete[0].id, kick_eq_id);

    pr.taste(Key::Z, STRG);
    assert!(pr.projekt().kit_klang(&drums_id, &kick_id).unwrap().kanal.geraete.is_empty());

    // Drum-Kit aufklappen war ein Schritt davor (oder Undo überspringt es je nach Schritt)
    pr.taste(Key::Z, STRG);
    pr.taste(Key::Z, STRG);
    assert!(pr.projekt().master.geraete.is_empty(), "Undo muss Verschieben auf Master zurücknehmen");
    assert_eq!(pr.projekt().bus(&bus_id).unwrap().kanal.geraete[0].id, lim_id);
}

/// OSY-96 mit echtem laufenden Fremd-Plugin (Dragonfly Room Reverb, CLAP im Worker-Prozess):
/// Parameter live ändern (ohne vorheriges Speichern!), mit Alt+Ziehen auf eine Drum-Kit-Zeile
/// kopieren -> die Kopie startet mit dem geänderten Parameterwert. Strg+Z entfernt sie in 1 Schritt.
#[test]
fn osy96_alt_kopie_fremdes_plugin_mit_laufendem_zustand() {
    assert!(
        osynth_plugin_host::worker::worker_binary().exists(),
        "osynth-plugin-worker fehlt (bitte vorher bauen)"
    );
    let df = osynth_plugin_host::suchen()
        .into_iter()
        .find(|p| p.name.contains("Dragonfly Room") && p.format == PluginFormat::Clap && !p.yabridge)
        .expect("Dragonfly Room Reverb (CLAP) nicht gefunden");

    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten_mit(tmp.path(), DP2);

    let (a1_id, drums_id, kick_id, df_id) = {
        let p = &mut pr.h.state_mut().sitzung_mut().projekt;
        p.spuren.clear();
        let a1 = p.spur_hinzufuegen("Audio 1", SpurArt::Audio);
        let g = a1.kanal.plugin_hinzufuegen(df.format, &df.pfad, &df.plugin_id, &df.name);
        g.hersteller = df.hersteller.clone();
        g.instrument = df.instrument;
        let df_id = g.id.clone();
        let a1_id = a1.id.clone();

        let d = p.spur_hinzufuegen("Drums", SpurArt::Midi);
        let kit = d.drumkit_mut().unwrap();
        kit.aufgeklappt = true;
        kit.klang_hinzufuegen("Kick", dummy_sample());
        let kick_id = kit.klaenge[0].id.clone();
        let drums_id = d.id.clone();
        (a1_id, drums_id, kick_id, df_id)
    };
    pr.bis(30.0, "Dragonfly läuft", |a| {
        a.status().plugins.iter().any(|(id, z)| id == &df_id && *z == PluginZustand::Laeuft)
    });
    assert!(
        pr.projekt().spur(&a1_id).unwrap().kanal.geraete[0].zustand.is_none(),
        "Ausgangszustand sollte noch nicht im Projekt stehen"
    );

    // Parameter „Size“ im laufenden Plugin ändern (ohne Strg+S!)
    let size = pr
        .app()
        .engine()
        .unwrap()
        .plugin_parameter(&df_id)
        .into_iter()
        .find(|q| q.name == "Size")
        .expect("Parameter Size fehlt");
    let ziel_wert = if size.wert < 0.5 { 0.8125 } else { 0.1875 };
    pr.app().engine().unwrap().befehl(Befehl::PluginParameter {
        plugin_id: df_id.clone(),
        param_id: size.id,
        wert: ziel_wert,
    });
    let t = Instant::now();
    loop {
        pr.h.step();
        let ist = pr
            .app()
            .engine()
            .unwrap()
            .plugin_parameter(&df_id)
            .into_iter()
            .find(|q| q.id == size.id)
            .map(|q| q.wert)
            .unwrap_or(f64::NAN);
        if (ist - ziel_wert).abs() < 1e-3 {
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(10), "Parameter kam im Original nicht an: {ist}");
        std::thread::sleep(Duration::from_millis(20));
    }

    // Alt+Ziehen von Audio 1 auf die aufgeklappte Drum-Kit-Zeile Kick
    let r_src = rect_von(&mut pr, &format!("Insert Audio 1: {}", df.name));
    let r_dst = rect_von(&mut pr, "Insert hinzufügen (Kick)");
    ziehen_mit(&mut pr, r_src.center(), r_dst.center(), ALT);

    // Warten bis der Live-Zustand geholt und die Kopie angelegt wurde
    pr.bis(10.0, "Kopie auf Kick angelegt", |a| {
        !a.projekt().kit_klang(&drums_id, &kick_id).unwrap().kanal.geraete.is_empty()
    });
    let kopie = pr.projekt().kit_klang(&drums_id, &kick_id).unwrap().kanal.geraete[0].clone();
    assert_ne!(kopie.id, df_id);
    assert!(kopie.zustand.is_some(), "Kopie muss den frisch geholten Plugin-Zustand tragen");

    // Warten bis der isolierte Worker der Kopie läuft und exakt den geänderten Size-Wert trägt
    let kopie_id = kopie.id.clone();
    pr.bis(30.0, "Kopie läuft", |a| {
        a.status().plugins.iter().any(|(id, z)| id == &kopie_id && *z == PluginZustand::Laeuft)
    });
    let kopie_wert = pr
        .app()
        .engine()
        .unwrap()
        .plugin_parameter(&kopie_id)
        .into_iter()
        .find(|q| q.id == size.id)
        .expect("Size-Parameter in Kopie")
        .wert;
    assert!(
        (kopie_wert - ziel_wert).abs() < 1e-3,
        "Alt-Kopie übernahm den laufenden Zustand nicht: ist={kopie_wert}, soll={ziel_wert}"
    );

    // Ein einzelnes Strg+Z entfernt die Kopie, Strg+Umschalt+Z bringt sie samt Zustand zurück
    pr.taste(Key::Z, STRG);
    assert!(
        pr.projekt().kit_klang(&drums_id, &kick_id).unwrap().kanal.geraete.is_empty(),
        "Strg+Z muss die Alt-Kopie in einem Schritt entfernen"
    );
    pr.taste(Key::Z, STRG_UMSCHALT);
    let wieder = &pr.projekt().kit_klang(&drums_id, &kick_id).unwrap().kanal.geraete[0];
    assert_eq!(wieder.id, kopie_id);
    assert_eq!(wieder.zustand, kopie.zustand);
}

/// OSY-95 + OSY-96 Ergänzung:
/// - Bei vielen Kanalzügen im Mixer (waagerechtes Scrollen aktiv) dreht das Mausrad über einem
///   scrollbaren Insert-Bereich nur die Inserts, nicht den Mixer waagerecht; über dem Fader
///   scrollt es den Mixer waagerecht wie gewohnt.
/// - In der Geräte-Kette legt Alt+Ziehen am Gerätekopf ebenfalls eine Kopie an (mit Undo).
#[test]
fn osy95_mausrad_trennt_inserts_und_mixer_und_geraetekette_alt_kopie() {
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten_mit(tmp.path(), DP2);

    let a1_id = {
        let p = &mut pr.h.state_mut().sitzung_mut().projekt;
        p.spuren.clear();
        for i in 1..=16 {
            p.spur_hinzufuegen(&format!("Spur {i}"), SpurArt::Audio);
        }
        let s1 = &mut p.spuren[0];
        for i in 1..=6 {
            let g = s1.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
            g.name = format!("EQ {i}");
        }
        s1.id.clone()
    };
    pr.schritte(6);

    let spur1_x_vor = rect_von(&mut pr, "Insert Spur 1: EQ 1").left();
    let eq1_mitte = rect_von(&mut pr, "Insert Spur 1: EQ 1").center();
    // Mausrad über den scrollbaren Inserts: Inserts scrollen, Kanalzug bleibt stehen
    pr.mausrad(eq1_mitte, -2.0, Modifiers::NONE);
    assert_eq!(mixer::insert_scroll_versatz(&pr.h.ctx, &a1_id), 2);
    let spur1_x_nach = rect_von(&mut pr, "Insert Spur 1: EQ 3").left();
    assert!(
        (spur1_x_nach - spur1_x_vor).abs() < 1.0,
        "Mausrad über Inserts darf Mixer nicht waagerecht wegscrollen ({spur1_x_vor} -> {spur1_x_nach})"
    );

    // Mausrad über einem Kanalzug ohne Insert-Überlauf (Spur 2, 0 Geräte) scrollt den Mixer waagerecht
    let spur2_pos = rect_von(&mut pr, "Insert hinzufügen (Spur 2)").center();
    let spur4_x_vor = rect_von(&mut pr, "Fader Spur 4").left();
    for _ in 0..2 {
        pr.mausrad(spur2_pos, -2.0, Modifiers::NONE);
    }
    pr.schritte(6);
    let spur4_x_nach = rect_von(&mut pr, "Fader Spur 4").left();
    assert!(spur4_x_nach < spur4_x_vor - 10.0, "Mixer sollte waagerecht scrollen ({spur4_x_vor} -> {spur4_x_nach})");

    // In der Geräte-Kette: Alt+Ziehen am Gerätekopf kopiert mit Undo
    pr.h.state_mut().einstellen(|p, auswahl, reiter| {
        p.spuren[0].kanal.geraete.truncate(1);
        if let Some(EigenGeraet::KanalEq(e)) = &mut p.spuren[0].kanal.geraete[0].eigen {
            e.ausgang_db = -4.25;
        }
        mixer::KanalId::Spur(a1_id.clone()).auswaehlen(auswahl);
        *reiter = osynth::zustand::UntenReiter::Geraete;
    });
    pr.schritte(6);
    let plus_r = rect_von(&mut pr, "Gerät hinzufügen");
    // Kopf der ersten Gerätekarte liegt links vom „+“-Feld, ganz oben im Rack
    let kopf_pos = pos2(plus_r.left() - 80.0, plus_r.top() + 14.0);
    let rechts_pos = pos2(plus_r.center().x, plus_r.top() + 14.0);
    ziehen_mit(&mut pr, kopf_pos, rechts_pos, ALT);
    assert_eq!(pr.projekt().spur(&a1_id).unwrap().kanal.geraete.len(), 2, "Alt+Ziehen in Geräte-Kette kopiert nicht");
    match &pr.projekt().spur(&a1_id).unwrap().kanal.geraete[1].eigen {
        Some(EigenGeraet::KanalEq(e)) => assert!((e.ausgang_db + 4.25).abs() < 1e-6),
        other => panic!("unerwartete Kopie in Geräte-Kette: {other:?}"),
    }
    pr.taste(Key::Z, STRG);
    assert_eq!(pr.projekt().spur(&a1_id).unwrap().kanal.geraete.len(), 1, "Undo nach Alt-Kopie in Geräte-Kette");
}
