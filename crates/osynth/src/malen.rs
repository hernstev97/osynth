//! Zeichenhelfer für C1: Icons aus `design/ui-vorschlaege/icons.js` als Vektoren,
//! Knopfgruppen („grp“ in F), Text mit Laufweite, Pixelraster.
use crate::theme;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    Ui, pos2, vec2,
};
use crate::raster::{Raster, RasterWahl, Stufe, Zeitachse, rasterlinien};
use crate::tasten::{self, Taste};
use std::f32::consts::PI;

pub use crate::theme::schattieren;

/// Auf ganze physische Pixel runden (für Flächenkanten).
pub fn px(v: f32, ppp: f32) -> f32 {
    (v * ppp).round() / ppp
}

pub fn px_rect(r: Rect, ppp: f32) -> Rect {
    Rect::from_min_max(pos2(px(r.min.x, ppp), px(r.min.y, ppp)), pos2(px(r.max.x, ppp), px(r.max.y, ppp)))
}

/// Senkrechte 1-px-Linie (physisch) bei x, scharf.
pub fn vlinie(p: &Painter, x: f32, y0: f32, y1: f32, c: Color32) {
    let ppp = p.pixels_per_point();
    let x = theme::snap(x, ppp);
    p.line_segment([pos2(x, y0), pos2(x, y1)], Stroke::new(1.0 / ppp, c)); // ds:ok Rasterlinie, immer 1 Gerätepixel
}

/// Waagrechte 1-px-Linie (physisch) bei y, scharf.
pub fn hlinie(p: &Painter, x0: f32, x1: f32, y: f32, c: Color32) {
    let ppp = p.pixels_per_point();
    let y = theme::snap(y, ppp);
    p.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(1.0 / ppp, c)); // ds:ok Rasterlinie, immer 1 Gerätepixel
}

/// Senkrechte Linie von 1 logischem Punkt Breite (wie CSS `width:1px`), pixelgenau.
pub fn vstrich(p: &Painter, x: f32, y0: f32, y1: f32, c: Color32) {
    let ppp = p.pixels_per_point();
    let x0 = px(x, ppp);
    let b = theme::linie(ppp);
    p.rect_filled(Rect::from_min_max(pos2(x0, y0), pos2(x0 + b, y1)), 0.0, c);
}

/// Waagrechte Linie von 1 logischem Punkt Höhe (CSS `border-bottom:1px`), pixelgenau.
pub fn hstrich(p: &Painter, x0: f32, x1: f32, y: f32, c: Color32) {
    let ppp = p.pixels_per_point();
    let y0 = px(y, ppp);
    let b = theme::linie(ppp);
    p.rect_filled(Rect::from_min_max(pos2(x0, y0), pos2(x1, y0 + b)), 0.0, c);
}

/// Text mit zusätzlicher Laufweite (letter-spacing in F).
pub fn text_gesperrt(p: &Painter, pos: Pos2, anker: Align2, text: &str, font: FontId, farbe: Color32, sperrung: f32) -> Rect {
    let mut job = egui::text::LayoutJob::default();
    job.append(text, 0.0, egui::TextFormat { font_id: font, color: farbe, extra_letter_spacing: sperrung, ..Default::default() });
    let g = p.layout_job(job);
    // Laufweite hängt auch hinter dem letzten Zeichen; für die Ausrichtung abziehen
    let size = g.size() - vec2(sperrung, 0.0);
    let r = anker.anchor_size(pos, size);
    p.galley(r.min, g, farbe);
    r
}

pub fn textbreite(p: &Painter, text: &str, font: FontId) -> f32 {
    p.layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER).size().x
}

/// Text links in `rect`, senkrecht mittig, am Rand abgeschnitten.
pub fn text_in(p: &Painter, rect: Rect, text: &str, font: FontId, farbe: Color32) {
    let g = p.layout_no_wrap(text.to_string(), font, farbe);
    let y = rect.center().y - g.size().y / 2.0;
    p.with_clip_rect(rect.intersect(p.clip_rect())).galley(pos2(rect.min.x, y), g, farbe);
}

// ---------------------------------------------------------------------------
// Icons (24er Raster aus icons.js)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Play,
    Stop,
    Rec,
    Back,
    Rew,
    Fwd,
    Loop,
    Metro,
    Shield,
    History,
    Plus,
    Pointer,
    Pencil,
    Scissors,
    Magnet,
    Grid,
    Drum,
    Score,
    Bars,
    Chevron,
    Dots,
    Wave,
    Keys,
    Save,
    Anschlag,
    Warnung,
    Ordner,
    // Werkzeuge im Arrangement (OSY-54)
    Kleben,
    Solo,
    Stumm,
    Lupe,
    Blende,
    AutomationAuswahl,
    AutomationKurve,
    Marquee,
    Flex,
    Slip,
    Inspektor,
}

struct Ic<'a> {
    p: &'a Painter,
    o: Pos2,
    s: f32,
    c: Color32,
}

impl Ic<'_> {
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        self.o + vec2(x, y) * self.s
    }
    fn w(&self, w: f32) -> f32 {
        w * self.s
    }
    fn linie(&self, pts: &[(f32, f32)], w: f32, rund: bool) {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(Shape::line(v.clone(), Stroke::new(self.w(w), self.c)));
        if rund {
            for q in [v[0], v[v.len() - 1]] {
                self.p.circle_filled(q, self.w(w) / 2.0, self.c);
            }
            for q in &v[1..v.len() - 1] {
                self.p.circle_filled(*q, self.w(w) / 2.0, self.c);
            }
        }
    }
    fn geschlossen(&self, pts: &[(f32, f32)], w: f32) {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(Shape::closed_line(v, Stroke::new(self.w(w), self.c)));
    }
    fn flaeche(&self, pts: &[(f32, f32)]) {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        flaeche_fuellen(self.p, &v, self.c);
    }
    fn kreis(&self, x: f32, y: f32, r: f32, fuellen: bool, w: f32) {
        if fuellen {
            self.p.circle_filled(self.pt(x, y), self.w(r), self.c);
        } else {
            self.p.circle_stroke(self.pt(x, y), self.w(r), Stroke::new(self.w(w), self.c));
        }
    }
    fn rechteck(&self, x: f32, y: f32, b: f32, h: f32, r: f32, farbe: Color32) {
        let rect = Rect::from_min_size(self.pt(x, y), vec2(b, h) * self.s);
        self.p.rect_filled(rect, CornerRadius::same((r * self.s).round() as u8), farbe);
    }
    /// Bogen um (cx, cy) mit Radius rx/ry von Winkel a0 nach a1 (Grad, Bildschirm-Koordinaten).
    fn bogen(&self, cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32) -> Vec<(f32, f32)> {
        let n = ((a1 - a0).abs() / 8.0).ceil().max(2.0) as usize;
        (0..=n)
            .map(|i| {
                let a = (a0 + (a1 - a0) * i as f32 / n as f32) * PI / 180.0;
                (cx + rx * a.cos(), cy + ry * a.sin())
            })
            .collect()
    }
}

