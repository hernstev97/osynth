//! Kanal-EQ und Verankerung eigener Geräte (OSY-29) durch das echte Programm: echte App,
//! Engine ohne Audio-Gerät (nie hörbar), simulierte Maus und Tastatur. Das Geräte-Fenster ist
//! hier eingebettet (egui_kittest kennt keine eigenen Fenster).
//!
//! * Einfügen über das Plugin-Menü (Gruppe „OSYNTH“), Fenster per Doppelklick, Band per
//!   Doppelklick im Display, Punkt ziehen, Mausrad, Entf, Strg+Z und Strg+Umschalt+Z.
//! * Sichern und Neu-Öffnen: Der EQ ist mit allen Bändern wieder da.
//! * Mixer: Klick auf das leere EQ-Feld fügt ein, Doppelklick öffnet, Insert per Klick.
//! * Kompressor einfügen und öffnen; verschwindet das Gerät, schließt sich das Fenster.
//! * Eigene Geräte aus der Leiste „Plugins“ auf eine Spur ziehen.
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::eigen;
use osynth::theme;
use osynth::zustand::UntenReiter;
use osynth_modell::*;
use std::path::Path;

const STRG: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true };
const STRG_UMSCHALT: Modifiers = Modifiers { alt: false, ctrl: true, shift: true, mac_cmd: false, command: true };

struct Probe {
    h: Harness<'static, App>,
}

/// App auf einem Projekt in `ordner` (neu oder vorhanden), Bilder im Abstand von 1/60 s, damit
/// zwei Klicks ein Doppelklick sind.
fn app(ordner: &Path) -> Probe {
    let app = App::aufbauen(&egui::Context::default(), None, Start::Vorfuehrung { ordner: ordner.join("Projekt"), mitschnitt: ordner.join("ton.wav") });
    let mut h = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(theme::einrichten)
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    // keine Suche auf der Platte: Die eigenen Geräte müssen ohne sie da sein
    osynth::geraete::plugin_liste_setzen(&h.ctx, Vec::new());
    for _ in 0..6 {
        h.step();
    }
    Probe { h }
}

impl Probe {
    fn schritte(&mut self, n: usize) {
        for _ in 0..n {
            self.h.step();
        }
    }

