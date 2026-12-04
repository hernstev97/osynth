//! Oberflächentests für OSYNTH Modulations-FX (`OSY-139`): Chorus, Flanger & Phaser.
//! Prüft Plugin-Menü, Detail-Popout, Inline-Ansicht, Modus-/Charakter-Umschaltung, je 24
//! kategorisierte Werks-Presets, 2-Spalten-Preset-Browser-Geometrie (Popout Standard & Mindestgröße
//! sowie Inline ganz rechts unten), Dual-Theme, 0-Hz-Idle, Speichern/Laden (inkl.
//! Rückwärtskompatibilität) und Rückgängig/Wiederholen.
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::eigen::{self, Umfeld, chorus, flanger, phaser};
use osynth::theme::{self, OberflaechenThema};
use osynth::verlauf::Verlauf;
use osynth_modell::chorus::{
    CHORUS_KENNUNG, CHORUS_NAME, CHORUS_WERKS_GRUPPEN, CHORUS_WERKS_PRESETS, ChorusCharakter,
    ChorusEinstellung, ChorusModus, chorus_werks_preset,
};
use osynth_modell::flanger::{
    FLANGER_KENNUNG, FLANGER_NAME, FLANGER_WERKS_GRUPPEN, FLANGER_WERKS_PRESETS,
    FlangerEinstellung, FlangerModus, flanger_werks_preset,
};
use osynth_modell::phaser::{
    PHASER_KENNUNG, PHASER_NAME, PHASER_WERKS_GRUPPEN, PHASER_WERKS_PRESETS, PhaserCharakter,
    PhaserEinstellung, PhaserModus, phaser_werks_preset,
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
fn modulation_fx_im_plugin_menue_mit_detailfenster() {
    let infos = eigen::plugin_infos();
    assert!(infos.iter().any(|p| p.plugin_id == CHORUS_KENNUNG && p.name == CHORUS_NAME && !p.instrument));
    assert!(infos.iter().any(|p| p.plugin_id == FLANGER_KENNUNG && p.name == FLANGER_NAME && !p.instrument));
    assert!(infos.iter().any(|p| p.plugin_id == PHASER_KENNUNG && p.name == PHASER_NAME && !p.instrument));
    assert!(eigen::hat_detailfenster(EigenArt::Chorus));
    assert!(eigen::hat_detailfenster(EigenArt::Flanger));
    assert!(eigen::hat_detailfenster(EigenArt::Phaser));
}

#[test]
fn chorus_dual_theme_null_hz_idle_modi_charakter_und_24_presets() {
    assert_eq!(CHORUS_WERKS_PRESETS.len(), 24);
    assert_eq!(CHORUS_WERKS_GRUPPEN.len(), 6);

    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        let mut h = Harness::builder()
            .with_size(vec2(860.0, 480.0))
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, e: &mut ChorusEinstellung| {
                    let u = Umfeld { plugin_id: "cho-test", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    chorus::fenster(ui, e, &u);
                },
                ChorusEinstellung::default(),
            );
        h.run_steps(4);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "{thema:?}: Chorus-Popout muss im Leerlauf 0 Hz halten");

        // Modus umschalten -> Ensemble, Charakter -> Tape
        let ens_btn = h.get_by_label("Modus: Ensemble").rect().center();
        klick(&mut h, ens_btn);
        assert_eq!(h.state().modus, ChorusModus::Ensemble);

        let tape_btn = h.get_by_label("Charakter: Tape").rect().center();
        klick(&mut h, tape_btn);
        assert_eq!(h.state().charakter, ChorusCharakter::Tape);

        // 2-Spalten-Preset-Browser öffnen: alle 6 Kategorien sichtbar -> Juno-60 Modus II laden
        let combo = h.get_by_label("Chorus Preset: Eigenes Preset").rect().center();
        klick(&mut h, combo);
        for &(g, n) in &[
            ("Subtil & Studio", 4),
            ("Breite & Stereo", 4),
            ("Vintage & Analog", 4),
            ("Synth & Pads", 4),
            ("Gitarre & Keys", 4),
            ("Kreativ & Extrem", 4),
        ] {
            let _ = h.get_by_label(&format!("{g} ({n})"));
        }
        let kat = h.get_by_label("Vintage & Analog (4)").rect().center();
        h.event(Event::PointerMoved(kat));
        h.run_steps(3);
        let eintrag = h.get_by_label("Juno-60 Modus II").rect().center();
        klick(&mut h, eintrag);
        assert_eq!(h.state().modus, ChorusModus::JunoBbd);
        assert_eq!(h.state().charakter, ChorusCharakter::AnalogBbd);
        assert_eq!(h.state().preset_name, "Vintage · Juno-60 Modus II");

        h.run_steps(4);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "{thema:?}: Chorus nach Preset-Wechsel muss 0 Hz halten");
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}

