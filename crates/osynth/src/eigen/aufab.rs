//! Oberfläche des Dreiband-Kompressors auf- und abwärts (OSY-110), flach im Designsystem von
//! OSYNTH.
//!
//! Großes Fenster: links die vier Regler für alles (Tiefe, Zeit, Eingang, Ausgang), rechts je
//! Band eine Zeile: der Pegel im Band auf einer Skala mit den beiden festen Schwellen, die
//! Pegeländerung als Balken vom Pegel weg (Anhebung nach rechts, Absenkung nach links), und die
//! drei Regler Aufwärts, Abwärts und Pegel. Höhen stehen oben, Tiefen unten.
//! Kurzfassung in der Geräte-Kette: Tiefe, Zeit und je Band der kleine Balken.
use super::bedien::{self, REGLER_H, ReglerDaten};
use super::klein;
use super::{Umfeld, kurve};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Id, Rect, Sense, Ui, pos2, vec2};
use osynth_geraete::aufab::BAENDER;
use osynth_modell::{AUFAB_BAENDER, AUFAB_BAND_NAMEN, AufAbEinstellung, aufab_param};

/// Grundgröße des Fensters (ohne Fensterkopf)
pub const GRUNDGROESSE: egui::Vec2 = vec2(800.0, 222.0);
/// Mindestgröße (ohne Fensterkopf)
pub const MINDESTGROESSE: egui::Vec2 = vec2(720.0, 210.0);
/// Breite der Kurzfassung in der Geräte-Kette
pub const KURZ_BREITE: f32 = 224.0;

/// Die Skala der Bandzeile reicht von −72 bis 0 dBFS
const SKALA_VON_DB: f32 = -72.0;
/// Breite der Spalte mit den vier Reglern für alles
const GLOBAL_B: f32 = 116.0;
/// Breite eines Reglers in der Bandzeile
const BAND_REGLER_B: f32 = 112.0;

/// Pegel und Pegeländerung eines Bands, wie die Anzeige sie zeigt.
#[derive(Clone, Copy, Default)]
struct BandStand {
    pegel_db: f32,
    gain_db: f32,
    laeuft: bool,
}

fn band_lesen(u: &Umfeld, b: usize) -> BandStand {
    match u.geteilt {
        Some(g) if !u.umgangen => {
            let a = &g.anzeige.aufab.band[b];
            BandStand { pegel_db: a.pegel_db.lesen(), gain_db: a.gain_db.lesen(), laeuft: true }
        }
        _ => BandStand { pegel_db: -200.0, gain_db: 0.0, laeuft: false },
    }
}

/// Balken eines Bands: Skala mit den beiden Schwellen, Pegel als Marke, Pegeländerung als
/// Balken vom Pegel weg.
fn balken_zeichnen(ui: &mut Ui, feld: Rect, id: Id, b: usize, stand: BandStand) {
    let ppp = ui.pixels_per_point();
    let feld = kurve::auf_pixel(feld, ppp);
    let resp = ui.interact(feld, id, Sense::hover());
    let aenderung = klein::db_mit_vorzeichen(stand.gain_db as f64);
    let beschriftung = format!("Band {}: {aenderung}", AUFAB_BAND_NAMEN[b]);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Meter, true, &beschriftung));
    let p = ui.painter().clone();
    p.rect_filled(feld, theme::ecke_s(), theme::WELL);
    let pc = kurve::beschnitten(ui, feld);
    let x_von = |db: f32| feld.left() + ((db - SKALA_VON_DB) / -SKALA_VON_DB).clamp(0.0, 1.0) * feld.width();
    let fest = &BAENDER[b];
    // zwischen den Schwellen wird nichts geregelt: dieser Bereich ist etwas heller
    let (x_auf, x_ab) = (x_von(fest.schwelle_auf_db as f32), x_von(fest.schwelle_ab_db as f32));
    pc.rect_filled(Rect::from_x_y_ranges(x_auf..=x_ab, feld.y_range()), 0.0, theme::CTL_AUS);
    for x in [x_auf, x_ab] {
        widgets::linie_v(&pc, x, feld.top(), feld.bottom(), theme::T_3);
    }
    if stand.laeuft && stand.pegel_db > SKALA_VON_DB {
        let x_pegel = x_von(stand.pegel_db);
        let x_ziel = x_von(stand.pegel_db + stand.gain_db);
        let (links, rechts) = if x_ziel >= x_pegel { (x_pegel, x_ziel) } else { (x_ziel, x_pegel) };
        if rechts - links >= 1.0 {
            let farbe = if stand.gain_db >= 0.0 { theme::AKZENT } else { theme::EIS };
            let streifen = feld.shrink2(vec2(0.0, (feld.height() * 0.28).floor()));
            pc.rect_filled(Rect::from_x_y_ranges(links..=rechts, streifen.y_range()), 0.0, theme::deckend(farbe, 0.85));
        }
        pc.line_segment([pos2(theme::snap(x_pegel, ppp), feld.top()), pos2(theme::snap(x_pegel, ppp), feld.bottom())], theme::strich_stark(ppp, theme::T_HI));
    }
}

