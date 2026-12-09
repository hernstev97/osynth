//! Oberfläche von OSYNTH Opto-2A (`OSY-231`): authentische 1:1-Hardware-Frontplatte in
//! gebürstetem Vintage-Silber (`PlattenStil::OPTO_SILBER`) mit roter Gravurlinie, 4 verchromten
//! Schlitzschrauben, zwei großen geriffelten Bakelit-Potis (`Gain` & `Peak Reduction`),
//! Chrom-Kippschalter (`Komp / Limit`), `R37 Emphasis`-Trimmer, glühendem rotem Glas-Juwel und
//! großem, warm beleuchtetem Glas-VU-Meter (`GR / +4 / +10`).
//!
//! Darunter liegt eine dezente, einheitliche OSYNTH-Utility-Leiste (`Mix`, `SC-HPF`,
//! `Stereo-Link / Dual-Mono`, `Wärme`, `Ausgang`), die das ikonische 1:1-Gesicht nicht stört
//! und sich sauber an `Nacht-Alu` und `Alu-Hell` anpasst. Streng **0-Hz-Idle**.
use super::Umfeld;
use super::bedien::{self, ReglerDaten};
use crate::analog_rack::{self, LampeArt, PlattenStil, PotiArt, PotiOpt, VuModus};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_modell::opto2a::{
    OPTO2A_WERKS_GRUPPEN, OPTO2A_WERKS_PRESETS, Opto2aEinstellung, Opto2aModus, Opto2aStereoModus,
    Opto2aVuModus, opto2a_param, opto2a_werks_preset,
};
use std::sync::atomic::Ordering;

/// Grundgröße des großen Detail-Popout-Fensters (ohne Fensterkopf).
pub const GRUNDGROESSE: egui::Vec2 = vec2(780.0, 356.0);
/// Mindestgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const MINDESTGROESSE: egui::Vec2 = vec2(620.0, 310.0);
/// Breite im Geräte-Rack (`D`, direkt vollständig bedienbar).
pub const KURZ_BREITE: f32 = 384.0;

#[derive(Clone, Copy)]
struct VuStand {
    nadel: f32,
    gr_db: f32,
    vu_db: f32,
}

impl Default for VuStand {
    fn default() -> Self {
        VuStand { nadel: 0.88, gr_db: 0.0, vu_db: -120.0 }
    }
}

/// Bildet Pegelminderung (0…20 dB) auf die VU-Nadelstellung (0,88 = 0 dB rechts, 0,04 = −20 dB links) ab.
fn gr_zu_nadel(gr_db: f32) -> f32 {
    if !gr_db.is_finite() || gr_db <= 0.0 {
        return 0.88;
    }
    // Nichtlineare analoge VU-Skala wie auf dem Zifferblatt (0 -> 0.88, 3 -> 0.62, 7 -> 0.36, 10 -> 0.22, 20 -> 0.04)
    let g = gr_db.clamp(0.0, 24.0);
    let norm = if g <= 10.0 {
        0.88 - (g / 10.0).powf(0.82) * 0.66
    } else {
        0.22 - ((g - 10.0) / 10.0).clamp(0.0, 1.0) * 0.18
    };
    norm.clamp(0.04, 0.92)
}

/// Bildet Ausgangspegel (`dBFS`) auf VU-Nadelstellung ab (`+4`: −18 dBFS = 0 VU; `+10`: −12 dBFS = 0 VU).
fn vu_zu_nadel(vu_db: f32, modus: Opto2aVuModus) -> f32 {
    let ref_db = match modus {
        Opto2aVuModus::Plus10 => -12.0,
        _ => -18.0,
    };
    let vu = (vu_db - ref_db).clamp(-22.0, 3.5);
    // -20 VU -> 0.04, 0 VU -> 0.72, +3 VU -> 0.95
    if vu <= 0.0 {
        (0.04 + ((vu + 20.0) / 20.0).clamp(0.0, 1.0) * 0.68).clamp(0.04, 0.72)
    } else {
        (0.72 + (vu / 3.0).clamp(0.0, 1.0) * 0.23).clamp(0.72, 0.96)
    }
}

