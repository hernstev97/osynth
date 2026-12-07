//! Reiner Rust-PNG-Renderer ohne Systemabhängigkeiten (`png`-Crate):
//! 2D-Spektrogramme (Magma-Farbskala, lineare oder logarithmische Frequenzachse, Farbbalken,
//! Achsenbeschriftungen) sowie 1D-Kurvenplots (EDC/RT60, Vergleichskurven, Multi-Panel-Ansichten)
//! zur direkten visuellen Inspektion.
use crate::analyse::spektrogramm::{FrequenzSkala, Spektrogramm, SpektrogrammOptionen};
use std::path::Path;

/// Farbpalette (dunkler Messplatz-Hintergrund für hohen Kontrast bei Spektrogrammen und Kurven).
pub const HG: [u8; 3] = [18, 20, 26];
pub const PANEL_HG: [u8; 3] = [12, 14, 19];
pub const RAHMEN: [u8; 3] = [56, 64, 82];
pub const GITTER: [u8; 3] = [38, 44, 58];
pub const TEXT: [u8; 3] = [232, 236, 244];
pub const TEXT_LEISE: [u8; 3] = [158, 168, 188];

pub const FARBE_CYAN: [u8; 3] = [76, 201, 240];
pub const FARBE_ORANGE: [u8; 3] = [247, 140, 40];
pub const FARBE_GRUEN: [u8; 3] = [110, 231, 150];
pub const FARBE_MAGENTA: [u8; 3] = [244, 91, 158];
pub const FARBE_GELB: [u8; 3] = [255, 209, 102];
pub const FARBE_VIOLETT: [u8; 3] = [175, 130, 255];
pub const FARBE_WEISS: [u8; 3] = [235, 240, 248];
pub const FARBE_ROT: [u8; 3] = [240, 82, 82];

pub const KURVEN_FARBEN: [[u8; 3]; 7] = [
    FARBE_WEISS,
    FARBE_CYAN,
    FARBE_ORANGE,
    FARBE_GRUEN,
    FARBE_GELB,
    FARBE_MAGENTA,
    FARBE_VIOLETT,
];

/// Ein Rechteck in Pixelkoordinaten innerhalb einer [`Leinwand`].
#[derive(Clone, Copy, Debug)]
pub struct Rechteck {
    pub x: i32,
    pub y: i32,
    pub breite: i32,
    pub hoehe: i32,
}

/// RGB8-Leinwand für deterministisches Pixel-Rendering.
pub struct Leinwand {
    pub breite: u32,
    pub hoehe: u32,
    pub pixel: Vec<u8>,
}

impl Leinwand {
    pub fn neu(breite: u32, hoehe: u32, hintergrund: [u8; 3]) -> Self {
        let mut pixel = vec![0u8; (breite as usize) * (hoehe as usize) * 3];
        for c in pixel.chunks_exact_mut(3) {
            c.copy_from_slice(&hintergrund);
        }
        Self { breite, hoehe, pixel }
    }

    #[inline]
    pub fn punkt(&mut self, x: i32, y: i32, farbe: [u8; 3]) {
        if x < 0 || y < 0 || x >= self.breite as i32 || y >= self.hoehe as i32 {
            return;
        }
        let idx = ((y as usize) * (self.breite as usize) + (x as usize)) * 3;
        self.pixel[idx] = farbe[0];
        self.pixel[idx + 1] = farbe[1];
        self.pixel[idx + 2] = farbe[2];
    }

    #[inline]
    pub fn punkt_alpha(&mut self, x: i32, y: i32, farbe: [u8; 3], alpha: f64) {
        if x < 0 || y < 0 || x >= self.breite as i32 || y >= self.hoehe as i32 {
            return;
        }
        let a = alpha.clamp(0.0, 1.0);
        let idx = ((y as usize) * (self.breite as usize) + (x as usize)) * 3;
        for c in 0..3 {
            let alt = self.pixel[idx + c] as f64;
            self.pixel[idx + c] = (alt * (1.0 - a) + farbe[c] as f64 * a).round().clamp(0.0, 255.0) as u8;
        }
    }

    pub fn fuellen(&mut self, r: Rechteck, farbe: [u8; 3]) {
        let x0 = r.x.max(0).min(self.breite as i32);
        let y0 = r.y.max(0).min(self.hoehe as i32);
        let x1 = (r.x + r.breite).max(0).min(self.breite as i32);
        let y1 = (r.y + r.hoehe).max(0).min(self.hoehe as i32);
        for y in y0..y1 {
            let zeile = (y as usize) * (self.breite as usize) * 3;
            for x in x0..x1 {
                let idx = zeile + (x as usize) * 3;
                self.pixel[idx] = farbe[0];
                self.pixel[idx + 1] = farbe[1];
                self.pixel[idx + 2] = farbe[2];
            }
        }
    }

    pub fn rahmen(&mut self, r: Rechteck, farbe: [u8; 3]) {
        for x in r.x..r.x + r.breite {
            self.punkt(x, r.y, farbe);
            self.punkt(x, r.y + r.hoehe - 1, farbe);
        }
        for y in r.y..r.y + r.hoehe {
            self.punkt(r.x, y, farbe);
            self.punkt(r.x + r.breite - 1, y, farbe);
        }
    }

    pub fn hlinie(&mut self, x0: i32, x1: i32, y: i32, farbe: [u8; 3], gestrichelt: bool) {
        let (a, b) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        for x in a..=b {
            if !gestrichelt || ((x - a) / 4) % 2 == 0 {
                self.punkt(x, y, farbe);
            }
        }
    }

