//! Anschluss der Unterspuren der Automation (OSY-21, `crate::automation::unterspuren`) an das
//! Arrangement: Lage unter den Clips jeder Spur, Werkzeug, Tasten.
use super::{Arrangement, Werkzeug, werkzeuge};
use crate::automation::kurvenpunkte::Modus;
use crate::automation::unterspuren::{Umfeld, Unterspuren};
use eframe::egui::{self, Rect};
use osynth_engine::Status;
use osynth_modell::Projekt;

impl Arrangement {
    /// Unterspuren zeichnen und bedienen (nach den Spurköpfen, vor Playhead und Bildlaufleisten).
    pub(super) fn automation_zeichnen(&mut self, ui: &mut egui::Ui, spuren_r: Rect, p: &mut Projekt, st: &Status, gewaehlt: Option<&str>) {
        let ns = p.spuren.len();
        let unten: Vec<f32> = (0..ns).map(|i| spuren_r.min.y + self.zeilen.y(i) - self.scroll_y + self.zeilen.h(i)).collect();
        // OSY-64: sichtbare Bus- und Master-Spuren am Ende des Arrangements
        let mut extra: Vec<(String, Option<u8>, f32)> = Vec::new();
        let mut zi = ns;
        for b in &p.busse {
            if b.im_arrangement {
                let y = spuren_r.min.y + self.zeilen.y(zi) - self.scroll_y + self.zeilen.h(zi);
                extra.push((b.id.clone(), Some(b.farbe), y));
                zi += 1;
            }
        }
        if p.master_im_arrangement {
            let y = spuren_r.min.y + self.zeilen.y(zi) - self.scroll_y + self.zeilen.h(zi);
            extra.push((crate::automation::MASTER.to_string(), None, y));
        }
        // Werkzeug wie auf der Spurfläche: links bzw. Strg+links
        let mods = ui.input(|i| i.modifiers);
        let wz = werkzeuge::werkzeug_fuer(self.werkzeug, self.werkzeug_strg, None, false, &mods).unwrap_or_default();
        let modus = match wz {
            Werkzeug::Stift => Modus::Stift,
            Werkzeug::AutomationAuswahl => Modus::Auswahl,
            Werkzeug::AutomationKurve => Modus::Kurve,
            _ => Modus::Zeiger,
        };
        let u = Umfeld { spuren_r, koepfe_r: self.koepfe_rect, unten: &unten, extra: &extra, achse: &self.achse, raster: self.raster, modus, v_zoom: self.v_zoom, position: st.position, gewaehlt };
        self.auto.zeichnen(ui, &u, p);
    }

    /// Unterspuren der Automation (Taste A, Lagen für Tests und Bilder).
    pub fn automation(&self) -> &Unterspuren {
        &self.auto
    }

    pub fn automation_mut(&mut self) -> &mut Unterspuren {
        &mut self.auto
    }
}
