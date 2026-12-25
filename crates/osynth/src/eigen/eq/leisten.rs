//! Kopfzone, Fußleiste, Ausgangs- und Analyzer-Feld und Pegelanzeige des Kanal-EQ
//! (`aussehen-eq.md`, Abschnitt 7; Lagen in Anteilen der Fensterbreite).
//!
//! **Kopfzone:** Lasche mit dem Zeichen von OSYNTH und dem Gerätenamen, Rückgängig und
//! Wiederholen (lösen die Aktionen des Hauptfensters aus), A/B und Kopieren, Presets (voriges,
//! Name mit Menü, nächstes), Hilfe, Sidechain-Quelle des Geräts, rechts Vollbild bzw. Schließen.
//!
//! **Fußleiste:** links Phasenmodus, bei linearer Phase die Auflösung, dahinter die Latenz;
//! Instanzknopf als Lasche in der Mitte; Analyzer (überfahren klappt das Feld auf, Klick hält
//! es); Charakter; Umgehen; Gain-Skalierung und Ausgangspegel (klappen das Ausgangsfeld auf).
//! Phasenmodus und Auflösung sind nicht automatisierbar (ein Wechsel baut den Graphen neu) und
//! gehen deshalb nicht durch die Automation-Naht.
//!
//! **Ausgangsfeld:** Ausgangspegel mit dem Ring für die Balance und dem Knopf für ihre Art,
//! Gain-Skalierung, darunter Phase drehen, Auto Gain und Pegelanzeige.
//!
//! **Vorbereitete Stellen** (im Vorbild vorhanden, hier ohne Entsprechung und deshalb nicht
//! gezeichnet): MIDI Learn links in der Fußleiste (13,4 % der Breite; OSYNTH automatisiert über
//! die Spur), Fenstergröße ganz rechts (99 %).
use super::anzeige::Plan;
use super::{BEREICH_NAMEN, BEREICHE, KOPF_ZONE_H, PAL, Rahmen, aendern, analyzer, lesen, setzen, zehntel, zustand, zustand_setzen};
use crate::eigen::bedien;
use crate::eigen::vorbild::{self, LaschenArt, Symbol, heller, hex};
use crate::eigen::{Auftrag, Inhalt, Umfeld};
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Id, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use osynth_modell::{EQ_ANALYZER_BEREICHE, EQ_ANALYZER_NEIGUNGEN, EigenGeraet, EqAufloesung, EqBalanceArt, EqCharakter, EqEinstellung, EqPhasenmodus, eq_param};
use std::sync::atomic::Ordering;

/// Lagen der Kopfzone in Anteilen der Fensterbreite
const K_RUECK: f32 = 0.409;
const K_WIEDER: f32 = 0.434;
const K_AB: f32 = 0.479;
const K_KOPIE: f32 = 0.517;
const K_PRESET_VOR: f32 = 0.557;
const K_PRESET: f32 = 0.662;
const K_PRESET_NACH: f32 = 0.768;
const K_HILFE: f32 = 0.831;
/// Lagen der Fußleiste
const F_MODUS: f32 = 0.235;
const F_INSTANZ: (f32, f32) = (0.425, 0.532);
const F_ANALYZER: f32 = 0.604;
const F_CHARAKTER: f32 = 0.762;
const F_UMGEHEN: f32 = 0.792;
const F_SKALIERUNG: f32 = 0.826;
const F_AUSGANG: f32 = 0.866;

const AUFLOESUNG_NAMEN: [&str; 4] = ["Niedrig", "Mittel", "Hoch", "Maximum"];
const TEMPO_NAMEN: [&str; 5] = ["Sehr langsam", "Langsam", "Mittel", "Schnell", "Sehr schnell"];