    pub fn vlinie(&mut self, x: i32, y0: i32, y1: i32, farbe: [u8; 3], gestrichelt: bool) {
        let (a, b) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        for y in a..=b {
            if !gestrichelt || ((y - a) / 4) % 2 == 0 {
                self.punkt(x, y, farbe);
            }
        }
    }

    /// Geclippte Linie mit optionaler Stärke (1 oder 2 Pixel) und Strichelung.
    /// Clippt die Strecke per Liang-Barsky vor der Schleife, sodass extreme Koordinaten
    /// (z. B. −400 dB weit außerhalb des Felds) nie unnötig iterieren.
    pub fn linie_clip(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, clip: Rechteck, farbe: [u8; 3], dicke: i32, gestrichelt: bool) {
        let x_min = clip.x as f64;
        let x_max = (clip.x + clip.breite - 1) as f64;
        let y_min = clip.y as f64;
        let y_max = (clip.y + clip.hoehe - 1) as f64;
        let dx0 = x1 - x0;
        let dy0 = y1 - y0;
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        for (p, q) in [(-dx0, x0 - x_min), (dx0, x_max - x0), (-dy0, y0 - y_min), (dy0, y_max - y0)] {
            if p == 0.0 {
                if q < 0.0 {
                    return;
                }
            } else {
                let r = q / p;
                if p < 0.0 {
                    if r > t1 {
                        return;
                    }
                    if r > t0 {
                        t0 = r;
                    }
                } else {
                    if r < t0 {
                        return;
                    }
                    if r < t1 {
                        t1 = r;
                    }
                }
            }
        }
        let cx0 = x0 + t0 * dx0;
        let cy0 = y0 + t0 * dy0;
        let cx1 = x0 + t1 * dx0;
        let cy1 = y0 + t1 * dy0;
        let dx = cx1 - cx0;
        let dy = cy1 - cy0;
        let schritte = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
        let ix_min = clip.x;
        let ix_max = clip.x + clip.breite - 1;
        let iy_min = clip.y;
        let iy_max = clip.y + clip.hoehe - 1;
        for s in 0..=schritte {
            if gestrichelt && (s / 5) % 2 == 1 {
                continue;
            }
            let t = s as f64 / schritte as f64;
            let px = (cx0 + dx * t).round() as i32;
            let py = (cy0 + dy * t).round() as i32;
            if px < ix_min || px > ix_max || py < iy_min || py > iy_max {
                continue;
            }
            if dicke <= 1 {
                self.punkt(px, py, farbe);
            } else {
                for oy in 0..dicke {
                    for ox in 0..dicke {
                        let qx = px + ox - dicke / 2;
                        let qy = py + oy - dicke / 2;
                        if qx >= ix_min && qx <= ix_max && qy >= iy_min && qy <= iy_max {
                            self.punkt(qx, qy, farbe);
                        }
                    }
                }
            }
        }
    }

    /// Text linksbündig zeichnen (`skala` = 1 ergibt 5×7 px je Zeichen, `skala` = 2 ergibt 10×14 px).
    pub fn text(&mut self, x: i32, y: i32, s: &str, farbe: [u8; 3], skala: i32) {
        let sc = skala.max(1);
        let schritt = 6 * sc;
        let mut cx = x;
        for ch in s.chars() {
            let glyphe = glyphe_5x7(ch);
            for (zeile, bits) in glyphe.iter().enumerate() {
                for spalte in 0..5 {
                    if (bits >> (4 - spalte)) & 1 != 0 {
                        for dy in 0..sc {
                            for dx in 0..sc {
                                self.punkt(cx + spalte * sc + dx, y + (zeile as i32) * sc + dy, farbe);
                            }
                        }
                    }
                }
            }
            cx += schritt;
        }
    }

    pub fn text_breite(s: &str, skala: i32) -> i32 {
        let sc = skala.max(1);
        let n = s.chars().count() as i32;
        if n == 0 { 0 } else { n * 6 * sc - sc }
    }

    pub fn text_rechts(&mut self, rechts_x: i32, y: i32, s: &str, farbe: [u8; 3], skala: i32) {
        let b = Self::text_breite(s, skala);
        self.text(rechts_x - b, y, s, farbe, skala);
    }

    pub fn text_mitte(&mut self, mitte_x: i32, y: i32, s: &str, farbe: [u8; 3], skala: i32) {
        let b = Self::text_breite(s, skala);
        self.text(mitte_x - b / 2, y, s, farbe, skala);
    }

    /// Text um 90° gegen den Uhrzeigersinn gedreht (für vertikale Y-Achsentitel).
    pub fn text_vertikal(&mut self, x: i32, mitte_y: i32, s: &str, farbe: [u8; 3], skala: i32) {
        let sc = skala.max(1);
        let b = Self::text_breite(s, skala);
        let mut cy = mitte_y + b / 2;
        let schritt = 6 * sc;
        for ch in s.chars() {
            let glyphe = glyphe_5x7(ch);
            for (zeile, bits) in glyphe.iter().enumerate() {
                for spalte in 0..5 {
                    if (bits >> (4 - spalte)) & 1 != 0 {
                        for dy in 0..sc {
                            for dx in 0..sc {
                                let px = x + (zeile as i32) * sc + dx;
                                let py = cy - (spalte * sc + dy);
                                self.punkt(px, py, farbe);
                            }
                        }
                    }
                }
            }
            cy -= schritt;
        }
    }

    pub fn kodieren_png(&self) -> Result<Vec<u8>, String> {
        kodieren(self.breite, self.hoehe, &self.pixel)
    }
}

