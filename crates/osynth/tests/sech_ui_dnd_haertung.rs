//! Sicherheits- und Härtungstests (SECH-7):
//! - Unbegrenzter `EqEinstellung::bereich_db` (Freeze/OOM in `kurve::raster` / `skalen`)
//! - Out-of-range `EqBand::platz` / `MbBand::platz` (u8-Überlauf & `.expect(...)`-Panics)
//! - `clamp(min > max)`-Panics bei feindlichen Geräte-Einstellungen (Sampler, LFO, EQ-Auslöser, Clipper)
//! - Wayland-DnD UTF-8-Char-Boundary-Slice-Panic in `dnd::uri_liste`
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, Rect, Shape, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::dnd;
use osynth::eigen::kurve::{self, Achsen, RasterArt};
use osynth::eigen::{Inhalt, Umfeld, clipper, eq, lfo, multiband, sampler};
use osynth::theme;
use osynth_engine::Status;
use osynth_modell::lfo::{LfoEinstellung, LfoPunkt};
use osynth_modell::{
    AufnahmeStart, ClipEinstellung, DynAusloeser, DynModus, EigenGeraet, EqBand, EqEinstellung, Inhalt as InhaltHash, MbBand, MbEinstellung, Plugin, PluginFormat, SampleVerweis, SamplerEinstellung,
    SamplerModus,
};
use std::path::PathBuf;

fn plugin_fuer(id: &str, eigen: EigenGeraet) -> Plugin {
    Plugin {
        id: id.into(),
        name: "Test".into(),
        hersteller: "OSYNTH".into(),
        format: PluginFormat::Eigen,
        pfad: String::new(),
        plugin_id: id.into(),
        umgangen: false,
        instrument: false,
        zustand: None,
        eigen: Some(eigen),
        sidechain: Vec::new(),
        parameter: Default::default(),
        makros: Vec::new(),
    }
}

#[test]
fn dnd_uri_liste_utf8_prozent_a_umlaut_ohne_panic() {
    assert_eq!(dnd::uri_liste("file:///tmp/%aä.wav"), vec![PathBuf::from("/tmp/%aä.wav")]);
    assert_eq!(dnd::uri_liste("file:///tmp/%+1.wav"), vec![PathBuf::from("/tmp/%+1.wav")]);
    assert_eq!(dnd::uri_liste("file:///tmp/Kick%20%C3%A4.wav"), vec![PathBuf::from("/tmp/Kick ä.wav")]);
    assert_eq!(dnd::uri_liste("file:///tmp/%"), vec![PathBuf::from("/tmp/%")]);
    assert_eq!(dnd::uri_liste("file:///tmp/%a"), vec![PathBuf::from("/tmp/%a")]);
}

#[test]
fn dnd_uri_liste_utf8_prozent_euro_ohne_panic() {
    assert_eq!(dnd::uri_liste("file:///tmp/%€.wav"), vec![PathBuf::from("/tmp/%€.wav")]);
}

#[test]
fn kurve_achsen_bereich_db_begrenzt() {
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 300.0));
    for roh in [1e6, 1e12, f64::INFINITY, f64::NEG_INFINITY, f64::NAN, -10.0, 0.0] {
        let a = Achsen::neu(rect, 20.0, 20_000.0, roh, 12.0, 12.0);
        assert!(a.bereich_db.is_finite() && (0.5..=60.0).contains(&a.bereich_db), "bereich_db für {roh} nicht begrenzt: {}", a.bereich_db);
    }
}

