//! Eurorack-Frontplatten für die 11 Kern-Module von OSYNTH Modular (`OSY-233`, Welle 1).
//!
//! 100 % OSYNTH-A-Linie (`Nacht-Alu` & `Alu-Hell`): gefräste Frontplatte, 4 Eck-Schrauben,
//! kategoriecodierter Kopfbalken, klare Regler- & Buchsen-Sektionen, eingelassenes OLED-Mini-Scope,
//! Stereo-Pegelanzeige und feines Aktivitäts-Leuchten an aktiven Buchsen.
use super::kabel::{BuchsenKarte, BuchsenSchluessel, KabelZiehZustand, ist_kompatibles_ziel};
use crate::eigen::Umfeld;
use crate::theme;
use crate::widgets::{self, KappenTon, ReglerStil};
use eframe::egui::{self, Align2, Color32, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_geraete::MODULAR_SCOPE_N;
use osynth_modell::modular::{ModulArt, ModulInstanz, ModulKategorie, ModularEinstellung};
use osynth_modell::{ParamEinheit, ParamSkala};

/// Breite je HP-Einheit auf der Eurorack-Schiene (12 HP ≈ 162 pt, 15 HP ≈ 202 pt).
pub const HP_BREITE: f32 = 13.5;
/// Feste Höhe einer Eurorack-Modul-Frontplatte (3U-Proportion).
pub const MODUL_HOEHE: f32 = 294.0;

/// Aktionen, die ein Modul im Rack auslösen kann (nach dem Zeichnen auf das Modell angewendet).
#[derive(Clone, Copy, Debug)]
pub enum ModulAktion {
    Verschieben(u32, i32),
    ReiheWechseln(u32, u8),
    Entfernen(u32),
    BuchseTrennenLetztes(u32, bool, u8),
    BuchseTrennenAlle(u32, bool, u8),
    ZugStart(BuchsenSchluessel, u8),
    ZugLoslassen(BuchsenSchluessel),
}

/// Semantische Kategoriefarbe für den schmalen Kopfbalken jedes Moduls.
pub fn kategorie_farbe(kat: ModulKategorie) -> Color32 {
    match kat {
        ModulKategorie::Quellen => theme::akzent(),
        ModulKategorie::Filter => theme::eis(),
        ModulKategorie::Dynamik => theme::green(),
        ModulKategorie::Modulation => theme::amber(),
        ModulKategorie::Utility => theme::violett(),
        ModulKategorie::Ausgang => theme::red(),
    }
}

/// Berechnet die Frontplattenbreite in Punkten aus `ModulArt::hp()`.
pub fn modul_breite(art: ModulArt) -> f32 {
    (art.hp() as f32 * HP_BREITE).round()
}

/// Zeichnet eine feine Eurorack-Befestigungsschraube an Position `c`.
fn schraube_zeichnen(p: &Painter, c: Pos2, ppp: f32) {
    let kopf = theme::mischen(theme::ctl_hi(), theme::t_3(), 0.25);
    p.circle_filled(c, 3.3, kopf);
    p.circle_stroke(c, 3.3, theme::strich(ppp, theme::hair()));
    let schlitz = theme::deckend(theme::oled(), 0.55);
    p.line_segment([c + vec2(-1.8, -1.2), c + vec2(1.8, 1.2)], theme::strich(ppp, schlitz));
}

/// Zeichnet das eingebettete OLED-Oszilloskop des `Mini-Scope`-Moduls.
fn scope_oled_zeichnen(
    p: &Painter,
    rect: Rect,
    ppp: f32,
    m: &ModulInstanz,
    u: &Umfeld,
) {
    // Eingelassener tiefschwarzer OLED-Ausschnitt (in Nacht-Alu wie Alu-Hell)
    p.rect_filled(rect, theme::ecke_m(), theme::oled());
    p.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_ring()), StrokeKind::Inside);

    let innen = rect.shrink(theme::abstand::XS);
    if innen.width() < 20.0 || innen.height() < 20.0 {
        return;
    }

    // Feines Oszilloskop-Raster (Mitte + Viertel)
    let gitter = theme::deckend(theme::t_3(), 0.22);
    let mitte_linie = theme::deckend(theme::t_2(), 0.32);
    let cy = innen.center().y;
    let cx = innen.center().x;
    p.line_segment([pos2(innen.left(), cy), pos2(innen.right(), cy)], theme::strich(ppp, mitte_linie));
    p.line_segment([pos2(cx, innen.top()), pos2(cx, innen.bottom())], theme::strich(ppp, mitte_linie));
    for frac in [0.25f32, 0.75] {
        let y = innen.top() + innen.height() * frac;
        let x = innen.left() + innen.width() * frac;
        p.line_segment([pos2(innen.left(), y), pos2(innen.right(), y)], theme::strich(ppp, gitter));
        p.line_segment([pos2(x, innen.top()), pos2(x, innen.bottom())], theme::strich(ppp, gitter));
    }

    let modus = m.wert(0).round() as u32; // 0 = Dual-Trace, 1 = X/Y
    let trig = m.wert(2).round() as u32;  // 0 = Frei, 1 = Steigend, 2 = Fallend
    let skala = m.wert(3).clamp(0.25, 4.0) as f32;

    let mut buf = [(0.0f32, 0.0f32); MODULAR_SCOPE_N];
    let n = u
        .geteilt
        .map(|g| g.anzeige.modular.scope_lesen(&mut buf))
        .unwrap_or(0);

    if n < 8 {
        p.text(
            innen.center(),
            Align2::CENTER_CENTER,
            "BEREIT",
            theme::schrift_medium(theme::FS_MIKRO),
            theme::deckend(theme::t_3(), 0.7),
        );
        return;
    }

    let farbe_x = theme::akzent();
    let farbe_y = theme::eis();

    if modus == 1 {
        // X/Y Lissajous
        let mut pts: Vec<Pos2> = Vec::with_capacity(256);
        let start = MODULAR_SCOPE_N.saturating_sub(256);
        let rx = innen.width() * 0.44;
        let ry = innen.height() * 0.44;
        for &(x, y) in &buf[start..] {
            let px = (cx + (x * skala).clamp(-1.05, 1.05) * rx).clamp(innen.left(), innen.right());
            let py = (cy - (y * skala).clamp(-1.05, 1.05) * ry).clamp(innen.top(), innen.bottom());
            pts.push(pos2(px, py));
        }
        p.add(Shape::line(pts.clone(), Stroke::new(3.0, theme::deckend(farbe_x, 0.22))));
        p.add(Shape::line(pts, Stroke::new(1.5, farbe_x)));
    } else {
        // Dual-Trace mit Trigger-Suche in der ersten Hälfte
        let fenster = 256usize;
        let mut start = MODULAR_SCOPE_N - fenster;
        if trig != 0 {
            for i in (MODULAR_SCOPE_N - 2 * fenster + 1)..=(MODULAR_SCOPE_N - fenster) {
                let prev = buf[i - 1].0;
                let curr = buf[i].0;
                let getroffen = if trig == 1 { prev <= 0.0 && curr > 0.0 } else { prev >= 0.0 && curr < 0.0 };
                if getroffen {
                    start = i;
                    break;
                }
            }
        }
        let ry = innen.height() * 0.43;
        let dx = innen.width() / (fenster - 1) as f32;
        let mut pts_x: Vec<Pos2> = Vec::with_capacity(fenster);
        let mut pts_y: Vec<Pos2> = Vec::with_capacity(fenster);
        let mut hat_y = false;
        for k in 0..fenster {
            let (sx, sy) = buf[start + k];
            if sy.abs() > 1e-4 {
                hat_y = true;
            }
            let x = innen.left() + k as f32 * dx;
            let py1 = (cy - (sx * skala).clamp(-1.05, 1.05) * ry).clamp(innen.top(), innen.bottom());
            let py2 = (cy - (sy * skala).clamp(-1.05, 1.05) * ry).clamp(innen.top(), innen.bottom());
            pts_x.push(pos2(x, py1));
            pts_y.push(pos2(x, py2));
        }
        if hat_y {
            p.add(Shape::line(pts_y, Stroke::new(1.3, theme::deckend(farbe_y, 0.85))));
        }
        p.add(Shape::line(pts_x.clone(), Stroke::new(3.2, theme::deckend(farbe_x, 0.20))));
        p.add(Shape::line(pts_x, Stroke::new(1.6, farbe_x)));
    }
}

