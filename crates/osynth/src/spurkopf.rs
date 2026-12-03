//! Spurkopf links neben der Spur (Version F, `.th`): Farbbalken, Name, Instrument, Ausgang,
//! M/S/R, Pan-Regler, Mini-Fader mit Pegel und dB-Wert.
//!
//! Bedienung:
//! * M S R I: I (Mithören) nur auf Audiospuren.
//! * Klick auf freie Fläche: die zurückgegebene `Response` meldet `clicked()` (Auswahl macht
//!   der Aufrufer).
//! * Doppelklick auf den Namen: umbenennen. Rechtsklick auf den Farbbalken: Farbe.
//! * Klick auf „→ Bus“: Ausgang wählen.
//! * Automationsmodus (OSY-21): kleines Auswahlfeld rechts in der zweiten Zeile (Aus, Read,
//!   Touch, Latch, Write). Pan, Fader und M zeigen bei Read den Wert der Kurve.
//! * Pan: senkrecht ziehen, Doppelklick/Strg-Klick = Mitte. Fader: waagerecht ziehen
//!   (Umschalt fein), Mausrad, Doppelklick/Strg-Klick = 0 dB.
use crate::mixer;
use crate::theme;
use crate::widgets::{self, ReglerStil, Schalter};
use eframe::egui::{self, Align2, Id, Rect, Sense, pos2, vec2};
use osynth_modell::{Ausgang, Bus, Spur, SpurArt};

/// Kurzname eines Busses für den Spurkopf: „Drums Bus“ → „Drums“ (wie in F).
pub fn bus_kurzname(name: &str) -> &str {
    name.strip_suffix(" Bus").filter(|s| !s.is_empty()).unwrap_or(name)
}

/// Name des Instruments einer Spur (erstes Instrument der Kette), sonst `None`.
pub fn instrument_name(spur: &Spur) -> Option<&str> {
    // OSY-26: ohne Plugin-Instrument spielt das eingebaute Drum-Kit, wenn die Spur eins hat
    spur.kanal.geraete.iter().find(|p| p.instrument).map(|p| p.name.as_str()).or(spur.drumkit_aktiv().map(|_| "Drum-Kit"))
}

/// Zusatzkontext für Ordner-Spuren, deren Kinder und den Hide-Modus (OSY-31, OSY-225).
#[derive(Clone, Copy, Default)]
pub struct OrdnerKontext<'a> {
    /// Anzahl direkter Kinder, wenn diese Spur eine Ordner-Spur ist
    pub kinder: usize,
    /// Übergeordneter Ordner: `(Name, Farbe, ist_summen_stapel)`
    pub eltern: Option<(&'a str, u8, bool)>,
    /// `H`-Schalter im Spurkopf einblenden (sobald Hide-Modus sichtbar/aktiv ist, OSY-225)
    pub zeige_verstecken: bool,
}

/// Kleines Vektor-Aufklappdreieck (Inter enthält keine Dreiecks-Glyphen).
fn klapp_dreieck(p: &egui::Painter, mitte: egui::Pos2, offen: bool, farbe: egui::Color32) {
    let pts = if offen {
        vec![pos2(mitte.x - 4.0, mitte.y - 2.5), pos2(mitte.x + 4.0, mitte.y - 2.5), pos2(mitte.x, mitte.y + 3.5)]
    } else {
        vec![pos2(mitte.x - 2.5, mitte.y - 4.0), pos2(mitte.x + 3.5, mitte.y), pos2(mitte.x - 2.5, mitte.y + 4.0)]
    };
    p.add(egui::Shape::convex_polygon(pts, farbe, egui::Stroke::NONE));
}

pub fn spurkopf(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    spur: &mut Spur,
    busse: &[Bus],
    status: &osynth_engine::Status,
    ausgewaehlt: bool,
) -> egui::Response {
    spurkopf_mit_ordner(ui, rect, spur, busse, status, ausgewaehlt, OrdnerKontext::default()).0
}

/// Wie [`spurkopf`], dazu: Lag der Druckpunkt der Maus auf einem Bedienelement (M S R I,
/// Ausgang, Pan, Fader, Namensfeld)? Dann ist ein Ziehen auf dem Kopf kein Verschieben der
/// Spur (OSY-8).
pub fn spurkopf_mit_griff(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    spur: &mut Spur,
    busse: &[Bus],
    status: &osynth_engine::Status,
    ausgewaehlt: bool,
) -> (egui::Response, bool) {
    spurkopf_mit_ordner(ui, rect, spur, busse, status, ausgewaehlt, OrdnerKontext::default())
}

