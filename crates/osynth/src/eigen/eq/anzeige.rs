//! Das Display des Kanal-EQ im Aussehen des Vorbilds: Hintergrund mit Verlauf über die ganze
//! Fläche, Raster, gelbe dB-Skala und graue Pegelskala, Frequenzachse, Analyzer, Bandkurven mit
//! Flächen, gelbe Summenkurve, Bandpunkte, Parameteranzeige am Punkt und alle Gesten.
//!
//! Kurven werden nicht je Bild neu gerechnet: [`Kurven`] merkt sich die Stützstellen, solange
//! sich weder Einstellungen noch Fenster noch die Dynamik im Augenblick ändern.
use super::analyzer::{self, Stand};
use super::klavier;
use super::{
    FUSS_H, KURVE, PAL, RAND_UNTEN, Rahmen, Tat, Zieh, ZiehArt, Zustand, achsen_gross, aendern, art_setzen, band_anlegen, band_fuer_stelle, band_menue, band_teilen, bandfarbe, display_flaeche, flanke_schritt,
    flanke_setzen, form_zeichen, formen_fuer, gezeigt, gueltig, guete_bereich, guete_innen, guete_zaehlung, guete_zeigen, kanalfarbe, lesen, punkt_anteil, setzen, zehntel, zustand, zustand_setzen,
};
use crate::eigen::bedien;
use crate::eigen::kurve::{self, Achsen};
use crate::eigen::vorbild::{self, Symbol, deck, heller, hex, misch};
use crate::eigen::Umfeld;
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};
use osynth_geraete::Geteilt;
use osynth_geraete::eq::anzeige::{SPEKTRAL_PUNKTE, SpektralKurve};
use osynth_geraete::eq::soll;
use osynth_modell::{DynModus, EQ_BAENDER, EqBand, EqEinstellung, EqKanal, EqTyp, eq_param};
use std::sync::Arc;

/// Aufteilung des Fensters (alle Maße in Punkten, siehe `aussehen-eq.md`, Abschnitt 1).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Plan {
    pub gesamt: Rect,
    /// alles über der Fußleiste; das Display füllt es ganz
    pub display: Rect,
    pub fuss: Rect,
    pub a: Achsen,
    /// rechter Rand der Kurven: dort beginnt der Schacht der Pegelanzeige
    pub kurven_rechts: f32,
    /// Unterkante des Kurvenfelds (darunter Frequenzzahlen oder Klaviatur)
    pub feld_unten: f32,
}

impl Plan {
    pub fn neu(gesamt: Rect, bereich_db: f64, ppp: f32) -> Plan {
        let gesamt = kurve::auf_pixel(gesamt, ppp);
        let display = display_flaeche(gesamt);
        Plan { gesamt, display, fuss: Rect::from_min_max(pos2(gesamt.left(), gesamt.bottom() - FUSS_H), gesamt.max), a: achsen_gross(display, bereich_db), kurven_rechts: display.right() - 31.0, feld_unten: display.bottom() - RAND_UNTEN }
    }

    /// x bei einem Anteil der Fensterbreite (Lagen der Kopfzone und der Fußleiste)
    pub fn x(&self, anteil: f32) -> f32 {
        self.gesamt.left() + self.gesamt.width() * anteil
    }

    /// rechte Kante der gelben und der grauen Skalenzahlen
    pub fn skala_gelb(&self) -> f32 {
        self.display.right() - 54.0
    }
    pub fn skala_grau(&self) -> f32 {
        self.display.right() - 29.0
    }

    /// Die zwei Balken der Pegelanzeige ganz rechts
    pub fn meter(&self) -> [Rect; 2] {
        let (oben, unten) = (self.display.top() + 85.0, self.display.bottom() - 17.0);
        let r = self.display.right();
        [Rect::from_min_max(pos2(r - 24.0, oben), pos2(r - 18.0, unten)), Rect::from_min_max(pos2(r - 12.0, oben), pos2(r - 6.0, unten))]
    }
}

/// Lage des Punkts eines Bands: bei Glocke und Kippe auf (Frequenz, Gain), beim Shelf auf der
/// Kurve (halber Gain), sonst auf der Nulllinie.
pub(crate) fn punkt_lage(a: &Achsen, g: &EqEinstellung, b: &EqBand) -> Pos2 {
    let db = if b.typ.hat_gain() { soll::band_gain(g, b) * punkt_anteil(b.typ) } else { 0.0 };
    pos2(a.x_von(b.frequenz), a.y_von(db).clamp(a.oben - 24.0, a.rect.bottom() - RAND_UNTEN))
}

// ---------------------------------------------------------------------------
// Kurven (gemerkt, solange sich nichts ändert)
// ---------------------------------------------------------------------------

struct BandKurve {
    platz: u8,
    punkte: Vec<Pos2>,
    /// zweite Kurve eines dynamischen Bands: Gain plus Bereich
    bereich: Option<Vec<Pos2>>,
    /// spektrales Band: seine Kurve im Augenblick (statische Kurve plus Regelung je Frequenz)
    jetzt: Option<Vec<Pos2>>,
}

pub(crate) struct Kurven {
    g: EqEinstellung,
    a: Achsen,
    dynamik: Vec<i32>,
    /// Stand der Regelung je Frequenz der spektralen Bänder, für den diese Kurven gelten
    spektral: Vec<(u8, u32)>,
    baender: Vec<BandKurve>,
    /// Summenkurve je Kanalgruppe; „Stereo“ (alle Kanäle) steht immer da und zuletzt
    summen: Vec<(EqKanal, Vec<Pos2>)>,
}

impl Kurven {
    /// y der gelben Summenkurve bei `x`.
    pub fn summe_y(&self, x: f32) -> Option<f32> {
        let pts = &self.summen.last()?.1;
        let i = pts.partition_point(|q| q.x < x).min(pts.len().saturating_sub(1));
        pts.get(i).map(|q| q.y)
    }
}

/// Spektrale Bänder, für die der Rechenkern gerade eine Regelung je Frequenz meldet, mit dem
/// Zähler ihrer Kurve. Ändert sich der Zähler nicht, hat sich die Kurve nicht geändert.
fn spektral_stand(g: &EqEinstellung, t: Option<&Geteilt>) -> Vec<(u8, u32)> {
    let Some(t) = t else { return Vec::new() };
    g.baender
        .iter()
        .filter(|b| usize::from(b.platz) < EQ_BAENDER && b.an && b.dynamisch() && !b.dyn_umgehen && b.dyn_modus == DynModus::Spektral)
        .filter_map(|b| {
            let k = t.anzeige.eq.spektral(b.platz)?;
            (k.bereich_hz().0 > 0.0).then(|| (b.platz, k.stand.load(std::sync::atomic::Ordering::Relaxed)))
        })
        .collect()
}

/// Regelung je Frequenz eines spektralen Bands an den Stützstellen `fr`, in dB mit Vorzeichen
/// (0 außerhalb des Bereichs, den der Rechenkern meldet). Zwischen den Stützstellen des
/// Rechenkerns wird über den Logarithmus der Frequenz geradlinig verbunden.
pub(crate) fn spektral_regelung(k: &SpektralKurve, fr: &[f64]) -> Vec<f32> {
    let (von, bis) = k.bereich_hz();
    if !(von > 0.0 && bis > von) {
        return vec![0.0; fr.len()];
    }
    let werte: Vec<f32> = k.db.iter().map(|d| d.lesen()).map(|v| if v.is_finite() { v } else { 0.0 }).collect();
    let spanne = (bis as f64 / von as f64).ln();
    fr.iter()
        .map(|f| {
            let lage = (f / von as f64).ln() / spanne * (SPEKTRAL_PUNKTE - 1) as f64;
            if !(0.0..=(SPEKTRAL_PUNKTE - 1) as f64).contains(&lage) {
                return 0.0;
            }
            let i = (lage.floor() as usize).min(SPEKTRAL_PUNKTE - 2);
            let t = (lage - i as f64) as f32;
            werte[i] + (werte[i + 1] - werte[i]) * t
        })
        .collect()
}

