//! Einrasten (OSY-4, Stevens Entscheidung 30.11.): Knopfgruppe `[Magnet | 1/16 ⌄]` in
//! Arrangement und Pianoroll, je Editor ein eigener Zustand. Klick auf den Magnet und die
//! Taste N schalten um; ohne Einrasten landen gezogene Clips und Noten zwischen den
//! Rasterlinien. Simulierte Maus und Tastatur, Engine ohne Audio-Gerät (nie hörbar).
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::aktion::Aktion;
use osynth::app::{App, Start};
use osynth::arrangement::{ArrDaten, Arrangement};
use osynth::pianoroll::{Pianoroll, RollDaten};
use osynth::verlauf::Verlauf;
use osynth::wellenform::Wellenformen;
use osynth::zustand::Auswahl;
use osynth::{bearbeiten as b, theme};
use osynth_engine::Status;
use osynth_modell::{ClipInhalt, MidiClip, Note, Projekt, SpurArt};

// ---------------------------------------------------------------------------------------
// Ganze App: Magnet-Knopf und Taste N
// ---------------------------------------------------------------------------------------

fn druecken<T>(h: &mut Harness<T>, pos: Pos2, an: bool, mods: Modifiers) {
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: an, modifiers: mods });
    h.step();
}

fn klick<T>(h: &mut Harness<T>, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.step();
    druecken(h, pos, true, Modifiers::NONE);
    druecken(h, pos, false, Modifiers::NONE);
    h.run_steps(2);
}

fn taste<T>(h: &mut Harness<T>, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        h.event(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
        h.step();
    }
    h.run_steps(2);
}

/// Die beiden Magnet-Knöpfe (Arrangement oben, Pianoroll unten).
fn magnete(h: &Harness<App>) -> (Rect, Rect) {
    let mut r: Vec<Rect> = h.get_all_by_label("Einrasten (N)").map(|n| n.rect()).collect();
    assert_eq!(r.len(), 2, "je ein Magnet in Arrangement und Pianoroll");
    r.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
    (r[0], r[1])
}

fn an(h: &Harness<App>) -> (bool, bool) {
    (h.state().arrangement().raster.an, h.state().pianoroll().raster.an)
}

#[test]
fn magnet_und_taste_n_schalten_um() {
    // Demo mit offenem Editor (Clip „Bass Drop“), wie das Beispiel `ansicht`
    let app = App::aufbauen(&egui::Context::default(), None, Start::Demo(Some("editor".into())));
    let mut h = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    h.run_steps(4);
    assert_eq!(an(&h), (true, true), "Einrasten ist anfangs an");
    let (arr, roll) = magnete(&h);

    // Klick auf den Magnet des Arrangements: nur dort aus, die Pianoroll bleibt an
    klick(&mut h, arr.center());
    assert_eq!(an(&h), (false, true));
    klick(&mut h, arr.center());
    assert_eq!(an(&h), (true, true));
    // Magnet der Pianoroll
    klick(&mut h, roll.center());
    assert_eq!(an(&h), (true, false));

    // N wirkt im Editor mit Fokus: zuletzt in die Pianoroll geklickt → dort wieder an
    taste(&mut h, Key::N, Modifiers::NONE);
    assert_eq!(an(&h), (true, true));
    taste(&mut h, Key::N, Modifiers::NONE);
    assert_eq!(an(&h), (true, false));
    // Fokus ins Arrangement (zweimal auf dessen Magnet: Zustand bleibt), dann N
    klick(&mut h, arr.center());
    klick(&mut h, arr.center());
    assert_eq!(an(&h), (true, false));
    taste(&mut h, Key::N, Modifiers::NONE);
    assert_eq!(an(&h), (false, false));

    // Der Rasterwert bleibt beim Umschalten erhalten und steht weiter im Knopf
    assert_eq!(h.state().arrangement().raster.wert, osynth::raster::Raster::Sechzehntel);
    assert!(h.query_all_by_label("1/16").count() >= 2, "Wert neben beiden Magneten");
}

