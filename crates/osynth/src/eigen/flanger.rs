//! Oberfläche von OSYNTH Flanger (`OSY-139`) in der OSYNTH-A-Linie (`Nacht-Alu` & `Alu-Hell`,
//! 0-Hz-Idle) mit dezenter Vintage-Signatur für `Through-Zero`, `Tape` & `Jet-BBD`:
//!
//! * **5×7-Dot-Matrix-LED-Kopfzeile** (`THRU-ZERO · PDC 5MS`, bipolares Feedback).
//! * **Kategorisierter Zwei-Spalten-Preset-Browser** (`bedien::kategorie_preset_popup`) mit 24
//!   Werks-Presets in 6 Kategorien + `<`/`>`-Weiterschaltung.
//! * **Live-OLED-Kammfilter- & Through-Zero-Display**:
//!   - Berechnet und zeichnet den exakten analytischen Kammfilter-Amplitudengang `|H(f)|` (L/R,
//!     logarithmisch 50 Hz…16 kHz) passend zur momentanen Verzögerung und bipolarem Feedback.
//!   - Zeigt im `Through-Zero`-Modus eine eigene **Nullpunkt-Skala (`−4ms … 0 … +4ms`)** mit
//!     laufenden L/R-Tonkopf-Markierungen und glühender Nullpunkt-Achse bei `Δt = 0`.
//! * **Matte Typ-1-A-Encoder** in Inline-Kurzfassung (`kurz`) und 3-Sektionen-Detail-Popout (`fenster`).
use super::bedien::{self, FELD_H, REGLER_H, ReglerDaten};
use super::{Umfeld, kurve};
use crate::dotmatrix::{self, LedFarbe};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_modell::ModNote;
use osynth_modell::flanger::{
    FLANGER_WERKS_GRUPPEN, FLANGER_WERKS_PRESETS, FlangerEinstellung, FlangerModus, flanger_param,
    flanger_werks_preset,
};
use std::f32::consts::TAU;
use std::sync::atomic::Ordering;

/// Grundgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const GRUNDGROESSE: egui::Vec2 = vec2(860.0, 480.0);
/// Mindestgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const MINDESTGROESSE: egui::Vec2 = vec2(720.0, 420.0);
/// Breite im Geräte-Rack (`D`).
pub const KURZ_BREITE: f32 = 580.0;

fn modus_farbe(m: FlangerModus) -> Color32 {
    match m {
        FlangerModus::Klassisch => theme::eis(),
        FlangerModus::ThroughZero => theme::akzent(),
        FlangerModus::Tape => theme::amber(),
        FlangerModus::JetBbd => theme::violett(),
    }
}

fn led_farbe(m: FlangerModus) -> LedFarbe {
    match m {
        FlangerModus::Klassisch => LedFarbe::Weiss,
        FlangerModus::ThroughZero | FlangerModus::Tape | FlangerModus::JetBbd => LedFarbe::Orange,
    }
}

fn rate_dm(e: &FlangerEinstellung) -> String {
    if e.sync {
        e.rate_note.kurz().to_uppercase()
    } else if e.rate_hz >= 1.0 {
        format!("{:.1}HZ", e.rate_hz)
    } else {
        format!("{:.2}HZ", e.rate_hz)
    }
}

fn live_werte(u: &Umfeld, e: &FlangerEinstellung, ctx: &egui::Context) -> (f32, f32, f32, f32, bool) {
    let def_d = if e.modus == FlangerModus::ThroughZero {
        ((e.manuell_ms - 2.5) * 0.45) as f32
    } else {
        e.manuell_ms as f32
    };
    let Some(g) = u.geteilt else {
        let alt_d = if e.modus == FlangerModus::ThroughZero {
            def_d + (e.tiefe as f32 * 1.4) * (e.stereo_phase_grad as f32 / 180.0)
        } else {
            (def_d * (1.0 + 0.35 * e.tiefe as f32 * (e.stereo_phase_grad as f32 / 180.0))).clamp(0.15, 20.0)
        };
        return (0.0, 0.0, def_d, alt_d, false);
    };
    let aktiv = !u.umgangen && g.anzeige.flanger.aktiv.load(Ordering::Relaxed);
    let wl = g.anzeige.flanger.wet_spitze[0].tauschen(0.0);
    let wr = g.anzeige.flanger.wet_spitze[1].tauschen(0.0);
    let dl = g.anzeige.flanger.delay_ms[0].lesen();
    let dr = g.anzeige.flanger.delay_ms[1].lesen();
    if aktiv {
        ctx.request_repaint();
    }
    (wl, wr, dl, dr, aktiv)
}

