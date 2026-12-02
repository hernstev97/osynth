//! Multiband-Dynamik (OSY-61) durch das echte Programm im Sandkasten: echte App, Engine ohne
//! Audio-Gerät (nie hörbar), simulierte Maus und Tastatur. Nichts berührt das echte Zuhause.
//!
//! Das Fenster im Aussehen des Vorbilds (Auftrag 0291, Paket UI-MB):
//! * Einfügen, Fenster in der Größe des Vorbilds, Bänder im Display anlegen (Klick, `+`,
//!   Doppelklick, Ziehen an der gelben Kurve), Modus, Überabtastung, Lookahead, Sichern,
//!   Beenden und Wieder-Öffnen, Export.
//! * Band als Ganzes verschieben, Pegel ziehen, Grenzen ziehen, einrasten, stauchen.
//! * Teilen, Lösen, Löschen, Mehrfachauswahl, Rechtsklick-Menü.
//! * Bedienfeld: Regler, Schieber, Schalter, Expertenteil mit freiem Erkennungsbereich,
//!   Band-Vorlage, mehrere Bänder gemeinsam.
//! * Im Display: Bereichslinie, Flankenknöpfe, Solo und Stumm (auch nur gehalten), Mausrad,
//!   Werte eintippen, Anzeigebereich, Frequenzachse zoomen.
//! * Leisten: Analyzer- und Ausgangsfeld, A/B, Rückgängig im Kopf, Umgehen.
//! * Automation: Read bewegt Punkt und Regler, das Modell bleibt stehen.
//! * Ruhe: Ohne Signal fordert das Fenster kein neues Bild an.
//! * Jede Bearbeitung geht mit Strg+Z in einem Schritt zurück.
//!
//! Zweiter Schritt:
//! * Flanken stufenlos (ziehen, Umschalt fein), übliche Stufen per Klick und Mausrad; im Modus
//!   „Minimal“ zeigt der Knopf die Flanke, die gerechnet wird.
//! * Ansicht (Anzeigebereich, Expertenteil, Zoom, „wächst von selbst“) steht im Projekt und
//!   übersteht Sichern und Wieder-Öffnen; A/B und Presets lassen sie stehen.
//! * Ein Band ohne Platz ist als Punkt mit Hinweis zu sehen, wählbar, löschbar und bekommt
//!   durch Ziehen, Doppelklick oder das Menü einen Platz.
//! * Alt am Pegel-Regler koppelt die Balance, Alt an Ein- und Ausgang stellt gegenläufig.
//! * Band-Vorlagen mit Namen; „Standard“ gilt für neue Bänder.
mod pruefhilfe;

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use osynth::eigen::{self, multiband};
use osynth::eigen::kurve::Achsen;
use osynth_geraete::Geteilt;
use osynth_modell::multiband_param as mp;
use osynth_modell::*;
use pruefhilfe::*;
use std::sync::atomic::Ordering;

const ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: false };
/// Punkte je Oktave bei der Vorgabe-Größe (279 je Dekade)
const OKTAVE: f32 = 83.99;

fn lesen(pr: &Pr) -> MbEinstellung {
    match pr.projekt().master.geraete.iter().find_map(|g| g.eigen.clone()) {
        Some(EigenGeraet::Multiband(m)) => m,
        anderes => panic!("erwartete die Multiband-Dynamik auf dem Master, fand {anderes:?}"),
    }
}

fn band(pr: &Pr, platz: u8) -> MbBand {
    lesen(pr).band(platz).cloned().unwrap_or_else(|| panic!("Band {} fehlt", platz + 1))
}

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

fn ziehen_mit(a: &mut Pr, von: Pos2, nach: Pos2, mods: Modifiers) {
    a.h.event(Event::ModifiersChanged(mods));
    a.hin(von);
    a.maus(von, PointerButton::Primary, true, mods);
    for i in 1..=10 {
        a.hin(von + (nach - von) * (i as f32 / 10.0));
    }
    a.maus(nach, PointerButton::Primary, false, mods);
    a.h.event(Event::ModifiersChanged(Modifiers::NONE));
    a.schritte(24);
}

fn tippen(a: &mut Pr, text: &str, ende: Key) {
    a.h.event(Event::Text(text.into()));
    a.h.step();
    for an in [true, false] {
        a.h.event(Event::Key { key: ende, physical_key: None, pressed: an, repeat: false, modifiers: Modifiers::NONE });
        a.h.step();
    }
    a.schritte(6);
}

/// App mit der Multiband-Dynamik auf dem Master und diesen Bändern (von, bis), Fenster offen.
fn mit_baendern(wurzel: &std::path::Path, liste: &[(f64, f64)]) -> (Pr, String) {
    let mut a = starten(wurzel);
    let mut id = String::new();
    let liste = liste.to_vec();
    a.h.state_mut().einstellen(|p, _, _| {
        let pl = p.master.eigenes_geraet_hinzufuegen(EigenArt::Multiband);
        id = pl.id.clone();
        let Some(EigenGeraet::Multiband(m)) = &mut pl.eigen else { unreachable!() };
        for (von, bis) in liste {
            m.band_anlegen(von, bis);
        }
    });
    a.schritte(3);
    eigen::oeffnen(&a.h.ctx, &id);
    a.schritte(4);
    assert!(eigen::ist_offen(&a.h.ctx, &id));
    (a, id)
}

fn achsen(a: &mut Pr, id: &str) -> Achsen {
    let d = flaeche(a, "Multiband Display");
    let _ = id;
    let ansicht = lesen(a).ansicht;
    multiband::achsen_gross(d, ansicht.bereich_db, ansicht.zoom)
}

fn nah(ist: f64, soll: f64, anteil: f64) -> bool {
    (ist / soll - 1.0).abs() <= anteil
}

fn rueck(a: &mut Pr) {
    a.taste(Key::Z, STRG);
    a.schritte(2);
}

