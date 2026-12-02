//! EQ-Angleich (Vorbild: EQ Match): Der Kanal-EQ lernt, wie ein Bezug klingt, und schlägt die
//! Bänder vor, die den Eingang dorthin bringen. Die Rechnung steht in
//! `osynth_geraete::eq::angleich`; hier ist der Ablauf in der Oberfläche.
//!
//! Start über die Instanzliste (Menü an der Kachel, wie im Vorbild) oder über das
//! Rechtsklick-Menü im leeren Display. Solange der Angleich offen ist, zeigt das Display statt
//! der Bandpunkte die beiden Langzeitspektren und die Differenz.
//!
//! 1. **Aufnehmen.** Der Eingang wird sofort aufgenommen. Den Bezug wählt das Menü: die
//!    Sidechain, der Ausgang einer anderen Instanz, der eigene Eingang (an einer anderen Stelle
//!    des Stücks) oder ein gespeichertes Spektrum. Beide Aufnahmen lassen sich anhalten und
//!    fortsetzen. Sobald beide stehen, zeigt eine dicke weiße Linie die Differenz.
//! 2. **Anpassen.** Ein Schieber wählt die Zahl der Bänder, Startwert ist der Vorschlag der
//!    Rechnung. Die Bänder stehen als Vorschau im Display.
//! 3. **Fertig** legt sie an, in einem Schritt für Rückgängig.
//!
//! Die Anpassung rechnet in einem eigenen Thread; die Oberfläche fragt das Ergebnis je Bild ab.
//! Gespeicherte Bezugsspektren liegen im Projekt beim Gerät (`EqEinstellung::bezugsspektren`)
//! und stehen allen Kanal-EQs des Projekts zur Wahl.
use super::anzeige::{self, Plan};
use super::{KOPF_ZONE_H, KURVE, PAL, Rahmen, bandfarbe};
use crate::eigen::bedien;
use crate::eigen::kurve;
use crate::eigen::vorbild::{self, Symbol, deck, heller, hex};
use crate::eigen::Umfeld;
use crate::malen;
use crate::theme;
use eframe::egui::{self, Align2, Id, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use osynth_geraete::AbgriffOrt;
use osynth_geraete::eq::angleich::{self as rechnung, Angleich, Differenz, Kurve, Mittelspektrum};
use osynth_geraete::eq::soll;
use osynth_modell::{EQ_ANALYZER_PUNKTE, EQ_BAENDER, EqBand, EqBezugsspektrum, EqEinstellung};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

/// So lange muss eine Aufnahme mindestens sein, bis sie zählt (Sekunden)
pub const MIN_DAUER_S: f64 = 1.0;
/// Nach dieser Dauer ändert sich das gemittelte Spektrum kaum noch: Der Fortschritt ist voll
pub const ZIEL_DAUER_S: f64 = 30.0;
/// Mittlerer Fehler in dB, den der Vorschlag für die Zahl der Bänder einhalten soll
pub const TOLERANZ_DB: f64 = 0.5;
/// Ein Spektrum, dessen lauteste Stelle darunter liegt, gilt als „kein Signal“
const STILLE_DB: f64 = -150.0;
const FELD: Vec2 = vec2(500.0, 104.0);

/// Woher der Bezug kommt.
#[derive(Clone, Debug, PartialEq)]
pub enum Bezug {
    /// externe Sidechain des Geräts
    Sidechain,
    /// Ausgang einer anderen Instanz (`Plugin::id`)
    Instanz(String),
    /// der eigene Eingang, an einer anderen Stelle des Stücks aufgenommen
    Eingang,
    /// ein gespeichertes Spektrum (Name)
    Gespeichert(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Schritt {
    Aufnehmen,
    Anpassen,
}

type Ergebnis = Arc<Mutex<Option<(u64, usize, Angleich)>>>;

struct Stand {
    schritt: Schritt,
    eingang: Mittelspektrum,
    bezug: Mittelspektrum,
    punkte: usize,
    nimmt_eingang: bool,
    nimmt_bezug: bool,
    wahl: Bezug,
    /// gespeichertes Bezugsspektrum, wenn `wahl` eines nennt
    fest: Option<Kurve>,
    differenz: Option<Differenz>,
    /// wofür `differenz` gerechnet wurde (Zahl der gemittelten Fenster von Eingang und Bezug)
    diff_stand: (u64, u64),
    eingang_kurve: Option<Kurve>,
    bezug_kurve: Option<Kurve>,
    anzahl: usize,
    /// Zahl der Bänder, die der Schieber zuletzt verlangt hat (0 = nichts verlangt). Läuft
    /// gerade eine Rechnung, wird der Wunsch danach erfüllt.
    wunsch: usize,
    /// neuer Name des gewählten Bezugsspektrums, solange er getippt wird; `true`: Das Feld
    /// ist gerade aufgegangen (alles markieren)
    umbenennen: Option<(String, bool)>,
    ergebnis: Option<Angleich>,
    /// laufende Nummer der letzten angestoßenen Rechnung
    auftrag: u64,
    rechnet: bool,
    fertig: Ergebnis,
}

impl Stand {
    fn neu(punkte: usize, rate: f64, wahl: Bezug) -> Stand {
        Stand {
            schritt: Schritt::Aufnehmen,
            eingang: Mittelspektrum::neu(punkte, rate),
            bezug: Mittelspektrum::neu(punkte, rate),
            punkte,
            nimmt_eingang: true,
            nimmt_bezug: true,
            wahl,
            fest: None,
            differenz: None,
            diff_stand: (u64::MAX, u64::MAX),
            eingang_kurve: None,
            bezug_kurve: None,
            anzahl: 0,
            wunsch: 0,
            umbenennen: None,
            ergebnis: None,
            auftrag: 0,
            rechnet: false,
            fertig: Arc::new(Mutex::new(None)),
        }
    }

    fn eingang_steht(&self) -> bool {
        self.eingang.dauer_s() >= MIN_DAUER_S && self.eingang_kurve.as_ref().is_some_and(hat_signal)
    }

    fn bezug_steht(&self) -> bool {
        match self.wahl {
            Bezug::Gespeichert(_) => self.fest.is_some(),
            _ => self.bezug.dauer_s() >= MIN_DAUER_S && self.bezug_kurve.as_ref().is_some_and(hat_signal),
        }
    }
}

fn hat_signal(k: &Kurve) -> bool {
    k.db.iter().copied().fold(f64::NEG_INFINITY, f64::max) > STILLE_DB
}

/// Hülle für den Speicher von egui (der will einen Standardwert)
#[derive(Clone, Default)]
struct Halter(Option<Arc<Mutex<Stand>>>);

fn stand_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-eq-angleich", plugin_id))
}

fn offen_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-eq-angleich-offen", plugin_id))
}

/// Angleich für dieses Gerät öffnen: Er beginnt beim Aufnehmen.
pub fn oeffnen(ctx: &egui::Context, plugin_id: &str) {
    ctx.data_mut(|d| {
        d.insert_temp(stand_id(plugin_id), Halter(None));
        d.insert_temp(offen_id(plugin_id), true);
    });
    ctx.request_repaint();
}

/// Angleich schließen, ohne etwas zu übernehmen.
pub fn schliessen(ctx: &egui::Context, plugin_id: &str) {
    ctx.data_mut(|d| {
        d.insert_temp(stand_id(plugin_id), Halter(None));
        d.insert_temp(offen_id(plugin_id), false);
    });
}

pub fn offen(ctx: &egui::Context, plugin_id: &str) -> bool {
    ctx.data(|d| d.get_temp::<bool>(offen_id(plugin_id))).unwrap_or(false)
}

fn stand_von(ctx: &egui::Context, plugin_id: &str) -> Option<Arc<Mutex<Stand>>> {
    ctx.data(|d| d.get_temp::<Halter>(stand_id(plugin_id))).and_then(|h| h.0)
}

fn wahl_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-eq-angleich-wahl", plugin_id))
}