#[test]
fn flanger_dual_theme_null_hz_idle_through_zero_und_24_presets() {
    assert_eq!(FLANGER_WERKS_PRESETS.len(), 24);
    assert_eq!(FLANGER_WERKS_GRUPPEN.len(), 6);

    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        let mut h = Harness::builder()
            .with_size(vec2(860.0, 480.0))
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, e: &mut FlangerEinstellung| {
                    let u = Umfeld { plugin_id: "fla-test", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    flanger::fenster(ui, e, &u);
                },
                FlangerEinstellung::default(),
            );
        h.run_steps(4);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "{thema:?}: Flanger-Popout muss im Leerlauf 0 Hz halten");

        // Through-Zero direkt schalten
        let tzf_btn = h.get_by_label("Modus: Through-Zero").rect().center();
        klick(&mut h, tzf_btn);
        assert_eq!(h.state().modus, FlangerModus::ThroughZero);
        assert_eq!(h.state().latenz(48_000.0), 240);

        // 2-Spalten-Preset-Browser öffnen -> Jet · BBD Druckwelle laden
        let combo = h.get_by_label("Flanger Preset: Eigenes Preset").rect().center();
        klick(&mut h, combo);
        let kat = h.get_by_label("Jet & Resonanz (4)").rect().center();
        h.event(Event::PointerMoved(kat));
        h.run_steps(3);
        let eintrag = h.get_by_label("BBD Druckwelle").rect().center();
        klick(&mut h, eintrag);
        assert_eq!(h.state().modus, FlangerModus::JetBbd);
        assert_eq!(h.state().latenz(48_000.0), 0);
        assert_eq!(h.state().preset_name, "Jet · BBD Druckwelle");

        h.run_steps(4);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "{thema:?}: Flanger nach Preset-Wechsel muss 0 Hz halten");
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}

#[test]
fn phaser_dual_theme_null_hz_idle_stufen_barberpole_und_24_presets() {
    assert_eq!(PHASER_WERKS_PRESETS.len(), 24);
    assert_eq!(PHASER_WERKS_GRUPPEN.len(), 6);

    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        let mut h = Harness::builder()
            .with_size(vec2(860.0, 480.0))
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, e: &mut PhaserEinstellung| {
                    let u = Umfeld { plugin_id: "pha-test", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    phaser::fenster(ui, e, &u);
                },
                PhaserEinstellung::default(),
            );
        h.run_steps(4);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "{thema:?}: Phaser-Popout muss im Leerlauf 0 Hz halten");

        // Stufen & Barberpole umschalten + Charakter Opto-Warm
        let st12 = h.get_by_label("Stufen: 12 Stufen").rect().center();
        klick(&mut h, st12);
        assert_eq!(h.state().modus, PhaserModus::Stufen12);

        let bp = h.get_by_label("Stufen: Barberpole ↑").rect().center();
        klick(&mut h, bp);
        assert_eq!(h.state().modus, PhaserModus::BarberpoleAuf);

        let opto = h.get_by_label("Charakter: Opto-Warm").rect().center();
        klick(&mut h, opto);
        assert_eq!(h.state().charakter, PhaserCharakter::OptoWarm);

        // Preset-Browser öffnen -> Barberpole · Endlos Sog ↓ laden
        let combo = h.get_by_label("Phaser Preset: Eigenes Preset").rect().center();
        klick(&mut h, combo);
        let kat = h.get_by_label("Barberpole & Endlos (4)").rect().center();
        h.event(Event::PointerMoved(kat));
        h.run_steps(3);
        let eintrag = h.get_by_label("Endlos Sog ↓").rect().center();
        klick(&mut h, eintrag);
        assert_eq!(h.state().modus, PhaserModus::BarberpoleAb);
        assert_eq!(h.state().charakter, PhaserCharakter::AnalogFet);
        assert_eq!(h.state().preset_name, "Barberpole · Endlos Sog ↓");

        h.run_steps(4);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "{thema:?}: Phaser nach Preset-Wechsel muss 0 Hz halten");
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}

