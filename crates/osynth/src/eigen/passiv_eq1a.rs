//! Oberfläche von OSYNTH Passiv-EQ 1A (`OSY-232`): authentische 1:1-Hardware-Frontplatte in
//! tiefem Stahlblau-Anthrazit (`PlattenStil::STAHLBLAU`), 4 verchromte Eckschrauben,
//! massive schwarze Bakelit-Potis (`BakelitMassiv`), elfenbeinfarbene gestufte `Chickenhead`-
//! Frequenzwahlschalter (`20/30/60/100 Hz`, `3–16 kHz`, `5/10/20 kHz`), verchromter
//! `EQ EIN/AUS`-Kippschalter (Röhren-/Übertrager-Stufe bleibt bei `EQ AUS` aktiv!) und
//! glühendes rotes Glas-Juwel (`LampeArt::JuwelRot`).
//!
//! Darunter liegt die dezente, einheitliche OSYNTH-Utility-Leiste (`Röhre Aus/Warm/Heiß`,
//! `Stereo / M / S`, `Mix`, `Ausgang` + kompakte Mini-Kurven-Vorschau), die sich nahtlos an
//! `Nacht-Alu` und `Alu-Hell` anpasst. Streng **0-Hz-Idle**.
use super::bedien::{self, ReglerDaten};
use super::{Umfeld, kurve};
use crate::analog_rack::{self, LampeArt, PlattenStil, PotiArt, PotiOpt};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_geraete::passiv_eq1a::frequenzgang_db;
use osynth_modell::passiv_eq1a::{
    PASSIV_EQ1A_WERKS_GRUPPEN, PASSIV_EQ1A_WERKS_PRESETS, PassivAttenFreq, PassivEq1aEinstellung,
    PassivHighFreq, PassivKanalModus, PassivLowFreq, PassivRoehreModus, passiv_eq1a_param,
    passiv_eq1a_werks_preset,
};
use std::sync::atomic::Ordering;

/// Grundgröße des großen Detail-Popout-Fensters (ohne Fensterkopf).
pub const GRUNDGROESSE: egui::Vec2 = vec2(860.0, 368.0);
/// Mindestgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const MINDESTGROESSE: egui::Vec2 = vec2(700.0, 320.0);
/// Breite im Geräte-Rack (`D`, direkt vollständig bedienbar).
pub const KURZ_BREITE: f32 = 420.0;

fn live_aktiv(ctx: &egui::Context, u: &Umfeld) -> f32 {
    let Some(g) = u.geteilt else {
        return 0.0;
    };
    let aktiv = !u.umgangen && g.anzeige.passiv_eq1a.aktiv.load(Ordering::Relaxed);
    let satt = if u.umgangen { 0.0 } else { g.anzeige.passiv_eq1a.saettigung.lesen() };
    let _ = g.anzeige.passiv_eq1a.aus_spitze.tauschen(0.0);
    if aktiv {
        ctx.request_repaint();
    }
    satt
}

fn preset_kurz_anzeige(e: &PassivEq1aEinstellung) -> String {
    if e.preset_name.is_empty() {
        "Eigenes Preset".to_string()
    } else {
        PASSIV_EQ1A_WERKS_PRESETS
            .iter()
            .find(|p| p.name == e.preset_name)
            .map(|p| p.kurz.to_string())
            .unwrap_or_else(|| e.preset_name.clone())
    }
}

fn preset_weiterschalten(e: &mut PassivEq1aEinstellung, schritt: i32) {
    let n = PASSIV_EQ1A_WERKS_PRESETS.len() as i32;
    let idx = PASSIV_EQ1A_WERKS_PRESETS.iter().position(|p| p.name == e.preset_name).map(|i| i as i32).unwrap_or(0);
    let neu_idx = (idx + schritt).rem_euclid(n) as usize;
    if let Some(neu) = passiv_eq1a_werks_preset(PASSIV_EQ1A_WERKS_PRESETS[neu_idx].name) {
        *e = neu;
    }
}

