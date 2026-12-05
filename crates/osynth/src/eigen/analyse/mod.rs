//! Oberfläche von **OSYNTH Analyse** (`OSY-111`) im OSYNTH-A-Linie- / 5×7-Dot-Matrix-Stil
//! (`Nacht-Alu` + `Alu-Hell`, strenger **0-Hz-Idle**).
//!
//! Vereint alle 5 modularen Visualisierungs- & Metering-Ansichten in einem einzigen Plugin:
//! 1. **Spektrum & Mid/Side** (SPAN-/Dan-Worrall-Stil mit `Side > Mid`-Rot-Markierung & Cursor-Delta)
//! 2. **Goniometer / Vectorscope** (Raute & Halbkreis Polar, pro Slot wählbar + Korrelation + Balance)
//! 3. **Loudness Meter** (EBU R128 / ITU-R BS.1770-4, 4× True Peak, 60-s-Verlauf, Ziel-Linie)
//! 4. **Spektrogramm** (logarithmische Zeit-Frequenz-Heatmap mit OSYNTH-Farbskala)
//! 5. **Oszilloskop** (Tempo-Sync, Trigger & Freilauf, L/R & Mid/Side, Zoom & Freeze)
//!
//! Jedes Modul lässt sich per 1-Klick-Vollbild (`1×1`) auf die gesamte Fläche vergrößern und wieder
//! zurück in das gewählte Kombi-Layout (`1×1`, `2×1`, `1×2`, `1+2`, `2×2`) schalten — sowohl im
//! Popout-Fenster als auch direkt inline im Geräte-Rack (`Schmal` / `Breit` / `Extra-Breit`).
pub mod goniometer;
pub mod lautheit;
pub mod oszilloskop;
pub mod spektrogramm;
pub mod spektrum;
pub mod zustand;

use super::Umfeld;
use super::bedien;
use crate::dotmatrix::{self, LedFarbe};
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_modell::analyse::{
    ANALYSE_WERKS_GRUPPEN, ANALYSE_WERKS_PRESETS, AnalyseAbhoeren, AnalyseEinstellung, AnalyseLayout,
    AnalyseModul, GoniometerModus, GoniometerTrail, LautheitZiel, OszilloskopKanal,
    OszilloskopModus, OszilloskopTeilung, SpektrogrammQuelle, SpektrumAbfall, SpektrumFft,
    SpektrumGlaettung, SpektrumKanal, SpektrumNeigung, analyse_werks_preset,
};
use std::sync::atomic::Ordering;
use zustand::AnalyseUiZustand;

/// Grundgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const GRUNDGROESSE: egui::Vec2 = vec2(960.0, 580.0);
/// Mindestgröße des Detail-Popout-Fensters (ohne Fensterkopf).
pub const MINDESTGROESSE: egui::Vec2 = vec2(680.0, 420.0);

/// Dynamische Inline-Breite im Geräte-Rack entsprechend `e.rack_breite` (`360` / `600` / `880 pt`).
pub fn kurz_breite(e: &AnalyseEinstellung) -> f32 {
    e.rack_breite.breite_pt()
}

fn preset_kurz_anzeige(e: &AnalyseEinstellung) -> String {
    if e.preset_name.is_empty() {
        "Eigenes Layout".to_string()
    } else {
        ANALYSE_WERKS_PRESETS
            .iter()
            .find(|p| p.name == e.preset_name)
            .map(|p| p.kurz.to_string())
            .unwrap_or_else(|| e.preset_name.clone())
    }
}

fn preset_anwenden(e: &mut AnalyseEinstellung, name: &str) {
    if let Some(mut neu) = analyse_werks_preset(name) {
        // Aktuelle Inline-Rack-Breite und bewusst gewählten Abhör-Modus beim Layout-Preset-Wechsel beibehalten
        neu.rack_breite = e.rack_breite;
        neu.abhoeren = e.abhoeren;
        *e = neu;
    }
}

fn preset_weiterschalten(e: &mut AnalyseEinstellung, schritt: i32) {
    let n = ANALYSE_WERKS_PRESETS.len() as i32;
    let idx = ANALYSE_WERKS_PRESETS
        .iter()
        .position(|p| p.name == e.preset_name)
        .map(|i| i as i32)
        .unwrap_or(0);
    let neu_idx = (idx + schritt).rem_euclid(n) as usize;
    preset_anwenden(e, ANALYSE_WERKS_PRESETS[neu_idx].name);
}

