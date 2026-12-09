//! Bilder des Kompressors (OSY-58) ohne Fenster (egui_kittest/wgpu), für Prüfung und Doku.
//!
//! `cargo run --release -p osynth --example komp_bild -- <ordner> [alle]` legt alle Bilder der
//! Doku ab (`docs/bilder/geraete/kompressor/`), oder einzeln:
//! `… -- <ordner> <breite> <hoehe> <ppp> <szene>` (Breite und Höhe in Punkten).
//!
//! Szenen: `ausgang` (Seite „Ausgang“, Zeiger mit Pegelminderung), `kurve` (Kennlinie und
//! Verlauf), `sidechain` (Seite „Sidechain“), `gedimmt` (Stil „Gesang“: Knie gedimmt),
//! `ruhe` (ohne Engine: Anzeigen in Ruhe), `umgangen`,
//! `wert` (Maus über „Schwelle“: Wert statt Aufdruck), `alternative` (Farbwelt „Blaugrau“),
//! `kurz` (Kurzfassung der Geräte-Kette allein). Zusatz `-hell` wählt `Alu-Hell`. Mit der echten App (Engine ohne Audio-Gerät):
//! `app-fenster`, `app-kurve`, `app-sidechain` (Fenster offen über der Oberfläche, unten die
//! Geräte-Kette mit der Kurzfassung) und `app-kette` (nur die Kette).
//! Die Anzeigen füttert ein selbst angelegtes `Geteilt` (keine Engine, nie hörbar).
//! Mit `OSYNTH_BILD_DEMO=1` laufen die App-Szenen im Demo-Projekt „Nachtfahrt“ (Kanal-EQ und
//! Kompressor auf dessen Spur „Bass“, die auf „Kick“ hört) statt in einem Projekt ohne Clips.
//! Ergebnis: `<ordner>/<szene>-<breite>x<hoehe>@<ppp>.png` (physische Pixel).
use eframe::egui::{self, Event, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::eigen::Umfeld;
use osynth::eigen::{kompressor, rack};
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
}