#[allow(clippy::too_many_arguments)]
fn param_regler(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    u: &Umfeld,
    param_id: u32,
    kurz: &str,
    modell: f64,
    farbe: Color32,
    zweipolig: bool,
    gedimmt: bool,
) -> Option<f64> {
    let b = flanger_param::bereich(param_id)?;
    let hilfe = flanger_param::name(param_id).unwrap_or(kurz);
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
            zweipolig,
            gedimmt: gedimmt || u.umgangen,
            ersatz: None,
        },
    )
    .neu
}

fn preset_kurz_anzeige(e: &FlangerEinstellung) -> String {
    if e.preset_name.is_empty() {
        "Eigenes Preset".to_string()
    } else {
        FLANGER_WERKS_PRESETS
            .iter()
            .find(|p| p.name == e.preset_name)
            .map(|p| p.kurz.to_string())
            .unwrap_or_else(|| e.preset_name.clone())
    }
}

fn preset_weiterschalten(e: &mut FlangerEinstellung, schritt: i32) {
    let n = FLANGER_WERKS_PRESETS.len() as i32;
    let idx = FLANGER_WERKS_PRESETS.iter().position(|p| p.name == e.preset_name).map(|i| i as i32).unwrap_or(0);
    let neu_idx = (idx + schritt).rem_euclid(n) as usize;
    if let Some(neu) = flanger_werks_preset(FLANGER_WERKS_PRESETS[neu_idx].name) {
        *e = neu;
    }
}

fn werks_preset_menue(ui: &mut Ui, rect: Rect, id: Id, e: &mut FlangerEinstellung) {
    let resp = ui.interact(rect, id, Sense::click());
    let anzeige = preset_kurz_anzeige(e);
    let label = format!("Flanger Preset: {anzeige}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &label));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let p = ui.painter();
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

    let aktiv_name = e.preset_name.clone();
    let eintraege: Vec<bedien::PresetEintrag<'static>> = FLANGER_WERKS_PRESETS
        .iter()
        .map(|p| bedien::PresetEintrag { name: p.name, gruppe: p.gruppe, kurz: p.kurz })
        .collect();
    let titel = format!("Flanger Presets ({})", FLANGER_WERKS_PRESETS.len());
    if let Some(name) = bedien::kategorie_preset_popup(&resp, id, &titel, &FLANGER_WERKS_GRUPPEN, &eintraege, &aktiv_name)
        && let Some(neu) = flanger_werks_preset(name)
    {
        *e = neu;
    }
}

fn modus_leiste(ui: &mut Ui, rect: Rect, id: Id, e: &mut FlangerEinstellung) {
    let n = FlangerModus::ALLE.len();
    let gap = theme::abstand::XXS;
    let b = (rect.width() - gap * (n as f32 - 1.0)) / n as f32;
    let ppp = ui.pixels_per_point();
    for (idx, m) in FlangerModus::ALLE.into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.left() + idx as f32 * (b + gap), rect.top()), vec2(b, rect.height()));
        let aktiv = e.modus == m;
        let resp = ui.interact(r, id.with(("m", idx)), Sense::click());
        let label = format!("Modus: {}", m.name());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, aktiv, &label));
        let p = ui.painter();
        let farbe = modus_farbe(m);
        let bg = if aktiv { theme::ctl_hi() } else if resp.hovered() { theme::ctl_hover() } else { theme::ctl() };
        p.rect_filled(r, theme::ecke_m(), bg);
        if aktiv {
            let streifen = Rect::from_min_max(pos2(r.left() + 3.0, r.bottom() - 2.5), pos2(r.right() - 3.0, r.bottom()));
            p.rect_filled(streifen, theme::ecke_s(), farbe);
            p.rect_stroke(r, theme::ecke_m(), theme::strich(ppp, theme::deckend(farbe, 0.72)), StrokeKind::Inside);
        } else {
            p.rect_stroke(r, theme::ecke_m(), theme::strich(ppp, theme::hair()), StrokeKind::Inside);
        }
        let text = if b < 62.0 {
            match m {
                FlangerModus::Klassisch => "Klassik",
                FlangerModus::ThroughZero => "TZF",
                FlangerModus::Tape => "Tape",
                FlangerModus::JetBbd => "Jet",
            }
        } else {
            m.kurz()
        };
        widgets::text_gekuerzt(
            p,
            r.shrink2(vec2(3.0, 0.0)),
            Align2::CENTER_CENTER,
            text,
            if aktiv { theme::schrift_semibold(theme::FS_KLEIN) } else { theme::schrift(theme::FS_KLEIN) },
            if aktiv { theme::t_hi() } else if resp.hovered() { theme::t() } else { theme::t_2() },
        );
        if resp.clicked() {
            e.modus = m;
            e.preset_name.clear();
        }
    }
}

