//! Oberfläche des Clippers (OSY-108), flach im Designsystem von OSYNTH.
//!
//! Großes Fenster: oben der laufende Verlauf (Spitzen am Eingang, Decke als Linie, das
//! Abgeschnittene rot darüber) und rechts die Kennlinie; darunter die vier Regler Eingang,
//! Decke, Weichheit, Ausgang; unten Überabtastung, „Pegel angleichen“ und die Messwerte
//! (abgeschnittener Pegel, wahre Spitze am Ausgang, Latenz).
//! Kurzfassung in der Geräte-Kette: Decke, Eingang, Form und ein kleiner Verlauf.
//!
//! Den Aufbau hat das Vorbild (Verlauf, Kennlinie, wenige Regler), das Aussehen ist das von
//! OSYNTH (Stevens Entscheidung vom 2.12.).
use super::bedien::{self, FELD_H, REGLER_H, ReglerDaten};
use super::klein::{self, Punkt};
use super::{Umfeld, kurve};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Id, Pos2, Rect, Sense, Ui, pos2, vec2};
use osynth_modell::{ClipEinstellung, ClipUeberabtastung, clip_param};

/// Grundgröße des Fensters (ohne Fensterkopf)
pub const GRUNDGROESSE: egui::Vec2 = vec2(600.0, 304.0);
/// Mindestgröße (ohne Fensterkopf)
pub const MINDESTGROESSE: egui::Vec2 = vec2(520.0, 250.0);
/// Breite der Kurzfassung in der Geräte-Kette
pub const KURZ_BREITE: f32 = 224.0;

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
    // 12 dB je Sekunde zurück: Man sieht, wie viel zuletzt abgeschnitten wurde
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