/// Kopfzone. Liefert `true`, wenn der Schließen-Knopf geklickt wurde.
pub(crate) fn kopf(ui: &mut Ui, plan: &Plan, d: &mut Inhalt, u: &Umfeld) -> bool {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let id = Id::unique(("osynth-eq-kopf", u.plugin_id));
    let oben = plan.display.top();
    let cy = oben + KOPF_ZONE_H * 0.5;
    let b = plan.gesamt.width();

    // --- Lasche: Zeichen von OSYNTH in Grau, Gerätename in der Kennfarbe
    let auslauf = 34.0;
    let lasche = Rect::from_min_max(pos2(plan.x(0.089) + auslauf, oben), pos2(plan.x(0.37) - auslauf, oben + KOPF_ZONE_H));
    vorbild::lasche(&p, &PAL, lasche, LaschenArt::Haengend, auslauf);
    let name = d.pl.name.clone();
    let nb = malen::textbreite(&p, &name, theme::schrift_medium(theme::FS_ZAHL));
    let zeichen_b = 86.0;
    let ganz = lasche.width() >= zeichen_b + nb + 4.0;
    let x0 = lasche.center().x - (nb + if ganz { zeichen_b } else { 0.0 }) * 0.5;
    if ganz {
        malen::text_gesperrt(&p, pos2(x0, cy), Align2::LEFT_CENTER, "OSYNTH", theme::schrift_bold(theme::FS_BASIS), hex(0x8d8a93), 2.6);
    }
    p.text(pos2(x0 + if ganz { zeichen_b } else { 0.0 }, cy - 1.0), Align2::LEFT_CENTER, &name, theme::schrift_medium(theme::FS_ZAHL), if d.pl.umgangen { PAL.text_matt } else { PAL.kennfarbe });

    // --- Rückgängig, Wiederholen: die Aktionen des Hauptfensters
    let knopf = |x: f32| Rect::from_center_size(pos2(x, cy), Vec2::splat(22.0));
    // grau, wenn es nichts zurückzunehmen bzw. zu wiederholen gibt
    let (kann_zurueck, kann_vor) = crate::eigen::verlauf_stand(&ctx);
    for (x, s, name, kann, aktion) in [
        (K_RUECK, Symbol::Rueckgaengig, "Rückgängig", kann_zurueck, crate::tasten::Taste::Rueckgaengig),
        (K_WIEDER, Symbol::Wiederholen, "Wiederholen", kann_vor, crate::tasten::Taste::Wiederholen),
    ] {
        if kann {
            if vorbild::symbolknopf(ui, &PAL, id.with(name), knopf(plan.x(x)), s, name, Some(PAL.text), false).clicked() {
                crate::eigen::auftrag(&ctx, Auftrag::Aktion(aktion));
            }
        } else {
            let r = knopf(plan.x(x));
            let resp = ui.interact(r, id.with(name), Sense::hover());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, false, name));
            vorbild::symbol(&p, s, r.center(), 12.0, PAL.text_aus);
        }
    }

    // --- A/B: zwei Zustände vergleichen; Kopieren legt den hörbaren in den anderen
    let mut z = zustand(&ctx, u);
    // in schmalen Fenstern rücken „Kopieren“ und der Preset-Pfeil hinter A/B statt darauf
    let kopie_b = malen::textbreite(&p, "Kopieren", theme::schrift(theme::FS_TEXT));
    let kopie_x = plan.x(K_KOPIE).max(plan.x(K_AB) + 17.0 + 10.0 + kopie_b * 0.5);
    let preset_vor_x = plan.x(K_PRESET_VOR).max(kopie_x + kopie_b * 0.5 + 20.0);
    if let Some(EigenGeraet::KanalEq(e)) = &mut d.pl.eigen {
        let ar = Rect::from_center_size(pos2(plan.x(K_AB), cy), vec2(34.0, 22.0));
        let resp = ui.interact(ar, id.with("ab"), Sense::click());
        let hilfe = if z.ab_b { "A/B: zu A wechseln" } else { "A/B: zu B wechseln" };
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hilfe));
        if resp.hovered() {
            p.rect_filled(ar, 4.0, heller(PAL.feld, 8));
        }
        let font = theme::schrift(theme::FS_TEXT);
        let (fa, fb) = if z.ab_b { (PAL.text_aus, PAL.text) } else { (PAL.text, PAL.text_aus) };
        p.text(ar.center() - vec2(4.0, 0.0), Align2::RIGHT_CENTER, "A", font.clone(), fa);
        p.text(ar.center(), Align2::CENTER_CENTER, "/", font.clone(), PAL.text_aus);
        p.text(ar.center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, "B", font, fb);
        if resp.clicked() {
            // der andere Zustand beginnt als Kopie des jetzigen
            let anderer = z.ab.take().unwrap_or_else(|| e.clone());
            z.ab = Some(std::mem::replace(e, anderer));
            z.ab_b = !z.ab_b;
            z.gewaehlt.clear();
        }
        resp.on_hover_text("Zwei Einstellungen vergleichen: Klick wechselt zwischen A und B");
        let gleich = z.ab.as_ref().is_none_or(|x| x == e);
        let kr = vorbild::textlink(ui, &PAL, id.with("kopie"), pos2(kopie_x, cy), Align2::CENTER_CENTER, "Kopieren", "A/B kopieren", PAL.text, !gleich || z.ab.is_none());
        if kr.clicked() {
            z.ab = Some(e.clone());
        }
        kr.on_hover_text(if z.ab_b { "Kopiert B nach A" } else { "Kopiert A nach B" });
    }
    zustand_setzen(&ctx, u, z);

    // --- Presets: voriges, Name mit Menü, nächstes
    let aktiv = crate::presets::aktives_preset(&ctx, &d.pl.id);
    let label = aktiv.clone().unwrap_or_else(|| "Standard".to_string());
    let mut schritt = 0i32;
    if vorbild::symbolknopf(ui, &PAL, id.with("preset-vor"), knopf(preset_vor_x), Symbol::PfeilLinks, "Voriges Preset", Some(PAL.text), false).clicked() {
        schritt = -1;
    }
    if vorbild::symbolknopf(ui, &PAL, id.with("preset-nach"), knopf(plan.x(K_PRESET_NACH)), Symbol::PfeilRechts, "Nächstes Preset", Some(PAL.text), false).clicked() {
        schritt = 1;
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
            if let Ok(preset) = crate::presets::geraet_laden(d.pl, &liste[ziel])
                && crate::presets::preset_anwenden(&preset, d.pl, |_, _| Ok(())).is_ok()
            {
                crate::presets::aktives_preset_setzen(&ctx, &d.pl.id, Some(liste[ziel].clone()));
            }
        }
    }
    let pname = format!("Preset: {label}");
    let pr = vorbild::textlink(ui, &PAL, id.with("preset"), pos2(plan.x(K_PRESET), cy), Align2::CENTER_CENTER, &label, &pname, PAL.text, true);
    egui::Popup::menu(&pr).frame(malen::menue_rahmen()).gap(theme::abstand::XS).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).width(264.0).show(|ui| {
        crate::presets::geraet_preset_popup(ui, d.pl, id.with("preset-eingabe"));
    });

    // --- Hilfe
    let hr = vorbild::textlink(ui, &PAL, id.with("hilfe"), pos2(plan.x(K_HILFE), cy), Align2::CENTER_CENTER, "Hilfe", "Hilfe", PAL.text, true);
    let mut z = zustand(&ctx, u);
    egui::Popup::menu(&hr).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(300.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(300.0 - theme::abstand::L);
        malen::menue_titel(ui, "Anzeige");
        if malen::menue_eintrag(ui, "Parameteranzeige am Punkt", if z.ohne_parameteranzeige { "" } else { malen::HAKEN }, true).clicked() {
            z.ohne_parameteranzeige = !z.ohne_parameteranzeige;
        }
        if malen::menue_eintrag(ui, "Anzeigebereich wächst von selbst", if z.ohne_bereich_auto { "" } else { malen::HAKEN }, true).clicked() {
            z.ohne_bereich_auto = !z.ohne_bereich_auto;
        }
        malen::menue_trenner(ui);
        malen::menue_titel(ui, "Bedienung");
        for zeile in ["Klick ins Leere legt ein Band an", "Ziehen an der gelben Kurve legt an und zieht", "Mausrad über dem Punkt: Q", "Strg-Klick auf einen Regler: Standardwert", "Doppelklick auf Regler oder Punkt: Wert tippen", "Alt-Klick auf den Punkt: Band aus und ein"] {
            malen::menue_eintrag(ui, zeile, "", false);
        }
    });
    zustand_setzen(&ctx, u, z);

    // --- rechts: Schließen (eingebettet) bzw. Vollbild (echtes Fenster), davor die Sidechain
    let rechts = Rect::from_center_size(pos2(plan.gesamt.right() - 14.0, cy), Vec2::splat(22.0));
    let mut zu = false;
    if d.schliessbar {
        zu = vorbild::symbolknopf(ui, &PAL, id.with("zu"), rechts, Symbol::Kreuz, "Fenster schließen", Some(PAL.text), false).clicked();
    } else if vorbild::symbolknopf(ui, &PAL, id.with("vollbild"), rechts, Symbol::Vollbild, "Vollbild", Some(PAL.text), false).clicked() {
        crate::eigen::auftrag(&ctx, Auftrag::Vollbild(d.pl.id.clone()));
    }
    if b >= 900.0 || d.pl.sidechain.is_empty() || b >= 760.0 {
        let text = format!("SC: {}", crate::geraete::sidechain_text(d.pl, d.sc_wahl));
        let sr = vorbild::textlink(ui, &PAL, id.with("sidechain"), pos2(rechts.left() - 10.0, cy), Align2::RIGHT_CENTER, &text, "Sidechain", if d.pl.sidechain.is_empty() { PAL.text_matt } else { PAL.text }, true);
        egui::Popup::menu(&sr).frame(malen::menue_rahmen()).gap(theme::abstand::XS).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).width(260.0).show(|ui| {
            crate::geraete::sidechain_menue(ui, d.pl, d.sc_wahl);
        });
        sr.on_hover_text("Sidechain-Quelle des Geräts: für dynamische Bänder und den Analyzer");
    }
    zu
}

