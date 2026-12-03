//! Limiter (OSY-60) durch das echte Programm im Sandkasten: echte App, Engine ohne Audio-Gerät
//! (nie hörbar), simulierte Maus und Tastatur. Nichts berührt das echte Zuhause.
//!
//! Das Fenster im Aussehen des Vorbilds (Auftrag 0291, Paket UI-L):
//! * Einfügen, Fenster in der Größe des Vorbilds, Verstärkung (ziehen, Mausrad, Strg-Klick,
//!   eintippen, mit Alt gekoppelt an den Deckel), Stil-Wahl, Erweitert-Feld mit seinen fünf
//!   Reglern, Fußleiste (True Peak, Überabtastung, Dither mit Rauschformung, Deckel), Ausgangsfeld
//!   (DC-Filter, Sidechain löst aus, 1:1 Abhören, Differenz abhören, Sidechain-Quelle), Umgehen,
//!   A/B, Sichern, Beenden und Wieder-Öffnen.
//! * Lautheit: Ziel (auch ein eigenes), Skala, Zeitskala, Anhalten, Zurücksetzen; Maßstab,
//!   Anzeigeart, True-Peak-Messung.
//! * Automation: Read bewegt den Regler, das Modell bleibt stehen.
//! * Laufende Anzeige: liest den Verlauf, zeigt Schilder an den Zacken, und ohne Signal fordert
//!   das Fenster kein neues Bild an.
//! * Jede Bearbeitung geht mit Strg+Z in einem Schritt zurück.
//! * Export: Der Deckel hält.
mod pruefhilfe;

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, ViewportId, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use osynth::eigen::{self, limiter};
use osynth_engine::{Engine, Export};
use osynth_geraete::Geteilt;
use osynth_geraete::limiter::VerlaufPunkt;
use osynth_modell::limiter_param as lp;
use osynth_modell::*;
use pruefhilfe::*;
use std::f64::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::Ordering;

const ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: false };

