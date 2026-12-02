//! Kopfleiste, Fußleiste, Analyzer- und Ausgangsfeld, Bereichsknopf und Pegelanzeige der
//! Multiband-Dynamik (`aussehen-multiband.md`, Abschnitt 7; Lagen in Anteilen der Fensterbreite).
//!
//! **Kopfleiste:** Lasche mit dem Zeichen von OSYNTH und dem Gerätenamen in der Kennfarbe,
//! Rückgängig und Wiederholen (lösen die Aktionen des Hauptfensters aus), A/B und Kopieren,
//! Presets (voriges, Name mit Menü, nächstes), Hilfe, rechts Vollbild bzw. Schließen.
//!
//! **Fußleiste:** links die Latenz; Modus (Dynamisch, Linear, Minimal), Überabtastung, Lookahead
//! für alle Bänder, Analyzer (überfahren klappt das Feld auf, Klick hält es), rechts Mix,
//! Eingang und Ausgang (klappen das Ausgangsfeld auf). Modus, Überabtastung und der
//! Lookahead-Schalter ändern die Latenz; ein Wechsel baut den Graphen neu. Sie sind deshalb
//! nicht automatisierbar und gehen nicht durch die Automation-Naht.
//!
//! **Vorbereitete Stellen** (im Vorbild vorhanden, hier ohne Entsprechung): MIDI Learn links in
//! der Fußleiste (OSYNTH automatisiert über die Spur; dort steht die Latenz), Fenstergröße ganz
//! rechts (das Fenster ist frei ziehbar), Panorama an Ein- und Ausgang (der Rechenkern hat keines).
use super::anzeige::Plan;
use super::teile;
use super::{BEREICH_NAMEN, BEREICHE, PAL, aendern, analyzer, hundertstel, lesen, setzen, zehntel, zustand, zustand_setzen};
use crate::eigen::bedien;
use crate::eigen::vorbild::{self, LaschenArt, ReglerBild, Symbol, heller, hex};
use crate::eigen::{Auftrag, Inhalt, Umfeld};
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Id, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use osynth_modell::{EQ_ANALYZER_NEIGUNGEN, EigenGeraet, MbEinstellung, MbModus, MbUeberabtastung, multiband_param as mp};
use std::sync::atomic::Ordering;

/// Lagen der Kopfleiste in Anteilen der Fensterbreite
const K_LASCHE: f32 = 0.31;
const K_RUECK: f32 = 0.369;
const K_WIEDER: f32 = 0.401;
const K_AB: f32 = 0.455;
const K_KOPIE: f32 = 0.484;
const K_PRESET_VOR: f32 = 0.56;
const K_PRESET: f32 = 0.70;
const K_PRESET_NACH: f32 = 0.84;
const K_HILFE: f32 = 0.92;
/// Lagen der Fußleiste
const F_MODUS: f32 = 0.22;
const F_OS: (f32, f32) = (0.394, 0.406);
const F_LOOKAHEAD: (f32, f32) = (0.54, 0.551);
const F_ANALYZER: f32 = 0.668;
const F_MIX: f32 = 0.828;
const F_EINGANG: f32 = 0.882;
const F_AUSGANG: f32 = 0.937;

const AUFLOESUNG_NAMEN: [&str; 4] = ["Niedrig", "Mittel", "Hoch", "Maximum"];
const TEMPO_NAMEN: [&str; 5] = ["Sehr langsam", "Langsam", "Mittel", "Schnell", "Sehr schnell"];

