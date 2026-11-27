//! Felder rechts im Mixer (Version F, `.outp .og`): „Lautheit“ und „Ausgangsschutz“.
//!
//! Den Verlauf (Kurzzeit-Lautheit über die letzten 30 s) und die Dynamik (LRA) sammelt die
//! Oberfläche selbst aus `Status.lufs_kurz`, solange abgespielt wird. Die Engine liefert nur
//! Momentwerte. Die gestrichelte Linie im Verlauf zeigt den integrierten Wert.
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Id, Rect, Sense, Stroke, Ui, pos2, vec2};
use osynth_engine::{Befehl, Engine, Schutz, Status};
use std::collections::VecDeque;

/// Abstand der Verlaufspunkte (s) und Länge des Verlaufs (Punkte) → 30 s
const VERLAUF_TAKT_S: f64 = 0.25;
const VERLAUF_PUNKTE: usize = 120;
/// Wertebereich der Verlaufskurve (LUFS), oben … unten
const KURVE_OBEN: f32 = 0.0;
const KURVE_UNTEN: f32 = -24.0;
/// Grenze des Ausgangsschutzes (siehe Engine)
pub const SCHUTZ_GRENZE_DBFS: f64 = 6.0;

#[derive(Clone, Default)]
struct Verlauf {
    werte: VecDeque<f32>,
    /// alle Kurzzeitwerte seit Start (für die LRA), höchstens 1 h
    alle: Vec<f32>,
    letzte: f64,
}

#[derive(Clone, Copy, Default)]
struct SchutzZaehler {
    war_ausgeloest: bool,
    anzahl: u32,
}

/// Lautheit in LUFS als Text; unter −70 („Stille“) „−∞“.
pub fn lufs_text(v: f32) -> String {
    if !v.is_finite() || v < -70.0 { "−∞".into() } else { theme::zahl(v as f64, 1) }
}

/// Lautheitsbereich (LRA, EBU R 128 vereinfacht) aus Kurzzeitwerten:
/// absolute Schwelle −70 LUFS, relative Schwelle 20 LU unter dem Mittel, dann 10. bis 95. Perzentil.
pub fn lra(kurz: &[f32]) -> Option<f32> {
    let ueber: Vec<f32> = kurz.iter().copied().filter(|v| v.is_finite() && *v > -70.0).collect();
    if ueber.len() < 2 {
        return None;
    }
    // Mittel im Energiebereich
    let energie: f64 = ueber.iter().map(|v| 10f64.powf(*v as f64 / 10.0)).sum::<f64>() / ueber.len() as f64;
    let mittel = 10.0 * energie.log10();
    let mut rel: Vec<f32> = ueber.into_iter().filter(|v| *v as f64 > mittel - 20.0).collect();
    if rel.len() < 2 {
        return None;
    }
    rel.sort_by(|a, b| a.total_cmp(b));
    let perz = |q: f32| {
        let i = ((rel.len() - 1) as f32 * q).round() as usize;
        rel[i.min(rel.len() - 1)]
    };
    Some(perz(0.95) - perz(0.10))
}

fn kv(p: &egui::Painter, r: Rect, links: &str, rechts: &str) {
    p.text(r.left_center(), Align2::LEFT_CENTER, links, theme::schrift(12.0), theme::T_2);
    p.text(r.right_center(), Align2::RIGHT_CENTER, rechts, theme::schrift_medium(12.0), theme::T);
}

fn feld(ui: &Ui, rect: Rect, titel: &str) -> (egui::Painter, Rect) {
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, theme::HEAD);
    let innen = Rect::from_x_y_ranges(rect.left() + 14.0..=rect.right() - 14.0, rect.top() + 12.0..=rect.bottom() - 12.0);
    p.text(innen.left_top() + vec2(0.0, 8.0), Align2::LEFT_CENTER, titel, theme::schrift_semibold(12.0), theme::T_HI);
    (p, innen)
}

