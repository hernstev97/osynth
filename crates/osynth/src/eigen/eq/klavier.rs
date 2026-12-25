//! Klaviatur am unteren Rand des Displays (statt der Frequenzzahlen) und Notennamen.
//!
//! Die Klaviatur liegt auf der logarithmischen Frequenzachse: Jeder Halbton ist gleich breit.
//! Hervorgehoben sind die 88 Tasten von A0 (27,5 Hz) bis C8 (4186 Hz), C4 ist das mittlere C.
//! Jedes Band hat einen Punkt auf seiner Taste: Klick rastet die Frequenz auf den Ton, Ziehen
//! ändert sie in Halbtonschritten.
use super::anzeige::Plan;
use super::{PAL, aendern, bandfarbe};
use crate::eigen::Umfeld;
use crate::eigen::vorbild::{self, deck, heller, hex};
use crate::theme;
use eframe::egui::{self, Align2, Id, Rect, Sense, Stroke, Ui, pos2, vec2};
use osynth_modell::{EQ_BAENDER, EqEinstellung, eq_param};

/// Höhe der Klaviatur in Punkten
pub const HOEHE: f32 = 22.0;
/// tiefste und höchste hervorgehobene Taste (MIDI): A0 und C8
pub const TON_MIN: i32 = 21;
pub const TON_MAX: i32 = 108;
const NAMEN: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const SCHWARZ: [bool; 12] = [false, true, false, true, false, false, true, false, true, false, true, false];
const TRENNER: egui::Color32 = hex(0x686d7c);

/// Ton (MIDI-Nummer, gebrochen) einer Frequenz: 69 = A4 = 440 Hz.
pub fn ton_von(f: f64) -> f64 {
    69.0 + 12.0 * (f.max(1e-6) / 440.0).log2()
}

/// Frequenz eines Tons.
pub fn frequenz_von(ton: f64) -> f64 {
    440.0 * 2f64.powf((ton - 69.0) / 12.0)
}

/// Frequenz des nächsten Tons.
pub fn rasten(f: f64) -> f64 {
    frequenz_von(ton_von(f).round())
}

/// Name des Tons mit Oktave („C4“ ist das mittlere C).
pub fn tonname(ton: i32) -> String {
    format!("{}{}", NAMEN[ton.rem_euclid(12) as usize], ton.div_euclid(12) - 1)
}

/// Notenname einer Frequenz mit Abweichung in Cent: „G4 +00“, „A#2 −31“.
pub fn notenname(f: f64) -> String {
    let t = ton_von(f);
    let n = t.round();
    let cent = ((t - n) * 100.0).round() as i32;
    format!("{} {}{:02}", tonname(n as i32), if cent < 0 { "−" } else { "+" }, cent.abs())
}

/// Text → Frequenz, wenn er eine Note nennt: „A4“, „c#2“, „Bb1“, „C#2+13“ (Cent), auch „H“
/// für B. `None`, wenn es keine Note ist.
pub fn note_lesen(text: &str) -> Option<f64> {
    let t: Vec<char> = text.trim().replace('−', "-").replace(' ', "").chars().collect();
    let grund = match t.first()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' | 'H' => 11,
        _ => return None,
    };
    let mut i = 1;
    let mut halb = 0;
    match t.get(i) {
        Some('#') => {
            halb = 1;
            i += 1;
        }
        Some('b') => {
            halb = -1;
            i += 1;
        }
        _ => {}
    }
    // Oktave: optionales Minus und Ziffern
    let anfang = i;
    if t.get(i) == Some(&'-') {
        i += 1;
    }
    while t.get(i).is_some_and(|c| c.is_ascii_digit()) {
        i += 1;
    }
    let oktave: i32 = t[anfang..i].iter().collect::<String>().parse().ok()?;
    let cent: f64 = if i < t.len() {
        let rest: String = t[i..].iter().collect();
        if !rest.starts_with(['+', '-']) {
            return None;
        }
        rest.trim_start_matches('+').parse().ok()?
    } else {
        0.0
    };
    let ton = (oktave + 1) * 12 + grund + halb;
    (0..=135).contains(&ton).then(|| frequenz_von(ton as f64 + cent / 100.0))
}

