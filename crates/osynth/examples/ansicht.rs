//! Bilder einzelner Ansichten ohne Fenster (egui_kittest/wgpu), für Prüfung und Doku.
//!
//! `cargo run --release -p osynth --example ansicht -- <ordner> <breite> <hoehe> <ppp> <szene>`
//! Szenen: `plugin-menue` (Geräte-Reiter, Plugin-Suche offen), `mixer`, `geraete`,
//! `arrangement` (Demo „Nachtfahrt“), `pianoroll-demo` (Demo, Editor mit dem Clip „Bass Drop“),
//! `magnet` (Knopfgruppe `[Magnet | 1/16 ⌄]`, OSY-4: Einrasten an und aus),
//! `pianoroll` (Bassfigur mit Anschlag-Spur), `pianoroll-quantisieren` (dazu das
//! Aufklappfeld „Quantisieren“ offen),
//! `startmarker`; Paket S (Arbeitsfluss): `ablage-spur`, `ablage-neu`, `ablage-mixer`,
//! `umsortieren`, `bildlauf`, `spurmenue`.
//! `clips` (Paket K: Audioclip mit Blenden, Lautstärke und Loop, MIDI-Loop, Editor offen).
//! `flex` (OSY-55: Drum-Loop mit Flex, Transienten und Markern im Editor, Snare verschoben),
//! `flex-ziehen` (dazu wird der Snare-Marker gerade weiter nach rechts gezogen).
//! `bibliothek` (Leiste „Samples“ mit Projekt und Bibliothek, ein Sample klingt),
//! `bibliothek-ziehen` (Sample wird auf den Ordner „Bass“ gezogen), `bibliothek-plugins`
//! (Leiste „Plugins“ mit Plugin-Ordnern). Die Bibliothek-Szenen legen eine Bibliothek mit
//! erzeugten Samples unter `<ordner>/bibliothek-…` an (nie die echte).
//! `eingang-audio`, `eingang-midi`, `eingang-kein-audio` (OSY-17), `einstellungen-audio`,
//! `-midi`, `-kuerzel`, `-allgemein`, `-ausgang`, `-kein-audio` (OSY-16).
//! Mit dem Demo-Projekt „Nachtfahrt“: `mixer-demo` (Mixer im Ausgangszustand, OSY-50),
//! `sidechain-zu` und `sidechain-offen` (OSY-1: Pro-C 3 auf „Bass“ hört auf „Kick“; ohne
//! Pro-C 3 das eigene Test-Plugin; braucht `cargo build --release -p osynth-plugin-worker
//! -p osynth-testplugin`).
//! Werkzeuge (OSY-54): `werkzeugmenue` (Menü des Linksklick-Werkzeugs offen), `werkzeugmenue-t`
//! (T-Menü an der Maus), `marquee` (Marquee-Bereich über drei Spuren), `blende` (Einblende,
//! Überblendung zweier Audioclips, Ausblende), `einstellungen-rechte-maus` (Allgemein, Auswahl
//! „Rechte Maustaste“ offen).
//! Stevens Antworten vom 1.12. zu den Werkzeugen (Zeitachse auf das ganze Projekt gezoomt):
//! `marquee-einfuegen-vorher` (Bereich über drei Spuren kopiert, Startmarker am Ziel),
//! `marquee-einfuegen-nachher` (Strg+V: Ziel geleert, dann eingefügt), `marquee-entf-vorher`
//! und `marquee-entf` (Entf: Inhalt weg, Bereich aufgehoben), `kleben-stumm-vorher` (Keys
//! geteilt, rechtes Stück stumm) und `kleben-stumm-nachher` (geklebt: ein Clip, nicht stumm),
//! `werkzeuge-gemerkt` (Start mit gemerkten Werkzeugen Schere und Stumm; die Einstellungsdatei
//! liegt unter `<ordner>`, nie in ~/.config).
//! Antworten vom 1.12. zu den Blenden: `ueberblendung` (af-58: schief über die Grenze gezogen,
//! liegt mittig), `blende-kurven` (OSY-88: Ein- und Ausblende bauchig und hohl, Überblendung mit
//! gleicher Leistung), `blende-biegen` (das Blende-Werkzeug biegt gerade eine Einblende, der
//! Wert steht in der Blende).
//! MIDI-Regler (OSY-24): `regler-pitchbend` (Punkte und Linien, zwei Punkte gewählt),
//! `regler-modulation` (mit dem Stift gezeichnet), `regler-sustain` (Pedal an/aus als Blöcke),
//! `regler-menue` (Auswahl des Bereichs offen, Regler im Clip zuerst).
//! Step-Sequencer (OSY-26, `ansicht_teile/steps.rs`): `steps`, `steps-anschlag`, `steps-ziehen`,
//! `steps-menue`, `steps-leer`, `steps-drei-regler`, `steps-lang`; Stevens Antworten vom 1.12.:
//! `steps-flaeche-menue`, `steps-ziehen-ersetzen`, `steps-loeschen-gesperrt`, `steps-kopie`.
//! Automation (OSY-21, Demo „Nachtfahrt“): `automation` (Unterspuren unter „Bass“ mit Lautstärke
//! und einem Plugin-Parameter, „Pad“ auf Touch), `automation-parameter` (Menü „+ Parameter“
//! offen), `automation-modus` (Modus-Menü im Spurkopf offen), `automation-mixer` (Mixer mit dem
//! Modusfeld je Kanal), `automation-aus` (dieselbe Demo ohne Unterspuren, A aus),
//! `automation-plus-alternative` (Alternative zur Frage im Bericht: „+ Parameter“ unter jeder
//! Spur), `automation-tempo` (Unterspuren und globale Spur zugleich, mit Taktartwechsel).
//! Tempo und Taktart (OSY-23), mit dem Demo-Projekt: `tempo` (globale Spur eingeblendet, Sprung,
//! Rampe und Taktartwechsel, Maus über einem Punkt), `tempo-menue` (Menü an einem Tempopunkt),
//! `tempo-taktart` (Feld „Taktart ab Takt …“ offen), `tempo-aus` (dasselbe Projekt ohne die
//! globale Spur: Lineal und Raster nach den Wechseln), `tempo-editor` (dazu die Pianoroll: ihr
//! Lineal und Raster über denselben Taktartwechsel).
//! Varispeed (OSY-22), mit dem Demo-Projekt: `varispeed` (an, +6 %, Menü des Felds offen),
//! `varispeed-an` (an, Anzeige Verstimmung, Menü zu), `varispeed-aus`.
//! Drummer (OSY-27, `ansicht_teile/drummer.rs`): `drummer`, `drummer-spielt`, `drummer-trap`,
//! `drummer-aus`, `drummer-ziehen`, `drummer-kitmenue`, `drummer-kopfmenue`, `drummer-zeilenmenue`,
//! `drummer-zwei-fills`, `drummer-grundmuster`.
//! Rundgang (Demo „Nachtfahrt“ mit offenem Editor): `regler-demo` (Pitchbend-Punkte im Clip
//! „Bass Drop“), `raster-demo` (Arrangement und Pianoroll hineingezoomt: Raster B mit Takt-,
//! Schlag- und feinen Linien, Magnet-Knopf).
//! Bildlaufleisten (af-09, liegen über der Fläche und blenden sich aus): `bildlauf-arrangement`
//! (Demo „Nachtfahrt“, gerade gescrollt: beide Leisten zu sehen, die Maus auf der waagerechten),
//! `bildlauf-arrangement-aus` (dieselbe Ansicht kurz danach: Leisten ausgeblendet),
//! `bildlauf-pianoroll` (Bassfigur, gerade gescrollt, die Maus auf der senkrechten Leiste),
//! `bildlauf-pianoroll-aus`.
//! Antworten vom 1.12., Paket Projekt (`ansicht_teile/antworten_projekt.rs`): `projekt-menue-beenden`,
//! `projekt-bus-loeschen`, `projekt-export-varispeed`, `projekt-eingang-fehlt`,
//! `projekt-eingang-fehlt-menue`, `projekt-spur-nach-geraet`.
//! Dialoge und Meldungen (UI-Feinschliff K2, `ansicht_teile/dialoge.rs`): `k2-wiederherstellen`,
//! `k2-kuerzel-konflikt`, `k2-kuerzel-eigen`, `k2-overlay-eigen`, `k2-overlay-suche`,
//! `k2-overlay-leer`, `k2-export-viele-stems`, `k2-einstellungen-maus`; dazu über die Vorschau der
//! Demo `demo-export-laeuft`, `demo-export-fertig`, `demo-export-stems-fertig`,
//! `demo-export-fehler`, `demo-tempo-frage`, `demo-oeffnen-gesperrt`, `demo-oeffnen-fehler`,
//! `demo-meldungen`.
//!
//! UI-Feinschliff, Paket M (`ansicht_teile/mixer_zustaende.rs`, nur der untere Bereich mit
//! ausgedachtem Status): `m-zustaende`, `m-schutz`, `m-wenige`, `m-viele`, `m-ohne-returns`,
//! `m-hover-insert`, `m-menue-name`, `m-menue-ausgang`, `m-menue-insert`, `m-menue-send`,
//! `m-menue-bus-neu`, `m-kette`, `m-kette-menue`, `m-kette-makro`, `m-kette-eingefroren`.
//!
//! Kanal-EQ im Aussehen seines Vorbilds (OSY-59, `ansicht_teile/kanal_eq.rs`): `eq-leer`,
//! `eq-vier`, `eq-band`, `eq-dynamik`, `eq-mehrere`, `eq-punkt`, `eq-analyzer`, `eq-ausgang`,
//! `eq-greifen`, `eq-kollision`, `eq-instanzen`, `eq-klaviatur`, `eq-kanal`, `eq-kontext`,
//! `eq-umgangen`, `eq-vorbild`, `eq-vorbild-band`, `eq-bausteine` (Breite × Höhe ist die
//! Fenstergröße, Vorgabe 1149 × 690); mit der ganzen App `eq-app`, `eq-app-kette`, `eq-app-mixer`.
//!
//! Multiband-Dynamik im Aussehen ihres Vorbilds (OSY-61, `ansicht_teile/multiband.rs`): `mb-leer`,
//! `mb-drei`, `mb-band`, `mb-experte`, `mb-luecke`, `mb-regelung`, `mb-ueber`, `mb-teilen`,
//! `mb-mehrere`, `mb-analyzer`, `mb-ausgang`, `mb-kontext`, `mb-umgangen`, `mb-sechs`,
//! `mb-ohne-platz`, `mb-minimal`, `mb-vorlage`,
//! `mb-vorbild`, `mb-vorbild-band` (Breite × Höhe ist die Fenstergröße, Vorgabe 900 × 584); mit
//! der ganzen App `mb-app`, `mb-app-kette`.
//!
//! Limiter im Aussehen seines Vorbilds (OSY-60, `ansicht_teile/limiter.rs`): `lim-leer`,
//! `lim-lauf`, `lim-erweitert`, `lim-stil`, `lim-ziel`, `lim-ueber`, `lim-integriert`,
//! `lim-art-langsam-bis-voll`, `lim-art-schnell`, `lim-art-langsam`, `lim-art-alles`,
//! `lim-art-aus`, `lim-art-reihe`, `lim-db16`, `lim-db32`, `lim-db48`, `lim-k14`, `lim-massstab`,
//! `lim-differenz`, `lim-einheit`, `lim-dither`, `lim-umgangen`, `lim-klein`, `lim-vorbild`,
//! `lim-vorbild-stark`, `lim-vorbild-ebu` (Breite × Höhe ist die Fenstergröße, Vorgabe
//! 950 × 570); mit der ganzen App `lim-app`, `lim-app-kette`.
//!
//! `demo-<ansicht>` zeigt die Demo wie `osynth --demo <ansicht>` (z. B. `demo-projekt`: Projektmenü
//! offen, `demo-export`: Export-Dialog).
//! Mit `OSYNTH_BILD_DEMO=1` laufen die Szenen `einstellungen-*` und `bibliothek*` über dem
//! Demo-Projekt statt über einem fast leeren Projekt.
//! Ergebnis: `<ordner>/<szene>-<breite>x<hoehe>@<ppp>.png` (physische Pixel).
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::theme;
use std::path::PathBuf;

