//! Liste aller Kanal-EQs des Projekts (Vorbild: Instance List): liegt über dem Display, eine
//! Zeile je Instanz. Links steht der Spurname mit Farbpunkt, rechts daneben die Kachel mit
//! kleiner Kurve und Umgehen-Schalter. Die Instanz dieses Fensters ist groß und gelb umrandet,
//! ein Klick darauf schließt die Liste; ein Klick auf eine andere Kachel wechselt das Fenster
//! dorthin ([`Auftrag::Wechseln`]). Das Menü an der Kachel (rechts in der Mitte) kopiert die
//! Bänder oder startet den Angleich.
//!
//! Gezeichnet werden nur die Zeilen im sichtbaren Ausschnitt; die Kurve einer Kachel wird
//! gemerkt, solange sich weder ihre Einstellungen noch ihre Größe ändern.
use super::anzeige::Plan;
use super::{KOPF_ZONE_H, KURVE, PAL, Rahmen, bandfarbe, zustand, zustand_setzen};
use crate::eigen::kurve::{self, Achsen};
use crate::eigen::vorbild::{self, Symbol, deck, heller, hex};
use crate::eigen::{Auftrag, Instanz, Umfeld};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Id, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use osynth_geraete::eq::soll;
use osynth_modell::EqEinstellung;
use std::sync::Arc;

/// Höhe einer Zeile: die Instanz dieses Fensters groß, die anderen klein
const ZEILE_GROSS: f32 = 236.0;
const ZEILE_KLEIN: f32 = 92.0;
const LUECKE: f32 = 10.0;
/// Breite der Spalte mit den Spurnamen und größte Breite einer Kachel
const NAMEN_B: f32 = 150.0;
const KACHEL_B_MAX: f32 = 820.0;

struct Mini {
    e: EqEinstellung,
    groesse: egui::Vec2,
    /// dB der Summenkurve je Stützstelle (alle 3 Punkte)
    db: Vec<f32>,
}

fn mini_kurve(ctx: &egui::Context, i: &Instanz, a: &Achsen) -> Arc<Mini> {
    let id = Id::unique(("osynth-eq-mini", i.plugin_id.as_str()));
    if let Some(m) = ctx.data(|d| d.get_temp::<Arc<Mini>>(id))
        && m.groesse == a.rect.size()
        && m.e == i.einstellung
    {
        return m;
    }
    let n = (a.rect.width() / 3.0).ceil().max(2.0) as usize;
    let db = (0..=n).map(|k| soll::gesamt_db(&i.einstellung, a.f_von(a.rect.left() + a.rect.width() * k as f32 / n as f32)) as f32).collect();
    let m = Arc::new(Mini { e: i.einstellung.clone(), groesse: a.rect.size(), db });
    ctx.data_mut(|d| d.insert_temp(id, m.clone()));
    m
}

/// Name einer Instanz in der Liste: der Kanalname; sitzen mehrere Kanal-EQs auf einem Kanal,
/// bekommen die weiteren eine laufende Nummer („Bass (2)“).
pub(crate) fn namen(instanzen: &[Instanz]) -> Vec<String> {
    instanzen
        .iter()
        .enumerate()
        .map(|(k, i)| {
            let davor = instanzen[..k].iter().filter(|x| x.kanal_name == i.kanal_name).count();
            if davor == 0 { i.kanal_name.clone() } else { format!("{} ({})", i.kanal_name, davor + 1) }
        })
        .collect()
}

