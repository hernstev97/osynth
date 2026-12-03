//! Echter 5×7- und 3×5-LED-Dot-Matrix-Renderer für OSYNTH (A-Linie).
//!
//! Architektur für kompromisslose Leistung:
//! * Statische `[u8; 7]`- und `[u8; 5]`-Bitmap-Glyphen ohne Heap-Tabellen.
//! * Eine einzige kachelbare 16×16-Hintergrund-Textur (1 KB VRAM, 1× pro `egui::Context`
//!   erzeugt) zeichnet das gesamte ausgeschaltete LED-Raster als einen einzigen Draw-Call.
//! * Alle leuchtenden LED-Punkte (inklusive heißem Kern) eines Displays werden in genau ein
//!   `egui::Mesh` gebündelt – null Live-Blur, null eigene `request_repaint()`-Schleife.
use crate::malen;
use crate::theme;
use eframe::egui::epaint::{Mesh, Vertex};
use eframe::egui::{
    self, Align2, Color32, ColorImage, Id, Painter, Pos2, Rect, Shape, TextureFilter,
    TextureHandle, TextureOptions, TextureWrapMode, pos2, vec2,
};

/// Größe der kachelbaren unbeleuchteten LED-Zelltextur in Pixeln (16×16 RGBA = 1 KB VRAM).
pub const KACHEL_SEITE: usize = 16;
/// VRAM-Verbrauch der statischen Dot-Matrix-Hintergrundtextur in Bytes.
pub const MATRIX_KACHEL_VRAM_BYTES: usize = KACHEL_SEITE * KACHEL_SEITE * 4;

/// Offizielle OSYNTH LED-Farbrollen auf tiefschwarzem OLED-Gehäuse (`#0B0C0E`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedFarbe {
    /// Signal-Orange (`#FF5A1F`) – Fokus, BPM, aktive Band- und Peak-Werte
    Orange,
    /// Warmweiß (`#F3F0E6`) – Hauptanzeigen (Position, Zeit, Messwerte)
    Weiss,
    /// Signalrot (`#FF3B30`) – Warnung, Clip, Aufnahme, Aussetzer
    Rot,
    /// Studio-Grün (`#34C759`) – Schutz bereit, unkritischer Pegel
    Gruen,
    /// Gedimmtes Grau-Silber – ruhige Nebenwerte und Trennpunkte
    Gedimmt,
}

impl LedFarbe {
    #[inline]
    pub fn farben(self) -> (Color32, Color32) {
        match self {
            LedFarbe::Orange => (theme::DM_ORANGE, theme::DM_ORANGE_CORE),
            LedFarbe::Weiss => (theme::DM_WHITE, theme::DM_WHITE_CORE),
            LedFarbe::Rot => (theme::DM_RED, theme::DM_RED_CORE),
            LedFarbe::Gruen => (theme::DM_GREEN, theme::DM_GREEN_CORE),
            LedFarbe::Gedimmt => (theme::DM_DIM, theme::OLED_DIM),
        }
    }
}

