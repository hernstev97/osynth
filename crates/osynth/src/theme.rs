//! Gestaltung nach Version F (design/ui-vorschlaege/f-flach.html): flach, keine Verläufe,
//! keine Schatten, Inter mit gleich breiten Ziffern, harte Farbgrenzen bei Pegeln.
//! Alle Farben und Maße der Oberfläche kommen von hier.
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

// Flächen
pub const APP: Color32 = rgb(0x1b1b1d);
pub const PANEL: Color32 = rgb(0x232325);
pub const HEAD: Color32 = rgb(0x28282a);
pub const WELL: Color32 = rgb(0x161617);
pub const CTL: Color32 = rgb(0x333336);
pub const CTL_HI: Color32 = rgb(0x45454a);
// Linien
pub const LINE: Color32 = rgb(0x111112);
pub const HAIR: Color32 = rgb(0x2e2e31);
pub const DIV: Color32 = rgb(0x1d1d1f);
pub const GRID: Color32 = rgb(0x262628);
pub const SECTION: Color32 = rgb(0x323235);
// Text
pub const T_HI: Color32 = rgb(0xf4f4f5);
pub const T: Color32 = rgb(0xdcdcdf);
pub const T_2: Color32 = rgb(0x9d9da3);
pub const T_3: Color32 = rgb(0x6b6b71);
// Akzente
pub const AMBER: Color32 = rgb(0xefb03a);
pub const AMBER_TEXT: Color32 = rgb(0x24190a);
pub const GREEN: Color32 = rgb(0x5cc26a);
pub const RED: Color32 = rgb(0xe4554a);
pub const YELLOW: Color32 = rgb(0xe8c33f);
pub const YELLOW_TEXT: Color32 = rgb(0x231b02);
// Drehregler
pub const KNOB_TRACK: Color32 = rgb(0x3a3a3e);
pub const KNOB_CAP: Color32 = rgb(0x2c2c2f);
pub const KNOB_POINTER: Color32 = rgb(0xf4f4f5);
pub const KNOB_VALUE: Color32 = rgb(0xcfcfd3);
pub const FADER_CAP: Color32 = rgb(0x515156);
pub const MAKRO_TEXT: Color32 = rgb(0x18181a);

// Raster (OSY-4, Stevens Entscheidung 30.11.: Variante B „FL-nah“). Linien sind weiß mit
// Deckkraft, damit sie auf jeder Unterlage gleich wirken (Fläche, F-Taktstreifen, gewählte
// Spur, Schwarztasten-Zeile). Alle Linien sind 1 physisches Pixel breit.
const fn weiss(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(a, a, a, a)
}
/// Taktstreifen im Arrangement wie in F (Entscheidung 13).
pub const TAKTSTREIFEN: Color32 = rgb(0x2f2f32);
/// Arrangement: Taktlinie
pub const RASTER_TAKT: Color32 = weiss(46);
/// Arrangement: Schlaglinie (Einheit des Nenners)
pub const RASTER_SCHLAG: Color32 = weiss(22);
/// Arrangement: Linie des Rasterwerts (1/16, 1/8 T …)
pub const RASTER_FEIN: Color32 = weiss(10);
/// Pianoroll und Audio-Editor: Taktlinie
pub const ROLL_TAKT: Color32 = weiss(56);
/// Pianoroll und Audio-Editor: Schlaglinie
pub const ROLL_SCHLAG: Color32 = weiss(26);
/// Pianoroll und Audio-Editor: Linie des Rasterwerts
pub const ROLL_FEIN: Color32 = weiss(13);
/// Pianoroll und Audio-Editor: jeder zweite Takt leicht abgesetzt (FL)
pub const ROLL_TAKTBAND: Color32 = weiss(8);
/// Pianoroll: Zeile einer weißen Taste
pub const ROLL_ZEILE_WEISS: Color32 = rgb(0x252528);
/// Pianoroll: Zeile einer schwarzen Taste, dunkler (FL)
pub const ROLL_ZEILE_SCHWARZ: Color32 = rgb(0x19191b);
/// Pianoroll: Trennlinie zwischen zwei Zeilen
pub const ROLL_ZEILENLINIE: Color32 = weiss(5);
/// Pianoroll: Linie unter jedem C
pub const ROLL_OKTAVLINIE: Color32 = weiss(26);

