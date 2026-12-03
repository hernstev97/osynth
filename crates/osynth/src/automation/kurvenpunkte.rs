//! Punkte einer Kurve bearbeiten: wiederverwendbar für jede Kurve aus Punkten über der Zeit
//! (Automation in den Unterspuren, Tempo-Spur von Paket Z).
//!
//! Die Kurve ist eine Liste von `osynth_modell::Punkt` (Schlag, Wert 0…1, Form bis zum nächsten
//! Punkt). Der Aufrufer zeichnet den Hintergrund und gibt Fläche, Zeitachse, Raster und
//! Werkzeug ([`Modus`]) vor; [`Editor::zeigen`] zeichnet Kurve und Punkte und bedient sie.
//!
//! Bedienung (Logic, mit Stevens Vorgaben aus dem Plan):
//! * **Zeiger:** Klick setzt einen Punkt (auf der Linie: genau auf ihr), Ziehen verschiebt die
//!   gewählten Punkte gemeinsam, Ziehen im Leeren wählt mit dem Gummiband, Umschalt fügt zur
//!   Auswahl hinzu, Doppelklick löscht den Punkt. **Alt+Umschalt** hebt das Raster beim Ziehen auf.
//! * **Stift:** Klick setzt einen Punkt, Ziehen zeichnet frei (bestehende Punkte im
//!   überfahrenen Bereich werden ersetzt), Umschalt+Ziehen zieht eine gerade Linie.
//! * **Auswahl** (Automation-Auswahl): Ziehen wählt alle Punkte eines Zeitbereichs, Ziehen an
//!   einem gewählten Punkt verschiebt sie.
//! * **Kurve** (Automation-Kurve): an einer Strecke senkrecht ziehen biegt sie, waagrecht
//!   ziehen macht ein S daraus, Doppelklick macht sie wieder gerade.
//! * Rechtsklick: Punkt löschen, Form der Strecke (gerade, Sprung, Bogen, S-Bogen).
//! * Entf löscht die Auswahl ([`Editor::entf`]).
use crate::raster::{RasterWahl, Zeitachse};
use crate::theme;
use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_modell::{Kurvenform, Punkt, Zeitkarte};

/// Werkzeug in der Kurve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modus {
    Zeiger,
    Stift,
    Auswahl,
    Kurve,
}

/// Abstand der Werte 0 und 1 vom oberen und unteren Rand der Fläche
pub const RAND: f32 = 6.0;
/// Radius eines Punkts
pub const PUNKT_R: f32 = 3.5;
/// So nah muss die Maus an einem Punkt bzw. der Linie sein
const GREIF_PUNKT: f32 = 7.0;
const GREIF_LINIE: f32 = 5.0;
/// Pixel Ziehweg für volle Biegung
const BIEGE_WEG: f32 = 48.0;
/// Biegung, die das Menü „Bogen“ setzt
const BOGEN_STANDARD: f64 = 0.5;
/// Toleranz beim Ausdünnen einer frei gezeichneten Linie
const ZEICHNEN_AUSDUENNEN: f64 = 0.004;

/// Was der Aufrufer vorgibt.
pub struct Flaeche<'a> {
    pub rect: Rect,
    /// Zeit ↔ x relativ zur linken Kante von `rect`
    pub achse: &'a Zeitachse,
    pub raster: RasterWahl,
    /// Takte entlang der Taktartwechsel (OSY-23): Einrasten wie im Arrangement
    pub takte: &'a Zeitkarte,
    pub modus: Modus,
    /// Farbe der Linie
    pub farbe: Color32,
    /// Wert, der ohne Punkte gilt (fester Wert): als gestrichelte Linie
    pub ruhe: Option<f64>,
    /// Kurve wirkt gerade nicht (Modus Aus): blasser
    pub gedimmt: bool,
    /// Schalter: Werte nur 0 oder 1
    pub schalter: bool,
    /// Auswahl und Bereich zeigen (diese Kurve ist die zuletzt angefasste)
    pub aktiv: bool,
    /// Wert als Text für die Marke am Punkt („−4,8 dB“)
    pub wert_text: &'a dyn Fn(f64) -> String,
}

