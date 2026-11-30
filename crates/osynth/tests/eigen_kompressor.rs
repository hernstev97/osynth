//! Bedientests des Kompressor-Fensters (OSY-58) ohne die App: `kompressor::fenster` in einem
//! Panel, simulierte Maus und Tastatur (egui_kittest). Keine Engine, nie hörbar.
//!
//! Der Test durch das echte Programm (Kompressor einfügen, Fenster öffnen, Schwelle ziehen,
//! sichern, neu öffnen) folgt, sobald das Fenster von Paket UQ da ist.
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::eigen::Umfeld;
use osynth::eigen::kompressor::{self, GRUNDGROESSE};
use osynth::theme;
use osynth_geraete::Geteilt;
use osynth_modell::{
    AutoGain, EigenArt, EigenGeraet, Erkennung, KompAnzeige, KompEinstellung, KompSeite, KompTyp, Messart, ParamBereich, ScFilterTyp, Verzerrung,
    komp_param, param_bereich,
};
use std::sync::Arc;
use std::sync::atomic::Ordering;

const PLUGIN: &str = "test-komp";

struct Zustand {
    e: KompEinstellung,
    geteilt: Option<Arc<Geteilt>>,
    umgangen: bool,
    kurz: bool,
}

type H = Harness<'static, Zustand>;

fn harness_mit(groesse: egui::Vec2, e: KompEinstellung, kurz: bool) -> H {
    let mut h = Harness::builder()
        .with_size(groesse)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(
            |ui, z: &mut Zustand| {
                let ganz = ui.ctx().content_rect();
                let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(ganz));
                ui.set_clip_rect(ganz);
                let u = Umfeld { plugin_id: PLUGIN, geteilt: z.geteilt.as_deref(), sidechain_gewaehlt: false, umgangen: z.umgangen };
                if z.kurz {
                    kompressor::kurz(&mut ui, Rect::from_min_size(ganz.min + vec2(10.0, 10.0), vec2(kompressor::KURZ_BREITE - 20.0, kompressor::KURZ_HOEHE)), &mut z.e, &u);
                } else {
                    kompressor::fenster(&mut ui, &mut z.e, &u);
                }
            },
            Zustand { e, geteilt: None, umgangen: false, kurz },
        );
    h.run_steps(3);
    h
}

fn harness(e: KompEinstellung) -> H {
    harness_mit(GRUNDGROESSE, e, false)
}

fn lage(h: &mut H, name: &str) -> Rect {
    h.step();
    let alle: Vec<Rect> = h.query_all_by_label(name).map(|n| n.rect()).collect();
    assert_eq!(alle.len(), 1, "„{name}“ gibt es {}-mal", alle.len());
    alle[0]
}

fn gibt_es(h: &mut H, name: &str) -> bool {
    h.step();
    h.query_all_by_label(name).next().is_some()
}

fn maus(h: &mut H, p: Pos2, an: bool, mods: Modifiers) {
    // Umschalt und Strg liest die Oberfläche aus dem Zustand der Tastatur
    h.event(Event::ModifiersChanged(mods));
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: an, modifiers: mods });
    h.step();
}

fn klick(h: &mut H, name: &str) {
    let p = lage(h, name).center();
    maus(h, p, true, Modifiers::NONE);
    maus(h, p, false, Modifiers::NONE);
    h.run_steps(2);
}

fn doppelklick(h: &mut H, name: &str) {
    // Abstand zu früheren Klicks, sonst zählt egui sie mit (Dreifachklick)
    h.run_steps(45);
    let p = lage(h, name).center();
    for _ in 0..2 {
        maus(h, p, true, Modifiers::NONE);
        maus(h, p, false, Modifiers::NONE);
    }
    h.run_steps(2);
}

/// Regler um `dy` Punkte senkrecht ziehen (negativ = nach oben). Erst ein Stück zur Seite,
/// damit das Ziehen sicher begonnen hat und kein Punkt des senkrechten Wegs verloren geht.
fn ziehen(h: &mut H, name: &str, dy: f32, mods: Modifiers) {
    let a = lage(h, name).center();
    maus(h, a, true, mods);
    let b = a + vec2(12.0, 0.0);
    h.event(Event::PointerMoved(b));
    h.step();
    for i in 1..=10 {
        h.event(Event::PointerMoved(b + vec2(0.0, dy * i as f32 / 10.0)));
        h.step();
    }
    let ende = b + vec2(0.0, dy);
    h.event(Event::PointerButton { pos: ende, button: PointerButton::Primary, pressed: false, modifiers: mods });
    h.run_steps(2);
    // Maus weg, damit nichts überfahren bleibt
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.event(Event::PointerMoved(Pos2::new(3.0, 3.0)));
    h.run_steps(2);
}

