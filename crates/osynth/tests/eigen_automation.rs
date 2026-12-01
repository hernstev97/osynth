//! Automation (OSY-21) an eigenen Geräten (OSY-29, OSY-58) durch das echte Programm: echte App,
//! Engine ohne Audio-Gerät (nie hörbar), simulierte Maus und Tastatur.
//!
//! * Read: Der Regler im Geräte-Fenster zeigt den Wert der Kurve, das Modell behält seinen
//!   festen Wert (die Oberfläche schreibt den gezeigten Wert nicht zurück).
//! * Touch: Ein bei laufender Wiedergabe gezogener Regler des Kompressors schreibt eine Kurve
//!   für genau diesen Parameter; die Unterspur entsteht von selbst.
//! * Die Parameterliste der Automation kennt die Parameter eigener Geräte mit Namen.
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::eigen::{self, kompressor};
use osynth::theme;
use osynth_modell::*;
use std::path::Path;

struct Probe {
    h: Harness<'static, App>,
}

fn app(ordner: &Path) -> Probe {
    let app = App::aufbauen(&egui::Context::default(), None, Start::Vorfuehrung { ordner: ordner.join("Projekt"), mitschnitt: ordner.join("ton.wav") });
    let mut h = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(theme::einrichten)
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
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

    fn warten(&mut self, s: f64) {
        let ende = std::time::Instant::now() + std::time::Duration::from_secs_f64(s);
        while std::time::Instant::now() < ende {
            self.h.step();
            std::thread::sleep(std::time::Duration::from_millis(15));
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
        self.schritte(45);
    }

    fn doppelklick(&mut self, p: Pos2) {
        for _ in 0..2 {
            self.maus(p, true);
            self.maus(p, false);
        }
        self.schritte(45);
    }

    fn taste(&mut self, key: Key) {
        for an in [true, false] {
            self.h.event(Event::Key { key, physical_key: None, pressed: an, repeat: false, modifiers: Modifiers::NONE });
            self.h.step();
        }
        self.schritte(4);
    }

    fn rect(&mut self, name: &str) -> Rect {
        self.h.step();
        self.h.query_all_by_label(name).last().map(|n| n.rect()).unwrap_or_else(|| panic!("„{name}“ fehlt"))
    }

    fn klick_auf(&mut self, name: &str) {
        let p = self.rect(name).center();
        self.klick(p);
    }

    fn geraet(&self) -> &Plugin {
        &self.h.state().projekt().spuren[0].kanal.geraete[0]
    }

    fn schwelle(&self) -> f64 {
        match &self.geraet().eigen {
            Some(EigenGeraet::Kompressor(k)) => k.schwelle_db,
            andere => panic!("kein Kompressor: {andere:?}"),
        }
    }

    /// Audiospur mit Kompressor, großes Fenster offen. Liefert (Spur-ID, Plugin-ID).
    fn kompressor_mit_fenster(&mut self) -> (String, String) {
        self.klick_auf("Spur hinzufügen");
        self.klick_auf("Audiospur");
        self.klick_auf("Geräte");
        self.klick_auf("Gerät hinzufügen");
        self.klick_auf("Kompressor");
        let plus = self.rect("Gerät hinzufügen");
        self.doppelklick(pos2(plus.left() - 6.0 - kompressor::KURZ_BREITE / 2.0, plus.top() + 15.0));
        let id = self.geraet().id.clone();
        assert!(eigen::ist_offen(&self.h.ctx, &id));
        (self.h.state().projekt().spuren[0].id.clone(), id)
    }
}

fn schwelle_bereich() -> ParamBereich {
    param_bereich(EigenArt::Kompressor, komp_param::SCHWELLE).unwrap()
}

#[test]
fn read_zeigt_die_kurve_und_laesst_das_modell_stehen() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = app(tmp.path());
    let (_, id) = p.kompressor_mit_fenster();
    let b = schwelle_bereich();
    let ziel = AutomationsZiel::Parameter { plugin: id.clone(), param: komp_param::SCHWELLE };
    // konstant −40 dB, der feste Wert steht auf −20 dB
    let z = ziel.clone();
    p.h.state_mut().einstellen(move |pr, _, _| {
        pr.spuren[0].kanal.automation.kurve_oder_neu(&z).punkte = vec![Punkt::neu(0.0, b.normiert(-40.0))];
    });
    p.schritte(6);
    let modell = b.normiert(p.schwelle());
    let gezeigt = eigen::zeigen(&p.h.ctx, &id, komp_param::SCHWELLE, modell);
    assert!((b.wert(gezeigt) + 40.0).abs() < 1e-9, "der Regler zeigt die Kurve: {}", b.wert(gezeigt));
    // viele Bilder mit offenem Fenster: Das Modell bleibt bei −20 dB
    p.schritte(30);
    assert_eq!(p.schwelle(), -20.0, "die Oberfläche schreibt den gezeigten Wert ins Modell zurück");
    // Modus Aus: wieder der feste Wert
    p.h.state_mut().einstellen(|pr, _, _| pr.spuren[0].kanal.automation.modus = AutomationsModus::Aus);
    p.schritte(4);
    assert_eq!(eigen::zeigen(&p.h.ctx, &id, komp_param::SCHWELLE, modell), modell);
    // die Engine nennt die Parameter des Geräts beim Namen (Auswahl „Kompressor › Schwelle“)
    let liste = p.h.state().engine().expect("Engine läuft").plugin_parameter(&id);
    let s = liste.iter().find(|q| q.id == komp_param::SCHWELLE).expect("Schwelle in der Parameterliste");
    assert_eq!(s.name, "Schwelle");
    assert!(s.automatisierbar);
}