fn lesen(pr: &Pr) -> LimiterEinstellung {
    match pr.projekt().master.geraete.iter().find_map(|g| g.eigen.clone()) {
        Some(EigenGeraet::Limiter(l)) => l,
        anderes => panic!("erwartete den Limiter auf dem Master, fand {anderes:?}"),
    }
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

fn rueck(a: &mut Pr) {
    a.taste(Key::Z, STRG);
    a.schritte(2);
}

/// App mit dem Limiter auf dem Master, Fenster offen.
fn mit_limiter(wurzel: &std::path::Path) -> (Pr, String) {
    let mut a = starten(wurzel);
    let mut id = String::new();
    a.h.state_mut().einstellen(|p, _, _| {
        id = p.master.eigenes_geraet_hinzufuegen(EigenArt::Limiter).id.clone();
    });
    a.schritte(3);
    eigen::oeffnen(&a.h.ctx, &id);
    a.schritte(4);
    assert!(eigen::ist_offen(&a.h.ctx, &id));
    (a, id)
}

/// Ein Stück Material in den Verlauf schreiben: die Punkte `von` bis `von + n`, alle `abstand`
/// Punkte ein Schlag mit der Spitze `spitze + 0,05` (linear nach der Verstärkung), auf 1,0 begrenzt.
fn material(t: &Geteilt, von: usize, n: usize, spitze: f32, abstand: usize) {
    for i in von..von + n {
        let im_schlag = i % abstand;
        let ein = spitze * (-(im_schlag as f32) / 25.0).exp() + 0.05;
        let minderung = if ein > 1.0 { 20.0 * ein.log10() } else { 0.0 };
        // (ein_roh: vor der Verstärkung; die Vorgabe ist 0 dB, also derselbe Wert)
        t.anzeige.limiter.verlauf.schieben(VerlaufPunkt { ein, aus: ein.min(1.0), minderung_db: minderung, lufs: -13.0, lufs_kurzzeit: -13.5, lufs_integriert: -14.0, ein_roh: ein });
    }
}

#[test]
fn osy60_limiter_einfuegen_bedienen_undo_sichern_und_wieder_oeffnen() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    assert!(eigen::plugin_infos().iter().any(|i| i.name == "Limiter" && i.plugin_id == LIMITER_KENNUNG), "fehlt in der Plugin-Liste");
    let (mut a, id) = mit_limiter(tmp.path());
    let start = lesen(&a);
    assert_eq!(start, LimiterEinstellung::default());

    // Größe wie die mittlere des Vorbilds: 950 × 570, davon der Verlauf 686 × 512 (mit Lautheitsfeld)
    let v = flaeche(&mut a, "Limiter Verlauf");
    assert_eq!((v.width().round(), v.height().round()), (686.0, 512.0), "Vorgabe-Größe des Fensters");

    // --- Verstärkung: im Schacht senkrecht ziehen (328 Punkte für 30 dB)
    let s = flaeche(&mut a, "Verstärkung");
    let mitte = s.center();
    a.ziehen(mitte, mitte + vec2(0.0, -100.0));
    let g = lesen(&a).verstaerkung_db;
    assert!((g - 9.1).abs() <= 0.25, "Verstärkung nach 100 Punkten: {g} dB");
    assert_eq!((g * 10.0).round() / 10.0, g, "beim Ziehen rastet die Verstärkung auf Zehntel");
    rueck(&mut a);
    assert_eq!(lesen(&a), start, "Strg+Z nimmt das Ziehen nicht in einem Schritt zurück");
    // Mausrad, Strg-Klick, eintippen
    a.mausrad(mitte, 2.0, Modifiers::NONE);
    assert_eq!(lesen(&a).verstaerkung_db, 1.0, "Mausrad stellt die Verstärkung nicht");
    klick_mit(&mut a, mitte, STRG);
    assert_eq!(lesen(&a).verstaerkung_db, 0.0, "Strg-Klick stellt nicht auf den Standardwert");
    a.doppelklick(mitte);
    tippen(&mut a, "10,5", Key::Enter);
    assert_eq!(lesen(&a).verstaerkung_db, 10.5, "eingetippter Wert kommt nicht an");
    // mit Alt gekoppelt wie im Vorbild: so viel lauter hinein, so viel leiser heraus
    ziehen_mit(&mut a, mitte, mitte + vec2(0.0, -40.0), ALT);
    let l = lesen(&a);
    assert!(l.verstaerkung_db > 13.5 && l.verstaerkung_db < 14.8, "Verstärkung {}", l.verstaerkung_db);
    assert!((l.deckel_db - (-1.0 - (l.verstaerkung_db - 10.5))).abs() < 0.011, "der Deckel ist nicht mitgegangen: {} dB bei {} dB", l.deckel_db, l.verstaerkung_db);
    rueck(&mut a);
    let l = lesen(&a);
    assert_eq!((l.verstaerkung_db, l.deckel_db), (10.5, -1.0), "gekoppeltes Ziehen ist nicht ein Schritt");

    // --- Erweitert-Feld: zu, dann über die Lasche auf
    assert!(!a.gibt_es("Lookahead"), "das Erweitert-Feld ist anfangs zu");
    a.klick_auf("Erweitert");
    a.schritte(20);
    assert!(limiter::erweitert_offen(&a.h.ctx, &id) && a.gibt_es("Lookahead"));
    // Stil: Liste in der Reihenfolge des Vorbilds, die Namen aus dem Modell
    a.klick_auf("Stil: Klar");
    for name in LimiterStil::NAMEN {
        assert!(a.gibt_es(name), "Stil „{name}“ fehlt in der Liste");
    }
    let reihe: Vec<f32> = LimiterStil::REIHENFOLGE.iter().map(|s| flaeche(&mut a, s.name()).center().y).collect();
    assert!(reihe.windows(2).all(|w| w[0] < w[1]), "die Stile stehen nicht in der Reihenfolge des Vorbilds: {reihe:?}");
    a.klick_auf("Laut");
    assert_eq!(lesen(&a).stil, LimiterStil::Laut);
    assert!(a.gibt_es("Stil: Laut"));
    rueck(&mut a);
    assert_eq!(lesen(&a).stil, LimiterStil::Klar);

    // die fünf Regler: senkrecht ziehen (200 Punkte für den ganzen Weg), Mausrad, Strg-Klick, eintippen
    let r = flaeche(&mut a, "Lookahead").center();
    a.ziehen(r, r + vec2(0.0, -50.0));
    let la = lesen(&a).lookahead_ms;
    assert!((2.5..=2.8).contains(&la), "Lookahead nach dem Ziehen: {la} ms");
    rueck(&mut a);
    assert_eq!(lesen(&a).lookahead_ms, 1.5, "Strg+Z nimmt das Ziehen am Regler nicht in einem Schritt zurück");
    a.mausrad(r, -1.0, Modifiers::NONE);
    assert!((lesen(&a).lookahead_ms - 1.4).abs() < 1e-9, "Mausrad: {}", lesen(&a).lookahead_ms);
    klick_mit(&mut a, r, STRG);
    assert_eq!(lesen(&a).lookahead_ms, 1.5);
    a.doppelklick(r);
    tippen(&mut a, "0,5", Key::Enter);
    assert_eq!(lesen(&a).lookahead_ms, 0.5);
    // am Keil im Kreis führen: außen greifen, auf 3 Uhr drehen (zwei Drittel des Wegs)
    a.ziehen(r + vec2(-18.0, 16.0), r + vec2(40.0, 0.0));
    assert!((lesen(&a).lookahead_ms - 5.0 * 225.0 / 270.0).abs() < 0.08, "im Kreis geführt: {} ms", lesen(&a).lookahead_ms);
    let r = flaeche(&mut a, "Attack").center();
    a.ziehen(r, r + vec2(0.0, -60.0));
    assert!(lesen(&a).attack_ms > 900.0, "Attack {}", lesen(&a).attack_ms);
    let r = flaeche(&mut a, "Release").center();
    a.ziehen(r, r + vec2(0.0, 60.0));
    assert!(lesen(&a).release_ms < 30.0, "Release {}", lesen(&a).release_ms);
    a.doppelklick(r);
    tippen(&mut a, "0,4 s", Key::Enter);
    assert_eq!(lesen(&a).release_ms, 400.0);
    let r = flaeche(&mut a, "Kopplung Transienten").center();
    a.ziehen(r, r + vec2(0.0, 100.0));
    assert!((0.45..=0.56).contains(&lesen(&a).kopplung_transienten), "Kopplung {}", lesen(&a).kopplung_transienten);
    let r = flaeche(&mut a, "Kopplung Release").center();
    a.mausrad(r, -5.0, Modifiers::NONE);
    assert!((lesen(&a).kopplung_release - 0.9).abs() < 1e-9);
    // «: zuklappen
    a.klick_auf("Erweitert-Feld zuklappen");
    a.schritte(20);
    assert!(!limiter::erweitert_offen(&a.h.ctx, &id) && !a.gibt_es("Lookahead"));

    // --- Fußleiste
    a.klick_auf("True-Peak-Begrenzung");
    assert!(!lesen(&a).true_peak);
    assert!(a.gibt_es("Deckel: −1,0 dB"), "ohne True Peak steht der Deckel in dB");
    rueck(&mut a);
    assert!(lesen(&a).true_peak && a.gibt_es("Deckel: −1,0 dBTP"));
    a.klick_auf("Überabtastung: Aus");
    a.klick_auf("32×");
    assert_eq!(lesen(&a).ueberabtastung, LimiterUeberabtastung::X32);
    // Dither: Überfahren klappt das Feld auf; Wortbreite und Rauschformung
    assert!(!a.gibt_es("Rauschformung: Optimiert"));
    let knopf = flaeche(&mut a, "Dither: Aus").center();
    a.hin(knopf);
    a.schritte(2);
    assert!(a.gibt_es("Rauschformung: Optimiert"), "Überfahren klappt das Dither-Feld nicht auf");
    a.klick_auf("Dither Wortbreite: Aus");
    a.klick_auf("16 Bit");
    assert_eq!(lesen(&a).dither, LimiterDither::Bit16);
    a.hin(knopf);
    a.schritte(2);
    a.klick_auf("Rauschformung: Optimiert");
    a.klick_auf("Gewichtet");
    assert_eq!(lesen(&a).dither_form, LimiterDitherForm::Gewichtet);
    assert!(a.gibt_es("Dither: 16 Bit (G)"));
    a.hin(mitte);
    a.schritte(30);
    assert!(!a.gibt_es("Rauschformung: Gewichtet"), "das Dither-Feld schließt sich nach dem Verlassen nicht");

    // Deckel: Wert in der Leiste ziehen und eintippen
    let d = flaeche(&mut a, "Deckel: −1,0 dBTP").center();
    a.ziehen(d, d + vec2(0.0, 30.0));
    assert!((lesen(&a).deckel_db + 4.0).abs() <= 0.11, "Deckel {}", lesen(&a).deckel_db);
    rueck(&mut a);
    assert_eq!(lesen(&a).deckel_db, -1.0);
    a.doppelklick(d);
    tippen(&mut a, "-0,3", Key::Enter);
    assert_eq!(lesen(&a).deckel_db, -0.3);

    // --- Ausgangsfeld: klappt beim Überfahren auf; Regler und die vier Schalter
    let d = flaeche(&mut a, "Deckel: −0,3 dBTP").center();
    for (name, feld) in [("DC-Filter", 0), ("Sidechain löst aus", 1), ("1:1 Abhören", 2), ("Differenz abhören", 3)] {
        a.hin(d);
        a.schritte(2);
        assert!(a.gibt_es(name), "das Ausgangsfeld klappt nicht auf: „{name}“ fehlt");
        a.klick_auf(name);
        let l = lesen(&a);
        assert!([l.dc_filter, l.sidechain_ausloeser, l.einheit_abhoeren, l.differenz_abhoeren][feld], "„{name}“ schaltet nicht");
    }
    rueck(&mut a);
    assert!(!lesen(&a).differenz_abhoeren && lesen(&a).einheit_abhoeren, "Strg+Z nimmt nur den letzten Schalter zurück");
    a.hin(d);
    a.schritte(2);
    let r = flaeche(&mut a, "Deckel").center();
    a.ziehen(r, r + vec2(0.0, 20.0));
    // (der gemeinsame Regler-Baustein verliert die ersten Punkte des Wegs an die Zieh-Erkennung)
    assert!((-3.4..=-2.0).contains(&lesen(&a).deckel_db), "der Regler im Ausgangsfeld stellt den Deckel nicht: {}", lesen(&a).deckel_db);

    // --- Umgehen in der Fußleiste, A/B und Rückgängig im Kopf
    a.klick_auf("Umgehen");
    assert!(a.projekt().master.geraete[0].umgangen);
    a.klick_auf("Einschalten");
    assert!(!a.projekt().master.geraete[0].umgangen);
    let vor_ab = lesen(&a);
    a.klick_auf("A/B: zu B wechseln");
    assert_eq!(lesen(&a), vor_ab, "B beginnt als Kopie von A");
    a.klick_auf("True-Peak-Begrenzung");
    a.klick_auf("A/B: zu A wechseln");
    assert!(lesen(&a).true_peak, "A ist nicht erhalten geblieben");
    a.klick_auf("A/B: zu B wechseln");
    assert!(!lesen(&a).true_peak);
    a.klick_auf("Rückgängig");
    a.schritte(4);
    a.klick_auf("Wiederholen");
    a.schritte(4);
    assert!(!lesen(&a).true_peak, "Rückgängig und Wiederholen im Kopf heben sich nicht auf");

    // --- Sichern, beenden, wieder öffnen: alles ist da
    let vorher = lesen(&a);
    assert!(vorher.dc_filter && vorher.sidechain_ausloeser && vorher.einheit_abhoeren && vorher.ueberabtastung == LimiterUeberabtastung::X32);
    a.sichern();
    let wurzel = a.beenden();
    let neu = osynth::sitzung::Sitzung::oeffnen(&wurzel.join("Projekt")).unwrap();
    assert_eq!(neu.projekt.master.geraete.iter().find_map(|g| g.eigen.clone()), Some(EigenGeraet::Limiter(vorher)));
}

