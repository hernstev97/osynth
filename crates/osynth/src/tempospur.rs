//! Globale Spur über den Spuren (OSY-23), wie Logics globale Spuren: oben eine schmale Zeile
//! mit den Taktartwechseln, darunter die Tempo-Spur mit Punkten, Sprüngen und Rampen.
//! Ein- und ausblendbar mit G (Knopf „G Tempo“ in der Arrangement-Leiste).
//!
//! ## Bedienung der Tempopunkte (wie Automation-Punkte)
//! * Klick auf eine leere Stelle setzt einen Punkt, Drücken und gleich Ziehen setzt und zieht.
//! * Ziehen verschiebt: waagrecht rastet der Punkt auf das Raster des Arrangements (Alt+Umschalt
//!   ohne Raster), senkrecht in ganzen BPM (Umschalt: Zehntel). Ein Punkt bleibt zwischen
//!   seinen Nachbarn. Der Punkt am Songanfang (das Projekttempo) bewegt sich nur senkrecht.
//! * Doppelklick oder Entf löscht den Punkt.
//! * Rechtsklick auf einen Punkt: „Rampe zu diesem Punkt“ (das Tempo läuft vom vorigen Punkt
//!   gleichmäßig hierher) oder „Sprung“, „Löschen“.
//!
//! ## Taktart-Zeile
//! Klick auf einen Takt öffnet ein kleines Feld: Taktart ab diesem Takt wählen (gängige
//! Taktarten, Zähler und Nenner einzeln) oder den Wechsel löschen.
//!
//! Die Rechnung an den Punkten ([`punkt_setzen`], [`punkt_verschieben`], [`punkt_loeschen`],
//! [`rampe_setzen`]) ist ohne Bild und einzeln getestet. Paket A baut dieselbe Punkt-Bedienung
//! für Automation; der Hauptagent vereinigt beides, deshalb hängt hier nichts am Arrangement
//! außer Zeitachse und Raster.
use crate::malen;
use crate::raster::{RasterWahl, Zeitachse};
use crate::theme;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Stroke, pos2, vec2};
use osynth_modell::{Projekt, Taktart, Takte, TempoPunkt};

/// Höhe der Taktart-Zeile und der Tempo-Spur in Punkten.
pub const TAKTART_H: f32 = 24.0;
pub const TEMPO_H: f32 = 78.0;
/// So nah (Punkte) muss die Maus an einem Tempopunkt sein, um ihn zu greifen.
pub const FANG: f32 = 8.0;
/// Grenzen für Tempopunkte in der Oberfläche (wie das Tempo-Feld der Kopfzeile).
pub const BPM_MIN: f64 = 20.0;
pub const BPM_MAX: f64 = 400.0;
/// Kleinster Abstand eines Punkts zum Songanfang in Schlägen.
const MIN_SCHLAG: f64 = 1.0 / 64.0;
/// Farbe der Tempo-Kurve (ruhiges Blau, wie die Kurven im Entwurf der Automation).
fn kurve_farbe() -> Color32 { theme::tempo_kurve() }

/// Ein Punkt der Tempo-Spur: der Songanfang (`Projekt.tempo`) oder ein Punkt der Liste.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Punkt {
    Anfang,
    Index(usize),
}

/// Tempopunkt setzen. `schlag` ≤ 0 ändert das Tempo am Songanfang. Liegt dort schon ein Punkt,
/// bekommt er den neuen Wert. Liefert den Punkt.
pub fn punkt_setzen(p: &mut Projekt, schlag: f64, bpm: f64) -> Punkt {
    let bpm = bpm.clamp(BPM_MIN, BPM_MAX);
    if schlag < MIN_SCHLAG {
        p.tempo = bpm;
        return Punkt::Anfang;
    }
    if let Some(i) = p.tempo_punkte.iter().position(|x| (x.schlag - schlag).abs() < 1e-9) {
        p.tempo_punkte[i].bpm = bpm;
        return Punkt::Index(i);
    }
    p.tempo_punkte_ordnen();
    let i = p.tempo_punkte.partition_point(|x| x.schlag < schlag);
    p.tempo_punkte.insert(i, TempoPunkt { schlag, bpm, rampe: false });
    Punkt::Index(i)
}

