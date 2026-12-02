//! Oberfläche der Multiband-Dynamik (OSY-61): **einfache, vollständige Bedienfläche** im
//! Designsystem von OSYNTH.
//!
//! Sie ist bewusst schlicht und von allem anderen getrennt: Das Oberflächen-Paket ersetzt
//! diese Datei durch das Fenster im Aussehen des Vorbilds (Bänder direkt im Spektrum ziehen).
//! Was es dafür braucht, steht hier schon an einer Stelle: jeder Regler über seine
//! Parameter-ID (`osynth_modell::multiband_param`), die Anzeige je Band
//! (`osynth_geraete::multiband::MbAnzeige`), die Kurve aus den Bandgewichten
//! ([`kurve_db`]) und die Analyzer-Abgriffe (`Anzeige::abgriff`).
//!
//! Aufbau von oben nach unten:
//! - Übersicht: Frequenzachse mit den Bändern als Flächen, der Kurve der Pegeländerung (Bandpegel
//!   und Regelung im Augenblick) und einem Balken je Band für die Regelung.
//! - Bandleiste: Band wählen, anlegen, löschen; An, Solo, Stumm, Abhören des gewählten Bands.
//! - Regler des gewählten Bands in drei Zeilen (Grenzen und Flanken; Dynamik; Erkennung und Stereo).
//! - Fußzeile: Modus, Überabtastung, Lookahead, Mix, Eingang, Ausgang, Latenz.
use super::bedien::{self, FELD_H, REGLER_B, REGLER_H, ReglerDaten};
use super::kurve;
use super::{Umfeld, bedient, zeigen};
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use osynth_geraete::multiband::kern::{BandWerte, ordnen};
use osynth_geraete::multiband::linear::Bandform;
use osynth_modell::multiband_param as mp;
use osynth_modell::{DynQuelle, MB_BAENDER, MbArt, MbEinstellung, MbKanal, MbModus, MbUeberabtastung};
use std::sync::atomic::Ordering;

/// Grundgröße des Fensters (ohne Fensterkopf)
pub const GRUNDGROESSE: egui::Vec2 = vec2(920.0, 470.0);
/// Mindestgröße (ohne Fensterkopf)
pub const MINDESTGROESSE: egui::Vec2 = vec2(900.0, 400.0);
/// Breite der Kurzfassung in der Geräte-Kette
pub const KURZ_BREITE: f32 = 224.0;

/// Farbe je Band (Platz 0…5), aus dem Designsystem
pub const BAND_FARBEN: [Color32; MB_BAENDER] = [theme::AMBER, theme::GREEN, theme::EIS, theme::RED, theme::YELLOW, theme::BLAU];
/// Flanken, die die einfache Bedienfläche anbietet (gerechnet wird in diesen Schritten)
const FLANKEN: [&str; 8] = ["6 dB/Okt", "12 dB/Okt", "18 dB/Okt", "24 dB/Okt", "30 dB/Okt", "36 dB/Okt", "42 dB/Okt", "48 dB/Okt"];
const F_MIN: f64 = 20.0;
const F_MAX: f64 = 22_000.0;

fn wahl_id(plugin_id: &str) -> Id {
    Id::unique(("multiband-wahl", plugin_id))
}

/// Gewähltes Band (Platz) im Fenster eines Geräts; auch für Ansichten und Tests.
pub fn band_waehlen(ctx: &egui::Context, plugin_id: &str, platz: u8) {
    ctx.data_mut(|d| d.insert_temp(wahl_id(plugin_id), platz));
}

fn gewaehlt(ctx: &egui::Context, plugin_id: &str, m: &MbEinstellung) -> Option<u8> {
    let w: Option<u8> = ctx.data(|d| d.get_temp(wahl_id(plugin_id)));
    w.filter(|p| m.band(*p).is_some()).or_else(|| m.baender.first().map(|b| b.platz))
}

/// Werte eines Bands, wie der Rechenkern sie ordnet.
fn band_werte(m: &MbEinstellung) -> [BandWerte; MB_BAENDER] {
    let mut w = [BandWerte::default(); MB_BAENDER];
    for b in &m.baender {
        if let Some(z) = w.get_mut(b.platz as usize) {
            *z = BandWerte { benutzt: true, an: b.an, von: b.von_hz, bis: b.bis_hz, flanke_unten: b.flanke_unten, flanke_oben: b.flanke_oben, pegel: b.pegel_db, stumm: b.stumm, ..BandWerte::default() };
        }
    }
    w
}