#[test]
fn taste_n_und_strg_n() {
    use osynth::tasten::{self, Taste};
    let mut h = Harness::builder().build_ui_state(|ui, g: &mut Vec<Taste>| g.extend(tasten::abholen(ui.ctx())), Vec::new());
    taste(&mut h, Key::N, Modifiers::NONE);
    taste(&mut h, Key::N, Modifiers::CTRL);
    assert_eq!(h.state().as_slice(), [Taste::Einrasten, Taste::Neu]);
    assert_eq!(tasten::text(Taste::Einrasten), "N");
}

// ---------------------------------------------------------------------------------------
// Arrangement und Pianoroll einzeln: Ziehen ohne Einrasten
// ---------------------------------------------------------------------------------------

struct Bild {
    arr: Arrangement,
    roll: Pianoroll,
    p: Projekt,
    st: Status,
    auswahl: Auswahl,
    aktionen: Vec<Aktion>,
    wellen: Wellenformen,
    verlauf: Verlauf,
    rolle: bool,
    rect: Rect,
}

fn harness(rolle: bool) -> (Harness<'static, Bild>, String) {
    let mut p = Projekt::neu("Test", 120.0);
    p.spur_hinzufuegen("Audio", SpurArt::Audio);
    let s = p.spur_hinzufuegen("Synth", SpurArt::Midi);
    let noten = vec![Note { tonhoehe: 60, start: 0.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false }];
    let id = s.clip_hinzufuegen("Hook", 16.0, 16.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() })).id.clone();
    let mut roll = Pianoroll::default();
    roll.oeffnen(&id);
    let bild = Bild {
        arr: Arrangement::default(),
        roll,
        verlauf: Verlauf::neu(&p),
        p,
        st: Status::default(),
        auswahl: Auswahl::default(),
        aktionen: Vec::new(),
        wellen: Wellenformen::default(),
        rolle,
        rect: Rect::NOTHING,
    };
    let mut h = Harness::builder().with_size(vec2(1600.0, 700.0)).with_context_setup(|ctx| theme::einrichten(ctx)).build_ui_state(
        |ui, b: &mut Bild| {
            let rect = ui.max_rect();
            b.rect = rect;
            if b.rolle {
                b.roll.zeichnen(ui, rect, RollDaten { projekt: &mut b.p, status: &b.st, aktionen: &mut b.aktionen });
            } else {
                let pfad = |s: &osynth_modell::SampleVerweis| std::path::PathBuf::from(&s.datei);
                b.arr.zeichnen(
                    ui,
                    rect,
                    ArrDaten {
                        projekt: &mut b.p,
                        status: &b.st,
                        auswahl: &mut b.auswahl,
                        aktionen: &mut b.aktionen,
                        wellen: &mut b.wellen,
                        sample_pfad: &pfad,
                        extern_ziehen: None,
                        aufnahme: None,
                        startmarker: 0.0,
                    },
                );
            }
            let haelt = ui.input(|i| i.pointer.any_down());
            b.verlauf.bild_ende(&b.p, haelt);
        },
        bild,
    );
    h.run_steps(3);
    (h, id)
}

fn ziehen(h: &mut Harness<Bild>, von: Pos2, nach: Pos2) {
    h.event(Event::PointerMoved(von));
    h.step();
    druecken(h, von, true, Modifiers::NONE);
    for i in 1..=8 {
        h.event(Event::PointerMoved(von + (nach - von) * (i as f32 / 8.0)));
        h.step();
    }
    druecken(h, nach, false, Modifiers::NONE);
    h.run_steps(2);
}

/// Abstand zur nächsten Sechzehntel in Sechzehnteln (0 = auf der Rasterlinie, 0,5 = mittig).
fn neben_raster(s: f64) -> f64 {
    (s / 0.25 - (s / 0.25).round()).abs()
}

/// Mitte einer Spur bei Schlag `s` im Arrangement.
fn punkt(h: &Harness<Bild>, spur: usize, s: f64) -> Pos2 {
    let a = &h.state().arr;
    let o = h.state().rect.min;
    let x0 = o.x + 1.0 + theme::SPURKOPF_B;
    let y0 = o.y + 1.0 + theme::WERKZEUG_H + theme::LINEAL_H;
    pos2(x0 + a.achse.x(s), y0 + spur as f32 * theme::SPUR_H + theme::SPUR_H / 2.0 + 6.0)
}