fn kurven_rechnen(g: &EqEinstellung, a: &Achsen, dyn_jetzt: &[(u8, f64)], spektral: &[(u8, u32)], t: Option<&Geteilt>) -> Kurven {
    let zusatz: Vec<f64> = g.baender.iter().filter(|b| usize::from(b.platz) < EQ_BAENDER).map(|b| b.frequenz).collect();
    let fr = kurve::stuetzen(a, 1.0, &zusatz);
    let mut baender = Vec::with_capacity(g.baender.len());
    let mut summen_db: Vec<(EqKanal, Vec<f32>)> = Vec::new();
    for b in g.baender.iter().filter(|b| usize::from(b.platz) < EQ_BAENDER) {
        let gain = soll::band_gain(g, b);
        let db: Vec<f32> = fr.iter().map(|f| soll::band_db(b, gain, *f) as f32).collect();
        let bereich = b.dynamisch().then(|| {
            let d2: Vec<f32> = fr.iter().map(|f| soll::band_db(b, gain + b.dynamik_db, *f) as f32).collect();
            kurve::punkte(a, &fr, &d2)
        });
        // spektrales Band mit gemeldeter Regelung: je Frequenz so weit bewegt, wie dort
        // gerade geregelt wird (die gezackte Kurve); sonst bewegt sich das Band als Ganzes
        let regelung = spektral.iter().find(|(p, _)| *p == b.platz).and_then(|_| t?.anzeige.eq.spektral(b.platz)).map(|k| spektral_regelung(k, &fr));
        let jetzt = regelung.as_ref().map(|r| {
            let bewegt: Vec<f32> = db.iter().zip(r).map(|(d, x)| d + x).collect();
            kurve::punkte(a, &fr, &bewegt)
        });
        if b.an {
            let dj = if regelung.is_some() { 0.0 } else { dyn_jetzt.iter().find(|(p, _)| *p == b.platz).map(|(_, d)| *d).unwrap_or(0.0) };
            let i = match summen_db.iter().position(|(k, _)| *k == b.kanal) {
                Some(i) => i,
                None => {
                    summen_db.push((b.kanal, vec![0.0; fr.len()]));
                    summen_db.len() - 1
                }
            };
            let ziel = &mut summen_db[i].1;
            if let Some(r) = &regelung {
                for ((s, d), x) in ziel.iter_mut().zip(&db).zip(r) {
                    *s += *d + *x;
                }
            } else if dj == 0.0 {
                for (s, d) in ziel.iter_mut().zip(&db) {
                    *s += *d;
                }
            } else {
                for (s, f) in ziel.iter_mut().zip(&fr) {
                    *s += soll::band_db(b, gain + dj, *f) as f32;
                }
            }
        }
        baender.push(BandKurve { platz: b.platz, punkte: kurve::punkte(a, &fr, &db), bereich, jetzt });
    }
    // „alle Kanäle“ gibt es immer (ohne Band: die Nulllinie) und liegt oben
    let stereo = match summen_db.iter().position(|(k, _)| *k == EqKanal::Stereo) {
        Some(i) => summen_db.remove(i).1,
        None => vec![0.0; fr.len()],
    };
    let mut summen: Vec<(EqKanal, Vec<Pos2>)> = summen_db.into_iter().map(|(k, db)| (k, kurve::punkte(a, &fr, &db))).collect();
    summen.push((EqKanal::Stereo, kurve::punkte(a, &fr, &stereo)));
    Kurven { g: g.clone(), a: *a, dynamik: dyn_schluessel(dyn_jetzt), spektral: spektral.to_vec(), baender, summen }
}

fn dyn_schluessel(dyn_jetzt: &[(u8, f64)]) -> Vec<i32> {
    dyn_jetzt.iter().map(|(p, d)| (*p as i32) << 16 | ((d * 20.0).round() as i32 & 0xffff)).collect()
}

/// Zähler: wie oft die Kurven dieses Fensters neu gerechnet wurden. Für Tests (in Ruhe und
/// solange der Rechenkern kein neues Spektrum meldet, bleibt er stehen).
pub fn kurven_gerechnet(ctx: &egui::Context, plugin_id: &str) -> u64 {
    ctx.data(|d| d.get_temp::<u64>(Id::unique(("osynth-eq-kurven-zahl", plugin_id)))).unwrap_or(0)
}

/// y der gelben Summenkurve bei `x`, wie sie zuletzt gezeichnet wurde. Für Tests.
pub fn summe_y_bei(ctx: &egui::Context, plugin_id: &str, x: f32) -> Option<f32> {
    ctx.data(|d| d.get_temp::<Arc<Kurven>>(Id::unique(("osynth-eq-kurven", plugin_id))))?.summe_y(x)
}

fn kurven_holen(ctx: &egui::Context, u: &Umfeld, g: &EqEinstellung, a: &Achsen, dyn_jetzt: &[(u8, f64)]) -> Arc<Kurven> {
    let id = Id::unique(("osynth-eq-kurven", u.plugin_id));
    let spektral = spektral_stand(g, u.geteilt);
    // die Bänder mit eigener Regelung je Frequenz zählen im Schlüssel der Dynamik nicht mit:
    // Ihr Zähler sagt, wann neu zu rechnen ist
    let dyn_jetzt: Vec<(u8, f64)> = dyn_jetzt.iter().filter(|(p, _)| !spektral.iter().any(|(sp, _)| sp == p)).copied().collect();
    let dyn_jetzt = dyn_jetzt.as_slice();
    if let Some(k) = ctx.data(|d| d.get_temp::<Arc<Kurven>>(id))
        && k.a == *a
        && k.dynamik == dyn_schluessel(dyn_jetzt)
        && k.spektral == spektral
        && k.g == *g
    {
        return k;
    }
    let k = Arc::new(kurven_rechnen(g, a, dyn_jetzt, &spektral, u.geteilt));
    let zid = Id::unique(("osynth-eq-kurven-zahl", u.plugin_id));
    ctx.data_mut(|d| *d.get_temp_mut_or_default::<u64>(zid) += 1);
    ctx.data_mut(|d| d.insert_temp(id, k.clone()));
    k
}

// ---------------------------------------------------------------------------
// Raster und Skalen
// ---------------------------------------------------------------------------

/// Frequenzen mit Rasterlinie: 15, 20 … 90, 100 … 900, 1k … 10k, 20k
fn raster_frequenzen() -> impl Iterator<Item = f64> {
    std::iter::once(15.0).chain((1..=4).flat_map(|d| (1..10).map(move |k| k as f64 * 10f64.powi(d)))).filter(|f| *f >= 15.0 && *f <= 20_000.0 && (*f <= 10_000.0 || *f == 20_000.0))
}

pub(crate) fn raster(p: &egui::Painter, plan: &Plan) {
    let a = &plan.a;
    let ppp = p.pixels_per_point();
    let mut mesh = egui::Mesh::default();
    mesh.reserve_vertices(48 * 4);
    mesh.reserve_triangles(48 * 2);
    for f in raster_frequenzen() {
        kurve::raster_vlinie(&mut mesh, ppp, a.x_von(f), plan.display.top(), plan.display.bottom(), PAL.raster);
    }
    // dB: alle Stufen des Anzeigebereichs, darunter mit gleicher Teilung weiter
    let schritt = kurve::db_schritt(a.bereich_db);
    if a.unten > a.oben && schritt.is_finite() && schritt > 0.0 && a.bereich_db.is_finite() && a.bereich_db > 0.0 {
        let n = (a.bereich_db / schritt).floor().clamp(0.0, 64.0) as i32;
        let mut i = n;
        while i >= -128 {
            let y = a.y_von(i as f64 * schritt);
            if !y.is_finite() || y > plan.feld_unten {
                break;
            }
            if i != 0 {
                kurve::raster_hlinie(&mut mesh, ppp, plan.display.left(), plan.kurven_rechts, y, deck(PAL.raster, if i >= -n { 1.0 } else { 0.55 }));
            }
            i -= 1;
        }
    }
    if !mesh.vertices.is_empty() {
        p.add(egui::Shape::mesh(mesh));
    }
}