fn bereich(id: u32) -> ParamBereich {
    param_bereich(EigenArt::Kompressor, id).unwrap()
}

fn wert(h: &H, id: u32) -> f64 {
    EigenGeraet::Kompressor(h.state().e.clone()).wert(id).unwrap()
}

/// Erwarteter Wert nach dem Ziehen um `weg` (Anteil des Reglerwegs) vom Wert `von` aus.
fn erwartet(id: u32, von: f64, weg: f64) -> f64 {
    let b = bereich(id);
    kompressor::runden(&b, b.wert(b.normiert(von) + weg))
}

const UMSCHALT: Modifiers = Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: false, command: false };
const STRG: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true };

#[test]
fn regler_ziehen_setzt_das_modell_ueber_die_reglerwege() {
    use komp_param::*;
    let mut h = harness(KompEinstellung::default());
    let d = KompEinstellung::default();

    // 50 Punkte nach oben = ein Viertel des Reglerwegs
    ziehen(&mut h, "Schwelle", -50.0, Modifiers::NONE);
    assert_eq!(wert(&h, SCHWELLE), erwartet(SCHWELLE, d.schwelle_db, 0.25));
    assert_eq!(h.state().e.schwelle_db, -7.5);

    // Ratio: von 2:1 (ein Viertel des Wegs) auf die Mitte des Wegs = 5:1 (Stützpunkte des Modells)
    ziehen(&mut h, "Ratio", -50.0, Modifiers::NONE);
    assert_eq!(h.state().e.ratio, 5.0);
    // und zurück nach unten bis an den Anschlag
    ziehen(&mut h, "Ratio", 300.0, Modifiers::NONE);
    assert_eq!(h.state().e.ratio, 1.0);

    // Make-up, Attack, Release: Reglerwege mit ungleichen Schritten
    ziehen(&mut h, "Make-up", -100.0, Modifiers::NONE);
    assert_eq!(wert(&h, MAKEUP), erwartet(MAKEUP, d.makeup_db, 0.5));
    ziehen(&mut h, "Attack", -50.0, Modifiers::NONE);
    assert_eq!(wert(&h, ATTACK), erwartet(ATTACK, d.attack_ms, 0.25));
    ziehen(&mut h, "Release", -50.0, Modifiers::NONE);
    assert_eq!(wert(&h, RELEASE), erwartet(RELEASE, d.release_ms, 0.25));
    assert_eq!(h.state().e.release_ms, 275.0);
    ziehen(&mut h, "Knie", 40.0, Modifiers::NONE);
    assert_eq!(wert(&h, KNEE), erwartet(KNEE, d.knee, -0.2));

    // Eingang, Ausgang, Mix, Schwelle des Limiters
    ziehen(&mut h, "Eingang", -20.0, Modifiers::NONE);
    assert_eq!(h.state().e.eingang_db, 6.0);
    ziehen(&mut h, "Ausgang", 20.0, Modifiers::NONE);
    assert_eq!(h.state().e.ausgang_db, -6.0);
    ziehen(&mut h, "Mix", 100.0, Modifiers::NONE);
    assert_eq!(h.state().e.mix, 0.5);
    ziehen(&mut h, "Limiter Schwelle", 100.0, Modifiers::NONE);
    assert_eq!(h.state().e.limiter_schwelle_db, -5.0);

    // Umschalt = fein: derselbe Weg, ein Zehntel der Wirkung
    let vor = h.state().e.schwelle_db;
    ziehen(&mut h, "Schwelle", 100.0, UMSCHALT);
    assert_eq!(wert(&h, SCHWELLE), erwartet(SCHWELLE, vor, -0.05));

    // Doppelklick und Strg-Klick: Standardwert
    doppelklick(&mut h, "Schwelle");
    assert_eq!(h.state().e.schwelle_db, d.schwelle_db);
    let p = lage(&mut h, "Make-up").center();
    h.run_steps(45);
    maus(&mut h, p, true, STRG);
    maus(&mut h, p, false, STRG);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(2);
    assert_eq!(h.state().e.makeup_db, d.makeup_db);

    // Mausrad: eine Raste = 2 % des Wegs
    let p = lage(&mut h, "Schwelle").center();
    h.event(Event::PointerMoved(p));
    h.step();
    h.event(Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, 1.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE });
    h.run_steps(2);
    assert_eq!(wert(&h, SCHWELLE), erwartet(SCHWELLE, d.schwelle_db, 0.02));
}