/// Bezug vorgeben (Bilder, Tests; in der Oberfläche wählt das Menü „Bezug“). Gilt ab dem
/// nächsten Bild und beginnt die Aufnahme des Bezugs von vorn.
pub fn bezug_setzen(ctx: &egui::Context, plugin_id: &str, bezug: Bezug) {
    ctx.data_mut(|d| d.insert_temp(wahl_id(plugin_id), Some(bezug)));
}

/// Die Instanz, deren Ausgang gerade der Bezug ist (ihr Analyzer muss mitlaufen).
pub fn bezug_instanz(ctx: &egui::Context, plugin_id: &str) -> Option<String> {
    if !offen(ctx, plugin_id) {
        return None;
    }
    let s = stand_von(ctx, plugin_id)?;
    let s = s.lock().ok()?;
    match &s.wahl {
        Bezug::Instanz(id) if s.schritt == Schritt::Aufnehmen => Some(id.clone()),
        _ => None,
    }
}

/// Aufgenommene Dauer von Eingang und Bezug in Sekunden. Für Tests.
pub fn dauer(ctx: &egui::Context, plugin_id: &str) -> (f64, f64) {
    stand_von(ctx, plugin_id).and_then(|s| s.lock().ok().map(|s| (s.eingang.dauer_s(), s.bezug.dauer_s()))).unwrap_or((0.0, 0.0))
}

/// Die vorgeschlagenen Bänder, sobald die Rechnung fertig ist. Für Tests und Bilder.
pub fn vorschlag(ctx: &egui::Context, plugin_id: &str) -> Option<Vec<EqBand>> {
    let s = stand_von(ctx, plugin_id)?;
    let s = s.lock().ok()?;
    if s.schritt == Schritt::Anpassen && !s.rechnet { s.ergebnis.as_ref().map(|a| a.baender.clone()) } else { None }
}

/// Die Differenz (Bezug minus Eingang) bei der Frequenz `f` in dB, sobald beide Spektren stehen.
pub fn differenz_bei(ctx: &egui::Context, plugin_id: &str, f: f64) -> Option<f64> {
    let s = stand_von(ctx, plugin_id)?;
    let s = s.lock().ok()?;
    s.differenz.as_ref().map(|d| d.kurve.bei(f))
}

/// Anpassung im Hintergrund anstoßen: `anzahl` = 0 fragt nach dem Vorschlag.
fn rechnen(ctx: &egui::Context, s: &mut Stand, anzahl: usize) {
    let Some(d) = s.differenz.clone() else { return };
    s.auftrag += 1;
    s.rechnet = true;
    let (nr, fertig, ctx) = (s.auftrag, s.fertig.clone(), ctx.clone());
    std::thread::spawn(move || {
        let (n, a) = if anzahl == 0 {
            rechnung::anzahl_vorschlagen(&d.kurve, Some(&d.gewicht), TOLERANZ_DB, EQ_BAENDER)
        } else {
            (anzahl, rechnung::baender_bestimmen(&d.kurve, Some(&d.gewicht), anzahl))
        };
        if let Ok(mut f) = fertig.lock() {
            *f = Some((nr, n, a));
        }
        ctx.request_repaint();
    });
}

