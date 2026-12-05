//! Felder rechts im Mixer (Version F, `.outp .og`): „Lautheit“ und „Ausgangsschutz“.
//!
//! Den Verlauf (Kurzzeit-Lautheit über die letzten 30 s) sammelt die Oberfläche selbst aus
//! `Status.lufs_kurz`, solange abgespielt wird. Die gestrichelte Linie im Verlauf zeigt den
//! integrierten Wert. Die Dynamik (LRA) kommt aus `Status.lra`; solange die Engine dort 0
//! meldet, rechnet die Oberfläche sie aus dem gesammelten Verlauf.
//!
//! Klick auf den großen Wert setzt die integrierte Lautheit zurück (`Befehl::LautheitZuruecksetzen`).
//!
//! Der Kopfhörer-Modus (Zeile im Schutz-Feld) ist eine Programmeinstellung, nicht Teil des
//! Projekts: [`Kopfhoerer`] liegt vorerst im egui-Speicher und geht als
//! `Befehl::KopfhoererModus` an die Engine. Die Einstellungen der App übernehmen ihn später
//! über [`kopfhoerer`] / [`kopfhoerer_setzen`].
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Id, Rect, Sense, Stroke, Ui, pos2, vec2};
use osynth_engine::{Befehl, Engine, Schutz, Status};
use eframe::egui::CursorIcon;
use std::collections::VecDeque;

/// Abstand der Verlaufspunkte (s) und Länge des Verlaufs (Punkte) → 30 s
const VERLAUF_TAKT_S: f64 = 0.25;
const VERLAUF_PUNKTE: usize = 120;
/// Wertebereich der Verlaufskurve (LUFS), oben … unten
const KURVE_OBEN: f32 = 0.0;
const KURVE_UNTEN: f32 = -24.0;
/// Kopfhörer-Modus (Stevens Entscheidung 6, geändert 1.12.2026): fester Lautstärkedeckel am
/// Ausgang; die Schutzgrenze ist separat einstellbar (Standard +18 dBFS). Programmeinstellung, Standard an, Deckel −12 dB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kopfhoerer {
    pub an: bool,
    pub deckel_db: f64,
}

impl Default for Kopfhoerer {
    fn default() -> Self {
        Kopfhoerer { an: true, deckel_db: KOPFHOERER_DECKEL_STANDARD_DB }
    }
}

pub const KOPFHOERER_DECKEL_STANDARD_DB: f64 = -12.0;
pub const KOPFHOERER_DECKEL_MIN_DB: f64 = -40.0;
pub const KOPFHOERER_DECKEL_MAX_DB: f64 = 0.0;

#[derive(Clone, Copy, Default)]
struct KopfhoererSpeicher {
    wert: Kopfhoerer,
    /// schon an die Engine geschickt
    gesendet: bool,
}

fn kopfhoerer_id() -> Id {
    Id::unique("osynth-c2-kopfhoerer")
}

/// Aktuelle Einstellung (Standard, solange nichts gesetzt ist).
pub fn kopfhoerer(ctx: &egui::Context) -> Kopfhoerer {
    ctx.data(|d| d.get_temp::<KopfhoererSpeicher>(kopfhoerer_id())).map(|k| k.wert).unwrap_or_default()
}

/// Einstellung setzen (z. B. beim Laden der Programmeinstellungen) und an die Engine schicken.
pub fn kopfhoerer_setzen(ctx: &egui::Context, engine: &Engine, k: Kopfhoerer) {
    let k = Kopfhoerer { an: k.an, deckel_db: deckel_begrenzen(k.deckel_db) };
    ctx.data_mut(|d| d.insert_temp(kopfhoerer_id(), KopfhoererSpeicher { wert: k, gesendet: true }));
    engine.befehl(Befehl::KopfhoererModus { an: k.an, deckel_db: k.deckel_db });
}

/// Deckel auf den erlaubten Bereich und 0,5 dB runden.
pub fn deckel_begrenzen(db: f64) -> f64 {
    ((db * 2.0).round() / 2.0).clamp(KOPFHOERER_DECKEL_MIN_DB, KOPFHOERER_DECKEL_MAX_DB)
}

#[derive(Clone, Default)]
struct Verlauf {
    werte: VecDeque<f32>,
    /// alle Kurzzeitwerte seit Start (für die LRA), höchstens 1 h
    alle: Vec<f32>,
    /// zwischengespeicherte LRA (wird nur bei neuem Wert oder Reset neu berechnet, nicht 60×/s)
    lra_cache: Option<f32>,
    letzte: f64,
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
    p.text(r.left_center(), Align2::LEFT_CENTER, links, theme::schrift(theme::FS_TEXT), theme::t_2());
    p.text(r.right_center(), Align2::RIGHT_CENTER, rechts, theme::schrift_medium(theme::FS_TEXT), theme::t());
}

