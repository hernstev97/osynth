//! Gestaltung nach Version F (design/ui-vorschlaege/f-flach.html): flach, keine Verläufe,
//! keine Schatten, Inter mit gleich breiten Ziffern, harte Farbgrenzen bei Pegeln.
//! Alle Farben und Maße der Oberfläche kommen von hier.
//!
//! # Designsystem (UI-Feinschliff, 2.12.2026)
//!
//! Die Oberfläche benutzt feste Stufen statt loser Zahlen. Der Test
//! `crates/osynth/tests/designsystem.rs` liest den Quelltext und scheitert, wenn außerhalb
//! dieser Datei eine Schriftgröße, ein Eckenradius, eine Farbe oder eine 1-Punkt-Linie als
//! lose Zahl steht. Ausnahmen sind der Kompressor im Rack-Stil (`eigen/kompressor.rs`,
//! `eigen/rack.rs`) und die Fenster im Aussehen ihrer Vorbilder (`eigen/vorbild.rs`, das große
//! Fenster des Kanal-EQ in `eigen/eq/`; Stevens Entscheidung vom 02.12.2026).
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
use std::sync::Arc;

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

// Flächen
pub const APP: Color32 = rgb(0x1b1b1d);
pub const PANEL: Color32 = rgb(0x232325);
pub const HEAD: Color32 = rgb(0x28282a);
pub const WELL: Color32 = rgb(0x161617);
pub const CTL: Color32 = rgb(0x333336);
pub const CTL_HI: Color32 = rgb(0x45454a);
// Zustände eines Bedienelements (siehe `knopf_farben`). „Maus darüber“ liegt zwischen der
// ruhenden Fläche und „an“, damit man beides auseinanderhält; „gedrückt“ ist dunkler.
/// Maus über einem ruhenden Bedienelement
pub const CTL_HOVER: Color32 = rgb(0x3c3c40);
/// Maustaste unten
pub const CTL_DRUCK: Color32 = rgb(0x29292c);
/// Maus über einem Bedienelement, das an ist
pub const CTL_HI_HOVER: Color32 = rgb(0x4f4f55);
/// Fläche eines Bedienelements, das gerade nicht bedienbar ist
pub const CTL_AUS: Color32 = rgb(0x2a2a2c);
// Linien
pub const LINE: Color32 = rgb(0x111112);
pub const HAIR: Color32 = rgb(0x2e2e31);
pub const DIV: Color32 = rgb(0x1d1d1f);
pub const GRID: Color32 = rgb(0x262628);
pub const SECTION: Color32 = rgb(0x323235);
// Text
pub const T_HI: Color32 = rgb(0xf4f4f5);
pub const T: Color32 = rgb(0xdcdcdf);
pub const T_2: Color32 = rgb(0x9d9da3);
pub const T_3: Color32 = rgb(0x6b6b71);
/// Text eines Bedienelements, das gerade nicht bedienbar ist
pub const T_AUS: Color32 = rgb(0x55555a);
/// Reines Weiß: Namen auf Spurfarbe, Spitzenmarken, Auswahlrahmen
pub const WEISS: Color32 = rgb(0xffffff);
/// Reines Schwarz (nur als Grundlage für [`SCHLEIER`] und Schatten auf Farbe)
pub const SCHWARZ: Color32 = rgb(0x000000);
// Akzente
pub const AMBER: Color32 = rgb(0xefb03a);
pub const AMBER_TEXT: Color32 = rgb(0x24190a);
pub const GREEN: Color32 = rgb(0x5cc26a);
pub const RED: Color32 = rgb(0xe4554a);
pub const YELLOW: Color32 = rgb(0xe8c33f);
pub const YELLOW_TEXT: Color32 = rgb(0x231b02);
/// Akzent der Oberfläche: Hauptknopf eines Dialogs, Cycle, eigene Belegung. Immer Bernstein.
pub const AKZENT: Color32 = AMBER;
pub const AKZENT_TEXT: Color32 = AMBER_TEXT;
/// „Mithören“ und Hinweise ohne Dringlichkeit: Blau aus der Spurpalette
pub const BLAU: Color32 = rgb(0x4a87d3);
/// Eingefrorene Spur (OSY-32)
pub const EIS: Color32 = rgb(0x52b8ec);
/// Rand von Dialogen und frei liegenden Fenstern: heller als [`LINE`], damit sie sich vom
/// abgedunkelten Hintergrund lösen
pub const FENSTER_RAND: Color32 = rgb(0x3a3a3e);
/// Abdunklung hinter einem Dialog
pub const SCHLEIER: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 112);
// Drehregler
pub const KNOB_TRACK: Color32 = rgb(0x3a3a3e);
pub const KNOB_CAP: Color32 = rgb(0x2c2c2f);
pub const KNOB_CAP_HOVER: Color32 = rgb(0x38383d);
pub const KNOB_POINTER: Color32 = rgb(0xf4f4f5);
pub const KNOB_VALUE: Color32 = rgb(0xcfcfd3);
pub const FADER_CAP: Color32 = rgb(0x515156);
pub const FADER_CAP_HOVER: Color32 = rgb(0x5e5e64);
pub const FADER_CAP_DRUCK: Color32 = rgb(0x696970);
pub const MAKRO_TEXT: Color32 = rgb(0x18181a);
// Flächen, die Mixer, Spurkopf und Geräte-Kette teilen (aus F)
/// `.th.act`: ausgewählter Spurkopf
pub const KOPF_AKTIV: Color32 = rgb(0x2d2d30);
/// `.strip.selc`: ausgewählter Kanalzug
pub const ZUG_AKTIV: Color32 = rgb(0x2b2b2e);
/// `.strip.bus`
pub const ZUG_BUS: Color32 = rgb(0x1f1f21);
/// `.strip.mst`
pub const ZUG_MASTER: Color32 = rgb(0x2a2a2c);
/// Namensfeld des Masters
pub const NAME_MASTER: Color32 = rgb(0x55555a);
/// `.dev .dh`: Kopf eines Geräts
pub const GERAET_KOPF: Color32 = rgb(0x2f2f32);
/// Spitzenmarke in den Pegeln
pub const PEGEL_SPITZE: Color32 = WEISS;
/// „I“ (Mithören) aktiv. Bernstein ist schon M, Gelb S, Rot R.
pub const MITHOEREN_AN: Color32 = BLAU;
/// Namen auf Spurfarbe (`.sname`)
pub const NAME_TEXT: Color32 = WEISS;
// Bildlaufleiste (af-09, wie macOS): Griff halb durchsichtig, damit er auf dunkler Fläche und
// auf farbigen Clips gleich lesbar ist; dazu eine dunkle Kontur.
pub const BILDLAUF_GRIFF: Color32 = Color32::from_rgba_premultiplied(0x74, 0x74, 0x78, 0xb8);
pub const BILDLAUF_GRIFF_AKTIV: Color32 = Color32::from_rgba_premultiplied(0xa4, 0xa4, 0xaa, 0xe6);
pub const BILDLAUF_KONTUR: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 0x60);
/// Bahn hinter dem Griff, nur beim Überfahren und Ziehen: fast deckendes Panel
pub const BILDLAUF_BAHN: Color32 = Color32::from_rgba_premultiplied(0x1f, 0x1f, 0x21, 0xe0);

