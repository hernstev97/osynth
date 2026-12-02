//! Das Fenster des Kanal-EQ im Aussehen seines Vorbilds (OSY-59, Auftrag 0291, Paket UI-Q) durch
//! das echte Programm im Sandkasten: echte App, Engine ohne Audio-Gerät (nie hörbar), simulierte
//! Maus und Tastatur. Das Spektrum kommt aus erzeugtem Material über die Test-Naht
//! `eigen::anzeige_vorgeben`.
//!
//! * Anlegen: einfacher Klick, Klick bei bestehender Auswahl, Strg-Klick, Kerbe weit unten,
//!   Shelf mit dem Punkt auf der Kurve, Ziehen an der Summenkurve.
//! * Mehrfachauswahl mit Rahmen, gemeinsames Ziehen, Strg-Klick, Mausrad, Entf.
//! * Rechtsklick-Menü: Teilen, Kopieren, Einfügen (auch in eine andere Instanz); Kanal im Bedienfeld.
//! * Dynamik: Ring am Gain, Dynamikteil auf- und zuklappen, Schwelle.
//! * Instanzliste: wechseln, andere Instanz umgehen.
//! * Klaviatur: rasten und in Halbtönen ziehen; Noten eintippen.
//! * Spitzen greifen und dauerhaft einfrieren; Kollisionen mit einer anderen Instanz.
//! * Analyzer- und Ausgangsfeld, Kopfzone (Rückgängig, A/B), Umgehen.
//! * Ruhe: Ohne Signal fordert das Fenster kein neues Bild an.
//! * Jede Bearbeitung geht mit Strg+Z in einem Schritt zurück.
//!
//! Zweiter Schritt (nach Paket Q2):
//! * Dynamik-Modi: Ein Band, das dynamisch wird, bekommt „Band“; „Klassisch“ bleibt, bis man
//!   umschaltet, und zeigt die alten Regler in Millisekunden; sonst Attack/Release in Prozent.
//! * Spektrales Band: Schalter am Buckel, Dichte, Neigung, Latenz.
//! * Freier Auslöser: zwei Griffe und der Bereich dazwischen.
//! * Abhören: Der Wunsch steht nur, solange der Kopfhörer gehalten wird.
//! * EQ-Angleich: aufnehmen, Differenz, Zahl der Bänder, Fertig; Bezugsspektrum sichern und wählen.
//! * Formleiste, graue Rückgängig-Knöpfe, A/B folgt Strg+Z, Instanzliste mit großer eigener Kachel.
//!
//! Dritter Schritt (Anzeige aus dem Rechenkern): Der echte Kern des Kanal-EQ rechnet offline
//! (`osynth_geraete::Instanz`, nie hörbar) und füllt die Anzeige, die das Fenster liest.
//! * Gezackte Kurve des spektralen Bands folgt der Regelung je Frequenz; neu gerechnet nur bei
//!   neuem Spektrum. Pegel am Auslöser und wirksame Schwelle im Schwellen-Schieber.
//! * Abhören ist am Ausgang des Kerns zu messen. Dynamik umgehen.
//! * Bezugsspektren umbenennen und löschen.
mod pruefhilfe;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use osynth::eigen;
use osynth::eigen::eq::{analyzer, klavier};
use osynth::eigen::kurve::Achsen;
use osynth_geraete::{AbgriffOrt, Geteilt};
use osynth_modell::*;
use pruefhilfe::*;
use std::sync::Arc;
use std::sync::atomic::Ordering;

const ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: false };

/// Fläche des letzten Elements mit dieser Beschriftung.
fn flaeche(a: &mut Pr, name: &str) -> Rect {
    a.h.step();
    a.h.query_all_by_label(name).last().map(|n| n.rect()).unwrap_or_else(|| panic!("„{name}“ fehlt"))
}

fn klick_mit(a: &mut Pr, p: Pos2, mods: Modifiers) {
    a.h.event(Event::ModifiersChanged(mods));
    a.hin(p);
    a.maus(p, PointerButton::Primary, true, mods);
    a.maus(p, PointerButton::Primary, false, mods);
    a.h.event(Event::ModifiersChanged(Modifiers::NONE));
    a.schritte(24);
}

/// Audiospuren mit je einem Kanal-EQ anlegen; liefert die IDs der Geräte.
fn spuren_mit_eq(a: &mut Pr, namen: &[&str]) -> Vec<String> {
    let namen: Vec<String> = namen.iter().map(|s| s.to_string()).collect();
    a.h.state_mut().einstellen(move |p, _, _| {
        for n in &namen {
            p.spur_hinzufuegen(n, SpurArt::Audio).kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        }
    });
    a.schritte(4);
    a.projekt().spuren.iter().map(|s| s.kanal.geraete[0].id.clone()).collect()
}

fn eq_von(a: &Pr, id: &str) -> EqEinstellung {
    for s in &a.projekt().spuren {
        for g in &s.kanal.geraete {
            if g.id == id
                && let Some(EigenGeraet::KanalEq(e)) = &g.eigen
            {
                return e.clone();
            }
        }
    }
    panic!("Kanal-EQ {id} fehlt");
}

fn umgangen(a: &Pr, id: &str) -> bool {
    a.projekt().spuren.iter().flat_map(|s| &s.kanal.geraete).find(|g| g.id == id).expect("Gerät").umgangen
}

/// Bänder direkt ins Modell legen: (Frequenz, Art, Gain).
fn baender(a: &mut Pr, id: &str, liste: &[(f64, EqTyp, f64)]) {
    let (id, liste) = (id.to_string(), liste.to_vec());
    a.h.state_mut().einstellen(move |p, _, _| {
        let g = p.spuren.iter_mut().flat_map(|s| &mut s.kanal.geraete).find(|g| g.id == id).unwrap();
        let Some(EigenGeraet::KanalEq(e)) = &mut g.eigen else { unreachable!() };
        for (f, typ, gain) in liste {
            let platz = e.band_anlegen(f).unwrap();
            let b = e.band_mut(platz).unwrap();
            (b.typ, b.gain_db) = (typ, gain);
        }
    });
    a.schritte(4);
}

/// Fenster öffnen; liefert die Achsen des Displays.
fn oeffnen(a: &mut Pr, id: &str) -> Achsen {
    eigen::oeffnen(&a.h.ctx, id);
    a.schritte(4);
    let bereich = eq_von(a, id).bereich_db;
    eigen::eq::achsen_gross(flaeche(a, "Kanal-EQ Display"), bereich)
}

#[test]
fn anlegen_wie_im_vorbild() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let id = spuren_mit_eq(&mut a, &["Bass"]).remove(0);
    let ax = oeffnen(&mut a, &id);
    // Größe wie die mittlere des Vorbilds, und das Display reicht über die ganze Breite
    let display = flaeche(&mut a, "Kanal-EQ Display");
    assert_eq!((display.width().round(), display.height().round()), (1149.0, 667.0), "Vorgabe-Größe des Fensters");

    // einfacher Klick ins Leere: Ist nichts gewählt, legt er ein Band an
    a.klick(pos2(ax.x_von(1000.0), ax.y_von(6.0)));
    let e = eq_von(&a, &id);
    assert_eq!(e.baender.len(), 1, "der einfache Klick legt kein Band an");
    assert_eq!(e.baender[0].typ, EqTyp::Glocke);
    assert!((e.baender[0].frequenz - 1000.0).abs() <= 10.0 && (e.baender[0].gain_db - 6.0).abs() <= 0.1, "{:?}", e.baender[0]);
    assert_eq!(eigen::eq::auswahl(&a.h.ctx, &id), [0]);
    // ist ein Band gewählt, wählt der einfache Klick nur ab
    let leer = pos2(ax.x_von(300.0), ax.y_von(-3.0));
    a.klick(leer);
    assert_eq!(eq_von(&a, &id).baender.len(), 1, "bei bestehender Auswahl legt der Klick an statt abzuwählen");
    assert!(eigen::eq::auswahl(&a.h.ctx, &id).is_empty());
    // … und der Strg-Klick legt trotz Auswahl an
    a.klick_auf("Band 1");
    klick_mit(&mut a, leer, STRG);
    let e = eq_von(&a, &id);
    assert_eq!(e.baender.len(), 2, "Strg-Klick legt bei bestehender Auswahl kein Band an");
    assert!((e.band(1).unwrap().gain_db + 3.0).abs() <= 0.1);

    // weit unten im Display: Kerbe (erst abwählen, dann anlegen; so liegt kein Bedienfeld im Weg)
    a.klick(pos2(ax.x_von(4000.0), ax.y_von(9.0)));
    a.klick(pos2(ax.x_von(700.0), ax.unten + 40.0));
    let e = eq_von(&a, &id);
    assert_eq!((e.baender.len(), e.band(2).map(|b| b.typ)), (3, Some(EqTyp::Kerbe)), "weit unten entsteht keine Kerbe");

    // Shelf: Der Punkt liegt auf der Kurve unter der Maus, also auf halbem Gain
    a.klick(pos2(ax.x_von(4000.0), ax.y_von(9.0)));
    let stelle = pos2(ax.x_von(14_000.0), ax.y_von(3.0));
    a.klick(stelle);
    let shelf = eq_von(&a, &id).band(3).cloned().expect("Höhen-Shelf");
    assert_eq!(shelf.typ, EqTyp::HoehenRegal);
    assert!((shelf.gain_db - 6.0).abs() <= 0.2, "Gain des Shelfs {}", shelf.gain_db);
    let punkt = flaeche(&mut a, "Band 4").center();
    assert!((punkt - stelle).length() < 2.0, "der Punkt des Shelfs liegt nicht unter der Maus: {punkt:?} statt {stelle:?}");

    // Ziehen an der Summenkurve: Band entsteht dort und folgt der Maus; ein Schritt für Strg+Z
    a.klick(pos2(ax.x_von(4000.0), ax.y_von(9.0)));
    let auf_kurve = pos2(ax.x_von(90.0), ax.y_von(0.0));
    a.ziehen(auf_kurve, pos2(ax.x_von(150.0), ax.y_von(4.0)));
    let e = eq_von(&a, &id);
    assert_eq!(e.baender.len(), 5, "Ziehen an der Summenkurve legt kein Band an");
    let neu = e.band(4).unwrap();
    assert!((neu.frequenz - 150.0).abs() <= 3.0 && (neu.gain_db - 4.0).abs() <= 0.3, "gezogenes Band: {} Hz, {} dB", neu.frequenz, neu.gain_db);
    assert_eq!(eigen::eq::gewaehlt(&a.h.ctx, &id), Some(4));
    a.taste(Key::Z, STRG);
    assert_eq!(eq_von(&a, &id).baender.len(), 4, "Strg+Z nimmt das an der Kurve gezogene Band nicht in einem Schritt zurück");
    a.taste(Key::Z, STRG);
    assert_eq!(eq_von(&a, &id).baender.len(), 3);

    // Alt-Klick ins Leere (nichts gewählt): gleich ein dynamisches Band
    assert!(eigen::eq::auswahl(&a.h.ctx, &id).is_empty());
    klick_mit(&mut a, pos2(ax.x_von(2500.0), ax.y_von(4.0)), ALT);
    let e = eq_von(&a, &id);
    assert!(e.baender.last().unwrap().dynamisch(), "Alt-Klick legt kein dynamisches Band an");
}

#[test]
fn mehrfachauswahl_und_gemeinsames_ziehen() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let id = spuren_mit_eq(&mut a, &["Bass"]).remove(0);
    baender(&mut a, &id, &[(200.0, EqTyp::Glocke, -4.0), (1000.0, EqTyp::Glocke, 6.0), (5000.0, EqTyp::Glocke, 2.0)]);
    let ax = oeffnen(&mut a, &id);

    // Rahmen auf dem Hintergrund: alle Bänder darin
    a.ziehen(pos2(ax.x_von(600.0), ax.y_von(10.0)), pos2(ax.x_von(8000.0), ax.y_von(1.0)));
    let mut wahl = eigen::eq::auswahl(&a.h.ctx, &id);
    wahl.sort();
    assert_eq!(wahl, [1, 2], "der Rahmen wählt nicht die Bänder darin");
    assert_eq!(eq_von(&a, &id).baender.len(), 3, "der Rahmen darf kein Band anlegen");

    // eines ziehen: Beide folgen. Frequenz im Verhältnis, Gain im Verhältnis.
    let vorher = eq_von(&a, &id);
    let punkt = flaeche(&mut a, "Band 2").center();
    a.ziehen(punkt, pos2(ax.x_von(2000.0), ax.y_von(3.0)));
    let e = eq_von(&a, &id);
    let (b1, b2) = (e.band(1).unwrap(), e.band(2).unwrap());
    assert!((b1.frequenz - 2000.0).abs() <= 20.0 && (b1.gain_db - 3.0).abs() <= 0.11, "gezogen: {} Hz, {} dB", b1.frequenz, b1.gain_db);
    assert!((b2.frequenz - 10_000.0).abs() <= 150.0, "das zweite gewählte Band folgt nicht im Verhältnis: {} Hz", b2.frequenz);
    assert!((b2.gain_db - 1.0).abs() <= 0.11, "Gain nicht im Verhältnis skaliert: {} dB", b2.gain_db);
    assert_eq!(e.band(0), vorher.band(0), "ein nicht gewähltes Band hat sich bewegt");
    // ein Schritt für beide
    a.taste(Key::Z, STRG);
    assert_eq!(eq_von(&a, &id), vorher, "Strg+Z nimmt das gemeinsame Ziehen nicht in einem Schritt zurück");

    // Mausrad über einem gewählten Punkt: Q beider Bänder
    let punkt = flaeche(&mut a, "Band 2").center();
    a.mausrad(punkt, 1.0, Modifiers::NONE);
    let e = eq_von(&a, &id);
    assert!(e.band(1).unwrap().q > 1.05 && e.band(2).unwrap().q > 1.05 && e.band(0).unwrap().q == 1.0, "Mausrad wirkt nicht auf die Auswahl");

    // Strg-Klick nimmt dazu und wieder heraus
    let p0 = flaeche(&mut a, "Band 1").center();
    klick_mit(&mut a, p0, STRG);
    assert_eq!(eigen::eq::auswahl(&a.h.ctx, &id).len(), 3);
    klick_mit(&mut a, p0, STRG);
    let mut wahl = eigen::eq::auswahl(&a.h.ctx, &id);
    wahl.sort();
    assert_eq!(wahl, [1, 2]);

    // Entf löscht die Auswahl, Strg+Z holt beide zurück
    a.taste(Key::Delete, Modifiers::NONE);
    assert_eq!(eq_von(&a, &id).baender.iter().map(|b| b.platz).collect::<Vec<_>>(), [0]);
    a.schritte(24);
    a.taste(Key::Z, STRG);
    assert_eq!(eq_von(&a, &id).baender.len(), 3, "Strg+Z holt die gelöschte Auswahl nicht zurück");

    // Band-Navigation im Bedienfeld
    a.klick_auf("Band 1");
    assert!(a.gibt_es("Voriges Band") && a.gibt_es("Nächstes Band"));
    a.klick_auf("Nächstes Band");
    assert_eq!(eigen::eq::auswahl(&a.h.ctx, &id), [1]);
    a.klick_auf("Voriges Band");
    a.klick_auf("Voriges Band");
    assert_eq!(eigen::eq::auswahl(&a.h.ctx, &id), [2], "„Voriges Band“ läuft nicht reihum");
}

