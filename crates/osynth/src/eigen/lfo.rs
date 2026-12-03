//! Oberfläche von OSYNTH L-Faux (OSY-112) in der digitalen OSYNTH-A-Linie
//! (`Nacht-Alu` & `Alu-Hell`, 100 % Designsystem-konform, 0-Hz-Idle).
//!
//! * **Kurzfassung (`kurz`)** im Geräte-Rack (`D`): 5×7-Dot-Matrix-Kopf, kategorisiertes
//!   Werks-Preset-Menü (36 Presets in 5 Kategorien), interaktiver OLED-Kurveneditor mit
//!   Live-Playhead, Segment-Krümmungsgriffen und matten Typ-1-A-Encodern.
//! * **Detail-Popout-Fenster (`fenster`)**: großer Präzisions-Kurveneditor mit Raster- und
//!   Form-Werkzeugen sowie vollständig getrennten Sektionen für Timing, Lautstärke/Gate,
//!   64-Bit-TPT-SVF-Filter (LP/HP/BP) und Stereo-Pan.
use super::bedien::{self, FELD_H, REGLER_H, ReglerDaten};
use super::{Umfeld, kurve};
use crate::dotmatrix::{self, LedFarbe};
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_modell::lfo::{
    LFO_MAX_PUNKTE, LFO_WERKS_GRUPPEN, LFO_WERKS_PRESETS, LfoEinstellung, LfoFilterTyp, LfoPunkt, LfoRate, LfoTriggerModus,
    lfo_krumm_aus_mitte, lfo_kurve_bereinigen, lfo_kurve_wert_geklemmt, lfo_param, lfo_preset_kanonisch, lfo_segment_faktor, lfo_werks_preset,
};
use std::sync::atomic::Ordering;

/// Grundgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const GRUNDGROESSE: egui::Vec2 = vec2(880.0, 500.0);
/// Mindestgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const MINDESTGROESSE: egui::Vec2 = vec2(740.0, 420.0);
/// Breite im Geräte-Rack (`D`).
pub const KURZ_BREITE: f32 = 660.0;

