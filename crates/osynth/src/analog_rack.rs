//! Prozedurale 1:1-Analog-Hardware-Engine mit statischem GPU-Texturatlas (≤ 1 MB VRAM).
//!
//! Alle Materialien, Schatten, Glas-VU-Zifferblätter, Bakelit-/Chickenhead-Potis,
//! verchromte Kippschalter und leuchtende Glas-Juwel-/Opal-Pilot-Lämpchen werden genau
//! **einmal pro `egui::Context`** prozedural in statische `TextureHandle`s gebacken
//! (`~428 KB` VRAM gesamt, weit unter 1 MB). Zur Laufzeit bewegen sich nur Zeiger,
//! VU-Nadel und LED-Zustände – **null Live-Blur, null Idle-Repaints, null fremde Dateien**.
use crate::theme;
use crate::widgets;
use eframe::egui::epaint::Mesh;
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, CursorIcon, Id, Painter, Pos2, Rect, Response, Sense,
    Shape, Stroke, StrokeKind, TextureFilter, TextureHandle, TextureOptions, TextureWrapMode, Ui,
    Vec2, pos2, vec2,
};
use osynth_modell::KompTyp;
use std::f32::consts::PI;

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const fn rgba(hex: u32, a: u8) -> Color32 {
    let r = (((hex >> 16) & 0xff) * a as u32 / 255) as u8;
    let g = (((hex >> 8) & 0xff) * a as u32 / 255) as u8;
    let b = ((hex & 0xff) * a as u32 / 255) as u8;
    Color32::from_rgba_premultiplied(r, g, b, a)
}

/// Exakter VRAM-Bedarf des statischen Analog-Hardware-Texturatlas in Bytes (~428 KB ≤ 1 MB).
pub const ATLAS_VRAM_BYTES: usize =
    128 * 128 * 4 // lack_koernung
    + 128 * 128 * 4 // buerst_metall
    + 256 * 128 * 4 // vu_hintergrund
    + 96 * 96 * 4 // poti_massiv
    + 96 * 96 * 4 // poti_geriffelt
    + 64 * 64 * 4 // poti_chickenhead_sockel
    + 32 * 32 * 4 // schraube
    + 64 * 64 * 4 * 4 // juwel_rot_an/aus + opal_weiss_an/aus
    + 32 * 64 * 4 * 2; // kipp_an/aus

/// Liefert den statischen VRAM-Bedarf des Analog-Hardware-Atlas in Bytes.
pub const fn atlas_vram_bytes() -> usize {
    ATLAS_VRAM_BYTES
}

#[derive(Clone)]
pub struct AnalogAtlas {
    pub lack_koernung: TextureHandle,
    pub buerst_metall: TextureHandle,
    pub vu_hintergrund: TextureHandle,
    pub poti_massiv: TextureHandle,
    pub poti_geriffelt: TextureHandle,
    pub poti_chickenhead_sockel: TextureHandle,
    pub schraube: TextureHandle,
    pub juwel_rot_an: TextureHandle,
    pub juwel_rot_aus: TextureHandle,
    pub opal_weiss_an: TextureHandle,
    pub opal_weiss_aus: TextureHandle,
    pub kipp_an: TextureHandle,
    pub kipp_aus: TextureHandle,
}

/// Statischen Texturatlas holen oder 1× pro `egui::Context` prozedural erzeugen.
pub fn atlas(ctx: &egui::Context) -> AnalogAtlas {
    let id = Id::unique("osynth-analog-atlas-v1");
    if let Some(a) = ctx.data(|d| d.get_temp::<AnalogAtlas>(id)) {
        return a;
    }
    let repeat_opts = TextureOptions {
        magnification: TextureFilter::Linear,
        minification: TextureFilter::Linear,
        wrap_mode: TextureWrapMode::Repeat,
        mipmap_mode: None,
    };
    let sprite_opts = TextureOptions {
        magnification: TextureFilter::Linear,
        minification: TextureFilter::Linear,
        wrap_mode: TextureWrapMode::ClampToEdge,
        mipmap_mode: None,
    };
    let a = AnalogAtlas {
        lack_koernung: ctx.load_texture("osynth-hw-lack", bild_lack_koernung(128), repeat_opts),
        buerst_metall: ctx.load_texture("osynth-hw-buerst", bild_buerst_metall(128), repeat_opts),
        vu_hintergrund: ctx.load_texture("osynth-hw-vu", bild_vu_hintergrund(256, 128), sprite_opts),
        poti_massiv: ctx.load_texture("osynth-hw-poti-massiv", bild_poti_massiv(96), sprite_opts),
        poti_geriffelt: ctx.load_texture("osynth-hw-poti-geriffelt", bild_poti_geriffelt(96), sprite_opts),
        poti_chickenhead_sockel: ctx.load_texture("osynth-hw-chicken-sockel", bild_chickenhead_sockel(64), sprite_opts),
        schraube: ctx.load_texture("osynth-hw-schraube", bild_schraube(32), sprite_opts),
        juwel_rot_an: ctx.load_texture("osynth-hw-juwel-an", bild_pilot_lampe(64, LampeArt::JuwelRot, true), sprite_opts),
        juwel_rot_aus: ctx.load_texture("osynth-hw-juwel-aus", bild_pilot_lampe(64, LampeArt::JuwelRot, false), sprite_opts),
        opal_weiss_an: ctx.load_texture("osynth-hw-opal-an", bild_pilot_lampe(64, LampeArt::OpalWeiss, true), sprite_opts),
        opal_weiss_aus: ctx.load_texture("osynth-hw-opal-aus", bild_pilot_lampe(64, LampeArt::OpalWeiss, false), sprite_opts),
        kipp_an: ctx.load_texture("osynth-hw-kipp-an", bild_kippschalter(32, 64, true), sprite_opts),
        kipp_aus: ctx.load_texture("osynth-hw-kipp-aus", bild_kippschalter(32, 64, false), sprite_opts),
    };
    ctx.data_mut(|d| d.insert_temp(id, a.clone()));
    a
}

