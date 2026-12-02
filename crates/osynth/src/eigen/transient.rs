//! Oberfläche des Transient-Shapers (OSY-109), flach im Designsystem von OSYNTH.
//!
//! Großes Fenster: oben der laufende Verlauf (Spitzen am Ausgang, darüber die Pegeländerung
//! über die Zeit: Anhebung nach oben, Absenkung nach unten), darunter die vier Regler Anschlag,
//! Ausklang, Ausgang und Mix und die stärkste Anhebung und Absenkung der letzten Zeit.
//! Kurzfassung in der Geräte-Kette: Anschlag, Ausklang und ein kleiner Verlauf.
use super::bedien::{self, REGLER_H, ReglerDaten};
use super::klein::{self, Punkt};
use super::{Umfeld, kurve};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Id, Rect, Sense, Ui, pos2, vec2};
use osynth_modell::{TRANSIENT_SUSTAIN_MAX_DB, TransientEinstellung, transient_param};

/// Grundgröße des Fensters (ohne Fensterkopf)
pub const GRUNDGROESSE: egui::Vec2 = vec2(540.0, 270.0);
/// Mindestgröße (ohne Fensterkopf)
pub const MINDESTGROESSE: egui::Vec2 = vec2(460.0, 220.0);
/// Breite der Kurzfassung in der Geräte-Kette
pub const KURZ_BREITE: f32 = 224.0;

/// So viele Sekunden zeigt der Verlauf
const DAUER_S: f32 = 4.0;
/// Unterer Rand der Spitzen im Verlauf in dBFS (oben 0)
const UNTEN_DB: f32 = -48.0;
/// Die Pegeländerung reicht im Verlauf von −24 bis +24 dB
const GAIN_BEREICH_DB: f32 = TRANSIENT_SUSTAIN_MAX_DB as f32;

/// Stärkste Anhebung und Absenkung der letzten Zeit (fallen langsam zurück).
#[derive(Clone, Copy, Default)]
struct Stand {
    auf_db: f32,
    ab_db: f32,
}

fn stand_lesen(ctx: &egui::Context, u: &Umfeld) -> Stand {
    let id = Id::unique(("osynth-transient-stand", u.plugin_id));
    let mut s: Stand = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    let dt = ctx.input(|i| i.stable_dt).min(0.1);
    s.auf_db = (s.auf_db - 12.0 * dt).max(0.0);
    s.ab_db = (s.ab_db + 12.0 * dt).min(0.0);
    if let Some(g) = u.geteilt {
        let az = &g.anzeige.transient;
        s.auf_db = s.auf_db.max(az.gain_max_db.tauschen(0.0));
        s.ab_db = s.ab_db.min(az.gain_min_db.tauschen(0.0));
    }
    ctx.data_mut(|d| d.insert_temp(id, s));
    s
}