/// Fläche der Klaviatur im Display.
pub(crate) fn flaeche(plan: &Plan) -> Rect {
    Rect::from_min_max(pos2(plan.display.left() + 38.0, plan.display.bottom() - HOEHE - 3.0), pos2(plan.kurven_rechts, plan.display.bottom() - 3.0))
}

/// Klaviatur zeichnen und bedienen. `gedimmt`: Bänder treten zurück (Spektrum eingefroren).
pub(crate) fn leiste(ui: &mut Ui, plan: &Plan, e: &mut EqEinstellung, u: &Umfeld, gewaehlt: &[u8]) {
    let ctx = ui.ctx().clone();
    let r = flaeche(plan);
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let id = Id::unique(("osynth-eq-klaviatur", u.plugin_id));
    let grund = ui.interact(r, id, Sense::hover());
    grund.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Klaviatur"));
    let x_ton = |t: f64| plan.a.x_von(frequenz_von(t));
    let erster = (ton_von(plan.a.f_von(r.left())).floor() as i32 - 1).max(0);
    let letzter = (ton_von(plan.a.f_von(r.right())).ceil() as i32 + 1).min(135);
    let maus_ton = grund.hover_pos().map(|m| ton_von(plan.a.f_von(m.x)).round() as i32);
    // weiße Tasten: dunkle Felder, helle Trennstriche
    p.rect_filled(r, 2.0, hex(0x15141a));
    for t in erster..=letzter {
        let im_klavier = (TON_MIN..=TON_MAX).contains(&t);
        let hell = if im_klavier { 1.0 } else { 0.35 };
        let k = t.rem_euclid(12) as usize;
        let (x0, x1) = (x_ton(t as f64 - 0.5), x_ton(t as f64 + 0.5));
        if SCHWARZ[k] {
            // schwarze Taste: kurzer hellerer Balken von oben; die weißen Nachbarn treffen sich darunter
            let xm = (x0 + x1) * 0.5;
            p.line_segment([pos2(xm, r.top() + HOEHE * 0.62), pos2(xm, r.bottom())], Stroke::new(1.0, deck(TRENNER, 0.55 * hell)));
            let b = (x1 - x0) * 0.62;
            let farbe = if maus_ton == Some(t) { heller(TRENNER, 60) } else { deck(TRENNER, 0.9 * hell) };
            p.rect_filled(Rect::from_min_max(pos2(xm - b * 0.5, r.top()), pos2(xm + b * 0.5, r.top() + HOEHE * 0.62)), 1.0, farbe);
        } else {
            if maus_ton == Some(t) {
                // die weiße Taste reicht bis zur Mitte der schwarzen Nachbarn
                let links = if SCHWARZ[(k + 11) % 12] { x_ton(t as f64 - 1.0) } else { x0 };
                let rechts = if SCHWARZ[(k + 1) % 12] { x_ton(t as f64 + 1.0) } else { x1 };
                p.rect_filled(Rect::from_min_max(pos2(links, r.top()), pos2(rechts, r.bottom())), 0.0, deck(hex(0xffffff), 0.16));
            }
            // Grenze zur nächsten weißen Taste ohne schwarze dazwischen (E/F, B/C): durchgehender Strich
            if !SCHWARZ[(k + 1) % 12] {
                p.line_segment([pos2(x1, r.top()), pos2(x1, r.bottom())], Stroke::new(1.0, deck(TRENNER, 0.55 * hell)));
            }
        }
    }
    // Schildchen mit dem Ton unter der Maus
    if let (Some(t), Some(m)) = (maus_ton, grund.hover_pos()) {
        let pf = ui.painter();
        let text = tonname(t);
        let g = pf.layout_no_wrap(text, theme::schrift_medium(theme::FS_KLEIN), PAL.text_hell);
        let feld = Rect::from_center_size(pos2(m.x, r.top() - 11.0), vec2(g.size().x + 10.0, 15.0));
        pf.rect_filled(feld, 4.0, deck(PAL.tafel[0], 0.95));
        pf.galley(pos2((feld.center().x - g.size().x * 0.5).round(), feld.center().y - g.size().y * 0.5), g, PAL.text_hell);
    }
    // Punkt je Band auf seiner Taste
    let pf = ui.painter().clone();
    let plaetze: Vec<(u8, f64, bool)> = e.baender.iter().filter(|b| usize::from(b.platz) < EQ_BAENDER).map(|b| (b.platz, b.frequenz, b.an)).collect();
    for (platz, f, an) in plaetze {
        let c = pos2(plan.a.x_von(f), r.center().y + 1.0);
        if c.x < r.left() - 4.0 || c.x > r.right() + 4.0 {
            continue;
        }
        let pr = ui.interact(Rect::from_center_size(c, vec2(14.0, HOEHE)), id.with(("band", platz)), Sense::click_and_drag());
        let name = format!("Band {} Ton", usize::from(platz) + 1);
        pr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, &name));
        let farbe = deck(bandfarbe(platz), if an { 1.0 } else { 0.4 });
        let sel = gewaehlt.contains(&platz);
        if sel || pr.hovered() || pr.dragged() {
            vorbild::gluehen(&pf, c, 5.0, 4.0, deck(bandfarbe(platz), 0.4));
        }
        pf.circle_filled(c, 5.5, farbe);
        pf.circle_stroke(c, 5.5, Stroke::new(1.0, if sel { hex(0xffffff) } else { hex(0x0d0d0f) }));
        let pid = eq_param::band(platz, eq_param::FREQUENZ);
        if pr.clicked() {
            aendern(&ctx, e, u, &pr, pid, rasten(f));
        }
        if pr.dragged()
            && let Some(m) = pr.interact_pointer_pos()
        {
            let ziel = rasten(plan.a.f_von(m.x.clamp(r.left(), r.right())));
            aendern(&ctx, e, u, &pr, pid, ziel);
        }
        if pr.hovered() || pr.dragged() {
            ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            let jetzt = e.band(platz).map(|b| b.frequenz).unwrap_or(f);
            pf.text(pos2(c.x, r.top() - 12.0), Align2::CENTER_CENTER, notenname(jetzt), theme::schrift_medium(theme::FS_KLEIN), PAL.text_hell);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toene_und_namen() {
        assert_eq!(ton_von(440.0), 69.0);
        assert!((frequenz_von(60.0) - 261.6256).abs() < 1e-3);
        assert_eq!(tonname(60), "C4");
        assert_eq!(tonname(21), "A0");
        assert_eq!(tonname(108), "C8");
        assert_eq!(notenname(392.0), "G4 +00");
        assert_eq!(notenname(440.0 * 2f64.powf(0.31 / 12.0)), "A4 +31");
        assert_eq!(notenname(116.54 * 2f64.powf(-0.31 / 12.0)), "A#2 −31");
        assert!((rasten(430.0) - 440.0).abs() < 1e-9);
        assert!((rasten(1000.0) - 987.7666).abs() < 1e-3, "1 kHz rastet auf B5");
    }

    #[test]
    fn noten_lesen() {
        assert_eq!(note_lesen("A4"), Some(440.0));
        assert_eq!(note_lesen("a4"), Some(440.0));
        assert!((note_lesen("C4").unwrap() - 261.6256).abs() < 1e-3);
        assert!((note_lesen("C#2+13").unwrap() - frequenz_von(37.13)).abs() < 1e-6);
        assert!((note_lesen("Bb1").unwrap() - frequenz_von(34.0)).abs() < 1e-6);
        assert!((note_lesen("H3").unwrap() - frequenz_von(59.0)).abs() < 1e-6);
        assert!((note_lesen("A4 −50").unwrap() - frequenz_von(68.5)).abs() < 1e-6);
        // Zahlen und Unsinn sind keine Noten
        assert_eq!(note_lesen("440"), None);
        assert_eq!(note_lesen("2k"), None);
        assert_eq!(note_lesen("A"), None);
        assert_eq!(note_lesen("Q4x"), None);
    }
}
