//! Stevens Antworten vom 1.12.2026 zu den eigenen Geräten (Auftrag 0282), durch das echte
//! Programm: echte App, Engine ohne Audio-Gerät (nie hörbar), simulierte Maus und Tastatur.
//!
//! * **ge-06:** Ein einfacher Klick auf den Insert eines eigenen Geräts (Kanal-EQ, Kompressor)
//!   im Kanalzug des Mixers öffnet sein Fenster, wie bei fremden Plugins. Der Umgehen-Knopf,
//!   der Rechtsklick und ein Ziehen über den Insert öffnen es nicht.
mod pruefhilfe;
use eframe::egui::{Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::kittest::Queryable;
use osynth::eigen;
use osynth_modell::*;
use pruefhilfe::*;

/// Fläche des ersten Elements mit dieser Beschriftung.
fn flaeche(a: &mut Pr, name: &str) -> Rect {
    a.h.step();
    a.h.query_all_by_label(name).next().map(|n| n.rect()).unwrap_or_else(|| panic!("„{name}“ fehlt"))
}

/// Audiospur mit Kanal-EQ und Kompressor; liefert die Mitten der beiden Inserts im Kanalzug
/// des Mixers, die linke Kante der Inserts und die IDs der Geräte.
fn mixer_mit_geraeten(a: &mut Pr) -> (Pos2, Pos2, f32, String, String) {
    a.spur("Audiospur");
    a.h.state_mut().einstellen(|p, _, _| {
        p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
    });
    a.schritte(4);
    let g = &a.projekt().spuren[0].kanal.geraete;
    let (eq, komp) = (g[0].id.clone(), g[1].id.clone());
    // die Inserts stehen unter der EQ-Vorschau: 5 Punkte Abstand, 19 hoch, 5 Abstand
    let feld = flaeche(a, "Kanal-EQ öffnen");
    let erster = pos2(feld.center().x + 10.0, feld.bottom() + 5.0 + 9.5);
    (erster, erster + vec2(0.0, 24.0), feld.left(), eq, komp)
}

#[test]
fn ge06_ein_klick_auf_den_insert_oeffnet_das_fenster() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let (insert_eq, insert_komp, _, eq, komp) = mixer_mit_geraeten(&mut a);
    assert!(!eigen::ist_offen(&a.h.ctx, &eq) && !eigen::ist_offen(&a.h.ctx, &komp));

    // Kanal-EQ: ein Klick, das Fenster ist da
    a.klick(insert_eq);
    assert!(eigen::ist_offen(&a.h.ctx, &eq), "ein Klick auf den Insert des Kanal-EQ öffnet sein Fenster nicht");
    assert!(!eigen::ist_offen(&a.h.ctx, &komp));
    assert!(a.gibt_es("Kanal-EQ Display"), "das Fenster des Kanal-EQ zeigt sein Display");
    a.klick_auf("Fenster schließen");
    assert!(!eigen::ist_offen(&a.h.ctx, &eq));

    // Kompressor: ein Klick, das Fenster ist da; der EQ bleibt zu
    a.klick(insert_komp);
    assert!(eigen::ist_offen(&a.h.ctx, &komp), "ein Klick auf den Insert des Kompressors öffnet sein Fenster nicht");
    assert!(!eigen::ist_offen(&a.h.ctx, &eq));
    a.klick_auf("Fenster schließen");
    assert!(!eigen::ist_offen(&a.h.ctx, &komp));

    // ein Doppelklick (zwei Klicks kurz hintereinander) lässt das Fenster offen
    a.doppelklick(insert_eq);
    assert!(eigen::ist_offen(&a.h.ctx, &eq), "nach einem Doppelklick ist das Fenster wieder zu");
    // das Projekt hat sich durch das Öffnen nicht geändert
    let g = &a.projekt().spuren[0].kanal.geraete;
    assert!(g.len() == 2 && !g[0].umgangen && !g[1].umgangen);
}

#[test]
fn ge06_umgehen_rechtsklick_und_ziehen_oeffnen_nichts() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let (insert_eq, insert_komp, links, eq, komp) = mixer_mit_geraeten(&mut a);
    let zu = |a: &Pr| !eigen::ist_offen(&a.h.ctx, &eq) && !eigen::ist_offen(&a.h.ctx, &komp);
    let umgangen = |a: &Pr| (a.projekt().spuren[0].kanal.geraete[0].umgangen, a.projekt().spuren[0].kanal.geraete[1].umgangen);

    // Umgehen-Knopf links im Insert (erscheint beim Überfahren): schaltet um, öffnet nichts
    for (insert, erwartet) in [(insert_eq, (true, false)), (insert_komp, (true, true))] {
        let knopf = pos2(links + 8.0, insert.y);
        a.hin(knopf);
        a.klick(knopf);
        assert_eq!(umgangen(&a), erwartet, "der Umgehen-Knopf im Insert schaltet nicht");
        assert!(zu(&a), "der Umgehen-Knopf öffnet das Fenster");
    }
    // und wieder zurück
    for insert in [insert_eq, insert_komp] {
        a.klick(pos2(links + 8.0, insert.y));
    }
    assert_eq!(umgangen(&a), (false, false));
    assert!(zu(&a));

    // Rechtsklick: Kontextmenü, kein Fenster; „Umgehen“ darin wirkt, ohne zu öffnen
    a.rechtsklick(insert_komp);
    assert!(a.gibt_es("Entfernen"), "das Kontextmenü des Inserts fehlt");
    assert!(zu(&a), "der Rechtsklick öffnet das Fenster");
    a.klick_auf("Umgehen");
    assert_eq!(umgangen(&a), (false, true), "„Umgehen“ im Kontextmenü wirkt nicht");
    assert!(zu(&a), "„Umgehen“ im Kontextmenü öffnet das Fenster");
    a.h.state_mut().einstellen(|p, _, _| p.spuren[0].kanal.geraete[1].umgangen = false);
    a.schritte(4);

    // Ziehen: auf dem Insert drücken, wegziehen (im Insert, auf den Nachbar-Insert und aus dem
    // Kanalzug hinaus) und loslassen ist kein Klick
    for ziel in [insert_eq + vec2(-30.0, 0.0), insert_komp, insert_eq + vec2(260.0, 90.0)] {
        a.ziehen(insert_eq, ziel);
        assert!(zu(&a), "Ziehen vom Insert nach {ziel:?} öffnet das Fenster");
    }
    // lange gehalten und dann losgelassen (kein Klick mehr): nichts
    a.hin(insert_komp);
    a.maus(insert_komp, PointerButton::Primary, true, Modifiers::NONE);
    a.schritte(70);
    a.maus(insert_komp, PointerButton::Primary, false, Modifiers::NONE);
    a.schritte(24);
    assert!(zu(&a), "langes Halten auf dem Insert öffnet das Fenster");
    let g = &a.projekt().spuren[0].kanal.geraete;
    assert_eq!((g.len(), g[0].eigen_art(), g[1].eigen_art()), (2, Some(EigenArt::KanalEq), Some(EigenArt::Kompressor)), "Ziehen hat die Kette verändert");
}