/// Pegeländerung des ganzen Geräts in dB bei `f` Hz für die Gains `gain_db` je Platz (Bandpegel
/// plus Regelung). Dieselben Bandgewichte wie im Rechenkern: im Modus „Dynamisch“ wirken die
/// Bänder nacheinander, sonst nebeneinander.
pub fn kurve_db(m: &MbEinstellung, gain_db: &[f64; MB_BAENDER], f: f64) -> f64 {
    let (geordnet, _, _) = ordnen(&band_werte(m), 24_000.0);
    let mut produkt = 1.0;
    let mut summe = 1.0;
    for (i, g) in geordnet.iter().enumerate() {
        let Some(g) = g else { continue };
        let form = Bandform { unten: g.bauart.unten.map(|k| (k, g.von)), oben: g.bauart.oben.map(|k| (k, g.bis)) };
        let gain = 10f64.powf(gain_db[i] / 20.0);
        let beitrag = (gain - 1.0) * form.soll(f);
        produkt *= 1.0 + beitrag;
        summe += beitrag;
    }
    20.0 * if m.modus == MbModus::Dynamisch { produkt } else { summe }.max(1.0e-5).log10()
}

/// Gain je Platz für die Kurve: Bandpegel plus Regelung im Augenblick, mit Mix.
fn gains(m: &MbEinstellung, u: &Umfeld) -> [f64; MB_BAENDER] {
    let mut g = [0.0; MB_BAENDER];
    for b in &m.baender {
        let i = b.platz as usize;
        if i >= MB_BAENDER || !b.an {
            continue;
        }
        let dynamik = u.geteilt.filter(|_| !u.umgangen).map_or(0.0, |t| {
            let a = &t.anzeige.multiband.band[i];
            if a.aktiv.load(Ordering::Relaxed) { 0.5 * (a.gain_db[0].lesen() + a.gain_db[1].lesen()) as f64 } else { 0.0 }
        });
        g[i] = if b.stumm { -100.0 } else { m.mix * (b.pegel_db + dynamik) };
    }
    g
}

/// Schalter eines Parameters mit Automation-Naht.
#[allow(clippy::too_many_arguments)]
fn param_schalter(ui: &mut Ui, rect: Rect, id: Id, text: &str, hilfe: &str, u: &Umfeld, param_id: u32, wert: &mut bool) {
    let ctx = ui.ctx().clone();
    let gezeigt = zeigen(&ctx, u.plugin_id, param_id, if *wert { 1.0 } else { 0.0 });
    let an = gezeigt >= 0.5;
    let resp = bedien::schalter(ui, rect, id, text, hilfe, an);
    if resp.clicked() {
        *wert = !an;
        bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, if *wert { 1.0 } else { 0.0 });
    }
}

/// Umschalter eines Auswahl-Parameters mit Automation-Naht. Liefert den neuen Index.
fn param_umschalter(ui: &mut Ui, rect: Rect, id: Id, name: &str, namen: &[&str], u: &Umfeld, param_id: u32, aktuell: usize) -> Option<usize> {
    let ctx = ui.ctx().clone();
    let stufen = (namen.len() - 1).max(1) as f64;
    let gezeigt = zeigen(&ctx, u.plugin_id, param_id, aktuell as f64 / stufen);
    let akt = (gezeigt * stufen).round() as usize;
    let wahl = bedien::umschalter(ui, rect, id, name, namen, akt)?;
    let resp = ui.interact(rect, id.with("auto"), Sense::hover());
    bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, wahl as f64 / stufen);
    Some(wahl)
}

/// Ein Regler eines Band-Parameters; liefert den neuen Wert.
#[allow(clippy::too_many_arguments)]
fn regler(ui: &mut Ui, rect: Rect, id: Id, u: &Umfeld, param_id: u32, name: &str, hilfe: &str, modell: f64, farbe: Color32, zweipolig: bool) -> Option<f64> {
    let bereich = mp::bereich(param_id).expect("Parameter der Multiband-Dynamik");
    bedien::regler(ui, rect, id, &ReglerDaten { plugin_id: u.plugin_id, param_id, name, hilfe, bereich, modell, farbe, zweipolig, gedimmt: u.umgangen, ersatz: None }).neu
}