fn analog_signatur_kante(p: &egui::Painter, aussen: Rect, e: &FlangerEinstellung) {
    if e.modus == FlangerModus::Klassisch {
        return;
    }
    let farbe = modus_farbe(e.modus);
    p.rect_filled(Rect::from_min_size(aussen.min, vec2(aussen.width(), 2.5)), 0.0, theme::deckend(farbe, 0.85));
    let zart = Rect::from_min_size(pos2(aussen.left(), aussen.top() + 2.5), vec2(aussen.width(), 14.0));
    p.rect_filled(zart, 0.0, theme::deckend(farbe, 0.055));
}

/// Exakter Betragsgang in dB eines Kammfilters `dry_g + wet_pol * wet_g * e^{-j2πfΔt} / (1 - fb * e^{-j2πfΔt})`.
fn kamm_db(hz: f32, dt_ms: f32, fb: f32, mix: f32, tzf: bool) -> f32 {
    let m = mix.clamp(0.0, 1.0);
    let dry_g = (1.0 - m).sqrt();
    let wet_g = m.sqrt() * if tzf { -1.0 } else { 1.0 };
    let fb_c = fb.clamp(-0.92, 0.92);
    let w = TAU * hz * (dt_ms * 0.001);
    let (s, c) = w.sin_cos();
    // z^{-d} = c - j s; 1 / (1 - fb * z^{-d}) = 1 / ((1 - fb*c) + j*(fb*s))
    let dr = 1.0 - fb_c * c;
    let di = fb_c * s;
    let den = (dr * dr + di * di).max(1e-6);
    // z^{-d} / (1 - fb * z^{-d}) = (c - j s)(dr - j di) / den
    let hr = (c * dr - s * di) / den;
    let hi = (-s * dr - c * di) / den;
    let yr = dry_g + wet_g * hr;
    let yi = wet_g * hi;
    let mag = (yr * yr + yi * yi).sqrt().max(1e-4);
    (20.0 * mag.log10()).clamp(-24.0, 14.0)
}

