//! Farbcodierte, hängende Bezier-Patchkabel & Drag-to-Patch-Interaktion für OSYNTH Modular.
//!
//! Alle Farben, Radien und Strichstärken stammen ausschließlich aus `theme.rs` (100 % Designsystem).
use crate::theme;
use eframe::egui::epaint::CubicBezierShape;
use eframe::egui::{self, Color32, Id, Painter, Pos2, Shape, Stroke, pos2, vec2};
use osynth_modell::modular::{MODULAR_KABEL_FARBEN, ModularEinstellung, PatchKabel};
use std::collections::HashMap;

/// Eindeutiger Schlüssel einer Patch-Buchse `(modul_id, ist_ausgang, port)`.
pub type BuchsenSchluessel = (u32, bool, u8);

/// Gesammelte Bildschirm-Mittelpunkte aller gezeichneten Buchsen in diesem Frame.
pub type BuchsenKarte = HashMap<BuchsenSchluessel, Pos2>;

/// Laufender Kabel-Ziehvorgang (im temporären egui-Speicher je Plugin-Instanz).
#[derive(Clone, Debug)]
pub struct KabelZiehZustand {
    pub start: BuchsenSchluessel,
    pub farbe: u8,
}

fn zieh_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-modular-kabel-drag", plugin_id))
}

pub fn laufender_zug(ctx: &egui::Context, plugin_id: &str) -> Option<KabelZiehZustand> {
    ctx.data(|d| d.get_temp::<Option<KabelZiehZustand>>(zieh_id(plugin_id))).flatten()
}

pub fn zug_setzen(ctx: &egui::Context, plugin_id: &str, z: Option<KabelZiehZustand>) {
    ctx.data_mut(|d| d.insert_temp(zieh_id(plugin_id), z));
}

/// 8 kontrastreiche Eurorack-Kabelfarben aus der semantischen OSYNTH-Palette.
pub fn kabel_farbe(idx: u8) -> Color32 {
    match (idx as usize) % MODULAR_KABEL_FARBEN {
        0 => theme::akzent(),
        1 => theme::eis(),
        2 => theme::amber(),
        3 => theme::green(),
        4 => theme::violett(),
        5 => theme::red(),
        6 => theme::blau(),
        _ => theme::yellow(),
    }
}

/// Prüft, ob ein Ziel-Port kompatibel zu einem laufenden Drag ist (Ausgang ↔ Eingang).
pub fn ist_kompatibles_ziel(start: BuchsenSchluessel, ziel: BuchsenSchluessel) -> bool {
    start.1 != ziel.1
}

/// Verbindet zwei kompatible Buchsen unabhängig von der Ziehrichtung (Out→In oder In→Out).
pub fn verbinden_aus_zug(
    e: &mut ModularEinstellung,
    start: BuchsenSchluessel,
    ziel: BuchsenSchluessel,
) -> bool {
    if !ist_kompatibles_ziel(start, ziel) {
        return false;
    }
    let (q, z) = if start.1 { (start, ziel) } else { (ziel, start) };
    e.kabel_verbinden(q.0, q.2, z.0, z.2).is_some()
}

/// Berechnet die kubische Bezier-Kurve eines natürlich durchhängenden Eurorack-Kabels.
fn kabel_kurve(a: Pos2, b: Pos2) -> [Pos2; 4] {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let dist = (dx * dx + dy * dy).sqrt();
    // Natürlicher Schwerkraft-Durchhang: kurz = leicht gebogen, lang = satt durchhängend
    let durchhang = (28.0 + dist * 0.22).clamp(28.0, 128.0);
    let c1 = pos2(a.x + dx * 0.22, a.y.max(b.y) * 0.25 + a.y * 0.75 + durchhang);
    let c2 = pos2(b.x - dx * 0.22, a.y.max(b.y) * 0.25 + b.y * 0.75 + durchhang);
    [a, c1, c2, b]
}

