//! Oberfläche von OSYNTH Phaser (`OSY-139`) in der OSYNTH-A-Linie (`Nacht-Alu` & `Alu-Hell`,
//! 0-Hz-Idle) mit dezenter Vintage-Signatur für `Analog-FET`, `Opto-Warm` & `Barberpole ↑/↓`:
//!
//! * **5×7-Dot-Matrix-LED-Kopfzeile** (`4 STUFEN · 900HZ` bzw. `BARBERPOLE ↑`, Feedback).
//! * **Kategorisierter Zwei-Spalten-Preset-Browser** (`bedien::kategorie_preset_popup`) mit 24
//!   Werks-Presets in 6 Kategorien + `<`/`>`-Weiterschaltung.
//! * **Live-OLED-Allpass-Kerben-Spektrum**: berechnet und zeichnet exakt den analytischen
//!   Amplitudengang aller `2`/`4`/`6`/`8`/`12` Allpass-Stufen (1–6 scharfe Kerben) bzw. der 6
//!   endlos umlaufenden Barberpole-Kerben (L/R mit Stereo-Phasenversatz) + Live-Wet-Meter.
//! * **Matte Typ-1-A-Encoder** in Inline-Kurzfassung (`kurz`) und 3-Sektionen-Detail-Popout (`fenster`).
use super::bedien::{self, FELD_H, REGLER_H, ReglerDaten};
use super::{Umfeld, kurve};
use crate::dotmatrix::{self, LedFarbe};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_modell::ModNote;
use osynth_modell::phaser::{
    PHASER_WERKS_GRUPPEN, PHASER_WERKS_PRESETS, PhaserCharakter, PhaserEinstellung, PhaserModus,
    phaser_param, phaser_werks_preset,
};
use std::f32::consts::PI;
use std::sync::atomic::Ordering;

/// Grundgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const GRUNDGROESSE: egui::Vec2 = vec2(860.0, 480.0);
/// Mindestgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const MINDESTGROESSE: egui::Vec2 = vec2(720.0, 420.0);
/// Breite im Geräte-Rack (`D`).
pub const KURZ_BREITE: f32 = 580.0;

fn akzent_farbe(e: &PhaserEinstellung) -> Color32 {
    if e.modus.ist_barberpole() {
        return theme::violett();
    }
    match e.charakter {
        PhaserCharakter::Sauber => theme::eis(),
        PhaserCharakter::AnalogFet => theme::akzent(),
        PhaserCharakter::OptoWarm => theme::amber(),
    }
}

fn led_farbe(e: &PhaserEinstellung) -> LedFarbe {
    match e.charakter {
        PhaserCharakter::Sauber => LedFarbe::Weiss,
        PhaserCharakter::AnalogFet | PhaserCharakter::OptoWarm => LedFarbe::Orange,
    }
}

fn rate_dm(e: &PhaserEinstellung) -> String {
    if e.sync {
        e.rate_note.kurz().to_uppercase()
    } else if e.rate_hz >= 1.0 {
        format!("{:.1}HZ", e.rate_hz)
    } else {
        format!("{:.2}HZ", e.rate_hz)
    }
}

