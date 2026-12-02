//! Bausteine im Aussehen der Vorbilder (OSY-59 Kanal-EQ, OSY-60 Limiter, OSY-61 Multiband).
//!
//! Bewusste Ausnahme vom Designsystem (Stevens Entscheidung vom 02.12.2026, `AGENTS.md`): Die
//! Fenster dieser drei Geräte sehen ihren Vorbildern so ähnlich wie möglich. Alles hier ist **im
//! Code gezeichnet** (Dreiecksnetze, Kreise, Linienzüge), keine Bild-, Schrift- oder
//! Ressourcendatei eines Vorbilds, keine fremden Namen. Maße und Farben stehen in
//! `docs/geraete-recherche/aussehen-*.md`.
//!
//! Die Bausteine wissen nichts über ein bestimmtes Gerät. Jedes Gerät gibt seine Farbwelt als
//! [`Palette`] mit (der Kanal-EQ: [`Palette::EQ`]; Limiter und Multiband legen ihre eigene
//! Konstante daneben an). Maße sind logische Punkte; die Bausteine wachsen nicht mit dem
//! Fenster, das tut nur die Anzeigefläche des Geräts.
//!
//! ## Übersicht
//!
//! | Baustein | Aufruf |
//! |---|---|
//! | Farben | [`hex`], [`deck`], [`misch`], [`heller`], [`Palette`] |
//! | Hintergrund mit Verlauf | [`grund`] |
//! | Fläche zwischen zwei Kurven, Verlauf unter einer Kurve | [`flaeche_zwischen`], [`flaeche_unter`] |
//! | Linienzug mit Farbe je Stützstelle, gestrichelte Linie | [`linie_farbig`], [`gestrichelt`] |
//! | Glühen und weicher Schatten | [`gluehen`], [`schatten`] |
//! | Flacher Drehregler mit Wertbogen | [`regler_flach`] (zeichnen: [`regler_flach_zeichnen`]) |
//! | Plastischer Drehregler mit hellem Keil | [`regler_plastisch`] (zeichnen: [`regler_plastisch_zeichnen`]) |
//! | Ring um einen Regler mit zwei Lagen (Bereich, Stand im Augenblick) | [`bereichsring`] |
//! | Helles Wertfeld beim Überfahren | [`wertfeld`] |
//! | Kleiner Symbolknopf, Textknopf mit Auswahl, Text ohne Fläche | [`symbolknopf`], [`textknopf`], [`textlink`] |
//! | Schalter mit Leuchtstreifen, kleines Schaltfeld | [`leuchtschalter`], [`schaltfeld`] |
//! | Waagerechter und senkrechter Schieber | [`schieber`], [`schieber_senkrecht`] |
//! | Fußleiste, Lasche (hängend, stehend), Strich über einem Eintrag | [`fussleiste`], [`lasche`], [`strich_ueber`] |
//! | Schwebendes Bedienfeld mit Buckel | [`Buckelfeld`], [`buckelfeld`] |
//! | Aufklappfeld über der Fußleiste (überfahren öffnet, Klick hält) | [`aufklappen`], [`aufklappfeld`] |
//! | Pegelanzeige mit Verlauf, wahlweise in Segmenten | [`meter`] |
//! | Schild mit Spitze | [`schild`] |
//! | Symbole | [`Symbol`], [`symbol`], [`linienzug`] |
//!
//! Bedienung der Regler wie in den Vorbildern: senkrecht ziehen (Umschalt = fein), Mausrad,
//! Strg-Klick = Standardwert. Den Doppelklick (Wert eintippen) wertet der Aufrufer aus, weil
//! nur er Einheit und Bereich kennt ([`super::bedien::eingabe_starten`]).
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};

// ---------------------------------------------------------------------------
// Farben
// ---------------------------------------------------------------------------

/// Farbe aus `0xRRGGBB`.
pub const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// Farbe mit Deckkraft 0…1.
pub fn deck(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a.clamp(0.0, 1.0))
}

/// Zwei Farben mischen (`t` = 0 → `a`, 1 → `b`), auch mit Deckkraft.
pub fn misch(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let k = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(k(a.r(), b.r()), k(a.g(), b.g()), k(a.b(), b.b()), k(a.a(), b.a()))
}

/// Deckende Farbe je Kanal um `n` heller (negativ: dunkler).
pub fn heller(c: Color32, n: i16) -> Color32 {
    let k = |x: u8| (x as i16 + n).clamp(0, 255) as u8;
    Color32::from_rgb(k(c.r()), k(c.g()), k(c.b()))
}

const fn weiss(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(a, a, a, a)
}

const fn schwarz(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(0, 0, 0, a)
}

/// Farbwelt eines Geräts. Alle Bausteine nehmen ihre Farben von hier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Hintergrund der Anzeige: oben, hellste Stelle, unten
    pub grund: [Color32; 3],
    /// Aufhellung zur Mitte hin (Weiß mit Deckkraft)
    pub grund_mitte: Color32,
    /// Rasterlinie (Weiß mit Deckkraft)
    pub raster: Color32,
    /// Fußleiste und ihre Oberkante
    pub leiste: Color32,
    pub leiste_kante: Color32,
    /// Lasche (Zeichen oben, Instanzknopf unten) und ihr heller Rand
    pub lasche: Color32,
    pub lasche_rand: Color32,
    /// Feld hinter Text (Bereichsknopf, Text beim Überfahren)
    pub feld: Color32,
    /// Schwebendes Bedienfeld: oben, unten; helle Oberkante; Deckkraft
    pub tafel: [Color32; 2],
    pub tafel_kante: Color32,
    pub tafel_deck: f32,
    /// Aufklappfeld über der Fußleiste
    pub klappe: Color32,
    /// Textknopf mit Auswahl, derselbe auf hellerem Grund, kleiner Symbolknopf
    pub knopf: Color32,
    pub knopf_hell: Color32,
    pub knopf_klein: Color32,
    /// Schalter mit Leuchtstreifen: oben, unten
    pub schalter: [Color32; 2],
    /// kleines Schaltfeld, aus
    pub schaltfeld_aus: Color32,
    /// Flacher Regler: Kappe oben, unten; Rand; Bahn eines Rings und ihr Rand
    pub kappe: [Color32; 2],
    pub kappe_rand: Color32,
    pub bahn: Color32,
    pub bahn_rand: Color32,
    /// Plastischer Regler: Kappe hell (zum Licht), dunkel; Keil und sein Strich; Ring und seine Teilstriche
    pub kuppe: [Color32; 2],
    pub keil: Color32,
    pub keil_strich: Color32,
    pub ring: Color32,
    pub ring_strich: Color32,
    /// Text: gewöhnlich, betont (Reglernamen), gedämpft (Auswahlknöpfe), schwach (Vorsätze),
    /// nicht bedienbar, Skalenzahlen, winzige Marken
    pub text: Color32,
    pub text_hell: Color32,
    pub text_matt: Color32,
    pub text_schwach: Color32,
    pub text_aus: Color32,
    pub skala: Color32,
    pub mikro: Color32,
    /// Symbol in einem Knopf
    pub zeichen: Color32,
    /// Akzente
    pub akzent: Color32,
    pub rot: Color32,
    pub rot_hell: Color32,
    pub blau: Color32,
    pub orange: Color32,
    /// Farbe des Gerätenamens
    pub kennfarbe: Color32,
    /// Pegelanzeige: unten, Mitte, oben; Spitzenmarke; Schacht und seine Innenkante; Segment aus
    pub meter: [Color32; 3],
    pub meter_spitze: Color32,
    pub schacht: Color32,
    pub schacht_kante: Color32,
    pub segment_aus: Color32,
    /// Helles Wertfeld beim Überfahren und sein Text
    pub wertfeld: Color32,
    pub wertfeld_text: Color32,
    /// Schild (oben, unten) und sein Text
    pub schild: [Color32; 2],
    pub schild_text: Color32,
}

impl Palette {
    /// Kanal-EQ (Vorbild Pro-Q 4): fast schwarz mit leichtem Violettstich, Akzent Gelb.
    /// Werte aus `docs/geraete-recherche/aussehen-eq.md`, Abschnitt 2 bis 4.
    pub const EQ: Palette = Palette {
        grund: [hex(0x0e0c0f), hex(0x1a171d), hex(0x121013)],
        grund_mitte: weiss(5),
        raster: weiss(15),
        leiste: hex(0x101012),
        leiste_kante: hex(0x2c262d),
        lasche: hex(0x1a191e),
        lasche_rand: hex(0x2c262d),
        feld: hex(0x1a181d),
        tafel: [hex(0x211e2c), hex(0x1c1a22)],
        tafel_kante: hex(0x34313f),
        tafel_deck: 0.94,
        klappe: hex(0x1b1a20),
        knopf: hex(0x24212b),
        knopf_hell: hex(0x2d2a35),
        knopf_klein: hex(0x25222c),
        schalter: [hex(0x38363f), hex(0x322c36)],
        schaltfeld_aus: hex(0x665e69),
        kappe: [hex(0x1d1d1e), hex(0x252127)],
        kappe_rand: hex(0x555263),
        bahn: hex(0x151219),
        bahn_rand: hex(0x322f36),
        kuppe: [hex(0x4a4852), hex(0x1f1d24)],
        keil: hex(0xdfdfea),
        keil_strich: hex(0x2c2c31),
        ring: hex(0x26242b),
        ring_strich: hex(0x4a4852),
        text: hex(0xcccbcd),
        text_hell: hex(0xd6d5d9),
        text_matt: hex(0x7e7c83),
        text_schwach: hex(0x868587),
        text_aus: hex(0x4e4d50),
        skala: hex(0x4e4c51),
        mikro: hex(0x58585a),
        zeichen: hex(0x9c99a0),
        akzent: hex(0xfdc616),
        rot: hex(0xa90d27),
        rot_hell: hex(0xee3038),
        blau: hex(0x3a9ee9),
        orange: hex(0xee5807),
        kennfarbe: hex(0xf5af2b),
        meter: [hex(0x195307), hex(0x81ac04), hex(0xc1be19)],
        meter_spitze: hex(0xd5c220),
        schacht: hex(0x1a181d),
        schacht_kante: hex(0x030301),
        segment_aus: hex(0x1e1c21),
        wertfeld: hex(0xe0e0e0),
        wertfeld_text: hex(0x1c1c1c),
        schild: [hex(0xf6c11e), hex(0xf0b417)],
        schild_text: hex(0x1d0e00),
    };
}