/// Verlauf: Spitzen am Eingang (rot, wo sie über dem liegen, was die Kennlinie daraus macht),
/// davor die Spitzen nach der Kennlinie, die Decke als Linie.
fn verlauf_zeichnen(ui: &mut Ui, feld: Rect, id: Id, punkte: &[Punkt], decke_db: f32, u: &Umfeld, beschriften: bool) {
    let ppp = ui.pixels_per_point();
    let feld = kurve::auf_pixel(feld, ppp);
    let resp = ui.interact(feld, id, Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Clipper Verlauf"));
    let p = ui.painter().clone();
    p.rect_filled(feld, theme::ecke_m(), theme::WELL);
    let pc = kurve::beschnitten(ui, feld);
    let y_von = |db: f32| feld.top() + ((OBEN_DB - db) / (OBEN_DB - UNTEN_DB)).clamp(0.0, 1.0) * feld.height();
    for db in [0.0f32, -12.0, -24.0] {
        widgets::linie_h(&pc, feld.left(), feld.right(), y_von(db), theme::GRID);
    }
    if punkte.len() > 1 {
        let ein = klein::kurve_aus(feld, punkte, |q| y_von(klein::db_von(q.0)));
        let aus = klein::kurve_aus(feld, punkte, |q| y_von(klein::db_von(q.1)));
        // erst der Eingang in Rot, dann der Ausgang deckend davor: Rot bleibt nur, was fehlt
        if !u.umgangen {
            kurve::flaeche(&pc, &ein, feld.bottom(), theme::deckend(theme::RED, 0.85));
        }
        kurve::flaeche(&pc, &aus, feld.bottom(), if u.umgangen { theme::T_AUS } else { theme::SECTION });
        kurve::linie(&pc, &aus, theme::linie(ppp), if u.umgangen { theme::T_3 } else { theme::LIMITER_EIN });
    }
    if beschriften {
        for db in [0.0f32, -12.0, -24.0] {
            pc.text(pos2(feld.left() + theme::abstand::XS, y_von(db) - theme::abstand::XXS), Align2::LEFT_BOTTOM, theme::zahl(db as f64, 0), theme::schrift(theme::FS_MIKRO), theme::T_2);
        }
    }
    let y_decke = theme::snap(y_von(decke_db), ppp);
    pc.line_segment([pos2(feld.left(), y_decke), pos2(feld.right(), y_decke)], theme::strich(ppp, if u.umgangen { theme::T_3 } else { theme::AKZENT }));
}

/// Kennlinie: Ausgang über Eingang in dB bezogen auf die Decke, dazu ein Punkt für die letzte Spitze.
fn kennlinie_zeichnen(ui: &mut Ui, feld: Rect, id: Id, e: &ClipEinstellung, letzte: Option<f32>, u: &Umfeld, latenz: &str) {
    let ppp = ui.pixels_per_point();
    let feld = kurve::auf_pixel(feld, ppp);
    let resp = ui.interact(feld, id, Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, format!("Clipper Kennlinie: {}", form_text(e.weichheit))));
    let p = ui.painter().clone();
    p.rect_filled(feld, theme::ecke_m(), theme::WELL);
    let pc = kurve::beschnitten(ui, feld);
    let spanne = KENN_BIS_DB - KENN_VON_DB;
    let x_von = |db: f32| feld.left() + ((db - KENN_VON_DB) / spanne).clamp(0.0, 1.0) * feld.width();
    let y_von = |db: f32| feld.bottom() - ((db - KENN_VON_DB) / spanne).clamp(0.0, 1.0) * feld.height();
    // Decke (0 dB) in beiden Richtungen und die Gerade „unverändert“
    widgets::linie_h(&pc, feld.left(), feld.right(), y_von(0.0), theme::GRID);
    widgets::linie_v(&pc, x_von(0.0), feld.top(), feld.bottom(), theme::GRID);
    pc.line_segment([pos2(x_von(KENN_VON_DB), y_von(KENN_VON_DB)), pos2(x_von(KENN_BIS_DB), y_von(KENN_BIS_DB))], theme::strich(ppp, theme::HAIR));
    let kurve_db = |ein_db: f32| 20.0 * (osynth_modell::clip_kennlinie(10f64.powf(ein_db as f64 / 20.0), e.weichheit).max(1.0e-6)).log10() as f32;
    let schritte = (feld.width() / 2.0).max(8.0) as usize;
    let linie: Vec<Pos2> = (0..=schritte)
        .map(|i| {
            let ein = KENN_VON_DB + spanne * i as f32 / schritte as f32;
            pos2(x_von(ein), y_von(kurve_db(ein)))
        })
        .collect();
    kurve::linie(&pc, &linie, theme::linie_stark(ppp), if u.umgangen { theme::T_3 } else { theme::AKZENT });
    // letzte Spitze am Eingang als Punkt auf der Kurve
    if let Some(ein) = letzte.filter(|v| *v > KENN_VON_DB && !u.umgangen) {
        let ein = ein.min(KENN_BIS_DB);
        pc.circle_filled(pos2(x_von(ein), y_von(kurve_db(ein))), theme::RADIUS_M, theme::T_HI);
    }
    pc.text(pos2(feld.left() + theme::abstand::S, feld.top() + theme::abstand::S), Align2::LEFT_TOP, form_text(e.weichheit), theme::schrift(theme::FS_KLEIN), theme::T_2);
    pc.text(pos2(feld.right() - theme::abstand::S, feld.bottom() - theme::abstand::S), Align2::RIGHT_BOTTOM, latenz, theme::schrift(theme::FS_KLEIN), theme::T_3);
}

