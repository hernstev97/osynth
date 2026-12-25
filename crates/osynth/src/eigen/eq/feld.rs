//! Schwebendes Band-Bedienfeld des Kanal-EQ: unten im Display unter den gewählten Bändern,
//! mit Buckel über dem Gain-Regler (`aussehen-eq.md`, Abschnitt 4).
//!
//! Von links nach rechts: Ein/Aus, Form, Flanke, FREQ, GAIN mit dem Ring für den dynamischen
//! Bereich, Q, voriges und nächstes Band mit der Bandnummer, Löschen, Kanal, Teilen. Bei
//! dynamischen Bändern sitzen im Buckel „Dynamik löschen“ und „aufklappen“; aufgeklappt schiebt
//! sich der Dynamikteil zwischen GAIN und Q: Schwelle (oben „A“ für automatisch), Quelle,
//! Attack, Release. Zuklappen stellt Schwelle, Attack und Release auf Automatik zurück.
//!
//! Form und Flanke kommen aus dem Modell (`EqTyp::flanken`, Steilwand als letzte Stufe bei
//! Hoch- und Tiefpass); Q wird in der Zählung der Programmeinstellung gezeigt und getippt
//! ([`super::guete_zaehlung`]).
//!
//! **Dynamik nach Q2:** Ein Band, das dynamisch wird, bekommt den Modus „Band“. Im Buckel
//! schaltet das Balkensymbol auf „Spektral“; ein Band im alten Modus „Klassisch“ zeigt dort die
//! Wahl des Modus. Im Dynamikteil stehen Attack und Release in Prozent (50 % = von selbst;
//! „Klassisch“: Millisekunden), der Auslöser „Band/Frei“ mit der Linie über dem Feld
//! ([`ausloeser_linie`]), die Quelle, der Kopfhörer zum Abhören des Auslösers und im spektralen
//! Modus Dichte und Neigung.
//!
//! **Weggelassen, weil der Rechenkern es nicht hergibt:** Kopplung von Gain und Q (im Vorbild
//! der Schalter bei (275, 16)).
//!
//! **Aus dem Rechenkern gelesen** (`Anzeige::eq`, gefüllt, solange das Fenster offen ist): der
//! Pegel am Auslöser und die wirksame Schwelle für den Schwellen-Schieber ([`pegel_im_schieber`]).
use super::anzeige::Plan;
use super::{
    PAL, Zustand, abhoeren_wuenschen, aendern, art_setzen, band_teilen, bandfarbe, dynamik_setzen, flanke_setzen, flanke_stelle, flanke_text, flanken_stufen, form_zeichen, formen_fuer, gueltig, guete_bereich,
    guete_innen, guete_zaehlung, guete_zeigen, kanal_zeichen, kanalfarbe, lesen, setzen, zehntel, zustand, zustand_setzen,
};
use crate::eigen::bedien;
use crate::eigen::vorbild::{self, Buckelfeld, ReglerBild, Symbol, Vorsatz, deck, hex};
use crate::eigen::Umfeld;
use crate::malen;
use crate::theme;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use osynth_geraete::eq::anzeige::KEIN_PEGEL_DB;
use osynth_geraete::eq::{Abhoeren, abhoeren_code};
use osynth_modell::{DynAusloeser, DynModus, DynQuelle, EQ_BAENDER, EqBand, EqEinstellung, EqKanal, eq_param};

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

fn feld_id(u: &Umfeld) -> Id {
    Id::unique(("osynth-eq-feld", u.plugin_id))
}

/// Steht alles im Dynamikteil auf Automatik? Schwelle automatisch, Attack und Release in der
/// Mitte (im Modus „Klassisch“: auf den Werkswerten in Millisekunden), Auslöser „Band“ am
/// eigenen Signal, Dichte in der Mitte, Neigung an.
pub(crate) fn dynamik_automatisch(b: &EqBand) -> bool {
    let standard = EqBand::neu(0, 1000.0);
    let zeiten = if b.dyn_modus == DynModus::Klassisch { b.attack_ms == standard.attack_ms && b.release_ms == standard.release_ms } else { b.dyn_attack == 0.5 && b.dyn_release == 0.5 };
    b.schwelle_auto && zeiten && b.dyn_ausloeser == DynAusloeser::Band && b.dyn_quelle == DynQuelle::Eigen && b.spektral_dichte == 0.5 && b.spektral_neigung
}