// ---------------------------------------------------------------------------
// Frontplatten-Materialien & Farbwelten
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TexturArt {
    /// Pulverbeschichteter Metall-Lack (Rostrot, Karmesinrot, Petrolblau)
    Lack,
    /// Horizontal gebürstetes Metall (Vintage-Silber, Anthrazit-Stahl, Titan)
    Buerst,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlattenStil {
    pub oben: Color32,
    pub mitte: Color32,
    pub unten: Color32,
    pub textur: TexturArt,
    /// Haupt-Siebdruckfarbe auf der Frontplatte
    pub tinte: Color32,
    /// Dezente Neben-Siebdruckfarbe (Skalen, Einheiten)
    pub tinte_sub: Color32,
    /// Akzent-Gravurlinie oder Hervorhebung (z. B. Karmesinlinie auf Opto-Silber)
    pub akzent: Color32,
    /// Optionale charakteristische Gravurlinie (Opto-Silber)
    pub gravur_linie: Option<Color32>,
    /// Dunkles Typenschild-Band unten (z. B. Petrolblau Transient-Shaper)
    pub schild_bg: Color32,
    pub schild_fg: Color32,
    /// VU-Rahmen aus gebürstetem Metall statt schwarzem Bakelit
    pub vu_metall_rahmen: bool,
    /// Helle Frontplatte (dunkle Tinte, dunklere Fasen)
    pub ist_hell: bool,
}

impl PlattenStil {
    /// OSY-108 Clipper: tiefes Rostrot / Kupfer-Oxid
    pub const ROSTROT: PlattenStil = PlattenStil {
        oben: rgb(0xb34119),
        mitte: rgb(0x942e0c),
        unten: rgb(0x712007),
        textur: TexturArt::Lack,
        tinte: rgb(0xf6efe4),
        tinte_sub: rgba(0xf6efe4, 195),
        akzent: rgb(0xff9d5c),
        gravur_linie: None,
        schild_bg: rgb(0x1b1513),
        schild_fg: rgb(0xf6efe4),
        vu_metall_rahmen: false,
        ist_hell: false,
    };

    /// OSY-58 Kompressor (Studio VCA): sattes Karmesinrot
    pub const KARMESIN: PlattenStil = PlattenStil {
        oben: rgb(0xc2272f),
        mitte: rgb(0x9d181f),
        unten: rgb(0x761015),
        textur: TexturArt::Lack,
        tinte: rgb(0xf6f2e8),
        tinte_sub: rgba(0xf6f2e8, 198),
        akzent: rgb(0xf5d08a),
        gravur_linie: None,
        schild_bg: rgb(0x1c1213),
        schild_fg: rgb(0xf6f2e8),
        vu_metall_rahmen: false,
        ist_hell: false,
    };

    /// OSY-58 Kompressor (Klassik VCA): dunkles Bordeaux / Weinrot
    pub const WEINROT: PlattenStil = PlattenStil {
        oben: rgb(0x75222c),
        mitte: rgb(0x58171f),
        unten: rgb(0x3c0e14),
        textur: TexturArt::Lack,
        tinte: rgb(0xf2e7cf),
        tinte_sub: rgba(0xf2e7cf, 195),
        akzent: rgb(0xe6b85c),
        gravur_linie: None,
        schild_bg: rgb(0x181012),
        schild_fg: rgb(0xf2e7cf),
        vu_metall_rahmen: false,
        ist_hell: false,
    };

    /// OSY-58 Kompressor (Bus VCA): Brit-Anthrazit gebürstet
    pub const BUS_ANTHRAZIT: PlattenStil = PlattenStil {
        oben: rgb(0x323842),
        mitte: rgb(0x252a33),
        unten: rgb(0x181c23),
        textur: TexturArt::Buerst,
        tinte: rgb(0xedeff3),
        tinte_sub: rgba(0xedeff3, 185),
        akzent: rgb(0x5690ff),
        gravur_linie: Some(rgb(0x4c82f7)),
        schild_bg: rgb(0x12151a),
        schild_fg: rgb(0xedeff3),
        vu_metall_rahmen: true,
        ist_hell: false,
    };

    /// OSY-58 Kompressor (Opto): gebürstetes Vintage-Silber mit roter Gravurlinie
    pub const OPTO_SILBER: PlattenStil = PlattenStil {
        oben: rgb(0xd7d9d4),
        mitte: rgb(0xc2c5bf),
        unten: rgb(0xa5a8a2),
        textur: TexturArt::Buerst,
        tinte: rgb(0x1a1d22),
        tinte_sub: rgba(0x1a1d22, 185),
        akzent: rgb(0xb82228),
        gravur_linie: Some(rgb(0xb82228)),
        schild_bg: rgb(0x202328),
        schild_fg: rgb(0xf3f0e6),
        vu_metall_rahmen: true,
        ist_hell: true,
    };

    /// OSY-58 Kompressor (Studio FET): gebürsteter Anthrazit-Stahl
    pub const FET_STAHL: PlattenStil = PlattenStil {
        oben: rgb(0x383d48),
        mitte: rgb(0x282c36),
        unten: rgb(0x1b1e25),
        textur: TexturArt::Buerst,
        tinte: rgb(0xf0f2f6),
        tinte_sub: rgba(0xf0f2f6, 185),
        akzent: rgb(0xff5a1f),
        gravur_linie: None,
        schild_bg: rgb(0x121419),
        schild_fg: rgb(0xf0f2f6),
        vu_metall_rahmen: false,
        ist_hell: false,
    };

    /// OSY-58 Kompressor (Vintage FET): tiefes Schwarz-Stahl mit warmem Siebdruck
    pub const VINTAGE_FET: PlattenStil = PlattenStil {
        oben: rgb(0x272a31),
        mitte: rgb(0x1c1e24),
        unten: rgb(0x121418),
        textur: TexturArt::Buerst,
        tinte: rgb(0xebe2cc),
        tinte_sub: rgba(0xebe2cc, 180),
        akzent: rgb(0xd99b26),
        gravur_linie: None,
        schild_bg: rgb(0x0c0e11),
        schild_fg: rgb(0xebe2cc),
        vu_metall_rahmen: false,
        ist_hell: false,
    };

    /// OSY-58 Kompressor (Digital): präzises Titan-Aluminium
    pub const TITAN_DIGITAL: PlattenStil = PlattenStil {
        oben: rgb(0x434a57),
        mitte: rgb(0x333944),
        unten: rgb(0x252a33),
        textur: TexturArt::Buerst,
        tinte: rgb(0xf0f2f6),
        tinte_sub: rgba(0xf0f2f6, 185),
        akzent: rgb(0x4aa8d8),
        gravur_linie: Some(rgb(0x4aa8d8)),
        schild_bg: rgb(0x161920),
        schild_fg: rgb(0xf0f2f6),
        vu_metall_rahmen: true,
        ist_hell: false,
    };

    /// OSY-62 Kompressor-Stil „Master“: Nachtblau-Graphit, gebürstet, mit kühlem Silber-Akzent.
    pub const MASTER_NACHTBLAU: PlattenStil = PlattenStil {
        oben: rgb(0x2f3b52),
        mitte: rgb(0x232d40),
        unten: rgb(0x18202e),
        textur: TexturArt::Buerst,
        tinte: rgb(0xeef1f6),
        tinte_sub: rgba(0xeef1f6, 190),
        akzent: rgb(0xb9c7dc),
        gravur_linie: Some(rgb(0x8fa3c2)),
        schild_bg: rgb(0x111722),
        schild_fg: rgb(0xeef1f6),
        vu_metall_rahmen: true,
        ist_hell: false,
    };

    /// OSY-109 Transient-Shaper: Petrolblau / Stahlblau mit dunklem Typenschild
    pub const PETROLBLAU: PlattenStil = PlattenStil {
        oben: rgb(0x4e8699),
        mitte: rgb(0x3b6c7e),
        unten: rgb(0x29505f),
        textur: TexturArt::Lack,
        tinte: rgb(0xf5f2ea),
        tinte_sub: rgba(0xf5f2ea, 195),
        akzent: rgb(0xff5a1f),
        gravur_linie: None,
        schild_bg: rgb(0x171b1f),
        schild_fg: rgb(0xf3f0e6),
        vu_metall_rahmen: false,
        ist_hell: false,
    };

    /// OSY-124 Raumhall (Plattenhall): Warm-Creme 1:1-Analog-Frontplatte mit dunkler Siebdrucktinte,
    /// mechanischer roter Nachhallzeit-Skala und gebürstetem VU-Rahmen (Vorbild klassische Hallplatte,
    /// Studie `docs/ui-master-studie-2026-12-03`). Nutzt die statische Lackkörnung ohne extra VRAM.
    pub const CREME_PLATTE: PlattenStil = PlattenStil {
        oben: rgb(0xe5dec9),
        mitte: rgb(0xdad2bc),
        unten: rgb(0xc9c0a8),
        textur: TexturArt::Lack,
        tinte: rgb(0x24221e),
        tinte_sub: rgba(0x24221e, 195),
        akzent: rgb(0xc9251e),
        gravur_linie: None,
        schild_bg: rgb(0x1b1c20),
        schild_fg: rgb(0xeae3cf),
        vu_metall_rahmen: true,
        ist_hell: true,
    };

    /// OSY-232 Passiv-EQ 1A: klassisches tiefes Stahlblau-Anthrazit (Lack-Körnung, 0 extra VRAM).
    pub const STAHLBLAU: PlattenStil = PlattenStil {
        oben: rgb(0x2d435b),
        mitte: rgb(0x213347),
        unten: rgb(0x152231),
        textur: TexturArt::Lack,
        tinte: rgb(0xf3efe5),
        tinte_sub: rgba(0xf3efe5, 196),
        akzent: rgb(0xe8a838),
        gravur_linie: None,
        schild_bg: rgb(0x101822),
        schild_fg: rgb(0xf3efe5),
        vu_metall_rahmen: true,
        ist_hell: false,
    };

    /// Passende farbige 1:1-Frontplatte für jeden der 8 Stile des Kompressors (OSY-62). Die alten
    /// Platten bleiben bei dem Stil, in den ihre Schaltung per Serde-Alias lädt.
    pub fn fuer_komp_typ(typ: KompTyp) -> PlattenStil {
        match typ {
            KompTyp::Klar => PlattenStil::TITAN_DIGITAL,
            KompTyp::Punch => PlattenStil::FET_STAHL,
            KompTyp::Klassik => PlattenStil::KARMESIN,
            KompTyp::Opto => PlattenStil::OPTO_SILBER,
            KompTyp::Gesang => PlattenStil::WEINROT,
            KompTyp::Master => PlattenStil::MASTER_NACHTBLAU,
            KompTyp::Bus => PlattenStil::BUS_ANTHRAZIT,
            KompTyp::Pumpen => PlattenStil::VINTAGE_FET,
        }
    }
}

// ---------------------------------------------------------------------------
// Zeichen- & Bedienbausteine
// ---------------------------------------------------------------------------

/// Zeichnet eine lackierte oder gebürstete 1:1-Metall-Frontplatte (3-Stufen-Lichtverlauf,
/// gekachelte Materialkörnung/Bürstung, seitliche Tiefe, scharfe 1-px-Metallfasen).
pub fn frontplatte(p: &Painter, ctx: &egui::Context, rect: Rect, stil: &PlattenStil) {
    if rect.width() < 4.0 || rect.height() < 4.0 {
        return;
    }
    let a = atlas(ctx);
    // 1. Vertikaler 3-Stufen-Studiolicht-Verlauf als ein Mesh
    let y_mitte = rect.top() + rect.height() * 0.45;
    let mut mesh = Mesh::default();
    let ys = [rect.top(), y_mitte, rect.bottom()];
    let cols = [stil.oben, stil.mitte, stil.unten];
    for (y, c) in ys.into_iter().zip(cols) {
        mesh.colored_vertex(pos2(rect.left(), y), c);
        mesh.colored_vertex(pos2(rect.right(), y), c);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    mesh.add_triangle(2, 3, 4);
    mesh.add_triangle(3, 5, 4);
    p.add(Shape::mesh(mesh));

    // 2. Gekachelte prozedurale Lackkörnung oder horizontale Metallbürstung (1 Quad)
    let tex = match stil.textur {
        TexturArt::Lack => &a.lack_koernung,
        TexturArt::Buerst => &a.buerst_metall,
    };
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(rect.width() / 128.0, rect.height() / 128.0));
    p.image(tex.id(), rect, uv, Color32::WHITE);

    // 3. Subtile seitliche Rack-Vignette (echte Tiefe zwischen Modulen)
    let vig_b = (rect.width() * 0.05).clamp(4.0, 14.0);
    let mut vm = Mesh::default();
    let dark = Color32::from_black_alpha(if stil.ist_hell { 34 } else { 52 });
    let clear = Color32::TRANSPARENT;
    // links
    vm.colored_vertex(rect.left_top(), dark);
    vm.colored_vertex(pos2(rect.left() + vig_b, rect.top()), clear);
    vm.colored_vertex(rect.left_bottom(), dark);
    vm.colored_vertex(pos2(rect.left() + vig_b, rect.bottom()), clear);
    vm.add_triangle(0, 1, 2);
    vm.add_triangle(1, 3, 2);
    // rechts
    let o = 4u32;
    vm.colored_vertex(pos2(rect.right() - vig_b, rect.top()), clear);
    vm.colored_vertex(rect.right_top(), dark);
    vm.colored_vertex(pos2(rect.right() - vig_b, rect.bottom()), clear);
    vm.colored_vertex(rect.right_bottom(), dark);
    vm.add_triangle(o, o + 1, o + 2);
    vm.add_triangle(o + 1, o + 3, o + 2);
    p.add(Shape::mesh(vm));

    // 4. Optionale gravierte Signaturlinie (z. B. Karmesinrot auf gebürstetem Opto-Silber)
    if let Some(gl) = stil.gravur_linie {
        let y_g = rect.top() + 3.0;
        p.rect_filled(Rect::from_min_max(pos2(rect.left() + 8.0, y_g), pos2(rect.right() - 8.0, y_g + 2.0)), 1.0, gl);
    }

    // 5. Scharfe metallische 1-px-Kantenfasen (Licht oben/links, Schatten unten/rechts)
    let ppp = p.pixels_per_point();
    let lb = theme::linie(ppp);
    let hi = Color32::from_white_alpha(if stil.ist_hell { 110 } else { 52 });
    let hi_l = Color32::from_white_alpha(if stil.ist_hell { 64 } else { 24 });
    let sh = Color32::from_black_alpha(96);
    p.rect_filled(Rect::from_min_size(rect.min, vec2(rect.width(), lb)), 0.0, hi);
    p.rect_filled(Rect::from_min_size(rect.min, vec2(lb, rect.height())), 0.0, hi_l);
    p.rect_filled(Rect::from_min_max(pos2(rect.left(), rect.bottom() - lb), rect.max), 0.0, sh);
    p.rect_filled(Rect::from_min_max(pos2(rect.right() - lb, rect.top()), rect.max), 0.0, sh);
}

/// Vier verchromte Schlitz-Schrauben in den Ecken der Frontplatte.
pub fn schrauben_ecken(p: &Painter, ctx: &egui::Context, rect: Rect, abstand: f32, radius: f32) {
    let a = atlas(ctx);
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let d = radius * 2.4;
    for c in [
        pos2(rect.left() + abstand, rect.top() + abstand),
        pos2(rect.right() - abstand, rect.top() + abstand),
        pos2(rect.left() + abstand, rect.bottom() - abstand),
        pos2(rect.right() - abstand, rect.bottom() - abstand),
    ] {
        p.image(a.schraube.id(), Rect::from_center_size(c, Vec2::splat(d)), uv, Color32::WHITE);
    }
}

/// Vier tiefschwarze Rack-Langlöcher in den Ecken (z. B. Clipper Rostrot).
pub fn langloecher_ecken(p: &Painter, rect: Rect, abstand_x: f32, abstand_y: f32) {
    let (w, h) = (10.0, 4.6);
    let cr = CornerRadius::same(2);
    for c in [
        pos2(rect.left() + abstand_x, rect.top() + abstand_y),
        pos2(rect.right() - abstand_x, rect.top() + abstand_y),
        pos2(rect.left() + abstand_x, rect.bottom() - abstand_y),
        pos2(rect.right() - abstand_x, rect.bottom() - abstand_y),
    ] {
        let r = Rect::from_center_size(c, vec2(w, h));
        p.rect_filled(r, cr, rgb(0x0b0c0e));
        p.rect_stroke(r, cr, Stroke::new(0.8, Color32::from_white_alpha(48)), StrokeKind::Outside);
    }
}

/// Betriebsart des warm beleuchteten Glas-Analog-VU-Meters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VuModus {
    /// Pegelminderung (Ruhe rechts bei 0 dB, schwingt nach links bis −20 dB)
    Gr,
    /// Ausgangs-VU (−20 … +3 VU)
    Vu,
    /// Bipolares Impuls-Meter für Transient-Shaper (−12 … 0 … +12 dB)
    Bipolar,
}