#[test]
fn kontextmenue_kanal_und_dynamik() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let ids = spuren_mit_eq(&mut a, &["Bass", "Keys"]);
    let id = ids[0].clone();
    baender(&mut a, &id, &[(800.0, EqTyp::Glocke, 4.0)]);
    let ax = oeffnen(&mut a, &id);

    // Kanal im Bedienfeld: Stereo → Mitte
    a.klick_auf("Band 1");
    a.klick_auf("Kanal: Stereo");
    a.klick_auf("Mitte");
    assert_eq!(eq_von(&a, &id).band(0).unwrap().kanal, EqKanal::Mitte);
    // Teilen (Schere): aus Mitte werden Mitte und Seite. Die Maus stand nach der Wahl im Menü
    // über „Analyzer“ in der Fußleiste, das Analyzer-Feld ist deshalb aufgeklappt und liegt über
    // der Schere: erst wegfahren und warten, bis es sich schließt.
    assert!(a.gibt_es("Analyzer Bereich: 90 dB"), "Überfahren der Fußleiste klappt das Analyzer-Feld auf");
    a.hin(pos2(ax.x_von(5000.0), ax.y_von(9.0)));
    a.schritte(30);
    assert!(!a.gibt_es("Analyzer Bereich: 90 dB"));
    a.klick_auf("Band teilen: eines für links, eines für rechts");
    let e = eq_von(&a, &id);
    assert_eq!(e.baender.iter().map(|b| b.kanal).collect::<Vec<_>>(), [EqKanal::Mitte, EqKanal::Seite]);
    a.taste(Key::Z, STRG);
    assert_eq!(eq_von(&a, &id).baender.len(), 1, "Strg+Z nimmt das Teilen nicht zurück");
    a.taste(Key::Z, STRG);
    assert_eq!(eq_von(&a, &id).band(0).unwrap().kanal, EqKanal::Stereo);

    // Rechtsklick am Punkt: Teilen macht aus Stereo links und rechts
    let punkt = flaeche(&mut a, "Band 1").center();
    a.rechtsklick(punkt);
    a.klick_auf("Teilen");
    let e = eq_von(&a, &id);
    assert_eq!(e.baender.iter().map(|b| b.kanal).collect::<Vec<_>>(), [EqKanal::Links, EqKanal::Rechts]);
    assert_eq!(eigen::eq::auswahl(&a.h.ctx, &id), [0, 1], "nach dem Teilen sind beide Hälften gewählt");

    // Kopieren (beide gewählt), Einfügen ins Leere derselben Instanz
    let punkt = flaeche(&mut a, "Band 1").center();
    a.rechtsklick(punkt);
    a.klick_auf("Kopieren");
    a.klick(pos2(ax.x_von(5000.0), ax.y_von(9.0)));
    a.rechtsklick(pos2(ax.x_von(5000.0), ax.y_von(9.0)));
    a.klick_auf("Einfügen");
    assert_eq!(eq_von(&a, &id).baender.len(), 4, "Einfügen legt die kopierten Bänder nicht an");
    // … und in eine andere Instanz (über die Instanzliste dorthin gewechselt)
    a.klick(pos2(ax.x_von(5000.0), ax.y_von(9.0)));
    a.klick_auf("Instanzen");
    a.klick_auf("Instanz Keys");
    assert!(eigen::ist_offen(&a.h.ctx, &ids[1]));
    a.rechtsklick(pos2(ax.x_von(5000.0), ax.y_von(9.0)));
    a.klick_auf("Einfügen");
    let keys = eq_von(&a, &ids[1]);
    assert_eq!(keys.baender.len(), 2, "Einfügen in eine andere Instanz");
    assert_eq!((keys.baender[0].frequenz, keys.baender[0].kanal, keys.baender[1].kanal), (800.0, EqKanal::Links, EqKanal::Rechts));

    // Dynamik: Ziehen am Ring um GAIN macht das Band dynamisch. Die beiden eingefügten Bänder
    // liegen aufeinander; der Klick trifft das obere (Band 2).
    a.klick(pos2(ax.x_von(5000.0), ax.y_von(9.0)));
    a.klick_auf("Band 2");
    let platz = eigen::eq::gewaehlt(&a.h.ctx, &ids[1]).expect("ein Band ist gewählt");
    assert_eq!(platz, 1);
    let band = |a: &Pr| eq_von(a, &ids[1]).band(platz).cloned().unwrap();
    let ring = flaeche(&mut a, "Band 2 Dynamik");
    let am_ring = pos2(ring.center().x, ring.top() + 3.0);
    a.ziehen(am_ring, am_ring + vec2(0.0, 30.0));
    let b = band(&a);
    assert!(b.dynamisch() && b.dynamik_db < -5.0 && b.dynamik_db > -9.5, "Ziehen am Ring: Dynamik {} dB", b.dynamik_db);
    // Marke im Display zieht den Bereich
    let marke = flaeche(&mut a, "Band 2 Dynamik-Bereich").center();
    a.ziehen(marke, pos2(marke.x, ax.y_von(-8.0)));
    let b = band(&a);
    assert!((b.gain_db + b.dynamik_db + 8.0).abs() <= 0.3, "Marke gezogen: Gain {} + Dynamik {}", b.gain_db, b.dynamik_db);
    a.taste(Key::Z, STRG);
    assert!(band(&a).dynamik_db > -9.5, "Strg+Z nimmt das Ziehen der Marke nicht zurück");
    // aufklappen, Schwelle von Hand, zuklappen stellt auf Automatik zurück
    assert!(!a.gibt_es("Band 2 Schwelle"));
    a.klick_auf("Dynamik aufklappen");
    let schieber = flaeche(&mut a, "Band 2 Schwelle");
    a.ziehen(pos2(schieber.center().x, schieber.top() + 20.0), pos2(schieber.center().x, schieber.center().y));
    let b = band(&a);
    assert!(!b.schwelle_auto && b.schwelle_db < -20.0 && b.schwelle_db > -60.0, "Schwelle von Hand: auto {}, {} dB", b.schwelle_auto, b.schwelle_db);
    assert!(a.gibt_es("Band 2 Dynamik Attack") && a.gibt_es("Band 2 Dynamik Release"));
    a.hin(pos2(ax.x_von(5000.0), ax.y_von(9.0)));
    a.schritte(30);
    a.klick_auf("Dynamik zuklappen: Schwelle, Attack und Release wieder automatisch");
    assert!(band(&a).schwelle_auto, "Zuklappen stellt die Schwelle nicht auf Automatik");
    assert!(!a.gibt_es("Band 2 Schwelle"));
    // Dynamik löschen: wieder statisch
    a.hin(pos2(ax.x_von(5000.0), ax.y_von(9.0)));
    a.schritte(30);
    a.klick_auf("Dynamik löschen: Das Band wird wieder statisch");
    assert!(!band(&a).dynamisch());
}

#[test]
fn instanzliste_wechselt_und_umgeht() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let ids = spuren_mit_eq(&mut a, &["Bass", "Keys", "Stimme"]);
    baender(&mut a, &ids[1], &[(3000.0, EqTyp::Glocke, 3.0)]);
    oeffnen(&mut a, &ids[0]);
    assert!(!a.gibt_es("Instanz Keys"));
    a.klick_auf("Instanzen");
    assert!(eigen::eq::instanzliste_offen(&a.h.ctx, &ids[0]));
    for n in ["Instanz Bass", "Instanz Keys", "Instanz Stimme"] {
        assert!(a.gibt_es(n), "{n} fehlt in der Liste");
    }
    // Umgehen-Schalter einer anderen Instanz: wirkt dort, das Fenster bleibt, wo es ist
    a.klick_auf("Instanz Keys umgehen");
    assert!(umgangen(&a, &ids[1]) && !umgangen(&a, &ids[0]), "Umgehen in der Liste wirkt nicht auf die Instanz");
    assert!(eigen::ist_offen(&a.h.ctx, &ids[0]));
    a.taste(Key::Z, STRG);
    assert!(!umgangen(&a, &ids[1]), "Strg+Z nimmt das Umgehen aus der Liste nicht zurück");
    // Klick auf eine Kachel: Das Fenster zeigt jetzt diese Instanz
    a.klick_auf("Instanz Keys");
    assert!(eigen::ist_offen(&a.h.ctx, &ids[1]) && !eigen::ist_offen(&a.h.ctx, &ids[0]), "die Kachel wechselt das Fenster nicht");
    assert!(!eigen::eq::instanzliste_offen(&a.h.ctx, &ids[1]) && !a.gibt_es("Instanz Bass"), "nach dem Wechsel ist die Liste zu");
    assert!(a.gibt_es("Band 1"), "das Fenster zeigt die Bänder der gewählten Instanz nicht");
    // die eigene Kachel schließt die Liste
    a.klick_auf("Instanzen");
    a.klick_auf("Instanz Keys");
    assert!(!eigen::eq::instanzliste_offen(&a.h.ctx, &ids[1]) && eigen::ist_offen(&a.h.ctx, &ids[1]));
}

#[test]
fn klaviatur_und_noten() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let id = spuren_mit_eq(&mut a, &["Bass"]).remove(0);
    baender(&mut a, &id, &[(1000.0, EqTyp::Glocke, 3.0)]);
    let ax = oeffnen(&mut a, &id);
    assert!(!a.gibt_es("Band 1 Ton"));
    a.klick_auf("Klaviatur");
    assert!(eq_von(&a, &id).analyzer.klaviatur);
    // Klick auf den Punkt des Bands: rastet auf den nächsten Ton (1 kHz → B5)
    a.klick_auf("Band 1 Ton");
    let f = eq_von(&a, &id).band(0).unwrap().frequenz;
    assert!((f - klavier::frequenz_von(83.0)).abs() < 0.01, "Klick rastet nicht auf den Ton: {f} Hz");
    // Ziehen: in Halbtonschritten
    let punkt = flaeche(&mut a, "Band 1 Ton").center();
    a.ziehen(punkt, pos2(ax.x_von(452.0), punkt.y));
    let f = eq_von(&a, &id).band(0).unwrap().frequenz;
    assert!((f - 440.0).abs() < 0.01, "Ziehen auf der Klaviatur rastet nicht: {f} Hz");
    a.taste(Key::Z, STRG);
    assert!((eq_von(&a, &id).band(0).unwrap().frequenz - klavier::frequenz_von(83.0)).abs() < 0.01, "Strg+Z nimmt das Ziehen auf der Klaviatur nicht zurück");

    // Doppelklick auf den Regler FREQ: Note eintippen
    a.klick_auf("Band 1");
    let regler = flaeche(&mut a, "Band 1 Frequenz").center();
    a.doppelklick(regler);
    a.h.event(Event::Text("A3".into()));
    a.schritte(2);
    a.taste(Key::Enter, Modifiers::NONE);
    assert!((eq_von(&a, &id).band(0).unwrap().frequenz - 220.0).abs() < 0.01, "Note „A3“ eingetippt");
    // Strg-Klick auf den Regler: Standardwert (das Bedienfeld ist mit dem Band gewandert)
    let regler = flaeche(&mut a, "Band 1 Frequenz").center();
    klick_mit(&mut a, regler, STRG);
    assert_eq!(eq_von(&a, &id).band(0).unwrap().frequenz, 1000.0, "Strg-Klick setzt den Regler nicht zurück");
    a.klick_auf("Klaviatur");
    assert!(!eq_von(&a, &id).analyzer.klaviatur && !a.gibt_es("Band 1 Ton"));
}

// ---------------------------------------------------------------------------
// Erzeugtes Material für den Analyzer
// ---------------------------------------------------------------------------

