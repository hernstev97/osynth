//! Pianoroll im Meilenstein „Arbeitsfluss“ (Paket P): linke Notenkante (OSY-15),
//! Quantisieren mit Stärke, Swing und Enden (OSY-14; af-02: wirkt sofort), Strg+X (OSY-7),
//! Zoom (af-08: zweites Z holt den vorigen Ausschnitt zurück) und Bildlaufleisten (OSY-3). Echte App, Engine ohne Audio-Gerät (nie hörbar); Clip und Noten
//! entstehen über die Oberfläche wie bei Steven.
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::{bearbeiten as b, theme};
use osynth_modell::{ClipInhalt, Note};

struct Pr {
    h: Harness<'static, App>,
    _tmp: tempfile::TempDir,
}

impl Pr {
    fn app(&self) -> &App {
        self.h.state()
    }

    fn schritte(&mut self, n: usize) {
        for _ in 0..n {
            self.h.step();
        }
    }

    fn maus(&mut self, p: Pos2, an: bool, mods: Modifiers) {
        self.h.event(Event::PointerMoved(p));
        self.h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: an, modifiers: mods });
        self.h.step();
    }

    fn klick_mit(&mut self, p: Pos2, mods: Modifiers) {
        self.h.event(Event::ModifiersChanged(mods));
        self.h.event(Event::PointerMoved(p));
        self.h.step();
        self.maus(p, true, mods);
        self.maus(p, false, mods);
        self.h.event(Event::ModifiersChanged(Modifiers::NONE));
        // länger als die Doppelklick-Frist, damit der nächste Klick kein Doppelklick wird
        self.schritte(12);
    }

    fn klick(&mut self, p: Pos2) {
        self.klick_mit(p, Modifiers::NONE);
    }

    fn doppelklick(&mut self, p: Pos2) {
        self.h.event(Event::PointerMoved(p));
        self.schritte(12);
        for _ in 0..2 {
            self.maus(p, true, Modifiers::NONE);
            self.maus(p, false, Modifiers::NONE);
        }
        self.schritte(3);
    }

    fn ziehen_mit(&mut self, von: Pos2, nach: Pos2, mods: Modifiers) {
        self.h.event(Event::ModifiersChanged(mods));
        self.h.event(Event::PointerMoved(von));
        self.h.step();
        self.maus(von, true, mods);
        for i in 1..=8 {
            self.h.event(Event::PointerMoved(von + (nach - von) * (i as f32 / 8.0)));
            self.h.step();
        }
        self.maus(nach, false, mods);
        self.h.event(Event::ModifiersChanged(Modifiers::NONE));
        self.schritte(12);
    }

    fn ziehen(&mut self, von: Pos2, nach: Pos2) {
        self.ziehen_mit(von, nach, Modifiers::NONE);
    }

    fn knopf(&mut self, name: &str) -> Pos2 {
        self.h.step();
        self.h.query_all_by_label(name).last().map(|n| n.rect().center()).unwrap_or_else(|| panic!("{name} fehlt"))
    }

    fn klick_auf(&mut self, name: &str) {
        let p = self.knopf(name);
        self.klick(p);
    }

    fn taste(&mut self, key: Key, mods: Modifiers) {
        for gedrueckt in [true, false] {
            self.h.event(Event::Key { key, physical_key: None, pressed: gedrueckt, repeat: false, modifiers: mods });
            self.h.step();
        }
        self.schritte(2);
    }

    fn clip_id(&self) -> String {
        self.app().pianoroll().clip.clone().expect("Clip im Editor")
    }

    fn noten(&self) -> Vec<Note> {
        match &b::clip(self.app().projekt(), &self.clip_id()).unwrap().inhalt {
            ClipInhalt::Midi(m) => m.noten.clone(),
            _ => panic!("kein MIDI-Clip"),
        }
    }

    /// Bildschirmpunkt in der Pianoroll: `schlag` relativ zum Clip (Clip liegt bei 0).
    fn punkt(&self, ton: u8, schlag: f64) -> Pos2 {
        self.app().pianoroll().punkt(ton, schlag)
    }
}

/// App mit einer MIDI-Spur, einem Clip über 2 Takte (Schlag 0–8), Editor offen und den
/// Noten `(ton, anfang, ende)`, mit dem Stift gezeichnet.
fn strg_alt() -> Modifiers {
    Modifiers { alt: true, ctrl: true, shift: false, mac_cmd: false, command: true }
}

fn roll_rad(pr: &mut Pr, rasten: f32, mods: Modifiers) {
    let mitte = pr.app().pianoroll().gitter().center();
    pr.h.event(Event::PointerMoved(mitte));
    pr.h.step();
    pr.h.event(Event::ModifiersChanged(mods));
    for _ in 0..3 {
        pr.h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, rasten),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: mods,
        });
        pr.h.step();
    }
    pr.schritte(16);
    pr.h.event(Event::ModifiersChanged(Modifiers::NONE));
    pr.schritte(2);
}

fn mit_noten(noten: &[(u8, f64, f64)]) -> Pr {
    mit_noten_raster(noten, false)
}

