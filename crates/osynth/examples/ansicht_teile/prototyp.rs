//! Screenshots des OSYNTH UI Master-Prototyps (Phase 2) mit echter `wgpu`-Ausgabe und
//! offline gefütterten DSP-Anzeigen (nie hörbar):
//! * `proto-daw-nacht`         – Komplette DAW in Nacht-Alu + gemischtes A+B-Rack (VCA Karmesinrot)
//! * `proto-daw-hell-mixer`    – Komplette DAW in Alu-Hell + Mixer + 2-Kanal-Inspektor
//! * `proto-rack-opto-hell`    – Komplette DAW in Alu-Hell + gemischtes Rack (Opto Vintage-Silber)
//! * `proto-analog-nahaufnahme`– 1:1-Nahaufnahme der farbigen Analog-Module (Rostrot, Karmesin, Silber, Stahl, Petrolblau)
//! * `proto-eq-popout`         – Großes Kanal-EQ-Fenster in OSYNTH A-Linie + Dot-Matrix
//! * `proto-limiter-popout`    – Großes Limiter-Fenster in OSYNTH A-Linie + Dot-Matrix-Messblock
//! * `proto-komp-vca`          – Großes Kompressor-Fenster in Studio VCA (Karmesinrot)
//! * `proto-komp-opto`         – Großes Kompressor-Fenster in Opto (Vintage-Silber + rote Gravurlinie)
use eframe::egui::{self, Event, Modifiers, PointerButton, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::eigen::{self, Umfeld, clipper, kompressor, transient};
use osynth::theme::{self, OberflaechenThema};
use osynth::zustand::UntenReiter;
use osynth_engine::Status;
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::*;
use std::f32::consts::TAU;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

pub fn dabei(szene: &str) -> bool {
    szene.starts_with("proto-")
}

/// Offline-Drum+Bass-Signal durch eine echte `osynth_geraete::Instanz` rechnen (nie hörbar),
/// damit Analyzer, VU-Nadeln, Clip-LEDs, Korrelation und Dot-Matrix-Messblöcke live ausschlagen.
fn dsp_fuettern(e: &EigenGeraet, bloecke: usize) -> Arc<Geteilt> {
    let t = Geteilt::neu(e);
    t.anzeige.analyzer_an.store(true, Ordering::Relaxed);
    let sr = 48_000.0;
    let n = 256usize;
    let mut inst = Instanz::neu(t.clone(), sr, n);
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    let mut sample_i = 0usize;
    let schlag = (sr * 0.25) as usize;
    for _ in 0..bloecke {
        for k in 0..n {
            let pos = sample_i % schlag;
            let stufe = (sample_i / schlag) % 8;
            let ts = pos as f32 / sr as f32;
            let schlag_env = if stufe % 2 == 0 { (-ts * 18.0).exp() } else { 0.55 * (-ts * 32.0).exp() };
            let f_kick = 52.0 + 135.0 * (-ts * 42.0).exp();
            let kick = (TAU * f_kick * ts).sin() * schlag_env * 0.96;
            let t_ges = sample_i as f32 / sr as f32;
            let bass = (TAU * 110.0 * t_ges).sin() * 0.36 + (TAU * 220.0 * t_ges).sin() * 0.16;
            let mid = (TAU * 680.0 * t_ges).sin() * 0.14 + (TAU * 1240.0 * t_ges).sin() * 0.12;
            let hi = ((TAU * 4200.0 * t_ges).sin() * 0.15 + (TAU * 7800.0 * t_ges).sin() * 0.10) * (-ts * 48.0).exp();
            l[k] = (kick + bass + mid * 1.15 + hi * 1.1) * 0.96;
            r[k] = (kick + bass * 0.90 + mid * 0.85 + hi * 0.82) * 0.96;
            sample_i += 1;
        }
        inst.prozess(&mut l, &mut r, None);
    }
    t
}

fn demo_app(b: f32, h: f32, ppp: f32, thema: OberflaechenThema, reiter: UntenReiter, komp_typ: Option<KompTyp>) -> Harness<'static, App> {
    theme::thema_setzen_ohne_ctx(thema);
    let modus = match reiter {
        UntenReiter::Geraete => Some("geraete".into()),
        _ => None,
    };
    let app = App::aufbauen(&egui::Context::default(), None, Start::Demo(modus));
    let mut hh = Harness::builder()
        .with_size(vec2(b, h))
        .with_pixels_per_point(ppp)
        .with_step_dt(1.0 / 60.0)
        .with_accessibility_check(false)
        .with_context_setup(move |ctx| {
            theme::einrichten(ctx);
            theme::thema_setzen(ctx, thema);
        })
        .wgpu()
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    osynth::geraete::plugin_liste_setzen(&hh.ctx, Vec::new());

    // Fremdes Serum-Plugin auf Bass für den Prototyp-Rack-Screenshot vorn ausblenden, damit alle
    // 6 OSYNTH A+B-Module direkt ab Slot 01 nebeneinander im Bild liegen
    let mut feeds: Vec<(String, Arc<Geteilt>)> = Vec::new();
    {
        let p = &mut hh.state_mut().sitzung_mut().projekt;
        if let Some(sp) = p.spuren.iter_mut().find(|s| s.name == "Bass") {
            sp.kanal.geraete.retain(|g| g.eigen.is_some());
            for g in &mut sp.kanal.geraete {
                if let (Some(kt), Some(EigenGeraet::Kompressor(k))) = (komp_typ, &mut g.eigen) {
                    k.typ = kt;
                }
                if let Some(e) = &g.eigen {
                    let t = dsp_fuettern(e, 140);
                    t.anzeige.bloecke.fetch_add(1, Ordering::Relaxed);
                    if matches!(e, EigenGeraet::Kompressor(_)) {
                        t.anzeige.minderung_db.setzen(4.8);
                        t.anzeige.minderung_max_db.anheben(4.8);
                    }
                    feeds.push((g.id.clone(), t));
                }
            }
        }
    }
    for (id, t) in &feeds {
        eigen::anzeige_vorgeben(&hh.ctx, id, t.clone());
    }
    // Erst ein paar Frames anlaufen lassen (App wendet Standard-Einstellungen an), dann live umschalten!
    for _ in 0..4 {
        hh.step();
    }
    if thema == OberflaechenThema::AluHell {
        if let Some(n) = hh.query_all_by_label("Oberfläche: Nacht-Alu").last() {
            let p = n.rect().center();
            hh.event(Event::PointerMoved(p));
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            hh.step();
            hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        }
    }
    // Mehrere Schritte, damit VU-Nadeln sauber einschwingen und Theme-Wechsel vollständig aktiv ist
    for _ in 0..45 {
        for (_, t) in &feeds {
            t.anzeige.bloecke.fetch_add(1, Ordering::Relaxed);
        }
        hh.step();
    }
    hh
}