fn kubisch(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), out: &mut Vec<(f32, f32)>) {
    for i in 1..=10 {
        let t = i as f32 / 10.0;
        let u = 1.0 - t;
        let x = u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
        let y = u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
        out.push((x, y));
    }
}

/// Icon mittig in `mitte` mit Kantenlänge `groesse` (logische Punkte) zeichnen.
pub fn icon(p: &Painter, icon: Icon, mitte: Pos2, groesse: f32, farbe: Color32) {
    let s = groesse / 24.0;
    let o = mitte - vec2(12.0, 12.0) * s;
    let c = Ic { p, o, s, c: farbe };
    match icon {
        Icon::Play => c.flaeche(&[(7.0, 4.5), (19.5, 12.0), (7.0, 19.5)]),
        Icon::Stop => c.rechteck(6.0, 6.0, 12.0, 12.0, 1.5, farbe),
        Icon::Rec => c.kreis(12.0, 12.0, 6.5, true, 0.0),
        Icon::Back => {
            c.linie(&[(5.0, 5.0), (5.0, 19.0)], 2.0, false);
            c.flaeche(&[(19.0, 5.5), (19.0, 18.5), (8.0, 12.0)]);
            c.geschlossen(&[(19.0, 5.5), (19.0, 18.5), (8.0, 12.0)], 2.0);
        }
        Icon::Rew => {
            c.flaeche(&[(12.0, 6.0), (12.0, 18.0), (3.5, 12.0)]);
            c.flaeche(&[(21.0, 6.0), (21.0, 18.0), (12.5, 12.0)]);
        }
        Icon::Fwd => {
            c.flaeche(&[(12.0, 6.0), (20.5, 12.0), (12.0, 18.0)]);
            c.flaeche(&[(3.0, 6.0), (11.5, 12.0), (3.0, 18.0)]);
        }
        Icon::Loop => {
            let mut a = vec![(4.0, 11.0), (4.0, 9.0)];
            a.extend(c.bogen(7.0, 9.0, 3.0, 3.0, 180.0, 270.0));
            a.extend([(19.0, 6.0), (16.0, 3.0)]);
            c.linie(&a, 2.0, true);
            let mut b = vec![(20.0, 13.0), (20.0, 15.0)];
            b.extend(c.bogen(17.0, 15.0, 3.0, 3.0, 0.0, 90.0));
            b.extend([(5.0, 18.0), (8.0, 21.0)]);
            c.linie(&b, 2.0, true);
        }
        Icon::Metro => {
            c.geschlossen(&[(9.0, 3.0), (15.0, 3.0), (19.0, 21.0), (5.0, 21.0)], 2.0);
            c.linie(&[(12.0, 15.0), (17.0, 7.0)], 2.0, true);
        }
        Icon::Shield | Icon::Warnung => {
            let mut a = vec![(12.0, 3.0), (20.0, 6.0), (20.0, 12.0)];
            kubisch((20.0, 12.0), (20.0, 16.5), (16.6, 20.0), (12.0, 21.0), &mut a);
            kubisch((12.0, 21.0), (7.4, 20.0), (4.0, 16.5), (4.0, 12.0), &mut a);
            a.push((4.0, 6.0));
            c.geschlossen(&a, 2.0);
            if icon == Icon::Shield {
                c.linie(&[(8.5, 12.0), (11.0, 14.5), (15.5, 9.5)], 2.0, true);
            } else {
                c.linie(&[(12.0, 7.5), (12.0, 13.0)], 2.2, true);
                c.kreis(12.0, 16.6, 1.3, true, 0.0);
            }
        }
        Icon::History => {
            let mut a = c.bogen(12.0, 12.0, 8.5, 8.5, 180.0, -134.0);
            a.push((3.5, 8.5));
            c.linie(&a, 2.0, true);
            c.linie(&[(3.5, 3.5), (3.5, 8.5), (8.5, 8.5)], 2.0, true);
            c.linie(&[(12.0, 7.5), (12.0, 12.0), (15.0, 14.0)], 2.0, true);
        }
        Icon::Plus => {
            c.linie(&[(12.0, 5.0), (12.0, 19.0)], 2.2, true);
            c.linie(&[(5.0, 12.0), (19.0, 12.0)], 2.2, true);
        }
        Icon::Pointer => c.flaeche(&[(6.0, 3.0), (18.0, 12.0), (12.5, 13.2), (15.0, 19.0), (12.6, 20.2), (10.0, 14.4), (6.0, 18.0)]),
        Icon::Pencil => c.geschlossen(&[(4.0, 20.0), (5.0, 15.0), (16.0, 4.0), (20.0, 8.0), (9.0, 19.0)], 2.0),
        Icon::Scissors => {
            c.kreis(6.0, 7.0, 2.6, false, 2.0);
            c.kreis(6.0, 17.0, 2.6, false, 2.0);
            c.linie(&[(8.2, 8.5), (20.0, 17.0)], 2.0, true);
            c.linie(&[(8.2, 15.5), (20.0, 7.0)], 2.0, true);
        }
        Icon::Magnet => {
            let mut a = vec![(6.0, 4.0), (6.0, 12.0)];
            a.extend(c.bogen(12.0, 12.0, 6.0, 6.0, 180.0, 0.0));
            a.push((18.0, 4.0));
            c.linie(&a, 2.0, true);
            c.linie(&[(6.0, 8.0), (9.0, 8.0)], 2.0, true);
            c.linie(&[(15.0, 8.0), (18.0, 8.0)], 2.0, true);
        }
        Icon::Grid => {
            for (i, (x, y)) in [3.0, 9.5, 16.0].iter().flat_map(|y| [3.0, 9.5, 16.0].map(|x| (x, *y))).enumerate() {
                let f = if i % 2 == 1 { farbe.gamma_multiply(0.45) } else { farbe };
                c.rechteck(x, y, 5.0, 5.0, 1.0, f);
            }
        }
        Icon::Drum => {
            let mut e = c.bogen(12.0, 8.0, 8.0, 3.0, 0.0, 360.0);
            e.pop();
            c.geschlossen(&e, 2.0);
            let mut a = vec![(4.0, 8.0), (4.0, 16.0)];
            a.extend(c.bogen(12.0, 16.0, 8.0, 3.0, 180.0, 0.0));
            a.push((20.0, 8.0));
            c.linie(&a, 2.0, false);
            c.linie(&[(15.0, 3.0), (19.0, 2.0)], 2.0, true);
            c.linie(&[(9.0, 3.0), (5.0, 2.0)], 2.0, true);
        }
        Icon::Score => {
            c.linie(&[(9.0, 18.0), (9.0, 5.0), (19.0, 3.0), (19.0, 16.0)], 2.0, true);
            c.kreis(6.5, 18.0, 2.5, true, 0.0);
            c.kreis(16.5, 16.0, 2.5, true, 0.0);
            c.kreis(6.5, 18.0, 2.5, false, 2.0);
            c.kreis(16.5, 16.0, 2.5, false, 2.0);
        }
        Icon::Bars => {
            c.rechteck(3.0, 5.0, 12.0, 3.0, 1.0, farbe);
            c.rechteck(7.0, 10.5, 14.0, 3.0, 1.0, farbe);
            c.rechteck(3.0, 16.0, 9.0, 3.0, 1.0, farbe);
        }
        Icon::Chevron => c.linie(&[(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)], 2.2, true),
        Icon::Dots => {
            for x in [6.0, 12.0, 18.0] {
                c.kreis(x, 12.0, 1.8, true, 0.0);
            }
        }
        Icon::Wave => {
            c.linie(&[(3.0, 12.0), (5.0, 12.0)], 2.0, true);
            c.linie(&[(7.0, 8.0), (7.0, 16.0)], 2.0, true);
            c.linie(&[(11.0, 4.0), (11.0, 20.0)], 2.0, true);
            c.linie(&[(15.0, 7.0), (15.0, 17.0)], 2.0, true);
            c.linie(&[(19.0, 10.0), (19.0, 14.0)], 2.0, true);
        }
        Icon::Keys => {
            let r = Rect::from_min_size(c.pt(3.0, 5.0), vec2(18.0, 14.0) * s);
            p.rect_stroke(r, CornerRadius::same((1.5 * s).round() as u8), Stroke::new(c.w(2.0), farbe), StrokeKind::Middle);
            c.linie(&[(9.0, 5.0), (9.0, 19.0)], 2.0, false);
            c.linie(&[(15.0, 5.0), (15.0, 19.0)], 2.0, false);
            for x in [7.0, 11.0, 13.0, 17.0] {
                c.linie(&[(x, 5.0), (x, 13.0)], 2.6, false);
            }
        }
        Icon::Save => {
            c.geschlossen(&[(5.0, 4.0), (16.0, 4.0), (19.0, 7.0), (19.0, 20.0), (5.0, 20.0)], 2.0);
            c.linie(&[(8.0, 4.0), (8.0, 9.0), (15.0, 9.0), (15.0, 4.0)], 2.0, false);
            c.linie(&[(8.0, 20.0), (8.0, 14.0), (16.0, 14.0), (16.0, 20.0)], 2.0, false);
        }
        Icon::Anschlag => {
            c.linie(&[(7.0, 20.0), (7.0, 10.0)], 2.0, true);
            c.kreis(7.0, 8.0, 2.4, true, 0.0);
            c.linie(&[(16.0, 20.0), (16.0, 6.0)], 2.0, true);
            c.kreis(16.0, 4.5, 2.4, true, 0.0);
        }
        Icon::Ordner => {
            c.geschlossen(&[(3.5, 6.0), (9.5, 6.0), (11.5, 8.0), (20.5, 8.0), (20.5, 19.0), (3.5, 19.0)], 2.0);
        }
        // zwei Clips, in der Mitte verbunden
        Icon::Kleben => {
            c.geschlossen(&[(3.0, 7.0), (10.0, 7.0), (10.0, 17.0), (3.0, 17.0)], 2.0);
            c.geschlossen(&[(14.0, 7.0), (21.0, 7.0), (21.0, 17.0), (14.0, 17.0)], 2.0);
            c.rechteck(9.0, 10.5, 6.0, 3.0, 0.0, farbe);
        }
        // Kopfhörer: nur diesen Clip abhören
        Icon::Solo => {
            let mut a = vec![(4.5, 15.0)];
            a.extend(c.bogen(12.0, 13.0, 7.5, 8.0, 180.0, 360.0));
            a.push((19.5, 15.0));
            c.linie(&a, 2.0, false);
            c.rechteck(3.0, 13.0, 4.5, 7.5, 1.5, farbe);
            c.rechteck(16.5, 13.0, 4.5, 7.5, 1.5, farbe);
        }
        // Lautsprecher, durchgestrichen
        Icon::Stumm => {
            c.flaeche(&[(3.0, 9.0), (7.0, 9.0), (12.0, 4.5), (12.0, 19.5), (7.0, 15.0), (3.0, 15.0)]);
            c.linie(&[(15.0, 9.0), (21.0, 15.0)], 2.0, true);
            c.linie(&[(21.0, 9.0), (15.0, 15.0)], 2.0, true);
        }
        Icon::Lupe => {
            c.kreis(10.0, 10.0, 6.0, false, 2.0);
            c.linie(&[(14.5, 14.5), (20.0, 20.0)], 2.4, true);
        }
        // Überblendung: zwei gekreuzte Rampen über einer Grundlinie
        Icon::Blende => {
            c.linie(&[(3.0, 18.0), (21.0, 6.0)], 2.0, true);
            c.linie(&[(3.0, 6.0), (21.0, 18.0)], 2.0, true);
            c.linie(&[(3.0, 20.5), (21.0, 20.5)], 1.4, false);
        }
        // Automationslinie mit Punkten in einem gestrichelten Rahmen
        Icon::AutomationAuswahl => {
            for (x0, y0, x1, y1) in [(3.0, 4.0, 7.0, 4.0), (10.0, 4.0, 14.0, 4.0), (17.0, 4.0, 21.0, 4.0), (3.0, 20.0, 7.0, 20.0), (10.0, 20.0, 14.0, 20.0), (17.0, 20.0, 21.0, 20.0)] {
                c.linie(&[(x0, y0), (x1, y1)], 1.5, false);
            }
            c.linie(&[(3.0, 15.0), (9.0, 15.0), (15.0, 9.0), (21.0, 9.0)], 2.0, true);
            c.kreis(9.0, 15.0, 2.0, true, 0.0);
            c.kreis(15.0, 9.0, 2.0, true, 0.0);
        }
        Icon::AutomationKurve => {
            let mut a = vec![(4.0, 18.0)];
            kubisch((4.0, 18.0), (12.0, 18.0), (12.0, 6.0), (20.0, 6.0), &mut a);
            c.linie(&a, 2.0, false);
            c.kreis(4.0, 18.0, 2.3, true, 0.0);
            c.kreis(20.0, 6.0, 2.3, true, 0.0);
        }
        // Fadenkreuz wie Logics Marquee-Zeiger
        Icon::Marquee => {
            c.linie(&[(12.0, 3.0), (12.0, 9.0)], 2.0, true);
            c.linie(&[(12.0, 15.0), (12.0, 21.0)], 2.0, true);
            c.linie(&[(3.0, 12.0), (9.0, 12.0)], 2.0, true);
            c.linie(&[(15.0, 12.0), (21.0, 12.0)], 2.0, true);
        }
        // Flex-Marker: Linie mit Pfeilen nach außen
        Icon::Flex => {
            c.linie(&[(12.0, 4.0), (12.0, 20.0)], 2.0, true);
            c.flaeche(&[(9.0, 8.0), (3.5, 12.0), (9.0, 16.0)]);
            c.flaeche(&[(15.0, 8.0), (20.5, 12.0), (15.0, 16.0)]);
        }
        // Slip-Editing (OSY-149): feste Clip-Grenzen links/rechts mit waagrechtem Doppelpfeil innen
        Icon::Slip => {
            c.linie(&[(3.5, 5.0), (3.5, 19.0)], 2.0, true);
            c.linie(&[(20.5, 5.0), (20.5, 19.0)], 2.0, true);
            c.linie(&[(8.0, 12.0), (16.0, 12.0)], 2.0, true);
            c.flaeche(&[(10.0, 8.5), (6.0, 12.0), (10.0, 15.5)]);
            c.flaeche(&[(14.0, 8.5), (18.0, 12.0), (14.0, 15.5)]);
        }
        // Inspektor: zwei Kanalzüge (Fader-Spuren mit Griffen)
        Icon::Inspektor => {
            c.linie(&[(8.0, 4.5), (8.0, 19.5)], 1.8, true);
            c.linie(&[(16.0, 4.5), (16.0, 19.5)], 1.8, true);
            c.rechteck(5.0, 8.0, 6.0, 3.2, 1.0, c.c);
            c.rechteck(13.0, 13.0, 6.0, 3.2, 1.0, c.c);
        }
    }
}

