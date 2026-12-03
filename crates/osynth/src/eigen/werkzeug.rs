//! Oberfläche des Kanal-Werkzeugs (OSY-30): flach nach Version F.
//!
//! Großes Fenster: Gain, Stereo-Breite, Balance, Schalter für Mono, Polarität L/R, L/R-Tausch,
//! DC-Filter und Bass-Mono (mit Trennfrequenz), Ausgangs-Pegel L/R und Phasenkorrelation.
//! Kurzfassung in der Geräte-Kette: Gain, Breite/Mono, aktive Schalter-Abzeichen und
//! Phasenkorrelations-Balken.
use super::bedien::{self, FELD_H, REGLER_H, ReglerDaten};
use super::{Umfeld, bedient, zeigen};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Rect, Ui, pos2, vec2};
use osynth_modell::{WerkzeugEinstellung, werkzeug_param};

/// Grundgröße des Fensters (ohne Fensterkopf)
pub const GRUNDGROESSE: egui::Vec2 = vec2(456.0, 214.0);
/// Mindestgröße (ohne Fensterkopf)
pub const MINDESTGROESSE: egui::Vec2 = vec2(400.0, 206.0);
/// Breite im Geräte-Bereich (OSY-118: vollständig direkt bedienbar, kein eigenes Fenster nötig)
pub const KURZ_BREITE: f32 = 432.0;

#[derive(Clone, Copy, Default)]
struct PegelStand {
    l: f32,
    r: f32,
    korr: f32,
}

fn pegel_lesen(ctx: &egui::Context, u: &Umfeld) -> PegelStand {
    let id = Id::unique(("werkzeug-pegel", u.plugin_id));
    let mut s: PegelStand = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    if let Some(g) = u.geteilt {
        let nl = g.anzeige.aus_spitze[0].tauschen(0.0);
        let nr = g.anzeige.aus_spitze[1].tauschen(0.0);
        let nk = g.anzeige.korrelation.lesen();
        s.l = nl.max(s.l * 0.88);
        s.r = nr.max(s.r * 0.88);
        s.korr = nk;
    } else {
        s.l *= 0.85;
        s.r *= 0.85;
    }
    ctx.data_mut(|d| d.insert_temp(id, s));
    s
}

fn gain_ersatz(db: f64) -> Option<String> {
    if db <= -95.9 {
        Some("−∞ dB".into())
    } else if db > 0.05 {
        Some(format!("+{} dB", theme::zahl(db, 1)))
    } else {
        None
    }
}

fn balance_ersatz(bal: f64) -> String {
    let p = (bal * 100.0).round() as i32;
    if p == 0 {
        "Mitte".into()
    } else if p < 0 {
        format!("L {}", -p)
    } else {
        format!("R {p}")
    }
}

fn auto_schalter(ui: &mut Ui, rect: Rect, id: Id, text: &str, hilfe: &str, u: &Umfeld, param_id: u32, wert: &mut bool) {
    let ctx = ui.ctx().clone();
    let gezeigt = zeigen(&ctx, u.plugin_id, param_id, if *wert { 1.0 } else { 0.0 });
    let an = gezeigt >= 0.5;
    let resp = bedien::schalter(ui, rect, id, text, hilfe, an);
    if resp.clicked() {
        let neu = !an;
        *wert = neu;
        bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, if neu { 1.0 } else { 0.0 });
    }
}

/// Großes Fenster des Kanal-Werkzeugs.
pub fn fenster(ui: &mut Ui, w: &mut WerkzeugEinstellung, u: &Umfeld) {
    inhalt(ui, ui.max_rect(), w, u, theme::abstand::XL, "osynth-werkzeug");
}