const RASTER_STUFEN: [u8; 6] = [0, 4, 8, 12, 16, 32];
const RASTER_NAMEN: [&str; 6] = ["Aus", "4", "8", "12", "16", "32"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ZiehArt {
    Punkt(usize),
    Krumm(usize),
}

#[derive(Clone, Copy, Debug, Default)]
struct EditorZustand {
    zieh: Option<ZiehArt>,
    gewaehlt: Option<usize>,
}

fn zustand_laden(ctx: &egui::Context, id: Id) -> EditorZustand {
    ctx.data(|d| d.get_temp::<EditorZustand>(id)).unwrap_or_default()
}

fn zustand_speichern(ctx: &egui::Context, id: Id, z: EditorZustand) {
    ctx.data_mut(|d| d.insert_temp(id, z));
}

fn raster_index(schritte: u8) -> usize {
    RASTER_STUFEN.iter().position(|&v| v == schritte).unwrap_or(4)
}

fn einrasten_x(x: f64, schritte: u8, frei: bool) -> f64 {
    let x = x.clamp(0.0, 1.0);
    if frei || schritte == 0 {
        x
    } else {
        let s = schritte as f64;
        (x * s).round() / s
    }
}

fn einrasten_y(y: f64, schritte: u8, frei: bool) -> f64 {
    let y = y.clamp(0.0, 1.0);
    if frei || schritte == 0 {
        y
    } else {
        // Vertikal feines 1/8-Raster für saubere Gate-Stufen
        let s = 8.0;
        (y * s).round() / s
    }
}

/// Nach 5 Kategorien gegliedertes Werks-Preset-Untermenü (Trance Gates, Sidechain & Ducking,
/// Filter-Bewegung, Auto-Pan & Stereo, Rhythmik & Swells).
fn werks_preset_menue(ui: &mut Ui, rect: Rect, id: Id, e: &mut LfoEinstellung) {
    let resp = ui.interact(rect, id, Sense::click());
    let kanonisch = lfo_preset_kanonisch(&e.preset_name);
    let anzeige = if e.preset_name.is_empty() {
        "Eigene Kurve".to_string()
    } else {
        LFO_WERKS_PRESETS
            .iter()
            .find(|p| p.name == kanonisch)
            .map(|p| p.kurz.to_string())
            .unwrap_or_else(|| e.preset_name.clone())
    };
    let label = format!("L-Faux Preset: {anzeige}");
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
    let aktiv_name = kanonisch.to_string();
    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(248.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(236.0);
        malen::menue_titel(ui, &format!("L-Faux Presets ({})", LFO_WERKS_PRESETS.len()));
        for &gruppe in LFO_WERKS_GRUPPEN {
            let anzahl = LFO_WERKS_PRESETS.iter().filter(|p| p.gruppe == gruppe).count();
            let aktiv_in_gruppe = LFO_WERKS_PRESETS.iter().any(|p| p.gruppe == gruppe && p.name == aktiv_name);
            let titel = egui::RichText::new(format!("{gruppe} ({anzahl})"))
                .font(theme::schrift_medium(theme::FS_TEXT))
                .color(if aktiv_in_gruppe { theme::akzent() } else { theme::t() });
            ui.menu_button(titel, |ui| {
                malen::menue_buendig(ui);
                ui.set_min_width(220.0);
                malen::menue_titel(ui, gruppe);
                egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                    for info in LFO_WERKS_PRESETS.iter().filter(|p| p.gruppe == gruppe) {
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
        && let Some(neu) = lfo_werks_preset(name)
    {
        *e = neu;
    }
}

fn preset_weiterschalten(e: &mut LfoEinstellung, schritt: i32) {
    let n = LFO_WERKS_PRESETS.len() as i32;
    if n <= 0 {
        return;
    }
    let kanonisch = lfo_preset_kanonisch(&e.preset_name);
    let idx = LFO_WERKS_PRESETS.iter().position(|p| p.name == kanonisch).map(|i| i as i32).unwrap_or(0);
    let neu_idx = (idx + schritt).rem_euclid(n) as usize;
    if let Some(neu) = lfo_werks_preset(LFO_WERKS_PRESETS[neu_idx].name) {
        *e = neu;
    }
}

/// Tiefschwarzer OLED-Kurveneditor mit Raster, verschiebbaren Punkten, Krümmungsgriffen und Live-Playhead.
fn kurven_editor(ui: &mut Ui, rect: Rect, id: Id, e: &mut LfoEinstellung, u: &Umfeld, gross: bool) {
    let ctx = ui.ctx().clone();
    let ppp = ui.pixels_per_point();
    let rect = kurve::auf_pixel(rect, ppp);
    let innen = rect.shrink2(vec2(if gross { 14.0 } else { 8.0 }, if gross { 14.0 } else { 8.0 }));
    if innen.width() < 24.0 || innen.height() < 24.0 {
        return;
    }

    let x_zu_px = |x: f64| innen.left() + (x.clamp(0.0, 1.0) as f32) * innen.width();
    let y_zu_px = |y: f64| innen.bottom() - (y.clamp(0.0, 1.0) as f32) * innen.height();
    let px_zu_x = |px: f32| ((px - innen.left()) / innen.width().max(1.0)) as f64;
    let px_zu_y = |py: f32| ((innen.bottom() - py) / innen.height().max(1.0)) as f64;

    let mut z = zustand_laden(&ctx, id);
    let mods = ui.input(|i| i.modifiers);
    let frei = mods.alt;
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "L-Faux Kurveneditor"));

    // --- 1. Hintergrund & Raster im tiefschwarzen OLED-Schacht
    let p_aussen = ui.painter().clone();
    p_aussen.rect_filled(rect, theme::ecke_m(), theme::oled());
    let p = kurve::beschnitten(ui, rect);

    let raster = if e.raster_schritte > 0 { e.raster_schritte as usize } else { 4 };
    let haupt_teiler = if raster >= 16 { 4 } else if raster >= 8 { 2 } else { 1 };
    for i in 0..=raster {
        let x = x_zu_px(i as f64 / raster as f64);
        let haupt = i == 0 || i == raster || i % haupt_teiler == 0;
        widgets::linie_v(&p, x, innen.top(), innen.bottom(), if haupt { theme::kurve_raster() } else { theme::kurve_raster_fein() });
        if gross && haupt && i < raster {
            let beschriftung = format!("{}", i / haupt_teiler + 1);
            p.text(pos2(x + 3.0, rect.bottom() - 2.0), Align2::LEFT_BOTTOM, beschriftung, theme::schrift(theme::FS_MIKRO), theme::OLED_DIM);
        }
    }
    for (i, frac) in [0.0, 0.25, 0.5, 0.75, 1.0].into_iter().enumerate() {
        let y = y_zu_px(frac);
        let c = if i == 2 { theme::kurve_raster_null() } else if i == 0 || i == 4 { theme::kurve_raster() } else { theme::kurve_raster_fein() };
        widgets::linie_h(&p, innen.left(), innen.right(), y, c);
    }

    // --- 2. Kurvenfläche & scharfe A-Linie-Kontur
    if e.punkte.len() < 2 {
        e.kurve_bereinigen();
    }
    let stuetzen_n = ((innen.width() / 2.0).ceil() as usize).clamp(96, 512);
    let mut kurven_pts: Vec<Pos2> = Vec::with_capacity(stuetzen_n + e.punkte.len() * 2);
    for i in 0..e.punkte.len() - 1 {
        let p0 = e.punkte[i];
        let p1 = e.punkte[i + 1];
        let dx = p1.x - p0.x;
        if dx <= 1e-12 {
            kurven_pts.push(pos2(x_zu_px(p0.x), y_zu_px(p0.y)));
            kurven_pts.push(pos2(x_zu_px(p1.x), y_zu_px(p1.y)));
            continue;
        }
        let seg_n = ((dx * stuetzen_n as f64).ceil() as usize).clamp(2, 64);
        for s in 0..=seg_n {
            let u = s as f64 / seg_n as f64;
            let x = p0.x + dx * u;
            let y = p0.y + (p1.y - p0.y) * lfo_segment_faktor(u, p0.krumm);
            kurven_pts.push(pos2(x_zu_px(x), y_zu_px(y)));
        }
    }
    let dimm = if u.umgangen { 0.4 } else { 1.0 };
    let kurven_farbe = if e.vol_an {
        theme::akzent()
    } else if e.filter_an {
        theme::eis()
    } else {
        theme::amber()
    };
    kurve::flaeche(&p, &kurven_pts, innen.bottom(), theme::deckend(kurven_farbe, 0.22 * dimm));
    kurve::linie(&p, &kurven_pts, if gross { 2.0 } else { 1.7 }, theme::deckend(kurven_farbe, 0.95 * dimm));

    // --- 3. Live-Playhead aus der Engine (nur bei aktivem Lauf neu zeichnen -> 0-Hz-Idle)
    if let Some(g) = u.geteilt {
        let aktiv = !u.umgangen && g.anzeige.lfo.aktiv.load(Ordering::Relaxed);
        let phase = g.anzeige.lfo.phase.lesen().clamp(0.0, 1.0) as f64;
        let wert = g.anzeige.lfo.wert.lesen().clamp(0.0, 1.0) as f64;
        if aktiv {
            let px_x = theme::snap(x_zu_px(phase), ppp);
            p.line_segment([pos2(px_x, innen.top()), pos2(px_x, innen.bottom())], Stroke::new(1.5, theme::deckend(theme::OLED_TEXT, 0.72)));
            let punkt = pos2(px_x, y_zu_px(wert));
            p.circle_filled(punkt, if gross { 5.0 } else { 4.0 }, theme::OLED_TEXT);
            p.circle_stroke(punkt, if gross { 7.5 } else { 6.0 }, theme::strich(ppp, kurven_farbe));
            ctx.request_repaint();
        }
    }

    // --- 4. Treffer-Berechnung für Punkte & Segment-Krümmungsgriffe
    let punkt_r = if gross { 7.5 } else { 6.0 };
    let krumm_r = if gross { 5.5 } else { 4.5 };
    let krumm_pos = |punkte: &[LfoPunkt], i: usize| -> Option<Pos2> {
        let p0 = *punkte.get(i)?;
        let p1 = *punkte.get(i + 1)?;
        let dx = p1.x - p0.x;
        let dy = (p1.y - p0.y).abs();
        if dx < 0.035 || dy < 0.02 {
            return None;
        }
        let xm = 0.5 * (p0.x + p1.x);
        let ym = p0.y + (p1.y - p0.y) * lfo_segment_faktor(0.5, p0.krumm);
        Some(pos2(x_zu_px(xm), y_zu_px(ym)))
    };

    let treffer = |punkte: &[LfoPunkt], m: Pos2| -> Option<ZiehArt> {
        // Punkte haben Vorrang vor Krümmungsgriffen
        let mut best_p: Option<(usize, f32)> = None;
        for (i, pt) in punkte.iter().enumerate() {
            let d = pos2(x_zu_px(pt.x), y_zu_px(pt.y)).distance(m);
            if d <= punkt_r + 5.0 && best_p.is_none_or(|(_, bd)| d < bd) {
                best_p = Some((i, d));
            }
        }
        if let Some((i, _)) = best_p {
            return Some(ZiehArt::Punkt(i));
        }
        let mut best_k: Option<(usize, f32)> = None;
        for i in 0..punkte.len().saturating_sub(1) {
            if let Some(kp) = krumm_pos(punkte, i) {
                let d = kp.distance(m);
                if d <= krumm_r + 5.0 && best_k.is_none_or(|(_, bd)| d < bd) {
                    best_k = Some((i, d));
                }
            }
        }
        best_k.map(|(i, _)| ZiehArt::Krumm(i))
    };

    let maus = ui.input(|i| i.pointer.hover_pos()).filter(|m| rect.contains(*m));
    let hover = z.zieh.or_else(|| maus.and_then(|m| treffer(&e.punkte, m)));

    // --- 5. Bedienung: Ziehen, Doppelklick (hinzufügen / löschen / Krümmung zurücksetzen), Rechtsklick (löschen)
    if resp.drag_started_by(egui::PointerButton::Primary)
        && let Some(m) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos())
    {
        z.zieh = treffer(&e.punkte, m);
        if let Some(ZiehArt::Punkt(i)) = z.zieh {
            z.gewaehlt = Some(i);
        }
    }
    if resp.dragged()
        && let Some(m) = resp.interact_pointer_pos()
    {
        match z.zieh {
            Some(ZiehArt::Punkt(i)) if i < e.punkte.len() => {
                let last = e.punkte.len() - 1;
                let ny = einrasten_y(px_zu_y(m.y), e.raster_schritte, frei);
                e.punkte[i].y = ny;
                if i == 0 {
                    e.punkte[i].x = 0.0;
                } else if i == last {
                    e.punkte[i].x = 1.0;
                } else {
                    let min_x = e.punkte[i - 1].x;
                    let max_x = e.punkte[i + 1].x;
                    e.punkte[i].x = einrasten_x(px_zu_x(m.x), e.raster_schritte, frei).clamp(min_x, max_x);
                }
                e.preset_name.clear();
            }
            Some(ZiehArt::Krumm(i)) if i + 1 < e.punkte.len() => {
                let p0 = e.punkte[i];
                let p1 = e.punkte[i + 1];
                let dy = p1.y - p0.y;
                if dy.abs() > 1e-4 {
                    let y_maus = px_zu_y(m.y).clamp(0.0, 1.0);
                    let s_mitte = (y_maus - p0.y) / dy;
                    e.punkte[i].krumm = lfo_krumm_aus_mitte(s_mitte);
                    e.preset_name.clear();
                }
            }
            _ => {}
        }
    }
    if resp.drag_stopped() {
        z.zieh = None;
    }

    if resp.double_clicked()
        && let Some(m) = resp.interact_pointer_pos()
    {
        match treffer(&e.punkte, m) {
            Some(ZiehArt::Punkt(i)) => {
                // Innenpunkt löschen (Start- und Endpunkt bleiben immer bestehen)
                if i > 0 && i + 1 < e.punkte.len() && e.punkte.len() > 2 {
                    e.punkte.remove(i);
                    z.gewaehlt = None;
                    e.preset_name.clear();
                }
            }
            Some(ZiehArt::Krumm(i)) => {
                if let Some(pt) = e.punkte.get_mut(i) {
                    pt.krumm = 0.0;
                    e.preset_name.clear();
                }
            }
            None => {
                // Neuen Punkt hinzufügen
                if e.punkte.len() < LFO_MAX_PUNKTE {
                    let nx = einrasten_x(px_zu_x(m.x), e.raster_schritte, frei).clamp(0.001, 0.999);
                    let ny = einrasten_y(px_zu_y(m.y), e.raster_schritte, frei);
                    let pos = e.punkte.iter().position(|pt| pt.x > nx).unwrap_or(e.punkte.len() - 1);
                    e.punkte.insert(pos, LfoPunkt::neu(nx, ny, 0.0));
                    lfo_kurve_bereinigen(&mut e.punkte);
                    z.gewaehlt = Some(pos);
                    e.preset_name.clear();
                }
            }
        }
    }

    if resp.secondary_clicked()
        && let Some(m) = resp.interact_pointer_pos()
    {
        match treffer(&e.punkte, m) {
            Some(ZiehArt::Punkt(i)) if i > 0 && i + 1 < e.punkte.len() && e.punkte.len() > 2 => {
                e.punkte.remove(i);
                z.gewaehlt = None;
                e.preset_name.clear();
            }
            Some(ZiehArt::Krumm(i)) => {
                if let Some(pt) = e.punkte.get_mut(i) {
                    pt.krumm = 0.0;
                    e.preset_name.clear();
                }
            }
            _ => {}
        }
    }

    if let Some(h) = hover {
        ctx.set_cursor_icon(match (h, z.zieh.is_some()) {
            (ZiehArt::Punkt(_), true) => CursorIcon::Grabbing,
            (ZiehArt::Punkt(_), false) => CursorIcon::Grab,
            (ZiehArt::Krumm(_), _) => CursorIcon::ResizeVertical,
        });
    }

    // --- 6. Krümmungsgriffe und Punkte zeichnen (quadratische A-Linie-Anfasser)
    for i in 0..e.punkte.len().saturating_sub(1) {
        if let Some(kp) = krumm_pos(&e.punkte, i) {
            let aktiv = hover == Some(ZiehArt::Krumm(i));
            let rad = if aktiv { krumm_r + 1.0 } else { krumm_r * 0.8 };
            let f = if aktiv { theme::OLED_TEXT } else { theme::deckend(kurven_farbe, 0.78) };
            p.circle_filled(kp, rad, theme::oled());
            p.circle_stroke(kp, rad, Stroke::new(1.5, f));
        }
    }
    for (i, pt) in e.punkte.iter().enumerate() {
        let lage = pos2(x_zu_px(pt.x), y_zu_px(pt.y));
        let aktiv = hover == Some(ZiehArt::Punkt(i));
        let sel = z.gewaehlt == Some(i);
        let seite = if aktiv { if gross { 11.0 } else { 9.0 } } else if gross { 8.5 } else { 7.0 };
        let nr = Rect::from_center_size(lage, vec2(seite, seite));
        p.rect_filled(nr, theme::ecke_s(), if aktiv || sel { theme::OLED_TEXT } else { kurven_farbe });
        p.rect_stroke(nr, theme::ecke_s(), theme::strich(ppp, theme::oled()), StrokeKind::Inside);
    }

    // --- 7. OLED-Bezel-Rahmen
    malen::rahmen(&p_aussen, rect, theme::RADIUS_M, theme::oled_bezel());
    zustand_speichern(&ctx, id, z);
}

fn rate_text(e: &LfoEinstellung) -> String {
    if e.sync {
        e.rate_sync.name().to_uppercase()
    } else {
        format!("{} HZ", theme::zahl(e.rate_hz, if e.rate_hz < 10.0 { 2 } else { 1 }))
    }
}

fn ziele_text(e: &LfoEinstellung) -> String {
    let mut v = Vec::new();
    if e.vol_an {
        v.push("VOL");
    }
    if e.filter_an {
        v.push(e.filter_typ.name());
    }
    if e.pan_an {
        v.push("PAN");
    }
    if v.is_empty() { "KEIN ZIEL".into() } else { v.join(" · ") }
}

fn param_regler(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    u: &Umfeld,
    param_id: u32,
    name: &str,
    modell: f64,
    farbe: Color32,
    zweipolig: bool,
    ersatz: Option<&str>,
) -> Option<f64> {
    let hilfe = lfo_param::name(param_id).unwrap_or(name);
    let a = bedien::regler(
        ui,
        rect,
        id,
        &ReglerDaten {
            plugin_id: u.plugin_id,
            param_id,
            name,
            hilfe,
            bereich: lfo_param::bereich(param_id).unwrap(),
            modell,
            farbe,
            zweipolig,
            gedimmt: u.umgangen,
            ersatz,
        },
    );
    a.neu
}

/// Vollständig bedienbare Inline-Ansicht im Geräte-Rack (`D`).
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut LfoEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-lfo-kurz", u.plugin_id));
    if rect.width() < 260.0 || rect.height() < 120.0 {
        return;
    }
    let p = ui.painter().clone();
    let gap = theme::abstand::S;
    let kopf_h = theme::H_M;
    let kopf_r = Rect::from_min_size(rect.min, vec2(rect.width(), kopf_h));

    // --- Kopfzeile: links 5×7-Dot-Matrix, rechts Werks-Preset-Menü, Raster & Sync/Rate
    let preset_b = 148.0;
    let raster_b = 58.0;
    let sync_b = 46.0;
    let rate_b = 72.0;
    let rechts_b = preset_b + raster_b + sync_b + rate_b + 3.0 * theme::abstand::XS;
    let dm_b = (kopf_r.width() - rechts_b - gap).max(120.0);
    let dm_r = Rect::from_min_size(kopf_r.min, vec2(dm_b, kopf_h));
    let titel = if e.preset_name.is_empty() {
        "L-FAUX".to_string()
    } else {
        let kanonisch = lfo_preset_kanonisch(&e.preset_name);
        LFO_WERKS_PRESETS
            .iter()
            .find(|pr| pr.name == kanonisch)
            .map(|pr| pr.kurz.to_uppercase())
            .unwrap_or_else(|| "L-FAUX".to_string())
    };
    let rate_txt = rate_text(e);
    let ziel_txt = ziele_text(e);
    dotmatrix::leiste(&p, ui.ctx(), dm_r, 1.7, &[(&titel, LedFarbe::Orange)], &[(&rate_txt, LedFarbe::Weiss), (&ziel_txt, LedFarbe::Gedimmt)]);

    let mut rx = dm_r.right() + gap;
    let pr = Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(preset_b, kopf_h));
    werks_preset_menue(ui, pr, id.with("preset"), e);
    rx = pr.right() + theme::abstand::XS;

    let rr = Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(raster_b, kopf_h));
    if let Some(i) = bedien::auswahl(ui, rr, id.with("raster"), "Raster", &RASTER_NAMEN, raster_index(e.raster_schritte)) {
        e.raster_schritte = RASTER_STUFEN[i];
    }
    rx = rr.right() + theme::abstand::XS;

    let sr = Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(sync_b, kopf_h));
    if bedien::schalter(ui, sr, id.with("sync"), if e.sync { "Sync" } else { "Hz" }, "Tempo-Sync umschalten", e.sync).clicked() {
        e.sync = !e.sync;
    }
    rx = sr.right() + theme::abstand::XS;

    let rtr = Rect::from_min_size(pos2(rx, kopf_r.top()), vec2((kopf_r.right() - rx).max(48.0), kopf_h));
    if e.sync {
        if let Some(i) = bedien::auswahl(ui, rtr, id.with("rate-sync"), "Rate", &LfoRate::NAMEN, e.rate_sync as usize) {
            e.rate_sync = LfoRate::aus_index(i);
        }
    } else {
        let hz_txt = format!("{} Hz", theme::zahl(e.rate_hz, 1));
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(rtr.left(), kopf_r.top() - 4.0), vec2(rtr.width(), REGLER_H)), id.with("rate-hz-k"), u, lfo_param::RATE_HZ, "Hz", e.rate_hz, theme::akzent(), false, Some(&hz_txt)) {
            e.rate_hz = v;
        }
    }

    // --- Körper: links interaktiver Kurveneditor, rechts A-Encoder & Modulationsziele
    let koerper = Rect::from_min_max(pos2(rect.left(), kopf_r.bottom() + gap), rect.max);
    let rechts_deck_b = 286.0f32.min(koerper.width() * 0.46);
    let kurve_r = Rect::from_min_max(koerper.min, pos2(koerper.right() - rechts_deck_b - gap, koerper.bottom()));
    kurven_editor(ui, kurve_r, id.with("kurve"), e, u, false);

    let deck = Rect::from_min_max(pos2(kurve_r.right() + gap, koerper.top()), koerper.max);
    let spalte_b = (deck.width() - 2.0 * theme::abstand::XS) / 3.0;
    let mut y = deck.top();

    // Zeile 1: Tiefe · Smooth · Mix
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(spalte_b, REGLER_H)), id.with("tiefe"), u, lfo_param::TIEFE, "Tiefe", e.tiefe, theme::akzent(), false, None) {
        e.tiefe = v;
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + spalte_b + theme::abstand::XS, y), vec2(spalte_b, REGLER_H)), id.with("smooth"), u, lfo_param::GLAETTUNG, "Smooth", e.glaettung_ms, theme::knob_value(), false, None) {
        e.glaettung_ms = v;
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (spalte_b + theme::abstand::XS), y), vec2(spalte_b, REGLER_H)), id.with("mix"), u, lfo_param::MIX, "Mix", e.mix, theme::knob_value(), false, None) {
        e.mix = v;
    }
    y += REGLER_H + theme::abstand::S;

    // Zeile 2: Phase · Swing · Trigger / Hz
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(spalte_b, REGLER_H)), id.with("phase"), u, lfo_param::PHASE, "Phase", e.phase, theme::knob_value(), false, None) {
        e.phase = v;
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + spalte_b + theme::abstand::XS, y), vec2(spalte_b, REGLER_H)), id.with("swing"), u, lfo_param::SWING, "Swing", e.swing, theme::knob_value(), true, None) {
        e.swing = v;
    }
    let trig_r = Rect::from_min_size(pos2(deck.left() + 2.0 * (spalte_b + theme::abstand::XS), y + 4.0), vec2(spalte_b, FELD_H));
    if let Some(i) = bedien::auswahl(ui, trig_r, id.with("trig"), "Trigger", &LfoTriggerModus::NAMEN, e.trigger as usize) {
        e.trigger = LfoTriggerModus::aus_index(i);
    }
    y += REGLER_H + theme::abstand::S;

    // Zeile 3: Modulationsziel-Schalter [VOL] [FLT] [PAN] + Filtertyp
    let btn_h = theme::H_XS + 2.0;
    let zb = (deck.width() - 3.0 * theme::abstand::XS) / 4.0;
    if bedien::schalter(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(zb, btn_h)), id.with("vol-an"), "VOL", "Lautstärke/Gate an/aus", e.vol_an).clicked() {
        e.vol_an = !e.vol_an;
    }
    if bedien::schalter(ui, Rect::from_min_size(pos2(deck.left() + zb + theme::abstand::XS, y), vec2(zb, btn_h)), id.with("flt-an"), "FILTER", "Filter an/aus", e.filter_an).clicked() {
        e.filter_an = !e.filter_an;
    }
    if bedien::schalter(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (zb + theme::abstand::XS), y), vec2(zb, btn_h)), id.with("pan-an"), "PAN", "Stereo-Pan an/aus", e.pan_an).clicked() {
        e.pan_an = !e.pan_an;
    }
    if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(deck.left() + 3.0 * (zb + theme::abstand::XS), y), vec2(zb, btn_h)), id.with("flt-typ"), "Filtertyp", &LfoFilterTyp::NAMEN, e.filter_typ as usize) {
        e.filter_typ = LfoFilterTyp::aus_index(i);
    }
    y += btn_h + theme::abstand::S;

    // Zeile 4 (wenn Platz): Vol-Tiefe · Filter-Cutoff · Pan-Tiefe
    if y + REGLER_H <= deck.bottom() + 2.0 {
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left(), y), vec2(spalte_b, REGLER_H)), id.with("vol-t"), u, lfo_param::VOL_TIEFE, "Vol", e.vol_tiefe, if e.vol_an { theme::akzent() } else { theme::t_3() }, false, None) {
            e.vol_tiefe = v;
        }
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + spalte_b + theme::abstand::XS, y), vec2(spalte_b, REGLER_H)), id.with("flt-c"), u, lfo_param::FILTER_CUTOFF, "Cutoff", e.filter_cutoff_hz, if e.filter_an { theme::eis() } else { theme::t_3() }, false, None) {
            e.filter_cutoff_hz = v;
        }
        if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(deck.left() + 2.0 * (spalte_b + theme::abstand::XS), y), vec2(spalte_b, REGLER_H)), id.with("pan-t"), u, lfo_param::PAN_TIEFE, "Pan", e.pan_tiefe, if e.pan_an { theme::amber() } else { theme::t_3() }, true, None) {
            e.pan_tiefe = v;
        }
    }
}

