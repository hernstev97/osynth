//! Flex Time (OSY-55): Flex-Marker an Audioclips setzen, ziehen und löschen wie in Logic.
//!
//! Eine Funktion für beide Orte: [`bedienen`] zeichnet Transienten und Marker in den Körper
//! eines Audioclips und wertet die Maus aus. Der Audio-Editor ruft sie auf, wenn „Flex“ an ist;
//! das Arrangement ruft [`arrangement_bedienen`] mit dem Werkzeug „Flex“ (OSY-54) auf.
//!
//! Bedienung (Logic Flex Time; alle Werte oben als Konstanten, leicht änderbar):
//! * **Obere Hälfte** an einer Transiente: Marker dort und Anker an der vorigen und der
//!   nächsten Transiente (nur, wo dazwischen noch kein Marker steht). Ohne Transiente in der
//!   Nähe wie die untere Hälfte.
//! * **Untere Hälfte**: ein einzelner Marker an der Maus.
//! * **Ziehen** eines Markers verschiebt seine Stelle im Clip; die Bereiche bis zu den
//!   Nachbarmarkern werden gestreckt bzw. gestaucht. Rastet ein, Alt+Umschalt frei
//!   (Entscheidung 31). Fehlt links oder rechts ein Nachbar, setzt das Ziehen einen Anker an
//!   den Clipanfang bzw. das Clipende (Logic: der Regionsrand wirkt als Anker).
//! * **Doppelklick** auf einen Marker entfernt ihn.
//!
//! Alles ändert nur das Modell (`AudioClip.flex_marker`); Rückgängig läuft über den Verlauf.
//! Transienten werden im Hintergrund erkannt und je Sample zwischengespeichert
//! ([`transienten`]), nie im Audio-Thread.
use crate::bearbeiten as b;
use crate::raster::RasterWahl;
use crate::theme;
use eframe::egui::{self, Color32, Context, CursorIcon, Id, Painter, Rect, Sense, Ui, pos2, vec2};
use osynth_modell::{AudioClip, Clip, ClipInhalt, FLEX_MIN_ABSTAND_S, FlexAbbildung, FlexMarker, Inhalt, SampleVerweis};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Fangbereich eines Markers in Punkten (Ziehen, Doppelklick)
pub const FANG_MARKER: f32 = 5.0;
/// So nah muss die Maus in der oberen Hälfte an einer Transiente sein, damit der Marker dort
/// landet (Punkte)
pub const FANG_TRANSIENTE: f32 = 10.0;
/// Griff oben am Marker (Breite, Höhe in Punkten)
pub const GRIFF: (f32, f32) = (7.0, 5.0);
/// Gestauchte Bereiche grün, gestreckte orange (Logic)
pub fn farbe_gestaucht() -> Color32 { theme::green() }
pub fn farbe_gestreckt() -> Color32 { theme::amber() }

// ------------------------------------------------------------------ Transienten

/// Erkannte Transienten eines Samples (Sekunden im Original, Stärke 0 … 1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SampleTransienten {
    pub dauer_s: f64,
    pub stellen: Vec<(f64, f32)>,
}

#[derive(Clone)]
enum Eintrag {
    Laedt,
    Fertig(Arc<SampleTransienten>),
    Fehler,
}

#[derive(Clone, Default)]
struct Speicher(Arc<Mutex<HashMap<Inhalt, Eintrag>>>);

fn speicher(ctx: &Context) -> Speicher {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Speicher>(Id::unique("osynth-flex-transienten")).clone())
}

/// Projektwechsel: zwischengespeicherte Transienten freigeben.
pub fn zuruecksetzen(ctx: &Context) {
    ctx.data_mut(|d| {
        d.remove_temp::<Speicher>(Id::unique("osynth-flex-transienten"));
    });
}