fn inhalt(ui: &mut Ui, gesamt: Rect, w: &mut WerkzeugEinstellung, u: &Umfeld, pad: f32, salz: &str) {
    let p = ui.painter().clone();
    let id = Id::unique((salz, u.plugin_id));
    let stand = pegel_lesen(ui.ctx(), u);

    let meter_b = 32.0;
    let inhalt = Rect::from_min_max(pos2(gesamt.left() + pad, gesamt.top() + pad), pos2(gesamt.right() - pad - meter_b - theme::abstand::L, gesamt.bottom() - pad));
    let meter_r = Rect::from_min_max(pos2(inhalt.right() + theme::abstand::L, inhalt.top()), pos2(gesamt.right() - pad, inhalt.bottom()));
    if inhalt.width() < 120.0 || inhalt.height() < 120.0 {
        return;
    }
    let eng = inhalt.height() < 176.0;
    let luecke = if eng { theme::abstand::S } else { theme::abstand::L };

    // 1. Hauptregler: Gain, Breite, Balance
    let spalte = (inhalt.width() - 2.0 * theme::abstand::M) / 3.0;
    let y0 = inhalt.top();

    let gain_b = werkzeug_param::bereich(werkzeug_param::GAIN).unwrap();
    let gain_txt = gain_ersatz(w.gain_db);
    let r_gain = Rect::from_min_size(pos2(inhalt.left(), y0), vec2(spalte, REGLER_H));
    let a_gain = bedien::regler(
        ui,
        r_gain,
        id.with("gain"),
        &ReglerDaten {
            plugin_id: u.plugin_id,
            param_id: werkzeug_param::GAIN,
            name: "Gain",
            hilfe: "Gain",
            bereich: gain_b,
            modell: w.gain_db,
            farbe: theme::amber(),
            zweipolig: true,
            gedimmt: u.umgangen,
            ersatz: gain_txt.as_deref(),
        },
    );
    if let Some(v) = a_gain.neu {
        w.gain_db = v;
    }

    let breite_b = werkzeug_param::bereich(werkzeug_param::BREITE).unwrap();
    let r_breite = Rect::from_min_size(pos2(inhalt.left() + spalte + theme::abstand::M, y0), vec2(spalte, REGLER_H));
    let a_breite = bedien::regler(
        ui,
        r_breite,
        id.with("breite"),
        &ReglerDaten {
            plugin_id: u.plugin_id,
            param_id: werkzeug_param::BREITE,
            name: "Breite",
            hilfe: "Stereo-Breite",
            bereich: breite_b,
            modell: w.breite,
            farbe: theme::knob_value(),
            zweipolig: true,
            gedimmt: u.umgangen || w.mono,
            ersatz: if w.mono { Some("Mono") } else { None },
        },
    );
    if let Some(v) = a_breite.neu {
        w.breite = v;
    }

    let bal_b = werkzeug_param::bereich(werkzeug_param::BALANCE).unwrap();
    let bal_txt = balance_ersatz(w.balance);
    let r_bal = Rect::from_min_size(pos2(inhalt.left() + 2.0 * (spalte + theme::abstand::M), y0), vec2(spalte, REGLER_H));
    let a_bal = bedien::regler(
        ui,
        r_bal,
        id.with("balance"),
        &ReglerDaten {
            plugin_id: u.plugin_id,
            param_id: werkzeug_param::BALANCE,
            name: "Balance",
            hilfe: "Balance",
            bereich: bal_b,
            modell: w.balance,
            farbe: theme::knob_value(),
            zweipolig: true,
            gedimmt: u.umgangen,
            ersatz: Some(&bal_txt),
        },
    );
    if let Some(v) = a_bal.neu {
        w.balance = v;
    }

    // Trennlinie
    let y_linie1 = y0 + REGLER_H + luecke;
    widgets::linie_h(&p, inhalt.left(), inhalt.right(), y_linie1, theme::hair());

    // 2. Schalter-Zeile: Mono, Ø L, Ø R, L ↔ R, DC
    let y1 = y_linie1 + luecke;
    let gap = theme::abstand::S;
    let knopf_b = (inhalt.width() - 4.0 * gap) / 5.0;
    let k = |i: usize| Rect::from_min_size(pos2(inhalt.left() + i as f32 * (knopf_b + gap), y1), vec2(knopf_b, FELD_H));
    auto_schalter(ui, k(0), id.with("mono"), "Mono", "Mono", u, werkzeug_param::MONO, &mut w.mono);
    auto_schalter(ui, k(1), id.with("phase_l"), "Ø L", "Phase Links umkehren", u, werkzeug_param::PHASE_L, &mut w.phase_l);
    auto_schalter(ui, k(2), id.with("phase_r"), "Ø R", "Phase Rechts umkehren", u, werkzeug_param::PHASE_R, &mut w.phase_r);
    auto_schalter(ui, k(3), id.with("tausch"), "L ↔ R", "Links und Rechts tauschen", u, werkzeug_param::TAUSCH, &mut w.tausch);
    auto_schalter(ui, k(4), id.with("dc"), "DC", "DC-Filter (5 Hz)", u, werkzeug_param::DC_FILTER, &mut w.dc_filter);

    // 3. Bass-Mono Zeile
    let y2 = y1 + FELD_H + luecke;
    let r_bm = Rect::from_min_size(pos2(inhalt.left(), y2 + (REGLER_H - FELD_H) * 0.5), vec2(96.0, FELD_H));
    auto_schalter(ui, r_bm, id.with("bass_mono"), "Bass-Mono", "Bass-Mono", u, werkzeug_param::BASS_MONO, &mut w.bass_mono);
    let hz_b = werkzeug_param::bereich(werkzeug_param::BASS_MONO_HZ).unwrap();
    let r_hz = Rect::from_min_size(pos2(r_bm.right() + theme::abstand::L, y2), vec2(126.0, REGLER_H));
    let a_hz = bedien::regler(
        ui,
        r_hz,
        id.with("bass_mono_hz"),
        &ReglerDaten {
            plugin_id: u.plugin_id,
            param_id: werkzeug_param::BASS_MONO_HZ,
            name: "Trennung",
            hilfe: "Bass-Mono Frequenz",
            bereich: hz_b,
            modell: w.bass_mono_hz,
            farbe: theme::akzent(),
            zweipolig: false,
            gedimmt: u.umgangen || !w.bass_mono,
            ersatz: None,
        },
    );
    if let Some(v) = a_hz.neu {
        w.bass_mono_hz = v;
    }

    // 4. Eingelassener OLED-Block unten: Lissajous-Vektorskop + Korrelations-Balken + 5×7 Dot-Matrix
    let korr_h = if eng { 28.0 } else { 38.0 };
    let y_linie2 = (inhalt.bottom() - korr_h).max(y2 + REGLER_H + theme::abstand::XS);
    if y_linie2 + theme::abstand::XL <= inhalt.bottom() + 2.0 {
        let korr_val = if u.umgangen { 0.0 } else { stand.korr };
        let korr_text = if korr_val > 0.005 {
            format!("+{}", theme::zahl(korr_val as f64, 2))
        } else {
            theme::zahl(korr_val as f64, 2)
        };
        let scope_b = if !eng && inhalt.width() >= 260.0 { 44.0 } else { 0.0 };
        let bereich = Rect::from_min_max(pos2(inhalt.left(), y_linie2 + theme::abstand::XXS), inhalt.max);
        let rechts_x = if scope_b > 0.0 {
            let sr = Rect::from_min_size(bereich.min, vec2(scope_b, bereich.height()));
            vektorskop_zeichnen(&p, sr, stand.l, stand.r, korr_val, w.mono, w.breite as f32, u.umgangen);
            sr.right() + theme::abstand::S
        } else {
            bereich.left()
        };
        let rechts_r = Rect::from_min_max(pos2(rechts_x, bereich.top()), bereich.max);
        let dm_h = (rechts_r.height() - 10.0).clamp(14.0, 22.0);
        let dm_r = Rect::from_min_size(rechts_r.min, vec2(rechts_r.width(), dm_h));
        let breite_txt = if w.mono { "MONO".to_string() } else { format!("{:.0}%", w.breite * 100.0) };
        let k_led = if korr_val < -0.05 {
            crate::dotmatrix::LedFarbe::Rot
        } else if korr_val < 0.2 {
            crate::dotmatrix::LedFarbe::Orange
        } else {
            crate::dotmatrix::LedFarbe::Gruen
        };
        crate::dotmatrix::leiste(
            &p,
            ui.ctx(),
            dm_r,
            1.5,
            &[("KORR", crate::dotmatrix::LedFarbe::Gedimmt), (&korr_text, k_led)],
            &[(&breite_txt, crate::dotmatrix::LedFarbe::Orange)],
        );
        let balken = Rect::from_min_max(pos2(rechts_r.left(), (dm_r.bottom() + theme::abstand::XXS).min(rechts_r.bottom() - 5.0)), rechts_r.max);
        korrelation_zeichnen(&p, balken, korr_val, u.umgangen);
    }

    // 5. Ausgangspegel L/R rechts (einheitliche grün/gelb/rot-Stufen im OLED-Schacht)
    pegel_zeichnen(&p, meter_r, stand.l, stand.r, u.umgangen);
}