/// Fußleiste samt ihren Aufklappfeldern, Bereichsknopf, Klaviatur-Knopf und Pegelanzeige.
/// Liefert `true`, wenn „Umgehen“ geklickt wurde.
pub(crate) fn fuss(ui: &mut Ui, plan: &Plan, e: &mut EqEinstellung, u: &Umfeld, rahmen: &Rahmen) -> bool {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let id = Id::unique(("osynth-eq-fuss", u.plugin_id));
    let fuss = plan.fuss;
    let cy = fuss.center().y + 0.5;
    let liste = zustand(&ctx, u).instanzen_offen;

    if !liste {
        bereichsknopf(ui, plan, e, id);
        if e.analyzer.pegel {
            pegel(ui, plan, e, u, id.with("pegel"));
        }
        // Klaviatur statt der Frequenzzahlen
        let kr = Rect::from_center_size(pos2(plan.display.left() + 19.0, plan.display.bottom() - 12.0), Vec2::splat(18.0));
        let an = e.analyzer.klaviatur;
        if vorbild::symbolknopf(ui, &PAL, id.with("klaviatur"), kr, Symbol::Klaviatur, "Klaviatur", Some(if an { hex(0xb39637) } else { PAL.skala }), false).clicked() {
            e.analyzer.klaviatur = !an;
        }
    }

    vorbild::fussleiste(&p, &PAL, fuss);
    ui.interact(fuss, id.with("flaeche"), Sense::click_and_drag());

    let auslauf = 22.0;
    let lr = Rect::from_min_max(pos2(plan.x(F_INSTANZ.0), fuss.top() - 1.0), pos2(plan.x(F_INSTANZ.1), fuss.bottom()));

    // --- Phasenmodus, Auflösung (nur lineare Phase), Latenz
    {
        let font = theme::schrift(theme::FS_TEXT);
        let rate = u.geteilt.map(|t| t.anzeige.abtastrate.load(Ordering::Relaxed)).filter(|r| *r > 0).unwrap_or(48_000) as f64;
        let latenz = e.latenz(rate);
        let linear = e.phasenmodus == EqPhasenmodus::Linear;
        let latenz_text = if latenz > 0 { format!("{} ms", theme::zahl(latenz as f64 / rate * 1000.0, if (latenz as f64 / rate) < 0.02 { 1 } else { 0 })) } else { String::new() };
        let breite = malen::textbreite(&p, e.phasenmodus.name(), font.clone()) + 14.0 + if linear { 24.0 + malen::textbreite(&p, e.aufloesung.name(), font.clone()) + 14.0 } else { 0.0 } + malen::textbreite(&p, &latenz_text, font.clone());
        // an der Stelle des Vorbilds; ist das Fenster schmal, rückt es vor der Lasche nach links
        let x0 = plan.x(F_MODUS).min(lr.left() - auslauf - 8.0 - breite).max(plan.display.left() + 8.0);
        let name = format!("Phasenmodus: {}", e.phasenmodus.name());
        let mr = vorbild::textlink(ui, &PAL, id.with("modus"), pos2(x0 + 7.0, cy), Align2::LEFT_CENTER, e.phasenmodus.name(), &name, PAL.text, true);
        let mut wahl = None;
        egui::Popup::menu(&mr).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(190.0).show(|ui| {
            malen::menue_buendig(ui);
            ui.set_min_width(190.0 - theme::abstand::L);
            malen::menue_titel(ui, "Phasenmodus");
            for (i, m) in EqPhasenmodus::ALLE.iter().enumerate() {
                if bedien::eintrag(ui, m.name(), *m == e.phasenmodus).clicked() {
                    wahl = Some(i);
                    ui.close();
                }
            }
        });
        if let Some(i) = wahl {
            setzen(e, eq_param::PHASENMODUS, i as f64);
        }
        let mut x = mr.rect.right() + 4.0;
        if linear {
            vorbild::symbol(&p, Symbol::Balken, pos2(x + 8.0, cy), 11.0, PAL.text_matt);
            let name = format!("Auflösung: {}", e.aufloesung.name());
            let ar = vorbild::textlink(ui, &PAL, id.with("aufloesung"), pos2(x + 24.0, cy), Align2::LEFT_CENTER, e.aufloesung.name(), &name, PAL.text, true);
            let mut wahl = None;
            egui::Popup::menu(&ar).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(190.0).show(|ui| {
                malen::menue_buendig(ui);
                ui.set_min_width(190.0 - theme::abstand::L);
                malen::menue_titel(ui, "Auflösung");
                for (i, a) in EqAufloesung::ALLE.iter().enumerate() {
                    if bedien::eintrag(ui, a.name(), *a == e.aufloesung).clicked() {
                        wahl = Some(i);
                        ui.close();
                    }
                }
            });
            if let Some(i) = wahl {
                setzen(e, eq_param::AUFLOESUNG, i as f64);
            }
            x = ar.rect.right() + 4.0;
            ar.on_hover_text("Auflösung der linearen Phase: Mehr Auflösung trifft tiefe, schmale Kurven genauer, kostet Latenz und schwingt länger vor");
        }
        if !latenz_text.is_empty() && x + malen::textbreite(&p, &latenz_text, font.clone()) < lr.left() - auslauf {
            p.text(pos2(x + 4.0, cy), Align2::LEFT_CENTER, &latenz_text, font, PAL.text_schwach);
        }
        mr.on_hover_text(match e.phasenmodus {
            EqPhasenmodus::OhneLatenz => "Ohne Latenz: minimalphasig".to_string(),
            EqPhasenmodus::Natuerlich => format!("Natürliche Phase: Betrag und Phase wie das analoge Vorbild, {latenz} Samples Latenz"),
            EqPhasenmodus::Linear => format!("Lineare Phase: ändert nur den Betrag, {latenz} Samples Latenz"),
        });
    }

    // --- Instanzknopf: Lasche in der Mitte mit Farbpunkt und Spurname
    vorbild::lasche(&p, &PAL, lr, LaschenArt::Stehend, auslauf);
    let ir = ui.interact(lr, id.with("instanz"), Sense::click());
    ir.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, liste, "Instanzen"));
    let font = theme::schrift(theme::FS_TEXT);
    let tb = malen::textbreite(&p, rahmen.kanal_name, font.clone()).min(lr.width() - 30.0);
    let x0 = lr.center().x - (tb + 16.0) * 0.5;
    p.circle_filled(pos2(x0 + 4.0, cy), 4.0, rahmen.kanal_farbe);
    widgets::text_gekuerzt(&p, Rect::from_x_y_ranges(x0 + 16.0..=lr.right() - 6.0, fuss.y_range()), Align2::LEFT_CENTER, rahmen.kanal_name, font.clone(), if ir.hovered() || liste { hex(0xffffff) } else { PAL.text });
    if liste {
        vorbild::strich_ueber(&p, lr.left() + 8.0, lr.right() - 8.0, fuss.top() - 2.0, PAL.akzent);
    }
    if ir.clicked() {
        let mut z = zustand(&ctx, u);
        z.instanzen_offen = !liste;
        zustand_setzen(&ctx, u, z);
    }
    ir.on_hover_text("Alle Kanal-EQs des Projekts zeigen");

    // --- Analyzer: Vorsatz grau, Wert hell; überfahren klappt das Feld auf
    // in schmalen Fenstern ohne den Vorsatz, damit rechts Platz für Charakter, Umgehen und Ausgang bleibt
    let vorsatz = if plan.gesamt.width() >= 900.0 { "Analyzer:" } else { "" };
    let vorsatz_b = if vorsatz.is_empty() { -8.0 } else { malen::textbreite(&p, vorsatz, font.clone()) };
    let wert = analyzer_text(e);
    let wert_b = malen::textbreite(&p, &wert, font.clone());
    let ax = plan.x(F_ANALYZER);
    let ar = Rect::from_min_max(pos2(ax - 6.0, fuss.top() + 2.0), pos2(ax + vorsatz_b + 8.0 + wert_b + 8.0, fuss.bottom() - 1.0));
    let aresp = ui.interact(ar, id.with("analyzer"), Sense::click());
    let aname = format!("Analyzer: {wert}");
    aresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &aname));
    let afeld = Rect::from_min_max(pos2(ar.left(), fuss.top() - 150.0), pos2(ar.left() + 190.0, fuss.top()));
    let a_offen = !liste && vorbild::aufklappen(ui, super::analyzer_feld_id(u.plugin_id), &aresp, afeld);
    if aresp.hovered() || a_offen {
        p.rect_filled(Rect::from_min_max(pos2(ax + vorsatz_b + 3.0, ar.top()), ar.max), 4.0, heller(PAL.feld, 8));
    }
    p.text(pos2(ax, cy), Align2::LEFT_CENTER, vorsatz, font.clone(), PAL.text_schwach);
    p.text(pos2(ax + vorsatz_b + 8.0, cy), Align2::LEFT_CENTER, &wert, font.clone(), PAL.text);
    if zustand(&ctx, u).eingefroren {
        vorbild::strich_ueber(&p, ax + vorsatz_b + 6.0, ar.right() - 4.0, fuss.top() - 2.0, hex(0x049dfb));
    }

    // --- Charakter: Klangfärbung; oranger Strich, wenn nicht „Sauber“
    // die Lagen rechts folgen dem Vorbild; wird das Fenster schmal, rücken sie hinter den Analyzer
    let cx = plan.x(F_CHARAKTER).max(ar.right() + 16.0);
    let cr = Rect::from_center_size(pos2(cx, cy), vec2(22.0, 19.0));
    let cname = format!("Charakter: {}", e.charakter.name());
    let cresp = vorbild::symbolknopf(ui, &PAL, id.with("charakter"), cr, Symbol::Welle, &cname, Some(if e.charakter == EqCharakter::Sauber { PAL.text } else { PAL.orange }), false);
    let mut wahl = None;
    egui::Popup::menu(&cresp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(150.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(150.0 - theme::abstand::L);
        malen::menue_titel(ui, "Charakter");
        for (i, c) in EqCharakter::ALLE.iter().enumerate() {
            if bedien::eintrag(ui, c.name(), *c == e.charakter).clicked() {
                wahl = Some(i);
                ui.close();
            }
        }
    });
    if let Some(i) = wahl {
        aendern(&ctx, e, u, &cresp, eq_param::CHARAKTER, i as f64);
    }
    if e.charakter != EqCharakter::Sauber {
        vorbild::strich_ueber(&p, cr.left(), cr.right(), fuss.top() - 2.0, PAL.orange);
    }

    // --- Umgehen
    let ux = plan.x(F_UMGEHEN).max(cx + 28.0);
    let ur = Rect::from_center_size(pos2(ux, cy), vec2(22.0, 19.0));
    let umgehen = vorbild::symbolknopf(ui, &PAL, id.with("umgehen"), ur, Symbol::Umgehen, if u.umgangen { "Einschalten" } else { "Umgehen" }, Some(if u.umgangen { PAL.rot_hell } else { PAL.text }), false).clicked();
    if u.umgangen {
        vorbild::strich_ueber(&p, ur.left(), ur.right(), fuss.top() - 2.0, PAL.rot_hell);
    }

    // --- Gain-Skalierung und Ausgang: Werte in der Leiste, darüber das Ausgangsfeld
    let sx = plan.x(F_SKALIERUNG).max(ux + 44.0);
    let ox = plan.x(F_AUSGANG).max(sx + 50.0);
    let skal_text = format!("{} %", theme::zahl(e.skalierung * 100.0, 0));
    let aus_text = format!("{} dB", theme::zahl(e.ausgang_db, 1));
    let or = Rect::from_min_max(pos2(sx - 24.0, fuss.top() + 2.0), pos2(ox + 30.0, fuss.bottom() - 1.0));
    let oresp = ui.interact(or, id.with("ausgang"), Sense::click_and_drag());
    let oname = format!("Ausgang: {aus_text}");
    oresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &oname));
    let ofeld = Rect::from_min_max(pos2(or.center().x - 38.0, fuss.top() - 126.0), pos2(or.center().x + 38.0, fuss.top()));
    let o_offen = !liste && vorbild::aufklappen(ui, super::ausgang_feld_id(u.plugin_id), &oresp, ofeld);
    if oresp.hovered() || o_offen {
        p.rect_filled(or, 4.0, heller(PAL.feld, 8));
    }
    // senkrecht ziehen ändert den Ausgangspegel
    if oresp.dragged() {
        let fein = ui.input(|i| i.modifiers.shift);
        let neu = e.ausgang_db - vorbild::zieh_weg(ui, &oresp).y as f64 * if fein { 0.01 } else { 0.1 };
        aendern(&ctx, e, u, &oresp, eq_param::AUSGANG, (neu * 100.0).round() / 100.0);
    }
    p.text(pos2(sx, cy), Align2::CENTER_CENTER, &skal_text, font.clone(), PAL.text);
    p.text(pos2(ox, cy), Align2::CENTER_CENTER, &aus_text, font, PAL.text);
    // blauer Strich: Phase gedreht; gelber Strich: Auto Gain
    if e.phase_drehen {
        vorbild::strich_ueber(&p, sx - 18.0, sx + 18.0, fuss.top() - 2.0, hex(0x049dfb));
    }
    if e.auto_gain {
        vorbild::strich_ueber(&p, ox - 20.0, ox + 20.0, fuss.top() - 2.0, PAL.akzent);
    }

    // --- Aufklappfelder (liegen über allem anderen im Fenster)
    if a_offen {
        analyzerfeld(ui, afeld, e, u, rahmen);
    }
    if o_offen {
        ausgangsfeld(ui, ofeld, e, u);
    }
    umgehen
}

