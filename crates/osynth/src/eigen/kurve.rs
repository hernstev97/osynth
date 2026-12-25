//! Kurven-Bausteine der eigenen Geräte: logarithmische Frequenzachse, dB-Achse, Raster auf dem
//! Pixelraster, Kurven als Linie und Fläche. Ohne Wissen über ein bestimmtes Gerät, damit
//! spätere Geräte (weitere EQs, Sidechain-Filter, Multiband) dieselben Teile benutzen.
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2};

/// Rasterlinie zwischen den beschrifteten Frequenzen (30, 40, 60 … Hz)
pub fn raster_fein() -> Color32 { theme::kurve_raster_fein() }
/// beschriftete Frequenzen und dB-Stufen
pub fn raster_farbe() -> Color32 { theme::kurve_raster() }
/// 0-dB-Linie
pub fn raster_null() -> Color32 { theme::kurve_raster_null() }

/// Frequenzen mit Beschriftung
pub const BESCHRIFTET: [f64; 10] = [20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0];

/// Farbe mit Deckkraft 0…1 (für Flächen und Linien über dem Raster).
pub fn mit_deckkraft(c: Color32, a: f32) -> Color32 {
    theme::deckend(c, a)
}

/// Abbildung Frequenz ↔ x (logarithmisch) und dB ↔ y (linear) in einer Zeichenfläche.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Achsen {
    /// Zeichenfläche (Kurven werden auf sie beschnitten)
    pub rect: Rect,
    pub f_min: f64,
    pub f_max: f64,
    /// Anzeigebereich: `+bereich_db` liegt bei `oben`, `−bereich_db` bei `unten`
    pub bereich_db: f64,
    pub oben: f32,
    pub unten: f32,
}

impl Achsen {
    /// `rand_oben`/`rand_unten`: Abstand der Linien ±Bereich zum Rand der Fläche.
    pub fn neu(rect: Rect, f_min: f64, f_max: f64, bereich_db: f64, rand_oben: f32, rand_unten: f32) -> Achsen {
        let bereich_db = if bereich_db.is_finite() { bereich_db.clamp(0.5, 60.0) } else { 12.0 };
        Achsen { rect, f_min, f_max, bereich_db, oben: rect.top() + rand_oben, unten: (rect.bottom() - rand_unten).max(rect.top() + rand_oben + 1.0) }
    }

    pub fn x_von(&self, f: f64) -> f32 {
        let t = (f.max(1e-6) / self.f_min).ln() / (self.f_max / self.f_min).ln();
        self.rect.left() + self.rect.width() * t as f32
    }

    pub fn f_von(&self, x: f32) -> f64 {
        let t = ((x - self.rect.left()) / self.rect.width().max(1.0)) as f64;
        self.f_min * (self.f_max / self.f_min).powf(t)
    }

    pub fn y_von(&self, db: f64) -> f32 {
        let t = (self.bereich_db - db) / (2.0 * self.bereich_db);
        self.oben + (self.unten - self.oben) * t as f32
    }

    pub fn db_von(&self, y: f32) -> f64 {
        let t = ((y - self.oben) / (self.unten - self.oben)) as f64;
        self.bereich_db - t * 2.0 * self.bereich_db
    }

    /// Punkte je dB (für Ziehen mit der Maus)
    pub fn punkte_je_db(&self) -> f32 {
        (self.unten - self.oben) / (2.0 * self.bereich_db as f32)
    }
}

/// Abstand der dB-Linien bei diesem Anzeigebereich: ±3 → 1 dB, ±6 → 2 dB, ±12 → 3 dB, ±30 → 10 dB.
pub fn db_schritt(bereich_db: f64) -> f64 {
    if bereich_db <= 3.0 {
        1.0
    } else if bereich_db <= 6.0 {
        2.0
    } else if bereich_db <= 12.0 {
        3.0
    } else {
        10.0
    }
}

