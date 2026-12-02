//! Kopfleiste, Fußleiste, Dither- und Ausgangsfeld des Limiters (`aussehen-limiter.md`,
//! Abschnitt 7; Lagen in Anteilen der Fensterbreite).
//!
//! **Kopfleiste:** Lasche mit dem Zeichen von OSYNTH und dem Gerätenamen in der Kennfarbe,
//! Rückgängig und Wiederholen (lösen die Aktionen des Hauptfensters aus), A/B und Kopieren,
//! Presets (voriges, Name mit Menü, nächstes), das Schloss „Ausgang festhalten“, Hilfe, rechts
//! Vollbild bzw. Schließen.
//!
//! **Fußleiste** (steht als Lasche auf dem unteren Rand, links und rechts läuft der Verlauf
//! daneben aus): links die Latenz; True-Peak-Begrenzung (an: grüner Strich darüber);
//! Überabtastung; Dither (überfahren klappt das Feld mit Wortbreite und Rauschformung auf);
//! Umgehen; der Deckel (senkrecht ziehen stellt, Doppelklick tippt, überfahren klappt das
//! Ausgangsfeld auf).
//!
//! **Ausgangsfeld:** Regler für den Deckel, darunter vier Schalter: DC-Filter, Sidechain löst
//! aus, 1:1 Abhören, Differenz abhören; darunter die Sidechain-Quelle des Geräts.
//!
//! **Vorbereitete Stellen** (im Vorbild vorhanden, hier ohne Entsprechung): MIDI Learn links in
//! der Fußleiste (OSYNTH automatisiert über die Spur; dort steht die Latenz), Fenstergröße ganz
//! rechts (das Fenster ist frei ziehbar).
use super::feld::param_regler;
use super::{PAL, Plan, Zieh, Zustand, aendern, farbe, gezeigt, hundertstel, lesen, zehntel};
use crate::eigen::bedien;
use crate::eigen::vorbild::{self, LaschenArt, Palette, Symbol, deck, heller, hex};
use crate::eigen::{Auftrag, Inhalt, Umfeld};
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Painter, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use osynth_modell::{EigenGeraet, LimiterDither, LimiterDitherForm, LimiterEinstellung, LimiterUeberabtastung, limiter_param as lp};
use std::sync::atomic::Ordering;

/// Mitte der Kopfleiste unter ihrer Oberkante
const KOPF_MITTE: f32 = 19.0;
/// Lagen der Kopfleiste in Anteilen der Fensterbreite
const K_LASCHE: f32 = 0.337;
const K_RUECK: f32 = 0.388;
const K_WIEDER: f32 = 0.418;
const K_AB: f32 = 0.468;
const K_KOPIE: f32 = 0.487;
const K_PRESET_VOR: f32 = 0.559;
const K_PRESET: f32 = 0.677;
const K_PRESET_NACH: f32 = 0.794;
const K_SPERRE: f32 = 0.846;
const K_HILFE: f32 = 0.889;
const K_RECHTS: f32 = 0.934;
/// Lagen der Fußleiste
const F_LATENZ: f32 = 0.062;
const F_TP: f32 = 0.2915;
const F_OS: (f32, f32) = (0.504, 0.513);
const F_DITHER: (f32, f32) = (0.658, 0.665);
const F_UMGEHEN: f32 = 0.795;
const F_DECKEL: f32 = 0.874;

/// Die Fußleiste steht als Lasche in der Farbe der Leiste.
const PAL_FUSS: Palette = Palette { lasche: PAL.leiste, lasche_rand: PAL.leiste_kante, ..PAL };

/// Schloss mit Balken davor (Ausgang beim Presetwechsel festhalten).
fn schloss(p: &Painter, c: egui::Pos2, f: Color32) {
    for (i, h) in [3.0f32, 5.5, 8.0].into_iter().enumerate() {
        let x = c.x - 9.5 + 3.0 * i as f32;
        p.rect_filled(Rect::from_min_max(pos2(x, c.y + 4.5 - h), pos2(x + 1.8, c.y + 4.5)), 0.0, f);
    }
    p.rect_filled(Rect::from_min_max(pos2(c.x + 1.0, c.y - 1.0), pos2(c.x + 9.0, c.y + 5.0)), 1.0, f);
    let n = 8;
    let buegel: Vec<egui::Pos2> = (0..=n)
        .map(|i| {
            let a = std::f32::consts::PI * (1.0 + i as f32 / n as f32);
            pos2(c.x + 5.0 + 2.6 * a.cos(), c.y - 1.0 + 3.4 * a.sin())
        })
        .collect();
    p.add(Shape::line(buegel, Stroke::new(1.4, f)));
}