/// „Vor+Nach+SC“ bzw. „Aus“
fn analyzer_text(e: &EqEinstellung) -> String {
    let teile: Vec<&str> = [(e.analyzer.vor, "Vor"), (e.analyzer.nach, "Nach"), (e.analyzer.sidechain, "SC")].iter().filter(|t| t.0).map(|t| t.1).collect();
    if teile.is_empty() { "Aus".to_string() } else { teile.join("+") }
}

/// Bereichsknopf oben rechts über der gelben Skala: „12 dB“, Auswahl ±3, ±6, ±12, ±30 dB.
fn bereichsknopf(ui: &mut Ui, plan: &Plan, e: &mut EqEinstellung, id: Id) {
    let r = Rect::from_min_max(pos2(plan.skala_gelb() - 35.0, plan.display.top() + 45.0), pos2(plan.skala_gelb() + 8.0, plan.display.top() + 64.0));
    let resp = ui.interact(r, id.with("bereich"), Sense::click());
    let i = BEREICHE.iter().position(|v| *v == e.bereich_db).unwrap_or(2);
    let name = format!("Anzeigebereich: {}", BEREICH_NAMEN[i]);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &name));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let p = ui.painter();
    p.rect_filled(r, 4.0, if resp.hovered() || offen { heller(PAL.feld, 12) } else { PAL.feld });
    p.text(r.center(), Align2::CENTER_CENTER, format!("{} dB", theme::zahl(plan.a.bereich_db, 0)), theme::schrift_medium(theme::FS_NEBEN), PAL.akzent);
    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(150.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(150.0 - theme::abstand::L);
        malen::menue_titel(ui, "Anzeigebereich");
        for (k, n) in BEREICH_NAMEN.iter().enumerate() {
            if bedien::eintrag(ui, n, k == i).clicked() {
                e.bereich_db = BEREICHE[k];
                ui.close();
            }
        }
    });
}