/// Alle gespeicherten Bezugsspektren des Projekts: (Name, Pegel).
fn gespeicherte(e: &EqEinstellung, rahmen: &Rahmen, plugin_id: &str) -> Vec<EqBezugsspektrum> {
    let mut alle: Vec<EqBezugsspektrum> = e.bezugsspektren.clone();
    for i in rahmen.instanzen.iter().filter(|i| i.plugin_id != plugin_id) {
        for b in &i.einstellung.bezugsspektren {
            if !alle.iter().any(|x| x.name == b.name) {
                alle.push(b.clone());
            }
        }
    }
    alle
}

fn kurve_aus(b: &EqBezugsspektrum) -> Kurve {
    let mut db = b.db.clone();
    db.resize(rechnung::RASTER_PUNKTE, EqBezugsspektrum::BODEN_DB);
    Kurve { db }
}

/// Längster Name eines Bezugsspektrums (Zeichen)
pub const NAME_LAENGE: usize = 40;

/// Bezugsspektrum `alt` dieses Geräts in `neu` umbenennen. Liefert den neuen Namen, wenn es
/// geklappt hat: Er ist nicht leer, höchstens [`NAME_LAENGE`] Zeichen lang und im Projekt
/// (`alle`: die Spektren aller Kanal-EQs) noch frei. Derselbe Name noch einmal ändert nichts.
pub(crate) fn umbenennen(e: &mut EqEinstellung, alle: &[EqBezugsspektrum], alt: &str, neu: &str) -> Option<String> {
    let neu: String = neu.trim().chars().take(NAME_LAENGE).collect();
    if neu.is_empty() || neu == alt || alle.iter().any(|b| b.name == neu) {
        return None;
    }
    let ziel = e.bezugsspektren.iter_mut().find(|b| b.name == alt)?;
    ziel.name = neu.clone();
    Some(neu)
}

/// Zwei Wellenlinien: das Zeichen des Angleichs.
fn zeichen(p: &egui::Painter, c: Pos2, farbe: egui::Color32) {
    for dy in [-4.0, 4.0] {
        let pts: Vec<Pos2> = (0..=16).map(|i| pos2(c.x - 11.0 + 22.0 * i as f32 / 16.0, c.y + dy - 3.5 * (std::f32::consts::TAU * i as f32 / 16.0).sin())).collect();
        p.add(egui::Shape::line(pts, Stroke::new(2.4, farbe)));
    }
}

/// Runder Aufnahmeknopf: roter Punkt = nimmt auf, zwei Striche = angehalten.
fn aufnahmeknopf(ui: &mut Ui, id: Id, rect: Rect, name: &str, an: bool) -> egui::Response {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, name));
    let p = ui.painter();
    p.rect_filled(rect, 5.0, if resp.hovered() { heller(PAL.knopf_hell, 14) } else { PAL.knopf_hell });
    if an {
        p.circle_filled(rect.center(), 5.0, PAL.rot_hell);
    } else {
        for dx in [-3.0, 3.0] {
            p.line_segment([rect.center() + vec2(dx, -4.5), rect.center() + vec2(dx, 4.5)], Stroke::new(2.0, PAL.text_matt));
        }
    }
    resp
}

/// Knopf mit Text (Angleichen, Aufnehmen, Fertig).
fn textfeldknopf(ui: &mut Ui, id: Id, rect: Rect, text: &str, bedienbar: bool) -> egui::Response {
    let resp = ui.interact(rect, id, if bedienbar { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bedienbar, text));
    let p = ui.painter();
    let grund = if !bedienbar { heller(PAL.knopf, -4) } else if resp.hovered() { heller(PAL.knopf_hell, 16) } else { PAL.knopf_hell };
    p.rect_filled(rect, 5.0, grund);
    p.text(rect.center(), Align2::CENTER_CENTER, text, theme::schrift_medium(theme::FS_TEXT), if bedienbar { PAL.text_hell } else { PAL.text_aus });
    resp
}

fn sekunden(s: f64) -> String {
    format!("{} s", theme::zahl(s.min(999.0), 0))
}

