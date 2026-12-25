//! Oberfläche des Clippers (OSY-108) als farbiges 1:1-Analog-Hardware-Modul (Rostrot / Kupfer-Oxid).
//!
//! Sowohl im großen Fenster als auch in der Geräte-Kette läuft dieselbe prozedurale
//! Rostrot-Frontplatte aus [`crate::analog_rack`] (0 Live-Blur, 0 Hz Idle-Repaints):
//! 4 schwarze Rack-Langlöcher, eingelassene 12-Segment-Clip-LED-Leiste, OLED-Verlauf &
//! -Kennlinie, vier massive schwarze Bakelit-Potis (Eingang, Decke, Weichheit, Ausgang),
//! Chickenhead-Überabtastungsschalter, verchromter Kippschalter („Pegel angleichen“) und
//! glühendes Opal-Weiß-Pilot-Lämpchen.
use super::klein::{self, Punkt};
use super::{Umfeld, kurve};
use crate::analog_rack::{self, LampeArt, PlattenStil, PotiArt, PotiOpt};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Id, Pos2, Rect, Sense, Ui, pos2, vec2};
use osynth_modell::{ClipEinstellung, ClipUeberabtastung, clip_param};

/// Grundgröße des Fensters (ohne Fensterkopf)
pub const GRUNDGROESSE: egui::Vec2 = vec2(600.0, 304.0);
/// Mindestgröße (ohne Fensterkopf)
pub const MINDESTGROESSE: egui::Vec2 = vec2(520.0, 250.0);
/// Breite im Geräte-Bereich (OSY-118: vollständig direkt bedienbar, kein eigenes Fenster nötig)
pub const KURZ_BREITE: f32 = 468.0;

/// So viele Sekunden zeigt der Verlauf
const DAUER_S: f32 = 4.0;
/// Oberer und unterer Rand des Verlaufs in dBFS
const OBEN_DB: f32 = 12.0;
const UNTEN_DB: f32 = -36.0;
/// Die Kennlinie zeigt Eingang und Ausgang von −24 bis +12 dB bezogen auf die Decke
const KENN_VON_DB: f32 = -24.0;
const KENN_BIS_DB: f32 = 12.0;

/// Was das Fenster zwischen den Bildern hält: Messwerte, die langsam zurückfallen.
#[derive(Clone, Copy, Default)]
struct Stand {
    /// größter abgeschnittener Pegel der letzten Zeit, dB
    abgeschnitten_db: f32,
    /// wahre Spitze am Ausgang, dBTP (hält den höchsten Wert, fällt langsam)
    tp_db: Option<f32>,
}

fn stand_lesen(ctx: &egui::Context, u: &Umfeld) -> Stand {
    let id = Id::unique(("osynth-clipper-stand", u.plugin_id));
    let mut s: Stand = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    let dt = ctx.input(|i| i.stable_dt).min(0.1);
    s.abgeschnitten_db = (s.abgeschnitten_db - 12.0 * dt).max(0.0);
    if let Some(tp) = &mut s.tp_db {
        *tp -= 12.0 * dt;
    }
    if let Some(g) = u.geteilt {
        let az = &g.anzeige.clipper;
        s.abgeschnitten_db = s.abgeschnitten_db.max(az.abgeschnitten_max_db.tauschen(0.0));
        let tp = az.tp_db.tauschen(-200.0);
        if tp > -150.0 {
            s.tp_db = Some(s.tp_db.map_or(tp, |alt| alt.max(tp)));
        }
    }
    if s.tp_db.is_some_and(|tp| tp < -90.0) {
        s.tp_db = None;
    }
    ctx.data_mut(|d| d.insert_temp(id, s));
    s
}

fn form_text(weichheit: f64) -> String {
    if weichheit < 0.005 { "Hart".to_string() } else { format!("Weich {} %", theme::zahl(weichheit * 100.0, 0)) }
}