/// Verlauf: Spitzen am Ausgang als Fläche von unten, die Pegeländerung um die Mittellinie.
fn verlauf_zeichnen(ui: &mut Ui, feld: Rect, id: Id, punkte: &[Punkt], u: &Umfeld, beschriften: bool) {
    let ppp = ui.pixels_per_point();
    let feld = kurve::auf_pixel(feld, ppp);
    let resp = ui.interact(feld, id, Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Transient-Shaper Verlauf"));
    let p = ui.painter().clone();
    p.rect_filled(feld, theme::ecke_m(), theme::WELL);
    let pc = kurve::beschnitten(ui, feld);
    let mitte = theme::snap(feld.center().y, ppp);
    let y_pegel = |db: f32| feld.top() + (-db / -UNTEN_DB).clamp(0.0, 1.0) * feld.height();
    let y_gain = |db: f32| mitte - (db / GAIN_BEREICH_DB).clamp(-1.0, 1.0) * feld.height() * 0.5;
    if beschriften {
        for db in [12.0f32, -12.0] {
            widgets::linie_h(&pc, feld.left(), feld.right(), y_gain(db), theme::GRID);
            let text = format!("{}{} dB", if db > 0.0 { "+" } else { "" }, theme::zahl(db as f64, 0));
            pc.text(pos2(feld.left() + theme::abstand::XS, y_gain(db) - theme::abstand::XXS), Align2::LEFT_BOTTOM, text, theme::schrift(theme::FS_MIKRO), theme::T_2);
        }
    }
    if punkte.len() > 1 {
        let aus = klein::kurve_aus(feld, punkte, |q| y_pegel(klein::db_von(q.1)));
        kurve::flaeche(&pc, &aus, feld.bottom(), theme::deckend(if u.umgangen { theme::T_AUS } else { theme::LIMITER_EIN }, 0.45));
        if !u.umgangen {
            // Anhebung und Absenkung getrennt: jede in ihrer Farbe von der Mittellinie aus
            let auf = klein::kurve_aus(feld, punkte, |q| y_gain(q.2.max(0.0)));
            let ab = klein::kurve_aus(feld, punkte, |q| y_gain(q.2.min(0.0)));
            kurve::flaeche(&pc, &auf, mitte, theme::deckend(theme::AKZENT, 0.30));
            kurve::flaeche(&pc, &ab, mitte, theme::deckend(theme::EIS, 0.30));
            kurve::linie_abseits(&pc, &auf, mitte, 0.5, theme::linie_stark(ppp), theme::AKZENT);
            kurve::linie_abseits(&pc, &ab, mitte, 0.5, theme::linie_stark(ppp), theme::EIS);
        }
    }
    pc.line_segment([pos2(feld.left(), mitte), pos2(feld.right(), mitte)], theme::strich(ppp, theme::HAIR));
}

/// Großes Fenster des Transient-Shapers.
pub fn fenster(ui: &mut Ui, e: &mut TransientEinstellung, u: &Umfeld) {
    let gesamt = ui.max_rect();
    let id = Id::unique(("osynth-transient", u.plugin_id));
    let ctx = ui.ctx().clone();
    let stand = stand_lesen(&ctx, u);
    let punkte = klein::verlauf_lesen(u.geteilt.map(|g| &g.anzeige.transient.verlauf), DAUER_S);

    let pad = theme::abstand::XL;
    let inhalt = gesamt.shrink(pad);
    let unten_h = REGLER_H + theme::abstand::L + theme::H_S;
    let verlauf = Rect::from_min_max(inhalt.min, pos2(inhalt.right(), (inhalt.bottom() - unten_h - theme::abstand::L).max(inhalt.top() + 40.0)));
    verlauf_zeichnen(ui, verlauf, id.with("verlauf"), &punkte, u, true);

    // Regler: Anschlag, Ausklang, Ausgang, Mix
    let y0 = verlauf.bottom() + theme::abstand::L;
    let spalte = (inhalt.width() - 3.0 * theme::abstand::M) / 4.0;
    let platz = |i: usize| Rect::from_min_size(pos2(inhalt.left() + i as f32 * (spalte + theme::abstand::M), y0), vec2(spalte, REGLER_H));
    let attack_text = klein::prozent_mit_vorzeichen(e.attack);
    let sustain_text = klein::prozent_mit_vorzeichen(e.sustain);
    let ausgang_text = klein::db_mit_vorzeichen(e.ausgang_db);
    let regler: [(u32, &str, &str, f64, Option<&str>, bool, egui::Color32); 4] = [
        (transient_param::ATTACK, "Anschlag", "Anschlag", e.attack, Some(&attack_text), true, theme::AKZENT),
        (transient_param::SUSTAIN, "Ausklang", "Ausklang", e.sustain, Some(&sustain_text), true, theme::AKZENT),
        (transient_param::AUSGANG, "Ausgang", "Ausgang", e.ausgang_db, Some(&ausgang_text), true, theme::KNOB_VALUE),
        (transient_param::MIX, "Mix", "Mix", e.mix, None, false, theme::KNOB_VALUE),
    ];
    for (i, (param_id, name, hilfe, modell, ersatz, zweipolig, farbe)) in regler.into_iter().enumerate() {
        let a = bedien::regler(
            ui,
            platz(i),
            id.with(("regler", param_id)),
            &ReglerDaten { plugin_id: u.plugin_id, param_id, name, hilfe, bereich: transient_param::bereich(param_id).unwrap(), modell, farbe, zweipolig, gedimmt: u.umgangen, ersatz },
        );
        if let Some(v) = a.neu {
            match param_id {
                transient_param::ATTACK => e.attack = v,
                transient_param::SUSTAIN => e.sustain = v,
                transient_param::AUSGANG => e.ausgang_db = v,
                _ => e.mix = v,
            }
        }
    }

    // Messwerte: stärkste Anhebung und Absenkung, Latenz
    let y1 = y0 + REGLER_H + theme::abstand::L;
    let zeile = Rect::from_min_max(pos2(inhalt.left(), y1), pos2(inhalt.right(), y1 + theme::H_S));
    let auf = if stand.auf_db > 0.05 && !u.umgangen { klein::db_mit_vorzeichen(stand.auf_db as f64) } else { "0,0 dB".to_string() };
    let ab = if stand.ab_db < -0.05 && !u.umgangen { klein::db_mit_vorzeichen(stand.ab_db as f64) } else { "0,0 dB".to_string() };
    let cy = zeile.center().y;
    let sr = klein::abtastrate(u);
    let latenz = klein::latenz_text(osynth_geraete::transient::latenz_samples(sr), sr);
    let x_lat = klein::wert_rechts(ui, pos2(zeile.right(), cy), "", &latenz, theme::T_3);
    let x_ab = klein::wert_rechts(ui, pos2(x_lat - theme::abstand::XL, cy), "Absenkung", &ab, if stand.ab_db < -0.05 && !u.umgangen { theme::EIS } else { theme::T_2 });
    let x_auf = klein::wert_rechts(ui, pos2(x_ab - theme::abstand::XL, cy), "Anhebung", &auf, if stand.auf_db > 0.05 && !u.umgangen { theme::AKZENT } else { theme::T_2 });
    for (name, wert, von, bis) in [("Anhebung", &auf, x_auf, x_ab - theme::abstand::XL), ("Absenkung", &ab, x_ab, x_lat - theme::abstand::XL)] {
        let beschriftung = format!("{name}: {wert}");
        ui.interact(Rect::from_min_max(pos2(von.max(zeile.left()), zeile.top()), pos2(bis.max(von + 1.0), zeile.bottom())), id.with(("wert", name)), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &beschriftung));
    }
    if klein::verlauf_bewegt(&punkte) {
        ctx.request_repaint();
    }
}

