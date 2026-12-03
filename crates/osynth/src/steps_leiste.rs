//! Liste „Steps“ in der Leiste links (OSY-26, Stevens Entscheidung 35): die Muster des
//! Projekts mit Name und Spur zum Hineinziehen auf eine Spur, dazu „+ Leeres Muster“.
//!
//! Entwurf: `design/automation-steps/steps.html`, Spalte `.side`. Aufbau und Maße wie die
//! Listen „Samples“ und „Plugins“ (`leiste.rs`).
//!
//! * Ziehen auf eine MIDI-Spur legt einen Clip an, unter die Spuren eine neue Spur mit
//!   Drum-Kit. Dasselbe Muster mehrfach = dasselbe Muster.
//! * Klick wählt, Doppelklick öffnet den ersten Clip des Musters im Step-Sequencer.
//! * Rechtsklick: umbenennen, duplizieren, löschen. Löschen geht nur, solange kein Clip das
//!   Muster benutzt (Stevens Antwort st-o-03); sonst ist der Eintrag gesperrt und nennt den Grund.
use crate::aktion::{Aktion, Ziehgut};
use crate::leiste::ZEILE_H;
use crate::malen;
use crate::steps::StepsAktion;
use crate::theme;
use eframe::egui::{self, Align2, CornerRadius, CursorIcon, Id, Rect, Sense, pos2, vec2};
use osynth_modell::{ClipInhalt, Muster, Projekt};

/// Breite des Rechtsklick-Menüs eines Musters: Platz für „Löschen“ mit dem Grund der Sperre
const MENUE_B: f32 = 256.0;

#[derive(Default)]
pub struct StepsListe {
    /// gewähltes Muster (ID)
    pub gewaehlt: Option<String>,
    /// Muster wird umbenannt: ID, Text, Fokus anfordern
    umbenennen: Option<(String, String, bool)>,
    /// Zeilen des letzten Bilds (für Tests und Bilder): ID bzw. `None` für „+ Leeres Muster“
    zeilen: Vec<(Option<String>, Rect)>,
}

/// Was neben dem Namen steht: die Spur, auf der das Muster liegt („Drums“, „Drums +1“), und
/// ihre Farbe. Ohne Clip: „nicht benutzt“.
pub fn spur_text(p: &Projekt, m: &Muster) -> (String, Option<u8>) {
    let spuren = p.muster_spuren(&m.id);
    match spuren.as_slice() {
        [] => ("nicht benutzt".into(), None),
        [s] => (s.name.clone(), Some(s.farbe)),
        [s, rest @ ..] => (format!("{} +{}", s.name, rest.len()), Some(s.farbe)),
    }
}

impl StepsListe {
    /// Lage einer Zeile im letzten Bild: `Some(id)` = Muster, `None` = „+ Leeres Muster“.
    pub fn zeile_lage(&self, id: Option<&str>) -> Option<Rect> {
        self.zeilen.iter().find(|(z, _)| z.as_deref() == id).map(|(_, r)| *r)
    }

    /// Umbenennen eines Musters beginnen (auch nach „+ Leeres Muster“).
    pub fn umbenennen_starten(&mut self, id: &str, name: &str) {
        self.umbenennen = Some((id.to_string(), name.to_string(), true));
    }