/// Kopfleiste. Liefert `true`, wenn der Schließen-Knopf geklickt wurde.
pub(crate) fn kopf(ui: &mut Ui, plan: &Plan, d: &mut Inhalt, u: &Umfeld, z: &mut Zustand) -> bool {
    let ctx = ui.ctx().clone();
    let p = ui.painter().with_clip_rect(plan.gesamt.intersect(ui.clip_rect()));
    let id = Id::unique(("osynth-limiter-kopf", u.plugin_id));
    let kopf = plan.kopf;
    let cy = kopf.top() + KOPF_MITTE;
    ui.interact(kopf, id.with("flaeche"), Sense::click_and_drag());
    crate::eigen::multiband::teile::verlauf_stufen(&p, kopf, &[(0.0, hex(0x2d282f)), (1.0, PAL.grund[0])]);

    // --- Lasche: Zeichen von OSYNTH in Grau, Gerätename in der Kennfarbe
    // (beide Flanken sind zu sehen: Die linke beginnt knapp außerhalb des Fensters)
    let auslauf = 26.0;
    let lasche = Rect::from_min_max(pos2(kopf.left() + auslauf - 8.0, kopf.top()), pos2(plan.x(K_LASCHE) - auslauf, kopf.bottom() + 4.0));
    vorbild::lasche(&p, &PAL, lasche, LaschenArt::Haengend, auslauf);
    let name = d.pl.name.clone();
    let schrift_name = theme::schrift_medium(theme::FS_ZAHL);
    let nb = malen::textbreite(&p, &name, schrift_name.clone());
    let zeichen_b = 86.0;
    let platz = lasche.right() - kopf.left() - 12.0;
    let ganz = platz >= zeichen_b + nb + 30.0;
    let x0 = kopf.left() + if ganz { ((platz - zeichen_b - nb) * 0.5).clamp(14.0, 62.0) } else { 13.0 };
    if ganz {
        malen::text_gesperrt(&p, pos2(x0, cy + 0.5), Align2::LEFT_CENTER, "OSYNTH", theme::schrift_bold(theme::FS_BASIS), hex(0xa4a2a8), 2.6);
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
    let x_kopie = plan.x(K_KOPIE).max(plan.x(K_AB) + 21.0);
    let kopie_ende = x_kopie + malen::textbreite(&p, "Kopieren", theme::schrift(theme::FS_TEXT));
    let x_preset_vor = plan.x(K_PRESET_VOR).max(kopie_ende + 20.0);
    if let Some(EigenGeraet::Limiter(l)) = &mut d.pl.eigen {
        let ar = Rect::from_center_size(pos2(plan.x(K_AB), cy), vec2(34.0, 22.0));
        let resp = ui.interact(ar, id.with("ab"), Sense::click());
        let hilfe = if z.ab_b { "A/B: zu A wechseln" } else { "A/B: zu B wechseln" };
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hilfe));
        if resp.hovered() {
            p.rect_filled(ar, 4.0, heller(PAL.feld, 14));
        }
        let font = theme::schrift(theme::FS_TEXT);
        let (fa, fb) = if z.ab_b { (PAL.text_aus, PAL.text) } else { (PAL.text, PAL.text_aus) };
        p.text(ar.center() - vec2(4.0, 0.0), Align2::RIGHT_CENTER, "A", font.clone(), fa);
        p.text(ar.center(), Align2::CENTER_CENTER, "/", font.clone(), PAL.text_schwach);
        p.text(ar.center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, "B", font, fb);
        if resp.clicked() {
            // der andere Zustand beginnt als Kopie des jetzigen
            let anderer = z.ab.take().unwrap_or_else(|| l.clone());
            z.ab = Some(std::mem::replace(l, anderer));
            z.ab_b = !z.ab_b;
        }
        resp.on_hover_text("Zwei Einstellungen vergleichen: Klick wechselt zwischen A und B");
        let gleich = z.ab.as_ref().is_none_or(|x| x == l);
        let kr = vorbild::textlink(ui, &PAL, id.with("kopie"), pos2(x_kopie, cy), Align2::LEFT_CENTER, "Kopieren", "A/B kopieren", PAL.text, !gleich || z.ab.is_none());
        if kr.clicked() {
            z.ab = Some(l.clone());
        }
        kr.on_hover_text(if z.ab_b { "Kopiert B nach A" } else { "Kopiert A nach B" });
    }

    // --- Presets: voriges, Name mit Menü, nächstes
    let vorher = match &d.pl.eigen {
        Some(EigenGeraet::Limiter(l)) => Some(l.clone()),
        _ => None,
    };
    let aktiv = crate::presets::aktives_preset(&ctx, &d.pl.id);
    let label = aktiv.clone().unwrap_or_else(|| "Grundeinstellung".to_string());
    let mut schritt = 0i32;
    for (r, richtung, name, salz) in [(knopf(x_preset_vor), -1i32, "Voriges Preset", "preset-vor"), (knopf(plan.x(K_PRESET_NACH)), 1, "Nächstes Preset", "preset-nach")] {
        let resp = ui.interact(r, id.with(salz), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        if resp.hovered() {
            p.rect_filled(r, 4.0, heller(PAL.feld, 14));
        }
        let (c, s) = (r.center(), richtung as f32);
        p.add(Shape::convex_polygon(vec![c + vec2(-3.5 * s, -5.5), c + vec2(-3.5 * s, 5.5), c + vec2(3.5 * s, 0.0)], if resp.hovered() { PAL.text_hell } else { PAL.text }, Stroke::NONE));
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
    // Schloss: Verstärkung, Deckel und die Ausgangsoptionen überstehen den Presetwechsel
    if z.sperre
        && let (Some(alt), Some(EigenGeraet::Limiter(l))) = (&vorher, &mut d.pl.eigen)
        && *l != *alt
    {
        (l.verstaerkung_db, l.deckel_db, l.dc_filter, l.einheit_abhoeren) = (alt.verstaerkung_db, alt.deckel_db, alt.dc_filter, alt.einheit_abhoeren);
        (l.true_peak, l.ueberabtastung, l.dither, l.dither_form) = (alt.true_peak, alt.ueberabtastung, alt.dither, alt.dither_form);
    }

    // --- Schloss
    let sr = Rect::from_center_size(pos2(plan.x(K_SPERRE), cy), vec2(28.0, 22.0));
    let resp = ui.interact(sr, id.with("sperre"), Sense::click());
    let an = z.sperre;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, "Ausgang festhalten"));
    if resp.hovered() {
        p.rect_filled(sr, 4.0, heller(PAL.feld, 14));
    }
    schloss(&p, sr.center(), if an { PAL.akzent } else if resp.hovered() { PAL.text_hell } else { PAL.text_schwach });
    if resp.clicked() {
        z.sperre = !z.sperre;
    }
    resp.on_hover_text("Ausgang festhalten: Verstärkung, Deckel, DC-Filter, 1:1 Abhören, True Peak, Überabtastung und Dither bleiben beim Presetwechsel, wie sie sind");

    // --- Hilfe
    let hr = vorbild::textlink(ui, &PAL, id.with("hilfe"), pos2(plan.x(K_HILFE), cy), Align2::CENTER_CENTER, "Hilfe", "Hilfe", PAL.text, true);
    egui::Popup::menu(&hr).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(380.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(380.0 - theme::abstand::L);
        malen::menue_titel(ui, "Bedienung");
        for zeile in [
            "Verstärkung: im Schacht links senkrecht ziehen",
            "Alt beim Ziehen: Der Deckel sinkt um denselben Betrag",
            "Regler: senkrecht ziehen oder am Keil im Kreis führen",
            "Umschalt: fein · Mausrad · Strg-Klick: Standardwert",
            "Doppelklick auf Regler oder Wert: Zahl tippen",
            "Klick auf eine Zahl über den Metern: Höchstwert zurücksetzen",
            "Deckel in der Fußleiste: senkrecht ziehen",
        ] {
            malen::menue_eintrag(ui, zeile, "", false);
        }
    });

    // --- rechts: Schließen (eingebettet) bzw. Vollbild (echtes Fenster)
    let rechts = Rect::from_center_size(pos2(plan.x(K_RECHTS).max(plan.x(K_HILFE) + 44.0).min(plan.gesamt.right() - 14.0), cy), Vec2::splat(22.0));
    let mut zu = false;
    if d.schliessbar {
        zu = vorbild::symbolknopf(ui, &PAL, id.with("zu"), rechts, Symbol::Kreuz, "Fenster schließen", Some(PAL.text), false).clicked();
    } else if vorbild::symbolknopf(ui, &PAL, id.with("vollbild"), rechts, Symbol::Vollbild, "Vollbild", Some(PAL.text), false).clicked() {
        crate::eigen::auftrag(&ctx, Auftrag::Vollbild(d.pl.id.clone()));
    }
    zu
}