/// Großes Detail-Popout-Fenster von OSYNTH L-Faux.
pub fn fenster(ui: &mut Ui, e: &mut LfoEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-lfo-fenster", u.plugin_id));
    let aussen = ui.max_rect();
    ui.painter().rect_filled(aussen, 0.0, theme::panel());
    let gesamt = aussen.shrink(theme::abstand::XL);
    if gesamt.width() < 420.0 || gesamt.height() < 260.0 {
        return;
    }
    let p = ui.painter().clone();
    let gap = theme::abstand::M;

    // --- 1. Kopfzeile: Dot-Matrix-Telemetrie + Werks-Presets (< / Dropdown / >) + Raster + Kurvenaktionen
    let kopf_h = theme::H_M + 2.0;
    let kopf_r = Rect::from_min_size(gesamt.min, vec2(gesamt.width(), kopf_h));
    let step_b = theme::H_M;
    let preset_b = 196.0;
    let raster_b = 72.0;
    let aktion_b = 66.0;
    let rechts_b = 2.0 * step_b + preset_b + raster_b + 2.0 * aktion_b + 5.0 * theme::abstand::XS;
    let dm_b = (kopf_r.width() - rechts_b - gap).max(160.0);
    let dm_r = Rect::from_min_size(kopf_r.min, vec2(dm_b, kopf_h));

    let preset_lbl = if e.preset_name.is_empty() {
        "L-FAUX · EIGENE KURVE".to_string()
    } else {
        let kanonisch = lfo_preset_kanonisch(&e.preset_name);
        LFO_WERKS_PRESETS
            .iter()
            .find(|pr| pr.name == kanonisch)
            .map(|pr| format!("L-FAUX · {}", pr.kurz.to_uppercase()))
            .unwrap_or_else(|| format!("L-FAUX · {}", e.preset_name.to_uppercase()))
    };
    let phase_live = u.geteilt.map(|g| g.anzeige.lfo.wert.lesen()).unwrap_or_else(|| lfo_kurve_wert_geklemmt(&e.punkte, e.phase) as f32);
    let status_rechts = format!("{}  {}  {:3.0}%", rate_text(e), ziele_text(e), phase_live * 100.0);
    dotmatrix::leiste(&p, ui.ctx(), dm_r, 1.7, &[(&preset_lbl, LedFarbe::Orange)], &[(&status_rechts, LedFarbe::Weiss)]);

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
    if let Some(i) = bedien::auswahl(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(raster_b, kopf_h)), id.with("raster-f"), "Kurven-Raster", &RASTER_NAMEN, raster_index(e.raster_schritte)) {
        e.raster_schritte = RASTER_STUFEN[i];
    }
    rx += raster_b + theme::abstand::XS;
    if bedien::schalter(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(aktion_b, kopf_h)), id.with("inv"), "Spiegeln", "Kurve vertikal spiegeln", false).clicked() {
        e.kurve_spiegeln();
    }
    rx += aktion_b + theme::abstand::XS;
    if bedien::schalter(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2((kopf_r.right() - rx).max(48.0), kopf_h)), id.with("init"), "Standard", "Auf Standard-Kurve zurücksetzen", false).clicked() {
        *e = LfoEinstellung::default();
    }

    // --- 2. Großer OLED-Kurveneditor
    let deck_h = 158.0;
    let kurve_r = Rect::from_min_max(pos2(gesamt.left(), kopf_r.bottom() + gap), pos2(gesamt.right(), (gesamt.bottom() - deck_h - gap).max(kopf_r.bottom() + 120.0)));
    kurven_editor(ui, kurve_r, id.with("kurve-gross"), e, u, true);

    // Kurzer Bedienhinweis unter dem Kurvenfeld
    let deck = Rect::from_min_max(pos2(gesamt.left(), kurve_r.bottom() + gap), gesamt.max);
    let tipp_y = kurve_r.bottom() + 2.0;
    p.text(
        pos2(gesamt.left(), tipp_y),
        Align2::LEFT_TOP,
        "Doppelklick: Punkt anlegen/löschen · Kreise ziehen: Krümmung · Alt: frei ohne Raster",
        theme::schrift(theme::FS_MIKRO),
        theme::t_3(),
    );

    // --- 3. Unteres Bedienfeld: 4 Sektionen (Timing/Global | Lautstärke | Filter | Pan)
    let inhalt_top = deck.top() + 16.0;
    let inhalt = Rect::from_min_max(pos2(deck.left(), inhalt_top), deck.max);
    let w_gesamt = inhalt.width();
    let w_timing = (w_gesamt * 0.42).max(280.0);
    let w_vol = (w_gesamt * 0.14).max(96.0);
    let w_pan = (w_gesamt * 0.14).max(96.0);
    let w_flt = (w_gesamt - w_timing - w_vol - w_pan - 3.0 * theme::abstand::L).max(180.0);

    // Sektion 1: Timing & Global
    let mut sx = inhalt.left();
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "TIMING & GLOBAL", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    let row0_y = inhalt.top() + 18.0;
    let row1_y = row0_y + FELD_H + theme::abstand::M;
    let row2_y = row1_y + REGLER_H + theme::abstand::M;

    if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(96.0, FELD_H)), id.with("f-sync"), "Modus", &["Sync", "Hz"], usize::from(!e.sync)) {
        e.sync = i == 0;
    }
    let rate_x = sx + 104.0;
    if e.sync {
        if let Some(i) = bedien::auswahl(ui, Rect::from_min_size(pos2(rate_x, row0_y), vec2(92.0, FELD_H)), id.with("f-rate-s"), "Rate", &LfoRate::NAMEN, e.rate_sync as usize) {
            e.rate_sync = LfoRate::aus_index(i);
        }
    } else if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(rate_x, row0_y - 4.0), vec2(96.0, REGLER_H)), id.with("f-rate-hz"), u, lfo_param::RATE_HZ, "Rate", e.rate_hz, theme::akzent(), false, None) {
        e.rate_hz = v;
    }
    let trig_x = rate_x + 100.0;
    if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(trig_x, row0_y), vec2((w_timing - (trig_x - sx)).max(84.0), FELD_H)), id.with("f-trig"), "Trigger", &LfoTriggerModus::NAMEN, e.trigger as usize) {
        e.trigger = LfoTriggerModus::aus_index(i);
    }

    let k3 = (w_timing - 2.0 * theme::abstand::S) / 3.0;
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(k3, REGLER_H)), id.with("f-tiefe"), u, lfo_param::TIEFE, "Tiefe", e.tiefe, theme::akzent(), false, None) {
        e.tiefe = v;
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k3 + theme::abstand::S, row1_y), vec2(k3, REGLER_H)), id.with("f-smooth"), u, lfo_param::GLAETTUNG, "Smooth", e.glaettung_ms, theme::knob_value(), false, None) {
        e.glaettung_ms = v;
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + 2.0 * (k3 + theme::abstand::S), row1_y), vec2(k3, REGLER_H)), id.with("f-mix"), u, lfo_param::MIX, "Mix", e.mix, theme::knob_value(), false, None) {
        e.mix = v;
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row2_y), vec2(k3, REGLER_H)), id.with("f-phase"), u, lfo_param::PHASE, "Phase", e.phase, theme::knob_value(), false, None) {
        e.phase = v;
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + k3 + theme::abstand::S, row2_y), vec2(k3, REGLER_H)), id.with("f-swing"), u, lfo_param::SWING, "Swing", e.swing, theme::knob_value(), true, None) {
        e.swing = v;
    }

    sx += w_timing + theme::abstand::M;
    bedien::trenner(ui, sx, inhalt.top(), inhalt.bottom());
    sx += theme::abstand::M;

    // Sektion 2: Lautstärke / Gate
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "LAUTSTÄRKE", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    if bedien::schalter(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(w_vol, FELD_H)), id.with("f-vol-an"), if e.vol_an { "Gate An" } else { "Gate Aus" }, "Lautstärke-Modulation umschalten", e.vol_an).clicked() {
        e.vol_an = !e.vol_an;
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(w_vol, REGLER_H)), id.with("f-vol-t"), u, lfo_param::VOL_TIEFE, "Tiefe", e.vol_tiefe, if e.vol_an { theme::akzent() } else { theme::t_3() }, false, None) {
        e.vol_tiefe = v;
    }

    sx += w_vol + theme::abstand::M;
    bedien::trenner(ui, sx, inhalt.top(), inhalt.bottom());
    sx += theme::abstand::M;

    // Sektion 3: Filter (TPT-SVF)
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "FILTER (SVF)", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    let f_an_b = (w_flt * 0.44).max(74.0);
    if bedien::schalter(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(f_an_b, FELD_H)), id.with("f-flt-an"), if e.filter_an { "Filter An" } else { "Filter Aus" }, "Filter umschalten", e.filter_an).clicked() {
        e.filter_an = !e.filter_an;
    }
    if let Some(i) = bedien::umschalter(ui, Rect::from_min_size(pos2(sx + f_an_b + theme::abstand::XS, row0_y), vec2((w_flt - f_an_b - theme::abstand::XS).max(72.0), FELD_H)), id.with("f-flt-typ"), "Filtertyp", &LfoFilterTyp::NAMEN, e.filter_typ as usize) {
        e.filter_typ = LfoFilterTyp::aus_index(i);
    }
    let kf = (w_flt - theme::abstand::S) / 2.0;
    let flt_col = if e.filter_an { theme::eis() } else { theme::t_3() };
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(kf, REGLER_H)), id.with("f-cutoff"), u, lfo_param::FILTER_CUTOFF, "Cutoff", e.filter_cutoff_hz, flt_col, false, None) {
        e.filter_cutoff_hz = v;
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx + kf + theme::abstand::S, row1_y), vec2(kf, REGLER_H)), id.with("f-reso"), u, lfo_param::FILTER_RESO, "Resonanz", e.filter_resonanz, flt_col, false, None) {
        e.filter_resonanz = v;
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row2_y), vec2(kf, REGLER_H)), id.with("f-mod"), u, lfo_param::FILTER_MOD, "Mod", e.filter_mod, flt_col, true, None) {
        e.filter_mod = v;
    }

    sx += w_flt + theme::abstand::M;
    bedien::trenner(ui, sx, inhalt.top(), inhalt.bottom());
    sx += theme::abstand::M;

    // Sektion 4: Stereo-Pan
    let rest_b = (inhalt.right() - sx).max(88.0);
    p.text(pos2(sx, inhalt.top()), Align2::LEFT_TOP, "PAN", theme::schrift_semibold(theme::FS_KLEIN), theme::t_3());
    if bedien::schalter(ui, Rect::from_min_size(pos2(sx, row0_y), vec2(rest_b, FELD_H)), id.with("f-pan-an"), if e.pan_an { "Pan An" } else { "Pan Aus" }, "Pan-Modulation umschalten", e.pan_an).clicked() {
        e.pan_an = !e.pan_an;
    }
    if let Some(v) = param_regler(ui, Rect::from_min_size(pos2(sx, row1_y), vec2(rest_b, REGLER_H)), id.with("f-pan-t"), u, lfo_param::PAN_TIEFE, "Breite", e.pan_tiefe, if e.pan_an { theme::amber() } else { theme::t_3() }, true, None) {
        e.pan_tiefe = v;
    }
}