/// RGB8-Puffer deterministisch als PNG-Bytes kodieren.
pub fn kodieren(breite: u32, hoehe: u32, rgb: &[u8]) -> Result<Vec<u8>, String> {
    let soll = (breite as usize) * (hoehe as usize) * 3;
    if rgb.len() != soll {
        return Err(format!("PNG: Puffer hat {} Bytes, erwartet {soll} ({breite}×{hoehe}×3)", rgb.len()));
    }
    let mut aus = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut aus, breite, hoehe);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Default);
        let mut writer = enc.write_header().map_err(|e| format!("PNG-Kopf: {e}"))?;
        writer.write_image_data(rgb).map_err(|e| format!("PNG-Daten: {e}"))?;
    }
    Ok(aus)
}

/// RGB8-Puffer direkt als PNG-Datei auf die Platte schreiben.
pub fn schreiben(pfad: &Path, breite: u32, hoehe: u32, rgb: &[u8]) -> Result<(), String> {
    let bytes = kodieren(breite, hoehe, rgb)?;
    std::fs::write(pfad, bytes).map_err(|e| format!("{}: {e}", pfad.display()))
}

/// Magma-ähnliche wahrnehmungsgerechte Farbskala (`t` in `0.0..=1.0`).
pub fn magma(t: f64) -> [u8; 3] {
    const PUNKTE: [(f64, [f64; 3]); 9] = [
        (0.000, [4.0, 4.0, 14.0]),
        (0.125, [24.0, 14.0, 62.0]),
        (0.250, [64.0, 18.0, 114.0]),
        (0.375, [114.0, 31.0, 129.0]),
        (0.500, [168.0, 50.0, 125.0]),
        (0.625, [215.0, 75.0, 102.0]),
        (0.750, [244.0, 123.0, 74.0]),
        (0.875, [254.0, 186.0, 108.0]),
        (1.000, [252.0, 253.0, 191.0]),
    ];
    let x = t.clamp(0.0, 1.0);
    for w in PUNKTE.windows(2) {
        let (t0, c0) = w[0];
        let (t1, c1) = w[1];
        if x <= t1 {
            let f = if t1 > t0 { (x - t0) / (t1 - t0) } else { 0.0 };
            return [
                (c0[0] + (c1[0] - c0[0]) * f).round().clamp(0.0, 255.0) as u8,
                (c0[1] + (c1[1] - c0[1]) * f).round().clamp(0.0, 255.0) as u8,
                (c0[2] + (c1[2] - c0[2]) * f).round().clamp(0.0, 255.0) as u8,
            ];
        }
    }
    [252, 253, 191]
}

fn hz_kurz_ascii(f: f64) -> String {
    if f >= 1000.0 {
        let k = f / 1000.0;
        if (k - k.round()).abs() < 0.05 { format!("{:.0}k", k) } else { format!("{:.1}k", k) }
    } else {
        format!("{:.0}", f)
    }
}

fn schone_ticks(lo: f64, hi: f64, ziel: usize) -> Vec<f64> {
    if !(lo.is_finite() && hi.is_finite()) || hi <= lo {
        return vec![lo];
    }
    let spanne = hi - lo;
    let roh = spanne / (ziel.max(2) as f64);
    let pot = 10f64.powf(roh.log10().floor());
    let norm = roh / pot;
    let schritt = pot * if norm <= 1.5 { 1.0 } else if norm <= 3.0 { 2.0 } else if norm <= 7.0 { 5.0 } else { 10.0 };
    let start = (lo / schritt).ceil() as i64;
    let ende = (hi / schritt).floor() as i64;
    let mut aus = Vec::new();
    for i in start..=ende {
        let v = i as f64 * schritt;
        if v >= lo - 1e-9 * spanne && v <= hi + 1e-9 * spanne {
            aus.push(if v.abs() < 1e-12 * spanne { 0.0 } else { v });
        }
    }
    if aus.is_empty() {
        aus.push(lo);
        aus.push(hi);
    }
    aus
}

fn format_tick(v: f64, spanne: f64) -> String {
    if spanne >= 100.0 {
        format!("{v:.0}")
    } else if spanne >= 5.0 {
        format!("{v:.1}")
    } else if spanne >= 0.5 {
        format!("{v:.2}")
    } else {
        format!("{v:.3}")
    }
}

