//! Plastische Bausteine im Rack-Stil (OSY-58): Frontplatte, Drehregler mit Metallkappe, Tasten,
//! Umschalter, LED, Pegel-Meter und Zeigerinstrument.
//!
//! Bewusste Ausnahme vom flachen Stil aus Version F (Stevens Entscheidung vom 30.11.), nur für
//! die großen Fenster eigener Geräte, die wie ein analoges Studiogerät aussehen sollen. Alles
//! ist **im Code gezeichnet** (Flächen mit Farbverlauf als Dreiecksnetze, Kreise, Pfade), keine
//! Bilddateien, und damit bei jeder Fenstergröße und jeder Skalierung scharf.
//!
//! * **Farben:** [`Palette`], an einer Stelle; die gebaute Farbwelt ist [`Palette::GRAPHIT`].
//! * **Licht:** eine Richtung für alles ([`LICHT`], von oben links). Erhabenes ist oben hell und
//!   wirft Schatten nach unten, Vertieftes ist oben dunkel.
//! * **Maße:** [`Mass`] rechnet Grundmaße (Punkte bei Grundgröße) auf das Fenster um.
//! * Bedienung der Regler wie im Bestand (`widgets::regler`): senkrecht ziehen, Umschalt fein,
//!   Mausrad, Doppelklick oder Strg-Klick = Standardwert.
use crate::analog_rack::{self, PlattenStil, PotiArt};
use crate::{theme, widgets};
use eframe::egui::{
    self, Align2, Color32, FontId, Id, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2,
};
use osynth_modell::KompTyp;

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

// ---------------------------------------------------------------------------
// Farben
// ---------------------------------------------------------------------------

/// Farbwelt eines Rack-Geräts. **Die eine Stelle für die Farben.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub name: &'static str,
    /// Fläche neben der Frontplatte (wenn das Fenster ein anderes Seitenverhältnis hat)
    pub hinter: Color32,
    /// Frontplatte oben und unten (Verlauf)
    pub platte_oben: Color32,
    pub platte_unten: Color32,
    /// Stärke des gebürsteten Schimmers (0 = glatt)
    pub buerste: f32,
    /// Aufdruck: Beschriftungen
    pub druck: Color32,
    /// Aufdruck: Skalenzahlen und Striche
    pub druck_2: Color32,
    /// Aufdruck gedimmter (nicht bedienbarer) Regler
    pub druck_matt: Color32,
    /// Metallkappe der Regler: hellste und dunkelste Stelle
    pub kappe_hell: Color32,
    pub kappe_dunkel: Color32,
    /// Sockel der Regler
    pub sockel: Color32,
    /// Zeigerstrich auf der Kappe
    pub strich: Color32,
    /// Tasten: oben und unten (Verlauf)
    pub taste_oben: Color32,
    pub taste_unten: Color32,
    /// Leuchtendes: gewählte Tasten, LED, Pegel
    pub leuchte: Color32,
    /// Übersteuerung, Limiter-LED
    pub rot: Color32,
    /// Anzeigefeld: Mitte (hinterleuchtet) und Rand
    pub anzeige_hell: Color32,
    pub anzeige_dunkel: Color32,
    /// Skala, Zeiger und Kurven im Anzeigefeld
    pub tinte: Color32,
    /// Vertiefungen (Meter-Schacht, Wertfeld, Rahmen des Anzeigefelds)
    pub schacht: Color32,
}

impl Palette {
    /// Gebaut: dunkles Graphit mit gebürstetem Schimmer, cremefarbenes Anzeigefeld, Bernstein
    /// für alles Leuchtende.
    pub const GRAPHIT: Palette = Palette {
        name: "Graphit",
        hinter: rgb(0x101011),
        platte_oben: rgb(0x43454a),
        platte_unten: rgb(0x2a2c30),
        buerste: 1.0,
        druck: rgb(0xe9e5d9),
        druck_2: rgb(0xb5b2a8),
        druck_matt: rgb(0x6c6b67),
        kappe_hell: rgb(0xf4f4f1),
        kappe_dunkel: rgb(0x74767c),
        sockel: rgb(0x1a1b1d),
        strich: rgb(0x121213),
        taste_oben: rgb(0x55575d),
        taste_unten: rgb(0x393b40),
        leuchte: theme::SIGNAL_OCHRE,
        rot: rgb(0xe4554a),
        anzeige_hell: rgb(0xf7edd2),
        anzeige_dunkel: rgb(0xd9c69a),
        tinte: rgb(0x29251f),
        schacht: rgb(0x0c0c0d),
    };

    /// Alternative für „Fragen an Steven“: blaugraue Frontplatte, silbergraues Anzeigefeld,
    /// eisblaues Licht (näher am Vorbild).
    pub const BLAUGRAU: Palette = Palette {
        name: "Blaugrau",
        hinter: rgb(0x0f1113),
        platte_oben: rgb(0x47586c),
        platte_unten: rgb(0x2b3848),
        buerste: 0.8,
        druck: rgb(0xeef2f6),
        druck_2: rgb(0xb4c0cc),
        druck_matt: rgb(0x6b7888),
        kappe_hell: rgb(0xf5f6f7),
        kappe_dunkel: rgb(0x767b84),
        sockel: rgb(0x171b20),
        strich: rgb(0x101113),
        taste_oben: rgb(0x5d6d80),
        taste_unten: rgb(0x3e4c5d),
        leuchte: rgb(0x7cc8ff),
        rot: rgb(0xe4554a),
        anzeige_hell: rgb(0xeceff1),
        anzeige_dunkel: rgb(0xb5bdc5),
        tinte: rgb(0x1c2025),
        schacht: rgb(0x0b0d10),
    };

