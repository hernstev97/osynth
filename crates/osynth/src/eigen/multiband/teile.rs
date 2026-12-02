//! Bausteine im Aussehen des Vorbilds, die es in [`crate::eigen::vorbild`] noch nicht gibt.
//! Sie wissen nichts über die Multiband-Dynamik und nehmen ihre Farben aus der [`Palette`];
//! der Limiter (Vorbild Pro-L 2) hat dieselben Formen und kann sie von hier nehmen, oder sie
//! wandern nach `vorbild.rs`, sobald dort niemand mehr parallel arbeitet.
//!
//! | Baustein | Aufruf |
//! |---|---|
//! | Senkrechter Verlauf mit beliebig vielen Stufen | [`verlauf_stufen`] |
//! | Zweiteiliger Schalter mit Leuchtstreifen an der Außenkante | [`zweiteiler`] |
//! | Schieber ohne Griff, eckig (die gefüllte Länge ist der Wert) | [`schieber_flach`] |
//! | Grauer plastischer Regler mit Tropfenkeil (Kappe von oben beleuchtet) | [`regler_grau`] (zeichnen: [`regler_grau_zeichnen`]) |
//! | Bogen mit Farbverlauf (Pegelring um einen Regler) | [`pegelring`] |
//! | Ring um einen kleinen Regler mit eigenem Keil | [`ring_mit_keil`] |
//! | Knopf, der beim Halten nur vorübergehend schaltet | [`halteknopf`] |
//! | Kleiner quadratischer Knopf mit Buchstabe oder Linienzug | [`streifenknopf`] |
//! | Schild mit mehreren Zeilen an einem Punkt | [`schild_zeilen`] |
use crate::eigen::rack;
use crate::eigen::vorbild::{self, Palette, deck, heller, misch};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, pos2, vec2};

fn polar(c: Pos2, r: f32, grad: f32) -> Pos2 {
    let a = (grad - 90.0).to_radians();
    pos2(c.x + r * a.cos(), c.y + r * a.sin())
}

fn fein(ui: &Ui) -> bool {
    ui.input(|i| i.modifiers.shift)
}

