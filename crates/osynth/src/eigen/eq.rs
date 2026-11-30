//! Oberfläche des Kanal-EQ (OSY-29). PLATZHALTER: Das Paket „EQ-Oberfläche“ füllt dieses Modul.
//! Die Signaturen sind Vertrag.
use super::Umfeld;
use eframe::egui::{self, Rect, Ui};
use osynth_modell::EqEinstellung;

/// Breite der Kurzfassung in der Geräte-Kette
pub const KURZ_BREITE: f32 = 294.0;
/// Größe des großen Fensters beim ersten Öffnen (Punkte)
pub const GRUNDGROESSE: egui::Vec2 = egui::vec2(980.0, 560.0);

/// Inhalt des großen Fensters: füllt `ui.available_rect_before_wrap()`.
pub fn fenster(ui: &mut Ui, e: &mut EqEinstellung, u: &Umfeld) {
    let _ = (e, u);
    ui.label("Kanal-EQ");
}

/// Kurzfassung in der Geräte-Kette (unter dem Gerätekopf): die Kurve des EQ.
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut EqEinstellung, u: &Umfeld) {
    let _ = (u, e);
    ui.painter().rect_filled(rect, 3.0, crate::theme::WELL);
}

/// Vorschau der Kurve im Kanalzug des Mixers (wie in Logic). Nur zeichnen, keine Bedienung.
pub fn vorschau(p: &egui::Painter, rect: Rect, e: &EqEinstellung, umgangen: bool) {
    let _ = (e, umgangen);
    p.rect_filled(rect, 3.0, crate::theme::WELL);
}