    fn maus(&mut self, p: Pos2, an: bool) {
        self.h.event(Event::PointerMoved(p));
        self.h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: an, modifiers: Modifiers::NONE });
        self.h.step();
    }

    fn klick(&mut self, p: Pos2) {
        self.maus(p, true);
        self.maus(p, false);
        // länger als ein Doppelklick dauern darf: Der nächste Klick zählt für sich
        self.schritte(30);
    }

    fn doppelklick(&mut self, p: Pos2) {
        for _ in 0..2 {
            self.maus(p, true);
            self.maus(p, false);
        }
        self.schritte(30);
    }

    fn ziehen(&mut self, a: Pos2, b: Pos2) {
        self.maus(a, true);
        for i in 1..=12 {
            self.h.event(Event::PointerMoved(a + (b - a) * (i as f32 / 12.0)));
            self.h.step();
        }
        self.maus(b, false);
        self.schritte(30);
    }

    fn rechtsklick(&mut self, p: Pos2) {
        self.h.event(Event::PointerMoved(p));
        for an in [true, false] {
            self.h.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: an, modifiers: Modifiers::NONE });
            self.h.step();
        }
        self.schritte(12);
    }

    fn mausrad(&mut self, p: Pos2, rasten: f32) {
        self.h.event(Event::PointerMoved(p));
        self.h.step();
        self.h.event(Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, rasten), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE });
        self.schritte(4);
    }

    fn taste(&mut self, key: Key, mods: Modifiers) {
        for an in [true, false] {
            self.h.event(Event::Key { key, physical_key: None, pressed: an, repeat: false, modifiers: mods });
            self.h.step();
        }
        self.schritte(4);
    }

    fn text(&mut self, t: &str) {
        self.h.event(Event::Text(t.to_string()));
        self.schritte(2);
    }

    /// Taste, die ein Textfeld bekommt (ohne die Pause danach).
    fn taste_roh(&mut self, key: Key) {
        for an in [true, false] {
            self.h.event(Event::Key { key, physical_key: None, pressed: an, repeat: false, modifiers: Modifiers::NONE });
            self.h.step();
        }
    }

    fn rect(&mut self, name: &str) -> Rect {
        self.h.step();
        self.h.query_all_by_label(name).last().map(|n| n.rect()).unwrap_or_else(|| panic!("„{name}“ fehlt"))
    }

    fn gibt_es(&mut self, name: &str) -> bool {
        self.h.step();
        self.h.query_all_by_label(name).next().is_some()
    }

    fn klick_auf(&mut self, name: &str) {
        let p = self.rect(name).center();
        self.klick(p);
    }

    fn spur(&mut self, art: &str) {
        self.klick_auf("Spur hinzufügen");
        self.klick_auf(art);
    }

    fn projekt(&self) -> &Projekt {
        self.h.state().projekt()
    }

    /// Das einzige Gerät der ersten Spur.
    fn geraet(&self) -> &Plugin {
        &self.projekt().spuren[0].kanal.geraete[0]
    }

    fn eq(&self) -> &EqEinstellung {
        match &self.geraet().eigen {
            Some(EigenGeraet::KanalEq(e)) => e,
            andere => panic!("kein Kanal-EQ: {andere:?}"),
        }
    }

    /// Eigenes Gerät über „+“ in der Geräte-Kette einfügen (Plugin-Menü, Gruppe „OSYNTH“).
    fn einfuegen(&mut self, name: &str) {
        self.klick_auf("Geräte");
        self.klick_auf("Gerät hinzufügen");
        assert!(self.gibt_es("OSYNTH"), "Gruppe „OSYNTH“ fehlt im Plugin-Menü");
        self.klick_auf(name);
    }

    /// Mitte des Kopfs des einzigen Geräts in der Kette (links vom „+“).
    fn geraetekopf(&mut self) -> Pos2 {
        let plus = self.rect("Gerät hinzufügen");
        let breite = eigen::kurz_breite(self.geraet()).expect("eigenes Gerät");
        pos2(plus.left() - 6.0 - breite / 2.0, plus.top() + 15.0)
    }
}