fn preset_zeile_platte(ui: &mut Ui, rect: Rect, id: Id, e: &mut PassivEq1aEinstellung, stil: &PlattenStil) {
    let btn_b = 20.0;
    let gap = 3.0;
    let r_prev = Rect::from_min_size(rect.min, vec2(btn_b, rect.height()));
    let r_next = Rect::from_min_size(pos2(rect.right() - btn_b, rect.top()), vec2(btn_b, rect.height()));
    let r_mid = Rect::from_min_max(pos2(r_prev.right() + gap, rect.top()), pos2(r_next.left() - gap, rect.bottom()));

    if analog_rack::metall_knopf(ui, r_prev, id.with("prev"), "‹", "Vorheriges Passiv-EQ Preset", false, stil).clicked() {
        preset_weiterschalten(e, -1);
    }
    if analog_rack::metall_knopf(ui, r_next, id.with("next"), "›", "Nächstes Passiv-EQ Preset", false, stil).clicked() {
        preset_weiterschalten(e, 1);
    }

    let resp = ui.interact(r_mid, id.with("menu"), Sense::click());
    let anzeige = preset_kurz_anzeige(e);
    let label = format!("Passiv-EQ 1A Preset: {anzeige}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &label));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let p = ui.painter();
    let cr = CornerRadius::same(3);
    let bg = if offen || resp.hovered() { Color32::from_rgb(0x16, 0x22, 0x30) } else { Color32::from_rgb(0x0d, 0x15, 0x1f) };
    let rand = if offen { stil.akzent } else { Color32::from_white_alpha(58) };
    p.rect_filled(r_mid, cr, bg);
    p.rect_stroke(r_mid, cr, Stroke::new(1.0, rand), StrokeKind::Inside);
    let pfeil = Rect::from_center_size(pos2(r_mid.right() - 10.0, r_mid.center().y), vec2(theme::ICON_S, theme::ICON_S));
    widgets::text_gekuerzt(
        p,
        Rect::from_x_y_ranges(r_mid.left() + 6.0..=pfeil.left() - 3.0, r_mid.y_range()),
        Align2::LEFT_CENTER,
        &anzeige,
        theme::schrift_semibold(theme::FS_KLEIN),
        Color32::from_rgb(0xf4, 0xf0, 0xe6),
    );
    widgets::icon(p, pfeil, widgets::Icon::Pfeil, Color32::from_rgb(0xc6, 0xc2, 0xb8));

    let aktiv_name = e.preset_name.clone();
    let eintraege: Vec<bedien::PresetEintrag<'static>> = PASSIV_EQ1A_WERKS_PRESETS
        .iter()
        .map(|p| bedien::PresetEintrag { name: p.name, gruppe: p.gruppe, kurz: p.kurz })
        .collect();
    let titel = format!("Passiv-EQ 1A Presets ({})", PASSIV_EQ1A_WERKS_PRESETS.len());
    if let Some(name) = bedien::kategorie_preset_popup(&resp, id.with("popup"), &titel, &PASSIV_EQ1A_WERKS_GRUPPEN, &eintraege, &aktiv_name)
        && let Some(neu) = passiv_eq1a_werks_preset(name)
    {
        *e = neu;
    }
}

#[allow(clippy::too_many_arguments)]
fn bakelit_poti(
    ui: &mut Ui,
    mitte: Pos2,
    r: f32,
    id: Id,
    u: &Umfeld,
    e: &mut PassivEq1aEinstellung,
    param_id: u32,
    aufdruck: &str,
    wert_text: impl Fn(f64) -> String,
    stil: &PlattenStil,
    gedimmt: bool,
    kapsel_b: f32,
) {
    let ctx = ui.ctx().clone();
    let b = passiv_eq1a_param::bereich(param_id).unwrap();
    let modell = e.wert(param_id).unwrap_or(b.standard);
    let gezeigt = super::zeigen(&ctx, u.plugin_id, param_id, b.normiert(modell));
    let mut norm = gezeigt;
    let info_wert = b.wert(gezeigt);
    let hit = Rect::from_center_size(mitte, vec2(r * 2.4, r * 2.4));
    let mut opt = PotiOpt::neu(stil);
    opt.gedimmt = gedimmt || u.umgangen;
    opt.striche = 11;
    let name = passiv_eq1a_param::name(param_id).unwrap_or(aufdruck);
    let resp = analog_rack::hardware_poti(
        ui,
        hit,
        mitte,
        r,
        id.with(("poti", param_id)),
        name,
        info_wert,
        &mut norm,
        b.normiert(b.standard),
        PotiArt::BakelitMassiv,
        &opt,
    );
    if !opt.gedimmt {
        if (norm - gezeigt).abs() > 1e-12 {
            e.setzen(param_id, b.wert(norm));
            e.preset_name.clear();
            super::bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, norm);
        } else if resp.dragged() || resp.drag_stopped() {
            super::bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, gezeigt);
        }
    }
    let p = ui.painter();
    let gross = r >= 20.0;
    let lbl_y = mitte.y - r - if gross { 14.0 } else { 9.0 };
    analog_rack::siebdruck(p, pos2(mitte.x, lbl_y), Align2::CENTER_CENTER, aufdruck, gross, stil, opt.gedimmt);
    let val_y = mitte.y + r + if gross { 13.0 } else { 8.5 };
    let kapsel = Rect::from_center_size(pos2(mitte.x, val_y), vec2(kapsel_b, if gross { 14.5 } else { 12.5 }));
    let akz = if !opt.gedimmt && b.wert(norm) > 0.05 && param_id != passiv_eq1a_param::BANDWIDTH {
        Some(stil.akzent)
    } else {
        None
    };
    analog_rack::wert_kapsel(p, kapsel, &wert_text(b.wert(norm)), akz, stil);
}

/// Kompakte OLED-Mini-Kurve in der Utility-Leiste (zeigt den gekoppelten Passiv-Trick auf einen Blick).
fn mini_kurve(p: &egui::Painter, rect: Rect, e: &PassivEq1aEinstellung, umgangen: bool, ppp: f32) {
    analog_rack::glas_feld(p, rect);
    let innen = rect.shrink2(vec2(3.0, 3.0));
    if innen.width() < 24.0 || innen.height() < 12.0 {
        return;
    }
    let pc = p.with_clip_rect(innen.intersect(p.clip_rect()));
    let y0 = innen.center().y;
    pc.line_segment([pos2(innen.left(), y0), pos2(innen.right(), y0)], Stroke::new(0.7, Color32::from_white_alpha(38)));
    let n = 44usize;
    let f_min = 20.0f64;
    let f_max = 20_000.0f64;
    let span_ln = (f_max / f_min).ln();
    let mut e_kurve = e.clone();
    e_kurve.ausgang_db = 0.0;
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let hz = f_min * (t * span_ln).exp();
            let g = frequenzgang_db(&e_kurve, hz, 48_000.0).clamp(-16.0, 16.0);
            let x = innen.left() + t as f32 * innen.width();
            let y = y0 - (g as f32 / 16.0) * (innen.height() * 0.45);
            pos2(x, y)
        })
        .collect();
    let col = if umgangen {
        theme::t_3()
    } else if !e.eq_ein {
        theme::amber()
    } else {
        Color32::from_rgb(0xe8, 0xa8, 0x38)
    };
    kurve::linie(&pc, &pts, theme::linie_stark(ppp), col);
}