/// „20“, „500“, „1k“, „20k“
pub fn frequenz_kurz(f: f64) -> String {
    if f >= 1000.0 { format!("{}k", theme::zahl(f / 1000.0, 0)) } else { theme::zahl(f, 0) }
}

/// „+6“, „0“, „−12“
pub fn db_kurz(db: f64) -> String {
    if db > 0.0 { format!("+{}", theme::zahl(db, 0)) } else { theme::zahl(db, 0) }
}

/// Wie viel Raster gezeichnet wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RasterArt {
    /// großes Display: alle Linien, Frequenzen unten, dB rechts
    Voll,
    /// Kurzfassung: beschriftete Frequenzen und dB-Stufen als Linien, keine Schrift
    Klein,
    /// Vorschau: nur die 0-dB-Linie
    Null,
}

/// Waagerechte 1-px-Rasterlinie aufs Pixelraster in ein gemeinsames `Mesh` einfügen.
#[inline]
pub fn raster_hlinie(mesh: &mut Mesh, ppp: f32, x0: f32, x1: f32, y: f32, farbe: Color32) {
    let y = widgets::linie_lage(y, ppp);
    let h = widgets::linienbreite(ppp) * 0.5;
    let i = mesh.vertices.len() as u32;
    mesh.colored_vertex(pos2(x0, y - h), farbe);
    mesh.colored_vertex(pos2(x1, y - h), farbe);
    mesh.colored_vertex(pos2(x1, y + h), farbe);
    mesh.colored_vertex(pos2(x0, y + h), farbe);
    mesh.add_triangle(i, i + 1, i + 2);
    mesh.add_triangle(i, i + 2, i + 3);
}

/// Senkrechte 1-px-Rasterlinie aufs Pixelraster in ein gemeinsames `Mesh` einfügen.
#[inline]
pub fn raster_vlinie(mesh: &mut Mesh, ppp: f32, x: f32, y0: f32, y1: f32, farbe: Color32) {
    let x = widgets::linie_lage(x, ppp);
    let h = widgets::linienbreite(ppp) * 0.5;
    let i = mesh.vertices.len() as u32;
    mesh.colored_vertex(pos2(x - h, y0), farbe);
    mesh.colored_vertex(pos2(x + h, y0), farbe);
    mesh.colored_vertex(pos2(x + h, y1), farbe);
    mesh.colored_vertex(pos2(x - h, y1), farbe);
    mesh.add_triangle(i, i + 1, i + 2);
    mesh.add_triangle(i, i + 2, i + 3);
}

/// Raster zeichnen. Alle Linien sind ein physisches Pixel breit, liegen auf dem Pixelraster
/// und werden in ein einziges `Mesh` gebündelt.
pub fn raster(p: &Painter, a: &Achsen, art: RasterArt) {
    let r = a.rect;
    let ppp = p.pixels_per_point();
    if art == RasterArt::Null {
        widgets::linie_h(p, r.left(), r.right(), a.y_von(0.0), raster_farbe());
        return;
    }
    let mut mesh = Mesh::default();
    mesh.reserve_vertices(48 * 4);
    mesh.reserve_triangles(48 * 2);
    let f_norm = raster_farbe();
    let f_fein = raster_fein();
    let f_null = raster_null();
    // Frequenzen: 1, 2, 3 … 9 je Dekade
    let mut dekade = 10f64.powf(a.f_min.log10().floor());
    while dekade < a.f_max {
        for k in 1..10 {
            let f = dekade * k as f64;
            if f <= a.f_min * 1.001 || f >= a.f_max * 0.999 {
                continue;
            }
            let beschriftet = BESCHRIFTET.iter().any(|b| (b - f).abs() < f * 1e-6);
            if art == RasterArt::Klein && !beschriftet {
                continue;
            }
            raster_vlinie(&mut mesh, ppp, a.x_von(f), r.top(), r.bottom(), if beschriftet { f_norm } else { f_fein });
        }
        dekade *= 10.0;
    }
    // dB
    let schritt = db_schritt(a.bereich_db);
    let n = if a.bereich_db.is_finite() && schritt.is_finite() && schritt > 0.0 {
        (a.bereich_db / schritt).floor().clamp(0.0, 64.0) as i32
    } else {
        0
    };
    for i in -n..=n {
        let db = i as f64 * schritt;
        raster_hlinie(&mut mesh, ppp, r.left(), r.right(), a.y_von(db), if i == 0 { f_null } else { f_norm });
    }
    if !mesh.vertices.is_empty() {
        p.add(Shape::mesh(mesh));
    }
    if art != RasterArt::Voll {
        return;
    }
    let schrift = theme::schrift(theme::FS_KLEIN);
    for f in BESCHRIFTET {
        p.text(pos2(a.x_von(f) + 4.0, r.bottom() - 5.0), Align2::LEFT_BOTTOM, frequenz_kurz(f), schrift.clone(), theme::t_3());
    }
    for i in -n..=n {
        let db = i as f64 * schritt;
        p.text(pos2(r.right() - 6.0, a.y_von(db) - 2.0), Align2::RIGHT_BOTTOM, db_kurz(db), schrift.clone(), if i == 0 { theme::t_2() } else { theme::t_3() });
    }
}