#[test]
fn rastregler_verzerrung() {
    let mut h = harness(KompEinstellung::default());
    // vier Stellungen auf 200 Punkten: je 67 Punkte eine Rastung
    ziehen(&mut h, "Verzerrung", -70.0, Modifiers::NONE);
    assert_eq!(h.state().e.verzerrung, Verzerrung::Weich);
    ziehen(&mut h, "Verzerrung", -140.0, Modifiers::NONE);
    assert_eq!(h.state().e.verzerrung, Verzerrung::Clip);
    // Klick auf eine Stellung wählt sie
    klick(&mut h, "Verzerrung Hart");
    assert_eq!(h.state().e.verzerrung, Verzerrung::Hart);
    klick(&mut h, "Verzerrung Aus");
    assert_eq!(h.state().e.verzerrung, Verzerrung::Aus);
}

#[test]
fn tasten_und_umschalter() {
    let mut h = harness(KompEinstellung::default());
    // sieben Schaltungstypen
    for typ in KompTyp::ALLE.into_iter().rev() {
        klick(&mut h, typ.name());
        assert_eq!(h.state().e.typ, typ);
    }
    // Auto Gain: drei Tasten, genau eine gilt
    klick(&mut h, "Auto Gain −12 dB");
    assert_eq!(h.state().e.auto_gain, AutoGain::Minus12Db);
    klick(&mut h, "Auto Gain 0 dB");
    assert_eq!(h.state().e.auto_gain, AutoGain::NullDb);
    klick(&mut h, "Auto Gain Aus");
    assert_eq!(h.state().e.auto_gain, AutoGain::Aus);
    // Schalter: an und wieder aus
    klick(&mut h, "Release automatisch");
    assert!(h.state().e.auto_release);
    klick(&mut h, "Release automatisch");
    assert!(!h.state().e.auto_release);
    klick(&mut h, "Limiter");
    assert!(h.state().e.limiter);
    // Anzeige: Zeiger | Kurve
    klick(&mut h, "Anzeige Kurve");
    assert_eq!(h.state().e.anzeige, KompAnzeige::Kurve);
    klick(&mut h, "Anzeige Zeiger");
    assert_eq!(h.state().e.anzeige, KompAnzeige::Zeiger);
}

#[test]
fn seite_sidechain() {
    let mut h = harness(KompEinstellung::default());
    assert!(gibt_es(&mut h, "Mix") && !gibt_es(&mut h, "Sidechain-Filter Frequenz"));
    klick(&mut h, "Seite Sidechain");
    assert_eq!(h.state().e.seite, KompSeite::Sidechain);
    // die Seite „Ausgang“ ist weg, die Regler der Sidechain sind da
    assert!(!gibt_es(&mut h, "Mix") && !gibt_es(&mut h, "Limiter"));
    klick(&mut h, "Erkennung Summe");
    assert_eq!(h.state().e.erkennung, Erkennung::Summe);
    klick(&mut h, "Messart RMS");
    assert_eq!(h.state().e.messart, Messart::Rms);
    klick(&mut h, "Sidechain-Filter");
    assert!(h.state().e.sc_filter);
    klick(&mut h, "Sidechain abhören");
    assert!(h.state().e.abhoeren);
    klick(&mut h, "Filterart Tiefpass");
    assert_eq!(h.state().e.sc_filter_typ, ScFilterTyp::Tiefpass);
    // Gain wirkt nur bei Glocke und Höhen-Shelf: beim Tiefpass gedimmt
    let vor = h.state().e.sc_gain_db;
    ziehen(&mut h, "Sidechain-Filter Gain", -50.0, Modifiers::NONE);
    assert_eq!(h.state().e.sc_gain_db, vor);
    klick(&mut h, "Filterart Glocke");
    assert_eq!(h.state().e.sc_filter_typ, ScFilterTyp::Glocke);
    ziehen(&mut h, "Sidechain-Filter Gain", -50.0, Modifiers::NONE);
    assert_eq!(h.state().e.sc_gain_db, 9.0);
    let d = KompEinstellung::default();
    ziehen(&mut h, "Sidechain-Filter Frequenz", -50.0, Modifiers::NONE);
    assert_eq!(wert(&h, komp_param::SC_FREQUENZ), erwartet(komp_param::SC_FREQUENZ, d.sc_frequenz, 0.25));
    ziehen(&mut h, "Sidechain-Filter Q", -50.0, Modifiers::NONE);
    assert_eq!(wert(&h, komp_param::SC_Q), erwartet(komp_param::SC_Q, d.sc_q, 0.25));
    // zurück zur Seite „Ausgang“: Regler sind wieder da, die Einstellungen der Sidechain bleiben
    klick(&mut h, "Seite Ausgang");
    assert!(gibt_es(&mut h, "Mix"));
    assert!(h.state().e.sc_filter && h.state().e.abhoeren);
}