/// Einheitliche, dezente OSYNTH-Utility-Leiste unter der 1:1-Frontplatte (`Nacht-Alu` & `Alu-Hell`).
fn utility_leiste(ui: &mut Ui, rect: Rect, id: Id, e: &mut PassivEq1aEinstellung, u: &Umfeld, satt: f32) {
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();
    p.rect_filled(rect, 0.0, theme::head());
    widgets::linie_h(&p, rect.left(), rect.right(), rect.top() + theme::linie(ppp) * 0.5, theme::line());

    let innen = rect.shrink2(vec2(theme::abstand::L, theme::abstand::XS));
    if innen.width() < 280.0 || innen.height() < 24.0 {
        return;
    }
    let ctx = ui.ctx().clone();
    let gap = theme::abstand::M;
    let mut x = innen.left();
    let pill_y = innen.center().y - theme::H_M * 0.5;

    // 1. Röhre (Aus / Warm / Heiß)
    let r_lbl_b = 46.0;
    ui.painter().text(pos2(x, innen.center().y), Align2::LEFT_CENTER, "Röhre", theme::schrift_semibold(theme::FS_KLEIN), theme::t_2());
    x += r_lbl_b;
    let roehre_b = 148.0;
    let b_ro = passiv_eq1a_param::bereich(passiv_eq1a_param::ROEHRE).unwrap();
    let ro_g = super::zeigen(&ctx, u.plugin_id, passiv_eq1a_param::ROEHRE, b_ro.normiert(e.roehre as u8 as f64));
    let ro_idx = b_ro.wert(ro_g).round() as usize;
    let sb_r = (roehre_b - 4.0) / 3.0;
    for (i, m) in PassivRoehreModus::ALLE.into_iter().enumerate() {
        let br = Rect::from_min_size(pos2(x + i as f32 * (sb_r + 2.0), pill_y), vec2(sb_r, theme::H_M));
        let aktiv = i == ro_idx;
        let resp = ui.interact(br, id.with(("roehre", i)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, aktiv, format!("Röhre {}", m.name())));
        let p = ui.painter();
        let bg = if aktiv { theme::ctl_hi() } else if resp.hovered() { theme::ctl_hover() } else { theme::ctl() };
        let akz = match m {
            PassivRoehreModus::Aus => theme::t_2(),
            PassivRoehreModus::Warm => theme::amber(),
            PassivRoehreModus::Heiss => theme::akzent(),
        };
        p.rect_filled(br, theme::ecke_s(), bg);
        p.rect_stroke(br, theme::ecke_s(), theme::strich(ppp, if aktiv { akz } else { theme::hair() }), StrokeKind::Inside);
        widgets::text_gekuerzt(p, br, Align2::CENTER_CENTER, m.name(), theme::schrift_semibold(theme::FS_KLEIN), if aktiv { theme::t_hi() } else { theme::t_2() });
        if resp.clicked() && !u.umgangen {
            e.roehre = m;
            e.preset_name.clear();
            super::bedient(&ctx, &resp, u.plugin_id, passiv_eq1a_param::ROEHRE, ro_g, b_ro.normiert(i as f64));
        }
    }
    x += roehre_b + gap;

    // 2. Kanal (L/R | M | S)
    let kanal_b = 104.0;
    let b_ka = passiv_eq1a_param::bereich(passiv_eq1a_param::KANAL).unwrap();
    let ka_g = super::zeigen(&ctx, u.plugin_id, passiv_eq1a_param::KANAL, b_ka.normiert(e.kanal as u8 as f64));
    let ka_idx = b_ka.wert(ka_g).round() as usize;
    let sb_k = (kanal_b - 4.0) / 3.0;
    for (i, k) in PassivKanalModus::ALLE.into_iter().enumerate() {
        let br = Rect::from_min_size(pos2(x + i as f32 * (sb_k + 2.0), pill_y), vec2(sb_k, theme::H_M));
        let aktiv = i == ka_idx;
        let resp = ui.interact(br, id.with(("kanal", i)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, aktiv, format!("Kanal {}", k.name())));
        let p = ui.painter();
        let bg = if aktiv { theme::ctl_hi() } else if resp.hovered() { theme::ctl_hover() } else { theme::ctl() };
        p.rect_filled(br, theme::ecke_s(), bg);
        p.rect_stroke(br, theme::ecke_s(), theme::strich(ppp, if aktiv { theme::akzent() } else { theme::hair() }), StrokeKind::Inside);
        widgets::text_gekuerzt(p, br, Align2::CENTER_CENTER, k.kurz(), theme::schrift_semibold(theme::FS_KLEIN), if aktiv { theme::t_hi() } else { theme::t_2() });
        if resp.clicked() && !u.umgangen {
            e.kanal = k;
            e.preset_name.clear();
            super::bedient(&ctx, &resp, u.plugin_id, passiv_eq1a_param::KANAL, ka_g, b_ka.normiert(i as f64));
        }
    }
    x += kanal_b + gap;

    // 3. Rechts: Mini-EQ-Kurve (zeigt Boost+Atten-Dip!) + Mix & Ausgang dazwischen
    let kurve_b = 112.0;
    let kurve_r = Rect::from_min_size(pos2(innen.right() - kurve_b, innen.center().y - 16.0), vec2(kurve_b, 32.0));
    mini_kurve(ui.painter(), kurve_r, e, u.umgangen, ppp);
    // Kleine Sättigungs-LED links neben der Kurve
    if e.roehre != PassivRoehreModus::Aus && !u.umgangen {
        let led_c = pos2(kurve_r.left() - 10.0, innen.center().y);
        let col = if e.roehre == PassivRoehreModus::Heiss { theme::akzent() } else { theme::amber() };
        let hell = (0.35 + satt * 0.65).clamp(0.35, 1.0);
        ui.painter().circle_filled(led_c, 3.5, col.gamma_multiply(hell));
    }

    let rest = (kurve_r.left() - 22.0 - x).max(160.0);
    let reg_b = ((rest - gap) * 0.5).clamp(80.0, 145.0);
    let ry = innen.center().y - bedien::REGLER_H * 0.5;
    for (idx, (pid, lbl, bip)) in [(passiv_eq1a_param::MIX, "Mix", false), (passiv_eq1a_param::AUSGANG_DB, "Ausgang", true)].into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(x + idx as f32 * (reg_b + gap), ry), vec2(reg_b, bedien::REGLER_H));
        let b = passiv_eq1a_param::bereich(pid).unwrap();
        let ans = bedien::regler(
            ui,
            r,
            id.with(("util", pid)),
            &ReglerDaten {
                plugin_id: u.plugin_id,
                param_id: pid,
                name: lbl,
                hilfe: passiv_eq1a_param::name(pid).unwrap_or(lbl),
                bereich: b,
                modell: e.wert(pid).unwrap_or(b.standard),
                farbe: theme::akzent(),
                zweipolig: bip,
                gedimmt: u.umgangen,
                ersatz: None,
            },
        );
        if let Some(neu) = ans.neu {
            e.setzen(pid, neu);
            e.preset_name.clear();
        }
    }
}