// Raster (OSY-4, Stevens Entscheidung 30.11.: Variante B „FL-nah“). Linien sind weiß mit
// Deckkraft, damit sie auf jeder Unterlage gleich wirken (Fläche, F-Taktstreifen, gewählte
// Spur, Schwarztasten-Zeile). Alle Linien sind 1 physisches Pixel breit.
const fn weiss(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(a, a, a, a)
}
/// Taktstreifen im Arrangement wie in F (Entscheidung 13).
pub const TAKTSTREIFEN: Color32 = rgb(0x2f2f32);
/// Arrangement: Taktlinie
pub const RASTER_TAKT: Color32 = weiss(46);
/// Arrangement: Schlaglinie (Einheit des Nenners)
pub const RASTER_SCHLAG: Color32 = weiss(22);
/// Arrangement: Linie des Rasterwerts (1/16, 1/8 T …)
pub const RASTER_FEIN: Color32 = weiss(10);
/// Pianoroll und Audio-Editor: Taktlinie
pub const ROLL_TAKT: Color32 = weiss(56);
/// Pianoroll und Audio-Editor: Schlaglinie
pub const ROLL_SCHLAG: Color32 = weiss(26);
/// Pianoroll und Audio-Editor: Linie des Rasterwerts
pub const ROLL_FEIN: Color32 = weiss(13);
/// Pianoroll und Audio-Editor: jeder zweite Takt leicht abgesetzt (FL)
pub const ROLL_TAKTBAND: Color32 = weiss(8);
/// Pianoroll: Zeile einer weißen Taste
pub const ROLL_ZEILE_WEISS: Color32 = rgb(0x252528);
/// Pianoroll: Zeile einer schwarzen Taste, dunkler (FL)
pub const ROLL_ZEILE_SCHWARZ: Color32 = rgb(0x19191b);
/// Pianoroll: Trennlinie zwischen zwei Zeilen
pub const ROLL_ZEILENLINIE: Color32 = weiss(5);
/// Pianoroll: Linie unter jedem C
pub const ROLL_OKTAVLINIE: Color32 = weiss(26);