#[test]
fn gedimmte_regler_je_typ_sind_nicht_bedienbar() {
    use komp_param::*;
    // VCA Klassik: kein Knie, feste Zeiten, keine Taste „Auto“
    let mut h = harness(KompEinstellung { typ: KompTyp::KlassikVca, ..Default::default() });
    let d = KompEinstellung::default();
    for name in ["Knie", "Attack", "Release"] {
        ziehen(&mut h, name, -50.0, Modifiers::NONE);
        doppelklick(&mut h, &format!("{name} Wert"));
    }
    klick(&mut h, "Release automatisch");
    let e = &h.state().e;
    assert_eq!((e.knee, e.attack_ms, e.release_ms, e.auto_release), (d.knee, d.attack_ms, d.release_ms, d.auto_release));
    assert!(!gibt_es(&mut h, "Knie eingeben"), "gedimmter Regler öffnet kein Eingabefeld");
    // die übrigen Regler gehen weiter
    ziehen(&mut h, "Schwelle", -50.0, Modifiers::NONE);
    assert_ne!(h.state().e.schwelle_db, d.schwelle_db);

    // FET Studio: nur das Knie fehlt
    klick(&mut h, KompTyp::StudioFet.name());
    ziehen(&mut h, "Knie", -50.0, Modifiers::NONE);
    assert_eq!(h.state().e.knee, d.knee);
    ziehen(&mut h, "Attack", -50.0, Modifiers::NONE);
    assert_eq!(wert(&h, ATTACK), erwartet(ATTACK, d.attack_ms, 0.25));
    klick(&mut h, "Release automatisch");
    assert!(h.state().e.auto_release);
    // Peak/RMS nur beim Digital-Typ
    klick(&mut h, "Seite Sidechain");
    klick(&mut h, "Messart RMS");
    assert_eq!(h.state().e.messart, Messart::Peak);
    klick(&mut h, KompTyp::Digital.name());
    klick(&mut h, "Messart RMS");
    assert_eq!(h.state().e.messart, Messart::Rms);
    // Die Tabelle selbst: Jeder Typ ohne Knie lässt das Knie stehen
    for (typ, r) in kompressor::TYP_REGLER {
        klick(&mut h, typ.name());
        let vor = h.state().e.knee;
        ziehen(&mut h, "Knie", 30.0, Modifiers::NONE);
        assert_eq!(h.state().e.knee != vor, r.knie, "{typ:?}");
    }
}

#[test]
fn zahl_eintippen() {
    let mut h = harness(KompEinstellung::default());
    doppelklick(&mut h, "Schwelle Wert");
    assert!(gibt_es(&mut h, "Schwelle eingeben"));
    // die vorgelegte Zahl ist markiert: Tippen ersetzt sie
    h.event(Event::Text("-31,5".into()));
    h.step();
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().e.schwelle_db, -31.5);
    assert!(!gibt_es(&mut h, "Schwelle eingeben"));
    // Esc bricht ab
    doppelklick(&mut h, "Ratio Wert");
    h.event(Event::Text("12".into()));
    h.step();
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert_eq!(h.state().e.ratio, KompEinstellung::default().ratio);
    // Einheit und Bereich: „2 s“ sind 2000 ms, zu große Werte enden am Anschlag
    doppelklick(&mut h, "Release Wert");
    h.event(Event::Text("2 s".into()));
    h.step();
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().e.release_ms, 2000.0);
    doppelklick(&mut h, "Make-up Wert");
    h.event(Event::Text("99".into()));
    h.step();
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().e.makeup_db, 50.0);
}