impl Flaeche<'_> {
    pub fn x(&self, schlag: f64) -> f32 {
        self.rect.min.x + self.achse.x(schlag)
    }
    pub fn schlag(&self, x: f32) -> f64 {
        self.achse.schlag(x - self.rect.min.x).max(0.0)
    }
    pub fn y(&self, wert: f64) -> f32 {
        y_von(self.rect, wert)
    }
    pub fn wert(&self, y: f32) -> f64 {
        let w = wert_von(self.rect, y);
        if self.schalter { if w >= 0.5 { 1.0 } else { 0.0 } } else { w }
    }
    pub fn lage(&self, p: &Punkt) -> Pos2 {
        pos2(self.x(p.schlag), self.y(p.wert))
    }
    fn einrasten(&self, schlag: f64, frei: bool) -> f64 {
        if frei { schlag } else { self.raster.einrasten(schlag, self.takte) }.max(0.0)
    }
}

/// Bildschirm-y eines Werts 0…1 in `rect`.
pub fn y_von(rect: Rect, wert: f64) -> f32 {
    rect.max.y - RAND - (rect.height() - 2.0 * RAND) * wert.clamp(0.0, 1.0) as f32
}

/// Wert 0…1 zu einem Bildschirm-y in `rect`.
pub fn wert_von(rect: Rect, y: f32) -> f64 {
    let h = (rect.height() - 2.0 * RAND).max(1.0);
    (((rect.max.y - RAND - y) / h) as f64).clamp(0.0, 1.0)
}