/// Text des Dithers in der Fußleiste: „Aus“ bzw. „16 Bit (O)“
pub(crate) fn dither_text(l: &LimiterEinstellung) -> String {
    match l.dither {
        LimiterDither::Aus => "Aus".to_string(),
        d => format!("{} ({})", d.name(), LimiterDitherForm::KUERZEL[l.dither_form as usize]),
    }
}

/// Auswahlmenü an `resp`: Titel, Einträge, aktueller. Liefert die neue Wahl.
fn menue(resp: &egui::Response, titel: &str, namen: &[&str], aktuell: usize) -> Option<usize> {
    let mut wahl = None;
    egui::Popup::menu(resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(180.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(180.0 - theme::abstand::L);
        malen::menue_titel(ui, titel);
        for (i, n) in namen.iter().enumerate() {
            if bedien::eintrag(ui, n, i == aktuell).clicked() {
                wahl = Some(i);
                ui.close();
            }
        }
    });
    wahl.filter(|w| *w != aktuell)
}

/// Fußleiste samt ihren Aufklappfeldern. Liefert `true`, wenn „Umgehen“ geklickt wurde.
pub(crate) fn fuss(ui: &mut Ui, plan: &Plan, d: &mut Inhalt, u: &Umfeld, z: &mut Zustand) -> bool {
    let ctx = ui.ctx().clone();
    let p = ui.painter().with_clip_rect(plan.gesamt.intersect(ui.clip_rect()));
    let id = Id::unique(("osynth-limiter-fuss", u.plugin_id));
    let fuss = plan.fuss;
    let cy = fuss.center().y + 0.5;
    let breit = plan.gesamt.width() >= 880.0;
    let font = theme::schrift(theme::FS_TEXT);

    // --- die Leiste als stehende Lasche: links und rechts läuft der Verlauf daneben aus
    let auslauf = 34.0;
    let flach = Rect::from_min_max(pos2(fuss.left() + 6.0 + auslauf, fuss.top()), pos2(fuss.right() - 2.0 - auslauf, fuss.bottom() + 1.0));
    vorbild::lasche(&p, &PAL_FUSS, flach, LaschenArt::Stehend, auslauf);
    ui.interact(Rect::from_min_max(pos2(flach.left() - auslauf * 0.5, fuss.top()), pos2(flach.right() + auslauf * 0.5, fuss.bottom())), id.with("flaeche"), Sense::click_and_drag());

    let mut umgehen = false;
    let mut sc_zeile: Option<Rect> = None;
    if let Some(EigenGeraet::Limiter(l)) = &mut d.pl.eigen {
        // --- Latenz (an der Stelle, an der das Vorbild MIDI Learn hat)
        let (latenz, rate) = u.geteilt.map(|g| (g.anzeige.limiter.latenz_samples.load(Ordering::Relaxed), g.anzeige.abtastrate.load(Ordering::Relaxed))).filter(|(_, r)| *r > 0).unwrap_or((412, 48_000));
        let text = format!("Latenz {} ms", theme::zahl(latenz as f64 * 1000.0 / rate as f64, 1));
        let r = Rect::from_min_max(pos2(plan.x(F_LATENZ), fuss.top() + 2.0), pos2(plan.x(F_TP) - 76.0, fuss.bottom() - 1.0));
        if r.width() > 60.0 {
            let resp = ui.interact(r, id.with("latenz"), Sense::hover());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
            widgets::text_gekuerzt(&p, r, Align2::LEFT_CENTER, &text, font.clone(), PAL.text_schwach);
            resp.on_hover_text(format!("{latenz} Samples. Die Latenz des Limiters ist fest (gleich bei jedem Stil und jeder Überabtastung); die Engine gleicht sie aus."));
        }

        // --- True-Peak-Begrenzung: Textknopf in einem abgesetzten Feld, an = grüner Strich darüber
        {
            // (ohne Bindestriche: Die Schrift setzt sie so breit wie ein Minus)
            let text = if breit { "True Peak begrenzen" } else { "True Peak" };
            let b = malen::textbreite(&p, text, font.clone()) + 18.0;
            let r = Rect::from_center_size(pos2(plan.x(F_TP), fuss.center().y + 0.5), vec2(b, fuss.height() - 1.0));
            let an = gezeigt(&ctx, u, l, lp::TRUE_PEAK) >= 0.5;
            let resp = ui.interact(r, id.with("tp"), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, "True-Peak-Begrenzung"));
            p.rect_filled(r, 0.0, if resp.hovered() { heller(PAL.feld, 10) } else { PAL.feld });
            for x in [r.left(), r.right()] {
                p.line_segment([pos2(x, r.top() + 1.0), pos2(x, r.bottom())], Stroke::new(1.0, hex(0x1b191d)));
            }
            if an {
                let strich = Rect::from_center_size(pos2(r.center().x, fuss.top() + 0.5), vec2(32.0, 2.0));
                vorbild::schatten(&p, strich.expand(1.0), 1.0, Vec2::ZERO, 6.0, deck(farbe::GRUEN, 0.4));
                p.rect_filled(strich, 1.0, farbe::GRUEN);
            }
            p.text(pos2(r.center().x, cy), Align2::CENTER_CENTER, text, font.clone(), if an || resp.hovered() { PAL.text } else { PAL.text_schwach });
            if resp.clicked() {
                aendern(&ctx, l, u, &resp, lp::TRUE_PEAK, if an { 0.0 } else { 1.0 });
            }
            resp.on_hover_text("True-Peak-Begrenzung: Der Deckel gilt auch zwischen den Samples (dBTP)");
        }

        // --- Überabtastung
        {
            p.text(pos2(plan.x(F_OS.0), cy), Align2::RIGHT_CENTER, if breit { "Überabtastung:" } else { "Überabt.:" }, font.clone(), PAL.text_schwach);
            let i = l.ueberabtastung as usize;
            let name = format!("Überabtastung: {}", LimiterUeberabtastung::NAMEN[i]);
            let resp = vorbild::textlink(ui, &PAL, id.with("os"), pos2(plan.x(F_OS.1), cy), Align2::LEFT_CENTER, LimiterUeberabtastung::NAMEN[i], &name, PAL.text, true);
            if let Some(w) = menue(&resp, "Überabtastung", &LimiterUeberabtastung::NAMEN, i) {
                aendern(&ctx, l, u, &resp, lp::UEBERABTASTUNG_VOLL, w as f64);
            }
            resp.on_hover_text("Überabtastung: weniger Aliasing und genauere Spitzen, kostet Rechenzeit. Die Latenz bleibt gleich.");
        }

        // --- Dither: Vorsatz grau, Wert hell; überfahren klappt das Feld auf, Klick hält es
        let dither = dither_text(l);
        let wert_b = malen::textbreite(&p, &dither, font.clone());
        let dr = Rect::from_min_size(pos2(plan.x(F_DITHER.1) - 2.0, fuss.top() + 2.5), vec2(wert_b + 14.0, fuss.height() - 5.0));
        let dresp = ui.interact(dr, id.with("dither"), Sense::click());
        let dname = format!("Dither: {dither}");
        dresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &dname));
        let dfeld_b = 124.0;
        let dx = (dr.left() - 46.0).min(plan.gesamt.right() - dfeld_b - 4.0);
        let dfeld = Rect::from_min_max(pos2(dx, fuss.top() - 88.0), pos2(dx + dfeld_b, fuss.top()));
        let d_offen = vorbild::aufklappen(ui, super::dither_feld_id(u.plugin_id), &dresp, dfeld);
        p.text(pos2(plan.x(F_DITHER.0), cy), Align2::RIGHT_CENTER, "Dither:", font.clone(), PAL.text_schwach);
        if dresp.hovered() || d_offen {
            p.rect_filled(dr, 4.0, heller(PAL.leiste, 18));
        }
        p.text(pos2(dr.left() + 7.0, cy), Align2::LEFT_CENTER, &dither, font.clone(), PAL.text);

        // --- Umgehen
        let ur = Rect::from_center_size(pos2(plan.x(F_UMGEHEN), cy - 0.5), vec2(24.0, 20.0));
        umgehen = vorbild::symbolknopf(ui, &PAL, id.with("umgehen"), ur, Symbol::Umgehen, if u.umgangen { "Einschalten" } else { "Umgehen" }, u.umgangen.then_some(PAL.rot_hell), false).clicked();
        if u.umgangen {
            vorbild::strich_ueber(&p, ur.left() + 2.0, ur.right() - 2.0, fuss.top() - 0.5, PAL.rot_hell);
        }

        // --- Deckel: Wert in der Leiste (senkrecht ziehen stellt, Doppelklick tippt), darüber das Ausgangsfeld
        let bereich = lp::bereich(lp::DECKEL_VOLL).expect("Deckel");
        let modell = lesen(l, lp::DECKEL_VOLL);
        let wert = gezeigt(&ctx, u, l, lp::DECKEL_VOLL);
        let einheit = if l.true_peak { "dBTP" } else { "dB" };
        let text = format!("Deckel: {} {einheit}", theme::zahl(wert, 1));
        let ob = malen::textbreite(&p, &text, font.clone()) + 16.0;
        let or = Rect::from_center_size(pos2(plan.x(F_DECKEL).min(flach.right() - ob * 0.5 + 6.0), cy - 0.5), vec2(ob, fuss.height() - 5.0));
        let oid = id.with("deckel");
        let zahl = oid.with("zahl");
        let oresp = ui.interact(or, oid, Sense::click_and_drag());
        oresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &text));
        let (fein, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
        if oresp.drag_started() {
            z.zieh = Some(Zieh { verstaerkung: lesen(l, lp::VERSTAERKUNG), deckel: modell, weg: 0.0 });
        }
        if oresp.dragged()
            && let Some(zi) = &mut z.zieh
        {
            let delta = if oresp.drag_started() { oresp.total_drag_delta().unwrap_or_else(|| oresp.drag_delta()) } else { oresp.drag_delta() };
            zi.weg -= delta.y as f64 * if fein { 0.01 } else { 0.1 };
            let neu = bereich.begrenzen(zi.deckel + zi.weg);
            let (start_v, start_d) = (zi.verstaerkung, zi.deckel);
            aendern(&ctx, l, u, &oresp, lp::DECKEL_VOLL, if fein { hundertstel(neu) } else { zehntel(neu) });
            if alt {
                // gekoppelt: so viel leiser heraus, so viel lauter hinein
                aendern(&ctx, l, u, &oresp, lp::VERSTAERKUNG, hundertstel(start_v - (lesen(l, lp::DECKEL_VOLL) - start_d)));
            }
        }
        if oresp.drag_stopped() {
            z.zieh = None;
        }
        if oresp.double_clicked() {
            bedien::eingabe_starten(&ctx, zahl, &bedien::eingabe_text(modell, &bereich));
        }
        let tippt = bedien::eingabe_bei(&ctx, zahl);
        if tippt {
            if let Some(w) = bedien::zahlenfeld(ui, or, zahl, "Deckel", "", modell, &bereich, PAL.text_hell).wert {
                aendern(&ctx, l, u, &oresp, lp::DECKEL_VOLL, w);
            }
        }
        let ofeld_b = 96.0;
        let ox = (or.center().x - ofeld_b * 0.5).min(plan.gesamt.right() - ofeld_b - 3.0);
        let ofeld = Rect::from_min_max(pos2(ox, fuss.top() - 152.0), pos2(ox + ofeld_b, fuss.top()));
        let o_offen = !tippt && vorbild::aufklappen(ui, super::ausgang_feld_id(u.plugin_id), &oresp, ofeld);
        if !tippt {
            if oresp.hovered() || oresp.dragged() || o_offen {
                p.rect_filled(or, 4.0, heller(PAL.leiste, 18));
            }
            p.text(or.center(), Align2::CENTER_CENTER, &text, font.clone(), if oresp.hovered() || oresp.dragged() { PAL.text_hell } else { PAL.text });
        }

        // --- Aufklappfelder (liegen über allem anderen im Fenster)
        if d_offen {
            ditherfeld(ui, dfeld, l, u);
        }
        if o_offen {
            sc_zeile = Some(ausgangsfeld(ui, ofeld, l, u));
        }
    }
    // Sidechain-Quelle des Geräts (braucht das ganze Gerät, deshalb nach den Reglern)
    if let Some(r) = sc_zeile {
        let text = format!("SC: {}", crate::geraete::sidechain_text(d.pl, d.sc_wahl));
        let resp = ui.interact(r, id.with("sidechain"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Sidechain-Quelle"));
        let offen = egui::Popup::is_id_open(&ctx, egui::Popup::default_response_id(&resp));
        let pp = ui.painter();
        pp.rect_filled(r, 3.0, if resp.hovered() || offen { heller(PAL.knopf, 12) } else { PAL.knopf });
        widgets::text_gekuerzt(pp, r.shrink2(vec2(4.0, 0.0)), Align2::CENTER_CENTER, &text, theme::schrift(theme::FS_KLEIN), if d.pl.sidechain.is_empty() { PAL.text_schwach } else { PAL.text });
        egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).width(260.0).show(|ui| {
            crate::geraete::sidechain_menue(ui, d.pl, d.sc_wahl);
        });
        resp.on_hover_text("Sidechain-Quelle des Geräts. Mit dem Schalter darüber löst sie die Begrenzung aus (statt des eigenen Signals), z. B. für Stems.");
    }
    umgehen
}