#[test]
fn skalierung_im_festen_seitenverhaeltnis() {
    let namen = ["Schwelle", "Ratio", "Release", "Eingang", "Ausgang", "Mix", "Klar Digital", "Opto Röhre", "Anzeige Kurve", "Seite Sidechain", "Auto Gain 0 dB"];
    let mut klein = harness_mit(GRUNDGROESSE, KompEinstellung::default(), false);
    let mut gross = harness_mit(GRUNDGROESSE * 1.5, KompEinstellung::default(), false);
    // breiteres Fenster: Der Inhalt bleibt im Seitenverhältnis und steht mittig
    let mut breit = harness_mit(GRUNDGROESSE + vec2(240.0, 0.0), KompEinstellung::default(), false);
    for name in namen {
        let (a, b, c) = (lage(&mut klein, name), lage(&mut gross, name), lage(&mut breit, name));
        for (x, y) in [(a.min.x, b.min.x), (a.min.y, b.min.y), (a.max.x, b.max.x), (a.max.y, b.max.y)] {
            // Kanten von Tasten liegen auf dem Pixelraster: ein Punkt Spiel
            assert!((x * 1.5 - y).abs() <= 1.0, "{name}: {a:?} → {b:?}");
        }
        assert!((b.width() / a.width() - 1.5).abs() < 0.04, "{name}: Breite {} → {}", a.width(), b.width());
        assert!((c.min.x - a.min.x - 120.0).abs() <= 0.5 && (c.min.y - a.min.y).abs() <= 0.5, "{name}: {a:?} → {c:?}");
        assert!((c.width() - a.width()).abs() <= 0.5, "{name}");
    }
    // Bedienung im großen Fenster: derselbe Weg in Punkten, dieselbe Wirkung
    ziehen(&mut gross, "Ratio", -50.0, Modifiers::NONE);
    assert_eq!(gross.state().e.ratio, 5.0);
    // sehr kleines Fenster: nichts bricht, alles bleibt erreichbar
    let mut winzig = harness_mit(kompressor::MINDESTGROESSE * 0.6, KompEinstellung::default(), false);
    klick(&mut winzig, "VCA Bus");
    assert_eq!(winzig.state().e.typ, KompTyp::BusVca);
}

/// Einen Block lang Werte schreiben, wie es der Audio-Thread täte.
fn block(g: &Geteilt, ein: f32, minderung: f32) {
    let az = &g.anzeige;
    az.bloecke.fetch_add(1, Ordering::Relaxed);
    az.ein_spitze[0].anheben(ein);
    az.ein_spitze[1].anheben(ein);
    az.aus_spitze[0].anheben(ein * 0.5);
    az.aus_spitze[1].anheben(ein * 0.5);
    az.minderung_db.setzen(minderung);
    az.minderung_max_db.anheben(minderung);
    az.detektor_db.setzen(-12.0);
}