/// Rauschen (fester Zufall) und Sinustöne `(Hz, Spitze)`, lang genug für eine ganze FFT.
fn material(toene: &[(f64, f64)]) -> Vec<f32> {
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    (0..16_384)
        .map(|i| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let rauschen = ((x >> 40) as f64 / (1u64 << 24) as f64 - 0.5) * 0.004;
            let ton: f64 = toene.iter().map(|(f, amp)| amp * (std::f64::consts::TAU * f * i as f64 / SR as f64).sin()).sum();
            (rauschen + ton) as f32
        })
        .collect()
}

fn geteilt() -> Arc<Geteilt> {
    let t = Geteilt::neu(&EigenGeraet::KanalEq(EqEinstellung::default()));
    t.anzeige.abtastrate.store(SR, Ordering::Relaxed);
    t
}

/// Bilder laufen lassen und dabei „Ton“ liefern: je Bild neue Samples in die Abgriffe.
fn spielen(a: &mut Pr, quellen: &[(&Arc<Geteilt>, &[f32])], bilder: usize) {
    for _ in 0..bilder {
        for (t, s) in quellen {
            t.anzeige.abgriff(AbgriffOrt::Vor).schreiben(s, s);
            t.anzeige.abgriff(AbgriffOrt::Nach).schreiben(s, s);
        }
        a.h.step();
    }
}

#[test]
fn spitzen_greifen() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let id = spuren_mit_eq(&mut a, &["Bass"]).remove(0);
    let t = geteilt();
    eigen::anzeige_vorgeben(&a.h.ctx, &id, t.clone());
    let ax = oeffnen(&mut a, &id);
    let ton = material(&[(300.0, 0.2), (2000.0, 0.05)]);
    let quellen = [(&t, ton.as_slice())];
    spielen(&mut a, &quellen, 10);
    assert!(!analyzer::gefroren(&a.h.ctx, &id));

    // die Maus ruht über dem Spektrum: Nach der Wartezeit friert es ein
    let ruhe = pos2(ax.x_von(800.0), ax.unten + 110.0);
    a.hin(ruhe);
    let warten = (analyzer::GREIF_VERZUG_S * 60.0) as usize;
    spielen(&mut a, &quellen, warten / 2);
    assert!(!analyzer::gefroren(&a.h.ctx, &id), "das Spektrum friert zu früh ein");
    spielen(&mut a, &quellen, warten / 2 + 12);
    assert!(analyzer::gefroren(&a.h.ctx, &id), "das Spektrum friert nicht ein, obwohl die Maus ruht");
    let spitzen = analyzer::spitzen(&a.h.ctx, &id);
    assert!(!spitzen.is_empty() && spitzen.len() <= analyzer::SPITZEN_MAX, "Spitzen: {spitzen:?}");
    assert!((spitzen[0].f - 300.0).abs() < 12.0, "die lauteste Spitze liegt nicht bei 300 Hz: {:?}", spitzen[0]);
    assert!(spitzen.iter().any(|s| (s.f - 2000.0).abs() < 60.0), "die Spitze bei 2 kHz fehlt: {spitzen:?}");
    assert!(a.gibt_es("Spitze 300 Hz") || a.gibt_es("Spitze 299 Hz") || a.gibt_es("Spitze 301 Hz"), "Schild an der Spitze fehlt");

    // an der Spitze ziehen: Dort entsteht eine Glocke, ihr Gain folgt der Maus
    let griff = spitzen[0].pos;
    a.ziehen(griff, griff + vec2(0.0, 80.0));
    let e = eq_von(&a, &id);
    assert_eq!(e.baender.len(), 1, "Ziehen an der Spitze legt kein Band an");
    let b = &e.baender[0];
    assert_eq!(b.typ, EqTyp::Glocke);
    assert!((b.frequenz - 300.0).abs() < 12.0, "Frequenz der Glocke {} Hz", b.frequenz);
    let erwartet = -80.0 / ax.punkte_je_db() as f64;
    assert!((b.gain_db - erwartet).abs() < 0.4, "Gain {} dB statt etwa {erwartet:.1}", b.gain_db);
    assert!(b.q >= 1.0, "schmale Spitze, aber Q {}", b.q);
    assert!(!analyzer::gefroren(&a.h.ctx, &id), "nach dem Ziehen ist das Spektrum noch eingefroren");
    a.taste(Key::Z, STRG);
    assert!(eq_von(&a, &id).baender.is_empty(), "Strg+Z nimmt das gegriffene Band nicht in einem Schritt zurück");

    // dauerhaft: Maustaste im eingefrorenen Spektrum halten; erst ein Klick auf den Hintergrund löst
    a.hin(ruhe + vec2(40.0, 0.0));
    spielen(&mut a, &quellen, warten + 12);
    assert!(analyzer::gefroren(&a.h.ctx, &id));
    let halte = ruhe + vec2(40.0, 0.0);
    a.maus(halte, PointerButton::Primary, true, Modifiers::NONE);
    a.schritte((analyzer::GREIF_HALTEN_S * 60.0) as usize + 10);
    a.maus(halte, PointerButton::Primary, false, Modifiers::NONE);
    a.schritte(30);
    assert!(analyzer::gefroren(&a.h.ctx, &id), "langes Halten hält das Spektrum nicht fest");
    a.hin(pos2(10.0, 10.0));
    a.schritte(10);
    assert!(analyzer::gefroren(&a.h.ctx, &id), "dauerhaft eingefroren löst sich, wenn die Maus das Fenster verlässt");
    a.klick(ruhe);
    assert!(!analyzer::gefroren(&a.h.ctx, &id), "Klick auf den Hintergrund löst nicht");
    assert!(eq_von(&a, &id).baender.is_empty(), "der lösende Klick hat ein Band angelegt");

    // abgeschaltet (Analyzer-Feld): Die Maus kann ruhen, nichts friert ein
    a.klick_auf("Analyzer: Vor+Nach+SC");
    a.klick_auf("Spitzen greifen");
    assert!(!eq_von(&a, &id).analyzer.greifen);
    a.hin(ruhe);
    spielen(&mut a, &quellen, warten + 20);
    assert!(!analyzer::gefroren(&a.h.ctx, &id), "abgeschaltet friert das Spektrum trotzdem ein");
}

#[test]
fn kollisionen_mit_anderer_instanz() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let ids = spuren_mit_eq(&mut a, &["Bass", "Keys"]);
    let (bass, keys) = (geteilt(), geteilt());
    eigen::anzeige_vorgeben(&a.h.ctx, &ids[0], bass.clone());
    eigen::anzeige_vorgeben(&a.h.ctx, &ids[1], keys.clone());
    oeffnen(&mut a, &ids[0]);
    // beide Stimmen kräftig bei 330 Hz, dazu jede an einer eigenen Stelle
    let ton_bass = material(&[(330.0, 0.2), (80.0, 0.2)]);
    let ton_keys = material(&[(330.0, 0.15), (3000.0, 0.15)]);
    let quellen = [(&bass, ton_bass.as_slice()), (&keys, ton_keys.as_slice())];
    spielen(&mut a, &quellen, 10);
    assert!(analyzer::kollision_bereiche(&a.h.ctx, &ids[0]).is_empty(), "Kollisionen ohne externes Spektrum");
    assert!(!keys.anzeige.analyzer_an.load(Ordering::Relaxed), "der Analyzer der anderen Instanz läuft, obwohl niemand ihn zeigt");

    // Analyzer-Feld: externes Spektrum = Keys, Kollisionen an
    a.klick_auf("Analyzer: Vor+Nach+SC");
    a.klick_auf("Externes Spektrum wählen");
    a.klick_auf("Keys");
    assert_eq!(eigen::eq::fremd(&a.h.ctx, &ids[0]).as_deref(), Some(ids[1].as_str()));
    a.klick_auf("Kollisionen zeigen");
    assert!(eq_von(&a, &ids[0]).analyzer.kollision);
    spielen(&mut a, &quellen, 20);
    assert!(keys.anzeige.analyzer_an.load(Ordering::Relaxed), "der Analyzer der gewählten Instanz läuft nicht mit");
    let bereiche = analyzer::kollision_bereiche(&a.h.ctx, &ids[0]);
    assert!(bereiche.iter().any(|(von, bis)| *von < 330.0 && *bis > 330.0), "bei 330 Hz überdecken sich beide, aber: {bereiche:?}");
    assert!(!bereiche.iter().any(|(von, bis)| (*von < 80.0 && *bis > 80.0) || (*von < 3000.0 && *bis > 3000.0)), "Kollision, wo nur eine Stimme spielt: {bereiche:?}");

    // zurück auf den Sidechain-Eingang: keine Kollisionen mehr, der fremde Analyzer schaltet ab
    a.klick_auf("Externes Spektrum wählen");
    a.klick_auf("Sidechain-Eingang");
    spielen(&mut a, &quellen, 10);
    assert!(analyzer::kollision_bereiche(&a.h.ctx, &ids[0]).is_empty());
    assert!(!keys.anzeige.analyzer_an.load(Ordering::Relaxed), "der Analyzer der abgewählten Instanz läuft weiter");
}

#[test]
fn felder_der_fussleiste_und_kopfzone() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let id = spuren_mit_eq(&mut a, &["Bass"]).remove(0);
    let ax = oeffnen(&mut a, &id);

    // Analyzer-Feld: Überfahren klappt auf, Verlassen klappt zu
    assert!(!a.gibt_es("Analyzer Bereich: 90 dB"));
    let knopf = flaeche(&mut a, "Analyzer: Vor+Nach+SC").center();
    a.hin(knopf);
    a.schritte(3);
    assert!(a.gibt_es("Analyzer Bereich: 90 dB"), "Überfahren klappt das Analyzer-Feld nicht auf");
    a.hin(pos2(ax.x_von(100.0), ax.y_von(6.0)));
    a.schritte(40);
    assert!(!a.gibt_es("Analyzer Bereich: 90 dB"), "das Analyzer-Feld bleibt nach dem Verlassen offen");
    // Klick hält es offen
    a.klick(knopf);
    a.hin(pos2(ax.x_von(100.0), ax.y_von(6.0)));
    a.schritte(40);
    assert!(a.gibt_es("Analyzer Bereich: 90 dB"), "ein Klick hält das Analyzer-Feld nicht offen");
    a.klick_auf("Analyzer Bereich: 90 dB");
    a.klick_auf("120 dB");
    a.klick_auf("Analyzer Auflösung: Maximum");
    a.klick_auf("Hoch");
    a.klick_auf("Analyzer Tempo: Mittel");
    a.klick_auf("Schnell");
    a.klick_auf("Analyzer Neigung: 4,5 dB/Okt");
    a.klick_auf("3,0 dB/Okt");
    let az = eq_von(&a, &id).analyzer;
    assert_eq!((az.bereich_db, az.aufloesung, az.tempo, az.neigung), (120.0, 2, 3, 3.0));
    a.klick_auf("Analyzer: Spektrum vor dem EQ");
    assert!(!eq_von(&a, &id).analyzer.vor);
    assert!(a.gibt_es("Analyzer: Nach+SC"), "die Fußleiste nennt die gewählten Spektren nicht");
    a.klick_auf("Einfrieren");
    a.klick_auf("Analyzer: Nach+SC");

    // Ausgangsfeld: Überfahren klappt auf; Pegelanzeige aus; Gain-Skalierung
    assert!(a.gibt_es("Spitzenwert Ausgang"));
    let aus = flaeche(&mut a, "Ausgang: 0,0 dB").center();
    a.klick(aus);
    assert!(a.gibt_es("Gain-Skalierung") && a.gibt_es("Ausgang"), "Ausgangsfeld fehlt");
    a.klick_auf("Pegelanzeige");
    assert!(!eq_von(&a, &id).analyzer.pegel && !a.gibt_es("Spitzenwert Ausgang"), "Pegelanzeige lässt sich nicht abschalten");
    let regler = flaeche(&mut a, "Ausgang").center();
    a.ziehen(regler, regler - vec2(0.0, 20.0));
    // 72 dB auf 200 Punkte Weg; die ersten Punkte vergehen, bis das Ziehen erkannt ist
    let db = eq_von(&a, &id).ausgang_db;
    assert!(db > 4.0 && db < 7.5, "Ausgangsregler: {db} dB");
    a.taste(Key::Z, STRG);
    assert_eq!(eq_von(&a, &id).ausgang_db, 0.0);

    // Anzeigebereich oben rechts
    a.klick_auf("Anzeigebereich: ±12 dB");
    a.klick_auf("±6 dB");
    assert_eq!(eq_von(&a, &id).bereich_db, 6.0);

    // Umgehen in der Fußleiste
    a.klick_auf("Umgehen");
    assert!(umgangen(&a, &id));
    a.klick_auf("Einschalten");
    assert!(!umgangen(&a, &id));

    // Kopfzone: Rückgängig und Wiederholen lösen die Aktionen des Hauptfensters aus
    let ax = eigen::eq::achsen_gross(flaeche(&mut a, "Kanal-EQ Display"), 6.0);
    a.klick(pos2(ax.x_von(1000.0), ax.y_von(3.0)));
    assert_eq!(eq_von(&a, &id).baender.len(), 1);
    a.klick_auf("Rückgängig");
    assert!(eq_von(&a, &id).baender.is_empty(), "„Rückgängig“ in der Kopfzone wirkt nicht");
    a.klick_auf("Wiederholen");
    assert_eq!(eq_von(&a, &id).baender.len(), 1, "„Wiederholen“ in der Kopfzone wirkt nicht");

    // A/B: B beginnt als Kopie von A; Änderungen an B lassen A unberührt
    a.klick_auf("A/B: zu B wechseln");
    assert_eq!(eq_von(&a, &id).baender.len(), 1);
    a.klick_auf("Band 1");
    a.taste(Key::Delete, Modifiers::NONE);
    assert!(eq_von(&a, &id).baender.is_empty());
    a.schritte(24);
    a.klick_auf("A/B: zu A wechseln");
    assert_eq!(eq_von(&a, &id).baender.len(), 1, "A hat sich mit B geändert");
    // Kopieren legt A nach B
    a.klick_auf("A/B kopieren");
    a.klick_auf("A/B: zu B wechseln");
    assert_eq!(eq_von(&a, &id).baender.len(), 1, "„Kopieren“ legt A nicht nach B");
    assert!(a.gibt_es("Preset: Standard") && a.gibt_es("Sidechain") && a.gibt_es("Hilfe"));
}