/// Zeichnet ein 2D-Spektrogramm samt Titel, Achsen, Gitter und Magma-Farbbalken in `feld`.
pub fn zeichne_spektrogramm_in(l: &mut Leinwand, feld: Rechteck, spek: &Spektrogramm, titel: &str, untertitel: &str, opt: &SpektrogrammOptionen) {
    let kopf_h = if untertitel.is_empty() { 34 } else { 50 };
    let links_rand = 68;
    let rechts_rand = 82; // Platz für Farbbalken + Beschriftung
    let unten_rand = 44;
    let plot = Rechteck {
        x: feld.x + links_rand,
        y: feld.y + kopf_h,
        breite: (feld.breite - links_rand - rechts_rand).max(40),
        hoehe: (feld.hoehe - kopf_h - unten_rand).max(40),
    };

    // Titel & Untertitel
    l.text(feld.x + 16, feld.y + 10, titel, TEXT, 2);
    if !untertitel.is_empty() {
        l.text(feld.x + 16, feld.y + 30, untertitel, TEXT_LEISE, 1);
    }

    l.fuellen(plot, PANEL_HG);

    let fs = spek.abtastrate.max(1) as f64;
    let nyquist = 0.5 * fs;
    let f_max = opt.f_max_hz.unwrap_or(nyquist).min(nyquist).max(100.0);
    let f_min = match opt.skala {
        FrequenzSkala::Linear => opt.f_min_hz.clamp(0.0, f_max * 0.9),
        FrequenzSkala::Log => opt.f_min_hz.clamp(20.0, f_max * 0.5),
    };
    let db_min = opt.db_min;
    let db_max = opt.db_max.max(db_min + 1.0);

    // Frequenz-Abbildungen (y = 0 oben = f_max, y = hoehe - 1 unten = f_min)
    let py_zu_f = |py_rel: f64| -> f64 {
        let u = (1.0 - py_rel / (plot.hoehe as f64)).clamp(0.0, 1.0);
        match opt.skala {
            FrequenzSkala::Linear => f_min + u * (f_max - f_min),
            FrequenzSkala::Log => f_min * (f_max / f_min).powf(u),
        }
    };
    let f_zu_py = |f: f64| -> Option<i32> {
        if f < f_min * 0.999 || f > f_max * 1.001 {
            return None;
        }
        let u = match opt.skala {
            FrequenzSkala::Linear => (f - f_min) / (f_max - f_min),
            FrequenzSkala::Log => (f.max(f_min) / f_min).ln() / (f_max / f_min).ln(),
        };
        Some(plot.y + ((1.0 - u.clamp(0.0, 1.0)) * (plot.hoehe - 1) as f64).round() as i32)
    };

    // Zeitbereich exakt an den echten Rahmen-Mittenzeiten ausrichten (kein Randversatz)
    let t_start = spek.zeiten_s.first().copied().unwrap_or(0.0);
    let t_ende = spek.zeiten_s.last().copied().unwrap_or(t_start).max(t_start + 1e-6);
    let t_spanne = t_ende - t_start;

    // Heatmap rastern: je Achse getrennt anhand der Schrittweite pro Pixel (`<= 1.0`) zwischen
    // weicher linearer Interpolation (Upsampling) und spitzen-erhaltendem Max-Pooling (Downsampling)
    // unterscheiden — eliminiert vertikale Streifenartefakte im Tieftonbereich vollständig.
    if spek.rahmen > 0 && spek.bins > 1 {
        let bin_hz = fs / spek.fft_groesse as f64;
        let max_r = (spek.rahmen - 1) as f64;
        let max_b = (spek.bins - 1) as f64;
        let r_schritt_je_px = if plot.breite > 1 { max_r / (plot.breite - 1) as f64 } else { 0.0 };
        let upsample_r = r_schritt_je_px <= 1.0;

        for py_i in 0..plot.hoehe {
            let f_hi = py_zu_f(py_i as f64);
            let f_lo = py_zu_f((py_i + 1) as f64);
            let b_lo_f = (f_lo / bin_hz).clamp(0.0, max_b);
            let b_hi_f = (f_hi / bin_hz).clamp(0.0, max_b);
            let upsample_b = (b_hi_f - b_lo_f) <= 1.0;
            let b0 = b_lo_f.floor() as usize;
            let b1 = (b_hi_f.ceil() as usize).min(spek.bins - 1);
            let b_mid = 0.5 * (b_lo_f + b_hi_f);
            let ba = b_mid.floor() as usize;
            let bb = (ba + 1).min(spek.bins - 1);
            let fb = b_mid - ba as f64;

            for px_i in 0..plot.breite {
                let r_mid = if plot.breite > 1 { (px_i as f64 / (plot.breite - 1) as f64 * max_r).clamp(0.0, max_r) } else { 0.0 };
                let pegel = if upsample_r && upsample_b {
                    // Reine bilineare Interpolation (beide Achsen hochskaliert)
                    let ra = r_mid.floor() as usize;
                    let rb = (ra + 1).min(spek.rahmen - 1);
                    let fr = r_mid - ra as f64;
                    let p00 = spek.pegel_bei(ra, ba);
                    let p01 = spek.pegel_bei(ra, bb);
                    let p10 = spek.pegel_bei(rb, ba);
                    let p11 = spek.pegel_bei(rb, bb);
                    let p0 = p00 + (p01 - p00) * fb;
                    let p1 = p10 + (p11 - p10) * fb;
                    p0 + (p1 - p0) * fr
                } else if upsample_r {
                    // Zeit hochskaliert (linear), Frequenz herunterskaliert (Max-Pooling über b0..=b1)
                    let ra = r_mid.floor() as usize;
                    let rb = (ra + 1).min(spek.rahmen - 1);
                    let fr = r_mid - ra as f64;
                    let mut ma = f64::NEG_INFINITY;
                    let mut mb = f64::NEG_INFINITY;
                    let bas_a = ra * spek.bins;
                    let bas_b = rb * spek.bins;
                    for b in b0..=b1 {
                        ma = ma.max(spek.pegel_db[bas_a + b]);
                        mb = mb.max(spek.pegel_db[bas_b + b]);
                    }
                    ma + (mb - ma) * fr
                } else if upsample_b {
                    // Zeit herunterskaliert (Max-Pooling), Frequenz hochskaliert (linear über ba..bb)
                    let r0 = ((px_i as f64 - 0.5) * r_schritt_je_px).floor().max(0.0) as usize;
                    let r1 = (((px_i as f64 + 0.5) * r_schritt_je_px).ceil().max(0.0) as usize).min(spek.rahmen - 1).max(r0);
                    let mut m = f64::NEG_INFINITY;
                    for r in r0..=r1 {
                        let p = spek.pegel_bei(r, ba) + (spek.pegel_bei(r, bb) - spek.pegel_bei(r, ba)) * fb;
                        if p > m {
                            m = p;
                        }
                    }
                    m
                } else {
                    // Beide Achsen herunterskaliert: spitzen-erhaltendes Max-Pooling (Aliasing-Linien bleiben scharf!)
                    let r0 = ((px_i as f64 - 0.5) * r_schritt_je_px).floor().max(0.0) as usize;
                    let r1 = (((px_i as f64 + 0.5) * r_schritt_je_px).ceil().max(0.0) as usize).min(spek.rahmen - 1).max(r0);
                    let mut m = f64::NEG_INFINITY;
                    for r in r0..=r1 {
                        let basis = r * spek.bins;
                        for b in b0..=b1 {
                            let v = spek.pegel_db[basis + b];
                            if v > m {
                                m = v;
                            }
                        }
                    }
                    m
                };
                let t = (pegel - db_min) / (db_max - db_min);
                l.punkt(plot.x + px_i, plot.y + py_i, magma(t));
            }
        }
    }

    // Y-Achse (Frequenz-Ticks & zartes Gitter)
    let f_ticks: Vec<f64> = match opt.skala {
        FrequenzSkala::Log => [20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0, 40_000.0]
            .into_iter()
            .filter(|&f| f >= f_min * 0.99 && f <= f_max * 1.01)
            .collect(),
        FrequenzSkala::Linear => schone_ticks(f_min, f_max, 6),
    };
    for &f in &f_ticks {
        if let Some(py) = f_zu_py(f) {
            if py > plot.y + 2 && py < plot.y + plot.hoehe - 2 {
                for x in (plot.x..plot.x + plot.breite).step_by(6) {
                    l.punkt_alpha(x, py, [255, 255, 255], 0.16);
                }
            }
            l.hlinie(plot.x - 4, plot.x - 1, py, RAHMEN, false);
            l.text_rechts(plot.x - 7, py - 3, &hz_kurz_ascii(f), TEXT_LEISE, 1);
        }
    }
    l.text_vertikal(feld.x + 12, plot.y + plot.hoehe / 2, "Frequenz (Hz)", TEXT_LEISE, 1);

    // X-Achse (Zeit-Ticks exakt auf Rahmen-Mittenzeiten abgebildet)
    for t in schone_ticks(t_start, t_ende, 7) {
        let u = ((t - t_start) / t_spanne).clamp(0.0, 1.0);
        let px = plot.x + (u * (plot.breite - 1) as f64).round() as i32;
        if px > plot.x + 2 && px < plot.x + plot.breite - 2 {
            for y in (plot.y..plot.y + plot.hoehe).step_by(6) {
                l.punkt_alpha(px, y, [255, 255, 255], 0.14);
            }
        }
        l.vlinie(px, plot.y + plot.hoehe, plot.y + plot.hoehe + 4, RAHMEN, false);
        l.text_mitte(px, plot.y + plot.hoehe + 8, &format_tick(t, t_spanne), TEXT_LEISE, 1);
    }
    l.text_mitte(plot.x + plot.breite / 2, plot.y + plot.hoehe + 24, "Zeit (s)", TEXT_LEISE, 1);

    l.rahmen(plot, RAHMEN);

    // Farbbalken rechts
    let cb = Rechteck { x: plot.x + plot.breite + 14, y: plot.y, breite: 16, hoehe: plot.hoehe };
    for py_i in 0..cb.hoehe {
        let u = 1.0 - py_i as f64 / (cb.hoehe - 1).max(1) as f64;
        let farbe = magma(u);
        for px_i in 0..cb.breite {
            l.punkt(cb.x + px_i, cb.y + py_i, farbe);
        }
    }
    l.rahmen(cb, RAHMEN);
    for db_tick in schone_ticks(db_min, db_max, 6) {
        let u = ((db_tick - db_min) / (db_max - db_min)).clamp(0.0, 1.0);
        let py = cb.y + ((1.0 - u) * (cb.hoehe - 1) as f64).round() as i32;
        l.hlinie(cb.x + cb.breite, cb.x + cb.breite + 3, py, RAHMEN, false);
        l.text(cb.x + cb.breite + 6, py - 3, &format!("{db_tick:.0}"), TEXT_LEISE, 1);
    }
    l.text(cb.x - 4, cb.y - 12, "dBFS", TEXT_LEISE, 1);
}

