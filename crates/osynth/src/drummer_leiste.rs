//! Liste „Drummer“ in der Leiste links (OSY-27, Stevens Entscheidung 37): die Stile.
//!
//! Entwurf: `design/automation-steps/drummer.html`, Spalte `.side`. Aufbau und Maße wie die
//! Liste „Steps“ (`steps_leiste.rs`).
//!
//! * Ein Stil auf eine MIDI-Spur gezogen legt dort einen Drummer-Clip an, unter die Spuren
//!   gezogen eine neue Spur mit Drum-Kit.
//! * Ist im Reiter „Editor“ ein Drummer-Clip offen, ist sein Stil markiert; ein Klick auf einen
//!   anderen Stil wechselt ihn (Feld, Regler und Saat bleiben).
//! * Sonst merkt sich der Klick den Stil für den Schalter „Drummer“ im Step-Sequencer.
use crate::aktion::{Aktion, Ziehgut};
use crate::drummer::{self, DrummerAktion};
use crate::leiste::ZEILE_H;
use crate::malen;
use crate::theme;
use eframe::egui::{self, Align2, CornerRadius, CursorIcon, Id, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use osynth_modell::drummer::Stil;
use osynth_modell::{ClipInhalt, Projekt};

pub struct DrummerListe {
    /// zuletzt angeklickter Stil: gilt, wenn der Schalter „Drummer“ ein gewöhnliches Muster
    /// zum Drummer-Clip macht
    pub gewaehlt: Stil,
    /// Clip, der gerade im Reiter „Editor“ offen ist (setzt die App vor jedem Bild)
    pub offen: Option<String>,
    /// Grundmuster als eigene Auswahl unter dem Stil zeigen: Vorgabe ist das Gegenteil von
    /// [`drummer::WUERFELN_WECHSELT_GRUNDMUSTER`] (hier umstellbar für Bilder der Alternative)
    pub grundmuster_waehlbar: bool,
    /// Zeilen des letzten Bilds (für Tests und Bilder)
    zeilen: Vec<(Stil, Rect)>,
}

impl Default for DrummerListe {
    fn default() -> Self {
        DrummerListe { gewaehlt: Stil::House, offen: None, grundmuster_waehlbar: !drummer::WUERFELN_WECHSELT_GRUNDMUSTER, zeilen: Vec::new() }
    }
}

/// „118–128“: typischer Tempobereich eines Stils in BPM.
pub fn tempo_text(stil: Stil) -> String {
    let t = stil.tempo();
    format!("{}\u{2013}{}", theme::zahl(t.von as f64, 0), theme::zahl(t.bis as f64, 0))
}

impl DrummerListe {
    /// Lage der Zeile eines Stils im letzten Bild.
    pub fn zeile_lage(&self, stil: Stil) -> Option<Rect> {
        self.zeilen.iter().find(|(s, _)| *s == stil).map(|(_, r)| *r)
    }

    pub fn zeichnen(&mut self, ui: &mut egui::Ui, rect: Rect, p: &Projekt, aktionen: &mut Vec<Aktion>) {
        let ctx = ui.ctx().clone();
        let pa = ui.painter().with_clip_rect(rect);
        pa.rect_filled(rect, CornerRadius::same(theme::PANEL_RADIUS as u8), theme::PANEL);
        let kopf = Rect::from_min_size(rect.min, vec2(rect.width(), theme::WERKZEUG_H));
        pa.text(pos2(rect.min.x + 12.0, kopf.center().y), Align2::LEFT_CENTER, "Drummer", theme::schrift_semibold(13.0), theme::T_HI);
        let inhalt = Rect::from_min_max(pos2(rect.min.x + 1.0, kopf.max.y), pos2(rect.max.x - 1.0, rect.max.y - 6.0));
        self.zeilen.clear();
        // Muster des offenen Drummer-Clips: Sein Stil ist markiert, ein Klick wechselt ihn
        let offenes = self.offen.as_deref().and_then(|id| crate::bearbeiten::clip(p, id)).and_then(|c| match &c.inhalt {
            ClipInhalt::Muster(mc) => p.muster(&mc.muster),
            _ => None,
        });
        let offen_e = offenes.and_then(|m| m.drummer_an().map(|e| (m.id.clone(), e.clone())));
        let markiert = offen_e.as_ref().map(|(_, e)| e.stil).unwrap_or(self.gewaehlt);
        let mut wechsel: Option<Stil> = None;
        let mut grundmuster: Option<u8> = None;
        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(inhalt).layout(egui::Layout::top_down(egui::Align::Min)));
        kind.set_clip_rect(inhalt);
        egui::ScrollArea::vertical().id_salt("leiste-drummer").auto_shrink([false, false]).show(&mut kind, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            abschnitt(ui, "Stil");
            for stil in Stil::ALLE {
                let breite = ui.available_width();
                let (r, resp) = ui.allocate_exact_size(vec2(breite, ZEILE_H), Sense::click_and_drag());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, stil.name()));
                let resp = resp.on_hover_cursor(CursorIcon::Grab).on_hover_text(stil.beschreibung());
                if r.intersect(inhalt).is_positive() {
                    self.zeilen.push((stil, r.intersect(inhalt)));
                }
                let an = stil == markiert;
                let pa = ui.painter().clone();
                if an {
                    pa.rect_filled(r, CornerRadius::ZERO, theme::CTL);
                } else if resp.hovered() || resp.dragged() {
                    pa.rect_filled(r, CornerRadius::ZERO, malen::schattieren(theme::PANEL, 0.05));
                }
                let tempo = tempo_text(stil);
                let tb = malen::textbreite(&pa, &tempo, theme::schrift(11.0));
                malen::text_in(&pa, Rect::from_min_max(pos2(r.min.x + 12.0, r.min.y), pos2(r.max.x - tb - 20.0, r.max.y)), stil.name(), theme::schrift(12.5), if an { theme::T_HI } else { theme::T });
                pa.text(pos2(r.max.x - 12.0, r.center().y), Align2::RIGHT_CENTER, tempo, theme::schrift(11.0), theme::T_3);
                resp.dnd_set_drag_payload(Ziehgut::Stil(stil));
                if resp.clicked() {
                    self.gewaehlt = stil;
                    wechsel = Some(stil);
                }
                // Alternative zur Frage an Steven: das Grundmuster als eigene Auswahl unter dem Stil
                if self.grundmuster_waehlbar
                    && let Some((_, e)) = offen_e.as_ref().filter(|(_, e)| e.stil == stil)
                {
                    for (i, name) in stil.grundmuster_namen().into_iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ZEILE_H - 3.0), Sense::click());
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                        let gewaehlt = e.grundmuster_index() == i;
                        if resp.hovered() {
                            ui.painter().rect_filled(r, CornerRadius::ZERO, malen::schattieren(theme::PANEL, 0.05));
                        }
                        ui.painter().text(pos2(r.min.x + 28.0, r.center().y), Align2::LEFT_CENTER, name, theme::schrift(12.0), if gewaehlt { theme::T_HI } else { theme::T_2 });
                        if gewaehlt {
                            ui.painter().text(pos2(r.max.x - 12.0, r.center().y), Align2::RIGHT_CENTER, malen::HAKEN, theme::schrift_semibold(12.0), theme::AMBER);
                        }
                        if resp.clicked() {
                            grundmuster = Some(i as u8);
                        }
                    }
                }
            }
            ui.add_space(4.0);
            hinweis(ui, "Stil auf eine Spur ziehen legt einen Drummer-Clip an.");
            if offen_e.is_some() {
                hinweis(ui, "Klick wechselt den Stil des offenen Clips.");
            }
            ui.add_space(8.0);
        });
        if let Some((mid, _)) = &offen_e {
            match (wechsel, grundmuster) {
                (_, Some(g)) => aktionen.push(Aktion::Drummer(DrummerAktion::Grundmuster { muster: mid.clone(), index: g })),
                (Some(stil), _) => aktionen.push(Aktion::Drummer(DrummerAktion::Stil { muster: mid.clone(), stil })),
                _ => {}
            }
        }
        // Ziehen: Name am Zeiger
        if let Some(g) = egui::DragAndDrop::payload::<Ziehgut>(&ctx)
            && let Ziehgut::Stil(stil) = &*g
            && let Some(maus) = ctx.pointer_hover_pos()
        {
            let name = format!("\u{25c6} {}", stil.name());
            let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("leiste-drummer-ziehen")));
            let b = malen::textbreite(&lp, &name, theme::schrift(12.0)) + 16.0;
            let r = Rect::from_min_size(maus + vec2(12.0, 8.0), vec2(b, 24.0));
            lp.rect_filled(r, CornerRadius::same(4), theme::CTL_HI);
            lp.text(pos2(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER, name, theme::schrift(12.0), theme::T_HI);
        }
        malen::ecken_runden(&pa, rect, theme::PANEL_RADIUS, theme::APP);
        pa.rect_stroke(rect, CornerRadius::same(theme::PANEL_RADIUS as u8), Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
    }
}

fn abschnitt(ui: &mut egui::Ui, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    malen::text_gesperrt(ui.painter(), pos2(r.min.x + 12.0, r.max.y - 9.0), Align2::LEFT_CENTER, &text.to_uppercase(), theme::schrift_semibold(10.5), theme::T_3, 0.7);
}

fn hinweis(ui: &mut egui::Ui, text: &str) {
    let breite = ui.available_width();
    let g = ui.painter().layout(text.to_string(), theme::schrift(12.0), theme::T_3, (breite - 24.0).max(40.0));
    let (r, _) = ui.allocate_exact_size(vec2(breite, g.size().y + 10.0), Sense::hover());
    ui.painter().galley(pos2(r.min.x + 12.0, r.min.y + 4.0), g, theme::T_3);
}