#[test]
fn formen_flanken_phase_und_ausgang() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let id = spuren_mit_eq(&mut a, &["Bass"]).remove(0);
    baender(&mut a, &id, &[(1000.0, EqTyp::Glocke, 3.0), (40.0, EqTyp::Hochpass, 0.0)]);
    let ax = oeffnen(&mut a, &id);
    let weg = pos2(ax.x_von(6000.0), ax.y_von(9.0));

    // Formmenü: die neuen Arten, ohne die alte Kippe
    a.klick_auf("Band 1");
    a.klick_auf("Art: Glocke");
    for n in ["Kipp-Shelf", "Flache Kippe", "Allpass", "Bandpass"] {
        assert!(a.gibt_es(n), "„{n}“ fehlt im Formmenü");
    }
    assert!(!a.gibt_es("Kippe"), "die alte Kippe steht im Formmenü");
    a.klick_auf("Flache Kippe");
    assert_eq!(eq_von(&a, &id).band(0).unwrap().typ, EqTyp::FlachKippe);
    assert!(!a.gibt_es("Flanke: 12 dB/Okt"), "die flache Kippe hat keine Flanke");
    a.klick_auf("Art: Flache Kippe");
    a.klick_auf("Glocke");
    // Glocke: Flanken 12 bis 96 dB/Okt samt den Zwischenstufen (seit Q1, zweiter Schritt, auch
    // 18 dB/Okt), ohne 6 dB/Okt und ohne Steilwand
    a.klick_auf("Flanke: 12 dB/Okt");
    assert!(a.gibt_es("18 dB/Okt") && a.gibt_es("24 dB/Okt") && a.gibt_es("96 dB/Okt") && !a.gibt_es("6 dB/Okt") && !a.gibt_es("Steilwand"), "Flankenmenü der Glocke");
    a.klick_auf("24 dB/Okt");
    assert_eq!(eq_von(&a, &id).band(0).unwrap().wirksame_flanke(), 24);
    assert!(a.gibt_es("Flanke: 24 dB/Okt"));

    // Hochpass: Steilwand als letzte Stufe, auch mit dem Mausrad
    a.klick(weg);
    a.klick_auf("Band 2");
    a.klick_auf("Flanke: 12 dB/Okt");
    assert!(a.gibt_es("18 dB/Okt"));
    a.klick_auf("Steilwand");
    assert!(eq_von(&a, &id).band(1).unwrap().ist_steilwand(), "„Steilwand“ im Flankenmenü wirkt nicht");
    assert!(a.gibt_es("Flanke: Steilwand"));
    let punkt = flaeche(&mut a, "Band 2").center();
    a.mausrad(punkt, -1.0, Modifiers::NONE);
    let b = eq_von(&a, &id).band(1).cloned().unwrap();
    assert!(!b.ist_steilwand() && b.wirksame_flanke() == 96, "Mausrad zurück: {} dB/Okt, Steilwand {}", b.wirksame_flanke(), b.ist_steilwand());
    a.mausrad(punkt, 1.0, Modifiers::NONE);
    assert!(eq_von(&a, &id).band(1).unwrap().ist_steilwand(), "Mausrad vor: Steilwand nach 96 dB/Okt");
    a.schritte(30);
    a.taste(Key::Z, STRG);
    assert!(!eq_von(&a, &id).band(1).unwrap().ist_steilwand(), "Strg+Z nimmt die Steilwand nicht zurück");

    // Fußleiste: Phasenmodus, Auflösung (nur bei linearer Phase), Charakter
    a.klick(weg);
    assert!(!a.gibt_es("Auflösung: Mittel"));
    a.klick_auf("Phasenmodus: Ohne Latenz");
    a.klick_auf("Lineare Phase");
    assert_eq!(eq_von(&a, &id).phasenmodus, EqPhasenmodus::Linear);
    a.klick_auf("Auflösung: Mittel");
    a.klick_auf("Hoch");
    let e = eq_von(&a, &id);
    assert_eq!((e.aufloesung, e.latenz(48_000.0)), (EqAufloesung::Hoch, 9216));
    a.klick_auf("Phasenmodus: Lineare Phase");
    a.klick_auf("Natürliche Phase");
    assert_eq!(eq_von(&a, &id).phasenmodus, EqPhasenmodus::Natuerlich);
    assert!(!a.gibt_es("Auflösung: Hoch"), "die Auflösung gehört nur zur linearen Phase");
    a.klick_auf("Charakter: Sauber");
    a.klick_auf("Warm");
    assert_eq!(eq_von(&a, &id).charakter, EqCharakter::Warm);
    assert!(a.gibt_es("Charakter: Warm"));

    // Ausgangsfeld: Phase drehen, Auto Gain, Balance mit Art
    a.hin(weg);
    a.schritte(30);
    a.klick_auf("Ausgang: 0,0 dB");
    a.klick_auf("Phase drehen");
    a.klick_auf("Auto Gain");
    a.klick_auf("Balance-Art: Links/Rechts");
    let e = eq_von(&a, &id);
    assert!(e.phase_drehen && e.auto_gain && e.balance_art == EqBalanceArt::MitteSeite, "Schaltfelder im Ausgangsfeld: {} {} {:?}", e.phase_drehen, e.auto_gain, e.balance_art);
    assert!(a.gibt_es("Balance-Art: Mitte/Seite"));
    // der Ring um den Ausgangsregler stellt die Balance, der Regler darin den Pegel
    let ring = flaeche(&mut a, "Balance");
    let am_ring = pos2(ring.left() + 4.0, ring.center().y);
    a.ziehen(am_ring, am_ring - vec2(0.0, 40.0));
    let e = eq_von(&a, &id);
    assert!(e.balance > 0.2 && e.balance < 0.45, "Balance nach dem Ziehen am Ring: {}", e.balance);
    assert_eq!(e.ausgang_db, 0.0, "Ziehen am Ring hat den Pegel verstellt");
    a.taste(Key::Z, STRG);
    assert_eq!(eq_von(&a, &id).balance, 0.0);
}

/// Q-Zählung (Programmeinstellung, OSY-83): Regler, Parameteranzeige und Eingabe zählen wie
/// eingestellt, im Projekt steht immer die eigene Zählung.
#[test]
fn guete_zaehlung() {
    let mut kanal = Kanal::default();
    let pl = kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    if let Some(EigenGeraet::KanalEq(e)) = &mut pl.eigen {
        e.band_anlegen(500.0);
        e.band_mut(0).unwrap().gain_db = 4.0;
    }
    let id = pl.id.clone();
    let mut h = Harness::builder().with_size(vec2(1149.0, 690.0)).with_step_dt(1.0 / 60.0).with_context_setup(osynth::theme::einrichten).build_ui_state(
        |ui, z: &mut Allein| {
            let r = ui.ctx().content_rect();
            let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(r));
            kind.set_clip_rect(r);
            let mut d = eigen::Inhalt { pl: &mut z.pl, kanal_name: "Bass", kanal_farbe: osynth::theme::spurfarbe(3), sc_wahl: &[], status: &z.status, geteilt: None, schliessbar: false, instanzen: &[] };
            eigen::inhalt(&mut kind, &mut d);
        },
        Allein { pl: pl.clone(), status: osynth_engine::Status::default(), geteilt: None },
    );
    assert_eq!(eigen::eq::guete_zaehlung(&h.ctx), EqGueteZaehlung::Vorbild, "Vorgabe: wie das Vorbild");
    eigen::eq::waehlen(&h.ctx, &id, Some(0));
    let q = |h: &Harness<Allein>| match &h.state().pl.eigen {
        Some(EigenGeraet::KanalEq(e)) => e.baender[0].q,
        _ => unreachable!(),
    };
    let tippen = |h: &mut Harness<Allein>, text: &str| {
        for _ in 0..30 {
            h.step();
        }
        let p = h.query_all_by_label("Band 1 Q").last().map(|n| n.rect().center()).expect("Regler Q");
        h.event(Event::PointerMoved(p));
        for _ in 0..2 {
            for an in [true, false] {
                h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: an, modifiers: Modifiers::NONE });
                h.step();
            }
        }
        h.step();
        // (leerer Text: nur bestätigen, was das Feld vorschlägt)
        if !text.is_empty() {
            h.event(Event::Text(text.to_string()));
        }
        h.step();
        for an in [true, false] {
            h.event(Event::Key { key: Key::Enter, physical_key: None, pressed: an, repeat: false, modifiers: Modifiers::NONE });
            h.step();
        }
        h.step();
    };
    // wie das Vorbild: getippt 1 ist innen 1/√2 (der Butterworth-Verlauf)
    tippen(&mut h, "1");
    assert!((q(&h) - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9, "Zählung wie das Vorbild: Q innen {}", q(&h));
    // eigene Zählung: getippt 2,5 ist innen 2,5
    eigen::eq::guete_zaehlung_setzen(&h.ctx, EqGueteZaehlung::Eigen);
    tippen(&mut h, "2,5");
    assert_eq!(q(&h), 2.5, "eigene Zählung");

    // Shelf aus einem alten Projekt (Rechenstand r521): In der Zählung des Vorbilds hängt das
    // angezeigte Q von Art und Rechenstand ab (`anzeige_band`, `innen_band`), nicht nur von √2
    if let Some(EigenGeraet::KanalEq(e)) = &mut h.state_mut().pl.eigen {
        let b = e.band_mut(0).unwrap();
        (b.typ, b.stand, b.q) = (EqTyp::HoehenRegal, EQ_STAND_R521, 1.0);
    }
    eigen::eq::guete_zaehlung_setzen(&h.ctx, EqGueteZaehlung::Vorbild);
    tippen(&mut h, "4");
    let soll = EqGueteZaehlung::Vorbild.innen_band(EqTyp::HoehenRegal, EQ_STAND_R521, 4.0);
    assert!((soll - std::f64::consts::FRAC_1_SQRT_2 * 4f64.powf(EQ_GUETE_SHELF)).abs() < 1e-12 && (soll - 4.0 / std::f64::consts::SQRT_2).abs() > 1.0);
    assert!((q(&h) - soll).abs() < 1e-9, "altes Shelf, getippt 4: Q innen {} statt {soll}", q(&h));
    // das Feld schlägt beim nächsten Öffnen wieder 4 vor: Bestätigen ändert nichts
    tippen(&mut h, "");
    assert!((q(&h) - soll).abs() < 2e-3, "altes Shelf: Anzeige und Eingabe zählen verschieden ({} gegen {soll})", q(&h));
    // dasselbe Shelf im aktuellen Rechenstand zählt wie alle anderen Bänder
    if let Some(EigenGeraet::KanalEq(e)) = &mut h.state_mut().pl.eigen {
        e.band_mut(0).unwrap().stand = EQ_STAND;
    }
    tippen(&mut h, "4");
    assert!((q(&h) - 4.0 / std::f64::consts::SQRT_2).abs() < 1e-9, "Shelf im aktuellen Rechenstand: Q innen {}", q(&h));
}

/// Fenster allein (ohne App), wie im Beispiel `ansicht`.
struct Allein {
    pl: Plugin,
    status: osynth_engine::Status,
    geteilt: Option<Arc<Geteilt>>,
}