/// Feld „Lautheit“: großer integrierter Wert, Verlauf, Kurzzeit, True Peak, Dynamik.
pub fn lautheit(ui: &mut Ui, rect: Rect, status: &Status) {
    let vid = Id::unique("osynth-c2-lautheit-verlauf");
    let jetzt = ui.input(|i| i.time);
    let v = ui.ctx().data_mut(|d| {
        let v = d.get_temp_mut_or_default::<Verlauf>(vid);
        if status.spielt && jetzt - v.letzte >= VERLAUF_TAKT_S {
            v.letzte = jetzt;
            v.werte.push_back(status.lufs_kurz);
            while v.werte.len() > VERLAUF_PUNKTE {
                v.werte.pop_front();
            }
            if v.alle.len() < 14_400 {
                v.alle.push(status.lufs_kurz);
            }
        }
        v.clone()
    });
    if status.spielt {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(VERLAUF_TAKT_S));
    }

    let (p, innen) = feld(ui, rect, "Lautheit");
    let mut y = innen.top() + 15.0 + 10.0;
    // großer Wert mit Einheit dahinter
    let gross = p.text(pos2(innen.left(), y + 15.0), Align2::LEFT_CENTER, lufs_text(status.lufs_integriert), theme::schrift_medium(30.0), theme::T_HI);
    p.text(pos2(gross.right() + 6.0, gross.bottom() - 6.0), Align2::LEFT_BOTTOM, "LUFS integriert", theme::schrift(12.0), theme::T_3);
    y += 30.0 + 10.0;

    // Verlauf
    let kurve = Rect::from_min_size(pos2(innen.left(), y), vec2(innen.width(), 64.0));
    p.rect_filled(kurve, 3.0, theme::WELL);
    let y_von = |l: f32| {
        let t = ((l - KURVE_OBEN) / (KURVE_UNTEN - KURVE_OBEN)).clamp(0.0, 1.0);
        kurve.top() + t * kurve.height()
    };
    if status.lufs_integriert.is_finite() && status.lufs_integriert > -70.0 {
        let ly = widgets::linie_lage(y_von(status.lufs_integriert), ui.pixels_per_point());
        let lb = widgets::linienbreite(ui.pixels_per_point());
        let mut x = kurve.left();
        while x < kurve.right() {
            p.line_segment([pos2(x, ly), pos2((x + 2.0).min(kurve.right()), ly)], Stroke::new(lb, theme::T_3));
            x += 5.0;
        }
    }
    if v.werte.len() >= 2 {
        let schritt = kurve.width() / (VERLAUF_PUNKTE - 1) as f32;
        let start = kurve.right() - schritt * (v.werte.len() - 1) as f32;
        let punkte: Vec<egui::Pos2> = v
            .werte
            .iter()
            .enumerate()
            .map(|(i, l)| pos2(start + i as f32 * schritt, if l.is_finite() { y_von(*l) } else { kurve.bottom() }))
            .collect();
        p.add(egui::Shape::line(punkte, Stroke::new(1.4, theme::KNOB_VALUE)));
    }
    y += 64.0 + 10.0;

    let zeile = |y: f32| Rect::from_min_size(pos2(innen.left(), y), vec2(innen.width(), 16.0));
    kv(&p, zeile(y), "Kurzzeit", &format!("{} LUFS", lufs_text(status.lufs_kurz)));
    y += 16.0 + 10.0;
    let tp = if status.true_peak_db.is_finite() && status.true_peak_db > -144.0 { widgets::db_zahl(status.true_peak_db as f64) } else { "−∞".into() };
    kv(&p, zeile(y), "True Peak", &format!("{tp} dBTP"));
    y += 16.0 + 10.0;
    let lra_text = lra(&v.alle).map(|l| format!("{} LU", theme::zahl(l as f64, 1))).unwrap_or_else(|| "—".into());
    kv(&p, zeile(y), "Dynamik (LRA)", &lra_text);
}

