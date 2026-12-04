//! Oberfläche von OSYNTH Chorus (`OSY-139`) in der OSYNTH-A-Linie (`Nacht-Alu` & `Alu-Hell`,
//! 0-Hz-Idle) mit dezenter Vintage-/Analog-Frontplatten-Signatur bei `Analog-BBD`, `Tape` & `Juno-BBD`:
//!
//! * **5×7-Dot-Matrix-LED-Kopfzeile** (`JUNO-BBD · 0,65HZ`, Tiefe / Mix).
//! * **Kategorisierter Zwei-Spalten-Preset-Browser** (`bedien::kategorie_preset_popup`) mit 24
//!   Werks-Presets in 6 Kategorien + `<`/`>`-Weiterschaltung.
//! * **Taktile Modus- & Charakter-Leiste** (`Klassik | Ensemble | Dimension | Juno-BBD` + `Sauber | BBD | Tape`).
//! * **Live-OLED-Modulations-Oszilloskop**: zeigt die Stereo-LFO-Bewegung (2 Stimmen Klassik,
//!   3-Phasen-Ensemble 0°/120°/240°, 4-Stufen-Dimension-Dreiecke, Juno-BBD-Dreieckspaar),
//!   Live-Stimmenpunkte, Wet-L/R-Meter & Stereo-Korrelationsanzeige.
//! * **Matte Typ-1-A-Encoder** in Inline-Kurzfassung (`kurz`) und 3-Sektionen-Detail-Popout (`fenster`).
use super::bedien::{self, FELD_H, REGLER_H, ReglerDaten};
use super::{Umfeld, kurve};
use crate::dotmatrix::{self, LedFarbe};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_modell::ModNote;
use osynth_modell::chorus::{
    CHORUS_WERKS_GRUPPEN, CHORUS_WERKS_PRESETS, ChorusCharakter, ChorusEinstellung, ChorusModus,
    chorus_param, chorus_werks_preset,
};
use std::f32::consts::TAU;
use std::sync::atomic::Ordering;

/// Grundgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const GRUNDGROESSE: egui::Vec2 = vec2(860.0, 480.0);
/// Mindestgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const MINDESTGROESSE: egui::Vec2 = vec2(720.0, 420.0);
/// Breite im Geräte-Rack (`D`).
pub const KURZ_BREITE: f32 = 580.0;

fn akzent_farbe(e: &ChorusEinstellung) -> Color32 {
    match e.charakter {
        ChorusCharakter::AnalogBbd => theme::amber(),
        ChorusCharakter::Tape => theme::akzent(),
        ChorusCharakter::Sauber => match e.modus {
            ChorusModus::Ensemble => theme::violett(),
            ChorusModus::JunoBbd => theme::amber(),
            ChorusModus::Klassisch | ChorusModus::Dimension => theme::eis(),
        },
    }
}

fn led_farbe(e: &ChorusEinstellung) -> LedFarbe {
    match e.charakter {
        ChorusCharakter::Sauber => LedFarbe::Weiss,
        ChorusCharakter::AnalogBbd | ChorusCharakter::Tape => LedFarbe::Orange,
    }
}

fn ist_analog_signatur(e: &ChorusEinstellung) -> bool {
    e.charakter != ChorusCharakter::Sauber || e.modus == ChorusModus::JunoBbd
}

fn rate_dm(e: &ChorusEinstellung) -> String {
    if e.sync {
        e.rate_note.kurz().to_uppercase()
    } else if e.rate_hz >= 1.0 {
        format!("{:.1}HZ", e.rate_hz)
    } else {
        format!("{:.2}HZ", e.rate_hz)
    }
}

