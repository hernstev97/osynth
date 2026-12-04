//! Oberfläche von OSYNTH Raumhall (`OSY-124`) mit Dual-Ästhetik (0-Hz-Idle, 100 % Designsystem):
//!
//! * **Plattenhall-Modus (`ReverbModus::Plattenhall`)**: **Warm-Creme 1:1-Analog-Frontplatte**
//!   (`analog_rack::PlattenStil::CREME_PLATTE`, 0 KB Extra-VRAM) mit mechanischer vertikaler
//!   roter Nachhallzeit-Skala, warm glühbirnen-hinterleuchtetem Glas-Analog-VU (`HALL VU`),
//!   rotem Glas-Juwel-Pilot-Lämpchen, verchromten Kippschaltern und geriffelten Bakelit-Potis.
//! * **Konzertsaal / Raum / Federhall / Shimmer**: **OSYNTH Digitale A-Linie** (`Nacht-Alu` &
//!   `Alu-Hell`) mit 5×7-Dot-Matrix-Kopf, kategorisiertem 30-Preset-Menü, tiefschwarzem
//!   OLED-Abklingzeit-/Dämpfungs-Graphen (Bass-Multiplikator, Übergangsfrequenz, Höhen-Dämpfung,
//!   HP/LP-Schnitte, Live-Wet-Pegel & Ducking) und matten Typ-1-A-Encodern.
use super::bedien::{self, FELD_H, REGLER_H, ReglerDaten};
use super::{Umfeld, kurve};
use crate::analog_rack::{self, LampeArt, PlattenStil, PotiArt, PotiOpt, VuModus};
use crate::dotmatrix::{self, LedFarbe};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_modell::reverb::{
    REVERB_WERKS_GRUPPEN, REVERB_WERKS_PRESETS, ReverbAera, ReverbEinstellung, ReverbModus,
    ReverbPreDelayNote, ReverbShimmerIntervall, reverb_param, reverb_werks_preset,
};
use std::sync::atomic::Ordering;

/// Grundgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const GRUNDGROESSE: egui::Vec2 = vec2(900.0, 520.0);
/// Mindestgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const MINDESTGROESSE: egui::Vec2 = vec2(740.0, 440.0);
/// Breite im Geräte-Rack (`D`).
pub const KURZ_BREITE: f32 = 640.0;

const MODUS_KURZ: [&str; 5] = ["Saal", "Platte", "Raum", "Feder", "Shimmer"];
const AERA_KURZ: [&str; 3] = ["70s", "80s", "Jetzt"];

fn modus_farbe(m: ReverbModus) -> Color32 {
    match m {
        ReverbModus::Konzertsaal => theme::akzent(),
        ReverbModus::Plattenhall => theme::amber(),
        ReverbModus::Raum => theme::eis(),
        ReverbModus::Federhall => theme::amber(),
        ReverbModus::Shimmer => theme::violett(),
    }
}

fn decay_kurz(decay_s: f64) -> String {
    if decay_s >= 10.0 {
        format!("{} s", theme::zahl(decay_s, 1))
    } else {
        format!("{} s", theme::zahl(decay_s, 2))
    }
}

fn decay_dm(decay_s: f64) -> String {
    if decay_s >= 10.0 {
        format!("{:.1}S", decay_s)
    } else {
        format!("{:.2}S", decay_s)
    }
}

fn predelay_text(e: &ReverbEinstellung) -> String {
    if e.predelay_sync {
        e.predelay_note.name().to_string()
    } else {
        format!("{} ms", theme::zahl(e.predelay_ms, 0))
    }
}

fn live_werte(u: &Umfeld, ctx: &egui::Context) -> (f32, f32, f32, bool) {
    let Some(g) = u.geteilt else {
        return (0.0, 0.0, 0.0, false);
    };
    let aktiv = !u.umgangen && g.anzeige.reverb.aktiv.load(Ordering::Relaxed);
    let wl = g.anzeige.reverb.wet_spitze[0].tauschen(0.0);
    let wr = g.anzeige.reverb.wet_spitze[1].tauschen(0.0);
    let duck = g.anzeige.reverb.ducking_db.lesen().max(0.0);
    if aktiv {
        ctx.request_repaint();
    }
    (wl, wr, duck, aktiv)
}

fn param_regler(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    u: &Umfeld,
    param_id: u32,
    kurz: &str,
    modell: f64,
    farbe: Color32,
    gedimmt: bool,
    ersatz: Option<&str>,
) -> Option<f64> {
    let b = reverb_param::bereich(param_id)?;
    let hilfe = reverb_param::name(param_id).unwrap_or(kurz);
    bedien::regler(
        ui,
        rect,
        id,
        &ReglerDaten {
            plugin_id: u.plugin_id,
            param_id,
            name: kurz,
            hilfe,
            bereich: b,
            modell,
            farbe,
            zweipolig: param_id == reverb_param::AUSGANG_DB,
            gedimmt: gedimmt || u.umgangen,
            ersatz,
        },
    )
    .neu
}

fn preset_kurz_anzeige(e: &ReverbEinstellung) -> String {
    if e.preset_name.is_empty() {
        "Eigenes Preset".to_string()
    } else {
        REVERB_WERKS_PRESETS
            .iter()
            .find(|p| p.name == e.preset_name)
            .map(|p| p.kurz.to_string())
            .unwrap_or_else(|| e.preset_name.clone())
    }
}

fn preset_weiterschalten(e: &mut ReverbEinstellung, schritt: i32) {
    let n = REVERB_WERKS_PRESETS.len() as i32;
    if n <= 0 {
        return;
    }
    let idx = REVERB_WERKS_PRESETS.iter().position(|p| p.name == e.preset_name).map(|i| i as i32).unwrap_or(0);
    let neu_idx = (idx + schritt).rem_euclid(n) as usize;
    if let Some(neu) = reverb_werks_preset(REVERB_WERKS_PRESETS[neu_idx].name) {
        *e = neu;
    }
}