/// Kategorisierter Zwei-Spalten-Preset-Browser für die 16 Analyse-Layout-Presets.
fn werks_preset_menue(ui: &mut Ui, rect: Rect, id: Id, e: &mut AnalyseEinstellung) {
    let resp = ui.interact(rect, id, Sense::click());
    let anzeige = preset_kurz_anzeige(e);
    let label = format!("Analyse Preset: {anzeige}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &label));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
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
    let eintraege: Vec<bedien::PresetEintrag<'static>> = ANALYSE_WERKS_PRESETS
        .iter()
        .map(|p| bedien::PresetEintrag { name: p.name, gruppe: p.gruppe, kurz: p.kurz })
        .collect();
    let titel = format!("Analyse Presets ({})", ANALYSE_WERKS_PRESETS.len());
    if let Some(name) = bedien::kategorie_preset_popup(&resp, id, &titel, &ANALYSE_WERKS_GRUPPEN, &eintraege, &aktiv_name) {
        preset_anwenden(e, name);
    }
}

/// Signal-Warnstreifen an der Oberkante, wenn `Mono`, `Mid` oder `Side` abgehört wird.
fn abhoer_warn_kante(p: &egui::Painter, aussen: Rect, e: &AnalyseEinstellung) {
    if !e.abhoeren.ist_warnung() {
        return;
    }
    let farbe = if e.abhoeren == AnalyseAbhoeren::Side { theme::red() } else { theme::amber() };
    p.rect_filled(Rect::from_min_size(aussen.min, vec2(aussen.width(), 2.5)), 0.0, farbe);
    p.rect_filled(
        Rect::from_min_size(pos2(aussen.left(), aussen.top() + 2.5), vec2(aussen.width(), 10.0)),
        0.0,
        theme::deckend(farbe, 0.08),
    );
}

/// Abhör-Tasterleiste (`Stereo | Mono | Mid | Side`) mit deutlicher Warn-LED sobald != Stereo.
fn abhoer_leiste(ui: &mut Ui, rect: Rect, id: Id, e: &mut AnalyseEinstellung, kompakt: bool) {
    let ppp = ui.pixels_per_point();
    let p = ui.painter().clone();
    let warnung = e.abhoeren.ist_warnung();
    let warn_farbe = if e.abhoeren == AnalyseAbhoeren::Side { theme::red() } else { theme::amber() };

    // Warn-LED links in der Leiste
    let led_b = 14.0;
    let led_c = pos2(rect.left() + led_b * 0.5, rect.center().y);
    if warnung {
        p.circle_filled(led_c, 5.5, theme::deckend(warn_farbe, 0.24));
        p.circle_filled(led_c, 3.3, warn_farbe);
    } else {
        p.circle_filled(led_c, 3.0, theme::deckend(theme::green(), 0.72));
    }

    let gruppe = Rect::from_min_max(pos2(rect.left() + led_b + theme::abstand::XXS, rect.top()), rect.max);
    p.rect_filled(gruppe, theme::ecke_m(), theme::ctl());
    if warnung {
        p.rect_stroke(gruppe, theme::ecke_m(), theme::strich(ppp, theme::deckend(warn_farbe, 0.85)), StrokeKind::Inside);
    } else {
        p.rect_stroke(gruppe, theme::ecke_m(), theme::strich(ppp, theme::hair()), StrokeKind::Inside);
    }

    let n = AnalyseAbhoeren::ALLE.len();
    let seg_b = gruppe.width() / n as f32;
    for (idx, modus) in AnalyseAbhoeren::ALLE.into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(gruppe.left() + idx as f32 * seg_b, gruppe.top()), vec2(seg_b, gruppe.height())).shrink(1.5);
        let aktiv = e.abhoeren == modus;
        let resp = ui.interact(r, id.with(("abhoer", idx)), Sense::click());
        let label = format!("Abhören: {}", modus.name());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, aktiv, &label));
        let p = ui.painter();
        if aktiv {
            let (bg, fg) = if modus.ist_warnung() {
                (theme::deckend(warn_farbe, 0.26), warn_farbe)
            } else {
                (theme::ctl_hi(), theme::t_hi())
            };
            p.rect_filled(r, theme::ecke_s(), bg);
            if modus.ist_warnung() {
                p.rect_stroke(r, theme::ecke_s(), theme::strich(ppp, warn_farbe), StrokeKind::Inside);
            }
            let text = if kompakt { modus.kurz() } else { modus.name() };
            widgets::text_gekuerzt(p, r.shrink2(vec2(2.0, 0.0)), Align2::CENTER_CENTER, text, theme::schrift_semibold(theme::FS_KLEIN), fg);
        } else {
            if resp.hovered() {
                p.rect_filled(r, theme::ecke_s(), theme::ctl_hover());
            }
            let text = if kompakt { modus.kurz() } else { modus.name() };
            widgets::text_gekuerzt(
                p,
                r.shrink2(vec2(2.0, 0.0)),
                Align2::CENTER_CENTER,
                text,
                theme::schrift(theme::FS_KLEIN),
                if resp.hovered() { theme::t() } else { theme::t_2() },
            );
        }
        let tipp = match modus {
            AnalyseAbhoeren::Stereo => "Stereo (bitgenaues Pass-Through)",
            AnalyseAbhoeren::Mono => "Temporäre Mono-Prüfung (L+R)/2 — Warn-LED aktiv",
            AnalyseAbhoeren::Mid => "Temporär nur Mitte (Mid) abhören — Warn-LED aktiv",
            AnalyseAbhoeren::Side => "Temporär nur Seite (Side) abhören — Warn-LED aktiv",
        };
        if resp.on_hover_text(tipp).clicked() {
            if aktiv && modus.ist_warnung() {
                // Erneuter Klick auf aktiven Warn-Taster springt sofort sicher zurück auf Stereo
                e.abhoeren = AnalyseAbhoeren::Stereo;
            } else {
                e.abhoeren = modus;
            }
        }
    }
}

/// Modulare Layout-Auswahl (`1×1 | 2×1 | 1×2 | 1+2 | 2×2`).
fn layout_leiste(ui: &mut Ui, rect: Rect, id: Id, e: &mut AnalyseEinstellung) {
    let ppp = ui.pixels_per_point();
    let p = ui.painter().clone();
    p.rect_filled(rect, theme::ecke_m(), theme::ctl());
    p.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::hair()), StrokeKind::Inside);

    let n = AnalyseLayout::ALLE.len();
    let seg_b = rect.width() / n as f32;
    for (idx, lay) in AnalyseLayout::ALLE.into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.left() + idx as f32 * seg_b, rect.top()), vec2(seg_b, rect.height())).shrink(1.5);
        let aktiv = e.layout == lay && e.vollbild_slot.is_none();
        let resp = ui.interact(r, id.with(("lay", idx)), Sense::click());
        let label = format!("Layout: {}", lay.name());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, aktiv, &label));
        let p = ui.painter();
        if aktiv {
            p.rect_filled(r, theme::ecke_s(), theme::ctl_hi());
            let streifen = Rect::from_min_max(pos2(r.left() + 3.0, r.bottom() - 2.0), pos2(r.right() - 3.0, r.bottom()));
            p.rect_filled(streifen, theme::ecke_s(), theme::akzent());
        } else if resp.hovered() {
            p.rect_filled(r, theme::ecke_s(), theme::ctl_hover());
        }
        widgets::text_gekuerzt(
            p,
            r.shrink2(vec2(1.0, 0.0)),
            Align2::CENTER_CENTER,
            lay.name(),
            if aktiv { theme::schrift_semibold(theme::FS_KLEIN) } else { theme::schrift(theme::FS_KLEIN) },
            if aktiv { theme::t_hi() } else if resp.hovered() { theme::t() } else { theme::t_2() },
        );
        if resp.on_hover_text(format!("Layout {} wählen", lay.name())).clicked() {
            e.layout = lay;
            e.vollbild_slot = None;
            e.preset_name.clear();
        }
    }
}

/// Kompakter Kopf-Chip für Modul-Schnellparameter (Dropdown-Auswahl).
fn mini_wahl(ui: &mut Ui, rect: Rect, id: Id, hilfe: &str, anzeige: &str, namen: &[&str], aktuell: usize) -> Option<usize> {
    let resp = ui.interact(rect, id, Sense::click());
    let label = format!("{hilfe}: {anzeige}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &label));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let p = ui.painter();
    let z = theme::Zustand::von(&resp).an(offen);
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
    p.rect_filled(rect, theme::ecke_s(), bg.unwrap_or(theme::ctl()));
    widgets::text_gekuerzt(
        p,
        rect.shrink2(vec2(4.0, 0.0)),
        Align2::CENTER_CENTER,
        anzeige,
        theme::schrift_medium(theme::FS_MIKRO),
        if offen || z.hover { fg } else { theme::t() },
    );
    let _ = resp.clone().on_hover_text(hilfe);

    let mut wahl = None;
    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XXS).show(|ui| {
        malen::menue_buendig(ui);
        for (i, n) in namen.iter().enumerate() {
            if bedien::eintrag(ui, n, i == aktuell).clicked() {
                wahl = Some(i);
                ui.close();
            }
        }
    });
    wahl
}