/// Verlauf im eingelassenen dunklen Oszilloskop-Glas: Spitzen am Eingang (rot, was abgeschnitten
/// wird), Ausgang warmweiß davor, Decke in Signal-Orange.
fn verlauf_zeichnen(ui: &mut Ui, feld: Rect, id: Id, punkte: &[Punkt], decke_db: f32, u: &Umfeld, beschriften: bool) {
    let ppp = ui.pixels_per_point();
    let feld = kurve::auf_pixel(feld, ppp);
    let resp = ui.interact(feld, id, Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Clipper Verlauf"));
    let p = ui.painter().clone();
    analog_rack::glas_feld(&p, feld);
    let pc = kurve::beschnitten(ui, feld.shrink(theme::linie(ppp)));
    let y_von = |db: f32| feld.top() + ((OBEN_DB - db) / (OBEN_DB - UNTEN_DB)).clamp(0.0, 1.0) * feld.height();
    for db in [0.0f32, -12.0, -24.0] {
        widgets::linie_h(&pc, feld.left(), feld.right(), y_von(db), theme::DM_OFF);
    }
    if punkte.len() > 1 {
        let ein = klein::kurve_aus(feld, punkte, |q| y_von(klein::db_von(q.0)));
        let aus = klein::kurve_aus(feld, punkte, |q| y_von(klein::db_von(q.1)));
        if !u.umgangen {
            kurve::flaeche(&pc, &ein, feld.bottom(), theme::deckend(theme::DM_RED, 0.85));
        }
        kurve::flaeche(&pc, &aus, feld.bottom(), theme::deckend(if u.umgangen { theme::t_aus() } else { theme::DM_WHITE }, 0.20));
        kurve::linie(&pc, &aus, theme::linie(ppp), if u.umgangen { theme::t_3() } else { theme::DM_WHITE });
    }
    if beschriften {
        for db in [0.0f32, -12.0, -24.0] {
            pc.text(pos2(feld.left() + theme::abstand::XS, y_von(db) - theme::abstand::XXS), Align2::LEFT_BOTTOM, theme::zahl(db as f64, 0), theme::schrift(theme::FS_MIKRO), theme::DM_WHITE.gamma_multiply(0.55));
        }
    }
    let y_decke = theme::snap(y_von(decke_db), ppp);
    pc.line_segment([pos2(feld.left(), y_decke), pos2(feld.right(), y_decke)], theme::strich(ppp, if u.umgangen { theme::t_3() } else { theme::SIGNAL_ORANGE }));
}

/// Kennlinie im eingelassenen dunklen Glas: Ausgang über Eingang bezogen auf die Decke.
fn kennlinie_zeichnen(ui: &mut Ui, feld: Rect, id: Id, e: &ClipEinstellung, letzte: Option<f32>, u: &Umfeld, latenz: &str) {
    let ppp = ui.pixels_per_point();
    let feld = kurve::auf_pixel(feld, ppp);
    let resp = ui.interact(feld, id, Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, format!("Clipper Kennlinie: {}", form_text(e.weichheit))));
    let p = ui.painter().clone();
    analog_rack::glas_feld(&p, feld);
    let pc = kurve::beschnitten(ui, feld.shrink(theme::linie(ppp)));
    let spanne = KENN_BIS_DB - KENN_VON_DB;
    let x_von = |db: f32| feld.left() + ((db - KENN_VON_DB) / spanne).clamp(0.0, 1.0) * feld.width();
    let y_von = |db: f32| feld.bottom() - ((db - KENN_VON_DB) / spanne).clamp(0.0, 1.0) * feld.height();
    widgets::linie_h(&pc, feld.left(), feld.right(), y_von(0.0), theme::DM_OFF);
    widgets::linie_v(&pc, x_von(0.0), feld.top(), feld.bottom(), theme::DM_OFF);
    pc.line_segment([pos2(x_von(KENN_VON_DB), y_von(KENN_VON_DB)), pos2(x_von(KENN_BIS_DB), y_von(KENN_BIS_DB))], theme::strich(ppp, theme::DM_WHITE.gamma_multiply(0.22)));
    let kurve_db = |ein_db: f32| 20.0 * (osynth_modell::clip_kennlinie(10f64.powf(ein_db as f64 / 20.0), e.weichheit).max(1.0e-6)).log10() as f32;
    let schritte = (feld.width() / 2.0).max(8.0) as usize;
    let linie: Vec<Pos2> = (0..=schritte)
        .map(|i| {
            let ein = KENN_VON_DB + spanne * i as f32 / schritte as f32;
            pos2(x_von(ein), y_von(kurve_db(ein)))
        })
        .collect();
    kurve::linie(&pc, &linie, theme::linie_stark(ppp), if u.umgangen { theme::t_3() } else { theme::SIGNAL_ORANGE });
    if let Some(ein) = letzte.filter(|v| *v > KENN_VON_DB && !u.umgangen) {
        let ein = ein.min(KENN_BIS_DB);
        pc.circle_filled(pos2(x_von(ein), y_von(kurve_db(ein))), theme::RADIUS_M, theme::DM_WHITE);
    }
    pc.text(pos2(feld.left() + theme::abstand::S, feld.top() + theme::abstand::XS), Align2::LEFT_TOP, form_text(e.weichheit), theme::schrift_medium(theme::FS_MIKRO), theme::DM_WHITE.gamma_multiply(0.85));
    if feld.height() >= 60.0 {
        pc.text(pos2(feld.right() - theme::abstand::S, feld.bottom() - theme::abstand::XS), Align2::RIGHT_BOTTOM, latenz, theme::schrift(theme::FS_MIKRO), theme::DM_WHITE.gamma_multiply(0.52));
    }
}