fn live_vu(ctx: &egui::Context, u: &Umfeld, modus: Opto2aVuModus) -> (f32, String) {
    let ziel_ruhe = match modus {
        Opto2aVuModus::Gr => 0.88,
        Opto2aVuModus::Plus4 | Opto2aVuModus::Plus10 => 0.04,
    };
    let Some(g) = u.geteilt else {
        let badge = match modus {
            Opto2aVuModus::Gr => "GR 0,0 dB".to_string(),
            Opto2aVuModus::Plus4 => "VU +4".to_string(),
            Opto2aVuModus::Plus10 => "VU +10".to_string(),
        };
        return (ziel_ruhe, badge);
    };
    let id = Id::unique(("osynth-opto2a-vu", u.plugin_id));
    let mut s: VuStand = ctx.data(|d| d.get_temp(id)).unwrap_or(VuStand { nadel: ziel_ruhe, gr_db: 0.0, vu_db: -120.0 });
    let aktiv = !u.umgangen && g.anzeige.opto2a.aktiv.load(Ordering::Relaxed);
    let gr = if u.umgangen { 0.0 } else { g.anzeige.opto2a.gr_db.lesen().max(g.anzeige.opto2a.gr_max_db.tauschen(0.0) * 0.75) };
    let vu_db = if u.umgangen { -120.0 } else { g.anzeige.opto2a.vu_db.lesen() };
    let ziel = match modus {
        Opto2aVuModus::Gr => gr_zu_nadel(gr),
        Opto2aVuModus::Plus4 | Opto2aVuModus::Plus10 => vu_zu_nadel(vu_db, modus),
    };
    let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
    let alpha = 1.0 - (-dt / 0.065).exp();
    s.nadel += (ziel - s.nadel) * alpha;
    if (s.nadel - ziel).abs() < 0.002 {
        s.nadel = ziel;
    }
    s.gr_db = gr;
    s.vu_db = vu_db;
    ctx.data_mut(|d| d.insert_temp(id, s));
    if aktiv || (s.nadel - ziel).abs() > 0.002 {
        ctx.request_repaint();
    }
    let badge = match modus {
        Opto2aVuModus::Gr => {
            if gr >= 0.05 {
                format!("GR −{} dB", theme::zahl(gr as f64, 1))
            } else {
                "GR 0,0 dB".to_string()
            }
        }
        Opto2aVuModus::Plus4 => "VU +4".to_string(),
        Opto2aVuModus::Plus10 => "VU +10".to_string(),
    };
    (s.nadel, badge)
}

fn preset_kurz_anzeige(e: &Opto2aEinstellung) -> String {
    if e.preset_name.is_empty() {
        "Eigenes Preset".to_string()
    } else {
        OPTO2A_WERKS_PRESETS
            .iter()
            .find(|p| p.name == e.preset_name)
            .map(|p| p.kurz.to_string())
            .unwrap_or_else(|| e.preset_name.clone())
    }
}

fn preset_weiterschalten(e: &mut Opto2aEinstellung, schritt: i32) {
    let n = OPTO2A_WERKS_PRESETS.len() as i32;
    let idx = OPTO2A_WERKS_PRESETS.iter().position(|p| p.name == e.preset_name).map(|i| i as i32).unwrap_or(0);
    let neu_idx = (idx + schritt).rem_euclid(n) as usize;
    if let Some(neu) = opto2a_werks_preset(OPTO2A_WERKS_PRESETS[neu_idx].name) {
        *e = neu;
    }
}