#[test]
fn anzeigen_folgen_der_engine_und_ruhen_ohne_sie() {
    let mut h = harness(KompEinstellung::default());
    // ohne Engine: alles ruht, nichts fordert neue Bilder an
    h.run_steps(5);
    let l = kompressor::lauf_stand(&h.ctx, PLUGIN);
    assert_eq!((l.zeiger.lage, l.minderung, l.ein_max), (1.0, 0.0, -144.0));
    assert!(l.verlauf.is_empty());
    assert!(!h.ctx.has_requested_repaint(), "ohne Engine fordert die Anzeige kein neues Bild an");

    let g = Geteilt::neu(&EigenGeraet::Kompressor(KompEinstellung::default()));
    h.state_mut().geteilt = Some(g.clone());
    // der Zeiger ist träge: nach einem Bild kaum bewegt, nach einer Sekunde am Ziel (10 dB = Mitte)
    block(&g, 0.5, 10.0);
    h.step();
    let l = kompressor::lauf_stand(&h.ctx, PLUGIN);
    assert!(l.zeiger.lage > 0.9 && l.zeiger.lage < 1.0, "Zeiger springt nicht: {}", l.zeiger.lage);
    assert!(h.ctx.has_requested_repaint(), "solange sich etwas bewegt, kommt das nächste Bild");
    let mut tiefste = 1.0f32;
    for _ in 0..60 {
        block(&g, 0.5, 10.0);
        h.step();
        tiefste = tiefste.min(kompressor::lauf_stand(&h.ctx, PLUGIN).zeiger.lage);
    }
    let l = kompressor::lauf_stand(&h.ctx, PLUGIN);
    assert!((l.zeiger.lage - 0.5).abs() < 0.004, "Zeiger am Ziel: {}", l.zeiger.lage);
    assert!(tiefste > 0.47, "höchstens leichtes Überschwingen: {tiefste}");
    assert_eq!(l.minderung, 10.0);
    assert!((l.ein_max - -6.02).abs() < 0.01 && (l.aus_max - -12.04).abs() < 0.01, "{} {}", l.ein_max, l.aus_max);
    assert!(l.verlauf.len() >= 28, "Verlauf sammelt etwa 30 Werte je Sekunde: {}", l.verlauf.len());
    assert!(l.verlauf.iter().all(|v| *v == 10.0));
    assert!(lage(&mut h, "Eingang Spitze").width() > 20.0);

    // Klick auf das Spitzenwertfeld setzt zurück (ohne neues Signal bleibt es bei −∞)
    for _ in 0..3 {
        g.anzeige.bloecke.fetch_add(1, Ordering::Relaxed);
        h.step();
    }
    klick(&mut h, "Eingang Spitze");
    assert_eq!(kompressor::lauf_stand(&h.ctx, PLUGIN).ein_max, -144.0);
    assert!(kompressor::lauf_stand(&h.ctx, PLUGIN).aus_max > -13.0, "Ausgang bleibt stehen");

    // umgangen: Das Gerät rechnet nicht, der letzte Wert der Engine gilt nicht mehr
    h.state_mut().umgangen = true;
    for _ in 0..90 {
        g.anzeige.bloecke.fetch_add(1, Ordering::Relaxed);
        h.step();
    }
    let l = kompressor::lauf_stand(&h.ctx, PLUGIN);
    assert!((l.zeiger.lage - 1.0).abs() < 0.004 && l.minderung == 0.0, "umgangen: Zeiger in Ruhe ({})", l.zeiger.lage);
    h.state_mut().umgangen = false;
    for _ in 0..60 {
        block(&g, 0.5, 10.0);
        h.step();
    }
    assert!(kompressor::lauf_stand(&h.ctx, PLUGIN).zeiger.lage < 0.6);

    // die Engine hält an (Blockzähler steht): Zeiger und Meter laufen in Ruhe, der Verlauf
    // läuft aus, dann fordert die Anzeige keine Bilder mehr an
    for _ in 0..(60.0 * (kompressor::VERLAUF_S + 4.0)) as usize {
        h.step();
    }
    let l = kompressor::lauf_stand(&h.ctx, PLUGIN);
    assert_eq!((l.zeiger.lage, l.minderung), (1.0, 0.0));
    assert!(l.ein[0] <= -60.0 && l.verlauf.is_empty());
    h.step();
    assert!(!h.ctx.has_requested_repaint(), "in Ruhe kein neues Bild");
}

#[test]
fn kurzfassung_in_der_kette() {
    let mut h = harness_mit(vec2(kompressor::KURZ_BREITE, kompressor::KURZ_HOEHE + 20.0), KompEinstellung::default(), true);
    // Regler wie im Bestand: 200 Punkte für den ganzen Weg
    ziehen(&mut h, "Kette Ratio", -50.0, Modifiers::NONE);
    assert_eq!(h.state().e.ratio, 5.0);
    ziehen(&mut h, "Kette Schwelle", -50.0, Modifiers::NONE);
    assert_eq!(h.state().e.schwelle_db, -7.5);
    ziehen(&mut h, "Kette Make-up", -100.0, Modifiers::NONE);
    assert_eq!(wert(&h, komp_param::MAKEUP), erwartet(komp_param::MAKEUP, 0.0, 0.5));
    // Typ über das Auswahlfeld
    klick(&mut h, "Kette Schaltung: Klar Digital");
    klick(&mut h, "FET Vintage");
    assert_eq!(h.state().e.typ, KompTyp::VintageFet);
    assert!(gibt_es(&mut h, "Kette Schaltung: FET Vintage"));
    // die Kurzfassung passt in ihre Höhe: Der unterste Regler liegt im Bild
    assert!(lage(&mut h, "Kette Ratio").max.y <= kompressor::KURZ_HOEHE + 10.0);
}