#[test]
fn ruhe_ohne_neuzeichnen() {
    let mut kanal = Kanal::default();
    let pl = kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    if let Some(EigenGeraet::KanalEq(e)) = &mut pl.eigen {
        e.band_anlegen(500.0);
        e.band_mut(0).unwrap().gain_db = 4.0;
    }
    // mit Anzeige aus der Engine, aber ohne Ton: Abgriffe und Pegel stehen still
    let t = geteilt();
    let id = pl.id.clone();
    let mut h = Harness::builder().with_size(vec2(1149.0, 690.0)).with_step_dt(1.0 / 60.0).with_max_steps(40).with_context_setup(osynth::theme::einrichten).build_ui_state(
        |ui, z: &mut Allein| {
            let r = ui.ctx().content_rect();
            let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(r));
            kind.set_clip_rect(r);
            let mut d = eigen::Inhalt { pl: &mut z.pl, kanal_name: "Bass", kanal_farbe: osynth::theme::spurfarbe(3), sc_wahl: &[], status: &z.status, geteilt: z.geteilt.as_deref(), schliessbar: false, instanzen: &[] };
            eigen::inhalt(&mut kind, &mut d);
        },
        Allein { pl: pl.clone(), status: osynth_engine::Status::default(), geteilt: Some(t.clone()) },
    );
    eigen::eq::waehlen(&h.ctx, &id, Some(0));
    // `try_run` läuft, bis kein neues Bild mehr angefordert wird; scheitert es, zeichnet das
    // Fenster ohne Anlass dauernd neu
    assert!(h.try_run().is_ok(), "das Fenster fordert in Ruhe dauernd neue Bilder an");
    // auch mit spektralem Band, aufgeklapptem Dynamikteil und freiem Auslöser
    if let Some(EigenGeraet::KanalEq(e)) = &mut h.state_mut().pl.eigen {
        let b = e.band_mut(0).unwrap();
        (b.dynamik_db, b.dyn_modus, b.dyn_ausloeser) = (-6.0, DynModus::Spektral, DynAusloeser::Frei);
    }
    eigen::eq::dynamik_aufklappen(&h.ctx, &id, 0, true);
    h.step();
    assert!(h.query_all_by_label("Band 1 Auslöser tief").next().is_some() && h.query_all_by_label("Band 1 Spektral Dichte").next().is_some());
    assert!(h.try_run().is_ok(), "das Fenster mit aufgeklapptem Dynamikteil fordert in Ruhe dauernd neue Bilder an");
    // kurz Ton, dann wieder Stille: Spektrum und Pegel fallen ab, danach ist wieder Ruhe
    let ton = material(&[(300.0, 0.2)]);
    for _ in 0..5 {
        t.anzeige.abgriff(AbgriffOrt::Vor).schreiben(&ton, &ton);
        t.anzeige.abgriff(AbgriffOrt::Nach).schreiben(&ton, &ton);
        t.anzeige.aus_spitze[0].setzen(0.2);
        h.step();
    }
    let mut ruhig = false;
    for _ in 0..40 {
        // jeder Durchlauf bis zu 40 Bilder: Der Abfall dauert einige Sekunden
        if h.try_run().is_ok() {
            ruhig = true;
            break;
        }
    }
    assert!(ruhig, "nach dem Ausklingen des Signals kommt das Fenster nicht zur Ruhe");

    // der echte Rechenkern (offline, nie hörbar): Solange Ton läuft, meldet er Pegel am Auslöser
    // und Regelung je Frequenz; nach der Stille kommt das Fenster wieder zur Ruhe
    let Some(e) = h.state().pl.eigen.clone() else { unreachable!() };
    t.abgleichen(&e);
    t.anzeige.analyzer_an.store(true, Ordering::Relaxed);
    let mut kern = osynth_geraete::Instanz::neu(t.clone(), SR as f64, 512);
    let mut lauf = |h: &mut Harness<Allein>, amp: f64, bilder: usize, pos: &mut usize| {
        for _ in 0..bilder {
            for _ in 0..10 {
                let mut l: Vec<f32> = (0..480).map(|i| (amp * (std::f64::consts::TAU * 500.0 * (*pos + i) as f64 / SR as f64).sin()) as f32).collect();
                *pos += 480;
                let mut r = l.clone();
                kern.prozess(&mut l, &mut r, None);
            }
            h.step();
        }
    };
    let mut pos = 0;
    lauf(&mut h, 0.3, 20, &mut pos);
    assert!(t.anzeige.eq.ausloeser_db(0) > -60.0, "der Kern meldet keinen Pegel am Auslöser: {}", t.anzeige.eq.ausloeser_db(0));
    assert!(h.try_run().is_err() || eigen::eq::schwellen_anzeige(&h.ctx, &id, 0).is_some_and(|(p, _)| p > -60.0), "mit Ton zeigt der Schwellen-Schieber keinen Pegel");
    lauf(&mut h, 0.0, 60, &mut pos);
    let mut ruhig = false;
    for _ in 0..40 {
        if h.try_run().is_ok() {
            ruhig = true;
            break;
        }
    }
    assert!(ruhig, "nach Ton durch den echten Kern kommt das Fenster in der Stille nicht zur Ruhe");
}

// ---------------------------------------------------------------------------
// Zweiter Schritt: Dynamik-Modi, spektrales Band, freier Auslöser, Abhören, EQ-Angleich
// ---------------------------------------------------------------------------

/// Ein Band im Modell ändern.
fn band_aendern(a: &mut Pr, id: &str, platz: u8, f: impl Fn(&mut EqBand) + 'static) {
    let id = id.to_string();
    a.h.state_mut().einstellen(move |p, _, _| {
        let g = p.spuren.iter_mut().flat_map(|s| &mut s.kanal.geraete).find(|g| g.id == id).unwrap();
        let Some(EigenGeraet::KanalEq(e)) = &mut g.eigen else { unreachable!() };
        f(e.band_mut(platz).unwrap());
    });
    a.schritte(4);
}

/// Maus weg vom Bedienfeld und warten, bis Hinweise und aufgeklappte Felder zu sind.
fn maus_weg(a: &mut Pr, ax: &Achsen) {
    a.hin(pos2(ax.x_von(60.0), ax.y_von(11.0)));
    a.schritte(30);
}

#[test]
fn dynamik_modi_klassisch_band_und_prozent() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let id = spuren_mit_eq(&mut a, &["Bass"]).remove(0);
    baender(&mut a, &id, &[(300.0, EqTyp::Glocke, 4.0), (3000.0, EqTyp::Glocke, 3.0)]);
    // wie aus einem alten Projekt: Band 1 statisch und „Klassisch“, Band 2 dynamisch und „Klassisch“
    band_aendern(&mut a, &id, 0, |b| b.dyn_modus = DynModus::Klassisch);
    band_aendern(&mut a, &id, 1, |b| (b.dyn_modus, b.dynamik_db) = (DynModus::Klassisch, -6.0));
    let ax = oeffnen(&mut a, &id);
    let band = |a: &Pr, platz: u8| eq_von(a, &id).band(platz).cloned().unwrap();

    // Band 1 wird dynamisch: Es bekommt den Modus „Band“, obwohl es als „Klassisch“ geladen ist
    a.klick_auf("Band 1");
    let ring = flaeche(&mut a, "Band 1 Dynamik");
    let am_ring = pos2(ring.center().x, ring.top() + 3.0);
    a.ziehen(am_ring, am_ring + vec2(0.0, 30.0));
    let b = band(&a, 0);
    assert!(b.dynamisch(), "Ziehen am Ring macht das Band nicht dynamisch");
    assert_eq!(b.dyn_modus, DynModus::Band, "ein Band, das dynamisch wird, bekommt den Modus „Band“");
    assert!(a.gibt_es("Spektral: aus") && !a.gibt_es("Dynamik-Modus: Klassisch (alt)"), "ein Band im Modus „Band“ zeigt den Spektral-Schalter");
    // ein Schritt zurück: wieder statisch und wieder „Klassisch“
    a.taste(Key::Z, STRG);
    let b = band(&a, 0);
    assert!(!b.dynamisch() && b.dyn_modus == DynModus::Klassisch, "Strg+Z nimmt Dynamik und Modus nicht in einem Schritt zurück: {} dB, {:?}", b.dynamik_db, b.dyn_modus);

    // Band 2 ist schon dynamisch und „Klassisch“: Es bleibt es, auch wenn man die Dynamik ändert
    maus_weg(&mut a, &ax);
    a.klick_auf("Band 2");
    let ring = flaeche(&mut a, "Band 2 Dynamik");
    let am_ring = pos2(ring.center().x, ring.top() + 3.0);
    a.ziehen(am_ring, am_ring + vec2(0.0, 12.0));
    let b = band(&a, 1);
    assert!(b.dynamik_db < -6.5, "Ziehen am Ring ändert die Dynamik nicht: {} dB", b.dynamik_db);
    assert_eq!(b.dyn_modus, DynModus::Klassisch, "ein dynamisches Band im Modus „Klassisch“ behält ihn");
    assert!(a.gibt_es("Dynamik-Modus: Klassisch (alt)") && !a.gibt_es("Spektral: aus"), "„Klassisch“ zeigt die Wahl des Modus statt des Spektral-Schalters");
    // aufgeklappt: die alten Regler in Millisekunden, kein Auslöser-Knopf
    a.klick_auf("Dynamik aufklappen");
    assert!(a.gibt_es("Band 2 Attack") && a.gibt_es("Band 2 Release"), "„Klassisch“ zeigt Attack und Release in Millisekunden");
    assert!(!a.gibt_es("Band 2 Dynamik Attack") && !a.gibt_es("Auslöser: Band"), "„Klassisch“ zeigt Regler der neuen Modi");

    // umschalten auf „Band“: im Menü steht der alte Modus als „Klassisch (alt)“
    maus_weg(&mut a, &ax);
    a.klick_auf("Dynamik-Modus: Klassisch (alt)");
    assert!(a.gibt_es("Klassisch (alt)") && a.gibt_es("Spektral"), "Menü des Dynamik-Modus");
    a.klick_auf("Band");
    assert_eq!(band(&a, 1).dyn_modus, DynModus::Band);
    assert!(a.gibt_es("Band 2 Dynamik Attack") && a.gibt_es("Band 2 Dynamik Release") && a.gibt_es("Auslöser: Band"), "Regler des Modus „Band“ fehlen");
    assert!(!a.gibt_es("Band 2 Attack") && !a.gibt_es("Dynamik-Modus: Klassisch (alt)"), "die Regler in Millisekunden gibt es nur für „Klassisch“");
    a.taste(Key::Z, STRG);
    assert_eq!(band(&a, 1).dyn_modus, DynModus::Klassisch, "Strg+Z nimmt den Wechsel des Modus nicht zurück");
    a.klick_auf("Wiederholen");
    assert_eq!(band(&a, 1).dyn_modus, DynModus::Band);

    // Attack und Release in Prozent: 50 % = von selbst
    let b = band(&a, 1);
    assert_eq!((b.dyn_attack, b.dyn_release), (0.5, 0.5));
    maus_weg(&mut a, &ax);
    let attack = flaeche(&mut a, "Band 2 Dynamik Attack").center();
    a.ziehen(attack, attack - vec2(0.0, 40.0));
    let release = flaeche(&mut a, "Band 2 Dynamik Release").center();
    a.ziehen(release, release + vec2(0.0, 40.0));
    let b = band(&a, 1);
    assert!(b.dyn_attack > 0.6 && b.dyn_attack <= 1.0, "Attack in Prozent: {}", b.dyn_attack);
    assert!(b.dyn_release < 0.4 && b.dyn_release >= 0.0, "Release in Prozent: {}", b.dyn_release);
    a.taste(Key::Z, STRG);
    assert_eq!(band(&a, 1).dyn_release, 0.5, "Strg+Z nimmt das Ziehen am Release-Regler nicht in einem Schritt zurück");
    // zuklappen: Attack und Release wieder 50 %, Schwelle automatisch
    let schieber = flaeche(&mut a, "Band 2 Schwelle");
    a.ziehen(pos2(schieber.center().x, schieber.top() + 20.0), schieber.center());
    assert!(!band(&a, 1).schwelle_auto);
    maus_weg(&mut a, &ax);
    a.klick_auf("Dynamik zuklappen: Schwelle, Attack und Release wieder automatisch");
    let b = band(&a, 1);
    assert!(b.schwelle_auto && b.dyn_attack == 0.5 && b.dyn_release == 0.5, "zugeklappt gilt die Automatik: auto {}, Attack {}, Release {}", b.schwelle_auto, b.dyn_attack, b.dyn_release);
    assert_eq!(b.dyn_modus, DynModus::Band, "Zuklappen ändert den Modus");
    assert!(!a.gibt_es("Band 2 Dynamik Attack"));
}

#[test]
fn spektrales_band_dichte_neigung_und_latenz() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let id = spuren_mit_eq(&mut a, &["Stimme"]).remove(0);
    baender(&mut a, &id, &[(3000.0, EqTyp::Glocke, 0.0)]);
    band_aendern(&mut a, &id, 0, |b| b.dynamik_db = -8.0);
    let ax = oeffnen(&mut a, &id);
    let band = |a: &Pr| eq_von(a, &id).band(0).cloned().unwrap();
    a.klick_auf("Band 1");
    let ohne = eq_von(&a, &id).latenz(SR as f64);
    assert_eq!(band(&a).dyn_modus, DynModus::Band);
    assert!(!a.gibt_es("Band 1 Spektral Dichte"));

    // Schalter am Buckel: das Band regelt spektral, die Latenz des Geräts wächst
    a.klick_auf("Spektral: aus");
    assert_eq!(band(&a).dyn_modus, DynModus::Spektral, "der Schalter am Buckel stellt nicht auf „Spektral“");
    let mit = eq_von(&a, &id).latenz(SR as f64);
    assert!(mit > ohne, "das spektrale Band kostet Latenz: {ohne} → {mit} Samples");
    // der Hinweis am Schalter nennt die Latenz
    let schalter = flaeche(&mut a, "Spektral: an").center();
    a.hin(schalter);
    a.schritte(60);
    let hinweis = format!("{mit} Samples Latenz");
    assert!(a.h.query_all_by_label_contains(&hinweis).next().is_some(), "der Hinweis am Spektral-Schalter nennt die Latenz ({hinweis}) nicht");
    maus_weg(&mut a, &ax);

    // aufgeklappt: Dichte und Neigung
    a.klick_auf("Dynamik aufklappen");
    assert!(a.gibt_es("Band 1 Spektral Dichte") && a.gibt_es("Spektral: Neigung") && a.gibt_es("Band 1 Dynamik Attack"), "Regler des spektralen Bands fehlen");
    let dichte = flaeche(&mut a, "Band 1 Spektral Dichte").center();
    let vorher = band(&a).spektral_dichte;
    a.ziehen(dichte, dichte + vec2(20.0, 0.0));
    let nachher = band(&a).spektral_dichte;
    assert!(nachher > vorher, "Dichte: {vorher} → {nachher}");
    a.taste(Key::Z, STRG);
    assert_eq!(band(&a).spektral_dichte, vorher, "Strg+Z nimmt das Ziehen an der Dichte nicht in einem Schritt zurück");
    maus_weg(&mut a, &ax);
    let neigung = band(&a).spektral_neigung;
    a.klick_auf("Spektral: Neigung");
    assert_eq!(band(&a).spektral_neigung, !neigung, "der Schalter „Neigung“ wirkt nicht");

    // wieder aus: Modus „Band“, Dichte und Neigung verschwinden, die Latenz ist zurück
    maus_weg(&mut a, &ax);
    a.klick_auf("Spektral: an");
    assert_eq!(band(&a).dyn_modus, DynModus::Band);
    assert_eq!(eq_von(&a, &id).latenz(SR as f64), ohne);
    assert!(!a.gibt_es("Band 1 Spektral Dichte") && !a.gibt_es("Spektral: Neigung"));
}