/// Hardware-stilisierte Preset-Kapsel `< | Preset | >` direkt auf der silbernen Frontplatte.
fn preset_zeile_platte(ui: &mut Ui, rect: Rect, id: Id, e: &mut Opto2aEinstellung, stil: &PlattenStil) {
    let btn_b = 20.0;
    let gap = 3.0;
    let r_prev = Rect::from_min_size(rect.min, vec2(btn_b, rect.height()));
    let r_next = Rect::from_min_size(pos2(rect.right() - btn_b, rect.top()), vec2(btn_b, rect.height()));
    let r_mid = Rect::from_min_max(pos2(r_prev.right() + gap, rect.top()), pos2(r_next.left() - gap, rect.bottom()));

    if analog_rack::platte_knopf(ui, r_prev, id.with("prev"), "‹", "Vorheriges Opto-2A Preset", false, stil).clicked() {
        preset_weiterschalten(e, -1);
    }
    if analog_rack::platte_knopf(ui, r_next, id.with("next"), "›", "Nächstes Opto-2A Preset", false, stil).clicked() {
        preset_weiterschalten(e, 1);
    }

    let resp = ui.interact(r_mid, id.with("menu"), Sense::click());
    let anzeige = preset_kurz_anzeige(e);
    let label = format!("Opto-2A Preset: {anzeige}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &label));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let p = ui.painter();
    let cr = CornerRadius::same(3);
    let bg = if offen || resp.hovered() { Color32::from_rgb(0x27, 0x2b, 0x33) } else { Color32::from_rgb(0x1a, 0x1d, 0x23) };
    let rand = if offen { stil.akzent } else { Color32::from_rgba_unmultiplied(0x1a, 0x1d, 0x22, 180) };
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
    let eintraege: Vec<bedien::PresetEintrag<'static>> = OPTO2A_WERKS_PRESETS
        .iter()
        .map(|p| bedien::PresetEintrag { name: p.name, gruppe: p.gruppe, kurz: p.kurz })
        .collect();
    let titel = format!("Opto-2A Presets ({})", OPTO2A_WERKS_PRESETS.len());
    if let Some(name) = bedien::kategorie_preset_popup(&resp, id.with("popup"), &titel, &OPTO2A_WERKS_GRUPPEN, &eintraege, &aktiv_name)
        && let Some(neu) = opto2a_werks_preset(name)
    {
        *e = neu;
    }
}

#[allow(clippy::too_many_arguments)]
fn hardware_param_poti(
    ui: &mut Ui,
    mitte: egui::Pos2,
    r: f32,
    id: Id,
    u: &Umfeld,
    e: &mut Opto2aEinstellung,
    param_id: u32,
    aufdruck: &str,
    wert_text: impl Fn(f64) -> String,
    stil: &PlattenStil,
    zweipolig: bool,
    striche: usize,
    kapsel_b: f32,
) {
    let ctx = ui.ctx().clone();
    let b = opto2a_param::bereich(param_id).unwrap();
    let modell = e.wert(param_id).unwrap_or(b.standard);
    let gezeigt = super::zeigen(&ctx, u.plugin_id, param_id, b.normiert(modell));
    let mut norm = gezeigt;
    let info_wert = b.wert(gezeigt);
    let hit = Rect::from_center_size(mitte, vec2(r * 2.4, r * 2.4));
    let mut opt = PotiOpt::neu(stil);
    opt.zweipolig = zweipolig;
    opt.gedimmt = u.umgangen;
    opt.striche = striche;
    let name = opto2a_param::name(param_id).unwrap_or(aufdruck);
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
        PotiArt::BakelitGeriffelt,
        &opt,
    );
    if (norm - gezeigt).abs() > 1e-12 {
        e.setzen(param_id, b.wert(norm));
        e.preset_name.clear();
        super::bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, norm);
    } else if resp.dragged() || resp.drag_stopped() {
        super::bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, gezeigt);
    }
    let p = ui.painter();
    let gross = r >= 22.0;
    let lbl_y = mitte.y - r - if gross { 14.0 } else { 9.5 };
    analog_rack::siebdruck(p, pos2(mitte.x, lbl_y), Align2::CENTER_CENTER, aufdruck, gross, stil, u.umgangen);
    let val_y = mitte.y + r + if gross { 13.0 } else { 9.0 };
    let kapsel = Rect::from_center_size(pos2(mitte.x, val_y), vec2(kapsel_b, if gross { 15.0 } else { 13.0 }));
    let v_text = wert_text(b.wert(norm));
    analog_rack::wert_kapsel(p, kapsel, &v_text, None, stil);
}

fn db_text(v: f64) -> String {
    let z = theme::zahl(v, 1);
    if v > 0.05 { format!("+{z} dB") } else { format!("{z} dB") }
}