/// Wie [`mit_noten`]; `frei` = Editor-Raster vorher auf „Aus“ (Noten liegen neben dem Raster).
fn mit_noten_raster(noten: &[(u8, f64, f64)], frei: bool) -> Pr {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::aufbauen(
        &egui::Context::default(),
        None,
        Start::Vorfuehrung { ordner: tmp.path().join("Projekt"), mitschnitt: tmp.path().join("ton.wav") },
    );
    let h = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    let mut pr = Pr { h, _tmp: tmp };
    pr.schritte(4);
    pr.klick_auf("Spur hinzufügen");
    pr.klick_auf("MIDI-Spur");
    pr.klick_auf("Linksklick-Werkzeug");
    pr.klick_auf("Stift");
    let r = pr.app().arrangement().spur_lage(0).expect("Spur");
    let (a, e) = (pr.app().arrangement().x_von(0.05), pr.app().arrangement().x_von(7.95));
    pr.ziehen(pos2(a, r.center().y), pos2(e, r.center().y));
    pr.klick_auf("Linksklick-Werkzeug");
    pr.klick_auf("Zeiger");
    let x = pr.app().arrangement().x_von(3.0);
    pr.doppelklick(pos2(x, r.center().y));
    assert!(pr.app().pianoroll().clip.is_some(), "Editor nicht offen");
    // senkrecht etwas herauszoomen (Strg+Alt+Rad), damit alle Töne der Tests ins Bild passen
    roll_rad(&mut pr, -1.0, strg_alt());
    for &(t, _, _) in noten {
        let y = pr.punkt(t, 0.0).y;
        let g = pr.app().pianoroll().gitter();
        assert!(y > g.min.y + 2.0 && y < g.max.y - 2.0, "Ton {t} nicht im Bild");
    }
    if frei {
        // Einrasten aus (OSY-4: Magnet-Knopf; der letzte ist der der Pianoroll)
        pr.klick_auf("Einrasten (N)");
        assert!(!pr.app().pianoroll().raster.an);
    }
    pr.klick_auf("Stift: Noten zeichnen");
    for &(t, a, e) in noten {
        let (p0, p1) = (pr.punkt(t, a + 0.02), pr.punkt(t, e - 0.02));
        pr.ziehen(p0, p1);
    }
    pr.klick_auf("Zeiger: auswählen, verschieben, Länge am rechten Rand, Alt kopiert, Doppelklick legt Note an");
    assert_eq!(pr.noten().len(), noten.len(), "Noten nicht gezeichnet: {:?}", pr.noten());
    pr
}

fn strg() -> Modifiers {
    Modifiers::COMMAND
}

// ---------------------------------------------------------------------------------------
// OSY-15: linke Kante
// ---------------------------------------------------------------------------------------

#[test]
fn linke_kante_kuerzt_mit_raster_und_mehrfachauswahl() {
    let mut pr = mit_noten(&[(60, 1.0, 3.0), (64, 1.0, 2.0)]);
    let ende0: Vec<f64> = pr.noten().iter().map(|n| n.start + n.laenge).collect();
    // beide wählen (Strg+A), linke Kante der ersten Note um gut einen Schlag nach rechts
    pr.taste(Key::A, strg());
    let mut von = pr.punkt(60, 1.0);
    von.x += 2.0;
    let mut nach = pr.punkt(60, 2.08);
    nach.x += 2.0;
    pr.ziehen(von, nach);
    let n = pr.noten();
    // Raster 1/16: Anfang rastet auf 2,0 ein, Enden bleiben stehen
    assert!((n[0].start - 2.0).abs() < 1e-9, "Anfang {}", n[0].start);
    assert!((n[0].start + n[0].laenge - ende0[0]).abs() < 1e-9, "Ende verschoben");
    // zweite Note relativ mit, bleibt aber mindestens ein Rasterfeld lang
    assert!((n[1].start + n[1].laenge - ende0[1]).abs() < 1e-9);
    assert!((n[1].laenge - 0.25).abs() < 1e-9, "Mindestlänge {}", n[1].laenge);

    // nach links verlängern, Alt+Umschalt = ohne Raster (OSY-54, Stevens Entscheidung 31;
    // vorher Strg, Strg ist jetzt das zweite Werkzeug)
    let mut von = pr.punkt(60, 2.0);
    von.x += 2.0;
    let mut nach = pr.punkt(60, 0.63);
    nach.x += 2.0;
    pr.ziehen_mit(von, nach, Modifiers::ALT | Modifiers::SHIFT);
    let n = pr.noten();
    assert!(n[0].start < 0.7 && n[0].start > 0.55, "frei gezogen: {}", n[0].start);
    assert!((n[0].start + n[0].laenge - ende0[0]).abs() < 1e-9);

    // Rückgängig: wieder 2,0
    pr.taste(Key::Z, strg());
    assert!((pr.noten()[0].start - 2.0).abs() < 1e-9, "Rückgängig: {}", pr.noten()[0].start);

    // Strg allein hebt das Einrasten nicht mehr auf
    pr.ziehen_mit(von, nach, Modifiers::CTRL);
    let a = pr.noten()[0].start;
    assert!((a * 4.0 - (a * 4.0).round()).abs() < 1e-9 && a < 1.0, "mit Strg eingerastet: {a}");
    pr.taste(Key::Z, strg());
}

// ---------------------------------------------------------------------------------------
// OSY-14: Quantisieren mit Stärke, Swing und Enden
// ---------------------------------------------------------------------------------------

/// Stärke bzw. Swing im offenen Feld auf `anteil` der Leiste klicken.
fn leiste_setzen(pr: &mut Pr, name: &str, anteil: f32) {
    let r = pr.h.query_by_label(name).unwrap_or_else(|| panic!("{name} fehlt")).rect();
    pr.klick(pos2(r.min.x + r.width() * anteil, r.center().y));
}

/// Aufklappfeld mit einem Klick daneben schließen (freie Ecke über der Klaviatur; Esc gehört
/// im Editor der Auswahl).
fn feld_schliessen(pr: &mut Pr) {
    let g = pr.app().pianoroll().gitter();
    pr.klick(pos2(g.min.x - 30.0, g.min.y - 12.0));
    assert!(pr.h.query_by_label("Stärke").is_none(), "Feld noch offen");
}

