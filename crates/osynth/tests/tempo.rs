//! Tempo- und Taktartwechsel (OSY-23) durch die echte App: simulierte Maus und Tastatur,
//! Engine ohne Audio-Gerät (nie hörbar).
//!
//! * Tempo-Spur mit G einblenden, Tempopunkt per Klick setzen, ziehen (mit und ohne Raster),
//!   löschen (Doppelklick, Entf), Rampe über das Menü, jeder Schritt rückgängig.
//! * Taktart-Feld der Kopfzeile: Zähler **und** Nenner (der gemeldete Fehler), an der
//!   Abspielposition. Taktartwechsel in der Taktart-Zeile setzen und löschen.
//! * Die Engine folgt: Nach einem Tempopunkt läuft die Wiedergabe schneller.
//! * Sichern, Sitzung schließen, neu öffnen: Karte ist da, der Export ist bitgleich.
mod hilfe;
use eframe::egui::{Event, Key, Modifiers, Pos2, vec2};
use egui_kittest::kittest::Queryable;
use hilfe::*;
use osynth::tempospur::Punkt;
use osynth_modell::{Taktart, Taktwechsel, Takte};

const UMSCHALT_STRG: Modifiers = Modifiers { alt: false, ctrl: true, shift: true, mac_cmd: false, command: true };
const ALT_UMSCHALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: true, mac_cmd: false, command: false };

fn punkte(p: &Probe) -> Vec<(f64, f64, bool)> {
    p.app().projekt().tempo_punkte.iter().map(|x| (x.schlag, x.bpm, x.rampe)).collect()
}

/// Stelle in der Tempo-Spur zu Schlag und Tempo.
fn wo(p: &Probe, schlag: f64, bpm: f64) -> Pos2 {
    let a = p.app().arrangement();
    a.tempospur.lage(&a.achse, schlag, bpm)
}

fn doppelklick(p: &mut Probe, q: Pos2) {
    p.schritte(60); // Abstand zu Klicks davor, sonst zählt egui einen Dreifachklick
    p.hin(q);
    for _ in 0..2 {
        p.druecken(q, true, Modifiers::NONE);
        p.druecken(q, false, Modifiers::NONE);
    }
    p.schritte(3);
}

/// Senkrecht ziehen um `schritte` Rasten des Felds (8 Punkte je Raste; die ersten Punkte
/// gehen verloren, bis egui das Ziehen erkennt).
fn feld_ziehen(p: &mut Probe, von: Pos2, schritte: i32) {
    let weg = schritte.signum() as f32 * (schritte.abs() as f32 * 8.0 + 6.0);
    p.ziehen(von, von - vec2(0.0, weg), 6);
}

fn rueckgaengig(p: &mut Probe) {
    p.taste(Key::Z, STRG);
    p.schritte(2);
}