/// Beliebiges einfaches Polygon füllen (Ohrenschnitt), auch nicht konvex.
pub fn flaeche_fuellen(p: &Painter, pts: &[Pos2], farbe: Color32) {
    if pts.len() < 3 {
        return;
    }
    let flaeche2: f32 = (0..pts.len()).map(|i| {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        a.x * b.y - b.x * a.y
    }).sum();
    let mut idx: Vec<usize> = (0..pts.len()).collect();
    if flaeche2 < 0.0 {
        idx.reverse();
    }
    let mut mesh = Mesh::default();
    for q in pts {
        mesh.colored_vertex(*q, farbe);
    }
    let kreuz = |a: Pos2, b: Pos2, c: Pos2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let mut sicherung = 0;
    while idx.len() > 3 && sicherung < 1000 {
        sicherung += 1;
        let n = idx.len();
        let mut gefunden = false;
        for i in 0..n {
            let (ia, ib, ic) = (idx[(i + n - 1) % n], idx[i], idx[(i + 1) % n]);
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            if kreuz(a, b, c) <= 0.0 {
                continue;
            }
            let drin = idx.iter().any(|&j| {
                if j == ia || j == ib || j == ic {
                    return false;
                }
                let q = pts[j];
                kreuz(a, b, q) >= 0.0 && kreuz(b, c, q) >= 0.0 && kreuz(c, a, q) >= 0.0
            });
            if drin {
                continue;
            }
            mesh.add_triangle(ia as u32, ib as u32, ic as u32);
            idx.remove(i);
            gefunden = true;
            break;
        }
        if !gefunden {
            break;
        }
    }
    if idx.len() == 3 {
        mesh.add_triangle(idx[0] as u32, idx[1] as u32, idx[2] as u32);
    }
    p.add(Shape::mesh(mesh));
    // Kanten glätten: dünne Kontur in derselben Farbe
    p.add(Shape::closed_line(pts.to_vec(), Stroke::new(0.6 / p.pixels_per_point(), farbe)));
}