fn live_werte(u: &Umfeld, ctx: &egui::Context) -> (f32, f32, [f32; 4], f32, bool) {
    let Some(g) = u.geteilt else {
        return (0.0, 0.0, [0.0, 0.5, -0.5, 0.0], 0.45, false);
    };
    let aktiv = !u.umgangen && g.anzeige.chorus.aktiv.load(Ordering::Relaxed);
    let wl = g.anzeige.chorus.wet_spitze[0].tauschen(0.0);
    let wr = g.anzeige.chorus.wet_spitze[1].tauschen(0.0);
    let lfo = [
        g.anzeige.chorus.lfo_pos[0].lesen(),
        g.anzeige.chorus.lfo_pos[1].lesen(),
        g.anzeige.chorus.lfo_pos[2].lesen(),
        g.anzeige.chorus.lfo_pos[3].lesen(),
    ];
    let korr = g.anzeige.chorus.korrelation.lesen().clamp(-1.0, 1.0);
    if aktiv {
        ctx.request_repaint();
    }
    (wl, wr, lfo, korr, aktiv)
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
    let b = chorus_param::bereich(param_id)?;
    let hilfe = chorus_param::name(param_id).unwrap_or(kurz);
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

fn preset_kurz_anzeige(e: &ChorusEinstellung) -> String {
    if e.preset_name.is_empty() {
        "Eigenes Preset".to_string()
    } else {
        CHORUS_WERKS_PRESETS
            .iter()
            .find(|p| p.name == e.preset_name)
            .map(|p| p.kurz.to_string())
            .unwrap_or_else(|| e.preset_name.clone())
    }
}

fn preset_weiterschalten(e: &mut ChorusEinstellung, schritt: i32) {
    let n = CHORUS_WERKS_PRESETS.len() as i32;
    let idx = CHORUS_WERKS_PRESETS.iter().position(|p| p.name == e.preset_name).map(|i| i as i32).unwrap_or(0);
    let neu_idx = (idx + schritt).rem_euclid(n) as usize;
    if let Some(neu) = chorus_werks_preset(CHORUS_WERKS_PRESETS[neu_idx].name) {
        *e = neu;
    }
}

fn werks_preset_menue(ui: &mut Ui, rect: Rect, id: Id, e: &mut ChorusEinstellung) {
    let resp = ui.interact(rect, id, Sense::click());
    let anzeige = preset_kurz_anzeige(e);
    let label = format!("Chorus Preset: {anzeige}");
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
    let eintraege: Vec<bedien::PresetEintrag<'static>> = CHORUS_WERKS_PRESETS
        .iter()
        .map(|p| bedien::PresetEintrag { name: p.name, gruppe: p.gruppe, kurz: p.kurz })
        .collect();
    let titel = format!("Chorus Presets ({})", CHORUS_WERKS_PRESETS.len());
    if let Some(name) = bedien::kategorie_preset_popup(&resp, id, &titel, &CHORUS_WERKS_GRUPPEN, &eintraege, &aktiv_name)
        && let Some(neu) = chorus_werks_preset(name)
    {
        *e = neu;
    }
}

/// Taktile Modus-Auswahlleiste (`Klassik | Ensemble | Dimension | Juno-BBD`).
fn modus_leiste(ui: &mut Ui, rect: Rect, id: Id, e: &mut ChorusEinstellung) {
    let n = ChorusModus::ALLE.len();
    let gap = theme::abstand::XXS;
    let b = (rect.width() - gap * (n as f32 - 1.0)) / n as f32;
    let ppp = ui.pixels_per_point();
    for (idx, m) in ChorusModus::ALLE.into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.left() + idx as f32 * (b + gap), rect.top()), vec2(b, rect.height()));
        let aktiv = e.modus == m;
        let resp = ui.interact(r, id.with(("m", idx)), Sense::click());
        let label = format!("Modus: {}", m.name());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, aktiv, &label));
        let p = ui.painter();
        let farbe = match m {
            ChorusModus::Klassisch => theme::eis(),
            ChorusModus::Ensemble => theme::violett(),
            ChorusModus::Dimension => theme::eis(),
            ChorusModus::JunoBbd => theme::amber(),
        };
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
                ChorusModus::Klassisch => "Klassik",
                ChorusModus::Ensemble => "Ens.",
                ChorusModus::Dimension => "Dim.",
                ChorusModus::JunoBbd => "Juno",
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

