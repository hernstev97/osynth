//! Oberflächentests für **OSYNTH Analyse** (`OSY-111`):
//!
//! Prüft Plugin-Menü, Detail-Popout (`960×580`, Mindestgröße `680×420`), alle 5 modularen Layouts
//! (`1×1`, `2×1`, `1×2`, `1+2`, `2×2`), 1-Klick-Vollbild pro Modul & Rückkehr, Abhör-Taster
//! (`Stereo`/`Mono`/`Mid`/`Side`), alle 16 kategorisierten Werks-Presets inkl. überlappungsfreier
//! 2-Spalten-Browser-Geometrie (Popout Mindestgröße + Inline ganz rechts unten), alle 3
//! Inline-Rack-Breiten (`Schmal` / `Breit` / `Extra-Breit`) inkl. Header-Umschalter (`S | B | XL`),
//! Dual-Theme (`Nacht-Alu` + `Alu-Hell`), strengen 0-Hz-Idle, Speichern/Laden & Undo/Redo.
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::eigen::{self, Umfeld, analyse};
use osynth::theme::{self, OberflaechenThema};
use osynth::verlauf::Verlauf;
use osynth_modell::analyse::{
    ANALYSE_KENNUNG, ANALYSE_NAME, ANALYSE_WERKS_GRUPPEN, ANALYSE_WERKS_PRESETS, AnalyseAbhoeren,
    AnalyseEinstellung, AnalyseLayout, AnalyseModul, AnalyseRackBreite, GoniometerModus,
    analyse_werks_preset,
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
fn analyse_im_plugin_menue_mit_detailfenster_und_3_rack_breiten() {
    let infos = eigen::plugin_infos();
    assert!(infos.iter().any(|p| p.plugin_id == ANALYSE_KENNUNG && p.name == ANALYSE_NAME && !p.instrument));
    assert!(eigen::hat_detailfenster(EigenArt::Analyse));

    let mut p = Projekt::neu("Breiten", 120.0);
    let sp = p.spur_hinzufuegen("Master-Test", SpurArt::Audio);
    let pl = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Analyse);
    assert_eq!(eigen::kurz_breite(pl), Some(600.0));
    if let Some(EigenGeraet::Analyse(a)) = &mut pl.eigen {
        a.rack_breite = AnalyseRackBreite::Schmal;
    }
    assert_eq!(eigen::kurz_breite(pl), Some(360.0));
    if let Some(EigenGeraet::Analyse(a)) = &mut pl.eigen {
        a.rack_breite = AnalyseRackBreite::ExtraBreit;
    }
    assert_eq!(eigen::kurz_breite(pl), Some(880.0));
}