fn live_werte(u: &Umfeld, e: &PhaserEinstellung, ctx: &egui::Context) -> (f32, f32, f32, f32, f32, f32, bool) {
    let Some(g) = u.geteilt else {
        let ph_off = (e.stereo_phase_grad / 360.0) as f32;
        if e.modus.ist_barberpole() {
            return (0.0, 0.0, 0.15, (0.15 + ph_off).rem_euclid(1.0), e.frequenz_hz as f32, e.frequenz_hz as f32, false);
        }
        let f_l = e.frequenz_hz as f32;
        let f_r = (e.frequenz_hz * 2.0f64.powf((e.stereo_phase_grad / 180.0) * e.tiefe * 0.85)).clamp(60.0, 12_000.0) as f32;
        return (0.0, 0.0, 0.0, ph_off, f_l, f_r, false);
    };
    let aktiv = !u.umgangen && g.anzeige.phaser.aktiv.load(Ordering::Relaxed);
    let wl = g.anzeige.phaser.wet_spitze[0].tauschen(0.0);
    let wr = g.anzeige.phaser.wet_spitze[1].tauschen(0.0);
    let ll = g.anzeige.phaser.lfo_pos[0].lesen();
    let lr = g.anzeige.phaser.lfo_pos[1].lesen();
    let fl = g.anzeige.phaser.mitte_hz[0].lesen().clamp(35.0, 18_000.0);
    let fr = g.anzeige.phaser.mitte_hz[1].lesen().clamp(35.0, 18_000.0);
    if aktiv {
        ctx.request_repaint();
    }
    (wl, wr, ll, lr, fl, fr, aktiv)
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
    let b = phaser_param::bereich(param_id)?;
    let hilfe = phaser_param::name(param_id).unwrap_or(kurz);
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

fn preset_kurz_anzeige(e: &PhaserEinstellung) -> String {
    if e.preset_name.is_empty() {
        "Eigenes Preset".to_string()
    } else {
        PHASER_WERKS_PRESETS
            .iter()
            .find(|p| p.name == e.preset_name)
            .map(|p| p.kurz.to_string())
            .unwrap_or_else(|| e.preset_name.clone())
    }
}

fn preset_weiterschalten(e: &mut PhaserEinstellung, schritt: i32) {
    let n = PHASER_WERKS_PRESETS.len() as i32;
    let idx = PHASER_WERKS_PRESETS.iter().position(|p| p.name == e.preset_name).map(|i| i as i32).unwrap_or(0);
    let neu_idx = (idx + schritt).rem_euclid(n) as usize;
    if let Some(neu) = phaser_werks_preset(PHASER_WERKS_PRESETS[neu_idx].name) {
        *e = neu;
    }
}

fn werks_preset_menue(ui: &mut Ui, rect: Rect, id: Id, e: &mut PhaserEinstellung) {
    let resp = ui.interact(rect, id, Sense::click());
    let anzeige = preset_kurz_anzeige(e);
    let label = format!("Phaser Preset: {anzeige}");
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
    let eintraege: Vec<bedien::PresetEintrag<'static>> = PHASER_WERKS_PRESETS
        .iter()
        .map(|p| bedien::PresetEintrag { name: p.name, gruppe: p.gruppe, kurz: p.kurz })
        .collect();
    let titel = format!("Phaser Presets ({})", PHASER_WERKS_PRESETS.len());
    if let Some(name) = bedien::kategorie_preset_popup(&resp, id, &titel, &PHASER_WERKS_GRUPPEN, &eintraege, &aktiv_name)
        && let Some(neu) = phaser_werks_preset(name)
    {
        *e = neu;
    }
}

/// Taktile 7-Stufen-Leiste (`2 | 4 | 6 | 8 | 12 | BP ↑ | BP ↓`).
fn modus_leiste(ui: &mut Ui, rect: Rect, id: Id, e: &mut PhaserEinstellung) {
    let n = PhaserModus::ALLE.len();
    let gap = theme::abstand::XXS;
    let b = (rect.width() - gap * (n as f32 - 1.0)) / n as f32;
    let ppp = ui.pixels_per_point();
    for (idx, m) in PhaserModus::ALLE.into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.left() + idx as f32 * (b + gap), rect.top()), vec2(b, rect.height()));
        let aktiv = e.modus == m;
        let resp = ui.interact(r, id.with(("m", idx)), Sense::click());
        let label = format!("Stufen: {}", m.name());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, aktiv, &label));
        let p = ui.painter();
        let farbe = if m.ist_barberpole() { theme::violett() } else { akzent_farbe(e) };
        let bg = if aktiv { theme::ctl_hi() } else if resp.hovered() { theme::ctl_hover() } else { theme::ctl() };
        p.rect_filled(r, theme::ecke_m(), bg);
        if aktiv {
            let streifen = Rect::from_min_max(pos2(r.left() + 2.0, r.bottom() - 2.5), pos2(r.right() - 2.0, r.bottom()));
            p.rect_filled(streifen, theme::ecke_s(), farbe);
            p.rect_stroke(r, theme::ecke_m(), theme::strich(ppp, theme::deckend(farbe, 0.72)), StrokeKind::Inside);
        } else {
            p.rect_stroke(r, theme::ecke_m(), theme::strich(ppp, theme::hair()), StrokeKind::Inside);
        }
        widgets::text_gekuerzt(
            p,
            r.shrink2(vec2(2.0, 0.0)),
            Align2::CENTER_CENTER,
            m.kurz(),
            if aktiv { theme::schrift_semibold(theme::FS_KLEIN) } else { theme::schrift(theme::FS_KLEIN) },
            if aktiv { theme::t_hi() } else if resp.hovered() { theme::t() } else { theme::t_2() },
        );
        if resp.clicked() {
            e.modus = m;
            e.preset_name.clear();
        }
    }
}

