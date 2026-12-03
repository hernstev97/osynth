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
use eframe::egui::{self, Align2, CornerRadius, CursorIcon, Id, Rect, Sense, pos2, vec2};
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
        pa.rect_filled(rect, CornerRadius::same(theme::PANEL_RADIUS as u8), theme::panel());
        let kopf = Rect::from_min_size(rect.min, vec2(rect.width(), theme::WERKZEUG_H));
        pa.rect_filled(kopf, CornerRadius { nw: theme::RADIUS_L as u8, ne: theme::RADIUS_L as u8, sw: 0, se: 0 }, theme::head());
        malen::hstrich(&pa, kopf.min.x, kopf.max.x, kopf.max.y - 1.0, theme::line());
        pa.text(pos2(rect.min.x + theme::abstand::L, kopf.center().y), Align2::LEFT_CENTER, "Drummer", theme::schrift_semibold(theme::FS_BASIS), theme::t_hi());
        let inhalt = Rect::from_min_max(pos2(rect.min.x + 1.0, kopf.max.y), pos2(rect.max.x - 1.0, rect.max.y - theme::abstand::S));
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
                let z = theme::Zustand::von(&resp).an(an);
                let (bg_opt, fg) = theme::knopf_farben(theme::Knopf::Still, z);
                if let Some(bg) = bg_opt {
                    pa.rect_filled(r.shrink2(vec2(theme::abstand::XS, 1.0)), theme::ecke_m(), if an || z.gedrueckt { bg } else { theme::ctl_hover() });
                }
                let tempo = tempo_text(stil);
                let tb = malen::textbreite(&pa, &tempo, theme::schrift(theme::FS_NEBEN));
                let name_f = if an {
                    fg
                } else if z.hover {
                    theme::t_hi()
                } else {
                    theme::t()
                };
                let tempo_f = if an { fg.gamma_multiply(0.75) } else { theme::t_3() };
                crate::widgets::text_gekuerzt(&pa, Rect::from_min_max(pos2(r.min.x + theme::abstand::L, r.min.y), pos2(r.max.x - tb - 20.0, r.max.y)), Align2::LEFT_CENTER, stil.name(), theme::schrift(theme::FS_TEXT), name_f);
                pa.text(pos2(r.max.x - theme::abstand::L, r.center().y), Align2::RIGHT_CENTER, tempo, theme::schrift(theme::FS_NEBEN), tempo_f);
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
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_S), Sense::click());
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                        let gewaehlt = e.grundmuster_index() == i;
                        let z = theme::Zustand::von(&resp);
                        if let Some(bg) = theme::knopf_farben(theme::Knopf::Still, z).0 {
                            ui.painter().rect_filled(r.shrink2(vec2(theme::abstand::XS, 1.0)), theme::ecke_m(), if z.gedrueckt { bg } else { theme::ctl_hover() });
                        }
                        ui.painter().text(pos2(r.min.x + 28.0, r.center().y), Align2::LEFT_CENTER, name, theme::schrift(theme::FS_TEXT), if gewaehlt || z.hover { theme::t_hi() } else { theme::t_2() });
                        if gewaehlt {
                            ui.painter().text(pos2(r.max.x - theme::abstand::L, r.center().y), Align2::RIGHT_CENTER, malen::HAKEN, theme::schrift_semibold(theme::FS_TEXT), theme::amber());
                        }
                        if resp.clicked() {
                            grundmuster = Some(i as u8);
                        }
                    }
                }
            }
            ui.add_space(theme::abstand::XS);
            hinweis(ui, "Stil auf eine Spur ziehen legt einen Drummer-Clip an.");
            if offen_e.is_some() {
                hinweis(ui, "Klick wechselt den Stil des offenen Clips.");
            }
            ui.add_space(theme::abstand::M);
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
            let b = malen::textbreite(&lp, &name, theme::schrift(theme::FS_TEXT)) + 2.0 * theme::abstand::M;
            let r = Rect::from_min_size(maus + vec2(theme::abstand::L, theme::abstand::M), vec2(b, theme::H_M));
            lp.rect_filled(r, theme::ecke_m(), theme::head());
            malen::rahmen(&lp, r, theme::RADIUS_M, theme::fenster_rand());
            lp.text(pos2(r.min.x + theme::abstand::M, r.center().y), Align2::LEFT_CENTER, name, theme::schrift(theme::FS_TEXT), theme::t_hi());
        }
        malen::panel_rand(&pa, rect);
    }
}

fn abschnitt(ui: &mut egui::Ui, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_M), Sense::hover());
    malen::abschnittstitel(ui.painter(), pos2(r.min.x + theme::abstand::L, r.max.y - theme::abstand::M), Align2::LEFT_CENTER, text);
}

fn hinweis(ui: &mut egui::Ui, text: &str) {
    let breite = ui.available_width();
    let g = ui.painter().layout(text.to_string(), theme::schrift(theme::FS_TEXT), theme::t_3(), (breite - 2.0 * theme::abstand::L).max(40.0));
    let (r, _) = ui.allocate_exact_size(vec2(breite, g.size().y + theme::abstand::M), Sense::hover());
    ui.painter().galley(pos2(r.min.x + theme::abstand::L, r.min.y + theme::abstand::XS), g, theme::t_3());
}
