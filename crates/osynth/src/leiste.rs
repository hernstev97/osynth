//! Leiste links nach Version F (Arrange; Steps, Drummer, Noten als „bald“; Samples,
//! Plugins) und die Listen, die „Samples“ und „Plugins“ öffnen. Aus den Listen zieht man
//! Samples bzw. Plugins auf Spuren (Ableton; Stevens Entscheidung vom 27.11.).
use crate::aktion::{Aktion, Ziehgut};
use crate::malen::{self, Icon};
use crate::theme;
use eframe::egui::{self, Align2, CornerRadius, Id, Rect, Sense, pos2, vec2};
use osynth_modell::{Projekt, SampleVerweis};
use osynth_plugin_host::PluginInfo;
use std::sync::mpsc::{Receiver, channel};

/// Breite der ausklappbaren Liste.
pub const LISTE_B: f32 = 280.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Liste {
    Samples,
    Plugins,
}

#[derive(Default)]
pub struct Leiste {
    pub offen: Option<Liste>,
    suche: String,
    plugins: Option<Vec<PluginInfo>>,
    plugins_rx: Option<Receiver<Vec<PluginInfo>>>,
}

impl Leiste {
    /// Die schmale Leiste (60 breit).
    pub fn zeichnen(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let p = ui.painter().with_clip_rect(rect);
        let mut y = rect.min.y + 4.0;
        let cx = rect.center().x;
        let eintraege: [(Icon, &str, Option<Option<Liste>>, bool); 6] = [
            (Icon::Bars, "Arrange", Some(None), false),
            (Icon::Grid, "Steps", None, true),
            (Icon::Drum, "Drummer", None, true),
            (Icon::Score, "Noten", None, true),
            (Icon::Wave, "Samples", Some(Some(Liste::Samples)), false),
            (Icon::Keys, "Plugins", Some(Some(Liste::Plugins)), false),
        ];
        for (i, (ic, name, ziel, bald)) in eintraege.into_iter().enumerate() {
            if i == 4 {
                malen::hstrich(&p, cx - 12.0, cx + 12.0, y + 2.0, theme::HAIR);
                y += 2.0 + 1.0 + 10.0;
            }
            let r = Rect::from_center_size(pos2(cx, y + 18.0), vec2(40.0, 36.0));
            let resp = ui.interact(r, Id::unique(("leiste", i)), if bald { Sense::hover() } else { Sense::click() });
            let an = match ziel {
                Some(None) => true, // Arrange ist die einzige Hauptansicht in M1
                Some(Some(l)) => self.offen == Some(l),
                None => false,
            };
            if an {
                p.rect_filled(r, CornerRadius::same(theme::CTL_RADIUS as u8), theme::CTL);
            } else if resp.hovered() && !bald {
                p.rect_filled(r, CornerRadius::same(theme::CTL_RADIUS as u8), malen::schattieren(theme::APP, 0.04));
            }
            let farbe = if an { theme::T_HI } else if bald { theme::T_3 } else { theme::T_2 };
            malen::icon(&p, ic, r.center(), 18.0, farbe);
            y += 36.0 + 1.0;
            let lb = if an && ziel == Some(None) { theme::T } else { theme::T_3 };
            p.text(pos2(cx, y + 6.0), Align2::CENTER_CENTER, name, theme::schrift(9.5), lb);
            y += 12.0 + 8.0 + 2.0;
            if bald {
                resp.on_hover_text(format!("{name}: kommt in einem späteren Meilenstein"));
            } else if resp.clicked() {
                if let Some(Some(l)) = ziel {
                    self.offen = if self.offen == Some(l) { None } else { Some(l) };
                    self.suche.clear();
                } else {
                    self.offen = None;
                }
            }
        }
    }

