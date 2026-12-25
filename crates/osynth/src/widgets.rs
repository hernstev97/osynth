//! Bedienelemente nach Version F (design/ui-vorschlaege/f-flach.html, common.js):
//! Drehregler wie `DAW.knob`, vertikaler Fader mit Skala +6 … −40, Mini-Fader im Spurkopf,
//! Pegelanzeigen mit harten Farbgrenzen und Spitzenhaltung, M/S/R-Knöpfe, Knopfgruppen
//! (`.grp`), Auswahlfelder (`.out`), kleine Linien-Icons.
//!
//! Alles wird direkt gezeichnet (Painter) und über `Ui::interact` bedient, damit Maße und
//! Farben exakt denen in F entsprechen. Maße sind logische Punkte (= CSS-Pixel in F).
use crate::theme;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Painter, Pos2, Rect, Response, Sense, Stroke,
    Ui, Vec2, pos2, vec2,
};
use std::collections::HashMap;

// Flächen, die Mixer, Spurkopf und Geräte-Kette teilen, und das Aufhellen stehen im Thema.
pub use crate::theme::{
    NAME_TEXT, PEGEL_SPITZE, geraet_kopf, kopf_aktiv, mithoeren_an, name_master, schattieren,
    zug_aktiv, zug_bus, zug_master,
};

/// Wert für „−∞“ im Modell (`osynth_modell::db_zu_faktor` macht daraus 0).
pub const STILLE_DB: f64 = -144.0;
/// Oberes Ende des Faders
pub const FADER_MAX_DB: f64 = 6.0;
/// Unteres Ende des Faders; darunter ist −∞
pub const FADER_BODEN_DB: f64 = -60.0;
const FADER_KURVE: f64 = 1.8;
/// Teilstriche der Faderskala in F
pub const SKALA: [f64; 6] = [6.0, 0.0, -6.0, -12.0, -24.0, -40.0];

/// dB → Faderweg 0…1 (wie `dbPos` in F: ((dB + 60) / 66)^1,8).
#[allow(clippy::neg_cmp_op_on_partial_ord)] // `!(x > a)` fängt NaN mit ab
pub fn db_zu_weg(db: f64) -> f32 {
    if !(db > FADER_BODEN_DB) {
        return 0.0;
    }
    ((db - FADER_BODEN_DB) / (FADER_MAX_DB - FADER_BODEN_DB)).min(1.0).powf(FADER_KURVE) as f32
}

/// Faderweg 0…1 → dB. Weg 0 ist −∞ ([`STILLE_DB`]).
#[allow(clippy::neg_cmp_op_on_partial_ord)] // `!(x > a)` fängt NaN mit ab
pub fn weg_zu_db(w: f32) -> f64 {
    if !(w > 0.0) {
        return STILLE_DB;
    }
    let x = (w.min(1.0) as f64).powf(1.0 / FADER_KURVE);
    FADER_BODEN_DB + x * (FADER_MAX_DB - FADER_BODEN_DB)
}

/// Auf 0,1 dB runden; ganz unten wird −∞ daraus.
pub fn db_runden(db: f64) -> f64 {
    if db <= FADER_BODEN_DB + 0.05 { STILLE_DB } else { ((db * 10.0).round() / 10.0).min(FADER_MAX_DB) }
}

/// Zahl ohne Einheit wie in F: „−3,2“, „+1,5“, „0,0“, „−∞“.
pub fn db_zahl(db: f64) -> String {
    if !db.is_finite() || db <= STILLE_DB {
        return "−∞".into();
    }
    let s = theme::zahl(db, 1);
    if db >= 0.05 { format!("+{s}") } else { s }
}

/// dB mit Einheit: „−3,2 dB“, „+1,5 dB“, „−∞ dB“.
pub fn db_text(db: f64) -> String {
    format!("{} dB", db_zahl(db))
}

/// Pan-Anzeige („C“, „L18“, „R5“), siehe `theme::pan`.
pub fn pan_text(p: f64) -> String {
    theme::pan(p)
}

/// Pan −1…+1 → Reglerwert 0…1
pub fn pan_zu_regler(p: f64) -> f64 {
    (0.5 + p.clamp(-1.0, 1.0) / 2.0).clamp(0.0, 1.0)
}

/// Reglerwert 0…1 → Pan −1…+1 (auf 1 % gerundet, damit die Mitte erreichbar bleibt)
pub fn regler_zu_pan(v: f64) -> f64 {
    ((v.clamp(0.0, 1.0) * 2.0 - 1.0) * 100.0).round() / 100.0
}

/// Winkel eines Drehreglers in Grad, 0 = oben, im Uhrzeigersinn; Bereich −135 … +135.
pub fn regler_winkel(v: f32) -> f32 {
    -135.0 + 270.0 * v.clamp(0.0, 1.0)
}

const PEGEL_BODEN_DB: f32 = -60.0;
/// Kurve so gewählt, dass −6 dBFS bei 74 % (gelb ab hier) und 0 dBFS bei 90 % (rot ab hier)
/// liegen – die harten Farbgrenzen aus F. Oben endet die Anzeige bei etwa +3,5 dBFS.
const PEGEL_KURVE: f32 = 1.857_8;

/// Pegel in dBFS → Anteil der Anzeigehöhe 0…1.
#[allow(clippy::neg_cmp_op_on_partial_ord)] // `!(x > a)` fängt NaN mit ab
pub fn pegel_anteil(db: f32) -> f32 {
    if db.is_nan() {
        return 1.0;
    }
    if !(db > PEGEL_BODEN_DB) {
        return 0.0;
    }
    (0.9 * ((db - PEGEL_BODEN_DB) / -PEGEL_BODEN_DB).powf(PEGEL_KURVE)).min(1.0)
}

/// Linearer Pegel → dBFS (Stille = −144, NaN/Inf = +144 damit es rot leuchtet).
pub fn lin_zu_db(x: f32) -> f32 {
    if !x.is_finite() {
        return 144.0;
    }
    if x <= 1e-7 { -144.0 } else { 20.0 * x.log10() }
}

/// Spitzenhaltung: hält den höchsten Wert [`HALTEZEIT_S`], dann fällt er mit [`ABFALL_DB_S`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spitzenhaltung {
    pub db: f32,
    alter: f32,
}

pub const HALTEZEIT_S: f32 = 1.5;
pub const ABFALL_DB_S: f32 = 20.0;
/// Rücklauf der Pegelanzeige selbst (dB pro Sekunde)
pub const RUECKLAUF_DB_S: f32 = 26.0;

impl Default for Spitzenhaltung {
    fn default() -> Self {
        Spitzenhaltung { db: -144.0, alter: 0.0 }
    }
}

impl Spitzenhaltung {
    pub fn schritt(&mut self, neu_db: f32, dt: f32) {
        if neu_db >= self.db {
            self.db = neu_db;
            self.alter = 0.0;
        } else {
            self.alter += dt;
            if self.alter > HALTEZEIT_S {
                self.db = (self.db - ABFALL_DB_S * dt).max(neu_db);
            }
        }
    }
}

/// Anzeige mit Rücklauf: steigt sofort, fällt mit [`RUECKLAUF_DB_S`].
pub fn ruecklauf(anzeige_db: f32, neu_db: f32, dt: f32) -> f32 {
    if neu_db >= anzeige_db { neu_db } else { (anzeige_db - RUECKLAUF_DB_S * dt).max(neu_db).max(-144.0) }
}

// ---------------------------------------------------------------------------
// Pegel je Kanal über die Bilder hinweg (Rücklauf, Spitzenhaltung, Maximalwert)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct KanalPegel {
    anzeige: [f32; 2],
    halt: [Spitzenhaltung; 2],
    max_db: f32,
    bild: u64,
}

impl Default for KanalPegel {
    fn default() -> Self {
        KanalPegel { anzeige: [-144.0; 2], halt: [Spitzenhaltung::default(); 2], max_db: -144.0, bild: u64::MAX }
    }
}

#[derive(Clone, Default)]
struct PegelSpeicher(HashMap<String, KanalPegel>);

/// Was eine Pegelanzeige für ein Bild braucht.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PegelWerte {
    /// Höhe der Anzeige links/rechts, 0…1
    pub anteil: [f32; 2],
    /// Höhe der Spitzenmarke links/rechts, 0…1
    pub halt: [f32; 2],
    /// höchste Spitze seit dem letzten Zurücksetzen, dBFS
    pub max_db: f32,
}

impl PegelWerte {
    /// Für einkanalige Anzeigen (Spurkopf): der lautere Kanal.
    pub fn mono(&self) -> f32 {
        self.anteil[0].max(self.anteil[1])
    }
}

fn pegel_id() -> Id {
    Id::unique("osynth-c2-pegel")
}

/// Projektwechsel: Pegel-Zwischenspeicher aller Kanäle freigeben.
pub fn pegel_zuruecksetzen(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove_temp::<PegelSpeicher>(pegel_id());
    });
}

/// Pegel eines Kanals (`kanal_id` wie in `Status.pegel`, Master = "master") für dieses Bild.
/// Rücklauf und Spitzenhaltung laufen je Bild genau einmal, auch wenn derselbe Kanal an
/// mehreren Stellen angezeigt wird (Spurkopf und Mixer).
pub fn pegel_lesen(ctx: &egui::Context, status: &osynth_engine::Status, kanal_id: &str) -> PegelWerte {
    let bild = ctx.cumulative_frame_nr();
    let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
    let roh = status.pegel.iter().find(|(id, _)| id == kanal_id).map(|(_, p)| p.spitze);
    let werte = ctx.data_mut(|d| {
        let speicher = d.get_temp_mut_or_default::<PegelSpeicher>(pegel_id());
        let k = speicher.0.entry(kanal_id.to_string()).or_default();
        if k.bild != bild {
            k.bild = bild;
            for i in 0..2 {
                let neu = roh.map(|s| lin_zu_db(s[i])).unwrap_or(-144.0);
                k.anzeige[i] = ruecklauf(k.anzeige[i], neu, dt);
                k.halt[i].schritt(neu, dt);
                k.max_db = k.max_db.max(neu);
            }
        }
        PegelWerte {
            anteil: [pegel_anteil(k.anzeige[0]), pegel_anteil(k.anzeige[1])],
            halt: [pegel_anteil(k.halt[0].db), pegel_anteil(k.halt[1].db)],
            max_db: k.max_db,
        }
    });
    if werte.anteil[0] > 0.0 || werte.anteil[1] > 0.0 || werte.halt[0] > 0.0 || werte.halt[1] > 0.0 {
        ctx.request_repaint();
    }
    werte
}

