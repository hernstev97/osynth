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
/// Breite der Kurzfassung in der Geräte-Kette
pub const KURZ_BREITE: f32 = 224.0;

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
    let gesamt = ui.max_rect();
    let p = ui.painter().clone();
    let id = Id::unique(("osynth-werkzeug", u.plugin_id));
    let stand = pegel_lesen(ui.ctx(), u);

    let pad = theme::abstand::XL;
    let meter_b = 32.0;
    let inhalt = Rect::from_min_max(pos2(gesamt.left() + pad, gesamt.top() + pad), pos2(gesamt.right() - pad - meter_b - theme::abstand::L, gesamt.bottom() - pad));
    let meter_r = Rect::from_min_max(pos2(inhalt.right() + theme::abstand::L, inhalt.top()), pos2(gesamt.right() - pad, inhalt.bottom()));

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
            farbe: theme::AMBER,
            zweipolig: true,
            gedimmt: u.umgangen,
            ersatz: gain_txt.as_deref(),
        },
    );
    if let Some(v) = a_gain.neu {
        w.gain_db = v;
    }

    let breite_b = werkzeug_param::bereich(werkzeug_param::BREITE).unwrap();
    let r_breite = Rect::from_min_size(pos2(inhalt.left() + spalte + 8.0, y0), vec2(spalte, REGLER_H));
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
            farbe: theme::KNOB_VALUE,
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
    let r_bal = Rect::from_min_size(pos2(inhalt.left() + 2.0 * (spalte + 8.0), y0), vec2(spalte, REGLER_H));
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
            farbe: theme::KNOB_VALUE,
            zweipolig: true,
            gedimmt: u.umgangen,
            ersatz: Some(&bal_txt),
        },
    );
    if let Some(v) = a_bal.neu {
        w.balance = v;
    }

    // Trennlinie
    let y_linie1 = y0 + REGLER_H + theme::abstand::L;
    widgets::linie_h(&p, inhalt.left(), inhalt.right(), y_linie1, theme::HAIR);

    // 2. Schalter-Zeile: Mono, Ø L, Ø R, L ↔ R, DC
    let y1 = y_linie1 + theme::abstand::L;
    let gap = theme::abstand::S;
    let knopf_b = (inhalt.width() - 4.0 * gap) / 5.0;
    let k = |i: usize| Rect::from_min_size(pos2(inhalt.left() + i as f32 * (knopf_b + gap), y1), vec2(knopf_b, FELD_H));
    auto_schalter(ui, k(0), id.with("mono"), "Mono", "Mono", u, werkzeug_param::MONO, &mut w.mono);
    auto_schalter(ui, k(1), id.with("phase_l"), "Ø L", "Phase Links umkehren", u, werkzeug_param::PHASE_L, &mut w.phase_l);
    auto_schalter(ui, k(2), id.with("phase_r"), "Ø R", "Phase Rechts umkehren", u, werkzeug_param::PHASE_R, &mut w.phase_r);
    auto_schalter(ui, k(3), id.with("tausch"), "L ↔ R", "Links und Rechts tauschen", u, werkzeug_param::TAUSCH, &mut w.tausch);
    auto_schalter(ui, k(4), id.with("dc"), "DC", "DC-Filter (5 Hz)", u, werkzeug_param::DC_FILTER, &mut w.dc_filter);

    // 3. Bass-Mono Zeile
    let y2 = y1 + FELD_H + theme::abstand::L;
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
            farbe: theme::AKZENT,
            zweipolig: false,
            gedimmt: u.umgangen || !w.bass_mono,
            ersatz: None,
        },
    );
    if let Some(v) = a_hz.neu {
        w.bass_mono_hz = v;
    }

    // 4. Phasenkorrelations-Anzeige unten
    let y_linie2 = (inhalt.bottom() - 32.0).max(y2 + REGLER_H + theme::abstand::M);
    widgets::linie_h(&p, inhalt.left(), inhalt.right(), y_linie2, theme::HAIR);
    let korr_y = y_linie2 + theme::abstand::M;
    p.text(pos2(inhalt.left(), korr_y + 6.0), Align2::LEFT_CENTER, "Korrelation", theme::schrift(theme::FS_NEBEN), theme::T_3);
    let korr_val = if u.umgangen { 0.0 } else { stand.korr };
    let korr_text = if korr_val > 0.005 {
        format!("+{}", theme::zahl(korr_val as f64, 2))
    } else {
        theme::zahl(korr_val as f64, 2)
    };
    p.text(pos2(inhalt.right(), korr_y + 6.0), Align2::RIGHT_CENTER, &korr_text, theme::schrift_medium(theme::FS_NEBEN), korr_farbe(korr_val));
    let balken = Rect::from_min_max(pos2(inhalt.left(), korr_y + theme::abstand::XL), pos2(inhalt.right(), inhalt.bottom()));
    korrelation_zeichnen(&p, balken, korr_val, u.umgangen);

    // 5. Ausgangspegel L/R rechts (einheitliche grün/gelb/rot-Stufen wie im Mixer)
    pegel_zeichnen(&p, meter_r, stand.l, stand.r, u.umgangen);
}

