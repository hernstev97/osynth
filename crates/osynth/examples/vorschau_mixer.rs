//! Vorschau für Paket C2: Spurköpfe, Mixer und Geräte-Kette mit dem Demo-Projekt aus
//! Version F, ohne den Rest der App. Kein Ton: die Engine ist der Platzhalter, Pegel und
//! Lautheit sind ausgedacht.
//!
//! Aufruf: `cargo run -p osynth --example vorschau_mixer`
//! * `VORSCHAU=kette` startet im Reiter Geräte (wie `f-flach-kette.png`)
//! * `VORSCHAU_ZUSTAND=1` zeigt Plugin-Neustart, Plugin-Fehler und einen ausgelösten Schutz
//! * `VORSCHAU_SPUREN=40` startet mit 40 Spuren und schreibt die CPU-Zeit je Bild nach stderr
//! * Tasten: F1 Mixer/Geräte, F2/F3 Plugin-Zustände und Ausgangsschutz, F4 40 Spuren
use eframe::egui::{self, Align2, Rect, Sense, pos2, vec2};
use osynth::geraete;
use osynth::mixer;
use osynth::spurkopf;
use osynth::theme;
use osynth::widgets::{self, GrpTeil};
use osynth::zustand::{Auswahl, UntenReiter};
use osynth_engine::{Engine, Konfig, Pegel, PluginZustand, Schutz, Status};
use osynth_modell::{Ausgang, Makro, Parameter, PluginFormat, Projekt, Send, SpurArt, neue_id};
use osynth_plugin_host::PluginInfo;
use std::time::Instant;

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("OSYNTH Vorschau Mixer")
            .with_app_id("osynth-vorschau-mixer")
            .with_inner_size([2259.0, 1271.0]),
        ..Default::default()
    };
    eframe::run_native(
        "OSYNTH Vorschau Mixer",
        opts,
        Box::new(|cc| {
            theme::einrichten(&cc.egui_ctx);
            geraete::plugin_liste_setzen(&cc.egui_ctx, beispiel_plugins());
            Ok(Box::new(Vorschau::neu(cc.egui_ctx.clone())))
        }),
    )
}

struct Vorschau {
    projekt: Projekt,
    engine: Engine,
    auswahl: Auswahl,
    reiter: UntenReiter,
    start: Instant,
    zustaende: bool,
    gross: bool,
    pegel_f: Vec<(String, f32, f32)>,
    messen: bool,
    zeiten: Vec<f32>,
    ctx: egui::Context,
}

impl Vorschau {
    fn neu(ctx: egui::Context) -> Self {
        let (projekt, pegel_f) = demo_projekt();
        let bass = projekt.spur_nach_name("Bass").map(|s| s.id.clone());
        // Vorschau ohne Audio-Gerät
        let engine = Engine::ohne_audio(
            Konfig { client_name: "OSYNTH Vorschau".into(), verbinden: false, ausgang_db: -30.0, ..Default::default() },
            Box::new(|_s: &osynth_modell::SampleVerweis| std::path::PathBuf::new()),
        );
        let reiter = if std::env::var("VORSCHAU").as_deref() == Ok("kette") { UntenReiter::Geraete } else { UntenReiter::Mixer };
        Vorschau {
            projekt,
            engine,
            auswahl: Auswahl { spur: bass, ..Default::default() },
            reiter,
            start: Instant::now(),
            zustaende: std::env::var("VORSCHAU_ZUSTAND").is_ok(),
            gross: false,
            pegel_f,
            messen: std::env::var("VORSCHAU_SPUREN").is_ok(),
            zeiten: Vec::new(),
            ctx,
        }
    }