#[test]
fn analyse_dual_theme_null_hz_idle_layouts_vollbild_abhoeren_und_16_presets() {
    assert_eq!(ANALYSE_WERKS_PRESETS.len(), 16);
    assert_eq!(ANALYSE_WERKS_GRUPPEN.len(), 5);

    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        let mut h = Harness::builder()
            .with_size(analyse::GRUNDGROESSE)
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, e: &mut AnalyseEinstellung| {
                    let u = Umfeld { plugin_id: "ana-test", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    analyse::fenster(ui, e, &u);
                },
                AnalyseEinstellung::default(),
            );
        h.run_steps(4);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "{thema:?}: Analyse-Popout muss im Leerlauf 0 Hz halten");

        // Alle 5 Layouts durchklicken
        for lay in AnalyseLayout::ALLE {
            let p = h.get_by_label(&format!("Layout: {}", lay.name())).rect().center();
            klick(&mut h, p);
            assert_eq!(h.state().layout, lay, "{thema:?}: Layout {lay:?} nicht gesetzt");
        }

        // In 2×2: 1-Klick-Vollbild auf Slot 2 und wieder zurück
        let vb = h.get_by_label("Vollbild: Slot 2").rect().center();
        klick(&mut h, vb);
        assert_eq!(h.state().vollbild_slot, Some(1));
        let vb_zu = h.get_by_label("Vollbild beenden: Slot 2").rect().center();
        klick(&mut h, vb_zu);
        assert_eq!(h.state().vollbild_slot, None);

        // Abhör-Taster: Mono → Mid → Side → Klick auf aktives Side kehrt zu Stereo zurück
        for (lbl, soll) in [
            ("Abhören: Mono", AnalyseAbhoeren::Mono),
            ("Abhören: Mid", AnalyseAbhoeren::Mid),
            ("Abhören: Side", AnalyseAbhoeren::Side),
        ] {
            let p = h.get_by_label(lbl).rect().center();
            klick(&mut h, p);
            assert_eq!(h.state().abhoeren, soll);
        }
        let side_nochmal = h.get_by_label("Abhören: Side").rect().center();
        klick(&mut h, side_nochmal);
        assert_eq!(h.state().abhoeren, AnalyseAbhoeren::Stereo, "Erneuter Klick auf aktiven Warn-Taster muss auf Stereo zurückkehren");

        // 2-Spalten-Preset-Browser öffnen -> Kategorie „Mono & Phase“ -> „Stereo-Raute + Polar“ laden
        let combo = h.get_by_label("Analyse Preset: Eigenes Layout").rect().center();
        klick(&mut h, combo);
        let kat = h.get_by_label("Mono & Phase (3)").rect().center();
        h.event(Event::PointerMoved(kat));
        h.run_steps(3);
        let eintrag = h.get_by_label("Stereo-Raute + Polar").rect().center();
        klick(&mut h, eintrag);
        assert_eq!(h.state().layout, AnalyseLayout::ZweiNebeneinander);
        assert_eq!(h.state().slots[0], AnalyseModul::Goniometer);
        assert_eq!(h.state().slots[1], AnalyseModul::Goniometer);
        assert_eq!(h.state().slot_goniometer[0], GoniometerModus::Raute);
        assert_eq!(h.state().slot_goniometer[1], GoniometerModus::Halbkreis);

        h.run_steps(4);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "{thema:?}: Analyse nach Preset-Wechsel muss 0 Hz halten");
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}

#[test]
fn analyse_inline_drei_breiten_und_rack_header_umschalter() {
    // 1. Alle 3 Breitenstufen × 5 Layouts in beiden Themes halten 0-Hz-Idle
    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        for breite in AnalyseRackBreite::ALLE {
            let w = breite.breite_pt();
            let mut h = Harness::builder()
                .with_size(vec2(w + 20.0, 240.0))
                .with_step_dt(1.0 / 60.0)
                .with_context_setup(move |ctx| {
                    theme::einrichten(ctx);
                    theme::thema_setzen(ctx, thema);
                })
                .build_ui_state(
                    |ui, e: &mut AnalyseEinstellung| {
                        let u = Umfeld { plugin_id: "ana-kurz", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                        analyse::kurz(ui, Rect::from_min_size(pos2(10.0, 10.0), vec2(e.rack_breite.breite_pt(), 210.0)), e, &u);
                    },
                    AnalyseEinstellung { rack_breite: breite, layout: AnalyseLayout::Vierer, ..Default::default() },
                );
            h.run_steps(4);
            h.step();
            assert!(!h.ctx.has_requested_repaint(), "{thema:?} / {breite:?}: Inline-Analyse muss 0 Hz Idle halten");
        }
    }

    // 2. Echter 3-stufiger Rack-Header-Umschalter (`S | B | XL`) in der App
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
    let mut app = App::aufbauen(&egui::Context::default(), None, Start::Demo(Some("geraete".into())));
    let analyse_id: String;
    {
        let p = &mut app.sitzung_mut().projekt;
        for sp in &mut p.spuren {
            sp.kanal.geraete.retain(|g| g.eigen.is_some());
        }
        let idx = p.spuren.iter().position(|s| s.name == "Bass").unwrap_or(0);
        let sp = &mut p.spuren[idx];
        sp.kanal.geraete.clear();
        let pl = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Analyse);
        analyse_id = pl.id.clone();
    }
    let mut h = Harness::builder()
        .with_size(vec2(1440.0, 820.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| {
            theme::einrichten(ctx);
            theme::thema_setzen(ctx, OberflaechenThema::NachtAlu);
        })
        .build_ui_state(|ui, a: &mut App| a.zeichnen(ui, None), app);
    h.run_steps(4);

    let xl = h.get_by_label("Rack-Breite: Extra-Breit").rect().center();
    klick(&mut h, xl);
    let breite_nach_xl = {
        let p = &h.state().sitzung().projekt;
        let idx = p.spuren.iter().position(|s| s.name == "Bass").unwrap_or(0);
        match &p.spuren[idx].kanal.geraete[0].eigen {
            Some(EigenGeraet::Analyse(a)) => a.rack_breite,
            _ => panic!("Analyse fehlt"),
        }
    };
    assert_eq!(breite_nach_xl, AnalyseRackBreite::ExtraBreit);
    assert!(!eigen::ist_offen(&h.ctx, &analyse_id), "Klick auf Rack-Breite darf kein Popout öffnen");

    let schmal = h.get_by_label("Rack-Breite: Schmal").rect().center();
    klick(&mut h, schmal);
    let breite_nach_s = {
        let p = &h.state().sitzung().projekt;
        let idx = p.spuren.iter().position(|s| s.name == "Bass").unwrap_or(0);
        match &p.spuren[idx].kanal.geraete[0].eigen {
            Some(EigenGeraet::Analyse(a)) => a.rack_breite,
            _ => panic!("Analyse fehlt"),
        }
    };
    assert_eq!(breite_nach_s, AnalyseRackBreite::Schmal);
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}