// ---------------------------------------------------------------------------
// Flächen und Linien
// ---------------------------------------------------------------------------

/// Hintergrund einer Anzeige: senkrechter Verlauf `pal.grund` (oben, hellste Stelle bei
/// `y_hell`, unten), dazu zur Mitte hin leicht aufgehellt.
pub fn grund(p: &Painter, pal: &Palette, rect: Rect, y_hell: f32) {
    let y_hell = y_hell.clamp(rect.top() + 1.0, rect.bottom() - 1.0);
    let ys = [rect.top(), rect.top() + (y_hell - rect.top()) * 0.3, y_hell, y_hell + (rect.bottom() - y_hell) * 0.5, rect.bottom()];
    let fs = [pal.grund[0], misch(pal.grund[0], pal.grund[1], 0.22), pal.grund[1], misch(pal.grund[1], pal.grund[2], 0.6), pal.grund[2]];
    const SPALTEN: usize = 8;
    let mut mesh = Mesh::default();
    for (y, f) in ys.iter().zip(fs) {
        for k in 0..=SPALTEN {
            let t = k as f32 / SPALTEN as f32;
            // Glocke über die Breite: Rand 0, Mitte 1
            let m = (std::f32::consts::PI * t).sin().powi(2);
            let auf = deck(pal.grund_mitte, m);
            let c = Color32::from_rgb(f.r().saturating_add(auf.r()), f.g().saturating_add(auf.g()), f.b().saturating_add(auf.b()));
            mesh.colored_vertex(pos2(rect.left() + rect.width() * t, *y), c);
        }
    }
    let n = (SPALTEN + 1) as u32;
    for z in 0..ys.len() as u32 - 1 {
        for k in 0..SPALTEN as u32 {
            let a = z * n + k;
            mesh.add_triangle(a, a + 1, a + n);
            mesh.add_triangle(a + 1, a + n + 1, a + n);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// Fläche zwischen zwei Linienzügen mit gleich vielen Stützstellen (gleiche x), Farbe je
/// Stützstelle oben und unten. Für Flächen zwischen zwei Kurven (dynamischer Bereich) und für
/// Flächen mit geschwungenem Umriss.
pub fn flaeche_zwischen(p: &Painter, oben: &[Pos2], unten: &[Pos2], farbe_oben: impl Fn(usize) -> Color32, farbe_unten: impl Fn(usize) -> Color32) {
    let n = oben.len().min(unten.len());
    if n < 2 {
        return;
    }
    let mut mesh = Mesh::default();
    mesh.reserve_vertices(2 * n);
    mesh.reserve_triangles(2 * (n - 1));
    for i in 0..n {
        mesh.colored_vertex(oben[i], farbe_oben(i));
        mesh.colored_vertex(unten[i], farbe_unten(i));
    }
    for i in 0..n as u32 - 1 {
        let k = 2 * i;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    p.add(Shape::mesh(mesh));
}

/// Fläche unter einer Kurve bis `y_unten`, Farbe an der Kurve `oben`, am Boden `unten`.
pub fn flaeche_unter(p: &Painter, kurve: &[Pos2], y_unten: f32, oben: Color32, unten: Color32) {
    let boden: Vec<Pos2> = kurve.iter().map(|q| pos2(q.x, y_unten.max(q.y))).collect();
    flaeche_zwischen(p, kurve, &boden, |_| oben, |_| unten);
}

/// Linienzug mit Farbe je Stützstelle (als Streifen-Netz), `breite` in Punkten.
pub fn linie_farbig(p: &Painter, punkte: &[Pos2], breite: f32, farbe: impl Fn(usize) -> Color32) {
    let n = punkte.len();
    if n < 2 {
        return;
    }
    let h = breite * 0.5;
    let mut links = Vec::with_capacity(n);
    let mut rechts = Vec::with_capacity(n);
    for i in 0..n {
        let t = punkte[(i + 1).min(n - 1)] - punkte[i.saturating_sub(1)];
        let nm = if t.length_sq() > 0.0 { vec2(-t.y, t.x).normalized() } else { vec2(0.0, 1.0) };
        links.push(punkte[i] - nm * h);
        rechts.push(punkte[i] + nm * h);
    }
    flaeche_zwischen(p, &links, &rechts, &farbe, &farbe);
}

/// Gestrichelte Linie (Vorschau bei bestehender Auswahl).
pub fn gestrichelt(p: &Painter, punkte: &[Pos2], breite: f32, farbe: Color32, strich: f32, luecke: f32) {
    if punkte.len() >= 2 {
        p.extend(Shape::dashed_line(punkte, Stroke::new(breite, farbe), strich, luecke));
    }
}

/// Weicher Schatten eines Rechtecks mit runden Ecken.
pub fn schatten(p: &Painter, rect: Rect, radius: f32, versatz: Vec2, weich: f32, farbe: Color32) {
    let r = radius.round().clamp(0.0, 255.0) as u8;
    p.add(egui::epaint::RectShape::filled(rect.translate(versatz), egui::CornerRadius::same(r), farbe).with_blur_width(weich));
}

/// Glühen um einen Kreis: außen am Radius `r` beginnend, `weite` Punkte weit, Deckkraft von
/// `farbe` nach außen auf 0.
pub fn gluehen(p: &Painter, c: Pos2, r: f32, weite: f32, farbe: Color32) {
    let ra = r + weite * 0.5;
    schatten(p, Rect::from_center_size(c, Vec2::splat(2.0 * ra)), ra, Vec2::ZERO, weite * 1.6, farbe);
}

/// Fläche abdunkeln (Solo, MIDI Learn, Greifen im Spektrum).
pub fn abdunkeln(p: &Painter, rect: Rect, staerke: f32) {
    p.rect_filled(rect, 0.0, schwarz((staerke.clamp(0.0, 1.0) * 255.0) as u8));
}

fn polar(c: Pos2, r: f32, grad: f32) -> Pos2 {
    let a = (grad - 90.0).to_radians();
    pos2(c.x + r * a.cos(), c.y + r * a.sin())
}

/// Kreis mit senkrechtem Verlauf und geglättetem Rand.
fn kreis_verlauf(p: &Painter, c: Pos2, r: f32, oben: Color32, unten: Color32) {
    super::rack::verlauf_kreis(p, c, r, 1, |q| misch(oben, unten, (q.y + 1.0) * 0.5));
}

// ---------------------------------------------------------------------------
// Drehregler
// ---------------------------------------------------------------------------

/// Winkel eines Reglers in Grad für die Stellung 0…1 (0 = 7:30 Uhr, 0,5 = 12 Uhr, 1 = 4:30 Uhr).
pub fn regler_winkel(stelle: f32) -> f32 {
    -135.0 + 270.0 * stelle.clamp(0.0, 1.0)
}

/// Reglerweg in Punkten für den ganzen Wertebereich; mit Umschalt das Zehnfache.
pub const REGLER_WEG: f64 = 200.0;

/// Wie ein Drehregler aussieht.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReglerBild {
    pub mitte: Pos2,
    /// Durchmesser der Kappe
    pub d: f32,
    /// Farbe des Wertbogens (flach) bzw. des betonten Ringstücks (plastisch)
    pub farbe: Color32,
    /// Wertbogen ab der Mitte (12 Uhr) statt ab dem linken Ende
    pub ab_mitte: bool,
    /// Maus darüber oder gezogen: Kappe und Rand heller
    pub betont: bool,
    /// ohne Wirkung: Bogen grau
    pub gedimmt: bool,
}

impl ReglerBild {
    pub fn neu(mitte: Pos2, d: f32, farbe: Color32) -> ReglerBild {
        ReglerBild { mitte, d, farbe, ab_mitte: false, betont: false, gedimmt: false }
    }

    pub fn ab_mitte(mut self) -> ReglerBild {
        self.ab_mitte = true;
        self
    }

    pub fn gedimmt(mut self, g: bool) -> ReglerBild {
        self.gedimmt = g;
        self
    }
}

/// Flachen Drehregler zeichnen (Vorbild Pro-Q 4): Kappe ohne Zeiger, 1 Punkt Rand, der Wert als
/// 3 Punkte breiter Bogen innen am Rand, an beiden Enden des Wegs ein kurzer Strich.
pub fn regler_flach_zeichnen(p: &Painter, pal: &Palette, b: &ReglerBild, wert: f32) {
    let r = b.d * 0.5;
    schatten(p, Rect::from_center_size(b.mitte, Vec2::splat(b.d)), r, vec2(0.0, 1.5), 8.0, schwarz(90));
    let auf = if b.betont { 8 } else { 0 };
    kreis_verlauf(p, b.mitte, r, heller(pal.kappe[0], auf), heller(pal.kappe[1], auf));
    let rand = if b.betont { heller(pal.kappe_rand, 30) } else { pal.kappe_rand };
    p.circle_stroke(b.mitte, r - 0.5, Stroke::new(1.0, rand));
    // Enden des Wegs
    for grad in [-135.0, 135.0] {
        p.line_segment([polar(b.mitte, r - 1.0, grad), polar(b.mitte, r + 4.0, grad)], Stroke::new(1.0, pal.kappe_rand));
    }
    let av = regler_winkel(wert);
    let von = if b.ab_mitte { 0.0 } else { -135.0 };
    let farbe = if b.gedimmt { pal.text_aus } else { b.farbe };
    let rb = r - 4.0;
    if (av - von).abs() >= 1.0 {
        widgets::bogen(p, b.mitte, rb, von, av, 3.0, farbe);
    } else {
        // Wert auf dem Anfang: eine kurze Marke, damit die Stellung zu sehen ist
        p.line_segment([polar(b.mitte, rb - 1.5, av), polar(b.mitte, rb + 1.5, av)], Stroke::new(2.0, farbe));
    }
}

/// Plastischen Drehregler zeichnen (Vorbilder Pro-L 2, Pro-MB): gewölbte Kappe mit Verlauf, ein
/// heller Keil in Tropfenform als Zeiger mit dunklem Strich, darum ein Ring mit sechs
/// Teilstrichen (Außendurchmesser `ring_d`; 0 = ohne Ring).
pub fn regler_plastisch_zeichnen(p: &Painter, pal: &Palette, b: &ReglerBild, ring_d: f32, wert: f32) {
    let r = b.d * 0.5;
    if ring_d > b.d {
        let rr = ring_d * 0.5;
        let breite = (rr - r).max(2.0);
        widgets::bogen(p, b.mitte, rr - breite * 0.5, -135.0, 135.0, breite, pal.ring);
        for k in 0..=6 {
            let grad = -135.0 + 45.0 * k as f32;
            p.line_segment([polar(b.mitte, r + 1.0, grad), polar(b.mitte, rr, grad)], Stroke::new(1.0, pal.ring_strich));
        }
    }
    schatten(p, Rect::from_center_size(b.mitte, Vec2::splat(b.d)), r, vec2(0.0, 3.0), 10.0, schwarz(140));
    let auf = if b.betont { 10 } else { 0 };
    let (hell, dunkel) = (heller(pal.kuppe[0], auf), heller(pal.kuppe[1], auf));
    // Licht von oben links: hellste Stelle der Kuppe dort
    super::rack::verlauf_kreis(p, b.mitte, r, 4, |q| {
        let licht = vec2(-0.35, -0.55);
        let d = ((q - licht).length() / 1.5).clamp(0.0, 1.0);
        misch(hell, dunkel, d * d * (3.0 - 2.0 * d))
    });
    p.circle_stroke(b.mitte, r - 0.5, Stroke::new(1.0, schwarz(110)));
    // Keil: Kreisausschnitt von 60° vom Rand nach innen, Spitze zur Mitte
    let av = regler_winkel(wert);
    let lang = (r * 1.04).min(28.0 * b.d / 54.0);
    let spitze = polar(b.mitte, r * 1.03 - lang, av);
    let mut umriss = vec![spitze];
    let n = 10;
    for i in 0..=n {
        let w = av - 30.0 + 60.0 * i as f32 / n as f32;
        // Bogen um die Spitze, damit der Keil am Kappenrand rund abschließt
        umriss.push(polar(spitze, lang, w));
    }
    let keil = if b.gedimmt { misch(pal.keil, pal.kuppe[1], 0.5) } else { pal.keil };
    super::rack::verlauf_flaeche(p, &umriss, 1, |q| misch(keil, heller(keil, -18), ((q - spitze).length() / lang).clamp(0.0, 1.0)));
    p.line_segment([polar(spitze, lang * 0.45, av), polar(spitze, lang * 0.8, av)], Stroke::new(1.5, pal.keil_strich));
    if b.betont {
        p.circle_stroke(b.mitte, r + 0.5, Stroke::new(1.0, deck(b.farbe, 0.5)));
    }
}

/// Farbe der gefüllten Länge eines waagerechten Schiebers: das ausgeschaltete Schaltfeld der
/// Palette, 32 Stufen dunkler (beim Kanal-EQ `0x463e49`, wie am Vorbild gemessen). Die leere
/// Bahn ist weitere 28 Stufen dunkler, überfahren ist die Füllung 26 Stufen heller.
pub fn schieber_bahn(pal: &Palette) -> Color32 {
    heller(pal.schaltfeld_aus, -32)
}

fn fein(ui: &Ui) -> bool {
    ui.input(|i| i.modifiers.shift)
}

/// Weg der Maus in diesem Bild für ein gezogenes Element. Im ersten Bild des Ziehens zählt der
/// ganze Weg seit dem Drücken: egui erkennt das Ziehen erst nach rund 6 Punkten, und mit
/// `Response::drag_delta` allein gingen sie dem Regler verloren (der Regler bliebe hinter der
/// Maus zurück).
pub fn zieh_weg(ui: &Ui, resp: &Response) -> Vec2 {
    if resp.drag_started() {
        ui.input(|i| match (i.pointer.press_origin(), i.pointer.latest_pos()) {
            (Some(von), Some(jetzt)) => jetzt - von,
            _ => i.pointer.delta(),
        })
    } else {
        resp.drag_delta()
    }
}

/// Bedienung eines Drehreglers (ohne Zeichnen): senkrecht ziehen (Umschalt = fein), Mausrad,
/// Strg-Klick = `standard`. `wert` und `standard` 0…1. Liefert Antwort und neuen Wert. Der Weg
/// zählt ab dem Drücken ([`zieh_weg`]): [`REGLER_WEG`] Punkte sind der ganze Reglerweg.
pub fn regler_bedienen(ui: &mut Ui, id: Id, flaeche: Rect, name: &str, info_wert: f64, wert: f64, standard: f64) -> (Response, f64) {
    let mut resp = ui.interact(flaeche, id, Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::slider(true, info_wert, name));
    let mut neu = wert;
    if resp.dragged() {
        let rid = id.with("roh");
        let mut roh: f64 = if resp.drag_started() { wert } else { ui.ctx().data(|d| d.get_temp(rid)).unwrap_or(wert) };
        let teiler = if fein(ui) { REGLER_WEG * 10.0 } else { REGLER_WEG };
        roh = (roh - zieh_weg(ui, &resp).y as f64 / teiler).clamp(0.0, 1.0);
        ui.ctx().data_mut(|d| d.insert_temp(rid, roh));
        neu = roh;
    }
    let rad = widgets::mausrad(ui, &resp) as f64;
    if rad != 0.0 {
        neu = (neu + rad * if fein(ui) { 0.005 } else { 0.02 }).clamp(0.0, 1.0);
    }
    if resp.clicked() && ui.input(|i| i.modifiers.command) {
        neu = standard.clamp(0.0, 1.0);
    }
    if neu != wert {
        resp.mark_changed();
    }
    (resp, neu)
}

/// Flacher Drehregler: bedienen ([`regler_bedienen`]) und zeichnen.
pub fn regler_flach(ui: &mut Ui, pal: &Palette, id: Id, bild: &ReglerBild, name: &str, info_wert: f64, wert: f64, standard: f64) -> (Response, f64) {
    let flaeche = Rect::from_center_size(bild.mitte, Vec2::splat(bild.d + 4.0));
    let (resp, neu) = regler_bedienen(ui, id, flaeche, name, info_wert, wert, standard);
    let mut b = *bild;
    b.betont = resp.hovered() || resp.dragged();
    regler_flach_zeichnen(ui.painter(), pal, &b, neu as f32);
    (resp, neu)
}

/// Plastischer Drehregler mit Keil: bedienen und zeichnen. Zusätzlich zur gemeinsamen
/// Bedienung lässt er sich am Keil im Kreis führen: Wer außerhalb der inneren Hälfte der Kappe
/// greift, dreht den Regler auf den Winkel zur Maus.
#[allow(clippy::too_many_arguments)]
pub fn regler_plastisch(ui: &mut Ui, pal: &Palette, id: Id, bild: &ReglerBild, ring_d: f32, name: &str, info_wert: f64, wert: f64, standard: f64) -> (Response, f64) {
    let flaeche = Rect::from_center_size(bild.mitte, Vec2::splat(bild.d.max(ring_d) + 4.0));
    let (mut resp, mut neu) = regler_bedienen(ui, id, flaeche, name, info_wert, wert, standard);
    let kid = id.with("kreis");
    if resp.drag_started() {
        let am_keil = ui.input(|i| i.pointer.press_origin()).is_some_and(|o| (o - bild.mitte).length() > bild.d * 0.25);
        ui.ctx().data_mut(|d| d.insert_temp(kid, am_keil));
    }
    if resp.dragged()
        && ui.ctx().data(|d| d.get_temp::<bool>(kid)).unwrap_or(false)
        && let Some(m) = ui.input(|i| i.pointer.interact_pos())
    {
        let v = m - bild.mitte;
        if v.length() > 4.0 {
            // Winkel ab 12 Uhr im Uhrzeigersinn, −180…180
            let grad = v.x.atan2(-v.y).to_degrees();
            neu = ((grad.clamp(-135.0, 135.0) + 135.0) / 270.0) as f64;
            if neu != wert {
                resp.mark_changed();
            }
        }
    }
    let mut b = *bild;
    b.betont = resp.hovered() || resp.dragged();
    regler_plastisch_zeichnen(ui.painter(), pal, &b, ring_d, neu as f32);
    (resp, neu)
}

/// Ring um einen Regler mit zwei Lagen: die Bahn (immer), darauf der eingestellte Bereich von
/// `bereich.0` bis `bereich.1` (Stellungen 0…1 auf dem Reglerweg) in `pal.rot`, darüber der
/// Stand im Augenblick von `bereich.0` bis `jetzt` in `pal.akzent`.
pub fn bereichsring(p: &Painter, pal: &Palette, mitte: Pos2, aussen_d: f32, breite: f32, bereich: Option<(f32, f32)>, jetzt: Option<f32>) {
    let r = aussen_d * 0.5 - breite * 0.5;
    widgets::bogen(p, mitte, r, -135.0, 135.0, breite + 1.0, pal.bahn_rand);
    widgets::bogen(p, mitte, r, -135.0, 135.0, breite - 1.0, pal.bahn);
    if let Some((a, b)) = bereich
        && (a - b).abs() > 0.002
    {
        let (wa, wb) = (regler_winkel(a), regler_winkel(b));
        let n = (((wb - wa).abs() / 4.0).ceil() as usize).max(2);
        // von dunklem zu hellem Rot über die Länge
        let mitte_linie: Vec<Pos2> = (0..=n).map(|i| polar(mitte, r, wa + (wb - wa) * i as f32 / n as f32)).collect();
        linie_farbig(p, &mitte_linie, breite - 2.0, |i| misch(pal.rot, pal.rot_hell, i as f32 / n as f32));
        if let Some(j) = jetzt
            && (j - a).abs() > 0.002
        {
            let wj = regler_winkel(j);
            let m = (((wj - wa).abs() / 4.0).ceil() as usize).max(2);
            let linie: Vec<Pos2> = (0..=m).map(|i| polar(mitte, r, wa + (wj - wa) * i as f32 / m as f32)).collect();
            linie_farbig(p, &linie, breite - 2.0, |_| heller(pal.akzent, 20));
        }
    }
}

/// Helles Wertfeld beim Überfahren eines Reglers: erste Zeile halbfett (Name), darunter die
/// Werte. Liegt über allem, unter `anker` (Mitte der Oberkante).
pub fn wertfeld(ui: &Ui, pal: &Palette, anker: Pos2, zeilen: &[&str]) {
    if zeilen.is_empty() {
        return;
    }
    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("osynth-vorbild-wertfeld")));
    let fett = theme::schrift_semibold(theme::FS_NEBEN);
    let normal = theme::schrift(theme::FS_NEBEN);
    let galleys: Vec<_> = zeilen.iter().enumerate().map(|(i, z)| p.layout_no_wrap(z.to_string(), if i == 0 { fett.clone() } else { normal.clone() }, pal.wertfeld_text)).collect();
    let b = galleys.iter().map(|g| g.size().x).fold(0.0f32, f32::max) + 20.0;
    let h = 14.0 * galleys.len() as f32 + 10.0;
    let schirm = ui.ctx().content_rect();
    let x = (anker.x - b * 0.5).clamp(schirm.left() + 2.0, (schirm.right() - b - 2.0).max(schirm.left() + 2.0));
    let y = if anker.y + h + 2.0 > schirm.bottom() { anker.y - h - 70.0 } else { anker.y };
    let rect = Rect::from_min_size(pos2(x, y), vec2(b, h));
    schatten(&p, rect, 5.0, vec2(0.0, 2.0), 8.0, schwarz(120));
    p.rect_filled(rect, 5.0, pal.wertfeld);
    for (i, g) in galleys.into_iter().enumerate() {
        let gx = rect.center().x - g.size().x * 0.5;
        p.galley(pos2(gx.round(), rect.top() + 5.0 + 14.0 * i as f32), g, pal.wertfeld_text);
    }
}

// ---------------------------------------------------------------------------
// Symbole
// ---------------------------------------------------------------------------

/// Selbst gezeichnete Symbole der Knöpfe (allgemein übliche Zeichen).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    /// Ein/Aus: offener Kreis mit Strich
    Ein,
    Kreuz,
    Kopfhoerer,
    Schere,
    PfeilLinks,
    PfeilRechts,
    PfeilUnten,
    /// „»“ aufklappen
    DoppelRechts,
    /// „«“ zuklappen
    DoppelLinks,
    /// zwei Zahnräder (Kopplung)
    Zahnraeder,
    /// fünf Balken (spektral)
    Balken,
    /// drei Tasten
    Klaviatur,
    Stift,
    /// vier Eckwinkel
    Vollbild,
    Rueckgaengig,
    Wiederholen,
    Schneeflocke,
    /// zwei Kreise: 0 beide (Stereo), 1 linker betont, 2 rechter betont, 3 Mitte, 4 Seite
    Kreise(u8),
    /// Ø Phase drehen
    Phase,
    /// drei Reihen Punkte (Pegelanzeige)
    Punkte,
    /// Rechteck mit Strich darüber (Gerät umgehen)
    Umgehen,
    /// Pfeil auf eine Spitze (Greifen im Spektrum)
    Greifen,
    /// zwei sich überdeckende Bögen (Kollisionen)
    Kollision,
    /// Pfeil in einen Kasten (externer Eingang)
    Extern,
    /// Doppelpfeil mit Strichen (freier Bereich)
    Bereich,
    /// diagonaler Doppelpfeil (Fenstergröße)
    Groesse,
    /// Liste (Instanzen)
    Liste,
    /// Welle mit abgeflachter Kuppe (Klangfärbung)
    Welle,
    /// geneigte Linie über einer Grundlinie (Neigung des Spektrums)
    Neigung,
}

