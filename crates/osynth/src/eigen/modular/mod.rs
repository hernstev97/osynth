//! Oberfläche von **OSYNTH Modular** (`OSY-233`, Welle 1) im OSYNTH-A-Linie-Design
//! (`Nacht-Alu` & `Alu-Hell`, strenger **0-Hz-Idle**).
//!
//! * **Popout-Eurorack-Fenster (`fenster`):** 1–2 horizontale Eurorack-Reihen mit Schienen,
//!   Schrauben, kategorisiertem Modul-Browser („+ Modul“), 2-Spalten-Preset-Browser (18 Presets),
//!   Stimmenzahl (`Mono | 2 | 4 | 6 | 8`), Kabel-Transparenz-Regler, farbcodierten hängenden
//!   Bezier-Patchkabeln (Drag-to-Patch, Multi-Out, Rechtsklick trennt) und Live-Mini-Scope.
//! * **Kompakte Inline-Karte (`kurz`):** Preset-Wechsel, Stimmenzahl, Master-Pegel, Stereo-Meter,
//!   Patch-Statistik und prominenter Button „Rack öffnen“.
pub mod kabel;
pub mod module_ui;

use super::bedien::{self, ReglerDaten};
use super::{Umfeld, oeffnen};
use crate::theme;
use crate::widgets;
use eframe::egui::{
    self, Align2, Id, Popup, PopupCloseBehavior, Rect, ScrollArea, Sense, StrokeKind, Ui,
    pos2, vec2,
};
use kabel::{BuchsenKarte, BuchsenSchluessel, KabelZiehZustand};
use module_ui::{MODUL_HOEHE, ModulAktion, kategorie_farbe, modul_breite, modul_slot_karte, modul_zeichnen};
use osynth_modell::modular::{
    MODULAR_KABEL_FARBEN, MODULAR_MAX_MODULE, MODULAR_WERKS_GRUPPEN, MODULAR_WERKS_PRESETS,
    ModulArt, ModulKategorie, ModularEinstellung, ModularStimmen, modular_param,
    modular_werks_preset,
};
use std::sync::atomic::Ordering;

/// Grundgröße des Eurorack-Popout-Fensters (ohne Fensterkopf).
pub const GRUNDGROESSE: egui::Vec2 = vec2(1180.0, 704.0);
/// Mindestgröße des Eurorack-Popout-Fensters (ohne Fensterkopf).
pub const MINDESTGROESSE: egui::Vec2 = vec2(840.0, 440.0);
/// Kompakte Breite der Inline-Karte in der Geräte-Kette (`D`).
pub const KURZ_BREITE: f32 = 460.0;

fn preset_kurz_anzeige(e: &ModularEinstellung) -> String {
    if e.preset_name.is_empty() {
        "Eigener Patch".to_string()
    } else {
        MODULAR_WERKS_PRESETS
            .iter()
            .find(|p| p.name == e.preset_name)
            .map(|p| p.kurz.to_string())
            .unwrap_or_else(|| e.preset_name.clone())
    }
}

fn preset_anwenden(e: &mut ModularEinstellung, name: &str) {
    if let Some(mut neu) = modular_werks_preset(name) {
        neu.kabel_transparenz = e.kabel_transparenz;
        *e = neu;
    }
}

fn preset_weiterschalten(e: &mut ModularEinstellung, schritt: i32) {
    let n = MODULAR_WERKS_PRESETS.len() as i32;
    if n <= 0 {
        return;
    }
    let idx = MODULAR_WERKS_PRESETS
        .iter()
        .position(|p| p.name == e.preset_name)
        .map(|i| i as i32)
        .unwrap_or(0);
    let neu_idx = (idx + schritt).rem_euclid(n) as usize;
    preset_anwenden(e, MODULAR_WERKS_PRESETS[neu_idx].name);
}

/// Liest Live-Anzeige-Werte und fordert NUR bei echtem Signal ein Neuzeichnen an (**0-Hz-Idle!**).
fn live_werte(u: &Umfeld, ctx: &egui::Context) -> (f32, f32, u32, bool) {
    let Some(g) = u.geteilt else {
        return (0.0, 0.0, 0, false);
    };
    let aktiv = !u.umgangen && g.anzeige.modular.signal_aktiv.load(Ordering::Relaxed);
    let (pl, pr) = if aktiv {
        (
            g.anzeige.modular.aus_spitze[0].tauschen(0.0),
            g.anzeige.modular.aus_spitze[1].tauschen(0.0),
        )
    } else {
        (
            g.anzeige.modular.aus_spitze[0].lesen(),
            g.anzeige.modular.aus_spitze[1].lesen(),
        )
    };
    let stimmen = g.anzeige.modular.stimmen_aktiv.load(Ordering::Relaxed);
    if aktiv {
        ctx.request_repaint();
    }
    (pl, pr, stimmen, aktiv)
}

