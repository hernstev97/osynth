//! Gestaltung der OSYNTH A-Linie („Atelier // Feld“):
//! Dual-Theme mit `Nacht-Alu` (`#191B1F` Chassis, Standard) und `Alu-Hell` (`#E8E5DE`
//! warmes Kreide-Aluminium, tiefschwarze OLED-/Dot-Matrix-Displays), live umschaltbar
//! ohne Neustart und ohne Laufzeit-Blur.
//!
//! # Designsystem (`crates/osynth/tests/designsystem.rs`)
//!
//! Die Oberfläche benutzt feste Stufen und semantische Farbrollen statt loser Zahlen.
//! Der Test `designsystem.rs` liest den Quelltext und scheitert, wenn außerhalb dieser Datei
//! (und der explizit dokumentierten Hardware-/Vorbild-Module) eine Schriftgröße, ein
//! Eckenradius, eine Farbe oder eine 1-Punkt-Linie als lose Zahl steht.
//!
//! | Was | Stufen | Wo |
//! |---|---|---|
//! | Abstände | 2 · 4 · 6 · 8 · 12 · 16 · 24 · 32 | [`abstand`] |
//! | Höhen von Bedienelementen | 18 · 22 · 26 · 32 | [`H_XS`] … [`H_L`] |
//! | Schriftgrößen | 9 · 10 · 11 · 12 · 13 · 15 · 18 · 23 · 30 | [`FS_MIKRO`] … [`FS_LOGO`] |
//! | Eckenradien | 0 · 2 · 4 · 6 | [`RADIUS_S`], [`RADIUS_M`], [`RADIUS_L`] |
//! | Linien | 1 Gerätepixel, Betonung 2 | [`linie`], [`linie_stark`] |
//! | Zustände | normal · Maus darüber · gedrückt · an · aus | [`Zustand`], [`knopf_farben`] |
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const fn rgba(hex: u32, a: u8) -> Color32 {
    let r = (((hex >> 16) & 0xff) * a as u32 / 255) as u8;
    let g = (((hex >> 8) & 0xff) * a as u32 / 255) as u8;
    let b = ((hex & 0xff) * a as u32 / 255) as u8;
    Color32::from_rgba_premultiplied(r, g, b, a)
}

/// Die beiden gleichwertig durchkomponierten OSYNTH-Themen (A-Linie).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OberflaechenThema {
    /// Dunkles gefrästes Aluminium (`#191B1F`), Standard
    #[default]
    #[serde(alias = "nacht_alu")]
    NachtAlu,
    /// Warmes Kreide-Aluminium (`#E8E5DE`) mit tiefschwarzen OLED-/Dot-Matrix-Displays
    #[serde(alias = "alu_hell")]
    AluHell,
}

impl OberflaechenThema {
    pub const ALLE: [OberflaechenThema; 2] = [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell];

    pub fn name(self) -> &'static str {
        match self {
            OberflaechenThema::NachtAlu => "Nacht-Alu",
            OberflaechenThema::AluHell => "Alu-Hell",
        }
    }

    pub fn kurz(self) -> &'static str {
        match self {
            OberflaechenThema::NachtAlu => "Nacht",
            OberflaechenThema::AluHell => "Hell",
        }
    }

    pub fn umschalten(self) -> Self {
        match self {
            OberflaechenThema::NachtAlu => OberflaechenThema::AluHell,
            OberflaechenThema::AluHell => OberflaechenThema::NachtAlu,
        }
    }

    fn code(self) -> u8 {
        match self {
            OberflaechenThema::NachtAlu => 0,
            OberflaechenThema::AluHell => 1,
        }
    }

    fn aus_code(c: u8) -> Self {
        match c {
            1 => OberflaechenThema::AluHell,
            _ => OberflaechenThema::NachtAlu,
        }
    }
}

static AKTIVES_THEMA: AtomicU8 = AtomicU8::new(0);

/// Aktuell aktives Thema (atomarer Lesezugriff, < 1 ns, lockfrei).
#[inline]
pub fn thema() -> OberflaechenThema {
    OberflaechenThema::aus_code(AKTIVES_THEMA.load(Ordering::Relaxed))
}

/// Ist `Alu-Hell` aktiv?
#[inline]
pub fn ist_hell() -> bool {
    thema() == OberflaechenThema::AluHell
}

/// Thema ohne egui-Kontext umschalten (für Tests und Initialisierung).
pub fn thema_setzen_ohne_ctx(t: OberflaechenThema) {
    AKTIVES_THEMA.store(t.code(), Ordering::Relaxed);
}

/// Thema live umschalten und egui-Visuals sofort angleichen.
pub fn thema_setzen(ctx: &egui::Context, t: OberflaechenThema) {
    let vorher = thema();
    AKTIVES_THEMA.store(t.code(), Ordering::Relaxed);
    visuals_anwenden(ctx);
    if vorher != t {
        ctx.request_repaint();
    }
}

