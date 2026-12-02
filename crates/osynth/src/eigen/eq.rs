//! Oberfläche des Kanal-EQ (OSY-29).
//!
//! Drei Größen aus denselben Teilen ([`super::kurve`]):
//! * [`fenster`]: großes Display über fast das ganze Fenster, schwebendes Band-Bedienfeld,
//!   Fußleiste (Analyzer, Anzeigebereich, Gain-Skalierung, Ausgang, Pegel).
//! * [`kurz`]: Kurve mit ziehbaren Punkten in der Geräte-Kette.
//! * [`vorschau`]: Summenkurve im Kanalzug des Mixers.
//!
//! ## Bedienung im Display (Vorbild: Recherche `eq-pro-q4-und-filter.md`, Teil A5)
//! * Doppelklick auf eine freie Stelle legt ein Band an. Die Art hängt von der Frequenz ab
//!   ([`art_fuer`]): unter 20 Hz Hochpass, über 20 kHz Tiefpass, unter 50 Hz Tiefen-Shelf, über
//!   12 kHz Höhen-Shelf, sonst Glocke. Der Gain kommt aus der Höhe. Mit Alt entsteht gleich ein
//!   dynamisches Band.
//! * Punkt ziehen: Frequenz und Gain; bei Hochpass, Tiefpass, Kerbe und Bandpass Frequenz und
//!   Q. Umschalt = fein, Alt sperrt eine Achse (die, in die man zuerst zieht), Strg + senkrecht
//!   ziehen ändert Q.
//! * Mausrad über dem Punkt: Q (Hoch- und Tiefpass: Flanke in Stufen). Strg + Mausrad: Gain,
//!   Alt + Mausrad: Dynamik-Bereich, Umschalt = fein.
//! * Klick wählt aus, Klick ins Leere wählt ab, Entf löscht das gewählte Band, Alt + Klick
//!   schaltet das Band aus und ein.
//! * Doppelklick auf einen Punkt: Wert eintippen (Frequenz, mit Tab weiter zu Gain und Q), wie
//!   im Vorbild. Zurücksetzen ist Doppelklick oder Strg-Klick auf den Regler im Bedienfeld.
//! * Rechtsklick auf einen Punkt: Art, Flanke, Kanal, dynamisch, ein/aus, löschen.
//! * Dynamische Bänder: Die Marke am Punkt zeigt den Dynamik-Bereich (ziehbar), der kleine
//!   helle Punkt den Gain in diesem Augenblick.
//!
//! ## Annahmen (nicht aus der Recherche belegt)
//! * Der Punkt eines Shelfs und einer Kippe steht auf der Höhe seines Gains, nicht auf der Kurve
//!   (die bei der Bandfrequenz den halben Gain bzw. 0 dB hat).
//! * Die Dynamik im Augenblick (`Anzeige::band_dyn_db`) zählt unskaliert zum skalierten Gain.
use super::bedien::{self, ReglerDaten, Zeichen};
use super::kurve::{self, Achsen, RasterArt};
use super::Umfeld;
use crate::malen;
use crate::theme;
use crate::widgets::{self, Spitzenhaltung};
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Response, Sense, Stroke, Ui, pos2, vec2};
use osynth_geraete::AbgriffOrt;
use osynth_geraete::bausteine::spektrum::Spektrum;
use osynth_geraete::eq::soll;
use osynth_modell::{DynQuelle, EQ_FLANKEN, EigenGeraet, EqBand, EqEinstellung, EqKanal, EqTyp, eq_param};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

/// Breite des Geräts in der Geräte-Kette (wie ein Gerät mit vier Makrospalten in F)
pub const KURZ_BREITE: f32 = 410.0;
/// Größe des großen Fensters beim ersten Öffnen (Punkte, ohne Fensterkopf)
pub const GRUNDGROESSE: egui::Vec2 = egui::vec2(980.0, 560.0);
/// Kleinste Größe des Fensters: Das Band-Bedienfeld eines Shelfs passt noch ganz hinein.
pub const MINDESTGROESSE: egui::Vec2 = egui::vec2(840.0, 440.0);

/// Anzeigebereiche der Kurve in dB
pub const BEREICHE: [f64; 4] = [3.0, 6.0, 12.0, 30.0];
const BEREICH_NAMEN: [&str; 4] = ["±3 dB", "±6 dB", "±12 dB", "±30 dB"];

/// Unterhalb dieser Frequenz legt ein Doppelklick einen Hochpass an, oberhalb [`TIEFPASS_AB`]
/// einen Tiefpass; bis [`TIEFEN_SHELF_BIS`] ein Tiefen-Shelf, ab [`HOEHEN_SHELF_AB`] ein
/// Höhen-Shelf. Die eine Stelle für diese Regel.
pub const HOCHPASS_BIS: f64 = 20.0;
pub const TIEFEN_SHELF_BIS: f64 = 50.0;
pub const HOEHEN_SHELF_AB: f64 = 12_000.0;
pub const TIEFPASS_AB: f64 = 20_000.0;
/// Dynamik-Bereich eines Bands, das dynamisch gemacht wird
pub const DYNAMIK_START_DB: f64 = -6.0;

/// Analyzer: Pegel am oberen und unteren Rand des Displays (dB mit Neigung, siehe `Spektrum`)
const ANALYZER_OBEN_DB: f32 = -10.0;
const ANALYZER_UNTEN_DB: f32 = -100.0;

const FUSS_H: f32 = 46.0;
const RAND: f32 = theme::abstand::M;

/// Farbe eines Bands: die Reihe der Makrofarben aus `theme.rs` (helle, gleich kräftige Töne, die
/// auf dem dunklen Display gut zu unterscheiden sind), nach Platz.
pub fn bandfarbe(platz: u8) -> Color32 {
    theme::MAKROFARBEN[platz as usize % theme::MAKROFARBEN.len()]
}

/// Art eines neuen Bands bei der Frequenz `f` (Doppelklick ins Display).
pub fn art_fuer(f: f64) -> EqTyp {
    if f < HOCHPASS_BIS {
        EqTyp::Hochpass
    } else if f > TIEFPASS_AB {
        EqTyp::Tiefpass
    } else if f < TIEFEN_SHELF_BIS {
        EqTyp::TiefenRegal
    } else if f > HOEHEN_SHELF_AB {
        EqTyp::HoehenRegal
    } else {
        EqTyp::Glocke
    }
}

/// Achsen des großen Displays in `rect` (auch für Bedientests: Wo liegt welche Frequenz?).
pub fn achsen_gross(rect: Rect, bereich_db: f64) -> Achsen {
    Achsen::neu(rect, eq_param::FREQ_MIN, eq_param::FREQ_MAX, bereich_db, 26.0, 36.0)
}

fn achsen_klein(rect: Rect, bereich_db: f64) -> Achsen {
    Achsen::neu(rect, eq_param::FREQ_MIN, eq_param::FREQ_MAX, bereich_db, 12.0, 12.0)
}

/// Fläche des großen Displays im Fenster-Inhalt `gesamt`.
pub fn display_flaeche(gesamt: Rect) -> Rect {
    Rect::from_min_max(pos2(gesamt.left() + RAND, gesamt.top() + RAND), pos2(gesamt.right() - RAND, gesamt.bottom() - FUSS_H - RAND))
}

// ---------------------------------------------------------------------------
// Zustand der Bedienung (nicht im Projekt)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum ZiehArt {
    Punkt,
    Dynamik,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Zieh {
    platz: u8,
    art: ZiehArt,
    /// Lage des Punkts ohne Rundung (bei Umschalt langsamer als die Maus)
    roh: Pos2,
    start: Pos2,
    /// Q beim Beginn (Arten ohne Gain und Strg-Ziehen ändern Q relativ dazu)
    q0: f64,
    /// mit Alt gesperrt: true = nur waagerecht
    nur_waagerecht: Option<bool>,
}

#[derive(Clone, Default)]
struct Zustand {
    gewaehlt: Option<u8>,
    zieh: Option<Zieh>,
    pegel_db: [f32; 2],
    halt: [Spitzenhaltung; 2],
    max_db: f32,
    pegel_bild: u64,
}