/// Linienzug aus Punkten im Einheitsquadrat (0…1) in ein Feld der Kantenlänge `g` um `c`.
pub fn linienzug(p: &Painter, c: Pos2, g: f32, punkte: &[(f32, f32)], breite: f32, farbe: Color32) {
    let pts: Vec<Pos2> = punkte.iter().map(|(x, y)| pos2(c.x + (x - 0.5) * g, c.y + (y - 0.5) * g)).collect();
    if pts.len() >= 2 {
        p.add(Shape::line(pts, Stroke::new(breite, farbe)));
    }
}

/// Symbol in ein Feld der Kantenlänge `g` um `c` zeichnen.
pub fn symbol(p: &Painter, s: Symbol, c: Pos2, g: f32, farbe: Color32) {
    let w = (g / 11.0).clamp(1.2, 1.8);
    let st = Stroke::new(w, farbe);
    let l = |pts: &[(f32, f32)]| linienzug(p, c, g, pts, w, farbe);
    let h = g * 0.5;
    match s {
        Symbol::Ein => {
            let n = 14;
            let pts: Vec<Pos2> = (0..=n).map(|i| polar(c, h * 0.78, 35.0 + 290.0 * i as f32 / n as f32)).collect();
            p.add(Shape::line(pts, st));
            p.line_segment([c + vec2(0.0, -h), c + vec2(0.0, -h * 0.15)], st);
        }
        Symbol::Kreuz => {
            l(&[(0.14, 0.14), (0.86, 0.86)]);
            l(&[(0.14, 0.86), (0.86, 0.14)]);
        }
        Symbol::Kopfhoerer => {
            let n = 12;
            let pts: Vec<Pos2> = (0..=n).map(|i| polar(c + vec2(0.0, h * 0.15), h * 0.8, -90.0 + 180.0 * i as f32 / n as f32)).collect();
            p.add(Shape::line(pts, st));
            for sx in [-1.0, 1.0] {
                p.rect_filled(Rect::from_center_size(c + vec2(sx * h * 0.72, h * 0.5), vec2(h * 0.42, h * 0.8)), 1.0, farbe);
            }
        }
        Symbol::Schere => {
            l(&[(0.3, 0.05), (0.62, 0.72)]);
            l(&[(0.7, 0.05), (0.38, 0.72)]);
            p.circle_stroke(c + vec2(-h * 0.36, h * 0.66), h * 0.24, st);
            p.circle_stroke(c + vec2(h * 0.36, h * 0.66), h * 0.24, st);
        }
        Symbol::PfeilLinks => l(&[(0.64, 0.14), (0.3, 0.5), (0.64, 0.86)]),
        Symbol::PfeilRechts => l(&[(0.36, 0.14), (0.7, 0.5), (0.36, 0.86)]),
        Symbol::PfeilUnten => l(&[(0.14, 0.34), (0.5, 0.7), (0.86, 0.34)]),
        Symbol::DoppelRechts => {
            l(&[(0.16, 0.18), (0.46, 0.5), (0.16, 0.82)]);
            l(&[(0.54, 0.18), (0.84, 0.5), (0.54, 0.82)]);
        }
        Symbol::DoppelLinks => {
            l(&[(0.46, 0.18), (0.16, 0.5), (0.46, 0.82)]);
            l(&[(0.84, 0.18), (0.54, 0.5), (0.84, 0.82)]);
        }
        Symbol::Zahnraeder => {
            for (m, r, z) in [(c + vec2(-h * 0.2, -h * 0.1), h * 0.5, 8), (c + vec2(h * 0.58, h * 0.52), h * 0.28, 6)] {
                p.circle_stroke(m, r * 0.72, st);
                for k in 0..z {
                    let grad = 360.0 * k as f32 / z as f32;
                    p.line_segment([polar(m, r * 0.72, grad), polar(m, r * 1.12, grad)], st);
                }
            }
        }
        Symbol::Balken => {
            for (k, hoehe) in [0.3f32, 0.62, 0.85, 0.62, 0.3].into_iter().enumerate() {
                let x = c.x + (k as f32 - 2.0) * g * 0.2;
                p.line_segment([pos2(x, c.y + h * 0.7), pos2(x, c.y + h * 0.7 - g * 0.8 * hoehe)], Stroke::new((g * 0.12).max(1.5), farbe));
            }
        }
        Symbol::Klaviatur => {
            for k in 0..3 {
                let x = c.x + (k as f32 - 1.0) * g * 0.3;
                p.rect_filled(Rect::from_center_size(pos2(x, c.y), vec2(g * 0.2, g * 0.9)), 0.5, farbe);
            }
            for k in 0..2 {
                let x = c.x + (k as f32 - 0.5) * g * 0.3;
                p.rect_filled(Rect::from_center_size(pos2(x, c.y - g * 0.14), vec2(g * 0.2, g * 0.62)), 0.0, deck(farbe, 0.45));
            }
        }
        Symbol::Stift => {
            l(&[(0.86, 0.1), (0.3, 0.66)]);
            l(&[(0.3, 0.66), (0.1, 0.9), (0.38, 0.74)]);
            p.line_segment([c + vec2(h * 0.72, -h * 0.8), c + vec2(-h * 0.36, h * 0.3)], Stroke::new(w * 2.2, deck(farbe, 0.55)));
        }
        Symbol::Vollbild => {
            for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let e = c + vec2(sx * h * 0.85, sy * h * 0.85);
                p.add(Shape::line(vec![e - vec2(sx * h * 0.55, 0.0), e, e - vec2(0.0, sy * h * 0.55)], st));
            }
        }
        Symbol::Rueckgaengig | Symbol::Wiederholen => {
            let sx = if s == Symbol::Rueckgaengig { 1.0 } else { -1.0 };
            let n = 10;
            let pts: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let q = polar(c + vec2(0.0, h * 0.25), h * 0.72, -100.0 + 200.0 * i as f32 / n as f32);
                    pos2(c.x + sx * (q.x - c.x), q.y)
                })
                .collect();
            let anfang = pts[0];
            p.add(Shape::line(pts, st));
            p.add(Shape::line(vec![anfang + vec2(sx * h * 0.05, -h * 0.62), anfang, anfang + vec2(sx * h * 0.62, -h * 0.06)], st));
        }
        Symbol::Schneeflocke => {
            for k in 0..3 {
                let grad = 60.0 * k as f32;
                p.line_segment([polar(c, h * 0.9, grad), polar(c, h * 0.9, grad + 180.0)], st);
            }
            for k in 0..6 {
                let grad = 60.0 * k as f32;
                let fuss = polar(c, h * 0.55, grad);
                p.line_segment([fuss, polar(c, h * 0.9, grad + 22.0)], st);
                p.line_segment([fuss, polar(c, h * 0.9, grad - 22.0)], st);
            }
        }
        Symbol::Kreise(art) => {
            let r = h * 0.62;
            let (dl, dr) = match art {
                3 => (-0.22, 0.22),
                4 => (-0.62, 0.62),
                _ => (-0.38, 0.38),
            };
            let (fl, fr) = match art {
                1 => (farbe, deck(farbe, 0.45)),
                2 => (deck(farbe, 0.45), farbe),
                _ => (farbe, farbe),
            };
            p.circle_stroke(c + vec2(h * dl, 0.0), r, Stroke::new(w, fl));
            p.circle_stroke(c + vec2(h * dr, 0.0), r, Stroke::new(w, fr));
            if art == 3 {
                p.circle_stroke(c, r * 0.5, Stroke::new(w, farbe));
            }
        }
        Symbol::Phase => {
            p.circle_stroke(c, h * 0.62, st);
            l(&[(0.74, 0.08), (0.26, 0.92)]);
        }
        Symbol::Punkte => {
            for z in 0..3 {
                for k in 0..3 {
                    p.circle_filled(c + vec2((k as f32 - 1.0) * g * 0.28, (z as f32 - 1.0) * g * 0.3), g * 0.08, farbe);
                }
            }
        }
        Symbol::Umgehen => {
            p.rect_stroke(Rect::from_center_size(c + vec2(0.0, h * 0.25), vec2(g * 0.7, g * 0.5)), 1.0, st, egui::StrokeKind::Middle);
            l(&[(0.15, 0.1), (0.85, 0.1)]);
        }
        Symbol::Greifen => {
            l(&[(0.05, 0.9), (0.3, 0.3), (0.5, 0.62), (0.7, 0.2), (0.95, 0.9)]);
            p.circle_filled(c + vec2(g * 0.2, -g * 0.3), g * 0.11, farbe);
        }
        Symbol::Kollision => {
            l(&[(0.05, 0.9), (0.22, 0.5), (0.4, 0.15), (0.58, 0.5), (0.75, 0.9)]);
            l(&[(0.25, 0.9), (0.42, 0.5), (0.6, 0.15), (0.78, 0.5), (0.95, 0.9)]);
        }
        Symbol::Extern => {
            l(&[(0.5, 0.0), (0.5, 0.62)]);
            l(&[(0.28, 0.4), (0.5, 0.62), (0.72, 0.4)]);
            l(&[(0.1, 0.55), (0.1, 0.95), (0.9, 0.95), (0.9, 0.55)]);
        }
        Symbol::Bereich => {
            l(&[(0.0, 0.25), (0.0, 0.75)]);
            l(&[(1.0, 0.25), (1.0, 0.75)]);
            l(&[(0.12, 0.5), (0.88, 0.5)]);
            l(&[(0.3, 0.3), (0.12, 0.5), (0.3, 0.7)]);
            l(&[(0.7, 0.3), (0.88, 0.5), (0.7, 0.7)]);
        }
        Symbol::Groesse => {
            l(&[(0.1, 0.9), (0.9, 0.1)]);
            l(&[(0.5, 0.1), (0.9, 0.1), (0.9, 0.5)]);
            l(&[(0.1, 0.5), (0.1, 0.9), (0.5, 0.9)]);
        }
        Symbol::Liste => {
            for z in 0..3 {
                let y = 0.2 + 0.3 * z as f32;
                l(&[(0.1, y), (0.9, y)]);
            }
        }
        Symbol::Neigung => {
            l(&[(0.05, 0.85), (0.95, 0.85)]);
            l(&[(0.1, 0.7), (0.9, 0.15)]);
            l(&[(0.62, 0.15), (0.9, 0.15), (0.9, 0.42)]);
        }
        Symbol::Welle => {
            // eine Periode: oben abgeflacht (gesättigt), unten rund
            l(&[(0.0, 0.5), (0.1, 0.24), (0.2, 0.16), (0.36, 0.16), (0.46, 0.34), (0.56, 0.62), (0.66, 0.82), (0.76, 0.86), (0.88, 0.74), (1.0, 0.5)]);
        }
    }
}