/// Vollständige Farbpalette für ein OSYNTH-Thema.
#[derive(Clone, Copy, Debug)]
pub struct FarbPalette {
    // Chassis & Flächen
    pub app: Color32,
    pub panel: Color32,
    pub head: Color32,
    pub well: Color32,
    pub ctl: Color32,
    pub ctl_hi: Color32,
    pub ctl_hover: Color32,
    pub ctl_druck: Color32,
    pub ctl_hi_hover: Color32,
    pub ctl_aus: Color32,
    pub key_edge: Color32,
    pub key_on: Color32,
    pub key_on_fg: Color32,
    pub spec_hi: Color32,
    // Eingelassene OLED-/Dot-Matrix-Displays (immer tiefschwarz)
    pub oled: Color32,
    pub oled_bezel: Color32,
    pub oled_ring: Color32,
    // Linien & Nähte
    pub line: Color32,
    pub hair: Color32,
    pub div: Color32,
    pub grid: Color32,
    pub section: Color32,
    pub fenster_rand: Color32,
    // Menüs (Grotesque)
    pub menu_bg: Color32,
    pub menu_border: Color32,
    // Einheitliche OSYNTH-Rack-Klammer
    pub rack_well: Color32,
    pub rack_rail_bg: Color32,
    pub rack_rail_fg: Color32,
    pub rack_rail_sub: Color32,
    // Text
    pub t_hi: Color32,
    pub t: Color32,
    pub t_2: Color32,
    pub t_3: Color32,
    pub t_aus: Color32,
    // Signal- & Akzentfarben
    pub akzent: Color32,
    pub akzent_text: Color32,
    pub amber: Color32,
    pub amber_text: Color32,
    pub green: Color32,
    pub red: Color32,
    pub yellow: Color32,
    pub yellow_text: Color32,
    pub blau: Color32,
    pub eis: Color32,
    pub violett: Color32,
    // Regler & Fader (Typ 1 „Zylinder // Gefräst“)
    pub knob_track: Color32,
    pub knob_cap: Color32,
    pub knob_cap_top: Color32,
    pub knob_cap_hover: Color32,
    pub knob_cap_light: Color32,
    pub knob_cap_light_top: Color32,
    pub knob_pointer: Color32,
    pub knob_value: Color32,
    pub knob_tick_major: Color32,
    pub knob_tick_minor: Color32,
    pub fader_cap: Color32,
    pub fader_cap_hover: Color32,
    pub fader_cap_druck: Color32,
    // Mixer, Spurkopf, Geräte-Kette
    pub kopf_aktiv: Color32,
    pub zug_aktiv: Color32,
    pub zug_bus: Color32,
    pub zug_master: Color32,
    pub zug_unterkanal: Color32,
    pub name_master: Color32,
    pub geraet_kopf: Color32,
    // Bildlaufleisten
    pub bildlauf_griff: Color32,
    pub bildlauf_griff_aktiv: Color32,
    pub bildlauf_kontur: Color32,
    pub bildlauf_bahn: Color32,
    // Arrangement & Raster
    pub lane: Color32,
    pub lane_alt: Color32,
    pub taktstreifen: Color32,
    pub raster_takt: Color32,
    pub raster_schlag: Color32,
    pub raster_fein: Color32,
    pub spur_aktiv: Color32,
    pub ordner_kopf: Color32,
    pub ordner_spur: Color32,
    pub ordner_einzug: Color32,
    pub ablage_toenung: Color32,
    pub auto_read_bg: Color32,
    pub auto_read_fg: Color32,
    pub auto_schreib_bg: Color32,
    pub auto_schreib_fg: Color32,
    pub auto_kopf: Color32,
    pub auto_flaeche: Color32,
    pub tempo_kurve: Color32,
    // Pianoroll, Steps, Drummer
    pub roll_takt: Color32,
    pub roll_schlag: Color32,
    pub roll_fein: Color32,
    pub roll_taktband: Color32,
    pub roll_zeile_weiss: Color32,
    pub roll_zeile_schwarz: Color32,
    pub roll_zeilenlinie: Color32,
    pub roll_oktavlinie: Color32,
    pub klaviatur_weiss: Color32,
    pub klaviatur_schwarz: Color32,
    pub klaviatur_linie: Color32,
    pub klaviatur_oktave: Color32,
    pub klaviatur_text: Color32,
    pub trenner_griff: Color32,
    pub step_aus: Color32,
    pub step_aus_gruppe: Color32,
    pub step_regler: Color32,
    pub step_zeile_aktiv: Color32,
    pub drummer_gitter: Color32,
    // Kurven & Geräte-Displays (auf tiefschwarzem OLED-Grund)
    pub kurve_raster_fein: Color32,
    pub kurve_raster: Color32,
    pub kurve_raster_null: Color32,
    pub eq_sidechain: Color32,
    pub limiter_ein: Color32,
    pub limiter_aus: Color32,
    pub sampler_welle: Color32,
    pub sampler_welle_aus: Color32,
    pub sampler_loop_bg: Color32,
    pub sampler_kurve_bg: Color32,
}

/// `Nacht-Alu` (`#191B1F` Chassis, gestaffelte Dunkeltöne, feine 1-px-Display-Fassungen).
pub const NACHT_ALU: FarbPalette = FarbPalette {
    app: rgb(0x0f1013),
    panel: rgb(0x191b1f),
    head: rgb(0x14161a),
    well: rgb(0x111317),
    ctl: rgb(0x242730),
    ctl_hi: rgb(0x373b47),
    ctl_hover: rgb(0x2e323d),
    ctl_druck: rgb(0x1b1d24),
    ctl_hi_hover: rgb(0x454a58),
    ctl_aus: rgb(0x1d1f26),
    key_edge: rgb(0x373b47),
    key_on: rgb(0xeeece6),
    key_on_fg: rgb(0x131418),
    spec_hi: rgba(0xffffff, 16),

    oled: rgb(0x090a0c),
    oled_bezel: rgb(0x363b48),
    oled_ring: rgba(0xffffff, 14),

    line: rgb(0x2b2f39),
    hair: rgb(0x3f4452),
    div: rgb(0x20232b),
    grid: rgb(0x22252e),
    section: rgb(0x272b35),
    fenster_rand: rgb(0x3f4452),

    menu_bg: rgb(0x1f222a),
    menu_border: rgb(0x454b5a),

    rack_well: rgb(0x0a0b0e),
    rack_rail_bg: rgb(0x1d2026),
    rack_rail_fg: rgb(0xeceae3),
    rack_rail_sub: rgb(0x8e93a0),

    t_hi: rgb(0xeeece6),
    t: rgb(0xd8d6cf),
    t_2: rgb(0x989ca7),
    t_3: rgb(0x666b78),
    t_aus: rgb(0x4c505c),

    akzent: rgb(0xff5a1f),
    akzent_text: rgb(0xffffff),
    amber: rgb(0xd99b26),
    amber_text: rgb(0x16140f),
    green: rgb(0x1bb37d),
    red: rgb(0xff3b30),
    yellow: rgb(0xe8c33f),
    yellow_text: rgb(0x1c1604),
    blau: rgb(0x3b78f2),
    eis: rgb(0x52b8ec),
    violett: rgb(0xa2609b),

    knob_track: rgb(0x2e323d),
    knob_cap: rgb(0x272a32),
    knob_cap_top: rgb(0x2f333c),
    knob_cap_hover: rgb(0x363b46),
    knob_cap_light: rgb(0x3a3e48),
    knob_cap_light_top: rgb(0x444955),
    knob_pointer: rgb(0xf3f0e6),
    knob_value: rgb(0xff5a1f),
    knob_tick_major: rgba(0xebeef5, 140),
    knob_tick_minor: rgba(0xdce0ea, 72),
    fader_cap: rgb(0x2a2d36),
    fader_cap_hover: rgb(0x363a45),
    fader_cap_druck: rgb(0x434856),

    kopf_aktiv: rgb(0x242730),
    zug_aktiv: rgb(0x21242c),
    zug_bus: rgb(0x15171c),
    zug_master: rgb(0x1d2027),
    zug_unterkanal: rgb(0x121419),
    name_master: rgb(0x4d525f),
    geraet_kopf: rgb(0x1d2026),

    bildlauf_griff: Color32::from_rgba_premultiplied(0x74, 0x78, 0x84, 0xb8),
    bildlauf_griff_aktiv: Color32::from_rgba_premultiplied(0xa4, 0xa8, 0xb4, 0xe6),
    bildlauf_kontur: Color32::from_rgba_premultiplied(0, 0, 0, 0x60),
    bildlauf_bahn: Color32::from_rgba_premultiplied(0x19, 0x1b, 0x1f, 0xe0),

    lane: rgb(0x111317),
    lane_alt: rgb(0x15171c),
    taktstreifen: rgb(0x1c1f26),
    raster_takt: rgba(0xeeece6, 46),
    raster_schlag: rgba(0xeeece6, 22),
    raster_fein: rgba(0xeeece6, 10),
    spur_aktiv: rgb(0x1e2129),
    ordner_kopf: rgb(0x1b1e26),
    ordner_spur: rgb(0x181b22),
    ordner_einzug: rgb(0x12141a),
    ablage_toenung: Color32::from_rgba_premultiplied(0x18, 0x0a, 0x04, 22),
    auto_read_bg: rgb(0x1e3f32),
    auto_read_fg: rgb(0x88e2be),
    auto_schreib_bg: rgb(0x522120),
    auto_schreib_fg: rgb(0xf8a098),
    auto_kopf: rgb(0x181a1f),
    auto_flaeche: rgb(0x13151a),
    tempo_kurve: rgb(0x5291ff),

    roll_takt: rgba(0xeeece6, 56),
    roll_schlag: rgba(0xeeece6, 26),
    roll_fein: rgba(0xeeece6, 13),
    roll_taktband: rgba(0xeeece6, 8),
    roll_zeile_weiss: rgb(0x1b1e24),
    roll_zeile_schwarz: rgb(0x131519),
    roll_zeilenlinie: rgba(0xeeece6, 7),
    roll_oktavlinie: rgba(0xeeece6, 28),
    klaviatur_weiss: rgb(0xd0cec8),
    klaviatur_schwarz: rgb(0x15171c),
    klaviatur_linie: rgb(0x9a9da5),
    klaviatur_oktave: rgb(0x848892),
    klaviatur_text: rgb(0x363942),
    trenner_griff: rgb(0x454a58),
    step_aus: rgb(0x252831),
    step_aus_gruppe: rgb(0x2e323e),
    step_regler: rgb(0x525766),
    step_zeile_aktiv: rgb(0x22252d),
    drummer_gitter: rgb(0x242730),

    kurve_raster_fein: rgb(0x15171d),
    kurve_raster: rgb(0x1d2028),
    kurve_raster_null: rgb(0x353945),
    eq_sidechain: rgb(0x3b78f2),
    limiter_ein: rgb(0x9095a2),
    limiter_aus: rgb(0xe6e3da),
    sampler_welle: rgb(0xe6e3da),
    sampler_welle_aus: rgb(0x4b4f5a),
    sampler_loop_bg: Color32::from_rgba_premultiplied(0x2e, 0x1c, 0x0b, 50),
    sampler_kurve_bg: Color32::from_rgba_premultiplied(0x28, 0x16, 0x0a, 44),
};