// ---------------------------------------------------------------------------
// Knopfgruppe („grp“ in F)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct Segment {
    pub icon: Option<Icon>,
    pub icon_groesse: Option<f32>,
    pub text: Option<String>,
    pub klein: Option<String>,
    pub chevron: bool,
    pub an: bool,
    /// eigene Farbe für Icon/Text (Play grün, Aufnahme rot)
    pub farbe: Option<Color32>,
    /// Hintergrund im Zustand „an“ (Cycle: Amber)
    pub an_flaeche: Option<(Color32, Color32)>,
    pub min_b: Option<f32>,
    pub aus: bool,
    pub tipp: Option<String>,
}

impl Segment {
    pub fn icon(i: Icon) -> Self {
        Segment { icon: Some(i), ..Default::default() }
    }
    pub fn text(t: impl Into<String>) -> Self {
        Segment { text: Some(t.into()), ..Default::default() }
    }
    pub fn an(mut self, an: bool) -> Self {
        self.an = an;
        self
    }
    pub fn farbe(mut self, c: Color32) -> Self {
        self.farbe = Some(c);
        self
    }
    pub fn min_b(mut self, b: f32) -> Self {
        self.min_b = Some(b);
        self
    }
    pub fn tipp(mut self, t: impl Into<String>) -> Self {
        self.tipp = Some(t.into());
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GrpArt {
    /// `H_L` (32) hoch, Schrift 13 (Kopfzeile, Arrangement-Leiste)
    Normal,
    /// `H_L` (32) hoch, Segmente 40 breit ohne Innenabstand (Transport)
    Transport,
    /// `H_M` (26) hoch, Schrift 12 (Werkzeugleisten der Editoren, Dialoge)
    Klein,
}

/// Breite einer Gruppe ohne zu zeichnen.
pub fn grp_breite(p: &Painter, art: GrpArt, segmente: &[Segment]) -> f32 {
    segmente.iter().map(|s| seg_breite(p, art, s)).sum::<f32>()
}

/// Abstand zwischen Symbol, Text und Pfeil innerhalb eines Segments.
const GRP_LUECKE: f32 = theme::abstand::S;

fn grp_mass(art: GrpArt) -> (f32, f32, f32, f32, f32) {
    // Höhe, min. Breite, Innenabstand, Schrift, Icon
    match art {
        GrpArt::Normal => (theme::H_L, 36.0, theme::abstand::L, theme::FS_BASIS, theme::ICON_L),
        GrpArt::Transport => (theme::H_L, 40.0, 0.0, theme::FS_BASIS, theme::ICON_L),
        GrpArt::Klein => (theme::H_M, 30.0, theme::abstand::M, theme::FS_TEXT, theme::ICON_M),
    }
}

/// Größe des kleinen Zusatztexts („Drop überarbeitet“ neben „v14“): eine Stufe unter der Schrift.
fn grp_klein(schrift: f32) -> f32 {
    if schrift >= theme::FS_BASIS { theme::FS_NEBEN } else { theme::FS_KLEIN }
}

fn seg_breite(p: &Painter, art: GrpArt, s: &Segment) -> f32 {
    let (_, min_b, pad, schrift, ic) = grp_mass(art);
    let mut teile: Vec<f32> = Vec::new();
    if s.icon.is_some() {
        teile.push(s.icon_groesse.unwrap_or(ic));
    }
    if let Some(t) = &s.text {
        teile.push(textbreite(p, t, theme::schrift_medium(schrift)));
    }
    if let Some(k) = &s.klein {
        teile.push(textbreite(p, k, theme::schrift(grp_klein(schrift))));
    }
    if s.chevron {
        teile.push(ic);
    }
    let inhalt = teile.iter().sum::<f32>() + GRP_LUECKE * (teile.len().saturating_sub(1)) as f32;
    (inhalt + 2.0 * pad).max(s.min_b.unwrap_or(min_b))
}

/// Gruppe ab `links` (senkrecht mittig auf `mitte_y`) zeichnen; liefert die Antworten je
/// Segment und das Rechteck der Gruppe.
pub fn grp(ui: &mut Ui, id: egui::Id, links: Pos2, art: GrpArt, segmente: &[Segment]) -> (Vec<Response>, Rect) {
    let (h, _, _, schrift, ic) = grp_mass(art);
    let p = ui.painter().clone();
    let ppp = p.pixels_per_point();
    let breiten: Vec<f32> = segmente.iter().map(|s| seg_breite(&p, art, s)).collect();
    let gesamt: f32 = breiten.iter().sum();
    let rect = px_rect(Rect::from_min_size(pos2(links.x, links.y - h / 2.0), vec2(gesamt, h)), ppp);
    let r = theme::CTL_RADIUS as u8;
    p.rect_filled(rect, CornerRadius::same(r), theme::ctl());
    hlinie(&p, rect.min.x + 1.0, rect.max.x - 1.0, rect.min.y + theme::linie(ppp), theme::spec_hi());
    let mut x = rect.min.x;
    let mut antworten = Vec::new();
    for (i, (s, b)) in segmente.iter().zip(&breiten).enumerate() {
        let sr = px_rect(Rect::from_min_size(pos2(x, rect.min.y), vec2(*b, h)), ppp);
        let mut resp = ui.interact(sr, id.with(i), if s.aus { Sense::hover() } else { Sense::click() });
        // Name für die Bedienungshilfe (und Tests/Vorführung): Text, sonst Tooltip
        if let Some(name) = s.text.clone().or_else(|| s.tipp.clone()) {
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !s.aus, name.clone()));
        }
        let ecken = CornerRadius {
            nw: if i == 0 { r } else { 0 },
            sw: if i == 0 { r } else { 0 },
            ne: if i + 1 == segmente.len() { r } else { 0 },
            se: if i + 1 == segmente.len() { r } else { 0 },
        };
        // Zustände nach `theme::knopf_farben`; ein Segment mit eigener Fläche (Cycle: Bernstein)
        // hellt die Maus auf und dunkelt die gedrückte Taste ab
        let z = theme::Zustand::von(&resp).an(s.an).aus(s.aus);
        let (flaeche, vorder) = match (s.an, s.an_flaeche) {
            (true, Some((f, v))) => (Some(theme::farbe_im_zustand(f, z)), v),
            _ => {
                let (f, v) = theme::knopf_farben(theme::Knopf::Normal, z);
                (f.filter(|&f| f != theme::ctl()), s.farbe.filter(|_| !s.aus).unwrap_or(v))
            }
        };
        if let Some(f) = flaeche {
            p.rect_filled(sr, ecken, f);
        }
        if i > 0 {
            vstrich(&p, sr.min.x, sr.min.y, sr.max.y, theme::div());
        }
        // Inhalt mittig
        let ig = s.icon_groesse.unwrap_or(ic);
        let mut teile: Vec<(f32, u8)> = Vec::new();
        if s.icon.is_some() {
            teile.push((ig, 0));
        }
        let tf = theme::schrift_medium(schrift);
        let kf = theme::schrift(grp_klein(schrift));
        if let Some(t) = &s.text {
            teile.push((textbreite(&p, t, tf.clone()), 1));
        }
        if let Some(k) = &s.klein {
            teile.push((textbreite(&p, k, kf.clone()), 2));
        }
        if s.chevron {
            teile.push((ic, 3));
        }
        let inhalt = teile.iter().map(|t| t.0).sum::<f32>() + GRP_LUECKE * teile.len().saturating_sub(1) as f32;
        let mut cx = sr.center().x - inhalt / 2.0;
        let cy = sr.center().y;
        for (b, art) in teile {
            match art {
                0 => icon(&p, s.icon.unwrap(), pos2(cx + b / 2.0, cy), b, vorder),
                1 => {
                    p.text(pos2(cx, cy), Align2::LEFT_CENTER, s.text.as_deref().unwrap(), tf.clone(), vorder);
                }
                2 => {
                    p.text(pos2(cx, cy), Align2::LEFT_CENTER, s.klein.as_deref().unwrap(), kf.clone(), if s.an || s.aus { vorder } else { theme::t_2() });
                }
                _ => icon(&p, Icon::Chevron, pos2(cx + b / 2.0, cy), b, vorder),
            }
            cx += b + GRP_LUECKE;
        }
        if let Some(t) = &s.tipp {
            resp = resp.on_hover_text(t.as_str());
        }
        antworten.push(resp);
        x += b;
    }
    rahmen(&p, rect, theme::CTL_RADIUS, theme::key_edge());
    (antworten, rect)
}