fn vu_pol(pivot: Pos2, rad: f32, deg: f32) -> Pos2 {
    let a = (deg - 90.0).to_radians();
    pos2(pivot.x + rad * a.cos(), pivot.y + rad * a.sin())
}

/// Warm glühbirnen-hinterleuchtetes Glas-Analog-VU-Meter mit gebogener Skala,
/// gebackener Glasreflexion und live schwingender Nadel + Nadelschatten.
pub fn analog_vu(
    p: &Painter,
    ctx: &egui::Context,
    rect: Rect,
    modus: VuModus,
    nadel_norm: f32,
    badge: &str,
    metall_rahmen: bool,
) {
    if rect.width() < 48.0 || rect.height() < 32.0 {
        return;
    }
    let a = atlas(ctx);
    let r = rect;
    let cr_out = CornerRadius::same(4);

    // 1. Knapper Sockelschatten unter dem Gehäuse
    p.rect_filled(r.translate(vec2(1.0, 2.0)), cr_out, Color32::from_black_alpha(125));

    // 2. Gehäuse-Rahmen (schwarzes Bakelit oder gebürstetes Metall)
    let rahmen_bg = if metall_rahmen { rgb(0x9a9890) } else { rgb(0x181a1f) };
    let rahmen_hi = if metall_rahmen { rgb(0xd4d2c9) } else { rgb(0x343842) };
    p.rect_filled(r, cr_out, rahmen_bg);
    p.rect_stroke(r, cr_out, Stroke::new(1.0, rahmen_hi), StrokeKind::Inside);

    // 3. Eingelassenes Glasfenster mit gebackener Glühbirnen-Hinterleuchtung + Glasreflexion (1 Quad!)
    let pad = if r.height() < 64.0 { 4.0 } else { 5.5 };
    let glas = r.shrink(pad);
    if glas.width() < 24.0 || glas.height() < 20.0 {
        return;
    }
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    p.image(a.vu_hintergrund.id(), glas, uv, Color32::WHITE);
    let pc = p.with_clip_rect(glas.intersect(p.clip_rect()));

    // 4. Gebogene Skala (proportional eingepasst, sodass Zahlen bei keinem Seitenverhältnis am Rand anstoßen)
    let hoch = glas.height() > glas.width() * 0.55;
    let pivot = pos2(glas.center().x, glas.bottom() + glas.height() * if hoch { 0.16 } else { 0.34 });
    let arc_r = (glas.width() * 0.49).min(glas.height() * if hoch { 0.80 } else { 0.92 });
    let (min_deg, max_deg) = (-42.0f32, 42.0f32);
    let rot_ab = match modus {
        VuModus::Bipolar => 20.0,
        VuModus::Gr => 16.0,
        VuModus::Vu => 16.0,
    };
    let tinte = rgb(0x231e18);
    let rot = rgb(0xb82219);
    let blau = rgb(0x25527a);

    let bogen_pts = |d0: f32, d1: f32, r_b: f32| -> Vec<Pos2> {
        let n = 18;
        (0..=n).map(|i| vu_pol(pivot, r_b, d0 + (d1 - d0) * i as f32 / n as f32)).collect()
    };
    pc.add(Shape::line(bogen_pts(min_deg, rot_ab, arc_r), Stroke::new(1.2, tinte)));
    pc.add(Shape::line(bogen_pts(rot_ab, max_deg, arc_r), Stroke::new(2.2, rot)));
    if modus == VuModus::Bipolar {
        pc.add(Shape::line(bogen_pts(min_deg, -20.0, arc_r), Stroke::new(2.0, blau)));
    }

    // Marken entlang des Bogens
    let kompakt = glas.width() < 120.0;
    let marken: &[(f32, &str)] = match modus {
        VuModus::Bipolar => {
            if kompakt {
                &[(-42.0, "-12"), (-20.0, "-6"), (0.0, "0"), (20.0, "+6"), (42.0, "+12")]
            } else {
                &[(-44.0, "-12"), (-28.0, "-6"), (-14.0, "-3"), (0.0, "0"), (14.0, "+3"), (28.0, "+6"), (44.0, "+12")]
            }
        }
        VuModus::Gr => {
            if kompakt {
                &[(-40.0, "20"), (-20.0, "10"), (-2.0, "5"), (16.0, "2"), (34.0, "0")]
            } else {
                &[(-42.0, "20"), (-28.0, "10"), (-14.0, "7"), (-2.0, "5"), (10.0, "3"), (22.0, "1"), (34.0, "0"), (44.0, "+2")]
            }
        }
        VuModus::Vu => &[(-42.0, "-20"), (-24.0, "-10"), (-8.0, "-5"), (6.0, "-1"), (18.0, "0"), (38.0, "+3")],
    };
    let schrift = theme::schrift_bold(if kompakt { 8.0 } else { 9.0 });
    for &(deg, lbl) in marken {
        let col = if deg >= rot_ab { rot } else if modus == VuModus::Bipolar && deg <= -20.0 { blau } else { tinte };
        pc.line_segment([vu_pol(pivot, arc_r - 2.2, deg), vu_pol(pivot, arc_r + 3.8, deg)], Stroke::new(1.1, col));
        let tp = vu_pol(pivot, arc_r + if kompakt { 8.0 } else { 9.5 }, deg);
        pc.text(tp, Align2::CENTER_CENTER, lbl, schrift.clone(), col);
    }
    // Feine Zwischenticks
    let mut d = min_deg + 4.0;
    while d < max_deg {
        let col = if d >= rot_ab { rgba(0xb82219, 150) } else { rgba(0x231e18, 110) };
        pc.line_segment([vu_pol(pivot, arc_r - 1.2, d), vu_pol(pivot, arc_r + 1.6, d)], Stroke::new(0.7, col));
        d += 4.0;
    }

    // Eigenständiger OSYNTH Zifferblatt-Aufdruck (sauber unter dem Bogen, nie auf den Zahlen)
    if glas.height() >= 44.0 && !badge.is_empty() {
        let badge_y = (pivot.y - arc_r * 0.62).clamp(glas.top() + glas.height() * 0.62, glas.bottom() - 14.0);
        pc.text(
            pos2(glas.center().x, badge_y),
            Align2::CENTER_CENTER,
            badge,
            theme::schrift_bold(if kompakt { 8.0 } else { 9.0 }),
            rgba(0x241e16, 195),
        );
    }

    // 5. Lebende Nadel + Schatten auf dem Papier
    let nd = min_deg + nadel_norm.clamp(0.0, 1.0) * (max_deg - min_deg);
    let spitze = vu_pol(pivot, arc_r + 3.0, nd);
    let basis = vu_pol(pivot, arc_r * 0.14, nd);
    pc.line_segment([basis + vec2(2.0, 1.5), spitze + vec2(2.0, 1.5)], Stroke::new(2.0, rgba(0x231606, 72)));
    pc.line_segment([basis, spitze], Stroke::new(1.5, rgb(0x161310)));

    // 6. Dunkle Nadel-Nabe unten Mitte + Nullpunkt-Schraube auf dem Rahmen
    pc.circle_filled(pos2(glas.center().x, glas.bottom() + 3.0), (glas.height() * 0.19).clamp(7.0, 12.0), rgb(0x15171a));
    p.rect_stroke(glas, CornerRadius::same(2), Stroke::new(0.9, Color32::from_black_alpha(150)), StrokeKind::Inside);
    let schr = Rect::from_center_size(pos2(r.center().x, r.bottom() - pad * 0.52), Vec2::splat(5.8));
    p.image(a.schraube.id(), schr, uv, Color32::WHITE);
}

/// Bauart eines Hardware-Potis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PotiArt {
    /// Massives tiefschwarzes Bakelit-Rad mit weißem Zeiger (Clipper, Studio VCA)
    BakelitMassiv,
    /// Geriffeltes Bakelit-Rad mit Silber-Inlay (Transient-Shaper, Opto, FET)
    BakelitGeriffelt,
    /// Klassischer gestufter Chickenhead-Drehschalter (Überabtastung, Verzerrung)
    Chickenhead,
}

/// Optionen für die Beschriftung und Skala eines Hardware-Potis.
pub struct PotiOpt<'a> {
    pub tinte: Color32,
    pub tinte_sub: Color32,
    pub zweipolig: bool,
    pub gedimmt: bool,
    pub striche: usize,
    pub stufen_texte: Option<&'a [&'a str]>,
    pub aktiv_stufe: usize,
}

impl<'a> PotiOpt<'a> {
    pub fn neu(stil: &PlattenStil) -> Self {
        PotiOpt {
            tinte: stil.tinte,
            tinte_sub: stil.tinte_sub,
            zweipolig: false,
            gedimmt: false,
            striche: 11,
            stufen_texte: None,
            aktiv_stufe: 0,
        }
    }
}

fn poti_pol(c: Pos2, r: f32, deg: f32) -> Pos2 {
    let a = (deg - 90.0).to_radians();
    pos2(c.x + r * a.cos(), c.y + r * a.sin())
}