/// `Alu-Hell` (`#E8E5DE` gefrästes warmes Kreide-Aluminium, tiefschwarze OLED-/Dot-Matrix-Displays).
pub const ALU_HELL: FarbPalette = FarbPalette {
    app: rgb(0xd5d1c8),
    panel: rgb(0xe8e5de),
    head: rgb(0xdfdcd4),
    well: rgb(0xd2cec4),
    ctl: rgb(0xf6f4ef),
    ctl_hi: rgb(0xd2cec4),
    ctl_hover: rgb(0xebe8e0),
    ctl_druck: rgb(0xd9d5cc),
    ctl_hi_hover: rgb(0xc4c0b5),
    ctl_aus: rgb(0xdcd8cf),
    key_edge: rgb(0xc5c1b6),
    key_on: rgb(0x191b1f),
    key_on_fg: rgb(0xf4f2ec),
    spec_hi: rgba(0xffffff, 204),

    oled: rgb(0x0b0c0e),
    oled_bezel: rgb(0x22252b),
    oled_ring: rgba(0xffffff, 184),

    line: rgb(0xc4c0b5),
    hair: rgb(0xa5a196),
    div: rgb(0xc8c4b9),
    grid: rgb(0xcfcac0),
    section: rgb(0xdfdcd4),
    fenster_rand: rgb(0xa5a196),

    menu_bg: rgb(0xf8f6f1),
    menu_border: rgb(0xb8b4a9),

    rack_well: rgb(0xcac5ba),
    rack_rail_bg: rgb(0xdfdcd4),
    rack_rail_fg: rgb(0x1a1c20),
    rack_rail_sub: rgb(0x5b5d65),

    t_hi: rgb(0x17181b),
    t: rgb(0x27292e),
    t_2: rgb(0x54565d),
    t_3: rgb(0x7e818a),
    t_aus: rgb(0x9ea0a6),

    akzent: rgb(0xff5a1f),
    akzent_text: rgb(0xffffff),
    amber: rgb(0xc88d17),
    amber_text: rgb(0x16140f),
    green: rgb(0x178f66),
    red: rgb(0xff3b30),
    yellow: rgb(0xc88d17),
    yellow_text: rgb(0x16140f),
    blau: rgb(0x275ae0),
    eis: rgb(0x2179b8),
    violett: rgb(0x8d4b86),

    knob_track: rgb(0xc6c2b7),
    knob_cap: rgb(0x2e3138),
    knob_cap_top: rgb(0x353840),
    knob_cap_hover: rgb(0x3d414a),
    knob_cap_light: rgb(0xdcd9d0),
    knob_cap_light_top: rgb(0xe7e4dc),
    knob_pointer: rgb(0xff5a1f),
    knob_value: rgb(0x275ae0),
    knob_tick_major: rgba(0x1a1c21, 158),
    knob_tick_minor: rgba(0x1a1c21, 87),
    fader_cap: rgb(0x262930),
    fader_cap_hover: rgb(0x343842),
    fader_cap_druck: rgb(0x191b20),

    kopf_aktiv: rgb(0xf6f4ef),
    zug_aktiv: rgb(0xf3f1eb),
    zug_bus: rgb(0xdfdcd4),
    zug_master: rgb(0xd8d4ca),
    zug_unterkanal: rgb(0xdad6cd),
    name_master: rgb(0x4b4e57),
    geraet_kopf: rgb(0xdfdcd4),

    bildlauf_griff: Color32::from_rgba_premultiplied(0x2c, 0x2e, 0x34, 0x90),
    bildlauf_griff_aktiv: Color32::from_rgba_premultiplied(0x17, 0x18, 0x1b, 0xc8),
    bildlauf_kontur: Color32::from_rgba_premultiplied(255, 255, 255, 0x55),
    bildlauf_bahn: Color32::from_rgba_premultiplied(0xd5, 0xd1, 0xc8, 0xdc),

    lane: rgb(0xf2f0ea),
    lane_alt: rgb(0xeae7e0),
    taktstreifen: rgb(0xe4e0d8),
    raster_takt: rgba(0x17181b, 50),
    raster_schlag: rgba(0x17181b, 24),
    raster_fein: rgba(0x17181b, 12),
    spur_aktiv: rgb(0xe6e2d9),
    ordner_kopf: rgb(0xdad6cc),
    ordner_spur: rgb(0xe4e0d7),
    ordner_einzug: rgb(0xcfcac0),
    ablage_toenung: rgba(0xff5a1f, 18),
    auto_read_bg: rgb(0xc8eadb),
    auto_read_fg: rgb(0x0f5c41),
    auto_schreib_bg: rgb(0xf7d0cc),
    auto_schreib_fg: rgb(0x9c1b15),
    auto_kopf: rgb(0xdfdcd4),
    auto_flaeche: rgb(0xeae7e0),
    tempo_kurve: rgb(0x275ae0),

    roll_takt: rgba(0x17181b, 58),
    roll_schlag: rgba(0x17181b, 26),
    roll_fein: rgba(0x17181b, 13),
    roll_taktband: rgba(0x17181b, 9),
    roll_zeile_weiss: rgb(0xf2f0ea),
    roll_zeile_schwarz: rgb(0xe3e0d8),
    roll_zeilenlinie: rgba(0x17181b, 12),
    roll_oktavlinie: rgba(0x17181b, 38),
    klaviatur_weiss: rgb(0xf6f4ef),
    klaviatur_schwarz: rgb(0x23262d),
    klaviatur_linie: rgb(0xc4c0b5),
    klaviatur_oktave: rgb(0x9a978e),
    klaviatur_text: rgb(0x54565d),
    trenner_griff: rgb(0x9e9a90),
    step_aus: rgb(0xd8d4ca),
    step_aus_gruppe: rgb(0xcfcac0),
    step_regler: rgb(0x8e8b82),
    step_zeile_aktiv: rgb(0xe2ded5),
    drummer_gitter: rgb(0xc8c4b9),

    kurve_raster_fein: rgb(0x15171d),
    kurve_raster: rgb(0x1d2028),
    kurve_raster_null: rgb(0x353945),
    eq_sidechain: rgb(0x3b78f2),
    limiter_ein: rgb(0x9095a2),
    limiter_aus: rgb(0xe6e3da),
    sampler_welle: rgb(0xe6e3da),
    sampler_welle_aus: rgb(0x4b4f5a),
    sampler_loop_bg: Color32::from_rgba_premultiplied(0x2e, 0x1c, 0x0b, 50),
    sampler_kurve_bg: Color32::from_rgba_premultiplied(0x28, 0x16, 0x0a, 44),
};