/// Flaches Menü-Fenster (Popup-Rahmen) im A-Linien-Design. Der egui-Stil (`theme::einrichten`)
/// gibt Menüs ohne eigenen Rahmen dasselbe Aussehen.
pub fn menue_rahmen() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::menu_bg())
        .stroke(Stroke::new(1.0, theme::menu_border())) // ds:ok Rahmen ohne Zugriff auf die Skalierung; egui rundet ihn auf ganze Pixel
        .corner_radius(theme::ecke_m())
        .inner_margin(egui::Margin::same(theme::abstand::S as i8))
}

/// Rahmen eines Dialogs: Fläche PANEL, heller Rand, Radius L. Mit [`dialog_kopf`] bekommt
/// jeder Dialog dieselbe Titelzeile.
pub fn dialog_rahmen() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::panel())
        .stroke(Stroke::new(1.0, theme::fenster_rand())) // ds:ok wie `menue_rahmen`
        .corner_radius(theme::ecke_l())
}

/// Höhe der Titelzeile von Dialogen und Fenstern eigener Geräte.
pub const TITEL_H: f32 = 40.0;

/// Titelzeile eines Dialogs über die ganze Breite des `ui`: Fläche HEAD, Titel links,
/// rechts das Schließen-Kreuz. Gibt `true` zurück, wenn das Kreuz geklickt wurde.
/// `schliessen` ist der Name des Kreuzes für Bedienhilfen und Tests („Einstellungen schließen“);
/// ohne Namen gibt es kein Kreuz.
pub fn dialog_kopf(ui: &mut Ui, titel: &str, schliessen: Option<&str>) -> bool {
    dialog_kopf_mit_platz(ui, titel, schliessen).1
}

/// Wie [`dialog_kopf`], liefert zusätzlich den freien Bereich zwischen Titel und Schließen-Kreuz
/// (z. B. für ein Suchfeld rechts in der Titelzeile).
pub fn dialog_kopf_mit_platz(ui: &mut Ui, titel: &str, schliessen: Option<&str>) -> (Rect, bool) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), TITEL_H), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, titel));
    let p = ui.painter().clone();
    let ppp = p.pixels_per_point();
    let r = theme::RADIUS_L as u8;
    p.rect_filled(rect, CornerRadius { nw: r, ne: r, sw: 0, se: 0 }, theme::head());
    hstrich(&p, rect.min.x, rect.max.x, rect.max.y - theme::linie(ppp), theme::line());
    let tr = p.text(pos2(rect.min.x + theme::abstand::XL, rect.center().y), Align2::LEFT_CENTER, titel, theme::schrift_semibold(theme::FS_TITEL), theme::t_hi());
    let (platz_rechts, zu) = if let Some(name) = schliessen {
        let x = Rect::from_center_size(pos2(rect.max.x - theme::abstand::M - theme::H_M / 2.0, rect.center().y), vec2(theme::H_M, theme::H_M));
        let geklickt = kreuz_knopf(ui, x, egui::Id::unique(("dialog-zu", name.to_string())), name).clicked();
        (x.min.x - theme::abstand::L, geklickt)
    } else {
        (rect.max.x - theme::abstand::XL, false)
    };
    let platz = Rect::from_min_max(pos2((tr.max.x + theme::abstand::L).min(platz_rechts), rect.min.y), pos2(platz_rechts, rect.max.y));
    (platz, zu)
}