/// Großes Fenster des Dreiband-Kompressors.
pub fn fenster(ui: &mut Ui, e: &mut AufAbEinstellung, u: &Umfeld) {
    let gesamt = ui.max_rect();
    let p = ui.painter().clone();
    let id = Id::unique(("osynth-aufab", u.plugin_id));
    let pad = theme::abstand::XL;
    let inhalt = gesamt.shrink(pad);

    // links: Tiefe, Zeit, Eingang, Ausgang untereinander
    let zeit_text = format!("{} %", theme::zahl(e.zeit * 100.0, 0));
    let eingang_text = klein::db_mit_vorzeichen(e.eingang_db);
    let ausgang_text = klein::db_mit_vorzeichen(e.ausgang_db);
    let global: [(u32, &str, &str, f64, Option<&str>, bool, egui::Color32); 4] = [
        (aufab_param::TIEFE, "Tiefe", "Tiefe", e.tiefe, None, false, theme::AKZENT),
        (aufab_param::ZEIT, "Zeit", "Zeit", e.zeit, Some(&zeit_text), true, theme::KNOB_VALUE),
        (aufab_param::EINGANG, "Eingang", "Eingang", e.eingang_db, Some(&eingang_text), true, theme::KNOB_VALUE),
        (aufab_param::AUSGANG, "Ausgang", "Ausgang", e.ausgang_db, Some(&ausgang_text), true, theme::KNOB_VALUE),
    ];
    let schritt = ((inhalt.height() - REGLER_H) / 3.0).max(REGLER_H + theme::abstand::XS);
    for (i, (param_id, name, hilfe, modell, ersatz, zweipolig, farbe)) in global.into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(inhalt.left(), inhalt.top() + i as f32 * schritt), vec2(GLOBAL_B, REGLER_H));
        let a = bedien::regler(
            ui,
            r,
            id.with(("regler", param_id)),
            &ReglerDaten { plugin_id: u.plugin_id, param_id, name, hilfe, bereich: aufab_param::bereich(param_id).unwrap(), modell, farbe, zweipolig, gedimmt: u.umgangen, ersatz },
        );
        if let Some(v) = a.neu {
            match param_id {
                aufab_param::TIEFE => e.tiefe = v,
                aufab_param::ZEIT => e.zeit = v,
                aufab_param::EINGANG => e.eingang_db = v,
                _ => e.ausgang_db = v,
            }
        }
    }
    let x_trenner = inhalt.left() + GLOBAL_B + theme::abstand::L;
    bedien::trenner(ui, x_trenner, inhalt.top(), inhalt.bottom());

    // rechts: je Band eine Zeile, Höhen oben
    let baender = Rect::from_min_max(pos2(x_trenner + theme::abstand::L, inhalt.top()), inhalt.max);
    let zeile_h = baender.height() / AUFAB_BAENDER as f32;
    let regler_b = 3.0 * BAND_REGLER_B + 2.0 * theme::abstand::S;
    let name_b = 52.0;
    let zahl_b = 64.0;
    for (reihe, b) in (0..AUFAB_BAENDER).rev().enumerate() {
        let zeile = Rect::from_min_size(pos2(baender.left(), baender.top() + reihe as f32 * zeile_h), vec2(baender.width(), zeile_h));
        if reihe > 0 {
            widgets::linie_h(&p, zeile.left(), zeile.right(), zeile.top(), theme::HAIR);
        }
        let cy = zeile.center().y;
        p.text(pos2(zeile.left(), cy), Align2::LEFT_CENTER, AUFAB_BAND_NAMEN[b], theme::schrift_semibold(theme::FS_TEXT), if u.umgangen { theme::T_3 } else { theme::T });
        // rechts neben dem Balken die Pegeländerung als Zahl
        let balken = Rect::from_min_max(pos2(zeile.left() + name_b, cy - theme::H_S / 2.0), pos2((zeile.right() - regler_b - theme::abstand::L - zahl_b).max(zeile.left() + name_b + 40.0), cy + theme::H_S / 2.0));
        let stand = band_lesen(u, b);
        balken_zeichnen(ui, balken, id.with(("balken", b)), b, stand);
        if stand.laeuft && stand.gain_db.abs() > 0.05 {
            let farbe = if stand.gain_db >= 0.0 { theme::AKZENT } else { theme::EIS };
            p.text(pos2(balken.right() + zahl_b - theme::abstand::S, cy), Align2::RIGHT_CENTER, klein::db_mit_vorzeichen(stand.gain_db as f64), theme::schrift_medium(theme::FS_NEBEN), farbe);
        }
        let band = *e.band(b);
        let pegel_text = klein::db_mit_vorzeichen(band.pegel_db);
        let regler: [(u32, &str, f64, Option<&str>, bool, egui::Color32); 3] = [
            (aufab_param::AUF, "Aufwärts", band.auf, None, false, theme::AKZENT),
            (aufab_param::AB, "Abwärts", band.ab, None, false, theme::EIS),
            (aufab_param::PEGEL, "Pegel", band.pegel_db, Some(&pegel_text), true, theme::KNOB_VALUE),
        ];
        for (i, (k, name, modell, ersatz, zweipolig, farbe)) in regler.into_iter().enumerate() {
            let param_id = aufab_param::band(b, k);
            let hilfe = aufab_param::name(param_id).unwrap_or_default();
            let r = Rect::from_min_size(pos2(zeile.right() - regler_b + i as f32 * (BAND_REGLER_B + theme::abstand::S), cy - REGLER_H / 2.0), vec2(BAND_REGLER_B, REGLER_H));
            let a = bedien::regler(
                ui,
                r,
                id.with(("band", param_id)),
                &ReglerDaten { plugin_id: u.plugin_id, param_id, name, hilfe: &hilfe, bereich: aufab_param::bereich(param_id).unwrap(), modell, farbe, zweipolig, gedimmt: u.umgangen, ersatz },
            );
            if let Some(v) = a.neu {
                let ziel = e.band_mut(b);
                match k {
                    aufab_param::AUF => ziel.auf = v,
                    aufab_param::AB => ziel.ab = v,
                    _ => ziel.pegel_db = v,
                }
            }
        }
    }
    if (0..AUFAB_BAENDER).any(|b| band_lesen(u, b).pegel_db > SKALA_VON_DB) {
        ui.ctx().request_repaint();
    }
}

