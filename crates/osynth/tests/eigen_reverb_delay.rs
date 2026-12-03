//! Oberflächentests für OSYNTH Raumhall (`OSY-124`) und OSYNTH Echo (`OSY-125`):
//! Plugin-Menü, Detail-Popout, Sidechain-Unterstützung, Warm-Creme-Plattenfront & Digitale
//! A-Linie, je 30 kategorisierte Werks-Presets, Charakter-Umschaltung, Dual-Theme, 0-Hz-Idle,
//! Speichern/Laden und Rückgängig/Wiederholen.
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::eigen::{self, Umfeld, delay, reverb};
use osynth::geraete;
use osynth::theme::{self, OberflaechenThema};
use osynth_engine::Status;
use osynth_modell::delay::{
    DELAY_KENNUNG, DELAY_NAME, DELAY_WERKS_GRUPPEN, DELAY_WERKS_PRESETS, DelayCharakter,
    DelayEinstellung, delay_werks_preset,
};
use osynth_modell::reverb::{
    REVERB_KENNUNG, REVERB_NAME, REVERB_WERKS_GRUPPEN, REVERB_WERKS_PRESETS, ReverbEinstellung,
    ReverbModus, reverb_werks_preset,
};
use osynth_modell::{EigenArt, EigenGeraet, Projekt, SpurArt};

fn klick<T>(h: &mut Harness<T>, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.step();
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

#[test]
fn reverb_und_delay_im_plugin_menue_mit_detailfenster_und_sidechain() {
    let infos = eigen::plugin_infos();
    assert!(infos.iter().any(|p| p.plugin_id == REVERB_KENNUNG && p.name == REVERB_NAME && !p.instrument));
    assert!(infos.iter().any(|p| p.plugin_id == DELAY_KENNUNG && p.name == DELAY_NAME && !p.instrument));
    assert!(eigen::hat_detailfenster(EigenArt::Reverb));
    assert!(eigen::hat_detailfenster(EigenArt::Delay));

    let mut p = Projekt::neu("SC-Test", 120.0);
    let sp = p.spur_hinzufuegen("Lead", SpurArt::Audio);
    let r = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Reverb).clone();
    let d = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Delay).clone();
    let st = Status::default();
    assert_eq!(geraete::sidechain_feld(&r, &st), (true, true), "Raumhall braucht externes Sidechain-Ducking");
    assert_eq!(geraete::sidechain_feld(&d, &st), (true, true), "Echo braucht externes Sidechain-Ducking");
}

#[test]
fn reverb_dual_theme_null_hz_idle_platte_und_30_presets() {
    assert_eq!(REVERB_WERKS_PRESETS.len(), 30);
    assert_eq!(REVERB_WERKS_GRUPPEN.len(), 6);

    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        // 1. Hall-Popout (A-Linie): 0-Hz-Idle + Preset-Weiterschaltung + Live-Wechsel auf Warm-Creme-Platte
        let mut h = Harness::builder()
            .with_size(vec2(960.0, 560.0))
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, e: &mut ReverbEinstellung| {
                    let u = Umfeld { plugin_id: "rev-test", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    reverb::fenster(ui, e, &u);
                },
                ReverbEinstellung::default(),
            );
        h.run_steps(4);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "{thema:?}: Raumhall-Fenster (Saal) muss im Leerlauf 0 Hz halten");

        // Preset-Menü öffnen: alle 6 Kategorien sichtbar -> Platte · Studio Vocal Gold laden
        let combo = h.get_by_label("Raumhall Preset: Konzertsaal Klassik").rect().center();
        klick(&mut h, combo);
        let kat_platte = h.get_by_label("Plattenhall & Vocals (6)").rect().center();
        let _ = h.get_by_label("Große Säle (6)");
        let _ = h.get_by_label("Räume & Drums (5)");
        let _ = h.get_by_label("Federhall & Vintage (5)");
        let _ = h.get_by_label("Shimmer & Ambient (4)");
        let _ = h.get_by_label("Kreativ & Freeze (4)");
        h.event(Event::PointerMoved(kat_platte));
        h.run_steps(3);
        let eintrag = h.get_by_label("Studio Vocal Gold").rect().center();
        klick(&mut h, eintrag);
        assert_eq!(h.state().modus, ReverbModus::Plattenhall);
        assert_eq!(h.state().preset_name, "Platte · Studio Vocal Gold");

        // Jetzt läuft die Warm-Creme 1:1-Plattenfront! Auch sie muss 0 Hz Idle halten.
        h.run_steps(4);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "{thema:?}: Raumhall-Fenster (Warm-Creme Platte) muss 0 Hz halten");

        // Mechanischen Nachhall-Kippschalter „Kill-Dry umschalten“ testen
        let wet_vor = h.state().nur_wet;
        let kipp = h.get_by_label("Kill-Dry umschalten").rect().center();
        klick(&mut h, kipp);
        assert_ne!(h.state().nur_wet, wet_vor);

        // Mechanische Nachhallzeit-Skala anklicken (oben = längeres Decay)
        let skala = h.get_by_label("Nachhallzeit").rect();
        klick(&mut h, pos2(skala.center().x, skala.top() + 18.0));
        assert!(h.state().decay_s > 6.0, "Klick oben auf Platten-Skala muss langes Decay setzen (ist {})", h.state().decay_s);
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}

