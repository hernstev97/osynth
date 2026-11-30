//! OSY-16: Einstellungen-Dialog mit simulierter Maus und Tastatur (Stevens Entscheidung B):
//! öffnen über Strg+, und die Kopfzeile, Kopfhörer-Modus, MIDI-Eingänge, Ausgang, Kürzel mit
//! Konflikt; die Datei überlebt den Neustart. Echte App, Engine ohne Audio-Gerät (nie hörbar).
//! Die Einstellungsdatei liegt im Temp-Ordner (`OSYNTH_EINSTELLUNGEN`), nie in ~/.config.
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::einstellungen_dialog::Reiter;
use osynth::tasten::{self, Taste};
use osynth::{einstellungen, eingangswahl, theme};
use std::path::Path;
use std::time::{Duration, Instant};

fn app(ordner: &Path, geraete: bool) -> Harness<'static, App> {
    let app = App::aufbauen(&egui::Context::default(), None, Start::Vorfuehrung { ordner: ordner.join("Projekt"), mitschnitt: ordner.join("ton.wav") });
    let mut h = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_context_setup(move |ctx| {
            theme::einrichten(ctx);
            if geraete {
                eingangswahl::vorgeben(ctx, eingangswahl::beispiel_geraete());
            }
        })
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    schritte(&mut h, 0.1);
    h
}