/// Großes Detail-Popout-Fenster von OSYNTH Passiv-EQ 1A (`Nacht-Alu` & `Alu-Hell`).
pub fn fenster(ui: &mut Ui, e: &mut PassivEq1aEinstellung, u: &Umfeld) {
    let gesamt = ui.max_rect();
    let id = Id::unique(("osynth-passiv-eq1a-fenster", u.plugin_id));
    let ctx = ui.ctx().clone();
    let stil = PlattenStil::STAHLBLAU;
    let satt = live_aktiv(&ctx, u);

    let util_h = 50.0;
    let platte = Rect::from_min_max(gesamt.min, pos2(gesamt.right(), (gesamt.bottom() - util_h).max(gesamt.top() + 200.0)));
    let util_r = Rect::from_min_max(pos2(gesamt.left(), platte.bottom()), gesamt.max);

    // 1. Authentische 1:1-Frontplatte in Stahlblau-Anthrazit + 4 verchromte Eckschrauben
    let p = ui.painter().clone();
    analog_rack::frontplatte(&p, &ctx, platte, &stil);
    analog_rack::schrauben_ecken(&p, &ctx, platte, 13.0, 4.4);

    let innen = platte.shrink2(vec2(26.0, 14.0));
    if innen.width() < 320.0 || innen.height() < 160.0 {
        return;
    }

    // 2. Kopfzeile auf der Frontplatte: Marken-Siebdruck | Preset-Browser | Programm-EQ-Aufdruck
    let kopf_y = innen.top() + 11.0;
    p.text(pos2(innen.left(), kopf_y), Align2::LEFT_CENTER, "OSYNTH  PASSIV-EQ 1A", theme::schrift_bold(12.5), stil.tinte);
    p.text(pos2(innen.right(), kopf_y), Align2::RIGHT_CENTER, "PROGRAMM-EQUALIZER", theme::schrift_semibold(9.5), stil.tinte_sub);
    let preset_b = (innen.width() * 0.34).clamp(195.0, 270.0);
    let preset_r = Rect::from_center_size(pos2(innen.center().x, kopf_y), vec2(preset_b, 22.0));
    preset_zeile_platte(ui, preset_r, id.with("preset"), e, &stil);

    let y_linie = innen.top() + 28.0;
    let linie_col = Color32::from_white_alpha(46);
    p.line_segment([pos2(innen.left(), y_linie), pos2(innen.right(), y_linie)], Stroke::new(1.0, linie_col));

    // 3. Drei klassische Sektionen (Tiefen | Höhen-Boost | Höhen-Cut & EQ-Schalter)
    let haupt = Rect::from_min_max(pos2(innen.left(), y_linie + 8.0), pos2(innen.right(), innen.bottom() - 2.0));
    let x_div1 = haupt.left() + haupt.width() * 0.34;
    let x_div2 = haupt.left() + haupt.width() * 0.69;
    p.line_segment([pos2(x_div1, haupt.top() + 4.0), pos2(x_div1, haupt.bottom() - 4.0)], Stroke::new(1.0, linie_col));
    p.line_segment([pos2(x_div2, haupt.top() + 4.0), pos2(x_div2, haupt.bottom() - 4.0)], Stroke::new(1.0, linie_col));

    let eq_gedimmt = !e.eq_ein;
    let sec_y = haupt.top() + 7.0;
    let poti_y = haupt.top() + haupt.height() * 0.34;
    let ch_y = haupt.bottom() - 34.0;
    let poti_r = (haupt.height() * 0.125).clamp(21.0, 27.0);
    let ch_r = (haupt.height() * 0.068).clamp(12.0, 15.0);

    // --- SEKTION 1: TIEFEN (LOW) ---
    let s1 = Rect::from_min_max(haupt.min, pos2(x_div1 - 8.0, haupt.bottom()));
    analog_rack::siebdruck(&p, pos2(s1.center().x, sec_y), Align2::CENTER_CENTER, "TIEFEN · LOW", true, &stil, eq_gedimmt || u.umgangen);
    bakelit_poti(
        ui,
        pos2(s1.left() + s1.width() * 0.27, poti_y),
        poti_r,
        id,
        u,
        e,
        passiv_eq1a_param::LOW_BOOST,
        "BOOST",
        |v| theme::zahl(v, 1),
        &stil,
        eq_gedimmt,
        62.0,
    );
    bakelit_poti(
        ui,
        pos2(s1.left() + s1.width() * 0.73, poti_y),
        poti_r,
        id,
        u,
        e,
        passiv_eq1a_param::LOW_ATTEN,
        "ATTEN",
        |v| theme::zahl(v, 1),
        &stil,
        eq_gedimmt,
        62.0,
    );
    let b_lf = passiv_eq1a_param::bereich(passiv_eq1a_param::LOW_FREQ).unwrap();
    let lf_g = super::zeigen(&ctx, u.plugin_id, passiv_eq1a_param::LOW_FREQ, b_lf.normiert(e.low_freq as u8 as f64));
    let lf_idx = b_lf.wert(lf_g).round() as usize;
    if let Some(i) = analog_rack::chickenhead_auswahl(
        ui,
        pos2(s1.center().x, ch_y),
        ch_r,
        id.with("low-freq"),
        "Low Freq",
        &PassivLowFreq::KURZ,
        &PassivLowFreq::NAMEN,
        lf_idx,
        2,
        &stil,
        eq_gedimmt || u.umgangen,
    ) {
        e.low_freq = PassivLowFreq::aus_index(i);
        e.preset_name.clear();
        super::bedient(&ctx, &ui.interact(Rect::from_center_size(pos2(s1.center().x, ch_y), vec2(2.0, 2.0)), id.with("lf-b"), Sense::hover()), u.plugin_id, passiv_eq1a_param::LOW_FREQ, lf_g, b_lf.normiert(i as f64));
    }
    analog_rack::siebdruck(ui.painter(), pos2(s1.center().x, haupt.bottom() - 6.0), Align2::CENTER_CENTER, "CPS / HZ", false, &stil, eq_gedimmt || u.umgangen);

    // --- SEKTION 2: HÖHEN BOOST (HIGH) ---
    let s2 = Rect::from_min_max(pos2(x_div1 + 8.0, haupt.top()), pos2(x_div2 - 8.0, haupt.bottom()));
    analog_rack::siebdruck(ui.painter(), pos2(s2.center().x, sec_y), Align2::CENTER_CENTER, "HÖHEN BOOST · HIGH", true, &stil, eq_gedimmt || u.umgangen);
    bakelit_poti(
        ui,
        pos2(s2.left() + s2.width() * 0.27, poti_y),
        poti_r,
        id,
        u,
        e,
        passiv_eq1a_param::BANDWIDTH,
        "BANDWIDTH",
        |v| {
            if v < 0.25 {
                "Scharf".to_string()
            } else if v > 0.75 {
                "Breit".to_string()
            } else {
                format!("{} %", theme::zahl(v * 100.0, 0))
            }
        },
        &stil,
        eq_gedimmt,
        66.0,
    );
    bakelit_poti(
        ui,
        pos2(s2.left() + s2.width() * 0.73, poti_y),
        poti_r,
        id,
        u,
        e,
        passiv_eq1a_param::HIGH_BOOST,
        "BOOST",
        |v| theme::zahl(v, 1),
        &stil,
        eq_gedimmt,
        62.0,
    );
    let b_hf = passiv_eq1a_param::bereich(passiv_eq1a_param::HIGH_FREQ).unwrap();
    let hf_g = super::zeigen(&ctx, u.plugin_id, passiv_eq1a_param::HIGH_FREQ, b_hf.normiert(e.high_freq as u8 as f64));
    let hf_idx = b_hf.wert(hf_g).round() as usize;
    if let Some(i) = analog_rack::chickenhead_auswahl(
        ui,
        pos2(s2.center().x, ch_y),
        ch_r,
        id.with("high-freq"),
        "High Freq",
        &PassivHighFreq::KURZ,
        &PassivHighFreq::NAMEN,
        hf_idx,
        3,
        &stil,
        eq_gedimmt || u.umgangen,
    ) {
        e.high_freq = PassivHighFreq::aus_index(i);
        e.preset_name.clear();
        super::bedient(&ctx, &ui.interact(Rect::from_center_size(pos2(s2.center().x, ch_y), vec2(2.0, 2.0)), id.with("hf-b"), Sense::hover()), u.plugin_id, passiv_eq1a_param::HIGH_FREQ, hf_g, b_hf.normiert(i as f64));
    }
    analog_rack::siebdruck(ui.painter(), pos2(s2.center().x, haupt.bottom() - 6.0), Align2::CENTER_CENTER, "KCS / KHZ", false, &stil, eq_gedimmt || u.umgangen);

    // --- SEKTION 3: HÖHEN CUT (ATTEN) + EQ EIN/AUS + JUWEL-PILOTLAMPE ---
    let s3 = Rect::from_min_max(pos2(x_div2 + 8.0, haupt.top()), haupt.max);
    analog_rack::siebdruck(ui.painter(), pos2(s3.center().x, sec_y), Align2::CENTER_CENTER, "HÖHEN CUT · EQ", true, &stil, u.umgangen);
    let att_x = s3.left() + s3.width() * 0.34;
    let sw_x = s3.left() + s3.width() * 0.78;

    bakelit_poti(
        ui,
        pos2(att_x, poti_y),
        poti_r,
        id,
        u,
        e,
        passiv_eq1a_param::HIGH_ATTEN,
        "ATTEN",
        |v| theme::zahl(v, 1),
        &stil,
        eq_gedimmt,
        62.0,
    );
    let b_af = passiv_eq1a_param::bereich(passiv_eq1a_param::ATTEN_FREQ).unwrap();
    let af_g = super::zeigen(&ctx, u.plugin_id, passiv_eq1a_param::ATTEN_FREQ, b_af.normiert(e.atten_freq as u8 as f64));
    let af_idx = b_af.wert(af_g).round() as usize;
    if let Some(i) = analog_rack::chickenhead_auswahl(
        ui,
        pos2(att_x, ch_y),
        ch_r,
        id.with("atten-freq"),
        "Atten Freq",
        &PassivAttenFreq::KURZ,
        &PassivAttenFreq::NAMEN,
        af_idx,
        1,
        &stil,
        eq_gedimmt || u.umgangen,
    ) {
        e.atten_freq = PassivAttenFreq::aus_index(i);
        e.preset_name.clear();
        super::bedient(&ctx, &ui.interact(Rect::from_center_size(pos2(att_x, ch_y), vec2(2.0, 2.0)), id.with("af-b"), Sense::hover()), u.plugin_id, passiv_eq1a_param::ATTEN_FREQ, af_g, b_af.normiert(i as f64));
    }
    analog_rack::siebdruck(ui.painter(), pos2(att_x, haupt.bottom() - 6.0), Align2::CENTER_CENTER, "ATTEN SEL", false, &stil, eq_gedimmt || u.umgangen);

    // Chrom-Kippschalter EQ EIN / RÖHRE + glühendes rotes Glas-Juwel darunter
    let eq_g = super::zeigen(&ctx, u.plugin_id, passiv_eq1a_param::EQ_EIN, if e.eq_ein { 1.0 } else { 0.0 });
    let eq_an = eq_g >= 0.5;
    let kr = analog_rack::kippschalter_platte(ui, pos2(sw_x, poti_y), id.with("eq-ein"), eq_an, "EQ EIN", "RÖHRE", &stil, "Passives EQ-Netzwerk ein/aus (Röhre bleibt aktiv)");
    if kr.clicked() && !u.umgangen {
        e.eq_ein = !eq_an;
        e.preset_name.clear();
        super::bedient(&ctx, &kr, u.plugin_id, passiv_eq1a_param::EQ_EIN, eq_g, if e.eq_ein { 1.0 } else { 0.0 });
    }
    analog_rack::pilot_lampe(ui.painter(), &ctx, pos2(sw_x, ch_y - 2.0), 10.0, LampeArt::JuwelRot, !u.umgangen);
    analog_rack::siebdruck(ui.painter(), pos2(sw_x, haupt.bottom() - 6.0), Align2::CENTER_CENTER, "POWER", false, &stil, u.umgangen);

    // 4. Dezente OSYNTH-Utility-Leiste unten (Röhre, L/R·M·S, Mix, Ausgang, Mini-Kurve)
    utility_leiste(ui, util_r, id.with("util"), e, u, satt);
}