/// Großes Fenster des Clippers.
pub fn fenster(ui: &mut Ui, e: &mut ClipEinstellung, u: &Umfeld) {
    inhalt(ui, ui.max_rect(), e, u, "osynth-clipper");
}

fn inhalt(ui: &mut Ui, gesamt: Rect, e: &mut ClipEinstellung, u: &Umfeld, salz: &str) {
    let id = Id::unique((salz, u.plugin_id));
    let ctx = ui.ctx().clone();
    let stand = stand_lesen(&ctx, u);
    let punkte = klein::verlauf_lesen(u.geteilt.map(|g| &g.anzeige.clipper.verlauf), DAUER_S);
    let stil = PlattenStil::ROSTROT;

    // 1. Farbige 1:1-Rostrot-Frontplatte (Kupfer-Oxid) + 4 Rack-Langlöcher
    let p_bg = ui.painter().clone();
    analog_rack::frontplatte(&p_bg, &ctx, gesamt, &stil);
    analog_rack::langloecher_ecken(&p_bg, gesamt, theme::abstand::L, theme::abstand::M);

    let innen = gesamt.shrink2(vec2(theme::abstand::XL, theme::abstand::M));
    if innen.width() < 160.0 || innen.height() < 120.0 {
        return;
    }
    let eng = innen.height() < 230.0;
    let gap = if eng { theme::abstand::XS } else { theme::abstand::S };

    // 2. Obere 12-Segment-Clip-LED-Leiste
    let led_h = if eng { 13.0 } else { 15.0 };
    let led_y = innen.top() + theme::abstand::XXS;
    analog_rack::siebdruck(&p_bg, pos2(innen.left() + theme::abstand::M, led_y + led_h * 0.5), Align2::LEFT_CENTER, "CLIP", false, &stil, u.umgangen);
    let led_r = Rect::from_min_max(pos2(innen.left() + 42.0, led_y), pos2(innen.right() - theme::abstand::M, led_y + led_h));
    analog_rack::clip_led_zeile(&p_bg, led_r, (stand.abgeschnitten_db / 12.0).clamp(0.0, 1.0), u.umgangen);

    // Höhenaufteilung: unterste Hardware-Zeile + mittlere 4 Bakelit-Potis + verbleibende Glas-Anzeige
    let unten_h = if eng { 52.0 } else { 60.0 };
    let poti_h = if eng { 74.0 } else { 86.0 };
    let anzeige_top = led_r.bottom() + gap;
    let anzeige_bot = (innen.bottom() - unten_h - gap - poti_h - gap).max(anzeige_top + 42.0);
    let anzeige = Rect::from_min_max(pos2(innen.left(), anzeige_top), pos2(innen.right(), anzeige_bot));

    let max_b = (anzeige.width() * 0.30).max(0.0);
    let kenn_b = (anzeige.height() * 1.15).clamp(64.0f32.min(max_b), max_b);
    let kenn = Rect::from_min_max(pos2(anzeige.right() - kenn_b, anzeige.top()), anzeige.max);
    let verlauf = Rect::from_min_max(anzeige.min, pos2(kenn.left() - theme::abstand::S, anzeige.bottom()));

    let decke_gezeigt = super::zeigen(&ctx, u.plugin_id, clip_param::DECKE, clip_param::bereich(clip_param::DECKE).unwrap().normiert(e.decke_db));
    let decke_db = clip_param::bereich(clip_param::DECKE).unwrap().wert(decke_gezeigt) as f32;
    verlauf_zeichnen(ui, verlauf, id.with("verlauf"), &punkte, decke_db, u, verlauf.height() >= 64.0);
    let letzte = punkte.last().map(|q| klein::db_von(q.0) - decke_db);
    let sr = klein::abtastrate(u);
    let latenz = klein::latenz_text(osynth_geraete::clipper::latenz_samples(e, sr), sr);
    kennlinie_zeichnen(ui, kenn, id.with("kennlinie"), e, letzte, u, &latenz);

    // 3. Vier massive schwarze Bakelit-Potis (EINGANG, DECKE, WEICHHEIT, AUSGANG)
    let y_poti = anzeige.bottom() + gap;
    let spalte = (innen.width() - 3.0 * theme::abstand::S) / 4.0;
    let poti_r = if eng { 16.5 } else { 20.5 };
    let regler: [(u32, &str, &str, f64, bool); 4] = [
        (clip_param::EINGANG, "Eingang", "EINGANG", e.eingang_db, true),
        (clip_param::DECKE, "Decke", "DECKE", e.decke_db, false),
        (clip_param::WEICHHEIT, "Weichheit", "WEICH", e.weichheit, false),
        (clip_param::AUSGANG, "Ausgang", "AUSGANG", e.ausgang_db, true),
    ];
    for (i, (param_id, name, aufdruck, modell, zweipolig)) in regler.into_iter().enumerate() {
        let zelle = Rect::from_min_size(pos2(innen.left() + i as f32 * (spalte + theme::abstand::S), y_poti), vec2(spalte, poti_h));
        let bereich = clip_param::bereich(param_id).unwrap();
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
            PotiArt::BakelitMassiv,
            &opt,
        );
        if (wert_norm - gezeigt).abs() > 1e-12 {
            let v = bereich.wert(wert_norm);
            match param_id {
                clip_param::EINGANG => e.eingang_db = v,
                clip_param::DECKE => e.decke_db = v,
                clip_param::WEICHHEIT => e.weichheit = v,
                _ => e.ausgang_db = v,
            }
            super::bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, wert_norm);
        } else if resp.dragged() || resp.drag_stopped() {
            super::bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, gezeigt);
        }
        let angezeigter_wert = bereich.wert(wert_norm);
        let wert_txt = match param_id {
            clip_param::EINGANG | clip_param::AUSGANG => klein::db_mit_vorzeichen(angezeigter_wert),
            clip_param::WEICHHEIT => form_text(angezeigter_wert),
            _ => bereich.text(angezeigter_wert),
        };
        let p = ui.painter();
        let lbl_y = mitte.y + poti_r + theme::abstand::S + 1.0;
        analog_rack::siebdruck(p, pos2(zelle.center().x, lbl_y), Align2::CENTER_CENTER, aufdruck, true, &stil, u.umgangen);
        let kapsel = Rect::from_center_size(pos2(zelle.center().x, lbl_y + theme::abstand::L + 1.0), vec2((spalte - theme::abstand::S).min(78.0), 14.0));
        analog_rack::wert_kapsel(p, kapsel, &wert_txt, if param_id == clip_param::DECKE && !u.umgangen { Some(theme::SIGNAL_ORANGE) } else { None }, &stil);
    }

    // 4. Untere Hardware-Leiste: Chickenhead (Überabt.), Chrom-Kippschalter (Angleichen), Messwerte & Opal-Pilot-Licht
    let y_unten = y_poti + poti_h + gap;
    let unten = Rect::from_min_max(pos2(innen.left(), y_unten), pos2(innen.right(), (y_unten + unten_h).min(innen.bottom())));
    let cy = unten.center().y;

    // 4a. Gerasterter 6-Stufen-Chickenhead-Drehschalter für Überabtastung (AUS · 2× · 4× · 8× · 16× · 32×)
    let namen: Vec<String> = ClipUeberabtastung::NAMEN.iter().map(|n| if *n == "Aus" { "Überabt. aus".to_string() } else { format!("Überabt. {n}") }).collect();
    let namen_ref: Vec<&str> = namen.iter().map(String::as_str).collect();
    let kurz_stufen: [&str; 6] = ["AUS", "2×", "4×", "8×", "16×", "32×"];
    let ch_r = if eng { 10.5 } else { 12.0 };
    let ch_c = pos2(unten.left() + 46.0, cy - 1.5);
    if let Some(i) = analog_rack::chickenhead_auswahl(
        ui,
        ch_c,
        ch_r,
        id.with("ueberabtastung"),
        "Überabtastung",
        &kurz_stufen,
        &namen_ref,
        e.ueberabtastung as usize,
        ClipUeberabtastung::X4 as usize,
        &stil,
        false,
    ) {
        e.ueberabtastung = ClipUeberabtastung::aus_index(i);
    }
    analog_rack::siebdruck(ui.painter(), pos2(ch_c.x, unten.bottom()), Align2::CENTER_BOTTOM, "ÜBERABT.", false, &stil, u.umgangen);

    // 4b. Verchromter Kippschalter „Pegel angleichen“ mit Automation-Naht
    let kipp_c = pos2(ch_c.x + 66.0, cy);
    let ang_gezeigt = super::zeigen(&ctx, u.plugin_id, clip_param::ANGLEICHEN, if e.angleichen { 1.0 } else { 0.0 });
    let ang_an = ang_gezeigt >= 0.5;
    let kipp_resp = analog_rack::kippschalter(
        ui,
        kipp_c,
        id.with("angleichen"),
        ang_an,
        "ANGL.",
        "AUS",
        stil.tinte_sub,
        "Pegel angleichen: nimmt die Eingangsverstärkung am Ausgang wieder weg",
    );
    if kipp_resp.clicked() {
        let neu = !ang_an;
        e.angleichen = neu;
        super::bedient(&ctx, &kipp_resp, u.plugin_id, clip_param::ANGLEICHEN, ang_gezeigt, if neu { 1.0 } else { 0.0 });
    }

    // 4c. Glühendes Opal-Weiß-Pilot-Lämpchen unten rechts
    let lampe_c = pos2(unten.right() - 16.0, cy);
    analog_rack::pilot_lampe(ui.painter(), &ctx, lampe_c, if eng { 6.5 } else { 7.5 }, LampeArt::OpalWeiss, !u.umgangen);

    // 4d. Messwerte + Typenaufdruck zwischen Kippschalter und Pilot-Lämpchen
    let ab = if stand.abgeschnitten_db > 0.05 && !u.umgangen { format!("−{} dB", theme::zahl(stand.abgeschnitten_db as f64, 1)) } else { "0,0 dB".to_string() };
    let tp = match stand.tp_db.filter(|_| !u.umgangen) {
        Some(v) => format!("{} dBTP", theme::zahl(v as f64, 1)),
        None => "–".to_string(),
    };
    let rechts_limit = lampe_c.x - 18.0;
    let kapsel_h = 16.0;
    let tp_b = 74.0;
    let ab_b = 72.0;
    let tp_r = Rect::from_min_size(pos2(rechts_limit - tp_b, cy - 1.0), vec2(tp_b, kapsel_h));
    let ab_r = Rect::from_min_size(pos2(tp_r.left() - theme::abstand::S - ab_b, cy - 1.0), vec2(ab_b, kapsel_h));
    {
        let p = ui.painter();
        analog_rack::siebdruck(p, pos2(ab_r.center().x, ab_r.top() - 7.0), Align2::CENTER_CENTER, "ABGESCHN.", false, &stil, u.umgangen);
        analog_rack::siebdruck(p, pos2(tp_r.center().x, tp_r.top() - 7.0), Align2::CENTER_CENTER, "SPITZE", false, &stil, u.umgangen);
        analog_rack::wert_kapsel(p, ab_r, &ab, if stand.abgeschnitten_db > 0.05 && !u.umgangen { Some(theme::DM_RED) } else { None }, &stil);
        analog_rack::wert_kapsel(p, tp_r, &tp, if stand.tp_db.is_some_and(|v| v > 0.0) && !u.umgangen { Some(theme::SIGNAL_OCHRE) } else { None }, &stil);

        // Eigenständiger OSYNTH Hardware-Typenaufdruck links neben den Messwerten, wenn Platz ist
        let schild_l = kipp_c.x + 28.0;
        let schild_r = ab_r.left() - theme::abstand::M;
        if schild_r - schild_l >= 88.0 {
            analog_rack::siebdruck(p, pos2(schild_l, cy - 5.0), Align2::LEFT_CENTER, "OSY-108 · CLIPPER", true, &stil, false);
            analog_rack::siebdruck(p, pos2(schild_l, cy + 7.0), Align2::LEFT_CENTER, "KUPFER-OXID · ADAA1", false, &stil, false);
        }
    }
    for (name, wert, r) in [("Spitze", &tp, tp_r), ("Abgeschnitten", &ab, ab_r)] {
        let beschriftung = format!("{name}: {wert}");
        ui.interact(r, id.with(("wert", name)), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &beschriftung));
    }

    if klein::verlauf_bewegt(&punkte) {
        ctx.request_repaint();
    }
}

/// Vollständig bedienbare Form im Geräte-Bereich (OSY-118).
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut ClipEinstellung, u: &Umfeld) {
    inhalt(ui, rect, e, u, "osynth-clipper-kurz");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_als_text() {
        assert_eq!(form_text(0.0), "Hart");
        assert_eq!(form_text(0.4), "Weich 40 %");
        assert_eq!(form_text(1.0), "Weich 100 %");
    }
}