    /// Farbige 1:1-Hardware-Palette für jeden der 8 Stile des Kompressors (OSY-58, Stile OSY-62).
    pub fn fuer_komp_typ(typ: KompTyp) -> Palette {
        match typ {
            KompTyp::Klassik => Palette {
                name: "Karmesinrot · Klassik",
                hinter: rgb(0x120a0b),
                platte_oben: rgb(0xc2272f),
                platte_unten: rgb(0x761015),
                buerste: 0.0,
                druck: rgb(0xf6f2e8),
                druck_2: rgb(0xebd8d0),
                druck_matt: rgb(0x9a6568),
                kappe_hell: rgb(0x3a3d45),
                kappe_dunkel: rgb(0x121418),
                sockel: rgb(0x141519),
                strich: rgb(0xf8f6ef),
                taste_oben: rgb(0x3b171b),
                taste_unten: rgb(0x220c0e),
                leuchte: rgb(0xf6c96c),
                rot: rgb(0xff4238),
                anzeige_hell: rgb(0xfff4c4),
                anzeige_dunkel: rgb(0xd8b468),
                tinte: rgb(0x241e16),
                schacht: rgb(0x120b0c),
            },
            KompTyp::Gesang => Palette {
                name: "Weinrot · Gesang",
                hinter: rgb(0x10080a),
                platte_oben: rgb(0x75222c),
                platte_unten: rgb(0x3c0e14),
                buerste: 0.0,
                druck: rgb(0xf2e7cf),
                druck_2: rgb(0xd5c4aa),
                druck_matt: rgb(0x82666c),
                kappe_hell: rgb(0x3a3d45),
                kappe_dunkel: rgb(0x121418),
                sockel: rgb(0x141519),
                strich: rgb(0xf8f6ef),
                taste_oben: rgb(0x34151a),
                taste_unten: rgb(0x1f0b0e),
                leuchte: rgb(0xebb955),
                rot: rgb(0xff4238),
                anzeige_hell: rgb(0xfff4c4),
                anzeige_dunkel: rgb(0xd8b468),
                tinte: rgb(0x241e16),
                schacht: rgb(0x110a0c),
            },
            KompTyp::Bus => Palette {
                name: "Anthrazit · Bus",
                hinter: rgb(0x0c0e12),
                platte_oben: rgb(0x323842),
                platte_unten: rgb(0x181c23),
                buerste: 1.0,
                druck: rgb(0xedeff3),
                druck_2: rgb(0xb8c0cc),
                druck_matt: rgb(0x646b78),
                kappe_hell: rgb(0x3a3d45),
                kappe_dunkel: rgb(0x121418),
                sockel: rgb(0x121418),
                strich: rgb(0xf8f6ef),
                taste_oben: rgb(0x3d4450),
                taste_unten: rgb(0x252a33),
                leuchte: rgb(0x659cff),
                rot: rgb(0xff453a),
                anzeige_hell: rgb(0xfff4c4),
                anzeige_dunkel: rgb(0xd8b468),
                tinte: rgb(0x241e16),
                schacht: rgb(0x0c0e12),
            },
            KompTyp::Opto => Palette {
                name: "Silber · Opto",
                hinter: rgb(0x14161a),
                platte_oben: rgb(0xd7d9d4),
                platte_unten: rgb(0xa5a8a2),
                buerste: 1.0,
                druck: rgb(0x191c21),
                druck_2: rgb(0x363a42),
                druck_matt: rgb(0x7c8088),
                kappe_hell: rgb(0x3c4048),
                kappe_dunkel: rgb(0x14161b),
                sockel: rgb(0x181a1f),
                strich: rgb(0xfaf7ef),
                taste_oben: rgb(0x353942),
                taste_unten: rgb(0x1f2228),
                leuchte: rgb(0xff6b52),
                rot: rgb(0xd62828),
                anzeige_hell: rgb(0xfff4c4),
                anzeige_dunkel: rgb(0xd8b468),
                tinte: rgb(0x231e18),
                schacht: rgb(0x16181d),
            },
            KompTyp::Punch => Palette {
                name: "Anthrazit-Stahl · Punch",
                hinter: rgb(0x0d0f13),
                platte_oben: rgb(0x383d48),
                platte_unten: rgb(0x1b1e25),
                buerste: 1.0,
                druck: rgb(0xf0f2f6),
                druck_2: rgb(0xbac0cc),
                druck_matt: rgb(0x686e7a),
                kappe_hell: rgb(0x3e424c),
                kappe_dunkel: rgb(0x14161b),
                sockel: rgb(0x121418),
                strich: rgb(0xfaf7ef),
                taste_oben: rgb(0x454b58),
                taste_unten: rgb(0x2a2e38),
                leuchte: theme::SIGNAL_ORANGE,
                rot: rgb(0xff4238),
                anzeige_hell: rgb(0xfff4c4),
                anzeige_dunkel: rgb(0xd8b468),
                tinte: rgb(0x231e18),
                schacht: rgb(0x0c0e12),
            },
            KompTyp::Pumpen => Palette {
                name: "Schwarz-Stahl · Pumpen",
                hinter: rgb(0x090a0d),
                platte_oben: rgb(0x272a31),
                platte_unten: rgb(0x121418),
                buerste: 1.0,
                druck: rgb(0xebe2cc),
                druck_2: rgb(0xb7ae9a),
                druck_matt: rgb(0x666258),
                kappe_hell: rgb(0x3b3e47),
                kappe_dunkel: rgb(0x121418),
                sockel: rgb(0x0f1114),
                strich: rgb(0xfaf7ef),
                taste_oben: rgb(0x373a42),
                taste_unten: rgb(0x212329),
                leuchte: rgb(0xe6a832),
                rot: rgb(0xff453a),
                anzeige_hell: rgb(0xfff4c4),
                anzeige_dunkel: rgb(0xd8b468),
                tinte: rgb(0x231e18),
                schacht: rgb(0x0a0b0e),
            },
            KompTyp::Master => Palette {
                name: "Nachtblau · Master",
                hinter: rgb(0x0b0f17),
                platte_oben: rgb(0x2f3b52),
                platte_unten: rgb(0x18202e),
                buerste: 1.0,
                druck: rgb(0xeef1f6),
                druck_2: rgb(0xb9c7dc),
                druck_matt: rgb(0x65728a),
                kappe_hell: rgb(0x3e4452),
                kappe_dunkel: rgb(0x141820),
                sockel: rgb(0x12161e),
                strich: rgb(0xfaf7ef),
                taste_oben: rgb(0x3a4760),
                taste_unten: rgb(0x232c3e),
                leuchte: rgb(0x9fd0ff),
                rot: rgb(0xff453a),
                anzeige_hell: rgb(0xfff4c4),
                anzeige_dunkel: rgb(0xd8b468),
                tinte: rgb(0x231e18),
                schacht: rgb(0x0b0f17),
            },
            KompTyp::Klar => Palette {
                name: "Titan-Alu · Klar",
                hinter: rgb(0x0e1116),
                platte_oben: rgb(0x434a57),
                platte_unten: rgb(0x252a33),
                buerste: 1.0,
                druck: rgb(0xf0f2f6),
                druck_2: rgb(0xbac2cf),
                druck_matt: rgb(0x6b7280),
                kappe_hell: rgb(0x424752),
                kappe_dunkel: rgb(0x181b21),
                sockel: rgb(0x14171d),
                strich: rgb(0xfaf7ef),
                taste_oben: rgb(0x4f5766),
                taste_unten: rgb(0x323844),
                leuchte: rgb(0x5ac0f0),
                rot: rgb(0xff453a),
                anzeige_hell: rgb(0xfff4c4),
                anzeige_dunkel: rgb(0xd8b468),
                tinte: rgb(0x231e18),
                schacht: rgb(0x0e1116),
            },
        }
    }
}

fn palette_id() -> Id {
    Id::unique("osynth-rack-palette")
}

/// Farbwelt für dieses Bild ([`Palette::GRAPHIT`], solange nichts anderes gesetzt ist).
pub fn palette(ctx: &egui::Context) -> Palette {
    ctx.data(|d| d.get_temp::<Palette>(palette_id())).unwrap_or(Palette::GRAPHIT)
}

/// Andere Farbwelt wählen (Bilder der Alternative; später vielleicht eine Einstellung).
pub fn palette_setzen(ctx: &egui::Context, p: Palette) {
    ctx.data_mut(|d| d.insert_temp(palette_id(), p));
}

/// Zwei Farben mischen (`t` = 0 → `a`, 1 → `b`).
pub fn mischen(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let k = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(k(a.r(), b.r()), k(a.g(), b.g()), k(a.b(), b.b()), k(a.a(), b.a()))
}

/// Farbe mit Deckkraft 0…1.
pub fn deckkraft(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a.clamp(0.0, 1.0))
}

