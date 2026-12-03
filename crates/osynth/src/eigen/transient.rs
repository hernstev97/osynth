//! Oberfläche des Transient-Shapers (OSY-109) als farbiges 1:1-Analog-Hardware-Modul (Petrolblau).
//!
//! Beide Ansichten (`fenster` und `kurz`) nutzen dieselbe prozedurale Petrolblau-/Stahlblau-
//! Frontplatte aus [`crate::analog_rack`] (0 Live-Blur, 0 Hz Idle-Repaints): 4 verchromte
//! Eckschrauben, warm glühbirnen-hinterleuchtetes bipolares Glas-Analog-Impuls-VU neben dem
//! dunklen OLED-Verlauf, vier geriffelte schwarze Bakelit-Potis mit Silber-Inlay (Anschlag,
//! Ausklang, Ausgang, Mix), zentrales glühendes rotes Glas-Juwel-Pilot-Lämpchen und dunkles
//! Typenschild-Band unten.
use super::klein::{self, Punkt};
use super::{Umfeld, kurve};
use crate::analog_rack::{self, LampeArt, PlattenStil, PotiArt, PotiOpt, VuModus};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Id, Rect, Sense, Ui, pos2, vec2};
use osynth_modell::{TRANSIENT_SUSTAIN_MAX_DB, TransientEinstellung, transient_param};

/// Grundgröße des Fensters (ohne Fensterkopf)
pub const GRUNDGROESSE: egui::Vec2 = vec2(540.0, 270.0);
/// Mindestgröße (ohne Fensterkopf)
pub const MINDESTGROESSE: egui::Vec2 = vec2(460.0, 220.0);
/// Breite im Geräte-Bereich (OSY-118: vollständig direkt bedienbar, kein eigenes Fenster nötig)
pub const KURZ_BREITE: f32 = 436.0;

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