/// Step-Sequencer (OSY-26, Entwurf `design/automation-steps/steps.html`): Step-Knopf aus
pub const STEP_AUS: Color32 = rgb(0x303034);
/// Step-Knopf aus, jede zweite Gruppe etwas heller (FL)
pub const STEP_AUS_GRUPPE: Color32 = rgb(0x3a3a3f);
/// Ring des kleinen Reglers je Zeile
pub const STEP_REGLER: Color32 = rgb(0x55555b);

/// Spurfarben (Index = `osynth_modell::Farbe`)
pub const SPURFARBEN: [Color32; 11] = [
    rgb(0xd4574d), rgb(0xdc8a3a), rgb(0xd6b43e), rgb(0x4a87d3), rgb(0x8a6fc8), rgb(0xc66597),
    rgb(0x5aa957), rgb(0x3ea5b4), rgb(0xad845c), rgb(0x848ca2), rgb(0x85858a),
];
/// Farben der Makrofelder in der Geräte-Kette
pub const MAKROFARBEN: [Color32; 7] = [
    rgb(0xe0c060), rgb(0x9cc461), rgb(0xa897dc), rgb(0xdf98b3), rgb(0x84ade2), rgb(0xe6a264), rgb(0x6cc2a3),
];

pub fn spurfarbe(i: u8) -> Color32 {
    SPURFARBEN[i as usize % SPURFARBEN.len()]
}

/// Pegelanzeige: harte Grenzen grün bis 74 %, gelb bis 90 %, darüber rot (wie in F).
pub fn pegelfarbe(anteil: f32) -> Color32 {
    if anteil < 0.74 { GREEN } else if anteil < 0.90 { YELLOW } else { RED }
}

// Maße (logische Punkte, wie die CSS-Pixel in F)
pub const KOPF_H: f32 = 56.0;
pub const LEISTE_B: f32 = 60.0;
pub const SPURKOPF_B: f32 = 372.0;
pub const WERKZEUG_H: f32 = 40.0;
pub const LINEAL_H: f32 = 40.0;
pub const SPUR_H: f32 = 68.0;
pub const UNTEN_H: f32 = 506.0;
pub const UNTEN_KETTE_H: f32 = 384.0;
/// Höhe des unteren Bereichs als Anteil an der Höhe unter der Kopfzeile, je Reiter
/// (Mixer, Geräte, Editor). Aus F abgeleitet: 506 bzw. 384 Punkte bei 1271 − 56 − 6 = 1209.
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

/// Abstandsstufen in Punkten. Jeder Abstand zwischen Elementen und jeder Innenabstand kommt
/// aus dieser Reihe; Zwischenwerte (3, 5, 7, 9, 10 …) gibt es nicht.
///
/// Faustregel: `XXS` trennt Dinge, die eine Einheit sind (Pegel links/rechts), `XS` Knöpfe
/// einer Reihe (M S R I), `S` Symbol und Text, `M` Gruppen einer Leiste und den Innenabstand
/// kleiner Felder, `L` den Rand eines Panels, `XL` den Rand eines Dialogs, `XXL` Abschnitte.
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

/// Höhen von Bedienelementen. Vier Stufen, mehr gibt es nicht.
/// 18: M/S/R/I, Slots und Felder im Kanalzug, Marken.
pub const H_XS: f32 = 18.0;
/// 22: Felder und Auswahlfelder in Menüs, Listen und Geräten; Zeilen in dichten Listen.
pub const H_S: f32 = 22.0;
/// 26: Knöpfe und Gruppen in Werkzeugleisten der Editoren und in Dialogen; Menüzeilen.
pub const H_M: f32 = 26.0;
/// 32: Knöpfe und Gruppen der Kopfzeile und der Arrangement-Leiste.
pub const H_L: f32 = 32.0;
/// Knopfgruppe der Kopfzeile (alt, gleich [`H_L`])
pub const GRP_H: f32 = H_L;
/// Knopfgruppe einer Werkzeugleiste (alt, gleich [`H_M`])
pub const GRP_SM_H: f32 = H_M;