#[inline]
pub fn pal() -> &'static FarbPalette {
    if ist_hell() { &ALU_HELL } else { &NACHT_ALU }
}

// ---------------------------------------------------------------------------
// Dynamische Farbrollen (lesen live aus der aktiven Palette)
// ---------------------------------------------------------------------------

// Flächen
#[inline] pub fn app() -> Color32 { pal().app }
#[inline] pub fn panel() -> Color32 { pal().panel }
#[inline] pub fn head() -> Color32 { pal().head }
#[inline] pub fn well() -> Color32 { pal().well }
#[inline] pub fn ctl() -> Color32 { pal().ctl }
#[inline] pub fn ctl_hi() -> Color32 { pal().ctl_hi }
#[inline] pub fn ctl_hover() -> Color32 { pal().ctl_hover }
#[inline] pub fn ctl_druck() -> Color32 { pal().ctl_druck }
#[inline] pub fn ctl_hi_hover() -> Color32 { pal().ctl_hi_hover }
#[inline] pub fn ctl_aus() -> Color32 { pal().ctl_aus }
#[inline] pub fn key_edge() -> Color32 { pal().key_edge }
#[inline] pub fn key_on() -> Color32 { pal().key_on }
#[inline] pub fn key_on_fg() -> Color32 { pal().key_on_fg }
#[inline] pub fn spec_hi() -> Color32 { pal().spec_hi }

// Tiefschwarze OLED-/Dot-Matrix-Displays (immer dunkel für maximalen Kontrast)
#[inline] pub fn oled() -> Color32 { pal().oled }
#[inline] pub fn oled_bezel() -> Color32 { pal().oled_bezel }
#[inline] pub fn oled_ring() -> Color32 { pal().oled_ring }
pub const OLED_TEXT: Color32 = rgb(0xf3f0e6);
pub const OLED_DIM: Color32 = rgb(0x8e93a0);
pub const OLED_GRID: Color32 = rgb(0x181a20);
pub const OLED_DIV: Color32 = rgba(0xffffff, 22);
pub const OLED_GLAS: Color32 = rgba(0xffffff, 9);

// 5×7 LED Dot-Matrix Farben (konstant auf tiefschwarzem OLED)
pub const DM_OFF: Color32 = rgb(0x1b1d21);
pub const DM_ORANGE: Color32 = rgb(0xff5a1f);
pub const DM_ORANGE_CORE: Color32 = rgb(0xffb48a);
pub const DM_WHITE: Color32 = rgb(0xf3f0e6);
pub const DM_WHITE_CORE: Color32 = rgb(0xffffff);
pub const DM_RED: Color32 = rgb(0xff3b30);
pub const DM_RED_CORE: Color32 = rgb(0xffa39b);
pub const DM_DIM: Color32 = rgb(0x949aa8);
pub const DM_GREEN: Color32 = rgb(0x1bb37d);
pub const DM_GREEN_CORE: Color32 = rgb(0x9bf0cf);

// Linien
#[inline] pub fn line() -> Color32 { pal().line }
#[inline] pub fn hair() -> Color32 { pal().hair }
#[inline] pub fn div() -> Color32 { pal().div }
#[inline] pub fn grid() -> Color32 { pal().grid }
#[inline] pub fn section() -> Color32 { pal().section }
#[inline] pub fn fenster_rand() -> Color32 { pal().fenster_rand }

// Menüs & Rack-Klammer
#[inline] pub fn menu_bg() -> Color32 { pal().menu_bg }
#[inline] pub fn menu_border() -> Color32 { pal().menu_border }
#[inline] pub fn rack_well() -> Color32 { pal().rack_well }
#[inline] pub fn rack_rail_bg() -> Color32 { pal().rack_rail_bg }
#[inline] pub fn rack_rail_fg() -> Color32 { pal().rack_rail_fg }
#[inline] pub fn rack_rail_sub() -> Color32 { pal().rack_rail_sub }

// Text
#[inline] pub fn t_hi() -> Color32 { pal().t_hi }
#[inline] pub fn t() -> Color32 { pal().t }
#[inline] pub fn t_2() -> Color32 { pal().t_2 }
#[inline] pub fn t_3() -> Color32 { pal().t_3 }
#[inline] pub fn t_aus() -> Color32 { pal().t_aus }

/// Reines Weiß: Namen auf Spurfarbe, Spitzenmarken, Auswahlrahmen
pub const WEISS: Color32 = rgb(0xffffff);
/// Reines Schwarz (nur als Grundlage für [`SCHLEIER`] und Schatten auf Farbe)
pub const SCHWARZ: Color32 = rgb(0x000000);
/// Signal-Orange (feste Markenfarbe)
pub const SIGNAL_ORANGE: Color32 = rgb(0xff5a1f);
pub const SIGNAL_VERMILION: Color32 = rgb(0xe6481e);
pub const SIGNAL_RED: Color32 = rgb(0xff3b30);
pub const SIGNAL_OCHRE: Color32 = rgb(0xc88d17);