/// Kopfleiste. Liefert `true`, wenn der Schließen-Knopf geklickt wurde.
pub(crate) fn kopf(ui: &mut Ui, plan: &Plan, d: &mut Inhalt, u: &Umfeld) -> bool {
    let ctx = ui.ctx().clone();
    let p = ui.painter().with_clip_rect(plan.gesamt.intersect(ui.clip_rect()));
    let id = Id::unique(("osynth-mb-kopf", u.plugin_id));
    let kopf = plan.kopf;
    let cy = kopf.center().y;
    let b = plan.gesamt.width();
    ui.interact(kopf, id.with("flaeche"), Sense::click_and_drag());
    teile::verlauf_stufen(&p, kopf, &[(0.0, hex(0x2e2e2e)), (1.0, hex(0x424242))]);
    widgets::linie_h(&p, kopf.left(), kopf.right(), kopf.bottom() - 0.5, hex(0x1a1a1a));

    // --- Lasche: Zeichen von OSYNTH in Grau, Gerätename in der Kennfarbe
    let auslauf = 30.0;
    let lasche = Rect::from_min_max(pos2(kopf.left() - 2.0 * auslauf, kopf.top()), pos2(plan.x(K_LASCHE) - auslauf, kopf.bottom() + 2.0));
    vorbild::lasche(&p, &PAL, lasche, LaschenArt::Haengend, auslauf);
    let name = d.pl.name.clone();
    let schrift_name = theme::schrift_medium(theme::FS_ZAHL);
    let nb = malen::textbreite(&p, &name, schrift_name.clone());
    let zeichen_b = 82.0;
    let platz = lasche.right() - kopf.left() - 12.0;
    let ganz = platz >= zeichen_b + nb + 8.0;
    let x0 = kopf.left() + 13.0;
    if ganz {
        malen::text_gesperrt(&p, pos2(x0, cy + 0.5), Align2::LEFT_CENTER, "OSYNTH", theme::schrift_bold(theme::FS_BASIS), hex(0x9a9a9a), 2.6);
    }
    p.text(pos2(x0 + if ganz { zeichen_b } else { 0.0 }, cy), Align2::LEFT_CENTER, &name, schrift_name, if d.pl.umgangen { PAL.text_schwach } else { PAL.kennfarbe });

    // --- Rückgängig, Wiederholen: die Aktionen des Hauptfensters
    let knopf = |x: f32| Rect::from_center_size(pos2(x, cy), Vec2::splat(22.0));
    if vorbild::symbolknopf(ui, &PAL, id.with("rueck"), knopf(plan.x(K_RUECK)), Symbol::Rueckgaengig, "Rückgängig", Some(PAL.text), false).clicked() {
        crate::eigen::auftrag(&ctx, Auftrag::Aktion(crate::tasten::Taste::Rueckgaengig));
    }
    if vorbild::symbolknopf(ui, &PAL, id.with("wieder"), knopf(plan.x(K_WIEDER)), Symbol::Wiederholen, "Wiederholen", Some(PAL.text_schwach), false).clicked() {
        crate::eigen::auftrag(&ctx, Auftrag::Aktion(crate::tasten::Taste::Wiederholen));
    }

    // --- A/B: zwei Zustände vergleichen; Kopieren legt den hörbaren in den anderen
    let mut z = zustand(&ctx, u);
    // in einem schmalen Fenster rückt „voriges Preset“ hinter „Kopieren“
    let kopie_ende = plan.x(K_KOPIE) + malen::textbreite(&p, "Kopieren", theme::schrift(theme::FS_TEXT));
    let x_preset_vor = plan.x(K_PRESET_VOR).max(kopie_ende + 20.0);
    if let Some(EigenGeraet::Multiband(m)) = &mut d.pl.eigen {
        let ar = Rect::from_center_size(pos2(plan.x(K_AB), cy), vec2(34.0, 22.0));
        let resp = ui.interact(ar, id.with("ab"), Sense::click());
        let hilfe = if z.ab_b { "A/B: zu A wechseln" } else { "A/B: zu B wechseln" };
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hilfe));
        if resp.hovered() {
            p.rect_filled(ar, 4.0, heller(hex(0x3a3a3a), 14));
        }
        let font = theme::schrift(theme::FS_TEXT);
        let (fa, fb) = if z.ab_b { (PAL.text_aus, PAL.akzent) } else { (PAL.akzent, PAL.text_aus) };
        p.text(ar.center() - vec2(4.0, 0.0), Align2::RIGHT_CENTER, "A", font.clone(), fa);
        p.text(ar.center(), Align2::CENTER_CENTER, "/", font.clone(), PAL.text_schwach);
        p.text(ar.center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, "B", font, fb);
        if resp.clicked() {
            // der andere Zustand beginnt als Kopie des jetzigen
            // (die Ansicht des Fensters wechselt nicht mit)
            let (ansicht, analyzer) = (m.ansicht, m.analyzer);
            let anderer = z.ab.take().unwrap_or_else(|| m.clone());
            z.ab = Some(std::mem::replace(m, anderer));
            (m.ansicht, m.analyzer) = (ansicht, analyzer);
            z.ab_b = !z.ab_b;
            z.gewaehlt.clear();
        }
        resp.on_hover_text("Zwei Einstellungen vergleichen: Klick wechselt zwischen A und B");
        let gleich = z.ab.as_ref().is_none_or(|x| MbEinstellung { ansicht: m.ansicht, analyzer: m.analyzer, ..x.clone() } == *m);
        let kr = vorbild::textlink(ui, &PAL, id.with("kopie"), pos2(plan.x(K_KOPIE), cy), Align2::LEFT_CENTER, "Kopieren", "A/B kopieren", PAL.text, !gleich || z.ab.is_none());
        if kr.clicked() {
            z.ab = Some(m.clone());
        }
        kr.on_hover_text(if z.ab_b { "Kopiert B nach A" } else { "Kopiert A nach B" });
    }
    zustand_setzen(&ctx, u, z);

    // --- Presets: voriges, Name mit Menü, nächstes
    let aktiv = crate::presets::aktives_preset(&ctx, &d.pl.id);
    let label = aktiv.clone().unwrap_or_else(|| "Grundeinstellung".to_string());
    let mut schritt = 0i32;
    // gefüllte Dreiecke wie im Vorbild
    for (r, richtung, name, salz) in [(knopf(x_preset_vor), -1i32, "Voriges Preset", "preset-vor"), (knopf(plan.x(K_PRESET_NACH)), 1, "Nächstes Preset", "preset-nach")] {
        let resp = ui.interact(r, id.with(salz), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        if resp.hovered() {
            p.rect_filled(r, 4.0, heller(hex(0x3a3a3a), 14));
        }
        let (c, s) = (r.center(), richtung as f32);
        p.add(egui::Shape::convex_polygon(vec![c + vec2(-3.5 * s, -5.5), c + vec2(-3.5 * s, 5.5), c + vec2(3.5 * s, 0.0)], if resp.hovered() { PAL.text_hell } else { PAL.text }, Stroke::NONE));
        if resp.clicked() {
            schritt = richtung;
        }
        resp.on_hover_text(name);
    }
    if schritt != 0 {
        let liste = crate::presets::geraet_listen(d.pl);
        if !liste.is_empty() {
            let i = aktiv.as_ref().and_then(|a| liste.iter().position(|n| n == a));
            let n = liste.len() as i32;
            let ziel = match i {
                Some(i) => (i as i32 + schritt).rem_euclid(n),
                None if schritt > 0 => 0,
                None => n - 1,
            } as usize;
            if let Ok(preset) = crate::presets::geraet_laden(d.pl, &liste[ziel]) {
                let mut ok = false;
                super::ansicht_behalten(d.pl, |pl| ok = crate::presets::preset_anwenden(&preset, pl, |_, _| Ok(())).is_ok());
                if ok {
                    crate::presets::aktives_preset_setzen(&ctx, &d.pl.id, Some(liste[ziel].clone()));
                }
            }
        }
    }
    let pname = format!("Preset: {label}");
    let pr = vorbild::textlink(ui, &PAL, id.with("preset"), pos2(plan.x(K_PRESET), cy), Align2::CENTER_CENTER, &label, &pname, PAL.text, true);
    egui::Popup::menu(&pr).frame(malen::menue_rahmen()).gap(theme::abstand::XS).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).width(264.0).show(|ui| {
        // ein Preset ändert den Klang, nicht die Ansicht des Fensters
        super::ansicht_behalten(d.pl, |pl| crate::presets::geraet_preset_popup(ui, pl, id.with("preset-eingabe")));
    });

    // --- Hilfe
    let hr = vorbild::textlink(ui, &PAL, id.with("hilfe"), pos2(plan.x(K_HILFE), cy), Align2::CENTER_CENTER, "Hilfe", "Hilfe", PAL.text, true);
    let fest = matches!(&d.pl.eigen, Some(EigenGeraet::Multiband(m)) if m.ansicht.bereich_fest);
    let mut fest_umschalten = false;
    egui::Popup::menu(&hr).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(330.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(330.0 - theme::abstand::L);
        malen::menue_titel(ui, "Anzeige");
        if malen::menue_eintrag(ui, "Anzeigebereich wächst von selbst", if fest { "" } else { malen::HAKEN }, true).clicked() {
            fest_umschalten = true;
        }
        malen::menue_trenner(ui);
        malen::menue_titel(ui, "Bedienung");
        for zeile in [
            "Klick ins leere Display legt das erste Band an",
            "Doppelklick, + oben oder Ziehen an der gelben Kurve: weiteres Band",
            "Punkt ziehen: Lage und Pegel (Alt: beide Richtungen zugleich)",
            "Mausrad oder Strg + senkrecht ziehen: Breite",
            "Gestrichelte Linien ziehen: einzelne Grenze",
            "Doppelklick auf Regler, Punkt oder Linie: Wert tippen",
            "Strg-Klick auf einen Regler: Standardwert",
        ] {
            malen::menue_eintrag(ui, zeile, "", false);
        }
    });
    if fest_umschalten && let Some(EigenGeraet::Multiband(m)) = &mut d.pl.eigen {
        m.ansicht.bereich_fest = !fest;
    }

    // --- rechts: Schließen (eingebettet) bzw. Vollbild (echtes Fenster); bei breitem Fenster davor die Sidechain
    let rechts = Rect::from_center_size(pos2(plan.gesamt.right() - 19.0, cy), Vec2::splat(22.0));
    let mut zu = false;
    if d.schliessbar {
        zu = vorbild::symbolknopf(ui, &PAL, id.with("zu"), rechts, Symbol::Kreuz, "Fenster schließen", Some(PAL.text), false).clicked();
    } else if vorbild::symbolknopf(ui, &PAL, id.with("vollbild"), rechts, Symbol::Vollbild, "Vollbild", Some(PAL.text), false).clicked() {
        crate::eigen::auftrag(&ctx, Auftrag::Vollbild(d.pl.id.clone()));
    }
    if b >= 1080.0 {
        let text = format!("SC: {}", crate::geraete::sidechain_text(d.pl, d.sc_wahl));
        let sr = vorbild::textlink(ui, &PAL, id.with("sidechain"), pos2(plan.x(K_HILFE) - 34.0, cy), Align2::RIGHT_CENTER, &text, "Sidechain im Kopf", if d.pl.sidechain.is_empty() { PAL.text_schwach } else { PAL.text }, true);
        egui::Popup::menu(&sr).frame(malen::menue_rahmen()).gap(theme::abstand::XS).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).width(260.0).show(|ui| {
            crate::geraete::sidechain_menue(ui, d.pl, d.sc_wahl);
        });
        sr.on_hover_text("Sidechain-Quelle des Geräts: für Bänder, die auf „Extern“ stehen, und für den Analyzer");
    }
    zu
}

