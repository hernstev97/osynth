//! Schlanke Bildlaufleiste (OSY-3), flach im Stil von F: Spur in der Panelfarbe, Griff als
//! abgerundeter Balken in `CTL_HI`, heller beim Überfahren und Ziehen.
//!
//! Übergangsmodul von Paket P (Pianoroll). Paket S baut dieselbe Leiste in `widgets.rs`;
//! beim Zusammenführen ersetzt der Hauptagent dieses Modul durch die gemeinsame Leiste. Die
//! Schnittstelle ist darum bewusst klein: Inhaltsbereich, sichtbarer Bereich, Rückgabe des
//! neuen Versatzes.
use crate::malen;
use crate::theme;
use eframe::egui::{self, Color32, CornerRadius, Id, Rect, Sense, pos2, vec2};

/// Dicke der Leiste in Punkten.
pub const DICKE: f32 = 10.0;
/// kürzester Griff in Punkten
const GRIFF_MIN: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Richtung {
    Waagrecht,
    Senkrecht,
}

/// Lage des Griffs entlang der Leiste (Anfang, Länge in Punkten) für `laenge` Punkte Leiste.
/// `inhalt` = (anfang, ende) des ganzen Bereichs, `sichtbar` = (anfang, länge) des
/// Ausschnitts, beides in derselben Einheit (z. B. Schläge oder Halbtöne).
pub fn griff(laenge: f32, inhalt: (f64, f64), sichtbar: (f64, f64)) -> (f32, f32) {
    let (a, e) = (inhalt.0.min(sichtbar.0), inhalt.1.max(sichtbar.0 + sichtbar.1));
    let gesamt = (e - a).max(1e-9);
    let g = ((sichtbar.1 / gesamt) as f32 * laenge).clamp(GRIFF_MIN.min(laenge), laenge);
    let frei = (laenge - g).max(0.0);
    let spiel = (gesamt - sichtbar.1).max(1e-9);
    let x = (((sichtbar.0 - a) / spiel) as f32 * frei).clamp(0.0, frei);
    (x, g)
}

/// Umkehrung von [`griff`]: Griffanfang in Punkten → Anfang des Ausschnitts.
pub fn versatz(laenge: f32, inhalt: (f64, f64), sichtbar: (f64, f64), griff_x: f32) -> f64 {
    let (a, e) = (inhalt.0.min(sichtbar.0), inhalt.1.max(sichtbar.0 + sichtbar.1));
    let gesamt = (e - a).max(1e-9);
    let (_, g) = griff(laenge, inhalt, sichtbar);
    let frei = (laenge - g).max(1e-6);
    let spiel = (gesamt - sichtbar.1).max(0.0);
    a + (griff_x.clamp(0.0, frei) / frei) as f64 * spiel
}

/// Leiste in `rect` zeichnen und bedienen. Ziehen am Griff verschiebt, Klick daneben
/// springt seitenweise (wie Logic). Liefert den neuen Anfang des Ausschnitts, wenn er sich
/// ändern soll.
pub fn bildlaufleiste(ui: &mut egui::Ui, rect: Rect, id: Id, richtung: Richtung, inhalt: (f64, f64), sichtbar: (f64, f64)) -> Option<f64> {
    let ppp = ui.ctx().pixels_per_point();
    let rect = malen::px_rect(rect, ppp);
    let waag = richtung == Richtung::Waagrecht;
    let laenge = if waag { rect.width() } else { rect.height() } - 4.0;
    let (gx, gl) = griff(laenge, inhalt, sichtbar);
    let anfang = if waag { rect.min.x } else { rect.min.y } + 2.0;
    let griff_r = if waag {
        Rect::from_min_size(pos2(anfang + gx, rect.min.y + 2.0), vec2(gl, rect.height() - 4.0))
    } else {
        Rect::from_min_size(pos2(rect.min.x + 2.0, anfang + gx), vec2(rect.width() - 4.0, gl))
    };
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ScrollBar, true, if waag { "Bildlauf waagrecht" } else { "Bildlauf senkrecht" }));
    // Griffstelle beim Drücken merken (Abstand Zeiger–Griffanfang)
    let mem = id.with("griff");
    let mut neu = None;
    let entlang = |p: egui::Pos2| if waag { p.x } else { p.y };
    if resp.drag_started()
        && let Some(m) = resp.interact_pointer_pos()
    {
        let auf_griff = griff_r.expand(1.0).contains(m);
        let abstand = if auf_griff { entlang(m) - (anfang + gx) } else { gl / 2.0 };
        ui.memory_mut(|mm| mm.data.insert_temp(mem, abstand));
    }
    if resp.dragged()
        && let Some(m) = resp.interact_pointer_pos()
    {
        let abstand: f32 = ui.memory(|mm| mm.data.get_temp(mem)).unwrap_or(gl / 2.0);
        neu = Some(versatz(laenge, inhalt, sichtbar, entlang(m) - anfang - abstand));
    } else if resp.clicked()
        && let Some(m) = resp.interact_pointer_pos()
        && !griff_r.contains(m)
    {
        // seitenweise
        let seite = sichtbar.1 * 0.9;
        let ziel = if entlang(m) < entlang(griff_r.min) { sichtbar.0 - seite } else { sichtbar.0 + seite };
        let max = inhalt.1.max(sichtbar.0 + sichtbar.1) - sichtbar.1;
        neu = Some(ziel.clamp(inhalt.0.min(sichtbar.0), max.max(inhalt.0)));
    }

    let pa = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    pa.rect_filled(rect, 0.0, theme::PANEL);
    if waag {
        malen::hstrich(&pa, rect.min.x, rect.max.x, rect.min.y, theme::LINE);
    } else {
        malen::vstrich(&pa, rect.min.x, rect.min.y, rect.max.y, theme::LINE);
    }
    let aktiv = resp.dragged() || resp.hovered();
    let farbe = if resp.dragged() {
        Color32::from_rgb(0x6a, 0x6a, 0x70)
    } else if aktiv {
        Color32::from_rgb(0x5a, 0x5a, 0x60)
    } else {
        theme::CTL_HI
    };
    let gr = malen::px_rect(griff_r.shrink2(if waag { vec2(0.0, 1.0) } else { vec2(1.0, 0.0) }), ppp);
    let rad = (if waag { gr.height() } else { gr.width() } / 2.0).floor() as u8;
    pa.rect_filled(gr, CornerRadius::same(rad), farbe);
    neu
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn griff_und_versatz_passen_zusammen() {
        // 100 Schläge Inhalt, 25 sichtbar ab 50, Leiste 400 Punkte: Griff 100 lang bei 200
        let (x, g) = griff(400.0, (0.0, 100.0), (50.0, 25.0));
        assert!((g - 100.0).abs() < 1e-3 && (x - 200.0).abs() < 1e-3, "{x} {g}");
        assert!((versatz(400.0, (0.0, 100.0), (50.0, 25.0), x) - 50.0).abs() < 1e-4);
        // ganz links und ganz rechts
        assert_eq!(versatz(400.0, (0.0, 100.0), (50.0, 25.0), -30.0), 0.0);
        assert!((versatz(400.0, (0.0, 100.0), (50.0, 25.0), 1000.0) - 75.0).abs() < 1e-6);
        // alles sichtbar: Griff füllt die Leiste
        let (x, g) = griff(400.0, (0.0, 10.0), (0.0, 20.0));
        assert_eq!((x, g), (0.0, 400.0));
        // Mindestlänge des Griffs
        let (_, g) = griff(400.0, (0.0, 100_000.0), (0.0, 1.0));
        assert_eq!(g, GRIFF_MIN);
    }
}