// Akzente
#[inline] pub fn amber() -> Color32 { pal().amber }
#[inline] pub fn amber_text() -> Color32 { pal().amber_text }
#[inline] pub fn green() -> Color32 { pal().green }
#[inline] pub fn red() -> Color32 { pal().red }
#[inline] pub fn yellow() -> Color32 { pal().yellow }
#[inline] pub fn yellow_text() -> Color32 { pal().yellow_text }
#[inline] pub fn akzent() -> Color32 { pal().akzent }
#[inline] pub fn akzent_text() -> Color32 { pal().akzent_text }
#[inline] pub fn blau() -> Color32 { pal().blau }
#[inline] pub fn eis() -> Color32 { pal().eis }
#[inline] pub fn violett() -> Color32 { pal().violett }
#[inline] pub fn mithoeren_an() -> Color32 { pal().blau }

/// Abdunklung hinter einem Dialog
pub const SCHLEIER: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 112);

// Drehregler & Fader
#[inline] pub fn knob_track() -> Color32 { pal().knob_track }
#[inline] pub fn knob_cap() -> Color32 { pal().knob_cap }
#[inline] pub fn knob_cap_top() -> Color32 { pal().knob_cap_top }
#[inline] pub fn knob_cap_hover() -> Color32 { pal().knob_cap_hover }
#[inline] pub fn knob_cap_light() -> Color32 { pal().knob_cap_light }
#[inline] pub fn knob_cap_light_top() -> Color32 { pal().knob_cap_light_top }
#[inline] pub fn knob_pointer() -> Color32 { pal().knob_pointer }
#[inline] pub fn knob_value() -> Color32 { pal().knob_value }
#[inline] pub fn knob_tick_major() -> Color32 { pal().knob_tick_major }
#[inline] pub fn knob_tick_minor() -> Color32 { pal().knob_tick_minor }
#[inline] pub fn fader_cap() -> Color32 { pal().fader_cap }
#[inline] pub fn fader_cap_hover() -> Color32 { pal().fader_cap_hover }
#[inline] pub fn fader_cap_druck() -> Color32 { pal().fader_cap_druck }
pub const MAKRO_TEXT: Color32 = rgb(0x18181a);

// Mixer, Spurkopf, Geräte-Kette
#[inline] pub fn kopf_aktiv() -> Color32 { pal().kopf_aktiv }
#[inline] pub fn zug_aktiv() -> Color32 { pal().zug_aktiv }
#[inline] pub fn zug_bus() -> Color32 { pal().zug_bus }
#[inline] pub fn zug_master() -> Color32 { pal().zug_master }
#[inline] pub fn zug_unterkanal() -> Color32 { pal().zug_unterkanal }
#[inline] pub fn name_master() -> Color32 { pal().name_master }
#[inline] pub fn geraet_kopf() -> Color32 { pal().geraet_kopf }
pub const PEGEL_SPITZE: Color32 = WEISS;
pub const NAME_TEXT: Color32 = WEISS;

// Bildlaufleisten
#[inline] pub fn bildlauf_griff() -> Color32 { pal().bildlauf_griff }
#[inline] pub fn bildlauf_griff_aktiv() -> Color32 { pal().bildlauf_griff_aktiv }
#[inline] pub fn bildlauf_kontur() -> Color32 { pal().bildlauf_kontur }
#[inline] pub fn bildlauf_bahn() -> Color32 { pal().bildlauf_bahn }

// Raster & Arrangement
#[inline] pub fn lane() -> Color32 { pal().lane }
#[inline] pub fn lane_alt() -> Color32 { pal().lane_alt }
#[inline] pub fn taktstreifen() -> Color32 { pal().taktstreifen }
#[inline] pub fn raster_takt() -> Color32 { pal().raster_takt }
#[inline] pub fn raster_schlag() -> Color32 { pal().raster_schlag }
#[inline] pub fn raster_fein() -> Color32 { pal().raster_fein }
#[inline] pub fn roll_takt() -> Color32 { pal().roll_takt }
#[inline] pub fn roll_schlag() -> Color32 { pal().roll_schlag }
#[inline] pub fn roll_fein() -> Color32 { pal().roll_fein }
#[inline] pub fn roll_taktband() -> Color32 { pal().roll_taktband }
#[inline] pub fn roll_zeile_weiss() -> Color32 { pal().roll_zeile_weiss }
#[inline] pub fn roll_zeile_schwarz() -> Color32 { pal().roll_zeile_schwarz }
#[inline] pub fn roll_zeilenlinie() -> Color32 { pal().roll_zeilenlinie }
#[inline] pub fn roll_oktavlinie() -> Color32 { pal().roll_oktavlinie }

// Steps & Drummer
#[inline] pub fn step_aus() -> Color32 { pal().step_aus }
#[inline] pub fn step_aus_gruppe() -> Color32 { pal().step_aus_gruppe }
#[inline] pub fn step_regler() -> Color32 { pal().step_regler }
#[inline] pub fn step_zeile_aktiv() -> Color32 { pal().step_zeile_aktiv }
#[inline] pub fn drummer_gitter() -> Color32 { pal().drummer_gitter }

// Kopfzeile / Schutz
pub const SCHUTZ_TEXT: Color32 = rgb(0xffe4e1);
pub const SCHUTZ_KNOPF: Color32 = rgb(0xa82c24);

// Arrangement / Ordner / Automation / Tempo
#[inline] pub fn spur_aktiv() -> Color32 { pal().spur_aktiv }
#[inline] pub fn ordner_kopf() -> Color32 { pal().ordner_kopf }
#[inline] pub fn ordner_spur() -> Color32 { pal().ordner_spur }
#[inline] pub fn ordner_einzug() -> Color32 { pal().ordner_einzug }
pub const EIS_SCHLEIER: Color32 = Color32::from_rgba_premultiplied(8, 12, 16, 95);
#[inline] pub fn ablage_toenung() -> Color32 { pal().ablage_toenung }
#[inline] pub fn auto_read_bg() -> Color32 { pal().auto_read_bg }
#[inline] pub fn auto_read_fg() -> Color32 { pal().auto_read_fg }
#[inline] pub fn auto_schreib_bg() -> Color32 { pal().auto_schreib_bg }
#[inline] pub fn auto_schreib_fg() -> Color32 { pal().auto_schreib_fg }
#[inline] pub fn auto_kopf() -> Color32 { pal().auto_kopf }
#[inline] pub fn auto_flaeche() -> Color32 { pal().auto_flaeche }
#[inline] pub fn tempo_kurve() -> Color32 { pal().tempo_kurve }

// Klaviatur & Trenner
#[inline] pub fn klaviatur_weiss() -> Color32 { pal().klaviatur_weiss }
#[inline] pub fn klaviatur_schwarz() -> Color32 { pal().klaviatur_schwarz }
#[inline] pub fn klaviatur_linie() -> Color32 { pal().klaviatur_linie }
#[inline] pub fn klaviatur_oktave() -> Color32 { pal().klaviatur_oktave }
#[inline] pub fn klaviatur_text() -> Color32 { pal().klaviatur_text }
#[inline] pub fn trenner_griff() -> Color32 { pal().trenner_griff }

