//! OSY-51 mit der echten App (egui_kittest, Engine ohne Audio-Gerät, nie hörbar):
//!
//! * Plugin-Parameter ändern, Strg+Q, neu starten: Das Plugin hat den geänderten Wert.
//! * Parameter ändern, Autosicherung läuft, OSYNTH „stürzt ab“ (App ohne Beenden verworfen),
//!   neu starten, „Wiederherstellen“: Das laufende Plugin bekommt den Wert aus der Autosicherung.
//!
//! Der Parameter geht den Weg der Makroregler (`Befehl::PluginParameter`). Neu gestartet wird
//! wie beim Programmstart: Projekt öffnen, Engine mit der Quelle der Sitzung, Plugins laden.
//! Braucht den gebauten `osynth-plugin-worker` und Serum 2 bzw. Dragonfly Room Reverb (CLAP).
use eframe::egui::{self, Event, Key, Modifiers, ViewportCommand, ViewportId, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::theme;
use osynth_engine::{Befehl, PluginZustand};
use osynth_modell::*;
use osynth_plugin_host::PluginInfo;
use std::path::Path;
use std::time::{Duration, Instant};

fn plugin_finden(name: &str, format: PluginFormat) -> Option<PluginInfo> {
    if !osynth_plugin_host::worker::worker_binary().exists() {
        eprintln!("osynth-plugin-worker nicht gebaut, Test übersprungen");
        return None;
    }
    let p = osynth_plugin_host::suchen().into_iter().find(|p| p.name.contains(name) && p.format == format && !p.yabridge);
    if p.is_none() {
        eprintln!("{name} nicht gefunden, Test übersprungen");
    }
    p
}

/// App starten wie beim Programmstart: gibt es `ordner/Projekt`, wird es geöffnet.
fn app(ordner: &Path) -> Harness<'static, App> {
    let app = App::aufbauen(
        &egui::Context::default(),
        None,
        Start::Vorfuehrung { ordner: ordner.join("Projekt"), mitschnitt: ordner.join("ton.wav") },
    );
    let mut h = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    h.step();
    h
}