/// Step-Sequencer (OSY-26, Entwurf `design/automation-steps/steps.html`): Step-Knopf aus
pub const STEP_AUS: Color32 = rgb(0x303034);
/// Step-Knopf aus, jede zweite Gruppe etwas heller (FL)
pub const STEP_AUS_GRUPPE: Color32 = rgb(0x3a3a3f);
/// Ring des kleinen Reglers je Zeile
pub const STEP_REGLER: Color32 = rgb(0x55555b);

/// Spurfarben (Index = `osynth_modell::Farbe`)
pub const SPURFARBEN: [Color32; 11] = [
    rgb(0xd4574d), rgb(0xdc8a3a), rgb(0xd6b43e), rgb(0x4a87d3), rgb(0x8a6fc8), rgb(0xc66597),
    rgb(0x5aa957), rgb(0x3ea5b4), rgb(0xad845c), rgb(0x848ca2), rgb(0x85858a),
];
/// Farben der Makrofelder in der Geräte-Kette
pub const MAKROFARBEN: [Color32; 7] = [
    rgb(0xe0c060), rgb(0x9cc461), rgb(0xa897dc), rgb(0xdf98b3), rgb(0x84ade2), rgb(0xe6a264), rgb(0x6cc2a3),
];

pub fn spurfarbe(i: u8) -> Color32 {
    SPURFARBEN[i as usize % SPURFARBEN.len()]
}

/// Pegelanzeige: harte Grenzen grün bis 74 %, gelb bis 90 %, darüber rot (wie in F).
pub fn pegelfarbe(anteil: f32) -> Color32 {
    if anteil < 0.74 { GREEN } else if anteil < 0.90 { YELLOW } else { RED }
}

// Maße (logische Punkte, wie die CSS-Pixel in F)
pub const KOPF_H: f32 = 56.0;
pub const LEISTE_B: f32 = 60.0;
pub const SPURKOPF_B: f32 = 372.0;
pub const WERKZEUG_H: f32 = 40.0;
pub const LINEAL_H: f32 = 40.0;
pub const SPUR_H: f32 = 68.0;
pub const UNTEN_H: f32 = 506.0;
pub const UNTEN_KETTE_H: f32 = 384.0;
/// Höhe des unteren Bereichs als Anteil an der Höhe unter der Kopfzeile, je Reiter
/// (Mixer, Geräte, Editor). Aus F abgeleitet: 506 bzw. 384 Punkte bei 1271 − 56 − 6 = 1209.
pub const UNTEN_ANTEIL: [f32; 3] = [UNTEN_H / 1209.0, UNTEN_KETTE_H / 1209.0, (UNTEN_KETTE_H + 40.0) / 1209.0];

/// Höhe des unteren Bereichs aus Anteil und verfügbarer Höhe; das Arrangement behält
/// mindestens 220 Punkte, der untere Bereich mindestens 140.
pub fn unten_hoehe(anteil: f32, verfuegbar: f32) -> f32 {
    (anteil * verfuegbar).round().clamp(140.0, (verfuegbar - 220.0).max(140.0))
}
pub const PANEL_RADIUS: f32 = 6.0;
pub const CTL_RADIUS: f32 = 5.0;
pub const GRP_H: f32 = 32.0;
pub const GRP_SM_H: f32 = 26.0;
pub const KANAL_B: f32 = 104.0;

/// Schriftfamilien: Proportional = Inter Regular; dazu benannte Schnitte.
pub fn medium() -> FontFamily {
    FontFamily::Name("inter-medium".into())
}
pub fn semibold() -> FontFamily {
    FontFamily::Name("inter-semibold".into())
}
pub fn bold() -> FontFamily {
    FontFamily::Name("inter-bold".into())
}

pub fn schrift(groesse: f32) -> FontId {
    FontId::new(groesse, FontFamily::Proportional)
}
pub fn schrift_medium(groesse: f32) -> FontId {
    FontId::new(groesse, medium())
}
pub fn schrift_semibold(groesse: f32) -> FontId {
    FontId::new(groesse, semibold())
}
pub fn schrift_bold(groesse: f32) -> FontId {
    FontId::new(groesse, bold())
}