/// Live-OLED-Display für OSYNTH Flanger: Kammfilter-Spektralkurve + Through-Zero-Tonkopfleiste + Wet-Meter.
#[allow(clippy::too_many_arguments)]
fn oled_flanger_display(
    ui: &mut Ui,
    rect: Rect,
    e: &FlangerEinstellung,
    u: &Umfeld,
    wl: f32,
    wr: f32,
    dl_ms: f32,
    dr_ms: f32,
    gross: bool,
) {
    let ppp = ui.pixels_per_point();
    let rect = kurve::auf_pixel(rect, ppp);
    let p_out = ui.painter().clone();
    p_out.rect_filled(rect, theme::ecke_m(), theme::oled());
    let p = kurve::beschnitten(ui, rect);

    let meter_b = if gross { 30.0 } else { 20.0 };
    let pad_l = if gross { 14.0 } else { 8.0 };
    let tzf = e.modus == FlangerModus::ThroughZero;
    let tzf_h = if tzf { if gross { 24.0 } else { 16.0 } } else { 0.0 };
    let pad_t = (if gross { 22.0 } else { 14.0 }) + tzf_h;
    let pad_b = if gross { 18.0 } else { 11.0 };
    let feld = Rect::from_min_max(
        pos2(rect.left() + pad_l, rect.top() + pad_t),
        pos2(rect.right() - meter_b - theme::abstand::M, rect.bottom() - pad_b),
    );
    if feld.width() < 48.0 || feld.height() < 16.0 {
        return;
    }

    let dimm = if u.umgangen { 0.35 } else { 1.0 };
    let akz = modus_farbe(e.modus);

    // 1. Optional: Through-Zero-Tonkopf-Nullpunkt-Skala oben im OLED (`−4,5ms … 0 … +4,5ms`)
    if tzf {
        let tz_r = Rect::from_min_max(
            pos2(feld.left(), rect.top() + if gross { 20.0 } else { 13.0 }),
            pos2(feld.right(), feld.top() - 4.0),
        );
        p.rect_filled(tz_r, theme::ecke_s(), theme::deckend(theme::kurve_raster(), 0.7));
        let cx = tz_r.center().x;
        widgets::linie_v(&p, cx, tz_r.top(), tz_r.bottom(), theme::deckend(theme::akzent(), 0.90 * dimm));
        if gross {
            p.text(pos2(tz_r.left() + 4.0, tz_r.center().y), Align2::LEFT_CENTER, "−4ms", theme::schrift(theme::FS_MIKRO), theme::OLED_DIM);
            p.text(pos2(cx, tz_r.center().y), Align2::CENTER_CENTER, "Δt=0", theme::schrift_bold(theme::FS_MIKRO), theme::akzent());
            p.text(pos2(tz_r.right() - 4.0, tz_r.center().y), Align2::RIGHT_CENTER, "+4ms", theme::schrift(theme::FS_MIKRO), theme::OLED_DIM);
        }
        let x_dt = |dt: f32| cx + (dt / 4.5).clamp(-1.0, 1.0) * (tz_r.width() * 0.44);
        let xl = x_dt(dl_ms);
        let xr = x_dt(dr_ms);
        let nah_null = dl_ms.abs().min(dr_ms.abs()) < 0.25;
        if nah_null {
            p.circle_filled(pos2(cx, tz_r.center().y), 5.5, theme::deckend(theme::akzent(), 0.35 * dimm));
        }
        p.circle_filled(pos2(xl, tz_r.center().y), if gross { 3.5 } else { 2.5 }, theme::deckend(akz, 0.95 * dimm));
        p.circle_filled(pos2(xr, tz_r.center().y), if gross { 3.2 } else { 2.2 }, theme::deckend(theme::eis(), 0.90 * dimm));
    }

    // 2. Log-Frequenzraster (50 Hz … 16 kHz) + 0-dB-Linie
    let f_min = 50.0f32;
    let f_max = 16_000.0f32;
    let log_min = f_min.ln();
    let log_span = (f_max / f_min).ln();
    let x_hz = |hz: f32| feld.left() + ((hz.clamp(f_min, f_max).ln() - log_min) / log_span) * feld.width();
    let y_db = |db: f32| feld.bottom() - ((db + 24.0) / 38.0).clamp(0.0, 1.0) * feld.height();

    for &(hz, lbl) in &[(100.0, "100"), (300.0, "300"), (1000.0, "1k"), (3000.0, "3k"), (10_000.0, "10k")] {
        let x = x_hz(hz);
        widgets::linie_v(&p, x, feld.top(), feld.bottom(), theme::kurve_raster());
        if gross {
            p.text(pos2(x, rect.bottom() - 2.0), Align2::CENTER_BOTTOM, lbl, theme::schrift(theme::FS_MIKRO), theme::OLED_DIM);
        }
    }
    let y0 = y_db(0.0);
    widgets::linie_h(&p, feld.left(), feld.right(), y0, theme::kurve_raster_null());

    // 3. Exakte Kammfilter-Kurven L und R
    let segs = if gross { 140 } else { 76 };
    let zeichne_kurve = |dt_ms: f32, farbe: Color32, dicke: f32| {
        let mut pts: Vec<Pos2> = Vec::with_capacity(segs + 1);
        for s in 0..=segs {
            let t = s as f32 / segs as f32;
            let hz = f_min * (t * log_span).exp();
            let db = kamm_db(hz, dt_ms, e.feedback as f32, e.mix as f32, tzf);
            pts.push(pos2(feld.left() + t * feld.width(), y_db(db)));
        }
        p.add(Shape::line(pts, Stroke::new(dicke, theme::deckend(farbe, 0.92 * dimm))));
    };
    if (dl_ms - dr_ms).abs() > 0.03 || e.stereo_phase_grad > 2.0 {
        zeichne_kurve(dr_ms, theme::eis(), if gross { 1.4 } else { 1.1 });
    }
    zeichne_kurve(dl_ms, akz, if gross { 2.1 } else { 1.7 });

    // 4. Kopf-Telemetrie (im kompakten Inline-OLED kurz & überlappungsfrei)
    let kopf_l = if gross {
        if tzf {
            format!("THROUGH-ZERO · PDC 5,0 MS · Δt {:+.2}ms", dl_ms)
        } else {
            format!("{} · DELAY {:.2}ms", e.modus.name().to_uppercase(), dl_ms.abs())
        }
    } else if tzf {
        "TZF · PDC 5ms".to_string()
    } else {
        format!("{} · {:.1}ms", e.modus.kurz().to_uppercase(), dl_ms.abs())
    };
    p.text(pos2(feld.left(), rect.top() + if gross { 5.0 } else { 3.0 }), Align2::LEFT_TOP, kopf_l, theme::schrift_semibold(theme::FS_MIKRO), theme::OLED_TEXT);

    let kopf_r = if gross {
        format!("FB {:+.0}% · HP {:.0}Hz", e.feedback * 100.0, e.hochpass_hz)
    } else if tzf {
        format!("Δt {:+.2}ms", dl_ms)
    } else {
        format!("FB {:+.0}%", e.feedback * 100.0)
    };
    p.text(
        pos2(feld.right(), rect.top() + if gross { 5.0 } else { 3.0 }),
        Align2::RIGHT_TOP,
        kopf_r,
        theme::schrift_semibold(theme::FS_MIKRO),
        if e.feedback.abs() > 0.85 { theme::amber() } else { theme::OLED_DIM },
    );

    // 5. Wet L/R-Meter rechts
    let m_rect = Rect::from_min_max(pos2(feld.right() + theme::abstand::M, feld.top()), pos2(rect.right() - theme::abstand::S, feld.bottom()));
    let col_b = ((m_rect.width() - 2.0) * 0.5).max(4.0);
    let db_norm = |lin: f32| -> f32 {
        if lin <= 1e-5 { 0.0 } else { ((20.0 * lin.log10() + 48.0) / 48.0).clamp(0.0, 1.0) }
    };
    for (idx, (val, farbe)) in [(db_norm(wl), akz), (db_norm(wr), theme::eis())].into_iter().enumerate() {
        let bx = m_rect.left() + idx as f32 * (col_b + 2.0);
        let br = Rect::from_min_max(pos2(bx, m_rect.top()), pos2(bx + col_b, m_rect.bottom()));
        p.rect_filled(br, theme::ecke_s(), theme::kurve_raster());
        if val > 0.005 {
            let h = val * br.height();
            p.rect_filled(Rect::from_min_max(pos2(br.left(), br.bottom() - h), br.max), theme::ecke_s(), theme::deckend(farbe, 0.92 * dimm));
        }
    }
    p.text(pos2(m_rect.center().x, rect.bottom() - 2.0), Align2::CENTER_BOTTOM, "WET", theme::schrift(theme::FS_MIKRO), theme::OLED_DIM);
    p_out.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
}