/// Display und Feld des Angleichs. Das Display hat schon seinen Hintergrund.
pub(crate) fn zeichnen(ui: &mut Ui, plan: &Plan, e: &mut EqEinstellung, u: &Umfeld, rahmen: &Rahmen) {
    let ctx = ui.ctx().clone();
    let id = stand_id(u.plugin_id);
    let rate = u.geteilt.map(|t| t.anzeige.abtastrate.load(Ordering::Relaxed)).filter(|r| *r > 0).unwrap_or(48_000) as f64;
    let punkte = EQ_ANALYZER_PUNKTE[(e.analyzer.aufloesung as usize).min(EQ_ANALYZER_PUNKTE.len() - 1)];
    let zeiger: Arc<Mutex<Stand>> = match stand_von(&ctx, u.plugin_id) {
        Some(z) => z,
        None => {
            // ist am Gerät eine Sidechain gewählt, ist sie der Bezug; sonst die erste andere Instanz
            let wahl = if u.sidechain_gewaehlt { Bezug::Sidechain } else { rahmen.instanzen.iter().find(|i| i.plugin_id != u.plugin_id).map(|i| Bezug::Instanz(i.plugin_id.clone())).unwrap_or(Bezug::Sidechain) };
            let z = Arc::new(Mutex::new(Stand::neu(punkte, rate, wahl)));
            ctx.data_mut(|d| d.insert_temp(id, Halter(Some(z.clone()))));
            z
        }
    };
    let Ok(mut s) = zeiger.lock() else { return };
    if s.punkte != punkte {
        // Auflösung des Analyzers geändert: von vorn
        let wahl = s.wahl.clone();
        *s = Stand::neu(punkte, rate, wahl);
    }

    // --- aufnehmen
    if s.schritt == Schritt::Aufnehmen {
        if let Some(t) = u.geteilt {
            if s.nimmt_eingang {
                s.eingang.aufnehmen(t.anzeige.abgriff(AbgriffOrt::Vor));
            }
            if s.nimmt_bezug {
                match s.wahl.clone() {
                    Bezug::Sidechain => {
                        s.bezug.aufnehmen(t.anzeige.abgriff(AbgriffOrt::Sidechain));
                    }
                    Bezug::Eingang => {
                        s.bezug.aufnehmen(t.anzeige.abgriff(AbgriffOrt::Vor));
                    }
                    Bezug::Instanz(pid) => {
                        if let Some(g) = rahmen.instanzen.iter().find(|i| i.plugin_id == pid).and_then(|i| i.geteilt.as_ref()) {
                            g.anzeige.analyzer_an.store(true, Ordering::Relaxed);
                            s.bezug.aufnehmen(g.anzeige.abgriff(AbgriffOrt::Nach));
                        }
                    }
                    Bezug::Gespeichert(_) => {}
                }
            }
        }
        let stand = (s.eingang.fenster_anzahl(), s.bezug.fenster_anzahl());
        if stand != s.diff_stand {
            s.diff_stand = stand;
            s.eingang_kurve = (stand.0 > 0).then(|| s.eingang.kurve(rechnung::GLAETTUNG_OKTAVEN));
            s.bezug_kurve = match (&s.wahl, &s.fest) {
                (Bezug::Gespeichert(_), Some(k)) => Some(k.clone()),
                _ => (stand.1 > 0).then(|| s.bezug.kurve(rechnung::GLAETTUNG_OKTAVEN)),
            };
            s.differenz = match (&s.eingang_kurve, &s.bezug_kurve) {
                (Some(a), Some(b)) if s.eingang_steht() && s.bezug_steht() => Some(rechnung::differenz(a, b)),
                _ => None,
            };
        }
        if s.nimmt_eingang || (s.nimmt_bezug && !matches!(s.wahl, Bezug::Gespeichert(_))) {
            // die Abgriffe fassen gut eine halbe Sekunde: regelmäßig abholen
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }
    // --- Ergebnis der Rechnung abholen
    let neu = s.fertig.lock().ok().and_then(|mut f| f.take());
    if let Some((nr, n, a)) = neu
        && nr == s.auftrag
    {
        s.anzahl = n;
        s.ergebnis = Some(a);
        s.rechnet = false;
    }

    // --- Display
    let a = plan.a;
    let p = kurve::beschnitten(ui, plan.display);
    anzeige::raster(&p, plan);
    anzeige::skalen(&p, plan, e, None, false);
    let pk = p.with_clip_rect(Rect::from_min_max(plan.display.min, pos2(plan.kurven_rechts, plan.display.bottom())).intersect(p.clip_rect()));
    // die Langzeitspektren auf der grauen Skala, mit der Neigung des Analyzers
    let spektrum = |k: &Kurve, farbe: egui::Color32, fuellen: bool| {
        if !hat_signal(k) {
            return;
        }
        // mit der Neigung des Analyzers, die lauteste Stelle auf −35 dB der grauen Skala gerückt
        // (die Kurven sind Leistung je Sechstel-Oktave, ihr Pegel sagt für sich nichts)
        let geneigt: Vec<f64> = (0..k.db.len()).map(|i| k.db[i] + e.analyzer.neigung * (rechnung::raster_frequenz(i) / 1000.0).log2()).collect();
        let spitze = geneigt.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let pts: Vec<Pos2> = geneigt
            .iter()
            .enumerate()
            .map(|(i, d)| pos2(a.x_von(rechnung::raster_frequenz(i)), super::analyzer::y_grau(plan, e.analyzer.bereich_db, (d - spitze - 35.0) as f32).min(plan.display.bottom() + 20.0)))
            .collect();
        if fuellen {
            vorbild::flaeche_unter(&pk, &pts, plan.display.bottom(), deck(farbe, 0.10), deck(farbe, 0.03));
        }
        kurve::linie(&pk, &pts, 1.2, deck(farbe, 0.75));
    };
    if let Some(k) = &s.eingang_kurve {
        spektrum(k, hex(0xbdb9c4), true);
    }
    if let Some(k) = &s.bezug_kurve {
        spektrum(k, hex(0xe07a7a), true);
    }
    // die eigene Kurve bleibt als Anhalt stehen
    let n = ((plan.kurven_rechts - plan.display.left()) / 2.0) as usize;
    let fr: Vec<f64> = (0..=n).map(|i| a.f_von(plan.display.left() + 2.0 * i as f32)).collect();
    let eigen: Vec<f32> = fr.iter().map(|f| soll::gesamt_db(e, *f) as f32).collect();
    kurve::linie(&pk, &kurve::punkte(&a, &fr, &eigen), 2.0, deck(KURVE, if s.schritt == Schritt::Anpassen { 0.25 } else { 0.5 }));
    // Vorschau der vorgeschlagenen Bänder: ihre Summe und ihre Punkte
    if s.schritt == Schritt::Anpassen
        && let Some(erg) = &s.ergebnis
    {
        // nur die neuen Bänder: Ihre Summe soll der weißen Linie folgen
        let summe: Vec<f32> = fr.iter().map(|f| erg.baender.iter().map(|b| soll::band_db(b, b.gain_db, *f)).sum::<f64>() as f32).collect();
        let pts = kurve::punkte(&a, &fr, &summe);
        kurve::flaeche(&pk, &pts, a.y_von(0.0), deck(KURVE, 0.08));
        kurve::linie(&pk, &pts, 2.5, KURVE);
        // jedes Band dünn in seiner Farbe, darauf sein Punkt
        let plaetze: Vec<u8> = (0..EQ_BAENDER as u8).filter(|pl| e.band(*pl).is_none()).collect();
        for (b, platz) in erg.baender.iter().zip(&plaetze) {
            let einzeln: Vec<f32> = fr.iter().map(|f| soll::band_db(b, b.gain_db, *f) as f32).collect();
            kurve::linie(&pk, &kurve::punkte(&a, &fr, &einzeln), 1.0, deck(bandfarbe(*platz), 0.6));
        }
        let mut frei = plaetze.into_iter();
        for b in &erg.baender {
            let Some(platz) = frei.next() else { break };
            let lage = pos2(a.x_von(b.frequenz), a.y_von(b.gain_db * super::punkt_anteil(b.typ)).clamp(a.oben - 20.0, plan.feld_unten));
            pk.circle_filled(lage, 6.5, hex(0x0d0d0f));
            pk.circle_filled(lage, 5.5, bandfarbe(platz));
        }
    }
    // die Differenz: dicke weiße Linie auf der gelben Skala
    if let Some(d) = &s.differenz {
        let pts: Vec<Pos2> = (0..d.kurve.db.len()).map(|i| pos2(a.x_von(rechnung::raster_frequenz(i)), a.y_von(d.kurve.db[i]).clamp(plan.display.top() - 20.0, plan.display.bottom() + 20.0))).collect();
        kurve::linie(&pk, &pts, 3.0, hex(0xffffff));
    }

    // --- Feld oben in der Mitte
    let rect = Rect::from_min_size(pos2((plan.display.center().x - FELD.x * 0.5).max(plan.display.left() + 8.0), plan.display.top() + KOPF_ZONE_H + 14.0), FELD);
    let fid = Id::unique(("osynth-eq-angleichfeld", u.plugin_id));
    ui.interact(rect, fid, Sense::click_and_drag());
    let pf = ui.painter().clone();
    vorbild::schatten(&pf, rect, 8.0, vec2(0.0, 4.0), 18.0, egui::Color32::from_black_alpha(150));
    pf.rect_filled(rect, 8.0, deck(heller(PAL.klappe, 6), 0.97));
    pf.rect_stroke(rect, 8.0, Stroke::new(1.0, PAL.leiste_kante), egui::StrokeKind::Inside);
    zeichen(&pf, pos2(rect.left() + 30.0, rect.top() + 30.0), PAL.akzent);
    let mut schliessen = vorbild::symbolknopf(ui, &PAL, fid.with("zu"), Rect::from_center_size(pos2(rect.right() - 16.0, rect.top() + 16.0), Vec2::splat(18.0)), Symbol::Kreuz, "Angleich schließen", None, false).clicked();
    let text = |zeile: usize, t: &str, farbe: egui::Color32| {
        pf.text(pos2(rect.left() + 58.0, rect.top() + 16.0 + 16.0 * zeile as f32), Align2::LEFT_CENTER, t, theme::schrift(theme::FS_TEXT), farbe);
    };
    let reihe_y = rect.bottom() - 30.0;
    let mut uebernehmen = false;
    match s.schritt {
        Schritt::Aufnehmen => {
            let (es, bs) = (s.eingang_steht(), s.bezug_steht());
            let fest = matches!(s.wahl, Bezug::Gespeichert(_));
            if u.geteilt.is_none() {
                text(0, "Das Gerät rechnet noch nicht: Es kommt kein Signal an.", PAL.text);
            } else if s.eingang.dauer_s() >= MIN_DAUER_S && !es {
                text(0, "Am Eingang kommt kein Signal an. Läuft die Wiedergabe?", PAL.text);
            } else if !fest && s.bezug.dauer_s() >= MIN_DAUER_S && !bs {
                text(0, "Am Bezug kommt kein Signal an.", PAL.text);
                text(1, "Ist die Sidechain gewählt, spielt die andere Spur?", PAL.text_schwach);
            } else {
                text(0, "Der Angleich nimmt Eingang und Bezug auf. Aufnehmen lässt", PAL.text);
                text(1, "sich anhalten und fortsetzen. „Angleichen“, wenn beide stehen.", PAL.text);
            }
            // Eingang
            let er = Rect::from_min_size(pos2(rect.left() + 14.0, reihe_y), vec2(30.0, 22.0));
            let nimmt = s.nimmt_eingang;
            if aufnahmeknopf(ui, fid.with("eingang"), er, "Eingang aufnehmen", nimmt).clicked() {
                s.nimmt_eingang = !nimmt;
            }
            let fortschritt = |x0: f32, x1: f32, dauer: f64, steht: bool| {
                let bahn = Rect::from_min_max(pos2(x0, rect.bottom() - 6.0), pos2(x1, rect.bottom() - 4.0));
                pf.rect_filled(bahn, 1.0, PAL.bahn);
                let anteil = (dauer / ZIEL_DAUER_S).clamp(0.0, 1.0) as f32;
                pf.rect_filled(Rect::from_min_max(bahn.min, pos2(bahn.left() + bahn.width() * anteil, bahn.bottom())), 1.0, if steht { PAL.akzent } else { PAL.text_aus });
            };
            pf.text(pos2(er.right() + 6.0, er.center().y), Align2::LEFT_CENTER, format!("Eingang  {}", sekunden(s.eingang.dauer_s())), theme::schrift(theme::FS_NEBEN), if es { PAL.text } else { PAL.text_schwach });
            fortschritt(er.left(), er.right() + 80.0, s.eingang.dauer_s(), es);
            // Bezug: Wahl und Aufnahme
            let wr = Rect::from_min_size(pos2(rect.left() + 136.0, reihe_y), vec2(150.0, 22.0));
            let name = match &s.wahl {
                Bezug::Sidechain => "Sidechain".to_string(),
                Bezug::Eingang => "Eingang".to_string(),
                Bezug::Instanz(pid) => rahmen.instanzen.iter().find(|i| i.plugin_id == *pid).map(|i| i.kanal_name.clone()).unwrap_or_else(|| "?".into()),
                Bezug::Gespeichert(n) => n.clone(),
            };
            let bname = format!("Bezug: {name}");
            // Umbenennen: An der Stelle des Knopfs steht ein Textfeld (Enter übernimmt, Esc bricht ab)
            if let Some((mut text, neu)) = s.umbenennen.take() {
                let te_id = fid.with("name");
                pf.rect_filled(wr, 5.0, PAL.bahn);
                pf.rect_stroke(wr, 5.0, Stroke::new(1.0, PAL.akzent), egui::StrokeKind::Inside);
                let te = egui::TextEdit::singleline(&mut text).id(te_id).char_limit(NAME_LAENGE).font(theme::schrift(theme::FS_TEXT)).frame(egui::Frame::NONE).margin(vec2(6.0, 2.0)).text_color(PAL.text_hell);
                let tresp = ui.put(wr, te);
                tresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Name des Bezugsspektrums"));
                if neu {
                    tresp.request_focus();
                    let mut st = egui::TextEdit::load_state(&ctx, te_id).unwrap_or_default();
                    st.cursor.set_char_range(Some(egui::text::CCursorRange::select_all_str(&text)));
                    egui::TextEdit::store_state(&ctx, te_id, st);
                }
                let (esc, enter) = ui.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::Escape), i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)));
                if esc {
                    // nichts ändern
                } else if enter || (tresp.lost_focus() && !neu) {
                    let alle = gespeicherte(e, rahmen, u.plugin_id);
                    if let Bezug::Gespeichert(alt) = s.wahl.clone()
                        && let Some(neuer) = umbenennen(e, &alle, &alt, &text)
                    {
                        s.wahl = Bezug::Gespeichert(neuer);
                    }
                } else {
                    s.umbenennen = Some((text, false));
                }
            }
            let wresp = if s.umbenennen.is_some() {
                // der Knopf ruht, solange getippt wird (kein Menü unter dem Textfeld)
                ui.interact(Rect::NOTHING, fid.with("bezug"), Sense::hover())
            } else {
                let r = vorbild::textknopf(ui, &PAL, fid.with("bezug"), wr, vorbild::Vorsatz::Nichts, &name, &bname, true);
                vorbild::symbol(&pf, Symbol::PfeilUnten, pos2(wr.right() - 12.0, wr.center().y), 8.0, PAL.text_matt);
                r
            };
            let gesichert = gespeicherte(e, rahmen, u.plugin_id);
            let mut neue_wahl: Option<Bezug> = ctx.data_mut(|d| d.get_temp_mut_or_default::<Option<Bezug>>(wahl_id(u.plugin_id)).take());
            // das gewählte Spektrum gibt es nicht mehr (gelöscht, umbenannt und zurückgenommen):
            // zurück auf den eigenen Eingang
            if neue_wahl.is_none()
                && let Bezug::Gespeichert(n) = &s.wahl
                && !gesichert.iter().any(|b| b.name == *n)
            {
                neue_wahl = Some(Bezug::Eingang);
            }
            let mut sichern = false;
            let kann_sichern = es;
            // Umbenennen und Löschen gelten dem gewählten Spektrum; es muss bei diesem Gerät liegen
            let gewaehlt_fest = match &s.wahl {
                Bezug::Gespeichert(n) => Some((n.clone(), e.bezugsspektren.iter().any(|b| b.name == *n))),
                _ => None,
            };
            let (mut umbenennen_beginnen, mut loeschen) = (false, false);
            egui::Popup::menu(&wresp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(280.0).show(|ui| {
                malen::menue_buendig(ui);
                ui.set_min_width(280.0 - theme::abstand::L);
                malen::menue_titel(ui, "Bezug");
                if bedien::eintrag(ui, "Eingang", s.wahl == Bezug::Eingang).clicked() {
                    neue_wahl = Some(Bezug::Eingang);
                    ui.close();
                }
                if bedien::eintrag(ui, "Sidechain", s.wahl == Bezug::Sidechain).clicked() {
                    neue_wahl = Some(Bezug::Sidechain);
                    ui.close();
                }
                let andere: Vec<_> = rahmen.instanzen.iter().filter(|i| i.plugin_id != u.plugin_id).collect();
                if !andere.is_empty() {
                    malen::menue_trenner(ui);
                    malen::menue_titel(ui, "Andere Instanz");
                    for i in andere {
                        if bedien::eintrag(ui, &i.kanal_name, s.wahl == Bezug::Instanz(i.plugin_id.clone())).clicked() {
                            neue_wahl = Some(Bezug::Instanz(i.plugin_id.clone()));
                            ui.close();
                        }
                    }
                }
                malen::menue_trenner(ui);
                if malen::menue_eintrag(ui, "Eingang als Bezugsspektrum sichern", "", kann_sichern).clicked() {
                    sichern = true;
                    ui.close();
                }
                malen::menue_titel(ui, "Gespeichert");
                if gesichert.is_empty() {
                    malen::menue_eintrag(ui, "(keine gespeicherten Bezugsspektren)", "", false);
                }
                for b in &gesichert {
                    if bedien::eintrag(ui, &b.name, s.wahl == Bezug::Gespeichert(b.name.clone())).clicked() {
                        neue_wahl = Some(Bezug::Gespeichert(b.name.clone()));
                        ui.close();
                    }
                }
                if let Some((n, hier)) = &gewaehlt_fest {
                    malen::menue_trenner(ui);
                    if malen::menue_eintrag(ui, &format!("„{n}“ umbenennen …"), "", *hier).clicked() {
                        umbenennen_beginnen = true;
                        ui.close();
                    }
                    if malen::menue_eintrag(ui, &format!("„{n}“ löschen"), "", *hier).clicked() {
                        loeschen = true;
                        ui.close();
                    }
                    if !*hier {
                        malen::menue_eintrag(ui, "(liegt bei einer anderen Instanz)", "", false);
                    }
                }
            });
            if let Some((n, true)) = &gewaehlt_fest {
                if umbenennen_beginnen {
                    s.umbenennen = Some((n.clone(), true));
                }
                if loeschen {
                    e.bezugsspektren.retain(|b| b.name != *n);
                    // ohne das Spektrum gilt wieder der eigene Eingang als Bezug
                    neue_wahl = Some(Bezug::Eingang);
                }
            }
            if sichern
                && let Some(k) = &s.eingang_kurve
            {
                // Name aus dem Kanal und einer laufenden Nummer, die im Projekt noch frei ist
                let mut nr = 1;
                let name = loop {
                    let n = format!("{} {nr}", rahmen.kanal_name);
                    if !gesichert.iter().any(|b| b.name == n) {
                        break n;
                    }
                    nr += 1;
                };
                e.bezugsspektren.push(EqBezugsspektrum::neu(&name, &k.db));
            }
            if let Some(w) = neue_wahl
                && w != s.wahl
            {
                s.fest = match &w {
                    Bezug::Gespeichert(n) => gesichert.iter().find(|b| b.name == *n).map(kurve_aus),
                    _ => None,
                };
                s.wahl = w;
                s.bezug.zuruecksetzen();
                s.nimmt_bezug = true;
                s.diff_stand = (u64::MAX, u64::MAX);
            }
            let br = Rect::from_min_size(pos2(wr.right() + 6.0, reihe_y), vec2(30.0, 22.0));
            if !fest {
                let nimmt = s.nimmt_bezug;
                if aufnahmeknopf(ui, fid.with("bezug-auf"), br, "Bezug aufnehmen", nimmt).clicked() {
                    s.nimmt_bezug = !nimmt;
                }
                pf.text(pos2(br.right() + 6.0, br.center().y), Align2::LEFT_CENTER, sekunden(s.bezug.dauer_s()), theme::schrift(theme::FS_NEBEN), if bs { PAL.text } else { PAL.text_schwach });
                fortschritt(wr.left(), br.right(), s.bezug.dauer_s(), bs);
            }
            let mr = Rect::from_min_size(pos2(rect.right() - 104.0, reihe_y), vec2(92.0, 22.0));
            if textfeldknopf(ui, fid.with("angleichen"), mr, "Angleichen ›", es && bs && s.differenz.is_some()).clicked() {
                s.schritt = Schritt::Anpassen;
                s.ergebnis = None;
                s.wunsch = 0;
                rechnen(&ctx, &mut s, 0);
            }
        }
        Schritt::Anpassen => {
            text(0, "Der Schieber wählt, mit wie vielen Bändern die Differenz", PAL.text);
            text(1, "nachgebildet wird. „Fertig“ legt die Bänder an.", PAL.text);
            let zr = Rect::from_min_size(pos2(rect.left() + 14.0, reihe_y), vec2(96.0, 22.0));
            if textfeldknopf(ui, fid.with("zurueck"), zr, "‹ Aufnehmen", true).clicked() {
                s.schritt = Schritt::Aufnehmen;
                s.ergebnis = None;
                s.rechnet = false;
                s.wunsch = 0;
                s.auftrag += 1;
            }
            // Zahl der Bänder: 1 … so viele, wie Plätze frei sind
            let frei = (0..EQ_BAENDER as u8).filter(|pl| e.band(*pl).is_none()).count().max(1);
            let sr = Rect::from_min_size(pos2(zr.right() + 18.0, reihe_y + 7.0), vec2(150.0, 8.0));
            let n = if s.wunsch != 0 { s.wunsch } else { s.anzahl }.clamp(1, frei);
            let wert = if frei > 1 { (n - 1) as f64 / (frei - 1) as f64 } else { 0.0 };
            // beim Ziehen gilt die rohe Stellung des Schiebers: Sonst rundet jedes Bild auf die
            // alte Zahl zurück, und langsames Ziehen käme nie beim nächsten Band an
            let (sid, rid) = (fid.with("anzahl"), fid.with("anzahl-roh"));
            let zieht = ctx.dragged_id() == Some(sid);
            let gezeigt = if zieht { ctx.data(|d| d.get_temp::<f64>(rid)).unwrap_or(wert) } else { wert };
            let (sresp, neu) = vorbild::schieber(ui, &PAL, sid, sr, "Zahl der Bänder", n as f64, gezeigt, wert);
            if sresp.changed() && frei > 1 {
                ctx.data_mut(|d| d.insert_temp(rid, neu));
                s.wunsch = 1 + (neu * (frei - 1) as f64).round() as usize;
            } else if !zieht {
                ctx.data_mut(|d| d.insert_temp(rid, wert));
            }
            // die Rechnung läuft im Hintergrund; ein Wunsch, der währenddessen kommt, ist danach dran
            if !s.rechnet && s.wunsch != 0 {
                let ziel = s.wunsch;
                s.wunsch = 0;
                if ziel != s.anzahl {
                    s.anzahl = ziel;
                    rechnen(&ctx, &mut s, ziel);
                }
            }
            vorbild::schieber_knauf(&pf, &PAL, sr, neu, vorbild::Knauf::Griff, sresp.hovered() || sresp.dragged());
            pf.text(pos2(sr.right() + 14.0, sr.center().y), Align2::LEFT_CENTER, if s.rechnet && s.ergebnis.is_none() { "…".to_string() } else { format!("{}", s.ergebnis.as_ref().map(|a| a.baender.len()).unwrap_or(n)) }, theme::schrift_semibold(theme::FS_BASIS), PAL.akzent);
            malen::text_gesperrt(&pf, pos2(sr.center().x, sr.bottom() + 9.0), Align2::CENTER_CENTER, "ZAHL DER BÄNDER", theme::schrift(theme::FS_MIKRO), PAL.text_schwach, 0.6);
            let fr2 = Rect::from_min_size(pos2(rect.right() - 92.0, reihe_y), vec2(80.0, 22.0));
            uebernehmen = textfeldknopf(ui, fid.with("fertig"), fr2, "Fertig", s.ergebnis.is_some() && !s.rechnet).clicked();
            if s.rechnet {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
            }
        }
    }
    if uebernehmen
        && let Some(erg) = s.ergebnis.clone()
    {
        // alle Bänder in einem Bild: ein Schritt für Rückgängig
        let mut neu = Vec::new();
        for b in erg.baender {
            let Some(platz) = e.band_anlegen(b.frequenz) else { break };
            if let Some(ziel) = e.band_mut(platz) {
                *ziel = EqBand { platz, ..b };
                neu.push(platz);
            }
        }
        super::zustand_aendern(&ctx, u.plugin_id, |z| z.gewaehlt = neu);
        schliessen = true;
    }
    drop(s);
    if schliessen {
        self::schliessen(&ctx, u.plugin_id);
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bezugsspektrum_umbenennen() {
        let mut e = EqEinstellung::default();
        e.bezugsspektren.push(EqBezugsspektrum::neu("Stimme 1", &[-40.0; 4]));
        e.bezugsspektren.push(EqBezugsspektrum::neu("Stimme 2", &[-50.0; 4]));
        let fremd = EqBezugsspektrum::neu("Bass 1", &[-30.0; 4]);
        // umbenennen mit der Liste aller Spektren des Projekts, wie sie vor dem Aufruf steht
        let um = |e: &mut EqEinstellung, alt: &str, neu: &str| {
            let alle: Vec<EqBezugsspektrum> = e.bezugsspektren.iter().cloned().chain([fremd.clone()]).collect();
            umbenennen(e, &alle, alt, neu)
        };
        // neuer, freier Name: gekürzt um Leerzeichen am Rand
        assert_eq!(um(&mut e, "Stimme 1", "  Refrain  "), Some("Refrain".into()));
        assert_eq!(e.bezugsspektren[0].name, "Refrain");
        assert_eq!(e.bezugsspektren[0].db, [-40.0; 4], "Umbenennen ändert die Pegel");
        // leer, derselbe Name, ein vergebener Name (auch bei einer anderen Instanz): nichts
        for name in ["", "   ", "Refrain", "Stimme 2", "Bass 1"] {
            assert_eq!(um(&mut e, "Refrain", name), None, "{name:?}");
        }
        assert_eq!(e.bezugsspektren[0].name, "Refrain");
        // ein Spektrum, das nicht bei diesem Gerät liegt, lässt sich hier nicht umbenennen
        assert_eq!(um(&mut e, "Bass 1", "Neu"), None);
        // lange Namen werden gekappt
        let lang = "x".repeat(100);
        let neu = um(&mut e, "Refrain", &lang).unwrap();
        assert_eq!(neu.chars().count(), NAME_LAENGE);
    }
}