#[test]
fn ausloeser_frei_mit_zwei_grenzen() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let id = spuren_mit_eq(&mut a, &["Stimme"]).remove(0);
    baender(&mut a, &id, &[(1000.0, EqTyp::Glocke, 0.0)]);
    band_aendern(&mut a, &id, 0, |b| b.dynamik_db = -8.0);
    let ax = oeffnen(&mut a, &id);
    let band = |a: &Pr| eq_von(a, &id).band(0).cloned().unwrap();
    a.klick_auf("Band 1");
    a.klick_auf("Dynamik aufklappen");
    assert!(!a.gibt_es("Band 1 Auslöser tief"), "die Linie des freien Auslösers steht, obwohl der Auslöser dem Band folgt");
    maus_weg(&mut a, &ax);
    a.klick_auf("Auslöser: Band");
    assert_eq!(band(&a).dyn_ausloeser, DynAusloeser::Frei);
    assert!(a.gibt_es("Auslöser: Frei") && a.gibt_es("Band 1 Auslöser tief") && a.gibt_es("Band 1 Auslöser hoch"), "Griffe des freien Auslösers fehlen");

    // die beiden Griffe ziehen die Grenzen
    maus_weg(&mut a, &ax);
    let tief = flaeche(&mut a, "Band 1 Auslöser tief").center();
    a.ziehen(tief, pos2(ax.x_von(200.0), tief.y));
    let hoch = flaeche(&mut a, "Band 1 Auslöser hoch").center();
    let hoch_vorher = band(&a).ausloeser_hoch;
    a.ziehen(hoch, pos2(ax.x_von(5000.0), hoch.y));
    let b = band(&a);
    assert!((b.ausloeser_tief / 200.0).log2().abs() < 0.08, "untere Grenze: {} Hz", b.ausloeser_tief);
    assert!((b.ausloeser_hoch / 5000.0).log2().abs() < 0.08, "obere Grenze: {} Hz", b.ausloeser_hoch);
    a.taste(Key::Z, STRG);
    assert_eq!(band(&a).ausloeser_hoch, hoch_vorher, "Strg+Z nimmt das Ziehen der oberen Grenze nicht in einem Schritt zurück");
    a.klick_auf("Wiederholen");
    // das Stück dazwischen verschiebt beide: Das Verhältnis bleibt
    let b = band(&a);
    let verhaeltnis = b.ausloeser_hoch / b.ausloeser_tief;
    let mitte = flaeche(&mut a, "Band 1 Auslöser-Bereich").center();
    a.ziehen(mitte, mitte + vec2(60.0, 0.0));
    let c = band(&a);
    assert!(c.ausloeser_tief > b.ausloeser_tief * 1.2 && c.ausloeser_hoch > b.ausloeser_hoch * 1.2, "der Bereich verschiebt sich nicht: {} … {} Hz", c.ausloeser_tief, c.ausloeser_hoch);
    assert!((c.ausloeser_hoch / c.ausloeser_tief / verhaeltnis - 1.0).abs() < 0.02, "beim Verschieben ändert sich die Breite");
    // die Grenzen kreuzen sich nicht
    let tief = flaeche(&mut a, "Band 1 Auslöser tief").center();
    a.ziehen(tief, pos2(ax.x_von(15_000.0), tief.y));
    let c = band(&a);
    assert!(c.ausloeser_tief < c.ausloeser_hoch, "die untere Grenze liegt über der oberen: {} … {} Hz", c.ausloeser_tief, c.ausloeser_hoch);

    // zurück auf „Band“: Die Linie verschwindet, die Grenzen bleiben für das nächste Mal
    maus_weg(&mut a, &ax);
    a.klick_auf("Auslöser: Frei");
    assert_eq!(band(&a).dyn_ausloeser, DynAusloeser::Band);
    assert!(!a.gibt_es("Band 1 Auslöser tief"));
    assert_eq!(band(&a).ausloeser_hoch, c.ausloeser_hoch);
}

#[test]
fn abhoeren_nur_solange_gehalten() {
    use osynth_geraete::eq::{Abhoeren, abhoeren_code};
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let id = spuren_mit_eq(&mut a, &["Stimme"]).remove(0);
    baender(&mut a, &id, &[(500.0, EqTyp::Glocke, 3.0), (2000.0, EqTyp::Glocke, 0.0)]);
    band_aendern(&mut a, &id, 1, |b| b.dynamik_db = -8.0);
    let t = geteilt();
    eigen::anzeige_vorgeben(&a.h.ctx, &id, t.clone());
    let ax = oeffnen(&mut a, &id);
    let wunsch = |t: &Arc<Geteilt>| t.abhoeren.load(Ordering::Relaxed);
    assert_eq!(wunsch(&t), 0);

    // Kopfhörer in der Parameteranzeige: Der Wert steht, solange die Maustaste gehalten wird
    a.klick_auf("Band 2");
    let knopf = flaeche(&mut a, "Band abhören").center();
    a.hin(knopf);
    a.maus(knopf, PointerButton::Primary, true, Modifiers::NONE);
    a.schritte(20);
    assert_eq!(wunsch(&t), abhoeren_code(1, Abhoeren::Band), "während des Haltens steht der Wunsch nicht");
    assert_eq!(eigen::eq::abhoert(&a.h.ctx, &id), abhoeren_code(1, Abhoeren::Band));
    a.maus(knopf, PointerButton::Primary, false, Modifiers::NONE);
    a.schritte(3);
    assert_eq!(wunsch(&t), 0, "nach dem Loslassen wird weiter abgehört");
    assert_eq!(eq_von(&a, &id).baender.len(), 2, "Abhören ändert das Projekt");

    // Kopfhörer im Dynamikteil: der Auslöser des Bands
    a.klick_auf("Dynamik aufklappen");
    maus_weg(&mut a, &ax);
    let knopf = flaeche(&mut a, "Auslöser abhören").center();
    a.hin(knopf);
    a.maus(knopf, PointerButton::Primary, true, Modifiers::NONE);
    a.schritte(5);
    assert_eq!(wunsch(&t), abhoeren_code(1, Abhoeren::Ausloeser));
    // das Fenster verliert die Eingabe: Abhören endet, auch wenn die Taste noch gehalten wird
    a.h.input_mut().focused = false;
    a.schritte(3);
    assert_eq!(wunsch(&t), 0, "ohne Eingabe hört das Fenster weiter ab");
    a.h.input_mut().focused = true;
    a.schritte(3);
    assert_eq!(wunsch(&t), abhoeren_code(1, Abhoeren::Ausloeser));
    // das Fenster schließt, während gehalten wird: 0
    eigen::schliessen(&a.h.ctx, &id);
    a.schritte(3);
    assert_eq!(wunsch(&t), 0, "nach dem Schließen des Fensters wird weiter abgehört");
    a.maus(knopf, PointerButton::Primary, false, Modifiers::NONE);
    assert!(!eq_von(&a, &id).band(1).unwrap().schwelle_auto || eq_von(&a, &id).band(1).unwrap().dynamisch());
}

/// Weißes Rauschen (fester Zufall); `hoehen` < 1 senkt die Höhen ab etwa 1 kHz auf diesen Faktor.
fn rauschen(hoehen: f64) -> Vec<f32> {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let k = 1.0 - (-std::f64::consts::TAU * 1000.0 / SR as f64).exp();
    let mut tief = 0.0;
    (0..16_384)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let w = ((x >> 40) as f64 / (1u64 << 24) as f64 - 0.5) * 0.4;
            tief += k * (w - tief);
            (tief + (w - tief) * hoehen) as f32
        })
        .collect()
}

/// Spielen, bis der Angleich von Eingang und Bezug mindestens `s` Sekunden hat.
fn aufnehmen(a: &mut Pr, id: &str, quellen: &[(&Arc<Geteilt>, &[f32])], s: f64, bezug: bool) {
    for _ in 0..400 {
        spielen(a, quellen, 1);
        let (e, b) = eigen::eq::angleich::dauer(&a.h.ctx, id);
        if e >= s && (b >= s || !bezug) {
            return;
        }
    }
    panic!("der Angleich nimmt nicht auf: {:?}", eigen::eq::angleich::dauer(&a.h.ctx, id));
}

#[test]
fn angleich_von_der_aufnahme_bis_zu_den_baendern() {
    use eigen::eq::angleich;
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let ids = spuren_mit_eq(&mut a, &["Stimme", "Vorlage"]);
    let (stimme, vorlage) = (geteilt(), geteilt());
    eigen::anzeige_vorgeben(&a.h.ctx, &ids[0], stimme.clone());
    eigen::anzeige_vorgeben(&a.h.ctx, &ids[1], vorlage.clone());
    let ax = oeffnen(&mut a, &ids[0]);
    // die Vorlage hat rund 9 dB weniger Höhen
    let (hell, dunkel) = (rauschen(1.0), rauschen(0.355));
    let quellen = [(&stimme, hell.as_slice()), (&vorlage, dunkel.as_slice())];

    // Start über das Menü der eigenen Kachel in der Instanzliste
    a.klick_auf("Instanzen");
    let kachel = flaeche(&mut a, "Instanz Stimme").center();
    a.hin(kachel);
    a.klick_auf("Instanz Stimme Menü");
    a.klick_auf("Angleichen …");
    assert!(angleich::offen(&a.h.ctx, &ids[0]) && !eigen::eq::instanzliste_offen(&a.h.ctx, &ids[0]), "„Angleichen …“ öffnet den Angleich nicht");
    assert!(a.gibt_es("Eingang aufnehmen") && a.gibt_es("Bezug aufnehmen") && a.gibt_es("Bezug: Vorlage"), "Schritt 1 des Angleichs fehlt");
    assert!(angleich::differenz_bei(&a.h.ctx, &ids[0], 1000.0).is_none(), "Differenz ohne Aufnahme");
    // „Angleichen“ ist gesperrt, solange nichts aufgenommen ist
    assert!(a.h.query_all_by_label("Angleichen ›").all(|n| n.accesskit_node().is_disabled()));

    // 1. aufnehmen: Eingang und der Ausgang der anderen Instanz
    aufnehmen(&mut a, &ids[0], &quellen, 1.5, true);
    assert!(vorlage.anzeige.analyzer_an.load(Ordering::Relaxed), "der Analyzer der Bezugs-Instanz läuft nicht mit");
    let d = |a: &Pr, f: f64| angleich::differenz_bei(&a.h.ctx, &ids[0], f).expect("Differenz steht");
    let gefaelle = d(&a, 10_000.0) - d(&a, 100.0);
    assert!((gefaelle + 9.0).abs() < 2.0, "Differenz Höhen gegen Tiefen: {gefaelle} dB statt −9");
    // anhalten: Die Aufnahme des Eingangs bleibt stehen
    a.klick_auf("Eingang aufnehmen");
    let vorher = angleich::dauer(&a.h.ctx, &ids[0]);
    spielen(&mut a, &quellen, 6);
    let nachher = angleich::dauer(&a.h.ctx, &ids[0]);
    assert!(nachher.0 == vorher.0 && nachher.1 > vorher.1, "angehalten läuft der Eingang weiter: {vorher:?} → {nachher:?}");

    // 2. anpassen: Die Rechnung läuft im Hintergrund, der Schieber beginnt beim Vorschlag
    assert!(eq_von(&a, &ids[0]).baender.is_empty());
    a.klick_auf("Angleichen ›");
    let ctx = a.h.ctx.clone();
    a.bis(30.0, "Vorschlag des Angleichs", |_| angleich::vorschlag(&ctx, &ids[0]).is_some());
    let vorschlag = angleich::vorschlag(&a.h.ctx, &ids[0]).unwrap();
    assert!(!vorschlag.is_empty() && vorschlag.len() <= EQ_BAENDER, "Vorschlag: {} Bänder", vorschlag.len());
    assert!(eq_von(&a, &ids[0]).baender.is_empty(), "die Vorschau legt schon Bänder an");
    assert!(a.gibt_es("Zahl der Bänder") && a.gibt_es("Fertig") && a.gibt_es("‹ Aufnehmen"));
    // Schieber nach rechts: mehr Bänder
    let schieber = flaeche(&mut a, "Zahl der Bänder").center();
    a.ziehen(schieber, schieber + vec2(26.0, 0.0));
    a.bis(30.0, "Angleich mit mehr Bändern", |_| angleich::vorschlag(&ctx, &ids[0]).is_some_and(|v| v.len() > vorschlag.len()));
    let mehr = angleich::vorschlag(&a.h.ctx, &ids[0]).unwrap();
    assert!(mehr.len() >= 2, "{} Bänder", mehr.len());

    // 3. Fertig: Die Bänder liegen an, sind gewählt, und ein Strg+Z nimmt alle zurück
    a.klick_auf("Fertig");
    let e = eq_von(&a, &ids[0]);
    assert_eq!(e.baender.len(), mehr.len(), "„Fertig“ legt die vorgeschlagenen Bänder nicht an");
    assert!(!angleich::offen(&a.h.ctx, &ids[0]) && a.gibt_es("Band 1"), "nach „Fertig“ zeigt das Fenster wieder die Bänder");
    assert_eq!(eigen::eq::auswahl(&a.h.ctx, &ids[0]).len(), mehr.len());
    // die angelegten Bänder senken die Höhen
    let kurve = |f: f64| osynth_geraete::eq::soll::gesamt_db(&e, f);
    assert!(kurve(10_000.0) - kurve(100.0) < -5.0, "die Bänder bilden die Differenz nicht nach: {} dB", kurve(10_000.0) - kurve(100.0));
    a.taste(Key::Z, STRG);
    assert!(eq_von(&a, &ids[0]).baender.is_empty(), "Strg+Z nimmt den Angleich nicht in einem Schritt zurück");

    // Start über das Rechtsklick-Menü; der Eingang lässt sich als Bezugsspektrum sichern
    a.rechtsklick(pos2(ax.x_von(5000.0), ax.y_von(-9.0)));
    a.klick_auf("Angleichen …");
    assert!(angleich::offen(&a.h.ctx, &ids[0]));
    aufnehmen(&mut a, &ids[0], &quellen, 1.5, true);
    a.klick_auf("Bezug: Vorlage");
    a.klick_auf("Eingang als Bezugsspektrum sichern");
    let e = eq_von(&a, &ids[0]);
    assert_eq!(e.bezugsspektren.len(), 1, "das Bezugsspektrum liegt nicht beim Gerät im Projekt");
    assert_eq!(e.bezugsspektren[0].name, "Stimme 1");
    assert!(e.bezugsspektren[0].db.iter().all(|v| v.is_finite()) && e.bezugsspektren[0].db.len() == osynth_geraete::eq::angleich::RASTER_PUNKTE);
    // … und als Bezug wählen: Gegen das eigene Spektrum ist die Differenz null
    a.klick_auf("Bezug: Vorlage");
    a.klick_auf("Stimme 1");
    spielen(&mut a, &quellen, 4);
    assert!(a.gibt_es("Bezug: Stimme 1") && !a.gibt_es("Bezug aufnehmen"), "ein gespeichertes Spektrum wird nicht aufgenommen");
    for f in [100.0, 1000.0, 10_000.0] {
        assert!(d(&a, f).abs() < 1.0, "Differenz gegen das eigene Spektrum bei {f} Hz: {} dB", d(&a, f));
    }
    // schließen übernimmt nichts
    a.klick_auf("Angleich schließen");
    assert!(!angleich::offen(&a.h.ctx, &ids[0]) && eq_von(&a, &ids[0]).baender.is_empty());

    // das Bezugsspektrum übersteht Sichern und neu Öffnen und steht auch der anderen Instanz zur Wahl
    a.sichern();
    let wurzel = a.beenden();
    let mut a = starten(&wurzel);
    let e = eq_von(&a, &ids[0]);
    assert_eq!((e.bezugsspektren.len(), e.bezugsspektren[0].name.as_str()), (1, "Stimme 1"), "das Bezugsspektrum geht beim Sichern verloren");
    eigen::anzeige_vorgeben(&a.h.ctx, &ids[1], vorlage.clone());
    let ax = oeffnen(&mut a, &ids[1]);
    a.rechtsklick(pos2(ax.x_von(5000.0), ax.y_von(-9.0)));
    a.klick_auf("Angleichen …");
    a.klick_auf("Bezug: Stimme");
    assert!(a.gibt_es("Stimme 1"), "das Bezugsspektrum der anderen Instanz steht nicht zur Wahl");
}

