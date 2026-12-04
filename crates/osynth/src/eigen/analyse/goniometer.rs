//! Modul 2 von OSYNTH Analyse (`OSY-111`): Goniometer / Vectorscope (Raute & Halbkreis).
//!
//! * **Raute (Lissajous):** 45°-gedrehte Raute im Einheitskreis (`M` vertikal, `S` horizontal,
//!   `L`/`R`-Diagonalen — ideal zum sofortigen Prüfen der „EDM-Mix-Raute“).
//! * **Halbkreis (Polar):** `L` bei −45°, `C` bei 0° oben, `R` bei +45°, Gegenphase > ±45° bis
//!   ±90° farblich rot markiert.
//! * Beide Modi mit vertikalem **Korrelationsmesser** (`+1 / 0 / −1`, Rot unter `0`),
//!   horizontalem **L/C/R-Balance-Balken**, **Nachleucht-Dauer** (`Kurz / Mittel / Lang`)
//!   und **Autoscale** (Klick aufs Display setzt den Zoom zurück).
use super::zustand::AnalyseUiZustand;
use crate::eigen::{Umfeld, kurve};
use crate::theme;
use crate::widgets;
use eframe::egui::epaint::{Mesh, Vertex};
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_modell::analyse::{AnalyseEinstellung, GoniometerModus};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

fn korr_farbe(k: f32) -> Color32 {
    if k < -0.02 {
        theme::ANALYSE_GONIO_GEGEN
    } else if k < 0.25 {
        theme::ANALYSE_PEAK
    } else {
        theme::ANALYSE_MID
    }
}

#[inline]
fn punkt_quad(mesh: &mut Mesh, c: Pos2, halb: f32, farbe: Color32) {
    let base = mesh.vertices.len() as u32;
    let uv = egui::epaint::WHITE_UV;
    mesh.vertices.push(Vertex { pos: pos2(c.x - halb, c.y - halb), uv, color: farbe });
    mesh.vertices.push(Vertex { pos: pos2(c.x + halb, c.y - halb), uv, color: farbe });
    mesh.vertices.push(Vertex { pos: pos2(c.x + halb, c.y + halb), uv, color: farbe });
    mesh.vertices.push(Vertex { pos: pos2(c.x - halb, c.y + halb), uv, color: farbe });
    mesh.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// Zeichnet das Goniometer / Vectorscope in `rect` für den gewählten Slot-Modus (`Raute` oder `Halbkreis`).
/// Gibt `true` zurück, wenn der Nutzer zum Autoscale-Reset auf das Scope geklickt hat.
pub fn zeichnen(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    modus: GoniometerModus,
    e: &AnalyseEinstellung,
    z: &AnalyseUiZustand,
    u: &Umfeld,
) -> bool {
    let ppp = ui.pixels_per_point();
    let rect = kurve::auf_pixel(rect, ppp);
    let p_out = ui.painter().clone();
    p_out.rect_filled(rect, theme::ecke_m(), theme::oled());
    if rect.width() < 70.0 || rect.height() < 64.0 {
        p_out.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
        return false;
    }

    let p = kurve::beschnitten(ui, rect);
    let dimm = if u.umgangen { 0.35 } else { 1.0 };

    // Live-Werte aus AnalyseAnzeige (Korrelation & L/C/R-Balance)
    let (korr, balance) = if let Some(g) = u.geteilt {
        (
            g.anzeige.analyse.korrelation.lesen().clamp(-1.0, 1.0),
            g.anzeige.analyse.balance.lesen().clamp(-1.0, 1.0),
        )
    } else {
        (0.0, 0.0)
    };

    // Aufteilung: rechts schmaler vertikaler Korrelationsbalken, unten L/C/R-Balance-Balken
    let pad = theme::abstand::S;
    let korr_spalte_b = if rect.width() >= 190.0 { 28.0 } else { 20.0 };
    let bal_h = if rect.height() >= 130.0 { 22.0 } else { 16.0 };

    let bal_r = Rect::from_min_max(
        pos2(rect.left() + pad, rect.bottom() - bal_h),
        pos2(rect.right() - korr_spalte_b - pad, rect.bottom() - theme::abstand::XS),
    );
    let korr_r = Rect::from_min_max(
        pos2(rect.right() - korr_spalte_b, rect.top() + pad),
        pos2(rect.right() - pad, bal_r.top() - theme::abstand::XS),
    );
    let scope_r = Rect::from_min_max(
        pos2(rect.left() + pad, rect.top() + pad),
        pos2(korr_r.left() - theme::abstand::S, bal_r.top() - theme::abstand::XS),
    );

    let mut autoscale_reset = false;
    if scope_r.width() >= 36.0 && scope_r.height() >= 36.0 {
        let resp = ui.interact(scope_r, id.with("gonio-canvas"), Sense::click());
        let label = match modus {
            GoniometerModus::Raute => "Goniometer Raute (Klick: Autoscale zurücksetzen)",
            GoniometerModus::Halbkreis => "Goniometer Halbkreis Polar (Klick: Autoscale zurücksetzen)",
        };
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, label));
        if resp.clicked() {
            autoscale_reset = true;
        }
        let _ = resp.on_hover_text("Klick setzt Autoscale-Zoom zurück");

        let gain = if e.goniometer_autoscale { z.gonio_autoscale_gain } else { 1.0 };
        let trail_s = e.goniometer_trail.dauer_s().max(0.05);

        match modus {
            GoniometerModus::Raute => {
                raute_zeichnen(&p, scope_r, ppp, z, gain, trail_s, dimm);
            }
            GoniometerModus::Halbkreis => {
                halbkreis_zeichnen(&p, scope_r, ppp, z, gain, trail_s, dimm);
            }
        }

        // Dezente Zoom-Info oben links (wenn Autoscale aktiv & nicht 1,0×)
        if e.goniometer_autoscale && scope_r.width() >= 120.0 {
            let txt = format!("AUTO ×{}", theme::zahl(gain as f64, 1));
            p.text(
                pos2(scope_r.left() + 2.0, scope_r.top() + 1.0),
                Align2::LEFT_TOP,
                txt,
                theme::schrift(theme::FS_MIKRO),
                theme::OLED_DIM,
            );
        }
    }

    // Vertikaler Korrelationsmesser rechts (+1 / 0 / −1)
    if korr_r.height() >= 36.0 && korr_r.width() >= 10.0 {
        korrelation_vertikal(&p, korr_r, ppp, korr, dimm);
    }

    // Horizontaler L/C/R-Balance-Balken unten
    if bal_r.width() >= 48.0 && bal_r.height() >= 10.0 {
        balance_horizontal(&p, bal_r, ppp, balance, dimm);
    }

    p_out.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
    autoscale_reset
}