/// Einheitliche, dezente OSYNTH-Utility-Leiste unter der 1:1-Frontplatte (`Nacht-Alu` & `Alu-Hell`).
fn utility_leiste(ui: &mut Ui, rect: Rect, id: Id, e: &mut Opto2aEinstellung, u: &Umfeld) {
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();
    p.rect_filled(rect, 0.0, theme::head());
    widgets::linie_h(&p, rect.left(), rect.right(), rect.top() + theme::linie(ppp) * 0.5, theme::line());

    let innen = rect.shrink2(vec2(theme::abstand::L, theme::abstand::XS));
    if innen.width() < 260.0 || innen.height() < 24.0 {
        return;
    }
    let gap = theme::abstand::M;
    let ster_b = 112.0;
    let regler_b = ((innen.width() - ster_b - 4.0 * gap) / 4.0).clamp(84.0, 150.0);
    let mut x = innen.left();
    let ry = innen.center().y - bedien::REGLER_H * 0.5;

    let util_regler = |ui: &mut Ui, e: &mut Opto2aEinstellung, x_pos: f32, pid: u32, kurz: &str, zweipolig: bool| {
        let r = Rect::from_min_size(pos2(x_pos, ry), vec2(regler_b, bedien::REGLER_H));
        let b = opto2a_param::bereich(pid).unwrap();
        let modell = e.wert(pid).unwrap_or(b.standard);
        let ans = bedien::regler(
            ui,
            r,
            id.with(("util", pid)),
            &ReglerDaten {
                plugin_id: u.plugin_id,
                param_id: pid,
                name: kurz,
                hilfe: opto2a_param::name(pid).unwrap_or(kurz),
                bereich: b,
                modell,
                farbe: if pid == opto2a_param::WAERME { theme::amber() } else { theme::akzent() },
                zweipolig,
                gedimmt: u.umgangen,
                ersatz: None,
            },
        );
        if let Some(neu) = ans.neu {
            e.setzen(pid, neu);
            e.preset_name.clear();
        }
    };

    util_regler(ui, e, x, opto2a_param::MIX, "Mix", false);
    x += regler_b + gap;
    util_regler(ui, e, x, opto2a_param::SC_HPF_HZ, "SC-HPF", false);
    x += regler_b + gap;

    // Stereo-Link / Dual-Mono Segmented Pill
    let sr = Rect::from_min_size(pos2(x, innen.center().y - theme::H_M * 0.5), vec2(ster_b, theme::H_M));
    let ctx = ui.ctx().clone();
    let b_st = opto2a_param::bereich(opto2a_param::STEREO_MODUS).unwrap();
    let st_g = super::zeigen(&ctx, u.plugin_id, opto2a_param::STEREO_MODUS, b_st.normiert(e.stereo_modus as u8 as f64));
    let st_idx = b_st.wert(st_g).round() as usize;
    let hb = (sr.width() - 2.0) * 0.5;
    for (i, m) in Opto2aStereoModus::ALLE.into_iter().enumerate() {
        let br = Rect::from_min_size(pos2(sr.left() + i as f32 * (hb + 2.0), sr.top()), vec2(hb, sr.height()));
        let aktiv = i == st_idx;
        let resp = ui.interact(br, id.with(("stereo", i)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, aktiv, m.name()));
        let p = ui.painter();
        let bg = if aktiv { theme::ctl_hi() } else if resp.hovered() { theme::ctl_hover() } else { theme::ctl() };
        p.rect_filled(br, theme::ecke_s(), bg);
        p.rect_stroke(br, theme::ecke_s(), theme::strich(ppp, if aktiv { theme::akzent() } else { theme::hair() }), StrokeKind::Inside);
        widgets::text_gekuerzt(p, br, Align2::CENTER_CENTER, m.kurz(), theme::schrift_semibold(theme::FS_KLEIN), if aktiv { theme::t_hi() } else { theme::t_2() });
        if resp.clicked() && !u.umgangen {
            e.stereo_modus = m;
            e.preset_name.clear();
            super::bedient(&ctx, &resp, u.plugin_id, opto2a_param::STEREO_MODUS, st_g, b_st.normiert(i as f64));
        }
    }
    x += ster_b + gap;

    util_regler(ui, e, x, opto2a_param::WAERME, "Wärme", false);
    x += regler_b + gap;
    util_regler(ui, e, x, opto2a_param::AUSGANG_DB, "Ausgang", true);
}