/// Präzise 5×7-Bitmap-Glyphe: `(spaltenbreite, [7 Zeilen])`, Bit `w-1` links … Bit `0` rechts.
pub fn glyphe_5x7(ch: char) -> (u8, [u8; 7]) {
    match ch {
        ' ' => (3, [0, 0, 0, 0, 0, 0, 0]),
        '0' => (5, [0x0e, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0e]),
        '1' => (4, [0x04, 0x0c, 0x04, 0x04, 0x04, 0x04, 0x0e]),
        '2' => (5, [0x0e, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1f]),
        '3' => (5, [0x1e, 0x01, 0x01, 0x0e, 0x01, 0x01, 0x1e]),
        '4' => (5, [0x02, 0x06, 0x0a, 0x12, 0x1f, 0x02, 0x02]),
        '5' => (5, [0x1f, 0x10, 0x1e, 0x01, 0x01, 0x11, 0x0e]),
        '6' => (5, [0x0e, 0x10, 0x1e, 0x11, 0x11, 0x11, 0x0e]),
        '7' => (5, [0x1f, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08]),
        '8' => (5, [0x0e, 0x11, 0x11, 0x0e, 0x11, 0x11, 0x0e]),
        '9' => (5, [0x0e, 0x11, 0x11, 0x0f, 0x01, 0x02, 0x1c]),
        'A' => (5, [0x0e, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11]),
        'B' => (5, [0x1e, 0x11, 0x11, 0x1e, 0x11, 0x11, 0x1e]),
        'C' => (5, [0x0e, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0e]),
        'D' => (5, [0x1c, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1c]),
        'E' => (5, [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x1f]),
        'F' => (5, [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10]),
        'G' => (5, [0x0e, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0f]),
        'H' => (5, [0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11]),
        'I' => (3, [0x07, 0x02, 0x02, 0x02, 0x02, 0x02, 0x07]),
        'J' => (5, [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0c]),
        'K' => (5, [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11]),
        'L' => (5, [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1f]),
        'M' => (5, [0x11, 0x1b, 0x15, 0x15, 0x11, 0x11, 0x11]),
        'N' => (5, [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11]),
        'O' => (5, [0x0e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e]),
        'P' => (5, [0x1e, 0x11, 0x11, 0x1e, 0x10, 0x10, 0x10]),
        'Q' => (5, [0x0e, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0d]),
        'R' => (5, [0x1e, 0x11, 0x11, 0x1e, 0x14, 0x12, 0x11]),
        'S' => (5, [0x0f, 0x10, 0x10, 0x0e, 0x01, 0x01, 0x1e]),
        'T' => (5, [0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04]),
        'U' => (5, [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e]),
        'V' => (5, [0x11, 0x11, 0x11, 0x11, 0x11, 0x0a, 0x04]),
        'W' => (5, [0x11, 0x11, 0x11, 0x15, 0x15, 0x1b, 0x11]),
        'X' => (5, [0x11, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0x11]),
        'Y' => (5, [0x11, 0x11, 0x0a, 0x04, 0x04, 0x04, 0x04]),
        'Z' => (5, [0x1f, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1f]),
        'Ä' | 'ä' => (5, [0x0a, 0x00, 0x0e, 0x11, 0x1f, 0x11, 0x11]),
        'Ö' | 'ö' => (5, [0x0a, 0x00, 0x0e, 0x11, 0x11, 0x11, 0x0e]),
        'Ü' | 'ü' => (5, [0x0a, 0x00, 0x11, 0x11, 0x11, 0x11, 0x0e]),
        'ß' => (5, [0x0e, 0x11, 0x12, 0x16, 0x11, 0x11, 0x16]),
        '.' => (2, [0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x03]),
        ',' => (2, [0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02]),
        ':' => (2, [0x00, 0x03, 0x03, 0x00, 0x03, 0x03, 0x00]),
        '-' | '−' | '–' => (4, [0x00, 0x00, 0x00, 0x0f, 0x00, 0x00, 0x00]),
        '+' => (5, [0x00, 0x04, 0x04, 0x1f, 0x04, 0x04, 0x00]),
        '/' => (4, [0x01, 0x01, 0x02, 0x04, 0x04, 0x08, 0x08]),
        '%' => (5, [0x19, 0x19, 0x02, 0x04, 0x08, 0x13, 0x13]),
        '·' => (2, [0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00]),
        '×' => (5, [0x00, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0x00]),
        '(' => (3, [0x01, 0x02, 0x04, 0x04, 0x04, 0x02, 0x01]),
        ')' => (3, [0x04, 0x02, 0x01, 0x01, 0x01, 0x02, 0x04]),
        '|' => (1, [0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01]),
        '>' => (4, [0x08, 0x04, 0x02, 0x01, 0x02, 0x04, 0x08]),
        '<' => (4, [0x01, 0x02, 0x04, 0x08, 0x04, 0x02, 0x01]),
        '→' => (5, [0x00, 0x04, 0x02, 0x1f, 0x02, 0x04, 0x00]),
        '∞' => (5, [0x00, 0x00, 0x0a, 0x15, 0x0a, 0x00, 0x00]),
        '#' | '♯' => (5, [0x0a, 0x1f, 0x0a, 0x0a, 0x1f, 0x0a, 0x00]),
        '♭' => (4, [0x08, 0x08, 0x08, 0x0e, 0x09, 0x09, 0x0e]),
        'd' => (5, [0x01, 0x01, 0x0d, 0x13, 0x11, 0x13, 0x0d]),
        'k' => (4, [0x08, 0x08, 0x09, 0x0a, 0x0c, 0x0a, 0x09]),
        'z' => (4, [0x00, 0x00, 0x0f, 0x02, 0x04, 0x08, 0x0f]),
        's' => (4, [0x00, 0x00, 0x07, 0x08, 0x06, 0x01, 0x0e]),
        'm' => (5, [0x00, 0x00, 0x1a, 0x15, 0x15, 0x15, 0x11]),
        c if c.is_ascii_lowercase() => glyphe_5x7(c.to_ascii_uppercase()),
        _ => (3, [0, 0, 0, 0, 0, 0, 0]),
    }
}