    /// Ausgedachte Pegel (Werte aus F, leicht bewegt) und Lautheit.
    fn status(&self) -> Status {
        let t = self.start.elapsed().as_secs_f32();
        let mut pegel = Vec::new();
        for (i, (id, lvl, _)) in self.pegel_f.iter().enumerate() {
            let wackeln = 0.02 * ((t * 7.0 + i as f32 * 1.7).sin() + 0.6 * (t * 13.0 + i as f32).sin());
            let l = anteil_zu_lin((lvl + wackeln).clamp(0.0, 1.0));
            let r = anteil_zu_lin(((lvl * 0.96) + wackeln * 0.9).clamp(0.0, 1.0));
            pegel.push((id.clone(), Pegel { spitze: [l, r], rms: [l * 0.7, r * 0.7] }));
        }
        let mut plugins = Vec::new();
        if self.zustaende {
            for (name, z) in [
                ("Vital", PluginZustand::Neustart),
                ("Hall", PluginZustand::Fehler("3 Abstürze in 30 s".into())),
                ("Kompressor", PluginZustand::Laedt),
            ] {
                for (_, k) in self.projekt.kanaele() {
                    for p in k.geraete.iter().filter(|p| p.name == name) {
                        plugins.push((p.id.clone(), z.clone()));
                    }
                }
            }
        }
        let kh = osynth::lautheit::kopfhoerer(&self.ctx);
        // CPU der Bass-Kette wie in F (4,1 / 0,3 / 0,4 / 1,2 %), sonst ausgedacht
        let mut plugin_cpu = Vec::new();
        for (_, k) in self.projekt.kanaele() {
            for (i, p) in k.geraete.iter().enumerate() {
                plugin_cpu.push((p.id.clone(), [4.1, 0.3, 0.4, 1.2][i % 4]));
            }
        }
        Status {
            plugin_cpu,
            kopfhoerer: kh.an,
            kopfhoerer_deckel_db: kh.deckel_db,
            schutz_grenze_db: if kh.an { 0.0 } else { 6.0 },
            schutz_ausloesungen: if self.zustaende { 1 } else { 0 },
            lra: 5.2,
            verbunden: true,
            abtastrate: 48000,
            puffer: 128,
            spielt: true,
            position: 64.0 + t as f64 * 128.0 / 60.0,
            cpu: 17.0,
            schutz: if self.zustaende {
                Schutz::Ausgeloest { grund: "Pegel +14,2 dBFS von Serum 2 auf Bass".into() }
            } else {
                Schutz::Bereit
            },
            pegel,
            lufs_kurz: -7.1 + 1.4 * (t * 0.9).sin() + 0.6 * (t * 2.3).sin(),
            lufs_integriert: -8.4,
            true_peak_db: -1.0,
            plugins,
            ..Default::default()
        }
    }
}

/// Höhe in F (Anteil der Anzeige) → linearer Pegel, umgekehrt zu `widgets::pegel_anteil`.
fn anteil_zu_lin(a: f32) -> f32 {
    if a <= 0.0 {
        return 0.0;
    }
    let db = 60.0 * (a / 0.9).powf(1.0 / 1.8578) - 60.0;
    10f32.powf(db / 20.0)
}

