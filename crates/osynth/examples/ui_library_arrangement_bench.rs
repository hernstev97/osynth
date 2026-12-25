//! Reproduzierbarer Headless-CPU- & Speicher-Benchmark fuer Bibliothek, Arrangement-Scrolling,
//! Preset-Menues und Sampler-Wellenform-Laden (offline, stumm, inkl. Bad Conditions).
//!
//! Aufruf:
//! `cargo run --release -p osynth --example ui_library_arrangement_bench`
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::arrangement::{wellen_mesh_cache_statistik, wellen_mesh_cache_statistik_zuruecksetzen};
use osynth::bibliothek::Bibliothek;
use osynth::eigen::sampler;
use osynth::presets;
use osynth::schlagworte::{SampleEintrag, SchlagwortDatei};
use osynth::sitzung::Sitzung;
use osynth::theme;
use osynth_modell::{
    Clip, ClipInhalt, EigenArt, MidiClip, Muster, MusterClip, Note, OrdnerArt, OrdnerInfo, Plugin,
    Schleife, Schrittweite, SpurArt, Step,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// Globaler Allokationszaehler (nur fuer diese Benchmark-Binary)
// ---------------------------------------------------------------------------

struct CountingAlloc;

static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);
static ALLOC_BYTES: AtomicUsize = AtomicUsize::new(0);
static LIVE_BYTES: AtomicIsize = AtomicIsize::new(0);
static PEAK_BYTES: AtomicIsize = AtomicIsize::new(0);

#[inline]
fn track_alloc(size: usize) {
    ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
    ALLOC_BYTES.fetch_add(size, Ordering::Relaxed);
    let live = LIVE_BYTES.fetch_add(size as isize, Ordering::Relaxed) + size as isize;
    PEAK_BYTES.fetch_max(live, Ordering::Relaxed);
}

#[inline]
fn track_dealloc(size: usize) {
    LIVE_BYTES.fetch_sub(size as isize, Ordering::Relaxed);
}

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            track_alloc(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            track_alloc(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        track_dealloc(layout.size());
        unsafe { System.dealloc(ptr, layout) };
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        if !new_ptr.is_null() {
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(new_size, Ordering::Relaxed);
            let delta = new_size as isize - layout.size() as isize;
            let live = LIVE_BYTES.fetch_add(delta, Ordering::Relaxed) + delta;
            PEAK_BYTES.fetch_max(live, Ordering::Relaxed);
        }
        new_ptr
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

struct AllocSnap {
    count: usize,
    bytes: usize,
    live: isize,
}

impl AllocSnap {
    fn start() -> Self {
        let live = LIVE_BYTES.load(Ordering::Relaxed);
        PEAK_BYTES.store(live, Ordering::Relaxed);
        AllocSnap {
            count: ALLOC_COUNT.load(Ordering::Relaxed),
            bytes: ALLOC_BYTES.load(Ordering::Relaxed),
            live,
        }
    }

    fn finish(&self) -> (usize, usize, usize) {
        let count = ALLOC_COUNT.load(Ordering::Relaxed).saturating_sub(self.count);
        let bytes = ALLOC_BYTES.load(Ordering::Relaxed).saturating_sub(self.bytes);
        let peak_delta = (PEAK_BYTES.load(Ordering::Relaxed) - self.live).max(0) as usize;
        (count, bytes, peak_delta)
    }
}

// ---------------------------------------------------------------------------
// Hilfsfunktionen
// ---------------------------------------------------------------------------

fn mini_wav_bytes() -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    {
        let mut w = hound::WavWriter::new(&mut buf, spec).unwrap();
        for i in 0..480 {
            let s = ((i as f32 * 0.05).sin() * 12_000.0) as i16;
            w.write_sample(s).unwrap();
        }
        w.finalize().unwrap();
    }
    buf.into_inner()
}

fn klick(h: &mut Harness<App>, pos: Pos2) {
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
    h.step();
    h.step();
}

fn percentile(sorted: &[f64], p: usize) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = (sorted.len() * p / 100).min(sorted.len() - 1);
    sorted[idx]
}