/// Kantenlängen von Symbolen: 12 in dichten Listen und Marken, 14 in Werkzeugleisten der
/// Editoren ([`H_M`]), 16 in der Kopfzeile ([`H_L`]) und der linken Leiste.
pub const ICON_S: f32 = 12.0;
pub const ICON_M: f32 = 14.0;
pub const ICON_L: f32 = 16.0;

/// Eckenradien. 2: Marken, Noten, Steps, Pegel, Clips. 4: jedes Bedienelement (Knopf, Feld,
/// Gruppe, Menüzeile). 6: Panels, Menüs, Dialoge, Fenster. Kreise und Pillen rechnen ihren
/// Radius aus der Höhe (`h / 2`).
pub const RADIUS_S: f32 = 2.0;
pub const RADIUS_M: f32 = 4.0;
pub const RADIUS_L: f32 = 6.0;
/// Radius eines Panels (alt, gleich [`RADIUS_L`])
pub const PANEL_RADIUS: f32 = RADIUS_L;
/// Radius eines Bedienelements (alt, gleich [`RADIUS_M`])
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

/// Breite einer Trennlinie oder eines Rahmens in Punkten: genau ein Gerätepixel bis unter
/// Skalierung 2, darüber `floor(Skalierung)` (wie ein Browser `1px` zeichnet). Auf DP-2
/// (1,7) und HDMI-A-1 (1,0) ist das je 1 Pixel, nie eine unscharfe 1,7-Pixel-Linie.
pub fn linie(ppp: f32) -> f32 {
    ppp.floor().max(1.0) / ppp
}

/// Betonte Linie (Playhead-Kopf, Auswahlrahmen, Ablageziel): doppelt so breit wie [`linie`].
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

/// Schriftstufen in Punkten. Halbe Größen gibt es nicht, weil sie auf HDMI-A-1 (Skalierung
/// 1,0) je nach Zeichen unterschiedlich aufs Pixelraster fallen.
/// 9: Skalen, Achsenzahlen, Unterzeilen der Anzeige (TAKT, SCHLAG).
pub const FS_MIKRO: f32 = 9.0;
/// 10: M/S/R/I, Abschnittstitel in Versalien, Beschriftung der linken Leiste.
pub const FS_KLEIN: f32 = 10.0;
/// 11: Nebenangaben, Slots und Felder im Kanalzug, Clip-Namen, Werte an Reglern.
pub const FS_NEBEN: f32 = 11.0;
/// 12: Standard in Werkzeugleisten der Editoren, Listen, Feldern, kleinen Knopfgruppen.
pub const FS_TEXT: f32 = 12.0;
/// 13: Menüs, Dialogtext, Knöpfe der Kopfzeile, Spurnamen.
pub const FS_BASIS: f32 = 13.0;
/// 15: Titel von Panels, Dialogen und Fenstern.
pub const FS_TITEL: f32 = 15.0;
/// 18: Zahlen zweiter Ordnung in der Anzeige (Zeit, Tonart).
pub const FS_ANZEIGE: f32 = 18.0;
/// 23: große Zahlen (Takt, Tempo, LUFS).
pub const FS_ZAHL: f32 = 23.0;
/// 30: größte Zahl einer Messanzeige.
pub const FS_LOGO: f32 = 30.0;
/// Alle Stufen, für den Test.
pub const FS_STUFEN: [f32; 9] = [FS_MIKRO, FS_KLEIN, FS_NEBEN, FS_TEXT, FS_BASIS, FS_TITEL, FS_ANZEIGE, FS_ZAHL, FS_LOGO];

/// Zustand eines Bedienelements für die Farbwahl.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Zustand {
    /// Maus darüber
    pub hover: bool,
    /// Maustaste unten
    pub gedrueckt: bool,
    /// eingeschaltet oder gewählt (Reiter, Schalter, Segment)
    pub an: bool,
    /// gerade nicht bedienbar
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
    /// graue Fläche [`CTL`]
    Normal,
    /// ohne Fläche, erst die Maus zeigt sie (Schließen-Kreuz, Symbolknöpfe in Listen)
    Still,
    /// Hauptknopf: Bernstein
    Akzent,
}