/// `vorher` einmal mit den Werten des Felds quantisiert (Raster 1/8 fest gewählt).
fn soll_aus(vorher: &[Note], ziele: &[usize], q: &osynth::pianoroll::QuantWerte) -> Vec<Note> {
    let mut soll = vorher.to_vec();
    b::noten_quantisieren_mit(&mut soll, ziele, &b::Quantisierung { schritt: 0.5, staerke: q.staerke, swing: q.swing, enden: q.enden });
    soll
}

fn gleich(ist: &[Note], soll: &[Note]) {
    assert_eq!(ist.len(), soll.len());
    for (a, e) in ist.iter().zip(soll) {
        assert!((a.start - e.start).abs() < 1e-9 && (a.laenge - e.laenge).abs() < 1e-9, "{a:?} statt {e:?}");
    }
}

/// af-02 (Stevens Antwort vom 1.12., wie Logic): Jede Änderung im Aufklappfeld wirkt sofort,
/// immer vom Stand beim Öffnen aus; die ganze Sitzung im Feld ist ein Rückgängig-Schritt.
/// „Anwenden“ gibt es nicht mehr. Q quantisiert weiter mit den eingestellten Werten.
#[test]
fn quantisieren_aufklappfeld_wirkt_sofort_und_q_mit_letzten_werten() {
    let mut pr = mit_noten_raster(&[(60, 0.1, 0.6), (62, 0.6, 0.9), (64, 1.04, 1.5)], true);
    let vorher = pr.noten();
    assert!((vorher[0].start - 0.12).abs() < 0.02, "frei gezeichnet: {:?}", vorher[0]);

    // ohne Auswahl: alle Noten (Logic)
    pr.taste(Key::Escape, Modifiers::NONE);
    assert!(pr.app().pianoroll().auswahl.is_empty());
    // Öffnen allein ändert nichts
    pr.klick_auf("Quantisieren einstellen");
    assert!(pr.h.query_by_label("Anwenden").is_none(), "„Anwenden“ gibt es nicht mehr");
    assert_eq!(pr.noten(), vorher, "Öffnen des Felds darf nichts ändern");

    // 1/8 wählen: die Noten sitzen sofort auf dem Achtelraster, das Feld bleibt offen
    pr.klick_auf("1/8");
    assert_eq!(pr.app().pianoroll().quant.raster, Some(osynth::raster::Raster::Achtel));
    gleich(&pr.noten(), &soll_aus(&vorher, &[0, 1, 2], &pr.app().pianoroll().quant));
    assert!((pr.noten()[0].start - 0.0).abs() < 1e-9 && (pr.noten()[2].start - 1.0).abs() < 1e-9, "nicht sofort quantisiert: {:?}", pr.noten());
    assert!(pr.h.query_by_label("Stärke").is_some(), "Feld bleibt offen");

    // Stärke 50 %: vom Ausgang aus, nicht auf die schon quantisierten Noten
    leiste_setzen(&mut pr, "Stärke", 0.5);
    let q = pr.app().pianoroll().quant;
    assert!((q.staerke - 0.5).abs() < 0.011, "Stärke {}", q.staerke);
    gleich(&pr.noten(), &soll_aus(&vorher, &[0, 1, 2], &q));
    assert!((pr.noten()[0].start - vorher[0].start * (1.0 - q.staerke)).abs() < 1e-9, "halb zum Raster: {:?}", pr.noten()[0]);

    // Stärke zurück auf 30 %: die Noten rücken wieder näher an den Ausgang
    leiste_setzen(&mut pr, "Stärke", 0.3);
    let q = pr.app().pianoroll().quant;
    assert!((q.staerke - 0.3).abs() < 0.011, "Stärke {}", q.staerke);
    gleich(&pr.noten(), &soll_aus(&vorher, &[0, 1, 2], &q));
    assert!((pr.noten()[0].start - vorher[0].start * (1.0 - q.staerke)).abs() < 1e-9, "Stärke lässt sich nicht zurücknehmen: {:?}", pr.noten()[0]);

    // Stärke 50 %, Swing etwa zwei Drittel, Enden an: jedes Mal sofort
    leiste_setzen(&mut pr, "Stärke", 0.5);
    leiste_setzen(&mut pr, "Swing", 0.667);
    let q = pr.app().pianoroll().quant;
    assert!((q.swing - 0.67).abs() < 0.011, "Swing {}", q.swing);
    gleich(&pr.noten(), &soll_aus(&vorher, &[0, 1, 2], &q));
    pr.klick_auf("Notenenden");
    let q = pr.app().pianoroll().quant;
    assert!(q.enden);
    let ist = pr.noten();
    gleich(&ist, &soll_aus(&vorher, &[0, 1, 2], &q));
    // zweite Note (0,62) rückt halb zum geswingten Punkt 0,67
    assert!((ist[1].start - (vorher[1].start + (0.67 - vorher[1].start) * 0.5)).abs() < 1e-9);

    // Feld schließen; die ganze Sitzung ist ein Schritt
    feld_schliessen(&mut pr);
    assert_eq!(pr.noten(), ist, "Schließen ändert nichts mehr");
    pr.taste(Key::Z, strg());
    assert_eq!(pr.noten(), vorher, "ein Rückgängig nimmt die ganze Sitzung zurück");
    pr.taste(Key::Z, strg() | Modifiers::SHIFT);
    assert_eq!(pr.noten(), ist, "Wiederholen bringt sie zurück");

    // Rückgängig, dann Q: dieselben Werte
    pr.taste(Key::Z, strg());
    assert_eq!(pr.noten(), vorher);
    pr.taste(Key::Q, Modifiers::NONE);
    assert_eq!(pr.noten(), ist);
}