/// Maximalwert eines Kanals zurücksetzen (Klick auf die Spitzenanzeige, wie in Logic).
pub fn pegel_max_zuruecksetzen(ctx: &egui::Context, kanal_id: &str) {
    ctx.data_mut(|d| {
        let speicher = d.get_temp_mut_or_default::<PegelSpeicher>(pegel_id());
        if let Some(k) = speicher.0.get_mut(kanal_id) {
            k.max_db = -144.0;
        }
    });
}

// ---------------------------------------------------------------------------
// Pixelgenaue Linien und Text
// ---------------------------------------------------------------------------

/// Breite einer 1-px-Linie aus F in Punkten, siehe [`theme::linie`] (1,0 → 1 px, 1,7 → 1 px).
pub fn linienbreite(ppp: f32) -> f32 {
    theme::linie(ppp)
}

/// Lage einer Linie aufs Pixelraster legen: bei ungerader Pixelbreite auf die Pixelmitte
/// (`theme::snap`), bei gerader auf die Pixelkante.
pub fn linie_lage(v: f32, ppp: f32) -> f32 {
    let px = ppp.floor().max(1.0) as i32;
    if px % 2 == 1 { theme::snap(v, ppp) } else { (v * ppp).round() / ppp }
}

/// Waagerechte 1-px-Linie.
pub fn linie_h(p: &Painter, x0: f32, x1: f32, y: f32, farbe: Color32) {
    let ppp = p.pixels_per_point();
    let y = linie_lage(y, ppp);
    p.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(linienbreite(ppp), farbe));
}

/// Senkrechte 1-px-Linie.
pub fn linie_v(p: &Painter, x: f32, y0: f32, y1: f32, farbe: Color32) {
    let ppp = p.pixels_per_point();
    let x = linie_lage(x, ppp);
    p.line_segment([pos2(x, y0), pos2(x, y1)], Stroke::new(linienbreite(ppp), farbe));
}

/// Text in einer Zeile, bei Überlänge mit „…“ gekürzt. Gibt die Breite zurück.
pub fn text_gekuerzt(p: &Painter, rect: Rect, align: Align2, s: &str, font: FontId, farbe: Color32) -> f32 {
    let mut job = egui::text::LayoutJob::simple_singleline(s.to_string(), font, farbe);
    job.wrap = egui::text::TextWrapping {
        max_width: rect.width().max(1.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = p.layout_job(job);
    let groesse = galley.size();
    let pos = align.anchor_size(align_pos(rect, align), groesse).min;
    let b = groesse.x;
    p.galley(pos, galley, farbe);
    b
}

fn align_pos(rect: Rect, align: Align2) -> Pos2 {
    let x = match align.x() {
        egui::Align::Min => rect.left(),
        egui::Align::Center => rect.center().x,
        egui::Align::Max => rect.right(),
    };
    let y = match align.y() {
        egui::Align::Min => rect.top(),
        egui::Align::Center => rect.center().y,
        egui::Align::Max => rect.bottom(),
    };
    pos2(x, y)
}

/// Breite eines Textes.
pub fn textbreite(ui: &Ui, s: &str, font: FontId) -> f32 {
    ui.fonts_mut(|f| f.layout_no_wrap(s.to_string(), font, Color32::PLACEHOLDER).size().x)
}


// ---------------------------------------------------------------------------
// Mausrad: Werte ändern, ohne dass der Mixer dabei scrollt
// ---------------------------------------------------------------------------

/// Mausrad über `resp` lesen (in „Rasten“, + = nach oben) und für Scrollbereiche verbrauchen.
pub fn mausrad(ui: &Ui, resp: &Response) -> f32 {
    if !resp.hovered() {
        return 0.0;
    }
    let rasten: f32 = ui.input(|i| {
        i.events
            .iter()
            .map(|e| match e {
                egui::Event::MouseWheel { unit, delta, .. } => match unit {
                    egui::MouseWheelUnit::Line => delta.y,
                    egui::MouseWheelUnit::Page => delta.y * 10.0,
                    // Touchpad/Punkte: 1 Raste ≈ 50 Punkte
                    egui::MouseWheelUnit::Point => delta.y / 50.0,
                },
                _ => 0.0,
            })
            .sum()
    });
    // geglättetes Delta verbrauchen, sonst scrollt der Bereich darunter mit
    if ui.input(|i| i.smooth_scroll_delta) != Vec2::ZERO {
        ui.ctx().input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
    }
    rasten
}

fn fein(ui: &Ui) -> bool {
    ui.input(|i| i.modifiers.shift)
}

/// Doppelklick oder Strg-Klick: auf Standardwert zurück.
fn zuruecksetzen_gewuenscht(ui: &Ui, resp: &Response) -> bool {
    resp.double_clicked() || (resp.clicked() && ui.input(|i| i.modifiers.command))
}

// ---------------------------------------------------------------------------
// Drehregler (DAW.knob)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct ReglerStil {
    /// Kantenlänge (F: 18 Spurkopf, 28 Mixer, 42 Makro)
    pub groesse: f32,
    /// Strichstärke der Bögen
    pub breite: f32,
    pub wert_farbe: Color32,
    pub kappe: bool,
    pub zweipolig: bool,
    /// Bogen gedimmt (z. B. Send aus)
    pub gedimmt: bool,
}

impl ReglerStil {
    /// Pan-Regler im Spurkopf (18 px, ohne Kappe)
    pub fn spurkopf() -> Self {
        ReglerStil { groesse: 18.0, breite: 2.2, wert_farbe: theme::knob_value(), kappe: false, zweipolig: true, gedimmt: false }
    }
    /// Sends und Pan im Mixer (28 px mit Kappe)
    pub fn mixer(zweipolig: bool) -> Self {
        ReglerStil { groesse: 28.0, breite: 2.5, wert_farbe: theme::knob_value(), kappe: true, zweipolig, gedimmt: false }
    }
    /// Makroregler (42 px, Farbe des Makros)
    pub fn makro(farbe: Color32) -> Self {
        ReglerStil { groesse: 42.0, breite: 3.5, wert_farbe: farbe, kappe: true, zweipolig: false, gedimmt: false }
    }
}

fn polar(c: Pos2, r: f32, grad: f32) -> Pos2 {
    let a = (grad - 90.0).to_radians();
    pos2(c.x + r * a.cos(), c.y + r * a.sin())
}

/// Adaptive Bogen-Unterteilung mit maximaler Sehnenabweichung <= 0,12 physische Pixel:
/// optisch nicht von feinerer Teilung zu unterscheiden, spart aber 3–5× Vertices bei kleinen Reglern.
fn bogen_schritte(radius: f32, ppp: f32, spanne_grad: f32) -> usize {
    let max_schritt = (8.0 * 0.12 / (radius * ppp.max(1.0)).max(1.0)).sqrt().to_degrees().clamp(3.0, 14.0);
    ((spanne_grad / max_schritt).ceil() as usize).max(2)
}

/// Bogen mit runden Enden (wie `stroke-linecap: round`).
pub fn bogen(p: &Painter, c: Pos2, radius: f32, von: f32, bis: f32, breite: f32, farbe: Color32) {
    let (a0, a1) = if von <= bis { (von, bis) } else { (bis, von) };
    let n = bogen_schritte(radius, p.pixels_per_point(), a1 - a0);
    let mut punkte = Vec::with_capacity(n + 1);
    for i in 0..=n {
        punkte.push(polar(c, radius, a0 + (a1 - a0) * i as f32 / n as f32));
    }
    p.add(egui::Shape::line(punkte, Stroke::new(breite, farbe)));
    p.circle_filled(polar(c, radius, a0), breite * 0.5, farbe);
    p.circle_filled(polar(c, radius, a1), breite * 0.5, farbe);
}

/// Dünner Bogen ohne runde Endkappen (z. B. 1-px-Chamfer-Lichtkante auf Encoder-Kappen).
fn bogen_offen(p: &Painter, c: Pos2, radius: f32, von: f32, bis: f32, breite: f32, farbe: Color32) {
    let (a0, a1) = if von <= bis { (von, bis) } else { (bis, von) };
    let n = bogen_schritte(radius, p.pixels_per_point(), a1 - a0);
    let mut punkte = Vec::with_capacity(n + 1);
    for i in 0..=n {
        punkte.push(polar(c, radius, a0 + (a1 - a0) * i as f32 / n as f32));
    }
    p.add(egui::Shape::line(punkte, Stroke::new(breite, farbe)));
}

/// Kappenton für digitale A-Encoder (Typ 1 „Zylinder // Gefräst“).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KappenTon {
    /// Dunkles mattes eloxiertes Aluminium (Standard)
    #[default]
    Neutral,
    /// Signal-Orange Kappe mit weißem Zeiger (z. B. Limiter-Gain)
    Akzent,
    /// Helles gebürstetes Aluminium mit dunklem Zeiger
    Hell,
}

/// Drehregler zeichnen, `v` 0…1, `mitte` = Mittelpunkt.
pub fn regler_zeichnen(p: &Painter, mitte: Pos2, v: f32, stil: &ReglerStil) {
    regler_zeichnen_zustand(p, mitte, v, stil, false);
}

/// Drehregler mit optionaler Hervorhebung (Maus darüber oder Ziehen).
pub fn regler_zeichnen_zustand(p: &Painter, mitte: Pos2, v: f32, stil: &ReglerStil, aktiv: bool) {
    encoder_zeichnen(p, mitte, v, stil, KappenTon::Neutral, aktiv);
}