/// Transienten eines Samples. Fehlen sie, werden sie im Hintergrund erkannt (Datei dekodieren,
/// `osynth_stretch::transienten`); bis dahin `None`, danach zeichnet egui neu.
pub fn transienten(ctx: &Context, s: &SampleVerweis, pfad: impl FnOnce() -> PathBuf) -> Option<Arc<SampleTransienten>> {
    let sp = speicher(ctx);
    let mut m = sp.0.lock().ok()?;
    match m.get(&s.inhalt) {
        Some(Eintrag::Fertig(t)) => return Some(t.clone()),
        Some(Eintrag::Laedt) | Some(Eintrag::Fehler) => return None,
        None => {}
    }
    m.insert(s.inhalt.clone(), Eintrag::Laedt);
    drop(m);
    let pfad = pfad();
    let inhalt = s.inhalt.clone();
    let ctx = ctx.clone();
    let sp2 = sp.clone();
    crate::wellenform::im_hintergrund_rechnen(move || {
        let e = match berechnen(&pfad) {
            Ok(t) => Eintrag::Fertig(Arc::new(t)),
            Err(_) => Eintrag::Fehler,
        };
        if let Ok(mut m) = sp2.0.lock() {
            m.insert(inhalt, e);
        }
        ctx.request_repaint();
    });
    None
}

/// Fertige Transienten direkt eintragen (Tests, Vorschaubilder).
pub fn transienten_eintragen(ctx: &Context, inhalt: Inhalt, t: SampleTransienten) {
    if let Ok(mut m) = speicher(ctx).0.lock() {
        m.insert(inhalt, Eintrag::Fertig(Arc::new(t)));
    }
}

/// Datei dekodieren und Transienten erkennen (blockiert, für Hintergrund-Threads).
pub fn berechnen(pfad: &std::path::Path) -> Result<SampleTransienten, String> {
    let (k, rate) = osynth_engine::sample_lesen(pfad)?;
    let l = k.first().cloned().unwrap_or_default();
    let r = k.get(1).cloned().unwrap_or_else(|| l.clone());
    let sr = rate.max(1) as f64;
    let dauer_s = l.len() as f64 / sr;
    let stellen = osynth_stretch::transienten(&[l, r], rate).into_iter().map(|t| (t.frame as f64 / sr, t.staerke)).collect();
    Ok(SampleTransienten { dauer_s, stellen })
}

// ------------------------------------------------------------------ Lage im Clip

/// Was die Bedienung braucht. `koerper` ist der Clipkörper auf dem Bildschirm (im Arrangement
/// unter der Namenszeile), `px_pro_schlag` der waagrechte Zoom.
pub struct FlexDaten<'a> {
    pub clip: &'a Clip,
    pub tempo: f64,
    /// Takte fürs Einrasten (die Zeitkarte des Projekts)
    pub takte: &'a dyn osynth_modell::Takte,
    pub px_pro_schlag: f64,
    pub raster: RasterWahl,
    pub sample_pfad: &'a dyn Fn(&SampleVerweis) -> PathBuf,
}

/// Neue Flex-Einstellung eines Clips; mit [`Aenderung::anwenden`] übernehmen.
#[derive(Clone, Debug, PartialEq)]
pub struct Aenderung {
    pub flex: bool,
    /// nach `quelle_s` sortiert
    pub marker: Vec<FlexMarker>,
}

impl Aenderung {
    pub fn anwenden(self, a: &mut AudioClip) {
        a.flex = self.flex;
        a.flex_marker = self.marker;
    }
}

struct Lage<'a> {
    r: Rect,
    c: &'a Clip,
    a: &'a AudioClip,
    px: f64,
    /// Sekunden Clipinhalt je Schlag
    sps: f64,
    flex: FlexAbbildung,
}

