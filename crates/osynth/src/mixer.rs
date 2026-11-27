//! PLATZHALTER (C1) – wird durch Paket C2/D ersetzt
//!
//! Inhalt des Reiters „Mixer“: nur Kanalnamen und Fader-Stellung, damit der Rahmen
//! vollständig aussieht.
use crate::{malen, theme, zustand::Auswahl};
use eframe::egui::{self, Align2, CornerRadius, Sense, pos2, vec2};
use osynth_modell::Projekt;

pub fn mixer(ui: &mut egui::Ui, projekt: &mut Projekt, _status: &osynth_engine::Status, _engine: &osynth_engine::Engine, auswahl: &mut Auswahl) {
    let rect = ui.max_rect();
    let p = ui.painter().with_clip_rect(rect);
    let mut x = rect.min.x;
    let kanaele: Vec<(String, String, u8, f64, bool)> = projekt
        .spuren
        .iter()
        .map(|s| (s.id.clone(), s.name.clone(), s.farbe, s.kanal.lautstaerke_db, auswahl.spur.as_deref() == Some(s.id.as_str())))
        .chain(projekt.busse.iter().map(|b| (b.id.clone(), b.name.clone(), b.farbe, b.kanal.lautstaerke_db, false)))
        .chain(std::iter::once(("master".into(), "Master".into(), 10, projekt.master.lautstaerke_db, false)))
        .collect();
    for (id, name, farbe, db, gewaehlt) in kanaele {
        let r = egui::Rect::from_min_size(pos2(x, rect.min.y), vec2(theme::KANAL_B, rect.height()));
        if gewaehlt {
            p.rect_filled(r, 0.0, egui::Color32::from_rgb(0x2b, 0x2b, 0x2e));
        }
        malen::vstrich(&p, r.max.x - 1.0, r.min.y, r.max.y, theme::LINE);
        let name_r = egui::Rect::from_min_max(pos2(r.min.x, r.max.y - 26.0), pos2(r.max.x - 1.0, r.max.y));
        p.rect_filled(name_r, 0.0, malen::schattieren(theme::spurfarbe(farbe), -0.3));
        p.text(name_r.center(), Align2::CENTER_CENTER, &name, theme::schrift_semibold(11.5), egui::Color32::WHITE);
        let fy0 = r.min.y + 60.0;
        let fy1 = r.max.y - 40.0;
        let tx = r.center().x;
        p.rect_filled(egui::Rect::from_min_max(pos2(tx - 1.5, fy0), pos2(tx + 1.5, fy1)), CornerRadius::same(2), theme::WELL);
        let pos = (((db + 60.0) / 66.0).max(0.0)).powf(1.8) as f32;
        let cy = fy1 - (fy1 - fy0) * pos;
        p.rect_filled(egui::Rect::from_center_size(pos2(tx, cy), vec2(26.0, 38.0)), CornerRadius::same(3), theme::FADER_CAP);
        p.text(pos2(tx, r.min.y + 30.0), Align2::CENTER_CENTER, theme::db(db), theme::schrift(11.0), theme::T_2);
        if ui.interact(r, ui.scope_id().with(("kanal", &id)), Sense::click()).clicked() && projekt.spur(&id).is_some() {
            auswahl.spur = Some(id.clone());
        }
        x += theme::KANAL_B;
    }
    p.text(pos2(x + 20.0, rect.min.y + 24.0), Align2::LEFT_CENTER, "Mixer (Platzhalter, Paket C2)", theme::schrift(12.0), theme::T_3);
}
