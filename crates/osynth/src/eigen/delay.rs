//! Oberfläche von OSYNTH Echo (`OSY-125`) in der digitalen OSYNTH-A-Linie
//! (`Nacht-Alu` & `Alu-Hell`, 100 % Designsystem-konform, 0-Hz-Idle):
//!
//! * **5×7-Dot-Matrix-Zeit-/Noten-Anzeige** (`1/8. · 375 MS`, Feedback, Freeze/Nur Wet).
//! * **Kategorisiertes 30-Preset-Menü** (`Tape & Warm`, `Ping-Pong & Stereo`, `Dub & Analog`,
//!   `Slapback & Kurz`, `Freq-Shift & Kreativ`, `Ambient & Smear`) mit `<`/`>`-Weiterschaltung.
//! * **Stilisierter Charakter-Wahlschalter** (`Digital | Tape | Analog | Lo-Fi | Freq-Shift`) mit
//!   eigenständiger semantischer Farbkodierung und taktiler Aktiv-Leiste.
//! * **OLED-Echo-Tap-/Decay-Grafik**: zeigt exakte L/R- bzw. Ping-Pong-/M-S-Impulsfolgen inkl.
//!   Feel, Shuffle, Stereo-Spread, Diffusion-Smear, 115-%-Selbstoszillations-Reserve,
//!   Hilbert-Frequenzverschiebung je Echo sowie Live-Wet-/Ducking-Meter.
//! * **Matte Typ-1-A-Encoder** in Inline-Kurzfassung (`kurz`) und 4-Sektionen-Detail-Popout (`fenster`).
use super::bedien::{self, FELD_H, REGLER_H, ReglerDaten};
use super::{Umfeld, kurve};
use crate::dotmatrix::{self, LedFarbe};
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_modell::delay::{
    DELAY_WERKS_GRUPPEN, DELAY_WERKS_PRESETS, DelayCharakter, DelayEinstellung, DelayNote,
    DelayStereoModus, DelayZeitWechsel, delay_param, delay_werks_preset,
};
use std::sync::atomic::Ordering;

/// Grundgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const GRUNDGROESSE: egui::Vec2 = vec2(900.0, 520.0);
/// Mindestgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const MINDESTGROESSE: egui::Vec2 = vec2(740.0, 440.0);
/// Breite im Geräte-Rack (`D`).
pub const KURZ_BREITE: f32 = 640.0;

const STEREO_KURZ: [&str; 4] = ["Link", "Dual", "Ping", "M/S"];

fn charakter_farbe(c: DelayCharakter) -> Color32 {
    match c {
        DelayCharakter::Digital => theme::eis(),
        DelayCharakter::Tape => theme::akzent(),
        DelayCharakter::Analog => theme::amber(),
        DelayCharakter::VintageLoFi => theme::green(),
        DelayCharakter::FreqShift => theme::violett(),
    }
}

fn charakter_led(c: DelayCharakter) -> LedFarbe {
    match c {
        DelayCharakter::Digital => LedFarbe::Weiss,
        DelayCharakter::Tape => LedFarbe::Orange,
        DelayCharakter::Analog => LedFarbe::Orange,
        DelayCharakter::VintageLoFi => LedFarbe::Gruen,
        DelayCharakter::FreqShift => LedFarbe::Orange,
    }
}

fn zeit_kurz_dm(e: &DelayEinstellung, live_l_ms: f32, live_r_ms: f32) -> String {
    let dual = matches!(e.stereo_modus, DelayStereoModus::Dual | DelayStereoModus::MidSide);
    if e.sync {
        if dual {
            format!("{}/{}", e.note_l.name().to_uppercase(), e.note_r.name().to_uppercase())
        } else {
            format!("{} · {:.0}MS", e.note_l.name().to_uppercase(), live_l_ms)
        }
    } else if dual {
        format!("{:.0}/{:.0}MS", live_l_ms, live_r_ms)
    } else {
        format!("{:.0} MS", live_l_ms)
    }
}

fn live_werte(u: &Umfeld, e: &DelayEinstellung, ctx: &egui::Context) -> (f32, f32, f32, f32, f32, bool) {
    let (def_l, def_r) = if e.sync {
        (e.note_l.ms_bei_bpm(120.0) as f32, e.note_r.ms_bei_bpm(120.0) as f32)
    } else {
        (e.zeit_l_ms as f32, e.zeit_r_ms as f32)
    };
    let Some(g) = u.geteilt else {
        return (0.0, 0.0, def_l, def_r, 0.0, false);
    };
    let aktiv = !u.umgangen && g.anzeige.delay.aktiv.load(Ordering::Relaxed);
    let wl = g.anzeige.delay.wet_spitze[0].tauschen(0.0);
    let wr = g.anzeige.delay.wet_spitze[1].tauschen(0.0);
    let tl = g.anzeige.delay.zeit_ms[0].lesen().clamp(1.0, 4200.0);
    let tr = g.anzeige.delay.zeit_ms[1].lesen().clamp(1.0, 4200.0);
    let duck = g.anzeige.delay.ducking_db.lesen().max(0.0);
    if aktiv {
        ctx.request_repaint();
    }
    (wl, wr, tl, tr, duck, aktiv)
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
    ersatz: Option<&str>,
) -> Option<f64> {
    let b = delay_param::bereich(param_id)?;
    let hilfe = delay_param::name(param_id).unwrap_or(kurz);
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
            ersatz,
        },
    )
    .neu
}

fn preset_kurz_anzeige(e: &DelayEinstellung) -> String {
    if e.preset_name.is_empty() {
        "Eigenes Preset".to_string()
    } else {
        DELAY_WERKS_PRESETS
            .iter()
            .find(|p| p.name == e.preset_name)
            .map(|p| p.kurz.to_string())
            .unwrap_or_else(|| e.preset_name.clone())
    }
}