/// Kompakter Kopf-Schalter (An/Aus).
fn mini_schalter(ui: &mut Ui, rect: Rect, id: Id, text: &str, hilfe: &str, an: bool, akzent: Color32) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, hilfe));
    let ppp = ui.pixels_per_point();
    let p = ui.painter();
    let bg = if an {
        theme::deckend(akzent, 0.22)
    } else if resp.hovered() {
        theme::ctl_hover()
    } else {
        theme::ctl()
    };
    p.rect_filled(rect, theme::ecke_s(), bg);
    if an {
        p.rect_stroke(rect, theme::ecke_s(), theme::strich(ppp, theme::deckend(akzent, 0.80)), StrokeKind::Inside);
    }
    widgets::text_gekuerzt(
        p,
        rect.shrink2(vec2(3.0, 0.0)),
        Align2::CENTER_CENTER,
        text,
        if an { theme::schrift_semibold(theme::FS_MIKRO) } else { theme::schrift(theme::FS_MIKRO) },
        if an { akzent } else if resp.hovered() { theme::t_hi() } else { theme::t_2() },
    );
    resp.on_hover_text(hilfe).clicked()
}

/// Zeichnet den 1-Klick-Vollbild-Taster (`⤢` / `⤡`) als saubere Vektorecken.
fn vollbild_knopf(ui: &mut Ui, rect: Rect, id: Id, slot: usize, ist_vollbild: bool) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    let label = if ist_vollbild {
        format!("Vollbild beenden: Slot {}", slot + 1)
    } else {
        format!("Vollbild: Slot {}", slot + 1)
    };
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, ist_vollbild, &label));
    let ppp = ui.pixels_per_point();
    let p = ui.painter();
    let bg = if ist_vollbild {
        theme::deckend(theme::akzent(), 0.22)
    } else if resp.hovered() {
        theme::ctl_hover()
    } else {
        theme::ctl()
    };
    p.rect_filled(rect, theme::ecke_s(), bg);
    if ist_vollbild {
        p.rect_stroke(rect, theme::ecke_s(), theme::strich(ppp, theme::akzent()), StrokeKind::Inside);
    }
    let fg = if ist_vollbild {
        theme::akzent()
    } else if resp.hovered() {
        theme::t_hi()
    } else {
        theme::t_2()
    };
    let c = rect.center();
    let r = 4.2;
    let s = Stroke::new(1.3, fg);
    if ist_vollbild {
        // Zwei nach innen zeigende Ecken (Verkleinern)
        p.add(Shape::line(vec![pos2(c.x - r, c.y - 1.0), pos2(c.x - 1.0, c.y - 1.0), pos2(c.x - 1.0, c.y - r)], s));
        p.add(Shape::line(vec![pos2(c.x + r, c.y + 1.0), pos2(c.x + 1.0, c.y + 1.0), pos2(c.x + 1.0, c.y + r)], s));
    } else {
        // Zwei nach außen zeigende Ecken (Vollbild 1×1)
        p.add(Shape::line(vec![pos2(c.x - r, c.y - 0.5), pos2(c.x - r, c.y - r), pos2(c.x - 0.5, c.y - r)], s));
        p.add(Shape::line(vec![pos2(c.x + r, c.y + 0.5), pos2(c.x + r, c.y + r), pos2(c.x + 0.5, c.y + r)], s));
    }
    resp.on_hover_text(if ist_vollbild {
        "Zurück zur Kombi-Ansicht"
    } else {
        "Dieses Modul im Vollbild (1×1) zeigen"
    })
    .clicked()
}