/// Erzeugt ein fertiges 2D-Spektrogramm-PNG (`960 × 540` px).
pub fn spektrogramm_png(spek: &Spektrogramm, titel: &str, untertitel: &str, opt: &SpektrogrammOptionen) -> Result<Vec<u8>, String> {
    let (b, h) = (960u32, 540u32);
    let mut l = Leinwand::neu(b, h, HG);
    zeichne_spektrogramm_in(&mut l, Rechteck { x: 0, y: 0, breite: b as i32, hoehe: h as i32 }, spek, titel, untertitel, opt);
    l.kodieren_png()
}

/// Eine 1D-Kurve für [`kurven_png`].
#[derive(Clone, Debug)]
pub struct KurvenLinie {
    pub name: String,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub farbe: [u8; 3],
    pub gestrichelt: bool,
}

/// Gestrichelte horizontale Hilfslinie (z. B. −5 dB / −25 dB / −35 dB bei EDC).
#[derive(Clone, Debug)]
pub struct Hilfslinie {
    pub y: f64,
    pub beschriftung: String,
    pub farbe: [u8; 3],
}

/// Darstellungseinstellungen für 1D-Kurvenplots.
#[derive(Clone, Debug)]
pub struct KurvenPlotOptionen {
    pub titel: String,
    pub untertitel: String,
    pub x_titel: String,
    pub y_titel: String,
    pub x_log: bool,
    pub x_bereich: Option<(f64, f64)>,
    pub y_bereich: Option<(f64, f64)>,
    pub hilfslinien: Vec<Hilfslinie>,
    pub breite: u32,
    pub hoehe: u32,
}

impl Default for KurvenPlotOptionen {
    fn default() -> Self {
        Self {
            titel: String::new(),
            untertitel: String::new(),
            x_titel: String::new(),
            y_titel: String::new(),
            x_log: false,
            x_bereich: None,
            y_bereich: None,
            hilfslinien: Vec::new(),
            breite: 960,
            hoehe: 500,
        }
    }
}