pub(crate) fn liste(ui: &mut Ui, plan: &Plan, u: &Umfeld, rahmen: &Rahmen) {
    let ctx = ui.ctx().clone();
    let flaeche = Rect::from_min_max(pos2(plan.display.left(), plan.display.top() + KOPF_ZONE_H + 6.0), plan.display.max);
    let lid = Id::unique(("osynth-eq-instanzen", u.plugin_id));
    // die Liste fängt Klicks ab; ein Klick ins Leere schließt sie
    let hinter = ui.interact(plan.display, lid, Sense::click_and_drag());
    hinter.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Instanzen des Kanal-EQ"));
    ui.painter().rect_filled(plan.display, 0.0, deck(hex(0x0c0b0e), 0.72));
    let namen = namen(rahmen.instanzen);
    let innen = flaeche.shrink2(vec2(16.0, 6.0));
    let kachel_b = (innen.width() - NAMEN_B - 12.0).clamp(120.0, KACHEL_B_MAX);
    // Lage der Zeilen: die eigene ist groß
    let mut oben = Vec::with_capacity(rahmen.instanzen.len());
    let mut y = 0.0;
    for inst in rahmen.instanzen {
        oben.push(y);
        y += if inst.plugin_id == u.plugin_id { ZEILE_GROSS } else { ZEILE_KLEIN } + LUECKE;
    }
    let hoehe = y;
    let mut wechsel = None;
    let mut angleichen = None;
    let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(innen).id_salt(lid));
    kind.set_clip_rect(innen.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical().id_salt(lid.with("lauf")).auto_shrink([false, false]).show_viewport(&mut kind, |ui, sicht| {
        ui.set_height(hoehe);
        let o = ui.min_rect().min;
        for (k, inst) in rahmen.instanzen.iter().enumerate() {
            let selbst = inst.plugin_id == u.plugin_id;
            let h = if selbst { ZEILE_GROSS } else { ZEILE_KLEIN };
            let zeile = Rect::from_min_size(pos2(o.x, o.y + oben[k]), vec2(NAMEN_B + 12.0 + kachel_b, h));
            // Sichtbereich: Zeilen außerhalb werden weder gezeichnet noch bedient
            if zeile.bottom() - o.y < sicht.top() || zeile.top() - o.y > sicht.bottom() {
                continue;
            }
            // Spurname links neben der Kachel, unten bündig wie im Vorbild
            let p = ui.painter().clone();
            let font = theme::schrift_medium(theme::FS_TEXT);
            let tb = crate::malen::textbreite(&p, &namen[k], font.clone()).min(NAMEN_B - 30.0);
            let schild = Rect::from_min_max(pos2(zeile.left() + NAMEN_B - tb - 26.0, zeile.bottom() - 22.0), pos2(zeile.left() + NAMEN_B, zeile.bottom() - 2.0));
            p.rect_filled(schild, 10.0, if selbst { hex(0x2a2731) } else { hex(0x1d1b21) });
            widgets::text_gekuerzt(&p, Rect::from_min_max(pos2(schild.left() + 8.0, schild.top()), pos2(schild.right() - 16.0, schild.bottom())), Align2::LEFT_CENTER, &namen[k], font, if inst.umgangen { PAL.text_matt } else if selbst { hex(0xffffff) } else { PAL.text });
            p.circle_filled(pos2(schild.right() - 9.0, schild.center().y), 4.0, inst.farbe);
            let r = Rect::from_min_max(pos2(zeile.left() + NAMEN_B + 12.0, zeile.top()), zeile.max);
            match kachel(ui, &ctx, lid, r, inst, &namen[k], selbst) {
                Some(Tat::Wechseln) => wechsel = Some(inst.plugin_id.clone()),
                Some(Tat::Angleichen) => angleichen = Some(inst.plugin_id.clone()),
                None => {}
            }
        }
    });
    if rahmen.instanzen.is_empty() {
        ui.painter().text(flaeche.center(), Align2::CENTER_CENTER, "Kein Kanal-EQ im Projekt", theme::schrift(theme::FS_TEXT), PAL.text_matt);
    }
    if let Some(ziel) = &angleichen {
        // der Angleich läuft im Fenster der Instanz: dorthin wechseln und ihn dort öffnen
        super::angleich::oeffnen(&ctx, ziel);
        wechsel = angleichen.clone();
    }
    let schliessen = hinter.clicked() || wechsel.as_deref() == Some(u.plugin_id);
    if let Some(ziel) = wechsel.filter(|w| w != u.plugin_id) {
        crate::eigen::auftrag(&ctx, Auftrag::Wechseln { von: u.plugin_id.to_string(), nach: ziel });
        // das Fenster zeigt danach die andere Instanz, deren Liste ist zu
    }
    if schliessen {
        let mut z = zustand(&ctx, u);
        z.instanzen_offen = false;
        zustand_setzen(&ctx, u, z);
    }
}

enum Tat {
    Wechseln,
    Angleichen,
}