/// Kompakte 3×5-Bitmap-Glyphe für sehr enge Nebenanzeigen.
pub fn glyphe_3x5(ch: char) -> (u8, [u8; 5]) {
    match ch {
        ' ' => (2, [0, 0, 0, 0, 0]),
        '0' => (3, [0x7, 0x5, 0x5, 0x5, 0x7]),
        '1' => (3, [0x2, 0x6, 0x2, 0x2, 0x7]),
        '2' => (3, [0x7, 0x1, 0x7, 0x4, 0x7]),
        '3' => (3, [0x7, 0x1, 0x7, 0x1, 0x7]),
        '4' => (3, [0x5, 0x5, 0x7, 0x1, 0x1]),
        '5' => (3, [0x7, 0x4, 0x7, 0x1, 0x7]),
        '6' => (3, [0x7, 0x4, 0x7, 0x5, 0x7]),
        '7' => (3, [0x7, 0x1, 0x2, 0x2, 0x2]),
        '8' => (3, [0x7, 0x5, 0x7, 0x5, 0x7]),
        '9' => (3, [0x7, 0x5, 0x7, 0x1, 0x7]),
        'A' => (3, [0x2, 0x5, 0x7, 0x5, 0x5]),
        'B' => (3, [0x6, 0x5, 0x6, 0x5, 0x6]),
        'C' => (3, [0x3, 0x4, 0x4, 0x4, 0x3]),
        'D' => (3, [0x6, 0x5, 0x5, 0x5, 0x6]),
        'E' => (3, [0x7, 0x4, 0x6, 0x4, 0x7]),
        'F' => (3, [0x7, 0x4, 0x6, 0x4, 0x4]),
        'G' => (3, [0x3, 0x4, 0x5, 0x5, 0x3]),
        'H' => (3, [0x5, 0x5, 0x7, 0x5, 0x5]),
        'I' => (3, [0x7, 0x2, 0x2, 0x2, 0x7]),
        'J' => (3, [0x1, 0x1, 0x1, 0x5, 0x7]),
        'K' => (3, [0x5, 0x5, 0x6, 0x5, 0x5]),
        'L' => (3, [0x4, 0x4, 0x4, 0x4, 0x7]),
        'M' => (5, [0x11, 0x1b, 0x15, 0x11, 0x11]),
        'N' => (4, [0x9, 0xd, 0xb, 0x9, 0x9]),
        'O' => (3, [0x7, 0x5, 0x5, 0x5, 0x7]),
        'P' => (3, [0x7, 0x5, 0x7, 0x4, 0x4]),
        'Q' => (4, [0x6, 0x9, 0x9, 0xb, 0x7]),
        'R' => (3, [0x6, 0x5, 0x6, 0x5, 0x5]),
        'S' => (3, [0x3, 0x4, 0x2, 0x1, 0x6]),
        'T' => (3, [0x7, 0x2, 0x2, 0x2, 0x2]),
        'U' => (3, [0x5, 0x5, 0x5, 0x5, 0x7]),
        'V' => (3, [0x5, 0x5, 0x5, 0x5, 0x2]),
        'W' => (5, [0x11, 0x11, 0x15, 0x1b, 0x11]),
        'X' => (3, [0x5, 0x5, 0x2, 0x5, 0x5]),
        'Y' => (3, [0x5, 0x5, 0x2, 0x2, 0x2]),
        'Z' => (3, [0x7, 0x1, 0x2, 0x4, 0x7]),
        'Ä' | 'ä' => (3, [0x5, 0x2, 0x5, 0x7, 0x5]),
        'Ö' | 'ö' => (3, [0x5, 0x0, 0x7, 0x5, 0x7]),
        'Ü' | 'ü' => (3, [0x5, 0x0, 0x5, 0x5, 0x7]),
        '.' => (1, [0, 0, 0, 0, 1]),
        ',' => (1, [0, 0, 0, 1, 1]),
        ':' => (1, [0, 1, 0, 1, 0]),
        '-' | '−' | '–' => (3, [0, 0, 0x7, 0, 0]),
        '+' => (3, [0, 0x2, 0x7, 0x2, 0]),
        '/' => (3, [0x1, 0x1, 0x2, 0x4, 0x4]),
        '%' => (3, [0x5, 0x1, 0x2, 0x4, 0x5]),
        '·' => (1, [0, 0, 0x1, 0, 0]),
        'd' => (3, [0x1, 0x1, 0x7, 0x5, 0x7]),
        c if c.is_ascii_lowercase() => glyphe_3x5(c.to_ascii_uppercase()),
        _ => (2, [0, 0, 0, 0, 0]),
    }
}

