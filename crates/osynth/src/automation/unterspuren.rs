//! Unterspuren der Automation im Arrangement (Stevens Entscheidung 36, Entwurf
//! `design/automation-steps/frage-automation.png`, obere Hälfte).
//!
//! Taste **A** bzw. der Knopf „A Automation“ in der Arrangement-Leiste blendet sie ein und aus.
//! Unter jeder Spur steht je Kurve eine Unterspur: links ihr Kopf mit der Parameterwahl
//! („Lautstärke ⌄“, „Serum 2 › Filter Cutoff ⌄“) und dem aktuellen Wert, rechts die Kurve.
//! Darunter die Zeile „+ Parameter“; sie steht auch unter der ausgewählten Spur, damit man
//! dort die erste Unterspur anlegt. Die Clips der Spur bleiben frei sichtbar und bedienbar.
//!
//! Die Kurven bedient `kurvenpunkte.rs` mit dem Werkzeug des Arrangements: Zeiger, Stift,
//! Automation-Auswahl, Automation-Kurve (die übrigen wirken hier wie der Zeiger).
//!
//! Leicht änderbare Stellen: [`PLUS_ZEILE`] (wo „+ Parameter“ erscheint), [`UNTERSPUR_H`],
//! Verhalten der Parameterwahl in [`Unterspuren::ziel_gewaehlt`].
use super::kurvenpunkte::{Editor, Flaeche, Modus};
use super::{kanal, kanal_mut, modellwert, tafel, ziel_name};
use crate::malen::{self, GrpArt, Segment};
use crate::raster::{RasterWahl, Stufe, Zeitachse};
use crate::tasten::Taste;
use crate::theme;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Ui, pos2, vec2};
use osynth_modell::{AutomationsZiel, Kanal, Kurve, Projekt, Skala};
use osynth_plugin_host::ParamInfo;
use std::collections::HashMap;
use std::sync::Arc;

/// Höhe einer Unterspur bei senkrechtem Zoom 1 (Entwurf: 54)
pub const UNTERSPUR_H: f32 = 54.0;
/// Höhe der Zeile „+ Parameter“
pub const PLUS_H: f32 = 24.0;
/// Einzug der Unterspur-Köpfe (Entwurf: 22 ab dem Farbbalken)
const EINZUG: f32 = 22.0;

/// Wo die Zeile „+ Parameter“ steht, wenn die Automation eingeblendet ist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlusZeile {
    /// unter jeder Spur
    Immer,
    /// unter Spuren, die schon eine Unterspur haben (wie im Entwurf gezeichnet), und unter der
    /// ausgewählten Spur (dort legt man die erste an)
    MitUnterspurOderGewaehlt,
}

pub const PLUS_ZEILE: PlusZeile = PlusZeile::MitUnterspurOderGewaehlt;
/// Beschriftung des Knopfs in der Arrangement-Leiste (Entwurf: „A  Automation“)
pub const KNOPF_NAME: &str = "A  Automation";

fn kopf_flaeche() -> Color32 { theme::auto_kopf() }
fn spur_flaeche() -> Color32 { theme::auto_flaeche() }

/// Lage einer Unterspur im letzten Bild (für Tests und Bilder).
#[derive(Clone, Debug, PartialEq)]
pub struct Lage {
    /// Index der Spur
    pub spur: usize,
    /// Ziel der Kurve; `None` = Zeile „+ Parameter“
    pub ziel: Option<AutomationsZiel>,
    pub kopf: Rect,
    pub flaeche: Rect,
}

