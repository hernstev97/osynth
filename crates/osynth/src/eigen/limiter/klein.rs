//! Kurzfassung des Limiters in der Geräte-Kette, im Designsystem von OSYNTH (`theme.rs`):
//! oben die kleine laufende Wellenform (Eingang, Ausgang, Pegelminderung von oben) mit
//! Deckel-Linie, darunter direkt bedienbare Regler (Verstärkung, Deckel) sowie Stil,
//! Überabtastung, True Peak und 1:1. Das große Fenster im Aussehen des Vorbilds zeichnen die
//! Nachbarmodule; hier bleibt alles flach.
use super::verlauf::{PUNKTE_JE_S, Punkt};
use super::{aendern, auffrischen, gezeigt, hundertstel, pegel_text, setzen, zehntel, zustand, zustand_setzen};
use crate::eigen::{Umfeld, bedien, klein as k};
use crate::eigen::kurve;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Id, Pos2, Rect, Sense, Ui, pos2, vec2};
use osynth_modell::{LimiterEinstellung, LimiterStil, LimiterUeberabtastung, limiter_param as lp};

/// So viele Sekunden zeigt die kleine Wellenform
const DAUER_S: f32 = 4.0;
/// Unterer Rand der kleinen Wellenform in dBFS
const BODEN_DB: f32 = -36.0;

