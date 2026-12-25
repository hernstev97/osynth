//! Die zwei kleinen Orte des Kanal-EQ im Designsystem von OSYNTH (`theme.rs`): die Kurzfassung
//! in der Geräte-Kette ([`kurz`]) und die Vorschau im Kanalzug des Mixers ([`vorschau`]). Das
//! große Fenster im Aussehen des Vorbilds zeichnen die Nachbarmodule; hier bleibt alles flach.
use super::{
    BEREICH_NAMEN, BEREICHE, Tat, Zieh, ZiehArt, aendern, art_setzen, band_menue, flanke_setzen, gezeigt, gueltig, zehntel, zustand, zustand_setzen,
};
use crate::eigen::{Umfeld, bedien};
use crate::eigen::kurve::{self, Achsen, RasterArt};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use osynth_geraete::eq::soll;
use osynth_modell::{EQ_BAENDER, EQ_FLANKEN, EqBand, EqEinstellung, EqPhasenmodus, EqTyp, eq_param};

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

#[derive(Clone, Default)]
struct VorschauCache(std::collections::HashMap<u64, std::sync::Arc<Vec<Pos2>>>);

fn vorschau_schluessel(rect: Rect, e: &EqEinstellung) -> u64 {
    use std::hash::{Hash, Hasher};
    struct Fnv(u64);
    impl Hasher for Fnv {
        fn finish(&self) -> u64 {
            self.0
        }
        fn write(&mut self, bytes: &[u8]) {
            for &b in bytes {
                self.0 ^= b as u64;
                self.0 = self.0.wrapping_mul(0x0000_0100_0000_01B3);
            }
        }
    }
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    rect.min.x.to_bits().hash(&mut h);
    rect.min.y.to_bits().hash(&mut h);
    rect.max.x.to_bits().hash(&mut h);
    rect.max.y.to_bits().hash(&mut h);
    e.bereich_db.to_bits().hash(&mut h);
    e.skalierung.to_bits().hash(&mut h);
    e.baender.len().hash(&mut h);
    for b in &e.baender {
        b.an.hash(&mut h);
        if b.an {
            (b.typ as u8).hash(&mut h);
            b.frequenz.to_bits().hash(&mut h);
            b.gain_db.to_bits().hash(&mut h);
            b.q.to_bits().hash(&mut h);
            b.flanke.hash(&mut h);
            b.stand.hash(&mut h);
        }
    }
    h.finish()
}

/// Vorschau der Kurve im Kanalzug des Mixers (OSYNTH A-Linie OLED-Schacht). Nur zeichnen, keine Bedienung.
pub fn vorschau(p: &egui::Painter, rect: Rect, e: &EqEinstellung, umgangen: bool) {
    let rect = kurve::auf_pixel(rect, p.pixels_per_point());
    p.rect_filled(rect, theme::ecke_m(), theme::oled());
    crate::malen::rahmen(p, rect, theme::RADIUS_M, theme::oled_bezel());
    let a = Achsen::neu(rect, 20.0, 20_000.0, e.bereich_db, 4.0, 4.0);
    let p = p.with_clip_rect(rect.intersect(p.clip_rect()));
    kurve::raster(&p, &a, RasterArt::Null);
    let cache_id = Id::unique("osynth-eq-vorschau-cache");
    let key = vorschau_schluessel(rect, e);
    let punkte = match p.ctx().data(|d| d.get_temp::<VorschauCache>(cache_id).and_then(|c| c.0.get(&key).cloned())) {
        Some(pts) => pts,
        None => {
            let zusatz: Vec<f64> = e.baender.iter().filter(|b| b.an).map(|b| b.frequenz).collect();
            let f = kurve::stuetzen(&a, 1.0, &zusatz);
            let db: Vec<f32> = f.iter().map(|f| soll::gesamt_db(e, *f) as f32).collect();
            let pts = std::sync::Arc::new(kurve::punkte(&a, &f, &db));
            p.ctx().data_mut(|d| {
                let c = d.get_temp_mut_or_default::<VorschauCache>(cache_id);
                if c.0.len() >= 256 {
                    c.0.clear();
                }
                c.0.insert(key, pts.clone());
            });
            pts
        }
    };
    let farbe = if umgangen { theme::OLED_DIM } else { theme::OLED_TEXT };
    kurve::flaeche(&p, &punkte, a.y_von(0.0), kurve::mit_deckkraft(theme::akzent(), if umgangen { 0.06 } else { 0.16 }));
    kurve::linie(&p, &punkte, 1.3, farbe);
}