pub(crate) fn skalen(p: &egui::Painter, plan: &Plan, e: &EqEinstellung, maus_x: Option<f32>, klaviatur: bool) {
    let a = &plan.a;
    // gelbe Skala: Vorzeichen, die Null ohne
    let schritt = kurve::db_schritt(a.bereich_db);
    let n = if a.bereich_db.is_finite() && schritt.is_finite() && schritt > 0.0 {
        (a.bereich_db / schritt).floor().clamp(0.0, 64.0) as i32
    } else {
        0
    };
    let gelb = theme::schrift_medium(theme::FS_NEBEN);
    for i in -n..n {
        // der oberste Wert steht nicht da: dort sitzt der Bereichsknopf
        p.text(pos2(plan.skala_gelb(), a.y_von(i as f64 * schritt)), Align2::RIGHT_CENTER, kurve::db_kurz(i as f64 * schritt), gelb.clone(), hex(0xf6bf19));
    }
    // graue Skala: 0 dB oben, −Bereich des Analyzers am unteren Rand des Anzeigebereichs, weiter bis zur Achse
    let grau = theme::schrift(theme::FS_NEBEN);
    let bereich = if e.analyzer.bereich_db.is_finite() { e.analyzer.bereich_db.max(1.0) } else { 90.0 };
    let hoehe = a.unten - a.oben;
    if hoehe > 1.0 {
        let je_10 = hoehe * 10.0 / bereich as f32;
        let stufe = if je_10 < 16.0 { 20 } else { 10 };
        let mut db = 0;
        while db <= 300 {
            let y = analyzer::y_grau(plan, bereich, -(db as f32));
            if !y.is_finite() || y > plan.feld_unten - 4.0 {
                break;
            }
            p.text(pos2(plan.skala_grau(), y), Align2::RIGHT_CENTER, if db == 0 { "0".to_string() } else { format!("−{db}") }, grau.clone(), PAL.skala);
            db += stufe;
        }
    }
    if klaviatur {
        return;
    }
    // Frequenzzahlen: links an ihrer Linie, 4 Punkte daneben; an der Maus die Frequenz in Weiß
    let y = plan.display.bottom() - 7.0;
    for f in kurve::BESCHRIFTET {
        let x = a.x_von(f) + 4.0;
        if x > plan.kurven_rechts - 20.0 || maus_x.is_some_and(|m| (m - x - 8.0).abs() < 46.0) {
            continue;
        }
        p.text(pos2(x, y), Align2::LEFT_CENTER, kurve::frequenz_kurz(f), grau.clone(), PAL.skala);
    }
    if let Some(m) = maus_x {
        let f = a.f_von(m).clamp(eq_param::FREQ_MIN, eq_param::FREQ_MAX);
        let text = eq_param::bereich(eq_param::band(0, eq_param::FREQUENZ)).map(|b| b.text(f)).unwrap_or_default();
        p.text(pos2(m.clamp(plan.display.left() + 60.0, plan.kurven_rechts - 30.0), y), Align2::CENTER_CENTER, text, grau, hex(0xffffff));
    }
}

// ---------------------------------------------------------------------------
// Ziehen
// ---------------------------------------------------------------------------

/// Ziehen beginnen: Ist das Band Teil der Auswahl, ziehen alle gewählten mit.
fn zieh_beginnen(z: &mut Zustand, g: &EqEinstellung, platz: u8, art: ZiehArt, anfang: Pos2, vor: Vec2, strg: bool) {
    if !z.gewaehlt.contains(&platz) {
        if strg {
            z.gewaehlt.push(platz);
        } else {
            z.gewaehlt = vec![platz];
        }
    } else {
        // das gezogene Band bestimmt das Bedienfeld
        z.gewaehlt.retain(|p| *p != platz);
        z.gewaehlt.push(platz);
    }
    let werte: Vec<(u8, f64, f64, f64)> = z.gewaehlt.iter().filter_map(|p| g.band(*p)).map(|b| (b.platz, b.frequenz, b.gain_db, b.q)).collect();
    let q0 = g.band(platz).map(|b| b.q).unwrap_or(1.0);
    z.zieh = Some(Zieh { platz, art, roh: anfang + vor, start: anfang, q0, nur_waagerecht: None, anfang: werte });
}

/// Ein Schritt des Ziehens: `delta` ist der Weg der Maus in diesem Bild.
fn zieh_schritt(ctx: &egui::Context, e: &mut EqEinstellung, u: &Umfeld, resp: &Response, plan: &Plan, g: &EqEinstellung, zi: &mut Zieh, delta: Vec2, mods: egui::Modifiers) {
    use eq_param::*;
    let a = &plan.a;
    let Some(b) = g.band(zi.platz).cloned() else { return };
    zi.roh += delta * if mods.shift { 0.2 } else { 1.0 };
    let weg = zi.roh - zi.start;
    if mods.alt && zi.nur_waagerecht.is_none() && weg.length() > 4.0 {
        zi.nur_waagerecht = Some(weg.x.abs() >= weg.y.abs());
    }
    if !mods.alt {
        zi.nur_waagerecht = None;
    }
    let y = zi.roh.y.clamp(a.oben - 24.0, plan.feld_unten);
    if zi.art == ZiehArt::Dynamik {
        super::dynamik_setzen(ctx, e, u, resp, zi.platz, zehntel(a.db_von(y) / punkt_anteil(b.typ) - soll::band_gain(g, &b)));
        return;
    }
    let (f0, g0, q0) = zi.anfang.iter().find(|w| w.0 == zi.platz).map(|w| (w.1, w.2, w.3)).unwrap_or((b.frequenz, b.gain_db, b.q));
    let skal = g.skalierung;
    let waagerecht = zi.nur_waagerecht != Some(false) && !mods.command;
    let senkrecht = zi.nur_waagerecht != Some(true);
    let mut f_neu = None;
    let mut gain_neu = None;
    let mut q_neu = None;
    if waagerecht {
        let f = a.f_von(zi.roh.x.clamp(plan.display.left(), plan.kurven_rechts));
        f_neu = Some(gueltig(f, if mods.shift { 4 } else { 3 }).clamp(FREQ_MIN, FREQ_MAX));
    }
    if senkrecht && (mods.command || !b.typ.hat_gain()) {
        // Q: 40 Punkte nach oben verdoppeln
        q_neu = Some(gueltig(zi.q0 * 2f64.powf(((zi.start.y - zi.roh.y) / 40.0) as f64), 3));
    } else if senkrecht && skal > 0.05 {
        gain_neu = Some(zehntel(a.db_von(y) / skal / punkt_anteil(b.typ)));
    }
    for (platz, fa, ga, qa) in zi.anfang.clone() {
        let selbst = platz == zi.platz;
        if let Some(f) = f_neu {
            let ziel = if selbst { f } else { gueltig(fa * f / f0.max(1e-9), 4) };
            aendern(ctx, e, u, resp, band(platz, FREQUENZ), ziel);
        }
        if let Some(gn) = gain_neu {
            // mehrere Bänder: Gain im Verhältnis; steht das gezogene bei 0 dB, um denselben Betrag
            let ziel = if selbst {
                gn
            } else if g0.abs() > 0.05 {
                zehntel(ga * gn / g0)
            } else {
                zehntel(ga + gn - g0)
            };
            if g.band(platz).is_some_and(|x| x.typ.hat_gain()) {
                aendern(ctx, e, u, resp, band(platz, GAIN), ziel);
            }
        }
        if let Some(q) = q_neu {
            let ziel = if selbst { q } else { gueltig(qa * q / q0.max(1e-9), 3) };
            aendern(ctx, e, u, resp, band(platz, Q), ziel);
        }
    }
}

/// Nach dem Ziehen: Ragt eine Kurve über den Anzeigebereich, wächst er auf die nächste Stufe.
fn bereich_anpassen(e: &mut EqEinstellung) {
    let hoch = e.baender.iter().filter(|b| b.an && b.typ.hat_gain()).map(|b| (b.gain_db * e.skalierung).abs().max(if b.dynamisch() { ((b.gain_db + b.dynamik_db) * e.skalierung).abs() } else { 0.0 })).fold(0.0, f64::max);
    if hoch > e.bereich_db + 0.05
        && let Some(neu) = super::BEREICHE.iter().find(|b| **b + 0.05 >= hoch).or(super::BEREICHE.last())
    {
        e.bereich_db = *neu;
    }
}

// ---------------------------------------------------------------------------
// Zeichnen und bedienen
// ---------------------------------------------------------------------------

/// ID des Zahlenfelds eines Band-Parameters in der Parameteranzeige (Doppelklick auf einen Punkt).
fn feld_id(u: &Umfeld, k: u32) -> Id {
    Id::unique(("osynth-eq-karte", u.plugin_id)).with(("regler", k)).with("zahl")
}