/// Breite eines Texts in LED-Matrix-Spalten.
pub fn text_spalten(text: &str, klein: bool) -> usize {
    let mut spalten = 0usize;
    let mut anzahl = 0usize;
    for ch in text.chars() {
        let w = if klein { glyphe_3x5(ch).0 } else { glyphe_5x7(ch).0 } as usize;
        if anzahl > 0 {
            spalten += 1;
        }
        spalten += w;
        anzahl += 1;
    }
    spalten
}

/// Pixelbreite eines Texts bei gegebenem Zellabstand `pitch`.
pub fn text_breite_px(text: &str, pitch: f32, klein: bool) -> f32 {
    text_breite_raster(text, pitch, dot_groesse(pitch), klein)
}

/// Exakte Breite eines Texts für ein bereits eingerastetes `(pitch, dot)`-Raster.
#[inline]
pub fn text_breite_raster(text: &str, pitch: f32, dot: f32, klein: bool) -> f32 {
    let cols = text_spalten(text, klein);
    if cols == 0 {
        0.0
    } else {
        (cols - 1) as f32 * pitch + dot
    }
}

/// Pixelhöhe einer Zeile (7 Zeilen für 5×7, 5 Zeilen für 3×5).
#[inline]
pub fn zeilen_hoehe_px(pitch: f32, klein: bool) -> f32 {
    zeilen_hoehe_raster(pitch, dot_groesse(pitch), klein)
}

#[inline]
fn zeilen_hoehe_raster(pitch: f32, dot: f32, klein: bool) -> f32 {
    let zeilen = if klein { 5.0 } else { 7.0 };
    (zeilen - 1.0) * pitch + dot
}

#[inline]
fn dot_groesse(pitch: f32) -> f32 {
    (pitch * 0.66).max(1.15)
}

/// Quantisiert Zellabstand (`pitch`) und Punktgröße (`dot`) auf exakte ganzzahlige
/// physische Gerätepixel (`ppp = pixels_per_point`). So bleiben alle LED-Punkte auch bei
/// krummer Skalierung (z. B. 1,7× auf DP-2) gleich groß, gestochen scharf und ohne Moiré.
#[inline]
pub fn raster_einrasten(pitch: f32, ppp: f32) -> (f32, f32) {
    let (pitch_px, dot_px) = raster_px(pitch, ppp);
    let ppp = ppp.max(0.5);
    (pitch_px as f32 / ppp, dot_px as f32 / ppp)
}

#[inline]
fn raster_px(pitch: f32, ppp: f32) -> (usize, usize) {
    let ppp = ppp.max(0.5);
    let pitch_px = (pitch * ppp).round().clamp(2.0, 24.0) as usize;
    let dot_px = if pitch_px <= 2 {
        1
    } else {
        ((pitch_px as f32 * 0.66).round() as usize).clamp(1, pitch_px - 1)
    };
    (pitch_px, dot_px)
}

/// Kachelbare 16×16-Textur einer einzelnen ausgeschalteten LED-Zelle (1× pro Context erzeugt).
pub fn hintergrund_textur(ctx: &egui::Context) -> TextureHandle {
    let id = Id::unique("osynth-dotmatrix-kachel-v1");
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return t;
    }
    let bg = theme::oled();
    let dot = theme::DM_OFF;
    let mut pixels = vec![bg; KACHEL_SEITE * KACHEL_SEITE];
    // Zentriertes leicht abgerundetes LED-Quadrat (Squircle) innerhalb der 16×16-Zelle
    for y in 0..KACHEL_SEITE {
        for x in 0..KACHEL_SEITE {
            let nx = ((x as f32 + 0.5) / KACHEL_SEITE as f32 - 0.5).abs() * 2.0;
            let ny = ((y as f32 + 0.5) / KACHEL_SEITE as f32 - 0.5).abs() * 2.0;
            // Squircle p=4 mit Radius 0.72 → scharfes, authentisches LED-Raster ohne Unschärfe
            let d = (nx.powi(4) + ny.powi(4)).powf(0.25);
            if d <= 0.72 {
                pixels[y * KACHEL_SEITE + x] = dot;
            }
        }
    }
    let img = ColorImage::new([KACHEL_SEITE, KACHEL_SEITE], pixels);
    let opts = TextureOptions {
        magnification: TextureFilter::Linear,
        minification: TextureFilter::Linear,
        wrap_mode: TextureWrapMode::Repeat,
        mipmap_mode: None,
    };
    let handle = ctx.load_texture("osynth-dotmatrix-kachel", img, opts);
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    handle
}

