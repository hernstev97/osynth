//! Das Display der Multiband-Dynamik im Aussehen des Vorbilds: grauer Verlaufshintergrund,
//! Raster, gelbe dB-Skala und graue Pegelskala, Frequenzachse, Bandstreifen mit gestrichelten
//! Grenzen, je Band Pegel- und Bereichskurve mit Fläche, gelbe Summenkurve, Analyzer,
//! Bandpunkte, die Knöpfe im überfahrenen Streifen und alle Gesten.
//!
//! Kurven werden nicht je Bild neu gerechnet: [`Kurven`] merkt sich die Stützstellen, solange
//! sich weder Einstellungen noch Fenster noch die Regelung im Augenblick ändern.
use super::logik::{self, Lage};
use super::teile::{self, Halten, Inhalt};
use super::{FANG_PX, FUSS_H, KOPF_H, KURVE, METER_B, PAL, RAND_UNTEN, SKALA_GELB, Tat, Zieh, ZiehArt, Zustand, achsen_gross, aendern, analyzer, band_anlegen_bei, band_menue, bandfarbe, display_flaeche, flanke_setzen, flanke_wirksam, gezeigt, grenze_loesen, hundertstel, kurvenfarbe, lagen_schreiben, zehntel, zustand, zustand_setzen, zwischen_teilen};
use crate::eigen::bedien;
use crate::eigen::kurve::{self, Achsen};
use crate::eigen::vorbild::{self, Symbol, deck, heller, hex, misch};
use crate::eigen::Umfeld;
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};
use osynth_geraete::multiband::geordnet;
use osynth_geraete::multiband::linear::Bandform;
use osynth_modell::{MB_BAENDER, MbBand, MbEinstellung, MbModus, ParamBereich, ParamEinheit, multiband_param as mp};
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// Aufteilung des Fensters (alle Maße in Punkten, siehe `aussehen-multiband.md`, Abschnitt 1).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Plan {
    pub gesamt: Rect,
    pub kopf: Rect,
    /// zwischen Kopf- und Fußleiste, links der Pegelanzeige
    pub display: Rect,
    pub fuss: Rect,
    /// Streifen der Pegelanzeige rechts vom Display
    pub meter: Rect,
    pub a: Achsen,
    /// y der grauen −100 dB: Unterkante des Kurvenfelds
    pub feld_unten: f32,
    pub gezoomt: bool,
}

impl Plan {
    pub fn neu(gesamt: Rect, bereich_db: f64, zoom: Option<(f64, f64)>, ppp: f32) -> Plan {
        let gesamt = kurve::auf_pixel(gesamt, ppp);
        let display = display_flaeche(gesamt);
        Plan {
            gesamt,
            kopf: Rect::from_min_max(gesamt.min, pos2(gesamt.right(), gesamt.top() + KOPF_H)),
            display,
            fuss: Rect::from_min_max(pos2(gesamt.left(), gesamt.bottom() - FUSS_H), gesamt.max),
            meter: Rect::from_min_max(pos2(gesamt.right() - METER_B, display.top()), pos2(gesamt.right(), display.bottom())),
            a: achsen_gross(display, bereich_db, zoom),
            feld_unten: display.bottom() - RAND_UNTEN,
            gezoomt: zoom.is_some(),
        }
    }

    /// x bei einem Anteil der Fensterbreite (Lagen der Kopf- und der Fußleiste)
    pub fn x(&self, anteil: f32) -> f32 {
        self.gesamt.left() + self.gesamt.width() * anteil
    }

    /// rechte Kante der gelben und der grauen Skalenzahlen
    pub fn skala_gelb(&self) -> f32 {
        self.display.right() - 28.0
    }
    pub fn skala_grau(&self) -> f32 {
        self.display.right() - 5.0
    }

    pub fn okt_je_px(&self) -> f64 {
        (self.a.f_max / self.a.f_min).log2() / self.a.rect.width().max(1.0) as f64
    }

    /// x einer Bandgrenze (Oktaven). Am Rand des Bereichs sitzt die Linie eines offenen Bands
    /// knapp innerhalb des Displays, wie im Vorbild; gezoomt an ihrer wahren Stelle.
    pub fn x_grenze(&self, okt: f64) -> f32 {
        let x = self.a.x_von(2f64.powf(okt));
        if self.gezoomt {
            x
        } else if okt <= logik::unten() + logik::GLEICH_OKT {
            self.display.left() + 3.0
        } else if okt >= logik::oben() - logik::GLEICH_OKT {
            self.display.right() - 3.0
        } else {
            x
        }
    }

    /// Streifen des Bands: bis an den Rand des Displays, wenn es dort offen ist.
    pub fn streifen(&self, b: &Lage) -> (f32, f32) {
        let x0 = if !self.gezoomt && b.von <= logik::unten() + logik::GLEICH_OKT { self.display.left() } else { self.x_grenze(b.von) };
        let x1 = if !self.gezoomt && b.bis >= logik::oben() - logik::GLEICH_OKT { self.display.right() } else { self.x_grenze(b.bis) };
        (x0, x1)
    }

    /// x des Punkts: Mitte des Bands
    pub fn x_mitte(&self, b: &Lage) -> f32 {
        self.a.x_von(2f64.powf(b.mitte()))
    }

    /// Streifen unter dem Kurvenfeld, an dem die Frequenzachse gezogen wird
    pub fn achse(&self) -> Rect {
        Rect::from_min_max(pos2(self.display.left(), self.feld_unten + 7.0), self.display.max)
    }
}

// ---------------------------------------------------------------------------
// Kurven (gemerkt)
// ---------------------------------------------------------------------------

pub(crate) struct BandKurve {
    pub platz: u8,
    /// Ausgangspegel des Bands über die Frequenz
    pub pegel: Vec<Pos2>,
    /// Pegel plus Bereich
    pub bereich: Vec<Pos2>,
}

pub(crate) struct Kurven {
    g: MbEinstellung,
    a: Achsen,
    dynamik: Vec<i32>,
    pub baender: Vec<BandKurve>,
    /// Frequenzgang im Augenblick (mit Regelung und Mix)
    pub summe: Vec<Pos2>,
}

impl Kurven {
    /// y der Summenkurve bei `x`.
    pub fn summe_y(&self, x: f32) -> Option<f32> {
        let i = self.summe.partition_point(|q| q.x < x);
        let (a, b) = (self.summe.get(i.saturating_sub(1))?, self.summe.get(i.min(self.summe.len() - 1))?);
        Some(if (b.x - a.x).abs() < 1e-3 { a.y } else { a.y + (b.y - a.y) * ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0) })
    }
}

fn kurven_rechnen(g: &MbEinstellung, a: &Achsen, dyn_db: &[f64; MB_BAENDER]) -> Kurven {
    let n = (a.rect.width() / 2.0).ceil().max(8.0) as usize;
    let xs: Vec<f32> = (0..=n).map(|i| a.rect.left() + a.rect.width() * i as f32 / n as f32).collect();
    let fs: Vec<f64> = xs.iter().map(|x| a.f_von(*x)).collect();
    let (lo, hi) = (a.rect.top() - 40.0, a.rect.bottom() + 40.0);
    let y = |db: f64| a.y_von(db).clamp(lo, hi);
    let lin = |db: f64| 10f64.powf(db / 20.0) - 1.0;
    // Formen mit den Flanken, die der Modus wirklich rechnet („Minimal“: Stufen von 12 dB/Okt)
    let ordnung = geordnet(&super::fuer_kurve(g));
    let mut baender = Vec::new();
    let mut produkt = vec![1.0f64; n + 1];
    let mut summe = vec![1.0f64; n + 1];
    for b in &g.baender {
        let Some(o) = ordnung.get(b.platz as usize).copied().flatten() else { continue };
        let form = Bandform { unten: o.bauart.unten.map(|k| (k, o.von)), oben: o.bauart.oben.map(|k| (k, o.bis)) };
        let w: Vec<f64> = fs.iter().map(|f| form.soll(*f)).collect();
        let kurve = |gain: f64| -> Vec<Pos2> { xs.iter().zip(&w).map(|(x, w)| pos2(*x, y(20.0 * (1.0 + lin(gain) * w).max(1.0e-5).log10()))).collect() };
        baender.push(BandKurve { platz: b.platz, pegel: kurve(b.pegel_db), bereich: kurve(b.pegel_db + b.bereich_db) });
        // im Augenblick: Bandpegel plus Regelung, mit Mix; ein ausgeschaltetes Band ist neutral
        let jetzt = if !b.an {
            0.0
        } else if b.stumm {
            -100.0
        } else {
            g.mix * (b.pegel_db + dyn_db[b.platz as usize % MB_BAENDER])
        };
        let l = lin(jetzt);
        for i in 0..=n {
            produkt[i] *= 1.0 + l * w[i];
            summe[i] += l * w[i];
        }
    }
    let gesamt = if g.modus == MbModus::Dynamisch { produkt } else { summe };
    let summe = xs.iter().zip(&gesamt).map(|(x, v)| pos2(*x, y(20.0 * v.max(1.0e-5).log10()))).collect();
    Kurven { g: g.clone(), a: *a, dynamik: dyn_schluessel(dyn_db), baender, summe }
}

fn dyn_schluessel(dyn_db: &[f64; MB_BAENDER]) -> Vec<i32> {
    dyn_db.iter().map(|d| (d * 20.0).round() as i32).collect()
}