/// Ansicht (Anzeigeart, Maßstab, TP-Messung) kommt aus dem Projekt: Ein Projekt, das sie anders
/// gespeichert hat, zeigt sie so; sie hat keine Parameter-ID und ändert keinen Parameter.
#[test]
fn ansicht_kommt_aus_dem_projekt() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, id) = mit_limiter(tmp.path());
    assert_eq!(lesen(&a).ansicht, LimiterAnsicht::default());
    assert_eq!((limiter::anzeigeart(&a.h.ctx, &id), limiter::massstab(&a.h.ctx, &id), limiter::tp_messung(&a.h.ctx, &id)), (LimiterAnzeigeart::Schnell, LimiterMassstab::Lautheit, true));
    let vorher = EigenGeraet::Limiter(lesen(&a));
    // wie nach dem Öffnen eines Projekts oder nach Rückgängig: Das Modell hat eine andere Ansicht
    a.h.state_mut().einstellen(|p, _, _| {
        if let Some(EigenGeraet::Limiter(l)) = &mut p.master.geraete[0].eigen {
            l.ansicht = LimiterAnsicht { anzeigeart: LimiterAnzeigeart::Langsam, massstab: LimiterMassstab::K14, tp_messen: false };
        }
    });
    a.schritte(4);
    assert_eq!((limiter::anzeigeart(&a.h.ctx, &id), limiter::massstab(&a.h.ctx, &id), limiter::tp_messung(&a.h.ctx, &id)), (LimiterAnzeigeart::Langsam, LimiterMassstab::K14, false));
    assert!(a.gibt_es("Maßstab: K-14") && a.gibt_es("Anzeigeart: Langsam"));
    assert!(!a.gibt_es("Zeitskala: Kurzzeit"), "beim Maßstab K-14 steht das Lautheitsfeld nicht da");
    // kein Parameter hat sich geändert
    let jetzt = EigenGeraet::Limiter(lesen(&a));
    for pid in 0..lp::ANZAHL {
        assert_eq!(jetzt.wert(pid), vorher.wert(pid), "Parameter {pid}");
    }
    // Bilder und Tests dürfen eine Ansicht verlangen: Sie landet im Projekt
    limiter::massstab_setzen(&a.h.ctx, &id, limiter::Massstab::Db48);
    limiter::anzeigeart_setzen(&a.h.ctx, &id, limiter::Anzeigeart::Alles);
    a.schritte(3);
    assert_eq!(lesen(&a).ansicht, LimiterAnsicht { anzeigeart: LimiterAnzeigeart::Alles, massstab: LimiterMassstab::Db48, tp_messen: false });
}