/// Rechteck mit senkrechtem Verlauf über beliebig viele Stufen `(Anteil der Höhe 0…1, Farbe)`,
/// aufsteigend.
pub fn verlauf_stufen(p: &Painter, rect: Rect, stufen: &[(f32, Color32)]) {
    if stufen.len() < 2 {
        return;
    }
    let mut mesh = Mesh::default();
    for (t, f) in stufen {
        let y = rect.top() + rect.height() * t.clamp(0.0, 1.0);
        mesh.colored_vertex(pos2(rect.left(), y), *f);
        mesh.colored_vertex(pos2(rect.right(), y), *f);
    }
    for i in 0..stufen.len() as u32 - 1 {
        let k = 2 * i;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    p.add(Shape::mesh(mesh));
}

/// Zweiteiliger Schalter (Vorbild: COMPRESS/EXPAND, Band/Free, In/Ext): eine Fläche mit Verlauf,
/// in der Mitte eine feine Fuge, die gewählte Hälfte mit hellerem Text und einem Leuchtstreifen
/// an ihrer Außenkante. Die Hälften teilen sich die Breite nach ihrem Text. `namen`: Beschriftung
/// für Bedienhilfen und Tests. Liefert die neue Wahl, wenn die andere Hälfte geklickt wurde.
#[allow(clippy::too_many_arguments)]
pub fn zweiteiler(ui: &mut Ui, pal: &Palette, id: Id, rect: Rect, texte: [&str; 2], namen: [&str; 2], gewaehlt: usize, schrift: egui::FontId, sperrung: f32) -> (Response, Option<usize>) {
    let p = ui.painter().clone();
    let breite = |t: &str| {
        let mut job = egui::text::LayoutJob::default();
        job.append(t, 0.0, egui::TextFormat { font_id: schrift.clone(), color: Color32::PLACEHOLDER, extra_letter_spacing: sperrung, ..Default::default() });
        p.layout_job(job).size().x
    };
    let (b0, b1) = (breite(texte[0]), breite(texte[1]));
    // Streifen außen je 5 Punkte, der Rest nach Textbreite
    let innen = rect.width() - 10.0;
    let teil = (5.0 + innen * (b0 + 8.0) / (b0 + b1 + 16.0)).clamp(rect.width() * 0.3, rect.width() * 0.7);
    let xm = (rect.left() + teil).round();
    let haelften = [Rect::from_min_max(rect.min, pos2(xm, rect.bottom())), Rect::from_min_max(pos2(xm, rect.top()), rect.max)];
    let mut wahl = None;
    let mut antwort: Option<Response> = None;
    // Fuge und Schatten
    vorbild::schatten(&p, rect, 4.0, vec2(0.0, 1.0), 3.0, Color32::from_black_alpha(110));
    p.rect_filled(rect.expand(1.0), 5.0, pal.bahn_rand);
    for (i, h) in haelften.iter().enumerate() {
        let resp = ui.interact(*h, id.with(i), Sense::click());
        let an = gewaehlt == i;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, namen[i]));
        let auf = if resp.hovered() { 12 } else { 0 };
        let (o, u) = (heller(pal.schalter[0], auf), heller(pal.schalter[1], auf));
        let r = 4u8;
        let ecken = if i == 0 { egui::CornerRadius { nw: r, sw: r, ne: 0, se: 0 } } else { egui::CornerRadius { nw: 0, sw: 0, ne: r, se: r } };
        // Verlauf in drei Lagen (egui kennt keinen Verlauf mit runden Ecken): Grund, dann die helle obere Hälfte
        p.rect_filled(*h, ecken, u);
        verlauf_stufen(&p, Rect::from_min_max(pos2(h.left() + if i == 0 { 2.0 } else { 0.0 }, h.top() + 1.0), pos2(h.right() - if i == 1 { 2.0 } else { 0.0 }, h.bottom() - 1.0)), &[(0.0, o), (1.0, u)]);
        p.line_segment([pos2(h.left() + 3.0, h.top() + 0.5), pos2(h.right() - 3.0, h.top() + 0.5)], Stroke::new(1.0, heller(o, 14)));
        let streifen = if i == 0 { Rect::from_min_max(pos2(h.left() + 1.5, h.top() + 2.5), pos2(h.left() + 4.5, h.bottom() - 2.5)) } else { Rect::from_min_max(pos2(h.right() - 4.5, h.top() + 2.5), pos2(h.right() - 1.5, h.bottom() - 2.5)) };
        if an {
            // Schein in der Form des Streifens (ein runder Schein zeichnet bei krummer Skalierung ein Kreuz)
            vorbild::schatten(&p, streifen.expand(1.0), 2.0, egui::Vec2::ZERO, 6.0, deck(pal.akzent, 0.32));
            p.rect_filled(streifen, 1.5, pal.akzent);
        }
        let farbe = if an { pal.text_hell } else if resp.hovered() { pal.text } else { pal.text_matt };
        let mitte = pos2(h.center().x + if i == 0 { 2.0 } else { -2.0 }, h.center().y);
        crate::malen::text_gesperrt(&p, mitte, Align2::CENTER_CENTER, texte[i], schrift.clone(), farbe, sperrung);
        if resp.clicked() && !an {
            wahl = Some(i);
        }
        antwort = Some(match antwort {
            Some(a) => a.union(resp),
            None => resp,
        });
    }
    p.line_segment([pos2(xm, rect.top() + 2.0), pos2(xm, rect.bottom() - 2.0)], Stroke::new(1.0, pal.bahn_rand));
    (antwort.expect("zwei Hälften"), wahl)
}