/// Wo die Einträge der Fußleiste liegen (x in Punkten).
struct Lagen {
    /// Mitte des Modus
    modus: f32,
    /// Ende des Vorsatzes, Anfang des Werts
    os: (f32, f32),
    lookahead: (f32, f32),
    /// Ende des Vorsatzes; der Wert steht dahinter
    analyzer: f32,
    /// Mitten der drei Werte und ihre Breite
    mix: f32,
    eingang: f32,
    ausgang: f32,
    wert_b: f32,
}

/// „Vor+Nach+SC“ bzw. „Aus“
fn analyzer_text(m: &MbEinstellung) -> String {
    let teile: Vec<&str> = [(m.analyzer.vor, "Vor"), (m.analyzer.nach, "Nach"), (m.analyzer.sidechain, "SC")].iter().filter(|t| t.0).map(|t| t.1).collect();
    if teile.is_empty() { "Aus".to_string() } else { teile.join("+") }
}

/// Eintrag der Fußleiste „Vorsatz: Wert“ mit Auswahlmenü. Liefert die neue Wahl.
#[allow(clippy::too_many_arguments)]
fn wahl_eintrag(ui: &mut Ui, id: Id, x_vorsatz_ende: f32, x_wert: f32, cy: f32, vorsatz: &str, namen: &[&str], aktuell: usize) -> Option<usize> {
    let p = ui.painter().clone();
    p.text(pos2(x_vorsatz_ende, cy), Align2::RIGHT_CENTER, format!("{vorsatz}:"), theme::schrift(theme::FS_TEXT), PAL.text_schwach);
    let name = format!("{vorsatz}: {}", namen[aktuell]);
    let resp = vorbild::textlink(ui, &PAL, id, pos2(x_wert, cy), Align2::LEFT_CENTER, namen[aktuell], &name, PAL.text, true);
    let mut wahl = None;
    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(180.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(180.0 - theme::abstand::L);
        malen::menue_titel(ui, vorsatz);
        for (i, n) in namen.iter().enumerate() {
            if bedien::eintrag(ui, n, i == aktuell).clicked() {
                wahl = Some(i);
                ui.close();
            }
        }
    });
    wahl.filter(|w| *w != aktuell)
}