/// Zeichnet ein Hardware-Poti mit radialer Siebdruck-Skala, gebackenem Schatten & Kappe
/// (genau 1 Textur-Quad) und live gedrehtem Zeiger.
pub fn hardware_poti_zeichnen(
    p: &Painter,
    ctx: &egui::Context,
    mitte: Pos2,
    r: f32,
    wert: f32,
    art: PotiArt,
    opt: &PotiOpt<'_>,
    aktiv: bool,
) {
    let a = atlas(ctx);
    let v = wert.clamp(0.0, 1.0);
    let (min_deg, max_deg) = if art == PotiArt::Chickenhead {
        if opt.stufen_texte.is_some_and(|s| s.len() >= 5) {
            (-118.0f32, 118.0f32)
        } else {
            (-82.0f32, 82.0f32)
        }
    } else {
        (-135.0f32, 135.0f32)
    };
    let ang = min_deg + v * (max_deg - min_deg);
    let dimm = if opt.gedimmt { 0.42 } else { 1.0 };
    let tinte = opt.tinte.gamma_multiply(dimm);
    let tinte_sub = opt.tinte_sub.gamma_multiply(dimm);

    // 1. Gestochen scharfe radiale Siebdruck-Skala direkt auf der Metallfrontplatte
    if let Some(stufen) = opt.stufen_texte {
        let n = stufen.len().max(1);
        let font = theme::schrift_bold(if n >= 5 { 7.5 } else { 8.5 });
        for (i, lbl) in stufen.iter().enumerate() {
            let t = if n == 1 { 0.5 } else { i as f32 / (n - 1) as f32 };
            let deg = min_deg + t * (max_deg - min_deg);
            let ist_aktiv = i == opt.aktiv_stufe && !opt.gedimmt;
            let col = if ist_aktiv { Color32::WHITE } else { tinte_sub };
            p.line_segment(
                [poti_pol(mitte, r + 2.2, deg), poti_pol(mitte, r + 5.8, deg)],
                Stroke::new(if ist_aktiv { 1.6 } else { 1.0 }, col),
            );
            // Richtungsabhängiger Anker: Text wächst immer vom Skalenstrich WEG, niemals hinein!
            let (anker, dist) = if deg < -35.0 {
                (Align2::RIGHT_CENTER, r + 8.5)
            } else if deg > 35.0 {
                (Align2::LEFT_CENTER, r + 8.5)
            } else {
                (Align2::CENTER_BOTTOM, r + 7.5)
            };
            let tp = poti_pol(mitte, dist, deg);
            p.text(tp, anker, *lbl, font.clone(), col);
        }
    } else if opt.striche > 1 {
        let lang = art == PotiArt::BakelitMassiv;
        for i in 0..opt.striche {
            let t = i as f32 / (opt.striche - 1) as f32;
            let deg = min_deg + t * (max_deg - min_deg);
            let maj = i == 0 || i + 1 == opt.striche || (opt.zweipolig && i == opt.striche / 2);
            let r0 = r + if lang { 2.8 } else { 2.4 };
            let r1 = r + if lang { if maj { 8.4 } else { 6.6 } } else if maj { 6.6 } else { 4.8 };
            p.line_segment(
                [poti_pol(mitte, r0, deg), poti_pol(mitte, r1, deg)],
                Stroke::new(if maj { 1.5 } else { 1.0 }, if maj { tinte } else { tinte_sub }),
            );
        }
    }

    // 2. Statische Kappen-Textur mit gebackenem Schattenwurf (1 Quad!)
    // Im 96×96-Sprite liegt die Kappe bei r_sprite = 0.365 der Breite, damit der Schatten
    // nach rechts unten nicht abgeschnitten wird -> Quad-Größe = r / 0.365.
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let tint = if opt.gedimmt {
        Color32::from_white_alpha(150)
    } else if aktiv {
        Color32::from_rgb(255, 255, 255)
    } else {
        Color32::from_rgb(242, 242, 242)
    };
    match art {
        PotiArt::BakelitMassiv => {
            let quad = Rect::from_center_size(mitte, Vec2::splat(r / 0.365));
            p.image(a.poti_massiv.id(), quad, uv, tint);
            // Scharfer weißer Zeigerstrich + Punkt auf der Bakelit-Krone
            let p0 = poti_pol(mitte, r * 0.28, ang);
            let p1 = poti_pol(mitte, r * 0.80, ang);
            let zc = if opt.gedimmt { rgb(0x888a90) } else { rgb(0xf8f6ef) };
            p.line_segment([p0, p1], Stroke::new((r * 0.14).clamp(2.0, 3.2), zc));
            p.circle_filled(p1, (r * 0.08).clamp(1.2, 2.0), zc);
        }
        PotiArt::BakelitGeriffelt => {
            let quad = Rect::from_center_size(mitte, Vec2::splat(r / 0.365));
            p.image(a.poti_geriffelt.id(), quad, uv, tint);
            // Kontrastreicher weißer/cremefarbener Zeigerstrich
            let p0 = poti_pol(mitte, r * 0.44, ang);
            let p1 = poti_pol(mitte, r * 0.86, ang);
            let zc = if opt.gedimmt { rgb(0x888a90) } else { rgb(0xfaf7ef) };
            p.line_segment([p0, p1], Stroke::new((r * 0.13).clamp(1.8, 2.8), zc));
        }
        PotiArt::Chickenhead => {
            let quad = Rect::from_center_size(mitte, Vec2::splat(r / 0.365));
            p.image(a.poti_chickenhead_sockel.id(), quad, uv, tint);
            // Gedrehter Chickenhead-Schnabel mit Schatten und Elfenbein-Körper
            let tip = poti_pol(mitte, r * 1.12, ang);
            let tail = poti_pol(mitte, -r * 0.68, ang);
            let perp = ang * PI / 180.0;
            let n = vec2(perp.cos(), perp.sin());
            let body = vec![
                tip,
                poti_pol(mitte, r * 0.48, ang) + n * (r * 0.30),
                tail + n * (r * 0.38),
                tail - n * (r * 0.38),
                poti_pol(mitte, r * 0.48, ang) - n * (r * 0.30),
            ];
            let shadow: Vec<Pos2> = body.iter().map(|q| *q + vec2(1.6, 2.2)).collect();
            p.add(Shape::convex_polygon(shadow, Color32::from_black_alpha(120), Stroke::NONE));
            let fill = if opt.gedimmt { rgb(0x8c8982) } else { rgb(0xf0ece0) };
            p.add(Shape::convex_polygon(body, fill, Stroke::new(0.9, rgb(0x1b1d22))));
            // Schwarze Zeigerrille vorn im Schnabel
            p.line_segment([poti_pol(mitte, r * 0.35, ang), poti_pol(mitte, r * 1.0, ang)], Stroke::new(1.6, rgb(0x15171b)));
            p.circle_filled(mitte, r * 0.16, rgb(0x24272e));
        }
    }
    if aktiv && !opt.gedimmt {
        p.circle_stroke(mitte, r + 1.2, Stroke::new(1.0, Color32::from_white_alpha(90)));
    }
}

/// Bedienbares Hardware-Poti (vertikales Ziehen mit genauem Zwischenwert, Shift=fein,
/// Mausrad, Doppel-/Strg-Klick=Standard). `wert` und `standard` sind 0…1; `info_wert` ist der
/// natürliche Wert für Bedientests.
#[allow(clippy::too_many_arguments)]
pub fn hardware_poti(
    ui: &mut Ui,
    flaeche: Rect,
    mitte: Pos2,
    r: f32,
    id: Id,
    name: &str,
    info_wert: f64,
    wert: &mut f64,
    standard: f64,
    art: PotiArt,
    opt: &PotiOpt<'_>,
) -> Response {
    let mut resp = ui.interact(flaeche, id, if opt.gedimmt { Sense::hover() } else { Sense::click_and_drag() });
    resp.widget_info(|| egui::WidgetInfo::slider(!opt.gedimmt, info_wert, name));
    if !opt.gedimmt {
        let alt = *wert;
        let fein = ui.input(|i| i.modifiers.shift);
        if resp.dragged() {
            let rid = id.with("roh");
            let mut roh: f64 = if resp.drag_started() { alt } else { ui.ctx().data(|d| d.get_temp(rid)).unwrap_or(alt) };
            let dy = resp.drag_delta().y as f64;
            let teiler = if fein { 2000.0 } else { 200.0 };
            roh = (roh - dy / teiler).clamp(0.0, 1.0);
            ui.ctx().data_mut(|d| d.insert_temp(rid, roh));
            *wert = roh;
        }
        let rad = widgets::mausrad(ui, &resp) as f64;
        if rad != 0.0 {
            *wert += rad * if fein { 0.005 } else { 0.02 };
        }
        if resp.double_clicked() || (resp.clicked() && ui.input(|i| i.modifiers.command)) {
            *wert = standard;
        }
        *wert = wert.clamp(0.0, 1.0);
        if *wert != alt {
            resp.mark_changed();
        }
    }
    hardware_poti_zeichnen(ui.painter(), ui.ctx(), mitte, r, *wert as f32, art, opt, resp.hovered() || resp.dragged());
    resp
}

/// Eingelassenes dunkles Oszilloskop-/OLED-Glasfeld auf einer farbigen Hardware-Frontplatte.
pub fn glas_feld(p: &Painter, rect: Rect) {
    let cr = CornerRadius::same(4);
    p.rect_filled(rect.expand(1.0), cr, Color32::from_black_alpha(150));
    p.rect_filled(rect, cr, rgb(0x090a0d));
    // Subtiler oberer Innenschatten (Vertiefung)
    let sh = Rect::from_min_size(rect.min, vec2(rect.width(), 4.0f32.min(rect.height() * 0.2)));
    p.rect_filled(sh, CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, Color32::from_black_alpha(95));
    // Feine metallische Einfassung
    p.rect_stroke(rect, cr, Stroke::new(1.0, Color32::from_white_alpha(44)), StrokeKind::Inside);
}

/// Dunkles Typenschild-Band unten auf einer farbigen Hardware-Frontplatte (z. B. Petrolblau).
pub fn typenschild_band(p: &Painter, rect: Rect, stil: &PlattenStil) {
    p.rect_filled(rect, 0.0, stil.schild_bg);
    let lb = theme::linie(p.pixels_per_point());
    p.rect_filled(Rect::from_min_size(rect.min, vec2(rect.width(), lb)), 0.0, Color32::from_white_alpha(42));
}

/// Gestochen scharfe Siebdruck-Beschriftung direkt auf der Metall-Frontplatte.
pub fn siebdruck(p: &Painter, pos: Pos2, anker: Align2, text: &str, gross: bool, stil: &PlattenStil, gedimmt: bool) {
    let col = if gedimmt {
        stil.tinte_sub.gamma_multiply(0.50)
    } else if gross {
        stil.tinte
    } else {
        stil.tinte_sub
    };
    let font = if gross { theme::schrift_bold(9.5) } else { theme::schrift_semibold(8.5) };
    p.text(pos, anker, text, font, col);
}

/// Eingelassene dunkle Messwert-/Wert-Kapsel auf einer farbigen Frontplatte (immer optimal lesbar).
pub fn wert_kapsel(p: &Painter, rect: Rect, text: &str, farbe: Option<Color32>, stil: &PlattenStil) {
    let cr = CornerRadius::same(2);
    p.rect_filled(rect, cr, rgb(0x0d0f13));
    p.rect_stroke(rect, cr, Stroke::new(0.8, Color32::from_white_alpha(38)), StrokeKind::Inside);
    let fg = farbe.unwrap_or(stil.schild_fg);
    widgets::text_gekuerzt(p, rect.shrink2(vec2(3.0, 0.0)), Align2::CENTER_CENTER, text, theme::schrift_medium(9.5), fg);
}

