//! Reproduzierbarer UI-Skalierungs-, 0-Hz-Idle- und 56-Spuren-Projekt-Benchmark (offline, stumm, wgpu).
//!
//! Aufrufe:
//! - UI-Benchmark (Headless wgpu, 1920×1080):
//!   `nice -n 19 ionice -c3 env OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party cargo run --release -p osynth --example ui_leistung -j 4`
//! - Reproduzierbares 56-Spuren-Stress-Projekt für `osynth --leistung` erzeugen:
//!   `./target/release/examples/ui_leistung --export-stress-projekt /tmp/osynth-stress-56`
use eframe::egui::{self, ViewportId, vec2};
use egui_kittest::Harness;
use osynth::app::{App, Start};
use osynth::eigen;
use osynth::sitzung::Sitzung;
use osynth::theme;
use osynth::zustand::UntenReiter;
use osynth_engine::Befehl;
use osynth_modell::automation::{AutomationsModus, AutomationsZiel, Kurve, Punkt};
use osynth_modell::{
    Abgriff, Ausgang, ChorusEinstellung, ChorusModus, Clip, ClipInhalt, DelayCharakter,
    DelayEinstellung, DrumKit, EigenArt, EigenGeraet, EqBand, EqEinstellung, EqTyp,
    FlangerEinstellung, FlangerModus, Kanal, Klang, KompEinstellung, KompTyp, LfoEinstellung,
    LfoFilterTyp, LimiterEinstellung, LimiterUeberabtastung, MbBand, MbEinstellung, MidiClip,
    Muster, MusterClip, Note, PhaserEinstellung, PhaserModus, ReverbAera, ReverbEinstellung,
    ReverbModus, Send, SidechainQuelle, SpurArt, Step,
};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const SR: u32 = 48_000;

fn eq_aktiv(f1: f64, f2: f64, dyn_an: bool) -> EigenGeraet {
    let mut b0 = EqBand::neu(0, 45.0);
    b0.typ = EqTyp::Hochpass;
    let mut b1 = EqBand::neu(1, f1);
    b1.gain_db = -2.5;
    if dyn_an {
        b1.dynamik_db = -3.0;
    }
    let mut b2 = EqBand::neu(2, f2);
    b2.gain_db = 2.0;
    let mut b3 = EqBand::neu(3, 11_000.0);
    b3.typ = EqTyp::HoehenRegal;
    b3.gain_db = 1.5;
    EigenGeraet::KanalEq(EqEinstellung { baender: vec![b0, b1, b2, b3], ..Default::default() })
}

fn mb_4band() -> EigenGeraet {
    let grenzen = [(20.0, 120.0), (120.0, 600.0), (600.0, 3500.0), (3500.0, 20_000.0)];
    let baender = grenzen
        .iter()
        .enumerate()
        .map(|(i, &(a, b))| {
            let mut band = MbBand::neu(i as u8, a, b);
            band.schwelle_db = -22.0;
            band.ratio = 2.5;
            band
        })
        .collect();
    EigenGeraet::Multiband(MbEinstellung { baender, ..Default::default() })
}

fn wav_schreiben(pfad: &Path, freq: f64, dauer_s: f64) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SR,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(pfad, spec).map_err(|e| e.to_string())?;
    let n = (dauer_s * SR as f64) as usize;
    for i in 0..n {
        let t = i as f64 / SR as f64;
        let env = (t * 25.0).min(1.0) * (1.0 - (t / dauer_s) * 0.3);
        let l = ((2.0 * std::f64::consts::PI * freq * t).sin() * 0.3
            + (2.0 * std::f64::consts::PI * freq * 2.01 * t).sin() * 0.15)
            * env;
        let r = ((2.0 * std::f64::consts::PI * (freq * 1.003) * t).sin() * 0.3
            + (2.0 * std::f64::consts::PI * freq * 3.01 * t).sin() * 0.12)
            * env;
        w.write_sample((l.clamp(-1.0, 1.0) * 32000.0) as i16).map_err(|e| e.to_string())?;
        w.write_sample((r.clamp(-1.0, 1.0) * 32000.0) as i16).map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())
}

