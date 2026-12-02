//! Szenen zu Stevens Antworten vom 1.12.2026, Paket „Projekt“ (Auftrag 0282):
//!
//! * `projekt-menue-beenden`: Projektmenü mit „OSYNTH beenden“ (af-30)
//! * `projekt-menue-zeit`: Projektmenü mit dem Abschnitt „Projektzeit“ (OSY-107), ohne Demo:
//!   6:41:27 geöffnet, 4:12:09 gearbeitet, die Uhr läuft
//! * `projekt-bus-loeschen`: Rückfrage beim Löschen eines Busses, auf den Spuren gehen (af-41)
//! * `projekt-export-varispeed`: Export-Dialog mit der Varispeed-Zeile (zt-o-06)
//! * `projekt-eingang-fehlt`, `projekt-eingang-fehlt-menue`: Eingangsfeld einer MIDI-Spur,
//!   deren Keyboard abgezogen ist, mit Tooltip bzw. offenem Menü (af-32)
//! * `projekt-spur-nach-geraet`: neue Spuren „Serum 2“, „Kanal-EQ“ und „Serum 2 2“ nach dem
//!   Ablegen im leeren Bereich (af-11)
use super::*;

/// Szenen, die mit der Demo starten (volles Projekt mit Bussen).
pub fn demo(szene: &str) -> bool {
    matches!(szene, "projekt-menue-beenden" | "projekt-bus-loeschen" | "projekt-export-varispeed")
}

fn schritte(hh: &mut Harness<App>, n: usize) {
    for _ in 0..n {
        hh.step();
    }
}

fn klick_bei(hh: &mut Harness<App>, p: egui::Pos2) {
    hh.event(Event::PointerMoved(p));
    hh.step();
    maus(hh, p, true);
    maus(hh, p, false);
    schritte(hh, 4);
}

fn klick_auf(hh: &mut Harness<App>, name: &str) {
    hh.step();
    let p = hh.query_all_by_label(name).last().map(|n| n.rect().center()).unwrap_or_else(|| panic!("{name} fehlt"));
    klick_bei(hh, p);
}

fn maus_weg(hh: &mut Harness<App>) {
    hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
    schritte(hh, 4);
}

/// Wie aus der Leiste auf `ziel` ziehen und dort loslassen.
fn ablegen(hh: &mut Harness<App>, gut: osynth::aktion::Ziehgut, ziel: egui::Pos2) {
    ziehgut_halten(hh, gut, ziel);
    maus(hh, ziel, false);
    schritte(hh, 6);
}

const KEYSTEP: &str = "Midi-Bridge:Arturia KeyStep 37: MIDI 1 (capture)";

/// „Serum 2“ zum Ablegen. Liegt das Test-Plugin des Repos gebaut vor (`cargo build -p
/// osynth-testplugin`), steckt dessen Instrument dahinter: Es lädt wirklich, im Bild steht
/// keine Fehlermeldung. Sonst der Platzhalter ohne Datei wie in den anderen Szenen.
fn serum_ladbar() -> osynth::aktion::Ziehgut {
    let so = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/libosynth_testplugin.so");
    match so.canonicalize() {
        Ok(so) => osynth::aktion::Ziehgut::Plugin(osynth_plugin_host::PluginInfo {
            name: "Serum 2".into(),
            hersteller: "Xfer Records".into(),
            format: osynth_modell::PluginFormat::Clap,
            pfad: so.to_string_lossy().to_string(),
            plugin_id: "osynth.test.ton".into(),
            instrument: true,
            yabridge: false,
        }),
        Err(_) => serum(),
    }
}