/// Digitaler OSYNTH A-Encoder (Typ 1 „Zylinder // Gefräst“):
/// * Komplett matte flach-zylindrische Kappe (null Kugel-Glanz),
/// * scharfe 1-px-Oberkante (Chamfer), kurzer physikalischer Sockel-Schatten,
/// * eingelassener Zeiger-Balken, 11-Strich-Skala + Wertbogen (bipolar ab 12 Uhr).
pub fn encoder_zeichnen(p: &Painter, mitte: Pos2, v: f32, stil: &ReglerStil, ton: KappenTon, aktiv: bool) {
    let ppp = p.pixels_per_point();
    let s = stil.groesse;
    let v = v.clamp(0.0, 1.0);
    let av = regler_winkel(v);
    let von = if stil.zweipolig { 0.0 } else { -135.0 };
    let wert_col = if stil.gedimmt {
        theme::t_3()
    } else if aktiv {
        theme::schattieren(stil.wert_farbe, 0.10)
    } else {
        stil.wert_farbe
    };

    if !stil.kappe {
        // Kompakter 18-px Spurkopf-Regler: klare Bogen-Skala + matte Kernkappe + Zeiger
        let w = stil.breite;
        let radius = (s * 0.5 - w - 0.8).max(4.0);
        bogen(p, mitte, radius, -135.0, 135.0, w, if aktiv { theme::ctl_hi() } else { theme::knob_track() });
        if (av - von).abs() >= 0.5 {
            bogen(p, mitte, radius, von, av, w, wert_col);
        }
        p.circle_filled(mitte, radius * 0.56, if aktiv { theme::knob_cap_hover() } else { theme::knob_cap() });
        let a = polar(mitte, radius * 0.14, av);
        let b = polar(mitte, radius * 0.64, av);
        let zw = (w * 0.62).max(1.4);
        let zeiger = if stil.gedimmt { theme::t_3() } else if aktiv { theme::WEISS } else { theme::knob_pointer() };
        p.line_segment([a, b], Stroke::new(zw, zeiger));
        return;
    }

    // Typ 1 „Zylinder // Gefräst“: alle Radien sauber innerhalb `s * 0.5`
    let r = (s * 0.315).max(6.5);
    let r_arc = r + (s * 0.072).clamp(2.2, 4.2);
    let r_tick0 = (r_arc + (s * 0.032).clamp(1.2, 2.2)).min(s * 0.455);
    let r_tick1 = (r_tick0 + (s * 0.044).clamp(1.5, 2.8)).min(s * 0.495);

    // 1. 11 präzise geätzte Skalenstriche (bipolar ab 12 Uhr beleuchtet)
    for i in 0..11 {
        let t = i as f32 / 10.0;
        let deg = -135.0 + t * 270.0;
        let ist_haupt = i == 0 || i == 10 || (stil.zweipolig && i == 5);
        let ist_an = !stil.gedimmt
            && if stil.zweipolig {
                if v >= 0.5 {
                    t >= 0.5 - 0.001 && t <= v + 0.03
                } else {
                    t <= 0.5 + 0.001 && t >= v - 0.03
                }
            } else {
                t <= v + 0.03
            };
        let r_ende = if ist_haupt { (r_tick1 + 0.7).min(s * 0.5) } else { r_tick1 };
        let col = if ist_an {
            wert_col
        } else if ist_haupt {
            theme::t_3()
        } else {
            theme::hair()
        };
        let lw = if ist_haupt { 1.3 } else { theme::linie(ppp) };
        p.line_segment([polar(mitte, r_tick0, deg), polar(mitte, r_ende, deg)], Stroke::new(lw, col));
    }

    // 2. Hintergrund- und Wertbogen
    let arc_w = (stil.breite * 0.78).clamp(1.6, 2.6);
    bogen(p, mitte, r_arc, -135.0, 135.0, arc_w * 0.85, if aktiv { theme::ctl_hi() } else { theme::knob_track() });
    if (av - von).abs() >= 0.5 {
        bogen(p, mitte, r_arc, von, av, arc_w, wert_col);
    }

    // 3. Kurzer physikalischer Sockel-Schatten (Zylinderhöhe, null weicher Nebel)
    let schatten_dy = (s * 0.042).clamp(1.2, 2.4);
    let sockel_dy = (s * 0.022).clamp(0.7, 1.3);
    p.circle_filled(mitte + vec2(0.0, schatten_dy), r + 0.3, theme::SCHLEIER);
    p.circle_filled(mitte + vec2(0.0, sockel_dy), r, theme::oled());

    // 4. Matte zylindrische Kappe + scharfe 1-px-Oberkante (Chamfer, null Kugel-Glanz)
    let (body_fill, top_fill, ptr_fill) = match ton {
        KappenTon::Neutral => {
            let body = if aktiv { theme::knob_cap_hover() } else { theme::knob_cap() };
            let top = theme::schattieren(body, 0.06);
            let ptr = if stil.gedimmt { theme::t_3() } else { wert_col };
            (body, top, ptr)
        }
        KappenTon::Akzent => {
            let body = if stil.gedimmt { theme::ctl_aus() } else { wert_col };
            let top = theme::schattieren(body, 0.05);
            let ptr = if stil.gedimmt { theme::t_aus() } else { theme::WEISS };
            (body, top, ptr)
        }
        KappenTon::Hell => {
            let body = if aktiv { theme::ctl_hover() } else { theme::ctl() };
            let top = theme::schattieren(body, 0.06);
            let ptr = if stil.gedimmt { theme::t_3() } else { theme::t_hi() };
            (body, top, ptr)
        }
    };
    p.circle_filled(mitte, r, body_fill);
    p.circle_stroke(mitte, r, theme::strich(ppp, theme::oled_bezel()));
    let r_top = (r - 1.3).max(2.0);
    p.circle_filled(mitte, r_top, top_fill);
    // Scharfe 1-px-Chamfer-Lichtkante nur oben am Zylinder (kein kugeliger Verlauf)
    bogen_offen(p, mitte, r_top, -62.0, 62.0, theme::linie(ppp), theme::spec_hi());

    // 5. Eingelassener Zeiger-Balken
    let zw = (s * 0.048).clamp(1.8, 2.8);
    let a = polar(mitte, r * 0.24, av);
    let b = polar(mitte, r * 0.84, av);
    p.line_segment([a, b], Stroke::new(zw, ptr_fill));
    p.circle_filled(a, zw * 0.45, ptr_fill);
    p.circle_filled(b, zw * 0.45, ptr_fill);
}

/// Drehregler mit wählbarem Kappenton (Typ 1 A-Encoder) bedienen.
#[allow(clippy::too_many_arguments)]
pub fn encoder(ui: &mut Ui, flaeche: Rect, mitte: Pos2, id: Id, wert: &mut f64, standard: f64, stil: &ReglerStil, ton: KappenTon) -> Response {
    let mut resp = ui.interact(flaeche, id, Sense::click_and_drag());
    let alt = *wert;
    if resp.dragged() {
        let dy = resp.drag_delta().y as f64;
        let teiler = if fein(ui) { 2000.0 } else { 200.0 };
        *wert -= dy / teiler;
    }
    let rad = mausrad(ui, &resp) as f64;
    if rad != 0.0 {
        *wert += rad * if fein(ui) { 0.005 } else { 0.02 };
    }
    if zuruecksetzen_gewuenscht(ui, &resp) {
        *wert = standard;
    }
    *wert = wert.clamp(0.0, 1.0);
    if *wert != alt {
        resp.mark_changed();
    }
    encoder_zeichnen(ui.painter(), mitte, *wert as f32, stil, ton, resp.hovered() || resp.dragged());
    resp
}

/// Drehregler bedienen: senkrecht ziehen (Umschalt = fein), Mausrad, Doppelklick oder
/// Strg-Klick auf `standard`. `wert` 0…1. `flaeche` ist die Klickfläche, gezeichnet wird um `mitte`.
pub fn regler(ui: &mut Ui, flaeche: Rect, mitte: Pos2, id: Id, wert: &mut f64, standard: f64, stil: &ReglerStil) -> Response {
    encoder(ui, flaeche, mitte, id, wert, standard, stil, KappenTon::Neutral)
}

// ---------------------------------------------------------------------------
// Pegelanzeigen
// ---------------------------------------------------------------------------

/// Achsenparalleles Rechteck in ein gemeinsames `Mesh` einfügen (pixelidentisch zu `rect_filled(..., 0.0, c)`).
#[inline]
fn mesh_rechteck(mesh: &mut egui::Mesh, r: Rect, farbe: Color32) {
    let i = mesh.vertices.len() as u32;
    mesh.colored_vertex(r.left_top(), farbe);
    mesh.colored_vertex(r.right_top(), farbe);
    mesh.colored_vertex(r.right_bottom(), farbe);
    mesh.colored_vertex(r.left_bottom(), farbe);
    mesh.add_triangle(i, i + 1, i + 2);
    mesh.add_triangle(i, i + 2, i + 3);
}

fn pegel_senkrecht_in_mesh(mesh: &mut egui::Mesh, ppp: f32, rect: Rect, anteil: f32, halt: f32) {
    let rect = crate::malen::px_rect(rect, ppp);
    mesh_rechteck(mesh, rect, theme::oled());
    let h = rect.height();
    let a = anteil.clamp(0.0, 1.0);
    let stufen = [(0.0, 0.74, theme::green()), (0.74, 0.90, theme::yellow()), (0.90, 1.0, theme::red())];
    for (von, bis, farbe) in stufen {
        if a > von {
            let oben = rect.bottom() - h * a.min(bis);
            let unten = rect.bottom() - h * von;
            mesh_rechteck(mesh, crate::malen::px_rect(Rect::from_x_y_ranges(rect.x_range(), oben..=unten), ppp), farbe);
        }
    }
    if halt > 0.0 {
        let y = rect.bottom() - h * halt.min(1.0);
        let lb = theme::linie(ppp);
        let y = (y * ppp).round() / ppp;
        mesh_rechteck(mesh, Rect::from_x_y_ranges(rect.x_range(), y..=(y + lb).min(rect.bottom())), PEGEL_SPITZE);
    }
}

/// Senkrechte Pegelanzeige mit harten Farbgrenzen (grün/gelb/rot) und Spitzenmarke.
pub fn pegel_senkrecht(p: &Painter, rect: Rect, anteil: f32, halt: f32) {
    let mut mesh = egui::Mesh::default();
    mesh.reserve_vertices(20);
    mesh.reserve_triangles(10);
    pegel_senkrecht_in_mesh(&mut mesh, p.pixels_per_point(), rect, anteil, halt);
    p.add(egui::Shape::mesh(mesh));
}