/// Nach 6 Kategorien gegliedertes 30-Preset-Menü (Saal, Platte, Raum, Feder, Shimmer, Spezial).
/// `platte_stil = Some(..)` zeichnet die dunkle Hardware-Kapsel auf Warm-Creme, `None` die A-Linie.
fn werks_preset_menue(ui: &mut Ui, rect: Rect, id: Id, e: &mut ReverbEinstellung, platte_stil: Option<&PlattenStil>) {
    let resp = ui.interact(rect, id, Sense::click());
    let anzeige = preset_kurz_anzeige(e);
    let label = format!("Raumhall Preset: {anzeige}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &label));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let p = ui.painter();
    if let Some(stil) = platte_stil {
        analog_rack::platte_kapsel_zeichnen(p, rect, &anzeige, offen, resp.hovered(), stil);
    } else {
        let z = theme::Zustand::von(&resp).an(offen);
        let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
        p.rect_filled(rect, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
        let pfeil = Rect::from_center_size(pos2(rect.right() - 11.0, rect.center().y), vec2(theme::ICON_S, theme::ICON_S));
        widgets::text_gekuerzt(
            p,
            Rect::from_x_y_ranges(rect.left() + theme::abstand::M..=pfeil.left() - theme::abstand::XXS, rect.y_range()),
            Align2::LEFT_CENTER,
            &anzeige,
            theme::schrift_medium(theme::FS_TEXT),
            fg,
        );
        widgets::icon(p, pfeil, widgets::Icon::Pfeil, if offen { fg } else if z.hover { theme::t_hi() } else { theme::t_2() });
    }

    let aktiv_name = e.preset_name.clone();
    let eintraege: Vec<bedien::PresetEintrag<'static>> = REVERB_WERKS_PRESETS
        .iter()
        .map(|p| bedien::PresetEintrag { name: p.name, gruppe: p.gruppe, kurz: p.kurz })
        .collect();
    let titel = format!("Raumhall Presets ({})", REVERB_WERKS_PRESETS.len());
    if let Some(name) = bedien::kategorie_preset_popup(&resp, id, &titel, &REVERB_WERKS_GRUPPEN, &eintraege, &aktiv_name)
        && let Some(neu) = reverb_werks_preset(name)
    {
        *e = neu;
    }
}

/// Berechnet die effektive frequenzabhängige Nachhallzeit T60(f) in Sekunden für das OLED-Display.
fn t60_bei_frequenz(e: &ReverbEinstellung, f_hz: f64) -> f64 {
    let t_mid = e.decay_s.clamp(0.2, 30.0);
    let f_x = e.uebergang_hz.clamp(80.0, 2000.0);
    let f_d = e.daempfung_hz.clamp(500.0, 20_000.0);
    // Sanfter Bass-Übergang (1. Ordnung) um uebergang_hz
    let bass_w = 1.0 / (1.0 + (f_hz / f_x).powi(2));
    let mut t = t_mid * (1.0 + (e.bass_mult.clamp(0.25, 2.5) - 1.0) * bass_w);
    // Höhen-Dämpfung (ab f_d sinkt T60 sanft)
    let hi_rat = (f_hz / f_d).max(0.0);
    let hi_att = 1.0 / (1.0 + 0.65 * hi_rat * hi_rat);
    t *= 0.22 + 0.78 * hi_att;
    // Ära-Färbung (1970s/1980s rollen ganz oben zusätzlich leicht ab)
    if e.aera == ReverbAera::Era1970s && f_hz > 6000.0 {
        t *= 1.0 / (1.0 + ((f_hz - 6000.0) / 5000.0).powi(2));
    } else if e.aera == ReverbAera::Era1980s && f_hz > 10_000.0 {
        t *= 1.0 / (1.0 + ((f_hz - 10_000.0) / 7000.0).powi(2));
    }
    // HP / LP Ausgangsschnitt als sanfter Roll-Off an den Rändern sichtbar machen
    if e.hp_hz > 22.0 && f_hz < e.hp_hz {
        let r = (f_hz / e.hp_hz).clamp(0.05, 1.0);
        t *= r * r;
    }
    if e.lp_hz < 19_500.0 && f_hz > e.lp_hz {
        let r = (e.lp_hz / f_hz).clamp(0.05, 1.0);
        t *= r * r;
    }
    t.clamp(0.05, 35.0)
}

/// Tiefschwarzer OLED-Abklingzeit-/Dämpfungs-Visualizer für die digitale A-Linie
/// (Konzertsaal, Raum, Federhall, Shimmer).
#[allow(clippy::too_many_arguments)]
fn oled_hall_display(
    ui: &mut Ui,
    rect: Rect,
    e: &ReverbEinstellung,
    u: &Umfeld,
    wet_l: f32,
    wet_r: f32,
    duck_db: f32,
    gross: bool,
) {
    let ppp = ui.pixels_per_point();
    let rect = kurve::auf_pixel(rect, ppp);
    let p_out = ui.painter().clone();
    p_out.rect_filled(rect, theme::ecke_m(), theme::oled());
    let p = kurve::beschnitten(ui, rect);

    let meter_b = if gross { 36.0 } else { 24.0 };
    let pad_l = if gross { 14.0 } else { 8.0 };
    let pad_t = if gross { 22.0 } else { 18.0 };
    let pad_b = if gross { 18.0 } else { 14.0 };
    let feld = Rect::from_min_max(
        pos2(rect.left() + pad_l, rect.top() + pad_t),
        pos2(rect.right() - meter_b - theme::abstand::M, rect.bottom() - pad_b),
    );
    if feld.width() < 40.0 || feld.height() < 32.0 {
        return;
    }

    let f_min = 30.0f64;
    let f_max = 20_000.0f64;
    let log_f_min = f_min.ln();
    let log_f_max = f_max.ln();
    let x_hz = |hz: f64| -> f32 {
        let u_x = ((hz.clamp(f_min, f_max).ln() - log_f_min) / (log_f_max - log_f_min)) as f32;
        feld.left() + u_x * feld.width()
    };
    let t_max = (e.decay_s * e.bass_mult.max(1.0) * 1.25).clamp(2.5, 34.0);
    let y_t = |t: f64| -> f32 {
        let u_y = ((t / t_max).clamp(0.0, 1.0)).powf(0.62) as f32;
        feld.bottom() - u_y * feld.height()
    };

    // 1. Frequenz- & Zeit-Raster
    let f_marken: &[(f64, &str)] = if gross {
        &[(50.0, "50"), (100.0, "100"), (250.0, "250"), (500.0, "500"), (1000.0, "1k"), (2000.0, "2k"), (5000.0, "5k"), (10_000.0, "10k")]
    } else {
        &[(100.0, "100"), (500.0, "500"), (1000.0, "1k"), (4000.0, "4k"), (10_000.0, "10k")]
    };
    for &(hz, lbl) in f_marken {
        let x = x_hz(hz);
        widgets::linie_v(&p, x, feld.top(), feld.bottom(), theme::kurve_raster());
        p.text(pos2(x, rect.bottom() - 2.0), Align2::CENTER_BOTTOM, lbl, theme::schrift(theme::FS_MIKRO), theme::OLED_DIM);
    }
    for i in 1..=3 {
        let y = feld.bottom() - (i as f32 / 4.0) * feld.height();
        widgets::linie_h(&p, feld.left(), feld.right(), y, theme::kurve_raster_fein());
    }
    widgets::linie_h(&p, feld.left(), feld.right(), feld.bottom(), theme::kurve_raster_null());

    // 2. Schattierte HP/LP-Schnittbereiche
    let dimm = if u.umgangen { 0.35 } else { 1.0 };
    let akz = modus_farbe(e.modus);
    if e.hp_hz > 24.0 {
        let x_hp = x_hz(e.hp_hz);
        let r_hp = Rect::from_min_max(feld.min, pos2(x_hp, feld.bottom()));
        p.rect_filled(r_hp, 0.0, theme::deckend(theme::SCHWARZ, 0.36));
        widgets::linie_v(&p, x_hp, feld.top(), feld.bottom(), theme::deckend(theme::OLED_DIM, 0.65));
    }
    if e.lp_hz < 19_200.0 {
        let x_lp = x_hz(e.lp_hz);
        let r_lp = Rect::from_min_max(pos2(x_lp, feld.top()), feld.max);
        p.rect_filled(r_lp, 0.0, theme::deckend(theme::SCHWARZ, 0.36));
        widgets::linie_v(&p, x_lp, feld.top(), feld.bottom(), theme::deckend(theme::OLED_DIM, 0.65));
    }

    // 3. Frequenzabhängige Abklingzeit-Kurve T60(f)
    let n_pts = ((feld.width() / 2.5) as usize).clamp(48, 220);
    let mut pts: Vec<Pos2> = Vec::with_capacity(n_pts + 1);
    for i in 0..=n_pts {
        let u_x = i as f64 / n_pts as f64;
        let hz = (log_f_min + u_x * (log_f_max - log_f_min)).exp();
        let t = t60_bei_frequenz(e, hz);
        pts.push(pos2(feld.left() + (u_x as f32) * feld.width(), y_t(t)));
    }
    let late_vis = 0.18 + 0.82 * e.spaet_pegel.clamp(0.0, 1.0) as f32;
    kurve::flaeche(&p, &pts, feld.bottom(), theme::deckend(akz, 0.24 * dimm * late_vis));
    kurve::linie(&p, &pts, if gross { 2.0 } else { 1.7 }, theme::deckend(akz, 0.96 * dimm * late_vis));

    // 4. Universelle Frühreflexions-Stäbchen links (reagieren in allen Modi live auf Early Level & Größe)
    if e.frueh_pegel > 0.01 {
        let er_x = [0.045f32, 0.085, 0.13, 0.18, 0.235, 0.30, 0.37, 0.45];
        let er_h = [0.68f32, 0.58, 0.50, 0.44, 0.37, 0.31, 0.24, 0.19];
        let er_sk_x = (0.55 + 0.45 * e.groesse.clamp(0.35, 1.8) as f32).clamp(0.55, 1.35);
        let er_lvl = e.frueh_pegel.clamp(0.0, 1.0) as f32;
        let er_col = theme::deckend(theme::eis(), (0.35 + 0.58 * er_lvl) * dimm);
        for (&rx, &rh) in er_x.iter().zip(&er_h) {
            let x = feld.left() + (rx * er_sk_x).min(0.62) * feld.width();
            let h_px = (rh * er_lvl * feld.height() * 0.92).max(2.0);
            let y0 = (feld.bottom() - h_px).max(feld.top() + 3.0);
            p.line_segment([pos2(x, feld.bottom()), pos2(x, y0)], Stroke::new(if gross { 1.8 } else { 1.5 }, er_col));
        }
    }

    // 4b. Topologie-spezifische Akzente im OLED:
    //     - Federhall: dezente Spiral-Dispersionswelle in den Höhen (sichtbares „Drip/Boing“)
    //     - Shimmer: zweite schwebende Oberton-Kurve (+12/+7 ST)
    match e.modus {
        ReverbModus::Federhall => {
            let mut welle: Vec<Pos2> = Vec::with_capacity(65);
            for i in 0..=64 {
                let u_x = i as f32 / 64.0;
                let x = feld.left() + u_x * feld.width();
                let amp = (3.5 + 5.5 * e.diffusion as f32) * (0.25 + 0.75 * u_x);
                let phase = u_x * (16.0 + 18.0 * u_x);
                let y = (feld.bottom() - feld.height() * 0.22 + phase.sin() * amp).clamp(feld.top() + 4.0, feld.bottom() - 2.0);
                welle.push(pos2(x, y));
            }
            kurve::linie(&p, &welle, 1.3, theme::deckend(theme::yellow(), 0.72 * dimm * late_vis));
        }
        ReverbModus::Shimmer => {
            let mut sh_pts: Vec<Pos2> = Vec::with_capacity(n_pts + 1);
            let boost = 0.25 + 0.75 * e.shimmer_anteil;
            for (i, pt) in pts.iter().enumerate() {
                let u_x = i as f64 / n_pts as f64;
                let lift = (u_x.powf(1.4) * boost * feld.height() as f64 * 0.24) as f32;
                sh_pts.push(pos2(pt.x, (pt.y - lift).max(feld.top() + 3.0)));
            }
            kurve::linie(&p, &sh_pts, 1.4, theme::deckend(theme::eis(), 0.78 * dimm * late_vis));
        }
        _ => {}
    }

    // 5. Markierungen für Übergangs- und Dämpfungsfrequenz
    let x_ueb = x_hz(e.uebergang_hz);
    let y_ueb = y_t(t60_bei_frequenz(e, e.uebergang_hz));
    let x_dmp = x_hz(e.daempfung_hz);
    let y_dmp = y_t(t60_bei_frequenz(e, e.daempfung_hz));
    p.circle_filled(pos2(x_ueb, y_ueb), 3.5, theme::deckend(theme::OLED_TEXT, 0.9 * dimm));
    p.circle_filled(pos2(x_dmp, y_dmp), 3.5, theme::deckend(akz, 0.98 * dimm));

    // 6. Kopf-Telemetrie im OLED (Topologie · Ära · Freeze / Nur Wet)
    let kopf_l = format!("{} · {} · T60 {}", e.modus.name().to_uppercase(), e.aera.name().to_uppercase(), decay_kurz(e.decay_s));
    p.text(pos2(feld.left(), rect.top() + 5.0), Align2::LEFT_TOP, kopf_l, theme::schrift_semibold(theme::FS_MIKRO), theme::OLED_TEXT);
    let mut badges = String::new();
    if e.freeze {
        badges.push_str("FREEZE  ");
    }
    if e.nur_wet {
        badges.push_str("NUR WET");
    } else {
        badges.push_str(&format!("PRE {}", predelay_text(e)));
    }
    p.text(
        pos2(feld.right(), rect.top() + 5.0),
        Align2::RIGHT_TOP,
        badges,
        theme::schrift_semibold(theme::FS_MIKRO),
        if e.freeze { theme::eis() } else { theme::OLED_DIM },
    );

    // 7. Rechte Meter-Spalte: Wet L/R + Ducking GR
    let m_rect = Rect::from_min_max(pos2(feld.right() + theme::abstand::M, feld.top()), pos2(rect.right() - theme::abstand::S, feld.bottom()));
    let col_b = ((m_rect.width() - 4.0) / 3.0).max(4.0);
    let db_norm = |lin: f32| -> f32 {
        if lin <= 1e-5 { 0.0 } else { ((20.0 * lin.log10() + 48.0) / 48.0).clamp(0.0, 1.0) }
    };
    let bars = [(db_norm(wet_l), akz), (db_norm(wet_r), akz), ((duck_db / 18.0).clamp(0.0, 1.0), theme::amber())];
    for (idx, (val, farbe)) in bars.into_iter().enumerate() {
        let bx = m_rect.left() + idx as f32 * (col_b + 2.0);
        let br = Rect::from_min_max(pos2(bx, m_rect.top()), pos2(bx + col_b, m_rect.bottom()));
        p.rect_filled(br, theme::ecke_s(), theme::kurve_raster());
        if val > 0.005 {
            let h = val * br.height();
            let fill = if idx == 2 {
                // Ducking wächst von oben nach unten (Gain-Reduction!)
                Rect::from_min_max(br.min, pos2(br.right(), br.top() + h))
            } else {
                Rect::from_min_max(pos2(br.left(), br.bottom() - h), br.max)
            };
            p.rect_filled(fill, theme::ecke_s(), theme::deckend(farbe, 0.92 * dimm));
        }
    }
    p.text(
        pos2(m_rect.center().x, rect.bottom() - 2.0),
        Align2::CENTER_BOTTOM,
        if gross { "WET  GR" } else { "WET" },
        theme::schrift(theme::FS_MIKRO),
        theme::OLED_DIM,
    );
    p_out.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
}

// ---------------------------------------------------------------------------
// Warm-Creme 1:1-Analog-Platte (`ReverbModus::Plattenhall`)
// ---------------------------------------------------------------------------

/// Bakelit-Hardware-Poti für die Warm-Creme-Plattenfront mit Automations-Naht (`eigen::zeigen`/`bedient`),
/// Siebdruck-Label oben und tiefschwarzer Wert-Kapsel unten.
#[allow(clippy::too_many_arguments)]
fn platte_poti(
    ui: &mut Ui,
    mitte: Pos2,
    r: f32,
    id: Id,
    u: &Umfeld,
    param_id: u32,
    label: &str,
    modell: f64,
    stil: &PlattenStil,
    gedimmt: bool,
    ersatz: Option<&str>,
) -> Option<f64> {
    let b = reverb_param::bereich(param_id)?;
    let ctx = ui.ctx().clone();
    let gezeigt = super::zeigen(&ctx, u.plugin_id, param_id, b.normiert(modell));
    let mut v = gezeigt;
    let hilfe = reverb_param::name(param_id).unwrap_or(label);
    let flaeche = Rect::from_center_size(mitte, vec2(r * 2.5, r * 2.5));
    let mut opt = PotiOpt::neu(stil);
    opt.gedimmt = gedimmt || u.umgangen;
    opt.zweipolig = param_id == reverb_param::AUSGANG_DB;
    opt.striche = 11;
    let resp = analog_rack::hardware_poti(
        ui,
        flaeche,
        mitte,
        r,
        id,
        hilfe,
        modell,
        &mut v,
        b.normiert(b.standard),
        PotiArt::BakelitGeriffelt,
        &opt,
    );
    let mut neu = None;
    if resp.changed() {
        super::bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, v);
        neu = Some(b.wert(v));
    }
    let p = ui.painter();
    analog_rack::siebdruck(p, pos2(mitte.x, mitte.y - r - 11.0), Align2::CENTER_CENTER, label, false, stil, opt.gedimmt);
    let text = ersatz.map(str::to_string).unwrap_or_else(|| b.text(b.wert(v)));
    let kapsel = Rect::from_center_size(pos2(mitte.x, mitte.y + r + 14.0), vec2((r * 2.9).clamp(48.0, 68.0), 15.0));
    analog_rack::wert_kapsel(p, kapsel, &text, None, stil);
    neu
}

fn platte_decay_skala(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    u: &Umfeld,
    decay_s: f64,
    stil: &PlattenStil,
) -> Option<f64> {
    let b = reverb_param::bereich(reverb_param::DECAY)?;
    let ctx = ui.ctx().clone();
    let gezeigt = super::zeigen(&ctx, u.plugin_id, reverb_param::DECAY, b.normiert(decay_s * 1000.0));
    let mut v = gezeigt;
    let skala_r = Rect::from_min_max(pos2(rect.left(), rect.top() + 14.0), pos2(rect.right(), rect.bottom() - 18.0));
    let p = ui.painter();
    analog_rack::siebdruck(p, pos2(rect.center().x, rect.top() + 6.0), Align2::CENTER_CENTER, "NACHHALL", true, stil, u.umgangen);
    let resp = analog_rack::platte_zeit_skala(
        ui,
        skala_r,
        id,
        "Nachhallzeit",
        decay_s * 1000.0,
        &mut v,
        b.normiert(b.standard),
        u.umgangen,
    );
    let mut neu = None;
    if resp.changed() {
        super::bedient(&ctx, &resp, u.plugin_id, reverb_param::DECAY, gezeigt, v);
        neu = Some(b.wert(v) * 0.001);
    }
    let kapsel = Rect::from_min_max(pos2(rect.left() + 2.0, rect.bottom() - 15.0), pos2(rect.right() - 2.0, rect.bottom()));
    analog_rack::wert_kapsel(ui.painter(), kapsel, &decay_kurz(b.wert(v) * 0.001), Some(stil.schild_fg), stil);
    neu
}

fn vu_norm(wl: f32, wr: f32, umgangen: bool) -> f32 {
    if umgangen {
        return 0.04;
    }
    let sp = wl.max(wr);
    if sp <= 1e-5 {
        0.04
    } else {
        let db = 20.0 * sp.log10();
        ((db + 24.0) / 27.0).clamp(0.04, 0.98)
    }
}

/// Warm-Creme 1:1-Plattenfront im Geräte-Rack (`D`, passt sich nahtlos von 80 pt bis 260 pt Höhe an).
fn platte_kurz(ui: &mut Ui, rect: Rect, e: &mut ReverbEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-reverb-platte-kurz", u.plugin_id));
    let stil = PlattenStil::CREME_PLATTE;
    let ctx = ui.ctx().clone();
    let (wl, wr, _duck, _aktiv) = live_werte(u, &ctx);

    {
        let p = ui.painter();
        analog_rack::frontplatte(p, &ctx, rect, &stil);
        analog_rack::platte_innenrahmen(p, rect);
        analog_rack::schrauben_ecken(p, &ctx, rect, 11.0, 3.6);
    }

    if rect.width() < 220.0 || rect.height() < 74.0 {
        return;
    }

    // Kompaktes 1-Zeilen-Studio-Layout für niedrige Rack-Höhe (< 152 pt, z. B. Standard-Ansicht)
    if rect.height() < 152.0 {
        let innen = rect.shrink2(vec2(15.0, 9.0));
        let skala_b = 58.0;
        let skala_r = Rect::from_min_max(innen.min, pos2(innen.left() + skala_b, innen.bottom()));
        if let Some(neu_s) = platte_decay_skala(ui, skala_r, id.with("decay-skala-k"), u, e.decay_s, &stil) {
            e.decay_s = neu_s;
            e.preset_name.clear();
        }

        let vu_b = (innen.width() * 0.21).clamp(96.0, 128.0);
        let vu_r = Rect::from_min_max(
            pos2(skala_r.right() + theme::abstand::M, innen.top() + 2.0),
            pos2(skala_r.right() + theme::abstand::M + vu_b, innen.bottom() - 2.0),
        );
        analog_rack::analog_vu(ui.painter(), &ctx, vu_r, VuModus::Vu, vu_norm(wl, wr, u.umgangen), "HALL VU", true);

        let rechts = Rect::from_min_max(pos2(vu_r.right() + theme::abstand::M, innen.top()), innen.max);
        let top_h = theme::H_XS;
        let y0 = rechts.top();
        let mut x = rechts.left();
        let mod_r = Rect::from_min_size(pos2(x, y0), vec2(84.0, top_h));
        if let Some(i) = analog_rack::schaltung_auswahl(ui, mod_r, id.with("modus-k"), "Topologie", &ReverbModus::NAMEN, e.modus as usize, &stil) {
            e.modus = ReverbModus::aus_index(i);
            e.preset_name.clear();
        }
        x = mod_r.right() + theme::abstand::XS;

        let aera_b = 32.0;
        for (idx, &lbl) in AERA_KURZ.iter().enumerate() {
            let r = Rect::from_min_size(pos2(x, y0), vec2(aera_b, top_h));
            if analog_rack::platte_knopf(ui, r, id.with(("aera-k", idx)), lbl, ReverbAera::NAMEN[idx], e.aera as usize == idx, &stil).clicked() {
                e.aera = ReverbAera::aus_index(idx);
                e.preset_name.clear();
            }
            x = r.right() + theme::abstand::XXS;
        }
        x += theme::abstand::XS;

        let lampe_c = pos2(rechts.right() - 10.0, y0 + top_h * 0.5);
        analog_rack::pilot_lampe(ui.painter(), &ctx, lampe_c, 5.4, LampeArt::JuwelRot, !u.umgangen);
        let preset_r = Rect::from_min_max(pos2(x, y0), pos2((lampe_c.x - 14.0).max(x + 76.0), y0 + top_h));
        werks_preset_menue(ui, preset_r, id.with("preset-k"), e, Some(&stil));

        // Darunter: 4 geriffelte Bakelit-Potis + 2 verchromte Kippschalter
        let unten = Rect::from_min_max(pos2(rechts.left(), y0 + top_h + 6.0), rechts.max);
        let kipp_w = 68.0;
        let poti_bereich = Rect::from_min_max(unten.min, pos2(unten.right() - kipp_w - theme::abstand::S, unten.bottom()));
        let poti_y = poti_bereich.center().y - 1.0;
        let poti_r = (poti_bereich.height() * 0.19).clamp(11.0, 15.0);
        let sp = poti_bereich.width() / 4.0;
        let pre_ersatz = e.predelay_sync.then(|| e.predelay_note.name());
        if let Some(v) = platte_poti(ui, pos2(poti_bereich.left() + sp * 0.5, poti_y), poti_r, id.with("pk-pre"), u, reverb_param::PREDELAY_MS, "PRE-DEL", e.predelay_ms, &stil, e.predelay_sync, pre_ersatz) {
            e.predelay_ms = v;
            e.preset_name.clear();
        }
        if let Some(v) = platte_poti(ui, pos2(poti_bereich.left() + sp * 1.5, poti_y), poti_r, id.with("pk-dmp"), u, reverb_param::DAEMPFUNG_HZ, "DÄMPF.", e.daempfung_hz, &stil, false, None) {
            e.daempfung_hz = v;
            e.preset_name.clear();
        }
        if let Some(v) = platte_poti(ui, pos2(poti_bereich.left() + sp * 2.5, poti_y), poti_r, id.with("pk-mod"), u, reverb_param::MOD_TIEFE, "MOD", e.mod_tiefe, &stil, false, None) {
            e.mod_tiefe = v;
            e.preset_name.clear();
        }
        let mix_ersatz = e.nur_wet.then_some("Nur Wet");
        if let Some(v) = platte_poti(ui, pos2(poti_bereich.left() + sp * 3.5, poti_y), poti_r, id.with("pk-mix"), u, reverb_param::MIX, "MIX", e.mix, &stil, e.nur_wet, mix_ersatz) {
            e.mix = v;
            e.preset_name.clear();
        }

        let kipp_x = poti_bereich.right() + theme::abstand::S;
        let kipp_y = unten.center().y;
        if analog_rack::kippschalter_platte(ui, pos2(kipp_x + 17.0, kipp_y), id.with("kk-wet"), e.nur_wet, "WET", "MIX", &stil, "Nur Wet (Kill-Dry)").clicked() {
            e.nur_wet = !e.nur_wet;
        }
        if analog_rack::kippschalter_platte(ui, pos2(kipp_x + 51.0, kipp_y), id.with("kk-frz"), e.freeze, "HOLD", "FREI", &stil, "Freeze / Halten").clicked() {
            e.freeze = !e.freeze;
        }
        return;
    }

    let innen = rect.shrink2(vec2(16.0, 12.0));

    // 1. Obere Hardware-Leiste: Modus-Kapsel · Ära-Pillen · Preset-Menü · Pilot-Juwel
    let top_h = theme::H_S;
    let mut x = innen.left();
    let y0 = innen.top();
    let mod_r = Rect::from_min_size(pos2(x, y0), vec2(106.0, top_h));
    if let Some(i) = analog_rack::schaltung_auswahl(ui, mod_r, id.with("modus"), "Topologie", &ReverbModus::NAMEN, e.modus as usize, &stil) {
        e.modus = ReverbModus::aus_index(i);
        e.preset_name.clear();
    }
    x = mod_r.right() + theme::abstand::S;

    let aera_b = 38.0;
    for (idx, &lbl) in AERA_KURZ.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, y0), vec2(aera_b, top_h));
        if analog_rack::platte_knopf(ui, r, id.with(("aera", idx)), lbl, ReverbAera::NAMEN[idx], e.aera as usize == idx, &stil).clicked() {
            e.aera = ReverbAera::aus_index(idx);
            e.preset_name.clear();
        }
        x = r.right() + theme::abstand::XXS;
    }
    x += theme::abstand::XS;

    // Rechts: Rotes Glas-Juwel Pilot-Lämpchen + Typenschild-Text
    let lampe_c = pos2(innen.right() - 12.0, y0 + top_h * 0.5);
    analog_rack::pilot_lampe(ui.painter(), &ctx, lampe_c, 6.2, LampeArt::JuwelRot, !u.umgangen);
    let preset_rechts = lampe_c.x - 18.0;
    let preset_r = Rect::from_min_max(pos2(x, y0), pos2((preset_rechts).max(x + 96.0), y0 + top_h));
    werks_preset_menue(ui, preset_r, id.with("preset"), e, Some(&stil));

    // 2. Hauptbereich darunter: Links mechanische Nachhall-Skala, rechts oben VU + Kippschalter, rechts unten 5 Bakelit-Potis
    let body = Rect::from_min_max(pos2(innen.left(), y0 + top_h + theme::abstand::S), innen.max);
    let skala_b = 76.0;
    let skala_r = Rect::from_min_max(body.min, pos2(body.left() + skala_b, body.bottom()));
    if let Some(neu_s) = platte_decay_skala(ui, skala_r, id.with("decay-skala"), u, e.decay_s, &stil) {
        e.decay_s = neu_s;
        e.preset_name.clear();
    }

    let rechts = Rect::from_min_max(pos2(skala_r.right() + theme::abstand::L, body.top()), body.max);
    let obere_h = (rechts.height() * 0.45).clamp(64.0, 84.0);
    let vu_b = (rechts.width() * 0.46).clamp(150.0, 230.0);
    let vu_r = Rect::from_min_size(rechts.min, vec2(vu_b, obere_h));
    analog_rack::analog_vu(ui.painter(), &ctx, vu_r, VuModus::Vu, vu_norm(wl, wr, u.umgangen), "HALL VU", true);

    // Rechts neben VU: Typenschild & 3 verchromte Kippschalter (WET / HOLD / SYNC)
    let kipp_bereich = Rect::from_min_max(pos2(vu_r.right() + theme::abstand::L, rechts.top()), pos2(rechts.right(), rechts.top() + obere_h));
    analog_rack::siebdruck(
        ui.painter(),
        pos2(kipp_bereich.center().x, kipp_bereich.top() + 5.0),
        Align2::CENTER_CENTER,
        "OSY-124 · HALLPLATTE",
        true,
        &stil,
        false,
    );
    let kipp_y = kipp_bereich.top() + obere_h * 0.60;
    let kw = kipp_bereich.width() / 3.0;
    if analog_rack::kippschalter_platte(ui, pos2(kipp_bereich.left() + kw * 0.5, kipp_y), id.with("k-wet"), e.nur_wet, "WET", "MIX", &stil, "Nur Wet (Kill-Dry)").clicked() {
        e.nur_wet = !e.nur_wet;
    }
    if analog_rack::kippschalter_platte(ui, pos2(kipp_bereich.left() + kw * 1.5, kipp_y), id.with("k-frz"), e.freeze, "HOLD", "FREI", &stil, "Freeze / Halten").clicked() {
        e.freeze = !e.freeze;
    }
    if analog_rack::kippschalter_platte(ui, pos2(kipp_bereich.left() + kw * 2.5, kipp_y), id.with("k-sync"), e.predelay_sync, "SYNC", "MS", &stil, "Pre-Delay Tempo-Sync").clicked() {
        e.predelay_sync = !e.predelay_sync;
    }

    // Unten rechts: 6 geriffelte Bakelit-Potis (PRE-DELAY · DÄMPFUNG · EARLY · LATE · MOD · MIX)
    let poti_y = rechts.top() + obere_h + (rechts.height() - obere_h) * 0.46;
    let poti_r = ((rechts.height() - obere_h) * 0.22).clamp(15.0, 20.0);
    let schritt = rechts.width() / 6.0;
    let pre_ersatz = e.predelay_sync.then(|| e.predelay_note.name());
    if let Some(v) = platte_poti(ui, pos2(rechts.left() + schritt * 0.5, poti_y), poti_r, id.with("p-pre"), u, reverb_param::PREDELAY_MS, "PRE-DEL", e.predelay_ms, &stil, e.predelay_sync, pre_ersatz) {
        e.predelay_ms = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(rechts.left() + schritt * 1.5, poti_y), poti_r, id.with("p-dmp"), u, reverb_param::DAEMPFUNG_HZ, "DÄMPF.", e.daempfung_hz, &stil, false, None) {
        e.daempfung_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(rechts.left() + schritt * 2.5, poti_y), poti_r, id.with("p-er"), u, reverb_param::FRUEH_PEGEL, "EARLY", e.frueh_pegel, &stil, false, None) {
        e.frueh_pegel = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(rechts.left() + schritt * 3.5, poti_y), poti_r, id.with("p-lt"), u, reverb_param::SPAET_PEGEL, "LATE", e.spaet_pegel, &stil, false, None) {
        e.spaet_pegel = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(rechts.left() + schritt * 4.5, poti_y), poti_r, id.with("p-mod"), u, reverb_param::MOD_TIEFE, "MOD", e.mod_tiefe, &stil, false, None) {
        e.mod_tiefe = v;
        e.preset_name.clear();
    }
    let mix_ersatz = e.nur_wet.then_some("Nur Wet");
    if let Some(v) = platte_poti(ui, pos2(rechts.left() + schritt * 5.5, poti_y), poti_r, id.with("p-mix"), u, reverb_param::MIX, "MIX", e.mix, &stil, e.nur_wet, mix_ersatz) {
        e.mix = v;
        e.preset_name.clear();
    }
}