impl eframe::App for Vorschau {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.messen {
            if let Some(t) = frame.info().cpu_usage {
                self.zeiten.push(t * 1000.0);
            }
            if self.zeiten.len() >= 120 {
                let mut z = self.zeiten.clone();
                z.sort_by(|a, b| a.total_cmp(b));
                eprintln!(
                    "{} Spuren: CPU je Bild Median {:.2} ms, 95 % {:.2} ms, max {:.2} ms",
                    self.projekt.spuren.len(),
                    z[z.len() / 2],
                    z[z.len() * 95 / 100],
                    z[z.len() - 1]
                );
                self.zeiten.clear();
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.reiter = if self.reiter == UntenReiter::Mixer { UntenReiter::Geraete } else { UntenReiter::Mixer };
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F2) || i.key_pressed(egui::Key::F3)) {
            self.zustaende = !self.zustaende;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F4)) || (self.messen && !self.gross) {
            self.gross = !self.gross;
            if self.gross {
                for n in 0..32 {
                    let s = self.projekt.spur_hinzufuegen(&format!("Spur {}", n + 9), SpurArt::Audio);
                    s.kanal.lautstaerke_db = -6.0;
                    let id = s.id.clone();
                    self.pegel_f.push((id, 0.5 + 0.01 * n as f32, 0.6));
                }
            } else {
                self.projekt.spuren.truncate(8);
                self.pegel_f.retain(|(id, _, _)| id == "master" || self.projekt.spur(id).is_some() || self.projekt.bus(id).is_some());
            }
        }
        let status = self.status();
        self.engine.projekt(&self.projekt);

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::app())).show(ui, |ui| {
            let voll = ui.max_rect();
            let kette = self.reiter == UntenReiter::Geraete;
            let unten_h = if kette { theme::UNTEN_KETTE_H } else { theme::UNTEN_H };
            let zeile_h = if kette { 80.0 } else { theme::SPUR_H };
            // F: Leiste 60 links, Kopf 56 oben, rechts und unten 6 Rand, 6 Lücke
            let haupt = Rect::from_x_y_ranges(voll.left() + theme::LEISTE_B..=voll.right() - 6.0, voll.top() + theme::KOPF_H..=voll.bottom() - 6.0);
            let unten = Rect::from_x_y_ranges(haupt.x_range(), haupt.bottom() - unten_h..=haupt.bottom());
            let arr = Rect::from_x_y_ranges(haupt.x_range(), haupt.top()..=unten.top() - 6.0);
            ui.painter().text(
                pos2(voll.left() + 20.0, voll.top() + 28.0),
                Align2::LEFT_CENTER,
                "OSYNTH  Vorschau Paket C2",
                theme::schrift_bold(17.0),
                theme::t_hi(),
            );

            // --- Arrangement-Panel: nur die Spurköpfe (Rest ist Paket C1)
            panel(ui, arr);
            let p = ui.painter().clone();
            let bar = Rect::from_min_size(arr.min, vec2(arr.width(), theme::WERKZEUG_H));
            p.rect_filled(bar, egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, theme::head());
            widgets::linie_h(&p, arr.left(), arr.right(), bar.bottom() - 0.5, theme::line());
            p.text(bar.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, "Arrangement", theme::schrift_semibold(13.0), theme::t_hi());
            let koepfe = Rect::from_x_y_ranges(arr.left() + 1.0..=arr.left() + theme::SPURKOPF_B, bar.bottom()..=arr.bottom() - 1.0);
            widgets::linie_v(&p, koepfe.right() - 0.5, koepfe.top(), koepfe.bottom(), theme::line());
            let hh = Rect::from_min_size(koepfe.min, vec2(koepfe.width() - 1.0, 40.0));
            p.rect_filled(hh, 0.0, theme::head());
            widgets::linie_h(&p, hh.left(), hh.right(), hh.bottom() - 0.5, theme::line());
            p.text(hh.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, format!("{} Spuren", self.projekt.spuren.len()), theme::schrift(12.0), theme::t_3());
            let mut kopf_ui = ui.new_child(egui::UiBuilder::new().max_rect(koepfe));
            kopf_ui.set_clip_rect(koepfe);
            let osynth_modell::Projekt { spuren, busse, .. } = &mut self.projekt;
            let mut y = hh.bottom();
            for spur in spuren.iter_mut() {
                let r = Rect::from_min_size(pos2(koepfe.left(), y), vec2(koepfe.width() - 1.0, zeile_h));
                y += zeile_h;
                if r.top() > koepfe.bottom() {
                    break;
                }
                let sel = self.auswahl.spur.as_deref() == Some(spur.id.as_str());
                if spurkopf::spurkopf(&mut kopf_ui, r, spur, busse, &status, sel).clicked() {
                    self.auswahl.spur = Some(spur.id.clone());
                    self.auswahl.bus = None;
                }
            }
            p.text(
                pos2((koepfe.right() + arr.right()) / 2.0, (bar.bottom() + arr.bottom()) / 2.0),
                Align2::CENTER_CENTER,
                "Arrangement: Paket C1",
                theme::schrift(13.0),
                theme::t_3(),
            );
            panel_rand(ui, arr);

            // --- unteres Panel
            panel(ui, unten);
            let bh = Rect::from_min_size(unten.min, vec2(unten.width(), 40.0));
            p.rect_filled(bh, egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, theme::head());
            widgets::linie_h(&p, unten.left(), unten.right(), bh.bottom() - 0.5, theme::line());
            let mut kopf = ui.new_child(egui::UiBuilder::new().max_rect(bh.shrink2(vec2(10.0, 7.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
            kopf.spacing_mut().item_spacing.x = 12.0;
            let teile = [
                GrpTeil::text("Mixer", self.reiter == UntenReiter::Mixer),
                GrpTeil::text("Geräte", self.reiter == UntenReiter::Geraete),
                GrpTeil::text("Editor", self.reiter == UntenReiter::Editor),
            ];
            let (k, _) = widgets::gruppe(&mut kopf, egui::Id::unique("reiter"), &teile, true);
            match k {
                Some(0) => self.reiter = UntenReiter::Mixer,
                Some(1) => self.reiter = UntenReiter::Geraete,
                Some(2) => self.reiter = UntenReiter::Editor,
                _ => {}
            }
            match self.reiter {
                UntenReiter::Mixer => {
                    kopf.label(egui::RichText::new(mixer::kopf_info(&self.projekt)).color(theme::t_2()));
                    kopf.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        mixer::kopf_rechts(ui, &mut self.projekt);
                    });
                }
                UntenReiter::Geraete => {
                    if let Some((name, rest)) = geraete::kopf_info_mit_cpu(&self.projekt, &self.auswahl, &status) {
                        let mut job = egui::text::LayoutJob::default();
                        job.append(&name, 0.0, egui::TextFormat::simple(theme::schrift_semibold(13.0), theme::t_hi()));
                        job.append(&format!(" · {rest}"), 0.0, egui::TextFormat::simple(theme::schrift(13.0), theme::t_2()));
                        kopf.label(job);
                    }
                }
                UntenReiter::Editor => {}
            }
            let inhalt = Rect::from_x_y_ranges(unten.left() + 1.0..=unten.right() - 1.0, bh.bottom()..=unten.bottom() - 1.0);
            let mut inhalt_ui = ui.new_child(egui::UiBuilder::new().max_rect(inhalt));
            inhalt_ui.set_clip_rect(inhalt);
            match self.reiter {
                UntenReiter::Mixer => mixer::mixer(&mut inhalt_ui, &mut self.projekt, &status, &self.engine, &mut self.auswahl),
                UntenReiter::Geraete => geraete::geraete(&mut inhalt_ui, &mut self.projekt, &status, &self.engine, &mut self.auswahl),
                UntenReiter::Editor => {
                    inhalt_ui.painter().text(inhalt.center(), Align2::CENTER_CENTER, "Editor: Paket C1", theme::schrift(13.0), theme::t_3());
                }
            }
            panel_rand(ui, unten);
        });
    }
}