#[derive(Clone, Debug)]
enum Ziehen {
    Punkte { start: Pos2, urspruenge: Vec<Punkt>, griff: usize },
    Gummiband { start: Pos2, vorher: Vec<usize> },
    Bereich { anker: f64 },
    Zeichnen { von: f64, letzter: f64 },
    Linie { von: (f64, f64) },
    Biegen { strecke: usize, start: Pos2, form: Kurvenform, steigt: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Treffer {
    Punkt(usize),
    /// Strecke hinter Punkt `i`; `bool`: die Maus liegt auf der Linie
    Strecke(usize, bool),
    Leer,
}

/// Was in einem Bild passiert ist.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Antwort {
    /// Punkte geändert
    pub geaendert: bool,
    /// in der Fläche wurde gedrückt (sie bekommt Auswahl und Tasten)
    pub gedrueckt: bool,
}

/// Zustand der Bedienung einer Kurve (Auswahl, laufendes Ziehen).
#[derive(Default, Debug)]
pub struct Editor {
    /// gewählte Punkte (Indizes)
    pub auswahl: Vec<usize>,
    /// gewählter Zeitbereich des Auswahl-Werkzeugs
    pub bereich: Option<(f64, f64)>,
    ziehen: Option<Ziehen>,
    /// Ziel des Kontextmenüs
    menue: Option<(Option<usize>, Option<usize>)>,
}

fn runden(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

impl Editor {
    pub fn leeren(&mut self) {
        self.auswahl.clear();
        self.bereich = None;
        self.ziehen = None;
    }

    pub fn zieht(&self) -> bool {
        self.ziehen.is_some()
    }

    /// Entf: gewählte Punkte löschen. Liefert, ob etwas gelöscht wurde.
    pub fn entf(&mut self, punkte: &mut Vec<Punkt>) -> bool {
        if self.auswahl.is_empty() {
            return false;
        }
        let mut i = 0;
        let weg = &self.auswahl;
        punkte.retain(|_| {
            let k = i;
            i += 1;
            !weg.contains(&k)
        });
        self.auswahl.clear();
        self.bereich = None;
        true
    }

    pub fn alle_waehlen(&mut self, punkte: &[Punkt]) {
        self.auswahl = (0..punkte.len()).collect();
    }

    fn treffer(f: &Flaeche, punkte: &[Punkt], m: Pos2) -> Treffer {
        // nächster Punkt in Greifweite (der spätere gewinnt bei gleichem Abstand: oben liegt der Sprung)
        let mut best: Option<(usize, f32)> = None;
        for (i, p) in punkte.iter().enumerate() {
            let d = f.lage(p).distance(m);
            if d <= GREIF_PUNKT && best.is_none_or(|b| d <= b.1) {
                best = Some((i, d));
            }
        }
        if let Some((i, _)) = best {
            return Treffer::Punkt(i);
        }
        let s = f.schlag(m.x);
        let n = punkte.partition_point(|p| p.schlag <= s);
        if n == 0 || n == punkte.len() {
            return Treffer::Leer;
        }
        let auf_linie = osynth_modell::automation::wert_bei(punkte, s).is_some_and(|w| (f.y(w) - m.y).abs() <= GREIF_LINIE);
        Treffer::Strecke(n - 1, auf_linie)
    }

    /// Kurve und Punkte zeichnen und bedienen.
    pub fn zeigen(&mut self, ui: &mut Ui, id: Id, f: &Flaeche, punkte: &mut Vec<Punkt>) -> Antwort {
        let mut aw = Antwort::default();
        let resp = ui.interact(f.rect, id, Sense::click_and_drag());
        let mods = ui.input(|i| i.modifiers);
        let frei = crate::raster::einrasten_aus(&mods);
        let maus = resp.hover_pos().or(resp.interact_pointer_pos());
        let druck = ui.input(|i| i.pointer.press_origin()).filter(|m| f.rect.contains(*m));
        if resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.any_pressed()) {
            aw.gedrueckt = true;
        }
        self.auswahl.retain(|i| *i < punkte.len());

        // ---- Ziehen beginnt am Druckpunkt
        if resp.drag_started_by(egui::PointerButton::Primary)
            && let Some(m) = druck.or(maus)
        {
            aw.gedrueckt = true;
            self.ziehen = Some(match (Self::treffer(f, punkte, m), f.modus) {
                (Treffer::Punkt(i), _) => {
                    if !self.auswahl.contains(&i) {
                        if !mods.shift {
                            self.auswahl.clear();
                        }
                        self.auswahl.push(i);
                    }
                    self.bereich = None;
                    Ziehen::Punkte { start: m, urspruenge: punkte.clone(), griff: i }
                }
                (Treffer::Strecke(i, _), Modus::Kurve) => Ziehen::Biegen { strecke: i, start: m, form: punkte[i].form, steigt: punkte[i + 1].wert >= punkte[i].wert },
                (_, Modus::Stift) if mods.shift => Ziehen::Linie { von: (f.einrasten(f.schlag(m.x), frei), f.wert(m.y)) },
                (_, Modus::Stift) => {
                    let s = runden(f.einrasten(f.schlag(m.x), frei));
                    punkte.retain(|p| p.schlag != s);
                    let i = punkte.partition_point(|p| p.schlag <= s);
                    punkte.insert(i, Punkt::neu(s, runden(f.wert(m.y))));
                    self.auswahl.clear();
                    aw.geaendert = true;
                    Ziehen::Zeichnen { von: s, letzter: s }
                }
                (_, Modus::Auswahl) => {
                    if !mods.shift {
                        self.auswahl.clear();
                    }
                    Ziehen::Bereich { anker: f.einrasten(f.schlag(m.x), frei) }
                }
                _ => Ziehen::Gummiband { start: m, vorher: if mods.shift { self.auswahl.clone() } else { Vec::new() } },
            });
        }

        // ---- Ziehen läuft
        let mut band: Option<Rect> = None;
        let mut linie: Option<(Pos2, Pos2)> = None;
        if resp.dragged()
            && let Some(m) = resp.interact_pointer_pos()
        {
            match self.ziehen.clone() {
                Some(Ziehen::Punkte { start, urspruenge, griff }) => {
                    if (m - start).length() > 0.5 && griff < urspruenge.len() {
                        let g = urspruenge[griff];
                        // der gegriffene Punkt rastet ein, die anderen behalten ihren Abstand
                        let ziel = f.einrasten(g.schlag + (f.schlag(m.x) - f.schlag(start.x)), frei);
                        let mut dx = ziel - g.schlag;
                        // gewählte Punkte überholen ihre Nachbarn nicht
                        let gew = |i: usize| self.auswahl.contains(&i);
                        for (i, p) in urspruenge.iter().enumerate().filter(|(i, _)| gew(*i)) {
                            if let Some(v) = (0..i).rev().find(|j| !gew(*j)) {
                                dx = dx.max(urspruenge[v].schlag - p.schlag);
                            }
                            if let Some(n) = (i + 1..urspruenge.len()).find(|j| !gew(*j)) {
                                dx = dx.min(urspruenge[n].schlag - p.schlag);
                            }
                            dx = dx.max(-p.schlag);
                        }
                        let dy = wert_von(f.rect, m.y) - wert_von(f.rect, start.y);
                        *punkte = urspruenge.clone();
                        for (i, p) in punkte.iter_mut().enumerate().filter(|(i, _)| gew(*i)) {
                            p.schlag = runden(p.schlag + dx);
                            let w = (urspruenge[i].wert + dy).clamp(0.0, 1.0);
                            p.wert = runden(if f.schalter { if w >= 0.5 { 1.0 } else { 0.0 } } else { w });
                        }
                        aw.geaendert = true;
                    }
                }
                Some(Ziehen::Gummiband { start, vorher }) => {
                    let g = Rect::from_two_pos(start, m);
                    self.auswahl = vorher;
                    for (i, p) in punkte.iter().enumerate() {
                        if g.contains(f.lage(p)) && !self.auswahl.contains(&i) {
                            self.auswahl.push(i);
                        }
                    }
                    band = Some(g);
                }
                Some(Ziehen::Bereich { anker }) => {
                    let s = f.einrasten(f.schlag(m.x), frei);
                    let (a, e) = (anker.min(s), anker.max(s));
                    self.bereich = Some((a, e));
                    self.auswahl = punkte.iter().enumerate().filter(|(_, p)| p.schlag >= a && p.schlag <= e).map(|(i, _)| i).collect();
                }
                Some(Ziehen::Zeichnen { von, letzter }) => {
                    let s = runden(f.einrasten(f.schlag(m.x), frei));
                    let (a, e) = (letzter.min(s), letzter.max(s));
                    // was überfahren wird, ersetzt die neue Linie
                    punkte.retain(|p| p.schlag < a || p.schlag > e || p.schlag == letzter && letzter != s);
                    let i = punkte.partition_point(|p| p.schlag <= s);
                    punkte.insert(i, Punkt::neu(s, runden(f.wert(m.y))));
                    self.ziehen = Some(Ziehen::Zeichnen { von, letzter: s });
                    aw.geaendert = true;
                }
                Some(Ziehen::Linie { von }) => {
                    linie = Some((pos2(f.x(von.0), f.y(von.1)), pos2(f.x(f.einrasten(f.schlag(m.x), frei)), f.y(f.wert(m.y)))));
                }
                Some(Ziehen::Biegen { strecke, start, form, steigt }) => {
                    let d = m - start;
                    if let Some(p) = punkte.get_mut(strecke) {
                        let neu = if d.length() < 3.0 {
                            form
                        } else if d.y.abs() >= d.x.abs() {
                            // nach oben ziehen wölbt die Strecke nach oben
                            let hoch = (-d.y / BIEGE_WEG).clamp(-1.0, 1.0) as f64;
                            Kurvenform::Bogen { biegung: runden(if steigt { -hoch } else { hoch }) }
                        } else {
                            Kurvenform::SBogen { biegung: runden((d.x / BIEGE_WEG).clamp(-1.0, 1.0) as f64) }
                        };
                        if p.form != neu {
                            p.form = neu;
                            aw.geaendert = true;
                        }
                    }
                }
                None => {}
            }
        }

        // ---- Loslassen
        if resp.drag_stopped() {
            match self.ziehen.take() {
                Some(Ziehen::Linie { von }) => {
                    if let Some(m) = resp.interact_pointer_pos().or(maus) {
                        let bis = (f.einrasten(f.schlag(m.x), frei), f.wert(m.y));
                        let (a, e) = if von.0 <= bis.0 { (von, bis) } else { (bis, von) };
                        if e.0 > a.0 {
                            punkte.retain(|p| p.schlag < a.0 || p.schlag > e.0);
                            let i = punkte.partition_point(|p| p.schlag <= a.0);
                            punkte.insert(i, Punkt::neu(runden(a.0), runden(a.1)));
                            punkte.insert(i + 1, Punkt::neu(runden(e.0), runden(e.1)));
                            aw.geaendert = true;
                        }
                    }
                }
                Some(Ziehen::Zeichnen { von, letzter }) => {
                    // frei gezeichnet: wenige Punkte behalten
                    let (a, e) = (von.min(letzter), von.max(letzter));
                    let mut k = osynth_modell::Kurve { ziel: osynth_modell::AutomationsZiel::Lautstaerke, punkte: std::mem::take(punkte) };
                    if k.ausduennen(a, e, ZEICHNEN_AUSDUENNEN) > 0 {
                        aw.geaendert = true;
                    }
                    *punkte = k.punkte;
                }
                _ => {}
            }
        }
        if !resp.is_pointer_button_down_on() && !resp.dragged() {
            self.ziehen = None;
        }

        // ---- Klick, Doppelklick
        if resp.double_clicked()
            && let Some(m) = resp.interact_pointer_pos()
        {
            aw.gedrueckt = true;
            match Self::treffer(f, punkte, m) {
                Treffer::Punkt(i) => {
                    punkte.remove(i);
                    self.auswahl.clear();
                    aw.geaendert = true;
                }
                Treffer::Strecke(i, _) if f.modus == Modus::Kurve => {
                    punkte[i].form = Kurvenform::Linear;
                    aw.geaendert = true;
                }
                _ => {}
            }
        } else if resp.clicked()
            && let Some(m) = resp.interact_pointer_pos()
        {
            aw.gedrueckt = true;
            match (Self::treffer(f, punkte, m), f.modus) {
                (Treffer::Punkt(i), _) => {
                    if mods.shift {
                        match self.auswahl.iter().position(|x| *x == i) {
                            Some(k) => {
                                self.auswahl.remove(k);
                            }
                            None => self.auswahl.push(i),
                        }
                    } else {
                        self.auswahl = vec![i];
                    }
                    self.bereich = None;
                }
                (t, Modus::Zeiger | Modus::Stift) => {
                    let s = runden(f.einrasten(f.schlag(m.x), frei));
                    // auf der Linie: der Punkt liegt genau auf ihr, die Kurve bleibt, wie sie ist
                    let w = match t {
                        Treffer::Strecke(_, true) => osynth_modell::automation::wert_bei(punkte, s).unwrap_or_else(|| f.wert(m.y)),
                        _ => f.wert(m.y),
                    };
                    let w = if f.schalter { if w >= 0.5 { 1.0 } else { 0.0 } } else { w };
                    let i = punkte.partition_point(|p| p.schlag <= s);
                    punkte.insert(i, Punkt::neu(s, runden(w)));
                    self.auswahl = vec![i];
                    self.bereich = None;
                    aw.geaendert = true;
                }
                (_, Modus::Auswahl) => {
                    self.auswahl.clear();
                    self.bereich = None;
                }
                _ => {}
            }
        }

        // ---- Kontextmenü
        if resp.secondary_clicked()
            && let Some(m) = resp.interact_pointer_pos()
        {
            aw.gedrueckt = true;
            self.menue = Some(match Self::treffer(f, punkte, m) {
                Treffer::Punkt(i) => (Some(i), (i + 1 < punkte.len()).then_some(i)),
                Treffer::Strecke(i, _) => (None, Some(i)),
                Treffer::Leer => (None, None),
            });
        }
        let ziel = self.menue;
        egui::Popup::context_menu(&resp).frame(crate::malen::menue_rahmen()).show(|ui| {
            ui.set_width(230.0);
            let Some((punkt, strecke)) = ziel else { return };
            if let Some(i) = punkt.filter(|i| *i < punkte.len()) {
                crate::malen::menue_titel(ui, "Punkt");
                if crate::malen::menue_eintrag(ui, "Punkt löschen", "", true).clicked() {
                    punkte.remove(i);
                    self.auswahl.clear();
                    aw.geaendert = true;
                    self.menue = None;
                    ui.close();
                    return;
                }
            }
            if let Some(i) = strecke.filter(|i| i + 1 < punkte.len()) {
                crate::malen::menue_titel(ui, "Strecke bis zum nächsten Punkt");
                let jetzt = punkte[i].form;
                let formen: [(&str, Kurvenform, bool); 4] = [
                    ("Gerade", Kurvenform::Linear, jetzt == Kurvenform::Linear),
                    ("Sprung (Wert halten)", Kurvenform::Sprung, jetzt == Kurvenform::Sprung),
                    ("Bogen", Kurvenform::Bogen { biegung: BOGEN_STANDARD }, matches!(jetzt, Kurvenform::Bogen { .. })),
                    ("S-Bogen", Kurvenform::SBogen { biegung: BOGEN_STANDARD }, matches!(jetzt, Kurvenform::SBogen { .. })),
                ];
                for (name, form, an) in formen {
                    if crate::malen::menue_eintrag(ui, name, if an { crate::malen::HAKEN } else { "" }, true).clicked() {
                        if !an {
                            punkte[i].form = form;
                            aw.geaendert = true;
                        }
                        ui.close();
                    }
                }
                crate::malen::menue_trenner(ui);
            }
            if crate::malen::menue_eintrag(ui, "Alle Punkte auswählen", "", !punkte.is_empty()).clicked() {
                self.auswahl = (0..punkte.len()).collect();
                ui.close();
            }
            if crate::malen::menue_eintrag(ui, "Auswahl löschen", "Entf", !self.auswahl.is_empty()).clicked() {
                aw.geaendert |= self.entf(punkte);
                ui.close();
            }
        });

        // ---- Zeichnen
        let unter_maus = maus.filter(|m| f.rect.contains(*m) && resp.hovered()).map(|m| Self::treffer(f, punkte, m));
        self.zeichnen(ui, f, punkte, unter_maus, band, linie);

        // ---- Mauszeiger
        if resp.hovered() || resp.dragged() {
            let z = match (&self.ziehen, unter_maus, f.modus) {
                (Some(Ziehen::Punkte { .. }), _, _) => Some(CursorIcon::Grabbing),
                (Some(Ziehen::Biegen { .. }), _, _) => Some(CursorIcon::ResizeVertical),
                (_, Some(Treffer::Punkt(_)), _) => Some(CursorIcon::Grab),
                (_, Some(Treffer::Strecke(..)), Modus::Kurve) => Some(CursorIcon::ResizeVertical),
                (_, _, Modus::Stift | Modus::Auswahl) => Some(CursorIcon::Crosshair),
                _ => None,
            };
            if let Some(z) = z {
                ui.ctx().set_cursor_icon(z);
            }
        }
        aw
    }

    fn zeichnen(&self, ui: &Ui, f: &Flaeche, punkte: &[Punkt], unter_maus: Option<Treffer>, band: Option<Rect>, linie: Option<(Pos2, Pos2)>) {
        let p = ui.painter().with_clip_rect(f.rect.intersect(ui.clip_rect()));
        let ppp = p.pixels_per_point();
        let farbe = if f.gedimmt { f.farbe.gamma_multiply(0.45) } else { f.farbe };
        // gewählter Zeitbereich
        if f.aktiv
            && let Some((a, e)) = self.bereich
        {
            let r = Rect::from_min_max(pos2(f.x(a), f.rect.min.y), pos2(f.x(e), f.rect.max.y));
            p.rect_filled(r, 0.0, theme::deckend(theme::WEISS, 0.06));
        }
        if punkte.is_empty() {
            // ohne Punkte gilt der feste Wert: gestrichelte Linie
            if let Some(w) = f.ruhe {
                let y = f.y(w);
                let mut x = f.rect.min.x;
                while x < f.rect.max.x {
                    p.line_segment([pos2(x, y), pos2((x + 6.0).min(f.rect.max.x), y)], Stroke::new(1.2, farbe.gamma_multiply(0.55)));
                    x += 11.0;
                }
            }
        } else {
            let zug = kurvenzug(f, punkte);
            // Fläche unter der Kurve
            let mut mesh = Mesh::default();
            let fuell = farbe.gamma_multiply(0.16);
            let unten = f.rect.max.y;
            for w in zug.windows(2) {
                let n = mesh.vertices.len() as u32;
                for q in [w[0], w[1], pos2(w[1].x, unten), pos2(w[0].x, unten)] {
                    mesh.colored_vertex(q, fuell);
                }
                mesh.add_triangle(n, n + 1, n + 2);
                mesh.add_triangle(n, n + 2, n + 3);
            }
            p.add(Shape::mesh(mesh));
            p.add(Shape::line(zug, Stroke::new(1.6, farbe)));
        }
        if let Some((a, b)) = linie {
            p.line_segment([a, b], Stroke::new(1.6, theme::t_hi()));
        }
        // Punkte
        let sichtbar = f.rect.expand(PUNKT_R + 2.0);
        for (i, q) in punkte.iter().enumerate() {
            let l = f.lage(q);
            if !sichtbar.contains(l) {
                continue;
            }
            let gewaehlt = f.aktiv && self.auswahl.contains(&i);
            let hover = unter_maus == Some(Treffer::Punkt(i));
            let r = if gewaehlt || hover { PUNKT_R + 1.0 } else { PUNKT_R };
            let fuell = if gewaehlt { theme::amber() } else if f.gedimmt { theme::t_2() } else { theme::t_hi() };
            p.circle(l, r, fuell, Stroke::new(1.5, theme::app()));
        }
        if let Some(g) = band {
            p.rect_filled(g, 0.0, theme::deckend(theme::WEISS, 0.06));
            p.rect_stroke(g, 0.0, theme::strich(ppp, theme::deckend(theme::WEISS, 0.35)), StrokeKind::Inside);
        }
        // Marke mit dem Wert am gegriffenen oder überfahrenen Punkt
        let marke = match (&self.ziehen, unter_maus) {
            (Some(Ziehen::Punkte { griff, .. }), _) => Some(*griff),
            (None, Some(Treffer::Punkt(i))) => Some(i),
            _ => None,
        };
        if let Some(q) = marke.and_then(|i| punkte.get(i)) {
            let l = f.lage(q);
            let text = (f.wert_text)(q.wert);
            let font = theme::schrift_medium(theme::FS_KLEIN);
            let b = crate::malen::textbreite(&p, &text, font.clone()) + 2.0 * theme::abstand::S;
            // über dem Punkt, am oberen Rand darunter; nie über die Fläche hinaus
            let oben = l.y - theme::abstand::M - theme::H_XS >= f.rect.min.y;
            let y = if oben { l.y - theme::abstand::M - theme::H_XS } else { l.y + theme::abstand::M };
            let x = (l.x - b / 2.0).clamp(f.rect.min.x + theme::abstand::XXS, (f.rect.max.x - b - theme::abstand::XXS).max(f.rect.min.x + theme::abstand::XXS));
            let r = crate::malen::px_rect(Rect::from_min_size(pos2(x, y), vec2(b, theme::H_XS)), ppp);
            let pp = ui.painter();
            pp.rect_filled(r, theme::ecke_s(), theme::head());
            crate::malen::rahmen(pp, r, theme::RADIUS_S, theme::fenster_rand());
            pp.text(r.center(), Align2::CENTER_CENTER, text, font, theme::t_hi());
        }
    }
}

/// Die Kurve als Linienzug über die ganze Breite der Fläche.
fn kurvenzug(f: &Flaeche, punkte: &[Punkt]) -> Vec<Pos2> {
    let (links, rechts) = (f.rect.min.x, f.rect.max.x);
    let mut zug: Vec<Pos2> = Vec::with_capacity(punkte.len() * 2 + 2);
    let erster = f.lage(&punkte[0]);
    if erster.x > links {
        zug.push(pos2(links, erster.y));
    }
    for (i, a) in punkte.iter().enumerate() {
        let la = f.lage(a);
        zug.push(la);
        let Some(b) = punkte.get(i + 1) else { break };
        let lb = f.lage(b);
        // außerhalb des Sichtbaren: nur die Endpunkte
        if lb.x < links - 1.0 || la.x > rechts + 1.0 {
            continue;
        }
        match a.form {
            Kurvenform::Linear => {}
            Kurvenform::Sprung => zug.push(pos2(lb.x, la.y)),
            form => {
                let n = (((lb.x - la.x).abs() / 6.0).ceil() as usize).clamp(8, 64);
                for k in 1..n {
                    let t = k as f64 / n as f64;
                    let w = a.wert + (b.wert - a.wert) * form.anteil(t);
                    zug.push(pos2(la.x + (lb.x - la.x) * t as f32, f.y(w)));
                }
            }
        }
    }
    let letzter = *zug.last().unwrap();
    if letzter.x < rechts {
        zug.push(pos2(rechts, letzter.y));
    }
    zug
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wert_und_lage() {
        let r = Rect::from_min_size(pos2(100.0, 50.0), vec2(400.0, 54.0));
        assert_eq!(y_von(r, 0.0), 104.0 - RAND);
        assert_eq!(y_von(r, 1.0), 50.0 + RAND);
        for w in [0.0, 0.25, 0.5, 1.0] {
            assert!((wert_von(r, y_von(r, w)) - w).abs() < 1e-6);
        }
        assert_eq!(wert_von(r, 0.0), 1.0);
        assert_eq!(wert_von(r, 500.0), 0.0);
    }

    #[test]
    fn entf_loescht_die_auswahl() {
        let mut e = Editor::default();
        let mut p = vec![Punkt::neu(0.0, 0.1), Punkt::neu(1.0, 0.2), Punkt::neu(2.0, 0.3), Punkt::neu(3.0, 0.4)];
        assert!(!e.entf(&mut p));
        e.auswahl = vec![1, 3];
        assert!(e.entf(&mut p));
        assert_eq!(p.iter().map(|q| q.schlag).collect::<Vec<_>>(), vec![0.0, 2.0]);
        assert!(e.auswahl.is_empty());
        e.alle_waehlen(&p);
        assert_eq!(e.auswahl, vec![0, 1]);
    }
}
