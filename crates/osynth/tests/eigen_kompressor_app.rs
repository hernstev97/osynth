//! Kompressor (OSY-58) durch das echte Programm: echte App, Engine ohne Audio-Gerät (nie
//! hörbar), simulierte Maus und Tastatur. Das Geräte-Fenster ist hier eingebettet
//! (egui_kittest kennt keine eigenen Fenster).
//!
//! * Einfügen über das Plugin-Menü, Fenster per Doppelklick auf den Gerätekopf.
//! * Im Fenster: Schwelle ziehen, Schaltungstyp, Seite „Sidechain“, Filter.
//! * In der Geräte-Kette: Kurzfassung (Ratio ziehen, Schaltung wählen), Strg+Z.
//! * Die Anzeige im Fenster folgt den Werten des Geräts (über die Test-Naht der Fenster).
//! * Sichern und Neu-Öffnen: Alle Werte sind wieder da, im Projekt und in der Oberfläche.
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::eigen::{self, kompressor};
use osynth::theme;
use osynth_geraete::Geteilt;
use osynth_modell::*;
use std::path::Path;
use std::sync::atomic::Ordering;

const STRG: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true };

struct Probe {
    h: Harness<'static, App>,
}

fn app(ordner: &Path) -> Probe {
    let app = App::aufbauen(&egui::Context::default(), None, Start::Vorfuehrung { ordner: ordner.join("Projekt"), mitschnitt: ordner.join("ton.wav") });
    let mut h = Harness::builder()
        // etwas höher als HDMI-A-1: In diesem Branch meldet die Engine eigene Geräte noch als
        // Fehler (Paket E fehlt), die Zeile dazu nimmt der Kurzfassung sonst die Höhe für die Schaltung
        .with_size(vec2(1920.0, 1200.0))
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
        self.schritte(45);
    }

    fn doppelklick(&mut self, p: Pos2) {
        for _ in 0..2 {
            self.maus(p, true);
            self.maus(p, false);
        }
        self.schritte(45);
    }

    /// Regler senkrecht ziehen: erst zur Seite (das Ziehen beginnt), dann genau `dy` Punkte.
    fn regler_ziehen(&mut self, name: &str, dy: f32) {
        let a = self.rect(name).center();
        self.maus(a, true);
        let b = a + vec2(12.0, 0.0);
        self.h.event(Event::PointerMoved(b));
        self.h.step();
        for i in 1..=10 {
            self.h.event(Event::PointerMoved(b + vec2(0.0, dy * i as f32 / 10.0)));
            self.h.step();
        }
        self.maus(b + vec2(0.0, dy), false);
        self.schritte(45);
    }

    fn taste(&mut self, key: Key, mods: Modifiers) {
        for an in [true, false] {
            self.h.event(Event::Key { key, physical_key: None, pressed: an, repeat: false, modifiers: mods });
            self.h.step();
        }
        self.schritte(4);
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

    fn geraet(&self) -> &Plugin {
        &self.h.state().projekt().spuren[0].kanal.geraete[0]
    }

    fn komp(&self) -> &KompEinstellung {
        match &self.geraet().eigen {
            Some(EigenGeraet::Kompressor(k)) => k,
            andere => panic!("kein Kompressor: {andere:?}"),
        }
    }

    /// Audiospur anlegen und den Kompressor über „+“ in der Geräte-Kette einfügen.
    fn kompressor_einfuegen(&mut self) {
        self.klick_auf("Spur hinzufügen");
        self.klick_auf("Audiospur");
        self.klick_auf("Geräte");
        self.klick_auf("Gerät hinzufügen");
        self.klick_auf("Kompressor");
        assert_eq!(self.geraet().eigen_art(), Some(EigenArt::Kompressor));
    }

    /// Mitte des Kopfs des einzigen Geräts in der Kette (links vom „+“).
    fn geraetekopf(&mut self) -> Pos2 {
        let plus = self.rect("Gerät hinzufügen");
        pos2(plus.left() - 6.0 - kompressor::KURZ_BREITE / 2.0, plus.top() + 15.0)
    }

    fn sichern(&mut self) {
        self.taste(Key::S, STRG);
        let t = std::time::Instant::now();
        while self.h.state().sitzung().ungespeichert() {
            assert!(t.elapsed() < std::time::Duration::from_secs(20), "Sichern wird nicht fertig");
            self.schritte(3);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}

fn bereich(id: u32) -> ParamBereich {
    param_bereich(EigenArt::Kompressor, id).unwrap()
}

#[test]
fn kompressor_bedienen_sichern_und_neu_oeffnen() {
    let tmp = tempfile::tempdir().unwrap();
    let d = KompEinstellung::default();
    let vorher;
    {
        let mut p = app(tmp.path());
        p.kompressor_einfuegen();
        assert_eq!(*p.komp(), d, "frisch eingefügt: Werkseinstellungen");
        let id = p.geraet().id.clone();

        // Kurzfassung in der Kette ist da, das große Fenster noch nicht
        assert!(p.gibt_es("Kette Schwelle") && !p.gibt_es("Schwelle"));
        let kopf = p.geraetekopf();
        p.doppelklick(kopf);
        assert!(eigen::ist_offen(&p.h.ctx, &id), "Doppelklick auf den Gerätekopf öffnet das Fenster nicht");
        assert!(p.gibt_es("Schwelle") && p.gibt_es("Anzeige Kurve") && p.gibt_es("Seite Sidechain"));

        // Schwelle im Fenster ziehen: 50 Punkte = ein Viertel des Reglerwegs
        p.regler_ziehen("Schwelle", -50.0);
        let b = bereich(komp_param::SCHWELLE);
        let soll = kompressor::runden(&b, b.wert(b.normiert(d.schwelle_db) + 0.25));
        assert_eq!(p.komp().schwelle_db, soll);
        assert_eq!(soll, -7.5);
        // Strg+Z nimmt das Ziehen als einen Schritt zurück, Strg+Umschalt+Z holt es wieder
        p.taste(Key::Z, STRG);
        assert_eq!(p.komp().schwelle_db, d.schwelle_db, "Strg+Z nimmt das Ziehen nicht zurück");
        p.taste(Key::Z, Modifiers { shift: true, ..STRG });
        assert_eq!(p.komp().schwelle_db, soll);

        // Schaltungstyp, Auto Gain, Limiter, Kurve
        p.klick_auf("FET Vintage");
        p.klick_auf("Auto Gain −12 dB");
        p.klick_auf("Limiter");
        p.klick_auf("Anzeige Kurve");
        // Seite „Sidechain“: Filter an, Bandpass
        p.klick_auf("Seite Sidechain");
        p.klick_auf("Sidechain-Filter");
        p.klick_auf("Filterart Bandpass");
        let k = p.komp();
        assert_eq!((k.typ, k.auto_gain, k.limiter, k.anzeige, k.seite), (KompTyp::VintageFet, AutoGain::Minus12Db, true, KompAnzeige::Kurve, KompSeite::Sidechain));
        assert!(k.sc_filter && k.sc_filter_typ == ScFilterTyp::Bandpass);

        // Kurzfassung in der Kette: Ratio von 2:1 auf 5:1, die Schaltung steht im Auswahlfeld
        p.regler_ziehen("Kette Ratio", -50.0);
        assert_eq!(p.komp().ratio, 5.0);
        assert!(p.gibt_es("Kette Schaltung: FET Vintage"));

        // Anzeige: Das Fenster zeigt, was das Gerät meldet (Zeiger läuft zur Pegelminderung)
        let g = Geteilt::neu(p.geraet().eigen.as_ref().unwrap());
        eigen::anzeige_vorgeben(&p.h.ctx, &id, g.clone());
        for _ in 0..80 {
            g.anzeige.bloecke.fetch_add(1, Ordering::Relaxed);
            g.anzeige.minderung_db.setzen(10.0);
            g.anzeige.ein_spitze[0].anheben(0.5);
            p.h.step();
        }
        let l = kompressor::lauf_stand(&p.h.ctx, &id);
        assert!((l.zeiger.lage - 0.5).abs() < 0.01, "Zeiger folgt der Pegelminderung nicht: {}", l.zeiger.lage);
        assert!((l.ein_max - -6.02).abs() < 0.01, "Eingangs-Meter: {}", l.ein_max);

        vorher = p.geraet().clone();
        p.sichern();
    }

    // Sitzung neu öffnen wie beim Programmstart: dieselben Einstellungen
    let s = osynth::sitzung::Sitzung::oeffnen(&tmp.path().join("Projekt")).expect("Projekt öffnen");
    let g = &s.projekt.spuren[0].kanal.geraete[0];
    assert_eq!(g.eigen, vorher.eigen, "der Kompressor ist nach dem Neu-Öffnen nicht derselbe");
    assert_eq!((g.format, g.name.as_str(), g.id.as_str()), (PluginFormat::Eigen, "Kompressor", vorher.id.as_str()));
    drop(s);

    // und die App zeigt ihn wieder: Kurzfassung in der Kette, Fenster auf der Seite „Sidechain“
    let mut p = app(tmp.path());
    assert_eq!(p.geraet().eigen, vorher.eigen);
    assert_eq!(p.komp().schwelle_db, -7.5);
    // erste Spur wählen, Reiter „Geräte“
    p.h.state_mut().einstellen(|pr, auswahl, _| {
        auswahl.spur = Some(pr.spuren[0].id.clone());
    });
    p.klick_auf("Geräte");
    assert!(p.gibt_es("Kette Schaltung: FET Vintage"), "Kurzfassung zeigt den Typ nicht");
    let kopf = p.geraetekopf();
    p.doppelklick(kopf);
    assert!(eigen::ist_offen(&p.h.ctx, &vorher.id));
    assert!(p.gibt_es("Filterart Bandpass") && !p.gibt_es("Mix"), "Fenster öffnet nicht auf der gesicherten Seite");
    // und es lässt sich weiter bedienen
    p.klick_auf("Seite Ausgang");
    p.regler_ziehen("Mix", 100.0);
    assert_eq!(p.komp().mix, 0.5);
}