/// Dynamikteil auf Automatik stellen (Zuklappen): Was man nicht sieht, wirkt nicht.
fn dynamik_auf_automatik(ctx: &egui::Context, e: &mut EqEinstellung, u: &Umfeld, resp: &egui::Response, platz: u8) {
    use eq_param::*;
    let standard = EqBand::neu(0, 1000.0);
    aendern(ctx, e, u, resp, band(platz, SCHWELLE_AUTO), 1.0);
    aendern(ctx, e, u, resp, band(platz, ATTACK), standard.attack_ms);
    aendern(ctx, e, u, resp, band(platz, RELEASE), standard.release_ms);
    aendern(ctx, e, u, resp, band(platz, DYN_QUELLE), 0.0);
    aendern(ctx, e, u, resp, band_ext(platz, DYN_ATTACK), 0.5);
    aendern(ctx, e, u, resp, band_ext(platz, DYN_RELEASE), 0.5);
    aendern(ctx, e, u, resp, band_ext(platz, DYN_AUSLOESER), 0.0);
    aendern(ctx, e, u, resp, band_ext(platz, SPEKTRAL_DICHTE), 0.5);
    aendern(ctx, e, u, resp, band_ext(platz, SPEKTRAL_NEIGUNG), 1.0);
}

/// Ist der Dynamikteil für dieses Band aufgeklappt? Auch dann, wenn etwas darin nicht auf
/// Automatik steht (sonst wären wirksame Einstellungen unsichtbar).
fn dynamik_offen(z: &Zustand, b: &EqBand) -> bool {
    let Some(bit) = 1u32.checked_shl(u32::from(b.platz)) else { return false };
    usize::from(b.platz) < EQ_BAENDER && b.dynamisch() && (z.dyn_offen & bit != 0 || !dynamik_automatisch(b))
}

/// Fläche des Felds für die gewählten Bänder (für Bilder und Tests: Wo liegt es?).
pub(crate) fn lage(plan: &Plan, e: &EqEinstellung, z: &Zustand) -> Option<Buckelfeld> {
    let platz = *z.gewaehlt.last()?;
    if usize::from(platz) >= EQ_BAENDER {
        return None;
    }
    let b = e.band(platz)?;
    let offen = z.gewaehlt.len() == 1 && dynamik_offen(z, b);
    let breite = (BREITE + if offen { DYN_BREITE } else { 0.0 }).min(plan.kurven_rechts - plan.display.left() - 16.0);
    let xs: Vec<f32> = z.gewaehlt.iter().filter_map(|p| e.band(*p)).map(|b| plan.a.x_von(b.frequenz)).collect();
    let mitte = xs.iter().sum::<f32>() / xs.len().max(1) as f32;
    let links = (mitte - breite * 0.5).clamp(plan.display.left() + 8.0, (plan.kurven_rechts - 8.0 - breite).max(plan.display.left() + 8.0));
    let oben = plan.display.bottom() - UEBER_FUSS - HOEHE;
    let rect = crate::eigen::kurve::auf_pixel(Rect::from_min_size(pos2(links, oben), vec2(breite, HOEHE)), 1.0);
    let (buckel_x, halb) = if offen { (rect.left() + 221.0 + DYN_BREITE * 0.5, 270.0) } else { (rect.left() + 221.0, 196.0) };
    Some(Buckelfeld { rect, buckel_x, halb, oben: 25.0, unten: 7.0, radius: 12.0 })
}

