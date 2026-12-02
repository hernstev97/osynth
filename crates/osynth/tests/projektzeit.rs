//! OSY-107: Projektzeit wie der Projekttimer in FL Studio. Zwei Zähler je Projekt (geöffnet,
//! gearbeitet), abgelegt im Projektordner neben den Versionen, angezeigt nur im Projektmenü.
//! Echte App ohne Audio-Gerät (nie hörbar), im Sandkasten.
mod pruefhilfe;

use eframe::egui;
use egui_kittest::kittest::Queryable;
use osynth::projektzeit::LEERLAUF_SCHWELLE;
use osynth::sitzung::Sitzung;
use projektstand::Arbeitszeit;
use pruefhilfe::*;
use std::time::{Duration, Instant};

fn s(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// Zählen, Speichern, Laden: Die Zeit läuft über Versionen und Neustarts fort, und sie macht
/// das Projekt nicht „ungesichert“.
#[test]
fn zeit_laeuft_ueber_versionen_und_neustarts_fort() {
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("Zeit");
    let t0 = Instant::now();
    {
        let mut sz = Sitzung::neu(&ordner, "Zeit").unwrap();
        assert_eq!(sz.projektzeit(), Arbeitszeit::default());
        sz.zeit_tick(t0, true);
        sz.zeit_tick(t0 + s(90), true);
        assert_eq!(sz.projektzeit(), Arbeitszeit { geoeffnet_s: 90, aktiv_s: 60 });
        // die Uhr allein ist keine Änderung am Projekt: keine Version, kein Punkt am Sichern-Knopf
        assert!(!sz.ungespeichert());
        assert_eq!(sz.speichern(None).unwrap(), None);
        assert!(sz.aenderungen().is_empty());
        // erste Version
        sz.projekt.tempo = 128.0;
        assert_eq!(sz.speichern(None).unwrap(), Some(1));
        assert_eq!(sz.speicher().arbeitszeit(), Arbeitszeit { geoeffnet_s: 90, aktiv_s: 60 }, "mit der Version geschrieben");
        // weiterarbeiten, zweite Version
        sz.zeit_tick(t0 + s(100), true);
        sz.projekt.tempo = 140.0;
        assert_eq!(sz.speichern(None).unwrap(), Some(2));
        assert_eq!(sz.projektzeit(), Arbeitszeit { geoeffnet_s: 100, aktiv_s: 70 });
        // noch 20 s bis zum Schließen, ohne Speichern
        sz.zeit_tick(t0 + s(120), false);
    }
    // Neustart: Das Schließen hat den letzten Stand geschrieben
    let mut sz = Sitzung::oeffnen(&ordner).unwrap();
    assert_eq!(sz.projektzeit(), Arbeitszeit { geoeffnet_s: 120, aktiv_s: 90 });
    assert!(sz.wiederherstellbar().is_none(), "die Uhr löst keine Wiederherstellen-Frage aus");
    assert!(!sz.ungespeichert());
    // alte Version wiederherstellen: Das Tempo geht zurück, die Uhr nicht
    let t1 = Instant::now();
    sz.zeit_tick(t1, true);
    sz.zeit_tick(t1 + s(10), true);
    sz.wiederherstellen(1).unwrap();
    assert_eq!(sz.projekt.tempo, 128.0);
    assert_eq!(sz.projektzeit(), Arbeitszeit { geoeffnet_s: 130, aktiv_s: 100 });
    assert_eq!(sz.speicher().arbeitszeit(), Arbeitszeit { geoeffnet_s: 130, aktiv_s: 100 });
    // „Nicht sichern“ wirft Änderungen weg, nicht die Zeit
    sz.projekt.tempo = 90.0;
    sz.zeit_tick(t1 + s(20), true);
    sz.aenderungen_verwerfen().unwrap();
    assert_eq!(sz.projektzeit(), Arbeitszeit { geoeffnet_s: 140, aktiv_s: 110 });
    drop(sz);
    assert_eq!(Sitzung::oeffnen(&ordner).unwrap().projektzeit(), Arbeitszeit { geoeffnet_s: 140, aktiv_s: 110 });
}

/// Die Autosicherung schreibt die Zeit auch dann, wenn sich am Projekt nichts geändert hat:
/// Nach einem Absturz fehlen höchstens 30 Sekunden.
#[test]
fn autosicherung_schreibt_die_zeit_auch_ohne_aenderung() {
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("Zeit");
    let mut sz = Sitzung::neu(&ordner, "Zeit").unwrap();
    let t0 = Instant::now();
    sz.zeit_tick(t0, true);
    sz.zeit_tick(t0 + s(45), true);
    assert_eq!(sz.speicher().arbeitszeit(), Arbeitszeit::default(), "noch nichts geschrieben");
    assert!(!sz.autosichern().unwrap(), "am Projekt hat sich nichts geändert");
    assert_eq!(sz.speicher().arbeitszeit(), Arbeitszeit { geoeffnet_s: 45, aktiv_s: 45 });
    // wie nach einem Absturz: Die Sitzung endet, ohne aufzuräumen
    sz.zeit_tick(t0 + s(60), true);
    std::mem::forget(sz);
    let gelesen = projektstand::Projektspeicher::oeffnen(&ordner).unwrap().arbeitszeit();
    assert_eq!(gelesen, Arbeitszeit { geoeffnet_s: 45, aktiv_s: 45 });
}

/// Eine unlesbare Zeitdatei hält das Öffnen nicht auf und wird nicht still überschrieben.
#[test]
fn kaputte_zeitdatei_oeffnet_trotzdem() {
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("Zeit");
    let datei = {
        let mut sz = Sitzung::neu(&ordner, "Zeit").unwrap();
        sz.projekt.tempo = 99.0;
        sz.speichern(None).unwrap();
        sz.speicher().arbeitszeit_datei()
    };
    std::fs::write(&datei, b"das ist kein JSON").unwrap();
    let sz = Sitzung::oeffnen(&ordner).expect("öffnet trotz kaputter Zeitdatei");
    assert_eq!(sz.projekt.tempo, 99.0);
    assert_eq!(sz.projektzeit(), Arbeitszeit::default());
    assert_eq!(std::fs::read(datei.with_extension("json.kaputt")).unwrap(), b"das ist kein JSON");
}

/// In der App: Leerlauf zählt nicht, eine Eingabe zählt, und die Anzeige steht nur im
/// Projektmenü.
#[test]
fn app_zaehlt_eingaben_und_zeigt_die_zeit_nur_im_projektmenue() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten(tmp.path());
    // Leerlauf: Bilder ohne Eingabe, nichts läuft
    pr.schritte(5);
    assert!(!pr.app().sitzung().zeit_arbeitet(Instant::now() + LEERLAUF_SCHWELLE), "ohne Eingabe läuft die Frist ab");
    let vorher = pr.app().sitzung().projektzeit();
    assert_eq!(vorher.aktiv_s, 0, "im Leerlauf wird nichts als gearbeitet gezählt");
    let aenderungen_vorher = pr.app().sitzung().aenderungen();
    // die Kopfzeile zeigt die Zeit nicht
    assert!(!pr.gibt_es("Geöffnet: 0:00:00") && pr.h.query_all_by_label_contains("Gearbeitet").next().is_none(), "Kopfzeile bleibt unverändert");
    // eine Mausbewegung ist eine Eingabe: „Gearbeitet“ läuft eine Minute weiter
    pr.hin(egui::pos2(900.0, 500.0));
    let jetzt = Instant::now();
    assert!(pr.app().sitzung().zeit_arbeitet(jetzt));
    assert!(pr.app().sitzung().zeit_arbeitet(jetzt + LEERLAUF_SCHWELLE - s(1)));
    assert!(!pr.app().sitzung().zeit_arbeitet(jetzt + LEERLAUF_SCHWELLE + s(1)));
    // zwei Stunden später (die Uhr vorstellen statt warten): geöffnet zählt, gearbeitet nur die Minute
    pr.h.state_mut().sitzung_mut().zeit_tick(jetzt + s(7200), false);
    let stand = pr.app().sitzung().projektzeit();
    assert_eq!(stand.geoeffnet_s, 7200);
    assert_eq!(stand.aktiv_s, LEERLAUF_SCHWELLE.as_secs());
    // Projektmenü: Klick auf den Projektnamen links oben
    pr.klick(egui::pos2(142.0, osynth::theme::KOPF_H / 2.0));
    assert!(pr.gibt_es("Projektzeit"), "Abschnitt „Projektzeit“ fehlt im Projektmenü");
    let geoeffnet = pr.wo("Geöffnet: 2:00:00");
    let gearbeitet = pr.wo("Gearbeitet: 0:01:00");
    let name = pr.wo("Projektname");
    let beenden = pr.wo("OSYNTH beenden");
    assert!(name.y < geoeffnet.y && geoeffnet.y < gearbeitet.y && gearbeitet.y < beenden.y, "unter dem Projektnamen, über „OSYNTH beenden“");
    // die Uhr hat das Projekt nicht verändert
    assert_eq!(pr.app().sitzung().aenderungen(), aenderungen_vorher);
}