fn zustand_id(u: &Umfeld) -> Id {
    Id::unique(("osynth-eq-zustand", u.plugin_id))
}

fn zustand(ctx: &egui::Context, u: &Umfeld) -> Zustand {
    ctx.data(|d| d.get_temp(zustand_id(u))).unwrap_or_else(|| Zustand { pegel_db: [-144.0; 2], max_db: -144.0, ..Default::default() })
}

fn zustand_setzen(ctx: &egui::Context, u: &Umfeld, z: Zustand) {
    ctx.data_mut(|d| d.insert_temp(zustand_id(u), z));
}

/// Gewähltes Band (Platz) dieses Geräts, für Tests und Bilder.
pub fn gewaehlt(ctx: &egui::Context, plugin_id: &str) -> Option<u8> {
    ctx.data(|d| d.get_temp::<Zustand>(Id::unique(("osynth-eq-zustand", plugin_id)))).and_then(|z| z.gewaehlt)
}

/// Band auswählen (Bilder; in der Oberfläche wählt ein Klick auf den Punkt).
pub fn waehlen(ctx: &egui::Context, plugin_id: &str, platz: Option<u8>) {
    let id = Id::unique(("osynth-eq-zustand", plugin_id));
    ctx.data_mut(|d| {
        let mut z: Zustand = d.get_temp(id).unwrap_or_else(|| Zustand { pegel_db: [-144.0; 2], max_db: -144.0, ..Default::default() });
        z.gewaehlt = platz;
        d.insert_temp(id, z);
    });
}

// ---------------------------------------------------------------------------
// Modell lesen und ändern (durch die Automation-Naht)
// ---------------------------------------------------------------------------

/// Parameter im Modell setzen (begrenzt, Stufen gerundet, wie `EigenGeraet::setzen`).
fn setzen(e: &mut EqEinstellung, id: u32, wert: f64) {
    let mut g = EigenGeraet::KanalEq(std::mem::take(e));
    g.setzen(id, wert);
    if let EigenGeraet::KanalEq(neu) = g {
        *e = neu;
    }
}

fn lesen(e: &EqEinstellung, id: u32) -> f64 {
    EigenGeraet::KanalEq(e.clone()).wert(id).unwrap_or(0.0)
}

/// Wert eines Parameters, wie er gezeigt wird (Naht `eigen::zeigen`).
fn gezeigter_wert(ctx: &egui::Context, u: &Umfeld, id: u32, modell: f64) -> f64 {
    let Some(b) = eq_param::bereich(id) else { return modell };
    let n = b.normiert(modell);
    let g = super::zeigen(ctx, u.plugin_id, id, n);
    if g == n { modell } else { b.wert(g) }
}

/// Die Einstellungen, wie das Display sie zeichnet: Werte aus `eigen::zeigen`.
fn gezeigt(ctx: &egui::Context, u: &Umfeld, e: &EqEinstellung) -> EqEinstellung {
    use eq_param::*;
    let mut g = e.clone();
    g.ausgang_db = gezeigter_wert(ctx, u, AUSGANG, e.ausgang_db);
    g.skalierung = gezeigter_wert(ctx, u, SKALIERUNG, e.skalierung);
    for b in &mut g.baender {
        let p = b.platz;
        b.frequenz = gezeigter_wert(ctx, u, band(p, FREQUENZ), b.frequenz);
        b.gain_db = gezeigter_wert(ctx, u, band(p, GAIN), b.gain_db);
        b.q = gezeigter_wert(ctx, u, band(p, Q), b.q);
        b.dynamik_db = gezeigter_wert(ctx, u, band(p, DYNAMIK), b.dynamik_db);
    }
    g
}

/// Ein Bedienelement hat einen Parameter bewegt: der Automation melden und ins Modell schreiben.
fn aendern(ctx: &egui::Context, e: &mut EqEinstellung, u: &Umfeld, resp: &Response, id: u32, wert: f64) {
    let Some(b) = eq_param::bereich(id) else { return };
    let alt = lesen(e, id);
    let neu = b.begrenzen(wert);
    if neu == alt {
        return;
    }
    let gezeigt = super::zeigen(ctx, u.plugin_id, id, b.normiert(alt));
    super::bedient(ctx, resp, u.plugin_id, id, gezeigt, b.normiert(neu));
    setzen(e, id, neu);
}

/// Auf `stellen` gültige Stellen runden (Frequenz und Q aus der Maus: glatte Zahlen).
fn gueltig(v: f64, stellen: i32) -> f64 {
    if v <= 0.0 || !v.is_finite() {
        return v;
    }
    let f = 10f64.powi(stellen - 1 - v.log10().floor() as i32);
    (v * f).round() / f
}

fn zehntel(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Art eines Bands wechseln. Q bedeutet bei Shelf, Hoch- und Tiefpass die Überhöhung an der
/// Eckfrequenz (0,707 = ohne), sonst die Bandbreite (1 = Standard): Wechselt die Bedeutung,
/// beginnt Q beim jeweiligen Standard.
fn art_setzen(ctx: &egui::Context, e: &mut EqEinstellung, u: &Umfeld, resp: &Response, platz: u8, neu: EqTyp) {
    let Some(alt) = e.band(platz).map(|b| b.typ) else { return };
    if alt == neu {
        return;
    }
    // der Parameter „Form“ kennt alle Arten (der alte „Art“ nur die acht bis r521, OSY-59)
    aendern(ctx, e, u, resp, eq_param::band_ext(platz, eq_param::FORM), neu as u8 as f64);
    if alt.hat_flanke() != neu.hat_flanke() {
        aendern(ctx, e, u, resp, eq_param::band(platz, eq_param::Q), if neu.hat_flanke() { soll::Q0 } else { 1.0 });
    }
}

/// Neues Band an der Stelle `pos` des Displays. Liefert den Platz.
fn band_anlegen(e: &mut EqEinstellung, a: &Achsen, pos: Pos2, dynamisch: bool) -> Option<u8> {
    let f = gueltig(a.f_von(pos.x).clamp(eq_param::FREQ_MIN, eq_param::FREQ_MAX), 3);
    let skal = e.skalierung;
    let platz = e.band_anlegen(f)?;
    let b = e.band_mut(platz)?;
    b.typ = art_fuer(f);
    if b.typ.hat_flanke() {
        b.q = soll::Q0;
    }
    if b.typ.hat_gain() {
        let db = a.db_von(pos.y).clamp(-a.bereich_db, a.bereich_db);
        b.gain_db = zehntel(if skal > 0.05 { db / skal } else { db }).clamp(-eq_param::GAIN_MAX, eq_param::GAIN_MAX);
    }
    if dynamisch && b.typ.kann_dynamik() {
        b.dynamik_db = DYNAMIK_START_DB;
    }
    Some(platz)
}

// ---------------------------------------------------------------------------
// Fenster
// ---------------------------------------------------------------------------

/// Inhalt des großen Fensters: füllt `ui.available_rect_before_wrap()`.
pub fn fenster(ui: &mut Ui, e: &mut EqEinstellung, u: &Umfeld) {
    let gesamt = ui.available_rect_before_wrap();
    ui.allocate_rect(gesamt, Sense::hover());
    ui.painter().rect_filled(gesamt, 0.0, theme::PANEL);
    let ctx = ui.ctx().clone();

    // Entf löscht das gewählte Band (nur wenn dieses Fenster die Tastatur hat)
    if super::tastatur_hier(&ctx, u.plugin_id) && !ctx.text_edit_focused() {
        let entf = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete) | i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace));
        let mut z = zustand(&ctx, u);
        if entf && let Some(p) = z.gewaehlt.take() {
            e.band_entfernen(p);
            zustand_setzen(&ctx, u, z);
        }
    }

    let dock_modus = theme::vorschlag("eq-band-leiste");
    let z_vor = zustand(&ctx, u);
    let dock_h = if dock_modus
        && let Some(platz) = z_vor.gewaehlt
        && let Some(b) = e.band(platz)
    {
        if b.dynamisch() { 10.0 + ZEILE_H + 8.0 + ZEILE_H + 10.0 } else { 10.0 + ZEILE_H + 10.0 }
    } else {
        0.0
    };
    let mut disp_r = display_flaeche(gesamt);
    if dock_h > 0.0 {
        disp_r.max.y = (disp_r.max.y - dock_h - theme::abstand::XS).max(disp_r.min.y + 80.0);
    }
    let dock_r = (dock_h > 0.0).then(|| Rect::from_min_max(pos2(gesamt.left(), disp_r.max.y + theme::abstand::M), pos2(gesamt.right(), gesamt.bottom() - FUSS_H)));
    display(ui, disp_r, e, u, true, dock_r);
    let fuss = Rect::from_min_max(pos2(gesamt.left(), gesamt.bottom() - FUSS_H), gesamt.max);
    fussleiste(ui, fuss, e, u);
}