/// Feld „Ausgangsschutz“: Bereit/Ausgelöst mit Grund, Grenze, Reaktion, Zähler, Freigeben.
pub fn ausgangsschutz(ui: &mut Ui, rect: Rect, status: &Status, engine: &Engine) {
    let zid = Id::unique("osynth-c2-schutz-zaehler");
    let ausgeloest = matches!(status.schutz, Schutz::Ausgeloest { .. });
    let z = ui.ctx().data_mut(|d| {
        let z = d.get_temp_mut_or_default::<SchutzZaehler>(zid);
        if ausgeloest && !z.war_ausgeloest {
            z.anzahl += 1;
        }
        z.war_ausgeloest = ausgeloest;
        *z
    });

    let (p, innen) = feld(ui, rect, "Ausgangsschutz");
    let mut y = innen.top() + 15.0 + 10.0;
    let (farbe, text) = if ausgeloest { (theme::RED, "Ausgelöst") } else { (theme::GREEN, "Bereit") };
    p.circle_filled(pos2(innen.left() + 4.0, y + 10.0), 4.0, farbe);
    p.text(pos2(innen.left() + 16.0, y + 10.0), Align2::LEFT_CENTER, text, theme::schrift_semibold(15.0), theme::T_HI);
    y += 20.0 + 10.0;

    if let Schutz::Ausgeloest { grund } = &status.schutz {
        let galley = p.layout(grund.clone(), theme::schrift(12.0), theme::T, innen.width());
        let h = galley.size().y;
        p.galley(pos2(innen.left(), y), galley, theme::T);
        y += h + 8.0;
        let knopf = Rect::from_min_size(pos2(innen.left(), y), vec2(innen.width().min(140.0), 26.0));
        let resp = ui.interact(knopf, zid.with("frei"), Sense::click());
        p.rect_filled(knopf, theme::CTL_RADIUS, if resp.hovered() { theme::CTL_HI } else { theme::CTL });
        p.text(knopf.center(), Align2::CENTER_CENTER, "Ausgang freigeben", theme::schrift_medium(12.0), theme::T_HI);
        if resp.clicked() {
            engine.befehl(Befehl::SchutzZuruecksetzen);
        }
        y += 26.0 + 10.0;
    }

    let zeile = |y: f32| Rect::from_min_size(pos2(innen.left(), y), vec2(innen.width(), 16.0));
    kv(&p, zeile(y), "Grenze", &format!("+{} dBFS", theme::zahl(SCHUTZ_GRENZE_DBFS, 1)));
    y += 16.0 + 10.0;
    kv(&p, zeile(y), "Reaktion", "< 1 ms");
    y += 16.0 + 10.0;
    kv(&p, zeile(y), "Ausgelöst", &format!("{} ×", z.anzahl));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lufs_texte() {
        assert_eq!(lufs_text(-8.44), "−8,4");
        assert_eq!(lufs_text(-80.0), "−∞");
        assert_eq!(lufs_text(f32::NEG_INFINITY), "−∞");
    }

    #[test]
    fn lra_bereich() {
        assert_eq!(lra(&[]), None);
        assert_eq!(lra(&[-10.0]), None);
        // gleichmäßig −20 … −10 LUFS: 10. bis 95. Perzentil ≈ 8,5 LU
        let werte: Vec<f32> = (0..=100).map(|i| -20.0 + i as f32 * 0.1).collect();
        let l = lra(&werte).unwrap();
        assert!((l - 8.5).abs() < 0.11, "{l}");
        // Stille und sehr leise Teile zählen nicht
        let mut mit_stille = werte.clone();
        mit_stille.extend([-90.0; 50]);
        mit_stille.extend([-45.0; 50]);
        assert!((lra(&mit_stille).unwrap() - l).abs() < 1e-4);
        // konstante Lautheit: 0 LU
        assert_eq!(lra(&[-9.0; 20]), Some(0.0));
    }
}
