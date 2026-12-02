//! Analyzer des Kanal-EQ: Spektren vor und nach dem EQ und ein externes Spektrum (Sidechain
//! oder eine andere Instanz), Kollisionsanzeige, Spitzen greifen.
//!
//! * **Spektren** rechnet die Oberfläche aus den Abgriffen der Engine
//!   (`osynth_geraete::bausteine::spektrum`). Je Bild höchstens einmal, und die Spalten der
//!   Anzeige nur dann neu, wenn neue Samples kamen oder sich Fenster oder Einstellungen geändert
//!   haben. Läuft nichts, fordert der Analyzer kein neues Bild an.
//! * **Spitzen greifen** (Vorbild: Spectrum Grab): Ruht die Maus [`GREIF_VERZUG_S`] über dem
//!   Spektrum, friert es ein, die Bänder treten zurück, die wichtigsten Spitzen bekommen ein
//!   Schild. Zieht man an einer Spitze, entsteht dort eine Glocke mit passender Güte. Langes
//!   Halten der Maustaste ([`GREIF_HALTEN_S`]) hält den Zustand fest, bis man auf den
//!   Hintergrund klickt.
//! * **Kollisionen:** Wo das eigene und das externe Spektrum zugleich kräftig sind, liegt ein
//!   roter Schleier ([`kollisionen`]). Das ist ein Hinweis auf mögliche Verdeckung, keine Messung.
use super::anzeige::Plan;
use super::{PAL, bandfarbe, zustand};
use crate::eigen::kurve;
use crate::eigen::vorbild::{self, deck, hex, misch};
use crate::eigen::{Instanz, Umfeld};
use eframe::egui::{self, Id, Pos2, Stroke, Ui, pos2};
use osynth_geraete::AbgriffOrt;
use osynth_geraete::bausteine::spektrum::{self, Spektrum};
use osynth_modell::{EQ_ANALYZER_ABFALL, EQ_ANALYZER_PUNKTE, EqEinstellung};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

/// So lange muss die Maus über dem Spektrum ruhen, bis es einfriert (Sekunden). Das Vorbild
/// nennt „ein paar Sekunden“.
pub const GREIF_VERZUG_S: f64 = 1.5;
/// So lange muss die Maustaste im eingefrorenen Spektrum gehalten werden, bis es dauerhaft
/// eingefroren bleibt
pub const GREIF_HALTEN_S: f64 = 0.7;
/// So weit darf sich die Maus bewegen und gilt noch als ruhend (Punkte)
const GREIF_RUHE: f32 = 3.0;
/// Höchstzahl beschrifteter Spitzen
pub const SPITZEN_MAX: usize = 5;
/// Eine Spitze muss so weit über ihre Umgebung ragen (dB)
const SPITZE_UEBERRAGT_DB: f32 = 4.0;
/// Abstand der Spalten der Anzeige in Punkten
const SPALTE: f32 = 2.0;
/// Farbe des externen Spektrums (hellrot, nur Umriss)
const EXTERN: egui::Color32 = hex(0xe07a7a);
/// Farbe der Kollisionen
const KOLLISION: egui::Color32 = hex(0xc0182c);

/// Eine Spitze im eingefrorenen Spektrum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spitze {
    /// Frequenz in Hz
    pub f: f64,
    /// Pegel auf der Skala des Analyzers (dB mit Neigung)
    pub db: f32,
    /// Güte einer Glocke, die so breit ist wie die Spitze
    pub q: f64,
    /// Lage in der Anzeige
    pub pos: Pos2,
}

#[derive(Clone)]
struct Gefroren {
    spalten: Vec<f32>,
    spitzen: Vec<Spitze>,
    dauerhaft: bool,
    /// seit wann die Maustaste auf dem Hintergrund gehalten wird
    druck_seit: Option<f64>,
}