/// Dezente Analog-Frontplatten-Signaturleiste (nur sichtbar bei `Analog-BBD`, `Tape`, `Juno-BBD`).
fn analog_signatur_kante(p: &egui::Painter, aussen: Rect, e: &ChorusEinstellung) {
    if !ist_analog_signatur(e) {
        return;
    }
    let farbe = akzent_farbe(e);
    // Feiner warmer Vintage-Schimmer oben + 2,5-pt-Signaturlinie (funktioniert in Nacht-Alu & Alu-Hell)
    p.rect_filled(Rect::from_min_size(aussen.min, vec2(aussen.width(), 2.5)), 0.0, theme::deckend(farbe, 0.85));
    let zart = Rect::from_min_size(pos2(aussen.left(), aussen.top() + 2.5), vec2(aussen.width(), 14.0));
    p.rect_filled(zart, 0.0, theme::deckend(farbe, 0.055));
}

#[inline]
fn dreieck(ph: f32) -> f32 {
    let p = ph.rem_euclid(1.0);
    1.0 - 4.0 * (p - 0.5).abs()
}

/// Live-OLED-Anzeige für OSYNTH Chorus: Stereo-LFO-/Stimmen-Wellen, bewegliche Stimmenpunkte,
/// HPF-Hinweis, Live-Wet-Meter (L/R) und Stereo-Korrelation.
#[allow(clippy::too_many_arguments)]
fn oled_chorus_display(
    ui: &mut Ui,
    rect: Rect,
    e: &ChorusEinstellung,
    u: &Umfeld,
    wl: f32,
    wr: f32,
    lfo_live: [f32; 4],
    korr: f32,
    gross: bool,
) {
    let ppp = ui.pixels_per_point();
    let rect = kurve::auf_pixel(rect, ppp);
    let p_out = ui.painter().clone();
    p_out.rect_filled(rect, theme::ecke_m(), theme::oled());
    let p = kurve::beschnitten(ui, rect);

    let meter_b = if gross { 42.0 } else { 26.0 };
    let pad_l = if gross { 14.0 } else { 8.0 };
    let pad_t = if gross { 22.0 } else { 14.0 };
    let pad_b = if gross { 18.0 } else { 11.0 };
    let feld = Rect::from_min_max(
        pos2(rect.left() + pad_l, rect.top() + pad_t),
        pos2(rect.right() - meter_b - theme::abstand::M, rect.bottom() - pad_b),
    );
    if feld.width() < 48.0 || feld.height() < 16.0 {
        return;
    }

    let dimm = if u.umgangen { 0.35 } else { 1.0 };
    let akz = akzent_farbe(e);
    let cy = feld.center().y;
    let amp_h = (feld.height() * 0.40 * (0.20 + 0.80 * e.tiefe as f32)).max(4.0);

    // 1. Phasen-Raster (0° / 90° / 180° / 270° / 360°)
    for i in 0..=4 {
        let frac = i as f32 / 4.0;
        let x = feld.left() + frac * feld.width();
        widgets::linie_v(&p, x, feld.top(), feld.bottom(), if i == 2 { theme::kurve_raster_null() } else { theme::kurve_raster() });
        if gross && i > 0 && i < 4 {
            p.text(pos2(x, rect.bottom() - 2.0), Align2::CENTER_BOTTOM, format!("{}°", i * 90), theme::schrift(theme::FS_MIKRO), theme::OLED_DIM);
        }
    }
    widgets::linie_h(&p, feld.left(), feld.right(), cy, theme::kurve_raster_null());

    // 2. Modus-spezifische Stimmen-Wellenkurven
    let ph_off = (e.stereo_phase_grad / 360.0) as f32;
    let segs = if gross { 96 } else { 56 };
    let welle = |t: f32, off: f32, ist_tri: bool, ens: bool| -> f32 {
        let ph = t + off;
        if ens {
            0.76 * (TAU * ph).sin() + 0.24 * (TAU * ph * 5.0).sin()
        } else if ist_tri {
            dreieck(ph)
        } else {
            (TAU * ph).sin()
        }
    };

    let (anz_kurven, offsets, farben, ist_tri, ist_ens): (usize, [f32; 4], [Color32; 4], bool, bool) = match e.modus {
        ChorusModus::Klassisch => (2, [0.0, ph_off, 0.0, 0.0], [akz, theme::eis(), akz, akz], false, false),
        ChorusModus::Ensemble => (
            3,
            [0.0, 1.0 / 3.0, 2.0 / 3.0, ph_off],
            [akz, theme::eis(), theme::green(), theme::amber()],
            false,
            true,
        ),
        ChorusModus::Dimension => (
            4,
            [0.0, 0.5, 0.25 + ph_off * 0.5, 0.75 + ph_off * 0.5],
            [akz, theme::deckend(akz, 0.55), theme::eis(), theme::deckend(theme::eis(), 0.55)],
            true,
            false,
        ),
        ChorusModus::JunoBbd => (
            2,
            [0.0, ph_off.max(0.25), 0.0, 0.0],
            [theme::amber(), theme::akzent(), theme::amber(), theme::amber()],
            true,
            false,
        ),
    };

    for k in 0..anz_kurven {
        let mut pts: Vec<Pos2> = Vec::with_capacity(segs + 1);
        for s in 0..=segs {
            let t = s as f32 / segs as f32;
            let x = feld.left() + t * feld.width();
            let y = cy - welle(t, offsets[k], ist_tri, ist_ens) * amp_h;
            pts.push(pos2(x, y));
        }
        let dicke = if k < 2 { if gross { 2.0 } else { 1.6 } } else { 1.3 };
        p.add(Shape::line(pts, Stroke::new(dicke, theme::deckend(farben[k], 0.90 * dimm))));

        // Live-Stimmenpunkt auf der Kurve
        let live_y = cy - lfo_live[k].clamp(-1.0, 1.0) * amp_h;
        let marker_x = feld.left() + ((0.18 + k as f32 * 0.22).min(0.88)) * feld.width();
        p.circle_filled(pos2(marker_x, live_y), if gross { 3.6 } else { 2.6 }, theme::deckend(farben[k], 0.95 * dimm));
        p.circle_stroke(pos2(marker_x, live_y), if gross { 3.6 } else { 2.6 }, theme::strich(ppp, theme::deckend(theme::OLED_TEXT, 0.75 * dimm)));
    }

    // 3. Kopf-Telemetrie (im kompakten Inline-OLED kurz & überlappungsfrei)
    let kopf_l = if gross {
        format!("{} · {}", e.modus.name().to_uppercase(), e.charakter.name().to_uppercase())
    } else {
        let m_k = match e.modus {
            ChorusModus::Klassisch => "KLASSIK",
            ChorusModus::Ensemble => "ENSEMBLE",
            ChorusModus::Dimension => "DIMENSION",
            ChorusModus::JunoBbd => "JUNO",
        };
        format!("{m_k} · {}", e.charakter.kurz().to_uppercase())
    };
    p.text(pos2(feld.left(), rect.top() + if gross { 5.0 } else { 3.0 }), Align2::LEFT_TOP, kopf_l, theme::schrift_semibold(theme::FS_MIKRO), theme::OLED_TEXT);

    let kopf_r = if gross {
        format!("VERZ {:.1}ms · HP {:.0}Hz · {:+.0}°", e.verzoegerung_ms, e.hochpass_hz, e.stereo_phase_grad)
    } else {
        format!("{:.1}ms · {:+.0}°", e.verzoegerung_ms, e.stereo_phase_grad)
    };
    p.text(pos2(feld.right(), rect.top() + if gross { 5.0 } else { 3.0 }), Align2::RIGHT_TOP, kopf_r, theme::schrift_semibold(theme::FS_MIKRO), theme::OLED_DIM);

    // 4. Rechte Meter-Spalte: Wet L / Wet R / Korrelation
    let m_rect = Rect::from_min_max(pos2(feld.right() + theme::abstand::M, feld.top()), pos2(rect.right() - theme::abstand::S, feld.bottom()));
    let col_b = ((m_rect.width() - 4.0) / 3.0).max(4.0);
    let db_norm = |lin: f32| -> f32 {
        if lin <= 1e-5 { 0.0 } else { ((20.0 * lin.log10() + 48.0) / 48.0).clamp(0.0, 1.0) }
    };
    let bars = [
        (db_norm(wl), akz),
        (db_norm(wr), theme::eis()),
        (((korr + 1.0) * 0.5).clamp(0.0, 1.0), if korr < 0.0 { theme::amber() } else { theme::green() }),
    ];
    for (idx, (val, farbe)) in bars.into_iter().enumerate() {
        let bx = m_rect.left() + idx as f32 * (col_b + 2.0);
        let br = Rect::from_min_max(pos2(bx, m_rect.top()), pos2(bx + col_b, m_rect.bottom()));
        p.rect_filled(br, theme::ecke_s(), theme::kurve_raster());
        if idx == 2 {
            // Korrelations-Marker (−1 unten, 0 Mitte, +1 oben)
            let my = br.bottom() - val * br.height();
            let fill = Rect::from_min_max(pos2(br.left(), my.min(br.center().y)), pos2(br.right(), my.max(br.center().y)));
            p.rect_filled(fill, theme::ecke_s(), theme::deckend(farbe, 0.90 * dimm));
            widgets::linie_h(&p, br.left(), br.right(), br.center().y, theme::OLED_DIM);
        } else if val > 0.005 {
            let h = val * br.height();
            let fill = Rect::from_min_max(pos2(br.left(), br.bottom() - h), br.max);
            p.rect_filled(fill, theme::ecke_s(), theme::deckend(farbe, 0.92 * dimm));
        }
    }
    p.text(
        pos2(m_rect.center().x, rect.bottom() - 2.0),
        Align2::CENTER_BOTTOM,
        if gross { "WET  φ" } else { "WET" },
        theme::schrift(theme::FS_MIKRO),
        theme::OLED_DIM,
    );
    p_out.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
}