// ---------------------------------------------------------------------------
// Kurzfassung im Geräte-Rack (`D`)
// ---------------------------------------------------------------------------

pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut FlangerEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-flanger-kurz", u.plugin_id));
    let ctx = ui.ctx().clone();
    let (wl, wr, dl_ms, dr_ms, _aktiv) = live_werte(u, e, &ctx);
    let p = ui.painter().clone();
    let gap = theme::abstand::S;
    if rect.width() < 220.0 || rect.height() < 70.0 {
        return;
    }
    analog_signatur_kante(&p, rect, e);
    let kompakt = rect.height() < 148.0;
    let akz = modus_farbe(e.modus);

    let kopf_h = if kompakt { theme::H_S } else { theme::H_M };
    let kopf_r = Rect::from_min_size(pos2(rect.left(), rect.top() + if e.modus != FlangerModus::Klassisch { 3.0 } else { 0.0 }), vec2(rect.width(), kopf_h));
    let body_top;
    if kompakt {
        let preset_b = 132.0f32.min(rect.width() * 0.24);
        let mod_b = 200.0f32.min(rect.width() * 0.36);
        let dm_b = (kopf_r.width() - preset_b - mod_b - 2.0 * theme::abstand::XS).max(110.0);
        let dm_r = Rect::from_min_size(kopf_r.min, vec2(dm_b, kopf_h));
        let dm_l = format!("{} · {}", e.modus.kurz().to_uppercase(), rate_dm(e));
        let dm_r_txt = format!("FB {:+.0}%", e.feedback * 100.0);
        dotmatrix::leiste(&p, &ctx, dm_r, 1.5, &[(&dm_l, led_farbe(e.modus))], &[(&dm_r_txt, if e.feedback.abs() > 0.85 { LedFarbe::Rot } else { LedFarbe::Weiss })]);
        let pr = Rect::from_min_size(pos2(dm_r.right() + theme::abstand::XS, kopf_r.top()), vec2(preset_b, kopf_h));
        werks_preset_menue(ui, pr, id.with("preset"), e);
        let mr = Rect::from_min_max(pos2(pr.right() + theme::abstand::XS, kopf_r.top()), kopf_r.max);
        modus_leiste(ui, mr, id.with("modus"), e);
        body_top = kopf_r.bottom() + theme::abstand::XS;
    } else {
        let preset_b = 156.0f32.min(rect.width() * 0.28);
        let sync_b = 46.0;
        let dm_b = (kopf_r.width() - preset_b - sync_b - theme::abstand::XS - gap).max(130.0);
        let dm_r = Rect::from_min_size(kopf_r.min, vec2(dm_b, kopf_h));
        let dm_l = if e.modus == FlangerModus::ThroughZero {
            format!("TZF 5MS · {}", rate_dm(e))
        } else {
            format!("{} · {}", e.modus.kurz().to_uppercase(), rate_dm(e))
        };
        let dm_r_txt = format!("FB {:+.0}%", e.feedback * 100.0);
        dotmatrix::leiste(&p, &ctx, dm_r, 1.6, &[(&dm_l, led_farbe(e.modus))], &[(&dm_r_txt, if e.feedback.abs() > 0.85 { LedFarbe::Rot } else { LedFarbe::Weiss })]);
        let pr = Rect::from_min_size(pos2(dm_r.right() + gap, kopf_r.top()), vec2(preset_b, kopf_h));
        werks_preset_menue(ui, pr, id.with("preset"), e);
        let sr = Rect::from_min_size(pos2(pr.right() + theme::abstand::XS, kopf_r.top()), vec2((kopf_r.right() - pr.right() - theme::abstand::XS).max(40.0), kopf_h));
        if bedien::schalter(ui, sr, id.with("sync"), if e.sync { "Sync" } else { "Hz" }, "Tempo-Sync umschalten", e.sync).clicked() {
            e.sync = !e.sync;
        }

        let bar_y = kopf_r.bottom() + theme::abstand::XS;
        let bar_h = theme::H_S;
        modus_leiste(ui, Rect::from_min_size(pos2(rect.left(), bar_y), vec2(rect.width(), bar_h)), id.with("modus"), e);
        body_top = bar_y + bar_h + gap;
    }

    let body = Rect::from_min_max(pos2(rect.left(), body_top), rect.max);
    let deck_b = 296.0f32.min(body.width() * 0.52);
    let oled_r = Rect::from_min_max(body.min, pos2(body.right() - deck_b - gap, body.bottom()));
    oled_flanger_display(ui, oled_r, e, u, wl, wr, dl_ms, dr_ms, false);

    let deck = Rect::from_min_max(pos2(oled_r.right() + gap, body.top()), body.max);
    let sp = (deck.width() - 2.0 * theme::abstand::XS) / 3.0;
    let z_gap = if kompakt { theme::abstand::XS } else { theme::abstand::S };
    let einreihig = deck.height() < 2.0 * REGLER_H + z_gap;
    let mut y = deck.top();

    // Zeile 1: Rate/Note · Tiefe · Feedback (bipolar)
    if e.sync {
        let nr = Rect::from_min_size(pos2(deck.left(), y + 5.0), vec2(sp, FELD_H));
        if let Some(i) = bedien::auswahl(ui, nr, id.with("note"), "Note", &ModNote::NAMEN, e.rate_note as usize) {
            e.rate_note = ModNote::aus_index(i);
            e.preset_name.clear();
        }
    } else if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(sp, REGLER_H)), id.with("rate"), u, flanger_param::RATE_HZ, "Rate", e.rate_hz, akz, false, false) {
        e.rate_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + sp + theme::abstand::XS, y), vec2(sp, REGLER_H)), id.with("tiefe"), u, flanger_param::TIEFE, "Tiefe", e.tiefe, akz, false, false) {
        e.tiefe = v;
        e.preset_name.clear();
    }
    let fb_col = if e.feedback.abs() > 0.85 { theme::amber() } else { akz };
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (sp + theme::abstand::XS), y), vec2(sp, REGLER_H)), id.with("fb"), u, flanger_param::FEEDBACK, "Feedback", e.feedback, fb_col, true, false) {
        e.feedback = v;
        e.preset_name.clear();
    }
    y += REGLER_H + z_gap;

    if einreihig {
        let btn_h = theme::H_XS + 2.0;
        if y + btn_h <= deck.bottom() + 2.0 {
            let sw = (deck.width() - theme::abstand::XS) * 0.5;
            if bedien::schalter(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(sw, btn_h)), id.with("sync-k"), if e.sync { "Sync" } else { "Hz" }, "Tempo-Sync", e.sync).clicked() {
                e.sync = !e.sync;
            }
            let tzf_an = e.modus == FlangerModus::ThroughZero;
            if bedien::schalter(ui, Rect::from_min_size(pos2(deck.left() + sw + theme::abstand::XS, y), vec2(sw, btn_h)), id.with("tzf-k"), "Thru-Zero", "Through-Zero umschalten (PDC 5 ms)", tzf_an).clicked() {
                e.modus = if tzf_an { FlangerModus::Klassisch } else { FlangerModus::ThroughZero };
                e.preset_name.clear();
            }
        }
        return;
    }

    // Zeile 2: Manuell · Phase · Mix
    if y + REGLER_H <= deck.bottom() + 4.0 {
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(sp, REGLER_H)), id.with("man"), u, flanger_param::MANUELL_MS, "Manuell", e.manuell_ms, theme::knob_value(), false, false) {
            e.manuell_ms = v;
            e.preset_name.clear();
        }
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + sp + theme::abstand::XS, y), vec2(sp, REGLER_H)), id.with("ph"), u, flanger_param::STEREO_PHASE, "Phase", e.stereo_phase_grad, theme::eis(), false, false) {
            e.stereo_phase_grad = v;
            e.preset_name.clear();
        }
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (sp + theme::abstand::XS), y), vec2(sp, REGLER_H)), id.with("mix"), u, flanger_param::MIX, "Mix", e.mix, akz, false, false) {
            e.mix = v;
            e.preset_name.clear();
        }
    }
}