/// Großes Warm-Creme 1:1-Analog-Detail-Popout für den Plattenhall-Modus (`900 × 520`).
fn platte_fenster(ui: &mut Ui, e: &mut ReverbEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-reverb-platte-fenster", u.plugin_id));
    let stil = PlattenStil::CREME_PLATTE;
    let ctx = ui.ctx().clone();
    let (wl, wr, duck_db, _aktiv) = live_werte(u, &ctx);
    let aussen = ui.max_rect();

    {
        let p = ui.painter();
        analog_rack::frontplatte(p, &ctx, aussen, &stil);
        analog_rack::platte_innenrahmen(p, aussen);
        analog_rack::schrauben_ecken(p, &ctx, aussen, 16.0, 5.2);
    }

    let gesamt = aussen.shrink2(vec2(26.0, 20.0));
    if gesamt.width() < 520.0 || gesamt.height() < 340.0 {
        return;
    }

    // --- 1. Obere Studio-Leiste: Modus-Umschalter · Ära · < Preset > · Standard
    let top_h = theme::H_M;
    let mut x = gesamt.left();
    let y0 = gesamt.top();
    for (idx, &lbl) in MODUS_KURZ.iter().enumerate() {
        let b = if idx == 4 { 66.0 } else { 56.0 };
        let r = Rect::from_min_size(pos2(x, y0), vec2(b, top_h));
        if analog_rack::platte_knopf(ui, r, id.with(("fm", idx)), lbl, ReverbModus::NAMEN[idx], e.modus as usize == idx, &stil).clicked() {
            e.modus = ReverbModus::aus_index(idx);
            e.preset_name.clear();
        }
        x = r.right() + theme::abstand::XXS;
    }
    x += theme::abstand::M;
    for (idx, &lbl) in AERA_KURZ.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, y0), vec2(44.0, top_h));
        if analog_rack::platte_knopf(ui, r, id.with(("fa", idx)), lbl, ReverbAera::NAMEN[idx], e.aera as usize == idx, &stil).clicked() {
            e.aera = ReverbAera::aus_index(idx);
            e.preset_name.clear();
        }
        x = r.right() + theme::abstand::XXS;
    }

    let std_b = 68.0;
    let step_b = 24.0;
    let preset_b = 196.0f32.min((gesamt.right() - x - std_b - 2.0 * step_b - 24.0).max(120.0));
    let mut rx = gesamt.right() - std_b;
    if analog_rack::platte_knopf(ui, Rect::from_min_size(pos2(rx, y0), vec2(std_b, top_h)), id.with("f-std"), "Standard", "Auf Standard-Platte zurücksetzen", false, &stil).clicked() {
        *e = reverb_werks_preset("Platte · Studio Vocal Gold").unwrap_or_default();
    }
    rx -= theme::abstand::XS + step_b;
    if analog_rack::platte_knopf(ui, Rect::from_min_size(pos2(rx, y0), vec2(step_b, top_h)), id.with("f-next"), ">", "Nächstes Preset", false, &stil).clicked() {
        preset_weiterschalten(e, 1);
    }
    rx -= theme::abstand::XXS + preset_b;
    werks_preset_menue(ui, Rect::from_min_size(pos2(rx, y0), vec2(preset_b, top_h)), id.with("f-preset"), e, Some(&stil));
    rx -= theme::abstand::XXS + step_b;
    if analog_rack::platte_knopf(ui, Rect::from_min_size(pos2(rx, y0), vec2(step_b, top_h)), id.with("f-prev"), "<", "Vorheriges Preset", false, &stil).clicked() {
        preset_weiterschalten(e, -1);
    }

    // --- 2. Obere Instrumenten-Sektion: Mechanische Nachhall-Skala | großes Glas-VU | Studio-Schild + Kippschalter + Early/Late-Trio
    let mid_y = y0 + top_h + theme::abstand::M;
    let mid_h = (gesamt.height() * 0.43).clamp(164.0, 206.0);

    let skala_r = Rect::from_min_size(pos2(gesamt.left(), mid_y), vec2(104.0, mid_h));
    if let Some(neu_s) = platte_decay_skala(ui, skala_r, id.with("f-decay-skala"), u, e.decay_s, &stil) {
        e.decay_s = neu_s;
        e.preset_name.clear();
    }

    let vu_x = skala_r.right() + theme::abstand::XL;
    let vu_b = (gesamt.width() * 0.35).clamp(232.0, 310.0);
    let vu_r = Rect::from_min_size(pos2(vu_x, mid_y + 6.0), vec2(vu_b, mid_h - 12.0));
    analog_rack::analog_vu(ui.painter(), &ctx, vu_r, VuModus::Vu, vu_norm(wl, wr, u.umgangen), "OSYNTH · HALL VU", true);

    let panel_r = Rect::from_min_max(pos2(vu_r.right() + theme::abstand::XL, mid_y), pos2(gesamt.right(), mid_y + mid_h));
    // Typenschild + Rotes Glas-Juwel Pilot-Lämpchen oben
    let schild = Rect::from_min_size(pos2(panel_r.left(), panel_r.top() + 4.0), vec2(panel_r.width() - 36.0, 26.0));
    analog_rack::typenschild_band(ui.painter(), schild, &stil);
    ui.painter().text(
        schild.center(),
        Align2::CENTER_CENTER,
        "OSY-124 · HALLPLATTE",
        theme::schrift_bold(theme::FS_BASIS),
        stil.schild_fg,
    );
    analog_rack::pilot_lampe(ui.painter(), &ctx, pos2(panel_r.right() - 13.0, schild.center().y), 7.8, LampeArt::JuwelRot, !u.umgangen);

    // 3 verchromte Kippschalter (bei aktivem Pre-Delay-Sync daneben die Notenwahl)
    let kipp_y = schild.bottom() + 27.0;
    let kipp_w = if e.predelay_sync { panel_r.width() * 0.72 } else { panel_r.width() };
    let kw = kipp_w / 3.0;
    if analog_rack::kippschalter_platte(ui, pos2(panel_r.left() + kw * 0.5, kipp_y), id.with("fk-wet"), e.nur_wet, "NUR WET", "MIX", &stil, "Kill-Dry umschalten").clicked() {
        e.nur_wet = !e.nur_wet;
    }
    if analog_rack::kippschalter_platte(ui, pos2(panel_r.left() + kw * 1.5, kipp_y), id.with("fk-frz"), e.freeze, "FREEZE", "FREI", &stil, "Hall einfrieren").clicked() {
        e.freeze = !e.freeze;
    }
    if analog_rack::kippschalter_platte(ui, pos2(panel_r.left() + kw * 2.5, kipp_y), id.with("fk-sync"), e.predelay_sync, "SYNC", "MS", &stil, "Pre-Delay Tempo-Sync").clicked() {
        e.predelay_sync = !e.predelay_sync;
    }
    if e.predelay_sync {
        let note_x = panel_r.left() + kipp_w + theme::abstand::XS;
        let note_r = Rect::from_min_size(pos2(note_x, kipp_y - theme::H_S * 0.5), vec2((panel_r.right() - note_x).max(60.0), theme::H_S));
        if let Some(i) = analog_rack::schaltung_auswahl(ui, note_r, id.with("fp-note"), "Pre-Delay Note", &ReverbPreDelayNote::NAMEN, e.predelay_note as usize, &stil) {
            e.predelay_note = ReverbPreDelayNote::aus_index(i);
            e.preset_name.clear();
        }
    }

    // Darunter: Dragonfly-Reflexions-Trio (EARLY · ER SEND · LATE) als 3 Bakelit-Potis
    let er_r = (panel_r.height() * 0.084).clamp(13.0, 16.5);
    let er_y = panel_r.bottom() - (er_r + 22.0);
    let er_sp = panel_r.width() / 3.0;
    if let Some(v) = platte_poti(ui, pos2(panel_r.left() + er_sp * 0.5, er_y), er_r, id.with("fp-er-lvl"), u, reverb_param::FRUEH_PEGEL, "EARLY", e.frueh_pegel, &stil, false, None) {
        e.frueh_pegel = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(panel_r.left() + er_sp * 1.5, er_y), er_r, id.with("fp-er-snd"), u, reverb_param::FRUEH_SEND, "ER SEND", e.frueh_send, &stil, false, None) {
        e.frueh_send = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(panel_r.left() + er_sp * 2.5, er_y), er_r, id.with("fp-lt-lvl"), u, reverb_param::SPAET_PEGEL, "LATE", e.spaet_pegel, &stil, false, None) {
        e.spaet_pegel = v;
        e.preset_name.clear();
    }

    // --- 3. Untere Sektion: 2 Reihen à 7 geriffelte Bakelit-Potis (alle 14 Hauptparameter greifbar)
    let deck = Rect::from_min_max(pos2(gesamt.left(), mid_y + mid_h + theme::abstand::M), gesamt.max);
    let reihe_h = deck.height() * 0.5;
    let poti_r = (reihe_h * 0.24).clamp(17.0, 23.0);
    let sp = deck.width() / 7.0;
    let y1 = deck.top() + reihe_h * 0.48;
    let y2 = deck.top() + reihe_h * 1.48;

    let pre_ersatz = e.predelay_sync.then(|| e.predelay_note.name());
    if let Some(v) = platte_poti(ui, pos2(deck.left() + sp * 0.5, y1), poti_r, id.with("fp-pre"), u, reverb_param::PREDELAY_MS, "PRE-DELAY", e.predelay_ms, &stil, e.predelay_sync, pre_ersatz) {
        e.predelay_ms = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(deck.left() + sp * 1.5, y1), poti_r, id.with("fp-gr"), u, reverb_param::GROESSE, "GRÖSSE", e.groesse, &stil, false, None) {
        e.groesse = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(deck.left() + sp * 2.5, y1), poti_r, id.with("fp-dif"), u, reverb_param::DIFFUSION, "DIFFUSION", e.diffusion, &stil, false, None) {
        e.diffusion = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(deck.left() + sp * 3.5, y1), poti_r, id.with("fp-dmp"), u, reverb_param::DAEMPFUNG_HZ, "DÄMPFUNG", e.daempfung_hz, &stil, false, None) {
        e.daempfung_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(deck.left() + sp * 4.5, y1), poti_r, id.with("fp-bass"), u, reverb_param::BASS_MULT, "BASS-MULT", e.bass_mult, &stil, false, None) {
        e.bass_mult = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(deck.left() + sp * 5.5, y1), poti_r, id.with("fp-ueb"), u, reverb_param::UEBERGANG_HZ, "ÜBERGANG", e.uebergang_hz, &stil, false, None) {
        e.uebergang_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(deck.left() + sp * 6.5, y1), poti_r, id.with("fp-br"), u, reverb_param::BREITE, "BREITE", e.breite, &stil, false, None) {
        e.breite = v;
        e.preset_name.clear();
    }

    if let Some(v) = platte_poti(ui, pos2(deck.left() + sp * 0.5, y2), poti_r, id.with("fp-hp"), u, reverb_param::HP_HZ, "HOCHPASS", e.hp_hz, &stil, false, None) {
        e.hp_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(deck.left() + sp * 1.5, y2), poti_r, id.with("fp-lp"), u, reverb_param::LP_HZ, "TIEFPASS", e.lp_hz, &stil, false, None) {
        e.lp_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(deck.left() + sp * 2.5, y2), poti_r, id.with("fp-mt"), u, reverb_param::MOD_TIEFE, "MOD TIEFE", e.mod_tiefe, &stil, false, None) {
        e.mod_tiefe = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(deck.left() + sp * 3.5, y2), poti_r, id.with("fp-mr"), u, reverb_param::MOD_RATE_HZ, "MOD RATE", e.mod_rate_hz, &stil, false, None) {
        e.mod_rate_hz = v;
        e.preset_name.clear();
    }
    let duck_ersatz = (duck_db > 0.1).then(|| format!("−{} dB", theme::zahl(duck_db as f64, 1)));
    if let Some(v) = platte_poti(ui, pos2(deck.left() + sp * 4.5, y2), poti_r, id.with("fp-duck"), u, reverb_param::DUCKING, if u.sidechain_gewaehlt { "DUCK (SC)" } else { "DUCKING" }, e.ducking, &stil, false, duck_ersatz.as_deref()) {
        e.ducking = v;
        e.preset_name.clear();
    }
    let mix_ersatz = e.nur_wet.then_some("Nur Wet");
    if let Some(v) = platte_poti(ui, pos2(deck.left() + sp * 5.5, y2), poti_r, id.with("fp-mix"), u, reverb_param::MIX, "MIX", e.mix, &stil, e.nur_wet, mix_ersatz) {
        e.mix = v;
        e.preset_name.clear();
    }
    if let Some(v) = platte_poti(ui, pos2(deck.left() + sp * 6.5, y2), poti_r, id.with("fp-out"), u, reverb_param::AUSGANG_DB, "AUSGANG", e.ausgang_db, &stil, false, None) {
        e.ausgang_db = v;
        e.preset_name.clear();
    }
}