/// Quadratischer Industrie-Bandpunkt (OSYNTH A-Linie, null runde Neon-Kugeln).
fn bandpunkt(p: &egui::Painter, lage: Pos2, farbe: Color32, gewaehlt: bool, betont: bool, an: bool, dimm: f32) {
    let f = deck(farbe, dimm * if an { 1.0 } else { 0.35 });
    let seite = if gewaehlt { 14.0 } else if betont { 13.0 } else { 11.0 };
    let r = Rect::from_center_size(lage, vec2(seite, seite));
    if gewaehlt {
        let aussen = r.expand(2.5);
        p.rect_filled(aussen, 2.0, hex(0x090a0d));
        p.rect_stroke(aussen, 2.0, Stroke::new(1.5, deck(hex(0xf3f0e6), dimm.max(0.55))), egui::StrokeKind::Inside);
        p.rect_filled(r, 1.5, f);
        p.rect_filled(Rect::from_center_size(lage, vec2(4.0, 4.0)), 0.5, deck(hex(0xf3f0e6), dimm * if an { 0.9 } else { 0.35 }));
    } else {
        p.rect_filled(r.expand(1.0), 2.0, hex(0x090a0d));
        p.rect_filled(r, 1.5, f);
        if !an {
            p.rect_filled(r.shrink(2.0), 1.0, hex(0x090a0d));
        }
    }
}

/// Zwei kleine Dreiecke übereinander: Marke des dynamischen Bereichs.
fn dynamik_marke(p: &egui::Painter, c: Pos2, farbe: Color32) {
    let f = misch(farbe, hex(0xffffff), 0.35);
    p.add(egui::Shape::convex_polygon(vec![c + vec2(-3.5, -1.5), c + vec2(3.5, -1.5), c + vec2(0.0, -6.5)], f, Stroke::NONE));
    p.add(egui::Shape::convex_polygon(vec![c + vec2(-3.5, 1.5), c + vec2(3.5, 1.5), c + vec2(0.0, 6.5)], f, Stroke::NONE));
}

