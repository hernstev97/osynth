//! af-60 (OSY-54, Stevens Antwort vom 1.12.2026): Linksklick- und Strg+Klick-Werkzeug stehen in
//! den Programmeinstellungen und überdauern den Neustart. Jede Wahl (Menü, Buchstabe im Menü,
//! T-Menü) wird gesichert; fehlt der Eintrag oder ist das gemerkte Werkzeug unbekannt, gelten
//! Zeiger und Marquee.
//!
//! Echte App mit simulierter Maus und Tastatur, Engine ohne Audio-Gerät (nie hörbar). Die
//! Einstellungsdatei liegt im Temp-Ordner (`OSYNTH_EINSTELLUNGEN`), nie in ~/.config; dazu der
//! Sandkasten (eigenes HOME).
mod pruefhilfe;
use eframe::egui::{Key, Modifiers};
use osynth::arrangement::Werkzeug;
use osynth::einstellungen;
use pruefhilfe::*;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

/// Sandkasten und eine eigene Einstellungsdatei. Die Variable gilt für den ganzen Prozess, die
/// Tests dieser Datei laufen deshalb nacheinander (Sperre).
fn einrichten() -> (MutexGuard<'static, ()>, tempfile::TempDir, PathBuf) {
    static SPERRE: Mutex<()> = Mutex::new(());
    let sperre = SPERRE.lock().unwrap_or_else(|e| e.into_inner());
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let datei = tmp.path().join("cfg").join("einstellungen.json");
    // SAFETY: unter der Sperre; kein anderer Test dieses Prozesses liest die Variable gerade
    unsafe { std::env::set_var(einstellungen::PFAD_VARIABLE, &datei) };
    (sperre, tmp, datei)
}

fn werkzeuge(a: &Pr) -> (Werkzeug, Werkzeug) {
    (a.app().arrangement().werkzeug, a.app().arrangement().werkzeug_strg)
}

/// Die beiden Einträge, wie sie in der Datei stehen.
fn in_der_datei(datei: &Path) -> (serde_json::Value, serde_json::Value) {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(datei).expect("Einstellungsdatei")).expect("JSON");
    (v["werkzeug_links"].clone(), v["werkzeug_strg"].clone())
}

#[test]
fn werkzeuge_ueberdauern_den_neustart() {
    let (_sperre, tmp, datei) = einrichten();
    // 1. erster Start ohne Datei: Zeiger und Marquee
    let mut a = starten(&tmp.path().join("a"));
    assert_eq!(werkzeuge(&a), (Werkzeug::Zeiger, Werkzeug::Marquee));
    // 2. beide Werkzeuge über die Menüs der Werkzeugleiste wählen
    a.klick_auf("Linksklick-Werkzeug");
    a.klick_auf("Schere");
    a.klick_auf("Strg+Klick-Werkzeug");
    a.klick_auf("Stumm");
    assert_eq!(werkzeuge(&a), (Werkzeug::Schere, Werkzeug::Stumm));
    // gleich gesichert (gesammelt nach 0,3 s), ohne Beenden
    a.warten(0.6);
    assert_eq!(in_der_datei(&datei), ("Schere".into(), "Stumm".into()));
    a.beenden();

    // 3. Neustart mit einem anderen Projekt: Die Werkzeuge gehören zum Programm
    let mut a = starten(&tmp.path().join("b"));
    assert_eq!(werkzeuge(&a), (Werkzeug::Schere, Werkzeug::Stumm), "nach dem Neustart");
    // die Knöpfe der Leiste zeigen sie auch (Tooltip nennt das Werkzeug)
    a.klick_auf("Linksklick-Werkzeug");
    assert!(a.app().arrangement().werkzeugmenue_offen());
    // 4. Buchstabe im offenen Menü: G = Kleben
    a.taste(Key::G, Modifiers::NONE);
    assert_eq!(werkzeuge(&a), (Werkzeug::Kleben, Werkzeug::Stumm));
    // 5. T-Menü an der Maus, R = Marquee; sofort beenden, ohne die 0,3 s abzuwarten
    a.spur("MIDI-Spur");
    let p = a.in_spur(0, 8.0);
    a.hin(p);
    a.taste(Key::T, Modifiers::NONE);
    assert!(a.app().arrangement().werkzeugmenue_offen(), "T öffnet das Werkzeugmenü");
    for an in [true, false] {
        a.h.event(eframe::egui::Event::Key { key: Key::R, physical_key: None, pressed: an, repeat: false, modifiers: Modifiers::NONE });
        a.h.step();
    }
    a.h.step();
    assert_eq!(werkzeuge(&a), (Werkzeug::Marquee, Werkzeug::Stumm));
    a.beenden();
    assert_eq!(in_der_datei(&datei), ("Marquee".into(), "Stumm".into()), "beim Beenden gesichert");

    // 6. noch ein Neustart
    let a = starten(&tmp.path().join("c"));
    assert_eq!(werkzeuge(&a), (Werkzeug::Marquee, Werkzeug::Stumm), "nach dem zweiten Neustart");
    a.beenden();
}

#[test]
fn alte_datei_und_unbekanntes_werkzeug() {
    let (_sperre, tmp, datei) = einrichten();
    std::fs::create_dir_all(datei.parent().unwrap()).unwrap();
    // 1. Datei von vor af-60 (ohne die Einträge): lädt weiter, es gelten Zeiger und Marquee
    std::fs::write(&datei, r#"{"kopfhoerer": false, "rechte_maustaste": "Stumm"}"#).unwrap();
    let a = starten(&tmp.path().join("a"));
    assert_eq!(werkzeuge(&a), (Werkzeug::Zeiger, Werkzeug::Marquee), "ohne Eintrag");
    assert!(!a.app().einstellungen().kopfhoerer, "die alte Datei ist geladen");
    assert_eq!(a.app().einstellungen().rechte_maustaste, Some(Werkzeug::Stumm));
    a.beenden();

    // 2. unbekanntes Werkzeug (Datei einer anderen Fassung) und Unsinn: Zeiger und Marquee, der
    //    Rest der Datei gilt weiter, nichts wird als beschädigt beiseitegelegt
    std::fs::write(&datei, r#"{"kopfhoerer": false, "rechte_maustaste": "Stumm", "werkzeug_links": "Radiergummi", "werkzeug_strg": 7}"#).unwrap();
    let mut a = starten(&tmp.path().join("b"));
    assert_eq!(werkzeuge(&a), (Werkzeug::Zeiger, Werkzeug::Marquee), "unbekanntes Werkzeug");
    assert!(!a.app().einstellungen().kopfhoerer, "der Rest der Datei gilt");
    assert_eq!(a.app().einstellungen().rechte_maustaste, Some(Werkzeug::Stumm));
    assert!(!datei.with_extension("json.kaputt").exists(), "die Datei gilt nicht als beschädigt");
    // 3. eine Wahl schreibt gültige Einträge, der Rest bleibt
    a.klick_auf("Strg+Klick-Werkzeug");
    a.klick_auf("Zoom");
    a.warten(0.6);
    // das Linksklick-Werkzeug wurde nie gewählt: kein Eintrag (gilt als Zeiger)
    assert_eq!(in_der_datei(&datei), (serde_json::Value::Null, "Zoom".into()));
    a.beenden();
    let a = starten(&tmp.path().join("c"));
    assert_eq!(werkzeuge(&a), (Werkzeug::Zeiger, Werkzeug::Zoom));
    assert!(!a.app().einstellungen().kopfhoerer);
    assert_eq!(a.app().einstellungen().rechte_maustaste, Some(Werkzeug::Stumm));
    a.beenden();
}