#[test]
fn kurve_raster_begrenzt_schleife_bei_riesigem_bereich() {
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 300.0));
    let ctx = egui::Context::default();
    theme::einrichten(&ctx);
    for roh in [1e5, 1e12, f64::INFINITY, f64::NAN] {
        let mut a_roh = Achsen::neu(rect, 20.0, 20_000.0, 12.0, 12.0, 12.0);
        a_roh.bereich_db = roh;
        let mut shapes_n = 0usize;
        let mut vertices_n = 0usize;
        let mut out = ctx.run_ui(Default::default(), |ui| {
            kurve::raster(ui.painter(), &a_roh, RasterArt::Voll);
        });
        out.textures_delta.clear();
        for clipped in &out.shapes {
            shapes_n += 1;
            if let Shape::Mesh(m) = &clipped.shape {
                vertices_n += m.vertices.len();
            }
        }
        assert!(vertices_n < 2000, "kurve::raster({roh}) erzeugte zu viele Mesh-Vertices: {vertices_n}");
        assert!(shapes_n < 300, "kurve::raster({roh}) erzeugte zu viele Shapes: {shapes_n}");
    }
}

#[test]
fn eq_und_multiband_bereich_db_1e12_kein_freeze_oder_oom() {
    for bereich in [1e12, f64::INFINITY, f64::NAN, -5.0, 0.0] {
        let mut e = EqEinstellung::default();
        e.bereich_db = bereich;
        e.band_anlegen(1000.0);

        let mut h_kurz = Harness::builder()
            .with_size(vec2(520.0, 220.0))
            .with_context_setup(theme::einrichten)
            .build_ui_state(
                |ui, e: &mut EqEinstellung| {
                    let u = Umfeld { plugin_id: "eq-1e12-kurz", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    eq::kurz(ui, ui.max_rect(), e, &u);
                },
                e.clone(),
            );
        h_kurz.run_steps(2);

        let mut h_fenster = Harness::builder()
            .with_size(eq::GRUNDGROESSE)
            .with_context_setup(theme::einrichten)
            .build_ui_state(
                |ui, pl: &mut Plugin| {
                    let status = Status::default();
                    let mut inhalt = Inhalt {
                        pl,
                        kanal_name: "Test",
                        kanal_farbe: egui::Color32::WHITE,
                        sc_wahl: &[],
                        status: &status,
                        geteilt: None,
                        schliessbar: false,
                        instanzen: &[],
                    };
                    eq::fenster(ui, &mut inhalt);
                },
                plugin_fuer("eq-1e12-fenster", EigenGeraet::KanalEq(e)),
            );
        h_fenster.run_steps(2);

        let mut m = MbEinstellung::default();
        m.ansicht.bereich_db = bereich;
        m.band_anlegen(200.0, 2000.0);
        let mut h_mb = Harness::builder()
            .with_size(multiband::GRUNDGROESSE)
            .with_context_setup(theme::einrichten)
            .build_ui_state(
                |ui, pl: &mut Plugin| {
                    let status = Status::default();
                    let mut inhalt = Inhalt {
                        pl,
                        kanal_name: "Test",
                        kanal_farbe: egui::Color32::WHITE,
                        sc_wahl: &[],
                        status: &status,
                        geteilt: None,
                        schliessbar: false,
                        instanzen: &[],
                    };
                    multiband::fenster(ui, &mut inhalt);
                },
                plugin_fuer("mb-1e12-fenster", EigenGeraet::Multiband(m)),
            );
        h_mb.run_steps(2);
    }
}

#[test]
fn eq_ungueltiger_platz_255_kein_ueberlauf_in_kurz_und_fenster() {
    let mut e = EqEinstellung::default();
    e.analyzer.klaviatur = true;
    e.baender.push(EqBand::neu(255, 1000.0));

    let mut h_kurz = Harness::builder()
        .with_size(vec2(520.0, 220.0))
        .with_context_setup(theme::einrichten)
        .build_ui_state(
            |ui, e: &mut EqEinstellung| {
                let u = Umfeld { plugin_id: "eq-255-kurz", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                eq::kurz(ui, ui.max_rect(), e, &u);
            },
            e.clone(),
        );
    h_kurz.run_steps(2);

    let mut h_fenster = Harness::builder()
        .with_size(eq::GRUNDGROESSE)
        .with_context_setup(theme::einrichten)
        .build_ui_state(
            |ui, pl: &mut Plugin| {
                let status = Status::default();
                let mut inhalt = Inhalt {
                    pl,
                    kanal_name: "Test",
                    kanal_farbe: egui::Color32::WHITE,
                    sc_wahl: &[],
                    status: &status,
                    geteilt: None,
                    schliessbar: false,
                    instanzen: &[],
                };
                eq::fenster(ui, &mut inhalt);
            },
            plugin_fuer("eq-255-fenster", EigenGeraet::KanalEq(e)),
        );
    h_fenster.run_steps(2);
}

#[test]
fn eq_ungueltiger_platz_100_und_24_kein_expect_panic_im_bedienfeld() {
    for platz in [24u8, 100u8] {
        let mut e = EqEinstellung::default();
        let mut b = EqBand::neu(platz, 1000.0);
        b.dynamik_db = -6.0;
        b.dyn_modus = DynModus::Spektral;
        b.dyn_ausloeser = DynAusloeser::Frei;
        b.schwelle_auto = false;
        e.baender.push(b);

        let pid = format!("eq-hostile-{platz}");
        let pid_setup = pid.clone();
        let mut h = Harness::builder()
            .with_size(eq::GRUNDGROESSE)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                eq::waehlen(ctx, &pid_setup, Some(platz));
                eq::dynamik_aufklappen(ctx, &pid_setup, platz, true);
            })
            .build_ui_state(
                |ui, pl: &mut Plugin| {
                    let status = Status::default();
                    let mut inhalt = Inhalt {
                        pl,
                        kanal_name: "Test",
                        kanal_farbe: egui::Color32::WHITE,
                        sc_wahl: &[],
                        status: &status,
                        geteilt: None,
                        schliessbar: false,
                        instanzen: &[],
                    };
                    eq::fenster(ui, &mut inhalt);
                },
                plugin_fuer(&pid, EigenGeraet::KanalEq(e)),
            );
        h.run_steps(2);
    }
}