// ---------------------------------------------------------------------------
// Knöpfe und Schalter
// ---------------------------------------------------------------------------

/// Kleiner Symbolknopf (Quadrat mit runden Ecken): `flaeche` zeichnet den dunklen Grund,
/// `farbe` übersteuert die Symbolfarbe (z. B. Rot für „an“). Beim Überfahren wird er heller.
#[allow(clippy::too_many_arguments)]
pub fn symbolknopf(ui: &mut Ui, pal: &Palette, id: Id, rect: Rect, s: Symbol, hilfe: &str, farbe: Option<Color32>, flaeche: bool) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hilfe));
    let p = ui.painter();
    let aktiv = resp.hovered() || resp.is_pointer_button_down_on();
    if flaeche {
        p.rect_filled(rect, 4.0, if aktiv { heller(pal.knopf_klein, 14) } else { pal.knopf_klein });
    } else if aktiv {
        p.rect_filled(rect, 4.0, pal.feld);
    }
    let f = match farbe {
        Some(f) if aktiv => heller(f, 24),
        Some(f) => f,
        None if aktiv => pal.text_hell,
        None => pal.zeichen,
    };
    let g = (rect.width().min(rect.height()) * 0.56).min(13.0);
    symbol(p, s, rect.center(), g, f);
    resp.on_hover_text(hilfe)
}