/// Kurzfassung in der Geräte-Kette (unter dem Gerätekopf): die Kurve mit ziehbaren Punkten.
/// Doppelklick öffnet das Fenster.
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut EqEinstellung, u: &Umfeld) {
    display(ui, rect, e, u, false, None);
}

/// Vorschau der Kurve im Kanalzug des Mixers (wie in Logic). Nur zeichnen, keine Bedienung.
pub fn vorschau(p: &egui::Painter, rect: Rect, e: &EqEinstellung, umgangen: bool) {
    let rect = kurve::auf_pixel(rect, p.pixels_per_point());
    p.rect_filled(rect, theme::ecke_m(), theme::WELL);
    let a = Achsen::neu(rect, 20.0, 20_000.0, e.bereich_db, 4.0, 4.0);
    let p = p.with_clip_rect(rect.intersect(p.clip_rect()));
    kurve::raster(&p, &a, RasterArt::Null);
    let zusatz: Vec<f64> = e.baender.iter().filter(|b| b.an).map(|b| b.frequenz).collect();
    let f = kurve::stuetzen(&a, 1.0, &zusatz);
    let db: Vec<f32> = f.iter().map(|f| soll::gesamt_db(e, *f) as f32).collect();
    let punkte = kurve::punkte(&a, &f, &db);
    let farbe = if umgangen { theme::T_3 } else { theme::T };
    kurve::flaeche(&p, &punkte, a.y_von(0.0), kurve::mit_deckkraft(farbe, if umgangen { 0.08 } else { 0.14 }));
    kurve::linie(&p, &punkte, 1.2, farbe);
}

// ---------------------------------------------------------------------------
// Display: Raster, Analyzer, Kurven, Punkte
// ---------------------------------------------------------------------------

/// Lage des Punkts eines Bands.
fn punkt_lage(a: &Achsen, g: &EqEinstellung, b: &EqBand) -> Pos2 {
    let db = if b.typ.hat_gain() { soll::band_gain(g, b) } else { 0.0 };
    pos2(a.x_von(b.frequenz), a.y_von(db).clamp(a.oben, a.unten))
}

