//! Step-Sequencer (OSY-26) durch die echte App mit simulierter Maus und Tastatur: Spur mit
//! Drum-Kit anlegen, Muster über das Rechtsklick-Menü der Spurfläche anlegen (der Stift
//! zeichnet seit Stevens Antwort st-m-02 immer MIDI-Clips), Doppelklick öffnet den Step-Sequencer,
//! Sample aus der Bibliothek und von außen hineinziehen, Steps malen und löschen, Rückgängig,
//! Muster aus der Leiste ins Arrangement ziehen, „Eigenständig machen“, Leiste des Editors
//! (Schritt, Länge, Swing, Anschlag) und das Zeilenmenü.
//! Engine ohne Audio-Gerät (nie hörbar), Bibliothek nur im Temp-Ordner.
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::bibliothek::Bibliothek;
use osynth::steps::Lage;
use osynth::{bearbeiten as b, testaudio, theme};
use osynth_modell::{ClipInhalt, Muster, Schleife, Schrittweite, SpurArt};
use std::path::{Path, PathBuf};

struct Pr {
    h: Harness<'static, App>,
    bib: Bibliothek,
    tmp: tempfile::TempDir,
}

fn ton(pfad: &Path, hz: f32, sek: f64) -> PathBuf {
    std::fs::create_dir_all(pfad.parent().unwrap()).unwrap();
    testaudio::wav(pfad, 48_000, (sek * 48_000.0) as usize, testaudio::sinus(48_000, hz, 0.4));
    pfad.to_path_buf()
}

fn aufbauen() -> Pr {
    let tmp = tempfile::tempdir().unwrap();
    let bib = Bibliothek::oeffnen(&tmp.path().join("Bibliothek")).unwrap();
    ton(&bib.samples().join("Kicks/Kick 909.wav"), 60.0, 0.3);
    ton(&bib.samples().join("Snares und Claps/Clap Tight.wav"), 900.0, 0.2);
    let mut app = App::aufbauen(&egui::Context::default(), None, Start::Vorfuehrung { ordner: tmp.path().join("Projekt"), mitschnitt: tmp.path().join("ton.wav") });
    app.leiste_mut().bibliothek_oeffnen(Some(bib.wurzel()));
    let h = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    let mut pr = Pr { h, bib, tmp };
    pr.schritte(4);
    pr
}

impl Pr {
    fn app(&self) -> &App {
        self.h.state()
    }

    fn schritte(&mut self, n: usize) {
        for _ in 0..n {
            self.h.step();
        }
    }