#[test]
fn osy61_multiband_einfuegen_bedienen_undo_sichern_und_wieder_oeffnen() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    // das Gerät steht in der Plugin-Liste wie die anderen eigenen Geräte
    let infos = osynth::eigen::plugin_infos();
    assert!(infos.iter().any(|i| i.name == osynth_modell::MB_NAME && i.plugin_id == osynth_modell::MULTIBAND_KENNUNG), "fehlt in der Plugin-Liste");
    let (mut pr, id) = mit_baendern(tmp.path(), &[]);
    assert!(lesen(&pr).baender.is_empty());

    // Größe wie die mittlere des Vorbilds: 900 × 584, davon Display 873 × 526
    let d = flaeche(&mut pr, "Multiband Display");
    assert_eq!((d.width().round(), d.height().round()), (873.0, 526.0), "Vorgabe-Größe des Fensters");
    let a = achsen(&mut pr, &id);

    // Klick ins leere Display: erstes Band, zwei Oktaven um die Stelle, neutral, gewählt
    pr.klick(pos2(a.x_von(1000.0), a.y_von(5.0)));
    let m = lesen(&pr);
    assert_eq!(m.baender.len(), 1, "der Klick ins leere Display legt kein Band an");
    assert!(nah(m.baender[0].von_hz, 500.0, 0.02) && nah(m.baender[0].bis_hz, 2000.0, 0.02), "{:?}", m.baender[0]);
    assert_eq!((m.baender[0].bereich_db, m.baender[0].pegel_db), (0.0, 0.0), "ein neues Band ist neutral");
    assert_eq!(multiband::auswahl(&pr.h.ctx, &id), [0]);
    // sind Bänder da, wählt der Klick ins Leere nur ab …
    let leer = pos2(a.x_von(8000.0), a.y_von(6.0));
    pr.klick(leer);
    assert_eq!(lesen(&pr).baender.len(), 1);
    assert!(multiband::auswahl(&pr.h.ctx, &id).is_empty());
    // … und das `+` oben an der Maus legt in der Lücke an
    pr.hin(leer);
    pr.klick_auf("Band hinzufügen");
    let m = lesen(&pr);
    assert_eq!(m.baender.len(), 2, "das + legt kein Band an");
    assert!(nah(m.baender[1].von_hz, 4000.0, 0.03) && nah(m.baender[1].bis_hz, 16_000.0, 0.03), "{:?}", m.baender[1]);
    assert_eq!(multiband::auswahl(&pr.h.ctx, &id), [1]);
    // Doppelklick in eine freie Stelle: drittes Band; Strg+Z nimmt es in einem Schritt zurück
    pr.klick(pos2(a.x_von(2800.0), a.y_von(8.0)));
    pr.doppelklick(pos2(a.x_von(100.0), a.y_von(6.0)));
    pr.schritte(24);
    assert_eq!(lesen(&pr).baender.len(), 3, "der Doppelklick legt kein Band an");
    rueck(&mut pr);
    assert_eq!(lesen(&pr).baender.len(), 2);

    // Band 2 wählen (Klick in den Streifen): Bedienfeld mit Art, Expertenteil mit Quelle
    pr.klick(pos2(a.x_von(8000.0), a.y_von(6.0)));
    assert_eq!(multiband::auswahl(&pr.h.ctx, &id), [1]);
    assert!(pr.gibt_es("Band 2 Schwelle") && pr.gibt_es("Band 2 Bereich") && pr.gibt_es("Band 2 Ratio") && pr.gibt_es("Band 2 Lookahead"));
    pr.klick_auf("Band 2 Art: Expansion");
    assert!(!pr.gibt_es("Band 2 Quelle: Sidechain"), "der Expertenteil ist anfangs zu");
    pr.klick_auf("Expertenteil");
    pr.klick_auf("Band 2 Quelle: Sidechain");
    // S und M erscheinen im überfahrenen Streifen
    pr.hin(pos2(a.x_von(8000.0), a.y_von(6.0)));
    pr.klick_auf("Band 2 Solo");
    pr.hin(pos2(a.x_von(8000.0), a.y_von(6.0)));
    pr.klick_auf("Band 2 Stumm");
    pr.schritte(2);
    let b = band(&pr, 1);
    assert!(b.art == MbArt::Expansion && b.quelle == DynQuelle::Sidechain && b.solo && b.stumm && b.an, "{b:?}");

    // Band 1 wählen und abschalten
    pr.klick(pos2(a.x_von(1000.0), a.y_von(6.0)));
    pr.klick_auf("Band 1 an");
    pr.schritte(2);
    assert!(!band(&pr, 0).an);

    // Modus, Überabtastung, Lookahead in der Fußleiste; die Latenz steht daneben
    assert!(pr.gibt_es("Latenz 20 ms"));
    pr.klick_auf("Modus: Dynamisch");
    pr.klick_auf("Linear");
    pr.klick_auf("Überabtastung: Aus");
    pr.klick_auf("4×");
    pr.klick_auf("Lookahead: An");
    pr.schritte(3);
    let m = lesen(&pr);
    assert!(m.modus == MbModus::Linear && m.ueberabtastung == MbUeberabtastung::X4 && !m.lookahead_an, "{:?} {:?} {}", m.modus, m.ueberabtastung, m.lookahead_an);
    assert!(pr.gibt_es("Latenz 65 ms"), "die Latenz folgt Modus und Überabtastung nicht");
    // die Engine hat mit der neuen Latenz gebaut und das Gerät rechnet weiter
    pr.schritte(6);

    // Strg+Z nimmt den Lookahead-Schalter zurück, Strg+Umschalt+Z stellt ihn wieder her
    rueck(&mut pr);
    assert!(lesen(&pr).lookahead_an);
    pr.taste(Key::Z, STRG_UMSCHALT);
    pr.schritte(2);
    assert!(!lesen(&pr).lookahead_an);

    // ein Band löschen (✕ im Bedienfeld) und zurückholen
    pr.klick_auf("Band 1 löschen");
    pr.schritte(2);
    assert_eq!(lesen(&pr).baender.len(), 1);
    rueck(&mut pr);
    assert_eq!(lesen(&pr).baender.len(), 2);

    // Export läuft mit dem Gerät (leeres Projekt: Stille, aber endliche Werte und kein Fehler)
    let v = pr.export("mit-multiband.wav", 0.0, 2.0);
    assert!(!v.is_empty() && v.iter().all(|x| x.is_finite()));

    // Sichern, beenden, wieder öffnen: alles ist da
    let vorher = lesen(&pr);
    pr.sichern();
    let wurzel = pr.beenden();
    let neu = osynth::sitzung::Sitzung::oeffnen(&wurzel.join("Projekt")).unwrap();
    let nach = neu.projekt.master.geraete.iter().find_map(|g| g.eigen.clone());
    assert_eq!(nach, Some(EigenGeraet::Multiband(vorher)));
}

#[test]
fn band_verschieben_grenzen_ziehen_einrasten() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, id) = mit_baendern(tmp.path(), &[(100.0, 400.0), (1600.0, 6400.0)]);
    let ax = achsen(&mut a, &id);
    let start = lesen(&a);

    // der Punkt liegt in der Mitte des Bands auf seinem Pegel
    let p0 = flaeche(&mut a, "Band 1").center();
    assert!((p0.x - ax.x_von(200.0)).abs() < 1.5 && (p0.y - ax.y_von(0.0)).abs() < 1.5, "Punkt bei {p0:?}");

    // waagerecht ziehen: das ganze Band um eine Oktave nach oben, der Pegel bleibt
    a.ziehen(p0, p0 + vec2(OKTAVE, 0.0));
    let b = band(&a, 0);
    assert!(nah(b.von_hz, 200.0, 0.02) && nah(b.bis_hz, 800.0, 0.02) && b.pegel_db == 0.0, "verschoben: {} … {} Hz, {} dB", b.von_hz, b.bis_hz, b.pegel_db);
    assert_eq!(multiband::auswahl(&a.h.ctx, &id), [0], "Ziehen am Punkt wählt das Band");
    assert_eq!(band(&a, 1), start.baender[1], "das andere Band hat sich bewegt");
    rueck(&mut a);
    assert_eq!(lesen(&a), start, "Strg+Z nimmt das Verschieben nicht in einem Schritt zurück");

    // senkrecht ziehen: Pegel (12 Punkte je dB), die Lage bleibt
    a.ziehen(p0, p0 + vec2(0.0, -36.0));
    let b = band(&a, 0);
    assert!((b.pegel_db - 3.0).abs() <= 0.11 && b.von_hz == 100.0 && b.bis_hz == 400.0, "Pegel {} dB, {} … {}", b.pegel_db, b.von_hz, b.bis_hz);
    // schräg ziehen bleibt bei einer Richtung; mit Alt gelten beide
    let p1 = flaeche(&mut a, "Band 1").center();
    ziehen_mit(&mut a, p1, p1 + vec2(OKTAVE * 0.5, -24.0), ALT);
    let b = band(&a, 0);
    assert!(nah(b.von_hz, 141.4, 0.02) && (b.pegel_db - 5.0).abs() <= 0.11, "mit Alt: {} Hz, {} dB", b.von_hz, b.pegel_db);
    rueck(&mut a);
    rueck(&mut a);
    assert_eq!(lesen(&a), start);

    // nah an den Nachbarn schieben (Lücke zwei Oktaven, 5 Punkte davor): rastet ein
    a.ziehen(p0, p0 + vec2(2.0 * OKTAVE - 5.0, 0.0));
    let (b0, b1) = (band(&a, 0), band(&a, 1));
    assert_eq!((b0.bis_hz, b1.von_hz), (1600.0, 1600.0), "nicht eingerastet");
    assert!(nah(b0.von_hz, 400.0, 0.01));
    assert!(!a.gibt_es("Band 2 Grenze unten"), "eine gemeinsame Grenze ist eine Linie");
    // weiter schieben: Der Nachbar wird gestaucht, seine obere Grenze bleibt
    let p = flaeche(&mut a, "Band 1").center();
    a.ziehen(p, p + vec2(OKTAVE, 0.0));
    let (b0, b1) = (band(&a, 0), band(&a, 1));
    assert!(b0.bis_hz > 2800.0 && b0.bis_hz == b1.von_hz && b1.bis_hz == 6400.0, "gestaucht: {} | {} … {}", b0.bis_hz, b1.von_hz, b1.bis_hz);
    // und wieder weg: Die Grenze löst sich, der Nachbar bleibt, wo er ist
    let p = flaeche(&mut a, "Band 1").center();
    let vor = band(&a, 1);
    a.ziehen(p, p + vec2(-OKTAVE, 0.0));
    assert!(band(&a, 0).bis_hz < vor.von_hz * 0.6 && band(&a, 1) == vor);
    rueck(&mut a);
    rueck(&mut a);
    rueck(&mut a);
    assert_eq!(lesen(&a), start);

    // eine Grenze allein ziehen
    let g = flaeche(&mut a, "Band 1 Grenze oben").center();
    assert!((g.x - ax.x_von(400.0)).abs() < 1.0);
    a.ziehen(g, pos2(ax.x_von(800.0), g.y));
    let b = band(&a, 0);
    assert!(nah(b.bis_hz, 800.0, 0.02) && b.von_hz == 100.0, "Grenze: {} … {}", b.von_hz, b.bis_hz);
    // an den Nachbarn: rastet ein und geht nicht darüber hinaus
    let g = flaeche(&mut a, "Band 1 Grenze oben").center();
    a.ziehen(g, pos2(ax.x_von(3000.0), g.y));
    assert_eq!((band(&a, 0).bis_hz, band(&a, 1).von_hz), (1600.0, 1600.0));
    // die gemeinsame Grenze nimmt beide mit
    let g = flaeche(&mut a, "Band 1 Grenze oben").center();
    a.ziehen(g, pos2(ax.x_von(2000.0), g.y));
    let (b0, b1) = (band(&a, 0), band(&a, 1));
    assert!(nah(b0.bis_hz, 2000.0, 0.02) && b0.bis_hz == b1.von_hz && b1.bis_hz == 6400.0);
    // kein Band wird schmaler als 0,8 Oktaven
    let g = flaeche(&mut a, "Band 2 Grenze oben").center();
    a.ziehen(g, pos2(ax.x_von(300.0), g.y));
    let b1 = band(&a, 1);
    assert!((b1.bis_hz / b1.von_hz).log2() >= 0.8 && (b1.bis_hz / b1.von_hz).log2() < 0.83, "Mindestbreite: {} Oktaven", (b1.bis_hz / b1.von_hz).log2());
    // an den Rand: Das Band ist dort offen (30 Hz)
    let g = flaeche(&mut a, "Band 1 Grenze unten").center();
    a.ziehen(g, pos2(ax.x_von(31.0), g.y));
    assert_eq!(band(&a, 0).von_hz, 30.0, "am Rand nicht eingerastet");
}