/// Die Lautheitsmessung beginnt mit der Wiedergabe neu, außer es ist am Limiter abgeschaltet.
#[test]
fn wiedergabe_start_setzt_die_lautheitsmessung_zurueck() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, id) = mit_limiter(tmp.path());
    a.schritte(6);
    let g = a.app().engine().expect("Engine").geraet(&id).expect("der Limiter ist in der Engine");
    let stand = || g.anzeige.limiter.ruecksetz_stand();
    let vor = stand();
    a.taste(Key::Space, Modifiers::NONE);
    a.schritte(4);
    assert_eq!(stand(), vor + 1, "Start der Wiedergabe setzt die Messung nicht zurück");
    // Stop setzt nicht zurück
    a.taste(Key::Space, Modifiers::NONE);
    a.schritte(4);
    assert_eq!(stand(), vor + 1);
    // abgeschaltet: der nächste Start lässt die Messung stehen
    a.h.state_mut().einstellen(|p, _, _| {
        if let Some(EigenGeraet::Limiter(l)) = &mut p.master.geraete[0].eigen {
            l.lautheit.auto_reset = false;
        }
    });
    a.schritte(4);
    a.taste(Key::Space, Modifiers::NONE);
    a.schritte(4);
    assert_eq!(stand(), vor + 1, "abgeschaltet, und die Messung wurde doch zurückgesetzt");
    a.taste(Key::Space, Modifiers::NONE);
    a.schritte(4);
    // zwei Limiter, einer abgeschaltet: nur der andere wird zurückgesetzt
    let projekt = a.projekt().clone();
    assert_eq!(limiter::messungen_bei_start_zuruecksetzen(&projekt, |_| Some(g.clone())), 0);
    let mut beide = projekt.clone();
    beide.master.eigenes_geraet_hinzufuegen(EigenArt::Limiter);
    assert_eq!(limiter::messungen_bei_start_zuruecksetzen(&beide, |_| Some(g.clone())), 1);
    assert_eq!(stand(), vor + 2);
}