/// Echter gerasterter Chickenhead-Stufendrehschalter: vertikales Ziehen, Mausrad und
/// Linksklick drehen direkt durch alle Stufen; Doppelklick / Strg+Klick setzt auf `standard`;
/// optionaler Rechtsklick öffnet ein Direktwahl-Menü.
#[allow(clippy::too_many_arguments)]
pub fn chickenhead_auswahl(
    ui: &mut Ui,
    mitte: Pos2,
    r: f32,
    id: Id,
    hilfe_prefix: &str,
    stufen_kurz: &[&str],
    menue_texte: &[&str],
    jetzt: usize,
    standard: usize,
    stil: &PlattenStil,
    gedimmt: bool,
) -> Option<usize> {
    let n = menue_texte.len().max(1);
    let jetzt = jetzt.min(n - 1);
    let standard = standard.min(n - 1);
    let hit = Rect::from_center_size(mitte, Vec2::splat((r + 14.0) * 2.0));
    let mut resp = ui.interact(hit, id, if gedimmt { Sense::hover() } else { Sense::click_and_drag() });
    let label = format!("{hilfe_prefix}: {}", menue_texte[jetzt]);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, !gedimmt, &label));
    if !gedimmt {
        resp = resp
            .on_hover_cursor(CursorIcon::ResizeVertical)
            .on_hover_text(format!("{label} · Ziehen, Mausrad oder Klick dreht · Rechtsklick: Direktwahl"));
    }
    let wert = if n <= 1 { 0.5 } else { jetzt as f32 / (n - 1) as f32 };
    let opt = PotiOpt {
        tinte: stil.tinte,
        tinte_sub: stil.tinte_sub,
        zweipolig: false,
        gedimmt,
        striche: 0,
        stufen_texte: Some(stufen_kurz),
        aktiv_stufe: jetzt,
    };
    hardware_poti_zeichnen(
        ui.painter(),
        ui.ctx(),
        mitte,
        r,
        wert,
        PotiArt::Chickenhead,
        &opt,
        !gedimmt && (resp.hovered() || resp.dragged()),
    );
    if gedimmt {
        return None;
    }
    let mut neu = None;
    let roh_id = id.with("stufen-roh");
    if resp.drag_started() {
        ui.ctx().data_mut(|d| d.insert_temp(roh_id, jetzt as f32));
    }
    if resp.dragged() {
        let dy = resp.drag_delta().y;
        if dy != 0.0 {
            let teiler = if ui.input(|i| i.modifiers.shift) { 56.0 } else { 22.0 };
            let mut roh: f32 = ui.ctx().data(|d| d.get_temp(roh_id)).unwrap_or(jetzt as f32);
            roh = (roh - dy / teiler).clamp(0.0, (n - 1) as f32);
            ui.ctx().data_mut(|d| d.insert_temp(roh_id, roh));
            let ziel = roh.round() as usize;
            if ziel != jetzt {
                neu = Some(ziel);
            }
        }
    }
    if resp.drag_stopped() {
        ui.ctx().data_mut(|d| d.remove::<f32>(roh_id));
    }
    if resp.double_clicked() {
        if jetzt != standard {
            neu = Some(standard);
        }
    } else if resp.clicked() {
        let reset = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let ziel = if reset { standard } else { (jetzt + 1) % n };
        if ziel != jetzt {
            neu = Some(ziel);
        }
    }
    let rad = widgets::mausrad(ui, &resp);
    if rad > 0.0 && jetzt + 1 < n {
        neu = Some(jetzt + 1);
    } else if rad < 0.0 && jetzt > 0 {
        neu = Some(jetzt - 1);
    }
    // Optionales Direktwahl-Menü auf Rechtsklick (Linksklick dreht direkt!)
    resp.context_menu(|ui| {
        crate::malen::menue_buendig(ui);
        for (i, t) in menue_texte.iter().enumerate() {
            let haken = if i == jetzt { crate::malen::HAKEN } else { "" };
            if crate::malen::menue_eintrag(ui, t, haken, true).clicked() {
                if i != jetzt {
                    neu = Some(i);
                }
                ui.close();
            }
        }
    });
    neu
}

/// Hardware-stilisierte dunkle Auswahl-Kapsel auf der farbigen Metall-Frontplatte (z. B. Schaltung).
#[allow(clippy::too_many_arguments)]
pub fn schaltung_auswahl(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    hilfe_prefix: &str,
    menue_texte: &[&str],
    jetzt: usize,
    stil: &PlattenStil,
) -> Option<usize> {
    let n = menue_texte.len().max(1);
    let jetzt = jetzt.min(n - 1);
    let resp = ui.interact(rect, id, Sense::click());
    let aktuell = menue_texte[jetzt];
    let label = format!("{hilfe_prefix}: {aktuell}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &label));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let p = ui.painter();
    let cr = CornerRadius::same(3);
    let bg = if offen || resp.hovered() { rgb(0x1b1e25) } else { rgb(0x111318) };
    let rand = if offen { stil.akzent } else if resp.hovered() { Color32::from_white_alpha(120) } else { Color32::from_white_alpha(58) };
    p.rect_filled(rect, cr, bg);
    p.rect_stroke(rect, cr, Stroke::new(1.0, rand), StrokeKind::Inside);
    let pfeil = Rect::from_center_size(pos2(rect.right() - 10.0, rect.center().y), vec2(theme::ICON_S, theme::ICON_S));
    widgets::text_gekuerzt(
        p,
        Rect::from_x_y_ranges(rect.left() + 6.0..=pfeil.left() - 3.0, rect.y_range()),
        Align2::LEFT_CENTER,
        aktuell,
        theme::schrift_semibold(theme::FS_KLEIN),
        rgb(0xf3f0e6),
    );
    widgets::icon(p, pfeil, widgets::Icon::Pfeil, if offen || resp.hovered() { Color32::WHITE } else { rgb(0xaab0bc) });
    let mut neu = None;
    egui::Popup::menu(&resp)
        .frame(crate::malen::menue_rahmen())
        .gap(theme::abstand::XS)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(rect.width().max(220.0))
        .show(|ui| {
            crate::malen::menue_buendig(ui);
            for (i, t) in menue_texte.iter().enumerate() {
                let haken = if i == jetzt { crate::malen::HAKEN } else { "" };
                if crate::malen::menue_eintrag(ui, t, haken, true).clicked() {
                    if i != jetzt {
                        neu = Some(i);
                    }
                    ui.close();
                }
            }
        });
    neu
}

/// Bauart des Pilot-Lämpchens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LampeArt {
    /// Facettiertes glühendes rotes Glas-Juwel (Kompressor, Transient-Shaper)
    JuwelRot,
    /// Glühendes Opal-Weiß-Pilot-Lämpchen (Clipper)
    OpalWeiss,
}

/// Zeichnet ein Pilot-Lämpchen inklusive gebackenem Lichtschein auf der Frontplatte (1 Quad!).
pub fn pilot_lampe(p: &Painter, ctx: &egui::Context, mitte: Pos2, radius: f32, art: LampeArt, an: bool) {
    let a = atlas(ctx);
    let tex = match (art, an) {
        (LampeArt::JuwelRot, true) => &a.juwel_rot_an,
        (LampeArt::JuwelRot, false) => &a.juwel_rot_aus,
        (LampeArt::OpalWeiss, true) => &a.opal_weiss_an,
        (LampeArt::OpalWeiss, false) => &a.opal_weiss_aus,
    };
    // Im 64×64-Sprite ist die Glaskuppel r_sprite = 0.19 der Breite (Rest = Halo-Spill!)
    let quad = Rect::from_center_size(mitte, Vec2::splat(radius / 0.19));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    p.image(tex.id(), quad, uv, Color32::WHITE);
}

/// Verchromter Metall-Kippschalter (Bat-Handle Toggle) als 1 Textur-Quad + Siebdruck-Labels.
#[allow(clippy::too_many_arguments)]
pub fn kippschalter(
    ui: &mut Ui,
    mitte: Pos2,
    id: Id,
    an: bool,
    label_oben: &str,
    label_unten: &str,
    tinte: Color32,
    hilfe: &str,
) -> Response {
    let hit = Rect::from_center_size(mitte, vec2(32.0, 44.0));
    let resp = ui.interact(hit, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, hilfe));
    let a = atlas(ui.ctx());
    let tex = if an { &a.kipp_an } else { &a.kipp_aus };
    let quad = Rect::from_center_size(mitte, vec2(20.0, 40.0));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let p = ui.painter();
    p.image(tex.id(), quad, uv, Color32::WHITE);
    let font = theme::schrift_bold(8.0);
    if !label_oben.is_empty() {
        p.text(pos2(mitte.x, mitte.y - 19.0), Align2::CENTER_CENTER, label_oben, font.clone(), if an { Color32::WHITE } else { tinte });
    }
    if !label_unten.is_empty() {
        p.text(pos2(mitte.x, mitte.y + 19.0), Align2::CENTER_CENTER, label_unten, font, if !an { Color32::WHITE } else { tinte });
    }
    resp
}

/// Eingelassene 12-Segment-Clip-LED-Leiste (Clipper OSY-108).
pub fn clip_led_zeile(p: &Painter, rect: Rect, anteil: f32, umgangen: bool) {
    let cr = CornerRadius::same(3);
    p.rect_filled(rect, cr, rgb(0x0b0c0e));
    p.rect_stroke(rect, cr, Stroke::new(1.0, Color32::from_white_alpha(38)), StrokeKind::Inside);
    let innen = rect.shrink2(vec2(5.0, 3.0));
    let n = 12usize;
    let schritt = innen.width() / n as f32;
    let aktiv_n = if umgangen { 0 } else { (anteil.clamp(0.0, 1.0) * n as f32).round() as usize };
    let r = (innen.height() * 0.38).clamp(2.2, 4.2);
    for i in 0..n {
        let c = pos2(innen.left() + (i as f32 + 0.5) * schritt, innen.center().y);
        let an = i < aktiv_n;
        let col = if !an {
            rgb(0x1f2228)
        } else if i < 5 {
            rgb(0x28c76f)
        } else if i < 8 {
            rgb(0xe8a825)
        } else if i < 10 {
            rgb(0xff5a1f)
        } else {
            rgb(0xff3328)
        };
        p.circle_filled(c, r, col);
        if an {
            p.circle_filled(c + vec2(-r * 0.25, -r * 0.25), r * 0.36, Color32::from_white_alpha(150));
        }
    }
}

/// Kleiner hardware-stilisierter Siebdruck-Knopf auf der farbigen Metallplatte (z. B. Schaltungstyp, Limiter).
pub fn metall_knopf(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    text: &str,
    hilfe: &str,
    an: bool,
    stil: &PlattenStil,
) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, hilfe));
    let p = ui.painter();
    let hover = resp.hovered();
    let (bg, fg, rand) = if an {
        (rgb(0xf2ead7), rgb(0x17181b), rgb(0xffffff))
    } else if hover {
        (Color32::from_black_alpha(120), Color32::WHITE, Color32::from_white_alpha(110))
    } else {
        (Color32::from_black_alpha(86), stil.tinte, Color32::from_white_alpha(55))
    };
    let cr = CornerRadius::same(2);
    p.rect_filled(rect, cr, bg);
    p.rect_stroke(rect, cr, Stroke::new(1.0, rand), StrokeKind::Inside);
    widgets::text_gekuerzt(p, rect.shrink2(vec2(3.0, 0.0)), Align2::CENTER_CENTER, text, theme::schrift_semibold(theme::FS_KLEIN), fg);
    resp
}

/// Feiner dunkler Instrumenten-Rahmen direkt auf der Warm-Creme-Plattenfront (klassisches
/// europäisches Studio-Layout).
pub fn platte_innenrahmen(p: &Painter, rect: Rect) {
    let innen = rect.shrink(7.0);
    if innen.width() > 20.0 && innen.height() > 20.0 {
        p.rect_stroke(innen, CornerRadius::same(4), Stroke::new(1.0, rgba(0x24221e, 140)), StrokeKind::Inside);
    }
}

/// Kontrastsicherer Hardware-Knopf für helle Frontplatten wie Warm-Creme (aktiv: Studio-Rot
/// mit hellem Siebdruck; inaktiv: tiefes Anthrazit mit warmem Creme-Siebdruck).
pub fn platte_knopf(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    text: &str,
    hilfe: &str,
    an: bool,
    stil: &PlattenStil,
) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, hilfe));
    let p = ui.painter();
    let hover = resp.hovered();
    let (bg, fg, rand) = if an {
        (stil.akzent, rgb(0xfbf7ee), rgb(0x7c1511))
    } else if hover {
        (rgb(0x28292e), rgb(0xf5efe0), rgba(0x24221e, 220))
    } else {
        (rgb(0x1b1c20), rgb(0xe6dec9), rgba(0x24221e, 180))
    };
    let cr = CornerRadius::same(3);
    p.rect_filled(rect, cr, bg);
    p.rect_stroke(rect, cr, Stroke::new(1.0, rand), StrokeKind::Inside);
    widgets::text_gekuerzt(p, rect.shrink2(vec2(3.0, 0.0)), Align2::CENTER_CENTER, text, theme::schrift_semibold(theme::FS_KLEIN), fg);
    resp
}