// ---------------------------------------------------------------------------
// OSYNTH Digitale A-Linie (`Konzertsaal`, `Raum`, `Federhall`, `Shimmer`)
// ---------------------------------------------------------------------------

/// Kurzfassung von OSYNTH Raumhall im Geräte-Rack (`D`, Breite `KURZ_BREITE`).
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut ReverbEinstellung, u: &Umfeld) {
    if e.modus == ReverbModus::Plattenhall {
        platte_kurz(ui, rect, e, u);
        return;
    }
    let id = Id::unique(("osynth-reverb-kurz", u.plugin_id));
    let ctx = ui.ctx().clone();
    let (wl, wr, duck_db, _aktiv) = live_werte(u, &ctx);
    let p = ui.painter().clone();
    let gap = theme::abstand::S;
    if rect.width() < 220.0 || rect.height() < 70.0 {
        return;
    }
    let kompakt = rect.height() < 148.0;

    // --- 1. Kopfzeile: 5×7 Dot-Matrix + Kategorisiertes Preset-Menü + Modus-Auswahl
    let kopf_h = if kompakt { theme::H_S } else { theme::H_M };
    let kopf_r = Rect::from_min_size(rect.min, vec2(rect.width(), kopf_h));
    let preset_b = 144.0f32.min(rect.width() * 0.24);
    let mod_b = 196.0f32.min(rect.width() * 0.34);
    let dm_b = (kopf_r.width() - preset_b - mod_b - 2.0 * gap).max(120.0);
    let dm_r = Rect::from_min_size(kopf_r.min, vec2(dm_b, kopf_h));

    let titel = format!("{} · {}", e.modus.name().to_uppercase(), e.aera.name().to_uppercase());
    let rechts_dm = if e.freeze {
        format!("{} FREEZE", decay_dm(e.decay_s))
    } else if e.nur_wet {
        format!("{} WET", decay_dm(e.decay_s))
    } else {
        format!("{} {:2.0}%", decay_dm(e.decay_s), e.mix * 100.0)
    };
    let led_col = LedFarbe::Orange;
    dotmatrix::leiste(&p, &ctx, dm_r, if kompakt { 1.5 } else { 1.7 }, &[(&titel, led_col)], &[(&rechts_dm, LedFarbe::Weiss)]);

    let pr = Rect::from_min_size(pos2(dm_r.right() + gap, kopf_r.top()), vec2(preset_b, kopf_h));
    werks_preset_menue(ui, pr, id.with("preset"), e, None);

    let mr = Rect::from_min_max(pos2(pr.right() + gap, kopf_r.top()), pos2(kopf_r.right(), kopf_r.bottom()));
    if let Some(i) = bedien::umschalter(ui, mr, id.with("modus"), "Topologie", &MODUS_KURZ, e.modus as usize) {
        e.modus = ReverbModus::aus_index(i);
        e.preset_name.clear();
    }

    // --- 2. Körper: Links OLED-Abklingkurve, rechts Ära/Schalter + 2×3 A-Encoder
    let body = Rect::from_min_max(pos2(rect.left(), kopf_r.bottom() + if kompakt { theme::abstand::XS } else { gap }), rect.max);
    let deck_b = 310.0f32.min(body.width() * 0.50);
    let oled_r = Rect::from_min_max(body.min, pos2(body.right() - deck_b - gap, body.bottom()));
    oled_hall_display(ui, oled_r, e, u, wl, wr, duck_db, false);

    let deck = Rect::from_min_max(pos2(oled_r.right() + gap, body.top()), body.max);
    let akz = modus_farbe(e.modus);
    let mut y = deck.top();

    // Zeile 0 (nur bei normaler Höhe; im Kompakt-Rack direkt 2×3 A-Encoder, damit nichts überläuft!)
    if !kompakt {
        let btn_h = theme::H_XS + 2.0;
        let aera_w = (deck.width() * 0.48).max(114.0);
        if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(aera_w, btn_h)), id.with("aera"), "Ära", &AERA_KURZ, e.aera as usize) {
            e.aera = ReverbAera::aus_index(i);
            e.preset_name.clear();
        }
        let rest_x = deck.left() + aera_w + theme::abstand::XS;
        let sw_b = ((deck.right() - rest_x) - theme::abstand::XS) * 0.5;
        if bedien::schalter(ui, Rect::from_min_size(pos2(rest_x, y), vec2(sw_b, btn_h)), id.with("wet"), "Nur Wet", "Kill-Dry für Send-Bus", e.nur_wet).clicked() {
            e.nur_wet = !e.nur_wet;
        }
        if bedien::schalter(ui, Rect::from_min_size(pos2(rest_x + sw_b + theme::abstand::XS, y), vec2(sw_b, btn_h)), id.with("frz"), "Freeze", "Hall einfrieren", e.freeze).clicked() {
            e.freeze = !e.freeze;
        }
        y += btn_h + theme::abstand::S;
    }

    let z_gap = if kompakt { theme::abstand::XS } else { theme::abstand::S };
    let einreihig = kompakt && deck.height() < 2.0 * REGLER_H + z_gap;
    // 2×3 A-Encoder (im Einzeiler-Kompakt-Rack: Decay · Dämpf. · Mix + Ära/Nur Wet/Freeze darunter!)
    let sp = (deck.width() - 2.0 * theme::abstand::XS) / 3.0;
    if einreihig {
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(sp, REGLER_H)), id.with("dec"), u, reverb_param::DECAY, "Decay", e.decay_s * 1000.0, akz, false, None) {
            e.decay_s = v * 0.001;
            e.preset_name.clear();
        }
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + sp + theme::abstand::XS, y), vec2(sp, REGLER_H)), id.with("dmp"), u, reverb_param::DAEMPFUNG_HZ, "Dämpf.", e.daempfung_hz, theme::knob_value(), false, None) {
            e.daempfung_hz = v;
            e.preset_name.clear();
        }
        let mix_ersatz = e.nur_wet.then_some("Nur Wet");
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (sp + theme::abstand::XS), y), vec2(sp, REGLER_H)), id.with("mix"), u, reverb_param::MIX, "Mix", e.mix, akz, e.nur_wet, mix_ersatz) {
            e.mix = v;
            e.preset_name.clear();
        }
        y += REGLER_H + z_gap;
        let btn_h = theme::H_XS + 2.0;
        if y + btn_h <= deck.bottom() + 2.0 {
            let aera_w = (deck.width() * 0.48).max(114.0);
            if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(aera_w, btn_h)), id.with("aera-k"), "Ära", &AERA_KURZ, e.aera as usize) {
                e.aera = ReverbAera::aus_index(i);
                e.preset_name.clear();
            }
            let rest_x = deck.left() + aera_w + theme::abstand::XS;
            let sw_b = ((deck.right() - rest_x) - theme::abstand::XS) * 0.5;
            if bedien::schalter(ui, Rect::from_min_size(pos2(rest_x, y), vec2(sw_b, btn_h)), id.with("wet-k"), "Nur Wet", "Kill-Dry für Send-Bus", e.nur_wet).clicked() {
                e.nur_wet = !e.nur_wet;
            }
            if bedien::schalter(ui, Rect::from_min_size(pos2(rest_x + sw_b + theme::abstand::XS, y), vec2(sw_b, btn_h)), id.with("frz-k"), "Freeze", "Hall einfrieren", e.freeze).clicked() {
                e.freeze = !e.freeze;
            }
        }
        return;
    }

    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(sp, REGLER_H)), id.with("dec"), u, reverb_param::DECAY, "Decay", e.decay_s * 1000.0, akz, false, None) {
        e.decay_s = v * 0.001;
        e.preset_name.clear();
    }
    let pre_ersatz = e.predelay_sync.then(|| e.predelay_note.name());
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + sp + theme::abstand::XS, y), vec2(sp, REGLER_H)), id.with("pre"), u, reverb_param::PREDELAY_MS, "Pre-Del", e.predelay_ms, theme::knob_value(), e.predelay_sync, pre_ersatz) {
        e.predelay_ms = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (sp + theme::abstand::XS), y), vec2(sp, REGLER_H)), id.with("dmp"), u, reverb_param::DAEMPFUNG_HZ, "Dämpf.", e.daempfung_hz, theme::knob_value(), false, None) {
        e.daempfung_hz = v;
        e.preset_name.clear();
    }
    y += REGLER_H + z_gap;

    if y + REGLER_H <= deck.bottom() + 4.0 {
        if e.modus == ReverbModus::Shimmer {
            if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(sp, REGLER_H)), id.with("shm"), u, reverb_param::SHIMMER_ANTEIL, "Shimmer", e.shimmer_anteil, theme::violett(), false, None) {
                e.shimmer_anteil = v;
                e.preset_name.clear();
            }
        } else if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(sp, REGLER_H)), id.with("gr"), u, reverb_param::GROESSE, "Größe", e.groesse, theme::knob_value(), false, None) {
            e.groesse = v;
            e.preset_name.clear();
        }
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + sp + theme::abstand::XS, y), vec2(sp, REGLER_H)), id.with("mod"), u, reverb_param::MOD_TIEFE, "Mod", e.mod_tiefe, theme::knob_value(), false, None) {
            e.mod_tiefe = v;
            e.preset_name.clear();
        }
        let mix_ersatz = e.nur_wet.then_some("Nur Wet");
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (sp + theme::abstand::XS), y), vec2(sp, REGLER_H)), id.with("mix"), u, reverb_param::MIX, "Mix", e.mix, akz, e.nur_wet, mix_ersatz) {
            e.mix = v;
            e.preset_name.clear();
        }
        y += REGLER_H + z_gap;
    }

    // Zeile 3 (wenn genug Höhe): Dragonfly Early / Early Send / Late direkt im Inline-Rack
    if y + REGLER_H <= deck.bottom() + 2.0 {
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(sp, REGLER_H)), id.with("er-lvl"), u, reverb_param::FRUEH_PEGEL, "Early", e.frueh_pegel, theme::eis(), false, None) {
            e.frueh_pegel = v;
            e.preset_name.clear();
        }
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + sp + theme::abstand::XS, y), vec2(sp, REGLER_H)), id.with("er-snd"), u, reverb_param::FRUEH_SEND, "ER Send", e.frueh_send, theme::knob_value(), false, None) {
            e.frueh_send = v;
            e.preset_name.clear();
        }
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (sp + theme::abstand::XS), y), vec2(sp, REGLER_H)), id.with("lt-lvl"), u, reverb_param::SPAET_PEGEL, "Late", e.spaet_pegel, akz, false, None) {
            e.spaet_pegel = v;
            e.preset_name.clear();
        }
    }
}