impl<'a> Lage<'a> {
    fn neu(r: Rect, c: &'a Clip, a: &'a AudioClip, px: f64, tempo: f64) -> Lage<'a> {
        let flex = FlexAbbildung::aus_markern(&a.flex_marker);
        Lage { r, c, a, px: px.max(1e-6), sps: b::sample_sekunden_pro_schlag(a, tempo), flex }
    }

    /// Clipzeit (Schläge) an Bildschirm-x
    fn t(&self, x: f32) -> f64 {
        (x - self.r.min.x) as f64 / self.px
    }

    /// Inhaltssekunden an Bildschirm-x (mit Loop: im Durchgang unter x)
    fn inhalt_s(&self, x: f32) -> f64 {
        self.a.versatz_s + self.c.inhalt_bei(self.t(x)) * self.sps
    }

    /// Alle Bildschirm-x einer Inhaltsstelle, eins je Durchgang
    fn xs(&self, inhalt_s: f64, mut f: impl FnMut(f32)) {
        let ci = (inhalt_s - self.a.versatz_s) / self.sps;
        for ab in self.c.abschnitte() {
            let len = ab.ende - ab.anfang;
            if ci >= ab.inhalt - 1e-9 && ci < ab.inhalt + len {
                f(self.r.min.x + ((ab.anfang + ci - ab.inhalt) * self.px) as f32);
            }
        }
    }

    /// Bildschirmbereiche eines Inhaltsbereichs, je Durchgang
    fn bereiche(&self, c0: f64, c1: f64, mut f: impl FnMut(f32, f32)) {
        let (i0, i1) = ((c0 - self.a.versatz_s) / self.sps, (c1 - self.a.versatz_s) / self.sps);
        for ab in self.c.abschnitte() {
            let (a, e) = (i0.max(ab.inhalt), i1.min(ab.inhalt + ab.ende - ab.anfang));
            if a < e {
                let x = |i: f64| self.r.min.x + ((ab.anfang + i - ab.inhalt) * self.px) as f32;
                f(x(a), x(e));
            }
        }
    }

    /// Inhaltsbereich des ersten Durchgangs (sichtbarer Clipinhalt), Sekunden
    fn sichtbar(&self, dauer_s: Option<f64>) -> (f64, f64) {
        let a = self.a.versatz_s.max(0.0);
        let mut e = a + self.c.durchgang() * self.sps;
        if let Some(d) = dauer_s {
            e = e.min(self.flex.ziel(d));
        }
        (a, e)
    }
}

// ------------------------------------------------------------------ Bedienung

#[derive(Clone, Copy, Debug)]
struct Ziehen {
    /// Marker, der gezogen wird (über seine Stelle im Original erkannt)
    quelle_s: f64,
    /// Durchgang unter der Maus beim Drücken: (Anfang, Inhalt) in Schlägen
    ab_anfang: f64,
    ab_inhalt: f64,
    /// Randanker schon geprüft (beim ersten Bewegen, nicht schon beim Drücken)
    rand: bool,
}

#[derive(Clone, Default)]
struct Zustand {
    ziehen: Option<Ziehen>,
    /// zuletzt angelegter Marker und seine Anker (Doppelklick auf eine leere Stelle nimmt alle
    /// drei wieder weg)
    zuletzt: Option<(f64, Vec<f64>, f64)>,
}

/// Mit dem Werkzeug „Flex“ im Arrangement (OSY-54): wie [`bedienen`]; ist Flex am Clip noch
/// aus, schaltet die erste Änderung es ein (Logic schaltet Flex mit dem Flex-Werkzeug ein).
pub fn arrangement_bedienen(ui: &mut Ui, koerper: Rect, d: &FlexDaten) -> Option<Aenderung> {
    bedienen(ui, koerper, d).map(|mut a| {
        a.flex = true;
        a
    })
}