pub(crate) fn bedienfeld(ui: &mut Ui, plan: &Plan, e: &mut EqEinstellung, u: &Umfeld) {
    use eq_param::*;
    let ctx = ui.ctx().clone();
    let mut z = zustand(&ctx, u);
    z.gewaehlt.retain(|p| usize::from(*p) < EQ_BAENDER && e.band(*p).is_some());
    let Some(platz) = z.gewaehlt.last().copied() else {
        zustand_setzen(&ctx, u, z);
        return;
    };
    let Some(b) = e.band(platz).cloned() else { return };
    let Some(feld) = lage(plan, e, &z) else { return };
    let mehrere = z.gewaehlt.len() > 1;
    let ziele = z.gewaehlt.clone();
    let offen = !mehrere && dynamik_offen(&z, &b);
    if offen && let Some(bit) = 1u32.checked_shl(u32::from(platz)) {
        // was offen ist, bleibt offen, bis man es zuklappt: Wer bei offenem Dynamikteil die
        // Schwelle auf Automatik stellt, dem klappt das Feld nicht unter der Maus zu
        z.dyn_offen |= bit;
    }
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
    // `ext`: Parameter aus dem zweiten Block ([`eq_param::band_ext`])
    let mut regler = |ui: &mut Ui, e: &mut EqEinstellung, ext: bool, k: u32, mitte: Pos2, d: f32, titel: &str, titel_y: f32, ab_mitte: bool, gedimmt: bool| {
        let id_von = |p: u8| if ext { band_ext(p, k) } else { band(p, k) };
        let pid = id_von(platz);
        // Sonderfälle (Rundung, Q-Zählung, Tab) gelten nur für die Regler des ersten Blocks
        let k = if ext { u32::MAX } else { k };
        let Some(bereich) = eq_param::bereich(pid) else { return };
        let modell = lesen(e, pid);
        let gezeigt = crate::eigen::zeigen(&ctx, u.plugin_id, pid, bereich.normiert(modell));
        let name = eq_param::name(pid).unwrap_or_default();
        let mut bild = ReglerBild::neu(mitte, d, farbe).gedimmt(gedimmt);
        bild.ab_mitte = ab_mitte;
        let rid = if ext { kid.with(("regler-ext", pid)) } else { kid.with(("regler", k)) };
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
                ATTACK | RELEASE => gueltig(bereich.wert(neu), 3),
                // Prozent-Regler: ganze Prozent; nahe der Mitte rasten sie auf 50 % (Automatik)
                _ if ext => {
                    let w = (bereich.wert(neu) * 100.0).round() / 100.0;
                    if (w - 0.5).abs() < 0.015 && !fein { 0.5 } else { w }
                }
                _ => bereich.wert(neu),
            };
            // mehrere Bänder: Frequenz und Q im Verhältnis, Gain um denselben Betrag
            for zp in &ziele {
                let zid = id_von(*zp);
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
        // (Art und Rechenstand des Bands zählen mit: Shelf aus einem alten Projekt)
        let zaehlung = guete_zaehlung(&ctx);
        let jb = e.band(platz).cloned().unwrap_or_else(|| b.clone());
        let anzeige_bereich = if k == Q { guete_bereich(zaehlung, &jb) } else { bereich };
        let zeigen = |w: f64| if k == Q { guete_zeigen(zaehlung, &jb, w) } else { w };
        // Doppelklick: Wert eintippen; das Feld liegt auf dem Regler
        if resp.double_clicked() && !gedimmt {
            bedien::eingabe_starten(&ctx, zahl, &bedien::eingabe_text(zeigen(modell), &anzeige_bereich));
        }
        if bedien::eingabe_bei(&ctx, zahl) {
            let fr = Rect::from_center_size(mitte, vec2(60.0, 20.0));
            let fa = bedien::zahlenfeld(ui, fr, zahl, &name, &anzeige_bereich.text(zeigen(modell)), zeigen(modell), &anzeige_bereich, PAL.text_hell);
            if let Some(w) = fa.wert {
                aendern(&ctx, e, u, &resp, pid, if k == Q { guete_innen(zaehlung, &jb, w) } else { w });
            }
            if fa.tab {
                tab_von = Some(k);
            }
        } else if (resp.hovered() || resp.dragged()) && !gedimmt {
            let wert = lesen(e, pid);
            let text = anzeige_bereich.text(zeigen(wert));
            let note = super::klavier::notenname(wert);
            let zeilen: Vec<&str> = if k == FREQUENZ { vec![&name, &text, &note] } else { vec![&name, &text] };
            vorbild::wertfeld(ui, &PAL, pos2(mitte.x, feld.rect.bottom() + 14.0), &zeilen);
        }
    };
    regler(ui, e, false, FREQUENZ, at(132.0, 40.0), 54.0, "FREQ", 81.0, false, false);

    // Ring für den dynamischen Bereich (unter dem Gain-Regler, damit dessen Kappe oben liegt)
    let gain_m = at(221.0, 37.0);
    let Some(gb) = eq_param::bereich(band(platz, GAIN)) else {
        zustand_setzen(&ctx, u, z);
        return;
    };
    if b.typ.kann_dynamik() && !mehrere {
        let rr = ui.interact(Rect::from_center_size(gain_m, Vec2::splat(88.0)), kid.with("ring"), Sense::click_and_drag());
        let name = eq_param::name(band(platz, DYNAMIK)).unwrap_or_default();
        rr.widget_info(|| egui::WidgetInfo::slider(true, b.dynamik_db, &name));
        if rr.dragged() {
            let fein = ui.input(|i| i.modifiers.shift);
            let rid = kid.with("ring-roh");
            let mut roh: f64 = if rr.drag_started() { b.dynamik_db } else { ctx.data(|d| d.get_temp(rid)).unwrap_or(b.dynamik_db) };
            roh = (roh - vorbild::zieh_weg(ui, &rr).y as f64 * if fein { 0.03 } else { 0.3 }).clamp(-GAIN_MAX, GAIN_MAX);
            ctx.data_mut(|d| d.insert_temp(rid, roh));
            dynamik_setzen(&ctx, e, u, &rr, platz, zehntel(roh));
        }
        if rr.clicked() && ui.input(|i| i.modifiers.command) {
            dynamik_setzen(&ctx, e, u, &rr, platz, 0.0);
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
    regler(ui, e, false, GAIN, gain_m, 64.0, "GAIN", 85.0, true, !b.typ.hat_gain());

    // --- Buckel: Mittenmarke oder die Symbole der Dynamik
    let klein = theme::schrift(theme::FS_MIKRO);
    let modus = jetzt_b.dyn_modus;
    let spektral = modus == DynModus::Spektral;
    if jetzt_b.dynamisch() {
        if vorbild::symbolknopf(ui, &PAL, kid.with("dyn-weg"), Rect::from_center_size(at(BUCKEL_X[0], -9.0), Vec2::splat(17.0)), Symbol::Kreuz, "Dynamik löschen: Das Band wird wieder statisch", None, false).clicked() {
            for zp in &ziele {
                dynamik_setzen(&ctx, e, u, &naht, *zp, 0.0);
                if let Some(bit) = 1u32.checked_shl(u32::from(*zp)) {
                    z.dyn_offen &= !bit;
                }
            }
        }
        // Dynamik umgehen: Das Band bleibt dynamisch eingestellt, regelt aber nicht
        let umgangen = jetzt_b.dyn_umgehen;
        let hilfe = if umgangen { "Dynamik einschalten" } else { "Dynamik umgehen" };
        let ur = vorbild::symbolknopf(ui, &PAL, kid.with("dyn-umgehen"), Rect::from_center_size(at(BUCKEL_X[1], -10.5), Vec2::splat(17.0)), Symbol::Ein, hilfe, Some(if umgangen { PAL.rot_hell } else { PAL.zeichen }), false);
        if ur.clicked() {
            for zp in &ziele {
                aendern(&ctx, e, u, &ur, band_ext(*zp, DYN_UMGEHEN), if umgangen { 0.0 } else { 1.0 });
            }
        }
        if !mehrere {
            // Spektral: Im Band werden nur die Frequenzen geregelt, die über der Schwelle liegen.
            // Ein Band im alten Modus „Klassisch“ zeigt stattdessen die Wahl des Modus.
            let rate = u.geteilt.map(|t| t.anzeige.abtastrate.load(std::sync::atomic::Ordering::Relaxed)).filter(|r| *r > 0).unwrap_or(48_000) as f64;
            let sr = Rect::from_center_size(at(BUCKEL_X[2], -11.0), vec2(20.0, 17.0));
            if modus == DynModus::Klassisch {
                let mr = vorbild::symbolknopf(ui, &PAL, kid.with("dyn-modus"), sr, Symbol::Balken, "Dynamik-Modus: Klassisch (alt)", Some(PAL.text_matt), false);
                let mut wahl = None;
                egui::Popup::menu(&mr).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(190.0).show(|ui| {
                    malen::menue_buendig(ui);
                    ui.set_min_width(190.0 - theme::abstand::L);
                    malen::menue_titel(ui, "Dynamik-Modus");
                    for (m, name) in [(DynModus::Klassisch, "Klassisch (alt)"), (DynModus::Band, "Band"), (DynModus::Spektral, "Spektral")] {
                        if bedien::eintrag(ui, name, m == modus).clicked() {
                            wahl = Some(m);
                            ui.close();
                        }
                    }
                });
                if let Some(m) = wahl {
                    setzen(e, band_ext(platz, DYN_MODUS), m as u8 as f64);
                }
            } else {
                let hilfe = if spektral { "Spektral: an" } else { "Spektral: aus" };
                let mr = vorbild::symbolknopf(ui, &PAL, kid.with("dyn-spektral"), sr, Symbol::Balken, hilfe, Some(if spektral { PAL.akzent } else { PAL.zeichen }), false);
                if mr.clicked() {
                    setzen(e, band_ext(platz, DYN_MODUS), if spektral { DynModus::Band } else { DynModus::Spektral } as u8 as f64);
                }
                // die Latenz, wie sie mit dem spektralen Modus wäre bzw. ist
                let mut probe = e.clone();
                if let Some(pb) = probe.band_mut(platz) {
                    pb.dyn_modus = DynModus::Spektral;
                }
                let (jetzt, dann) = (e.latenz(rate), probe.latenz(rate));
                mr.on_hover_text(if spektral {
                    format!("Spektral: Im Band werden nur die Frequenzen geregelt, die über der Schwelle liegen. Das Band rechnet dafür linearphasig; der Kanal-EQ hat {jetzt} Samples Latenz ({} ms).", theme::zahl(jetzt as f64 / rate * 1000.0, 1))
                } else {
                    format!("Spektral einschalten: regelt im Band nur die Frequenzen über der Schwelle. Die Latenz des Kanal-EQ wächst dabei von {jetzt} auf {dann} Samples.")
                });
            }
        }
        if !offen && !mehrere {
            let x = BUCKEL_X[3];
            if vorbild::symbolknopf(ui, &PAL, kid.with("dyn-auf"), Rect::from_center_size(at(x, -9.0), Vec2::splat(17.0)), Symbol::DoppelRechts, "Dynamik aufklappen", None, false).clicked()
                && let Some(bit) = 1u32.checked_shl(u32::from(platz))
            {
                z.dyn_offen |= bit;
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
            dynamik_auf_automatik(&ctx, e, u, &naht, platz);
            if let Some(bit) = 1u32.checked_shl(u32::from(platz)) {
                z.dyn_offen &= !bit;
            }
        }
        // Schwelle: senkrechter Schieber, oben „A“ für automatisch
        if let Some(sb) = eq_param::bereich(band(platz, SCHWELLE)) {
            let sr = Rect::from_min_max(at(280.0, -2.0), at(287.0, 86.0));
            let auto = jetzt_b.schwelle_auto;
            let sname = eq_param::name(band(platz, SCHWELLE)).unwrap_or_default();
            // laufender Pegel am Auslöser und die wirksame Schwelle aus dem Rechenkern: Bei
            // automatischer Schwelle steht die Marke dort, wo die Schwelle gerade liegt
            let (pegel, wirksam) = pegel_im_schieber(&ctx, u, platz, &sb);
            let wert = match (auto, wirksam) {
                (true, Some(w)) => w,
                (true, None) => 1.0,
                (false, _) => sb.normiert(jetzt_b.schwelle_db),
            };
            let (resp, neu) = vorbild::schieber_senkrecht(ui, &PAL, kid.with("schwelle"), sr, &sname, jetzt_b.schwelle_db, wert, pegel, (hex(0x638e06), hex(0xd98a1c)));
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
            aresp.on_hover_text("Schwelle automatisch: Sie folgt dem Pegel des Auslösesignals");
        }
        // Quelle: eigenes Signal oder Sidechain
        let sc = jetzt_b.dyn_quelle == DynQuelle::Sidechain;
        let hilfe = if sc { "Dynamik hört auf die Sidechain" } else { "Dynamik hört auf das eigene Signal" };
        let qr = vorbild::symbolknopf(ui, &PAL, kid.with("quelle"), Rect::from_center_size(at(309.0, -11.0), Vec2::splat(17.0)), Symbol::Extern, hilfe, sc.then_some(PAL.akzent), false);
        if qr.clicked() {
            aendern(&ctx, e, u, &qr, band(platz, DYN_QUELLE), if sc { 0.0 } else { 1.0 });
        }
        if sc && !u.sidechain_gewaehlt {
            qr.on_hover_text("Am Gerät ist keine Sidechain-Quelle gewählt (oben „SC“): Das Band hört auf das eigene Signal.");
        }
        // Auslöser abhören: solange der Knopf gehalten wird
        let hr = Rect::from_center_size(at(334.0, -11.0), Vec2::splat(17.0));
        let hresp = vorbild::symbolknopf(ui, &PAL, kid.with("abhoeren"), hr, Symbol::Kopfhoerer, "Auslöser abhören", None, false);
        if hresp.is_pointer_button_down_on() {
            abhoeren_wuenschen(&ctx, u.plugin_id, abhoeren_code(platz, Abhoeren::Ausloeser));
            p.rect_filled(hr, 4.0, deck(PAL.rot_hell, 0.85));
            vorbild::symbol(&p, Symbol::Kopfhoerer, hr.center(), 9.5, hex(0xffffff));
        }
        let klassisch = modus == DynModus::Klassisch;
        if spektral {
            // Neigung: das Auslöse-Spektrum um 3 dB je Oktave neigen
            let an = jetzt_b.spektral_neigung;
            let nr = vorbild::symbolknopf(ui, &PAL, kid.with("neigung"), Rect::from_center_size(at(359.0, -11.0), Vec2::splat(17.0)), Symbol::Neigung, "Spektral: Neigung", an.then_some(PAL.akzent), false);
            if nr.clicked() {
                aendern(&ctx, e, u, &nr, band_ext(platz, SPEKTRAL_NEIGUNG), if an { 0.0 } else { 1.0 });
            }
        }
        if !klassisch {
            // Auslöser: Frequenzbereich des Bands oder frei gewählt
            let frei = jetzt_b.dyn_ausloeser == DynAusloeser::Frei;
            let br = Rect::from_min_max(at(304.0, 6.0), at(366.0, 23.0));
            let bname = format!("Auslöser: {}", DynAusloeser::NAMEN[frei as usize]);
            let bresp = ui.interact(br, kid.with("ausloeser"), Sense::click());
            bresp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, frei, &bname));
            let grund = if bresp.hovered() { vorbild::heller(PAL.knopf_hell, 12) } else { PAL.knopf_hell };
            p.rect_filled(br, 5.0, grund);
            let tf = if frei || bresp.hovered() { PAL.text_hell } else { PAL.text };
            vorbild::symbol(&p, Symbol::Bereich, pos2(br.left() + 14.0, br.center().y), 10.0, tf);
            p.text(pos2(br.left() + 27.0, br.center().y), Align2::LEFT_CENTER, DynAusloeser::NAMEN[frei as usize], theme::schrift_medium(theme::FS_NEBEN), tf);
            if bresp.clicked() {
                aendern(&ctx, e, u, &bresp, band_ext(platz, DYN_AUSLOESER), if frei { 0.0 } else { 1.0 });
            }
            bresp.on_hover_text("Worauf die Dynamik hört: auf den Frequenzbereich des Bands oder auf einen frei gewählten (die Linie über dem Feld)");
        }
        if spektral && let Some(db) = eq_param::bereich(band_ext(platz, SPEKTRAL_DICHTE)) {
            // Dichte: wie eng geregelt wird; links wenige breite, rechts viele schmale Linien
            let did = band_ext(platz, SPEKTRAL_DICHTE);
            let dname = eq_param::name(did).unwrap_or_default();
            let dmodell = lesen(e, did);
            let dgezeigt = crate::eigen::zeigen(&ctx, u.plugin_id, did, db.normiert(dmodell));
            let dr = Rect::from_min_max(at(310.0, 29.0), at(360.0, 34.0));
            let (dresp, dneu) = vorbild::schieber(ui, &PAL, kid.with("dichte"), dr, &dname, dmodell, dgezeigt, 0.5);
            if dresp.changed() {
                crate::eigen::bedient(&ctx, &dresp, u.plugin_id, did, dgezeigt, dneu);
                setzen(e, did, (db.wert(dneu) * 100.0).round() / 100.0);
            }
            vorbild::schieber_knauf(&p, &PAL, dr, dneu, vorbild::Knauf::Dreieck, dresp.hovered() || dresp.dragged());
            for (x, n) in [(304.0, 2), (366.0, 4)] {
                for i in 0..n {
                    let xx = x + (i as f32 - (n - 1) as f32 * 0.5) * 2.0;
                    p.line_segment([at(xx, 28.0), at(xx, 35.0)], Stroke::new(1.0, PAL.mikro));
                }
            }
            if dresp.hovered() || dresp.dragged() {
                vorbild::wertfeld(ui, &PAL, pos2(dr.center().x, feld.rect.bottom() + 14.0), &[&dname, &db.text(lesen(e, did))]);
            }
        }
        // Attack und Release: im alten Modus in Millisekunden, sonst in Prozent (50 % = von selbst)
        let ry = if spektral { 56.0 } else { 52.0 };
        if klassisch {
            regler(ui, e, false, ATTACK, at(320.0, ry), 33.0, "A", 82.0, false, false);
            regler(ui, e, false, RELEASE, at(366.0 - 6.0, ry), 33.0, "R", 82.0, false, false);
        } else {
            regler(ui, e, true, DYN_ATTACK, at(320.0, ry), 31.0, "A", 83.0, true, false);
            regler(ui, e, true, DYN_RELEASE, at(360.0, ry), 31.0, "R", 83.0, true, false);
            // Bildzeichen auf den Kappen: Anstieg und Abfall
            vorbild::zeitzeichen(&p, at(320.0, ry), 11.0, true, hex(0x8d8a94));
            vorbild::zeitzeichen(&p, at(360.0, ry), 11.0, false, hex(0x8d8a94));
        }
    }

    // --- Q mit Mittenmarke (der Wert in der Mitte des Reglerwegs, in der gewählten Zählung).
    // Ohne Wirkung: Kippe und flache Kippe, und Filter erster Ordnung (6 dB/Okt).
    let ohne_q = !b.typ.hat_guete() || (b.typ.hat_flanke() && b.wirksame_flanke() == 6) || b.ist_steilwand();
    let zaehlung = guete_zaehlung(&ctx);
    let marke = theme::zahl(guete_zeigen(zaehlung, &jetzt_b, 1.0), 2);
    let marke = marke.trim_end_matches('0').trim_end_matches(',');
    p.text(at(310.0 + s, 5.0), Align2::CENTER_CENTER, marke, klein, PAL.mikro);
    regler(ui, e, false, Q, at(310.0 + s, 40.0), 54.0, "Q", 81.0, true, ohne_q);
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
        let bereich = if naechster == Q { Some(guete_bereich(zaehlung, &jetzt_b)) } else { eq_param::bereich(pid) };
        if let Some(bereich) = bereich {
            let wert = if naechster == Q { guete_zeigen(zaehlung, &jetzt_b, lesen(e, pid)) } else { lesen(e, pid) };
            bedien::eingabe_starten(&ctx, kid.with(("regler", naechster)).with("zahl"), &bedien::eingabe_text(wert, &bereich));
        }
    }

    // --- voriges und nächstes Band, Nummer, Löschen
    let plaetze: Vec<u8> = e.baender.iter().filter(|x| usize::from(x.platz) < EQ_BAENDER).map(|x| x.platz).collect();
    let stelle = plaetze.iter().position(|x| *x == platz).unwrap_or(0);
    let mut wechsel = None;
    if vorbild::symbolknopf(ui, &PAL, kid.with("vor"), Rect::from_center_size(at(368.0 + s, 12.0), vec2(14.0, 18.0)), Symbol::PfeilLinks, "Voriges Band", Some(PAL.mikro), false).clicked() && !plaetze.is_empty() {
        wechsel = Some(plaetze[(stelle + plaetze.len() - 1) % plaetze.len()]);
    }
    p.text(at(383.0 + s, 12.0), Align2::CENTER_CENTER, if mehrere { "#".to_string() } else { format!("{}", usize::from(platz) + 1) }, theme::schrift_medium(theme::FS_NEBEN), PAL.text_matt);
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
    // freier Auslöser: Linie mit zwei Griffen über dem Feld
    if offen
        && let Some(jb) = e.band(platz).cloned()
        && jb.dynamisch()
        && jb.dyn_modus != DynModus::Klassisch
        && jb.dyn_ausloeser == DynAusloeser::Frei
    {
        ausloeser_linie(ui, plan, e, u, &feld, &jb);
    }
    // nicht dynamische Bänder haben nichts aufgeklappt (sonst klappt es beim nächsten Mal von selbst auf)
    if !e.band(platz).is_some_and(|x| x.dynamisch())
        && let Some(bit) = 1u32.checked_shl(u32::from(platz))
    {
        z.dyn_offen &= !bit;
    }
    zustand_setzen(&ctx, u, z);
}