pub(crate) fn kurven_holen(ctx: &egui::Context, u: &Umfeld, g: &MbEinstellung, a: &Achsen, dyn_db: &[f64; MB_BAENDER]) -> Arc<Kurven> {
    let id = Id::unique(("osynth-mb-kurven", u.plugin_id));
    if let Some(k) = ctx.data(|d| d.get_temp::<Arc<Kurven>>(id))
        && k.a == *a
        && k.dynamik == dyn_schluessel(dyn_db)
        && k.g == *g
    {
        return k;
    }
    let k = Arc::new(kurven_rechnen(g, a, dyn_db));
    ctx.data_mut(|d| d.insert_temp(id, k.clone()));
    k
}

/// Regelung im Augenblick je Platz in dB (Mittel beider Kanäle), 0 ohne Engine oder umgangen.
pub(crate) fn regelung(m: &MbEinstellung, u: &Umfeld) -> [f64; MB_BAENDER] {
    let mut d = [0.0; MB_BAENDER];
    let Some(t) = u.geteilt.filter(|_| !u.umgangen) else { return d };
    for b in m.baender.iter().filter(|b| b.an && usize::from(b.platz) < MB_BAENDER) {
        let i = usize::from(b.platz);
        let a = &t.anzeige.multiband.band[i];
        if a.aktiv.load(Ordering::Relaxed) {
            d[i] = 0.5 * (a.gain_db[0].lesen() + a.gain_db[1].lesen()) as f64;
        }
    }
    d
}

// ---------------------------------------------------------------------------
// Hintergrund, Raster, Skalen
// ---------------------------------------------------------------------------

fn hintergrund(p: &egui::Painter, plan: &Plan) {
    // rein grauer Verlauf, gemessen in Anteilen der Displayhöhe (526 Punkte bei 584)
    let d = plan.display;
    teile::verlauf_stufen(p, d, &[(0.0, PAL.grund[0]), (0.127, hex(0x313131)), (0.306, PAL.grund[1]), (0.413, hex(0x212121)), (0.508, hex(0x1a1a1a)), (0.603, PAL.grund[2]), (1.0, hex(0x141414))]);
}

/// Frequenzen mit Rasterlinie: 30 … 90, 100 … 900, 1k … 9k, 10k, 20k
fn raster_frequenzen() -> impl Iterator<Item = f64> {
    (1..=4).flat_map(|d| (1..10).map(move |k| k as f64 * 10f64.powi(d))).filter(|f| *f >= 30.0 && *f <= 20_000.0)
}

fn raster(p: &egui::Painter, plan: &Plan) {
    let a = &plan.a;
    let ppp = p.pixels_per_point();
    let mut mesh = egui::Mesh::default();
    mesh.reserve_vertices(48 * 4);
    mesh.reserve_triangles(48 * 2);
    for f in raster_frequenzen() {
        let x = a.x_von(f);
        if x > plan.display.left() && x < plan.display.right() {
            kurve::raster_vlinie(&mut mesh, ppp, x, plan.display.top(), plan.display.bottom(), PAL.raster);
        }
    }
    // waagerecht: alle Stufen der gelben Skala, darunter mit gleicher Teilung weiter
    let schritt = kurve::db_schritt(a.bereich_db);
    if a.unten > a.oben && schritt.is_finite() && schritt > 0.0 && a.bereich_db.is_finite() && a.bereich_db > 0.0 {
        let n = (a.bereich_db / schritt).floor().clamp(0.0, 64.0) as i32;
        let mut i = n;
        while i >= -128 {
            let y = a.y_von(i as f64 * schritt);
            if !y.is_finite() || y > plan.feld_unten + 1.0 {
                break;
            }
            kurve::raster_hlinie(&mut mesh, ppp, plan.display.left(), plan.display.right(), y, deck(PAL.raster, if i >= -n { 1.0 } else { 0.6 }));
            i -= 1;
        }
    }
    if !mesh.vertices.is_empty() {
        p.add(egui::Shape::mesh(mesh));
    }
}

fn skalen(p: &egui::Painter, plan: &Plan) {
    let a = &plan.a;
    // gelbe Skala mit Vorzeichen; der oberste Wert steht nicht da (dort sitzt der Bereichsknopf)
    let schritt = kurve::db_schritt(a.bereich_db);
    let n = if a.bereich_db.is_finite() && schritt.is_finite() && schritt > 0.0 {
        (a.bereich_db / schritt).floor().clamp(0.0, 64.0) as i32
    } else {
        0
    };
    let gelb = theme::schrift_medium(theme::FS_KLEIN);
    for i in -n..n {
        p.text(pos2(plan.skala_gelb(), a.y_von(i as f64 * schritt)), Align2::RIGHT_CENTER, kurve::db_kurz(i as f64 * schritt), gelb.clone(), SKALA_GELB);
    }
    // graue Skala: fest 0 bis −100 dB in Zehnerschritten
    let grau = theme::schrift(theme::FS_KLEIN);
    let je_10 = (plan.feld_unten - a.oben) / 10.0;
    let stufe = if je_10 < 15.0 { 20 } else { 10 };
    for db in (0..=100).step_by(stufe) {
        p.text(pos2(plan.skala_grau(), analyzer::y_grau(plan, -(db as f32))), Align2::RIGHT_CENTER, if db == 0 { "0".to_string() } else { format!("−{db}") }, grau.clone(), PAL.skala);
    }
    // Frequenzzahlen ohne Einheit, mittig auf ihrer Linie
    let y = plan.display.bottom() - 9.5;
    for f in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0] {
        let x = a.x_von(f);
        if x > plan.display.left() + 14.0 && x < plan.display.right() - 14.0 {
            p.text(pos2(x, y), Align2::CENTER_CENTER, kurve::frequenz_kurz(f), grau.clone(), PAL.skala);
        }
    }
}

// ---------------------------------------------------------------------------
// Texteingabe, Auswahl, Ziehen
// ---------------------------------------------------------------------------

/// Was sich im Display eintippen lässt (Doppelklick).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tipp {
    Pegel,
    Mitte,
    Von,
    Bis,
    FlankeUnten,
    FlankeOben,
    Bereich,
}

fn tipp_id(u: &Umfeld, platz: u8, t: Tipp) -> Id {
    Id::unique(("osynth-mb-tipp", u.plugin_id, platz, t))
}

fn frequenz_bereich() -> ParamBereich {
    ParamBereich::log(mp::FREQ_MIN, mp::FREQ_MAX, 1000.0, ParamEinheit::Hz)
}

fn mit_vorzeichen(db: f64, stellen: usize) -> String {
    format!("{}{} dB", if db > 0.0 { "+" } else { "" }, theme::zahl(db, stellen))
}

fn waehlen(z: &mut Zustand, l: &[Lage], platz: u8, mods: egui::Modifiers) {
    if mods.command {
        if let Some(i) = z.gewaehlt.iter().position(|p| *p == platz) {
            z.gewaehlt.remove(i);
        } else {
            z.gewaehlt.push(platz);
        }
    } else if mods.shift && !z.gewaehlt.is_empty() {
        // Reihe vom zuletzt gewählten bis hierher
        let stelle = |p: u8| l.iter().position(|x| x.platz == p);
        if let (Some(a), Some(b)) = (z.gewaehlt.last().copied().and_then(stelle), stelle(platz)) {
            let (von, bis) = (a.min(b), a.max(b));
            for x in &l[von..=bis] {
                if !z.gewaehlt.contains(&x.platz) {
                    z.gewaehlt.push(x.platz);
                }
            }
            z.gewaehlt.retain(|p| *p != platz);
            z.gewaehlt.push(platz);
        }
    } else {
        z.gewaehlt = vec![platz];
    }
}

pub(crate) fn zieh_beginnen(z: &mut Zustand, g: &MbEinstellung, l: &[Lage], platz: u8, art: ZiehArt, strg: bool, start: (f64, f64)) {
    if art == ZiehArt::Punkt {
        if !z.gewaehlt.contains(&platz) {
            z.gewaehlt = vec![platz];
        } else {
            // das gezogene Band bestimmt das Bedienfeld
            z.gewaehlt.retain(|p| *p != platz);
            z.gewaehlt.push(platz);
        }
    }
    let werte = z.gewaehlt.iter().filter_map(|p| g.band(*p)).map(|b| (b.platz, b.pegel_db, b.bereich_db)).collect();
    z.zieh = Some(Zieh { platz, art, weg: Vec2::ZERO, d_okt: 0.0, d_db: 0.0, anfang: l.to_vec(), werte, waagerecht: None, breite: strg && art == ZiehArt::Punkt, start });
}

/// Weg der Maus in diesem Bild für [`zieh_schritt`]. Im ersten Bild eines Ziehens zählt der
/// ganze Weg seit dem Drücken mit (egui erkennt das Ziehen erst nach ein paar Punkten).
pub(crate) fn zieh_delta(resp: &Response) -> Vec2 {
    if resp.drag_started() { resp.total_drag_delta().unwrap_or_else(|| resp.drag_delta()) } else { resp.drag_delta() }
}

