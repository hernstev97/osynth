//! Ausgangspegel, Pegelminderung und das Lautheitsfeld des Limiters (`aussehen-limiter.md`,
//! Abschnitt 5): Meter aus waagerechten Segmenten (3 Punkte hoch, 1 Punkt Lücke), Zahlen der
//! Höchstwerte darüber (Klick setzt zurück).
//!
//! **Ausgangspegel** je Kanal: unten hell der K-bewertete Pegel über 400 ms, darüber gedämpft
//! bis zur Spitze im Augenblick, ein helles Segment hält die höchste Spitze, eine Marke über
//! beide Kanäle zeigt die momentane Lautheit. Mit „TP“ misst er wahre Spitzen. Bei 1:1 Abhören
//! ist er gelb.
//!
//! **Lautheitsfeld** (nur beim Maßstab „Lautheit“): drei Balken (breit die gewählte Zeitskala,
//! schmal die beiden anderen), Skala +9 oder +18 LU über dem Ziel, der Zielknopf sitzt auf Höhe
//! des Ziels, über dem Ziel wird das Meter rot. Verbindungslinien führen jede Zahl der dB-Skala
//! auf dieselbe Zahl der Lautheitsskala. Darunter die große Zahl, die Zeitskala, Anhalten und
//! Zurücksetzen.
use super::{Massstab, PAL, Plan, Zustand, farbe, pegel_text, zeit_index};
use crate::eigen::vorbild::{self, deck, heller, hex, misch};
use crate::eigen::{Umfeld, bedien};
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use osynth_modell::{LimiterEinstellung, LimiterLautheit, LimiterLautheitsSkala, LimiterLautheitsZeit, LimiterLautheitsZiel, ParamBereich, ParamEinheit};
use std::sync::atomic::Ordering;

/// Kurzform eines Lautheitsziels für den Zielknopf („−14 (Strm)“)
pub(crate) fn ziel_kurz(l: &LimiterLautheit) -> String {
    let zahl = theme::zahl(l.ziel_lufs(), if l.ziel == LimiterLautheitsZiel::Eigen && l.ziel_eigen_lufs.fract() != 0.0 { 1 } else { 0 });
    match l.ziel {
        LimiterLautheitsZiel::Cd => format!("{zahl} (CD)"),
        LimiterLautheitsZiel::Streaming => format!("{zahl} (Strm)"),
        LimiterLautheitsZiel::Ebu => format!("{zahl} (EBU)"),
        LimiterLautheitsZiel::Atsc => format!("{zahl} (ATSC)"),
        LimiterLautheitsZiel::Eigen => format!("{zahl} LUFS"),
    }
}

/// Text des Skalenknopfs: „EBU +9“ beim Ziel der EBU, sonst nach dem Ziel
pub(crate) fn skala_kurz(l: &LimiterLautheit) -> String {
    let vorsatz = match l.ziel {
        LimiterLautheitsZiel::Cd => "CD",
        LimiterLautheitsZiel::Streaming => "Strm",
        LimiterLautheitsZiel::Ebu => "EBU",
        LimiterLautheitsZiel::Atsc => "ATSC",
        LimiterLautheitsZiel::Eigen => "Ziel",
    };
    format!("{vorsatz} {}", if l.skala == LimiterLautheitsSkala::Plus18 { "+18" } else { "+9" })
}

/// Farbe des Lautheitsmeters bei `lu` relativ zum Ziel (positiv: darüber). Über dem Ziel geht
/// sie innerhalb von 1 LU von Gelb über Orange in Rot über.
pub(crate) fn laut_farbe(lu: f32) -> Color32 {
    if lu > 0.0 {
        return misch(farbe::LAUT_VERLAUF[0].1, farbe::LAUT_ROT, lu);
    }
    let d = -lu;
    let v = &farbe::LAUT_VERLAUF;
    for w in v.windows(2) {
        if d <= w[1].0 {
            return misch(w[0].1, w[1].1, (d - w[0].0) / (w[1].0 - w[0].0).max(1.0e-6));
        }
    }
    v[v.len() - 1].1
}

/// Raster der Segmente: Höhe und Schritt in Punkten, auf Gerätepixel gerundet.
fn raster(ppp: f32) -> (f32, f32) {
    let schritt = (4.0 * ppp).round().max(2.0) / ppp;
    let hoehe = ((3.0 * ppp).round().max(1.0) / ppp).min(schritt - 1.0 / ppp);
    (hoehe, schritt)
}

