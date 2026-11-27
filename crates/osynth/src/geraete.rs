//! PLATZHALTER (C1) – wird durch Paket C2/D ersetzt
//!
//! Inhalt des Reiters „Geräte“ für die ausgewählte Spur: nur die Namen der Geräte.
use crate::{theme, zustand::Auswahl};
use eframe::egui::{self, Align2, CornerRadius, pos2, vec2};
use osynth_modell::Projekt;

pub fn geraete(ui: &mut egui::Ui, projekt: &mut Projekt, _status: &osynth_engine::Status, _engine: &osynth_engine::Engine, auswahl: &mut Auswahl) {
    let rect = ui.max_rect().shrink(8.0);
    let p = ui.painter().with_clip_rect(ui.max_rect());
    let Some(spur) = auswahl.spur.as_deref().and_then(|id| projekt.spur(id)) else {
        p.text(rect.min + vec2(4.0, 12.0), Align2::LEFT_CENTER, "Keine Spur ausgewählt", theme::schrift(12.0), theme::T_3);
        return;
    };
    let mut x = rect.min.x;
    for g in &spur.kanal.geraete {
        let r = egui::Rect::from_min_size(pos2(x, rect.min.y), vec2(300.0, rect.height()));
        p.rect_filled(r, CornerRadius::same(4), theme::HEAD);
        p.rect_filled(egui::Rect::from_min_size(r.min, vec2(300.0, 30.0)), CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, egui::Color32::from_rgb(0x2f, 0x2f, 0x32));
        p.text(r.min + vec2(10.0, 15.0), Align2::LEFT_CENTER, &g.name, theme::schrift_semibold(12.5), theme::T_HI);
        x += 306.0;
    }
    p.text(pos2(x + 10.0, rect.min.y + 15.0), Align2::LEFT_CENTER, "Geräte (Platzhalter, Paket C2)", theme::schrift(12.0), theme::T_3);
}
