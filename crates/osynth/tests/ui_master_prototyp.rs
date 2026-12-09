//! Verifikation für den OSYNTH UI Master-Prototyp (Phase 2):
//!
//! 1. Statischer GPU-Texturatlas (Analog-Hardware + Dot-Matrix) bleibt weit unter 1 MB VRAM und
//!    erzeugt alle Texturen genau einmal pro `egui::Context`.
//! 2. 0-Hz-Idle-Repaints: Dot-Matrix, alle 3 farbigen Analog-Module (Clipper, Kompressor,
//!    Transient-Shaper) und die digitalen A-Line-Module fordern im Stillstand keine Neuzeichnungen an.
//! 3. Live-Umschaltung `Nacht-Alu` ↔ `Alu-Hell`, Live-Frontplattenwechsel im Kompressor
//!    (`Klassik` → `Opto` → `Punch`) und gemessene UI-Framezeiten im gemischten A+B-Rack.
use eframe::egui::{self, Event, Modifiers, PointerButton, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::analog_rack;
use osynth::app::{App, Start};
use osynth::dotmatrix::{self, LedFarbe};
use osynth::eigen::{Umfeld, analyse, aufab, chorus, clipper, delay, eq, flanger, kompressor, lfo, limiter, modular, opto2a, passiv_eq1a, phaser, reverb, transient, werkzeug};
use osynth::theme::{self, OberflaechenThema};
use osynth::zustand::UntenReiter;
use osynth_modell::{
    AnalyseEinstellung, AufAbEinstellung, ChorusEinstellung, ClipEinstellung, DelayEinstellung, EigenGeraet, EqEinstellung,
    FlangerEinstellung, KompEinstellung, KompTyp, LfoEinstellung, LimiterEinstellung, ModularEinstellung, Opto2aEinstellung,
    PassivEq1aEinstellung, PhaserEinstellung, ReverbEinstellung, ReverbModus, TransientEinstellung, WerkzeugEinstellung,
};
use std::time::Instant;

#[test]
fn statischer_atlas_vram_unter_1_mb_und_einmalig_gecacht() {
    let gesamt_vram = analog_rack::atlas_vram_bytes() + dotmatrix::MATRIX_KACHEL_VRAM_BYTES;
    assert!(gesamt_vram <= 1_048_576, "Gesamt-VRAM zu groß: {gesamt_vram} Bytes");
    println!(
        "VRAM-Nachweis: Analog-Atlas = {} Bytes, Dot-Matrix-Kachel = {} Bytes, Gesamt = {} Bytes ({:.1} KB <= 1024 KB)",
        analog_rack::atlas_vram_bytes(),
        dotmatrix::MATRIX_KACHEL_VRAM_BYTES,
        gesamt_vram,
        gesamt_vram as f64 / 1024.0
    );

    let ctx = egui::Context::default();
    theme::einrichten(&ctx);
    let a1 = analog_rack::atlas(&ctx);
    let a2 = analog_rack::atlas(&ctx);
    assert_eq!(a1.lack_koernung.id(), a2.lack_koernung.id(), "Lack-Textur darf nicht pro Frame neu geladen werden");
    assert_eq!(a1.vu_hintergrund.id(), a2.vu_hintergrund.id(), "VU-Textur darf nicht pro Frame neu geladen werden");
    assert_eq!(a1.poti_massiv.id(), a2.poti_massiv.id());
    assert_eq!(a1.juwel_rot_an.id(), a2.juwel_rot_an.id());

    let m1 = dotmatrix::hintergrund_textur(&ctx);
    let m2 = dotmatrix::hintergrund_textur(&ctx);
    assert_eq!(m1.id(), m2.id(), "Dot-Matrix-Kachel darf nicht pro Frame neu geladen werden");
}

#[test]
fn null_hz_idle_repaints_fuer_alle_neuen_module_in_beiden_themes() {
    struct AlleModule {
        eq: EqEinstellung,
        komp: KompEinstellung,
        clip: ClipEinstellung,
        tran: TransientEinstellung,
        ott: AufAbEinstellung,
        wz: WerkzeugEinstellung,
        lim: LimiterEinstellung,
        lfo: LfoEinstellung,
        rev_hall: ReverbEinstellung,
        rev_platte: ReverbEinstellung,
        del: DelayEinstellung,
        cho: ChorusEinstellung,
        fla: FlangerEinstellung,
        pha: PhaserEinstellung,
        ana: AnalyseEinstellung,
        modu: ModularEinstellung,
        opto: Opto2aEinstellung,
        peq: PassivEq1aEinstellung,
    }
    let mut z = AlleModule {
        eq: EqEinstellung::default(),
        komp: KompEinstellung { typ: KompTyp::Klassik, ..Default::default() },
        clip: ClipEinstellung::default(),
        tran: TransientEinstellung::default(),
        ott: AufAbEinstellung::default(),
        wz: WerkzeugEinstellung::default(),
        lim: LimiterEinstellung::default(),
        lfo: LfoEinstellung::default(),
        rev_hall: ReverbEinstellung::default(),
        rev_platte: ReverbEinstellung { modus: ReverbModus::Plattenhall, ..Default::default() },
        del: DelayEinstellung::default(),
        cho: ChorusEinstellung::default(),
        fla: FlangerEinstellung::default(),
        pha: PhaserEinstellung::default(),
        ana: AnalyseEinstellung::default(),
        modu: ModularEinstellung::default(),
        opto: Opto2aEinstellung::default(),
        peq: PassivEq1aEinstellung::default(),
    };

    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        let mut h = Harness::builder()
            .with_size(vec2(2460.0, 1600.0))
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, st: &mut AlleModule| {
                    let u = |id: &'static str| Umfeld { plugin_id: id, geteilt: None, sidechain_gewaehlt: false, umgangen: false };
                    let top = Rect::from_min_size(pos2(10.0, 10.0), vec2(520.0, 36.0));
                    dotmatrix::leiste(
                        ui.painter(),
                        ui.ctx(),
                        top,
                        2.0,
                        &[("017.3.2", LedFarbe::Orange)],
                        &[("128.0 BPM  4/4", LedFarbe::Weiss)],
                    );
                    kompressor::kurz(ui, Rect::from_min_size(pos2(10.0, 60.0), vec2(kompressor::KURZ_BREITE, kompressor::KURZ_HOEHE)), &mut st.komp, &u("k1"));
                    clipper::kurz(ui, Rect::from_min_size(pos2(430.0, 60.0), vec2(clipper::KURZ_BREITE, 236.0)), &mut st.clip, &u("c1"));
                    transient::kurz(ui, Rect::from_min_size(pos2(910.0, 60.0), vec2(transient::KURZ_BREITE, 236.0)), &mut st.tran, &u("t1"));
                    eq::kurz(ui, Rect::from_min_size(pos2(10.0, 310.0), vec2(eq::KURZ_BREITE, 220.0)), &mut st.eq, &u("e1"));
                    limiter::kurz(ui, Rect::from_min_size(pos2(490.0, 310.0), vec2(limiter::KURZ_BREITE, 220.0)), &mut st.lim, &u("l1"));
                    aufab::kurz(ui, Rect::from_min_size(pos2(890.0, 310.0), vec2(aufab::KURZ_BREITE, 220.0)), &mut st.ott, &u("o1"));
                    werkzeug::kurz(ui, Rect::from_min_size(pos2(10.0, 540.0), vec2(werkzeug::KURZ_BREITE, 220.0)), &mut st.wz, &u("w1"));
                    lfo::kurz(ui, Rect::from_min_size(pos2(420.0, 540.0), vec2(lfo::KURZ_BREITE, 220.0)), &mut st.lfo, &u("lf1"));
                    reverb::kurz(ui, Rect::from_min_size(pos2(10.0, 770.0), vec2(reverb::KURZ_BREITE, 236.0)), &mut st.rev_hall, &u("rh1"));
                    reverb::kurz(ui, Rect::from_min_size(pos2(670.0, 770.0), vec2(reverb::KURZ_BREITE, 236.0)), &mut st.rev_platte, &u("rp1"));
                    delay::kurz(ui, Rect::from_min_size(pos2(1330.0, 770.0), vec2(delay::KURZ_BREITE, 236.0)), &mut st.del, &u("d1"));
                    chorus::kurz(ui, Rect::from_min_size(pos2(10.0, 1020.0), vec2(chorus::KURZ_BREITE, 236.0)), &mut st.cho, &u("ch1"));
                    flanger::kurz(ui, Rect::from_min_size(pos2(610.0, 1020.0), vec2(flanger::KURZ_BREITE, 236.0)), &mut st.fla, &u("fl1"));
                    phaser::kurz(ui, Rect::from_min_size(pos2(1210.0, 1020.0), vec2(phaser::KURZ_BREITE, 236.0)), &mut st.pha, &u("ph1"));
                    let an_b = analyse::kurz_breite(&st.ana);
                    analyse::kurz(ui, Rect::from_min_size(pos2(1810.0, 1020.0), vec2(an_b, 236.0)), &mut st.ana, &u("an1"));
                    modular::kurz(ui, Rect::from_min_size(pos2(1810.0, 770.0), vec2(modular::KURZ_BREITE, 236.0)), &mut st.modu, &u("mo1"));
                    opto2a::kurz(ui, Rect::from_min_size(pos2(10.0, 1270.0), vec2(opto2a::KURZ_BREITE, 236.0)), &mut st.opto, &u("op1"));
                    passiv_eq1a::kurz(ui, Rect::from_min_size(pos2(460.0, 1270.0), vec2(passiv_eq1a::KURZ_BREITE, 236.0)), &mut st.peq, &u("pe1"));
                },
                AlleModule {
                    eq: z.eq.clone(),
                    komp: z.komp.clone(),
                    clip: z.clip.clone(),
                    tran: z.tran.clone(),
                    ott: z.ott.clone(),
                    wz: z.wz.clone(),
                    lim: z.lim.clone(),
                    lfo: z.lfo.clone(),
                    rev_hall: z.rev_hall.clone(),
                    rev_platte: z.rev_platte.clone(),
                    del: z.del.clone(),
                    cho: z.cho.clone(),
                    fla: z.fla.clone(),
                    pha: z.pha.clone(),
                    ana: z.ana.clone(),
                    modu: z.modu.clone(),
                    opto: z.opto.clone(),
                    peq: z.peq.clone(),
                },
            );
        h.run_steps(6);
        h.step();
        assert!(!h.ctx.has_requested_repaint(), "{thema:?}: im Leerlauf darf kein 60-Hz-Repaint angefordert werden!");
        z.komp.typ = KompTyp::Opto;
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}