#[test]
fn multiband_ungueltiger_platz_10_kein_expect_panic_im_fenster() {
    let mut m = MbEinstellung::default();
    m.baender.push(MbBand::neu(10, 200.0, 2000.0));

    let mut h = Harness::builder()
        .with_size(multiband::GRUNDGROESSE)
        .with_context_setup(|ctx| {
            theme::einrichten(ctx);
            multiband::band_waehlen(ctx, "mb-hostile-10", 10);
        })
        .build_ui_state(
            |ui, pl: &mut Plugin| {
                let status = Status::default();
                let mut inhalt = Inhalt {
                    pl,
                    kanal_name: "Test",
                    kanal_farbe: egui::Color32::WHITE,
                    sc_wahl: &[],
                    status: &status,
                    geteilt: None,
                    schliessbar: false,
                    instanzen: &[],
                };
                multiband::fenster(ui, &mut inhalt);
            },
            plugin_fuer("mb-hostile-10", EigenGeraet::Multiband(m)),
        );
    h.run_steps(2);
    assert!(multiband::logik::ohne_platz(&MbEinstellung { baender: vec![MbBand::neu(10, 200.0, 2000.0)], ..Default::default() }).is_empty());
}

#[test]
fn multiband_ungueltiger_platz_255_kein_ueberlauf_im_fenster() {
    let mut m = MbEinstellung::default();
    m.baender.push(MbBand::neu(255, 300.0, 3000.0));

    let mut h_kurz = Harness::builder()
        .with_size(vec2(520.0, 220.0))
        .with_context_setup(|ctx| {
            theme::einrichten(ctx);
            multiband::band_waehlen(ctx, "mb-hostile-kurz", 255);
        })
        .build_ui_state(
            |ui, m: &mut MbEinstellung| {
                let u = Umfeld { plugin_id: "mb-hostile-kurz", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                multiband::kurz(ui, ui.max_rect(), m, &u);
            },
            m.clone(),
        );
    h_kurz.run_steps(2);

    let mut h = Harness::builder()
        .with_size(multiband::GRUNDGROESSE)
        .with_context_setup(theme::einrichten)
        .build_ui_state(
            |ui, pl: &mut Plugin| {
                let status = Status::default();
                let mut inhalt = Inhalt {
                    pl,
                    kanal_name: "Test",
                    kanal_farbe: egui::Color32::WHITE,
                    sc_wahl: &[],
                    status: &status,
                    geteilt: None,
                    schliessbar: false,
                    instanzen: &[],
                };
                multiband::fenster(ui, &mut inhalt);
            },
            plugin_fuer("mb-hostile-255", EigenGeraet::Multiband(m)),
        );
    h.run_steps(2);
    assert!(multiband::logik::ohne_platz(&MbEinstellung { baender: vec![MbBand::neu(255, 300.0, 3000.0)], ..Default::default() }).is_empty());
}

#[test]
fn sampler_recorder_extreme_schwelle_kein_clamp_panic() {
    for (schwelle, groesse) in [(-1e100, vec2(600.0, 520.0)), (-1e200, sampler::GRUNDGROESSE)] {
        let mut e = SamplerEinstellung::default();
        e.modus = SamplerModus::Recorder;
        e.rec_start = AufnahmeStart::Schwellwert;
        e.rec_schwelle_db = schwelle;

        let mut h = Harness::builder()
            .with_size(groesse)
            .with_context_setup(theme::einrichten)
            .build_ui_state(
                |ui, e: &mut SamplerEinstellung| {
                    let u = Umfeld { plugin_id: "sampler-rec-hostile", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    sampler::fenster(ui, e, &u);
                },
                e,
            );
        h.run_steps(2);
    }
}

#[test]
fn sampler_invertiertes_start_ende_slice_doppelklick_kein_clamp_panic() {
    let mut e = SamplerEinstellung::default();
    e.sample = Some(SampleVerweis {
        datei: "hostile.wav".into(),
        inhalt: InhaltHash::von_bytes(b"hostile-sampler-test"),
        bytes: 128,
    });
    e.modus = SamplerModus::Slice;
    e.start = 0.8;
    e.ende = 0.2;
    e.fade_in = 0.1;
    e.fade_out = 0.1;
    e.slices = vec![0.5];

    let mut h = Harness::builder()
        .with_size(sampler::GRUNDGROESSE)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(theme::einrichten)
        .build_ui_state(
            |ui, e: &mut SamplerEinstellung| {
                let u = Umfeld { plugin_id: "sampler-inv-hostile", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                sampler::fenster(ui, e, &u);
            },
            e,
        );
    h.run_steps(2);

    // Doppelklick in die Wellenform (Slice einfügen)
    let p = pos2(420.0, 120.0);
    for _ in 0..2 {
        h.event(Event::PointerMoved(p));
        h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.step();
        h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.step();
    }
    h.run_steps(2);

    // Ziehen von FadeIn (links oben bei ~0.2), FadeOut (rechts oben bei ~0.8) und Slice (Mitte bei ~0.5)
    // trotz invertiertem start=0.8 > ende=0.2
    let w_x = |t: f32| 12.0 + t * (sampler::GRUNDGROESSE.x - 24.0);
    for (start_pos, dx) in [
        (pos2(w_x(0.2), 70.0), 40.0),
        (pos2(w_x(0.8), 70.0), -40.0),
        (pos2(w_x(0.5), 140.0), 30.0),
    ] {
        h.event(Event::PointerMoved(start_pos));
        h.event(Event::PointerButton { pos: start_pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.step();
        for i in 1..=5 {
            h.event(Event::PointerMoved(start_pos + vec2(dx * i as f32 / 5.0, 0.0)));
            h.step();
        }
        h.event(Event::PointerButton { pos: start_pos + vec2(dx, 0.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
}

#[test]
fn lfo_unsortierte_punkte_ziehen_kein_clamp_panic() {
    let mut e = LfoEinstellung::default();
    // Unsortierte Punkte: punkte[1].x = 0.8 > punkte[3].x = 0.2, dazwischen punkte[2] bei (0.5, 0.5)
    e.punkte = vec![
        LfoPunkt::neu(0.0, 0.0, 0.0),
        LfoPunkt::neu(0.8, 0.5, 0.0),
        LfoPunkt::neu(0.5, 0.5, 0.0),
        LfoPunkt::neu(0.2, 0.5, 0.0),
        LfoPunkt::neu(1.0, 1.0, 0.0),
    ];

    let mut h = Harness::builder()
        .with_size(vec2(960.0, 560.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(theme::einrichten)
        .build_ui_state(
            |ui, e: &mut LfoEinstellung| {
                let u = Umfeld { plugin_id: "lfo-unsorted", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                lfo::fenster(ui, e, &u);
            },
            e,
        );
    h.run_steps(2);

    let editor = h.get_by_label("L-Faux Kurveneditor").rect();
    let mitte = editor.center();
    h.event(Event::PointerMoved(mitte));
    h.event(Event::PointerButton { pos: mitte, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    for i in 1..=6 {
        h.event(Event::PointerMoved(mitte + vec2(i as f32 * 5.0, 0.0)));
        h.step();
    }
    h.event(Event::PointerButton { pos: mitte + vec2(30.0, 0.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

#[test]
fn eq_ausloeser_linie_ungueltig_ziehen_kein_clamp_panic() {
    for (tief, hoch) in [(0.0, 100_000.0), (1.0, 100_000.0), (15_000.0, 100.0), (f64::NAN, f64::INFINITY)] {
        let mut e = EqEinstellung::default();
        let mut b = EqBand::neu(0, 1000.0);
        b.dynamik_db = -6.0;
        b.dyn_modus = DynModus::Band;
        b.dyn_ausloeser = DynAusloeser::Frei;
        b.ausloeser_tief = tief;
        b.ausloeser_hoch = hoch;
        e.baender.push(b);

        let pid = format!("eq-trigger-hostile-{tief:?}-{hoch:?}");
        let pid_setup = pid.clone();
        let mut h = Harness::builder()
            .with_size(eq::GRUNDGROESSE)
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                eq::waehlen(ctx, &pid_setup, Some(0));
                eq::dynamik_aufklappen(ctx, &pid_setup, 0, true);
            })
            .build_ui_state(
                |ui, pl: &mut Plugin| {
                    let status = Status::default();
                    let mut inhalt = Inhalt {
                        pl,
                        kanal_name: "Test",
                        kanal_farbe: egui::Color32::WHITE,
                        sc_wahl: &[],
                        status: &status,
                        geteilt: None,
                        schliessbar: false,
                        instanzen: &[],
                    };
                    eq::fenster(ui, &mut inhalt);
                },
                plugin_fuer(&pid, EigenGeraet::KanalEq(e)),
            );
        h.run_steps(2);

        let bar = h.get_by_label("Band 1 Auslöser-Bereich").rect();
        let start: Pos2 = bar.center();
        h.event(Event::PointerMoved(start));
        h.event(Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.step();
        for i in 1..=6 {
            h.event(Event::PointerMoved(start + vec2(i as f32 * 4.0, 0.0)));
            h.step();
        }
        h.event(Event::PointerButton { pos: start + vec2(24.0, 0.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
}

#[test]
fn clipper_schmale_breite_180_kein_clamp_panic() {
    for breite in [192.0, 200.0, 212.0, 240.0, 250.0] {
        let mut h = Harness::builder()
            .with_size(vec2(breite, 260.0)) // u.a. innen.width() = 212 - 2*16 = 180.0 (160 <= 180 < 213.33)
            .with_context_setup(theme::einrichten)
            .build_ui_state(
                |ui, e: &mut ClipEinstellung| {
                    let u = Umfeld { plugin_id: "clipper-narrow", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    clipper::kurz(ui, ui.max_rect(), e, &u);
                },
                ClipEinstellung::default(),
            );
        h.run_steps(2);
    }
}
