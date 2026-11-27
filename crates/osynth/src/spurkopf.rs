//! PLATZHALTER (C1) – wird durch Paket C2/D ersetzt
//!
//! Spurkopf links neben der Spur, grob nach Version F, damit das Arrangement schon
//! vollständig aussieht.
use crate::{malen, theme};
use eframe::egui::{self, Align2, CornerRadius, Sense, pos2, vec2};
use osynth_modell::{Ausgang, Bus, Spur};

fn db_pos(db: f64) -> f32 {
    (((db + 60.0) / 66.0).max(0.0)).powf(1.8) as f32
}

pub fn spurkopf(ui: &mut egui::Ui, rect: egui::Rect, spur: &mut Spur, busse: &[Bus], status: &osynth_engine::Status, ausgewaehlt: bool) -> egui::Response {
    let id = ui.scope_id().with(("spurkopf", &spur.id));
    let resp = ui.interact(rect, id, Sense::click());
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if ausgewaehlt {
        p.rect_filled(rect, 0.0, egui::Color32::from_rgb(0x2d, 0x2d, 0x30));
    }
    let farbe = theme::spurfarbe(spur.farbe);
    p.rect_filled(egui::Rect::from_min_size(rect.min, vec2(4.0, rect.height())), 0.0, farbe);
    let x0 = rect.min.x + 4.0 + 12.0;
    let x1 = rect.max.x - 12.0;
    let y1 = rect.center().y - 11.0;
    let y2 = rect.center().y + 11.0;
    let mut x = x0;
    let r = p.text(pos2(x, y1), Align2::LEFT_CENTER, &spur.name, theme::schrift_semibold(13.0), theme::T_HI);
    x = r.max.x + 8.0;
    if let Some(g) = spur.kanal.geraete.iter().find(|g| g.instrument) {
        let r = p.text(pos2(x, y1), Align2::LEFT_CENTER, &g.name, theme::schrift(12.0), theme::T_2);
        x = r.max.x + 8.0;
    }
    let ziel = match &spur.kanal.ausgang {
        Ausgang::Master => "Master".to_string(),
        Ausgang::Bus(b) => busse.iter().find(|x| &x.id == b).map(|b| b.name.trim_end_matches(" Bus").to_string()).unwrap_or_default(),
    };
    let w = malen::pfeil(&p, pos2(x, y1), 11.0, theme::T_3);
    p.text(pos2(x + w + 5.0, y1), Align2::LEFT_CENTER, ziel, theme::schrift(12.0), theme::T_3);
    // M S R
    let mut bx = x1 - 22.0;
    for (i, t) in ["R", "S", "M"].iter().enumerate() {
        let br = egui::Rect::from_min_size(pos2(bx, y1 - 9.5), vec2(22.0, 19.0));
        let an = match i {
            0 => spur.aufnahme,
            1 => spur.kanal.solo,
            _ => spur.kanal.stumm,
        };
        let (bg, fg) = match (i, an) {
            (0, true) => (theme::RED, theme::T_HI),
            (0, false) => (theme::CTL, theme::RED),
            (1, true) => (theme::YELLOW, theme::YELLOW_TEXT),
            (2, true) => (theme::CTL_HI, theme::T_HI),
            _ => (theme::CTL, theme::T_2),
        };
        p.rect_filled(br, CornerRadius::same(3), bg);
        p.text(br.center(), Align2::CENTER_CENTER, *t, theme::schrift_semibold(10.5), fg);
        if ui.interact(br, id.with(i), Sense::click()).clicked() {
            match i {
                0 => spur.aufnahme = !spur.aufnahme,
                1 => spur.kanal.solo = !spur.kanal.solo,
                _ => spur.kanal.stumm = !spur.kanal.stumm,
            }
        }
        bx -= 22.0 + 8.0;
    }
    // Pan
    let kc = pos2(x0 + 9.0, y2);
    p.circle_stroke(kc, 7.0, egui::Stroke::new(2.2, theme::KNOB_TRACK));
    let a = (-135.0 + 270.0 * (0.5 + spur.kanal.pan as f32 / 2.0)).to_radians() - std::f32::consts::FRAC_PI_2;
    p.line_segment([kc + vec2(a.cos(), a.sin()) * 1.0, kc + vec2(a.cos(), a.sin()) * 5.0], egui::Stroke::new(1.6, theme::KNOB_POINTER));
    p.text(pos2(x0 + 23.0, y2), Align2::LEFT_CENTER, theme::pan(spur.kanal.pan), theme::schrift(11.0), theme::T_3);
    // Fader
    let fx0 = x0 + 62.0;
    let fx1 = x1 - 62.0;
    let fb = fx1 - fx0;
    let t = egui::Rect::from_min_size(pos2(fx0, y2 - 3.0), vec2(fb, 3.0));
    p.rect_filled(t, CornerRadius::same(2), theme::CTL);
    let pos = db_pos(spur.kanal.lautstaerke_db);
    p.rect_filled(egui::Rect::from_min_size(t.min, vec2(fb * pos, 3.0)), CornerRadius::same(2), theme::T_2);
    malen::vstrich(&p, fx0 + fb * db_pos(0.0), y2 - 6.0, y2 + 3.0, theme::CTL_HI);
    let pegel = status.pegel.iter().find(|(i, _)| i == &spur.id).map(|(_, l)| l.spitze[0].max(l.spitze[1])).unwrap_or(0.0);
    let m = egui::Rect::from_min_size(pos2(fx0, y2 + 4.0), vec2(fb, 2.0));
    p.rect_filled(m, 0.0, theme::WELL);
    if pegel > 0.0 {
        let w = fb * (pegel.min(1.0));
        p.rect_filled(egui::Rect::from_min_size(m.min, vec2(w, 2.0)), 0.0, theme::pegelfarbe(pegel));
    }
    p.circle_filled(pos2(fx0 + fb * pos, y2 - 1.5), 5.5, theme::T_HI);
    let fr = egui::Rect::from_min_max(pos2(fx0 - 6.0, y2 - 8.0), pos2(fx1 + 6.0, y2 + 6.0));
    let f = ui.interact(fr, id.with("fader"), Sense::drag());
    if f.dragged() {
        if let Some(pp) = f.interact_pointer_pos() {
            let v = ((pp.x - fx0) / fb).clamp(0.0, 1.0) as f64;
            spur.kanal.lautstaerke_db = (v.powf(1.0 / 1.8) * 66.0 - 60.0).min(6.0);
        }
    }
    p.text(pos2(x1, y2), Align2::RIGHT_CENTER, theme::db(spur.kanal.lautstaerke_db), theme::schrift(11.5), theme::T_2);
    resp
}
