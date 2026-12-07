//! Echte wgpu-Screenshots für Auftrag 0315 (OSY-233 **OSYNTH Modular**, Welle 1):
//! * `modular-popout-nacht`  – Voll verkabeltes 2-Reihen-Eurorack (`East-Coast Bass`, `Nacht-Alu`, Live-Scope & Bezier-Kabel)
//! * `modular-popout-hell`   – Voll verkabeltes 2-Reihen-Eurorack (`Ambient Drone`, `Alu-Hell`, Live-Scope & Bezier-Kabel)
//! * `modular-browser-nacht` – Eurorack mit offenem kategorisiertem „+ Modul“-Browser (`Nacht-Alu`)
//! * `modular-inline-nacht`  – Kompakte Inline-Karte im Spur-Rack mit „Rack öffnen“ (`Nacht-Alu`)
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::eigen::{self, Umfeld, modular};
use osynth::theme::{self, OberflaechenThema};
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::modular::{ModularEinstellung, modular_werks_preset};
use osynth_modell::*;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

pub fn dabei(szene: &str) -> bool {
    matches!(
        szene,
        "modular-popout-nacht"
            | "modular-popout-hell"
            | "modular-browser-nacht"
            | "modular-inline-nacht"
    )
}

fn klick_pos<T>(h: &mut Harness<'_, T>, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.step();
    h.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.step();
    h.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(2);
}

/// Füttert eine echte `osynth_geraete::Instanz` von `OSYNTH Modular`, damit Mini-Scope,
/// Stereo-Out-Meter und Buchsen-Aktivitäts-LEDs authentische Live-Signale zeigen.
fn modular_fuettern(e: &ModularEinstellung, mit_midi: bool) -> Arc<Geteilt> {
    let eg = EigenGeraet::Modular(Box::new(e.clone()));
    let g = Geteilt::neu(&eg);
    g.anzeige.analyzer_an.store(true, Ordering::Relaxed);
    let mut inst = Instanz::neu(g.clone(), 48_000.0, 512);
    inst.transport(124.0, true, 0.0);
    if mit_midi {
        inst.midi([0x90, 48, 118]);
    }
    let mut l = vec![0.0f32; 512];
    let mut r = vec![0.0f32; 512];
    for _ in 0..36 {
        l.fill(0.0);
        r.fill(0.0);
        inst.prozess(&mut l, &mut r, None);
    }
    // Ruhiger Einzelbild-Screenshot: Ringpuffer, Meter & Aktivität bleiben stehen, 0-Hz-Idle greift
    g.anzeige.modular.signal_aktiv.store(false, Ordering::Relaxed);
    g
}

pub fn bild(aus: &Path, b: f32, h: f32, ppp: f32, szene: &str) {
    let datei = aus.join(format!("{szene}.png"));
    match szene {
        "modular-inline-nacht" => {
            theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
            let app = App::aufbauen(&egui::Context::default(), None, Start::Demo(Some("geraete".into())));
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
                .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
            osynth::geraete::plugin_liste_setzen(&hh.ctx, Vec::new());

            let preset = modular_werks_preset("East-Coast Bass").unwrap();
            let g_mod = modular_fuettern(&preset, true);
            let mod_id: String;
            {
                let p = &mut hh.state_mut().sitzung_mut().projekt;
                for sp in &mut p.spuren {
                    sp.kanal.geraete.retain(|g| g.eigen.is_some());
                }
                let idx = p.spuren.iter().position(|s| s.name == "Bass").unwrap_or(0);
                let sp = &mut p.spuren[idx];
                sp.kanal.geraete.clear();
                let pm = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Modular);
                pm.eigen = Some(EigenGeraet::Modular(Box::new(preset)));
                mod_id = pm.id.clone();
                let _ = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
                let _ = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Reverb);
            }
            eigen::anzeige_vorgeben(&hh.ctx, &mod_id, g_mod.clone());
            for _ in 0..4 {
                hh.step();
            }
            hh.render().unwrap().save(&datei).unwrap();
        }
        "modular-popout-nacht" | "modular-popout-hell" | "modular-browser-nacht" => {
            let hell = szene.ends_with("-hell");
            let thema = if hell { OberflaechenThema::AluHell } else { OberflaechenThema::NachtAlu };
            let (preset, mit_midi) = match szene {
                "modular-popout-hell" => (modular_werks_preset("Ambient Drone").unwrap(), false),
                "modular-browser-nacht" => (modular_werks_preset("Init Patch").unwrap(), true),
                _ => (modular_werks_preset("East-Coast Bass").unwrap(), true),
            };
            let g = modular_fuettern(&preset, mit_midi);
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
                    |ui, (e, g): &mut (ModularEinstellung, Arc<Geteilt>)| {
                        let ganz = ui.ctx().content_rect();
                        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(ganz));
                        kind.set_clip_rect(ganz);
                        modular::fenster(
                            &mut kind,
                            e,
                            &Umfeld {
                                plugin_id: "ansicht-modular",
                                geteilt: Some(g),
                                sidechain_gewaehlt: false,
                                umgangen: false,
                            },
                        );
                    },
                    (preset, g),
                );
            for _ in 0..4 {
                hh.step();
            }

            if szene == "modular-browser-nacht" {
                let btn = hh.get_by_label("Modul hinzufügen").rect().center();
                klick_pos(&mut hh, btn);
                hh.run_steps(2);
            }

            hh.step();
            hh.render().unwrap().save(&datei).unwrap();
        }
        _ => {}
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}