/// Was vor dem Text eines [`textknopf`]s steht.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Vorsatz {
    Nichts,
    Symbol(Symbol),
    /// eigener Linienzug im Einheitsquadrat ([`linienzug`]), z. B. die Form eines Filters
    Zug(&'static [(f32, f32)]),
    /// Symbol und Farbpunkt (Kanalwahl)
    SymbolPunkt(Symbol, Color32),
    Punkt(Color32),
}

/// Textknopf mit Auswahl (Form, Kanal, Betriebsart): 23 Punkte hoch, Ecken 6, links ein
/// Vorsatz, dann der Text. `name` beschriftet ihn für Bedienhilfen und Tests („Art: Glocke“).
#[allow(clippy::too_many_arguments)]
pub fn textknopf(ui: &mut Ui, pal: &Palette, id: Id, rect: Rect, vorsatz: Vorsatz, text: &str, name: &str, hell: bool) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let aktiv = resp.hovered() || offen;
    let p = ui.painter();
    let grund = if hell { pal.knopf_hell } else { pal.knopf };
    let grund = if aktiv { heller(grund, 10) } else { grund };
    p.rect_filled(rect, 6.0, grund);
    // feine helle Oberkante
    p.line_segment([pos2(rect.left() + 5.0, rect.top() + 0.5), pos2(rect.right() - 5.0, rect.top() + 0.5)], Stroke::new(1.0, heller(grund, 9)));
    let farbe = if aktiv { heller(pal.text_hell, 0) } else { pal.text_matt };
    let mut x = rect.left() + 9.0;
    let cy = rect.center().y;
    match vorsatz {
        Vorsatz::Nichts => {}
        Vorsatz::Symbol(s) => {
            symbol(p, s, pos2(x + 8.0, cy), 13.0, farbe);
            x += 24.0;
        }
        Vorsatz::Zug(zug) => {
            linienzug(p, pos2(x + 8.0, cy), 14.0, zug, 1.4, farbe);
            x += 24.0;
        }
        Vorsatz::SymbolPunkt(s, punkt) => {
            symbol(p, s, pos2(x + 8.0, cy), 13.0, farbe);
            p.circle_filled(pos2(x + 24.0, cy), 2.8, punkt);
            x += 33.0;
        }
        Vorsatz::Punkt(punkt) => {
            p.circle_filled(pos2(x + 4.0, cy), 3.5, punkt);
            x += 15.0;
        }
    }
    widgets::text_gekuerzt(p, Rect::from_x_y_ranges(x..=rect.right() - 6.0, rect.y_range()), Align2::LEFT_CENTER, text, theme::schrift(theme::FS_TEXT), farbe);
    resp
}