/// Pixelgenaue Nearest-Repeat-Kachel (`pitch_px × pitch_px`, z. B. 4×4 = 64 Bytes VRAM),
/// sodass unbeleuchtete Hintergrund-LEDs exakt phasengleich auf demselben physischen
/// Pixelraster sitzen wie die leuchtenden LED-Quads (0 Moiré bei 1,0×, 1,7×, 2,0×).
fn hintergrund_textur_raster(ctx: &egui::Context, pitch_px: usize, dot_px: usize) -> TextureHandle {
    let id = Id::unique(("osynth-dotmatrix-raster-v2", pitch_px, dot_px));
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return t;
    }
    let bg = theme::oled();
    let dot = theme::DM_OFF;
    let mut pixels = vec![bg; pitch_px * pitch_px];
    for y in 0..dot_px.min(pitch_px) {
        for x in 0..dot_px.min(pitch_px) {
            pixels[y * pitch_px + x] = dot;
        }
    }
    let img = ColorImage::new([pitch_px, pitch_px], pixels);
    let opts = TextureOptions {
        magnification: TextureFilter::Nearest,
        minification: TextureFilter::Nearest,
        wrap_mode: TextureWrapMode::Repeat,
        mipmap_mode: None,
    };
    let handle = ctx.load_texture(format!("osynth-dm-raster-{pitch_px}x{dot_px}"), img, opts);
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    handle
}

/// Zeichnet ein eingelassenes OLED-/Dot-Matrix-Gehäuse mit gekacheltem unbeleuchtetem LED-Raster
/// (genau 1 Textur-Quad) und feiner 1-px-Fassung. Gibt das nutzbare Innenrechteck zurück.
pub fn fassung(p: &Painter, ctx: &egui::Context, rect: Rect, pitch: f32) -> Rect {
    let ppp = p.pixels_per_point();
    let r = malen::px_rect(rect, ppp);
    // Tiefschwarzes OLED-Gehäuse (in Nacht-Alu wie Alu-Hell immer #0B0C0E)
    p.rect_filled(r, theme::ecke_m(), theme::oled());
    let innen = malen::px_rect(r.shrink(theme::linie(ppp)), ppp);
    if innen.width() > 2.0 && innen.height() > 2.0 && pitch > 0.5 {
        let (pitch_px, dot_px) = raster_px(pitch, ppp);
        let pitch_q = pitch_px as f32 / ppp.max(0.5);
        let tex = hintergrund_textur_raster(ctx, pitch_px, dot_px);
        let u_max = innen.width() / pitch_q;
        let v_max = innen.height() / pitch_q;
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(u_max, v_max));
        p.image(tex.id(), innen, uv, theme::WEISS);
    }
    // Feiner oberer Glas-Reflex (1 Gerätepixel)
    malen::hlinie(p, innen.min.x + 1.0, innen.max.x - 1.0, innen.min.y + theme::linie(ppp), theme::OLED_GLAS);
    // Präzise 1-px-Display-Fassung
    malen::rahmen(p, r, theme::RADIUS_M, theme::oled_bezel());
    innen
}

/// Bündelt alle leuchtenden LED-Punkte eines Displays in genau einem `egui::Mesh` (1 Draw-Call).
pub struct MatrixPinsel {
    clip: Rect,
    anker: Pos2,
    ppp: f32,
    pitch: f32,
    dot: f32,
    dot_px: usize,
    mesh: Mesh,
}

impl MatrixPinsel {
    pub fn neu(clip: Rect, pitch: f32) -> Self {
        Self::mit_ppp(clip, pitch, 1.0)
    }

    /// Erzeugt einen physisch pixelgerasteten Pinsel passend zum `Painter` (inkl. 1,7× DP-2).
    pub fn fuer_painter(p: &Painter, raster_innen: Rect, pitch: f32) -> Self {
        Self::mit_ppp(raster_innen, pitch, p.pixels_per_point())
    }