fn schritte_bis(h: &mut Harness<App>, frist: Duration, was: &str, mut f: impl FnMut(&mut Harness<App>) -> bool) {
    let t = Instant::now();
    loop {
        h.step();
        if f(h) {
            return;
        }
        assert!(t.elapsed() < frist, "{was}: nach {} s nicht erreicht", frist.as_secs());
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn plugin_id(h: &Harness<App>) -> String {
    h.state().projekt().spuren.iter().flat_map(|s| s.kanal.geraete.iter()).next().expect("Plugin im Projekt").id.clone()
}

fn bis_laeuft(h: &mut Harness<App>) {
    let id = plugin_id(h);
    schritte_bis(h, Duration::from_secs(60), "Plugin läuft", |h| h.state().status().plugins.iter().any(|(i, z)| *i == id && *z == PluginZustand::Laeuft));
}

fn wert(h: &Harness<App>, param: u32) -> f64 {
    let id = plugin_id(h);
    h.state().engine().unwrap().plugin_parameter(&id).iter().find(|q| q.id == param).map(|q| q.wert).expect("Parameter")
}

fn bis_wert(h: &mut Harness<App>, param: u32, soll: f64) -> f64 {
    let t = Instant::now();
    loop {
        h.step();
        let ist = wert(h, param);
        if (ist - soll).abs() < 1e-3 || t.elapsed() > Duration::from_secs(10) {
            return ist;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// Plugin auf eine neue Spur legen, warten bis es läuft; liefert (Parameter, Standard, neuer Wert).
fn einrichten(h: &mut Harness<App>, info: &PluginInfo, name: &str) -> (u32, f64, f64) {
    let info = info.clone();
    h.state_mut().einstellen(|p, _, _| {
        let art = if info.instrument { SpurArt::Midi } else { SpurArt::Audio };
        let s = p.spur_hinzufuegen(&info.name, art);
        let g = s.kanal.plugin_hinzufuegen(info.format, &info.pfad, &info.plugin_id, &info.name);
        g.instrument = info.instrument;
    });
    bis_laeuft(h);
    let id = plugin_id(h);
    let q = h.state().engine().unwrap().plugin_parameter(&id).into_iter().find(|q| q.name == name).expect("Parameter");
    let neu = if q.wert < 0.5 { 0.8125 } else { 0.1875 };
    (q.id, q.wert, neu)
}

/// Parameter ändern wie ein Makroregler und warten, bis das Plugin ihn meldet.
fn aendern(h: &mut Harness<App>, param: u32, wert: f64) {
    let id = plugin_id(h);
    h.state().engine().unwrap().befehl(Befehl::PluginParameter { plugin_id: id, param_id: param, wert });
    let ist = bis_wert(h, param, wert);
    assert!((ist - wert).abs() < 1e-3, "Parameter kam nicht an: {ist}");
}

fn taste(h: &mut Harness<App>, key: Key, modifiers: Modifiers) -> bool {
    let mut close = false;
    for gedrueckt in [true, false] {
        h.event(Event::Key { key, physical_key: None, pressed: gedrueckt, repeat: false, modifiers });
        h.step();
        close |= befehle(h).contains(&ViewportCommand::Close);
    }
    close
}

fn befehle(h: &Harness<App>) -> Vec<ViewportCommand> {
    h.output().viewport_output.get(&ViewportId::ROOT).map(|v| v.commands.clone()).unwrap_or_default()
}

fn beenden_und_neu_starten(info: PluginInfo, name: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let mut h = app(tmp.path());
    let (param, standard, neu) = einrichten(&mut h, &info, name);
    aendern(&mut h, param, neu);

    // Strg+Q: Zustände holen, Version „Automatisch beim Beenden“, Fenster zu
    let mut close = taste(&mut h, Key::Q, Modifiers::CTRL);
    schritte_bis(&mut h, Duration::from_secs(10), "Fenster schließt", |h| {
        close |= befehle(h).contains(&ViewportCommand::Close);
        close && h.state().darf_schliessen()
    });
    drop(h);

    // Neustart: Plugin lädt mit dem gesicherten Zustand
    let mut h = app(tmp.path());
    assert!(h.state().sitzung().wiederherstellbar().is_none());
    bis_laeuft(&mut h);
    let ist = bis_wert(&mut h, param, neu);
    eprintln!("{}: „{name}“ {standard:.4} → {neu:.4}, nach Beenden und Neustart {ist:.4}", info.name);
    assert!((ist - neu).abs() < 1e-3, "{}: nach dem Neustart „{name}“ = {ist:.4} statt {neu:.4} (Init {standard:.4})", info.name);
}

fn absturz_und_wiederherstellen(info: PluginInfo, name: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let mut h = app(tmp.path());
    let (param, standard, neu) = einrichten(&mut h, &info, name);
    // Version 1 mit dem Init-Zustand (Strg+S holt ihn)
    assert!(!taste(&mut h, Key::S, Modifiers::CTRL));
    schritte_bis(&mut h, Duration::from_secs(10), "Version 1", |h| h.state().sitzung().versionen().len() == 1 && !h.state().sitzung().ungespeichert());
    let v1 = h.state().projekt().clone();

    // Ändern, ohne zu sichern; die Autosicherung (sonst alle 30 s) holt den Zustand mit
    aendern(&mut h, param, neu);
    h.state_mut().sitzung_mut().autosicherung_faellig_machen();
    schritte_bis(&mut h, Duration::from_secs(10), "Autosicherung mit neuem Plugin-Zustand", |h| {
        let s = h.state().sitzung();
        let platte = s.speicher().arbeitsstand().unwrap();
        platte != v1 && platte.spuren[0].kanal.geraete[0].zustand != v1.spuren[0].kanal.geraete[0].zustand
    });
    assert_eq!(h.state().sitzung().versionen().len(), 1, "Autosicherung legt keine Version an");

    // „Absturz“: App weg, ohne Beenden (kein Sichern, nur die Sperre wird frei)
    drop(h);

    // Neustart: Frage „Ungesicherte Änderungen … wiederherstellen?“ → Wiederherstellen
    let mut h = app(tmp.path());
    assert!(h.state().sitzung().wiederherstellbar().is_some(), "Autosicherung wird angeboten");
    bis_laeuft(&mut h);
    // die Plugins laufen erst mit der letzten Version (Init-Zustand)
    assert!((bis_wert(&mut h, param, standard) - standard).abs() < 1e-3);
    h.step();
    h.get_by_label("Wiederherstellen").click();
    h.step();
    assert!(h.state().sitzung().wiederherstellbar().is_none());
    let ist = bis_wert(&mut h, param, neu);
    eprintln!("{}: „{name}“ nach Absturz und Wiederherstellen {ist:.4} (soll {neu:.4})", info.name);
    assert!((ist - neu).abs() < 1e-3, "{}: nach Wiederherstellen „{name}“ = {ist:.4} statt {neu:.4}", info.name);
}

#[test]
fn serum2_beenden_und_neu_starten() {
    let Some(info) = plugin_finden("Serum 2", PluginFormat::Vst3).filter(|p| p.instrument) else { return };
    beenden_und_neu_starten(info, "Main Vol");
}

#[test]
fn dragonfly_clap_beenden_und_neu_starten() {
    let Some(info) = plugin_finden("Dragonfly Room Reverb", PluginFormat::Clap) else { return };
    beenden_und_neu_starten(info, "Size");
}

#[test]
fn serum2_absturz_autosicherung_wiederherstellen() {
    let Some(info) = plugin_finden("Serum 2", PluginFormat::Vst3).filter(|p| p.instrument) else { return };
    absturz_und_wiederherstellen(info, "Main Vol");
}

#[test]
fn dragonfly_clap_absturz_autosicherung_wiederherstellen() {
    let Some(info) = plugin_finden("Dragonfly Room Reverb", PluginFormat::Clap) else { return };
    absturz_und_wiederherstellen(info, "Size");
}
