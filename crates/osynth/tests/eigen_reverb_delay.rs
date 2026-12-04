//! Oberflächentests für OSYNTH Raumhall (`OSY-124`) und OSYNTH Echo (`OSY-125`):
//! Plugin-Menü, Detail-Popout, Sidechain-Unterstützung, Warm-Creme-Plattenfront & Digitale
//! A-Linie, je 30 kategorisierte Werks-Presets, Charakter-Umschaltung, Dual-Theme, 0-Hz-Idle,
//! Speichern/Laden und Rückgängig/Wiederholen.
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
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
    assert_eq!(REVERB_WERKS_PRESETS.len(), 33);
    assert_eq!(REVERB_WERKS_GRUPPEN.len(), 6);

    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        // 1. Hall-Popout (A-Linie): 0-Hz-Idle + Dragonfly Early/Late-Regler + Preset-Wechsel auf Warm-Creme-Platte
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

        // Dragonfly-Regler in der Digitalen A-Linie sichtbar
        let _ = h.get_by_label("Early Level");
        let _ = h.get_by_label("Early Send");
        let _ = h.get_by_label("Late Level");

        // Preset-Menü öffnen: alle 6 Kategorien sichtbar -> Platte · Studio Vocal Gold laden
        let combo = h.get_by_label("Raumhall Preset: Konzertsaal Klassik").rect().center();
        klick(&mut h, combo);
        let kat_platte = h.get_by_label("Plattenhall & Vocals (6)").rect().center();
        let _ = h.get_by_label("Große Säle (6)");
        let _ = h.get_by_label("Räume & Drums (8)");
        let _ = h.get_by_label("Federhall & Vintage (5)");
        let _ = h.get_by_label("Shimmer & Ambient (4)");
        let _ = h.get_by_label("Kreativ & Freeze (4)");
        h.event(Event::PointerMoved(kat_platte));
        h.run_steps(3);
        let eintrag = h.get_by_label("Studio Vocal Gold").rect().center();
        klick(&mut h, eintrag);
        assert_eq!(h.state().modus, ReverbModus::Plattenhall);
        assert_eq!(h.state().preset_name, "Platte · Studio Vocal Gold");

        // Jetzt läuft die Warm-Creme 1:1-Plattenfront! Auch sie hat alle 3 Dragonfly-Regler & hält 0 Hz Idle.
        h.run_steps(4);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "{thema:?}: Raumhall-Fenster (Warm-Creme Platte) muss 0 Hz halten");
        let _ = h.get_by_label("Early Level");
        let _ = h.get_by_label("Early Send");
        let _ = h.get_by_label("Late Level");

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

fn pruefe_zwei_spalten_geometrie<T>(
    h: &Harness<T>,
    vp: Rect,
    kat_labels: &[&str],
    preset_labels: &[&str],
    kontext: &str,
) {
    assert!(!kat_labels.is_empty() && !preset_labels.is_empty());
    let kat_rects: Vec<(&str, Rect)> = kat_labels.iter().map(|&l| (l, h.get_by_label(l).rect())).collect();
    let pre_rects: Vec<(&str, Rect)> = preset_labels.iter().map(|&l| (l, h.get_by_label(l).rect())).collect();

    for &(l, r) in kat_rects.iter().chain(pre_rects.iter()) {
        assert!(r.width() > 20.0 && r.height() > 10.0, "{kontext}: Eintrag '{l}' hat ungültige Größe {r:?}");
        assert!(
            r.left() >= vp.left() - 0.5
                && r.right() <= vp.right() + 0.5
                && r.top() >= vp.top() - 0.5
                && r.bottom() <= vp.bottom() + 0.5,
            "{kontext}: Eintrag '{l}' ({r:?}) ragt aus dem Viewport ({vp:?})"
        );
    }

    for &(kl, kr) in &kat_rects {
        for &(pl, pr) in &pre_rects {
            assert!(
                !kr.intersects(pr),
                "{kontext}: Kategorie '{kl}' ({kr:?}) überlappt Preset '{pl}' ({pr:?})"
            );
            assert!(
                kr.right() < pr.left(),
                "{kontext}: Kategorie-Spalte '{kl}' (right={}) muss strikt links von Preset-Spalte '{pl}' (left={}) liegen",
                kr.right(),
                pr.left()
            );
        }
    }
}