/// Zeichnet 1D-Kurven samt Achsen, Gitter, Hilfslinien und Legende in `feld`.
pub fn zeichne_kurven_in(l: &mut Leinwand, feld: Rechteck, linien: &[KurvenLinie], opt: &KurvenPlotOptionen) {
    let kopf_h = if opt.untertitel.is_empty() { 34 } else { 50 };
    let links_rand = 72;
    let rechts_rand = 24;
    let unten_rand = 46;
    let plot = Rechteck {
        x: feld.x + links_rand,
        y: feld.y + kopf_h,
        breite: (feld.breite - links_rand - rechts_rand).max(40),
        hoehe: (feld.hoehe - kopf_h - unten_rand).max(40),
    };

    l.text(feld.x + 16, feld.y + 10, &opt.titel, TEXT, 2);
    if !opt.untertitel.is_empty() {
        l.text(feld.x + 16, feld.y + 30, &opt.untertitel, TEXT_LEISE, 1);
    }

    l.fuellen(plot, PANEL_HG);

    let (mut x_lo, mut x_hi) = opt.x_bereich.unwrap_or((f64::INFINITY, f64::NEG_INFINITY));
    let (mut y_lo, mut y_hi) = opt.y_bereich.unwrap_or((f64::INFINITY, f64::NEG_INFINITY));
    if opt.x_bereich.is_none() {
        for kl in linien {
            for &x in &kl.x {
                if x.is_finite() && (!opt.x_log || x > 0.0) {
                    x_lo = x_lo.min(x);
                    x_hi = x_hi.max(x);
                }
            }
        }
    }
    if opt.y_bereich.is_none() {
        for kl in linien {
            for &y in &kl.y {
                if y.is_finite() {
                    y_lo = y_lo.min(y);
                    y_hi = y_hi.max(y);
                }
            }
        }
    }
    if !x_lo.is_finite() || !x_hi.is_finite() || x_hi <= x_lo {
        x_lo = if opt.x_log { 20.0 } else { 0.0 };
        x_hi = if opt.x_log { 20_000.0 } else { 1.0 };
    }
    if !y_lo.is_finite() || !y_hi.is_finite() || y_hi <= y_lo {
        y_lo = -60.0;
        y_hi = 0.0;
    }

    let x_zu_px = |x: f64| -> f64 {
        let u = if opt.x_log {
            (x.max(x_lo) / x_lo).ln() / (x_hi / x_lo).ln()
        } else {
            (x - x_lo) / (x_hi - x_lo)
        };
        plot.x as f64 + u * (plot.breite - 1) as f64
    };
    let y_zu_py = |y: f64| -> f64 {
        let u = (y - y_lo) / (y_hi - y_lo);
        plot.y as f64 + (1.0 - u) * (plot.hoehe - 1) as f64
    };

    // Gitter & Ticks
    let y_spanne = y_hi - y_lo;
    for yt in schone_ticks(y_lo, y_hi, 7) {
        let py = y_zu_py(yt).round() as i32;
        if py >= plot.y && py < plot.y + plot.hoehe {
            l.hlinie(plot.x + 1, plot.x + plot.breite - 2, py, GITTER, false);
            l.hlinie(plot.x - 4, plot.x - 1, py, RAHMEN, false);
            l.text_rechts(plot.x - 7, py - 3, &format_tick(yt, y_spanne), TEXT_LEISE, 1);
        }
    }
    let x_spanne = x_hi - x_lo;
    let x_ticks: Vec<f64> = if opt.x_log {
        [20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0]
            .into_iter()
            .filter(|&f| f >= x_lo * 0.99 && f <= x_hi * 1.01)
            .collect()
    } else {
        schone_ticks(x_lo, x_hi, 8)
    };
    for &xt in &x_ticks {
        let px = x_zu_px(xt).round() as i32;
        if px >= plot.x && px < plot.x + plot.breite {
            l.vlinie(px, plot.y + 1, plot.y + plot.hoehe - 2, GITTER, false);
            l.vlinie(px, plot.y + plot.hoehe, plot.y + plot.hoehe + 4, RAHMEN, false);
            let txt = if opt.x_log { hz_kurz_ascii(xt) } else { format_tick(xt, x_spanne) };
            l.text_mitte(px, plot.y + plot.hoehe + 8, &txt, TEXT_LEISE, 1);
        }
    }

    // Horizontale Hilfslinien
    for h in &opt.hilfslinien {
        let py = y_zu_py(h.y).round() as i32;
        if py > plot.y + 1 && py < plot.y + plot.hoehe - 1 {
            l.hlinie(plot.x + 1, plot.x + plot.breite - 2, py, h.farbe, true);
            if !h.beschriftung.is_empty() {
                l.text(plot.x + 6, py - 10, &h.beschriftung, h.farbe, 1);
            }
        }
    }

    // Kurven zeichnen
    for kl in linien {
        let n = kl.x.len().min(kl.y.len());
        if n < 2 {
            continue;
        }
        // Auf maximal 2× Plotbreite ausdünnen (bei langen Zeitreihen), damit Linien sauber und schnell bleiben
        let schritt = (n / (plot.breite as usize * 2)).max(1);
        let mut prev: Option<(f64, f64)> = None;
        let mut i = 0usize;
        while i < n {
            let (xv, yv) = (kl.x[i], kl.y[i]);
            if xv.is_finite() && yv.is_finite() && (!opt.x_log || xv > 0.0) {
                let p = (x_zu_px(xv), y_zu_py(yv));
                if let Some((px0, py0)) = prev {
                    l.linie_clip(px0, py0, p.0, p.1, plot, kl.farbe, 2, kl.gestrichelt);
                }
                prev = Some(p);
            } else {
                prev = None;
            }
            if i + schritt >= n && i != n - 1 {
                i = n - 1;
            } else {
                i += schritt;
            }
        }
    }

    l.rahmen(plot, RAHMEN);
    l.text_mitte(plot.x + plot.breite / 2, plot.y + plot.hoehe + 26, &opt.x_titel, TEXT_LEISE, 1);
    l.text_vertikal(feld.x + 12, plot.y + plot.hoehe / 2, &opt.y_titel, TEXT_LEISE, 1);

    // Legende rechts oben im Plot
    let mit_namen: Vec<&KurvenLinie> = linien.iter().filter(|k| !k.name.is_empty()).collect();
    if !mit_namen.is_empty() {
        let max_b = mit_namen.iter().map(|k| Leinwand::text_breite(&k.name, 1)).max().unwrap_or(40);
        let leg_w = max_b + 36;
        let leg_h = (mit_namen.len() as i32) * 14 + 10;
        let leg = Rechteck { x: plot.x + plot.breite - leg_w - 10, y: plot.y + 10, breite: leg_w, hoehe: leg_h };
        l.fuellen(leg, [18, 21, 28]);
        l.rahmen(leg, RAHMEN);
        for (i, kl) in mit_namen.iter().enumerate() {
            let ly = leg.y + 8 + (i as i32) * 14;
            l.hlinie(leg.x + 8, leg.x + 24, ly + 3, kl.farbe, kl.gestrichelt);
            l.hlinie(leg.x + 8, leg.x + 24, ly + 4, kl.farbe, kl.gestrichelt);
            l.text(leg.x + 28, ly, &kl.name, TEXT, 1);
        }
    }
}