#[test]
fn speichern_laden_rueckwaertskompatibilitaet_und_undo_redo() {
    // 1. Rückwärtskompatibilität: Projekt-JSON ohne Chorus/Flanger/Phaser lädt fehlerfrei
    let basis = Projekt::neu("Alt-Projekt", 120.0);
    let basis_json = basis.als_json_geprueft().unwrap();
    let basis_geladen: Projekt = serde_json::from_str(&basis_json).unwrap();
    assert_eq!(basis, basis_geladen);

    // 2. Projekt mit allen 3 Modulations-FX & Undo/Redo über Verlauf
    let mut p = Projekt::neu("Mod-FX-Test", 124.0);
    let mut verlauf = Verlauf::neu(&p);

    {
        let sp = p.spur_hinzufuegen("Synth", SpurArt::Audio);
        let c = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Chorus);
        c.eigen = Some(EigenGeraet::Chorus(Box::new(chorus_werks_preset("Synth · Solina Streicher").unwrap())));
        let f = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Flanger);
        f.eigen = Some(EigenGeraet::Flanger(Box::new(flanger_werks_preset("TZF · Abbey Road Nullpunkt").unwrap())));
        let ph = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Phaser);
        ph.eigen = Some(EigenGeraet::Phaser(Box::new(phaser_werks_preset("Barberpole · Endlos Aufstieg ↑").unwrap())));
    }
    assert!(verlauf.bild_ende(&p, false));
    let stand_mit_fx = p.clone();

    // JSON-Rundlauf (Speichern & Laden)
    let json = p.als_json_geprueft().expect("gültiges Projekt-JSON ohne NaN");
    let geladen: Projekt = serde_json::from_str(&json).expect("Projekt mit Modulations-FX wieder laden");
    assert_eq!(p, geladen, "Chorus, Flanger & Phaser müssen Speichern/Laden verlustfrei überleben");

    // Parameter ändern -> neuer Undo-Schritt -> Undo -> Redo
    if let Some(EigenGeraet::Flanger(fl)) = &mut p.spuren[0].kanal.geraete[1].eigen {
        fl.feedback = -0.82;
        fl.modus = FlangerModus::JetBbd;
    }
    assert!(verlauf.bild_ende(&p, false));
    let stand_geaendert = p.clone();
    assert_ne!(stand_geaendert, stand_mit_fx);

    assert!(verlauf.zurueck(&mut p));
    assert_eq!(p, stand_mit_fx, "Rückgängig muss ursprünglichen Flanger-Stand herstellen");
    assert!(verlauf.vor(&mut p));
    assert_eq!(p, stand_geaendert, "Wiederholen muss geänderten Flanger-Stand herstellen");

    // 3. Inline-Kurzfassungen aller 3 Geräte halten 0 Hz Idle
    let mut h = Harness::builder()
        .with_size(vec2(1820.0, 280.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(
            |ui, (ch, fl, ph): &mut (ChorusEinstellung, FlangerEinstellung, PhaserEinstellung)| {
                let uc = Umfeld { plugin_id: "c-k", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                let uf = Umfeld { plugin_id: "f-k", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                let up = Umfeld { plugin_id: "p-k", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                chorus::kurz(ui, Rect::from_min_size(pos2(10.0, 10.0), vec2(chorus::KURZ_BREITE, 236.0)), ch, &uc);
                flanger::kurz(ui, Rect::from_min_size(pos2(600.0, 10.0), vec2(flanger::KURZ_BREITE, 236.0)), fl, &uf);
                phaser::kurz(ui, Rect::from_min_size(pos2(1190.0, 10.0), vec2(phaser::KURZ_BREITE, 236.0)), ph, &up);
            },
            (
                chorus_werks_preset("Vintage · Juno-60 Modus II").unwrap(),
                flanger_werks_preset("TZF · Abbey Road Nullpunkt").unwrap(),
                phaser_werks_preset("Barberpole · Endlos Aufstieg ↑").unwrap(),
            ),
        );
    h.run_steps(4);
    h.step();
    assert!(!h.ctx.has_requested_repaint(), "Inline Chorus+Flanger+Phaser müssen im Leerlauf 0 Hz halten");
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
fn preset_browser_zwei_spalten_ueberlappen_nie_popout_mindestgroesse_und_inline() {
    let cho_kats = [
        "Subtil & Studio (4)",
        "Breite & Stereo (4)",
        "Vintage & Analog (4)",
        "Synth & Pads (4)",
        "Gitarre & Keys (4)",
        "Kreativ & Extrem (4)",
    ];
    let fla_kats = [
        "Subtil & Studio (4)",
        "Through-Zero & Tape (4)",
        "Jet & Resonanz (4)",
        "Stereo & Breite (4)",
        "Gitarre & Keys (4)",
        "Kreativ & Extrem (4)",
    ];
    let pha_kats = [
        "Subtil & Studio (4)",
        "Vintage & Analog (4)",
        "Barberpole & Endlos (4)",
        "Synth & Pads (4)",
        "Gitarre & Keys (4)",
        "Kreativ & Extrem (4)",
    ];

    let cho_presets = |g: &str| CHORUS_WERKS_PRESETS.iter().filter(|p| p.gruppe == g).map(|p| p.kurz).collect::<Vec<_>>();
    let fla_presets = |g: &str| FLANGER_WERKS_PRESETS.iter().filter(|p| p.gruppe == g).map(|p| p.kurz).collect::<Vec<_>>();
    let pha_presets = |g: &str| PHASER_WERKS_PRESETS.iter().filter(|p| p.gruppe == g).map(|p| p.kurz).collect::<Vec<_>>();

    // 1. Chorus Popout bei Mindestgröße (720×420) in beiden Themes + Esc-Schließen
    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        let groesse = chorus::MINDESTGROESSE;
        let vp = Rect::from_min_size(Pos2::ZERO, groesse);
        let mut h = Harness::builder()
            .with_size(groesse)
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, e: &mut ChorusEinstellung| {
                    let u = Umfeld { plugin_id: "cho-min", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    chorus::fenster(ui, e, &u);
                },
                chorus_werks_preset("Vintage · Juno-60 Modus II").unwrap(),
            );
        h.run_steps(3);
        let combo = h.get_by_label("Chorus Preset: Juno-60 Modus II").rect().center();
        klick(&mut h, combo);
        let liste = cho_presets("Vintage & Analog");
        pruefe_zwei_spalten_geometrie(&h, vp, &cho_kats, &liste, &format!("Chorus Min 720×420 ({thema:?})"));
        h.event(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
        h.step();
        h.event(Event::Key { key: Key::Escape, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
        h.run_steps(2);
        assert!(h.query_by_label("Vintage & Analog (4)").is_none(), "Esc muss Chorus-Preset-Browser schließen");
    }

    // 2. Flanger Popout bei Mindestgröße (720×420) + Hover-Kategoriewechsel + Klick-Laden
    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        let groesse = flanger::MINDESTGROESSE;
        let vp = Rect::from_min_size(Pos2::ZERO, groesse);
        let mut h = Harness::builder()
            .with_size(groesse)
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, e: &mut FlangerEinstellung| {
                    let u = Umfeld { plugin_id: "fla-min", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    flanger::fenster(ui, e, &u);
                },
                flanger_werks_preset("TZF · Abbey Road Nullpunkt").unwrap(),
            );
        h.run_steps(3);
        let combo = h.get_by_label("Flanger Preset: Abbey Road Nullpunkt").rect().center();
        klick(&mut h, combo);
        let kat = h.get_by_label("Jet & Resonanz (4)").rect().center();
        h.event(Event::PointerMoved(kat));
        h.run_steps(2);
        let liste = fla_presets("Jet & Resonanz");
        pruefe_zwei_spalten_geometrie(&h, vp, &fla_kats, &liste, &format!("Flanger Min 720×420 ({thema:?})"));
        let ziel = h.get_by_label("Klassik Düsenjet").rect().center();
        klick(&mut h, ziel);
        assert_eq!(h.state().preset_name, "Jet · Klassik Düsenjet");
        assert!(h.query_by_label("Jet & Resonanz (4)").is_none(), "Klick auf Flanger-Preset muss Popup schließen");
    }

    // 3. Phaser Inline ganz rechts unten im 1280×720 Viewport (Popup klappt nach oben & links aus)
    let groesse = vec2(1280.0, 720.0);
    let vp = Rect::from_min_size(Pos2::ZERO, groesse);
    let mut h_inline = Harness::builder()
        .with_size(groesse)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| {
            theme::einrichten(ctx);
            theme::thema_setzen(ctx, OberflaechenThema::AluHell);
        })
        .build_ui_state(
            |ui, ph: &mut PhaserEinstellung| {
                let up = Umfeld { plugin_id: "p-rechts", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                phaser::kurz(
                    ui,
                    Rect::from_min_size(pos2(groesse.x - phaser::KURZ_BREITE - 8.0, groesse.y - 244.0), vec2(phaser::KURZ_BREITE, 236.0)),
                    ph,
                    &up,
                );
            },
            phaser_werks_preset("Vintage · Phase 90 Klassik").unwrap(),
        );
    h_inline.run_steps(3);
    let ph_combo = h_inline.get_by_label("Phaser Preset: Phase 90 Klassik").rect().center();
    klick(&mut h_inline, ph_combo);
    let kat_bp = h_inline.get_by_label("Barberpole & Endlos (4)").rect().center();
    h_inline.event(Event::PointerMoved(kat_bp));
    h_inline.run_steps(2);
    let bp_liste = pha_presets("Barberpole & Endlos");
    pruefe_zwei_spalten_geometrie(&h_inline, vp, &pha_kats, &bp_liste, "Phaser Inline ganz rechts unten (Alu-Hell)");

    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}