/// Fußleiste samt ihren Aufklappfeldern, Bereichsknopf und Pegelanzeige. Liefert `true`, wenn
/// „Umgehen“ geklickt wurde.
pub(crate) fn fuss(ui: &mut Ui, plan: &Plan, m: &mut MbEinstellung, u: &Umfeld) -> bool {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let id = Id::unique(("osynth-mb-fuss", u.plugin_id));
    let fuss = plan.fuss;
    let cy = fuss.center().y + 0.5;
    let breit = plan.gesamt.width() >= 800.0;
    // Lagen der Einträge: an den Stellen des Vorbilds; in einem schmalen Fenster der Reihe nach
    // von links, die drei Werte rechts in festem Abstand vom Rand
    let (li, re) = (fuss.left(), plan.display.right());
    let lage = if breit {
        Lagen { modus: plan.x(F_MODUS), os: (plan.x(F_OS.0), plan.x(F_OS.1)), lookahead: (plan.x(F_LOOKAHEAD.0), plan.x(F_LOOKAHEAD.1)), analyzer: plan.x(F_ANALYZER), mix: plan.x(F_MIX), eingang: plan.x(F_EINGANG), ausgang: plan.x(F_AUSGANG), wert_b: plan.gesamt.width() * 0.046 }
    } else {
        Lagen { modus: li + 46.0, os: (li + 150.0, li + 156.0), lookahead: (li + 262.0, li + 268.0), analyzer: li + 356.0, mix: re - 112.0, eingang: re - 68.0, ausgang: re - 22.0, wert_b: 42.0 }
    };

    bereichsknopf(ui, plan, m, id);
    pegel(ui, plan, u, id.with("pegel"));

    vorbild::fussleiste(&p, &PAL, fuss);
    ui.interact(fuss, id.with("flaeche"), Sense::click_and_drag());
    let font = theme::schrift(theme::FS_TEXT);

    // --- Latenz (an der Stelle, an der das Vorbild MIDI Learn hat)
    let rate = u.geteilt.map(|t| t.anzeige.abtastrate.load(Ordering::Relaxed)).filter(|r| *r > 0).unwrap_or(48_000) as f64;
    let latenz = osynth_geraete::multiband::latenz_samples(m, rate);
    if breit {
        let ms = latenz as f64 / rate * 1000.0;
        let text = if latenz == 0 { "Latenz 0 ms".to_string() } else { format!("Latenz {} ms", theme::zahl(ms, if ms < 10.0 { 1 } else { 0 })) };
        let r = Rect::from_min_max(pos2(plan.x(0.014), fuss.top() + 2.0), pos2(lage.modus - 50.0, fuss.bottom() - 1.0));
        let resp = ui.interact(r, id.with("latenz"), Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
        widgets::text_gekuerzt(&p, r, Align2::LEFT_CENTER, &text, font.clone(), PAL.text_schwach);
        resp.on_hover_text(format!("{latenz} Samples. Die Latenz hängt nur von Modus, Überabtastung und dem Lookahead-Schalter ab; die Engine gleicht sie aus."));
    }

    // --- Modus
    {
        let name = format!("Modus: {}", m.modus.name());
        let mr = vorbild::textlink(ui, &PAL, id.with("modus"), pos2(lage.modus, cy), Align2::CENTER_CENTER, m.modus.name(), &name, PAL.text, true);
        let mut wahl = None;
        egui::Popup::menu(&mr).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(180.0).show(|ui| {
            malen::menue_buendig(ui);
            ui.set_min_width(180.0 - theme::abstand::L);
            malen::menue_titel(ui, "Modus");
            for (i, n) in MbModus::NAMEN.iter().enumerate() {
                if bedien::eintrag(ui, n, i == m.modus as usize).clicked() {
                    wahl = Some(i);
                    ui.close();
                }
            }
        });
        if let Some(i) = wahl {
            m.modus = MbModus::aus_index(i);
        }
        mr.on_hover_text(match m.modus {
            MbModus::Dynamisch => "Dynamisch: keine Aufteilung, jedes Band ist ein Filter, das dem Pegel folgt. Ohne Pegeländerung neutral.",
            MbModus::Linear => "Linear: linearphasige Bandfilter. Keine Phasenänderung, dafür mehr Latenz.",
            MbModus::Minimal => "Minimal: klassische Frequenzweiche mit festen Phasendrehungen an den Grenzen.",
        });
    }

    // --- Überabtastung, Lookahead
    if let Some(i) = wahl_eintrag(ui, id.with("os"), lage.os.0, lage.os.1, cy, if breit { "Überabtastung" } else { "Überabt." }, &MbUeberabtastung::NAMEN, m.ueberabtastung as usize) {
        m.ueberabtastung = MbUeberabtastung::aus_index(i);
    }
    {
        p.text(pos2(lage.lookahead.0, cy), Align2::RIGHT_CENTER, "Lookahead:", font.clone(), PAL.text_schwach);
        let wert = if m.lookahead_an { "An" } else { "Aus" };
        let name = format!("Lookahead: {wert}");
        let lr = vorbild::textlink(ui, &PAL, id.with("lookahead"), pos2(lage.lookahead.1, cy), Align2::LEFT_CENTER, wert, &name, PAL.text, true);
        if lr.clicked() {
            m.lookahead_an = !m.lookahead_an;
        }
        lr.on_hover_text("Lookahead für alle Bänder. Aus: keine Latenz in den Modi Dynamisch und Minimal; die Werte der Bänder ruhen.");
    }

    // --- Analyzer: Vorsatz grau, Wert in einem Feld; überfahren klappt das Feld auf
    let wert = analyzer_text(m);
    let wert_b = malen::textbreite(&p, &wert, font.clone()).max(54.0);
    let ar = Rect::from_min_size(pos2(lage.analyzer + 5.0, fuss.top() + 2.5), vec2(wert_b + 18.0, fuss.height() - 5.0));
    let aresp = ui.interact(ar, id.with("analyzer"), Sense::click());
    let aname = format!("Analyzer: {wert}");
    aresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &aname));
    let afeld = Rect::from_min_max(pos2(ar.center().x - 88.0, fuss.top() - 112.0), pos2(ar.center().x + 88.0, fuss.top()));
    let a_offen = vorbild::aufklappen(ui, super::analyzer_feld_id(u.plugin_id), &aresp, afeld);
    p.text(pos2(lage.analyzer, cy), Align2::RIGHT_CENTER, "Analyzer:", font.clone(), PAL.text_schwach);
    if aresp.hovered() || a_offen {
        p.rect_filled(ar, 4.0, heller(PAL.leiste, 22));
        p.rect_stroke(ar, 4.0, Stroke::new(1.0, hex(0x161616)), egui::StrokeKind::Outside);
    }
    p.text(ar.center(), Align2::CENTER_CENTER, &wert, font.clone(), PAL.text);
    if zustand(&ctx, u).eingefroren {
        vorbild::strich_ueber(&p, ar.left() + 4.0, ar.right() - 4.0, fuss.top() - 1.0, PAL.blau);
    }

    // --- Mix, Eingang, Ausgang: Werte in der Leiste (senkrecht ziehen stellt, Doppelklick tippt), darüber das Ausgangsfeld
    let mut antwort: Option<egui::Response> = None;
    let mut tipp_offen = false;
    for (k, x, name) in [(mp::MIX, lage.mix, "Mix"), (mp::EINGANG, lage.eingang, "Eingang"), (mp::AUSGANG, lage.ausgang, "Ausgang")] {
        let bereich = mp::bereich(k).expect("globaler Parameter");
        let modell = lesen(m, k);
        let gez = crate::eigen::zeigen(&ctx, u.plugin_id, k, bereich.normiert(modell));
        let text = bereich.text(bereich.wert(gez));
        let r = Rect::from_center_size(pos2(x, cy - 0.5), vec2(lage.wert_b, fuss.height() - 5.0));
        let wid = id.with(("wert", k));
        let zahl = wid.with("zahl");
        let resp = ui.interact(r, wid, Sense::click_and_drag());
        let beschriftung = format!("{name}: {text}");
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &beschriftung));
        if resp.dragged() {
            let fein = ui.input(|i| i.modifiers.shift);
            let rid = wid.with("roh");
            let mut roh: f64 = if resp.drag_started() { modell } else { ctx.data(|d| d.get_temp(rid)).unwrap_or(modell) };
            let schritt = if k == mp::MIX { 0.005 } else { 0.1 } * if fein { 0.1 } else { 1.0 };
            let delta = if resp.drag_started() { resp.total_drag_delta().unwrap_or_else(|| resp.drag_delta()) } else { resp.drag_delta() };
            roh = bereich.begrenzen(roh - delta.y as f64 * schritt);
            ctx.data_mut(|d| d.insert_temp(rid, roh));
            aendern(&ctx, m, u, &resp, k, if k == mp::MIX { hundertstel(roh) } else if fein { hundertstel(roh) } else { zehntel(roh) });
            gegenlaeufig(&ctx, m, u, &resp, k, modell);
        }
        if resp.double_clicked() {
            bedien::eingabe_starten(&ctx, zahl, &bedien::eingabe_text(modell, &bereich));
        }
        if bedien::eingabe_bei(&ctx, zahl) {
            tipp_offen = true;
            if let Some(w) = bedien::zahlenfeld(ui, r.expand2(vec2(6.0, 0.0)), zahl, name, "", modell, &bereich, PAL.text_hell).wert {
                aendern(&ctx, m, u, &resp, k, w);
            }
        } else {
            p.text(r.center(), Align2::CENTER_CENTER, &text, font.clone(), if resp.hovered() || resp.dragged() { PAL.text_hell } else { PAL.text });
        }
        antwort = Some(match antwort {
            Some(a) => a.union(resp),
            None => resp,
        });
    }
    let oresp = antwort.expect("drei Werte");
    let ofeld = Rect::from_min_max(pos2(plan.display.right() - 140.0, fuss.top() - 104.0), pos2(plan.display.right() - 2.0, fuss.top()));
    let o_offen = !tipp_offen && vorbild::aufklappen(ui, super::ausgang_feld_id(u.plugin_id), &oresp, ofeld);
    if u.umgangen {
        // roter Strich über dem Ausgang: Das Gerät ist umgangen
        vorbild::strich_ueber(&p, lage.mix - 22.0, lage.ausgang + 22.0, fuss.top() - 1.0, PAL.rot_hell);
    }

    // --- Aufklappfelder (liegen über allem anderen im Fenster)
    if a_offen {
        analyzerfeld(ui, afeld, m, u);
    }
    let mut umgehen = false;
    if o_offen {
        umgehen = ausgangsfeld(ui, ofeld, m, u);
    }
    umgehen
}

