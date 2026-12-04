//! Modul 3 von OSYNTH Analyse (`OSY-111`): Loudness Meter (EBU R128 / ITU-R BS.1770-4).
//!
//! Baut direkt auf dem geteilten `limiter/lautheit.rs`-Kern & `limiter/spitzen.rs` (4× True Peak)
//! auf:
//! * **Momentary (400 ms)**, **Short-Term (3 s)**, **Integrated (LUFS, mit absolutem & relativem Gating)**,
//! * **LRA (Loudness Range in LU)**, **True Peak (dBTP, 4× Überabtastung)**,
//! * **Loudness-Verlaufskurve** (60 s) mit wählbarer **Ziel-Linie** (`−23` / `−16` / `−14` / `−9` / `−6 LUFS`),
//! * **5×7-Dot-Matrix-Messwerte** im OSYNTH-A-Linie-Stil.
use super::zustand::AnalyseUiZustand;
use crate::dotmatrix::{self, LedFarbe, MessZeile};
use crate::eigen::{Umfeld, kurve};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_geraete::limiter::lautheit::KEINE;
use osynth_modell::analyse::AnalyseEinstellung;
use std::sync::atomic::Ordering;

const LUFS_OBEN: f32 = 0.0;
const LUFS_UNTEN: f32 = -48.0;

#[inline]
fn y_von_lufs(feld: Rect, lufs: f32) -> f32 {
    let t = ((LUFS_OBEN - lufs) / (LUFS_OBEN - LUFS_UNTEN)).clamp(0.0, 1.0);
    feld.top() + feld.height() * t
}

fn lufs_dm(v: f32) -> String {
    if !v.is_finite() || v <= KEINE + 10.0 || v < -99.0 {
        "--,-".to_string()
    } else {
        format!("{v:+5.1}").replace('.', ",").replace('-', "−")
    }
}

fn lufs_kurz(v: f32) -> String {
    if !v.is_finite() || v <= KEINE + 10.0 || v < -99.0 {
        "—".to_string()
    } else {
        theme::zahl(v as f64, 1)
    }
}

fn tp_dm(v: f32) -> String {
    if !v.is_finite() || v <= KEINE + 10.0 || v < -99.0 {
        "--,-".to_string()
    } else if v >= 0.0 {
        format!("+{}", theme::zahl(v as f64, 1))
    } else {
        theme::zahl(v as f64, 1)
    }
}

fn lra_dm(v: f32, gueltig: bool) -> String {
    if !gueltig || !v.is_finite() || v <= 0.05 {
        "--,-".to_string()
    } else {
        theme::zahl(v as f64, 1)
    }
}