/// Fläche (keine bei `None`) und Textfarbe eines Knopfs in einem Zustand. Die eine Stelle,
/// an der steht, wie „Maus darüber“, „gedrückt“, „an“ und „aus“ aussehen.
pub fn knopf_farben(art: Knopf, z: Zustand) -> (Option<Color32>, Color32) {
    match art {
        Knopf::Normal => {
            if z.aus {
                (Some(CTL_AUS), T_AUS)
            } else if z.gedrueckt {
                (Some(CTL_DRUCK), if z.an { T_HI } else { T })
            } else if z.an {
                (Some(if z.hover { CTL_HI_HOVER } else { CTL_HI }), T_HI)
            } else if z.hover {
                (Some(CTL_HOVER), T_HI)
            } else {
                (Some(CTL), T)
            }
        }
        Knopf::Still => {
            if z.aus {
                (None, T_AUS)
            } else if z.gedrueckt {
                (Some(CTL_DRUCK), T_HI)
            } else if z.an {
                (Some(if z.hover { CTL_HI_HOVER } else { CTL_HI }), T_HI)
            } else if z.hover {
                (Some(CTL), T_HI)
            } else {
                (None, T_2)
            }
        }
        Knopf::Akzent => {
            if z.aus {
                (Some(mischen(AKZENT, PANEL, 0.6)), mischen(AKZENT_TEXT, PANEL, 0.3))
            } else {
                (Some(farbe_im_zustand(AKZENT, z)), AKZENT_TEXT)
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

/// Farbe heller (f > 0) oder dunkler (f < 0) machen, wie `shade()` in F.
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

/// Farbe mit Deckkraft 0…1 (für Flächen über wechselndem Grund: Auswahl, Ablageziel, Blenden).
pub fn deckend(c: Color32, deckkraft: f32) -> Color32 {
    c.gamma_multiply(deckkraft.clamp(0.0, 1.0))
}

/// Vorschläge, die die Bedienung ändern würden, sind gebaut, aber aus (Bedienung entscheidet
/// Steven, siehe `docs/ui-feinschliff-2026-12-02.md`). Zum Ansehen:
/// `OSYNTH_VORSCHLAG=name1,name2 target/release/osynth`. Übernimmt Steven einen Vorschlag,
/// wird er fest eingebaut und der Schalter entfällt.
pub fn vorschlag(name: &str) -> bool {
    static AN: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    AN.get_or_init(|| std::env::var("OSYNTH_VORSCHLAG").unwrap_or_default().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
        .iter()
        .any(|n| n == name)
}

// ---------------------------------------------------------------------------
// Farbrollen der Bereiche. Jeder Bereich hat seinen eigenen Block, damit neue Rollen beim
// Zusammenführen nicht kollidieren. Eine Rolle beschreibt, wofür die Farbe steht, nicht wie
// sie aussieht.
// ---------------------------------------------------------------------------

// --- Rollen: Kopfzeile, linke Leiste, Dialoge, Meldungen (Paket K) ---
/// Nebentext auf dem roten Ausgangsschutz-Banner („NaN von Serum 2 auf Bass“)
pub const SCHUTZ_TEXT: Color32 = rgb(0xffe4e1);
/// Knopf „Freigeben“ auf dem roten Ausgangsschutz-Banner
pub const SCHUTZ_KNOPF: Color32 = rgb(0xa82c24);
// --- Ende Paket K ---

// --- Rollen: Arrangement, Spurköpfe, Automation, Tempo (Paket A) ---
/// Ausgewählte Spur in der Spurfläche des Arrangements
pub const SPUR_AKTIV: Color32 = rgb(0x27272a);
/// Spurkopf eines Ordner- oder Summen-Stapels
pub const ORDNER_KOPF: Color32 = rgb(0x1e1f26);
/// Spurfläche eines Ordner- oder Summen-Stapels
pub const ORDNER_SPUR: Color32 = rgb(0x1d1e24);
/// Einzugsstreifen für Kinder eines Stapels
pub const ORDNER_EINZUG: Color32 = rgb(0x14151a);
/// Leichte Frost-Überlagerung auf eingefrorenen Clips
pub const EIS_SCHLEIER: Color32 = Color32::from_rgba_premultiplied(8, 12, 16, 95);
/// Getönte Ablagefläche für „Neue Spur mit …“ (Bernstein, zurückhaltend)
pub const ABLAGE_TOENUNG: Color32 = Color32::from_rgba_premultiplied(0x11, 0x0c, 0x04, 18);
/// Automationsmodus Read (Fläche und Text)
pub const AUTO_READ_BG: Color32 = rgb(0x2c4a31);
pub const AUTO_READ_FG: Color32 = rgb(0x9be0a5);
/// Automationsmodi Touch, Latch, Write (Fläche und Text)
pub const AUTO_SCHREIB_BG: Color32 = rgb(0x5a2a26);
pub const AUTO_SCHREIB_FG: Color32 = rgb(0xf0a39c);
/// Unterspur der Automation: Kopf und Kurvenfläche
pub const AUTO_KOPF: Color32 = rgb(0x202022);
pub const AUTO_FLAECHE: Color32 = rgb(0x19191b);
/// Tempo-Kurve in der globalen Tempo-Spur
pub const TEMPO_KURVE: Color32 = rgb(0x6ea3e6);
// --- Ende Paket A ---

// --- Rollen: Pianoroll, Reglerspuren, Step-Sequencer, Drummer, Audio-Editor (Paket E) ---
/// Pianoroll-Klaviatur: weiße Tasten, schwarze Tasten, Trennlinien und Oktavbeschriftung
pub const KLAVIATUR_WEISS: Color32 = rgb(0xc9c9cd);
pub const KLAVIATUR_SCHWARZ: Color32 = rgb(0x1a1a1c);
pub const KLAVIATUR_LINIE: Color32 = rgb(0xa0a0a5);
pub const KLAVIATUR_OKTAVE: Color32 = rgb(0x8a8a90);
pub const KLAVIATUR_TEXT: Color32 = rgb(0x3a3a3e);
/// Griff auf dem Trenner zwischen Notengitter und Anschlag-Spur
pub const TRENNER_GRIFF: Color32 = rgb(0x4a4a50);
/// Gewählte Zeile im Step-Sequencer (dezent, damit leere Steps sichtbar bleiben)
pub const STEP_ZEILE_AKTIV: Color32 = rgb(0x28282b);
/// Hilfslinien im XY-Feld des Drummers
pub const DRUMMER_GITTER: Color32 = rgb(0x252528);
// --- Ende Paket E ---

// --- Rollen: Mixer, Geräte-Kette, Presets (Paket M) ---
/// Kanalzug eines Unterkanals (Drum-Kit-Zeile oder Multi-Out-Neben-Ausgang)
pub const ZUG_UNTERKANAL: Color32 = rgb(0x16171c);
/// Fläche der Marke „Eingefroren“ auf einer eingefrorenen Gerätekarte
pub const EIS_MARKE_BG: Color32 = rgb(0x162836);
/// Frost-Überlagerung auf einer eingefrorenen Gerätekarte
pub const EIS_SCHLEIER_KARTE: Color32 = Color32::from_rgba_premultiplied(11, 14, 18, 145);
/// Abdunklung einer Gerätekarte, während sie verschoben wird
pub const ZIEH_SCHLEIER: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 90);
// --- Ende Paket M ---

// --- Rollen: Fenster der eigenen Geräte (Paket G) ---
/// Kurven-Raster in eigenen Geräten: feine Frequenzlinien, beschriftete Linien, 0-dB-Linie
pub const KURVE_RASTER_FEIN: Color32 = rgb(0x1c1c1e);
pub const KURVE_RASTER: Color32 = rgb(0x262628);
pub const KURVE_RASTER_NULL: Color32 = rgb(0x4a4a4f);
/// Externe Sidechain-Linie im Analyzer des Kanal-EQ (Blaugrün aus der Spurpalette)
pub const EQ_SIDECHAIN: Color32 = rgb(0x3ea5b4);
/// Wellenform im Limiter: Eingang und Ausgang (mit Deckkraft gezeichnet)
pub const LIMITER_EIN: Color32 = rgb(0x96969e);
pub const LIMITER_AUS: Color32 = rgb(0xd2d4dc);
/// OSYNTH Sampler (OSY-99): Wellenform aktiv / außerhalb Start–Ende, Loop, Slices, Hüllkurven
pub const SAMPLER_WELLE: Color32 = rgb(0xcfcfd6);
pub const SAMPLER_WELLE_AUS: Color32 = rgb(0x4b4b52);
pub const SAMPLER_LOOP_BG: Color32 = Color32::from_rgba_premultiplied(0x2e, 0x22, 0x0b, 46);
pub const SAMPLER_SLICE: Color32 = AMBER;
pub const SAMPLER_KURVE_BG: Color32 = Color32::from_rgba_premultiplied(0x28, 0x1e, 0x0a, 42);
pub const SAMPLER_FADE_BG: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 96);
// --- Ende Paket G ---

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

    let mut v = egui::Visuals::dark();
    v.panel_fill = APP;
    v.extreme_bg_color = WELL;
    v.faint_bg_color = HEAD;
    v.override_text_color = Some(T);
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.window_stroke = egui::Stroke::new(1.0, LINE);
    // Menüs von egui (`context_menu`, `Popup::menu` ohne eigenen Rahmen) sehen aus wie
    // `malen::menue_rahmen`: Fläche HEAD, Radius L.
    v.window_fill = HEAD;
    v.window_corner_radius = ecke_l();
    v.menu_corner_radius = ecke_l();
    v.selection.bg_fill = CTL_HI;
    v.selection.stroke = egui::Stroke::new(1.0, deckend(AKZENT, 0.85));
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = egui::CornerRadius::same(CTL_RADIUS as u8);
        w.bg_stroke = egui::Stroke::NONE;
        w.expansion = 0.0;
    }
    v.widgets.inactive.bg_fill = CTL;
    v.widgets.inactive.weak_bg_fill = CTL;
    v.widgets.hovered.bg_fill = CTL_HOVER;
    v.widgets.hovered.weak_bg_fill = CTL_HOVER;
    v.widgets.active.bg_fill = CTL_DRUCK;
    v.widgets.active.weak_bg_fill = CTL_DRUCK;
    v.widgets.open.bg_fill = CTL_HI;
    v.widgets.open.weak_bg_fill = CTL_HI;
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, T);
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, T_HI);
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0, T_HI);
    v.widgets.open.fg_stroke = egui::Stroke::new(1.0, T_HI);
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.all_styles_mut(|s| {
        s.text_styles.insert(egui::TextStyle::Body, schrift(FS_BASIS));
        // Knöpfe von egui stehen fast nur noch in Menüs: dort wie `malen::menue_eintrag`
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

/// Panorama-Anzeige wie in F (`fmtPan`: Prozent, ±100): „C“, „L18“, „R5“.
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
        let z = Zustand::default();
        for art in [Knopf::Normal, Knopf::Still, Knopf::Akzent] {
            let ruhe = knopf_farben(art, z);
            let hover = knopf_farben(art, Zustand { hover: true, ..z });
            let druck = knopf_farben(art, Zustand { hover: true, gedrueckt: true, ..z });
            let aus = knopf_farben(art, Zustand { aus: true, ..z });
            assert_ne!(ruhe.0, hover.0, "{art:?}: Maus darüber sieht aus wie Ruhe");
            assert_ne!(hover.0, druck.0, "{art:?}: gedrückt sieht aus wie Maus darüber");
            assert_ne!(ruhe, aus, "{art:?}: aus sieht aus wie Ruhe");
        }
        // „an“ ist nicht „Maus darüber“ (vorher beide CTL_HI)
        let an = knopf_farben(Knopf::Normal, Zustand { an: true, ..z });
        let hover = knopf_farben(Knopf::Normal, Zustand { hover: true, ..z });
        assert_ne!(an.0, hover.0);
        // ein ausgeschalteter Knopf reagiert nicht auf die Maus
        assert_eq!(knopf_farben(Knopf::Normal, Zustand { aus: true, hover: true, gedrueckt: true, an: false }), knopf_farben(Knopf::Normal, Zustand { aus: true, ..z }));
    }

    #[test]
    fn unten_wie_f_und_nach_fenster() {
        // F: 2259 × 1271 → genau 506 bzw. 384
        assert_eq!(unten_hoehe(UNTEN_ANTEIL[0], 1209.0), 506.0);
        assert_eq!(unten_hoehe(UNTEN_ANTEIL[1], 1209.0), 384.0);
        // 1920 × 1080 (HDMI-A-1): kleiner, das Arrangement behält mehr
        let h = 1080.0 - 56.0 - 6.0;
        assert!((unten_hoehe(UNTEN_ANTEIL[0], h) - 426.0).abs() <= 1.0);
        // sehr niedriges Fenster: Arrangement mindestens 220
        assert_eq!(unten_hoehe(0.9, 500.0), 280.0);
    }
}