/// Bereichsknopf oben rechts über der gelben Skala: „12 dB“, Auswahl ±3, ±6, ±12, ±30 dB.
fn bereichsknopf(ui: &mut Ui, plan: &Plan, m: &mut MbEinstellung, id: Id) {
    let ctx = ui.ctx().clone();
    let bereich_db = m.ansicht.gueltig().bereich_db;
    let r = Rect::from_min_max(pos2(plan.display.right() - 66.0, plan.display.top() + 8.5), pos2(plan.display.right() - 22.0, plan.display.top() + 26.5));
    let resp = ui.interact(r, id.with("bereich"), Sense::click());
    let i = BEREICHE.iter().position(|v| *v == bereich_db).unwrap_or(2);
    let name = format!("Anzeigebereich: {}", BEREICH_NAMEN[i]);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &name));
    let offen = egui::Popup::is_id_open(&ctx, egui::Popup::default_response_id(&resp));
    let p = ui.painter();
    vorbild::schatten(p, r, 4.0, vec2(0.0, 1.0), 4.0, egui::Color32::from_black_alpha(90));
    p.rect_filled(r, 4.0, if resp.hovered() || offen { heller(PAL.feld, 14) } else { PAL.feld });
    p.text(r.center(), Align2::CENTER_CENTER, format!("{} dB", theme::zahl(bereich_db, 0)), theme::schrift_medium(theme::FS_NEBEN), hex(0xfacb2a));
    let mut wahl = None;
    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(150.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(150.0 - theme::abstand::L);
        malen::menue_titel(ui, "Anzeigebereich");
        for (k, n) in BEREICH_NAMEN.iter().enumerate() {
            if bedien::eintrag(ui, n, k == i).clicked() {
                wahl = Some(k);
                ui.close();
            }
        }
    });
    if let Some(k) = wahl {
        m.ansicht.bereich_db = BEREICHE[k];
    }
}

