//! Screenshots für Auftrag 0302 (OSY-112 LFO-Tool + OSY-225 Hide + OSY-130 Reverse + OSY-133 Pianoroll):
//! * `lfo-inline-nacht` / `lfo-inline-hell`     – LFO-Tool Inline im Geräte-Rack mit aktivem Trance-Gate-Preset
//! * `lfo-popout-nacht` / `lfo-popout-hell`     – LFO-Tool Popout-Fenster (880×500) mit Filter-Trance-Gate
//! * `workflow-hide-reverse`                    – Versteckte Spuren (H-Schalter) + Reverse-Clip (Wellenform, Inspektor, Audio-Editor)
//! * `workflow-pianoroll-split-mute`            – Pianoroll mit geteilten & stummgeschalteten Noten und Werkzeugleiste
use eframe::egui::{self, Event, Modifiers, PointerButton, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::eigen::{self, Umfeld, lfo};
use osynth::pianoroll::RollWerkzeug;
use osynth::theme::{self, OberflaechenThema};
use osynth::zustand::UntenReiter;
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::*;
use std::f32::consts::TAU;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

pub fn dabei(szene: &str) -> bool {
    matches!(
        szene,
        "lfo-inline-nacht"
            | "lfo-inline-hell"
            | "lfo-popout-nacht"
            | "lfo-popout-hell"
            | "workflow-hide-reverse"
            | "workflow-pianoroll-split-mute"
    )
}

fn lfo_fuettern(e: &LfoEinstellung) -> Arc<Geteilt> {
    let eg = EigenGeraet::LfoTool(Box::new(e.clone()));
    let t = Geteilt::neu(&eg);
    let sr = 48_000.0;
    let n = 256usize;
    let mut inst = Instanz::neu(t.clone(), sr, n);
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    // 14 Blöcke bei 128 BPM -> Playhead sichtbar im ersten Drittel der Kurve
    for blk in 0..14usize {
        for k in 0..n {
            let ph = (blk * n + k) as f32 / sr as f32;
            l[k] = (TAU * 220.0 * ph).sin() * 0.5;
            r[k] = (TAU * 220.0 * ph).sin() * 0.5;
        }
        let schlag = (blk * n) as f64 / sr * (128.0 / 60.0);
        inst.transport(128.0, true, schlag);
        inst.prozess(&mut l, &mut r, None);
    }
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

fn rampen_wav_schreiben(pfad: &Path, sekunden: f64, sr: u32) {
    let spec = hound::WavSpec { channels: 1, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(pfad, spec).unwrap();
    let n = (sekunden * sr as f64).round() as usize;
    for i in 0..n {
        let t = i as f32 / n as f32;
        // Starke Einschwing-Hüllkurve vorne (vorwärts: Decay; rückwärts: Reverse-Swell!)
        let env = (1.0 - t).powf(2.2);
        let s = (TAU * 180.0 * (i as f32 / sr as f32)).sin() * env * 0.85;
        w.write_sample(s).unwrap();
    }
    w.finalize().unwrap();
}

pub fn bild(aus: &Path, b: f32, h: f32, ppp: f32, szene: &str) {
    let datei = aus.join(format!("{szene}.png"));
    match szene {
        "lfo-inline-nacht" | "lfo-inline-hell" => {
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

            let preset = lfo_werks_preset("Trance Gate · 1/16 Klassik").expect("Trance-Gate-Preset vorhanden");
            let g_lfo = lfo_fuettern(&preset);
            let lfo_id: String;
            {
                let p = &mut hh.state_mut().sitzung_mut().projekt;
                let idx = p.spuren.iter().position(|s| s.name == "Bass").unwrap_or(0);
                let sp = &mut p.spuren[idx];
                sp.kanal.geraete.retain(|g| g.eigen.is_some());
                let pl = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::LfoTool);
                pl.eigen = Some(EigenGeraet::LfoTool(Box::new(preset)));
                lfo_id = pl.id.clone();
                // Ganz nach vorn schieben, damit das LFO-Tool im Rack voll im Blick liegt
                let letztes = sp.kanal.geraete.pop().unwrap();
                sp.kanal.geraete.insert(0, letztes);
            }
            eigen::anzeige_vorgeben(&hh.ctx, &lfo_id, g_lfo);
            for _ in 0..4 {
                hh.step();
            }
            if thema == OberflaechenThema::AluHell {
                thema_umschalten_hell(&mut hh);
            }
            for _ in 0..4 {
                hh.step();
            }
            hh.render().unwrap().save(&datei).unwrap();
        }
        "lfo-popout-nacht" | "lfo-popout-hell" => {
            let thema = if szene.ends_with("-hell") { OberflaechenThema::AluHell } else { OberflaechenThema::NachtAlu };
            let mut preset = lfo_werks_preset("Trance Gate · Filter-Gate").expect("Filter-Gate-Preset vorhanden");
            preset.pan_tiefe = 0.35;
            let g = lfo_fuettern(&preset);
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
                    |ui, (e, g): &mut (LfoEinstellung, Arc<Geteilt>)| {
                        let ganz = ui.ctx().content_rect();
                        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(ganz));
                        kind.set_clip_rect(ganz);
                        lfo::fenster(
                            &mut kind,
                            e,
                            &Umfeld { plugin_id: "ansicht-lfo", geteilt: Some(g), sidechain_gewaehlt: false, umgangen: false },
                        );
                    },
                    (preset, g),
                );
            for _ in 0..6 {
                hh.step();
            }
            hh.render().unwrap().save(&datei).unwrap();
        }
        "workflow-hide-reverse" => {
            theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
            let tmp = tempfile::tempdir().unwrap();
            let app = App::aufbauen(
                &egui::Context::default(),
                None,
                Start::Vorfuehrung { ordner: tmp.path().join("Projekt"), mitschnitt: tmp.path().join("ton.wav") },
            );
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

            let wav = hh.state().sitzung().ordner().join("swell.wav");
            rampen_wav_schreiben(&wav, 2.0, 48_000);
            let info = hh.state_mut().sitzung_mut().sample_importieren(&wav).unwrap();
            let _ = std::fs::remove_file(&wav);

            let mut rev_id = String::new();
            hh.state_mut().einstellen(|p, aus, reiter| {
                p.tempo = 120.0;
                p.spuren.clear();
                let s0 = p.spur_hinzufuegen("FX Swell", SpurArt::Audio);
                let sid0 = s0.id.clone();
                let mut ac_vor = AudioClip::neu(info.sample.clone());
                ac_vor.quell_tempo = Some(120.0);
                s0.clip_hinzufuegen("Hit Vorwärts", 0.0, 4.0, ClipInhalt::Audio(ac_vor));
                let mut ac_rev = AudioClip::neu(info.sample);
                ac_rev.quell_tempo = Some(120.0);
                ac_rev.rueckwaerts = true;
                rev_id = s0.clip_hinzufuegen("Hit Swell", 4.0, 4.0, ClipInhalt::Audio(ac_rev)).id.clone();

                let s1 = p.spur_hinzufuegen("Guide Click (Versteckt)", SpurArt::Midi);
                s1.versteckt = true;
                let s2 = p.spur_hinzufuegen("Lead Synth", SpurArt::Midi);
                s2.clip_hinzufuegen(
                    "Melodie",
                    0.0,
                    8.0,
                    ClipInhalt::Midi(MidiClip {
                        noten: vec![
                            Note { tonhoehe: 60, start: 0.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false },
                            Note { tonhoehe: 64, start: 1.0, laenge: 1.0, anschlag: 95, kanal: 0, stumm: false },
                            Note { tonhoehe: 67, start: 2.0, laenge: 2.0, anschlag: 110, kanal: 0, stumm: false },
                        ],
                        ..Default::default()
                    }),
                );
                p.versteckte_spuren_ausblenden = false; // Spurkopf-H-Schalter alle sichtbar, s1 grün markiert
                aus.spur_setzen(sid0);
                aus.clips = vec![rev_id.clone()];
                *reiter = UntenReiter::Editor;
            });
            hh.state_mut().inspektor_mut().offen = true;
            hh.state_mut().arrangement_mut().hide_knoepfe_offen = true;
            // Editor auf Reverse-Clip öffnen
            for _ in 0..4 {
                hh.step();
            }
            if !hh.state().unten_offen() || hh.state().pianoroll().clip.as_deref() != Some(rev_id.as_str()) {
                hh.event(Event::Key { key: egui::Key::E, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
                hh.step();
                hh.event(Event::Key { key: egui::Key::E, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
            }
            // Wellenform-Hintergrundberechnung abwarten
            for _ in 0..20 {
                hh.step();
                std::thread::sleep(std::time::Duration::from_millis(12));
            }
            hh.render().unwrap().save(&datei).unwrap();
        }
        "workflow-pianoroll-split-mute" => {
            theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
            let tmp = tempfile::tempdir().unwrap();
            let app = App::aufbauen(
                &egui::Context::default(),
                None,
                Start::Vorfuehrung { ordner: tmp.path().join("Projekt"), mitschnitt: tmp.path().join("ton.wav") },
            );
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

            let mut cid = String::new();
            hh.state_mut().einstellen(|p, aus, reiter| {
                p.spuren.clear();
                let s = p.spur_hinzufuegen("Trance Pluck", SpurArt::Midi);
                let sid = s.id.clone();
                cid = s
                    .clip_hinzufuegen(
                        "Arp Split & Mute",
                        0.0,
                        8.0,
                        ClipInhalt::Midi(MidiClip {
                            noten: vec![
                                Note { tonhoehe: 60, start: 0.0, laenge: 1.0, anschlag: 112, kanal: 0, stumm: false },
                                Note { tonhoehe: 60, start: 1.0, laenge: 1.0, anschlag: 112, kanal: 0, stumm: true },
                                Note { tonhoehe: 64, start: 0.5, laenge: 1.5, anschlag: 96, kanal: 0, stumm: false },
                                Note { tonhoehe: 67, start: 2.0, laenge: 0.5, anschlag: 105, kanal: 0, stumm: false },
                                Note { tonhoehe: 67, start: 2.5, laenge: 0.5, anschlag: 105, kanal: 0, stumm: false },
                                Note { tonhoehe: 67, start: 3.0, laenge: 1.0, anschlag: 90, kanal: 0, stumm: true },
                                Note { tonhoehe: 72, start: 4.0, laenge: 2.0, anschlag: 118, kanal: 0, stumm: false },
                                Note { tonhoehe: 71, start: 6.0, laenge: 1.0, anschlag: 85, kanal: 0, stumm: true },
                                Note { tonhoehe: 67, start: 7.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false },
                            ],
                            ..Default::default()
                        }),
                    )
                    .id
                    .clone();
                aus.spur_setzen(sid);
                aus.clips = vec![cid.clone()];
                *reiter = UntenReiter::Editor;
            });
            for _ in 0..4 {
                hh.step();
            }
            if !hh.state().unten_offen() || hh.state().pianoroll().clip.as_deref() != Some(cid.as_str()) {
                hh.event(Event::Key { key: egui::Key::E, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
                hh.step();
                hh.event(Event::Key { key: egui::Key::E, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
            }
            for _ in 0..4 {
                hh.step();
            }
            // Schere aktivieren und über Note bei Schlag 5.0 hovern -> zeigt die gelbe Live-Schnittlinie!
            if let Some(n) = hh.query_all_by_label("Schere: Noten teilen (Alt ohne Raster)").last() {
                let p = n.rect().center();
                hh.event(Event::PointerMoved(p));
                hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                hh.step();
                hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            }
            for _ in 0..3 {
                hh.step();
            }
            assert_eq!(hh.state().pianoroll().werkzeug, RollWerkzeug::Schere);
            let hover_pt = hh.state().pianoroll().punkt(72, 5.0);
            hh.event(Event::PointerMoved(hover_pt));
            for _ in 0..4 {
                hh.step();
            }
            hh.render().unwrap().save(&datei).unwrap();
        }
        andere => panic!("unbekannte Szene: {andere}"),
    }
    eprintln!("gespeichert: {}", datei.display());
}
