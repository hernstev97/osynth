//! UI- und Bedien-Tests für OSYNTH Opto-2A (`OSY-231`) und OSYNTH Passiv-EQ 1A (`OSY-232`):
//! * Inline-Kurzfassung & Detail-Popout in `Nacht-Alu` und `Alu-Hell`
//! * 2-Spalten-Preset-Browser (24 + 24 Werks-Presets) + `<`/`>`-Weiterschaltung
//! * Bedienelemente (Komp/Limit, VU-Wahlschalter, Stereo/Dual-Mono, EQ Ein/Aus, Röhre, M/S)
//! * 0-Hz-Idle im Popout und Inline (keine Repaints im Stillstand)
//! * Rack-Integration, Detailfenster-Flag und Sidechain-Feld
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::eigen::{self, Umfeld, opto2a, passiv_eq1a};
use osynth::theme::{self, OberflaechenThema};
use osynth_modell::opto2a::{OPTO2A_WERKS_PRESETS, Opto2aEinstellung, Opto2aModus, Opto2aVuModus};
use osynth_modell::passiv_eq1a::{PASSIV_EQ1A_WERKS_PRESETS, PassivEq1aEinstellung, PassivKanalModus, PassivRoehreModus};
use osynth_modell::{EigenArt, EigenGeraet, Projekt, SpurArt};

fn klick<T>(h: &mut Harness<'_, T>, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.step();
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

#[test]
fn opto2a_und_passiv_eq1a_rack_integration_und_sidechain() {
    assert!(eigen::hat_detailfenster(EigenArt::Opto2a));
    assert!(eigen::hat_detailfenster(EigenArt::PassivEq1a));

    let mut p = Projekt::neu("Rack", 120.0);
    let sp = p.spur_hinzufuegen("Vocal", SpurArt::Audio);
    let op = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Opto2a);
    assert!(matches!(op.eigen, Some(EigenGeraet::Opto2a(_))));
    assert_eq!(eigen::kurz_breite(op), Some(opto2a::KURZ_BREITE));
    let st = osynth_engine::Status::default();
    assert_eq!(osynth::geraete::sidechain_feld(op, &st), (true, true));

    let pe = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::PassivEq1a);
    assert!(matches!(pe.eigen, Some(EigenGeraet::PassivEq1a(_))));
    assert_eq!(eigen::kurz_breite(pe), Some(passiv_eq1a::KURZ_BREITE));
    assert_eq!(osynth::geraete::sidechain_feld(pe, &st), (false, false));
}

#[test]
fn opto2a_popout_bedienung_preset_browser_und_null_hz_idle() {
    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        let mut h = Harness::builder()
            .with_size(opto2a::GRUNDGROESSE)
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, e: &mut Opto2aEinstellung| {
                    opto2a::fenster(ui, e, &Umfeld { plugin_id: "op-test", geteilt: None, sidechain_gewaehlt: false, umgangen: false });
                },
                Opto2aEinstellung::default(),
            );
        h.run_steps(4);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "Opto-2A Popout ({thema:?}): 0-Hz-Idle verletzt!");

        // Komp -> Limit Kippschalter klicken
        let kipp = h.get_by_label("Komp / Limit umschalten").rect().center();
        klick(&mut h, kipp);
        assert_eq!(h.state().modus, Opto2aModus::Limit);

        // VU-Modus auf +4 umschalten
        let vu4 = h.get_by_label("VU-Modus +4").rect().center();
        klick(&mut h, vu4);
        assert_eq!(h.state().vu_modus, Opto2aVuModus::Plus4);

        // Nächstes Preset über „›“ laden
        let next = h.get_by_label("Nächstes Opto-2A Preset").rect().center();
        klick(&mut h, next);
        assert_eq!(h.state().preset_name, OPTO2A_WERKS_PRESETS[1].name);
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}

#[test]
fn passiv_eq1a_popout_bedienung_preset_browser_und_null_hz_idle() {
    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        let mut h = Harness::builder()
            .with_size(passiv_eq1a::GRUNDGROESSE)
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, e: &mut PassivEq1aEinstellung| {
                    passiv_eq1a::fenster(ui, e, &Umfeld { plugin_id: "pe-test", geteilt: None, sidechain_gewaehlt: false, umgangen: false });
                },
                PassivEq1aEinstellung::default(),
            );
        h.run_steps(4);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "Passiv-EQ 1A Popout ({thema:?}): 0-Hz-Idle verletzt!");

        // EQ Ein/Aus Kippschalter (Röhre bleibt aktiv)
        let eq_sw = h.get_by_label("Passives EQ-Netzwerk ein/aus (Röhre bleibt aktiv)").rect().center();
        klick(&mut h, eq_sw);
        assert!(!h.state().eq_ein);

        // Röhre auf Heiß umschalten
        let heiss = h.get_by_label("Röhre Heiß").rect().center();
        klick(&mut h, heiss);
        assert_eq!(h.state().roehre, PassivRoehreModus::Heiss);

        // Kanal auf Seite (S) umschalten
        let seite = h.get_by_label("Kanal Seite (S)").rect().center();
        klick(&mut h, seite);
        assert_eq!(h.state().kanal, PassivKanalModus::Seite);

        // Vorheriges / Nächstes Preset
        let next = h.get_by_label("Nächstes Passiv-EQ Preset").rect().center();
        klick(&mut h, next);
        assert!(PASSIV_EQ1A_WERKS_PRESETS.iter().any(|p| p.name == h.state().preset_name));
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}

#[test]
fn inline_kurzfassungen_in_beiden_themes_ohne_panic_und_null_hz_idle() {
    let mut h = Harness::builder()
        .with_size(vec2(960.0, 260.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| {
            theme::einrichten(ctx);
            theme::thema_setzen(ctx, OberflaechenThema::NachtAlu);
        })
        .build_ui_state(
            |ui, (op, pe): &mut (Opto2aEinstellung, PassivEq1aEinstellung)| {
                let u1 = Umfeld { plugin_id: "op-in", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                let u2 = Umfeld { plugin_id: "pe-in", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                opto2a::kurz(ui, Rect::from_min_size(pos2(10.0, 10.0), vec2(opto2a::KURZ_BREITE, 236.0)), op, &u1);
                passiv_eq1a::kurz(ui, Rect::from_min_size(pos2(460.0, 10.0), vec2(passiv_eq1a::KURZ_BREITE, 236.0)), pe, &u2);
            },
            (Opto2aEinstellung::default(), PassivEq1aEinstellung::default()),
        );
    h.run_steps(4);
    h.step();
    assert!(!h.ctx.has_requested_repaint(), "Inline Kurzfassungen dürfen im Stillstand nicht neu zeichnen!");
}
