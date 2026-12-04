//! Laufende Pegelanzeige des Limiters im Aussehen des Vorbilds (`aussehen-limiter.md`,
//! Abschnitt 5), der Verstärkungsregler links darin und die Knopfgruppe unten rechts.
//!
//! **Schichten von hinten nach vorn:** Hintergrund mit Verlauf, Rasterlinie je Skalenzahl,
//! Ausgangspegel (dunkelblau), Eingangspegel vor der Verstärkung (hell), Pegelminderung (rot,
//! hängt von der 0-dB-Linie), 0-dB-Linie, Lautheitslinie, Spitzenschilder, dB-Zahlen.
//!
//! **Lage eines Punkts:** `x = x_rechts − (n_rechts − n) · Punkte je Verlaufspunkt`. In den
//! laufenden Anzeigearten ist `n_rechts` der geglättete Kopf des Speichers; das fertige Bild
//! wird also nur verschoben, und sein rechter Rand wird vom Beschnitt freigegeben. Die Spalten
//! selbst sind an der Zeit ausgerichtet ([`super::verlauf`]) und mindestens ein Gerätepixel breit.
use super::verlauf::{self, ALLES_SPALTEN, PUNKTE_JE_S, Punkt, Speicher, Zacke};
use super::{Anzeigeart, LANGSAM_ANTEIL, Massstab, PAL, Plan, RUECKSPRUNG_AUF, RUECKSPRUNG_S, SCHILD_ABSTAND, Zieh, Zustand, aendern, farbe, gezeigt, hundertstel, lesen, mit_vorzeichen, zehntel, zeit_index};
use crate::eigen::multiband::teile;
use crate::eigen::vorbild::{self, deck, heller, hex, misch};
use crate::eigen::{Umfeld, bedien, rack};
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, epaint::PathStroke, pos2, vec2};
use osynth_modell::{LimiterEinstellung, limiter_param as lp};

/// Höhe des Griffs am Verstärkungsregler
const GRIFF_H: f32 = 20.0;
/// So viele Punkte unter dem unteren Rand der Skala füllt ein Pegel, der bis zu 6 dB unter
/// ihrem Boden liegt (der Verlauf reicht neben der Fußleiste bis an den Fensterrand).
const TIEFER_DB: f32 = 6.0;

/// Farbe aus einem senkrechten Verlauf: `stufen` = (Anteil 0…1, Farbe), aufsteigend.
fn verlauf_farbe(stufen: &[(f32, Color32)], t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    for w in stufen.windows(2) {
        if t <= w[1].0 {
            return misch(w[0].1, w[1].1, (t - w[0].0) / (w[1].0 - w[0].0).max(1.0e-6));
        }
    }
    stufen.last().map(|s| s.1).unwrap_or(Color32::TRANSPARENT)
}