fn display(ui: &mut Ui, rect: Rect, e: &mut EqEinstellung, u: &Umfeld, gross: bool, dock_r: Option<Rect>) {
    let ctx = ui.ctx().clone();
    let ppp = ui.pixels_per_point();
    let rect = kurve::auf_pixel(rect, ppp);
    let a = if gross { achsen_gross(rect, e.bereich_db) } else { achsen_klein(rect, e.bereich_db) };
    let did = Id::unique(("osynth-eq-display", u.plugin_id, gross));
    let mut z = zustand(&ctx, u);
    if z.gewaehlt.is_some_and(|p| e.band(p).is_none()) {
        z.gewaehlt = None;
    }

    // --- Fläche: Doppelklick legt an (groß) bzw. öffnet das Fenster (klein), Klick wählt ab
    let hinter = ui.interact(rect, did, Sense::click());
    hinter.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, if gross { "Kanal-EQ Display" } else { "Kanal-EQ Kurve" }));
    let p = kurve::beschnitten(ui, rect);
    p.rect_filled(rect, theme::ecke_m(), theme::WELL);
    kurve::raster(&p, &a, if gross { RasterArt::Voll } else { RasterArt::Klein });
    if gross {
        analyzer(ui, &p, rect, e, u);
    }

    // --- Kurven aus den gezeigten Werten
    let g = gezeigt(&ctx, u, e);
    let dyn_jetzt = |b: &EqBand| -> f64 {
        match u.geteilt {
            Some(t) if b.dynamisch() => t.anzeige.band_dyn_db[b.platz as usize % t.anzeige.band_dyn_db.len()].lesen() as f64,
            _ => 0.0,
        }
    };
    let zusatz: Vec<f64> = g.baender.iter().map(|b| b.frequenz).collect();
    let fr = kurve::stuetzen(&a, 1.0, &zusatz);
    let mut summe = vec![0.0f32; fr.len()];
    let y0 = a.y_von(0.0);
    let dimm = if u.umgangen { 0.45 } else { 1.0 };
    let mut bewegt = false;
    for b in &g.baender {
        let dj = dyn_jetzt(b);
        bewegt |= dj.abs() > 0.02;
        let gain = soll::band_gain(&g, b);
        let db: Vec<f32> = fr.iter().map(|f| soll::band_db(b, gain, *f) as f32).collect();
        let farbe = bandfarbe(b.platz);
        let sel = z.gewaehlt == Some(b.platz);
        if b.an {
            if dj == 0.0 {
                for (s, d) in summe.iter_mut().zip(&db) {
                    *s += *d;
                }
            } else {
                for (s, f) in summe.iter_mut().zip(&fr) {
                    *s += soll::band_db(b, gain + dj, *f) as f32;
                }
            }
            let punkte = kurve::punkte(&a, &fr, &db);
            kurve::flaeche(&p, &punkte, y0, kurve::mit_deckkraft(farbe, dimm * if sel { 0.26 } else { 0.13 }));
            kurve::linie_abseits(&p, &punkte, y0, 0.6, 1.0, kurve::mit_deckkraft(farbe, dimm * if sel { 0.95 } else { 0.5 }));
        } else {
            kurve::linie_abseits(&p, &kurve::punkte(&a, &fr, &db), y0, 0.6, 1.0, kurve::mit_deckkraft(farbe, 0.22));
        }
    }
    let summe_punkte = kurve::punkte(&a, &fr, &summe);
    kurve::linie(&p, &summe_punkte, if gross { 1.8 } else { 1.4 }, if u.umgangen { theme::T_3 } else { theme::T_HI });

    if gross && e.baender.is_empty() {
        p.text(pos2(rect.center().x, a.y_von(0.0) + 26.0), Align2::CENTER_CENTER, "Doppelklick legt ein Band an", theme::schrift(theme::FS_TEXT), theme::T_3);
    }

    // --- Punkte (das gewählte Band zuletzt, damit es oben liegt)
    let radius = if gross { 9.0 } else { 6.5 };
    let mut reihenfolge: Vec<u8> = g.baender.iter().map(|b| b.platz).collect();
    if let Some(s) = z.gewaehlt {
        reihenfolge.retain(|p| *p != s);
        reihenfolge.push(s);
    }
    let mods = ui.input(|i| i.modifiers);
    let mut tat: Option<Tat> = None;
    let mut karte_punkt = None;
    for platz in reihenfolge {
        let Some(b) = g.band(platz).cloned() else { continue };
        let farbe = bandfarbe(platz);
        let lage = punkt_lage(&a, &g, &b);
        let sel = z.gewaehlt == Some(platz);
        if sel {
            karte_punkt = Some(lage);
        }

        // Marke des Dynamik-Bereichs und Gain im Augenblick
        let mut marke_resp = None;
        if b.dynamisch() && b.an {
            let ziel_y = a.y_von(soll::band_gain(&g, &b) + b.dynamik_db).clamp(a.oben, a.unten);
            let mf = kurve::mit_deckkraft(farbe, dimm);
            p.line_segment([lage, pos2(lage.x, ziel_y)], Stroke::new(1.5, mf));
            p.line_segment([pos2(lage.x - 6.0, ziel_y), pos2(lage.x + 6.0, ziel_y)], Stroke::new(2.0, mf));
            let jetzt_y = a.y_von(soll::band_gain(&g, &b) + dyn_jetzt(&b)).clamp(a.oben, a.unten);
            if (jetzt_y - lage.y).abs() > 0.5 {
                p.circle_filled(pos2(lage.x, jetzt_y), 3.0, theme::T_HI);
            }
            if gross && (ziel_y - lage.y).abs() > radius + 4.0 {
                let mr = ui.interact(Rect::from_center_size(pos2(lage.x, ziel_y), vec2(18.0, 12.0)), did.with(("marke", platz)), Sense::drag());
                let name = format!("Band {} Dynamik-Bereich", platz + 1);
                mr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, &name));
                marke_resp = Some(mr);
            }
        }

        let pr = ui.interact(Rect::from_center_size(lage, vec2(2.0 * radius + 4.0, 2.0 * radius + 4.0)), did.with(("punkt", platz)), Sense::click_and_drag());
        let name = format!("Band {}", platz + 1);
        pr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, &name));
        let aktiv = pr.hovered() || pr.dragged();
        // zeichnen
        let r = if aktiv { radius + 1.0 } else { radius };
        if b.an {
            p.circle_filled(lage, r, kurve::mit_deckkraft(farbe, dimm));
        } else {
            p.circle_filled(lage, r, theme::WELL);
            p.circle_stroke(lage, r - 0.75, Stroke::new(1.5, kurve::mit_deckkraft(farbe, 0.6)));
        }
        if sel {
            p.circle_stroke(lage, r + 2.5, Stroke::new(1.5, theme::T_HI));
        }
        let ziffer = theme::schrift_semibold(if gross { theme::FS_KLEIN } else { theme::FS_MIKRO });
        p.text(lage, Align2::CENTER_CENTER, format!("{}", platz + 1), ziffer, if b.an { theme::MAKRO_TEXT } else { kurve::mit_deckkraft(farbe, 0.8) });
        if b.kanal != EqKanal::Stereo && gross {
            let k = &b.kanal.name()[..1];
            p.text(lage + vec2(r + theme::abstand::XS, -r), Align2::LEFT_CENTER, k, theme::schrift_semibold(theme::FS_MIKRO), kurve::mit_deckkraft(farbe, dimm));
        }
        if aktiv {
            ctx.set_cursor_icon(if pr.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }

        // --- bedienen
        if pr.drag_started() || marke_resp.as_ref().is_some_and(|m| m.drag_started()) {
            let marke = !pr.drag_started();
            let druck = ui.input(|i| i.pointer.press_origin()).unwrap_or(lage);
            let jetzt = ui.input(|i| i.pointer.interact_pos()).unwrap_or(druck);
            let anfang = if marke { pos2(lage.x, a.y_von(soll::band_gain(&g, &b) + b.dynamik_db)) } else { lage };
            z.gewaehlt = Some(platz);
            z.zieh = Some(Zieh { platz, art: if marke { ZiehArt::Dynamik } else { ZiehArt::Punkt }, roh: anfang, start: anfang, q0: b.q, nur_waagerecht: None });
            // der Weg bis zum Erkennen des Ziehens zählt mit, sonst hinkt der Punkt der Maus nach
            let vor = jetzt - druck - pr.drag_delta() - marke_resp.as_ref().map(|m| m.drag_delta()).unwrap_or_default();
            if let Some(zi) = &mut z.zieh {
                zi.roh += vor;
            }
        }
        let zieht = pr.dragged() || marke_resp.as_ref().is_some_and(|m| m.dragged());
        if zieht && let Some(mut zi) = z.zieh.filter(|zi| zi.platz == platz) {
            let delta = pr.drag_delta() + marke_resp.as_ref().map(|m| m.drag_delta()).unwrap_or_default();
            zi.roh += delta * if mods.shift { 0.2 } else { 1.0 };
            let weg = zi.roh - zi.start;
            if mods.alt && zi.nur_waagerecht.is_none() && weg.length() > 4.0 {
                zi.nur_waagerecht = Some(weg.x.abs() >= weg.y.abs());
            }
            if !mods.alt {
                zi.nur_waagerecht = None;
            }
            let skal = g.skalierung;
            let resp = marke_resp.as_ref().filter(|m| m.dragged()).unwrap_or(&pr);
            match zi.art {
                ZiehArt::Dynamik => {
                    let ziel = a.db_von(zi.roh.y.clamp(a.oben, a.unten));
                    aendern(&ctx, e, u, resp, eq_param::band(platz, eq_param::DYNAMIK), zehntel(ziel - soll::band_gain(&g, &b)));
                }
                ZiehArt::Punkt => {
                    let waagerecht = zi.nur_waagerecht != Some(false) && !mods.command;
                    let senkrecht = zi.nur_waagerecht != Some(true);
                    if waagerecht {
                        let f = a.f_von(zi.roh.x.clamp(rect.left(), rect.right().max(rect.left())));
                        aendern(&ctx, e, u, resp, eq_param::band(platz, eq_param::FREQUENZ), gueltig(f, if mods.shift { 4 } else { 3 }));
                    }
                    if senkrecht && (mods.command || !b.typ.hat_gain()) {
                        // Q: 40 Punkte nach oben verdoppeln
                        let q = zi.q0 * 2f64.powf(((zi.start.y - zi.roh.y) / 40.0) as f64);
                        aendern(&ctx, e, u, resp, eq_param::band(platz, eq_param::Q), gueltig(q, 3));
                    } else if senkrecht && skal > 0.05 {
                        let db = a.db_von(zi.roh.y.clamp(a.oben, a.unten));
                        aendern(&ctx, e, u, resp, eq_param::band(platz, eq_param::GAIN), zehntel(db / skal));
                    }
                }
            }
            z.zieh = Some(zi);
        }
        if pr.drag_stopped() || marke_resp.as_ref().is_some_and(|m| m.drag_stopped()) {
            z.zieh = None;
        }
        if pr.clicked() {
            if mods.alt {
                aendern(&ctx, e, u, &pr, eq_param::band(platz, eq_param::AN), if b.an { 0.0 } else { 1.0 });
            } else {
                z.gewaehlt = Some(platz);
            }
        }
        if pr.double_clicked() {
            z.gewaehlt = Some(platz);
            if gross {
                let fid = eq_param::band(platz, eq_param::FREQUENZ);
                bedien::eingabe_starten(&ctx, feld_id(u, eq_param::FREQUENZ), &bedien::eingabe_text(b.frequenz, &eq_param::bereich(fid).expect("Frequenz")));
            } else {
                super::oeffnen(&ctx, u.plugin_id);
            }
        }
        let rasten = widgets::mausrad(ui, &pr) as f64;
        if rasten != 0.0 {
            let fein = mods.shift;
            if mods.command && b.typ.hat_gain() {
                aendern(&ctx, e, u, &pr, eq_param::band(platz, eq_param::GAIN), zehntel(b.gain_db + rasten * if fein { 0.1 } else { 0.5 }));
            } else if mods.alt && b.typ.kann_dynamik() {
                aendern(&ctx, e, u, &pr, eq_param::band(platz, eq_param::DYNAMIK), zehntel(b.dynamik_db + rasten * if fein { 0.1 } else { 0.5 }));
            } else if matches!(b.typ, EqTyp::Hochpass | EqTyp::Tiefpass) && !mods.command && !mods.alt {
                let i = EQ_FLANKEN.iter().position(|f| *f == b.flanke).unwrap_or(1) as f64;
                aendern(&ctx, e, u, &pr, eq_param::band(platz, eq_param::FLANKE), i + rasten.signum());
            } else if !mods.command && !mods.alt {
                let q = b.q * 2f64.powf(rasten * if fein { 0.025 } else { 0.125 });
                aendern(&ctx, e, u, &pr, eq_param::band(platz, eq_param::Q), gueltig(q, 3));
            }
        }
        let tipp = format!("Band {} · {}", platz + 1, b.typ.name());
        let pr = if pr.dragged() { pr } else { pr.on_hover_text(tipp) };
        pr.context_menu(|ui| {
            if let Some(t) = band_menue(ui, &b) {
                tat = Some(t);
            }
        });
        if let Some(t) = tat.take() {
            match t {
                Tat::Art(typ) => art_setzen(&ctx, e, u, &pr, platz, typ),
                Tat::Param(k, w) => aendern(&ctx, e, u, &pr, eq_param::band(platz, k), w),
                Tat::Loeschen => {
                    e.band_entfernen(platz);
                    if z.gewaehlt == Some(platz) {
                        z.gewaehlt = None;
                    }
                }
            }
        }
    }

    if hinter.double_clicked() {
        if gross {
            if let Some(pos) = hinter.interact_pointer_pos()
                && let Some(platz) = band_anlegen(e, &a, pos, mods.alt)
            {
                z.gewaehlt = Some(platz);
            }
        } else {
            super::oeffnen(&ctx, u.plugin_id);
        }
    } else if hinter.clicked() {
        z.gewaehlt = None;
    }
    if bewegt {
        ctx.request_repaint();
    }
    zustand_setzen(&ctx, u, z.clone());

    // --- Band-Bedienfeld: schwebt über dem Display (Standard) oder fest angedockt (`eq-band-leiste`)
    if gross
        && let Some(platz) = z.gewaehlt
        && let Some(lage) = karte_punkt
        && e.band(platz).is_some()
    {
        bandkarte(ui, rect, &a, e, u, platz, lage, dock_r);
    }
}