/// Zeile „Name:“ mit Wert darunter im Dither-Feld; Klick auf den Wert öffnet die Auswahl.
#[allow(clippy::too_many_arguments)]
fn wahlzeile(ui: &mut Ui, rect: Rect, id: Id, titel: &str, name: &str, namen: &[&str], aktuell: usize) -> Option<usize> {
    let p = ui.painter().clone();
    p.text(pos2(rect.center().x, rect.top() + 8.0), Align2::CENTER_CENTER, format!("{titel}:"), theme::schrift(theme::FS_NEBEN), PAL.text_schwach);
    let wr = Rect::from_min_max(pos2(rect.left(), rect.top() + 17.0), rect.max);
    let resp = ui.interact(wr, id, Sense::click());
    let text = namen.get(aktuell).copied().unwrap_or("?");
    let beschriftung = format!("{name}: {text}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &beschriftung));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    if resp.hovered() || offen {
        p.rect_filled(wr, 4.0, heller(PAL.klappe, 18));
    }
    p.text(wr.center(), Align2::CENTER_CENTER, text, theme::schrift(theme::FS_TEXT), PAL.text);
    menue(&resp, titel, namen, aktuell)
}

/// Dither-Feld: Wortbreite und Rauschformung.
fn ditherfeld(ui: &mut Ui, rect: Rect, l: &mut LimiterEinstellung, u: &Umfeld) {
    let ctx = ui.ctx().clone();
    let id = Id::unique(("osynth-limiter-ditherfeld", u.plugin_id));
    vorbild::aufklappfeld(ui, &PAL, id, rect, 8.0);
    let zeile = |k: usize| Rect::from_min_size(pos2(rect.left() + 8.0, rect.top() + 8.0 + 38.0 * k as f32), vec2(rect.width() - 16.0, 36.0));
    // Wortbreite in der Reihenfolge des Vorbilds: Aus, 24 … 16 Bit
    let reihenfolge = LimiterDither::REIHENFOLGE;
    let namen: Vec<&str> = reihenfolge.iter().map(|d| d.name()).collect();
    let akt = reihenfolge.iter().position(|d| *d == l.dither).unwrap_or(0);
    let resp = ui.interact(Rect::NOTHING, id.with("naht"), Sense::hover());
    if let Some(w) = wahlzeile(ui, zeile(0), id.with("bits"), "Dither", "Dither Wortbreite", &namen, akt) {
        aendern(&ctx, l, u, &resp, lp::DITHER_VOLL, reihenfolge[w] as u8 as f64);
    }
    if let Some(w) = wahlzeile(ui, zeile(1), id.with("form"), "Rauschformung", "Rauschformung", &LimiterDitherForm::NAMEN, l.dither_form as usize) {
        aendern(&ctx, l, u, &resp, lp::DITHER_FORM, w as f64);
    }
}

