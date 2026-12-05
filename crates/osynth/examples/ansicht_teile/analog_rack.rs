//! Echte wgpu-Screenshots für Auftrag 0310 (Kompressor OSY-72 + Opto-2A OSY-231 + Passiv-EQ 1A OSY-232):
//! * `analog-rack-inline-nacht`       – Gemischtes Hybrid-Rack inline (Passiv-EQ 1A + Opto-2A + Kompressor) in `Nacht-Alu`
//! * `analog-rack-inline-hell`        – Gemischtes Hybrid-Rack inline in `Alu-Hell`
//! * `opto2a-popout-nacht`            – OSYNTH Opto-2A Detail-Popout (`780×356`) mit live schwingendem Glas-VU (`Nacht-Alu`)
//! * `opto2a-popout-hell`             – OSYNTH Opto-2A Detail-Popout in `Alu-Hell`
//! * `opto2a-popout-preset-nacht`     – OSYNTH Opto-2A Detail-Popout mit offenem 2-Spalten-Preset-Browser (`Nacht-Alu`)
//! * `passiv-eq1a-popout-nacht`       – OSYNTH Passiv-EQ 1A Detail-Popout (`860×368`) im 60-Hz-Trick (`Nacht-Alu`)
//! * `passiv-eq1a-popout-hell`        – OSYNTH Passiv-EQ 1A Detail-Popout in `Alu-Hell`
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::eigen::{self, Umfeld, opto2a, passiv_eq1a};
use osynth::theme::{self, OberflaechenThema};
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::opto2a::{Opto2aEinstellung, opto2a_werks_preset};
use osynth_modell::passiv_eq1a::{PassivEq1aEinstellung, passiv_eq1a_werks_preset};
use osynth_modell::*;
use std::f64::consts::TAU;
use std::path::Path;
use std::sync::Arc;

pub fn dabei(szene: &str) -> bool {
    matches!(
        szene,
        "analog-rack-inline-nacht"
            | "analog-rack-inline-hell"
            | "opto2a-popout-nacht"
            | "opto2a-popout-hell"
            | "opto2a-popout-preset-nacht"
            | "passiv-eq1a-popout-nacht"
            | "passiv-eq1a-popout-hell"
    )
}