// ---------------------------------------------------------------------------
// Bench 1: Bibliothek (4.000 Samples, 4 Ebenen tief + Schlagworte.json)
// ---------------------------------------------------------------------------

fn bench_1_library(root: &Path) {
    let bib_dir = root.join("bib_4000");
    let proj_dir = root.join("proj_bib");
    let _ = std::fs::remove_dir_all(&bib_dir);
    let _ = std::fs::remove_dir_all(&proj_dir);

    let bib = Bibliothek::oeffnen(&bib_dir).expect("Bibliothek anlegen");
    let wav = mini_wav_bytes();
    let tops = ["Kicks", "Snares und Claps", "Bass", "Loops"];
    let mut eintraege = BTreeMap::new();
    let mut count = 0usize;

    // 4 Top-Ordner x 5 Packs x 5 Subs x 4 Deeps x 10 Dateien = 4.000 Dateien (Tiefe 4)
    for (ti, top) in tops.iter().enumerate() {
        for p in 0..5 {
            for s in 0..5 {
                for d in 0..4 {
                    let rel_dir = PathBuf::from(top)
                        .join(format!("Pack_{p:02}"))
                        .join(format!("Sub_{s:02}"))
                        .join(format!("Deep_{d:02}"));
                    let abs_dir = bib.samples().join(&rel_dir);
                    std::fs::create_dir_all(&abs_dir).unwrap();
                    for f in 0..10 {
                        let bpm = if count % 3 == 0 { 128.0 } else if count % 3 == 1 { 120.0 } else { 140.0 };
                        let kind = if ti == 0 || f % 4 == 0 { "Kick" } else { "Synth" };
                        let fname = format!("{kind}_{count:04}_{}bpm.wav", bpm as u32);
                        std::fs::write(abs_dir.join(&fname), &wav).unwrap();
                        let key = format!("{}/{fname}", rel_dir.to_string_lossy().replace('\\', "/"));
                        eintraege.insert(
                            key,
                            SampleEintrag {
                                bpm: Some(bpm),
                                tonart: Some(if count % 2 == 0 { "Am".into() } else { "Fm".into() }),
                                pack: Some(format!("MegaPack_{p:02}")),
                                art: Some(if ti == 3 { "loop".into() } else { "one-shot".into() }),
                                schlagworte: vec![
                                    kind.to_lowercase(),
                                    "punchy".into(),
                                    format!("kit{s}"),
                                ],
                                dauer_s: Some(0.5),
                            },
                        );
                        count += 1;
                    }
                }
            }
        }
    }
    let sw = SchlagwortDatei { version: 1, eintraege };
    osynth::schlagworte::schreiben(bib.wurzel(), &sw).expect("Schlagworte schreiben");

    // 1a) Cold-Boot mit OSYNTH_BIBLIOTHEK gesetzt (Sidebar startet geschlossen!)
    // SAFETY: Einzelschleife im Benchmark-Prozess
    unsafe { std::env::set_var(osynth::bibliothek::UMGEBUNG, bib.wurzel()) };
    let snap_boot = AllocSnap::start();
    let t0 = Instant::now();
    let app = App::aufbauen(
        &egui::Context::default(),
        None,
        Start::Vorfuehrung {
            ordner: proj_dir.clone(),
            mitschnitt: proj_dir.join("stumm.wav"),
        },
    );
    let boot_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let (boot_allocs, boot_bytes, _) = snap_boot.finish();
    // SAFETY: Wieder aufraeumen
    unsafe { std::env::remove_var(osynth::bibliothek::UMGEBUNG) };

    let mut hh = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_pixels_per_point(1.0)
        .with_step_dt(1.0 / 60.0)
        .with_accessibility_check(false)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    hh.step();

    // 1b) Klick auf „Samples“-Tab (erster Aufruf + Schliessen + Wieder-Oeffnen)
    let samples_btn = hh
        .query_all_by_label("Samples")
        .last()
        .expect("Samples-Knopf fehlt")
        .rect()
        .center();
    klick(&mut hh, samples_btn);
    // Warten bis Baum ggf. asynchron eingelesen ist (damit 1c immer volle 4.000 Samples sucht)
    let wait_start = Instant::now();
    while hh.query_all_by_label("Kicks").next().is_none() && wait_start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(5));
        hh.step();
    }
    assert!(hh.query_all_by_label("Kicks").next().is_some(), "Kicks-Ordner nicht geladen");

    // Schliessen und wieder oeffnen (misst den Tab-Klick-Freeze)
    hh.event(Event::PointerMoved(pos2(1900.0, 1070.0)));
    for _ in 0..20 {
        hh.step();
    }
    klick(&mut hh, samples_btn);
    hh.event(Event::PointerMoved(pos2(1900.0, 1070.0)));
    for _ in 0..20 {
        hh.step();
    }
    let snap_reopen = AllocSnap::start();
    let t_reopen = Instant::now();
    klick(&mut hh, samples_btn);
    let reopen_ms = t_reopen.elapsed().as_secs_f64() * 1000.0;
    let (reopen_allocs, reopen_bytes, _) = snap_reopen.finish();

    // Suche „kick 128“ eingeben (Suchfeld liegt direkt unter der Kopfzeile mit „Ordner“-Knopf)
    let ordner_r = hh
        .query_all_by_label("Ordner")
        .last()
        .expect("Ordner-Knopf fehlt")
        .rect();
    let suche_pos = pos2(ordner_r.min.x - 40.0, ordner_r.max.y + theme::abstand::M + theme::H_M * 0.5);
    klick(&mut hh, suche_pos);
    hh.event(Event::Text("kick 128".into()));
    for _ in 0..5 {
        hh.step();
    }
    // Verifizieren, dass Suche aktiv filtert (Treffer sichtbar, Nicht-Treffer weg)
    let hat_treffer = hh.query_all_by_label("Kick_0000_128bpm.wav").next().is_some();
    let kein_nicht_treffer = hh.query_all_by_label("Kick_0001_120bpm.wav").next().is_none();
    assert!(hat_treffer && kein_nicht_treffer, "Suche 'kick 128' nicht aktiv (hat_treffer={hat_treffer}, kein_nicht_treffer={kein_nicht_treffer})");

    let frames = 60usize;
    let mut ms = Vec::with_capacity(frames);
    let snap = AllocSnap::start();
    for _ in 0..frames {
        let t = Instant::now();
        hh.step();
        ms.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let (allocs, bytes, _) = snap.finish();
    ms.sort_by(|a, b| a.total_cmp(b));

    println!(
        "bench1_lib_cold_boot     ms={:6.2} | allocs={:7} alloc_mb={:6.2} (samples={count})",
        boot_ms,
        boot_allocs,
        boot_bytes as f64 / (1024.0 * 1024.0),
    );
    println!(
        "bench1_lib_tab_reopen    ms={:6.2} | allocs={:7} alloc_kb={:7.1}",
        reopen_ms,
        reopen_allocs,
        reopen_bytes as f64 / 1024.0,
    );
    println!(
        "bench1_lib_search_60f    p50={:6.2}ms p95={:6.2}ms max={:6.2}ms | allocs/f={:6} alloc_kb/f={:7.1} | hit_ok={hat_treffer}",
        percentile(&ms, 50),
        percentile(&ms, 95),
        *ms.last().unwrap(),
        allocs / frames,
        (bytes as f64 / frames as f64) / 1024.0,
    );

    let _ = std::fs::remove_dir_all(&bib_dir);
    let _ = std::fs::remove_dir_all(&proj_dir);
}