/// Waagerechte Pegelanzeige (Spurkopf, `.hf .met`).
pub fn pegel_waagerecht(p: &Painter, rect: Rect, anteil: f32) {
    let mut mesh = egui::Mesh::default();
    mesh.reserve_vertices(16);
    mesh.reserve_triangles(8);
    mesh_rechteck(&mut mesh, rect, theme::oled());
    let w = rect.width();
    let a = anteil.clamp(0.0, 1.0);
    let stufen = [(0.0, 0.74, theme::green()), (0.74, 0.90, theme::yellow()), (0.90, 1.0, theme::red())];
    for (von, bis, farbe) in stufen {
        if a > von {
            let links = rect.left() + w * von;
            let rechts = rect.left() + w * a.min(bis);
            mesh_rechteck(&mut mesh, Rect::from_x_y_ranges(links..=rechts, rect.y_range()), farbe);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Zwei Pegel nebeneinander (je `breite`, Abstand `abstand`), wie `.meter` in F – in einem Mesh gebündelt.
pub fn pegel_stereo(p: &Painter, rect: Rect, werte: &PegelWerte, breite: f32, abstand: f32) {
    let ppp = p.pixels_per_point();
    let mut mesh = egui::Mesh::default();
    mesh.reserve_vertices(40);
    mesh.reserve_triangles(20);
    for i in 0..2 {
        let x = rect.left() + i as f32 * (breite + abstand);
        let r = Rect::from_x_y_ranges(x..=x + breite, rect.y_range());
        // rechter Kanal minimal tiefer wie in F (96 %) ergibt sich aus den Daten selbst
        pegel_senkrecht_in_mesh(&mut mesh, ppp, r, werte.anteil[i], werte.halt[i]);
    }
    p.add(egui::Shape::mesh(mesh));
}

// ---------------------------------------------------------------------------
// Fader
// ---------------------------------------------------------------------------

/// Kappenmaße: Mixer 26 × 38, Geräte-Kette 24 × 12.
#[derive(Clone, Copy, Debug)]
pub struct FaderStil {
    pub kappe: Vec2,
    /// Höhe des Strichs in der Kappe
    pub strich: f32,
    /// Abstand des Strichs zum Kappenrand links/rechts
    pub strich_rand: f32,
}

impl FaderStil {
    pub fn mixer() -> Self {
        FaderStil { kappe: vec2(26.0, 32.0), strich: 2.0, strich_rand: 4.0 }
    }
    pub fn kette() -> Self {
        FaderStil { kappe: vec2(24.0, 12.0), strich: 2.0, strich_rand: 4.0 }
    }
}

/// Fader-Bedienung auf einer senkrechten Bahn `bahn` (Höhe = Weg). Ziehen relativ (keine
/// Sprünge), Umschalt = fein, Mausrad, Doppelklick/Strg-Klick = 0 dB.
pub fn fader_bedienen(ui: &Ui, resp: &mut Response, weglaenge: f32, db: &mut f64) {
    let alt = *db;
    let mut w = db_zu_weg(*db);
    let mut bewegt = false;
    if resp.dragged() {
        let dy = resp.drag_delta().y;
        if dy != 0.0 {
            let teiler = if fein(ui) { 10.0 } else { 1.0 };
            // mit genauem Zwischenwert ziehen, sonst bleibt Feinziehen an der Rundung hängen
            let id = resp.id.with("roh");
            let mut roh: f32 = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(w);
            if resp.drag_started() {
                roh = w;
            }
            roh = (roh - dy / weglaenge.max(1.0) / teiler).clamp(0.0, 1.0);
            ui.ctx().data_mut(|d| d.insert_temp(id, roh));
            w = roh;
            bewegt = true;
        }
    }
    let rad = mausrad(ui, resp);
    if rad != 0.0 {
        // eine Raste = 0,5 dB (fein 0,1 dB), unterhalb −40 dB in größeren Schritten über den Weg
        let schritt = if fein(ui) { 0.1 } else { 0.5 };
        let ziel = if *db <= FADER_BODEN_DB { FADER_BODEN_DB + 0.1 } else { *db + rad as f64 * schritt };
        *db = db_runden(ziel.min(FADER_MAX_DB));
    }
    if bewegt {
        *db = db_runden(weg_zu_db(w));
    }
    if zuruecksetzen_gewuenscht(ui, resp) {
        *db = 0.0;
    }
    if *db != alt {
        resp.mark_changed();
    }
}

/// Fader-Kappe zeichnen; `y` = Mitte der Kappe.
pub fn fader_kappe(p: &Painter, x: f32, y: f32, stil: &FaderStil, strichfarbe: Color32) {
    fader_kappe_zustand(p, x, y, stil, strichfarbe, false, false);
}

/// Fader-Kappe mit Hover- und Zieh-Zustand, aufs Pixelraster gelegt.
pub fn fader_kappe_zustand(p: &Painter, x: f32, y: f32, stil: &FaderStil, strichfarbe: Color32, hover: bool, gedrueckt: bool) {
    let ppp = p.pixels_per_point();
    let lb = theme::linie(ppp);
    let k = crate::malen::px_rect(Rect::from_center_size(pos2(x, y), stil.kappe), ppp);
    // Kurzer physikalischer Sockel-Schatten
    p.rect_filled(k.translate(vec2(0.0, 1.5)), theme::ecke_s(), theme::SCHLEIER);
    // Flache gefräste Präzisions-Faderkappe
    let flaeche = if gedrueckt { theme::fader_cap_druck() } else if hover { theme::fader_cap_hover() } else { theme::fader_cap() };
    p.rect_filled(k, theme::ecke_s(), flaeche);
    crate::malen::hlinie(p, k.left() + 1.0, k.right() - 1.0, k.top() + lb, theme::spec_hi());
    crate::malen::rahmen(p, k, theme::RADIUS_S, theme::key_edge());
    let ym = (k.center().y * ppp).round() / ppp;
    // Feine Griffrillen oben/unten bei großen Faderkappen
    if k.height() >= 18.0 {
        crate::malen::hlinie(p, k.left() + stil.strich_rand + 1.0, k.right() - stil.strich_rand - 1.0, ym - 4.5, theme::hair());
        crate::malen::hlinie(p, k.left() + stil.strich_rand + 1.0, k.right() - stil.strich_rand - 1.0, ym + 4.5, theme::hair());
    }
    // Präzise waagrechte Index-Linie
    let s = Rect::from_x_y_ranges(
        (k.left() + stil.strich_rand)..=(k.right() - stil.strich_rand),
        (ym - stil.strich / 2.0)..=(ym + stil.strich / 2.0),
    );
    p.rect_filled(s, 0.0, strichfarbe);
}

/// Fader-Zone eines Kanalzugs (`.fz` in F): Skala | Bahn mit Kappe | Pegel L/R.
/// `zone` ist die ganze Zone; Abstände und Breiten wie in F (18 | 17 | 3 | 17 | 5+2+5).
/// Die Bahn lässt oben und unten je eine halbe Kappe frei, damit die Kappe bei +6 dB nie
/// in die dB-Zeile darüber und bei −∞ nie in die M/S-Knöpfe darunter ragt.
pub fn fader_zone(ui: &mut Ui, zone: Rect, id: Id, db: &mut f64, ausgewaehlt: bool, pegel: &PegelWerte) -> Response {
    let stil = FaderStil::mixer();
    let halb = (stil.kappe.y / 2.0).min((zone.height() - 24.0).max(0.0) / 2.0);
    let innen = Rect::from_x_y_ranges(zone.x_range(), (zone.top() + halb)..=(zone.bottom() - halb));
    let gesamt = 18.0 + 17.0 + 3.0 + 17.0 + 12.0;
    let x0 = (zone.center().x - gesamt / 2.0).round();
    let skala = Rect::from_x_y_ranges(x0..=x0 + 18.0, innen.y_range());
    let bahn = Rect::from_x_y_ranges((x0 + 35.0)..=(x0 + 38.0), innen.y_range());
    let pegel_r = Rect::from_x_y_ranges((x0 + 55.0)..=(x0 + 67.0), (zone.top() + theme::abstand::XXS)..=(zone.bottom() - theme::abstand::XS));
    let h = innen.height().max(1.0);

    // Bedienfläche bleibt streng in `zone` (stiehlt der dB-/Spitzenzeile keine Klicks)
    let flaeche = Rect::from_center_size(bahn.center(), vec2(30.0, zone.height())).intersect(zone);
    let mut resp = ui.interact(flaeche, id, Sense::click_and_drag());
    fader_bedienen(ui, &mut resp, h, db);

    let p = ui.painter();
    let schrift = theme::schrift(theme::FS_MIKRO);
    const SKALA_TEXTE: [(f64, &str); 6] = [(6.0, "+6"), (0.0, "0"), (-6.0, "−6"), (-12.0, "−12"), (-24.0, "−24"), (-40.0, "−40")];
    for (m, t) in SKALA_TEXTE {
        let y = innen.bottom() - h * db_zu_weg(m);
        p.text(pos2(skala.right(), y), Align2::RIGHT_CENTER, t, schrift.clone(), theme::t_3());
    }
    p.rect_filled(crate::malen::px_rect(bahn, p.pixels_per_point()), theme::ecke_s(), theme::well());
    pegel_stereo(p, pegel_r, pegel, 5.0, 2.0);
    let y = innen.bottom() - h * db_zu_weg(*db);
    let strich = if ausgewaehlt { theme::amber() } else { theme::knob_pointer() };
    fader_kappe_zustand(p, bahn.center().x, y, &stil, strich, resp.hovered(), resp.dragged() || resp.is_pointer_button_down_on());
    resp
}

/// Waagerechter Mini-Fader im Spurkopf (`.hf`, 12 px hoch) mit Pegel darunter.
pub fn fader_waagerecht(ui: &mut Ui, rect: Rect, id: Id, db: &mut f64, pegel: f32) -> Response {
    let flaeche = rect.expand2(vec2(6.0, 4.0));
    let mut resp = ui.interact(flaeche, id, Sense::click_and_drag());
    // Ziehen waagerecht: in senkrechtes Delta umdeuten (nach rechts = lauter)
    let alt = *db;
    if resp.dragged() {
        let dx = resp.drag_delta().x;
        if dx != 0.0 {
            let teiler = if fein(ui) { 10.0 } else { 1.0 };
            let rid = id.with("roh");
            let mut roh: f32 = ui.ctx().data(|d| d.get_temp(rid)).unwrap_or(db_zu_weg(*db));
            if resp.drag_started() {
                roh = db_zu_weg(*db);
            }
            roh = (roh + dx / rect.width().max(1.0) / teiler).clamp(0.0, 1.0);
            ui.ctx().data_mut(|d| d.insert_temp(rid, roh));
            *db = db_runden(weg_zu_db(roh));
        }
    }
    let rad = mausrad(ui, &resp);
    if rad != 0.0 {
        let schritt = if fein(ui) { 0.1 } else { 0.5 };
        let ziel = if *db <= FADER_BODEN_DB { FADER_BODEN_DB + 0.1 } else { *db + rad as f64 * schritt };
        *db = db_runden(ziel.min(FADER_MAX_DB));
    }
    if zuruecksetzen_gewuenscht(ui, &resp) {
        *db = 0.0;
    }
    if *db != alt {
        resp.mark_changed();
    }

    let p = ui.painter();
    let ppp = p.pixels_per_point();
    let w = rect.width();
    let x = |weg: f32| rect.left() + w * weg;
    let spur = crate::malen::px_rect(Rect::from_x_y_ranges(rect.x_range(), (rect.top() + 3.0)..=(rect.top() + 6.0)), ppp);
    p.rect_filled(spur, theme::ecke_s(), theme::ctl());
    let pos = db_zu_weg(*db);
    if pos > 0.0 {
        p.rect_filled(crate::malen::px_rect(Rect::from_x_y_ranges(rect.left()..=x(pos), spur.y_range()), ppp), theme::ecke_s(), theme::t_2());
    }
    let null = x(db_zu_weg(0.0));
    let nx = (null * ppp).round() / ppp;
    p.rect_filled(Rect::from_x_y_ranges(nx..=nx + linienbreite(ppp), rect.top()..=(rect.top() + 9.0)), 0.0, theme::ctl_hi());
    let knopf_f = if resp.dragged() || resp.is_pointer_button_down_on() { theme::t_hi() } else if resp.hovered() { theme::t_hi() } else { theme::t() };
    let r = if resp.hovered() || resp.dragged() { 6.0 } else { 5.5 };
    p.circle_filled(pos2(x(pos), rect.top() + 4.5), r, knopf_f);
    pegel_waagerecht(p, crate::malen::px_rect(Rect::from_x_y_ranges(rect.x_range(), (rect.top() + 10.0)..=(rect.top() + 12.0)), ppp), pegel);
    resp
}

/// Einheitlicher Kippschalter (Pille, Standardmaß 30 × 16): an = Signal-Orange mit hellem Knopf
/// rechts, aus = grau mit hellem Knopf links; Maus darüber und gedrückt über das Zustandsmodell.
pub fn kippschalter(ui: &mut Ui, rect: Rect, id: Id, an: bool, aus: bool) -> Response {
    let resp = ui.interact(rect.expand(theme::abstand::XS), id, if aus { Sense::hover() } else { Sense::click() });
    let z = theme::Zustand::von(&resp).an(an).aus(aus);
    kippschalter_zeichnen(ui.painter(), rect, z);
    resp
}

/// Zeichnet einen [`kippschalter`] in `rect` für den Zustand `z` (auch wenn die Klickfläche
/// größer ist, z. B. inklusive Beschriftung).
pub fn kippschalter_zeichnen(p: &Painter, rect: Rect, z: theme::Zustand) {
    let ppp = p.pixels_per_point();
    let r = crate::malen::px_rect(rect, ppp);
    let h = r.height();
    let radius = (h / 2.0).round() as u8;
    let (bg, knopf) = if z.aus {
        (theme::ctl_aus(), theme::t_aus())
    } else if z.an {
        (theme::farbe_im_zustand(theme::akzent(), z), theme::akzent_text())
    } else {
        let (bg, _) = theme::knopf_farben(theme::Knopf::Normal, z);
        (bg.unwrap_or(theme::ctl()), if z.hover || z.gedrueckt { theme::t_hi() } else { theme::t_2() })
    };
    p.rect_filled(r, CornerRadius::same(radius), bg);
    let kr = (h / 2.0 - theme::abstand::XXS).max(2.0);
    let kx = if z.an { r.max.x - theme::abstand::XXS - kr } else { r.min.x + theme::abstand::XXS + kr };
    p.circle_filled(pos2(kx, r.center().y), kr, knopf);
}

// ---------------------------------------------------------------------------
// Knöpfe
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schalter {
    Stumm,
    Solo,
    Aufnahme,
    /// „I“: Eingang mithören (nur Audiospuren)
    Mithoeren,
    /// „H“: Spur im Arrangement verstecken (Logic Hide-Modus, OSY-225)
    Verstecken,
}

/// M/S/R/I/H-Knopf (`.bt` im Spurkopf, `.msr` im Mixer). Gibt `clicked` zurück.
/// Zustände nach `theme::knopf_farben`; an trägt der Knopf seine Farbe (M Signal-Orange, S Gelb,
/// R Rot, I Blau, H Grün), die Maus hellt sie auf, die gedrückte Taste dunkelt sie ab.
pub fn schalter(ui: &mut Ui, rect: Rect, id: Id, art: Schalter, an: bool) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    let z = theme::Zustand::von(&resp);
    let (text, an_farben) = match art {
        Schalter::Stumm => ("M", (theme::amber(), theme::amber_text())),
        Schalter::Solo => ("S", (theme::yellow(), theme::yellow_text())),
        Schalter::Aufnahme => ("R", (theme::red(), theme::WEISS)),
        Schalter::Mithoeren => ("I", (mithoeren_an(), theme::WEISS)),
        Schalter::Verstecken => ("H", (theme::green(), theme::WEISS)),
    };
    let (bg, fg) = if an {
        (theme::farbe_im_zustand(an_farben.0, z), an_farben.1)
    } else {
        let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
        // ruhend: Buchstabe zurückgenommen, „R“ immer rot
        let fg = if art == Schalter::Aufnahme { theme::red() } else if z.hover || z.gedrueckt { fg } else { theme::t_2() };
        (bg.unwrap_or(theme::ctl()), fg)
    };
    let p = ui.painter();
    p.rect_filled(rect, theme::ecke_m(), bg);
    p.text(rect.center(), Align2::CENTER_CENTER, text, theme::schrift_semibold(theme::FS_KLEIN), fg);
    resp
}

/// Auswahlfeld wie „Music Bus“ (`.out`): Fläche CTL, Text mittig. Öffnet nichts selbst –
/// der Aufrufer hängt ein Menü an (`egui::Popup::menu(&resp)`).
pub fn auswahlfeld(ui: &mut Ui, rect: Rect, id: Id, text: &str) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let (bg, kfg) = theme::knopf_farben(theme::Knopf::Normal, theme::Zustand::von(&resp).an(offen));
    let p = ui.painter();
    p.rect_filled(rect, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
    let fg = if offen {
        kfg
    } else if resp.hovered() {
        theme::t()
    } else {
        theme::t_2()
    };
    text_gekuerzt(p, rect.shrink2(vec2(theme::abstand::XS, 0.0)), Align2::CENTER_CENTER, text, theme::schrift(theme::FS_NEBEN), fg);
    resp
}

// ---------------------------------------------------------------------------
// Knopfgruppen (.grp)
// ---------------------------------------------------------------------------

/// Ein Teil einer Knopfgruppe.
#[derive(Clone, Copy, Debug)]
pub struct GrpTeil<'a> {
    pub text: &'a str,
    pub icon: Option<Icon>,
    pub an: bool,
}

impl<'a> GrpTeil<'a> {
    pub fn text(text: &'a str, an: bool) -> Self {
        GrpTeil { text, icon: None, an }
    }
    pub fn icon(icon: Icon, text: &'a str) -> Self {
        GrpTeil { text, icon: Some(icon), an: false }
    }
}

/// Knopfgruppe im Fluss des `ui` (Höhe 32 bzw. 26 klein). Gibt den geklickten Teil zurück.
pub fn gruppe(ui: &mut Ui, id: Id, teile: &[GrpTeil], klein: bool) -> (Option<usize>, Response) {
    let (h, pad, minb, font, icon_g) = if klein {
        (theme::H_M, theme::abstand::M, 30.0, theme::schrift_medium(theme::FS_TEXT), theme::ICON_M)
    } else {
        (theme::H_L, theme::abstand::L, 36.0, theme::schrift_medium(theme::FS_BASIS), theme::ICON_L)
    };
    let breiten: Vec<f32> = teile
        .iter()
        .map(|t| {
            let tb = if t.text.is_empty() { 0.0 } else { textbreite(ui, t.text, font.clone()) };
            let ib = if t.icon.is_some() { icon_g } else { 0.0 };
            let gap = if t.icon.is_some() && !t.text.is_empty() { theme::abstand::S } else { 0.0 };
            (tb + ib + gap + 2.0 * pad).max(minb).round()
        })
        .collect();
    let gesamt: f32 = breiten.iter().sum();
    let (rect, resp) = ui.allocate_exact_size(vec2(gesamt, h), Sense::hover());
    let p = ui.painter().clone();
    let ppp = p.pixels_per_point();
    let rect = crate::malen::px_rect(rect, ppp);
    p.rect_filled(rect, theme::ecke_m(), theme::ctl());
    let mut x = rect.left();
    let mut geklickt = None;
    for (i, (t, b)) in teile.iter().zip(&breiten).enumerate() {
        let tr = crate::malen::px_rect(Rect::from_x_y_ranges(x..=x + b, rect.y_range()), ppp);
        let tresp = ui.interact(tr, id.with(i), Sense::click());
        if tresp.clicked() {
            geklickt = Some(i);
        }
        let (bg, farbe) = theme::knopf_farben(theme::Knopf::Normal, theme::Zustand::von(&tresp).an(t.an));
        if let Some(bg) = bg.filter(|&bg| bg != theme::ctl()) {
            let cr = CornerRadius {
                nw: if i == 0 { theme::CTL_RADIUS as u8 } else { 0 },
                sw: if i == 0 { theme::CTL_RADIUS as u8 } else { 0 },
                ne: if i + 1 == teile.len() { theme::CTL_RADIUS as u8 } else { 0 },
                se: if i + 1 == teile.len() { theme::CTL_RADIUS as u8 } else { 0 },
            };
            p.rect_filled(tr, cr, bg);
        }
        if i > 0 {
            crate::malen::vstrich(&p, tr.left(), rect.top(), rect.bottom(), theme::div());
        }
        let tb = if t.text.is_empty() { 0.0 } else { textbreite(ui, t.text, font.clone()) };
        let ib = if t.icon.is_some() { icon_g } else { 0.0 };
        let gap = if t.icon.is_some() && !t.text.is_empty() { theme::abstand::S } else { 0.0 };
        let mut cx = tr.center().x - (tb + ib + gap) / 2.0;
        if let Some(ic) = t.icon {
            icon(&p, Rect::from_min_size(pos2(cx, tr.center().y - icon_g / 2.0), Vec2::splat(icon_g)), ic, farbe);
            cx += ib + gap;
        }
        if !t.text.is_empty() {
            p.text(pos2(cx, tr.center().y), Align2::LEFT_CENTER, t.text, font.clone(), farbe);
        }
        x += b;
    }
    (geklickt, resp)
}

// ---------------------------------------------------------------------------
// Icons (icons.js, 24er Raster)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Plus,
    Power,
    Fenster,
    Pfeil,
    Schild,
    Warnung,
    /// „→“ (fehlt in den Inter-Schnitten)
    NachRechts,
}