/// Transienten und Marker zeichnen und die Maus auswerten. Liefert die neue Einstellung, wenn
/// sich etwas geändert hat. Nur für Audioclips; MIDI-Clips ergeben `None`.
pub fn bedienen(ui: &mut Ui, koerper: Rect, d: &FlexDaten) -> Option<Aenderung> {
    let ClipInhalt::Audio(a) = &d.clip.inhalt else { return None };
    if koerper.width() < 2.0 || koerper.height() < 4.0 {
        return None;
    }
    let ctx = ui.ctx().clone();
    let tr = transienten(&ctx, &a.sample, || (d.sample_pfad)(&a.sample));
    let lage = Lage::neu(koerper, d.clip, a, d.px_pro_schlag, d.tempo);
    let id = Id::unique(("osynth-flex", d.clip.id.as_str()));
    let resp = ui.interact(koerper, id, Sense::click_and_drag());
    let mut z: Zustand = ui.data_mut(|m| m.get_temp::<Zustand>(id)).unwrap_or_default();
    let (gedrueckt, unten, mods, jetzt) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.modifiers, i.time));
    let maus = resp.interact_pointer_pos().or(resp.hover_pos());
    let mut marker: Vec<FlexMarker> = a.flex_marker.clone();
    marker.sort_by(|x, y| x.quelle_s.total_cmp(&y.quelle_s));
    let vorher = marker.clone();

    let treffer = |marker: &[FlexMarker], mx: f32| -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (i, m) in marker.iter().enumerate() {
            lage.xs(m.ziel_s, |x| {
                let dx = (x - mx).abs();
                if dx <= FANG_MARKER && best.is_none_or(|b| dx < b.1) {
                    best = Some((i, dx));
                }
            });
        }
        best.map(|b| b.0)
    };
    let obere_haelfte = |y: f32| y < koerper.center().y;

    // Drücken: Marker greifen oder anlegen
    if gedrueckt && resp.is_pointer_button_down_on()
        && let Some(m) = maus
    {
        let t = lage.t(m.x);
        let ab = d.clip.abschnitte().find(|ab| t >= ab.anfang && t < ab.ende).unwrap_or(osynth_modell::Abschnitt { anfang: 0.0, ende: d.clip.laenge, inhalt: 0.0, durchgang: 0 });
        let quelle = match treffer(&marker, m.x) {
            Some(i) => Some(marker[i].quelle_s),
            None => {
                let (neu, anker) = anlegen(&lage, tr.as_deref(), &marker, m.x, obere_haelfte(m.y));
                neu.inspect(|q| {
                    z.zuletzt = Some((*q, anker.clone(), jetzt));
                    for x in anker.iter().chain(std::iter::once(q)) {
                        let ziel = lage.flex.ziel(*x);
                        marker.push(FlexMarker { quelle_s: *x, ziel_s: ziel });
                    }
                    marker.sort_by(|x, y| x.quelle_s.total_cmp(&y.quelle_s));
                })
            }
        };
        if let Some(q) = quelle {
            z.ziehen = Some(Ziehen { quelle_s: q, ab_anfang: ab.anfang, ab_inhalt: ab.inhalt, rand: false });
        }
    }

    // Ziehen: Zielstelle folgt der Maus, rastet ein (Alt+Umschalt frei)
    if let (Some(zh), Some(m), true) = (z.ziehen.as_mut(), maus, unten)
        && resp.dragged()
    {
        if !zh.rand {
            randanker(&lage, tr.as_ref().map(|t| t.dauer_s), &mut marker, zh.quelle_s);
            zh.rand = true;
        }
        let zh = *zh;
        if let Some(i) = marker.iter().position(|x| (x.quelle_s - zh.quelle_s).abs() < 1e-9) {
            let frei = mods.alt && mods.shift;
            let t = lage.t(m.x);
            let t = if frei { t } else { d.raster.einrasten(d.clip.position + t, d.takte) - d.clip.position };
            let ziel = lage.a.versatz_s + (zh.ab_inhalt + (t - zh.ab_anfang)) * lage.sps;
            let links = if i > 0 { marker[i - 1].ziel_s } else { 0.0 };
            let rechts = marker.get(i + 1).map(|x| x.ziel_s).unwrap_or(f64::INFINITY);
            let ziel = ziel.max(links + FLEX_MIN_ABSTAND_S).min(rechts - FLEX_MIN_ABSTAND_S);
            if ziel.is_finite() && ziel > 0.0 {
                marker[i].ziel_s = ziel;
            }
        }
    }
    if !unten {
        z.ziehen = None;
    }

    // Doppelklick auf einen Marker: entfernen (war es gerade angelegt, auch seine Anker)
    if resp.double_clicked()
        && let Some(m) = maus
        && let Some(i) = treffer(&marker, m.x)
    {
        let q = marker[i].quelle_s;
        marker.remove(i);
        if let Some((neu, anker, zeit)) = z.zuletzt.take()
            && (neu - q).abs() < 1e-9
            && jetzt - zeit < 1.0
        {
            marker.retain(|x| !anker.iter().any(|a| (a - x.quelle_s).abs() < 1e-9 && (x.ziel_s - x.quelle_s).abs() < 1e-9));
        }
        z.ziehen = None;
    }

    // Zeichnen mit dem neuen Stand
    let gezogen = z.ziehen.map(|zh| zh.quelle_s);
    let schwebt = if gezogen.is_none() { maus.filter(|m| koerper.contains(*m)).and_then(|m| treffer(&marker, m.x)).map(|i| marker[i].quelle_s) } else { None };
    let mut a_neu = a.clone();
    a_neu.flex = true;
    a_neu.flex_marker = marker.clone();
    let lage_neu = Lage::neu(koerper, d.clip, &a_neu, d.px_pro_schlag, d.tempo);
    let pa = ui.painter().with_clip_rect(koerper.intersect(ui.clip_rect()));
    zeichnen_mit(&pa, &lage_neu, tr.as_deref(), gezogen.or(schwebt));
    // Vorschau beim Überfahren: wo ein Klick Marker anlegen würde
    if gezogen.is_none()
        && schwebt.is_none()
        && let Some(m) = resp.hover_pos()
        && !unten
    {
        let (neu, anker) = anlegen(&lage_neu, tr.as_deref(), &marker, m.x, obere_haelfte(m.y));
        let farbe = theme::deckend(theme::WEISS, 0.51);
        let ppp = pa.pixels_per_point();
        for q in anker.iter().chain(neu.iter()) {
            lage_neu.xs(lage_neu.flex.ziel(*q), |x| {
                crate::malen::vstrich(&pa, x, koerper.min.y, koerper.max.y, farbe);
                let g = Rect::from_center_size(pos2(x, koerper.min.y + GRIFF.1 / 2.0), vec2(GRIFF.0, GRIFF.1));
                pa.rect_stroke(crate::malen::px_rect(g, ppp), theme::ecke_s(), theme::strich(ppp, farbe), egui::StrokeKind::Inside);
            });
        }
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }
    if gezogen.is_some() || schwebt.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    ui.data_mut(|m| m.insert_temp(id, z));

    (marker != vorher).then_some(Aenderung { flex: a.flex, marker })
}