fn pruefe_zwei_spalten_geometrie<T>(
    h: &Harness<T>,
    vp: Rect,
    kat_labels: &[&str],
    preset_labels: &[&str],
    kontext: &str,
) {
    let kat_rects: Vec<(&str, Rect)> = kat_labels.iter().map(|&l| (l, h.get_by_label(l).rect())).collect();
    let pre_rects: Vec<(&str, Rect)> = preset_labels.iter().map(|&l| (l, h.get_by_label(l).rect())).collect();
    for &(l, r) in kat_rects.iter().chain(pre_rects.iter()) {
        assert!(r.width() > 20.0 && r.height() > 10.0, "{kontext}: Eintrag '{l}' ungültig {r:?}");
        assert!(
            r.left() >= vp.left() - 0.5 && r.right() <= vp.right() + 0.5 && r.top() >= vp.top() - 0.5 && r.bottom() <= vp.bottom() + 0.5,
            "{kontext}: Eintrag '{l}' ({r:?}) ragt aus Viewport ({vp:?})"
        );
    }
    for &(kl, kr) in &kat_rects {
        for &(pl, pr) in &pre_rects {
            assert!(!kr.intersects(pr), "{kontext}: Kategorie '{kl}' ({kr:?}) überlappt Preset '{pl}' ({pr:?})");
            assert!(kr.right() < pr.left(), "{kontext}: Kategorie '{kl}' muss links von Preset '{pl}' liegen");
        }
    }
}

