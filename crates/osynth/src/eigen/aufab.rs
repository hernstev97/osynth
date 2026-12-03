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
/// Breite im Geräte-Bereich (OSY-118: vollständig direkt bedienbar, kein eigenes Fenster nötig)
pub const KURZ_BREITE: f32 = 660.0;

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

/// Balken eines Bands im tiefschwarzen OLED-Korridor (H Signal-Orange, M Ocker, T Kobalt):
/// Skala mit den beiden Schwellen, Pegel als Marke, Pegeländerung als Balken vom Pegel weg.
fn balken_zeichnen(ui: &mut Ui, feld: Rect, id: Id, b: usize, stand: BandStand) {
    let ppp = ui.pixels_per_point();
    let feld = kurve::auf_pixel(feld, ppp);
    let resp = ui.interact(feld, id, Sense::hover());
    let aenderung = klein::db_mit_vorzeichen(stand.gain_db as f64);
    let beschriftung = format!("Band {}: {aenderung}", AUFAB_BAND_NAMEN[b]);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Meter, true, &beschriftung));
    let p = ui.painter().clone();
    p.rect_filled(feld, theme::ecke_s(), theme::oled());
    let pc = kurve::beschnitten(ui, feld);
    let x_von = |db: f32| feld.left() + ((db - SKALA_VON_DB) / -SKALA_VON_DB).clamp(0.0, 1.0) * feld.width();
    let fest = &BAENDER[b];
    // Korridor zwischen Aufwärts- und Abwärtsschwelle (OSYNTH A-Linie)
    let band_col = match b {
        2 => theme::akzent(),
        1 => theme::yellow(),
        _ => theme::blau(),
    };
    let (x_auf, x_ab) = (x_von(fest.schwelle_auf_db as f32), x_von(fest.schwelle_ab_db as f32));
    pc.rect_filled(Rect::from_x_y_ranges(x_auf..=x_ab, feld.y_range()), 0.0, theme::deckend(band_col, 0.12));
    for x in [x_auf, x_ab] {
        widgets::linie_v(&pc, x, feld.top(), feld.bottom(), theme::deckend(band_col, 0.55));
    }
    if stand.laeuft && stand.pegel_db > SKALA_VON_DB {
        let x_pegel = x_von(stand.pegel_db);
        let x_ziel = x_von(stand.pegel_db + stand.gain_db);
        let (links, rechts) = if x_ziel >= x_pegel { (x_pegel, x_ziel) } else { (x_ziel, x_pegel) };
        if rechts - links >= 1.0 {
            let farbe = if stand.gain_db >= 0.0 { band_col } else { theme::eis() };
            let streifen = feld.shrink2(vec2(0.0, (feld.height() * 0.24).floor()));
            pc.rect_filled(Rect::from_x_y_ranges(links..=rechts, streifen.y_range()), 0.0, theme::deckend(farbe, 0.88));
        }
        pc.line_segment([pos2(theme::snap(x_pegel, ppp), feld.top()), pos2(theme::snap(x_pegel, ppp), feld.bottom())], theme::strich_stark(ppp, theme::OLED_TEXT));
    }
    crate::malen::rahmen(&p, feld, theme::RADIUS_S, theme::oled_bezel());
}

/// Großes Fenster des Dreiband-Kompressors.
pub fn fenster(ui: &mut Ui, e: &mut AufAbEinstellung, u: &Umfeld) {
    inhalt(ui, ui.max_rect(), e, u, theme::abstand::XL, "osynth-aufab");
}