/// Einheitliche Fußzeile eines Dialogs: Fläche HEAD, obere Trennlinie, optionaler Hinweis links,
/// Bedienelemente rechtsbündig (über `inhalt`).
pub fn dialog_fuss(ui: &mut Ui, hinweis: Option<&str>, inhalt: impl FnOnce(&mut Ui)) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), TITEL_H), Sense::hover());
    let p = ui.painter().clone();
    let r = theme::RADIUS_L as u8;
    p.rect_filled(rect, CornerRadius { nw: 0, ne: 0, sw: r, se: r }, theme::head());
    hstrich(&p, rect.min.x, rect.max.x, rect.min.y, theme::line());
    if let Some(t) = hinweis {
        p.text(pos2(rect.min.x + theme::abstand::XL, rect.center().y), Align2::LEFT_CENTER, t, theme::schrift(theme::FS_NEBEN), theme::t_3());
    }
    let innen = Rect::from_min_max(pos2(rect.min.x + theme::abstand::XL, rect.min.y), pos2(rect.max.x - theme::abstand::XL, rect.max.y));
    let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(innen).layout(egui::Layout::right_to_left(egui::Align::Center)));
    kind.spacing_mut().item_spacing.x = theme::abstand::M;
    inhalt(&mut kind);
}

/// Einheitliches einzeiliges Eingabefeld (Suche, Name): Fläche WELL, feiner Rand (im Fokus
/// Bernstein), Radius M, optionales Löschen-Kreuz bei nicht leerem Text.
pub fn eingabefeld(ui: &mut Ui, rect: Rect, id: egui::Id, text: &mut String, hinweis: &str, font: FontId, loeschbar: bool) -> Response {
    let ppp = ui.ctx().pixels_per_point();
    let r = px_rect(rect, ppp);
    let fokus = ui.ctx().memory(|m| m.has_focus(id));
    let p = ui.painter().clone();
    p.rect_filled(r, theme::ecke_m(), theme::well());
    rahmen(&p, r, theme::RADIUS_M, if fokus { theme::akzent() } else { theme::hair() });
    let zeigen_x = loeschbar && !text.is_empty();
    let rechts = if zeigen_x { r.max.x - theme::H_S } else { r.max.x - theme::abstand::M };
    let innen = Rect::from_min_max(pos2(r.min.x + theme::abstand::M, r.min.y), pos2(rechts.max(r.min.x + theme::abstand::M), r.max.y));
    let te = egui::TextEdit::singleline(text)
        .id(id)
        .hint_text(hinweis)
        .font(font)
        .frame(egui::Frame::NONE)
        .align(Align2::LEFT_CENTER)
        .text_color(theme::t_hi())
        .min_size(innen.size())
        .desired_width(innen.width());
    let mut resp = ui.put(innen, te);
    if zeigen_x {
        let xr = Rect::from_center_size(pos2(r.max.x - theme::H_S / 2.0, r.center().y), vec2(theme::H_XS, theme::H_XS));
        let xresp = ui.interact(xr, id.with("leeren"), Sense::click());
        xresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Eingabe leeren"));
        let (bg, fg) = theme::knopf_farben(theme::Knopf::Still, theme::Zustand::von(&xresp));
        if let Some(bg) = bg {
            p.rect_filled(xr, theme::ecke_s(), bg);
        }
        let (m, d) = (xr.center(), 3.5);
        p.line_segment([m + vec2(-d, -d), m + vec2(d, d)], Stroke::new(1.4, fg));
        p.line_segment([m + vec2(-d, d), m + vec2(d, -d)], Stroke::new(1.4, fg));
        if xresp.clicked() {
            text.clear();
            resp.mark_changed();
        }
    }
    resp
}

/// Kompaktes Abzeichen (Höhe `H_XS`, Radius S, Schrift KLEIN halbfett), z. B. „Eingefroren“,
/// „Summen · 3“, „Bus“, „Master“.
pub fn abzeichen(p: &Painter, pos: Pos2, anker: Align2, text: &str, flaeche: Color32, textfarbe: Color32) -> Rect {
    let font = theme::schrift_semibold(theme::FS_KLEIN);
    let b = (textbreite(p, text, font.clone()) + 2.0 * theme::abstand::S).round();
    let r = px_rect(anker.anchor_size(pos, vec2(b, theme::H_XS)), p.pixels_per_point());
    p.rect_filled(r, theme::ecke_s(), flaeche);
    p.text(r.center(), Align2::CENTER_CENTER, text, font, textfarbe);
    r
}

/// Tastenkappe für Kürzel-Übersicht und Hinweise (Höhe `H_XS`, Radius M, 1-px-Rand).
/// `rechts_mitte` = rechte Mitte der Kappe; liefert ihr Rechteck.
pub fn taste_chip(p: &Painter, rechts_mitte: Pos2, text: &str, hervorgehoben: bool) -> Rect {
    let font = theme::schrift_medium(theme::FS_NEBEN);
    let b = (textbreite(p, text, font.clone()) + 2.0 * theme::abstand::S).max(theme::H_S).round();
    let r = px_rect(Rect::from_min_size(pos2(rechts_mitte.x - b, rechts_mitte.y - theme::H_XS / 2.0), vec2(b, theme::H_XS)), p.pixels_per_point());
    p.rect_filled(r, theme::ecke_m(), theme::ctl());
    rahmen(p, r, theme::RADIUS_M, if hervorgehoben { theme::akzent() } else { theme::hair() });
    p.text(r.center(), Align2::CENTER_CENTER, text, font, if hervorgehoben { theme::akzent() } else { theme::t_hi() });
    r
}

/// Schließen-Kreuz als stiller Knopf (H_M × H_M). ✕ fehlt in den Inter-Schnitten, deshalb
/// zwei Striche.
pub fn kreuz_knopf(ui: &mut Ui, rect: Rect, id: egui::Id, name: &str) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Still, theme::Zustand::von(&resp));
    let p = ui.painter();
    if let Some(bg) = bg {
        p.rect_filled(rect, theme::ecke_m(), bg);
    }
    let (m, r) = (rect.center(), 4.5);
    p.line_segment([m + vec2(-r, -r), m + vec2(r, r)], Stroke::new(1.5, fg));
    p.line_segment([m + vec2(-r, r), m + vec2(r, -r)], Stroke::new(1.5, fg));
    resp
}

/// „gewählt“ in [`menue_eintrag`].
pub const HAKEN: &str = "\u{2713}";