/// Zeile „Name: Wert“ im Analyzer-Feld; Klick auf den Wert öffnet die Auswahl.
fn wahlzeile(ui: &mut Ui, rect: Rect, id: Id, name: &str, namen: &[String], aktuell: usize) -> Option<usize> {
    let p = ui.painter().clone();
    p.text(pos2(rect.left() + 62.0, rect.center().y), Align2::RIGHT_CENTER, format!("{name}:"), theme::schrift(theme::FS_NEBEN), PAL.text_schwach);
    let text = namen.get(aktuell).cloned().unwrap_or_default();
    let wr = Rect::from_min_max(pos2(rect.left() + 68.0, rect.top()), rect.max);
    let resp = ui.interact(wr, id, Sense::click());
    let beschriftung = format!("Analyzer {name}: {text}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &beschriftung));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    if resp.hovered() || offen {
        p.rect_filled(wr, 4.0, heller(PAL.klappe, 18));
    }
    p.text(wr.center(), Align2::CENTER_CENTER, &text, theme::schrift(theme::FS_NEBEN), PAL.text);
    let mut wahl = None;
    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(170.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(170.0 - theme::abstand::L);
        malen::menue_titel(ui, name);
        for (i, n) in namen.iter().enumerate() {
            if bedien::eintrag(ui, n, i == aktuell).clicked() {
                wahl = Some(i);
                ui.close();
            }
        }
    });
    wahl
}

/// Analyzer-Feld: Quellen (Vor, Nach, SC), Einfrieren, darunter Auflösung, Tempo, Neigung.
fn analyzerfeld(ui: &mut Ui, rect: Rect, m: &mut MbEinstellung, u: &Umfeld) {
    let ctx = ui.ctx().clone();
    let id = Id::unique(("osynth-mb-analyzerfeld", u.plugin_id));
    vorbild::aufklappfeld(ui, &PAL, id, rect, 8.0);
    let o = rect.min;
    let mut z = zustand(&ctx, u);
    let schalter = |x: f32, b: f32| Rect::from_min_size(pos2(o.x + x, o.y + 12.0), vec2(b, 22.0));
    let gelb = PAL.akzent;
    if vorbild::leuchtschalter(ui, &PAL, id.with("vor"), schalter(10.0, 40.0), None, "Vor", "Analyzer: Spektrum vor der Bearbeitung", m.analyzer.vor, gelb).clicked() {
        m.analyzer.vor = !m.analyzer.vor;
    }
    if vorbild::leuchtschalter(ui, &PAL, id.with("nach"), schalter(54.0, 46.0), None, "Nach", "Analyzer: Spektrum nach der Bearbeitung", m.analyzer.nach, gelb).clicked() {
        m.analyzer.nach = !m.analyzer.nach;
    }
    let sc = vorbild::leuchtschalter(ui, &PAL, id.with("sc"), schalter(104.0, 36.0), None, "SC", "Analyzer: Spektrum der Sidechain", m.analyzer.sidechain, gelb);
    if sc.clicked() {
        m.analyzer.sidechain = !m.analyzer.sidechain;
    }
    sc.on_hover_text(if u.sidechain_gewaehlt { "Zeigt das Spektrum der Sidechain" } else { "Zeigt das Spektrum der Sidechain, sobald eine Sidechain-Quelle gewählt ist (Expertenteil)" });
    let er = vorbild::leuchtschalter(ui, &PAL, id.with("einfrieren"), schalter(144.0, 24.0), Some(Symbol::Schneeflocke), "", "Einfrieren", z.eingefroren, PAL.blau);
    if er.clicked() {
        z.eingefroren = !z.eingefroren;
    }
    er.on_hover_text("Einfrieren: Das Spektrum fällt nicht mehr und baut ein Maximum auf");
    zustand_setzen(&ctx, u, z);

    let zeile = |k: usize| Rect::from_min_size(pos2(o.x + 10.0, o.y + 42.0 + 21.0 * k as f32), vec2(rect.width() - 20.0, 20.0));
    let namen: Vec<String> = AUFLOESUNG_NAMEN.iter().map(|s| s.to_string()).collect();
    if let Some(w) = wahlzeile(ui, zeile(0), id.with("aufloesung"), "Auflösung", &namen, (m.analyzer.aufloesung as usize).min(3)) {
        m.analyzer.aufloesung = w as u8;
    }
    let namen: Vec<String> = TEMPO_NAMEN.iter().map(|s| s.to_string()).collect();
    if let Some(w) = wahlzeile(ui, zeile(1), id.with("tempo"), "Tempo", &namen, (m.analyzer.tempo as usize).min(4)) {
        m.analyzer.tempo = w as u8;
    }
    let neigungen: Vec<String> = EQ_ANALYZER_NEIGUNGEN.iter().map(|n| format!("{} dB/Okt", theme::zahl(*n, 1))).collect();
    let i = EQ_ANALYZER_NEIGUNGEN.iter().position(|n| *n == m.analyzer.neigung).unwrap_or(3);
    if let Some(w) = wahlzeile(ui, zeile(2), id.with("neigung"), "Neigung", &neigungen, i) {
        m.analyzer.neigung = EQ_ANALYZER_NEIGUNGEN[w];
    }
}

