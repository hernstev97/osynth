//! OSYNTH – die DAW. Startet die Oberfläche (egui/wgpu, nur Wayland) und die Engine.
use osynth::theme;

use eframe::egui;

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("OSYNTH")
            .with_app_id("osynth")
            .with_inner_size([1600.0, 1000.0]),
        ..Default::default()
    };
    eframe::run_native("OSYNTH", opts, Box::new(|cc| {
        theme::einrichten(&cc.egui_ctx);
        Ok(Box::new(Osynth))
    }))
}

struct Osynth;

impl eframe::App for Osynth {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.label(egui::RichText::new("OSYNTH").font(theme::schrift_bold(17.0)).color(theme::T_HI));
        });
    }
}