/// Erzeugt ein fertiges 1D-Kurven-PNG.
pub fn kurven_png(linien: &[KurvenLinie], opt: &KurvenPlotOptionen) -> Result<Vec<u8>, String> {
    let mut l = Leinwand::neu(opt.breite, opt.hoehe, HG);
    zeichne_kurven_in(&mut l, Rechteck { x: 0, y: 0, breite: opt.breite as i32, hoehe: opt.hoehe as i32 }, linien, opt);
    l.kodieren_png()
}

/// Erzeugt ein EDC/RT60-PNG (ISO 3382) mit Breitband + Schlüssel-Oktavbändern und −5/−25/−35 dB Linien.
pub fn edc_png(edc: &crate::ergebnis::Edc, titel: &str) -> Result<Vec<u8>, String> {
    let fmt_opt = |v: Option<f64>| v.map(|x| format!("{x:.2}s")).unwrap_or_else(|| "-".into());
    let mut untertitel = format!(
        "ISO 3382 | fs={} Hz | Breitband T20={} T30={}",
        edc.abtastrate,
        fmt_opt(edc.breit.t20_s),
        fmt_opt(edc.breit.t30_s),
    );
    if let Some(edt) = edc.breit.edt_s {
        untertitel.push_str(&format!(" EDT={edt:.2}s"));
    }
    let mut linien = vec![KurvenLinie {
        name: format!("Breitband (T30={})", fmt_opt(edc.breit.t30_s.or(edc.breit.t20_s))),
        x: edc.kurve.zeit_s.clone(),
        y: edc.kurve.pegel_db.clone(),
        farbe: FARBE_WEISS,
        gestrichelt: false,
    }];
    let auswahl: [(f64, &str, [u8; 3]); 5] = [
        (125.0, "125 Hz", FARBE_CYAN),
        (500.0, "500 Hz", FARBE_GRUEN),
        (1000.0, "1 kHz", FARBE_GELB),
        (4000.0, "4 kHz", FARBE_ORANGE),
        (8000.0, "8 kHz", FARBE_MAGENTA),
    ];
    for (fc, label, farbe) in auswahl {
        if let Some(b) = edc.baender.iter().find(|b| (b.mitte_hz - fc).abs() < 1.0) {
            let rt = b.schaetzung.t30_s.or(b.schaetzung.t20_s);
            linien.push(KurvenLinie {
                name: format!("{label} ({})", fmt_opt(rt)),
                x: b.kurve.zeit_s.clone(),
                y: b.kurve.pegel_db.clone(),
                farbe,
                gestrichelt: false,
            });
        }
    }
    let opt = KurvenPlotOptionen {
        titel: titel.to_string(),
        untertitel,
        x_titel: "Zeit (s)".into(),
        y_titel: "EDC (dB)".into(),
        x_log: false,
        x_bereich: Some((0.0, edc.dauer_s.max(0.05))),
        y_bereich: Some((-65.0, 2.0)),
        hilfslinien: vec![
            Hilfslinie { y: -5.0, beschriftung: "-5 dB".into(), farbe: [110, 125, 150] },
            Hilfslinie { y: -25.0, beschriftung: "-25 dB (T20)".into(), farbe: [110, 150, 130] },
            Hilfslinie { y: -35.0, beschriftung: "-35 dB (T30)".into(), farbe: [150, 125, 110] },
            Hilfslinie { y: -60.0, beschriftung: "-60 dB".into(), farbe: [130, 90, 95] },
        ],
        breite: 960,
        hoehe: 500,
    };
    kurven_png(&linien, &opt)
}