pub(crate) fn zeichnen(ui: &mut Ui, plan: &Plan, e: &mut EqEinstellung, u: &Umfeld, rahmen: &Rahmen, bedienbar: bool) {
    let ctx = ui.ctx().clone();
    let a = plan.a;
    let display = plan.display;
    let did = Id::unique(("osynth-eq-display", u.plugin_id, true));
    let mut z = zustand(&ctx, u);
    z.gewaehlt.retain(|p| usize::from(*p) < EQ_BAENDER && e.band(*p).is_some());
    if z.anzeige.is_some_and(|p| usize::from(p) >= EQ_BAENDER || e.band(p).is_none()) {
        z.anzeige = None;
    }
    let p_alle = kurve::beschnitten(ui, display);
    vorbild::grund(&p_alle, &PAL, display, a.y_von(0.0));
    if !bedienbar {
        zustand_setzen(&ctx, u, z);
        return;
    }

    // --- Fläche: Klick, Doppelklick, Ziehen (Rahmen oder Band aus der Summenkurve)
    let hinter = ui.interact(display, did, Sense::click_and_drag());
    hinter.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Kanal-EQ Display"));
    raster(&p_alle, plan);
    // Eingelassenes 5×7-Dot-Matrix-Band-Readout sauber unterhalb der Kopfzeile links (OSYNTH A-Linie)
    if display.width() >= 520.0 {
        let dm_r = Rect::from_min_size(pos2(display.left() + 14.0, display.top() + 48.0), vec2(292.0, 24.0));
        if let Some(platz) = z.gewaehlt.last().copied().or(z.anzeige)
            && usize::from(platz) < EQ_BAENDER
            && let Some(b) = e.band(platz)
        {
            let b_tag = format!("B{}", usize::from(platz) + 1);
            let f_txt = if b.frequenz >= 1000.0 {
                format!("{:.2}kHz", b.frequenz / 1000.0)
            } else {
                format!("{:.0}Hz", b.frequenz)
            };
            let g_txt = if b.typ.hat_gain() {
                format!("{:+.1}dB", b.gain_db)
            } else {
                format!("{}dB/O", b.flanke)
            };
            let q_txt = format!("Q{:.2}", b.q);
            crate::dotmatrix::leiste(
                &p_alle,
                &ctx,
                dm_r,
                1.8,
                &[(&b_tag, crate::dotmatrix::LedFarbe::Orange), (&f_txt, crate::dotmatrix::LedFarbe::Weiss)],
                &[(&g_txt, crate::dotmatrix::LedFarbe::Orange), (&q_txt, crate::dotmatrix::LedFarbe::Gedimmt)],
            );
        } else {
            let n_txt = format!("{} BAENDER", e.baender.iter().filter(|b| usize::from(b.platz) < EQ_BAENDER && b.an).count());
            let out_txt = format!("OUT {:+.1}dB", e.ausgang_db);
            crate::dotmatrix::leiste(
                &p_alle,
                &ctx,
                dm_r,
                1.8,
                &[("OSYNTH EQ", crate::dotmatrix::LedFarbe::Orange), (&n_txt, crate::dotmatrix::LedFarbe::Weiss)],
                &[(&out_txt, crate::dotmatrix::LedFarbe::Gedimmt)],
            );
        }
    }
    let p = ui.painter().with_clip_rect(Rect::from_min_max(display.min, pos2(plan.kurven_rechts, display.bottom())).intersect(ui.clip_rect()));
    let mods = ui.input(|i| i.modifiers);
    let jetzt = ui.input(|i| i.time);

    // --- Analyzer (darf die Bänder zurücktreten lassen: Spitzen greifen)
    let war_gefroren = analyzer::gefroren(&ctx, u.plugin_id);
    let maus_frei = hinter.hover_pos().filter(|m| hinter.hovered() && m.y < plan.feld_unten && m.x < plan.kurven_rechts);
    let gehalten = hinter.is_pointer_button_down_on() && !hinter.dragged();
    let stand: Stand = analyzer::zeichnen(ui, &p, plan, e, u, rahmen.instanzen, maus_frei, hinter.clicked(), gehalten);

    // --- Kurven aus den gezeigten Werten
    let g = gezeigt(&ctx, u, e);
    let dyn_jetzt: Vec<(u8, f64)> = match u.geteilt {
        Some(t) => g.baender.iter().filter(|b| usize::from(b.platz) < EQ_BAENDER && b.dynamisch()).map(|b| (b.platz, t.anzeige.band_dyn_db[b.platz as usize % t.anzeige.band_dyn_db.len()].lesen() as f64)).collect(),
        None => Vec::new(),
    };
    if dyn_jetzt.iter().any(|(_, d)| d.abs() > 0.02) {
        ctx.request_repaint();
    }
    let kurven = kurven_holen(&ctx, u, &g, &a, &dyn_jetzt);
    let y0 = a.y_von(0.0);
    let dimm = if stand.gefroren { 0.22 } else if u.umgangen { 0.45 } else { 1.0 };
    let erster = z.gewaehlt.last().copied();
    let mut reihenfolge: Vec<u8> = g.baender.iter().filter(|b| usize::from(b.platz) < EQ_BAENDER).map(|b| b.platz).filter(|p| !z.gewaehlt.contains(p)).collect();
    reihenfolge.extend(z.gewaehlt.iter().copied());
    // wird ein Band abgehört, treten die anderen und die Summenkurve zurück
    let solo = osynth_geraete::eq::abhoeren_zerlegen(z.abhoert).map(|(platz, _)| platz);
    let dimm_alle = dimm;
    for platz in &reihenfolge {
        let (Some(b), Some(bk)) = (g.band(*platz), kurven.baender.iter().find(|k| k.platz == *platz)) else { continue };
        let dimm = if solo.is_some_and(|s| s != *platz) { dimm_alle * 0.25 } else { dimm_alle };
        let farbe = bandfarbe(*platz);
        let sel = z.gewaehlt.contains(platz);
        let nah = z.anzeige == Some(*platz);
        let an = if b.an { 1.0 } else { 0.35 };
        if b.an && (sel || nah) {
            kurve::flaeche(&p, &bk.punkte, y0, deck(farbe, dimm * if sel { 0.14 } else { 0.07 }));
        }
        if b.an && matches!(b.typ, EqTyp::Hochpass | EqTyp::Tiefpass) {
            // was ein Schnitt wegnimmt, ist immer gelblich getönt (wie im Vorbild)
            kurve::flaeche(&p, &bk.punkte, y0, deck(KURVE, dimm * 0.07));
        }
        if let Some(bereich) = &bk.bereich {
            // umgangene Dynamik: Der Bereich bleibt zu sehen, aber blass
            let dyn_an = if b.dyn_umgehen { 0.3 } else { 1.0 };
            let f = deck(farbe, dimm * an * dyn_an * if sel { 0.5 } else { 0.26 });
            vorbild::flaeche_zwischen(&p, &bk.punkte, bereich, |_| f, |_| f);
            kurve::linie(&p, bereich, 1.0, deck(farbe, dimm * an * dyn_an * 0.7));
        }
        if let Some(jetzt) = &bk.jetzt {
            // spektrales Band: was gerade je Frequenz geregelt wird, als kräftigere Fläche
            let f = deck(farbe, dimm * an * 0.55);
            vorbild::flaeche_zwischen(&p, &bk.punkte, jetzt, |_| f, |_| f);
        }
        kurve::linie(&p, &bk.punkte, 1.0, deck(farbe, dimm * an * if sel { 1.0 } else { 0.6 }));
        if sel && !b.typ.hat_gain() {
            // Schnitt, Kerbe, Bandpass: senkrechte Hilfslinie vom Punkt nach unten
            let x = a.x_von(b.frequenz);
            p.line_segment([pos2(x, y0), pos2(x, plan.feld_unten + 30.0)], Stroke::new(1.0, deck(farbe, dimm)));
        }
    }
    // Summenkurven: je Kanalgruppe ihre Farbe, „alle Kanäle“ gelb und zuoberst
    for (kanal, punkte) in &kurven.summen {
        let stereo = *kanal == EqKanal::Stereo;
        let farbe = if u.umgangen { PAL.text_schwach } else if stereo { KURVE } else { kanalfarbe(*kanal) };
        kurve::linie(&p, punkte, if stereo { 2.5 } else { 2.0 }, deck(farbe, if stand.gefroren || solo.is_some() { 0.3 } else { 1.0 }));
    }
    if stand.gefroren {
        analyzer::nulllinie_gefroren(&p, plan);
    }

    // --- Vorschau des Bands, das ein Klick hier anlegt
    if let Some(m) = maus_frei
        && !stand.gefroren
        && z.zieh.is_none()
        && z.rahmen.is_none()
        && e.freier_platz().is_some()
    {
        let v = band_fuer_stelle(e, &a, m, mods.alt);
        let gain = v.gain_db * g.skalierung;
        let n = ((plan.kurven_rechts - display.left()) / 3.0) as usize;
        let pts: Vec<Pos2> = (0..=n)
            .map(|i| {
                let x = display.left() + 3.0 * i as f32;
                pos2(x, a.y_von(soll::band_db(&v, gain, a.f_von(x))).clamp(display.top() - 20.0, display.bottom() + 20.0))
            })
            .collect();
        let farbe = deck(KURVE, 0.28);
        if z.gewaehlt.is_empty() {
            kurve::linie(&p, &pts, 1.0, farbe);
        } else {
            vorbild::gestrichelt(&p, &pts, 1.0, farbe, 5.0, 4.0);
        }
        let ort = pos2(m.x, if v.typ.hat_gain() { a.y_von(gain * punkt_anteil(v.typ)) } else { y0 });
        p.circle_filled(ort, 3.5, deck(KURVE, 0.5));
    }

    // --- Skalen, Frequenzachse oder Klaviatur
    let klaviatur = e.analyzer.klaviatur;
    skalen(&p_alle, plan, e, hinter.hover_pos().filter(|_| hinter.hovered() || z.zieh.is_some()).map(|m| m.x), klaviatur);

    // --- Punkte (die gewählten zuletzt, damit sie oben liegen)
    let mut tat: Option<(u8, Tat)> = None;
    let mut ueber: Option<u8> = None;
    let mut zieh_ende = false;
    let multi = z.gewaehlt.len() > 1;
    for platz in reihenfolge {
        let Some(b) = g.band(platz).cloned() else { continue };
        let farbe = bandfarbe(platz);
        let lage = punkt_lage(&a, &g, &b);
        let sel = z.gewaehlt.contains(&platz);

        // Marke des dynamischen Bereichs auf der zweiten Kurve
        let mut marke_resp = None;
        if b.dynamisch() {
            let ziel = pos2(lage.x, a.y_von((soll::band_gain(&g, &b) + b.dynamik_db) * punkt_anteil(b.typ)).clamp(a.oben - 24.0, plan.feld_unten));
            dynamik_marke(&p, ziel, deck(farbe, dimm * if b.an { 1.0 } else { 0.4 }));
            if !stand.gefroren && (ziel.y - lage.y).abs() > 13.0 {
                let mr = ui.interact(Rect::from_center_size(ziel, vec2(16.0, 14.0)), did.with(("marke", platz)), Sense::drag());
                let name = format!("Band {} Dynamik-Bereich", usize::from(platz) + 1);
                mr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, &name));
                if mr.hovered() || mr.dragged() {
                    ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
                }
                marke_resp = Some(mr);
            }
        }

        let pr = ui.interact(Rect::from_center_size(lage, Vec2::splat(22.0)), did.with(("punkt", platz)), if stand.gefroren { Sense::hover() } else { Sense::click_and_drag() });
        let name = format!("Band {}", usize::from(platz) + 1);
        pr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, &name));
        let aktiv = !stand.gefroren && (pr.hovered() || pr.dragged());
        bandpunkt(&p_alle, lage, farbe, sel, aktiv, b.an, dimm);
        if aktiv {
            ueber = Some(platz);
            ctx.set_cursor_icon(if pr.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }

        // --- ziehen
        let marke_start = marke_resp.as_ref().is_some_and(|m| m.drag_started());
        if pr.drag_started() || marke_start {
            let druck = ui.input(|i| i.pointer.press_origin()).unwrap_or(lage);
            let maus = ui.input(|i| i.pointer.interact_pos()).unwrap_or(druck);
            let anfang = if marke_start { pos2(lage.x, a.y_von((soll::band_gain(&g, &b) + b.dynamik_db) * punkt_anteil(b.typ))) } else { lage };
            // der Weg bis zum Erkennen des Ziehens zählt mit, sonst hinkt der Punkt der Maus nach
            let vor = maus - druck - pr.drag_delta() - marke_resp.as_ref().map(|m| m.drag_delta()).unwrap_or_default();
            zieh_beginnen(&mut z, &g, platz, if marke_start { ZiehArt::Dynamik } else { ZiehArt::Punkt }, anfang, vor, mods.command && !marke_start);
        }
        let zieht = pr.dragged() || marke_resp.as_ref().is_some_and(|m| m.dragged());
        if zieht && let Some(mut zi) = z.zieh.clone().filter(|zi| zi.platz == platz) {
            let delta = pr.drag_delta() + marke_resp.as_ref().map(|m| m.drag_delta()).unwrap_or_default();
            let resp = marke_resp.as_ref().filter(|m| m.dragged()).unwrap_or(&pr);
            zieh_schritt(&ctx, e, u, resp, plan, &g, &mut zi, delta, mods);
            z.zieh = Some(zi);
        }
        if pr.drag_stopped() || marke_resp.as_ref().is_some_and(|m| m.drag_stopped()) {
            z.zieh = None;
            zieh_ende = true;
        }

        // --- klicken
        if pr.clicked() {
            if mods.alt && mods.command {
                let naechste = EqTyp::ALLE[(b.typ as usize + 1) % EqTyp::ALLE.len()];
                art_setzen(&ctx, e, u, &pr, platz, naechste);
            } else if mods.alt && mods.shift {
                // nächste Flanke, reihum
                let stufen = super::flanken_stufen(b.typ);
                if !stufen.is_empty() {
                    let (_, f, steil) = stufen[(super::flanke_stelle(&b) + 1) % stufen.len()].clone();
                    flanke_setzen(&ctx, e, u, &pr, platz, f, steil);
                }
            } else if mods.alt {
                aendern(&ctx, e, u, &pr, eq_param::band(platz, eq_param::AN), if b.an { 0.0 } else { 1.0 });
            } else if mods.command {
                // dazunehmen oder herausnehmen
                if sel {
                    z.gewaehlt.retain(|p| *p != platz);
                } else {
                    z.gewaehlt.push(platz);
                }
            } else if mods.shift && erster.is_some() {
                // Reihe: alle Bänder zwischen dem zuletzt gewählten und diesem (nach Frequenz)
                let f_a = erster.and_then(|p| g.band(p)).map(|x| x.frequenz).unwrap_or(b.frequenz);
                let (lo, hi) = (f_a.min(b.frequenz), f_a.max(b.frequenz));
                let mut reihe: Vec<(f64, u8)> = g.baender.iter().filter(|x| usize::from(x.platz) < EQ_BAENDER && x.frequenz >= lo && x.frequenz <= hi).map(|x| (x.frequenz, x.platz)).collect();
                reihe.sort_by(|x, y| x.0.total_cmp(&y.0));
                z.gewaehlt = reihe.into_iter().map(|x| x.1).filter(|p| *p != platz).collect();
                z.gewaehlt.push(platz);
            } else {
                z.gewaehlt = vec![platz];
            }
        }
        let eben_neu = z.neu.is_some_and(|(p, t)| p == platz && jetzt - t < 0.6);
        if pr.double_clicked() && !eben_neu && !mods.alt && !mods.command {
            z.gewaehlt = vec![platz];
            z.anzeige = Some(platz);
            eingabe_beginnen(&ctx, u, e, platz, eq_param::FREQUENZ);
        }

        // --- Mausrad
        let rasten = widgets::mausrad(ui, &pr) as f64;
        if rasten != 0.0 {
            let fein = mods.shift;
            let ziele: Vec<u8> = if sel { z.gewaehlt.clone() } else { vec![platz] };
            for ziel in ziele {
                let Some(zb) = g.band(ziel) else { continue };
                if mods.command && zb.typ.hat_gain() {
                    aendern(&ctx, e, u, &pr, eq_param::band(ziel, eq_param::GAIN), zehntel(zb.gain_db + rasten * if fein { 0.1 } else { 0.5 }));
                } else if mods.alt && zb.typ.kann_dynamik() {
                    super::dynamik_setzen(&ctx, e, u, &pr, ziel, zehntel(zb.dynamik_db + rasten * if fein { 0.1 } else { 0.5 }));
                } else if matches!(zb.typ, EqTyp::Hochpass | EqTyp::Tiefpass) && !mods.command && !mods.alt {
                    // Hoch- und Tiefpass: Flanke in Stufen, zuletzt die Steilwand
                    flanke_schritt(&ctx, e, u, &pr, zb, rasten.signum() as i32);
                } else if !mods.command && !mods.alt {
                    let q = zb.q * 2f64.powf(rasten * if fein { 0.025 } else { 0.125 });
                    aendern(&ctx, e, u, &pr, eq_param::band(ziel, eq_param::Q), gueltig(q, 3));
                }
            }
        }
        let ablage = super::ablage_voll(&ctx);
        pr.context_menu(|ui| {
            if let Some(t) = band_menue(ui, &b, true, ablage) {
                tat = Some((platz, t));
            }
        });
    }
    if zieh_ende && !z.ohne_bereich_auto {
        bereich_anpassen(e);
    }

    // --- Spitzen greifen: Schilder an den Spitzen; Ziehen legt dort eine Glocke an
    if stand.gefroren {
        let mut ende = false;
        for (i, sp) in stand.spitzen.iter().enumerate() {
            let sr = ui.interact(Rect::from_min_max(pos2(sp.pos.x - 22.0, sp.pos.y - 34.0), pos2(sp.pos.x + 22.0, sp.pos.y + 10.0)), did.with(("spitze", i)), Sense::click_and_drag());
            let text = if klaviatur { klavier::tonname(klavier::ton_von(sp.f).round() as i32) } else { frequenz_schild(sp.f) };
            let name = format!("Spitze {text}");
            sr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, &name));
            vorbild::schild(&p_alle, &PAL, sp.pos - vec2(0.0, 9.0), &text, sr.hovered() || sr.dragged());
            if sr.hovered() || sr.dragged() {
                ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }
            if sr.drag_started() {
                // Glocke mit der Breite der Spitze, Gain aus dem Weg der Maus
                if let Some(platz) = e.band_anlegen(gueltig(sp.f, 3).clamp(eq_param::FREQ_MIN, eq_param::FREQ_MAX)) {
                    setzen(e, eq_param::band(platz, eq_param::Q), sp.q);
                    let neu = gezeigt(&ctx, u, e);
                    let anfang = pos2(sp.pos.x, y0);
                    z.gewaehlt = vec![platz];
                    zieh_beginnen(&mut z, &neu, platz, ZiehArt::Punkt, anfang, Vec2::ZERO, false);
                }
            }
            if sr.dragged() && let Some(mut zi) = z.zieh.clone() {
                // nur der Gain folgt der Maus: Die Frequenz ist die der Spitze
                zi.nur_waagerecht = Some(false);
                let neu = gezeigt(&ctx, u, e);
                let delta = vec2(0.0, sr.drag_delta().y);
                let ohne_alt = egui::Modifiers { alt: true, ..mods };
                zieh_schritt(&ctx, e, u, &sr, plan, &neu, &mut zi, delta, ohne_alt);
                z.zieh = Some(zi);
            }
            if sr.drag_stopped() {
                z.zieh = None;
                ende = true;
            }
        }
        if ende {
            analyzer::greifen_beenden(&ctx, u.plugin_id);
            if !z.ohne_bereich_auto {
                bereich_anpassen(e);
            }
        }
    }

    // --- Hintergrund: anlegen, abwählen, Rahmen, Band aus der Summenkurve ziehen
    if !war_gefroren && !stand.gefroren {
        if hinter.drag_started() {
            let druck = ui.input(|i| i.pointer.press_origin()).unwrap_or_default();
            let an_kurve = kurven.summe_y(druck.x).is_some_and(|y| (y - druck.y).abs() <= 7.0) && druck.x < plan.kurven_rechts;
            if an_kurve {
                // Band auf der Kurve anlegen und gleich ziehen; es beginnt bei 0 dB
                if let Some(platz) = band_anlegen(e, &a, pos2(druck.x, y0), mods.alt) {
                    let neu = gezeigt(&ctx, u, e);
                    z.gewaehlt.clear();
                    let maus = ui.input(|i| i.pointer.interact_pos()).unwrap_or(druck);
                    zieh_beginnen(&mut z, &neu, platz, ZiehArt::Punkt, pos2(druck.x, y0), maus - druck - hinter.drag_delta(), false);
                }
            } else {
                z.rahmen = Some((druck, druck));
            }
        }
        if hinter.dragged() {
            if let Some(mut zi) = z.zieh.clone() {
                let neu = gezeigt(&ctx, u, e);
                zieh_schritt(&ctx, e, u, &hinter, plan, &neu, &mut zi, hinter.drag_delta(), mods);
                z.zieh = Some(zi);
            } else if let (Some((anfang, _)), Some(m)) = (z.rahmen, hinter.interact_pointer_pos()) {
                z.rahmen = Some((anfang, m));
                let r = Rect::from_two_pos(anfang, m);
                z.gewaehlt = g.baender.iter().filter(|b| usize::from(b.platz) < EQ_BAENDER && r.contains(punkt_lage(&a, &g, b))).map(|b| b.platz).collect();
            }
        }
        if hinter.drag_stopped() {
            if z.zieh.take().is_some() && !z.ohne_bereich_auto {
                bereich_anpassen(e);
            }
            z.rahmen = None;
        }
        let stelle = hinter.interact_pointer_pos().filter(|m| m.y < plan.feld_unten + 6.0 && m.x < plan.kurven_rechts);
        if let Some(pos) = stelle {
            let eben_neu = z.neu.is_some_and(|(_, t)| jetzt - t < 0.6);
            let anlegen = if hinter.double_clicked() {
                !eben_neu
            } else if hinter.clicked() {
                // einfacher Klick: legt an, wenn nichts gewählt ist; sonst wählt er nur ab
                mods.command || z.gewaehlt.is_empty()
            } else {
                false
            };
            if anlegen {
                if let Some(platz) = band_anlegen(e, &a, pos, mods.alt) {
                    z.gewaehlt = vec![platz];
                    z.neu = Some((platz, jetzt));
                }
            } else if hinter.clicked() && !hinter.double_clicked() {
                z.gewaehlt.clear();
            }
        }
        let ablage = super::ablage_voll(&ctx);
        let alle = !e.baender.is_empty();
        let mut hinter_tat = None;
        hinter.context_menu(|ui| {
            malen::menue_buendig(ui);
            if malen::menue_eintrag(ui, "Einfügen", "", ablage).clicked() {
                hinter_tat = Some(Tat::Einfuegen);
                ui.close();
            }
            if malen::menue_eintrag(ui, "Alle Bänder kopieren", "", alle).clicked() {
                hinter_tat = Some(Tat::Kopieren);
                ui.close();
            }
            malen::menue_trenner(ui);
            if malen::menue_eintrag(ui, "Angleichen …", "", true).on_hover_text("EQ-Angleich: den Klang eines Bezugs lernen und passende Bänder vorschlagen").clicked() {
                super::angleich::oeffnen(ui.ctx(), u.plugin_id);
                ui.close();
            }
        });
        match hinter_tat {
            Some(Tat::Einfuegen) => {
                let neu = super::einfuegen(&ctx, e);
                if !neu.is_empty() {
                    z.gewaehlt = neu;
                }
            }
            Some(Tat::Kopieren) => super::kopieren(&ctx, e.baender.clone()),
            _ => {}
        }
    }
    if let Some((anfang, ecke)) = z.rahmen {
        let r = Rect::from_two_pos(anfang, ecke);
        p_alle.rect_filled(r, 2.0, deck(hex(0xffffff), 0.06));
        p_alle.rect_stroke(r, 2.0, Stroke::new(1.0, deck(hex(0xffffff), 0.55)), egui::StrokeKind::Inside);
    }

    // --- Rechtsklick-Menü eines Bands: wirkt auf die ganze Auswahl, wenn das Band dazugehört
    if let Some((platz, t)) = tat {
        let ziele: Vec<u8> = if z.gewaehlt.contains(&platz) { z.gewaehlt.clone() } else { vec![platz] };
        match t {
            Tat::Art(typ) => {
                for zp in ziele {
                    art_setzen(&ctx, e, u, &hinter, zp, typ);
                }
            }
            Tat::Param(k, w) => {
                for zp in ziele {
                    aendern(&ctx, e, u, &hinter, eq_param::band(zp, k), w);
                }
            }
            Tat::Flanke(f, steil) => {
                for zp in ziele {
                    flanke_setzen(&ctx, e, u, &hinter, zp, f, steil);
                }
            }
            Tat::Dynamik(db) => {
                for zp in ziele {
                    super::dynamik_setzen(&ctx, e, u, &hinter, zp, db);
                }
            }
            Tat::Teilen => {
                let mut neu = Vec::new();
                for zp in ziele {
                    neu.push(zp);
                    neu.extend(band_teilen(e, zp));
                }
                z.gewaehlt = neu;
            }
            Tat::Kopieren => super::kopieren(&ctx, ziele.iter().filter_map(|zp| e.band(*zp).cloned()).collect()),
            Tat::Einfuegen => {
                let neu = super::einfuegen(&ctx, e);
                if !neu.is_empty() {
                    z.gewaehlt = neu;
                }
            }
            Tat::Loeschen => {
                for zp in ziele {
                    e.band_entfernen(zp);
                    z.gewaehlt.retain(|p| *p != zp);
                }
            }
        }
    }

    // --- Klaviatur
    if klaviatur {
        klavier::leiste(ui, plan, e, u, &z.gewaehlt);
    }

    // --- Parameteranzeige am Punkt: beim Überfahren, beim Ziehen und solange getippt wird
    let tippt = [eq_param::FREQUENZ, eq_param::GAIN, eq_param::Q].iter().any(|k| bedien::eingabe_bei(&ctx, feld_id(u, *k)));
    let ziehend = z.zieh.as_ref().map(|zi| zi.platz);
    let maus = ui.input(|i| i.pointer.hover_pos());
    let kandidat = ziehend.or(ueber).or_else(|| {
        // die Anzeige bleibt, solange die Maus über ihr oder zwischen ihr und dem Punkt ist
        z.anzeige.filter(|platz| {
            tippt || g.band(*platz).is_some_and(|b| {
                let lage = punkt_lage(&a, &g, b);
                let mut flaeche = anzeige_rect(plan, lage).union(Rect::from_center_size(lage, Vec2::splat(22.0)));
                if z.formleiste {
                    flaeche = flaeche.union(formleiste_rect(plan, lage, formen_fuer(b).len()));
                }
                maus.is_some_and(|m| flaeche.expand(3.0).contains(m))
            })
        })
    });
    let vorher = z.anzeige;
    z.anzeige = kandidat.filter(|_| !stand.gefroren && (!z.ohne_parameteranzeige || tippt) && (!multi || ziehend.is_none()));
    if z.anzeige != vorher {
        z.formleiste = false;
    }
    if let Some(platz) = z.anzeige
        && let Some(b) = e.band(platz).cloned()
    {
        let lage = punkt_lage(&a, &gezeigt(&ctx, u, e), &b);
        if let Some(t) = parameteranzeige(ui, plan, e, u, &b, lage, klaviatur, &mut z.formleiste) {
            match t {
                Tat::Loeschen => {
                    e.band_entfernen(platz);
                    z.gewaehlt.retain(|p| *p != platz);
                    z.anzeige = None;
                }
                Tat::Art(typ) => art_setzen(&ctx, e, u, &hinter, platz, typ),
                Tat::Param(k, w) => aendern(&ctx, e, u, &hinter, eq_param::band(platz, k), w),
                Tat::Flanke(f, steil) => flanke_setzen(&ctx, e, u, &hinter, platz, f, steil),
                Tat::Dynamik(db) => super::dynamik_setzen(&ctx, e, u, &hinter, platz, db),
                _ => {}
            }
        }
    }
    zustand_setzen(&ctx, u, z);
}