/// Zeichnet das EBU-R128-Loudness-Meter in `rect`.
pub fn zeichnen(ui: &mut Ui, rect: Rect, id: Id, e: &AnalyseEinstellung, z: &AnalyseUiZustand, u: &Umfeld) {
    let ppp = ui.pixels_per_point();
    let rect = kurve::auf_pixel(rect, ppp);
    let p_out = ui.painter().clone();
    p_out.rect_filled(rect, theme::ecke_m(), theme::oled());
    if rect.width() < 80.0 || rect.height() < 56.0 {
        p_out.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
        return;
    }

    let p = kurve::beschnitten(ui, rect);
    let ctx = ui.ctx().clone();
    let dimm = if u.umgangen { 0.35 } else { 1.0 };
    let ziel = e.lautheit_ziel.lufs();

    // Live-Werte aus AnalyseAnzeige lesen
    let (m_lufs, s_lufs, i_lufs, lra, tp_max, tp_l, tp_r, pause, sek) = if let Some(g) = u.geteilt {
        let a = &g.anzeige.analyse;
        (
            a.lufs_momentan.lesen(),
            a.lufs_kurzzeit.lesen(),
            a.lufs_integriert.lesen(),
            a.lra_lu.lesen(),
            a.tp_hoechst_db.lesen(),
            a.tp_db[0].lesen(),
            a.tp_db[1].lesen(),
            a.lautheit_pause.load(Ordering::Relaxed),
            a.mess_sekunden.lesen(),
        )
    } else {
        (KEINE, KEINE, KEINE, 0.0, KEINE, KEINE, KEINE, false, 0.0)
    };
    let lra_ok = i_lufs > -99.0 && sek >= 3.0;

    let pad = theme::abstand::S;
    let innen = rect.shrink(pad);

    // Responsive Aufteilung:
    // - Breit (>= 260 pt): links vertikale Balken (M | S | TP), Mitte Verlaufskurve mit Ziel-Linie, rechts Dot-Matrix-Messblock
    // - Kompakt (< 260 pt): links Balken (M | S | TP), rechts Dot-Matrix-Messblock + kleine Verlaufskurve darunter
    let mit_verlauf_mitte = innen.width() >= 290.0;
    let balken_b = if innen.width() >= 260.0 { 78.0 } else if innen.width() >= 200.0 { 66.0 } else { 52.0 };
    let mess_b = if mit_verlauf_mitte {
        (innen.width() * 0.34).clamp(132.0, 178.0)
    } else {
        (innen.width() - balken_b - theme::abstand::S).max(60.0)
    };

    let balken_r = Rect::from_min_size(innen.min, vec2(balken_b, innen.height()));
    let mess_r = Rect::from_min_max(pos2(innen.right() - mess_b, innen.top()), innen.max);

    // 1. Vertikale Balken (M 400ms | S 3s | TP L/R) mit Ziel-Linie
    let resp_b = ui.interact(balken_r, id.with("lufs-balken"), Sense::hover());
    resp_b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Loudness Pegelbalken"));
    let kopf_h = 13.0;
    let fuss_h = 13.0;
    let meter_area = Rect::from_min_max(
        pos2(balken_r.left(), balken_r.top() + kopf_h),
        pos2(balken_r.right(), (balken_r.bottom() - fuss_h).max(balken_r.top() + kopf_h + 10.0)),
    );
    let col_gap = theme::abstand::XS;
    let col_b = ((meter_area.width() - 2.0 * col_gap) / 3.0).max(6.0);
    let tp_akt = tp_l.max(tp_r);
    let balken_daten: [(&str, f32, Color32, bool); 3] = [
        ("M", m_lufs, theme::ANALYSE_LUFS_M, true),
        ("S", s_lufs, theme::ANALYSE_LUFS_S, true),
        ("TP", tp_akt, if tp_max > -1.0 { theme::ANALYSE_SIDE_UEBER } else { theme::ANALYSE_PEAK }, false),
    ];

    for (idx, (lbl, val, farbe, ist_lufs)) in balken_daten.into_iter().enumerate() {
        let bx = meter_area.left() + idx as f32 * (col_b + col_gap);
        let br = Rect::from_min_max(pos2(bx, meter_area.top()), pos2(bx + col_b, meter_area.bottom()));
        p.rect_filled(br, theme::ecke_s(), theme::kurve_raster());
        p.text(pos2(br.center().x, balken_r.top() + 5.0), Align2::CENTER_CENTER, lbl, theme::schrift_semibold(theme::FS_MIKRO), theme::OLED_DIM);
        if val > -99.0 {
            let y_val = y_von_lufs(br, val);
            let fill = Rect::from_min_max(pos2(br.left(), y_val), br.max);
            if fill.height() >= 1.0 {
                let c = if !ist_lufs && val > -1.0 {
                    theme::ANALYSE_SIDE_UEBER
                } else if ist_lufs && val > ziel + 1.5 {
                    theme::ANALYSE_SIDE
                } else {
                    farbe
                };
                p.rect_filled(fill, theme::ecke_s(), theme::deckend(c, 0.90 * dimm));
            }
        }
        // Ziel-Linie über M & S Balken; −1 dBTP Warnlinie über TP-Balken
        let ref_y = y_von_lufs(br, if ist_lufs { ziel } else { -1.0 });
        widgets::linie_h(&p, br.left() - 1.0, br.right() + 1.0, ref_y, if ist_lufs { theme::ANALYSE_ZIEL } else { theme::ANALYSE_SIDE_UEBER });
        let zahl_txt = if col_b < 20.0 {
            let v = if !ist_lufs && tp_max > -99.0 { tp_max } else { val };
            if !v.is_finite() || v <= KEINE + 10.0 || v < -99.0 {
                "—".to_string()
            } else {
                theme::zahl(v as f64, 0)
            }
        } else {
            lufs_kurz(if !ist_lufs && tp_max > -99.0 { tp_max } else { val })
        };
        p.text(
            pos2(br.center().x, balken_r.bottom() - 5.0),
            Align2::CENTER_CENTER,
            zahl_txt,
            theme::schrift(theme::FS_MIKRO),
            if !ist_lufs && tp_max > -1.0 { theme::ANALYSE_SIDE_UEBER } else { theme::OLED_TEXT },
        );
    }

    // 2. Loudness-Verlaufskurve mit Ziel-Linie (in der Mitte bei genügend Breite)
    if mit_verlauf_mitte {
        let kurve_r = Rect::from_min_max(
            pos2(balken_r.right() + theme::abstand::S, innen.top()),
            pos2(mess_r.left() - theme::abstand::S, innen.bottom()),
        );
        if kurve_r.width() >= 64.0 && kurve_r.height() >= 48.0 {
            verlauf_zeichnen(&p, kurve_r, ppp, z, ziel, i_lufs, dimm);
        }
    }

    // 3. Rechts: 5×7-Dot-Matrix-Messblock (INT · SHORT · MOM · LRA · TP MAX)
    let int_led = if i_lufs > -99.0 && i_lufs > ziel + 1.5 {
        LedFarbe::Orange
    } else if i_lufs > -99.0 {
        LedFarbe::Weiss
    } else {
        LedFarbe::Gedimmt
    };
    let tp_led = if tp_max > 0.0 {
        LedFarbe::Rot
    } else if tp_max > -1.0 {
        LedFarbe::Orange
    } else if tp_max > -99.0 {
        LedFarbe::Gruen
    } else {
        LedFarbe::Gedimmt
    };

    let int_s = lufs_dm(i_lufs);
    let short_s = lufs_dm(s_lufs);
    let mom_s = lufs_dm(m_lufs);
    let lra_s = lra_dm(lra, lra_ok);
    let tp_s = tp_dm(tp_max);

    if mess_r.height() >= 156.0 {
        let zeilen = [
            MessZeile { label: "INT", wert: &int_s, einheit: "LUFS", farbe: int_led },
            MessZeile { label: "SHORT", wert: &short_s, einheit: "3s", farbe: LedFarbe::Gruen },
            MessZeile { label: "MOM", wert: &mom_s, einheit: "400", farbe: LedFarbe::Weiss },
            MessZeile { label: "LRA", wert: &lra_s, einheit: "LU", farbe: LedFarbe::Weiss },
            MessZeile { label: "TP MAX", wert: &tp_s, einheit: "dBTP", farbe: tp_led },
        ];
        let anteil = if s_lufs > -99.0 {
            ((s_lufs - LUFS_UNTEN) / (LUFS_OBEN - LUFS_UNTEN)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        dotmatrix::messblock(&p, &ctx, mess_r, &zeilen, anteil, if s_lufs > ziel + 1.0 { LedFarbe::Orange } else { LedFarbe::Gruen });
    } else {
        // Kompakte gestapelte Dot-Matrix-Zeilen (z. B. kleines 2×2-Feld im Inline-Rack)
        let reihen: [(&str, &str, LedFarbe); 4] = [
            ("INT", &int_s, int_led),
            ("S/M", &short_s, LedFarbe::Gruen),
            ("LRA", &lra_s, LedFarbe::Weiss),
            ("TP", &tp_s, tp_led),
        ];
        let gap = theme::abstand::XXS;
        let zh = ((mess_r.height() - gap * 3.0) / 4.0).max(12.0);
        for (i, &(lbl, w, lf)) in reihen.iter().enumerate() {
            let rr = Rect::from_min_size(pos2(mess_r.left(), mess_r.top() + i as f32 * (zh + gap)), vec2(mess_r.width(), zh));
            dotmatrix::leiste(&p, &ctx, rr, 1.4, &[(lbl, LedFarbe::Gedimmt)], &[(w, lf)]);
        }
    }

    if pause {
        let pr = Rect::from_min_size(pos2(rect.left() + theme::abstand::S, rect.top() + theme::abstand::XS), vec2(44.0, 14.0));
        p.rect_filled(pr, theme::ecke_s(), theme::deckend(theme::amber(), 0.25));
        p.text(pr.center(), Align2::CENTER_CENTER, "PAUSE", theme::schrift_semibold(theme::FS_MIKRO), theme::amber());
    }

    p_out.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
}

fn verlauf_zeichnen(p: &egui::Painter, rect: Rect, ppp: f32, z: &AnalyseUiZustand, ziel: f32, i_lufs: f32, dimm: f32) {
    p.rect_filled(rect, theme::ecke_s(), theme::kurve_raster_fein());
    let feld = rect.shrink2(vec2(theme::abstand::XS, theme::abstand::L));
    if feld.width() < 24.0 || feld.height() < 20.0 {
        return;
    }

    // Horizontales LUFS-Raster (−6, −14, −23, −36 LUFS)
    for &lvl in &[-6.0f32, -14.0, -23.0, -36.0] {
        let y = y_von_lufs(feld, lvl);
        widgets::linie_h(p, feld.left(), feld.right(), y, theme::kurve_raster());
        p.text(
            pos2(feld.left() + 2.0, y - 1.0),
            Align2::LEFT_BOTTOM,
            format!("{:.0}", lvl).replace('-', "−"),
            theme::schrift(theme::FS_MIKRO),
            theme::OLED_DIM,
        );
    }

    // Verlaufskurven (Short-Term & Momentary)
    let n = z.lautheit_verlauf.len();
    if n >= 2 {
        let mut s_pts: Vec<Pos2> = Vec::with_capacity(n);
        let mut m_pts: Vec<Pos2> = Vec::with_capacity(n);
        for (i, pt) in z.lautheit_verlauf.iter().enumerate() {
            let x = feld.left() + feld.width() * (i as f32 / (n - 1) as f32);
            if pt.kurzzeit > -99.0 {
                s_pts.push(pos2(x, y_von_lufs(feld, pt.kurzzeit)));
            }
            if pt.momentan > -99.0 {
                m_pts.push(pos2(x, y_von_lufs(feld, pt.momentan)));
            }
        }
        if m_pts.len() >= 2 {
            kurve::linie(p, &m_pts, theme::linie(ppp), theme::deckend(theme::ANALYSE_LUFS_M, 0.45 * dimm));
        }
        if s_pts.len() >= 2 {
            kurve::flaeche(p, &s_pts, feld.bottom(), theme::deckend(theme::ANALYSE_LUFS_S, 0.22 * dimm));
            kurve::linie(p, &s_pts, 1.7, theme::deckend(theme::ANALYSE_LUFS_S, 0.94 * dimm));
        }
    }

    // Integrierte Linie (falls gültig)
    if i_lufs > -99.0 {
        let yi = y_von_lufs(feld, i_lufs);
        widgets::linie_h(p, feld.left(), feld.right(), yi, theme::deckend(theme::ANALYSE_LUFS_I, 0.55 * dimm));
    }

    // Gestrichelte Ziel-Linie (z. B. −14 / −9 / −6 LUFS)
    let yz = y_von_lufs(feld, ziel);
    let mut x = feld.left();
    while x < feld.right() {
        let x1 = (x + 6.0).min(feld.right());
        p.line_segment([pos2(x, yz), pos2(x1, yz)], Stroke::new(1.4, theme::ANALYSE_ZIEL));
        x += 10.0;
    }
    let ziel_txt = format!("ZIEL {} LUFS", theme::zahl(ziel as f64, 0));
    p.text(pos2(rect.right() - theme::abstand::XS, rect.top() + 2.0), Align2::RIGHT_TOP, ziel_txt, theme::schrift_semibold(theme::FS_MIKRO), theme::ANALYSE_ZIEL);
    p.text(pos2(rect.left() + theme::abstand::XS, rect.top() + 2.0), Align2::LEFT_TOP, "VERLAUF (60s)", theme::schrift(theme::FS_MIKRO), theme::OLED_DIM);
    p.rect_stroke(rect, theme::ecke_s(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
}