/// So schnell fällt der gezeigte Pegel im Schwellen-Schieber (dB je Sekunde)
const PEGEL_ABFALL: f32 = 40.0;

/// Laufender Pegel am Auslöser und wirksame Schwelle des Bands für den Schwellen-Schieber,
/// beide 0…1 auf dem Bereich `sb` der Schwelle (`None`: nichts zu zeigen). Der Pegel steigt
/// sofort auf die Spitze seit dem letzten Bild und fällt mit [`PEGEL_ABFALL`]. Solange er
/// fällt, wird neu gezeichnet; ohne Signal ist Ruhe.
fn pegel_im_schieber(ctx: &egui::Context, u: &Umfeld, platz: u8, sb: &osynth_modell::ParamBereich) -> (Option<f32>, Option<f64>) {
    let id = pegel_id(u.plugin_id, platz);
    let Some(t) = u.geteilt else { return (None, None) };
    let az = &t.anzeige.eq;
    let jetzt = ctx.input(|i| i.time);
    let (alt_db, alt_zeit, _): (f32, f64, f32) = ctx.data(|d| d.get_temp(id)).unwrap_or((KEIN_PEGEL_DB, jetzt, KEIN_PEGEL_DB));
    let neu_db = az.ausloeser_spitze_holen(platz).max(az.ausloeser_db(platz));
    let gezeigt = neu_db.max(alt_db - PEGEL_ABFALL * (jetzt - alt_zeit).clamp(0.0, 1.0) as f32).max(KEIN_PEGEL_DB);
    let schwelle = az.schwelle_db(platz);
    ctx.data_mut(|d| d.insert_temp(id, (gezeigt, jetzt, schwelle)));
    let pegel = (gezeigt as f64 > sb.min).then(|| sb.normiert(gezeigt as f64) as f32);
    if pegel.is_some() && gezeigt > neu_db {
        // der gezeigte Pegel fällt noch nach
        ctx.request_repaint();
    }
    (pegel, (schwelle > KEIN_PEGEL_DB).then(|| sb.normiert(schwelle as f64)))
}