/// Verlauf im eingelassenen dunklen OLED-Glas: Spitzen am Ausgang + Pegeländerung um die Mitte.
fn verlauf_zeichnen(ui: &mut Ui, feld: Rect, id: Id, punkte: &[Punkt], u: &Umfeld, beschriften: bool) {
    let ppp = ui.pixels_per_point();
    let feld = kurve::auf_pixel(feld, ppp);
    let resp = ui.interact(feld, id, Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Transient-Shaper Verlauf"));
    let p = ui.painter().clone();
    analog_rack::glas_feld(&p, feld);
    let pc = kurve::beschnitten(ui, feld.shrink(theme::linie(ppp)));
    let mitte = theme::snap(feld.center().y, ppp);
    let y_pegel = |db: f32| feld.top() + (-db / -UNTEN_DB).clamp(0.0, 1.0) * feld.height();
    let y_gain = |db: f32| mitte - (db / GAIN_BEREICH_DB).clamp(-1.0, 1.0) * feld.height() * 0.5;
    if beschriften {
        for db in [12.0f32, -12.0] {
            widgets::linie_h(&pc, feld.left(), feld.right(), y_gain(db), theme::DM_OFF);
            let text = format!("{}{} dB", if db > 0.0 { "+" } else { "" }, theme::zahl(db as f64, 0));
            pc.text(pos2(feld.left() + theme::abstand::XS, y_gain(db) - theme::abstand::XXS), Align2::LEFT_BOTTOM, text, theme::schrift(theme::FS_MIKRO), theme::DM_WHITE.gamma_multiply(0.55));
        }
    }
    if punkte.len() > 1 {
        let aus = klein::kurve_aus(feld, punkte, |q| y_pegel(klein::db_von(q.1)));
        kurve::flaeche(&pc, &aus, feld.bottom(), theme::deckend(if u.umgangen { theme::t_aus() } else { theme::DM_WHITE }, 0.22));
        if !u.umgangen {
            let auf = klein::kurve_aus(feld, punkte, |q| y_gain(q.2.max(0.0)));
            let ab = klein::kurve_aus(feld, punkte, |q| y_gain(q.2.min(0.0)));
            kurve::flaeche(&pc, &auf, mitte, theme::deckend(theme::SIGNAL_ORANGE, 0.30));
            kurve::flaeche(&pc, &ab, mitte, theme::deckend(theme::eis(), 0.30));
            kurve::linie_abseits(&pc, &auf, mitte, 0.5, theme::linie_stark(ppp), theme::SIGNAL_ORANGE);
            kurve::linie_abseits(&pc, &ab, mitte, 0.5, theme::linie_stark(ppp), theme::eis());
        }
    }
    pc.line_segment([pos2(feld.left(), mitte), pos2(feld.right(), mitte)], theme::strich(ppp, theme::DM_WHITE.gamma_multiply(0.28)));
}

/// Großes Fenster des Transient-Shapers.
pub fn fenster(ui: &mut Ui, e: &mut TransientEinstellung, u: &Umfeld) {
    inhalt(ui, ui.max_rect(), e, u, "osynth-transient");
}

fn inhalt(ui: &mut Ui, gesamt: Rect, e: &mut TransientEinstellung, u: &Umfeld, salz: &str) {
    let id = Id::unique((salz, u.plugin_id));
    let ctx = ui.ctx().clone();
    let stand = stand_lesen(&ctx, u);
    let punkte = klein::verlauf_lesen(u.geteilt.map(|g| &g.anzeige.transient.verlauf), DAUER_S);
    let stil = PlattenStil::PETROLBLAU;

    // 1. Farbige 1:1-Petrolblau-Frontplatte + 4 verchromte Eckschrauben
    let p_bg = ui.painter().clone();
    analog_rack::frontplatte(&p_bg, &ctx, gesamt, &stil);
    let schild_h = 22.0;
    let schild = Rect::from_min_max(pos2(gesamt.left(), gesamt.bottom() - schild_h), gesamt.max);
    analog_rack::typenschild_band(&p_bg, schild, &stil);
    let schrauben_r = Rect::from_min_max(gesamt.min, pos2(gesamt.right(), schild.top()));
    analog_rack::schrauben_ecken(&p_bg, &ctx, schrauben_r, theme::abstand::M + 2.0, 4.0);

    let innen = schrauben_r.shrink2(vec2(theme::abstand::XL, theme::abstand::M));
    if innen.width() < 160.0 || innen.height() < 100.0 {
        return;
    }
    let eng = innen.height() < 190.0;
    let gap = if eng { theme::abstand::S } else { theme::abstand::M };

    // 2. Oberes Instrumenten-Deck: Bipolares Glas-Analog-VU links + dunkler OLED-Verlauf rechts
    let poti_h = if eng { 76.0 } else { 88.0 };
    let oben_bot = (innen.bottom() - poti_h - gap).max(innen.top() + 56.0);
    let oben = Rect::from_min_max(innen.min, pos2(innen.right(), oben_bot));
    let vu_b = (oben.width() * 0.45).clamp(136.0, 224.0);
    let vu_r = Rect::from_min_max(oben.min, pos2(oben.left() + vu_b, oben.bottom()));
    let verlauf_r = Rect::from_min_max(pos2(vu_r.right() + theme::abstand::S, oben.top()), oben.max);

    let impuls_db = if u.umgangen {
        0.0
    } else if stand.auf_db.abs() >= stand.ab_db.abs() {
        stand.auf_db
    } else {
        stand.ab_db
    };
    let nadel_norm = (0.5 + impuls_db / 24.0).clamp(0.04, 0.96);
    let badge = if impuls_db.abs() >= 0.05 {
        format!("IMPULS {}", klein::db_mit_vorzeichen(impuls_db as f64))
    } else {
        "IMPULS dB".to_string()
    };
    analog_rack::analog_vu(&p_bg, &ctx, vu_r, VuModus::Bipolar, nadel_norm, &badge, false);
    verlauf_zeichnen(ui, verlauf_r, id.with("verlauf"), &punkte, u, verlauf_r.height() >= 64.0);

    // 3. Vier geriffelte schwarze Bakelit-Potis + zentrales glühendes rotes Glas-Juwel-Pilot-Licht
    let y_poti = oben.bottom() + gap;
    let juwel_platz = 26.0;
    let spalte = (innen.width() - 3.0 * theme::abstand::S - juwel_platz) / 4.0;
    let poti_r = if eng { 16.5 } else { 20.5 };
    let regler: [(u32, &str, &str, f64, bool); 4] = [
        (transient_param::ATTACK, "Anschlag", "ANSCHLAG", e.attack, true),
        (transient_param::SUSTAIN, "Ausklang", "AUSKLANG", e.sustain, true),
        (transient_param::AUSGANG, "Ausgang", "AUSGANG", e.ausgang_db, true),
        (transient_param::MIX, "Mix", "MIX", e.mix, false),
    ];
    let mut x_cursor = innen.left();
    let mut juwel_mitte = pos2(innen.center().x, y_poti + poti_r + theme::abstand::M);
    for (i, (param_id, name, aufdruck, modell, zweipolig)) in regler.into_iter().enumerate() {
        if i == 1 {
            juwel_mitte = pos2(x_cursor + juwel_platz * 0.5, y_poti + poti_r + theme::abstand::L);
            x_cursor += juwel_platz;
        }
        let zelle = Rect::from_min_size(pos2(x_cursor, y_poti), vec2(spalte, poti_h));
        x_cursor += spalte + theme::abstand::S;
        let bereich = transient_param::bereich(param_id).unwrap();
        let gezeigt = super::zeigen(&ctx, u.plugin_id, param_id, bereich.normiert(modell));
        let mut wert_norm = gezeigt;
        let info_wert = bereich.wert(gezeigt);
        let mitte = pos2(zelle.center().x, zelle.top() + poti_r + theme::abstand::M);
        let hit = Rect::from_center_size(mitte, vec2(poti_r * 2.4, poti_r * 2.4));
        let mut opt = PotiOpt::neu(&stil);
        opt.zweipolig = zweipolig;
        opt.gedimmt = u.umgangen;
        opt.striche = 11;
        let resp = analog_rack::hardware_poti(
            ui,
            hit,
            mitte,
            poti_r,
            id.with(("regler", param_id)),
            name,
            info_wert,
            &mut wert_norm,
            bereich.normiert(bereich.standard),
            PotiArt::BakelitGeriffelt,
            &opt,
        );
        if (wert_norm - gezeigt).abs() > 1e-12 {
            let v = bereich.wert(wert_norm);
            match param_id {
                transient_param::ATTACK => e.attack = v,
                transient_param::SUSTAIN => e.sustain = v,
                transient_param::AUSGANG => e.ausgang_db = v,
                _ => e.mix = v,
            }
            super::bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, wert_norm);
        } else if resp.dragged() || resp.drag_stopped() {
            super::bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, gezeigt);
        }
        let angezeigter_wert = bereich.wert(wert_norm);
        let wert_txt = match param_id {
            transient_param::ATTACK | transient_param::SUSTAIN => klein::prozent_mit_vorzeichen(angezeigter_wert),
            transient_param::AUSGANG => klein::db_mit_vorzeichen(angezeigter_wert),
            _ => bereich.text(angezeigter_wert),
        };
        let p = ui.painter();
        let lbl_y = mitte.y + poti_r + theme::abstand::S + 1.0;
        analog_rack::siebdruck(p, pos2(zelle.center().x, lbl_y), Align2::CENTER_CENTER, aufdruck, true, &stil, u.umgangen);
        let kapsel = Rect::from_center_size(pos2(zelle.center().x, lbl_y + theme::abstand::L + 1.0), vec2((spalte - theme::abstand::XS).min(74.0), 14.0));
        analog_rack::wert_kapsel(p, kapsel, &wert_txt, None, &stil);
    }
    // Glühendes rotes Glas-Juwel-Pilot-Licht zwischen Anschlag & Ausklang
    analog_rack::pilot_lampe(ui.painter(), &ctx, juwel_mitte, if eng { 6.5 } else { 7.5 }, LampeArt::JuwelRot, !u.umgangen);

    // 4. Dunkles Typenschild-Band unten: OSY-109 + Live-Messwerte (Anhebung / Absenkung / Latenz)
    let auf = if stand.auf_db > 0.05 && !u.umgangen { klein::db_mit_vorzeichen(stand.auf_db as f64) } else { "0,0 dB".to_string() };
    let ab = if stand.ab_db < -0.05 && !u.umgangen { klein::db_mit_vorzeichen(stand.ab_db as f64) } else { "0,0 dB".to_string() };
    let cy = schild.center().y;
    let sr = klein::abtastrate(u);
    let latenz = klein::latenz_text(osynth_geraete::transient::latenz_samples(sr), sr);
    let titel = if schild.width() < 460.0 { "OSY-109 · TRANSIENT" } else { "OSY-109 · TRANSIENT-SHAPER" };
    ui.painter().text(pos2(schild.left() + theme::abstand::L, cy), Align2::LEFT_CENTER, titel, theme::schrift_bold(theme::FS_MIKRO), stil.schild_fg);

    let wert_luecke = theme::abstand::M;
    let schild_wert_rechts = |ui: &Ui, rechts: egui::Pos2, name: &str, wert: &str, farbe: egui::Color32| -> f32 {
        let p = ui.painter();
        let wb = widgets::textbreite(ui, wert, theme::schrift_medium(theme::FS_KLEIN));
        p.text(rechts, Align2::RIGHT_CENTER, wert, theme::schrift_medium(theme::FS_KLEIN), farbe);
        if name.is_empty() {
            return rechts.x - wb;
        }
        let x = rechts.x - wb - theme::abstand::XS;
        p.text(pos2(x, rechts.y), Align2::RIGHT_CENTER, name, theme::schrift(theme::FS_MIKRO), theme::DM_WHITE.gamma_multiply(0.58));
        x - widgets::textbreite(ui, name, theme::schrift(theme::FS_MIKRO))
    };
    let x_lat = schild_wert_rechts(ui, pos2(schild.right() - theme::abstand::L, cy), "", &latenz, theme::DM_WHITE.gamma_multiply(0.55));
    let x_ab = schild_wert_rechts(ui, pos2(x_lat - wert_luecke, cy), "Ab", &ab, if stand.ab_db < -0.05 && !u.umgangen { theme::eis() } else { theme::DM_WHITE.gamma_multiply(0.88) });
    let x_auf = schild_wert_rechts(ui, pos2(x_ab - wert_luecke, cy), "Auf", &auf, if stand.auf_db > 0.05 && !u.umgangen { theme::SIGNAL_ORANGE } else { theme::DM_WHITE.gamma_multiply(0.88) });
    for (name, wert, von, bis) in [("Anhebung", &auf, x_auf, x_ab - wert_luecke), ("Absenkung", &ab, x_ab, x_lat - wert_luecke)] {
        let beschriftung = format!("{name}: {wert}");
        ui.interact(Rect::from_min_max(pos2(von.max(schild.left()), schild.top()), pos2(bis.max(von + 1.0), schild.bottom())), id.with(("wert", name)), Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &beschriftung));
    }
    if klein::verlauf_bewegt(&punkte) {
        ctx.request_repaint();
    }
}

/// Vollständig bedienbare Form im Geräte-Bereich (OSY-118).
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut TransientEinstellung, u: &Umfeld) {
    inhalt(ui, rect, e, u, "osynth-transient-kurz");
}