/// Werteingabe in der Parameteranzeige für den Band-Parameter `k` beginnen (Q in der
/// gewählten Zählung).
fn eingabe_beginnen(ctx: &egui::Context, u: &Umfeld, e: &EqEinstellung, platz: u8, k: u32) {
    if usize::from(platz) >= EQ_BAENDER {
        return;
    }
    let pid = eq_param::band(platz, k);
    let wert = lesen(e, pid);
    let text = if k == eq_param::Q
        && let Some(b) = e.band(platz)
    {
        let z = guete_zaehlung(ctx);
        bedien::eingabe_text(guete_zeigen(z, b, wert), &guete_bereich(z, b))
    } else {
        let Some(bereich) = eq_param::bereich(pid) else { return };
        bedien::eingabe_text(wert, &bereich)
    };
    bedien::eingabe_starten(ctx, feld_id(u, k), &text);
}

/// „281 Hz“, „1,5 kHz“ für das Schild einer Spitze.
fn frequenz_schild(f: f64) -> String {
    if f >= 1000.0 { format!("{} kHz", theme::zahl(f / 1000.0, 1)) } else { format!("{} Hz", theme::zahl(f, 0)) }
}

const ANZEIGE_B: f32 = 140.0;
/// Breite und Höhe eines Felds der Formleiste
const FORM_B: f32 = 17.0;
const FORM_H: f32 = 17.0;