enum Tat {
    Art(EqTyp),
    /// Parameter im Band (`eq_param::…`), natürlicher Wert
    Param(u32, f64),
    Loeschen,
}

/// Rechtsklick auf einen Punkt.
fn band_menue(ui: &mut Ui, b: &EqBand) -> Option<Tat> {
    let mut tat = None;
    malen::menue_buendig(ui);
    ui.menu_button("Art", |ui| {
        malen::menue_buendig(ui);
        for t in EqTyp::ALLE {
            if malen::menue_eintrag(ui, t.name(), if b.typ == t { malen::HAKEN } else { "" }, true).clicked() {
                tat = Some(Tat::Art(t));
                ui.close();
            }
        }
    });
    if b.typ.hat_flanke() {
        ui.menu_button("Flanke", |ui| {
            malen::menue_buendig(ui);
            for (i, f) in EQ_FLANKEN.iter().enumerate() {
                if malen::menue_eintrag(ui, &format!("{f} dB/Okt"), if b.flanke == *f { malen::HAKEN } else { "" }, true).clicked() {
                    tat = Some(Tat::Param(eq_param::FLANKE, i as f64));
                    ui.close();
                }
            }
        });
    }
    ui.menu_button("Kanal", |ui| {
        malen::menue_buendig(ui);
        for (i, k) in EqKanal::ALLE.iter().enumerate() {
            if malen::menue_eintrag(ui, k.name(), if b.kanal == *k { malen::HAKEN } else { "" }, true).clicked() {
                tat = Some(Tat::Param(eq_param::KANAL, i as f64));
                ui.close();
            }
        }
    });
    malen::menue_trenner(ui);
    if b.typ.kann_dynamik() {
        let text = if b.dynamisch() { "Statisch machen" } else { "Dynamisch machen" };
        if malen::menue_eintrag(ui, text, "", true).clicked() {
            tat = Some(Tat::Param(eq_param::DYNAMIK, if b.dynamisch() { 0.0 } else { DYNAMIK_START_DB }));
            ui.close();
        }
    }
    if malen::menue_eintrag(ui, "Eingeschaltet", if b.an { malen::HAKEN } else { "" }, true).clicked() {
        tat = Some(Tat::Param(eq_param::AN, (!b.an) as u8 as f64));
        ui.close();
    }
    malen::menue_trenner(ui);
    if malen::menue_eintrag(ui, "Löschen", "", true).clicked() {
        tat = Some(Tat::Loeschen);
        ui.close();
    }
    tat
}

// ---------------------------------------------------------------------------
// Analyzer
// ---------------------------------------------------------------------------

struct Analyzer {
    spektren: [Spektrum; 3],
    bild: u64,
}

fn analyzer(ui: &Ui, p: &egui::Painter, rect: Rect, e: &EqEinstellung, u: &Umfeld) {
    let Some(t) = u.geteilt else { return };
    let sr = t.anzeige.abtastrate.load(Ordering::Relaxed) as f32;
    if sr <= 0.0 {
        return;
    }
    let ctx = ui.ctx();
    let aid = Id::unique(("osynth-eq-analyzer", u.plugin_id));
    let zeiger: Arc<Mutex<Analyzer>> = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(aid, || Arc::new(Mutex::new(Analyzer { spektren: [Spektrum::neu(8192), Spektrum::neu(8192), Spektrum::neu(8192)], bild: u64::MAX }))).clone()
    });
    let Ok(mut an) = zeiger.lock() else { return };
    let an_schalter = [e.analyzer.vor, e.analyzer.nach, e.analyzer.sidechain && t.anzeige.sidechain_da.load(Ordering::Relaxed)];
    let orte = [AbgriffOrt::Vor, AbgriffOrt::Nach, AbgriffOrt::Sidechain];
    let bild = ctx.cumulative_frame_nr();
    let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
    let mut lebt = false;
    if an.bild != bild {
        an.bild = bild;
        for i in 0..3 {
            if an_schalter[i] {
                lebt |= an.spektren[i].aktualisieren(t.anzeige.abgriff(orte[i]), sr, dt);
            }
        }
    }
    // je zwei Punkte eine Stütze: der lauteste Bin der Spalte, danach über die Spalten geglättet
    let n = (rect.width() / 2.0).ceil().max(2.0) as usize;
    let f_von = |x: f32| (eq_param::FREQ_MIN * (eq_param::FREQ_MAX / eq_param::FREQ_MIN).powf(((x - rect.left()) / rect.width()) as f64)) as f32;
    let y_von = |db: f32| rect.top() + rect.height() * ((ANALYZER_OBEN_DB - db) / (ANALYZER_OBEN_DB - ANALYZER_UNTEN_DB)).clamp(-0.1, 1.0);
    let dimm = if u.umgangen { 0.5 } else { 1.0 };
    for i in 0..3 {
        if !an_schalter[i] {
            continue;
        }
        let sp = &an.spektren[i];
        let roh: Vec<f32> = (0..=n)
            .map(|k| {
                let x = rect.left() + rect.width() * k as f32 / n as f32;
                sp.db_bereich(f_von(x - 1.0), f_von(x + 1.0))
            })
            .collect();
        let db = kurve::glaetten(&roh, 3);
        if db.iter().all(|d| *d <= ANALYZER_UNTEN_DB + 0.5) {
            continue;
        }
        lebt = true;
        let punkte: Vec<Pos2> = db.iter().enumerate().map(|(k, d)| pos2(rect.left() + rect.width() * k as f32 / n as f32, y_von(*d))).collect();
        match orte[i] {
            AbgriffOrt::Vor => kurve::flaeche(p, &punkte, rect.bottom(), kurve::mit_deckkraft(theme::WEISS, 0.035 * dimm)),
            AbgriffOrt::Nach => {
                kurve::flaeche(p, &punkte, rect.bottom(), kurve::mit_deckkraft(theme::WEISS, 0.04 * dimm));
                kurve::linie(p, &punkte, 1.0, kurve::mit_deckkraft(theme::WEISS, 0.26 * dimm));
            }
            AbgriffOrt::Sidechain => kurve::linie(p, &punkte, 1.2, kurve::mit_deckkraft(theme::EQ_SIDECHAIN, 0.9 * dimm)),
        }
    }
    if lebt {
        ctx.request_repaint();
    }
}

// ---------------------------------------------------------------------------
// Band-Bedienfeld
// ---------------------------------------------------------------------------