/// Icon in `rect` zeichnen (quadratisch, Linien in `farbe`).
pub fn icon(p: &Painter, rect: Rect, ic: Icon, farbe: Color32) {
    let s = rect.width() / 24.0;
    let pt = |x: f32, y: f32| pos2(rect.left() + x * s, rect.top() + y * s);
    let st = |w: f32| Stroke::new(w * s, farbe);
    let linie = |pts: Vec<Pos2>, w: f32| {
        p.add(egui::Shape::line(pts, st(w)));
    };
    match ic {
        Icon::Plus => {
            p.line_segment([pt(12.0, 5.0), pt(12.0, 19.0)], st(2.2));
            p.line_segment([pt(5.0, 12.0), pt(19.0, 12.0)], st(2.2));
        }
        Icon::Power => {
            p.line_segment([pt(12.0, 3.0), pt(12.0, 11.0)], st(2.2));
            // Bogen von 6.5,6.5 um (12,12) mit r 7.5, offen oben
            let c = pt(12.0, 12.0);
            let rr = 7.5 * s;
            let pts: Vec<Pos2> = (0..=24)
                .map(|i| {
                    let g = 42.0 + (360.0 - 84.0) * i as f32 / 24.0;
                    polar(c, rr, g)
                })
                .collect();
            linie(pts, 2.2);
        }
        Icon::Fenster => {
            let rr = Rect::from_min_max(pt(3.5, 5.0), pt(20.5, 19.0));
            p.rect_stroke(rr, CornerRadius::same((2.0 * s).round() as u8), st(2.0), egui::StrokeKind::Middle);
            p.line_segment([pt(3.5, 9.0), pt(20.5, 9.0)], st(2.0));
        }
        Icon::Pfeil => linie(vec![pt(7.0, 10.0), pt(12.0, 15.0), pt(17.0, 10.0)], 2.2),
        Icon::Schild => {
            linie(
                vec![pt(12.0, 3.0), pt(20.0, 6.0), pt(20.0, 12.0), pt(17.5, 17.5), pt(12.0, 21.0), pt(6.5, 17.5), pt(4.0, 12.0), pt(4.0, 6.0), pt(12.0, 3.0)],
                2.0,
            );
            linie(vec![pt(8.5, 12.0), pt(11.0, 14.5), pt(15.5, 9.5)], 2.0);
        }
        Icon::NachRechts => {
            p.line_segment([pt(4.0, 12.0), pt(19.0, 12.0)], st(1.8));
            linie(vec![pt(13.5, 6.5), pt(19.0, 12.0), pt(13.5, 17.5)], 1.8);
        }
        Icon::Warnung => {
            linie(vec![pt(12.0, 3.5), pt(21.5, 20.0), pt(2.5, 20.0), pt(12.0, 3.5)], 2.0);
            p.line_segment([pt(12.0, 9.5), pt(12.0, 14.0)], st(2.2));
            p.circle_filled(pt(12.0, 17.0), 1.3 * s, farbe);
        }
    }
}