#[test]
fn preset_browser_zwei_spalten_ueberlappen_nie_popout_mindestgroesse_und_inline() {
    let kats = [
        "Vollbild (5)",
        "Master & Mix (4)",
        "Mono & Phase (3)",
        "EDM & Low-End (2)",
        "Spektral (2)",
    ];
    let presets_von = |g: &str| ANALYSE_WERKS_PRESETS.iter().filter(|p| p.gruppe == g).map(|p| p.kurz).collect::<Vec<_>>();

    // 1. Popout bei Mindestgröße (680×420) in Nacht-Alu & Alu-Hell + Esc-Schließen
    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        let groesse = analyse::MINDESTGROESSE;
        let vp = Rect::from_min_size(Pos2::ZERO, groesse);
        let mut h = Harness::builder()
            .with_size(groesse)
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, e: &mut AnalyseEinstellung| {
                    let u = Umfeld { plugin_id: "ana-min", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    analyse::fenster(ui, e, &u);
                },
                analyse_werks_preset("Master · Master Check").unwrap(),
            );
        h.run_steps(3);
        let combo = h.get_by_label("Analyse Preset: Master Check (2×2)").rect().center();
        klick(&mut h, combo);
        let liste = presets_von("Master & Mix");
        pruefe_zwei_spalten_geometrie(&h, vp, &kats, &liste, &format!("Analyse Min 680×420 ({thema:?})"));
        h.event(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
        h.step();
        h.event(Event::Key { key: Key::Escape, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
        h.run_steps(2);
        assert!(h.query_by_label("Master & Mix (4)").is_none(), "Esc muss Analyse-Preset-Browser schließen");
    }

    // 2. Inline ganz rechts unten im 1280×720 Viewport (Alu-Hell)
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
            |ui, e: &mut AnalyseEinstellung| {
                let u = Umfeld { plugin_id: "ana-rechts", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                let b = e.rack_breite.breite_pt();
                analyse::kurz(ui, Rect::from_min_size(pos2(groesse.x - b - 8.0, groesse.y - 236.0), vec2(b, 224.0)), e, &u);
            },
            analyse_werks_preset("Phase · Dan-Worrall Mono-Prüfung").unwrap(),
        );
    h_inline.run_steps(3);
    let combo = h_inline.get_by_label("Analyse Preset: Dan-Worrall Mono-Prüfung").rect().center();
    klick(&mut h_inline, combo);
    let kat = h_inline.get_by_label("EDM & Low-End (2)").rect().center();
    h_inline.event(Event::PointerMoved(kat));
    h_inline.run_steps(2);
    let liste = presets_von("EDM & Low-End");
    pruefe_zwei_spalten_geometrie(&h_inline, vp, &kats, &liste, "Analyse Inline ganz rechts unten (Alu-Hell)");
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}

#[test]
fn speichern_laden_rueckwaertskompatibilitaet_und_undo_redo() {
    let basis = Projekt::neu("Alt-Projekt", 120.0);
    let basis_json = basis.als_json_geprueft().unwrap();
    let basis_geladen: Projekt = serde_json::from_str(&basis_json).unwrap();
    assert_eq!(basis, basis_geladen);

    let mut p = Projekt::neu("Analyse-Test", 128.0);
    let mut verlauf = Verlauf::neu(&p);
    {
        let an = p.master.eigenes_geraet_hinzufuegen(EigenArt::Analyse);
        let mut e = analyse_werks_preset("Phase · Stereo-Raute + Polar").unwrap();
        e.rack_breite = AnalyseRackBreite::ExtraBreit;
        e.abhoeren = AnalyseAbhoeren::Side;
        an.eigen = Some(EigenGeraet::Analyse(Box::new(e)));
    }
    assert!(verlauf.bild_ende(&p, false));
    let stand_mit_analyse = p.clone();

    let json = p.als_json_geprueft().expect("gültiges Projekt-JSON ohne NaN");
    let geladen: Projekt = serde_json::from_str(&json).expect("Projekt mit Analyse wieder laden");
    assert_eq!(p, geladen, "OSYNTH Analyse muss Speichern/Laden verlustfrei überleben");

    if let Some(EigenGeraet::Analyse(a)) = &mut p.master.geraete[0].eigen {
        a.layout = AnalyseLayout::Vierer;
        a.abhoeren = AnalyseAbhoeren::Stereo;
    }
    assert!(verlauf.bild_ende(&p, false));
    let stand_geaendert = p.clone();
    assert_ne!(stand_geaendert, stand_mit_analyse);

    assert!(verlauf.zurueck(&mut p));
    assert_eq!(p, stand_mit_analyse, "Rückgängig muss vorherigen Analyse-Stand herstellen");
    assert!(verlauf.vor(&mut p));
    assert_eq!(p, stand_geaendert, "Wiederholen muss geänderten Analyse-Stand herstellen");
}