/// Eintrag in einem Menü: ganze Zeile klickbar, links Text, rechts optional Kürzel.
pub fn menue_eintrag(ui: &mut Ui, text: &str, kuerzel: &str, aktiv: bool) -> Response {
    menue_buendig(ui);
    let b = ui.available_width().max(220.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(b, theme::H_M), if aktiv { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, aktiv, text));
    let p = ui.painter();
    let z = theme::Zustand::von(&resp).aus(!aktiv);
    let hervorgehoben = aktiv && (z.hover || z.gedrueckt);
    if hervorgehoben {
        let bg = if z.gedrueckt { theme::schattieren(theme::akzent(), -0.10) } else { theme::akzent() };
        p.rect_filled(rect, theme::ecke_s(), bg);
    }
    let farbe = if !aktiv { theme::t_aus() } else if hervorgehoben { theme::WEISS } else { theme::t() };
    let rand = theme::abstand::M;
    let rechts_b = if kuerzel == HAKEN {
        textbreite(p, HAKEN, theme::schrift_semibold(theme::FS_BASIS)) + theme::abstand::M
    } else if !kuerzel.is_empty() {
        textbreite(p, kuerzel, theme::schrift(theme::FS_TEXT)) + theme::abstand::L
    } else {
        0.0
    };
    let text_r = Rect::from_min_max(pos2(rect.min.x + rand, rect.min.y), pos2((rect.max.x - rand - rechts_b).max(rect.min.x + rand + 16.0), rect.max.y));
    crate::widgets::text_gekuerzt(p, text_r, Align2::LEFT_CENTER, text, theme::schrift(theme::FS_BASIS), farbe);
    if kuerzel == HAKEN {
        p.text(pos2(rect.max.x - rand, rect.center().y), Align2::RIGHT_CENTER, HAKEN, theme::schrift_semibold(theme::FS_BASIS), if hervorgehoben { theme::WEISS } else { theme::akzent() });
    } else if !kuerzel.is_empty() {
        p.text(pos2(rect.max.x - rand, rect.center().y), Align2::RIGHT_CENTER, kuerzel, theme::schrift(theme::FS_TEXT), if hervorgehoben { theme::WEISS.gamma_multiply(0.84) } else { theme::t_3() });
    }
    resp
}

/// Zeilen eines Menüs liegen ohne Zwischenraum aneinander (dichte Liste, die Zeile selbst
/// ist `H_M` hoch). Gilt ab dem Aufruf für alles Weitere in diesem `ui`.
pub fn menue_buendig(ui: &mut Ui) {
    ui.spacing_mut().item_spacing.y = 0.0;
}

pub fn menue_trenner(ui: &mut Ui) {
    menue_buendig(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::abstand::M), Sense::hover());
    hlinie(ui.painter(), rect.min.x + theme::abstand::XS, rect.max.x - theme::abstand::XS, rect.center().y, theme::hair());
}

/// Abschnittstitel in Versalien (Menüs, Dialoge, Listen): halbfett, Stufe KLEIN, gesperrt.
pub fn menue_titel(ui: &mut Ui, text: &str) {
    menue_buendig(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_S), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    abschnittstitel(ui.painter(), pos2(rect.min.x + theme::abstand::M, rect.center().y), Align2::LEFT_CENTER, text);
}

/// Abschnittstitel in Versalien an einer Stelle zeichnen; gibt das Rechteck zurück.
pub fn abschnittstitel(p: &Painter, pos: Pos2, anker: Align2, text: &str) -> Rect {
    text_gesperrt(p, pos, anker, &text.to_uppercase(), theme::schrift_semibold(theme::FS_KLEIN), theme::t_3(), 0.8)
}

/// Flacher Knopf mit Text im Fluss des `ui` (Höhe `H_M`), z. B. in Dialogen. `hervorgehoben`
/// ist der Hauptknopf (Bernstein).
pub fn knopf(ui: &mut Ui, text: &str, hervorgehoben: bool) -> Response {
    knopf_art(ui, text, if hervorgehoben { theme::Knopf::Akzent } else { theme::Knopf::Normal }, true)
}

/// Wie [`knopf`], mit Art und „bedienbar“. Ein nicht bedienbarer Knopf nimmt keine Klicks an.
pub fn knopf_art(ui: &mut Ui, text: &str, art: theme::Knopf, bedienbar: bool) -> Response {
    let font = theme::schrift_medium(theme::FS_BASIS);
    let b = (textbreite(ui.painter(), text, font.clone()) + 2.0 * theme::abstand::L).round();
    let (rect, resp) = ui.allocate_exact_size(vec2(b, theme::H_M), if bedienbar { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bedienbar, text));
    let (bg, fg) = theme::knopf_farben(art, theme::Zustand::von(&resp).aus(!bedienbar));
    if let Some(bg) = bg {
        ui.painter().rect_filled(rect, theme::ecke_m(), bg);
    }
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
    resp
}

/// Rahmen von einem Gerätepixel innen an `rect`, aufs Pixelraster gelegt (scharf auf DP-2
/// und HDMI-A-1).
pub fn rahmen(p: &Painter, rect: Rect, radius: f32, farbe: Color32) {
    let ppp = p.pixels_per_point();
    p.rect_stroke(px_rect(rect, ppp), CornerRadius::same(radius as u8), theme::strich(ppp, farbe), StrokeKind::Inside);
}


/// Ecken eines Panels außen mit der Hintergrundfarbe abdecken (CSS `border-radius` mit
/// `overflow:hidden`): egui schneidet nur rechteckig.
pub fn ecken_runden(p: &Painter, rect: Rect, radius: f32, farbe: Color32) {
    let n = 8;
    for (ecke, mitte, a0) in [
        (rect.left_top(), rect.left_top() + vec2(radius, radius), 180.0f32),
        (rect.right_top(), rect.right_top() + vec2(-radius, radius), 270.0),
        (rect.right_bottom(), rect.right_bottom() + vec2(-radius, -radius), 0.0),
        (rect.left_bottom(), rect.left_bottom() + vec2(radius, -radius), 90.0),
    ] {
        let mut pts = vec![ecke];
        for i in 0..=n {
            let a = (a0 + 90.0 * i as f32 / n as f32).to_radians();
            pts.push(mitte + vec2(a.cos(), a.sin()) * radius);
        }
        flaeche_fuellen(p, &pts, farbe);
    }
}

/// Panel nach F zeichnen: Fläche, Inhalt (Closure, auf das Innere beschnitten), dann
/// abgerundete Ecken und 1-px-Rand.
pub fn panel_rand(p: &Painter, rect: Rect) {
    ecken_runden(p, rect, theme::PANEL_RADIUS, theme::app());
    rahmen(p, rect, theme::RADIUS_L, theme::line());
}

// ---------------------------------------------------------------------------------
// Raster (OSY-4, Variante B „FL-nah“): gemeinsame Zeichnung für Arrangement, Pianoroll
// und Audio-Editor, dazu die Knopfgruppe [Magnet | 1/16 ⌄] beider Werkzeugleisten
// ---------------------------------------------------------------------------------

/// Welche Fläche das Raster bekommt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RasterFlaeche {
    /// Spurbereich: F-Taktstreifen, Linien darüber
    Arrangement,
    /// Pianoroll und Audio-Editor: jeder zweite Takt abgesetzt
    Editor,
}