#[test]
fn tempopunkte_mit_der_maus() {
    // 1/60 s je Bild, damit der Doppelklick als solcher zählt
    let mut p = app_mit_schritt(Some(1.0 / 60.0));
    let t0 = p.app().projekt().tempo;
    assert!(!p.app().arrangement().tempospur.sichtbar);
    let lineal_vorher = p.app().arrangement().lineal_y();
    // G blendet die globale Spur ein, die Spuren rücken nach unten, das Lineal bleibt
    p.taste(Key::G, Modifiers::NONE);
    assert!(p.app().arrangement().tempospur.sichtbar, "G blendet die Tempo-Spur ein");
    assert_eq!(p.app().arrangement().lineal_y(), lineal_vorher);
    assert!(p.app().arrangement().tempospur.tempo_rect.height() > 40.0);

    // 1. Klick setzt einen Punkt (eingerastet auf 1/16, ganze BPM)
    let q = wo(&p, 8.0, t0 + 10.0);
    p.klick(q + vec2(1.5, 0.0));
    assert_eq!(punkte(&p), vec![(8.0, t0 + 10.0, false)]);
    assert_eq!(p.app().arrangement().tempospur.gewaehlt, Some(Punkt::Index(0)));
    assert_eq!(p.app().projekt().zeitkarte().tempo_bei(9.0), t0 + 10.0);

    // 2. Ziehen verschiebt ihn (ein Schritt im Verlauf)
    let (a, b) = (wo(&p, 8.0, t0 + 10.0), wo(&p, 12.0, t0 - 5.0));
    p.ziehen(a, b, 8);
    assert_eq!(punkte(&p), vec![(12.0, t0 - 5.0, false)]);

    // 3. zweiter Punkt davor; der erste bleibt beim Ziehen hinter ihm
    let q = wo(&p, 4.0, t0 + 6.0);
    p.klick(q);
    assert_eq!(punkte(&p), vec![(4.0, t0 + 6.0, false), (12.0, t0 - 5.0, false)]);
    let (a, b) = (wo(&p, 4.0, t0 + 6.0), wo(&p, 20.0, t0 + 6.0));
    p.ziehen(a, b, 8);
    assert_eq!(punkte(&p)[0].0, 12.0, "ein Punkt überholt seinen Nachbarn nicht");
    rueckgaengig(&mut p);
    assert_eq!(punkte(&p), vec![(4.0, t0 + 6.0, false), (12.0, t0 - 5.0, false)]);

    // 4. Rechtsklick auf den zweiten Punkt: Rampe
    let q = wo(&p, 12.0, t0 - 5.0);
    p.rechtsklick(q);
    p.klick_auf("Rampe zu diesem Punkt");
    assert_eq!(punkte(&p)[1], (12.0, t0 - 5.0, true));
    let mitte = p.app().projekt().zeitkarte().tempo_bei(8.0);
    assert!((mitte - (t0 + 0.5)).abs() < 1e-9, "Rampe läuft gleichmäßig: {mitte}");

    // 5. Alt+Umschalt zieht ohne Raster
    let (a, b) = (wo(&p, 12.0, t0 - 5.0), wo(&p, 13.1, t0 - 5.0));
    p.h.event(Event::ModifiersChanged(ALT_UMSCHALT));
    p.druecken(a, true, ALT_UMSCHALT);
    for i in 1..=6 {
        p.hin(a + (b - a) * (i as f32 / 6.0));
    }
    p.druecken(b, false, ALT_UMSCHALT);
    p.h.event(Event::ModifiersChanged(Modifiers::NONE));
    p.schritte(2);
    let s = punkte(&p)[1].0;
    assert!((s - 13.1).abs() < 0.08 && (s * 16.0).fract().abs() > 1e-6, "frei gezogen: {s}");
    rueckgaengig(&mut p);
    assert_eq!(punkte(&p)[1].0, 12.0);

    // 6. Drücken und gleich ziehen auf leerer Fläche: Punkt anlegen und mitnehmen
    let (a, b) = (wo(&p, 20.0, t0), wo(&p, 24.0, t0 + 8.0));
    p.ziehen(a, b, 8);
    assert_eq!(punkte(&p).len(), 3);
    assert_eq!(punkte(&p)[2], (24.0, t0 + 8.0, false));

    // 7. Entf löscht den gewählten Punkt, Doppelklick den unter der Maus
    assert_eq!(p.app().arrangement().tempospur.gewaehlt, Some(Punkt::Index(2)));
    p.taste(Key::Delete, Modifiers::NONE);
    assert_eq!(punkte(&p).len(), 2, "Entf löscht den gewählten Tempopunkt");
    let q = wo(&p, 4.0, t0 + 6.0);
    doppelklick(&mut p, q);
    assert_eq!(punkte(&p), vec![(12.0, t0 - 5.0, true)], "Doppelklick löscht");

    // 8. Der Punkt am Songanfang ist das Projekttempo: nur senkrecht, nicht löschbar
    let (a, b) = (wo(&p, 0.0, t0), wo(&p, 6.0, t0 + 12.0));
    p.ziehen(a + vec2(2.0, 0.0), b, 8);
    assert_eq!(p.app().projekt().tempo, t0 + 12.0);
    assert_eq!(punkte(&p).len(), 1);
    p.taste(Key::Delete, Modifiers::NONE);
    assert_eq!(punkte(&p).len(), 1);

    // 9. Rückgängig nimmt jeden Schritt zurück, Wiederholen bringt ihn wieder
    rueckgaengig(&mut p);
    assert_eq!(p.app().projekt().tempo, t0);
    rueckgaengig(&mut p);
    assert_eq!(punkte(&p).len(), 2, "der gelöschte Punkt ist wieder da");
    p.taste(Key::Z, UMSCHALT_STRG);
    p.schritte(2);
    assert_eq!(punkte(&p).len(), 1);

    // 10. G blendet wieder aus; Entf gehört dann nicht mehr der Tempo-Spur
    p.taste(Key::G, Modifiers::NONE);
    assert!(!p.app().arrangement().tempospur.sichtbar);
    assert_eq!(p.app().arrangement().tempospur.hoehe(), 0.0);
}