/// Großes Fenster des Clippers.
pub fn fenster(ui: &mut Ui, e: &mut ClipEinstellung, u: &Umfeld) {
    let gesamt = ui.max_rect();
    let id = Id::unique(("osynth-clipper", u.plugin_id));
    let ctx = ui.ctx().clone();
    let stand = stand_lesen(&ctx, u);
    let punkte = klein::verlauf_lesen(u.geteilt.map(|g| &g.anzeige.clipper.verlauf), DAUER_S);

    let pad = theme::abstand::XL;
    let inhalt = gesamt.shrink(pad);
    // unten: Regler und Schalter; darüber, was an Höhe bleibt, die beiden Anzeigen
    let unten_h = REGLER_H + theme::abstand::L + FELD_H;
    let anzeige = Rect::from_min_max(inhalt.min, pos2(inhalt.right(), (inhalt.bottom() - unten_h - theme::abstand::L).max(inhalt.top() + 40.0)));
    let kenn_b = anzeige.height().min(anzeige.width() * 0.3);
    let kenn = Rect::from_min_max(pos2(anzeige.right() - kenn_b, anzeige.top()), anzeige.max);
    let verlauf = Rect::from_min_max(anzeige.min, pos2(kenn.left() - theme::abstand::M, anzeige.bottom()));
    let decke_gezeigt = super::zeigen(&ctx, u.plugin_id, clip_param::DECKE, clip_param::bereich(clip_param::DECKE).unwrap().normiert(e.decke_db));
    let decke_db = clip_param::bereich(clip_param::DECKE).unwrap().wert(decke_gezeigt) as f32;
    verlauf_zeichnen(ui, verlauf, id.with("verlauf"), &punkte, decke_db, u, true);
    let letzte = punkte.last().map(|q| klein::db_von(q.0) - decke_db);
    let sr = klein::abtastrate(u);
    let latenz = klein::latenz_text(osynth_geraete::clipper::latenz_samples(e, sr), sr);
    kennlinie_zeichnen(ui, kenn, id.with("kennlinie"), e, letzte, u, &latenz);

    // Regler: Eingang, Decke, Weichheit, Ausgang
    let y0 = anzeige.bottom() + theme::abstand::L;
    let spalte = (inhalt.width() - 3.0 * theme::abstand::M) / 4.0;
    let platz = |i: usize| Rect::from_min_size(pos2(inhalt.left() + i as f32 * (spalte + theme::abstand::M), y0), vec2(spalte, REGLER_H));
    let eingang_text = klein::db_mit_vorzeichen(e.eingang_db);
    let ausgang_text = klein::db_mit_vorzeichen(e.ausgang_db);
    let form = form_text(e.weichheit);
    let regler: [(u32, &str, &str, f64, Option<&str>, bool); 4] = [
        (clip_param::EINGANG, "Eingang", "Eingang", e.eingang_db, Some(&eingang_text), true),
        (clip_param::DECKE, "Decke", "Decke", e.decke_db, None, false),
        (clip_param::WEICHHEIT, "Weichheit", "Weichheit", e.weichheit, Some(&form), false),
        (clip_param::AUSGANG, "Ausgang", "Ausgang", e.ausgang_db, Some(&ausgang_text), true),
    ];
    for (i, (param_id, name, hilfe, modell, ersatz, zweipolig)) in regler.into_iter().enumerate() {
        let a = bedien::regler(
            ui,
            platz(i),
            id.with(("regler", param_id)),
            &ReglerDaten {
                plugin_id: u.plugin_id,
                param_id,
                name,
                hilfe,
                bereich: clip_param::bereich(param_id).unwrap(),
                modell,
                farbe: if param_id == clip_param::DECKE { theme::AKZENT } else { theme::KNOB_VALUE },
                zweipolig,
                gedimmt: u.umgangen,
                ersatz,
            },
        );
        if let Some(v) = a.neu {
            match param_id {
                clip_param::EINGANG => e.eingang_db = v,
                clip_param::DECKE => e.decke_db = v,
                clip_param::WEICHHEIT => e.weichheit = v,
                _ => e.ausgang_db = v,
            }
        }
    }

    // unterste Zeile: Überabtastung, Pegel angleichen, Messwerte
    let y1 = y0 + REGLER_H + theme::abstand::L;
    let ue_r = Rect::from_min_size(pos2(inhalt.left(), y1), vec2(spalte.min(136.0), FELD_H));
    let namen: Vec<String> = ClipUeberabtastung::NAMEN.iter().map(|n| if *n == "Aus" { "Überabt. aus".to_string() } else { format!("Überabt. {n}") }).collect();
    let namen_ref: Vec<&str> = namen.iter().map(String::as_str).collect();
    if let Some(i) = bedien::auswahl(ui, ue_r, id.with("ueberabtastung"), "Überabtastung", &namen_ref, e.ueberabtastung as usize) {
        e.ueberabtastung = ClipUeberabtastung::aus_index(i);
    }
    let an_r = Rect::from_min_size(pos2(ue_r.right() + theme::abstand::M, y1), vec2(128.0, FELD_H));
    klein::auto_schalter(
        ui,
        an_r,
        id.with("angleichen"),
        "Pegel angleichen",
        "Pegel angleichen: nimmt die Eingangsverstärkung am Ausgang wieder weg",
        u,
        clip_param::ANGLEICHEN,
        &mut e.angleichen,
    );
    // Messwerte rechtsbündig: abgeschnittener Pegel und wahre Spitze am Ausgang
    let ab = if stand.abgeschnitten_db > 0.05 && !u.umgangen { format!("−{} dB", theme::zahl(stand.abgeschnitten_db as f64, 1)) } else { "0,0 dB".to_string() };
    let tp = match stand.tp_db.filter(|_| !u.umgangen) {
        Some(v) => format!("{} dBTP", theme::zahl(v as f64, 1)),
        None => "–".to_string(),
    };
    let cy = y1 + FELD_H / 2.0;
    let links_grenze = an_r.right() + theme::abstand::L;
    let x_tp = klein::wert_rechts(ui, pos2(inhalt.right(), cy), "Spitze", &tp, if stand.tp_db.is_some_and(|v| v > 0.0) && !u.umgangen { theme::AMBER } else { theme::T_2 });
    let x_ab = klein::wert_rechts(ui, pos2(x_tp - theme::abstand::XL, cy), "Abgeschnitten", &ab, if stand.abgeschnitten_db > 0.05 && !u.umgangen { theme::RED } else { theme::T_2 });
    for (name, wert, von, bis) in [("Spitze", &tp, x_tp, inhalt.right()), ("Abgeschnitten", &ab, x_ab.max(links_grenze), x_tp - theme::abstand::XL)] {
        let beschriftung = format!("{name}: {wert}");
        ui.interact(Rect::from_min_max(pos2(von, y1), pos2(bis.max(von + 1.0), y1 + FELD_H)), id.with(("wert", name)), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &beschriftung));
    }
    if klein::verlauf_bewegt(&punkte) {
        ctx.request_repaint();
    }
}