#[test]
fn teilen_loesen_loeschen_und_auswahl() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, id) = mit_baendern(tmp.path(), &[(100.0, 800.0), (800.0, 6400.0)]);
    let ax = achsen(&mut a, &id);
    let d = flaeche(&mut a, "Multiband Display");
    let start = lesen(&a);
    let an_grenze = pos2(ax.x_von(800.0) + 2.0, d.top() + 90.0);

    // Maus an der gemeinsamen Grenze: Teilen und Lösen erscheinen
    assert!(!a.gibt_es("Teilen zwischen Band 1 und Band 2"));
    a.hin(an_grenze);
    assert!(a.gibt_es("Teilen zwischen Band 1 und Band 2") && a.gibt_es("Lösen zwischen Band 1 und Band 2"));
    // Teilen: neues Band dazwischen, alle drei aneinander, das neue ist gewählt
    a.klick_auf("Teilen zwischen Band 1 und Band 2");
    let m = lesen(&a);
    assert_eq!(m.baender.len(), 3, "Teilen legt kein Band an");
    let (b0, b1, neu) = (m.band(0).unwrap(), m.band(1).unwrap(), m.band(2).unwrap());
    assert!(b0.bis_hz == neu.von_hz && neu.bis_hz == b1.von_hz && neu.von_hz < 800.0 && neu.bis_hz > 800.0, "{} | {} … {} | {}", b0.bis_hz, neu.von_hz, neu.bis_hz, b1.von_hz);
    assert_eq!(multiband::auswahl(&a.h.ctx, &id), [2]);
    rueck(&mut a);
    assert_eq!(lesen(&a), start, "Strg+Z nimmt das Teilen nicht in einem Schritt zurück");

    // Lösen: kleine Lücke, danach gibt es an der Stelle nichts mehr zu teilen
    a.hin(an_grenze);
    a.klick_auf("Lösen zwischen Band 1 und Band 2");
    let m = lesen(&a);
    assert!(m.band(0).unwrap().bis_hz < 790.0 && m.band(1).unwrap().von_hz > 810.0, "nicht gelöst: {} | {}", m.band(0).unwrap().bis_hz, m.band(1).unwrap().von_hz);
    a.hin(an_grenze);
    assert!(!a.gibt_es("Teilen zwischen Band 1 und Band 2"));
    // die Lücke ist zu schmal für ein Band: kein `+`
    assert!(!a.gibt_es("Band hinzufügen"));
    rueck(&mut a);
    assert_eq!(lesen(&a), start);

    // `+` über einem Band teilt es an der Maus
    a.hin(pos2(ax.x_von(2400.0), ax.y_von(6.0)));
    a.klick_auf("Band hinzufügen");
    let m = lesen(&a);
    assert_eq!(m.baender.len(), 3);
    assert!(nah(m.band(1).unwrap().bis_hz, 2400.0, 0.02) && m.band(2).unwrap().von_hz == m.band(1).unwrap().bis_hz && m.band(2).unwrap().bis_hz == 6400.0);
    // Entf löscht das gewählte (das neue), Strg+Z holt es zurück
    assert_eq!(multiband::auswahl(&a.h.ctx, &id), [2]);
    a.hin(pos2(ax.x_von(12_000.0), ax.y_von(-6.0)));
    a.taste(Key::Delete, Modifiers::NONE);
    assert_eq!(lesen(&a).baender.iter().map(|b| b.platz).collect::<Vec<_>>(), [0, 1]);
    a.schritte(24);
    rueck(&mut a);
    assert_eq!(lesen(&a).baender.len(), 3);
    rueck(&mut a);
    assert_eq!(lesen(&a), start);

    // Rahmen auf dem Hintergrund: die Bänder, die er überstreicht
    a.klick(pos2(ax.x_von(12_000.0), ax.y_von(8.0)));
    assert!(multiband::auswahl(&a.h.ctx, &id).is_empty());
    a.ziehen(pos2(ax.x_von(12_000.0), ax.y_von(9.0)), pos2(ax.x_von(1500.0), ax.y_von(4.0)));
    assert_eq!(multiband::auswahl(&a.h.ctx, &id), [1], "der Rahmen wählt nicht das Band darunter");
    assert_eq!(lesen(&a), start, "der Rahmen darf nichts verändern");
    // Strg-Klick nimmt dazu und wieder heraus; Umschalt-Klick wählt die Reihe
    let in_band_1 = pos2(ax.x_von(300.0), ax.y_von(7.0));
    klick_mit(&mut a, in_band_1, STRG);
    assert_eq!(multiband::auswahl(&a.h.ctx, &id), [1, 0]);
    klick_mit(&mut a, in_band_1, STRG);
    assert_eq!(multiband::auswahl(&a.h.ctx, &id), [1]);
    klick_mit(&mut a, in_band_1, Modifiers { shift: true, ..Modifiers::NONE });
    assert_eq!(multiband::auswahl(&a.h.ctx, &id), [1, 0]);
    // beide gemeinsam verschieben: Sie bleiben aneinander
    let p = flaeche(&mut a, "Band 1").center();
    a.ziehen(p, p + vec2(0.5 * OKTAVE, 0.0));
    let m = lesen(&a);
    assert!(nah(m.band(0).unwrap().von_hz, 141.4, 0.02) && m.band(0).unwrap().bis_hz == m.band(1).unwrap().von_hz && nah(m.band(1).unwrap().bis_hz, 9051.0, 0.02), "gemeinsam: {:?}", m.baender.iter().map(|b| (b.von_hz, b.bis_hz)).collect::<Vec<_>>());
    rueck(&mut a);
    // Entf löscht beide, Strg+Z holt beide in einem Schritt zurück
    a.taste(Key::Delete, Modifiers::NONE);
    assert!(lesen(&a).baender.is_empty());
    a.schritte(24);
    rueck(&mut a);
    assert_eq!(lesen(&a), start);

    // Rechtsklick auf den Punkt: Menü mit Art, Flanken, Solo, Teilen, Löschen
    let p = flaeche(&mut a, "Band 1").center();
    a.rechtsklick(p);
    assert!(a.gibt_es("Flanke unten") && a.gibt_es("In zwei Bänder teilen"));
    a.klick_auf("Expansion");
    assert_eq!(band(&a, 0).art, MbArt::Expansion);
    let p = flaeche(&mut a, "Band 1").center();
    a.rechtsklick(p);
    a.klick_auf("Löschen");
    assert_eq!(lesen(&a).baender.iter().map(|b| b.platz).collect::<Vec<_>>(), [1]);
    // Rechtsklick ins Leere: Band hier anlegen
    a.rechtsklick(pos2(ax.x_von(150.0), ax.y_von(-5.0)));
    a.klick_auf("Band hier anlegen");
    assert_eq!(lesen(&a).baender.len(), 2);
}