fn preset_weiterschalten(e: &mut DelayEinstellung, schritt: i32) {
    let n = DELAY_WERKS_PRESETS.len() as i32;
    if n <= 0 {
        return;
    }
    let idx = DELAY_WERKS_PRESETS.iter().position(|p| p.name == e.preset_name).map(|i| i as i32).unwrap_or(0);
    let neu_idx = (idx + schritt).rem_euclid(n) as usize;
    if let Some(neu) = delay_werks_preset(DELAY_WERKS_PRESETS[neu_idx].name) {
        *e = neu;
    }
}

/// Nach 6 Kategorien gegliedertes 30-Preset-Menü für OSYNTH Echo.
fn werks_preset_menue(ui: &mut Ui, rect: Rect, id: Id, e: &mut DelayEinstellung) {
    let resp = ui.interact(rect, id, Sense::click());
    let anzeige = preset_kurz_anzeige(e);
    let label = format!("Echo Preset: {anzeige}");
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
        if offen || z.hover { theme::t_hi() } else { fg },
    );
    widgets::icon(p, pfeil, widgets::Icon::Pfeil, if z.hover || offen { theme::t_hi() } else { theme::t_2() });

    let mut wahl: Option<&'static str> = None;
    let aktiv_name = e.preset_name.clone();
    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(248.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(236.0);
        malen::menue_titel(ui, &format!("Echo Presets ({})", DELAY_WERKS_PRESETS.len()));
        for gruppe in DELAY_WERKS_GRUPPEN {
            let anzahl = DELAY_WERKS_PRESETS.iter().filter(|p| p.gruppe == gruppe).count();
            let aktiv_in_gruppe = DELAY_WERKS_PRESETS.iter().any(|p| p.gruppe == gruppe && p.name == aktiv_name);
            let titel = egui::RichText::new(format!("{gruppe} ({anzahl})"))
                .font(theme::schrift_medium(theme::FS_TEXT))
                .color(if aktiv_in_gruppe { theme::akzent() } else { theme::t() });
            ui.menu_button(titel, |ui| {
                malen::menue_buendig(ui);
                ui.set_min_width(220.0);
                malen::menue_titel(ui, gruppe);
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    for info in DELAY_WERKS_PRESETS.iter().filter(|p| p.gruppe == gruppe) {
                        if bedien::eintrag(ui, info.kurz, aktiv_name == info.name).clicked() {
                            wahl = Some(info.name);
                            ui.close();
                        }
                    }
                });
            });
        }
    });
    if let Some(name) = wahl
        && let Some(neu) = delay_werks_preset(name)
    {
        *e = neu;
    }
}

/// Stilisierter taktiler 5-Stufen-Charakter-Wahlschalter (`Digital | Tape | Analog | Lo-Fi | Freq-Shift`)
/// mit eigener Signaturfarbe und leuchtendem Boden-Indikator.
fn charakter_leiste(ui: &mut Ui, rect: Rect, id: Id, e: &mut DelayEinstellung) {
    let n = DelayCharakter::ALLE.len();
    let gap = theme::abstand::XXS;
    let b = (rect.width() - gap * (n as f32 - 1.0)) / n as f32;
    let ppp = ui.pixels_per_point();
    for (idx, ch) in DelayCharakter::ALLE.into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.left() + idx as f32 * (b + gap), rect.top()), vec2(b, rect.height()));
        let aktiv = e.charakter == ch;
        let resp = ui.interact(r, id.with(("ch", idx)), Sense::click());
        let label = format!("Charakter: {}", ch.name());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, aktiv, &label));
        let p = ui.painter();
        let farbe = charakter_farbe(ch);
        let bg = if aktiv {
            theme::ctl_hi()
        } else if resp.hovered() {
            theme::ctl_hover()
        } else {
            theme::ctl()
        };
        p.rect_filled(r, theme::ecke_m(), bg);
        if aktiv {
            // Taktile Signatur-Leiste unten & dezente Umrandung
            let streifen = Rect::from_min_max(pos2(r.left() + 3.0, r.bottom() - 2.5), pos2(r.right() - 3.0, r.bottom()));
            p.rect_filled(streifen, theme::ecke_s(), farbe);
            p.rect_stroke(r, theme::ecke_m(), theme::strich(ppp, theme::deckend(farbe, 0.72)), StrokeKind::Inside);
        } else {
            p.rect_stroke(r, theme::ecke_m(), theme::strich(ppp, theme::hair()), StrokeKind::Inside);
        }
        widgets::text_gekuerzt(
            p,
            r.shrink2(vec2(3.0, 0.0)),
            Align2::CENTER_CENTER,
            ch.kurz(),
            if aktiv { theme::schrift_semibold(theme::FS_KLEIN) } else { theme::schrift(theme::FS_KLEIN) },
            if aktiv { theme::t_hi() } else if resp.hovered() { theme::t() } else { theme::t_2() },
        );
        if resp.clicked() {
            e.charakter = ch;
            e.preset_name.clear();
        }
    }
}

