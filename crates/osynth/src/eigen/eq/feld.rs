//! Schwebendes Band-Bedienfeld des Kanal-EQ: unten im Display unter den gewählten Bändern,
//! mit Buckel über dem Gain-Regler (`aussehen-eq.md`, Abschnitt 4).
//!
//! Von links nach rechts: Ein/Aus, Form, Flanke, FREQ, GAIN mit dem Ring für den dynamischen
//! Bereich, Q, voriges und nächstes Band mit der Bandnummer, Löschen, Kanal, Teilen. Bei
//! dynamischen Bändern sitzen im Buckel „Dynamik löschen“ und „aufklappen“; aufgeklappt schiebt
//! sich der Dynamikteil zwischen GAIN und Q: Schwelle (oben „A“ für automatisch), Quelle,
//! Attack, Release. Zuklappen stellt Schwelle, Attack und Release auf Automatik zurück.
//!
//! **Vorbereitete Stellen** (im Vorbild vorhanden, hier noch ohne Rechenkern und deshalb nicht
//! gezeichnet; Lage in Punkten ab der linken oberen Ecke des Felds):
//! Form und Flanke kommen aus dem Modell (`EqTyp::flanken`, Steilwand als letzte Stufe bei
//! Hoch- und Tiefpass); Q wird in der Zählung der Programmeinstellung gezeigt und getippt
//! ([`super::guete_zaehlung`]).
//!
//! * Kopplung von Gain und Q: Schalter bei (275, 16) → [`KOPPLUNG`]
//! * Dynamik umgehen: Symbol im Buckel bei x 192; spektrale Dynamik: Symbol im Buckel bei x 220
//!   → [`BUCKEL_X`]
//! * Dynamikteil: Abhören des Auslösesignals bei (342, −12), Auslösebereich „Band/Frei“ bei
//!   (309 … 366, 10 … 27), Pegel des Auslösesignals im Schwellen-Schieber
//!   ([`vorbild::schieber_senkrecht`] nimmt ihn schon entgegen)
//! * Band abhören (Solo): Kopfhörer in der Parameteranzeige am Punkt
use super::anzeige::Plan;
use super::{
    PAL, Zustand, aendern, art_setzen, band_teilen, bandfarbe, flanke_setzen, flanke_stelle, flanke_text, flanken_stufen, form_zeichen, formen_fuer, gueltig, guete_bereich, guete_zaehlung, kanal_zeichen,
    kanalfarbe, lesen, zehntel, zustand, zustand_setzen,
};
use crate::eigen::bedien;
use crate::eigen::vorbild::{self, Buckelfeld, ReglerBild, Symbol, Vorsatz, deck, hex};
use crate::eigen::Umfeld;
use crate::malen;
use crate::theme;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use osynth_modell::{DynQuelle, EqBand, EqEinstellung, EqKanal, eq_param};

/// Größe des Felds ohne Buckel
pub(crate) const BREITE: f32 = 441.0;
pub(crate) const HOEHE: f32 = 91.0;
/// zusätzliche Breite mit aufgeklapptem Dynamikteil
pub(crate) const DYN_BREITE: f32 = 134.0;
/// Abstand der flachen Unterkante zur Fußleiste (der Buckel nach unten reicht 7 Punkte tiefer)
const UEBER_FUSS: f32 = 39.0;
/// Farbe der Wertbögen, wenn mehrere Bänder gewählt sind
const MEHRERE: Color32 = hex(0xc09112);
/// Lage der vier Symbole im Buckel (x ab linker Feldkante): Dynamik löschen, umgehen, spektral, aufklappen
pub(crate) const BUCKEL_X: [f32; 4] = [168.0, 192.0, 220.0, 248.0];
/// Lage des Schalters für die Kopplung von Gain und Q (noch ohne Rechenkern)
#[allow(dead_code)]
pub(crate) const KOPPLUNG: Pos2 = pos2(275.0, 16.0);

fn feld_id(u: &Umfeld) -> Id {
    Id::unique(("osynth-eq-feld", u.plugin_id))
}