/// Was das Arrangement vorgibt.
pub struct Umfeld<'a> {
    /// Fläche der Spuren und der Spurköpfe (ohne Kopfzeile „8 Spuren +“)
    pub spuren_r: Rect,
    pub koepfe_r: Rect,
    /// je Spur: Bildschirm-y, an dem ihre Unterspuren beginnen (Unterkante der Clips)
    pub unten: &'a [f32],
    /// OSY-64: eingeblendete Bus- und Master-Spuren im Arrangement: `(kanal_id, farbe_index, y_unten)`
    pub extra: &'a [(String, Option<u8>, f32)],
    pub achse: &'a Zeitachse,
    pub raster: RasterWahl,
    pub modus: Modus,
    pub v_zoom: f32,
    /// Abspielposition in Schlägen (für den Wert im Kopf)
    pub position: f64,
    /// ID des ausgewählten Kanals (Spur-ID, Bus-ID oder `"master"`)
    pub gewaehlt: Option<&'a str>,
}

pub struct Unterspuren {
    /// eingeblendet (Taste A)
    pub sichtbar: bool,
    /// wo „+ Parameter“ steht (Vorgabe [`PLUS_ZEILE`])
    pub plus_zeile: PlusZeile,
    editor: Editor,
    /// Unterspur, die zuletzt angefasst wurde: (Kanal-ID, Ziel)
    aktiv: Option<(String, AutomationsZiel)>,
    /// der letzte Mausdruck lag in einer Unterspur: Entf und Strg+A gehen an ihre Punkte
    pub fokus: bool,
    lagen: Vec<Lage>,
}

impl Default for Unterspuren {
    fn default() -> Self {
        Unterspuren { sichtbar: false, plus_zeile: PLUS_ZEILE, editor: Editor::default(), aktiv: None, fokus: false, lagen: Vec::new() }
    }
}

enum Wahl {
    Ziel(AutomationsZiel, Option<String>),
    Entfernen,
    Leeren,
}

pub fn unterspur_h(v_zoom: f32) -> f32 {
    (UNTERSPUR_H * v_zoom).max(40.0).round()
}

impl Unterspuren {
    pub fn umschalten(&mut self) {
        self.sichtbar = !self.sichtbar;
        if !self.sichtbar {
            self.fokus = false;
            self.editor.leeren();
        }
    }

    /// Höhe aller Unterspuren unter einem Kanal (0, wenn ausgeblendet). `gewaehlt`: die Spur
    /// ist die ausgewählte.
    pub fn hoehe(&self, k: &Kanal, v_zoom: f32, gewaehlt: bool) -> f32 {
        if !self.sichtbar {
            return 0.0;
        }
        let n = k.automation.kurven.len();
        if n == 0 && self.plus_zeile == PlusZeile::MitUnterspurOderGewaehlt && !gewaehlt {
            return 0.0;
        }
        n as f32 * unterspur_h(v_zoom) + PLUS_H
    }

    /// Lagen des letzten Bildes.
    pub fn lagen(&self) -> &[Lage] {
        &self.lagen
    }

    /// Gewählte Punkte der zuletzt angefassten Unterspur (Kanal-ID, Ziel, Indizes).
    pub fn auswahl(&self) -> Option<(&str, &AutomationsZiel, &[usize])> {
        self.aktiv.as_ref().map(|(k, z)| (k.as_str(), z, self.editor.auswahl.as_slice()))
    }

    /// Knopf „A Automation“ in der Arrangement-Leiste (an = Bernstein). Liefert sein Rechteck.
    pub fn knopf(&mut self, ui: &mut Ui, links: Pos2) -> Rect {
        let mut seg = Segment::text(KNOPF_NAME).an(self.sichtbar).tipp(format!("Unterspuren der Automation ein- und ausblenden ({})", crate::tasten::text(Taste::Automation)));
        seg.an_flaeche = Some((theme::amber(), theme::amber_text()));
        let (rs, rect) = malen::grp(ui, Id::unique("arr-automation"), links, GrpArt::Klein, &[seg]);
        if rs[0].clicked() {
            self.umschalten();
        }
        rect
    }