fn raute_zeichnen(p: &egui::Painter, scope_r: Rect, ppp: f32, z: &AnalyseUiZustand, gain: f32, trail_s: f32, dimm: f32) {
    let c = scope_r.center();
    let rad = ((scope_r.width().min(scope_r.height()) * 0.45) - 4.0).max(14.0);
    let r_diag = rad * std::f32::consts::FRAC_1_SQRT_2;

    // 1. Retikel: Außenkreis, innerer 50%-Kreis, 45°-Raute, M/S-Achsen und L/R-Diagonalen
    p.circle_stroke(c, rad, theme::strich(ppp, theme::kurve_raster_null()));
    p.circle_stroke(c, rad * 0.5, theme::strich(ppp, theme::kurve_raster()));
    let raute = vec![
        pos2(c.x, c.y - rad),
        pos2(c.x + rad, c.y),
        pos2(c.x, c.y + rad),
        pos2(c.x - rad, c.y),
    ];
    p.add(Shape::closed_line(raute, theme::strich(ppp, theme::kurve_raster_null())));
    // M (vertikal) & S (horizontal)
    widgets::linie_v(p, c.x, c.y - rad, c.y + rad, theme::kurve_raster());
    widgets::linie_h(p, c.x - rad, c.x + rad, c.y, theme::kurve_raster());
    // L (−45°) & R (+45°) Diagonalen
    p.line_segment([pos2(c.x - r_diag, c.y - r_diag), pos2(c.x + r_diag, c.y + r_diag)], theme::strich(ppp, theme::kurve_raster()));
    p.line_segment([pos2(c.x + r_diag, c.y - r_diag), pos2(c.x - r_diag, c.y + r_diag)], theme::strich(ppp, theme::kurve_raster()));

    // Beschriftungen (M / S / L / R)
    let font = theme::schrift_semibold(theme::FS_MIKRO);
    p.text(pos2(c.x, c.y - rad - 1.0), Align2::CENTER_BOTTOM, "M", font.clone(), theme::OLED_DIM);
    if scope_r.width() >= 110.0 {
        p.text(pos2(c.x + rad + 3.0, c.y), Align2::LEFT_CENTER, "+S", font.clone(), theme::OLED_DIM);
        p.text(pos2(c.x - rad - 3.0, c.y), Align2::RIGHT_CENTER, "−S", font.clone(), theme::OLED_DIM);
    }
    p.text(pos2(c.x - r_diag - 2.0, c.y - r_diag - 1.0), Align2::RIGHT_BOTTOM, "L", font.clone(), theme::ANALYSE_LINKS);
    p.text(pos2(c.x + r_diag + 2.0, c.y - r_diag - 1.0), Align2::LEFT_BOTTOM, "R", font, theme::ANALYSE_RECHTS);

    // 2. Phosphor-Fäden + Punktwolke (kompakte Draw-Calls)
    if z.gonio_punkte.is_empty() {
        return;
    }
    let mut mesh = Mesh::default();
    let mut spur_pts: Vec<Pos2> = Vec::with_capacity(z.gonio_punkte.len().min(360));
    let halb = if rad >= 80.0 { 1.55 } else { 1.2 };
    let gesamt = z.gonio_punkte.len();
    for (idx, pt) in z.gonio_punkte.iter().enumerate() {
        let leben = (1.0 - pt.alter_s / trail_s).clamp(0.0, 1.0);
        if leben <= 0.02 {
            continue;
        }
        let mut sx = pt.x * gain;
        let mut sy = pt.y * gain;
        let mag = sx.hypot(sy);
        if mag > 1.0 {
            sx /= mag;
            sy /= mag;
        }
        let pos = pos2(c.x + sx * rad, c.y - sy * rad);
        if idx + 320 >= gesamt {
            spur_pts.push(pos);
        }
        let gegenphase = pt.x.abs() > pt.y.abs() * 1.05;
        let basis = if gegenphase {
            theme::ANALYSE_GONIO_GEGEN
        } else if leben > 0.72 {
            theme::mischen(theme::ANALYSE_GONIO, theme::ANALYSE_GONIO_KERN, (leben - 0.72) / 0.28)
        } else {
            theme::ANALYSE_GONIO
        };
        let alpha = (0.14 + 0.80 * leben * leben) * dimm;
        punkt_quad(&mut mesh, pos, halb, theme::deckend(basis, alpha));
    }
    if spur_pts.len() >= 2 {
        p.add(Shape::line(spur_pts, Stroke::new(1.1, theme::deckend(theme::ANALYSE_GONIO, 0.22 * dimm))));
    }
    if !mesh.indices.is_empty() {
        p.add(Shape::mesh(mesh));
    }
}