/// Eine Kachel: kleine Anzeige mit Umgehen-Schalter, Anzeigebereich und Menü.
fn kachel(ui: &mut Ui, ctx: &egui::Context, lid: Id, r: Rect, inst: &Instanz, name: &str, selbst: bool) -> Option<Tat> {
    let resp = ui.interact(r, lid.with(("kachel", inst.plugin_id.as_str())), Sense::click());
    let beschriftung = format!("Instanz {name}");
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selbst, &beschriftung));
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let aktiv = resp.hovered();
    p.rect_filled(r, 6.0, if aktiv { heller(hex(0x18161c), 8) } else { hex(0x18161c) });

    // kleine Anzeige über die ganze Kachel: Raster, Nulllinie, Summenkurve, Bandpunkte
    let feld = r.shrink(1.0);
    let rand = if selbst { 22.0 } else { 12.0 };
    let a = Achsen::neu(feld, 20.0, 20_000.0, inst.einstellung.bereich_db, rand, rand);
    for f in [100.0, 1000.0, 10_000.0] {
        widgets::linie_v(&p, a.x_von(f), feld.top(), feld.bottom(), PAL.raster);
    }
    let dimm = if inst.umgangen { 0.35 } else { 1.0 };
    let y0 = a.y_von(0.0);
    widgets::linie_h(&p, feld.left(), feld.right(), y0, deck(hex(0xffffff), 0.12));
    let mini = mini_kurve(ctx, inst, &a);
    let n = mini.db.len().saturating_sub(1).max(1);
    let pts: Vec<Pos2> = mini.db.iter().enumerate().map(|(k, d)| pos2(feld.left() + feld.width() * k as f32 / n as f32, a.y_von(*d as f64).clamp(feld.top() + 1.0, feld.bottom() - 1.0))).collect();
    let pf = p.with_clip_rect(feld.intersect(p.clip_rect()));
    kurve::flaeche(&pf, &pts, y0, deck(KURVE, 0.08 * dimm));
    kurve::linie(&pf, &pts, if selbst { 2.2 } else { 1.6 }, deck(KURVE, dimm));
    let punkt = if selbst { 4.5 } else { 3.0 };
    for b in inst.einstellung.baender.iter().filter(|b| usize::from(b.platz) < osynth_modell::EQ_BAENDER) {
        let db = if b.typ.hat_gain() { soll::band_gain(&inst.einstellung, b) * super::punkt_anteil(b.typ) } else { 0.0 };
        let c = pos2(a.x_von(b.frequenz), a.y_von(db).clamp(feld.top() + 4.0, feld.bottom() - 4.0));
        pf.circle_filled(c, punkt + 1.0, hex(0x0d0d0f));
        pf.circle_filled(c, punkt, deck(bandfarbe(b.platz), dimm * if b.an { 1.0 } else { 0.4 }));
    }
    p.rect_stroke(r, 6.0, Stroke::new(if selbst { 1.5 } else { 1.0 }, if selbst { PAL.akzent } else if aktiv { hex(0x4a4852) } else { hex(0x2c262d) }), egui::StrokeKind::Inside);

    // oben links Umgehen, oben rechts der Anzeigebereich
    let hilfe = if inst.umgangen { format!("Instanz {name} einschalten") } else { format!("Instanz {name} umgehen") };
    let ur = Rect::from_center_size(pos2(r.left() + 15.0, r.top() + 14.0), egui::Vec2::splat(19.0));
    if vorbild::symbolknopf(ui, &PAL, lid.with(("umgehen", inst.plugin_id.as_str())), ur, Symbol::Ein, &hilfe, Some(if inst.umgangen { PAL.rot_hell } else { PAL.zeichen }), false).clicked() {
        crate::eigen::auftrag(ctx, Auftrag::Umgehen(inst.plugin_id.clone()));
    }
    p.text(pos2(r.right() - 10.0, r.top() + 14.0), Align2::RIGHT_CENTER, format!("{} dB", theme::zahl(a.bereich_db, 0)), theme::schrift_medium(theme::FS_KLEIN), deck(PAL.akzent, if inst.umgangen { 0.4 } else { 0.9 }));

    // Menü rechts in der Mitte (sichtbar, wenn die Maus über der Kachel ist)
    let mr = Rect::from_center_size(pos2(r.right() - 15.0, r.center().y), egui::Vec2::splat(20.0));
    let mresp = ui.interact(mr, lid.with(("menue", inst.plugin_id.as_str())), Sense::click());
    let mname = format!("Instanz {name} Menü");
    mresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &mname));
    let offen = egui::Popup::is_id_open(ctx, egui::Popup::default_response_id(&mresp));
    if aktiv || mresp.hovered() || offen {
        if mresp.hovered() || offen {
            p.rect_filled(mr, 4.0, heller(PAL.feld, 16));
        }
        vorbild::symbol(&p, Symbol::PfeilUnten, mr.center(), 10.0, if mresp.hovered() || offen { hex(0xffffff) } else { PAL.text });
    }
    let mut tat = None;
    egui::Popup::menu(&mresp).frame(crate::malen::menue_rahmen()).gap(theme::abstand::XS).width(220.0).show(|ui| {
        crate::malen::menue_buendig(ui);
        if crate::malen::menue_eintrag(ui, "Bänder kopieren", "", !inst.einstellung.baender.is_empty()).clicked() {
            super::kopieren(ui.ctx(), inst.einstellung.baender.clone());
            ui.close();
        }
        crate::malen::menue_trenner(ui);
        if crate::malen::menue_eintrag(ui, "Angleichen …", "", true).on_hover_text("EQ-Angleich: den Klang eines Bezugs lernen und passende Bänder vorschlagen").clicked() {
            tat = Some(Tat::Angleichen);
            ui.close();
        }
    });
    if resp.clicked() {
        tat = Some(Tat::Wechseln);
    }
    tat
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doppelte_namen_bekommen_eine_nummer() {
        let inst = |name: &str, id: &str| Instanz { plugin_id: id.into(), kanal_name: name.into(), farbe: hex(0xffffff), umgangen: false, einstellung: EqEinstellung::default(), geteilt: None };
        let l = [inst("Bass", "a"), inst("Keys", "b"), inst("Bass", "c"), inst("Bass", "d")];
        assert_eq!(namen(&l), ["Bass", "Keys", "Bass (2)", "Bass (3)"]);
    }
}