/// Punkt verschieben. Er bleibt zwischen seinen Nachbarn (die Reihenfolge ändert sich nie),
/// der Songanfang bewegt sich nur im Tempo.
pub fn punkt_verschieben(p: &mut Projekt, punkt: Punkt, schlag: f64, bpm: f64) {
    let bpm = bpm.clamp(BPM_MIN, BPM_MAX);
    match punkt {
        Punkt::Anfang => p.tempo = bpm,
        Punkt::Index(i) => {
            let von = if i > 0 { p.tempo_punkte.get(i - 1).map(|x| x.schlag).unwrap_or(0.0) } else { MIN_SCHLAG };
            let bis = p.tempo_punkte.get(i + 1).map(|x| x.schlag).unwrap_or(f64::MAX);
            if let Some(x) = p.tempo_punkte.get_mut(i) {
                let unten = von.max(MIN_SCHLAG);
                x.schlag = schlag.clamp(unten, bis.max(unten));
                x.bpm = bpm;
            }
        }
    }
}

/// Punkt löschen. Der Songanfang bleibt (er ist das Projekttempo). `true`, wenn etwas gelöscht ist.
pub fn punkt_loeschen(p: &mut Projekt, punkt: Punkt) -> bool {
    match punkt {
        Punkt::Index(i) if i < p.tempo_punkte.len() => {
            p.tempo_punkte.remove(i);
            true
        }
        _ => false,
    }
}

/// Rampe zu diesem Punkt an oder aus (aus = das Tempo springt am Punkt).
pub fn rampe_setzen(p: &mut Projekt, punkt: Punkt, rampe: bool) {
    if let Punkt::Index(i) = punkt
        && let Some(x) = p.tempo_punkte.get_mut(i)
    {
        x.rampe = rampe;
    }
}

/// Lage (Schlag, BPM) eines Punkts.
pub fn punkt_wert(p: &Projekt, punkt: Punkt) -> Option<(f64, f64)> {
    match punkt {
        Punkt::Anfang => Some((0.0, osynth_modell::tempo::tempo_gueltig(p.tempo))),
        Punkt::Index(i) => p.tempo_punkte.get(i).map(|x| (x.schlag, x.bpm)),
    }
}

/// Wertebereich der Tempo-Spur: alle Tempi des Projekts mit Luft, auf Zehner gerundet,
/// mindestens 40 BPM hoch.
pub fn bereich(p: &Projekt) -> (f64, f64) {
    let anfang = osynth_modell::tempo::tempo_gueltig(p.tempo);
    let (lo, hi) = p.tempo_punkte.iter().filter(|x| x.bpm.is_finite()).fold((anfang, anfang), |(lo, hi), x| (lo.min(x.bpm), hi.max(x.bpm)));
    let mut lo = ((lo - 12.0) / 10.0).floor() * 10.0;
    let mut hi = ((hi + 12.0) / 10.0).ceil() * 10.0;
    if hi - lo < 40.0 {
        let fehlt = 40.0 - (hi - lo);
        lo -= (fehlt / 20.0).floor() * 10.0;
        hi = lo + 40.0;
    }
    (lo.max(0.0), hi.max(lo.max(0.0) + 40.0))
}

struct Zug {
    punkt: Punkt,
    /// Wertebereich beim Anfassen: bleibt während des Ziehens stehen, damit der Punkt der Maus folgt
    bereich: (f64, f64),
}

/// Zustand der globalen Spur zwischen den Bildern.
pub struct Tempospur {
    /// eingeblendet (G)
    pub sichtbar: bool,
    /// gewählter Tempopunkt (Entf löscht ihn)
    pub gewaehlt: Option<Punkt>,
    zug: Option<Zug>,
    /// Menü an einem Punkt (Rechtsklick): Punkt und Stelle
    punkt_menue: Option<(Punkt, Pos2)>,
    /// offenes Taktart-Feld: Taktnummer und Stelle
    taktart_feld: Option<(u32, Pos2)>,
    /// Flächen im letzten Bild (Tests, Bilder)
    pub tempo_rect: Rect,
    pub taktart_rect: Rect,
    /// Wertebereich im letzten Bild
    pub letzter_bereich: (f64, f64),
}

impl Default for Tempospur {
    fn default() -> Self {
        Tempospur {
            sichtbar: false,
            gewaehlt: None,
            zug: None,
            punkt_menue: None,
            taktart_feld: None,
            tempo_rect: Rect::NOTHING,
            taktart_rect: Rect::NOTHING,
            letzter_bereich: (100.0, 140.0),
        }
    }
}

/// Senkrechter Rand der Kurve in der Tempo-Spur (Punkte oben und unten).
const RAND: f32 = 9.0;

fn y_von(r: Rect, (lo, hi): (f64, f64), bpm: f64) -> f32 {
    let a = ((bpm - lo) / (hi - lo).max(1e-9)).clamp(0.0, 1.0) as f32;
    r.max.y - RAND - a * (r.height() - 2.0 * RAND)
}