/// Stützfrequenzen einer Kurve: eine je `schritt` Punkte über die ganze Breite, dazu `zusatz`
/// (z. B. die Bandfrequenzen, damit eine schmale Kerbe ihre Spitze behält), aufsteigend.
pub fn stuetzen(a: &Achsen, schritt: f32, zusatz: &[f64]) -> Vec<f64> {
    let n = (a.rect.width() / schritt.max(0.25)).ceil().max(1.0) as usize;
    let mut f: Vec<f64> = (0..=n).map(|i| a.f_von(a.rect.left() + a.rect.width() * i as f32 / n as f32)).collect();
    f.extend(zusatz.iter().copied().filter(|z| *z > a.f_min && *z < a.f_max));
    f.sort_by(|x, y| x.total_cmp(y));
    f
}

/// Kurve aus dB-Werten an den Stützfrequenzen. Werte weit außerhalb der Fläche werden begrenzt.
pub fn punkte(a: &Achsen, frequenzen: &[f64], db: &[f32]) -> Vec<Pos2> {
    let lo = a.rect.top() - 40.0;
    let hi = (a.rect.bottom() + 40.0).max(lo);
    frequenzen.iter().zip(db).map(|(f, d)| pos2(a.x_von(*f), a.y_von(*d as f64).clamp(lo, hi))).collect()
}

/// Kurve als Linie.
pub fn linie(p: &Painter, punkte: &[Pos2], breite: f32, farbe: Color32) {
    if punkte.len() >= 2 {
        p.add(Shape::line(punkte.to_vec(), Stroke::new(breite, farbe)));
    }
}

/// Kurve als Linie, aber nur dort, wo sie von `y_basis` abweicht (mehr als `schwelle` Punkte):
/// So färbt die Kurve eines Bands die 0-dB-Linie nicht über die ganze Breite ein.
pub fn linie_abseits(p: &Painter, punkte: &[Pos2], y_basis: f32, schwelle: f32, breite: f32, farbe: Color32) {
    let mut stueck: Vec<Pos2> = Vec::new();
    for (i, q) in punkte.iter().enumerate() {
        let weg = |k: usize| (punkte[k].y - y_basis).abs() > schwelle;
        // ein Nachbar auf jeder Seite gehört dazu, damit die Linie auf der Basis ausläuft
        let dabei = weg(i) || (i > 0 && weg(i - 1)) || (i + 1 < punkte.len() && weg(i + 1));
        if dabei {
            stueck.push(*q);
        } else if !stueck.is_empty() {
            linie(p, &stueck, breite, farbe);
            stueck.clear();
        }
    }
    linie(p, &stueck, breite, farbe);
}