/// Tiefschwarze OLED-Echo-Tap-/Decay-Grafik: zeigt L (oben) / R (unten) bzw. Ping-Pong- und
/// Mid-Side-Echos entlang der Zeitachse mit Feedback-Hüllkurve, Diffusion-Halo, Freq-Shift-Hinweis
/// sowie Live-Wet- und Ducking-Metern.
#[allow(clippy::too_many_arguments)]
fn oled_echo_display(
    ui: &mut Ui,
    rect: Rect,
    e: &DelayEinstellung,
    u: &Umfeld,
    wl: f32,
    wr: f32,
    tl_ms: f32,
    tr_ms: f32,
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
    let akz = charakter_farbe(e.charakter);
    let cy = feld.center().y;
    let halb_h = (feld.height() * 0.44).max(10.0);

    // Sinnvolles Zeitfenster so wählen, dass ca. 7–8 Echos sichtbar sind
    let basis_ms = tl_ms.max(tr_ms).max(15.0) as f64;
    let fenster_ms = (basis_ms * 7.5).clamp(120.0, 8000.0);
    let x_ms = |ms: f64| -> f32 {
        feld.left() + ((ms / fenster_ms).clamp(0.0, 1.0) as f32) * feld.width()
    };

    // 1. Zeit-Raster & Mittellinie (L oben / R unten)
    let teiler = if gross { 8 } else { 4 };
    for i in 0..=teiler {
        let frac = i as f64 / teiler as f64;
        let x = feld.left() + (frac as f32) * feld.width();
        widgets::linie_v(&p, x, feld.top(), feld.bottom(), if i == 0 { theme::kurve_raster_null() } else { theme::kurve_raster() });
        if i > 0 && i < teiler {
            let ms = fenster_ms * frac;
            let lbl = if ms >= 1000.0 {
                format!("{}s", theme::zahl(ms * 0.001, 1))
            } else {
                format!("{:.0}ms", ms)
            };
            p.text(pos2(x, rect.bottom() - 2.0), Align2::CENTER_BOTTOM, lbl, theme::schrift(theme::FS_MIKRO), theme::OLED_DIM);
        }
    }
    widgets::linie_h(&p, feld.left(), feld.right(), cy, theme::kurve_raster_null());

    // Seiten-Marken L/R bzw. M/S
    let (oben_tag, unten_tag) = if e.stereo_modus == DelayStereoModus::MidSide { ("M", "S") } else { ("L", "R") };
    p.text(pos2(feld.left() + 3.0, feld.top() + 2.0), Align2::LEFT_TOP, oben_tag, theme::schrift_bold(theme::FS_MIKRO), theme::OLED_DIM);
    p.text(pos2(feld.left() + 3.0, feld.bottom() - 2.0), Align2::LEFT_BOTTOM, unten_tag, theme::schrift_bold(theme::FS_MIKRO), theme::OLED_DIM);

    // 2. Trockener Eingangs-Impuls bei t = 0 (sofern nicht Nur-Wet)
    if !e.nur_wet {
        let dry_h = halb_h * (1.0 - e.mix as f32 * 0.65).clamp(0.25, 0.95);
        p.line_segment([pos2(feld.left() + 2.0, cy - dry_h), pos2(feld.left() + 2.0, cy + dry_h)], Stroke::new(2.0, theme::deckend(theme::OLED_TEXT, 0.65 * dimm)));
    }

    // 3. Echo-Taps berechnen (exakt passend zu Gelinkt / Dual / PingPong / MidSide + Feel/Shuffle/Spread)
    let fb = if e.freeze { 0.99 } else { e.feedback.clamp(0.0, 1.15) };
    let selbst_osz = fb > 1.0 && !e.freeze;
    let tap_farbe_l = if selbst_osz { theme::red() } else { akz };
    let tap_farbe_r = if selbst_osz { theme::amber() } else { theme::eis() };

    let zeichne_tap = |t_ms: f64, amp: f64, oben: bool, farbe: Color32, echo_idx: usize| {
        if t_ms <= 0.0 || t_ms > fenster_ms {
            return;
        }
        let x = x_ms(t_ms);
        let h = (amp.clamp(0.04, 1.0) as f32) * halb_h;
        let y1 = if oben { cy - h } else { cy + h };
        // Diffusion / Smear: weiche verwaschene Fahne hinter jedem Echo-Stab
        if e.diffusion > 0.03 {
            let smear_b = (8.0 + 28.0 * e.diffusion as f32).min(feld.right() - x);
            let sr = if oben {
                Rect::from_min_max(pos2(x, y1 + h * 0.25), pos2(x + smear_b, cy))
            } else {
                Rect::from_min_max(pos2(x, cy), pos2(x + smear_b, y1 - h * 0.25))
            };
            p.rect_filled(sr, theme::ecke_s(), theme::deckend(farbe, (0.20 * e.diffusion as f32) * dimm));
        }
        let dicke = if gross { 2.8 } else { 2.2 };
        p.line_segment([pos2(x, cy), pos2(x, y1)], Stroke::new(dicke, theme::deckend(farbe, 0.92 * dimm)));
        p.circle_filled(pos2(x, y1), if gross { 2.6 } else { 2.0 }, theme::deckend(theme::OLED_TEXT, 0.88 * dimm));

        // Freq-Shift-Modus: bei den ersten 4 Echos die kumulierte Frequenzverschiebung in Hz zeigen
        if gross && e.charakter == DelayCharakter::FreqShift && e.freq_shift_hz.abs() >= 1.0 && echo_idx <= 4 {
            let df = e.freq_shift_hz * echo_idx as f64;
            let sign = if df >= 0.0 { "+" } else { "−" };
            let txt = format!("{sign}{:.0}Hz", df.abs());
            if oben {
                p.text(pos2(x, (y1 - 4.0).max(feld.top() + 8.0)), Align2::CENTER_BOTTOM, txt, theme::schrift(theme::FS_MIKRO), theme::deckend(theme::violett(), 0.95));
            } else if e.stereo_modus == DelayStereoModus::PingPong {
                p.text(pos2(x, (y1 + 4.0).min(feld.bottom() - 8.0)), Align2::CENTER_TOP, txt, theme::schrift(theme::FS_MIKRO), theme::deckend(theme::eis(), 0.95));
            }
        }
    };

    let tl = tl_ms.max(5.0) as f64;
    let tr = tr_ms.max(5.0) as f64;
    match e.stereo_modus {
        DelayStereoModus::PingPong => {
            // Klassischer Ping-Pong-Zickzack: L -> R -> L -> R ...
            let mut t_acc = 0.0;
            let mut amp = 0.92;
            for k in 1..=14usize {
                let ist_l = k % 2 == 1;
                t_acc += if ist_l { tl } else { tr };
                zeichne_tap(t_acc, amp, ist_l, if ist_l { tap_farbe_l } else { tap_farbe_r }, k);
                amp = (amp * fb.min(1.04)).min(1.0);
                if amp < 0.05 || t_acc > fenster_ms {
                    break;
                }
            }
        }
        _ => {
            // Gelinkt, Dual oder Mid-Side: unabhängige L/R-Ketten
            let mut amp_l = 0.92;
            let mut amp_r = 0.92;
            for k in 1..=12usize {
                zeichne_tap(tl * k as f64, amp_l, true, tap_farbe_l, k);
                zeichne_tap(tr * k as f64, amp_r, false, tap_farbe_r, k);
                amp_l = (amp_l * fb.min(1.04)).min(1.0);
                amp_r = (amp_r * fb.min(1.04)).min(1.0);
                if amp_l.max(amp_r) < 0.05 && k > 2 {
                    break;
                }
            }
        }
    }

    // 4. Kopf-Telemetrie im OLED
    let kopf_l = format!(
        "{} · {} · {}",
        e.charakter.name().to_uppercase(),
        e.stereo_modus.name().to_uppercase(),
        e.zeit_wechsel.name().to_uppercase()
    );
    p.text(pos2(feld.left(), rect.top() + 5.0), Align2::LEFT_TOP, kopf_l, theme::schrift_semibold(theme::FS_MIKRO), theme::OLED_TEXT);

    let kopf_r = if e.freeze {
        "FREEZE HOLD".to_string()
    } else if selbst_osz {
        format!("SELBSTOSZ. {:.0}%", fb * 100.0)
    } else {
        format!("HP {:.0}Hz · LP {:.1}k", e.hp_hz, e.lp_hz * 0.001)
    };
    p.text(
        pos2(feld.right(), rect.top() + 5.0),
        Align2::RIGHT_TOP,
        kopf_r,
        theme::schrift_semibold(theme::FS_MIKRO),
        if e.freeze { theme::eis() } else if selbst_osz { theme::red() } else { theme::OLED_DIM },
    );

    // 5. Rechte Meter-Spalte: Wet L/R + Ducking GR
    let m_rect = Rect::from_min_max(pos2(feld.right() + theme::abstand::M, feld.top()), pos2(rect.right() - theme::abstand::S, feld.bottom()));
    let col_b = ((m_rect.width() - 4.0) / 3.0).max(4.0);
    let db_norm = |lin: f32| -> f32 {
        if lin <= 1e-5 { 0.0 } else { ((20.0 * lin.log10() + 48.0) / 48.0).clamp(0.0, 1.0) }
    };
    let bars = [(db_norm(wl), akz), (db_norm(wr), akz), ((duck_db / 18.0).clamp(0.0, 1.0), theme::amber())];
    for (idx, (val, farbe)) in bars.into_iter().enumerate() {
        let bx = m_rect.left() + idx as f32 * (col_b + 2.0);
        let br = Rect::from_min_max(pos2(bx, m_rect.top()), pos2(bx + col_b, m_rect.bottom()));
        p.rect_filled(br, theme::ecke_s(), theme::kurve_raster());
        if val > 0.005 {
            let h = val * br.height();
            let fill = if idx == 2 {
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
// Kurzfassung im Geräte-Rack (`D`)
// ---------------------------------------------------------------------------

/// Kurzfassung von OSYNTH Echo im Geräte-Rack (`D`, Breite `KURZ_BREITE`).
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut DelayEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-delay-kurz", u.plugin_id));
    let ctx = ui.ctx().clone();
    let (wl, wr, tl_ms, tr_ms, duck_db, _aktiv) = live_werte(u, e, &ctx);
    let p = ui.painter().clone();
    let gap = theme::abstand::S;
    if rect.width() < 220.0 || rect.height() < 70.0 {
        return;
    }
    let kompakt = rect.height() < 148.0;

    // --- 1. Kopfzeile: 5×7 Dot-Matrix + Kategorisiertes Preset-Menü + Sync + Band/Sanft (oder Charakter im Kompakt-Modus)
    let kopf_h = if kompakt { theme::H_S } else { theme::H_M };
    let kopf_r = Rect::from_min_size(rect.min, vec2(rect.width(), kopf_h));
    let body_top;
    if kompakt {
        let preset_b = 136.0f32.min(rect.width() * 0.22);
        let ch_b = 216.0f32.min(rect.width() * 0.36);
        let dm_b = (kopf_r.width() - preset_b - ch_b - 2.0 * theme::abstand::XS).max(120.0);
        let dm_r = Rect::from_min_size(kopf_r.min, vec2(dm_b, kopf_h));
        let zeit_txt = zeit_kurz_dm(e, tl_ms, tr_ms);
        let fb_txt = if e.freeze { "HOLD".to_string() } else { format!("FB {:2.0}%", e.feedback * 100.0) };
        dotmatrix::leiste(&p, &ctx, dm_r, 1.5, &[(&zeit_txt, charakter_led(e.charakter))], &[(&fb_txt, if e.feedback > 1.0 { LedFarbe::Rot } else { LedFarbe::Weiss })]);
        let pr = Rect::from_min_size(pos2(dm_r.right() + theme::abstand::XS, kopf_r.top()), vec2(preset_b, kopf_h));
        werks_preset_menue(ui, pr, id.with("preset"), e);
        let ch_r = Rect::from_min_max(pos2(pr.right() + theme::abstand::XS, kopf_r.top()), pos2(kopf_r.right(), kopf_r.bottom()));
        charakter_leiste(ui, ch_r, id.with("char"), e);
        body_top = kopf_r.bottom() + theme::abstand::XS;
    } else {
        let preset_b = 152.0f32.min(rect.width() * 0.25);
        let sync_b = 44.0;
        let wech_b = 52.0;
        let rechts_b = preset_b + sync_b + wech_b + 2.0 * theme::abstand::XS;
        let dm_b = (kopf_r.width() - rechts_b - gap).max(140.0);
        let dm_r = Rect::from_min_size(kopf_r.min, vec2(dm_b, kopf_h));

        let zeit_txt = zeit_kurz_dm(e, tl_ms, tr_ms);
        let fb_txt = if e.freeze { "FREEZE".to_string() } else { format!("FB {:3.0}%", e.feedback * 100.0) };
        dotmatrix::leiste(&p, &ctx, dm_r, 1.7, &[(&zeit_txt, charakter_led(e.charakter))], &[(&fb_txt, if e.feedback > 1.0 { LedFarbe::Rot } else { LedFarbe::Weiss })]);

        let mut rx = dm_r.right() + gap;
        let pr = Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(preset_b, kopf_h));
        werks_preset_menue(ui, pr, id.with("preset"), e);
        rx = pr.right() + theme::abstand::XS;

        let sr = Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(sync_b, kopf_h));
        if bedien::schalter(ui, sr, id.with("sync"), if e.sync { "Sync" } else { "ms" }, "Tempo-Sync umschalten", e.sync).clicked() {
            e.sync = !e.sync;
        }
        rx = sr.right() + theme::abstand::XS;

        let wr_r = Rect::from_min_size(pos2(rx, kopf_r.top()), vec2((kopf_r.right() - rx).max(40.0), kopf_h));
        if bedien::schalter(ui, wr_r, id.with("wechsel"), e.zeit_wechsel.name(), "Zeitwechsel: Band (Repitch) vs. Sanft (Crossfade)", e.zeit_wechsel == DelayZeitWechsel::Band).clicked() {
            e.zeit_wechsel = if e.zeit_wechsel == DelayZeitWechsel::Band { DelayZeitWechsel::Sanft } else { DelayZeitWechsel::Band };
        }

        // --- 2. Charakter- & Stereo-Streifen
        let ch_y = kopf_r.bottom() + theme::abstand::XS;
        let ch_h = theme::H_S;
        let stereo_b = 148.0f32.min(rect.width() * 0.25);
        let ch_r = Rect::from_min_size(pos2(rect.left(), ch_y), vec2((rect.width() - stereo_b - gap).max(160.0), ch_h));
        charakter_leiste(ui, ch_r, id.with("char"), e);
        let st_r = Rect::from_min_max(pos2(ch_r.right() + gap, ch_y), pos2(rect.right(), ch_y + ch_h));
        if let Some(i) = bedien::umschalter(ui, st_r, id.with("stereo"), "Stereo-Modus", &STEREO_KURZ, e.stereo_modus as usize) {
            e.stereo_modus = DelayStereoModus::aus_index(i);
            e.preset_name.clear();
        }
        body_top = ch_r.bottom() + gap;
    }

    // --- 3. Körper: Links OLED-Echo-Grafik, rechts 2×3 A-Encoder + Schalter
    let body = Rect::from_min_max(pos2(rect.left(), body_top), rect.max);
    let deck_b = 310.0f32.min(body.width() * 0.50);
    let oled_r = Rect::from_min_max(body.min, pos2(body.right() - deck_b - gap, body.bottom()));
    oled_echo_display(ui, oled_r, e, u, wl, wr, tl_ms, tr_ms, duck_db, false);

    let deck = Rect::from_min_max(pos2(oled_r.right() + gap, body.top()), body.max);
    let akz = charakter_farbe(e.charakter);
    let sp = (deck.width() - 2.0 * theme::abstand::XS) / 3.0;
    let z_gap = if kompakt { theme::abstand::XS } else { theme::abstand::S };
    let einreihig = deck.height() < 2.0 * REGLER_H + z_gap;
    let mut y = deck.top();

    // Zeile 1: Zeit/Note L · Feedback · Mix
    if e.sync {
        let nr = Rect::from_min_size(pos2(deck.left(), y + 5.0), vec2(sp, FELD_H));
        if let Some(i) = bedien::auswahl(ui, nr, id.with("note-l"), "Note L", &DelayNote::NAMEN, e.note_l as usize) {
            e.note_l = DelayNote::aus_index(i);
            e.preset_name.clear();
        }
    } else if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(sp, REGLER_H)), id.with("zeit-l"), u, delay_param::ZEIT_L_MS, "Zeit L", e.zeit_l_ms, akz, false, false, None) {
        e.zeit_l_ms = v;
        e.preset_name.clear();
    }
    let fb_col = if e.feedback > 1.0 { theme::red() } else { akz };
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + sp + theme::abstand::XS, y), vec2(sp, REGLER_H)), id.with("fb"), u, delay_param::FEEDBACK, "Feedback", e.feedback, fb_col, false, false, None) {
        e.feedback = v;
        e.preset_name.clear();
    }
    let mix_ersatz = e.nur_wet.then_some("Nur Wet");
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (sp + theme::abstand::XS), y), vec2(sp, REGLER_H)), id.with("mix"), u, delay_param::MIX, "Mix", e.mix, akz, false, e.nur_wet, mix_ersatz) {
        e.mix = v;
        e.preset_name.clear();
    }
    y += REGLER_H + z_gap;

    // Kompakt-Einzeiler (< 72 pt Körperhöhe): Stereo-Modus + Nur Wet + Freeze direkt unter Zeile 1
    if einreihig {
        let btn_h = theme::H_XS + 2.0;
        if y + btn_h <= deck.bottom() + 2.0 {
            let st_w = (deck.width() * 0.46).max(122.0);
            if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(st_w, btn_h)), id.with("stereo-k"), "Stereo-Modus", &STEREO_KURZ, e.stereo_modus as usize) {
                e.stereo_modus = DelayStereoModus::aus_index(i);
                e.preset_name.clear();
            }
            let rx = deck.left() + st_w + theme::abstand::XS;
            let sw_b = ((deck.right() - rx) - 2.0 * theme::abstand::XS) / 3.0;
            if bedien::schalter(ui, Rect::from_min_size(pos2(rx, y), vec2(sw_b, btn_h)), id.with("sync-k"), if e.sync { "Sync" } else { "ms" }, "Tempo-Sync umschalten", e.sync).clicked() {
                e.sync = !e.sync;
            }
            if bedien::schalter(ui, Rect::from_min_size(pos2(rx + sw_b + theme::abstand::XS, y), vec2(sw_b, btn_h)), id.with("wet-k"), "Wet", "Kill-Dry für Send-Bus", e.nur_wet).clicked() {
                e.nur_wet = !e.nur_wet;
            }
            if bedien::schalter(ui, Rect::from_min_size(pos2(rx + 2.0 * (sw_b + theme::abstand::XS), y), vec2(sw_b, btn_h)), id.with("frz-k"), "Hold", "Echo-Loop einfrieren", e.freeze).clicked() {
                e.freeze = !e.freeze;
            }
        }
        return;
    }

    // Zeile 2: Tiefpass · Mod (oder Freq-Shift im FreqShift-Modus) · Ducking
    if y + REGLER_H <= deck.bottom() + 4.0 {
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(sp, REGLER_H)), id.with("lp"), u, delay_param::LP_HZ, "Tiefpass", e.lp_hz, theme::knob_value(), false, false, None) {
            e.lp_hz = v;
            e.preset_name.clear();
        }
        if e.charakter == DelayCharakter::FreqShift {
            if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + sp + theme::abstand::XS, y), vec2(sp, REGLER_H)), id.with("fsh"), u, delay_param::FREQ_SHIFT_HZ, "Shift Hz", e.freq_shift_hz, theme::violett(), true, false, None) {
                e.freq_shift_hz = v;
                e.preset_name.clear();
            }
        } else if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + sp + theme::abstand::XS, y), vec2(sp, REGLER_H)), id.with("mod"), u, delay_param::MOD_TIEFE, "Mod", e.mod_tiefe, theme::knob_value(), false, false, None) {
            e.mod_tiefe = v;
            e.preset_name.clear();
        }
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (sp + theme::abstand::XS), y), vec2(sp, REGLER_H)), id.with("duck"), u, delay_param::DUCKING, "Duck", e.ducking, theme::amber(), false, false, None) {
            e.ducking = v;
            e.preset_name.clear();
        }
        y += REGLER_H + z_gap;
    }

    // Zeile 3 (unten): Nur Wet · Freeze · Diffusion/Smear (kompakt)
    let btn_h = theme::H_XS + 2.0;
    if y + btn_h <= deck.bottom() + 2.0 {
        let bw = (deck.width() - 2.0 * theme::abstand::XS) / 3.0;
        if bedien::schalter(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(bw, btn_h)), id.with("wet"), "Nur Wet", "Kill-Dry für Send-Bus", e.nur_wet).clicked() {
            e.nur_wet = !e.nur_wet;
        }
        if bedien::schalter(ui, Rect::from_min_size(pos2(deck.left() + bw + theme::abstand::XS, y), vec2(bw, btn_h)), id.with("frz"), "Freeze", "Echo-Loop einfrieren", e.freeze).clicked() {
            e.freeze = !e.freeze;
        }
        let smear_an = e.diffusion > 0.05;
        if bedien::schalter(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (bw + theme::abstand::XS), y), vec2(bw, btn_h)), id.with("smear"), "Smear", "Diffusion umschalten", smear_an).clicked() {
            e.diffusion = if smear_an { 0.0 } else { 0.45 };
        }
    }
}