    fn warten(&mut self, s: f64) {
        let ende = std::time::Instant::now() + std::time::Duration::from_secs_f64(s);
        while std::time::Instant::now() < ende {
            self.h.step();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    fn maus(&mut self, p: Pos2, taste: PointerButton, an: bool) {
        self.h.event(Event::PointerMoved(p));
        self.h.event(Event::PointerButton { pos: p, button: taste, pressed: an, modifiers: Modifiers::NONE });
        self.h.step();
    }

    fn klick(&mut self, p: Pos2) {
        self.h.event(Event::PointerMoved(p));
        self.h.step();
        self.maus(p, PointerButton::Primary, true);
        self.maus(p, PointerButton::Primary, false);
        // länger als die Doppelklick-Frist, damit der nächste Klick kein Doppelklick wird
        self.schritte(12);
    }

    fn rechtsklick(&mut self, p: Pos2) {
        self.h.event(Event::PointerMoved(p));
        self.h.step();
        self.maus(p, PointerButton::Secondary, true);
        self.maus(p, PointerButton::Secondary, false);
        self.schritte(12);
    }

    fn doppelklick(&mut self, p: Pos2) {
        self.h.event(Event::PointerMoved(p));
        self.schritte(12);
        for _ in 0..2 {
            self.maus(p, PointerButton::Primary, true);
            self.maus(p, PointerButton::Primary, false);
        }
        self.schritte(4);
    }

    fn ziehen_mit(&mut self, von: Pos2, nach: Pos2, taste: PointerButton) {
        self.h.event(Event::PointerMoved(von));
        self.h.step();
        self.maus(von, taste, true);
        for i in 1..=10 {
            self.h.event(Event::PointerMoved(von + (nach - von) * (i as f32 / 10.0)));
            self.h.step();
        }
        self.maus(nach, taste, false);
        self.schritte(12);
    }

    fn ziehen(&mut self, von: Pos2, nach: Pos2) {
        self.ziehen_mit(von, nach, PointerButton::Primary);
    }

    fn wo(&mut self, name: &str) -> Pos2 {
        self.h.step();
        self.h.query_all_by_label(name).last().map(|n| n.rect().center()).unwrap_or_else(|| panic!("„{name}“ fehlt"))
    }

    fn klick_auf(&mut self, name: &str) {
        let p = self.wo(name);
        self.klick(p);
    }

    fn taste(&mut self, key: Key, mods: Modifiers) {
        for an in [true, false] {
            self.h.event(Event::Key { key, physical_key: None, pressed: an, repeat: false, modifiers: mods });
            self.h.step();
        }
        self.schritte(2);
    }

    fn werkzeug(&mut self, name: &str) {
        self.klick_auf("Linksklick-Werkzeug");
        self.klick_auf(name);
    }

    /// Punkt in der Spur `i` bei Schlag `s`.
    fn in_spur(&self, i: usize, s: f64) -> Pos2 {
        let a = self.app().arrangement();
        pos2(a.x_von(s), a.spur_lage(i).expect("Spur sichtbar").center().y)
    }

    fn lage(&self) -> Lage {
        self.app().steps().lage()
    }

    fn step(&self, zeile: usize, nr: u16) -> Pos2 {
        self.lage().step_rect(zeile, nr).center()
    }

    /// Muster des Clips im Editor.
    fn muster(&self) -> Muster {
        let p = self.app().projekt();
        let id = self.app().pianoroll().clip.clone().expect("Clip im Editor");
        p.muster_von(b::clip(p, &id).expect("Clip")).expect("Muster-Clip").clone()
    }

    fn steps(&self, zeile: usize) -> Vec<u16> {
        self.muster().zeilen[zeile].steps.iter().map(|s| s.nr).collect()
    }
}

const STRG: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true };

/// Der ganze Weg von Hand: Spur mit Drum-Kit, Muster über das Rechtsklick-Menü, Doppelklick, Sample aus
/// der Bibliothek und von außen in den Step-Sequencer ziehen, Steps malen und löschen,
/// Rückgängig, Stumm; am Ende klingt das Muster in der Engine.
#[test]
fn stift_doppelklick_sample_ziehen_steps_malen() {
    let mut pr = aufbauen();
    // 1. „+“ → „Spur mit Drum-Kit“
    pr.klick_auf("Spur hinzufügen");
    pr.klick_auf("Spur mit Drum-Kit");
    {
        let p = pr.app().projekt();
        assert_eq!(p.spuren.len(), 1);
        assert_eq!((p.spuren[0].name.as_str(), p.spuren[0].art), ("Drums", SpurArt::Midi));
        assert!(p.spuren[0].drumkit.is_some(), "Spur hat das eingebaute Drum-Kit");
        assert_eq!(osynth::spurkopf::instrument_name(&p.spuren[0]), Some("Drum-Kit"));
    }
    // 2. Der Stift zeichnet auch auf der Drum-Kit-Spur einen MIDI-Clip (st-m-02) …
    pr.werkzeug("Stift");
    let (a, e) = (pr.in_spur(0, 0.05), pr.in_spur(0, 7.95));
    pr.ziehen(a, e);
    {
        let p = pr.app().projekt();
        assert_eq!(p.spuren[0].clips.len(), 1, "ein Clip gezeichnet");
        assert!(matches!(p.spuren[0].clips[0].inhalt, ClipInhalt::Midi(_)), "der Stift zeichnet immer MIDI-Clips");
        assert!(p.muster.is_empty());
    }
    pr.taste(Key::Z, STRG);
    assert!(pr.app().projekt().spuren[0].clips.is_empty());
    // … das Muster kommt über das Rechtsklick-Menü der Spurfläche: ein Takt an der Klickstelle,
    // am rechten Rand auf zwei Takte gezogen wiederholt es sich
    pr.werkzeug("Zeiger");
    let ziel = pr.in_spur(0, 0.05);
    pr.rechtsklick(ziel);
    pr.klick_auf(osynth::steps::MENUE_LEERES_MUSTER);
    let (a, e) = (pr.in_spur(0, 4.0) - vec2(3.0, 0.0), pr.in_spur(0, 7.95));
    pr.ziehen(a, e);
    let clip = {
        let p = pr.app().projekt();
        assert_eq!(p.spuren[0].clips.len(), 1, "ein Clip angelegt");
        let c = &p.spuren[0].clips[0];
        assert!(matches!(c.inhalt, ClipInhalt::Muster(_)), "„Leeres Muster hier anlegen“ legt einen Muster-Clip an");
        assert_eq!((c.position, c.laenge, c.name.as_str()), (0.0, 8.0, "Muster 1"));
        assert_eq!(c.schleife, Some(Schleife { laenge: 4.0, versatz: 0.0 }), "das Muster (1 Takt) wiederholt sich im Clip");
        assert_eq!(p.muster.len(), 1);
        c.id.clone()
    };
    // 3. Doppelklick: der Step-Sequencer öffnet sich unten im Reiter „Editor“
    let m = pr.in_spur(0, 3.0);
    pr.doppelklick(m);
    assert_eq!(pr.app().pianoroll().clip.as_deref(), Some(clip.as_str()), "Editor zeigt den Clip");
    assert_eq!(pr.lage().zeilen, 0, "leeres Muster, noch keine Zeile");
    assert!(pr.lage().flaeche.is_positive(), "Step-Sequencer ist gezeichnet");
    pr.wo("+ Zeile");
    // 4. Sample aus der Bibliothek in den Step-Sequencer ziehen: Klang im Kit, Zeile im Muster
    pr.klick_auf("Samples");
    pr.klick_auf("Kicks");
    let von = pr.wo("Kick 909.wav");
    let nach = pr.lage().plus_rect().center() + vec2(200.0, 40.0);
    pr.ziehen(von, nach);
    {
        let p = pr.app().projekt();
        let kit = p.spuren[0].drumkit.as_ref().unwrap();
        assert_eq!(kit.klaenge.len(), 1, "Sample aus der Bibliothek wird ein Klang");
        assert_eq!((kit.klaenge[0].name.as_str(), kit.klaenge[0].ton), ("Kick 909", 36));
        assert_eq!(p.spuren.len(), 1, "keine Audiospur, kein Audioclip");
        assert_eq!(p.spuren[0].clips.len(), 1);
        // das Projekt hat seine eigene Kopie, die Datei der Bibliothek bleibt liegen
        let pfad = pr.app().sitzung().sample_pfad(&kit.klaenge[0].sample);
        assert!(pfad.is_file() && pfad.starts_with(pr.tmp.path().join("Projekt")), "{}", pfad.display());
        assert!(pr.bib.samples().join("Kicks/Kick 909.wav").is_file());
    }
    assert_eq!(pr.muster().zeilen.iter().map(|z| (z.name.clone(), z.ton)).collect::<Vec<_>>(), vec![("Kick 909".to_string(), 36)]);
    // 5. Datei von außen (wie aus Dolphin) auf den Step-Sequencer: zweite Zeile, Choke-Gruppe der Hats
    let aussen = ton(&pr.tmp.path().join("Dolphin/Hat zu.wav"), 5000.0, 0.05);
    let p = pr.lage().plus_rect().center();
    pr.h.state_mut().extern_ablegen(vec![aussen], p);
    pr.schritte(3);
    {
        let p = pr.app().projekt();
        let kit = p.spuren[0].drumkit.as_ref().unwrap();
        assert_eq!(kit.klaenge.len(), 2);
        assert_eq!((kit.klaenge[1].name.as_str(), kit.klaenge[1].ton, kit.klaenge[1].choke), ("Hat zu", 42, 1));
        assert_eq!(p.spuren.len(), 1, "von außen auf den Step-Sequencer legt keine Audiospur an");
        assert_eq!(p.samples().count(), 2);
    }
    assert_eq!(pr.lage().zeilen, 2);
    // Leiste zu, damit der Editor die ganze Breite hat
    pr.klick_auf("Samples");
    // 6. Steps: Klick setzt, Ziehen malt, Klick auf einen gesetzten löscht, Ziehen ab einem gesetzten löscht
    let s = pr.step(0, 0);
    pr.klick(s);
    assert_eq!(pr.steps(0), vec![0]);
    let (a, e) = (pr.step(0, 4), pr.step(0, 7));
    pr.ziehen(a, e);
    assert_eq!(pr.steps(0), vec![0, 4, 5, 6, 7], "Ziehen malt");
    assert!(pr.steps(1).is_empty(), "Malen bleibt in seiner Zeile");
    let s = pr.step(0, 5);
    pr.klick(s);
    assert_eq!(pr.steps(0), vec![0, 4, 6, 7]);
    let (a, e) = (pr.step(0, 6), pr.step(0, 7));
    pr.ziehen(a, e);
    assert_eq!(pr.steps(0), vec![0, 4], "Ziehen ab einem gesetzten Step löscht");
    // zweite Zeile: Hat auf 2, 6, 10, 14; rechte Maustaste löscht (FL)
    for nr in [2, 6, 10, 14] {
        let s = pr.step(1, nr);
        pr.klick(s);
    }
    let (a, e) = (pr.step(1, 9), pr.step(1, 15));
    pr.ziehen_mit(a, e, PointerButton::Secondary);
    assert_eq!(pr.steps(1), vec![2, 6]);
    assert_eq!(pr.steps(0), vec![0, 4]);
    // 7. Rückgängig: jede Geste ist ein Schritt
    pr.taste(Key::Z, STRG);
    assert_eq!(pr.steps(1), vec![2, 6, 10, 14], "Strg+Z holt die gelöschten Steps zurück");
    pr.taste(Key::Z, STRG);
    assert_eq!(pr.steps(1), vec![2, 6, 10]);
    pr.taste(Key::Z, Modifiers { shift: true, ..STRG });
    assert_eq!(pr.steps(1), vec![2, 6, 10, 14], "Wiederholen");
    // 8. M und S der Zeile
    let m = pr.lage().stumm_rect(1).center();
    pr.klick(m);
    assert!(pr.muster().zeilen[1].stumm);
    assert_eq!(pr.muster().noten().len(), 2, "stumme Zeile spielt nicht");
    pr.klick(m);
    let s = pr.lage().solo_rect(1).center();
    pr.klick(s);
    assert!(pr.muster().zeilen[1].solo);
    assert_eq!(pr.muster().noten().len(), 4, "Solo: nur die Hat");
    pr.klick(s);
    assert_eq!(pr.muster().noten().len(), 6);
    // 9. Abspielen: das Kit klingt auf der Spur (Engine ohne Audio-Gerät), der laufende Step wandert
    let spur_id = pr.app().projekt().spuren[0].id.clone();
    pr.warten(0.3);
    pr.taste(Key::Space, Modifiers::NONE);
    let mut spitze = 0f32;
    let mut laufend = std::collections::BTreeSet::new();
    let ende = std::time::Instant::now() + std::time::Duration::from_secs_f64(2.5);
    while std::time::Instant::now() < ende {
        pr.h.step();
        let st = pr.app().status();
        if let Some((_, pg)) = st.pegel.iter().find(|(id, _)| id == &spur_id) {
            spitze = spitze.max(pg.spitze[0]);
        }
        if let Some(nr) = osynth::steps::laufender_step(pr.app().projekt(), &pr.muster(), st) {
            laufend.insert(nr);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    pr.taste(Key::Space, Modifiers::NONE);
    assert!(spitze > 0.05, "das Drum-Kit klingt auf der Spur: Spitze {spitze}");
    assert!(laufend.len() >= 8, "der laufende Step wandert: {laufend:?}");
}

/// Leiste „Steps“: leeres Muster anlegen, Muster ins Arrangement ziehen (neue Spur mit
/// Drum-Kit bzw. auf eine Spur), dasselbe Muster mehrfach, „Eigenständig machen“. Der Stift
/// zeichnet auch mit offener Leiste MIDI-Clips (st-m-02); auf einer gewöhnlichen MIDI-Spur
/// kommt das Muster aus dem Rechtsklick-Menü.
#[test]
fn muster_aus_der_leiste_ins_arrangement() {
    let mut pr = aufbauen();
    pr.klick_auf("Steps");
    assert_eq!(pr.app().leiste().offen, Some(osynth::leiste::Liste::Steps));
    // „+ Leeres Muster“: Muster im Projekt, noch ohne Clip
    pr.klick_auf("+ Leeres Muster");
    let m1 = {
        let p = pr.app().projekt();
        assert_eq!(p.muster.len(), 1);
        assert_eq!(p.muster[0].name, "Muster 1");
        assert!(p.spuren.is_empty());
        assert_eq!(osynth::steps_leiste::spur_text(p, &p.muster[0]).0, "nicht benutzt");
        p.muster[0].id.clone()
    };
    // unter die Spuren ziehen: neue Spur „Drums“ mit Drum-Kit und der Clip auf Takt 2
    let von = pr.app().leiste().steps.zeile_lage(Some(&m1)).expect("Muster in der Liste").center();
    let a = pr.app().arrangement();
    let ziel = pos2(a.x_von(4.0) + 2.0, a.lineal_y() + theme::LINEAL_H / 2.0 + 30.0);
    pr.ziehen(von, ziel);
    {
        let p = pr.app().projekt();
        assert_eq!(p.spuren.len(), 1, "neue Spur");
        assert_eq!(p.spuren[0].name, "Drums");
        assert!(p.spuren[0].drumkit.is_some());
        let c = &p.spuren[0].clips[0];
        assert!(matches!(&c.inhalt, ClipInhalt::Muster(mc) if mc.muster == m1));
        assert_eq!((c.position, c.laenge), (4.0, 4.0), "ein Durchgang lang, eingerastet");
        assert_eq!(osynth::steps_leiste::spur_text(p, &p.muster[0]).0, "Drums");
    }
    // dasselbe Muster noch einmal auf die Spur: zweiter Clip, kein zweites Muster
    let von = pr.app().leiste().steps.zeile_lage(Some(&m1)).unwrap().center();
    let ziel = pr.in_spur(0, 12.0) + vec2(2.0, 0.0);
    pr.ziehen(von, ziel);
    {
        let p = pr.app().projekt();
        assert_eq!((p.muster.len(), p.muster_clips(&m1)), (1, 2), "derselbe Clip mehrfach = dasselbe Muster");
        assert_eq!(p.spuren[0].clips[1].position, 12.0);
    }
    // „+ Leeres Muster“ direkt auf die Spur ziehen: neues Muster mit Clip
    let von = pr.app().leiste().steps.zeile_lage(None).expect("+ Leeres Muster").center();
    let ziel = pr.in_spur(0, 20.0) + vec2(2.0, 0.0);
    pr.ziehen(von, ziel);
    {
        let p = pr.app().projekt();
        assert_eq!(p.muster.len(), 2);
        assert_eq!(p.muster[1].name, "Muster 2");
        assert_eq!(p.spuren[0].clips.len(), 3);
    }
    // eine Änderung am Muster wirkt in beiden Clips; „Eigenständig machen“ trennt eine Kopie ab
    let c2 = pr.app().projekt().spuren[0].clips[1].id.clone();
    pr.h.state_mut().einstellen(|p, _, _| {
        let m = p.muster_mut(&m1).unwrap();
        let z = m.zeile_hinzufuegen("C1", 36, 0);
        m.zeile_mut(&z).unwrap().setzen(0, Some(100));
    });
    pr.schritte(2);
    let ziel = pr.in_spur(0, 13.0);
    pr.rechtsklick(ziel);
    pr.klick_auf("Eigenständig machen");
    let m3 = {
        let p = pr.app().projekt();
        assert_eq!(p.muster.len(), 3, "eine Kopie des Musters");
        let ClipInhalt::Muster(mc) = &b::clip(p, &c2).unwrap().inhalt else { panic!("kein Muster-Clip") };
        assert_ne!(mc.muster, m1, "der Clip benutzt jetzt die Kopie");
        assert_eq!(p.muster(&mc.muster).unwrap().name, "Muster 1 (Kopie)", "Name wie bei duplizierten Spuren (st-o-04)");
        assert_eq!(p.muster(&mc.muster).unwrap().noten(), p.muster(&m1).unwrap().noten(), "mit demselben Inhalt");
        assert_eq!(p.muster_clips(&m1), 1);
        mc.muster.clone()
    };
    pr.h.state_mut().einstellen(|p, _, _| p.muster_mut(&m3).unwrap().zeilen[0].leeren());
    pr.schritte(2);
    assert_eq!(pr.app().projekt().muster(&m1).unwrap().noten().len(), 1, "das Original bleibt, wie es war");
    // Gewöhnliche MIDI-Spur: Muster über das Rechtsklick-Menü; die Spur ohne Instrument bekommt das Drum-Kit
    pr.klick_auf("Spur hinzufügen");
    pr.klick_auf("MIDI-Spur");
    let i = pr.app().projekt().spuren.iter().position(|s| s.name == "MIDI 2").expect("MIDI-Spur");
    let ziel = pr.in_spur(i, 0.05);
    pr.rechtsklick(ziel);
    pr.klick_auf(osynth::steps::MENUE_LEERES_MUSTER);
    assert!(matches!(pr.app().projekt().spuren[i].clips[0].inhalt, ClipInhalt::Muster(_)), "Rechtsklick-Menü: Muster");
    assert!(pr.app().projekt().spuren[i].drumkit.is_some(), "Spur ohne Instrument bekommt das Drum-Kit");
    // Strg+Z nimmt Clip, Muster und Kit zurück
    pr.taste(Key::Z, STRG);
    assert!(pr.app().projekt().spuren[i].clips.is_empty() && pr.app().projekt().spuren[i].drumkit.is_none());
    assert_eq!(pr.app().projekt().muster.len(), 3);
    // der Stift zeichnet dort einen MIDI-Clip, mit offener Leiste „Steps“ genauso wie ohne (st-m-02)
    assert_eq!(pr.app().leiste().offen, Some(osynth::leiste::Liste::Steps));
    pr.werkzeug("Stift");
    let (a, e) = (pr.in_spur(i, 0.05), pr.in_spur(i, 3.95));
    pr.ziehen(a, e);
    assert!(matches!(pr.app().projekt().spuren[i].clips[0].inhalt, ClipInhalt::Midi(_)), "Leiste „Steps“ offen: MIDI-Clip");
    assert!(pr.app().projekt().spuren[i].drumkit.is_none() && pr.app().projekt().muster.len() == 3);
    pr.klick_auf("Steps");
    assert_eq!(pr.app().leiste().offen, None);
    let (a, e) = (pr.in_spur(i, 4.05), pr.in_spur(i, 7.95));
    pr.ziehen(a, e);
    assert!(matches!(pr.app().projekt().spuren[i].clips[1].inhalt, ClipInhalt::Midi(_)), "Leiste zu: MIDI-Clip");
    // Muster-Clip wie jeder Clip: teilen (Schere) lässt den rechten Teil mitten im Muster weiterspielen
    pr.werkzeug("Schere");
    let ziel = pr.in_spur(0, 6.0);
    pr.klick(ziel);
    {
        let p = pr.app().projekt();
        let teile: Vec<_> = p.spuren[0].clips.iter().filter(|c| c.position < 8.0).map(|c| (c.position, c.laenge, c.schleife)).collect();
        assert_eq!(
            teile,
            vec![(4.0, 2.0, Some(Schleife { laenge: 4.0, versatz: 0.0 })), (6.0, 2.0, Some(Schleife { laenge: 4.0, versatz: 2.0 }))],
            "geteilt, rechter Teil mit Versatz"
        );
    }
}

/// Leiste des Editors (Schritt, Länge, Swing, Anschlag) und das Zeilenmenü, dazu Umsortieren,
/// Umbenennen und Anhören.
#[test]
fn leiste_anschlag_und_zeilenmenue() {
    let mut pr = aufbauen();
    // Spur mit Kit (zwei Klänge) und Muster über die öffentlichen Stellen für den Drummer
    let kick = ton(&pr.tmp.path().join("k/Kick.wav"), 60.0, 0.2);
    let clap = ton(&pr.tmp.path().join("k/Clap.wav"), 900.0, 0.2);
    let clip = {
        let s = pr.h.state_mut().sitzung_mut();
        let i = osynth::steps::drum_spur_anlegen(&mut s.projekt);
        let id = s.projekt.spuren[i].id.clone();
        assert_eq!(s.kit_klang_importieren(&id, &kick, "Kick", None).unwrap(), 36);
        assert_eq!(s.kit_klang_importieren(&id, &clap, "Clap", Some(40)).unwrap(), 40);
        let mid = osynth::steps::leeres_muster(&mut s.projekt, i).unwrap();
        s.projekt.muster_clip_anlegen(i, &mid, 0.0, 8.0).unwrap()
    };
    pr.schritte(3);
    pr.h.state_mut().editor_oeffnen(&clip);
    pr.schritte(4);
    assert_eq!(pr.muster().zeilen.iter().map(|z| z.name.clone()).collect::<Vec<_>>(), vec!["Kick", "Clap"]);
    // Länge: Menü → 32 Steps; der Clip wiederholt jetzt zwei Takte
    pr.klick_auf("16");
    pr.klick_auf("32 Steps");
    assert_eq!(pr.muster().steps(), 32);
    assert_eq!(pr.lage().steps, 32);
    assert_eq!(b::clip(pr.app().projekt(), &clip).unwrap().schleife, Some(Schleife { laenge: 8.0, versatz: 0.0 }));
    // „Ein Step weniger“ lässt das Menü offen, ein Wert schließt es
    pr.klick_auf("32");
    pr.klick_auf("Ein Step weniger");
    pr.schritte(2);
    assert_eq!(pr.muster().steps(), 31);
    pr.klick_auf("16 Steps");
    assert_eq!(pr.muster().steps(), 16);
    // Swing: senkrecht ziehen
    let sw = pr.wo("0 %");
    pr.ziehen(sw, sw - vec2(0.0, 80.0));
    let swing = pr.muster().swing;
    assert!((swing - 0.4).abs() < 0.03, "80 Punkte = 40 %: {swing}");
    // Schrittweite: Triolen (kein Swing, Dreiergruppen)
    let schritt = pr.h.query_all_by_label("1/16").last().map(|n| n.rect().center()).expect("Schritt");
    pr.klick(schritt);
    pr.klick_auf("1/8 T");
    assert_eq!(pr.muster().schritt, Schrittweite::AchtelTriole);
    assert_eq!(pr.lage().gruppe, 3);
    assert_eq!(pr.muster().swing_wert(), 0.0);
    let schritt = pr.wo("1/8 T");
    pr.klick(schritt);
    pr.klick_auf("1/16");
    assert_eq!(pr.muster().schritt, Schrittweite::Sechzehntel);
    // Zeilenmenü: füllen, schieben, leeren, duplizieren, löschen
    let name = pr.lage().name_rect(0).center();
    pr.rechtsklick(name);
    pr.klick_auf("Jeden 4. Step füllen");
    assert_eq!(pr.steps(0), vec![0, 4, 8, 12]);
    pr.rechtsklick(name);
    // das Menü bleibt offen: zweimal nach rechts, einmal nach links, dann daneben klicken
    pr.klick_auf("Nach rechts schieben");
    pr.klick_auf("Nach rechts schieben");
    assert_eq!(pr.steps(0), vec![2, 6, 10, 14]);
    pr.klick_auf("Nach links schieben");
    let daneben = pr.lage().plus_rect().center() + vec2(600.0, 60.0);
    pr.klick(daneben);
    assert_eq!(pr.steps(0), vec![1, 5, 9, 13]);
    pr.rechtsklick(name);
    pr.klick_auf("Duplizieren");
    assert_eq!(pr.muster().zeilen.len(), 3);
    assert_eq!(pr.steps(1), vec![1, 5, 9, 13], "Kopie direkt darunter");
    pr.rechtsklick(name);
    pr.klick_auf("Leeren");
    assert!(pr.steps(0).is_empty());
    let zweite = pr.lage().name_rect(1).center();
    pr.rechtsklick(zweite);
    pr.klick_auf("Löschen");
    assert_eq!(pr.muster().zeilen.iter().map(|z| z.name.clone()).collect::<Vec<_>>(), vec!["Kick", "Clap"]);
    assert_eq!(pr.app().projekt().spuren[0].drumkit.as_ref().unwrap().klaenge.len(), 2, "der Klang bleibt im Kit");
    // Umsortieren: „Kick“ am Namen unter „Clap“ ziehen
    let (a, e) = (pr.lage().name_rect(0).center(), pr.lage().name_rect(1).center() + vec2(0.0, 12.0));
    pr.ziehen(a, e);
    assert_eq!(pr.muster().zeilen.iter().map(|z| z.name.clone()).collect::<Vec<_>>(), vec!["Clap", "Kick"]);
    // Umbenennen per Doppelklick: der Klang im Kit heißt danach genauso
    let name = pr.lage().name_rect(1).center();
    pr.doppelklick(name);
    pr.h.event(Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: STRG });
    pr.h.step();
    pr.h.event(Event::Text("Bum".into()));
    pr.h.step();
    pr.taste(Key::Enter, Modifiers::NONE);
    assert_eq!(pr.muster().zeilen[1].name, "Bum");
    assert_eq!(pr.app().projekt().spuren[0].drumkit.as_ref().unwrap().klang(36).unwrap().name, "Bum");
    // Anschlag-Bereich: Steps setzen, Zeile wählen, im Bereich ziehen ändert den Anschlag
    for nr in [0, 4] {
        let s = pr.step(1, nr);
        pr.klick(s);
    }
    assert!(pr.lage().anschlag.is_none());
    pr.klick_auf("Anschlag");
    let ar = pr.lage().anschlag.expect("Anschlag-Bereich offen");
    let x0 = pr.lage().step_rect(1, 0).center().x;
    let x4 = pr.lage().step_rect(1, 4).center().x;
    // Klick knapp über dem Boden: leise
    pr.klick(pos2(x0, ar.max.y - 14.0));
    let a0 = pr.muster().zeilen[1].anschlag(0).unwrap();
    assert!(a0 < 20, "unten = leise: {a0}");
    assert_eq!(pr.muster().zeilen[1].anschlag(4), Some(100), "andere Steps bleiben");
    // Linie von oben links nach unten rechts über beide Steps
    pr.ziehen(pos2(x0, ar.min.y + 12.0), pos2(x4, ar.center().y));
    let (a0, a4) = (pr.muster().zeilen[1].anschlag(0).unwrap(), pr.muster().zeilen[1].anschlag(4).unwrap());
    assert!(a0 > 110 && (50..80).contains(&a4), "Linie: {a0} {a4}");
    // Regler der Zeile: Lautstärke des Klangs im Kit (gilt für alle Muster der Spur)
    let r = pr.lage().regler_rect(1, 0).center();
    pr.ziehen(r, r + vec2(0.0, 30.0));
    let db = pr.app().projekt().spuren[0].drumkit.as_ref().unwrap().klang(36).unwrap().lautstaerke_db;
    assert!(db < -3.0 && db > -40.0, "leiser gedreht: {db} dB");
    // Klick auf den Namen wählt die Zeile und spielt sie als Note über die Spur an (st-m-05):
    // Die Spur zeigt Pegel, das Vorhören bleibt unbenutzt
    let name = pr.lage().name_rect(0).center();
    let spur_id = pr.app().projekt().spuren[0].id.clone();
    pr.klick(name);
    assert_eq!(pr.app().steps().zeile, Some(pr.muster().zeilen[0].id.clone()));
    let (mut spitze, mut vorhoeren) = (0f32, false);
    for _ in 0..200 {
        pr.h.step();
        let st = pr.app().status();
        vorhoeren |= st.vorhoeren.is_some();
        if let Some((_, pg)) = st.pegel.iter().find(|(id, _)| id == &spur_id) {
            spitze = spitze.max(pg.spitze[0]);
        }
        if spitze > 0.05 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(spitze > 0.05, "die Zeile klingt auf der Spur: Spitze {spitze}");
    assert!(!vorhoeren, "nicht über das Vorhören");
    pr.schritte(30);
    assert_eq!(pr.app().steps().angespielt(), None, "Note-Aus ist geschickt");
    // Entf im Step-Sequencer leert die gewählte Zeile und löscht nicht den Clip im Arrangement
    let s = pr.step(0, 3);
    pr.klick(s);
    assert_eq!(pr.steps(0), vec![3]);
    pr.taste(Key::Delete, Modifiers::NONE);
    assert!(pr.steps(0).is_empty());
    assert!(b::clip(pr.app().projekt(), &clip).is_some(), "der Clip bleibt");
}
