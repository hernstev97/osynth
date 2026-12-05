//! Modul 4 von OSYNTH Analyse (`OSY-111`): Spektrogramm (laufende Log-Frequenz-Heatmap).
//!
//! * Logarithmische Frequenzachse (`20 Hz – 20 kHz`) vertikal, Zeitverlauf waagerecht (alt → neu).
//! * Wählbare Quelle (`Stereo` / `Mid` / `Side`) und einstellbarer Dynamikbereich (`Boden` / `Decke`).
//! * Klar lesbare, wissenschaftliche Studio-Farbskala aus `theme::analyse_spektrogramm_farbe`
//!   (kein greller Regenbogen), gerendert über eine kompakte GPU-Textur (1 Draw-Call).
use super::zustand::AnalyseUiZustand;
use crate::eigen::eq::klavier;
use crate::eigen::{Umfeld, kurve};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Id, Rect, Sense, StrokeKind, Ui, pos2};
use osynth_modell::analyse::AnalyseEinstellung;

const F_MIN: f32 = 20.0;
const F_MAX: f32 = 20_000.0;
const FREQ_MARKEN: [f32; 7] = [50.0, 100.0, 250.0, 500.0, 1000.0, 5000.0, 10_000.0];

#[inline]
fn y_von_f(feld: Rect, f: f32) -> f32 {
    let t = (f.clamp(F_MIN, F_MAX) / F_MIN).ln() / (F_MAX / F_MIN).ln();
    feld.bottom() - feld.height() * t
}

#[inline]
fn f_von_y(feld: Rect, y: f32) -> f32 {
    let t = ((feld.bottom() - y) / feld.height().max(1.0)).clamp(0.0, 1.0);
    F_MIN * (F_MAX / F_MIN).powf(t)
}

fn freq_text(f: f32) -> String {
    if f >= 1000.0 {
        format!("{} kHz", theme::zahl(f as f64 / 1000.0, 2))
    } else {
        format!("{} Hz", theme::zahl(f as f64, 0))
    }
}