fn analog_signatur_kante(p: &egui::Painter, aussen: Rect, e: &PhaserEinstellung) {
    if e.charakter == PhaserCharakter::Sauber && !e.modus.ist_barberpole() {
        return;
    }
    let farbe = akzent_farbe(e);
    p.rect_filled(Rect::from_min_size(aussen.min, vec2(aussen.width(), 2.5)), 0.0, theme::deckend(farbe, 0.85));
    let zart = Rect::from_min_size(pos2(aussen.left(), aussen.top() + 2.5), vec2(aussen.width(), 14.0));
    p.rect_filled(zart, 0.0, theme::deckend(farbe, 0.055));
}

/// Analytischer Phaser-Amplitudengang in dB (exakt passend zur 1.-Ordnung-Kaskade bzw. 6-Stufen-Barberpole-Kette).
fn phaser_db(hz: f32, e: &PhaserEinstellung, mitte_hz: f32, barber_ph: f32) -> f32 {
    const SR: f32 = 48_000.0;
    let m = (e.mix as f32).clamp(0.0, 1.0);
    let dry_g = (1.0 - m).sqrt();
    let wet_g = m.sqrt();
    let fb = (e.feedback as f32).clamp(-0.90, 0.90);

    // Komplexe Übertragungsfunktion H_ap(e^{jω}) der Allpass-Kaskade
    let (mut hr, mut hi) = (1.0f32, 0.0f32);
    let omega = PI * hz / SR;
    let tan_w = omega.tan();

    if e.modus.ist_barberpole() {
        let f_min = 18.0f32;
        let f_max = SR * 0.44;
        let span_log = (f_max / f_min).ln();
        let z_shift = ((e.frequenz_hz as f32 / 900.0).ln() / span_log).clamp(-0.35, 0.35);
        let q = (0.72 + e.spreizung as f32 * 2.4).clamp(0.45, 4.5);
        let k_q = 1.0 / q;
        let t = (e.tiefe as f32).clamp(0.0, 1.0);
        const RAND: f32 = 0.08;
        for i in 0..6 {
            let u = (barber_ph + i as f32 / 6.0 + z_shift).rem_euclid(1.0);
            let f_k = (f_min * (u * span_log).exp()).clamp(f_min, f_max);
            let g = (PI * f_k / SR).tan();
            // Allpass 2. Ordnung: H(jΩ) = ((g² - Ω²) - j k g Ω) / ((g² - Ω²) + j k g Ω)
            let re = g * g - tan_w * tan_w;
            let im = k_q * g * tan_w;
            let den = (re * re + im * im).max(1e-12);
            let apr = (re * re - im * im) / den;
            let api = (-2.0 * re * im) / den;
            let w_rand = if u < RAND {
                0.5 * (1.0 - (PI * u / RAND).cos())
            } else if u > 1.0 - RAND {
                0.5 * (1.0 - (PI * (1.0 - u) / RAND).cos())
            } else {
                1.0
            };
            let b = w_rand * (0.25 + 0.75 * t);
            let sr_k = 1.0 + (apr - 1.0) * b;
            let si_k = api * b;
            let nr = hr * sr_k - hi * si_k;
            let ni = hr * si_k + hi * sr_k;
            hr = nr;
            hi = ni;
        }
    } else {
        let anzahl = e.modus.stufen().unwrap_or(4);
        let spanne_okt = e.spreizung as f32 * 2.4;
        let mut ges_phase = 0.0f32;
        for k in 0..anzahl {
            let rel = if anzahl > 1 { k as f32 / (anzahl - 1) as f32 - 0.5 } else { 0.0 };
            let fk = (mitte_hz * 2.0f32.powf(rel * spanne_okt)).clamp(30.0, SR * 0.42);
            let t_k = (PI * fk / SR).tan();
            // Phase von Allpass 1. Ordnung: -2 * atan(tan(ω/2) / tan(ω_k/2))
            ges_phase -= 2.0 * (tan_w / t_k).atan();
        }
        (hi, hr) = ges_phase.sin_cos();
    }

    // Mit Feedback: H_fb = H_ap / (1 - fb * H_ap)
    let dr = 1.0 - fb * hr;
    let di = -fb * hi;
    let den = (dr * dr + di * di).max(1e-6);
    let fr = (hr * dr + hi * di) / den;
    let fi = (hi * dr - hr * di) / den;

    let yr = dry_g + wet_g * fr;
    let yi = wet_g * fi;
    let mag = (yr * yr + yi * yi).sqrt().max(1e-4);
    (20.0 * mag.log10()).clamp(-26.0, 14.0)
}