/// Ton am Master, Wiedergabe, Aufnahme und Vorhören gelten als Arbeit, Stille nicht.
#[test]
fn was_klingt_oder_laeuft_gilt_als_arbeit() {
    use osynth_engine::{Pegel, Status};
    let still = Status::default();
    assert!(!osynth::app::es_laeuft_etwas(&still));
    assert!(osynth::app::es_laeuft_etwas(&Status { spielt: true, ..Status::default() }));
    assert!(osynth::app::es_laeuft_etwas(&Status { nimmt_auf: true, ..Status::default() }));
    assert!(osynth::app::es_laeuft_etwas(&Status { vorhoeren: Some("kick.wav".into()), ..Status::default() }));
    let mit_pegel = |id: &str, spitze: f32| Status { pegel: vec![(id.to_string(), Pegel { spitze: [0.0, spitze], rms: [0.0, 0.0] })], ..Status::default() };
    assert!(osynth::app::es_laeuft_etwas(&mit_pegel("master", 0.05)), "Ton am Master");
    assert!(!osynth::app::es_laeuft_etwas(&mit_pegel("master", 0.0001)), "unter −60 dBFS ist Stille");
    assert!(!osynth::app::es_laeuft_etwas(&mit_pegel("spur-1", 0.5)), "nur der Master zählt");
}