/// Fläche unter einer Kurve (`kurve`: x und y der Oberkante) zwischen `y0` und `y1`, Farbe je
/// Höhe aus `farbe`. Innerhalb des Bands ist die Farbe linear in y, also zwischen den
/// Stützstellen genau.
fn band(p: &Painter, kurve: &[Pos2], y0: f32, y1: f32, farbe: &dyn Fn(f32) -> Color32) {
    if kurve.len() < 2 || y1 <= y0 {
        return;
    }
    let unten = farbe(y1);
    let mut mesh = Mesh::default();
    mesh.reserve_vertices(2 * kurve.len());
    mesh.reserve_triangles(2 * (kurve.len() - 1));
    for q in kurve {
        let a = q.y.clamp(y0, y1);
        mesh.colored_vertex(pos2(q.x, a), farbe(a));
        mesh.colored_vertex(pos2(q.x, y1), unten);
    }
    for i in 0..kurve.len() - 1 {
        // Stücke ohne Fläche auslassen (Stille)
        if kurve[i].y >= y1 && kurve[i + 1].y >= y1 {
            continue;
        }
        let k = 2 * i as u32;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    if !mesh.indices.is_empty() {
        p.add(Shape::mesh(mesh));
    }
}

/// Abbildung der Punkte des Verlaufs auf die Fläche.
#[derive(Clone, Copy, Debug)]
struct Lage {
    /// Nummer des Punkts am rechten Rand (mit Bruchteil)
    n_rechts: f64,
    x_rechts: f32,
    /// Punkte der Anzeige je Punkt des Verlaufs
    weite: f32,
    /// x des Schreibkopfs: Rechts davon steht noch nichts
    x_kopf: f32,
}

impl Lage {
    fn x(&self, n: f64) -> f32 {
        self.x_rechts - ((self.n_rechts - n) * self.weite as f64) as f32
    }
}

fn sanft(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Lage der laufenden Anzeige in diesem Bild und ob sie sich bewegt. Führt Kopf und Anker.
fn lage_bestimmen(s: &mut Speicher, art: Anzeigeart, v: Rect, jetzt: f64) -> Option<(Lage, bool)> {
    let tempo = super::tempo(art)?;
    let weite = tempo / PUNKTE_JE_S as f32;
    let fenster = (v.width() / weite) as f64;
    let bewegt = s.kopf_bis(jetzt);
    if art != Anzeigeart::LangsamBisVoll {
        let lage = Lage { n_rechts: s.kopf, x_rechts: v.right(), weite, x_kopf: v.right() };
        // nur weiterzeichnen, solange im Fenster etwas zu sehen ist
        return Some((lage, bewegt && s.inhalt_ab(s.kopf - fenster - 8.0)));
    }
    // Langsam bis voll: Der Anker (Punkt am rechten Rand) läuft langsamer als der Kopf
    let vorn = (1.0 - RUECKSPRUNG_AUF) * fenster;
    let verloren = s.anker <= 0.0 || s.anker > s.kopf + fenster || (s.ruecksprung.is_none() && s.anker < s.kopf - 50.0);
    if verloren {
        // Beginn, Pause oder Sprung des Kopfs: neu aufsetzen
        s.anker = s.kopf + vorn;
        s.ruecksprung = None;
        s.anker_kopf = s.kopf;
    }
    let schritt = (s.kopf - s.anker_kopf).max(0.0);
    s.anker_kopf = s.kopf;
    let mut laeuft = bewegt;
    match s.ruecksprung {
        Some((von, nach, seit)) => {
            let t = ((jetzt - seit) as f32 / RUECKSPRUNG_S).clamp(0.0, 1.0);
            // das Ziel läuft mit dem Kopf weiter
            let nach = nach + schritt;
            s.anker = von + (nach - von) * sanft(t) as f64;
            s.ruecksprung = if t >= 1.0 { None } else { Some((von, nach, seit)) };
            laeuft = true;
        }
        None => {
            s.anker += schritt * LANGSAM_ANTEIL;
            if s.kopf >= s.anker - 0.5 {
                // am rechten Rand angekommen: zurückspringen
                s.ruecksprung = Some((s.anker, s.kopf + vorn, jetzt));
                laeuft = true;
            }
        }
    }
    let lage = Lage { n_rechts: s.anker, x_rechts: v.right(), weite, x_kopf: 0.0 };
    let lage = Lage { x_kopf: lage.x(s.kopf).min(v.right()), ..lage };
    let sichtbar = s.inhalt_ab(s.anker - fenster - 8.0);
    Some((lage, laeuft && sichtbar))
}

/// Die laufende Pegelanzeige zeichnen. Liefert `true`, solange sich in ihr etwas bewegt.
pub(crate) fn zeichnen(ui: &mut Ui, plan: &Plan, l: &LimiterEinstellung, u: &Umfeld, z: &mut Zustand) -> bool {
    let ctx = ui.ctx().clone();
    let ppp = ui.pixels_per_point();
    let v = plan.verlauf;
    let sk = plan.skala;
    let resp = ui.interact(v, Id::unique(("osynth-limiter-verlauf", u.plugin_id)), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Limiter Verlauf"));
    let p = ui.painter().with_clip_rect(plan.gesamt.intersect(ui.clip_rect()));

    // --- Hintergrund über die ganze Fläche unter der Kopfleiste
    let flaeche = Rect::from_min_max(v.min, plan.gesamt.max);
    let flaeche_h = flaeche.height().max(1.0);
    let t = |y: f32| ((y - flaeche.top()) / flaeche_h).clamp(0.0, 1.0);
    teile::verlauf_stufen(&p, flaeche, &[(0.0, PAL.grund[0]), (t(sk.oben), PAL.grund[0]), (t(sk.oben + 63.0), PAL.grund[1]), (t(sk.oben + 102.0), PAL.grund[2]), (1.0, hex(0x151316))]);

    // --- Raster: eine Linie je Skalenzahl
    let marken = sk.marken();
    for (db, _) in marken.iter().skip(1) {
        widgets::linie_h(&p, v.left(), v.right(), sk.y(*db), PAL.raster);
    }

    // --- Wellenform
    let unten = plan.gesamt.bottom();
    let jetzt = ctx.input(|i| i.time);
    let zeit = zeit_index(l.lautheit.zeit);
    let ziel_y = (z.massstab == Massstab::Lautheit).then(|| sk.y(l.lautheit.ziel_lufs() as f32));
    let mut laeuft = false;
    let mut gezeigte_schilder: Vec<(u64, f32)> = Vec::new();
    {
        let mut s = z.speicher.lock();
        let mut kurve: Vec<(f32, Punkt)> = Vec::new();
        let mut zacken: Vec<(f32, Zacke)> = Vec::new();
        let mut x_kopf = v.right();
        match z.anzeigeart {
            Anzeigeart::Aus => {}
            Anzeigeart::Alles => {
                let a = &s.alles;
                let je = v.width() / ALLES_SPALTEN as f32;
                // mehrere Spalten je Gerätepixel: fest gruppieren (das Bild steht, nichts wandert)
                let gruppe = ((1.0 / (je * ppp)).ceil() as usize).max(1);
                let mut alle: Vec<Punkt> = a.spalten.clone();
                alle.extend(a.teil());
                for (i, c) in alle.chunks(gruppe).enumerate() {
                    let mut q = c[0];
                    for r in &c[1..] {
                        q.dazu(r);
                    }
                    kurve.push((v.left() + (i * gruppe) as f32 * je + c.len() as f32 * je * 0.5, q));
                }
                x_kopf = v.left() + a.gefuellt() * v.width();
                let je_punkt = v.width() / (ALLES_SPALTEN as u64 * a.m) as f32;
                for zk in verlauf::schilder(a.zacken.iter().copied(), (SCHILD_ABSTAND / je_punkt) as f64) {
                    zacken.push((v.left() + zk.n as f32 * je_punkt, zk));
                }
                let stand = (a.spalten.len(), a.m);
                laeuft = stand != s.alles_gezeigt;
                s.alles_gezeigt = stand;
            }
            art => {
                if let Some((lage, bewegt)) = lage_bestimmen(&mut *s, art, v, jetzt) {
                    laeuft = bewegt;
                    x_kopf = lage.x_kopf;
                    let m = ((1.0 / (lage.weite * ppp)).ceil() as u64).max(1);
                    let fenster = (v.width() / lage.weite) as f64;
                    let mut spalten = Vec::new();
                    s.spalten((lage.n_rechts - fenster) as i64 - 2 * m as i64, lage.n_rechts.ceil() as i64 + m as i64, m, &mut spalten);
                    kurve.extend(spalten.iter().map(|(k, q)| (lage.x((*k * m) as f64 + m as f64 * 0.5), *q)));
                    let abstand = (SCHILD_ABSTAND / lage.weite) as f64;
                    let von = lage.n_rechts - fenster - abstand;
                    for zk in verlauf::schilder(s.zacken.iter().copied().filter(|zk| zk.n as f64 >= von && (zk.n as f64) <= s.kopf), abstand) {
                        zacken.push((lage.x(zk.n as f64), zk));
                    }
                }
            }
        }
        drop(s);
        if !kurve.is_empty() {
            // rechts vom Schreibkopf steht noch nichts: Der Beschnitt gibt das Bild frei
            let sicht = Rect::from_min_max(pos2(v.left(), v.top()), pos2(x_kopf.min(v.right()), unten));
            let pc = p.with_clip_rect(sicht.intersect(p.clip_rect()));
            schichten(&pc, plan, &kurve, unten, zeit, ziel_y);
        }
        // --- 0-dB-Linie
        p.line_segment([pos2(v.left(), sk.oben), pos2(v.right(), sk.oben)], Stroke::new(1.5, farbe::NULL));
        // --- Spitzenschilder
        let pc = p.with_clip_rect(Rect::from_min_max(v.min, pos2(v.right(), plan.fuss.top())).intersect(p.clip_rect()));
        for (x, zk) in &zacken {
            if *x > v.left() - 40.0 && *x < v.right() + 40.0 {
                schild(&pc, pos2(*x, sk.y(-zk.db)), zk.db);
                gezeigte_schilder.push((zk.n, zk.db));
            }
        }
    }
    super::schilder_merken(&ctx, u.plugin_id, gezeigte_schilder);

    // --- dB-Zahlen rechtsbündig am Rand des Verlaufs (über der Wellenform)
    let schrift = theme::schrift(theme::FS_NEBEN);
    for (db, text) in &marken {
        let y = sk.y(*db);
        if y < plan.fuss.top() - 33.0 {
            p.text(pos2(v.right() - 3.0, y), Align2::RIGHT_CENTER, text, schrift.clone(), PAL.skala);
        }
    }
    laeuft
}

/// Eingang, Ausgang, Pegelminderung und Lautheitslinie aus den Spalten `kurve` (x, Inhalt).
fn schichten(p: &Painter, plan: &Plan, kurve: &[(f32, Punkt)], unten: f32, zeit: usize, ziel_y: Option<f32>) {
    let sk = plan.skala;
    let hoehe = (plan.fuss.top() - sk.oben).max(1.0);
    let t = move |y: f32| (y - sk.oben) / hoehe;
    // Pegel unter dem Boden der Skala laufen neben der Fußleiste bis an den Fensterrand aus
    let y_pegel = |db: f32| -> f32 {
        if db >= sk.boden_db {
            sk.y(db)
        } else {
            (sk.unten + (sk.boden_db - db) / TIEFER_DB * (unten - sk.unten)).min(unten + 1.0)
        }
    };
    let aus: Vec<Pos2> = kurve.iter().map(|(x, q)| pos2(*x, y_pegel(q.aus_db.min(0.0)))).collect();
    let ein: Vec<Pos2> = kurve.iter().map(|(x, q)| pos2(*x, y_pegel(q.ein_db.min(0.0)))).collect();
    let f_aus = move |y: f32| misch(farbe::AUS[0], farbe::AUS[1], t(y));
    let ein_stufen = [(0.0, farbe::EIN[0]), (0.45, farbe::EIN[1]), (1.0, farbe::EIN[2])];
    let f_ein = move |y: f32| verlauf_farbe(&ein_stufen, t(y));
    // Ausgang (hinten)
    band(p, &aus, sk.oben, unten, &f_aus);
    p.add(Shape::line(aus, PathStroke::new_uv(1.0, move |_, q| f_aus(q.y))));
    // Eingang (vorn): zwei Bänder, damit der Verlauf über seine Mitte stimmt
    let y_mitte = sk.oben + 0.45 * hoehe;
    band(p, &ein, sk.oben, y_mitte, &f_ein);
    band(p, &ein, y_mitte, unten, &f_ein);
    p.add(Shape::line(ein, PathStroke::new_uv(1.0, move |_, q| f_ein(q.y))));
    // Pegelminderung: hängt von der 0-dB-Linie
    if kurve.iter().any(|(_, q)| q.minderung_db > 0.01) {
        let spitze: Vec<Pos2> = kurve.iter().map(|(x, q)| pos2(*x, sk.y(-q.minderung_db))).collect();
        let mut mesh = Mesh::default();
        for q in &spitze {
            mesh.colored_vertex(pos2(q.x, sk.oben), deck(farbe::MINDERUNG[1], 0.92));
            mesh.colored_vertex(*q, deck(farbe::MINDERUNG[2], 0.88));
        }
        for i in 0..spitze.len() - 1 {
            if spitze[i].y <= sk.oben + 0.05 && spitze[i + 1].y <= sk.oben + 0.05 {
                continue;
            }
            let k = 2 * i as u32;
            mesh.add_triangle(k, k + 1, k + 2);
            mesh.add_triangle(k + 1, k + 3, k + 2);
        }
        p.add(Shape::mesh(mesh));
        p.add(Shape::line(spitze, Stroke::new(1.2, farbe::MINDERUNG[0])));
    }
    // Lautheitslinie der gewählten Zeitskala: liegt auf der dB-Skala bei ihrem Wert
    let mut stueck: Vec<Pos2> = Vec::new();
    let je_db = hoehe / -sk.boden_db;
    let strich = || match ziel_y {
        // unter dem Ziel gelb, darüber innerhalb von 1 LU orange bis rot (wie das Lautheitsmeter)
        Some(zy) => PathStroke::new_uv(1.2, move |_, q| misch(farbe::LAUT_UNTER, farbe::LAUT_UEBER, ((zy - q.y) / je_db).clamp(0.0, 1.0))),
        None => PathStroke::new(1.2, hex(0xe6e6ee)),
    };
    for (x, q) in kurve {
        let w = q.lufs[zeit];
        if w > sk.boden_db - 2.0 && w > -100.0 {
            stueck.push(pos2(*x, sk.y(w.min(0.0))));
        } else if stueck.len() > 1 {
            p.add(Shape::line(std::mem::take(&mut stueck), strich()));
        } else {
            stueck.clear();
        }
    }
    if stueck.len() > 1 {
        p.add(Shape::line(stueck, strich()));
    }
}

/// Gelbes Schild an einer Zacke der Pegelminderung: `spitze` ist das Ende der Zacke.
fn schild(p: &Painter, spitze: Pos2, db: f32) {
    let text = format!("−{} dB", theme::zahl(db as f64, 1));
    let g = p.layout_no_wrap(text, theme::schrift_medium(theme::FS_NEBEN), PAL.schild_text);
    let rect = Rect::from_center_size(pos2(spitze.x.round(), (spitze.y + 24.5).round()), vec2(g.size().x + 9.0, 19.0));
    vorbild::schatten(p, rect, 4.0, vec2(0.0, 1.5), 5.0, Color32::from_black_alpha(120));
    // kleine Spitze nach oben zur Zacke
    p.add(Shape::convex_polygon(vec![pos2(rect.center().x - 4.0, rect.top() + 0.5), pos2(rect.center().x, rect.top() - 4.0), pos2(rect.center().x + 4.0, rect.top() + 0.5)], PAL.schild[0], Stroke::NONE));
    rack::flaeche_senkrecht(p, rect, 4.0, PAL.schild[0], PAL.schild[1]);
    p.rect_stroke(rect, 4.0, Stroke::new(1.0, Color32::from_black_alpha(70)), egui::StrokeKind::Outside);
    p.galley(pos2((rect.center().x - g.size().x * 0.5).round(), rect.center().y - g.size().y * 0.5), g, PAL.schild_text);
}

// ---------------------------------------------------------------------------
// Verstärkungsregler
// ---------------------------------------------------------------------------

/// Der große Verstärkungsregler: senkrechter Schacht links im Verlauf, Griff mit dem Wert.
/// Klick irgendwo im Schacht und senkrecht ziehen (Umschalt: fein; Alt: der Deckel sinkt um
/// denselben Betrag), Mausrad, Strg-Klick = 0 dB, Doppelklick = Wert eintippen.
pub(crate) fn verstaerkung(ui: &mut Ui, plan: &Plan, l: &mut LimiterEinstellung, u: &Umfeld, z: &mut Zustand) {
    let ctx = ui.ctx().clone();
    let s = plan.schacht();
    let id = Id::unique(("osynth-limiter-verstaerkung", u.plugin_id));
    let zahl = id.with("zahl");
    let b = lp::bereich(lp::VERSTAERKUNG).expect("Verstärkung");
    let wert = gezeigt(&ctx, u, l, lp::VERSTAERKUNG);
    let weg = (s.height() - GRIFF_H).max(20.0);
    let resp = ui.interact(s.expand2(vec2(3.0, 0.0)), id, Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::slider(true, wert, "Verstärkung"));
    let (fein, alt, strg) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt, i.modifiers.command));
    if resp.drag_started() {
        z.zieh = Some(Zieh { verstaerkung: lesen(l, lp::VERSTAERKUNG), deckel: lesen(l, lp::DECKEL_VOLL), weg: 0.0 });
    }
    if resp.dragged()
        && let Some(zi) = &mut z.zieh
    {
        // im ersten Bild zählt der ganze Weg seit dem Drücken (egui erkennt das Ziehen erst nach ein paar Punkten)
        let delta = if resp.drag_started() { resp.total_drag_delta().unwrap_or_else(|| resp.drag_delta()) } else { resp.drag_delta() };
        zi.weg -= delta.y as f64 * (b.max - b.min) / weg as f64 * if fein { 0.1 } else { 1.0 };
        let neu = b.begrenzen(zi.verstaerkung + zi.weg);
        let (start_v, start_d) = (zi.verstaerkung, zi.deckel);
        aendern(&ctx, l, u, &resp, lp::VERSTAERKUNG, if fein { hundertstel(neu) } else { zehntel(neu) });
        if alt {
            // gekoppelt wie im Vorbild: so viel lauter hinein, so viel leiser heraus
            let d = lesen(l, lp::VERSTAERKUNG) - start_v;
            aendern(&ctx, l, u, &resp, lp::DECKEL_VOLL, hundertstel(start_d - d));
        }
    }
    if resp.drag_stopped() {
        z.zieh = None;
    }
    let rad = widgets::mausrad(ui, &resp) as f64;
    if rad != 0.0 {
        aendern(&ctx, l, u, &resp, lp::VERSTAERKUNG, zehntel(wert + rad * if fein { 0.1 } else { 0.5 }));
    }
    if resp.clicked() && strg {
        aendern(&ctx, l, u, &resp, lp::VERSTAERKUNG, b.standard);
    }
    if resp.double_clicked() {
        bedien::eingabe_starten(&ctx, zahl, &bedien::eingabe_text(wert, &b));
    }
    let wert = gezeigt(&ctx, u, l, lp::VERSTAERKUNG);
    let n = b.normiert(wert) as f32;
    let griff_y = s.bottom() - GRIFF_H * 0.5 - n * weg;
    let aktiv = resp.hovered() || resp.dragged();

    let p = ui.painter().with_clip_rect(plan.gesamt.intersect(ui.clip_rect()));
    // über dem Griff rot getönt, kräftiger mit der Pegelminderung; darunter halb durchsichtig dunkel
    let staerke = 0.3 + 0.55 * (z.messung.minderung() / 6.0).clamp(0.0, 1.0);
    if griff_y > s.top() + 2.0 {
        // waagerecht: links kräftiger als rechts (zwei Streifen mit senkrechtem Verlauf)
        let oben = Rect::from_min_max(s.min, pos2(s.right(), griff_y));
        let mut mesh = Mesh::default();
        for (ty, a) in [(0.0f32, 1.0f32), (0.3, 0.75), (0.65, 0.3), (1.0, 0.0)] {
            let y = oben.top() + oben.height() * ty;
            mesh.colored_vertex(pos2(oben.left(), y), deck(hex(0x8a2433), staerke * a));
            mesh.colored_vertex(pos2(oben.right(), y), deck(hex(0x5a1c28), staerke * a * 0.2));
        }
        for i in 0..3u32 {
            let k = 2 * i;
            mesh.add_triangle(k, k + 1, k + 2);
            mesh.add_triangle(k + 1, k + 3, k + 2);
        }
        p.add(Shape::mesh(mesh));
    }
    let ecken = egui::CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 };
    p.rect_filled(Rect::from_min_max(pos2(s.left(), griff_y), s.max), ecken, deck(hex(0x9a9ab4), 0.16));
    // heller Rand links, unten und rechts, mit runden Ecken unten
    let r = 6.0;
    let mut rand = vec![pos2(s.left() + 0.5, s.top())];
    for i in 0..=6 {
        let w = std::f32::consts::FRAC_PI_2 * i as f32 / 6.0;
        rand.push(pos2(s.left() + 0.5 + r - r * w.cos(), s.bottom() - 0.5 - r + r * w.sin()));
    }
    for i in 0..=6 {
        let w = std::f32::consts::FRAC_PI_2 * (1.0 - i as f32 / 6.0);
        rand.push(pos2(s.right() - 0.5 - r + r * w.cos(), s.bottom() - 0.5 - r + r * w.sin()));
    }
    let ecke_rechts = rand.len();
    rand.push(pos2(s.right() - 0.5, s.top()));
    // links und unten hell, rechts nur angedeutet
    let hell = deck(hex(0xa19db8), if aktiv { 0.75 } else { 0.5 });
    p.add(Shape::line(rand[..ecke_rechts].to_vec(), Stroke::new(1.0, hell)));
    p.add(Shape::line(rand[ecke_rechts - 1..].to_vec(), Stroke::new(1.0, deck(hell, 0.35))));

    // Griff mit dem Wert
    let griff = Rect::from_center_size(pos2(s.center().x - 1.0, griff_y), vec2(49.0, GRIFF_H));
    if bedien::eingabe_bei(&ctx, zahl) {
        if let Some(w) = bedien::zahlenfeld(ui, griff, zahl, "Verstärkung", "", wert, &b, PAL.text_hell).wert {
            aendern(&ctx, l, u, &resp, lp::VERSTAERKUNG, w);
        }
    } else {
        let auf = if aktiv { 12 } else { 0 };
        vorbild::schatten(&p, griff, 4.0, vec2(0.0, 2.0), 6.0, Color32::from_black_alpha(130));
        p.rect_filled(griff.expand(1.0), 5.0, hex(0x1d1c24));
        rack::flaeche_senkrecht(&p, griff, 4.0, heller(hex(0x6e7595), auf), heller(hex(0x495172), auf));
        p.line_segment([pos2(griff.left() + 4.0, griff.top() + 0.5), pos2(griff.right() - 4.0, griff.top() + 0.5)], Stroke::new(1.0, heller(hex(0x6e7595), auf + 22)));
        p.text(griff.center(), Align2::CENTER_CENTER, mit_vorzeichen(wert), theme::schrift_medium(theme::FS_TEXT), hex(0xf9f9fa));
    }
    malen::text_gesperrt(&p, pos2(s.left() - 9.0, s.bottom() + 12.0), Align2::LEFT_CENTER, "VERSTÄRKUNG", theme::schrift_medium(theme::FS_KLEIN), deck(hex(0xd7d9e2), 0.6), 0.6);
    resp.on_hover_text("Verstärkung: senkrecht ziehen (Umschalt: fein, Alt: der Deckel sinkt um denselben Betrag), Mausrad, Doppelklick tippt den Wert");
}