/// Segmente einer Spalte zeichnen: `farbe` bekommt die Mitte des Segments (y) und liefert seine
/// Farbe. `rund`: Eckenradius (die Segmente des Lautheitsmeters laufen rund aus).
fn segmente(p: &Painter, spalte: Rect, ppp: f32, rund: f32, farbe: impl Fn(f32) -> Color32) {
    let (hoehe, schritt) = raster(ppp);
    if !(spalte.height() > 0.0 && schritt > 0.0) {
        return;
    }
    let n = ((spalte.height() + 0.01) / schritt).floor().min(2048.0) as usize;
    if n == 0 {
        return;
    }
    if rund == 0.0 {
        let mut mesh = egui::Mesh::default();
        mesh.reserve_vertices(n * 4);
        mesh.reserve_triangles(n * 2);
        let x0 = spalte.left();
        let x1 = spalte.right();
        for i in 0..n {
            let y0 = spalte.top() + i as f32 * schritt;
            let y1 = y0 + hoehe;
            let c = farbe(y0 + hoehe * 0.5);
            let v = mesh.vertices.len() as u32;
            mesh.colored_vertex(pos2(x0, y0), c);
            mesh.colored_vertex(pos2(x1, y0), c);
            mesh.colored_vertex(pos2(x1, y1), c);
            mesh.colored_vertex(pos2(x0, y1), c);
            mesh.add_triangle(v, v + 1, v + 2);
            mesh.add_triangle(v, v + 2, v + 3);
        }
        p.add(Shape::mesh(mesh));
    } else {
        for i in 0..n {
            let y = spalte.top() + i as f32 * schritt;
            p.rect_filled(Rect::from_min_max(pos2(spalte.left(), y), pos2(spalte.right(), y + hoehe)), rund, farbe(y + hoehe * 0.5));
        }
    }
}

