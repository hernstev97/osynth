//! OSY-50: Der rechts stehende Master verdeckt keinen Kanalzug. Demo-Projekt „Nachtfahrt“
//! (12 Kanalzüge) auf HDMI-A-1 (1920 × 1080 bei 1,0) und DP-2 (2259 × 1271 bei 1,7): alle
//! Kanäle ganz sichtbar. In einem schmaleren Fenster (1500 × 1080) wird gescrollt: ganz nach
//! rechts ist „Delay Return“ ganz sichtbar, und am Master steht nie ein halber Kanalzug.
//! Echte App, Engine ohne Audio-Gerät.
use eframe::egui::{self, Event, Modifiers, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::theme;
use osynth::zustand::UntenReiter;

fn fader(h: &Harness<App>, name: &str) -> Rect {
    h.query_all_by_label(&format!("Fader {name}")).last().map(|n| n.rect()).unwrap_or_else(|| panic!("Kanalzug {name} fehlt"))
}

fn pruefen(b: f32, hoehe: f32, ppp: f32) {
    eprintln!("Größe {b}×{hoehe} bei {ppp}");
    let app = App::aufbauen(&egui::Context::default(), None, Start::Demo(None));
    let mut h = Harness::builder()
        .with_size(vec2(b, hoehe))
        .with_pixels_per_point(ppp)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    h.state_mut().einstellen(|_, _, r| *r = UntenReiter::Mixer);
    for _ in 0..5 {
        h.step();
    }
    let master = fader(&h, "Master");
    // Kanalzug aus der Fader-Fläche: deren Mitte liegt etwa 3 Punkte rechts der Zugmitte
    // (Skala links, Pegel rechts); Kanalzüge 104 breit, der Master 118
    let zug = |r: Rect| (r.center().x - 3.0 - theme::KANAL_B / 2.0, r.center().x - 3.0 + theme::KANAL_B / 2.0);
    let master_l = master.center().x - 3.0 - 118.0 / 2.0;
    // Am Master nie ein angeschnittener Kanalzug: jeder Zug liegt ganz davor oder ganz dahinter
    let rand_frei = |h: &Harness<App>| {
        for n in h.query_all_by_label_contains("Fader ") {
            let (l, r) = zug(n.rect());
            if (n.rect().center().x - master.center().x).abs() < 1.0 {
                continue;
            }
            assert!(!(l < master_l - 2.0 && r > master_l + 2.0), "Kanalzug steht halb unter dem Master ({l}…{r}, Master ab {master_l})");
        }
    };
    rand_frei(&h);
    // ganz nach rechts scrollen, Zeiger über dem leeren Send-Bereich des ersten Zugs
    let kick = fader(&h, "Kick");
    let p = egui::pos2(kick.center().x, kick.top() - 105.0);
    h.event(Event::PointerMoved(p));
    for _ in 0..40 {
        h.event(Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -400.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE });
        h.step();
    }
    for _ in 0..10 {
        h.step();
    }
    rand_frei(&h);
    let (_, delay_r) = zug(fader(&h, "Delay Return"));
    assert!(delay_r <= master_l + 2.0, "{b}×{hoehe}: „Delay Return“ endet bei {delay_r}, Master beginnt bei {master_l}");
}

#[test]
fn master_verdeckt_keinen_kanal() {
    pruefen(1920.0, 1080.0, 1.0);
    pruefen(2259.0, 1271.0, 1.7);
    // schmaleres Fenster: hier muss gescrollt werden
    pruefen(1500.0, 1080.0, 1.0);
}