#[test]
fn clip_ohne_einrasten_landet_zwischen_den_linien() {
    let (mut h, id) = harness(false);
    // Magnet in der Werkzeugleiste des Arrangements aus
    let m = h.get_by_label("Einrasten (N)").rect().center();
    klick(&mut h, m);
    assert!(!h.state().arr.raster.an);
    // Clip bei Schlag 16 um 8,1 Schläge ziehen: landet bei 24,1 statt auf 24
    let von = punkt(&h, 1, 24.0);
    let nach = punkt(&h, 1, 32.1);
    ziehen(&mut h, von, nach);
    let pos = b::clip(&h.state().p, &id).unwrap().position;
    let toleranz = 1.0 / h.state().arr.achse.px_pro_schlag;
    assert!((pos - 24.1).abs() <= toleranz, "Position {pos}");
    assert!(neben_raster(pos) > 0.2, "liegt auf dem Raster: {pos}");

    // Magnet wieder an: derselbe Zug rastet ein
    klick(&mut h, m);
    let von = punkt(&h, 1, pos + 8.0);
    let nach = punkt(&h, 1, pos + 8.0 + 4.1);
    ziehen(&mut h, von, nach);
    let pos = b::clip(&h.state().p, &id).unwrap().position;
    assert_eq!(neben_raster(pos), 0.0, "Position {pos}");
}

/// Bildschirmpunkt für Schlag `s` (absolut) und Tonhöhe `ton` in der Pianoroll.
fn roll_punkt(h: &Harness<Bild>, s: f64, ton: u8) -> Pos2 {
    let r = &h.state().roll;
    let o = h.state().rect.min;
    let x0 = o.x + osynth::pianoroll::KLAVIATUR_B;
    let y0 = o.y + osynth::pianoroll::LINEAL_H;
    pos2(x0 + r.achse.x(s), y0 + (r.oben - ton as f32 - 1.0) * r.zeile_h + r.zeile_h / 2.0)
}

fn note(h: &Harness<Bild>, id: &str) -> Note {
    match &b::clip(&h.state().p, id).unwrap().inhalt {
        ClipInhalt::Midi(m) => m.noten[0],
        _ => panic!(),
    }
}

#[test]
fn note_ohne_einrasten_landet_zwischen_den_linien() {
    let (mut h, id) = harness(true);
    // wie Taste N in der Pianoroll (die Kopfleiste mit dem Knopf zeichnet die App)
    h.state_mut().roll.taste(osynth::tasten::Taste::Einrasten, &mut Projekt::neu("leer", 120.0), 0.0);
    assert!(!h.state().roll.raster.an);
    // Note C3 bei Schlag 0 des Clips: 1,1 Schläge nach rechts → Start 1,1 statt 1,0
    let von = roll_punkt(&h, 16.4, 60);
    let nach = roll_punkt(&h, 17.5, 60);
    ziehen(&mut h, von, nach);
    let n = note(&h, &id);
    let toleranz = 1.0 / h.state().roll.achse.px_pro_schlag;
    assert!((n.start - 1.1).abs() <= toleranz, "Start {}", n.start);
    assert!(neben_raster(n.start) > 0.2, "liegt auf dem Raster: {}", n.start);
    // Länge am rechten Rand frei ziehen: 1,0 → etwa 1,6
    let mut von = roll_punkt(&h, 16.0 + n.start + n.laenge, 60);
    von.x -= 2.0;
    let nach = von + vec2((0.6 * h.state().roll.achse.px_pro_schlag) as f32, 0.0);
    ziehen(&mut h, von, nach);
    let l = note(&h, &id).laenge;
    assert!((l - 1.6).abs() <= toleranz, "Länge {l}");
    assert!(neben_raster(l) > 0.2, "Länge auf dem Raster: {l}");
}
