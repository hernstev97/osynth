//! Bilder des Kompressors (OSY-58) ohne Fenster (egui_kittest/wgpu), für Prüfung und Doku.
//!
//! `cargo run --release -p osynth --example komp_bild -- <ordner> [alle]` legt alle Bilder der
//! Doku ab (`docs/bilder/geraete/kompressor/`), oder einzeln:
//! `… -- <ordner> <breite> <hoehe> <ppp> <szene>` (Breite und Höhe in Punkten).
//!
//! Szenen: `ausgang` (Seite „Ausgang“, Zeiger mit Pegelminderung), `kurve` (Kennlinie und
//! Verlauf), `sidechain` (Seite „Sidechain“), `gedimmt` (Typ „VCA Klassik“: Knie, Attack,
//! Release und Auto gedimmt), `ruhe` (ohne Engine: Anzeigen in Ruhe), `umgangen`,
//! `wert` (Maus über „Schwelle“: Wert statt Aufdruck), `alternative` (Farbwelt „Blaugrau“),
//! `kurz` (Kurzfassung der Geräte-Kette), `schirm-…` (das Fenster in Grundgröße mittig auf einem
//! Bildschirm, um die Größe zu beurteilen; die echte App folgt mit dem Fenster von Paket UQ).
//! Die Anzeigen füttert ein selbst angelegtes `Geteilt` (keine Engine, nie hörbar).
//! Ergebnis: `<ordner>/<szene>-<breite>x<hoehe>@<ppp>.png` (physische Pixel).
use eframe::egui::{self, Event, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::eigen::Umfeld;
use osynth::eigen::kompressor::{self, rack};
use osynth::theme;
use osynth_geraete::Geteilt;
use osynth_modell::{AutoGain, EigenGeraet, KompAnzeige, KompEinstellung, KompSeite, KompTyp, ScFilterTyp, Verzerrung};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

struct Szene {
    e: KompEinstellung,
    geteilt: Option<Arc<Geteilt>>,
    sidechain: bool,
    umgangen: bool,
    kurz: bool,
    schirm: bool,
}

fn einstellung(szene: &str) -> KompEinstellung {
    let mut e = KompEinstellung {
        typ: KompTyp::StudioVca,
        schwelle_db: -24.0,
        ratio: 4.0,
        makeup_db: 6.0,
        knee: 0.4,
        attack_ms: 12.0,
        release_ms: 120.0,
        auto_gain: AutoGain::Aus,
        limiter: true,
        limiter_schwelle_db: -1.0,
        verzerrung: Verzerrung::Weich,
        mix: 1.0,
        ..Default::default()
    };
    match szene.trim_start_matches("schirm-") {
        "kurve" => {
            e.typ = KompTyp::Digital;
            e.anzeige = KompAnzeige::Kurve;
            e.knee = 0.5;
        }
        "sidechain" => {
            e.typ = KompTyp::Digital;
            e.seite = KompSeite::Sidechain;
            e.sc_filter = true;
            e.sc_filter_typ = ScFilterTyp::Hochpass;
            e.sc_frequenz = 120.0;
        }
        "gedimmt" => e.typ = KompTyp::KlassikVca,
        "ruhe" => e = KompEinstellung::default(),
        "ausgang" | "wert" | "alternative" | "umgangen" => {
            e.typ = KompTyp::Digital;
            e.makeup_db = 12.0;
            e.limiter_schwelle_db = -8.0;
        }
        _ => {}
    }
    e
}

/// Ein Bild lang Werte in die Anzeige schreiben, wie es der Audio-Thread täte: Schläge alle
/// halbe Sekunde, die Pegelminderung springt an und läuft aus; am Ende steht sie ruhig.
fn fuettern(g: &Geteilt, e: &KompEinstellung, schritt: usize, von: usize) {
    let az = &g.anzeige;
    az.bloecke.fetch_add(1, Ordering::Relaxed);
    let t = schritt as f32 / 60.0;
    let rest = von - schritt;
    let phase = (t % 0.5) / 0.5;
    let huell = (-phase * 4.2).exp();
    // die letzte halbe Sekunde: gleichmäßiger Pegel, damit der Zeiger ruhig steht
    let ein_db = if rest < 34 { -6.0 } else { -30.0 + 25.0 * huell };
    let ein = 10f32.powf(ein_db / 20.0);
    let minderung = osynth_geraete::kompressor::minderung_db(e, ein_db as f64) as f32;
    let roh_db = ein_db - minderung + e.makeup_db as f32;
    // der Limiter hält den Ausgang an seiner Schwelle
    let begrenzt = e.limiter && roh_db > e.limiter_schwelle_db as f32;
    let aus_db = if begrenzt { e.limiter_schwelle_db as f32 } else { roh_db };
    let aus = 10f32.powf(aus_db / 20.0);
    az.ein_spitze[0].anheben(ein);
    az.ein_spitze[1].anheben(ein * 0.84);
    az.aus_spitze[0].anheben(aus);
    az.aus_spitze[1].anheben(aus * 0.88);
    az.minderung_db.setzen(minderung);
    az.minderung_max_db.anheben(minderung);
    az.detektor_db.setzen(ein_db);
    az.sidechain_da.store(true, Ordering::Relaxed);
    if begrenzt {
        az.limiter_aktiv.store(true, Ordering::Relaxed);
    }
}

fn bild(aus: &Path, b: f32, h: f32, ppp: f32, szene: &str) {
    let kern = szene.trim_start_matches("schirm-").to_string();
    let e = einstellung(szene);
    let geteilt = (kern != "ruhe").then(|| Geteilt::neu(&EigenGeraet::Kompressor(e.clone())));
    let zustand = Szene { e, geteilt, sidechain: kern == "sidechain", umgangen: kern == "umgangen", kurz: kern == "kurz", schirm: szene.starts_with("schirm-") };
    let alternative = kern == "alternative";
    let mut hh = Harness::builder()
        .with_size(vec2(b, h))
        .with_pixels_per_point(ppp)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(move |ctx| {
            theme::einrichten(ctx);
            if alternative {
                rack::palette_setzen(ctx, rack::Palette::BLAUGRAU);
            }
        })
        .wgpu()
        .build_ui_state(
            |ui, z: &mut Szene| {
                let ganz = ui.ctx().content_rect();
                let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(ganz));
                ui.set_clip_rect(ganz);
                let u = Umfeld { plugin_id: "bild", geteilt: z.geteilt.as_deref(), sidechain_gewaehlt: z.sidechain, umgangen: z.umgangen };
                if z.kurz {
                    // wie in der Geräte-Kette: Gerät 294 breit, Kopf 30, Körper darunter
                    ui.painter().rect_filled(ganz, 0.0, theme::PANEL);
                    let geraet = egui::Rect::from_min_size(ganz.min + vec2(8.0, 8.0), vec2(kompressor::KURZ_BREITE, ganz.height() - 16.0));
                    ui.painter().rect_filled(geraet, 4.0, theme::HEAD);
                    let kopf = egui::Rect::from_min_size(geraet.min, vec2(geraet.width(), 30.0));
                    ui.painter().rect_filled(kopf, egui::CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, osynth::widgets::GERAET_KOPF);
                    osynth::widgets::icon(ui.painter(), egui::Rect::from_center_size(kopf.left_center() + vec2(17.0, 0.0), vec2(14.0, 14.0)), osynth::widgets::Icon::Power, theme::AMBER);
                    ui.painter().text(kopf.left_center() + vec2(32.0, 0.0), egui::Align2::LEFT_CENTER, "Kompressor", theme::schrift_semibold(12.5), theme::T_HI);
                    let koerper = egui::Rect::from_min_max(geraet.min + vec2(10.0, 40.0), geraet.max - vec2(10.0, 10.0));
                    kompressor::kurz(&mut ui, koerper, &mut z.e, &u);
                } else if z.schirm {
                    ui.painter().rect_filled(ganz, 0.0, theme::APP);
                    let f = egui::Rect::from_center_size(ganz.center(), kompressor::GRUNDGROESSE);
                    ui.painter().rect_filled(f.expand(1.0), 0.0, theme::LINE);
                    let mut innen = ui.new_child(egui::UiBuilder::new().max_rect(f));
                    kompressor::fenster(&mut innen, &mut z.e, &u);
                } else {
                    kompressor::fenster(&mut ui, &mut z.e, &u);
                }
            },
            zustand,
        );
    let schritte = 420;
    for i in 0..schritte {
        if let Some(g) = hh.state().geteilt.clone() {
            fuettern(&g, &hh.state().e.clone(), i, schritte);
        }
        hh.step();
    }
    if kern == "wert" {
        // Maus über den Regler „Schwelle“: Der Aufdruck zeigt den Wert
        let p = hh.query_all_by_label("Schwelle").next().map(|n| n.rect().center()).expect("Schwelle");
        hh.event(Event::PointerMoved(p));
        for i in 0..3 {
            if let Some(g) = hh.state().geteilt.clone() {
                fuettern(&g, &hh.state().e.clone(), schritte - 1, schritte + i);
            }
            hh.step();
        }
    }
    let img = hh.render().unwrap();
    let ziel = aus.join(format!("{szene}-{b}x{h}@{ppp}.png"));
    img.save(&ziel).unwrap();
    println!("{}", ziel.display());
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let aus = PathBuf::from(a.get(1).expect("Ordner fehlt"));
    std::fs::create_dir_all(&aus).unwrap();
    if a.len() >= 6 {
        let (b, h, ppp): (f32, f32, f32) = (a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap());
        return bild(&aus, b, h, ppp, &a[5]);
    }
    let g = kompressor::GRUNDGROESSE;
    // das Fenster allein in Grundgröße bei beiden Skalierungen
    for ppp in [1.0, 1.7] {
        for szene in ["ausgang", "kurve", "sidechain", "gedimmt"] {
            bild(&aus, g.x, g.y, ppp, szene);
        }
    }
    for szene in ["ruhe", "umgangen", "wert", "alternative"] {
        bild(&aus, g.x, g.y, 1.7, szene);
    }
    bild(&aus, g.x, g.y, 1.0, "alternative");
    // deutlich größer und kleiner (Mindestgröße), dazu ein Fenster mit anderem Seitenverhältnis
    bild(&aus, 1440.0, 942.0, 1.7, "ausgang");
    bild(&aus, 1440.0, 942.0, 1.0, "kurve");
    let k = kompressor::MINDESTGROESSE;
    bild(&aus, k.x, k.y, 1.0, "ausgang");
    bild(&aus, k.x, k.y, 1.7, "sidechain");
    bild(&aus, 1100.0, 560.0, 1.0, "ausgang");
    // auf den beiden Bildschirmen: DP-2 (4K, Skalierung 1,7) und HDMI-A-1 (1,0)
    bild(&aus, 2259.0, 1271.0, 1.7, "schirm-ausgang");
    bild(&aus, 1920.0, 1080.0, 1.0, "schirm-ausgang");
    bild(&aus, 2259.0, 1271.0, 1.7, "schirm-kurve");
    bild(&aus, 1920.0, 1080.0, 1.0, "schirm-sidechain");
    // Kurzfassung der Geräte-Kette
    bild(&aus, 310.0, 330.0, 1.7, "kurz");
    bild(&aus, 310.0, 330.0, 1.0, "kurz");
}