/// af-02: Mit Auswahl wirkt das Feld nur auf die gewählten Noten (wie Q). Ein neues Öffnen
/// beginnt mit dem Stand von dann, und ein Rückgängig bei offenem Feld stellt den Ausgang her.
#[test]
fn quantisieren_aufklappfeld_nur_auswahl_und_neue_sitzung() {
    let mut pr = mit_noten_raster(&[(60, 0.1, 0.6), (62, 0.6, 0.9), (64, 1.04, 1.5)], true);
    let vorher = pr.noten();
    // mittlere Note wählen
    let p = pr.punkt(62, 0.75);
    pr.klick(p);
    assert_eq!(pr.app().pianoroll().auswahl, vec![1]);
    pr.klick_auf("Quantisieren einstellen");
    pr.klick_auf("1/8");
    let n = pr.noten();
    assert!((n[1].start - 0.5).abs() < 1e-9, "gewählte Note nicht quantisiert: {:?}", n[1]);
    assert_eq!((n[0], n[2]), (vorher[0], vorher[2]), "nicht gewählte Noten bleiben");
    // Rückgängig bei offenem Feld: Ausgang; die nächste Änderung rechnet wieder von dort
    pr.taste(Key::Z, strg());
    assert_eq!(pr.noten(), vorher);
    assert!(pr.h.query_by_label("Stärke").is_some(), "Feld bleibt offen");
    leiste_setzen(&mut pr, "Stärke", 0.5);
    let q = pr.app().pianoroll().quant;
    gleich(&pr.noten(), &soll_aus(&vorher, &[1], &q));
    feld_schliessen(&mut pr);
    let erste = pr.noten();

    // zweite Sitzung: Ausgang ist der Stand von jetzt; Stärke 100 % setzt ganz aufs Raster
    pr.klick_auf("Quantisieren einstellen");
    leiste_setzen(&mut pr, "Stärke", 1.0);
    assert!((pr.noten()[1].start - 0.5).abs() < 1e-9);
    feld_schliessen(&mut pr);
    // zwei Sitzungen sind zwei Schritte
    pr.taste(Key::Z, strg());
    assert_eq!(pr.noten(), erste);
    pr.taste(Key::Z, strg());
    assert_eq!(pr.noten(), vorher);
}

// ---------------------------------------------------------------------------------------
// OSY-7 und OSY-3: Strg+X, Zoom, Bildlaufleisten
// ---------------------------------------------------------------------------------------

#[test]
fn strg_x_schneidet_aus_und_strg_v_fuegt_ein() {
    let mut pr = mit_noten(&[(60, 1.0, 2.0), (64, 2.0, 3.0)]);
    let p = pr.punkt(64, 2.5);
    pr.klick(p);
    assert_eq!(pr.app().pianoroll().auswahl.len(), 1);
    pr.taste(Key::X, strg());
    let n = pr.noten();
    assert_eq!(n.len(), 1, "ausgeschnitten: {n:?}");
    assert_eq!(n[0].tonhoehe, 60);
    assert!(pr.app().pianoroll().auswahl.is_empty());
    // Strg+X ohne Auswahl tut nichts (und schaltet auch nicht den Mixer)
    pr.taste(Key::X, strg());
    assert_eq!(pr.noten().len(), 1);
    // Einfügen am Playhead (Anfang): die Note kommt zurück
    pr.taste(Key::V, strg());
    let n = pr.noten();
    assert_eq!(n.len(), 2);
    assert!(n.iter().any(|x| x.tonhoehe == 64 && x.start.abs() < 1e-9 && (x.laenge - 1.0).abs() < 1e-9), "{n:?}");
    // Rückgängig nimmt das Einfügen, dann das Ausschneiden zurück
    pr.taste(Key::Z, strg());
    pr.taste(Key::Z, strg());
    assert_eq!(pr.noten().len(), 2);
    assert!(pr.noten().iter().any(|x| x.tonhoehe == 64 && (x.start - 2.0).abs() < 1e-9));
}

#[test]
fn zoom_senkrecht_und_auf_auswahl() {
    let mut pr = mit_noten(&[(60, 1.0, 5.0), (67, 5.0, 7.0)]);
    let h0 = pr.app().pianoroll().zeile_h;
    // OSY-123: Strg+↓/↑ zoomt nicht mehr, sondern transponiert gewählte Noten um eine Oktave
    pr.taste(Key::ArrowDown, strg());
    assert_eq!(pr.app().pianoroll().zeile_h, h0, "Strg+↓ darf nicht mehr zoomen");
    assert_eq!(pr.noten().iter().map(|n| n.tonhoehe).collect::<Vec<_>>(), vec![60, 55]);
    pr.taste(Key::ArrowUp, strg());
    assert_eq!(pr.noten().iter().map(|n| n.tonhoehe).collect::<Vec<_>>(), vec![60, 67]);
    // Senkrechter Zoom läuft über Strg+Alt+Rad
    roll_rad(&mut pr, 2.0, strg_alt());
    assert!(pr.app().pianoroll().zeile_h > h0 * 1.1, "Strg+Alt+Rad zoomt senkrecht rein");
    roll_rad(&mut pr, -4.0, strg_alt());
    assert!(pr.app().pianoroll().zeile_h < h0, "Strg+Alt+Rad zoomt senkrecht raus");

    // Z mit Auswahl: die Note C3 (1,0–5,0) füllt fast die ganze Breite
    let p = pr.punkt(60, 1.25);
    pr.klick(p);
    pr.taste(Key::Z, Modifiers::NONE);
    let r = pr.app().pianoroll();
    let g = r.gitter();
    let breite = 4.0 * r.achse.px_pro_schlag;
    assert!(breite > g.width() as f64 * 0.85 && breite < g.width() as f64, "Note {breite} px bei {} px", g.width());
    let links = r.punkt(60, 1.0).x;
    assert!(links > g.min.x && links < g.min.x + g.width() * 0.1, "Note nicht links im Bild");
    let y = r.punkt(60, 1.0).y;
    assert!(y > g.min.y && y < g.max.y, "Note senkrecht nicht im Bild");
    assert_eq!(r.zeile_h, osynth::pianoroll::ZEILE_MAX, "eine Note: größte Zeilenhöhe");

    // Z ohne Auswahl: der ganze Clip (8 Schläge) und beide Noten im Bild
    pr.taste(Key::Escape, Modifiers::NONE);
    pr.taste(Key::Z, Modifiers::NONE);
    let r = pr.app().pianoroll();
    let g = r.gitter();
    let clip_px = 8.0 * r.achse.px_pro_schlag;
    assert!(clip_px > g.width() as f64 * 0.85 && clip_px <= g.width() as f64, "Clip {clip_px} px bei {} px", g.width());
    for t in [60, 67] {
        let y = r.punkt(t, 1.0).y;
        assert!(y > g.min.y && y < g.max.y, "Ton {t} nicht im Bild");
    }
}

