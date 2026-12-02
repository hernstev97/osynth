//! Die zwei kleinen Orte des Kanal-EQ im Designsystem von OSYNTH (`theme.rs`): die Kurzfassung
//! in der Geräte-Kette ([`kurz`]) und die Vorschau im Kanalzug des Mixers ([`vorschau`]). Das
//! große Fenster im Aussehen des Vorbilds zeichnen die Nachbarmodule; hier bleibt alles flach.
use super::{Tat, Zieh, ZiehArt, aendern, art_setzen, band_menue, flanke_setzen, gezeigt, gueltig, zehntel, zustand, zustand_setzen};
use crate::eigen::Umfeld;
use crate::eigen::kurve::{self, Achsen, RasterArt};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use osynth_geraete::eq::soll;
use osynth_modell::{EqBand, EqEinstellung, EqTyp, eq_param};

/// Farbe eines Bands in der Kurzfassung: die Reihe der Makrofarben aus `theme.rs`, nach Platz.
pub fn bandfarbe(platz: u8) -> Color32 {
    theme::MAKROFARBEN[platz as usize % theme::MAKROFARBEN.len()]
}

fn achsen_klein(rect: Rect, bereich_db: f64) -> Achsen {
    Achsen::neu(rect, eq_param::FREQ_MIN, eq_param::FREQ_MAX, bereich_db, 12.0, 12.0)
}

/// Lage des Punkts eines Bands.
fn punkt_lage(a: &Achsen, g: &EqEinstellung, b: &EqBand) -> Pos2 {
    let db = if b.typ.hat_gain() { soll::band_gain(g, b) } else { 0.0 };
    pos2(a.x_von(b.frequenz), a.y_von(db).clamp(a.oben, a.unten))
}

/// Vorschau der Kurve im Kanalzug des Mixers (wie in Logic). Nur zeichnen, keine Bedienung.
pub fn vorschau(p: &egui::Painter, rect: Rect, e: &EqEinstellung, umgangen: bool) {
    let rect = kurve::auf_pixel(rect, p.pixels_per_point());
    p.rect_filled(rect, theme::ecke_m(), theme::WELL);
    let a = Achsen::neu(rect, 20.0, 20_000.0, e.bereich_db, 4.0, 4.0);
    let p = p.with_clip_rect(rect.intersect(p.clip_rect()));
    kurve::raster(&p, &a, RasterArt::Null);
    let zusatz: Vec<f64> = e.baender.iter().filter(|b| b.an).map(|b| b.frequenz).collect();
    let f = kurve::stuetzen(&a, 1.0, &zusatz);
    let db: Vec<f32> = f.iter().map(|f| soll::gesamt_db(e, *f) as f32).collect();
    let punkte = kurve::punkte(&a, &f, &db);
    let farbe = if umgangen { theme::T_3 } else { theme::T };
    kurve::flaeche(&p, &punkte, a.y_von(0.0), kurve::mit_deckkraft(farbe, if umgangen { 0.08 } else { 0.14 }));
    kurve::linie(&p, &punkte, 1.2, farbe);
}