#[test]
fn bedienfeld_regler_schalter_und_expertenteil() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, id) = mit_baendern(tmp.path(), &[(200.0, 2000.0)]);
    let ax = achsen(&mut a, &id);
    a.klick(pos2(ax.x_von(600.0), ax.y_von(7.0)));
    assert_eq!(multiband::auswahl(&a.h.ctx, &id), [0]);
    let start = lesen(&a);

    // Schwelle: senkrecht ziehen (200 Punkte für den ganzen Weg), Mausrad, Strg-Klick, eintippen
    let r = flaeche(&mut a, "Band 1 Schwelle").center();
    a.ziehen(r, r + vec2(0.0, -50.0));
    // (der gemeinsame Regler-Baustein verliert die ersten Punkte des Wegs an die Zieh-Erkennung)
    let s = band(&a, 0).schwelle_db;
    assert!((-5.5..=-2.5).contains(&s), "Schwelle nach dem Ziehen: {s} dB");
    rueck(&mut a);
    assert_eq!(lesen(&a), start, "Strg+Z nimmt das Ziehen am Regler nicht in einem Schritt zurück");
    a.mausrad(r, -2.0, Modifiers::NONE);
    assert!(band(&a, 0).schwelle_db < -19.0, "Mausrad stellt die Schwelle nicht: {}", band(&a, 0).schwelle_db);
    klick_mit(&mut a, r, STRG);
    assert_eq!(band(&a, 0).schwelle_db, -18.0, "Strg-Klick stellt nicht auf den Standardwert");
    a.doppelklick(r);
    tippen(&mut a, "-32,5", Key::Enter);
    assert_eq!(band(&a, 0).schwelle_db, -32.5, "eingetippter Wert kommt nicht an");

    // Bereich, Attack, Release, Pegel und der Ring für die Balance
    let r = flaeche(&mut a, "Band 1 Bereich").center();
    a.ziehen(r, r + vec2(0.0, 40.0));
    assert!((-12.2..=-9.5).contains(&band(&a, 0).bereich_db), "Bereich {}", band(&a, 0).bereich_db);
    let r = flaeche(&mut a, "Band 1 Attack").center();
    a.ziehen(r, r + vec2(0.0, -40.0));
    assert!((0.36..=0.41).contains(&band(&a, 0).attack), "Attack {}", band(&a, 0).attack);
    let r = flaeche(&mut a, "Band 1 Release").center();
    a.ziehen(r, r + vec2(0.0, -80.0));
    assert!((0.56..=0.61).contains(&band(&a, 0).release), "Release {}", band(&a, 0).release);
    let r = flaeche(&mut a, "Band 1 Pegel").center();
    a.ziehen(r, r + vec2(0.0, -20.0));
    let pegel = band(&a, 0).pegel_db;
    assert!((4.0..=6.2).contains(&pegel), "Pegel {pegel}");
    // der Punkt im Display steht jetzt auf +6 dB
    let p = flaeche(&mut a, "Band 1").center();
    assert!((p.y - ax.y_von(band(&a, 0).pegel_db)).abs() < 1.5);
    // Balance: am Ring außerhalb der Kappe greifen
    a.ziehen(r + vec2(26.0, 0.0), r + vec2(26.0, -40.0));
    assert!((0.3..=0.42).contains(&band(&a, 0).balance), "Balance {}", band(&a, 0).balance);
    assert_eq!(band(&a, 0).pegel_db, pegel, "der Ring darf den Pegel nicht verstellen");

    // Art und die drei Schieber
    a.klick_auf("Band 1 Art: Expansion");
    assert_eq!(band(&a, 0).art, MbArt::Expansion);
    a.klick_auf("Band 1 Art: Kompression");
    assert_eq!(band(&a, 0).art, MbArt::Kompression);
    let r = flaeche(&mut a, "Band 1 Ratio").center();
    a.ziehen(r, r + vec2(19.0, 0.0));
    assert!(band(&a, 0).ratio > 7.0 && band(&a, 0).ratio <= 10.0, "Ratio {}", band(&a, 0).ratio);
    let r = flaeche(&mut a, "Band 1 Knie").center();
    a.ziehen(r, r + vec2(-19.0, 0.0));
    assert!((band(&a, 0).knie_db - 12.0).abs() <= 0.8, "Knie {}", band(&a, 0).knie_db);
    let r = flaeche(&mut a, "Band 1 Lookahead").center();
    a.ziehen(r, r + vec2(38.0, 0.0));
    assert!((band(&a, 0).lookahead_ms - 11.0).abs() <= 0.8, "Lookahead {}", band(&a, 0).lookahead_ms);

    // Band an/aus: Klick schaltet; gedrückt halten umgeht nur so lange
    a.klick_auf("Band 1 an");
    assert!(!band(&a, 0).an);
    a.klick_auf("Band 1 an");
    assert!(band(&a, 0).an);
    let r = flaeche(&mut a, "Band 1 an").center();
    a.hin(r);
    a.maus(r, PointerButton::Primary, true, Modifiers::NONE);
    a.schritte(30);
    assert!(!band(&a, 0).an, "gedrückt gehalten ist das Band umgangen");
    a.maus(r, PointerButton::Primary, false, Modifiers::NONE);
    a.schritte(24);
    assert!(band(&a, 0).an, "nach dem Loslassen gilt wieder der alte Zustand");

    // Expertenteil: Erkennung frei mit Linie und Griffen, Quelle, Abhören, Kopplung, Mitte/Seite
    assert!(!a.gibt_es("Band 1 Erkennung: frei"));
    a.klick_auf("Expertenteil");
    assert!(lesen(&a).ansicht.experte, "der Expertenteil steht als Ansicht im Projekt");
    assert!(!a.gibt_es("Band 1 Erkennung von"), "die Linie des freien Bereichs gibt es nur bei „Frei“");
    a.klick_auf("Band 1 Erkennung: frei");
    let b = band(&a, 0);
    assert!(b.sc_frei && b.sc_von_hz == 200.0 && b.sc_bis_hz == 2000.0, "der freie Bereich beginnt als der des Bands: {} … {}", b.sc_von_hz, b.sc_bis_hz);
    let g = flaeche(&mut a, "Band 1 Erkennung von").center();
    a.ziehen(g, g + vec2(OKTAVE, 0.0));
    assert!(nah(band(&a, 0).sc_von_hz, 400.0, 0.03) && band(&a, 0).sc_bis_hz == 2000.0, "Griff: {}", band(&a, 0).sc_von_hz);
    let g = flaeche(&mut a, "Band 1 Erkennungsbereich").center();
    a.ziehen(g, g + vec2(-OKTAVE, 0.0));
    let b = band(&a, 0);
    assert!(nah(b.sc_von_hz, 200.0, 0.03) && nah(b.sc_bis_hz, 1000.0, 0.03), "beide Griffe: {} … {}", b.sc_von_hz, b.sc_bis_hz);
    assert_eq!((b.von_hz, b.bis_hz), (200.0, 2000.0), "das Band selbst bleibt");
    a.klick_auf("Band 1 Quelle: Sidechain");
    assert_eq!(band(&a, 0).quelle, DynQuelle::Sidechain);
    a.klick_auf("Band 1 Abhören");
    assert!(band(&a, 0).abhoeren);
    a.klick_auf("Band 1 Abhören");
    assert!(!band(&a, 0).abhoeren);
    a.klick_auf("Band 1 Kanal: Mitte");
    assert_eq!(band(&a, 0).kanal, MbKanal::Seite);
    let r = flaeche(&mut a, "Band 1 Kopplung").center();
    a.ziehen(r, r + vec2(22.5, 0.0));
    assert!((band(&a, 0).kopplung - 1.5).abs() <= 0.03, "Kopplung {}", band(&a, 0).kopplung);
    // die Sidechain-Quelle des Geräts wählt man dort, wo die Bänder sie brauchen
    assert!(a.gibt_es("Sidechain"));

    // Band-Vorlage: kopieren, auf ein zweites Band einfügen (Grenzen bleiben)
    a.klick_auf("Band-Vorlage");
    a.klick_auf("Kopieren");
    let d = flaeche(&mut a, "Multiband Display");
    a.hin(pos2(ax.x_von(9000.0), d.top() + 80.0));
    a.klick_auf("Band hinzufügen");
    assert_eq!(multiband::auswahl(&a.h.ctx, &id), [1]);
    a.klick_auf("Band-Vorlage");
    a.klick_auf("Einfügen");
    let (b0, b1) = (band(&a, 0), band(&a, 1));
    assert!(b1.schwelle_db == b0.schwelle_db && b1.bereich_db == b0.bereich_db && b1.kanal == b0.kanal && b1.sc_frei, "Vorlage nicht übernommen");
    assert!(b1.von_hz > 2000.0 && b1.platz == 1, "Platz und Grenzen bleiben");

    // mehrere Bänder gewählt: Das Feld stellt alle gemeinsam
    multiband::auswahl_setzen(&a.h.ctx, &id, &[0, 1]);
    a.schritte(3);
    let vor = lesen(&a);
    let r = flaeche(&mut a, "Band 2 Attack").center();
    a.ziehen(r, r + vec2(0.0, 20.0));
    let nach = lesen(&a);
    let d: Vec<f64> = [0u8, 1].iter().map(|pl| nach.band(*pl).unwrap().attack - vor.band(*pl).unwrap().attack).collect();
    assert!((-0.11..=-0.06).contains(&d[0]) && (d[0] - d[1]).abs() < 1e-9, "beide um denselben Betrag: {d:?}");
    a.klick_auf("Band 2 Art: Expansion");
    assert!(lesen(&a).baender.iter().all(|b| b.art == MbArt::Expansion));
}