#[test]
fn formleiste_verlauf_grau_ab_und_instanzliste() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let ids = spuren_mit_eq(&mut a, &["Bass", "Keys"]);
    let id = ids[0].clone();
    let ax = oeffnen(&mut a, &id);
    let gesperrt = |a: &mut Pr, name: &str| {
        a.h.step();
        a.h.query_all_by_label(name).any(|n| n.accesskit_node().is_disabled())
    };

    // Rückgängig und Wiederholen sind grau, wenn es nichts gibt
    assert!(gesperrt(&mut a, "Wiederholen"), "„Wiederholen“ ist bedienbar, obwohl nichts zurückgenommen ist");
    a.klick(pos2(ax.x_von(1000.0), ax.y_von(6.0)));
    assert_eq!(eq_von(&a, &id).baender.len(), 1);
    assert!(!gesperrt(&mut a, "Rückgängig") && gesperrt(&mut a, "Wiederholen"));
    a.klick_auf("Rückgängig");
    assert!(eq_von(&a, &id).baender.is_empty());
    assert!(!gesperrt(&mut a, "Wiederholen"), "nach „Rückgängig“ bleibt „Wiederholen“ grau");
    a.klick_auf("Wiederholen");
    assert!(gesperrt(&mut a, "Wiederholen"));
    assert_eq!(eq_von(&a, &id).baender.len(), 1);

    // Formleiste in der Parameteranzeige: Symbole statt Menü
    a.klick_auf("Band 1");
    assert!(!a.gibt_es("Form Höhen-Shelf"));
    a.klick_auf("Form wählen");
    for t in [EqTyp::Glocke, EqTyp::TiefenRegal, EqTyp::HoehenRegal, EqTyp::Kerbe, EqTyp::Bandpass] {
        assert!(a.gibt_es(&format!("Form {}", t.name())), "Form {} fehlt in der Leiste", t.name());
    }
    a.klick_auf(&format!("Form {}", EqTyp::HoehenRegal.name()));
    assert_eq!(eq_von(&a, &id).baender[0].typ, EqTyp::HoehenRegal, "die Formleiste stellt die Form nicht");
    a.taste(Key::Z, STRG);
    assert_eq!(eq_von(&a, &id).baender[0].typ, EqTyp::Glocke);

    // A/B: Der Buchstabe folgt Strg+Z. A hat ein Band, B bekommt keins.
    maus_weg(&mut a, &ax);
    a.klick_auf("A/B: zu B wechseln");
    a.klick_auf("Band 1");
    a.taste(Key::Delete, Modifiers::NONE);
    a.schritte(24);
    assert!(eq_von(&a, &id).baender.is_empty());
    a.klick_auf("A/B: zu A wechseln");
    assert_eq!(eq_von(&a, &id).baender.len(), 1);
    assert!(a.gibt_es("A/B: zu B wechseln"), "nach dem Wechsel steht A");
    // Strg+Z nimmt den Wechsel zurück: zu hören ist wieder B, also zeigt der Knopf B
    a.taste(Key::Z, STRG);
    assert!(eq_von(&a, &id).baender.is_empty());
    assert!(a.gibt_es("A/B: zu A wechseln"), "Strg+Z stellt B wieder her, der Knopf zeigt aber A");
    // … und der andere Zustand ist weiter A mit seinem Band
    a.klick_auf("A/B: zu A wechseln");
    assert_eq!(eq_von(&a, &id).baender.len(), 1, "nach Strg+Z ist A verloren");

    // Instanzliste: die eigene Instanz groß, die anderen klein
    a.klick_auf("Instanzen");
    let (eigene, andere) = (flaeche(&mut a, "Instanz Bass"), flaeche(&mut a, "Instanz Keys"));
    assert!(eigene.height() > andere.height() * 2.0, "die gewählte Instanz ist nicht groß: {} gegen {}", eigene.height(), andere.height());
    assert_eq!(eigene.left(), andere.left(), "die Kacheln stehen nicht bündig rechts neben den Namen");
    let liste = flaeche(&mut a, "Instanzen des Kanal-EQ");
    assert!(eigene.left() > liste.left() + 100.0, "links neben der Kachel ist kein Platz für den Spurnamen");
    // Bänder der eigenen Instanz kopieren und in die andere einfügen
    a.hin(eigene.center());
    a.klick_auf("Instanz Bass Menü");
    a.klick_auf("Bänder kopieren");
    a.klick_auf("Instanz Keys");
    assert!(eigen::ist_offen(&a.h.ctx, &ids[1]));
    a.rechtsklick(pos2(ax.x_von(5000.0), ax.y_von(-9.0)));
    a.klick_auf("Einfügen");
    assert_eq!(eq_von(&a, &ids[1]).baender.len(), 1, "„Bänder kopieren“ aus der Instanzliste");
}

