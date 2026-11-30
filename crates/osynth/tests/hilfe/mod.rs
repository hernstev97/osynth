//! Gemeinsame Helfer der Bedientests von Paket S: echte App, Engine ohne Audio-Gerät,
//! simulierte Maus und Tastatur (egui_kittest). Nie hörbar.
#![allow(dead_code)]
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::theme;
use std::time::{Duration, Instant};

pub struct Probe {
    pub h: Harness<'static, App>,
    _tmp: tempfile::TempDir,
}

pub fn app() -> Probe {
    app_mit_schritt(None)
}

/// Wie [`app`], mit eigener Bildlänge in Sekunden. Die Vorgabe der Harness (0,25 s je Bild)
/// ist länger als die Doppelklick-Zeit von egui; Tests mit Doppelklick nehmen 1/60 s.
pub fn app_mit_schritt(dt: Option<f32>) -> Probe {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::aufbauen(
        &egui::Context::default(),
        None,
        Start::Vorfuehrung { ordner: tmp.path().join("Projekt"), mitschnitt: tmp.path().join("ton.wav") },
    );
    let mut bau = Harness::builder().with_size(vec2(1920.0, 1080.0)).with_context_setup(|ctx| theme::einrichten(ctx));
    if let Some(dt) = dt {
        bau = bau.with_step_dt(dt);
    }
    let mut h = bau.build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    for _ in 0..4 {
        h.step();
    }
    Probe { h, _tmp: tmp }
}

impl Probe {
    pub fn schritte(&mut self, n: usize) {
        for _ in 0..n {
            self.h.step();
        }
    }

    pub fn warten(&mut self, s: f64) {
        let ende = Instant::now() + Duration::from_secs_f64(s);
        while Instant::now() < ende {
            self.h.step();
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    pub fn app(&self) -> &App {
        self.h.state()
    }

    pub fn hin(&mut self, p: Pos2) {
        self.h.event(Event::PointerMoved(p));
        self.h.step();
    }

    pub fn druecken(&mut self, p: Pos2, an: bool, mods: Modifiers) {
        self.h.event(Event::PointerMoved(p));
        self.h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: an, modifiers: mods });
        self.h.step();
    }

    pub fn klick(&mut self, p: Pos2) {
        self.klick_mit(p, Modifiers::NONE);
    }

    pub fn klick_mit(&mut self, p: Pos2, mods: Modifiers) {
        self.druecken(p, true, mods);
        self.druecken(p, false, mods);
        self.schritte(2);
    }