/// Zeichnet die laufende Zeit-Frequenz-Heatmap in `rect`.
pub fn zeichnen(ui: &mut Ui, rect: Rect, id: Id, e: &AnalyseEinstellung, z: &AnalyseUiZustand, u: &Umfeld) {
    let ppp = ui.pixels_per_point();
    let rect = kurve::auf_pixel(rect, ppp);
    let p_out = ui.painter().clone();
    p_out.rect_filled(rect, theme::ecke_m(), theme::oled());
    if rect.width() < 72.0 || rect.height() < 52.0 {
        p_out.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
        return;
    }

    let p = kurve::beschnitten(ui, rect);
    let achse_l = if rect.width() >= 180.0 { 28.0 } else { 4.0 };
    let skala_r = if rect.width() >= 240.0 { 16.0 } else { 4.0 };
    let kopf_h = 16.0;

    let feld = Rect::from_min_max(
        pos2(rect.left() + achse_l, rect.top() + kopf_h),
        pos2(rect.right() - skala_r - theme::abstand::XS, rect.bottom() - theme::abstand::XS),
    );
    if feld.width() < 24.0 || feld.height() < 20.0 {
        p_out.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
        return;
    }

    let resp = ui.interact(feld, id.with("spektro-feld"), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Spektrogramm Anzeige"));

    // 1. Heatmap-Textur aus dem GPU-Ringpuffer zeichnen (1–2 Quads ohne 112-KB-Vollupload je Hop)
    if let Some(tex) = &z.spektro_tex {
        let tint = if u.umgangen {
            theme::deckend(theme::WEISS, 0.35)
        } else {
            theme::WEISS
        };
        let w = super::zustand::SPEKTRO_SPALTEN;
        let kopf = z.spektro_kopf % w;
        if kopf == 0 {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            p.image(tex.id(), feld, uv, tint);
        } else {
            let wf = w as f32;
            let alt_spalten = w - kopf;
            let split_x = feld.left() + feld.width() * (alt_spalten as f32 / wf);
            // Texel-Mitten an den Außenkanten verhindern Überbluten zwischen ältester und neuester Spalte
            let u_alt_start = ((kopf as f32 + 0.5) / wf).min(1.0);
            let u_neu_ende = ((kopf as f32 - 0.5) / wf).max(0.0);
            let links_r = Rect::from_min_max(feld.min, pos2(split_x, feld.bottom()));
            let rechts_r = Rect::from_min_max(pos2(split_x, feld.top()), feld.max);
            if links_r.width() > 0.0 {
                p.image(tex.id(), links_r, Rect::from_min_max(pos2(u_alt_start, 0.0), pos2(1.0, 1.0)), tint);
            }
            if rechts_r.width() > 0.0 {
                p.image(tex.id(), rechts_r, Rect::from_min_max(pos2(0.0, 0.0), pos2(u_neu_ende, 1.0)), tint);
            }
        }
    }

    // 2. Dezente logarithmische Frequenzlinien & Beschriftung links
    for f in FREQ_MARKEN {
        let y = y_von_f(feld, f);
        widgets::linie_h(&p, feld.left(), feld.right(), y, theme::deckend(theme::OLED_TEXT, 0.12));
        if achse_l >= 22.0 {
            p.text(
                pos2(feld.left() - 3.0, y),
                Align2::RIGHT_CENTER,
                kurve::frequenz_kurz(f as f64),
                theme::schrift(theme::FS_MIKRO),
                theme::OLED_DIM,
            );
        }
    }

    // 3. Farbskala-Legende rechts (Boden … Decke, gebündelt in einem Mesh)
    if skala_r >= 12.0 {
        let leg = Rect::from_min_max(
            pos2(feld.right() + theme::abstand::XS, feld.top()),
            pos2(rect.right() - theme::abstand::XS, feld.bottom()),
        );
        let segs = 24usize;
        let mut mesh = egui::Mesh::default();
        mesh.reserve_vertices(segs * 4);
        mesh.reserve_triangles(segs * 2);
        for i in 0..segs {
            let t0 = i as f32 / segs as f32;
            let t1 = (i + 1) as f32 / segs as f32;
            let y1 = leg.bottom() - t0 * leg.height();
            let y0 = leg.bottom() - t1 * leg.height();
            let c = theme::analyse_spektrogramm_farbe((t0 + t1) * 0.5);
            let v = mesh.vertices.len() as u32;
            mesh.colored_vertex(pos2(leg.left(), y0), c);
            mesh.colored_vertex(pos2(leg.right(), y0), c);
            mesh.colored_vertex(pos2(leg.right(), y1), c);
            mesh.colored_vertex(pos2(leg.left(), y1), c);
            mesh.add_triangle(v, v + 1, v + 2);
            mesh.add_triangle(v, v + 2, v + 3);
        }
        p.add(egui::Shape::mesh(mesh));
        p.rect_stroke(leg, theme::ecke_s(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
    }

    // 4. Kopf-Telemetrie & Hover-Frequenz-Fadenkreuz
    let cy = rect.top() + kopf_h * 0.5;
    let quelle_txt = format!(
        "{} · {}…{} dB",
        osynth_modell::SpektrogrammQuelle::NAMEN[e.spektrogramm_quelle as usize].to_uppercase(),
        theme::zahl(e.spektrogramm_boden_db, 0),
        theme::zahl(e.spektrogramm_decke_db, 0),
    );
    if let Some(pos) = resp.hover_pos().filter(|q| feld.contains(*q)) {
        let f = f_von_y(feld, pos.y);
        widgets::linie_h(&p, feld.left(), feld.right(), pos.y, theme::deckend(theme::ANALYSE_PEAK, 0.55));
        let ton = klavier::tonname(klavier::ton_von(f as f64).round() as i32);
        let info = format!("{} ({ton})", freq_text(f));
        p.text(pos2(feld.left(), cy), Align2::LEFT_CENTER, info, theme::schrift_semibold(theme::FS_MIKRO), theme::OLED_TEXT);
        p.text(pos2(feld.right(), cy), Align2::RIGHT_CENTER, quelle_txt, theme::schrift(theme::FS_MIKRO), theme::OLED_DIM);
    } else {
        p.text(pos2(feld.left(), cy), Align2::LEFT_CENTER, quelle_txt, theme::schrift(theme::FS_MIKRO), theme::OLED_DIM);
        if feld.width() >= 150.0 {
            p.text(pos2(feld.right(), cy), Align2::RIGHT_CENTER, "20 Hz – 20 kHz", theme::schrift(theme::FS_MIKRO), theme::OLED_DIM);
        }
    }

    p.rect_stroke(feld, theme::ecke_s(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
    p_out.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
}