    /// Die ausgeklappte Liste (Panel in F-Optik).
    pub fn liste(&mut self, ui: &mut egui::Ui, rect: Rect, projekt: &Projekt, aktionen: &mut Vec<Aktion>) {
        let Some(l) = self.offen else { return };
        let ctx = ui.ctx().clone();
        let p = ui.painter().with_clip_rect(rect);
        p.rect_filled(rect, CornerRadius::same(theme::PANEL_RADIUS as u8), theme::PANEL);
        let kopf = Rect::from_min_size(rect.min, vec2(rect.width(), theme::WERKZEUG_H));
        p.rect_filled(kopf, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, theme::HEAD);
        malen::hstrich(&p, rect.min.x, rect.max.x, kopf.max.y - 1.0, theme::LINE);
        let titel = match l {
            Liste::Samples => "Samples",
            Liste::Plugins => "Plugins",
        };
        p.text(pos2(rect.min.x + 12.0, kopf.center().y), Align2::LEFT_CENTER, titel, theme::schrift_semibold(13.0), theme::T_HI);
        if l == Liste::Samples {
            let seg = malen::Segment { icon: Some(Icon::Plus), text: Some("Importieren".into()), ..Default::default() };
            let b = malen::grp_breite(&p, malen::GrpArt::Klein, std::slice::from_ref(&seg));
            let (rs, _) = malen::grp(ui, Id::unique("samples-import"), pos2(rect.max.x - 10.0 - b, kopf.center().y), malen::GrpArt::Klein, &[seg]);
            if rs[0].clicked() {
                aktionen.push(Aktion::AudioImportieren { spur: None, position: 0.0 });
            }
        }
        // Suche
        let sr = Rect::from_min_size(pos2(rect.min.x + 10.0, kopf.max.y + 8.0), vec2(rect.width() - 20.0, 28.0));
        p.rect_filled(sr, CornerRadius::same(4), theme::WELL);
        let te = egui::TextEdit::singleline(&mut self.suche)
            .hint_text("Suchen")
            .font(theme::schrift(13.0))
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(10, 0))
            .align(egui::Align2::LEFT_CENTER)
            .min_size(sr.size())
            .desired_width(sr.width());
        ui.put(sr, te);
        let suche = self.suche.to_lowercase();
        let inhalt = Rect::from_min_max(pos2(rect.min.x + 6.0, sr.max.y + 8.0), pos2(rect.max.x - 6.0, rect.max.y - 6.0));
        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(inhalt).layout(egui::Layout::top_down(egui::Align::Min)));
        kind.set_clip_rect(inhalt);
        match l {
            Liste::Samples => {
                let mut gesehen: Vec<&SampleVerweis> = Vec::new();
                for (_, s) in projekt.samples() {
                    if !gesehen.iter().any(|g| g.inhalt == s.inhalt) {
                        gesehen.push(s);
                    }
                }
                gesehen.retain(|s| suche.is_empty() || s.datei.to_lowercase().contains(&suche));
                if gesehen.is_empty() {
                    hinweis(&mut kind, "Noch keine Samples im Projekt. Audiodateien aus dem Dateimanager auf eine Spur ziehen oder „Importieren“.");
                }
                egui::ScrollArea::vertical().id_salt("samples").show(&mut kind, |ui| {
                    for s in gesehen {
                        let r = zeile(ui, Icon::Wave, &s.datei, &groesse(s.bytes), (s.inhalt.hex(), 0u8));
                        r.dnd_set_drag_payload(Ziehgut::Sample(s.clone()));
                    }
                });
            }
            Liste::Plugins => {
                if self.plugins.is_none() && self.plugins_rx.is_none() {
                    let (tx, rx) = channel();
                    let c = ctx.clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(osynth_plugin_host::suchen());
                        c.request_repaint();
                    });
                    self.plugins_rx = Some(rx);
                }
                if let Some(rx) = &self.plugins_rx {
                    if let Ok(v) = rx.try_recv() {
                        self.plugins = Some(v);
                        self.plugins_rx = None;
                    }
                }
                match &self.plugins {
                    None => hinweis(&mut kind, "Plugins werden gesucht …"),
                    Some(v) if v.is_empty() => hinweis(&mut kind, "Keine Plugins gefunden (~/.vst3, ~/.clap)."),
                    Some(v) => {
                        let mut liste: Vec<&PluginInfo> = v
                            .iter()
                            .filter(|i| suche.is_empty() || i.name.to_lowercase().contains(&suche) || i.hersteller.to_lowercase().contains(&suche))
                            .collect();
                        liste.sort_by(|a, b| (!a.instrument, a.name.to_lowercase()).cmp(&(!b.instrument, b.name.to_lowercase())));
                        egui::ScrollArea::vertical().id_salt("plugins").show(&mut kind, |ui| {
                            let mut instr = None;
                            for i in liste {
                                if instr != Some(i.instrument) {
                                    instr = Some(i.instrument);
                                    malen::menue_titel(ui, if i.instrument { "Instrumente" } else { "Effekte" });
                                }
                                let fmt = match i.format {
                                    osynth_modell::PluginFormat::Clap => "CLAP",
                                    osynth_modell::PluginFormat::Vst3 => "VST3",
                                };
                                let neben = if i.yabridge { format!("{} · {fmt} · Wine", i.hersteller) } else { format!("{} · {fmt}", i.hersteller) };
                                let r = zeile(ui, if i.instrument { Icon::Keys } else { Icon::Dots }, &i.name, &neben, (&i.plugin_id, 1));
                                r.dnd_set_drag_payload(Ziehgut::Plugin(i.clone()));
                            }
                        });
                    }
                }
            }
        }
        malen::ecken_runden(&p, rect, theme::PANEL_RADIUS, theme::APP);
        p.rect_stroke(rect, CornerRadius::same(theme::PANEL_RADIUS as u8), egui::Stroke::new(1.0, theme::LINE), egui::StrokeKind::Inside);
    }
}

fn hinweis(ui: &mut egui::Ui, text: &str) {
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.add_space(6.0);
        ui.set_max_width(LISTE_B - 40.0);
        ui.label(egui::RichText::new(text).font(theme::schrift(12.0)).color(theme::T_3));
    });
}

fn groesse(bytes: u64) -> String {
    if bytes >= 1 << 20 { format!("{} MB", theme::zahl(bytes as f64 / (1 << 20) as f64, 1)) } else { format!("{} KB", (bytes / 1024).max(1)) }
}

/// Listenzeile: Icon, Name, rechts klein ein Zusatz. Ziehbar.
fn zeile(ui: &mut egui::Ui, ic: Icon, name: &str, neben: &str, id: (&str, u8)) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click_and_drag());
    let r = r.on_hover_cursor(egui::CursorIcon::Grab);
    let _ = id;
    let p = ui.painter();
    if r.hovered() || r.dragged() {
        p.rect_filled(rect, CornerRadius::same(4), theme::CTL);
    }
    malen::icon(p, ic, pos2(rect.min.x + 16.0, rect.center().y), 14.0, theme::T_2);
    let nb = malen::textbreite(p, neben, theme::schrift(11.0));
    malen::text_in(p, Rect::from_min_max(pos2(rect.min.x + 30.0, rect.min.y), pos2(rect.max.x - nb - 16.0, rect.max.y)), name, theme::schrift(12.5), theme::T);
    p.text(pos2(rect.max.x - 8.0, rect.center().y), Align2::RIGHT_CENTER, neben, theme::schrift(11.0), theme::T_3);
    r
}