/// af-08 (Stevens Antwort vom 1.12., wie Logic): Ein zweites Z holt den Ausschnitt von vor
/// dem ersten Z zurück, waagrecht und senkrecht. Hat sich dazwischen der Ausschnitt oder die
/// Auswahl geändert, zoomt Z wieder hinein.
#[test]
fn zweites_z_holt_den_vorigen_ausschnitt_zurueck() {
    let mut pr = mit_noten(&[(60, 1.0, 5.0), (67, 5.0, 7.0)]);
    let sicht = |pr: &Pr| {
        let r = pr.app().pianoroll();
        (r.achse, r.zeile_h, r.oben)
    };
    let p = pr.punkt(60, 1.25);
    pr.klick(p);
    let vorher = sicht(&pr);
    pr.taste(Key::Z, Modifiers::NONE);
    let gezoomt = sicht(&pr);
    assert_ne!(gezoomt, vorher, "Z zoomt nicht hinein");
    assert_eq!(gezoomt.1, osynth::pianoroll::ZEILE_MAX);
    // zweites Z: genau der Ausschnitt von vorher (Zoom und Bildlauf, beide Richtungen)
    pr.taste(Key::Z, Modifiers::NONE);
    assert_eq!(sicht(&pr), vorher, "zweites Z holt den vorigen Ausschnitt nicht zurück");
    // drittes Z zoomt wieder hinein
    pr.taste(Key::Z, Modifiers::NONE);
    assert_eq!(sicht(&pr), gezoomt);

    // dazwischen gescrollt (Mausrad): Z zoomt neu hinein, statt zurückzuspringen
    let mitte = pr.app().pianoroll().gitter().center();
    pr.h.event(Event::PointerMoved(mitte));
    pr.h.event(Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, -2.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE });
    pr.schritte(30);
    let gescrollt = sicht(&pr);
    assert!(gescrollt.2 < gezoomt.2 - 0.5, "Rad scrollt nicht: {} → {}", gezoomt.2, gescrollt.2);
    pr.taste(Key::Z, Modifiers::NONE);
    assert_eq!(sicht(&pr), gezoomt, "nach dem Scrollen zoomt Z wieder auf die Auswahl");

    // dazwischen die Auswahl geändert: Z zoomt auf die neue Auswahl (hier: den ganzen Clip)
    pr.taste(Key::Escape, Modifiers::NONE);
    assert!(pr.app().pianoroll().auswahl.is_empty());
    pr.taste(Key::Z, Modifiers::NONE);
    let clip = sicht(&pr);
    assert_ne!(clip, vorher, "Z springt trotz geänderter Auswahl zurück");
    let r = pr.app().pianoroll();
    let clip_px = 8.0 * r.achse.px_pro_schlag;
    assert!(clip_px > r.gitter().width() as f64 * 0.85 && clip_px <= r.gitter().width() as f64, "Clip {clip_px} px");
    // und von dort führt ein zweites Z zurück zum Ausschnitt mit der einen Note
    pr.taste(Key::Z, Modifiers::NONE);
    assert_eq!(sicht(&pr), gezoomt);
    // das Arrangement bleibt bei alledem, wie es ist (Z ging an den Editor)
    assert_eq!(pr.noten().len(), 2);
}

/// Sichtbare Bildlaufleisten der Pianoroll (waagrecht, senkrecht). Eine Leiste ist nur als
/// Bedienelement da, solange sie zu sehen ist (af-09); dieselbe Leiste gibt es im Arrangement,
/// deshalb zählen nur die im Editor.
fn leisten(pr: &mut Pr) -> (Option<egui::Rect>, Option<egui::Rect>) {
    pr.h.step();
    let oben = pr.app().pianoroll().gitter().min.y - 0.5;
    let w = pr.h.query_all_by_label("Bildlauf waagrecht").map(|n| n.rect()).find(|r| r.min.y >= oben);
    let s = pr.h.query_all_by_label("Bildlauf senkrecht").map(|n| n.rect()).find(|r| r.min.y >= oben);
    (w, s)
}

/// Wann egui das nächste Bild von sich aus zeichnet (0 = sofort).
fn naechstes_bild(pr: &Pr) -> std::time::Duration {
    pr.h.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay
}

/// Maus in den Randstreifen stellen und warten, bis die Leiste von allein erscheint.
fn rand_anfahren(pr: &mut Pr, p: Pos2) {
    pr.h.event(Event::PointerMoved(p));
    pr.schritte((osynth::widgets::BILDLAUF_RAND_VERZUG * 60.0) as usize + 4);
}