fn stress_projekt_erzeugen(ordner: &Path, spuren_n: usize, clips_je_spur: usize) -> Result<Sitzung, String> {
    let _ = std::fs::remove_dir_all(ordner);
    let mut s = Sitzung::neu(ordner, &format!("OSYNTH Stress {spuren_n}"))?;
    let wav_dir = ordner.join("_tmp_wavs");
    std::fs::create_dir_all(&wav_dir).map_err(|e| e.to_string())?;

    let freqs = [65.4, 98.0, 130.8, 196.0, 261.6, 392.0, 523.2, 784.0];
    let mut imports = Vec::new();
    for (i, &f) in freqs.iter().enumerate() {
        let pfad = wav_dir.join(format!("stem_{i}.wav"));
        wav_schreiben(&pfad, f, 4.0)?;
        imports.push(s.sample_importieren(&pfad)?);
    }
    let _ = std::fs::remove_dir_all(&wav_dir);

    let p = &mut s.projekt;
    p.tempo = 128.0;
    p.loop_bereich.an = true;
    p.loop_bereich.start = 0.0;
    p.loop_bereich.ende = 16.0;
    p.spuren.clear();
    p.busse.clear();
    p.master = Kanal::master();

    let mut bus_ids = Vec::new();
    let bus_namen = [
        "Drums Bus",
        "Bass Bus",
        "Synth Bus",
        "Atmo Bus",
        "FX Hall",
        "FX Platte",
        "FX Echo",
        "FX Mod",
    ];
    for (bi, &name) in bus_namen.iter().enumerate() {
        let bus = p.bus_hinzufuegen(name);
        bus.ist_return = bi >= 4;
        bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).eigen =
            Some(eq_aktiv(220.0, 3200.0, bi < 4));
        match bi {
            0 => {
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor).eigen =
                    Some(EigenGeraet::Kompressor(KompEinstellung {
                        typ: KompTyp::BusVca,
                        schwelle_db: -18.0,
                        ..Default::default()
                    }));
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Transient);
            }
            1 | 2 => {
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Multiband).eigen = Some(mb_4band());
            }
            3 => {
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::AufAb);
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Analyse);
            }
            4 => {
                let mut rv = ReverbEinstellung::default();
                rv.modus = ReverbModus::Konzertsaal;
                rv.aera = ReverbAera::Era1980s;
                rv.nur_wet = true;
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Reverb).eigen =
                    Some(EigenGeraet::Reverb(Box::new(rv)));
            }
            5 => {
                let mut rv = ReverbEinstellung::default();
                rv.modus = ReverbModus::Plattenhall;
                rv.aera = ReverbAera::Era1970s;
                rv.nur_wet = true;
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Reverb).eigen =
                    Some(EigenGeraet::Reverb(Box::new(rv)));
            }
            6 => {
                let mut dl = DelayEinstellung::default();
                dl.charakter = DelayCharakter::Tape;
                dl.nur_wet = true;
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Delay).eigen =
                    Some(EigenGeraet::Delay(Box::new(dl)));
            }
            _ => {
                let mut ch = ChorusEinstellung::default();
                ch.modus = ChorusModus::Ensemble;
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Chorus).eigen =
                    Some(EigenGeraet::Chorus(Box::new(ch)));
                let mut ph = PhaserEinstellung::default();
                ph.modus = PhaserModus::Stufen12;
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Phaser).eigen =
                    Some(EigenGeraet::Phaser(Box::new(ph)));
            }
        }
        bus_ids.push(bus.id.clone());
    }

    let mut kick_spur_id = String::new();
    for si in 0..spuren_n {
        let ist_drum = si >= spuren_n.saturating_sub(8) && si < spuren_n.saturating_sub(4);
        let ist_midi = si >= spuren_n.saturating_sub(4);
        let art = if ist_drum || ist_midi { SpurArt::Midi } else { SpurArt::Audio };
        let muster_opt = if ist_drum {
            let mut m = Muster::neu(&format!("Beat {si}"));
            for (zi, zeile) in m.zeilen.iter_mut().enumerate() {
                zeile.steps = (0..m.laenge)
                    .filter(|st| (*st as usize + zi) % 4 == 0)
                    .map(|nr| Step::neu(nr, 100))
                    .collect();
            }
            let mid = m.id.clone();
            p.muster.push(m);
            Some(mid)
        } else {
            None
        };

        let sp = p.spur_hinzufuegen(&format!("Spur {:02}", si + 1), art);
        if si == 0 {
            kick_spur_id = sp.id.clone();
        }
        sp.kanal.ausgang = Ausgang::Bus(bus_ids[si % 4].clone());
        sp.kanal.lautstaerke_db = -14.0;
        sp.kanal.pan = ((si % 9) as f64 - 4.0) * 0.18;

        let eq_id = {
            let pl = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
            pl.eigen = Some(eq_aktiv(180.0 + (si as f64) * 15.0, 2400.0 + (si as f64) * 40.0, si % 4 == 0));
            pl.id.clone()
        };
        if si == 0 {
            sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
            sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Multiband).eigen = Some(mb_4band());
            sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Limiter);
            let mut rv = ReverbEinstellung::default();
            rv.modus = ReverbModus::Plattenhall;
            sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Reverb).eigen =
                Some(EigenGeraet::Reverb(Box::new(rv)));
            sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Delay);
            sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Analyse);
            sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Sampler);
        } else {
            if si % 2 == 0 {
                let komp = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
                if si % 8 == 2 && !kick_spur_id.is_empty() {
                    komp.sidechain.push(SidechainQuelle {
                        kanal: kick_spur_id.clone(),
                        abgriff: Abgriff::NachFader,
                    });
                }
            }
            match si % 12 {
                1 => {
                    let mut rv = ReverbEinstellung::default();
                    rv.modus = if si % 24 == 1 { ReverbModus::Konzertsaal } else { ReverbModus::Raum };
                    sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Reverb).eigen =
                        Some(EigenGeraet::Reverb(Box::new(rv)));
                }
                3 => {
                    let mut dl = DelayEinstellung::default();
                    dl.charakter = DelayCharakter::VintageLoFi;
                    sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Delay).eigen =
                        Some(EigenGeraet::Delay(Box::new(dl)));
                }
                5 => {
                    let mut ch = ChorusEinstellung::default();
                    ch.modus = ChorusModus::Ensemble;
                    sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Chorus).eigen =
                        Some(EigenGeraet::Chorus(Box::new(ch)));
                }
                7 => {
                    let mut fl = FlangerEinstellung::default();
                    fl.modus = FlangerModus::Tape;
                    sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Flanger).eigen =
                        Some(EigenGeraet::Flanger(Box::new(fl)));
                }
                9 => {
                    let mut ph = PhaserEinstellung::default();
                    ph.modus = PhaserModus::BarberpoleAuf;
                    sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Phaser).eigen =
                        Some(EigenGeraet::Phaser(Box::new(ph)));
                }
                10 => {
                    let mut lfo = LfoEinstellung::default();
                    lfo.filter_typ = LfoFilterTyp::Tiefpass;
                    sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::LfoTool).eigen =
                        Some(EigenGeraet::LfoTool(Box::new(lfo)));
                }
                11 => {
                    sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Analyse);
                }
                _ => {}
            }
            if si % 16 == 6 {
                sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Clipper);
            }
        }

        sp.kanal.sends.push(Send {
            id: format!("send-{si}-a"),
            ziel: bus_ids[4 + (si % 4)].clone(),
            pegel_db: -18.0,
            vor_fader: false,
            aus: false,
        });

        if si % 2 == 0 {
            sp.kanal.automation.modus = AutomationsModus::Read;
            let k_vol = Kurve {
                ziel: AutomationsZiel::Lautstaerke,
                punkte: if si % 4 == 0 {
                    vec![Punkt::neu(0.0, 0.72), Punkt::neu(64.0, 0.72)]
                } else {
                    vec![
                        Punkt::neu(0.0, 0.65),
                        Punkt::neu(4.0, 0.78),
                        Punkt::neu(8.0, 0.70),
                        Punkt::neu(16.0, 0.75),
                    ]
                },
            };
            sp.kanal.automation.kurven.push(k_vol);
            sp.kanal.automation.kurven.push(Kurve {
                ziel: AutomationsZiel::Parameter { plugin: eq_id, param: 0 },
                punkte: vec![Punkt::neu(0.0, 0.5), Punkt::neu(8.0, 0.55), Punkt::neu(16.0, 0.5)],
            });
        }

        if let Some(mid) = muster_opt {
            let mut kit = DrumKit::default();
            for (k, ton) in [36u8, 38, 42, 46].iter().enumerate() {
                let mut kl = Klang::neu(&format!("Hit {k}"), *ton, imports[k % imports.len()].sample.clone());
                kl.lautstaerke_db = -12.0;
                kit.klang_setzen(kl);
            }
            sp.drumkit = Some(kit);
            for ci in 0..clips_je_spur {
                sp.clips.push(Clip {
                    id: format!("clip-{si}-{ci}"),
                    name: format!("Beat {ci}"),
                    position: ci as f64 * 4.0,
                    laenge: 4.0,
                    inhalt: ClipInhalt::Muster(MusterClip { muster: mid.clone() }),
                    schleife: None,
                    farbe: None,
                    stumm: false,
                });
            }
        } else if ist_midi {
            sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Sampler);
            for ci in 0..clips_je_spur {
                let noten = (0..16)
                    .map(|k| Note {
                        tonhoehe: 48 + ((si + k * 3) % 24) as u8,
                        start: k as f64 * 0.25,
                        laenge: 0.2,
                        anschlag: 96,
                        kanal: 0,
                        stumm: false,
                    })
                    .collect();
                sp.clips.push(Clip {
                    id: format!("clip-{si}-{ci}"),
                    name: format!("MIDI {ci}"),
                    position: ci as f64 * 4.0,
                    laenge: 4.0,
                    inhalt: ClipInhalt::Midi(MidiClip { noten, regler: Vec::new(), skala: None }),
                    schleife: None,
                    farbe: None,
                    stumm: false,
                });
            }
        } else {
            let imp = &imports[si % imports.len()];
            for ci in 0..clips_je_spur {
                let mut ac = imp.audioclip();
                ac.pegel_db = -6.0;
                ac.einblenden = 0.05;
                ac.ausblenden = 0.05;
                sp.clips.push(Clip {
                    id: format!("clip-{si}-{ci}"),
                    name: format!("Audio {ci}"),
                    position: ci as f64 * 8.0,
                    laenge: 7.5,
                    inhalt: ClipInhalt::Audio(ac),
                    schleife: None,
                    farbe: None,
                    stumm: false,
                });
            }
        }
    }

    p.master.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).eigen = Some(eq_aktiv(120.0, 8000.0, true));
    p.master.eigenes_geraet_hinzufuegen(EigenArt::Multiband).eigen = Some(mb_4band());
    let mut lim = LimiterEinstellung::default();
    lim.verstaerkung_db = 3.0;
    lim.ueberabtastung = LimiterUeberabtastung::X4;
    lim.true_peak = true;
    p.master.eigenes_geraet_hinzufuegen(EigenArt::Limiter).eigen = Some(EigenGeraet::Limiter(lim));
    p.master.eigenes_geraet_hinzufuegen(EigenArt::Analyse);
    p.muster_clips_abgleichen();

    s.speichern(Some("Stress-Baseline"))?;
    Ok(s)
}