// ---------------------------------------------------------------------------
// Kurzfassung im Geräte-Rack (`D`)
// ---------------------------------------------------------------------------

pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut ChorusEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-chorus-kurz", u.plugin_id));
    let ctx = ui.ctx().clone();
    let (wl, wr, lfo_live, korr, _aktiv) = live_werte(u, &ctx);
    let p = ui.painter().clone();
    let gap = theme::abstand::S;
    if rect.width() < 220.0 || rect.height() < 70.0 {
        return;
    }
    analog_signatur_kante(&p, rect, e);
    let kompakt = rect.height() < 148.0;
    let akz = akzent_farbe(e);

    // 1. Kopfzeile: 5×7 Dot-Matrix + Preset + Sync
    let kopf_h = if kompakt { theme::H_S } else { theme::H_M };
    let kopf_r = Rect::from_min_size(pos2(rect.left(), rect.top() + if ist_analog_signatur(e) { 3.0 } else { 0.0 }), vec2(rect.width(), kopf_h));
    let body_top;
    if kompakt {
        let preset_b = 132.0f32.min(rect.width() * 0.24);
        let mod_b = 200.0f32.min(rect.width() * 0.36);
        let dm_b = (kopf_r.width() - preset_b - mod_b - 2.0 * theme::abstand::XS).max(110.0);
        let dm_r = Rect::from_min_size(kopf_r.min, vec2(dm_b, kopf_h));
        let dm_l = format!("{} · {}", e.modus.kurz().to_uppercase(), rate_dm(e));
        let dm_r_txt = format!("MIX {:2.0}%", e.mix * 100.0);
        dotmatrix::leiste(&p, &ctx, dm_r, 1.5, &[(&dm_l, led_farbe(e))], &[(&dm_r_txt, LedFarbe::Weiss)]);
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
        let dm_l = format!("{} · {}", e.modus.kurz().to_uppercase(), rate_dm(e));
        let dm_r_txt = format!("TIEFE {:2.0}%", e.tiefe * 100.0);
        dotmatrix::leiste(&p, &ctx, dm_r, 1.6, &[(&dm_l, led_farbe(e))], &[(&dm_r_txt, LedFarbe::Weiss)]);
        let pr = Rect::from_min_size(pos2(dm_r.right() + gap, kopf_r.top()), vec2(preset_b, kopf_h));
        werks_preset_menue(ui, pr, id.with("preset"), e);
        let sr = Rect::from_min_size(pos2(pr.right() + theme::abstand::XS, kopf_r.top()), vec2((kopf_r.right() - pr.right() - theme::abstand::XS).max(40.0), kopf_h));
        if bedien::schalter(ui, sr, id.with("sync"), if e.sync { "Sync" } else { "Hz" }, "Tempo-Sync umschalten", e.sync).clicked() {
            e.sync = !e.sync;
        }

        // 2. Modus- & Charakter-Streifen
        let bar_y = kopf_r.bottom() + theme::abstand::XS;
        let bar_h = theme::H_S;
        let ch_b = 148.0f32.min(rect.width() * 0.27);
        let mr = Rect::from_min_size(pos2(rect.left(), bar_y), vec2((rect.width() - ch_b - gap).max(160.0), bar_h));
        modus_leiste(ui, mr, id.with("modus"), e);
        let cr = Rect::from_min_max(pos2(mr.right() + gap, bar_y), pos2(rect.right(), bar_y + bar_h));
        if let Some(i) = bedien::umschalter(ui, cr, id.with("char"), "Charakter", &ChorusCharakter::KURZ, e.charakter as usize) {
            e.charakter = ChorusCharakter::aus_index(i);
            e.preset_name.clear();
        }
        body_top = mr.bottom() + gap;
    }

    // 3. Körper: Links OLED, rechts 2×3 A-Encoder
    let body = Rect::from_min_max(pos2(rect.left(), body_top), rect.max);
    let deck_b = 296.0f32.min(body.width() * 0.52);
    let oled_r = Rect::from_min_max(body.min, pos2(body.right() - deck_b - gap, body.bottom()));
    oled_chorus_display(ui, oled_r, e, u, wl, wr, lfo_live, korr, false);

    let deck = Rect::from_min_max(pos2(oled_r.right() + gap, body.top()), body.max);
    let sp = (deck.width() - 2.0 * theme::abstand::XS) / 3.0;
    let z_gap = if kompakt { theme::abstand::XS } else { theme::abstand::S };
    let einreihig = deck.height() < 2.0 * REGLER_H + z_gap;
    let mut y = deck.top();

    // Zeile 1: Rate/Note · Tiefe · Mix
    if e.sync {
        let nr = Rect::from_min_size(pos2(deck.left(), y + 5.0), vec2(sp, FELD_H));
        if let Some(i) = bedien::auswahl(ui, nr, id.with("note"), "Note", &ModNote::NAMEN, e.rate_note as usize) {
            e.rate_note = ModNote::aus_index(i);
            e.preset_name.clear();
        }
    } else if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(sp, REGLER_H)), id.with("rate"), u, chorus_param::RATE_HZ, "Rate", e.rate_hz, akz, false, false) {
        e.rate_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + sp + theme::abstand::XS, y), vec2(sp, REGLER_H)), id.with("tiefe"), u, chorus_param::TIEFE, "Tiefe", e.tiefe, akz, false, false) {
        e.tiefe = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (sp + theme::abstand::XS), y), vec2(sp, REGLER_H)), id.with("mix"), u, chorus_param::MIX, "Mix", e.mix, akz, false, false) {
        e.mix = v;
        e.preset_name.clear();
    }
    y += REGLER_H + z_gap;

    if einreihig {
        let btn_h = theme::H_XS + 2.0;
        if y + btn_h <= deck.bottom() + 2.0 {
            let cw = (deck.width() * 0.65).max(120.0);
            if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(cw, btn_h)), id.with("char-k"), "Charakter", &ChorusCharakter::KURZ, e.charakter as usize) {
                e.charakter = ChorusCharakter::aus_index(i);
                e.preset_name.clear();
            }
            let sx = deck.left() + cw + theme::abstand::XS;
            if bedien::schalter(ui, Rect::from_min_size(pos2(sx, y), vec2((deck.right() - sx).max(38.0), btn_h)), id.with("sync-k"), if e.sync { "Sync" } else { "Hz" }, "Tempo-Sync", e.sync).clicked() {
                e.sync = !e.sync;
            }
        }
        return;
    }

    // Zeile 2: Verzögerung · Feedback · Hochpass
    if y + REGLER_H <= deck.bottom() + 4.0 {
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(sp, REGLER_H)), id.with("verz"), u, chorus_param::VERZOEGERUNG_MS, "Verz.", e.verzoegerung_ms, theme::knob_value(), false, false) {
            e.verzoegerung_ms = v;
            e.preset_name.clear();
        }
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + sp + theme::abstand::XS, y), vec2(sp, REGLER_H)), id.with("fb"), u, chorus_param::FEEDBACK, "Wärme", e.feedback, theme::knob_value(), false, false) {
            e.feedback = v;
            e.preset_name.clear();
        }
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (sp + theme::abstand::XS), y), vec2(sp, REGLER_H)), id.with("hp"), u, chorus_param::HOCHPASS_HZ, "Hochpass", e.hochpass_hz, theme::knob_value(), false, false) {
            e.hochpass_hz = v;
            e.preset_name.clear();
        }
    }
}

