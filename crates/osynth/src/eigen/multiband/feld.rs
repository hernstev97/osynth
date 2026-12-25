//! Das schwebende Band-Bedienfeld der Multiband-Dynamik (`aussehen-multiband.md`, Abschnitt 4):
//! unten im Display unter den gewählten Bändern, mit einem Pfeil auf das Band.
//!
//! Obere Reihe: fünf plastische Regler (Schwelle mit Pegelring, Bereich, Attack, Release,
//! Pegel mit dem Ring für die Balance zwischen Mitte und Seite). Untere Reihe: Art
//! (Kompression/Expansion) und drei Schieber (Ratio, Knie, Lookahead). Rechts die Lasche
//! „EXPERTE“: Sie klappt für alle Bänder gemeinsam den Expertenteil auf (Erkennung im Band
//! oder frei, eigenes Signal oder Sidechain, Abhören, Stereo-Kopplung mit Mitte/Seite).
//! Steht die Erkennung auf „Frei“, liegt über dem Feld die Linie des freien
//! Erkennungsbereichs mit zwei Griffen.
//!
//! Sind mehrere Bänder gewählt, stellt das Feld alle gemeinsam (Regler um denselben Betrag,
//! Schalter auf denselben Wert); es zeigt die Werte des zuletzt gewählten.
use super::anzeige::{Plan, zieh_beginnen, zieh_delta, zieh_schritt};
use super::logik;
use super::teile::{self, Halten};
use super::{MEHRERE, PAL, ZiehArt, Zustand, aendern, balance_gekoppelt, bandfarbe, gezeigt, hundertstel, lesen, vorlage_anwenden, zehntel, zustand, zustand_setzen};
use crate::eigen::bedien;
use crate::eigen::rack;
use crate::eigen::vorbild::{self, ReglerBild, Symbol, deck, heller, hex, misch};
use crate::eigen::{Inhalt, Umfeld};
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};
use osynth_modell::{DynQuelle, EigenGeraet, MB_BAENDER, MbArt, MbBand, MbEinstellung, MbKanal, multiband_param as mp};

/// Maße des Felds in Punkten (fest, wachsen nicht mit dem Fenster)
pub(crate) const BREITE: f32 = 450.0;
pub(crate) const EXPERTE_B: f32 = 133.0;
pub(crate) const HOEHE: f32 = 160.0;
/// Abstand der Unterkante zur Fußleiste
const UEBER_FUSS: f32 = 22.0;
/// Abstand der Linie des freien Erkennungsbereichs über dem Feld
const LINIE_UEBER: f32 = 21.0;
/// Breite eines Griffs am freien Erkennungsbereich
const GRIFF_B: f32 = 18.0;
/// Mitten der fünf Regler (x im Feld) und ihre gemeinsame Höhe
const REGLER_X: [f32; 5] = [56.0, 141.0, 230.0, 314.0, 403.0];
const REGLER_Y: f32 = 45.0;

fn feld_id(u: &Umfeld) -> Id {
    Id::unique(("osynth-mb-feld", u.plugin_id))
}

/// Fläche des Felds und x des Pfeils für die gewählten Bänder (für Bilder und Tests: Wo liegt es?).
pub(crate) fn lage(plan: &Plan, m: &MbEinstellung, z: &Zustand) -> Option<(Rect, f32)> {
    let platz = *z.gewaehlt.last()?;
    if usize::from(platz) >= MB_BAENDER {
        return None;
    }
    m.band(platz)?;
    // auch ein Band ohne Platz hat ein Bedienfeld (unter seiner Stelle im Modell)
    let l = logik::lagen(m);
    let ohne = logik::ohne_platz(m);
    let xs: Vec<f32> = l.iter().chain(&ohne).filter(|b| z.gewaehlt.contains(&b.platz)).map(|b| plan.x_mitte(b).clamp(plan.display.left(), plan.display.right())).collect();
    if xs.is_empty() {
        return None;
    }
    let mitte = xs.iter().sum::<f32>() / xs.len() as f32;
    let breite = BREITE + if m.ansicht.experte { EXPERTE_B } else { 0.0 };
    let (lo, hi) = (plan.display.left() + 6.0, plan.display.right() - 10.0 - breite);
    let links = (mitte - breite * 0.5).clamp(lo, hi.max(lo));
    let oben = plan.display.bottom() - UEBER_FUSS - HOEHE;
    let rect = crate::eigen::kurve::auf_pixel(Rect::from_min_size(pos2(links, oben), vec2(breite, HOEHE)), 1.0);
    Some((rect, mitte.clamp(rect.left() + 24.0, rect.right() - 24.0)))
}

/// Umschließendes Rechteck des Felds samt Pfeil, Lasche und der Linie darüber (für das Display:
/// Dort gehört die Maus dem Feld).
pub(crate) fn huelle(plan: &Plan, m: &MbEinstellung, z: &Zustand) -> Option<Rect> {
    let (rect, _) = lage(plan, m, z)?;
    let frei = z.gewaehlt.last().and_then(|p| m.band(*p)).is_some_and(|b| b.sc_frei);
    Some(Rect::from_min_max(pos2(rect.left(), rect.top() - if frei { LINIE_UEBER + 8.0 } else { 9.0 }), pos2(rect.right() + 4.0, rect.bottom())))
}

/// Text einer Reglerbeschriftung: Großbuchstaben, gesperrt.
fn name_text(p: &egui::Painter, pos: Pos2, text: &str, farbe: Color32) {
    malen::text_gesperrt(p, pos, Align2::CENTER_CENTER, text, theme::schrift_medium(theme::FS_KLEIN), farbe, 0.6);
}

fn ende_text(p: &egui::Painter, pos: Pos2, anker: Align2, text: &str) {
    p.text(pos, anker, text, theme::schrift(theme::FS_MIKRO), PAL.mikro);
}