fn demo_eq_einstellung() -> EqEinstellung {
    let mut eq_e = EqEinstellung::default();
    let mut b0 = EqBand::neu(0, 42.0);
    b0.typ = EqTyp::Hochpass;
    b0.flanke = 24;
    let mut b1 = EqBand::neu(1, 125.0);
    b1.gain_db = 3.4;
    b1.q = 1.3;
    let mut b2 = EqBand::neu(2, 480.0);
    b2.gain_db = -2.8;
    b2.q = 1.9;
    b2.dynamik_db = -3.2;
    let mut b3 = EqBand::neu(3, 1850.0);
    b3.gain_db = 3.6;
    b3.q = 1.5;
    let mut b4 = EqBand::neu(4, 9200.0);
    b4.typ = EqTyp::HoehenRegal;
    b4.gain_db = 2.4;
    eq_e.baender = vec![b0, b1, b2, b3, b4];
    eq_e
}

pub fn bild(aus: &Path, b: f32, h: f32, ppp: f32, szene: &str) {
    let datei = aus.join(format!("{szene}-{b}x{h}@{ppp}.png"));
    match szene {
        "proto-daw-nacht" => {
            let mut hh = demo_app(b, h, ppp, OberflaechenThema::NachtAlu, UntenReiter::Geraete, Some(KompTyp::StudioVca));
            hh.render().unwrap().save(&datei).unwrap();
        }
        "proto-daw-hell-mixer" => {
            let mut hh = demo_app(b, h, ppp, OberflaechenThema::AluHell, UntenReiter::Mixer, None);
            hh.render().unwrap().save(&datei).unwrap();
        }
        "proto-rack-opto-hell" => {
            let mut hh = demo_app(b, h, ppp, OberflaechenThema::AluHell, UntenReiter::Geraete, Some(KompTyp::Opto));
            hh.render().unwrap().save(&datei).unwrap();
        }
        "proto-feinschliff-hell-dp2" => {
            let mut hh = demo_app(b, h, ppp, OberflaechenThema::AluHell, UntenReiter::Geraete, Some(KompTyp::Opto));
            // Exakte Live-Konstellation aus Stevens Feinschliff-Prüfung (DP-2 1,7×, Fis-Moll, Varispeed an,
            // selektiertes Sample in der Bibliothek, Alu-Hell Clips & Alu-Hell Rack-Wanne, 6-Stufen-Clipper)
            let tmp = tempfile::tempdir().unwrap();
            let bib = osynth::bibliothek::Bibliothek::oeffnen(&tmp.path().join("Bib")).unwrap();
            let s1 = bib.samples().join("Drums/DS_VPH_synth_cowbell_C.wav");
            let s2 = bib.samples().join("Drums/Kick_Tight_808.wav");
            std::fs::create_dir_all(s1.parent().unwrap()).unwrap();
            osynth::testaudio::wav(&s1, 48_000, 14_400, osynth::testaudio::sinus(48_000, 520.0, 0.35));
            osynth::testaudio::wav(&s2, 48_000, 12_000, osynth::testaudio::sinus(48_000, 95.0, 0.45));
            {
                let p = &mut hh.state_mut().sitzung_mut().projekt;
                p.tonart = Some("Fis-Moll".into());
                p.varispeed.an = true;
                p.varispeed.prozent = 0.0;
                p.varispeed.anzeige = osynth_modell::VarispeedAnzeige::Verstimmung;
            }
            hh.state_mut().leiste_mut().bibliothek_oeffnen(Some(bib.wurzel()));
            for _ in 0..3 {
                hh.step();
            }
            if let Some(pos) = hh.query_all_by_label("Samples").last().map(|n| n.rect().center()) {
                hh.event(Event::PointerMoved(pos));
                hh.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                hh.step();
                hh.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            }
            for _ in 0..4 {
                hh.step();
            }
            if hh.query_all_by_label("DS_VPH_synth_cowbell_C.wav").next().is_none()
                && let Some(pos) = hh.query_all_by_label("Drums").last().map(|n| n.rect().center())
            {
                hh.event(Event::PointerMoved(pos));
                hh.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                hh.step();
                hh.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
                for _ in 0..4 {
                    hh.step();
                }
            }
            if let Some(pos) = hh.query_all_by_label("DS_VPH_synth_cowbell_C.wav").last().map(|n| n.rect().center()) {
                hh.event(Event::PointerMoved(pos));
                hh.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                hh.step();
                hh.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            }
            // Maus wegbewegen, damit der echte Ruhezustand der selektierten Zeile sichtbar ist
            hh.event(Event::PointerMoved(pos2(b - 10.0, h - 10.0)));
            for _ in 0..6 {
                hh.step();
            }
            hh.render().unwrap().save(&datei).unwrap();
        }
        "proto-analog-nahaufnahme" => {
            struct NahStand {
                clip: ClipEinstellung,
                vca: KompEinstellung,
                opto: KompEinstellung,
                fet: KompEinstellung,
                tran: TransientEinstellung,
                g_clip: Arc<Geteilt>,
                g_vca: Arc<Geteilt>,
                g_opto: Arc<Geteilt>,
                g_fet: Arc<Geteilt>,
                g_tran: Arc<Geteilt>,
            }
            let clip = ClipEinstellung { eingang_db: 5.8, decke_db: -0.4, weichheit: 0.22, ueberabtastung: ClipUeberabtastung::X4, ..Default::default() };
            let vca = KompEinstellung { typ: KompTyp::StudioVca, schwelle_db: -18.5, ratio: 4.0, attack_ms: 4.2, release_ms: 180.0, makeup_db: 3.5, mix: 0.85, ..Default::default() };
            let opto = KompEinstellung { typ: KompTyp::Opto, schwelle_db: -16.0, ratio: 3.5, attack_ms: 8.0, release_ms: 220.0, makeup_db: 2.5, mix: 0.85, ..Default::default() };
            let fet = KompEinstellung { typ: KompTyp::StudioFet, schwelle_db: -20.0, ratio: 8.0, attack_ms: 1.2, release_ms: 65.0, makeup_db: 4.0, mix: 0.90, ..Default::default() };
            let tran = TransientEinstellung { attack: 0.42, sustain: -0.18, mix: 0.90, ..Default::default() };
            let g_clip = dsp_fuettern(&EigenGeraet::Clipper(clip.clone()), 180);
            let g_vca = dsp_fuettern(&EigenGeraet::Kompressor(vca.clone()), 180);
            let g_opto = dsp_fuettern(&EigenGeraet::Kompressor(opto.clone()), 180);
            let g_fet = dsp_fuettern(&EigenGeraet::Kompressor(fet.clone()), 180);
            let g_tran = dsp_fuettern(&EigenGeraet::Transient(tran.clone()), 180);
            g_vca.anzeige.minderung_db.setzen(4.2);
            g_vca.anzeige.minderung_max_db.anheben(4.2);
            g_opto.anzeige.minderung_db.setzen(3.4);
            g_opto.anzeige.minderung_max_db.anheben(3.4);
            g_fet.anzeige.minderung_db.setzen(7.5);
            g_fet.anzeige.minderung_max_db.anheben(7.5);
            theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
            let mut hh = Harness::builder()
                .with_size(vec2(b, h))
                .with_pixels_per_point(ppp)
                .with_step_dt(1.0 / 60.0)
                .with_accessibility_check(false)
                .with_context_setup(|ctx| {
                    theme::einrichten(ctx);
                    theme::thema_setzen(ctx, OberflaechenThema::NachtAlu);
                })
                .wgpu()
                .build_ui_state(
                    |ui, st: &mut NahStand| {
                        let ganz = ui.ctx().content_rect();
                        ui.painter().rect_filled(ganz, 0.0, theme::rack_well());
                        let pad = 16.0;
                        let gap = 14.0;
                        let top_h = (ganz.height() - 2.0 * pad - gap) * 0.50;
                        let bot_h = ganz.height() - 2.0 * pad - gap - top_h;
                        // Obere Reihe: Clipper (Rostrot) + Transient-Shaper (Petrolblau)
                        let w_top = (ganz.width() - 2.0 * pad - gap) * 0.50;
                        let r_clip = Rect::from_min_size(pos2(pad, pad), vec2(w_top, top_h));
                        let r_tran = Rect::from_min_size(pos2(pad + w_top + gap, pad), vec2(w_top, top_h));
                        clipper::kurz(ui, r_clip, &mut st.clip, &Umfeld { plugin_id: "nah-clip", geteilt: Some(&st.g_clip), sidechain_gewaehlt: false, umgangen: false });
                        transient::kurz(ui, r_tran, &mut st.tran, &Umfeld { plugin_id: "nah-tran", geteilt: Some(&st.g_tran), sidechain_gewaehlt: false, umgangen: false });
                        // Untere Reihe: Kompressor in 3 Schaltungen nebeneinander (VCA Karmesin, OPTO Silber, FET Stahl)
                        let y_bot = pad + top_h + gap;
                        let w_bot = (ganz.width() - 2.0 * pad - 2.0 * gap) / 3.0;
                        let r_vca = Rect::from_min_size(pos2(pad, y_bot), vec2(w_bot, bot_h));
                        let r_opto = Rect::from_min_size(pos2(pad + w_bot + gap, y_bot), vec2(w_bot, bot_h));
                        let r_fet = Rect::from_min_size(pos2(pad + 2.0 * (w_bot + gap), y_bot), vec2(w_bot, bot_h));
                        kompressor::kurz(ui, r_vca, &mut st.vca, &Umfeld { plugin_id: "nah-vca", geteilt: Some(&st.g_vca), sidechain_gewaehlt: false, umgangen: false });
                        kompressor::kurz(ui, r_opto, &mut st.opto, &Umfeld { plugin_id: "nah-opto", geteilt: Some(&st.g_opto), sidechain_gewaehlt: false, umgangen: false });
                        kompressor::kurz(ui, r_fet, &mut st.fet, &Umfeld { plugin_id: "nah-fet", geteilt: Some(&st.g_fet), sidechain_gewaehlt: false, umgangen: false });
                    },
                    NahStand { clip, vca, opto, fet, tran, g_clip, g_vca, g_opto, g_fet, g_tran },
                );
            for _ in 0..45 {
                hh.state().g_vca.anzeige.bloecke.fetch_add(1, Ordering::Relaxed);
                hh.state().g_opto.anzeige.bloecke.fetch_add(1, Ordering::Relaxed);
                hh.state().g_fet.anzeige.bloecke.fetch_add(1, Ordering::Relaxed);
                hh.step();
            }
            hh.render().unwrap().save(&datei).unwrap();
        }
        "proto-eq-popout" => {
            let eq_e = demo_eq_einstellung();
            let eigen_g = EigenGeraet::KanalEq(eq_e);
            let g = dsp_fuettern(&eigen_g, 240);
            let mut k = Kanal::default();
            let mut pl = k.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).clone();
            pl.eigen = Some(eigen_g);
            let status = Status::default();
            theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
            let mut hh = Harness::builder()
                .with_size(vec2(b, h))
                .with_pixels_per_point(ppp)
                .with_step_dt(1.0 / 60.0)
                .with_accessibility_check(false)
                .with_context_setup(|ctx| {
                    theme::einrichten(ctx);
                    theme::thema_setzen(ctx, OberflaechenThema::NachtAlu);
                })
                .wgpu()
                .build_ui_state(
                    |ui, (pl, g, st): &mut (Plugin, Arc<Geteilt>, Status)| {
                        let ganz = ui.ctx().content_rect();
                        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(ganz));
                        kind.set_clip_rect(ganz);
                        let mut d = eigen::Inhalt {
                            pl,
                            kanal_name: "Bass",
                            kanal_farbe: theme::spurfarbe(3),
                            sc_wahl: &[],
                            status: st,
                            geteilt: Some(g),
                            schliessbar: false,
                            instanzen: &[],
                        };
                        eigen::inhalt(&mut kind, &mut d);
                    },
                    (pl, g, status),
                );
            for _ in 0..6 {
                hh.step();
            }
            // Band 3 (480 Hz, dynamisch) anklicken, damit Bedienfeld mit matten A-Encodern & Dot-Matrix sichtbar ist
            if let Some(n) = hh.query_all_by_label("Band 3").last() {
                let p = n.rect().center();
                hh.event(Event::PointerMoved(p));
                hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                hh.step();
                hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            }
            for _ in 0..6 {
                hh.step();
            }
            hh.render().unwrap().save(&datei).unwrap();
        }
        "proto-limiter-popout" => {
            let lim_e = LimiterEinstellung { verstaerkung_db: 7.5, deckel_db: -0.8, true_peak: true, ..Default::default() };
            let eigen_g = EigenGeraet::Limiter(lim_e);
            let g = dsp_fuettern(&eigen_g, 280);
            let mut k = Kanal::default();
            let mut pl = k.eigenes_geraet_hinzufuegen(EigenArt::Limiter).clone();
            pl.eigen = Some(eigen_g);
            let status = Status::default();
            theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
            let mut hh = Harness::builder()
                .with_size(vec2(b, h))
                .with_pixels_per_point(ppp)
                .with_step_dt(1.0 / 60.0)
                .with_accessibility_check(false)
                .with_context_setup(|ctx| {
                    theme::einrichten(ctx);
                    theme::thema_setzen(ctx, OberflaechenThema::NachtAlu);
                })
                .wgpu()
                .build_ui_state(
                    |ui, (pl, g, st): &mut (Plugin, Arc<Geteilt>, Status)| {
                        let ganz = ui.ctx().content_rect();
                        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(ganz));
                        kind.set_clip_rect(ganz);
                        let mut d = eigen::Inhalt {
                            pl,
                            kanal_name: "Master",
                            kanal_farbe: theme::spurfarbe(3),
                            sc_wahl: &[],
                            status: st,
                            geteilt: Some(g),
                            schliessbar: false,
                            instanzen: &[],
                        };
                        eigen::inhalt(&mut kind, &mut d);
                    },
                    (pl, g, status),
                );
            for _ in 0..12 {
                hh.step();
            }
            hh.render().unwrap().save(&datei).unwrap();
        }
        "proto-komp-vca" | "proto-komp-opto" => {
            let typ = if szene == "proto-komp-opto" { KompTyp::Opto } else { KompTyp::StudioVca };
            let komp_e = KompEinstellung {
                typ,
                schwelle_db: -18.5,
                ratio: 4.0,
                attack_ms: 4.2,
                release_ms: 180.0,
                makeup_db: 3.5,
                mix: 0.85,
                verzerrung: Verzerrung::Weich,
                limiter: true,
                ..Default::default()
            };
            let g = dsp_fuettern(&EigenGeraet::Kompressor(komp_e.clone()), 200);
            g.anzeige.minderung_db.setzen(5.4);
            g.anzeige.minderung_max_db.anheben(5.4);
            theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
            let mut hh = Harness::builder()
                .with_size(vec2(b, h))
                .with_pixels_per_point(ppp)
                .with_step_dt(1.0 / 60.0)
                .with_accessibility_check(false)
                .with_context_setup(|ctx| {
                    theme::einrichten(ctx);
                    theme::thema_setzen(ctx, OberflaechenThema::NachtAlu);
                })
                .wgpu()
                .build_ui_state(
                    |ui, (e, g): &mut (KompEinstellung, Arc<Geteilt>)| {
                        let ganz = ui.ctx().content_rect();
                        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(ganz));
                        ui.set_clip_rect(ganz);
                        kompressor::fenster(&mut ui, e, &Umfeld { plugin_id: "proto-komp", geteilt: Some(g), sidechain_gewaehlt: false, umgangen: false });
                    },
                    (komp_e, g),
                );
            for _ in 0..55 {
                hh.state().1.anzeige.bloecke.fetch_add(1, Ordering::Relaxed);
                hh.step();
            }
            hh.render().unwrap().save(&datei).unwrap();
        }
        andere => panic!("unbekannte Prototyp-Szene: {andere}"),
    }
    eprintln!("gespeichert: {}", datei.display());
}