fn vektorskop_zeichnen(p: &egui::Painter, rect: Rect, l: f32, r: f32, korr: f32, mono: bool, breite: f32, umgangen: bool) {
    let ppp = p.pixels_per_point();
    p.rect_filled(rect, theme::ecke_s(), theme::oled());
    let c = rect.center();
    let rad = (rect.width().min(rect.height()) * 0.42).max(4.0);
    // M/S-Achsenkreuz
    p.line_segment([pos2(c.x - rad, c.y), pos2(c.x + rad, c.y)], theme::strich(ppp, theme::OLED_GRID));
    p.line_segment([pos2(c.x, c.y - rad), pos2(c.x, c.y + rad)], theme::strich(ppp, theme::OLED_GRID));
    p.circle_stroke(c, rad, theme::strich(ppp, theme::oled_bezel()));
    if !umgangen {
        let amp = ((l.max(r) * 1.4).clamp(0.18, 1.0)) * rad;
        let seit = if mono { 0.05 } else { ((1.0 - korr.clamp(-1.0, 1.0)) * 0.5 * breite.clamp(0.0, 2.0)).clamp(0.08, 1.0) } * amp;
        let mut pts = Vec::with_capacity(25);
        for i in 0..=24 {
            let t = i as f32 / 24.0 * std::f32::consts::TAU;
            let x = c.x + (t.sin() * seit).clamp(-rad, rad);
            let y = c.y - (t.cos() * amp * 0.85).clamp(-rad, rad);
            pts.push(pos2(x, y));
        }
        p.add(egui::Shape::closed_line(pts, egui::Stroke::new(1.2, theme::akzent())));
    }
    crate::malen::rahmen(p, rect, theme::RADIUS_S, theme::oled_bezel());
}