/// Modul-Einstellungs-Popup (`⚙`) für feine Optionen, wenn der Slot-Kopf kompakt bleibt.
fn modul_optionen_knopf(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    slot: usize,
    modul: AnalyseModul,
    e: &mut AnalyseEinstellung,
    z: &mut AnalyseUiZustand,
    u: &Umfeld,
) {
    let resp = ui.interact(rect, id, Sense::click());
    let label = format!("Optionen {} Slot {}", modul.kurz(), slot + 1);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let p = ui.painter();
    let bg = if offen {
        theme::ctl_hi()
    } else if resp.hovered() {
        theme::ctl_hover()
    } else {
        theme::ctl()
    };
    p.rect_filled(rect, theme::ecke_s(), bg);
    // Drei saubere Einstell-Punkte (≡ / …)
    let c = rect.center();
    let fg = if offen || resp.hovered() { theme::t_hi() } else { theme::t_2() };
    for dx in [-3.5f32, 0.0, 3.5] {
        p.circle_filled(pos2(c.x + dx, c.y), 1.3, fg);
    }
    let _ = resp.clone().on_hover_text(format!("Weitere {}-Optionen", modul.name()));

    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XXS).width(214.0).show(|ui| {
        malen::menue_buendig(ui);
        match modul {
            AnalyseModul::Spektrum => {
                malen::menue_titel(ui, "FFT-Auflösung");
                for (i, n) in SpektrumFft::NAMEN.iter().enumerate() {
                    if bedien::eintrag(ui, n, e.spektrum_fft as usize == i).clicked() {
                        e.spektrum_fft = SpektrumFft::aus_index(i);
                        e.preset_name.clear();
                    }
                }
                malen::menue_trenner(ui);
                malen::menue_titel(ui, "Oktav-Glättung");
                for (i, n) in SpektrumGlaettung::NAMEN.iter().enumerate() {
                    if bedien::eintrag(ui, n, e.spektrum_glaettung as usize == i).clicked() {
                        e.spektrum_glaettung = SpektrumGlaettung::aus_index(i);
                        e.preset_name.clear();
                    }
                }
                malen::menue_trenner(ui);
                malen::menue_titel(ui, "Abfallgeschwindigkeit");
                for (i, n) in SpektrumAbfall::NAMEN.iter().enumerate() {
                    if bedien::eintrag(ui, n, e.spektrum_abfall as usize == i).clicked() {
                        e.spektrum_abfall = SpektrumAbfall::aus_index(i);
                        e.preset_name.clear();
                    }
                }
                malen::menue_trenner(ui);
                if bedien::eintrag(ui, "Peak-Hold zurücksetzen", false).clicked() {
                    z.spektrum.peak_zuruecksetzen();
                    ui.close();
                }
            }
            AnalyseModul::Goniometer => {
                malen::menue_titel(ui, "Nachleucht-Dauer (Trail)");
                for (i, n) in GoniometerTrail::NAMEN.iter().enumerate() {
                    if bedien::eintrag(ui, n, e.goniometer_trail as usize == i).clicked() {
                        e.goniometer_trail = GoniometerTrail::aus_index(i);
                        e.preset_name.clear();
                    }
                }
                malen::menue_trenner(ui);
                if bedien::eintrag(ui, "Autoscale aktiv", e.goniometer_autoscale).clicked() {
                    e.goniometer_autoscale = !e.goniometer_autoscale;
                }
                if bedien::eintrag(ui, "Autoscale-Zoom zurücksetzen", false).clicked() {
                    z.gonio_autoscale_reset();
                    ui.close();
                }
            }
            AnalyseModul::Lautheit => {
                malen::menue_titel(ui, "Ziel-Linie (LUFS)");
                for (i, n) in LautheitZiel::NAMEN.iter().enumerate() {
                    if bedien::eintrag(ui, n, e.lautheit_ziel as usize == i).clicked() {
                        e.lautheit_ziel = LautheitZiel::aus_index(i);
                        e.preset_name.clear();
                    }
                }
                malen::menue_trenner(ui);
                if let Some(g) = u.geteilt {
                    let pausiert = g.anzeige.analyse.lautheit_pause.load(Ordering::Relaxed);
                    if bedien::eintrag(ui, "Integration pausieren", pausiert).clicked() {
                        g.anzeige.analyse.lautheit_pause.store(!pausiert, Ordering::Relaxed);
                    }
                }
                if bedien::eintrag(ui, "Loudness & True Peak zurücksetzen", false).clicked() {
                    if let Some(g) = u.geteilt {
                        g.anzeige.analyse.zuruecksetzen();
                    }
                    ui.close();
                }
            }
            AnalyseModul::Spektrogramm => {
                malen::menue_titel(ui, "Quelle");
                for (i, n) in SpektrogrammQuelle::NAMEN.iter().enumerate() {
                    if bedien::eintrag(ui, n, e.spektrogramm_quelle as usize == i).clicked() {
                        e.spektrogramm_quelle = SpektrogrammQuelle::aus_index(i);
                        e.preset_name.clear();
                    }
                }
                malen::menue_trenner(ui);
                malen::menue_titel(ui, "Dynamikbereich (Boden / Decke)");
                let bereiche: [(&str, f64, f64); 4] = [
                    ("Standard (−84 … 0 dB)", -84.0, 0.0),
                    ("Dicht / Master (−72 … 0 dB)", -72.0, 0.0),
                    ("Weit / Rauschboden (−96 … 0 dB)", -96.0, 0.0),
                    ("Fokus / Laut (−60 … 0 dB)", -60.0, 0.0),
                ];
                for (txt, boden, decke) in bereiche {
                    let akt = (e.spektrogramm_boden_db - boden).abs() < 1.0 && (e.spektrogramm_decke_db - decke).abs() < 1.0;
                    if bedien::eintrag(ui, txt, akt).clicked() {
                        e.spektrogramm_boden_db = boden;
                        e.spektrogramm_decke_db = decke;
                    }
                }
            }
            AnalyseModul::Oszilloskop => {
                malen::menue_titel(ui, "Zeit-Teilung (Tempo-Sync)");
                for (i, n) in OszilloskopTeilung::NAMEN.iter().enumerate() {
                    if bedien::eintrag(ui, n, e.oszi_teilung as usize == i).clicked() {
                        e.oszi_teilung = OszilloskopTeilung::aus_index(i);
                        e.preset_name.clear();
                    }
                }
                malen::menue_trenner(ui);
                malen::menue_titel(ui, "Vertikal-Zoom (Gain)");
                for db in [-6.0f64, 0.0, 6.0, 12.0, 18.0] {
                    let akt = (e.oszi_gain_db - db).abs() < 0.5;
                    let txt = if db > 0.0 { format!("+{db:.0} dB") } else { format!("{db:.0} dB") };
                    if bedien::eintrag(ui, &txt, akt).clicked() {
                        e.oszi_gain_db = db;
                    }
                }
            }
        }
    });
}