fn feld(ui: &Ui, rect: Rect, titel: &str) -> (egui::Painter, Rect) {
    let p = ui.painter_at(rect);
    p.rect_filled(rect, theme::ecke_l(), theme::head());
    let innen = Rect::from_x_y_ranges(rect.left() + theme::abstand::L..=rect.right() - theme::abstand::L, rect.top() + theme::abstand::L..=rect.bottom() - theme::abstand::L);
    p.text(innen.left_top() + vec2(0.0, theme::abstand::M), Align2::LEFT_CENTER, titel, theme::schrift_semibold(theme::FS_TEXT), theme::t_hi());
    (p, innen)
}

/// Feld „Lautheit“: großer integrierter Wert (Klick setzt zurück), Verlauf, Kurzzeit,
/// True Peak, Dynamik.
pub fn lautheit(ui: &mut Ui, rect: Rect, status: &Status, engine: &Engine) {
    let vid = Id::unique("osynth-c2-lautheit-verlauf");
    let jetzt = ui.input(|i| i.time);
    let (kurve_werte, lra_cache) = ui.ctx().data_mut(|d| {
        let v = d.get_temp_mut_or_default::<Verlauf>(vid);
        if status.spielt && jetzt - v.letzte >= VERLAUF_TAKT_S {
            v.letzte = jetzt;
            v.werte.push_back(status.lufs_kurz);
            while v.werte.len() > VERLAUF_PUNKTE {
                v.werte.pop_front();
            }
            if v.alle.len() < 14_400 {
                v.alle.push(status.lufs_kurz);
                if status.lra <= 0.0 {
                    v.lra_cache = lra(&v.alle);
                }
            }
        }
        // Nur die max. 120 Punkte (480 B) für die Kurve kopieren, nie `v.alle` (bis 57 KB)
        (v.werte.clone(), v.lra_cache)
    });
    if status.spielt {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(VERLAUF_TAKT_S));
    }

    let (p, innen) = feld(ui, rect, "Lautheit");
    let mut y = innen.top() + theme::H_XS + theme::abstand::M;
    // großer Wert mit Einheit dahinter (feste Zeilenhöhe, damit −∞ → Zahl nicht springt)
    let hat_wert = status.lufs_integriert.is_finite() && status.lufs_integriert > -70.0;
    let wert_h = theme::H_L;
    let wert_r = Rect::from_min_size(pos2(innen.left(), y), vec2(innen.width(), wert_h));
    let klick = ui
        .interact(wert_r, vid.with("zuruecksetzen"), Sense::click())
        .on_hover_text("Klicken: integrierte Lautheit neu beginnen");
    let kz = theme::Zustand::von(&klick);
    if let (Some(bg), _) = theme::knopf_farben(theme::Knopf::Still, kz) {
        p.rect_filled(wert_r.expand2(vec2(theme::abstand::XS, 0.0)), theme::ecke_m(), bg);
    }
    if klick.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let wert_schrift = if hat_wert { theme::schrift_medium(theme::FS_LOGO) } else { theme::schrift_medium(theme::FS_ZAHL) };
    let wert_farbe = if hat_wert { theme::t_hi() } else if kz.hover { theme::t() } else { theme::t_2() };
    let gross = p.text(pos2(innen.left(), wert_r.center().y), Align2::LEFT_CENTER, lufs_text(status.lufs_integriert), wert_schrift, wert_farbe);
    let einheit_y = if hat_wert { gross.bottom() - theme::abstand::S } else { wert_r.center().y + theme::abstand::XXS };
    let einheit_anker = if hat_wert { Align2::LEFT_BOTTOM } else { Align2::LEFT_CENTER };
    p.text(pos2(gross.right() + theme::abstand::S, einheit_y), einheit_anker, "LUFS integriert", theme::schrift(theme::FS_TEXT), theme::t_3());
    if klick.clicked() {
        engine.befehl(Befehl::LautheitZuruecksetzen);
        ui.ctx().data_mut(|d| {
            let v = d.get_temp_mut_or_default::<Verlauf>(vid);
            v.alle.clear();
            v.lra_cache = None;
        });
    }
    y += wert_h + theme::abstand::L;

    // Verlauf
    let kurve = Rect::from_min_size(pos2(innen.left(), y), vec2(innen.width(), 64.0));
    p.rect_filled(kurve, theme::ecke_m(), theme::well());
    let y_von = |l: f32| {
        let t = ((l - KURVE_OBEN) / (KURVE_UNTEN - KURVE_OBEN)).clamp(0.0, 1.0);
        kurve.top() + t * kurve.height()
    };
    if hat_wert {
        let ppp = ui.pixels_per_point();
        let ly = widgets::linie_lage(y_von(status.lufs_integriert), ppp);
        let mut x = kurve.left();
        while x < kurve.right() {
            p.line_segment([pos2(x, ly), pos2((x + 2.0).min(kurve.right()), ly)], theme::strich(ppp, theme::t_3()));
            x += 5.0;
        }
    }
    if kurve_werte.len() >= 2 {
        let schritt = kurve.width() / (VERLAUF_PUNKTE - 1) as f32;
        let start = kurve.right() - schritt * (kurve_werte.len() - 1) as f32;
        let punkte: Vec<egui::Pos2> = kurve_werte
            .iter()
            .enumerate()
            .map(|(i, l)| pos2(start + i as f32 * schritt, if l.is_finite() { y_von(*l) } else { kurve.bottom() }))
            .collect();
        p.add(egui::Shape::line(punkte, Stroke::new(1.4, theme::knob_value())));
    }
    y += 64.0 + theme::abstand::L;

    let zeile = |y: f32| Rect::from_min_size(pos2(innen.left(), y), vec2(innen.width(), theme::H_XS));
    kv(&p, zeile(y), "Kurzzeit", &format!("{} LUFS", lufs_text(status.lufs_kurz)));
    y += theme::H_XS + theme::abstand::M;
    let tp = if status.true_peak_db.is_finite() && status.true_peak_db > -144.0 { widgets::db_zahl(status.true_peak_db as f64) } else { "−∞".into() };
    kv(&p, zeile(y), "True Peak", &format!("{tp} dBTP"));
    y += theme::H_XS + theme::abstand::M;
    let lra_wert = if status.lra > 0.0 { Some(status.lra) } else { lra_cache };
    let lra_text = lra_wert.map(|l| format!("{} LU", theme::zahl(l as f64, 1))).unwrap_or_else(|| "—".into());
    kv(&p, zeile(y), "Dynamik (LRA)", &lra_text);
}