/// Zeichnet eine einzelne 3,5-mm-Eurorack-Buchse mit Beschriftung, Aktivitäts-Halo & Drag-to-Patch.
#[allow(clippy::too_many_arguments)]
fn buchse_zeichnen(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    schluessel: BuchsenSchluessel,
    kurz: &str,
    name: &str,
    ist_audio: bool,
    aktivitaet: f32,
    verkabelt: bool,
    naechste_farbe: u8,
    zug: Option<&KabelZiehZustand>,
    karte: &mut BuchsenKarte,
    ziel_hover: &mut Option<BuchsenSchluessel>,
    aktionen: &mut Vec<ModulAktion>,
) {
    let ppp = ui.pixels_per_point();
    let ist_ausgang = schluessel.1;
    let kreis_c = pos2(rect.center().x, rect.top() + 11.5);
    karte.insert(schluessel, kreis_c);

    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let tipp = if ist_ausgang {
        format!("{name} (Ausgang) — Ziehen zum Verkabeln · Rechtsklick trennt Kabel")
    } else {
        format!("{name} (Eingang) — Ziehen zum Verkabeln · Rechtsklick trennt Kabel")
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tipp));

    let kompatibel = zug.is_some_and(|z| ist_kompatibles_ziel(z.start, schluessel));
    let maus_drueber = ui.input(|i| i.pointer.hover_pos().is_some_and(|mp| rect.expand(3.0).contains(mp)));
    if kompatibel && maus_drueber {
        *ziel_hover = Some(schluessel);
    }

    let p = ui.painter();

    // Ausgangsbuchsen erhalten eine klare Eurorack-Kapsel (invertierte Kennzeichnung wie Mutable/Doepfer)
    if ist_ausgang {
        let kapsel = rect.shrink2(vec2(1.5, 0.5));
        let fill = if kompatibel && maus_drueber {
            theme::deckend(theme::akzent(), 0.25)
        } else {
            theme::deckend(theme::ctl_hi(), 0.65)
        };
        p.rect_filled(kapsel, theme::ecke_s(), fill);
        p.rect_stroke(kapsel, theme::ecke_s(), theme::strich(ppp, theme::hair()), StrokeKind::Inside);
    } else if kompatibel && maus_drueber {
        p.rect_filled(rect.shrink(1.0), theme::ecke_s(), theme::deckend(theme::akzent(), 0.22));
    }

    // Subtiles Aktivitäts-Leuchten bei Live-Signal
    let akt = aktivitaet.clamp(0.0, 1.0);
    if akt > 0.04 {
        let led_col = if ist_audio { theme::akzent() } else { theme::eis() };
        p.circle_filled(kreis_c, 9.6, theme::deckend(led_col, 0.28 * akt));
    }

    // Ziel-Highlight beim Kabelziehen
    if kompatibel {
        let ring_col = if maus_drueber { theme::akzent() } else { theme::deckend(theme::akzent(), 0.50) };
        p.circle_stroke(kreis_c, 9.4, theme::strich_stark(ppp, ring_col));
    }

    // Metallische Eurorack-Buchsenmutter + tiefes 3,5-mm-Buchsenloch
    let mutter = if resp.hovered() {
        theme::t_2()
    } else if verkabelt {
        theme::mischen(theme::ctl_hi(), theme::t_2(), 0.45)
    } else {
        theme::mischen(theme::ctl_hi(), theme::t_3(), 0.35)
    };
    p.circle_filled(kreis_c, 7.6, mutter);
    p.circle_stroke(kreis_c, 7.6, theme::strich(ppp, theme::line()));
    p.circle_filled(kreis_c, 4.4, theme::oled());

    // Buchsen-Aufdruck
    let label_r = Rect::from_min_max(pos2(rect.left(), kreis_c.y + 8.0), rect.max);
    let text_col = if ist_ausgang { theme::t_hi() } else { theme::t_2() };
    widgets::text_gekuerzt(p, label_r, Align2::CENTER_CENTER, kurz, theme::schrift_semibold(theme::FS_MIKRO), text_col);

    // Drag-to-Patch starten
    if resp.drag_started_by(egui::PointerButton::Primary) {
        aktionen.push(ModulAktion::ZugStart(schluessel, naechste_farbe));
    }
    // Rechtsklick: Kabel abziehen (mit Shift alle Kabel an der Buchse)
    if resp.secondary_clicked() {
        if ui.input(|i| i.modifiers.shift) {
            aktionen.push(ModulAktion::BuchseTrennenAlle(schluessel.0, ist_ausgang, schluessel.2));
        } else {
            aktionen.push(ModulAktion::BuchseTrennenLetztes(schluessel.0, ist_ausgang, schluessel.2));
        }
    }
    resp.on_hover_text(tipp);
}