/// Wo ein Klick an `x` Marker anlegt: (neuer Marker, Anker), Stellen im Original. Obere Hälfte
/// an einer Transiente: dort plus Anker an den Nachbartransienten, soweit dazwischen kein Marker
/// steht; sonst ein Marker an der Maus. Nichts, wenn dort schon ein Marker steht.
fn anlegen(lage: &Lage, tr: Option<&SampleTransienten>, marker: &[FlexMarker], x: f32, oben: bool) -> (Option<f64>, Vec<f64>) {
    let zu_nah = |q: f64| q <= FLEX_MIN_ABSTAND_S || marker.iter().any(|m| (m.quelle_s - q).abs() < FLEX_MIN_ABSTAND_S);
    let unter_maus = lage.flex.quelle(lage.inhalt_s(x));
    if oben && let Some(t) = tr {
        // nächste Transiente auf dem Bildschirm
        let mut best: Option<(usize, f32)> = None;
        for (i, (q, _)) in t.stellen.iter().enumerate() {
            lage.xs(lage.flex.ziel(*q), |tx| {
                let dx = (tx - x).abs();
                if dx <= FANG_TRANSIENTE && best.is_none_or(|b| dx < b.1) {
                    best = Some((i, dx));
                }
            });
        }
        if let Some((i, _)) = best {
            let q = t.stellen[i].0;
            if zu_nah(q) {
                return (None, Vec::new());
            }
            let frei = |a: f64, b: f64| !marker.iter().any(|m| m.quelle_s > a.min(b) - 1e-9 && m.quelle_s < a.max(b) + 1e-9);
            let mut anker = Vec::new();
            if i > 0 {
                let v = t.stellen[i - 1].0;
                if frei(v, q) && !zu_nah(v) {
                    anker.push(v);
                }
            }
            if let Some(&(n, _)) = t.stellen.get(i + 1)
                && frei(q, n)
                && !zu_nah(n)
            {
                anker.push(n);
            }
            return (Some(q), anker);
        }
    }
    if zu_nah(unter_maus) || !unter_maus.is_finite() {
        return (None, Vec::new());
    }
    (Some(unter_maus), Vec::new())
}