fn x_von_f(r: Rect, f: f64) -> f32 {
    r.left() + ((f.clamp(F_MIN, F_MAX) / F_MIN).ln() / (F_MAX / F_MIN).ln()) as f32 * r.width()
}

fn f_von_x(r: Rect, x: f32) -> f64 {
    F_MIN * (F_MAX / F_MIN).powf(((x - r.left()) / r.width()).clamp(0.0, 1.0) as f64)
}

/// Übersicht: Bänder, Kurve, Regelung je Band. Klick auf ein Band wählt es.
fn uebersicht(ui: &mut Ui, rect: Rect, id: Id, m: &MbEinstellung, u: &Umfeld, wahl: Option<u8>) -> Option<u8> {
    let p = ui.painter().clone();
    let ppp = p.pixels_per_point();
    let rect = kurve::auf_pixel(rect, ppp);
    p.rect_filled(rect, theme::ecke_m(), theme::WELL);
    let innen = rect.shrink(1.0);
    let bereich_db = 30.0f32;
    let y_von_db = |db: f32| innen.center().y - (db / bereich_db).clamp(-1.0, 1.0) * innen.height() * 0.5;
    let pc = p.with_clip_rect(innen.intersect(p.clip_rect()));
    // Raster
    for f in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0] {
        let x = theme::snap(x_von_f(innen, f), ppp);
        pc.line_segment([pos2(x, innen.top()), pos2(x, innen.bottom())], theme::strich(ppp, theme::GRID));
        let text = if f >= 1000.0 { format!("{}k", f / 1000.0) } else { format!("{f}") };
        pc.text(pos2(x + 3.0, innen.bottom() - 2.0), Align2::LEFT_BOTTOM, text, theme::schrift(theme::FS_MIKRO), theme::T_3);
    }
    for db in [-24.0f32, -12.0, 0.0, 12.0, 24.0] {
        let y = theme::snap(y_von_db(db), ppp);
        pc.line_segment([pos2(innen.left(), y), pos2(innen.right(), y)], theme::strich(ppp, if db == 0.0 { theme::HAIR } else { theme::GRID }));
        pc.text(pos2(innen.right() - 3.0, y - 1.0), Align2::RIGHT_BOTTOM, format!("{} dB", theme::zahl(db as f64, 0)), theme::schrift(theme::FS_MIKRO), theme::T_3);
    }
    // Bänder als Flächen (geordnet, wie der Rechenkern sie legt)
    let (geordnet, _, _) = ordnen(&band_werte(m), 24_000.0);
    let mut geklickt = None;
    for b in &m.baender {
        let i = b.platz as usize;
        let Some(g) = geordnet.get(i).copied().flatten() else { continue };
        let farbe = BAND_FARBEN[i];
        let flaeche = Rect::from_min_max(pos2(x_von_f(innen, if g.bauart.unten.is_none() { F_MIN } else { g.von }), innen.top()), pos2(x_von_f(innen, if g.bauart.oben.is_none() { F_MAX } else { g.bis }), innen.bottom()));
        let gewaehlt = wahl == Some(b.platz);
        let deckkraft = if !b.an || u.umgangen { 0.05 } else if gewaehlt { 0.20 } else { 0.11 };
        pc.rect_filled(flaeche, 0.0, theme::deckend(farbe, deckkraft));
        for x in [flaeche.left(), flaeche.right()] {
            pc.line_segment([pos2(theme::snap(x, ppp), innen.top()), pos2(theme::snap(x, ppp), innen.bottom())], theme::strich(ppp, theme::deckend(farbe, if gewaehlt { 0.9 } else { 0.45 })));
        }
        pc.text(pos2(flaeche.center().x, innen.top() + 4.0), Align2::CENTER_TOP, format!("{}", b.platz + 1), theme::schrift_semibold(theme::FS_NEBEN), if gewaehlt { theme::T_HI } else { theme::T_2 });
        // Regelung im Augenblick als Balken von der Nulllinie
        if let Some(t) = u.geteilt.filter(|_| !u.umgangen && b.an) {
            let a = &t.anzeige.multiband.band[i];
            let dynamik = 0.5 * (a.gain_db[0].lesen() + a.gain_db[1].lesen());
            if dynamik.abs() > 0.05 {
                let (y0, y1) = (y_von_db(0.0), y_von_db(dynamik));
                let balken = Rect::from_min_max(pos2(flaeche.center().x - 3.0, y0.min(y1)), pos2(flaeche.center().x + 3.0, y0.max(y1)));
                pc.rect_filled(balken, 1.0, theme::deckend(farbe, 0.85));
            }
        }
        let resp = ui.interact(flaeche.intersect(innen), id.with(("flaeche", b.platz)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, gewaehlt, format!("Band {} im Spektrum", b.platz + 1)));
        if resp.clicked() {
            geklickt = Some(b.platz);
        }
    }
    // Kurve der Pegeländerung
    if !m.baender.is_empty() {
        let g = gains(m, u);
        let n = (innen.width() / 2.0).max(8.0) as usize;
        let punkte: Vec<Pos2> = (0..=n)
            .map(|i| {
                let x = innen.left() + innen.width() * i as f32 / n as f32;
                pos2(x, y_von_db(kurve_db(m, &g, f_von_x(innen, x)) as f32))
            })
            .collect();
        pc.add(Shape::line(punkte, Stroke::new(1.6, if u.umgangen { theme::T_3 } else { theme::T_HI })));
    } else {
        pc.text(innen.center(), Align2::CENTER_CENTER, "Kein Band. „Band hinzufügen“ legt eines an.", theme::schrift(theme::FS_TEXT), theme::T_3);
    }
    malen::rahmen(&p, rect, theme::RADIUS_M, theme::LINE);
    geklickt
}