/// Kurzfassung in der Geräte-Kette.
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut TransientEinstellung, u: &Umfeld) {
    let p = ui.painter().clone();
    let r = rect.shrink2(vec2(theme::abstand::M, theme::abstand::S));
    if r.height() < 36.0 {
        return;
    }
    let farbe = if u.umgangen { theme::T_3 } else { theme::T_HI };
    let zeile = |i: usize| Rect::from_min_size(pos2(r.left(), r.top() + i as f32 * 18.0), vec2(r.width(), 14.0));
    klein::wertzeile(&p, zeile(0), "Anschlag", &klein::prozent_mit_vorzeichen(e.attack), farbe);
    klein::wertzeile(&p, zeile(1), "Ausklang", &klein::prozent_mit_vorzeichen(e.sustain), farbe);
    let feld = Rect::from_min_max(pos2(r.left(), zeile(1).bottom() + theme::abstand::M), r.max);
    if feld.height() >= 16.0 {
        let punkte = klein::verlauf_lesen(u.geteilt.map(|g| &g.anzeige.transient.verlauf), DAUER_S);
        verlauf_zeichnen(ui, feld, Id::unique(("osynth-transient-kurz", u.plugin_id)), &punkte, u, false);
        if klein::verlauf_bewegt(&punkte) {
            ui.ctx().request_repaint();
        }
    }
}
