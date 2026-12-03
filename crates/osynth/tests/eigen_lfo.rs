//! Oberflächentests für OSYNTH L-Faux (OSY-112): Inline-Ansicht, Detail-Popout,
//! 36 kategorisierte Werks-Presets, interaktiver Kurveneditor, Rückwärtskompatibilität,
//! Dual-Theme und 0-Hz-Idle.
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::eigen::{self, Umfeld, lfo};
use osynth::theme::{self, OberflaechenThema};
use osynth_modell::lfo::{LFO_KENNUNG, LFO_NAME, LFO_WERKS_GRUPPEN, LFO_WERKS_PRESETS, LfoEinstellung, LfoRate, lfo_werks_preset};
use osynth_modell::{EigenArt, Plugin};

fn klick<T>(h: &mut Harness<T>, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.step();
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

#[test]
fn l_faux_im_plugin_menue_und_hat_detailfenster() {
    let infos = eigen::plugin_infos();
    assert!(infos.iter().any(|p| p.plugin_id == EigenArt::LfoTool.kennung() && p.name == "L-Faux"));
    assert_eq!(LFO_NAME, "L-Faux");
    assert!(eigen::hat_detailfenster(EigenArt::LfoTool));
}

#[test]
fn rueckwaertskompatibilitaet_altes_lfo_tool_projekt_wird_zu_l_faux() {
    let alt_json = r#"{
        "id": "p1",
        "name": "LFO-Tool",
        "hersteller": "OSYNTH",
        "format": "OSYNTH",
        "pfad": "",
        "plugin_id": "osynth.lfo-tool",
        "eigen": { "art": "lfo_tool", "preset_name": "Sidechain · 1/4 Classic Pump" }
    }"#;
    let mut pl: Plugin = serde_json::from_str(alt_json).unwrap();
    eigen::einrichten(&mut pl);
    assert_eq!(pl.name, "L-Faux");
    assert_eq!(pl.plugin_id, LFO_KENNUNG);
    assert_eq!(pl.eigen_art(), Some(EigenArt::LfoTool));

    // Benutzerdefinierter Instanzname bleibt erhalten
    let eigen_name_json = r#"{
        "id": "p2",
        "name": "Mein Trance Gate",
        "hersteller": "OSYNTH",
        "format": "OSYNTH",
        "pfad": "",
        "plugin_id": "osynth.l-faux",
        "eigen": { "art": "l_faux" }
    }"#;
    let mut pl2: Plugin = serde_json::from_str(eigen_name_json).unwrap();
    eigen::einrichten(&mut pl2);
    assert_eq!(pl2.name, "Mein Trance Gate");
    assert_eq!(pl2.plugin_id, LFO_KENNUNG);
    assert_eq!(pl2.eigen_art(), Some(EigenArt::LfoTool));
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
        assert!(!h.ctx.has_requested_repaint(), "{thema:?}: L-Faux-Fenster muss im Leerlauf 0 Hz halten");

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
fn lfo_kurveneditor_punkt_hinzufuegen_und_kategorisiertes_preset_menue() {
    let start = lfo_werks_preset("Trance Gate · 1/16 Klassik").unwrap();
    assert_eq!(start.rate_sync, LfoRate::Takt1);
    assert_eq!(LFO_WERKS_PRESETS.len(), 36);
    assert_eq!(LFO_WERKS_GRUPPEN.len(), 5);
    assert_eq!(LFO_WERKS_PRESETS.iter().filter(|p| p.gruppe == "Trance Gates").count(), 14);

    let mut h = Harness::builder()
        .with_size(vec2(960.0, 560.0))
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
    let feld = h.get_by_label("L-Faux Kurveneditor").rect();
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

    // Inline-Preset-Menü öffnen: alle 5 Kategorien sichtbar, Untermenü „Trance Gates (14)“ öffnen und Preset wählen
    let combo = h.get_by_label("L-Faux Preset: Eigene Kurve").rect().center();
    klick(&mut h, combo);
    let kat = h.get_by_label("Trance Gates (14)").rect().center();
    let _ = h.get_by_label("Sidechain & Ducking (7)");
    let _ = h.get_by_label("Filter-Bewegung (7)");
    let _ = h.get_by_label("Auto-Pan & Stereo (4)");
    let _ = h.get_by_label("Rhythmik & Swells (4)");
    h.event(Event::PointerMoved(kat));
    h.run_steps(3);
    let eintrag = h.get_by_label("1/16 Klassik").rect().center();
    klick(&mut h, eintrag);
    assert_eq!(h.state().preset_name, "Trance Gate · 1/16 Klassik");
    assert_eq!(h.state().rate_sync, LfoRate::Takt1);
}