// Geräte-Overlays
pub const EIS_MARKE_BG: Color32 = rgb(0x162836);
pub const EIS_SCHLEIER_KARTE: Color32 = Color32::from_rgba_premultiplied(11, 14, 18, 145);
pub const ZIEH_SCHLEIER: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 90);

// Kurven & Sampler (auf OLED-Grund)
#[inline] pub fn kurve_raster_fein() -> Color32 { pal().kurve_raster_fein }
#[inline] pub fn kurve_raster() -> Color32 { pal().kurve_raster }
#[inline] pub fn kurve_raster_null() -> Color32 { pal().kurve_raster_null }
#[inline] pub fn eq_sidechain() -> Color32 { pal().eq_sidechain }
#[inline] pub fn limiter_ein() -> Color32 { pal().limiter_ein }
#[inline] pub fn limiter_aus() -> Color32 { pal().limiter_aus }
#[inline] pub fn sampler_welle() -> Color32 { pal().sampler_welle }
#[inline] pub fn sampler_welle_aus() -> Color32 { pal().sampler_welle_aus }
#[inline] pub fn sampler_loop_bg() -> Color32 { pal().sampler_loop_bg }
#[inline] pub fn sampler_slice() -> Color32 { pal().amber }
#[inline] pub fn sampler_kurve_bg() -> Color32 { pal().sampler_kurve_bg }
pub const SAMPLER_FADE_BG: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 96);

// OSYNTH Analyse (OSY-111): OLED-Signalrollen (immer tiefschwarzer OLED-Grund in beiden Themes)
pub const ANALYSE_MID: Color32 = rgb(0x22c88a);
pub const ANALYSE_SIDE: Color32 = rgb(0xff6b2c);
pub const ANALYSE_SIDE_UEBER: Color32 = rgb(0xff3b30);
pub const ANALYSE_LINKS: Color32 = rgb(0x52b8ec);
pub const ANALYSE_RECHTS: Color32 = rgb(0xff6b2c);
pub const ANALYSE_STEREO: Color32 = rgb(0xe8e5dc);
pub const ANALYSE_PEAK: Color32 = rgb(0xe8c33f);
pub const ANALYSE_GONIO: Color32 = rgb(0x36d499);
pub const ANALYSE_GONIO_KERN: Color32 = rgb(0xb8fae0);
pub const ANALYSE_GONIO_GEGEN: Color32 = rgb(0xff4238);
pub const ANALYSE_LUFS_M: Color32 = rgb(0x52b8ec);
pub const ANALYSE_LUFS_S: Color32 = rgb(0x22c88a);
pub const ANALYSE_LUFS_I: Color32 = rgb(0xf3f0e6);
pub const ANALYSE_ZIEL: Color32 = rgb(0xe8c33f);

/// Studio-Heatmap-Farbskala für das OSYNTH-Analyse-Spektrogramm (`0,0` = Boden … `1,0` = Decke).
/// Bewusst ohne schreienden Regenbogen: OLED-Schwarz → Schiefer → Petrol → Smaragd → Bernstein → Signal-Orange → Warmweiß.
pub fn analyse_spektrogramm_farbe(t: f32) -> Color32 {
    const STOPS: [(f32, Color32); 7] = [
        (0.00, rgb(0x090a0c)),
        (0.18, rgb(0x131b2c)),
        (0.38, rgb(0x1c4a6b)),
        (0.58, rgb(0x238782)),
        (0.76, rgb(0xd99326)),
        (0.90, rgb(0xff5a1f)),
        (1.00, rgb(0xf7f4ec)),
    ];
    let x = t.clamp(0.0, 1.0);
    for w in STOPS.windows(2) {
        let (t0, c0) = w[0];
        let (t1, c1) = w[1];
        if x <= t1 {
            let f = if t1 > t0 { (x - t0) / (t1 - t0) } else { 0.0 };
            return mischen(c0, c1, f);
        }
    }
    STOPS[STOPS.len() - 1].1
}

/// Spurfarben (Index = `osynth_modell::Farbe`): präzise industrielle Studio-Pigmente
/// aus der Master-Studie, auf `Nacht-Alu` wie auf `Alu-Hell` gleich klar lesbar.
pub const SPURFARBEN: [Color32; 11] = [
    rgb(0xe6481e), // Signal-Vermilion (Drums / Kick)
    rgb(0xd46a24), // Kupfer-Orange (Snare / Perc)
    rgb(0xc88d17), // Studio-Ocker (Hats / Lead)
    rgb(0x275ae0), // Kobaltblau (Bass)
    rgb(0x8d4b86), // Studio-Violett (Pad)
    rgb(0xc64d74), // Karmin-Rose (Lead / Vox)
    rgb(0x178f66), // Smaragdgrün (Vocal / Pad-Raum)
    rgb(0x287b8f), // Petrolblau (FX)
    rgb(0x9a6d48), // Warm-Bronze (Drums Bus)
    rgb(0x55688a), // Stahl-Schiefer (Music Bus)
    rgb(0x6c707a), // Neutral-Alu (Returns)
];

/// Farben der Makrofelder & Bandfarben (A-Linie)
pub const MAKROFARBEN: [Color32; 7] = [
    rgb(0x275ae0), // B1 Kobalt
    rgb(0xff5a1f), // B2 Signal-Orange
    rgb(0xc88d17), // B3 Ocker
    rgb(0x178f66), // B4 Smaragd
    rgb(0x8d4b86), // B5 Violett
    rgb(0x3a8298), // B6 Petrol
    rgb(0xd94848), // B7 Karmin
];

pub fn spurfarbe(i: u8) -> Color32 {
    SPURFARBEN[i as usize % SPURFARBEN.len()]
}

/// Pegelanzeige: harte Grenzen grün bis 74 %, gelb bis 90 %, darüber rot.
pub fn pegelfarbe(anteil: f32) -> Color32 {
    if anteil < 0.74 { green() } else if anteil < 0.90 { yellow() } else { red() }
}

// Maße (logische Punkte)
pub const KOPF_H: f32 = 56.0;
pub const LEISTE_B: f32 = 60.0;
pub const SPURKOPF_B: f32 = 372.0;
pub const WERKZEUG_H: f32 = 40.0;
pub const LINEAL_H: f32 = 40.0;
pub const SPUR_H: f32 = 68.0;
pub const UNTEN_H: f32 = 506.0;
pub const UNTEN_KETTE_H: f32 = 384.0;
/// Höhe des unteren Bereichs als Anteil an der Höhe unter der Kopfzeile, je Reiter
/// (Mixer, Geräte, Editor).
pub const UNTEN_ANTEIL: [f32; 3] = [UNTEN_H / 1209.0, UNTEN_KETTE_H / 1209.0, (UNTEN_KETTE_H + 40.0) / 1209.0];

/// Höhe des unteren Bereichs aus Anteil und verfügbarer Höhe; das Arrangement behält
/// mindestens 220 Punkte, der untere Bereich mindestens 140.
pub fn unten_hoehe(anteil: f32, verfuegbar: f32) -> f32 {
    (anteil * verfuegbar).round().clamp(140.0, (verfuegbar - 220.0).max(140.0))
}
pub const KANAL_B: f32 = 104.0;

