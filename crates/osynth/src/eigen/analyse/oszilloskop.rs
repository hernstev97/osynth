//! Modul 5 von OSYNTH Analyse (`OSY-111`): Oszilloskop.
//!
//! * **Tempo-Sync** (`1/16`, `1/8`, `1/4`, `1/2`, `1 Takt`, `2 Takte`) mit schlagfestem
//!   Kick/Sub-Phasenraster und gleitendem Sweep-Kopf.
//! * **Nulldurchgangs-/Pitch-Trigger** (mit Hysterese) & **Freilauf**.
//! * Darstellung `Stereo (L/R)` oder `Mid/Side`, Zoom/Gain (`−12…+18 dB`) & **Freeze**.
use super::zustand::AnalyseUiZustand;
use crate::eigen::{Umfeld, kurve};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_modell::analyse::{AnalyseEinstellung, OszilloskopKanal, OszilloskopModus};

/// Zeichnet eine Wellenform-Kurve; bricht an der optionalen Sweep-Grenze `bruch_idx` sauber ab,
/// sodass im Tempo-Sync-Modus keine schräge Rücksprunglinie über den Bildschirm entsteht.
fn welle_zeichnen(p: &egui::Painter, feld: Rect, daten: &[f32], gain: f32, bruch_idx: Option<usize>, dicke: f32, farbe: Color32, fuellung: Color32) {
    let n = daten.len();
    if n < 2 {
        return;
    }
    let cy = feld.center().y;
    let halb_h = feld.height() * 0.46;

    let zeichne_stueck = |a: usize, b: usize| {
        if b <= a + 1 {
            return;
        }
        let mut pts: Vec<Pos2> = Vec::with_capacity(b - a);
        for (k, &v) in daten[a..b].iter().enumerate() {
            let i = a + k;
            let x = feld.left() + feld.width() * (i as f32 / (n - 1) as f32);
            let y = cy - (v * gain).clamp(-1.05, 1.05) * halb_h;
            pts.push(pos2(x, y));
        }
        if fuellung.a() > 0 {
            kurve::flaeche(p, &pts, cy, fuellung);
        }
        p.add(Shape::line(pts, Stroke::new(dicke, farbe)));
    };

    if let Some(br) = bruch_idx.filter(|&k| k > 1 && k + 2 < n) {
        zeichne_stueck(0, br);
        zeichne_stueck(br + 1, n);
    } else {
        zeichne_stueck(0, n);
    }
}