#[test]
fn kanal_eq_im_fenster_bedienen() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = app(tmp.path());
    p.spur("Audiospur");
    p.einfuegen("Kanal-EQ");
    assert_eq!(p.geraet().eigen_art(), Some(EigenArt::KanalEq), "Einfügen legt das Gerät mit Einstellungen an");
    assert_eq!((p.geraet().format, p.geraet().hersteller.as_str()), (PluginFormat::Eigen, "OSYNTH"));
    let id = p.geraet().id.clone();
    assert!(p.eq().baender.is_empty());
    // Kurzfassung in der Kette statt der Makroregler
    assert!(p.gibt_es("Kanal-EQ Kurve"));

    // Doppelklick auf den Gerätekopf öffnet das große Fenster
    assert!(!eigen::ist_offen(&p.h.ctx, &id));
    let kopf = p.geraetekopf();
    p.doppelklick(kopf);
    assert!(eigen::ist_offen(&p.h.ctx, &id), "Doppelklick auf den Gerätekopf öffnet das Fenster nicht");
    let display = p.rect("Kanal-EQ Display");
    assert!(display.width() > 800.0 && display.height() > 400.0, "Display zu klein: {display:?}");
    let a = eigen::eq::achsen_gross(display, 12.0);

    // 1. Doppelklick auf eine freie Stelle: Glocke bei 1 kHz, +6 dB
    p.doppelklick(pos2(a.x_von(1000.0), a.y_von(6.0)));
    assert_eq!(p.eq().baender.len(), 1, "Doppelklick im Display legt kein Band an");
    let b = p.eq().baender[0].clone();
    assert_eq!((b.platz, b.typ, b.q), (0, EqTyp::Glocke, 1.0));
    assert!((b.frequenz - 1000.0).abs() <= 10.0, "Frequenz {}", b.frequenz);
    assert!((b.gain_db - 6.0).abs() <= 0.1, "Gain {}", b.gain_db);
    assert_eq!(eigen::eq::gewaehlt(&p.h.ctx, &id), Some(0), "das neue Band ist gewählt");
    assert!(p.gibt_es("Band 1 Frequenz"), "Band-Bedienfeld fehlt");

    // 2. Punkt ziehen: Frequenz und Gain folgen der Maus
    let punkt = p.rect("Band 1").center();
    assert!((punkt - pos2(a.x_von(b.frequenz), a.y_von(b.gain_db))).length() < 1.5, "Punkt liegt nicht bei seinen Werten");
    p.ziehen(punkt, pos2(a.x_von(2000.0), a.y_von(-3.0)));
    let b = p.eq().baender[0].clone();
    assert!((b.frequenz - 2000.0).abs() <= 20.0, "Frequenz nach dem Ziehen {}", b.frequenz);
    assert!((b.gain_db + 3.0).abs() <= 0.11, "Gain nach dem Ziehen {}", b.gain_db);

    // 3. Mausrad über dem Punkt: Q
    let punkt = p.rect("Band 1").center();
    p.mausrad(punkt, 1.0);
    let q = p.eq().baender[0].q;
    assert!((q - 2f64.powf(0.125)).abs() < 0.006, "Q nach einer Raste {q}");
    p.schritte(30);

    // 4. Strg+Z nimmt Schritt für Schritt zurück: Q, dann das Ziehen (ein Schritt)
    p.taste(Key::Z, STRG);
    assert_eq!(p.eq().baender[0].q, 1.0, "Strg+Z nimmt das Mausrad nicht zurück");
    assert!((p.eq().baender[0].frequenz - 2000.0).abs() <= 20.0);
    p.taste(Key::Z, STRG);
    let z = p.eq().baender[0].clone();
    assert!((z.frequenz - 1000.0).abs() <= 10.0 && (z.gain_db - 6.0).abs() <= 0.1, "Strg+Z nimmt das Ziehen nicht in einem Schritt zurück: {} Hz, {} dB", z.frequenz, z.gain_db);
    // Strg+Umschalt+Z stellt das Ziehen wieder her
    p.taste(Key::Z, STRG_UMSCHALT);
    assert!((p.eq().baender[0].frequenz - 2000.0).abs() <= 20.0, "Wiederholen stellt das Ziehen nicht wieder her");

    // Doppelklick auf den Punkt: Wert eintippen (Frequenz, mit Tab weiter zum Gain)
    let punkt = p.rect("Band 1").center();
    p.doppelklick(punkt);
    p.text("250");
    p.taste_roh(Key::Tab);
    p.text("−4,5");
    p.taste_roh(Key::Enter);
    p.schritte(4);
    let b = p.eq().baender[0].clone();
    assert_eq!((b.frequenz, b.gain_db), (250.0, -4.5), "Werteingabe nach Doppelklick auf den Punkt");
    // Doppelklick auf den Regler im Bedienfeld: Q eintippen. (Bis OSY-59 stand neben dem Regler
    // ein Zahlenfeld „Band 1 Q: 1,00“; im Aussehen des Vorbilds trägt der Regler keine Zahl, der
    // Doppelklick auf ihn öffnet die Eingabe, zurückgesetzt wird mit Strg-Klick.)
    let feld = p.rect("Band 1 Q").center();
    p.doppelklick(feld);
    p.text("2,5");
    p.taste_roh(Key::Enter);
    p.schritte(4);
    // Q wird gezählt wie im Vorbild (Vorgabe der Programmeinstellung, OSY-83): getippt 2,5,
    // innen 2,5 / √2
    let q = p.eq().baender[0].q;
    assert!((q - 2.5 / std::f64::consts::SQRT_2).abs() < 1e-9, "Q nach der Eingabe {q}");

    // 5. Hochpass ganz links, per Doppelklick; sein Punkt liegt auf der 0-dB-Linie
    p.doppelklick(pos2(a.x_von(15.0), a.y_von(-6.0)));
    assert_eq!(p.eq().baender.len(), 2);
    let hp = p.eq().band(1).unwrap().clone();
    assert_eq!((hp.typ, hp.gain_db), (EqTyp::Hochpass, 0.0));
    let hp_punkt = p.rect("Band 2").center();
    assert!((hp_punkt.y - a.y_von(0.0)).abs() < 1.5);
    // Mausrad beim Hochpass: Flanke eine Stufe steiler
    p.mausrad(hp_punkt, 1.0);
    assert_eq!(p.eq().band(1).unwrap().flanke, 18);

    // 6. Entf löscht das gewählte Band, und nur das (die Spur bleibt)
    p.klick_auf("Band 1");
    assert_eq!(eigen::eq::gewaehlt(&p.h.ctx, &id), Some(0));
    p.taste(Key::Delete, Modifiers::NONE);
    assert_eq!(p.eq().baender.iter().map(|b| b.platz).collect::<Vec<_>>(), [1], "Entf löscht das gewählte Band nicht");
    assert_eq!(p.projekt().spuren.len(), 1, "Entf im Geräte-Fenster darf im Hauptfenster nichts löschen");
    // Der Platz bleibt frei: Band 2 heißt weiter Band 2 (Automation zeigt auf dasselbe Band)
    assert!(p.gibt_es("Band 2") && !p.gibt_es("Band 1"));
    p.schritte(30);
    p.taste(Key::Z, STRG);
    assert_eq!(p.eq().baender.len(), 2, "Strg+Z holt das gelöschte Band nicht zurück");

    // 7. Esc schließt das Fenster
    p.taste(Key::Escape, Modifiers::NONE);
    assert!(!eigen::ist_offen(&p.h.ctx, &id), "Esc schließt das Fenster nicht");
    assert!(!p.gibt_es("Kanal-EQ Display"));
}