/// Text ohne Fläche (Kopfzone, Fußleiste): beim Überfahren heller und mit Feld dahinter.
/// `pos` ist der Anker nach `anker`. Mit `bedienbar = false` grau und ohne Klick.
#[allow(clippy::too_many_arguments)]
pub fn textlink(ui: &mut Ui, pal: &Palette, id: Id, pos: Pos2, anker: Align2, text: &str, name: &str, farbe: Color32, bedienbar: bool) -> Response {
    let font = theme::schrift(theme::FS_TEXT);
    let b = widgets::textbreite(ui, text, font.clone());
    let rect = anker.anchor_size(pos, vec2(b, 16.0)).expand2(vec2(7.0, 3.0));
    let resp = ui.interact(rect, id, if bedienbar { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bedienbar, name));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let aktiv = bedienbar && (resp.hovered() || offen);
    let p = ui.painter();
    if aktiv {
        p.rect_filled(rect, 4.0, heller(pal.feld, 8));
    }
    let f = if !bedienbar { pal.text_aus } else if aktiv { heller(farbe, 30) } else { farbe };
    p.text(rect.center(), Align2::CENTER_CENTER, text, font, f);
    resp
}

/// Schalter mit Leuchtstreifen links (Leiste des Analyzers): Fläche mit Verlauf, an = der
/// Streifen leuchtet in `leuchtfarbe`. `inhalt`: Text und/oder Symbol.
#[allow(clippy::too_many_arguments)]
pub fn leuchtschalter(ui: &mut Ui, pal: &Palette, id: Id, rect: Rect, s: Option<Symbol>, text: &str, name: &str, an: bool, leuchtfarbe: Color32) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, name));
    let aktiv = resp.hovered();
    let p = ui.painter();
    let auf = if aktiv { 10 } else { 0 };
    super::rack::flaeche_senkrecht(p, rect, 4.0, heller(pal.schalter[0], auf), heller(pal.schalter[1], auf));
    let streifen = Rect::from_min_max(rect.left_top() + vec2(1.5, 2.0), pos2(rect.left() + 4.5, rect.bottom() - 2.0));
    if an {
        gluehen(p, streifen.center(), 2.0, 5.0, deck(leuchtfarbe, 0.35));
    }
    p.rect_filled(streifen, 1.5, if an { leuchtfarbe } else { heller(pal.schalter[1], -22) });
    let farbe = if an || aktiv { pal.text_hell } else { misch(pal.text, pal.text_matt, 0.45) };
    let innen = Rect::from_min_max(pos2(rect.left() + 6.0, rect.top()), rect.max);
    match (s, text.is_empty()) {
        (Some(s), true) => symbol(p, s, innen.center(), 12.0, farbe),
        (Some(s), false) => {
            symbol(p, s, pos2(innen.left() + 12.0, innen.center().y), 12.0, farbe);
            p.text(pos2(innen.left() + 24.0, innen.center().y), Align2::LEFT_CENTER, text, theme::schrift(theme::FS_NEBEN), farbe);
        }
        (None, _) => {
            p.text(innen.center(), Align2::CENTER_CENTER, text, theme::schrift(theme::FS_NEBEN), farbe);
        }
    }
    resp
}

/// Kleines Schaltfeld (eines von mehreren gleich breiten nebeneinander): an = Fläche in
/// `farbe_an`, aus = `pal.schaltfeld_aus`. `rund`: welche Ecken rund sind (links, rechts).
#[allow(clippy::too_many_arguments)]
pub fn schaltfeld(ui: &mut Ui, pal: &Palette, id: Id, rect: Rect, s: Option<Symbol>, text: &str, name: &str, an: bool, farbe_an: Color32, rund: (bool, bool)) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, name));
    let p = ui.painter();
    let grund = if an { farbe_an } else { pal.schaltfeld_aus };
    let grund = if resp.hovered() { heller(grund, 16) } else { grund };
    let r = |b: bool| if b { 3 } else { 0 };
    p.rect_filled(rect, egui::CornerRadius { nw: r(rund.0), sw: r(rund.0), ne: r(rund.1), se: r(rund.1) }, grund);
    let farbe = if an { hex(0xffffff) } else { hex(0x1c1a1f) };
    match s {
        Some(s) => symbol(p, s, rect.center(), (rect.height() * 0.62).clamp(8.0, 12.0), farbe),
        None => {
            p.text(rect.center(), Align2::CENTER_CENTER, text, theme::schrift_semibold(theme::FS_KLEIN), farbe);
        }
    }
    resp
}

/// Waagerechter Schieber ohne Knopf: Die gefüllte Länge ist der Wert (0…1), in der Mitte eine
/// feine Marke. Ziehen, Mausrad, Strg-Klick = `standard`. Liefert Antwort und neuen Wert.
/// Die Farben kommen aus der Palette ([`schieber_bahn`]).
#[allow(clippy::too_many_arguments)]
pub fn schieber(ui: &mut Ui, pal: &Palette, id: Id, rect: Rect, name: &str, info_wert: f64, wert: f64, standard: f64) -> (Response, f64) {
    let flaeche = rect.expand2(vec2(2.0, 5.0));
    let mut resp = ui.interact(flaeche, id, Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::slider(true, info_wert, name));
    let mut neu = wert;
    if resp.dragged() {
        let teiler = rect.width().max(1.0) as f64 * if fein(ui) { 10.0 } else { 1.0 };
        neu = (neu + zieh_weg(ui, &resp).x as f64 / teiler).clamp(0.0, 1.0);
    }
    let rad = widgets::mausrad(ui, &resp) as f64;
    if rad != 0.0 {
        neu = (neu + rad * if fein(ui) { 0.005 } else { 0.02 }).clamp(0.0, 1.0);
    }
    if resp.clicked() && ui.input(|i| i.modifiers.command) {
        neu = standard;
    }
    if neu != wert {
        resp.mark_changed();
    }
    let p = ui.painter();
    let bahn = schieber_bahn(pal);
    p.rect_filled(rect, rect.height() * 0.5, heller(bahn, -28));
    let voll = Rect::from_min_max(rect.min, pos2(rect.left() + rect.width() * neu as f32, rect.bottom()));
    if voll.width() > 1.0 {
        p.rect_filled(voll, rect.height() * 0.5, if resp.hovered() || resp.dragged() { heller(bahn, 26) } else { bahn });
    }
    let xm = rect.left() + rect.width() * standard as f32;
    p.line_segment([pos2(xm, rect.top()), pos2(xm, rect.bottom())], Stroke::new(1.0, pal.bahn));
    (resp, neu)
}

/// Knauf eines waagerechten [`schieber`]s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knauf {
    /// kleines Dreieck unter der Bahn, Spitze an der Bahn
    Dreieck,
    /// abgerundeter Griff auf der Bahn mit zwei Rillen
    Griff,
}

/// Lage des Knaufs eines waagerechten Schiebers auf der Bahn `rect` beim Wert `wert` (0…1).
pub fn knauf_x(rect: Rect, wert: f64) -> f32 {
    rect.left() + rect.width() * wert.clamp(0.0, 1.0) as f32
}

/// Knauf zu einem [`schieber`] zeichnen (nach dem Schieber aufrufen, mit derselben Bahn und
/// dem Wert, den er geliefert hat). `betont`: überfahren oder gezogen.
pub fn schieber_knauf(p: &Painter, pal: &Palette, rect: Rect, wert: f64, art: Knauf, betont: bool) {
    let x = knauf_x(rect, wert);
    let farbe = if betont { hex(0xffffff) } else { pal.zeichen };
    match art {
        Knauf::Dreieck => {
            let y = rect.bottom() + 1.5;
            p.add(egui::Shape::convex_polygon(vec![pos2(x, y), pos2(x + 4.5, y + 5.5), pos2(x - 4.5, y + 5.5)], farbe, Stroke::NONE));
        }
        Knauf::Griff => {
            let griff = Rect::from_center_size(pos2(x, rect.center().y), vec2(16.0, 14.0));
            schatten(p, griff, 4.0, vec2(0.0, 1.0), 4.0, Color32::from_black_alpha(90));
            p.rect_filled(griff, 4.0, heller(pal.schaltfeld_aus, if betont { 12 } else { -6 }));
            p.rect_stroke(griff, 4.0, Stroke::new(1.0, heller(pal.schaltfeld_aus, 30)), egui::StrokeKind::Inside);
            for dx in [-2.0, 2.0] {
                p.line_segment([pos2(x + dx, griff.top() + 4.0), pos2(x + dx, griff.bottom() - 4.0)], Stroke::new(1.0, pal.text_hell));
            }
        }
    }
}

/// Bildzeichen für Anstieg (`steigend`) oder Abfall auf der Kappe eines Reglers: eine kleine
/// gefüllte Form, die schnell ansteigt und oben bleibt, bzw. oben beginnt und abfällt.
pub fn zeitzeichen(p: &Painter, mitte: Pos2, groesse: f32, steigend: bool, farbe: Color32) {
    let h = groesse * 0.5;
    let s = if steigend { 1.0 } else { -1.0 };
    let pts = [(-1.0, 0.8), (-1.0, 0.15), (-0.55, -0.45), (0.0, -0.8), (1.0, -0.8), (1.0, 0.8)];
    let mut ecken: Vec<Pos2> = pts.iter().map(|(x, y)| pos2(mitte.x + s * x * h, mitte.y + y * h)).collect();
    if !steigend {
        // gleiche Umlaufrichtung wie beim steigenden Zeichen
        ecken.reverse();
    }
    p.add(egui::Shape::convex_polygon(ecken, farbe, Stroke::NONE));
}