// ---------------------------------------------------------------------------
// Designsystem: Abstände, Höhen, Radien, Linien, Schriftstufen, Zustände
// ---------------------------------------------------------------------------

/// Abstandsstufen in Punkten.
pub mod abstand {
    pub const XXS: f32 = 2.0;
    pub const XS: f32 = 4.0;
    pub const S: f32 = 6.0;
    pub const M: f32 = 8.0;
    pub const L: f32 = 12.0;
    pub const XL: f32 = 16.0;
    pub const XXL: f32 = 24.0;
    pub const XXXL: f32 = 32.0;
}

/// Höhen von Bedienelementen. Vier Stufen.
pub const H_XS: f32 = 18.0;
pub const H_S: f32 = 22.0;
pub const H_M: f32 = 26.0;
pub const H_L: f32 = 32.0;
pub const GRP_H: f32 = H_L;
pub const GRP_SM_H: f32 = H_M;

/// Kantenlängen von Symbolen.
pub const ICON_S: f32 = 12.0;
pub const ICON_M: f32 = 14.0;
pub const ICON_L: f32 = 16.0;

/// Eckenradien.
pub const RADIUS_S: f32 = 2.0;
pub const RADIUS_M: f32 = 4.0;
pub const RADIUS_L: f32 = 6.0;
pub const PANEL_RADIUS: f32 = RADIUS_L;
pub const CTL_RADIUS: f32 = RADIUS_M;

pub fn ecke_s() -> egui::CornerRadius {
    egui::CornerRadius::same(RADIUS_S as u8)
}
pub fn ecke_m() -> egui::CornerRadius {
    egui::CornerRadius::same(RADIUS_M as u8)
}
pub fn ecke_l() -> egui::CornerRadius {
    egui::CornerRadius::same(RADIUS_L as u8)
}

/// Breite einer Trennlinie oder eines Rahmens in Punkten: genau ein Gerätepixel.
pub fn linie(ppp: f32) -> f32 {
    ppp.floor().max(1.0) / ppp
}

/// Betonte Linie: doppelt so breit wie [`linie`].
pub fn linie_stark(ppp: f32) -> f32 {
    2.0 * linie(ppp)
}

/// Strich in der Breite von [`linie`].
pub fn strich(ppp: f32, farbe: Color32) -> egui::Stroke {
    egui::Stroke::new(linie(ppp), farbe)
}

/// Betonter Strich in der Breite von [`linie_stark`].
pub fn strich_stark(ppp: f32, farbe: Color32) -> egui::Stroke {
    egui::Stroke::new(linie_stark(ppp), farbe)
}

/// Schriftstufen in Punkten.
pub const FS_MIKRO: f32 = 9.0;
pub const FS_KLEIN: f32 = 10.0;
pub const FS_NEBEN: f32 = 11.0;
pub const FS_TEXT: f32 = 12.0;
pub const FS_BASIS: f32 = 13.0;
pub const FS_TITEL: f32 = 15.0;
pub const FS_ANZEIGE: f32 = 18.0;
pub const FS_ZAHL: f32 = 23.0;
pub const FS_LOGO: f32 = 30.0;
pub const FS_STUFEN: [f32; 9] = [FS_MIKRO, FS_KLEIN, FS_NEBEN, FS_TEXT, FS_BASIS, FS_TITEL, FS_ANZEIGE, FS_ZAHL, FS_LOGO];

/// Zustand eines Bedienelements für die Farbwahl.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Zustand {
    pub hover: bool,
    pub gedrueckt: bool,
    pub an: bool,
    pub aus: bool,
}

impl Zustand {
    pub fn von(resp: &egui::Response) -> Self {
        Zustand { hover: resp.hovered(), gedrueckt: resp.is_pointer_button_down_on(), an: false, aus: false }
    }
    pub fn an(mut self, an: bool) -> Self {
        self.an = an;
        self
    }
    pub fn aus(mut self, aus: bool) -> Self {
        self.aus = aus;
        self
    }
}

/// Art eines Knopfs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knopf {
    Normal,
    Still,
    Akzent,
}

/// Fläche (keine bei `None`) und Textfarbe eines Knopfs in einem Zustand.
/// A-Linie: aktive Schalter nutzen die kontrastreiche Keycap-Farbe (`key_on` / `key_on_fg`),
/// Akzentknöpfe Signal-Orange mit weißer Schrift.
pub fn knopf_farben(art: Knopf, z: Zustand) -> (Option<Color32>, Color32) {
    match art {
        Knopf::Normal => {
            if z.aus {
                (Some(ctl_aus()), t_aus())
            } else if z.gedrueckt {
                if z.an {
                    (Some(schattieren(key_on(), -0.10)), key_on_fg())
                } else {
                    (Some(ctl_druck()), t())
                }
            } else if z.an {
                let bg = if z.hover {
                    if ist_hell() { schattieren(key_on(), 0.10) } else { schattieren(key_on(), -0.06) }
                } else {
                    key_on()
                };
                (Some(bg), key_on_fg())
            } else if z.hover {
                (Some(ctl_hover()), t_hi())
            } else {
                (Some(ctl()), t())
            }
        }
        Knopf::Still => {
            if z.aus {
                (None, t_aus())
            } else if z.gedrueckt {
                (Some(ctl_druck()), t_hi())
            } else if z.an {
                let bg = if z.hover {
                    if ist_hell() { schattieren(key_on(), 0.10) } else { schattieren(key_on(), -0.06) }
                } else {
                    key_on()
                };
                (Some(bg), key_on_fg())
            } else if z.hover {
                (Some(ctl_hover()), t_hi())
            } else {
                (None, t_2())
            }
        }
        Knopf::Akzent => {
            if z.aus {
                (Some(mischen(akzent(), panel(), 0.6)), mischen(akzent_text(), panel(), 0.3))
            } else {
                (Some(farbe_im_zustand(akzent(), z)), akzent_text())
            }
        }
    }
}

/// Farbige Fläche (Schalter an, Akzent, Spurfarbe) im Zustand: Maus darüber heller,
/// gedrückt dunkler.
pub fn farbe_im_zustand(c: Color32, z: Zustand) -> Color32 {
    if z.gedrueckt {
        schattieren(c, -0.12)
    } else if z.hover {
        schattieren(c, 0.10)
    } else {
        c
    }
}

/// Farbe heller (f > 0) oder dunkler (f < 0) machen.
pub fn schattieren(c: Color32, f: f32) -> Color32 {
    let k = |v: u8| -> u8 {
        let v = v as f32;
        (if f < 0.0 { v * (1.0 + f) } else { v + (255.0 - v) * f }).round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(k(c.r()), k(c.g()), k(c.b()))
}

/// Zwei deckende Farben mischen: `t` = 0 ergibt `a`, 1 ergibt `b`.
pub fn mischen(a: Color32, b: Color32, t: f32) -> Color32 {
    let k = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8 };
    Color32::from_rgb(k(a.r(), b.r()), k(a.g(), b.g()), k(a.b(), b.b()))
}