/// Ein Schritt des Ziehens: `delta` ist der Weg der Maus in diesem Bild.
#[allow(clippy::too_many_arguments)]
pub(crate) fn zieh_schritt(ctx: &egui::Context, m: &mut MbEinstellung, u: &Umfeld, resp: &Response, plan: &Plan, z: &Zustand, zi: &mut Zieh, delta: Vec2, mods: egui::Modifiers) {
    let delta = delta * if mods.shift { 0.1 } else { 1.0 };
    zi.weg += delta;
    let okt_px = plan.okt_je_px();
    let fang = FANG_PX as f64 * okt_px;
    let je_db = plan.a.punkte_je_db().max(0.01) as f64;
    let runden = |v: f64| if mods.shift { hundertstel(v) } else { zehntel(v) };
    match zi.art {
        ZiehArt::Punkt if zi.breite => {
            // Strg + senkrecht: Breite (100 Punkte = eine Oktave je Seite)
            zi.d_okt -= delta.y as f64 * 0.01;
            lagen_schreiben(ctx, m, u, resp, &logik::breite_aendern(&zi.anfang, &z.gewaehlt, zi.d_okt));
        }
        ZiehArt::Punkt => {
            // zunächst nur eine Richtung; Alt gibt beide frei
            if zi.waagerecht.is_none() && !mods.alt && zi.weg.length() > 4.0 {
                let w = zi.weg.x.abs() >= zi.weg.y.abs();
                zi.waagerecht = Some(w);
                // der Weg bis hierher zählt mit
                if w {
                    zi.d_okt += (zi.weg.x - delta.x) as f64 * okt_px;
                } else {
                    zi.d_db -= (zi.weg.y - delta.y) as f64 / je_db;
                }
            }
            let (h, v) = match (mods.alt, zi.waagerecht) {
                (true, _) => (true, true),
                (false, Some(w)) => (w, !w),
                (false, None) => (false, false),
            };
            if h {
                zi.d_okt += delta.x as f64 * okt_px;
            }
            if v {
                zi.d_db -= delta.y as f64 / je_db;
            }
            lagen_schreiben(ctx, m, u, resp, &logik::verschieben(&zi.anfang, &z.gewaehlt, zi.d_okt, fang));
            for (p, pegel, _) in &zi.werte {
                aendern(ctx, m, u, resp, mp::band(*p, mp::PEGEL), runden(pegel + zi.d_db));
            }
        }
        ZiehArt::Grenze { obere } => {
            zi.d_okt += delta.x as f64 * okt_px;
            let Some(b) = zi.anfang.iter().find(|x| x.platz == zi.platz) else { return };
            let start = if obere { b.bis } else { b.von };
            lagen_schreiben(ctx, m, u, resp, &logik::grenze_ziehen(&zi.anfang, zi.platz, obere, start + zi.d_okt, fang));
        }
        ZiehArt::Bereich => {
            zi.d_db -= delta.y as f64 / je_db;
            aendern(ctx, m, u, resp, mp::band(zi.platz, mp::BEREICH), runden(zi.start.0 + zi.d_db));
        }
        ZiehArt::Flanke { obere } => {
            // stufenlos: 2 Punkte je dB/Okt, auf ganze dB/Okt gerundet; mit Umschalt zehnmal
            // langsamer und auf Zehntel
            let roh = zi.start.0 - zi.weg.y as f64 * 0.5;
            let w = if mods.shift { zehntel(roh) } else { roh.round() };
            flanke_setzen(ctx, m, u, resp, zi.platz, obere, w);
        }
        ZiehArt::ScVon | ZiehArt::ScBis | ZiehArt::ScBeide => {
            zi.d_okt += delta.x as f64 * okt_px;
            let (lo, hi) = (logik::unten(), logik::oben());
            let mut von = if zi.start.0.is_finite() { zi.start.0.clamp(lo, hi) } else { lo };
            let mut bis = if zi.start.1.is_finite() { zi.start.1.clamp(lo, hi) } else { hi };
            if von > bis {
                std::mem::swap(&mut von, &mut bis);
            }
            match zi.art {
                ZiehArt::ScVon => von = (von + zi.d_okt).clamp(lo, (bis - 0.1).max(lo)),
                ZiehArt::ScBis => bis = (bis + zi.d_okt).clamp((von + 0.1).min(hi), hi),
                _ => {
                    let min_d = lo - von;
                    let max_d = (hi - bis).max(min_d);
                    let d = zi.d_okt.clamp(min_d, max_d);
                    von += d;
                    bis += d;
                }
            }
            aendern(ctx, m, u, resp, mp::band(zi.platz, mp::SC_VON), logik::hz(von));
            aendern(ctx, m, u, resp, mp::band(zi.platz, mp::SC_BIS), logik::hz(bis));
        }
    }
}

/// Anzeigebereich vergrößern, wenn Pegel oder Bereich eines Bands darüber hinausreichen.
fn bereich_anpassen(m: &mut MbEinstellung) {
    if m.ansicht.bereich_fest {
        return;
    }
    let gross = m.baender.iter().map(|b| b.pegel_db.abs().max((b.pegel_db + b.bereich_db).abs())).fold(0.0f64, f64::max);
    if gross > m.ansicht.bereich_db + 1.0e-9
        && let Some(n) = super::BEREICHE.iter().find(|x| **x >= gross - 1.0e-9)
    {
        m.ansicht.bereich_db = *n;
    }
}

fn bandpunkt(p: &egui::Painter, lage: Pos2, farbe: Color32, gewaehlt: bool, betont: bool, dimm: f32) {
    let f = if betont { heller(farbe, 26) } else { farbe };
    let f = if dimm < 1.0 { misch(f, hex(0x3a3a3a), 1.0 - dimm) } else { f };
    if gewaehlt {
        vorbild::schatten(p, Rect::from_center_size(lage, Vec2::splat(20.0)), 10.0, vec2(0.0, 1.0), 5.0, Color32::from_black_alpha(150));
        p.circle_filled(lage, 10.0, hex(0x1c1c1c));
        p.circle_filled(lage, 9.2, hex(0xfafafa));
        p.circle_filled(lage, 7.2, hex(0x6e6e6e));
        p.circle_filled(lage, 6.4, f);
    } else {
        p.circle_filled(lage, 7.0, hex(0x1c1c1c));
        p.circle_filled(lage, 6.0, f);
    }
    // Glanz oben
    p.circle_filled(lage + vec2(0.0, -1.6), 3.2, deck(Color32::WHITE, 0.16 * dimm));
}

/// Form einer Flanke als Linienzug im Einheitsquadrat: je steiler, desto eckiger.
fn flanken_zug(obere: bool, db_okt: f64) -> Vec<(f32, f32)> {
    let s = ((db_okt - 6.0) / 42.0).clamp(0.0, 1.0) as f32;
    // untere Grenze: von links unten nach rechts oben; obere gespiegelt
    let zug = [(0.12, 0.86), (0.22 + 0.06 * s, 0.5 - 0.14 * s), (0.4 - 0.06 * s, 0.24 - 0.06 * s), (0.88, 0.16)];
    zug.iter().map(|(x, y)| (if obere { 1.0 - x } else { *x }, *y)).collect()
}

// ---------------------------------------------------------------------------
// Zeichnen und bedienen
// ---------------------------------------------------------------------------

