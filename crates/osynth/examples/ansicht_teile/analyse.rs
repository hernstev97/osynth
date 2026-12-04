//! Echte wgpu-Screenshots für Auftrag 0307 (OSY-111 **OSYNTH Analyse**):
//! * `analyse-inline-breit-nacht`             – Inline im Geräte-Rack (`Breit` 600 px, `S | B | XL` im Header, Nacht-Alu)
//! * `analyse-inline-extrabreit-hell`         – Inline im Geräte-Rack (`Extra-Breit` 880 px, Abhör-Warn-LED aktiv, Alu-Hell)
//! * `analyse-popout-midside-nacht`           – Popout (`960×580`) Dan-Worrall Mid/Side (`Side > Mid` Rot-Zone + Cursor-Delta + Raute)
//! * `analyse-popout-gonio-raute-polar-nacht` – Popout (`960×580`) Stereo-Raute + Polar Halbkreis nebeneinander
//! * `analyse-popout-2x2-nacht`               – Popout (`960×580`) 2×2 Studio-Cockpit (Spektrum, Raute, Loudness R128, Tempo-Sync Scope)
//! * `analyse-popout-2x2-hell`                – Popout (`960×580`) 2×2 Studio-Cockpit in `Alu-Hell` mit Mono-Abhör-Warnung
//! * `analyse-popout-spektro-preset-nacht`    – Popout (`960×580`) Spektrogramm + Loudness + Scope mit offenem 2-Spalten-Preset-Browser
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::eigen::{self, Umfeld, analyse};
use osynth::theme::{self, OberflaechenThema};
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::analyse::{
    AnalyseAbhoeren, AnalyseEinstellung, AnalyseLayout, AnalyseModul, AnalyseRackBreite,
    GoniometerModus, LautheitZiel, OszilloskopModus, OszilloskopTeilung, analyse_werks_preset,
};
use osynth_modell::*;
use std::f64::consts::TAU;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