#[test]
fn touch_zeichnet_den_gezogenen_regler_auf() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = app(tmp.path());
    let (_, id) = p.kompressor_mit_fenster();
    let b = schwelle_bereich();
    let ziel = AutomationsZiel::Parameter { plugin: id.clone(), param: komp_param::SCHWELLE };
    p.h.state_mut().einstellen(|pr, _, _| pr.spuren[0].kanal.automation.modus = AutomationsModus::Touch);
    p.schritte(3);
    assert!(p.h.state().projekt().spuren[0].kanal.automation.kurven.is_empty());
    p.taste(Key::Space);
    p.warten(0.4);
    assert!(p.h.state().status().spielt);
    // Schwelle langsam um 50 Punkte nach unten ziehen (leiser), halten, loslassen
    let a = p.rect("Schwelle").center();
    p.maus(a, true);
    let start = a + vec2(12.0, 0.0);
    p.h.event(Event::PointerMoved(start));
    p.h.step();
    let p0 = p.h.state().status().position;
    for i in 1..=30 {
        p.h.event(Event::PointerMoved(start + vec2(0.0, 50.0 * i as f32 / 30.0)));
        p.h.step();
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    assert!(p.h.state().automation().schreibt(), "Touch schreibt, solange der Regler gehalten wird");
    p.warten(0.4);
    let unten = p.schwelle();
    assert!(unten < -30.0, "die Schwelle steht jetzt bei {unten} dB");
    let p1 = p.h.state().status().position;
    p.maus(start + vec2(0.0, 50.0), false);
    p.warten(0.4);
    assert!(!p.h.state().automation().schreibt(), "losgelassen: Touch schreibt nicht mehr");
    p.taste(Key::Space);
    p.warten(0.2);
    let k = p.h.state().projekt().spuren[0].kanal.automation.kurve(&ziel).cloned().expect("Kurve für die Schwelle ist entstanden");
    assert!(k.punkte.len() >= 3 && k.punkte.len() <= 16, "{} Punkte: {:?}", k.punkte.len(), k.punkte);
    assert!((b.wert(k.wert_bei((p0 - 0.2).max(0.0)).unwrap()) + 20.0).abs() < 0.01, "vor dem Anfassen −20 dB");
    assert!((b.wert(k.wert_bei(p1 - 0.05).unwrap()) - unten).abs() < 1.5, "während des Haltens der gezogene Wert");
    assert!((b.wert(k.wert_bei(p1 + 2.0).unwrap()) + 20.0).abs() < 0.01, "nach dem Loslassen zurück auf den alten Wert");
}