/// Fehlt links bzw. rechts vom gezogenen Marker ein Nachbar, kommt ein Anker an den Anfang bzw.
/// das Ende des sichtbaren Clipinhalts (wie Logics Regionsränder). Ohne ihn würde das Ziehen
/// den ganzen Rest des Samples verschieben.
fn randanker(lage: &Lage, dauer_s: Option<f64>, marker: &mut Vec<FlexMarker>, q: f64) {
    let Some(m) = marker.iter().find(|m| (m.quelle_s - q).abs() < 1e-9).copied() else { return };
    let (anfang, ende) = lage.sichtbar(dauer_s);
    let links = marker.iter().any(|x| x.quelle_s < q - 1e-9);
    let rechts = marker.iter().any(|x| x.quelle_s > q + 1e-9);
    if !links && anfang > FLEX_MIN_ABSTAND_S && m.ziel_s - anfang > FLEX_MIN_ABSTAND_S {
        marker.push(FlexMarker { quelle_s: lage.flex.quelle(anfang), ziel_s: anfang });
    }
    if !rechts && ende - m.ziel_s > FLEX_MIN_ABSTAND_S && dauer_s.is_none_or(|d| lage.flex.quelle(ende) < d - FLEX_MIN_ABSTAND_S) {
        marker.push(FlexMarker { quelle_s: lage.flex.quelle(ende), ziel_s: ende });
    }
    marker.sort_by(|x, y| x.quelle_s.total_cmp(&y.quelle_s));
}

// ------------------------------------------------------------------ Zeichnen

/// Nur zeichnen (ohne Maus): Transienten grau, Marker hell, gestreckte und gestauchte Bereiche
/// als Streifen am unteren Rand. Für Clips mit Flex an.
pub fn zeichnen(ui: &Ui, koerper: Rect, d: &FlexDaten) {
    let ClipInhalt::Audio(a) = &d.clip.inhalt else { return };
    let tr = transienten(ui.ctx(), &a.sample, || (d.sample_pfad)(&a.sample));
    let lage = Lage::neu(koerper, d.clip, a, d.px_pro_schlag, d.tempo);
    let pa = ui.painter().with_clip_rect(koerper.intersect(ui.clip_rect()));
    zeichnen_mit(&pa, &lage, tr.as_deref(), None);
}