#[test]
fn im_display_bereich_flanke_solo_mausrad_und_tippen() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, id) = mit_baendern(tmp.path(), &[(200.0, 2000.0), (4000.0, 16_000.0)]);
    a.h.state_mut().einstellen(|p, _, _| {
        if let Some(EigenGeraet::Multiband(m)) = &mut p.master.geraete[0].eigen {
            m.baender[0].bereich_db = -6.0;
        }
    });
    a.schritte(3);
    let ax = achsen(&mut a, &id);
    let im_band = pos2(ax.x_von(900.0), ax.y_von(8.0));

    // Bereichslinie: erscheint beim Überfahren, senkrecht ziehen stellt den Bereich (12 Punkte je dB)
    assert!(!a.gibt_es("Band 1 Bereichslinie"));
    a.hin(im_band);
    let l = flaeche(&mut a, "Band 1 Bereichslinie").center();
    assert!((l.y - ax.y_von(-6.0)).abs() < 1.5);
    a.ziehen(l, l + vec2(0.0, 24.0));
    assert!((band(&a, 0).bereich_db + 8.0).abs() <= 0.11, "Bereich {}", band(&a, 0).bereich_db);
    rueck(&mut a);
    assert_eq!(band(&a, 0).bereich_db, -6.0);

    // Flankenknopf: Mausrad und Ziehen in Stufen von 6 dB/Okt
    a.hin(im_band);
    let f = flaeche(&mut a, "Band 1 Flanke unten").center();
    assert!((f.x - ax.x_von(200.0)).abs() < 1.5 && (f.y - ax.y_von(0.0)).abs() < 1.5);
    a.mausrad(f, 1.0, Modifiers::NONE);
    assert_eq!(band(&a, 0).flanke_unten, 30.0);
    a.hin(im_band);
    a.ziehen(f, f + vec2(0.0, -24.0));
    assert_eq!(band(&a, 0).flanke_unten, 42.0, "Ziehen am Flankenknopf");
    assert_eq!(band(&a, 0).flanke_oben, 24.0);
    // eintippen (Doppelklick auf den Knopf)
    a.hin(im_band);
    a.doppelklick(f);
    tippen(&mut a, "12", Key::Enter);
    assert_eq!(band(&a, 0).flanke_unten, 12.0);

    // Solo: Klick schaltet; gedrückt halten nur so lange; Strg-Klick ausschließlich
    a.hin(im_band);
    a.klick_auf("Band 1 Solo");
    assert!(band(&a, 0).solo);
    // solange Solo an ist, bleibt der Knopf sichtbar
    a.hin(pos2(ax.x_von(60.0), ax.y_von(8.0)));
    assert!(a.gibt_es("Band 1 Solo"));
    a.klick_auf("Band 1 Solo");
    assert!(!band(&a, 0).solo);
    a.hin(im_band);
    let s = flaeche(&mut a, "Band 1 Stumm").center();
    a.hin(s);
    a.maus(s, PointerButton::Primary, true, Modifiers::NONE);
    a.schritte(30);
    assert!(band(&a, 0).stumm, "gedrückt gehalten ist das Band stumm");
    a.maus(s, PointerButton::Primary, false, Modifiers::NONE);
    a.schritte(24);
    assert!(!band(&a, 0).stumm, "nach dem Loslassen ist es wieder zu hören");
    a.h.state_mut().einstellen(|p, _, _| {
        if let Some(EigenGeraet::Multiband(m)) = &mut p.master.geraete[0].eigen {
            m.baender[1].solo = true;
        }
    });
    a.hin(im_band);
    let s = flaeche(&mut a, "Band 1 Solo").center();
    klick_mit(&mut a, s, STRG);
    assert!(band(&a, 0).solo && !band(&a, 1).solo, "Strg-Klick schaltet nicht ausschließlich");

    // Mausrad über dem Streifen: Breite um die Mitte
    let vor = band(&a, 0);
    a.mausrad(im_band, 2.0, Modifiers::NONE);
    let b = band(&a, 0);
    let okt = |b: &MbBand| (b.bis_hz / b.von_hz).log2();
    assert!((okt(&b) - okt(&vor) - 0.2).abs() < 0.02, "Breite: {} → {} Oktaven", okt(&vor), okt(&b));
    assert!(nah((b.von_hz * b.bis_hz).sqrt(), (vor.von_hz * vor.bis_hz).sqrt(), 0.01), "die Mitte bleibt");
    // Strg + senkrecht ziehen am Punkt: ebenfalls die Breite
    let p = flaeche(&mut a, "Band 1").center();
    ziehen_mit(&mut a, p, p + vec2(0.0, 30.0), STRG);
    assert!((okt(&band(&a, 0)) - okt(&b) + 0.6).abs() < 0.05, "Strg-Ziehen: {} Oktaven", okt(&band(&a, 0)));
    assert_eq!(band(&a, 0).pegel_db, 0.0);

    // Doppelklick auf den Punkt: Pegel eintippen, mit Tab weiter zur Mittenfrequenz
    let p = flaeche(&mut a, "Band 1").center();
    a.doppelklick(p);
    tippen(&mut a, "4,5", Key::Tab);
    assert_eq!(band(&a, 0).pegel_db, 4.5);
    tippen(&mut a, "500", Key::Enter);
    let b = band(&a, 0);
    assert!(nah((b.von_hz * b.bis_hz).sqrt(), 500.0, 0.01), "Mitte nach dem Tippen: {}", (b.von_hz * b.bis_hz).sqrt());
    // Doppelklick auf eine Grenze: Frequenz eintippen
    let g = flaeche(&mut a, "Band 2 Grenze unten").center();
    a.doppelklick(g);
    tippen(&mut a, "5k", Key::Enter);
    assert_eq!(band(&a, 1).von_hz, 5000.0);

    // Anzeigebereich: Knopf oben rechts; wächst von selbst, wenn eine Kurve hinausreicht
    assert_eq!(lesen(&a).ansicht.bereich_db, 12.0);
    a.klick_auf("Anzeigebereich: ±12 dB");
    a.klick_auf("±6 dB");
    assert_eq!(lesen(&a).ansicht.bereich_db, 6.0);
    let ax6 = achsen(&mut a, &id);
    let p = flaeche(&mut a, "Band 1").center();
    assert!((p.y - ax6.y_von(4.5)).abs() < 1.5, "der Punkt folgt der neuen Skala");
    a.ziehen(p, p + vec2(0.0, -60.0));
    assert!(band(&a, 0).pegel_db > 6.0);
    assert!(lesen(&a).ansicht.bereich_db >= 12.0, "der Anzeigebereich wächst nicht mit");

    // Frequenzachse: senkrecht ziehen zoomt, Doppelklick stellt zurück
    let achse = flaeche(&mut a, "Frequenzachse");
    let q = pos2(ax.x_von(1000.0), achse.center().y);
    a.ziehen(q, q + vec2(0.0, -60.0));
    let (f0, f1) = lesen(&a).ansicht.zoom.expect("gezoomt");
    assert!(f0 > 60.0 && f1 < 16_000.0 && f0 < 1000.0 && f1 > 1000.0, "Zoom {f0} … {f1}");
    let az = achsen(&mut a, &id);
    assert!((az.x_von(1000.0) - q.x).abs() < 3.0, "die gegriffene Frequenz bleibt unter der Maus");
    a.doppelklick(q);
    assert!(lesen(&a).ansicht.zoom.is_none());
}

#[test]
fn kurve_ziehen_leisten_und_felder() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, id) = mit_baendern(tmp.path(), &[(200.0, 800.0)]);
    let ax = achsen(&mut a, &id);
    let start = lesen(&a);

    // an der gelben Kurve ziehen (freie Stelle): Band entsteht dort und folgt der Maus
    let auf_kurve = pos2(ax.x_von(4000.0), ax.y_von(0.0));
    ziehen_mit(&mut a, auf_kurve, auf_kurve + vec2(0.0, -48.0), Modifiers::NONE);
    let m = lesen(&a);
    assert_eq!(m.baender.len(), 2, "Ziehen an der Kurve legt kein Band an");
    assert!((m.band(1).unwrap().pegel_db - 4.0).abs() <= 0.11 && nah(m.band(1).unwrap().von_hz, 2000.0, 0.03), "{:?}", m.band(1));
    assert_eq!(multiband::auswahl(&a.h.ctx, &id), [1]);
    rueck(&mut a);
    assert_eq!(lesen(&a), start, "Strg+Z nimmt das an der Kurve gezogene Band nicht in einem Schritt zurück");

    // Rückgängig und Wiederholen im Kopf lösen die Aktionen des Hauptfensters aus
    a.klick(pos2(ax.x_von(400.0), ax.y_von(7.0)));
    a.klick_auf("Band 1 Art: Expansion");
    a.klick_auf("Rückgängig");
    a.schritte(4);
    assert_eq!(band(&a, 0).art, MbArt::Kompression);
    a.klick_auf("Wiederholen");
    a.schritte(4);
    assert_eq!(band(&a, 0).art, MbArt::Expansion);

    // A/B: zweiter Zustand beginnt als Kopie, Wechsel tauscht
    a.klick_auf("A/B: zu B wechseln");
    assert_eq!(band(&a, 0).art, MbArt::Expansion);
    a.klick(pos2(ax.x_von(400.0), ax.y_von(7.0)));
    a.klick_auf("Band 1 Art: Kompression");
    a.klick_auf("A/B: zu A wechseln");
    assert_eq!(band(&a, 0).art, MbArt::Expansion, "A ist nicht erhalten geblieben");
    a.klick_auf("A/B: zu B wechseln");
    assert_eq!(band(&a, 0).art, MbArt::Kompression);

    // Analyzer-Feld: Überfahren klappt es auf, Klick hält es; Quellen und Einstellungen
    assert!(!a.gibt_es("Analyzer Tempo: Mittel"));
    let knopf = flaeche(&mut a, "Analyzer: Vor+Nach+SC").center();
    a.hin(knopf);
    a.schritte(2);
    assert!(a.gibt_es("Analyzer Tempo: Mittel"), "Überfahren klappt das Analyzer-Feld nicht auf");
    a.klick_auf("Analyzer: Spektrum der Sidechain");
    assert!(!lesen(&a).analyzer.sidechain);
    assert!(a.gibt_es("Analyzer: Vor+Nach"));
    a.klick_auf("Analyzer Tempo: Mittel");
    a.klick_auf("Schnell");
    assert_eq!(lesen(&a).analyzer.tempo, 3);
    a.hin(pos2(ax.x_von(100.0), ax.y_von(9.0)));
    a.schritte(30);
    assert!(!a.gibt_es("Analyzer Tempo: Schnell"), "das Feld schließt sich nach dem Verlassen nicht");

    // Ausgangsfeld: Mix, Eingang, Ausgang; Werte in der Leiste ziehen und eintippen
    let aus = flaeche(&mut a, "Ausgang: 0,0 dB").center();
    a.ziehen(aus, aus + vec2(0.0, -30.0));
    assert!((lesen(&a).ausgang_db - 3.0).abs() <= 0.11, "Ausgang {}", lesen(&a).ausgang_db);
    let mix = flaeche(&mut a, "Mix: 100 %").center();
    a.doppelklick(mix);
    tippen(&mut a, "150", Key::Enter);
    assert_eq!(lesen(&a).mix, 1.5);
    a.hin(mix);
    a.schritte(2);
    assert!(a.gibt_es("Eingang"), "das Ausgangsfeld klappt nicht auf");
    let r = flaeche(&mut a, "Eingang").center();
    a.ziehen(r, r + vec2(0.0, 20.0));
    assert!(lesen(&a).eingang_db < -4.0, "Eingang {}", lesen(&a).eingang_db);
    // Umgehen im Ausgangsfeld
    a.hin(mix);
    a.schritte(2);
    a.klick_auf("Umgehen");
    assert!(a.projekt().master.geraete[0].umgangen);
    a.hin(mix);
    a.schritte(2);
    a.klick_auf("Einschalten");
    assert!(!a.projekt().master.geraete[0].umgangen);
}