    pub fn zeichnen(&mut self, ui: &mut egui::Ui, rect: Rect, p: &Projekt, aktionen: &mut Vec<Aktion>) {
        let ctx = ui.ctx().clone();
        let pa = ui.painter().with_clip_rect(rect);
        pa.rect_filled(rect, CornerRadius::same(theme::PANEL_RADIUS as u8), theme::panel());
        let kopf = Rect::from_min_size(rect.min, vec2(rect.width(), theme::WERKZEUG_H));
        pa.rect_filled(kopf, CornerRadius { nw: theme::RADIUS_L as u8, ne: theme::RADIUS_L as u8, sw: 0, se: 0 }, theme::head());
        malen::hstrich(&pa, kopf.min.x, kopf.max.x, kopf.max.y - 1.0, theme::line());
        pa.text(pos2(rect.min.x + theme::abstand::L, kopf.center().y), Align2::LEFT_CENTER, "Steps", theme::schrift_semibold(theme::FS_BASIS), theme::t_hi());
        let inhalt = Rect::from_min_max(pos2(rect.min.x + 1.0, kopf.max.y), pos2(rect.max.x - 1.0, rect.max.y - theme::abstand::S));
        self.zeilen.clear();
        if self.gewaehlt.as_deref().is_some_and(|id| p.muster(id).is_none()) {
            self.gewaehlt = None;
        }
        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(inhalt).layout(egui::Layout::top_down(egui::Align::Min)));
        kind.set_clip_rect(inhalt);
        egui::ScrollArea::vertical().id_salt("leiste-steps").auto_shrink([false, false]).show(&mut kind, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            abschnitt(ui, "Muster im Projekt");
            if p.muster.is_empty() {
                hinweis(ui, "Noch keine Muster. „+ Leeres Muster“ legt eins an, ein Rechtsklick in eine MIDI-Spur auch.");
            }
            for m in &p.muster {
                self.muster_zeile(ui, p, m, inhalt, aktionen);
            }
            ui.add_space(theme::abstand::S);
            abschnitt(ui, "Neu");
            // „+ Leeres Muster“: Klick legt eins an, Ziehen auf eine Spur legt gleich den Clip dazu
            let breite = ui.available_width();
            let (r, resp) = ui.allocate_exact_size(vec2(breite, ZEILE_H), Sense::click_and_drag());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "+ Leeres Muster"));
            let resp = resp.on_hover_cursor(CursorIcon::Grab).on_hover_text("Klick: leeres Muster anlegen · auf eine Spur ziehen: Muster mit Clip");
            if r.intersect(inhalt).is_positive() {
                self.zeilen.push((None, r.intersect(inhalt)));
            }
            let z = theme::Zustand::von(&resp);
            let (bg, fg) = theme::knopf_farben(theme::Knopf::Still, z);
            if let Some(bg) = bg {
                ui.painter().rect_filled(r.shrink2(vec2(theme::abstand::XS, 1.0)), theme::ecke_m(), if z.gedrueckt { bg } else { theme::ctl_hover() });
            }
            ui.painter().text(pos2(r.min.x + theme::abstand::L, r.center().y), Align2::LEFT_CENTER, "+ Leeres Muster", theme::schrift(theme::FS_TEXT), fg);
            resp.dnd_set_drag_payload(Ziehgut::Muster(None));
            if resp.clicked() {
                aktionen.push(Aktion::Steps(StepsAktion::MusterNeu));
            }
            hinweis(ui, "Muster auf eine Spur ziehen legt einen Clip an.");
            ui.add_space(theme::abstand::M);
        });
        // Ziehen: Name am Zeiger
        if let Some(g) = egui::DragAndDrop::payload::<Ziehgut>(&ctx)
            && let Ziehgut::Muster(id) = &*g
            && let Some(maus) = ctx.pointer_hover_pos()
        {
            let name = id.as_deref().and_then(|id| p.muster(id)).map(|m| m.name.clone()).unwrap_or_else(|| "Leeres Muster".into());
            let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("leiste-steps-ziehen")));
            let b = malen::textbreite(&lp, &name, theme::schrift(theme::FS_TEXT)) + 2.0 * theme::abstand::M;
            let r = Rect::from_min_size(maus + vec2(theme::abstand::L, theme::abstand::M), vec2(b, theme::H_M));
            lp.rect_filled(r, theme::ecke_m(), theme::head());
            malen::rahmen(&lp, r, theme::RADIUS_M, theme::fenster_rand());
            lp.text(pos2(r.min.x + theme::abstand::M, r.center().y), Align2::LEFT_CENTER, name, theme::schrift(theme::FS_TEXT), theme::t_hi());
        }
        malen::panel_rand(&pa, rect);
    }

    fn muster_zeile(&mut self, ui: &mut egui::Ui, p: &Projekt, m: &Muster, sichtbar: Rect, aktionen: &mut Vec<Aktion>) {
        let breite = ui.available_width();
        let (r, resp) = ui.allocate_exact_size(vec2(breite, ZEILE_H), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &m.name));
        let resp = resp.on_hover_cursor(CursorIcon::Grab);
        if r.intersect(sichtbar).is_positive() {
            self.zeilen.push((Some(m.id.clone()), r.intersect(sichtbar)));
        }
        let gewaehlt = self.gewaehlt.as_deref() == Some(m.id.as_str());
        let pa = ui.painter().clone();
        let z = theme::Zustand::von(&resp).an(gewaehlt);
        let (bg_opt, fg) = theme::knopf_farben(theme::Knopf::Still, z);
        if let Some(bg) = bg_opt {
            pa.rect_filled(r.shrink2(vec2(theme::abstand::XS, 1.0)), theme::ecke_m(), if gewaehlt || z.gedrueckt { bg } else { theme::ctl_hover() });
        }
        let (neben, farbe) = spur_text(p, m);
        let farbe = farbe.map(theme::spurfarbe).map(|c| malen::schattieren(c, -0.1)).unwrap_or(theme::step_regler());
        pa.rect_filled(Rect::from_min_size(pos2(r.min.x + theme::abstand::L, r.center().y - theme::abstand::S), vec2(22.0, theme::ICON_S)), theme::ecke_s(), farbe);
        let nb = malen::textbreite(&pa, &neben, theme::schrift(theme::FS_NEBEN)).min(110.0);
        let name_r = Rect::from_min_max(pos2(r.min.x + 42.0, r.min.y), pos2(r.max.x - nb - 20.0, r.max.y));
        if self.umbenennen.as_ref().is_some_and(|(id, _, _)| id == &m.id) {
            self.umbenennen_feld(ui, name_r.expand2(vec2(theme::abstand::S, -3.0)), aktionen);
        } else {
            let name_f = if gewaehlt {
                fg
            } else if z.hover {
                theme::t_hi()
            } else {
                theme::t()
            };
            let neben_f = if gewaehlt { fg.gamma_multiply(0.75) } else { theme::t_3() };
            crate::widgets::text_gekuerzt(&pa, name_r, Align2::LEFT_CENTER, &m.name, theme::schrift(theme::FS_TEXT), name_f);
            crate::widgets::text_gekuerzt(&pa, Rect::from_min_max(pos2(r.max.x - nb - theme::abstand::L, r.min.y), pos2(r.max.x - theme::abstand::L, r.max.y)), Align2::RIGHT_CENTER, &neben, theme::schrift(theme::FS_NEBEN), neben_f);
        }
        resp.dnd_set_drag_payload(Ziehgut::Muster(Some(m.id.clone())));
        if resp.double_clicked() {
            // ersten Clip des Musters im Step-Sequencer öffnen
            let clip = p.spuren.iter().flat_map(|s| s.clips.iter()).find(|c| matches!(&c.inhalt, ClipInhalt::Muster(mc) if mc.muster == m.id));
            match clip {
                Some(c) => aktionen.push(Aktion::EditorOeffnen(c.id.clone())),
                None => aktionen.push(Aktion::Meldung(format!("„{}“ liegt noch auf keiner Spur. Auf eine Spur ziehen legt einen Clip an.", m.name))),
            }
        }
        if resp.clicked() {
            self.gewaehlt = Some(m.id.clone());
        }
        let sperre = crate::steps::loesch_sperre(p, &m.id);
        resp.context_menu(|ui| {
            ui.set_min_width(MENUE_B);
            ui.set_max_width(MENUE_B);
            malen::menue_titel(ui, "Muster");
            if malen::menue_eintrag(ui, "Umbenennen", "", true).clicked() {
                self.umbenennen = Some((m.id.clone(), m.name.clone(), true));
                ui.close();
            }
            if malen::menue_eintrag(ui, "Duplizieren", "", true).clicked() {
                aktionen.push(Aktion::Steps(StepsAktion::MusterDuplizieren(m.id.clone())));
                ui.close();
            }
            malen::menue_trenner(ui);
            // st-o-03: gesperrt, solange Clips das Muster benutzen; der Grund steht daneben
            let resp = malen::menue_eintrag(ui, "Löschen", sperre.as_deref().unwrap_or(""), sperre.is_none());
            if sperre.is_some() {
                resp.on_hover_text("Erst die Clips im Arrangement löschen, dann lässt sich das Muster löschen");
            } else if resp.clicked() {
                aktionen.push(Aktion::Steps(StepsAktion::MusterLoeschen(m.id.clone())));
                ui.close();
            }
        });
    }

    fn umbenennen_feld(&mut self, ui: &mut egui::Ui, r: Rect, aktionen: &mut Vec<Aktion>) {
        let Some((id, text, fokus)) = &mut self.umbenennen else { return };
        ui.painter().rect_filled(r, theme::ecke_m(), theme::well());
        malen::rahmen(ui.painter(), r, theme::RADIUS_M, theme::akzent());
        let te = egui::TextEdit::singleline(text)
            .id(Id::unique("leiste-steps-umbenennen"))
            .font(theme::schrift(theme::FS_TEXT))
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(6, 0))
            .align(egui::Align2::LEFT_CENTER)
            .text_color(theme::t_hi())
            .min_size(r.size())
            .desired_width(r.width());
        let resp = ui.put(r, te);
        if *fokus {
            resp.request_focus();
            *fokus = false;
        }
        let (esc, enter) = ui.input(|i| (i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::Enter)));
        if esc {
            self.umbenennen = None;
        } else if enter || resp.lost_focus() {
            aktionen.push(Aktion::Steps(StepsAktion::MusterUmbenennen(id.clone(), text.clone())));
            self.umbenennen = None;
        }
    }
}

fn abschnitt(ui: &mut egui::Ui, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_M), Sense::hover());
    malen::abschnittstitel(ui.painter(), pos2(r.min.x + theme::abstand::L, r.max.y - theme::abstand::M), Align2::LEFT_CENTER, text);
}

fn hinweis(ui: &mut egui::Ui, text: &str) {
    // mit dem Maler gesetzt, damit der Text mit den Zeilen fluchtet (12 Punkte Einzug)
    let breite = ui.available_width();
    let g = ui.painter().layout(text.to_string(), theme::schrift(theme::FS_TEXT), theme::t_3(), (breite - 2.0 * theme::abstand::L).max(40.0));
    let (r, _) = ui.allocate_exact_size(vec2(breite, g.size().y + theme::abstand::M), Sense::hover());
    ui.painter().galley(pos2(r.min.x + theme::abstand::L, r.min.y + theme::abstand::XS), g, theme::t_3());
}