struct KurzKurven {
    g: EqEinstellung,
    a: Achsen,
    dynamik: Vec<i32>,
    baender: Vec<(u8, bool, Vec<Pos2>)>,
    summe: Vec<Pos2>,
}

/// Kurzfassung in der Geräte-Kette (OSY-118): oben das tiefschwarze OLED-Kurvenfeld mit
/// quadratischen Industrie-Bandpunkten, darunter 5×7-Dot-Matrix-Bandwertzeile und A-Encoder.
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut EqEinstellung, u: &Umfeld) {
    let ctx = ui.ctx().clone();
    let ppp = ui.pixels_per_point();
    let mit_leiste = rect.height() >= 96.0;
    let dm_h = if rect.height() >= 152.0 { 22.0 } else { 0.0 };
    let dm_gap = if dm_h > 0.0 { theme::abstand::XS } else { 0.0 };
    let kurve_r = if mit_leiste {
        kurve::auf_pixel(Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - bedien::REGLER_H - theme::abstand::S - dm_h - dm_gap)), ppp)
    } else {
        kurve::auf_pixel(rect, ppp)
    };
    let dm_r = (dm_h > 0.0).then(|| Rect::from_min_size(pos2(rect.left(), kurve_r.bottom() + dm_gap), vec2(rect.width(), dm_h)));
    let leiste_r = mit_leiste.then(|| Rect::from_min_max(pos2(rect.left(), rect.bottom() - bedien::REGLER_H), rect.max));
    let rect = kurve_r;
    let a = achsen_klein(rect, e.bereich_db);
    let did = Id::unique(("osynth-eq-display", u.plugin_id, false));
    let mut z = zustand(&ctx, u);
    z.gewaehlt.retain(|p| usize::from(*p) < EQ_BAENDER && e.band(*p).is_some());

    // --- Fläche: Doppelklick öffnet das Fenster, Klick wählt ab
    let hinter = ui.interact(rect, did, Sense::click());
    hinter.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Kanal-EQ Kurve"));
    let p = kurve::beschnitten(ui, rect);
    p.rect_filled(rect, theme::ecke_m(), theme::oled());
    kurve::raster(&p, &a, RasterArt::Klein);

    // --- Kurven aus den gezeigten Werten (zwischengespeichert solange Einstellungen, Achsen & Dynamik unverändert sind)
    let g = gezeigt(&ctx, u, e);
    let dyn_jetzt = |b: &EqBand| -> f64 {
        match u.geteilt {
            Some(t) if b.dynamisch() => t.anzeige.band_dyn_db[b.platz as usize % t.anzeige.band_dyn_db.len()].lesen() as f64,
            _ => 0.0,
        }
    };
    let mut bewegt = false;
    let gueltige_baender: Vec<&EqBand> = g.baender.iter().filter(|b| usize::from(b.platz) < EQ_BAENDER).collect();
    let dyn_werte: Vec<f64> = gueltige_baender.iter().map(|b| {
        let dj = dyn_jetzt(b);
        bewegt |= dj.abs() > 0.02;
        dj
    }).collect();
    let dyn_key: Vec<i32> = dyn_werte.iter().map(|d| (d * 20.0).round() as i32).collect();
    let kid = Id::unique(("osynth-eq-kurz-kurven", u.plugin_id));
    let kurven: std::sync::Arc<KurzKurven> = match ctx
        .data(|d| d.get_temp::<std::sync::Arc<KurzKurven>>(kid))
        .filter(|k| k.a == a && k.dynamik == dyn_key && k.g == g)
    {
        Some(k) => k,
        None => {
            let zusatz: Vec<f64> = gueltige_baender.iter().map(|b| b.frequenz).collect();
            let fr = kurve::stuetzen(&a, 1.0, &zusatz);
            let mut summe = vec![0.0f32; fr.len()];
            let mut baender = Vec::with_capacity(gueltige_baender.len());
            for (&b, &dj) in gueltige_baender.iter().zip(&dyn_werte) {
                let gain = soll::band_gain(&g, b);
                let db: Vec<f32> = fr.iter().map(|f| soll::band_db(b, gain, *f) as f32).collect();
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
                }
                baender.push((b.platz, b.an, kurve::punkte(&a, &fr, &db)));
            }
            let summe_punkte = kurve::punkte(&a, &fr, &summe);
            let k = std::sync::Arc::new(KurzKurven { g: g.clone(), a, dynamik: dyn_key, baender, summe: summe_punkte });
            ctx.data_mut(|d| d.insert_temp(kid, k.clone()));
            k
        }
    };
    let y0 = a.y_von(0.0);
    let dimm = if u.umgangen { 0.45 } else { 1.0 };
    let erster = z.gewaehlt.last().copied();
    for (platz, an, punkte) in &kurven.baender {
        let farbe = bandfarbe(*platz);
        let sel = erster == Some(*platz);
        if *an {
            kurve::flaeche(&p, punkte, y0, kurve::mit_deckkraft(farbe, dimm * if sel { 0.26 } else { 0.13 }));
            kurve::linie_abseits(&p, punkte, y0, 0.6, 1.0, kurve::mit_deckkraft(farbe, dimm * if sel { 0.95 } else { 0.5 }));
        } else {
            kurve::linie_abseits(&p, punkte, y0, 0.6, 1.0, kurve::mit_deckkraft(farbe, 0.22));
        }
    }
    kurve::linie(&p, &kurven.summe, 1.5, if u.umgangen { theme::OLED_DIM } else { theme::OLED_TEXT });

    // --- Punkte (das gewählte Band zuletzt, damit es oben liegt)
    let radius = 6.5;
    let mut reihenfolge: Vec<u8> = gueltige_baender.iter().map(|b| b.platz).collect();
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
                p.circle_filled(pos2(lage.x, jetzt_y), 3.0, theme::t_hi());
            }
        }

        let pr = ui.interact(Rect::from_center_size(lage, vec2(2.0 * radius + 4.0, 2.0 * radius + 4.0)), did.with(("punkt", platz)), Sense::click_and_drag());
        let band_nr = usize::from(platz) + 1;
        let name = format!("Band {band_nr}");
        pr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, &name));
        let aktiv = pr.hovered() || pr.dragged();
        let seite = if aktiv { 15.0 } else { 13.0 };
        let nr = Rect::from_center_size(lage, vec2(seite, seite));
        if b.an {
            p.rect_filled(nr, theme::ecke_s(), kurve::mit_deckkraft(farbe, dimm));
        } else {
            p.rect_filled(nr, theme::ecke_s(), theme::oled());
            p.rect_stroke(nr, theme::ecke_s(), Stroke::new(1.5, kurve::mit_deckkraft(farbe, 0.65)), egui::StrokeKind::Inside);
        }
        if sel {
            p.rect_stroke(nr.expand(2.0), theme::ecke_s(), Stroke::new(1.5, theme::OLED_TEXT), egui::StrokeKind::Inside);
        }
        p.text(lage, Align2::CENTER_CENTER, format!("{band_nr}"), theme::schrift_semibold(theme::FS_MIKRO), if b.an { theme::MAKRO_TEXT } else { kurve::mit_deckkraft(farbe, 0.85) });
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
        let tipp = format!("Band {band_nr} · {}", b.typ.name());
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

    crate::malen::rahmen(&p, rect, theme::RADIUS_M, theme::oled_bezel());
    if hinter.double_clicked() {
        crate::eigen::oeffnen(&ctx, u.plugin_id);
    } else if hinter.clicked() {
        z.gewaehlt.clear();
    }
    // 5×7 LED Dot-Matrix-Parameterzeile zwischen Kurve und A-Encodern
    if let Some(dm) = dm_r {
        if let Some(platz) = z.gewaehlt.last().copied().filter(|p| usize::from(*p) < EQ_BAENDER).and_then(|p| e.band(p).map(|b| (p, b))) {
            let (pl, b) = platz;
            let b_tag = format!("B{}", usize::from(pl) + 1);
            let f_txt = if b.frequenz >= 1000.0 {
                format!("{:.2}kHz", b.frequenz / 1000.0)
            } else {
                format!("{:.0}Hz", b.frequenz)
            };
            let g_txt = if b.typ.hat_gain() {
                format!("{:+.1}dB", b.gain_db)
            } else {
                format!("{}dB/O", b.flanke)
            };
            let q_txt = format!("Q{:.2}", b.q);
            crate::dotmatrix::leiste(
                ui.painter(),
                &ctx,
                dm,
                1.7,
                &[(&b_tag, crate::dotmatrix::LedFarbe::Orange), (&f_txt, crate::dotmatrix::LedFarbe::Weiss)],
                &[(&g_txt, crate::dotmatrix::LedFarbe::Orange), (&q_txt, crate::dotmatrix::LedFarbe::Gedimmt)],
            );
        } else {
            let aktiv = e.baender.iter().filter(|b| usize::from(b.platz) < EQ_BAENDER && b.an).count();
            let b_txt = format!("{aktiv} BAENDER");
            let out_txt = format!("OUT {:+.1}dB", e.ausgang_db);
            crate::dotmatrix::leiste(
                ui.painter(),
                &ctx,
                dm,
                1.7,
                &[("KANAL-EQ", crate::dotmatrix::LedFarbe::Orange), (&b_txt, crate::dotmatrix::LedFarbe::Weiss)],
                &[(&out_txt, crate::dotmatrix::LedFarbe::Gedimmt)],
            );
        }
    }
    if let Some(lr) = leiste_r {
        let lid = Id::unique(("osynth-eq-kurz-leiste", u.plugin_id));
        let gap = theme::abstand::S;
        let feld_y = lr.center().y - bedien::FELD_H * 0.5;
        let erster = z.gewaehlt.last().copied().filter(|p| usize::from(*p) < EQ_BAENDER && e.band(*p).is_some());
        if let Some(platz) = erster
            && let Some(b) = e.band(platz).cloned()
        {
            let farbe = bandfarbe(platz);
            let mut x = lr.left();
            let typ_b = 92.0f32.min((lr.width() * 0.21).max(76.0));
            let typ_r = Rect::from_min_size(pos2(x, feld_y), vec2(typ_b, bedien::FELD_H));
            let typ_namen: Vec<&str> = EqTyp::ALLE.iter().map(|t| t.name()).collect();
            let typ_idx = EqTyp::ALLE.iter().position(|t| *t == b.typ).unwrap_or(0);
            if let Some(i) = bedien::auswahl(ui, typ_r, lid.with(("typ", platz)), "Kette Band Typ", &typ_namen, typ_idx) {
                art_setzen(&ctx, e, u, &hinter, platz, EqTyp::ALLE[i]);
            }
            x += typ_b + gap;
            let knopf_b = theme::H_S;
            let rechts_platz = 2.0 * knopf_b + theme::abstand::XS + gap;
            let rest = (lr.right() - x - rechts_platz).max(180.0);
            let sp = ((rest - 2.0 * gap) / 3.0).max(58.0);
            if let Some(bereich) = eq_param::bereich(eq_param::band(platz, eq_param::FREQUENZ)) {
                let rr = Rect::from_min_size(pos2(x, lr.top()), vec2(sp, bedien::REGLER_H));
                let a = bedien::regler(
                    ui,
                    rr,
                    lid.with(("freq", platz)),
                    &bedien::ReglerDaten {
                        plugin_id: u.plugin_id,
                        param_id: eq_param::band(platz, eq_param::FREQUENZ),
                        name: "Frequenz",
                        hilfe: "Kette Band Frequenz",
                        bereich,
                        modell: b.frequenz,
                        farbe,
                        zweipolig: false,
                        gedimmt: !b.an || u.umgangen,
                        ersatz: None,
                    },
                );
                if let Some(w) = a.neu {
                    super::setzen(e, eq_param::band(platz, eq_param::FREQUENZ), gueltig(w, 4));
                }
            }
            x += sp + gap;
            if b.typ.hat_gain() {
                if let Some(bereich) = eq_param::bereich(eq_param::band(platz, eq_param::GAIN)) {
                    let rr = Rect::from_min_size(pos2(x, lr.top()), vec2(sp, bedien::REGLER_H));
                    let a = bedien::regler(
                        ui,
                        rr,
                        lid.with(("gain", platz)),
                        &bedien::ReglerDaten {
                            plugin_id: u.plugin_id,
                            param_id: eq_param::band(platz, eq_param::GAIN),
                            name: "Gain",
                            hilfe: "Kette Band Gain",
                            bereich,
                            modell: b.gain_db,
                            farbe,
                            zweipolig: true,
                            gedimmt: !b.an || u.umgangen,
                            ersatz: None,
                        },
                    );
                    if let Some(w) = a.neu {
                        super::setzen(e, eq_param::band(platz, eq_param::GAIN), zehntel(w));
                    }
                }
            } else if b.typ.hat_flanke() {
                let flanken: Vec<String> = EQ_FLANKEN.iter().map(|f| format!("{f} dB/Okt")).collect();
                let f_refs: Vec<&str> = flanken.iter().map(String::as_str).collect();
                let f_idx = EQ_FLANKEN.iter().position(|f| *f == b.flanke).unwrap_or(1);
                let fr = Rect::from_min_size(pos2(x, feld_y), vec2(sp, bedien::FELD_H));
                if let Some(i) = bedien::auswahl(ui, fr, lid.with(("flanke", platz)), "Kette Band Flanke", &f_refs, f_idx) {
                    flanke_setzen(&ctx, e, u, &hinter, platz, EQ_FLANKEN[i], false);
                }
            }
            x += sp + gap;
            if let Some(bereich) = eq_param::bereich(eq_param::band(platz, eq_param::Q)) {
                let rr = Rect::from_min_size(pos2(x, lr.top()), vec2(sp, bedien::REGLER_H));
                let a = bedien::regler(
                    ui,
                    rr,
                    lid.with(("q", platz)),
                    &bedien::ReglerDaten {
                        plugin_id: u.plugin_id,
                        param_id: eq_param::band(platz, eq_param::Q),
                        name: "Q",
                        hilfe: "Kette Band Q",
                        bereich,
                        modell: b.q,
                        farbe,
                        zweipolig: false,
                        gedimmt: !b.an || u.umgangen,
                        ersatz: None,
                    },
                );
                if let Some(w) = a.neu {
                    super::setzen(e, eq_param::band(platz, eq_param::Q), gueltig(w, 3));
                }
            }
            let del_r = Rect::from_center_size(pos2(lr.right() - knopf_b * 0.5, lr.center().y), vec2(knopf_b, knopf_b));
            let pw_r = Rect::from_center_size(pos2(del_r.left() - theme::abstand::XS - knopf_b * 0.5, lr.center().y), vec2(knopf_b, knopf_b));
            if bedien::zeichen_knopf(
                ui,
                pw_r,
                lid.with(("an", platz)),
                bedien::Zeichen::Power,
                if b.an { "Kette Band umgehen" } else { "Kette Band einschalten" },
                if b.an { farbe } else { theme::t_3() },
            )
            .clicked()
            {
                aendern(&ctx, e, u, &hinter, eq_param::band(platz, eq_param::AN), if b.an { 0.0 } else { 1.0 });
            }
            if bedien::zeichen_knopf(ui, del_r, lid.with(("del", platz)), bedien::Zeichen::Kreuz, "Kette Band löschen", theme::t_2()).clicked() {
                e.band_entfernen(platz);
                z.gewaehlt.retain(|p| *p != platz);
            }
        } else {
            let mut x = lr.left();
            let add_b = 64.0;
            let add_r = Rect::from_min_size(pos2(x, feld_y), vec2(add_b, bedien::FELD_H));
            if bedien::schalter(ui, add_r, lid.with("add"), "+ Band", "Kette Band hinzufügen", false).clicked() {
                let wahl = [1000.0, 250.0, 4000.0, 80.0, 8000.0, 500.0, 2000.0, 125.0]
                    .into_iter()
                    .find(|f| e.baender.iter().all(|b| (b.frequenz / *f).log2().abs() > 0.35))
                    .unwrap_or(1000.0);
                if let Some(platz) = e.band_anlegen(wahl) {
                    z.gewaehlt = vec![platz];
                }
            }
            x += add_b + gap;
            let ph_b = 112.0;
            let ph_r = Rect::from_min_size(pos2(x, feld_y), vec2(ph_b, bedien::FELD_H));
            if let Some(i) = bedien::auswahl(ui, ph_r, lid.with("phase"), "Kette Phasenmodus", &EqPhasenmodus::NAMEN, e.phasenmodus as usize) {
                aendern(&ctx, e, u, &hinter, eq_param::PHASENMODUS, i as f64);
            }
            x += ph_b + gap;
            let auto_b = 72.0;
            let ber_b = 66.0;
            let aus_b = (lr.right() - x - auto_b - ber_b - 2.0 * gap).max(84.0);
            if let Some(bereich) = eq_param::bereich(eq_param::AUSGANG) {
                let rr = Rect::from_min_size(pos2(x, lr.top()), vec2(aus_b, bedien::REGLER_H));
                let a = bedien::regler(
                    ui,
                    rr,
                    lid.with("ausgang"),
                    &bedien::ReglerDaten {
                        plugin_id: u.plugin_id,
                        param_id: eq_param::AUSGANG,
                        name: "Ausgang",
                        hilfe: "Kette Ausgang",
                        bereich,
                        modell: e.ausgang_db,
                        farbe: theme::knob_value(),
                        zweipolig: true,
                        gedimmt: u.umgangen,
                        ersatz: None,
                    },
                );
                if let Some(w) = a.neu {
                    super::setzen(e, eq_param::AUSGANG, zehntel(w));
                }
            }
            x += aus_b + gap;
            let auto_r = Rect::from_min_size(pos2(x, feld_y), vec2(auto_b, bedien::FELD_H));
            let auto_gezeigt = crate::eigen::zeigen(&ctx, u.plugin_id, eq_param::AUTO_GAIN, if e.auto_gain { 1.0 } else { 0.0 });
            let auto_an = auto_gezeigt >= 0.5;
            let auto_resp = bedien::schalter(ui, auto_r, lid.with("auto"), "Auto Gain", "Kette Auto Gain", auto_an);
            if auto_resp.clicked() {
                let neu = !auto_an;
                e.auto_gain = neu;
                crate::eigen::bedient(&ctx, &auto_resp, u.plugin_id, eq_param::AUTO_GAIN, auto_gezeigt, if neu { 1.0 } else { 0.0 });
            }
            x += auto_b + gap;
            let ber_r = Rect::from_min_size(pos2(x, feld_y), vec2((lr.right() - x).max(52.0), bedien::FELD_H));
            let ber_idx = BEREICHE.iter().position(|d| (*d - e.bereich_db).abs() < 0.1).unwrap_or(2);
            if let Some(i) = bedien::auswahl(ui, ber_r, lid.with("bereich"), "Kette Anzeigebereich", &BEREICH_NAMEN, ber_idx) {
                e.bereich_db = BEREICHE[i];
            }
        }
    }
    if bewegt {
        ctx.request_repaint();
    }
    zustand_setzen(&ctx, u, z);
}