/// Vollständiger Spurkopf inkl. Ordner-/Summen-Stapel-Darstellung und Einrückung für Kinder (OSY-31).
pub fn spurkopf_mit_ordner(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    spur: &mut Spur,
    busse: &[Bus],
    status: &osynth_engine::Status,
    ausgewaehlt: bool,
    ordner_ctx: OrdnerKontext<'_>,
) -> (egui::Response, bool) {
    let mut bedien: Vec<Rect> = Vec::new();
    let id = Id::unique(("spurkopf", spur.id.as_str()));
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let painter = ui.painter_at(rect);

    let ist_ordner = spur.ist_ordner();
    let ist_ordner_stapel = spur.ist_ordner_stapel();
    let ist_summen_stapel = spur.ist_summen_stapel();
    let ist_eingefroren = spur.ist_eingefroren();

    // Fläche, Einrückung (bei Kindern), Farbbalken, untere Linie
    let bg = if ausgewaehlt {
        widgets::kopf_aktiv()
    } else if ist_ordner {
        theme::ordner_kopf()
    } else {
        theme::panel()
    };
    painter.rect_filled(rect, 0.0, bg);
    let farbe = theme::spurfarbe(spur.farbe);
    let lb = widgets::linienbreite(ui.pixels_per_point());
    let unten = widgets::linie_lage(rect.bottom() - lb / 2.0, ui.pixels_per_point());
    let einzug = if let Some((_, eltern_farbe, _)) = ordner_ctx.eltern {
        let ef = theme::spurfarbe(eltern_farbe);
        painter.rect_filled(Rect::from_x_y_ranges(rect.left()..=rect.left() + 3.0, rect.top()..=rect.bottom()), 0.0, ef.gamma_multiply(0.7));
        painter.rect_filled(
            Rect::from_x_y_ranges(rect.left() + 3.0..=rect.left() + theme::abstand::L, rect.top()..=rect.bottom()),
            0.0,
            theme::ordner_einzug(),
        );
        theme::abstand::L
    } else {
        0.0
    };
    let balken = Rect::from_x_y_ranges(rect.left() + einzug..=rect.left() + einzug + theme::abstand::XS, rect.top()..=rect.bottom());
    painter.rect_filled(balken, 0.0, farbe);
    if ist_eingefroren {
        let eis = Rect::from_x_y_ranges(balken.right()..=balken.right() + theme::abstand::XXS, rect.top()..=rect.bottom());
        painter.rect_filled(eis, 0.0, theme::eis());
    }
    widgets::linie_h(&painter, rect.left(), rect.right(), unten, theme::line());

    let innen_l = rect.left() + einzug + theme::abstand::XS + theme::abstand::L;
    let innen_r = rect.right() - theme::abstand::L;
    // zwei Zeilen (H_XS + M + H_XS = 44) senkrecht mittig
    let oben = (rect.top() + (rect.height() - lb - (2.0 * theme::H_XS + theme::abstand::M)) / 2.0).round();
    let z1 = oben + theme::H_XS / 2.0;
    let z2 = oben + theme::H_XS + theme::abstand::M + theme::H_XS / 2.0;

    // --- Zeile 1: M S R rechts (Ordner- und eingefrorene Spuren haben M/S, aber kein R/I)
    let kompakt = theme::vorschlag("spurkopf-kompakt");
    let knopf = vec2(if kompakt { 20.0 } else { theme::H_S }, theme::H_XS);
    let knopf_gap = if kompakt { theme::abstand::XS } else { theme::abstand::M };
    let i_x = innen_r - knopf.x;
    let r_x = i_x - knopf_gap - knopf.x;
    let s_x = r_x - knopf_gap - knopf.x;
    let m_x = s_x - knopf_gap - knopf.x;
    let h_x = m_x - knopf_gap - knopf.x;
    let kr = |x: f32| Rect::from_min_size(pos2(x, z1 - knopf.y / 2.0), knopf);
    bedien.extend([kr(m_x), kr(s_x)]);
    if ordner_ctx.zeige_verstecken {
        bedien.push(kr(h_x));
    }
    if !ist_ordner && !ist_eingefroren {
        bedien.extend([kr(r_x), kr(i_x)]);
    }
    // OSY-225: H-Knopf zum Verstecken im Arrangement (erscheint im Hide-Modus wie in Logic)
    if ordner_ctx.zeige_verstecken {
        let h_label = format!("Spur verstecken: {}", spur.name);
        let hr = widgets::schalter(ui, kr(h_x), id.with("h"), Schalter::Verstecken, spur.versteckt);
        hr.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, spur.versteckt, &h_label));
        if hr.on_hover_text("Spur im Arrangement verstecken (H)").clicked() {
            spur.versteckt = !spur.versteckt;
        }
    }
    // Automation (OSY-21): Regler zeigen bei Read den Kurvenwert und melden, wenn sie bewegt werden
    let stumm = crate::automation::regler::zeigen_stumm(ui.ctx(), &spur.id, spur.kanal.stumm);
    if widgets::schalter(ui, kr(m_x), id.with("m"), Schalter::Stumm, stumm).clicked() {
        spur.kanal.stumm = !stumm;
        crate::automation::regler::stumm_geklickt(ui.ctx(), &spur.id, !stumm);
    }
    if widgets::schalter(ui, kr(s_x), id.with("s"), Schalter::Solo, spur.kanal.solo).clicked() {
        spur.kanal.solo = !spur.kanal.solo;
    }
    if !ist_ordner && !ist_eingefroren {
        if widgets::schalter(ui, kr(r_x), id.with("r"), Schalter::Aufnahme, spur.aufnahme).clicked() {
            spur.aufnahme = !spur.aufnahme;
        }
        if spur.art == SpurArt::Audio
            && widgets::schalter(ui, kr(i_x), id.with("i"), Schalter::Mithoeren, spur.mithoeren)
                .on_hover_text("Eingang mithören")
                .clicked()
        {
            spur.mithoeren = !spur.mithoeren;
        }
    }

    // --- Zeile 1: Aufklapp-Knopf (bei Ordnern), Name, Badge / Instrument, Ausgang
    let text_ende = (if ordner_ctx.zeige_verstecken { h_x } else { m_x }) - theme::abstand::M;
    let mut x = innen_l;
    if let Some(info) = spur.ordner.as_mut() {
        let kl_r = Rect::from_center_size(pos2(x + 7.0, z1), vec2(theme::H_XS, theme::H_XS));
        let label = if info.eingeklappt { "Ordner aufklappen" } else { "Ordner einklappen" };
        let kr = ui.interact(kl_r, id.with("ordner-klapp"), Sense::click());
        kr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let (kbg, kfg) = theme::knopf_farben(theme::Knopf::Still, theme::Zustand::von(&kr));
        if let Some(kbg) = kbg {
            painter.rect_filled(kl_r, theme::ecke_m(), kbg);
        }
        klapp_dreieck(&painter, kl_r.center(), !info.eingeklappt, if kr.hovered() { kfg } else { theme::t() });
        if kr.on_hover_text(label).clicked() {
            info.eingeklappt = !info.eingeklappt;
        }
        bedien.push(kl_r);
        x = kl_r.right() + theme::abstand::XS;
    }
    let name_id = id.with("name");
    let name_font = theme::schrift_semibold(theme::FS_BASIS);
    let name_b = widgets::textbreite(ui, &spur.name, name_font.clone()).min((text_ende - x).max(0.0));
    let name_rect = Rect::from_x_y_ranges(x..=x + name_b.max(40.0), (z1 - 10.0)..=(z1 + 10.0));
    let bearbeitet = widgets::umbenennen_feld(
        ui,
        Rect::from_x_y_ranges(x - theme::abstand::XS..=(text_ende).max(x + 80.0), (z1 - theme::H_S / 2.0)..=(z1 + theme::H_S / 2.0)),
        name_id,
        &mut spur.name,
        name_font.clone(),
    );
    if bearbeitet {
        bedien.push(Rect::from_x_y_ranges(x - theme::abstand::XS..=(text_ende).max(x + 80.0), (z1 - theme::H_S / 2.0)..=(z1 + theme::H_S / 2.0)));
    } else {
        let w = widgets::text_gekuerzt(
            &painter,
            Rect::from_x_y_ranges(x..=text_ende, z1 - 10.0..=z1 + 10.0),
            Align2::LEFT_CENTER,
            &spur.name,
            name_font,
            theme::t_hi(),
        );
        x += w + theme::abstand::M;
        if let Some(ef) = &spur.eingefroren {
            let badge = if ef.mit_effekten { "Eingefroren" } else { "Eingefr. · Inst." };
            let bb = widgets::textbreite(ui, badge, theme::schrift_semibold(theme::FS_KLEIN)) + 2.0 * theme::abstand::S;
            if x + bb <= text_ende {
                let br = crate::malen::abzeichen(&painter, pos2(x, z1), Align2::LEFT_CENTER, badge, theme::deckend(theme::eis(), 0.18), theme::eis());
                x = br.right() + theme::abstand::S;
            }
        }
        if ist_ordner {
            let badge = if ist_summen_stapel {
                format!("Summen · {}", ordner_ctx.kinder)
            } else {
                format!("Ordner · {}", ordner_ctx.kinder)
            };
            let bb = widgets::textbreite(ui, &badge, theme::schrift_semibold(theme::FS_KLEIN)) + 2.0 * theme::abstand::S;
            if x + bb <= text_ende {
                let (bg_b, fg_b) = if ist_summen_stapel {
                    (theme::deckend(theme::amber(), 0.18), theme::amber())
                } else {
                    (theme::ctl(), theme::t_2())
                };
                let br = crate::malen::abzeichen(&painter, pos2(x, z1), Align2::LEFT_CENTER, &badge, bg_b, fg_b);
                x = br.right() + theme::abstand::S;
            }
        } else if let Some(instr) = crate::werkskit::instrument_text(spur)
            && x + 30.0 < text_ende
        {
            let w = widgets::text_gekuerzt(
                &painter,
                Rect::from_x_y_ranges(x..=text_ende, z1 - 10.0..=z1 + 10.0),
                Align2::LEFT_CENTER,
                &instr,
                theme::schrift(theme::FS_TEXT),
                theme::t_2(),
            );
            x += w + theme::abstand::M;
        }
        // Ausgangsanzeige: Summen-Stapel-Kinder zeigen „→ <Stapel>“, sonst wie bisher Bus-Ausgang
        if let Some((eltern_name, _, true)) = ordner_ctx.eltern {
            if x + 30.0 < text_ende {
                widgets::icon(&painter, Rect::from_min_size(pos2(x, z1 - theme::ICON_S / 2.0), vec2(theme::ICON_S, theme::ICON_S)), widgets::Icon::NachRechts, theme::t_3());
                let _ = widgets::text_gekuerzt(
                    &painter,
                    Rect::from_x_y_ranges(x + theme::ICON_S + theme::abstand::XS..=text_ende, z1 - 10.0..=z1 + 10.0),
                    Align2::LEFT_CENTER,
                    eltern_name,
                    theme::schrift(theme::FS_TEXT),
                    theme::t_3(),
                );
            }
        } else if !ist_ordner_stapel
            && let Ausgang::Bus(bus_id) = &spur.kanal.ausgang
        {
            let ziel = busse.iter().find(|b| &b.id == bus_id).map(|b| bus_kurzname(&b.name)).unwrap_or("?");
            if x + 30.0 < text_ende {
                let text_l = x + theme::ICON_S + theme::abstand::XS;
                let max_w = (text_ende - text_l).max(0.0);
                let tw = widgets::textbreite(ui, ziel, theme::schrift(theme::FS_TEXT)).min(max_w);
                let rr = Rect::from_x_y_ranges(x..=(text_l + tw).min(text_ende), z1 - theme::H_XS / 2.0..=z1 + theme::H_XS / 2.0);
                let route = ui.interact(rr, id.with("ausgang"), Sense::click());
                bedien.push(rr);
                let rf = if route.hovered() { theme::t() } else { theme::t_3() };
                // Pfeil gezeichnet: „→“ fehlt in den Inter-Schnitten
                widgets::icon(&painter, Rect::from_min_size(pos2(x, z1 - theme::ICON_S / 2.0), vec2(theme::ICON_S, theme::ICON_S)), widgets::Icon::NachRechts, rf);
                let _ = widgets::text_gekuerzt(
                    &painter,
                    Rect::from_x_y_ranges(text_l..=text_ende, z1 - 10.0..=z1 + 10.0),
                    Align2::LEFT_CENTER,
                    ziel,
                    theme::schrift(theme::FS_TEXT),
                    rf,
                );
                if route.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                egui::Popup::menu(&route).frame(crate::malen::menue_rahmen()).gap(theme::abstand::XS).show(|ui| {
                    mixer::ausgang_menue(ui, &mut spur.kanal.ausgang, busse, &|_| true);
                });
            }
        }
    }
    if resp.double_clicked() && resp.interact_pointer_pos().is_some_and(|p| name_rect.contains(p)) {
        widgets::umbenennen_starten(ui.ctx(), name_id, &spur.name);
    }

    // Farbe: Rechtsklick auf den Balken
    let balken_klick = ui.interact(balken.expand2(vec2(theme::abstand::XS, 0.0)), id.with("farbe"), Sense::click());
    egui::Popup::context_menu(&balken_klick).frame(crate::malen::menue_rahmen()).show(|ui| {
        ui.set_min_width(220.0);
        crate::malen::menue_titel(ui, "Spurfarbe");
        ui.horizontal(|ui| {
            ui.add_space(theme::abstand::S);
            if let Some(f) = widgets::farbwahl(ui, spur.farbe) {
                spur.farbe = f;
                ui.close();
            }
        });
        crate::malen::menue_trenner(ui);
        if crate::malen::menue_eintrag(ui, "Umbenennen", "", true).clicked() {
            widgets::umbenennen_starten(ui.ctx(), name_id, &spur.name);
            ui.close();
        }
    });

    // --- Zeile 2: Ordner-Stapel zeigt kompakten Hinweis; Summen-Stapel & Spuren zeigen Pan, Mini-Fader, dB & Automation
    if ist_ordner_stapel {
        widgets::text_gekuerzt(
            &painter,
            Rect::from_x_y_ranges(innen_l..=innen_r, (z2 - theme::H_XS / 2.0)..=(z2 + theme::H_XS / 2.0)),
            Align2::LEFT_CENTER,
            "Ordner-Stapel · Stumm & Solo gemeinsam",
            theme::schrift(theme::FS_NEBEN),
            theme::t_3(),
        );
    } else {
        let pan_rect = Rect::from_x_y_ranges(innen_l..=innen_l + 52.0, (z2 - theme::H_XS / 2.0)..=(z2 + theme::H_XS / 2.0));
        let knopf_rect = Rect::from_min_size(pos2(innen_l, z2 - theme::H_XS / 2.0), vec2(theme::H_XS, theme::H_XS));
        use crate::automation::regler;
        use osynth_modell::AutomationsZiel;
        let pan_gezeigt = regler::zeigen(ui.ctx(), &spur.id, &AutomationsZiel::Pan, spur.kanal.pan);
        let mut pan = pan_gezeigt;
        let mut v = widgets::pan_zu_regler(pan);
        let pan_resp =
            widgets::regler(ui, pan_rect, knopf_rect.center(), id.with("pan"), &mut v, 0.5, &ReglerStil::spurkopf());
        bedien.push(pan_resp.interact_rect);
        if pan_resp.changed() {
            pan = widgets::regler_zu_pan(v);
        }
        regler::bedient(ui.ctx(), &pan_resp, &spur.id, &AutomationsZiel::Pan, pan_gezeigt, pan, &mut spur.kanal.pan);
        painter.text(
            pos2(knopf_rect.right() + theme::abstand::S, z2),
            Align2::LEFT_CENTER,
            widgets::pan_text(pan),
            theme::schrift(theme::FS_NEBEN),
            theme::t_3(),
        );

        // Automationsmodus als kleines Auswahlfeld ganz rechts (Entscheidung 36)
        let modus_rect = Rect::from_x_y_ranges((innen_r - crate::automation::MODUSFELD_B)..=innen_r, (z2 - theme::H_XS / 2.0)..=(z2 + theme::H_XS / 2.0));
        crate::automation::modusfeld(ui, modus_rect, id.with("automation"), &mut spur.kanal.automation.modus);
        bedien.push(modus_rect);
        let innen_r = modus_rect.left() - theme::abstand::M;

        let hf_l = innen_l + 52.0 + theme::abstand::M;
        let hf_r = innen_r - 52.0 - theme::abstand::M;
        let pegel = widgets::pegel_lesen(ui.ctx(), status, &spur.id);
        let db_gezeigt = regler::zeigen(ui.ctx(), &spur.id, &AutomationsZiel::Lautstaerke, spur.kanal.lautstaerke_db);
        let mut db = db_gezeigt;
        if hf_r > hf_l + 20.0 {
            let hf = Rect::from_x_y_ranges(hf_l..=hf_r, (z2 - 6.0)..=(z2 + 6.0));
            let f = widgets::fader_waagerecht(ui, hf, id.with("fader"), &mut db, pegel.mono());
            regler::bedient(ui.ctx(), &f, &spur.id, &AutomationsZiel::Lautstaerke, db_gezeigt, db, &mut spur.kanal.lautstaerke_db);
            bedien.push(f.interact_rect);
        }
        painter.text(
            pos2(innen_r, z2),
            Align2::RIGHT_CENTER,
            widgets::db_text(db),
            theme::schrift(theme::FS_NEBEN),
            theme::t_2(),
        );
    }
    let druck = ui.input(|i| i.pointer.press_origin());
    let auf_bedienung = druck.is_some_and(|d| bedien.iter().any(|r| r.contains(d)));
    (resp, auf_bedienung)
}