#[test]
fn automation_read_bewegt_punkt_und_regler() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, id) = mit_baendern(tmp.path(), &[(200.0, 2000.0)]);
    let ax = achsen(&mut a, &id);
    a.klick(pos2(ax.x_von(600.0), ax.y_von(7.0)));
    let pegel = mp::bereich(mp::band(0, mp::PEGEL)).unwrap();
    let ziel = AutomationsZiel::Parameter { plugin: id.clone(), param: mp::band(0, mp::PEGEL) };
    let p0 = flaeche(&mut a, "Band 1").center();
    a.h.state_mut().einstellen(move |pr, _, _| {
        pr.master.automation.kurve_oder_neu(&ziel).punkte = vec![Punkt::neu(0.0, pegel.normiert(-6.0))];
    });
    a.schritte(6);
    // der Punkt im Display steht auf dem Wert der Kurve, das Modell behält seinen Wert
    let p1 = flaeche(&mut a, "Band 1").center();
    assert!((p1.y - ax.y_von(-6.0)).abs() < 1.5 && (p1.y - p0.y).abs() > 60.0, "der Punkt folgt der Automation nicht: {p0:?} → {p1:?}");
    a.schritte(30);
    assert_eq!(band(&a, 0).pegel_db, 0.0, "die Oberfläche schreibt den gezeigten Wert ins Modell zurück");
    // die Engine nennt die Parameter des Geräts beim Namen
    let liste = a.h.state().engine().expect("Engine läuft").plugin_parameter(&id);
    let s = liste.iter().find(|q| q.id == mp::band(0, mp::SCHWELLE)).expect("Schwelle in der Parameterliste");
    assert_eq!(s.name, "Band 1 Schwelle");
    assert!(s.automatisierbar);
    // Modus, Überabtastung und der Lookahead-Schalter ändern die Latenz: in der Liste, aber nicht automatisierbar
    for k in [mp::MODUS, mp::UEBERABTASTUNG, mp::LOOKAHEAD_AN] {
        assert!(!liste.iter().find(|q| q.id == k).expect("Parameter in der Liste").automatisierbar, "Parameter {k} darf nicht automatisierbar sein");
    }
}

struct Allein {
    pl: Plugin,
    status: osynth_engine::Status,
    geteilt: std::sync::Arc<Geteilt>,
}

#[test]
fn ruhe_ohne_neuzeichnen_und_laufende_regelung() {
    let mut kanal = Kanal::default();
    let pl = kanal.eigenes_geraet_hinzufuegen(EigenArt::Multiband);
    let mut m = MbEinstellung::default();
    m.band_anlegen(200.0, 2000.0);
    m.baender[0].bereich_db = -9.0;
    m.ansicht.experte = true;
    pl.eigen = Some(EigenGeraet::Multiband(m.clone()));
    // mit Anzeige aus der Engine, aber ohne Ton: Abgriffe, Pegel und Regelung stehen still
    let t = Geteilt::neu(&EigenGeraet::Multiband(m));
    t.anzeige.abtastrate.store(48_000, Ordering::Relaxed);
    let id = pl.id.clone();
    let mut h = Harness::builder().with_size(vec2(900.0, 584.0)).with_step_dt(1.0 / 60.0).with_max_steps(40).with_context_setup(osynth::theme::einrichten).build_ui_state(
        |ui, z: &mut Allein| {
            let r = ui.ctx().content_rect();
            let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(r));
            kind.set_clip_rect(r);
            let mut d = eigen::Inhalt { pl: &mut z.pl, kanal_name: "Bass", kanal_farbe: osynth::theme::spurfarbe(3), sc_wahl: &[], status: &z.status, geteilt: Some(&z.geteilt), schliessbar: false, instanzen: &[] };
            eigen::inhalt(&mut kind, &mut d);
        },
        Allein { pl: pl.clone(), status: osynth_engine::Status::default(), geteilt: t.clone() },
    );
    multiband::band_waehlen(&h.ctx, &id, 0);
    // `try_run` läuft, bis kein neues Bild mehr angefordert wird; scheitert es, zeichnet das
    // Fenster ohne Anlass dauernd neu
    assert!(h.try_run().is_ok(), "das Fenster fordert in Ruhe dauernd neue Bilder an");
    let display = h.query_all_by_label("Multiband Display").next().map(|n| n.rect()).expect("Display");
    assert_eq!((display.width(), display.height()), (873.0, 526.0));
    assert!(h.query_all_by_label("Band 1 Schwelle").next().is_some() && h.query_all_by_label("Band 1 Kopplung").next().is_some());

    // laufende Regelung: Das Band senkt um 6 dB ab, der Detektor meldet Pegel, am Ausgang liegt Ton
    let ton: Vec<f32> = (0..16_384).map(|i| (std::f32::consts::TAU * 600.0 * i as f32 / 48_000.0).sin() * 0.25).collect();
    for _ in 0..6 {
        let b = &t.anzeige.multiband.band[0];
        b.aktiv.store(true, Ordering::Relaxed);
        b.gain_db[0].setzen(-6.0);
        b.gain_db[1].setzen(-6.0);
        b.detektor_max_db.setzen(-12.0);
        t.anzeige.abgriff(osynth_geraete::AbgriffOrt::Vor).schreiben(&ton, &ton);
        t.anzeige.abgriff(osynth_geraete::AbgriffOrt::Nach).schreiben(&ton, &ton);
        t.anzeige.aus_spitze[0].setzen(0.25);
        h.step();
    }
    assert_eq!(multiband::analyzer::zeigt(&h.ctx, &id), [true, true, false], "das Spektrum kommt nicht an");
    assert!(h.try_run().is_err(), "solange das Band regelt, muss das Fenster weiterzeichnen");
    // Regelung endet, Signal klingt aus: danach ist wieder Ruhe
    for k in 0..2 {
        t.anzeige.multiband.band[0].gain_db[k].setzen(0.0);
    }
    let mut ruhig = false;
    for _ in 0..40 {
        if h.try_run().is_ok() {
            ruhig = true;
            break;
        }
    }
    assert!(ruhig, "nach dem Ausklingen kommt das Fenster nicht zur Ruhe");
}

#[test]
fn kurzfassung_zeigt_baender_und_ruht() {
    // die Kurzfassung in der Geräte-Kette allein: Bänder und Regelung in klein, im Designsystem
    let mut m = MbEinstellung::default();
    m.band_anlegen(100.0, 400.0);
    m.band_anlegen(1600.0, 6400.0);
    let t = Geteilt::neu(&EigenGeraet::Multiband(m.clone()));
    t.anzeige.abtastrate.store(48_000, Ordering::Relaxed);
    let mut h = Harness::builder().with_size(vec2(multiband::KURZ_BREITE, 180.0)).with_step_dt(1.0 / 60.0).with_max_steps(20).with_context_setup(osynth::theme::einrichten).build_ui_state(
        |ui, z: &mut (MbEinstellung, std::sync::Arc<Geteilt>)| {
            let r = ui.ctx().content_rect();
            let u = eigen::Umfeld { plugin_id: "kurz", geteilt: Some(&z.1), sidechain_gewaehlt: false, umgangen: false };
            multiband::kurz(ui, r, &mut z.0, &u);
        },
        (m, t.clone()),
    );
    assert!(h.try_run().is_ok(), "die Kurzfassung fordert in Ruhe dauernd neue Bilder an");
    assert!(h.query_all_by_label("Multiband Bänder").next().is_some());
    // regelt ein Band, zeichnet sie weiter (der Balken bewegt sich)
    let b = &t.anzeige.multiband.band[1];
    b.aktiv.store(true, Ordering::Relaxed);
    b.gain_db[0].setzen(-4.0);
    b.gain_db[1].setzen(-4.0);
    h.step();
    assert!(h.try_run().is_err(), "solange ein Band regelt, muss die Kurzfassung weiterzeichnen");
}