fn pegel_id(plugin_id: &str, platz: u8) -> Id {
    Id::unique(("osynth-eq-schwellen-pegel", plugin_id, platz))
}

/// Was der Schwellen-Schieber des Bands zuletzt gezeigt hat: (Pegel am Auslöser in dBFS,
/// wirksame Schwelle in dBFS); −200 heißt jeweils „nichts“. `None`: Der Dynamikteil des Bands
/// war noch nicht offen. Für Tests.
pub fn schwellen_anzeige(ctx: &egui::Context, plugin_id: &str, platz: u8) -> Option<(f32, f32)> {
    ctx.data(|d| d.get_temp::<(f32, f64, f32)>(pegel_id(plugin_id, platz))).map(|(pegel, _, schwelle)| (pegel, schwelle))
}

/// Lage der Linie des freien Auslösers: so weit über der flachen Oberkante des Felds
const AUSLOESER_UEBER: f32 = 43.0;

/// Freier Auslöser: waagerechte Linie über dem Feld mit zwei halbrunden Griffen. Das Stück
/// dazwischen ist der Frequenzbereich, auf den die Dynamik des Bands hört; die Griffe ziehen
/// die Grenzen, das Stück selbst verschiebt beide.
fn ausloeser_linie(ui: &mut Ui, plan: &Plan, e: &mut EqEinstellung, u: &Umfeld, feld: &Buckelfeld, b: &EqBand) {
    use eq_param::*;
    let platz = b.platz;
    if usize::from(platz) >= EQ_BAENDER {
        return;
    }
    let ctx = ui.ctx().clone();
    let id = feld_id(u).with("ausloeser-linie");
    let y = feld.rect.top() - AUSLOESER_UEBER;
    let farbe = bandfarbe(platz);
    let (links, rechts) = (plan.display.left(), plan.kurven_rechts);
    let tief_roh = if b.ausloeser_tief.is_finite() { b.ausloeser_tief.clamp(AUSLOESER_MIN, AUSLOESER_MAX) } else { AUSLOESER_MIN };
    let hoch_roh = if b.ausloeser_hoch.is_finite() { b.ausloeser_hoch.clamp(AUSLOESER_MIN, AUSLOESER_MAX) } else { AUSLOESER_MAX };
    let (tief, hoch) = if tief_roh <= hoch_roh { (tief_roh, hoch_roh) } else { (hoch_roh, tief_roh) };
    let x_lo = links + 6.0;
    let x_hi = (rechts - 6.0).max(x_lo);
    let (x0, x1) = (plan.a.x_von(tief).clamp(x_lo, x_hi), plan.a.x_von(hoch).clamp(x_lo, x_hi));
    let p = ui.painter().clone();
    // der Bereich schimmert im Display darüber, eine dünne Linie läuft über die ganze Breite
    p.rect_filled(Rect::from_min_max(pos2(x0, plan.a.oben), pos2(x1, y)), 0.0, deck(farbe, 0.05));
    p.line_segment([pos2(links, y), pos2(rechts, y)], Stroke::new(1.0, deck(hex(0x797681), 0.5)));
    let anker_x = feld.rect.left() + 335.0;
    p.line_segment([pos2(anker_x, y), pos2(anker_x, feld.y_oben(anker_x))], Stroke::new(1.0, deck(hex(0x797681), 0.8)));
    p.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(3.0, farbe));

    let (tid, hid) = (band_ext(platz, AUSLOESER_TIEF), band_ext(platz, AUSLOESER_HOCH));
    let f_von = |x: f32| gueltig(plan.a.f_von(x.clamp(links, rechts.max(links))).clamp(AUSLOESER_MIN, AUSLOESER_MAX), 3);
    let Some(bereich) = eq_param::bereich(tid) else { return };
    let band_nr = usize::from(platz) + 1;
    // Stück zwischen den Griffen: verschiebt beide Grenzen (auf der logarithmischen Achse)
    if x1 - x0 > 24.0 {
        let mr = ui.interact(Rect::from_min_max(pos2(x0 + 8.0, y - 7.0), pos2(x1 - 8.0, y + 7.0)), id.with("mitte"), Sense::drag());
        let name = format!("Band {band_nr} Auslöser-Bereich");
        mr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, &name));
        if mr.dragged() {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            let faktor = plan.a.f_von(x0 + vorbild::zieh_weg(ui, &mr).x) / plan.a.f_von(x0);
            let f_min = AUSLOESER_MIN / tief;
            let f_max = (AUSLOESER_MAX / hoch).max(f_min);
            let faktor = if faktor.is_finite() { faktor.clamp(f_min, f_max) } else { 1.0 };
            aendern(&ctx, e, u, &mr, tid, tief * faktor);
            aendern(&ctx, e, u, &mr, hid, hoch * faktor);
        } else if mr.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }
    }
    for (k, (x, pid, text)) in [(x0, tid, "tief"), (x1, hid, "hoch")].into_iter().enumerate() {
        let gr = Rect::from_center_size(pos2(x, y), vec2(14.0, 19.0));
        let resp = ui.interact(gr, id.with(k), Sense::drag());
        let name = format!("Band {band_nr} Auslöser {text}");
        resp.widget_info(|| egui::WidgetInfo::slider(true, lesen(e, pid), &name));
        let aktiv = resp.hovered() || resp.dragged();
        // halbrunder Griff: links nach links gewölbt, rechts nach rechts
        let griff = Rect::from_min_max(pos2(if k == 0 { x - 10.0 } else { x }, y - 7.5), pos2(if k == 0 { x } else { x + 10.0 }, y + 7.5));
        let r = 7;
        let ecken = if k == 0 { egui::CornerRadius { nw: r, sw: r, ne: 1, se: 1 } } else { egui::CornerRadius { nw: 1, sw: 1, ne: r, se: r } };
        p.rect_filled(griff, ecken, if aktiv { hex(0xa6a3ae) } else { hex(0x797681) });
        if resp.dragged()
            && let Some(m) = resp.interact_pointer_pos()
        {
            // die Grenzen kreuzen sich nicht: mindestens eine Sechstel-Oktave Abstand
            let f = f_von(m.x);
            let ziel = if k == 0 { f.min(lesen(e, hid) / 1.122) } else { f.max(lesen(e, tid) * 1.122) };
            aendern(&ctx, e, u, &resp, pid, ziel);
        }
        if aktiv {
            ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            vorbild::wertfeld(ui, &PAL, pos2(x, y + 14.0), &[&name, &bereich.text(lesen(e, pid))]);
        }
    }
}