fn rad(pr: &mut Pr, p: Pos2, delta: egui::Vec2) {
    pr.h.event(Event::PointerMoved(p));
    pr.h.event(Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE });
    pr.h.step();
}

#[test]
fn bildlaufleisten_verschieben_den_ausschnitt() {
    let mut pr = mit_noten(&[(60, 1.0, 2.0)]);
    // erst hineinzoomen, damit es etwas zu verschieben gibt
    let p = pr.punkt(60, 1.5);
    pr.klick(p);
    pr.taste(Key::Z, Modifiers::NONE);
    let links0 = pr.app().pianoroll().achse.links;
    let oben0 = pr.app().pianoroll().oben;

    // die Maus an den unteren Rand des Editors: die waagrechte Leiste erscheint dort
    let (w, s) = pr.app().pianoroll().bildlauf_lage();
    rand_anfahren(&mut pr, pos2(w.max.x - 40.0, w.center().y));
    let sichtbar = leisten(&mut pr).0.expect("waagrechte Leiste");
    assert!((sichtbar.min.y - w.min.y).abs() < 1.0 && (sichtbar.height() - osynth::bildlauf::DICKE).abs() < 1.0, "{sichtbar:?} statt {w:?}");
    // Griff liegt dort, wo der Ausschnitt ist: daran nach rechts ziehen
    let inhalt = (0.0, 8.0 + 2.0 * 4.0);
    let sicht = (links0, pr.app().pianoroll().gitter().width() as f64 / pr.app().pianoroll().achse.px_pro_schlag);
    let (b0, bl) = osynth::bildlauf::bahn(w.width());
    let (gx, gl) = osynth::bildlauf::griff(bl, inhalt, sicht);
    let von = pos2(w.min.x + b0 + gx + gl / 2.0, w.center().y);
    pr.h.event(Event::PointerMoved(von));
    pr.schritte(2);
    pr.ziehen(von, von + vec2(200.0, 0.0));
    let links1 = pr.app().pianoroll().achse.links;
    assert!(links1 > links0 + 0.5, "waagrecht nicht verschoben: {links0} → {links1}");

    // senkrecht: Klick unter den Griff blättert eine Seite weiter, darüber zurück
    rand_anfahren(&mut pr, pos2(s.center().x, s.max.y - 3.0));
    assert!(leisten(&mut pr).1.is_some(), "senkrechte Leiste");
    assert!(s.width() <= osynth::bildlauf::DICKE + 0.5);
    pr.klick(pos2(s.center().x, s.max.y - 3.0));
    let oben1 = pr.app().pianoroll().oben;
    assert!(oben1 < oben0 - 1.0, "senkrecht nicht nach unten geblättert: {oben0} → {oben1}");
    pr.klick(pos2(s.center().x, s.min.y + 3.0));
    assert!(pr.app().pianoroll().oben > oben1, "nicht zurück geblättert");
    // die Noten bleiben dabei unberührt
    assert_eq!(pr.noten().len(), 1);
}

/// af-09 (Stevens Antwort vom 1.12., wie macOS): Die Leisten liegen über der Fläche, nehmen
/// keinen Platz weg und sind nur zu sehen, wenn gescrollt wird oder die Maus am Rand steht.
/// Danach blenden sie aus, ohne dass egui dauernd neu zeichnet.
#[test]
fn bildlaufleisten_liegen_ueber_der_flaeche_und_blenden_aus() {
    use osynth::widgets::{BILDLAUF_BLENDE, BILDLAUF_STEHZEIT};
    let mut pr = mit_noten(&[(60, 1.0, 2.0)]);
    let p = pr.punkt(60, 1.5);
    pr.klick(p);
    pr.taste(Key::Z, Modifiers::NONE);
    // lange genug in Ruhe: keine Leiste
    pr.h.event(Event::PointerMoved(pos2(5.0, 300.0)));
    pr.schritte(120);
    assert_eq!(leisten(&mut pr), (None, None), "ohne Anlass ist keine Leiste zu sehen");
    assert!(naechstes_bild(&pr) >= std::time::Duration::from_millis(100), "in Ruhe zeichnet die Leiste nicht neu: {:?}", naechstes_bild(&pr));

    // kein eigener Streifen mehr: Die Noten reichen bis an den rechten Rand des Editors, die
    // Anschlag-Spur bis an den unteren; die Leisten liegen darüber
    let roll = pr.app().pianoroll();
    let (gitter, (w, s)) = (roll.gitter(), roll.bildlauf_lage());
    let spur = roll.anschlagspur().expect("Anschlag-Spur").rect;
    assert!((s.max.x - gitter.max.x).abs() < 0.5 && s.min.x > gitter.min.x, "senkrechte Leiste liegt nicht über dem Gitter: {s:?} in {gitter:?}");
    assert!(w.min.y < spur.max.y + 6.5 && w.max.y > spur.max.y, "waagrechte Leiste liegt nicht über der Anschlag-Spur: {w:?}, Spur {spur:?}");
    let fenster = pr.h.ctx.content_rect();
    // (Fensterrand und Rahmen des unteren Bereichs: 15 Punkte; vorher kamen 10 für die Leiste dazu)
    assert!(fenster.max.x - gitter.max.x < 16.0, "rechts neben den Noten ist noch ein Streifen frei: {} bis {}", gitter.max.x, fenster.max.x);

    // Mausrad senkrecht: die senkrechte Leiste erscheint sofort, die waagrechte nicht
    let mitte = gitter.center();
    let oben0 = pr.app().pianoroll().oben;
    rad(&mut pr, mitte, vec2(0.0, -2.0));
    let (lw, ls) = leisten(&mut pr);
    assert!(ls.is_some() && lw.is_none(), "nach dem Scrollen: waagrecht {lw:?}, senkrecht {ls:?}");
    // … bleibt, solange der Bildlauf noch nachläuft, und danach etwa eine Sekunde
    let mut oben = pr.app().pianoroll().oben;
    for _ in 0..200 {
        pr.h.step();
        let neu = pr.app().pianoroll().oben;
        if neu == oben {
            break;
        }
        oben = neu;
    }
    assert!(oben < oben0 - 0.5, "Rad scrollt nicht: {oben0} → {oben}");
    let bilder = |s: f64| (s * 60.0).round() as usize;
    pr.schritte(bilder(BILDLAUF_STEHZEIT) - 8);
    assert!(leisten(&mut pr).1.is_some(), "Leiste ist vor Ablauf der Stehzeit weg");
    // während der Blende zeichnet egui sofort neu
    pr.schritte(bilder(BILDLAUF_BLENDE / 2.0) + 8);
    assert!(leisten(&mut pr).1.is_some(), "Leiste blendet nicht weich aus");
    assert_eq!(naechstes_bild(&pr), std::time::Duration::ZERO, "während der Blende muss neu gezeichnet werden");
    // danach ist sie weg, und es wird nicht mehr von ihr aus neu gezeichnet
    pr.schritte(bilder(BILDLAUF_BLENDE) + 8);
    assert_eq!(leisten(&mut pr), (None, None), "Leiste blendet nicht aus");
    assert!(naechstes_bild(&pr) >= std::time::Duration::from_millis(100), "nach der Blende zeichnet die Leiste weiter neu: {:?}", naechstes_bild(&pr));

    // Maus am rechten Rand der Noten: die Leiste erscheint nach kurzem Verzug und bleibt,
    // solange die Maus dort steht
    let am_rand = pos2(s.center().x, s.center().y);
    pr.h.event(Event::PointerMoved(am_rand));
    pr.schritte(3);
    assert!(leisten(&mut pr).1.is_none(), "Leiste blitzt schon beim Überqueren des Rands auf");
    rand_anfahren(&mut pr, am_rand);
    assert!(leisten(&mut pr).1.is_some(), "Leiste erscheint nicht, wenn die Maus am Rand steht");
    pr.schritte(bilder(3.0 * (BILDLAUF_STEHZEIT + BILDLAUF_BLENDE)));
    assert!(leisten(&mut pr).1.is_some(), "Leiste verschwindet unter der Maus");
    // Maus weg: nach Stehzeit und Blende ist sie wieder aus
    pr.h.event(Event::PointerMoved(mitte));
    pr.schritte(bilder(BILDLAUF_STEHZEIT + BILDLAUF_BLENDE) + 8);
    assert_eq!(leisten(&mut pr), (None, None));
}