struct Speicher {
    /// vor, nach, extern
    spektren: [Spektrum; 3],
    punkte: usize,
    bild: u64,
    /// geglättete dB je Spalte (mit der gewählten Neigung); leer = nichts zu zeigen
    spalten: [Vec<f32>; 3],
    /// wofür `spalten` gerechnet wurde: (linker Rand, Breite, Neigung, Anzahl)
    lage: (f32, f32, f64, usize),
    /// Breite des ganzen Displays (über sie läuft die Frequenzachse)
    achse_b: f32,
    /// je Quelle: Ohne neue Samples hat sich zuletzt nichts mehr bewegt (ausgeklungen)
    ruht: [bool; 3],
    kollision: Vec<f32>,
    ruhe: Option<(Pos2, f64)>,
    gefroren: Option<Gefroren>,
}

fn speicher_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-eq-analyzer", plugin_id))
}

fn speicher(ctx: &egui::Context, plugin_id: &str, punkte: usize) -> Arc<Mutex<Speicher>> {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(speicher_id(plugin_id), || {
            Arc::new(Mutex::new(Speicher {
                spektren: [Spektrum::neu(punkte), Spektrum::neu(punkte), Spektrum::neu(punkte)],
                punkte,
                bild: u64::MAX,
                spalten: Default::default(),
                lage: (0.0, 0.0, 0.0, 0),
                achse_b: 1.0,
                ruht: [false; 3],
                kollision: Vec::new(),
                ruhe: None,
                gefroren: None,
            }))
        })
        .clone()
    })
}

/// Was der Analyzer in diesem Bild meldet.
#[derive(Clone, Debug, Default)]
pub(crate) struct Stand {
    /// Spektrum eingefroren (Spitzen greifen): Bänder gedimmt zeichnen, Klicks gehören dem Greifen
    pub gefroren: bool,
    pub dauerhaft: bool,
    pub spitzen: Vec<Spitze>,
}

/// Ist das Spektrum dieses Geräts gerade zum Greifen eingefroren? Für Tests und Bilder.
pub fn gefroren(ctx: &egui::Context, plugin_id: &str) -> bool {
    ctx.data(|d| d.get_temp::<Arc<Mutex<Speicher>>>(speicher_id(plugin_id))).is_some_and(|s| s.lock().is_ok_and(|s| s.gefroren.is_some()))
}

/// Beschriftete Spitzen des eingefrorenen Spektrums (leer, wenn es nicht eingefroren ist).
pub fn spitzen(ctx: &egui::Context, plugin_id: &str) -> Vec<Spitze> {
    ctx.data(|d| d.get_temp::<Arc<Mutex<Speicher>>>(speicher_id(plugin_id))).and_then(|s| s.lock().ok().and_then(|s| s.gefroren.as_ref().map(|g| g.spitzen.clone()))).unwrap_or_default()
}

/// Frequenzbereiche (Hz), in denen die Kollisionsanzeige gerade deutlich anschlägt.
pub fn kollision_bereiche(ctx: &egui::Context, plugin_id: &str) -> Vec<(f64, f64)> {
    let Some(s) = ctx.data(|d| d.get_temp::<Arc<Mutex<Speicher>>>(speicher_id(plugin_id))) else { return Vec::new() };
    let Ok(s) = s.lock() else { return Vec::new() };
    let n = s.lage.3;
    if n == 0 || s.kollision.len() != n + 1 {
        return Vec::new();
    }
    let f = |k: usize| super::ACHSE_F_MIN * (super::ACHSE_F_MAX / super::ACHSE_F_MIN).powf((SPALTE * k as f32 / s.achse_b.max(1.0)) as f64);
    let mut aus = Vec::new();
    let mut anfang = None;
    for (k, st) in s.kollision.iter().enumerate() {
        match (anfang, *st > 0.5) {
            (None, true) => anfang = Some(k),
            (Some(a), false) => {
                aus.push((f(a), f(k - 1)));
                anfang = None;
            }
            _ => {}
        }
    }
    if let Some(a) = anfang {
        aus.push((f(a), f(n)));
    }
    aus
}