/// Gemeinsame Bausteine (`eigen/vorbild.rs`): Regler und Schieber folgen der Maus ab dem
/// Drücken. egui erkennt das Ziehen erst nach rund 6 Punkten; die gingen früher verloren.
#[test]
fn regler_und_schieber_verlieren_keinen_ziehweg() {
    use osynth::eigen::vorbild;
    let mut h = Harness::builder().with_size(vec2(400.0, 300.0)).with_step_dt(1.0 / 60.0).with_context_setup(osynth::theme::einrichten).build_ui_state(
        |ui, werte: &mut (f64, f64)| {
            let (_, neu) = vorbild::regler_bedienen(ui, egui::Id::unique("probe-regler"), Rect::from_center_size(pos2(100.0, 150.0), vec2(60.0, 60.0)), "Probe Regler", werte.0, werte.0, 0.5);
            werte.0 = neu;
            let (_, neu) = vorbild::schieber(ui, &vorbild::Palette::EQ, egui::Id::unique("probe-schieber"), Rect::from_min_size(pos2(200.0, 146.0), vec2(150.0, 8.0)), "Probe Schieber", werte.1, werte.1, 0.5);
            werte.1 = neu;
        },
        (0.5, 0.5),
    );
    let ziehen = |h: &mut Harness<(f64, f64)>, von: Pos2, um: egui::Vec2| {
        h.event(Event::PointerMoved(von));
        h.event(Event::PointerButton { pos: von, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.step();
        for i in 1..=20 {
            h.event(Event::PointerMoved(von + um * (i as f32 / 20.0)));
            h.step();
        }
        h.event(Event::PointerButton { pos: von + um, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.step();
    };
    // 40 Punkte nach oben von 200 Punkten Reglerweg: genau 0,2
    ziehen(&mut h, pos2(100.0, 150.0), vec2(0.0, -40.0));
    assert!((h.state().0 - (0.5 + 40.0 / vorbild::REGLER_WEG)).abs() < 1e-6, "Regler nach 40 Punkten: {}", h.state().0);
    // 30 Punkte nach rechts auf 150 Punkten Bahn: genau 0,2
    ziehen(&mut h, pos2(275.0, 150.0), vec2(30.0, 0.0));
    assert!((h.state().1 - 0.7).abs() < 1e-6, "Schieber nach 30 Punkten: {}", h.state().1);
    // ein Klick ohne Weg ändert nichts
    ziehen(&mut h, pos2(100.0, 150.0), vec2(0.0, 0.0));
    assert!((h.state().0 - 0.7).abs() < 1e-6);
}

// ---------------------------------------------------------------------------
// Dritter Schritt: Anzeige aus dem Rechenkern (gezackte Kurve, Pegel am Auslöser), Dynamik
// umgehen, Bezugsspektren umbenennen und löschen
// ---------------------------------------------------------------------------

/// Den echten Rechenkern des Kanal-EQ offline rechnen lassen (nie hörbar): `sek` Sekunden lang
/// `signal` (wiederholt), je 0,1 s ein Bild. Vor jedem Bild bekommt der Kern die Einstellungen
/// aus dem Projekt, wie es sonst die Engine tut. Liefert den Ausgang der letzten 0,1 s.
fn kern_spielen(a: &mut Pr, kern: &mut osynth_geraete::Instanz, id: &str, signal: &[f32], pos: &mut usize, sek: f64) -> Vec<f32> {
    let mut aus = Vec::new();
    for _ in 0..(sek * 10.0).round() as usize {
        kern.geteilt().abgleichen(&EigenGeraet::KanalEq(eq_von(a, id)));
        aus.clear();
        for _ in 0..10 {
            let mut l: Vec<f32> = (0..480).map(|i| signal[(*pos + i) % signal.len()]).collect();
            *pos += 480;
            let mut r = l.clone();
            kern.prozess(&mut l, &mut r, None);
            aus.extend_from_slice(&l);
        }
        a.h.step();
    }
    aus
}

fn effektivwert(v: &[f32]) -> f64 {
    (v.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / v.len().max(1) as f64).sqrt()
}

#[test]
fn gezackte_kurve_pegel_im_schieber_und_dynamik_umgehen() {
    use eigen::eq::anzeige::{kurven_gerechnet, summe_y_bei};
    use osynth_geraete::eq::anzeige::{SPEKTRAL_PUNKTE, SpektralKurve};
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let id = spuren_mit_eq(&mut a, &["Stimme"]).remove(0);
    baender(&mut a, &id, &[(2000.0, EqTyp::Glocke, 0.0)]);
    band_aendern(&mut a, &id, 0, |b| (b.dynamik_db, b.dyn_modus, b.schwelle_auto, b.schwelle_db) = (-12.0, DynModus::Spektral, false, -46.0));
    let t = geteilt();
    t.abgleichen(&EigenGeraet::KanalEq(eq_von(&a, &id)));
    let mut kern = osynth_geraete::Instanz::neu(t.clone(), SR as f64, 512);
    eigen::anzeige_vorgeben(&a.h.ctx, &id, t.clone());
    let ax = oeffnen(&mut a, &id);
    a.klick_auf("Band 1");
    // (die Schwelle steht von Hand: Der Dynamikteil ist schon offen)
    assert!(a.gibt_es("Band 1 Schwelle") && !a.gibt_es("Dynamik aufklappen"));
    maus_weg(&mut a, &ax);
    let band = |a: &Pr| eq_von(a, &id).band(0).cloned().unwrap();
    let ctx = a.h.ctx.clone();
    // ein Ton mitten im Band (2 kHz, Spitze −12 dBFS) über leisem Rauschen; genau 1 s lang, also nahtlos
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let ton: Vec<f32> = (0..SR as usize)
        .map(|i| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let rauschen = ((x >> 40) as f64 / (1u64 << 24) as f64 - 0.5) * 0.004;
            (rauschen + 0.25 * (std::f64::consts::TAU * 2000.0 * i as f64 / SR as f64).sin()) as f32
        })
        .collect();
    let stille = vec![0.0f32; 4800];
    let mut pos = 0;
    // Regelung des Kerns bei der Frequenz `f` (nächste Stützstelle)
    let kern_db = |f: f32| {
        let k = t.anzeige.eq.spektral(0).expect("Platz 1");
        let (von, bis) = k.bereich_hz();
        assert!(von > 0.0 && bis > von, "der Kern meldet keine Regelung je Frequenz: {von} … {bis}");
        let i = (0..SPEKTRAL_PUNKTE).min_by(|a, b| (SpektralKurve::frequenz(von, bis, *a) / f).ln().abs().total_cmp(&(SpektralKurve::frequenz(von, bis, *b) / f).ln().abs())).unwrap();
        (SpektralKurve::frequenz(von, bis, i), k.db[i].lesen())
    };
    // y der gelben Kurve in dB (das Band hat 0 dB Gain: Die Kurve ist die Regelung allein)
    let kurve_db = |f: f32| {
        let y = summe_y_bei(&ctx, &id, ax.x_von(f as f64)).expect("Summenkurve");
        (ax.y_von(0.0) - y) as f64 / (ax.y_von(0.0) - ax.y_von(1.0)) as f64
    };

    // --- mit Ton: Die Kurve folgt der Regelung je Frequenz
    kern_spielen(&mut a, &mut kern, &id, &ton, &mut pos, 4.0);
    let (f_ton, am_ton) = kern_db(2000.0);
    let (f_neben, daneben) = kern_db(1200.0);
    assert!(am_ton < -3.0, "der Kern regelt am Ton nicht: {am_ton} dB");
    assert!(daneben > am_ton + 2.0, "der Kern regelt neben dem Ton genauso stark: {daneben} gegen {am_ton} dB");
    assert!((kurve_db(f_ton) - am_ton as f64).abs() < 0.6, "gelbe Kurve am Ton: {} dB, der Kern meldet {am_ton}", kurve_db(f_ton));
    assert!((kurve_db(f_neben) - daneben as f64).abs() < 0.6, "gelbe Kurve neben dem Ton: {} dB, der Kern meldet {daneben}", kurve_db(f_neben));
    // … und nur neu gerechnet, wenn der Kern ein neues Spektrum meldet
    let gerechnet = kurven_gerechnet(&ctx, &id);
    a.schritte(12);
    assert_eq!(kurven_gerechnet(&ctx, &id), gerechnet, "die Kurven werden ohne neues Spektrum neu gerechnet");
    kern_spielen(&mut a, &mut kern, &id, &ton, &mut pos, 0.5);
    assert!(kurven_gerechnet(&ctx, &id) > gerechnet, "ein neues Spektrum rechnet die Kurven nicht neu");

    // --- Schwellen-Schieber: laufender Pegel und wirksame Schwelle
    let (pegel, schwelle) = eigen::eq::schwellen_anzeige(&ctx, &id, 0).expect("Schwellen-Schieber offen");
    let kern_pegel = t.anzeige.eq.ausloeser_db(0);
    assert!(kern_pegel > -40.0 && (pegel - kern_pegel).abs() < 3.0, "Pegel im Schieber {pegel} dB, der Kern meldet {kern_pegel}");
    assert_eq!(schwelle, t.anzeige.eq.schwelle_db(0));
    assert!((schwelle + 46.0).abs() < 0.5 && pegel > schwelle, "Schwelle von Hand −46 dB: gezeigt {schwelle}, Pegel {pegel}");
    // automatisch: Die Marke steht bei der Schwelle, die der Kern gerade wählt
    a.klick_auf("Schwelle automatisch");
    assert!(band(&a).schwelle_auto);
    maus_weg(&mut a, &ax);
    kern_spielen(&mut a, &mut kern, &id, &ton, &mut pos, 2.0);
    let (_, auto) = eigen::eq::schwellen_anzeige(&ctx, &id, 0).unwrap();
    // (die automatische Schwelle des Kerns liegt um den Betrag der Dynamik unter dem Pegel)
    assert_eq!(auto, t.anzeige.eq.schwelle_db(0));
    assert!((auto - (t.anzeige.eq.ausloeser_db(0) - 12.0)).abs() < 3.0 && (auto + 46.0).abs() > 1.0, "automatische Schwelle im Schieber: {auto} dB bei Pegel {} dB", t.anzeige.eq.ausloeser_db(0));
    a.taste(Key::Z, STRG);
    assert!(!band(&a).schwelle_auto);

    // --- Abhören rechnet: Solange der Kopfhörer gehalten wird, bleibt vom Rauschen nur der Bereich des Bands
    let breit = rauschen(1.0);
    let normal = effektivwert(&kern_spielen(&mut a, &mut kern, &id, &breit, &mut pos, 1.0));
    // (die Parameteranzeige steht, solange die Maus am Punkt des Bands ist)
    let punkt = flaeche(&mut a, "Band 1").center();
    a.hin(punkt);
    a.schritte(3);
    let knopf = flaeche(&mut a, "Band abhören").center();
    a.hin(knopf);
    a.maus(knopf, PointerButton::Primary, true, Modifiers::NONE);
    let abgehoert = effektivwert(&kern_spielen(&mut a, &mut kern, &id, &breit, &mut pos, 1.0));
    a.maus(knopf, PointerButton::Primary, false, Modifiers::NONE);
    maus_weg(&mut a, &ax);
    let danach = effektivwert(&kern_spielen(&mut a, &mut kern, &id, &breit, &mut pos, 1.0));
    assert!(normal > 0.5 * effektivwert(&breit), "ohne Abhören fehlt der Ausgang: {normal}");
    assert!(abgehoert < 0.7 * normal, "beim Abhören klingt es wie sonst: {abgehoert} gegen {normal}");
    assert!((danach / normal - 1.0).abs() < 0.2, "nach dem Loslassen bleibt das Abhören stehen: {danach} gegen {normal}");

    // --- Stille: Kurve wieder flach, der Pegel im Schieber fällt
    kern_spielen(&mut a, &mut kern, &id, &ton, &mut pos, 2.0);
    assert!(kurve_db(2000.0) < -2.0);
    kern_spielen(&mut a, &mut kern, &id, &stille, &mut pos, 3.0);
    a.schritte(240);
    assert!(kurve_db(2000.0).abs() < 0.3, "in der Stille bleibt die Kurve bewegt: {} dB", kurve_db(2000.0));
    let (pegel_still, _) = eigen::eq::schwellen_anzeige(&ctx, &id, 0).unwrap();
    assert!(pegel_still < pegel - 30.0, "der Pegel im Schieber fällt in der Stille nicht: {pegel_still} dB");

    // --- Dynamik umgehen: Symbol im Buckel, ein Schritt für Rückgängig, der Kern regelt nicht mehr
    kern_spielen(&mut a, &mut kern, &id, &ton, &mut pos, 2.0);
    assert!(kurve_db(2000.0) < -2.0 && !band(&a).dyn_umgehen);
    a.klick_auf("Dynamik umgehen");
    assert!(band(&a).dyn_umgehen && band(&a).dynamisch(), "„Dynamik umgehen“ wirkt nicht aufs Band");
    maus_weg(&mut a, &ax);
    assert!(a.gibt_es("Dynamik einschalten") && !a.gibt_es("Dynamik umgehen"));
    kern_spielen(&mut a, &mut kern, &id, &ton, &mut pos, 2.0);
    assert!(kurve_db(2000.0).abs() < 0.3, "umgangen regelt das Band weiter: {} dB", kurve_db(2000.0));
    a.taste(Key::Z, STRG);
    assert!(!band(&a).dyn_umgehen, "Strg+Z nimmt „Dynamik umgehen“ nicht zurück");
    a.klick_auf("Wiederholen");
    assert!(band(&a).dyn_umgehen);
    // wird das Band statisch und wieder dynamisch, regelt es auch wieder
    a.klick_auf("Dynamik löschen: Das Band wird wieder statisch");
    assert!(!band(&a).dynamisch());
    maus_weg(&mut a, &ax);
    let ring = flaeche(&mut a, "Band 1 Dynamik");
    let am_ring = pos2(ring.center().x, ring.top() + 3.0);
    a.ziehen(am_ring, am_ring + vec2(0.0, 30.0));
    assert!(band(&a).dynamisch() && !band(&a).dyn_umgehen, "ein Band, das wieder dynamisch wird, bleibt umgangen");
}

#[test]
fn bezugsspektren_umbenennen_und_loeschen() {
    use eigen::eq::angleich;
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let ids = spuren_mit_eq(&mut a, &["Stimme", "Bass"]);
    // je ein gespeichertes Spektrum bei beiden Geräten
    for (id, name) in [(ids[0].clone(), "Strophe"), (ids[1].clone(), "Bass 1")] {
        a.h.state_mut().einstellen(move |p, _, _| {
            let g = p.spuren.iter_mut().flat_map(|s| &mut s.kanal.geraete).find(|g| g.id == id).unwrap();
            let Some(EigenGeraet::KanalEq(e)) = &mut g.eigen else { unreachable!() };
            e.bezugsspektren.push(EqBezugsspektrum::neu(name, &vec![-40.0; osynth_geraete::eq::angleich::RASTER_PUNKTE]));
        });
    }
    a.schritte(4);
    let ax = oeffnen(&mut a, &ids[0]);
    let namen = |a: &Pr| eq_von(a, &ids[0]).bezugsspektren.iter().map(|b| b.name.clone()).collect::<Vec<_>>();
    a.rechtsklick(pos2(ax.x_von(5000.0), ax.y_von(-9.0)));
    a.klick_auf("Angleichen …");
    // ohne gewähltes Spektrum gibt es nichts umzubenennen
    a.klick_auf("Bezug: Bass");
    assert!(a.h.query_all_by_label_contains("umbenennen").next().is_none());
    a.klick_auf("Strophe");
    assert!(a.gibt_es("Bezug: Strophe"));

    // umbenennen: Textfeld an der Stelle des Knopfs, Enter übernimmt
    a.klick_auf("Bezug: Strophe");
    a.klick_auf("„Strophe“ umbenennen …");
    assert!(a.gibt_es("Name des Bezugsspektrums"), "das Textfeld für den Namen fehlt");
    a.h.event(Event::Text("Refrain".into()));
    a.h.step();
    a.taste(Key::Enter, Modifiers::NONE);
    assert_eq!(namen(&a), ["Refrain"], "Umbenennen schreibt den Namen nicht ins Projekt");
    assert!(a.gibt_es("Bezug: Refrain") && !a.gibt_es("Name des Bezugsspektrums"));
    assert_eq!(eq_von(&a, &ids[0]).bezugsspektren[0].db[0], -40.0, "Umbenennen ändert die Pegel");
    // ein vergebener Name (das Spektrum der anderen Instanz) wird nicht angenommen
    a.klick_auf("Bezug: Refrain");
    a.klick_auf("„Refrain“ umbenennen …");
    a.h.event(Event::Text("Bass 1".into()));
    a.h.step();
    a.taste(Key::Enter, Modifiers::NONE);
    assert_eq!(namen(&a), ["Refrain"], "ein Name, den es im Projekt schon gibt, wird angenommen");
    // Esc bricht ab
    a.klick_auf("Bezug: Refrain");
    a.klick_auf("„Refrain“ umbenennen …");
    a.h.event(Event::Text("Verworfen".into()));
    a.h.step();
    a.taste(Key::Escape, Modifiers::NONE);
    assert_eq!(namen(&a), ["Refrain"]);
    assert!(angleich::offen(&a.h.ctx, &ids[0]), "Esc im Namensfeld schließt den Angleich");
    // Strg+Z nimmt das Umbenennen zurück; der Bezug mit dem neuen Namen ist dann weg
    a.taste(Key::Z, STRG);
    assert_eq!(namen(&a), ["Strophe"], "Strg+Z nimmt das Umbenennen nicht zurück");
    assert!(a.gibt_es("Bezug: Eingang"), "ein Bezug, den es nicht mehr gibt, bleibt gewählt");

    // das Spektrum einer anderen Instanz lässt sich hier wählen, aber nicht ändern
    a.klick_auf("Bezug: Eingang");
    a.klick_auf("Bass 1");
    a.klick_auf("Bezug: Bass 1");
    assert!(a.gibt_es("(liegt bei einer anderen Instanz)"));
    assert!(a.h.query_all_by_label("„Bass 1“ löschen").all(|n| n.accesskit_node().is_disabled()), "ein fremdes Spektrum lässt sich löschen");
    a.klick_auf("Strophe");

    // löschen: aus dem Projekt, der Bezug fällt auf den eigenen Eingang zurück; ein Schritt zurück
    a.klick_auf("Bezug: Strophe");
    a.klick_auf("„Strophe“ löschen");
    assert!(namen(&a).is_empty(), "Löschen nimmt das Spektrum nicht aus dem Projekt");
    assert!(a.gibt_es("Bezug: Eingang") && a.gibt_es("Bezug aufnehmen"));
    assert_eq!(eq_von(&a, &ids[1]).bezugsspektren.len(), 1, "Löschen trifft die andere Instanz");
    a.taste(Key::Z, STRG);
    assert_eq!(namen(&a), ["Strophe"], "Strg+Z holt das gelöschte Spektrum nicht zurück");
}