/// Ist der Dynamikteil für dieses Band aufgeklappt? Auch dann, wenn Schwelle, Attack oder
/// Release nicht auf Automatik stehen (sonst wären wirksame Einstellungen unsichtbar).
fn dynamik_offen(z: &Zustand, b: &EqBand) -> bool {
    let standard = EqBand::neu(0, 1000.0);
    b.dynamisch() && (z.dyn_offen & (1 << b.platz) != 0 || !b.schwelle_auto || b.attack_ms != standard.attack_ms || b.release_ms != standard.release_ms)
}

/// Fläche des Felds für die gewählten Bänder (für Bilder und Tests: Wo liegt es?).
pub(crate) fn lage(plan: &Plan, e: &EqEinstellung, z: &Zustand) -> Option<Buckelfeld> {
    let platz = *z.gewaehlt.last()?;
    let b = e.band(platz)?;
    let offen = z.gewaehlt.len() == 1 && dynamik_offen(z, b);
    let breite = (BREITE + if offen { DYN_BREITE } else { 0.0 }).min(plan.kurven_rechts - plan.display.left() - 16.0);
    let xs: Vec<f32> = z.gewaehlt.iter().filter_map(|p| e.band(*p)).map(|b| plan.a.x_von(b.frequenz)).collect();
    let mitte = xs.iter().sum::<f32>() / xs.len().max(1) as f32;
    let links = (mitte - breite * 0.5).clamp(plan.display.left() + 8.0, (plan.kurven_rechts - 8.0 - breite).max(plan.display.left() + 8.0));
    let oben = plan.display.bottom() - UEBER_FUSS - HOEHE;
    let rect = crate::eigen::kurve::auf_pixel(Rect::from_min_size(pos2(links, oben), vec2(breite, HOEHE)), 1.0);
    let (buckel_x, halb) = if offen { (rect.left() + 221.0 + DYN_BREITE * 0.5, 285.0) } else { (rect.left() + 221.0, 222.0) };
    Some(Buckelfeld { rect, buckel_x, halb, oben: 25.0, unten: 7.0, radius: 12.0 })
}