/// Stärke der Kollision je Spalte (0…1) aus dem eigenen und dem externen Spektrum (dB je
/// Spalte, gleiche Länge). Beide müssen an der Stelle kräftig sein: höchstens
/// [`KOLLISION_FENSTER_DB`] unter ihrer eigenen lautesten Stelle und über [`KOLLISION_BODEN_DB`].
pub fn kollisionen(eigen: &[f32], fremd: &[f32]) -> Vec<f32> {
    let n = eigen.len().min(fremd.len());
    if n == 0 {
        return Vec::new();
    }
    let max = |v: &[f32]| v.iter().copied().fold(f32::MIN, f32::max);
    let (me, mf) = (max(&eigen[..n]), max(&fremd[..n]));
    let roh: Vec<f32> = (0..n)
        .map(|k| {
            if eigen[k].min(fremd[k]) < KOLLISION_BODEN_DB {
                return 0.0;
            }
            let nah = (eigen[k] - me).min(fremd[k] - mf);
            ((nah + KOLLISION_FENSTER_DB) / (KOLLISION_FENSTER_DB * 0.5)).clamp(0.0, 1.0)
        })
        .collect();
    kurve::glaetten(&roh, 3)
}

/// So weit unter der lautesten Stelle zählt ein Spektrum noch als kräftig (dB)
pub const KOLLISION_FENSTER_DB: f32 = 18.0;
/// Darunter gibt es keine Kollision (dB auf der Skala des Analyzers)
pub const KOLLISION_BODEN_DB: f32 = -75.0;

/// Spitzen eines Spektrums (dB je Spalte): höchstens [`SPITZEN_MAX`], die lautesten zuerst.
/// Liefert (Spalte, Pegel, Breite in Spalten bei −3 dB).
pub fn spitzen_finden(db: &[f32]) -> Vec<(usize, f32, f32)> {
    let n = db.len();
    let mut alle = Vec::new();
    for k in 2..n.saturating_sub(2) {
        if !(db[k] >= db[k - 1] && db[k] > db[k + 1]) {
            continue;
        }
        // Täler links und rechts bis zur nächsten höheren Stelle: Die Spitze muss beide überragen
        let mut tal_l = db[k];
        for j in (0..k).rev() {
            if db[j] > db[k] {
                break;
            }
            tal_l = tal_l.min(db[j]);
        }
        let mut tal_r = db[k];
        for v in db.iter().skip(k + 1) {
            if *v > db[k] {
                break;
            }
            tal_r = tal_r.min(*v);
        }
        if db[k] - tal_l.max(tal_r) < SPITZE_UEBERRAGT_DB {
            continue;
        }
        // Breite bei −3 dB, zwischen den Spalten gerechnet
        let kante = |schritt: isize| -> f32 {
            let mut j = k as isize;
            loop {
                let nj = j + schritt;
                if nj < 0 || nj >= n as isize {
                    return (j - k as isize).abs() as f32;
                }
                let (a, b) = (db[j as usize], db[nj as usize]);
                if b <= db[k] - 3.0 {
                    let t = if a > b { (a - (db[k] - 3.0)) / (a - b) } else { 0.0 };
                    return (j - k as isize).abs() as f32 + t;
                }
                j = nj;
            }
        };
        alle.push((k, db[k], kante(-1) + kante(1)));
    }
    alle.sort_by(|a, b| b.1.total_cmp(&a.1));
    alle.truncate(SPITZEN_MAX);
    alle
}

/// y eines Pegels auf der grauen Skala: 0 dB am oberen Rand des Anzeigebereichs, −Bereich am
/// unteren; darunter läuft die Skala mit gleicher Teilung weiter.
pub(crate) fn y_grau(plan: &Plan, bereich_db: f64, db: f32) -> f32 {
    plan.a.oben + (plan.a.unten - plan.a.oben) * (-db / bereich_db.max(1.0) as f32)
}