/// Kleiner Schalter im Ausgangsfeld: Text oder Symbol; an = Fläche oder Licht in `farbe_an`.
#[allow(clippy::too_many_arguments)]
fn schalter(ui: &mut Ui, rect: Rect, id: Id, s: Option<Symbol>, text: &str, name: &str, an: bool, farbe_an: Color32, flaeche: bool) -> egui::Response {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, name));
    let p = ui.painter();
    if an && flaeche {
        p.rect_filled(rect, 2.0, if resp.hovered() { heller(farbe_an, 16) } else { farbe_an });
    } else if resp.hovered() {
        p.rect_filled(rect, 2.0, heller(PAL.klappe, 20));
    }
    if an && !flaeche {
        // Licht oben am Knopf
        let licht = Rect::from_min_max(pos2(rect.left() + 3.0, rect.top()), pos2(rect.right() - 3.0, rect.top() + 2.0));
        vorbild::schatten(p, licht.expand(1.0), 1.0, Vec2::ZERO, 5.0, deck(farbe_an, 0.45));
        p.rect_filled(licht, 1.0, farbe_an);
    }
    let f = if an || resp.hovered() { hex(0xffffff) } else { PAL.text };
    match s {
        Some(s) => vorbild::symbol(p, s, rect.center() + vec2(0.0, 0.5), 11.0, f),
        None => {
            p.text(rect.center(), Align2::CENTER_CENTER, text, theme::schrift_medium(theme::FS_NEBEN), f);
        }
    }
    resp
}