/// Fläche der Leiste mit den Formsymbolen: direkt unter der Parameteranzeige, wie im Vorbild.
fn formleiste_rect(plan: &Plan, lage: Pos2, anzahl: usize) -> Rect {
    let karte = anzeige_rect(plan, lage);
    let b = FORM_B * anzahl as f32;
    let x = (karte.left() + 4.0).min(plan.kurven_rechts - b - 6.0).max(plan.display.left() + 6.0);
    Rect::from_min_size(pos2(x, karte.bottom() + 2.0), vec2(b, FORM_H))
}
const ANZEIGE_H: f32 = 46.0;

/// Fläche der Parameteranzeige zum Punkt bei `lage`: darüber, wenn Platz ist, sonst darunter.
fn anzeige_rect(plan: &Plan, lage: Pos2) -> Rect {
    let lo = plan.display.left() + 6.0;
    let hi = (plan.kurven_rechts - ANZEIGE_B - 6.0).max(lo);
    let x = (lage.x - ANZEIGE_B * 0.5).clamp(lo, hi);
    let oben = lage.y - 14.0 - ANZEIGE_H;
    let y = if oben < plan.display.top() + super::KOPF_ZONE_H + 4.0 { lage.y + 14.0 } else { oben };
    Rect::from_min_size(pos2(x, y), vec2(ANZEIGE_B, ANZEIGE_H))
}

