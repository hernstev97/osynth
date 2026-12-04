//! Echte wgpu-Screenshots für Auftrag 0306 (OSY-139 Modulations-FX: Chorus, Flanger & Phaser):
//! * `mod-inline-nacht` / `mod-inline-hell`          – Alle 3 Modulations-FX inline im Rack (`D`)
//! * `chorus-popout-nacht` / `chorus-popout-hell`    – OSYNTH Chorus Popout (860×480, Juno-BBD / Solina Ensemble)
//! * `flanger-tzf-popout-nacht`                      – OSYNTH Flanger Through-Zero Popout (860×480)
//! * `flanger-jet-popout-hell`                       – OSYNTH Flanger Jet-BBD Popout in Alu-Hell (860×480)
//! * `phaser-barberpole-popout-nacht`                – OSYNTH Phaser Barberpole ↑ Popout (860×480)
//! * `phaser-preset-menue-popout-hell`               – OSYNTH Phaser Popout (Alu-Hell) mit offenem 2-Spalten-Preset-Browser
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::eigen::{self, Umfeld, chorus, flanger, phaser};
use osynth::theme::{self, OberflaechenThema};
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::*;
use std::f32::consts::TAU;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

pub fn dabei(szene: &str) -> bool {
    matches!(
        szene,
        "mod-inline-nacht"
            | "mod-inline-hell"
            | "chorus-popout-nacht"
            | "chorus-popout-hell"
            | "flanger-tzf-popout-nacht"
            | "flanger-jet-popout-hell"
            | "phaser-barberpole-popout-nacht"
            | "phaser-preset-menue-popout-hell"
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

fn chorus_fuettern(e: &ChorusEinstellung) -> Arc<Geteilt> {
    let eg = EigenGeraet::Chorus(Box::new(e.clone()));
    let t = Geteilt::neu(&eg);
    let sr = 48_000.0;
    let n = 256usize;
    let mut inst = Instanz::neu(t.clone(), sr, n);
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    for blk in 0..36usize {
        for k in 0..n {
            let ph = (blk * n + k) as f32 / sr as f32;
            l[k] = (TAU * 220.0 * ph).sin() * 0.45 + (TAU * 660.0 * ph).sin() * 0.20;
            r[k] = (TAU * 220.4 * ph).sin() * 0.42 + (TAU * 880.0 * ph).sin() * 0.18;
        }
        inst.transport(124.0, true, (blk * n) as f64 / sr * (124.0 / 60.0));
        inst.prozess(&mut l, &mut r, None);
    }
    t.anzeige.chorus.wet_spitze[0].setzen(0.62);
    t.anzeige.chorus.wet_spitze[1].setzen(0.58);
    t.anzeige.chorus.korrelation.setzen(0.46);
    t.anzeige.chorus.aktiv.store(false, Ordering::Relaxed);
    t.anzeige.bloecke.fetch_add(1, Ordering::Relaxed);
    t
}

fn flanger_fuettern(e: &FlangerEinstellung) -> Arc<Geteilt> {
    let eg = EigenGeraet::Flanger(Box::new(e.clone()));
    let t = Geteilt::neu(&eg);
    let sr = 48_000.0;
    let n = 256usize;
    let mut inst = Instanz::neu(t.clone(), sr, n);
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    for blk in 0..36usize {
        for k in 0..n {
            let ph = (blk * n + k) as f32 / sr as f32;
            l[k] = (TAU * 260.0 * ph).sin() * 0.45 + (TAU * 1040.0 * ph).sin() * 0.22;
            r[k] = l[k];
        }
        inst.transport(124.0, true, (blk * n) as f64 / sr * (124.0 / 60.0));
        inst.prozess(&mut l, &mut r, None);
    }
    t.anzeige.flanger.wet_spitze[0].setzen(0.60);
    t.anzeige.flanger.wet_spitze[1].setzen(0.54);
    if e.modus == FlangerModus::ThroughZero {
        // Zeigt das Durchqueren nahe Δt = 0 ms anschaulich auf der TZF-Skala
        t.anzeige.flanger.delay_ms[0].setzen(0.35);
        t.anzeige.flanger.delay_ms[1].setzen(-0.28);
    }
    t.anzeige.flanger.aktiv.store(false, Ordering::Relaxed);
    t.anzeige.bloecke.fetch_add(1, Ordering::Relaxed);
    t
}

fn phaser_fuettern(e: &PhaserEinstellung) -> Arc<Geteilt> {
    let eg = EigenGeraet::Phaser(Box::new(e.clone()));
    let t = Geteilt::neu(&eg);
    let sr = 48_000.0;
    let n = 256usize;
    let mut inst = Instanz::neu(t.clone(), sr, n);
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    for blk in 0..36usize {
        for k in 0..n {
            let ph = (blk * n + k) as f32 / sr as f32;
            l[k] = (TAU * 330.0 * ph).sin() * 0.44 + (TAU * 1320.0 * ph).sin() * 0.20;
            r[k] = (TAU * 331.0 * ph).sin() * 0.44 + (TAU * 990.0 * ph).sin() * 0.18;
        }
        inst.transport(124.0, true, (blk * n) as f64 / sr * (124.0 / 60.0));
        inst.prozess(&mut l, &mut r, None);
    }
    t.anzeige.phaser.wet_spitze[0].setzen(0.64);
    t.anzeige.phaser.wet_spitze[1].setzen(0.56);
    t.anzeige.phaser.aktiv.store(false, Ordering::Relaxed);
    t.anzeige.bloecke.fetch_add(1, Ordering::Relaxed);
    t
}

fn thema_umschalten_hell(hh: &mut Harness<'static, App>) {
    let ctx = hh.ctx.clone();
    hh.state_mut().thema_setzen(&ctx, OberflaechenThema::AluHell);
    for _ in 0..4 {
        hh.step();
    }
}

pub fn bild(aus: &Path, b: f32, h: f32, ppp: f32, szene: &str) {
    let datei = aus.join(format!("{szene}.png"));
    match szene {
        "mod-inline-nacht" | "mod-inline-hell" => {
            let thema = if szene.ends_with("-hell") { OberflaechenThema::AluHell } else { OberflaechenThema::NachtAlu };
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

            let ch_preset = chorus_werks_preset("Vintage · Juno-60 Modus II").unwrap();
            let fl_preset = flanger_werks_preset("TZF · Abbey Road Nullpunkt").unwrap();
            let ph_preset = phaser_werks_preset("Barberpole · Endlos Aufstieg ↑").unwrap();
            let g_ch = chorus_fuettern(&ch_preset);
            let g_fl = flanger_fuettern(&fl_preset);
            let g_ph = phaser_fuettern(&ph_preset);

            let (ch_id, fl_id, ph_id): (String, String, String);
            {
                let p = &mut hh.state_mut().sitzung_mut().projekt;
                // Fremde Plugins im Demo-Projekt entfernen, damit keine fehlenden-Worker-Toasts im Screenshot stören
                for sp in &mut p.spuren {
                    sp.kanal.geraete.retain(|g| g.eigen.is_some());
                }
                let idx = p.spuren.iter().position(|s| s.name == "Bass").unwrap_or(0);
                let sp = &mut p.spuren[idx];
                sp.kanal.geraete.clear();
                let pc = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Chorus);
                pc.eigen = Some(EigenGeraet::Chorus(Box::new(ch_preset)));
                ch_id = pc.id.clone();
                let pf = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Flanger);
                pf.eigen = Some(EigenGeraet::Flanger(Box::new(fl_preset)));
                fl_id = pf.id.clone();
                let pp = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Phaser);
                pp.eigen = Some(EigenGeraet::Phaser(Box::new(ph_preset)));
                ph_id = pp.id.clone();
            }
            eigen::anzeige_vorgeben(&hh.ctx, &ch_id, g_ch.clone());
            eigen::anzeige_vorgeben(&hh.ctx, &fl_id, g_fl.clone());
            eigen::anzeige_vorgeben(&hh.ctx, &ph_id, g_ph.clone());
            for _ in 0..3 {
                hh.step();
            }
            if thema == OberflaechenThema::AluHell {
                thema_umschalten_hell(&mut hh);
            }
            // Live-Spitzenwerte frisch vor dem finalen Render-Frame setzen
            g_ch.anzeige.chorus.wet_spitze[0].setzen(0.64);
            g_ch.anzeige.chorus.wet_spitze[1].setzen(0.58);
            g_fl.anzeige.flanger.wet_spitze[0].setzen(0.62);
            g_fl.anzeige.flanger.wet_spitze[1].setzen(0.56);
            g_ph.anzeige.phaser.wet_spitze[0].setzen(0.65);
            g_ph.anzeige.phaser.wet_spitze[1].setzen(0.59);
            hh.step();
            hh.render().unwrap().save(&datei).unwrap();
        }
        "chorus-popout-nacht" | "chorus-popout-hell" => {
            let thema = if szene.ends_with("-hell") { OberflaechenThema::AluHell } else { OberflaechenThema::NachtAlu };
            let preset = if szene.ends_with("-hell") {
                chorus_werks_preset("Synth · Solina Streicher").unwrap()
            } else {
                chorus_werks_preset("Vintage · Juno-60 Modus II").unwrap()
            };
            let g = chorus_fuettern(&preset);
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
                    |ui, (e, g): &mut (ChorusEinstellung, Arc<Geteilt>)| {
                        let ganz = ui.ctx().content_rect();
                        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(ganz));
                        kind.set_clip_rect(ganz);
                        chorus::fenster(
                            &mut kind,
                            e,
                            &Umfeld { plugin_id: "ansicht-chorus", geteilt: Some(g), sidechain_gewaehlt: false, umgangen: false },
                        );
                    },
                    (preset, g.clone()),
                );
            for _ in 0..4 {
                hh.step();
            }
            g.anzeige.chorus.wet_spitze[0].setzen(0.66);
            g.anzeige.chorus.wet_spitze[1].setzen(0.61);
            g.anzeige.chorus.korrelation.setzen(0.42);
            hh.step();
            hh.render().unwrap().save(&datei).unwrap();
        }
        "flanger-tzf-popout-nacht" | "flanger-jet-popout-hell" => {
            let thema = if szene.ends_with("-hell") { OberflaechenThema::AluHell } else { OberflaechenThema::NachtAlu };
            let preset = if szene.starts_with("flanger-jet") {
                flanger_werks_preset("Jet · BBD Druckwelle").unwrap()
            } else {
                flanger_werks_preset("TZF · Abbey Road Nullpunkt").unwrap()
            };
            let g = flanger_fuettern(&preset);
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
                    |ui, (e, g): &mut (FlangerEinstellung, Arc<Geteilt>)| {
                        let ganz = ui.ctx().content_rect();
                        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(ganz));
                        kind.set_clip_rect(ganz);
                        flanger::fenster(
                            &mut kind,
                            e,
                            &Umfeld { plugin_id: "ansicht-flanger", geteilt: Some(g), sidechain_gewaehlt: false, umgangen: false },
                        );
                    },
                    (preset, g.clone()),
                );
            for _ in 0..4 {
                hh.step();
            }
            g.anzeige.flanger.wet_spitze[0].setzen(0.64);
            g.anzeige.flanger.wet_spitze[1].setzen(0.57);
            hh.step();
            hh.render().unwrap().save(&datei).unwrap();
        }
        "phaser-barberpole-popout-nacht" | "phaser-preset-menue-popout-hell" => {
            let thema = if szene.ends_with("-hell") { OberflaechenThema::AluHell } else { OberflaechenThema::NachtAlu };
            let ist_menue = szene == "phaser-preset-menue-popout-hell";
            let preset = if ist_menue {
                phaser_werks_preset("Vintage · Phase 90 Klassik").unwrap()
            } else {
                phaser_werks_preset("Barberpole · Endlos Aufstieg ↑").unwrap()
            };
            let g = phaser_fuettern(&preset);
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
                    |ui, (e, g): &mut (PhaserEinstellung, Arc<Geteilt>)| {
                        let ganz = ui.ctx().content_rect();
                        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(ganz));
                        kind.set_clip_rect(ganz);
                        phaser::fenster(
                            &mut kind,
                            e,
                            &Umfeld { plugin_id: "ansicht-phaser", geteilt: Some(g), sidechain_gewaehlt: false, umgangen: false },
                        );
                    },
                    (preset, g.clone()),
                );
            for _ in 0..4 {
                hh.step();
            }
            if ist_menue {
                let combo = hh.get_by_label("Phaser Preset: Phase 90 Klassik").rect().center();
                klick_pos(&mut hh, combo);
                let kat = hh.get_by_label("Barberpole & Endlos (4)").rect().center();
                hh.event(Event::PointerMoved(kat));
                hh.run_steps(2);
            }
            g.anzeige.phaser.wet_spitze[0].setzen(0.65);
            g.anzeige.phaser.wet_spitze[1].setzen(0.58);
            hh.step();
            hh.render().unwrap().save(&datei).unwrap();
        }
        _ => {}
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}