pub(crate) fn bedienfeld(ui: &mut Ui, plan: &Plan, e: &mut EqEinstellung, u: &Umfeld) {
    use eq_param::*;
    let ctx = ui.ctx().clone();
    let mut z = zustand(&ctx, u);
    let Some(platz) = z.gewaehlt.last().copied() else { return };
    let Some(b) = e.band(platz).cloned() else { return };
    let Some(feld) = lage(plan, e, &z) else { return };
    let mehrere = z.gewaehlt.len() > 1;
    let ziele = z.gewaehlt.clone();
    let offen = !mehrere && dynamik_offen(&z, &b);
    let kid = feld_id(u);
    // das Feld fängt Klicks und Ziehen ab, damit darunter nichts ausgewählt, angelegt oder
    // aufgezogen wird (egui reicht Ziehen sonst an das Display unter den Knöpfen durch)
    ui.interact(feld.huelle(), kid, Sense::click_and_drag());
    let p = ui.painter().clone();
    let farbe = if mehrere { MEHRERE } else { bandfarbe(platz) };
    vorbild::buckelfeld(&p, &PAL, &feld, farbe);
    let o = feld.rect.min;
    let at = |x: f32, y: f32| pos2(o.x + x, o.y + y);
    // alles rechts vom Gain rückt mit aufgeklapptem Dynamikteil nach rechts
    let s = if offen { DYN_BREITE } else { 0.0 };
    let naht = ui.interact(Rect::from_min_size(o, Vec2::splat(1.0)), kid.with("naht"), Sense::hover());

    // --- Ein/Aus
    let hilfe = if b.an { "Band ausschalten" } else { "Band einschalten" };
    let an = vorbild::symbolknopf(ui, &PAL, kid.with("an"), Rect::from_center_size(at(14.0, 12.0), Vec2::splat(19.0)), Symbol::Ein, hilfe, (!b.an).then_some(PAL.rot_hell), true);
    if an.clicked() {
        for zp in &ziele {
            aendern(&ctx, e, u, &an, band(*zp, AN), if b.an { 0.0 } else { 1.0 });
        }
    }

    // --- Form und Flanke
    let form_r = Rect::from_min_max(at(4.0, 35.0), at(85.0, 58.0));
    let form_name = format!("Art: {}", b.typ.name());
    let fr = vorbild::textknopf(ui, &PAL, kid.with("art"), form_r, Vorsatz::Zug(form_zeichen(b.typ)), b.typ.name(), &form_name, false);
    let mut neue_art = None;
    egui::Popup::menu(&fr).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(170.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(170.0 - theme::abstand::L);
        malen::menue_titel(ui, "Art");
        for t in formen_fuer(&b) {
            if bedien::eintrag(ui, t.name(), t == b.typ).clicked() {
                neue_art = Some(t);
                ui.close();
            }
        }
    });
    if let Some(t) = neue_art {
        for zp in &ziele {
            art_setzen(&ctx, e, u, &fr, *zp, t);
        }
    }
    let stufen = flanken_stufen(b.typ);
    if mehrere && ziele.iter().filter_map(|zp| e.band(*zp)).any(|x| x.typ != b.typ || flanke_text(x) != flanke_text(&b)) {
        p.text(at(45.0, 71.0), Align2::CENTER_CENTER, "(mehrere)", theme::schrift_medium(theme::FS_NEBEN), hex(0x908e92));
    } else if !stufen.is_empty() {
        // Flanke als Text unter der Form; Hoch- und Tiefpass haben als letzte Stufe die Steilwand
        let text = flanke_text(&b);
        let name = format!("Flanke: {text}");
        let jetzt = flanke_stelle(&b);
        let fl = vorbild::textlink(ui, &PAL, kid.with("flanke"), at(45.0, 71.0), Align2::CENTER_CENTER, &text, &name, hex(0x908e92), true);
        let mut neu = None;
        egui::Popup::menu(&fl).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(150.0).show(|ui| {
            malen::menue_buendig(ui);
            ui.set_min_width(150.0 - theme::abstand::L);
            malen::menue_titel(ui, "Flanke");
            for (i, (stufe, _, _)) in stufen.iter().enumerate() {
                if bedien::eintrag(ui, stufe, i == jetzt).clicked() {
                    neu = Some(i);
                    ui.close();
                }
            }
        });
        if let Some(i) = neu {
            for zp in &ziele {
                flanke_setzen(&ctx, e, u, &fl, *zp, stufen[i].1, stufen[i].2);
            }
        }
    }

    // --- Regler: FREQ, GAIN mit Ring, Q
    let mut tab_von: Option<u32> = None;
    let mut regler = |ui: &mut Ui, e: &mut EqEinstellung, k: u32, mitte: Pos2, d: f32, titel: &str, titel_y: f32, ab_mitte: bool, gedimmt: bool| {
        let pid = band(platz, k);
        let bereich = eq_param::bereich(pid).expect("Band-Parameter");
        let modell = lesen(e, pid);
        let gezeigt = crate::eigen::zeigen(&ctx, u.plugin_id, pid, bereich.normiert(modell));
        let name = eq_param::name(pid).unwrap_or_default();
        let mut bild = ReglerBild::neu(mitte, d, farbe).gedimmt(gedimmt);
        bild.ab_mitte = ab_mitte;
        let rid = kid.with(("regler", k));
        let zahl = rid.with("zahl");
        let (resp, neu) = vorbild::regler_flach(ui, &PAL, rid, &bild, &name, modell, gezeigt, bereich.normiert(bereich.standard));
        ui.painter().text(pos2(mitte.x, o.y + titel_y), Align2::CENTER_CENTER, titel, theme::schrift_medium(theme::FS_NEBEN), if gedimmt { PAL.text_aus } else { PAL.text_hell });
        if resp.changed() && !gedimmt {
            crate::eigen::bedient(&ctx, &resp, u.plugin_id, pid, gezeigt, neu);
            let fein = ui.input(|i| i.modifiers.shift);
            let w = match k {
                FREQUENZ => gueltig(bereich.wert(neu), if fein { 5 } else { 4 }),
                GAIN | DYNAMIK => {
                    if fein {
                        (bereich.wert(neu) * 100.0).round() / 100.0
                    } else {
                        zehntel(bereich.wert(neu))
                    }
                }
                Q => gueltig(bereich.wert(neu), 3),
                _ => bereich.wert(neu),
            };
            // mehrere Bänder: Frequenz und Q im Verhältnis, Gain um denselben Betrag
            for zp in &ziele {
                let zid = band(*zp, k);
                let alt = lesen(e, zid);
                let ziel = if *zp == platz {
                    w
                } else if k == GAIN {
                    alt + (w - modell)
                } else {
                    alt * w / modell.max(1e-9)
                };
                aendern(&ctx, e, u, &resp, zid, ziel);
            }
        }
        // Q wird in der gewählten Zählung gezeigt und getippt, innen gilt die eigene
        let zaehlung = guete_zaehlung(&ctx);
        let (anzeige_bereich, faktor) = if k == Q { (guete_bereich(zaehlung), zaehlung.faktor()) } else { (bereich, 1.0) };
        // Doppelklick: Wert eintippen; das Feld liegt auf dem Regler
        if resp.double_clicked() && !gedimmt {
            bedien::eingabe_starten(&ctx, zahl, &bedien::eingabe_text(modell * faktor, &anzeige_bereich));
        }
        if bedien::eingabe_bei(&ctx, zahl) {
            let fr = Rect::from_center_size(mitte, vec2(60.0, 20.0));
            let fa = bedien::zahlenfeld(ui, fr, zahl, &name, &anzeige_bereich.text(modell * faktor), modell * faktor, &anzeige_bereich, PAL.text_hell);
            if let Some(w) = fa.wert {
                aendern(&ctx, e, u, &resp, pid, w / faktor);
            }
            if fa.tab {
                tab_von = Some(k);
            }
        } else if (resp.hovered() || resp.dragged()) && !gedimmt {
            let wert = lesen(e, pid);
            let text = anzeige_bereich.text(wert * faktor);
            let note = super::klavier::notenname(wert);
            let zeilen: Vec<&str> = if k == FREQUENZ { vec![&name, &text, &note] } else { vec![&name, &text] };
            vorbild::wertfeld(ui, &PAL, pos2(mitte.x, feld.rect.bottom() + 14.0), &zeilen);
        }
        resp
    };
    regler(ui, e, FREQUENZ, at(132.0, 40.0), 54.0, "FREQ", 81.0, false, false);

    // Ring für den dynamischen Bereich (unter dem Gain-Regler, damit dessen Kappe oben liegt)
    let gain_m = at(221.0, 37.0);
    let gb = eq_param::bereich(band(platz, GAIN)).expect("Gain");
    if b.typ.kann_dynamik() && !mehrere {
        let rr = ui.interact(Rect::from_center_size(gain_m, Vec2::splat(88.0)), kid.with("ring"), Sense::click_and_drag());
        let name = eq_param::name(band(platz, DYNAMIK)).unwrap_or_default();
        rr.widget_info(|| egui::WidgetInfo::slider(true, b.dynamik_db, &name));
        if rr.dragged() {
            let fein = ui.input(|i| i.modifiers.shift);
            let rid = kid.with("ring-roh");
            let mut roh: f64 = if rr.drag_started() { b.dynamik_db } else { ctx.data(|d| d.get_temp(rid)).unwrap_or(b.dynamik_db) };
            roh = (roh - rr.drag_delta().y as f64 * if fein { 0.03 } else { 0.3 }).clamp(-GAIN_MAX, GAIN_MAX);
            ctx.data_mut(|d| d.insert_temp(rid, roh));
            aendern(&ctx, e, u, &rr, band(platz, DYNAMIK), zehntel(roh));
        }
        if rr.clicked() && ui.input(|i| i.modifiers.command) {
            aendern(&ctx, e, u, &rr, band(platz, DYNAMIK), 0.0);
        }
        if rr.hovered() || rr.dragged() {
            ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
            let text = if b.dynamisch() { gb.text(lesen(e, band(platz, DYNAMIK))) } else { "ziehen macht das Band dynamisch".to_string() };
            vorbild::wertfeld(ui, &PAL, pos2(gain_m.x, feld.rect.bottom() + 14.0), &[&name, &text]);
        }
    }
    let jetzt_b = e.band(platz).cloned().unwrap_or(b.clone());
    let (ring, jetzt) = if jetzt_b.dynamisch() {
        let a = gb.normiert(jetzt_b.gain_db) as f32;
        let ziel = gb.normiert(jetzt_b.gain_db + jetzt_b.dynamik_db) as f32;
        let dj = u.geteilt.map(|t| t.anzeige.band_dyn_db[platz as usize % t.anzeige.band_dyn_db.len()].lesen() as f64).unwrap_or(0.0);
        (Some((a, ziel)), (dj.abs() > 0.02).then(|| gb.normiert(jetzt_b.gain_db + dj) as f32))
    } else {
        (None, None)
    };
    vorbild::bereichsring(&p, &PAL, gain_m, 86.0, 9.0, ring, jetzt);
    regler(ui, e, GAIN, gain_m, 64.0, "GAIN", 85.0, true, !b.typ.hat_gain());

    // --- Buckel: Mittenmarke oder die Symbole der Dynamik
    let klein = theme::schrift(theme::FS_MIKRO);
    if jetzt_b.dynamisch() {
        if vorbild::symbolknopf(ui, &PAL, kid.with("dyn-weg"), Rect::from_center_size(at(BUCKEL_X[0], -9.0), Vec2::splat(17.0)), Symbol::Kreuz, "Dynamik löschen: Das Band wird wieder statisch", None, false).clicked() {
            for zp in &ziele {
                aendern(&ctx, e, u, &naht, band(*zp, DYNAMIK), 0.0);
                z.dyn_offen &= !(1 << *zp);
            }
        }
        if !offen && !mehrere {
            let x = BUCKEL_X[3];
            if vorbild::symbolknopf(ui, &PAL, kid.with("dyn-auf"), Rect::from_center_size(at(x, -9.0), Vec2::splat(17.0)), Symbol::DoppelRechts, "Dynamik aufklappen", None, false).clicked() {
                z.dyn_offen |= 1 << platz;
            }
        }
    } else if !mehrere {
        p.text(at(221.0, -14.0), Align2::CENTER_CENTER, "0 dB", klein.clone(), PAL.mikro);
        p.line_segment([at(221.0, -8.0), at(221.0, -5.0)], Stroke::new(1.0, PAL.mikro));
    }

    // --- Dynamikteil zwischen GAIN und Q
    if offen {
        let teil = Rect::from_min_max(at(270.0, 1.0), at(270.0 + DYN_BREITE - 20.0, HOEHE - 1.0));
        p.rect_filled(teil, 8.0, deck(hex(0xffffff), 0.022));
        if vorbild::symbolknopf(ui, &PAL, kid.with("dyn-zu"), Rect::from_center_size(at(257.0, -9.0), Vec2::splat(17.0)), Symbol::DoppelLinks, "Dynamik zuklappen: Schwelle, Attack und Release wieder automatisch", None, false).clicked() {
            let standard = EqBand::neu(0, 1000.0);
            aendern(&ctx, e, u, &naht, band(platz, SCHWELLE_AUTO), 1.0);
            aendern(&ctx, e, u, &naht, band(platz, ATTACK), standard.attack_ms);
            aendern(&ctx, e, u, &naht, band(platz, RELEASE), standard.release_ms);
            z.dyn_offen &= !(1 << platz);
        }
        // Schwelle: senkrechter Schieber, oben „A“ für automatisch
        let sb = eq_param::bereich(band(platz, SCHWELLE)).expect("Schwelle");
        let sr = Rect::from_min_max(at(280.0, -2.0), at(287.0, 86.0));
        let auto = jetzt_b.schwelle_auto;
        let sname = eq_param::name(band(platz, SCHWELLE)).unwrap_or_default();
        let wert = if auto { 1.0 } else { sb.normiert(jetzt_b.schwelle_db) };
        let (resp, neu) = vorbild::schieber_senkrecht(ui, &PAL, kid.with("schwelle"), sr, &sname, jetzt_b.schwelle_db, wert, None, (hex(0x638e06), hex(0xd98a1c)));
        if resp.changed() {
            aendern(&ctx, e, u, &resp, band(platz, SCHWELLE_AUTO), 0.0);
            aendern(&ctx, e, u, &resp, band(platz, SCHWELLE), zehntel(sb.wert(neu)));
        }
        if resp.hovered() || resp.dragged() {
            let text = if lesen(e, band(platz, SCHWELLE_AUTO)) >= 0.5 { "automatisch".to_string() } else { sb.text(lesen(e, band(platz, SCHWELLE))) };
            vorbild::wertfeld(ui, &PAL, pos2(sr.center().x, feld.rect.bottom() + 14.0), &[&sname, &text]);
        }
        let ar = Rect::from_center_size(at(283.5, -13.0), vec2(20.0, 13.0));
        let aresp = ui.interact(ar, kid.with("auto"), Sense::click());
        aresp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, auto, "Schwelle automatisch"));
        p.rect_filled(ar, 3.0, if auto { hex(0x6b6570) } else if aresp.hovered() { hex(0x5a5460) } else { hex(0x4a454e) });
        p.text(ar.center(), Align2::CENTER_CENTER, "A", theme::schrift_semibold(theme::FS_KLEIN), if auto { hex(0xffffff) } else { PAL.text_matt });
        if aresp.clicked() {
            aendern(&ctx, e, u, &aresp, band(platz, SCHWELLE_AUTO), if auto { 0.0 } else { 1.0 });
        }
        aresp.on_hover_text(format!("Schwelle automatisch: {} dB unter dem Durchschnittspegel im Band", theme::zahl(osynth_geraete::eq::dynamik::AUTO_SCHWELLE_ABSTAND_DB, 0)));
        // Quelle: eigenes Signal oder Sidechain
        let sc = jetzt_b.dyn_quelle == DynQuelle::Sidechain;
        let hilfe = if sc { "Dynamik hört auf die Sidechain" } else { "Dynamik hört auf das eigene Signal" };
        let qr = vorbild::symbolknopf(ui, &PAL, kid.with("quelle"), Rect::from_center_size(at(312.0, -11.0), Vec2::splat(17.0)), Symbol::Extern, hilfe, sc.then_some(PAL.akzent), false);
        if qr.clicked() {
            aendern(&ctx, e, u, &qr, band(platz, DYN_QUELLE), if sc { 0.0 } else { 1.0 });
        }
        if sc && !u.sidechain_gewaehlt {
            qr.on_hover_text("Am Gerät ist keine Sidechain-Quelle gewählt (oben „Sidechain“): Das Band hört auf das eigene Signal.");
        }
        let r1 = regler(ui, e, ATTACK, at(320.0, 50.0), 33.0, "A", 80.0, false, false);
        let r2 = regler(ui, e, RELEASE, at(366.0, 50.0), 33.0, "R", 80.0, false, false);
        let _ = (r1, r2);
    }

    // --- Q mit Mittenmarke (der Wert in der Mitte des Reglerwegs, in der gewählten Zählung).
    // Ohne Wirkung: Kippe und flache Kippe, und Filter erster Ordnung (6 dB/Okt).
    let ohne_q = !b.typ.hat_guete() || (b.typ.hat_flanke() && b.wirksame_flanke() == 6) || b.ist_steilwand();
    let zaehlung = guete_zaehlung(&ctx);
    let marke = theme::zahl(zaehlung.anzeige(1.0), 2);
    let marke = marke.trim_end_matches('0').trim_end_matches(',');
    p.text(at(310.0 + s, 5.0), Align2::CENTER_CENTER, marke, klein, PAL.mikro);
    regler(ui, e, Q, at(310.0 + s, 40.0), 54.0, "Q", 81.0, true, ohne_q);
    if let Some(k) = tab_von {
        // Tab im Zahlenfeld: reihum zum nächsten Regler
        let mut kette = vec![FREQUENZ];
        if b.typ.hat_gain() {
            kette.push(GAIN);
        }
        if !ohne_q {
            kette.push(Q);
        }
        let naechster = kette[(kette.iter().position(|x| *x == k).map(|i| i + 1).unwrap_or(0)) % kette.len()];
        let pid = band(platz, naechster);
        let (wert, bereich) = if naechster == Q { (zaehlung.anzeige(lesen(e, pid)), guete_bereich(zaehlung)) } else { (lesen(e, pid), eq_param::bereich(pid).expect("Band-Parameter")) };
        bedien::eingabe_starten(&ctx, kid.with(("regler", naechster)).with("zahl"), &bedien::eingabe_text(wert, &bereich));
    }

    // --- voriges und nächstes Band, Nummer, Löschen
    let plaetze: Vec<u8> = e.baender.iter().map(|x| x.platz).collect();
    let stelle = plaetze.iter().position(|x| *x == platz).unwrap_or(0);
    let mut wechsel = None;
    if vorbild::symbolknopf(ui, &PAL, kid.with("vor"), Rect::from_center_size(at(368.0 + s, 12.0), vec2(14.0, 18.0)), Symbol::PfeilLinks, "Voriges Band", Some(PAL.mikro), false).clicked() && !plaetze.is_empty() {
        wechsel = Some(plaetze[(stelle + plaetze.len() - 1) % plaetze.len()]);
    }
    p.text(at(383.0 + s, 12.0), Align2::CENTER_CENTER, if mehrere { "#".to_string() } else { format!("{}", platz + 1) }, theme::schrift_medium(theme::FS_NEBEN), PAL.text_matt);
    if vorbild::symbolknopf(ui, &PAL, kid.with("nach"), Rect::from_center_size(at(398.0 + s, 12.0), vec2(14.0, 18.0)), Symbol::PfeilRechts, "Nächstes Band", Some(PAL.mikro), false).clicked() && !plaetze.is_empty() {
        wechsel = Some(plaetze[(stelle + 1) % plaetze.len()]);
    }
    let loeschen = vorbild::symbolknopf(ui, &PAL, kid.with("loeschen"), Rect::from_center_size(at(427.0 + s, 12.0), Vec2::splat(20.0)), Symbol::Kreuz, "Band löschen", Some(PAL.text), true).clicked();

    // --- Kanal und Teilen
    let kanal_r = Rect::from_min_max(at(352.0 + s, 35.0), at(438.0 + s, 58.0));
    let kanal_name = format!("Kanal: {}", b.kanal.name());
    let kr = vorbild::textknopf(ui, &PAL, kid.with("kanal"), kanal_r, Vorsatz::SymbolPunkt(kanal_zeichen(b.kanal), kanalfarbe(b.kanal)), b.kanal.name(), &kanal_name, false);
    let mut neuer_kanal = None;
    egui::Popup::menu(&kr).frame(malen::menue_rahmen().fill(hex(0x28272f))).gap(theme::abstand::XS).width(132.0).show(|ui| {
        malen::menue_buendig(ui);
        for (i, k) in EqKanal::ALLE.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(120.0, 22.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *k == b.kanal, k.name()));
            let aktiv = resp.hovered() || *k == b.kanal;
            let f = if aktiv { hex(0xffffff) } else { hex(0x939199) };
            if resp.hovered() {
                ui.painter().rect_filled(r, 4.0, hex(0x34333c));
            }
            vorbild::symbol(ui.painter(), kanal_zeichen(*k), pos2(r.left() + 17.0, r.center().y), 13.0, f);
            ui.painter().circle_filled(pos2(r.left() + 39.0, r.center().y), 2.8, kanalfarbe(*k));
            ui.painter().text(pos2(r.left() + 50.0, r.center().y), Align2::LEFT_CENTER, k.name(), theme::schrift(theme::FS_TEXT), f);
            if i + 1 < EqKanal::ALLE.len() {
                ui.painter().line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, hex(0x1c1b23)));
            }
            if resp.clicked() {
                neuer_kanal = Some(i);
                ui.close();
            }
        }
    });
    if let Some(i) = neuer_kanal {
        for zp in &ziele {
            aendern(&ctx, e, u, &kr, band(*zp, KANAL), i as f64);
        }
    }
    let teilen = vorbild::symbolknopf(ui, &PAL, kid.with("teilen"), Rect::from_center_size(at(399.0 + s, 73.0), Vec2::splat(18.0)), Symbol::Schere, "Band teilen: eines für links, eines für rechts", None, false).clicked();

    if teilen {
        let mut neu = Vec::new();
        for zp in &ziele {
            neu.push(*zp);
            neu.extend(band_teilen(e, *zp));
        }
        z.gewaehlt = neu;
    }
    if let Some(w) = wechsel {
        z.gewaehlt = vec![w];
    }
    if loeschen {
        for zp in &ziele {
            e.band_entfernen(*zp);
        }
        z.gewaehlt.clear();
    }
    // nicht dynamische Bänder haben nichts aufgeklappt (sonst klappt es beim nächsten Mal von selbst auf)
    if !e.band(platz).is_some_and(|x| x.dynamisch()) {
        z.dyn_offen &= !(1 << platz);
    }
    zustand_setzen(&ctx, u, z);
}