#[path = "ansicht_teile/steps.rs"]
mod steps_szenen;
#[path = "ansicht_teile/drummer.rs"]
mod drummer_szenen;
#[path = "ansicht_teile/antworten_projekt.rs"]
mod antworten_projekt;
#[path = "ansicht_teile/mixer_zustaende.rs"]
mod mixer_zustaende;
#[path = "ansicht_teile/dialoge.rs"]
mod dialoge;
#[path = "ansicht_teile/kanal_eq.rs"]
mod kanal_eq;
#[path = "ansicht_teile/multiband.rs"]
mod multiband;
#[path = "ansicht_teile/limiter.rs"]
mod limiter;
#[path = "ansicht_teile/bedienung.rs"]
mod bedienung;
#[path = "ansicht_teile/prototyp.rs"]
mod prototyp;
#[path = "ansicht_teile/lfo_workflow.rs"]
mod lfo_workflow;
#[path = "ansicht_teile/reverb_delay.rs"]
mod reverb_delay;
#[path = "ansicht_teile/modulation.rs"]
mod modulation;
#[path = "ansicht_teile/analyse.rs"]
mod analyse_szenen;
#[path = "ansicht_teile/modular.rs"]
mod modular_szenen;
#[path = "ansicht_teile/analog_rack.rs"]
mod analog_rack_szenen;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let aus = PathBuf::from(&a[1]);
    let (b, h, ppp): (f32, f32, f32) = (a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap());
    let szene = a[5].clone();
    std::fs::create_dir_all(&aus).unwrap();
    let projekt = aus.join(format!("projekt-{szene}-{b}x{h}"));
    let _ = std::fs::remove_dir_all(&projekt);
    if szene == "magnet" {
        return magnet(&aus, b, h, ppp);
    }
    // Kanal-EQ im Aussehen des Vorbilds (OSY-59): das Fenster allein
    if kanal_eq::dabei(&szene) && !kanal_eq::app_szene(&szene) {
        return kanal_eq::bild(&aus, b, h, ppp, &szene);
    }
    // Multiband-Dynamik im Aussehen des Vorbilds (OSY-61): das Fenster allein
    if multiband::dabei(&szene) && !multiband::app_szene(&szene) {
        return multiband::bild(&aus, b, h, ppp, &szene);
    }
    // Limiter im Aussehen des Vorbilds (OSY-60): das Fenster allein
    if limiter::dabei(&szene) && !limiter::app_szene(&szene) {
        return limiter::bild(&aus, b, h, ppp, &szene);
    }
    // Paket M (UI-Feinschliff): Zustände von Mixer und Geräte-Kette mit ausgedachtem Status
    if szene.starts_with("m-") {
        return mixer_zustaende::bild(&aus, b, h, ppp, &szene);
    }
    // OSY-118 bis OSY-123: Geräte-Bereich inline, Inspektor und Insert-Menü
    if bedienung::dabei(&szene) {
        return bedienung::bild(&aus, b, h, ppp, &szene);
    }
    // UI Master-Prototyp (Phase 2): Dual-Theme, Dot-Matrix, A-Linie, farbige 1:1-Analog-Module
    if prototyp::dabei(&szene) {
        return prototyp::bild(&aus, b, h, ppp, &szene);
    }
    // Auftrag 0302: L-Faux (Inline + Popout, Dual-Theme), Hide + Reverse, Pianoroll Split/Mute
    if lfo_workflow::dabei(&szene) {
        return lfo_workflow::bild(&aus, b, h, ppp, &szene);
    }
    // Auftrag 0303: Raumhall (OSY-124, Warm-Creme Platte + A-Linie) & Echo (OSY-125)
    if reverb_delay::dabei(&szene) {
        return reverb_delay::bild(&aus, b, h, ppp, &szene);
    }
    // Auftrag 0306: Modulations-FX (OSY-139): Chorus, Flanger & Phaser (Inline + Popout + Presets)
    if modulation::dabei(&szene) {
        return modulation::bild(&aus, b, h, ppp, &szene);
    }
    // Auftrag 0307: OSYNTH Analyse (OSY-111): Modulares Metering & Visualisierung
    if analyse_szenen::dabei(&szene) {
        return analyse_szenen::bild(&aus, b, h, ppp, &szene);
    }
    // Auftrag 0315: OSYNTH Modular (OSY-233, Welle 1): Analoger Eurorack-Synthesizer
    if modular_szenen::dabei(&szene) {
        return modular_szenen::bild(&aus, b, h, ppp, &szene);
    }
    // Auftrag 0310: Analog-Rack Welle 1 (OSYNTH Opto-2A OSY-231 & Passiv-EQ 1A OSY-232)
    if analog_rack_szenen::dabei(&szene) {
        return analog_rack_szenen::bild(&aus, b, h, ppp, &szene);
    }
    // Arrangement und Pianoroll mit der Demo (Engine ohne Audio-Gerät, nie hörbar)
    let bild_demo = std::env::var_os("OSYNTH_BILD_DEMO").is_some() && (szene.starts_with("einstellungen") || szene.starts_with("bibliothek"));
    let demo = bild_demo || kanal_eq::app_szene(&szene) || multiband::app_szene(&szene) || limiter::app_szene(&szene) || dialoge::dabei(&szene) || antworten_projekt::demo(&szene) || szene.starts_with("demo-") || matches!(szene.as_str(), "arrangement" | "pianoroll-demo" | "mixer-demo" | "regler-demo" | "raster-demo" | "bildlauf-arrangement" | "bildlauf-arrangement-aus" | "kuerzel-overlay" | "clip-farben" | "presets-ketten" | "export-stems" | "kanal-werkzeug" | "spur-einfrieren" | "multi-out-mixer") || ["sidechain", "automation", "tempo", "varispeed"].iter().any(|v| szene.starts_with(v));
    let start = match szene.as_str() {
        _ if bild_demo => Start::Demo(None),
        s if kanal_eq::app_szene(s) => Start::Demo(Some(if s == "eq-app-mixer" { "mixer".into() } else { "arrangement".into() })),
        s if multiband::app_szene(s) => Start::Demo(Some("arrangement".into())),
        s if limiter::app_szene(s) => Start::Demo(Some("arrangement".into())),
        s if dialoge::dabei(s) => dialoge::start(s, &projekt, &aus),
        s if antworten_projekt::demo(s) => Start::Demo(None),
        s if s.starts_with("demo-") => Start::Demo(Some(s["demo-".len()..].into())),
        "arrangement" | "mixer-demo" | "bildlauf-arrangement" | "bildlauf-arrangement-aus" | "kuerzel-overlay" | "clip-farben" | "presets-ketten" | "export-stems" | "kanal-werkzeug" | "spur-einfrieren" | "multi-out-mixer" => Start::Demo(None),
        s if s.starts_with("sidechain") || s.starts_with("automation") || (s.starts_with("tempo") && s != "tempo-editor") || s.starts_with("varispeed") => Start::Demo(None),
        "pianoroll-demo" | "tempo-editor" | "regler-demo" | "raster-demo" => Start::Demo(Some("editor".into())),
        _ => Start::Vorfuehrung { ordner: projekt, mitschnitt: aus.join("leer.wav") },
    };
    let bibliothek = szene.starts_with("bibliothek").then(|| bibliothek_anlegen(&aus.join(format!("bibliothek-{szene}-{b}x{h}"))));
    if szene == "werkzeuge-gemerkt" {
        werkzeuge_vorwaehlen(&aus, b, h);
    }
    let app = App::aufbauen(&egui::Context::default(), None, start);
    // `demo-projekt`: Das Namensfeld im Projektmenü hat keinen Namen für Bedienhilfen, die Prüfung
    // von kittest bricht dort ab; für die Demo-Ansichten ist sie deshalb aus.
    let mut hh = Harness::builder()
        .with_size(vec2(b, h))
        .with_pixels_per_point(ppp)
        .with_step_dt(1.0 / 60.0)
        .with_accessibility_check(!szene.starts_with("demo-") && szene != "projekt-menue-beenden")
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .wgpu()
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    for _ in 0..5 {
        hh.step();
    }
    let klick = |hh: &mut Harness<App>, name: &str| {
        hh.step();
        let p = hh.query_all_by_label(name).last().map(|n| n.rect().center()).unwrap_or_else(|| panic!("{name} fehlt"));
        hh.event(Event::PointerMoved(p));
        hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        hh.step();
        hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        for _ in 0..4 {
            hh.step();
        }
    };
    // eine MIDI-Spur, damit Geräte und Mixer etwas zeigen
    if !demo {
        klick(&mut hh, "Spur hinzufügen");
        klick(&mut hh, "MIDI-Spur");
        // Paket S: ein paar Spuren mit Clips, damit Ziehen, Zoom und Bildlauf etwas zeigen
        if ["ablage-spur", "ablage-neu", "ablage-mixer", "umsortieren", "bildlauf", "spurmenue"].contains(&szene.as_str()) {
            spuren_mit_clips(&mut hh, &klick);
        }
    }
    let warten = |hh: &mut Harness<App>, ms: u64| {
        let t = std::time::Instant::now();
        while t.elapsed() < std::time::Duration::from_millis(ms) {
            hh.step();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    };
    if let (Some(bib), false) = (&bibliothek, bild_demo) {
        // zwei Samples im Projekt (wie aus Dolphin auf das Arrangement gezogen)
        let pfade = vec![bib.join("Samples/Loops/Drums 120bpm.wav"), bib.join("Samples/Bass/Sub Bass C.wav")];
        let p = egui::pos2(hh.state().arrangement().x_von(0.0) + 40.0, 300.0);
        hh.state_mut().extern_ablegen(pfade, p);
        warten(&mut hh, 300);
        klick(&mut hh, "Nein"); // Tempo-Frage nach dem ersten Import
    }
    match szene.as_str() {
        "werkzeugmenue" | "werkzeugmenue-t" | "werkzeugmenue-strg-t" | "marquee" | "blende" | "werkzeuge-gemerkt" | "ueberblendung" => werkzeug_szene(&mut hh, &szene, &klick),
        s if kanal_eq::app_szene(s) => kanal_eq::app(&mut hh, s, &klick),
        s if multiband::app_szene(s) => multiband::app(&mut hh, s, &klick),
        s if limiter::app_szene(s) => limiter::app(&mut hh, s, &klick),
        "kuerzel-overlay" => {
            taste(&mut hh, Key::F1, Modifiers::NONE);
            for _ in 0..3 {
                hh.step();
            }
        }
        "clip-farben" => {
            // Mehrere Clips individuell einfärben und Clip-Kontextmenü mit Farbwahl öffnen
            {
                let p = &mut hh.state_mut().sitzung_mut().projekt;
                if let Some(c) = p.spuren.get_mut(0).and_then(|s| s.clips.get_mut(1)) {
                    c.farbe = Some(7); // Türkis auf roter Kick-Spur
                }
                if let Some(c) = p.spuren.get_mut(1).and_then(|s| s.clips.get_mut(0)) {
                    c.farbe = Some(5); // Rosa auf oranger Snare-Spur
                }
                if let Some(c) = p.spuren.get_mut(3).and_then(|s| s.clips.get_mut(0)) {
                    c.farbe = Some(2); // Gelb auf blauer Bass-Spur
                }
            }
            for _ in 0..3 {
                hh.step();
            }
            let r = hh.state().arrangement().spur_lage(0).unwrap();
            let pos = egui::pos2(hh.state().arrangement().x_von(40.0), r.center().y);
            hh.event(Event::PointerMoved(pos));
            hh.event(Event::PointerButton { pos, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
            for _ in 0..3 {
                hh.step();
            }
        }
        "presets-ketten" => {
            // Isolierter Temp-Preset-Ordner mit Beispiel-Presets & -Ketten
            let pdir = aus.join(format!("presets-demo-{b}x{h}"));
            let _ = std::fs::remove_dir_all(&pdir);
            osynth::presets::ordner_vorgeben(Some(pdir));
            let eq_id = {
                let s = &mut hh.state_mut().sitzung_mut().projekt.spuren[0];
                let eq = s.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq);
                if let Some(osynth_modell::EigenGeraet::KanalEq(e)) = &mut eq.eigen {
                    e.ausgang_db = -2.0;
                }
                let eq_clone = eq.clone();
                let eq_id = eq.id.clone();
                let _ = s.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::Kompressor);
                let _ = osynth::presets::geraet_sichern(&eq_clone, "Kick Punch", None);
                let _ = osynth::presets::geraet_sichern(&eq_clone, "Low Cut 30 Hz", None);
                let _ = osynth::presets::kette_sichern("Drum Bus Glue", &s.kanal, |_| None);
                let _ = osynth::presets::kette_sichern("Vocal Strip", &s.kanal, |_| None);
                eq_id
            };
            hh.step();
            let kopf0 = hh.state().arrangement().kopf_lage(0).unwrap().center();
            hh.event(Event::PointerMoved(kopf0));
            hh.event(Event::PointerButton { pos: kopf0, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: kopf0, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            for _ in 0..3 {
                hh.step();
            }
            klick(&mut hh, "Geräte");
            osynth::eigen::oeffnen(&hh.ctx, &eq_id);
            for _ in 0..4 {
                hh.step();
            }
            klick(&mut hh, "Geräte-Ketten");
            for _ in 0..3 {
                hh.step();
            }
        }
        "export-stems" => {
            taste(&mut hh, Key::B, ctrl());
            for _ in 0..3 {
                hh.step();
            }
            klick(&mut hh, "Spuren & Busse");
            klick(&mut hh, "FLAC");
            klick(&mut hh, "Spitze");
            for _ in 0..3 {
                hh.step();
            }
        }
        "kanal-werkzeug" => {
            let (wid, t) = {
                let s = &mut hh.state_mut().sitzung_mut().projekt.spuren[3];
                let w = s.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::Werkzeug);
                if let Some(osynth_modell::EigenGeraet::Werkzeug(e)) = &mut w.eigen {
                    e.gain_db = -1.5;
                    e.breite = 1.25;
                    e.bass_mono = true;
                    e.bass_mono_hz = 130.0;
                    e.dc_filter = true;
                }
                let t = osynth_geraete::Geteilt::neu(w.eigen.as_ref().unwrap());
                t.anzeige.aus_spitze[0].setzen(0.62);
                t.anzeige.aus_spitze[1].setzen(0.55);
                t.anzeige.korrelation.setzen(0.76);
                (w.id.clone(), t)
            };
            osynth::eigen::anzeige_vorgeben(&hh.ctx, &wid, t);
            hh.step();
            let kopf = hh.state().arrangement().kopf_lage(3).unwrap().center();
            hh.event(Event::PointerMoved(kopf));
            hh.event(Event::PointerButton { pos: kopf, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: kopf, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            for _ in 0..3 {
                hh.step();
            }
            klick(&mut hh, "Geräte");
            osynth::eigen::oeffnen(&hh.ctx, &wid);
            for _ in 0..4 {
                hh.step();
            }
        }
        "sampler-leer" | "sampler-classic" | "sampler-slice" | "sampler-recorder" => {
            use osynth_modell::{EigenArt, EigenGeraet, LoopModus, ModZiel, SamplerFilterTyp, SamplerModus, SliceArt};
            use std::sync::atomic::Ordering;
            let sr = 48_000u32;
            let n = sr as usize * 2;
            let mut l = vec![0.0f32; n];
            let mut r = vec![0.0f32; n];
            if szene == "sampler-slice" {
                let schlag = sr as usize / 2;
                for i in 0..n {
                    let lokal = i % schlag;
                    let t = lokal as f64 / sr as f64;
                    let env = (-t * 22.0).exp() as f32;
                    let f = if (i / schlag) % 2 == 0 { 110.0 } else { 260.0 };
                    l[i] = (std::f64::consts::TAU * f * t).sin() as f32 * env * 0.92;
                    r[i] = (std::f64::consts::TAU * (f * 1.01) * t).sin() as f32 * env * 0.86;
                }
            } else {
                for i in 0..n {
                    let t = i as f64 / sr as f64;
                    let env = if t < 0.04 { (t / 0.04) as f32 } else { (-(t - 0.04) * 0.55).exp().max(0.28) as f32 };
                    let w = (std::f64::consts::TAU * 261.63 * t).sin() * 0.65
                        + (std::f64::consts::TAU * 523.25 * t).sin() * 0.25
                        + (std::f64::consts::TAU * 784.88 * t).sin() * 0.10;
                    l[i] = w as f32 * env * 0.88;
                    r[i] = (w * 0.94 + (std::f64::consts::TAU * 262.4 * t).sin() * 0.08) as f32 * env * 0.84;
                }
            }
            let sample_verweis = if matches!(szene.as_str(), "sampler-classic" | "sampler-slice") {
                let fname = if szene == "sampler-slice" { "Breakbeat 120.wav" } else { "Analog Pad C3.wav" };
                let tmp = aus.join(fname);
                let spec = hound::WavSpec { channels: 2, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
                let mut wr = hound::WavWriter::create(&tmp, spec).unwrap();
                for i in 0..n {
                    wr.write_sample(l[i]).unwrap();
                    wr.write_sample(r[i]).unwrap();
                }
                wr.finalize().unwrap();
                let imp = hh.state_mut().sitzung_mut().sample_importieren(&tmp).unwrap();
                let _ = std::fs::remove_file(&tmp);
                osynth::eigen::sampler::uebersicht_eintragen(&hh.ctx, imp.sample.inhalt.clone(), &l, &r, sr);
                Some(imp.sample)
            } else {
                None
            };
            let (sid, t) = {
                let sp = hh.state_mut().sitzung_mut().projekt.spur_hinzufuegen("Sampler", osynth_modell::SpurArt::Midi);
                let pl = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Sampler);
                if let Some(EigenGeraet::Sampler(e)) = &mut pl.eigen {
                    match szene.as_str() {
                        "sampler-leer" => {}
                        "sampler-classic" => {
                            e.sample = sample_verweis;
                            e.sample_frames = n as u64;
                            e.sample_rate = sr;
                            e.start = 0.03;
                            e.ende = 0.96;
                            e.fade_in = 0.05;
                            e.fade_out = 0.08;
                            e.loop_modus = LoopModus::Vorwaerts;
                            e.loop_start = 0.28;
                            e.loop_ende = 0.78;
                            e.loop_xfade = 0.12;
                            e.filter_an = true;
                            e.filter_typ = SamplerFilterTyp::Lp24Warm;
                            e.filter_cutoff_hz = 3_200.0;
                            e.filter_reso = 0.24;
                            e.filter_drive = 0.18;
                            e.filter_env_tiefe = 0.45;
                            e.lfo[0].an = true;
                            e.lfo[0].rate_hz = 2.4;
                            e.lfo[0].tiefe = 0.35;
                            e.lfo[0].ziel = ModZiel::FilterCutoff;
                        }
                        "sampler-slice" => {
                            e.sample = sample_verweis;
                            e.sample_frames = n as u64;
                            e.sample_rate = sr;
                            e.quell_tempo = Some(120.0);
                            e.modus = SamplerModus::Slice;
                            e.slice_art = SliceArt::Transienten;
                            e.slices = vec![0.0, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875];
                            e.folgt_tempo = true;
                            e.filter_an = true;
                            e.filter_typ = SamplerFilterTyp::Lp12Sanft;
                            e.filter_cutoff_hz = 8_400.0;
                        }
                        _ => {
                            e.modus = SamplerModus::Recorder;
                            e.rec_start = osynth_modell::AufnahmeStart::Schwellwert;
                            e.rec_schwelle_db = -28.0;
                        }
                    }
                }
                let t = osynth_geraete::Geteilt::neu(pl.eigen.as_ref().unwrap());
                if szene == "sampler-classic" {
                    t.anzeige.sampler.stimmen_aktiv.store(3, Ordering::Relaxed);
                    t.anzeige.sampler.abspielkoepfe[0].setzen(0.41);
                    t.anzeige.sampler.abspielkoepfe[1].setzen(0.56);
                    t.anzeige.sampler.abspielkoepfe[2].setzen(0.68);
                    t.anzeige.sampler.lfo_wert[0].setzen(0.62);
                } else if szene == "sampler-recorder" {
                    t.anzeige.sampler.rec_zustand.store(1, Ordering::Relaxed);
                    t.anzeige.sampler.rec_pegel[0].setzen(0.28);
                    t.anzeige.sampler.rec_pegel[1].setzen(0.24);
                }
                (pl.id.clone(), t)
            };
            osynth::eigen::anzeige_vorgeben(&hh.ctx, &sid, t);
            osynth::eingangswahl::vorgeben(&hh.ctx, osynth::eingangswahl::beispiel_geraete());
            hh.step();
            if let Some(kopf) = hh.state().arrangement().kopf_lage(1) {
                let c = kopf.center();
                hh.event(Event::PointerMoved(c));
                hh.event(Event::PointerButton { pos: c, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                hh.step();
                hh.event(Event::PointerButton { pos: c, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
                hh.step();
            }
            klick(&mut hh, "Geräte");
            osynth::eigen::oeffnen(&hh.ctx, &sid);
            for _ in 0..4 {
                hh.step();
            }
        }
        s if s.starts_with("marquee-einfuegen") || s.starts_with("marquee-entf") || s.starts_with("kleben-stumm") => werkzeug_szene(&mut hh, s, &klick),
        "blende-kurven" | "blende-biegen" => kurven_szene(&mut hh, &szene, &klick),
        "einstellungen-rechte-maus" => {
            hh.event(Event::Key { key: Key::Comma, physical_key: None, pressed: true, repeat: false, modifiers: ctrl() });
            hh.step();
            hh.event(Event::Key { key: Key::Comma, physical_key: None, pressed: false, repeat: false, modifiers: ctrl() });
            for _ in 0..3 {
                hh.step();
            }
            klick(&mut hh, "Allgemein");
            klick(&mut hh, "Rechte Maustaste: Kontextmenü");
            klick(&mut hh, "Marquee");
            klick(&mut hh, "Rechte Maustaste: Werkzeug: Marquee");
            hh.event(Event::PointerMoved(egui::pos2(b - 40.0, h - 40.0)));
            for _ in 0..3 {
                hh.step();
            }
        }
        "ablage-spur" => {
            // Serum 2 aus der Leiste über den Kopf der zweiten MIDI-Spur ziehen (nicht loslassen)
            let i = hh.state().projekt().spuren.iter().enumerate().filter(|(_, s)| s.art == osynth_modell::SpurArt::Midi).nth(1).unwrap().0;
            let r = hh.state().arrangement().kopf_lage(i).unwrap();
            ziehgut_halten(&mut hh, serum(), egui::pos2(r.min.x + 170.0, r.center().y));
        }
        "ablage-neu" => {
            let a = hh.state().arrangement();
            let n = hh.state().projekt().spuren.len();
            let r = a.spur_lage(n - 1).unwrap();
            let ziel = egui::pos2(a.x_von(14.0), r.max.y + 30.0);
            ziehgut_halten(&mut hh, serum(), ziel);
        }
        "ablage-mixer" => {
            let tab = hh.query_all_by_label("Mixer").last().unwrap().rect().center();
            ziehgut_halten(&mut hh, serum(), egui::pos2(b * 0.8, tab.y + 160.0));
        }
        "umsortieren" => {
            let a = hh.state().arrangement();
            let von = a.kopf_lage(0).unwrap();
            let nach = a.kopf_lage(3).unwrap();
            let start = egui::pos2(von.min.x + 170.0, von.min.y + 14.0);
            hh.event(Event::PointerMoved(start));
            hh.event(Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            let ziel = egui::pos2(start.x, nach.max.y - 10.0);
            for i in 1..=8 {
                hh.event(Event::PointerMoved(start + (ziel - start) * (i as f32 / 8.0)));
                hh.step();
            }
        }
        "bildlauf" => {
            // hineinzoomen und etwas nach rechts und unten blättern: Griffe in der Mitte
            for _ in 0..4 {
                taste(&mut hh, Key::ArrowRight, ctrl());
                taste(&mut hh, Key::ArrowDown, ctrl());
            }
            let (w, s) = hh.state().arrangement().bildlauf_lage();
            for (von, nach) in [(egui::pos2(w.min.x + 30.0, w.center().y), egui::pos2(w.min.x + 30.0 + w.width() * 0.3, w.center().y)), (egui::pos2(s.center().x, s.min.y + 20.0), egui::pos2(s.center().x, s.min.y + 20.0 + s.height() * 0.3))] {
                // af-09: Die Leiste erscheint, wenn die Maus am Rand steht
                rand_anfahren(&mut hh, von);
                hh.event(Event::PointerButton { pos: von, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                hh.step();
                for i in 1..=6 {
                    hh.event(Event::PointerMoved(von + (nach - von) * (i as f32 / 6.0)));
                    hh.step();
                }
                hh.event(Event::PointerButton { pos: nach, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
                hh.step();
            }
            // Maus über die waagerechte Leiste: Griff hell und breiter, mit Bahn
            rand_anfahren(&mut hh, egui::pos2(w.center().x, w.center().y));
        }
        "bildlauf-arrangement" | "bildlauf-arrangement-aus" | "bildlauf-pianoroll" | "bildlauf-pianoroll-aus" => bildlauf_szene(&mut hh, &szene, &klick),
        "spurmenue" => {
            let r = hh.state().arrangement().kopf_lage(1).unwrap();
            let p = egui::pos2(r.min.x + 170.0, r.min.y + 14.0);
            hh.event(Event::PointerMoved(p));
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
            for _ in 0..4 {
                hh.step();
            }
        }
        "bibliothek" | "bibliothek-ziehen" | "bibliothek-loop" => {
            klick(&mut hh, "Samples");
            if szene == "bibliothek-loop" {
                hh.state_mut().leiste_mut().aufklappen("s:Loops", true);
                warten(&mut hh, 400);
                klick(&mut hh, "Drums_120bpm_Am.wav");
                warten(&mut hh, 450);
                hh.event(Event::PointerMoved(egui::pos2(b - 20.0, h - 20.0)));
                hh.step();
            } else {
                hh.state_mut().leiste_mut().aufklappen("s:Kicks", true);
                warten(&mut hh, 400);
                klick(&mut hh, "Kick_808_Long.wav");
                warten(&mut hh, 300);
                if szene == "bibliothek-ziehen" {
                    // Kick_Tight drücken und auf „Bass“ ziehen, ohne loszulassen
                    hh.step();
                    let von = hh.query_all_by_label("Kick_Tight.wav").last().map(|n| n.rect().center()).expect("Kick_Tight");
                    let nach = hh.query_all_by_label("Bass").last().map(|n| n.rect().center()).expect("Bass");
                    hh.event(Event::PointerMoved(von));
                    hh.event(Event::PointerButton { pos: von, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                    hh.step();
                    for i in 1..=12 {
                        let t = i as f32 / 12.0;
                        hh.event(Event::PointerMoved(von + (nach - von) * t + vec2(40.0 * t, 0.0)));
                        hh.step();
                    }
                    warten(&mut hh, 100);
                } else {
                    hh.event(Event::PointerMoved(egui::pos2(b - 20.0, h - 20.0)));
                    hh.step();
                }
            }
        }
        "bibliothek-plugins" => {
            klick(&mut hh, "Plugins");
            for _ in 0..100 {
                hh.step();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            hh.state_mut().leiste_mut().aufklappen("p:Synths", true);
            hh.state_mut().leiste_mut().aufklappen("alle:effekte", false);
            hh.event(Event::PointerMoved(egui::pos2(b - 20.0, h - 20.0)));
            warten(&mut hh, 300);
        }
        // OSY-16: Einstellungen (Stevens Entscheidung B), Geräteliste wie auf Stevens Rechner
        "einstellungen-audio" | "einstellungen-midi" | "einstellungen-kuerzel" | "einstellungen-allgemein" | "einstellungen-kein-audio" | "einstellungen-ausgang" => {
            if szene != "einstellungen-kein-audio" {
                osynth::eingangswahl::vorgeben(&hh.ctx, osynth::eingangswahl::beispiel_geraete());
            }
            let reiter = match szene.as_str() {
                "einstellungen-midi" => Some("MIDI"),
                "einstellungen-kuerzel" => Some("Kürzel"),
                "einstellungen-allgemein" => Some("Allgemein"),
                _ => None,
            };
            // über die Kopfzeile öffnen (Reiter Audio), dann ggf. den Reiter wechseln
            hh.step();
            let p = hh.query_all_by_label_contains("Audio-Einstellungen").last().map(|n| n.rect().center()).expect("Kopfzeile");
            hh.event(Event::PointerMoved(p));
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            for _ in 0..4 {
                hh.step();
            }
            if let Some(r) = reiter {
                klick(&mut hh, r);
            }
            if szene == "einstellungen-kuerzel" {
                // ein Kürzel wartet auf eine Taste, wie beim Umbelegen
                hh.step();
                let p = hh.query_all_by_label_contains("Kürzel Metronom").last().map(|n| n.rect().center()).unwrap();
                hh.event(Event::PointerMoved(p));
                hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                hh.step();
                hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
                hh.step();
            }
            if szene == "einstellungen-ausgang" {
                hh.step();
                let p = hh.query_all_by_label_contains("Ausgang: ").last().map(|n| n.rect().center()).unwrap();
                hh.event(Event::PointerMoved(p));
                hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                hh.step();
                hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
                for _ in 0..3 {
                    hh.step();
                }
            }
            // Maus aus dem Dialog nehmen (kein Hover)
            hh.event(Event::PointerMoved(egui::pos2(b - 40.0, h - 40.0)));
            for _ in 0..3 {
                hh.step();
            }
        }
        // OSY-17: Eingang wählen, Geräteliste wie auf Stevens Rechner (ohne Audio-Gerät)
        "eingang-midi" | "eingang-audio" | "eingang-kein-audio" => {
            if szene != "eingang-kein-audio" {
                osynth::eingangswahl::vorgeben(&hh.ctx, osynth::eingangswahl::beispiel_geraete());
            }
            if szene == "eingang-audio" {
                klick(&mut hh, "Spur hinzufügen");
                klick(&mut hh, "Audiospur");
            }
            klick(&mut hh, "Geräte");
            hh.step();
            let p = hh.query_all_by_label_contains("Eingang: ").last().map(|n| n.rect().center()).expect("Eingangsfeld");
            hh.event(Event::PointerMoved(p));
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            for _ in 0..4 {
                hh.step();
            }
            if szene == "eingang-midi" {
                // Maus über einen Eintrag, wie beim Wählen
                hh.step();
                let p = hh.query_all_by_label_contains("Komplete Audio 6 MK2 · MIDI 1").last().map(|n| n.rect().center()).unwrap();
                hh.event(Event::PointerMoved(p));
                hh.step();
            }
        }
        "mixer-demo" => {
            // Mixer-Reiter im Ausgangszustand (wie im Screenshot zu OSY-50)
            hh.state_mut().einstellen(|_, _, reiter| *reiter = osynth::zustand::UntenReiter::Mixer);
            hh.event(Event::PointerMoved(egui::pos2(5.0, 5.0)));
            for _ in 0..10 {
                hh.step();
            }
        }
        s if s.starts_with("sidechain") => {
            sidechain_szene(&mut hh, s == "sidechain-offen");
            if s == "sidechain-offen" {
                klick(&mut hh, "Sidechain");
            }
            hh.event(Event::PointerMoved(egui::pos2(5.0, 5.0)));
            for _ in 0..4 {
                hh.step();
            }
        }
        "plugin-menue" => {
            klick(&mut hh, "Geräte");
            klick(&mut hh, "Gerät hinzufügen");
            // Plugin-Liste kommt im Hintergrund: kurz warten
            for _ in 0..60 {
                hh.step();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        "geraete" => klick(&mut hh, "Geräte"),
        "arrangement" | "pianoroll-demo" => {
            // Maus aus dem Bild, damit keine Hervorhebung stört
            hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
            for _ in 0..4 {
                hh.step();
            }
        }
        "pianoroll" | "pianoroll-quantisieren" => {
            pianoroll_szene(&mut hh, &klick);
            if szene == "pianoroll-quantisieren" {
                klick(&mut hh, "Quantisieren einstellen");
                klick(&mut hh, "1/8");
                // Swing etwa 60 %
                let sw = hh.query_by_label("Swing").expect("Swing").rect();
                let p = egui::pos2(sw.min.x + sw.width() * 0.4, sw.center().y);
                maus(&mut hh, p, true);
                maus(&mut hh, p, false);
                hh.event(Event::PointerMoved(egui::pos2(5.0, 300.0)));
                for _ in 0..4 {
                    hh.step();
                }
            }
        }
        "regler-pitchbend" | "regler-modulation" | "regler-sustain" | "regler-menue" => {
            pianoroll_szene(&mut hh, &klick);
            regler_szene(&mut hh, &klick, &szene);
        }
        s if s.starts_with("demo-") => {
            hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
            for _ in 0..10 {
                hh.step();
            }
        }
        "regler-demo" => regler_szene(&mut hh, &klick, "regler-pitchbend"),
        "raster-demo" => {
            // waagrecht hineinzoomen, bis die feinen Linien des Rasters zu sehen sind
            for _ in 0..3 {
                taste(&mut hh, Key::ArrowRight, ctrl());
            }
            hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
            for _ in 0..4 {
                hh.step();
            }
        }
        "startmarker" => {
            // Marker bei Takt 3 setzen, abspielen, nach gut 1 s fotografieren
            hh.step();
            let p = egui::pos2(hh.state().arrangement().x_von(8.0), hh.state().arrangement().lineal_y());
            hh.event(Event::PointerMoved(p));
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            hh.event(Event::PointerMoved(egui::pos2(5.0, 600.0)));
            for gedrueckt in [true, false] {
                hh.event(Event::Key { key: Key::Space, physical_key: None, pressed: gedrueckt, repeat: false, modifiers: Modifiers::NONE });
                hh.step();
            }
            let t = std::time::Instant::now();
            while t.elapsed() < std::time::Duration::from_millis(1800) {
                hh.step();
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        }
        s if s.starts_with("automation") => automation_szene(&mut hh, s, &klick),
        "clips" => clips_szene(&mut hh),
        "steps-ausbau" => {
            let mut m = osynth_modell::Muster::neu("808 Groove");
            m.laenge = 16;
            let z_kick = m.zeile_hinzufuegen("Kick", 36, 0);
            let z_hat = m.zeile_hinzufuegen("Hi-Hat", 42, 2);
            let z_bass = m.zeile_hinzufuegen("808 Bass", 38, 4);
            if let Some(z) = m.zeile_mut(&z_kick) {
                z.fuellen(4, 16);
            }
            if let Some(z) = m.zeile_mut(&z_hat) {
                z.fuellen(2, 16);
                for (nr, pan) in [(0, -45i8), (2, 40), (4, -60), (6, 55), (8, -30), (10, 70), (12, -50), (14, 35)] {
                    z.step_pan_setzen(nr, pan);
                }
            }
            if let Some(z) = m.zeile_mut(&z_bass) {
                z.notenlaenge = 2.0;
                for (nr, ht) in [(0, 0i8), (3, 3), (6, 5), (8, 0), (11, 7), (14, -2)] {
                    z.setzen(nr, Some(112));
                    z.step_halbtoene_setzen(nr, ht);
                }
            }
            let mid = m.id.clone();
            let wav_p = aus.join("step_sample.wav");
            if !wav_p.exists() {
                let mut w = hound::WavWriter::create(&wav_p, hound::WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int }).unwrap();
                for _ in 0..4800 {
                    w.write_sample(0i16).unwrap();
                    w.write_sample(0i16).unwrap();
                }
                w.finalize().unwrap();
            }
            let cid = {
                let s = hh.state_mut().sitzung_mut();
                let sv = s.sample_importieren(&wav_p).unwrap().sample;
                let sp = s.projekt.spur_hinzufuegen("Drums", osynth_modell::SpurArt::Midi);
                let mut kit = osynth_modell::DrumKit::default();
                for (name, ton, huell) in [
                    ("Kick", 36u8, false),
                    ("Hi-Hat", 42, true),
                    ("808 Bass", 38, true),
                ] {
                    let mut kl = osynth_modell::Klang::neu(name, ton, sv.clone());
                    kl.huellkurve = osynth_modell::KlangHuellkurve { an: huell, attack_ms: 4.0, hold_ms: 60.0, decay_ms: 180.0, note_aus: name == "808 Bass" };
                    kit.klang_setzen(kl);
                }
                sp.drumkit = Some(kit);
                let si = s.projekt.spuren.len() - 1;
                s.projekt.muster.push(m);
                s.projekt.muster_clip_anlegen(si, &mid, 0.0, 4.0).unwrap()
            };
            hh.step();
            hh.state_mut().editor_oeffnen(&cid);
            hh.step();
            klick(&mut hh, "Anschlag");
            let lr = hh.state().steps().lage().name_rect(2);
            hh.event(Event::PointerMoved(lr.center()));
            hh.event(Event::PointerButton { pos: lr.center(), button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: lr.center(), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            hh.step();
            klick(&mut hh, "Graph Tonhöhe");
            // Rechtsklick-Menü auf 808 Bass Zeile öffnen (zeigt Notenlänge + AHDR-Hüllkurve)
            hh.event(Event::PointerMoved(lr.center()));
            hh.event(Event::PointerButton { pos: lr.center(), button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: lr.center(), button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
            for _ in 0..3 {
                hh.step();
            }
        }
        "drumkit-mixer" => {
            let wav_p = aus.join("dmd_sample.wav");
            if !wav_p.exists() {
                let mut w = hound::WavWriter::create(&wav_p, hound::WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int }).unwrap();
                for _ in 0..4800 {
                    w.write_sample(0i16).unwrap();
                    w.write_sample(0i16).unwrap();
                }
                w.finalize().unwrap();
            }
            let (drums_id, kick_id) = {
                let s = hh.state_mut().sitzung_mut();
                s.projekt.spuren.clear();
                s.projekt.busse.clear();
                let sv = s.sample_importieren(&wav_p).unwrap().sample;
                let hall_id = {
                    let b = s.projekt.bus_hinzufuegen("Hall");
                    b.ist_return = true;
                    b.farbe = 7;
                    b.kanal.lautstaerke_db = -4.0;
                    b.id.clone()
                };
                let delay_id = {
                    let b = s.projekt.bus_hinzufuegen("Delay");
                    b.ist_return = true;
                    b.farbe = 5;
                    b.kanal.lautstaerke_db = -6.0;
                    b.id.clone()
                };
                let drums_id = {
                    let sp = s.projekt.spur_hinzufuegen("Drums", osynth_modell::SpurArt::Midi);
                    sp.farbe = 1;
                    sp.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::Kompressor);
                    sp.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::Limiter);
                    let kit = sp.drumkit_mut().unwrap();
                    kit.aufgeklappt = true;
                    for (name, ton, farbe, db, pan) in [
                        ("Kick", 36u8, 0u8, -1.5, 0.0),
                        ("Snare", 38, 2, -2.5, 0.0),
                        ("Hi-Hat", 42, 3, -7.0, 0.22),
                        ("Clap", 39, 9, -4.5, -0.15),
                    ] {
                        let mut kl = osynth_modell::Klang::neu(name, ton, sv.clone());
                        kl.farbe = farbe;
                        kl.kanal.lautstaerke_db = db;
                        kl.kanal.pan = pan;
                        if name == "Kick" {
                            kl.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq);
                            kl.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::Kompressor);
                        } else if name == "Snare" {
                            kl.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq);
                            kl.kanal.sends.push(osynth_modell::Send { id: osynth_modell::neue_id("send"), ziel: hall_id.clone(), pegel_db: -8.0, vor_fader: false, aus: false });
                        } else if name == "Clap" {
                            kl.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::Werkzeug);
                            kl.kanal.sends.push(osynth_modell::Send { id: osynth_modell::neue_id("send"), ziel: hall_id.clone(), pegel_db: -5.0, vor_fader: false, aus: false });
                            kl.kanal.sends.push(osynth_modell::Send { id: osynth_modell::neue_id("send"), ziel: delay_id.clone(), pegel_db: -10.0, vor_fader: false, aus: false });
                        }
                        kit.klang_setzen(kl);
                    }
                    sp.id.clone()
                };
                let kick_id = s.projekt.spur(&drums_id).unwrap().drumkit.as_ref().unwrap().klaenge[0].id.clone();
                let mut m = osynth_modell::Muster::neu("Beat");
                let z1 = m.zeile_hinzufuegen("Kick", 36, 0);
                m.zeile_mut(&z1).unwrap().fuellen(4, 16);
                let z2 = m.zeile_hinzufuegen("Snare", 38, 2);
                for st in [4, 12] {
                    m.zeile_mut(&z2).unwrap().setzen(st, Some(115));
                }
                let mid = m.id.clone();
                s.projekt.muster_setzen(m);
                s.projekt.muster_clip_anlegen(0, &mid, 0.0, 16.0).unwrap();

                let bass = s.projekt.spur_hinzufuegen("Bass", osynth_modell::SpurArt::Midi);
                bass.farbe = 4;
                bass.kanal.lautstaerke_db = -3.0;
                bass.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq);
                let keys = s.projekt.spur_hinzufuegen("Keys", osynth_modell::SpurArt::Midi);
                keys.farbe = 6;
                keys.kanal.lautstaerke_db = -5.5;
                keys.kanal.sends.push(osynth_modell::Send { id: osynth_modell::neue_id("send"), ziel: hall_id, pegel_db: -12.0, vor_fader: false, aus: false });
                (drums_id, kick_id)
            };
            hh.state_mut().einstellen(|_, auswahl, reiter| {
                osynth::mixer::KanalId::KitZeile { spur: drums_id, klang: kick_id }.auswaehlen(auswahl);
                *reiter = osynth::zustand::UntenReiter::Mixer;
            });
            hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
            for _ in 0..8 {
                hh.step();
            }
        }
        "ordner-spuren" => {
            let (sum_id, ord_id) = {
                let s = hh.state_mut().sitzung_mut();
                s.projekt.spuren.clear();
                s.projekt.busse.clear();
                let hall = s.projekt.bus_hinzufuegen("Hall");
                hall.ist_return = true;
                hall.farbe = 7;
                let hall_id = hall.id.clone();

                let lead = s.projekt.spur_hinzufuegen("Lead Synth", osynth_modell::SpurArt::Midi);
                lead.farbe = 5;
                lead.kanal.lautstaerke_db = -2.0;
                lead.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq);
                lead.clip_hinzufuegen("Melodie", 0.0, 16.0, osynth_modell::ClipInhalt::Midi(osynth_modell::MidiClip::default()));
                let id_lead = lead.id.clone();

                let pad = s.projekt.spur_hinzufuegen("Warm Pad", osynth_modell::SpurArt::Midi);
                pad.farbe = 6;
                pad.kanal.lautstaerke_db = -5.0;
                pad.kanal.sends.push(osynth_modell::Send { id: osynth_modell::neue_id("send"), ziel: hall_id.clone(), pegel_db: -6.0, vor_fader: false, aus: false });
                pad.clip_hinzufuegen("Fläche", 4.0, 16.0, osynth_modell::ClipInhalt::Midi(osynth_modell::MidiClip::default()));
                let id_pad = pad.id.clone();

                let arp = s.projekt.spur_hinzufuegen("Arp", osynth_modell::SpurArt::Midi);
                arp.farbe = 4;
                arp.kanal.lautstaerke_db = -6.5;
                arp.clip_hinzufuegen("Arpeggio", 8.0, 8.0, osynth_modell::ClipInhalt::Midi(osynth_modell::MidiClip::default()));
                let id_arp = arp.id.clone();

                let sum_id = s.projekt.ordner_anlegen(&[id_lead, id_pad, id_arp], osynth_modell::OrdnerArt::SummenStapel).unwrap();
                {
                    let f = s.projekt.spur_mut(&sum_id).unwrap();
                    f.name = "Synths".into();
                    f.farbe = 5;
                    f.kanal.lautstaerke_db = -1.5;
                    f.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::Kompressor);
                    f.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq);
                }

                let vox1 = s.projekt.spur_hinzufuegen("Vox Main", osynth_modell::SpurArt::Audio);
                vox1.farbe = 8;
                vox1.clip_hinzufuegen("Strophe", 0.0, 12.0, osynth_modell::ClipInhalt::Midi(osynth_modell::MidiClip::default()));
                let id_v1 = vox1.id.clone();
                let vox2 = s.projekt.spur_hinzufuegen("Vox Dopplung", osynth_modell::SpurArt::Audio);
                vox2.farbe = 9;
                vox2.clip_hinzufuegen("Refrain", 8.0, 8.0, osynth_modell::ClipInhalt::Midi(osynth_modell::MidiClip::default()));
                let id_v2 = vox2.id.clone();
                let ord_id = s.projekt.ordner_anlegen(&[id_v1, id_v2], osynth_modell::OrdnerArt::OrdnerStapel).unwrap();
                {
                    let f = s.projekt.spur_mut(&ord_id).unwrap();
                    f.name = "Vocals".into();
                    f.farbe = 8;
                    f.ordner.as_mut().unwrap().eingeklappt = true;
                }

                let bass = s.projekt.spur_hinzufuegen("Bass", osynth_modell::SpurArt::Midi);
                bass.farbe = 2;
                bass.kanal.lautstaerke_db = -3.0;
                bass.clip_hinzufuegen("Bassline", 0.0, 16.0, osynth_modell::ClipInhalt::Midi(osynth_modell::MidiClip::default()));
                (sum_id, ord_id)
            };
            let _ = ord_id;
            hh.state_mut().einstellen(|_, auswahl, reiter| {
                auswahl.spur_setzen(sum_id);
                *reiter = osynth::zustand::UntenReiter::Mixer;
            });
            hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
            for _ in 0..8 {
                hh.step();
            }
        }
        "bus-master-arrangement" => {
            use osynth_modell::{AutomationsModus, AutomationsZiel, Kurve, Punkt};
            let hall_id = {
                let s = hh.state_mut().sitzung_mut();
                s.projekt.spuren.clear();
                s.projekt.busse.clear();
                let hall = s.projekt.bus_hinzufuegen("Hall Return");
                hall.ist_return = true;
                hall.im_arrangement = true;
                hall.farbe = 7;
                hall.kanal.lautstaerke_db = -3.0;
                hall.kanal.automation.modus = AutomationsModus::Read;
                let s_db = AutomationsZiel::Lautstaerke.skala();
                hall.kanal.automation.kurven.push(Kurve {
                    ziel: AutomationsZiel::Lautstaerke,
                    punkte: vec![
                        Punkt::neu(0.0, s_db.normiert(-12.0)),
                        Punkt::neu(8.0, s_db.normiert(-2.0)),
                        Punkt::neu(16.0, s_db.normiert(-14.0)),
                        Punkt::neu(24.0, s_db.normiert(-4.0)),
                    ],
                });
                let hall_id = hall.id.clone();

                let drums = s.projekt.spur_hinzufuegen("Drums", osynth_modell::SpurArt::Midi);
                drums.farbe = 1;
                drums.clip_hinzufuegen("Beat", 0.0, 24.0, osynth_modell::ClipInhalt::Midi(osynth_modell::MidiClip::default()));
                let lead = s.projekt.spur_hinzufuegen("Lead Synth", osynth_modell::SpurArt::Midi);
                lead.farbe = 5;
                lead.kanal.sends.push(osynth_modell::Send { id: osynth_modell::neue_id("send"), ziel: hall_id.clone(), pegel_db: -6.0, vor_fader: false, aus: false });
                lead.clip_hinzufuegen("Hook", 4.0, 20.0, osynth_modell::ClipInhalt::Midi(osynth_modell::MidiClip::default()));

                s.projekt.master_im_arrangement = true;
                s.projekt.master.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::Limiter);
                s.projekt.master.automation.modus = AutomationsModus::Read;
                s.projekt.master.automation.kurven.push(Kurve {
                    ziel: AutomationsZiel::Lautstaerke,
                    punkte: vec![
                        Punkt::neu(0.0, s_db.normiert(0.0)),
                        Punkt::neu(20.0, s_db.normiert(0.0)),
                        Punkt::neu(28.0, s_db.normiert(-24.0)),
                    ],
                });
                hall_id
            };
            hh.state_mut().einstellen(|_, auswahl, reiter| {
                osynth::mixer::KanalId::Bus(hall_id).auswaehlen(auswahl);
                *reiter = osynth::zustand::UntenReiter::Mixer;
            });
            taste(&mut hh, Key::A, Modifiers::NONE);
            hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
            for _ in 0..8 {
                hh.step();
            }
        }
        "spur-einfrieren" => {
            use osynth_modell::{Eingefroren, EigenArt};
            let bass_id = {
                let s = hh.state_mut().sitzung_mut();
                let echtes_sample = s.projekt.samples().next().map(|(_, sv)| sv.clone());
                let p = &mut s.projekt;
                let mut ziel = p.spuren[0].id.clone();
                if let Some(sv) = echtes_sample {
                    for sp in &mut p.spuren {
                        if sp.name == "Bass" {
                            if sp.kanal.geraete.len() < 2 {
                                sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
                                sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
                            }
                            sp.eingefroren = Some(Eingefroren {
                                sample: sv.clone(),
                                start_schlaege: 0.0,
                                ende_schlaege: 128.0,
                                mit_effekten: true,
                            });
                            ziel = sp.id.clone();
                        } else if sp.name == "Lead" {
                            sp.eingefroren = Some(Eingefroren {
                                sample: sv.clone(),
                                start_schlaege: 0.0,
                                ende_schlaege: 128.0,
                                mit_effekten: false,
                            });
                        }
                    }
                }
                ziel
            };
            hh.state_mut().einstellen(|_, auswahl, reiter| {
                auswahl.spur_setzen(bass_id);
                *reiter = osynth::zustand::UntenReiter::Geraete;
            });
            hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
            for _ in 0..8 {
                hh.step();
            }
        }
        "multi-out-mixer" => {
            use osynth_modell::{Ausgang, EigenArt, Send, neue_id};
            let (spur_id, aus1_id) = {
                let p = &mut hh.state_mut().sitzung_mut().projekt;
                let hall_id = p.busse.iter().find(|b| b.ist_return).map(|b| b.id.clone());
                let drums_bus = p.busse.iter().find(|b| !b.ist_return).map(|b| b.id.clone());
                let si = p.spuren.iter().position(|s| s.name == "Bass").unwrap_or(0);
                let sp = &mut p.spuren[si];
                sp.name = "Kontakt Drums".into();
                sp.farbe = 1;
                let a1 = {
                    let na = sp.neben_ausgang_hinzufuegen(0);
                    na.name = "Out 3–4 Snare".into();
                    na.kanal.lautstaerke_db = -2.5;
                    na.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
                    na.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
                    if let Some(ref h) = hall_id {
                        na.kanal.sends.push(Send { id: neue_id("send"), ziel: h.clone(), pegel_db: -10.0, vor_fader: false, aus: false });
                    }
                    if let Some(ref db) = drums_bus {
                        na.kanal.ausgang = Ausgang::Bus(db.clone());
                    }
                    na.id.clone()
                };
                {
                    let na = sp.neben_ausgang_hinzufuegen(1);
                    na.name = "Out 5–6 Hat".into();
                    na.kanal.lautstaerke_db = -6.0;
                    na.kanal.pan = 0.28;
                    na.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
                    if let Some(ref db) = drums_bus {
                        na.kanal.ausgang = Ausgang::Bus(db.clone());
                    }
                }
                {
                    let na = sp.neben_ausgang_hinzufuegen(2);
                    na.name = "Out 7–8 Room".into();
                    na.kanal.lautstaerke_db = -8.5;
                    if let Some(ref db) = drums_bus {
                        na.kanal.ausgang = Ausgang::Bus(db.clone());
                    }
                }
                (sp.id.clone(), a1)
            };
            hh.state_mut().einstellen(|_, auswahl, reiter| {
                osynth::mixer::KanalId::NebenAusgang { spur: spur_id, ausgang: aus1_id }.auswaehlen(auswahl);
                *reiter = osynth::zustand::UntenReiter::Mixer;
            });
            hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
            for _ in 0..8 {
                hh.step();
            }
        }
        s if s.starts_with("steps") => steps_szenen::szene(&mut hh, s, &aus),
        s if s.starts_with("tempo") => tempo_szene(&mut hh, s),
        s if s.starts_with("varispeed") => {
            use osynth_modell::{Varispeed, VarispeedAnzeige, VarispeedModus};
            hh.state_mut().sitzung_mut().projekt.varispeed = match s {
                "varispeed-aus" => Varispeed::default(),
                "varispeed-an" => Varispeed { an: true, modus: VarispeedModus::Band, prozent: -5.6126, anzeige: VarispeedAnzeige::Verstimmung },
                _ => Varispeed { an: true, modus: VarispeedModus::NurGeschwindigkeit, prozent: 6.0, anzeige: VarispeedAnzeige::Prozent },
            };
            hh.step();
            if s == "varispeed" {
                klick(&mut hh, "Varispeed");
            }
            hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
            for _ in 0..4 {
                hh.step();
            }
        }
        s if s.starts_with("drummer") => drummer_szenen::szene(&mut hh, s),
        s if s.starts_with("projekt-") => antworten_projekt::szene(&mut hh, s),
        s if dialoge::dabei(s) => dialoge::szene(&mut hh, s),
        "flex" | "flex-ziehen" => flex_szene(&mut hh, szene == "flex-ziehen"),
        _ => {
            hh.event(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
            hh.step();
        }
    }
    let img = hh.render().unwrap();
    let ziel = aus.join(format!("{szene}-{b}x{h}@{ppp}.png"));
    img.save(&ziel).unwrap();
    println!("{}", ziel.display());
}

/// af-60: ein erster Programmlauf, in dem die beiden Werkzeuge über die Menüs gewählt werden
/// (Schere und Stumm). Die Einstellungsdatei liegt unter `aus`; der eigentliche Start danach
/// liest sie und zeigt die gemerkten Werkzeuge.
fn werkzeuge_vorwaehlen(aus: &std::path::Path, b: f32, h: f32) {
    let datei = aus.join(format!("einstellungen-werkzeuge-gemerkt-{b}x{h}.json"));
    let _ = std::fs::remove_file(&datei);
    // SAFETY: am Anfang von main, bevor ein anderer Thread die Umgebung liest
    unsafe { std::env::set_var(osynth::einstellungen::PFAD_VARIABLE, &datei) };
    let projekt = aus.join(format!("projekt-werkzeuge-gemerkt-vorlauf-{b}x{h}"));
    let _ = std::fs::remove_dir_all(&projekt);
    let app = App::aufbauen(&egui::Context::default(), None, Start::Vorfuehrung { ordner: projekt, mitschnitt: aus.join("leer.wav") });
    let mut hh = Harness::builder()
        .with_size(vec2(b, h))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    for _ in 0..5 {
        hh.step();
    }
    for name in ["Linksklick-Werkzeug", "Schere", "Strg+Klick-Werkzeug", "Stumm"] {
        hh.step();
        let p = hh.query_all_by_label(name).last().map(|n| n.rect().center()).unwrap_or_else(|| panic!("{name} fehlt"));
        klick_bei(&mut hh, p, Modifiers::NONE);
    }
    // gesichert wird gesammelt, 0,3 s nach der Wahl
    let t = std::time::Instant::now();
    while t.elapsed() < std::time::Duration::from_millis(700) {
        hh.step();
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    assert!(datei.exists(), "die Wahl der Werkzeuge ist nicht gesichert");
}

/// OSY-54: drei Spuren (Drums und Keys als Audio, Bass als MIDI-Loop) und die Werkzeuge.
fn werkzeug_szene(hh: &mut Harness<App>, szene: &str, klick: &dyn Fn(&mut Harness<App>, &str)) {
    use osynth_modell::{AudioClip, ClipInhalt, MidiClip, Note, Schleife, SpurArt};
    let material = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../material");
    {
        let s = hh.state_mut().sitzung_mut();
        s.projekt.spuren.clear();
        let drums = s.sample_importieren(&material.join("drums_120bpm.wav")).expect("drums");
        let keys = s.sample_importieren(&material.join("keys_120bpm.wav")).expect("keys");
        let p = &mut s.projekt;
        let dl = drums.dauer_s * drums.tempo_vorschlag.unwrap_or(120.0) / 60.0;
        let neu = |info: &osynth::sitzung::ImportInfo| {
            let mut a = AudioClip::neu(info.sample.clone());
            a.quell_tempo = info.tempo_vorschlag;
            a.modus = info.modus_vorschlag;
            a
        };
        let d = p.spur_hinzufuegen("Drums", SpurArt::Audio);
        d.farbe = 1;
        if szene == "blende" {
            // Einblende am ersten Clip, Überblendung an der Grenze, Ausblende am zweiten
            let mut a = neu(&drums);
            a.einblenden = 2.0;
            a.ausblenden = 1.0;
            a.ueber_ende = 1.0;
            let mut b = neu(&drums);
            b.versatz_s = dl / 2.0 * 60.0 / drums.tempo_vorschlag.unwrap_or(120.0);
            b.einblenden = 1.0;
            b.ueber_anfang = 1.0;
            b.ausblenden = 3.0;
            d.clip_hinzufuegen("Drums", 0.0, 8.0, ClipInhalt::Audio(a));
            d.clip_hinzufuegen("Drums", 8.0, 8.0, ClipInhalt::Audio(b));
        } else if szene == "ueberblendung" {
            // af-58: der Drum-Loop, bei Schlag 4 geschnitten (beide Teile haben Ton jenseits der
            // Grenze); die Überblendung zieht unten das Blende-Werkzeug
            let mut b = neu(&drums);
            b.versatz_s = 4.0 * 60.0 / drums.tempo_vorschlag.unwrap_or(120.0);
            d.clip_hinzufuegen("Drums", 0.0, 4.0, ClipInhalt::Audio(neu(&drums)));
            d.clip_hinzufuegen("Drums", 4.0, dl - 4.0, ClipInhalt::Audio(b));
        } else {
            d.clip_hinzufuegen("Drums", 0.0, dl * 4.0, ClipInhalt::Audio(neu(&drums))).schleife = Some(Schleife { laenge: dl, versatz: 0.0 });
        }
        let kl = keys.dauer_s * keys.tempo_vorschlag.unwrap_or(120.0) / 60.0;
        let ks = p.spur_hinzufuegen("Keys", SpurArt::Audio);
        ks.farbe = 6;
        let mut k = neu(&keys);
        if szene == "blende" {
            k.einblenden = 4.0;
        }
        ks.clip_hinzufuegen("Keys", 4.0, kl, ClipInhalt::Audio(k));
        let noten = [(0.0, 0.75, 36u8), (1.0, 0.5, 36), (1.5, 0.5, 43), (2.5, 0.5, 41), (3.0, 1.0, 39)]
            .iter()
            .map(|&(start, laenge, tonhoehe)| Note { tonhoehe, start, laenge, anschlag: 100, kanal: 0, stumm: false })
            .collect();
        let b = p.spur_hinzufuegen("Bass", SpurArt::Midi);
        b.farbe = 4;
        b.clip_hinzufuegen("Bass", 0.0, 16.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() })).schleife = Some(Schleife { laenge: 4.0, versatz: 0.0 });
    }
    // Wellenformen laden im Hintergrund
    let t = std::time::Instant::now();
    while t.elapsed() < std::time::Duration::from_millis(1500) {
        hh.step();
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    let lage = |hh: &Harness<App>, spur: usize, schlag: f64| {
        let a = hh.state().arrangement();
        egui::pos2(a.x_von(schlag), a.spur_lage(spur).expect("Spur").center().y)
    };
    match szene {
        "werkzeugmenue" => {
            klick(hh, "Linksklick-Werkzeug");
            // Maus auf „Marquee“ (Hervorhebung wie beim Wählen)
            hh.step();
            let p = hh.query_all_by_label("Marquee").last().map(|n| n.rect().center()).expect("Marquee");
            hh.event(Event::PointerMoved(p));
        }
        "werkzeugmenue-t" => {
            let p = lage(hh, 1, 18.0);
            hh.event(Event::PointerMoved(p));
            hh.step();
            hh.event(Event::Key { key: Key::T, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::Key { key: Key::T, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
        }
        "werkzeugmenue-strg-t" => {
            let p = lage(hh, 1, 18.0);
            hh.event(Event::PointerMoved(p));
            hh.step();
            let umschalt = Modifiers { shift: true, ..Modifiers::NONE };
            hh.event(Event::Key { key: Key::T, physical_key: None, pressed: true, repeat: false, modifiers: umschalt });
            hh.step();
            hh.event(Event::Key { key: Key::T, physical_key: None, pressed: false, repeat: false, modifiers: umschalt });
        }
        "marquee" => {
            klick(hh, "Linksklick-Werkzeug");
            klick(hh, "Marquee");
            let (von, nach) = (lage(hh, 0, 6.0), lage(hh, 2, 14.0));
            ziehen(hh, von, nach);
            hh.event(Event::PointerMoved(egui::pos2(nach.x + 300.0, nach.y + 200.0)));
        }
        // af-60: Die App ist mit den gemerkten Werkzeugen gestartet (`werkzeuge_vorwaehlen`);
        // das Menü des Linksklick-Werkzeugs zeigt die Schere als gewählt
        "werkzeuge-gemerkt" => klick(hh, "Linksklick-Werkzeug"),
        // af-51 und af-52: Marquee über drei Spuren, kopieren und einfügen bzw. Entf
        s if s.starts_with("marquee-einfuegen") || s.starts_with("marquee-entf") => {
            ganzes_projekt(hh);
            klick(hh, "Linksklick-Werkzeug");
            klick(hh, "Marquee");
            let (von, nach) = if s.starts_with("marquee-entf") { (lage(hh, 0, 6.0), lage(hh, 2, 14.0)) } else { (lage(hh, 0, 2.0), lage(hh, 2, 6.0)) };
            ziehen(hh, von, nach);
            let weg = egui::pos2(nach.x + 300.0, nach.y + 260.0);
            if s.starts_with("marquee-einfuegen") {
                hh.event(Event::Copy);
                hh.step();
                // Startmarker im Lineal auf Schlag 10 (der Bereich bleibt dabei stehen)
                let p = egui::pos2(hh.state().arrangement().x_von(10.0), hh.state().arrangement().lineal_y());
                klick_bei(hh, p, Modifiers::NONE);
                hh.event(Event::PointerMoved(weg));
                hh.step();
                if s == "marquee-einfuegen-nachher" {
                    hh.event(Event::Paste("OSYNTH: Bereich".into()));
                }
            } else if s == "marquee-entf" {
                hh.event(Event::PointerMoved(weg));
                hh.step();
                taste(hh, Key::Delete, Modifiers::NONE);
            }
            hh.event(Event::PointerMoved(weg));
        }
        // af-53: Keys mit der Schere teilen, das rechte Stück stumm schalten, beide kleben
        s if s.starts_with("kleben-stumm") => {
            ganzes_projekt(hh);
            let (anfang, ende) = {
                let c = &hh.state().projekt().spuren[1].clips[0];
                (c.position, c.position + c.laenge)
            };
            let mitte = ((anfang + ende) / 2.0).round();
            let (links, rechts) = ((anfang + mitte) / 2.0, (mitte + ende) / 2.0);
            klick(hh, "Linksklick-Werkzeug");
            klick(hh, "Schere");
            let p = lage(hh, 1, mitte);
            klick_bei(hh, p, Modifiers::NONE);
            klick(hh, "Linksklick-Werkzeug");
            klick(hh, "Stumm");
            let p = lage(hh, 1, rechts);
            klick_bei(hh, p, Modifiers::NONE);
            if s == "kleben-stumm-nachher" {
                klick(hh, "Linksklick-Werkzeug");
                klick(hh, "Kleben");
                let (pl, pr) = (lage(hh, 1, links), lage(hh, 1, rechts));
                klick_bei(hh, pl, Modifiers::NONE);
                klick_bei(hh, pr, Modifiers::SHIFT);
                klick_bei(hh, pr, Modifiers::NONE);
            }
            let p = lage(hh, 2, rechts);
            hh.event(Event::PointerMoved(egui::pos2(p.x + 200.0, p.y + 260.0)));
        }
        _ => {
            if szene == "ueberblendung" {
                // schief über die Grenze bei Schlag 4 gezogen (3,5 bis 6,5): Die Überblendung
                // wird 3 Schläge lang und liegt mittig, 2,5 bis 5,5
                klick(hh, "Linksklick-Werkzeug");
                klick(hh, "Blende");
                let (von, nach) = (lage(hh, 0, 3.5), lage(hh, 0, 6.5));
                ziehen(hh, von, nach);
            }
            // Z ohne Auswahl: das ganze Projekt füllt die Breite, die Blenden werden groß
            hh.event(Event::PointerMoved(egui::pos2(5.0, 300.0)));
            hh.step();
            hh.event(Event::Key { key: Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::Key { key: Key::Z, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
        }
    }
    for _ in 0..5 {
        hh.step();
    }
}

/// OSY-88: gebogene Blenden. Drums mit bauchiger Ein- und hohler Ausblende, Keys umgekehrt, ein
/// geschnittener Drum-Loop mit einer Überblendung gleicher Leistung (beide Seiten bauchig 50 %).
/// `blende-biegen`: Das Blende-Werkzeug zieht gerade in der Einblende der Keys nach oben.
fn kurven_szene(hh: &mut Harness<App>, szene: &str, klick: &dyn Fn(&mut Harness<App>, &str)) {
    use osynth_modell::{AudioClip, ClipInhalt, SpurArt};
    let material = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../material");
    let biegen = szene == "blende-biegen";
    {
        let s = hh.state_mut().sitzung_mut();
        s.projekt.spuren.clear();
        let drums = s.sample_importieren(&material.join("drums_120bpm.wav")).expect("drums");
        let keys = s.sample_importieren(&material.join("keys_120bpm.wav")).expect("keys");
        let p = &mut s.projekt;
        let neu = |info: &osynth::sitzung::ImportInfo| {
            let mut a = AudioClip::neu(info.sample.clone());
            a.quell_tempo = info.tempo_vorschlag;
            a.modus = info.modus_vorschlag;
            a
        };
        let dt = drums.tempo_vorschlag.unwrap_or(120.0);
        let dl = drums.dauer_s * dt / 60.0;
        let d = p.spur_hinzufuegen("Drums", SpurArt::Audio);
        d.farbe = 1;
        let mut a = neu(&drums);
        (a.einblenden, a.einblenden_biegung) = (3.0, 0.6);
        (a.ausblenden, a.ausblenden_biegung) = (3.0, -0.6);
        d.clip_hinzufuegen("Drums", 0.0, dl, ClipInhalt::Audio(a));
        let kl = keys.dauer_s * keys.tempo_vorschlag.unwrap_or(120.0) / 60.0;
        let ks = p.spur_hinzufuegen("Keys", SpurArt::Audio);
        ks.farbe = 6;
        let mut k = neu(&keys);
        // `blende-biegen` biegt die Einblende unten mit der Maus
        (k.einblenden, k.einblenden_biegung) = (3.0, if biegen { 0.0 } else { -0.6 });
        (k.ausblenden, k.ausblenden_biegung) = (3.0, 0.6);
        ks.clip_hinzufuegen("Keys", 0.0, kl.min(dl), ClipInhalt::Audio(k));
        // der Drum-Loop, bei Schlag 4 geschnitten, mit Überblendung gleicher Leistung
        let u = p.spur_hinzufuegen("Drums 2", SpurArt::Audio);
        u.farbe = 3;
        let mut l = neu(&drums);
        (l.ausblenden, l.ueber_ende, l.ausblenden_biegung) = (1.5, 1.5, 0.5);
        let mut r = neu(&drums);
        r.versatz_s = 4.0 * 60.0 / dt;
        (r.einblenden, r.ueber_anfang, r.einblenden_biegung) = (1.5, 1.5, 0.5);
        u.clip_hinzufuegen("Drums", 0.0, 4.0, ClipInhalt::Audio(l));
        u.clip_hinzufuegen("Drums", 4.0, dl - 4.0, ClipInhalt::Audio(r));
    }
    // Wellenformen laden im Hintergrund
    let t = std::time::Instant::now();
    while t.elapsed() < std::time::Duration::from_millis(1500) {
        hh.step();
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    // Z ohne Auswahl: das ganze Projekt füllt die Breite, die Blenden werden groß
    hh.event(Event::PointerMoved(egui::pos2(5.0, 300.0)));
    hh.step();
    taste(hh, Key::Z, Modifiers::NONE);
    for _ in 0..5 {
        hh.step();
    }
    if biegen {
        klick(hh, "Linksklick-Werkzeug");
        klick(hh, "Blende");
        // in der Einblende der Keys drücken und 30 Punkte nach oben ziehen: bauchig 50 %,
        // die Maustaste bleibt für das Bild gedrückt
        let a = hh.state().arrangement();
        let von = egui::pos2(a.x_von(1.5), a.spur_lage(1).expect("Spur").center().y + 16.0);
        hh.event(Event::PointerMoved(von));
        hh.step();
        maus(hh, von, true);
        for i in 1..=6 {
            hh.event(Event::PointerMoved(von - vec2(0.0, 5.0 * i as f32)));
            hh.step();
        }
    } else {
        hh.event(Event::PointerMoved(egui::pos2(5.0, 300.0)));
    }
    for _ in 0..5 {
        hh.step();
    }
}

fn ctrl() -> Modifiers {
    Modifiers { ctrl: true, command: true, ..Modifiers::NONE }
}

/// Z ohne Auswahl: Das ganze Projekt füllt die Breite.
fn ganzes_projekt(hh: &mut Harness<App>) {
    hh.event(Event::PointerMoved(egui::pos2(5.0, 300.0)));
    hh.step();
    taste(hh, Key::Z, Modifiers::NONE);
    for _ in 0..3 {
        hh.step();
    }
}

/// Knopfgruppe `[Magnet | 1/16 ⌄]` der Werkzeugleisten (OSY-4), Einrasten an und aus,
/// gezeichnet mit derselben Funktion wie in Arrangement und Pianoroll.
fn magnet(aus: &std::path::Path, b: f32, h: f32, ppp: f32) {
    use osynth::malen;
    use osynth::raster::{Raster, RasterWahl};
    let mut hh = Harness::builder()
        .with_size(vec2(b, h))
        .with_pixels_per_point(ppp)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .wgpu()
        .build_ui(|ui| {
            let pa = ui.painter().clone();
            pa.rect_filled(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(4000.0, 4000.0)), 0.0, theme::head());
            let zeile = |ui: &mut egui::Ui, y: f32, titel: &str, mut wahl: RasterWahl| {
                pa.text(egui::pos2(16.0, y), egui::Align2::LEFT_CENTER, titel, theme::schrift(12.0), theme::t_2());
                malen::raster_knopf(ui, titel, egui::pos2(190.0, y), false, &mut wahl);
            };
            zeile(ui, 22.0, "Einrasten an", RasterWahl::default());
            zeile(ui, 56.0, "Einrasten aus", RasterWahl { an: false, ..Default::default() });
            zeile(ui, 90.0, "an, Wert 1/8 T", RasterWahl { wert: Raster::AchtelTriole, an: true });
        });
    hh.step();
    hh.step();
    let img = hh.render().unwrap();
    let ziel = aus.join(format!("magnet-{b}x{h}@{ppp}.png"));
    img.save(&ziel).unwrap();
    println!("{}", ziel.display());
}

/// Maus in den Randstreifen einer Bildlaufleiste stellen und warten, bis sie erscheint (af-09).
fn rand_anfahren(hh: &mut Harness<App>, p: egui::Pos2) {
    hh.event(Event::PointerMoved(p));
    for _ in 0..(osynth::widgets::BILDLAUF_RAND_VERZUG * 60.0) as usize + 4 {
        hh.step();
    }
}

fn rad(hh: &mut Harness<App>, p: egui::Pos2, delta: egui::Vec2, mods: Modifiers) {
    hh.event(Event::PointerMoved(p));
    hh.event(Event::ModifiersChanged(mods));
    hh.event(Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: mods });
    // geglättetes Rad auslaufen lassen
    for _ in 0..24 {
        hh.step();
    }
    hh.event(Event::ModifiersChanged(Modifiers::NONE));
    hh.step();
}

/// af-09: Bildlaufleisten über der Fläche. Die Szenen scrollen wie ein Nutzer mit dem Rad
/// (beide Leisten erscheinen) und stellen die Maus auf eine Leiste (Griff breiter, mit Bahn);
/// `…-aus` wartet danach, bis beide ausgeblendet sind.
fn bildlauf_szene(hh: &mut Harness<App>, szene: &str, klick: &dyn Fn(&mut Harness<App>, &str)) {
    let aus = szene.ends_with("-aus");
    let auf_leiste = if szene.starts_with("bildlauf-pianoroll") {
        pianoroll_szene(hh, klick);
        let g = hh.state().pianoroll().gitter();
        // waagrecht hineinzoomen (Strg+Rad), dann nach rechts und unten scrollen
        rad(hh, g.center(), vec2(0.0, 2.0), ctrl());
        rad(hh, g.center(), vec2(-2.0, -1.0), Modifiers::NONE);
        let (_, s) = hh.state().pianoroll().bildlauf_lage();
        egui::pos2(s.center().x, s.min.y + s.height() * 0.62)
    } else {
        // Demo „Nachtfahrt“: hineinzoomen, dann nach rechts und unten scrollen
        for _ in 0..2 {
            taste(hh, Key::ArrowRight, ctrl());
            taste(hh, Key::ArrowDown, ctrl());
        }
        let (w, s) = hh.state().arrangement().bildlauf_lage();
        let mitte = egui::pos2(w.center().x, s.center().y);
        rad(hh, mitte, vec2(-3.0, -1.0), Modifiers::NONE);
        egui::pos2(w.min.x + w.width() * 0.62, w.center().y)
    };
    if aus {
        hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
        for _ in 0..((osynth::widgets::BILDLAUF_STEHZEIT + osynth::widgets::BILDLAUF_BLENDE) * 60.0) as usize + 12 {
            hh.step();
        }
    } else {
        // beide Leisten sind vom Scrollen noch da; die Maus auf einer: Griff breiter, mit Bahn
        hh.event(Event::PointerMoved(auf_leiste));
        for _ in 0..3 {
            hh.step();
        }
    }
}

fn maus(hh: &mut Harness<App>, p: egui::Pos2, an: bool) {
    hh.event(Event::PointerMoved(p));
    hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: an, modifiers: Modifiers::NONE });
    hh.step();
}

fn ziehen(hh: &mut Harness<App>, von: egui::Pos2, nach: egui::Pos2) {
    hh.event(Event::PointerMoved(von));
    hh.step();
    maus(hh, von, true);
    for i in 1..=6 {
        hh.event(Event::PointerMoved(von + (nach - von) * (i as f32 / 6.0)));
        hh.step();
    }
    maus(hh, nach, false);
    hh.step();
}

fn taste(hh: &mut Harness<App>, key: Key, mods: Modifiers) {
    for gedrueckt in [true, false] {
        hh.event(Event::Key { key, physical_key: None, pressed: gedrueckt, repeat: false, modifiers: mods });
        hh.step();
    }
}

/// MIDI-Clip über vier Takte mit einer Bassfigur, Anschläge mit dem Stift in der
/// Anschlag-Spur gezeichnet, drei Noten gewählt.
fn pianoroll_szene(hh: &mut Harness<App>, klick: &dyn Fn(&mut Harness<App>, &str)) {
    klick(hh, "Linksklick-Werkzeug");
    klick(hh, "Stift");
    let r = hh.state().arrangement().spur_lage(0).expect("Spur");
    let (a, e) = (hh.state().arrangement().x_von(0.05), hh.state().arrangement().x_von(15.95));
    ziehen(hh, egui::pos2(a, r.center().y), egui::pos2(e, r.center().y));
    klick(hh, "Linksklick-Werkzeug");
    klick(hh, "Zeiger");
    taste(hh, Key::P, Modifiers::NONE);
    klick(hh, "Stift: Noten zeichnen");
    // Fokus in den Editor (Klick in die Klaviatur-Ecke), senkrecht herauszoomen, damit die
    // Figur auch auf 1920 × 1080 ganz ins Bild passt
    let g = hh.state().pianoroll().gitter();
    hh.event(Event::PointerMoved(egui::pos2(g.min.x - 30.0, g.min.y - 12.0)));
    maus(hh, egui::pos2(g.min.x - 30.0, g.min.y - 12.0), true);
    maus(hh, egui::pos2(g.min.x - 30.0, g.min.y - 12.0), false);
    taste(hh, Key::ArrowUp, Modifiers::COMMAND);
    taste(hh, Key::ArrowUp, Modifiers::COMMAND);
    let takt: [(u8, f64, f64); 12] = [
        (60, 0.0, 0.5), (63, 0.5, 0.5), (60, 1.0, 0.5), (67, 1.5, 0.25), (60, 1.75, 0.25), (65, 2.0, 0.5),
        (60, 2.5, 0.5), (63, 3.0, 1.0), (58, 4.0, 0.5), (60, 4.5, 0.5), (67, 6.0, 1.0), (65, 7.0, 1.0),
    ];
    for wdh in [0.0, 8.0] {
        for &(t, s, l) in &takt {
            let a = hh.state().pianoroll().punkt(t, wdh + s + 0.02);
            let e = hh.state().pianoroll().punkt(t, wdh + s + l - 0.02);
            ziehen(hh, a, e);
        }
    }
    // alles zeigen (Strg+A, Z), dann Anschläge als zwei Bögen mit dem Stift
    taste(hh, Key::A, Modifiers::COMMAND);
    taste(hh, Key::Z, Modifiers::NONE);
    let sp = hh.state().pianoroll().anschlagspur().expect("Anschlag-Spur");
    for (s0, v0, s1, v1) in [(0.0, 118u8, 3.9, 58u8), (4.0, 70, 7.9, 122), (8.0, 112, 11.9, 64), (12.0, 80, 15.9, 104)] {
        let x = |s: f64| sp.rect.min.x + sp.achse.x(sp.clip_pos + s);
        ziehen(hh, egui::pos2(x(s0) + 1.0, sp.y(v0)), egui::pos2(x(s1), sp.y(v1)));
    }
    klick(hh, "Zeiger: auswählen, verschieben, Länge am rechten Rand, Alt kopiert, Doppelklick legt Note an");
    taste(hh, Key::Escape, Modifiers::NONE);
    // drei Noten wählen (Umschalt-Klick)
    for (i, (t, s)) in [(67u8, 1.6), (60, 1.8), (65, 2.2)].into_iter().enumerate() {
        let p = hh.state().pianoroll().punkt(t, s);
        let m = if i == 0 { Modifiers::NONE } else { Modifiers::SHIFT };
        hh.event(Event::ModifiersChanged(m));
        hh.event(Event::PointerMoved(p));
        hh.step();
        hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: m });
        hh.step();
        hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: m });
        hh.step();
        hh.event(Event::ModifiersChanged(Modifiers::NONE));
        hh.step();
        hh.step();
    }
    hh.event(Event::PointerMoved(egui::pos2(5.0, 300.0)));
    for _ in 0..4 {
        hh.step();
    }
}

/// Klick mit Pause dahinter (kein Doppelklick mit dem nächsten).
fn klick_bei(hh: &mut Harness<App>, p: egui::Pos2, mods: Modifiers) {
    hh.event(Event::ModifiersChanged(mods));
    hh.event(Event::PointerMoved(p));
    hh.step();
    hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: mods });
    hh.step();
    hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: mods });
    hh.step();
    hh.event(Event::ModifiersChanged(Modifiers::NONE));
    for _ in 0..14 {
        hh.step();
    }
}

/// Regler-Bereich der Pianoroll (OSY-24) über der Bassfigur aus [`pianoroll_szene`]: Pitchbend
/// mit dem Zeiger gesetzt, Modulation und Sustain mit dem Stift gezeichnet.
fn regler_szene(hh: &mut Harness<App>, klick: &dyn Fn(&mut Harness<App>, &str), szene: &str) {
    use osynth::reglerspur::{Flaeche, MENUE_TIPP};
    taste(hh, Key::Escape, Modifiers::NONE);
    let waehlen = |hh: &mut Harness<App>, name: &str| -> Flaeche {
        klick(hh, MENUE_TIPP);
        klick(hh, name);
        for _ in 0..3 {
            hh.step();
        }
        hh.state().pianoroll().reglerflaeche().expect("Regler-Bereich")
    };
    let ort = |fl: &Flaeche, zeit: f64, anteil: f32| egui::pos2(fl.x(zeit), fl.rect.max.y - fl.rect.height() * anteil);
    // Sustain: Pedal über die Figuren, mit dem Stift in der oberen Hälfte gezogen
    let pedal = |hh: &mut Harness<App>| {
        let fl = waehlen(hh, "Sustain (CC 64)");
        klick(hh, "Stift: Noten zeichnen");
        for (a, e) in [(0.0, 1.75), (2.0, 3.5), (4.0, 5.5), (6.0, 7.75), (8.0, 9.75), (10.0, 11.5), (12.0, 13.5), (14.0, 15.75)] {
            ziehen(hh, ort(&fl, a, 0.8), ort(&fl, e, 0.8));
            ziehen(hh, ort(&fl, e, 0.8), ort(&fl, e, 0.15));
            for _ in 0..14 {
                hh.step();
            }
        }
        klick(hh, "Zeiger: auswählen, verschieben, Länge am rechten Rand, Alt kopiert, Doppelklick legt Note an");
    };
    // Pitchbend: einzelne Punkte mit dem Zeiger (Klick setzt), Mitte = 0,5
    let bend = |hh: &mut Harness<App>| {
        let fl = waehlen(hh, "Pitchbend");
        for (t, a) in [(0.0, 0.5), (1.5, 0.5), (1.75, 0.82), (2.5, 0.5), (4.0, 0.5), (5.5, 0.5), (6.0, 0.18), (7.0, 0.18), (8.0, 0.5), (9.5, 0.5), (9.75, 0.9), (11.0, 0.62), (12.0, 0.5), (14.0, 0.5), (15.0, 0.3), (16.0, 0.5)] {
            klick_bei(hh, ort(&fl, t, a), Modifiers::NONE);
        }
        fl
    };
    match szene {
        "regler-sustain" => pedal(hh),
        "regler-modulation" => {
            let fl = waehlen(hh, "Modulation (CC 1)");
            klick(hh, "Stift: Noten zeichnen");
            // ein Zug: langsam auf, Welle, ab
            let weg: Vec<egui::Pos2> = (0..=160)
                .map(|i| {
                    let t = i as f64 * 0.1;
                    let a = 0.5 - 0.42 * (t * std::f64::consts::PI / 8.0).cos() + 0.06 * (t * 2.4).sin();
                    ort(&fl, t.min(15.98), a.clamp(0.02, 0.98) as f32)
                })
                .collect();
            hh.event(Event::PointerMoved(weg[0]));
            hh.step();
            maus(hh, weg[0], true);
            for p in &weg[1..] {
                hh.event(Event::PointerMoved(*p));
                hh.step();
            }
            maus(hh, *weg.last().unwrap(), false);
            for _ in 0..14 {
                hh.step();
            }
            klick(hh, "Zeiger: auswählen, verschieben, Länge am rechten Rand, Alt kopiert, Doppelklick legt Note an");
            taste(hh, Key::Escape, Modifiers::NONE);
        }
        "regler-menue" => {
            pedal(hh);
            bend(hh);
            taste(hh, Key::Escape, Modifiers::NONE);
            klick(hh, MENUE_TIPP);
        }
        _ => {
            let fl = bend(hh);
            // zwei Punkte wählen (Klick, Umschalt-Klick)
            klick_bei(hh, ort(&fl, 9.75, 0.9), Modifiers::NONE);
            klick_bei(hh, ort(&fl, 11.0, 0.62), Modifiers::SHIFT);
        }
    }
    if szene != "regler-menue" {
        hh.event(Event::PointerMoved(egui::pos2(5.0, 300.0)));
    }
    for _ in 0..4 {
        hh.step();
    }
}

fn serum() -> osynth::aktion::Ziehgut {
    osynth::aktion::Ziehgut::Plugin(osynth_plugin_host::PluginInfo {
        name: "Serum 2".into(),
        hersteller: "Xfer Records".into(),
        format: osynth_modell::PluginFormat::Vst3,
        pfad: "/nicht/vorhanden/Serum2.vst3".into(),
        plugin_id: "ansicht.serum".into(),
        instrument: true,
        yabridge: false,
    })
}

/// Wie aus der Leiste ziehen: drücken, Nutzlast setzen, hinziehen, gedrückt halten.
fn ziehgut_halten(hh: &mut Harness<App>, gut: osynth::aktion::Ziehgut, ziel: egui::Pos2) {
    let start = egui::pos2(30.0, ziel.y.min(600.0));
    hh.event(Event::PointerMoved(start));
    hh.event(Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    hh.step();
    egui::DragAndDrop::set_payload(&hh.ctx, gut);
    for i in 1..=8 {
        hh.event(Event::PointerMoved(start + (ziel - start) * (i as f32 / 8.0)));
        hh.step();
    }
}

/// Vier Spuren (Audio, MIDI, Audio, MIDI) und je ein paar MIDI-Clips mit dem Stift.
fn spuren_mit_clips(hh: &mut Harness<App>, klick: &dyn Fn(&mut Harness<App>, &str)) {
    klick(hh, "Spur hinzufügen");
    klick(hh, "Audiospur");
    klick(hh, "Spur hinzufügen");
    klick(hh, "MIDI-Spur");
    klick(hh, "Spur hinzufügen");
    klick(hh, "Audiospur");
    klick(hh, "Spur hinzufügen");
    klick(hh, "MIDI-Spur");
    klick(hh, "Linksklick-Werkzeug");
    klick(hh, "Stift");
    let n = hh.state().projekt().spuren.len();
    for i in 0..n {
        if hh.state().projekt().spuren[i].art != osynth_modell::SpurArt::Midi {
            continue;
        }
        for (k, schlag) in [0.0, 8.0, 16.0, 28.0].into_iter().enumerate() {
            if (i + k) % 3 == 2 {
                continue;
            }
            let a = hh.state().arrangement();
            let r = a.spur_lage(i).unwrap();
            let p = egui::pos2(a.x_von(schlag + 1.0), r.center().y);
            hh.event(Event::PointerMoved(p));
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            hh.step();
        }
    }
    klick(hh, "Linksklick-Werkzeug");
    klick(hh, "Zeiger");
    hh.event(Event::PointerMoved(egui::pos2(5.0, 300.0)));
    hh.step();
}

/// Paket K (OSY-10, OSY-11): Drums-Loop mit Einblende, Ausblende, −4,5 dB und drei
/// Wiederholungen; Keys mit Blenden; MIDI-Bass als Loop. Der Drums-Clip ist im Editor offen,
/// die Maus steht auf seinem Lautstärke-Griff (Griffe und Wert sichtbar).
fn clips_szene(hh: &mut Harness<App>) {
    use osynth_modell::{AudioClip, ClipInhalt, MidiClip, Note, Schleife, SpurArt};
    let material = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../material");
    {
        let s = hh.state_mut().sitzung_mut();
        // die MIDI-Spur aus dem Anfang weg, eigene Spuren in Ruhe aufbauen
        s.projekt.spuren.clear();
        let drums = s.sample_importieren(&material.join("drums_120bpm.wav")).expect("drums");
        let keys = s.sample_importieren(&material.join("keys_120bpm.wav")).expect("keys");
        let p = &mut s.projekt;
        let mut a = AudioClip::neu(drums.sample);
        a.quell_tempo = drums.tempo_vorschlag;
        a.modus = drums.modus_vorschlag;
        a.einblenden = 1.0;
        a.ausblenden = 3.0;
        a.pegel_db = -4.5;
        let laenge = drums.dauer_s * drums.tempo_vorschlag.unwrap_or(120.0) / 60.0;
        let d = p.spur_hinzufuegen("Drums", SpurArt::Audio);
        d.farbe = 1;
        d.clip_hinzufuegen("Drums", 4.0, laenge * 3.0, ClipInhalt::Audio(a)).schleife = Some(Schleife { laenge, versatz: 0.0 });
        let mut k = AudioClip::neu(keys.sample);
        k.quell_tempo = keys.tempo_vorschlag;
        k.modus = keys.modus_vorschlag;
        k.einblenden = 2.0;
        k.ausblenden = 4.0;
        k.pegel_db = 2.0;
        let kl = keys.dauer_s * keys.tempo_vorschlag.unwrap_or(120.0) / 60.0;
        let ks = p.spur_hinzufuegen("Keys", SpurArt::Audio);
        ks.farbe = 6;
        ks.clip_hinzufuegen("Keys", 12.0, kl, ClipInhalt::Audio(k));
        let noten = [(0.0, 0.75, 36u8), (1.0, 0.5, 36), (1.5, 0.5, 43), (2.5, 0.5, 41), (3.0, 1.0, 39)]
            .iter()
            .map(|&(start, laenge, tonhoehe)| Note { tonhoehe, start, laenge, anschlag: 100, kanal: 0, stumm: false })
            .collect();
        let b = p.spur_hinzufuegen("Bass", SpurArt::Midi);
        b.farbe = 4;
        b.clip_hinzufuegen("Bass", 4.0, 16.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() })).schleife = Some(Schleife { laenge: 4.0, versatz: 0.0 });
    }
    for _ in 0..5 {
        hh.step();
    }
    let cr = {
        let app = hh.state();
        let c = &app.projekt().spuren[0].clips[0];
        let spur = app.arrangement().spur_lage(0).expect("Spur");
        let a = app.arrangement();
        egui::Rect::from_min_max(egui::pos2(a.x_von(c.position) + 1.0, spur.min.y + 4.0), egui::pos2(a.x_von(c.position + c.laenge) - 1.0, spur.max.y - 5.0))
    };
    // Doppelklick in den Clip öffnet den Editor (Abstand zu den Klicks davor, sonst Dreifachklick)
    for _ in 0..30 {
        hh.step();
    }
    let mitte = egui::pos2(cr.min.x + 40.0, cr.max.y - 8.0);
    for _ in 0..2 {
        for an in [true, false] {
            hh.event(Event::PointerMoved(mitte));
            hh.event(Event::PointerButton { pos: mitte, button: PointerButton::Primary, pressed: an, modifiers: Modifiers::NONE });
            hh.step();
        }
    }
    // Wellenformen laden im Hintergrund
    let t = std::time::Instant::now();
    while t.elapsed() < std::time::Duration::from_millis(1500) {
        hh.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // Maus auf den Lautstärke-Griff (oben in der Mitte des Clipkörpers)
    let griff = egui::pos2(cr.center().x, cr.min.y + osynth::clipgriffe::kopf_h(cr));
    hh.event(Event::PointerMoved(griff));
    for _ in 0..3 {
        hh.step();
    }
}

/// Flex Time (OSY-55): Drum-Loop mit Flex an, Snare auf Schlag 2 um 40 ms nach hinten
/// (Anker an der Hi-Hat davor und der Achtel danach), Editor offen, Maus in der oberen Hälfte
/// (Vorschau). Mit `ziehen` hält die Maus den Snare-Marker und zieht ihn auf die nächste
/// Sechzehntel.
fn flex_szene(hh: &mut Harness<App>, ziehen: bool) {
    use osynth_modell::{AudioClip, ClipInhalt, FlexMarker, SpurArt};
    let material = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../material");
    let tr = osynth::flex::berechnen(&material.join("drums_120bpm.wav")).expect("Transienten");
    let snare = tr.stellen.iter().position(|(s, _)| (s - 0.5).abs() < 0.01).expect("Snare");
    let (vor, mitte, nach) = (tr.stellen[snare - 1].0, tr.stellen[snare].0, tr.stellen[snare + 2].0);
    {
        let s = hh.state_mut().sitzung_mut();
        s.projekt.spuren.clear();
        let drums = s.sample_importieren(&material.join("drums_120bpm.wav")).expect("drums");
        let p = &mut s.projekt;
        let mut a = AudioClip::neu(drums.sample);
        a.quell_tempo = drums.tempo_vorschlag;
        a.modus = drums.modus_vorschlag;
        a.flex = true;
        a.flex_marker = vec![
            FlexMarker { quelle_s: vor, ziel_s: vor },
            FlexMarker { quelle_s: mitte, ziel_s: mitte + 0.04 },
            FlexMarker { quelle_s: nach, ziel_s: nach },
        ];
        let laenge = drums.dauer_s * drums.tempo_vorschlag.unwrap_or(120.0) / 60.0;
        let d = p.spur_hinzufuegen("Drums", SpurArt::Audio);
        d.farbe = 1;
        d.clip_hinzufuegen("Drums", 4.0, laenge, ClipInhalt::Audio(a));
    }
    for _ in 0..30 {
        hh.step();
    }
    let cr = {
        let app = hh.state();
        let c = &app.projekt().spuren[0].clips[0];
        let spur = app.arrangement().spur_lage(0).expect("Spur");
        let a = app.arrangement();
        egui::Rect::from_min_max(egui::pos2(a.x_von(c.position) + 1.0, spur.min.y + 4.0), egui::pos2(a.x_von(c.position + c.laenge) - 1.0, spur.max.y - 5.0))
    };
    let mitte_clip = egui::pos2(cr.min.x + 40.0, cr.max.y - 8.0);
    for _ in 0..2 {
        for an in [true, false] {
            hh.event(Event::PointerMoved(mitte_clip));
            hh.event(Event::PointerButton { pos: mitte_clip, button: PointerButton::Primary, pressed: an, modifiers: Modifiers::NONE });
            hh.step();
        }
    }
    // Wellenform und Transienten laden im Hintergrund
    let t = std::time::Instant::now();
    while t.elapsed() < std::time::Duration::from_millis(2000) {
        hh.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let (er, x_marker, px) = {
        let app = hh.state();
        let ed = app.audio_editor();
        let c = &app.projekt().spuren[0].clips[0];
        let er = ed.clip_rect(ed.letzte_flaeche, c.position, c.laenge);
        let px = ed.achse.px_pro_schlag as f32;
        (er, er.min.x + ((mitte + 0.04) / 0.5) as f32 * px, px)
    };
    if ziehen {
        let von = egui::pos2(x_marker, er.min.y + 20.0);
        hh.event(Event::PointerMoved(von));
        hh.step();
        hh.event(Event::PointerButton { pos: von, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        hh.step();
        for i in 1..=6 {
            hh.event(Event::PointerMoved(von + egui::vec2(0.2 * px * i as f32 / 6.0, 0.0)));
            hh.step();
        }
    } else {
        // Maus über der oberen Hälfte nahe der Hi-Hat bei 1,25 s: Vorschau auf Marker und Anker
        let p = egui::pos2(er.min.x + (1.25 / 0.5) as f32 * px + 3.0, er.min.y + 20.0);
        hh.event(Event::PointerMoved(p));
        for _ in 0..3 {
            hh.step();
        }
    }
}

/// Bibliothek mit erzeugten Samples (Sinus mit Hüllkurve) und Plugin-Ordnern. Setzt
/// `OSYNTH_BIBLIOTHEK`, damit die App genau diese öffnet.
fn bibliothek_anlegen(wurzel: &std::path::Path) -> PathBuf {
    use osynth::testaudio;
    let _ = std::fs::remove_dir_all(wurzel);
    // SAFETY: am Anfang von `main`, bevor weitere Threads laufen
    unsafe { std::env::set_var(osynth::bibliothek::UMGEBUNG, wurzel) };
    let b = osynth::bibliothek::Bibliothek::oeffnen(wurzel).unwrap();
    let rate = 48_000u32;
    let ton = |hz: f32, abkling: f32| {
        move |i: usize| {
            let t = i as f32 / rate as f32;
            let x = (t * hz * std::f32::consts::TAU).sin() * (-t * abkling).exp() * 0.5;
            (x, x)
        }
    };
    let dateien: [(&str, &str, f64, f32); 14] = [
        ("Kicks", "Kick_808_Long.wav", 1.2, 50.0),
        ("Kicks", "Kick_Punch_A.wav", 0.4, 60.0),
        ("Kicks", "Kick_Tight.wav", 0.3, 70.0),
        ("Kicks", "Kick_Sub_C.flac", 0.9, 45.0),
        ("Snares und Claps", "Snare_Rim.wav", 0.3, 220.0),
        ("Snares und Claps", "Clap_Wide.wav", 0.5, 900.0),
        ("Hi-Hats und Becken", "Hat_Closed.wav", 0.1, 6000.0),
        ("Hi-Hats und Becken", "Ride_Bell.wav", 2.1, 3200.0),
        ("Bass", "Sub Bass C.wav", 1.5, 65.0),
        ("Synths", "Pad_Warm_Am.wav", 4.0, 220.0),
        ("Loops", "Drums 120bpm.wav", 4.0, 110.0),
        ("FX", "Riser_8bars.wav", 8.0, 400.0),
        ("Vocals", "Vox_Hey.wav", 0.6, 300.0),
        ("Ablage", "Perc_Shaker.wav", 0.2, 5000.0),
    ];
    for (ordner, name, sek, hz) in dateien {
        let ziel = b.samples().join(ordner).join(name);
        let n = (sek * rate as f64) as usize;
        if name.ends_with(".flac") {
            testaudio::flac(&ziel, rate, n, ton(hz, 3.0));
        } else {
            testaudio::wav(&ziel, rate, n, ton(hz, 3.0));
        }
    }
    // Realistische rhythmische 2-Takt-Drum-Loop-Welle (120 BPM, 4 s, 8 Schläge) für die Vorschau
    let loop_pfad = b.samples().join("Loops/Drums_120bpm_Am.wav");
    testaudio::wav(&loop_pfad, rate, rate as usize * 4, move |i| {
        let t = i as f32 / rate as f32;
        let schlag_t = t % 0.5;
        let beat = (t / 0.5) as usize % 4;
        let env = (-schlag_t * if beat % 2 == 0 { 11.0 } else { 18.0 }).exp();
        let hz = if beat % 2 == 0 { 65.0 + 120.0 * (-schlag_t * 30.0).exp() } else { 220.0 };
        let hat_t = t % 0.25;
        let hat = ((t * 7300.0 * std::f32::consts::TAU).sin() * (-hat_t * 45.0).exp()) * 0.28;
        let x = ((t * hz * std::f32::consts::TAU).sin() * env * if beat == 0 { 0.85 } else { 0.65 } + hat).clamp(-0.95, 0.95);
        (x, x)
    });
    let synth_loop = b.samples().join("Loops/Synth_124bpm_Dm.wav");
    let synth_n = (8.0 * 60.0 / 124.0 * rate as f64).round() as usize;
    testaudio::wav(&synth_loop, rate, synth_n, move |i| {
        let t = i as f32 / rate as f32;
        let env = 0.45 + 0.35 * (t * 4.0 * std::f32::consts::TAU).sin().abs();
        let x = ((t * 293.66 * std::f32::consts::TAU).sin() * 0.5 + (t * 440.0 * std::f32::consts::TAU).sin() * 0.3) * env;
        (x, x)
    });
    b.ordner_anlegen(std::path::Path::new(""), Some("Eigene Loops")).unwrap();
    // Plugin-Ordner mit den ersten gefundenen Plugins (nur Einträge)
    let plugins = osynth_plugin_host::suchen();
    b.plugin_ordner_anlegen(Some("Synths")).unwrap();
    b.plugin_ordner_anlegen(Some("Mix")).unwrap();
    for i in plugins.iter().filter(|i| i.instrument).take(2) {
        b.plugin_einsortieren("Synths", &i.plugin_id).unwrap();
    }
    for i in plugins.iter().filter(|i| !i.instrument).take(3) {
        b.plugin_einsortieren("Mix", &i.plugin_id).unwrap();
    }
    wurzel.to_path_buf()
}

/// Pro-C 3 (oder das Test-Plugin) hinter Serum 2 auf „Bass“, Sidechain von „Kick“ (vor dem
/// Fader); mit `zwei` zusätzlich „Snare & Clap“ nach dem Fader. Wartet, bis das Plugin geladen
/// ist und seinen Neben-Eingang gemeldet hat.
fn sidechain_szene(hh: &mut Harness<App>, zwei: bool) {
    use osynth_modell::{Abgriff, PluginFormat, SidechainQuelle};
    let pro_c = "~/.vst3/yabridge/FabFilter Pro-C 3.vst3";
    let test = std::env::current_exe().unwrap().ancestors().nth(2).unwrap().join("libosynth_testplugin.so");
    let (format, pfad, id, name, hersteller) = if osynth_engine::heim_aufloesen(pro_c).exists() {
        (PluginFormat::Vst3, pro_c.to_string(), String::new(), "Pro-C 3", "FabFilter")
    } else {
        (PluginFormat::Clap, test.to_string_lossy().to_string(), "osynth.test.ducker".to_string(), "Ducker", "OSYNTH Test")
    };
    let mut comp = String::new();
    hh.state_mut().einstellen(|p, auswahl, reiter| {
        let id_von = |n: &str| p.spur_nach_name(n).map(|s| s.id.clone()).unwrap_or_default();
        let (kick, snare) = (id_von("Kick"), id_von("Snare & Clap"));
        let bass = p.spuren.iter_mut().find(|s| s.name == "Bass").expect("Bass");
        let g = bass.kanal.plugin_hinzufuegen(format, &pfad, &id, name);
        g.hersteller = hersteller.into();
        g.sidechain.push(SidechainQuelle { kanal: kick, abgriff: Abgriff::VorFader });
        if zwei {
            g.sidechain.push(SidechainQuelle { kanal: snare, abgriff: Abgriff::NachFader });
        }
        comp = g.id.clone();
        auswahl.spur = Some(bass.id.clone());
        auswahl.bus = None;
        *reiter = osynth::zustand::UntenReiter::Geraete;
    });
    let t0 = std::time::Instant::now();
    while !hh.state().status().neben_eingaenge.iter().any(|(i, v)| *i == comp && !v.is_empty()) {
        if t0.elapsed() > std::time::Duration::from_secs(90) {
            eprintln!("{name} hat keinen Neben-Eingang gemeldet");
            break;
        }
        hh.step();
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    for _ in 0..6 {
        hh.step();
    }
}

/// OSY-21: Demo „Nachtfahrt“ mit Automation auf „Bass“ (Lautstärke, ein Plugin-Parameter) und
/// „Kick“ (Stumm), „Pad“ auf Touch, Master mit einer Fahrt. Taste A blendet die Unterspuren ein.
fn automation_szene(hh: &mut Harness<App>, szene: &str, klick: &dyn Fn(&mut Harness<App>, &str)) {
    use osynth_modell::{AutomationsModus, AutomationsZiel, Kurvenform, Parameter, Punkt, Skala};
    let db = |x: f64| Skala::Pegel.normiert(x);
    hh.state_mut().einstellen(|p, auswahl, reiter| {
        let takt = p.taktart.schlaege_pro_takt();
        // Demo zählt in Takten ab 1: Takt n beginnt bei (n − 1) · takt
        let t = |n: f64| (n - 1.0) * takt;
        if let Some(bass) = p.spuren.iter_mut().find(|s| s.name == "Bass") {
            let plugin = bass.kanal.geraete.first_mut().map(|g| {
                if !g.parameter.iter().any(|q| q.id == 206) {
                    g.parameter.push(Parameter { id: 206, name: "Filter Cutoff".into(), wert: 0.62 });
                }
                g.id.clone()
            });
            let a = &mut bass.kanal.automation;
            a.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![
                Punkt::neu(t(9.0), db(-4.8)),
                Punkt::neu(t(15.0), db(-4.8)),
                Punkt::neu(t(16.9), db(-14.0)),
                Punkt::neu(t(17.0), db(-2.0)),
                Punkt::neu(t(23.0), db(-2.0)),
                Punkt::neu(t(25.0), db(-9.0)),
            ];
            if let Some(plugin) = plugin {
                a.kurve_oder_neu(&AutomationsZiel::Parameter { plugin, param: 206 }).punkte = vec![
                    Punkt { schlag: t(9.0), wert: 0.12, form: Kurvenform::Bogen { biegung: 0.7 } },
                    Punkt::neu(t(17.0), 0.9),
                    Punkt { schlag: t(17.0), wert: 0.12, form: Kurvenform::Bogen { biegung: 0.7 } },
                    Punkt::neu(t(25.0), 0.95),
                ];
            }
            auswahl.spur = Some(bass.id.clone());
        }
        if let Some(pad) = p.spuren.iter_mut().find(|s| s.name == "Pad") {
            pad.kanal.automation.modus = AutomationsModus::Touch;
        }
        if let Some(kick) = p.spuren.iter_mut().find(|s| s.name == "Kick") {
            kick.kanal.automation.modus = AutomationsModus::Aus;
        }
        p.master.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![Punkt::neu(t(29.0), db(0.0)), Punkt::neu(t(33.0), db(-60.0))];
        if szene == "automation-mixer" {
            *reiter = osynth::zustand::UntenReiter::Mixer;
        }
    });
    for _ in 0..3 {
        hh.step();
    }
    if szene == "automation-plus-alternative" {
        hh.state_mut().arrangement_mut().automation_mut().plus_zeile = osynth::automation::unterspuren::PlusZeile::Immer;
    }
    if szene != "automation-aus" {
        hh.event(Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
        hh.step();
        hh.event(Event::Key { key: Key::A, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
    }
    // Zusammenspiel mit der globalen Spur (OSY-23): Tempo-Spur und Unterspuren zugleich
    if szene == "automation-tempo" {
        {
            let p = &mut hh.state_mut().sitzung_mut().projekt;
            let t = p.tempo;
            p.tempo_punkte = vec![osynth_modell::TempoPunkt { schlag: 32.0, bpm: t + 12.0, rampe: false }, osynth_modell::TempoPunkt { schlag: 64.0, bpm: t - 20.0, rampe: true }];
            p.taktwechsel = vec![osynth_modell::Taktwechsel { takt: 13, zaehler: 7, nenner: 8 }, osynth_modell::Taktwechsel { takt: 15, zaehler: 4, nenner: 4 }];
        }
        for gedrueckt in [true, false] {
            hh.event(Event::Key { key: Key::G, physical_key: None, pressed: gedrueckt, repeat: false, modifiers: Modifiers::NONE });
            hh.step();
        }
    }
    for _ in 0..4 {
        hh.step();
    }
    match szene {
        "automation-parameter" => {
            // „+ Parameter“ unter „Bass“
            let lagen = hh.state().arrangement().automation().lagen().to_vec();
            let bass = hh.state().projekt().spuren.iter().position(|s| s.name == "Bass").unwrap_or(0);
            if let Some(l) = lagen.iter().find(|l| l.spur == bass && l.ziel.is_none()) {
                let m = egui::pos2(l.kopf.min.x + 60.0, l.kopf.center().y);
                hh.event(Event::PointerMoved(m));
                hh.event(Event::PointerButton { pos: m, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                hh.step();
                hh.event(Event::PointerButton { pos: m, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            }
            // Parameterliste von Serum 2 kommt aus dem Plugin-Prozess
            let t = std::time::Instant::now();
            while t.elapsed() < std::time::Duration::from_millis(2500) {
                hh.step();
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        }
        "automation-modus" => {
            // erstes Modusfeld mit „Read“: Spurkopf von „Snare & Clap“ (die Spurköpfe stehen vor dem Mixer)
            hh.step();
            let m = hh.query_all_by_label("Automation: Read").next().map(|n| n.rect().center()).expect("Modusfeld");
            hh.event(Event::PointerMoved(m));
            hh.event(Event::PointerButton { pos: m, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: m, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            let _ = klick;
        }
        _ => {
            // Maus auf einen Punkt der Lautstärke-Kurve: Marke mit dem Wert
            let lagen = hh.state().arrangement().automation().lagen().to_vec();
            if let Some(l) = lagen.iter().find(|l| l.ziel == Some(AutomationsZiel::Lautstaerke)) {
                let a = hh.state().arrangement();
                let takt = hh.state().projekt().taktart.schlaege_pro_takt();
                let m = egui::pos2(a.x_von(22.0 * takt), osynth::automation::kurvenpunkte::y_von(egui::Rect::from_min_max(l.flaeche.min, egui::pos2(l.flaeche.max.x, l.flaeche.max.y - 1.0)), db(-2.0)));
                if szene == "automation" {
                    hh.event(Event::PointerMoved(m));
                } else {
                    hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
                }
            }
        }
    }
    for _ in 0..4 {
        hh.step();
    }
}

/// OSY-23: Demo-Projekt mit Tempo-Karte (Sprung, Rampe) und Taktartwechseln, globale Spur mit G.
fn tempo_szene(hh: &mut Harness<App>, szene: &str) {
    use osynth::tempospur::Punkt;
    use osynth_modell::{Taktwechsel, TempoPunkt};
    {
        let p = &mut hh.state_mut().sitzung_mut().projekt;
        let t = p.tempo;
        p.tempo_punkte = vec![
            TempoPunkt { schlag: 32.0, bpm: t + 12.0, rampe: false },
            TempoPunkt { schlag: 48.0, bpm: t + 12.0, rampe: false },
            TempoPunkt { schlag: 64.0, bpm: t - 28.0, rampe: true },
            TempoPunkt { schlag: 80.0, bpm: t, rampe: false },
        ];
        // Takt 13 und 14 in 7/8, danach wieder 4/4
        p.taktwechsel = vec![Taktwechsel { takt: 13, zaehler: 7, nenner: 8 }, Taktwechsel { takt: 15, zaehler: 4, nenner: 4 }];
    }
    hh.step();
    if szene != "tempo-aus" {
        for gedrueckt in [true, false] {
            hh.event(Event::Key { key: Key::G, physical_key: None, pressed: gedrueckt, repeat: false, modifiers: Modifiers::NONE });
            hh.step();
        }
    }
    for _ in 0..4 {
        hh.step();
    }
    let arr = hh.state().arrangement();
    let achse = arr.achse;
    let punkt = arr.tempospur.punkt_lage(hh.state().projekt(), &achse, Punkt::Index(2));
    let takt = arr.tempospur.takt_lage(hh.state().projekt(), &achse, 13);
    match (szene, punkt) {
        ("tempo", Some(q)) => hh.event(Event::PointerMoved(q)),
        ("tempo-menue", Some(q)) => {
            hh.event(Event::PointerMoved(q));
            hh.step();
            for pressed in [true, false] {
                hh.event(Event::PointerButton { pos: q, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
                hh.step();
            }
            hh.event(Event::PointerMoved(q + vec2(60.0, 62.0)));
        }
        ("tempo-taktart", _) => {
            hh.event(Event::PointerMoved(takt));
            hh.step();
            maus(hh, takt, true);
            maus(hh, takt, false);
            hh.event(Event::PointerMoved(takt + vec2(40.0, 60.0)));
        }
        _ => hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0))),
    }
    for _ in 0..5 {
        hh.step();
    }
}