// ---------------------------------------------------------------------------
// Großes Detail-Popout-Fenster (`900 × 520`)
// ---------------------------------------------------------------------------

/// Großes Detail-Popout-Fenster von OSYNTH Echo.
pub fn fenster(ui: &mut Ui, e: &mut DelayEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-delay-fenster", u.plugin_id));
    let ctx = ui.ctx().clone();
    let (wl, wr, tl_ms, tr_ms, duck_db, _aktiv) = live_werte(u, e, &ctx);
    let aussen = ui.max_rect();
    ui.painter().rect_filled(aussen, 0.0, theme::panel());
    let gesamt = aussen.shrink(theme::abstand::XL);
    if gesamt.width() < 520.0 || gesamt.height() < 340.0 {
        return;
    }
    let p = ui.painter().clone();
    let gap = theme::abstand::M;
    let akz = charakter_farbe(e.charakter);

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
    let rechts_dm = format!("{}  FB {:2.0}%", zeit_kurz_dm(e, tl_ms, tr_ms), e.feedback * 100.0);
    dotmatrix::leiste(&p, &ctx, dm_r, 1.5, &[(&preset_lbl, charakter_led(e.charakter))], &[(&rechts_dm, if e.feedback > 1.0 { LedFarbe::Rot } else { LedFarbe::Weiss })]);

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
    if bedien::schalter(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2((kopf_r.right() - rx).max(52.0), kopf_h)), id.with("init"), "Standard", "Auf Standard-Echo zurücksetzen", false).clicked() {
        *e = DelayEinstellung::default();
    }

    // --- 2. Charakter- & Stereo-Leiste
    let bar_y = kopf_r.bottom() + theme::abstand::S;
    let bar_h = FELD_H;
    let ch_w = (gesamt.width() * 0.50).clamp(320.0, 420.0);
    charakter_leiste(ui, Rect::from_min_size(pos2(gesamt.left(), bar_y), vec2(ch_w, bar_h)), id.with("f-char"), e);
    let st_x = gesamt.left() + ch_w + theme::abstand::M;
    let st_w = (gesamt.width() * 0.28).clamp(180.0, 240.0);
    if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(st_x, bar_y), vec2(st_w, bar_h)), id.with("f-stereo"), "Stereo-Modus", &DelayStereoModus::NAMEN, e.stereo_modus as usize) {
        e.stereo_modus = DelayStereoModus::aus_index(i);
        e.preset_name.clear();
    }
    let sw_x = st_x + st_w + theme::abstand::M;
    let sw_w = ((gesamt.right() - sw_x) - theme::abstand::XS) * 0.5;
    if bedien::schalter(ui, Rect::from_min_size(pos2(sw_x, bar_y), vec2(sw_w, bar_h)), id.with("f-wet"), "Nur Wet", "Kill-Dry für Send/Return", e.nur_wet).clicked() {
        e.nur_wet = !e.nur_wet;
    }
    if bedien::schalter(ui, Rect::from_min_size(pos2(sw_x + sw_w + theme::abstand::XS, bar_y), vec2(sw_w, bar_h)), id.with("f-frz"), "Freeze", "Echo-Loop einfrieren", e.freeze).clicked() {
        e.freeze = !e.freeze;
    }

    // --- 3. Großes OLED-Echo-Tap- & Decay-Display
    let deck_h = 194.0;
    let oled_r = Rect::from_min_max(
        pos2(gesamt.left(), bar_y + bar_h + gap),
        pos2(gesamt.right(), (gesamt.bottom() - deck_h - gap).max(bar_y + bar_h + 116.0)),
    );
    oled_echo_display(ui, oled_r, e, u, wl, wr, tl_ms, tr_ms, duck_db, true);

    // --- 4. Unteres Bedienfeld: 4 Sektionen (Zeit & Groove | Feedback & Filter | Mod & Spezial | Dynamik & Mix)
    let inhalt = Rect::from_min_max(pos2(gesamt.left(), oled_r.bottom() + gap), gesamt.max);
    let w_ges = inhalt.width();
    let w_s1 = (w_ges * 0.34).max(230.0);
    let w_s2 = (w_ges * 0.23).max(160.0);
    let w_s3 = (w_ges * 0.23).max(160.0);
    let sep = theme::abstand::M;

    let mut sx = inhalt.left();
    let row0_y = inhalt.top() + 18.0;
    let row1_y = row0_y + REGLER_H + theme::abstand::M;
    let row2_y = row1_y + REGLER_H + theme::abstand::M;

    // Sektion 1: ZEIT & GROOVE
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "ZEIT & GROOVE", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    let k3 = (w_s1 - 2.0 * theme::abstand::S) / 3.0;
    let rechts_unabhaengig = matches!(e.stereo_modus, DelayStereoModus::Dual | DelayStereoModus::MidSide);

    // Zeile 0: Sync/ms · Wechsel (Band/Sanft) · (Note L oder Zeit L)
    let btn2 = (w_s1 - theme::abstand::S) * 0.5;
    if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(sx, row0_y + 4.0), vec2(btn2, FELD_H)), id.with("f-sync"), "Zeitraster", &["Sync", "Frei ms"], usize::from(!e.sync)) {
        e.sync = i == 0;
    }
    if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(sx + btn2 + theme::abstand::S, row0_y + 4.0), vec2(btn2, FELD_H)), id.with("f-wech"), "Zeitwechsel", &DelayZeitWechsel::NAMEN, e.zeit_wechsel as usize) {
        e.zeit_wechsel = DelayZeitWechsel::aus_index(i);
    }

    // Zeile 1: Zeit/Note L · Zeit/Note R · Stereo-Spread
    if e.sync {
        if let Some(i) = bedien::auswahl(ui, Rect::from_min_size(pos2(sx, row1_y + 4.0), vec2(k3, FELD_H)), id.with("f-nl"), "Note L", &DelayNote::NAMEN, e.note_l as usize) {
            e.note_l = DelayNote::aus_index(i);
            e.preset_name.clear();
        }
        if rechts_unabhaengig {
            if let Some(i) = bedien::auswahl(ui, Rect::from_min_size(pos2(sx + k3 + theme::abstand::S, row1_y + 4.0), vec2(k3, FELD_H)), id.with("f-nr"), "Note R", &DelayNote::NAMEN, e.note_r as usize) {
                e.note_r = DelayNote::aus_index(i);
                e.preset_name.clear();
            }
        } else {
            let r_lbl = Rect::from_min_size(pos2(sx + k3 + theme::abstand::S, row1_y + 4.0), vec2(k3, FELD_H));
            p.rect_filled(r_lbl, theme::ecke_m(), theme::ctl_aus());
            p.text(r_lbl.center(), Align2::CENTER_CENTER, format!("= {}", e.note_l.name()), theme::schrift(theme::FS_KLEIN), theme::t_3());
        }
    } else {
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(k3, REGLER_H)), id.with("f-zl"), u, delay_param::ZEIT_L_MS, "Zeit L", e.zeit_l_ms, akz, false, false, None) {
            e.zeit_l_ms = v;
            e.preset_name.clear();
        }
        let r_ersatz = (!rechts_unabhaengig).then_some("Gelinkt");
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k3 + theme::abstand::S, row1_y), vec2(k3, REGLER_H)), id.with("f-zr"), u, delay_param::ZEIT_R_MS, "Zeit R", e.zeit_r_ms, akz, false, !rechts_unabhaengig, r_ersatz) {
            e.zeit_r_ms = v;
            e.preset_name.clear();
        }
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + 2.0 * (k3 + theme::abstand::S), row1_y), vec2(k3, REGLER_H)), id.with("f-spr"), u, delay_param::SPREAD_MS, "Spread", e.spread_ms, theme::knob_value(), true, false, None) {
        e.spread_ms = v;
        e.preset_name.clear();
    }

    // Zeile 2: Feel (Rush/Drag) · Shuffle · (leer/Info)
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row2_y), vec2(k3, REGLER_H)), id.with("f-feel"), u, delay_param::FEEL, "Feel", e.feel, theme::knob_value(), true, false, None) {
        e.feel = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k3 + theme::abstand::S, row2_y), vec2(k3, REGLER_H)), id.with("f-shuf"), u, delay_param::SHUFFLE, "Shuffle", e.shuffle, theme::knob_value(), true, false, None) {
        e.shuffle = v;
        e.preset_name.clear();
    }

    sx += w_s1 + sep;
    bedien::trenner(ui, sx, inhalt.top(), inhalt.bottom());
    sx += sep;

    // Sektion 2: FEEDBACK & FILTER
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "FEEDBACK & FILTER", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    let k2_2 = (w_s2 - theme::abstand::S) * 0.5;
    let fb_col = if e.feedback > 1.0 { theme::red() } else { akz };
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(k2_2, REGLER_H)), id.with("f-fb"), u, delay_param::FEEDBACK, "Feedback", e.feedback, fb_col, false, false, None) {
        e.feedback = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2_2 + theme::abstand::S, row0_y), vec2(k2_2, REGLER_H)), id.with("f-reso"), u, delay_param::FILTER_RESO, "Resonanz", e.filter_reso, theme::knob_value(), false, false, None) {
        e.filter_reso = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(k2_2, REGLER_H)), id.with("f-hp"), u, delay_param::HP_HZ, "Hochpass", e.hp_hz, theme::knob_value(), false, false, None) {
        e.hp_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2_2 + theme::abstand::S, row1_y), vec2(k2_2, REGLER_H)), id.with("f-lp"), u, delay_param::LP_HZ, "Tiefpass", e.lp_hz, theme::knob_value(), false, false, None) {
        e.lp_hz = v;
        e.preset_name.clear();
    }

    sx += w_s2 + sep;
    bedien::trenner(ui, sx, inhalt.top(), inhalt.bottom());
    sx += sep;

    // Sektion 3: MODULATION & SPEZIAL
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "MOD & SPEZIAL", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    let k2_3 = (w_s3 - theme::abstand::S) * 0.5;
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(k2_3, REGLER_H)), id.with("f-mt"), u, delay_param::MOD_TIEFE, "Mod Tiefe", e.mod_tiefe, theme::knob_value(), false, false, None) {
        e.mod_tiefe = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2_3 + theme::abstand::S, row0_y), vec2(k2_3, REGLER_H)), id.with("f-mr"), u, delay_param::MOD_RATE_HZ, "Mod Rate", e.mod_rate_hz, theme::knob_value(), false, false, None) {
        e.mod_rate_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(k2_3, REGLER_H)), id.with("f-diff"), u, delay_param::DIFFUSION, "Smear", e.diffusion, theme::knob_value(), false, false, None) {
        e.diffusion = v;
        e.preset_name.clear();
    }
    let ist_shift = e.charakter == DelayCharakter::FreqShift;
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2_3 + theme::abstand::S, row1_y), vec2(k2_3, REGLER_H)), id.with("f-shift"), u, delay_param::FREQ_SHIFT_HZ, "Shift Hz", e.freq_shift_hz, if ist_shift { theme::violett() } else { theme::t_3() }, true, !ist_shift, None) {
        e.freq_shift_hz = v;
        e.preset_name.clear();
    }

    sx += w_s3 + sep;
    bedien::trenner(ui, sx, inhalt.top(), inhalt.bottom());
    sx += sep;

    // Sektion 4: DYNAMIK & MIX
    let w_s4 = (inhalt.right() - sx).max(112.0);
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "DYNAMIK & MIX", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    let duck_label = if duck_db > 0.1 { Some(format!("−{} dB", theme::zahl(duck_db as f64, 1))) } else { None };
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(w_s4, REGLER_H)), id.with("f-duck"), u, delay_param::DUCKING, if u.sidechain_gewaehlt { "Duck (SC)" } else { "Ducking" }, e.ducking, theme::amber(), false, false, duck_label.as_deref()) {
        e.ducking = v;
        e.preset_name.clear();
    }
    let mix_ersatz = e.nur_wet.then_some("Nur Wet");
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(w_s4, REGLER_H)), id.with("f-mix"), u, delay_param::MIX, "Mix", e.mix, akz, false, e.nur_wet, mix_ersatz) {
        e.mix = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row2_y), vec2(w_s4, REGLER_H)), id.with("f-out"), u, delay_param::AUSGANG_DB, "Ausgang", e.ausgang_db, theme::knob_value(), true, false, None) {
        e.ausgang_db = v;
        e.preset_name.clear();
    }
}