/// Waagerechter Schieber ohne Griff (Vorbild: RATIO, KNEE, LOOKAHEAD, STEREO LINK): eckige Bahn
/// mit runden Ecken, der gefüllte Teil ist der Wert (0…1). Ziehen (Umschalt = fein), Mausrad,
/// Strg-Klick = `standard`. Liefert Antwort und neuen Wert.
#[allow(clippy::too_many_arguments)]
pub fn schieber_flach(ui: &mut Ui, pal: &Palette, id: Id, rect: Rect, name: &str, info_wert: f64, wert: f64, standard: f64) -> (Response, f64) {
    let mut resp = ui.interact(rect.expand2(vec2(1.0, 3.0)), id, Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::slider(true, info_wert, name));
    let mut neu = wert;
    if resp.dragged() {
        let rid = id.with("roh");
        let mut roh: f64 = if resp.drag_started() { wert } else { ui.ctx().data(|d| d.get_temp(rid)).unwrap_or(wert) };
        let teiler = rect.width().max(1.0) as f64 * if fein(ui) { 10.0 } else { 1.0 };
        // im ersten Bild zählt der ganze Weg seit dem Drücken (egui erkennt das Ziehen erst nach ein paar Punkten)
        let delta = if resp.drag_started() { resp.total_drag_delta().unwrap_or_else(|| resp.drag_delta()) } else { resp.drag_delta() };
        roh = (roh + delta.x as f64 / teiler).clamp(0.0, 1.0);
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
    let p = ui.painter();
    let aktiv = resp.hovered() || resp.dragged();
    vorbild::schatten(p, rect, 4.0, vec2(0.0, 1.0), 3.0, Color32::from_black_alpha(110));
    p.rect_filled(rect.expand(1.0), 5.0, pal.bahn_rand);
    p.rect_filled(rect, 4.0, pal.bahn);
    let voll = Rect::from_min_max(rect.min, pos2(rect.left() + (rect.width() * neu as f32).max(5.0), rect.bottom()));
    let auf = if aktiv { 14 } else { 0 };
    let (o, u) = (heller(pal.schalter[0], auf - 6), heller(pal.schalter[1], auf + 6));
    rack::flaeche_senkrecht(p, voll, 4.0, o, u);
    p.line_segment([pos2(voll.left() + 3.0, voll.top() + 0.5), pos2(voll.right() - 3.0, voll.top() + 0.5)], Stroke::new(1.0, heller(o, 14)));
    // feine Kante am Ende des gefüllten Teils
    p.line_segment([pos2(voll.right() - 0.5, voll.top() + 1.5), pos2(voll.right() - 0.5, voll.bottom() - 1.5)], Stroke::new(1.0, deck(pal.bahn_rand, 0.5)));
    (resp, neu)
}

/// Grauen plastischen Regler zeichnen (Vorbild Pro-MB): Kappe mit senkrechtem Verlauf (oben
/// hell), dunkle Fuge, heller Keil in Tropfenform am Kappenrand mit dunklem Strich. Mit
/// `ring_d` > Kappe ein dunkler Ring von 7:30 bis 4:30 Uhr mit kurzen Teilstrichen und einer
/// Nullmarke oben. Anders als [`vorbild::regler_plastisch_zeichnen`] (Licht von links oben,
/// Keil als Kreisausschnitt bis zur Mitte) ist das die Form des Vorbilds.
pub fn regler_grau_zeichnen(p: &Painter, pal: &Palette, b: &vorbild::ReglerBild, ring_d: f32, wert: f32) {
    let r = b.d * 0.5;
    if ring_d > b.d {
        ring_grau(p, pal, b.mitte, b.d, ring_d, b.betont);
    }
    vorbild::schatten(p, Rect::from_center_size(b.mitte, egui::Vec2::splat(b.d)), r, vec2(0.0, 3.0), 9.0, Color32::from_black_alpha(130));
    p.circle_filled(b.mitte, r + 1.0, pal.bahn_rand);
    let auf = if b.betont { 12 } else { 0 };
    let (hell, dunkel) = (heller(pal.kuppe[0], auf), heller(pal.kuppe[1], auf));
    rack::verlauf_kreis(p, b.mitte, r, 3, |q| {
        // von oben hell nach unten dunkel, am Rand eine Spur dunkler (Wölbung)
        let t = ((q.y + 1.0) * 0.5).clamp(0.0, 1.0);
        let rand = (q.length() - 0.72).max(0.0) / 0.28;
        heller(misch(hell, dunkel, t), -(rand * rand * 16.0) as i16)
    });
    p.circle_stroke(b.mitte, r - 0.5, Stroke::new(1.0, deck(Color32::WHITE, 0.10)));
    // Tropfen: runde Hülle um drei Kreise (eine kleine Spitze zur Mitte, zwei Ecken am Kappenrand)
    // und den Bogen des Kappenrands dazwischen
    let av = vorbild::regler_winkel(wert);
    let aussen = r - 1.5;
    let spitze = polar(b.mitte, r * 0.1, av);
    let (rs, re) = (0.05 * r, 0.27 * r);
    let mut wolke = Vec::with_capacity(64);
    let kreis = |wolke: &mut Vec<Pos2>, c: Pos2, radius: f32| {
        for i in 0..16 {
            wolke.push(polar(c, radius, 22.5 * i as f32));
        }
    };
    kreis(&mut wolke, polar(b.mitte, r * 0.1 + rs, av), rs);
    for seite in [-1.0f32, 1.0] {
        kreis(&mut wolke, polar(b.mitte, aussen - re, av + seite * 11.0), re);
    }
    for i in 0..=12 {
        wolke.push(polar(b.mitte, aussen, av - 11.0 + 22.0 * i as f32 / 12.0));
    }
    let umriss = huelle(wolke);
    let keil = if b.gedimmt { misch(pal.keil, pal.kuppe[1], 0.45) } else { pal.keil };
    let lang = (polar(b.mitte, aussen, av) - spitze).length().max(1.0);
    p.add(Shape::convex_polygon(umriss.iter().map(|q| *q + vec2(0.0, 1.0)).collect(), Color32::from_black_alpha(70), Stroke::NONE));
    rack::verlauf_flaeche(p, &umriss, 1, |q| misch(heller(keil, -14), keil, ((q - spitze).length() / lang).clamp(0.0, 1.0)));
    p.line_segment([polar(b.mitte, r * 0.48, av), polar(b.mitte, r * 0.78, av)], Stroke::new(1.3, pal.keil_strich));
}

/// Konvexe Hülle einer Punktwolke (Andrew, monotone Kette), gegen den Uhrzeigersinn im
/// Bildschirm-Koordinatensystem; für runde Formen aus mehreren Kreisen.
pub fn huelle(mut punkte: Vec<Pos2>) -> Vec<Pos2> {
    punkte.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    punkte.dedup();
    if punkte.len() < 3 {
        return punkte;
    }
    let kreuz = |o: Pos2, a: Pos2, b: Pos2| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut h: Vec<Pos2> = Vec::with_capacity(punkte.len() + 1);
    for durchgang in 0..2 {
        let start = h.len();
        let folge: Box<dyn Iterator<Item = &Pos2>> = if durchgang == 0 { Box::new(punkte.iter()) } else { Box::new(punkte.iter().rev()) };
        for q in folge {
            while h.len() >= start + 2 && kreuz(h[h.len() - 2], h[h.len() - 1], *q) <= 0.0 {
                h.pop();
            }
            h.push(*q);
        }
        h.pop();
    }
    h
}

/// Nur der dunkle Ring eines grauen Reglers mit Teilstrichen und Nullmarke (für den Doppelregler).
pub fn ring_grau(p: &Painter, pal: &Palette, mitte: Pos2, innen_d: f32, ring_d: f32, betont: bool) {
    let (r, rr) = (innen_d * 0.5, ring_d * 0.5);
    let breite = (rr - r - 1.0).max(2.0);
    widgets::bogen(p, mitte, rr - breite * 0.5, -135.0, 135.0, breite, if betont { heller(pal.ring, 12) } else { pal.ring });
    for k in 0..=4 {
        let grad = -135.0 + 67.5 * k as f32;
        p.line_segment([polar(mitte, rr - 2.5, grad), polar(mitte, rr + 0.5, grad)], Stroke::new(1.0, pal.ring_strich));
    }
    p.line_segment([polar(mitte, rr + 1.5, 0.0), polar(mitte, rr + 5.0, 0.0)], Stroke::new(1.0, pal.ring_strich));
}

/// Grauer plastischer Regler: bedienen ([`vorbild::regler_bedienen`]) und zeichnen. Wie beim
/// Vorbild lässt er sich auch am Keil im Kreis führen: Wer außerhalb der inneren Hälfte der
/// Kappe greift, dreht den Regler auf den Winkel zur Maus.
#[allow(clippy::too_many_arguments)]
pub fn regler_grau(ui: &mut Ui, pal: &Palette, id: Id, bild: &vorbild::ReglerBild, ring_d: f32, name: &str, info_wert: f64, wert: f64, standard: f64) -> (Response, f64) {
    let flaeche = Rect::from_center_size(bild.mitte, egui::Vec2::splat(bild.d.max(ring_d) + 4.0));
    let (mut resp, mut neu) = vorbild::regler_bedienen(ui, id, flaeche, name, info_wert, wert, standard);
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
    regler_grau_zeichnen(ui.painter(), pal, &b, ring_d, neu as f32);
    (resp, neu)
}

/// Bogen mit Farbverlauf um `mitte` (Radius der Bogenmitte `r`): von der Stellung `von` bis `bis`
/// (0…1 auf dem Reglerweg). `farbe` bekommt die Stellung.
pub fn pegelring(p: &Painter, mitte: Pos2, r: f32, breite: f32, von: f32, bis: f32, farbe: impl Fn(f32) -> Color32) {
    let (a, b) = (von.clamp(0.0, 1.0), bis.clamp(0.0, 1.0));
    if b - a < 0.004 {
        return;
    }
    let n = (((b - a) * 270.0 / 3.0).ceil() as usize).max(2);
    let stelle = |i: usize| a + (b - a) * i as f32 / n as f32;
    let linie: Vec<Pos2> = (0..=n).map(|i| polar(mitte, r, vorbild::regler_winkel(stelle(i)))).collect();
    vorbild::linie_farbig(p, &linie, breite, |i| farbe(stelle(i)));
}

/// Ring um einen kleinen Regler (Vorbild: Mitte/Seite-Ring am OUTPUT-Regler): Bahn von 7:30 bis
/// 4:30 Uhr mit Teilstrichen, darauf ein eigener heller Keil bei der Stellung `wert` (0…1).
pub fn ring_mit_keil(p: &Painter, pal: &Palette, mitte: Pos2, innen_d: f32, aussen_d: f32, wert: f32, betont: bool) {
    let (ri, ra) = (innen_d * 0.5, aussen_d * 0.5);
    let breite = (ra - ri).max(2.0);
    // voller Kreisring in der Farbe der Kappe, etwas dunkler, mit dunkler Fuge außen und innen
    p.circle_filled(mitte, ra + 1.0, pal.bahn_rand);
    let grund = misch(pal.kuppe[0], pal.kuppe[1], 0.75);
    rack::verlauf_kreis(p, mitte, ra, 1, |q| heller(misch(heller(grund, if betont { 22 } else { 10 }), heller(grund, if betont { 2 } else { -10 }), (q.y + 1.0) * 0.5), 0));
    p.circle_filled(mitte, ri, pal.bahn_rand);
    for grad in [-135.0f32, 135.0] {
        p.line_segment([polar(mitte, ri + 1.0, grad), polar(mitte, ra - 1.0, grad)], Stroke::new(1.0, deck(pal.bahn_rand, 0.6)));
    }
    // Keil: Ausschnitt des Rings von 44°, hell
    let av = vorbild::regler_winkel(wert);
    let n = 8;
    let mut umriss = Vec::with_capacity(2 * n + 2);
    for i in 0..=n {
        umriss.push(polar(mitte, ra - 0.5, av - 22.0 + 44.0 * i as f32 / n as f32));
    }
    for i in (0..=n).rev() {
        umriss.push(polar(mitte, ri + 0.5, av - 15.0 + 30.0 * i as f32 / n as f32));
    }
    rack::verlauf_flaeche(p, &umriss, 1, |q| misch(pal.keil, heller(pal.keil, -22), ((q - mitte).length() - ri) / breite));
    p.line_segment([polar(mitte, ri + 2.0, av), polar(mitte, ra - 2.0, av)], Stroke::new(1.2, pal.keil_strich));
}

/// Was ein [`halteknopf`] in diesem Bild meldet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Halten {
    Nichts,
    /// gerade gedrückt worden
    Gedrueckt,
    /// losgelassen nach kurzem Druck (ein gewöhnlicher Klick)
    Klick,
    /// losgelassen nach langem Halten: Der Zustand von vor dem Drücken gilt wieder
    Ende,
}