fn halbkreis_zeichnen(p: &egui::Painter, scope_r: Rect, ppp: f32, z: &AnalyseUiZustand, gain: f32, trail_s: f32, dimm: f32) {
    let rad = ((scope_r.width() * 0.46).min(scope_r.height() * 0.84) - 6.0).max(16.0);
    let cy = scope_r.bottom() - (scope_r.height() - rad).max(8.0) * 0.35;
    let c = pos2(scope_r.center().x, cy.min(scope_r.bottom() - 4.0));

    // 1. Halbkreis-Retikel: Außenbogen, innerer 50%-Bogen, Gegenphasen-Warnbögen (> ±45°), L/C/R-Strahlen
    let bogen = |r: f32, a0: f32, a1: f32, segs: usize| -> Vec<Pos2> {
        (0..=segs)
            .map(|i| {
                let a = a0 + (a1 - a0) * (i as f32 / segs as f32);
                // a = 0 ist oben (C), -pi/2 links (-90°), +pi/2 rechts (+90°)
                pos2(c.x + a.sin() * r, c.y - a.cos() * r)
            })
            .collect()
    };
    p.add(Shape::line(bogen(rad, -FRAC_PI_2, FRAC_PI_2, 48), theme::strich(ppp, theme::kurve_raster_null())));
    p.add(Shape::line(bogen(rad * 0.5, -FRAC_PI_2, FRAC_PI_2, 32), theme::strich(ppp, theme::kurve_raster())));
    // In-Phase-Sektor (−45°..+45°) dezent grün-cyan, Gegenphasen-Sektoren (> ±45° bis ±90°) warnend rot
    p.add(Shape::line(bogen(rad, -FRAC_PI_4, FRAC_PI_4, 24), Stroke::new(1.8, theme::deckend(theme::ANALYSE_MID, 0.45))));
    p.add(Shape::line(bogen(rad, -FRAC_PI_2, -FRAC_PI_4, 14), Stroke::new(1.8, theme::deckend(theme::ANALYSE_GONIO_GEGEN, 0.65))));
    p.add(Shape::line(bogen(rad, FRAC_PI_4, FRAC_PI_2, 14), Stroke::new(1.8, theme::deckend(theme::ANALYSE_GONIO_GEGEN, 0.65))));
    // Basislinie & L/C/R-Strahlen
    widgets::linie_h(p, c.x - rad, c.x + rad, c.y, theme::kurve_raster_null());
    widgets::linie_v(p, c.x, c.y - rad, c.y, theme::kurve_raster());
    let d45 = rad * std::f32::consts::FRAC_1_SQRT_2;
    p.line_segment([c, pos2(c.x - d45, c.y - d45)], theme::strich(ppp, theme::kurve_raster()));
    p.line_segment([c, pos2(c.x + d45, c.y - d45)], theme::strich(ppp, theme::kurve_raster()));

    let font = theme::schrift_semibold(theme::FS_MIKRO);
    p.text(pos2(c.x, c.y - rad - 2.0), Align2::CENTER_BOTTOM, "C", font.clone(), theme::OLED_TEXT);
    p.text(pos2(c.x - d45 - 3.0, c.y - d45 - 2.0), Align2::RIGHT_BOTTOM, "L", font.clone(), theme::ANALYSE_LINKS);
    p.text(pos2(c.x + d45 + 3.0, c.y - d45 - 2.0), Align2::LEFT_BOTTOM, "R", font.clone(), theme::ANALYSE_RECHTS);
    if scope_r.width() >= 150.0 {
        p.text(pos2(c.x - rad, c.y + 2.0), Align2::LEFT_TOP, "−90°", theme::schrift(theme::FS_MIKRO), theme::ANALYSE_GONIO_GEGEN);
        p.text(pos2(c.x + rad, c.y + 2.0), Align2::RIGHT_TOP, "+90°", theme::schrift(theme::FS_MIKRO), theme::ANALYSE_GONIO_GEGEN);
    }

    // 2. Polar-Phosphor-Wolke (untere Halbebene punktgespiegelt in den oberen Halbkreis)
    if z.gonio_punkte.is_empty() {
        return;
    }
    let mut mesh = Mesh::default();
    let halb = if rad >= 80.0 { 1.45 } else { 1.15 };
    for pt in &z.gonio_punkte {
        let leben = (1.0 - pt.alter_s / trail_s).clamp(0.0, 1.0);
        if leben <= 0.02 {
            continue;
        }
        let (fx, fy) = if pt.y < 0.0 { (-pt.x, -pt.y) } else { (pt.x, pt.y) };
        let mut sx = fx * gain;
        let mut sy = fy * gain;
        let mag = sx.hypot(sy);
        if mag > 1.0 {
            sx /= mag;
            sy /= mag;
        }
        let winkel = sx.atan2(sy.max(1.0e-6)).abs();
        let gegenphase = winkel > FRAC_PI_4 && winkel <= PI * 0.5 + 0.01;
        let pos = pos2(c.x + sx * rad, c.y - sy * rad);
        let basis = if gegenphase {
            theme::ANALYSE_GONIO_GEGEN
        } else if leben > 0.72 {
            theme::mischen(theme::ANALYSE_GONIO, theme::ANALYSE_GONIO_KERN, (leben - 0.72) / 0.28)
        } else {
            theme::ANALYSE_GONIO
        };
        let alpha = (0.14 + 0.80 * leben * leben) * dimm;
        punkt_quad(&mut mesh, pos, halb, theme::deckend(basis, alpha));
    }
    if !mesh.indices.is_empty() {
        p.add(Shape::mesh(mesh));
    }
}