// ---------------------------------------------------------------------------
// Bench 2: Arrangement Scrolling (100 Spuren, Ordner, 20+ MIDI / Step / Audio)
// ---------------------------------------------------------------------------

fn bench_2_arrangement(root: &Path) {
    let proj_dir = root.join("proj_arr_100");
    let _ = std::fs::remove_dir_all(&proj_dir);

    let mut s = Sitzung::neu(&proj_dir, "Arr Bench 100").expect("Sitzung neu");
    let wav_pfad = proj_dir.join("_bench_loop.wav");
    {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 48_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(&wav_pfad, spec).unwrap();
        // 4 s Stereo-Audio
        for i in 0..(48_000 * 4) {
            let t = i as f64 / 48_000.0;
            let l = ((2.0 * std::f64::consts::PI * 110.0 * t).sin() * 0.6 * 32000.0) as i16;
            let r = ((2.0 * std::f64::consts::PI * 220.0 * t).sin() * 0.5 * 32000.0) as i16;
            w.write_sample(l).unwrap();
            w.write_sample(r).unwrap();
        }
        w.finalize().unwrap();
    }
    let imp = s.sample_importieren(&wav_pfad).expect("Sample import");
    let _ = std::fs::remove_file(&wav_pfad);

    let p = &mut s.projekt;
    p.tempo = 120.0;
    p.spuren.clear();

    // 32-Step-Muster mit 8 Zeilen x 32 aktiven Steps (16 aktiv je Zeile = 128 Steps x 8 Loops = 1024 Steps/Clip)
    let mut muster = Muster::neu("Bench Beat 32");
    muster.laenge = 32;
    muster.schritt = Schrittweite::Zweiunddreissigstel; // 32 * 0.125 = 4 Schlaege -> 8 Loops = 32 Schlaege!
    while muster.zeilen.len() < 8 {
        let nr = muster.zeilen.len();
        muster.zeile_hinzufuegen(&format!("Pad {nr}"), 36 + nr as u8, (nr % 8) as u8);
    }
    for (zi, z) in muster.zeilen.iter_mut().enumerate() {
        z.steps = (0..32u16)
            .filter(|st| (*st as usize + zi) % 2 == 0)
            .map(|nr| Step::neu(nr, 90 + ((nr as u8 * 7) % 35)))
            .collect();
    }
    let muster_id = muster.id.clone();
    p.muster.push(muster);

    // 5.000-Noten-MIDI-Vorlage (ueber 4 Schlaege, 8x geloopt -> 32 Schlaege = 40.000 Noten-Instanzen/Clip)
    let noten_5k: Vec<Note> = (0..5_000usize)
        .map(|i| Note {
            tonhoehe: 36 + (i % 48) as u8,
            start: (i as f64 / 5_000.0) * 3.99,
            laenge: 0.05,
            anschlag: 100,
            kanal: 0,
            stumm: i % 19 == 0,
        })
        .collect();

    // Hilfsfunktion fuer Ordner-Spur
    let add_folder = |p: &mut osynth_modell::Projekt, name: &str, eltern: Option<String>, eingeklappt: bool| -> String {
        let sp = p.spur_hinzufuegen(name, SpurArt::Audio);
        sp.eltern_id = eltern;
        sp.ordner = Some(OrdnerInfo {
            art: OrdnerArt::OrdnerStapel,
            eingeklappt,
        });
        sp.id.clone()
    };

    // 3 aufgeklappte Hauptordner mit je 1 Unterordner + 7 Spuren (= 27 sichtbare Zeilen):
    // - 7 MIDI-Spuren x 3 Clips = 21 sichtbare geloopte 5.000-Noten-MIDI-Clips
    // - 7 Step-Spuren x 3 Clips = 21 sichtbare 32-Step-Drum-Clips (je 8 Loops)
    // - 7 Audio-Spuren x 3 Clips = 21 sichtbare Audio-Clips
    let f_midi = add_folder(p, "Ordner MIDI", None, false);
    let sf_midi = add_folder(p, "Sub MIDI", Some(f_midi), false);
    for t in 0..7 {
        let sp = p.spur_hinzufuegen(&format!("MIDI {:02}", t + 1), SpurArt::Midi);
        sp.eltern_id = Some(sf_midi.clone());
        for ci in 0..3 {
            sp.clips.push(Clip {
                id: format!("midi-{t}-{ci}"),
                name: format!("Dense MIDI {t}-{ci}"),
                position: ci as f64 * 33.0,
                laenge: 32.0,
                inhalt: ClipInhalt::Midi(MidiClip {
                    noten: noten_5k.clone(),
                    regler: Vec::new(),
                    skala: None,
                }),
                schleife: Some(Schleife { laenge: 4.0, versatz: 0.0 }),
                farbe: None,
                stumm: false,
            });
        }
    }

    let f_step = add_folder(p, "Ordner Steps", None, false);
    let sf_step = add_folder(p, "Sub Steps", Some(f_step), false);
    for t in 0..7 {
        let sp = p.spur_hinzufuegen(&format!("Drums {:02}", t + 1), SpurArt::Midi);
        sp.eltern_id = Some(sf_step.clone());
        for ci in 0..3 {
            sp.clips.push(Clip {
                id: format!("step-{t}-{ci}"),
                name: format!("Beat 32 {t}-{ci}"),
                position: ci as f64 * 33.0,
                laenge: 32.0,
                inhalt: ClipInhalt::Muster(MusterClip { muster: muster_id.clone() }),
                schleife: Some(Schleife { laenge: 4.0, versatz: 0.0 }),
                farbe: None,
                stumm: false,
            });
        }
    }

    let f_aud = add_folder(p, "Ordner Audio", None, false);
    let sf_aud = add_folder(p, "Sub Audio", Some(f_aud), false);
    for t in 0..7 {
        let sp = p.spur_hinzufuegen(&format!("Audio {:02}", t + 1), SpurArt::Audio);
        sp.eltern_id = Some(sf_aud.clone());
        for ci in 0..3 {
            let mut ac = imp.audioclip();
            ac.wiederholen = true;
            sp.clips.push(Clip {
                id: format!("aud-{t}-{ci}"),
                name: format!("Stem {t}-{ci}"),
                position: ci as f64 * 33.0,
                laenge: 32.0,
                inhalt: ClipInhalt::Audio(ac),
                schleife: Some(Schleife { laenge: 8.0, versatz: 0.0 }),
                farbe: None,
                stumm: false,
            });
        }
    }

    // Restliche 73 Spuren in verschachtelten Ordnern (gesamt 100 Spuren) mit vielen Clips fuer Ctrl+A
    let mut rest_idx = 0usize;
    while p.spuren.len() < 100 {
        let f_top = add_folder(p, &format!("Gruppe {rest_idx}"), None, rest_idx % 2 == 1);
        if p.spuren.len() >= 100 {
            break;
        }
        let f_sub = add_folder(p, &format!("Untergruppe {rest_idx}"), Some(f_top), false);
        for k in 0..8 {
            if p.spuren.len() >= 100 {
                break;
            }
            let sp = p.spur_hinzufuegen(&format!("Rest {rest_idx}-{k}"), SpurArt::Audio);
            sp.eltern_id = Some(f_sub.clone());
            for ci in 0..6 {
                sp.clips.push(Clip {
                    id: format!("rest-{rest_idx}-{k}-{ci}"),
                    name: format!("Clip {ci}"),
                    position: ci as f64 * 16.0,
                    laenge: 12.0,
                    inhalt: ClipInhalt::Audio(imp.audioclip()),
                    schleife: None,
                    farbe: None,
                    stumm: false,
                });
            }
        }
        rest_idx += 1;
    }
    assert_eq!(p.spuren.len(), 100);
    s.speichern(Some("Arr Bench 100")).expect("Speichern");
    drop(s);

    let app = App::aufbauen(
        &egui::Context::default(),
        None,
        Start::Vorfuehrung {
            ordner: proj_dir.clone(),
            mitschnitt: proj_dir.join("stumm.wav"),
        },
    );

    // 1920x1500 damit alle 27 Zeilen (6 Ordner + 21 Inhaltsspuren = 63 Clips) gleichzeitig im Viewport liegen
    let mut hh = Harness::builder()
        .with_size(vec2(1920.0, 1500.0))
        .with_pixels_per_point(1.0)
        .with_step_dt(1.0 / 60.0)
        .with_accessibility_check(false)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);

    // Zoom & Ctrl+A (alle Clips ausgewaehlt)
    {
        let st = hh.state_mut();
        st.arrangement_mut().v_zoom = 0.5;
        st.arrangement_mut().achse.px_pro_schlag = 15.0;
        st.arrangement_mut().achse.links = 0.0;
        st.arrangement_mut().scroll_y = 0.0;
        let alle_clips: Vec<String> = st
            .projekt()
            .spuren
            .iter()
            .flat_map(|sp| sp.clips.iter().map(|c| c.id.clone()))
            .collect();
        st.einstellen(|_, aus, _| {
            aus.clips = alle_clips;
        });
    }

    // Warten bis Wellenformen im Hintergrund berechnet wurden
    wellen_mesh_cache_statistik_zuruecksetzen();
    let wait_wf = Instant::now();
    while wellen_mesh_cache_statistik() == (0, 0) && wait_wf.elapsed() < Duration::from_secs(5) {
        hh.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    for _ in 0..5 {
        hh.step();
    }

    // 60 Frames mit glattem 1-px Horizontal- + Vertikal-Scroll
    let frames = 60usize;
    let mut ms = Vec::with_capacity(frames);
    let mut shapes_sum = 0usize;
    let mut verts_sum = 0usize;
    let mut tris_sum = 0usize;
    wellen_mesh_cache_statistik_zuruecksetzen();
    let snap = AllocSnap::start();
    for _ in 0..frames {
        {
            let arr = hh.state_mut().arrangement_mut();
            arr.achse.links += 1.0 / arr.achse.px_pro_schlag;
            arr.scroll_y += 1.0;
        }
        let t = Instant::now();
        hh.step();
        ms.push(t.elapsed().as_secs_f64() * 1000.0);

        let out = hh.output();
        shapes_sum += out.shapes.len();
        let prims = hh.ctx.tessellate(out.shapes.clone(), out.pixels_per_point);
        for pr in &prims {
            if let egui::epaint::Primitive::Mesh(m) = &pr.primitive {
                verts_sum += m.vertices.len();
                tris_sum += m.indices.len() / 3;
            }
        }
    }
    let (allocs, bytes, _) = snap.finish();
    let (hits, misses) = wellen_mesh_cache_statistik();
    let total_wf = hits + misses;
    let hit_pct = if total_wf > 0 { (hits as f64 / total_wf as f64) * 100.0 } else { 0.0 };
    ms.sort_by(|a, b| a.total_cmp(b));

    println!(
        "bench2_arr_scroll_60f    p50={:6.2}ms p95={:6.2}ms max={:6.2}ms | shapes={:5} verts={:7} tris={:7} | allocs/f={:6} kb/f={:8.1} | wf_hits={hits}/{total_wf} ({hit_pct:5.1}%)",
        percentile(&ms, 50),
        percentile(&ms, 95),
        *ms.last().unwrap(),
        shapes_sum / frames,
        verts_sum / frames,
        tris_sum / frames,
        allocs / frames,
        (bytes as f64 / frames as f64) / 1024.0,
    );

    let _ = std::fs::remove_dir_all(&proj_dir);
}

