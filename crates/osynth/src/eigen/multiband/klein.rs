//! Kurzfassung der Multiband-Dynamik in der Geräte-Kette, im Designsystem von OSYNTH
//! (`theme.rs`): oben Modus und Zahl der Bänder, darunter die Bänder als Flächen über der
//! Frequenz, die Kurve der Pegeländerung im Augenblick und je Band ein Balken für die Regelung.
//! Das große Fenster im Aussehen des Vorbilds zeichnen die Nachbarmodule; hier bleibt alles flach.
use super::anzeige::regelung;
use crate::eigen::Umfeld;
use crate::eigen::kurve::{self, Achsen};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Ui, pos2, vec2};
use osynth_geraete::multiband::{geordnet, kurve_db};
use osynth_modell::{MB_BAENDER, MbEinstellung, multiband_param as mp};

/// Farbe eines Bands in der Kurzfassung (Platz 0…5), aus dem Designsystem
const BAND_FARBEN: [Color32; MB_BAENDER] = [theme::AMBER, theme::GREEN, theme::EIS, theme::RED, theme::YELLOW, theme::BLAU];
/// Anzeigebereich der Kurzfassung in dB
const BEREICH_DB: f64 = 18.0;

pub fn bandfarbe(platz: u8) -> Color32 {
    BAND_FARBEN[platz as usize % MB_BAENDER]
}

/// Gain je Platz für die Kurve: Bandpegel plus Regelung im Augenblick, mit Mix.
fn gains(m: &MbEinstellung, dyn_db: &[f64; MB_BAENDER]) -> [f64; MB_BAENDER] {
    let mut g = [0.0; MB_BAENDER];
    for b in m.baender.iter().filter(|b| b.an) {
        let i = b.platz as usize % MB_BAENDER;
        g[i] = if b.stumm { -100.0 } else { m.mix * (b.pegel_db + dyn_db[i]) };
    }
    g
}

/// Kurzfassung in der Geräte-Kette. Nur Anzeige; Doppelklick auf den Gerätekopf öffnet das Fenster.
pub fn kurz(ui: &mut Ui, rect: Rect, m: &mut MbEinstellung, u: &Umfeld) {
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();
    let r = rect.shrink2(vec2(theme::abstand::M, theme::abstand::S));
    if r.height() < 36.0 {
        return;
    }
    let farbe = if u.umgangen { theme::T_3 } else { theme::T_HI };
    let zeile = r.top() + theme::FS_NEBEN * 0.5 + 1.0;
    p.text(pos2(r.left(), zeile), Align2::LEFT_CENTER, m.modus.name(), theme::schrift_medium(theme::FS_NEBEN), farbe);
    let text = match m.baender.len() {
        0 => "kein Band".to_string(),
        1 => "1 Band".to_string(),
        n => format!("{n} Bänder"),
    };
    p.text(pos2(r.right(), zeile), Align2::RIGHT_CENTER, text, theme::schrift(theme::FS_KLEIN), if u.umgangen { theme::T_3 } else { theme::T_2 });

    let feld = kurve::auf_pixel(Rect::from_min_max(pos2(r.left(), r.top() + theme::FS_NEBEN + theme::abstand::M), r.max), ppp);
    if feld.height() < 16.0 {
        return;
    }
    let resp = ui.interact(feld, egui::Id::unique(("osynth-mb-kurz", u.plugin_id)), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Multiband Bänder"));
    p.rect_filled(feld, theme::ecke_m(), theme::WELL);
    let a = Achsen::neu(feld, mp::FREQ_MIN, 22_000.0, BEREICH_DB, theme::abstand::XS, theme::abstand::XS);
    let pc = p.with_clip_rect(feld.intersect(p.clip_rect()));
    let null = a.y_von(0.0);
    widgets::linie_h(&pc, feld.left(), feld.right(), null, theme::HAIR);

    let dyn_db = regelung(m, u);
    // mit den Flanken, die der Modus wirklich rechnet
    let mk = super::fuer_kurve(m);
    let ordnung = geordnet(&mk);
    for b in &m.baender {
        let i = b.platz as usize % MB_BAENDER;
        let Some(o) = ordnung[i] else { continue };
        let farbe = bandfarbe(b.platz);
        let x0 = if o.bauart.unten.is_none() { feld.left() } else { a.x_von(o.von) };
        let x1 = if o.bauart.oben.is_none() { feld.right() } else { a.x_von(o.bis) };
        let aktiv = b.an && !u.umgangen;
        pc.rect_filled(Rect::from_min_max(pos2(x0, feld.top()), pos2(x1, feld.bottom())), 0.0, theme::deckend(farbe, if aktiv { 0.13 } else { 0.05 }));
        for x in [x0, x1] {
            if x > feld.left() + 1.0 && x < feld.right() - 1.0 {
                widgets::linie_v(&pc, x, feld.top(), feld.bottom(), theme::deckend(farbe, if aktiv { 0.5 } else { 0.25 }));
            }
        }
        // Regelung im Augenblick als Balken von der Nulllinie (nach unten: das Band senkt ab)
        let d = dyn_db[i];
        if d.abs() > 0.05 {
            let xm = 0.5 * (x0 + x1);
            let y = a.y_von(d).clamp(feld.top(), feld.bottom());
            let halb = ((x1 - x0) * 0.5 - 2.0).clamp(1.5, 5.0);
            pc.rect_filled(Rect::from_min_max(pos2(xm - halb, null.min(y)), pos2(xm + halb, null.max(y))), theme::ecke_s(), farbe);
        }
    }
    // Kurve der Pegeländerung
    if !m.baender.is_empty() {
        let g = gains(m, &dyn_db);
        let n = (feld.width() / 2.0).max(8.0) as usize;
        let punkte: Vec<Pos2> = (0..=n)
            .map(|i| {
                let x = feld.left() + feld.width() * i as f32 / n as f32;
                pos2(x, a.y_von(kurve_db(&mk, &g, a.f_von(x))).clamp(feld.top() - 2.0, feld.bottom() + 2.0))
            })
            .collect();
        kurve::linie(&pc, &punkte, theme::linie_stark(ppp), if u.umgangen { theme::T_3 } else { theme::T_HI });
    }
    if dyn_db.iter().any(|d| d.abs() > 0.02) {
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gains_mit_mix_und_stumm() {
        let mut m = MbEinstellung::default();
        m.band_anlegen(100.0, 400.0);
        m.band_anlegen(1000.0, 4000.0);
        m.band_anlegen(5000.0, 20_000.0);
        m.baender[0].pegel_db = -4.0;
        m.baender[1].stumm = true;
        m.baender[2].an = false;
        m.baender[2].pegel_db = 9.0;
        m.mix = 0.5;
        let mut d = [0.0; MB_BAENDER];
        d[0] = -2.0;
        assert_eq!(gains(&m, &d), [-3.0, -100.0, 0.0, 0.0, 0.0, 0.0]);
    }
}