#[test]
fn eq_uebersteht_sichern_und_neu_oeffnen() {
    let tmp = tempfile::tempdir().unwrap();
    let vorher;
    {
        let mut p = app(tmp.path());
        p.spur("Audiospur");
        p.einfuegen("Kanal-EQ");
        let id = p.geraet().id.clone();
        let kopf = p.geraetekopf();
        p.doppelklick(kopf);
        let a = eigen::eq::achsen_gross(p.rect("Kanal-EQ Display"), 12.0);
        // drei Bänder über die Oberfläche: Glocke, Höhen-Shelf, Hochpass
        p.doppelklick(pos2(a.x_von(400.0), a.y_von(-4.0)));
        p.doppelklick(pos2(a.x_von(14_000.0), a.y_von(3.0)));
        p.doppelklick(pos2(a.x_von(14.0), a.y_von(0.0)));
        assert_eq!(p.eq().baender.iter().map(|b| b.typ).collect::<Vec<_>>(), [EqTyp::Glocke, EqTyp::HoehenRegal, EqTyp::Hochpass]);
        // die Glocke dynamisch machen und den Anzeigebereich umstellen. (Bis OSY-59 gab es im
        // Bedienfeld einen Schalter „Dynamik“; im Aussehen des Vorbilds macht das Rechtsklick-Menü
        // am Punkt oder das Ziehen am Ring um GAIN das Band dynamisch, und Attack und Release
        // stehen im aufgeklappten Dynamikteil.)
        p.klick_auf("Band 1");
        let punkt = p.rect("Band 1").center();
        p.rechtsklick(punkt);
        p.klick_auf("Dynamisch machen");
        assert!(p.eq().band(0).unwrap().dynamisch(), "„Dynamisch machen“ macht das Band nicht dynamisch");
        assert!(p.gibt_es("Band 1 Dynamik"), "Ring für den Dynamik-Bereich fehlt");
        assert!(!p.gibt_es("Band 1 Dynamik Attack"), "der Dynamikteil ist zugeklappt, solange alles automatisch ist");
        p.klick_auf("Dynamik aufklappen");
        // (seit Paket Q2 bekommt ein Band, das dynamisch wird, den Modus „Band“: Attack und
        // Release stehen dort in Prozent und heißen „Dynamik Attack“ und „Dynamik Release“)
        assert!(p.gibt_es("Band 1 Dynamik Attack") && p.gibt_es("Band 1 Dynamik Release") && p.gibt_es("Band 1 Schwelle"), "Dynamik-Regler fehlen");
        assert_eq!(p.eq().band(0).unwrap().dyn_modus, DynModus::Band);
        p.klick_auf("Anzeigebereich: ±12 dB");
        p.klick_auf("±30 dB");
        assert_eq!(p.eq().bereich_db, 30.0);
        vorher = p.geraet().clone();
        assert!(eigen::ist_offen(&p.h.ctx, &id));
        // Strg+S: Version anlegen
        p.taste(Key::S, STRG);
        let t = std::time::Instant::now();
        while p.h.state().sitzung().ungespeichert() {
            assert!(t.elapsed() < std::time::Duration::from_secs(20), "Sichern wird nicht fertig");
            p.schritte(3);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    // Sitzung neu öffnen wie beim Programmstart
    let s = osynth::sitzung::Sitzung::oeffnen(&tmp.path().join("Projekt")).expect("Projekt öffnen");
    let g = &s.projekt.spuren[0].kanal.geraete[0];
    assert_eq!(g.eigen, vorher.eigen, "der EQ ist nach dem Neu-Öffnen nicht derselbe");
    assert_eq!((g.format, g.name.as_str(), g.id.as_str()), (PluginFormat::Eigen, "Kanal-EQ", vorher.id.as_str()));
    drop(s);
    // und die App zeigt ihn wieder: Kurve im Mixer, Fenster mit den drei Bändern
    let mut p = app(tmp.path());
    assert_eq!(p.geraet().eigen, vorher.eigen);
    assert!(p.gibt_es("Kanal-EQ öffnen"), "Mixer zeigt die EQ-Vorschau nicht");
    let feld = p.rect("Kanal-EQ öffnen").center();
    p.doppelklick(feld);
    assert!(eigen::ist_offen(&p.h.ctx, &vorher.id));
    for n in ["Band 1", "Band 2", "Band 3"] {
        assert!(p.gibt_es(n), "{n} fehlt nach dem Neu-Öffnen");
    }
}

#[test]
fn mixer_eq_feld_und_insert() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = app(tmp.path());
    p.spur("Audiospur");
    assert!(p.projekt().spuren[0].kanal.geraete.is_empty());
    // leeres Feld „EQ“ im Kanalzug der Spur (das erste; der Master hat auch eins)
    p.h.step();
    let feld = p.h.query_all_by_label("Kanal-EQ einfügen").next().expect("EQ-Feld im Kanalzug").rect();
    p.klick(feld.center());
    assert_eq!(p.geraet().eigen_art(), Some(EigenArt::KanalEq), "Klick auf das leere EQ-Feld fügt keinen Kanal-EQ ein");
    assert_eq!(p.projekt().spuren[0].kanal.geraete.len(), 1);
    assert!(p.projekt().master.geraete.is_empty());
    let id = p.geraet().id.clone();
    // OSY-118: Beim Einfügen kommt der Geräte-Reiter nach vorn, es öffnet sich kein Fenster
    assert!(p.gibt_es("Kanal-EQ Kurve"), "Geräte-Reiter sollte nach dem Einfügen sichtbar sein");
    assert!(!eigen::ist_offen(&p.h.ctx, &id), "Beim Einfügen darf kein schwebendes Fenster aufgehen");
    p.klick_auf("Mixer");
    // Das Feld zeigt jetzt die Kurve; ein einzelner Klick fügt nichts mehr ein und öffnet nichts
    let feld = p.rect("Kanal-EQ öffnen");
    p.klick(feld.center());
    assert_eq!(p.projekt().spuren[0].kanal.geraete.len(), 1);
    assert!(!eigen::ist_offen(&p.h.ctx, &id));
    // Doppelklick öffnet das Fenster
    p.doppelklick(feld.center());
    assert!(eigen::ist_offen(&p.h.ctx, &id), "Doppelklick auf die EQ-Vorschau öffnet das Fenster nicht");
    p.klick_auf("Fenster schließen");
    assert!(!eigen::ist_offen(&p.h.ctx, &id));
    // Insert darunter: Schon ein Klick öffnet, wie bei fremden Plugins (Stevens Antwort vom
    // 1.12., ge-06; vorher erst der Doppelklick). Ein Doppelklick lässt es offen.
    let insert = pos2(feld.center().x + 10.0, feld.bottom() + 5.0 + 9.5);
    p.klick(insert);
    assert!(eigen::ist_offen(&p.h.ctx, &id), "einfacher Klick auf den Insert öffnet das Fenster nicht");
    p.klick_auf("Fenster schließen");
    assert!(!eigen::ist_offen(&p.h.ctx, &id));
    p.doppelklick(insert);
    assert!(eigen::ist_offen(&p.h.ctx, &id), "Doppelklick auf den Insert öffnet das Fenster nicht");
    // Im Fenster: Umgehen im Kopf wirkt auf das Gerät
    assert!(!p.geraet().umgangen);
    p.klick_auf("Umgehen");
    assert!(p.geraet().umgangen);
    // Strg+Z holt den Schalter zurück, noch einmal entfernt den EQ: Das Fenster schließt sich
    p.taste(Key::Z, STRG);
    assert!(!p.geraet().umgangen);
    p.taste(Key::Z, STRG);
    assert!(p.projekt().spuren[0].kanal.geraete.is_empty());
    p.schritte(3);
    assert!(!eigen::ist_offen(&p.h.ctx, &id), "das Fenster bleibt offen, obwohl es das Gerät nicht mehr gibt");
}

#[test]
fn kompressor_einfuegen_und_oeffnen() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = app(tmp.path());
    p.spur("Audiospur");
    p.einfuegen("Kompressor");
    assert_eq!(p.geraet().eigen_art(), Some(EigenArt::Kompressor));
    let id = p.geraet().id.clone();
    let kopf = p.geraetekopf();
    p.doppelklick(kopf);
    assert!(eigen::ist_offen(&p.h.ctx, &id), "Doppelklick auf den Gerätekopf öffnet den Kompressor nicht");
    // Kopf des Fensters: Sidechain-Feld wie in der Geräte-Kette, Schließen-Knopf
    assert!(p.gibt_es("Fenster schließen"));
    p.h.step();
    assert!(p.h.query_all_by_label("Sidechain").count() >= 2, "Sidechain-Feld fehlt in Kette oder Fensterkopf");
    // zweites Gerät, zweites Fenster: beide gleichzeitig offen
    p.h.state_mut().einstellen(|pr, _, _| {
        pr.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    });
    let eq = p.projekt().spuren[0].kanal.geraete[1].id.clone();
    eigen::oeffnen(&p.h.ctx, &eq);
    p.schritte(4);
    assert!(eigen::ist_offen(&p.h.ctx, &id) && eigen::ist_offen(&p.h.ctx, &eq), "zwei Geräte-Fenster gleichzeitig");
    assert!(p.gibt_es("Kanal-EQ Display"));
    // Kompressor aus dem Projekt nehmen: Sein Fenster schließt sich, das des EQ bleibt
    p.h.state_mut().einstellen(|pr, _, _| {
        pr.spuren[0].kanal.geraete.remove(0);
    });
    p.schritte(4);
    assert!(!eigen::ist_offen(&p.h.ctx, &id) && eigen::ist_offen(&p.h.ctx, &eq));
}