/// Kompakte 1:1-Inline-Ansicht im Geräte-Rack (`D`, `KURZ_BREITE = 472 pt`).
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut PassivEq1aEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-passiv-eq1a-kurz", u.plugin_id));
    let ctx = ui.ctx().clone();
    let stil = PlattenStil::STAHLBLAU;
    let _ = live_aktiv(&ctx, u);

    let schild_h = if rect.height() >= 112.0 { 26.0 } else { 0.0 };
    let platte = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - schild_h));
    let schild = Rect::from_min_max(pos2(rect.left(), platte.bottom()), rect.max);

    let p = ui.painter().clone();
    analog_rack::frontplatte(&p, &ctx, platte, &stil);
    analog_rack::schrauben_ecken(&p, &ctx, platte, 8.5, 3.0);
    if schild_h > 0.0 {
        analog_rack::typenschild_band(&p, schild, &stil);
    }

    let innen = platte.shrink2(vec2(12.0, 4.0));
    if innen.width() < 220.0 || innen.height() < 86.0 {
        return;
    }

    // 1. Obere Zeile: Preset `< | ... | >`, EQ EIN/RÖHRE, Mini-Kurve, Juwel-Pilotlampe
    let top_h = 18.0;
    let top_y = innen.top() + 1.0;
    let preset_r = Rect::from_min_size(pos2(innen.left(), top_y), vec2((innen.width() * 0.45).clamp(150.0, 192.0), top_h));
    preset_zeile_platte(ui, preset_r, id.with("preset"), e, &stil);

    let eq_r = Rect::from_min_size(pos2(preset_r.right() + 5.0, top_y), vec2(56.0, top_h));
    let eq_g = super::zeigen(&ctx, u.plugin_id, passiv_eq1a_param::EQ_EIN, if e.eq_ein { 1.0 } else { 0.0 });
    let eq_an = eq_g >= 0.5;
    let er = analog_rack::metall_knopf(ui, eq_r, id.with("eq-ein"), if eq_an { "EQ EIN" } else { "RÖHRE" }, "EQ-Netzwerk ein/aus", eq_an, &stil);
    if er.clicked() && !u.umgangen {
        e.eq_ein = !eq_an;
        e.preset_name.clear();
        super::bedient(&ctx, &er, u.plugin_id, passiv_eq1a_param::EQ_EIN, eq_g, if e.eq_ein { 1.0 } else { 0.0 });
    }

    let mk_r = Rect::from_min_max(pos2(eq_r.right() + 5.0, top_y), pos2(innen.right() - 21.0, top_y + top_h));
    if mk_r.width() >= 40.0 {
        mini_kurve(ui.painter(), mk_r, e, u.umgangen, ui.pixels_per_point());
    }
    analog_rack::pilot_lampe(ui.painter(), &ctx, pos2(innen.right() - 8.5, top_y + top_h * 0.5), 5.6, LampeArt::JuwelRot, !u.umgangen);

    // 2. Kompakte 3-Sektionen-Hardware-Front: 5 Bakelit-Potis oben + 3 gestufte Frequenz-Kapseln unten
    let haupt = Rect::from_min_max(pos2(innen.left(), top_y + top_h + 3.0), pos2(innen.right(), innen.bottom() - 1.0));
    let freq_h = 18.5;
    let freq_y = haupt.bottom() - freq_h;
    let poti_zone = Rect::from_min_max(haupt.min, pos2(haupt.right(), freq_y - 4.0));

    let eq_dim = !e.eq_ein;
    let poti_r = ((poti_zone.height() - 34.0) * 0.5).clamp(11.0, 16.5);
    let cy = poti_zone.center().y;
    let col_b = poti_zone.width() / 5.0;
    let potis: [(u32, &str); 5] = [
        (passiv_eq1a_param::LOW_BOOST, "LO BST"),
        (passiv_eq1a_param::LOW_ATTEN, "LO ATT"),
        (passiv_eq1a_param::BANDWIDTH, "BW"),
        (passiv_eq1a_param::HIGH_BOOST, "HI BST"),
        (passiv_eq1a_param::HIGH_ATTEN, "HI ATT"),
    ];
    for (i, (pid, lbl)) in potis.into_iter().enumerate() {
        let cx = poti_zone.left() + (i as f32 + 0.5) * col_b;
        bakelit_poti(
            ui,
            pos2(cx, cy),
            poti_r,
            id,
            u,
            e,
            pid,
            lbl,
            |v| {
                if pid == passiv_eq1a_param::BANDWIDTH {
                    format!("{}%", theme::zahl(v * 100.0, 0))
                } else {
                    theme::zahl(v, 1)
                }
            },
            &stil,
            eq_dim,
            (col_b - 6.0).min(54.0),
        );
    }

    // 3 Frequenz-Wahlschalter exakt unter ihren Sektionen (Low 2 Spalten | High 2 Spalten | Atten 1 Spalte)
    let f_gap = 5.0;
    let r_lf = Rect::from_min_size(pos2(haupt.left(), freq_y), vec2(col_b * 2.0 - f_gap * 0.5, freq_h));
    let r_hf = Rect::from_min_size(pos2(r_lf.right() + f_gap, freq_y), vec2(col_b * 2.0 - f_gap, freq_h));
    let r_af = Rect::from_min_size(pos2(r_hf.right() + f_gap, freq_y), vec2((haupt.right() - r_hf.right() - f_gap).max(56.0), freq_h));

    if let Some(i) = analog_rack::schaltung_auswahl(ui, r_lf, id.with("in-lf"), "Low Freq", &PassivLowFreq::NAMEN, e.low_freq as usize, &stil)
        && !u.umgangen
    {
        e.low_freq = PassivLowFreq::aus_index(i);
        e.preset_name.clear();
    }
    if let Some(i) = analog_rack::schaltung_auswahl(ui, r_hf, id.with("in-hf"), "High Freq", &PassivHighFreq::NAMEN, e.high_freq as usize, &stil)
        && !u.umgangen
    {
        e.high_freq = PassivHighFreq::aus_index(i);
        e.preset_name.clear();
    }
    if let Some(i) = analog_rack::schaltung_auswahl(ui, r_af, id.with("in-af"), "Atten Freq", &PassivAttenFreq::NAMEN, e.atten_freq as usize, &stil)
        && !u.umgangen
    {
        e.atten_freq = PassivAttenFreq::aus_index(i);
        e.preset_name.clear();
    }

    // 3. Dunkles Utility-Typenschild unten (Röhre, Kanal, Mix, Ausgang)
    if schild_h <= 0.0 {
        return;
    }
    let s_in = schild.shrink2(vec2(8.0, 2.0));
    let gap = 4.0;
    let sb = (s_in.width() - 3.0 * gap) / 4.0;
    let mut sx = s_in.left();

    // Röhre Zyklus-Kapsel
    let rr = Rect::from_min_size(pos2(sx, s_in.top()), vec2(sb, s_in.height()));
    let r_resp = ui.interact(rr, id.with("in-roehre"), Sense::click());
    r_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Röhre: {}", e.roehre.name())));
    let p = ui.painter();
    let r_col = match e.roehre {
        PassivRoehreModus::Aus => Color32::from_rgb(0x13, 0x16, 0x1b),
        PassivRoehreModus::Warm => Color32::from_rgb(0x4b, 0x35, 0x14),
        PassivRoehreModus::Heiss => Color32::from_rgb(0x6e, 0x26, 0x12),
    };
    p.rect_filled(rr, CornerRadius::same(2), r_col);
    p.rect_stroke(rr, CornerRadius::same(2), Stroke::new(0.8, Color32::from_white_alpha(46)), StrokeKind::Inside);
    p.text(pos2(rr.center().x, rr.top() + 5.5), Align2::CENTER_CENTER, "RÖHRE", theme::schrift_bold(6.8), Color32::from_rgb(0xc8, 0xc2, 0xb6));
    p.text(pos2(rr.center().x, rr.bottom() - 5.5), Align2::CENTER_CENTER, e.roehre.name(), theme::schrift_semibold(8.4), stil.schild_fg);
    if r_resp.clicked() && !u.umgangen {
        e.roehre = PassivRoehreModus::aus_index((e.roehre as usize + 1) % PassivRoehreModus::ALLE.len());
        e.preset_name.clear();
    }
    sx += sb + gap;

    // Kanal Zyklus-Kapsel
    let kr = Rect::from_min_size(pos2(sx, s_in.top()), vec2(sb, s_in.height()));
    let k_resp = ui.interact(kr, id.with("in-kanal"), Sense::click());
    k_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Kanal: {}", e.kanal.name())));
    let p = ui.painter();
    p.rect_filled(kr, CornerRadius::same(2), if e.kanal != PassivKanalModus::Stereo { Color32::from_rgb(0x28, 0x3f, 0x5c) } else { Color32::from_rgb(0x13, 0x16, 0x1b) });
    p.rect_stroke(kr, CornerRadius::same(2), Stroke::new(0.8, Color32::from_white_alpha(46)), StrokeKind::Inside);
    p.text(pos2(kr.center().x, kr.top() + 5.5), Align2::CENTER_CENTER, "KANAL", theme::schrift_bold(6.8), Color32::from_rgb(0xc8, 0xc2, 0xb6));
    p.text(pos2(kr.center().x, kr.bottom() - 5.5), Align2::CENTER_CENTER, e.kanal.kurz(), theme::schrift_semibold(8.4), stil.schild_fg);
    if k_resp.clicked() && !u.umgangen {
        e.kanal = PassivKanalModus::aus_index((e.kanal as usize + 1) % PassivKanalModus::ALLE.len());
        e.preset_name.clear();
    }
    sx += sb + gap;

    // Mix & Out inline ziehbar
    for (pid, lbl, txt) in [
        (passiv_eq1a_param::MIX, "MIX", format!("{}%", theme::zahl(e.mix * 100.0, 0))),
        (passiv_eq1a_param::AUSGANG_DB, "OUT", format!("{} dB", theme::zahl(e.ausgang_db, 1))),
    ] {
        let r = Rect::from_min_size(pos2(sx, s_in.top()), vec2(sb, s_in.height()));
        let b = passiv_eq1a_param::bereich(pid).unwrap();
        let modell = e.wert(pid).unwrap_or(b.standard);
        let gezeigt = super::zeigen(&ctx, u.plugin_id, pid, b.normiert(modell));
        let resp = ui.interact(r, id.with(("in-drag", pid)), if u.umgangen { Sense::hover() } else { Sense::click_and_drag() });
        resp.widget_info(|| egui::WidgetInfo::slider(!u.umgangen, b.wert(gezeigt), passiv_eq1a_param::name(pid).unwrap_or(lbl)));
        if !u.umgangen {
            let mut norm = gezeigt;
            if resp.dragged() {
                let dy = resp.drag_delta().y as f64;
                let teiler = if ui.input(|i| i.modifiers.shift) { 1200.0 } else { 150.0 };
                norm = (norm - dy / teiler).clamp(0.0, 1.0);
            }
            if resp.double_clicked() {
                norm = b.normiert(b.standard);
            }
            if (norm - gezeigt).abs() > 1e-12 {
                e.setzen(pid, b.wert(norm));
                e.preset_name.clear();
                super::bedient(&ctx, &resp, u.plugin_id, pid, gezeigt, norm);
            }
        }
        let p = ui.painter();
        let bg = if resp.hovered() || resp.dragged() { Color32::from_rgb(0x28, 0x2c, 0x34) } else { Color32::from_rgb(0x13, 0x16, 0x1b) };
        p.rect_filled(r, CornerRadius::same(2), bg);
        p.rect_stroke(r, CornerRadius::same(2), Stroke::new(0.8, Color32::from_white_alpha(40)), StrokeKind::Inside);
        p.text(pos2(r.center().x, r.top() + 5.5), Align2::CENTER_CENTER, lbl, theme::schrift_bold(6.8), Color32::from_rgb(0xc8, 0xc2, 0xb6));
        widgets::text_gekuerzt(p, Rect::from_min_max(pos2(r.left() + 2.0, r.top() + 10.0), r.max), Align2::CENTER_CENTER, &txt, theme::schrift_semibold(8.4), stil.schild_fg);
        sx += sb + gap;
    }
}