fn klick_pos<T>(h: &mut Harness<'_, T>, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.step();
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

fn thema_umschalten_hell(hh: &mut Harness<'static, App>) {
    let ctx = hh.ctx.clone();
    hh.state_mut().thema_setzen(&ctx, OberflaechenThema::AluHell);
    for _ in 0..4 {
        hh.step();
    }
}

fn dsp_fuettern(eg: &EigenGeraet) -> Arc<Geteilt> {
    let t = Geteilt::neu(eg);
    let sr = 48_000.0;
    let block = 256usize;
    let mut inst = Instanz::neu(t.clone(), sr, block);
    let mut l = vec![0.0f32; block];
    let mut r = vec![0.0f32; block];
    for blk in 0..80 {
        for i in 0..block {
            let s = (blk * block + i) as f64 / sr;
            let sig = 0.42 * (TAU * 110.0 * s).sin() + 0.22 * (TAU * 880.0 * s).sin() + 0.12 * (TAU * 3200.0 * s).sin();
            l[i] = sig as f32;
            r[i] = (sig * 0.92) as f32;
        }
        inst.prozess(&mut l, &mut r, None);
    }
    t
}

pub fn bild(aus: &Path, b: f32, h: f32, ppp: f32, szene: &str) {
    let datei = aus.join(format!("{szene}.png"));
    match szene {
        "analog-rack-inline-nacht" | "analog-rack-inline-hell" => {
            let hell = szene.ends_with("-hell");
            let thema = if hell { OberflaechenThema::AluHell } else { OberflaechenThema::NachtAlu };
            theme::thema_setzen_ohne_ctx(thema);
            let app = App::aufbauen(&egui::Context::default(), None, Start::Demo(Some("geraete".into())));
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

            let pe_preset = passiv_eq1a_werks_preset("Kick · Klassik-Trick 60 Hz").unwrap();
            let op_preset = opto2a_werks_preset("Vocals · Pop Lead Präsenz").unwrap();
            let komp_e = KompEinstellung { typ: KompTyp::VintageFet, schwelle_db: -18.0, ratio: 4.0, ..Default::default() };

            let g_pe = dsp_fuettern(&EigenGeraet::PassivEq1a(Box::new(pe_preset.clone())));
            let g_op = dsp_fuettern(&EigenGeraet::Opto2a(Box::new(op_preset.clone())));
            let g_ko = dsp_fuettern(&EigenGeraet::Kompressor(komp_e.clone()));

            let (pe_id, op_id, ko_id);
            {
                let p = &mut hh.state_mut().sitzung_mut().projekt;
                for sp in &mut p.spuren {
                    sp.kanal.geraete.retain(|g| g.eigen.is_some());
                }
                let idx = p.spuren.iter().position(|s| s.name == "Bass").unwrap_or(0);
                let sp = &mut p.spuren[idx];
                sp.kanal.geraete.clear();
                let p1 = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::PassivEq1a);
                p1.eigen = Some(EigenGeraet::PassivEq1a(Box::new(pe_preset)));
                pe_id = p1.id.clone();

                let p2 = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Opto2a);
                p2.eigen = Some(EigenGeraet::Opto2a(Box::new(op_preset)));
                op_id = p2.id.clone();

                let p3 = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
                p3.eigen = Some(EigenGeraet::Kompressor(komp_e));
                ko_id = p3.id.clone();
            }
            eigen::anzeige_vorgeben(&hh.ctx, &pe_id, g_pe);
            eigen::anzeige_vorgeben(&hh.ctx, &op_id, g_op);
            eigen::anzeige_vorgeben(&hh.ctx, &ko_id, g_ko);
            for _ in 0..8 {
                hh.step();
            }
            if hell {
                thema_umschalten_hell(&mut hh);
            }
            hh.step();
            hh.render().unwrap().save(&datei).unwrap();
        }
        "opto2a-popout-nacht" | "opto2a-popout-hell" | "opto2a-popout-preset-nacht" => {
            let hell = szene.ends_with("-hell");
            let thema = if hell { OberflaechenThema::AluHell } else { OberflaechenThema::NachtAlu };
            let preset = opto2a_werks_preset("Vocals · Pop Lead Präsenz").unwrap();
            let g = dsp_fuettern(&EigenGeraet::Opto2a(Box::new(preset.clone())));
            theme::thema_setzen_ohne_ctx(thema);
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
                .build_ui_state(
                    |ui, (e, g): &mut (Opto2aEinstellung, Arc<Geteilt>)| {
                        let ganz = ui.ctx().content_rect();
                        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(ganz));
                        kind.set_clip_rect(ganz);
                        opto2a::fenster(
                            &mut kind,
                            e,
                            &Umfeld { plugin_id: "ansicht-opto2a", geteilt: Some(g), sidechain_gewaehlt: false, umgangen: false },
                        );
                    },
                    (preset, g),
                );
            for _ in 0..10 {
                hh.step();
            }
            if szene == "opto2a-popout-preset-nacht" {
                let combo = hh.get_by_label("Opto-2A Preset: Pop Lead Präsenz").rect().center();
                klick_pos(&mut hh, combo);
                let kat = hh.get_by_label("Bass (5)").rect().center();
                hh.event(Event::PointerMoved(kat));
                hh.run_steps(2);
            }
            hh.step();
            hh.render().unwrap().save(&datei).unwrap();
        }
        "passiv-eq1a-popout-nacht" | "passiv-eq1a-popout-hell" => {
            let hell = szene.ends_with("-hell");
            let thema = if hell { OberflaechenThema::AluHell } else { OberflaechenThema::NachtAlu };
            let preset = passiv_eq1a_werks_preset("Kick · Klassik-Trick 60 Hz").unwrap();
            let g = dsp_fuettern(&EigenGeraet::PassivEq1a(Box::new(preset.clone())));
            theme::thema_setzen_ohne_ctx(thema);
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
                .build_ui_state(
                    |ui, (e, g): &mut (PassivEq1aEinstellung, Arc<Geteilt>)| {
                        let ganz = ui.ctx().content_rect();
                        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(ganz));
                        kind.set_clip_rect(ganz);
                        passiv_eq1a::fenster(
                            &mut kind,
                            e,
                            &Umfeld { plugin_id: "ansicht-passiv-eq1a", geteilt: Some(g), sidechain_gewaehlt: false, umgangen: false },
                        );
                    },
                    (preset, g),
                );
            for _ in 0..8 {
                hh.step();
            }
            hh.step();
            hh.render().unwrap().save(&datei).unwrap();
        }
        _ => {}
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}