/// Kontrastsicherer verchromter Metall-Kippschalter für helle und dunkle Frontplatten:
/// auf hellen Platten leuchtet der aktive Text in Studio-Rot/Dunkel-Tinte statt Weiß.
#[allow(clippy::too_many_arguments)]
pub fn kippschalter_platte(
    ui: &mut Ui,
    mitte: Pos2,
    id: Id,
    an: bool,
    label_oben: &str,
    label_unten: &str,
    stil: &PlattenStil,
    hilfe: &str,
) -> Response {
    let hit = Rect::from_center_size(mitte, vec2(36.0, 44.0));
    let resp = ui.interact(hit, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, hilfe));
    let a = atlas(ui.ctx());
    let tex = if an { &a.kipp_an } else { &a.kipp_aus };
    let quad = Rect::from_center_size(mitte, vec2(18.0, 36.0));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let p = ui.painter();
    p.image(tex.id(), quad, uv, Color32::WHITE);
    let font = theme::schrift_bold(8.0);
    let aktiv_col = if stil.ist_hell { stil.akzent } else { Color32::WHITE };
    let inaktiv_col = stil.tinte_sub;
    if !label_oben.is_empty() {
        p.text(pos2(mitte.x, mitte.y - 19.0), Align2::CENTER_CENTER, label_oben, font.clone(), if an { aktiv_col } else { inaktiv_col });
    }
    if !label_unten.is_empty() {
        p.text(pos2(mitte.x, mitte.y + 19.0), Align2::CENTER_CENTER, label_unten, font, if !an { stil.tinte } else { inaktiv_col });
    }
    resp
}

/// Mechanisches vertikales Nachhallzeit-Anzeigefenster der Warm-Creme-Platte (Vorbild klassische
/// Dämpfungsplatten-Skala): dunkle Metallfassung, warmes Skalenpapier mit logarithmischen
/// Zeitmarken (`0,5 s … 30 s`) und direkt ziehbarer roter Zeigerbalken.
/// `wert` und `standard` sind normiert `0..=1` (0 = kurz unten, 1 = lang oben).
#[allow(clippy::too_many_arguments)]
pub fn platte_zeit_skala(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    name: &str,
    info_wert: f64,
    wert: &mut f64,
    standard: f64,
    gedimmt: bool,
) -> Response {
    let mut resp = ui.interact(rect, id, if gedimmt { Sense::hover() } else { Sense::click_and_drag() });
    resp.widget_info(|| egui::WidgetInfo::slider(!gedimmt, info_wert, name));
    let innen = rect.shrink(4.0);
    let skala_top = innen.top() + 8.0;
    let skala_bot = innen.bottom() - 8.0;
    let skala_h = (skala_bot - skala_top).max(16.0);

    if !gedimmt {
        let alt = *wert;
        let fein = ui.input(|i| i.modifiers.shift);
        if resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if fein {
                    let dy = resp.drag_delta().y as f64;
                    *wert = (*wert - dy / (skala_h as f64 * 4.0)).clamp(0.0, 1.0);
                } else {
                    *wert = ((skala_bot - pos.y) / skala_h).clamp(0.0, 1.0) as f64;
                }
            }
        } else if resp.clicked()
            && !resp.double_clicked()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            if ui.input(|i| i.modifiers.command) {
                *wert = standard;
            } else {
                *wert = ((skala_bot - pos.y) / skala_h).clamp(0.0, 1.0) as f64;
            }
        }
        let rad = widgets::mausrad(ui, &resp) as f64;
        if rad != 0.0 {
            *wert = (*wert + rad * if fein { 0.008 } else { 0.03 }).clamp(0.0, 1.0);
        }
        if resp.double_clicked() {
            *wert = standard;
        }
        if *wert != alt {
            resp.mark_changed();
        }
    }

    let p = ui.painter();
    let cr = CornerRadius::same(3);
    // 1. Sockelschatten + tiefschwarzer Metallrahmen
    p.rect_filled(rect.translate(vec2(1.0, 2.0)), cr, Color32::from_black_alpha(95));
    p.rect_filled(rect, cr, rgb(0x1b1c20));
    p.rect_stroke(rect, cr, Stroke::new(1.0, rgb(0x3a3c42)), StrokeKind::Inside);

    // 2. Warmes creme-farbenes Skalenpapier (links) + versenkte mechanische Zeigerbahn (rechts),
    //    damit der rote Dämpfer-Zeiger niemals eine Ziffer verdeckt.
    if innen.width() > 24.0 && innen.height() > 20.0 {
        let mut mesh = Mesh::default();
        let top_c = rgb(0xebe4d1);
        let bot_c = rgb(0xcfc6af);
        mesh.colored_vertex(innen.left_top(), top_c);
        mesh.colored_vertex(innen.right_top(), top_c);
        mesh.colored_vertex(innen.left_bottom(), bot_c);
        mesh.colored_vertex(innen.right_bottom(), bot_c);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
        p.add(Shape::mesh(mesh));
        p.rect_stroke(innen, CornerRadius::same(2), Stroke::new(0.9, Color32::from_black_alpha(120)), StrokeKind::Inside);

        let schmal = innen.width() < 60.0;
        let bahn_rand = if schmal { 2.5 } else { 3.5 };
        let bahn_b = (innen.width() * 0.28).clamp(14.0, 24.0);
        let schnabel_spalt = if schmal { 4.0 } else { 5.5 };
        let tick_lang = if schmal { 4.0 } else { 6.0 };
        let tick_kurz = if schmal { 2.4 } else { 3.5 };

        let bahn_r = Rect::from_min_max(
            pos2(innen.right() - bahn_rand - bahn_b, innen.top() + 3.0),
            pos2(innen.right() - bahn_rand, innen.bottom() - 3.0),
        );
        let strich_rechts = bahn_r.left() - schnabel_spalt;
        let ziffer_rechts = strich_rechts - tick_lang - if schmal { 2.0 } else { 3.0 };

        // 3. Feine Teilstriche + logarithmische Sekunden-Marken strikt links neben der Zeigerbahn
        let log_min = 200.0f64.ln();
        let log_max = 30_000.0f64.ln();
        let tinte = rgb(0x26231d);
        let tinte_fein = rgba(0x26231d, 115);
        let tinte_haupt = rgba(0x26231d, 200);
        let font = theme::schrift_bold(if schmal { 7.5 } else { 8.0 });

        for i in 0..=16 {
            let y = skala_bot - (i as f32 / 16.0) * skala_h;
            let len = if i % 4 == 0 { tick_kurz + 1.0 } else { tick_kurz };
            p.line_segment(
                [pos2(strich_rechts - len, y), pos2(strich_rechts, y)],
                Stroke::new(0.7, tinte_fein),
            );
        }

        let marken: &[(f64, &str)] = if skala_h >= 94.0 {
            &[(500.0, "0,5"), (1000.0, "1"), (2000.0, "2"), (4500.0, "4,5"), (10_000.0, "10"), (25_000.0, "25")]
        } else if skala_h >= 46.0 {
            &[(500.0, "0,5"), (2000.0, "2"), (8000.0, "8"), (25_000.0, "25")]
        } else if skala_h >= 34.0 {
            &[(500.0, "0,5"), (4000.0, "4"), (25_000.0, "25")]
        } else {
            &[(500.0, "0,5"), (25_000.0, "25")]
        };
        for &(ms, lbl) in marken {
            let norm = ((ms.ln() - log_min) / (log_max - log_min)).clamp(0.0, 1.0) as f32;
            let y = skala_bot - norm * skala_h;
            p.line_segment(
                [pos2(strich_rechts - tick_lang, y), pos2(strich_rechts, y)],
                Stroke::new(1.1, tinte_haupt),
            );
            p.text(pos2(ziffer_rechts, y), Align2::RIGHT_CENTER, lbl, font.clone(), tinte);
        }

        // 4. Versenkte mechanische Führungsschiene rechts im Skalenfenster
        let bahn_cr = CornerRadius::same(2);
        p.rect_filled(bahn_r, bahn_cr, rgb(0x1c1e23));
        p.rect_stroke(bahn_r, bahn_cr, Stroke::new(0.8, rgba(0x5a564c, 190)), StrokeKind::Inside);
        // Innere Führungsschiene (dunkler Schlitz + feine Metallkante)
        let schiene_x = bahn_r.center().x;
        p.line_segment(
            [pos2(schiene_x, bahn_r.top() + 3.0), pos2(schiene_x, bahn_r.bottom() - 3.0)],
            Stroke::new(2.0, rgb(0x101114)),
        );
        p.line_segment(
            [pos2(schiene_x + 1.0, bahn_r.top() + 3.0), pos2(schiene_x + 1.0, bahn_r.bottom() - 3.0)],
            Stroke::new(0.7, rgba(0x888c96, 95)),
        );

        // 5. Mechanischer roter Dämpfer-Schlitten in der Bahn + präziser Zeigerschnabel bis an die Teilstriche
        let y_ind = skala_bot - (*wert as f32).clamp(0.0, 1.0) * skala_h;
        let schlitten_h = if innen.height() >= 90.0 { 9.0 } else { 6.6 };
        let bar = Rect::from_min_max(
            pos2(bahn_r.left() + 1.5, y_ind - schlitten_h * 0.5),
            pos2(bahn_r.right() - 1.5, y_ind + schlitten_h * 0.5),
        );
        p.rect_filled(bar.translate(vec2(0.0, 1.5)), CornerRadius::same(1), Color32::from_black_alpha(120));
        let rot = if gedimmt { rgb(0x88524e) } else { rgb(0xc9251e) };
        let rot_hell = if gedimmt { rgb(0xaa7c78) } else { rgb(0xff8e7b) };
        let rot_tief = if gedimmt { rgb(0x5a3431) } else { rgb(0x7c120d) };
        p.rect_filled(bar, CornerRadius::same(1), rot);
        p.line_segment([pos2(bar.left() + 0.8, bar.top() + 0.8), pos2(bar.right() - 0.8, bar.top() + 0.8)], Stroke::new(0.9, rot_hell));
        p.line_segment([pos2(bar.left() + 0.8, bar.bottom() - 0.8), pos2(bar.right() - 0.8, bar.bottom() - 0.8)], Stroke::new(0.9, rot_tief));
        // Feiner heller Ablesestrich exakt in der Mitte des Schlittens
        p.line_segment(
            [pos2(bar.left() + 2.0, y_ind), pos2(bar.right() - 2.0, y_ind)],
            Stroke::new(0.9, rgba(0xf7efe0, 210)),
        );

        // Roter Zeigerschnabel zeigt von der Bahn nach links exakt bis an die Teilstrich-Spitzen
        let spitz_x = strich_rechts + 0.5;
        let basis_x = bahn_r.left() + 2.0;
        let halbe_h = if schmal { 2.6 } else { 3.2 };
        p.add(Shape::convex_polygon(
            vec![pos2(spitz_x, y_ind + 1.0), pos2(basis_x, y_ind - halbe_h + 1.0), pos2(basis_x, y_ind + halbe_h + 1.0)],
            Color32::from_black_alpha(75),
            Stroke::NONE,
        ));
        p.add(Shape::convex_polygon(
            vec![pos2(spitz_x, y_ind), pos2(basis_x, y_ind - halbe_h), pos2(basis_x, y_ind + halbe_h)],
            rot,
            Stroke::NONE,
        ));

        if resp.hovered() || resp.dragged() {
            p.rect_stroke(innen, CornerRadius::same(2), Stroke::new(1.0, rgba(0xc9251e, 180)), StrokeKind::Inside);
        }
    }
    resp
}