/// Feld „Ausgangsschutz“: Bereit/Ausgelöst mit Grund und Freigeben, Grenze, Reaktion,
/// Zähler, Kopfhörer-Modus mit Deckel.
pub fn ausgangsschutz(ui: &mut Ui, rect: Rect, status: &Status, engine: &Engine) {
    let zid = Id::unique("osynth-c2-schutz");
    // Kopfhörer-Einstellung beim ersten Bild an die Engine schicken
    let kh: KopfhoererSpeicher = ui.ctx().data(|d| d.get_temp(kopfhoerer_id())).unwrap_or_default();
    if !kh.gesendet {
        kopfhoerer_setzen(ui.ctx(), engine, kh.wert);
    }
    let mut kh = kh.wert;
    let ausgeloest = matches!(status.schutz, Schutz::Ausgeloest { .. });

    let (p, innen) = feld(ui, rect, "Ausgangsschutz");
    let mut y = innen.top() + theme::H_XS + theme::abstand::M;
    let (farbe, text) = if ausgeloest { (theme::red(), "Ausgelöst") } else { (theme::green(), "Bereit") };
    p.circle_filled(pos2(innen.left() + theme::abstand::XS, y + theme::H_S / 2.0), theme::abstand::XS, farbe);
    p.text(pos2(innen.left() + theme::abstand::XL, y + theme::H_S / 2.0), Align2::LEFT_CENTER, text, theme::schrift_semibold(theme::FS_TITEL), theme::t_hi());
    y += theme::H_S + theme::abstand::L;

    if let Schutz::Ausgeloest { grund } = &status.schutz {
        let galley = p.layout(grund.clone(), theme::schrift(theme::FS_TEXT), theme::t(), innen.width());
        let h = galley.size().y;
        p.galley(pos2(innen.left(), y), galley, theme::t());
        y += h + theme::abstand::M;
        let knopf = Rect::from_min_size(pos2(innen.left(), y), vec2(innen.width().min(148.0), theme::H_M));
        let resp = ui.interact(knopf, zid.with("frei"), Sense::click());
        let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, theme::Zustand::von(&resp));
        p.rect_filled(knopf, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
        p.text(knopf.center(), Align2::CENTER_CENTER, "Ausgang freigeben", theme::schrift_medium(theme::FS_TEXT), fg);
        if resp.clicked() {
            engine.befehl(Befehl::SchutzZuruecksetzen);
        }
        y += theme::H_M + theme::abstand::L;
    }

    let zeile = |y: f32| Rect::from_min_size(pos2(innen.left(), y), vec2(innen.width(), theme::H_XS));
    let grenze = if status.abtastrate > 0 { status.schutz_grenze_db } else { osynth_engine::SCHUTZ_GRENZE_STANDARD_DB };
    kv(&p, zeile(y), "Grenze", &format!("{} dBFS", widgets::db_zahl(grenze)));
    y += theme::H_XS + theme::abstand::M;
    kv(&p, zeile(y), "Reaktion", "< 1 ms");
    y += theme::H_XS + theme::abstand::M;
    kv(&p, zeile(y), "Ausgelöst", &format!("{} ×", status.schutz_ausloesungen));
    y += theme::H_XS + theme::abstand::M;

    // Kopfhörer-Modus: einheitlicher Kippschalter wie in Einstellungen, Bibliothek und Drummer
    let z = zeile(y);
    p.text(z.left_center(), Align2::LEFT_CENTER, "Kopfhörer-Modus", theme::schrift(theme::FS_TEXT), theme::t_2());
    let schalter = Rect::from_min_size(pos2(z.right() - 30.0, z.center().y - 8.0), vec2(30.0, 16.0));
    let r = ui
        .interact(schalter.expand2(vec2(theme::abstand::XS, theme::abstand::XXS)), zid.with("kh"), Sense::click())
        .on_hover_text(format!("Fester Lautstärkedeckel am Ausgang; der Ausgangsschutz bleibt bei {} dBFS", widgets::db_zahl(grenze)));
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, kh.an, "Kopfhörer-Modus"));
    widgets::kippschalter_zeichnen(&p, schalter, theme::Zustand::von(&r).an(kh.an));
    let mut neu = kh;
    if r.clicked() {
        neu.an = !kh.an;
    }
    y += theme::H_XS + theme::abstand::M;

    // Deckel: ziehen (Umschalt fein), Mausrad, Doppelklick = −12 dB (feste Pillenbreite gegen Wackeln)
    let z = zeile(y);
    let gedimmt = !kh.an;
    p.text(z.left_center(), Align2::LEFT_CENTER, "Lautstärkedeckel", theme::schrift(theme::FS_TEXT), if gedimmt { theme::t_3() } else { theme::t_2() });
    let dtext = format!("{} dB", widgets::db_zahl(kh.deckel_db));
    let max_b = widgets::textbreite(ui, "−40,0 dB", theme::schrift_medium(theme::FS_TEXT));
    let feld_r = Rect::from_min_size(pos2(z.right() - max_b - theme::abstand::L, z.center().y - theme::H_S / 2.0), vec2(max_b + theme::abstand::L, theme::H_S));
    let r = ui
        .interact(feld_r, zid.with("deckel"), Sense::click_and_drag())
        .on_hover_text("Ziehen oder Mausrad ändert den Deckel, Doppelklick: −12 dB");
    let mut dz = theme::Zustand::von(&r).aus(gedimmt);
    dz.gedrueckt = dz.gedrueckt || r.dragged();
    if !gedimmt && (dz.hover || dz.gedrueckt) {
        let (bg, _) = theme::knopf_farben(theme::Knopf::Still, dz);
        if let Some(bg) = bg {
            p.rect_filled(feld_r, theme::ecke_m(), bg);
        }
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    p.text(pos2(z.right() - theme::abstand::XS, z.center().y), Align2::RIGHT_CENTER, dtext, theme::schrift_medium(theme::FS_TEXT), if gedimmt { theme::t_3() } else if dz.hover || dz.gedrueckt { theme::t_hi() } else { theme::t() });
    let fein = ui.input(|i| i.modifiers.shift);
    if r.dragged() {
        // 0,5 dB je 4 px, fein je 20 px; Zwischenwert merken, damit kleine Bewegungen zählen
        let rid = zid.with("deckel-roh");
        let mut roh: f64 = ui.ctx().data(|d| d.get_temp(rid)).unwrap_or(kh.deckel_db);
        if r.drag_started() {
            roh = kh.deckel_db;
        }
        let d = r.drag_delta();
        roh += ((d.x - d.y) as f64) * if fein { 0.025 } else { 0.125 };
        roh = roh.clamp(KOPFHOERER_DECKEL_MIN_DB, KOPFHOERER_DECKEL_MAX_DB);
        ui.ctx().data_mut(|dd| dd.insert_temp(rid, roh));
        neu.deckel_db = deckel_begrenzen(roh);
    }
    let rad = widgets::mausrad(ui, &r);
    if rad != 0.0 {
        neu.deckel_db = deckel_begrenzen(kh.deckel_db + rad.signum() as f64 * 0.5);
    }
    if r.double_clicked() {
        neu.deckel_db = KOPFHOERER_DECKEL_STANDARD_DB;
    }
    if neu != kh {
        kh = neu;
        kopfhoerer_setzen(ui.ctx(), engine, kh);
    }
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
    fn kopfhoerer_deckel() {
        assert_eq!(Kopfhoerer::default(), Kopfhoerer { an: true, deckel_db: -12.0 });
        assert_eq!(deckel_begrenzen(-12.3), -12.5);
        assert_eq!(deckel_begrenzen(3.0), 0.0);
        assert_eq!(deckel_begrenzen(-80.0), -40.0);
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
