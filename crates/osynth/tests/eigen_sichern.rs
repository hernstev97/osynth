//! OSY-29 (Paket Engine) mit der echten App (egui_kittest, Engine ohne Audio-Gerät, nie hörbar):
//! Sichern mit eigenen Geräten im Projekt wartet nicht auf Plugin-Zustände.
//!
//! Die Engine meldet eigene Geräte als laufende Plugins (`Status::plugins`), sie haben aber
//! keinen Zustand zum Holen: Ihre Einstellungen stehen im Projekt. Zählte die App sie beim
//! Sichern mit, wartete Strg+S jedes Mal die volle Frist (2 s) auf eine Antwort, die nie kommt.
//! Danach: `projekt.json` neu lesen, die Einstellungen der Geräte sind da.
mod hilfe;
use eframe::egui::{Key, Modifiers};
use osynth_engine::PluginZustand;
use osynth_modell::*;
use std::time::{Duration, Instant};

#[test]
fn sichern_mit_eigenen_geraeten_wartet_nicht() {
    let mut a = hilfe::app();
    assert!(a.app().engine().is_some(), "die App läuft ohne Engine");
    let mut ids = Vec::new();
    a.h.state_mut().einstellen(|p, _, _| {
        if p.spuren.is_empty() {
            p.spur_hinzufuegen("Audio", SpurArt::Audio);
        }
        let eq = p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        assert!(eq.eigen.as_mut().unwrap().setzen(eq_param::AUSGANG, -7.5));
        assert!(eq.eigen.as_mut().unwrap().setzen(eq_param::band(2, eq_param::FREQUENZ), 1800.0));
        ids.push(eq.id.clone());
        let komp = p.master.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
        assert!(komp.eigen.as_mut().unwrap().setzen(komp_param::SCHWELLE, -31.0));
        ids.push(komp.id.clone());
    });
    // die Engine meldet beide als laufend
    let t = Instant::now();
    while !ids.iter().all(|id| a.app().status().plugins.contains(&(id.clone(), PluginZustand::Laeuft))) {
        assert!(t.elapsed() < Duration::from_secs(10), "eigene Geräte laufen nicht: {:?}", a.app().status().plugins);
        a.schritte(1);
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(ids.iter().all(|id| a.app().engine().unwrap().geraet(id).is_some()));
    assert!(a.app().sitzung().ungespeichert());
    let vorher = a.app().sitzung().versionen().len();

    // Strg+S: die Version entsteht sofort, nicht erst nach der Frist für Plugin-Zustände
    let t = Instant::now();
    a.taste(Key::S, Modifiers::CTRL);
    while a.app().sitzung().versionen().len() == vorher && t.elapsed() < Duration::from_secs(5) {
        a.schritte(1);
        std::thread::sleep(Duration::from_millis(15));
    }
    let gewartet = t.elapsed();
    assert_eq!(a.app().sitzung().versionen().len(), vorher + 1, "Strg+S hat keine Version angelegt");
    assert!(gewartet < Duration::from_millis(1000), "Sichern hat {gewartet:?} auf Zustände eigener Geräte gewartet");
    assert!(!a.app().sitzung().ungespeichert());

    // Neu lesen (die laufende App hält die Sperre des Projekts): die Einstellungen sind da
    let ordner = a.app().sitzung().ordner().to_path_buf();
    let p = Projekt::aus_json(&std::fs::read_to_string(ordner.join("projekt.json")).unwrap()).expect("projekt.json lesen");
    let finden = |id: &str| p.plugins().find(|(_, g)| g.id == id).map(|(_, g)| g.eigen.clone().expect("eigenes Gerät")).expect("Gerät im Projekt");
    assert_eq!(finden(&ids[0]).wert(eq_param::AUSGANG), Some(-7.5));
    assert_eq!(finden(&ids[0]).wert(eq_param::band(2, eq_param::FREQUENZ)), Some(1800.0));
    assert_eq!(finden(&ids[1]).wert(komp_param::SCHWELLE), Some(-31.0));
    assert!(p.plugins().filter(|(_, g)| g.eigen.is_some()).all(|(_, g)| g.zustand.is_none() && g.parameter.is_empty()));
}