/// Großes Detail-Popout-Fenster von OSYNTH Raumhall.
pub fn fenster(ui: &mut Ui, e: &mut ReverbEinstellung, u: &Umfeld) {
    if e.modus == ReverbModus::Plattenhall {
        platte_fenster(ui, e, u);
        return;
    }
    let id = Id::unique(("osynth-reverb-fenster", u.plugin_id));
    let ctx = ui.ctx().clone();
    let (wl, wr, duck_db, _aktiv) = live_werte(u, &ctx);
    let aussen = ui.max_rect();
    ui.painter().rect_filled(aussen, 0.0, theme::panel());
    let gesamt = aussen.shrink(theme::abstand::XL);
    if gesamt.width() < 520.0 || gesamt.height() < 340.0 {
        return;
    }
    let p = ui.painter().clone();
    let gap = theme::abstand::M;
    let akz = modus_farbe(e.modus);

    // --- 1. Kopfzeile: Dot-Matrix + < Preset > + Standard
    let kopf_h = theme::H_M + 2.0;
    let kopf_r = Rect::from_min_size(gesamt.min, vec2(gesamt.width(), kopf_h));
    let step_b = theme::H_M;
    let preset_b = 206.0;
    let std_b = 72.0;
    let rechts_b = 2.0 * step_b + preset_b + std_b + 3.0 * theme::abstand::XS;
    let dm_b = (kopf_r.width() - rechts_b - gap).max(180.0);
    let dm_r = Rect::from_min_size(kopf_r.min, vec2(dm_b, kopf_h));

    let preset_lbl = preset_kurz_anzeige(e).to_uppercase();
    let status_rechts = format!("{}  {}", decay_dm(e.decay_s), e.aera.name().to_uppercase());
    dotmatrix::leiste(&p, &ctx, dm_r, 1.6, &[(&preset_lbl, LedFarbe::Orange)], &[(&status_rechts, LedFarbe::Weiss)]);

    let mut rx = dm_r.right() + gap;
    if bedien::schalter(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(step_b, kopf_h)), id.with("prev"), "<", "Vorheriges Werks-Preset", false).clicked() {
        preset_weiterschalten(e, -1);
    }
    rx += step_b + theme::abstand::XS;
    werks_preset_menue(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(preset_b, kopf_h)), id.with("preset-f"), e, None);
    rx += preset_b + theme::abstand::XS;
    if bedien::schalter(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(step_b, kopf_h)), id.with("next"), ">", "Nächstes Werks-Preset", false).clicked() {
        preset_weiterschalten(e, 1);
    }
    rx += step_b + theme::abstand::XS;
    if bedien::schalter(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2((kopf_r.right() - rx).max(52.0), kopf_h)), id.with("init"), "Standard", "Auf Standard-Raumhall zurücksetzen", false).clicked() {
        *e = ReverbEinstellung::default();
    }

    // --- 2. Topologie- & Ära-Leiste
    let bar_y = kopf_r.bottom() + theme::abstand::S;
    let bar_h = FELD_H;
    let mod_w = (gesamt.width() * 0.56).clamp(320.0, 440.0);
    if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(gesamt.left(), bar_y), vec2(mod_w, bar_h)), id.with("f-modus"), "Hall-Topologie", &ReverbModus::NAMEN, e.modus as usize) {
        e.modus = ReverbModus::aus_index(i);
        e.preset_name.clear();
    }
    let aera_x = gesamt.left() + mod_w + theme::abstand::M;
    let aera_w = 188.0f32.min((gesamt.right() - aera_x - 148.0).max(126.0));
    if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(aera_x, bar_y), vec2(aera_w, bar_h)), id.with("f-aera"), "Ära", &ReverbAera::NAMEN, e.aera as usize) {
        e.aera = ReverbAera::aus_index(i);
        e.preset_name.clear();
    }
    let sw_x = aera_x + aera_w + theme::abstand::M;
    let sw_w = ((gesamt.right() - sw_x) - theme::abstand::XS) * 0.5;
    if bedien::schalter(ui, Rect::from_min_size(pos2(sw_x, bar_y), vec2(sw_w, bar_h)), id.with("f-wet"), "Nur Wet", "Kill-Dry für Send/Return", e.nur_wet).clicked() {
        e.nur_wet = !e.nur_wet;
    }
    if bedien::schalter(ui, Rect::from_min_size(pos2(sw_x + sw_w + theme::abstand::XS, bar_y), vec2(sw_w, bar_h)), id.with("f-frz"), "Freeze", "Hall einfrieren", e.freeze).clicked() {
        e.freeze = !e.freeze;
    }

    // --- 3. Großes OLED-Abklingzeit- & Dämpfungs-Display
    let deck_h = 186.0;
    let oled_r = Rect::from_min_max(
        pos2(gesamt.left(), bar_y + bar_h + gap),
        pos2(gesamt.right(), (gesamt.bottom() - deck_h - gap).max(bar_y + bar_h + 116.0)),
    );
    oled_hall_display(ui, oled_r, e, u, wl, wr, duck_db, true);

    // --- 4. Unteres Bedienfeld: 4 symmetrische 2-Spalten-Sektionen
    //        (Zeit & Raum | Klang & Dämpfung | Mod & Shimmer | Reflexion & Mix)
    let inhalt = Rect::from_min_max(pos2(gesamt.left(), oled_r.bottom() + gap), gesamt.max);
    let w_ges = inhalt.width();
    let sep = theme::abstand::S;
    let w_s = ((w_ges - 6.0 * sep) * 0.25).max(150.0);
    let w_s1 = w_s;
    let w_s2 = w_s;
    let w_s3 = w_s;

    let mut sx = inhalt.left();
    let row0_y = inhalt.top() + 18.0;
    let row1_y = row0_y + REGLER_H + theme::abstand::M;
    let row2_y = row1_y + REGLER_H + theme::abstand::M;

    // Sektion 1: ZEIT & RAUM
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "ZEIT & RAUM", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    let k2_1 = (w_s1 - theme::abstand::XS) * 0.5;
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(k2_1, REGLER_H)), id.with("f-dec"), u, reverb_param::DECAY, "Decay", e.decay_s * 1000.0, akz, false, None) {
        e.decay_s = v * 0.001;
        e.preset_name.clear();
    }
    let pre_ersatz = e.predelay_sync.then(|| e.predelay_note.name());
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2_1 + theme::abstand::XS, row0_y), vec2(k2_1, REGLER_H)), id.with("f-pre"), u, reverb_param::PREDELAY_MS, "Pre-Delay", e.predelay_ms, theme::knob_value(), e.predelay_sync, pre_ersatz) {
        e.predelay_ms = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(k2_1, REGLER_H)), id.with("f-gr"), u, reverb_param::GROESSE, "Größe", e.groesse, theme::knob_value(), false, None) {
        e.groesse = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2_1 + theme::abstand::XS, row1_y), vec2(k2_1, REGLER_H)), id.with("f-dif"), u, reverb_param::DIFFUSION, "Diffusion", e.diffusion, theme::knob_value(), false, None) {
        e.diffusion = v;
        e.preset_name.clear();
    }
    let sync_b = 70.0;
    if bedien::schalter(ui, Rect::from_min_size(pos2(sx, row2_y + 4.0), vec2(sync_b, FELD_H)), id.with("f-sync"), if e.predelay_sync { "Sync An" } else { "Frei ms" }, "Pre-Delay zum Tempo synchronisieren", e.predelay_sync).clicked() {
        e.predelay_sync = !e.predelay_sync;
    }
    if e.predelay_sync {
        if let Some(i) = bedien::auswahl(ui, Rect::from_min_size(pos2(sx + sync_b + theme::abstand::XS, row2_y + 4.0), vec2(w_s1 - sync_b - theme::abstand::XS, FELD_H)), id.with("f-pnote"), "Pre-Delay Note", &ReverbPreDelayNote::NAMEN, e.predelay_note as usize) {
            e.predelay_note = ReverbPreDelayNote::aus_index(i);
            e.preset_name.clear();
        }
    }

    sx += w_s1 + sep;
    bedien::trenner(ui, sx, inhalt.top(), inhalt.bottom());
    sx += sep;

    // Sektion 2: KLANG & DÄMPFUNG
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "KLANG & DÄMPFUNG", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    let k2_2 = (w_s2 - theme::abstand::XS) * 0.5;
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(k2_2, REGLER_H)), id.with("f-dmp"), u, reverb_param::DAEMPFUNG_HZ, "Dämpfung", e.daempfung_hz, akz, false, None) {
        e.daempfung_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2_2 + theme::abstand::XS, row0_y), vec2(k2_2, REGLER_H)), id.with("f-bass"), u, reverb_param::BASS_MULT, "Bass-Mult", e.bass_mult, theme::knob_value(), false, None) {
        e.bass_mult = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(k2_2, REGLER_H)), id.with("f-ueb"), u, reverb_param::UEBERGANG_HZ, "Übergang", e.uebergang_hz, theme::knob_value(), false, None) {
        e.uebergang_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2_2 + theme::abstand::XS, row1_y), vec2(k2_2, REGLER_H)), id.with("f-hp"), u, reverb_param::HP_HZ, "Hochpass", e.hp_hz, theme::knob_value(), false, None) {
        e.hp_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row2_y), vec2(k2_2, REGLER_H)), id.with("f-lp"), u, reverb_param::LP_HZ, "Tiefpass", e.lp_hz, theme::knob_value(), false, None) {
        e.lp_hz = v;
        e.preset_name.clear();
    }

    sx += w_s2 + sep;
    bedien::trenner(ui, sx, inhalt.top(), inhalt.bottom());
    sx += sep;

    // Sektion 3: MODULATION & SHIMMER
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "MOD & SHIMMER", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    let k2_3 = (w_s3 - theme::abstand::XS) * 0.5;
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(k2_3, REGLER_H)), id.with("f-mt"), u, reverb_param::MOD_TIEFE, "Mod Tiefe", e.mod_tiefe, theme::knob_value(), false, None) {
        e.mod_tiefe = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2_3 + theme::abstand::XS, row0_y), vec2(k2_3, REGLER_H)), id.with("f-mr"), u, reverb_param::MOD_RATE_HZ, "Mod Rate", e.mod_rate_hz, theme::knob_value(), false, None) {
        e.mod_rate_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(k2_3, REGLER_H)), id.with("f-br"), u, reverb_param::BREITE, "Breite", e.breite, theme::knob_value(), false, None) {
        e.breite = v;
        e.preset_name.clear();
    }
    let ist_shimmer = e.modus == ReverbModus::Shimmer;
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2_3 + theme::abstand::XS, row1_y), vec2(k2_3, REGLER_H)), id.with("f-shm"), u, reverb_param::SHIMMER_ANTEIL, "Shimmer", e.shimmer_anteil, if ist_shimmer { theme::violett() } else { theme::t_3() }, !ist_shimmer, None) {
        e.shimmer_anteil = v;
        e.preset_name.clear();
    }
    if let Some(i) = bedien::auswahl(ui, Rect::from_min_size(pos2(sx, row2_y + 4.0), vec2(w_s3, FELD_H)), id.with("f-sh-int"), "Shimmer-Intervall", &ReverbShimmerIntervall::NAMEN, e.shimmer_intervall as usize) {
        e.shimmer_intervall = ReverbShimmerIntervall::aus_index(i);
        e.preset_name.clear();
    }

    sx += w_s3 + sep;
    bedien::trenner(ui, sx, inhalt.top(), inhalt.bottom());
    sx += sep;

    // Sektion 4: REFLEXION & MIX (2 Spalten: links Early / Early Send / Late, rechts Ducking / Mix / Ausgang)
    let w_s4 = (inhalt.right() - sx).max(150.0);
    let k2_4 = (w_s4 - theme::abstand::XS) * 0.5;
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "REFLEXION & MIX", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(k2_4, REGLER_H)), id.with("f-er-lvl"), u, reverb_param::FRUEH_PEGEL, "Early", e.frueh_pegel, theme::eis(), false, None) {
        e.frueh_pegel = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(k2_4, REGLER_H)), id.with("f-er-snd"), u, reverb_param::FRUEH_SEND, "ER Send", e.frueh_send, theme::knob_value(), false, None) {
        e.frueh_send = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row2_y), vec2(k2_4, REGLER_H)), id.with("f-lt-lvl"), u, reverb_param::SPAET_PEGEL, "Late", e.spaet_pegel, akz, false, None) {
        e.spaet_pegel = v;
        e.preset_name.clear();
    }

    let rx_s4 = sx + k2_4 + theme::abstand::XS;
    let duck_label = if duck_db > 0.1 { Some(format!("−{} dB", theme::zahl(duck_db as f64, 1))) } else { None };
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(rx_s4, row0_y), vec2(k2_4, REGLER_H)), id.with("f-duck"), u, reverb_param::DUCKING, if u.sidechain_gewaehlt { "Duck (SC)" } else { "Ducking" }, e.ducking, theme::amber(), false, duck_label.as_deref()) {
        e.ducking = v;
        e.preset_name.clear();
    }
    let mix_ersatz = e.nur_wet.then_some("Nur Wet");
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(rx_s4, row1_y), vec2(k2_4, REGLER_H)), id.with("f-mix"), u, reverb_param::MIX, "Mix", e.mix, akz, e.nur_wet, mix_ersatz) {
        e.mix = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(rx_s4, row2_y), vec2(k2_4, REGLER_H)), id.with("f-out"), u, reverb_param::AUSGANG_DB, "Ausgang", e.ausgang_db, theme::knob_value(), false, None) {
        e.ausgang_db = v;
        e.preset_name.clear();
    }
}