/// Kategorisierter 2-Spalten-Preset-Browser für die 18 Werks-Presets.
fn werks_preset_menue(ui: &mut Ui, rect: Rect, id: Id, e: &mut ModularEinstellung) {
    let resp = ui.interact(rect, id, Sense::click());
    let anzeige = preset_kurz_anzeige(e);
    let label = format!("Modular Preset: {anzeige}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &label));
    let offen = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&resp));
    let p = ui.painter();
    let z = theme::Zustand::von(&resp).an(offen);
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
    p.rect_filled(rect, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
    let pfeil = Rect::from_center_size(pos2(rect.right() - 10.0, rect.center().y), vec2(theme::ICON_S, theme::ICON_S));
    widgets::text_gekuerzt(
        p,
        Rect::from_x_y_ranges(rect.left() + theme::abstand::S..=pfeil.left() - theme::abstand::XXS, rect.y_range()),
        Align2::LEFT_CENTER,
        &anzeige,
        theme::schrift_medium(theme::FS_KLEIN),
        fg,
    );
    widgets::icon(
        p,
        pfeil,
        widgets::Icon::Pfeil,
        if offen {
            fg
        } else if z.hover {
            theme::t_hi()
        } else {
            theme::t_2()
        },
    );

    let aktiv_name = e.preset_name.clone();
    let eintraege: Vec<bedien::PresetEintrag<'static>> = MODULAR_WERKS_PRESETS
        .iter()
        .map(|p| bedien::PresetEintrag { name: p.name, gruppe: p.gruppe, kurz: p.kurz })
        .collect();
    let titel = format!("Modular Presets ({})", MODULAR_WERKS_PRESETS.len());
    if let Some(name) = bedien::kategorie_preset_popup(&resp, id, &titel, &MODULAR_WERKS_GRUPPEN, &eintraege, &aktiv_name) {
        preset_anwenden(e, name);
    }
}

/// Vor/Zurück-Pfeilknopf neben dem Preset-Browser.
fn pfeil_knopf(ui: &mut Ui, rect: Rect, id: Id, text: &str, hilfe: &str) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hilfe));
    let z = theme::Zustand::von(&resp);
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
    ui.painter().rect_filled(rect, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, theme::schrift_semibold(theme::FS_KLEIN), fg);
    resp.on_hover_text(hilfe).clicked()
}

/// Stimmenzahl-Umschalter (`Mono | 2 | 4 | 6 | 8`).
fn stimmen_leiste(ui: &mut Ui, rect: Rect, id: Id, e: &mut ModularEinstellung) {
    if let Some(neu) = bedien::umschalter(ui, rect, id, "Stimmen", &ModularStimmen::NAMEN, e.stimmen as usize) {
        e.stimmen = ModularStimmen::aus_index(neu);
    }
}

/// Kompakter Kabel-Transparenz-Regler in der Kopfleiste (`15..100 %`).
fn kabel_transparenz_regler(ui: &mut Ui, rect: Rect, id: Id, e: &mut ModularEinstellung) {
    let ppp = ui.pixels_per_point();
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Kabel-Transparenz"));
    if (resp.dragged() || resp.clicked())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let t = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0) as f64;
        e.kabel_transparenz = (0.15 + t * 0.85).clamp(0.15, 1.0);
    }
    if resp.double_clicked() {
        e.kabel_transparenz = 0.85;
    }

    let p = ui.painter();
    p.rect_filled(rect, theme::ecke_m(), theme::ctl());
    p.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::hair()), StrokeKind::Inside);

    let anteil = ((e.kabel_transparenz - 0.15) / 0.85).clamp(0.0, 1.0) as f32;
    let fuell = Rect::from_min_size(rect.min, vec2(rect.width() * anteil, rect.height())).shrink(1.5);
    if fuell.width() > 2.0 {
        p.rect_filled(fuell, theme::ecke_s(), theme::deckend(theme::akzent(), 0.28));
    }
    let txt = format!("Kabel {:.0} %", e.kabel_transparenz * 100.0);
    widgets::text_gekuerzt(
        p,
        rect.shrink2(vec2(theme::abstand::XS, 0.0)),
        Align2::CENTER_CENTER,
        &txt,
        theme::schrift_medium(theme::FS_KLEIN),
        if resp.hovered() || resp.dragged() { theme::t_hi() } else { theme::t() },
    );
    resp.on_hover_text("Sichtbarkeit der Patchkabel (15…100 %) — Doppelklick: 85 %");
}

