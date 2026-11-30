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
        let unten: Vec<f32> = (0..p.spuren.len()).map(|i| spuren_r.min.y + self.zeilen.y(i) - self.scroll_y + self.zeilen.h(i)).collect();
        // Werkzeug wie auf der Spurfläche: links bzw. Strg+links
        let mods = ui.input(|i| i.modifiers);
        let wz = werkzeuge::werkzeug_fuer(self.werkzeug, self.werkzeug_strg, None, false, &mods).unwrap_or_default();
        let modus = match wz {
            Werkzeug::Stift => Modus::Stift,
            Werkzeug::AutomationAuswahl => Modus::Auswahl,
            Werkzeug::AutomationKurve => Modus::Kurve,
            _ => Modus::Zeiger,
        };
        let u = Umfeld { spuren_r, koepfe_r: self.koepfe_rect, unten: &unten, achse: &self.achse, raster: self.raster, modus, v_zoom: self.v_zoom, position: st.position, gewaehlt };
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