    /// Erzeugt einen Pinsel mit explizitem `pixels_per_point` (für Tests und benutzerdefinierte Skalierung).
    pub fn mit_ppp(raster_innen: Rect, pitch: f32, ppp: f32) -> Self {
        let ppp = ppp.max(0.5);
        let (pitch_px, dot_px) = raster_px(pitch, ppp);
        let pitch_q = pitch_px as f32 / ppp;
        let dot_q = dot_px as f32 / ppp;
        let anker = pos2(malen::px(raster_innen.min.x, ppp), malen::px(raster_innen.min.y, ppp));
        MatrixPinsel { clip: raster_innen, anker, ppp, pitch: pitch_q, dot: dot_q, dot_px, mesh: Mesh::default() }
    }

    /// Schrankt den Zeichenbereich ein, behält aber den gemeinsamen LED-Raster-Anker bei.
    pub fn mit_clip(mut self, clip: Rect) -> Self {
        self.clip = clip;
        self
    }

    #[inline]
    fn snap_raster(&self, v: f32, base: f32) -> f32 {
        let k = ((v - base) / self.pitch).round();
        malen::px(base + k * self.pitch, self.ppp)
    }

    #[inline]
    fn quad(&mut self, r: Rect, farbe: Color32) {
        let base = self.mesh.vertices.len() as u32;
        let uv = egui::epaint::WHITE_UV;
        self.mesh.vertices.push(Vertex { pos: r.left_top(), uv, color: farbe });
        self.mesh.vertices.push(Vertex { pos: r.right_top(), uv, color: farbe });
        self.mesh.vertices.push(Vertex { pos: r.right_bottom(), uv, color: farbe });
        self.mesh.vertices.push(Vertex { pos: r.left_bottom(), uv, color: farbe });
        self.mesh.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Ein einzelner leuchtender LED-Punkt mit exakt pixelgerastetem Kern (ohne Live-Blur).
    #[inline]
    pub fn punkt(&mut self, x: f32, y: f32, farbe: LedFarbe) {
        let sx = malen::px(x, self.ppp);
        let sy = malen::px(y, self.ppp);
        let r = Rect::from_min_size(pos2(sx, sy), vec2(self.dot, self.dot));
        if !self.clip.intersects(r) {
            return;
        }
        let (fill, core) = farbe.farben();
        // Bei 1-px-Punkten (100-%-DPI) etwas heller mischen, damit die wahrgenommene Leuchtkraft
        // dem 2×2-/3×3-HiDPI-Raster (1,7× DP-2) exakt entspricht, bei 100 % Ganzpixel-Schärfe.
        let punkt_farbe = if self.dot_px == 1 && farbe != LedFarbe::Gedimmt {
            theme::mischen(fill, core, 0.45)
        } else {
            fill
        };
        let rc = r.intersect(self.clip);
        self.quad(rc, punkt_farbe);
        // Heißer Kern nur bei mindestens 3 physischen Pixeln Punktbreite, exakt zentriert auf Ganzpixeln
        if self.dot_px >= 3 {
            let kern_px = self.dot_px.saturating_sub(2).max(1);
            let versatz = ((self.dot_px - kern_px) / 2) as f32 / self.ppp;
            let k = kern_px as f32 / self.ppp;
            let kr = Rect::from_min_size(pos2(sx + versatz, sy + versatz), vec2(k, k));
            if self.clip.contains_rect(kr) {
                self.quad(kr, core);
            }
        }
    }

    /// Zeichnet Text in 5×7 (`klein = false`) oder 3×5 (`klein = true`) ins gemeinsame Mesh.
    /// Gibt die gezeichnete Breite zurück.
    pub fn text(&mut self, text: &str, pos: Pos2, anker: Align2, farbe: LedFarbe, klein: bool) -> f32 {
        let b = text_breite_raster(text, self.pitch, self.dot, klein);
        let h = zeilen_hoehe_raster(self.pitch, self.dot, klein);
        let r = anker.anchor_size(pos, vec2(b, h));
        // Exakt auf das physische LED-Zellraster einrasten (phasengleich mit Hintergrund-Kachel!)
        let mut x = self.snap_raster(r.min.x, self.anker.x);
        let y0 = self.snap_raster(r.min.y, self.anker.y);
        for ch in text.chars() {
            if klein {
                let (w, rows) = glyphe_3x5(ch);
                let shift = w.saturating_sub(1);
                for (ry, &bits) in rows.iter().enumerate() {
                    if bits == 0 {
                        continue;
                    }
                    for col in 0..w {
                        if ((bits >> (shift - col)) & 1) != 0 {
                            self.punkt(x + col as f32 * self.pitch, y0 + ry as f32 * self.pitch, farbe);
                        }
                    }
                }
                x += (w as f32 + 1.0) * self.pitch;
            } else {
                let (w, rows) = glyphe_5x7(ch);
                let shift = w.saturating_sub(1);
                for (ry, &bits) in rows.iter().enumerate() {
                    if bits == 0 {
                        continue;
                    }
                    for col in 0..w {
                        if ((bits >> (shift - col)) & 1) != 0 {
                            self.punkt(x + col as f32 * self.pitch, y0 + ry as f32 * self.pitch, farbe);
                        }
                    }
                }
                x += (w as f32 + 1.0) * self.pitch;
            }
        }
        b
    }

    /// Waagerechter LED-Segmentbalken (z. B. Aktivitäts- oder GR-Balken im Limiter-Messblock).
    pub fn balken(&mut self, rect: Rect, anteil: f32, farbe: LedFarbe) {
        let a = anteil.clamp(0.0, 1.0);
        let x0 = self.snap_raster(rect.min.x, self.anker.x);
        let spalten = (((rect.max.x - x0) / self.pitch).floor() as usize).max(1);
        let aktiv = (spalten as f32 * a).round() as usize;
        let y = self.snap_raster(rect.center().y - self.dot * 0.5, self.anker.y);
        for i in 0..aktiv.min(spalten) {
            self.punkt(x0 + i as f32 * self.pitch, y, farbe);
        }
    }

    /// Gepunktete Trennlinie zwischen Zeilen eines Messblocks.
    pub fn trennpunkte(&mut self, x0: f32, x1: f32, y: f32, farbe: LedFarbe) {
        let mut x = self.snap_raster(x0, self.anker.x);
        let sy = self.snap_raster(y, self.anker.y);
        while x + self.dot <= x1 {
            self.punkt(x, sy, farbe);
            x += self.pitch * 3.0;
        }
    }

    /// Gibt das gebündelte Mesh an den Painter ab (genau 1 Draw-Call).
    pub fn zeichnen(self, p: &Painter) {
        if !self.mesh.indices.is_empty() {
            p.add(Shape::mesh(self.mesh));
        }
    }
}

/// Einzeilige eingelassene Dot-Matrix-Anzeige mit links- und rechtsbündigen Farb-Abschnitten.
/// Perfekt für Inspektor-Kopfzeile, Kanal-EQ-Bandwert, Limiter-Kurzfassung, Überdreht & Werkzeug.
pub fn leiste(
    p: &Painter,
    ctx: &egui::Context,
    rect: Rect,
    pitch: f32,
    links: &[(&str, LedFarbe)],
    rechts: &[(&str, LedFarbe)],
) {
    let innen = fassung(p, ctx, rect, pitch);
    let (pitch_q, dot_q) = raster_einrasten(pitch, p.pixels_per_point());
    let klein = innen.height() < zeilen_hoehe_raster(pitch_q, dot_q, false) + 4.0;
    let pad = theme::abstand::S;
    let gap = (pitch_q * 4.5).max(theme::abstand::M);
    let cy = innen.center().y;

    let mut pinsel = MatrixPinsel::fuer_painter(p, innen, pitch).mit_clip(innen.shrink2(vec2(theme::abstand::XXS, 0.0)));
    let mut lx = innen.min.x + pad;
    for &(txt, farbe) in links {
        if txt.is_empty() {
            continue;
        }
        let b = pinsel.text(txt, pos2(lx, cy), Align2::LEFT_CENTER, farbe, klein);
        lx += b + gap;
    }

    // Rechtsbündige Abschnitte nur zeichnen, solange Platz rechts von `lx` bleibt
    let mut rx = innen.max.x - pad;
    for &(txt, farbe) in rechts.iter().rev() {
        if txt.is_empty() {
            continue;
        }
        let b = text_breite_raster(txt, pitch_q, dot_q, klein);
        if rx - b < lx + theme::abstand::XS {
            break;
        }
        pinsel.text(txt, pos2(rx, cy), Align2::RIGHT_CENTER, farbe, klein);
        rx -= b + gap;
    }
    pinsel.zeichnen(p);
}

/// Eine Messzeile für den großformatigen Limiter-Messblock (`INT / PEAK / GR`).
pub struct MessZeile<'a> {
    pub label: &'a str,
    pub wert: &'a str,
    pub einheit: &'a str,
    pub farbe: LedFarbe,
}

