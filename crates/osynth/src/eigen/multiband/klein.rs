//! Kurzfassung der Multiband-Dynamik in der Geräte-Kette, im Designsystem von OSYNTH
//! (`theme.rs`): oben Modus, `+ Band` und Lookahead, in der Mitte die interaktiven Bänder mit
//! Kurve und Regelung, unten direkte Regler für das gewählte Band bzw. Eingang, Mix und Ausgang.
//! Das große Fenster im Aussehen des Vorbilds zeichnen die Nachbarmodule; hier bleibt alles flach.
use super::anzeige::regelung;
use super::{aendern, band_anlegen_bei, gezeigt, setzen, zehntel, zustand, zustand_setzen};
use crate::eigen::{Umfeld, bedien, klein as k};
use crate::eigen::kurve::{self, Achsen};
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Ui, pos2, vec2};
use osynth_geraete::multiband::{geordnet, kurve_db};
use osynth_modell::{MB_BAENDER, MbArt, MbEinstellung, MbModus, multiband_param as mp};

/// Farbe eines Bands in der Kurzfassung (Platz 0…5), aus dem Designsystem
pub fn bandfarbe(platz: u8) -> Color32 {
    let farben = [theme::amber(), theme::green(), theme::eis(), theme::red(), theme::yellow(), theme::blau()];
    farben[platz as usize % MB_BAENDER]
}
/// Anzeigebereich der Kurzfassung in dB
const BEREICH_DB: f64 = 18.0;

/// Gain je Platz für die Kurve: Bandpegel plus Regelung im Augenblick, mit Mix.
fn gains(m: &MbEinstellung, dyn_db: &[f64; MB_BAENDER]) -> [f64; MB_BAENDER] {
    let mut g = [0.0; MB_BAENDER];
    for b in m.baender.iter().filter(|b| b.an && usize::from(b.platz) < MB_BAENDER) {
        let i = usize::from(b.platz);
        g[i] = if b.stumm { -100.0 } else { m.mix * (b.pegel_db + dyn_db[i]) };
    }
    g
}