/// Zeichnet eine vollständige Eurorack-Modul-Frontplatte in `rect`.
#[allow(clippy::too_many_arguments)]
pub fn modul_zeichnen(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    m: &mut ModulInstanz,
    slot_idx: Option<usize>,
    kann_links: bool,
    kann_rechts: bool,
    e_kabel: &[osynth_modell::PatchKabel],
    naechste_farbe: u8,
    u: &Umfeld,
    zug: Option<&KabelZiehZustand>,
    karte: &mut BuchsenKarte,
    ziel_hover: &mut Option<BuchsenSchluessel>,
    aktionen: &mut Vec<ModulAktion>,
) {
    let ppp = ui.pixels_per_point();
    let p = ui.painter().clone();
    let kat_col = kategorie_farbe(m.art.kategorie());

    // 1. Gefräste Eurorack-Frontplatte
    p.rect_filled(rect, theme::ecke_s(), theme::panel());
    p.rect_stroke(rect, theme::ecke_s(), theme::strich(ppp, theme::line()), StrokeKind::Inside);

    // Kategorie-Farbstreifen oben
    let streifen = Rect::from_min_size(pos2(rect.left() + 1.0, rect.top() + 1.0), vec2(rect.width() - 2.0, 3.0));
    p.rect_filled(streifen, theme::ecke_s(), kat_col);

    // 4 Eurorack-Eck-Schrauben
    schraube_zeichnen(&p, pos2(rect.left() + 8.0, rect.top() + 10.0), ppp);
    schraube_zeichnen(&p, pos2(rect.right() - 8.0, rect.top() + 10.0), ppp);
    schraube_zeichnen(&p, pos2(rect.left() + 8.0, rect.bottom() - 8.0), ppp);
    schraube_zeichnen(&p, pos2(rect.right() - 8.0, rect.bottom() - 8.0), ppp);

    // 2. Modul-Kopfzeile (Name + Verschieben/Reihe/Löschen)
    let kopf_r = Rect::from_min_size(pos2(rect.left() + 14.0, rect.top() + 4.0), vec2(rect.width() - 28.0, 18.0));
    let btn_b = 14.0;
    let mut rx = kopf_r.right();

    // Löschen-Knopf („×“)
    let del_r = Rect::from_min_size(pos2(rx - btn_b, kopf_r.top() + 2.0), vec2(btn_b, 14.0));
    let del_resp = ui.interact(del_r, id.with("del"), Sense::click());
    if del_resp.hovered() {
        p.rect_filled(del_r, theme::ecke_s(), theme::deckend(theme::red(), 0.25));
    }
    p.text(
        del_r.center(),
        Align2::CENTER_CENTER,
        "×",
        theme::schrift_semibold(theme::FS_KLEIN),
        if del_resp.hovered() { theme::red() } else { theme::t_3() },
    );
    if del_resp.on_hover_text("Modul entfernen").clicked() {
        aktionen.push(ModulAktion::Entfernen(m.id));
    }
    rx = del_r.left() - 2.0;

    // Reihe wechseln („↕“)
    let row_r = Rect::from_min_size(pos2(rx - btn_b, kopf_r.top() + 2.0), vec2(btn_b, 14.0));
    let row_resp = ui.interact(row_r, id.with("row"), Sense::click());
    if row_resp.hovered() {
        p.rect_filled(row_r, theme::ecke_s(), theme::ctl_hover());
    }
    p.text(
        row_r.center(),
        Align2::CENTER_CENTER,
        if m.reihe == 0 { "↓" } else { "↑" },
        theme::schrift(theme::FS_MIKRO),
        if row_resp.hovered() { theme::t_hi() } else { theme::t_3() },
    );
    if row_resp
        .on_hover_text(if m.reihe == 0 { "In untere Rack-Reihe verschieben" } else { "In obere Rack-Reihe verschieben" })
        .clicked()
    {
        aktionen.push(ModulAktion::ReiheWechseln(m.id, 1 - m.reihe));
    }
    rx = row_r.left() - 2.0;

    // Rechts / Links verschieben
    if kann_rechts {
        let rr = Rect::from_min_size(pos2(rx - 12.0, kopf_r.top() + 2.0), vec2(12.0, 14.0));
        let rresp = ui.interact(rr, id.with("mr"), Sense::click());
        if rresp.hovered() {
            p.rect_filled(rr, theme::ecke_s(), theme::ctl_hover());
        }
        p.text(rr.center(), Align2::CENTER_CENTER, "›", theme::schrift_semibold(theme::FS_KLEIN), if rresp.hovered() { theme::t_hi() } else { theme::t_3() });
        if rresp.on_hover_text("Nach rechts verschieben").clicked() {
            aktionen.push(ModulAktion::Verschieben(m.id, 1));
        }
        rx = rr.left() - 1.0;
    }
    if kann_links {
        let lr = Rect::from_min_size(pos2(rx - 12.0, kopf_r.top() + 2.0), vec2(12.0, 14.0));
        let lresp = ui.interact(lr, id.with("ml"), Sense::click());
        if lresp.hovered() {
            p.rect_filled(lr, theme::ecke_s(), theme::ctl_hover());
        }
        p.text(lr.center(), Align2::CENTER_CENTER, "‹", theme::schrift_semibold(theme::FS_KLEIN), if lresp.hovered() { theme::t_hi() } else { theme::t_3() });
        if lresp.on_hover_text("Nach links verschieben").clicked() {
            aktionen.push(ModulAktion::Verschieben(m.id, -1));
        }
        rx = lr.left() - 2.0;
    }

    let titel_r = Rect::from_min_max(kopf_r.min, pos2(rx.max(kopf_r.left() + 24.0), kopf_r.bottom()));
    widgets::text_gekuerzt(&p, titel_r, Align2::LEFT_CENTER, m.art.name(), theme::schrift_semibold(theme::FS_KLEIN), theme::t_hi());

    let trenn_y = kopf_r.bottom() + 2.0;
    widgets::linie_h(&p, rect.left() + 6.0, rect.right() - 6.0, trenn_y, theme::hair());

    // 3. Aufteilung in Regler-Zone (oben) und Patch-Buchsen-Zone (unten)
    let ein_infos = m.art.eingaenge();
    let aus_infos = m.art.ausgaenge();
    let gesamt_ports = ein_infos.len() + aus_infos.len();
    let spalten_ports = ((rect.width() - 12.0) / 36.0).floor().clamp(2.0, 4.0) as usize;
    let port_reihen = gesamt_ports.div_ceil(spalten_ports).max(1);
    let patch_h = (port_reihen as f32 * 34.0 + 8.0).min(116.0);
    let patch_top = rect.bottom() - 18.0 - patch_h;

    let regler_r = Rect::from_min_max(
        pos2(rect.left() + 6.0, trenn_y + 4.0),
        pos2(rect.right() - 6.0, patch_top - 4.0),
    );
    let patch_r = Rect::from_min_max(
        pos2(rect.left() + 6.0, patch_top),
        pos2(rect.right() - 6.0, rect.bottom() - 18.0),
    );

    // 4. Regler-Zone zeichnen
    if m.art == ModulArt::MiniScope {
        // Großes OLED-Scope oben + kompakte Bedienleiste darunter
        let oled_h = (regler_r.height() - 44.0).max(56.0);
        let oled_r = Rect::from_min_size(regler_r.min, vec2(regler_r.width(), oled_h));
        scope_oled_zeichnen(&p, oled_r, ppp, m, u);

        let bar_r = Rect::from_min_max(pos2(regler_r.left(), oled_r.bottom() + 4.0), regler_r.max);
        let params = m.art.parameter();
        let zelle_b = bar_r.width() / 2.0;
        let zelle_h = (bar_r.height() / 2.0).max(16.0);
        for (pi, pinfo) in params.iter().enumerate() {
            let col = pi % 2;
            let row = pi / 2;
            let cr = Rect::from_min_size(
                pos2(bar_r.left() + col as f32 * zelle_b, bar_r.top() + row as f32 * zelle_h),
                vec2(zelle_b, zelle_h),
            )
            .shrink(1.5);
            modul_param_widget(ui, cr, id.with(("p", pi)), m, pi, pinfo, kat_col, true);
        }
    } else {
        // Stereo-Out bekommt ein kompaktes Live-Stereo-Meter direkt über den Reglern
        let mut zone = regler_r;
        if m.art == ModulArt::StereoOutput {
            let meter_r = Rect::from_min_size(zone.min, vec2(zone.width(), 18.0));
            let (pl, pr) = u
                .geteilt
                .map(|g| {
                    (
                        g.anzeige.modular.aus_spitze[0].lesen(),
                        g.anzeige.modular.aus_spitze[1].lesen(),
                    )
                })
                .unwrap_or((0.0, 0.0));
            let db_l = widgets::lin_zu_db(pl);
            let db_r = widgets::lin_zu_db(pr);
            let a_l = widgets::pegel_anteil(db_l);
            let a_r = widgets::pegel_anteil(db_r);
            let balken_l = Rect::from_min_size(meter_r.min, vec2(meter_r.width(), 7.0));
            let balken_r = Rect::from_min_size(pos2(meter_r.left(), meter_r.top() + 9.0), vec2(meter_r.width(), 7.0));
            widgets::pegel_waagerecht(&p, balken_l, a_l);
            widgets::pegel_waagerecht(&p, balken_r, a_r);
            zone = Rect::from_min_max(pos2(zone.left(), meter_r.bottom() + 4.0), zone.max);
        }

        let params = m.art.parameter();
        let n_p = params.len();
        if n_p > 0 {
            let spalten = if m.art.hp() >= 15 && n_p >= 7 { 3 } else { 2 };
            let reihen = n_p.div_ceil(spalten);
            let cw = zone.width() / spalten as f32;
            let ch = (zone.height() / reihen as f32).min(46.0);
            for (pi, pinfo) in params.iter().enumerate() {
                let c = pi % spalten;
                let r = pi / spalten;
                let cr = Rect::from_min_size(
                    pos2(zone.left() + c as f32 * cw, zone.top() + r as f32 * ch),
                    vec2(cw, ch),
                )
                .shrink(1.0);
                modul_param_widget(ui, cr, id.with(("p", pi)), m, pi, pinfo, kat_col, false);
            }
        }
    }

    // 5. Patchbay-Zone (Eingänge + Ausgänge)
    widgets::linie_h(&p, rect.left() + 6.0, rect.right() - 6.0, patch_r.top() - 2.0, theme::hair());
    p.rect_filled(patch_r, theme::ecke_s(), theme::deckend(theme::well(), 0.65));

    let zelle_b = patch_r.width() / spalten_ports as f32;
    let zelle_h = (patch_r.height() / port_reihen as f32).min(33.0);

    let mut idx = 0usize;
    for (pi, info) in ein_infos.iter().enumerate() {
        let c = idx % spalten_ports;
        let r = idx / spalten_ports;
        let br = Rect::from_min_size(
            pos2(patch_r.left() + c as f32 * zelle_b, patch_r.top() + r as f32 * zelle_h),
            vec2(zelle_b, zelle_h),
        );
        let verkabelt = e_kabel.iter().any(|k| k.ziel_modul == m.id && k.ziel_port == pi as u8);
        let schluessel = (m.id, false, pi as u8);
        buchse_zeichnen(
            ui,
            br,
            id.with(("in", pi)),
            schluessel,
            info.kurz,
            info.name,
            info.ist_audio,
            0.0,
            verkabelt,
            naechste_farbe,
            zug,
            karte,
            ziel_hover,
            aktionen,
        );
        idx += 1;
    }

    for (pi, info) in aus_infos.iter().enumerate() {
        let c = idx % spalten_ports;
        let r = idx / spalten_ports;
        let br = Rect::from_min_size(
            pos2(patch_r.left() + c as f32 * zelle_b, patch_r.top() + r as f32 * zelle_h),
            vec2(zelle_b, zelle_h),
        );
        let verkabelt = e_kabel.iter().any(|k| k.quelle_modul == m.id && k.quelle_port == pi as u8);
        let akt = match (u.geteilt, slot_idx) {
            (Some(g), Some(s)) if !u.umgangen => g.anzeige.modular.port_aktiv_lesen(s, pi),
            _ => 0.0,
        };
        let schluessel = (m.id, true, pi as u8);
        buchse_zeichnen(
            ui,
            br,
            id.with(("out", pi)),
            schluessel,
            info.kurz,
            info.name,
            info.ist_audio,
            akt,
            verkabelt,
            naechste_farbe,
            zug,
            karte,
            ziel_hover,
            aktionen,
        );
        idx += 1;
    }
}