fn einstellung(szene: &str) -> KompEinstellung {
    let mut e = KompEinstellung {
        typ: KompTyp::Klassik,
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
    match szene.trim_start_matches("app-") {
        "kurve" => {
            e.typ = KompTyp::Klar;
            e.anzeige = KompAnzeige::Kurve;
            e.knee = 0.5;
        }
        "sidechain" => {
            e.typ = KompTyp::Klar;
            e.seite = KompSeite::Sidechain;
            e.sc_filter = true;
            e.sc_filter_typ = ScFilterTyp::Hochpass;
            e.sc_frequenz = 120.0;
        }
        "gedimmt" => e.typ = KompTyp::Gesang,
        "master" => {
            e.typ = KompTyp::Master;
            e.anzeige = KompAnzeige::Kurve;
            e.knee = 0.25;
        }
        "ruhe" => e = KompEinstellung::default(),
        "ausgang" | "wert" | "alternative" | "umgangen" | "fenster" | "kette" => {
            e.typ = KompTyp::Klar;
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
    if szene.starts_with("app-") {
        return app_bild(aus, b, h, ppp, szene);
    }
    let hell = szene.ends_with("-hell");
    let kern = szene.strip_suffix("-hell").unwrap_or(szene).to_string();
    let thema = if hell { theme::OberflaechenThema::AluHell } else { theme::OberflaechenThema::NachtAlu };
    theme::thema_setzen_ohne_ctx(thema);
    let e = einstellung(&kern);
    let geteilt = (kern != "ruhe").then(|| Geteilt::neu(&EigenGeraet::Kompressor(e.clone())));
    let zustand = Szene { e, geteilt, sidechain: kern == "sidechain", umgangen: kern == "umgangen", kurz: kern == "kurz" };
    let alternative = kern == "alternative";
    let mut hh = Harness::builder()
        .with_size(vec2(b, h))
        .with_pixels_per_point(ppp)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(move |ctx| {
            theme::einrichten(ctx);
            theme::thema_setzen(ctx, thema);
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
                    ui.painter().rect_filled(ganz, 0.0, theme::panel());
                    let geraet = egui::Rect::from_min_size(ganz.min + vec2(8.0, 8.0), vec2(kompressor::KURZ_BREITE, ganz.height() - 16.0));
                    ui.painter().rect_filled(geraet, 4.0, theme::head());
                    let kopf = egui::Rect::from_min_size(geraet.min, vec2(geraet.width(), 30.0));
                    ui.painter().rect_filled(kopf, egui::CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, osynth::widgets::geraet_kopf());
                    osynth::widgets::icon(ui.painter(), egui::Rect::from_center_size(kopf.left_center() + vec2(17.0, 0.0), vec2(14.0, 14.0)), osynth::widgets::Icon::Power, theme::amber());
                    ui.painter().text(kopf.left_center() + vec2(32.0, 0.0), egui::Align2::LEFT_CENTER, "Kompressor", theme::schrift_semibold(12.5), theme::t_hi());
                    let koerper = egui::Rect::from_min_max(geraet.min + vec2(10.0, 40.0), geraet.max - vec2(10.0, 10.0));
                    kompressor::kurz(&mut ui, koerper, &mut z.e, &u);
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

/// Die echte App: ein paar Spuren, der Kompressor auf „Bass“ (hört auf „Kick“), Reiter
/// „Geräte“, das Fenster offen. Die Anzeige bekommt ihre Werte über die Test-Naht der Fenster.
fn app_bild(aus: &Path, b: f32, h: f32, ppp: f32, szene: &str) {
    use osynth::app::{App, Start};
    use osynth::zustand::UntenReiter;
    use osynth_modell::{Abgriff, EigenArt, SidechainQuelle, SpurArt};
    let tmp = std::env::temp_dir().join(format!("osynth-komp-bild-{}-{szene}-{b}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let demo = std::env::var_os("OSYNTH_BILD_DEMO").is_some();
    let start = if demo { Start::Demo(None) } else { Start::Vorfuehrung { ordner: tmp.join("Projekt"), mitschnitt: tmp.join("leer.wav") } };
    let app = App::aufbauen(&egui::Context::default(), None, start);
    let mut hh = Harness::builder()
        .with_size(vec2(b, h))
        .with_pixels_per_point(ppp)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(theme::einrichten)
        .wgpu()
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    osynth::geraete::plugin_liste_setzen(&hh.ctx, Vec::new());
    for _ in 0..5 {
        hh.step();
    }
    let e = einstellung(szene);
    let mut id = String::new();
    hh.state_mut().einstellen(|p, auswahl, reiter| {
        for (i, n) in ["Kick", "Snare", "Hats", "Bass", "Pad", "Lead", "Vox"].iter().enumerate() {
            if demo {
                break; // die Demo bringt ihre Spuren mit
            }
            let art = if matches!(*n, "Bass" | "Pad" | "Lead") { SpurArt::Midi } else { SpurArt::Audio };
            let s = p.spur_hinzufuegen(n, art);
            s.farbe = (i % 9) as u8;
            s.kanal.lautstaerke_db = [-3.0, -6.5, -9.0, -4.0, -8.0, -5.5, -2.0][i % 7];
        }
        let kick = p.spuren[0].id.clone();
        let bass = p.spuren.iter_mut().find(|s| s.name == "Bass").unwrap();
        bass.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        let g = bass.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
        g.eigen = Some(EigenGeraet::Kompressor(e.clone()));
        g.sidechain.push(SidechainQuelle { kanal: kick, abgriff: Abgriff::VorFader });
        id = g.id.clone();
        auswahl.spur = Some(bass.id.clone());
        *reiter = UntenReiter::Geraete;
    });
    for _ in 0..4 {
        hh.step();
    }
    let g = Geteilt::neu(&EigenGeraet::Kompressor(e.clone()));
    osynth::eigen::anzeige_vorgeben(&hh.ctx, &id, g.clone());
    if szene != "app-kette" {
        osynth::eigen::oeffnen(&hh.ctx, &id);
    }
    let schritte = 420;
    for i in 0..schritte {
        fuettern(&g, &e, i, schritte);
        hh.step();
    }
    let img = hh.render().unwrap();
    let ziel = aus.join(format!("{szene}-{b}x{h}@{ppp}.png"));
    img.save(&ziel).unwrap();
    println!("{}", ziel.display());
    let _ = std::fs::remove_dir_all(&tmp);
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
    // die echte App auf den beiden Bildschirmen: DP-2 (4K, Skalierung 1,7) und HDMI-A-1 (1,0)
    bild(&aus, 2259.0, 1271.0, 1.7, "app-fenster");
    bild(&aus, 1920.0, 1080.0, 1.0, "app-fenster");
    bild(&aus, 2259.0, 1271.0, 1.7, "app-kurve");
    bild(&aus, 1920.0, 1080.0, 1.0, "app-sidechain");
    bild(&aus, 2259.0, 1271.0, 1.7, "app-kette");
    bild(&aus, 1920.0, 1080.0, 1.0, "app-kette");
    // Kurzfassung der Geräte-Kette
    let kb = kompressor::KURZ_BREITE + 16.0;
    bild(&aus, kb, 330.0, 1.7, "kurz");
    bild(&aus, kb, 330.0, 1.0, "kurz");
}