/// Großes Detail-Popout-Fenster von OSYNTH Opto-2A (`Nacht-Alu` & `Alu-Hell`).
pub fn fenster(ui: &mut Ui, e: &mut Opto2aEinstellung, u: &Umfeld) {
    let gesamt = ui.max_rect();
    let id = Id::unique(("osynth-opto2a-fenster", u.plugin_id));
    let ctx = ui.ctx().clone();
    let stil = PlattenStil::OPTO_SILBER;

    let util_h = 50.0;
    let platte = Rect::from_min_max(gesamt.min, pos2(gesamt.right(), (gesamt.bottom() - util_h).max(gesamt.top() + 180.0)));
    let util_r = Rect::from_min_max(pos2(gesamt.left(), platte.bottom()), gesamt.max);

    // 1. Authentische 1:1-Frontplatte: gebürstetes Vintage-Silber + rote Gravurlinie + 4 Eckschrauben
    let p = ui.painter().clone();
    analog_rack::frontplatte(&p, &ctx, platte, &stil);
    analog_rack::schrauben_ecken(&p, &ctx, platte, 13.0, 4.4);

    let innen = platte.shrink2(vec2(26.0, 14.0));
    if innen.width() < 260.0 || innen.height() < 150.0 {
        return;
    }

    // 2. Obere Siebdruck-Kopfzeile + Preset-Kapsel
    let kopf_y = innen.top() + 11.0;
    p.text(pos2(innen.left(), kopf_y), Align2::LEFT_CENTER, "OSYNTH  OPTO-2A", theme::schrift_bold(12.5), stil.tinte);
    p.text(pos2(innen.right(), kopf_y), Align2::RIGHT_CENTER, "LEVELING AMPLIFIER", theme::schrift_semibold(9.5), stil.tinte_sub);
    let preset_b = (innen.width() * 0.34).clamp(185.0, 260.0);
    let preset_r = Rect::from_center_size(pos2(innen.center().x, kopf_y), vec2(preset_b, 22.0));
    preset_zeile_platte(ui, preset_r, id.with("preset"), e, &stil);

    // Gravierte Trennlinie unter dem Titel
    let y_linie = innen.top() + 28.0;
    p.line_segment([pos2(innen.left(), y_linie), pos2(innen.right(), y_linie)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(0x1a, 0x1d, 0x22, 62)));

    // 3. Ikonische Haupt-Bedienzone (5 Spalten: Kippschalter | GAIN | Lampe+R37 | PEAK RED. | Glas-VU + Wahl)
    let haupt = Rect::from_min_max(pos2(innen.left(), y_linie + 10.0), pos2(innen.right(), innen.bottom() - 4.0));
    let cy = haupt.center().y + 2.0;

    // 3a. Links: Chrom-Kippschalter LIMIT / KOMP
    let kipp_x = haupt.left() + 26.0;
    let b_mod = opto2a_param::bereich(opto2a_param::MODUS).unwrap();
    let mod_g = super::zeigen(&ctx, u.plugin_id, opto2a_param::MODUS, b_mod.normiert(e.modus as u8 as f64));
    let ist_limit = b_mod.wert(mod_g) >= 0.5;
    let kipp_r = analog_rack::kippschalter_platte(ui, pos2(kipp_x, cy), id.with("modus"), ist_limit, "LIMIT", "KOMP", &stil, "Komp / Limit umschalten");
    if kipp_r.clicked() && !u.umgangen {
        e.modus = if ist_limit { Opto2aModus::Komp } else { Opto2aModus::Limit };
        e.preset_name.clear();
        super::bedient(&ctx, &kipp_r, u.plugin_id, opto2a_param::MODUS, mod_g, b_mod.normiert(e.modus as u8 as f64));
    }

    // 3b. Rechts: Großes Glas-VU-Meter + GR / +4 / +10 Umschalter
    let vu_b = (haupt.width() * 0.30).clamp(176.0, 232.0);
    let vu_h = (haupt.height() - 34.0).clamp(92.0, 134.0);
    let vu_r = Rect::from_min_size(pos2(haupt.right() - vu_b, haupt.top() + 4.0), vec2(vu_b, vu_h));
    let (nadel, badge) = live_vu(&ctx, u, e.vu_modus);
    let vu_art = match e.vu_modus {
        Opto2aVuModus::Gr => VuModus::Gr,
        Opto2aVuModus::Plus4 | Opto2aVuModus::Plus10 => VuModus::Vu,
    };
    analog_rack::analog_vu(ui.painter(), &ctx, vu_r, vu_art, nadel, &badge, stil.vu_metall_rahmen);

    // VU-Wahlschalter unter dem Glas-VU
    let vw_y = vu_r.bottom() + 8.0;
    let vw_gap = 4.0;
    let vw_b = (vu_b - 2.0 * vw_gap) / 3.0;
    let b_vu = opto2a_param::bereich(opto2a_param::VU_MODUS).unwrap();
    let vu_g = super::zeigen(&ctx, u.plugin_id, opto2a_param::VU_MODUS, b_vu.normiert(e.vu_modus as u8 as f64));
    let vu_idx = b_vu.wert(vu_g).round() as usize;
    for (i, vm) in Opto2aVuModus::ALLE.into_iter().enumerate() {
        let r_btn = Rect::from_min_size(pos2(vu_r.left() + i as f32 * (vw_b + vw_gap), vw_y), vec2(vw_b, 20.0));
        let resp = analog_rack::platte_knopf(ui, r_btn, id.with(("vu-mod", i)), vm.name(), &format!("VU-Modus {}", vm.name()), i == vu_idx, &stil);
        if resp.clicked() {
            e.vu_modus = vm;
            super::bedient(&ctx, &resp, u.plugin_id, opto2a_param::VU_MODUS, vu_g, b_vu.normiert(i as f64));
        }
    }

    // 3c. Mittelbereich zwischen Kippschalter und VU: GAIN | Juwel+R37 | PEAK REDUCTION
    let mitte_l = kipp_x + 36.0;
    let mitte_r = vu_r.left() - 18.0;
    let mitte_b = (mitte_r - mitte_l).max(200.0);
    let gross_r = (haupt.height() * 0.25).clamp(28.0, 40.0);
    let gain_x = mitte_l + mitte_b * 0.21;
    let center_x = mitte_l + mitte_b * 0.50;
    let pr_x = mitte_l + mitte_b * 0.79;

    hardware_param_poti(
        ui,
        pos2(gain_x, cy),
        gross_r,
        id,
        u,
        e,
        opto2a_param::GAIN_DB,
        "GAIN",
        db_text,
        &stil,
        true,
        11,
        78.0,
    );

    // Mitte: glühende rote Glas-Juwel-Pilotlampe oben + R37-Trimmer unten
    let lampe_y = haupt.top() + 26.0;
    analog_rack::pilot_lampe(ui.painter(), &ctx, pos2(center_x, lampe_y), 9.5, LampeArt::JuwelRot, !u.umgangen);
    analog_rack::siebdruck(ui.painter(), pos2(center_x, lampe_y + 18.0), Align2::CENTER_CENTER, "POWER", false, &stil, u.umgangen);

    hardware_param_poti(
        ui,
        pos2(center_x, cy + 34.0),
        16.5,
        id,
        u,
        e,
        opto2a_param::R37_EMPHASIS,
        "R37 EMPHASIS",
        |v| format!("{} %", theme::zahl(v * 100.0, 0)),
        &stil,
        false,
        9,
        62.0,
    );

    hardware_param_poti(
        ui,
        pos2(pr_x, cy),
        gross_r,
        id,
        u,
        e,
        opto2a_param::PEAK_REDUCTION,
        "PEAK REDUCTION",
        |v| theme::zahl(v, 1),
        &stil,
        false,
        11,
        78.0,
    );

    // 4. Dezente OSYNTH-Utility-Leiste unten (Mix, SC-HPF, Link/Dual, Wärme, Ausgang)
    utility_leiste(ui, util_r, id.with("util"), e, u);
}