/// Meter und (beim Maßstab „Lautheit“) das Lautheitsfeld zeichnen und bedienen.
pub(crate) fn zeichnen(ui: &mut Ui, plan: &Plan, l: &mut LimiterEinstellung, u: &Umfeld, z: &mut Zustand) {
    let ctx = ui.ctx().clone();
    let ppp = ui.pixels_per_point();
    let id = Id::unique(("osynth-limiter-meter", u.plugin_id));
    let p = ui.painter().with_clip_rect(plan.gesamt.intersect(ui.clip_rect()));
    let sk = plan.skala;
    let m = plan.meter;
    let ms = z.messung;
    let art = z.tp_messen as usize;
    let schrift_zahl = theme::schrift(theme::FS_NEBEN);
    let y_zahl = sk.oben - 11.0;

    // --- Grund der beiden Meter
    let grund = Rect::from_min_max(pos2(m.left() + 2.0, sk.oben - 1.0), pos2(m.right(), plan.fuss.top()));
    p.rect_filled(grund, 0.0, PAL.schacht);
    let halb = (1.0 / ppp).max(0.5);
    let aus = [Rect::from_min_max(pos2(m.left() + 3.0, sk.oben), pos2(m.left() + 18.5, sk.unten)), Rect::from_min_max(pos2(m.left() + 18.5 + halb, sk.oben), pos2(m.left() + 34.5, sk.unten))];
    let gr = [Rect::from_min_max(pos2(m.left() + 35.5, sk.oben), pos2(m.left() + 49.5, sk.unten)), Rect::from_min_max(pos2(m.left() + 49.5 + halb, sk.oben), pos2(m.left() + 65.5, sk.unten))];
    let (seg_h, _) = raster(ppp);

    // --- Ausgangspegel
    let (hell, dunkel, spitze_oben, spitze_unten, marke) = if l.einheit_abhoeren {
        (farbe::EINHEIT_GELB[1], farbe::EINHEIT_GELB[0], hex(0x8a7a44), hex(0x6f6438), hex(0xfff0a8))
    } else {
        (PAL.meter[2], PAL.meter[0], hex(0x7f86a2), hex(0x70758f), PAL.meter_spitze)
    };
    let y_k = sk.y(-ms_lage_k(sk.art));
    for k in 0..2 {
        let y_spitze = sk.y(ms.aus_db[art][k]);
        let y_rms = sk.y(ms.kanal_db[k]).max(y_spitze);
        let y_halt = sk.y(ms.aus_halt[art][k].db);
        let leuchtet = ms.aus_db[art][k] > sk.boden_db;
        let leer = PAL.segment_aus;
        segmente(&p, aus[k], ppp, 0.0, |y| {
            if leuchtet && y >= y_rms {
                // heller Teil: oben am hellsten, nach unten dunkler
                misch(hell, dunkel, ((y - y_rms) / (sk.unten - y_rms).max(1.0)).clamp(0.0, 1.0))
            } else if leuchtet && y >= y_spitze {
                misch(spitze_oben, spitze_unten, ((y - sk.oben) / (sk.unten - sk.oben).max(1.0)).clamp(0.0, 1.0))
            } else if y < y_k {
                // K-Maßstäbe: die laute Zone oben ist rötlich
                misch(leer, PAL.rot, 0.22)
            } else {
                leer
            }
        });
        if ms.aus_halt[art][k].db > sk.boden_db {
            let (_, schritt) = raster(ppp);
            let y = sk.oben + ((y_halt - sk.oben) / schritt).floor() * schritt;
            p.rect_filled(Rect::from_min_max(pos2(aus[k].left(), y), pos2(aus[k].right(), y + seg_h)), 0.0, marke);
        }
    }
    // Marke der momentanen Lautheit über beide Kanäle
    if ms.lufs[0] > sk.boden_db && ms.lufs[0] > -100.0 {
        let (_, schritt) = raster(ppp);
        let y = sk.oben + ((sk.y(ms.lufs[0]) - sk.oben) / schritt).floor() * schritt;
        p.rect_filled(Rect::from_min_max(pos2(aus[0].left(), y), pos2(aus[1].right(), y + seg_h)), 0.0, deck(marke, 0.9));
    }

    // --- Pegelminderung: rot von oben
    for k in 0..2 {
        let y_m = sk.y(-ms.minderung_db[k]);
        let an = ms.minderung_db[k] > 0.02;
        segmente(&p, gr[k], ppp, 0.0, |y| if an && y - seg_h * 0.5 < y_m { PAL.rot } else { hex(0x2d1c22) });
        let halt = ms.minderung_gehalten(k);
        if halt > 0.05 {
            let (_, schritt) = raster(ppp);
            let y = sk.oben + ((sk.y(-halt) - sk.oben) / schritt).floor() * schritt;
            p.rect_filled(Rect::from_min_max(pos2(gr[k].left(), y), pos2(gr[k].right(), y + seg_h)), 0.0, heller(PAL.rot, 16));
        }
    }

    // --- Zahlen der Höchstwerte über den Metern; Klick setzt zurück
    let hoechst = ms.aus_hoechst[art];
    let zr = Rect::from_min_max(pos2(aus[0].left() - 2.0, y_zahl - 9.0), pos2(aus[1].right(), y_zahl + 8.0));
    let resp = ui.interact(zr, id.with("aus-zahl"), Sense::click());
    let aus_text = pegel_text(hoechst);
    let aus_name = format!("Höchster Pegel am Ausgang: {aus_text}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &aus_name));
    let f = if hoechst > 0.005 {
        PAL.rot_hell
    } else if z.tp_messen && hoechst > l.deckel_db as f32 + 0.05 {
        hex(0xf09a3a)
    } else if z.tp_messen {
        farbe::TP_ZAHL
    } else {
        PAL.text
    };
    p.text(zr.center(), Align2::CENTER_CENTER, &aus_text, schrift_zahl.clone(), if resp.hovered() { heller(f, 30) } else { f });
    if resp.clicked() {
        z.messung.zahlen_zuruecksetzen(true, false);
    }
    resp.on_hover_text(if z.tp_messen { "Höchste wahre Spitze am Ausgang (dBTP). Klick setzt zurück." } else { "Höchste Sample-Spitze am Ausgang (dBFS). Klick setzt zurück." });
    let zr = Rect::from_min_max(pos2(gr[0].left(), y_zahl - 9.0), pos2(gr[1].right(), y_zahl + 8.0));
    let resp = ui.interact(zr, id.with("gr-zahl"), Sense::click());
    let gr_text = if ms.minderung_hoechst < 0.05 { "0,0".to_string() } else { format!("−{}", theme::zahl(ms.minderung_hoechst as f64, 1)) };
    let gr_name = format!("Größte Pegelminderung: {gr_text}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &gr_name));
    p.text(zr.center(), Align2::CENTER_CENTER, &gr_text, schrift_zahl.clone(), if resp.hovered() { PAL.text } else { farbe::ZAHL_GRAU });
    if resp.clicked() {
        z.messung.zahlen_zuruecksetzen(false, true);
    }
    resp.on_hover_text("Größte Pegelminderung (dB). Klick setzt zurück.");

    if let Some(feld) = plan.laut {
        lautheit(ui, &p, plan, feld, l, u, z, id);
    }
    let _ = ctx;
}

/// K-Maßstäbe: so viele dB unter Vollaussteuerung beginnt die laute Zone (4 dB über ihrer 0);
/// bei den anderen Maßstäben gibt es keine.
fn ms_lage_k(art: Massstab) -> f32 {
    super::massstab_k(art).map(|k| k - 4.0).unwrap_or(-1000.0)
}

/// S-Bogen von (`x0`, `y0`) nach (`x1`, `y1`): waagerecht hinaus, waagerecht hinein.
fn s_bogen(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Pos2> {
    let n = 18;
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let s = t * t * (3.0 - 2.0 * t);
            pos2(x0 + (x1 - x0) * t, y0 + (y1 - y0) * s)
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn knopf(ui: &mut Ui, rect: Rect, id: Id, text: &str, name: &str, farbe: Color32) -> egui::Response {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let p = ui.painter();
    let auf = if resp.hovered() || offen { 14 } else { 0 };
    vorbild::schatten(p, rect, 3.0, vec2(0.0, 1.0), 4.0, Color32::from_black_alpha(110));
    p.rect_filled(rect.expand(1.0), 4.0, hex(0x1b1a20));
    crate::eigen::rack::flaeche_senkrecht(p, rect, 3.0, heller(PAL.knopf, auf), heller(PAL.knopf_klein, auf));
    widgets::text_gekuerzt(p, rect.shrink2(vec2(3.0, 0.0)), Align2::CENTER_CENTER, text, theme::schrift(theme::FS_NEBEN), farbe);
    resp
}

#[allow(clippy::too_many_arguments)]
fn lautheit(ui: &mut Ui, p: &Painter, plan: &Plan, feld: Rect, l: &mut LimiterEinstellung, u: &Umfeld, z: &mut Zustand, id: Id) {
    let ctx = ui.ctx().clone();
    let ppp = ui.pixels_per_point();
    let sk = plan.skala;
    let ms = z.messung;
    let laut = l.lautheit.clone();
    let ziel = laut.ziel_lufs() as f32;
    let (lu_unten, lu_oben) = laut.skala.bereich_lu();
    let (unten_lufs, oben_lufs) = (ziel + lu_unten as f32, ziel + lu_oben as f32);
    let r = feld.right();
    // Lautheitsmeter: oben auf der 0-dB-Linie, unten Platz für den großformatigen Dot-Matrix-Messblock
    let (y0, y1) = (sk.oben, (plan.fuss.top() - 134.0).max(sk.oben + 60.0));
    let y_lu = |lufs: f32| y0 + ((oben_lufs - lufs) / (oben_lufs - unten_lufs)).clamp(0.0, 1.0) * (y1 - y0);
    let wahl = zeit_index(laut.zeit);
    let andere: [usize; 2] = match wahl {
        0 => [1, 2],
        1 => [0, 2],
        _ => [0, 1],
    };
    let balken = [Rect::from_min_max(pos2(r - 122.5, y0), pos2(r - 92.5, y1)), Rect::from_min_max(pos2(r - 91.0, y0), pos2(r - 84.0, y1)), Rect::from_min_max(pos2(r - 82.5, y0), pos2(r - 76.0, y1))];
    let werte = [ms.lufs[wahl], ms.lufs[andere[0]], ms.lufs[andere[1]]];
    let buchstabe = |i: usize| ["M", "S", "I"][i];

    // --- Verbindungslinien: jede Zahl der dB-Skala auf dieselbe Zahl der Lautheitsskala
    let (x_a, x_b) = (feld.left() + 1.0, r - 124.0);
    let schritt = if laut.skala == LimiterLautheitsSkala::Plus18 { 6.0 } else { 3.0 };
    let mut marke = oben_lufs;
    let mut marken = Vec::new();
    while marke >= unten_lufs - 0.01 {
        marken.push(marke);
        marke -= schritt;
    }
    for (i, w) in marken.iter().enumerate() {
        if *w <= 0.0 {
            let hell = 0.5 + 0.5 * (i as f32 / marken.len().max(1) as f32);
            let mut zug = vec![pos2(x_a, sk.y(*w))];
            zug.extend(s_bogen(x_a + 6.0, sk.y(*w), x_b - 14.0, y_lu(*w)));
            zug.push(pos2(x_b, y_lu(*w)));
            p.add(Shape::line(zug, Stroke::new(1.0, deck(hex(0x3a383d), hell))));
        }
        // kurzer Strich rechts am Meter, daneben die Zahl (oben sitzt der Skalenknopf, am Ziel der Zielknopf)
        p.line_segment([pos2(r - 74.0, y_lu(*w)), pos2(r - 62.0, y_lu(*w))], Stroke::new(1.0, hex(0x3a383d)));
        if i > 0 && (*w - ziel).abs() > 0.01 {
            let text = if laut.relativ { super::mit_vorzeichen((*w - ziel) as f64).replace(",0", "") } else { theme::zahl(*w as f64, 0) };
            p.text(pos2(r - 48.5, y_lu(*w)), Align2::LEFT_CENTER, text, theme::schrift(theme::FS_NEBEN), hex(0xc9c8ca));
        }
    }

    // --- die drei Balken
    let hat_wert = |w: f32| w > -100.0;
    for (i, b) in balken.iter().enumerate() {
        let w = werte[i];
        let y_w = y_lu(w);
        let an = hat_wert(w) && w > unten_lufs;
        segmente(p, *b, ppp, 1.5, |y| {
            let lu = lu_oben as f32 - (y - y0) / (y1 - y0) * (lu_oben - lu_unten) as f32;
            if an && y >= y_w - 0.5 {
                laut_farbe(lu)
            } else if lu > 0.0 {
                farbe::LAUT_AUS_ROT
            } else {
                farbe::LAUT_AUS
            }
        });
    }
    let schrift_mikro = theme::schrift(theme::FS_MIKRO);
    p.text(pos2(balken[0].center().x, y1 + 9.0), Align2::CENTER_CENTER, buchstabe(wahl), schrift_mikro.clone(), farbe::ZAHL_GRAU);
    p.text(pos2(balken[1].center().x, y1 + 9.0), Align2::CENTER_CENTER, buchstabe(andere[0]), schrift_mikro.clone(), farbe::ZAHL_GRAU);
    p.text(pos2(balken[2].center().x + 0.5, y1 + 9.0), Align2::CENTER_CENTER, buchstabe(andere[1]), schrift_mikro.clone(), farbe::ZAHL_GRAU);

    // --- Linie vom Ende der Lautheitslinie im Verlauf zum Wert am Meter
    let w = werte[0];
    if hat_wert(w) && w > unten_lufs && w <= 0.0 {
        let f = deck(laut_farbe(w - ziel), 0.85);
        let mut zug = vec![pos2(x_a, sk.y(w))];
        zug.extend(s_bogen(x_a + 6.0, sk.y(w), x_b - 14.0, y_lu(w)));
        zug.push(pos2(x_b, y_lu(w)));
        p.add(Shape::line(zug, Stroke::new(1.2, f)));
    }

    // --- Lautheitsbereich (LRA): Klammer links am Meter, nur bei „Integriert“
    // Die Klammer reicht von der unteren zur oberen Grenze des Bereichs (10. und 95. Perzentil
    // der Kurzzeitwerte), nicht symmetrisch um die integrierte Lautheit.
    if laut.zeit == LimiterLautheitsZeit::Integriert && hat_wert(ms.lufs[2]) && ms.bereich_lu > 0.05 && hat_wert(ms.bereich_grenzen[0]) && hat_wert(ms.bereich_grenzen[1]) {
        let (yo, yu) = klammer_lage(y_lu(ms.bereich_grenzen[1]), y_lu(ms.bereich_grenzen[0]), y0, y1);
        let ym = 0.5 * (yo + yu);
        let x = balken[0].left() - 6.0;
        let orange = hex(0xf0a23a);
        p.add(Shape::line(vec![pos2(x + 4.0, yo), pos2(x, yo), pos2(x, yu), pos2(x + 4.0, yu)], Stroke::new(1.5, orange)));
        p.text(pos2(x - 5.0, ym - 6.0), Align2::RIGHT_CENTER, "LRA", theme::schrift(theme::FS_KLEIN), orange);
        p.text(pos2(x - 5.0, ym + 6.0), Align2::RIGHT_CENTER, theme::zahl(ms.bereich_lu as f64, 1), theme::schrift(theme::FS_KLEIN), orange);
        let klammer = Rect::from_min_max(pos2(x - 2.0, yo), pos2(x + 5.0, yu));
        let text = format!("Lautheitsbereich {} LU: {} bis {} LUFS", theme::zahl(ms.bereich_lu as f64, 1), theme::zahl(ms.bereich_grenzen[0] as f64, 1), theme::zahl(ms.bereich_grenzen[1] as f64, 1));
        let resp = ui.interact(klammer, id.with("laut-bereich"), Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
        resp.on_hover_text(text.clone());
    }

    // --- Höchstwert über dem Meter (bei „Integriert“ wählbar: momentan oder Kurzzeit)
    let kurzzeit = match laut.zeit {
        LimiterLautheitsZeit::Momentan => false,
        LimiterLautheitsZeit::Kurzzeit => true,
        LimiterLautheitsZeit::Integriert => laut.hoechstwert_kurzzeit,
    };
    let hoechst = ms.lufs_hoechst[kurzzeit as usize];
    let wert_text = |w: f32| -> String {
        if !hat_wert(w) {
            "−∞".to_string()
        } else if laut.relativ {
            super::mit_vorzeichen((w - ziel) as f64)
        } else {
            theme::zahl(w as f64, 1)
        }
    };
    let vorsatz = if laut.zeit == LimiterLautheitsZeit::Integriert { if kurzzeit { "Max S: " } else { "Max M: " } } else { "" };
    let text = format!("{vorsatz}{}", wert_text(hoechst));
    let hr = Rect::from_center_size(pos2(balken[0].center().x - if vorsatz.is_empty() { 0.0 } else { 18.0 }, sk.oben - 11.0), vec2(if vorsatz.is_empty() { 44.0 } else { 84.0 }, 17.0));
    let resp = ui.interact(hr, id.with("laut-hoechst"), Sense::click());
    let name = format!("Höchste Lautheit: {}", wert_text(hoechst));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    p.text(hr.center(), Align2::CENTER_CENTER, &text, theme::schrift(theme::FS_NEBEN), if resp.hovered() { PAL.text } else { farbe::ZAHL_GRAU });
    if resp.clicked() && laut.zeit == LimiterLautheitsZeit::Integriert {
        l.lautheit.hoechstwert_kurzzeit = !laut.hoechstwert_kurzzeit;
    }
    resp.on_hover_text(if laut.zeit == LimiterLautheitsZeit::Integriert { "Höchste momentane oder höchste Kurzzeit-Lautheit seit dem Zurücksetzen. Klick wechselt." } else { "Höchste Lautheit dieser Zeitskala seit dem Zurücksetzen" });

    // --- Skalenknopf oben rechts
    let sr = Rect::from_min_max(pos2(r - 67.0, sk.oben - 10.0), pos2(r - 4.0, sk.oben + 8.0));
    let sname = format!("Lautheitsskala: {}", skala_kurz(&laut));
    let resp = knopf(ui, sr, id.with("laut-skala"), &skala_kurz(&laut), &sname, PAL.text);
    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(210.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(210.0 - theme::abstand::L);
        malen::menue_titel(ui, "Skala der Lautheit");
        for (s, text) in [(LimiterLautheitsSkala::Plus9, "+9 LU über dem Ziel"), (LimiterLautheitsSkala::Plus18, "+18 LU über dem Ziel")] {
            if bedien::eintrag(ui, text, laut.skala == s).clicked() {
                l.lautheit.skala = s;
                ui.close();
            }
        }
        malen::menue_trenner(ui);
        if bedien::eintrag(ui, "Absolut (LUFS)", !laut.relativ).clicked() {
            l.lautheit.relativ = false;
            ui.close();
        }
        if bedien::eintrag(ui, "Relativ zum Ziel (LU)", laut.relativ).clicked() {
            l.lautheit.relativ = true;
            ui.close();
        }
    });

    // --- Zielknopf auf Höhe des Ziels
    let zy = y_lu(ziel).clamp(sr.bottom() + 12.0, y1);
    let tr = Rect::from_min_max(pos2(r - 67.0, zy - 9.0), pos2(r - 4.0, zy + 9.0));
    let ziel_id = id.with("laut-ziel");
    let zahl = ziel_id.with("zahl");
    let eigen_bereich = ParamBereich::linear(-60.0, 0.0, -16.0, ParamEinheit::Db);
    if bedien::eingabe_bei(&ctx, zahl) {
        if let Some(w) = bedien::zahlenfeld(ui, tr, zahl, "Eigenes Lautheitsziel", "", laut.ziel_eigen_lufs, &eigen_bereich, PAL.text_hell).wert {
            l.lautheit.ziel_eigen_lufs = (w * 10.0).round() / 10.0;
            l.lautheit.ziel = LimiterLautheitsZiel::Eigen;
        }
    } else {
        let zname = format!("Lautheitsziel: {}", ziel_kurz(&laut));
        let resp = knopf(ui, tr, ziel_id, &ziel_kurz(&laut), &zname, PAL.text);
        let mut eigen = false;
        egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(220.0).show(|ui| {
            malen::menue_buendig(ui);
            ui.set_min_width(220.0 - theme::abstand::L);
            malen::menue_titel(ui, "Lautheitsziel (LUFS)");
            for zl in LimiterLautheitsZiel::ALLE {
                let text = if zl == LimiterLautheitsZiel::Eigen { format!("Eigenes Ziel ({}) …", theme::zahl(laut.ziel_eigen_lufs, 1)) } else { zl.name().to_string() };
                if bedien::eintrag(ui, &text, laut.ziel == zl).clicked() {
                    l.lautheit.ziel = zl;
                    eigen = zl == LimiterLautheitsZiel::Eigen;
                    ui.close();
                }
            }
        });
        if eigen {
            // eigener Wert: gleich eintippen
            bedien::eingabe_starten(&ctx, zahl, &theme::zahl(laut.ziel_eigen_lufs, 1));
        }
        resp.on_hover_text("Lautheitsziel: der Wert, an dem die integrierte Lautheit ankommen soll. Darüber wird das Meter rot.");
    }

    // --- Großformatiger 5×7-Dot-Matrix-Messblock (INT LUFS / PEAK dBTP / GR dB + LED-Balken)
    let dm_r = Rect::from_min_max(pos2(feld.left() + 8.0, y1 + 18.0), pos2(r - 6.0, plan.fuss.top() - 32.0));
    let gross = wert_text(w);
    let resp = ui.interact(dm_r, id.with("laut-zahl"), Sense::hover());
    let gname = format!("Lautheit {}: {gross}", LimiterLautheitsZeit::NAMEN[wahl]);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &gname));
    let int_led = if !hat_wert(w) {
        crate::dotmatrix::LedFarbe::Gedimmt
    } else if w > ziel + 0.2 {
        crate::dotmatrix::LedFarbe::Rot
    } else {
        crate::dotmatrix::LedFarbe::Weiss
    };
    let art = z.tp_messen as usize;
    let peak_val = ms.aus_hoechst[art];
    let peak_txt = pegel_text(peak_val);
    let peak_led = if peak_val > 0.005 {
        crate::dotmatrix::LedFarbe::Rot
    } else if peak_val > l.deckel_db as f32 + 0.05 {
        crate::dotmatrix::LedFarbe::Orange
    } else {
        crate::dotmatrix::LedFarbe::Weiss
    };
    let gr_now = ms.minderung_db[0].max(ms.minderung_db[1]);
    let gr_txt = if gr_now < 0.05 { "0,0".to_string() } else { format!("-{}", theme::zahl(gr_now as f64, 1)) };
    let gr_led = if gr_now > 0.2 { crate::dotmatrix::LedFarbe::Orange } else { crate::dotmatrix::LedFarbe::Gedimmt };
    let zeilen = [
        crate::dotmatrix::MessZeile {
            label: match laut.zeit {
                LimiterLautheitsZeit::Momentan => "MOM",
                LimiterLautheitsZeit::Kurzzeit => "KURZ",
                LimiterLautheitsZeit::Integriert => "INT",
            },
            wert: &gross,
            einheit: if laut.relativ { "LU" } else { "LUFS" },
            farbe: int_led,
        },
        crate::dotmatrix::MessZeile {
            label: "PEAK",
            wert: &peak_txt,
            einheit: if z.tp_messen { "dBTP" } else { "dBFS" },
            farbe: peak_led,
        },
        crate::dotmatrix::MessZeile {
            label: "GR",
            wert: &gr_txt,
            einheit: "dB",
            farbe: gr_led,
        },
    ];
    crate::dotmatrix::messblock(
        p,
        &ctx,
        dm_r,
        &zeilen,
        (gr_now / 12.0).clamp(0.0, 1.0),
        if gr_now > 6.0 { crate::dotmatrix::LedFarbe::Rot } else { crate::dotmatrix::LedFarbe::Orange },
    );

    // --- Anhalten, Zeitskala, Zurücksetzen
    let y_k = plan.fuss.top() - 19.0;
    let pause = u.geteilt.is_some_and(|g| g.anzeige.limiter.lautheit_pause.load(Ordering::Relaxed));
    let pr = Rect::from_center_size(pos2(r - 160.0, y_k), vec2(20.0, 20.0));
    let resp = ui.interact(pr, id.with("laut-pause"), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, pause, "Lautheitsmessung anhalten"));
    let fp = if pause { PAL.akzent } else if resp.hovered() { PAL.text_hell } else { PAL.text };
    if pause {
        // angehalten: Dreieck (weiter)
        p.add(Shape::convex_polygon(vec![pr.center() + vec2(-4.0, -6.0), pr.center() + vec2(-4.0, 6.0), pr.center() + vec2(6.0, 0.0)], fp, Stroke::NONE));
    } else {
        for dx in [-3.0, 3.0] {
            p.rect_filled(Rect::from_center_size(pr.center() + vec2(dx, 0.0), vec2(2.0, 11.0)), 0.5, fp);
        }
    }
    if resp.clicked()
        && let Some(g) = u.geteilt
    {
        g.anzeige.limiter.lautheit_pause.store(!pause, Ordering::Relaxed);
    }
    resp.on_hover_text(if pause { "Lautheitsmessung läuft weiter" } else { "Lautheitsmessung anhalten: Die Werte bleiben stehen" });

    let zr = Rect::from_min_max(pos2(r - 143.0, y_k - 9.0), pos2(r - 73.0, y_k + 9.0));
    let zname = format!("Zeitskala: {}", LimiterLautheitsZeit::NAMEN[wahl]);
    let resp = knopf(ui, zr, id.with("laut-zeit"), LimiterLautheitsZeit::NAMEN[wahl], &zname, PAL.text);
    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(200.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(200.0 - theme::abstand::L);
        malen::menue_titel(ui, "Zeitskala der Lautheit");
        for (zt, text) in LimiterLautheitsZeit::ALLE.iter().zip(["Momentan (400 ms)", "Kurzzeit (3 s)", "Integriert (seit dem Zurücksetzen)"]) {
            if bedien::eintrag(ui, text, laut.zeit == *zt).clicked() {
                l.lautheit.zeit = *zt;
                ui.close();
            }
        }
        malen::menue_trenner(ui);
        // wie im Vorbild: Die Messung beginnt mit der Wiedergabe neu, abschaltbar
        if bedien::eintrag(ui, "Beim Start der Wiedergabe zurücksetzen", laut.auto_reset).clicked() {
            l.lautheit.auto_reset = !laut.auto_reset;
            ui.close();
        }
    });

    let rr = Rect::from_center_size(pos2(r - 55.0, y_k), vec2(20.0, 20.0));
    let resp = ui.interact(rr, id.with("laut-zurueck"), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Messung zurücksetzen"));
    let fr = if resp.hovered() { PAL.text_hell } else { PAL.text };
    // Kreispfeil im Uhrzeigersinn: von 2 Uhr herum bis 12 Uhr, dort die Spitze
    let c = rr.center() + vec2(0.0, 0.5);
    let ort = |grad: f32, radius: f32| {
        let a = (grad - 90.0).to_radians();
        pos2(c.x + radius * a.cos(), c.y + radius * a.sin())
    };
    let n = 18;
    p.add(Shape::line((0..=n).map(|i| ort(55.0 + 305.0 * i as f32 / n as f32, 5.5)).collect(), Stroke::new(1.3, fr)));
    let ende = ort(0.0, 5.5);
    p.add(Shape::convex_polygon(vec![ende + vec2(3.2, 0.0), ende + vec2(-1.2, -3.0), ende + vec2(-1.2, 3.0)], fr, Stroke::NONE));
    if resp.clicked() {
        if let Some(g) = u.geteilt {
            g.anzeige.limiter.zuruecksetzen();
        }
        // wie im Vorbild: auch die Höchstwerte der anderen Meter
        z.messung.zahlen_zuruecksetzen(true, true);
        if z.anzeigeart == super::Anzeigeart::Alles {
            let mut s = z.speicher.lock();
            let ende = s.ende();
            s.alles.beginnen(ende);
        }
    }
    resp.on_hover_text("Integrierte Lautheit, Lautheitsbereich und alle Höchstwerte zurücksetzen");
}

/// Lage der Klammer des Lautheitsbereichs: oberes und unteres Ende (y), begrenzt auf die Höhe
/// des Meters `y0 … y1` und mindestens 8 Punkte hoch (sonst wäre ein schmaler Bereich nur ein Strich).
pub(crate) fn klammer_lage(y_oben: f32, y_unten: f32, y0: f32, y1: f32) -> (f32, f32) {
    let (mut o, mut u) = (y_oben.min(y_unten).clamp(y0, y1), y_oben.max(y_unten).clamp(y0, y1));
    if u - o < 8.0 {
        let m = (0.5 * (o + u)).clamp(y0 + 4.0, (y1 - 4.0).max(y0 + 4.0));
        o = m - 4.0;
        u = m + 4.0;
    }
    (o, u)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn klammer_liegt_an_den_grenzen_des_lautheitsbereichs() {
        // Meter von y 100 (oben) bis 400: die Klammer reicht von der oberen zur unteren Grenze
        assert_eq!(klammer_lage(150.0, 260.0, 100.0, 400.0), (150.0, 260.0));
        // vertauscht übergeben: dasselbe
        assert_eq!(klammer_lage(260.0, 150.0, 100.0, 400.0), (150.0, 260.0));
        // außerhalb der Skala: am Rand abgeschnitten
        assert_eq!(klammer_lage(40.0, 520.0, 100.0, 400.0), (100.0, 400.0));
        // sehr schmaler Bereich: mindestens 8 Punkte, um seine Mitte, im Meter
        assert_eq!(klammer_lage(200.0, 202.0, 100.0, 400.0), (197.0, 205.0));
        assert_eq!(klammer_lage(399.0, 400.0, 100.0, 400.0), (392.0, 400.0));
    }

    #[test]
    fn farbe_des_lautheitsmeters() {
        // OSYNTH A-Linie: am Ziel Signal-Orange, darunter Ocker→Warmweiß→Kobalt, darüber Signalrot
        assert_eq!(laut_farbe(0.0), farbe::LAUT_VERLAUF[0].1);
        assert_eq!(laut_farbe(-8.0), farbe::LAUT_VERLAUF[3].1);
        assert_eq!(laut_farbe(-30.0), farbe::LAUT_VERLAUF[7].1);
        assert_eq!(laut_farbe(1.5), farbe::LAUT_ROT);
        let ueber = laut_farbe(0.5);
        assert!(ueber.g() < farbe::LAUT_VERLAUF[0].1.g() && ueber.g() > farbe::LAUT_ROT.g(), "knapp über dem Ziel mischt es Richtung Signalrot");
        let m = laut_farbe(-1.35);
        assert!(m.g() > farbe::LAUT_VERLAUF[0].1.g() && m.g() < farbe::LAUT_VERLAUF[1].1.g());
    }

    #[test]
    fn knopftexte() {
        let mut l = LimiterLautheit::default();
        assert_eq!((ziel_kurz(&l), skala_kurz(&l)), ("−14 (Strm)".to_string(), "Strm +9".to_string()));
        l.ziel = LimiterLautheitsZiel::Ebu;
        l.skala = LimiterLautheitsSkala::Plus18;
        assert_eq!((ziel_kurz(&l), skala_kurz(&l)), ("−23 (EBU)".to_string(), "EBU +18".to_string()));
        l.ziel = LimiterLautheitsZiel::Eigen;
        l.ziel_eigen_lufs = -11.5;
        assert_eq!(ziel_kurz(&l), "−11,5 LUFS");
    }

    #[test]
    fn segmente_auf_dem_pixelraster() {
        for ppp in [1.0, 1.25, 1.7, 2.0] {
            let (h, s) = raster(ppp);
            assert!(((s * ppp).round() - s * ppp).abs() < 1e-4 && ((h * ppp).round() - h * ppp).abs() < 1e-4, "bei {ppp}: {h} / {s}");
            assert!(h < s && h > 0.0);
        }
        assert_eq!(raster(1.0), (3.0, 4.0));
    }
}