#[test]
fn preset_browser_zwei_spalten_ueberlappen_nie_popout_und_inline() {
    let rev_kats = [
        "Plattenhall & Vocals (6)",
        "Große Säle (6)",
        "Räume & Drums (8)",
        "Federhall & Vintage (5)",
        "Shimmer & Ambient (4)",
        "Kreativ & Freeze (4)",
    ];
    let del_kats = [
        "Vocal & Lead (5)",
        "Ping-Pong & Tempo (5)",
        "Tape & Dub (5)",
        "Analog/BBD & Lo-Fi (5)",
        "Freq-Shift & Kreativ (5)",
        "Slapback & Raum (5)",
    ];

    let rev_presets = |gruppe: &str| -> Vec<&'static str> {
        REVERB_WERKS_PRESETS.iter().filter(|p| p.gruppe == gruppe).map(|p| p.kurz).collect()
    };
    let del_presets = |gruppe: &str| -> Vec<&'static str> {
        DELAY_WERKS_PRESETS.iter().filter(|p| p.gruppe == gruppe).map(|p| p.kurz).collect()
    };

    // 1. Raumhall Warm-Creme-Platte Popout (Preset-Knopf rechts oben) in beiden Themes + Esc-Schließen
    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        let groesse = vec2(900.0, 520.0);
        let vp = Rect::from_min_size(Pos2::ZERO, groesse);
        let mut h = Harness::builder()
            .with_size(groesse)
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, e: &mut ReverbEinstellung| {
                    let u = Umfeld { plugin_id: "rev-geo", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    reverb::fenster(ui, e, &u);
                },
                reverb_werks_preset("Platte · Studio Vocal Gold").unwrap(),
            );
        h.run_steps(3);
        let combo = h.get_by_label("Raumhall Preset: Studio Vocal Gold").rect().center();
        klick(&mut h, combo);
        let platte_liste = rev_presets("Plattenhall & Vocals");
        pruefe_zwei_spalten_geometrie(
            &h,
            vp,
            &rev_kats,
            &platte_liste,
            &format!("Raumhall Platte Popout ({thema:?}, Startkategorie)"),
        );

        // Hover auf andere Kategorie schaltet rechte Spalte sofort um — weiter ohne Überlappung
        let kat_shimmer = h.get_by_label("Shimmer & Ambient (4)").rect().center();
        h.event(Event::PointerMoved(kat_shimmer));
        h.run_steps(2);
        let shimmer_liste = rev_presets("Shimmer & Ambient");
        pruefe_zwei_spalten_geometrie(
            &h,
            vp,
            &rev_kats,
            &shimmer_liste,
            &format!("Raumhall Platte Popout ({thema:?}, Hover Shimmer)"),
        );

        // Esc schließt das Popup sauber
        h.event(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
        h.step();
        h.event(Event::Key { key: Key::Escape, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
        h.run_steps(2);
        assert!(h.query_by_label("Plattenhall & Vocals (6)").is_none(), "Esc muss Preset-Browser schließen");
    }

    // 2. Echo Popout bei Mindestgröße (740×440) in beiden Themes
    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        let groesse = vec2(740.0, 440.0);
        let vp = Rect::from_min_size(Pos2::ZERO, groesse);
        let mut h = Harness::builder()
            .with_size(groesse)
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, e: &mut DelayEinstellung| {
                    let u = Umfeld { plugin_id: "del-geo", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    delay::fenster(ui, e, &u);
                },
                delay_werks_preset("Tape · Warmes Band-Echo").unwrap(),
            );
        h.run_steps(3);
        let combo = h.get_by_label("Echo Preset: Warmes Band-Echo").rect().center();
        klick(&mut h, combo);
        let kat_fs = h.get_by_label("Freq-Shift & Kreativ (5)").rect().center();
        h.event(Event::PointerMoved(kat_fs));
        h.run_steps(2);
        let fs_liste = del_presets("Freq-Shift & Kreativ");
        pruefe_zwei_spalten_geometrie(
            &h,
            vp,
            &del_kats,
            &fs_liste,
            &format!("Echo Popout 740×440 ({thema:?})"),
        );
        // Klick auf Preset lädt und schließt das Popup
        let ziel = h.get_by_label("Aufwärts-Spirale +35 Hz").rect().center();
        klick(&mut h, ziel);
        assert_eq!(h.state().preset_name, "Freq-Shift · Aufwärts-Spirale +35 Hz");
        assert!(h.query_by_label("Freq-Shift & Kreativ (5)").is_none(), "Klick auf Preset muss Popup schließen");
    }

    // 3. Härtetest Inline-Geräte-Rack ganz rechts unten im Viewport (1280×720) — darf nie klemmen oder überlappen
    let groesse = vec2(1280.0, 720.0);
    let vp = Rect::from_min_size(Pos2::ZERO, groesse);
    let mut h_inline = Harness::builder()
        .with_size(groesse)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| {
            theme::einrichten(ctx);
            theme::thema_setzen(ctx, OberflaechenThema::NachtAlu);
        })
        .build_ui_state(
            |ui, (rv, dl): &mut (ReverbEinstellung, DelayEinstellung)| {
                let ur = Umfeld { plugin_id: "r-rechts", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                let ud = Umfeld { plugin_id: "d-rechts", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                // Ganz rechts unten: kompakter Warm-Creme-Plattenhall + Echo ganz rechts oben
                reverb::kurz(
                    ui,
                    Rect::from_min_size(pos2(groesse.x - reverb::KURZ_BREITE - 8.0, groesse.y - 136.0), vec2(reverb::KURZ_BREITE, 128.0)),
                    rv,
                    &ur,
                );
                delay::kurz(
                    ui,
                    Rect::from_min_size(pos2(groesse.x - delay::KURZ_BREITE - 8.0, 40.0), vec2(delay::KURZ_BREITE, 224.0)),
                    dl,
                    &ud,
                );
            },
            (
                reverb_werks_preset("Platte · Studio Vocal Gold").unwrap(),
                delay_werks_preset("Tape · Warmes Band-Echo").unwrap(),
            ),
        );
    h_inline.run_steps(3);
    // 3a) Kompakter Warm-Creme-Hall ganz rechts unten (Popup klappt nach oben & links aus!)
    let rev_combo = h_inline.get_by_label("Raumhall Preset: Studio Vocal Gold").rect().center();
    klick(&mut h_inline, rev_combo);
    let platte_liste = rev_presets("Plattenhall & Vocals");
    pruefe_zwei_spalten_geometrie(
        &h_inline,
        vp,
        &rev_kats,
        &platte_liste,
        "Raumhall Inline ganz rechts unten",
    );
    // Schließen mit Esc, dann 3b) Echo ganz rechts prüfen
    h_inline.event(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h_inline.step();
    h_inline.event(Event::Key { key: Key::Escape, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
    h_inline.run_steps(2);

    let del_combo = h_inline.get_by_label("Echo Preset: Warmes Band-Echo").rect().center();
    klick(&mut h_inline, del_combo);
    let kat_bbd = h_inline.get_by_label("Analog/BBD & Lo-Fi (5)").rect().center();
    h_inline.event(Event::PointerMoved(kat_bbd));
    h_inline.run_steps(2);
    let bbd_liste = del_presets("Analog/BBD & Lo-Fi");
    pruefe_zwei_spalten_geometrie(
        &h_inline,
        vp,
        &del_kats,
        &bbd_liste,
        "Echo Inline ganz rechts",
    );
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}