/// Spektren holen und zeichnen. `maus`: Stelle der Maus über dem freien Display (nicht über
/// einem Punkt oder Feld). `klick` / `gehalten`: Klick bzw. gehaltene Maustaste auf dem
/// freien Display in diesem Bild.
#[allow(clippy::too_many_arguments)]
pub(crate) fn zeichnen(ui: &Ui, p: &egui::Painter, plan: &Plan, e: &EqEinstellung, u: &Umfeld, instanzen: &[Instanz], maus: Option<Pos2>, klick: bool, gehalten: bool) -> Stand {
    let Some(t) = u.geteilt else { return Stand::default() };
    let sr = t.anzeige.abtastrate.load(Ordering::Relaxed) as f32;
    if sr <= 0.0 {
        return Stand::default();
    }
    let ctx = ui.ctx();
    let az = &e.analyzer;
    let z = zustand(ctx, u);
    let punkte = EQ_ANALYZER_PUNKTE[(az.aufloesung as usize).min(EQ_ANALYZER_PUNKTE.len() - 1)];
    let zeiger = speicher(ctx, u.plugin_id, punkte);
    let Ok(mut s) = zeiger.lock() else { return Stand::default() };
    if s.punkte != punkte {
        s.spektren = [Spektrum::neu(punkte), Spektrum::neu(punkte), Spektrum::neu(punkte)];
        s.punkte = punkte;
        s.lage.3 = 0;
    }
    // externes Spektrum: eine andere Instanz (ihr Ausgang) oder der eigene Sidechain-Eingang
    let fremd = z.fremd.as_deref().and_then(|id| instanzen.iter().find(|i| i.plugin_id == id && i.plugin_id != u.plugin_id)).and_then(|i| i.geteilt.as_ref());
    if let Some(f) = fremd {
        f.anzeige.analyzer_an.store(true, Ordering::Relaxed);
    }
    let extern_da = match fremd {
        Some(f) => f.anzeige.abtastrate.load(Ordering::Relaxed) > 0,
        None => z.fremd.is_none() && t.anzeige.sidechain_da.load(Ordering::Relaxed),
    };
    let an = [az.vor, az.nach, az.sidechain && extern_da];
    let bild = ctx.cumulative_frame_nr();
    let jetzt = ctx.input(|i| i.time);
    let links = plan.display.left();
    let breite = plan.kurven_rechts - links;
    let n = (breite / SPALTE).ceil().max(2.0) as usize;
    let mut lebt = false;
    let friert = s.gefroren.is_some();
    if s.bild != bild && !friert {
        s.bild = bild;
        // Tempo: Der Abfall des Spektrums ist auf 24 dB/s gebaut; über die Zeit gestreckt gibt
        // das die gewählte Geschwindigkeit. Eingefroren fällt nichts (das Maximum bleibt stehen).
        let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
        let abfall = EQ_ANALYZER_ABFALL[(az.tempo as usize).min(EQ_ANALYZER_ABFALL.len() - 1)] as f32;
        let dt = if z.eingefroren { 0.0 } else { dt * abfall / spektrum::ABFALL_DB_S };
        let lage = (links, breite, az.neigung, n);
        let neu_lage = s.lage != lage;
        s.lage = lage;
        s.achse_b = plan.display.width();
        for i in 0..3 {
            if !an[i] {
                s.spalten[i].clear();
                s.ruht[i] = false;
                continue;
            }
            let (abgriff, rate) = match (i, fremd) {
                (0, _) => (t.anzeige.abgriff(AbgriffOrt::Vor), sr),
                (1, _) => (t.anzeige.abgriff(AbgriffOrt::Nach), sr),
                (_, Some(f)) => (f.anzeige.abgriff(AbgriffOrt::Nach), f.anzeige.abtastrate.load(Ordering::Relaxed) as f32),
                (_, None) => (t.anzeige.abgriff(AbgriffOrt::Sidechain), sr),
            };
            let neu = s.spektren[i].aktualisieren(abgriff, rate, dt);
            lebt |= neu;
            // Spalten nur neu rechnen, wenn sich etwas geändert haben kann: neue Samples, eine
            // Kurve, die noch abfällt, anderes Fenster. Ist sie ausgeklungen, ruht die Quelle.
            if neu || neu_lage || s.spalten[i].len() != n + 1 || (!s.ruht[i] && dt > 0.0) {
                let sp = &s.spektren[i];
                let zusatz = (az.neigung as f32) - spektrum::NEIGUNG_DB_OKT;
                let roh: Vec<f32> = (0..=n)
                    .map(|k| {
                        let x = links + SPALTE * k as f32;
                        let (f0, f1) = (plan.a.f_von(x - SPALTE * 0.5) as f32, plan.a.f_von(x + SPALTE * 0.5) as f32);
                        sp.db_bereich(f0, f1) + zusatz * (((f0 + f1) * 0.5).max(1.0) / 1000.0).log2()
                    })
                    .collect();
                let neue_spalten = kurve::glaetten(&roh, 3);
                let bewegt = neue_spalten != s.spalten[i];
                s.ruht[i] = !neu && !bewegt;
                lebt |= bewegt && !neu_lage;
                s.spalten[i] = neue_spalten;
            }
        }
        // Kollisionen: eigenes Spektrum (nach dem EQ, sonst davor) gegen das externe
        let eigen = if an[1] { 1 } else { 0 };
        s.kollision = if az.kollision && an[2] && an[eigen] && s.spalten[eigen].len() == n + 1 && s.spalten[2].len() == n + 1 { kollisionen(&s.spalten[eigen], &s.spalten[2]) } else { Vec::new() };
    }

    let x_von = |k: usize| links + SPALTE * k as f32;
    let y_von = |db: f32| y_grau(plan, az.bereich_db, db).min(plan.feld_unten + 60.0);
    let linie = |spalten: &[f32]| -> Vec<Pos2> { spalten.iter().enumerate().map(|(k, d)| pos2(x_von(k), y_von(*d))).collect() };
    let leer = |spalten: &[f32]| spalten.is_empty() || spalten.iter().all(|d| *d <= -(az.bereich_db as f32) - 40.0);
    let dimm = if u.umgangen { 0.5 } else { 1.0 };
    let boden = plan.display.bottom();

    // --- Spitzen greifen: ruhen, einfrieren, festhalten, lösen
    let quelle = if an[1] { 1 } else { 0 };
    let greifbar = az.greifen && (an[0] || an[1]) && !leer(&s.spalten[quelle]) && !u.umgangen;
    if let Some(g) = &mut s.gefroren {
        if !greifbar || (maus.is_none() && !g.dauerhaft && ctx.input(|i| i.pointer.hover_pos()).is_none_or(|m| !plan.display.contains(m))) {
            s.gefroren = None;
        } else if klick {
            // Klick auf den Hintergrund löst
            s.gefroren = None;
        } else if gehalten {
            let seit = *g.druck_seit.get_or_insert(jetzt);
            if jetzt - seit >= GREIF_HALTEN_S {
                g.dauerhaft = true;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(GREIF_HALTEN_S - (jetzt - seit) + 0.02));
            }
        } else {
            g.druck_seit = None;
        }
        s.ruhe = None;
    } else if greifbar && let Some(m) = maus {
        // nur über dem Spektrum (unter seiner Linie), nicht in der leeren Fläche darüber
        let k = (((m.x - links) / SPALTE).round().max(0.0) as usize).min(n);
        let ueber_spektrum = s.spalten[quelle].get(k).is_some_and(|d| m.y >= y_von(*d) - 8.0) && m.y < plan.feld_unten;
        match s.ruhe {
            Some((ort, seit)) if (ort - m).length() <= GREIF_RUHE && ueber_spektrum => {
                if jetzt - seit >= GREIF_VERZUG_S {
                    let spalten = s.spalten[quelle].clone();
                    let spitzen = spitzen_finden(&spalten)
                        .into_iter()
                        .map(|(k, db, breite)| {
                            let f = plan.a.f_von(x_von(k));
                            // Breite in Oktaven → Güte einer Glocke mit dieser Bandbreite
                            let okt = ((plan.a.f_von(x_von(k) + breite * SPALTE * 0.5) / plan.a.f_von(x_von(k) - breite * SPALTE * 0.5)).log2()).max(0.05);
                            let q = (2f64.powf(okt * 0.5) / (2f64.powf(okt) - 1.0)).clamp(0.5, 12.0);
                            Spitze { f, db, q: super::gueltig(q, 2), pos: pos2(x_von(k), y_von(db)) }
                        })
                        .collect();
                    s.gefroren = Some(Gefroren { spalten, spitzen, dauerhaft: false, druck_seit: None });
                    s.ruhe = None;
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_secs_f64(GREIF_VERZUG_S - (jetzt - seit) + 0.02));
                }
            }
            _ if ueber_spektrum => {
                s.ruhe = Some((m, jetzt));
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(GREIF_VERZUG_S + 0.02));
            }
            _ => s.ruhe = None,
        }
    } else {
        s.ruhe = None;
    }

    // --- zeichnen
    let mut stand = Stand::default();
    if let Some(g) = &s.gefroren {
        // eingefroren: das Spektrum füllt sich in der Farbe des dritten Bands (dauerhaft: blau),
        // die Linie wird weiß und dicker
        let ton = if g.dauerhaft { PAL.blau } else { bandfarbe(2) };
        if an[0] && an[1] && !leer(&s.spalten[0]) {
            vorbild::flaeche_unter(p, &linie(&s.spalten[0]), boden, deck(misch(ton, hex(0xffffff), 0.25), 0.22), deck(ton, 0.05));
        }
        let pts = linie(&g.spalten);
        vorbild::flaeche_unter(p, &pts, boden, deck(ton, 0.42), deck(ton, 0.10));
        kurve::linie(p, &pts, 1.5, hex(0xfff5ff));
        stand.gefroren = true;
        stand.dauerhaft = g.dauerhaft;
        stand.spitzen = g.spitzen.clone();
    } else {
        if an[0] && !leer(&s.spalten[0]) {
            let pts = linie(&s.spalten[0]);
            vorbild::flaeche_unter(p, &pts, boden, deck(hex(0xffffff), 0.026 * dimm), deck(hex(0xffffff), 0.012 * dimm));
            kurve::linie(p, &pts, 1.0, deck(hex(0xffffff), 0.06 * dimm));
        }
        if an[1] && !leer(&s.spalten[1]) {
            let pts = linie(&s.spalten[1]);
            vorbild::flaeche_unter(p, &pts, boden, deck(hex(0xffffff), 0.036 * dimm), deck(hex(0xffffff), 0.014 * dimm));
            kurve::linie(p, &pts, 1.0, deck(hex(0xffffff), 0.42 * dimm));
        }
        if an[2] && !leer(&s.spalten[2]) {
            kurve::linie(p, &linie(&s.spalten[2]), 1.2, deck(EXTERN, 0.9 * dimm));
        }
        // Kollisionen: senkrechte rote Schleier mit weichen Rändern
        if !s.kollision.is_empty() && s.kollision.iter().any(|k| *k > 0.02) {
            let oben: Vec<Pos2> = (0..=n).map(|k| pos2(x_von(k), plan.a.oben)).collect();
            let mitte: Vec<Pos2> = (0..=n).map(|k| pos2(x_von(k), (plan.a.oben + plan.feld_unten) * 0.5)).collect();
            let unten: Vec<Pos2> = (0..=n).map(|k| pos2(x_von(k), plan.feld_unten)).collect();
            let st = &s.kollision;
            vorbild::flaeche_zwischen(p, &oben, &mitte, |_| egui::Color32::TRANSPARENT, |k| deck(KOLLISION, 0.34 * st[k] * dimm));
            vorbild::flaeche_zwischen(p, &mitte, &unten, |k| deck(KOLLISION, 0.34 * st[k] * dimm), |k| deck(KOLLISION, 0.16 * st[k] * dimm));
        }
    }
    if lebt && !friert {
        ctx.request_repaint();
    }
    stand
}