    pub fn rechtsklick(&mut self, p: Pos2) {
        self.h.event(Event::PointerMoved(p));
        self.h.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE });
        self.h.step();
        self.h.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
        self.schritte(3);
    }

    /// Ziehen von `a` nach `b` in `n` Schritten, die Maustaste bleibt bis zum Ende gedrückt.
    pub fn ziehen(&mut self, a: Pos2, b: Pos2, n: usize) {
        self.ziehen_ohne_loslassen(a, b, n);
        self.druecken(b, false, Modifiers::NONE);
        self.schritte(2);
    }

    pub fn ziehen_ohne_loslassen(&mut self, a: Pos2, b: Pos2, n: usize) {
        self.druecken(a, true, Modifiers::NONE);
        for i in 1..=n {
            let t = i as f32 / n as f32;
            self.hin(a + (b - a) * t);
        }
    }

    pub fn taste(&mut self, key: Key, mods: Modifiers) {
        for an in [true, false] {
            self.h.event(Event::Key { key, physical_key: None, pressed: an, repeat: false, modifiers: mods });
            self.h.step();
        }
        self.schritte(1);
    }

    /// Wie egui-winit Strg+C/X/V meldet: als eigenes Ereignis, nicht als Taste.
    pub fn ereignis(&mut self, e: Event) {
        self.h.event(e);
        self.schritte(2);
    }

    /// Element per Name (Tooltip/Beschriftung) suchen, Mitte.
    pub fn wo(&mut self, name: &str) -> Pos2 {
        self.h.step();
        self.h.query_all_by_label(name).last().map(|n| n.rect().center()).unwrap_or_else(|| panic!("„{name}“ fehlt"))
    }

    pub fn klick_auf(&mut self, name: &str) {
        let p = self.wo(name);
        self.klick(p);
    }

    /// Neue Spur über „+“ über den Spurköpfen.
    pub fn spur(&mut self, art: &str) {
        self.klick_auf("Spur hinzufügen");
        self.klick_auf(art);
        self.schritte(2);
    }

    /// Mitte einer Spurzeile bei Schlag `schlag` (Bildschirm).
    pub fn in_spur(&self, i: usize, schlag: f64) -> Pos2 {
        let a = self.app().arrangement();
        let r = a.spur_lage(i).expect("Spur sichtbar");
        Pos2::new(a.x_von(schlag), r.center().y)
    }

    /// Mitte des Spurkopfs `i` (freie Fläche links unter dem Namen, nicht auf Knöpfen).
    pub fn kopf(&self, i: usize) -> Pos2 {
        let a = self.app().arrangement();
        let r = a.kopf_lage(i).expect("Spurkopf sichtbar");
        // links neben M/S/R auf Höhe des Namens: Name/Instrument sind kein Bedienelement
        Pos2::new(r.min.x + 160.0, r.min.y + 14.0)
    }

    /// Linksklick-Werkzeug über das Menü in der Werkzeugleiste wählen (OSY-54), z. B. „Stift“.
    pub fn werkzeug(&mut self, name: &str) {
        self.klick_auf("Linksklick-Werkzeug");
        self.klick_auf(name);
        self.schritte(2);
    }

    /// Strg+Klick-Werkzeug über das zweite Menü wählen.
    pub fn strg_werkzeug(&mut self, name: &str) {
        self.klick_auf("Strg+Klick-Werkzeug");
        self.klick_auf(name);
        self.schritte(2);
    }

    /// Mit dem Stift einen MIDI-Clip in Spur `i` bei `schlag` zeichnen, danach Zeiger.
    pub fn midi_clip(&mut self, i: usize, schlag: f64) {
        self.werkzeug("Stift");
        let p = self.in_spur(i, schlag);
        self.klick(p);
        self.werkzeug("Zeiger");
    }

    pub fn spurnamen(&self) -> Vec<String> {
        self.app().projekt().spuren.iter().map(|s| s.name.clone()).collect()
    }

    pub fn clips(&self) -> usize {
        self.app().projekt().spuren.iter().map(|s| s.clips.len()).sum()
    }
}

pub const STRG: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true };

/// Plugin wie aus der Leiste ziehen: Maus drücken (links in der leeren Leiste), Nutzlast
/// setzen wie `dnd_set_drag_payload`, in Schritten nach `ziel`, dort loslassen.
pub fn plugin_info(name: &str, instrument: bool) -> osynth_plugin_host::PluginInfo {
    osynth_plugin_host::PluginInfo {
        name: name.into(),
        hersteller: "Test".into(),
        format: osynth_modell::PluginFormat::Clap,
        pfad: format!("/nicht/vorhanden/{name}.clap"),
        plugin_id: format!("test.{name}"),
        instrument,
        yabridge: false,
    }
}

impl Probe {
    pub fn ziehgut_halten(&mut self, gut: osynth::aktion::Ziehgut, ziel: Pos2) {
        let start = Pos2::new(30.0, 1000.0);
        self.druecken(start, true, Modifiers::NONE);
        egui::DragAndDrop::set_payload(&self.h.ctx, gut);
        for i in 1..=6 {
            let t = i as f32 / 6.0;
            self.hin(start + (ziel - start) * t);
        }
    }

    pub fn ziehgut_ablegen(&mut self, gut: osynth::aktion::Ziehgut, ziel: Pos2) {
        self.ziehgut_halten(gut, ziel);
        self.druecken(ziel, false, Modifiers::NONE);
        self.schritte(3);
    }

    pub fn plugins(&self, spur: usize) -> Vec<String> {
        self.app().projekt().spuren[spur].kanal.geraete.iter().map(|g| g.name.clone()).collect()
    }
}