// ---------------------------------------------------------------------------
// Knopfgruppe: True-Peak-Messung, Anzeigeart, Maßstab
// ---------------------------------------------------------------------------

const GRUPPE: (f32, f32, f32) = (26.0, 27.0, 63.0);

/// Lage der Knopfgruppe: unten rechts im Verlauf. Reicht das offene Erweitert-Feld in einem
/// schmalen Fenster bis dorthin, sitzt sie über dem Feld.
fn gruppe_rect(plan: &Plan, erweitert: bool) -> Rect {
    let rechts = plan.verlauf.right() - 1.0;
    let links = rechts - GRUPPE.0 - GRUPPE.1 - GRUPPE.2;
    let feld = plan.feld();
    let unten = if erweitert && feld.right() > links - 6.0 { feld.top() - 8.0 } else { plan.fuss.top() - 10.0 };
    Rect::from_min_max(pos2(links, unten - 18.0), pos2(rechts, unten))
}

/// Symbol einer Anzeigeart in einem Feld um `c`.
fn art_symbol(p: &Painter, art: Anzeigeart, c: Pos2, f: Color32) {
    let st = Stroke::new(1.2, f);
    let welle = |x0: f32, breit: f32| {
        let form = [(0.0f32, 0.0f32), (0.14, -0.9), (0.3, 0.55), (0.46, -0.45), (0.62, 0.85), (0.8, -0.3), (1.0, 0.0)];
        p.add(Shape::line(form.iter().map(|(x, y)| pos2(c.x + x0 + x * breit, c.y + y * 4.0)).collect(), st));
    };
    let strich = |x: f32| {
        p.line_segment([pos2(c.x + x, c.y - 5.0), pos2(c.x + x, c.y + 5.0)], st);
    };
    let pfeil = |x: f32, nach_rechts: bool| {
        let s = if nach_rechts { 1.0 } else { -1.0 };
        p.add(Shape::convex_polygon(vec![pos2(c.x + x - s * 1.5, c.y - 3.0), pos2(c.x + x - s * 1.5, c.y + 3.0), pos2(c.x + x + s * 2.0, c.y)], f, Stroke::NONE));
    };
    match art {
        Anzeigeart::LangsamBisVoll => {
            welle(-9.0, 9.0);
            pfeil(3.5, true);
            strich(8.0);
        }
        Anzeigeart::Schnell => {
            pfeil(-8.0, false);
            pfeil(-4.5, false);
            welle(-1.5, 8.5);
            strich(8.5);
        }
        Anzeigeart::Langsam => {
            pfeil(-7.0, false);
            welle(-3.5, 9.5);
            strich(8.0);
        }
        Anzeigeart::Alles => {
            strich(-8.0);
            welle(-6.0, 12.0);
            strich(8.0);
        }
        Anzeigeart::Aus => {
            strich(-8.0);
            strich(8.0);
            let rot = Stroke::new(1.4, PAL.rot_hell);
            p.line_segment([pos2(c.x - 3.5, c.y - 3.5), pos2(c.x + 3.5, c.y + 3.5)], rot);
            p.line_segment([pos2(c.x - 3.5, c.y + 3.5), pos2(c.x + 3.5, c.y - 3.5)], rot);
        }
    }
}