/// Senkrechter Schieber mit Verlauf (Schwelle): Bahn von `unten` nach `oben` gefärbt, eine helle
/// Marke bei `wert` (0 unten … 1 oben), dahinter optional ein Pegel `pegel` (0…1), der die
/// Bahn bis dorthin aufhellt. Klicken und Ziehen setzen die Marke an die Maus (Umschalt: fein,
/// relativ), dazu das Mausrad. Liefert Antwort und neuen Wert.
#[allow(clippy::too_many_arguments)]
pub fn schieber_senkrecht(ui: &mut Ui, pal: &Palette, id: Id, rect: Rect, name: &str, info_wert: f64, wert: f64, pegel: Option<f32>, farben: (Color32, Color32)) -> (Response, f64) {
    let flaeche = rect.expand2(vec2(7.0, 2.0));
    let mut resp = ui.interact(flaeche, id, Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::slider(true, info_wert, name));
    let mut neu = wert;
    if fein(ui) && resp.dragged() {
        neu = (neu - resp.drag_delta().y as f64 / (rect.height().max(1.0) as f64 * 10.0)).clamp(0.0, 1.0);
    } else if (resp.dragged() || resp.clicked())
        && let Some(m) = resp.interact_pointer_pos()
    {
        // die Marke folgt der Maus
        neu = ((rect.bottom() - m.y) / rect.height().max(1.0)).clamp(0.0, 1.0) as f64;
    }
    let rad = widgets::mausrad(ui, &resp) as f64;
    if rad != 0.0 {
        neu = (neu + rad * if fein(ui) { 0.005 } else { 0.02 }).clamp(0.0, 1.0);
    }
    if neu != wert {
        resp.mark_changed();
    }
    let p = ui.painter();
    let dunkel = |c: Color32| misch(c, pal.bahn, 0.62);
    super::rack::flaeche_senkrecht(p, rect, rect.width() * 0.5, dunkel(farben.1), dunkel(farben.0));
    if let Some(pg) = pegel
        && pg > 0.01
    {
        let y = rect.bottom() - rect.height() * pg.clamp(0.0, 1.0);
        let teil = Rect::from_min_max(pos2(rect.left(), y), rect.max);
        super::rack::flaeche_senkrecht(p, teil, rect.width() * 0.5, misch(farben.0, farben.1, pg), farben.0);
    }
    let y = rect.bottom() - rect.height() * neu as f32;
    let marke = if resp.hovered() || resp.dragged() { hex(0xffffff) } else { pal.text_hell };
    p.line_segment([pos2(rect.left() - 3.0, y), pos2(rect.right() + 3.0, y)], Stroke::new(1.5, marke));
    (resp, neu)
}

// ---------------------------------------------------------------------------
// Leisten und Laschen
// ---------------------------------------------------------------------------

/// Fußleiste: eigene Fläche mit 1 Pixel heller Oberkante.
pub fn fussleiste(p: &Painter, pal: &Palette, rect: Rect) {
    p.rect_filled(rect, 0.0, pal.leiste);
    widgets::linie_h(p, rect.left(), rect.right(), rect.top(), pal.leiste_kante);
}

/// Wie eine [`lasche`] an ihrer Leiste hängt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaschenArt {
    /// hängt von oben in die Anzeige, unten rund auslaufend (Zeichen und Gerätename)
    Haengend,
    /// steht auf der Fußleiste, oben rund (Instanzknopf)
    Stehend,
}

/// Lasche mit geschwungenen Flanken: `rect` ist die flache Fläche, die Flanken laufen links
/// und rechts je `auslauf` Punkte weit weich in die Leiste aus.
pub fn lasche(p: &Painter, pal: &Palette, rect: Rect, art: LaschenArt, auslauf: f32) {
    let n = 14;
    let (y_fuss, y_kopf) = match art {
        LaschenArt::Haengend => (rect.top(), rect.bottom()),
        LaschenArt::Stehend => (rect.bottom(), rect.top()),
    };
    // Flanke als S-Kurve von der Leiste (t = 0) zur Kante der Lasche (t = 1)
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let mut aussen = Vec::new();
    let mut innen = Vec::new();
    for i in 0..=n {
        let t = i as f32 / n as f32;
        aussen.push(pos2(rect.left() - auslauf + auslauf * t, y_fuss));
        innen.push(pos2(rect.left() - auslauf + auslauf * t, y_fuss + (y_kopf - y_fuss) * s(t)));
    }
    aussen.push(pos2(rect.right(), y_fuss));
    innen.push(pos2(rect.right(), y_kopf));
    for i in 1..=n {
        let t = i as f32 / n as f32;
        aussen.push(pos2(rect.right() + auslauf * t, y_fuss));
        innen.push(pos2(rect.right() + auslauf * t, y_fuss + (y_kopf - y_fuss) * s(1.0 - t)));
    }
    flaeche_zwischen(p, &aussen, &innen, |_| pal.lasche, |_| pal.lasche);
    p.add(Shape::line(innen, Stroke::new(1.0, pal.lasche_rand)));
}

/// Farbiger Strich über einem Eintrag der Fußleiste (zeigt einen Zustand: umgangen, eingefroren).
pub fn strich_ueber(p: &Painter, x0: f32, x1: f32, y: f32, farbe: Color32) {
    p.rect_filled(Rect::from_min_max(pos2(x0, y), pos2(x1, y + 2.0)), 1.0, farbe);
}

// ---------------------------------------------------------------------------
// Schwebendes Bedienfeld mit Buckel
// ---------------------------------------------------------------------------

/// Form eines schwebenden Bedienfelds: flaches Rechteck mit runden Ecken, dessen Oberkante
/// sich um `buckel_x` nach oben wölbt (`oben` Punkte) und dessen Unterkante nach unten (`unten`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Buckelfeld {
    /// Fläche ohne Buckel
    pub rect: Rect,
    /// Mitte des Buckels
    pub buckel_x: f32,
    /// halbe Breite, über die der Buckel ausläuft
    pub halb: f32,
    pub oben: f32,
    pub unten: f32,
    pub radius: f32,
}

impl Buckelfeld {
    fn glocke(&self, x: f32) -> f32 {
        let t = ((x - self.buckel_x) / self.halb.max(1.0)).clamp(-1.0, 1.0);
        0.5 + 0.5 * (std::f32::consts::PI * t).cos()
    }

    fn ecke(&self, x: f32) -> f32 {
        let r = self.radius.min(self.rect.height() * 0.5).min(self.rect.width() * 0.5);
        let d = if x < self.rect.left() + r {
            self.rect.left() + r - x
        } else if x > self.rect.right() - r {
            x - (self.rect.right() - r)
        } else {
            return 0.0;
        };
        r - (r * r - d.min(r) * d.min(r)).sqrt()
    }

    /// Oberkante bei `x`.
    pub fn y_oben(&self, x: f32) -> f32 {
        self.rect.top() - self.oben * self.glocke(x) + self.ecke(x)
    }

    /// Unterkante bei `x`.
    pub fn y_unten(&self, x: f32) -> f32 {
        self.rect.bottom() + self.unten * self.glocke(x) - self.ecke(x)
    }

    /// Umschließendes Rechteck samt Buckel (für die Klickfläche).
    pub fn huelle(&self) -> Rect {
        Rect::from_min_max(pos2(self.rect.left(), self.rect.top() - self.oben), pos2(self.rect.right(), self.rect.bottom() + self.unten))
    }

    fn stuetzen(&self) -> Vec<f32> {
        let n = (self.rect.width() / 2.0).ceil().max(8.0) as usize;
        (0..=n).map(|i| self.rect.left() + self.rect.width() * i as f32 / n as f32).collect()
    }
}

/// Schwebendes Bedienfeld zeichnen: weicher Schatten, Fläche mit Verlauf (`pal.tafel`, fast
/// deckend), helle Oberkante, die im Buckel `kante` annimmt (Farbe der Auswahl).
pub fn buckelfeld(p: &Painter, pal: &Palette, f: &Buckelfeld, kante: Color32) {
    schatten(p, f.rect.expand2(vec2(-4.0, 0.0)), f.radius, vec2(0.0, 5.0), 22.0, schwarz(140));
    let xs = f.stuetzen();
    let oben: Vec<Pos2> = xs.iter().map(|x| pos2(*x, f.y_oben(*x))).collect();
    let unten: Vec<Pos2> = xs.iter().map(|x| pos2(*x, f.y_unten(*x))).collect();
    let (fo, fu) = (deck(pal.tafel[0], pal.tafel_deck), deck(pal.tafel[1], pal.tafel_deck));
    // im Buckel schimmert die Farbe der Auswahl durch
    flaeche_zwischen(p, &oben, &unten, |i| misch(fo, kante, 0.10 * f.glocke(xs[i])), |_| fu);
    // Ränder glätten: ein halbes Pixel nach außen durchsichtig
    let px = 1.0 / p.pixels_per_point();
    let aussen_o: Vec<Pos2> = oben.iter().map(|q| pos2(q.x, q.y - px)).collect();
    flaeche_zwischen(p, &aussen_o, &oben, |_| Color32::TRANSPARENT, |_| fo);
    let aussen_u: Vec<Pos2> = unten.iter().map(|q| pos2(q.x, q.y + px)).collect();
    flaeche_zwischen(p, &unten, &aussen_u, |_| fu, |_| Color32::TRANSPARENT);
    linie_farbig(p, &oben, 1.0, |i| {
        let g = f.glocke(xs[i]);
        misch(pal.tafel_kante, kante, (g * 1.25).clamp(0.0, 1.0) * 0.8)
    });
    linie_farbig(p, &unten, 1.0, |_| deck(pal.tafel_kante, 0.55));
}

// ---------------------------------------------------------------------------
// Aufklappfeld über der Fußleiste
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct Klappe {
    fest: bool,
    /// bis zu diesem Zeitpunkt bleibt das Feld nach dem Überfahren offen
    bis: f64,
}

/// Zeit, die ein nur überfahrenes Feld nach dem Verlassen noch offen bleibt
pub const KLAPPE_NACHLAUF_S: f64 = 0.25;

/// Ist das Aufklappfeld `id` per Klick festgehalten?
pub fn klappe_fest(ctx: &egui::Context, id: Id) -> bool {
    ctx.data(|d| d.get_temp::<Klappe>(id)).is_some_and(|k| k.fest)
}

/// Aufklappfeld festhalten oder lösen (Bilder, Tests; in der Oberfläche tut es der Klick).
pub fn klappe_setzen(ctx: &egui::Context, id: Id, fest: bool) {
    ctx.data_mut(|d| d.insert_temp(id, Klappe { fest, bis: 0.0 }));
}