/// Mit Alt stellen sich Eingang und Ausgang gegenläufig (wie im Vorbild): Hat sich der eine
/// von `vorher` auf seinen jetzigen Wert bewegt, geht der andere um denselben Betrag zurück.
fn gegenlaeufig(ctx: &egui::Context, m: &mut MbEinstellung, u: &Umfeld, resp: &egui::Response, k: u32, vorher: f64) {
    let anderer = match k {
        mp::EINGANG => mp::AUSGANG,
        mp::AUSGANG => mp::EINGANG,
        _ => return,
    };
    if !ctx.input(|i| i.modifiers.alt) {
        return;
    }
    let d = lesen(m, k) - vorher;
    if d != 0.0 {
        aendern(ctx, m, u, resp, anderer, hundertstel(lesen(m, anderer) - d));
    }
}

/// Fläche des Ausgangsfelds wie im Vorbild: unten bündig mit der Fußleiste, oben zwei Bögen
/// um die beiden Regler (`mitten`, `radius`), dazwischen und außen eine niedrigere Schulter.
fn bogenfeld(ui: &mut Ui, id: Id, rect: Rect, mitten: [egui::Pos2; 2], radius: f32) {
    // auch Ziehen abfangen: egui reicht es sonst an eine ziehbare Fläche darunter durch
    ui.interact(rect, id.with("flaeche"), Sense::click_and_drag());
    let p = ui.painter();
    let schulter = rect.top() + 26.0;
    let ecke = 6.0f32;
    let n = (rect.width() / 1.5).ceil().max(8.0) as usize;
    let oben: Vec<egui::Pos2> = (0..=n)
        .map(|i| {
            let x = rect.left() + rect.width() * i as f32 / n as f32;
            let mut y = schulter;
            for c in mitten {
                let dx = (x - c.x).abs();
                if dx < radius {
                    y = y.min(c.y - (radius * radius - dx * dx).sqrt());
                }
            }
            // runde Ecken an den Schultern
            let d = (rect.left() + ecke - x).max(x - (rect.right() - ecke)).clamp(0.0, ecke);
            if d > 0.0 && y >= schulter - 0.01 {
                y += ecke - (ecke * ecke - d * d).sqrt();
            }
            pos2(x, y)
        })
        .collect();
    let unten: Vec<egui::Pos2> = oben.iter().map(|q| pos2(q.x, rect.bottom())).collect();
    vorbild::schatten(p, Rect::from_min_max(pos2(rect.left(), schulter), rect.max), 8.0, vec2(0.0, 3.0), 16.0, egui::Color32::from_black_alpha(150));
    vorbild::flaeche_zwischen(p, &oben, &unten, |_| PAL.klappe, |_| PAL.klappe);
    let (erster, letzter) = (oben[0], oben[n]);
    p.line_segment([erster, pos2(rect.left(), rect.bottom())], Stroke::new(1.0, PAL.leiste_kante));
    p.line_segment([letzter, pos2(rect.right(), rect.bottom())], Stroke::new(1.0, PAL.leiste_kante));
    p.add(egui::Shape::line(oben, Stroke::new(1.0, PAL.leiste_kante)));
}