/// Dunkle Hardware-Kapsel für das kategorisierte Preset-Menü auf der Warm-Creme-Frontplatte.
pub fn platte_kapsel_zeichnen(p: &Painter, rect: Rect, text: &str, offen: bool, hover: bool, stil: &PlattenStil) {
    let cr = CornerRadius::same(3);
    let bg = if offen || hover { rgb(0x25272d) } else { rgb(0x191b20) };
    let rand = if offen { stil.akzent } else if hover { rgba(0x24221e, 230) } else { rgba(0x24221e, 180) };
    p.rect_filled(rect, cr, bg);
    p.rect_stroke(rect, cr, Stroke::new(1.0, rand), StrokeKind::Inside);
    let pfeil = Rect::from_center_size(pos2(rect.right() - 10.0, rect.center().y), vec2(theme::ICON_S, theme::ICON_S));
    widgets::text_gekuerzt(
        p,
        Rect::from_x_y_ranges(rect.left() + 6.0..=pfeil.left() - 3.0, rect.y_range()),
        Align2::LEFT_CENTER,
        text,
        theme::schrift_semibold(theme::FS_KLEIN),
        rgb(0xf2ebd8),
    );
    widgets::icon(p, pfeil, widgets::Icon::Pfeil, if offen || hover { Color32::WHITE } else { rgb(0xb8b2a2) });
}

// ---------------------------------------------------------------------------
// Prozedurale Textur-Generatoren (laufen exakt 1× beim ersten Start!)
// ---------------------------------------------------------------------------

struct Rng(u32);
impl Rng {
    fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 as f32) / 4_294_967_296.0
    }
}

fn bild_lack_koernung(size: usize) -> ColorImage {
    let mut rng = Rng(0x51a7_3c11);
    let mut px = vec![Color32::TRANSPARENT; size * size];
    for p in &mut px {
        let n = rng.next_f32() - 0.5;
        let speck = rng.next_f32();
        if speck > 0.982 {
            *p = Color32::from_white_alpha(26);
        } else if speck < 0.018 {
            *p = Color32::from_black_alpha(32);
        } else if n > 0.0 {
            *p = Color32::from_white_alpha((n * 24.0) as u8);
        } else {
            *p = Color32::from_black_alpha((-n * 28.0) as u8);
        }
    }
    ColorImage::new([size, size], px)
}

fn bild_buerst_metall(size: usize) -> ColorImage {
    let mut rng = Rng(0x9e37_79b9);
    let mut px = vec![Color32::TRANSPARENT; size * size];
    for y in 0..size {
        let row = (rng.next_f32() - 0.5) * 0.9;
        let mut streak = 0.0f32;
        for x in 0..size {
            streak = streak * 0.88 + (rng.next_f32() - 0.5) * 0.55;
            let v = row + streak;
            px[y * size + x] = if v >= 0.0 {
                Color32::from_white_alpha((v.min(1.0) * 26.0) as u8)
            } else {
                Color32::from_black_alpha(((-v).min(1.0) * 28.0) as u8)
            };
        }
    }
    ColorImage::new([size, size], px)
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)).round() as u8
}

fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [lerp_u8(a[0], b[0], t), lerp_u8(a[1], b[1], t), lerp_u8(a[2], b[2], t)]
}

fn bild_vu_hintergrund(w: usize, h: usize) -> ColorImage {
    let mut px = vec![Color32::BLACK; w * h];
    let c0 = [255, 246, 198];
    let c1 = [248, 220, 140];
    let c2 = [216, 182, 107];
    let c3 = [166, 136, 74];
    for y in 0..h {
        let ny = y as f32 / (h - 1) as f32;
        for x in 0..w {
            let nx = x as f32 / (w - 1) as f32;
            // Warmes Glühbirnenlicht von unten Mitte
            let dx = (nx - 0.5) * 1.15;
            let dy = (ny - 1.05) * 0.95;
            let dist = (dx * dx + dy * dy).sqrt().clamp(0.0, 1.25) / 1.25;
            let mut c = if dist < 0.35 {
                lerp_rgb(c0, c1, dist / 0.35)
            } else if dist < 0.75 {
                lerp_rgb(c1, c2, (dist - 0.35) / 0.40)
            } else {
                lerp_rgb(c2, c3, (dist - 0.75) / 0.25)
            };
            // Eingebackener Innen-Rahmenschatten oben und seitlich
            let top_sh = (1.0 - ny / 0.18).clamp(0.0, 1.0) * 0.40;
            let side_sh = ((1.0 - nx / 0.08).clamp(0.0, 1.0) + (1.0 - (1.0 - nx) / 0.08).clamp(0.0, 1.0)).min(1.0) * 0.30;
            let shade = (1.0 - (top_sh + side_sh).min(0.65)).clamp(0.35, 1.0);
            c = [(c[0] as f32 * shade) as u8, (c[1] as f32 * shade) as u8, (c[2] as f32 * shade) as u8];
            // Gekrümmter Glas-Reflex oben links
            let diag = nx * 0.65 + ny * 0.85;
            if diag < 0.44 {
                let g = (1.0 - diag / 0.44).powf(1.4) * 0.26;
                c = lerp_rgb(c, [255, 255, 255], g);
            }
            px[y * w + x] = Color32::from_rgb(c[0], c[1], c[2]);
        }
    }
    ColorImage::new([w, h], px)
}

fn bild_poti_massiv(size: usize) -> ColorImage {
    let mut px = vec![Color32::TRANSPARENT; size * size];
    let c = (size as f32) * 0.5;
    let r = (size as f32) * 0.365;
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5 - c;
            let fy = y as f32 + 0.5 - c;
            let d = (fx * fx + fy * fy).sqrt();
            // 1. Gerichteter Schattenwurf nach unten rechts
            let sdx = fx - r * 0.20;
            let sdy = fy - r * 0.28;
            let sd = (sdx * sdx + sdy * sdy).sqrt();
            let mut out = Color32::TRANSPARENT;
            if sd < r * 1.28 {
                let t = (1.0 - (sd / (r * 1.28)).powf(2.2)).clamp(0.0, 1.0);
                out = Color32::from_black_alpha((t * 155.0) as u8);
            }
            // Enger Kontaktschatten
            let cd = ((fx - 1.0).powi(2) + (fy - 2.0).powi(2)).sqrt();
            if cd < r + 1.5 {
                let aa = ((r + 1.5 - cd) / 1.5).clamp(0.0, 1.0);
                let a = (aa * 165.0) as u8;
                if a > out.a() {
                    out = Color32::from_black_alpha(a);
                }
            }
            // 2. Bakelit-Körper
            if d <= r + 0.8 {
                let aa = ((r + 0.8 - d) / 1.2).clamp(0.0, 1.0);
                let l = ((fx + fy) / (2.0 * r) + 0.5).clamp(0.0, 1.0);
                let col = if d > r * 0.86 {
                    // Abgeschrägter Bakelit-Kragen
                    lerp_rgb([64, 68, 76], [10, 11, 14], l)
                } else if d > r * 0.80 {
                    // Feiner Licht-Chamfer oben links
                    lerp_rgb([92, 96, 106], [16, 18, 22], l)
                } else {
                    // Matte tiefschwarze Bakelit-Krone
                    lerp_rgb([46, 49, 56], [16, 18, 22], l)
                };
                let alpha = (aa * 255.0) as u8;
                let pr = ((col[0] as u32 * alpha as u32) / 255) as u8;
                let pg = ((col[1] as u32 * alpha as u32) / 255) as u8;
                let pb = ((col[2] as u32 * alpha as u32) / 255) as u8;
                out = if alpha == 255 {
                    Color32::from_rgb(col[0], col[1], col[2])
                } else {
                    Color32::from_rgba_premultiplied(pr, pg, pb, alpha.max(out.a()))
                };
            }
            px[y * size + x] = out;
        }
    }
    ColorImage::new([size, size], px)
}

fn bild_poti_geriffelt(size: usize) -> ColorImage {
    let mut px = vec![Color32::TRANSPARENT; size * size];
    let c = (size as f32) * 0.5;
    let r = (size as f32) * 0.365;
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5 - c;
            let fy = y as f32 + 0.5 - c;
            let d = (fx * fx + fy * fy).sqrt();
            let ang = fy.atan2(fx);
            // 10 klassische Riffel-Mulden
            let r_flute = r * (0.935 + 0.065 * (10.0 * ang).cos());
            let mut out = Color32::TRANSPARENT;
            // Schatten
            let sd = ((fx - r * 0.18).powi(2) + (fy - r * 0.26).powi(2)).sqrt();
            if sd < r * 1.25 {
                let t = (1.0 - (sd / (r * 1.25)).powf(2.2)).clamp(0.0, 1.0);
                out = Color32::from_black_alpha((t * 150.0) as u8);
            }
            if d <= r_flute + 0.8 {
                let aa = ((r_flute + 0.8 - d) / 1.2).clamp(0.0, 1.0);
                let l = ((fx + fy) / (2.0 * r) + 0.5).clamp(0.0, 1.0);
                let col = if d < r * 0.42 {
                    // Gebürstetes Silber-Inlay in der Mitte
                    let sheen = (1.0 - ((fx + r * 0.12).powi(2) + (fy + r * 0.12).powi(2)).sqrt() / (r * 0.7)).clamp(0.0, 1.0);
                    lerp_rgb([125, 130, 138], [218, 222, 228], sheen)
                } else if d < r * 0.47 {
                    [20, 22, 26]
                } else {
                    // Riffelung moduliert das Licht leicht je Mulde
                    let f_hi = 0.5 + 0.5 * (10.0 * ang + 0.6).sin();
                    let base = lerp_rgb([54, 58, 66], [13, 15, 18], l);
                    lerp_rgb(base, [82, 86, 96], f_hi * 0.28 * (1.0 - l))
                };
                let alpha = (aa * 255.0) as u8;
                out = if alpha == 255 {
                    Color32::from_rgb(col[0], col[1], col[2])
                } else {
                    let pr = ((col[0] as u32 * alpha as u32) / 255) as u8;
                    let pg = ((col[1] as u32 * alpha as u32) / 255) as u8;
                    let pb = ((col[2] as u32 * alpha as u32) / 255) as u8;
                    Color32::from_rgba_premultiplied(pr, pg, pb, alpha.max(out.a()))
                };
            }
            px[y * size + x] = out;
        }
    }
    ColorImage::new([size, size], px)
}