/// Live-OLED-Display für OSYNTH Phaser: exakte Kerbenkurve (1–6 Kerben bzw. 6 Barberpole-Kerben) + Wet-Meter.
#[allow(clippy::too_many_arguments)]
fn oled_phaser_display(
    ui: &mut Ui,
    rect: Rect,
    e: &PhaserEinstellung,
    u: &Umfeld,
    wl: f32,
    wr: f32,
    lfo_l: f32,
    lfo_r: f32,
    fl_hz: f32,
    fr_hz: f32,
    gross: bool,
) {
    let ppp = ui.pixels_per_point();
    let rect = kurve::auf_pixel(rect, ppp);
    let p_out = ui.painter().clone();
    p_out.rect_filled(rect, theme::ecke_m(), theme::oled());
    let p = kurve::beschnitten(ui, rect);

    let meter_b = if gross { 30.0 } else { 20.0 };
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

    // 1. Log-Frequenzraster (40 Hz … 18 kHz)
    let f_min = 40.0f32;
    let f_max = 18_000.0f32;
    let log_min = f_min.ln();
    let log_span = (f_max / f_min).ln();
    let x_hz = |hz: f32| feld.left() + ((hz.clamp(f_min, f_max).ln() - log_min) / log_span) * feld.width();
    let y_db = |db: f32| feld.bottom() - ((db + 26.0) / 40.0).clamp(0.0, 1.0) * feld.height();

    for &(hz, lbl) in &[(100.0, "100"), (300.0, "300"), (1000.0, "1k"), (3000.0, "3k"), (10_000.0, "10k")] {
        let x = x_hz(hz);
        widgets::linie_v(&p, x, feld.top(), feld.bottom(), theme::kurve_raster());
        if gross {
            p.text(pos2(x, rect.bottom() - 2.0), Align2::CENTER_BOTTOM, lbl, theme::schrift(theme::FS_MIKRO), theme::OLED_DIM);
        }
    }
    let y0 = y_db(0.0);
    widgets::linie_h(&p, feld.left(), feld.right(), y0, theme::kurve_raster_null());

    // Mittenfrequenz-Ankerlinie
    let xm = x_hz(e.frequenz_hz as f32);
    widgets::linie_v(&p, xm, feld.top(), feld.bottom(), theme::deckend(akz, 0.25 * dimm));

    // 2. Exakte Allpass-Kerbenkurven L und R
    let segs = if gross { 148 } else { 80 };
    let zeichne_kurve = |mitte_hz: f32, barber_ph: f32, farbe: Color32, dicke: f32| {
        let mut pts: Vec<Pos2> = Vec::with_capacity(segs + 1);
        for s in 0..=segs {
            let t = s as f32 / segs as f32;
            let hz = f_min * (t * log_span).exp();
            let db = phaser_db(hz, e, mitte_hz, barber_ph);
            pts.push(pos2(feld.left() + t * feld.width(), y_db(db)));
        }
        p.add(Shape::line(pts, Stroke::new(dicke, theme::deckend(farbe, 0.92 * dimm))));
    };
    if e.stereo_phase_grad > 2.0 {
        zeichne_kurve(fr_hz, lfo_r, theme::eis(), if gross { 1.4 } else { 1.1 });
    }
    zeichne_kurve(fl_hz, lfo_l, akz, if gross { 2.2 } else { 1.7 });

    // 3. Kopf-Telemetrie (im kompakten Inline-OLED kurz & überlappungsfrei)
    let kopf_l = if gross {
        match e.modus {
            PhaserModus::BarberpoleAuf => format!("BARBERPOLE »»» · {}", e.charakter.name().to_uppercase()),
            PhaserModus::BarberpoleAb => format!("BARBERPOLE ««« · {}", e.charakter.name().to_uppercase()),
            m => format!("{} ({} KERB.) · {}", m.name().to_uppercase(), m.stufen().unwrap_or(4) / 2, e.charakter.name().to_uppercase()),
        }
    } else {
        match e.modus {
            PhaserModus::BarberpoleAuf => format!("BP ↑ · {}", e.charakter.kurz().to_uppercase()),
            PhaserModus::BarberpoleAb => format!("BP ↓ · {}", e.charakter.kurz().to_uppercase()),
            m => format!("{} ST · {}", m.kurz(), e.charakter.kurz().to_uppercase()),
        }
    };
    p.text(pos2(feld.left(), rect.top() + if gross { 5.0 } else { 3.0 }), Align2::LEFT_TOP, kopf_l, theme::schrift_semibold(theme::FS_MIKRO), theme::OLED_TEXT);

    let kopf_r = if gross {
        format!("ZENTRUM {:.0}Hz · FB {:+.0}%", e.frequenz_hz, e.feedback * 100.0)
    } else {
        format!("{:.0} Hz", e.frequenz_hz)
    };
    p.text(pos2(feld.right(), rect.top() + if gross { 5.0 } else { 3.0 }), Align2::RIGHT_TOP, kopf_r, theme::schrift_semibold(theme::FS_MIKRO), theme::OLED_DIM);

    // 4. Wet L/R-Meter rechts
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

pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut PhaserEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-phaser-kurz", u.plugin_id));
    let ctx = ui.ctx().clone();
    let (wl, wr, lfo_l, lfo_r, fl_hz, fr_hz, _aktiv) = live_werte(u, e, &ctx);
    let p = ui.painter().clone();
    let gap = theme::abstand::S;
    if rect.width() < 220.0 || rect.height() < 70.0 {
        return;
    }
    analog_signatur_kante(&p, rect, e);
    let kompakt = rect.height() < 148.0;
    let akz = akzent_farbe(e);

    let hat_kante = e.charakter != PhaserCharakter::Sauber || e.modus.ist_barberpole();
    let kopf_h = if kompakt { theme::H_S } else { theme::H_M };
    let kopf_r = Rect::from_min_size(pos2(rect.left(), rect.top() + if hat_kante { 3.0 } else { 0.0 }), vec2(rect.width(), kopf_h));
    let body_top;
    if kompakt {
        let preset_b = 130.0f32.min(rect.width() * 0.23);
        let mod_b = 224.0f32.min(rect.width() * 0.40);
        let dm_b = (kopf_r.width() - preset_b - mod_b - 2.0 * theme::abstand::XS).max(100.0);
        let dm_r = Rect::from_min_size(kopf_r.min, vec2(dm_b, kopf_h));
        let m_dm = match e.modus {
            PhaserModus::BarberpoleAuf => "BP AUF",
            PhaserModus::BarberpoleAb => "BP AB",
            m => m.kurz(),
        };
        let dm_l = format!("{m_dm} - {}", rate_dm(e));
        let dm_r_txt = format!("FB {:+.0}%", e.feedback * 100.0);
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
        let dm_l = format!("{} · {}", e.modus.name().to_uppercase(), rate_dm(e));
        let dm_r_txt = format!("FB {:+.0}%", e.feedback * 100.0);
        dotmatrix::leiste(&p, &ctx, dm_r, 1.6, &[(&dm_l, led_farbe(e))], &[(&dm_r_txt, LedFarbe::Weiss)]);
        let pr = Rect::from_min_size(pos2(dm_r.right() + gap, kopf_r.top()), vec2(preset_b, kopf_h));
        werks_preset_menue(ui, pr, id.with("preset"), e);
        let sr = Rect::from_min_size(pos2(pr.right() + theme::abstand::XS, kopf_r.top()), vec2((kopf_r.right() - pr.right() - theme::abstand::XS).max(40.0), kopf_h));
        if bedien::schalter(ui, sr, id.with("sync"), if e.sync { "Sync" } else { "Hz" }, "Tempo-Sync umschalten", e.sync).clicked() {
            e.sync = !e.sync;
        }

        // Modus- & Charakter-Streifen
        let bar_y = kopf_r.bottom() + theme::abstand::XS;
        let bar_h = theme::H_S;
        let ch_b = 148.0f32.min(rect.width() * 0.27);
        let mr = Rect::from_min_size(pos2(rect.left(), bar_y), vec2((rect.width() - ch_b - gap).max(180.0), bar_h));
        modus_leiste(ui, mr, id.with("modus"), e);
        let cr = Rect::from_min_max(pos2(mr.right() + gap, bar_y), pos2(rect.right(), bar_y + bar_h));
        if let Some(i) = bedien::umschalter(ui, cr, id.with("char"), "Charakter", &PhaserCharakter::KURZ, e.charakter as usize) {
            e.charakter = PhaserCharakter::aus_index(i);
            e.preset_name.clear();
        }
        body_top = mr.bottom() + gap;
    }

    let body = Rect::from_min_max(pos2(rect.left(), body_top), rect.max);
    let deck_b = 296.0f32.min(body.width() * 0.52);
    let oled_r = Rect::from_min_max(body.min, pos2(body.right() - deck_b - gap, body.bottom()));
    oled_phaser_display(ui, oled_r, e, u, wl, wr, lfo_l, lfo_r, fl_hz, fr_hz, false);

    let deck = Rect::from_min_max(pos2(oled_r.right() + gap, body.top()), body.max);
    let sp = (deck.width() - 2.0 * theme::abstand::XS) / 3.0;
    let z_gap = if kompakt { theme::abstand::XS } else { theme::abstand::S };
    let einreihig = deck.height() < 2.0 * REGLER_H + z_gap;
    let mut y = deck.top();

    // Zeile 1: Frequenz · Rate/Note · Feedback (bipolar)
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(sp, REGLER_H)), id.with("freq"), u, phaser_param::FREQUENZ_HZ, "Frequenz", e.frequenz_hz, akz, false, false) {
        e.frequenz_hz = v;
        e.preset_name.clear();
    }
    if e.sync {
        let nr = Rect::from_min_size(pos2(deck.left() + sp + theme::abstand::XS, y + 5.0), vec2(sp, FELD_H));
        if let Some(i) = bedien::auswahl(ui, nr, id.with("note"), "Note", &ModNote::NAMEN, e.rate_note as usize) {
            e.rate_note = ModNote::aus_index(i);
            e.preset_name.clear();
        }
    } else if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + sp + theme::abstand::XS, y), vec2(sp, REGLER_H)), id.with("rate"), u, phaser_param::RATE_HZ, "Rate", e.rate_hz, akz, false, false) {
        e.rate_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (sp + theme::abstand::XS), y), vec2(sp, REGLER_H)), id.with("fb"), u, phaser_param::FEEDBACK, "Feedback", e.feedback, akz, true, false) {
        e.feedback = v;
        e.preset_name.clear();
    }
    y += REGLER_H + z_gap;

    if einreihig {
        let btn_h = theme::H_XS + 2.0;
        if y + btn_h <= deck.bottom() + 2.0 {
            let cw = (deck.width() * 0.65).max(120.0);
            if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(cw, btn_h)), id.with("char-k"), "Charakter", &PhaserCharakter::KURZ, e.charakter as usize) {
                e.charakter = PhaserCharakter::aus_index(i);
                e.preset_name.clear();
            }
            let sx = deck.left() + cw + theme::abstand::XS;
            if bedien::schalter(ui, Rect::from_min_size(pos2(sx, y), vec2((deck.right() - sx).max(38.0), btn_h)), id.with("sync-k"), if e.sync { "Sync" } else { "Hz" }, "Tempo-Sync", e.sync).clicked() {
                e.sync = !e.sync;
            }
        }
        return;
    }

    // Zeile 2: Tiefe · Spreizung · Mix
    if y + REGLER_H <= deck.bottom() + 4.0 {
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(sp, REGLER_H)), id.with("tiefe"), u, phaser_param::TIEFE, "Tiefe", e.tiefe, theme::knob_value(), false, false) {
            e.tiefe = v;
            e.preset_name.clear();
        }
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + sp + theme::abstand::XS, y), vec2(sp, REGLER_H)), id.with("spr"), u, phaser_param::SPREIZUNG, "Spread", e.spreizung, theme::knob_value(), false, false) {
            e.spreizung = v;
            e.preset_name.clear();
        }
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (sp + theme::abstand::XS), y), vec2(sp, REGLER_H)), id.with("mix"), u, phaser_param::MIX, "Mix", e.mix, akz, false, false) {
            e.mix = v;
            e.preset_name.clear();
        }
    }
}