#[test]
fn lautheit_massstab_anzeigeart_und_sidechain_quelle() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, id) = mit_limiter(tmp.path());
    a.h.state_mut().einstellen(|p, _, _| {
        p.spur_hinzufuegen("Kick", SpurArt::Audio);
    });
    // Anzeige mit Material vorgeben (statt Ton aus der Engine)
    let t = Geteilt::neu(&EigenArt::Limiter.standard());
    t.anzeige.abtastrate.store(48_000, Ordering::Relaxed);
    eigen::anzeige_vorgeben(&a.h.ctx, &id, t.clone());
    let az = &t.anzeige.limiter;
    material(&t, 0, 2400, 1.6, 180);
    az.aus_wahre_spitze_db[0].setzen(-0.2);
    az.aus_spitze_db[0].setzen(-0.9);
    az.minderung_max_db.setzen(4.1);
    az.lufs_kurzzeit.setzen(-13.5);
    az.lufs_momentan.setzen(-13.0);
    az.lufs_integriert.setzen(-14.2);
    az.lufs_momentan_hoechst.setzen(-11.4);
    az.lufs_kurzzeit_hoechst.setzen(-12.6);
    a.schritte(6);
    assert_eq!(limiter::gelesen(&a.h.ctx, &id), 2400, "die Oberfläche hat den Verlauf nicht gelesen");

    // Zahlen über den Metern: wahre Spitze (TP an), größte Minderung, höchste Kurzzeit-Lautheit
    assert!(a.gibt_es("Höchster Pegel am Ausgang: −0,2") && a.gibt_es("Größte Pegelminderung: −4,1") && a.gibt_es("Höchste Lautheit: −12,6"));
    assert!(a.gibt_es("Lautheit Kurzzeit: −13,5"));
    // Schilder an den tiefsten Zacken, mit Abstand (150 Punkte = 545 Punkte des Verlaufs)
    let schilder = limiter::schilder(&a.h.ctx, &id);
    assert!(schilder.len() >= 2 && schilder.len() <= 6, "Schilder: {schilder:?}");
    assert!(schilder.iter().all(|(_, db)| (db - 4.35).abs() < 0.1), "{schilder:?}");
    let mut orte: Vec<u64> = schilder.iter().map(|s| s.0).collect();
    orte.sort();
    assert!(orte.windows(2).all(|w| w[1] - w[0] >= 540), "Schilder stehen zu dicht: {orte:?}");

    // TP-Messung aus: Die Zahl zeigt die Sample-Spitze
    assert!(limiter::tp_messung(&a.h.ctx, &id));
    a.klick_auf("True-Peak-Messung");
    assert!(!limiter::tp_messung(&a.h.ctx, &id) && a.gibt_es("Höchster Pegel am Ausgang: −0,9"));
    // die Messart steht als Ansicht im Projekt (ohne Parameter-ID)
    assert!(!lesen(&a).ansicht.tp_messen);
    // Klick auf die Zahl setzt sie zurück
    a.klick_auf("Höchster Pegel am Ausgang: −0,9");
    assert!(a.gibt_es("Höchster Pegel am Ausgang: −∞"));
    a.klick_auf("Größte Pegelminderung: −4,1");
    assert!(a.gibt_es("Größte Pegelminderung: 0,0"));

    // --- Lautheit: Ziel, Skala, Zeitskala (stehen im Projekt und gehen mit Strg+Z zurück)
    let lesen_l = |a: &Pr| lesen(a).lautheit;
    a.klick_auf("Lautheitsziel: −14 (Strm)");
    a.klick_auf("−23 (EBU R 128)");
    assert_eq!(lesen_l(&a).ziel, LimiterLautheitsZiel::Ebu);
    assert!(a.gibt_es("Lautheitsziel: −23 (EBU)") && a.gibt_es("Lautheitsskala: EBU +9"));
    rueck(&mut a);
    assert_eq!(lesen_l(&a).ziel, LimiterLautheitsZiel::Streaming);
    // eigenes Ziel: gleich eintippen
    a.klick_auf("Lautheitsziel: −14 (Strm)");
    a.klick_auf("Eigenes Ziel (−16,0) …");
    tippen(&mut a, "-11,5", Key::Enter);
    let l = lesen_l(&a);
    assert_eq!((l.ziel, l.ziel_eigen_lufs), (LimiterLautheitsZiel::Eigen, -11.5));
    assert!(a.gibt_es("Lautheitsziel: −11,5 LUFS"));
    a.klick_auf("Lautheitsskala: Ziel +9");
    a.klick_auf("+18 LU über dem Ziel");
    assert_eq!(lesen_l(&a).skala, LimiterLautheitsSkala::Plus18);
    a.klick_auf("Lautheitsskala: Ziel +18");
    a.klick_auf("Relativ zum Ziel (LU)");
    assert!(lesen_l(&a).relativ && a.gibt_es("Lautheit Kurzzeit: −2,0"), "relativ zum Ziel: −13,5 LUFS sind −2,0 LU");
    a.klick_auf("Zeitskala: Kurzzeit");
    a.klick_auf("Integriert (seit dem Zurücksetzen)");
    assert_eq!(lesen_l(&a).zeit, LimiterLautheitsZeit::Integriert);
    assert!(a.gibt_es("Lautheit Integriert: −2,7"));
    // bei „Integriert“ wählbar: höchste momentane oder höchste Kurzzeit-Lautheit
    assert!(a.gibt_es("Höchste Lautheit: +0,1"));
    a.klick_auf("Höchste Lautheit: +0,1");
    assert!(lesen_l(&a).hoechstwert_kurzzeit && a.gibt_es("Höchste Lautheit: −1,1"));
    // Messung beim Start der Wiedergabe neu beginnen: Vorgabe an, im Menü der Zeitskala abschaltbar
    assert!(lesen_l(&a).auto_reset);
    a.klick_auf("Zeitskala: Integriert");
    a.klick_auf("Beim Start der Wiedergabe zurücksetzen");
    assert!(!lesen_l(&a).auto_reset);
    a.klick_auf("Zeitskala: Integriert");
    a.klick_auf("Beim Start der Wiedergabe zurücksetzen");
    assert!(lesen_l(&a).auto_reset);

    // Lautheitsbereich: die Klammer nennt seine Grenzen (10. und 95. Perzentil der Kurzzeitwerte)
    az.lautheitsbereich_lu.setzen(6.5);
    az.lautheitsbereich_von_lufs.setzen(-18.5);
    az.lautheitsbereich_bis_lufs.setzen(-12.0);
    a.schritte(3);
    assert!(a.gibt_es("Lautheitsbereich 6,5 LU: −18,5 bis −12,0 LUFS"));
    let klammer = flaeche(&mut a, "Lautheitsbereich 6,5 LU: −18,5 bis −12,0 LUFS");
    // enger Bereich weiter oben: die Klammer wandert mit und wird kürzer
    az.lautheitsbereich_lu.setzen(2.0);
    az.lautheitsbereich_von_lufs.setzen(-13.0);
    az.lautheitsbereich_bis_lufs.setzen(-11.0);
    a.schritte(3);
    let eng = flaeche(&mut a, "Lautheitsbereich 2,0 LU: −13,0 bis −11,0 LUFS");
    assert!(eng.height() < klammer.height() * 0.5 && eng.bottom() < klammer.bottom() - 10.0 && eng.top() < klammer.top() + 1.0 + klammer.height(), "Klammer {klammer:?} → {eng:?}");
    assert!((klammer.height() / eng.height() - 6.5 / 2.0).abs() < 0.4, "Höhe der Klammer folgt dem Bereich: {} und {}", klammer.height(), eng.height());

    // Anhalten und Zurücksetzen gehen an den Rechenkern
    a.klick_auf("Lautheitsmessung anhalten");
    assert!(az.lautheit_pause.load(Ordering::Relaxed));
    a.klick_auf("Lautheitsmessung anhalten");
    assert!(!az.lautheit_pause.load(Ordering::Relaxed));
    az.aus_spitze_db[0].setzen(-3.0);
    a.schritte(2);
    assert!(a.gibt_es("Höchster Pegel am Ausgang: −3,0"));
    a.klick_auf("Messung zurücksetzen");
    assert!(a.gibt_es("Höchster Pegel am Ausgang: −∞"), "Zurücksetzen löscht die Höchstwerte der Meter nicht");

    // --- Maßstab: ohne Lautheit entfällt das Lautheitsfeld, der Verlauf wird breiter
    assert_eq!(limiter::massstab(&a.h.ctx, &id), limiter::Massstab::Lautheit);
    a.klick_auf("Maßstab: Lautheit");
    a.klick_auf("32 dB");
    assert_eq!(limiter::massstab(&a.h.ctx, &id), limiter::Massstab::Db32);
    assert_eq!(lesen(&a).ansicht.massstab, LimiterMassstab::Db32, "der Maßstab steht nicht im Projekt");
    assert_eq!(flaeche(&mut a, "Limiter Verlauf").width().round(), 884.0);
    assert!(!a.gibt_es("Zeitskala: Integriert"), "das Lautheitsfeld steht noch da");
    a.klick_auf("Maßstab: 32 dB");
    a.klick_auf("Lautheit");
    assert_eq!(flaeche(&mut a, "Limiter Verlauf").width().round(), 686.0);

    // --- Anzeigeart: die Reihe klappt auf, Klick wählt und schließt
    assert_eq!(limiter::anzeigeart(&a.h.ctx, &id), limiter::Anzeigeart::Schnell);
    for (art, name) in limiter::Anzeigeart::ALLE.iter().zip(limiter::Anzeigeart::NAMEN).rev() {
        let knopf = format!("Anzeigeart: {}", limiter::anzeigeart(&a.h.ctx, &id).name());
        a.klick_auf(&knopf);
        a.klick_auf(&format!("Anzeige: {name}"));
        assert_eq!(limiter::anzeigeart(&a.h.ctx, &id), *art);
        assert_eq!(lesen(&a).ansicht.anzeigeart, *art, "die Anzeigeart steht nicht im Projekt");
        assert!(!a.gibt_es("Anzeige: Aus"), "die Reihe schließt sich nach der Wahl nicht");
        // die Reihe liegt über der Fußleiste (wie im Vorbild): Maus wegnehmen, sonst klappt
        // das Dither-Feld darunter auf und verdeckt die Knopfgruppe
        let weg = flaeche(&mut a, "Limiter Verlauf").center();
        a.hin(weg);
        a.schritte(30);
    }
    // Klick daneben schließt sie ohne Wahl
    a.klick_auf("Anzeigeart: Langsam bis voll");
    assert!(a.gibt_es("Anzeige: Alles"));
    let daneben = flaeche(&mut a, "Limiter Verlauf").center();
    a.klick(daneben);
    assert!(!a.gibt_es("Anzeige: Alles") && limiter::anzeigeart(&a.h.ctx, &id) == limiter::Anzeigeart::LangsamBisVoll);

    // --- Sidechain: Quelle im Ausgangsfeld wählen (wie bei Kanal-EQ und Multiband)
    let st = osynth_engine::Status::default();
    assert_eq!(osynth::geraete::sidechain_feld(&a.projekt().master.geraete[0], &st), (true, true), "der Limiter bietet kein Sidechain-Feld an");
    let d = flaeche(&mut a, "Deckel: −1,0 dBTP").center();
    a.hin(d);
    a.schritte(2);
    a.klick_auf("Sidechain-Quelle");
    a.klick_auf("Kick");
    a.schritte(2);
    let kick = a.projekt().spuren[0].id.clone();
    assert_eq!(a.projekt().master.geraete[0].sidechain.iter().map(|q| q.kanal.clone()).collect::<Vec<_>>(), [kick]);
}