/// Kurzfassung in der Geräte-Kette (OSY-118): direkt bedienbare Bänder und Parameter.
pub fn kurz(ui: &mut Ui, rect: Rect, m: &mut MbEinstellung, u: &Umfeld) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();
    let r = if rect.width() > super::KURZ_BREITE - 4.0 { rect.shrink2(vec2(theme::abstand::M, theme::abstand::XS)) } else { rect };
    if r.height() < 36.0 {
        return;
    }
    let id = Id::unique(("osynth-mb-kurz", u.plugin_id));
    let mut z = zustand(&ctx, u);
    z.gewaehlt.retain(|pl| usize::from(*pl) < MB_BAENDER && m.band(*pl).is_some());
    let gap = theme::abstand::S;
    let mit_bedienung = r.height() >= 116.0;

    // --- Kopfzeile: Modus, + Band, Lookahead, Bandzahl
    let kopf_h = if mit_bedienung { bedien::FELD_H } else { theme::FS_NEBEN + 2.0 };
    let kopf_r = Rect::from_min_size(r.min, vec2(r.width(), kopf_h));
    let kopf_hover = ui.interact(kopf_r, id.with("kopf"), Sense::hover());
    if mit_bedienung {
        let mut x = kopf_r.left();
        let mod_b = 104.0;
        let mod_r = Rect::from_min_size(pos2(x, kopf_r.top()), vec2(mod_b, bedien::FELD_H));
        if let Some(i) = bedien::auswahl(ui, mod_r, id.with("modus"), "Kette Modus", &MbModus::NAMEN, m.modus as usize) {
            aendern(&ctx, m, u, &kopf_hover, mp::MODUS, i as f64);
        }
        x += mod_b + gap;
        let add_b = 64.0;
        let add_r = Rect::from_min_size(pos2(x, kopf_r.top()), vec2(add_b, bedien::FELD_H));
        if bedien::schalter(ui, add_r, id.with("add"), "+ Band", "Kette Band hinzufügen", false).clicked() && m.freier_platz().is_some() {
            let f = [1000.0, 250.0, 4000.0, 80.0, 8000.0, 500.0]
                .into_iter()
                .find(|freq| m.baender.iter().all(|b| *freq < b.von_hz || *freq > b.bis_hz))
                .unwrap_or(1000.0);
            if let Some(platz) = band_anlegen_bei(&ctx, m, u, &kopf_hover, f, true) {
                z.gewaehlt = vec![platz];
            }
        }
        x += add_b + gap;
        let la_b = 84.0;
        let la_r = Rect::from_min_size(pos2(x, kopf_r.top()), vec2(la_b, bedien::FELD_H));
        k::auto_schalter(ui, la_r, id.with("lookahead"), "Lookahead", "Kette Lookahead", u, mp::LOOKAHEAD_AN, &mut m.lookahead_an);
        let text = match m.baender.len() {
            0 => "kein Band".to_string(),
            1 => "1 Band".to_string(),
            n => format!("{n} Bänder"),
        };
        p.text(pos2(kopf_r.right(), kopf_r.center().y), Align2::RIGHT_CENTER, text, theme::schrift(theme::FS_KLEIN), if u.umgangen { theme::t_3() } else { theme::t_2() });
    } else {
        let farbe = if u.umgangen { theme::t_3() } else { theme::t_hi() };
        let zeile = kopf_r.center().y;
        p.text(pos2(kopf_r.left(), zeile), Align2::LEFT_CENTER, m.modus.name(), theme::schrift_medium(theme::FS_NEBEN), farbe);
        let text = match m.baender.len() {
            0 => "kein Band".to_string(),
            1 => "1 Band".to_string(),
            n => format!("{n} Bänder"),
        };
        p.text(pos2(kopf_r.right(), zeile), Align2::RIGHT_CENTER, text, theme::schrift(theme::FS_KLEIN), if u.umgangen { theme::t_3() } else { theme::t_2() });
    }

    // --- Band-Feld
    let unten_h = if mit_bedienung { bedien::REGLER_H + gap } else { 0.0 };
    let feld = kurve::auf_pixel(Rect::from_min_max(pos2(r.left(), kopf_r.bottom() + gap), pos2(r.right(), (r.bottom() - unten_h).max(kopf_r.bottom() + gap + 20.0))), ppp);
    if feld.height() < 16.0 {
        zustand_setzen(&ctx, u, z);
        return;
    }
    let resp = ui.interact(feld, id.with("feld"), Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Multiband Bänder"));
    p.rect_filled(feld, theme::ecke_m(), theme::oled());
    malen::rahmen(&p, feld, theme::RADIUS_M, theme::oled_bezel());
    let a = Achsen::neu(feld, mp::FREQ_MIN, 22_000.0, BEREICH_DB, theme::abstand::XS, theme::abstand::XS);
    let pc = p.with_clip_rect(feld.intersect(p.clip_rect()));
    let null = a.y_von(0.0);
    widgets::linie_h(&pc, feld.left(), feld.right(), null, theme::OLED_GRID);

    let dyn_db = regelung(m, u);
    let g_anzeige = gezeigt(&ctx, u, m);
    let mk = super::fuer_kurve(&g_anzeige);
    let ordnung = geordnet(&mk);
    let erster = z.gewaehlt.last().copied();
    let mut band_bereiche: Vec<(u8, f32, f32)> = Vec::new();
    for b in &g_anzeige.baender {
        let i = usize::from(b.platz);
        let Some(o) = ordnung.get(i).copied().flatten() else { continue };
        let farbe = bandfarbe(b.platz);
        let x0 = if o.bauart.unten.is_none() { feld.left() } else { a.x_von(o.von) };
        let x1 = if o.bauart.oben.is_none() { feld.right() } else { a.x_von(o.bis) };
        band_bereiche.push((b.platz, x0, x1));
        let sel = erster == Some(b.platz);
        let aktiv = b.an && !u.umgangen;
        let deck = if !aktiv { 0.05 } else if sel { 0.24 } else { 0.13 };
        pc.rect_filled(Rect::from_min_max(pos2(x0, feld.top()), pos2(x1, feld.bottom())), 0.0, theme::deckend(farbe, deck));
        if sel {
            pc.rect_filled(Rect::from_min_max(pos2(x0, feld.top()), pos2(x1, feld.top() + 2.0)), 0.0, farbe);
        }
        for x in [x0, x1] {
            if x > feld.left() + 1.0 && x < feld.right() - 1.0 {
                widgets::linie_v(&pc, x, feld.top(), feld.bottom(), theme::deckend(farbe, if aktiv { 0.55 } else { 0.25 }));
            }
        }
        // Regelung im Augenblick als Balken von der Nulllinie
        let d = dyn_db[i];
        if d.abs() > 0.05 {
            let xm = 0.5 * (x0 + x1);
            let y = a.y_von(d).clamp(feld.top(), feld.bottom());
            let halb = ((x1 - x0) * 0.5 - 2.0).clamp(1.5, 5.0);
            pc.rect_filled(Rect::from_min_max(pos2(xm - halb, null.min(y)), pos2(xm + halb, null.max(y))), theme::ecke_s(), farbe);
        }
        // Band-Punkt auf der Pegelhöhe
        let xm = 0.5 * (x0 + x1);
        let yp = a.y_von(b.pegel_db).clamp(feld.top() + 5.0, feld.bottom() - 5.0);
        pc.circle_filled(pos2(xm, yp), if sel { 4.5 } else { 3.5 }, if aktiv { farbe } else { theme::t_3() });
    }
    // Kurve der Pegeländerung
    if !g_anzeige.baender.is_empty() {
        let g = gains(&g_anzeige, &dyn_db);
        let n = (feld.width() / 2.0).max(8.0) as usize;
        let punkte: Vec<Pos2> = (0..=n)
            .map(|i| {
                let x = feld.left() + feld.width() * i as f32 / n as f32;
                pos2(x, a.y_von(kurve_db(&mk, &g, a.f_von(x))).clamp(feld.top() - 2.0, feld.bottom() + 2.0))
            })
            .collect();
        kurve::linie(&pc, &punkte, theme::linie_stark(ppp), if u.umgangen { theme::t_3() } else { theme::t_hi() });
    }

    // Interaktion im Band-Feld: Klick wählt, Doppelklick ins Leere legt Band an, Ziehen stellt Pegel
    let treffer = |x: f32| band_bereiche.iter().find(|(_, x0, x1)| x >= *x0 && x <= *x1).map(|(pl, _, _)| *pl);
    if resp.clicked()
        && let Some(pos) = resp.interact_pointer_pos()
    {
        if let Some(pl) = treffer(pos.x) {
            z.gewaehlt = vec![pl];
        } else {
            z.gewaehlt.clear();
        }
    }
    if resp.double_clicked()
        && let Some(pos) = resp.interact_pointer_pos()
    {
        if treffer(pos.x).is_none() {
            if let Some(pl) = band_anlegen_bei(&ctx, m, u, &resp, a.f_von(pos.x), false) {
                z.gewaehlt = vec![pl];
            }
        } else {
            crate::eigen::oeffnen(&ctx, u.plugin_id);
        }
    }
    let zieh_id = id.with("pegel-zieh");
    if resp.drag_started()
        && let Some(pos) = resp.interact_pointer_pos()
        && let Some(pl) = treffer(pos.x)
    {
        z.gewaehlt = vec![pl];
        ctx.data_mut(|d| d.insert_temp(zieh_id, pl));
    }
    if resp.dragged()
        && let Some(pl) = ctx.data(|d| d.get_temp::<u8>(zieh_id))
        && let Some(pos) = ctx.pointer_latest_pos()
    {
        let db = zehntel(a.db_von(pos.y).clamp(-30.0, 30.0));
        aendern(&ctx, m, u, &resp, mp::band(pl, mp::PEGEL), db);
    }
    if resp.drag_stopped() {
        ctx.data_mut(|d| d.remove::<u8>(zieh_id));
    }
    let kontext_band = resp.interact_pointer_pos().and_then(|pos| treffer(pos.x)).or(erster);
    if let Some(pl) = kontext_band {
        let mut loeschen = false;
        resp.context_menu(|ui| {
            malen::menue_buendig(ui);
            let Some(b) = m.band(pl).cloned() else { return };
            if malen::menue_eintrag(ui, "Aktiv", if b.an { malen::HAKEN } else { "" }, true).clicked() {
                aendern(&ctx, m, u, &resp, mp::band(pl, mp::AN), if b.an { 0.0 } else { 1.0 });
                ui.close();
            }
            if malen::menue_eintrag(ui, "Solo", if b.solo { malen::HAKEN } else { "" }, true).clicked() {
                aendern(&ctx, m, u, &resp, mp::band(pl, mp::SOLO), if b.solo { 0.0 } else { 1.0 });
                ui.close();
            }
            if malen::menue_eintrag(ui, "Stumm", if b.stumm { malen::HAKEN } else { "" }, true).clicked() {
                aendern(&ctx, m, u, &resp, mp::band(pl, mp::STUMM), if b.stumm { 0.0 } else { 1.0 });
                ui.close();
            }
            malen::menue_trenner(ui);
            if malen::menue_eintrag(ui, "Band löschen", "", true).clicked() {
                loeschen = true;
                ui.close();
            }
        });
        if loeschen {
            m.band_entfernen(pl);
            z.gewaehlt.retain(|x| *x != pl);
        }
    }

    // --- Untere Bedienzeile (34 pt)
    if mit_bedienung {
        let lr = Rect::from_min_max(pos2(r.left(), feld.bottom() + gap), r.max);
        let feld_y = lr.center().y - bedien::FELD_H * 0.5;
        let gewaehlt = z.gewaehlt.last().copied().filter(|pl| usize::from(*pl) < MB_BAENDER && m.band(*pl).is_some());
        if let Some(pl) = gewaehlt
            && let Some(b) = m.band(pl).cloned()
        {
            let farbe = bandfarbe(pl);
            let kn_b = 24.0;
            let art_b = 46.0;
            let del_b = theme::H_S;
            let rechts_b = kn_b + 4.0 + kn_b + 4.0 + art_b + 4.0 + del_b + gap;
            let sp = ((lr.width() - rechts_b - 2.0 * gap) / 3.0).max(74.0);
            let mut x = lr.left();
            for (salt, name, hilfe, k_param, wert_now, zwei) in [
                ("schw", "Schwelle", "Kette Band Schwelle", mp::SCHWELLE, b.schwelle_db, false),
                ("ber", "Bereich", "Kette Band Bereich", mp::BEREICH, b.bereich_db, true),
                ("peg", "Pegel", "Kette Band Pegel", mp::PEGEL, b.pegel_db, true),
            ] {
                let pid = mp::band(pl, k_param);
                if let Some(bereich) = mp::bereich(pid) {
                    let rr = Rect::from_min_size(pos2(x, lr.top()), vec2(sp, bedien::REGLER_H));
                    let a_r = bedien::regler(
                        ui,
                        rr,
                        id.with((salt, pl)),
                        &bedien::ReglerDaten {
                            plugin_id: u.plugin_id,
                            param_id: pid,
                            name,
                            hilfe,
                            bereich,
                            modell: wert_now,
                            farbe,
                            zweipolig: zwei,
                            gedimmt: !b.an || u.umgangen,
                            ersatz: None,
                        },
                    );
                    if let Some(w) = a_r.neu {
                        setzen(m, pid, zehntel(w));
                    }
                }
                x += sp + gap;
            }
            let s_r = Rect::from_min_size(pos2(x, feld_y), vec2(kn_b, bedien::FELD_H));
            if bedien::schalter(ui, s_r, id.with(("solo", pl)), "S", "Kette Band Solo", b.solo).clicked() {
                aendern(&ctx, m, u, &resp, mp::band(pl, mp::SOLO), if b.solo { 0.0 } else { 1.0 });
            }
            x += kn_b + 4.0;
            let m_r = Rect::from_min_size(pos2(x, feld_y), vec2(kn_b, bedien::FELD_H));
            if bedien::schalter(ui, m_r, id.with(("stumm", pl)), "M", "Kette Band Stumm", b.stumm).clicked() {
                aendern(&ctx, m, u, &resp, mp::band(pl, mp::STUMM), if b.stumm { 0.0 } else { 1.0 });
            }
            x += kn_b + 4.0;
            let art_r = Rect::from_min_size(pos2(x, feld_y), vec2(art_b, bedien::FELD_H));
            let ist_exp = b.art == MbArt::Expansion;
            if bedien::schalter(ui, art_r, id.with(("art", pl)), if ist_exp { "Exp" } else { "Komp" }, "Kette Band Art", ist_exp).clicked() {
                let neu = if ist_exp { MbArt::Kompression } else { MbArt::Expansion };
                aendern(&ctx, m, u, &resp, mp::band(pl, mp::ART), neu as u8 as f64);
            }
            let del_r = Rect::from_center_size(pos2(lr.right() - del_b * 0.5, lr.center().y), vec2(del_b, del_b));
            if bedien::zeichen_knopf(ui, del_r, id.with(("del", pl)), bedien::Zeichen::Kreuz, "Kette Band löschen", theme::t_2()).clicked() {
                m.band_entfernen(pl);
                z.gewaehlt.retain(|x| *x != pl);
            }
        } else {
            let sp = ((lr.width() - 2.0 * gap) / 3.0).clamp(96.0, 140.0);
            let mut x = lr.left();
            for (salt, name, hilfe, pid, wert_now, zwei) in [
                ("ein", "Eingang", "Kette Eingang", mp::EINGANG, m.eingang_db, true),
                ("mix", "Mix", "Kette Mix", mp::MIX, m.mix, false),
                ("aus", "Ausgang", "Kette Ausgang", mp::AUSGANG, m.ausgang_db, true),
            ] {
                if let Some(bereich) = mp::bereich(pid) {
                    let rr = Rect::from_min_size(pos2(x, lr.top()), vec2(sp, bedien::REGLER_H));
                    let a_r = bedien::regler(
                        ui,
                        rr,
                        id.with(salt),
                        &bedien::ReglerDaten {
                            plugin_id: u.plugin_id,
                            param_id: pid,
                            name,
                            hilfe,
                            bereich,
                            modell: wert_now,
                            farbe: theme::knob_value(),
                            zweipolig: zwei,
                            gedimmt: u.umgangen,
                            ersatz: None,
                        },
                    );
                    if let Some(w) = a_r.neu {
                        setzen(m, pid, if pid == mp::MIX { w } else { zehntel(w) });
                    }
                }
                x += sp + gap;
            }
        }
    }

    if dyn_db.iter().any(|d| d.abs() > 0.02) {
        ui.ctx().request_repaint();
    }
    zustand_setzen(&ctx, u, z);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gains_mit_mix_und_stumm() {
        let mut m = MbEinstellung::default();
        m.band_anlegen(100.0, 400.0);
        m.band_anlegen(1000.0, 4000.0);
        m.band_anlegen(5000.0, 20_000.0);
        m.baender[0].pegel_db = -4.0;
        m.baender[1].stumm = true;
        m.baender[2].an = false;
        m.baender[2].pegel_db = 9.0;
        m.mix = 0.5;
        let mut d = [0.0; MB_BAENDER];
        d[0] = -2.0;
        assert_eq!(gains(&m, &d), [-3.0, -100.0, 0.0, 0.0, 0.0, 0.0]);
    }
}