#[test]
fn eigene_geraete_aus_der_leiste_ziehen() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = app(tmp.path());
    p.spur("Audiospur");
    // Leiste „Plugins“: Gruppe OSYNTH mit beiden Geräten, auch ohne gefundene Plugins
    p.klick_auf("Plugins");
    p.schritte(10);
    let zeile = p.rect("Kanal-EQ").center();
    assert!(p.gibt_es("Kompressor"));
    // auf den Spurkopf ziehen
    let kopf = p.h.state().arrangement().kopf_lage(0).expect("Spurkopf");
    let ziel = pos2(kopf.min.x + 160.0, kopf.min.y + 14.0);
    p.ziehen(zeile, ziel);
    let g = &p.projekt().spuren[0].kanal.geraete;
    assert_eq!(g.len(), 1, "Ziehen aus der Leiste fügt das Gerät nicht ein");
    assert_eq!(g[0].eigen_art(), Some(EigenArt::KanalEq), "aus der Leiste gezogen fehlen die Einstellungen");
    // ein Schritt: Strg+Z nimmt das Einfügen ganz zurück (kein halbes Gerät ohne Einstellungen)
    p.schritte(30);
    p.taste(Key::Z, STRG);
    assert!(p.projekt().spuren[0].kanal.geraete.is_empty(), "Strg+Z nimmt das Einfügen nicht in einem Schritt zurück");
    // Reiter und Auswahl stimmen danach noch
    p.h.state_mut().einstellen(|_, _, reiter| *reiter = UntenReiter::Mixer);
    p.schritte(3);
    assert!(p.gibt_es("Kanal-EQ einfügen"));
}