fn panel(ui: &egui::Ui, r: Rect) {
    ui.painter().rect_filled(r, theme::PANEL_RADIUS, theme::panel());
}

/// Rand und runde Ecken über den Inhalt legen (F: `overflow: hidden` mit Radius 6).
fn panel_rand(ui: &egui::Ui, r: Rect) {
    let p = ui.painter();
    let rad = theme::PANEL_RADIUS;
    for (ecke, mitte) in [
        (r.left_top(), r.left_top() + vec2(rad, rad)),
        (r.right_top(), r.right_top() + vec2(-rad, rad)),
        (r.left_bottom(), r.left_bottom() + vec2(rad, -rad)),
        (r.right_bottom(), r.right_bottom() + vec2(-rad, -rad)),
    ] {
        // Fläche zwischen Ecke und Viertelkreis in App-Farbe
        let mut pts = vec![ecke];
        let start = (ecke - mitte).angle();
        for i in 0..=8 {
            let a = start - std::f32::consts::FRAC_PI_4 + std::f32::consts::FRAC_PI_2 * i as f32 / 8.0;
            pts.push(mitte + vec2(a.cos(), a.sin()) * rad);
        }
        p.add(egui::Shape::convex_polygon(pts, theme::app(), egui::Stroke::NONE));
    }
    let lb = widgets::linienbreite(ui.pixels_per_point());
    p.rect_stroke(r.shrink(lb / 2.0), rad, egui::Stroke::new(lb, theme::line()), egui::StrokeKind::Middle);
    let _ = Sense::hover();
}

fn plugin(name: &str, format: PluginFormat, instrument: bool) -> osynth_modell::Plugin {
    osynth_modell::Plugin {
        id: neue_id("plugin"),
        format,
        pfad: String::new(),
        plugin_id: String::new(),
        name: name.into(),
        hersteller: if name == "Serum 2" { "Xfer Records".into() } else { String::new() },
        instrument,
        umgangen: false,
        parameter: Vec::new(),
        makros: Vec::new(),
        zustand: None,
        sidechain: Vec::new(),
        eigen: None,
    }
}