// ---------------------------------------------------------------------------
// Umbenennen an Ort und Stelle
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct Umbenennen {
    feld: Option<Id>,
    text: String,
    neu: bool,
}

fn umbenennen_id() -> Id {
    Id::unique("osynth-c2-umbenennen")
}

/// Bearbeitung eines Namensfelds starten (Doppelklick, Kontextmenü).
pub fn umbenennen_starten(ctx: &egui::Context, feld: Id, name: &str) {
    ctx.data_mut(|d| d.insert_temp(umbenennen_id(), Umbenennen { feld: Some(feld), text: name.to_string(), neu: true }));
}

/// Wird `feld` gerade umbenannt? Dann Textfeld in `rect` zeigen und bei Enter/Fokusverlust
/// den Namen übernehmen (Esc bricht ab). Gibt `true` zurück, solange das Feld aktiv ist.
pub fn umbenennen_feld(ui: &mut Ui, rect: Rect, feld: Id, name: &mut String, font: FontId) -> bool {
    let mut z: Umbenennen = ui.ctx().data(|d| d.get_temp(umbenennen_id())).unwrap_or_default();
    if z.feld != Some(feld) {
        return false;
    }
    let te = egui::TextEdit::singleline(&mut z.text)
        .font(font)
        .align(Align2::CENTER_CENTER)
        .margin(vec2(4.0, 2.0))
        .background_color(theme::well())
        .text_color(theme::t_hi());
    let resp = ui.put(rect, te);
    if z.neu {
        resp.request_focus();
        z.neu = false;
    }
    let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let fertig = resp.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter));
    if esc {
        z.feld = None;
    } else if fertig {
        let t = z.text.trim();
        if !t.is_empty() {
            *name = t.to_string();
        }
        z.feld = None;
    }
    let aktiv = z.feld.is_some();
    ui.ctx().data_mut(|d| d.insert_temp(umbenennen_id(), z));
    aktiv
}

/// Kleines Farbfeld-Raster (11 Spurfarben) für Kontextmenüs. Gibt die gewählte Farbe zurück.
/// Namen der elf Farben aus `theme::SPURFARBEN` (für Tooltips und Bedienhilfen, OSY-48).
pub const FARBNAMEN: [&str; 11] = [
    "Rot", "Orange", "Gelb", "Blau", "Violett", "Rosa", "Grün", "Türkis", "Braun", "Schiefer", "Grau",
];

pub fn farbwahl(ui: &mut Ui, aktuell: u8) -> Option<u8> {
    let mut wahl = None;
    let (g, l) = (theme::H_XS, theme::abstand::XS);
    let (rect, _) = ui.allocate_exact_size(vec2(6.0 * (g + l), 2.0 * (g + l)), Sense::hover());
    for i in 0..theme::SPURFARBEN.len() {
        let x = rect.left() + (i % 6) as f32 * (g + l);
        let y = rect.top() + (i / 6) as f32 * (g + l);
        let fr = Rect::from_min_size(pos2(x, y), Vec2::splat(g));
        let name = FARBNAMEN.get(i).copied().unwrap_or("Farbe");
        let resp = ui.interact(fr, Id::unique(("farbwahl", i)), Sense::click()).on_hover_text(name);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i as u8 == aktuell, format!("Farbe {name}")));
        ui.painter().rect_filled(fr, theme::ecke_m(), theme::SPURFARBEN[i]);
        if i as u8 == aktuell || resp.hovered() {
            let ppp = ui.ctx().pixels_per_point();
            let rahmen = crate::malen::px_rect(fr, ppp).expand(theme::linie_stark(ppp));
            ui.painter().rect_stroke(rahmen, theme::ecke_m(), theme::strich_stark(ppp, theme::t_hi()), egui::StrokeKind::Inside);
        }
        if resp.clicked() {
            wahl = Some(i as u8);
        }
    }
    wahl
}

/// Farbwahl für Clips (OSY-48): elf Farben plus „Wie Spur“ zum Zurücksetzen auf die Spurfarbe.
/// Liefert `Some(Some(f))` für eigene Farbe, `Some(None)` für „Wie Spur“, `None` ohne Klick.
pub fn clip_farbwahl(ui: &mut Ui, aktuell: Option<u8>, spur_farbe: u8) -> Option<Option<u8>> {
    if let Some(f) = farbwahl(ui, aktuell.unwrap_or(spur_farbe)) {
        return Some(Some(f));
    }
    ui.add_space(theme::abstand::XS);
    let aktiv = aktuell.is_some();
    let label = if aktiv { "Wie Spur" } else { "Wie Spur (aktiv)" };
    if crate::malen::menue_eintrag(ui, label, "", aktiv).clicked() {
        return Some(None);
    }
    None
}

// ---------------------------------------------------------------------------
// Bildlaufleiste (OSY-3; Arrangement, Pianoroll, Step-Sequencer)
//
// af-09 (Stevens Antwort vom 1.12.: wie macOS): Die Leiste liegt über der Fläche und nimmt
// keinen Platz weg. Sie erscheint, wenn der Nutzer scrollt oder zoomt und wenn die Maus am
// Rand der Fläche stehen bleibt, bleibt sichtbar, solange man sie überfährt oder zieht, und
// blendet danach weich aus. Ausgeblendet nimmt sie keine Klicks an: Was am Rand unter ihr
// liegt, bleibt bedienbar.
// ---------------------------------------------------------------------------

/// Richtung einer Bildlaufleiste.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Richtung {
    Waagerecht,
    Senkrecht,
}

/// Breite des Streifens am Rand der Fläche, in dem die Leiste liegt und greifbar ist (Punkte).
pub const BILDLAUF_B: f32 = 10.0;
/// Kürzester Griff in Punkten.
const GRIFF_MIN: f32 = 24.0;
/// Stärke des Griffs: ruhend, beim Überfahren und Ziehen (macOS: der Griff wird breiter).
const GRIFF_D: f32 = 6.0;
const GRIFF_D_AKTIV: f32 = 8.0;
/// Abstand der Bahn (Weg des Griffs) vom Anfang des Streifens.
const BAHN_RAND: f32 = 2.0;
/// Am Ende des Streifens bleibt die Ecke frei, in der sich waagerechte und senkrechte Leiste
/// treffen (macOS): Der Griff läuft nie hinein, die Bahn-Fläche reicht bis zum Rand.
const BAHN_ECKE: f32 = BILDLAUF_B;
/// Farben der Bildlaufleiste stehen im Thema (`theme::bildlauf_*`).
pub use crate::theme::{bildlauf_griff as griff, bildlauf_griff_aktiv as griff_aktiv};
use crate::theme::{bildlauf_bahn as bahn, bildlauf_kontur as griff_kontur};

/// So lange bleibt die Leiste nach dem letzten Anlass voll sichtbar (macOS: etwa 1 s) …
pub const BILDLAUF_STEHZEIT: f64 = 1.0;
/// … und so lange dauert danach die Blende.
pub const BILDLAUF_BLENDE: f64 = 0.25;
/// So lange muss die Maus im Randstreifen stehen, bis die Leiste von allein erscheint. Ohne
/// Verzug blitzte sie bei jedem Überqueren des Rands auf, und ein Klick auf eine Note, einen
/// Clip oder einen Reglerpunkt am Rand träfe immer die Leiste. Ein Druck in dieser Zeit geht
/// an den Inhalt; danach bleibt die Leiste weg, bis die Maus den Streifen verlässt.
/// (Frage an Steven: sofort, mit Verzug oder nur beim Scrollen wie in macOS?)
pub const BILDLAUF_RAND_VERZUG: f64 = 0.3;
/// Eine Änderung des Ausschnitts zeigt die Leiste nur, wenn höchstens so lange vorher eine
/// Eingabe kam (Rad, Taste, Maustaste). Das Mitlaufen mit dem Playhead zeigt sie nicht.
const EINGABE_FRIST: f64 = 0.15;