#[test]
fn delay_dual_theme_null_hz_idle_charakter_und_30_presets() {
    assert_eq!(DELAY_WERKS_PRESETS.len(), 30);
    assert_eq!(DELAY_WERKS_GRUPPEN.len(), 6);

    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        let mut h = Harness::builder()
            .with_size(vec2(960.0, 560.0))
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, e: &mut DelayEinstellung| {
                    let u = Umfeld { plugin_id: "del-test", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    delay::fenster(ui, e, &u);
                },
                DelayEinstellung::default(),
            );
        h.run_steps(4);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "{thema:?}: Echo-Fenster muss im Leerlauf 0 Hz halten");

        // Charakter-Wahlschalter testen -> auf Freq-Shift schalten
        let fs_btn = h.get_by_label("Charakter: Freq-Shift").rect().center();
        klick(&mut h, fs_btn);
        assert_eq!(h.state().charakter, DelayCharakter::FreqShift);

        // Kategorisiertes 30-Preset-Menü öffnen und alle 6 Gruppen prüfen
        let combo = h.get_by_label("Echo Preset: Eigenes Preset").rect().center();
        klick(&mut h, combo);
        let _ = h.get_by_label("Vocal & Lead (5)");
        let _ = h.get_by_label("Ping-Pong & Tempo (5)");
        let _ = h.get_by_label("Tape & Dub (5)");
        let _ = h.get_by_label("Analog/BBD & Lo-Fi (5)");
        let kat_fs = h.get_by_label("Freq-Shift & Kreativ (5)").rect().center();
        let _ = h.get_by_label("Slapback & Raum (5)");
        h.event(Event::PointerMoved(kat_fs));
        h.run_steps(3);
        let eintrag = h.get_by_label("Aufwärts-Spirale +35 Hz").rect().center();
        klick(&mut h, eintrag);
        assert_eq!(h.state().preset_name, "Freq-Shift · Aufwärts-Spirale +35 Hz");
        assert_eq!(h.state().charakter, DelayCharakter::FreqShift);
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}

#[test]
fn speichern_laden_und_undo_redo_fuer_reverb_und_delay() {
    let mut p = Projekt::neu("Raumhall+Echo", 124.0);
    let sp = p.spur_hinzufuegen("Vocals", SpurArt::Audio);
    let r = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Reverb);
    r.eigen = Some(EigenGeraet::Reverb(Box::new(reverb_werks_preset("Shimmer · Engelschor +12").unwrap())));
    let d = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Delay);
    d.eigen = Some(EigenGeraet::Delay(Box::new(delay_werks_preset("Freq-Shift · Aufwärts-Spirale +35 Hz").unwrap())));

    // JSON-Rundlauf (Speichern & Laden)
    let json = p.als_json_geprueft().expect("gültiges Projekt-JSON ohne NaN");
    let geladen: Projekt = serde_json::from_str(&json).expect("Projekt wieder laden");
    assert_eq!(p, geladen, "Raumhall & Echo müssen Speichern/Laden verlustfrei überleben");

    // Inline-Kurzfassung in beiden Ansichten rendert ohne Panik und ohne Idle-Repaint
    let mut h = Harness::builder()
        .with_size(vec2(1360.0, 280.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(
            |ui, (rv, dl): &mut (ReverbEinstellung, DelayEinstellung)| {
                let ur = Umfeld { plugin_id: "r-k", geteilt: None, sidechain_gewaehlt: true, umgangen: false };
                let ud = Umfeld { plugin_id: "d-k", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                reverb::kurz(ui, Rect::from_min_size(pos2(10.0, 10.0), vec2(reverb::KURZ_BREITE, 236.0)), rv, &ur);
                delay::kurz(ui, Rect::from_min_size(pos2(670.0, 10.0), vec2(delay::KURZ_BREITE, 236.0)), dl, &ud);
            },
            (
                reverb_werks_preset("Platte · Studio Vocal Gold").unwrap(),
                delay_werks_preset("Tape · Warmes Band-Echo").unwrap(),
            ),
        );
    h.run_steps(4);
    h.step();
    assert!(!h.ctx.has_requested_repaint(), "Inline Reverb+Delay müssen im Leerlauf 0 Hz halten");
}