/// „+ Modul“-Knopf mit kategorisiertem Modul-Browser-Popup (Quellen, Filter, Dynamik, Modulation, Utility, Ausgang).
fn modul_browser_knopf(ui: &mut Ui, rect: Rect, id: Id, e: &mut ModularEinstellung) {
    let ppp = ui.pixels_per_point();
    let voll = e.module.len() >= MODULAR_MAX_MODULE;
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !voll, "Modul hinzufügen"));
    let offen = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&resp));

    let p = ui.painter();
    let bg = if offen {
        theme::akzent()
    } else if resp.hovered() && !voll {
        theme::deckend(theme::akzent(), 0.30)
    } else {
        theme::deckend(theme::akzent(), 0.18)
    };
    let fg = if offen {
        theme::key_on_fg()
    } else if voll {
        theme::t_3()
    } else {
        theme::t_hi()
    };
    p.rect_filled(rect, theme::ecke_m(), bg);
    p.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::akzent()), StrokeKind::Inside);
    widgets::text_gekuerzt(
        p,
        rect.shrink2(vec2(theme::abstand::XS, 0.0)),
        Align2::CENTER_CENTER,
        "+ Modul",
        theme::schrift_semibold(theme::FS_KLEIN),
        fg,
    );

    let reihe_id = id.with("ziel_reihe");
    let kat_id = id.with("kat");
    let mut ziel_reihe: u8 = ui.ctx().data(|d| d.get_temp::<u8>(reihe_id)).unwrap_or(0);
    let mut kat_idx: usize = ui.ctx().data(|d| d.get_temp::<usize>(kat_id)).unwrap_or(0);

    let mut gewaehlt: Option<ModulArt> = None;
    let ctx = ui.ctx().clone();

    Popup::menu(&resp)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .frame(
            egui::Frame::popup(ui.style())
                .fill(theme::menu_bg())
                .stroke(theme::strich(ppp, theme::menu_border()))
                .corner_radius(theme::ecke_l())
                .inner_margin(egui::Margin::same(theme::abstand::M as i8)),
        )
        .show(|ui| {
            ui.set_min_width(430.0);
            // Kopfzeile: Titel + Zielreihe (Reihe 1 / Reihe 2)
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("Modul hinzufügen ({}/{})", e.module.len(), MODULAR_MAX_MODULE))
                        .font(theme::schrift_semibold(theme::FS_TEXT))
                        .color(theme::t_hi()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(128.0, theme::H_XS), Sense::hover());
                    if let Some(wahl) = bedien::umschalter(ui, r, id.with("r_wahl"), "Zielreihe", &["Reihe 1", "Reihe 2"], ziel_reihe as usize) {
                        ziel_reihe = wahl as u8;
                    }
                });
            });
            ui.add_space(theme::abstand::XS);

            // 2-Spalten-Browser: links Kategorien, rechts Module mit Beschreibung
            ui.horizontal_top(|ui| {
                // Linke Spalte: 6 Kategorien
                ui.vertical(|ui| {
                    ui.set_min_width(120.0);
                    for (ki, kat) in ModulKategorie::ALLE.into_iter().enumerate() {
                        let aktiv = ki == kat_idx;
                        let (r, resp_k) = ui.allocate_exact_size(vec2(120.0, theme::H_S), Sense::click());
                        let p = ui.painter();
                        if aktiv {
                            p.rect_filled(r, theme::ecke_s(), theme::ctl_hi());
                        } else if resp_k.hovered() {
                            p.rect_filled(r, theme::ecke_s(), theme::ctl_hover());
                        }
                        let punkt = pos2(r.left() + 8.0, r.center().y);
                        p.circle_filled(punkt, 3.2, kategorie_farbe(kat));
                        widgets::text_gekuerzt(
                            p,
                            Rect::from_min_max(pos2(r.left() + 16.0, r.top()), r.max),
                            Align2::LEFT_CENTER,
                            kat.name(),
                            if aktiv { theme::schrift_semibold(theme::FS_KLEIN) } else { theme::schrift(theme::FS_KLEIN) },
                            if aktiv { theme::t_hi() } else { theme::t() },
                        );
                        if resp_k.clicked() || resp_k.hovered() {
                            kat_idx = ki;
                        }
                    }
                });

                ui.add_space(theme::abstand::S);

                // Rechte Spalte: Module dieser Kategorie
                let aktive_kat = ModulKategorie::ALLE.get(kat_idx).copied().unwrap_or(ModulKategorie::Quellen);
                ui.vertical(|ui| {
                    ui.set_min_width(292.0);
                    for art in ModulArt::ALLE.into_iter().filter(|a| a.kategorie() == aktive_kat) {
                        let (r, resp_m) = ui.allocate_exact_size(vec2(292.0, 42.0), Sense::click());
                        let p = ui.painter();
                        let bg = if resp_m.hovered() && !voll { theme::ctl_hi() } else { theme::ctl() };
                        p.rect_filled(r, theme::ecke_m(), bg);
                        p.rect_stroke(r, theme::ecke_m(), theme::strich(ppp, theme::hair()), StrokeKind::Inside);

                        let streifen = Rect::from_min_size(r.min, vec2(3.0, r.height()));
                        p.rect_filled(streifen, theme::ecke_s(), kategorie_farbe(art.kategorie()));

                        let oben = Rect::from_min_max(pos2(r.left() + 10.0, r.top() + 3.0), pos2(r.right() - 48.0, r.top() + 20.0));
                        let unten = Rect::from_min_max(pos2(r.left() + 10.0, r.top() + 20.0), pos2(r.right() - 8.0, r.bottom() - 3.0));
                        let hp_r = Rect::from_min_max(pos2(r.right() - 46.0, r.top() + 3.0), pos2(r.right() - 8.0, r.top() + 20.0));

                        widgets::text_gekuerzt(p, oben, Align2::LEFT_CENTER, art.name(), theme::schrift_semibold(theme::FS_KLEIN), theme::t_hi());
                        widgets::text_gekuerzt(p, hp_r, Align2::RIGHT_CENTER, &format!("{} HP", art.hp()), theme::schrift_medium(theme::FS_MIKRO), theme::t_3());
                        widgets::text_gekuerzt(p, unten, Align2::LEFT_CENTER, art.beschreibung(), theme::schrift(theme::FS_MIKRO), theme::t_2());

                        if resp_m.clicked() && !voll {
                            gewaehlt = Some(art);
                            ui.close();
                        }
                    }
                });
            });

            ctx.data_mut(|d| {
                d.insert_temp(reihe_id, ziel_reihe);
                d.insert_temp(kat_id, kat_idx);
            });
        });

    if let Some(art) = gewaehlt {
        e.modul_hinzufuegen(art, ziel_reihe);
        e.preset_name.clear();
    }
}