fn karte_id(u: &Umfeld) -> Id {
    Id::unique(("osynth-eq-karte", u.plugin_id))
}

/// ID des Zahlenfelds eines Band-Parameters im Bedienfeld (für Doppelklick auf einen Punkt).
fn feld_id(u: &Umfeld, k: u32) -> Id {
    karte_id(u).with(("regler", k)).with("zahl")
}

const ART_B: f32 = 104.0;
const FLANKE_B: f32 = 96.0;
const KANAL_B: f32 = 80.0;
const REGLER_B: f32 = 96.0;
const Q_B: f32 = 84.0;
const DYN_B: f32 = 70.0;
const QUELLE_B: f32 = 178.0;
const ZEILE_H: f32 = bedien::REGLER_H;

/// Breite der oberen Zeile des Bedienfelds für diese Art.
fn karte_breite(typ: EqTyp, dynamisch: bool) -> f32 {
    let mut b = 10.0 + 24.0 + 6.0 + 18.0 + 10.0 + ART_B + 6.0 + KANAL_B + 12.0 + 12.0 + REGLER_B + 4.0 + Q_B + 12.0 + 24.0 + 10.0;
    if typ.hat_flanke() {
        b += FLANKE_B + 6.0;
    }
    if typ.hat_gain() {
        b += REGLER_B + 4.0;
    }
    if typ.kann_dynamik() {
        b += DYN_B + 6.0;
    }
    let unten = 10.0 + 58.0 + REGLER_B + 4.0 + REGLER_B + 2.0 + 44.0 + 12.0 + REGLER_B + 4.0 + REGLER_B + 10.0 + QUELLE_B + 10.0;
    if dynamisch { b.max(unten) } else { b }
}

#[allow(clippy::too_many_arguments)]
fn bandkarte(ui: &mut Ui, display: Rect, a: &Achsen, e: &mut EqEinstellung, u: &Umfeld, platz: u8, punkt: Pos2, dock_r: Option<Rect>) {
    use eq_param::*;
    let ctx = ui.ctx().clone();
    let Some(b) = e.band(platz).cloned() else { return };
    let dynamisch = b.dynamisch();
    let hoehe = if dynamisch { 10.0 + ZEILE_H + 8.0 + ZEILE_H + 10.0 } else { 10.0 + ZEILE_H + 10.0 };
    let (karte, angedockt) = if let Some(dr) = dock_r {
        let breite = karte_breite(b.typ, dynamisch).min(dr.width() - 2.0 * theme::abstand::M);
        let x = dr.center().x - breite / 2.0;
        (kurve::auf_pixel(Rect::from_min_size(pos2(x, dr.top()), vec2(breite, dr.height().min(hoehe))), ui.pixels_per_point()), true)
    } else {
        // unten im Display, unter dem Punkt; lässt unten die Frequenz- und rechts die dB-Skala frei
        let breite = karte_breite(b.typ, dynamisch).min(display.width() - 40.0);
        let x_links = display.left() + theme::abstand::M;
        let x_rechts = (display.right() - 32.0 - breite).max(x_links);
        let x = (punkt.x - breite / 2.0).clamp(x_links, x_rechts);
        let unten = (a.unten + theme::abstand::M).min(display.bottom() - 22.0);
        let y = if punkt.y > unten - hoehe - 22.0 { display.top() + theme::abstand::M } else { unten - hoehe };
        (kurve::auf_pixel(Rect::from_min_size(pos2(x, y), vec2(breite, hoehe)), ui.pixels_per_point()), false)
    };
    let kid = karte_id(u);
    // die Karte fängt Klicks ab, damit darunter nichts ausgewählt oder angelegt wird
    ui.interact(karte, kid, Sense::click());
    let p = ui.painter().clone();
    if let Some(dr) = dock_r {
        p.rect_filled(dr, 0.0, theme::HEAD);
        widgets::linie_h(&p, dr.left(), dr.right(), dr.top() + widgets::linienbreite(ui.pixels_per_point()) / 2.0, theme::LINE);
    } else {
        p.rect_filled(karte, theme::ecke_l(), theme::HEAD);
        malen::rahmen(&p, karte, theme::RADIUS_L, theme::FENSTER_RAND);
    }
    let _ = angedockt;
    let farbe = bandfarbe(platz);
    let zeile = Rect::from_min_size(pos2(karte.left(), karte.top() + 10.0), vec2(karte.width(), ZEILE_H));
    let cy = zeile.center().y;
    let feld = |x: f32, b: f32| Rect::from_min_size(pos2(x, cy - bedien::FELD_H / 2.0), vec2(b, bedien::FELD_H));
    let mut x = karte.left() + 10.0;

    // Ein/Aus
    let r = Rect::from_center_size(pos2(x + 12.0, cy), vec2(24.0, 24.0));
    let hilfe = if b.an { "Band ausschalten" } else { "Band einschalten" };
    let an = bedien::zeichen_knopf(ui, r, kid.with("an"), Zeichen::Power, hilfe, if b.an { theme::AKZENT } else { theme::T_3 });
    if an.clicked() {
        aendern(&ctx, e, u, &an, band(platz, AN), if b.an { 0.0 } else { 1.0 });
    }
    x += 24.0 + 6.0;
    // Nummer in Bandfarbe
    p.circle_filled(pos2(x + 9.0, cy), 9.0, farbe);
    p.text(pos2(x + 9.0, cy), Align2::CENTER_CENTER, format!("{}", platz + 1), theme::schrift_semibold(theme::FS_KLEIN), theme::MAKRO_TEXT);
    x += 18.0 + 10.0;
    // Art, Flanke, Kanal
    let ar = ui.interact(feld(x, ART_B), kid.with("art-naht"), Sense::hover());
    if let Some(i) = bedien::auswahl(ui, feld(x, ART_B), kid.with("art"), "Art", &EqTyp::NAMEN, b.typ as usize) {
        art_setzen(&ctx, e, u, &ar, platz, EqTyp::aus_index(i));
    }
    x += ART_B + 6.0;
    if b.typ.hat_flanke() {
        let namen: Vec<String> = EQ_FLANKEN.iter().map(|f| format!("{f} dB/Okt")).collect();
        let namen: Vec<&str> = namen.iter().map(String::as_str).collect();
        let i = EQ_FLANKEN.iter().position(|f| *f == b.flanke).unwrap_or(1);
        if let Some(i) = bedien::auswahl(ui, feld(x, FLANKE_B), kid.with("flanke"), "Flanke", &namen, i) {
            aendern(&ctx, e, u, &ar, band(platz, FLANKE), i as f64);
        }
        x += FLANKE_B + 6.0;
    }
    if let Some(i) = bedien::auswahl(ui, feld(x, KANAL_B), kid.with("kanal"), "Kanal", &EqKanal::NAMEN, b.kanal as usize) {
        aendern(&ctx, e, u, &ar, band(platz, KANAL), i as f64);
    }
    x += KANAL_B + 12.0;
    bedien::trenner(ui, x, zeile.top() + 4.0, zeile.bottom() - 4.0);
    x += 12.0;

    // Frequenz, Gain, Q; Tab im Zahlenfeld geht reihum zum nächsten
    let regler = |ui: &mut Ui, e: &mut EqEinstellung, x: f32, breite: f32, zeile: Rect, k: u32, name: &str, zweipolig: bool, gedimmt: bool, ersatz: Option<&str>| -> bool {
        let pid = band(platz, k);
        let hilfe = eq_param::name(pid).unwrap_or_default();
        let d = ReglerDaten {
            plugin_id: u.plugin_id,
            param_id: pid,
            name,
            hilfe: &hilfe,
            bereich: eq_param::bereich(pid).expect("Band-Parameter"),
            modell: lesen(e, pid),
            farbe,
            zweipolig,
            gedimmt,
            ersatz,
        };
        let ra = bedien::regler(ui, Rect::from_min_size(pos2(x, zeile.top()), vec2(breite, ZEILE_H)), kid.with(("regler", k)), &d);
        if let Some(w) = ra.neu {
            setzen(e, pid, w);
        }
        ra.tab
    };
    let eingabe = |e: &EqEinstellung, k: u32| {
        let pid = band(platz, k);
        bedien::eingabe_starten(&ctx, feld_id(u, k), &bedien::eingabe_text(lesen(e, pid), &eq_param::bereich(pid).expect("Band-Parameter")));
    };
    let mut kette: Vec<(u32, &str, f32)> = vec![(FREQUENZ, "Frequenz", REGLER_B)];
    if b.typ.hat_gain() {
        kette.push((GAIN, "Gain", REGLER_B));
    }
    kette.push((Q, "Q", Q_B));
    for i in 0..kette.len() {
        let (k, name, breite) = kette[i];
        // bei 6 dB/Okt wirkt Q nicht (Filter erster Ordnung)
        let gedimmt = k == Q && b.typ.hat_flanke() && b.flanke == 6;
        if regler(ui, e, x, breite, zeile, k, name, k == GAIN, gedimmt, None) {
            eingabe(e, kette[(i + 1) % kette.len()].0);
        }
        x += breite + 4.0;
    }

    // rechts: Dynamik, Löschen
    let mut xr = karte.right() - 10.0 - 24.0;
    let lr = Rect::from_center_size(pos2(xr + 12.0, cy), vec2(24.0, 24.0));
    let loeschen = bedien::zeichen_knopf(ui, lr, kid.with("loeschen"), Zeichen::Kreuz, "Band löschen", theme::T_2).clicked();
    if b.typ.kann_dynamik() {
        xr -= 6.0 + DYN_B;
        let dr = bedien::schalter(ui, feld(xr, DYN_B), kid.with("dyn"), "Dynamik", "Band dynamisch", dynamisch);
        if dr.clicked() {
            aendern(&ctx, e, u, &dr, band(platz, DYNAMIK), if dynamisch { 0.0 } else { DYNAMIK_START_DB });
        }
        dr.on_hover_text(if dynamisch { "Dynamik ausschalten: Das Band wird wieder statisch" } else { "Der Gain des Bands folgt dem Pegel" });
    }

    // untere Zeile: Dynamik
    if dynamisch {
        let z2 = Rect::from_min_size(pos2(karte.left(), zeile.bottom() + 8.0), vec2(karte.width(), ZEILE_H));
        let cy2 = z2.center().y;
        widgets::linie_h(&p, karte.left() + 10.0, karte.right() - 10.0, zeile.bottom() + 4.0, theme::HAIR);
        let mut x = karte.left() + 10.0;
        p.text(pos2(x, cy2), Align2::LEFT_CENTER, "Dynamik", theme::schrift(theme::FS_NEBEN), theme::T_2);
        x += 58.0;
        regler(ui, e, x, REGLER_B, z2, DYNAMIK, "Bereich", true, false, None);
        x += REGLER_B + 4.0;
        regler(ui, e, x, REGLER_B, z2, SCHWELLE, "Schwelle", false, b.schwelle_auto, b.schwelle_auto.then_some("Auto"));
        x += REGLER_B + 2.0;
        let ar2 = bedien::schalter(ui, Rect::from_min_size(pos2(x, cy2 - bedien::FELD_H / 2.0), vec2(44.0, bedien::FELD_H)), kid.with("auto"), "Auto", "Schwelle automatisch", b.schwelle_auto);
        if ar2.clicked() {
            aendern(&ctx, e, u, &ar2, band(platz, SCHWELLE_AUTO), if b.schwelle_auto { 0.0 } else { 1.0 });
        }
        // der Abstand kommt aus der DSP (eine Stelle, nach Gehör zu stimmen)
        ar2.on_hover_text(format!("Schwelle automatisch: {} dB unter dem Durchschnittspegel im Band", theme::zahl(osynth_geraete::eq::dynamik::AUTO_SCHWELLE_ABSTAND_DB, 0)));
        x += 44.0 + 12.0;
        regler(ui, e, x, REGLER_B, z2, ATTACK, "Attack", false, false, None);
        x += REGLER_B + 4.0;
        regler(ui, e, x, REGLER_B, z2, RELEASE, "Release", false, false, None);
        let qr = Rect::from_min_size(pos2(karte.right() - 10.0 - QUELLE_B, cy2 - bedien::FELD_H / 2.0), vec2(QUELLE_B, bedien::FELD_H));
        let quelle_resp = ui.interact(qr, kid.with("quelle-naht"), Sense::hover());
        if let Some(i) = bedien::umschalter(ui, qr, kid.with("quelle"), "Dynamik hört auf", &DynQuelle::NAMEN, b.dyn_quelle as usize) {
            aendern(&ctx, e, u, &quelle_resp, band(platz, DYN_QUELLE), i as f64);
        }
        if b.dyn_quelle == DynQuelle::Sidechain && !u.sidechain_gewaehlt {
            quelle_resp.on_hover_text("Am Gerät ist keine Sidechain-Quelle gewählt (Feld „Sidechain“ oben): Das Band hört auf das eigene Signal.");
        }
    }

    if loeschen {
        e.band_entfernen(platz);
        let mut z = zustand(&ctx, u);
        z.gewaehlt = None;
        zustand_setzen(&ctx, u, z);
    }
}