/// af-09: Unter der ausgeblendeten Leiste bleibt alles bedienbar. Eine Note, die bis an den
/// rechten Rand reicht, lässt sich dort anklicken; erst wenn die Leiste zu sehen ist, gehört
/// der Streifen ihr.
#[test]
fn noten_unter_der_ausgeblendeten_bildlaufleiste_bleiben_bedienbar() {
    let mut pr = mit_noten(&[(60, 1.0, 8.0), (64, 0.0, 0.5)]);
    // auf die kurze Note zoomen: die lange (C3) läuft rechts aus dem Bild
    let p = pr.punkt(64, 0.25);
    pr.klick(p);
    pr.taste(Key::Z, Modifiers::NONE);
    // Strg+Alt+Rad: Zeilen flacher, beide Töne im Bild
    for _ in 0..2 {
        roll_rad(&mut pr, -1.0, strg_alt());
    }
    pr.taste(Key::Escape, Modifiers::NONE);
    pr.h.event(Event::PointerMoved(pos2(5.0, 300.0)));
    pr.schritte(120);
    assert_eq!(leisten(&mut pr), (None, None));
    assert!(pr.app().pianoroll().auswahl.is_empty());
    let (_, s) = pr.app().pianoroll().bildlauf_lage();
    let auf_note = pos2(s.center().x, pr.punkt(60, 1.0).y);
    assert!(s.contains(auf_note), "C3 nicht im Bild: {auf_note:?} in {s:?}");

    // Klick im Streifen der Leiste: trifft die Note darunter
    pr.klick(auf_note);
    assert_eq!(pr.app().pianoroll().auswahl, vec![0], "Klick am rechten Rand erreicht die Note nicht");
    // solange dort am Inhalt gearbeitet wird, drängt sich die Leiste nicht dazwischen
    pr.schritte(60);
    assert_eq!(leisten(&mut pr), (None, None), "Leiste erscheint über der Note, die gerade bedient wird");
    let oben = pr.app().pianoroll().oben;
    // dasselbe mit Ziehen: die Note wandert einen Halbton nach oben, der Ausschnitt bleibt
    pr.ziehen(auf_note, auf_note - vec2(0.0, pr.app().pianoroll().zeile_h));
    assert_eq!(pr.noten()[0].tonhoehe, 61, "Ziehen am rechten Rand erreicht die Note nicht");
    assert_eq!(pr.app().pianoroll().oben, oben);
    pr.taste(Key::Z, strg());

    // Maus aus dem Streifen und wieder hinein: jetzt erscheint die Leiste, und der Klick
    // an derselben Stelle gehört ihr (blättert), nicht mehr der Note
    pr.taste(Key::Escape, Modifiers::NONE);
    pr.h.event(Event::PointerMoved(pos2(s.min.x - 80.0, auf_note.y)));
    pr.schritte(4);
    rand_anfahren(&mut pr, pos2(s.center().x, s.max.y - 4.0));
    assert!(leisten(&mut pr).1.is_some(), "Leiste erscheint nicht");
    pr.klick(pos2(s.center().x, s.max.y - 4.0));
    assert!(pr.app().pianoroll().oben < oben - 1.0, "Klick in die Bahn blättert nicht");
    assert!(pr.app().pianoroll().auswahl.is_empty(), "Klick auf die sichtbare Leiste wählt eine Note");
    assert_eq!(pr.noten()[0].tonhoehe, 60);
}