/// Großformatiger Dot-Matrix-Messblock (Limiter): scharfe 5×7-LED-Zahlen, saubere Klein-Typo
/// für Labels/Einheiten (maximale Lesbarkeit), gepunktete Zeilentrenner und unterer LED-Balken.
pub fn messblock(
    p: &Painter,
    ctx: &egui::Context,
    rect: Rect,
    zeilen: &[MessZeile<'_>],
    balken_anteil: f32,
    balken_farbe: LedFarbe,
) {
    let pitch = 2.6;
    let innen = fassung(p, ctx, rect, pitch);
    if zeilen.is_empty() || innen.height() < 36.0 {
        return;
    }
    let balken_h = 10.0;
    let bereich = Rect::from_min_max(innen.min, pos2(innen.max.x, (innen.max.y - balken_h).max(innen.min.y + 1.0)));
    let zeilen_h = bereich.height() / zeilen.len() as f32;
    let pad = theme::abstand::M;
    let mut pinsel = MatrixPinsel::fuer_painter(p, innen, pitch);

    for (idx, z) in zeilen.iter().enumerate() {
        let y0 = bereich.min.y + idx as f32 * zeilen_h;
        let cy = y0 + zeilen_h * 0.5;
        // Klare Klein-Typo für Label (links) und Einheit (rechts), damit nichts verschwimmt
        p.text(
            pos2(innen.min.x + pad, cy),
            Align2::LEFT_CENTER,
            z.label,
            theme::schrift_semibold(theme::FS_MIKRO),
            theme::OLED_DIM,
        );
        let einheit_b = if z.einheit.is_empty() {
            0.0
        } else {
            let r = p.text(
                pos2(innen.max.x - pad, cy + 1.0),
                Align2::RIGHT_CENTER,
                z.einheit,
                theme::schrift_semibold(theme::FS_MIKRO),
                theme::OLED_DIM,
            );
            r.width() + theme::abstand::S
        };
        let wert_x = innen.max.x - pad - einheit_b;
        pinsel.text(z.wert, pos2(wert_x, cy), Align2::RIGHT_CENTER, z.farbe, false);

        if idx + 1 < zeilen.len() {
            pinsel.trennpunkte(innen.min.x + pad, innen.max.x - pad, y0 + zeilen_h - 1.5, LedFarbe::Gedimmt);
        }
    }

    // Unterer LED-Aktivitätsbalken
    let balken_r = Rect::from_min_max(
        pos2(innen.min.x + pad, bereich.max.y + 1.0),
        pos2(innen.max.x - pad, innen.max.y - 2.0),
    );
    pinsel.balken(balken_r, balken_anteil, balken_farbe);
    pinsel.zeichnen(p);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyphen_und_breiten_vollstaendig() {
        for ch in "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZÄÖÜ.,:-−+/%·×()|→∞dkzsm ".chars() {
            let (w5, _) = glyphe_5x7(ch);
            assert!((1..=5).contains(&w5), "5x7 Breite für {ch:?} ungültig: {w5}");
            let (w3, _) = glyphe_3x5(ch);
            assert!((1..=5).contains(&w3), "3x5 Breite für {ch:?} ungültig: {w3}");
        }
        assert!(text_spalten("128,0", false) > 0);
        assert!(text_breite_px("128,0", 2.5, false) > 40.0);
        assert_eq!(text_breite_px("", 2.5, false), 0.0);
        // Statische Hintergrundtextur bleibt winzig (≤ 1 KB VRAM)
        assert_eq!(MATRIX_KACHEL_VRAM_BYTES, 1024);
    }

    #[test]
    fn mesh_baut_einzelnen_draw_call_ohne_repaint() {
        let mut pinsel = MatrixPinsel::neu(Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 40.0)), 2.5);
        let b = pinsel.text("17 3 2 120", pos2(100.0, 20.0), Align2::CENTER_CENTER, LedFarbe::Weiss, false);
        assert!(b > 80.0);
        assert!(!pinsel.mesh.vertices.is_empty());
        assert_eq!(pinsel.mesh.indices.len() % 6, 0);
    }
}