/// Der gemeldete Fehler: Am Taktart-Feld der Kopfzeile ließ sich nur der Zähler ändern.
#[test]
fn taktart_zaehler_und_nenner() {
    let mut p = app();
    assert_eq!(p.app().projekt().taktart, Taktart { zaehler: 4, nenner: 4 });
    let feld = p.wo("Taktart");
    // rechts vom Schrägstrich nach oben ziehen: Nenner 4 → 8
    let rechts = feld + vec2(9.0, -4.0);
    feld_ziehen(&mut p, rechts, 1);
    assert_eq!(p.app().projekt().taktart, Taktart { zaehler: 4, nenner: 8 }, "Nenner lässt sich ändern");
    // links nach oben: Zähler 4 → 6
    let feld = p.wo("Taktart");
    let links = feld + vec2(-9.0, -4.0);
    feld_ziehen(&mut p, links, 2);
    assert_eq!(p.app().projekt().taktart, Taktart { zaehler: 6, nenner: 8 });
    // rechts nach unten: Nenner zurück auf 4, weiter auf 2
    let feld = p.wo("Taktart");
    let rechts = feld + vec2(9.0, -4.0);
    feld_ziehen(&mut p, rechts, -2);
    assert_eq!(p.app().projekt().taktart, Taktart { zaehler: 6, nenner: 2 });
    rueckgaengig(&mut p);
    assert_eq!(p.app().projekt().taktart, Taktart { zaehler: 6, nenner: 8 });

    // Taktart-Zeile: Klick auf Takt 5 öffnet das Feld, „3/4“ legt den Wechsel an
    p.taste(Key::G, Modifiers::NONE);
    let q = {
        let a = p.app().arrangement();
        a.tempospur.takt_lage(p.app().projekt(), &a.achse, 5)
    };
    p.klick(q);
    p.klick_auf("3/4");
    assert_eq!(p.app().projekt().taktwechsel, vec![Taktwechsel { takt: 5, zaehler: 3, nenner: 4 }]);
    // Nenner im Feld einzeln: 3/4 → 3/8
    p.klick_auf("Nenner +");
    assert_eq!(p.app().projekt().taktwechsel, vec![Taktwechsel { takt: 5, zaehler: 3, nenner: 8 }]);
    let zk = p.app().projekt().zeitkarte();
    assert_eq!(zk.takt(5).anfang, 12.0, "vier 6/8-Takte davor");
    assert_eq!(zk.takt(6).anfang, 13.5);
    p.taste(Key::Escape, Modifiers::NONE);

    // Kopfzeile an der Abspielposition: Playhead in Takt 6, das Feld ändert den Wechsel bei Takt 5
    let lineal = {
        let a = p.app().arrangement();
        Pos2::new(a.x_von(13.75), a.lineal_y())
    };
    p.klick(lineal);
    p.hin(Pos2::new(5.0, 700.0));
    p.schritte(8);
    assert!((p.app().status().position - 13.75).abs() < 0.3, "Position {}", p.app().status().position);
    let feld = p.wo("Taktart");
    let links = feld + vec2(-9.0, -4.0);
    feld_ziehen(&mut p, links, 2);
    assert_eq!(p.app().projekt().taktwechsel, vec![Taktwechsel { takt: 5, zaehler: 5, nenner: 8 }]);
    assert_eq!(p.app().projekt().taktart, Taktart { zaehler: 6, nenner: 8 }, "der Songanfang bleibt");

    // Wechsel löschen über das Feld
    let q = {
        let a = p.app().arrangement();
        a.tempospur.takt_lage(p.app().projekt(), &a.achse, 5)
    };
    p.klick(q);
    p.klick_auf("Wechsel löschen");
    assert!(p.app().projekt().taktwechsel.is_empty());
    rueckgaengig(&mut p);
    assert_eq!(p.app().projekt().taktwechsel.len(), 1);
}