/// Kompakte 1:1-Inline-Ansicht im Geräte-Rack (`D`, `KURZ_BREITE = 436 pt`).
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut Opto2aEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-opto2a-kurz", u.plugin_id));
    let ctx = ui.ctx().clone();
    let stil = PlattenStil::OPTO_SILBER;

    let schild_h = if rect.height() >= 104.0 { 26.0 } else { 0.0 };
    let platte = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - schild_h));
    let schild = Rect::from_min_max(pos2(rect.left(), platte.bottom()), rect.max);

    let p = ui.painter().clone();
    analog_rack::frontplatte(&p, &ctx, platte, &stil);
    analog_rack::schrauben_ecken(&p, &ctx, platte, 8.5, 3.0);
    if schild_h > 0.0 {
        analog_rack::typenschild_band(&p, schild, &stil);
    }

    let innen = platte.shrink2(vec2(12.0, 4.0));
    if innen.width() < 180.0 || innen.height() < 74.0 {
        return;
    }

    // 1. Obere Zeile: Preset `< | ... | >`, Komp/Limit, VU-Modus, Pilot-Lampe
    let top_h = 18.0;
    let top_y = innen.top() + 1.0;
    let preset_r = Rect::from_min_size(pos2(innen.left(), top_y), vec2((innen.width() * 0.46).clamp(132.0, 174.0), top_h));
    preset_zeile_platte(ui, preset_r, id.with("preset"), e, &stil);

    let mod_r = Rect::from_min_size(pos2(preset_r.right() + 5.0, top_y), vec2(52.0, top_h));
    let ist_lim = e.modus == Opto2aModus::Limit;
    let b_mod = opto2a_param::bereich(opto2a_param::MODUS).unwrap();
    let mod_g = super::zeigen(&ctx, u.plugin_id, opto2a_param::MODUS, b_mod.normiert(e.modus as u8 as f64));
    let mr = analog_rack::platte_knopf(ui, mod_r, id.with("mod"), if ist_lim { "LIMIT" } else { "KOMP" }, "Komp / Limit", ist_lim, &stil);
    if mr.clicked() && !u.umgangen {
        e.modus = if ist_lim { Opto2aModus::Komp } else { Opto2aModus::Limit };
        e.preset_name.clear();
        super::bedient(&ctx, &mr, u.plugin_id, opto2a_param::MODUS, mod_g, b_mod.normiert(e.modus as u8 as f64));
    }

    let vu_btn_r = Rect::from_min_size(pos2(mod_r.right() + 4.0, top_y), vec2(40.0, top_h));
    let vr = analog_rack::platte_knopf(ui, vu_btn_r, id.with("vu-cyc"), e.vu_modus.name(), "VU-Modus wechseln (GR / +4 / +10)", false, &stil);
    if vr.clicked() {
        e.vu_modus = Opto2aVuModus::aus_index((e.vu_modus as usize + 1) % Opto2aVuModus::ALLE.len());
    }

    analog_rack::pilot_lampe(ui.painter(), &ctx, pos2(innen.right() - 8.5, top_y + top_h * 0.5), 5.6, LampeArt::JuwelRot, !u.umgangen);

    // 2. Hauptzone: 2 große Bakelit-Potis (GAIN & PEAK RED.) + Glas-VU rechts
    let haupt = Rect::from_min_max(pos2(innen.left(), top_y + top_h + 3.0), pos2(innen.right(), innen.bottom() - 1.0));
    let vu_b = (haupt.width() * 0.36).clamp(112.0, 146.0);
    let vu_r = Rect::from_min_max(pos2(haupt.right() - vu_b, haupt.top() + 1.0), pos2(haupt.right(), haupt.bottom() - 1.0));
    let (nadel, badge) = live_vu(&ctx, u, e.vu_modus);
    let vu_art = match e.vu_modus {
        Opto2aVuModus::Gr => VuModus::Gr,
        Opto2aVuModus::Plus4 | Opto2aVuModus::Plus10 => VuModus::Vu,
    };
    analog_rack::analog_vu(ui.painter(), &ctx, vu_r, vu_art, nadel, &badge, stil.vu_metall_rahmen);

    let links_b = (vu_r.left() - haupt.left() - 8.0).max(116.0);
    let poti_r = ((haupt.height() - 34.0) * 0.5).clamp(12.5, 22.0);
    let cy = haupt.center().y;

    hardware_param_poti(
        ui,
        pos2(haupt.left() + links_b * 0.26, cy),
        poti_r,
        id,
        u,
        e,
        opto2a_param::GAIN_DB,
        "GAIN",
        db_text,
        &stil,
        true,
        9,
        62.0,
    );
    hardware_param_poti(
        ui,
        pos2(haupt.left() + links_b * 0.75, cy),
        poti_r,
        id,
        u,
        e,
        opto2a_param::PEAK_REDUCTION,
        "PEAK RED.",
        |v| theme::zahl(v, 1),
        &stil,
        false,
        9,
        62.0,
    );

    // 3. Dunkles Typenschild-Utility-Band unten (R37, Mix, HPF, Wärme, Link/Dual — alle direkt ziehbar!)
    if schild_h <= 0.0 {
        return;
    }
    let s_in = schild.shrink2(vec2(8.0, 2.0));
    let items = 5;
    let gap = 4.0;
    let sb = (s_in.width() - (items - 1) as f32 * gap) / items as f32;
    let mut sx = s_in.left();
    let inline_drag = |ui: &mut Ui, x: f32, pid: u32, lbl: &str, txt: String, e: &mut Opto2aEinstellung| {
        let r = Rect::from_min_size(pos2(x, s_in.top()), vec2(sb, s_in.height()));
        let b = opto2a_param::bereich(pid).unwrap();
        let modell = e.wert(pid).unwrap_or(b.standard);
        let gezeigt = super::zeigen(&ctx, u.plugin_id, pid, b.normiert(modell));
        let resp = ui.interact(r, id.with(("in-drag", pid)), if u.umgangen { Sense::hover() } else { Sense::click_and_drag() });
        resp.widget_info(|| egui::WidgetInfo::slider(!u.umgangen, b.wert(gezeigt), opto2a_param::name(pid).unwrap_or(lbl)));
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
        let cr = CornerRadius::same(2);
        let bg = if resp.hovered() || resp.dragged() { Color32::from_rgb(0x28, 0x2c, 0x34) } else { Color32::from_rgb(0x13, 0x16, 0x1b) };
        p.rect_filled(r, cr, bg);
        p.rect_stroke(r, cr, Stroke::new(0.8, Color32::from_white_alpha(40)), StrokeKind::Inside);
        p.text(pos2(r.center().x, r.top() + 5.5), Align2::CENTER_CENTER, lbl, theme::schrift_bold(6.8), Color32::from_rgb(0xb0, 0xac, 0xa2));
        widgets::text_gekuerzt(p, Rect::from_min_max(pos2(r.left() + 2.0, r.top() + 10.0), r.max), Align2::CENTER_CENTER, &txt, theme::schrift_semibold(8.4), stil.schild_fg);
    };

    inline_drag(ui, sx, opto2a_param::R37_EMPHASIS, "R37", format!("{}%", theme::zahl(e.r37_emphasis * 100.0, 0)), e);
    sx += sb + gap;
    inline_drag(ui, sx, opto2a_param::MIX, "MIX", format!("{}%", theme::zahl(e.mix * 100.0, 0)), e);
    sx += sb + gap;
    inline_drag(ui, sx, opto2a_param::SC_HPF_HZ, "HPF", format!("{}Hz", theme::zahl(e.sc_hpf_hz, 0)), e);
    sx += sb + gap;
    inline_drag(ui, sx, opto2a_param::WAERME, "WÄRME", format!("{}%", theme::zahl(e.waerme * 100.0, 0)), e);
    sx += sb + gap;

    // Rechts: Stereo-Link / Dual-Mono Toggle
    let st_r = Rect::from_min_size(pos2(sx, s_in.top()), vec2(sb, s_in.height()));
    let ist_dual = e.stereo_modus == Opto2aStereoModus::DualMono;
    let st_resp = ui.interact(st_r, id.with("in-stereo"), Sense::click());
    st_resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, ist_dual, "Stereo-Link / Dual-Mono"));
    let p = ui.painter();
    p.rect_filled(st_r, CornerRadius::same(2), if ist_dual { stil.akzent } else { Color32::from_rgb(0x13, 0x16, 0x1b) });
    p.rect_stroke(st_r, CornerRadius::same(2), Stroke::new(0.8, Color32::from_white_alpha(46)), StrokeKind::Inside);
    p.text(pos2(st_r.center().x, st_r.top() + 5.5), Align2::CENTER_CENTER, "STEREO", theme::schrift_bold(6.8), if ist_dual { Color32::from_rgb(0xfc, 0xf6, 0xec) } else { Color32::from_rgb(0xb0, 0xac, 0xa2) });
    p.text(pos2(st_r.center().x, st_r.bottom() - 5.5), Align2::CENTER_CENTER, e.stereo_modus.kurz(), theme::schrift_semibold(8.4), stil.schild_fg);
    if st_resp.clicked() && !u.umgangen {
        e.stereo_modus = if ist_dual { Opto2aStereoModus::StereoLink } else { Opto2aStereoModus::DualMono };
        e.preset_name.clear();
    }
}