/// Kurzfassung in der Geräte-Kette.
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut ClipEinstellung, u: &Umfeld) {
    let p = ui.painter().clone();
    let r = rect.shrink2(vec2(theme::abstand::M, theme::abstand::S));
    if r.height() < 36.0 {
        return;
    }
    let farbe = if u.umgangen { theme::T_3 } else { theme::T_HI };
    let zeile = |i: usize| Rect::from_min_size(pos2(r.left(), r.top() + i as f32 * 18.0), vec2(r.width(), 14.0));
    klein::wertzeile(&p, zeile(0), "Decke", &theme::db(e.decke_db), farbe);
    klein::wertzeile(&p, zeile(1), "Eingang", &klein::db_mit_vorzeichen(e.eingang_db), if u.umgangen { theme::T_3 } else { theme::T });
    let mut zusatz = form_text(e.weichheit);
    if e.ueberabtastung != ClipUeberabtastung::Aus {
        zusatz.push_str(" · ");
        zusatz.push_str(ClipUeberabtastung::NAMEN[e.ueberabtastung as usize]);
    }
    p.text(pos2(r.left(), zeile(2).center().y), Align2::LEFT_CENTER, &zusatz, theme::schrift(theme::FS_KLEIN), if u.umgangen { theme::T_3 } else { theme::T_2 });
    let feld = Rect::from_min_max(pos2(r.left(), zeile(2).bottom() + theme::abstand::M), r.max);
    if feld.height() >= 16.0 {
        let punkte = klein::verlauf_lesen(u.geteilt.map(|g| &g.anzeige.clipper.verlauf), DAUER_S);
        verlauf_zeichnen(ui, feld, Id::unique(("osynth-clipper-kurz", u.plugin_id)), &punkte, e.decke_db as f32, u, false);
        if klein::verlauf_bewegt(&punkte) {
            ui.ctx().request_repaint();
        }
    }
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