/// Zeichnet ein einzelnes hängendes Bezier-Patchkabel mit Schatten, Mantel, Glanzlicht und Steckern.
pub fn kabel_zeichnen(p: &Painter, a: Pos2, b: Pos2, farbe: Color32, alpha: f32, hervorgehoben: bool) {
    let alpha = alpha.clamp(0.15, 1.0);
    let punkte = kabel_kurve(a, b);
    let schatten_punkte = [
        punkte[0] + vec2(0.0, 2.5),
        punkte[1] + vec2(0.0, 4.0),
        punkte[2] + vec2(0.0, 4.0),
        punkte[3] + vec2(0.0, 2.5),
    ];

    let staerke = if hervorgehoben { 4.4 } else { 3.6 };

    // 1. Weicher Schlagschatten unter dem Kabel
    let schatten = theme::deckend(theme::oled(), 0.34 * alpha);
    p.add(Shape::CubicBezier(CubicBezierShape::from_points_stroke(
        schatten_punkte,
        false,
        Color32::TRANSPARENT,
        Stroke::new(staerke + 1.8, schatten),
    )));

    // 2. Äußere Kabel-Kontur für saubere Trennung in Nacht-Alu und Alu-Hell
    let rand = theme::deckend(theme::mischen(farbe, theme::oled(), 0.45), 0.90 * alpha);
    p.add(Shape::CubicBezier(CubicBezierShape::from_points_stroke(
        punkte,
        false,
        Color32::TRANSPARENT,
        Stroke::new(staerke + 1.0, rand),
    )));

    // 3. Farbiger Kabelmantel
    let mantel = theme::deckend(farbe, 0.94 * alpha);
    p.add(Shape::CubicBezier(CubicBezierShape::from_points_stroke(
        punkte,
        false,
        Color32::TRANSPARENT,
        Stroke::new(staerke, mantel),
    )));

    // 4. Feiner Glanzstreifen oben auf dem Kabel
    let glanz = theme::deckend(theme::mischen(farbe, theme::WEISS, 0.42), 0.55 * alpha);
    let glanz_punkte = [
        punkte[0] + vec2(0.0, -0.7),
        punkte[1] + vec2(0.0, -0.7),
        punkte[2] + vec2(0.0, -0.7),
        punkte[3] + vec2(0.0, -0.7),
    ];
    p.add(Shape::CubicBezier(CubicBezierShape::from_points_stroke(
        glanz_punkte,
        false,
        Color32::TRANSPARENT,
        Stroke::new(1.2, glanz),
    )));

    // 5. Stecker-Kappen auf beiden Buchsen
    for ende in [a, b] {
        p.circle_filled(ende, 5.4, theme::deckend(theme::oled(), 0.72 * alpha));
        p.circle_filled(ende, 4.0, mantel);
        p.circle_filled(ende, 1.8, theme::deckend(theme::mischen(farbe, theme::WEISS, 0.5), 0.85 * alpha));
    }
}

/// Zeichnet alle gesteckten Kabel und ein optionales Live-Vorschaukabel beim Ziehen.
pub fn alle_kabel_zeichnen(
    p: &Painter,
    kabel: &[PatchKabel],
    karte: &BuchsenKarte,
    alpha: f32,
    zug: Option<&KabelZiehZustand>,
    maus: Option<Pos2>,
    ziel_hover: Option<BuchsenSchluessel>,
) {
    for k in kabel {
        let Some(&a) = karte.get(&(k.quelle_modul, true, k.quelle_port)) else {
            continue;
        };
        let Some(&b) = karte.get(&(k.ziel_modul, false, k.ziel_port)) else {
            continue;
        };
        kabel_zeichnen(p, a, b, kabel_farbe(k.farbe), alpha, false);
    }

    if let (Some(z), Some(pos_maus)) = (zug, maus)
        && let Some(&start_pos) = karte.get(&z.start)
    {
        let ziel_pos = ziel_hover
            .and_then(|zh| karte.get(&zh).copied())
            .unwrap_or(pos_maus);
        kabel_zeichnen(p, start_pos, ziel_pos, kabel_farbe(z.farbe), 0.95, true);
    }
}
