//! Oberfläche des Kompressors (OSY-58). PLATZHALTER: Das Paket „Kompressor-Oberfläche“ füllt
//! dieses Modul. Die Signaturen sind Vertrag.
use super::Umfeld;
use eframe::egui::{self, Rect, Ui};
use osynth_modell::KompEinstellung;

/// Breite der Kurzfassung in der Geräte-Kette
pub const KURZ_BREITE: f32 = 294.0;
/// Größe des großen Fensters beim ersten Öffnen (Punkte). Der Inhalt skaliert mit dem Fenster
/// im festen Seitenverhältnis (Frontplatte eines Rack-Geräts).
pub const GRUNDGROESSE: egui::Vec2 = egui::vec2(960.0, 628.0);

/// Inhalt des großen Fensters: füllt `ui.available_rect_before_wrap()`.
pub fn fenster(ui: &mut Ui, e: &mut KompEinstellung, u: &Umfeld) {
    let _ = (e, u);
    ui.label("Kompressor");
}

/// Kurzfassung in der Geräte-Kette (unter dem Gerätekopf): Pegelminderung und die wichtigsten Regler.
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut KompEinstellung, u: &Umfeld) {
    let _ = (u, e);
    ui.painter().rect_filled(rect, 3.0, crate::theme::WELL);
}