/// Fläche zwischen der Kurve und der waagerechten Linie `y_basis`.
pub fn flaeche(p: &Painter, punkte: &[Pos2], y_basis: f32, farbe: Color32) {
    if punkte.len() < 2 || farbe.a() == 0 {
        return;
    }
    let mut mesh = Mesh::default();
    for q in punkte {
        mesh.colored_vertex(*q, farbe);
        mesh.colored_vertex(pos2(q.x, y_basis), farbe);
    }
    for i in 0..punkte.len() as u32 - 1 {
        let k = i * 2;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    p.add(Shape::mesh(mesh));
}

/// Gleitender Mittelwert über `breite` Nachbarn je Seite (Dreieck), für ruhige Spektren.
pub fn glaetten(werte: &[f32], breite: usize) -> Vec<f32> {
    if breite == 0 || werte.len() < 3 {
        return werte.to_vec();
    }
    let n = werte.len() as isize;
    (0..n)
        .map(|i| {
            let mut summe = 0.0;
            let mut gewicht = 0.0;
            for d in -(breite as isize)..=breite as isize {
                let j = (i + d).clamp(0, n - 1) as usize;
                let g = (breite as isize + 1 - d.abs()) as f32;
                summe += werte[j] * g;
                gewicht += g;
            }
            summe / gewicht
        })
        .collect()
}

/// Rechteck mit Ecken auf ganzen physischen Pixeln (scharfe Flächenkanten).
pub fn auf_pixel(r: Rect, ppp: f32) -> Rect {
    let k = |v: f32| (v * ppp).round() / ppp;
    Rect::from_min_max(pos2(k(r.min.x), k(r.min.y)), pos2(k(r.max.x), k(r.max.y)))
}

/// Painter, der auf `rect` beschneidet.
pub fn beschnitten(ui: &egui::Ui, rect: Rect) -> Painter {
    ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn achsen() -> Achsen {
        Achsen::neu(Rect::from_min_max(pos2(100.0, 50.0), pos2(1100.0, 450.0)), 10.0, 30_000.0, 12.0, 20.0, 30.0)
    }

    #[test]
    fn achsen_hin_und_zurueck() {
        let a = achsen();
        assert_eq!(a.x_von(10.0), 100.0);
        assert!((a.x_von(30_000.0) - 1100.0).abs() < 1e-3);
        for f in [20.0, 440.0, 1000.0, 12_345.0] {
            assert!((a.f_von(a.x_von(f)) - f).abs() < f * 1e-4, "{f}");
        }
        assert_eq!(a.y_von(12.0), 70.0);
        assert_eq!(a.y_von(-12.0), 420.0);
        assert_eq!(a.y_von(0.0), 245.0);
        for db in [-9.5, 0.0, 3.3] {
            assert!((a.db_von(a.y_von(db)) - db).abs() < 1e-4);
        }
        assert!((a.punkte_je_db() - 350.0 / 24.0).abs() < 1e-4);
    }

    #[test]
    fn beschriftung() {
        assert_eq!(frequenz_kurz(20.0), "20");
        assert_eq!(frequenz_kurz(1000.0), "1k");
        assert_eq!(frequenz_kurz(20_000.0), "20k");
        assert_eq!(db_kurz(6.0), "+6");
        assert_eq!(db_kurz(0.0), "0");
        assert_eq!(db_kurz(-12.0), "−12");
        assert_eq!(db_schritt(3.0), 1.0);
        assert_eq!(db_schritt(6.0), 2.0);
        assert_eq!(db_schritt(12.0), 3.0);
        assert_eq!(db_schritt(30.0), 10.0);
    }

    #[test]
    fn stuetzen_enthalten_die_bandfrequenzen() {
        let a = achsen();
        let f = stuetzen(&a, 1.0, &[1234.5, 5.0, 40_000.0]);
        assert_eq!(f.len(), 1002);
        assert!(f.windows(2).all(|w| w[0] <= w[1]));
        assert!(f.contains(&1234.5));
        assert_eq!(glaetten(&[0.0, 0.0, 9.0, 0.0, 0.0], 1), vec![0.0, 2.25, 4.5, 2.25, 0.0]);
    }
}
