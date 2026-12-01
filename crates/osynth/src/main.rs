//! OSYNTH – die DAW. Startet die Oberfläche (egui/wgpu, nur Wayland) und die Engine.
//!
//! Aufruf: `osynth` (letzte Sitzung oder neues Projekt), `osynth --demo [ANSICHT]` (Demo wie
//! Version F; ANSICHT für Screenshots: editor, audio, geraete, export, schutz, versionen,
//! projekt, samples), `osynth --selbsttest [ORDNER] [--plugin NAME]` (Rauchtest ohne Fenster und Ton), `osynth --gross [SPUREN] [CLIPS]` (Leistungsprobe, Standard 30 × 10),
//! `osynth --leistung ORDNER …` (Messlauf der Engine ohne Fenster und Ton, siehe `leistung.rs`).
use eframe::egui;
use osynth::app::{App, Start};

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(i) = args.iter().position(|a| a == "--selbsttest") {
        let ordner = args.get(i + 1).filter(|a| !a.starts_with("--")).map(std::path::PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join(format!("osynth-selbsttest-{}", std::process::id())));
        let plugin = args.iter().position(|a| a == "--plugin").and_then(|j| args.get(j + 1)).map(|x| x.as_str());
        std::process::exit(osynth::selbsttest::ausfuehren(&ordner, plugin));
    }
    if let Some(i) = args.iter().position(|a| a == "--leistung") {
        match osynth::leistung::Auftrag::aus(&args[i + 1..]) {
            Ok(a) => std::process::exit(osynth::leistung::ausfuehren(&a)),
            Err(e) => {
                eprintln!("osynth --leistung: {e}");
                std::process::exit(2);
            }
        }
    }
    let start = if let Some(i) = args.iter().position(|a| a == "--demo") {
        Start::Demo(args.get(i + 1).filter(|a| !a.starts_with("--")).cloned())
    } else if let Some(i) = args.iter().position(|a| a == "--gross") {
        let n = |k: usize, d: usize| args.get(i + k).and_then(|x| x.parse().ok()).unwrap_or(d);
        Start::Gross(n(1, 30), n(2, 10))
    } else {
        Start::Normal
    };
    // Abmelden, Strg+C, Terminal zu: erst sichern, dann beenden (OSY-18)
    if let Err(e) = osynth::beenden::signale_abfangen() {
        eprintln!("osynth: Signale lassen sich nicht abfangen: {e}");
    }
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("OSYNTH")
            .with_app_id("osynth")
            .with_inner_size([1600.0, 1000.0])
            .with_min_inner_size([1100.0, 700.0]),
        ..Default::default()
    };
    eframe::run_native("OSYNTH", opts, Box::new(move |cc| Ok(Box::new(App::neu(cc, start)))))
}