// ---------------------------------------------------------------------------
// Großes Detail-Popout-Fenster (`860 × 480`)
// ---------------------------------------------------------------------------

pub fn fenster(ui: &mut Ui, e: &mut PhaserEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-phaser-fenster", u.plugin_id));
    let ctx = ui.ctx().clone();
    let (wl, wr, lfo_l, lfo_r, fl_hz, fr_hz, _aktiv) = live_werte(u, e, &ctx);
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

    let preset_lbl = preset_kurz_anzeige(e).replace('↑', "AUF").replace('↓', "AB").to_uppercase();
    let m_dm = match e.modus {
        PhaserModus::BarberpoleAuf => "BP AUF",
        PhaserModus::BarberpoleAb => "BP AB",
        m => m.kurz(),
    };
    let rechts_dm = format!("{m_dm}  FB {:+.0}%", e.feedback * 100.0);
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
    if bedien::schalter(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2((kopf_r.right() - rx).max(52.0), kopf_h)), id.with("init"), "Standard", "Auf Standard-Phaser zurücksetzen", false).clicked() {
        *e = PhaserEinstellung::default();
    }

    // 2. Stufen/Barberpole-, Charakter- & Sync-Leiste
    let bar_y = kopf_r.bottom() + theme::abstand::S;
    let bar_h = FELD_H;
    let mod_w = (gesamt.width() * 0.48).clamp(290.0, 410.0);
    modus_leiste(ui, Rect::from_min_size(pos2(gesamt.left(), bar_y), vec2(mod_w, bar_h)), id.with("f-modus"), e);
    let ch_x = gesamt.left() + mod_w + theme::abstand::M;
    let ch_w = (gesamt.width() * 0.32).clamp(180.0, 260.0);
    if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(ch_x, bar_y), vec2(ch_w, bar_h)), id.with("f-char"), "Charakter", &PhaserCharakter::NAMEN, e.charakter as usize) {
        e.charakter = PhaserCharakter::aus_index(i);
        e.preset_name.clear();
    }
    let sync_x = ch_x + ch_w + theme::abstand::M;
    if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(sync_x, bar_y), vec2((gesamt.right() - sync_x).max(88.0), bar_h)), id.with("f-sync"), "Modulationstakt", &["Frei Hz", "Sync"], usize::from(e.sync)) {
        e.sync = i == 1;
    }

    // 3. Großes Live-OLED-Allpass-Kerben-Spektrum
    let deck_h = 136.0;
    let oled_r = Rect::from_min_max(
        pos2(gesamt.left(), bar_y + bar_h + gap),
        pos2(gesamt.right(), (gesamt.bottom() - deck_h - gap).max(bar_y + bar_h + 110.0)),
    );
    oled_phaser_display(ui, oled_r, e, u, wl, wr, lfo_l, lfo_r, fl_hz, fr_hz, true);

    // 4. Unteres 3-Sektionen-Deck: ALLPASS & KERBEN | MODULATION | AUSGANG
    let inhalt = Rect::from_min_max(pos2(gesamt.left(), oled_r.bottom() + gap), gesamt.max);
    let sep = theme::abstand::M;
    let w_ges = inhalt.width() - 4.0 * sep;
    let w_s1 = w_ges * 0.37;
    let w_s2 = w_ges * 0.38;
    let w_s3 = w_ges - w_s1 - w_s2;

    let mut sx = inhalt.left();
    let row0_y = inhalt.top() + 20.0;
    let row1_y = row0_y + REGLER_H + theme::abstand::M;

    // Sektion 1: ALLPASS & KERBEN (Frequenz, Spreizung, Feedback bipolar)
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "ALLPASS & KERBEN", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    let k2 = (w_s1 - theme::abstand::S) * 0.5;
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(k2, REGLER_H)), id.with("f-freq"), u, phaser_param::FREQUENZ_HZ, "Frequenz", e.frequenz_hz, akz, false, false) {
        e.frequenz_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2 + theme::abstand::S, row0_y), vec2(k2, REGLER_H)), id.with("f-spr"), u, phaser_param::SPREIZUNG, "Spreizung", e.spreizung, theme::knob_value(), false, false) {
        e.spreizung = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(k2, REGLER_H)), id.with("f-fb"), u, phaser_param::FEEDBACK, "Feedback", e.feedback, akz, true, false) {
        e.feedback = v;
        e.preset_name.clear();
    }

    sx += w_s1 + sep;
    bedien::trenner(ui, sx, inhalt.top(), inhalt.bottom());
    sx += sep;

    // Sektion 2: MODULATION (Rate/Note, Tiefe, Stereo-Phase)
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "MODULATION", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    let k2_2 = (w_s2 - theme::abstand::S) * 0.5;
    if e.sync {
        if let Some(i) = bedien::auswahl(ui, Rect::from_min_size(pos2(sx, row0_y + 4.0), vec2(k2_2, FELD_H)), id.with("f-note"), "Notenwert", &ModNote::NAMEN, e.rate_note as usize) {
            e.rate_note = ModNote::aus_index(i);
            e.preset_name.clear();
        }
    } else if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(k2_2, REGLER_H)), id.with("f-rate"), u, phaser_param::RATE_HZ, "Rate", e.rate_hz, akz, false, false) {
        e.rate_hz = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k2_2 + theme::abstand::S, row0_y), vec2(k2_2, REGLER_H)), id.with("f-tiefe"), u, phaser_param::TIEFE, "Tiefe", e.tiefe, akz, false, false) {
        e.tiefe = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(k2_2, REGLER_H)), id.with("f-phase"), u, phaser_param::STEREO_PHASE, "Stereo-Phase", e.stereo_phase_grad, theme::eis(), false, false) {
        e.stereo_phase_grad = v;
        e.preset_name.clear();
    }

    sx += w_s2 + sep;
    bedien::trenner(ui, sx, inhalt.top(), inhalt.bottom());
    sx += sep;

    // Sektion 3: AUSGANG (Mix, Ausgang)
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "AUSGANG", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(w_s3, REGLER_H)), id.with("f-mix"), u, phaser_param::MIX, "Mix", e.mix, akz, false, false) {
        e.mix = v;
        e.preset_name.clear();
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(w_s3, REGLER_H)), id.with("f-aus"), u, phaser_param::AUSGANG_DB, "Ausgang", e.ausgang_db, theme::knob_value(), true, false) {
        e.ausgang_db = v;
        e.preset_name.clear();
    }
}