/// Ausgangsfeld: Regler für den Deckel, darunter DC-Filter, Sidechain löst aus, 1:1 Abhören,
/// Differenz abhören. Liefert die Fläche für die Zeile der Sidechain-Quelle.
fn ausgangsfeld(ui: &mut Ui, rect: Rect, l: &mut LimiterEinstellung, u: &Umfeld) -> Rect {
    let ctx = ui.ctx().clone();
    let id = Id::unique(("osynth-limiter-ausgangsfeld", u.plugin_id));
    vorbild::aufklappfeld(ui, &PAL, id, rect, 40.0);
    let mitte = pos2(rect.center().x, rect.top() + 46.0);
    let anker = pos2(rect.center().x, rect.top() - 44.0);
    let vorher = (lesen(l, lp::VERSTAERKUNG), lesen(l, lp::DECKEL_VOLL));
    let resp = param_regler(ui, id.with("deckel"), mitte, 54.0, 67.0, l, u, lp::DECKEL_VOLL, None, anker);
    if resp.changed() && ui.input(|i| i.modifiers.alt) {
        // gekoppelt: so viel leiser heraus, so viel lauter hinein
        let d = lesen(l, lp::DECKEL_VOLL) - vorher.1;
        aendern(&ctx, l, u, &resp, lp::VERSTAERKUNG, hundertstel(vorher.0 - d));
    }
    resp.on_hover_text("Deckel: höchster Pegel am Ausgang. Alt beim Ziehen: Die Verstärkung steigt um denselben Betrag.");

    let y = rect.top() + 92.0;
    let b = (rect.width() - 8.0) / 4.0;
    let feld = |k: usize| Rect::from_min_size(pos2(rect.left() + 4.0 + b * k as f32, y), vec2(b - 1.0, 19.0));
    for (k, param, s, text, name, farbe_an, flaeche, hilfe) in [
        (0usize, lp::DC_FILTER, None, "DC", "DC-Filter", PAL.blau, true, "DC-Filter: nimmt einen Gleichanteil weg, bevor begrenzt wird"),
        (1, lp::SIDECHAIN, Some(Symbol::Extern), "", "Sidechain löst aus", farbe::GRUEN, false, "Sidechain löst aus: Die Sidechain-Quelle bestimmt die Begrenzung statt des eigenen Signals (z. B. Stems wie der Master begrenzen)"),
        (2, lp::EINHEIT, None, "1:1", "1:1 Abhören", PAL.akzent, false, "1:1 Abhören: nimmt die Verstärkung am Ausgang wieder weg, zum Vergleich bei gleicher Lautstärke. Die Anzeigen zeigen weiter den Pegel mit Deckel."),
        (3, lp::DIFFERENZ, Some(Symbol::Kopfhoerer), "", "Differenz abhören", PAL.akzent, false, "Differenz abhören: nur das, was der Limiter wegnimmt"),
    ] {
        let an = gezeigt(&ctx, u, l, param) >= 0.5;
        let resp = schalter(ui, feld(k), id.with(("schalter", param)), s, text, name, an, farbe_an, flaeche);
        if resp.clicked() {
            aendern(&ctx, l, u, &resp, param, if an { 0.0 } else { 1.0 });
        }
        resp.on_hover_text(hilfe);
    }
    // die Sidechain löst gerade aus: kleines Licht am Schalter
    if u.geteilt.is_some_and(|g| g.anzeige.limiter.sidechain_aktiv.load(Ordering::Relaxed)) {
        ui.painter().circle_filled(feld(1).right_bottom() + vec2(-3.5, -3.5), 1.8, farbe::GRUEN);
    }
    Rect::from_min_max(pos2(rect.left() + 5.0, y + 25.0), pos2(rect.right() - 5.0, y + 43.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dither_in_der_fussleiste() {
        let mut l = LimiterEinstellung::default();
        assert_eq!(dither_text(&l), "Aus");
        l.dither = LimiterDither::Bit16;
        assert_eq!(dither_text(&l), "16 Bit (O)");
        l.dither_form = LimiterDitherForm::Gewichtet;
        l.dither = LimiterDither::Bit24;
        assert_eq!(dither_text(&l), "24 Bit (G)");
    }
}