fn inhalt(ui: &mut Ui, gesamt: Rect, e: &mut AufAbEinstellung, u: &Umfeld, pad: f32, salz: &str) {
    let p = ui.painter().clone();
    let id = Id::unique((salz, u.plugin_id));
    let inhalt = gesamt.shrink(pad);
    if inhalt.width() < 240.0 || inhalt.height() < 130.0 {
        return;
    }

    // links: Tiefe, Zeit, Eingang, Ausgang untereinander
    let zeit_text = format!("{} %", theme::zahl(e.zeit * 100.0, 0));
    let eingang_text = klein::db_mit_vorzeichen(e.eingang_db);
    let ausgang_text = klein::db_mit_vorzeichen(e.ausgang_db);
    let global: [(u32, &str, &str, f64, Option<&str>, bool, egui::Color32); 4] = [
        (aufab_param::TIEFE, "Tiefe", "Tiefe", e.tiefe, None, false, theme::akzent()),
        (aufab_param::ZEIT, "Zeit", "Zeit", e.zeit, Some(&zeit_text), true, theme::knob_value()),
        (aufab_param::EINGANG, "Eingang", "Eingang", e.eingang_db, Some(&eingang_text), true, theme::knob_value()),
        (aufab_param::AUSGANG, "Ausgang", "Ausgang", e.ausgang_db, Some(&ausgang_text), true, theme::knob_value()),
    ];
    let global_b = if inhalt.width() < 680.0 { 104.0 } else { GLOBAL_B };
    let schritt = ((inhalt.height() - REGLER_H) / 3.0).max(REGLER_H + theme::abstand::XXS);
    for (i, (param_id, name, hilfe, modell, ersatz, zweipolig, farbe)) in global.into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(inhalt.left(), inhalt.top() + i as f32 * schritt), vec2(global_b, REGLER_H));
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
    let trenner_ab = if inhalt.width() < 680.0 { theme::abstand::M } else { theme::abstand::L };
    let x_trenner = inhalt.left() + global_b + trenner_ab;
    bedien::trenner(ui, x_trenner, inhalt.top(), inhalt.bottom());

    // rechts: optional 5×7-Dot-Matrix-Statuszeile (Tiefe/Zeit) + 3 Bandzeilen (Höhen oben)
    let dm_h = if inhalt.height() >= 196.0 { 22.0 } else { 0.0 };
    let dm_gap = if dm_h > 0.0 { theme::abstand::S } else { 0.0 };
    if dm_h > 0.0 {
        let dm_r = Rect::from_min_size(pos2(x_trenner + trenner_ab, inhalt.top()), vec2((inhalt.right() - (x_trenner + trenner_ab)).max(80.0), dm_h));
        let t_txt = format!("TIEFE {:.0}%", e.tiefe * 100.0);
        let z_txt = format!("ZEIT {:.0}%", e.zeit * 100.0);
        let out_txt = format!("OUT {:+.1}dB", e.ausgang_db);
        crate::dotmatrix::leiste(
            &p,
            ui.ctx(),
            dm_r,
            1.7,
            &[("OTT", crate::dotmatrix::LedFarbe::Orange), (&t_txt, crate::dotmatrix::LedFarbe::Weiss)],
            &[(&z_txt, crate::dotmatrix::LedFarbe::Gedimmt), (&out_txt, crate::dotmatrix::LedFarbe::Weiss)],
        );
    }
    let baender = Rect::from_min_max(pos2(x_trenner + trenner_ab, inhalt.top() + dm_h + dm_gap), inhalt.max);
    let zeile_h = baender.height() / AUFAB_BAENDER as f32;
    let band_regler_b = if inhalt.width() < 680.0 { 96.0 } else { BAND_REGLER_B };
    let regler_b = 3.0 * band_regler_b + 2.0 * theme::abstand::S;
    let name_b = if inhalt.width() < 680.0 { 46.0 } else { 52.0 };
    let zahl_b = if inhalt.width() < 680.0 { 54.0 } else { 64.0 };
    for (reihe, b) in (0..AUFAB_BAENDER).rev().enumerate() {
        let zeile = Rect::from_min_size(pos2(baender.left(), baender.top() + reihe as f32 * zeile_h), vec2(baender.width(), zeile_h));
        if reihe > 0 {
            widgets::linie_h(&p, zeile.left(), zeile.right(), zeile.top(), theme::hair());
        }
        let cy = zeile.center().y;
        p.text(pos2(zeile.left(), cy), Align2::LEFT_CENTER, AUFAB_BAND_NAMEN[b], theme::schrift_semibold(theme::FS_TEXT), if u.umgangen { theme::t_3() } else { theme::t() });
        // rechts neben dem Balken die Pegeländerung als Zahl
        let balken = Rect::from_min_max(pos2(zeile.left() + name_b, cy - theme::H_S / 2.0), pos2((zeile.right() - regler_b - theme::abstand::M - zahl_b).max(zeile.left() + name_b + 36.0), cy + theme::H_S / 2.0));
        let stand = band_lesen(u, b);
        balken_zeichnen(ui, balken, id.with(("balken", b)), b, stand);
        if stand.laeuft && stand.gain_db.abs() > 0.05 {
            let farbe = if stand.gain_db >= 0.0 { theme::akzent() } else { theme::eis() };
            p.text(pos2(balken.right() + zahl_b - theme::abstand::S, cy), Align2::RIGHT_CENTER, klein::db_mit_vorzeichen(stand.gain_db as f64), theme::schrift_medium(theme::FS_NEBEN), farbe);
        }
        let band = *e.band(b);
        let pegel_text = klein::db_mit_vorzeichen(band.pegel_db);
        let regler: [(u32, &str, f64, Option<&str>, bool, egui::Color32); 3] = [
            (aufab_param::AUF, "Aufwärts", band.auf, None, false, theme::akzent()),
            (aufab_param::AB, "Abwärts", band.ab, None, false, theme::eis()),
            (aufab_param::PEGEL, "Pegel", band.pegel_db, Some(&pegel_text), true, theme::knob_value()),
        ];
        for (i, (k, name, modell, ersatz, zweipolig, farbe)) in regler.into_iter().enumerate() {
            let param_id = aufab_param::band(b, k);
            let hilfe = aufab_param::name(param_id).unwrap_or_default();
            let r = Rect::from_min_size(pos2(zeile.right() - regler_b + i as f32 * (band_regler_b + theme::abstand::S), cy - REGLER_H / 2.0), vec2(band_regler_b, REGLER_H));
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

/// Vollständig bedienbare Form im Geräte-Bereich (OSY-118).
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut AufAbEinstellung, u: &Umfeld) {
    inhalt(ui, rect, e, u, 0.0, "osynth-aufab-kurz");
}