const UMSCHALT: Modifiers = Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: false, command: false };

/// Wert, den ein Bedienelement den Bedienhilfen meldet (bei den Flankenknöpfen die Flanke, die
/// gerechnet wird).
fn gemeldet(a: &mut Pr, name: &str) -> f64 {
    a.h.step();
    a.h.query_all_by_label(name).last().and_then(|n| n.accesskit_node().numeric_value()).unwrap_or_else(|| panic!("„{name}“ meldet keinen Wert"))
}

fn einstellen(a: &mut Pr, f: impl FnOnce(&mut MbEinstellung)) {
    a.h.state_mut().einstellen(|p, _, _| {
        if let Some(EigenGeraet::Multiband(m)) = &mut p.master.geraete[0].eigen {
            f(m);
        }
    });
    a.schritte(3);
}

#[test]
fn flanken_stufenlos_und_minimal() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, id) = mit_baendern(tmp.path(), &[(200.0, 2000.0)]);
    let ax = achsen(&mut a, &id);
    let im_band = pos2(ax.x_von(900.0), ax.y_von(8.0));
    let start = lesen(&a);
    a.hin(im_band);
    let f = flaeche(&mut a, "Band 1 Flanke unten").center();

    // ziehen stellt stufenlos (2 Punkte je dB/Okt, ganze Werte), mit Umschalt zehnmal feiner (Zehntel)
    a.ziehen(f, f + vec2(0.0, -10.0));
    assert_eq!(band(&a, 0).flanke_unten, 29.0, "Ziehen stellt nicht stufenlos");
    assert_eq!(gemeldet(&mut a, "Band 1 Flanke unten"), 29.0);
    rueck(&mut a);
    assert_eq!(lesen(&a), start, "Strg+Z nimmt das Ziehen an der Flanke nicht in einem Schritt zurück");
    a.hin(im_band);
    ziehen_mit(&mut a, f, f + vec2(0.0, -10.0), UMSCHALT);
    assert_eq!(band(&a, 0).flanke_unten, 24.5, "mit Umschalt fein");
    // Mausrad: zur nächsten üblichen Stufe
    a.hin(im_band);
    a.mausrad(f, 1.0, Modifiers::NONE);
    assert_eq!(band(&a, 0).flanke_unten, 30.0);
    a.hin(im_band);
    a.mausrad(f, -1.0, Modifiers::NONE);
    assert_eq!(band(&a, 0).flanke_unten, 24.0);
    einstellen(&mut a, |m| m.baender[0].flanke_unten = 27.5);
    a.hin(im_band);
    a.mausrad(f, -1.0, Modifiers::NONE);
    assert_eq!(band(&a, 0).flanke_unten, 24.0, "von einem Zwischenwert zur Stufe darunter");
    // Klick: Menü mit den üblichen Stufen
    a.hin(im_band);
    a.klick(f);
    assert!(a.gibt_es("6 dB/Okt") && a.gibt_es("48 dB/Okt"));
    a.klick_auf("36 dB/Okt");
    assert_eq!(band(&a, 0).flanke_unten, 36.0);
    assert_eq!(band(&a, 0).flanke_oben, 24.0, "die andere Flanke bleibt");
    // eintippen mit Nachkommastelle
    a.hin(im_band);
    a.doppelklick(f);
    tippen(&mut a, "19,5", Key::Enter);
    assert_eq!(band(&a, 0).flanke_unten, 19.5);

    // Modus „Minimal“ rechnet in Stufen von 12 dB/Okt: Der Knopf meldet die Flanke, die gilt;
    // das Modell behält den gestellten Wert
    a.hin(im_band);
    assert_eq!(gemeldet(&mut a, "Band 1 Flanke unten"), 19.5);
    einstellen(&mut a, |m| m.modus = MbModus::Minimal);
    a.hin(im_band);
    assert_eq!(gemeldet(&mut a, "Band 1 Flanke unten"), 24.0, "Minimal zeigt nicht die wirksame Stufe");
    assert_eq!(band(&a, 0).flanke_unten, 19.5);
    einstellen(&mut a, |m| m.baender[0].flanke_unten = 15.0);
    a.hin(im_band);
    assert_eq!(gemeldet(&mut a, "Band 1 Flanke unten"), 12.0);
    einstellen(&mut a, |m| m.modus = MbModus::Linear);
    a.hin(im_band);
    assert_eq!(gemeldet(&mut a, "Band 1 Flanke unten"), 15.0);
}

#[test]
fn ansicht_steht_im_projekt() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, id) = mit_baendern(tmp.path(), &[(200.0, 2000.0)]);
    let ax = achsen(&mut a, &id);
    assert_eq!(lesen(&a).ansicht, MbAnsicht::default());

    // Anzeigebereich, Expertenteil, Zoom, „wächst von selbst“
    a.klick_auf("Anzeigebereich: ±12 dB");
    a.klick_auf("±30 dB");
    a.klick(pos2(ax.x_von(600.0), ax.y_von(7.0)));
    a.klick_auf("Expertenteil");
    let achse = flaeche(&mut a, "Frequenzachse");
    let q = pos2(ax.x_von(1000.0), achse.center().y);
    a.ziehen(q, q + vec2(0.0, -60.0));
    a.klick_auf("Hilfe");
    a.klick_auf("Anzeigebereich wächst von selbst");
    let ansicht = lesen(&a).ansicht;
    assert!(ansicht.bereich_db == 30.0 && ansicht.experte && ansicht.bereich_fest && ansicht.zoom.is_some(), "{ansicht:?}");
    // die Ansicht hat keine Parameter-ID: Kein Parameter des Geräts hat sich bewegt
    let (jetzt, vorher) = (EigenGeraet::Multiband(lesen(&a)), EigenGeraet::Multiband(MbEinstellung { ansicht: MbAnsicht::default(), ..lesen(&a) }));
    assert!((0..mp::ANZAHL).all(|k| jetzt.wert(k) == vorher.wert(k)));

    // A/B und ein Preset ändern den Klang, nicht die Ansicht
    a.klick_auf("A/B: zu B wechseln");
    assert_eq!(lesen(&a).ansicht, ansicht, "A/B verstellt die Ansicht");
    a.klick_auf("Preset: Grundeinstellung");
    a.klick_auf("Standard (Werkseinstellung)");
    let m = lesen(&a);
    assert!(m.baender.is_empty(), "die Werkseinstellung ist nicht geladen");
    assert_eq!(m.ansicht, ansicht, "ein Preset verstellt die Ansicht");
    rueck(&mut a);
    assert_eq!(lesen(&a).baender.len(), 1);

    // Sichern, beenden, wieder öffnen: Die Ansicht ist da
    let vorher = lesen(&a);
    a.sichern();
    let wurzel = a.beenden();
    let neu = osynth::sitzung::Sitzung::oeffnen(&wurzel.join("Projekt")).unwrap();
    let Some(EigenGeraet::Multiband(nach)) = neu.projekt.master.geraete.iter().find_map(|g| g.eigen.clone()) else { panic!("Gerät fehlt") };
    assert_eq!(nach.ansicht, ansicht);
    assert_eq!(nach, vorher);
}