/// Zeichnet das Oszilloskop in `rect`.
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
    let kopf_h = 16.0;
    let feld = Rect::from_min_max(
        pos2(rect.left() + theme::abstand::XS, rect.top() + kopf_h),
        pos2(rect.right() - theme::abstand::XS, rect.bottom() - theme::abstand::XS),
    );
    if feld.width() < 24.0 || feld.height() < 20.0 {
        p_out.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
        return;
    }

    let resp = ui.interact(feld, id.with("oszi-feld"), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Oszilloskop Anzeige"));

    let cy = feld.center().y;
    let halb_h = feld.height() * 0.46;
    let dimm = if u.umgangen { 0.35 } else { 1.0 };

    // 1. Amplituden- & Zeit-/Beat-Raster
    widgets::linie_h(&p, feld.left(), feld.right(), cy, theme::kurve_raster_null());
    for &lvl in &[-0.5f32, 0.5, -1.0, 1.0] {
        let y = cy - lvl * halb_h;
        widgets::linie_h(&p, feld.left(), feld.right(), y, theme::kurve_raster());
    }
    let teile = z.oszi.raster_teile.max(2);
    for i in 1..teile {
        let x = feld.left() + feld.width() * (i as f32 / teile as f32);
        widgets::linie_v(&p, x, feld.top(), feld.bottom(), theme::kurve_raster());
    }

    // 2. Wellenformen (Stereo L/R oder Mid/Side)
    let gain = 10.0f32.powf(e.oszi_gain_db as f32 / 20.0);
    let (farbe_a, farbe_b, lbl_a, lbl_b) = match e.oszi_kanal {
        OszilloskopKanal::Stereo => (theme::ANALYSE_LINKS, theme::ANALYSE_RECHTS, "L", "R"),
        OszilloskopKanal::MidSide => (theme::ANALYSE_MID, theme::ANALYSE_SIDE, "MID", "SIDE"),
    };
    let bruch_idx = z.oszi.sweep_x.map(|sx| ((sx * z.oszi.a.len() as f32).round() as usize).min(z.oszi.a.len().saturating_sub(1)));
    let dicke = if feld.width() >= 260.0 { 1.7 } else { 1.4 };

    if !z.oszi.a.is_empty() {
        welle_zeichnen(
            &p,
            feld,
            &z.oszi.b,
            gain,
            bruch_idx,
            dicke,
            theme::deckend(farbe_b, 0.85 * dimm),
            theme::deckend(farbe_b, 0.14 * dimm),
        );
        welle_zeichnen(
            &p,
            feld,
            &z.oszi.a,
            gain,
            bruch_idx,
            dicke,
            theme::deckend(farbe_a, 0.94 * dimm),
            theme::deckend(farbe_a, 0.16 * dimm),
        );
    }

    // Sweep-Playhead im Tempo-Sync-Modus
    if let Some(sx) = z.oszi.sweep_x {
        let px = feld.left() + sx.clamp(0.0, 1.0) * feld.width();
        p.line_segment([pos2(px, feld.top()), pos2(px, feld.bottom())], Stroke::new(1.5, theme::deckend(theme::akzent(), 0.78)));
    }

    // 3. Kopf-Telemetrie (Modus · Teilung/Fenster · Zoom · Legende)
    let cy_kopf = rect.top() + kopf_h * 0.5;
    let modus_txt = match e.oszi_modus {
        OszilloskopModus::TempoSync => {
            let bpm = u.geteilt.map(|g| g.anzeige.analyse.bpm.lesen()).unwrap_or(120.0);
            format!("SYNC {} · {} BPM", e.oszi_teilung.kurz(), theme::zahl(bpm as f64, 0))
        }
        OszilloskopModus::Trigger => format!("TRIGGER · {} ms", theme::zahl(z.oszi.dauer_ms.max(20.0) as f64, 0)),
        OszilloskopModus::Freilauf => format!("FREILAUF · {} ms", theme::zahl(z.oszi.dauer_ms.max(40.0) as f64, 0)),
    };
    p.text(pos2(feld.left(), cy_kopf), Align2::LEFT_CENTER, modus_txt, theme::schrift_semibold(theme::FS_MIKRO), theme::OLED_DIM);

    let mut rx = feld.right();
    let zoom_txt = if e.oszi_gain_db.abs() >= 0.05 {
        format!("{} dB", theme::zahl(e.oszi_gain_db, 0))
    } else {
        "×1".to_string()
    };
    let zr = p.text(pos2(rx, cy_kopf), Align2::RIGHT_CENTER, zoom_txt, theme::schrift(theme::FS_MIKRO), theme::OLED_DIM);
    rx = zr.left() - theme::abstand::M;
    let br = p.text(pos2(rx, cy_kopf), Align2::RIGHT_CENTER, lbl_b, theme::schrift_semibold(theme::FS_MIKRO), farbe_b);
    rx = br.left() - theme::abstand::S;
    p.text(pos2(rx, cy_kopf), Align2::RIGHT_CENTER, lbl_a, theme::schrift_semibold(theme::FS_MIKRO), farbe_a);

    if e.oszi_freeze {
        let fr = Rect::from_min_size(pos2(feld.left() + theme::abstand::S, feld.top() + theme::abstand::XS), vec2(48.0, 15.0));
        p.rect_filled(fr, theme::ecke_s(), theme::deckend(theme::ANALYSE_LINKS, 0.24));
        p.rect_stroke(fr, theme::ecke_s(), theme::strich(ppp, theme::ANALYSE_LINKS), StrokeKind::Inside);
        p.text(fr.center(), Align2::CENTER_CENTER, "FREEZE", theme::schrift_semibold(theme::FS_MIKRO), theme::ANALYSE_LINKS);
    }

    p_out.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
}