/// Kurzfassung in der Geräte-Kette (unter dem Gerätekopf): die Kurve mit ziehbaren Punkten.
/// Doppelklick öffnet das Fenster.
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut EqEinstellung, u: &Umfeld) {
    let ctx = ui.ctx().clone();
    let ppp = ui.pixels_per_point();
    let rect = kurve::auf_pixel(rect, ppp);
    let a = achsen_klein(rect, e.bereich_db);
    let did = Id::unique(("osynth-eq-display", u.plugin_id, false));
    let mut z = zustand(&ctx, u);
    z.gewaehlt.retain(|p| e.band(*p).is_some());

    // --- Fläche: Doppelklick öffnet das Fenster, Klick wählt ab
    let hinter = ui.interact(rect, did, Sense::click());
    hinter.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Kanal-EQ Kurve"));
    let p = kurve::beschnitten(ui, rect);
    p.rect_filled(rect, theme::ecke_m(), theme::WELL);
    kurve::raster(&p, &a, RasterArt::Klein);

    // --- Kurven aus den gezeigten Werten
    let g = gezeigt(&ctx, u, e);
    let dyn_jetzt = |b: &EqBand| -> f64 {
        match u.geteilt {
            Some(t) if b.dynamisch() => t.anzeige.band_dyn_db[b.platz as usize % t.anzeige.band_dyn_db.len()].lesen() as f64,
            _ => 0.0,
        }
    };
    let zusatz: Vec<f64> = g.baender.iter().map(|b| b.frequenz).collect();
    let fr = kurve::stuetzen(&a, 1.0, &zusatz);
    let mut summe = vec![0.0f32; fr.len()];
    let y0 = a.y_von(0.0);
    let dimm = if u.umgangen { 0.45 } else { 1.0 };
    let mut bewegt = false;
    let erster = z.gewaehlt.last().copied();
    for b in &g.baender {
        let dj = dyn_jetzt(b);
        bewegt |= dj.abs() > 0.02;
        let gain = soll::band_gain(&g, b);
        let db: Vec<f32> = fr.iter().map(|f| soll::band_db(b, gain, *f) as f32).collect();
        let farbe = bandfarbe(b.platz);
        let sel = erster == Some(b.platz);
        if b.an {
            if dj == 0.0 {
                for (s, d) in summe.iter_mut().zip(&db) {
                    *s += *d;
                }
            } else {
                for (s, f) in summe.iter_mut().zip(&fr) {
                    *s += soll::band_db(b, gain + dj, *f) as f32;
                }
            }
            let punkte = kurve::punkte(&a, &fr, &db);
            kurve::flaeche(&p, &punkte, y0, kurve::mit_deckkraft(farbe, dimm * if sel { 0.26 } else { 0.13 }));
            kurve::linie_abseits(&p, &punkte, y0, 0.6, 1.0, kurve::mit_deckkraft(farbe, dimm * if sel { 0.95 } else { 0.5 }));
        } else {
            kurve::linie_abseits(&p, &kurve::punkte(&a, &fr, &db), y0, 0.6, 1.0, kurve::mit_deckkraft(farbe, 0.22));
        }
    }
    let summe_punkte = kurve::punkte(&a, &fr, &summe);
    kurve::linie(&p, &summe_punkte, 1.4, if u.umgangen { theme::T_3 } else { theme::T_HI });

    // --- Punkte (das gewählte Band zuletzt, damit es oben liegt)
    let radius = 6.5;
    let mut reihenfolge: Vec<u8> = g.baender.iter().map(|b| b.platz).collect();
    if let Some(s) = erster {
        reihenfolge.retain(|p| *p != s);
        reihenfolge.push(s);
    }
    let mods = ui.input(|i| i.modifiers);
    let mut tat: Option<Tat> = None;
    for platz in reihenfolge {
        let Some(b) = g.band(platz).cloned() else { continue };
        let farbe = bandfarbe(platz);
        let lage = punkt_lage(&a, &g, &b);
        let sel = erster == Some(platz);

        // Marke des Dynamik-Bereichs und Gain im Augenblick
        if b.dynamisch() && b.an {
            let ziel_y = a.y_von(soll::band_gain(&g, &b) + b.dynamik_db).clamp(a.oben, a.unten);
            let mf = kurve::mit_deckkraft(farbe, dimm);
            p.line_segment([lage, pos2(lage.x, ziel_y)], Stroke::new(1.5, mf));
            p.line_segment([pos2(lage.x - 6.0, ziel_y), pos2(lage.x + 6.0, ziel_y)], Stroke::new(2.0, mf));
            let jetzt_y = a.y_von(soll::band_gain(&g, &b) + dyn_jetzt(&b)).clamp(a.oben, a.unten);
            if (jetzt_y - lage.y).abs() > 0.5 {
                p.circle_filled(pos2(lage.x, jetzt_y), 3.0, theme::T_HI);
            }
        }

        let pr = ui.interact(Rect::from_center_size(lage, vec2(2.0 * radius + 4.0, 2.0 * radius + 4.0)), did.with(("punkt", platz)), Sense::click_and_drag());
        let name = format!("Band {}", platz + 1);
        pr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, &name));
        let aktiv = pr.hovered() || pr.dragged();
        let r = if aktiv { radius + 1.0 } else { radius };
        if b.an {
            p.circle_filled(lage, r, kurve::mit_deckkraft(farbe, dimm));
        } else {
            p.circle_filled(lage, r, theme::WELL);
            p.circle_stroke(lage, r - 0.75, Stroke::new(1.5, kurve::mit_deckkraft(farbe, 0.6)));
        }
        if sel {
            p.circle_stroke(lage, r + 2.5, Stroke::new(1.5, theme::T_HI));
        }
        p.text(lage, Align2::CENTER_CENTER, format!("{}", platz + 1), theme::schrift_semibold(theme::FS_MIKRO), if b.an { theme::MAKRO_TEXT } else { kurve::mit_deckkraft(farbe, 0.8) });
        if aktiv {
            ctx.set_cursor_icon(if pr.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }

        // --- bedienen
        if pr.drag_started() {
            let druck = ui.input(|i| i.pointer.press_origin()).unwrap_or(lage);
            let jetzt = ui.input(|i| i.pointer.interact_pos()).unwrap_or(druck);
            z.gewaehlt = vec![platz];
            // der Weg bis zum Erkennen des Ziehens zählt mit, sonst hinkt der Punkt der Maus nach
            z.zieh = Some(Zieh { platz, art: ZiehArt::Punkt, roh: lage + (jetzt - druck - pr.drag_delta()), start: lage, q0: b.q, nur_waagerecht: None, anfang: Vec::new() });
        }
        if pr.dragged()
            && let Some(mut zi) = z.zieh.clone().filter(|zi| zi.platz == platz)
        {
            zi.roh += pr.drag_delta() * if mods.shift { 0.2 } else { 1.0 };
            let weg = zi.roh - zi.start;
            if mods.alt && zi.nur_waagerecht.is_none() && weg.length() > 4.0 {
                zi.nur_waagerecht = Some(weg.x.abs() >= weg.y.abs());
            }
            if !mods.alt {
                zi.nur_waagerecht = None;
            }
            let skal = g.skalierung;
            let waagerecht = zi.nur_waagerecht != Some(false) && !mods.command;
            let senkrecht = zi.nur_waagerecht != Some(true);
            if waagerecht {
                let f = a.f_von(zi.roh.x.clamp(rect.left(), rect.right().max(rect.left())));
                aendern(&ctx, e, u, &pr, eq_param::band(platz, eq_param::FREQUENZ), gueltig(f, if mods.shift { 4 } else { 3 }));
            }
            if senkrecht && (mods.command || !b.typ.hat_gain()) {
                // Q: 40 Punkte nach oben verdoppeln
                let q = zi.q0 * 2f64.powf(((zi.start.y - zi.roh.y) / 40.0) as f64);
                aendern(&ctx, e, u, &pr, eq_param::band(platz, eq_param::Q), gueltig(q, 3));
            } else if senkrecht && skal > 0.05 {
                let db = a.db_von(zi.roh.y.clamp(a.oben, a.unten));
                aendern(&ctx, e, u, &pr, eq_param::band(platz, eq_param::GAIN), zehntel(db / skal));
            }
            z.zieh = Some(zi);
        }
        if pr.drag_stopped() {
            z.zieh = None;
        }
        if pr.clicked() {
            if mods.alt {
                aendern(&ctx, e, u, &pr, eq_param::band(platz, eq_param::AN), if b.an { 0.0 } else { 1.0 });
            } else {
                z.gewaehlt = vec![platz];
            }
        }
        if pr.double_clicked() {
            z.gewaehlt = vec![platz];
            crate::eigen::oeffnen(&ctx, u.plugin_id);
        }
        let rasten = widgets::mausrad(ui, &pr) as f64;
        if rasten != 0.0 {
            let fein = mods.shift;
            if mods.command && b.typ.hat_gain() {
                aendern(&ctx, e, u, &pr, eq_param::band(platz, eq_param::GAIN), zehntel(b.gain_db + rasten * if fein { 0.1 } else { 0.5 }));
            } else if mods.alt && b.typ.kann_dynamik() {
                super::dynamik_setzen(&ctx, e, u, &pr, platz, zehntel(b.dynamik_db + rasten * if fein { 0.1 } else { 0.5 }));
            } else if matches!(b.typ, EqTyp::Hochpass | EqTyp::Tiefpass) && !mods.command && !mods.alt {
                super::flanke_schritt(&ctx, e, u, &pr, &b, rasten.signum() as i32);
            } else if !mods.command && !mods.alt {
                let q = b.q * 2f64.powf(rasten * if fein { 0.025 } else { 0.125 });
                aendern(&ctx, e, u, &pr, eq_param::band(platz, eq_param::Q), gueltig(q, 3));
            }
        }
        let tipp = format!("Band {} · {}", platz + 1, b.typ.name());
        let pr = if pr.dragged() { pr } else { pr.on_hover_text(tipp) };
        pr.context_menu(|ui| {
            if let Some(t) = band_menue(ui, &b, false, false) {
                tat = Some(t);
            }
        });
        if let Some(t) = tat.take() {
            match t {
                Tat::Art(typ) => art_setzen(&ctx, e, u, &pr, platz, typ),
                Tat::Param(k, w) => aendern(&ctx, e, u, &pr, eq_param::band(platz, k), w),
                Tat::Flanke(f, steil) => flanke_setzen(&ctx, e, u, &pr, platz, f, steil),
                Tat::Dynamik(db) => super::dynamik_setzen(&ctx, e, u, &pr, platz, db),
                Tat::Loeschen => {
                    e.band_entfernen(platz);
                    z.gewaehlt.retain(|p| *p != platz);
                }
                // nur im großen Fenster
                Tat::Teilen | Tat::Kopieren | Tat::Einfuegen => {}
            }
        }
    }

    if hinter.double_clicked() {
        crate::eigen::oeffnen(&ctx, u.plugin_id);
    } else if hinter.clicked() {
        z.gewaehlt.clear();
    }
    if bewegt {
        ctx.request_repaint();
    }
    zustand_setzen(&ctx, u, z);
}