// ---------------------------------------------------------------------------
// Großes Detail-Popout-Fenster (`860 × 480`)
// ---------------------------------------------------------------------------

pub fn fenster(ui: &mut Ui, e: &mut FlangerEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-flanger-fenster", u.plugin_id));
    let ctx = ui.ctx().clone();
    let (wl, wr, dl_ms, dr_ms, _aktiv) = live_werte(u, e, &ctx);
    let aussen = ui.max_rect();
    ui.painter().rect_filled(aussen, 0.0, theme::panel());
    analog_signatur_kante(ui.painter(), aussen, e);
    let gesamt = aussen.shrink(theme::abstand::XL);
    if gesamt.width() < 500.0 || gesamt.height() < 320.0 {
        return;
    }
    let p = ui.painter().clone();
    let gap = theme::abstand::M;
    let akz = modus_farbe(e.modus);

    // 1. Kopfzeile: 5×7 Dot-Matrix + < Preset > + Standard
    let kopf_h = theme::H_M + 2.0;
    let kopf_r = Rect::from_min_size(gesamt.min, vec2(gesamt.width(), kopf_h));
    let step_b = theme::H_M;
    let preset_b = 200.0;
    let std_b = 72.0;
    let rechts_b = 2.0 * step_b + preset_b + std_b + 3.0 * theme::abstand::XS;
    let dm_b = (kopf_r.width() - rechts_b - gap).max(160.0);
    let dm_r = Rect::from_min_size(kopf_r.min, vec2(dm_b, kopf_h));

    let preset_lbl = preset_kurz_anzeige(e).to_uppercase();
    let rechts_dm = if e.modus == FlangerModus::ThroughZero {
        format!("TZF 5MS  FB {:+.0}%", e.feedback * 100.0)
    } else {
        format!("{}  FB {:+.0}%", rate_dm(e), e.feedback * 100.0)
    };
    dotmatrix::leiste(&p, &ctx, dm_r, 1.5, &[(&preset_lbl, led_farbe(e.modus))], &[(&rechts_dm, if e.feedback.abs() > 0.85 { LedFarbe::Rot } else { LedFarbe::Weiss })]);

    let mut rx = dm_r.right() + gap;
    if bedien::schalter(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(step_b, kopf_h)), id.with("prev"), "<", "Vorheriges Werks-Preset", false).clicked() {
        preset_weiterschalten(e, -1);
    }
    rx += step_b + theme::abstand::XS;
    werks_preset_menue(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(preset_b, kopf_h)), id.with("preset-f"), e);
    rx += preset_b + theme::abstand::XS;
    if bedien::schalter(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(step_b, kopf_h)), id.with("next"), ">", "Nächstes Werks-Preset", false).clicked() {
        preset_weiterschalten(e, 1);
    }
    rx += step_b + theme::abstand::XS;
    if bedien::schalter(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2((kopf_r.right() - rx).max(52.0), kopf_h)), id.with("init"), "Standard", "Auf Standard-Flanger zurücksetzen", false).clicked() {
        *e = FlangerEinstellung::default();
    }

    // 2. Modus- & Sync-Leiste
    let bar_y = kopf_r.bottom() + theme::abstand::S;
    let bar_h = FELD_H;
    let mod_w = (gesamt.width() * 0.62).clamp(320.0, 500.0);
    modus_leiste(ui, Rect::from_min_size(pos2(gesamt.left(), bar_y), vec2(mod_w, bar_h)), id.with("f-modus"), e);
    let sync_x = gesamt.left() + mod_w + theme::abstand::M;
    if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(sync_x, bar_y), vec2((gesamt.right() - sync_x).max(110.0), bar_h)), id.with("f-sync"), "Modulationstakt", &["Frei Hz", "Tempo-Sync"], usize::from(e.sync)) {
        e.sync = i == 1;
    }

    // 3. Großes Kammfilter- & Through-Zero-OLED
    let deck_h = 136.0;
    let oled_r = Rect::from_min_max(
        pos2(gesamt.left(), bar_y + bar_h + gap),
        pos2(gesamt.right(), (gesamt.bottom() - deck_h - gap).max(bar_y + bar_h + 114.0)),
    );
    oled_flanger_display(ui, oled_r, e, u, wl, wr, dl_ms, dr_ms, true);

    // 4. Unteres 3-Sektionen-Deck: MODULATION | KAMM & FEEDBACK | AUSGANG
    let inhalt = Rect::from_min_max(pos2(gesamt.left(), oled_r.bottom() + gap), gesamt.max);
    let sep = theme::abstand::M;
    let w_ges = inhalt.width() - 4.0 * sep;
    let w_s1 = w_ges * 0.36;
    let w_s2 = w_ges * 0.38;
    let w_s3 = w_ges - w_s1 - w_s2;

    let mut sx = inhalt.left();
    let row0_y = inhalt.top() + 20.0;
    let row1_y = row0_y + REGLER_H + theme::abstand::M;

    // Sektion 1: MODULATION
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "MODULATION", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    let k2 = (w_s1 - theme::abstand::S) * 0.5;
    if e.sync {
        if let Some(i) = bedien::auswahl(ui, Rect::from_min_size(pos2(sx, row0_y + 4.0), vec2(k2, FELD_H)), id.with("f-note"), "Notenwert", &ModNote::NAMEN, e.rate_note as usize) {
            e.rate_note = ModNote::aus_index(i);
            e.preset_name.clear();
        }
    } else if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(k2, REGLER_H)), id.with("f-rate"), u, flanger_param::RATE_HZ, "Rate", e.rate_hz, akz, false, false) {
        e.rate_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2 + theme::abstand::S, row0_y), vec2(k2, REGLER_H)), id.with("f-tiefe"), u, flanger_param::TIEFE, "Tiefe", e.tiefe, akz, false, false) {
        e.tiefe = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(k2, REGLER_H)), id.with("f-phase"), u, flanger_param::STEREO_PHASE, "Stereo-Phase", e.stereo_phase_grad, theme::eis(), false, false) {
        e.stereo_phase_grad = v;
        e.preset_name.clear();
    }

    sx += w_s1 + sep;
    bedien::trenner(ui, sx, inhalt.top(), inhalt.bottom());
    sx += sep;

    // Sektion 2: KAMM & FEEDBACK
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "KAMM & FEEDBACK", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    let k2_2 = (w_s2 - theme::abstand::S) * 0.5;
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(k2_2, REGLER_H)), id.with("f-man"), u, flanger_param::MANUELL_MS, "Manuell", e.manuell_ms, theme::knob_value(), false, false) {
        e.manuell_ms = v;
        e.preset_name.clear();
    }
    let fb_col = if e.feedback.abs() > 0.85 { theme::amber() } else { akz };
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2_2 + theme::abstand::S, row0_y), vec2(k2_2, REGLER_H)), id.with("f-fb"), u, flanger_param::FEEDBACK, "Feedback", e.feedback, fb_col, true, false) {
        e.feedback = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(k2_2, REGLER_H)), id.with("f-hp"), u, flanger_param::HOCHPASS_HZ, "Hochpass", e.hochpass_hz, theme::knob_value(), false, false) {
        e.hochpass_hz = v;
        e.preset_name.clear();
    }

    sx += w_s2 + sep;
    bedien::trenner(ui, sx, inhalt.top(), inhalt.bottom());
    sx += sep;

    // Sektion 3: AUSGANG
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "AUSGANG", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(w_s3, REGLER_H)), id.with("f-mix"), u, flanger_param::MIX, "Mix", e.mix, akz, false, false) {
        e.mix = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(w_s3, REGLER_H)), id.with("f-aus"), u, flanger_param::AUSGANG_DB, "Ausgang", e.ausgang_db, theme::knob_value(), true, false) {
        e.ausgang_db = v;
        e.preset_name.clear();
    }
}