fn schwarz(a: f32) -> Color32 {
    Color32::from_black_alpha((a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn weiss(a: f32) -> Color32 {
    Color32::from_white_alpha((a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Richtung zum Licht (Bildschirm: x nach rechts, y nach unten): von oben, leicht von links.
pub const LICHT: Vec2 = vec2(-0.42, -0.9075);

// ---------------------------------------------------------------------------
// Maße
// ---------------------------------------------------------------------------

/// Rechnet Grundmaße (Punkte bei Grundgröße) auf das Fenster um: alles mal `s`, mittig eingepasst.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mass {
    /// linke obere Ecke der Frontplatte
    pub ursprung: Pos2,
    /// Faktor gegenüber der Grundgröße
    pub s: f32,
    /// physische Pixel je Punkt
    pub ppp: f32,
}

impl Mass {
    /// `grund` im festen Seitenverhältnis mittig in `rect` einpassen.
    pub fn einpassen(rect: Rect, grund: Vec2, ppp: f32) -> Mass {
        let s = (rect.width() / grund.x).min(rect.height() / grund.y).max(0.05);
        let u = rect.center() - grund * s / 2.0;
        Mass { ursprung: pos2((u.x * ppp).round() / ppp, (u.y * ppp).round() / ppp), s, ppp }
    }

    /// Fläche der ganzen Frontplatte
    pub fn platte(&self, grund: Vec2) -> Rect {
        Rect::from_min_size(self.ursprung, grund * self.s)
    }

    pub fn p(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.ursprung.x + x * self.s, self.ursprung.y + y * self.s)
    }

    /// Länge
    pub fn l(&self, v: f32) -> f32 {
        v * self.s
    }

    /// Ein physisches Pixel in Punkten
    pub fn px(&self) -> f32 {
        1.0 / self.ppp
    }

    /// Koordinate auf die nächste Pixelkante legen
    pub fn kante(&self, v: f32) -> f32 {
        (v * self.ppp).round() / self.ppp
    }

    /// Rechteck aus Grundmaßen, Kanten aufs Pixelraster gelegt
    pub fn r(&self, x: f32, y: f32, b: f32, h: f32) -> Rect {
        let a = self.p(x, y);
        let e = self.p(x + b, y + h);
        Rect::from_min_max(pos2(self.kante(a.x), self.kante(a.y)), pos2(self.kante(e.x), self.kante(e.y)))
    }

    fn groesse(&self, g: f32) -> f32 {
        // in Viertelpunkten, damit beim Ziehen am Fenster nicht jede Zwischengröße neue Glyphen braucht
        ((g * self.s) * 4.0).round().max(20.0) / 4.0
    }

    pub fn schrift(&self, g: f32) -> FontId {
        theme::schrift(self.groesse(g))
    }
    pub fn schrift_medium(&self, g: f32) -> FontId {
        theme::schrift_medium(self.groesse(g))
    }
    pub fn schrift_semibold(&self, g: f32) -> FontId {
        theme::schrift_semibold(self.groesse(g))
    }
    pub fn schrift_bold(&self, g: f32) -> FontId {
        theme::schrift_bold(self.groesse(g))
    }
}

// ---------------------------------------------------------------------------
// Flächen mit Farbverlauf
// ---------------------------------------------------------------------------

/// Umriss eines Kreises (im Uhrzeigersinn, Beginn oben).
pub fn kreis_umriss(c: Pos2, r: f32, ppp: f32) -> Vec<Pos2> {
    let n = (((r * ppp * 1.3) as usize).clamp(20, 144) / 4) * 4;
    (0..n)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / n as f32;
            pos2(c.x + r * a.sin(), c.y - r * a.cos())
        })
        .collect()
}

/// Umriss eines Rechtecks mit runden Ecken (im Uhrzeigersinn).
pub fn rechteck_umriss(rect: Rect, radius: f32, ppp: f32) -> Vec<Pos2> {
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    if r < 0.2 {
        return vec![rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
    }
    let n = ((r * ppp * 0.9) as usize).clamp(3, 14);
    let ecken = [
        (pos2(rect.left() + r, rect.top() + r), 180.0f32),
        (pos2(rect.right() - r, rect.top() + r), 270.0),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), 90.0),
    ];
    let mut punkte = Vec::with_capacity(4 * (n + 1));
    for (c, start) in ecken {
        for i in 0..=n {
            let a = (start + 90.0 * i as f32 / n as f32).to_radians();
            punkte.push(pos2(c.x + r * a.cos(), c.y + r * a.sin()));
        }
    }
    punkte
}

/// Konvexe Fläche mit beliebigem Farbverlauf und geglättetem Rand. `farbe` liefert die Farbe
/// an einem Ort; zwischen den Stützstellen (Mitte, `ringe` Ringe bis zum Umriss) wird linear
/// gemischt. Ein Ring genügt für lineare Verläufe; mehr für Verläufe von der Mitte zum Rand.
pub fn verlauf_flaeche(p: &Painter, umriss: &[Pos2], ringe: usize, farbe: impl Fn(Pos2) -> Color32) {
    let n = umriss.len();
    if n < 3 {
        return;
    }
    let ringe = ringe.max(1);
    let halb = 0.5 / p.pixels_per_point();
    let mitte = {
        let s = umriss.iter().fold(Vec2::ZERO, |s, q| s + q.to_vec2());
        (s / n as f32).to_pos2()
    };
    // Normale je Punkt, nach außen
    let normale: Vec<Vec2> = (0..n)
        .map(|i| {
            let t = umriss[(i + 1) % n] - umriss[(i + n - 1) % n];
            let mut nm = vec2(t.y, -t.x).normalized();
            if nm.dot(umriss[i] - mitte) < 0.0 {
                nm = -nm;
            }
            nm
        })
        .collect();
    let mut mesh = Mesh::default();
    mesh.reserve_vertices(1 + n * (ringe + 1));
    mesh.reserve_triangles(n * (2 * ringe + 1));
    mesh.colored_vertex(mitte, farbe(mitte));
    for k in 1..=ringe {
        let t = k as f32 / ringe as f32;
        for i in 0..n {
            let q = if k == ringe { umriss[i] - normale[i] * halb } else { mitte + (umriss[i] - mitte) * t };
            mesh.colored_vertex(q, farbe(q));
        }
    }
    // weicher Rand: ein halbes Pixel nach außen, durchsichtig
    for i in 0..n {
        mesh.colored_vertex(umriss[i] + normale[i] * halb, Color32::TRANSPARENT);
    }
    let ring = |k: usize, i: usize| (1 + (k - 1) * n + i % n) as u32;
    for i in 0..n {
        mesh.add_triangle(0, ring(1, i), ring(1, i + 1));
        for k in 1..=ringe {
            // k == ringe: Streifen zum weichen Rand
            let (a, b, c, d) = (ring(k, i), ring(k, i + 1), ring(k + 1, i), ring(k + 1, i + 1));
            mesh.add_triangle(a, c, b);
            mesh.add_triangle(b, c, d);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// Rechteck mit runden Ecken und senkrechtem Verlauf.
pub fn flaeche_senkrecht(p: &Painter, rect: Rect, radius: f32, oben: Color32, unten: Color32) {
    let h = rect.height().max(0.001);
    verlauf_flaeche(p, &rechteck_umriss(rect, radius, p.pixels_per_point()), 1, |q| mischen(oben, unten, (q.y - rect.top()) / h));
}

/// Kreis mit Verlauf: `farbe` bekommt den Ort relativ zur Mitte in Radien (Länge 0…1).
pub fn verlauf_kreis(p: &Painter, c: Pos2, r: f32, ringe: usize, farbe: impl Fn(Vec2) -> Color32) {
    if r <= 0.0 {
        return;
    }
    verlauf_flaeche(p, &kreis_umriss(c, r, p.pixels_per_point()), ringe, |q| farbe((q - c) / r));
}

/// Knapper 2-Stufen-Sockelschatten ohne Live-Blur (0 GPU-Blur-Passes).
pub fn schatten(p: &Painter, rect: Rect, radius: f32, versatz: Vec2, weich: f32, farbe: Color32) {
    let r = radius.round().clamp(0.0, 255.0) as u8;
    let d = (weich * 0.22).clamp(0.5, 2.5);
    p.rect_filled(rect.translate(versatz).expand(d), egui::CornerRadius::same(r), farbe.gamma_multiply(0.45));
    p.rect_filled(rect.translate(versatz * 0.6), egui::CornerRadius::same(r), farbe);
}

fn schatten_kreis(p: &Painter, c: Pos2, r: f32, versatz: Vec2, weich: f32, farbe: Color32) {
    schatten(p, Rect::from_center_size(c, Vec2::splat(2.0 * r)), r, versatz, weich, farbe);
}

/// Schatten im Inneren einer Vertiefung: oben kräftig, links schwach (Licht von oben links).
pub fn innenschatten(p: &Painter, rect: Rect, tiefe: f32, staerke: f32) {
    let t = tiefe.min(rect.height() / 2.0);
    let mut mesh = Mesh::default();
    let mut band = |a: Pos2, b: Pos2, c: Pos2, d: Pos2, voll: Color32| {
        let i = mesh.vertices.len() as u32;
        mesh.colored_vertex(a, voll);
        mesh.colored_vertex(b, voll);
        mesh.colored_vertex(c, Color32::TRANSPARENT);
        mesh.colored_vertex(d, Color32::TRANSPARENT);
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 3, i + 2);
    };
    band(rect.left_top(), rect.right_top(), rect.left_top() + vec2(0.0, t), rect.right_top() + vec2(0.0, t), schwarz(staerke));
    let tl = (t * 0.6).min(rect.width() / 2.0);
    band(rect.left_top(), rect.left_bottom(), rect.left_top() + vec2(tl, 0.0), rect.left_bottom() + vec2(tl, 0.0), schwarz(staerke * 0.45));
    band(rect.right_top(), rect.right_bottom(), rect.right_top() - vec2(tl * 0.6, 0.0), rect.right_bottom() - vec2(tl * 0.6, 0.0), schwarz(staerke * 0.2));
    p.add(Shape::mesh(mesh));
}

/// Text mit Sperrung (Abstand zwischen den Buchstaben), wie ein Aufdruck. Liefert die Fläche.
pub fn text(p: &Painter, pos: Pos2, anker: Align2, s: &str, schrift: FontId, farbe: Color32, sperrung: f32) -> Rect {
    let mut job = egui::text::LayoutJob::default();
    job.append(s, 0.0, egui::TextFormat { font_id: schrift, color: farbe, extra_letter_spacing: sperrung, ..Default::default() });
    let galley = p.layout_job(job);
    // die Sperrung hängt auch hinter dem letzten Buchstaben: für die Lage abziehen
    let groesse = vec2((galley.size().x - sperrung).max(0.0), galley.size().y);
    let rect = anker.anchor_size(pos, groesse);
    let ppp = p.pixels_per_point();
    let ort = pos2((rect.min.x * ppp).round() / ppp, (rect.min.y * ppp).round() / ppp);
    p.galley(ort, galley, farbe);
    rect
}

fn textgroesse(p: &Painter, s: &str, schrift: FontId) -> Vec2 {
    p.layout_no_wrap(s.to_string(), schrift, Color32::WHITE).size()
}

// ---------------------------------------------------------------------------
// Frontplatte
// ---------------------------------------------------------------------------

fn zufall(mut x: u64) -> u64 {
    // splitmix64
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn zufall01(x: u64) -> f32 {
    (zufall(x) >> 40) as f32 / (1u64 << 24) as f32
}

/// Gebürsteter Schimmer als einmalig gebackene GPU-Textur (`256 × zeilen` RGBA):
/// exakt dieselbe 6-Stützstellen-Interpolation pro Zeile wie früher das Dreiecksnetz, aber
/// 4 Vertices / 2 Dreiecke statt 3.600–7.200 Vertices je Frontplatte und mehrfacher Cache
/// ohne gegenseitiges Verdrängen mehrerer offener Rack-Fenster.
fn buersten_textur(ctx: &egui::Context, zeilen: usize, staerke: f32) -> egui::TextureHandle {
    const BREITE: usize = 256;
    const STUETZEN: usize = 5;
    let mut pixels = vec![Color32::TRANSPARENT; BREITE * zeilen];
    let mut u_pos = [0.0f32; STUETZEN + 1];
    let mut farben = [[0.0f32; 4]; STUETZEN + 1];
    for j in 0..zeilen {
        let grund = zufall01(j as u64 * 7919) - 0.5;
        for k in 0..=STUETZEN {
            let versatz = if k == 0 || k == STUETZEN { 0.0 } else { zufall01(j as u64 * 31 + k as u64) - 0.5 };
            u_pos[k] = (k as f32 + versatz * 0.8) / STUETZEN as f32;
            let h = (grund * 0.7 + (zufall01(j as u64 * 131 + k as u64 * 17) - 0.5) * 0.6) * staerke;
            let c = if h >= 0.0 { weiss(h * 0.055) } else { schwarz(-h * 0.085) };
            let [r, g, b, a] = c.to_array();
            farben[k] = [r as f32, g as f32, b as f32, a as f32];
        }
        let dst = &mut pixels[j * BREITE..(j + 1) * BREITE];
        let mut seg = 0usize;
        for (x, px) in dst.iter_mut().enumerate() {
            let u = (x as f32 + 0.5) / BREITE as f32;
            while seg + 1 < STUETZEN && u > u_pos[seg + 1] {
                seg += 1;
            }
            let du = (u_pos[seg + 1] - u_pos[seg]).max(1e-6);
            let t = ((u - u_pos[seg]) / du).clamp(0.0, 1.0);
            let a = farben[seg];
            let b = farben[seg + 1];
            *px = Color32::from_rgba_premultiplied(
                (a[0] + (b[0] - a[0]) * t).round() as u8,
                (a[1] + (b[1] - a[1]) * t).round() as u8,
                (a[2] + (b[2] - a[2]) * t).round() as u8,
                (a[3] + (b[3] - a[3]) * t).round() as u8,
            );
        }
    }
    let img = egui::ColorImage::new([BREITE, zeilen], pixels);
    let opts = egui::TextureOptions {
        magnification: egui::TextureFilter::Linear,
        minification: egui::TextureFilter::Linear,
        wrap_mode: egui::TextureWrapMode::ClampToEdge,
        mipmap_mode: None,
    };
    ctx.load_texture(format!("osynth-rack-buerste-{zeilen}-{:08x}", staerke.to_bits()), img, opts)
}

#[derive(Clone, Default)]
struct BuerstenCache(std::collections::HashMap<(usize, u32), egui::TextureHandle>);

/// Farbige 1:1-Hardware-Frontplatte über den statischen GPU-Texturatlas (`analog_rack`),
/// komplett ohne CPU-Bürstennetz und mit 4 verchromten Eckschrauben.
pub fn frontplatte_mit_stil(p: &Painter, stil: &PlattenStil, rect: Rect, s: f32) {
    analog_rack::frontplatte(p, p.ctx(), rect, stil);
    analog_rack::schrauben_ecken(p, p.ctx(), rect, 13.0 * s, 4.6 * s);
}

/// Frontplatte: Metallfläche mit Verlauf, gebürstetem Schimmer, Fase und vier Schrauben.
/// `s` ist der Maßstab ([`Mass::s`]).
pub fn frontplatte(p: &Painter, pal: &Palette, rect: Rect, s: f32) {
    let ppp = p.pixels_per_point();
    let radius = 5.0 * s;
    // Verlauf: oben ein heller Schein (Licht von oben), nach unten dunkler
    let h = rect.height().max(1.0);
    let oben_hell = mischen(pal.platte_oben, Color32::WHITE, 0.06);
    verlauf_flaeche(p, &rechteck_umriss(rect, radius, ppp), 1, |q| {
        let t = ((q.y - rect.top()) / h).clamp(0.0, 1.0);
        if t < 0.22 { mischen(oben_hell, pal.platte_oben, t / 0.22) } else { mischen(pal.platte_oben, pal.platte_unten, (t - 0.22) / 0.78) }
    });
    if pal.buerste > 0.0 {
        let innen = rect.shrink(radius * 0.4);
        let zeilen = (innen.height() * ppp).round().clamp(1.0, 2048.0) as usize;
        let schluessel = (zeilen, pal.buerste.to_bits());
        let id = Id::unique("osynth-rack-buerste-tex");
        let ctx = p.ctx();
        let tex = match ctx.data(|d| d.get_temp::<BuerstenCache>(id).and_then(|c| c.0.get(&schluessel).cloned())) {
            Some(t) => t,
            None => {
                let t = buersten_textur(ctx, zeilen, pal.buerste);
                ctx.data_mut(|d| {
                    let c = d.get_temp_mut_or_default::<BuerstenCache>(id);
                    if c.0.len() >= 32 {
                        c.0.clear();
                    }
                    c.0.insert(schluessel, t.clone());
                });
                t
            }
        };
        p.image(tex.id(), innen, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    // Fase: oben und links hell, unten und rechts dunkel
    let lb = widgets::linienbreite(ppp);
    let innen = rect.shrink(lb / 2.0);
    let umriss = rechteck_umriss(innen, radius, ppp);
    let (o, u) = (rect.top(), rect.bottom());
    p.add(Shape::closed_line(
        umriss,
        egui::epaint::PathStroke::new_uv(lb, move |_, q| {
            let t = ((q.y - o) / (u - o)).clamp(0.0, 1.0);
            if t < 0.5 { weiss(0.20 * (1.0 - t * 2.0)) } else { schwarz(0.55 * (t * 2.0 - 1.0)) }
        }),
    ));
    // Schrauben in den Ecken
    let ab = 13.0 * s;
    let r = 4.6 * s;
    for (i, c) in [rect.left_top() + vec2(ab, ab), rect.right_top() + vec2(-ab, ab), rect.left_bottom() + vec2(ab, -ab), rect.right_bottom() + vec2(-ab, -ab)]
        .into_iter()
        .enumerate()
    {
        schraube(p, pal, c, r, [28.0, -52.0, 74.0, 11.0][i]);
    }
}

/// Kleine Schlitzschraube (Schlitz um `winkel` Grad gedreht).
pub fn schraube(p: &Painter, pal: &Palette, c: Pos2, r: f32, winkel: f32) {
    // Senkung
    schatten_kreis(p, c, r * 1.25, vec2(0.0, 0.0), r * 0.5, schwarz(0.45));
    let hell = mischen(pal.platte_oben, Color32::WHITE, 0.30);
    let dunkel = mischen(pal.platte_unten, Color32::BLACK, 0.45);
    verlauf_kreis(p, c, r, 2, |d| {
        let l = d.length();
        let licht = if l > 0.001 { (d / l).dot(LICHT) * l } else { 0.0 };
        mischen(dunkel, hell, 0.42 + 0.42 * licht)
    });
    let a = winkel.to_radians();
    let d = vec2(a.cos(), a.sin()) * r * 0.72;
    p.line_segment([c - d, c + d], Stroke::new((r * 0.26).max(1.0 / p.pixels_per_point()), schwarz(0.72)));
}

/// Senkrechte Rille (eingefräste Trennlinie): dunkler Strich, rechts daneben ein heller.
pub fn rille_v(p: &Painter, x: f32, y0: f32, y1: f32) {
    let ppp = p.pixels_per_point();
    let lb = widgets::linienbreite(ppp);
    let x = (x * ppp).round() / ppp;
    p.rect_filled(Rect::from_min_max(pos2(x - lb, y0), pos2(x, y1)), 0.0, schwarz(0.42));
    p.rect_filled(Rect::from_min_max(pos2(x, y0), pos2(x + lb, y1)), 0.0, weiss(0.07));
}

/// Waagerechte Rille.
pub fn rille_h(p: &Painter, x0: f32, x1: f32, y: f32) {
    let ppp = p.pixels_per_point();
    let lb = widgets::linienbreite(ppp);
    let y = (y * ppp).round() / ppp;
    p.rect_filled(Rect::from_min_max(pos2(x0, y - lb), pos2(x1, y)), 0.0, schwarz(0.42));
    p.rect_filled(Rect::from_min_max(pos2(x0, y), pos2(x1, y + lb)), 0.0, weiss(0.07));
}

// ---------------------------------------------------------------------------
// Drehregler
// ---------------------------------------------------------------------------

/// Ein Strich der Skala rund um einen Regler, mit oder ohne Zahl.
#[derive(Clone, Debug, PartialEq)]
pub struct Marke {
    /// Stelle auf dem Reglerweg 0…1
    pub stelle: f32,
    /// Beschriftung (leer = nur Strich)
    pub text: String,
    /// langer Strich
    pub lang: bool,
}

impl Marke {
    pub fn zahl(stelle: f64, text: impl Into<String>) -> Marke {
        Marke { stelle: stelle as f32, text: text.into(), lang: true }
    }
    pub fn strich(stelle: f64) -> Marke {
        Marke { stelle: stelle as f32, text: String::new(), lang: false }
    }
}

/// Halber Drehwinkel der Regler in Grad (Weg von −150° bis +150°, 0° = oben).
pub const REGLER_HALBWINKEL: f32 = 150.0;

/// Wie ein Regler aussieht.
#[derive(Clone, Debug)]
pub struct ReglerBild<'a> {
    pub mitte: Pos2,
    /// Radius des Reglerkörpers in Punkten (schon skaliert)
    pub radius: f32,
    /// Maßstab der Umgebung ([`Mass::s`]): Schrift und Striche
    pub s: f32,
    /// halber Drehwinkel in Grad
    pub halbwinkel: f32,
    pub marken: &'a [Marke],
    /// Einheit unten zwischen Anfang und Ende der Skala („dB“, „ms“, „:1“); leer = keine
    pub einheit: &'a str,
    /// Schriftgröße der Skalenzahlen (Grundmaß)
    pub zahl: f32,
    /// bedienbar; sonst gedimmt gezeichnet
    pub aktiv: bool,
    /// wird gerade überfahren oder gezogen
    pub betont: bool,
}

fn polar(c: Pos2, r: f32, grad: f32) -> Pos2 {
    let a = (grad - 90.0).to_radians();
    pos2(c.x + r * a.cos(), c.y + r * a.sin())
}

/// Winkel in Grad (0 = oben, im Uhrzeigersinn) zur Stelle 0…1.
pub fn regler_winkel(stelle: f32, halbwinkel: f32) -> f32 {
    -halbwinkel + 2.0 * halbwinkel * stelle.clamp(0.0, 1.0)
}

/// Abstand der Beschriftungen der Skala von der Reglermitte (nächster Punkt der Schrift).
fn zahlen_abstand(b: &ReglerBild) -> f32 {
    b.radius + 12.0 * b.s
}

/// Mitte einer Beschriftung mit den halben Maßen `halb`, die in Richtung `richtung` von `c`
/// liegt und deren nächster Punkt genau `abstand` von `c` entfernt ist. So stehen alle Zahlen
/// einer Skala gleich weit von ihren Strichen, gleich wie breit sie sind.
fn beschriftung_ort(c: Pos2, richtung: Vec2, abstand: f32, halb: Vec2) -> Pos2 {
    let naehe = |t: f32| {
        let q = richtung * t;
        vec2((q.x.abs() - halb.x).max(0.0), (q.y.abs() - halb.y).max(0.0)).length()
    };
    let (mut a, mut e) = (abstand, abstand + halb.x + halb.y + 1.0);
    for _ in 0..16 {
        let t = (a + e) / 2.0;
        if naehe(t) < abstand { a = t } else { e = t }
    }
    c + richtung * e
}

/// Regler zeichnen mit frei wählbarer Hardware-Poti-Bauart (Bakelit massiv, geriffelt, Chickenhead).
pub fn regler_zeichnen_art(p: &Painter, pal: &Palette, b: &ReglerBild, wert: f32, art: PotiArt) {
    let (c, r, s) = (b.mitte, b.radius, b.s);
    let ppp = p.pixels_per_point();
    let druck = if b.aktiv { pal.druck_2 } else { pal.druck_matt };

    // Skala (exakte Stützpunkte und Zahlen)
    let r0 = r + 3.5 * s;
    for m in b.marken {
        let w = regler_winkel(m.stelle, b.halbwinkel);
        let laenge = if m.lang { 5.5 * s } else { 3.2 * s };
        let breite = (if m.lang { 1.25 * s } else { 1.0 * s }).max(1.0 / ppp);
        p.line_segment([polar(c, r0, w), polar(c, r0 + laenge, w)], Stroke::new(breite, if m.lang { druck } else { deckkraft(druck, 0.75) }));
        if !m.text.is_empty() {
            let schrift = theme::schrift_medium(((b.zahl * s) * 4.0).round().max(20.0) / 4.0);
            let g = textgroesse(p, &m.text, schrift.clone());
            let halb = vec2(g.x / 2.0, b.zahl * s * 0.37);
            let richtung = polar(Pos2::ZERO, 1.0, w).to_vec2();
            let mut ort = beschriftung_ort(c, richtung, zahlen_abstand(b), halb);
            let innen = 5.0 * s;
            if richtung.y > 0.5 && richtung.x.abs() > 0.1 && (ort.x - c.x).abs() - halb.x < innen {
                ort.x = c.x + richtung.x.signum() * (innen + halb.x);
            }
            text(p, ort, Align2::CENTER_CENTER, &m.text, schrift, druck, 0.0);
        }
    }
    if !b.einheit.is_empty() {
        let schrift = theme::schrift(((b.zahl * s) * 4.0).round().max(20.0) / 4.0);
        let tief = (180.0 - b.halbwinkel).to_radians().cos();
        let y = c.y + (zahlen_abstand(b) + 7.0 * s) * tief + 4.5 * s;
        text(p, pos2(c.x, y), Align2::CENTER_CENTER, b.einheit, schrift, deckkraft(druck, 0.85), 0.0);
    }

    // Statische GPU-Bakelit-/Chickenhead-Textur + gedrehter Zeiger exakt auf `regler_winkel`
    let a = analog_rack::atlas(p.ctx());
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let quad = Rect::from_center_size(c, Vec2::splat(r / 0.365));
    let tint = if !b.aktiv {
        Color32::from_white_alpha(140)
    } else if b.betont {
        Color32::from_rgb(255, 255, 255)
    } else {
        Color32::from_rgb(242, 242, 242)
    };
    let w = regler_winkel(wert, b.halbwinkel);
    match art {
        PotiArt::BakelitMassiv => {
            p.image(a.poti_massiv.id(), quad, uv, tint);
            let (p0, p1) = (polar(c, r * 0.26, w), polar(c, r * 0.82, w));
            let zc = if b.aktiv { rgb(0xf8f6ef) } else { rgb(0x7c808a) };
            let wb = (r * 0.11).clamp(1.8, 3.4);
            p.line_segment([p0, p1], Stroke::new(wb, zc));
            p.circle_filled(p1, wb * 0.55, zc);
        }
        PotiArt::BakelitGeriffelt => {
            p.image(a.poti_geriffelt.id(), quad, uv, tint);
            let (p0, p1) = (polar(c, r * 0.44, w), polar(c, r * 0.86, w));
            let zc = if b.aktiv { rgb(0xfaf7ef) } else { rgb(0x7c808a) };
            p.line_segment([p0, p1], Stroke::new((r * 0.105).clamp(1.6, 3.0), zc));
        }
        PotiArt::Chickenhead => {
            p.image(a.poti_chickenhead_sockel.id(), quad, uv, tint);
            let tip = polar(c, r * 1.12, w);
            let tail = polar(c, -r * 0.68, w);
            let perp = w.to_radians();
            let n = vec2(perp.cos(), perp.sin());
            let body = vec![
                tip,
                polar(c, r * 0.48, w) + n * (r * 0.30),
                tail + n * (r * 0.38),
                tail - n * (r * 0.38),
                polar(c, r * 0.48, w) - n * (r * 0.30),
            ];
            let shadow: Vec<Pos2> = body.iter().map(|q| *q + vec2(1.8 * s, 2.4 * s)).collect();
            p.add(Shape::convex_polygon(shadow, schwarz(0.45), Stroke::NONE));
            let fill = if b.aktiv { rgb(0xf0ece0) } else { rgb(0x88857d) };
            p.add(Shape::convex_polygon(body, fill, Stroke::new((0.9 * s).max(1.0 / ppp), rgb(0x1b1d22))));
            p.line_segment([polar(c, r * 0.35, w), polar(c, r * 1.0, w)], Stroke::new((1.8 * s).max(1.2 / ppp), rgb(0x15171b)));
            p.circle_filled(c, r * 0.16, rgb(0x24272e));
        }
    }
    if b.betont && b.aktiv {
        p.circle_stroke(c, r + 1.2 * s, Stroke::new((1.0 * s).max(1.0 / ppp), deckkraft(pal.leuchte, 0.72)));
    }
}

/// Regler zeichnen: Skala, statische Bakelit-Kappe, Zeigerstrich. `wert` 0…1.
pub fn regler_zeichnen(p: &Painter, pal: &Palette, b: &ReglerBild, wert: f32) {
    regler_zeichnen_art(p, pal, b, wert, PotiArt::BakelitGeriffelt);
}

fn fein(ui: &Ui) -> bool {
    ui.input(|i| i.modifiers.shift)
}

/// Reglerweg in Punkten für den ganzen Wertebereich (wie `widgets::regler`), fein das Zehnfache.
pub const REGLER_WEG: f64 = 200.0;

/// Drehregler mit gewählter Hardware-Poti-Bauart bedienen und zeichnen.
#[allow(clippy::too_many_arguments)]
pub fn regler_mit_art(ui: &mut Ui, pal: &Palette, id: Id, bild: &ReglerBild, name: &str, info_wert: f64, wert: f64, standard: f64, stufen: u32, art: PotiArt) -> (Response, f64) {
    let flaeche = Rect::from_center_size(bild.mitte, Vec2::splat(2.0 * bild.radius + 6.0 * bild.s));
    let mut resp = ui.interact(flaeche, id, if bild.aktiv { Sense::click_and_drag() } else { Sense::hover() });
    let aktiv = bild.aktiv;
    resp.widget_info(|| egui::WidgetInfo::slider(aktiv, info_wert, name));
    let rasten = |v: f64| if stufen > 1 { (v.clamp(0.0, 1.0) * (stufen - 1) as f64).round() / (stufen - 1) as f64 } else { v.clamp(0.0, 1.0) };
    let mut neu = wert;
    if aktiv {
        if resp.dragged() {
            let rid = id.with("roh");
            let mut roh: f64 = if resp.drag_started() { wert } else { ui.ctx().data(|d| d.get_temp(rid)).unwrap_or(wert) };
            let teiler = if fein(ui) { REGLER_WEG * 10.0 } else { REGLER_WEG };
            roh = (roh - resp.drag_delta().y as f64 / teiler).clamp(0.0, 1.0);
            ui.ctx().data_mut(|d| d.insert_temp(rid, roh));
            neu = rasten(roh);
        }
        let rad = widgets::mausrad(ui, &resp) as f64;
        if rad != 0.0 {
            neu = if stufen > 1 { rasten(neu + rad.signum() / (stufen - 1) as f64) } else { (neu + rad * if fein(ui) { 0.005 } else { 0.02 }).clamp(0.0, 1.0) };
        }
        if resp.double_clicked() || (resp.clicked() && ui.input(|i| i.modifiers.command)) {
            neu = rasten(standard);
        }
        if neu != wert {
            resp.mark_changed();
        }
    }
    let mut b = bild.clone();
    b.betont = aktiv && (resp.hovered() || resp.dragged());
    regler_zeichnen_art(ui.painter(), pal, &b, neu as f32, art);
    (resp, neu)
}

/// Drehregler bedienen und zeichnen. `wert` und `standard` 0…1; `stufen` > 1 = Rastregler mit so
/// vielen Stellungen. Senkrecht ziehen (Umschalt = fein), Mausrad, Doppelklick oder Strg-Klick
/// = `standard`. `name` und `info_wert` (natürlicher Wert) beschriften den Regler für Bedientests.
/// Liefert die Antwort und den neuen Wert; nicht bedienbare Regler (`!bild.aktiv`) ändern nichts.
#[allow(clippy::too_many_arguments)]
pub fn regler(ui: &mut Ui, pal: &Palette, id: Id, bild: &ReglerBild, name: &str, info_wert: f64, wert: f64, standard: f64, stufen: u32) -> (Response, f64) {
    regler_mit_art(ui, pal, id, bild, name, info_wert, wert, standard, stufen, PotiArt::BakelitGeriffelt)
}

// ---------------------------------------------------------------------------
// Tasten, Umschalter, LED
// ---------------------------------------------------------------------------

/// Taste zeichnen: erhaben; `an` = gedrückt und von innen beleuchtet. `zeilen`: ein oder zwei
/// Textzeilen. `gehalten` = Maustaste gerade unten.
#[allow(clippy::too_many_arguments)]
pub fn taste_zeichnen(p: &Painter, pal: &Palette, rect: Rect, s: f32, zeilen: &[&str], schriftgroesse: f32, an: bool, aktiv: bool, schwebt: bool, gehalten: bool) {
    let ppp = p.pixels_per_point();
    let px = 1.0 / ppp;
    let radius = 3.5 * s;
    // Schacht, in dem die Taste sitzt
    let schacht = rect.expand(1.5 * s);
    p.rect_filled(schacht, radius + 1.5 * s, schwarz(0.55));
    let unten_ein = an || gehalten;
    if !unten_ein {
        schatten(p, rect, radius, vec2(0.0, 1.5 * s), 3.0 * s, schwarz(0.35));
    }
    let (mut oben, mut unten) = if unten_ein {
        (mischen(pal.taste_unten, Color32::BLACK, 0.42), mischen(pal.taste_unten, Color32::BLACK, 0.18))
    } else {
        (pal.taste_oben, pal.taste_unten)
    };
    if !aktiv {
        oben = mischen(oben, pal.platte_unten, 0.55);
        unten = mischen(unten, pal.platte_unten, 0.55);
    } else if schwebt && !unten_ein {
        oben = mischen(oben, Color32::WHITE, 0.07);
        unten = mischen(unten, Color32::WHITE, 0.05);
    }
    flaeche_senkrecht(p, rect, radius, oben, unten);
    if unten_ein {
        // eingedrückt: Schatten der oberen Kante
        innenschatten(p, rect.shrink(px), 5.0 * s, 0.42);
    } else {
        // Lichtkante oben, dunkle Kante unten
        let lb = widgets::linienbreite(ppp);
        let (o, u) = (rect.top(), rect.bottom());
        p.add(Shape::closed_line(
            rechteck_umriss(rect.shrink(lb / 2.0), radius, ppp),
            egui::epaint::PathStroke::new_uv(lb, move |_, q| {
                let t = ((q.y - o) / (u - o)).clamp(0.0, 1.0);
                if t < 0.5 { weiss(0.24 * (1.0 - t * 2.0)) } else { schwarz(0.40 * (t * 2.0 - 1.0)) }
            }),
        ));
    }
    let leuchtet = an && aktiv;
    if leuchtet {
        // Licht von innen: weicher Schein hinter der Schrift
        let schein = Rect::from_center_size(rect.center(), rect.size() * vec2(0.62, 0.46));
        schatten(p, schein, schein.height() / 2.0, Vec2::ZERO, rect.height() * 0.55, deckkraft(pal.leuchte, 0.30));
    }
    // Kontrastsichere Beschriftungsfarbe auf dunklen Tasten auch bei heller Silber-Frontplatte (Opto)
    let taste_hell = (pal.taste_unten.r() as u16 + pal.taste_unten.g() as u16 + pal.taste_unten.b() as u16) > 360;
    let taste_fg = if taste_hell { rgb(0x1a1d22) } else { rgb(0xf0ece2) };
    let taste_matt = if taste_hell { rgb(0x787c84) } else { rgb(0x727680) };
    let farbe = if !aktiv {
        taste_matt
    } else if leuchtet {
        mischen(pal.leuchte, Color32::WHITE, 0.24)
    } else if schwebt {
        taste_fg
    } else {
        mischen(taste_fg, pal.taste_unten, 0.22)
    };
    let schrift = theme::schrift_medium(((schriftgroesse * s) * 4.0).round().max(20.0) / 4.0);
    let zeile_h = schriftgroesse * s * 1.22;
    let n = zeilen.len().max(1) as f32;
    let tief = if unten_ein { 0.6 * s } else { 0.0 };
    for (i, z) in zeilen.iter().enumerate() {
        let y = rect.center().y + (i as f32 - (n - 1.0) / 2.0) * zeile_h + tief;
        text(p, pos2(rect.center().x, y), Align2::CENTER_CENTER, z, schrift.clone(), farbe, 0.0);
    }
}

/// Taste bedienen und zeichnen. `name` beschriftet sie für Bedientests. Nicht bedienbare Tasten
/// (`!aktiv`) sind gedimmt und melden keinen Klick.
#[allow(clippy::too_many_arguments)]
pub fn taste(ui: &mut Ui, pal: &Palette, id: Id, rect: Rect, s: f32, zeilen: &[&str], schriftgroesse: f32, an: bool, aktiv: bool, name: &str) -> Response {
    let resp = ui.interact(rect, id, if aktiv { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, aktiv, an, name));
    taste_zeichnen(ui.painter(), pal, rect, s, zeilen, schriftgroesse, an, aktiv, resp.hovered(), aktiv && resp.is_pointer_button_down_on());
    resp
}

/// Umschalter aus Tasten nebeneinander in einem gemeinsamen Schacht; genau eine ist gewählt.
/// `namen` beschriften die Seiten für Bedientests. Liefert die angeklickte Seite.
#[allow(clippy::too_many_arguments)]
pub fn umschalter(ui: &mut Ui, pal: &Palette, id: Id, rect: Rect, s: f32, texte: &[&str], namen: &[&str], schriftgroesse: f32, gewaehlt: usize, aktiv: bool) -> Option<usize> {
    let n = texte.len().max(1);
    let luecke = 3.0 * s;
    let b = (rect.width() - luecke * (n as f32 - 1.0)) / n as f32;
    let ppp = ui.pixels_per_point();
    let kante = |v: f32| (v * ppp).round() / ppp;
    let mut klick = None;
    for (i, t) in texte.iter().enumerate() {
        let x0 = kante(rect.left() + i as f32 * (b + luecke));
        let x1 = kante(rect.left() + i as f32 * (b + luecke) + b);
        let r = Rect::from_min_max(pos2(x0, rect.top()), pos2(x1, rect.bottom()));
        if taste(ui, pal, id.with(i), r, s, &[t], schriftgroesse, i == gewaehlt, aktiv, namen.get(i).copied().unwrap_or(t)).clicked() {
            klick = Some(i);
        }
    }
    klick
}

/// Umschalter im Anzeigefeld: flach in Tinte auf dem hellen Feld, die gewählte Seite gefüllt.
#[allow(clippy::too_many_arguments)]
pub fn umschalter_anzeige(ui: &mut Ui, pal: &Palette, id: Id, rect: Rect, s: f32, texte: &[&str], namen: &[&str], schriftgroesse: f32, gewaehlt: usize) -> Option<usize> {
    let n = texte.len().max(1);
    let ppp = ui.pixels_per_point();
    let kante = |v: f32| (v * ppp).round() / ppp;
    let lb = widgets::linienbreite(ppp);
    let radius = 3.0 * s;
    let b = rect.width() / n as f32;
    let mut klick = None;
    let schrift = theme::schrift_medium(((schriftgroesse * s) * 4.0).round().max(20.0) / 4.0);
    for (i, t) in texte.iter().enumerate() {
        let r = Rect::from_min_max(pos2(kante(rect.left() + i as f32 * b), rect.top()), pos2(kante(rect.left() + (i + 1) as f32 * b), rect.bottom()));
        let resp = ui.interact(r, id.with(i), Sense::click());
        let an = i == gewaehlt;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, namen.get(i).copied().unwrap_or(t)));
        let p = ui.painter();
        let ecken = egui::CornerRadius {
            nw: if i == 0 { radius.round() as u8 } else { 0 },
            sw: if i == 0 { radius.round() as u8 } else { 0 },
            ne: if i + 1 == n { radius.round() as u8 } else { 0 },
            se: if i + 1 == n { radius.round() as u8 } else { 0 },
        };
        if an {
            p.rect_filled(r, ecken, deckkraft(pal.tinte, 0.88));
        } else if resp.hovered() {
            p.rect_filled(r, ecken, deckkraft(pal.tinte, 0.12));
        }
        let farbe = if an { pal.anzeige_hell } else { deckkraft(pal.tinte, if resp.hovered() { 0.95 } else { 0.78 }) };
        text(p, r.center(), Align2::CENTER_CENTER, t, schrift.clone(), farbe, 0.0);
        if resp.clicked() {
            klick = Some(i);
        }
    }
    ui.painter().rect_stroke(rect.shrink(lb / 2.0), radius, Stroke::new(lb, deckkraft(pal.tinte, 0.62)), egui::StrokeKind::Middle);
    klick
}

/// LED: Fassung, Linse, Glanzpunkt; `an` 0…1 (Helligkeit).
pub fn led(p: &Painter, pal: &Palette, c: Pos2, r: f32, an: f32, farbe: Color32) {
    let an = an.clamp(0.0, 1.0);
    if an > 0.02 {
        schatten_kreis(p, c, r * 1.1, Vec2::ZERO, r * 2.6, deckkraft(farbe, 0.42 * an));
    }
    // Fassung
    p.circle_filled(c, r * 1.32, schwarz(0.70));
    let aus = mischen(mischen(farbe, Color32::BLACK, 0.74), pal.sockel, 0.35);
    let voll = mischen(farbe, Color32::WHITE, 0.18);
    let grund = mischen(aus, voll, an);
    let kern = mischen(grund, Color32::WHITE, 0.10 + 0.45 * an);
    verlauf_kreis(p, c, r, 2, |d| {
        let l = d.length();
        // Linse: zum Licht hin heller
        let q = (d - LICHT * 0.30).length();
        mischen(kern, mischen(grund, Color32::BLACK, 0.28), (q * 0.9).clamp(0.0, 1.0) * (0.6 + 0.4 * l))
    });
    p.circle_filled(c + LICHT * r * 0.38, r * 0.20, weiss(0.32 + 0.40 * an));
}

// ---------------------------------------------------------------------------
// Pegel-Meter und Wertfeld
// ---------------------------------------------------------------------------

/// Skala des Pegel-Meters in dBFS, von oben nach unten in gleichen Abständen.
pub const METER_SKALA: [f32; 11] = [3.0, 0.0, -3.0, -6.0, -9.0, -12.0, -18.0, -24.0, -30.0, -40.0, -60.0];

/// Pegel in dBFS → Höhe im Meter 0 (unten, −60) … 1 (oben, +3); zwischen den Marken linear.
pub fn meter_anteil(db: f32) -> f32 {
    if db.is_nan() {
        return 1.0;
    }
    let n = METER_SKALA.len();
    if db >= METER_SKALA[0] {
        return 1.0;
    }
    if db <= METER_SKALA[n - 1] {
        return 0.0;
    }
    for i in 1..n {
        if db >= METER_SKALA[i] {
            let t = (db - METER_SKALA[i]) / (METER_SKALA[i - 1] - METER_SKALA[i]);
            return 1.0 - (i as f32 - t) / (n - 1) as f32;
        }
    }
    0.0
}

/// Was ein Pegel-Meter zeigt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeterBild {
    /// Pegel links/rechts in dBFS
    pub db: [f32; 2],
    /// Spitzenmarke links/rechts in dBFS
    pub halt: [f32; 2],
}

/// Senkrechtes Stereo-Meter: zwei Balken in einem Schacht, links daneben die Skala.
/// `bahn` ist die Fläche der beiden Balken (oben +3, unten −60).
pub fn meter(p: &Painter, pal: &Palette, bahn: Rect, s: f32, bild: &MeterBild) {
    let ppp = p.pixels_per_point();
    let px = 1.0 / ppp;
    let kante = |v: f32| (v * ppp).round() / ppp;
    let h = bahn.height();
    let y_von = |anteil: f32| bahn.bottom() - h * anteil;
    // Skala
    let schrift = theme::schrift_medium(((9.5 * s) * 4.0).round().max(20.0) / 4.0);
    for (i, db) in METER_SKALA.iter().enumerate() {
        let y = y_von(meter_anteil(*db));
        let t = if *db > 0.0 { format!("+{}", *db as i32) } else if *db < 0.0 { format!("−{}", (-*db) as i32) } else { "0".to_string() };
        let _ = i;
        text(p, pos2(bahn.left() - 9.0 * s, y), Align2::RIGHT_CENTER, &t, schrift.clone(), pal.druck_2, 0.0);
        let yl = widgets::linie_lage(y, ppp);
        p.line_segment([pos2(bahn.left() - 6.0 * s, yl), pos2(bahn.left() - 3.0 * s, yl)], Stroke::new(widgets::linienbreite(ppp), deckkraft(pal.druck_2, 0.8)));
    }
    let luecke = kante(3.0 * s).max(px);
    let breite = kante((bahn.width() - luecke) / 2.0);
    let y_null = kante(y_von(meter_anteil(0.0)));
    for k in 0..2 {
        let x0 = kante(bahn.left() + k as f32 * (breite + luecke));
        let schacht = Rect::from_min_max(pos2(x0, kante(bahn.top())), pos2(x0 + breite, kante(bahn.bottom())));
        // Fassung: unten und rechts eine helle Kante (vertieft)
        p.rect_filled(schacht.expand(1.0 * s), 1.5 * s, schwarz(0.60));
        p.rect_filled(Rect::from_min_max(pos2(schacht.left() - s, schacht.bottom() + s - px), pos2(schacht.right() + s, schacht.bottom() + s)), 0.0, weiss(0.10));
        p.rect_filled(schacht, 0.0, pal.schacht);
        let a = meter_anteil(bild.db[k]);
        if a > 0.0 {
            let oben = kante(y_von(a));
            // unter 0 dBFS in der Leuchtfarbe (nach oben heller), darüber rot
            let gruen_oben = oben.max(y_null);
            if gruen_oben < schacht.bottom() {
                let r = Rect::from_min_max(pos2(schacht.left(), gruen_oben), schacht.max);
                let (dunkel, hell) = (mischen(pal.leuchte, Color32::BLACK, 0.30), mischen(pal.leuchte, Color32::WHITE, 0.12));
                let ganz = schacht.bottom() - y_null;
                let hoch = mischen(dunkel, hell, ((schacht.bottom() - gruen_oben) / ganz.max(1.0)).clamp(0.0, 1.0));
                p.add(Shape::gradient_rect(r, egui::Direction::TopDown, [hoch, dunkel]));
            }
            if oben < y_null {
                p.rect_filled(Rect::from_min_max(pos2(schacht.left(), oben), pos2(schacht.right(), y_null)), 0.0, pal.rot);
            }
        }
        // Spitzenmarke
        let ah = meter_anteil(bild.halt[k]);
        if ah > 0.0 {
            let y = kante(y_von(ah)).min(schacht.bottom() - px);
            let dick = (ppp.round().max(1.0)) * px;
            let farbe = if bild.halt[k] > 0.0 { mischen(pal.rot, Color32::WHITE, 0.25) } else { mischen(pal.leuchte, Color32::WHITE, 0.55) };
            p.rect_filled(Rect::from_min_max(pos2(schacht.left(), y), pos2(schacht.right(), y + dick)), 0.0, farbe);
        }
        // Schatten der oberen Kante im Schacht
        innenschatten(p, schacht, 3.0 * s, 0.5);
    }
}

/// Kleines vertieftes Zahlenfeld (Spitzenwert). `warn` färbt die Zahl rot. Klick meldet der Aufrufer.
#[allow(clippy::too_many_arguments)]
pub fn wertfeld(ui: &mut Ui, pal: &Palette, id: Id, rect: Rect, s: f32, wert: &str, warn: bool, name: &str) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let p = ui.painter();
    let ppp = p.pixels_per_point();
    let px = 1.0 / ppp;
    let radius = 2.5 * s;
    p.rect_filled(rect.expand(1.0 * s), radius + s, schwarz(0.55));
    p.rect_filled(Rect::from_min_max(pos2(rect.left(), rect.bottom() + s - px), pos2(rect.right(), rect.bottom() + s)), 0.0, weiss(0.10));
    p.rect_filled(rect, radius, if resp.hovered() { mischen(pal.schacht, Color32::WHITE, 0.06) } else { pal.schacht });
    innenschatten(p, rect, 4.0 * s, 0.5);
    let farbe = if warn { mischen(pal.rot, Color32::WHITE, 0.15) } else { mischen(pal.leuchte, Color32::WHITE, 0.18) };
    text(p, rect.center(), Align2::CENTER_CENTER, wert, theme::schrift_medium(((10.5 * s) * 4.0).round().max(20.0) / 4.0), farbe, 0.0);
    resp
}

// ---------------------------------------------------------------------------
// Anzeigefeld und Zeigerinstrument
// ---------------------------------------------------------------------------

/// Anzeigefeld: dunkler Rahmen, darin das helle, hinterleuchtete Feld. `licht` 0…1 dimmt die
/// Beleuchtung (umgangenes Gerät). Liefert die Fläche des hellen Felds.
pub fn anzeigefeld(p: &Painter, pal: &Palette, aussen: Rect, s: f32, licht: f32) -> Rect {
    let ppp = p.pixels_per_point();
    let px = 1.0 / ppp;
    let kante = |v: f32| (v * ppp).round() / ppp;
    let radius = 4.0 * s;
    // Rahmen: in die Platte eingelassen (oben dunkle, unten helle Kante)
    p.rect_filled(aussen.expand(1.5 * s), radius + 1.5 * s, schwarz(0.50));
    p.rect_filled(Rect::from_min_max(pos2(aussen.left() + radius, aussen.bottom() + 1.5 * s - px), pos2(aussen.right() - radius, aussen.bottom() + 1.5 * s)), 0.0, weiss(0.12));
    flaeche_senkrecht(p, aussen, radius, mischen(pal.schacht, Color32::WHITE, 0.03), mischen(pal.schacht, Color32::WHITE, 0.10));
    let rand = 13.0 * s;
    let feld = Rect::from_min_max(
        pos2(kante(aussen.left() + rand), kante(aussen.top() + rand)),
        pos2(kante(aussen.right() - rand), kante(aussen.bottom() - rand)),
    );
    // Fase des Rahmens zum Feld
    p.rect_filled(feld.expand(2.0 * s), 2.5 * s, schwarz(0.85));
    // hinterleuchtet: gebackene Glühbirnen-Glas-Textur aus dem statischen Atlas (1 Quad, 0 Blur!)
    let l = licht.clamp(0.0, 1.0);
    let a = analog_rack::atlas(p.ctx());
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let hell = (128.0 + 127.0 * l).round() as u8;
    p.image(a.vu_hintergrund.id(), feld, uv, Color32::from_rgb(hell, hell, hell));
    innenschatten(p, feld, 7.0 * s, 0.22);
    feld
}

/// Zeiger-Ballistik: träge wie ein VU-Zeiger (Feder mit Dämpfung, leichtes Überschwingen).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Zeiger {
    /// Lage auf der Skala, 0…1
    pub lage: f32,
    pub tempo: f32,
}

