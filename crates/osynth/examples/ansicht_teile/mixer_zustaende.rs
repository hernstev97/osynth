//! Paket M (UI-Feinschliff, Auftrag 0286): Zustände von Mixer und Geräte-Kette, die das
//! Demo-Projekt nicht zeigt. Gezeichnet wird nur der untere Bereich (Mixer oder Geräte-Kette)
//! an seinem Platz im Fenster, mit ausgedachtem `Status` (Pegel, Lautheit, Plugin-Zustände).
//! Die Engine ist der Platzhalter ohne Audio-Gerät: nie hörbar.
//!
//! Szenen: `m-zustaende` (ausgesteuert und übersteuert, Solo/Stumm, Kanal gewählt, Sends
//! belegt, lange Namen, Plugin abgestürzt und umgangen, Lautheit mit Verlauf), `m-schutz`
//! (dasselbe, Ausgangsschutz ausgelöst), `m-wenige` (drei Kanäle: breite Felder rechts),
//! `m-viele` (24 Kanäle, gescrollt wird nicht), `m-ohne-returns` (kein Return-Bus),
//! `m-hover-insert` (Maus über einem belegten Insert), `m-menue-name` (Kontextmenü am Namen
//! eines Busses), `m-menue-ausgang`, `m-menue-insert`, `m-menue-send`, `m-menue-bus-neu`
//! (Rechtsklick in die freie Fläche), `m-kette` (Geräte-Kette: Instrument mit acht Makros,
//! lange Namen, Fehler, Neustart, umgangen), `m-kette-menue` (Kontextmenü am Gerätekopf),
//! `m-kette-makro` (Menü „+ Makro“), `m-kette-eingefroren`.
use eframe::egui::{self, Event, Modifiers, PointerButton, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::zustand::Auswahl;
use osynth::{geraete, mixer, theme};
use osynth_engine::{Engine, Konfig, Pegel, PluginZustand, Schutz, Status};
use osynth_modell::{Ausgang, Makro, Parameter, Plugin, PluginFormat, Projekt, Send, SpurArt, neue_id};

struct Z {
    projekt: Projekt,
    engine: Engine,
    auswahl: Auswahl,
    status: Status,
    kette: bool,
    bild: u32,
    flaeche: Rect,
}

fn plugin(name: &str, format: PluginFormat, instrument: bool) -> Plugin {
    Plugin {
        id: neue_id("pl"),
        name: name.into(),
        hersteller: if name.starts_with("Serum") { "Xfer Records".into() } else { "Beispiel".into() },
        format,
        pfad: String::new(),
        plugin_id: name.to_lowercase(),
        instrument,
        umgangen: false,
        zustand: None,
        makros: Vec::new(),
        parameter: Vec::new(),
        sidechain: Vec::new(),
        eigen: None,
    }
}

/// Linearer Pegel aus dBFS.
fn lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

fn projekt(szene: &str) -> (Projekt, Status) {
    let mut p = Projekt::neu("Zustände", 128.0);
    let mut st = Status { verbunden: true, abtastrate: 48000, puffer: 256, spielt: true, schutz_grenze_db: 18.0, kopfhoerer: true, kopfhoerer_deckel_db: -12.0, ..Default::default() };
    let returns = szene != "m-ohne-returns";
    let drums = p.bus_hinzufuegen("Drums Bus").id.clone();
    let (mut hall, mut delay) = (String::new(), String::new());
    if returns {
        let b = p.bus_hinzufuegen("Hall");
        b.ist_return = true;
        b.farbe = 7;
        b.kanal.lautstaerke_db = -8.0;
        hall = b.id.clone();
        let b = p.bus_hinzufuegen("Delay");
        b.ist_return = true;
        b.farbe = 5;
        b.kanal.lautstaerke_db = -10.0;
        delay = b.id.clone();
    }
    // Name, Art, Farbe, dB, Pan, Pegel L/R in dBFS, Inserts
    let mut spuren: Vec<(String, SpurArt, u8, f64, f64, [f32; 2], Vec<&str>)> = vec![
        ("Kick".into(), SpurArt::Audio, 0, -3.2, 0.0, [-4.0, -4.5], vec!["Kanal-EQ", "Saturator"]),
        ("Snare & Clap".into(), SpurArt::Audio, 1, -11.5, -0.18, [-9.0, -11.0], vec!["Kanal-Werkzeug"]),
        ("Bass".into(), SpurArt::Midi, 3, 1.5, 0.0, [2.1, 1.4], vec!["Serum 2", "Kompressor", "Hall", "Delay", "Limiter"]),
    ];
    if szene != "m-wenige" {
        spuren.extend([
            ("Streicher Ensemble lang".into(), SpurArt::Midi, 4, -144.0, 1.0, [-144.0, -144.0], vec!["Vital mit sehr langem Namen", "Chorus"]),
            ("Lead".into(), SpurArt::Midi, 5, -7.4, 0.05, [-14.0, -13.0], vec!["Serum 2", "Abgestürzt", "Startet neu"]),
            ("Vocal Chop".into(), SpurArt::Audio, 6, -8.1, -1.0, [-20.0, -26.0], vec!["Tune", "Umgangen"]),
            ("FX".into(), SpurArt::Audio, 7, 6.0, 0.0, [-0.5, -1.0], vec![]),
        ]);
    }
    if szene == "m-viele" {
        for n in 0..17 {
            spuren.push((format!("Spur {}", n + 8), if n % 3 == 0 { SpurArt::Midi } else { SpurArt::Audio }, (n % 11) as u8, -6.0 - n as f64, 0.0, [-12.0 - n as f32, -13.0 - n as f32], vec![]));
        }
    }
    if matches!(szene, "m-inserts-scroll" | "m-inserts-drag" | "m-inserts-alt-kopie") {
        spuren = vec![
            ("Kick".into(), SpurArt::Audio, 0, -3.2, 0.0, [-4.0, -4.5], vec!["Kanal-EQ", "Saturator"]),
            ("Bass".into(), SpurArt::Midi, 3, -1.5, 0.0, [-5.0, -5.5], vec!["Serum 2", "Kompressor", "Kanal-EQ", "Saturator", "Delay", "Limiter"]),
            ("Lead".into(), SpurArt::Midi, 5, -6.4, 0.05, [-11.0, -10.5], vec!["Vital", "Hall", "Kanal-EQ", "Chorus", "Delay", "Limiter"]),
            ("Vocals".into(), SpurArt::Audio, 6, -4.8, 0.0, [-8.0, -8.5], vec!["De-Esser", "Kanal-EQ", "Kompressor", "Saturator", "Hall", "Limiter"]),
        ];
    }
    for (i, (name, art, farbe, db, pan, pegel, ins)) in spuren.into_iter().enumerate() {
        let s = p.spur_hinzufuegen(&name, art);
        s.farbe = farbe;
        s.kanal.lautstaerke_db = db;
        s.kanal.pan = pan;
        s.kanal.stumm = name == "Snare & Clap";
        s.kanal.solo = name == "Vocal Chop";
        s.mithoeren = name == "Vocal Chop";
        if i < 2 {
            s.kanal.ausgang = Ausgang::Bus(drums.clone());
        }
        for (j, n) in ins.iter().enumerate() {
            let mut pl = plugin(n, if *n == "Serum 2" { PluginFormat::Vst3 } else { PluginFormat::Clap }, art == SpurArt::Midi && j == 0);
            match *n {
                "Kanal-EQ" => {
                    pl = s.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq).clone();
                    s.kanal.geraete.pop();
                }
                "Kanal-Werkzeug" => {
                    pl = s.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::Werkzeug).clone();
                    s.kanal.geraete.pop();
                }
                "Abgestürzt" => st.plugins.push((pl.id.clone(), PluginZustand::Fehler("3 Abstürze in 30 s".into()))),
                "Startet neu" => st.plugins.push((pl.id.clone(), PluginZustand::Neustart)),
                "Umgangen" => pl.umgangen = true,
                _ => {}
            }
            if pl.eigen.is_none() {
                st.plugin_cpu.push((pl.id.clone(), [4.1, 0.3, 12.4, 1.2][j % 4]));
            }
            s.kanal.geraete.push(pl);
        }
        if returns && i < 6 {
            let v = [-6.0, -18.0, -144.0, -3.0, -12.0, -24.0][i];
            if v > -100.0 {
                s.kanal.sends.push(Send { id: neue_id("send"), ziel: hall.clone(), pegel_db: v, vor_fader: i == 3, aus: false });
            }
            if i % 2 == 0 {
                s.kanal.sends.push(Send { id: neue_id("send"), ziel: delay.clone(), pegel_db: -15.0, vor_fader: false, aus: i == 4 });
            }
        }
        st.pegel.push((s.id.clone(), Pegel { spitze: [lin(pegel[0]), lin(pegel[1])], rms: [lin(pegel[0] - 6.0), lin(pegel[1] - 6.0)] }));
    }
    if matches!(szene, "m-inserts-scroll" | "m-inserts-drag" | "m-inserts-alt-kopie") {
        // Aufgeklapptes Drum-Kit mit eigenen Zeilen-Kanälen (OSY-91 + OSY-95/96)
        let d = p.spur_hinzufuegen("Drums", SpurArt::Midi);
        d.farbe = 1;
        d.kanal.lautstaerke_db = -2.0;
        let sample = osynth_modell::SampleVerweis {
            datei: "drum.wav".into(),
            inhalt: osynth_modell::Inhalt::von_bytes(b"drum"),
            bytes: 4,
        };
        let did = d.id.clone();
        let (kick_id, snare_id) = {
            let kit = d.drumkit_mut().unwrap();
            kit.aufgeklappt = true;
            kit.klang_hinzufuegen("Kick", sample.clone());
            kit.klang_hinzufuegen("Snare", sample);
            for n in ["Kanal-EQ", "Transient", "Kompressor", "Saturator", "Limiter"] {
                let pl = if n == "Kanal-EQ" {
                    let g = kit.klaenge[0].kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq).clone();
                    kit.klaenge[0].kanal.geraete.pop();
                    g
                } else {
                    plugin(n, PluginFormat::Clap, false)
                };
                kit.klaenge[0].kanal.geraete.push(pl);
            }
            for n in ["Kanal-EQ", "Kompressor"] {
                let pl = if n == "Kanal-EQ" {
                    let g = kit.klaenge[1].kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq).clone();
                    kit.klaenge[1].kanal.geraete.pop();
                    g
                } else {
                    plugin(n, PluginFormat::Clap, false)
                };
                kit.klaenge[1].kanal.geraete.push(pl);
            }
            (kit.klaenge[0].id.clone(), kit.klaenge[1].id.clone())
        };
        st.pegel.push((did, Pegel { spitze: [lin(-5.0), lin(-5.4)], rms: [lin(-11.0), lin(-11.4)] }));
        st.pegel.push((kick_id, Pegel { spitze: [lin(-6.0), lin(-6.0)], rms: [lin(-12.0), lin(-12.0)] }));
        st.pegel.push((snare_id, Pegel { spitze: [lin(-9.0), lin(-9.5)], rms: [lin(-15.0), lin(-15.5)] }));
    }
    // Bass: acht Makros (breite Karte), Lead: zwei
    for (name, n) in [("Bass", 8), ("Lead", 2)] {
        if let Some(s) = p.spuren.iter_mut().find(|s| s.name == name) {
            let pl = &mut s.kanal.geraete[0];
            for (m, titel) in ["Filter", "Resonanz", "Verzerrung", "Attack", "Release", "Sub", "Breite", "Hall-Anteil lang"].iter().take(n).enumerate() {
                pl.makros.push(Makro { name: (*titel).into(), param_id: m as u32 });
                pl.parameter.push(Parameter { id: m as u32, name: (*titel).into(), wert: 0.12 + 0.11 * m as f64 });
            }
        }
    }
    for b in &p.busse {
        st.pegel.push((b.id.clone(), Pegel { spitze: [lin(-10.0), lin(-12.0)], rms: [lin(-16.0), lin(-18.0)] }));
    }
    st.pegel.push(("master".into(), Pegel { spitze: [lin(-2.0), lin(-2.6)], rms: [lin(-9.0), lin(-9.5)] }));
    st.lufs_integriert = -9.4;
    st.lufs_kurz = -8.2;
    st.true_peak_db = -0.8;
    st.lra = 5.2;
    if szene == "m-schutz" {
        st.schutz = Schutz::Ausgeloest { grund: "Pegel +19,3 dBFS von Serum 2 auf Bass".into() };
        st.schutz_ausloesungen = 3;
    }
    (p, st)
}