pub fn dabei(szene: &str) -> bool {
    matches!(
        szene,
        "analyse-inline-breit-nacht"
            | "analyse-inline-extrabreit-hell"
            | "analyse-popout-midside-nacht"
            | "analyse-popout-gonio-raute-polar-nacht"
            | "analyse-popout-2x2-nacht"
            | "analyse-popout-2x2-hell"
            | "analyse-popout-spektro-preset-nacht"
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

/// Füttert eine echte `osynth_geraete::Instanz` von `OSYNTH Analyse` mit einem realistischen
/// 128-BPM-EDM-Master-Signal (Mono-Kick + Sub, warme Mid-Akkorde, breite Stereo-Supersaw mit
/// bewusster `Side > Mid`-Zone um 2,8…4,8 kHz und 16tel-Hi-Hats), damit alle 5 Analyse-Module
/// authentische, physikalisch echte Messdaten anzeigen.
fn analyse_fuettern(e: &AnalyseEinstellung) -> Arc<Geteilt> {
    let eg = EigenGeraet::Analyse(Box::new(e.clone()));
    let t = Geteilt::neu(&eg);
    let sr = 48_000.0;
    let bpm = 128.0;
    let block = 512usize;
    let mut inst = Instanz::neu(t.clone(), sr, block);
    let mut l = vec![0.0f32; block];
    let mut r = vec![0.0f32; block];

    let beat_s = 60.0 / bpm;
    let mut rng = 0x5EED_CAFE_1234_5678u64;
    let mut weiss = || -> f64 {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let u = ((rng >> 33) as f64) / (1u64 << 31) as f64;
        u * 2.0 - 1.0
    };

    // 22 Sekunden rechnen (~2060 Blöcke) → füllt FFT-Ringpuffer, 60-s-Loudness-Verlauf (inkl. echter LRA) & 100 % Spektrogramm!
    let gesamt_bloecke = 2060usize;
    let mut s_idx = 0usize;
    for blk in 0..gesamt_bloecke {
        let block_t = (blk * block) as f64 / sr;
        let schlag = block_t * (bpm / 60.0);
        inst.transport(bpm, true, schlag);

        // Dynamische Lautstärkekurve über 22 s (Break → Build → Drop) für lebendigen Loudness-Verlauf & LRA (~4–6 LU)
        let dyn_env = if block_t < 7.0 {
            0.38 + 0.14 * (block_t * 0.8).sin()
        } else if block_t < 13.0 {
            0.48 + (block_t - 7.0) / 6.0 * 0.42
        } else {
            0.84 + 0.12 * (block_t * 1.4).sin()
        };
        for i in 0..block {
            let time = s_idx as f64 / sr;
            let beat_pos = (time / beat_s).fract();
            let sub16_pos = (time / (beat_s * 0.25)).fract();

            // 1. Punchy 128-BPM EDM Kick + Sub-Bass (rein Mono in Mid!)
            let kick_env = (-beat_pos * 10.5).exp();
            let kick_freq = 48.0 + 135.0 * (-beat_pos * 28.0).exp();
            let kick = (TAU * kick_freq * beat_pos * beat_s).sin() * 0.44 * kick_env * (0.45 + 0.55 * dyn_env);
            let sub = (TAU * 55.0 * time).sin() * 0.18 * (1.0 - 0.50 * kick_env) * dyn_env;

            // 2. Warme Mid-Akkorde (110, 220, 330, 550, 880 Hz)
            let mid_synth = ((TAU * 110.0 * time).sin() * 0.13
                + (TAU * 220.0 * time).sin() * 0.14
                + (TAU * 330.0 * time).sin() * 0.11
                + (TAU * 554.37 * time).sin() * 0.08
                + (TAU * 880.0 * time).sin() * 0.06)
                * dyn_env;

            // 3. Breite Stereo-Supersaw (breit in der EDM-Raute + bewusste Side > Mid Zone um 2,4…4,2 kHz!)
            let side_pad = ((TAU * 370.0 * time).cos() * 0.13
                + (TAU * 740.0 * time).sin() * 0.12
                + (TAU * 2450.0 * time).sin() * 0.14
                + (TAU * 3180.0 * time).sin() * 0.17
                + (TAU * 4120.0 * time).sin() * 0.12
                + (TAU * 1380.0 * time).sin() * 0.09)
                * (0.72 + 0.28 * (TAU * 0.9 * time).sin())
                * dyn_env;

            // 4. 16tel-Hi-Hat & Air (7…14 kHz, leicht stereo-versetzt)
            let hat_env = (-sub16_pos * 24.0).exp() * if (s_idx / 4000) % 2 == 0 { 0.14 } else { 0.08 };
            let hat_m = ((TAU * 8800.0 * time).sin() + 0.6 * (TAU * 11800.0 * time).sin() + 0.4 * weiss()) * 0.24 * hat_env;
            let hat_s = ((TAU * 9400.0 * time).cos() + 0.5 * weiss()) * 0.22 * hat_env;

            let m = (kick + sub + mid_synth + hat_m).clamp(-0.78, 0.78);
            let s = (side_pad + hat_s).clamp(-0.56, 0.56);
            // Sauber unter -0,5 dBTP bleiben, damit True Peak realistisch um -0,8 dBTP liegt
            l[i] = ((m + s) * 0.78).clamp(-0.88, 0.88) as f32;
            r[i] = ((m - s) * 0.78).clamp(-0.88, 0.88) as f32;
            s_idx += 1;
        }
        inst.prozess(&mut l, &mut r, None);
    }

    // Für deterministische, ruhige Einzelbild-Screenshots Signal-Flag aus (hält alle Daten im Ringpuffer!)
    t.anzeige.analyse.signal_aktiv.store(false, Ordering::Relaxed);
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
        "analyse-inline-breit-nacht" | "analyse-inline-extrabreit-hell" => {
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

            let mut preset = if hell {
                let mut e = analyse_werks_preset("Master · Master Check").unwrap();
                e.rack_breite = AnalyseRackBreite::ExtraBreit;
                e.abhoeren = AnalyseAbhoeren::Side;
                e
            } else {
                let mut e = analyse_werks_preset("Phase · Dan-Worrall Mono-Prüfung").unwrap();
                e.rack_breite = AnalyseRackBreite::Breit;
                e
            };
            preset.lautheit_ziel = LautheitZiel::Club9;
            let g_ana = analyse_fuettern(&preset);

            let ana_id: String;
            {
                let p = &mut hh.state_mut().sitzung_mut().projekt;
                for sp in &mut p.spuren {
                    sp.kanal.geraete.retain(|g| g.eigen.is_some());
                }
                let idx = p.spuren.iter().position(|s| s.name == "Bass").unwrap_or(0);
                let sp = &mut p.spuren[idx];
                sp.kanal.geraete.clear();
                // OSYNTH Analyse an Position 01, damit der gesamte Rack-Header inkl. `S | B | XL` & Warn-LED voll sichtbar ist
                let pa = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Analyse);
                pa.eigen = Some(EigenGeraet::Analyse(Box::new(preset)));
                ana_id = pa.id.clone();
                let _ = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
            }
            eigen::anzeige_vorgeben(&hh.ctx, &ana_id, g_ana.clone());
            for _ in 0..4 {
                hh.step();
            }
            if hell {
                thema_umschalten_hell(&mut hh);
            }
            hh.step();
            hh.render().unwrap().save(&datei).unwrap();
        }
        "analyse-popout-midside-nacht"
        | "analyse-popout-gonio-raute-polar-nacht"
        | "analyse-popout-2x2-nacht"
        | "analyse-popout-2x2-hell"
        | "analyse-popout-spektro-preset-nacht" => {
            let hell = szene.ends_with("-hell");
            let thema = if hell { OberflaechenThema::AluHell } else { OberflaechenThema::NachtAlu };
            let mut preset = match szene {
                "analyse-popout-midside-nacht" => analyse_werks_preset("Phase · Dan-Worrall Mono-Prüfung").unwrap(),
                "analyse-popout-gonio-raute-polar-nacht" => analyse_werks_preset("Phase · Stereo-Raute + Polar").unwrap(),
                "analyse-popout-2x2-nacht" => {
                    let mut e = analyse_werks_preset("Master · Master Check").unwrap();
                    e.lautheit_ziel = LautheitZiel::Club9;
                    e.oszi_modus = OszilloskopModus::TempoSync;
                    e.oszi_teilung = OszilloskopTeilung::Viertel;
                    e
                }
                "analyse-popout-2x2-hell" => {
                    let mut e = analyse_werks_preset("Master · Master Check").unwrap();
                    e.lautheit_ziel = LautheitZiel::Streaming14;
                    e.abhoeren = AnalyseAbhoeren::Mono;
                    e
                }
                _ => {
                    let mut e = analyse_werks_preset("Master · Studio Cockpit (1+2)").unwrap();
                    e.layout = AnalyseLayout::HauptUndZwei;
                    e.slots = [
                        AnalyseModul::Spektrogramm,
                        AnalyseModul::Lautheit,
                        AnalyseModul::Oszilloskop,
                        AnalyseModul::Goniometer,
                    ];
                    e.slot_goniometer[3] = GoniometerModus::Halbkreis;
                    e.lautheit_ziel = LautheitZiel::Club9;
                    e
                }
            };
            let g = analyse_fuettern(&preset);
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
                    |ui, (e, g): &mut (AnalyseEinstellung, Arc<Geteilt>)| {
                        let ganz = ui.ctx().content_rect();
                        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(ganz));
                        kind.set_clip_rect(ganz);
                        analyse::fenster(
                            &mut kind,
                            e,
                            &Umfeld { plugin_id: "ansicht-analyse", geteilt: Some(g), sidechain_gewaehlt: false, umgangen: false },
                        );
                    },
                    (preset.clone(), g.clone()),
                );
            for _ in 0..4 {
                hh.step();
            }

            if szene == "analyse-popout-midside-nacht" {
                // Maus über ~3,1 kHz im Spektrum positionieren, damit Fadenkreuz + Hz / Note+Cent / Delta sichtbar sind!
                let feld = hh.get_by_label("Spektrum Anzeige").rect();
                let t_3k = (3180.0f32 / 20.0).ln() / (20_000.0f32 / 20.0).ln();
                let hover_pos = Pos2::new(feld.left() + feld.width() * t_3k, feld.center().y - 20.0);
                hh.event(Event::PointerMoved(hover_pos));
                hh.run_steps(2);
            } else if szene == "analyse-popout-spektro-preset-nacht" {
                let combo = hh.get_by_label("Analyse Preset: Studio Cockpit (1+2)").rect().center();
                klick_pos(&mut hh, combo);
                let kat = hh.get_by_label("Mono & Phase (3)").rect().center();
                hh.event(Event::PointerMoved(kat));
                hh.run_steps(2);
            }

            let _ = &mut preset;
            hh.step();
            hh.render().unwrap().save(&datei).unwrap();
        }
        _ => {}
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}