    /// Tasten, wenn eine Unterspur den Fokus hat. Liefert, ob die Taste verbraucht ist.
    pub fn taste(&mut self, t: Taste, p: &mut Projekt) -> bool {
        if !self.sichtbar || !self.fokus {
            return false;
        }
        let Some((kid, ziel)) = self.aktiv.clone() else { return false };
        let Some(kurve) = kanal_mut(p, &kid).and_then(|k| k.automation.kurve_mut(&ziel)) else { return false };
        match t {
            Taste::Loeschen => {
                self.editor.entf(&mut kurve.punkte);
                true
            }
            Taste::AllesAuswaehlen => {
                self.editor.alle_waehlen(&kurve.punkte);
                true
            }
            _ => false,
        }
    }

    pub fn zeichnen(&mut self, ui: &mut Ui, u: &Umfeld, p: &mut Projekt) {
        self.lagen.clear();
        if !self.sichtbar {
            return;
        }
        let gedrueckt_irgendwo = ui.input(|i| i.pointer.any_pressed());
        let mut gedrueckt_hier = false;
        let ctx = ui.ctx().clone();
        let listen = tafel(&ctx).lock().unwrap_or_else(|e| e.into_inner()).param_listen.clone();
        let h = unterspur_h(u.v_zoom);
        let sicht = u.spuren_r.union(u.koepfe_r);
        let pa_k = ui.painter().with_clip_rect(u.koepfe_r);
        let pa_s = ui.painter().with_clip_rect(u.spuren_r);
        // Raster und Einrasten wie im Arrangement, auch nach Taktartwechseln (OSY-23)
        let zk = p.zeitkarte();
        let linien = crate::raster::rasterlinien(u.achse, u.spuren_r.width(), &zk, u.raster.wert);
        let mut aenderung: Option<(String, usize, Wahl)> = None;
        let mut neu: Option<(String, AutomationsZiel, Option<String>)> = None;
        // Alle sichtbaren Zeilen mit Automation: erst Spuren (0..ns), dann eingeblendete Busse & Master (OSY-64)
        let uebersicht = crate::spuren::SpurUebersicht::bauen(p);
        let mut eintraege: Vec<(usize, String, Color32, f32)> = Vec::with_capacity(p.spuren.len() + u.extra.len());
        for si in 0..p.spuren.len() {
            let Some(&y0) = u.unten.get(si) else { break };
            if !uebersicht.sichtbar_arr[si] || p.spuren[si].ist_ordner_stapel() {
                continue;
            }
            eintraege.push((si, p.spuren[si].id.clone(), theme::spurfarbe(p.spuren[si].farbe), y0));
        }
        for (ei, (kid, farbe_opt, y0)) in u.extra.iter().enumerate() {
            let farbe = farbe_opt.map(theme::spurfarbe).unwrap_or(theme::t_3());
            eintraege.push((p.spuren.len() + ei, kid.clone(), farbe, *y0));
        }
        for (zeile_idx, kid, farbe, y0) in eintraege {
            let Some((n, gesamt)) = kanal(p, &kid).map(|k| (k.automation.kurven.len(), self.hoehe(k, u.v_zoom, u.gewaehlt == Some(kid.as_str())))) else {
                continue;
            };
            if gesamt <= 0.0 || y0 > sicht.max.y || y0 + gesamt < sicht.min.y {
                continue;
            }
            for ki in 0..n {
                let y = y0 + ki as f32 * h;
                let kopf = Rect::from_min_max(pos2(u.koepfe_r.min.x, y), pos2(u.koepfe_r.max.x, y + h));
                let flaeche = Rect::from_min_max(pos2(u.spuren_r.min.x, y), pos2(u.spuren_r.max.x, y + h));
                let Some(ziel) = kanal(p, &kid).and_then(|k| k.automation.kurven.get(ki)).map(|c| c.ziel.clone()) else {
                    continue;
                };
                self.lagen.push(Lage { spur: zeile_idx, ziel: Some(ziel.clone()), kopf, flaeche });
                if y > sicht.max.y || y + h < sicht.min.y {
                    continue;
                }
                // ---- Kopf
                let k = kanal(p, &kid).expect("geprüft");
                let liest = k.automation.modus.liest();
                let wert = k.automation.kurven[ki].wert_bei(u.position).filter(|_| liest).or_else(|| modellwert(k, &ziel));
                let name = ziel_name(p, k, &ziel, &listen);
                kopf_grund(&pa_k, kopf, farbe);
                let eigen_b = super::eigen_bereich_gezeigt(ui.ctx(), k, &ziel);
                let wt = wert.map(|w| super::wert_text_mit(&ziel, w, eigen_b)).unwrap_or_else(|| "—".into());
                let wb = malen::textbreite(&pa_k, &wt, theme::schrift(theme::FS_NEBEN));
                pa_k.text(pos2(kopf.max.x - theme::abstand::L, kopf.center().y), Align2::RIGHT_CENTER, &wt, theme::schrift(theme::FS_NEBEN), theme::t_2());
                let feld_l = kopf.min.x + theme::abstand::XS + EINZUG - theme::abstand::XS;
                let max_b = (kopf.max.x - theme::abstand::L - wb - theme::abstand::M - feld_l).max(60.0);
                let feld = wahlfeld(ui, u.koepfe_r, pos2(feld_l, kopf.center().y), max_b, Id::unique(("unterspur-ziel", kid.as_str(), ki)), &name, &format!("Unterspur: {name}"));
                if let Some(w) = ziel_menue(&feld, p, &kid, Some(&ziel), &listen) {
                    aenderung = Some((kid.clone(), ki, w));
                }
                // ---- Fläche
                pa_s.rect_filled(flaeche, 0.0, spur_flaeche());
                for l in &linien {
                    // nur Taktlinien (Entwurf): die Kurve soll lesbar bleiben
                    if l.stufe == Stufe::Takt {
                        malen::vstrich(&pa_s, flaeche.min.x + u.achse.x(l.schlag), flaeche.min.y, flaeche.max.y - 1.0, theme::raster_takt().gamma_multiply(l.deckung * 0.6));
                    }
                }
                malen::hstrich(&pa_s, flaeche.min.x, flaeche.max.x, flaeche.max.y - 1.0, theme::line());
                let ruhe = kanal(p, &kid).and_then(|k| modellwert(k, &ziel));
                let schluessel = (kid.clone(), ziel.clone());
                let ist_aktiv = self.aktiv.as_ref() == Some(&schluessel);
                let text = |w: f64| super::wert_text_mit(&ziel, w, eigen_b);
                let f = Flaeche {
                    rect: Rect::from_min_max(flaeche.min, pos2(flaeche.max.x, flaeche.max.y - 1.0)),
                    achse: u.achse,
                    raster: u.raster,
                    takte: &zk,
                    modus: u.modus,
                    farbe: malen::schattieren(farbe, 0.35),
                    ruhe,
                    gedimmt: !liest,
                    schalter: ziel.skala() == Skala::Schalter,
                    aktiv: ist_aktiv,
                    wert_text: &text,
                };
                // die Fläche darf nicht über die Spuren hinaus greifen (Lineal, Bildlaufleiste)
                let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(u.spuren_r).id_salt(("unterspur", kid.as_str(), ki)));
                kind.set_clip_rect(u.spuren_r.intersect(ui.clip_rect()));
                let Some(kurve) = kanal_mut(p, &kid).and_then(|k| k.automation.kurven.get_mut(ki)) else {
                    continue;
                };
                let punkte = &mut kurve.punkte;
                let id = Id::unique(("unterspur-kurve", kid.as_str(), ki));
                let antwort = if ist_aktiv {
                    self.editor.zeigen(&mut kind, id, &f, punkte)
                } else {
                    let mut e = Editor::default();
                    let a = e.zeigen(&mut kind, id, &f, punkte);
                    if a.gedrueckt {
                        self.editor = e;
                        self.aktiv = Some(schluessel);
                    }
                    a
                };
                gedrueckt_hier |= antwort.gedrueckt;
            }
            // ---- „+ Parameter“
            let y = y0 + n as f32 * h;
            let kopf = Rect::from_min_max(pos2(u.koepfe_r.min.x, y), pos2(u.koepfe_r.max.x, y + PLUS_H));
            let flaeche = Rect::from_min_max(pos2(u.spuren_r.min.x, y), pos2(u.spuren_r.max.x, y + PLUS_H));
            self.lagen.push(Lage { spur: zeile_idx, ziel: None, kopf, flaeche });
            if y <= sicht.max.y && y + PLUS_H >= sicht.min.y {
                kopf_grund(&pa_k, kopf, farbe);
                let klick = kopf.intersect(u.koepfe_r);
                let resp = ui.interact(klick, Id::unique(("unterspur-plus", kid.as_str())), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "+ Parameter"));
                let z = theme::Zustand::von(&resp);
                if let Some(bg) = theme::knopf_farben(theme::Knopf::Still, z).0 {
                    pa_k.rect_filled(Rect::from_min_max(pos2(kopf.min.x + theme::abstand::XS, kopf.min.y), pos2(kopf.max.x, kopf.max.y - 1.0)), 0.0, bg);
                }
                let tf = if z.hover || z.gedrueckt { theme::t_hi() } else { theme::t_3() };
                pa_k.text(pos2(kopf.min.x + theme::abstand::XS + EINZUG, kopf.center().y), Align2::LEFT_CENTER, "+ Parameter", theme::schrift(theme::FS_NEBEN), tf);
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if let Some(Wahl::Ziel(z, name)) = ziel_menue(&resp, p, &kid, None, &listen) {
                    neu = Some((kid.clone(), z, name));
                }
                pa_s.rect_filled(flaeche, 0.0, spur_flaeche());
                malen::hstrich(&pa_s, flaeche.min.x, flaeche.max.x, flaeche.max.y - 1.0, theme::line());
                // Klicks hier gehen nicht an die Spurfläche darunter
                ui.interact(flaeche.intersect(u.spuren_r), Id::unique(("unterspur-plus-flaeche", kid.as_str())), Sense::click());
            }
        }
        if let Some((kid, ki, w)) = aenderung {
            self.ziel_gewaehlt(p, &kid, ki, w);
        }
        if let Some((kid, z, name)) = neu
            && let Some(k) = kanal_mut(p, &kid)
        {
            parameter_merken(k, &z, name);
            let a = &mut k.automation;
            if a.kurve(&z).is_none() {
                a.kurven.push(Kurve::neu(z.clone()));
            }
            self.aktiv = Some((kid, z));
            self.editor.leeren();
        }
        if gedrueckt_hier {
            self.fokus = true;
        } else if gedrueckt_irgendwo {
            self.fokus = false;
        }
    }

    /// Parameterwahl im Kopf einer Unterspur. Die Unterspur behält ihre Punkte und steuert
    /// danach den gewählten Parameter (Frage an Steven im Bericht).
    fn ziel_gewaehlt(&mut self, p: &mut Projekt, kid: &str, ki: usize, w: Wahl) {
        let Some(k) = kanal_mut(p, kid) else { return };
        match w {
            Wahl::Ziel(z, name) => {
                if k.automation.kurve(&z).is_some() {
                    return;
                }
                parameter_merken(k, &z, name);
                k.automation.kurven[ki].ziel = z.clone();
                self.aktiv = Some((kid.to_string(), z));
            }
            Wahl::Entfernen => {
                k.automation.kurven.remove(ki);
                self.aktiv = None;
                self.editor.leeren();
            }
            Wahl::Leeren => {
                k.automation.kurven[ki].punkte.clear();
                self.editor.leeren();
            }
        }
    }
}