/// Ausgangsfeld: Eingangs- und Ausgangspegel als Regler, darunter „Gerät umgehen“ und der
/// Mix-Schieber (0 bis 200 %). Liefert `true`, wenn „Umgehen“ geklickt wurde.
fn ausgangsfeld(ui: &mut Ui, rect: Rect, m: &mut MbEinstellung, u: &Umfeld) -> bool {
    let ctx = ui.ctx().clone();
    let id = Id::unique(("osynth-mb-ausgangsfeld", u.plugin_id));
    let regler_y = rect.top() + 36.0;
    bogenfeld(ui, id, rect, [pos2(rect.left() + 37.0, regler_y), pos2(rect.left() + 101.0, regler_y)], 34.0);
    let p = ui.painter().clone();
    let anker = pos2(rect.center().x, rect.top() - 44.0);
    for (k, x, name, kurz) in [(mp::EINGANG, 37.0, "Eingang", "EIN"), (mp::AUSGANG, 101.0, "Ausgang", "AUS")] {
        let mitte = pos2(rect.left() + x, rect.top() + 36.0);
        let bereich = mp::bereich(k).expect("Pegel");
        let modell = lesen(m, k);
        let gez = crate::eigen::zeigen(&ctx, u.plugin_id, k, bereich.normiert(modell));
        let rid = id.with(("regler", k));
        let zahl = rid.with("zahl");
        let bild = ReglerBild::neu(mitte, 38.0, PAL.akzent);
        let (resp, neu) = teile::regler_grau(ui, &PAL, rid, &bild, 52.0, name, modell, gez, bereich.normiert(bereich.standard));
        if resp.changed() {
            crate::eigen::bedient(&ctx, &resp, u.plugin_id, k, gez, neu);
            let fein = ui.input(|i| i.modifiers.shift);
            setzen(m, k, if fein { hundertstel(bereich.wert(neu)) } else { zehntel(bereich.wert(neu)) });
            gegenlaeufig(&ctx, m, u, &resp, k, modell);
        }
        if resp.double_clicked() {
            bedien::eingabe_starten(&ctx, zahl, &bedien::eingabe_text(modell, &bereich));
        }
        if bedien::eingabe_bei(&ctx, zahl) {
            if let Some(w) = bedien::zahlenfeld(ui, Rect::from_center_size(mitte, vec2(56.0, 20.0)), zahl, name, "", modell, &bereich, PAL.text_hell).wert {
                aendern(&ctx, m, u, &resp, k, w);
            }
        } else if resp.hovered() || resp.dragged() {
            vorbild::wertfeld(ui, &PAL, anker, &[name, &bereich.text(lesen(m, k))]);
        }
        p.text(pos2(mitte.x, rect.top() + 68.0), Align2::CENTER_CENTER, kurz, theme::schrift_medium(theme::FS_MIKRO), PAL.mikro);
    }
    // Gerät umgehen
    let ur = Rect::from_min_size(pos2(rect.left() + 10.0, rect.top() + 78.0), vec2(26.0, 18.0));
    let umgehen = vorbild::symbolknopf(ui, &PAL, id.with("umgehen"), ur, Symbol::Umgehen, if u.umgangen { "Einschalten" } else { "Umgehen" }, u.umgangen.then_some(PAL.rot_hell), true).clicked();
    // Mix
    let bereich = mp::bereich(mp::MIX).expect("Mix");
    let modell = lesen(m, mp::MIX);
    let gez = crate::eigen::zeigen(&ctx, u.plugin_id, mp::MIX, bereich.normiert(modell));
    let sr = Rect::from_min_max(pos2(rect.left() + 44.0, rect.top() + 79.0), pos2(rect.right() - 10.0, rect.top() + 95.0));
    let (resp, neu) = teile::schieber_flach(ui, &PAL, id.with("mix"), sr, "Mix", modell, gez, bereich.normiert(bereich.standard));
    if resp.changed() {
        crate::eigen::bedient(&ctx, &resp, u.plugin_id, mp::MIX, gez, neu);
        setzen(m, mp::MIX, hundertstel(bereich.wert(neu)));
    }
    if resp.hovered() || resp.dragged() {
        vorbild::wertfeld(ui, &PAL, anker, &["Mix", &bereich.text(lesen(m, mp::MIX))]);
    }
    resp.on_hover_text("Mix skaliert die Pegeländerung aller Bänder: 0 % = keine, 100 % = wie eingestellt, 200 % = doppelt");
    umgehen
}

/// Pegelanzeige des Ausgangs: zwei Balken aus Segmenten rechts vom Display auf der grauen
/// Skala, darüber der höchste Wert (Klick setzt ihn zurück). Ohne Daten aus der Engine bleibt
/// sie dunkel.
fn pegel(ui: &mut Ui, plan: &Plan, u: &Umfeld, id: Id) {
    let ctx = ui.ctx().clone();
    let mut z = zustand(&ctx, u);
    let bild = ctx.cumulative_frame_nr();
    if z.pegel_bild != bild {
        z.pegel_bild = bild;
        let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
        for i in 0..2 {
            let neu = u.geteilt.map(|t| widgets::lin_zu_db(t.anzeige.aus_spitze[i].tauschen(0.0))).unwrap_or(-144.0);
            z.pegel_db[i] = widgets::ruecklauf(z.pegel_db[i], neu, dt);
            z.halt[i].schritt(neu, dt);
            z.max_db = z.max_db.max(neu);
        }
    }
    let p = ui.painter().clone();
    let streifen = plan.meter;
    p.rect_filled(streifen, 0.0, PAL.schacht);
    let (oben, unten) = (streifen.top() + 22.0, streifen.bottom());
    let r = streifen.right();
    let balken = [Rect::from_min_max(pos2(r - 25.0, oben), pos2(r - 13.0, unten)), Rect::from_min_max(pos2(r - 11.5, oben), pos2(r, unten))];
    let anteil = |db: f32, b: Rect| ((b.bottom() - analyzer::y_grau(plan, db)) / b.height()).clamp(0.0, 1.0);
    for i in 0..2 {
        let b = crate::eigen::kurve::auf_pixel(balken[i], ui.pixels_per_point());
        vorbild::meter(&p, &PAL, b, anteil(z.pegel_db[i], b), Some(anteil(z.halt[i].db, b)).filter(|a| *a > 0.0), Some((3.0, 1.0)));
    }
    // höchster Wert über den Balken
    let zr = Rect::from_min_max(pos2(streifen.left(), streifen.top() + 2.0), pos2(streifen.right(), streifen.top() + 18.0));
    let resp = ui.interact(zr, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Spitzenwert Ausgang"));
    let max = z.max_db as f64;
    let text = if max <= -120.0 { "−∞".to_string() } else { theme::zahl(max, if max > -10.0 { 1 } else { 0 }) };
    p.text(zr.center(), Align2::CENTER_CENTER, text, theme::schrift(theme::FS_MIKRO), if max > 0.0 { PAL.rot_hell } else if resp.hovered() { PAL.text } else { hex(0x7b7b7b) });
    if resp.clicked() {
        z.max_db = -144.0;
    }
    resp.on_hover_text("Höchster Pegel am Ausgang. Klick setzt zurück.");
    if z.pegel_db.iter().any(|d| *d > analyzer::BODEN_DB - 8.0) || z.halt.iter().any(|h| h.db > analyzer::BODEN_DB - 8.0) {
        ctx.request_repaint();
    }
    zustand_setzen(&ctx, u, z);
}
