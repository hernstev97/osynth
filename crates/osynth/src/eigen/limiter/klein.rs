//! Kurzfassung des Limiters in der Geräte-Kette, im Designsystem von OSYNTH (`theme.rs`):
//! oben Stil und Verstärkung, darunter eine kleine laufende Wellenform (Eingang, Ausgang, die
//! Pegelminderung hängt von oben) mit der Deckel-Linie, rechts unten die Pegelminderung im
//! Augenblick. Das große Fenster im Aussehen des Vorbilds zeichnen die Nachbarmodule; hier
//! bleibt alles flach.
use super::verlauf::{PUNKTE_JE_S, Punkt};
use super::{auffrischen, gezeigt, zustand, zustand_setzen};
use crate::eigen::Umfeld;
use crate::eigen::kurve;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Ui, pos2, vec2};
use osynth_modell::{LimiterEinstellung, LimiterUeberabtastung, limiter_param as lp};

/// So viele Sekunden zeigt die kleine Wellenform
const DAUER_S: f32 = 4.0;
/// Unterer Rand der kleinen Wellenform in dBFS
const BODEN_DB: f32 = -36.0;

/// Kurzfassung in der Geräte-Kette. Nur Anzeige; Doppelklick auf den Gerätekopf öffnet das Fenster.
pub fn kurz(ui: &mut Ui, rect: Rect, l: &mut LimiterEinstellung, u: &Umfeld) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();
    let r = rect.shrink2(vec2(theme::abstand::M, theme::abstand::S));
    if r.height() < 36.0 {
        return;
    }
    let mut z = zustand(&ctx, u.plugin_id);
    let verstaerkung = gezeigt(&ctx, u, l, lp::VERSTAERKUNG);
    auffrischen(&ctx, u, &mut z, verstaerkung);
    let farbe = if u.umgangen { theme::T_3 } else { theme::T_HI };
    let zeile = r.top() + theme::FS_NEBEN * 0.5 + 1.0;
    let mut zusatz = l.stil.name().to_string();
    if l.true_peak {
        zusatz.push_str(" · TP");
    }
    if l.ueberabtastung != LimiterUeberabtastung::Aus {
        zusatz.push_str(" · ");
        zusatz.push_str(LimiterUeberabtastung::NAMEN[l.ueberabtastung as usize]);
    }
    if l.einheit_abhoeren {
        zusatz.push_str(" · 1:1");
    }
    let wert = format!("{} dB", super::mit_vorzeichen(verstaerkung));
    let wb = widgets::textbreite(ui, &wert, theme::schrift_medium(theme::FS_NEBEN));
    widgets::text_gekuerzt(&p, Rect::from_min_max(pos2(r.left(), r.top()), pos2(r.right() - wb - theme::abstand::S, r.top() + theme::FS_NEBEN + 2.0)), Align2::LEFT_CENTER, &zusatz, theme::schrift_medium(theme::FS_NEBEN), farbe);
    p.text(pos2(r.right(), zeile), Align2::RIGHT_CENTER, &wert, theme::schrift_medium(theme::FS_NEBEN), if u.umgangen { theme::T_3 } else { theme::T_2 });

    let feld = kurve::auf_pixel(Rect::from_min_max(pos2(r.left(), r.top() + theme::FS_NEBEN + theme::abstand::M), r.max), ppp);
    if feld.height() < 16.0 {
        zustand_setzen(&ctx, u.plugin_id, z);
        return;
    }
    let resp = ui.interact(feld, egui::Id::unique(("osynth-limiter-kurz", u.plugin_id)), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Limiter Verlauf klein"));
    p.rect_filled(feld, theme::ecke_m(), theme::WELL);
    let pc = p.with_clip_rect(feld.intersect(p.clip_rect()));
    let y_von = |db: f32| feld.top() + ((-db) / -BODEN_DB).clamp(0.0, 1.0) * feld.height();
    for db in [-12.0f32, -24.0] {
        widgets::linie_h(&pc, feld.left(), feld.right(), y_von(db), theme::GRID);
    }

    // die letzten Sekunden: je zwei Gerätepixel eine Spalte, an der Zeit ausgerichtet
    let weite = feld.width() / (DAUER_S * PUNKTE_JE_S as f32);
    let m = ((2.0 / (weite * ppp)).ceil() as u64).max(1);
    let jetzt = ctx.input(|i| i.time);
    let (spalten, kopf, bewegt, sichtbar) = {
        let mut s = z.speicher.lock();
        let bewegt = s.kopf_bis(jetzt);
        let kopf = s.kopf;
        let fenster = (feld.width() / weite) as f64;
        let mut spalten: Vec<(u64, Punkt)> = Vec::new();
        s.spalten((kopf - fenster) as i64 - 2 * m as i64, kopf.ceil() as i64 + m as i64, m, &mut spalten);
        (spalten, kopf, bewegt, s.inhalt_ab(kopf - fenster - 8.0))
    };
    let x_von = |k: u64| feld.right() - ((kopf - (k * m) as f64 - m as f64 * 0.5) * weite as f64) as f32;
    if spalten.len() > 1 {
        let ein: Vec<Pos2> = spalten.iter().map(|(k, q)| pos2(x_von(*k), y_von(q.ein_db.min(0.0)))).collect();
        let aus: Vec<Pos2> = spalten.iter().map(|(k, q)| pos2(x_von(*k), y_von(q.aus_db.min(0.0)))).collect();
        kurve::flaeche(&pc, &aus, feld.bottom(), theme::deckend(theme::LIMITER_AUS, if u.umgangen { 0.24 } else { 0.46 }));
        kurve::flaeche(&pc, &ein, feld.bottom(), theme::deckend(theme::LIMITER_EIN, 0.30));
        if !u.umgangen && spalten.iter().any(|(_, q)| q.minderung_db > 0.02) {
            let gr: Vec<Pos2> = spalten.iter().map(|(k, q)| pos2(x_von(*k), y_von(-q.minderung_db))).collect();
            kurve::flaeche(&pc, &gr, feld.top(), theme::deckend(theme::AKZENT, 0.22));
            kurve::linie(&pc, &gr, theme::linie_stark(ppp), theme::AKZENT);
        }
    }
    // Deckel-Linie
    let y_deckel = theme::snap(y_von(gezeigt(&ctx, u, l, lp::DECKEL) as f32), ppp);
    pc.line_segment([pos2(feld.left(), y_deckel), pos2(feld.right(), y_deckel)], theme::strich(ppp, theme::deckend(theme::AKZENT, 0.55)));
    // Pegelminderung im Augenblick als Zahl
    let gr_jetzt = z.messung.minderung();
    if gr_jetzt > 0.05 && !u.umgangen {
        let text = format!("−{} dB", theme::zahl(gr_jetzt as f64, 1));
        let font = theme::schrift_medium(theme::FS_KLEIN);
        let tb = widgets::textbreite(ui, &text, font.clone());
        let pille = Rect::from_min_size(pos2(feld.right() - tb - theme::abstand::M - theme::abstand::XS, feld.bottom() - theme::H_XS - theme::abstand::XXS), vec2(tb + theme::abstand::M, theme::H_XS));
        pc.rect_filled(pille, theme::ecke_s(), theme::deckend(theme::WELL, 0.8));
        pc.text(pille.center(), Align2::CENTER_CENTER, text, font, theme::AKZENT);
    }
    if (bewegt && sichtbar) || z.messung.aktiv {
        ctx.request_repaint();
    }
    zustand_setzen(&ctx, u.plugin_id, z);
}