/// Demo-Projekt mit den Daten aus `common.js` (Version F). Gibt dazu (Kanal-ID, Pegel, Spitze)
/// als Anteile der Anzeige wie in F zurück.
#[allow(clippy::type_complexity)]
fn demo_projekt() -> (Projekt, Vec<(String, f32, f32)>) {
    let mut p = Projekt::neu("Nachtfahrt", 128.0);
    let mut pegel = Vec::new();
    // Busse
    let busse = [
        ("Drums Bus", 8u8, -1.5, 0.84, 0.88, vec!["Glue", "Clipper"]),
        ("Music Bus", 9, -2.0, 0.78, 0.82, vec!["EQ", "Kompressor"]),
        ("Hall Return", 10, -8.0, 0.36, 0.44, vec!["Hall"]),
        ("Delay Return", 10, -10.0, 0.28, 0.36, vec!["Delay"]),
    ];
    let mut bus_ids = Vec::new();
    for (name, farbe, vol, lvl, peak, ins) in busse {
        let b = p.bus_hinzufuegen(name);
        b.farbe = farbe;
        b.kanal.lautstaerke_db = vol;
        b.ist_return = name.ends_with("Return");
        for i in ins {
            b.kanal.geraete.push(plugin(i, PluginFormat::Clap, false));
        }
        bus_ids.push(b.id.clone());
        pegel.push((b.id.clone(), lvl, peak));
    }
    let (drums, music, hall, delay) = (bus_ids[0].clone(), bus_ids[1].clone(), bus_ids[2].clone(), bus_ids[3].clone());
    // Spuren: Name, Art, Farbe, dB, Pan, Inserts (erstes = Instrument bei MIDI), Bus, Pegel, Spitze, Send Hall, Send Delay
    let spuren: [(&str, SpurArt, u8, f64, f64, Vec<&str>, &String, f32, f32, f32, f32); 8] = [
        ("Kick", SpurArt::Audio, 0, -3.2, 0.0, vec!["EQ", "Saturator"], &drums, 0.86, 0.9, 0.25, 0.1),
        ("Snare & Clap", SpurArt::Audio, 1, -6.0, 0.0, vec!["EQ", "Transient"], &drums, 0.7, 0.76, 0.25, 0.1),
        ("Hats", SpurArt::Audio, 2, -11.5, 0.18, vec!["EQ"], &drums, 0.52, 0.6, 0.25, 0.1),
        ("Bass", SpurArt::Midi, 3, -4.8, 0.0, vec!["Serum 2", "EQ", "Kompressor", "Hall"], &music, 0.8, 0.84, 0.25, 0.1),
        ("Pad", SpurArt::Midi, 4, -9.0, -0.1, vec!["Vital", "Chorus", "EQ"], &music, 0.48, 0.55, 0.5, 0.1),
        ("Lead", SpurArt::Midi, 5, -7.4, 0.05, vec!["Serum 2", "Delay", "EQ"], &music, 0.62, 0.7, 0.25, 0.55),
        ("Vocal Chop", SpurArt::Audio, 6, -8.1, -0.22, vec!["Tune", "EQ", "Kompressor"], &music, 0.44, 0.58, 0.6, 0.1),
        ("FX", SpurArt::Audio, 7, -12.0, 0.0, vec!["Filter"], &music, 0.3, 0.42, 0.25, 0.1),
    ];
    for (name, art, farbe, vol, pan, ins, bus, lvl, peak, s1, s2) in spuren {
        let s = p.spur_hinzufuegen(name, art);
        s.farbe = farbe;
        s.kanal.lautstaerke_db = vol;
        s.kanal.pan = pan;
        s.kanal.solo = name == "Vocal Chop";
        s.mithoeren = name == "Vocal Chop" && std::env::var("VORSCHAU_ZUSTAND").is_ok();
        s.kanal.ausgang = Ausgang::Bus(bus.clone());
        for (i, n) in ins.iter().enumerate() {
            let instr = art == SpurArt::Midi && i == 0;
            let fmt = if *n == "Serum 2" { PluginFormat::Vst3 } else { PluginFormat::Clap };
            s.kanal.geraete.push(plugin(n, fmt, instr));
        }
        for (ziel, v) in [(&hall, s1), (&delay, s2)] {
            s.kanal.sends.push(Send { id: neue_id("send"), ziel: ziel.clone(), pegel_db: widgets::db_runden(widgets::weg_zu_db(v)), vor_fader: false, aus: false });
        }
        pegel.push((s.id.clone(), lvl, peak));
    }
    // F: Drums Bus und Music Bus haben Sends auf Hall und Delay
    for b in p.busse.iter_mut().take(2) {
        for (ziel, v) in [(&hall, 0.3f32), (&delay, 0.1)] {
            b.kanal.sends.push(Send { id: neue_id("send"), ziel: ziel.clone(), pegel_db: widgets::db_runden(widgets::weg_zu_db(v)), vor_fader: false, aus: false });
        }
    }
    p.master.geraete.push(plugin("EQ", PluginFormat::Clap, false));
    p.master.geraete.push(plugin("Limiter", PluginFormat::Clap, false));
    pegel.push(("master".into(), 0.82, 0.86));

    // Geräte-Kette der Bass-Spur mit Makros wie in F
    let bass = p.spuren.iter_mut().find(|s| s.name == "Bass").expect("Bass");
    let ketten: [&[(&str, f64)]; 4] = [
        &[("Growl", 0.62), ("Wobble", 0.35), ("Sub", 0.8), ("Breite", 0.45), ("Filter", 0.55), ("Reso", 0.3), ("Hüllkurve", 0.7), ("Volume", 0.78)],
        &[("Frequenz", 0.38), ("Gain", 0.36), ("Güte", 0.5), ("Ausgang", 0.5)],
        &[("Schwelle", 0.42), ("Ratio", 0.5), ("Attack", 0.28), ("Release", 0.46), ("Make-up", 0.6), ("Mix", 1.0)],
        &[("Größe", 0.66), ("Nachhall", 0.5), ("Pre-Delay", 0.22), ("Dämpfung", 0.58), ("Breite", 0.9), ("Dry/Wet", 0.18)],
    ];
    for (g, makros) in bass.kanal.geraete.iter_mut().zip(ketten) {
        for (i, (n, v)) in makros.iter().enumerate() {
            g.parameter.push(Parameter { id: i as u32 + 1, name: n.to_string(), wert: *v });
            g.makros.push(Makro { name: n.to_string(), param_id: i as u32 + 1 });
        }
        for (i, n) in ["Osc A Level", "Osc B Level", "Filter Cutoff", "Filter Res", "Env 1 Attack", "LFO 1 Rate"].iter().enumerate() {
            g.parameter.push(Parameter { id: 100 + i as u32, name: n.to_string(), wert: 0.5 });
        }
    }
    (p, pegel)
}