/// Knopfgruppe unten rechts im Verlauf: „TP“ (True-Peak-Messung im Ausgangsmeter), Anzeigeart
/// (klappt die Reihe der fünf Arten auf, [`art_reihe`]), Maßstab (Menü).
pub(crate) fn knopfgruppe(ui: &mut Ui, plan: &Plan, u: &Umfeld, z: &mut Zustand) {
    let id = Id::unique(("osynth-limiter-gruppe", u.plugin_id));
    let g = gruppe_rect(plan, z.erweitert);
    let felder = [
        Rect::from_min_max(g.min, pos2(g.left() + GRUPPE.0, g.bottom())),
        Rect::from_min_max(pos2(g.left() + GRUPPE.0, g.top()), pos2(g.left() + GRUPPE.0 + GRUPPE.1, g.bottom())),
        Rect::from_min_max(pos2(g.left() + GRUPPE.0 + GRUPPE.1, g.top()), g.max),
    ];
    let tp = ui.interact(felder[0], id.with("tp"), Sense::click());
    let an = z.tp_messen;
    tp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, "True-Peak-Messung"));
    let art = ui.interact(felder[1], id.with("art"), Sense::click());
    let art_name = format!("Anzeigeart: {}", z.anzeigeart.name());
    art.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &art_name));
    let ms = ui.interact(felder[2], id.with("massstab"), Sense::click());
    let ms_name = format!("Maßstab: {}", z.massstab.name());
    ms.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &ms_name));
    let ms_offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&ms));

    let p = ui.painter().clone();
    vorbild::schatten(&p, g, 3.0, vec2(0.0, 1.5), 5.0, Color32::from_black_alpha(110));
    p.rect_filled(g.expand(1.0), 4.0, hex(0x1f1e27));
    let grund = PAL.knopf_hell;
    for (i, (r, resp)) in felder.iter().zip([&tp, &art, &ms]).enumerate() {
        let betont = resp.hovered() || (i == 1 && z.art_offen) || (i == 2 && ms_offen);
        let ecken = match i {
            0 => egui::CornerRadius { nw: 3, sw: 3, ne: 0, se: 0 },
            2 => egui::CornerRadius { nw: 0, sw: 0, ne: 3, se: 3 },
            _ => egui::CornerRadius::ZERO,
        };
        p.rect_filled(*r, ecken, if betont { heller(grund, 16) } else { grund });
        if i > 0 {
            p.line_segment([pos2(r.left(), r.top() + 1.0), pos2(r.left(), r.bottom() - 1.0)], Stroke::new(1.0, hex(0x3a3a4c)));
        }
    }
    // TP: grüner Leuchtstreifen links, wenn die Messung an ist
    let streifen = Rect::from_min_max(pos2(g.left() + 1.0, g.top() + 1.0), pos2(g.left() + 4.0, g.bottom() - 1.0));
    if z.tp_messen {
        vorbild::schatten(&p, streifen.expand(1.0), 2.0, egui::Vec2::ZERO, 5.0, deck(farbe::GRUEN, 0.35));
    }
    p.rect_filled(streifen, 1.5, if z.tp_messen { farbe::GRUEN } else { hex(0x3a3d52) });
    p.text(felder[0].center() + vec2(2.0, 0.0), Align2::CENTER_CENTER, "TP", theme::schrift(theme::FS_NEBEN), if z.tp_messen { PAL.text_hell } else { PAL.text_matt });
    art_symbol(&p, z.anzeigeart, felder[1].center(), if z.art_offen { PAL.akzent } else { PAL.text });
    p.text(felder[2].center(), Align2::CENTER_CENTER, Massstab::KURZ[z.massstab as usize], theme::schrift(theme::FS_NEBEN), PAL.text);

    if tp.clicked() {
        z.tp_messen = !z.tp_messen;
    }
    if art.clicked() {
        z.art_offen = !z.art_offen;
    }
    let mut wahl = None;
    egui::Popup::menu(&ms).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(170.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(170.0 - theme::abstand::L);
        malen::menue_titel(ui, "Maßstab");
        for (i, m) in Massstab::ALLE.iter().enumerate() {
            if i == 3 || i == 6 {
                malen::menue_trenner(ui);
            }
            if bedien::eintrag(ui, m.name(), *m == z.massstab).clicked() {
                wahl = Some(*m);
                ui.close();
            }
        }
    });
    if let Some(m) = wahl {
        z.massstab = m;
    }
    tp.on_hover_text("True-Peak-Messung: Das Ausgangsmeter zeigt die Spitzen zwischen den Samples (Zahl in Grün)");
    art.on_hover_text("Anzeigeart der laufenden Pegelanzeige");
    ms.on_hover_text("Maßstab von Verlauf und Metern; „Lautheit“ zeigt das Lautheitsfeld");
}

