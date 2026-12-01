//! OSY-17: Eingang je Spur im Kanalzug des Reiters „Geräte“ wählen, mit simulierter Maus.
//! Engine ohne Audio-Gerät (nie hörbar); die Geräteliste ist vorgegeben (Stevens Rechner).
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use osynth::zustand::Auswahl;
use osynth::{eingangswahl, geraete, theme};
use osynth_engine::{Engine, Konfig, Status};
use osynth_modell::{Eingang, Projekt, SpurArt};

struct Zustand {
    projekt: Projekt,
    engine: Engine,
    auswahl: Auswahl,
}

fn aufbauen(art: SpurArt, geraete_da: bool) -> Harness<'static, Zustand> {
    let mut projekt = Projekt::neu("T", 120.0);
    let id = projekt.spur_hinzufuegen("Gitarre", art).id.clone();
    let engine = Engine::ohne_audio(
        Konfig { client_name: "test".into(), verbinden: false, ausgang_db: -30.0, ..Default::default() },
        Box::new(|_s: &osynth_modell::SampleVerweis| std::path::PathBuf::new()),
    );
    let auswahl = Auswahl { spur: Some(id), ..Default::default() };
    let mut h = Harness::builder()
        .with_size(vec2(1400.0, 420.0))
        .with_context_setup(move |ctx| {
            theme::einrichten(ctx);
            if geraete_da {
                eingangswahl::vorgeben(ctx, eingangswahl::beispiel_geraete());
            }
        })
        .build_ui_state(|ui, z: &mut Zustand| geraete::geraete(ui, &mut z.projekt, &Status::default(), &z.engine, &mut z.auswahl), Zustand { projekt, engine, auswahl });
    h.step();
    h
}

fn klick(h: &mut Harness<Zustand>, p: Pos2) {
    h.event(Event::PointerMoved(p));
    h.step();
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.step();
    h.step();
}

fn knopf(h: &Harness<Zustand>, text: &str) -> Pos2 {
    h.query_by_label_contains(text).unwrap_or_else(|| panic!("„{text}“ nicht gefunden")).rect().center()
}

fn eingang(h: &Harness<Zustand>) -> Eingang {
    h.state().projekt.spuren[0].eingang.clone()
}

#[test]
fn ohne_audio_zeigt_kein_audio() {
    let mut h = aufbauen(SpurArt::Audio, false);
    let p = knopf(&h, "Eingang: Kein Audio");
    klick(&mut h, p);
    assert!(h.query_by_label_contains("nicht mit dem Audio-Server").is_some(), "Hinweis statt leerer Liste");
    assert_eq!(eingang(&h), Eingang::Standard, "nichts verändert");
}

#[test]
fn audio_eingang_waehlen() {
    let mut h = aufbauen(SpurArt::Audio, true);
    // Standard = Eingang 1–2 (am Komplete Audio 6, nicht am Onboard-Audio)
    let p = knopf(&h, "Eingang: Eingang 1–2");
    klick(&mut h, p);
    // Menü: Gerätegruppen, Stereopaare und einzelne Eingänge
    assert!(h.query_by_label("Eingang 5–6").is_some());
    assert!(h.query_by_label("Eingang 8").is_some(), "Onboard-Audio steht hinten");
    let p = h.query_by_label("Eingang 3").expect("Eingang 3").rect().center();
    klick(&mut h, p);
    assert_eq!(eingang(&h), Eingang::Audio { erster: 2, stereo: false });
    assert!(h.query_by_label("Eingang: Eingang 3").is_some(), "Feld zeigt die Wahl");
    // wieder ein Paar
    let p = knopf(&h, "Eingang: Eingang 3");
    klick(&mut h, p);
    let p = knopf(&h, "Eingang 7–8");
    klick(&mut h, p);
    assert_eq!(eingang(&h), Eingang::Audio { erster: 6, stereo: true });
}

#[test]
fn midi_port_und_kanal_waehlen() {
    let mut h = aufbauen(SpurArt::Midi, true);
    let p = knopf(&h, "Eingang: Alle MIDI");
    klick(&mut h, p);
    // ausgeschalteter Eingang ist nicht wählbar
    let virt = knopf(&h, "Virtual Raw MIDI");
    klick(&mut h, virt);
    assert_eq!(eingang(&h), Eingang::Standard);
    let p = knopf(&h, "Komplete Audio 6 MK2 · MIDI 1");
    klick(&mut h, p);
    assert_eq!(eingang(&h), Eingang::Midi { port: "Midi-Bridge:Komplete Audio 6 MK2: MIDI 1 (capture)".into(), kanal: None });
    // Kanal 10 dazu
    let p = knopf(&h, "Eingang: Komplete Audio 6 MK2 · MIDI 1");
    klick(&mut h, p);
    let zehn = h.query_all_by_label("10").last().expect("Kanal 10").rect().center();
    klick(&mut h, zehn);
    assert_eq!(eingang(&h), Eingang::Midi { port: "Midi-Bridge:Komplete Audio 6 MK2: MIDI 1 (capture)".into(), kanal: Some(10) });
    // zurück auf alle Ports, Kanal bleibt
    let alle = knopf(&h, "Alle MIDI-Eingänge");
    klick(&mut h, alle);
    assert_eq!(eingang(&h), Eingang::Midi { port: String::new(), kanal: Some(10) });
    let p = knopf(&h, "Eingang: Alle MIDI · K10");
    klick(&mut h, p);
    let alle_k = h.query_all_by_label("Alle").last().expect("Kanal Alle").rect().center();
    klick(&mut h, alle_k);
    assert_eq!(eingang(&h), Eingang::Standard);
}

