//! Liste aller Kanal-EQs des Projekts (Vorbild: Instance List): liegt über dem Display, eine
//! Kachel je Instanz mit Spurname, Farbpunkt, kleiner Kurve und Umgehen-Schalter. Ein Klick auf
//! eine Kachel wechselt dieses Fenster auf die Instanz ([`Auftrag::Wechseln`]); die eigene
//! Kachel ist gelb umrandet, ein Klick darauf schließt die Liste.
//!
//! Gezeichnet werden nur die Kacheln im sichtbaren Ausschnitt; die Kurve einer Kachel wird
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

/// Höhe einer Kachel und kleinste Breite (danach richtet sich die Zahl der Spalten)
const KACHEL_H: f32 = 132.0;
const KACHEL_B_MIN: f32 = 300.0;
const LUECKE: f32 = 12.0;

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
    let spalten = (((innen.width() + LUECKE) / (KACHEL_B_MIN + LUECKE)).floor() as usize).max(1);
    let kachel_b = (innen.width() - LUECKE * (spalten - 1) as f32) / spalten as f32;
    let zeilen = rahmen.instanzen.len().div_ceil(spalten);
    let hoehe = zeilen as f32 * (KACHEL_H + LUECKE);
    let mut wechsel = None;
    let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(innen).id_salt(lid));
    kind.set_clip_rect(innen.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical().id_salt(lid.with("lauf")).auto_shrink([false, false]).show_viewport(&mut kind, |ui, sicht| {
        ui.set_height(hoehe);
        let o = ui.min_rect().min;
        for (k, inst) in rahmen.instanzen.iter().enumerate() {
            let (zeile, spalte) = (k / spalten, k % spalten);
            let r = Rect::from_min_size(pos2(o.x + spalte as f32 * (kachel_b + LUECKE), o.y + zeile as f32 * (KACHEL_H + LUECKE)), vec2(kachel_b, KACHEL_H));
            // Sichtbereich: Kacheln außerhalb werden weder gezeichnet noch bedient
            if r.bottom() - o.y < sicht.top() || r.top() - o.y > sicht.bottom() {
                continue;
            }
            let selbst = inst.plugin_id == u.plugin_id;
            if kachel(ui, &ctx, lid, r, inst, &namen[k], selbst) {
                wechsel = Some(inst.plugin_id.clone());
            }
        }
    });
    if rahmen.instanzen.is_empty() {
        ui.painter().text(flaeche.center(), Align2::CENTER_CENTER, "Kein Kanal-EQ im Projekt", theme::schrift(theme::FS_TEXT), PAL.text_matt);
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

/// Eine Kachel. Liefert `true`, wenn sie angeklickt wurde.
fn kachel(ui: &mut Ui, ctx: &egui::Context, lid: Id, r: Rect, inst: &Instanz, name: &str, selbst: bool) -> bool {
    let resp = ui.interact(r, lid.with(("kachel", inst.plugin_id.as_str())), Sense::click());
    let beschriftung = format!("Instanz {name}");
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selbst, &beschriftung));
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let aktiv = resp.hovered();
    p.rect_filled(r, 6.0, if aktiv { heller(hex(0x1b191f), 8) } else { hex(0x1b191f) });
    p.rect_stroke(r, 6.0, Stroke::new(if selbst { 1.5 } else { 1.0 }, if selbst { PAL.akzent } else if aktiv { hex(0x4a4852) } else { hex(0x2c262d) }), egui::StrokeKind::Inside);
    // Kopf: Umgehen, Farbpunkt, Name
    let kopf_y = r.top() + 15.0;
    let hilfe = if inst.umgangen { format!("Instanz {name} einschalten") } else { format!("Instanz {name} umgehen") };
    let ur = Rect::from_center_size(pos2(r.left() + 16.0, kopf_y), egui::Vec2::splat(19.0));
    if vorbild::symbolknopf(ui, &PAL, lid.with(("umgehen", inst.plugin_id.as_str())), ur, Symbol::Ein, &hilfe, Some(if inst.umgangen { PAL.rot_hell } else { PAL.akzent }), false).clicked() {
        crate::eigen::auftrag(ctx, Auftrag::Umgehen(inst.plugin_id.clone()));
    }
    p.circle_filled(pos2(r.left() + 36.0, kopf_y), 4.0, inst.farbe);
    widgets::text_gekuerzt(&p, Rect::from_x_y_ranges(r.left() + 46.0..=r.right() - 54.0, r.top()..=r.top() + 30.0), Align2::LEFT_CENTER, name, theme::schrift_medium(theme::FS_TEXT), if inst.umgangen { PAL.text_matt } else { PAL.text_hell });
    p.text(pos2(r.right() - 10.0, kopf_y), Align2::RIGHT_CENTER, format!("{} dB", theme::zahl(inst.einstellung.bereich_db, 0)), theme::schrift_medium(theme::FS_KLEIN), deck(PAL.akzent, if inst.umgangen { 0.4 } else { 0.9 }));

    // kleine Anzeige: Raster, Nulllinie, Summenkurve, Bandpunkte
    let feld = Rect::from_min_max(pos2(r.left() + 8.0, r.top() + 30.0), pos2(r.right() - 8.0, r.bottom() - 8.0));
    p.rect_filled(feld, 4.0, hex(0x121014));
    let a = Achsen::neu(feld, 20.0, 20_000.0, inst.einstellung.bereich_db, 10.0, 10.0);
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
    kurve::linie(&pf, &pts, 1.6, deck(KURVE, dimm));
    for b in &inst.einstellung.baender {
        let db = if b.typ.hat_gain() { soll::band_gain(&inst.einstellung, b) } else { 0.0 };
        let c = pos2(a.x_von(b.frequenz), a.y_von(db).clamp(feld.top() + 4.0, feld.bottom() - 4.0));
        pf.circle_filled(c, 4.0, hex(0x0d0d0f));
        pf.circle_filled(c, 3.0, deck(bandfarbe(b.platz), dimm * if b.an { 1.0 } else { 0.4 }));
    }
    resp.clicked()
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