/// Zeile „Name: Wert“ im Analyzer-Feld; Klick auf den Wert öffnet die Auswahl.
fn wahlzeile(ui: &mut Ui, rect: Rect, id: Id, name: &str, namen: &[String], aktuell: usize) -> Option<usize> {
    let p = ui.painter().clone();
    p.text(rect.left_center(), Align2::LEFT_CENTER, format!("{name}:"), theme::schrift(theme::FS_NEBEN), hex(0x9f9da4));
    let text = namen.get(aktuell).cloned().unwrap_or_default();
    let b = malen::textbreite(&p, &text, theme::schrift(theme::FS_NEBEN));
    let wr = Rect::from_min_max(pos2(rect.right() - b - 10.0, rect.top()), rect.max);
    let resp = ui.interact(wr, id, Sense::click());
    let beschriftung = format!("Analyzer {name}: {text}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &beschriftung));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    if resp.hovered() || offen {
        p.rect_filled(wr, 4.0, heller(PAL.klappe, 18));
    }
    p.text(pos2(rect.right() - 5.0, rect.center().y), Align2::RIGHT_CENTER, &text, theme::schrift(theme::FS_NEBEN), hex(0xdddce1));
    let mut wahl = None;
    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(160.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(160.0 - theme::abstand::L);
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

/// Analyzer-Feld: Quellen, Bereich, Auflösung, Tempo, Neigung, Greifen, Kollisionen, Einfrieren.
fn analyzerfeld(ui: &mut Ui, rect: Rect, e: &mut EqEinstellung, u: &Umfeld, rahmen: &Rahmen) {
    let ctx = ui.ctx().clone();
    let id = Id::unique(("osynth-eq-analyzerfeld", u.plugin_id));
    vorbild::aufklappfeld(ui, &PAL, id, rect, 8.0);
    let o = rect.min;
    let mut z = zustand(&ctx, u);

    // Quellen: Vor, Nach, SC mit Auswahl des externen Spektrums
    let schalter = |x: f32, b: f32| Rect::from_min_size(pos2(o.x + x, o.y + 10.0), vec2(b, 22.0));
    let gelb = hex(0xedb809);
    if vorbild::leuchtschalter(ui, &PAL, id.with("vor"), schalter(10.0, 46.0), None, "Vor", "Analyzer: Spektrum vor dem EQ", e.analyzer.vor, gelb).clicked() {
        e.analyzer.vor = !e.analyzer.vor;
    }
    if vorbild::leuchtschalter(ui, &PAL, id.with("nach"), schalter(60.0, 50.0), None, "Nach", "Analyzer: Spektrum nach dem EQ", e.analyzer.nach, gelb).clicked() {
        e.analyzer.nach = !e.analyzer.nach;
    }
    let sc = vorbild::leuchtschalter(ui, &PAL, id.with("sc"), schalter(114.0, 42.0), None, "SC", "Analyzer: externes Spektrum", e.analyzer.sidechain, gelb);
    if sc.clicked() {
        e.analyzer.sidechain = !e.analyzer.sidechain;
    }
    sc.on_hover_text(if z.fremd.is_some() { "Zeigt das Spektrum der gewählten anderen Instanz" } else if u.sidechain_gewaehlt { "Zeigt das Spektrum der Sidechain" } else { "Zeigt das Spektrum der Sidechain, sobald oben eine Sidechain-Quelle gewählt ist" });
    let wr = vorbild::leuchtschalter(ui, &PAL, id.with("quelle"), Rect::from_min_size(pos2(o.x + 157.0, o.y + 10.0), vec2(23.0, 22.0)), Some(Symbol::PfeilUnten), "", "Externes Spektrum wählen", false, PAL.schalter[1]);
    egui::Popup::menu(&wr).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(220.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(220.0 - theme::abstand::L);
        malen::menue_titel(ui, "Externes Spektrum");
        if bedien::eintrag(ui, "Sidechain-Eingang", z.fremd.is_none()).clicked() {
            z.fremd = None;
            ui.close();
        }
        let andere: Vec<_> = rahmen.instanzen.iter().filter(|i| i.plugin_id != u.plugin_id).collect();
        if !andere.is_empty() {
            malen::menue_trenner(ui);
        }
        for i in andere {
            if bedien::eintrag(ui, &i.kanal_name, z.fremd.as_deref() == Some(i.plugin_id.as_str())).clicked() {
                z.fremd = Some(i.plugin_id.clone());
                e.analyzer.sidechain = true;
                ui.close();
            }
        }
    });

    // Einstellungen
    let zeile = |k: usize| Rect::from_min_size(pos2(o.x + 12.0, o.y + 40.0 + 18.0 * k as f32), vec2(rect.width() - 22.0, 18.0));
    let bereiche: Vec<String> = EQ_ANALYZER_BEREICHE.iter().map(|b| format!("{} dB", theme::zahl(*b, 0))).collect();
    let i = EQ_ANALYZER_BEREICHE.iter().position(|b| *b == e.analyzer.bereich_db).unwrap_or(1);
    if let Some(w) = wahlzeile(ui, zeile(0), id.with("bereich"), "Bereich", &bereiche, i) {
        e.analyzer.bereich_db = EQ_ANALYZER_BEREICHE[w];
    }
    let namen: Vec<String> = AUFLOESUNG_NAMEN.iter().map(|s| s.to_string()).collect();
    if let Some(w) = wahlzeile(ui, zeile(1), id.with("aufloesung"), "Auflösung", &namen, (e.analyzer.aufloesung as usize).min(3)) {
        e.analyzer.aufloesung = w as u8;
    }
    let namen: Vec<String> = TEMPO_NAMEN.iter().map(|s| s.to_string()).collect();
    if let Some(w) = wahlzeile(ui, zeile(2), id.with("tempo"), "Tempo", &namen, (e.analyzer.tempo as usize).min(4)) {
        e.analyzer.tempo = w as u8;
    }
    let neigungen: Vec<String> = EQ_ANALYZER_NEIGUNGEN.iter().map(|n| format!("{} dB/Okt", theme::zahl(*n, 1))).collect();
    let i = EQ_ANALYZER_NEIGUNGEN.iter().position(|n| *n == e.analyzer.neigung).unwrap_or(3);
    if let Some(w) = wahlzeile(ui, zeile(3), id.with("neigung"), "Neigung", &neigungen, i) {
        e.analyzer.neigung = EQ_ANALYZER_NEIGUNGEN[w];
    }

    // unten: Spitzen greifen, Kollisionen, Einfrieren
    let unten = |x: f32, b: f32| Rect::from_min_size(pos2(o.x + x, o.y + 119.0), vec2(b, 22.0));
    let gr = vorbild::leuchtschalter(ui, &PAL, id.with("greifen"), unten(10.0, 36.0), Some(Symbol::Greifen), "", "Spitzen greifen", e.analyzer.greifen, hex(0x9b3fd6));
    if gr.clicked() {
        e.analyzer.greifen = !e.analyzer.greifen;
    }
    gr.on_hover_text("Spitzen greifen: Ruht die Maus über dem Spektrum, friert es ein und die Spitzen lassen sich als Band herausziehen");
    let kr = vorbild::leuchtschalter(ui, &PAL, id.with("kollision"), unten(50.0, 36.0), Some(Symbol::Kollision), "", "Kollisionen zeigen", e.analyzer.kollision, hex(0xc0182c));
    if kr.clicked() {
        e.analyzer.kollision = !e.analyzer.kollision;
    }
    kr.on_hover_text("Kollisionen: markiert, wo sich das eigene und das externe Spektrum überdecken");
    let er = vorbild::leuchtschalter(ui, &PAL, id.with("einfrieren"), unten(90.0, 90.0), Some(Symbol::Schneeflocke), "Einfrieren", "Einfrieren", z.eingefroren, PAL.blau);
    if er.clicked() {
        z.eingefroren = !z.eingefroren;
    }
    er.on_hover_text("Das Spektrum fällt nicht mehr und baut ein Maximum auf");
    zustand_setzen(&ctx, u, z);
}

/// Ausgangsfeld: Ausgangspegel, darum der Ring für die Balance (der Punkt zeigt die Stellung)
/// mit dem Knopf für ihre Art (Links/Rechts oder Mitte/Seite), Gain-Skalierung, darunter die
/// Schaltfelder Phase drehen, Auto Gain und Pegelanzeige.
pub(crate) fn ausgangsfeld(ui: &mut Ui, rect: Rect, e: &mut EqEinstellung, u: &Umfeld) {
    let ctx = ui.ctx().clone();
    let id = Id::unique(("osynth-eq-ausgangsfeld", u.plugin_id));
    vorbild::aufklappfeld(ui, &PAL, id, rect, 38.0);
    let p = ui.painter().clone();
    let mitte = pos2(rect.center().x, rect.top() + 43.0);

    // Ausgangspegel: Bahn, dunkle Kappe, ein gelber Punkt zeigt die Stellung
    let pid = eq_param::AUSGANG;
    let bereich = eq_param::bereich(pid).expect("Ausgang");
    let modell = lesen(e, pid);
    let gezeigt = crate::eigen::zeigen(&ctx, u.plugin_id, pid, bereich.normiert(modell));
    let rid = id.with("regler");
    // Ring für die Balance (liegt unter dem Regler: zuerst anmelden)
    let bid = eq_param::BALANCE;
    let bb = eq_param::bereich(bid).expect("Balance");
    let bmodell = lesen(e, bid);
    let bgezeigt = crate::eigen::zeigen(&ctx, u.plugin_id, bid, bb.normiert(bmodell));
    let (bresp, bneu) = vorbild::regler_bedienen(ui, id.with("balance"), Rect::from_center_size(mitte, Vec2::splat(66.0)), "Balance", bmodell, bgezeigt, 0.5);
    if bresp.changed() {
        crate::eigen::bedient(&ctx, &bresp, u.plugin_id, bid, bgezeigt, bneu);
        setzen(e, bid, (bb.wert(bneu) * 100.0).round() / 100.0);
    }
    let (resp, neu) = vorbild::regler_bedienen(ui, rid, Rect::from_center_size(mitte, Vec2::splat(40.0)), "Ausgang", modell, gezeigt, bereich.normiert(bereich.standard));
    let betont = resp.hovered() || resp.dragged();
    vorbild::bereichsring(&p, &PAL, mitte, 61.0, 5.0, None, None);
    let balance = lesen(e, bid);
    let bw = (balance as f32 * 135.0 - 90.0).to_radians();
    let ring_betont = bresp.hovered() || bresp.dragged();
    p.circle_filled(mitte + vec2(bw.cos(), bw.sin()) * 28.0, if ring_betont { 2.6 } else { 2.0 }, if balance.abs() > 0.004 || ring_betont { hex(0xebae04) } else { heller(PAL.kappe_rand, 30) });
    if ring_betont && !betont {
        let ms = e.balance_art == EqBalanceArt::MitteSeite;
        let text = if balance.abs() < 0.005 {
            "Mitte".to_string()
        } else {
            format!("{} {} %", if balance < 0.0 { if ms { "M" } else { "L" } } else if ms { "S" } else { "R" }, theme::zahl(balance.abs() * 100.0, 0))
        };
        vorbild::wertfeld(ui, &PAL, pos2(mitte.x, rect.top() - 44.0), &["Balance", &text]);
    }
    crate::eigen::rack::verlauf_kreis(&p, mitte, 19.0, 1, |q| vorbild::misch(heller(PAL.kappe[0], if betont { 12 } else { 4 }), heller(PAL.kappe[1], if betont { 12 } else { 4 }), (q.y + 1.0) * 0.5));
    p.circle_stroke(mitte, 18.5, Stroke::new(1.0, if betont { heller(PAL.kappe_rand, 30) } else { PAL.kappe_rand }));
    let winkel = (vorbild::regler_winkel(neu as f32) - 90.0).to_radians();
    p.circle_filled(mitte + vec2(winkel.cos(), winkel.sin()) * 13.0, 2.4, hex(0xebae04));
    if resp.changed() {
        crate::eigen::bedient(&ctx, &resp, u.plugin_id, pid, gezeigt, neu);
        setzen(e, pid, zehntel(bereich.wert(neu)));
    }
    let zahl = rid.with("zahl");
    if resp.double_clicked() {
        bedien::eingabe_starten(&ctx, zahl, &bedien::eingabe_text(modell, &bereich));
    }
    if bedien::eingabe_bei(&ctx, zahl) {
        let fa = bedien::zahlenfeld(ui, Rect::from_center_size(mitte, vec2(56.0, 20.0)), zahl, "Ausgang", &bereich.text(modell), modell, &bereich, PAL.text_hell);
        if let Some(w) = fa.wert {
            aendern(&ctx, e, u, &resp, pid, w);
        }
    } else if betont {
        vorbild::wertfeld(ui, &PAL, pos2(mitte.x, rect.top() - 44.0), &["Ausgang", &bereich.text(lesen(e, pid))]);
    }

    // Gain-Skalierung
    let sid = eq_param::SKALIERUNG;
    let sb = eq_param::bereich(sid).expect("Gain-Skalierung");
    let smodell = lesen(e, sid);
    let sgezeigt = crate::eigen::zeigen(&ctx, u.plugin_id, sid, sb.normiert(smodell));
    // Art der Balance: kleiner Knopf rechts unten am Regler
    let ms = e.balance_art == EqBalanceArt::MitteSeite;
    let ar = Rect::from_center_size(mitte + vec2(23.0, 29.0), vec2(26.0, 13.0));
    let aresp = ui.interact(ar, id.with("balance-art"), Sense::click());
    let aname = format!("Balance-Art: {}", EqBalanceArt::NAMEN[ms as usize]);
    aresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &aname));
    p.rect_filled(ar, 6.0, if aresp.hovered() { heller(PAL.knopf_hell, 14) } else { PAL.knopf_hell });
    p.text(ar.center(), Align2::CENTER_CENTER, if ms { "M/S" } else { "L/R" }, theme::schrift(theme::FS_MIKRO), if aresp.hovered() { PAL.text_hell } else { PAL.text_matt });
    if aresp.clicked() {
        aendern(&ctx, e, u, &aresp, eq_param::BALANCE_ART, if ms { 0.0 } else { 1.0 });
    }
    aresp.on_hover_text("Worauf die Balance wirkt: Links/Rechts oder Mitte/Seite");

    let sr = Rect::from_center_size(pos2(rect.center().x, rect.top() + 90.0), vec2(58.0, 8.0));
    let (sresp, sneu) = vorbild::schieber(ui, &PAL, id.with("skalierung"), sr, "Gain-Skalierung", smodell, sgezeigt, sb.normiert(sb.standard));
    if sresp.changed() {
        crate::eigen::bedient(&ctx, &sresp, u.plugin_id, sid, sgezeigt, sneu);
        setzen(e, sid, (sb.wert(sneu) * 100.0).round() / 100.0);
    }
    if sresp.hovered() || sresp.dragged() {
        vorbild::wertfeld(ui, &PAL, pos2(mitte.x, rect.top() - 44.0), &["Gain-Skalierung", &sb.text(lesen(e, sid))]);
    }

    // Schaltfelder: Phase drehen, Auto Gain, Pegelanzeige
    let feld = |k: usize| Rect::from_min_size(pos2(rect.center().x - 36.5 + 24.5 * k as f32, rect.top() + 102.0), vec2(24.0, 17.0));
    let phr = vorbild::schaltfeld(ui, &PAL, id.with("phase"), feld(0), Some(Symbol::Phase), "", "Phase drehen", e.phase_drehen, PAL.blau, (true, false));
    if phr.clicked() {
        aendern(&ctx, e, u, &phr, eq_param::PHASE_DREHEN, if e.phase_drehen { 0.0 } else { 1.0 });
    }
    phr.on_hover_text("Phase am Ausgang drehen");
    let agr = vorbild::schaltfeld(ui, &PAL, id.with("auto-gain"), feld(1), None, "A", "Auto Gain", e.auto_gain, hex(0xe1c16e), (false, false));
    if agr.clicked() {
        aendern(&ctx, e, u, &agr, eq_param::AUTO_GAIN, if e.auto_gain { 0.0 } else { 1.0 });
    }
    if agr.hovered() {
        // der Ausgleich, den Auto Gain für diese Einstellungen wählt (Schätzung aus den Kurven)
        let db = osynth_geraete::eq::auto_gain_db(e);
        let text = format!("{}{} dB{}", if db > 0.0 { "+" } else { "" }, theme::zahl(db, 1), if e.auto_gain { "" } else { " (aus)" });
        vorbild::wertfeld(ui, &PAL, pos2(mitte.x, rect.top() - 44.0), &["Auto Gain", &text]);
    }
    let pr = vorbild::schaltfeld(ui, &PAL, id.with("pegel"), feld(2), Some(Symbol::Punkte), "", "Pegelanzeige", e.analyzer.pegel, hex(0x8f8a96), (false, true));
    if pr.clicked() {
        e.analyzer.pegel = !e.analyzer.pegel;
    }
    pr.on_hover_text("Pegelanzeige rechts im Fenster zeigen");
}