// ---------------------------------------------------------------------------------------
// af-32 (OSY-16/OSY-17): abgezogenes Keyboard fällt auf „Alle MIDI-Eingänge“ zurück
// ---------------------------------------------------------------------------------------

const KEYSTEP: &str = "Midi-Bridge:Arturia KeyStep 37:Arturia KeyStep 37 MIDI 1 (capture)";

/// Geräteliste wie auf Stevens Rechner, wahlweise mit dem KeyStep.
fn geraete_mit(keystep: bool) -> osynth_engine::Geraete {
    let mut g = eingangswahl::beispiel_geraete();
    if keystep {
        g.midi_ein.push((osynth_engine::port_lesbar(KEYSTEP), true));
    }
    g
}

fn label(h: &Harness<Zustand>) -> String {
    h.query_by_label_contains("Eingang: ").map(|n| n.accesskit_node().label().unwrap_or_default()).expect("Eingangsfeld")
}

/// Die Spur hat das KeyStep gewählt (Kanal 2), das KeyStep ist abgezogen: Das Feld zeigt
/// „Alle MIDI“ mit dem Hinweis auf das fehlende Gerät, das Projekt bleibt unverändert.
/// Steckt es wieder, zeigt das Feld wieder das KeyStep.
#[test]
fn abgezogenes_keyboard_zeigt_alle_midi() {
    let mut h = aufbauen(SpurArt::Midi, true);
    let wahl = Eingang::Midi { port: KEYSTEP.into(), kanal: Some(2) };
    h.state_mut().projekt.spuren[0].eingang = wahl.clone();
    let vorher = h.state().projekt.clone();
    eingangswahl::vorgeben(&h.ctx, geraete_mit(false));
    h.step();
    h.step();
    let l = label(&h);
    assert!(l.starts_with("Eingang: Alle MIDI · K2"), "Feld zeigt nicht den Rückfall: „{l}“");
    assert!(l.contains("Arturia KeyStep 37") && l.contains("fehlt"), "kein Hinweis auf das fehlende Gerät: „{l}“");
    assert!(!l.contains("(fehlt)"), "alte Anzeige: „{l}“");
    assert_eq!(h.state().projekt, vorher, "das Projekt wird nicht umgeschrieben");
    // Menü: Die Wahl steht weiter da (mit Haken, als fehlend), dazu der Hinweis
    let p = knopf(&h, "Eingang: Alle MIDI");
    klick(&mut h, p);
    assert!(h.query_by_label_contains("Arturia KeyStep 37 · Arturia KeyStep 37 MIDI 1 (fehlt)").is_some(), "die gewählte Quelle steht nicht mehr im Menü");
    assert!(h.query_by_label_contains("hört die Spur auf alle MIDI-Eingänge").is_some(), "Hinweis im Menü fehlt");
    assert_eq!(h.state().projekt, vorher, "Menü öffnen ändert nichts");
    // Keyboard wieder eingesteckt: wieder nur dieses, kein Hinweis mehr
    eingangswahl::vorgeben(&h.ctx, geraete_mit(true));
    h.step();
    h.step();
    let l = label(&h);
    assert_eq!(l, "Eingang: Arturia KeyStep 37 · Arturia KeyStep 37 MIDI 1 · K2");
    assert!(h.query_by_label_contains("hört die Spur auf alle MIDI-Eingänge").is_none());
    assert_eq!(h.state().projekt, vorher);
}

/// Audiospuren mit fehlendem Eingang bleiben unverändert: „(fehlt)“.
#[test]
fn audio_eingang_fehlt_bleibt() {
    let mut h = aufbauen(SpurArt::Audio, true);
    h.state_mut().projekt.spuren[0].eingang = Eingang::Audio { erster: 10, stereo: true };
    h.step();
    h.step();
    assert_eq!(label(&h), "Eingang: Eingang 11–12 (fehlt)");
}