// ---------------------------------------------------------------------------
// Großes Detail-Popout-Fenster (`860 × 480`)
// ---------------------------------------------------------------------------

pub fn fenster(ui: &mut Ui, e: &mut ChorusEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-chorus-fenster", u.plugin_id));
    let ctx = ui.ctx().clone();
    let (wl, wr, lfo_live, korr, _aktiv) = live_werte(u, &ctx);
    let aussen = ui.max_rect();
    ui.painter().rect_filled(aussen, 0.0, theme::panel());
    analog_signatur_kante(ui.painter(), aussen, e);
    let gesamt = aussen.shrink(theme::abstand::XL);
    if gesamt.width() < 500.0 || gesamt.height() < 320.0 {
        return;
    }
    let p = ui.painter().clone();
    let gap = theme::abstand::M;
    let akz = akzent_farbe(e);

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
    let rechts_dm = format!("{}  MIX {:2.0}%", rate_dm(e), e.mix * 100.0);
    dotmatrix::leiste(&p, &ctx, dm_r, 1.5, &[(&preset_lbl, led_farbe(e))], &[(&rechts_dm, LedFarbe::Weiss)]);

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
    if bedien::schalter(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2((kopf_r.right() - rx).max(52.0), kopf_h)), id.with("init"), "Standard", "Auf Standard-Chorus zurücksetzen", false).clicked() {
        *e = ChorusEinstellung::default();
    }

    // 2. Modus-, Charakter- & Sync-Leiste
    let bar_y = kopf_r.bottom() + theme::abstand::S;
    let bar_h = FELD_H;
    let mod_w = (gesamt.width() * 0.48).clamp(280.0, 390.0);
    modus_leiste(ui, Rect::from_min_size(pos2(gesamt.left(), bar_y), vec2(mod_w, bar_h)), id.with("f-modus"), e);
    let ch_x = gesamt.left() + mod_w + theme::abstand::M;
    let ch_w = (gesamt.width() * 0.32).clamp(180.0, 260.0);
    if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(ch_x, bar_y), vec2(ch_w, bar_h)), id.with("f-char"), "Charakter", &ChorusCharakter::NAMEN, e.charakter as usize) {
        e.charakter = ChorusCharakter::aus_index(i);
        e.preset_name.clear();
    }
    let sync_x = ch_x + ch_w + theme::abstand::M;
    if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(sync_x, bar_y), vec2((gesamt.right() - sync_x).max(88.0), bar_h)), id.with("f-sync"), "Modulationstakt", &["Frei Hz", "Sync"], usize::from(e.sync)) {
        e.sync = i == 1;
    }

    // 3. Großes Live-OLED-Modulations-Display
    let deck_h = 136.0;
    let oled_r = Rect::from_min_max(
        pos2(gesamt.left(), bar_y + bar_h + gap),
        pos2(gesamt.right(), (gesamt.bottom() - deck_h - gap).max(bar_y + bar_h + 110.0)),
    );
    oled_chorus_display(ui, oled_r, e, u, wl, wr, lfo_live, korr, true);

    // 4. Unteres 3-Sektionen-Deck: MODULATION | RAUM & KLANG | AUSGANG
    let inhalt = Rect::from_min_max(pos2(gesamt.left(), oled_r.bottom() + gap), gesamt.max);
    let sep = theme::abstand::M;
    let w_ges = inhalt.width() - 4.0 * sep;
    let w_s1 = w_ges * 0.36;
    let w_s2 = w_ges * 0.38;
    let w_s3 = w_ges - w_s1 - w_s2;

    let mut sx = inhalt.left();
    let row0_y = inhalt.top() + 20.0;
    let row1_y = row0_y + REGLER_H + theme::abstand::M;

    // Sektion 1: MODULATION (Rate/Note, Tiefe, Stereo-Phase)
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "MODULATION", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    let k2 = (w_s1 - theme::abstand::S) * 0.5;
    if e.sync {
        if let Some(i) = bedien::auswahl(ui, Rect::from_min_size(pos2(sx, row0_y + 4.0), vec2(k2, FELD_H)), id.with("f-note"), "Notenwert", &ModNote::NAMEN, e.rate_note as usize) {
            e.rate_note = ModNote::aus_index(i);
            e.preset_name.clear();
        }
    } else if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(k2, REGLER_H)), id.with("f-rate"), u, chorus_param::RATE_HZ, "Rate", e.rate_hz, akz, false, false) {
        e.rate_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2 + theme::abstand::S, row0_y), vec2(k2, REGLER_H)), id.with("f-tiefe"), u, chorus_param::TIEFE, "Tiefe", e.tiefe, akz, false, false) {
        e.tiefe = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(k2, REGLER_H)), id.with("f-phase"), u, chorus_param::STEREO_PHASE, "Stereo-Phase", e.stereo_phase_grad, theme::eis(), false, false) {
        e.stereo_phase_grad = v;
        e.preset_name.clear();
    }

    sx += w_s1 + sep;
    bedien::trenner(ui, sx, inhalt.top(), inhalt.bottom());
    sx += sep;

    // Sektion 2: BREITE & KLANG (Verzögerung, Hochpass, Feedback/Wärme)
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "BREITE & KLANG", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    let k2_2 = (w_s2 - theme::abstand::S) * 0.5;
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(k2_2, REGLER_H)), id.with("f-verz"), u, chorus_param::VERZOEGERUNG_MS, "Verzögerung", e.verzoegerung_ms, theme::knob_value(), false, false) {
        e.verzoegerung_ms = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2_2 + theme::abstand::S, row0_y), vec2(k2_2, REGLER_H)), id.with("f-hp"), u, chorus_param::HOCHPASS_HZ, "Hochpass", e.hochpass_hz, theme::knob_value(), false, false) {
        e.hochpass_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(k2_2, REGLER_H)), id.with("f-fb"), u, chorus_param::FEEDBACK, "Feedback / Wärme", e.feedback, akz, false, false) {
        e.feedback = v;
        e.preset_name.clear();
    }

    sx += w_s2 + sep;
    bedien::trenner(ui, sx, inhalt.top(), inhalt.bottom());
    sx += sep;

    // Sektion 3: AUSGANG (Mix, Ausgang)
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "AUSGANG", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(w_s3, REGLER_H)), id.with("f-mix"), u, chorus_param::MIX, "Mix", e.mix, akz, false, false) {
        e.mix = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(w_s3, REGLER_H)), id.with("f-aus"), u, chorus_param::AUSGANG_DB, "Ausgang", e.ausgang_db, theme::knob_value(), true, false) {
        e.ausgang_db = v;
        e.preset_name.clear();
    }
}