pub fn szene(hh: &mut Harness<App>, szene: &str) {
    match szene {
        "projekt-menue-beenden" => {
            // Klick auf den Projektnamen links oben, Maus auf den neuen Eintrag
            klick_bei(hh, egui::pos2(142.0, theme::KOPF_H / 2.0));
            hh.step();
            let p = hh.query_all_by_label("OSYNTH beenden").last().map(|n| n.rect().center()).expect("OSYNTH beenden");
            hh.event(Event::PointerMoved(p));
            schritte(hh, 4);
        }
        "projekt-menue-zeit" => {
            // die Uhr vorstellen statt warten: gut vier Stunden Arbeit mit einem Handgriff alle
            // 30 s, danach Leerlauf bis 6:41:27 (alles in der Zukunft der echten Uhr: Die
            // Bilder danach zählen nichts dazu)
            let t0 = std::time::Instant::now() + std::time::Duration::from_secs(60);
            let s = |n: u64| std::time::Duration::from_secs(n);
            let sitzung = hh.state_mut().sitzung_mut();
            sitzung.projekt.titel = "Nachtfahrt".into();
            sitzung.zeit_tick(t0, true);
            let mut t = 0;
            while t + 30 <= 15_069 {
                t += 30;
                sitzung.zeit_tick(t0 + s(t), true);
            }
            sitzung.zeit_tick(t0 + s(24_087), true);
            schritte(hh, 2);
            klick_bei(hh, egui::pos2(142.0, theme::KOPF_H / 2.0));
            hh.step();
            let p = hh.query_all_by_label_contains("Gearbeitet").last().map(|n| n.rect().center()).expect("Projektzeit im Projektmenü");
            hh.event(Event::PointerMoved(p + egui::vec2(60.0, 0.0)));
            schritte(hh, 4);
        }
        "projekt-bus-loeschen" => {
            hh.state_mut().einstellen(|_, _, reiter| *reiter = osynth::zustand::UntenReiter::Mixer);
            schritte(hh, 10);
            // Bus im Mixer anklicken (leere Fläche über dem Fader), dann Entf
            let zug = hh.query_all_by_label("Fader Drums Bus").last().map(|n| n.rect()).expect("Kanalzug Drums Bus");
            klick_bei(hh, egui::pos2(zug.center().x, zug.top() - 100.0));
            taste(hh, Key::Delete, Modifiers::NONE);
            maus_weg(hh);
        }
        "projekt-export-varispeed" => {
            use osynth_modell::{Varispeed, VarispeedAnzeige, VarispeedModus};
            hh.state_mut().sitzung_mut().projekt.varispeed = Varispeed { an: true, modus: VarispeedModus::NurGeschwindigkeit, prozent: 6.0, anzeige: VarispeedAnzeige::Prozent };
            hh.step();
            taste(hh, Key::B, ctrl());
            maus_weg(hh);
        }
        "projekt-eingang-fehlt" | "projekt-eingang-fehlt-menue" => {
            // Geräteliste wie auf Stevens Rechner, das gewählte KeyStep ist abgezogen
            osynth::eingangswahl::vorgeben(&hh.ctx, osynth::eingangswahl::beispiel_geraete());
            hh.state_mut().einstellen(|p, _, _| {
                p.spuren[0].name = "Keys".into();
                p.spuren[0].eingang = osynth_modell::Eingang::Midi { port: KEYSTEP.into(), kanal: Some(2) };
            });
            klick_auf(hh, "Geräte");
            hh.step();
            let p = hh.query_all_by_label_contains("Eingang: ").last().map(|n| n.rect().center()).expect("Eingangsfeld");
            if szene == "projekt-eingang-fehlt-menue" {
                klick_bei(hh, p);
                hh.event(Event::PointerMoved(p + egui::vec2(0.0, -60.0)));
                schritte(hh, 4);
            } else {
                // Maus ruht auf dem Feld, bis der Tooltip erscheint
                hh.event(Event::PointerMoved(p));
                schritte(hh, 90);
            }
        }
        "projekt-spur-nach-geraet" => {
            klick_auf(hh, "Spur hinzufügen");
            klick_auf(hh, "Audiospur");
            let unter = |hh: &Harness<App>| {
                let a = hh.state().arrangement();
                let r = a.spur_lage(hh.state().projekt().spuren.len() - 1).unwrap();
                egui::pos2(a.x_von(10.0), r.max.y + 30.0)
            };
            // Instrument unter die Spuren: neue MIDI-Spur „Serum 2“
            let ziel = unter(hh);
            ablegen(hh, serum_ladbar(), ziel);
            // eigenes Gerät unter die Spuren: neue Audiospur „Kanal-EQ“
            let eq = osynth::eigen::plugin_infos().into_iter().find(|i| i.name == "Kanal-EQ").expect("Kanal-EQ");
            let ziel = unter(hh);
            ablegen(hh, osynth::aktion::Ziehgut::Plugin(eq), ziel);
            // noch einmal Serum 2, im Mixer neben den Kanälen: „Serum 2 2“
            let tab = hh.query_all_by_label("Mixer").last().unwrap().rect().center();
            let breite = hh.ctx.content_rect().width();
            ablegen(hh, serum_ladbar(), egui::pos2(breite * 0.8, tab.y + 160.0));
            maus_weg(hh);
            // die Meldungen „… auf …“ stehen 4 s: abwarten, damit das Bild die Spuren zeigt
            let t = std::time::Instant::now();
            while t.elapsed() < std::time::Duration::from_millis(4600) {
                hh.step();
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        }
        andere => panic!("Szene „{andere}“ gibt es nicht"),
    }
}