/// Zeichnet eine einzelne Modul-Kachel (Kopfzeile mit Modul-Wahl, Kontext-Knöpfen & Vollbild + OLED-Inhalt).
#[allow(clippy::too_many_arguments)]
fn modul_kachel(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    slot: usize,
    e: &mut AnalyseEinstellung,
    z: &mut AnalyseUiZustand,
    u: &Umfeld,
    kann_vollbild: bool,
    kompakt: bool,
) {
    if rect.width() < 76.0 || rect.height() < 64.0 {
        return;
    }
    let kopf_h = if kompakt { 20.0 } else { 22.0 };
    let kopf_r = Rect::from_min_size(rect.min, vec2(rect.width(), kopf_h));
    let inhalt_r = Rect::from_min_max(pos2(rect.left(), kopf_r.bottom() + 2.0), rect.max);

    let modul = e.slots[slot.min(3)];
    let ist_vollbild = e.vollbild_slot == Some(slot as u8);

    // 1. Kopfzeile der Kachel
    let mut rx = kopf_r.right();
    let gap = theme::abstand::XXS;

    // Rechts: 1-Klick-Vollbild (wenn Kombi-Layout aktiv oder gerade im Vollbild)
    if kann_vollbild {
        let vb_b = kopf_h;
        let vb_r = Rect::from_min_size(pos2(rx - vb_b, kopf_r.top()), vec2(vb_b, kopf_h));
        if vollbild_knopf(ui, vb_r, id.with("vb"), slot, ist_vollbild) {
            e.vollbild_slot = if ist_vollbild { None } else { Some(slot as u8) };
        }
        rx = vb_r.left() - gap;
    }

    // Rechts daneben: Optionen-Popup (`…`)
    let opt_b = kopf_h;
    let opt_r = Rect::from_min_size(pos2(rx - opt_b, kopf_r.top()), vec2(opt_b, kopf_h));
    modul_optionen_knopf(ui, opt_r, id.with("opt"), slot, modul, e, z, u);
    rx = opt_r.left() - gap;

    // Links: Modul-Auswahl-Dropdown
    let mod_b = (kopf_r.width() * 0.34).clamp(72.0, 108.0).min((rx - kopf_r.left()).max(56.0));
    let mod_r = Rect::from_min_size(kopf_r.min, vec2(mod_b, kopf_h));
    if let Some(i) = mini_wahl(
        ui,
        mod_r,
        id.with("modul"),
        &format!("Modul Slot {}", slot + 1),
        modul.kurz(),
        &AnalyseModul::NAMEN,
        modul as usize,
    ) {
        e.slots[slot.min(3)] = AnalyseModul::aus_index(i);
        e.preset_name.clear();
    }
    let mut lx = mod_r.right() + gap;

    // Mitte: kontextabhängige Schnell-Regler (nur so viele, wie sauber zwischen lx..rx passen!)
    let mut platz = |b: f32| -> Option<Rect> {
        if lx + b <= rx {
            let r = Rect::from_min_size(pos2(lx, kopf_r.top()), vec2(b, kopf_h));
            lx = r.right() + gap;
            Some(r)
        } else {
            None
        }
    };

    match modul {
        AnalyseModul::Spektrum => {
            if let Some(r) = platz(54.0)
                && let Some(i) = mini_wahl(ui, r, id.with("sp-k"), "Spektrum Kanal", e.spektrum_kanal.kurz(), &SpektrumKanal::NAMEN, e.spektrum_kanal as usize)
            {
                e.spektrum_kanal = SpektrumKanal::aus_index(i);
                e.preset_name.clear();
            }
            if let Some(r) = platz(58.0)
                && let Some(i) = mini_wahl(ui, r, id.with("sp-n"), "Anzeige-Neigung", e.spektrum_neigung.kurz(), &SpektrumNeigung::NAMEN, e.spektrum_neigung as usize)
            {
                e.spektrum_neigung = SpektrumNeigung::aus_index(i);
                e.preset_name.clear();
            }
            if let Some(r) = platz(40.0)
                && mini_schalter(ui, r, id.with("sp-h"), "Hold", "Spektrum einfrieren (Hold)", e.spektrum_hold, theme::amber())
            {
                e.spektrum_hold = !e.spektrum_hold;
            }
            if let Some(r) = platz(42.0)
                && mini_schalter(ui, r, id.with("sp-p"), "Peak", "Peak-Hold-Spur ein/aus", e.spektrum_peak_hold, theme::ANALYSE_PEAK)
            {
                e.spektrum_peak_hold = !e.spektrum_peak_hold;
            }
            if let Some(r) = platz(46.0)
                && let Some(i) = mini_wahl(ui, r, id.with("sp-g"), "Glättung", e.spektrum_glaettung.kurz(), &SpektrumGlaettung::NAMEN, e.spektrum_glaettung as usize)
            {
                e.spektrum_glaettung = SpektrumGlaettung::aus_index(i);
                e.preset_name.clear();
            }
            if let Some(r) = platz(44.0)
                && let Some(i) = mini_wahl(ui, r, id.with("sp-f"), "FFT-Größe", e.spektrum_fft.kurz(), &SpektrumFft::NAMEN, e.spektrum_fft as usize)
            {
                e.spektrum_fft = SpektrumFft::aus_index(i);
                e.preset_name.clear();
            }
        }
        AnalyseModul::Goniometer => {
            let gm = e.slot_goniometer[slot.min(3)];
            if let Some(r) = platz(58.0)
                && let Some(i) = mini_wahl(ui, r, id.with("go-m"), "Goniometer-Modus", gm.kurz(), &GoniometerModus::NAMEN, gm as usize)
            {
                e.slot_goniometer[slot.min(3)] = GoniometerModus::aus_index(i);
                e.preset_name.clear();
            }
            if let Some(r) = platz(44.0)
                && mini_schalter(ui, r, id.with("go-a"), "Auto", "Autoscale umschalten", e.goniometer_autoscale, theme::ANALYSE_MID)
            {
                e.goniometer_autoscale = !e.goniometer_autoscale;
            }
            if let Some(r) = platz(52.0)
                && let Some(i) = mini_wahl(ui, r, id.with("go-t"), "Nachleucht-Dauer", e.goniometer_trail.kurz(), &GoniometerTrail::NAMEN, e.goniometer_trail as usize)
            {
                e.goniometer_trail = GoniometerTrail::aus_index(i);
            }
        }
        AnalyseModul::Lautheit => {
            if let Some(r) = platz(68.0)
                && let Some(i) = mini_wahl(ui, r, id.with("lu-z"), "Loudness Ziel-Linie", e.lautheit_ziel.kurz(), &LautheitZiel::NAMEN, e.lautheit_ziel as usize)
            {
                e.lautheit_ziel = LautheitZiel::aus_index(i);
                e.preset_name.clear();
            }
            if let Some(r) = platz(46.0)
                && mini_schalter(ui, r, id.with("lu-r"), "Reset", "Loudness & True Peak zurücksetzen", false, theme::akzent())
                && let Some(g) = u.geteilt
            {
                g.anzeige.analyse.zuruecksetzen();
            }
        }
        AnalyseModul::Spektrogramm => {
            if let Some(r) = platz(56.0)
                && let Some(i) = mini_wahl(ui, r, id.with("sg-q"), "Spektrogramm-Quelle", e.spektrogramm_quelle.kurz(), &SpektrogrammQuelle::NAMEN, e.spektrogramm_quelle as usize)
            {
                e.spektrogramm_quelle = SpektrogrammQuelle::aus_index(i);
                e.preset_name.clear();
            }
        }
        AnalyseModul::Oszilloskop => {
            if let Some(r) = platz(54.0)
                && let Some(i) = mini_wahl(ui, r, id.with("os-m"), "Oszilloskop-Modus", e.oszi_modus.kurz(), &OszilloskopModus::NAMEN, e.oszi_modus as usize)
            {
                e.oszi_modus = OszilloskopModus::aus_index(i);
                e.preset_name.clear();
            }
            if e.oszi_modus == OszilloskopModus::TempoSync
                && let Some(r) = platz(44.0)
                && let Some(i) = mini_wahl(ui, r, id.with("os-t"), "Tempo-Teilung", e.oszi_teilung.kurz(), &OszilloskopTeilung::NAMEN, e.oszi_teilung as usize)
            {
                e.oszi_teilung = OszilloskopTeilung::aus_index(i);
                e.preset_name.clear();
            }
            if let Some(r) = platz(42.0)
                && let Some(i) = mini_wahl(ui, r, id.with("os-k"), "Oszilloskop-Kanal", e.oszi_kanal.kurz(), &OszilloskopKanal::NAMEN, e.oszi_kanal as usize)
            {
                e.oszi_kanal = OszilloskopKanal::aus_index(i);
                e.preset_name.clear();
            }
            if let Some(r) = platz(48.0)
                && mini_schalter(ui, r, id.with("os-f"), "Freeze", "Oszilloskop einfrieren", e.oszi_freeze, theme::amber())
            {
                e.oszi_freeze = !e.oszi_freeze;
            }
        }
    }

    // 2. Modul-Display zeichnen
    match modul {
        AnalyseModul::Spektrum => spektrum::zeichnen(ui, inhalt_r, id.with("sp"), e, z, u),
        AnalyseModul::Goniometer => {
            let gm = e.slot_goniometer[slot.min(3)];
            if goniometer::zeichnen(ui, inhalt_r, id.with("go"), gm, e, z, u) {
                z.gonio_autoscale_reset();
            }
        }
        AnalyseModul::Lautheit => lautheit::zeichnen(ui, inhalt_r, id.with("lu"), e, z, u),
        AnalyseModul::Spektrogramm => spektrogramm::zeichnen(ui, inhalt_r, id.with("sg"), e, z, u),
        AnalyseModul::Oszilloskop => oszilloskop::zeichnen(ui, inhalt_r, id.with("os"), e, z, u),
    }
}