/// Lage des Griffs entlang der Leiste: (Anfang, Länge) in Punkten ab Leistenanfang.
/// `inhalt`, `sichtbar`, `versatz` in derselben Einheit (Schläge, Punkte …).
pub fn griff_lage(laenge: f32, inhalt: f64, sichtbar: f64, versatz: f64) -> (f32, f32) {
    if inhalt <= sichtbar || inhalt <= 0.0 {
        return (0.0, laenge);
    }
    let g = ((sichtbar / inhalt) as f32 * laenge).clamp(GRIFF_MIN.min(laenge), laenge);
    let weg = (laenge - g).max(0.0);
    let anteil = (versatz / (inhalt - sichtbar)).clamp(0.0, 1.0) as f32;
    (anteil * weg, g)
}

/// Umkehrung von [`griff_lage`]: Griffanfang (Punkte) → Versatz.
pub fn griff_zu_versatz(laenge: f32, inhalt: f64, sichtbar: f64, griff_anfang: f32) -> f64 {
    let (_, g) = griff_lage(laenge, inhalt, sichtbar, 0.0);
    let weg = (laenge - g).max(0.0);
    if weg <= 0.0 || inhalt <= sichtbar {
        return 0.0;
    }
    (griff_anfang / weg).clamp(0.0, 1.0) as f64 * (inhalt - sichtbar)
}

/// Länge der Bahn (Weg des Griffs) in einem Streifen der Länge `streifen`, für Tests und
/// Bilder: Die Bahn beginnt [`bahn_anfang`] hinter dem Anfang des Streifens.
pub fn bahn_laenge(streifen: f32) -> f32 {
    streifen - BAHN_RAND - BAHN_ECKE
}

/// Abstand der Bahn vom Anfang des Streifens.
pub fn bahn_anfang() -> f32 {
    BAHN_RAND
}

/// Deckkraft der Leiste `dt` Sekunden nach dem letzten Anlass: erst voll, dann die Blende.
pub fn bildlauf_deckkraft(dt: f64) -> f32 {
    if dt <= BILDLAUF_STEHZEIT {
        1.0
    } else {
        (1.0 - (dt - BILDLAUF_STEHZEIT) / BILDLAUF_BLENDE).clamp(0.0, 1.0) as f32
    }
}

/// Was sich eine Leiste von Bild zu Bild merkt (im Speicher von egui, je Leiste).
#[derive(Clone, Copy, Debug, Default)]
struct LeisteZustand {
    /// Ausschnitt im letzten Bild (`None` = noch keins)
    ausschnitt: Option<(f64, f64)>,
    /// Zeit des letzten Anlasses: gescrollt, gezoomt, Maus am Rand, überfahren, gezogen
    anlass: Option<f64>,
    /// Zeit der letzten Eingabe (Rad, Taste, Maustaste)
    eingabe: Option<f64>,
    /// seit wann die Maus im Randstreifen steht
    rand_seit: Option<f64>,
    /// Im Randstreifen wurde der Inhalt unter der ausgeblendeten Leiste bedient: Bis die
    /// Maus den Streifen verlässt, erscheint die Leiste nicht von allein.
    rand_gesperrt: bool,
}