// ---------------------------------------------------------------------------
// Bench 3: Offenes Preset-Menue (400 User-Presets, 60 Frames geraet_listen)
// ---------------------------------------------------------------------------

fn bench_3_presets(root: &Path) {
    let preset_dir = root.join("presets_400");
    let _ = std::fs::remove_dir_all(&preset_dir);
    std::fs::create_dir_all(&preset_dir).unwrap();
    presets::ordner_vorgeben(Some(preset_dir.clone()));

    let mut kanal = osynth_modell::Kanal::default();
    let pl: Plugin = kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).clone();
    let gdir = preset_dir.join("geraete").join(presets::geraet_schluessel(&pl));
    std::fs::create_dir_all(&gdir).unwrap();
    for i in 0..400 {
        std::fs::write(gdir.join(format!("Preset_{i:03}.json")), b"{}").unwrap();
    }

    let scans_before = presets::dir_scans_zaehler();
    let snap = AllocSnap::start();
    let t0 = Instant::now();
    let mut last_len = 0usize;
    for _ in 0..60 {
        last_len = presets::geraet_listen(&pl).len();
    }
    let total_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let (allocs, bytes, _) = snap.finish();
    let scans = presets::dir_scans_zaehler() - scans_before;

    println!(
        "bench3_presets_60f       total={:6.2}ms ({:5.2}ms/f) | dir_scans={scans:3} | n={last_len} | allocs={allocs:6} kb={:7.1}",
        total_ms,
        total_ms / 60.0,
        bytes as f64 / 1024.0,
    );

    presets::ordner_vorgeben(None);
    let _ = std::fs::remove_dir_all(&preset_dir);
}

