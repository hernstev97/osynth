//! Rückfalltests für Projektwechsel (W2) und beschädigte Arbeitsdatei (W13c).
//! Läuft durch die echte App ohne Audio-Gerät (nie hörbar).
mod pruefhilfe;
use eframe::egui::{Key, Modifiers};
use osynth::arrangement::Werkzeug;
use osynth::einstellungen;
use osynth::sitzung::Sitzung;
use pruefhilfe::*;

#[test]
fn projektwechsel_setzt_exportziel_zurueck_und_behaelt_gemerkte_werkzeuge() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let cfg = tmp.path().join("cfg").join("einstellungen.json");
    // SAFETY: eigener Testprozess
    unsafe { std::env::set_var(einstellungen::PFAD_VARIABLE, &cfg) };

    // Zwei getrennte Projekte anlegen und Projekt B in „Zuletzt“ merken
    let pfad_b = tmp.path().join("ProjektB");
    {
        let mut sb = Sitzung::neu(&pfad_b, "Projekt B").unwrap();
        sb.speichern(Some("Start B")).unwrap();
    }
    osynth::sitzung::zuletzt_merken(&pfad_b).unwrap();

    let mut pr = starten(tmp.path());
    // Linksklick-Werkzeug auf Schere stellen (af-60 merkt es in den Einstellungen)
    pr.h.state_mut().arrangement_mut().werkzeug = Werkzeug::Schere;
    pr.schritte(4);
    assert_eq!(pr.app().einstellungen().werkzeug_links(), Werkzeug::Schere);

    // Export-Dialog öffnen (merkt Ziel im alten Projekt) und mit Esc wieder schließen
    pr.taste(Key::B, STRG);
    pr.schritte(3);
    assert!(pr.app().export_ziel().is_some(), "Export-Dialog hat Ziel gesetzt");
    pr.taste(Key::Escape, Modifiers::NONE);
    pr.schritte(3);

    // Projekt über das Projektmenü → „Zuletzt“ → „ProjektB“ wechseln
    use egui_kittest::kittest::Queryable;
    let menue = pr.h.query_all_by_label_contains("Projektmenü").last().expect("Projektmenü fehlt").rect().center();
    pr.klick(menue);
    pr.klick_auf("ProjektB");
    pr.bis(5.0, "Projekt B geladen", |a| a.projekt().titel == "Projekt B");

    // W2: Export-Ziel vom alten Projekt wurde zurückgesetzt, gemerkte Werkzeuge bleiben erhalten!
    assert_eq!(pr.app().export_ziel(), None, "W2: Export-Ziel aus altem Projekt blieb stehen");
    assert_eq!(
        pr.app().arrangement().werkzeug,
        Werkzeug::Schere,
        "W2: gemerktes Linksklick-Werkzeug wurde beim Projektwechsel zurückgesetzt"
    );
    assert_eq!(pr.app().einstellungen().werkzeug_links(), Werkzeug::Schere);
}

#[test]
fn beschaedigte_projekt_json_erholt_sich_aus_letzter_version() {
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("Rettung");
    {
        let mut s = Sitzung::neu(&ordner, "Rettung").unwrap();
        s.projekt.tempo = 132.0;
        s.speichern(Some("Gesichert")).unwrap();
    }
    // Arbeitsdatei projekt.json absichtlich abschneiden/zerstören
    std::fs::write(ordner.join("projekt.json"), "{ kaputt").unwrap();

    // W13c: Öffnen muss sich aus der letzten Version retten und die kaputte Datei sichern
    let s = Sitzung::oeffnen(&ordner).expect("Sitzung muss aus letzter Version gerettet werden");
    assert_eq!(s.projekt.titel, "Rettung");
    assert_eq!(s.projekt.tempo, 132.0);
    assert!(ordner.join("projekt.json.kaputt").exists(), "kaputte Datei wurde nicht gesichert");
}