fn korr_farbe(k: f32) -> Color32 {
    if k < -0.05 {
        theme::red()
    } else if k < 0.2 {
        theme::amber()
    } else {
        theme::green()
    }
}

fn korrelation_zeichnen(p: &egui::Painter, rect: Rect, korr: f32, umgangen: bool) {
    let ppp = p.pixels_per_point();
    p.rect_filled(rect, theme::ecke_s(), theme::oled());
    let cx = theme::snap(rect.center().x, ppp);
    p.line_segment([pos2(cx, rect.top()), pos2(cx, rect.bottom())], theme::strich(ppp, theme::oled_bezel()));
    if !umgangen {
        let k = korr.clamp(-1.0, 1.0);
        let x = cx + k * (rect.width() * 0.5);
        let (x0, x1) = if x >= cx { (cx, x) } else { (x, cx) };
        if (x1 - x0) >= 1.0 {
            let f = Rect::from_x_y_ranges(x0..=x1, (rect.top() + 1.0)..=(rect.bottom() - 1.0));
            p.rect_filled(f, theme::ecke_s(), korr_farbe(k));
        }
    }
    crate::malen::rahmen(p, rect, theme::RADIUS_S, theme::oled_bezel());
}

fn pegel_zeichnen(p: &egui::Painter, rect: Rect, l: f32, r: f32, umgangen: bool) {
    let bereich = Rect::from_min_max(pos2(rect.left() + theme::abstand::XXS, rect.top() + theme::abstand::XL), pos2(rect.right() - theme::abstand::XXS, rect.bottom()));
    let b = ((bereich.width() - theme::abstand::XS) * 0.5).max(6.0);
    for (i, (label, val)) in [("L", l), ("R", r)].into_iter().enumerate() {
        let col = Rect::from_min_size(pos2(bereich.left() + i as f32 * (b + theme::abstand::XS), bereich.top()), vec2(b, bereich.height()));
        p.text(pos2(col.center().x, rect.top() + 6.0), Align2::CENTER_CENTER, label, theme::schrift(theme::FS_KLEIN), theme::t_3());
        let anteil = if umgangen { 0.0 } else { widgets::pegel_anteil(widgets::lin_zu_db(val)) };
        widgets::pegel_senkrecht(p, col, anteil, 0.0);
    }
}

/// Vollständig bedienbare Form im Geräte-Bereich (OSY-118).
pub fn kurz(ui: &mut Ui, rect: Rect, w: &mut WerkzeugEinstellung, u: &Umfeld) {
    inhalt(ui, rect, w, u, 0.0, "osynth-werkzeug-kurz");
}