/// Bestimmt die ideale Spaltenaufteilung für `2×1` (Spektrum/Scope bekommt 58 % gegenüber Goniometer/Loudness).
fn zwei_spalten_anteil(links: AnalyseModul, rechts: AnalyseModul) -> f32 {
    let breit = |m: AnalyseModul| matches!(m, AnalyseModul::Spektrum | AnalyseModul::Spektrogramm | AnalyseModul::Oszilloskop);
    match (breit(links), breit(rechts)) {
        (true, false) => 0.58,
        (false, true) => 0.42,
        _ => 0.50,
    }
}

/// Berechnet die Geometrie der sichtbaren Modul-Kacheln `(slot_idx, Rect)` für das aktuelle Layout.
fn raster_kacheln(body: Rect, e: &AnalyseEinstellung, inline_horizontal: bool, max_slots: usize) -> Vec<(usize, Rect)> {
    let gap = theme::abstand::S;
    if let Some(s) = e.vollbild_slot {
        return vec![((s as usize).min(3), body)];
    }
    if max_slots <= 1 || e.layout == AnalyseLayout::Eins {
        return vec![(0, body)];
    }
    if max_slots == 2 {
        let anteil = zwei_spalten_anteil(e.slots[0], e.slots[1]);
        let b0 = ((body.width() - gap) * anteil).floor();
        let r0 = Rect::from_min_size(body.min, vec2(b0, body.height()));
        let r1 = Rect::from_min_max(pos2(r0.right() + gap, body.top()), body.max);
        return vec![(0, r0), (1, r1)];
    }
    match e.layout {
        AnalyseLayout::Eins => vec![(0, body)],
        AnalyseLayout::ZweiNebeneinander => {
            let anteil = zwei_spalten_anteil(e.slots[0], e.slots[1]);
            let b0 = ((body.width() - gap) * anteil).floor();
            let r0 = Rect::from_min_size(body.min, vec2(b0, body.height()));
            let r1 = Rect::from_min_max(pos2(r0.right() + gap, body.top()), body.max);
            vec![(0, r0), (1, r1)]
        }
        AnalyseLayout::ZweiUebereinander => {
            if inline_horizontal && body.height() < 188.0 {
                // Im flachen Geräte-Rack sauber nebeneinander statt gequetscht
                let anteil = zwei_spalten_anteil(e.slots[0], e.slots[1]);
                let b0 = ((body.width() - gap) * anteil).floor();
                let r0 = Rect::from_min_size(body.min, vec2(b0, body.height()));
                let r1 = Rect::from_min_max(pos2(r0.right() + gap, body.top()), body.max);
                vec![(0, r0), (1, r1)]
            } else {
                let h0 = ((body.height() - gap) * 0.54).floor();
                let r0 = Rect::from_min_size(body.min, vec2(body.width(), h0));
                let r1 = Rect::from_min_max(pos2(body.left(), r0.bottom() + gap), body.max);
                vec![(0, r0), (1, r1)]
            }
        }
        AnalyseLayout::HauptUndZwei => {
            if inline_horizontal && body.height() < 210.0 {
                // Im breiten horizontalen Rack: 3-Spalten-Band (Hauptmodul 44 %, Nebenmodule je 28 %)
                let w = body.width() - 2.0 * gap;
                let w0 = (w * 0.44).floor();
                let w1 = ((w - w0) * 0.5).floor();
                let r0 = Rect::from_min_size(body.min, vec2(w0, body.height()));
                let r1 = Rect::from_min_size(pos2(r0.right() + gap, body.top()), vec2(w1, body.height()));
                let r2 = Rect::from_min_max(pos2(r1.right() + gap, body.top()), body.max);
                vec![(0, r0), (1, r1), (2, r2)]
            } else {
                // Klassisches 1+2-Cockpit: große Hauptansicht links (58 %), zwei gestapelte Panels rechts (42 %)
                let w0 = ((body.width() - gap) * 0.58).floor();
                let r0 = Rect::from_min_size(body.min, vec2(w0, body.height()));
                let rechts_x = r0.right() + gap;
                let rechts_w = (body.right() - rechts_x).max(1.0);
                let h1 = ((body.height() - gap) * 0.50).floor();
                let r1 = Rect::from_min_size(pos2(rechts_x, body.top()), vec2(rechts_w, h1));
                let r2 = Rect::from_min_max(pos2(rechts_x, r1.bottom() + gap), body.max);
                vec![(0, r0), (1, r1), (2, r2)]
            }
        }
        AnalyseLayout::Vierer => {
            if inline_horizontal && body.height() < 220.0 {
                // Im Extra-Breit-Rack: 4 volle Spalten nebeneinander statt gequetschte Zeilen
                let w = ((body.width() - 3.0 * gap) / 4.0).floor();
                let mut out = Vec::with_capacity(4);
                for s in 0..4 {
                    let x0 = body.left() + s as f32 * (w + gap);
                    let x1 = if s == 3 { body.right() } else { x0 + w };
                    out.push((s, Rect::from_min_max(pos2(x0, body.top()), pos2(x1, body.bottom()))));
                }
                out
            } else {
                let h0 = ((body.height() - gap) * 0.52).floor();
                let w0 = ((body.width() - gap) * 0.52).floor();
                let r0 = Rect::from_min_size(body.min, vec2(w0, h0));
                let r1 = Rect::from_min_max(pos2(r0.right() + gap, body.top()), pos2(body.right(), r0.bottom()));
                let r2 = Rect::from_min_max(pos2(body.left(), r0.bottom() + gap), pos2(r0.right(), body.bottom()));
                let r3 = Rect::from_min_max(pos2(r0.right() + gap, r0.bottom() + gap), body.max);
                vec![(0, r0), (1, r1), (2, r2), (3, r3)]
            }
        }
    }
}