// ---------------------------------------------------------------------------
// Bench 4: Sampler-Wellenform-Laden (2-Minuten Stereo-WAV, RAM & Latenz)
// ---------------------------------------------------------------------------

fn bench_4_sampler_waveform(root: &Path) {
    let wav_pfad = root.join("sampler_2min_stereo.wav");
    let sr = 48_000u32;
    let frames = sr as usize * 120; // 2 Minuten Stereo = 5.760.000 Frames (~23 MB WAV)
    {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let file = std::fs::File::create(&wav_pfad).unwrap();
        let buf = std::io::BufWriter::with_capacity(256 * 1024, file);
        let mut w = hound::WavWriter::new(buf, spec).unwrap();
        // Schneller deterministischer Stereo-Inhalt (L != R)
        let mut s16 = [0i16; 2];
        for i in 0..frames {
            s16[0] = (((i % 256) as i32 - 128) * 180) as i16;
            s16[1] = (((i % 192) as i32 - 96) * 200) as i16;
            w.write_sample(s16[0]).unwrap();
            w.write_sample(s16[1]).unwrap();
        }
        w.finalize().unwrap();
    }

    let snap = AllocSnap::start();
    let t0 = Instant::now();
    let u = sampler::datei_zu_stereo(&wav_pfad).expect("datei_zu_stereo");
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    let (allocs, bytes, peak_bytes) = snap.finish();

    assert_eq!(u.frames, frames as u64);
    assert!(u.stereo);
    assert_eq!(u.min_l.len(), 2048);

    println!(
        "bench4_sampler_wf_2min   ms={:6.2} | peak_ram_mb={:6.2} total_alloc_mb={:6.2} | allocs={allocs:6} | bins={} stereo={}",
        ms,
        peak_bytes as f64 / (1024.0 * 1024.0),
        bytes as f64 / (1024.0 * 1024.0),
        u.min_l.len(),
        u.stereo,
    );

    let _ = std::fs::remove_file(&wav_pfad);
}

fn main() {
    let root = std::env::temp_dir().join(format!("osynth-10wh7-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();

    println!("=== OSYNTH 10WH-7 UI Library / Arrangement / Presets / Sampler Benchmark ===");
    bench_1_library(&root);
    bench_2_arrangement(&root);
    bench_3_presets(&root);
    bench_4_sampler_waveform(&root);

    let _ = std::fs::remove_dir_all(&root);
}
