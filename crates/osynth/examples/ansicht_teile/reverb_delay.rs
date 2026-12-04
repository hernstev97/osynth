//! Echte wgpu-Screenshots für Auftrag 0303 (OSY-124 Raumhall & OSY-125 Echo):
//! * `reverb-plate-inline-nacht` / `reverb-plate-inline-hell`  – Warm-Creme Platte + Tape Echo inline im Rack (`D`)
//! * `reverb-hall-inline-nacht`  / `reverb-hall-inline-hell`   – Konzertsaal/Shimmer + Freq-Shift Echo inline im Rack (`D`)
//! * `reverb-plate-popout-nacht`                               – Warm-Creme 1:1-Plattenfront Popout (900×520)
//! * `reverb-hall-popout-nacht`  / `reverb-hall-popout-hell`   – Digital A-Linie Saal/Shimmer Popout (900×520)
//! * `delay-tape-popout-nacht`   / `delay-tape-popout-hell`    – Echo Tape/Ping-Pong Popout (900×520)
//! * `delay-freqshift-popout-nacht`                            – Echo Hilbert Freq-Shift Popout (900×520)
//! * `reverb-preset-menue-popout-nacht`                        – Warm-Creme Platte Popout mit offenem 2-Spalten-Preset-Browser
//! * `delay-preset-menue-popout-hell`                          – Echo Popout (Alu-Hell) mit offenem 2-Spalten-Preset-Browser
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::eigen::{self, Umfeld, delay, reverb};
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
        "reverb-plate-inline-nacht"
            | "reverb-plate-inline-hell"
            | "reverb-hall-inline-nacht"
            | "reverb-hall-inline-hell"
            | "reverb-plate-popout-nacht"
            | "reverb-hall-popout-nacht"
            | "reverb-hall-popout-hell"
            | "delay-tape-popout-nacht"
            | "delay-tape-popout-hell"
            | "delay-freqshift-popout-nacht"
            | "reverb-preset-menue-popout-nacht"
            | "delay-preset-menue-popout-hell"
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

fn reverb_fuettern(e: &ReverbEinstellung) -> Arc<Geteilt> {
    let eg = EigenGeraet::Reverb(Box::new(e.clone()));
    let t = Geteilt::neu(&eg);
    let sr = 48_000.0;
    let n = 256usize;
    let mut inst = Instanz::neu(t.clone(), sr, n);
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    for blk in 0..40usize {
        for k in 0..n {
            let ph = (blk * n + k) as f32 / sr as f32;
            let amp = if blk < 18 { 0.55 } else { 0.25 };
            l[k] = (TAU * 330.0 * ph).sin() * amp + (TAU * 990.0 * ph).sin() * amp * 0.3;
            r[k] = (TAU * 331.5 * ph).sin() * amp + (TAU * 1320.0 * ph).sin() * amp * 0.25;
        }
        inst.transport(124.0, true, (blk * n) as f64 / sr * (124.0 / 60.0));
        inst.prozess(&mut l, &mut r, None);
    }
    // Letzten Spitzenwert so setzen, dass VU-Nadel & Wet-Meter beim Screenshot lebendig ausschlagen
    t.anzeige.reverb.wet_spitze[0].setzen(0.56);
    t.anzeige.reverb.wet_spitze[1].setzen(0.52);
    t.anzeige.reverb.ducking_db.setzen(4.2);
    t.anzeige.reverb.aktiv.store(false, Ordering::Relaxed);
    t.anzeige.bloecke.fetch_add(1, Ordering::Relaxed);
    t
}