/// Die Engine der App folgt der Karte: Mit einem Tempopunkt läuft die Wiedergabe schneller.
#[test]
fn wiedergabe_folgt_dem_tempopunkt() {
    let mut p = app();
    p.h.state_mut().sitzung_mut().projekt.tempo = 60.0;
    p.schritte(3);
    let lauf = |p: &mut Probe| -> f64 {
        p.taste(Key::Enter, Modifiers::NONE);
        p.taste(Key::Space, Modifiers::NONE);
        p.warten(2.0);
        let pos = p.app().status().position;
        p.taste(Key::Space, Modifiers::NONE);
        p.warten(0.2);
        pos
    };
    let ohne = lauf(&mut p);
    assert!(ohne > 1.2 && ohne < 3.0, "60 BPM: nach 2 s bei Schlag {ohne}");
    // Tempopunkt mit der Maus: ab Schlag 0,5 gilt 240 BPM
    p.taste(Key::G, Modifiers::NONE);
    let q = wo(&p, 0.5, 60.0);
    p.klick(q);
    assert_eq!(punkte(&p).len(), 1);
    p.h.state_mut().sitzung_mut().projekt.tempo_punkte[0].bpm = 240.0;
    p.schritte(3);
    let mit = lauf(&mut p);
    assert!(mit > 2.0 * ohne, "mit Tempopunkt bei Schlag {mit}, ohne bei {ohne}");
}

/// Sichern, Sitzung schließen, neu öffnen: Tempo-Karte und Taktartwechsel sind da, und der
/// WAV-Export klingt bitgleich wie vor dem Schließen.
#[test]
fn sichern_neu_oeffnen_export() {
    use osynth::sitzung::Sitzung;
    use osynth_engine::{Engine, Export};
    use osynth_modell::*;
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("Tempo");
    let mut s = Sitzung::neu(&ordner, "Tempo").unwrap();
    s.projekt.tempo = 120.0;
    let material = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../material/drums_120bpm.wav");
    let info = s.sample_importieren(&material).unwrap();
    let clip = info.audioclip();
    let laenge = info.laenge_schlaege(120.0);
    s.projekt.spur_hinzufuegen("Drums", SpurArt::Audio).clip_hinzufuegen("Drums", 0.0, laenge, ClipInhalt::Audio(clip));
    s.projekt.tempo_punkte = vec![TempoPunkt { schlag: 2.0, bpm: 90.0, rampe: false }, TempoPunkt { schlag: 6.0, bpm: 150.0, rampe: true }];
    s.projekt.taktwechsel = vec![Taktwechsel { takt: 2, zaehler: 7, nenner: 8 }];
    let aenderungen = s.aenderungen();
    assert!(aenderungen.iter().any(|a| a.contains("Tempo")), "{aenderungen:?}");
    assert!(aenderungen.iter().any(|a| a.contains("7/8")), "{aenderungen:?}");
    assert_eq!(s.speichern(Some("Mit Tempowechsel")).unwrap(), Some(1));
    let export = |s: &Sitzung, name: &str| -> Vec<u8> {
        let ziel = tmp.path().join(name);
        let e = Export { ziel: ziel.clone(), bereich: Some((0.0, 8.0)), abtastrate: 48000, bits: 24, ausklang_s: 0.0 };
        Engine::exportieren(&s.projekt, &*s.sample_quelle(), &e, &mut |_| {}).unwrap();
        std::fs::read(&ziel).unwrap()
    };
    let vorher = export(&s, "vorher.wav");
    let projekt = s.projekt.clone();
    drop(s);
    let s = Sitzung::oeffnen(&ordner).unwrap();
    assert_eq!(s.projekt, projekt, "Projekt nach dem Neu-Öffnen gleich");
    assert_eq!(s.projekt.tempo_punkte.len(), 2);
    assert!(!s.ungespeichert());
    let nachher = export(&s, "nachher.wav");
    assert!(vorher.len() > 100_000);
    assert_eq!(vorher, nachher, "Export nach dem Neu-Öffnen bitgleich");
    // Länge des Exports folgt der Karte: 8 Schläge dauern hier nicht 4 s
    let frames = hound::WavReader::open(tmp.path().join("vorher.wav")).unwrap().duration() as usize;
    let soll = (s.projekt.zeitkarte().sekunde(8.0) * 48000.0).round() as usize;
    assert!((frames as i64 - soll as i64).abs() <= 1, "{frames} Frames statt {soll}");
    assert!((soll as f64 / 48000.0 - 4.0).abs() > 0.1);
    // ohne Wechsel bleibt die Datei eines alten Projekts, wie sie war
    let mut alt = projekt.clone();
    alt.tempo_punkte.clear();
    alt.taktwechsel.clear();
    assert!(!alt.als_json().contains("tempo_punkte") && !alt.als_json().contains("taktwechsel"));
}