#[test]
fn dual_theme_live_umschalten_und_framezeiten_im_gemischten_rack() {
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
    let app = App::aufbauen(&egui::Context::default(), None, Start::Demo(Some("geraete".into())));
    let mut h = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| {
            theme::einrichten(ctx);
            theme::thema_setzen(ctx, OberflaechenThema::NachtAlu);
        })
        .build_ui_state(|ui, a: &mut App| a.zeichnen(ui, None), app);
    osynth::geraete::plugin_liste_setzen(&h.ctx, Vec::new());
    for _ in 0..8 {
        h.step();
    }
    assert_eq!(h.state().unten_reiter(), UntenReiter::Geraete);
    assert_eq!(theme::thema(), OberflaechenThema::NachtAlu);

    // Messen in Nacht-Alu (20 Frames mit gemischtem 6-Modul-Rack + Inspektor + Dot-Matrix)
    let mut zeiten_nacht = Vec::with_capacity(20);
    for _ in 0..20 {
        let t0 = Instant::now();
        h.step();
        zeiten_nacht.push(t0.elapsed().as_secs_f64() * 1000.0);
    }

    // Live-Umschaltung auf Alu-Hell über den echten Kopfzeilen-Schalter
    let knopf = h
        .query_all_by_label("Oberfläche: Nacht-Alu")
        .last()
        .expect("Theme-Umschalter fehlt in der Kopfzeile")
        .rect()
        .center();
    h.event(Event::PointerMoved(knopf));
    h.event(Event::PointerButton { pos: knopf, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: knopf, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(4);
    assert_eq!(theme::thema(), OberflaechenThema::AluHell, "Kopfzeilen-Schalter muss live auf Alu-Hell wechseln");

    // Live-Frontplattenwechsel im Kompressor-Modul (Klassik Karmesin -> Opto Silber)
    let opto = h.query_all_by_label("Schnellwahl OPTO").last().expect("OPTO Schnellwahl fehlt").rect().center();
    h.event(Event::PointerMoved(opto));
    h.event(Event::PointerButton { pos: opto, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: opto, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(4);
    let bass = h.state().projekt().spuren.iter().find(|s| s.name == "Bass").unwrap();
    let komp = bass
        .kanal
        .geraete
        .iter()
        .find_map(|g| match &g.eigen {
            Some(EigenGeraet::Kompressor(k)) => Some(k),
            _ => None,
        })
        .expect("Kompressor auf Bass-Spur fehlt");
    assert_eq!(komp.typ, KompTyp::Opto, "Schnellwahl OPTO muss den Kompressor live auf Opto umschalten");

    // Messen in Alu-Hell (20 Frames)
    let mut zeiten_hell = Vec::with_capacity(20);
    for _ in 0..20 {
        let t0 = Instant::now();
        h.step();
        zeiten_hell.push(t0.elapsed().as_secs_f64() * 1000.0);
    }

    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
    let avg = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let max = |v: &[f64]| v.iter().copied().fold(0.0f64, f64::max);
    println!(
        "UI-Framezeiten (1920x1080, gemischtes A+B-Rack, Debug-Build): Nacht-Alu mittel={:.2} ms max={:.2} ms | Alu-Hell mittel={:.2} ms max={:.2} ms",
        avg(&zeiten_nacht),
        max(&zeiten_nacht),
        avg(&zeiten_hell),
        max(&zeiten_hell)
    );
}

fn rel_luminanz(c: eframe::egui::Color32) -> f32 {
    let ch = |u: u8| {
        let s = u as f32 / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

fn kontrast(a: eframe::egui::Color32, b: eframe::egui::Color32) -> f32 {
    let la = rel_luminanz(a);
    let lb = rel_luminanz(b);
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[test]
fn feinschliff_kontrast_hellclips_rackwell_und_dp2_dotmatrix() {
    // 1. Selektierte Zeilen (Knopf::Still + an=true) müssen in BEIDEN Themes hohen Kontrast >= 7:1 liefern
    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        theme::thema_setzen_ohne_ctx(thema);
        let (bg, fg) = theme::knopf_farben(theme::Knopf::Still, theme::Zustand::default().an(true));
        let bg = bg.expect("Aktive Listen-Zeile muss Hintergrund haben");
        let k = kontrast(bg, fg);
        assert!(k >= 7.0, "{thema:?}: Kontrast der selektierten Zeile zu niedrig ({k:.2}, bg={bg:?}, fg={fg:?})");
    }

    // 2. Arrangement-Clips in Alu-Hell: heller luftiger Körper + klarer Kontrast zur Wellenform
    theme::thema_setzen_ohne_ctx(OberflaechenThema::AluHell);
    for farbe_idx in 0..8u8 {
        let spur_c = theme::spurfarbe(farbe_idx);
        let (kopf_h, koerper_h, inhalt_h) = osynth::arrangement::clip_farben(spur_c, false);
        assert!(
            rel_luminanz(koerper_h) > 0.60,
            "Alu-Hell Clip-Körper (Farbe {farbe_idx}) muss hell und luftig sein (lum={:.2}, {koerper_h:?})",
            rel_luminanz(koerper_h)
        );
        assert!(
            kontrast(koerper_h, inhalt_h) >= 2.5,
            "Wellenform/MIDI im Alu-Hell-Clip (Farbe {farbe_idx}) braucht klaren Kontrast ({:.2})",
            kontrast(koerper_h, inhalt_h)
        );
        assert!(kontrast(kopf_h, theme::WEISS) >= 2.0, "Clip-Kopfstreifen trägt gut lesbaren weißen Titel");
    }

    // 3. Geräte-Rack-Wanne in Alu-Hell ist helles Alu-Steingrau (kein tiefschwarzer Block)
    let well_hell = theme::rack_well();
    assert!(rel_luminanz(well_hell) > 0.50, "Alu-Hell rack_well darf nicht schwarz sein: {well_hell:?}");
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
    assert!(rel_luminanz(theme::rack_well()) < 0.05, "Nacht-Alu rack_well bleibt tiefdunkel");

    // 4. DP-2 1,7× Pixel-Snapping der Dot-Matrix: exakte ganzzahlige physische Pixel ohne Moiré
    for ppp in [1.0f32, 1.5, 1.7, 2.0] {
        let (pitch_q, dot_q) = dotmatrix::raster_einrasten(2.12, ppp);
        let pitch_px = pitch_q * ppp;
        let dot_px = dot_q * ppp;
        assert!((pitch_px - pitch_px.round()).abs() < 1e-4, "ppp={ppp}: pitch_px nicht ganzzahlig: {pitch_px}");
        assert!((dot_px - dot_px.round()).abs() < 1e-4, "ppp={ppp}: dot_px nicht ganzzahlig: {dot_px}");
        let pitch_i = pitch_px.round() as usize;
        let dot_i = dot_px.round() as usize;
        assert!(dot_i >= 1 && dot_i <= pitch_i - 1, "ppp={ppp}: mindestens 1 px Abstand nötig ({dot_i}/{pitch_i})");
    }
}