fn bild_chickenhead_sockel(size: usize) -> ColorImage {
    let mut px = vec![Color32::TRANSPARENT; size * size];
    let c = (size as f32) * 0.5;
    let r = (size as f32) * 0.34;
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5 - c;
            let fy = y as f32 + 0.5 - c;
            let d = (fx * fx + fy * fy).sqrt();
            let sd = ((fx - r * 0.16).powi(2) + (fy - r * 0.24).powi(2)).sqrt();
            let mut out = Color32::TRANSPARENT;
            if sd < r * 1.25 {
                let t = (1.0 - (sd / (r * 1.25)).powf(2.0)).clamp(0.0, 1.0);
                out = Color32::from_black_alpha((t * 140.0) as u8);
            }
            if d <= r {
                let l = ((fx + fy) / (2.0 * r) + 0.5).clamp(0.0, 1.0);
                let col = lerp_rgb([56, 60, 68], [14, 15, 18], l);
                out = Color32::from_rgb(col[0], col[1], col[2]);
            }
            px[y * size + x] = out;
        }
    }
    ColorImage::new([size, size], px)
}

fn bild_schraube(size: usize) -> ColorImage {
    let mut px = vec![Color32::TRANSPARENT; size * size];
    let c = (size as f32) * 0.5;
    let r = (size as f32) * 0.36;
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5 - c;
            let fy = y as f32 + 0.5 - c;
            let d = (fx * fx + fy * fy).sqrt();
            let sd = ((fx - 1.0).powi(2) + (fy - 1.5).powi(2)).sqrt();
            let mut out = Color32::TRANSPARENT;
            if sd < r + 1.8 {
                let t = ((r + 1.8 - sd) / 1.8).clamp(0.0, 1.0);
                out = Color32::from_black_alpha((t * 120.0) as u8);
            }
            if d <= r {
                let l = ((fx + fy) / (2.0 * r) + 0.5).clamp(0.0, 1.0);
                let mut col = lerp_rgb([224, 229, 236], [68, 72, 80], l);
                // Gedrehter Schlitz (Winkel 32°)
                let (sa, ca) = (0.55f32.sin(), 0.55f32.cos());
                let rx = fx * ca + fy * sa;
                let ry = -fx * sa + fy * ca;
                if rx.abs() < r * 0.78 && ry.abs() < 1.25 {
                    col = [26, 28, 33];
                } else if rx.abs() < r * 0.74 && (ry - 1.4).abs() < 0.65 {
                    col = [235, 238, 244];
                }
                out = Color32::from_rgb(col[0], col[1], col[2]);
            }
            px[y * size + x] = out;
        }
    }
    ColorImage::new([size, size], px)
}

fn bild_pilot_lampe(size: usize, art: LampeArt, an: bool) -> ColorImage {
    let mut px = vec![Color32::TRANSPARENT; size * size];
    let c = (size as f32) * 0.5;
    let r = (size as f32) * 0.19;
    let r_bezel = r * 1.38;
    let r_halo = r * 2.55;
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5 - c;
            let fy = y as f32 + 0.5 - c;
            let d = (fx * fx + fy * fy).sqrt();
            let mut out = Color32::TRANSPARENT;
            // 1. Gebackener Lichtschein auf der Frontplatte (0 Live-Blur!)
            if an && d < r_halo {
                let t = (1.0 - d / r_halo).powf(2.2);
                let a = (t * if art == LampeArt::JuwelRot { 145.0 } else { 115.0 }) as u8;
                let hc = if art == LampeArt::JuwelRot { [255, 58, 36] } else { [255, 248, 224] };
                out = Color32::from_rgba_premultiplied(
                    ((hc[0] as u32 * a as u32) / 255) as u8,
                    ((hc[1] as u32 * a as u32) / 255) as u8,
                    ((hc[2] as u32 * a as u32) / 255) as u8,
                    a,
                );
            }
            // 2. Fassungs-Ring (Chrom bei rotem Juwel, Schwarz-Eloxal bei Opal-Weiß)
            if d <= r_bezel && d > r {
                let l = ((fx + fy) / (2.0 * r_bezel) + 0.5).clamp(0.0, 1.0);
                let col = match art {
                    LampeArt::JuwelRot => lerp_rgb([238, 241, 246], [52, 56, 64], l),
                    LampeArt::OpalWeiss => lerp_rgb([84, 88, 96], [12, 14, 17], l),
                };
                out = Color32::from_rgb(col[0], col[1], col[2]);
            }
            // 3. Glaskuppel + Facetten + Glanzpunkt
            if d <= r {
                let gx = fx + r * 0.22;
                let gy = fy + r * 0.24;
                let gd = ((gx * gx + gy * gy).sqrt() / r).clamp(0.0, 1.0);
                let mut col = match (art, an) {
                    (LampeArt::JuwelRot, true) => {
                        if gd < 0.30 {
                            lerp_rgb([255, 242, 222], [255, 72, 44], gd / 0.30)
                        } else if gd < 0.72 {
                            lerp_rgb([255, 72, 44], [184, 16, 12], (gd - 0.30) / 0.42)
                        } else {
                            lerp_rgb([184, 16, 12], [74, 6, 6], (gd - 0.72) / 0.28)
                        }
                    }
                    (LampeArt::JuwelRot, false) => lerp_rgb([112, 36, 34], [42, 10, 10], gd),
                    (LampeArt::OpalWeiss, true) => {
                        if gd < 0.55 {
                            lerp_rgb([255, 255, 255], [242, 238, 224], gd / 0.55)
                        } else {
                            lerp_rgb([242, 238, 224], [164, 158, 144], (gd - 0.55) / 0.45)
                        }
                    }
                    (LampeArt::OpalWeiss, false) => lerp_rgb([146, 142, 134], [68, 66, 60], gd),
                };
                // Facetten-Glanz auf rotem Glas-Juwel
                if art == LampeArt::JuwelRot {
                    let ang = fy.atan2(fx);
                    let facet = ((6.0 * ang).cos()).abs();
                    if facet > 0.92 && d > r * 0.22 {
                        col = lerp_rgb(col, [255, 255, 255], 0.22);
                    }
                }
                // Crisp Specular Highlight oben links
                let hx = (fx + r * 0.28) / (r * 0.30);
                let hy = (fy + r * 0.30) / (r * 0.18);
                if hx * hx + hy * hy < 1.0 {
                    col = lerp_rgb(col, [255, 255, 255], 0.65);
                }
                out = Color32::from_rgb(col[0], col[1], col[2]);
            }
            px[y * size + x] = out;
        }
    }
    ColorImage::new([size, size], px)
}

fn bild_kippschalter(w: usize, h: usize, an: bool) -> ColorImage {
    let mut px = vec![Color32::TRANSPARENT; w * h];
    let cx = (w as f32) * 0.5;
    let cy = (h as f32) * 0.5;
    let tip_y = if an { cy - 17.0 } else { cy + 17.0 };
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 + 0.5 - cx;
            let fy = y as f32 + 0.5 - cy;
            let d = (fx * fx + fy * fy).sqrt();
            let mut out = Color32::TRANSPARENT;
            // Sechskantmutter (Chrom) + Schatten
            let hex_r = {
                let a = fy.atan2(fx);
                let sec = (a + PI) / (PI / 3.0);
                let f = (sec - sec.floor() - 0.5) * (PI / 3.0);
                10.8 / f.cos().max(0.866)
            };
            if d < hex_r + 1.8 && ((fx - 1.0).powi(2) + (fy - 1.8).powi(2)).sqrt() < hex_r + 1.5 {
                out = Color32::from_black_alpha(110);
            }
            if d <= hex_r {
                let l = ((fx + fy) / 22.0 + 0.5).clamp(0.0, 1.0);
                let col = lerp_rgb([234, 238, 244], [68, 72, 82], l);
                out = Color32::from_rgb(col[0], col[1], col[2]);
            }
            if d <= 5.8 {
                out = Color32::from_rgb(20, 22, 26);
            }
            // Kipphebel-Schatten & verchromter Schaft
            let y_min = cy.min(tip_y);
            let y_max = cy.max(tip_y);
            let py = y as f32 + 0.5;
            if py >= y_min - 1.0 && py <= y_max + 2.0 {
                if (fx - 2.6).abs() <= 3.6 {
                    if out == Color32::TRANSPARENT {
                        out = Color32::from_black_alpha(105);
                    }
                }
                if fx.abs() <= 3.4 {
                    let s = ((fx + 3.4) / 6.8).clamp(0.0, 1.0);
                    let col = if s < 0.45 {
                        lerp_rgb([92, 97, 108], [245, 248, 252], s / 0.45)
                    } else {
                        lerp_rgb([245, 248, 252], [116, 122, 134], (s - 0.45) / 0.55)
                    };
                    out = Color32::from_rgb(col[0], col[1], col[2]);
                }
            }
            // Verchromte Kugelspitze
            let bd = ((x as f32 + 0.5 - cx).powi(2) + (py - tip_y).powi(2)).sqrt();
            if bd <= 5.2 {
                let hl = (((x as f32 + 0.5 - (cx - 1.6)).powi(2) + (py - (tip_y - 1.6)).powi(2)).sqrt() / 6.2).clamp(0.0, 1.0);
                let col = lerp_rgb([255, 255, 255], [72, 77, 86], hl);
                out = Color32::from_rgb(col[0], col[1], col[2]);
            }
            px[y * w + x] = out;
        }
    }
    ColorImage::new([w, h], px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statischer_atlas_bleibt_unter_einem_megabyte_vram() {
        assert!(ATLAS_VRAM_BYTES <= 1_048_576, "Atlas zu groß: {} Bytes", ATLAS_VRAM_BYTES);
        assert!(ATLAS_VRAM_BYTES < 512_000, "Atlas sollte sehr schlank bleiben: {} Bytes", ATLAS_VRAM_BYTES);
        // Prozedurale Bildgeneratoren liefern exakte Abmessungen
        assert_eq!(bild_lack_koernung(128).size, [128, 128]);
        assert_eq!(bild_buerst_metall(128).size, [128, 128]);
        assert_eq!(bild_vu_hintergrund(256, 128).size, [256, 128]);
        assert_eq!(bild_poti_massiv(96).size, [96, 96]);
        assert_eq!(bild_poti_geriffelt(96).size, [96, 96]);
        assert_eq!(bild_pilot_lampe(64, LampeArt::JuwelRot, true).size, [64, 64]);
        assert_eq!(bild_kippschalter(32, 64, true).size, [32, 64]);
    }

    #[test]
    fn alle_acht_kompressor_stile_haben_eigene_frontplatte() {
        for (i, a) in KompTyp::ALLE.into_iter().enumerate() {
            for b in &KompTyp::ALLE[i + 1..] {
                assert_ne!(PlattenStil::fuer_komp_typ(a).mitte, PlattenStil::fuer_komp_typ(*b).mitte, "{a:?} und {b:?} teilen sich die Platte");
            }
        }
        let s_vca = PlattenStil::fuer_komp_typ(KompTyp::Klassik);
        let s_opto = PlattenStil::fuer_komp_typ(KompTyp::Opto);
        let s_fet = PlattenStil::fuer_komp_typ(KompTyp::Punch);
        assert_ne!(s_vca.mitte, s_opto.mitte);
        assert_ne!(s_vca.mitte, s_fet.mitte);
        assert!(s_opto.ist_hell && s_opto.gravur_linie.is_some());
        assert!(!s_vca.ist_hell);
    }
}