#[test]
fn automation_read_bewegt_den_regler() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, id) = mit_limiter(tmp.path());
    let b = lp::bereich(lp::VERSTAERKUNG).unwrap();
    let ziel = AutomationsZiel::Parameter { plugin: id.clone(), param: lp::VERSTAERKUNG };
    a.h.state_mut().einstellen(move |pr, _, _| {
        pr.master.automation.kurve_oder_neu(&ziel).punkte = vec![Punkt::neu(0.0, b.normiert(12.0))];
    });
    a.schritte(6);
    // der Regler steht auf dem Wert der Kurve, das Modell behält seinen
    a.h.step();
    let gezeigt = a.h.query_all_by_label("Verstärkung").last().and_then(|n| n.accesskit_node().numeric_value()).expect("Wert des Reglers");
    assert!((gezeigt - 12.0).abs() < 1e-6, "der Regler folgt der Automation nicht: {gezeigt}");
    a.schritte(30);
    assert_eq!(lesen(&a).verstaerkung_db, 0.0, "die Oberfläche schreibt den gezeigten Wert ins Modell zurück");
    // die Engine nennt die Parameter des Geräts beim Namen; alle 16 sind automatisierbar
    let liste = a.h.state().engine().expect("Engine läuft").plugin_parameter(&id);
    assert_eq!(liste.len() as u32, lp::ANZAHL);
    let v = liste.iter().find(|q| q.id == lp::VERSTAERKUNG).expect("Verstärkung in der Parameterliste");
    assert_eq!(v.name, "Verstärkung");
    assert!(v.automatisierbar);
    assert!(liste.iter().any(|q| q.name == "Sidechain löst aus") && liste.iter().any(|q| q.name == "Differenz abhören"));
}

struct Allein {
    pl: Plugin,
    status: osynth_engine::Status,
    geteilt: Arc<Geteilt>,
}

/// Fordert die Oberfläche nach diesem Bild von sich aus ein weiteres an?
fn will_neues_bild(h: &Harness<Allein>) -> bool {
    h.output().viewport_output.get(&ViewportId::ROOT).is_some_and(|v| v.repaint_delay < std::time::Duration::from_millis(100))
}

