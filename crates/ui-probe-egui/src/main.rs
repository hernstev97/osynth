//! Testbild für Schärfe unter Wayland mit fraktionaler Skalierung.
//! - Linien und Schachbrett exakt 1 physisches Pixel breit (an Pixelraster ausgerichtet)
//! - Text in mehreren Größen
//! - kleine DAW-Attrappe (Lineal, Spuren, Wellenformen, Fader)
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("OSYNTH · Durchstich egui")
            .with_app_id("osynth-durchstich-egui")
            .with_inner_size([1100.0, 700.0]),
        ..Default::default()
    };
    eframe::run_native("OSYNTH · Durchstich egui", opts, Box::new(|_cc| Ok(Box::new(Probe::new()))))
}

struct Probe {
    wave: Vec<f32>,
    fader: f32,
}

impl Probe {
    fn new() -> Self {
        // synthetischer Drum-Loop als Wellenform-Attrappe (deterministisch)
        let sr = 2000.0;
        let mut wave = Vec::new();
        let mut seed: u32 = 12345;
        for i in 0..(sr as usize * 8) {
            let t = i as f32 / sr;
            let beat = t % 0.5;
            let kick = (-beat * 18.0).exp() * (beat * 60.0 * std::f32::consts::TAU).sin();
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (seed >> 9) as f32 / (1u32 << 23) as f32 * 2.0 - 1.0;
            let hb = (t + 0.25) % 0.5;
            let hat = (-hb * 60.0).exp() * noise * 0.4;
            wave.push((kick * 0.9 + hat).clamp(-1.0, 1.0));
        }
        Self { wave, fader: 0.7 }
    }
}

/// Rundet eine logische Koordinate auf die Mitte eines physischen Pixels.
fn snap(v: f32, ppp: f32) -> f32 {
    ((v * ppp).floor() + 0.5) / ppp
}