/// 5×7-Bitmap-Font (ASCII + deutsche Umlaute `ÄÖÜäöüß` + `−`, `°`, `µ`).
fn glyphe_5x7(ch: char) -> [u8; 7] {
    match ch {
        ' ' => [0, 0, 0, 0, 0, 0, 0],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        'a' => [0b00000, 0b00000, 0b01110, 0b00001, 0b01111, 0b10001, 0b01111],
        'b' => [0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b11110],
        'c' => [0b00000, 0b00000, 0b01110, 0b10000, 0b10000, 0b10001, 0b01110],
        'd' => [0b00001, 0b00001, 0b01111, 0b10001, 0b10001, 0b10001, 0b01111],
        'e' => [0b00000, 0b00000, 0b01110, 0b10001, 0b11111, 0b10000, 0b01110],
        'f' => [0b00110, 0b01001, 0b01000, 0b11100, 0b01000, 0b01000, 0b01000],
        'g' => [0b00000, 0b00000, 0b01111, 0b10001, 0b01111, 0b00001, 0b01110],
        'h' => [0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b10001],
        'i' => [0b00100, 0b00000, 0b01100, 0b00100, 0b00100, 0b00100, 0b01110],
        'j' => [0b00010, 0b00000, 0b00110, 0b00010, 0b00010, 0b10010, 0b01100],
        'k' => [0b10000, 0b10000, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010],
        'l' => [0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'm' => [0b00000, 0b00000, 0b11010, 0b10101, 0b10101, 0b10101, 0b10001],
        'n' => [0b00000, 0b00000, 0b11110, 0b10001, 0b10001, 0b10001, 0b10001],
        'o' => [0b00000, 0b00000, 0b01110, 0b10001, 0b10001, 0b10001, 0b01110],
        'p' => [0b00000, 0b00000, 0b11110, 0b10001, 0b11110, 0b10000, 0b10000],
        'q' => [0b00000, 0b00000, 0b01111, 0b10001, 0b01111, 0b00001, 0b00001],
        'r' => [0b00000, 0b00000, 0b10110, 0b11001, 0b10000, 0b10000, 0b10000],
        's' => [0b00000, 0b00000, 0b01111, 0b10000, 0b01110, 0b00001, 0b11110],
        't' => [0b01000, 0b01000, 0b11100, 0b01000, 0b01000, 0b01001, 0b00110],
        'u' => [0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b10011, 0b01101],
        'v' => [0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'w' => [0b00000, 0b00000, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010],
        'x' => [0b00000, 0b00000, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001],
        'y' => [0b00000, 0b00000, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110],
        'z' => [0b00000, 0b00000, 0b11111, 0b00010, 0b00100, 0b01000, 0b11111],
        'Ä' => [0b01010, 0b00000, 0b01110, 0b10001, 0b11111, 0b10001, 0b10001],
        'Ö' => [0b01010, 0b00000, 0b01110, 0b10001, 0b10001, 0b10001, 0b01110],
        'Ü' => [0b01010, 0b00000, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'ä' => [0b01010, 0b00000, 0b01110, 0b00001, 0b01111, 0b10001, 0b01111],
        'ö' => [0b01010, 0b00000, 0b01110, 0b10001, 0b10001, 0b10001, 0b01110],
        'ü' => [0b01010, 0b00000, 0b10001, 0b10001, 0b10001, 0b10011, 0b01101],
        'ß' => [0b01110, 0b10001, 0b10010, 0b10100, 0b10010, 0b10001, 0b10110],
        '-' | '−' | '–' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        ',' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100, 0b01000],
        ':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        ';' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b01000],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        '?' => [0b01110, 0b10001, 0b00001, 0b00110, 0b00100, 0b00000, 0b00100],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        ')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        '[' => [0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110],
        ']' => [0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110],
        '=' => [0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000],
        '<' => [0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010],
        '>' => [0b01000, 0b00100, 0b00010, 0b00001, 0b00010, 0b00100, 0b01000],
        '%' => [0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011],
        '|' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        '*' => [0b00000, 0b10101, 0b01110, 0b11111, 0b01110, 0b10101, 0b00000],
        '·' => [0b00000, 0b00000, 0b00000, 0b00100, 0b00000, 0b00000, 0b00000],
        '°' => [0b01100, 0b10010, 0b01100, 0b00000, 0b00000, 0b00000, 0b00000],
        'µ' => [0b00000, 0b10001, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000],
        '→' => [0b00000, 0b00100, 0b00010, 0b11111, 0b00010, 0b00100, 0b00000],
        '\'' | '’' => [0b00100, 0b00100, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000],
        '"' => [0b01010, 0b01010, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000],
        '×' => [0b00000, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b00000],
        _ => [0b01110, 0b10001, 0b00010, 0b00100, 0b00100, 0b00000, 0b00100],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyse::spektrogramm;

    #[test]
    fn spektrogramm_png_ist_valide_und_deterministisch() {
        let fs = 48_000u32;
        let signal: Vec<f32> = (0..24_000).map(|i| (0.5 * (2.0 * std::f64::consts::PI * 1000.0 * i as f64 / fs as f64).sin()) as f32).collect();
        let opt = SpektrogrammOptionen::linear();
        let spek = spektrogramm::berechnen(&signal, fs, &opt);
        let a = spektrogramm_png(&spek, "Test-Spektrogramm", "1 kHz Sinus", &opt).unwrap();
        let b = spektrogramm_png(&spek, "Test-Spektrogramm", "1 kHz Sinus", &opt).unwrap();
        assert_eq!(a, b, "PNG-Ausgabe muss bitgenau deterministisch sein");
        assert!(a.len() > 2000, "PNG darf nicht leer sein ({} Bytes)", a.len());
        assert_eq!(&a[..8], b"\x89PNG\r\n\x1a\n", "gültige PNG-Signatur");

        // Mit png::Decoder gegenprüfen
        let dec = png::Decoder::new(std::io::Cursor::new(&a));
        let reader = dec.read_info().unwrap();
        assert_eq!(reader.info().width, 960);
        assert_eq!(reader.info().height, 540);
    }
}