fn allein(art: limiter::Anzeigeart) -> (Harness<'static, Allein>, Arc<Geteilt>, String) {
    let mut kanal = Kanal::default();
    let pl = kanal.eigenes_geraet_hinzufuegen(EigenArt::Limiter);
    // mit Anzeige aus der Engine, aber ohne Ton: Verlauf, Pegel und Lautheit stehen still
    let t = Geteilt::neu(pl.eigen.as_ref().unwrap());
    t.anzeige.abtastrate.store(48_000, Ordering::Relaxed);
    let id = pl.id.clone();
    let h = Harness::builder().with_size(vec2(950.0, 570.0)).with_step_dt(1.0 / 60.0).with_max_steps(40).with_context_setup(osynth::theme::einrichten).build_ui_state(
        |ui, z: &mut Allein| {
            let r = ui.ctx().content_rect();
            let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(r));
            kind.set_clip_rect(r);
            let mut d = eigen::Inhalt { pl: &mut z.pl, kanal_name: "Master", kanal_farbe: osynth::theme::spurfarbe(3), sc_wahl: &[], status: &z.status, geteilt: Some(&z.geteilt), schliessbar: false, instanzen: &[] };
            eigen::inhalt(&mut kind, &mut d);
        },
        Allein { pl: pl.clone(), status: osynth_engine::Status::default(), geteilt: t.clone() },
    );
    limiter::anzeigeart_setzen(&h.ctx, &id, art);
    (h, t, id)
}

#[test]
fn ruhe_ohne_neuzeichnen_und_laufende_anzeige() {
    let (mut h, t, id) = allein(limiter::Anzeigeart::Schnell);
    limiter::erweitert_setzen(&h.ctx, &id, true);
    // `try_run` läuft, bis kein neues Bild mehr angefordert wird; scheitert es, zeichnet das
    // Fenster ohne Anlass dauernd neu
    assert!(h.try_run().is_ok(), "das Fenster fordert in Ruhe dauernd neue Bilder an");
    let v = h.query_all_by_label("Limiter Verlauf").next().map(|n| n.rect()).expect("Verlauf");
    assert_eq!((v.width(), v.height()), (686.0, 512.0));
    assert!(h.query_all_by_label("Lookahead").next().is_some() && h.query_all_by_label("Kopplung Release").next().is_some());

    // laufende Begrenzung: je Bild sieben neue Punkte (400 je Sekunde)
    for bild in 0..90 {
        material(&t, 7 * bild, 7, 1.5, 150);
        t.anzeige.limiter.aus_wahre_spitze_db[0].setzen(-0.1);
        t.anzeige.limiter.minderung_db[0].setzen(2.0);
        h.step();
        assert!(will_neues_bild(&h), "solange Signal läuft, muss das Fenster weiterzeichnen");
    }
    assert_eq!(limiter::gelesen(&h.ctx, &id), 630);
    // die Zacken tragen Schilder (alle 150 Punkte eine, also höchstens jede vierte)
    let schilder = limiter::schilder(&h.ctx, &id);
    assert!(!schilder.is_empty() && schilder.iter().all(|s| (s.1 - 3.81).abs() < 0.1), "{schilder:?}");

    // der Rechenkern liefert nichts mehr (Wiedergabe steht): Meter klingen aus, dann ist Ruhe,
    // und das Bild bleibt stehen
    t.anzeige.limiter.minderung_db[0].setzen(0.0);
    let mut ruhig = false;
    for _ in 0..40 {
        if h.try_run().is_ok() {
            ruhig = true;
            break;
        }
    }
    assert!(ruhig, "nach dem Ende des Signals kommt das Fenster nicht zur Ruhe");
    assert_eq!(limiter::schilder(&h.ctx, &id), schilder, "das stehende Bild hat sich verändert");

    // der Rechenkern läuft weiter, aber es liegt nur Stille an: Der Rest läuft aus dem Bild
    // (686 Punkte bei 110 Punkten je Sekunde: gut 6 s), dann fordert das Fenster nichts mehr an
    let mut bilder = 0;
    loop {
        for _ in 0..7 {
            t.anzeige.limiter.verlauf.schieben(VerlaufPunkt { lufs: -200.0, lufs_kurzzeit: -200.0, lufs_integriert: -200.0, ..Default::default() });
        }
        h.step();
        bilder += 1;
        if !will_neues_bild(&h) {
            break;
        }
        assert!(bilder < 600, "das Fenster zeichnet weiter, obwohl nur noch Stille im Bild steht");
    }
    assert!(bilder > 300, "das Bild ist schon nach {bilder} Bildern stehen geblieben, obwohl noch Signal zu sehen war");
    assert!(limiter::schilder(&h.ctx, &id).is_empty());
    // weitere Stille: weiter Ruhe
    for _ in 0..30 {
        for _ in 0..7 {
            t.anzeige.limiter.verlauf.schieben(VerlaufPunkt { lufs: -200.0, lufs_kurzzeit: -200.0, lufs_integriert: -200.0, ..Default::default() });
        }
        h.step();
        assert!(!will_neues_bild(&h));
    }
}