/// Inter laden (feste Schnitte 400/500/600/700, Ziffern gleich breit) und egui-Stil setzen.
pub fn einrichten(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let schnitte: [(&str, &'static [u8]); 4] = [
        ("inter-regular", include_bytes!("../fonts/Inter-Regular.ttf")),
        ("inter-medium", include_bytes!("../fonts/Inter-Medium.ttf")),
        ("inter-semibold", include_bytes!("../fonts/Inter-SemiBold.ttf")),
        ("inter-bold", include_bytes!("../fonts/Inter-Bold.ttf")),
    ];
    let fallback: Vec<String> = fonts.families[&FontFamily::Proportional].clone();
    for (name, bytes) in schnitte {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
        let mut fam = vec![name.to_string()];
        fam.extend(fallback.iter().cloned());
        if name == "inter-regular" {
            fonts.families.insert(FontFamily::Proportional, fam);
        } else {
            fonts.families.insert(FontFamily::Name(name.into()), fam);
        }
    }
    ctx.set_fonts(fonts);

    let mut v = egui::Visuals::dark();
    v.panel_fill = APP;
    v.window_fill = PANEL;
    v.extreme_bg_color = WELL;
    v.faint_bg_color = HEAD;
    v.override_text_color = Some(T);
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.window_stroke = egui::Stroke::new(1.0, LINE);
    v.selection.bg_fill = CTL_HI;
    v.selection.stroke = egui::Stroke::new(1.0, T_HI);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = egui::CornerRadius::same(CTL_RADIUS as u8);
        w.bg_stroke = egui::Stroke::NONE;
        w.expansion = 0.0;
    }
    v.widgets.inactive.bg_fill = CTL;
    v.widgets.inactive.weak_bg_fill = CTL;
    v.widgets.hovered.bg_fill = CTL_HI;
    v.widgets.hovered.weak_bg_fill = CTL_HI;
    v.widgets.active.bg_fill = CTL_HI;
    v.widgets.active.weak_bg_fill = CTL_HI;
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.all_styles_mut(|s| {
        s.text_styles.insert(egui::TextStyle::Body, schrift(13.0));
        s.text_styles.insert(egui::TextStyle::Button, schrift_medium(13.0));
        s.text_styles.insert(egui::TextStyle::Small, schrift(11.0));
        s.text_styles.insert(egui::TextStyle::Heading, schrift_semibold(15.0));
        s.text_styles.insert(egui::TextStyle::Monospace, schrift(12.0));
    });
}

/// Rundet eine logische Koordinate auf die Mitte eines physischen Pixels (für 1-px-Linien).
pub fn snap(v: f32, ppp: f32) -> f32 {
    ((v * ppp).floor() + 0.5) / ppp
}

/// Zahl mit echtem Minuszeichen und deutschem Komma, z. B. „−3,2“.
pub fn zahl(v: f64, stellen: usize) -> String {
    let s = format!("{:.*}", stellen, v.abs()).replace('.', ",");
    if v < 0.0 && s.chars().any(|c| c.is_ascii_digit() && c != '0') { format!("−{s}") } else { s }
}

/// dB-Anzeige „−3,2 dB“, „−∞“ für Stille.
pub fn db(v: f64) -> String {
    if !v.is_finite() || v <= -144.0 { "−∞".into() } else { format!("{} dB", zahl(v, 1)) }
}

/// Panorama-Anzeige wie in F (`fmtPan`: Prozent, ±100): „C“, „L18“, „R5“.
pub fn pan(p: f64) -> String {
    let x = (p * 100.0).round() as i32;
    match x {
        0 => "C".into(),
        x if x < 0 => format!("L{}", -x),
        x => format!("R{x}"),
    }
}

#[cfg(test)]
mod tests_unten {
    use super::*;

    #[test]
    fn unten_wie_f_und_nach_fenster() {
        // F: 2259 × 1271 → genau 506 bzw. 384
        assert_eq!(unten_hoehe(UNTEN_ANTEIL[0], 1209.0), 506.0);
        assert_eq!(unten_hoehe(UNTEN_ANTEIL[1], 1209.0), 384.0);
        // 1920 × 1080 (HDMI-A-1): kleiner, das Arrangement behält mehr
        let h = 1080.0 - 56.0 - 6.0;
        assert!((unten_hoehe(UNTEN_ANTEIL[0], h) - 426.0).abs() <= 1.0);
        // sehr niedriges Fenster: Arrangement mindestens 220
        assert_eq!(unten_hoehe(0.9, 500.0), 280.0);
    }
}