/// Pegelanzeige des Ausgangs: zwei schmale Balken ganz rechts auf der grauen Skala, darüber
/// der höchste Wert (Klick setzt ihn zurück). Ohne Daten aus der Engine bleibt sie leer.
fn pegel(ui: &mut Ui, plan: &Plan, e: &EqEinstellung, u: &Umfeld, id: Id) {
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
    let balken = plan.meter();
    let anteil = |db: f32, r: Rect| ((r.bottom() - analyzer::y_grau(plan, e.analyzer.bereich_db, db)) / r.height()).clamp(0.0, 1.0);
    for i in 0..2 {
        let r = crate::eigen::kurve::auf_pixel(balken[i], ui.pixels_per_point());
        vorbild::meter(&p, &PAL, r, anteil(z.pegel_db[i], r), Some(anteil(z.halt[i].db, r)).filter(|a| *a > 0.0), None);
    }
    // höchster Wert über den Balken
    let zr = Rect::from_min_max(pos2(plan.display.right() - 30.0, plan.display.top() + 33.0), pos2(plan.display.right() - 2.0, plan.display.top() + 47.0));
    let resp = ui.interact(zr, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Spitzenwert Ausgang"));
    let max = z.max_db as f64;
    let text = if max <= -120.0 { "−∞".to_string() } else { theme::zahl(max, if max.abs() < 10.0 { 1 } else { 0 }) };
    p.text(zr.center(), Align2::CENTER_CENTER, text, theme::schrift(theme::FS_KLEIN), if max > 0.0 { PAL.rot_hell } else if resp.hovered() { PAL.text } else { PAL.skala });
    if resp.clicked() {
        z.max_db = -144.0;
    }
    resp.on_hover_text("Höchster Pegel am Ausgang des EQ. Klick setzt zurück.");
    if z.pegel_db.iter().any(|d| *d > -(e.analyzer.bereich_db as f32) - 30.0) || z.halt.iter().any(|h| h.db > -(e.analyzer.bereich_db as f32) - 30.0) {
        ctx.request_repaint();
    }
    zustand_setzen(&ctx, u, z);
}
