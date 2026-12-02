//! Szenen zu Dialogen und Meldungen (UI-Feinschliff, Paket K2). Zustände, die sonst nur über
//! einen Absturz, eine belegte Taste oder viele Spuren zu sehen sind:
//!
//! * `k2-wiederherstellen`: Frage „Ungesicherte Änderungen von … wiederherstellen?“ nach einem
//!   Start über einem Projekt, dessen Arbeitsstand neuer ist als die letzte Version
//! * `k2-kuerzel-konflikt`: Einstellungen › Kürzel, die neue Taste gehört schon einer Aktion
//! * `k2-kuerzel-eigen`: Einstellungen › Kürzel mit zwei eigenen Belegungen („Vorgabe“)
//! * `k2-overlay-eigen`: Kürzel-Übersicht (F1) mit denselben eigenen Belegungen
//! * `k2-overlay-suche`, `k2-overlay-leer`: Suche mit Treffern und ohne Treffer
//! * `k2-export-viele-stems`: Export mit so vielen Kanälen, dass die Liste rollt; zwei abgewählt
//! * `k2-einstellungen-maus`: Einstellungen › Audio, die Maus auf einem Reiter der Liste
//!
//! Weitere Zustände kommen über die Vorschau der Demo (`demo-export-laeuft`, `demo-export-fertig`,
//! `demo-export-stems-fertig`, `demo-export-fehler`, `demo-tempo-frage`, `demo-oeffnen-gesperrt`,
//! `demo-oeffnen-fehler`, `demo-meldungen`), siehe `App::vorschau`.
use super::*;

/// Szenen dieses Pakets (alle über dem Demo-Projekt, ohne die MIDI-Spur der leeren Szenen).
pub fn dabei(szene: &str) -> bool {
    szene.starts_with("k2-")
}

/// Womit die Szene startet. `k2-wiederherstellen` legt dafür unter `ordner` ein Projekt an,
/// dessen Arbeitsstand neuer ist als die letzte Version (wie nach einem Absturz).
pub fn start(szene: &str, ordner: &std::path::Path, aus: &std::path::Path) -> Start {
    if szene != "k2-wiederherstellen" {
        return Start::Demo(None);
    }
    let mut s = osynth::demo::sitzung(ordner).expect("Demo-Projekt");
    s.speichern(Some("Drop überarbeitet")).expect("Version");
    let p = &mut s.projekt;
    p.tempo = 126.0;
    p.spuren[3].name = "Sub Bass".into();
    p.spuren[0].kanal.lautstaerke_db = -4.5;
    p.spuren[4].kanal.stumm = true;
    p.spur_hinzufuegen("Vocal Dopplung", osynth_modell::SpurArt::Audio);
    let _ = p.bus_hinzufuegen("Parallel-Kompression");
    p.spuren[1].clips.pop();
    p.spuren[2].kanal.pan = 0.4;
    s.autosichern().expect("Arbeitsstand");
    let projekt = s.ordner().to_path_buf();
    drop(s);
    Start::Vorfuehrung { ordner: projekt, mitschnitt: aus.join("leer.wav") }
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

fn wo(hh: &mut Harness<App>, name: &str) -> egui::Pos2 {
    hh.step();
    hh.query_all_by_label_contains(name).last().map(|n| n.rect().center()).unwrap_or_else(|| panic!("{name} fehlt"))
}

fn klick_auf(hh: &mut Harness<App>, name: &str) {
    let p = wo(hh, name);
    klick_bei(hh, p);
}

fn maus_weg(hh: &mut Harness<App>) {
    hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
    schritte(hh, 4);
}

fn kuerzel_reiter(hh: &mut Harness<App>) {
    taste(hh, Key::Comma, ctrl());
    schritte(hh, 3);
    klick_auf(hh, "Kürzel");
}

/// Zwei eigene Belegungen: „Aufnahme“ auf F9, „Zum Anfang“ auf Pos1.
fn eigene_belegen(hh: &mut Harness<App>) {
    kuerzel_reiter(hh);
    klick_auf(hh, "Kürzel Aufnahme");
    taste(hh, Key::F9, Modifiers::NONE);
    klick_auf(hh, "Kürzel Zum Anfang");
    taste(hh, Key::Home, Modifiers::NONE);
    schritte(hh, 3);
}

pub fn szene(hh: &mut Harness<App>, szene: &str) {
    match szene {
        "k2-wiederherstellen" => schritte(hh, 6),
        "k2-kuerzel-konflikt" => {
            kuerzel_reiter(hh);
            klick_auf(hh, "Kürzel Metronom");
            // C gehört schon „Cycle an/aus“
            taste(hh, Key::C, Modifiers::NONE);
            schritte(hh, 3);
        }
        "k2-kuerzel-eigen" => eigene_belegen(hh),
        "k2-overlay-eigen" => {
            eigene_belegen(hh);
            klick_auf(hh, "Einstellungen schließen");
            taste(hh, Key::F1, Modifiers::NONE);
            schritte(hh, 3);
        }
        "k2-overlay-suche" | "k2-overlay-leer" => {
            taste(hh, Key::F1, Modifiers::NONE);
            schritte(hh, 3);
            klick_auf(hh, "Tastenkürzel suchen");
            hh.event(Event::Text(if szene == "k2-overlay-leer" { "xyz".into() } else { "zoom".into() }));
            schritte(hh, 4);
        }
        "k2-export-viele-stems" => {
            {
                let p = &mut hh.state_mut().sitzung_mut().projekt;
                for name in ["Riser", "Impact", "Vocal Lead", "Vocal Dopplung links", "Vocal Dopplung rechts", "Atmosphäre aus dem Feldaufnahme-Archiv", "Perc Loop", "Shaker", "Sub", "Pluck", "Arp", "Reverse Cymbal"] {
                    p.spur_hinzufuegen(name, osynth_modell::SpurArt::Audio);
                }
            }
            schritte(hh, 3);
            taste(hh, Key::B, ctrl());
            schritte(hh, 3);
            klick_auf(hh, "Spuren & Busse");
            klick_auf(hh, "Stem Hats");
            klick_auf(hh, "Stem FX");
        }
        "k2-einstellungen-maus" => {
            osynth::eingangswahl::vorgeben(&hh.ctx, osynth::eingangswahl::beispiel_geraete());
            taste(hh, Key::Comma, ctrl());
            schritte(hh, 3);
            klick_auf(hh, "Audio");
            let p = wo(hh, "MIDI");
            hh.event(Event::PointerMoved(p));
            schritte(hh, 4);
            return;
        }
        andere => panic!("Szene „{andere}“ gibt es nicht"),
    }
    maus_weg(hh);
}