#[test]
fn jede_anzeigeart_laeuft_und_ruht() {
    for art in limiter::Anzeigeart::ALLE {
        let (mut h, t, id) = allein(art);
        assert!(h.try_run().is_ok(), "{art:?}: Unruhe ohne Signal");
        let mut lief = false;
        for bild in 0..600 {
            material(&t, 7 * bild, 7, 1.5, 150);
            h.step();
            lief |= will_neues_bild(&h);
        }
        assert_eq!(limiter::anzeigeart(&h.ctx, &id), art);
        assert_eq!(limiter::gelesen(&h.ctx, &id), 4200, "{art:?}: der Verlauf wird auch gelesen, wenn er nicht zu sehen ist");
        // „Aus“ zeigt nichts und zeichnet auch nicht neu; die anderen laufen
        assert_eq!(lief, art != limiter::Anzeigeart::Aus, "{art:?}");
        assert_eq!(limiter::schilder(&h.ctx, &id).is_empty(), art == limiter::Anzeigeart::Aus, "{art:?}: Schilder");
        // Signal endet: Ruhe
        let mut ruhig = false;
        for _ in 0..40 {
            if h.try_run().is_ok() {
                ruhig = true;
                break;
            }
        }
        assert!(ruhig, "{art:?}: kommt nach dem Ende des Signals nicht zur Ruhe");
    }
}

#[test]
fn kurzfassung_zeigt_verlauf_und_ruht() {
    // die Kurzfassung in der Geräte-Kette allein: kleine Wellenform und Pegelminderung, im Designsystem
    let l = LimiterEinstellung { verstaerkung_db: 6.0, ..Default::default() };
    let t = Geteilt::neu(&EigenGeraet::Limiter(l.clone()));
    t.anzeige.abtastrate.store(48_000, Ordering::Relaxed);
    let mut h = Harness::builder().with_size(vec2(limiter::KURZ_BREITE, 180.0)).with_step_dt(1.0 / 60.0).with_max_steps(20).with_context_setup(osynth::theme::einrichten).build_ui_state(
        |ui, z: &mut (LimiterEinstellung, Arc<Geteilt>)| {
            let r = ui.ctx().content_rect();
            let u = eigen::Umfeld { plugin_id: "kurz", geteilt: Some(&z.1), sidechain_gewaehlt: false, umgangen: false };
            limiter::kurz(ui, r, &mut z.0, &u);
        },
        (l, t.clone()),
    );
    assert!(h.try_run().is_ok(), "die Kurzfassung fordert in Ruhe dauernd neue Bilder an");
    assert!(h.query_all_by_label("Limiter Verlauf klein").next().is_some());
    // läuft Signal, zeichnet sie weiter
    material(&t, 0, 7, 1.5, 150);
    t.anzeige.limiter.minderung_db[0].setzen(3.0);
    h.step();
    assert!(h.try_run().is_err(), "solange begrenzt wird, muss die Kurzfassung weiterzeichnen");
    assert_eq!(limiter::gelesen(&h.ctx, "kurz"), 7);
    t.anzeige.limiter.minderung_db[0].setzen(0.0);
    let mut ruhig = false;
    for _ in 0..40 {
        if h.try_run().is_ok() {
            ruhig = true;
            break;
        }
    }
    assert!(ruhig, "die Kurzfassung kommt nicht zur Ruhe");
}

#[test]
fn export_haelt_den_deckel() {
    // Offline-Export mit +12 dB Verstärkung und −1,0 dBTP Deckel: Die Spitzen bleiben darunter
    let wav_dir = tempfile::tempdir().unwrap();
    let wav_pfad = wav_dir.path().join("laut.wav");
    let sr = 48_000u32;
    {
        let mut wr = hound::WavWriter::create(&wav_pfad, hound::WavSpec { channels: 2, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float }).unwrap();
        for i in 0..48_000 {
            let v = (TAU * 1000.0 * i as f64 / sr as f64).sin() as f32 * 0.5;
            wr.write_sample(v).unwrap();
            wr.write_sample(v).unwrap();
        }
        wr.finalize().unwrap();
    }
    let mut p = Projekt::neu("LimExport", 120.0);
    let sp = p.spur_hinzufuegen("Ton", SpurArt::Audio);
    sp.clip_hinzufuegen(
        "c1",
        0.0,
        2.0,
        ClipInhalt::Audio(AudioClip {
            sample: SampleVerweis { datei: "laut.wav".into(), inhalt: Inhalt::von_bytes(b"laut"), bytes: 0 },
            versatz_s: 0.0,
            quell_tempo: None,
            folgt_tempo: false,
            modus: Default::default(),
            halbtoene: 0.0,
            pegel_db: 0.0,
            einblenden: 0.0,
            ausblenden: 0.0,
            wiederholen: false,
            ohne_kantenblende: true,
            ueber_ende: 0.0,
            ueber_anfang: 0.0,
            einblenden_biegung: 0.0,
            ausblenden_biegung: 0.0,
            flex: false,
            flex_marker: Vec::new(),
            rueckwaerts: false,
        }),
    );
    let lim = p.master.eigenes_geraet_hinzufuegen(EigenArt::Limiter);
    if let Some(EigenGeraet::Limiter(e)) = &mut lim.eigen {
        e.verstaerkung_db = 12.0;
        e.deckel_db = -1.0;
        e.true_peak = true;
    }
    struct Q(std::path::PathBuf);
    impl osynth_engine::SampleQuelle for Q {
        fn pfad(&self, _v: &SampleVerweis) -> std::path::PathBuf {
            self.0.clone()
        }
    }
    let out = wav_dir.path().join("gemastert.wav");
    Engine::exportieren(&p, &Q(wav_pfad), &Export { ziel: out.clone(), bereich: Some((0.0, 2.0)), abtastrate: sr, bits: 32, ausklang_s: 0.0 }, &mut |_| {}).unwrap();
    let samples: Vec<f32> = hound::WavReader::open(&out).unwrap().samples::<f32>().map(|x| x.unwrap()).collect();
    let max_pk = samples.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
    // der Kopfhörer-Deckel ist im Testprojekt an (−12 dB): Es zählt, dass Signal da ist und der Deckel hält
    assert!(max_pk > 0.1, "Export war stumm: {max_pk}");
    assert!(max_pk <= 0.90, "Export hat den Deckel überschritten: {max_pk}");
}