/// Eigenfrequenz der Zeiger-Ballistik in rad/s: 99 % des Ausschlags nach etwa 0,3 s
pub const ZEIGER_OMEGA: f32 = 21.0;
/// Dämpfung (1 = kriechend, kleiner = schwingt über)
pub const ZEIGER_DAEMPFUNG: f32 = 0.80;

impl Zeiger {
    pub fn ruhe(lage: f32) -> Zeiger {
        Zeiger { lage, tempo: 0.0 }
    }

    /// Einen Zeitschritt rechnen. Liefert `true`, solange sich der Zeiger bewegt.
    pub fn schritt(&mut self, ziel: f32, dt: f32) -> bool {
        if !ziel.is_finite() {
            return false;
        }
        let mut rest = dt.clamp(0.0, 0.25);
        while rest > 0.0 {
            let h = rest.min(0.004);
            let a = ZEIGER_OMEGA * ZEIGER_OMEGA * (ziel - self.lage) - 2.0 * ZEIGER_DAEMPFUNG * ZEIGER_OMEGA * self.tempo;
            self.tempo += a * h;
            self.lage += self.tempo * h;
            // Anschläge links und rechts
            if self.lage < -0.03 {
                self.lage = -0.03;
                self.tempo = 0.0;
            } else if self.lage > 1.03 {
                self.lage = 1.03;
                self.tempo = 0.0;
            }
            rest -= h;
        }
        if (ziel - self.lage).abs() < 2e-4 && self.tempo.abs() < 2e-3 {
            self.lage = ziel.clamp(-0.03, 1.03);
            self.tempo = 0.0;
            false
        } else {
            true
        }
    }
}