/// Display zeichnen und bedienen.
pub(crate) fn zeichnen(ui: &mut Ui, plan: &Plan, m: &mut MbEinstellung, u: &Umfeld) {
    let ctx = ui.ctx().clone();
    let mut z = zustand(&ctx, u);
    z.gewaehlt.retain(|p| usize::from(*p) < MB_BAENDER && m.band(*p).is_some());
    let display = plan.display;
    let a = plan.a;
    let did = Id::unique(("osynth-mb-display", u.plugin_id));
    let p = kurve::beschnitten(ui, display);
    let (mods, jetzt) = ctx.input(|i| (i.modifiers, i.time));
    let maus_unten = ctx.input(|i| i.pointer.primary_down());

    hintergrund(&p, plan);
    raster(&p, plan);

    // --- Flächen der Bedienung, von unten nach oben: Hintergrund, Frequenzachse, dann die Teile der Bänder
    let hinter = ui.interact(display, did, Sense::click_and_drag());
    hinter.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Multiband Display"));
    let achse = ui.interact(plan.achse(), did.with("achse"), Sense::click_and_drag());
    achse.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Frequenzachse"));

    // Lage der Maus über dem freien Display (nicht über Bedienfeld oder Achse)
    let feld_rect = super::feld::huelle(plan, m, &z);
    let maus = ctx.input(|i| i.pointer.hover_pos()).filter(|q| display.contains(*q) && ui.rect_contains_pointer(display) && !feld_rect.is_some_and(|r| r.expand(3.0).contains(*q)) && q.y < plan.achse().top());

    // --- Was gezeichnet wird: Werte aus der Automation, Bänder wie der Rechenkern sie legt
    let g = gezeigt(&ctx, u, m);
    let l = logik::lagen(&g);
    let dyn_db = regelung(&g, u);
    let kurven = kurven_holen(&ctx, u, &g, &a, &dyn_db);
    let dimm_alle = if u.umgangen { 0.45 } else { 1.0 };
    let oben_y = display.top();
    let unten_y = plan.achse().top();

    // Band unter der Maus (oder das gezogene)
    let ueber: Option<u8> = z.zieh.as_ref().map(|zi| zi.platz).or_else(|| {
        let q = maus?;
        l.iter().find(|b| {
            let (x0, x1) = plan.streifen(b);
            q.x >= x0 && q.x <= x1
        })
        .map(|b| b.platz)
    });

    // --- Bandstreifen
    for b in &l {
        let Some(band) = g.band(b.platz) else { continue };
        let (x0, x1) = plan.streifen(b);
        let farbe = bandfarbe(b.platz);
        let gewaehlt = z.gewaehlt.contains(&b.platz);
        let staerke = if !band.an { 0.035 } else if gewaehlt { 0.13 } else if ueber == Some(b.platz) { 0.11 } else { 0.08 };
        p.rect_filled(Rect::from_min_max(pos2(x0, oben_y), pos2(x1, display.bottom())), 0.0, deck(farbe, staerke * dimm_alle));
    }

    // --- Analyzer (liegt unter den Flächen der Bänder)
    analyzer::zeichnen(ui, &p, plan, &g, u);

    // --- Flächen zwischen Pegel- und Bereichskurve, dann die Kurven
    for bk in &kurven.baender {
        let Some(band) = g.band(bk.platz) else { continue };
        let farbe = kurvenfarbe(bk.platz);
        let dimm = dimm_alle * if band.an { 1.0 } else { 0.35 };
        let gewaehlt = z.gewaehlt.contains(&bk.platz);
        if band.bereich_db.abs() > 0.02 {
            // dunkle, satte Fläche (im Vorbild Magenta `#3d0e3d` auf dem dunklen Grund)
            let c = deck(misch(farbe, Color32::BLACK, 0.42), if gewaehlt { 0.6 } else { 0.5 } * dimm);
            vorbild::flaeche_zwischen(&p, &bk.bereich, &bk.pegel, |_| c, |_| c);
        }
    }
    for bk in &kurven.baender {
        let Some(band) = g.band(bk.platz) else { continue };
        let farbe = kurvenfarbe(bk.platz);
        let dimm = dimm_alle * if band.an { 1.0 } else { 0.35 };
        if band.bereich_db.abs() > 0.02 {
            kurve::linie(&p, &bk.bereich, 1.0, deck(farbe, 0.9 * dimm));
        }
        kurve::linie(&p, &bk.pegel, 1.0, deck(farbe, dimm));
    }

    // --- Summenkurve
    if !g.baender.is_empty() {
        kurve::linie(&p, &kurven.summe, 2.0, if u.umgangen { deck(KURVE, 0.45) } else { KURVE });
    }

    // --- Grenzlinien (gestrichelt, Bandfarbe zu Weiß gemischt)
    for (i, b) in l.iter().enumerate() {
        let farbe = misch(bandfarbe(b.platz), Color32::WHITE, 0.45);
        let an = g.band(b.platz).is_some_and(|x| x.an);
        let f = deck(farbe, if an { 0.8 } else { 0.4 } * dimm_alle);
        let unten_geteilt = i > 0 && logik::geteilt(&l, i - 1);
        if !unten_geteilt {
            let x = theme::snap(plan.x_grenze(b.von), p.pixels_per_point());
            vorbild::gestrichelt(&p, &[pos2(x, oben_y), pos2(x, display.bottom())], 1.0, f, 3.0, 1.0);
        }
        let x = theme::snap(plan.x_grenze(b.bis), p.pixels_per_point());
        vorbild::gestrichelt(&p, &[pos2(x, oben_y), pos2(x, display.bottom())], 1.0, f, 3.0, 1.0);
    }

    skalen(&p, plan);

    // --- Hinweis im leeren Display
    if g.baender.is_empty() {
        p.text(pos2(display.center().x, a.y_von(0.0) - 26.0), Align2::CENTER_CENTER, "Klick legt das erste Band an", theme::schrift(theme::FS_TEXT), PAL.text_schwach);
    }

    let mut geaendert_resp: Option<Response> = None;
    let mut neue_wahl: Option<u8> = None;
    let mut loeschen: Option<u8> = None;

    // --- Grenzen ziehen (über die ganze Höhe; alles Spätere liegt darüber)
    for (i, b) in l.iter().enumerate() {
        let n = usize::from(b.platz) + 1;
        let unten_geteilt = i > 0 && logik::geteilt(&l, i - 1);
        for obere in [false, true] {
            if !obere && unten_geteilt {
                // die gemeinsame Grenze gehört dem unteren Band (seiner oberen Grenze)
                continue;
            }
            let okt = if obere { b.bis } else { b.von };
            let x = plan.x_grenze(okt);
            if x < display.left() - 2.0 || x > display.right() + 2.0 {
                continue;
            }
            let r = Rect::from_min_max(pos2(x - 4.0, oben_y), pos2(x + 4.0, unten_y));
            let name = format!("Band {n} Grenze {}", if obere { "oben" } else { "unten" });
            let resp = ui.interact(r, did.with(("grenze", b.platz, obere)), Sense::click_and_drag());
            resp.widget_info(|| egui::WidgetInfo::slider(true, logik::hz(okt), &name));
            let gezogen = z.zieh.as_ref().is_some_and(|zi| zi.platz == b.platz && zi.art == ZiehArt::Grenze { obere });
            if resp.hovered() || gezogen {
                ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                let xs = theme::snap(x, p.pixels_per_point());
                p.line_segment([pos2(xs, oben_y), pos2(xs, display.bottom())], Stroke::new(1.0, deck(Color32::WHITE, 0.55)));
                let text = frequenz_bereich().text(logik::hz(okt));
                // Schild neben der Linie auf Höhe der Maus, damit es Punkt und Flankenknöpfe nicht verdeckt
                let ort = maus.map_or(pos2(x, a.y_von(0.0) + 14.0), |q| pos2(x + 34.0, (q.y - 10.0).max(oben_y + 46.0)));
                teile::schild_zeilen(&p, &PAL, ort, &[&text], display);
            }
            if resp.drag_started() {
                zieh_beginnen(&mut z, &g, &l, b.platz, ZiehArt::Grenze { obere }, false, (0.0, 0.0));
            }
            if resp.dragged()
                && let Some(mut zi) = z.zieh.take()
            {
                zieh_schritt(&ctx, m, u, &resp, plan, &z, &mut zi, zieh_delta(&resp), mods);
                z.zieh = Some(zi);
            }
            if resp.drag_stopped() {
                z.zieh = None;
            }
            let tid = tipp_id(u, b.platz, if obere { Tipp::Bis } else { Tipp::Von });
            if resp.double_clicked() {
                bedien::eingabe_starten(&ctx, tid, &bedien::eingabe_text(logik::hz(okt), &frequenz_bereich()));
            }
            if bedien::eingabe_bei(&ctx, tid) {
                let fr = Rect::from_center_size(pos2(x.clamp(display.left() + 40.0, display.right() - 40.0), a.y_von(0.0) + 24.0), vec2(68.0, 20.0));
                if let Some(w) = bedien::zahlenfeld(ui, fr, tid, &name, "", logik::hz(okt), &frequenz_bereich(), PAL.text_hell).wert {
                    lagen_schreiben(&ctx, m, u, &resp, &logik::grenze_ziehen(&logik::lagen(m), b.platz, obere, w.log2(), 0.0));
                }
            }
        }
    }

    // --- Teile im Streifen: Bereichslinie, Flankenknöpfe, S und M, Punkt
    let mut ueber_knopf = false;
    for (i, b) in l.iter().enumerate() {
        let Some(band) = g.band(b.platz).cloned() else { continue };
        let n = usize::from(b.platz) + 1;
        let (x0, x1) = (plan.x_grenze(b.von), plan.x_grenze(b.bis));
        let farbe = bandfarbe(b.platz);
        let gewaehlt = z.gewaehlt.contains(&b.platz);
        let hier = ueber == Some(b.platz);
        let y_pegel = a.y_von(band.pegel_db).clamp(oben_y + 8.0, unten_y - 8.0);
        let y_bereich = a.y_von(band.pegel_db + band.bereich_db).clamp(oben_y + 4.0, unten_y - 4.0);
        let dimm = dimm_alle * if band.an { 1.0 } else { 0.45 };
        let knopf_grund = misch(hex(0x4a4a4a), farbe, 0.14);
        let knopf_zeichen = misch(hex(0xb0b0b0), farbe, 0.18);

        // Bereichslinie: beim Überfahren des Bands
        let bereich_gezogen = z.zieh.as_ref().is_some_and(|zi| zi.platz == b.platz && zi.art == ZiehArt::Bereich);
        if (hier || bereich_gezogen) && x1 - x0 > 30.0 {
            let r = Rect::from_min_max(pos2(x0 + 12.0, y_bereich - 4.0), pos2(x1 - 12.0, y_bereich + 4.0));
            let name = format!("Band {n} Bereichslinie");
            let resp = ui.interact(r, did.with(("bereich", b.platz)), Sense::click_and_drag());
            resp.widget_info(|| egui::WidgetInfo::slider(true, band.bereich_db, &name));
            let aktiv = resp.hovered() || bereich_gezogen;
            let f = misch(farbe, hex(0x6a6a6a), 0.55);
            p.rect_filled(Rect::from_min_max(pos2(x0 + 4.0, y_bereich - 2.5), pos2(x1 - 4.0, y_bereich + 2.5)), 2.0, deck(f, if aktiv { 0.30 } else { 0.16 } * dimm));
            p.line_segment([pos2(x0 + 4.0, y_bereich), pos2(x1 - 4.0, y_bereich)], Stroke::new(1.0, deck(if aktiv { heller(f, 60) } else { f }, dimm)));
            if aktiv {
                ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
                teile::schild_zeilen(&p, &PAL, pos2(r.center().x, y_bereich + 10.0), &["Bereich", &mit_vorzeichen(lesen_band(m, b.platz, |x| x.bereich_db), 1)], display);
            }
            if resp.drag_started() {
                zieh_beginnen(&mut z, &g, &l, b.platz, ZiehArt::Bereich, false, (band.bereich_db, 0.0));
            }
            if resp.dragged()
                && let Some(mut zi) = z.zieh.take()
            {
                zieh_schritt(&ctx, m, u, &resp, plan, &z, &mut zi, zieh_delta(&resp), mods);
                z.zieh = Some(zi);
                geaendert_resp = Some(resp.clone());
            }
            if resp.drag_stopped() {
                z.zieh = None;
            }
            if resp.clicked() {
                waehlen(&mut z, &l, b.platz, mods);
            }
            let tid = tipp_id(u, b.platz, Tipp::Bereich);
            if let Some(bb) = mp::bereich(mp::band(b.platz, mp::BEREICH)) {
                if resp.double_clicked() {
                    bedien::eingabe_starten(&ctx, tid, &bedien::eingabe_text(band.bereich_db, &bb));
                }
                if bedien::eingabe_bei(&ctx, tid) {
                    let fr = Rect::from_center_size(pos2(r.center().x, y_bereich + 18.0), vec2(60.0, 20.0));
                    if let Some(w) = bedien::zahlenfeld(ui, fr, tid, &name, "", band.bereich_db, &bb, PAL.text_hell).wert {
                        aendern(&ctx, m, u, &resp, mp::band(b.platz, mp::BEREICH), w);
                        geaendert_resp = Some(resp.clone());
                    }
                }
            }
        }

        // Flankenknöpfe an beiden Grenzen (nicht am offenen Rand); sie bleiben stehen, solange
        // einer gezogen wird oder sein Menü offen ist
        let fid = did.with(("flanke", b.platz));
        let flanken_menue = [false, true].iter().any(|o| egui::Popup::is_id_open(&ctx, fid.with(*o).with("popup")));
        if hier || flanken_menue || z.zieh.as_ref().is_some_and(|zi| zi.platz == b.platz && matches!(zi.art, ZiehArt::Flanke { .. })) {
            for obere in [false, true] {
                let okt = if obere { b.bis } else { b.von };
                let offen = if obere { okt >= logik::oben() - logik::GLEICH_OKT } else { okt <= logik::unten() + logik::GLEICH_OKT };
                if offen {
                    continue;
                }
                let x = if obere { x1 } else { x0 };
                // eingestellt und gerechnet: Im Modus „Minimal“ gilt die nächste Stufe von 12 dB/Okt
                let wert = flanke_wirksam(&g, &l, b.platz, obere);
                let gerechnet = super::flanke_gerechnet(g.modus, wert);
                let r = Rect::from_center_size(pos2(x, y_pegel), Vec2::splat(16.0));
                let name = format!("Band {n} Flanke {}", if obere { "oben" } else { "unten" });
                let resp = ui.interact(r.expand(1.0), fid.with(obere), Sense::click_and_drag());
                resp.widget_info(|| egui::WidgetInfo::slider(true, gerechnet, &name));
                let gezogen = z.zieh.as_ref().is_some_and(|zi| zi.platz == b.platz && zi.art == ZiehArt::Flanke { obere });
                let menue_offen = egui::Popup::is_id_open(&ctx, egui::Popup::default_response_id(&resp));
                let aktiv = resp.hovered() || gezogen || menue_offen;
                ueber_knopf |= aktiv;
                teile::streifenknopf(&p, r, knopf_grund, knopf_zeichen, Inhalt::Zug(&flanken_zug(obere, gerechnet)), aktiv);
                if aktiv && !menue_offen {
                    ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
                    let titel = if obere { "Flanke oben" } else { "Flanke unten" };
                    let text = super::flanke_text(gerechnet);
                    if (gerechnet - wert).abs() > 0.05 {
                        let gestellt = format!("gestellt {}", super::flanke_text(wert));
                        teile::schild_zeilen(&p, &PAL, pos2(x, y_pegel + 14.0), &[titel, &text, &gestellt], display);
                    } else {
                        teile::schild_zeilen(&p, &PAL, pos2(x, y_pegel + 14.0), &[titel, &text], display);
                    }
                }
                // Klick: die üblichen Stufen
                let mut stufe = None;
                egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(150.0).show(|ui| {
                    malen::menue_buendig(ui);
                    ui.set_min_width(150.0 - theme::abstand::L);
                    malen::menue_titel(ui, if obere { "Flanke oben" } else { "Flanke unten" });
                    for f in super::FLANKEN_STUFEN {
                        if bedien::eintrag(ui, &super::flanke_text(f), (wert - f).abs() < 0.05).clicked() {
                            stufe = Some(f);
                            ui.close();
                        }
                    }
                });
                if let Some(f) = stufe {
                    flanke_setzen(&ctx, m, u, &resp, b.platz, obere, f);
                }
                if resp.drag_started() {
                    zieh_beginnen(&mut z, &g, &l, b.platz, ZiehArt::Flanke { obere }, false, (wert, 0.0));
                }
                if resp.dragged()
                    && let Some(mut zi) = z.zieh.take()
                {
                    zieh_schritt(&ctx, m, u, &resp, plan, &z, &mut zi, zieh_delta(&resp), mods);
                    z.zieh = Some(zi);
                }
                if resp.drag_stopped() {
                    z.zieh = None;
                }
                // Mausrad: zur nächsten üblichen Stufe; mit Umschalt um 1 dB/Okt
                let rad = widgets::mausrad(ui, &resp);
                if rad != 0.0 {
                    let ziel = if mods.shift {
                        wert + rad.signum() as f64
                    } else if rad > 0.0 {
                        ((wert + 0.05) / 6.0).floor() * 6.0 + 6.0
                    } else {
                        ((wert - 0.05) / 6.0).ceil() * 6.0 - 6.0
                    };
                    flanke_setzen(&ctx, m, u, &resp, b.platz, obere, ziel);
                }
                let tid = tipp_id(u, b.platz, if obere { Tipp::FlankeOben } else { Tipp::FlankeUnten });
                if let Some(fb) = mp::bereich(mp::band(b.platz, mp::FLANKE_OBEN)) {
                    if resp.double_clicked() {
                        bedien::eingabe_starten(&ctx, tid, &bedien::eingabe_text(wert, &fb));
                    }
                    if bedien::eingabe_bei(&ctx, tid) {
                        let fr = Rect::from_center_size(pos2(x.clamp(display.left() + 40.0, display.right() - 40.0), y_pegel + 22.0), vec2(56.0, 20.0));
                        if let Some(w) = bedien::zahlenfeld(ui, fr, tid, &name, "", wert, &fb, PAL.text_hell).wert {
                            flanke_setzen(&ctx, m, u, &resp, b.platz, obere, w);
                        }
                    }
                }
            }
        }

        // S und M oben links im Streifen: beim Überfahren, und solange einer von beiden an ist
        // (und solange einer gerade gehalten wird: Sonst ginge das Loslassen verloren)
        let gehalten = z.gehalten.is_some_and(|h| h.param == mp::band(b.platz, mp::SOLO) || h.param == mp::band(b.platz, mp::STUMM));
        if hier || band.solo || band.stumm || gehalten {
            let (sx0, _) = plan.streifen(b);
            // stehen an der unteren Grenze gerade Teilen und Lösen, rücken S und M daneben
            let sm_versatz = if i > 0 && logik::geteilt(&l, i - 1) && z.zieh.is_none() && maus.is_some_and(|q| (q.x - x0).abs() < 16.0) { 12.0 } else { 0.0 };
            for (k, (param, text, an, an_farbe, hilfe)) in [(mp::SOLO, "S", band.solo, PAL.akzent, "Solo"), (mp::STUMM, "M", band.stumm, PAL.rot_hell, "Stumm")].into_iter().enumerate() {
                let r = Rect::from_min_size(pos2(sx0.max(display.left()) + 10.0 + sm_versatz, oben_y + 9.0 + 13.0 * k as f32), Vec2::splat(11.0));
                if r.right() > x1 - 2.0 && x1 - x0 > 16.0 {
                    continue;
                }
                let name = format!("Band {n} {hilfe}");
                let resp = ui.interact(r.expand(1.0), did.with(("sm", b.platz, k)), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, &name));
                ueber_knopf |= resp.hovered();
                let (grund, zeichen) = if an { (an_farbe, hex(0x1c1c1c)) } else { (knopf_grund, knopf_zeichen) };
                teile::streifenknopf(&p, r, grund, zeichen, Inhalt::Text(text), resp.hovered());
                let pid = mp::band(b.platz, param);
                match teile::halteknopf(ui, &resp) {
                    Halten::Gedrueckt => {
                        if mods.command {
                            // ausschließlich: bei allen anderen aus
                            for x in &l {
                                if x.platz != b.platz {
                                    aendern(&ctx, m, u, &resp, mp::band(x.platz, param), 0.0);
                                }
                            }
                        }
                        z.gehalten = Some(super::Gehalten { param: pid, vorher: an as u8 as f64, seit: jetzt });
                        aendern(&ctx, m, u, &resp, pid, (!an) as u8 as f64);
                    }
                    Halten::Ende => {
                        if let Some(h) = z.gehalten.take().filter(|h| h.param == pid) {
                            aendern(&ctx, m, u, &resp, pid, h.vorher);
                        }
                    }
                    Halten::Klick => z.gehalten = None,
                    Halten::Nichts => {}
                }
                resp.on_hover_text(if k == 0 { "Solo: nur dieses Band hören. Gedrückt halten: nur so lange. Strg-Klick: ausschließlich." } else { "Stumm. Gedrückt halten: nur so lange. Strg-Klick: ausschließlich." });
            }
        }

        // Punkt: Mitte des Bands, auf seinem Pegel
        let lage = pos2(plan.x_mitte(b), y_pegel);
        if lage.x > display.left() - 12.0 && lage.x < display.right() + 12.0 {
            let pr = Rect::from_center_size(lage, Vec2::splat(20.0));
            let name = format!("Band {n}");
            let resp = ui.interact(pr, did.with(("punkt", b.platz)), Sense::click_and_drag());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, gewaehlt, &name));
            let gezogen = z.zieh.as_ref().is_some_and(|zi| zi.platz == b.platz && zi.art == ZiehArt::Punkt);
            bandpunkt(&p, lage, farbe, gewaehlt, resp.hovered() || gezogen, dimm);
            let tid_pegel = tipp_id(u, b.platz, Tipp::Pegel);
            let tid_mitte = tipp_id(u, b.platz, Tipp::Mitte);
            let tippt = bedien::eingabe_bei(&ctx, tid_pegel) || bedien::eingabe_bei(&ctx, tid_mitte);
            if (resp.hovered() || gezogen) && !tippt {
                ueber_knopf |= resp.hovered();
                let pegel = lesen_band(m, b.platz, |x| x.pegel_db);
                let mitte = logik::lagen(m).iter().find(|x| x.platz == b.platz).map_or(b.mitte(), |x| x.mitte());
                teile::schild_zeilen(&p, &PAL, lage + vec2(0.0, 14.0), &[&name, &mit_vorzeichen(pegel, if mods.shift { 2 } else { 1 }), &frequenz_bereich().text(2f64.powf(mitte))], display);
            }
            if resp.clicked() {
                waehlen(&mut z, &l, b.platz, mods);
            }
            if resp.drag_started() {
                zieh_beginnen(&mut z, &g, &l, b.platz, ZiehArt::Punkt, mods.command, (0.0, 0.0));
            }
            if resp.dragged()
                && let Some(mut zi) = z.zieh.take()
            {
                zieh_schritt(&ctx, m, u, &resp, plan, &z, &mut zi, zieh_delta(&resp), mods);
                z.zieh = Some(zi);
                geaendert_resp = Some(resp.clone());
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            if resp.drag_stopped() {
                z.zieh = None;
            }
            // Mausrad über dem Punkt: Breite
            let rad = widgets::mausrad(ui, &resp);
            if rad != 0.0 {
                let wahl = if gewaehlt { z.gewaehlt.clone() } else { vec![b.platz] };
                lagen_schreiben(&ctx, m, u, &resp, &logik::breite_aendern(&logik::lagen(m), &wahl, rad as f64 * if mods.shift { 0.01 } else { 0.05 }));
            }
            // Doppelklick: Pegel eintippen, mit Tab weiter zur Mittenfrequenz
            let eben_neu = z.neu.is_some_and(|(pl, t)| pl == b.platz && jetzt - t < 0.6);
            if let Some(pb) = mp::bereich(mp::band(b.platz, mp::PEGEL)) {
                if resp.double_clicked() && !eben_neu {
                    bedien::eingabe_starten(&ctx, tid_pegel, &bedien::eingabe_text(band.pegel_db, &pb));
                }
                let fr = Rect::from_center_size(pos2(lage.x.clamp(display.left() + 40.0, display.right() - 40.0), lage.y + 24.0), vec2(68.0, 20.0));
                if bedien::eingabe_bei(&ctx, tid_pegel) {
                    let fa = bedien::zahlenfeld(ui, fr, tid_pegel, &format!("{name} Pegel"), "", band.pegel_db, &pb, PAL.text_hell);
                    if let Some(w) = fa.wert {
                        aendern(&ctx, m, u, &resp, mp::band(b.platz, mp::PEGEL), w);
                        geaendert_resp = Some(resp.clone());
                    }
                    if fa.tab {
                        bedien::eingabe_starten(&ctx, tid_mitte, &bedien::eingabe_text(2f64.powf(b.mitte()), &frequenz_bereich()));
                    }
                } else if bedien::eingabe_bei(&ctx, tid_mitte) {
                    let fa = bedien::zahlenfeld(ui, fr, tid_mitte, &format!("{name} Mitte"), "", 2f64.powf(b.mitte()), &frequenz_bereich(), PAL.text_hell);
                    if let Some(w) = fa.wert {
                        let jetzt_l = logik::lagen(m);
                        if let Some(x) = jetzt_l.iter().find(|x| x.platz == b.platz) {
                            lagen_schreiben(&ctx, m, u, &resp, &logik::verschieben(&jetzt_l, &[b.platz], w.log2() - x.mitte(), 0.0));
                        }
                    }
                }
            }
            // Rechtsklick: Menü des Bands
            let mut tat = None;
            resp.context_menu(|ui| tat = band_menue(ui, m, &band));
            tat_ausfuehren(&ctx, m, u, &resp, b.platz, tat, &mut neue_wahl, &mut loeschen);
        }

        // Teilen und Lösen an der gemeinsamen Grenze zum nächsten Band, wenn die Maus dort ist
        if logik::geteilt(&l, i) && z.zieh.is_none() && maus.is_some_and(|q| (q.x - x1).abs() < 16.0) {
            let oben_n = usize::from(l[i + 1].platz) + 1;
            let teilbar = m.freier_platz().is_some() && logik::teilen_zwischen(&l, i).is_some();
            let rt = Rect::from_center_size(pos2(x1, oben_y + 14.0), Vec2::splat(16.0));
            let rl = Rect::from_center_size(pos2(x1, oben_y + 33.0), Vec2::splat(16.0));
            // leicht durchscheinend: Die Linie bleibt dahinter zu sehen
            let grau = deck(hex(0x5c5c5c), 0.82);
            if teilbar {
                let name = format!("Teilen zwischen Band {n} und Band {oben_n}");
                let resp = ui.interact(rt, did.with(("teilen", b.platz)), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                ueber_knopf |= resp.hovered();
                teile::streifenknopf(&p, rt, grau, hex(0xd8d8d8), Inhalt::Zug(&[(0.5, 0.1), (0.5, 0.9), (0.5, 0.5), (0.1, 0.5), (0.9, 0.5)]), resp.hovered());
                if resp.clicked()
                    && let Some(neu) = zwischen_teilen(&ctx, m, u, &resp, b.platz)
                {
                    neue_wahl = Some(neu);
                }
                resp.on_hover_text("Teilen: legt ein neues Band zwischen die beiden");
            }
            let name = format!("Lösen zwischen Band {n} und Band {oben_n}");
            let resp = ui.interact(rl, did.with(("loesen", b.platz)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            ueber_knopf |= resp.hovered();
            // Zeichen wie im Vorbild: eine Linie, die sich nach oben in zwei teilt
            teile::streifenknopf(&p, rl, grau, hex(0xd8d8d8), Inhalt::Zug(&[(0.22, 0.14), (0.5, 0.56), (0.78, 0.14), (0.5, 0.56), (0.5, 0.9)]), resp.hovered());
            if resp.clicked() {
                grenze_loesen(&ctx, m, u, &resp, b.platz);
            }
            resp.on_hover_text("Lösen: trennt die beiden Bänder, dazwischen bleibt eine kleine Lücke");
        }
    }

    // --- Bänder ohne Platz (sie liegen im Modell über einem Band, das bis oben reicht; das
    // entsteht über Automation oder in alten Projekten): als hohler Punkt mit Ausrufezeichen an
    // ihrer Stelle. Klick wählt (Bedienfeld, Entf), Ziehen oder Doppelklick schafft Platz.
    for o in logik::ohne_platz(&g) {
        let Some(band) = g.band(o.platz).cloned() else { continue };
        let n = usize::from(o.platz) + 1;
        let farbe = bandfarbe(o.platz);
        let gewaehlt = z.gewaehlt.contains(&o.platz);
        let lage = pos2(plan.x_mitte(&o).clamp(display.left() + 14.0, display.right() - 14.0), a.y_von(band.pegel_db).clamp(oben_y + 12.0, unten_y - 12.0));
        let name = format!("Band {n} ohne Platz");
        // dieselbe ID wie der Punkt des Bands: Ein hier begonnenes Ziehen läuft dort weiter
        let resp = ui.interact(Rect::from_center_size(lage, Vec2::splat(20.0)), did.with(("punkt", o.platz)), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, gewaehlt, &name));
        let f = if resp.hovered() { heller(farbe, 26) } else { farbe };
        if gewaehlt {
            p.circle_filled(lage, 10.0, hex(0x1c1c1c));
            p.circle_filled(lage, 9.2, hex(0xfafafa));
        }
        p.circle_filled(lage, 7.5, hex(0x1c1c1c));
        p.circle_stroke(lage, 6.2, Stroke::new(1.5, deck(f, dimm_alle)));
        p.text(lage + vec2(0.0, -0.5), Align2::CENTER_CENTER, "!", theme::schrift_bold(theme::FS_KLEIN), deck(f, dimm_alle));
        let moeglich = logik::einfuegen(&l, o).is_some();
        if resp.hovered() && z.zieh.is_none() {
            ueber_knopf = true;
            let hinweis = if moeglich { "Ziehen oder Doppelklick schafft Platz" } else { "kein Platz: erst andere Bänder verschieben oder löschen" };
            teile::schild_zeilen(&p, &PAL, lage + vec2(0.0, 14.0), &[&format!("Band {n}"), "ohne Platz: Das Band darunter reicht bis oben", hinweis], display);
        }
        if resp.clicked() {
            waehlen(&mut z, &l, o.platz, mods);
        }
        let mut schaffen = resp.double_clicked() || resp.drag_started();
        let mut entfernen = false;
        resp.context_menu(|ui| {
            malen::menue_buendig(ui);
            ui.set_max_width(230.0);
            malen::menue_titel(ui, &name);
            if malen::menue_eintrag(ui, "Platz schaffen", "", moeglich).clicked() {
                schaffen = true;
                ui.close();
            }
            if malen::menue_eintrag(ui, "Löschen", "", true).clicked() {
                entfernen = true;
                ui.close();
            }
        });
        if entfernen {
            loeschen = Some(o.platz);
        }
        if schaffen && super::platz_schaffen(&ctx, m, u, &resp, o.platz) {
            z.gewaehlt = vec![o.platz];
            if resp.drag_started() {
                let g2 = gezeigt(&ctx, u, m);
                let l2 = logik::lagen(&g2);
                zieh_beginnen(&mut z, &g2, &l2, o.platz, ZiehArt::Punkt, false, (0.0, 0.0));
            }
        }
        if resp.dragged()
            && let Some(mut zi) = z.zieh.take()
        {
            zieh_schritt(&ctx, m, u, &resp, plan, &z, &mut zi, zieh_delta(&resp), mods);
            z.zieh = Some(zi);
            geaendert_resp = Some(resp.clone());
        }
        if resp.drag_stopped() {
            z.zieh = None;
        }
    }

    // --- `+` oben im Display an der Maus: neues Band in der Lücke bzw. Band an der Stelle teilen
    let nah_an_geteilt = |x: f32| l.iter().enumerate().any(|(i, b)| logik::geteilt(&l, i) && (x - plan.x_grenze(b.bis)).abs() < 16.0);
    if let Some(q) = maus
        && z.zieh.is_none()
        && z.rahmen.is_none()
        && q.x < plan.skala_gelb() - 44.0
        && !nah_an_geteilt(q.x)
        && super::anlegbar(m, a.f_von(q.x))
    {
        let r = Rect::from_center_size(pos2(q.x, oben_y + 14.0), Vec2::splat(16.0));
        // nicht über S und M des Bands unter der Maus
        let sm = ueber.and_then(|pl| l.iter().find(|b| b.platz == pl)).map(|b| Rect::from_min_size(pos2(plan.streifen(b).0 + 6.0, oben_y + 4.0), vec2(19.0, 34.0)));
        if !sm.is_some_and(|s| s.intersects(r)) {
            let resp = ui.interact(r, did.with("plus"), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Band hinzufügen"));
            ueber_knopf |= resp.hovered();
            teile::streifenknopf(&p, r, hex(0x4c4c4c), hex(0xd8d8d8), Inhalt::Zug(&[(0.5, 0.1), (0.5, 0.9), (0.5, 0.5), (0.1, 0.5), (0.9, 0.5)]), resp.hovered());
            if resp.clicked()
                && let Some(neu) = band_anlegen_bei(&ctx, m, u, &resp, a.f_von(q.x), true)
            {
                neue_wahl = Some(neu);
                z.neu = Some((neu, jetzt));
            }
            resp.on_hover_text("Legt hier ein Band an (in einem Band: teilt es an dieser Stelle)");
        }
    }

    // --- Hintergrund: wählen, anlegen, Rahmen, an der Summenkurve ziehen, Mausrad, Menü
    let band_bei = |x: f32| {
        l.iter().find(|b| {
            let (x0, x1) = plan.streifen(b);
            x >= x0 && x <= x1
        })
        .map(|b| b.platz)
    };
    if hinter.clicked()
        && let Some(q) = hinter.interact_pointer_pos()
    {
        match band_bei(q.x) {
            Some(pl) => waehlen(&mut z, &l, pl, mods),
            None if l.is_empty() => {
                if let Some(neu) = band_anlegen_bei(&ctx, m, u, &hinter, a.f_von(q.x), false) {
                    neue_wahl = Some(neu);
                    z.neu = Some((neu, jetzt));
                }
            }
            None => z.gewaehlt.clear(),
        }
    }
    if hinter.double_clicked()
        && let Some(q) = hinter.interact_pointer_pos()
        && band_bei(q.x).is_none()
        && !z.neu.is_some_and(|(_, t)| jetzt - t < 0.6)
        && let Some(neu) = band_anlegen_bei(&ctx, m, u, &hinter, a.f_von(q.x), false)
    {
        neue_wahl = Some(neu);
        z.neu = Some((neu, jetzt));
    }
    if hinter.drag_started()
        && let Some(q) = ctx.input(|i| i.pointer.press_origin())
    {
        let auf_kurve = kurven.summe_y(q.x).is_some_and(|y| (y - q.y).abs() <= 6.0) || (l.is_empty() && (a.y_von(0.0) - q.y).abs() <= 6.0);
        let neu = if auf_kurve && band_bei(q.x).is_none() { band_anlegen_bei(&ctx, m, u, &hinter, a.f_von(q.x), false) } else { None };
        match neu {
            Some(platz) => {
                // an der gelben Kurve gezogen: Das neue Band folgt gleich der Maus
                z.gewaehlt = vec![platz];
                z.neu = Some((platz, jetzt));
                let g2 = gezeigt(&ctx, u, m);
                let l2 = logik::lagen(&g2);
                zieh_beginnen(&mut z, &g2, &l2, platz, ZiehArt::Punkt, false, (0.0, 0.0));
            }
            None => z.rahmen = Some((q, q)),
        }
    }
    if hinter.dragged() {
        if let Some(mut zi) = z.zieh.take() {
            zieh_schritt(&ctx, m, u, &hinter, plan, &z, &mut zi, zieh_delta(&hinter), mods);
            z.zieh = Some(zi);
            geaendert_resp = Some(hinter.clone());
        } else if let (Some((start, _)), Some(q)) = (z.rahmen, hinter.interact_pointer_pos()) {
            z.rahmen = Some((start, q));
        }
    }
    if hinter.drag_stopped() {
        z.zieh = None;
        if let Some((start, ende)) = z.rahmen.take() {
            // alle Bänder, deren Punkt im Rahmen liegt oder deren Streifen er waagerecht schneidet
            let r = Rect::from_two_pos(start, ende);
            if r.width() > 3.0 || r.height() > 3.0 {
                let drin: Vec<u8> = l.iter().filter(|b| { let (x0, x1) = plan.streifen(b); x1 > r.left() && x0 < r.right() }).map(|b| b.platz).collect();
                if mods.command {
                    for pl in drin {
                        if !z.gewaehlt.contains(&pl) {
                            z.gewaehlt.push(pl);
                        }
                    }
                } else {
                    z.gewaehlt = drin;
                }
            }
        }
    }
    if let Some((start, ende)) = z.rahmen {
        let r = Rect::from_two_pos(start, ende);
        p.rect_filled(r, 0.0, deck(Color32::WHITE, 0.07));
        p.rect_stroke(r, 0.0, Stroke::new(1.0, deck(Color32::WHITE, 0.45)), egui::StrokeKind::Inside);
    }
    // Mausrad über einem Streifen: Breite dieses Bands (oder aller gewählten, wenn es dazugehört)
    let rad = widgets::mausrad(ui, &hinter);
    if rad != 0.0
        && let Some(pl) = maus.and_then(|q| band_bei(q.x))
    {
        let wahl = if z.gewaehlt.contains(&pl) { z.gewaehlt.clone() } else { vec![pl] };
        lagen_schreiben(&ctx, m, u, &hinter, &logik::breite_aendern(&logik::lagen(m), &wahl, rad as f64 * if mods.shift { 0.01 } else { 0.05 }));
    }
    // Rechtsklick im Streifen: Menü des Bands; ins Leere: Band hier anlegen
    let mid = did.with("menue-ort");
    if hinter.secondary_clicked()
        && let Some(q) = hinter.interact_pointer_pos()
    {
        ctx.data_mut(|d| d.insert_temp(mid, (band_bei(q.x), q.x)));
    }
    let ort: Option<(Option<u8>, f32)> = ctx.data(|d| d.get_temp(mid));
    if let Some((band, x)) = ort {
        let mut tat = None;
        let mut anlegen = false;
        hinter.context_menu(|ui| match band.and_then(|pl| m.band(pl).cloned()) {
            Some(b) => tat = band_menue(ui, m, &b),
            None => {
                malen::menue_buendig(ui);
                ui.set_max_width(230.0);
                if malen::menue_eintrag(ui, "Band hier anlegen", "", super::anlegbar(m, a.f_von(x))).clicked() {
                    anlegen = true;
                    ui.close();
                }
            }
        });
        if let Some(pl) = band {
            tat_ausfuehren(&ctx, m, u, &hinter, pl, tat, &mut neue_wahl, &mut loeschen);
        }
        if anlegen && let Some(neu) = band_anlegen_bei(&ctx, m, u, &hinter, a.f_von(x), true) {
            neue_wahl = Some(neu);
        }
    }

    // --- Frequenzachse: senkrecht ziehen zoomt um die gegriffene Frequenz, waagerecht verschiebt
    if achse.hovered() || achse.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }
    if achse.dragged() {
        let d = achse.drag_delta();
        let (lo, hi) = (super::ACHSE_F_MIN.log2(), super::ACHSE_F_MAX.log2());
        let (mut v0, mut v1) = (a.f_min.log2(), a.f_max.log2());
        let anker = ctx.input(|i| i.pointer.press_origin()).map_or(0.5, |q| ((q.x - display.left()) / display.width()).clamp(0.0, 1.0) as f64);
        let fa = v0 + (v1 - v0) * anker;
        // nach oben ziehen: hinein
        let spanne = ((v1 - v0) * (d.y as f64 * 0.01).exp()).clamp(1.0, hi - lo);
        let schub = -(d.x as f64) * spanne / display.width().max(1.0) as f64;
        v0 = fa - spanne * anker + schub;
        v1 = v0 + spanne;
        if v0 < lo {
            (v0, v1) = (lo, lo + spanne);
        }
        if v1 > hi {
            (v0, v1) = (hi - spanne, hi);
        }
        m.ansicht.zoom = if spanne >= hi - lo - 1.0e-6 { None } else { Some((2f64.powf(v0), 2f64.powf(v1))) };
    }
    if achse.double_clicked() {
        m.ansicht.zoom = None;
    }
    achse.on_hover_text("Frequenzachse: senkrecht ziehen zoomt, waagerecht verschiebt, Doppelklick zeigt wieder alles");

    // --- Nacharbeit: neue Auswahl, Löschen, Anzeigebereich, Neuzeichnen
    if let Some(pl) = loeschen {
        m.band_entfernen(pl);
        z.gewaehlt.retain(|x| *x != pl);
    }
    if let Some(pl) = neue_wahl {
        z.gewaehlt = vec![pl];
    }
    if z.zieh.as_ref().is_some_and(|zi| matches!(zi.art, ZiehArt::Punkt | ZiehArt::Bereich)) || geaendert_resp.is_some() {
        bereich_anpassen(m);
    }
    if z.zieh.is_some() && !maus_unten {
        // die Maustaste ist außerhalb losgelassen worden
        z.zieh = None;
    }
    if u.umgangen {
        vorbild::abdunkeln(&p, display, 0.3);
    }
    if dyn_db.iter().any(|d| d.abs() > 0.02) {
        ctx.request_repaint();
    }
    let _ = (ueber_knopf, Symbol::Kreuz);
    zustand_setzen(&ctx, u, z);
}