fn bpm_bei(r: Rect, (lo, hi): (f64, f64), y: f32) -> f64 {
    let a = ((r.max.y - RAND - y) / (r.height() - 2.0 * RAND).max(1.0)).clamp(0.0, 1.0) as f64;
    lo + a * (hi - lo)
}

fn bpm_text(bpm: f64) -> String {
    if (bpm - bpm.round()).abs() < 0.005 { format!("{}", bpm.round() as i64) } else { theme::zahl(bpm, 1) }
}

impl Tempospur {
    /// Höhe der globalen Spur (0, wenn ausgeblendet).
    pub fn hoehe(&self) -> f32 {
        if self.sichtbar { TAKTART_H + TEMPO_H } else { 0.0 }
    }

    /// G: ein- und ausblenden.
    pub fn umschalten(&mut self) {
        self.sichtbar = !self.sichtbar;
        if !self.sichtbar {
            self.gewaehlt = None;
            self.zug = None;
            self.punkt_menue = None;
            self.taktart_feld = None;
        }
    }

    /// Entf: den gewählten Punkt löschen. `true`, wenn die Taste hier verbraucht ist.
    pub fn loeschen(&mut self, p: &mut Projekt) -> bool {
        let Some(g) = self.gewaehlt.take() else { return false };
        self.sichtbar && punkt_loeschen(p, g)
    }

    /// Bildschirmlage eines Punkts im letzten Bild (Tests und Bilder).
    pub fn punkt_lage(&self, p: &Projekt, achse: &Zeitachse, punkt: Punkt) -> Option<Pos2> {
        let (s, bpm) = punkt_wert(p, punkt)?;
        Some(pos2(self.tempo_rect.min.x + achse.x(s), y_von(self.tempo_rect, self.letzter_bereich, bpm)))
    }

    /// Bildschirmlage zu Schlag und Tempo im letzten Bild (Tests und Bilder).
    pub fn lage(&self, achse: &Zeitachse, schlag: f64, bpm: f64) -> Pos2 {
        pos2(self.tempo_rect.min.x + achse.x(schlag), y_von(self.tempo_rect, self.letzter_bereich, bpm))
    }

    /// Bildschirm-x der Mitte des Takts `takt` in der Taktart-Zeile (Tests und Bilder).
    pub fn takt_lage(&self, p: &Projekt, achse: &Zeitachse, takt: i64) -> Pos2 {
        let t = p.zeitkarte().takt(takt);
        pos2(self.taktart_rect.min.x + achse.x(t.anfang + t.laenge() / 2.0), self.taktart_rect.center().y)
    }