/// Haltedauer, ab der ein Knopf nur vorübergehend schaltet (Sekunden)
pub const HALTE_S: f64 = 0.35;

/// Verhalten eines Knopfs, der sofort beim Drücken schaltet und beim Loslassen nach langem
/// Halten zurückschaltet (Vorbild: S und M im Bandstreifen, Bypass und Audition im Bedienfeld).
/// Der Aufrufer schaltet bei [`Halten::Gedrueckt`] um und bei [`Halten::Ende`] zurück.
pub fn halteknopf(ui: &Ui, resp: &Response) -> Halten {
    let id = resp.id.with("halten");
    let jetzt = ui.input(|i| i.time);
    let seit: Option<f64> = ui.ctx().data(|d| d.get_temp(id));
    let unten = resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down());
    match (seit, unten) {
        (None, true) => {
            ui.ctx().data_mut(|d| d.insert_temp(id, jetzt));
            Halten::Gedrueckt
        }
        (Some(t), false) => {
            ui.ctx().data_mut(|d| d.remove::<f64>(id));
            if jetzt - t > HALTE_S { Halten::Ende } else { Halten::Klick }
        }
        _ => Halten::Nichts,
    }
}

/// Was in einem [`streifenknopf`] steht.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Inhalt<'a> {
    Text(&'a str),
    /// Linienzug im Einheitsquadrat ([`vorbild::linienzug`])
    Zug(&'a [(f32, f32)]),
    Symbol(vorbild::Symbol),
}

/// Kleiner quadratischer Knopf im Display (Vorbild: S, M, Flanke, Teilen, Lösen, `+`): Fläche
/// in `grund` mit runden Ecken und feiner heller Kante, Zeichen in `zeichen`. Nur zeichnen; die
/// Klickfläche legt der Aufrufer an.
pub fn streifenknopf(p: &Painter, rect: Rect, grund: Color32, zeichen: Color32, inhalt: Inhalt, betont: bool) {
    let g = if betont { heller(grund, 22) } else { grund };
    vorbild::schatten(p, rect, 3.0, vec2(0.0, 1.0), 4.0, Color32::from_black_alpha(90));
    p.rect_filled(rect, 3.0, g);
    p.rect_stroke(rect, 3.0, Stroke::new(1.0, deck(Color32::WHITE, 0.14)), egui::StrokeKind::Inside);
    let z = if betont { heller(zeichen, 30) } else { zeichen };
    match inhalt {
        Inhalt::Text(t) => {
            p.text(rect.center(), Align2::CENTER_CENTER, t, theme::schrift_bold(theme::FS_MIKRO), z);
        }
        Inhalt::Zug(zug) => vorbild::linienzug(p, rect.center(), rect.width() * 0.62, zug, 1.3, z),
        Inhalt::Symbol(s) => vorbild::symbol(p, s, rect.center(), rect.width() * 0.5, z),
    }
}

/// Helles Schild mit mehreren Zeilen (erste halbfett) mittig unter `anker` (Vorbild: Schild am
/// gezogenen Punkt mit Bandname, Pegel und Mittenfrequenz). Liefert die Fläche.
pub fn schild_zeilen(p: &Painter, pal: &Palette, anker: Pos2, zeilen: &[&str], grenzen: Rect) -> Rect {
    let fett = theme::schrift_semibold(theme::FS_KLEIN);
    let normal = theme::schrift(theme::FS_KLEIN);
    let galleys: Vec<_> = zeilen.iter().enumerate().map(|(i, z)| p.layout_no_wrap(z.to_string(), if i == 0 { fett.clone() } else { normal.clone() }, pal.schild_text)).collect();
    let b = galleys.iter().map(|g| g.size().x).fold(0.0f32, f32::max) + 16.0;
    let h = 12.0 * galleys.len() as f32 + 8.0;
    let x = (anker.x - b * 0.5).clamp(grenzen.left() + 2.0, (grenzen.right() - b - 2.0).max(grenzen.left() + 2.0));
    let y = if anker.y + h + 2.0 > grenzen.bottom() { anker.y - h - 28.0 } else { anker.y };
    let rect = Rect::from_min_size(pos2(x.round(), y.round()), vec2(b, h));
    vorbild::schatten(p, rect, 4.0, vec2(0.0, 2.0), 6.0, Color32::from_black_alpha(120));
    rack::flaeche_senkrecht(p, rect, 4.0, pal.schild[0], pal.schild[1]);
    p.rect_stroke(rect, 4.0, Stroke::new(1.0, Color32::from_black_alpha(160)), egui::StrokeKind::Outside);
    for (i, g) in galleys.into_iter().enumerate() {
        let gx = rect.center().x - g.size().x * 0.5;
        p.galley(pos2(gx.round(), rect.top() + 4.0 + 12.0 * i as f32), g, pal.schild_text);
    }
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn huelle_ist_konvex() {
        // Quadrat mit Punkten im Inneren und auf den Kanten: Es bleiben die vier Ecken
        let mut wolke = vec![pos2(0.0, 0.0), pos2(4.0, 0.0), pos2(4.0, 4.0), pos2(0.0, 4.0), pos2(2.0, 2.0), pos2(2.0, 0.0), pos2(1.0, 3.0)];
        wolke.push(pos2(4.0, 4.0));
        let h = huelle(wolke);
        assert_eq!(h.len(), 4);
        for e in [pos2(0.0, 0.0), pos2(4.0, 0.0), pos2(4.0, 4.0), pos2(0.0, 4.0)] {
            assert!(h.contains(&e));
        }
    }

    #[test]
    fn polar_ab_zwoelf_uhr() {
        let c = pos2(10.0, 10.0);
        assert!((polar(c, 5.0, 0.0) - pos2(10.0, 5.0)).length() < 1e-4);
        assert!((polar(c, 5.0, 90.0) - pos2(15.0, 10.0)).length() < 1e-4);
    }
}