impl eframe::App for Probe {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.set_visuals(egui::Visuals::dark());
        let ppp = ctx.pixels_per_point();
        let screen = ctx.content_rect();
        let px = 1.0 / ppp; // ein physisches Pixel in logischen Einheiten
        egui::CentralPanel::default().show_inside(ui, |ui| {
            let p = ui.painter().clone();
            let bg = Color32::from_rgb(22, 24, 28);
            p.rect_filled(screen, 0.0, bg);
            let fg = Color32::from_rgb(230, 232, 236);
            let dim = Color32::from_rgb(140, 146, 156);
            let accent = Color32::from_rgb(255, 170, 60);

            // Kopfzeile mit Messwerten
            p.text(Pos2::new(16.0, 14.0), Align2::LEFT_TOP, "OSYNTH · Durchstich · egui 0.37 + wgpu · nur Wayland",
                FontId::proportional(18.0), fg);
            p.text(Pos2::new(16.0, 40.0), Align2::LEFT_TOP,
                format!("Skalierung (pixels_per_point) = {ppp:.3}   ·   Fenster {:.0}×{:.0} logisch = {:.0}×{:.0} physisch",
                    screen.width(), screen.height(), screen.width() * ppp, screen.height() * ppp),
                FontId::monospace(12.0), accent);

            // Textgrößen
            let mut y = 66.0;
            for size in [10.0, 11.0, 12.0, 14.0, 18.0] {
                p.text(Pos2::new(16.0, y), Align2::LEFT_TOP,
                    format!("{size:.0} px: Spur Bass · Serum 2 · Cutoff −6,0 dB · 128 BPM · Äöü ß 0123456789"),
                    FontId::proportional(size), fg);
                y += size + 7.0;
            }

            // Schärfetest: abwechselnd 1 physisches Pixel schwarz/weiß
            let tx = 16.0; let ty = y + 6.0; let tw = 220.0; let th = 70.0;
            p.text(Pos2::new(tx, ty - 2.0), Align2::LEFT_BOTTOM, "", FontId::proportional(10.0), dim);
            let x0 = (tx * ppp).round(); let y0 = (ty * ppp).round();
            let cols = (tw * ppp) as i32; let rows = (th * ppp) as i32;
            p.rect_filled(Rect::from_min_size(Pos2::new(x0 / ppp, y0 / ppp), Vec2::new(cols as f32 / ppp, rows as f32 / ppp)), 0.0, Color32::BLACK);
            // senkrechte Streifen links, Schachbrett rechts
            for c in (0..cols / 2).step_by(2) {
                let r = Rect::from_min_size(Pos2::new((x0 + c as f32) / ppp, y0 / ppp), Vec2::new(px, rows as f32 / ppp));
                p.rect_filled(r, 0.0, Color32::WHITE);
            }
            // rechts: waagerechte 1-px-Streifen
            for r in (0..rows).step_by(2) {
                let rr = Rect::from_min_size(Pos2::new((x0 + (cols / 2) as f32) / ppp, (y0 + r as f32) / ppp), Vec2::new((cols - cols / 2) as f32 / ppp, px));
                p.rect_filled(rr, 0.0, Color32::WHITE);
            }
            p.text(Pos2::new(tx + tw + 12.0, ty), Align2::LEFT_TOP,
                "<- Streifen, je 1 physisches Pixel breit (senkrecht/waagerecht).\n   Scharf = sauberes Schwarz/Weiß.\n   Unscharf (vom Compositor skaliert) = graue Fläche.",
                FontId::proportional(12.0), dim);

            // DAW-Attrappe
            let top = ty + th + 24.0;
            let area = Rect::from_min_max(Pos2::new(16.0, top), Pos2::new(screen.right() - 16.0, screen.bottom() - 16.0));
            p.rect_filled(area, 4.0, Color32::from_rgb(30, 33, 38));
            let header_w = 170.0; let mixer_w = 70.0;
            let lane_x0 = area.left() + header_w; let lane_x1 = area.right() - mixer_w;
            // Lineal
            let ruler_h = 22.0;
            let bars = 8; let bar_w = (lane_x1 - lane_x0) / bars as f32;
            for b in 0..=bars * 4 {
                let x = snap(lane_x0 + b as f32 * bar_w / 4.0, ppp);
                let major = b % 4 == 0;
                p.line_segment([Pos2::new(x, area.top() + if major { 4.0 } else { 13.0 }), Pos2::new(x, area.top() + ruler_h)],
                    Stroke::new(px, if major { fg } else { dim }));
                if major && b < bars * 4 {
                    p.text(Pos2::new(x + 4.0, area.top() + 3.0), Align2::LEFT_TOP, format!("{}", b / 4 + 1), FontId::proportional(11.0), fg);
                }
            }
            let names = ["Drums", "Bass · Serum 2", "Pad · Dragonfly", "Vocals"];
            let colors = [Color32::from_rgb(90, 170, 255), Color32::from_rgb(255, 120, 90), Color32::from_rgb(150, 220, 120), Color32::from_rgb(220, 150, 255)];
            let lane_h = ((area.height() - ruler_h) / names.len() as f32).min(90.0);
            for (i, name) in names.iter().enumerate() {
                let ly = area.top() + ruler_h + i as f32 * lane_h;
                let yl = snap(ly, ppp);
                p.line_segment([Pos2::new(area.left(), yl), Pos2::new(area.right(), yl)], Stroke::new(px, Color32::from_rgb(55, 60, 68)));
                p.text(Pos2::new(area.left() + 10.0, ly + 8.0), Align2::LEFT_TOP, *name, FontId::proportional(13.0), fg);
                p.text(Pos2::new(area.left() + 10.0, ly + 28.0), Align2::LEFT_TOP, "M  S  R   −3,5 dB", FontId::monospace(11.0), dim);
                // Clip mit Wellenform
                let clip = Rect::from_min_max(Pos2::new(lane_x0 + 4.0 + i as f32 * 30.0, ly + 4.0), Pos2::new(lane_x1 - 4.0 - i as f32 * 60.0, ly + lane_h - 4.0));
                p.rect_filled(clip, 3.0, colors[i].gamma_multiply(0.25));
                p.rect_stroke(clip, 3.0, Stroke::new(px, colors[i]), StrokeKind::Inside);
                let mid = clip.center().y; let amp = clip.height() * 0.42;
                let w = clip.width() as usize;
                let n = (w as f32 * ppp) as usize; // eine Säule je physischem Pixel
                for k in 0..n {
                    let a = k * self.wave.len() / n.max(1); let b = ((k + 1) * self.wave.len() / n.max(1)).max(a + 1);
                    let (mut lo, mut hi) = (0.0f32, 0.0f32);
                    for s in &self.wave[a..b.min(self.wave.len())] { lo = lo.min(*s); hi = hi.max(*s); }
                    let x = clip.left() + (k as f32 + 0.5) / ppp;
                    p.line_segment([Pos2::new(x, mid - hi * amp), Pos2::new(x, mid - lo * amp)], Stroke::new(px, colors[i]));
                }
            }
            // Fader rechts
            let fr = Rect::from_min_max(Pos2::new(lane_x1 + 20.0, area.top() + ruler_h + 10.0), Pos2::new(lane_x1 + 50.0, area.bottom() - 12.0));
            let resp = ui.interact(fr, egui::Id::new("fader"), Sense::drag());
            if let Some(pos) = resp.interact_pointer_pos() {
                self.fader = (1.0 - (pos.y - fr.top()) / fr.height()).clamp(0.0, 1.0);
            }
            p.rect_filled(Rect::from_center_size(fr.center(), Vec2::new(4.0, fr.height())), 2.0, Color32::from_rgb(60, 64, 72));
            let ky = fr.bottom() - self.fader * fr.height();
            p.rect_filled(Rect::from_center_size(Pos2::new(fr.center().x, ky), Vec2::new(28.0, 12.0)), 2.0, Color32::from_rgb(200, 204, 210));
            p.text(Pos2::new(fr.center().x, fr.bottom() + 2.0), Align2::CENTER_TOP,
                format!("{:+.1} dB", 20.0 * (self.fader.max(1e-4) / 0.7).log10() * 2.0), FontId::monospace(10.0), fg);
        });
    }
}