    /// Zeichnen und bedienen. `flaeche` liegt zwischen Lineal und Spuren, `kopf` links daneben
    /// (Spalte der Spurköpfe).
    #[allow(clippy::too_many_arguments)]
    pub fn zeichnen(&mut self, ui: &mut egui::Ui, flaeche: Rect, kopf: Rect, achse: &Zeitachse, raster: RasterWahl, p: &mut Projekt, position: f64) {
        if !self.sichtbar || flaeche.height() < 4.0 {
            return;
        }
        let karte_vorher = p.zeitkarte();
        let taktart_r = Rect::from_min_size(flaeche.min, vec2(flaeche.width(), TAKTART_H));
        let tempo_r = Rect::from_min_max(pos2(flaeche.min.x, taktart_r.max.y), flaeche.max);
        self.taktart_rect = taktart_r;
        self.tempo_rect = tempo_r;
        // jeder Mausdruck außerhalb der Tempo-Spur hebt die Punktauswahl auf (Entf gehört dann
        // wieder den Clips)
        if ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|m| !tempo_r.contains(m))) && self.punkt_menue.is_none() {
            self.gewaehlt = None;
        }
        self.koepfe(ui, kopf, p, position);
        self.taktarten(ui, taktart_r, achse, p);
        self.tempo(ui, tempo_r, achse, raster, p);
        self.punkt_menue_zeigen(ui.ctx(), p);
        self.taktart_feld_zeigen(ui.ctx(), p);
        // Logic: Clips, die in Echtzeit laufen, behalten bei einer Tempoänderung ihre Dauer
        crate::zeitfeld::clips_nachfuehren(p, &karte_vorher);
        // Trennlinien: unter der Taktart-Zeile fein, unter der Tempo-Spur zur Spurfläche hin
        let pa = ui.painter().with_clip_rect(flaeche.union(kopf));
        malen::hstrich(&pa, kopf.min.x, flaeche.max.x, taktart_r.max.y - 1.0, theme::div());
        malen::hstrich(&pa, kopf.min.x, flaeche.max.x, flaeche.max.y - 1.0, theme::line());
    }

    /// Links: Namen der beiden Zeilen, Werte an der Abspielposition, Skala der Tempo-Spur.
    fn koepfe(&self, ui: &mut egui::Ui, r: Rect, p: &Projekt, position: f64) {
        let pa = ui.painter().with_clip_rect(r);
        pa.rect_filled(r, 0.0, theme::panel());
        let zk = p.zeitkarte();
        let hier = position.max(0.0);
        let ta = zk.taktart_bei(hier);
        let zeile_t = Rect::from_min_size(r.min, vec2(r.width() - 1.0, TAKTART_H));
        let zeile_b = Rect::from_min_max(pos2(r.min.x, zeile_t.max.y), pos2(r.max.x - 1.0, r.max.y));
        let x = r.min.x + theme::abstand::L;
        pa.text(pos2(x, zeile_t.center().y), Align2::LEFT_CENTER, "Taktart", theme::schrift_medium(theme::FS_TEXT), theme::t_2());
        pa.text(pos2(zeile_t.max.x - 40.0, zeile_t.center().y), Align2::RIGHT_CENTER, format!("{}/{}", ta.zaehler, ta.nenner), theme::schrift_medium(theme::FS_TEXT), theme::t());
        pa.text(pos2(x, zeile_b.min.y + theme::abstand::XL), Align2::LEFT_CENTER, "Tempo", theme::schrift_medium(theme::FS_TEXT), theme::t_2());
        let wert = format!("{} BPM", theme::zahl(zk.tempo_bei(hier), 1));
        pa.text(pos2(zeile_b.max.x - 40.0, zeile_b.min.y + theme::abstand::XL), Align2::RIGHT_CENTER, wert, theme::schrift_medium(theme::FS_TEXT), theme::t());
        // Skala rechts außen: oberer und unterer Wert des Bereichs
        let (lo, hi) = self.zug.as_ref().map(|z| z.bereich).unwrap_or_else(|| bereich(p));
        let rahmen = Rect::from_min_max(pos2(zeile_b.min.x, zeile_b.min.y), pos2(zeile_b.max.x, zeile_b.max.y));
        for (bpm, anker) in [(hi, Align2::RIGHT_TOP), (lo, Align2::RIGHT_BOTTOM)] {
            let y = y_von(rahmen, (lo, hi), bpm);
            let ty = if anker == Align2::RIGHT_TOP { y - theme::abstand::XS } else { y + theme::abstand::XS };
            pa.text(pos2(zeile_b.max.x - theme::abstand::M, ty), anker, bpm_text(bpm), theme::schrift(theme::FS_KLEIN), theme::t_3());
        }
    }

    /// Taktart-Zeile: Marken an den Wechseln, Klick öffnet das Feld für den Takt unter der Maus.
    fn taktarten(&mut self, ui: &mut egui::Ui, r: Rect, achse: &Zeitachse, p: &mut Projekt) {
        let pa = ui.painter().with_clip_rect(r);
        pa.rect_filled(r, 0.0, theme::head());
        let zk = p.zeitkarte();
        let resp = ui.interact(r, Id::unique("tempospur-taktart"), Sense::click()).on_hover_text("Klick: Taktart ab diesem Takt");
        let maus = resp.hover_pos();
        let unter_maus = maus.map(|m| zk.takt_bei(achse.schlag(m.x - r.min.x).max(0.0)));
        // Takt unter der Maus leicht hinterlegen: dorthin käme ein Wechsel
        if let Some(t) = unter_maus {
            let hr = Rect::from_min_max(pos2(r.min.x + achse.x(t.anfang), r.min.y), pos2(r.min.x + achse.x(t.ende()), r.max.y - 1.0));
            pa.rect_filled(hr.intersect(r), 0.0, theme::ctl_hover());
        }
        let offen = self.taktart_feld.map(|f| f.0 as i64);
        for (i, a) in zk.taktarten().enumerate() {
            let x = r.min.x + achse.x(a.anfang);
            if x > r.max.x {
                break;
            }
            let aktiv = offen == Some(a.nummer);
            let farbe = if aktiv { theme::amber() } else if i == 0 { theme::t_2() } else { theme::t() };
            malen::vstrich(&pa, x, r.min.y + theme::abstand::XS, r.max.y - 1.0, if aktiv { theme::amber() } else { theme::ctl_hi() });
            pa.text(pos2(x + theme::abstand::S, r.center().y), Align2::LEFT_CENTER, format!("{}/{}", a.taktart.zaehler, a.taktart.nenner), theme::schrift_medium(theme::FS_NEBEN), farbe);
        }
        if resp.clicked()
            && let (Some(t), Some(m)) = (unter_maus, maus)
        {
            self.taktart_feld = Some((t.nummer.max(1) as u32, pos2(m.x.min(r.max.x - 250.0).max(r.min.x), r.max.y + 4.0)));
        }
    }

    /// Tempo-Spur: Kurve, Punkte, Maus.
    fn tempo(&mut self, ui: &mut egui::Ui, r: Rect, achse: &Zeitachse, raster: RasterWahl, p: &mut Projekt) {
        let pa = ui.painter().with_clip_rect(r);
        let ppp = pa.pixels_per_point();
        pa.rect_filled(r, 0.0, theme::well());
        let zk = p.zeitkarte();
        // Taktlinien zur Orientierung (wie im Spurbereich, nur die Takte)
        for l in crate::raster::rasterlinien(achse, r.width(), &zk, crate::raster::Raster::Takt) {
            if l.stufe == crate::raster::Stufe::Takt {
                malen::vstrich(&pa, r.min.x + achse.x(l.schlag), r.min.y, r.max.y, theme::hair());
            }
        }
        let b = self.zug.as_ref().map(|z| z.bereich).unwrap_or_else(|| bereich(p));
        self.letzter_bereich = b;
        let bx = |s: f64| r.min.x + achse.x(s);
        let by = |bpm: f64| y_von(r, b, bpm);
        // waagrechte Hilfslinie in der Mitte des Bereichs
        malen::hstrich(&pa, r.min.x, r.max.x, by((b.0 + b.1) / 2.0), theme::div());

        // Kurve: je Stück eine Strecke (Rampen sind über die Schläge gerade), Sprünge senkrecht
        let rechts = achse.schlag(r.width());
        let mut linie: Vec<Pos2> = Vec::new();
        for s in zk.stuecke() {
            let ende = if s.bis.is_finite() { s.bis } else { rechts.max(s.von) + 1.0 };
            linie.push(pos2(bx(s.von), by(s.bpm_von)));
            linie.push(pos2(bx(ende), by(s.bpm_bis)));
        }
        // Fläche darunter, dann die Linie
        let unten = r.max.y;
        for w in linie.windows(2) {
            if w[1].x <= w[0].x || w[1].x < r.min.x || w[0].x > r.max.x {
                continue;
            }
            malen::flaeche_fuellen(&pa, &[w[0], w[1], pos2(w[1].x, unten), pos2(w[0].x, unten)], kurve_farbe().gamma_multiply(0.13));
        }
        pa.add(egui::Shape::line(linie, Stroke::new(1.5, kurve_farbe())));

        // Punkte
        let mut punkte: Vec<(Punkt, Pos2)> = vec![(Punkt::Anfang, pos2(bx(0.0), by(zk.tempo_anfang())))];
        punkte.extend(p.tempo_punkte.iter().enumerate().filter(|(_, x)| x.schlag.is_finite() && x.bpm.is_finite()).map(|(i, x)| (Punkt::Index(i), pos2(bx(x.schlag), by(x.bpm)))));
        let treffer = |m: Pos2| -> Option<Punkt> {
            punkte
                .iter()
                .filter(|(_, q)| q.distance(m) <= FANG)
                .min_by(|a, b| a.1.distance(m).total_cmp(&b.1.distance(m)))
                .map(|(k, _)| *k)
        };

        let resp = ui.interact(r, Id::unique("tempospur-tempo"), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Tempo-Spur"));
        let maus = resp.interact_pointer_pos().or(resp.hover_pos());
        let mods = ui.input(|i| i.modifiers);
        let unter_maus = maus.and_then(treffer);
        let schlag_bei = |m: Pos2| -> f64 {
            let s = achse.schlag(m.x - r.min.x).max(0.0);
            if crate::raster::einrasten_aus(&mods) { s } else { raster.einrasten(s, &zk) }
        };
        let tempo_bei = |m: Pos2, b: (f64, f64)| -> f64 {
            let v = bpm_bei(r, b, m.y);
            if mods.shift && !mods.alt { (v * 10.0).round() / 10.0 } else { v.round() }
        };

        if resp.drag_started_by(egui::PointerButton::Primary) {
            let ursprung = ui.input(|i| i.pointer.press_origin()).or(maus);
            if let Some(m) = ursprung {
                let punkt = match treffer(m) {
                    Some(k) => k,
                    // Drücken und gleich ziehen: Punkt anlegen und mitnehmen
                    None => punkt_setzen(p, schlag_bei(m), tempo_bei(m, b)),
                };
                self.gewaehlt = Some(punkt);
                self.zug = Some(Zug { punkt, bereich: b });
            }
        }
        if resp.dragged_by(egui::PointerButton::Primary)
            && let (Some(z), Some(m)) = (&self.zug, maus)
        {
            punkt_verschieben(p, z.punkt, schlag_bei(m), tempo_bei(m, z.bereich));
        }
        if resp.drag_stopped() {
            self.zug = None;
        }
        if resp.double_clicked() {
            if let Some(k) = unter_maus
                && punkt_loeschen(p, k)
            {
                self.gewaehlt = None;
            }
        } else if resp.clicked()
            && let Some(m) = maus
        {
            self.gewaehlt = Some(match unter_maus {
                Some(k) => k,
                None => punkt_setzen(p, schlag_bei(m), tempo_bei(m, b)),
            });
        }
        if resp.secondary_clicked()
            && let (Some(k), Some(m)) = (unter_maus, maus)
        {
            self.gewaehlt = Some(k);
            self.punkt_menue = Some((k, m + vec2(6.0, 6.0)));
        }
        if unter_maus.is_some() || self.zug.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }

        // Punkte zeichnen (nach der Bedienung: mit der neuen Lage)
        let zk = p.zeitkarte();
        let b = self.zug.as_ref().map(|z| z.bereich).unwrap_or(b);
        let by = |bpm: f64| y_von(r, b, bpm);
        let mut punkte: Vec<(Punkt, Pos2, f64)> = vec![(Punkt::Anfang, pos2(bx(0.0), by(zk.tempo_anfang())), zk.tempo_anfang())];
        punkte.extend(p.tempo_punkte.iter().enumerate().filter(|(_, x)| x.schlag.is_finite() && x.bpm.is_finite()).map(|(i, x)| (Punkt::Index(i), pos2(bx(x.schlag), by(x.bpm)), x.bpm)));
        let aktiv = self.zug.as_ref().map(|z| z.punkt).or(unter_maus);
        for (k, q, _) in &punkte {
            if q.x < r.min.x - 6.0 || q.x > r.max.x + 6.0 {
                continue;
            }
            let gewaehlt = self.gewaehlt == Some(*k);
            let q = pos2(malen::px(q.x, ppp), malen::px(q.y, ppp));
            let (radius, kern) = if gewaehlt || aktiv == Some(*k) { (4.5, if gewaehlt { theme::amber() } else { theme::t_hi() }) } else { (3.5, theme::t_hi()) };
            pa.circle_filled(q, radius + 1.5, theme::well());
            pa.circle_filled(q, radius, kern);
        }
        // Wert am gezogenen oder überfahrenen Punkt
        if let Some(k) = aktiv
            && let Some((_, q, bpm)) = punkte.iter().find(|x| x.0 == k)
            && let Some((s, _)) = punkt_wert(p, k)
        {
            let tp = zk.position(s);
            let text = format!("{} BPM · {}.{}.{}", bpm_text(*bpm), tp.takt, tp.schlag, tp.teil);
            let font = theme::schrift_medium(theme::FS_NEBEN);
            let tb = malen::textbreite(&pa, &text, font.clone());
            let b = tb + 2.0 * theme::abstand::S;
            let links = (q.x + theme::abstand::M).min(r.max.x - b - theme::abstand::XS).max(r.min.x + theme::abstand::XS);
            let oben = if q.y - theme::H_XS - theme::abstand::S < r.min.y + theme::abstand::XXS { q.y + theme::abstand::M } else { q.y - theme::H_XS - theme::abstand::S };
            let tr = malen::px_rect(Rect::from_min_size(pos2(links, oben), vec2(b, theme::H_XS)), ppp);
            pa.rect_filled(tr, theme::ecke_s(), theme::head());
            malen::rahmen(&pa, tr, theme::RADIUS_S, theme::fenster_rand());
            pa.text(tr.center(), Align2::CENTER_CENTER, text, font, theme::t_hi());
        }
    }

    /// Menü am Punkt (Rechtsklick): Rampe oder Sprung, Löschen.
    fn punkt_menue_zeigen(&mut self, ctx: &egui::Context, p: &mut Projekt) {
        let Some((punkt, pos)) = self.punkt_menue else { return };
        let mut zu = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let rampe = matches!(punkt, Punkt::Index(i) if p.tempo_punkte.get(i).is_some_and(|x| x.rampe));
        let anfang = punkt == Punkt::Anfang;
        let inner = egui::Area::new(Id::unique("tempospur-punkt-menue")).order(egui::Order::Foreground).fixed_pos(pos).constrain(true).show(ctx, |ui| {
            malen::menue_rahmen().show(ui, |ui| {
                ui.set_width(220.0);
                malen::menue_titel(ui, "Tempopunkt");
                if malen::menue_eintrag(ui, "Sprung an diesem Punkt", if !rampe && !anfang { malen::HAKEN } else { "" }, !anfang).clicked() {
                    rampe_setzen(p, punkt, false);
                    zu = true;
                }
                if malen::menue_eintrag(ui, "Rampe zu diesem Punkt", if rampe { malen::HAKEN } else { "" }, !anfang).clicked() {
                    rampe_setzen(p, punkt, true);
                    zu = true;
                }
                malen::menue_trenner(ui);
                if malen::menue_eintrag(ui, "Punkt löschen", "Entf", !anfang).clicked() {
                    punkt_loeschen(p, punkt);
                    self.gewaehlt = None;
                    zu = true;
                }
            })
        });
        let rect = inner.response.rect;
        let daneben = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|m| !rect.contains(m)));
        if zu || daneben {
            self.punkt_menue = None;
        }
    }

    /// Feld „Taktart ab Takt N“: gängige Taktarten, Zähler und Nenner einzeln, Wechsel löschen.
    fn taktart_feld_zeigen(&mut self, ctx: &egui::Context, p: &mut Projekt) {
        let Some((takt, pos)) = self.taktart_feld else { return };
        let mut zu = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let zk = p.zeitkarte();
        let jetzt = zk.takt(takt as i64).taktart;
        let hat_wechsel = takt > 1 && p.taktwechsel.iter().any(|w| w.takt == takt);
        let mut neu: Option<Taktart> = None;
        let mut loeschen = false;
        let inner = egui::Area::new(Id::unique("tempospur-taktart-feld")).order(egui::Order::Foreground).fixed_pos(pos).constrain(true).show(ctx, |ui| {
            malen::menue_rahmen().show(ui, |ui| {
                ui.set_width(236.0);
                ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                malen::menue_titel(ui, &if takt <= 1 { "Taktart am Songanfang".to_string() } else { format!("Taktart ab Takt {takt}") });
                let knopf = |ui: &mut egui::Ui, text: &str, name: &str, an: bool, breite: f32| -> bool {
                    let (rr, rs) = ui.allocate_exact_size(vec2(breite, theme::H_M), Sense::click());
                    rs.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                    let (bg, fg) = theme::knopf_farben(theme::Knopf::Still, theme::Zustand::von(&rs).an(an));
                    if let Some(bg) = bg {
                        ui.painter().rect_filled(rr, theme::ecke_m(), bg);
                    }
                    ui.painter().text(rr.center(), Align2::CENTER_CENTER, text, theme::schrift_medium(theme::FS_TEXT), fg);
                    rs.clicked()
                };
                for zeile in [[(2u8, 4u8), (3, 4), (4, 4), (5, 4)], [(6, 8), (7, 8), (9, 8), (12, 8)]] {
                    ui.horizontal(|ui| {
                        for (z, n) in zeile {
                            let text = format!("{z}/{n}");
                            if knopf(ui, &text, &text, jetzt == (Taktart { zaehler: z, nenner: n }), 57.0) {
                                neu = Some(Taktart { zaehler: z, nenner: n });
                            }
                        }
                    });
                }
                malen::menue_trenner(ui);
                // Zähler und Nenner einzeln
                for (name, nenner) in [("Zähler", false), ("Nenner", true)] {
                    ui.horizontal(|ui| {
                        let (lr, _) = ui.allocate_exact_size(vec2(84.0, theme::H_M), Sense::hover());
                        ui.painter().text(pos2(lr.min.x + theme::abstand::M, lr.center().y), Align2::LEFT_CENTER, name, theme::schrift(theme::FS_TEXT), theme::t_2());
                        if knopf(ui, "−", &format!("{name} −"), false, 34.0) {
                            neu = Some(crate::zeitfeld::taktart_schritt(jetzt, nenner, -1));
                        }
                        let (wr, _) = ui.allocate_exact_size(vec2(44.0, theme::H_M), Sense::hover());
                        let wert = if nenner { jetzt.nenner } else { jetzt.zaehler };
                        ui.painter().text(wr.center(), Align2::CENTER_CENTER, wert.to_string(), theme::schrift_medium(theme::FS_BASIS), theme::t_hi());
                        if knopf(ui, "+", &format!("{name} +"), false, 34.0) {
                            neu = Some(crate::zeitfeld::taktart_schritt(jetzt, nenner, 1));
                        }
                    });
                }
                if takt > 1 {
                    malen::menue_trenner(ui);
                    if malen::menue_eintrag(ui, "Wechsel löschen", "", hat_wechsel).clicked() {
                        loeschen = true;
                    }
                }
            })
        });
        if let Some(t) = neu {
            p.taktart_setzen(takt, t);
        }
        if loeschen {
            p.taktwechsel_entfernen(takt);
            zu = true;
        }
        let rect = inner.response.rect;
        let daneben = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|m| !rect.contains(m)));
        if zu || daneben {
            self.taktart_feld = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punkte_setzen_verschieben_loeschen() {
        let mut p = Projekt::neu("T", 120.0);
        assert_eq!(punkt_setzen(&mut p, 16.0, 140.0), Punkt::Index(0));
        assert_eq!(punkt_setzen(&mut p, 8.0, 100.0), Punkt::Index(0), "bleibt nach Lage geordnet");
        assert_eq!(punkt_setzen(&mut p, 32.0, 90.0), Punkt::Index(2));
        assert_eq!(p.tempo_punkte.iter().map(|x| x.schlag).collect::<Vec<_>>(), vec![8.0, 16.0, 32.0]);
        // am selben Schlag: der Punkt bekommt den neuen Wert, kein zweiter
        assert_eq!(punkt_setzen(&mut p, 16.0, 150.0), Punkt::Index(1));
        assert_eq!(p.tempo_punkte.len(), 3);
        assert_eq!(p.tempo_punkte[1].bpm, 150.0);
        // Songanfang: das Projekttempo
        assert_eq!(punkt_setzen(&mut p, 0.0, 111.0), Punkt::Anfang);
        assert_eq!(p.tempo, 111.0);
        // verschieben: bleibt zwischen den Nachbarn
        punkt_verschieben(&mut p, Punkt::Index(1), 40.0, 130.0);
        assert_eq!((p.tempo_punkte[1].schlag, p.tempo_punkte[1].bpm), (32.0, 130.0));
        punkt_verschieben(&mut p, Punkt::Index(1), 2.0, 130.0);
        assert_eq!(p.tempo_punkte[1].schlag, 8.0);
        punkt_verschieben(&mut p, Punkt::Index(0), -5.0, 5000.0);
        assert_eq!((p.tempo_punkte[0].schlag, p.tempo_punkte[0].bpm), (MIN_SCHLAG, BPM_MAX));
        punkt_verschieben(&mut p, Punkt::Anfang, 12.0, 95.0);
        assert_eq!(p.tempo, 95.0, "der Songanfang bewegt sich nur im Tempo");
        // Rampe
        rampe_setzen(&mut p, Punkt::Index(2), true);
        assert!(p.tempo_punkte[2].rampe);
        rampe_setzen(&mut p, Punkt::Anfang, true);
        // löschen
        assert!(!punkt_loeschen(&mut p, Punkt::Anfang), "das Projekttempo bleibt");
        assert!(punkt_loeschen(&mut p, Punkt::Index(1)));
        assert_eq!(p.tempo_punkte.len(), 2);
        assert!(!punkt_loeschen(&mut p, Punkt::Index(7)));
    }

    #[test]
    fn wertebereich() {
        let mut p = Projekt::neu("T", 120.0);
        assert_eq!(bereich(&p), (100.0, 140.0));
        p.tempo_punkte = vec![TempoPunkt { schlag: 8.0, bpm: 174.0, rampe: false }, TempoPunkt { schlag: 16.0, bpm: 87.0, rampe: true }];
        assert_eq!(bereich(&p), (70.0, 190.0));
        let r = Rect::from_min_size(pos2(0.0, 100.0), vec2(500.0, TEMPO_H));
        let b = bereich(&p);
        for bpm in [70.0, 87.0, 120.0, 174.0, 190.0] {
            assert!((bpm_bei(r, b, y_von(r, b, bpm)) - bpm).abs() < 1e-3, "{bpm}");
        }
        assert!(y_von(r, b, 190.0) < y_von(r, b, 70.0), "schneller liegt oben");
        p.tempo = 30.0;
        p.tempo_punkte.clear();
        assert_eq!(bereich(&p), (10.0, 50.0));
    }
}