/// Kurzfassung in der Geräte-Kette.
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut AufAbEinstellung, u: &Umfeld) {
    let p = ui.painter().clone();
    let r = rect.shrink2(vec2(theme::abstand::M, theme::abstand::S));
    if r.height() < 36.0 {
        return;
    }
    let farbe = if u.umgangen { theme::T_3 } else { theme::T_HI };
    let zeile = |i: usize| Rect::from_min_size(pos2(r.left(), r.top() + i as f32 * 18.0), vec2(r.width(), 14.0));
    klein::wertzeile(&p, zeile(0), "Tiefe", &format!("{} %", theme::zahl(e.tiefe * 100.0, 0)), farbe);
    klein::wertzeile(&p, zeile(1), "Zeit", &format!("{} %", theme::zahl(e.zeit * 100.0, 0)), if u.umgangen { theme::T_3 } else { theme::T });
    let oben = zeile(1).bottom() + theme::abstand::M;
    let h = ((r.bottom() - oben - 2.0 * theme::abstand::XS) / AUFAB_BAENDER as f32).min(theme::H_XS);
    if h < 6.0 {
        return;
    }
    let mut bewegt = false;
    for (reihe, b) in (0..AUFAB_BAENDER).rev().enumerate() {
        let stand = band_lesen(u, b);
        bewegt |= stand.pegel_db > SKALA_VON_DB;
        let balken = Rect::from_min_size(pos2(r.left(), oben + reihe as f32 * (h + theme::abstand::XS)), vec2(r.width(), h));
        balken_zeichnen(ui, balken, Id::unique(("osynth-aufab-kurz", u.plugin_id, b)), b, stand);
    }
    if bewegt {
        ui.ctx().request_repaint();
    }
}