/// Baut die 5×7-Dot-Matrix-Texte für die Kopfzeile (inkl. Abhör-Warnung!).
fn dotmatrix_texte(e: &AnalyseEinstellung, u: &Umfeld) -> (String, LedFarbe, String, LedFarbe) {
    if u.umgangen {
        return ("UMGANGEN".to_string(), LedFarbe::Gedimmt, e.layout.name().to_uppercase(), LedFarbe::Gedimmt);
    }
    if e.abhoeren.ist_warnung() {
        let links = format!("ABHOER: {}", e.abhoeren.name().to_uppercase());
        let rechts = "WARNUNG".to_string();
        let farbe = if e.abhoeren == AnalyseAbhoeren::Side { LedFarbe::Rot } else { LedFarbe::Orange };
        return (links, farbe, rechts, LedFarbe::Rot);
    }
    let preset = preset_kurz_anzeige(e).to_uppercase();
    let rechts = if let Some(g) = u.geteilt {
        let az = &g.anzeige.analyse;
        let i_lufs = az.lufs_integriert.lesen();
        let korr = az.korrelation.lesen();
        if i_lufs > -69.0 {
            format!("I {:+5.1} LUFS  K {:+4.2}", i_lufs, korr)
        } else {
            format!("STEREO  {}", e.layout.name().to_uppercase())
        }
    } else {
        format!("STEREO  {}", e.layout.name().to_uppercase())
    };
    (preset, LedFarbe::Weiss, rechts, LedFarbe::Gruen)
}

/// Bitmaske aller tatsächlich sichtbaren Module für das aktuelle Layout und `max_slots`.
fn sichtbare_module(e: &AnalyseEinstellung, max_slots: usize) -> u8 {
    let bit = |m: AnalyseModul| match m {
        AnalyseModul::Spektrum => zustand::MODUL_SPEKTRUM,
        AnalyseModul::Goniometer => zustand::MODUL_GONIO,
        AnalyseModul::Lautheit => zustand::MODUL_LAUTHEIT,
        AnalyseModul::Spektrogramm => zustand::MODUL_SPEKTRO,
        AnalyseModul::Oszilloskop => zustand::MODUL_OSZI,
    };
    if let Some(s) = e.vollbild_slot {
        return bit(e.slots[(s as usize).min(3)]);
    }
    let anzahl = if max_slots <= 1 || e.layout == AnalyseLayout::Eins {
        1
    } else if max_slots == 2 {
        2
    } else {
        match e.layout {
            AnalyseLayout::Eins => 1,
            AnalyseLayout::ZweiNebeneinander | AnalyseLayout::ZweiUebereinander => 2,
            AnalyseLayout::HauptUndZwei => 3,
            AnalyseLayout::Vierer => 4,
        }
    };
    e.slots[..anzahl.min(4)].iter().fold(0u8, |acc, &m| acc | bit(m))
}

// ---------------------------------------------------------------------------
// Kurzfassung direkt im Geräte-Rack (`Schmal` 360 / `Breit` 600 / `Extra-Breit` 880 pt)
// ---------------------------------------------------------------------------

pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut AnalyseEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-analyse-kurz", u.plugin_id));
    let ctx = ui.ctx().clone();
    if rect.width() < 200.0 || rect.height() < 76.0 {
        return;
    }

    let breit = rect.width() >= 520.0;
    let extra_breit = rect.width() >= 760.0;
    let max_slots = if extra_breit { 4 } else if breit { 2 } else { 1 };

    let handle = zustand::holen(&ctx, u.plugin_id);
    let mut z = handle.lock().unwrap_or_else(|e| e.into_inner());
    let braucht_repaint = z.auffrischen(&ctx, e, u, sichtbare_module(e, max_slots));
    if braucht_repaint && !u.umgangen {
        ctx.request_repaint();
    }

    abhoer_warn_kante(ui.painter(), rect, e);
    let top_off = if e.abhoeren.ist_warnung() { 3.0 } else { 0.0 };
    let gap = theme::abstand::XS;

    // 1. Kompakte Inline-Kopfzeile: Abhör-Taster (+ Warn-LED) | Layout | Preset | Reset
    let bar_h = theme::H_S;
    let bar_r = Rect::from_min_size(pos2(rect.left(), rect.top() + top_off), vec2(rect.width(), bar_h));

    let abhoer_b = if breit { 196.0 } else { 132.0 };
    let abhoer_r = Rect::from_min_size(bar_r.min, vec2(abhoer_b, bar_h));
    abhoer_leiste(ui, abhoer_r, id.with("abhoer"), e, !breit);

    let mut rx = bar_r.right();
    // Reset ganz rechts (ab Breit)
    if breit {
        let rst_b = 48.0;
        let rst_r = Rect::from_min_size(pos2(rx - rst_b, bar_r.top()), vec2(rst_b, bar_h));
        if bedien::schalter(ui, rst_r, id.with("rst"), "Reset", "Peak-Hold, Loudness & Autoscale zurücksetzen", false).clicked() {
            z.alles_zuruecksetzen(&ctx, u.plugin_id, u);
        }
        rx = rst_r.left() - gap;
    }

    // Preset-Browser rechts
    let preset_b = if extra_breit { 184.0 } else if breit { 150.0 } else { (rx - abhoer_r.right() - gap).max(96.0) };
    let preset_r = Rect::from_min_size(pos2(rx - preset_b, bar_r.top()), vec2(preset_b, bar_h));
    werks_preset_menue(ui, preset_r, id.with("preset"), e);
    rx = preset_r.left() - gap;

    // Layout-Leiste in der Mitte (wenn genug Platz vorhanden: ab Breit)
    if breit && rx - (abhoer_r.right() + gap) >= 164.0 {
        let lay_b = (rx - abhoer_r.right() - 2.0 * gap).min(210.0);
        let lay_r = Rect::from_min_size(pos2(abhoer_r.right() + gap, bar_r.top()), vec2(lay_b, bar_h));
        layout_leiste(ui, lay_r, id.with("layout"), e);
    }

    // 2. Live-Modul-Raster passend zur Inline-Rack-Breite
    let body = Rect::from_min_max(pos2(rect.left(), bar_r.bottom() + theme::abstand::XS), rect.max);
    let kacheln = raster_kacheln(body, e, true, max_slots);
    let kann_vollbild = max_slots > 1 && (e.layout != AnalyseLayout::Eins || e.vollbild_slot.is_some());
    for (slot, k_rect) in kacheln {
        modul_kachel(ui, k_rect, id.with(("slot", slot)), slot, e, &mut z, u, kann_vollbild, true);
    }
}