fn delay_fuettern(e: &DelayEinstellung) -> Arc<Geteilt> {
    let eg = EigenGeraet::Delay(Box::new(e.clone()));
    let t = Geteilt::neu(&eg);
    let sr = 48_000.0;
    let n = 256usize;
    let mut inst = Instanz::neu(t.clone(), sr, n);
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    for blk in 0..48usize {
        for k in 0..n {
            let ph = (blk * n + k) as f32 / sr as f32;
            let amp = if blk < 12 { 0.55 } else { 0.0 };
            l[k] = (TAU * 440.0 * ph).sin() * amp;
            r[k] = (TAU * 440.0 * ph).sin() * amp;
        }
        inst.transport(124.0, true, (blk * n) as f64 / sr * (124.0 / 60.0));
        inst.prozess(&mut l, &mut r, None);
    }
    t.anzeige.delay.wet_spitze[0].setzen(0.58);
    t.anzeige.delay.wet_spitze[1].setzen(0.49);
    t.anzeige.delay.ducking_db.setzen(3.6);
    t.anzeige.delay.aktiv.store(false, Ordering::Relaxed);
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
        "reverb-plate-inline-nacht"
        | "reverb-plate-inline-hell"
        | "reverb-hall-inline-nacht"
        | "reverb-hall-inline-hell" => {
            let thema = if szene.ends_with("-hell") { OberflaechenThema::AluHell } else { OberflaechenThema::NachtAlu };
            let ist_plate = szene.starts_with("reverb-plate");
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

            let rev_preset = if ist_plate {
                reverb_werks_preset("Platte · Studio Vocal Gold").unwrap()
            } else {
                reverb_werks_preset("Saal · Vintage 80s Arena").unwrap()
            };
            let del_preset = if ist_plate {
                delay_werks_preset("Tape · Warmes Band-Echo").unwrap()
            } else {
                delay_werks_preset("Freq-Shift · Aufwärts-Spirale +35 Hz").unwrap()
            };
            let g_rev = reverb_fuettern(&rev_preset);
            let g_del = delay_fuettern(&del_preset);
            let (rev_id, del_id): (String, String);
            {
                let p = &mut hh.state_mut().sitzung_mut().projekt;
                let idx = p.spuren.iter().position(|s| s.name == "Bass").unwrap_or(0);
                let sp = &mut p.spuren[idx];
                sp.kanal.geraete.clear();
                let pr = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Reverb);
                pr.eigen = Some(EigenGeraet::Reverb(Box::new(rev_preset)));
                rev_id = pr.id.clone();
                let pd = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Delay);
                pd.eigen = Some(EigenGeraet::Delay(Box::new(del_preset)));
                del_id = pd.id.clone();
            }
            eigen::anzeige_vorgeben(&hh.ctx, &rev_id, g_rev.clone());
            eigen::anzeige_vorgeben(&hh.ctx, &del_id, g_del.clone());
            for _ in 0..3 {
                hh.step();
            }
            if thema == OberflaechenThema::AluHell {
                thema_umschalten_hell(&mut hh);
            }
            // Live-Spitzenwerte frisch setzen unmittelbar vor dem finalen Render-Frame
            g_rev.anzeige.reverb.wet_spitze[0].setzen(0.58);
            g_rev.anzeige.reverb.wet_spitze[1].setzen(0.54);
            g_del.anzeige.delay.wet_spitze[0].setzen(0.60);
            g_del.anzeige.delay.wet_spitze[1].setzen(0.50);
            hh.step();
            hh.render().unwrap().save(&datei).unwrap();
        }
        "reverb-plate-popout-nacht"
        | "reverb-hall-popout-nacht"
        | "reverb-hall-popout-hell"
        | "reverb-preset-menue-popout-nacht" => {
            let thema = if szene.ends_with("-hell") { OberflaechenThema::AluHell } else { OberflaechenThema::NachtAlu };
            let ist_menue = szene == "reverb-preset-menue-popout-nacht";
            let preset = if szene.starts_with("reverb-plate") || ist_menue {
                reverb_werks_preset("Platte · Studio Vocal Gold").unwrap()
            } else {
                reverb_werks_preset("Shimmer · Engelschor +12").unwrap()
            };
            let g = reverb_fuettern(&preset);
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
                    |ui, (e, g): &mut (ReverbEinstellung, Arc<Geteilt>)| {
                        let ganz = ui.ctx().content_rect();
                        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(ganz));
                        kind.set_clip_rect(ganz);
                        reverb::fenster(
                            &mut kind,
                            e,
                            &Umfeld { plugin_id: "ansicht-reverb", geteilt: Some(g), sidechain_gewaehlt: true, umgangen: false },
                        );
                    },
                    (preset, g.clone()),
                );
            for _ in 0..4 {
                hh.step();
            }
            if ist_menue {
                let combo = hh.get_by_label("Raumhall Preset: Studio Vocal Gold").rect().center();
                klick_pos(&mut hh, combo);
                let kat = hh.get_by_label("Große Säle (6)").rect().center();
                hh.event(Event::PointerMoved(kat));
                hh.run_steps(2);
            }
            g.anzeige.reverb.wet_spitze[0].setzen(0.62);
            g.anzeige.reverb.wet_spitze[1].setzen(0.58);
            g.anzeige.reverb.ducking_db.setzen(4.8);
            hh.step();
            hh.render().unwrap().save(&datei).unwrap();
        }
        "delay-tape-popout-nacht"
        | "delay-tape-popout-hell"
        | "delay-freqshift-popout-nacht"
        | "delay-preset-menue-popout-hell" => {
            let thema = if szene.ends_with("-hell") { OberflaechenThema::AluHell } else { OberflaechenThema::NachtAlu };
            let ist_menue = szene == "delay-preset-menue-popout-hell";
            let preset = if szene.starts_with("delay-freqshift") {
                delay_werks_preset("Freq-Shift · Aufwärts-Spirale +35 Hz").unwrap()
            } else {
                delay_werks_preset("Tape · Warmes Band-Echo").unwrap()
            };
            let g = delay_fuettern(&preset);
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
                    |ui, (e, g): &mut (DelayEinstellung, Arc<Geteilt>)| {
                        let ganz = ui.ctx().content_rect();
                        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(ganz));
                        kind.set_clip_rect(ganz);
                        delay::fenster(
                            &mut kind,
                            e,
                            &Umfeld { plugin_id: "ansicht-delay", geteilt: Some(g), sidechain_gewaehlt: true, umgangen: false },
                        );
                    },
                    (preset, g.clone()),
                );
            for _ in 0..4 {
                hh.step();
            }
            if ist_menue {
                let combo = hh.get_by_label("Echo Preset: Warmes Band-Echo").rect().center();
                klick_pos(&mut hh, combo);
                let kat = hh.get_by_label("Freq-Shift & Kreativ (5)").rect().center();
                hh.event(Event::PointerMoved(kat));
                hh.run_steps(2);
            }
            g.anzeige.delay.wet_spitze[0].setzen(0.64);
            g.anzeige.delay.wet_spitze[1].setzen(0.55);
            g.anzeige.delay.ducking_db.setzen(4.2);
            hh.step();
            hh.render().unwrap().save(&datei).unwrap();
        }
        _ => {}
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}