fn korr_farbe(k: f32) -> Color32 {
    if k < -0.05 {
        theme::RED
    } else if k < 0.2 {
        theme::AMBER
    } else {
        theme::GREEN
    }
}

fn korrelation_zeichnen(p: &egui::Painter, rect: Rect, korr: f32, umgangen: bool) {
    let ppp = p.pixels_per_point();
    p.rect_filled(rect, theme::ecke_s(), theme::WELL);
    let cx = theme::snap(rect.center().x, ppp);
    p.line_segment([pos2(cx, rect.top()), pos2(cx, rect.bottom())], theme::strich(ppp, theme::HAIR));
    if !umgangen {
        let k = korr.clamp(-1.0, 1.0);
        let x = cx + k * (rect.width() * 0.5);
        let (x0, x1) = if x >= cx { (cx, x) } else { (x, cx) };
        if (x1 - x0) >= 1.0 {
            let f = Rect::from_x_y_ranges(x0..=x1, (rect.top() + 1.0)..=(rect.bottom() - 1.0));
            p.rect_filled(f, theme::ecke_s(), korr_farbe(k));
        }
    }
}

fn pegel_zeichnen(p: &egui::Painter, rect: Rect, l: f32, r: f32, umgangen: bool) {
    let bereich = Rect::from_min_max(pos2(rect.left() + theme::abstand::XXS, rect.top() + theme::abstand::XL), pos2(rect.right() - theme::abstand::XXS, rect.bottom()));
    let b = ((bereich.width() - theme::abstand::XS) * 0.5).max(6.0);
    for (i, (label, val)) in [("L", l), ("R", r)].into_iter().enumerate() {
        let col = Rect::from_min_size(pos2(bereich.left() + i as f32 * (b + theme::abstand::XS), bereich.top()), vec2(b, bereich.height()));
        p.text(pos2(col.center().x, rect.top() + 6.0), Align2::CENTER_CENTER, label, theme::schrift(theme::FS_KLEIN), theme::T_3);
        let anteil = if umgangen { 0.0 } else { widgets::pegel_anteil(widgets::lin_zu_db(val)) };
        widgets::pegel_senkrecht(p, col, anteil, 0.0);
    }
}

/// Kurzfassung in der Geräte-Kette.
pub fn kurz(ui: &mut Ui, rect: Rect, w: &mut WerkzeugEinstellung, u: &Umfeld) {
    let p = ui.painter().clone();
    let stand = pegel_lesen(ui.ctx(), u);
    let r = rect.shrink2(vec2(theme::abstand::M, theme::abstand::S));
    if r.height() < 36.0 {
        return;
    }

    let gain_txt = gain_ersatz(w.gain_db).unwrap_or_else(|| format!("{} dB", theme::zahl(w.gain_db, 1)));
    let breite_txt = if w.mono { "Mono".into() } else { format!("{} %", theme::zahl(w.breite * 100.0, 0)) };
    let farbe = if u.umgangen { theme::T_3 } else { theme::T_HI };

    p.text(pos2(r.left(), r.top() + 7.0), Align2::LEFT_CENTER, "Gain", theme::schrift(theme::FS_KLEIN), theme::T_3);
    p.text(pos2(r.right(), r.top() + 7.0), Align2::RIGHT_CENTER, &gain_txt, theme::schrift_semibold(theme::FS_TEXT), farbe);

    p.text(pos2(r.left(), r.top() + 25.0), Align2::LEFT_CENTER, "Breite", theme::schrift(theme::FS_KLEIN), theme::T_3);
    p.text(pos2(r.right(), r.top() + 25.0), Align2::RIGHT_CENTER, &breite_txt, theme::schrift_medium(theme::FS_NEBEN), if u.umgangen { theme::T_3 } else { theme::T });

    // Aktive Schalter-Abzeichen
    let mut badges: Vec<&'static str> = Vec::new();
    if w.phase_l {
        badges.push("ØL");
    }
    if w.phase_r {
        badges.push("ØR");
    }
    if w.tausch {
        badges.push("L↔R");
    }
    if w.bass_mono {
        badges.push("BM");
    }
    if w.dc_filter {
        badges.push("DC");
    }
    let badge_text = if badges.is_empty() { "Neutral".to_string() } else { badges.join(" · ") };
    p.text(pos2(r.left(), r.top() + 44.0), Align2::LEFT_CENTER, &badge_text, theme::schrift(theme::FS_KLEIN), if badges.is_empty() || u.umgangen { theme::T_3 } else { theme::AKZENT });

    // Mini-Korrelation unten
    let balken = Rect::from_min_max(pos2(r.left(), r.bottom() - theme::abstand::M), pos2(r.right(), r.bottom()));
    korrelation_zeichnen(&p, balken, stand.korr, u.umgangen);
}