// ---------------------------------------------------------------------------
// Fußleiste
// ---------------------------------------------------------------------------

fn fussleiste(ui: &mut Ui, rect: Rect, e: &mut EqEinstellung, u: &Umfeld) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    p.rect_filled(rect, 0.0, theme::HEAD);
    widgets::linie_h(&p, rect.left(), rect.right(), rect.top() + widgets::linienbreite(ui.pixels_per_point()) / 2.0, theme::LINE);
    let fid = Id::unique(("osynth-eq-fuss", u.plugin_id));
    let cy = rect.center().y;
    let feld = |x: f32, b: f32| Rect::from_min_size(pos2(x, cy - bedien::FELD_H / 2.0), vec2(b, bedien::FELD_H));
    let zeile = Rect::from_min_size(pos2(rect.left(), cy - ZEILE_H / 2.0), vec2(rect.width(), ZEILE_H));
    let mut x = rect.left() + 14.0;

    // Analyzer: Vor, Nach, Sidechain
    let b = p.text(pos2(x, cy), Align2::LEFT_CENTER, "Analyzer", theme::schrift(theme::FS_NEBEN), theme::T_2).width();
    x += b + theme::abstand::M;
    let schalter: [(&str, &str, f32, bool); 3] = [
        ("Vor", "Analyzer: Spektrum vor dem EQ", 40.0, e.analyzer.vor),
        ("Nach", "Analyzer: Spektrum nach dem EQ", 46.0, e.analyzer.nach),
        ("Sidechain", "Analyzer: Spektrum der Sidechain", 74.0, e.analyzer.sidechain),
    ];
    for (i, (text, hilfe, breite, an)) in schalter.into_iter().enumerate() {
        let r = bedien::schalter(ui, feld(x, breite), fid.with(("analyzer", i)), text, hilfe, an);
        if r.clicked() {
            match i {
                0 => e.analyzer.vor = !an,
                1 => e.analyzer.nach = !an,
                _ => e.analyzer.sidechain = !an,
            }
        }
        if i == 2 && !u.sidechain_gewaehlt {
            r.on_hover_text("Zeigt das Spektrum der Sidechain, sobald oben im Feld „Sidechain“ eine Quelle gewählt ist");
        } else {
            r.on_hover_text(hilfe);
        }
        x += breite + theme::abstand::XS;
    }
    x += theme::abstand::M;
    bedien::trenner(ui, x, zeile.top() + theme::abstand::XS, zeile.bottom() - theme::abstand::XS);
    x += theme::abstand::L;

    // Anzeigebereich
    let b = p.text(pos2(x, cy), Align2::LEFT_CENTER, "Bereich", theme::schrift(theme::FS_NEBEN), theme::T_2).width();
    x += b + theme::abstand::M;
    let i = BEREICHE.iter().position(|v| *v == e.bereich_db).unwrap_or(2);
    if let Some(i) = bedien::auswahl(ui, feld(x, 84.0), fid.with("bereich"), "Anzeigebereich", &BEREICH_NAMEN, i) {
        e.bereich_db = BEREICHE[i];
    }
    x += 84.0 + theme::abstand::L;
    bedien::trenner(ui, x, zeile.top() + theme::abstand::XS, zeile.bottom() - theme::abstand::XS);
    x += theme::abstand::L;

    // Gain-Skalierung
    let regler = |ui: &mut Ui, e: &mut EqEinstellung, x: f32, breite: f32, pid: u32, name: &str, zweipolig: bool| {
        let hilfe = eq_param::name(pid).unwrap_or_default();
        let d = ReglerDaten {
            plugin_id: u.plugin_id,
            param_id: pid,
            name,
            hilfe: &hilfe,
            bereich: eq_param::bereich(pid).expect("Parameter"),
            modell: lesen(e, pid),
            farbe: theme::KNOB_VALUE,
            zweipolig,
            gedimmt: false,
            ersatz: None,
        };
        let ra = bedien::regler(ui, Rect::from_min_size(pos2(x, zeile.top()), vec2(breite, ZEILE_H)), fid.with(("regler", pid)), &d);
        if let Some(w) = ra.neu {
            setzen(e, pid, w);
        }
    };
    regler(ui, e, x, 108.0, eq_param::SKALIERUNG, "Gain-Skalierung", false);

    // rechts: Ausgang und Pegel
    let pegel_b = 132.0;
    let pr = Rect::from_min_size(pos2(rect.right() - 14.0 - pegel_b, cy - 8.0), vec2(pegel_b, 16.0));
    pegel(ui, pr, fid.with("pegel"), u);
    let ax = pr.left() - 16.0 - REGLER_B;
    regler(ui, e, ax, REGLER_B, eq_param::AUSGANG, "Ausgang", true);
    let _ = ctx;
}