fn zeichnen_mit(pa: &Painter, lage: &Lage, tr: Option<&SampleTransienten>, hell: Option<f64>) {
    let r = lage.r;
    let ppp = pa.pixels_per_point();
    // gestreckt/gestaucht: Streifen am unteren Rand
    let streifen = (3.0f32).min(r.height() / 6.0);
    for (q0, q1, z0, z1) in lage.flex.abschnitte() {
        if !q1.is_finite() {
            continue;
        }
        let f = (z1 - z0) / (q1 - q0);
        if (f - 1.0).abs() < 1e-3 {
            continue;
        }
        let farbe = if f < 1.0 { farbe_gestaucht() } else { farbe_gestreckt() };
        lage.bereiche(z0, z1, |x0, x1| {
            pa.rect_filled(Rect::from_min_max(pos2(x0, r.max.y - streifen), pos2(x1, r.max.y)), 0.0, farbe.gamma_multiply(0.85));
        });
    }
    // Transienten: feine graue Linien, kräftigere heller
    if let Some(t) = tr {
        for &(q, staerke) in &t.stellen {
            let farbe = theme::deckend(theme::WEISS, 0.13 + 0.24 * staerke.clamp(0.0, 1.0));
            lage.xs(lage.flex.ziel(q), |x| crate::malen::vstrich(pa, x, r.min.y, r.max.y - streifen, farbe));
        }
    }
    // Marker: helle Linie mit Griff oben
    for m in &lage.flex.punkte {
        let aktiv = hell.is_some_and(|h| (h - m.quelle_s).abs() < 1e-9);
        let farbe = if aktiv { theme::amber() } else { theme::t_hi() };
        lage.xs(m.ziel_s, |x| {
            let b = (2.0 * ppp).round() / ppp;
            let x0 = crate::malen::px(x - b / 2.0, ppp);
            pa.rect_filled(Rect::from_min_max(pos2(x0, r.min.y), pos2(x0 + b, r.max.y)), 0.0, farbe.gamma_multiply(0.9));
            let g = Rect::from_center_size(pos2(x0 + b / 2.0, r.min.y + GRIFF.1 / 2.0), vec2(GRIFF.0, GRIFF.1));
            pa.rect_filled(crate::malen::px_rect(g, ppp), theme::ecke_s(), farbe);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{Projekt, SpurArt};

    fn clip(versatz_s: f64, marker: Vec<FlexMarker>) -> Clip {
        let mut p = Projekt::neu("F", 120.0);
        let s = SampleVerweis { datei: "x.wav".into(), inhalt: Inhalt::von_bytes(b"x"), bytes: 1 };
        let mut a = AudioClip::neu(s);
        a.quell_tempo = Some(120.0);
        a.versatz_s = versatz_s;
        a.flex = true;
        a.flex_marker = marker;
        p.spur_hinzufuegen("D", SpurArt::Audio).clip_hinzufuegen("D", 0.0, 4.0, ClipInhalt::Audio(a)).clone()
    }

    fn audio(c: &Clip) -> &AudioClip {
        match &c.inhalt {
            ClipInhalt::Audio(a) => a,
            _ => unreachable!(),
        }
    }

    /// 4 Schläge zu 100 px, 120 BPM: 0,5 s je Schlag, 200 px je Sekunde Inhalt.
    #[test]
    fn lage_hin_und_zurueck() {
        let c = clip(0.5, vec![]);
        let l = Lage::neu(Rect::from_min_size(pos2(10.0, 0.0), vec2(400.0, 80.0)), &c, audio(&c), 100.0, 120.0);
        assert!((l.inhalt_s(10.0) - 0.5).abs() < 1e-9, "Clipanfang = Versatz");
        assert!((l.inhalt_s(210.0) - 1.5).abs() < 1e-9);
        let mut xs = Vec::new();
        l.xs(1.5, |x| xs.push(x));
        assert_eq!(xs, vec![210.0]);
        assert_eq!(l.sichtbar(Some(1.8)), (0.5, 1.8), "Ende begrenzt durch das Sample");
    }

    #[test]
    fn randanker_nur_wo_noetig() {
        // Clip beginnt bei 0,5 s im Sample: Ziehen ohne Nachbarn setzt Anker an beide Ränder
        let c = clip(0.5, vec![FlexMarker { quelle_s: 1.0, ziel_s: 1.0 }]);
        let l = Lage::neu(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 80.0)), &c, audio(&c), 100.0, 120.0);
        let mut m = audio(&c).flex_marker.clone();
        randanker(&l, Some(4.0), &mut m, 1.0);
        let q: Vec<f64> = m.iter().map(|x| x.quelle_s).collect();
        assert_eq!(q, vec![0.5, 1.0, 2.5], "Anker am Clipanfang (0,5 s) und Clipende (0,5 + 4 × 0,5 s)");
        // mit Nachbarn: nichts dazu
        let mut m2 = m.clone();
        randanker(&l, Some(4.0), &mut m2, 1.0);
        assert_eq!(m2, m);
        // Clip ab Sample-Anfang, Sample endet vor dem Clip: kein Anker links, rechts nur bis zum Ende
        let c = clip(0.0, vec![FlexMarker { quelle_s: 1.0, ziel_s: 1.0 }]);
        let l = Lage::neu(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 80.0)), &c, audio(&c), 100.0, 120.0);
        let mut m = audio(&c).flex_marker.clone();
        randanker(&l, Some(1.8), &mut m, 1.0);
        assert_eq!(m.len(), 1, "Sample-Ende ist selbst ein Anker: {m:?}");
    }

    #[test]
    fn anlegen_oben_mit_ankern_unten_einzeln() {
        let c = clip(0.0, vec![]);
        let l = Lage::neu(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 80.0)), &c, audio(&c), 100.0, 120.0);
        let tr = SampleTransienten { dauer_s: 2.0, stellen: vec![(0.25, 0.9), (0.5, 0.8), (0.75, 0.3), (1.0, 0.9)] };
        // obere Hälfte, 3 px neben der Transiente bei 0,5 s (x = 100)
        assert_eq!(anlegen(&l, Some(&tr), &[], 103.0, true), (Some(0.5), vec![0.25, 0.75]));
        // untere Hälfte: an der Maus
        let (q, a) = anlegen(&l, Some(&tr), &[], 103.0, false);
        assert!((q.unwrap() - 0.515).abs() < 1e-9 && a.is_empty());
        // ein Marker zwischen Transiente und Nachbar: dort kein Anker
        let m = [FlexMarker { quelle_s: 0.6, ziel_s: 0.6 }];
        assert_eq!(anlegen(&l, Some(&tr), &m, 100.0, true), (Some(0.5), vec![0.25]));
        // schon ein Marker dort: nichts
        let m = [FlexMarker { quelle_s: 0.5, ziel_s: 0.5 }];
        assert_eq!(anlegen(&l, Some(&tr), &m, 100.0, true), (None, vec![]));
    }
}