/// Kurzfassung in der Geräte-Kette (OSY-118): direkt bedienbar mit laufender Wellenform.
pub fn kurz(ui: &mut Ui, rect: Rect, l: &mut LimiterEinstellung, u: &Umfeld) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();
    let r = if rect.width() > super::KURZ_BREITE - 4.0 { rect.shrink2(vec2(theme::abstand::M, theme::abstand::XS)) } else { rect };
    if r.height() < 36.0 {
        return;
    }
    let id = Id::unique(("osynth-limiter-kurz", u.plugin_id));
    let mut z = zustand(&ctx, u.plugin_id);
    auffrischen(&ctx, u, &mut z);

    let gap = theme::abstand::S;
    let mit_bedienung = r.height() >= 112.0;
    let bedien_h = if mit_bedienung { bedien::REGLER_H + gap + bedien::FELD_H + gap } else { 0.0 };

    let feld = kurve::auf_pixel(Rect::from_min_max(r.min, pos2(r.right(), (r.bottom() - bedien_h).max(r.top() + 24.0))), ppp);
    let resp = ui.interact(feld, id.with("verlauf"), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Limiter Verlauf klein"));
    p.rect_filled(feld, theme::ecke_m(), theme::oled());
    let pc = p.with_clip_rect(feld.intersect(p.clip_rect()));
    let y_von = |db: f32| feld.top() + ((-db) / -BODEN_DB).clamp(0.0, 1.0) * feld.height();
    for db in [-12.0f32, -24.0] {
        widgets::linie_h(&pc, feld.left(), feld.right(), y_von(db), theme::OLED_GRID);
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
    let x_von = |k_idx: u64| feld.right() - ((kopf - (k_idx * m) as f64 - m as f64 * 0.5) * weite as f64) as f32;
    if spalten.len() > 1 {
        let ein: Vec<Pos2> = spalten.iter().map(|(k_idx, q)| pos2(x_von(*k_idx), y_von(q.ein_db.min(0.0)))).collect();
        let aus: Vec<Pos2> = spalten.iter().map(|(k_idx, q)| pos2(x_von(*k_idx), y_von(q.aus_db.min(0.0)))).collect();
        kurve::flaeche(&pc, &aus, feld.bottom(), theme::deckend(theme::limiter_aus(), if u.umgangen { 0.24 } else { 0.46 }));
        kurve::flaeche(&pc, &ein, feld.bottom(), theme::deckend(theme::limiter_ein(), 0.30));
        if !u.umgangen && spalten.iter().any(|(_, q)| q.minderung_db > 0.02) {
            let gr: Vec<Pos2> = spalten.iter().map(|(k_idx, q)| pos2(x_von(*k_idx), y_von(-q.minderung_db))).collect();
            kurve::flaeche(&pc, &gr, feld.top(), theme::deckend(theme::akzent(), 0.22));
            kurve::linie(&pc, &gr, theme::linie_stark(ppp), theme::akzent());
        }
    }
    // Deckel-Linie (Ocker auf tiefschwarzem OLED) + Rahmen
    let y_deckel = theme::snap(y_von(gezeigt(&ctx, u, l, lp::DECKEL_VOLL) as f32), ppp);
    pc.line_segment([pos2(feld.left(), y_deckel), pos2(feld.right(), y_deckel)], theme::strich(ppp, theme::deckend(theme::yellow(), 0.72)));
    crate::malen::rahmen(&p, feld, theme::RADIUS_M, theme::oled_bezel());
    // Pegelminderung im Augenblick als Dot-Matrix-Kapsel oben rechts
    let gr_jetzt = z.messung.minderung();
    if gr_jetzt > 0.05 && !u.umgangen {
        let text = format!("-{}dB", theme::zahl(gr_jetzt as f64, 1));
        let pille = Rect::from_min_size(pos2(feld.right() - 78.0, feld.top() + theme::abstand::XS), vec2(74.0, 18.0));
        crate::dotmatrix::leiste(&pc, &ctx, pille, 1.5, &[("GR", crate::dotmatrix::LedFarbe::Gedimmt)], &[(&text, crate::dotmatrix::LedFarbe::Orange)]);
    }

    if mit_bedienung {
        // Reihe 1: Verstärkung, Deckel, rechts Messwerte (Ausgang / LUFS)
        let y1 = feld.bottom() + gap;
        let reg_b = ((r.width() - 2.0 * gap) * 0.34).clamp(96.0, 126.0);
        let mut x = r.left();
        if let Some(bereich) = lp::bereich(lp::VERSTAERKUNG) {
            let rr = Rect::from_min_size(pos2(x, y1), vec2(reg_b, bedien::REGLER_H));
            let a = bedien::regler(
                ui,
                rr,
                id.with("gain"),
                &bedien::ReglerDaten {
                    plugin_id: u.plugin_id,
                    param_id: lp::VERSTAERKUNG,
                    name: "Verstärkung",
                    hilfe: "Kette Verstärkung",
                    bereich,
                    modell: l.verstaerkung_db,
                    farbe: theme::akzent(),
                    zweipolig: false,
                    gedimmt: u.umgangen,
                    ersatz: None,
                },
            );
            if let Some(w) = a.neu {
                setzen(l, lp::VERSTAERKUNG, zehntel(w));
            }
        }
        x += reg_b + gap;
        if let Some(bereich) = lp::bereich(lp::DECKEL_VOLL) {
            let rr = Rect::from_min_size(pos2(x, y1), vec2(reg_b, bedien::REGLER_H));
            let a = bedien::regler(
                ui,
                rr,
                id.with("deckel"),
                &bedien::ReglerDaten {
                    plugin_id: u.plugin_id,
                    param_id: lp::DECKEL_VOLL,
                    name: "Deckel",
                    hilfe: "Kette Deckel",
                    bereich,
                    modell: l.deckel_db,
                    farbe: theme::knob_value(),
                    zweipolig: false,
                    gedimmt: u.umgangen,
                    ersatz: None,
                },
            );
            if let Some(w) = a.neu {
                setzen(l, lp::DECKEL_VOLL, hundertstel(w));
            }
        }
        x += reg_b + gap;
        let info_r = Rect::from_min_max(pos2(x, y1), pos2(r.right(), y1 + bedien::REGLER_H));
        if info_r.width() >= 68.0 {
            let art = usize::from(z.tp_messen);
            let aus_db = z.messung.aus_db[art][0].max(z.messung.aus_db[art][1]);
            let lufs = z.messung.lufs[1];
            let lufs_t = if lufs <= -99.0 || !lufs.is_finite() { "--,-".to_string() } else { theme::zahl(lufs as f64, 1) };
            let aus_t = pegel_text(aus_db);
            let h2 = (info_r.height() - theme::abstand::XXS) * 0.5;
            let oben_r = Rect::from_min_size(info_r.min, vec2(info_r.width(), h2));
            let unten_r = Rect::from_min_size(pos2(info_r.left(), info_r.bottom() - h2), vec2(info_r.width(), h2));
            crate::dotmatrix::leiste(
                ui.painter(),
                &ctx,
                oben_r,
                1.5,
                &[("TP", crate::dotmatrix::LedFarbe::Gedimmt)],
                &[(&aus_t, if aus_db > 0.0 { crate::dotmatrix::LedFarbe::Rot } else { crate::dotmatrix::LedFarbe::Weiss })],
            );
            crate::dotmatrix::leiste(
                ui.painter(),
                &ctx,
                unten_r,
                1.5,
                &[("LU", crate::dotmatrix::LedFarbe::Gedimmt)],
                &[(&lufs_t, crate::dotmatrix::LedFarbe::Orange)],
            );
        }

        // Reihe 2: Stil, Überabtastung, TP, 1:1
        let y2 = y1 + bedien::REGLER_H + gap;
        let mut x2 = r.left();
        let tp_b = 50.0;
        let ein_b = 46.0;
        let ueb_b = 84.0;
        let stil_b = (r.width() - tp_b - ein_b - ueb_b - 3.0 * gap).max(96.0);
        let stil_r = Rect::from_min_size(pos2(x2, y2), vec2(stil_b, bedien::FELD_H));
        if let Some(i) = bedien::auswahl(ui, stil_r, id.with("stil"), "Kette Stil", &LimiterStil::NAMEN, l.stil as usize) {
            aendern(&ctx, l, u, &resp, lp::STIL_VOLL, i as f64);
        }
        x2 += stil_b + gap;
        let ueb_r = Rect::from_min_size(pos2(x2, y2), vec2(ueb_b, bedien::FELD_H));
        if let Some(i) = bedien::auswahl(ui, ueb_r, id.with("ueberabt"), "Kette Überabtastung", &LimiterUeberabtastung::NAMEN, l.ueberabtastung as usize) {
            aendern(&ctx, l, u, &resp, lp::UEBERABTASTUNG_VOLL, i as f64);
        }
        x2 += ueb_b + gap;
        let tp_r = Rect::from_min_size(pos2(x2, y2), vec2(tp_b, bedien::FELD_H));
        k::auto_schalter(ui, tp_r, id.with("tp"), "TP", "Kette True Peak", u, lp::TRUE_PEAK, &mut l.true_peak);
        x2 += tp_b + gap;
        let ein_r = Rect::from_min_size(pos2(x2, y2), vec2((r.right() - x2).max(38.0), bedien::FELD_H));
        k::auto_schalter(ui, ein_r, id.with("einheit"), "1:1", "Kette Einheit abhören", u, lp::EINHEIT, &mut l.einheit_abhoeren);
    }

    if (bewegt && sichtbar) || z.messung.aktiv {
        ctx.request_repaint();
    }
    zustand_setzen(&ctx, u.plugin_id, z);
}