/// Pegelanzeige des Ausgangs: zwei Balken (links, rechts), rechts der höchste Wert (Klick setzt
/// ihn zurück). Ohne Daten aus der Engine bleibt sie leer.
fn pegel(ui: &mut Ui, rect: Rect, id: Id, u: &Umfeld) {
    let ctx = ui.ctx().clone();
    let mut z = zustand(&ctx, u);
    let bild = ctx.cumulative_frame_nr();
    if z.pegel_bild != bild {
        z.pegel_bild = bild;
        let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
        for i in 0..2 {
            let neu = u.geteilt.map(|t| widgets::lin_zu_db(t.anzeige.aus_spitze[i].tauschen(0.0))).unwrap_or(-144.0);
            z.pegel_db[i] = widgets::ruecklauf(z.pegel_db[i], neu, dt);
            z.halt[i].schritt(neu, dt);
            z.max_db = z.max_db.max(neu);
        }
    }
    let zahl_b = 38.0;
    let balken = Rect::from_min_max(rect.min, pos2(rect.right() - zahl_b - 6.0, rect.max.y));
    let p = ui.painter();
    for i in 0..2 {
        let y = balken.center().y + if i == 0 { -5.0 } else { 1.0 };
        let r = kurve::auf_pixel(Rect::from_min_size(pos2(balken.left(), y), vec2(balken.width(), 4.0)), ui.pixels_per_point());
        widgets::pegel_waagerecht(p, r, widgets::pegel_anteil(z.pegel_db[i]));
        let halt = widgets::pegel_anteil(z.halt[i].db);
        if halt > 0.0 {
            let hx = (r.left() + r.width() * halt.min(1.0)).min(r.right() - 1.0);
            p.rect_filled(Rect::from_min_size(pos2(hx, r.top()), vec2(widgets::linienbreite(ui.pixels_per_point()), r.height())), 0.0, widgets::PEGEL_SPITZE);
        }
    }
    let zr = Rect::from_min_max(pos2(rect.right() - zahl_b, rect.top()), rect.max);
    let resp = ui.interact(zr, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Spitzenwert Ausgang"));
    let max = z.max_db as f64;
    if resp.hovered() {
        p.rect_filled(zr.expand2(vec2(theme::abstand::XXS, 0.0)), theme::ecke_s(), theme::CTL_HOVER);
    }
    p.text(zr.right_center(), Align2::RIGHT_CENTER, widgets::db_zahl(max), theme::schrift(theme::FS_NEBEN), if max > 0.0 { theme::RED } else if resp.hovered() { theme::T } else { theme::T_3 });
    if resp.clicked() {
        z.max_db = -144.0;
    }
    resp.on_hover_text("Höchster Pegel am Ausgang des EQ. Klick setzt zurück.");
    if z.pegel_db.iter().any(|d| *d > -60.0) || z.halt.iter().any(|h| h.db > -60.0) {
        ctx.request_repaint();
    }
    zustand_setzen(&ctx, u, z);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn art_nach_frequenz() {
        assert_eq!(art_fuer(12.0), EqTyp::Hochpass);
        assert_eq!(art_fuer(35.0), EqTyp::TiefenRegal);
        assert_eq!(art_fuer(60.0), EqTyp::Glocke);
        assert_eq!(art_fuer(1000.0), EqTyp::Glocke);
        assert_eq!(art_fuer(14_000.0), EqTyp::HoehenRegal);
        assert_eq!(art_fuer(25_000.0), EqTyp::Tiefpass);
    }

    #[test]
    fn runden() {
        assert_eq!(gueltig(1234.5, 3), 1230.0);
        assert_eq!(gueltig(87.66, 3), 87.7);
        assert_eq!(gueltig(0.7074, 3), 0.707);
        assert_eq!(gueltig(15_555.0, 4), 15_560.0);
        assert_eq!(zehntel(-3.26), -3.3);
    }

    #[test]
    fn band_anlegen_nach_stelle() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 500.0));
        let a = achsen_gross(rect, 12.0);
        let mut e = EqEinstellung::default();
        let p = band_anlegen(&mut e, &a, pos2(a.x_von(1000.0), a.y_von(6.0)), false).unwrap();
        let b = e.band(p).unwrap();
        assert_eq!((b.typ, b.frequenz, b.gain_db, b.q), (EqTyp::Glocke, 1000.0, 6.0, 1.0));
        // ganz links: Hochpass ohne Gain, Butterworth
        let p = band_anlegen(&mut e, &a, pos2(a.x_von(15.0), a.y_von(-9.0)), false).unwrap();
        let b = e.band(p).unwrap();
        assert_eq!((b.typ, b.gain_db, b.q), (EqTyp::Hochpass, 0.0, soll::Q0));
        // Höhen-Shelf, dynamisch mit Alt; die Skalierung wird herausgerechnet
        e.skalierung = 0.5;
        let p = band_anlegen(&mut e, &a, pos2(a.x_von(15_000.0), a.y_von(3.0)), true).unwrap();
        let b = e.band(p).unwrap();
        assert_eq!((b.typ, b.gain_db, b.dynamik_db), (EqTyp::HoehenRegal, 6.0, DYNAMIK_START_DB));
        assert!(b.dynamisch());
        assert_eq!(p, 2);
    }

    #[test]
    fn modell_lesen_und_setzen() {
        let mut e = EqEinstellung::default();
        e.band_anlegen(500.0);
        setzen(&mut e, eq_param::band(0, eq_param::GAIN), 99.0);
        assert_eq!(e.baender[0].gain_db, 30.0, "auf den Bereich begrenzt");
        assert_eq!(lesen(&e, eq_param::band(0, eq_param::FREQUENZ)), 500.0);
        setzen(&mut e, eq_param::AUSGANG, -3.0);
        assert_eq!(e.ausgang_db, -3.0);
        // Breite des Bedienfelds: Shelf mit Flanke ist am breitesten und passt ins kleinste Fenster
        assert!(karte_breite(EqTyp::TiefenRegal, true) <= MINDESTGROESSE.x - 2.0 * RAND - 16.0);
        assert!(karte_breite(EqTyp::Glocke, true) >= karte_breite(EqTyp::Glocke, false));
    }
}