/// Zeichnet eine horizontale Eurorack-Schiene oben/unten an einer Reihe.
fn eurorack_schiene(p: &egui::Painter, rect: Rect) {
    p.rect_filled(rect, 0.0, theme::rack_rail_bg());
    widgets::linie_h(p, rect.left(), rect.right(), rect.top(), theme::hair());
    widgets::linie_h(p, rect.left(), rect.right(), rect.bottom(), theme::line());
    // Feine Gewindelöcher alle 27 pt (2 HP)
    let cy = rect.center().y;
    let mut x = rect.left() + 14.0;
    while x < rect.right() - 8.0 {
        p.circle_filled(pos2(x, cy), 1.6, theme::deckend(theme::oled(), 0.45));
        x += 27.0;
    }
}

// ---------------------------------------------------------------------------
// 1. Kompakte Inline-Karte im Spur-Rack (`KURZ_BREITE = 460 pt`)
// ---------------------------------------------------------------------------

/// Kompakte Eurorack-Übersichtskarte in der Geräte-Kette: Preset-Wechsel, Stimmenzahl,
/// Master-Pegel, Stereo-Meter und prominenter Button „Rack öffnen“.
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut ModularEinstellung, u: &Umfeld) {
    let ppp = ui.pixels_per_point();
    let id = Id::unique(("osynth-modular-kurz", u.plugin_id));
    let (pl, pr, stimmen_akt, aktiv) = live_werte(u, ui.ctx());

    let p = ui.painter().clone();
    let innen = rect.shrink(theme::abstand::S);
    if innen.width() < 120.0 || innen.height() < 60.0 {
        return;
    }

    // Zeile 1: Preset-Browser (< Preset >) + Modul/Kabel-Badge
    let z1 = Rect::from_min_size(innen.min, vec2(innen.width(), theme::H_M));
    let badge_txt = format!("{} Mod · {} Kab", e.module.len(), e.kabel.len());
    let badge_b = (widgets::textbreite(ui, &badge_txt, theme::schrift_medium(theme::FS_MIKRO)) + 16.0).max(96.0);
    let badge_r = Rect::from_min_max(pos2(z1.right() - badge_b, z1.top() + 2.0), pos2(z1.right(), z1.bottom() - 2.0));
    p.rect_filled(badge_r, theme::ecke_s(), theme::well());
    p.rect_stroke(badge_r, theme::ecke_s(), theme::strich(ppp, theme::hair()), StrokeKind::Inside);
    widgets::text_gekuerzt(&p, badge_r, Align2::CENTER_CENTER, &badge_txt, theme::schrift_medium(theme::FS_MIKRO), theme::t_2());

    let prev_r = Rect::from_min_size(z1.min, vec2(22.0, z1.height()));
    let next_r = Rect::from_min_size(pos2(badge_r.left() - theme::abstand::S - 22.0, z1.top()), vec2(22.0, z1.height()));
    let pre_r = Rect::from_min_max(pos2(prev_r.right() + 2.0, z1.top()), pos2(next_r.left() - 2.0, z1.bottom()));

    if pfeil_knopf(ui, prev_r, id.with("prev"), "‹", "Vorheriges Patch-Preset") {
        preset_weiterschalten(e, -1);
    }
    werks_preset_menue(ui, pre_r, id.with("preset"), e);
    if pfeil_knopf(ui, next_r, id.with("next"), "›", "Nächstes Patch-Preset") {
        preset_weiterschalten(e, 1);
    }

    // Zeile 2: Stimmenzahl + aktive Stimmen-LED
    let z2 = Rect::from_min_size(pos2(innen.left(), z1.bottom() + theme::abstand::S), vec2(innen.width(), theme::H_S));
    let st_lbl = Rect::from_min_size(z2.min, vec2(56.0, z2.height()));
    widgets::text_gekuerzt(&p, st_lbl, Align2::LEFT_CENTER, "Stimmen", theme::schrift(theme::FS_KLEIN), theme::t_2());

    let led_b = 64.0;
    let led_r = Rect::from_min_max(pos2(z2.right() - led_b, z2.top()), z2.max);
    let led_c = pos2(led_r.left() + 8.0, led_r.center().y);
    let led_col = if aktiv { theme::green() } else { theme::t_3() };
    p.circle_filled(led_c, 3.2, led_col);
    widgets::text_gekuerzt(
        &p,
        Rect::from_min_max(pos2(led_c.x + 7.0, led_r.top()), led_r.max),
        Align2::LEFT_CENTER,
        &format!("{stimmen_akt}/{}", e.stimmen.anzahl()),
        theme::schrift_medium(theme::FS_MIKRO),
        if aktiv { theme::t_hi() } else { theme::t_3() },
    );

    let seg_r = Rect::from_min_max(pos2(st_lbl.right() + theme::abstand::XS, z2.top()), pos2(led_r.left() - theme::abstand::S, z2.bottom()));
    stimmen_leiste(ui, seg_r, id.with("stimmen"), e);

    // Zeile 3 (unten): Master-Pegel + Stereo-Ausgangs-Meter + prominenter „Rack öffnen“-Button
    let z3 = Rect::from_min_max(pos2(innen.left(), z2.bottom() + theme::abstand::M), innen.max);
    let master_b = 140.0f32.min(z3.width() * 0.34);
    let master_r = Rect::from_min_size(pos2(z3.left(), z3.center().y - bedien::REGLER_H * 0.5), vec2(master_b, bedien::REGLER_H));
    if let Some(b) = modular_param::bereich(modular_param::MASTER_DB) {
        let ant = bedien::regler(
            ui,
            master_r,
            id.with("master"),
            &ReglerDaten {
                plugin_id: u.plugin_id,
                param_id: modular_param::MASTER_DB,
                name: "Master",
                hilfe: "Master-Pegel",
                bereich: b,
                modell: e.master_db,
                farbe: theme::akzent(),
                zweipolig: true,
                gedimmt: u.umgangen,
                ersatz: None,
            },
        );
        if let Some(neu) = ant.neu {
            e.master_db = neu;
        }
    }

    // Kompaktes Stereo-Ausgangsmeter in der Mitte
    let meter_x = master_r.right() + theme::abstand::M;
    let meter_b = 26.0;
    let meter_r = Rect::from_min_size(pos2(meter_x, z3.top() + 4.0), vec2(meter_b, (z3.height() - 8.0).max(28.0)));
    p.rect_filled(meter_r, theme::ecke_s(), theme::oled());
    p.rect_stroke(meter_r, theme::ecke_s(), theme::strich(ppp, theme::oled_ring()), StrokeKind::Inside);
    let m_in = meter_r.shrink(3.0);
    let m_w = (m_in.width() - 2.0) * 0.5;
    widgets::pegel_senkrecht(&p, Rect::from_min_size(m_in.min, vec2(m_w, m_in.height())), widgets::pegel_anteil(widgets::lin_zu_db(pl)), 0.0);
    widgets::pegel_senkrecht(&p, Rect::from_min_size(pos2(m_in.left() + m_w + 2.0, m_in.top()), vec2(m_w, m_in.height())), widgets::pegel_anteil(widgets::lin_zu_db(pr)), 0.0);

    // Prominenter „Rack öffnen“-Button rechts
    let btn_r = Rect::from_min_max(
        pos2(meter_r.right() + theme::abstand::M, z3.center().y - 18.0),
        pos2(z3.right(), z3.center().y + 18.0),
    );
    let open_resp = ui.interact(btn_r, id.with("open_rack"), Sense::click());
    open_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Eurorack-Fenster öffnen"));
    let bg = if open_resp.is_pointer_button_down_on() {
        theme::akzent()
    } else if open_resp.hovered() {
        theme::deckend(theme::akzent(), 0.34)
    } else {
        theme::deckend(theme::akzent(), 0.22)
    };
    p.rect_filled(btn_r, theme::ecke_m(), bg);
    p.rect_stroke(btn_r, theme::ecke_m(), theme::strich(ppp, theme::akzent()), StrokeKind::Inside);
    widgets::text_gekuerzt(
        &p,
        btn_r.shrink2(vec2(theme::abstand::S, 0.0)),
        Align2::CENTER_CENTER,
        "Rack öffnen",
        theme::schrift_semibold(theme::FS_TEXT),
        if open_resp.is_pointer_button_down_on() { theme::key_on_fg() } else { theme::t_hi() },
    );
    if open_resp.on_hover_text("Vollständiges Eurorack mit Patchkabeln & Modul-Browser öffnen").clicked() {
        oeffnen(ui.ctx(), u.plugin_id);
    }
}