#[test]
fn band_ohne_platz_sichtbar_und_bedienbar() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    // Band 1 reicht bis ganz oben, Band 2 liegt darin: Der Rechenkern gibt ihm keinen Platz
    let (mut a, id) = mit_baendern(tmp.path(), &[(1000.0, 30_000.0), (5000.0, 10_000.0)]);
    let ax = achsen(&mut a, &id);
    let start = lesen(&a);
    assert!(a.gibt_es("Band 2 ohne Platz"), "das Band ohne Platz ist nicht zu sehen");
    assert!(a.gibt_es("Band 1") && !a.gibt_es("Band 2"));
    let geist = flaeche(&mut a, "Band 2 ohne Platz").center();
    assert!((geist.x - ax.x_von(7071.0)).abs() < 1.5, "der Punkt steht an der Stelle des Bands im Modell");

    // Klick wählt: Das Bedienfeld gehört dem Band; Entf löscht es, Strg+Z holt es zurück
    a.klick(geist);
    assert_eq!(multiband::auswahl(&a.h.ctx, &id), [1]);
    assert!(a.gibt_es("Band 2 Schwelle") && a.gibt_es("Band 2 löschen"));
    a.hin(pos2(ax.x_von(200.0), ax.y_von(8.0)));
    a.taste(Key::Delete, Modifiers::NONE);
    assert_eq!(lesen(&a).baender.iter().map(|b| b.platz).collect::<Vec<_>>(), [0]);
    a.schritte(24);
    rueck(&mut a);
    assert_eq!(lesen(&a), start);

    // Rechtsklick → Platz schaffen: Band 1 endet an der unteren Grenze von Band 2
    a.rechtsklick(geist);
    a.klick_auf("Platz schaffen");
    let (b0, b1) = (band(&a, 0), band(&a, 1));
    assert_eq!((b0.von_hz, b0.bis_hz, b1.von_hz, b1.bis_hz), (1000.0, 5000.0, 5000.0, 10_000.0));
    assert!(a.gibt_es("Band 2") && !a.gibt_es("Band 2 ohne Platz"), "nach „Platz schaffen“ ist es ein gewöhnliches Band");
    rueck(&mut a);
    assert_eq!(lesen(&a), start, "Strg+Z nimmt „Platz schaffen“ nicht in einem Schritt zurück");

    // Ziehen am Punkt schafft Platz und verschiebt gleich
    let geist = flaeche(&mut a, "Band 2 ohne Platz").center();
    a.ziehen(geist, geist + vec2(-0.5 * OKTAVE, 0.0));
    let (b0, b1) = (band(&a, 0), band(&a, 1));
    assert!(nah(b1.von_hz, 3536.0, 0.02) && nah(b1.bis_hz, 7071.0, 0.02), "gezogen: {} … {}", b1.von_hz, b1.bis_hz);
    assert_eq!(b0.bis_hz, b1.von_hz, "das untere Band endet am neuen");
    assert!(!a.gibt_es("Band 2 ohne Platz"));
    rueck(&mut a);
    assert_eq!(lesen(&a), start);

    // Doppelklick schafft Platz
    let geist = flaeche(&mut a, "Band 2 ohne Platz").center();
    a.doppelklick(geist);
    assert_eq!((band(&a, 0).bis_hz, band(&a, 1).von_hz), (5000.0, 5000.0));
}

#[test]
fn alt_koppelt_balance_und_stellt_ein_und_ausgang_gegenlaeufig() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, id) = mit_baendern(tmp.path(), &[(200.0, 2000.0)]);
    // das Band bearbeitet nur die Mitte (Kopplung 200 %)
    einstellen(&mut a, |m| {
        m.baender[0].kopplung = 2.0;
        m.baender[0].kanal = MbKanal::Mitte;
    });
    let ax = achsen(&mut a, &id);
    a.klick(pos2(ax.x_von(600.0), ax.y_von(7.0)));
    // Alt am Pegel-Regler: Die Balance folgt, sodass die Seite unverändert bleibt
    let r = flaeche(&mut a, "Band 1 Pegel").center();
    ziehen_mit(&mut a, r, r + vec2(0.0, -24.0), ALT);
    let b = band(&a, 0);
    assert!(b.pegel_db > 4.0, "Pegel {}", b.pegel_db);
    let soll = multiband::balance_gekoppelt(b.pegel_db, 2.0, MbKanal::Mitte);
    assert!((b.balance - soll).abs() <= 0.006 && b.balance < -0.3, "Balance {} statt {soll}", b.balance);
    let seite_db = 20.0 * (10f64.powf(b.pegel_db / 20.0) * (1.0 + b.balance)).log10();
    assert!(seite_db.abs() < 0.2, "die Seite bleibt nicht unverändert: {seite_db} dB");
    // ein Schritt für Pegel und Balance
    rueck(&mut a);
    assert_eq!((band(&a, 0).pegel_db, band(&a, 0).balance), (0.0, 0.0));

    // Alt an den Werten der Fußleiste: Eingang und Ausgang gegenläufig
    let aus = flaeche(&mut a, "Ausgang: 0,0 dB").center();
    ziehen_mit(&mut a, aus, aus + vec2(0.0, -30.0), ALT);
    let m = lesen(&a);
    assert!((m.ausgang_db - 3.0).abs() <= 0.11 && (m.eingang_db + m.ausgang_db).abs() < 1e-9, "Ausgang {} Eingang {}", m.ausgang_db, m.eingang_db);
    // ohne Alt bleibt der Eingang stehen
    let ein = lesen(&a).eingang_db;
    let aus = flaeche(&mut a, &format!("Ausgang: {}", mp::bereich(mp::AUSGANG).unwrap().text(m.ausgang_db))).center();
    a.ziehen(aus, aus + vec2(0.0, -20.0));
    assert!(lesen(&a).ausgang_db > m.ausgang_db + 1.5 && lesen(&a).eingang_db == ein);
}

#[test]
fn band_vorlagen_mit_namen_und_standard_fuer_neue_baender() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    // eigener Preset-Ordner für diesen Test (die Vorlage „Standard“ gälte sonst auch nebenan)
    osynth::presets::ordner_vorgeben(Some(tmp.path().join("presets")));
    let (mut a, id) = mit_baendern(tmp.path(), &[(200.0, 800.0)]);
    let ax = achsen(&mut a, &id);
    let d = flaeche(&mut a, "Multiband Display");
    a.klick(pos2(ax.x_von(400.0), ax.y_von(7.0)));
    einstellen(&mut a, |m| {
        m.baender[0].schwelle_db = -40.0;
        m.baender[0].ratio = 8.0;
    });

    // unter einem Namen sichern
    a.klick_auf("Band-Vorlage");
    assert!(!a.gibt_es("Vorlage laden: Weich"));
    a.klick_auf("Vorlagen-Name");
    tippen(&mut a, "Weich", Key::Enter);
    assert_eq!(osynth::presets::band_listen(), ["Weich"]);
    // auf ein zweites Band laden: Einstellungen kommen, Platz und Grenzen bleiben
    a.hin(pos2(ax.x_von(5000.0), d.top() + 80.0));
    a.klick_auf("Band hinzufügen");
    assert_eq!(multiband::auswahl(&a.h.ctx, &id), [1]);
    assert_eq!(band(&a, 1).schwelle_db, -18.0, "ohne Vorlage „Standard“ beginnt ein Band mit der Werkseinstellung");
    let vor = band(&a, 1);
    a.klick_auf("Band-Vorlage");
    a.klick_auf("Vorlage laden: Weich");
    let b1 = band(&a, 1);
    assert!(b1.schwelle_db == -40.0 && b1.ratio == 8.0, "Vorlage nicht geladen: {b1:?}");
    assert_eq!((b1.platz, b1.von_hz, b1.bis_hz), (vor.platz, vor.von_hz, vor.bis_hz));
    rueck(&mut a);
    assert_eq!(band(&a, 1), vor, "Strg+Z nimmt das Laden der Vorlage nicht zurück");

    // „Standard“ gilt für neue Bänder
    a.klick(pos2(ax.x_von(400.0), ax.y_von(7.0)));
    a.klick_auf("Band-Vorlage");
    a.klick_auf("Vorlagen-Name");
    tippen(&mut a, "Standard", Key::Enter);
    a.klick(pos2(ax.x_von(60.0), ax.y_von(8.0)));
    a.hin(pos2(ax.x_von(60.0), d.top() + 80.0));
    a.klick_auf("Band hinzufügen");
    let neu = lesen(&a).baender.last().cloned().unwrap();
    assert!(neu.schwelle_db == -40.0 && neu.ratio == 8.0 && neu.an && !neu.solo, "das neue Band beginnt nicht mit der Vorlage: {neu:?}");
    // löschen: wieder die Werkseinstellung
    a.klick_auf("Band-Vorlage");
    a.klick_auf("Vorlage löschen: Standard");
    a.schritte(4);
    assert_eq!(osynth::presets::band_listen(), ["Weich"]);
    osynth::presets::ordner_vorgeben(None);
}

#[test]
fn solo_und_stumm_stehen_nicht_unter_teilen_und_loesen() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, id) = mit_baendern(tmp.path(), &[(100.0, 800.0), (800.0, 6400.0)]);
    let ax = achsen(&mut a, &id);
    let d = flaeche(&mut a, "Multiband Display");
    a.hin(pos2(ax.x_von(800.0) + 2.0, d.top() + 90.0));
    let knoepfe = [flaeche(&mut a, "Teilen zwischen Band 1 und Band 2"), flaeche(&mut a, "Lösen zwischen Band 1 und Band 2")];
    for name in ["Band 2 Solo", "Band 2 Stumm"] {
        let r = flaeche(&mut a, name);
        assert!(knoepfe.iter().all(|k| !k.expand(3.0).intersects(r)), "{name} liegt zu dicht an Teilen/Lösen: {r:?}");
    }
    // ohne die beiden Knöpfe stehen S und M an ihrer gewohnten Stelle (10 Punkte neben der Grenze)
    a.hin(pos2(ax.x_von(3000.0), d.top() + 90.0));
    let s = flaeche(&mut a, "Band 2 Solo");
    // (die Klickfläche ist ringsum einen Punkt größer als der Knopf)
    assert!((s.left() + 1.0 - ax.x_von(800.0) - 10.0).abs() < 1.5, "S steht bei {} statt bei {}", s.left() + 1.0, ax.x_von(800.0) + 10.0);
}