fn szene_messen(name: &str, hh: &mut Harness<App>, warmup: usize, frames: usize) {
    for _ in 0..warmup {
        hh.step();
    }
    let mut step_ms = Vec::with_capacity(frames);
    let mut render_ms = Vec::with_capacity(frames);
    let mut shapes_sum = 0usize;
    let mut verts_sum = 0usize;
    let mut tris_sum = 0usize;
    let mut tex_bytes_sum = 0usize;

    let detail = std::env::var_os("OSYNTH_UI_DETAIL").is_some();
    let (mut k_mesh, mut k_rect, mut k_circ, mut k_line, mut k_path, mut k_text, mut k_other) = (0usize, 0, 0, 0, 0, 0, 0);
    for _ in 0..frames {
        let t0 = Instant::now();
        hh.step();
        let t1 = Instant::now();
        let out = hh.output();
        shapes_sum += out.shapes.len();
        if detail {
            fn count_shape(s: &egui::Shape, km: &mut usize, kr: &mut usize, kc: &mut usize, kl: &mut usize, kp: &mut usize, kt: &mut usize, ko: &mut usize) {
                match s {
                    egui::Shape::Mesh(_) => *km += 1,
                    egui::Shape::Rect(_) => *kr += 1,
                    egui::Shape::Circle(_) => *kc += 1,
                    egui::Shape::LineSegment { .. } => *kl += 1,
                    egui::Shape::Path(_) => *kp += 1,
                    egui::Shape::Text(_) => *kt += 1,
                    egui::Shape::Vec(v) => {
                        for x in v {
                            count_shape(x, km, kr, kc, kl, kp, kt, ko);
                        }
                    }
                    _ => *ko += 1,
                }
            }
            for cs in &out.shapes {
                count_shape(&cs.shape, &mut k_mesh, &mut k_rect, &mut k_circ, &mut k_line, &mut k_path, &mut k_text, &mut k_other);
            }
        }
        for (_, deltas) in &out.textures_delta.set {
            for img in deltas {
                tex_bytes_sum += img.image.width() * img.image.height() * 4;
            }
        }
        let prims = hh.ctx.tessellate(out.shapes.clone(), out.pixels_per_point);
        for p in &prims {
            if let egui::epaint::Primitive::Mesh(m) = &p.primitive {
                verts_sum += m.vertices.len();
                tris_sum += m.indices.len() / 3;
            }
        }
        let t2 = Instant::now();
        let _ = hh.render();
        let t3 = Instant::now();
        step_ms.push((t1 - t0).as_secs_f64() * 1000.0);
        render_ms.push((t3 - t2).as_secs_f64() * 1000.0);
    }

    step_ms.sort_by(|a, b| a.total_cmp(b));
    render_ms.sort_by(|a, b| a.total_cmp(b));
    let p50 = step_ms[frames / 2];
    let p95 = step_ms[(frames * 95) / 100];
    let max = *step_ms.last().unwrap();
    let r_p50 = render_ms[frames / 2];
    let r_p95 = render_ms[(frames * 95) / 100];
    println!(
        "{:<24} ui_p50={:5.2}ms p95={:5.2}ms max={:5.2}ms | gpu_p50={:5.2}ms p95={:5.2}ms | shapes={:5} verts={:6} tris={:6} tex={:6.1}KB/f",
        name,
        p50,
        p95,
        max,
        r_p50,
        r_p95,
        shapes_sum / frames,
        verts_sum / frames,
        tris_sum / frames,
        (tex_bytes_sum as f64 / frames as f64) / 1024.0,
    );
    if detail {
        println!(
            "  detail: mesh={} rect={} circ={} line={} path={} text={} other={}",
            k_mesh / frames,
            k_rect / frames,
            k_circ / frames,
            k_line / frames,
            k_path / frames,
            k_text / frames,
            k_other / frames
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(i) = args.iter().position(|a| a == "--export-stress-projekt") {
        let ziel = PathBuf::from(args.get(i + 1).expect("Zielordner fehlt"));
        let s = stress_projekt_erzeugen(&ziel, 56, 8).expect("Stress-Projekt erzeugen");
        let n_ger: usize = s.projekt.spuren.iter().map(|sp| sp.kanal.geraete.len()).sum::<usize>()
            + s.projekt.busse.iter().map(|b| b.kanal.geraete.len()).sum::<usize>()
            + s.projekt.master.geraete.len();
        println!(
            "Exportiert: {} ({} Spuren, {} Busse, {} Geräte)",
            ziel.display(),
            s.projekt.spuren.len(),
            s.projekt.busse.len(),
            n_ger
        );
        return;
    }

    let temp = std::env::temp_dir().join(format!("osynth-ui-leistung-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    let _ = stress_projekt_erzeugen(&temp, 60, 12).expect("UI Stress-Projekt erzeugen");

    println!("=== OSYNTH UI-Skalierungs- & 0-Hz-Idle-Benchmark (1920x1080 @ 1x wgpu, 60 Spuren x 12 Clips) ===");
    let app = App::aufbauen(
        &egui::Context::default(),
        None,
        Start::Vorfuehrung { ordner: temp.clone(), mitschnitt: temp.join("stumm.wav") },
    );

    let mut hh = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_pixels_per_point(1.0)
        .with_step_dt(1.0 / 60.0)
        .with_accessibility_check(false)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .wgpu()
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);

    for _ in 0..10 {
        hh.step();
    }

    // 0. Stiller Startzustand (echter 0-Hz-Idle vor Wiedergabe)
    for _ in 0..5 {
        hh.step();
    }
    let delay_start = hh
        .output()
        .viewport_output
        .get(&ViewportId::ROOT)
        .map(|v| v.repaint_delay)
        .unwrap_or(Duration::MAX);
    println!(
        "{:<24} repaint_delay={:?} (0-Hz-Ziel: >= 60s / MAX)",
        "idle_0hz_startup", delay_start
    );

    // 1. Arrangement + Mixer 60x12 (Abspielen)
    hh.state_mut().einstellen(|p, aus, r| {
        if let Some(s) = p.spuren.first() {
            aus.spur_setzen(s.id.clone());
        }
        *r = UntenReiter::Mixer;
    });
    if let Some(e) = hh.state().engine() {
        e.befehl(Befehl::Abspielen);
    }
    szene_messen("arr+mixer_60x12_play", &mut hh, 15, 60);

    // 2. Geräte-Reiter mit 8 Geräten auf Spur 0
    hh.state_mut().einstellen(|_, _, r| *r = UntenReiter::Geraete);
    szene_messen("devices_rack_8_play", &mut hh, 15, 60);

    // 3. Schwebende DSP-Fenster (EQ + 2x Kompressor + Multiband + Limiter + Analyse + Sampler)
    let fenster_ids: Vec<String> = {
        let p = hh.state().projekt();
        let mut ids: Vec<String> = p.spuren[0].kanal.geraete.iter().map(|g| g.id.clone()).collect();
        if let Some(k2) = p
            .spuren
            .get(2)
            .and_then(|s| s.kanal.geraete.iter().find(|g| g.eigen_art() == Some(EigenArt::Kompressor)))
        {
            ids.push(k2.id.clone());
        }
        ids
    };
    for id in &fenster_ids {
        eigen::oeffnen(&hh.ctx, id);
    }
    szene_messen("dsp_windows_open_play", &mut hh, 15, 60);

    // Fenster wieder schließen, Wiedergabe stoppen und warten, bis Hall-/Delay-Fahnen der
    // Echtzeit-Engine abgeklungen und Pegel-Spitzenhalter (HALT_S + Abfall) abgefallen sind.
    for id in &fenster_ids {
        eigen::schliessen(&hh.ctx, id);
    }
    if let Some(e) = hh.state().engine() {
        e.befehl(Befehl::Stop);
    }
    std::thread::sleep(Duration::from_secs(3));
    for _ in 0..320 {
        hh.step();
        let delay = hh
            .output()
            .viewport_output
            .get(&ViewportId::ROOT)
            .map(|v| v.repaint_delay)
            .unwrap_or(Duration::MAX);
        if delay >= Duration::from_secs(60) {
            break;
        }
    }
    let delay_idle = hh
        .output()
        .viewport_output
        .get(&ViewportId::ROOT)
        .map(|v| v.repaint_delay)
        .unwrap_or(Duration::MAX);
    println!(
        "{:<24} repaint_delay={:?} (0-Hz-Ziel: >= 60s / MAX)",
        "idle_0hz_default", delay_idle
    );
    if delay_idle < Duration::from_secs(60) {
        println!("  idle_0hz_default causes={:?}", hh.ctx.repaint_causes());
    }

    // Kompressor-Fenster offen im Leerlauf (0-Hz-Test)
    if let Some(kid) = hh.state().projekt().spuren[0]
        .kanal
        .geraete
        .iter()
        .find(|g| g.eigen_art() == Some(EigenArt::Kompressor))
        .map(|g| g.id.clone())
    {
        eigen::oeffnen(&hh.ctx, &kid);
        for _ in 0..30 {
            hh.step();
        }
        let delay_komp = hh
            .output()
            .viewport_output
            .get(&ViewportId::ROOT)
            .map(|v| v.repaint_delay)
            .unwrap_or(Duration::MAX);
        println!(
            "{:<24} repaint_delay={:?} (0-Hz-Ziel: >= 60s / MAX)",
            "idle_0hz_kompressor", delay_komp
        );
        if delay_komp < Duration::from_secs(60) {
            println!("  idle_0hz_kompressor causes={:?}", hh.ctx.repaint_causes());
        }
        eigen::schliessen(&hh.ctx, &kid);
    }

    let _ = std::fs::remove_dir_all(&temp);
}