/// Schlanke Bildlaufleiste über der Fläche, flach wie F: ein runder Griff, beim Überfahren
/// breiter und mit Bahn. `rect` ist der Streifen am Rand der Fläche ([`BILDLAUF_B`] stark)
/// über dessen ganze Länge; die Ecke am Ende lässt der Griff selbst frei. Griff ziehen verschiebt, Klick daneben blättert eine Seite. `inhalt` =
/// Länge des ganzen Inhalts, `sichtbar` = Länge des sichtbaren Ausschnitts, `versatz` = sein
/// Anfang (gleiche Einheit). Liefert den neuen Versatz (0 … inhalt − sichtbar), wenn der
/// Nutzer ihn ändert.
///
/// Wichtig: nach den Bedienflächen aufrufen, über denen die Leiste liegt (die später
/// angemeldete Fläche bekommt den Klick), und zuletzt zeichnen.
pub fn bildlaufleiste(ui: &mut Ui, rect: Rect, id: Id, richtung: Richtung, inhalt: f64, sichtbar: f64, versatz: f64) -> Option<f64> {
    let ppp = ui.pixels_per_point();
    let kante = |v: f32| (v * ppp).round() / ppp;
    let rect = Rect::from_min_max(pos2(kante(rect.min.x), kante(rect.min.y)), pos2(kante(rect.max.x), kante(rect.max.y)));
    let waag = richtung == Richtung::Waagerecht;
    let (anf, len) = if waag { (rect.min.x + bahn_anfang(), bahn_laenge(rect.width())) } else { (rect.min.y + bahn_anfang(), bahn_laenge(rect.height())) };
    let zustand_id = id.with("zustand");
    let mut z: LeisteZustand = ui.data(|m| m.get_temp(zustand_id)).unwrap_or_default();
    let vorher = z.ausschnitt.replace((versatz, sichtbar));
    // passt alles ins Bild, gibt es nichts zu verschieben und keine Leiste (macOS)
    if inhalt <= sichtbar * (1.0 + 1e-9) || len <= 4.0 {
        z = LeisteZustand { ausschnitt: z.ausschnitt, ..Default::default() };
        ui.data_mut(|m| m.insert_temp(zustand_id, z));
        return None;
    }
    let (jetzt, eingabe, taste_unten) = ui.input(|i| {
        let eingabe = i.smooth_scroll_delta != egui::Vec2::ZERO || i.zoom_delta() != 1.0 || i.pointer.any_down() || i.pointer.any_released() || !i.keys_down.is_empty();
        (i.time, eingabe, i.pointer.any_down())
    });
    if eingabe {
        z.eingabe = Some(jetzt);
    }
    // Anlass 1: Der Nutzer hat gescrollt oder gezoomt (Rad, Kürzel, Z, Knöpfe)
    let geaendert = vorher.is_some_and(|(v, s)| (v - versatz).abs() > 1e-9 * (1.0 + versatz.abs()) || (s - sichtbar).abs() > 1e-9 * (1.0 + sichtbar.abs()));
    if geaendert && z.eingabe.is_some_and(|t| jetzt - t <= EINGABE_FRIST) {
        z.anlass = Some(jetzt);
    }
    // Anlass 2: Die Maus steht im Randstreifen (nicht unter einem Menü, nicht mitten im Ziehen)
    let maus = ui.ctx().pointer_hover_pos().filter(|m| rect.contains(*m) && ui.ctx().layer_id_at(*m) == Some(ui.layer_id()));
    let war_sichtbar = z.anlass.is_some_and(|t| bildlauf_deckkraft(jetzt - t) > 0.0);
    if maus.is_none() {
        z.rand_seit = None;
        z.rand_gesperrt = false;
    } else if !war_sichtbar {
        if taste_unten {
            // der Druck gilt dem Inhalt unter der ausgeblendeten Leiste
            z.rand_gesperrt = true;
        }
        let seit = *z.rand_seit.get_or_insert(jetzt);
        if !z.rand_gesperrt && jetzt - seit >= BILDLAUF_RAND_VERZUG {
            z.anlass = Some(jetzt);
        }
    }
    let mut neu = None;
    let mut aktiv = false;
    let (g0, gl) = griff_lage(len, inhalt, sichtbar, versatz);
    if z.anlass.is_some_and(|t| bildlauf_deckkraft(jetzt - t) > 0.0) {
        // sichtbar: greifbar (liegt über der Fläche, bekommt den Klick im Streifen)
        let resp = ui.interact(rect, id, Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ScrollBar, true, if waag { "Bildlauf waagrecht" } else { "Bildlauf senkrecht" }));
        let entlang = |pos: Pos2| if waag { pos.x } else { pos.y };
        let griff_id = id.with("griff");
        if resp.drag_started()
            && let Some(d) = ui.input(|i| i.pointer.press_origin())
        {
            let an = entlang(d) - anf;
            // Druck neben den Griff: Griff mittig dorthin, dann weiterziehen (Logic/macOS)
            let fass = if an >= g0 && an <= g0 + gl { an - g0 } else { gl / 2.0 };
            ui.data_mut(|m| m.insert_temp(griff_id, fass));
        }
        if resp.dragged()
            && let (Some(m), Some(fass)) = (resp.interact_pointer_pos(), ui.data(|m| m.get_temp::<f32>(griff_id)))
        {
            neu = Some(griff_zu_versatz(len, inhalt, sichtbar, entlang(m) - anf - fass));
        }
        if resp.drag_stopped() {
            ui.data_mut(|m| m.remove::<f32>(griff_id));
        }
        if resp.clicked()
            && let Some(m) = resp.interact_pointer_pos()
        {
            let an = entlang(m) - anf;
            if an < g0 {
                neu = Some((versatz - sichtbar).max(0.0));
            } else if an > g0 + gl {
                neu = Some((versatz + sichtbar).min(inhalt - sichtbar));
            }
        }
        aktiv = resp.hovered() || resp.dragged() || resp.is_pointer_button_down_on();
        if aktiv {
            // Anlass 3: überfahren oder gezogen; der Zeiger gehört der Leiste, nicht dem Inhalt darunter
            z.anlass = Some(jetzt);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
        }
    }
    let dt = z.anlass.map(|t| jetzt - t);
    let deck = dt.map_or(0.0, bildlauf_deckkraft);
    if deck > 0.0 {
        let p = ui.painter_at(rect);
        let mal = |c: Color32| c.gamma_multiply(deck);
        if aktiv {
            p.rect_filled(rect, 0.0, mal(bahn()));
            // 1-px-Trennlinie zur Fläche
            if waag {
                linie_h(&p, rect.min.x, rect.max.x, rect.min.y + linienbreite(ppp) / 2.0, mal(theme::line()));
            } else {
                linie_v(&p, rect.min.x + linienbreite(ppp) / 2.0, rect.min.y, rect.max.y, mal(theme::line()));
            }
        }
        let d = if aktiv { GRIFF_D_AKTIV } else { GRIFF_D };
        let mitte = if waag { rect.center().y } else { rect.center().x };
        let quer = (kante(mitte - d / 2.0), kante(mitte + d / 2.0));
        let griff_rect = if waag {
            Rect::from_min_max(pos2(kante(anf + g0), quer.0), pos2(kante(anf + g0 + gl), quer.1))
        } else {
            Rect::from_min_max(pos2(quer.0, kante(anf + g0)), pos2(quer.1, kante(anf + g0 + gl)))
        };
        let rund = CornerRadius::same((d / 2.0).round() as u8);
        p.rect_filled(griff_rect, rund, mal(if aktiv { griff_aktiv() } else { griff() }));
        p.rect_stroke(griff_rect, rund, Stroke::new(linienbreite(ppp), mal(griff_kontur())), egui::StrokeKind::Outside);
    }
    // neu zeichnen nur, solange sich etwas ändert: zum Beginn der Blende, während der Blende,
    // und wenn die Maus im Randstreifen wartet
    match dt {
        Some(dt) if deck > 0.0 && dt < BILDLAUF_STEHZEIT => ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(BILDLAUF_STEHZEIT - dt)),
        Some(_) if deck > 0.0 => ui.ctx().request_repaint(),
        _ => {
            if let Some(seit) = z.rand_seit.filter(|_| !z.rand_gesperrt && !taste_unten) {
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((BILDLAUF_RAND_VERZUG - (jetzt - seit)).max(0.0)));
            }
        }
    }
    ui.data_mut(|m| m.insert_temp(zustand_id, z));
    neu
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faderweg_wie_f() {
        // F: dbPos(db) = ((db + 60) / 66)^1,8
        assert_eq!(db_zu_weg(6.0), 1.0);
        assert!((db_zu_weg(0.0) - (60.0f32 / 66.0).powf(1.8)).abs() < 1e-6);
        assert_eq!(db_zu_weg(-60.0), 0.0);
        assert_eq!(db_zu_weg(STILLE_DB), 0.0);
        assert_eq!(db_zu_weg(f64::NEG_INFINITY), 0.0);
        assert_eq!(db_zu_weg(f64::NAN), 0.0);
        assert_eq!(db_zu_weg(20.0), 1.0);
        // −12 dB liegt bei rund 56 % des Wegs
        assert!((db_zu_weg(-12.0) - 0.5637).abs() < 0.001);
    }

    #[test]
    fn faderweg_rundlauf() {
        for db in [-59.0, -40.0, -24.0, -12.0, -6.0, -3.2, 0.0, 1.5, 6.0] {
            let zurueck = weg_zu_db(db_zu_weg(db));
            assert!((zurueck - db).abs() < 1e-4, "{db} → {zurueck}");
        }
        assert_eq!(weg_zu_db(0.0), STILLE_DB);
        assert_eq!(weg_zu_db(-1.0), STILLE_DB);
        assert_eq!(weg_zu_db(2.0), 6.0);
    }

    #[test]
    fn runden_und_text() {
        assert_eq!(db_runden(-3.24), -3.2);
        assert_eq!(db_runden(-59.97), STILLE_DB);
        assert_eq!(db_runden(7.0), 6.0);
        assert_eq!(db_zahl(-3.2), "−3,2");
        assert_eq!(db_zahl(1.5), "+1,5");
        assert_eq!(db_zahl(0.0), "0,0");
        assert_eq!(db_zahl(-0.04), "0,0");
        assert_eq!(db_zahl(STILLE_DB), "−∞");
        assert_eq!(db_text(-12.0), "−12,0 dB");
        assert_eq!(db_text(f64::NEG_INFINITY), "−∞ dB");
    }

    #[test]
    fn pan() {
        assert_eq!(pan_text(0.0), "C");
        // wie `fmtPan` in F: Hats 0,18 → „R18“, Pad −0,1 → „L10“, Lead 0,05 → „R5“
        assert_eq!(pan_text(0.18), "R18");
        assert_eq!(pan_text(-0.1), "L10");
        assert_eq!(pan_text(0.05), "R5");
        assert_eq!(pan_text(-1.0), "L100");
        assert_eq!(pan_text(0.004), "C");
        assert_eq!(pan_zu_regler(0.0), 0.5);
        assert_eq!(pan_zu_regler(-1.0), 0.0);
        assert_eq!(pan_zu_regler(3.0), 1.0);
        assert_eq!(regler_zu_pan(0.5), 0.0);
        assert_eq!(regler_zu_pan(0.5004), 0.0);
        assert_eq!(regler_zu_pan(1.0), 1.0);
        for p in [-1.0, -0.36, 0.0, 0.1, 1.0] {
            assert!((regler_zu_pan(pan_zu_regler(p)) - p).abs() < 1e-9);
        }
    }

    #[test]
    fn regler_winkel_wie_f() {
        assert_eq!(regler_winkel(0.0), -135.0);
        assert_eq!(regler_winkel(0.5), 0.0);
        assert_eq!(regler_winkel(1.0), 135.0);
        assert_eq!(regler_winkel(2.0), 135.0);
        // Zeigerspitze bei 0,5 zeigt nach oben
        let s = polar(pos2(0.0, 0.0), 10.0, regler_winkel(0.5));
        assert!(s.x.abs() < 1e-4 && (s.y + 10.0).abs() < 1e-4);
    }

    #[test]
    fn pegel_farbgrenzen() {
        assert_eq!(theme::pegelfarbe(pegel_anteil(-6.1)), theme::green());
        assert_eq!(theme::pegelfarbe(pegel_anteil(-5.9)), theme::yellow());
        assert_eq!(theme::pegelfarbe(pegel_anteil(-0.1)), theme::yellow());
        assert_eq!(theme::pegelfarbe(pegel_anteil(0.1)), theme::red());
        assert_eq!(pegel_anteil(-60.0), 0.0);
        assert_eq!(pegel_anteil(-144.0), 0.0);
        assert_eq!(pegel_anteil(20.0), 1.0);
        assert_eq!(pegel_anteil(f32::NAN), 1.0);
        assert!((pegel_anteil(0.0) - 0.9).abs() < 1e-6);
    }

    #[test]
    fn spitzenhaltung() {
        let mut s = Spitzenhaltung::default();
        s.schritt(-6.0, 0.016);
        assert_eq!(s.db, -6.0);
        // hält die Spitze innerhalb der Haltezeit
        for _ in 0..80 {
            s.schritt(-30.0, 0.016);
        }
        assert_eq!(s.db, -6.0);
        // danach fällt sie mit 20 dB/s
        s.schritt(-30.0, 0.5);
        assert!((s.db - -16.0).abs() < 1e-4, "{}", s.db);
        // nie unter den aktuellen Pegel
        s.schritt(-30.0, 5.0);
        assert_eq!(s.db, -30.0);
        // neue Spitze setzt die Haltezeit zurück
        s.schritt(-3.0, 0.016);
        s.schritt(-40.0, 1.0);
        assert_eq!(s.db, -3.0);
    }

    #[test]
    fn ruecklauf_anzeige() {
        assert_eq!(ruecklauf(-20.0, -10.0, 0.1), -10.0);
        assert!((ruecklauf(-10.0, -60.0, 0.1) - -12.6).abs() < 1e-4);
        assert_eq!(ruecklauf(-10.0, -11.0, 1.0), -11.0);
        assert_eq!(lin_zu_db(1.0), 0.0);
        assert_eq!(lin_zu_db(0.0), -144.0);
        assert_eq!(lin_zu_db(f32::NAN), 144.0);
    }

    #[test]
    fn schattierung() {
        let c = Color32::from_rgb(200, 100, 0);
        assert_eq!(schattieren(c, -0.5), Color32::from_rgb(100, 50, 0));
        assert_eq!(schattieren(c, 0.5), Color32::from_rgb(228, 178, 128));
    }

    #[test]
    fn linien_aufs_raster() {
        assert_eq!(linienbreite(1.0), 1.0);
        // 1,7 (DP-2): genau ein Gerätepixel, keine unscharfe 1,7-Pixel-Linie
        assert!((linienbreite(1.7) - 1.0 / 1.7).abs() < 1e-6);
        assert!((linienbreite(2.0) - 1.0).abs() < 1e-6);
        // 1 px breit → Pixelmitte, auf beiden Monitoren
        assert_eq!(linie_lage(10.2, 1.0), 10.5);
        let y = linie_lage(10.2, 1.7);
        assert!((((y * 1.7) - 0.5) - ((y * 1.7) - 0.5).round()).abs() < 1e-4);
        // 2,0: 2 px breit → Pixelkante
        let y = linie_lage(10.2, 2.0);
        assert!(((y * 2.0) - (y * 2.0).round()).abs() < 1e-4);
    }

    #[test]
    fn bildlaufleiste_blendet_aus() {
        // voll sichtbar bis zum Ende der Stehzeit, dann linear bis null
        assert_eq!(bildlauf_deckkraft(0.0), 1.0);
        assert_eq!(bildlauf_deckkraft(BILDLAUF_STEHZEIT), 1.0);
        assert!((bildlauf_deckkraft(BILDLAUF_STEHZEIT + BILDLAUF_BLENDE / 2.0) - 0.5).abs() < 1e-6);
        assert_eq!(bildlauf_deckkraft(BILDLAUF_STEHZEIT + BILDLAUF_BLENDE), 0.0);
        assert_eq!(bildlauf_deckkraft(1e6), 0.0);
        // der Griff lässt am Ende des Streifens die Ecke frei
        assert_eq!(bahn_anfang() + bahn_laenge(300.0) + BILDLAUF_B, 300.0);
    }

    #[test]
    fn bildlaufleiste_griff() {
        // ganzer Inhalt sichtbar: Griff füllt die Leiste
        assert_eq!(griff_lage(200.0, 10.0, 20.0, 0.0), (0.0, 200.0));
        // Hälfte sichtbar, ganz links / ganz rechts
        assert_eq!(griff_lage(200.0, 100.0, 50.0, 0.0), (0.0, 100.0));
        assert_eq!(griff_lage(200.0, 100.0, 50.0, 50.0), (100.0, 100.0));
        // sehr langer Inhalt: Griff mindestens 24
        assert_eq!(griff_lage(200.0, 10_000.0, 10.0, 0.0).1, 24.0);
        // hin und zurück
        let (g0, _) = griff_lage(300.0, 128.0, 32.0, 40.0);
        assert!((griff_zu_versatz(300.0, 128.0, 32.0, g0) - 40.0).abs() < 1e-3);
        assert_eq!(griff_zu_versatz(300.0, 128.0, 32.0, -50.0), 0.0);
        assert_eq!(griff_zu_versatz(300.0, 128.0, 32.0, 1e6), 96.0);
    }
}
