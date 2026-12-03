//! Musterblatt des Designsystems (UI-Feinschliff, `theme.rs`): alle Stufen und Zustände auf einem
//! Bild, ohne Fenster (egui_kittest/wgpu). Für den Bericht und zum Nachschlagen.
//!
//! `cargo run --release -p osynth --example musterblatt -- <ordner>` legt
//! `<ordner>/musterblatt@1.7.png` (DP-2) und `<ordner>/musterblatt@1.png` (HDMI-A-1) ab.
use eframe::egui::{self, Align2, Color32, Id, Rect, Sense, pos2, vec2};
use egui_kittest::Harness;
use osynth::malen::{self, GrpArt, Segment};
use osynth::theme::{self, Knopf, Zustand, abstand};
use osynth::widgets::{self, Schalter};
use std::path::PathBuf;

const B: f32 = 1340.0;
const H: f32 = 900.0;

fn titel(p: &egui::Painter, x: f32, y: f32, text: &str) {
    malen::abschnittstitel(p, pos2(x, y), Align2::LEFT_CENTER, text);
}

fn neben(p: &egui::Painter, x: f32, y: f32, text: &str) {
    p.text(pos2(x, y), Align2::LEFT_CENTER, text, theme::schrift(theme::FS_NEBEN), theme::t_2());
}

fn farbfeld(p: &egui::Painter, x: f32, y: f32, c: Color32, name: &str) {
    let r = Rect::from_min_size(pos2(x, y), vec2(74.0, 34.0));
    p.rect_filled(r, theme::ecke_m(), c);
    malen::rahmen(p, r, theme::RADIUS_M, theme::hair());
    p.text(pos2(x, y + 44.0), Align2::LEFT_CENTER, name, theme::schrift(theme::FS_KLEIN), theme::t_2());
}

/// Knopf in einem festen Zustand (ohne Maus), für die Zustandsreihe.
fn knopf_bild(p: &egui::Painter, r: Rect, text: &str, art: Knopf, z: Zustand) {
    let (bg, fg) = theme::knopf_farben(art, z);
    if let Some(bg) = bg {
        p.rect_filled(r, theme::ecke_m(), bg);
    }
    p.text(r.center(), Align2::CENTER_CENTER, text, theme::schrift_medium(theme::FS_TEXT), fg);
}