fn zeichnen(ui: &mut egui::Ui, z: &mut Z) {
    let voll = ui.max_rect();
    ui.painter().rect_filled(voll, 0.0, theme::app());
    // Platz des unteren Bereichs wie im Programm: Leiste 60 links, rechts und unten 6 Rand,
    // Kopfzeile des Bereichs 40
    let reiter = if z.kette { 1 } else { 0 };
    let unten_h = theme::unten_hoehe(theme::UNTEN_ANTEIL[reiter], voll.height() - theme::KOPF_H - 6.0);
    let unten = Rect::from_x_y_ranges(voll.left() + theme::LEISTE_B..=voll.right() - 6.0, voll.bottom() - 6.0 - unten_h..=voll.bottom() - 6.0);
    let inhalt = Rect::from_min_max(pos2(unten.min.x, unten.min.y + 40.0), unten.max);
    ui.painter().rect_filled(unten, 0.0, theme::head());
    z.flaeche = inhalt;
    // Verlauf der Lautheit: ruhige, erfundene Bewegung
    z.bild += 1;
    let t = z.bild as f32 * 0.25;
    z.status.lufs_kurz = -9.0 + 2.2 * (t * 0.35).sin() + 0.9 * (t * 1.3).sin();
    let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(inhalt));
    if z.kette {
        geraete::geraete(&mut kind, &mut z.projekt, &z.status, &z.engine, &mut z.auswahl);
    } else {
        mixer::mixer(&mut kind, &mut z.projekt, &z.status, &z.engine, &mut z.auswahl);
    }
}