// ---------------------------------------------------------------------------
// 2. Vollständiges Eurorack-Popout-Fenster (`GRUNDGROESSE = 1180 × 668 pt`)
// ---------------------------------------------------------------------------

/// Großes Eurorack-Fenster mit 1–2 Reihen, Modul-Browser, Preset-Browser, Stimmenzahl,
/// Kabel-Transparenz und hängenden Bezier-Patchkabeln.
pub fn fenster(ui: &mut Ui, e: &mut ModularEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-modular-fenster", u.plugin_id));
    let gesamt = ui.max_rect();
    let (_pl, _pr, stimmen_akt, aktiv) = live_werte(u, ui.ctx());

    let p = ui.painter().clone();
    p.rect_filled(gesamt, 0.0, theme::well());

    // 1. Eurorack-Werkzeugleiste oben
    let bar_h = 38.0;
    let bar_r = Rect::from_min_size(gesamt.min, vec2(gesamt.width(), bar_h));
    p.rect_filled(bar_r, 0.0, theme::head());
    widgets::linie_h(&p, bar_r.left(), bar_r.right(), bar_r.bottom(), theme::line());

    let cy = bar_r.center().y;
    let h = theme::H_M;
    let mut x = bar_r.left() + theme::abstand::M;

    // 2-Spalten-Preset-Browser + Vor/Zurück
    let prev_r = Rect::from_center_size(pos2(x + 11.0, cy), vec2(22.0, h));
    if pfeil_knopf(ui, prev_r, id.with("prev"), "‹", "Vorheriges Werks-Preset") {
        preset_weiterschalten(e, -1);
    }
    x = prev_r.right() + 2.0;

    let pre_b = 188.0;
    let pre_r = Rect::from_center_size(pos2(x + pre_b * 0.5, cy), vec2(pre_b, h));
    werks_preset_menue(ui, pre_r, id.with("preset"), e);
    x = pre_r.right() + 2.0;

    let next_r = Rect::from_center_size(pos2(x + 11.0, cy), vec2(22.0, h));
    if pfeil_knopf(ui, next_r, id.with("next"), "›", "Nächstes Werks-Preset") {
        preset_weiterschalten(e, 1);
    }
    x = next_r.right() + theme::abstand::M;

    bedien::trenner(ui, x, bar_r.top() + 8.0, bar_r.bottom() - 8.0);
    x += theme::abstand::M;

    // Stimmenzahl (Mono / 2 / 4 / 6 / 8)
    let st_b = 188.0;
    let st_r = Rect::from_center_size(pos2(x + st_b * 0.5, cy), vec2(st_b, h));
    stimmen_leiste(ui, st_r, id.with("stimmen"), e);
    x = st_r.right() + theme::abstand::M;

    // Kabel-Transparenz-Regler
    let kt_b = 118.0;
    let kt_r = Rect::from_center_size(pos2(x + kt_b * 0.5, cy), vec2(kt_b, h));
    kabel_transparenz_regler(ui, kt_r, id.with("kabel_alpha"), e);
    x = kt_r.right() + theme::abstand::M;

    // Rechte Seite: „+ Modul“, „Init Patch“ & Live-Info
    let mut rx = bar_r.right() - theme::abstand::M;

    let add_b = 92.0;
    let add_r = Rect::from_center_size(pos2(rx - add_b * 0.5, cy), vec2(add_b, h));
    modul_browser_knopf(ui, add_r, id.with("add_modul"), e);
    rx = add_r.left() - theme::abstand::S;

    let init_b = 80.0;
    let init_r = Rect::from_center_size(pos2(rx - init_b * 0.5, cy), vec2(init_b, h));
    if bedien::schalter(ui, init_r, id.with("init"), "Init Patch", "Auf sauberen Startpatch zurücksetzen", false).clicked() {
        preset_anwenden(e, "Init Patch");
    }
    rx = init_r.left() - theme::abstand::M;

    // Status-Anzeige (Module, Kabel, aktive Stimmen) falls Platz ist
    if rx - x > 110.0 {
        let info_r = Rect::from_min_max(pos2(x, bar_r.top()), pos2(rx, bar_r.bottom()));
        let status_txt = if aktiv {
            format!("● {stimmen_akt}/{} St · {} Mod · {} Kab", e.stimmen.anzahl(), e.module.len(), e.kabel.len())
        } else {
            format!("{} Module · {} Kabel", e.module.len(), e.kabel.len())
        };
        widgets::text_gekuerzt(
            &p,
            info_r,
            Align2::RIGHT_CENTER,
            &status_txt,
            theme::schrift_medium(theme::FS_MIKRO),
            if aktiv { theme::green() } else { theme::t_3() },
        );
    }

    // 2. Eurorack-Chassis (1–2 horizontale Reihen mit sauberem Scrollen)
    let rack_r = Rect::from_min_max(pos2(gesamt.left(), bar_r.bottom()), gesamt.max);
    let mut rack_ui = ui.new_child(egui::UiBuilder::new().max_rect(rack_r).id_salt(id.with("rack")));
    rack_ui.set_clip_rect(rack_r.intersect(ui.clip_rect()));

    let slot_liste = modul_slot_karte(e);
    let slot_von = |mid: u32| -> Option<usize> { slot_liste.iter().find(|&&(id_m, _)| id_m == mid).map(|&(_, s)| s) };

    let zug = kabel::laufender_zug(ui.ctx(), u.plugin_id);
    let naechste_farbe = ((e.naechste_kabel_id.saturating_sub(1)) as usize % MODULAR_KABEL_FARBEN) as u8;
    let mut buchsen_karte = BuchsenKarte::new();
    let mut ziel_hover: Option<BuchsenSchluessel> = None;
    let mut aktionen: Vec<ModulAktion> = Vec::new();

    let r0_ids = e.reihe_module(0);
    let r1_ids = e.reihe_module(1);
    let anzahl_reihen = if r1_ids.is_empty() { 1usize } else { 2usize };

    let kabel_kopie = e.kabel.clone();

    ScrollArea::both()
        .id_salt(id.with("scroll"))
        .auto_shrink([false, false])
        .show(&mut rack_ui, |ui| {
            let verfuegbar_b = (rack_r.width() - theme::abstand::L).max(600.0);
            let schiene_h = 10.0;
            let modul_gap = 3.0;
            let zeilen_gap = 12.0;

            for reihe_idx in 0..anzahl_reihen {
                let ids = if reihe_idx == 0 { &r0_ids } else { &r1_ids };
                let inhalt_b: f32 = ids
                    .iter()
                    .filter_map(|&mid| e.modul(mid).map(|m| modul_breite(m.art) + modul_gap))
                    .sum::<f32>()
                    + theme::abstand::M * 2.0;
                let zeilen_b = inhalt_b.max(verfuegbar_b);
                let zeilen_h = MODUL_HOEHE + schiene_h * 2.0;

                let (zeile_r, _) = ui.allocate_exact_size(vec2(zeilen_b, zeilen_h), Sense::hover());
                let zp = ui.painter().clone();
                zp.rect_filled(zeile_r, theme::ecke_m(), theme::rack_well());

                // Obere & untere Eurorack-Aluschiene
                eurorack_schiene(&zp, Rect::from_min_size(zeile_r.min, vec2(zeile_r.width(), schiene_h)));
                eurorack_schiene(
                    &zp,
                    Rect::from_min_size(pos2(zeile_r.left(), zeile_r.bottom() - schiene_h), vec2(zeile_r.width(), schiene_h)),
                );

                // Module dieser Reihe links nach rechts zeichnen
                let mut mx = zeile_r.left() + theme::abstand::M;
                let my = zeile_r.top() + schiene_h;
                let anz_r = ids.len();
                for (pos_i, &mid) in ids.iter().enumerate() {
                    let Some(m) = e.modul_mut(mid) else { continue };
                    let mb = modul_breite(m.art);
                    let mr = Rect::from_min_size(pos2(mx, my), vec2(mb, MODUL_HOEHE));
                    modul_zeichnen(
                        ui,
                        mr,
                        id.with(("mod", mid)),
                        m,
                        slot_von(mid),
                        pos_i > 0,
                        pos_i + 1 < anz_r,
                        &kabel_kopie,
                        naechste_farbe,
                        u,
                        zug.as_ref(),
                        &mut buchsen_karte,
                        &mut ziel_hover,
                        &mut aktionen,
                    );
                    mx += mb + modul_gap;
                }

                // Falls Reihe leer ist: dezenter Hinweis
                if ids.is_empty() {
                    zp.text(
                        zeile_r.center(),
                        Align2::CENTER_CENTER,
                        "Leeres Rack — klicke oben auf „+ Modul“",
                        theme::schrift(theme::FS_TEXT),
                        theme::t_3(),
                    );
                }

                if reihe_idx + 1 < anzahl_reihen {
                    ui.add_space(zeilen_gap);
                }
            }

            // Alle hängenden Bezier-Patchkabel über die Frontplatten zeichnen (blockieren keine Klicks!)
            let maus = ui.input(|i| i.pointer.hover_pos());
            let kabel_p = ui.painter().clone().with_clip_rect(rack_r.intersect(ui.clip_rect()));
            kabel::alle_kabel_zeichnen(
                &kabel_p,
                &kabel_kopie,
                &buchsen_karte,
                e.kabel_transparenz as f32,
                zug.as_ref(),
                maus,
                ziel_hover,
            );
        });

    // 3. Kabel-Ziehen abschließen, wenn Primärtaste losgelassen wird
    if let Some(akt_zug) = zug {
        let losgelassen = ui.input(|i| !i.pointer.primary_down());
        if losgelassen {
            if let Some(ziel) = ziel_hover {
                aktionen.push(ModulAktion::ZugLoslassen(ziel));
            } else {
                kabel::zug_setzen(ui.ctx(), u.plugin_id, None);
            }
        }
        // Während des Ziehens sicherstellen, dass das Vorschaukabel flüssig folgt
        if ui.input(|i| i.pointer.is_moving()) {
            ui.ctx().request_repaint();
        }
        // Ziel-Verbindung auswerten
        if let Some(ModulAktion::ZugLoslassen(ziel)) = aktionen.iter().copied().find(|a| matches!(a, ModulAktion::ZugLoslassen(_))) {
            if kabel::verbinden_aus_zug(e, akt_zug.start, ziel) {
                e.preset_name.clear();
            }
            kabel::zug_setzen(ui.ctx(), u.plugin_id, None);
        }
    }

    // 4. Gesammelte Modul- & Buchsen-Aktionen auf das Modell anwenden
    for a in aktionen {
        match a {
            ModulAktion::Verschieben(mid, schritt) => {
                if e.modul_verschieben(mid, schritt) {
                    e.preset_name.clear();
                }
            }
            ModulAktion::ReiheWechseln(mid, r) => {
                if e.modul_reihe_wechseln(mid, r) {
                    e.preset_name.clear();
                }
            }
            ModulAktion::Entfernen(mid) => {
                if e.modul_entfernen(mid) {
                    e.preset_name.clear();
                }
            }
            ModulAktion::BuchseTrennenLetztes(mid, ist_aus, port) => {
                if e.buchse_trennen_letztes(mid, ist_aus, port) {
                    e.preset_name.clear();
                }
            }
            ModulAktion::BuchseTrennenAlle(mid, ist_aus, port) => {
                if e.buchse_alle_trennen(mid, ist_aus, port) > 0 {
                    e.preset_name.clear();
                }
            }
            ModulAktion::ZugStart(start, farbe) => {
                kabel::zug_setzen(ui.ctx(), u.plugin_id, Some(KabelZiehZustand { start, farbe }));
            }
            ModulAktion::ZugLoslassen(_) => {}
        }
    }
}