/// Kleines dunkles Feld am Punkt: Frequenz, Gain und Güte (ziehen, Mausrad, Doppelklick zum
/// Tippen), links Ein/Aus und Form, rechts Löschen und das Bandmenü.
#[allow(clippy::too_many_arguments)]
fn parameteranzeige(ui: &mut Ui, plan: &Plan, e: &mut EqEinstellung, u: &Umfeld, b: &EqBand, lage: Pos2, klaviatur: bool, formleiste: &mut bool) -> Option<Tat> {
    use eq_param::*;
    if usize::from(b.platz) >= EQ_BAENDER {
        return None;
    }
    let ctx = ui.ctx().clone();
    let rect = anzeige_rect(plan, lage);
    let id = Id::unique(("osynth-eq-anzeige", u.plugin_id));
    ui.interact(rect, id, Sense::click_and_drag());
    let p = ui.painter().clone();
    vorbild::schatten(&p, rect, 5.0, vec2(0.0, 2.0), 10.0, Color32::from_black_alpha(110));
    p.rect_filled(rect, 5.0, deck(hex(0x26242d), 0.94));
    p.rect_stroke(rect, 5.0, Stroke::new(1.0, hex(0x37363c)), egui::StrokeKind::Inside);
    let platz = b.platz;
    let mut tat = None;

    // links: Ein/Aus, Form; rechts: Löschen, Menü
    let knopf = |x: f32, y: f32| Rect::from_center_size(pos2(x, y), Vec2::splat(16.0));
    let (xl, xr) = (rect.left() + 12.0, rect.right() - 12.0);
    let (yo, yu) = (rect.top() + 12.0, rect.bottom() - 12.0);
    let hilfe = if b.an { "Band ausschalten" } else { "Band einschalten" };
    if vorbild::symbolknopf(ui, &PAL, id.with("an"), knopf(xl, yo), Symbol::Ein, hilfe, Some(if b.an { PAL.akzent } else { PAL.rot_hell }), false).clicked() {
        tat = Some(Tat::Param(AN, if b.an { 0.0 } else { 1.0 }));
    }
    // Formknopf: klappt die Leiste mit den Formsymbolen aus
    let fr = ui.interact(knopf(xl, yu), id.with("form"), Sense::click());
    fr.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *formleiste, "Form wählen"));
    p.rect_filled(fr.rect, 3.0, if fr.hovered() || *formleiste { heller(hex(0x332d35), 16) } else { hex(0x332d35) });
    vorbild::linienzug(&p, fr.rect.center(), 10.0, form_zeichen(b.typ), 1.3, PAL.akzent);
    if fr.clicked() {
        *formleiste = !*formleiste;
    }
    if *formleiste {
        let formen = formen_fuer(b);
        let leiste = formleiste_rect(plan, lage, formen.len());
        ui.interact(leiste, id.with("formleiste"), Sense::click_and_drag());
        vorbild::schatten(&p, leiste, 3.0, vec2(0.0, 2.0), 8.0, Color32::from_black_alpha(110));
        p.rect_filled(leiste, 3.0, hex(0x332d35));
        for (i, t) in formen.into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(leiste.left() + FORM_B * i as f32, leiste.top()), vec2(FORM_B, FORM_H));
            let resp = ui.interact(r, id.with(("form", i)), Sense::click());
            let name = format!("Form {}", t.name());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, t == b.typ, &name));
            if resp.hovered() {
                p.rect_filled(r, 3.0, heller(hex(0x332d35), 22));
            }
            if i > 0 {
                p.line_segment([r.left_top() + vec2(0.0, 3.0), r.left_bottom() - vec2(0.0, 3.0)], Stroke::new(1.0, hex(0x28242b)));
            }
            vorbild::linienzug(&p, r.center(), 11.0, form_zeichen(t), 1.3, if t == b.typ { PAL.akzent } else if resp.hovered() { hex(0xffffff) } else { PAL.zeichen });
            if resp.clicked() {
                tat = Some(Tat::Art(t));
            }
            resp.on_hover_text(t.name());
        }
    }
    // Abhören: solange der Kopfhörer gehalten wird, hört man den Bereich, auf den das Band wirkt
    let hr = knopf(xr - 19.0, yo);
    let hresp = vorbild::symbolknopf(ui, &PAL, id.with("abhoeren"), hr, Symbol::Kopfhoerer, "Band abhören", Some(hex(0xe8e6ec)), false);
    if hresp.is_pointer_button_down_on() {
        super::abhoeren_wuenschen(&ctx, u.plugin_id, osynth_geraete::eq::abhoeren_code(platz, osynth_geraete::eq::Abhoeren::Band));
        p.rect_filled(hr, 4.0, PAL.rot_hell);
        vorbild::symbol(&p, Symbol::Kopfhoerer, hr.center(), 9.0, hex(0xffffff));
    }
    if vorbild::symbolknopf(ui, &PAL, id.with("loeschen"), knopf(xr, yo), Symbol::Kreuz, "Band löschen", None, false).clicked() {
        tat = Some(Tat::Loeschen);
    }
    let mr = vorbild::symbolknopf(ui, &PAL, id.with("menue"), knopf(xr, yu), Symbol::PfeilUnten, "Bandmenü", None, false);
    let ablage = super::ablage_voll(&ctx);
    egui::Popup::menu(&mr).frame(malen::menue_rahmen()).gap(theme::abstand::XS).show(|ui| {
        if let Some(t) = band_menue(ui, b, false, ablage) {
            tat = Some(t);
        }
    });

    // Mitte: drei Zeilen
    let mitte = Rect::from_min_max(pos2(rect.left() + 22.0, rect.top() + 3.0), pos2(rect.right() - 42.0, rect.bottom() - 3.0));
    let zh = mitte.height() / 3.0;
    let mut zeilen: Vec<(u32, String, bool)> = vec![(FREQUENZ, if klaviatur { super::klavier::notenname(b.frequenz) } else { eq_param::bereich(band(platz, FREQUENZ)).map(|x| x.text(b.frequenz)).unwrap_or_default() }, true)];
    let gain_text = if b.typ.hat_gain() { format!("{}{} dB", if b.gain_db > 0.0 { "+" } else { "" }, theme::zahl(b.gain_db, 1)) } else { "—".to_string() };
    zeilen.push((GAIN, gain_text, b.typ.hat_gain()));
    let zaehlung = guete_zaehlung(&ctx);
    zeilen.push((Q, if b.typ.hat_guete() { format!("Q: {}", guete_bereich(zaehlung, b).text(guete_zeigen(zaehlung, b, b.q))) } else { "Q: —".to_string() }, b.typ.hat_guete()));
    let kette: Vec<u32> = zeilen.iter().filter(|z| z.2).map(|z| z.0).collect();
    for (i, (k, text, bedienbar)) in zeilen.into_iter().enumerate() {
        let zr = Rect::from_min_size(pos2(mitte.left(), mitte.top() + zh * i as f32), vec2(mitte.width(), zh));
        let pid = band(platz, k);
        let Some(bereich) = eq_param::bereich(pid) else { continue };
        let fid = feld_id(u, k);
        let wert = lesen(e, pid);
        if bedien::eingabe_bei(&ctx, fid) {
            let name = eq_param::name(pid).unwrap_or_default();
            // Q wird in der gewählten Zählung getippt und innen in der eigenen gespeichert
            let (anzeige_wert, anzeige_bereich) = if k == Q { (guete_zeigen(zaehlung, b, wert), guete_bereich(zaehlung, b)) } else { (wert, bereich) };
            let fa = bedien::zahlenfeld(ui, zr.shrink2(vec2(2.0, 0.0)), fid, &name, &text, anzeige_wert, &anzeige_bereich, PAL.text_hell);
            if let Some(w) = fa.wert {
                let innen = if k == Q { guete_innen(zaehlung, b, w) } else { w };
                aendern(&ctx, e, u, &ui.interact(zr, fid.with("naht"), Sense::hover()), pid, innen);
            }
            if fa.tab {
                let naechster = kette[(kette.iter().position(|x| *x == k).unwrap_or(0) + 1) % kette.len()];
                eingabe_beginnen(&ctx, u, e, platz, naechster);
            }
            continue;
        }
        if !bedienbar {
            p.text(zr.center(), Align2::CENTER_CENTER, text, theme::schrift_medium(theme::FS_NEBEN), PAL.text_aus);
            continue;
        }
        let name = format!("{} am Punkt", eq_param::name(pid).unwrap_or_default());
        let gezeigt = crate::eigen::zeigen(&ctx, u.plugin_id, pid, bereich.normiert(wert));
        let (resp, neu) = vorbild::regler_bedienen(ui, fid.with("zeile"), zr, &name, wert, gezeigt, bereich.normiert(bereich.standard));
        if resp.changed() {
            crate::eigen::bedient(&ctx, &resp, u.plugin_id, pid, gezeigt, neu);
            let w = bereich.wert(neu);
            setzen(e, pid, match k {
                GAIN => zehntel(w),
                _ => gueltig(w, 4),
            });
        }
        if resp.double_clicked() {
            eingabe_beginnen(&ctx, u, e, platz, k);
        }
        if resp.hovered() || resp.dragged() {
            ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        p.text(zr.center(), Align2::CENTER_CENTER, text, theme::schrift_medium(theme::FS_NEBEN), if resp.hovered() || resp.dragged() { hex(0xffffff) } else { hex(0xd2cfd8) });
    }
    tat
}