/// Frequenzbereich für ein neues Band: die größte Lücke (in Oktaven) zwischen den Bändern.
fn freie_luecke(m: &MbEinstellung) -> (f64, f64) {
    let mut grenzen: Vec<(f64, f64)> = m.baender.iter().map(|b| (b.von_hz.min(b.bis_hz), b.von_hz.max(b.bis_hz))).collect();
    grenzen.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut beste = (mp::FREQ_MIN, mp::FREQ_MIN);
    let mut unten = mp::FREQ_MIN;
    for (von, bis) in grenzen.iter().copied().chain([(mp::FREQ_MAX, mp::FREQ_MAX)]) {
        if von / unten > beste.1 / beste.0 {
            beste = (unten, von);
        }
        unten = unten.max(bis);
    }
    if beste.1 / beste.0 < 1.1 {
        return (200.0, 2000.0);
    }
    // am Rand offen lassen, sonst ein Stück Abstand zu den Nachbarn
    let von = if beste.0 <= mp::FREQ_MIN { beste.0 } else { beste.0 * 1.0 };
    (von, beste.1)
}

/// Großes Fenster der Multiband-Dynamik.
pub fn fenster(ui: &mut Ui, m: &mut MbEinstellung, u: &Umfeld) {
    let gesamt = ui.max_rect();
    let p = ui.painter().clone();
    let id = Id::unique(("osynth-multiband", u.plugin_id));
    let ctx = ui.ctx().clone();
    let pad = theme::abstand::L;
    let (x0, x1) = (gesamt.left() + pad, gesamt.right() - pad);
    let wahl = gewaehlt(&ctx, u.plugin_id, m);

    let zeile_h = REGLER_H + theme::abstand::M;
    let leiste_h = theme::H_M;
    let fuss_h = REGLER_H + theme::abstand::M;
    let unten_h = leiste_h + 3.0 * zeile_h + fuss_h + 4.0 * theme::abstand::M;
    let oben = Rect::from_min_max(pos2(x0, gesamt.top() + pad), pos2(x1, (gesamt.bottom() - unten_h).max(gesamt.top() + pad + 70.0)));

    // 1. Übersicht
    if let Some(platz) = uebersicht(ui, oben, id.with("uebersicht"), m, u, wahl) {
        band_waehlen(&ctx, u.plugin_id, platz);
    }

    // 2. Bandleiste
    let y_leiste = oben.bottom() + theme::abstand::M;
    let mut x = x0;
    for platz in 0..MB_BAENDER as u8 {
        let Some(b) = m.band(platz) else { continue };
        let r = Rect::from_min_size(pos2(x, y_leiste), vec2(64.0, leiste_h));
        let gewaehlt = wahl == Some(platz);
        let resp = bedien::schalter(ui, r, id.with(("band", platz)), &format!("Band {}", platz + 1), &format!("Band {} wählen", platz + 1), gewaehlt);
        p.rect_filled(Rect::from_min_size(r.left_bottom() - vec2(0.0, 2.0), vec2(r.width(), 2.0)), 1.0, theme::deckend(BAND_FARBEN[platz as usize], if b.an { 1.0 } else { 0.35 }));
        if resp.clicked() {
            band_waehlen(&ctx, u.plugin_id, platz);
        }
        x = r.right() + theme::abstand::S;
    }
    if m.freier_platz().is_some() {
        let r = Rect::from_min_size(pos2(x, y_leiste), vec2(112.0, leiste_h));
        if bedien::schalter(ui, r, id.with("neu"), "+ Band", "Band hinzufügen", false).clicked() {
            let (von, bis) = freie_luecke(m);
            if let Some(platz) = m.band_anlegen(von, bis) {
                band_waehlen(&ctx, u.plugin_id, platz);
            }
        }
    }
    let wahl = gewaehlt(&ctx, u.plugin_id, m);
    let farbe = wahl.map_or(theme::KNOB_VALUE, |pl| BAND_FARBEN[pl as usize]);

    // rechts in der Leiste: An, Solo, Stumm, Abhören, Löschen
    if let Some(platz) = wahl {
        let mut geloescht = false;
        if let Some(b) = m.band_mut(platz) {
            let n = platz + 1;
            let mut xr = x1;
            let mut naechster = |breite: f32| {
                let r = Rect::from_min_size(pos2(xr - breite, y_leiste), vec2(breite, leiste_h));
                xr = r.left() - theme::abstand::S;
                r
            };
            if bedien::schalter(ui, naechster(64.0), id.with("loeschen"), "Löschen", &format!("Band {n} löschen"), false).clicked() {
                geloescht = true;
            }
            param_schalter(ui, naechster(72.0), id.with("abhoeren"), "Abhören", &format!("Band {n} Abhören"), u, mp::band(platz, mp::ABHOEREN), &mut b.abhoeren);
            param_schalter(ui, naechster(58.0), id.with("stumm"), "Stumm", &format!("Band {n} Stumm"), u, mp::band(platz, mp::STUMM), &mut b.stumm);
            param_schalter(ui, naechster(50.0), id.with("solo"), "Solo", &format!("Band {n} Solo"), u, mp::band(platz, mp::SOLO), &mut b.solo);
            param_schalter(ui, naechster(40.0), id.with("an"), "An", &format!("Band {n} an"), u, mp::band(platz, mp::AN), &mut b.an);
        }
        if geloescht {
            m.band_entfernen(platz);
        }
    }

    // 3. Regler des gewählten Bands
    let y1 = y_leiste + leiste_h + theme::abstand::M;
    widgets::linie_h(&p, x0, x1, y1 - theme::abstand::S, theme::HAIR);
    let schritt = ((x1 - x0) - 8.0 * REGLER_B).max(0.0) / 7.0 + REGLER_B;
    let platz_r = |spalte: usize, zeile: usize| Rect::from_min_size(pos2(x0 + spalte as f32 * schritt, y1 + zeile as f32 * zeile_h), vec2(REGLER_B, REGLER_H));
    let feld = |spalte: usize, zeile: usize, breite: f32| Rect::from_min_size(pos2(x0 + spalte as f32 * schritt, y1 + zeile as f32 * zeile_h + (REGLER_H - FELD_H)), vec2(breite, FELD_H));
    let etikett = |spalte: usize, zeile: usize, text: &str| {
        p.text(pos2(x0 + spalte as f32 * schritt, y1 + zeile as f32 * zeile_h + 2.0), Align2::LEFT_CENTER, text, theme::schrift(theme::FS_KLEIN), theme::T_3);
    };
    if let Some(b) = wahl.and_then(|pl| m.band_mut(pl)) {
        let pl = b.platz;
        let n = pl + 1;
        let bid = id.with(("regler", pl));
        let r = |ui: &mut Ui, spalte: usize, zeile: usize, k: u32, name: &str, wert: &mut f64, zweipolig: bool| {
            let hilfe = format!("Band {n} {}", mp::name(mp::band(pl, k)).unwrap_or_default().split_once(' ').and_then(|(_, rest)| rest.split_once(' ')).map_or("", |(_, rest)| rest));
            if let Some(v) = regler(ui, platz_r(spalte, zeile), bid.with(k), u, mp::band(pl, k), name, &hilfe, *wert, farbe, zweipolig) {
                *wert = v;
            }
        };
        // Zeile 1: Grenzen, Flanken, Pegel, Balance
        r(ui, 0, 0, mp::VON, "Von", &mut b.von_hz, false);
        r(ui, 1, 0, mp::BIS, "Bis", &mut b.bis_hz, false);
        for (spalte, k, name, wert) in [(2usize, mp::FLANKE_UNTEN, "Flanke unten", &mut b.flanke_unten), (3, mp::FLANKE_OBEN, "Flanke oben", &mut b.flanke_oben)] {
            etikett(spalte, 0, name);
            let aktuell = ((*wert / 6.0).round() as usize).clamp(1, 8) - 1;
            if let Some(w) = bedien::auswahl(ui, feld(spalte, 0, REGLER_B - 6.0), bid.with(k), &format!("Band {n} {name}"), &FLANKEN, aktuell) {
                *wert = 6.0 * (w + 1) as f64;
            }
        }
        r(ui, 4, 0, mp::PEGEL, "Pegel", &mut b.pegel_db, true);
        r(ui, 5, 0, mp::BALANCE, "Balance M/S", &mut b.balance, true);
        r(ui, 6, 0, mp::KOPPLUNG, "Kopplung", &mut b.kopplung, false);
        etikett(7, 0, "über 100 %");
        if let Some(w) = param_umschalter(ui, feld(7, 0, REGLER_B), bid.with("kanal"), &format!("Band {n} Kanal"), &MbKanal::NAMEN, u, mp::band(pl, mp::KANAL), b.kanal as usize) {
            b.kanal = if w == 1 { MbKanal::Seite } else { MbKanal::Mitte };
        }
        // Zeile 2: Dynamik
        r(ui, 0, 1, mp::SCHWELLE, "Schwelle", &mut b.schwelle_db, false);
        r(ui, 1, 1, mp::BEREICH, "Bereich", &mut b.bereich_db, true);
        r(ui, 2, 1, mp::RATIO, "Ratio", &mut b.ratio, false);
        r(ui, 3, 1, mp::KNIE, "Knie", &mut b.knie_db, false);
        r(ui, 4, 1, mp::ATTACK, "Attack", &mut b.attack, false);
        r(ui, 5, 1, mp::RELEASE, "Release", &mut b.release, false);
        r(ui, 6, 1, mp::LOOKAHEAD, "Lookahead", &mut b.lookahead_ms, false);
        // Zeile 3: Art, Quelle, freier Bereich der Erkennung
        etikett(0, 2, "Art");
        if let Some(w) = param_umschalter(ui, feld(0, 2, 2.0 * REGLER_B - 8.0), bid.with("art"), &format!("Band {n} Art"), &MbArt::NAMEN, u, mp::band(pl, mp::ART), b.art as usize) {
            b.art = if w == 1 { MbArt::Expansion } else { MbArt::Kompression };
        }
        etikett(2, 2, "Hört auf");
        if let Some(w) = param_umschalter(ui, feld(2, 2, 2.0 * REGLER_B - 8.0), bid.with("quelle"), &format!("Band {n} Quelle"), &DynQuelle::NAMEN, u, mp::band(pl, mp::QUELLE), b.quelle as usize) {
            b.quelle = if w == 1 { DynQuelle::Sidechain } else { DynQuelle::Eigen };
        }
        etikett(4, 2, "Erkennung");
        param_schalter(ui, feld(4, 2, REGLER_B - 6.0), bid.with("frei"), "eigener Bereich", &format!("Band {n} Erkennung frei"), u, mp::band(pl, mp::SC_FREI), &mut b.sc_frei);
        if b.sc_frei {
            r(ui, 5, 2, mp::SC_VON, "Hört von", &mut b.sc_von_hz, false);
            r(ui, 6, 2, mp::SC_BIS, "Hört bis", &mut b.sc_bis_hz, false);
        }
        if b.quelle == DynQuelle::Sidechain && !u.sidechain_gewaehlt {
            p.text(pos2(x1, y1 + 2.0 * zeile_h + REGLER_H - FELD_H / 2.0), Align2::RIGHT_CENTER, "keine Sidechain gewählt", theme::schrift(theme::FS_KLEIN), theme::AKZENT);
        }
    }

    // 4. Fußzeile: Modus, Überabtastung, Lookahead, Mix, Eingang, Ausgang, Latenz
    let yf = y1 + 3.0 * zeile_h + theme::abstand::S;
    widgets::linie_h(&p, x0, x1, yf - theme::abstand::S, theme::HAIR);
    let y_feld = yf + (REGLER_H - FELD_H);
    p.text(pos2(x0, yf + 2.0), Align2::LEFT_CENTER, "Modus", theme::schrift(theme::FS_KLEIN), theme::T_3);
    let r_modus = Rect::from_min_size(pos2(x0, y_feld), vec2(226.0, FELD_H));
    if let Some(w) = bedien::umschalter(ui, r_modus, id.with("modus"), "Modus", &MbModus::NAMEN, m.modus as usize) {
        m.modus = MbModus::aus_index(w);
    }
    let r_os = Rect::from_min_size(pos2(r_modus.right() + theme::abstand::L, y_feld), vec2(118.0, FELD_H));
    p.text(pos2(r_os.left(), yf + 2.0), Align2::LEFT_CENTER, "Überabtastung", theme::schrift(theme::FS_KLEIN), theme::T_3);
    if let Some(w) = bedien::umschalter(ui, r_os, id.with("os"), "Überabtastung", &MbUeberabtastung::NAMEN, m.ueberabtastung as usize) {
        m.ueberabtastung = MbUeberabtastung::aus_index(w);
    }
    let r_la = Rect::from_min_size(pos2(r_os.right() + theme::abstand::L, y_feld), vec2(84.0, FELD_H));
    if bedien::schalter(ui, r_la, id.with("lookahead"), "Lookahead", "Lookahead für alle Bänder", m.lookahead_an).clicked() {
        m.lookahead_an = !m.lookahead_an;
    }
    let mut xr = x1;
    for (k, name, hilfe, wert, zweipolig) in [(mp::AUSGANG, "Ausgang", "Ausgang", &mut m.ausgang_db, true), (mp::EINGANG, "Eingang", "Eingang", &mut m.eingang_db, true), (mp::MIX, "Mix", "Mix", &mut m.mix, false)] {
        let r = Rect::from_min_size(pos2(xr - REGLER_B, yf), vec2(REGLER_B, REGLER_H));
        xr = r.left() - theme::abstand::S;
        if let Some(v) = regler(ui, r, id.with(("global", k)), u, k, name, hilfe, *wert, theme::KNOB_VALUE, zweipolig) {
            *wert = v;
        }
    }
    let abtastrate = u.geteilt.map(|t| t.anzeige.abtastrate.load(Ordering::Relaxed)).filter(|r| *r > 0).unwrap_or(48_000) as f64;
    let latenz = osynth_geraete::multiband::latenz_samples(m, abtastrate) as f64 / abtastrate * 1000.0;
    let text = format!("Latenz {} ms", theme::zahl(latenz, 1));
    if xr - r_la.right() > malen::textbreite(&p, &text, theme::schrift(theme::FS_NEBEN)) + 2.0 * theme::abstand::M {
        p.text(pos2(r_la.right() + theme::abstand::L, y_feld + FELD_H / 2.0), Align2::LEFT_CENTER, text, theme::schrift(theme::FS_NEBEN), theme::T_3);
    }
}