/// Zeigerinstrument im Anzeigefeld `feld`: Bogen-Skala mit Marken (`stelle` 0 = links … 1 =
/// rechts), Zeiger an der Stelle `lage`. `oben` = Abstand des Bogenscheitels von der Oberkante
/// (Grundmaß), `titel` klein unten links.
#[allow(clippy::too_many_arguments)]
pub fn zeigerinstrument(p: &Painter, pal: &Palette, feld: Rect, s: f32, marken: &[Marke], lage: f32, oben: f32, titel: &str) {
    let p = &p.with_clip_rect(feld.intersect(p.clip_rect()));
    let ppp = p.pixels_per_point();
    // Drehpunkt unter dem Feld; halbe Öffnung des Bogens
    let halb = 34.0f32;
    let radius = feld.width() * 0.375 / halb.to_radians().sin();
    let c = pos2(feld.center().x, feld.top() + oben * s + radius);
    let winkel = |stelle: f32| -halb + 2.0 * halb * stelle;
    let tinte = pal.tinte;
    // Bogen
    let n = 64;
    let bogen: Vec<Pos2> = (0..=n).map(|i| polar(c, radius, winkel(i as f32 / n as f32))).collect();
    p.add(Shape::line(bogen, Stroke::new((1.5 * s).max(1.0 / ppp), tinte)));
    let schrift = theme::schrift_medium(((15.0 * s) * 4.0).round().max(20.0) / 4.0);
    for m in marken {
        let w = winkel(m.stelle);
        let laenge = if m.lang { 13.0 * s } else { 7.0 * s };
        let breite = (if m.lang { 1.6 * s } else { 1.1 * s }).max(1.0 / ppp);
        p.line_segment([polar(c, radius, w), polar(c, radius + laenge, w)], Stroke::new(breite, tinte));
        if !m.text.is_empty() {
            text(p, polar(c, radius + 26.0 * s, w), Align2::CENTER_CENTER, &m.text, schrift.clone(), tinte, 0.0);
        }
    }
    if !titel.is_empty() {
        text(p, feld.left_bottom() + vec2(12.0 * s, -10.0 * s), Align2::LEFT_BOTTOM, titel, theme::schrift_semibold(((8.5 * s) * 4.0).round().max(20.0) / 4.0), deckkraft(tinte, 0.62), 1.1 * s);
    }
    // Zeiger: schlank, zur Spitze verjüngt, mit Schatten auf dem Feld
    let w = winkel(lage);
    let spitze_r = radius + 17.0 * s;
    let fuss_r = radius - feld.height();
    let quer = {
        let a = w.to_radians();
        vec2(a.cos(), a.sin())
    };
    let nadel = |versatz: Vec2, farbe: Color32| {
        let (fuss, spitze) = (polar(c, fuss_r, w) + versatz, polar(c, spitze_r, w) + versatz);
        let (bf, bs) = ((1.5 * s).max(0.9 / ppp), (0.45 * s).max(0.35 / ppp));
        p.add(Shape::convex_polygon(vec![fuss - quer * bf, spitze - quer * bs, spitze + quer * bs, fuss + quer * bf], farbe, Stroke::NONE));
    };
    nadel(vec2(2.5 * s, 3.5 * s), deckkraft(tinte, 0.16));
    nadel(Vec2::ZERO, mischen(tinte, Color32::BLACK, 0.3));
}
