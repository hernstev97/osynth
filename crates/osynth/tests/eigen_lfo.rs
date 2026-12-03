//! Oberflächentests für das OSYNTH LFO-Tool (OSY-112): Inline-Ansicht, Detail-Popout,
//! Werks-Presets (Trance Gates), interaktiver Kurveneditor, Dual-Theme und 0-Hz-Idle.
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::eigen::{self, Umfeld, lfo};
use osynth::theme::{self, OberflaechenThema};
use osynth_modell::lfo::{LFO_WERKS_PRESETS, LfoEinstellung, LfoRate, lfo_werks_preset};
use osynth_modell::EigenArt;

fn klick<T>(h: &mut Harness<T>, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.step();
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

#[test]
fn lfo_tool_im_plugin_menue_und_hat_detailfenster() {
    let infos = eigen::plugin_infos();
    assert!(infos.iter().any(|p| p.plugin_id == EigenArt::LfoTool.kennung() && p.name == "LFO-Tool"));
    assert!(eigen::hat_detailfenster(EigenArt::LfoTool));
}

#[test]
fn lfo_kurz_und_fenster_presets_und_null_hz_idle_in_beiden_themes() {
    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        let mut h = Harness::builder()
            .with_size(vec2(960.0, 560.0))
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, e: &mut LfoEinstellung| {
                    let u = Umfeld { plugin_id: "lfo-test", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    lfo::fenster(ui, e, &u);
                },
                LfoEinstellung::default(),
            );
        h.run_steps(4);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "{thema:?}: LFO-Fenster muss im Leerlauf 0 Hz halten");

        // Nächstes Werks-Preset per „>“-Knopf durchschalten
        let vor_name = h.state().preset_name.clone();
        let next = h.get_by_label("Nächstes Werks-Preset").rect().center();
        klick(&mut h, next);
        assert_ne!(h.state().preset_name, vor_name, "Preset-Weiterschalter muss nächstes Werks-Preset laden");

        // Filter-Schalter aktivieren
        let flt = h.get_by_label("Filter umschalten").rect().center();
        let vor_flt = h.state().filter_an;
        klick(&mut h, flt);
        assert_ne!(h.state().filter_an, vor_flt);
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}

#[test]
fn lfo_kurveneditor_punkt_hinzufuegen_und_trance_gate_preset_laden() {
    let start = lfo_werks_preset("Trance Gate · 1/16 Klassik").unwrap();
    assert_eq!(start.rate_sync, LfoRate::Takt1);
    assert!(LFO_WERKS_PRESETS.iter().filter(|p| p.gruppe == "Trance Gates").count() >= 7);

    let mut h = Harness::builder()
        .with_size(vec2(720.0, 260.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(
            |ui, e: &mut LfoEinstellung| {
                let u = Umfeld { plugin_id: "lfo-kurz", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                lfo::kurz(ui, Rect::from_min_size(pos2(12.0, 12.0), vec2(lfo::KURZ_BREITE, 224.0)), e, &u);
            },
            LfoEinstellung::default(),
        );
    h.run_steps(3);
    let anzahl_vorher = h.state().punkte.len();
    let feld = h.get_by_label("LFO-Tool Kurveneditor").rect();
    // Doppelklick in die freie Mitte des Kurveneditors legt neuen Punkt an
    let pos = pos2(feld.left() + feld.width() * 0.35, feld.top() + feld.height() * 0.35);
    h.event(Event::PointerMoved(pos));
    h.step();
    for _ in 0..2 {
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.step();
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.step();
    }
    h.run_steps(2);
    assert_eq!(h.state().punkte.len(), anzahl_vorher + 1, "Doppelklick muss einen neuen Kurvenpunkt anlegen");

    // Inline-Preset-Menü öffnen und Trance Gate wählen
    let combo = h.get_by_label("LFO-Preset: Eigene Kurve").rect().center();
    klick(&mut h, combo);
    let eintrag = h.get_by_label("1/16 Klassik").rect().center();
    klick(&mut h, eintrag);
    assert_eq!(h.state().preset_name, "Trance Gate · 1/16 Klassik");
    assert_eq!(h.state().rate_sync, LfoRate::Takt1);
}