fn maus(hh: &mut Harness<Z>, p: egui::Pos2, taste: Option<PointerButton>) {
    hh.event(Event::PointerMoved(p));
    hh.step();
    if let Some(button) = taste {
        hh.event(Event::PointerButton { pos: p, button, pressed: true, modifiers: Modifiers::NONE });
        hh.step();
        hh.event(Event::PointerButton { pos: p, button, pressed: false, modifiers: Modifiers::NONE });
    }
    for _ in 0..4 {
        hh.step();
    }
}

/// Lage einer Zeile des Kanalzugs über der Oberkante der Fader-Fläche (`Fader <Name>`).
/// Die Abstände gehören zum Raster in `mixer.rs`; `OSYNTH_M_ALT=1` nimmt die Maße vor dem
/// Feinschliff (für die Vorher-Bilder).
fn ueber_fader(hh: &Harness<Z>, name: &str, zeile: &str) -> egui::Pos2 {
    let f = hh.query_all_by_label(&format!("Fader {name}")).last().map(|n| n.rect()).unwrap_or_else(|| panic!("Fader {name} fehlt"));
    let alt = std::env::var_os("OSYNTH_M_ALT").is_some();
    let zug_mitte = f.center().x - 3.0;
    // Oberkante der Fader-Zone
    let oben = if alt { f.top() + 17.0 } else { f.top() };
    let dy = match (zeile, alt) {
        ("ausgang", true) => 23.0 + 33.0 + 23.0 + 14.0,
        ("send", true) => 23.0 + 33.0 + 23.0 + 24.0 + 30.0,
        ("ausgang", false) => 22.0 + 36.0 + 8.0 + 22.0 + 9.0,
        ("send", false) => 22.0 + 36.0 + 8.0 + 40.0 + 8.0 + 26.0,
        _ => 0.0,
    };
    let dx = if zeile == "send" { -22.0 } else { 0.0 };
    pos2(zug_mitte + dx, oben - dy)
}