fn schritte(h: &mut Harness<App>, s: f64) {
    let ende = Instant::now() + Duration::from_secs_f64(s);
    loop {
        h.step();
        if Instant::now() >= ende {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn taste(h: &mut Harness<App>, key: Key, modifiers: Modifiers) {
    for gedrueckt in [true, false] {
        h.event(Event::Key { key, physical_key: None, pressed: gedrueckt, repeat: false, modifiers });
        h.step();
    }
    h.step();
}

fn klick_auf(h: &mut Harness<App>, p: Pos2) {
    h.event(Event::PointerMoved(p));
    h.step();
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.step();
    h.step();
}

fn klick(h: &mut Harness<App>, label: &str) {
    let p = h.query_all_by_label_contains(label).last().unwrap_or_else(|| panic!("„{label}“ nicht gefunden")).rect().center();
    klick_auf(h, p);
}

/// Reiter links (genauer Name, „Audio“ steckt auch in anderen Beschriftungen)
fn reiter(h: &mut Harness<App>, name: &str) {
    let p = h.query_all_by_label(name).last().unwrap_or_else(|| panic!("Reiter „{name}“ fehlt")).rect().center();
    klick_auf(h, p);
}

fn datei() -> einstellungen::Einstellungen {
    let (e, f) = einstellungen::laden(&einstellungen::pfad());
    assert!(f.is_none(), "{f:?}");
    e
}

#[test]
fn einstellungen_bedienen() {
    let tmp = tempfile::tempdir().unwrap();
    // SAFETY: nur dieser Test in diesem Prozess liest oder setzt die Variable
    unsafe { std::env::set_var(einstellungen::PFAD_VARIABLE, tmp.path().join("cfg").join("einstellungen.json")) };
    let mut h = app(tmp.path(), false);
    assert!(h.state().einstellungen().kopfhoerer, "Standard: Kopfhörer-Modus an");

    // 1. Strg+, öffnet (Reiter Allgemein), Esc schließt
    taste(&mut h, Key::Comma, Modifiers::CTRL);
    assert_eq!(h.state().einstellungen_dialog(), Some(Reiter::Allgemein));
    assert!(h.query_by_label("Audio").is_some(), "Reiterliste links");
    taste(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(h.state().einstellungen_dialog(), None);
    // Leertaste im offenen Dialog spielt nicht ab
    taste(&mut h, Key::Comma, Modifiers::CTRL);
    taste(&mut h, Key::Space, Modifiers::NONE);
    schritte(&mut h, 0.2);
    assert!(!h.state().status().spielt);

    // 2. Klick auf „48 kHz · Puffer …“ in der Kopfzeile: Reiter Audio. Ohne Audio-Gerät:
    //    „Nicht verbunden“ mit „Neu verbinden“ statt leerer Listen
    klick(&mut h, "Einstellungen schließen");
    assert_eq!(h.state().einstellungen_dialog(), None);
    klick(&mut h, "Audio-Einstellungen");
    assert_eq!(h.state().einstellungen_dialog(), Some(Reiter::Audio));
    assert!(h.query_by_label_contains("Neu verbinden").is_some());

    // 3. Kopfhörer-Modus aus: Engine, Einstellungen und (gesammelt) die Datei
    klick(&mut h, "Kopfhörer-Modus");
    schritte(&mut h, 0.5);
    assert!(!h.state().einstellungen().kopfhoerer);
    assert!(!h.state().status().kopfhoerer, "Engine hat den Deckel abgeschaltet");
    assert!(!datei().kopfhoerer, "in der Datei");

    // 4. Kürzel: Metronom auf Strg+M
    reiter(&mut h, "Kürzel");
    assert_eq!(h.state().einstellungen_dialog(), Some(Reiter::Kuerzel));
    klick(&mut h, "Kürzel Metronom an/aus: K");
    assert!(h.query_by_label_contains("Taste drücken").is_some());
    taste(&mut h, Key::M, Modifiers::CTRL);
    assert_eq!(tasten::text(Taste::Metronom), "Strg+M");
    schritte(&mut h, 0.4);
    assert_eq!(datei().kuerzel.get("Metronom"), Some(&vec!["Strg+M".to_string()]));
    // Konflikt: C gehört Cycle → Nachfrage, Ersetzen
    klick(&mut h, "Kürzel Metronom an/aus: Strg+M");
    taste(&mut h, Key::C, Modifiers::NONE);
    assert!(h.query_by_label_contains("gehört schon zu „Cycle an/aus“").is_some(), "Nachfrage bei belegter Taste");
    assert_eq!(tasten::text(Taste::Metronom), "Strg+M", "erst nach Ersetzen");
    klick(&mut h, "Ersetzen");
    assert_eq!(tasten::text(Taste::Metronom), "C");
    assert_eq!(tasten::text(Taste::Cycle), "", "Cycle hat C abgegeben");
    // zurück auf Strg+M (Cycle bleibt ohne), dann ausprobieren
    klick(&mut h, "Kürzel Metronom an/aus: C");
    taste(&mut h, Key::M, Modifiers::CTRL);
    klick(&mut h, "Kürzel Cycle an/aus");
    taste(&mut h, Key::C, Modifiers::NONE);
    assert_eq!(tasten::text(Taste::Cycle), "C");
    taste(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(h.state().einstellungen_dialog(), None);
    let m = h.state().projekt().metronom.an;
    taste(&mut h, Key::K, Modifiers::NONE);
    assert_eq!(h.state().projekt().metronom.an, m, "K ist frei");
    taste(&mut h, Key::M, Modifiers::CTRL);
    assert_eq!(h.state().projekt().metronom.an, !m, "Strg+M schaltet das Metronom");
    schritte(&mut h, 0.4);
    drop(h);

    // 5. Neustart: Datei wird gelesen, Kopfhörer bleibt aus, Kürzel bleiben
    let tmp2 = tempfile::tempdir().unwrap();
    let mut h = app(tmp2.path(), true);
    schritte(&mut h, 0.3);
    assert!(!h.state().einstellungen().kopfhoerer);
    assert!(!h.state().status().kopfhoerer, "Engine startet ohne Deckel");
    assert_eq!(tasten::text(Taste::Metronom), "Strg+M");

    // 6. Alle zurücksetzen
    taste(&mut h, Key::Comma, Modifiers::CTRL);
    assert_eq!(h.state().einstellungen_dialog(), Some(Reiter::Allgemein));
    reiter(&mut h, "Kürzel");
    klick(&mut h, "Alle zurücksetzen");
    assert_eq!(tasten::text(Taste::Metronom), "K");
    assert!(h.state().einstellungen().kuerzel.is_empty());

    // 7. MIDI (Geräteliste vorgegeben): Midi Through aus
    reiter(&mut h, "MIDI");
    klick(&mut h, "Midi Through · Port-0");
    assert_eq!(h.state().einstellungen().midi.aus, ["Midi-Bridge:Midi Through: Port-0 (capture)"]);
    klick(&mut h, "Midi Through · Port-0");
    assert!(h.state().einstellungen().midi.aus.is_empty());

    // 8. Audio: Ausgang 3–4 am Komplete Audio 6, Eingangsgerät Onboard
    reiter(&mut h, "Audio");
    klick(&mut h, "Ausgang: Komplete Audio 6 MK2 · 1–2");
    klick(&mut h, "Komplete Audio 6 MK2 · 3–4");
    assert_eq!(
        h.state().einstellungen().audio.ausgang,
        Some(["Komplete Audio 6 MK2 Analog Stereo 1/2:playback_AUX0".to_string(), "Komplete Audio 6 MK2 Analog Stereo 1/2:playback_AUX1".to_string()])
    );
    klick(&mut h, "Eingangsgerät: Wie Ausgang");
    klick(&mut h, "Internes Audio Pro");
    assert_eq!(h.state().einstellungen().audio.eingangsgeraet.as_deref(), Some("Internes Audio Pro"));
    // Puffer: ohne Audio-Gerät gespeichert (wirkt beim nächsten Verbinden), Meldung statt Absturz
    klick(&mut h, "Puffergröße");
    klick(&mut h, "256 Samples");
    assert_eq!(h.state().einstellungen().audio.puffer, Some(256));
    schritte(&mut h, 0.4);
    let d = datei();
    assert_eq!(d.audio.puffer, Some(256));
    assert_eq!(d.audio.eingangsgeraet.as_deref(), Some("Internes Audio Pro"));
}