/// Die aufgeklappte Reihe der fünf Anzeigearten unter der Knopfgruppe (liegt über der
/// Fußleiste). Klick wählt, Klick daneben schließt.
pub(crate) fn art_reihe(ui: &mut Ui, plan: &Plan, u: &Umfeld, z: &mut Zustand) {
    if !z.art_offen {
        return;
    }
    let id = Id::unique(("osynth-limiter-artreihe", u.plugin_id));
    let g = gruppe_rect(plan, z.erweitert);
    let (fb, fh) = (25.0, 19.0);
    let links = (g.left() + GRUPPE.0).min(plan.gesamt.right() - 5.0 * fb - 4.0);
    let reihe = Rect::from_min_size(pos2(links, g.bottom() + 3.0), vec2(5.0 * fb, fh));
    ui.interact(reihe.expand(2.0), id.with("flaeche"), Sense::click_and_drag());
    let p = ui.painter().clone();
    vorbild::schatten(&p, reihe, 3.0, vec2(0.0, 2.0), 8.0, Color32::from_black_alpha(150));
    p.rect_filled(reihe.expand(1.0), 4.0, hex(0x17161c));
    let mut wahl = None;
    for (i, art) in Anzeigeart::ALLE.iter().enumerate() {
        let r = Rect::from_min_size(pos2(reihe.left() + i as f32 * fb + 0.5, reihe.top()), vec2(fb - 1.0, fh));
        let resp = ui.interact(r, id.with(i), Sense::click());
        let gewaehlt = *art == z.anzeigeart;
        let name = format!("Anzeige: {}", art.name());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, gewaehlt, &name));
        p.rect_filled(r, 2.0, if resp.hovered() { hex(0x4a4960) } else { hex(0x32313d) });
        art_symbol(&p, *art, r.center(), if gewaehlt { PAL.akzent } else if resp.hovered() { PAL.text_hell } else { PAL.zeichen });
        if resp.clicked() {
            wahl = Some(*art);
        }
        resp.on_hover_text(match art {
            Anzeigeart::LangsamBisVoll => "Langsam bis voll: Das Bild läuft langsam, das Signal schreibt sich nach rechts vor; am Rand springt das Bild zurück",
            Anzeigeart::Schnell => "Schnell: läuft gleichmäßig",
            Anzeigeart::Langsam => "Langsam: läuft gleichmäßig und zeigt mehr Vergangenheit (passt zur Kurzzeit-Lautheit)",
            Anzeigeart::Alles => "Alles: der ganze Verlauf, seit diese Art gewählt wurde; verdichtet sich bei jedem Füllen (passt zur integrierten Lautheit)",
            Anzeigeart::Aus => "Aus: keine laufende Anzeige",
        });
    }
    if let Some(a) = wahl {
        super::art_waehlen(z, a);
        z.art_offen = false;
    } else if ui.input(|i| i.pointer.any_pressed())
        && let Some(m) = ui.input(|i| i.pointer.interact_pos())
        && !reihe.expand(3.0).contains(m)
        && !Rect::from_min_max(pos2(g.left() + GRUPPE.0, g.top()), pos2(g.left() + GRUPPE.0 + GRUPPE.1, g.bottom())).contains(m)
    {
        z.art_offen = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(ein_db: f32) -> Punkt {
        Punkt { ein_db, aus_db: ein_db, minderung_db: 0.0, lufs: [-200.0; 3] }
    }

    #[test]
    fn verlauf_farbe_zwischen_den_stufen() {
        let s = [(0.0, hex(0x000000)), (0.5, hex(0x646464)), (1.0, hex(0xc8c8c8))];
        assert_eq!(verlauf_farbe(&s, 0.25), hex(0x323232));
        assert_eq!(verlauf_farbe(&s, 0.75), hex(0x969696));
        assert_eq!((verlauf_farbe(&s, -1.0), verlauf_farbe(&s, 2.0)), (hex(0x000000), hex(0xc8c8c8)));
    }

    #[test]
    fn schnell_und_langsam_laufen_mit_dem_kopf() {
        let v = Rect::from_min_max(pos2(0.0, 33.0), pos2(686.0, 545.0));
        let mut s = Speicher::default();
        for _ in 0..4000 {
            s.schieben(p(-12.0));
        }
        let (l, bewegt) = lage_bestimmen(&mut s, Anzeigeart::Schnell, v, 1.0).unwrap();
        // der Kopf springt beim ersten Bild ans Ende; der neueste Punkt steht am rechten Rand
        assert!(bewegt && (l.x(4000.0) - 686.0).abs() < 1e-3);
        // 110 Punkte je Sekunde: eine Sekunde früher liegt 110 Punkte weiter links
        assert!((l.x(3600.0) - 576.0).abs() < 1e-2);
        // steht der Rechenkern, steht das Bild
        assert!(!lage_bestimmen(&mut s, Anzeigeart::Schnell, v, 1.1).unwrap().1);
        let (l, _) = lage_bestimmen(&mut s, Anzeigeart::Langsam, v, 1.2).unwrap();
        assert!((l.x(3600.0) - 649.0).abs() < 1e-2);
        assert!(lage_bestimmen(&mut s, Anzeigeart::Alles, v, 1.3).is_none() && lage_bestimmen(&mut s, Anzeigeart::Aus, v, 1.3).is_none());
        // Stille läuft durch das Fenster: Sobald nichts mehr zu sehen ist, ruht die Anzeige
        let mut zeit = 2.0;
        let mut ruhe = false;
        for _ in 0..1200 {
            for _ in 0..7 {
                s.schieben(Punkt::LEER);
            }
            zeit += 1.0 / 60.0;
            if !lage_bestimmen(&mut s, Anzeigeart::Schnell, v, zeit).unwrap().1 {
                ruhe = true;
                break;
            }
        }
        assert!(ruhe, "die Anzeige zeichnet weiter, obwohl nur noch Stille im Fenster steht");
        // 686 Punkte Breite bei 110 Punkten je Sekunde: gut 6 s, dazu der Vorrat
        assert!((7.9..9.0).contains(&zeit), "Ruhe nach {} s", zeit - 2.0);
    }

    #[test]
    fn langsam_bis_voll_schreibt_vor_und_springt_zurueck() {
        let v = Rect::from_min_max(pos2(0.0, 33.0), pos2(686.0, 545.0));
        let mut s = Speicher::default();
        for _ in 0..800 {
            s.schieben(p(-12.0));
        }
        let mut zeit = 1.0;
        let (l, _) = lage_bestimmen(&mut s, Anzeigeart::LangsamBisVoll, v, zeit).unwrap();
        // Beginn: der Schreibkopf steht bei 40 % der Breite
        assert!((l.x_kopf - 0.4 * 686.0).abs() < 1.0, "Kopf bei {}", l.x_kopf);
        let (mut groesster, mut spruenge, mut vorher) = (0.0f32, 0, l.x_kopf);
        let mut bild_x = l.x(800.0);
        let mut bild_schritt = 0.0f32;
        for bild in 0..1500 {
            for _ in 0..if bild % 3 == 0 { 6 } else { 7 } {
                s.schieben(p(-12.0));
            }
            zeit += 1.0 / 60.0;
            let (l, laeuft) = lage_bestimmen(&mut s, Anzeigeart::LangsamBisVoll, v, zeit).unwrap();
            assert!(laeuft && l.x_kopf <= 686.0 + 1e-3);
            groesster = groesster.max(l.x_kopf);
            if l.x_kopf < vorher - 0.01 && s.ruecksprung.is_some() && bild > 0 {
                spruenge += 1;
            } else if s.ruecksprung.is_none() && bild > 60 && bild_schritt == 0.0 {
                // zwischen den Sprüngen läuft das Bild mit einem Viertel der Geschwindigkeit nach links
                bild_schritt = bild_x - l.x(800.0);
            }
            bild_x = l.x(800.0);
            vorher = l.x_kopf;
        }
        assert!(groesster > 680.0, "der Schreibkopf erreicht den rechten Rand nicht: {groesster}");
        assert!(spruenge > 20, "das Bild springt nicht zurück");
        assert!((bild_schritt - 110.0 / 60.0 * 0.25).abs() < 0.2, "Schritt des Bilds {bild_schritt}");
    }
}