pub fn bild(aus: &std::path::Path, b: f32, h: f32, ppp: f32, szene: &str) {
    let kette = szene.starts_with("m-kette");
    let (mut p, status) = projekt(szene);
    let mut auswahl = Auswahl::default();
    let wahl = if kette { "Bass" } else { "Lead" };
    if let Some(s) = p.spuren.iter().find(|s| s.name == wahl).or(p.spuren.first()) {
        mixer::KanalId::Spur(s.id.clone()).auswaehlen(&mut auswahl);
    }
    if szene == "m-kette" || szene == "m-kette-menue" {
        // dieselbe Kette mit den Zuständen der Spur „Lead“ dahinter
        let lead: Vec<Plugin> = p.spuren.iter().find(|s| s.name == "Lead").map(|s| s.kanal.geraete[1..].to_vec()).unwrap_or_default();
        let umgangen = p.spuren.iter().find(|s| s.name == "Vocal Chop").map(|s| s.kanal.geraete[1].clone());
        if let Some(s) = p.spuren.iter_mut().find(|s| s.name == "Bass") {
            s.kanal.geraete.truncate(1);
            s.kanal.geraete.extend(lead);
            s.kanal.geraete.extend(umgangen);
        }
    }
    if szene == "m-kette-eingefroren"
        && let Some(s) = p.spuren.iter_mut().find(|s| s.name == "Bass")
    {
        s.kanal.geraete.truncate(2);
        s.eingefroren = Some(osynth_modell::Eingefroren {
            sample: osynth_modell::SampleVerweis { datei: "bass.wav".into(), inhalt: osynth_modell::Inhalt::von_bytes(b"bass"), bytes: 4 },
            start_schlaege: 0.0,
            ende_schlaege: 64.0,
            mit_effekten: true,
        });
    }
    let engine = Engine::ohne_audio(
        Konfig { client_name: "OSYNTH Bild".into(), verbinden: false, ausgang_db: -30.0, ..Default::default() },
        Box::new(|_s: &osynth_modell::SampleVerweis| std::path::PathBuf::new()),
    );
    let z = Z { projekt: p, engine, auswahl, status, kette, bild: 0, flaeche: Rect::NOTHING };
    let mut hh = Harness::builder()
        .with_size(vec2(b, h))
        .with_pixels_per_point(ppp)
        .with_step_dt(0.25)
        .with_accessibility_check(false)
        .with_context_setup(|ctx| {
            theme::einrichten(ctx);
            osynth::eingangswahl::vorgeben(ctx, osynth::eingangswahl::beispiel_geraete());
            geraete::plugin_liste_setzen(ctx, Vec::new());
        })
        .wgpu()
        .build_ui_state(|ui, z: &mut Z| zeichnen(ui, z), z);
    // 30 s Verlauf füllen (ein Punkt je 0,25 s)
    for _ in 0..130 {
        hh.step();
    }
    let fl = hh.state().flaeche;
    let zug = |i: usize| fl.min.x + theme::KANAL_B * (i as f32 + 0.5);
    match szene {
        "m-inserts-scroll" => {
            // Bass: oben (unten mehr), Lead: Mitte (oben & unten mehr), Vocals: ganz unten (+ sichtbar),
            // Drum-Kit-Zeile Kick: Mitte (oben & unten mehr)
            let sichtbar = osynth::eigen::insert_plaetze(fl.height());
            let id_von = |name: &str| hh.state().projekt.spuren.iter().find(|s| s.name == name).unwrap().id.clone();
            let lead_id = id_von("Lead");
            let vocals_id = id_von("Vocals");
            let kick_kit_id = hh
                .state()
                .projekt
                .spuren
                .iter()
                .find(|s| s.name == "Drums")
                .unwrap()
                .drumkit
                .as_ref()
                .unwrap()
                .klaenge[0]
                .id
                .clone();
            mixer::insert_scroll_setzen_fuer(&hh.ctx, &lead_id, 2);
            mixer::insert_scroll_setzen_fuer(&hh.ctx, &vocals_id, 7usize.saturating_sub(sichtbar));
            mixer::insert_scroll_setzen_fuer(&hh.ctx, &kick_kit_id, 1);
            hh.step();
            // Maus über dem leeren „+“-Platz auf Vocals, damit das „+“-Symbol sichtbar wird
            if let Some(n) = hh.query_all_by_label("Insert hinzufügen (Vocals)").last() {
                let c = n.rect().center();
                hh.event(Event::PointerMoved(c));
                hh.step();
            }
        }
        "m-inserts-drag" => {
            // Kompressor auf Bass wird gerade zwischen Kanal-EQ und Transient der Drum-Kit-Zeile Kick gezogen
            let src = hh
                .query_all_by_label("Insert Bass: Kompressor")
                .last()
                .expect("Insert Bass: Kompressor")
                .rect()
                .center();
            let dst_r = hh
                .query_all_by_label("Insert Kick: Transient")
                .last()
                .expect("Insert Kick: Transient")
                .rect();
            let dst = pos2(dst_r.center().x, dst_r.top() + 3.0);
            hh.event(Event::PointerMoved(src));
            hh.step();
            hh.event(Event::PointerButton { pos: src, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            for i in 1..=6 {
                let p = src + (dst - src) * (i as f32 / 6.0);
                hh.event(Event::PointerMoved(p));
                hh.step();
            }
        }
        "m-inserts-alt-kopie" => {
            // Alt+Ziehen: Hall von Lead wird als Kopie unter Kompressor auf Snare (Drum-Kit-Zeile) gezogen
            let alt = Modifiers { alt: true, ..Modifiers::NONE };
            let src = hh
                .query_all_by_label("Insert Lead: Hall")
                .last()
                .expect("Insert Lead: Hall")
                .rect()
                .center();
            let dst_r = hh
                .query_all_by_label("Insert Snare: Kompressor")
                .last()
                .expect("Insert Snare: Kompressor")
                .rect();
            let dst = pos2(dst_r.center().x, dst_r.bottom() - 2.0);
            hh.event(Event::ModifiersChanged(alt));
            hh.event(Event::PointerMoved(src));
            hh.step();
            hh.event(Event::PointerButton { pos: src, button: PointerButton::Primary, pressed: true, modifiers: alt });
            hh.step();
            for i in 1..=6 {
                let p = src + (dst - src) * (i as f32 / 6.0);
                hh.event(Event::ModifiersChanged(alt));
                hh.event(Event::PointerMoved(p));
                hh.step();
            }
        }
        "m-hover-insert" => maus(&mut hh, pos2(zug(2), fl.min.y + 8.0 + 34.0 + 5.0 + 24.0 + 9.0), None),
        // Bus „Hall“ ist der zweite Bus: hinter den sieben Spuren
        "m-menue-name" => maus(&mut hh, pos2(zug(8), fl.max.y - 13.0), Some(PointerButton::Secondary)),
        "m-menue-bus-neu" => maus(&mut hh, pos2(fl.max.x - 40.0, fl.max.y - 30.0), Some(PointerButton::Secondary)),
        "m-menue-insert" => maus(&mut hh, pos2(zug(2), fl.min.y + 8.0 + 34.0 + 5.0 + 24.0 + 9.0), Some(PointerButton::Secondary)),
        "m-menue-ausgang" => {
            let q = ueber_fader(&hh, "Kick", "ausgang");
            maus(&mut hh, q, Some(PointerButton::Primary));
        }
        "m-menue-send" => {
            let q = ueber_fader(&hh, "Kick", "send");
            maus(&mut hh, q, Some(PointerButton::Secondary));
        }
        "m-kette-menue" => maus(&mut hh, pos2(fl.min.x + 8.0 + 176.0 + 120.0, fl.min.y + 8.0 + 15.0), Some(PointerButton::Secondary)),
        "m-kette-makro" => {
            let s = hh.state_mut();
            if let Some(sp) = s.projekt.spuren.iter_mut().find(|s| s.name == "Bass") {
                sp.kanal.geraete[0].makros.truncate(2);
            }
            hh.step();
            // drittes Makrofeld („+ Makro“) der ersten Karte
            maus(&mut hh, pos2(fl.min.x + 8.0 + 176.0 + 10.0 + 2.0 * 95.0 + 42.0, fl.min.y + 8.0 + 30.0 + 10.0 + 36.0 + 11.0), Some(PointerButton::Primary));
        }
        _ => {
            hh.event(Event::PointerMoved(pos2(-10.0, -10.0)));
            hh.step();
        }
    }
    hh.step();
    let img = hh.render().unwrap();
    let ziel = aus.join(format!("{szene}-{b}x{h}@{ppp}.png"));
    img.save(&ziel).unwrap();
    println!("{}", ziel.display());
}