/// Feste Beispielliste, solange die echte Plugin-Suche (Paket B) leer liefert.
fn beispiel_plugins() -> Vec<PluginInfo> {
    let p = |name: &str, hersteller: &str, format: PluginFormat, instrument: bool, yabridge: bool| PluginInfo {
        name: name.into(),
        hersteller: hersteller.into(),
        format,
        pfad: String::new(),
        plugin_id: String::new(),
        instrument,
        yabridge,
    };
    vec![
        p("Serum 2", "Xfer Records", PluginFormat::Vst3, true, false),
        p("Kontakt 8", "Native Instruments", PluginFormat::Vst3, true, true),
        p("Dragonfly Hall Reverb", "Michael Willis", PluginFormat::Clap, false, false),
        p("Dragonfly Room Reverb", "Michael Willis", PluginFormat::Clap, false, false),
        p("Dragonfly Plate Reverb", "Michael Willis", PluginFormat::Clap, false, false),
        p("Spectral Shift", "", PluginFormat::Clap, false, false),
        p("Pro-Q 4", "FabFilter", PluginFormat::Vst3, false, true),
        p("Pro-C 3", "FabFilter", PluginFormat::Vst3, false, true),
        p("Pro-L 2", "FabFilter", PluginFormat::Vst3, false, true),
        p("Pro-MB", "FabFilter", PluginFormat::Vst3, false, true),
    ]
}