#[inline]
fn raster_quad(mesh: &mut Mesh, a: Rect, c: Color32) {
    let i = mesh.vertices.len() as u32;
    mesh.colored_vertex(a.left_top(), c);
    mesh.colored_vertex(a.right_top(), c);
    mesh.colored_vertex(a.right_bottom(), c);
    mesh.colored_vertex(a.left_bottom(), c);
    mesh.add_triangle(i, i + 1, i + 2);
    mesh.add_triangle(i, i + 2, i + 3);
}

/// Senkrechtes Raster in `r`: Takt, Schlag und Rasterwert `raster` (siehe
/// [`rasterlinien`]), dazu die Flächen der Taktstreifen bzw. jedes zweiten Takts –
/// vollständig in ein gemeinsames `Mesh` gebündelt (pixelidentisch zu Einzel-Rechtecken).
pub fn raster(pa: &Painter, r: Rect, achse: &Zeitachse, t: &dyn osynth_modell::Takte, raster: Raster, flaeche: RasterFlaeche) {
    let ppp = pa.pixels_per_point();
    // sichtbare Takte der Reihe nach (stimmt auch nach einem Taktartwechsel, OSY-23)
    let bis = achse.schlag(r.width());
    let mut takte = Vec::new();
    let mut tk = t.takt_bei(achse.links.max(0.0));
    while tk.anfang <= bis + 1e-9 && takte.len() < 8192 {
        takte.push(tk);
        tk = t.takt(tk.nummer + 1);
    }
    let takt = takte.iter().map(|t| t.laenge()).fold(f64::MAX, f64::min).min(64.0);
    let bx = |s: f64| r.min.x + achse.x(s);
    let linien = rasterlinien(achse, r.width(), t, raster);
    let mut mesh = Mesh::default();
    let geschaetzt = takte.len() + linien.len();
    mesh.reserve_vertices(geschaetzt * 4);
    mesh.reserve_triangles(geschaetzt * 2);
    let (takt_f, schlag_f, fein_f) = match flaeche {
        // F-Taktstreifen (Entscheidung 13)
        RasterFlaeche::Arrangement => {
            let streifen = (20.0f64).min(takt * achse.px_pro_schlag * 0.35) as f32;
            if streifen >= 2.0 {
                let sf = theme::taktstreifen();
                for tk in &takte {
                    let x = bx(tk.anfang);
                    raster_quad(&mut mesh, px_rect(Rect::from_min_max(pos2(x, r.min.y), pos2(x + streifen, r.max.y)), ppp), sf);
                }
            }
            (theme::raster_takt(), theme::raster_schlag(), theme::raster_fein())
        }
        // jeder zweite Takt leicht abgesetzt (FL)
        RasterFlaeche::Editor => {
            if takt * achse.px_pro_schlag >= 12.0 {
                let bf = theme::roll_taktband();
                for tk in &takte {
                    if tk.nummer % 2 == 0 {
                        let a = Rect::from_min_max(pos2(bx(tk.anfang), r.min.y), pos2(bx(tk.ende()), r.max.y));
                        raster_quad(&mut mesh, px_rect(a, ppp), bf);
                    }
                }
            }
            (theme::roll_takt(), theme::roll_schlag(), theme::roll_fein())
        }
    };
    let px_b = 1.0 / ppp;
    for l in linien {
        let c = match l.stufe {
            Stufe::Takt => takt_f,
            Stufe::Schlag => schlag_f,
            Stufe::Fein => fein_f,
        };
        let x0 = px(bx(l.schlag), ppp);
        raster_quad(&mut mesh, Rect::from_min_max(pos2(x0, r.min.y), pos2(x0 + px_b, r.max.y)), c.gamma_multiply(l.deckung));
    }
    if !mesh.vertices.is_empty() {
        pa.add(Shape::mesh(mesh));
    }
}

/// Hintergrund einer Pianoroll-Zeile (Taste `ton`, Rechteck `zr`) mit Trennlinie unten.
pub fn roll_zeile(pa: &Painter, zr: Rect, schwarz: bool, ton: i32) {
    let ppp = pa.pixels_per_point();
    let flaeche = if schwarz { theme::roll_zeile_schwarz() } else { theme::roll_zeile_weiss() };
    pa.rect_filled(px_rect(zr, ppp), 0.0, flaeche);
    // C liegt unten in seiner Zeile: Oktavlinie unter jedem C
    let linie = if ton % 12 == 0 { theme::roll_oktavlinie() } else { theme::roll_zeilenlinie() };
    hstrich(pa, zr.min.x, zr.max.x, zr.max.y - 1.0, linie);
}

/// Knopfgruppe `[Magnet | 1/16 ⌄]` in den Werkzeugleisten von Arrangement und Pianoroll:
/// Der Magnet schaltet das Einrasten (an: hinterlegt, aus: gedimmt), das Menü wählt den
/// Rasterwert. `anker` ist die Mitte der linken Kante, mit `rechts` die der rechten.
/// Liefert das Rechteck der Gruppe.
pub fn raster_knopf(ui: &mut Ui, id: &str, anker: Pos2, rechts: bool, wahl: &mut RasterWahl) -> Rect {
    let p = ui.painter().clone();
    // Wertfeld so breit wie der längste Wert, damit die Leiste beim Umstellen nicht springt
    let wert_b = Raster::ALLE
        .iter()
        .map(|r| seg_breite(&p, GrpArt::Klein, &Segment { text: Some(r.name().into()), chevron: true, ..Default::default() }))
        .fold(0.0, f32::max);
    let segs = [
        Segment {
            icon: Some(Icon::Magnet),
            an: wahl.an,
            farbe: (!wahl.an).then_some(theme::t_3()),
            min_b: Some(30.0),
            tipp: Some(format!("Einrasten ({})", tasten::text(Taste::Einrasten))),
            ..Default::default()
        },
        Segment { text: Some(wahl.name().into()), chevron: true, min_b: Some(wert_b), tipp: Some("Rasterwert".into()), ..Default::default() },
    ];
    let links = if rechts { pos2(anker.x - grp_breite(&p, GrpArt::Klein, &segs), anker.y) } else { anker };
    let (rs, rect) = grp(ui, egui::Id::unique(id), links, GrpArt::Klein, &segs);
    if rs[0].clicked() {
        wahl.umschalten();
    }
    wahl.wert = raster_menue(&rs[1], wahl.wert);
    rect
}

/// Menü zur Wahl des Rasterwerts an einer Knopfgruppe. Ohne „Aus“: Das Einrasten schaltet
/// der Magnet.
pub fn raster_menue(resp: &Response, aktuell: Raster) -> Raster {
    let mut neu = aktuell;
    egui::Popup::menu(resp).frame(menue_rahmen()).gap(4.0).show(|ui| {
        ui.set_min_width(160.0);
        for r in Raster::ALLE.into_iter().filter(|&r| r != Raster::Aus) {
            let haken = if r == aktuell { HAKEN } else { "" };
            if menue_eintrag(ui, r.name(), haken, true).clicked() {
                neu = r;
                ui.close();
            }
        }
    });
    neu
}