/// Farbe mit Deckkraft 0…1.
pub fn deckend(c: Color32, deckkraft: f32) -> Color32 {
    c.gamma_multiply(deckkraft.clamp(0.0, 1.0))
}

/// Vorschläge per Umgebungsvariable (`OSYNTH_VORSCHLAG`).
pub fn vorschlag(name: &str) -> bool {
    static AN: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    AN.get_or_init(|| std::env::var("OSYNTH_VORSCHLAG").unwrap_or_default().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
        .iter()
        .any(|n| n == name)
}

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
    visuals_anwenden(ctx);
}

/// egui-Visuals auf das aktuell aktive Thema (`Nacht-Alu` oder `Alu-Hell`) angleichen.
pub fn visuals_anwenden(ctx: &egui::Context) {
    let hell = ist_hell();
    let mut v = if hell { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.panel_fill = app();
    v.extreme_bg_color = well();
    v.faint_bg_color = head();
    v.override_text_color = Some(t());
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.window_stroke = egui::Stroke::new(1.0, menu_border());
    v.window_fill = menu_bg();
    v.window_corner_radius = ecke_l();
    v.menu_corner_radius = ecke_l();
    v.selection.bg_fill = deckend(akzent(), 0.24);
    v.selection.stroke = egui::Stroke::new(1.0, deckend(akzent(), 0.85));
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = egui::CornerRadius::same(CTL_RADIUS as u8);
        w.bg_stroke = egui::Stroke::new(1.0, key_edge());
        w.expansion = 0.0;
    }
    v.widgets.noninteractive.bg_stroke = egui::Stroke::NONE;
    v.widgets.inactive.bg_fill = ctl();
    v.widgets.inactive.weak_bg_fill = ctl();
    v.widgets.hovered.bg_fill = ctl_hover();
    v.widgets.hovered.weak_bg_fill = ctl_hover();
    v.widgets.active.bg_fill = ctl_druck();
    v.widgets.active.weak_bg_fill = ctl_druck();
    v.widgets.open.bg_fill = key_on();
    v.widgets.open.weak_bg_fill = key_on();
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, t());
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, t_hi());
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0, t_hi());
    v.widgets.open.fg_stroke = egui::Stroke::new(1.0, key_on_fg());
    let et = if hell { egui::Theme::Light } else { egui::Theme::Dark };
    ctx.set_theme(et);
    ctx.set_visuals_of(et, v);
    ctx.all_styles_mut(|s| {
        s.text_styles.insert(egui::TextStyle::Body, schrift(FS_BASIS));
        s.text_styles.insert(egui::TextStyle::Button, schrift(FS_BASIS));
        s.text_styles.insert(egui::TextStyle::Small, schrift(FS_NEBEN));
        s.text_styles.insert(egui::TextStyle::Heading, schrift_semibold(FS_TITEL));
        s.text_styles.insert(egui::TextStyle::Monospace, schrift(FS_TEXT));
        s.spacing.menu_margin = egui::Margin::same(abstand::S as i8);
        s.spacing.button_padding = egui::vec2(abstand::M, abstand::XS);
        s.spacing.interact_size.y = H_S;
        s.spacing.item_spacing = egui::vec2(abstand::M, abstand::XS);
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

/// Panorama-Anzeige: „C“, „L18“, „R5“.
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
    fn stufen_sind_ganz_und_steigen() {
        for w in FS_STUFEN.windows(2) {
            assert!(w[0] < w[1]);
        }
        for s in FS_STUFEN {
            assert_eq!(s.fract(), 0.0, "halbe Schriftgröße {s}");
        }
        for (a, b) in [(H_XS, H_S), (H_S, H_M), (H_M, H_L), (RADIUS_S, RADIUS_M), (RADIUS_M, RADIUS_L)] {
            assert!(a < b);
        }
    }

    #[test]
    fn linie_ist_ein_geraetepixel_auf_beiden_monitoren() {
        assert_eq!(linie(1.0), 1.0);
        assert!((linie(1.7) * 1.7 - 1.0).abs() < 1e-6);
        assert!((linie(2.0) * 2.0 - 2.0).abs() < 1e-6);
        assert!((linie_stark(1.7) * 1.7 - 2.0).abs() < 1e-6);
    }

    #[test]
    fn zustaende_sind_unterscheidbar() {
        for t_wahl in OberflaechenThema::ALLE {
            thema_setzen_ohne_ctx(t_wahl);
            let z = Zustand::default();
            for art in [Knopf::Normal, Knopf::Still, Knopf::Akzent] {
                let ruhe = knopf_farben(art, z);
                let hover = knopf_farben(art, Zustand { hover: true, ..z });
                let druck = knopf_farben(art, Zustand { hover: true, gedrueckt: true, ..z });
                let aus = knopf_farben(art, Zustand { aus: true, ..z });
                assert_ne!(ruhe.0, hover.0, "{t_wahl:?}/{art:?}: Maus darüber sieht aus wie Ruhe");
                assert_ne!(hover.0, druck.0, "{t_wahl:?}/{art:?}: gedrückt sieht aus wie Maus darüber");
                assert_ne!(ruhe, aus, "{t_wahl:?}/{art:?}: aus sieht aus wie Ruhe");
            }
            let an = knopf_farben(Knopf::Normal, Zustand { an: true, ..z });
            let hover = knopf_farben(Knopf::Normal, Zustand { hover: true, ..z });
            assert_ne!(an.0, hover.0, "{t_wahl:?}: an == hover");
            assert_eq!(
                knopf_farben(Knopf::Normal, Zustand { aus: true, hover: true, gedrueckt: true, an: false }),
                knopf_farben(Knopf::Normal, Zustand { aus: true, ..z })
            );
        }
        thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
    }

    #[test]
    fn dual_theme_umschalten_und_kontrast() {
        thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
        assert!(!ist_hell());
        let p_nacht = panel();
        let t_nacht = t_hi();
        assert!(p_nacht.r() < 40 && t_nacht.r() > 200);

        thema_setzen_ohne_ctx(OberflaechenThema::AluHell);
        assert!(ist_hell());
        let p_hell = panel();
        let t_hell = t_hi();
        assert!(p_hell.r() > 210 && t_hell.r() < 40);
        // OLED bleibt auch in Alu-Hell tiefschwarz!
        assert!(oled().r() < 20 && oled().g() < 20 && oled().b() < 20);
        thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
    }

    #[test]
    fn unten_wie_f_und_nach_fenster() {
        assert_eq!(unten_hoehe(UNTEN_ANTEIL[0], 1209.0), 506.0);
        assert_eq!(unten_hoehe(UNTEN_ANTEIL[1], 1209.0), 384.0);
        let h = 1080.0 - 56.0 - 6.0;
        assert!((unten_hoehe(UNTEN_ANTEIL[0], h) - 426.0).abs() <= 1.0);
        assert_eq!(unten_hoehe(0.9, 500.0), 280.0);
    }
}