/// Verhalten eines Aufklappfelds: Überfahren des Knopfs öffnet es, solange die Maus über Knopf
/// oder Feld bleibt; ein Klick auf den Knopf hält es fest, ein zweiter löst es. Liefert, ob es
/// in diesem Bild offen ist. `feld`: wo es liegt, wenn es offen ist.
pub fn aufklappen(ui: &Ui, id: Id, knopf: &Response, feld: Rect) -> bool {
    let ctx = ui.ctx();
    let mut k: Klappe = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    let jetzt = ctx.input(|i| i.time);
    if knopf.clicked() {
        k.fest = !k.fest;
        if !k.fest {
            k.bis = 0.0;
        }
    }
    let war_offen = k.fest || jetzt < k.bis;
    let maus = ctx.input(|i| i.pointer.hover_pos());
    let im_feld = war_offen && maus.is_some_and(|m| feld.expand(6.0).contains(m));
    // ein offenes Menü aus dem Feld heraus hält es offen
    let menue = war_offen && egui::Popup::is_any_open(ctx);
    if (knopf.hovered() && !knopf.clicked()) || im_feld || menue {
        k.bis = jetzt + KLAPPE_NACHLAUF_S;
    }
    let offen = k.fest || jetzt < k.bis;
    if offen && !k.fest {
        // damit es sich nach dem Verlassen schließt, auch wenn sonst nichts neu zeichnet
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(KLAPPE_NACHLAUF_S + 0.02));
    }
    ctx.data_mut(|d| d.insert_temp(id, k));
    offen
}

/// Fläche eines Aufklappfelds zeichnen und Klicks abfangen: oben rund (`radius`), weicher
/// Schatten, unten bündig mit der Fußleiste.
pub fn aufklappfeld(ui: &mut Ui, pal: &Palette, id: Id, rect: Rect, radius: f32) {
    // auch Ziehen abfangen: egui reicht es sonst an eine ziehbare Fläche darunter durch
    ui.interact(rect, id.with("flaeche"), Sense::click_and_drag());
    let p = ui.painter();
    schatten(p, rect, radius, vec2(0.0, 3.0), 16.0, schwarz(150));
    let r = radius.round().clamp(0.0, 255.0) as u8;
    let ecken = egui::CornerRadius { nw: r, ne: r, sw: 0, se: 0 };
    p.rect_filled(rect, ecken, pal.klappe);
    p.rect_stroke(rect, ecken, Stroke::new(1.0, pal.leiste_kante), egui::StrokeKind::Inside);
}

// ---------------------------------------------------------------------------
// Pegelanzeige, Schild
// ---------------------------------------------------------------------------

/// Senkrechte Pegelanzeige in einem Schacht: gefüllt bis `anteil` (0…1) mit dem Verlauf
/// `pal.meter` über die ganze Höhe, darüber die Spitzenmarke `spitze`. Mit `segment` (Höhe
/// eines Segments, Lücke) in waagerechte Segmente geteilt; nicht leuchtende Segmente in
/// `pal.segment_aus`.
pub fn meter(p: &Painter, pal: &Palette, rect: Rect, anteil: f32, spitze: Option<f32>, segment: Option<(f32, f32)>) {
    p.rect_filled(rect.expand(1.0), 1.0, pal.schacht_kante);
    p.rect_filled(rect, 0.0, pal.schacht);
    let farbe = |t: f32| if t < 0.5 { misch(pal.meter[0], pal.meter[1], t * 2.0) } else { misch(pal.meter[1], pal.meter[2], (t - 0.5) * 2.0) };
    let a = anteil.clamp(0.0, 1.0);
    match segment {
        None => {
            if a > 0.0 {
                let y = rect.bottom() - rect.height() * a;
                let mut mesh = Mesh::default();
                let stufen = 8;
                for i in 0..=stufen {
                    let t = a * i as f32 / stufen as f32;
                    let yy = rect.bottom() - rect.height() * t;
                    mesh.colored_vertex(pos2(rect.left(), yy.max(y)), farbe(t));
                    mesh.colored_vertex(pos2(rect.right(), yy.max(y)), farbe(t));
                }
                for i in 0..stufen as u32 {
                    let k = 2 * i;
                    mesh.add_triangle(k, k + 1, k + 2);
                    mesh.add_triangle(k + 1, k + 3, k + 2);
                }
                p.add(Shape::mesh(mesh));
            }
        }
        Some((hoehe, luecke)) => {
            let schritt = (hoehe + luecke).max(1.0);
            let n = (rect.height() / schritt).floor() as usize;
            for i in 0..n {
                let unten = rect.bottom() - schritt * i as f32;
                let t = (i as f32 + 0.5) / n.max(1) as f32;
                let an = t <= a;
                p.rect_filled(Rect::from_min_max(pos2(rect.left(), unten - hoehe), pos2(rect.right(), unten)), 0.0, if an { farbe(t) } else { pal.segment_aus });
            }
        }
    }
    if let Some(s) = spitze
        && s > 0.0
    {
        let y = (rect.bottom() - rect.height() * s.clamp(0.0, 1.0)).max(rect.top());
        p.rect_filled(Rect::from_min_max(pos2(rect.left(), y), pos2(rect.right(), y + 1.5)), 0.0, pal.meter_spitze);
    }
}

/// Schild mit Spitze nach unten auf `spitze` (Beschriftung einer Stelle in der Anzeige), Text
/// halbfett. Liefert die Fläche des Schilds.
pub fn schild(p: &Painter, pal: &Palette, spitze: Pos2, text: &str, betont: bool) -> Rect {
    let font = theme::schrift_semibold(theme::FS_NEBEN);
    let g = p.layout_no_wrap(text.to_string(), font, pal.schild_text);
    let rect = Rect::from_center_size(pos2(spitze.x, spitze.y - 21.0), vec2(g.size().x + 14.0, 19.0));
    let (o, u) = if betont { (heller(pal.schild[0], 26), heller(pal.schild[1], 26)) } else { (pal.schild[0], pal.schild[1]) };
    schatten(p, rect, 4.0, vec2(0.0, 2.0), 6.0, schwarz(110));
    p.add(Shape::convex_polygon(vec![pos2(spitze.x - 5.0, rect.bottom() - 0.5), pos2(spitze.x + 5.0, rect.bottom() - 0.5), pos2(spitze.x, rect.bottom() + 5.0)], u, Stroke::NONE));
    super::rack::flaeche_senkrecht(p, rect, 4.0, o, u);
    p.galley(pos2((rect.center().x - g.size().x * 0.5).round(), rect.center().y - g.size().y * 0.5), g, pal.schild_text);
    p.circle_filled(spitze + vec2(0.0, 9.0), 3.5, u);
    p.circle_stroke(spitze + vec2(0.0, 9.0), 3.5, Stroke::new(1.0, schwarz(120)));
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn farben_rechnen() {
        assert_eq!(hex(0x102030), Color32::from_rgb(0x10, 0x20, 0x30));
        assert_eq!(misch(hex(0x000000), hex(0xffffff), 0.5), Color32::from_rgb(128, 128, 128));
        assert_eq!(heller(hex(0x10f0ff), 0x20), Color32::from_rgb(0x30, 0xff, 0xff));
        assert_eq!(heller(hex(0x101010), -0x20), Color32::from_rgb(0, 0, 0));
        assert_eq!(regler_winkel(0.0), -135.0);
        assert_eq!(regler_winkel(0.5), 0.0);
        assert_eq!(regler_winkel(1.0), 135.0);
    }

    #[test]
    fn knauf_liegt_beim_wert() {
        let bahn = Rect::from_min_size(pos2(100.0, 50.0), vec2(150.0, 8.0));
        assert_eq!(knauf_x(bahn, 0.0), 100.0);
        assert_eq!(knauf_x(bahn, 0.5), 175.0);
        assert_eq!(knauf_x(bahn, 1.0), 250.0);
        // außerhalb des Bereichs bleibt er an den Enden der Bahn
        assert_eq!(knauf_x(bahn, 1.7), 250.0);
        assert_eq!(knauf_x(bahn, -0.2), 100.0);
    }

    #[test]
    fn schieber_nimmt_seine_farbe_aus_der_palette() {
        // Kanal-EQ: unverändert der am Vorbild gemessene Ton
        assert_eq!(schieber_bahn(&Palette::EQ), hex(0x463e49));
        // eine andere Palette gibt eine andere Bahn
        let grau = Palette { schaltfeld_aus: hex(0x5e5e5e), ..Palette::EQ };
        assert_eq!(schieber_bahn(&grau), hex(0x3e3e3e));
    }

    #[test]
    fn buckel_form() {
        let f = Buckelfeld { rect: Rect::from_min_size(pos2(100.0, 500.0), vec2(441.0, 91.0)), buckel_x: 321.0, halb: 220.0, oben: 25.0, unten: 7.0, radius: 12.0 };
        // Mitte des Buckels: ganz oben; weit weg: flach
        assert!((f.y_oben(321.0) - 475.0).abs() < 1e-3);
        assert!((f.y_unten(321.0) - 598.0).abs() < 1e-3);
        assert!((f.y_oben(120.0) - 500.0).abs() < 0.6);
        // an der Ecke läuft die Kante um den Radius herunter
        assert!((f.y_oben(100.0) - 512.0).abs() < 0.2);
        assert!((f.y_unten(541.0) - 579.0).abs() < 0.2);
        assert_eq!(f.huelle(), Rect::from_min_max(pos2(100.0, 475.0), pos2(541.0, 598.0)));
        // stetig: zwischen den Ecken keine Sprünge von Stützstelle zu Stützstelle
        let xs: Vec<f32> = f.stuetzen().into_iter().filter(|x| *x > 112.0 && *x < 529.0).collect();
        assert!(xs.len() > 100 && xs.windows(2).all(|w| (f.y_oben(w[0]) - f.y_oben(w[1])).abs() < 1.0));
    }
}