/// Name des Parameters im Modell ablegen (für Unterspur und Versionsvergleich), falls er fehlt.
fn parameter_merken(k: &mut Kanal, ziel: &AutomationsZiel, name: Option<String>) {
    let (AutomationsZiel::Parameter { plugin, param }, Some(name)) = (ziel, name) else { return };
    if let Some(g) = k.geraete.iter_mut().find(|g| &g.id == plugin) {
        match g.parameter.iter_mut().find(|q| q.id == *param) {
            Some(q) if q.name.is_empty() => q.name = name,
            Some(_) => {}
            None => g.parameter.push(osynth_modell::Parameter { id: *param, name, wert: 0.0 }),
        }
    }
}

fn kopf_grund(p: &egui::Painter, r: Rect, farbe: Color32) {
    p.rect_filled(r, 0.0, kopf_flaeche());
    p.rect_filled(Rect::from_min_max(r.min, pos2(r.min.x + 4.0, r.max.y)), 0.0, farbe.gamma_multiply(0.5));
    malen::hstrich(p, r.min.x, r.max.x, r.max.y - 1.0, theme::line());
}

/// Auswahlfeld im Kopf einer Unterspur: „Lautstärke ⌄“, links bei `links`, höchstens `max_b` breit.
fn wahlfeld(ui: &mut Ui, clip: Rect, links: Pos2, max_b: f32, id: Id, text: &str, name: &str) -> egui::Response {
    let font = theme::schrift(theme::FS_NEBEN);
    let tb = crate::widgets::textbreite(ui, text, font.clone());
    let b = (tb + theme::abstand::M + theme::abstand::S + theme::abstand::S + theme::abstand::M).min(max_b);
    let rect = Rect::from_min_size(pos2(links.x, (links.y - theme::H_S / 2.0).round()), vec2(b, theme::H_S));
    let resp = ui.interact(rect.intersect(clip), id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let z = theme::Zustand::von(&resp).an(offen);
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
    let p = ui.painter().with_clip_rect(clip);
    p.rect_filled(rect, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
    crate::widgets::text_gekuerzt(&p, Rect::from_min_max(pos2(rect.min.x + theme::abstand::M, rect.min.y), pos2(rect.max.x - theme::abstand::M - theme::abstand::S - theme::abstand::XS, rect.max.y)), Align2::LEFT_CENTER, text, font, fg);
    super::chevron(&p, pos2(rect.max.x - theme::abstand::M - 3.0, rect.center().y + 0.5), if z.hover || offen { theme::t() } else { theme::t_2() });
    resp
}

/// Menü der Parameterwahl: Lautstärke, Pan, Stumm, Sends, Parameter der Plugins (mit Suche).
/// `aktuell` = Ziel der Unterspur, an der das Menü hängt (`None`: „+ Parameter“).
fn ziel_menue(anker: &egui::Response, p: &Projekt, kid: &str, aktuell: Option<&AutomationsZiel>, listen: &HashMap<String, Arc<Vec<ParamInfo>>>) -> Option<Wahl> {
    let mut wahl = None;
    let sid = anker.id.with("suche");
    let offen = egui::Popup::menu(anker).frame(malen::menue_rahmen()).gap(4.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(260.0);
        let Some(k) = kanal(p, kid) else { return };
        let hat = |z: &AutomationsZiel| k.automation.kurve(z).is_some();
        let mut zeile = |ui: &mut Ui, text: &str, z: AutomationsZiel, name: Option<String>| {
            let ist = aktuell == Some(&z);
            // ein Parameter, der schon eine Unterspur hat, steht grau da
            let frei = ist || !hat(&z);
            let rechts = if ist { malen::HAKEN } else if !frei { "hat Unterspur" } else { "" };
            if malen::menue_eintrag(ui, text, rechts, frei).clicked() && !ist {
                wahl = Some(Wahl::Ziel(z, name));
            }
        };
        malen::menue_titel(ui, "Kanal");
        zeile(ui, "Lautstärke", AutomationsZiel::Lautstaerke, None);
        zeile(ui, "Pan", AutomationsZiel::Pan, None);
        zeile(ui, "Stumm", AutomationsZiel::Stumm, None);
        if !k.sends.is_empty() {
            malen::menue_titel(ui, "Sends");
            for s in &k.sends {
                let z = AutomationsZiel::Send { send: s.id.clone() };
                zeile(ui, &ziel_name(p, k, &z, listen), z, None);
            }
        }
        if !k.geraete.is_empty() {
            let mut such: String = ui.data(|d| d.get_temp(sid)).unwrap_or_default();
            malen::menue_titel(ui, "Plugin-Parameter");
            let (sr, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_M), Sense::hover());
            malen::eingabefeld(ui, sr, sid.with("feld"), &mut such, "Parameter suchen", theme::schrift(theme::FS_TEXT), true);
            ui.add_space(theme::abstand::XS);
            let s = such.to_lowercase();
            // feste Höhe: die Liste eines Synthesizers ist lang, das Menü soll nicht springen
            egui::ScrollArea::vertical().max_height(220.0).min_scrolled_height(220.0).auto_shrink([false, true]).show(ui, |ui| {
                for g in &k.geraete {
                    // Liste vom Plugin (alle Parameter), bis sie da ist der Stand im Modell
                    let liste: Vec<(u32, String)> = match listen.get(&g.id) {
                        Some(l) => {
                            let auto = l.iter().any(|q| q.automatisierbar);
                            l.iter().filter(|q| !auto || q.automatisierbar).map(|q| (q.id, q.name.clone())).collect()
                        }
                        None => {
                            let t = tafel(ui.ctx());
                            let mut t = t.lock().unwrap_or_else(|e| e.into_inner());
                            if !t.param_wunsch.contains(&g.id) {
                                t.param_wunsch.push(g.id.clone());
                            }
                            let mut v: Vec<(u32, String)> = g.parameter.iter().filter(|q| !q.name.is_empty()).map(|q| (q.id, q.name.clone())).collect();
                            for m in &g.makros {
                                if !v.iter().any(|x| x.0 == m.param_id) {
                                    v.push((m.param_id, m.name.clone()));
                                }
                            }
                            v
                        }
                    };
                    let treffer: Vec<&(u32, String)> = liste.iter().filter(|(_, n)| s.is_empty() || n.to_lowercase().contains(&s)).take(300).collect();
                    if treffer.is_empty() && !s.is_empty() {
                        continue;
                    }
                    ui.horizontal(|ui| {
                        ui.add_space(theme::abstand::M);
                        ui.label(egui::RichText::new(&g.name).font(theme::schrift_semibold(theme::FS_NEBEN)).color(theme::t_2()));
                    });
                    if liste.is_empty() {
                        ui.horizontal(|ui| {
                            ui.add_space(theme::abstand::M);
                            ui.label(egui::RichText::new("Parameter werden geladen …").font(theme::schrift(theme::FS_NEBEN)).color(theme::t_3()));
                        });
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
                    }
                    for (id, name) in treffer {
                        zeile(ui, name, AutomationsZiel::Parameter { plugin: g.id.clone(), param: *id }, Some(name.clone()));
                    }
                }
            });
            ui.data_mut(|d| d.insert_temp(sid, such));
        }
        if let Some(z) = aktuell {
            malen::menue_trenner(ui);
            let leer = k.automation.kurve(z).is_none_or(|c| c.punkte.is_empty());
            if malen::menue_eintrag(ui, "Alle Punkte löschen", "", !leer).clicked() {
                wahl = Some(Wahl::Leeren);
            }
            if malen::menue_eintrag(ui, "Unterspur entfernen", "", true).clicked() {
                wahl = Some(Wahl::Entfernen);
            }
        }
        if wahl.is_some() {
            ui.close();
        }
    });
    if offen.is_none() {
        anker.ctx.data_mut(|d| d.remove::<String>(sid));
    }
    wahl
}