/// Zwischenablage für Bandeinstellungen (Band-Vorlage; gilt für alle Instanzen)
#[derive(Clone)]
struct Vorlage(MbBand);

fn vorlage_id() -> Id {
    Id::unique("osynth-mb-bandvorlage")
}

pub(crate) fn bedienfeld(ui: &mut Ui, plan: &Plan, d: &mut Inhalt, u: &Umfeld) {
    let ctx = ui.ctx().clone();
    let mut z = zustand(&ctx, u);
    let Some(EigenGeraet::Multiband(m)) = &mut d.pl.eigen else { return };
    z.gewaehlt.retain(|p| usize::from(*p) < MB_BAENDER && m.band(*p).is_some());
    let Some(platz) = z.gewaehlt.last().copied() else {
        zustand_setzen(&ctx, u, z);
        return;
    };
    let Some(b) = m.band(platz).cloned() else { return };
    let Some((rect, pfeil_x)) = lage(plan, m, &z) else { return };
    // der Expertenteil ist Ansicht und steht im Projekt
    let experte = m.ansicht.experte;
    let mut experte_umschalten = false;
    let mehrere = z.gewaehlt.len() > 1;
    let ziele = z.gewaehlt.clone();
    let kid = feld_id(u);
    let n = usize::from(platz) + 1;
    let (mods, jetzt) = ctx.input(|i| (i.modifiers, i.time));
    let farbe = if mehrere { MEHRERE } else { bandfarbe(platz) };
    let p = ui.painter().clone();
    let o = rect.min;
    let at = |x: f32, y: f32| pos2(o.x + x, o.y + y);
    let w = rect.width();
    let fein = mods.shift;

    // --- Linie des freien Erkennungsbereichs (liegt unter dem Feld, über dem Display)
    if b.sc_frei && !mehrere {
        freie_linie(ui, plan, m, u, &mut z, &b, rect);
    }

    // --- Fläche: fängt Klicks und Ziehen ab, damit darunter nichts ausgewählt oder angelegt wird
    ui.interact(Rect::from_min_max(pos2(rect.left(), rect.top() - 8.0), rect.max), kid, Sense::click_and_drag());
    vorbild::schatten(&p, rect, 8.0, vec2(0.0, 6.0), 24.0, Color32::from_black_alpha(150));
    p.rect_filled(rect.expand(1.0), 9.0, hex(0x151515));
    rack::flaeche_senkrecht(&p, rect, 8.0, PAL.tafel[0], PAL.tafel[1]);
    if experte {
        // Expertenteil: etwas dunkler, mit feiner Fuge zum Hauptteil
        let er = Rect::from_min_max(at(BREITE, 1.0), pos2(rect.right() - 1.0, rect.bottom() - 1.0));
        p.rect_filled(er, egui::CornerRadius { nw: 0, sw: 0, ne: 7, se: 7 }, Color32::from_black_alpha(46));
        p.line_segment([at(BREITE, 2.0), at(BREITE, HOEHE - 2.0)], Stroke::new(1.0, Color32::from_black_alpha(120)));
        p.line_segment([at(BREITE + 1.0, 2.0), at(BREITE + 1.0, HOEHE - 2.0)], Stroke::new(1.0, deck(Color32::WHITE, 0.05)));
    }
    // helle Oberkante
    p.line_segment([pos2(rect.left() + 7.0, rect.top() + 0.5), pos2(rect.right() - 7.0, rect.top() + 0.5)], Stroke::new(1.0, PAL.tafel_kante));
    // Pfeil auf das Band, mit Schein in der Farbe des Bands
    vorbild::gluehen(&p, pos2(pfeil_x, rect.top() - 2.0), 5.0, 12.0, deck(farbe, 0.30));
    let pfeil = vec![pos2(pfeil_x - 8.5, rect.top() + 0.5), pos2(pfeil_x, rect.top() - 8.0), pos2(pfeil_x + 8.5, rect.top() + 0.5)];
    p.add(egui::Shape::convex_polygon(pfeil.clone(), PAL.tafel[0], Stroke::NONE));
    p.add(egui::Shape::line(pfeil, Stroke::new(1.0, misch(PAL.tafel_kante, farbe, 0.55))));

    let alle = |m: &mut MbEinstellung, resp: &Response, k: u32, wert: f64| {
        for zp in &ziele {
            aendern(&ctx, m, u, resp, mp::band(*zp, k), wert);
        }
    };

    // --- Band an/aus (gedrückt halten: nur vorübergehend)
    {
        let r = Rect::from_center_size(at(18.0, 11.0), Vec2::splat(15.0));
        let name = format!("Band {n} an");
        let resp = ui.interact(r.expand(2.0), kid.with("an"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, b.an, &name));
        let aktiv = resp.hovered();
        p.rect_filled(r, 3.0, if aktiv { heller(PAL.knopf_klein, 16) } else { PAL.knopf_klein });
        if !b.an {
            vorbild::gluehen(&p, r.center(), 4.0, 8.0, deck(PAL.rot_hell, 0.45));
        }
        vorbild::symbol(&p, Symbol::Ein, r.center(), 9.0, if !b.an { PAL.rot_hell } else if aktiv { PAL.text_hell } else { PAL.zeichen });
        match teile::halteknopf(ui, &resp) {
            Halten::Gedrueckt => {
                z.gehalten = Some(super::Gehalten { param: mp::band(platz, mp::AN), vorher: b.an as u8 as f64, seit: jetzt });
                alle(m, &resp, mp::AN, (!b.an) as u8 as f64);
            }
            Halten::Ende => {
                if let Some(h) = z.gehalten.take().filter(|h| h.param == mp::band(platz, mp::AN)) {
                    alle(m, &resp, mp::AN, h.vorher);
                }
            }
            Halten::Klick => z.gehalten = None,
            Halten::Nichts => {}
        }
        resp.on_hover_text(if b.an { "Band umgehen. Gedrückt halten: nur so lange." } else { "Band einschalten" });
    }

    // --- Regler der oberen Reihe
    let wertfeld_anker = pos2(rect.center().x, rect.bottom() + 6.0);
    let regler = |ui: &mut Ui, m: &mut MbEinstellung, k: u32, mitte: Pos2, durchmesser: f32, ring_d: f32| -> Option<Response> {
        let pid = mp::band(platz, k);
        let bereich = mp::bereich(pid)?;
        let modell = lesen(m, pid);
        let gez = crate::eigen::zeigen(&ctx, u.plugin_id, pid, bereich.normiert(modell));
        let name = mp::name(pid).unwrap_or_default();
        let rid = kid.with(("regler", k));
        let zahl = rid.with("zahl");
        let bild = ReglerBild::neu(mitte, durchmesser, farbe).gedimmt(!b.an);
        let (resp, neu) = teile::regler_grau(ui, &PAL, rid, &bild, ring_d, &name, modell, gez, bereich.normiert(bereich.standard));
        if resp.changed() {
            crate::eigen::bedient(&ctx, &resp, u.plugin_id, pid, gez, neu);
            let roh = bereich.wert(neu);
            let wert = match k {
                mp::ATTACK | mp::RELEASE | mp::BALANCE => if fein { (roh * 1000.0).round() / 1000.0 } else { hundertstel(roh) },
                _ => if fein { hundertstel(roh) } else { zehntel(roh) },
            };
            // mehrere Bänder: alle um denselben Betrag
            for zp in &ziele {
                let zid = mp::band(*zp, k);
                let ziel = if *zp == platz { wert } else { lesen(m, zid) + (wert - modell) };
                aendern(&ctx, m, u, &resp, zid, ziel);
            }
        }
        if resp.double_clicked() {
            bedien::eingabe_starten(&ctx, zahl, &bedien::eingabe_text(modell, &bereich));
        }
        if bedien::eingabe_bei(&ctx, zahl) {
            let fr = Rect::from_center_size(mitte, vec2(60.0, 20.0));
            if let Some(wert) = bedien::zahlenfeld(ui, fr, zahl, &name, "", modell, &bereich, PAL.text_hell).wert {
                for zp in &ziele {
                    aendern(&ctx, m, u, &resp, mp::band(*zp, k), wert);
                }
            }
        } else if resp.hovered() || resp.dragged() {
            vorbild::wertfeld(ui, &PAL, wertfeld_anker, &[&name, &bereich.text(lesen(m, pid))]);
        }
        Some(resp)
    };

    // Schwelle: statt des grauen Rings der Pegel am Detektor als Bogen von Grün über Gelb nach Orange
    if let Some(sb) = mp::bereich(mp::band(platz, mp::SCHWELLE)) {
        let mitte = at(REGLER_X[0], REGLER_Y);
        widgets::bogen(&p, mitte, 30.5, -135.0, 135.0, 7.5, PAL.bahn_rand);
        widgets::bogen(&p, mitte, 30.5, -135.0, 135.0, 6.0, hex(0x2c2c2c));
        let i = platz as usize % z.detektor_db.len();
        let neu = u.geteilt.filter(|_| !u.umgangen && b.an).map_or(-144.0, |t| t.anzeige.multiband.band[i].detektor_max_db.tauschen(-200.0));
        let dt = ctx.input(|x| x.stable_dt).clamp(0.0, 0.1);
        z.detektor_db[i] = if neu >= z.detektor_db[i] { neu } else { (z.detektor_db[i] - 40.0 * dt).max(neu).max(-144.0) };
        let pegel = z.detektor_db[i];
        if pegel > -89.5 {
            let stelle = sb.normiert(pegel.min(0.0) as f64) as f32;
            let (gruen, gelb, orange) = (hex(0x87b701), hex(0xceba02), hex(0xe79601));
            teile::pegelring(&p, mitte, 30.5, 6.0, 0.0, stelle, |s| if s < 0.5 { gruen } else if s < 0.78 { misch(gruen, gelb, (s - 0.5) / 0.28) } else { misch(gelb, orange, (s - 0.78) / 0.22) });
            ctx.request_repaint();
        }
        regler(ui, m, mp::SCHWELLE, mitte, 54.0, 0.0);
        ende_text(&p, at(REGLER_X[0] - 6.0, 83.0), Align2::RIGHT_CENTER, "−90 dB");
        ende_text(&p, at(REGLER_X[0] + 6.0, 83.0), Align2::LEFT_CENTER, "0 dB");
        name_text(&p, at(REGLER_X[0], 95.0), "SCHWELLE", hex(0xb8b8b8));
    }
    for (i, (k, name, links, rechts)) in [(mp::BEREICH, "BEREICH", "−30 dB", "+30 dB"), (mp::ATTACK, "ATTACK", "0 %", "100 %"), (mp::RELEASE, "RELEASE", "0 %", "100 %")].into_iter().enumerate() {
        let x = REGLER_X[i + 1];
        regler(ui, m, k, at(x, REGLER_Y), 54.0, 66.0);
        ende_text(&p, at(x - 6.0, 83.0), Align2::RIGHT_CENTER, links);
        ende_text(&p, at(x + 6.0, 83.0), Align2::LEFT_CENTER, rechts);
        name_text(&p, at(x, 95.0), name, hex(0xb8b8b8));
    }
    // Pegel des Bands: kleine Kappe, darum der Ring für die Balance zwischen Mitte und Seite
    if let Some(bb) = mp::bereich(mp::band(platz, mp::BALANCE)) {
        let mitte = at(REGLER_X[4], REGLER_Y);
        let bid = mp::band(platz, mp::BALANCE);
        let bmodell = lesen(m, bid);
        let bgez = crate::eigen::zeigen(&ctx, u.plugin_id, bid, bb.normiert(bmodell));
        let bname = mp::name(bid).unwrap_or_default();
        // der Ring liegt unter dem Regler: zuerst anmelden
        let (bresp, bneu) = vorbild::regler_bedienen(ui, kid.with("balance"), Rect::from_center_size(mitte, Vec2::splat(68.0)), &bname, bmodell, bgez, 0.5);
        teile::ring_grau(&p, &PAL, mitte, 54.0, 66.0, false);
        teile::ring_mit_keil(&p, &PAL, mitte, 40.0, 54.0, bneu as f32, bresp.hovered() || bresp.dragged());
        if bresp.changed() {
            crate::eigen::bedient(&ctx, &bresp, u.plugin_id, bid, bgez, bneu);
            let wert = hundertstel(bb.wert(bneu));
            for zp in &ziele {
                aendern(&ctx, m, u, &bresp, mp::band(*zp, mp::BALANCE), wert);
            }
        }
        let resp = regler(ui, m, mp::PEGEL, mitte, 38.0, 0.0);
        // Alt: Die Balance folgt dem Pegel, sodass bei „nur Mitte“ bzw. „nur Seite“ der andere
        // Anteil unverändert bleibt (wie Alt am OUTPUT-Regler des Vorbilds)
        if let Some(resp) = &resp
            && resp.changed()
            && mods.alt
        {
            for zp in &ziele {
                if let Some(x) = m.band(*zp).cloned() {
                    aendern(&ctx, m, u, resp, mp::band(*zp, mp::BALANCE), hundertstel(balance_gekoppelt(x.pegel_db, x.kopplung, x.kanal)));
                }
            }
        }
        // der Ring ist rund: In den Ecken seiner Klickfläche (dort sitzt die Band-Vorlage) zeigt er nichts
        let am_ring = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|q| (q - mitte).length() <= 34.0) && !egui::Popup::is_any_open(&ctx);
        let pegel_aktiv = resp.as_ref().is_some_and(|r| r.hovered() || r.dragged());
        if ((bresp.hovered() && am_ring) || bresp.dragged()) && !pegel_aktiv {
            let wert = lesen(m, bid);
            let text = if wert.abs() < 0.005 { "Mitte und Seite gleich".to_string() } else { format!("{} {} %", if wert < 0.0 { "Mitte" } else { "Seite" }, theme::zahl(wert.abs() * 100.0, 0)) };
            vorbild::wertfeld(ui, &PAL, wertfeld_anker, &[&bname, &text]);
        }
        ende_text(&p, at(REGLER_X[4] - 6.0, 83.0), Align2::RIGHT_CENTER, "−30 dB");
        ende_text(&p, at(REGLER_X[4] + 6.0, 83.0), Align2::LEFT_CENTER, "+30 dB");
        let breite = |t: &str| malen::textbreite(&p, t, theme::schrift(theme::FS_MIKRO));
        p.text(at(REGLER_X[4] - 6.0 - breite("−30 dB") - 2.0, 83.0), Align2::RIGHT_CENTER, "M", theme::schrift(theme::FS_MIKRO), heller(PAL.mikro, -34));
        p.text(at(REGLER_X[4] + 6.0 + breite("+30 dB") + 3.0, 83.0), Align2::LEFT_CENTER, "S", theme::schrift(theme::FS_MIKRO), heller(PAL.mikro, -34));
        name_text(&p, at(REGLER_X[4], 95.0), "PEGEL", hex(0xb8b8b8));
    }

    // --- Art: Kompression oder Expansion
    {
        let r = Rect::from_min_max(at(20.0, 113.0), at(166.0, 137.0));
        let namen = [format!("Band {n} Art: {}", MbArt::NAMEN[0]), format!("Band {n} Art: {}", MbArt::NAMEN[1])];
        let (resp, wahl) = teile::zweiteiler(ui, &PAL, kid.with("art"), r, ["KOMPRESSION", "EXPANSION"], [&namen[0], &namen[1]], b.art as usize, theme::schrift_medium(theme::FS_MIKRO), 0.2);
        if let Some(wahl) = wahl {
            alle(m, &resp, mp::ART, wahl as f64);
        }
        resp.on_hover_text("Kompression verkleinert, Expansion vergrößert die Dynamik. Das Vorzeichen des Bereichs wählt die Richtung.");
        name_text(&p, at(93.0, 147.0), "ART", hex(0xb8b8b8));
    }

    // --- Schieber
    let schieber = |ui: &mut Ui, m: &mut MbEinstellung, k: u32, r: Rect, gedimmt: bool| -> Option<Response> {
        let pid = mp::band(platz, k);
        let bereich = mp::bereich(pid)?;
        let modell = lesen(m, pid);
        let gez = crate::eigen::zeigen(&ctx, u.plugin_id, pid, bereich.normiert(modell));
        let name = mp::name(pid).unwrap_or_default();
        let sid = kid.with(("schieber", k));
        let zahl = sid.with("zahl");
        let (resp, neu) = teile::schieber_flach(ui, &PAL, sid, r, &name, modell, gez, bereich.normiert(bereich.standard));
        if gedimmt {
            ui.painter().rect_filled(r.expand(1.0), 5.0, deck(PAL.tafel[1], 0.55));
        }
        if resp.changed() {
            crate::eigen::bedient(&ctx, &resp, u.plugin_id, pid, gez, neu);
            let roh = bereich.wert(neu);
            let wert = match k {
                mp::RATIO => if roh < 10.0 { hundertstel(roh) } else { zehntel(roh) },
                mp::KOPPLUNG => hundertstel(roh),
                _ => if fein { hundertstel(roh) } else { zehntel(roh) },
            };
            for zp in &ziele {
                aendern(&ctx, m, u, &resp, mp::band(*zp, k), wert);
            }
        }
        if resp.double_clicked() {
            bedien::eingabe_starten(&ctx, zahl, &bedien::eingabe_text(modell, &bereich));
        }
        if bedien::eingabe_bei(&ctx, zahl) {
            let fr = Rect::from_center_size(r.center(), vec2(r.width() - 8.0, 20.0));
            if let Some(wert) = bedien::zahlenfeld(ui, fr, zahl, &name, "", modell, &bereich, PAL.text_hell).wert {
                for zp in &ziele {
                    aendern(&ctx, m, u, &resp, mp::band(*zp, k), wert);
                }
            }
        } else if resp.hovered() || resp.dragged() {
            let wert = lesen(m, pid);
            let text = if k == mp::KOPPLUNG {
                if wert <= 1.0 { format!("{} %", theme::zahl(wert * 100.0, 0)) } else { format!("nur {} {} %", MbKanal::NAMEN[b.kanal as usize], theme::zahl((wert - 1.0) * 100.0, 0)) }
            } else {
                bereich.text(wert)
            };
            vorbild::wertfeld(ui, &PAL, wertfeld_anker, &[&name, &text]);
        }
        Some(resp)
    };
    for (k, x0, x1, name, links, rechts, gedimmt) in [
        (mp::RATIO, 178.0, 254.0, "RATIO", "1:1", "100:1", false),
        (mp::KNIE, 270.0, 345.0, "KNIE", "HART", "WEICH", false),
        (mp::LOOKAHEAD, 362.0, 437.0, "LOOKAHEAD", "0 ms", "20 ms", !m.lookahead_an),
    ] {
        let r = Rect::from_min_max(at(x0, 112.0), at(x1, 128.0));
        if let Some(resp) = schieber(ui, m, k, r, gedimmt) && gedimmt {
            resp.on_hover_text("Der Lookahead ist für alle Bänder ausgeschaltet (Fußleiste)");
        }
        ende_text(&p, at(x0 + 2.0, 136.0), Align2::LEFT_CENTER, links);
        ende_text(&p, at(x1 - 2.0, 136.0), Align2::RIGHT_CENTER, rechts);
        name_text(&p, at((x0 + x1) * 0.5, 147.0), name, hex(0xb8b8b8));
    }

    // --- Band-Vorlage: Einstellungen des Bands kopieren, einfügen, zurücksetzen
    {
        let r = Rect::from_center_size(at(if experte { 439.0 } else { 420.0 }, 11.0), vec2(16.0, 14.0));
        let resp = ui.interact(r, kid.with("vorlage"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Band-Vorlage"));
        let offen = egui::Popup::is_id_open(&ctx, egui::Popup::default_response_id(&resp));
        let f = if resp.hovered() || offen { PAL.text_hell } else { PAL.text_schwach };
        p.add(egui::Shape::convex_polygon(vec![r.center() + vec2(-4.5, -2.5), r.center() + vec2(4.5, -2.5), r.center() + vec2(0.0, 3.0)], f, Stroke::NONE));
        let ablage: Option<Vorlage> = ctx.data(|x| x.get_temp(vorlage_id()));
        let mut tat = 0;
        let mut geladen: Option<MbBand> = None;
        egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).width(250.0).show(|ui| {
            malen::menue_buendig(ui);
            ui.set_min_width(250.0 - theme::abstand::L);
            malen::menue_titel(ui, "Bandeinstellungen");
            if malen::menue_eintrag(ui, "Kopieren", "", true).clicked() {
                tat = 1;
                ui.close();
            }
            if malen::menue_eintrag(ui, "Einfügen", "", ablage.is_some()).clicked() {
                tat = 2;
                ui.close();
            }
            malen::menue_trenner(ui);
            if malen::menue_eintrag(ui, "Auf Werkseinstellung", "", true).clicked() {
                tat = 3;
                ui.close();
            }
            malen::menue_trenner(ui);
            // benannte Vorlagen (liegen bei den Presets von OSYNTH und gelten für alle Projekte)
            geladen = crate::presets::band_vorlagen_popup(ui, &b, kid.with("vorlage-name"));
        });
        if let Some(v) = &geladen {
            for zp in &ziele {
                if let Some(ziel) = m.band_mut(*zp) {
                    vorlage_anwenden(ziel, v);
                }
            }
        }
        match tat {
            1 => {
                ctx.data_mut(|x| x.insert_temp(vorlage_id(), Vorlage(b.clone())));
            }
            2 | 3 => {
                let v = if tat == 2 { ablage.map(|v| v.0) } else { Some(MbBand::neu(0, 200.0, 2000.0)) };
                if let Some(v) = v {
                    for zp in &ziele {
                        if let Some(ziel) = m.band_mut(*zp) {
                            vorlage_anwenden(ziel, &v);
                        }
                    }
                }
            }
            _ => {}
        }
        resp.on_hover_text("Einstellungen des Bands kopieren, einfügen, zurücksetzen oder als Vorlage sichern (Grenzen bleiben)");
    }

    // --- Expertenteil
    let mut sc_link: Option<Pos2> = None;
    if experte {
        let (x0, x1) = (465.0, 555.0);
        let schrift = theme::schrift(theme::FS_NEBEN);
        // Erkennung: im Band oder frei
        let namen = [format!("Band {n} Erkennung: Band"), format!("Band {n} Erkennung: frei")];
        let (resp, wahl) = teile::zweiteiler(ui, &PAL, kid.with("erkennung"), Rect::from_min_max(at(x0, 12.0), at(x1, 32.0)), ["Band", "Frei"], [&namen[0], &namen[1]], b.sc_frei as usize, schrift.clone(), 0.0);
        if let Some(wahl) = wahl {
            if wahl == 1 && b.sc_von_hz <= mp::FREQ_MIN && b.sc_bis_hz >= mp::FREQ_MAX {
                // der freie Bereich beginnt als der des Bands
                for zp in &ziele {
                    if let Some(x) = m.band(*zp).cloned() {
                        aendern(&ctx, m, u, &resp, mp::band(*zp, mp::SC_VON), x.von_hz.min(x.bis_hz));
                        aendern(&ctx, m, u, &resp, mp::band(*zp, mp::SC_BIS), x.von_hz.max(x.bis_hz));
                    }
                }
            }
            alle(m, &resp, mp::SC_FREI, wahl as f64);
        }
        resp.on_hover_text("Worauf das Band hört: auf seinen eigenen Frequenzbereich oder auf einen frei gewählten");
        // Quelle: eigenes Signal oder Sidechain
        let namen = [format!("Band {n} Quelle: {}", DynQuelle::NAMEN[0]), format!("Band {n} Quelle: {}", DynQuelle::NAMEN[1])];
        let (resp, wahl) = teile::zweiteiler(ui, &PAL, kid.with("quelle"), Rect::from_min_max(at(x0, 38.0), at(x1, 58.0)), ["Eigen", "Extern"], [&namen[0], &namen[1]], b.quelle as usize, schrift.clone(), 0.0);
        if let Some(wahl) = wahl {
            alle(m, &resp, mp::QUELLE, wahl as f64);
        }
        resp.on_hover_text(if b.quelle == DynQuelle::Sidechain && !u.sidechain_gewaehlt { "Extern: Es ist noch keine Sidechain-Quelle gewählt (darunter)" } else { "Eigenes Signal oder die Sidechain des Geräts" });
        // Abhören
        {
            let r = Rect::from_min_max(at(x0, 64.0), at(x1, 84.0));
            let name = format!("Band {n} Abhören");
            let resp = ui.interact(r, kid.with("abhoeren"), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, b.abhoeren, &name));
            let auf = if resp.hovered() { 12 } else { 0 };
            vorbild::schatten(&p, r, 4.0, vec2(0.0, 1.0), 3.0, Color32::from_black_alpha(110));
            p.rect_filled(r.expand(1.0), 5.0, PAL.bahn_rand);
            rack::flaeche_senkrecht(&p, r, 4.0, heller(PAL.schalter[0], auf), heller(PAL.schalter[1], auf));
            if b.abhoeren {
                let streifen = Rect::from_min_max(pos2(r.left() + 1.5, r.top() + 2.5), pos2(r.left() + 4.5, r.bottom() - 2.5));
                vorbild::schatten(&p, streifen.expand(1.0), 2.0, Vec2::ZERO, 6.0, deck(PAL.akzent, 0.32));
                p.rect_filled(streifen, 1.5, PAL.akzent);
            }
            p.text(r.center(), Align2::CENTER_CENTER, "Abhören", schrift.clone(), if b.abhoeren { PAL.text_hell } else { PAL.text_matt });
            match teile::halteknopf(ui, &resp) {
                Halten::Gedrueckt => {
                    z.gehalten = Some(super::Gehalten { param: mp::band(platz, mp::ABHOEREN), vorher: b.abhoeren as u8 as f64, seit: jetzt });
                    aendern(&ctx, m, u, &resp, mp::band(platz, mp::ABHOEREN), (!b.abhoeren) as u8 as f64);
                }
                Halten::Ende => {
                    if let Some(h) = z.gehalten.take().filter(|h| h.param == mp::band(platz, mp::ABHOEREN)) {
                        aendern(&ctx, m, u, &resp, mp::band(platz, mp::ABHOEREN), h.vorher);
                    }
                }
                Halten::Klick => z.gehalten = None,
                Halten::Nichts => {}
            }
            resp.on_hover_text("Abhören: Am Ausgang liegt das Signal, auf das das Band hört. Gedrückt halten: nur so lange.");
        }
        sc_link = Some(at(510.0, 95.0));
        // Stereo-Kopplung: erste Hälfte 0 bis 100 %, zweite blendet zu „nur Mitte“ bzw. „nur Seite“
        let r = Rect::from_min_max(at(x0, 112.0), at(x1, 128.0));
        schieber(ui, m, mp::KOPPLUNG, r, false);
        ende_text(&p, at(x0 + 2.0, 136.0), Align2::LEFT_CENTER, "0 %");
        ende_text(&p, at(x0 + 40.0, 136.0), Align2::CENTER_CENTER, "100 %");
        {
            let kr = Rect::from_min_max(at(x1 - 30.0, 130.5), at(x1 + 2.0, 141.5));
            let text = if b.kanal == MbKanal::Seite { "SEITE" } else { "MITTE" };
            let name = format!("Band {n} Kanal: {}", MbKanal::NAMEN[b.kanal as usize]);
            let resp = ui.interact(kr, kid.with("kanal"), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            p.rect_filled(kr, 6.0, if resp.hovered() { heller(PAL.knopf_hell, 16) } else { PAL.knopf_hell });
            p.rect_stroke(kr, 6.0, Stroke::new(1.0, Color32::from_black_alpha(90)), egui::StrokeKind::Outside);
            p.text(kr.center(), Align2::CENTER_CENTER, text, theme::schrift_medium(theme::FS_MIKRO), if b.kopplung > 1.0 || resp.hovered() { PAL.text_hell } else { PAL.text_matt });
            if resp.clicked() {
                alle(m, &resp, mp::KANAL, if b.kanal == MbKanal::Seite { 0.0 } else { 1.0 });
            }
            resp.on_hover_text("Über 100 % Kopplung: nur die Mitte oder nur die Seite bearbeiten");
        }
        name_text(&p, at(510.0, 147.0), "KOPPLUNG", hex(0xb8b8b8));
    }

    // --- Löschen
    {
        let r = Rect::from_center_size(at(w - 11.0, 11.0), Vec2::splat(15.0));
        let name = format!("Band {n} löschen");
        if vorbild::symbolknopf(ui, &PAL, kid.with("loeschen"), r, Symbol::Kreuz, &name, None, true).clicked() {
            for zp in &ziele {
                m.band_entfernen(*zp);
            }
            z.gewaehlt.clear();
        }
    }

    // --- Lasche „EXPERTE“ am rechten Rand: klappt den Expertenteil auf und zu
    {
        let r = if experte { Rect::from_min_max(at(w - 16.0, 38.0), at(w, 122.0)) } else { Rect::from_min_max(at(w - 11.0, 38.0), at(w + 3.0, 122.0)) };
        let resp = ui.interact(r, kid.with("experte"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, experte, "Expertenteil"));
        let aktiv = resp.hovered();
        p.rect_filled(r.expand(1.0), 6.0, hex(0x101010));
        rack::flaeche_senkrecht(&p, r, 5.0, heller(hex(0x4a4a4a), if aktiv { 14 } else { 0 }), heller(hex(0x303030), if aktiv { 14 } else { 0 }));
        vorbild::symbol(&p, if experte { Symbol::DoppelLinks } else { Symbol::DoppelRechts }, pos2(r.center().x, r.top() + 11.0), 8.0, if aktiv { PAL.text_hell } else { PAL.text_matt });
        // senkrechter Text, von unten nach oben zu lesen
        let mut job = egui::text::LayoutJob::default();
        job.append("EXPERTE", 0.0, egui::TextFormat { font_id: theme::schrift_medium(theme::FS_MIKRO), color: if aktiv { PAL.text_hell } else { hex(0x8a8a8a) }, extra_letter_spacing: 0.7, ..Default::default() });
        let g = p.layout_job(job);
        let gs = g.size();
        let ort = pos2(r.center().x - gs.y * 0.5, r.bottom() - 8.0 - (r.height() - 26.0 - gs.x) * 0.5);
        p.add(egui::epaint::TextShape::new(ort, g, PAL.text_matt).with_angle(-std::f32::consts::FRAC_PI_2));
        if resp.clicked() {
            experte_umschalten = true;
        }
        resp.on_hover_text("Expertenteil: Erkennung, Sidechain, Abhören, Stereo-Kopplung (gilt für alle Bänder)");
    }

    if experte_umschalten {
        m.ansicht.experte = !experte;
    }
    zustand_setzen(&ctx, u, z);

    // --- Sidechain-Quelle des Geräts (braucht das ganze Gerät, deshalb nach den Bandreglern)
    if let Some(ort) = sc_link {
        let text = format!("SC: {}", crate::geraete::sidechain_text(d.pl, d.sc_wahl));
        let schrift = theme::schrift_medium(theme::FS_KLEIN);
        let b = (malen::textbreite(&p, &text, schrift.clone()) + 12.0).min(96.0);
        let r = Rect::from_center_size(ort, vec2(b, 15.0));
        let resp = ui.interact(r, kid.with("sidechain"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Sidechain"));
        let offen = egui::Popup::is_id_open(&ctx, egui::Popup::default_response_id(&resp));
        if resp.hovered() || offen {
            p.rect_filled(r, 4.0, heller(PAL.tafel[1], 14));
        }
        let leer = d.pl.sidechain.is_empty();
        widgets::text_gekuerzt(&p, r.shrink2(vec2(5.0, 0.0)), Align2::CENTER_CENTER, &text, schrift, if resp.hovered() || offen { PAL.text_hell } else if leer { hex(0x8a8a8a) } else { hex(0xb8b8b8) });
        egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).width(260.0).show(|ui| {
            crate::geraete::sidechain_menue(ui, d.pl, d.sc_wahl);
        });
        resp.on_hover_text("Sidechain-Quelle des Geräts: für Bänder, die auf „Extern“ stehen, und für den Analyzer");
    }
}

/// Linie des freien Erkennungsbereichs über dem Feld: graue Linie über fast die ganze
/// Displaybreite, zwei dreieckige Griffe, dazwischen ein Stück in der Farbe des Bands. Griffe
/// ziehen die Grenzen, das Stück dazwischen verschiebt beide.
fn freie_linie(ui: &mut Ui, plan: &Plan, m: &mut MbEinstellung, u: &Umfeld, z: &mut Zustand, b: &MbBand, feld: Rect) {
    let ctx = ui.ctx().clone();
    let id = feld_id(u).with("frei");
    let p = ui.painter().with_clip_rect(plan.display);
    let y = feld.top() - LINIE_UEBER;
    let g = gezeigt(&ctx, u, m);
    let bg = g.band(b.platz).cloned().unwrap_or(b.clone());
    let (von, bis) = (bg.sc_von_hz.min(bg.sc_bis_hz), bg.sc_von_hz.max(bg.sc_bis_hz));
    let (xa, xb) = (plan.a.x_von(von), plan.a.x_von(bis));
    let farbe = bandfarbe(b.platz);
    let n = usize::from(b.platz) + 1;
    let mods = ctx.input(|i| i.modifiers);
    p.line_segment([pos2(plan.display.left() + 20.0, y), pos2(plan.display.right() - 13.0, y)], Stroke::new(2.0, hex(0x525252)));
    // dünner Strich hinunter zum Schalter Band/Frei
    if m.ansicht.experte {
        let xs = feld.left() + 510.0;
        p.line_segment([pos2(xs, y), pos2(xs, feld.top() + 12.0)], Stroke::new(1.0, hex(0x525252)));
    }
    // Stück dazwischen
    let mr = Rect::from_min_max(pos2(xa + GRIFF_B, y - 5.0), pos2((xb - GRIFF_B).max(xa + GRIFF_B + 1.0), y + 5.0));
    let mresp = ui.interact(mr, id.with("beide"), Sense::click_and_drag());
    let mname = format!("Band {n} Erkennungsbereich");
    mresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, &mname));
    let l = logik::lagen(&g);
    let start = (von.log2(), bis.log2());
    let platz = b.platz;
    let gezogen = |z: &Zustand, art: ZiehArt| z.zieh.as_ref().is_some_and(|zi| zi.platz == platz && zi.art == art);
    let betont = mresp.hovered() || gezogen(z, ZiehArt::ScBeide);
    // 4 Punkte dick in der kräftigen Farbe des Bands, oben eine hellere Kante
    let kraeftig = super::kurvenfarbe(b.platz);
    p.line_segment([pos2(xa, y), pos2(xb, y)], Stroke::new(4.0, if betont { heller(kraeftig, 30) } else { kraeftig }));
    p.line_segment([pos2(xa, y - 1.5), pos2(xb, y - 1.5)], Stroke::new(1.0, misch(kraeftig, farbe, 0.7)));
    let mut bedienen = |ui: &mut Ui, resp: &Response, art: ZiehArt, z: &mut Zustand| {
        if resp.hovered() || resp.dragged() {
            ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if resp.drag_started() {
            zieh_beginnen(z, &g, &l, b.platz, art, false, start);
        }
        if resp.dragged()
            && let Some(mut zi) = z.zieh.take()
        {
            zieh_schritt(&ctx, m, u, resp, plan, z, &mut zi, zieh_delta(resp), mods);
            z.zieh = Some(zi);
        }
        if resp.drag_stopped() {
            z.zieh = None;
        }
        let _ = ui;
    };
    bedienen(ui, &mresp, ZiehArt::ScBeide, z);
    // Griffe: rechtwinklige Dreiecke mit runden Ecken, mittig auf der Linie; die senkrechte Kante
    // liegt außen auf der Grenze des Bereichs (unten links bzw. oben rechts der rechte Winkel)
    for (obere, x) in [(false, xa), (true, xb)] {
        let art = if obere { ZiehArt::ScBis } else { ZiehArt::ScVon };
        let s = if obere { -1.0 } else { 1.0 };
        let r = Rect::from_two_pos(pos2(x, y - 9.0), pos2(x + s * GRIFF_B, y + 9.0));
        let resp = ui.interact(r, id.with(obere), Sense::click_and_drag());
        let name = format!("Band {n} Erkennung {}", if obere { "bis" } else { "von" });
        let wert = if obere { bis } else { von };
        resp.widget_info(|| egui::WidgetInfo::slider(true, wert, &name));
        let aktiv = resp.hovered() || gezogen(z, art);
        let (hell, dunkel) = if aktiv { (hex(0xececec), hex(0xc4c4c4)) } else { (hex(0xcdcdcd), hex(0xa2a2a2)) };
        // Ecken: außen oben, außen unten, innen (unten beim linken Griff, oben beim rechten)
        let ecken = [pos2(x + s * 2.0, y - 6.5), pos2(x + s * 2.0, y + 6.5), pos2(x + s * (GRIFF_B - 3.0), if obere { y - 6.5 } else { y + 6.5 })];
        let mut wolke = Vec::with_capacity(36);
        for e in ecken {
            for k in 0..12 {
                let w = (30.0 * k as f32).to_radians();
                wolke.push(e + vec2(w.cos(), w.sin()) * 2.0);
            }
        }
        let umriss = teile::huelle(wolke);
        p.add(egui::Shape::convex_polygon(umriss.iter().map(|q| *q + vec2(0.0, 1.5)).collect(), Color32::from_black_alpha(110), Stroke::NONE));
        p.add(egui::Shape::convex_polygon(umriss.clone(), hex(0x1c1c1c), Stroke::new(2.0, hex(0x1c1c1c))));
        rack::verlauf_flaeche(&p, &umriss, 1, |q| misch(hell, dunkel, ((q.y - (y - 8.5)) / 17.0).clamp(0.0, 1.0)));
        if aktiv {
            let text = mp::bereich(mp::band(b.platz, mp::SC_VON)).map(|bb| bb.text(wert)).unwrap_or_default();
            teile::schild_zeilen(&p, &PAL, pos2(x, y - 34.0), &[&text], plan.display);
        }
        bedienen(ui, &resp, art, z);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feld_folgt_dem_band() {
        let plan = Plan::neu(Rect::from_min_size(pos2(0.0, 0.0), super::super::GRUNDGROESSE), 12.0, None, 1.0);
        let mut m = MbEinstellung::default();
        m.band_anlegen(500.0, 1000.0);
        m.band_anlegen(40.0, 80.0);
        let mut z = Zustand::default();
        assert!(lage(&plan, &m, &z).is_none(), "ohne Auswahl kein Feld");
        z.gewaehlt = vec![0];
        let (r, pfeil) = lage(&plan, &m, &z).unwrap();
        // 450 × 160, Unterkante 22 Punkte über der Fußleiste, mittig unter dem Band
        assert_eq!((r.width(), r.height(), r.bottom()), (450.0, 160.0, 537.0));
        let mitte = plan.a.x_von((500.0f64 * 1000.0).sqrt());
        assert!((pfeil - mitte).abs() < 0.5 && (r.center().x - mitte).abs() < 1.0);
        // mit Expertenteil 583 breit, wie im Vorbild x 78,5 … 661,5 um ein Band bei 370
        m.ansicht.experte = true;
        assert_eq!(lage(&plan, &m, &z).unwrap().0.width(), 583.0);
        // ein Band am Rand: Das Feld bleibt im Display, der Pfeil zeigt weiter auf das Band
        z.gewaehlt = vec![1];
        let (r, pfeil) = lage(&plan, &m, &z).unwrap();
        assert_eq!(r.left(), 6.0);
        assert!(pfeil < 120.0 && pfeil >= r.left() + 24.0);
        assert!(huelle(&plan, &m, &z).unwrap().contains(pos2(pfeil, r.top() - 6.0)));
    }

    #[test]
    fn vorlage_laesst_platz_und_grenzen() {
        let mut ziel = MbBand::neu(3, 100.0, 400.0);
        let mut v = MbBand::neu(0, 2000.0, 8000.0);
        v.schwelle_db = -30.0;
        v.art = MbArt::Expansion;
        super::super::vorlage_anwenden(&mut ziel, &v);
        assert_eq!((ziel.platz, ziel.von_hz, ziel.bis_hz, ziel.schwelle_db, ziel.art), (3, 100.0, 400.0, -30.0, MbArt::Expansion));
    }
}