/// Zeichnet entweder einen kompakten A-Linie-Drehregler oder einen Schalter-/Auswahl-Taster für einen Modulparameter.
#[allow(clippy::too_many_arguments)]
fn modul_param_widget(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    m: &mut ModulInstanz,
    pi: usize,
    info: &osynth_modell::ModulParamInfo,
    farbe: Color32,
    kompakt_pill: bool,
) {
    let ppp = ui.pixels_per_point();
    let wert = m.wert(pi);
    let b = info.bereich;

    if b.skala == ParamSkala::Stufen || kompakt_pill {
        // Schalter / Auswahl als klare klickbare Kapsel
        let pill = if kompakt_pill {
            rect
        } else {
            Rect::from_center_size(pos2(rect.center().x, rect.center().y - 3.0), vec2((rect.width() - 4.0).max(24.0), 18.0))
        };
        let an = match b.einheit {
            ParamEinheit::Schalter => wert >= 0.5,
            _ => false,
        };
        let resp = ui.interact(pill, id, Sense::click());
        let p = ui.painter();
        let bg = if an {
            theme::deckend(farbe, 0.28)
        } else if resp.hovered() {
            theme::ctl_hover()
        } else {
            theme::ctl()
        };
        p.rect_filled(pill, theme::ecke_s(), bg);
        p.rect_stroke(
            pill,
            theme::ecke_s(),
            theme::strich(ppp, if an { farbe } else { theme::hair() }),
            StrokeKind::Inside,
        );
        let text = match b.einheit {
            ParamEinheit::Schalter => format!("{}: {}", info.kurz, if an { "An" } else { "Aus" }),
            ParamEinheit::Auswahl(namen) => namen.get(wert.round() as usize).copied().unwrap_or("?").to_string(),
            _ => format!("{} {}", info.kurz, b.text(wert)),
        };
        widgets::text_gekuerzt(
            p,
            pill.shrink2(vec2(2.0, 0.0)),
            Align2::CENTER_CENTER,
            &text,
            theme::schrift_medium(theme::FS_MIKRO),
            if an { theme::t_hi() } else { theme::t() },
        );
        if !kompakt_pill && !matches!(b.einheit, ParamEinheit::Schalter) {
            let lbl = Rect::from_min_max(pos2(rect.left(), pill.bottom() + 1.0), rect.max);
            widgets::text_gekuerzt(p, lbl, Align2::CENTER_CENTER, info.kurz, theme::schrift(theme::FS_MIKRO), theme::t_3());
        }
        if resp.clicked() {
            if b.skala == ParamSkala::Stufen {
                let stufen = (b.max - b.min).round() as usize + 1;
                let neu = ((wert.round() as usize + 1) % stufen.max(1)) as f64 + b.min;
                m.setzen(pi, neu);
            } else {
                // Zyklische Skalierung für Scope-Zoom (0.5 / 1.0 / 2.0 / 4.0)
                let neu = if wert < 0.75 { 1.0 } else if wert < 1.5 { 2.0 } else if wert < 3.0 { 4.0 } else { 0.5 };
                m.setzen(pi, neu);
            }
        }
        resp.on_hover_text(format!("{}: {}", info.name, b.text(wert)));
        return;
    }

    // Stufenloser Drehregler (OSYNTH A-Linie Encoder)
    let knob_d = (rect.height() - 14.0).clamp(18.0, 26.0);
    let mitte = pos2(rect.center().x, rect.top() + knob_d * 0.5 + 1.0);
    let flaeche = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - 11.0));
    let mut norm = b.normiert(wert);
    let std_norm = b.normiert(b.standard);
    let stil = ReglerStil {
        groesse: knob_d,
        breite: 2.3,
        wert_farbe: farbe,
        kappe: true,
        zweipolig: info.bipolar,
        gedimmt: false,
    };
    let resp = widgets::encoder(ui, flaeche, mitte, id, &mut norm, std_norm, &stil, KappenTon::Neutral);
    if resp.changed() {
        m.setzen(pi, b.wert(norm));
    }
    let lbl_r = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 12.0), rect.max);
    let anzeige_text = if resp.dragged() || resp.hovered() {
        b.text(m.wert(pi))
    } else {
        info.kurz.to_string()
    };
    widgets::text_gekuerzt(
        ui.painter(),
        lbl_r,
        Align2::CENTER_CENTER,
        &anzeige_text,
        theme::schrift(theme::FS_MIKRO),
        if resp.dragged() || resp.hovered() { theme::t_hi() } else { theme::t_2() },
    );
    resp.on_hover_text(format!("{}: {}", info.name, b.text(m.wert(pi))));
}

/// Berechnet die stabile Slot-Zuordnung `(modul_id -> slot_idx)` analog zu `PatchPlan::kompilieren`,
/// damit Buchsen-Aktivitäts-LEDs exakt dem laufenden Audio-Plan entsprechen.
pub fn modul_slot_karte(e: &ModularEinstellung) -> Vec<(u32, usize)> {
    let mut idx: Vec<(u8, u16, u32)> = e.module.iter().map(|m| (m.reihe, m.spalte, m.id)).collect();
    idx.sort();
    idx.into_iter().enumerate().map(|(slot, (_, _, id))| (id, slot)).collect()
}