fn lesen_band(m: &MbEinstellung, platz: u8, f: impl Fn(&MbBand) -> f64) -> f64 {
    m.band(platz).map_or(0.0, f)
}

#[allow(clippy::too_many_arguments)]
fn tat_ausfuehren(ctx: &egui::Context, m: &mut MbEinstellung, u: &Umfeld, resp: &Response, platz: u8, tat: Option<Tat>, neue_wahl: &mut Option<u8>, loeschen: &mut Option<u8>) {
    match tat {
        Some(Tat::Param(k, w)) => aendern(ctx, m, u, resp, mp::band(platz, k), w),
        Some(Tat::Flanke(obere, w)) => flanke_setzen(ctx, m, u, resp, platz, obere, w),
        Some(Tat::Teilen) => {
            let l = logik::lagen(m);
            if let Some(b) = l.iter().find(|x| x.platz == platz)
                && let Some(neu) = band_anlegen_bei(ctx, m, u, resp, 2f64.powf(b.mitte()), true)
            {
                *neue_wahl = Some(neu);
            }
        }
        Some(Tat::Loeschen) => *loeschen = Some(platz),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        Plan::neu(Rect::from_min_size(pos2(0.0, 0.0), super::super::GRUNDGROESSE), 12.0, None, 1.0)
    }

    #[test]
    fn aufteilung_wie_im_vorbild() {
        let pl = plan();
        assert_eq!((pl.kopf.height(), pl.fuss.height(), pl.meter.width()), (33.0, 25.0, 27.0));
        assert_eq!((pl.display.top(), pl.display.bottom(), pl.display.right()), (33.0, 559.0, 873.0));
        // graue −100 dB bei y 530; gelbe Zahlen rechtsbündig bei x 845, graue bei 868
        assert_eq!((pl.feld_unten, pl.skala_gelb(), pl.skala_grau()), (530.0, 845.0, 868.0));
        // graue Skala: 0 dB auf +Bereich, −60 dB auf −Bereich
        assert!((analyzer::y_grau(&pl, 0.0) - 50.0).abs() < 0.6 && (analyzer::y_grau(&pl, -60.0) - 338.0).abs() < 0.6);
    }

    #[test]
    fn kurven_und_ihr_speicher() {
        let pl = plan();
        let mut m = MbEinstellung::default();
        m.band_anlegen(200.0, 2000.0);
        m.baender[0].pegel_db = -6.0;
        m.baender[0].bereich_db = -6.0;
        let k = kurven_rechnen(&m, &pl.a, &[0.0; MB_BAENDER]);
        let bei = |v: &[Pos2], f: f64| {
            let x = pl.a.x_von(f);
            v.iter().min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs())).map(|q| pl.a.db_von(q.y)).unwrap()
        };
        // Bandmitte: Pegelkurve nahe −6 dB, Bereichskurve nahe −12 dB; weit außerhalb beide auf 0
        assert!((bei(&k.baender[0].pegel, 632.0) + 6.0).abs() < 0.4 && (bei(&k.baender[0].bereich, 632.0) + 12.0).abs() < 0.6);
        assert!(bei(&k.baender[0].pegel, 20_000.0).abs() < 0.05 && bei(&k.baender[0].bereich, 40.0).abs() < 0.05);
        // ohne Regelung liegt die Summenkurve auf der Pegelkurve, mit Regelung dazwischen
        assert!((bei(&k.summe, 632.0) + 6.0).abs() < 0.4);
        let mut dy = [0.0; MB_BAENDER];
        dy[0] = -3.0;
        let k2 = kurven_rechnen(&m, &pl.a, &dy);
        assert!((bei(&k2.summe, 632.0) + 9.0).abs() < 0.5);
        assert!(k2.summe_y(pl.a.x_von(632.0)).is_some());
        // ein ausgeschaltetes Band ist in der Summe neutral, stumm senkt weit ab
        m.baender[0].an = false;
        assert!(bei(&kurven_rechnen(&m, &pl.a, &dy).summe, 632.0).abs() < 0.01);
        m.baender[0].an = true;
        m.baender[0].stumm = true;
        assert!(bei(&kurven_rechnen(&m, &pl.a, &dy).summe, 632.0) < -11.9);
        // gleicher Schlüssel: kein Neurechnen
        let ctx = egui::Context::default();
        let u = Umfeld { plugin_id: "t", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
        let a1 = kurven_holen(&ctx, &u, &m, &pl.a, &dy);
        let a2 = kurven_holen(&ctx, &u, &m, &pl.a, &dy);
        assert!(Arc::ptr_eq(&a1, &a2));
        dy[0] = -3.01;
        assert!(Arc::ptr_eq(&a1, &kurven_holen(&ctx, &u, &m, &pl.a, &dy)), "unter einem Zwanzigstel dB wird nicht neu gerechnet");
        dy[0] = -4.0;
        assert!(!Arc::ptr_eq(&a1, &kurven_holen(&ctx, &u, &m, &pl.a, &dy)));
    }

    #[test]
    fn grenzen_am_rand() {
        let pl = plan();
        let offen = Lage { platz: 0, von: logik::unten(), bis: logik::oben() };
        assert_eq!(pl.streifen(&offen), (0.0, 873.0));
        assert_eq!((pl.x_grenze(offen.von), pl.x_grenze(offen.bis)), (3.0, 870.0));
        let mitte = Lage { platz: 0, von: 100f64.log2(), bis: 1000f64.log2() };
        assert!((pl.x_grenze(mitte.von) - 162.5).abs() < 0.6 && (pl.x_mitte(&mitte) - 302.0).abs() < 0.6);
    }

    #[test]
    fn anzeigebereich_waechst() {
        let mut m = MbEinstellung::default();
        m.band_anlegen(200.0, 2000.0);
        m.baender[0].pegel_db = 3.0;
        m.baender[0].bereich_db = -20.0;
        bereich_anpassen(&mut m);
        assert_eq!(m.ansicht.bereich_db, 30.0);
        m.ansicht.bereich_db = 6.0;
        m.ansicht.bereich_fest = true;
        bereich_anpassen(&mut m);
        assert_eq!(m.ansicht.bereich_db, 6.0);
    }
}