fn blatt(ui: &mut egui::Ui) {
    let p = ui.painter().clone();
    p.rect_filled(Rect::from_min_size(pos2(0.0, 0.0), vec2(B, H)), 0.0, theme::app());
    let panel = Rect::from_min_size(pos2(abstand::XL, abstand::XL), vec2(B - 2.0 * abstand::XL, H - 2.0 * abstand::XL));
    p.rect_filled(panel, theme::ecke_l(), theme::panel());
    malen::rahmen(&p, panel, theme::RADIUS_L, theme::line());
    let (x0, x1) = (panel.min.x + abstand::XXL, panel.min.x + 640.0);
    p.text(pos2(x0, 52.0), Align2::LEFT_CENTER, "OSYNTH Designsystem", theme::schrift_semibold(theme::FS_TITEL), theme::t_hi());
    neben(&p, x0 + 190.0, 53.0, "Stufen aus theme.rs · Stand 2.12.2026");

    // ---- Farben ----
    let mut y = 96.0;
    titel(&p, x0, y, "Flächen");
    for (i, (c, n)) in [(theme::app(), "APP"), (theme::panel(), "PANEL"), (theme::head(), "HEAD"), (theme::well(), "WELL"), (theme::ctl(), "CTL"), (theme::ctl_hover(), "CTL_HOVER"), (theme::ctl_hi(), "CTL_HI")].into_iter().enumerate() {
        farbfeld(&p, x0 + i as f32 * 82.0, y + 14.0, c, n);
    }
    y += 86.0;
    titel(&p, x0, y, "Text und Akzente");
    for (i, (c, n)) in [(theme::t_hi(), "T_HI"), (theme::t(), "T"), (theme::t_2(), "T_2"), (theme::t_3(), "T_3"), (theme::t_aus(), "T_AUS"), (theme::amber(), "AKZENT"), (theme::yellow(), "YELLOW")].into_iter().enumerate() {
        farbfeld(&p, x0 + i as f32 * 82.0, y + 14.0, c, n);
    }
    y += 76.0;
    for (i, (c, n)) in [(theme::green(), "GREEN"), (theme::red(), "RED"), (theme::blau(), "BLAU"), (theme::eis(), "EIS"), (theme::line(), "LINE"), (theme::hair(), "HAIR"), (theme::fenster_rand(), "FENSTER_RAND")].into_iter().enumerate() {
        farbfeld(&p, x0 + i as f32 * 82.0, y + 14.0, c, n);
    }

    // ---- Schrift ----
    y += 92.0;
    titel(&p, x0, y, "Schriftstufen (Inter, Ziffern gleich breit)");
    y += 22.0;
    let stufen: [(f32, &str, &str); 9] = [
        (theme::FS_MIKRO, "FS_MIKRO 9", "Skalen, Achsenzahlen  +6  0  −6  −12  −24"),
        (theme::FS_KLEIN, "FS_KLEIN 10", "M S R I · ABSCHNITTSTITEL"),
        (theme::FS_NEBEN, "FS_NEBEN 11", "Nebenangaben, Slots, Clip-Namen  −3,2 dB"),
        (theme::FS_TEXT, "FS_TEXT 12", "Werkzeugleisten, Listen, Felder  1/16"),
        (theme::FS_BASIS, "FS_BASIS 13", "Menüs, Dialogtext, Spurnamen"),
        (theme::FS_TITEL, "FS_TITEL 15", "Titel von Panels und Dialogen"),
        (theme::FS_ANZEIGE, "FS_ANZEIGE 18", "0:00:31,113"),
        (theme::FS_ZAHL, "FS_ZAHL 23", "128   17 3 2"),
        (theme::FS_LOGO, "FS_LOGO 30", "−14,2"),
    ];
    for (g, name, probe) in stufen {
        let h = (g * 1.5).max(18.0).round();
        neben(&p, x0, y + h / 2.0, name);
        let font = if g >= theme::FS_TITEL { theme::schrift_semibold(g) } else { theme::schrift(g) };
        p.text(pos2(x0 + 110.0, y + h / 2.0), Align2::LEFT_CENTER, probe, font, theme::t());
        y += h + abstand::XS;
    }

    // ---- rechte Spalte: Abstände ----
    let mut y = 96.0;
    titel(&p, x1, y, "Abstände");
    y += 20.0;
    let reihe = [("XXS", abstand::XXS), ("XS", abstand::XS), ("S", abstand::S), ("M", abstand::M), ("L", abstand::L), ("XL", abstand::XL), ("XXL", abstand::XXL), ("XXXL", abstand::XXXL)];
    let mut x = x1;
    for (n, a) in reihe {
        p.rect_filled(malen::px_rect(Rect::from_min_size(pos2(x, y), vec2(a, 22.0)), p.pixels_per_point()), 0.0, theme::amber());
        p.text(pos2(x, y + 34.0), Align2::LEFT_CENTER, format!("{n} {a}"), theme::schrift(theme::FS_KLEIN), theme::t_2());
        x += a.max(44.0) + abstand::XL;
    }

    // ---- Höhen ----
    y += 70.0;
    titel(&p, x1, y, "Höhen von Bedienelementen");
    y += 14.0;
    let mut x = x1;
    for (n, h, wo) in [("H_XS 18", theme::H_XS, "M S R I, Slots"), ("H_S 22", theme::H_S, "Felder, Listen"), ("H_M 26", theme::H_M, "Editoren, Dialoge"), ("H_L 32", theme::H_L, "Kopfzeile")] {
        let r = Rect::from_min_size(pos2(x, y + (theme::H_L - h)), vec2(124.0, h));
        knopf_bild(&p, r, n, Knopf::Normal, Zustand::default());
        p.text(pos2(x, y + theme::H_L + 12.0), Align2::LEFT_CENTER, wo, theme::schrift(theme::FS_KLEIN), theme::t_2());
        x += 124.0 + abstand::M;
    }

    // ---- Radien und Linien ----
    y += 76.0;
    titel(&p, x1, y, "Eckenradien und Linien");
    y += 14.0;
    let mut x = x1;
    for (n, r, wo) in [("0", 0.0, "Raster, Pegel"), ("RADIUS_S 2", theme::RADIUS_S, "Marken, Noten, Clips"), ("RADIUS_M 4", theme::RADIUS_M, "Bedienelemente"), ("RADIUS_L 6", theme::RADIUS_L, "Panels, Menüs, Dialoge")] {
        let re = Rect::from_min_size(pos2(x, y), vec2(124.0, 40.0));
        p.rect_filled(re, egui::CornerRadius::same(r as u8), theme::ctl());
        p.text(re.center(), Align2::CENTER_CENTER, n, theme::schrift_medium(theme::FS_NEBEN), theme::t());
        p.text(pos2(x, y + 52.0), Align2::LEFT_CENTER, wo, theme::schrift(theme::FS_KLEIN), theme::t_2());
        x += 124.0 + abstand::M;
    }
    y += 78.0;
    malen::hstrich(&p, x1, x1 + 250.0, y, theme::t_2());
    neben(&p, x1 + 262.0, y, "Linie: 1 Gerätepixel");
    y += 16.0;
    let ppp = p.pixels_per_point();
    let ys = malen::px(y, ppp);
    p.rect_filled(Rect::from_min_max(pos2(x1, ys), pos2(x1 + 250.0, ys + theme::linie_stark(ppp))), 0.0, theme::t_hi());
    neben(&p, x1 + 262.0, y, "betont: 2 Gerätepixel");

    // ---- Zustände ----
    y += 34.0;
    titel(&p, x1, y, "Zustände (theme::knopf_farben)");
    y += 16.0;
    let z0 = Zustand::default();
    let spalten = [("normal", z0), ("Maus darüber", Zustand { hover: true, ..z0 }), ("gedrückt", Zustand { hover: true, gedrueckt: true, ..z0 }), ("an", Zustand { an: true, ..z0 }), ("aus", Zustand { aus: true, ..z0 })];
    for (i, (n, _)) in spalten.iter().enumerate() {
        p.text(pos2(x1 + 74.0 + i as f32 * 98.0 + 45.0, y), Align2::CENTER_CENTER, *n, theme::schrift(theme::FS_KLEIN), theme::t_2());
    }
    y += 12.0;
    for (name, art) in [("Normal", Knopf::Normal), ("Still", Knopf::Still), ("Akzent", Knopf::Akzent)] {
        neben(&p, x1, y + theme::H_M / 2.0, name);
        for (i, (_, z)) in spalten.iter().enumerate() {
            let r = Rect::from_min_size(pos2(x1 + 74.0 + i as f32 * 98.0, y), vec2(90.0, theme::H_M));
            knopf_bild(&p, r, "Sichern", art, *z);
        }
        y += theme::H_M + abstand::M;
    }

    // ---- Bausteine (echt, bedienbar) ----
    y += abstand::M;
    titel(&p, x1, y, "Bausteine");
    y += 14.0 + theme::H_L / 2.0;
    let segs = [Segment::text("Mixer").an(true), Segment::text("Geräte"), Segment::text("Editor")];
    let (_, r) = malen::grp(ui, Id::unique("mb-g1"), pos2(x1, y), GrpArt::Klein, &segs);
    let segs = [Segment::icon(malen::Icon::Back), Segment::icon(malen::Icon::Rew), Segment::icon(malen::Icon::Fwd)];
    let (_, r2) = malen::grp(ui, Id::unique("mb-g2"), pos2(r.max.x + abstand::XL, y), GrpArt::Transport, &segs);
    let segs = [Segment { icon: Some(malen::Icon::History), text: Some("v14".into()), klein: Some("Drop überarbeitet".into()), chevron: true, ..Default::default() }];
    malen::grp(ui, Id::unique("mb-g3"), pos2(r2.max.x + abstand::XL, y), GrpArt::Normal, &segs);
    y += theme::H_L / 2.0 + abstand::L;
    let mut x = x1;
    for (i, (art, an)) in [(Schalter::Stumm, false), (Schalter::Solo, false), (Schalter::Aufnahme, false), (Schalter::Mithoeren, false), (Schalter::Stumm, true), (Schalter::Solo, true), (Schalter::Aufnahme, true), (Schalter::Mithoeren, true)].into_iter().enumerate() {
        widgets::schalter(ui, Rect::from_min_size(pos2(x, y), vec2(24.0, theme::H_XS)), Id::unique(("mb-s", i)), art, an);
        x += 24.0 + if i == 3 { abstand::XL } else { abstand::XS };
    }
    widgets::auswahlfeld(ui, Rect::from_min_size(pos2(x + abstand::XL, y), vec2(92.0, theme::H_XS)), Id::unique("mb-a"), "Music Bus");
    // Menü
    let mr = Rect::from_min_size(pos2(x1 + 400.0, y - 6.0), vec2(232.0, 10.0));
    let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(mr.min, vec2(232.0, 200.0))));
    malen::menue_rahmen().show(&mut kind, |ui| {
        ui.set_width(220.0);
        malen::menue_titel(ui, "Spur");
        malen::menue_eintrag(ui, "Umbenennen", "F2", true);
        malen::menue_eintrag(ui, "Duplizieren", "Strg+D", true);
        malen::menue_eintrag(ui, "Einfrieren", malen::HAKEN, true);
        malen::menue_trenner(ui);
        malen::menue_eintrag(ui, "Auftauen", "", false);
    });
    // Knöpfe eines Dialogs
    let kr = Rect::from_min_size(pos2(x1, y + theme::H_XS + abstand::XL), vec2(320.0, theme::H_M));
    let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(kr).layout(egui::Layout::left_to_right(egui::Align::Center)));
    kind.spacing_mut().item_spacing.x = abstand::M;
    malen::knopf(&mut kind, "Abbrechen", false);
    malen::knopf(&mut kind, "Exportieren", true);
    malen::knopf_art(&mut kind, "Ändern …", Knopf::Normal, false);
    // Neue Bausteine: Eingabefeld, Kippschalter, Abzeichen, Tastenkappen
    let y_neu = kr.max.y + abstand::L;
    let mut probe_suche = String::from("Serum");
    malen::eingabefeld(ui, Rect::from_min_size(pos2(x1, y_neu), vec2(150.0, theme::H_M)), Id::unique("mb-suche"), &mut probe_suche, "Suchen …", theme::schrift(theme::FS_TEXT), true);
    let ky = y_neu + (theme::H_M - 16.0) / 2.0;
    widgets::kippschalter_zeichnen(&p, Rect::from_min_size(pos2(x1 + 162.0, ky), vec2(30.0, 16.0)), Zustand::default());
    widgets::kippschalter_zeichnen(&p, Rect::from_min_size(pos2(x1 + 200.0, ky), vec2(30.0, 16.0)), Zustand::default().an(true));
    let br = malen::abzeichen(&p, pos2(x1 + 242.0, y_neu + theme::H_M / 2.0), Align2::LEFT_CENTER, "Summen · 3", theme::deckend(theme::akzent(), 0.18), theme::akzent());
    malen::abzeichen(&p, pos2(br.max.x + abstand::S, y_neu + theme::H_M / 2.0), Align2::LEFT_CENTER, "Eingefroren", theme::EIS_MARKE_BG, theme::eis());
    let y_chips = y_neu + theme::H_M + abstand::M;
    let tc1 = malen::taste_chip(&p, pos2(x1 + 120.0, y_chips + theme::H_XS / 2.0), "Strg+Z", false);
    malen::taste_chip(&p, pos2(tc1.min.x - abstand::S, y_chips + theme::H_XS / 2.0), "Leertaste", true);
    let _ = ui.allocate_rect(Rect::from_min_size(pos2(0.0, 0.0), vec2(B, H)), Sense::hover());
}

fn main() {
    let aus = PathBuf::from(std::env::args().nth(1).expect("Zielordner fehlt"));
    std::fs::create_dir_all(&aus).unwrap();
    for ppp in [1.7f32, 1.0] {
        let mut hh = Harness::builder().with_size(vec2(B, H)).with_pixels_per_point(ppp).with_context_setup(|ctx| theme::einrichten(ctx)).wgpu().build_ui(blatt);
        hh.step();
        hh.step();
        let ziel = aus.join(format!("musterblatt@{ppp}.png"));
        hh.render().unwrap().save(&ziel).unwrap();
        println!("{}", ziel.display());
    }
}