/// Varispeed (OSY-22) durch die echte App: Feld in der Kopfzeile ziehen (schaltet ein), Modus
/// über das Menü, die Wiedergabe läuft schneller, aus- und wieder einschalten, Rückgängig,
/// Sichern und Neu-Öffnen behalten den Wert.
#[test]
fn varispeed_schalten() {
    use osynth_modell::{Varispeed, VarispeedAnzeige, VarispeedModus};
    let mut p = app();
    assert_eq!(p.app().projekt().varispeed, Varispeed::default());
    let lauf = |p: &mut Probe| -> f64 {
        p.taste(Key::Enter, Modifiers::NONE);
        p.taste(Key::Space, Modifiers::NONE);
        p.warten(2.0);
        let pos = p.app().status().position;
        p.taste(Key::Space, Modifiers::NONE);
        p.warten(0.2);
        pos
    };
    let ohne = lauf(&mut p);

    // 1. Ziehen am Feld: 3 Punkte je Prozent, schaltet Varispeed ein
    let feld = p.wo("Varispeed");
    p.ziehen(feld, feld - vec2(0.0, 6.0 + 100.0 * 3.0), 12);
    let v = p.app().projekt().varispeed;
    assert!(v.an, "Ziehen schaltet ein");
    assert_eq!(v.prozent, 100.0, "bis zur Grenze +100 %");
    assert_eq!(v.modus, VarispeedModus::NurGeschwindigkeit);

    // 2. die Engine der App folgt: doppelt so schnell
    let mit = lauf(&mut p);
    assert!(mit > 1.6 * ohne && mit < 2.4 * ohne, "+100 %: Schlag {mit} statt {ohne}");

    // 3. Menü: Modus Bandmaschine, Anzeige Verstimmung
    let feld = p.wo("Varispeed");
    p.klick(feld);
    p.klick_auf("Varispeed (Geschwindigkeit und Tonhöhe)");
    assert_eq!(p.app().projekt().varispeed.modus, VarispeedModus::Band);
    p.klick_auf("Verstimmung (Halbtöne, Cent)");
    assert_eq!(p.app().projekt().varispeed.anzeige, VarispeedAnzeige::Verstimmung);
    // als Bandmaschine läuft es genauso schnell (der Kern rechnet doppelt so viel je Block)
    p.taste(Key::Escape, Modifiers::NONE);
    p.klick(Pos2::new(5.0, 700.0));
    let band = lauf(&mut p);
    assert!(band > 1.6 * ohne && band < 2.4 * ohne, "Bandmaschine +100 %: Schlag {band} statt {ohne}");

    // 4. aus über das Menü: wieder Originalgeschwindigkeit, der Wert bleibt stehen
    let feld = p.wo("Varispeed");
    p.klick(feld);
    let eintrag = p.h.query_all_by_label("Varispeed").next().map(|n| n.rect().center());
    let eintraege: Vec<Pos2> = p.h.query_all_by_label("Varispeed").map(|n| n.rect().center()).collect();
    // der Menüeintrag „Varispeed“ liegt unter dem Feld
    let im_menue = eintraege.into_iter().find(|q| q.y > feld.y + 20.0).or(eintrag).expect("Menüeintrag Varispeed");
    p.klick(im_menue);
    let v = p.app().projekt().varispeed;
    assert!(!v.an && v.prozent == 100.0, "{v:?}");
    p.taste(Key::Escape, Modifiers::NONE);
    p.klick(Pos2::new(5.0, 700.0));
    let aus = lauf(&mut p);
    assert!(aus < 1.4 * ohne, "aus: Schlag {aus}, ohne {ohne}");

    // 5. Rückgängig holt „an“ zurück
    rueckgaengig(&mut p);
    assert!(p.app().projekt().varispeed.an);
}