// ---------------------------------------------------------------------------
// Großes Detail-Popout-Fenster (`960 × 580`, Mindestgröße `680 × 420`)
// ---------------------------------------------------------------------------

pub fn fenster(ui: &mut Ui, e: &mut AnalyseEinstellung, u: &Umfeld) {
    let id = Id::unique(("osynth-analyse-fenster", u.plugin_id));
    let ctx = ui.ctx().clone();
    let aussen = ui.max_rect();
    ui.painter().rect_filled(aussen, 0.0, theme::panel());
    abhoer_warn_kante(ui.painter(), aussen, e);

    let handle = zustand::holen(&ctx, u.plugin_id);
    let mut z = handle.lock().unwrap_or_else(|e| e.into_inner());
    let braucht_repaint = z.auffrischen(&ctx, e, u, sichtbare_module(e, 4));
    if braucht_repaint && !u.umgangen {
        ctx.request_repaint();
    }

    let gesamt = aussen.shrink(theme::abstand::L);
    if gesamt.width() < 420.0 || gesamt.height() < 260.0 {
        return;
    }
    let p = ui.painter().clone();
    let gap = theme::abstand::S;

    // 1. Kopfzeile: 5×7 Dot-Matrix + < Preset > + Reset
    let kopf_h = theme::H_M + 2.0;
    let kopf_r = Rect::from_min_size(gesamt.min, vec2(gesamt.width(), kopf_h));
    let step_b = theme::H_M;
    let preset_b = 196.0f32.min(gesamt.width() * 0.28);
    let rst_b = 64.0;
    let rechts_b = 2.0 * step_b + preset_b + rst_b + 3.0 * theme::abstand::XS;
    let dm_b = (kopf_r.width() - rechts_b - gap).max(160.0);
    let dm_r = Rect::from_min_size(kopf_r.min, vec2(dm_b, kopf_h));

    let (dm_l, dm_l_col, dm_r_txt, dm_r_col) = dotmatrix_texte(e, u);
    dotmatrix::leiste(&p, &ctx, dm_r, 1.5, &[(&dm_l, dm_l_col)], &[(&dm_r_txt, dm_r_col)]);

    let mut rx = dm_r.right() + gap;
    if bedien::schalter(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(step_b, kopf_h)), id.with("prev"), "<", "Vorheriges Analyse-Preset", false).clicked() {
        preset_weiterschalten(e, -1);
    }
    rx += step_b + theme::abstand::XS;
    werks_preset_menue(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(preset_b, kopf_h)), id.with("preset-f"), e);
    rx += preset_b + theme::abstand::XS;
    if bedien::schalter(ui, Rect::from_min_size(pos2(rx, kopf_r.top()), vec2(step_b, kopf_h)), id.with("next"), ">", "Nächstes Analyse-Preset", false).clicked() {
        preset_weiterschalten(e, 1);
    }
    rx += step_b + theme::abstand::XS;
    if bedien::schalter(
        ui,
        Rect::from_min_size(pos2(rx, kopf_r.top()), vec2((kopf_r.right() - rx).max(48.0), kopf_h)),
        id.with("reset"),
        "Reset",
        "Peak-Hold, Loudness, True Peak & Autoscale zurücksetzen",
        false,
    )
    .clicked()
    {
        z.alles_zuruecksetzen(&ctx, u.plugin_id, u);
    }

    // 2. Funktionsleiste: Abhör-Taster (+ Warn-LED) | Layout-Auswahl (1×1 … 2×2) | Vollbild-Zurück-Chip
    let bar_y = kopf_r.bottom() + theme::abstand::S;
    let bar_h = theme::H_S + 2.0;
    let abhoer_b = 228.0f32.min(gesamt.width() * 0.36);
    let abhoer_r = Rect::from_min_size(pos2(gesamt.left(), bar_y), vec2(abhoer_b, bar_h));
    abhoer_leiste(ui, abhoer_r, id.with("f-abhoer"), e, false);

    let lay_b = 236.0f32.min(gesamt.width() * 0.36);
    let lay_r = Rect::from_min_size(pos2(gesamt.right() - lay_b, bar_y), vec2(lay_b, bar_h));
    layout_leiste(ui, lay_r, id.with("f-layout"), e);

    // Hinweis / Zurück-Knopf dazwischen
    let mitte_l = abhoer_r.right() + gap;
    let mitte_r = lay_r.left() - gap;
    if mitte_r - mitte_l >= 96.0 {
        let mid_rect = Rect::from_min_max(pos2(mitte_l, bar_y), pos2(mitte_r, bar_y + bar_h));
        if let Some(vb_slot) = e.vollbild_slot {
            let txt = format!("Vollbild: {} — Zurück zu {}", e.slots[(vb_slot as usize).min(3)].kurz(), e.layout.name());
            if mini_schalter(ui, mid_rect, id.with("f-vb-zurueck"), &txt, "Vollbild beenden und Kombi-Ansicht zeigen", true, theme::akzent()) {
                e.vollbild_slot = None;
            }
        } else if e.abhoeren.ist_warnung() {
            let farbe = if e.abhoeren == AnalyseAbhoeren::Side { theme::red() } else { theme::amber() };
            let warn_txt = format!("Abhör-Modus aktiv: {} (Klick auf Stereo = Pass-Through)", e.abhoeren.name());
            widgets::text_gekuerzt(&p, mid_rect, Align2::CENTER_CENTER, &warn_txt, theme::schrift_semibold(theme::FS_KLEIN), farbe);
        } else {
            let info_txt = "Stereo Pass-Through · 1-Klick Vollbild pro Modul";
            widgets::text_gekuerzt(&p, mid_rect, Align2::CENTER_CENTER, info_txt, theme::schrift(theme::FS_KLEIN), theme::t_3());
        }
    }

    // 3. Modulares Analyse-Raster
    let body = Rect::from_min_max(pos2(gesamt.left(), bar_y + bar_h + gap), gesamt.max);
    let kacheln = raster_kacheln(body, e, false, 4);
    let kann_vollbild = e.layout != AnalyseLayout::Eins || e.vollbild_slot.is_some();
    for (slot, k_rect) in kacheln {
        modul_kachel(ui, k_rect, id.with(("f-slot", slot)), slot, e, &mut z, u, kann_vollbild, false);
    }
}