/// Kurzfassung in der Geräte-Kette: Modus und die Regelung je Band.
pub fn kurz(ui: &mut Ui, rect: Rect, m: &mut MbEinstellung, u: &Umfeld) {
    let p = ui.painter().clone();
    let r = rect.shrink2(vec2(theme::abstand::M, theme::abstand::S));
    if r.height() < 36.0 {
        return;
    }
    let farbe = if u.umgangen { theme::T_3 } else { theme::T_HI };
    p.text(pos2(r.left(), r.top() + 7.0), Align2::LEFT_CENTER, "Modus", theme::schrift(theme::FS_KLEIN), theme::T_3);
    p.text(pos2(r.right(), r.top() + 7.0), Align2::RIGHT_CENTER, m.modus.name(), theme::schrift_medium(theme::FS_NEBEN), farbe);
    let anzahl = m.baender.len();
    let text = match anzahl {
        0 => "kein Band".to_string(),
        1 => "1 Band".to_string(),
        n => format!("{n} Bänder"),
    };
    p.text(pos2(r.left(), r.top() + 24.0), Align2::LEFT_CENTER, text, theme::schrift(theme::FS_KLEIN), if u.umgangen { theme::T_3 } else { theme::T });
    // je Band ein Balken: Regelung im Augenblick (nach unten = Absenkung)
    let feld = Rect::from_min_max(pos2(r.left(), r.top() + 36.0), r.max);
    if feld.height() < 12.0 {
        return;
    }
    p.rect_filled(feld, theme::ecke_s(), theme::WELL);
    let b = (feld.width() - 7.0 * theme::abstand::XS) / MB_BAENDER as f32;
    for band in &m.baender {
        let i = band.platz as usize;
        let spalte = Rect::from_min_size(pos2(feld.left() + theme::abstand::XS + i as f32 * (b + theme::abstand::XS), feld.top() + 2.0), vec2(b, feld.height() - 4.0));
        let mitte = spalte.center().y;
        p.line_segment([pos2(spalte.left(), mitte), pos2(spalte.right(), mitte)], Stroke::new(1.0, theme::deckend(BAND_FARBEN[i], 0.5)));
        let Some(t) = u.geteilt.filter(|_| !u.umgangen && band.an) else { continue };
        let a = &t.anzeige.multiband.band[i];
        let dynamik = 0.5 * (a.gain_db[0].lesen() + a.gain_db[1].lesen());
        if dynamik.abs() > 0.05 {
            let y = mitte - (dynamik / 18.0).clamp(-1.0, 1.0) * spalte.height() * 0.5;
            p.rect_filled(Rect::from_min_max(pos2(spalte.left(), mitte.min(y)), pos2(spalte.right(), mitte.max(y))), 1.0, BAND_FARBEN[i]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kurve_folgt_den_bandgewichten() {
        let mut m = MbEinstellung::default();
        m.band_anlegen(200.0, 2000.0);
        let mut g = [0.0; MB_BAENDER];
        // neutral: 0 dB überall
        for f in [30.0, 632.0, 15_000.0] {
            assert!(kurve_db(&m, &g, f).abs() < 1e-9);
        }
        // −12 dB im Band: Mitte −11,5 dB, Kanten −4,07 dB (am Vorbild gemessen)
        g[0] = -12.0;
        assert!((kurve_db(&m, &g, 632.0) + 11.5).abs() < 0.01 && (kurve_db(&m, &g, 200.0) + 4.07).abs() < 0.01);
        // zwei Bänder nebeneinander, beide −6 dB: Dynamisch mit Beule, Linear flach
        m.baender[0].bis_hz = 1000.0;
        m.band_anlegen(1000.0, 5000.0);
        let g = [-6.0, -6.0, 0.0, 0.0, 0.0, 0.0];
        assert!((kurve_db(&m, &g, 1000.0) + 4.98).abs() < 0.02);
        m.modus = MbModus::Linear;
        assert!((kurve_db(&m, &g, 1000.0) + 6.0).abs() < 0.02);
    }

    #[test]
    fn neues_band_nimmt_die_groesste_luecke() {
        let mut m = MbEinstellung::default();
        assert_eq!(freie_luecke(&m), (mp::FREQ_MIN, mp::FREQ_MAX));
        m.band_anlegen(30.0, 200.0);
        assert_eq!(freie_luecke(&m), (200.0, mp::FREQ_MAX));
        m.band_anlegen(4000.0, 30_000.0);
        assert_eq!(freie_luecke(&m), (200.0, 4000.0));
        m.band_anlegen(200.0, 4000.0);
        // alles belegt: Werkseinstellung
        assert_eq!(freie_luecke(&m), (200.0, 2000.0));
    }
}