/// Ein Eingang, der da ist, aber in den Einstellungen ausgeschaltet, zeigt weiter „(aus)“.
#[test]
fn ausgeschalteter_midi_eingang_bleibt() {
    let mut h = aufbauen(SpurArt::Midi, true);
    h.state_mut().projekt.spuren[0].eingang = Eingang::Midi { port: "Midi-Bridge:Virtual Raw MIDI 0-0:VirMIDI 0-0 (capture)".into(), kanal: None };
    h.step();
    h.step();
    assert!(label(&h).ends_with("(aus)"), "{}", label(&h));
}

/// Dieselbe Geräteliste in der Engine (Prüfstand, offline): Solange das gewählte KeyStep fehlt,
/// kommen die Noten der anderen Geräte auf der Spur an (der Kanal-Filter bleibt wirksam); ist
/// es wieder da, nur noch seine.
#[test]
fn abgezogenes_keyboard_hoert_alle_eingaenge() {
    use osynth_engine::{Befehl, Ereignis, MidiEin, PruefOptionen, Pruefstand};
    use std::time::{Duration, Instant};
    let tmp = tempfile::tempdir().unwrap();
    let mut p = Projekt::neu("T", 120.0);
    p.metronom.einzaehler_takte = 0;
    let s = p.spur_hinzufuegen("Keys", SpurArt::Midi);
    s.aufnahme = true;
    s.eingang = Eingang::Midi { port: KEYSTEP.into(), kanal: Some(2) };
    let id = s.id.clone();
    let mut ps = Pruefstand::mit(48000, Box::new(|_s: &osynth_modell::SampleVerweis| std::path::PathBuf::new()), PruefOptionen { aufnahme_ordner: Some(tmp.path().to_path_buf()), metronom: false, ..Default::default() });
    // Verkabelung wie der Treiber sie meldet: angeschaltete Ports der Reihe nach auf den Quellen
    let verkabeln = |ps: &mut Pruefstand, g: &osynth_engine::Geraete| -> Vec<Option<String>> {
        let quellen: Vec<Option<String>> = g.midi_ein.iter().filter(|(_, an)| *an).map(|(p, _)| Some(p.name.clone())).collect();
        ps.midi_vorhanden_setzen(g.midi_ein.iter().map(|(p, _)| p.name.clone()).collect());
        ps.midi_quellen_setzen(quellen.clone());
        quellen
    };
    // ein Take: je Quelle eine Note auf Kanal 2 (Ton 60 + Quelle) und eine auf Kanal 1 (Ton 40 + Quelle)
    let take = |ps: &mut Pruefstand, quellen: usize| -> Vec<u8> {
        ps.befehl(Befehl::Aufnahme);
        ps.pflegen();
        let mut l = vec![0f32; 128];
        let mut r = vec![0f32; 128];
        for b in 0..120usize {
            let midi: Vec<MidiEin> = match b {
                10 => (0..quellen as u8).flat_map(|q| [MidiEin { offset: 0, daten: [0x91, 60 + q, 100], quelle: q }, MidiEin { offset: 1, daten: [0x90, 40 + q, 100], quelle: q }]).collect(),
                40 => (0..quellen as u8).flat_map(|q| [MidiEin { offset: 0, daten: [0x81, 60 + q, 0], quelle: q }, MidiEin { offset: 1, daten: [0x80, 40 + q, 0], quelle: q }]).collect(),
                _ => vec![],
            };
            ps.block_mit(&[], &midi, &mut l, &mut r);
        }
        ps.befehl(Befehl::Stop);
        let t0 = Instant::now();
        let mut toene: Option<Vec<u8>> = None;
        while toene.is_none() && t0.elapsed() < Duration::from_secs(3) {
            ps.block(&mut l, &mut r);
            for e in ps.ereignisse() {
                if let Ereignis::MidiAufgenommen { spur_id, noten, .. } = e
                    && spur_id == id
                {
                    let mut t: Vec<u8> = noten.iter().map(|n| n.tonhoehe).collect();
                    t.sort();
                    toene = Some(t);
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        toene.unwrap_or_default()
    };

    // 1. KeyStep abgezogen: drei Geräte an (Komplete, Midi Through, BLE), ihre Noten kommen an
    let q = verkabeln(&mut ps, &geraete_mit(false));
    assert_eq!(q.len(), 3);
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    assert_eq!(take(&mut ps, 3), vec![60, 61, 62], "abgezogen: Noten aller Geräte auf Kanal 2, keine von Kanal 1");

    // 2. KeyStep wieder da (Quelle 3): nur noch seine Noten
    let q = verkabeln(&mut ps, &geraete_mit(true));
    assert_eq!(q.iter().position(|x| x.as_deref() == Some(KEYSTEP)), Some(3));
    ps.pflegen();
    assert_eq!(take(&mut ps, 4), vec![63], "wieder da: nur das KeyStep");

    // 3. noch einmal abgezogen: wieder alle
    verkabeln(&mut ps, &geraete_mit(false));
    ps.pflegen();
    assert_eq!(take(&mut ps, 3), vec![60, 61, 62]);
}