/// Greifen beenden (nach dem Ziehen einer Spitze). Dauerhaft eingefroren bleibt es.
pub(crate) fn greifen_beenden(ctx: &egui::Context, plugin_id: &str) {
    if let Some(s) = ctx.data(|d| d.get_temp::<Arc<Mutex<Speicher>>>(speicher_id(plugin_id)))
        && let Ok(mut s) = s.lock()
        && s.gefroren.as_ref().is_some_and(|g| !g.dauerhaft)
    {
        s.gefroren = None;
    }
}

/// Nulllinie des eingefrorenen Spektrums: dünn, gelbbraun.
pub(crate) fn nulllinie_gefroren(p: &egui::Painter, plan: &Plan) {
    let y = plan.a.y_von(0.0);
    p.line_segment([pos2(plan.display.left(), y), pos2(plan.kurven_rechts, y)], Stroke::new(1.0, deck(hex(0xb58a3a), 0.7)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spitzen_im_spektrum() {
        // zwei Glocken auf einem Sockel, dazu eine flache Welle, die keine Spitze ist
        let db: Vec<f32> = (0..400)
            .map(|k| {
                let g = |mitte: f32, hoehe: f32, breite: f32| hoehe * (-((k as f32 - mitte) / breite).powi(2)).exp();
                -60.0 + g(100.0, 30.0, 6.0) + g(250.0, 18.0, 14.0) + 1.5 * (k as f32 * 0.4).sin()
            })
            .collect();
        let s = spitzen_finden(&db);
        assert_eq!(s.len(), 2, "{s:?}");
        assert!((s[0].0 as i32 - 100).abs() <= 2 && (s[1].0 as i32 - 250).abs() <= 3, "{s:?}");
        assert!(s[0].1 > s[1].1, "die lauteste zuerst");
        // Breite bei −3 dB: 2 · b · sqrt(ln(10^(3/20·…))) – hier genügt: die breite Glocke ist breiter
        assert!(s[1].2 > s[0].2 * 1.8, "{s:?}");
        assert!(spitzen_finden(&[-60.0; 50]).is_empty());
    }

    #[test]
    fn kollision_nur_wo_beide_kraeftig_sind() {
        let n = 300;
        let berg = |mitte: f32| -> Vec<f32> { (0..n).map(|k| -80.0 + 50.0 * (-((k as f32 - mitte) / 20.0).powi(2)).exp()).collect() };
        // gleiche Stelle: Kollision dort, sonst nirgends
        let k = kollisionen(&berg(120.0), &berg(120.0));
        assert!(k[120] > 0.9, "{}", k[120]);
        assert!(k[20] < 0.01 && k[260] < 0.01);
        // weit auseinander: keine
        let k = kollisionen(&berg(60.0), &berg(240.0));
        assert!(k.iter().all(|v| *v < 0.05), "{:?}", k.iter().cloned().fold(0.0, f32::max));
        // überlappende Flanken: schwächer als bei gleicher Stelle, aber da
        let k = kollisionen(&berg(110.0), &berg(130.0));
        assert!(k[120] > 0.3 && k[120] <= 1.0);
        assert!(kollisionen(&[], &[]).is_empty());
    }
}