fn korrelation_vertikal(p: &egui::Painter, rect: Rect, ppp: f32, korr: f32, dimm: f32) {
    let kopf_h = 12.0;
    let fuss_h = 12.0;
    let wert_t = if korr > 0.005 {
        format!("+{}", theme::zahl(korr as f64, 2))
    } else {
        theme::zahl(korr as f64, 2)
    };
    p.text(pos2(rect.center().x, rect.top() + 5.0), Align2::CENTER_CENTER, "+1", theme::schrift(theme::FS_MIKRO), theme::OLED_DIM);
    p.text(pos2(rect.center().x, rect.bottom() - 5.0), Align2::CENTER_CENTER, &wert_t, theme::schrift_semibold(theme::FS_MIKRO), korr_farbe(korr));

    let bahn = Rect::from_min_max(
        pos2(rect.center().x - 4.0, rect.top() + kopf_h),
        pos2(rect.center().x + 4.0, (rect.bottom() - fuss_h).max(rect.top() + kopf_h + 8.0)),
    );
    p.rect_filled(bahn, theme::ecke_s(), theme::kurve_raster());
    let cy = bahn.center().y;
    let k = korr.clamp(-1.0, 1.0);
    let y = cy - k * (bahn.height() * 0.5);
    let fill = Rect::from_min_max(pos2(bahn.left(), y.min(cy)), pos2(bahn.right(), y.max(cy)));
    if fill.height() >= 1.0 {
        p.rect_filled(fill, theme::ecke_s(), theme::deckend(korr_farbe(k), 0.90 * dimm));
    }
    // Leuchtende Spitzenmarke & 0-Linie
    widgets::linie_h(p, bahn.left() - 2.0, bahn.right() + 2.0, cy, theme::OLED_DIM);
    p.rect_filled(Rect::from_center_size(pos2(bahn.center().x, y), vec2(bahn.width() + 2.0, 2.0)), 0.0, theme::OLED_TEXT);
    p.rect_stroke(bahn, theme::ecke_s(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
}

fn balance_horizontal(p: &egui::Painter, rect: Rect, ppp: f32, balance: f32, dimm: f32) {
    let font = theme::schrift_semibold(theme::FS_MIKRO);
    let lbl_b = 12.0;
    let cy = rect.center().y;
    p.text(pos2(rect.left() + 4.0, cy), Align2::LEFT_CENTER, "L", font.clone(), theme::ANALYSE_LINKS);
    p.text(pos2(rect.right() - 4.0, cy), Align2::RIGHT_CENTER, "R", font, theme::ANALYSE_RECHTS);

    let bahn = Rect::from_min_max(
        pos2(rect.left() + lbl_b + theme::abstand::XS, cy - 3.5),
        pos2(rect.right() - lbl_b - theme::abstand::XS, cy + 3.5),
    );
    if bahn.width() < 16.0 {
        return;
    }
    p.rect_filled(bahn, theme::ecke_s(), theme::kurve_raster());
    let cx = bahn.center().x;
    let b = balance.clamp(-1.0, 1.0);
    let x = cx + b * (bahn.width() * 0.5);
    let col = if b < -0.05 { theme::ANALYSE_LINKS } else if b > 0.05 { theme::ANALYSE_RECHTS } else { theme::ANALYSE_MID };
    let fill = Rect::from_min_max(pos2(x.min(cx), bahn.top()), pos2(x.max(cx), bahn.bottom()));
    if fill.width() >= 1.0 {
        p.rect_filled(fill, theme::ecke_s(), theme::deckend(col, 0.85 * dimm));
    }
    widgets::linie_v(p, cx, bahn.top() - 2.0, bahn.bottom() + 2.0, theme::OLED_DIM);
    p.rect_filled(Rect::from_center_size(pos2(x, cy), vec2(2.0, bahn.height() + 2.0)), 0.0, theme::OLED_TEXT);
    p.rect_stroke(bahn, theme::ecke_s(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
}