// ---------------------------------------------------------------------------------------
// OSY-13: Anschlag-Spur (Stevens Entscheidung D: Bereich unter den Noten, Knopf
// „Anschlag“, Balken in Notenbreite, Höhe am Trenner, Stift zeichnet eine Linie)
// ---------------------------------------------------------------------------------------

fn anschlaege(pr: &Pr) -> Vec<u8> {
    pr.noten().iter().map(|n| n.anschlag).collect()
}

#[test]
fn anschlag_spur_ein_aus_und_trenner() {
    let mut pr = mit_noten(&[(60, 0.0, 1.0)]);
    let sp = pr.app().pianoroll().anschlagspur().expect("Spur ist standardmäßig an");
    assert!(sp.rect.min.y > pr.app().pianoroll().gitter().max.y, "Spur liegt unter den Noten");
    let g0 = pr.app().pianoroll().gitter().height();
    // Trenner 40 Punkte nach oben: Spur höher, Notenfläche kleiner
    let h0 = pr.app().pianoroll().anschlag_h;
    let t = pr.knopf("Trenner Anschlag");
    pr.ziehen(t, t - vec2(0.0, 40.0));
    assert!((pr.app().pianoroll().anschlag_h - h0 - 40.0).abs() < 1.0, "Höhe {}", pr.app().pianoroll().anschlag_h);
    assert!(pr.app().pianoroll().gitter().height() < g0 - 30.0);
    // Knopf „Anschlag“ blendet aus und wieder ein
    pr.klick_auf("Anschlag");
    assert!(pr.app().pianoroll().anschlagspur().is_none());
    assert!(pr.app().pianoroll().gitter().height() > g0, "Notenfläche nimmt den Platz");
    pr.klick_auf("Anschlag");
    assert!(pr.app().pianoroll().anschlagspur().is_some());
}

#[test]
fn anschlag_balken_ziehen_relativ_mit_akkord() {
    // Akkord bei 0 (C3, E3), eine Note bei 2; alle mit Anschlag 100 gezeichnet
    let mut pr = mit_noten(&[(60, 0.0, 1.0), (64, 0.0, 1.0), (67, 2.0, 3.0)]);
    assert_eq!(anschlaege(&pr), vec![100, 100, 100]);
    // nur die Note bei 2 wählen und ihren Balken auf etwa 60 ziehen
    let sp = pr.app().pianoroll().anschlagspur().unwrap();
    let n = pr.noten();
    let von = sp.spitze(&n[2]) + vec2(3.0, 0.0);
    pr.ziehen(von, pos2(von.x, sp.y(60)));
    let a = anschlaege(&pr);
    assert!((a[2] as i32 - 60).abs() <= 1, "gezogen: {a:?}");
    assert_eq!(&a[..2], &[100, 100], "nicht gewählte Noten bleiben");
    assert_eq!(pr.app().pianoroll().auswahl, vec![2], "Griff wählt die Note");

    // alle wählen: Ziehen am Akkord ändert alle um denselben Betrag
    pr.taste(Key::A, strg());
    let sp = pr.app().pianoroll().anschlagspur().unwrap();
    let n = pr.noten();
    let von = sp.spitze(&n[0]) + vec2(3.0, 0.0);
    pr.ziehen(von, pos2(von.x, sp.y(120)));
    let b_ = anschlaege(&pr);
    let d = b_[0] as i32 - 100;
    assert!((d - 20).abs() <= 1, "{b_:?}");
    assert_eq!(b_[1] as i32, 100 + d, "Akkordnote relativ mit");
    assert_eq!(b_[2] as i32, a[2] as i32 + d, "andere Note relativ mit");

    // Rückgängig
    pr.taste(Key::Z, strg());
    assert_eq!(anschlaege(&pr), a);
}

#[test]
fn anschlag_linie_mit_dem_stift() {
    let mut pr = mit_noten(&[(60, 0.0, 1.0), (64, 0.0, 1.0), (62, 1.0, 2.0), (65, 2.0, 3.0), (67, 4.0, 5.0)]);
    pr.klick_auf("Stift: Noten zeichnen");
    let sp = pr.app().pianoroll().anschlagspur().unwrap();
    let n = pr.noten();
    // Linie vom Akkord bei 0 (Anschlag 20) bis zur Note bei 2 (Anschlag 120)
    let von = pos2(sp.x(&n[0]) + 2.0, sp.y(20));
    let nach = pos2(sp.x(&n[3]) + 2.0, sp.y(120));
    pr.ziehen(von, nach);
    let a = anschlaege(&pr);
    assert!((a[0] as i32 - 20).abs() <= 1 && a[0] == a[1], "Akkord gleich: {a:?}");
    assert!((a[2] as i32 - 70).abs() <= 2, "Mitte: {a:?}");
    assert!((a[3] as i32 - 120).abs() <= 1, "Ende: {a:?}");
    assert_eq!(a[4], 100, "Note außerhalb der Linie bleibt");
    // es entstehen dabei keine neuen Noten
    assert_eq!(pr.noten().len(), 5);
    // Klick mit dem Stift auf einen Balken setzt ihn
    let sp = pr.app().pianoroll().anschlagspur().unwrap();
    let p = pos2(sp.x(&pr.noten()[4]) + 2.0, sp.y(40));
    pr.klick(p);
    assert!((anschlaege(&pr)[4] as i32 - 40).abs() <= 1, "{:?}", anschlaege(&pr));
}