/// Spurkopf für Busse und Master im Arrangement (OSY-64, zum Automatisieren).
/// Einheitliche Geometrie mit [`spurkopf_mit_ordner`], ohne R/I, mit Bus-/Return-/Master-Badge.
#[allow(clippy::too_many_arguments)]
pub fn kanalkopf(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    kanal_id: &str,
    name: &str,
    badge: &str,
    farbe_index: Option<u8>,
    kanal: &mut osynth_modell::Kanal,
    status: &osynth_engine::Status,
    ausgewaehlt: bool,
    ist_master: bool,
) -> egui::Response {
    let id = Id::unique(("kanalkopf", kanal_id));
    let resp = ui.interact(rect, id, Sense::click());
    let painter = ui.painter_at(rect);

    let bg = if ausgewaehlt {
        widgets::kopf_aktiv()
    } else if ist_master {
        widgets::zug_master()
    } else {
        widgets::zug_bus()
    };
    painter.rect_filled(rect, 0.0, bg);
    let lb = widgets::linienbreite(ui.pixels_per_point());
    let unten = widgets::linie_lage(rect.bottom() - lb / 2.0, ui.pixels_per_point());
    let balken_farbe = farbe_index.map(theme::spurfarbe).unwrap_or(theme::t_3());
    let balken = Rect::from_x_y_ranges(rect.left()..=rect.left() + 4.0, rect.top()..=rect.bottom());
    painter.rect_filled(balken, 0.0, balken_farbe);
    widgets::linie_h(&painter, rect.left(), rect.right(), unten, theme::line());

    let innen_l = rect.left() + theme::abstand::XS + theme::abstand::L;
    let innen_r = rect.right() - theme::abstand::L;
    let oben = (rect.top() + (rect.height() - lb - (2.0 * theme::H_XS + theme::abstand::M)) / 2.0).round();
    let z1 = oben + theme::H_XS / 2.0;
    let z2 = oben + theme::H_XS + theme::abstand::M + theme::H_XS / 2.0;

    // --- Zeile 1: M / S rechts (Master nur M)
    let kompakt = theme::vorschlag("spurkopf-kompakt");
    let knopf = vec2(if kompakt { 20.0 } else { theme::H_S }, theme::H_XS);
    let knopf_gap = if kompakt { theme::abstand::XS } else { theme::abstand::M };
    let i_x = innen_r - knopf.x;
    let r_x = i_x - knopf_gap - knopf.x;
    let s_x = r_x - knopf_gap - knopf.x;
    let m_x = s_x - knopf_gap - knopf.x;
    let kr = |x: f32| Rect::from_min_size(pos2(x, z1 - knopf.y / 2.0), knopf);
    let stumm = crate::automation::regler::zeigen_stumm(ui.ctx(), kanal_id, kanal.stumm);
    if widgets::schalter(ui, kr(m_x), id.with("m"), Schalter::Stumm, stumm).clicked() {
        kanal.stumm = !stumm;
        crate::automation::regler::stumm_geklickt(ui.ctx(), kanal_id, !stumm);
    }
    if !ist_master && widgets::schalter(ui, kr(s_x), id.with("s"), Schalter::Solo, kanal.solo).clicked() {
        kanal.solo = !kanal.solo;
    }

    // --- Zeile 1: Name + Badge („Bus“ / „Return“ / „Master“)
    let text_ende = m_x - theme::abstand::M;
    let mut x = innen_l;
    let w = widgets::text_gekuerzt(
        &painter,
        Rect::from_x_y_ranges(x..=text_ende, z1 - 10.0..=z1 + 10.0),
        Align2::LEFT_CENTER,
        name,
        theme::schrift_semibold(theme::FS_BASIS),
        theme::t_hi(),
    );
    x += w + theme::abstand::M;
    let bb = widgets::textbreite(ui, badge, theme::schrift_semibold(theme::FS_KLEIN)) + 2.0 * theme::abstand::S;
    if x + bb <= text_ende {
        let (bg_b, fg_b) = if ist_master {
            (theme::ctl_hi(), theme::t_hi())
        } else {
            (theme::ctl(), theme::t_2())
        };
        crate::malen::abzeichen(&painter, pos2(x, z1), Align2::LEFT_CENTER, badge, bg_b, fg_b);
    }

    // --- Zeile 2: Pan, Mini-Fader, dB & Automationsmodus
    use crate::automation::regler;
    use osynth_modell::AutomationsZiel;
    let pan_rect = Rect::from_x_y_ranges(innen_l..=innen_l + 52.0, (z2 - theme::H_XS / 2.0)..=(z2 + theme::H_XS / 2.0));
    let knopf_rect = Rect::from_min_size(pos2(innen_l, z2 - theme::H_XS / 2.0), vec2(theme::H_XS, theme::H_XS));
    let pan_gezeigt = regler::zeigen(ui.ctx(), kanal_id, &AutomationsZiel::Pan, kanal.pan);
    let mut pan = pan_gezeigt;
    let mut v = widgets::pan_zu_regler(pan);
    let pan_resp = widgets::regler(ui, pan_rect, knopf_rect.center(), id.with("pan"), &mut v, 0.5, &ReglerStil::spurkopf());
    if pan_resp.changed() {
        pan = widgets::regler_zu_pan(v);
    }
    regler::bedient(ui.ctx(), &pan_resp, kanal_id, &AutomationsZiel::Pan, pan_gezeigt, pan, &mut kanal.pan);
    painter.text(pos2(knopf_rect.right() + theme::abstand::S, z2), Align2::LEFT_CENTER, widgets::pan_text(pan), theme::schrift(theme::FS_NEBEN), theme::t_3());

    let modus_rect = Rect::from_x_y_ranges((innen_r - crate::automation::MODUSFELD_B)..=innen_r, (z2 - theme::H_XS / 2.0)..=(z2 + theme::H_XS / 2.0));
    crate::automation::modusfeld(ui, modus_rect, id.with("automation"), &mut kanal.automation.modus);
    let innen_r = modus_rect.left() - theme::abstand::M;

    let hf_l = innen_l + 52.0 + theme::abstand::M;
    let hf_r = innen_r - 52.0 - theme::abstand::M;
    let pegel = widgets::pegel_lesen(ui.ctx(), status, kanal_id);
    let db_gezeigt = regler::zeigen(ui.ctx(), kanal_id, &AutomationsZiel::Lautstaerke, kanal.lautstaerke_db);
    let mut db = db_gezeigt;
    if hf_r > hf_l + 20.0 {
        let hf = Rect::from_x_y_ranges(hf_l..=hf_r, (z2 - 6.0)..=(z2 + 6.0));
        let f = widgets::fader_waagerecht(ui, hf, id.with("fader"), &mut db, pegel.mono());
        regler::bedient(ui.ctx(), &f, kanal_id, &AutomationsZiel::Lautstaerke, db_gezeigt, db, &mut kanal.lautstaerke_db);
    }
    painter.text(pos2(innen_r, z2), Align2::RIGHT_CENTER, widgets::db_text(db), theme::schrift(theme::FS_NEBEN), theme::t_2());
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kurzname() {
        assert_eq!(bus_kurzname("Drums Bus"), "Drums");
        assert_eq!(bus_kurzname("Hall Return"), "Hall Return");
        assert_eq!(bus_kurzname(" Bus"), " Bus");
    }
}
