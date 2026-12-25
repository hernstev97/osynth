//! Reproduzierbarer CPU-Skalierungs-Benchmark für Automation, Pianoroll und CC-Spur (ohne GPU, stumm).
//!
//! Aufruf:
//! `cargo run --release -p osynth --example editor_scaling_bench`
use eframe::egui::{self, Event, Id, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use osynth::anschlagspur;
use osynth::automation::kurvenpunkte::{self, Editor, Modus};
use osynth::bearbeiten as b;
use osynth::pianoroll::{Pianoroll, RollDaten};
use osynth::raster::{RasterWahl, Zeitachse};
use osynth::reglerspur::{self, Wahl};
use osynth::theme;
use osynth_engine::Status;
use osynth_modell::{ClipInhalt, Kurvenform, MidiClip, Note, Projekt, Punkt, ReglerArt, ReglerPunkt, ReglerSpur, SpurArt};
use std::hint::black_box;
use std::time::{Duration, Instant};

struct Statistik {
    iters: usize,
    p50_ms: f64,
    p95_ms: f64,
    max_ms: f64,
}

fn messen_zeiten(min_iters: usize, max_iters: usize, budget: Duration, mut f: impl FnMut()) -> Statistik {
    // Warmup
    let w0 = Instant::now();
    f();
    if w0.elapsed() < Duration::from_millis(20) {
        for _ in 0..4 {
            f();
        }
    }

    let mut ms = Vec::with_capacity(max_iters);
    let gesamt = Instant::now();
    while ms.len() < max_iters && (ms.len() < min_iters || gesamt.elapsed() < budget) {
        let t0 = Instant::now();
        f();
        ms.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    ms.sort_by(|a, b| a.total_cmp(b));
    let n = ms.len();
    Statistik {
        iters: n,
        p50_ms: ms[n / 2],
        p95_ms: ms[((n - 1) * 95) / 100],
        max_ms: ms[n - 1],
    }
}

fn eingabe(mut events: Vec<Event>, modifiers: Modifiers, t: f64) -> RawInput {
    if modifiers != Modifiers::NONE {
        events.insert(0, Event::ModifiersChanged(modifiers));
    }
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))),
        time: Some(t),
        predicted_dt: 1.0 / 60.0,
        events,
        ..Default::default()
    }
}

fn formen_zaehlen(ctx: &egui::Context, out: &egui::FullOutput) -> (usize, usize, usize) {
    let shapes = out.shapes.len();
    let prims = ctx.tessellate(out.shapes.clone(), out.pixels_per_point);
    let mut verts = 0usize;
    let mut tris = 0usize;
    for p in &prims {
        if let egui::epaint::Primitive::Mesh(m) = &p.primitive {
            verts += m.vertices.len();
            tris += m.indices.len() / 3;
        }
    }
    (shapes, verts, tris)
}

fn drucke_ui(name: &str, st: &Statistik, (shapes, verts, tris): (usize, usize, usize)) {
    println!(
        "{:<32} p50={:8.3}ms  p95={:8.3}ms  max={:8.3}ms  (n={:2}) | shapes={:5} verts={:6} tris={:6}",
        name, st.p50_ms, st.p95_ms, st.max_ms, st.iters, shapes, verts, tris
    );
}

fn drucke_op(name: &str, st: &Statistik) {
    println!(
        "{:<32} p50={:8.3}ms  p95={:8.3}ms  max={:8.3}ms  (n={:2})",
        name, st.p50_ms, st.p95_ms, st.max_ms, st.iters
    );
}

// =========================================================================
// Case 1: Automation Curves (10,000 points, 2,000 selected, 4-bar viewport)
// =========================================================================

fn auto_punkte(n: usize) -> Vec<Punkt> {
    (0..n)
        .map(|i| {
            let s = i as f64 * 0.1;
            let w = 0.5 + 0.35 * (s * 0.37).sin();
            let form = match i % 50 {
                10 => Kurvenform::Bogen { biegung: 0.45 },
                25 => Kurvenform::SBogen { biegung: -0.35 },
                40 => Kurvenform::Sprung,
                _ => Kurvenform::Linear,
            };
            Punkt { schlag: s, wert: w, form }
        })
        .collect()
}

fn bench_automation() {
    println!("\n--- Case 1: Automation Curves (10,000 points, 2,000 selected, 4-bar view) ---");
    let projekt = Projekt::neu("AutoBench", 120.0);
    let takte = projekt.zeitkarte();
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 54.0));
    // 4 Takte = 16 Schläge (400..416) auf 1280 px => 80 px/Schlag
    let achse = Zeitachse { px_pro_schlag: 80.0, links: 400.0 };
    let raster = RasterWahl::default();
    let wert_text = |w: f64| format!("{:.0} %", w * 100.0);
    let fl = kurvenpunkte::Flaeche {
        rect,
        achse: &achse,
        raster,
        takte: &takte,
        modus: Modus::Zeiger,
        farbe: theme::amber(),
        ruhe: Some(0.5),
        gedimmt: false,
        schalter: false,
        aktiv: true,
        wert_text: &wert_text,
    };

    // 1a: Zoomed-in 4-bar render frame
    {
        let ctx = egui::Context::default();
        theme::einrichten(&ctx);
        let mut punkte = auto_punkte(10_000);
        let mut ed = Editor::default();
        ed.auswahl = (3500..5500).collect();
        let mut t = 0.0;
        let mut last_geo = (0, 0, 0);
        let st = messen_zeiten(5, 60, Duration::from_millis(1200), || {
            t += 1.0 / 60.0;
            let mut out = ctx.run_ui(eingabe(vec![], Modifiers::NONE, t), |ui| {
                let aw = ed.zeigen(ui, Id::unique("bench-auto-render"), &fl, &mut punkte);
                black_box(aw);
            });
            last_geo = formen_zaehlen(&ctx, &out);
            out.textures_delta.clear();
        });
        drucke_ui("auto_render_10k_sel2k_4bar", &st, last_geo);
    }

    // 1b: Single pointer-drag pixel update (2,000 selected out of 10,000 -> O(N^3) before)
    {
        let ctx = egui::Context::default();
        theme::einrichten(&ctx);
        let mut punkte = auto_punkte(10_000);
        let mut ed = Editor::default();
        ed.auswahl = (3500..5500).collect();
        let griff_idx = 4050usize;
        let start_pos = fl.lage(&punkte[griff_idx]);
        let start_wert = punkte[griff_idx].wert;

        // Press & start drag on selected point (delta > egui max_click_dist)
        let mut t = 0.0;
        for ev in [
            vec![],
            vec![Event::PointerMoved(start_pos)],
            vec![Event::PointerButton { pos: start_pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }],
            vec![Event::PointerMoved(start_pos + vec2(10.0, -8.0))],
        ] {
            t += 1.0 / 60.0;
            let mut out = ctx.run_ui(eingabe(ev, Modifiers::NONE, t), |ui| {
                ed.zeigen(ui, Id::unique("bench-auto-drag"), &fl, &mut punkte);
            });
            out.textures_delta.clear();
        }
        assert!(ed.zieht(), "Automation-Drag muss aktiv sein");
        assert!((punkte[griff_idx].wert - start_wert).abs() > 1e-4, "Punkt muss verschoben worden sein");

        let mut step = 0usize;
        let mut last_geo = (0, 0, 0);
        let st = messen_zeiten(3, 50, Duration::from_millis(1200), || {
            step += 1;
            t += 1.0 / 60.0;
            let dx = 10.0 + (step % 20) as f32 * 0.5;
            let dy = -8.0 + (step % 10) as f32 * 0.5;
            let p = start_pos + vec2(dx, dy);
            let mut out = ctx.run_ui(eingabe(vec![Event::PointerMoved(p)], Modifiers::NONE, t), |ui| {
                let aw = ed.zeigen(ui, Id::unique("bench-auto-drag"), &fl, &mut punkte);
                black_box(aw);
            });
            last_geo = formen_zaehlen(&ctx, &out);
            out.textures_delta.clear();
        });
        drucke_ui("auto_drag_10k_sel2k", &st, last_geo);
    }

    // 1c: Hover hit-test frame (moving cursor across visible points)
    {
        let ctx = egui::Context::default();
        theme::einrichten(&ctx);
        let mut punkte = auto_punkte(10_000);
        let mut ed = Editor::default();
        ed.auswahl = (3500..5500).collect();
        let mut t = 0.0;
        let mut step = 0usize;
        let mut last_geo = (0, 0, 0);
        let st = messen_zeiten(5, 60, Duration::from_millis(1200), || {
            step += 1;
            t += 1.0 / 60.0;
            let idx = 4010 + (step % 140);
            let p = fl.lage(&punkte[idx]);
            let mut out = ctx.run_ui(eingabe(vec![Event::PointerMoved(p)], Modifiers::NONE, t), |ui| {
                let aw = ed.zeigen(ui, Id::unique("bench-auto-hover"), &fl, &mut punkte);
                black_box(aw);
            });
            last_geo = formen_zaehlen(&ctx, &out);
            out.textures_delta.clear();
        });
        drucke_ui("auto_hover_10k_sel2k", &st, last_geo);
    }

    // 1d: Rubber-band marquee drag frame (Shift + drag with 2,000 selected)
    {
        let ctx = egui::Context::default();
        theme::einrichten(&ctx);
        let mut punkte = auto_punkte(10_000);
        let mut ed = Editor::default();
        ed.auswahl = (3500..5500).collect();
        let shift = Modifiers { shift: true, ..Default::default() };
        let start_pos = pos2(12.0, 4.0);
        let mut t = 0.0;
        for ev in [
            vec![],
            vec![Event::PointerMoved(start_pos)],
            vec![Event::PointerButton { pos: start_pos, button: PointerButton::Primary, pressed: true, modifiers: shift }],
            vec![Event::PointerMoved(pos2(300.0, 50.0))],
        ] {
            t += 1.0 / 60.0;
            let mut out = ctx.run_ui(eingabe(ev, shift, t), |ui| {
                ed.zeigen(ui, Id::unique("bench-auto-marquee"), &fl, &mut punkte);
            });
            out.textures_delta.clear();
        }
        assert!(ed.zieht(), "Gummiband-Drag muss aktiv sein");
        assert!(ed.auswahl.len() >= 2000, "Gummiband muss vorherige 2000 Auswahl behalten");
        let mut step = 0usize;
        let mut last_geo = (0, 0, 0);
        let st = messen_zeiten(5, 50, Duration::from_millis(1200), || {
            step += 1;
            t += 1.0 / 60.0;
            let p = pos2(400.0 + (step % 40) as f32 * 10.0, 50.0);
            let mut out = ctx.run_ui(eingabe(vec![Event::PointerMoved(p)], shift, t), |ui| {
                let aw = ed.zeigen(ui, Id::unique("bench-auto-marquee"), &fl, &mut punkte);
                black_box(aw);
            });
            last_geo = formen_zaehlen(&ctx, &out);
            out.textures_delta.clear();
        });
        drucke_ui("auto_marquee_10k_sel2k", &st, last_geo);
    }

    // 1e: entf (delete 2,000 selected out of 10,000)
    {
        let basis = auto_punkte(10_000);
        let auswahl: Vec<usize> = (3500..5500).collect();
        let st = messen_zeiten(5, 40, Duration::from_millis(1000), || {
            let mut punkte = basis.clone();
            let mut ed = Editor::default();
            ed.auswahl = auswahl.clone();
            assert!(ed.entf(&mut punkte));
            assert_eq!(punkte.len(), 8_000);
            black_box(punkte.len());
        });
        drucke_op("auto_entf_10k_sel2k", &st);
    }
}

// =========================================================================
// Case 2: Piano Roll (25k & 50k notes, Ctrl+A all selected, velocity open)
// =========================================================================

fn midi_noten(n: usize) -> Vec<Note> {
    // 128 Takte = 512 Schläge; Noten gleichmäßig verteilt auf 36 Halbtöne (48..84)
    let gesamt_schlaege = 512.0;
    (0..n)
        .map(|i| {
            let start = (i as f64 / n as f64) * gesamt_schlaege;
            let tonhoehe = 48 + (i % 36) as u8;
            let anschlag = 40 + ((i * 7) % 88) as u8;
            Note { tonhoehe, start, laenge: 0.2, anschlag, kanal: 0, stumm: i % 37 == 0 }
        })
        .collect()
}

fn roll_projekt(noten: Vec<Note>) -> (Projekt, String) {
    let mut p = Projekt::neu("RollBench", 120.0);
    let s = p.spur_hinzufuegen("Synth", SpurArt::Midi);
    let cid = s
        .clip_hinzufuegen("Dense", 0.0, 512.0, ClipInhalt::Midi(MidiClip { noten, regler: Vec::new(), skala: None }))
        .id
        .clone();
    (p, cid)
}

fn bench_pianoroll_groesse(n: usize, tag: &str) {
    let noten = midi_noten(n);
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 600.0));
    let status = Status::default();

    // 2a: Zoomed 4-bar render frame (Ctrl+A all selected, velocity lane open)
    {
        let (mut p, cid) = roll_projekt(noten.clone());
        let ctx = egui::Context::default();
        theme::einrichten(&ctx);
        let mut roll = Pianoroll::default();
        roll.oeffnen(&cid);
        roll.anschlag_an = true;
        roll.anschlag_h = 120.0;
        // Erstes Bild damit angepasst_fuer gesetzt wird
        let mut akt = Vec::new();
        let mut out = ctx.run_ui(eingabe(vec![], Modifiers::NONE, 0.0), |ui| {
            roll.zeichnen(ui, rect, RollDaten { projekt: &mut p, status: &status, aktionen: &mut akt });
        });
        out.textures_delta.clear();
        // 4 Takte (Schlag 200..216) auf ~1216 px => 76 px/Schlag, alle 36 Halbtöne sichtbar
        roll.achse = Zeitachse { px_pro_schlag: 76.0, links: 200.0 };
        roll.zeile_h = 12.0;
        roll.oben = 84.0;
        roll.auswahl = (0..n).collect();

        let mut t = 0.0;
        let mut last_geo = (0, 0, 0);
        let st = messen_zeiten(5, 50, Duration::from_millis(1200), || {
            t += 1.0 / 60.0;
            akt.clear();
            let mut out = ctx.run_ui(eingabe(vec![], Modifiers::NONE, t), |ui| {
                roll.zeichnen(ui, rect, RollDaten { projekt: &mut p, status: &status, aktionen: &mut akt });
            });
            last_geo = formen_zaehlen(&ctx, &out);
            out.textures_delta.clear();
        });
        drucke_ui(&format!("roll_render_{tag}_all_sel"), &st, last_geo);
    }

    // 2b: Rubber-band drag frame (Shift + marquee while all notes selected)
    {
        let (mut p, cid) = roll_projekt(noten.clone());
        let ctx = egui::Context::default();
        theme::einrichten(&ctx);
        let mut roll = Pianoroll::default();
        roll.oeffnen(&cid);
        roll.anschlag_an = true;
        roll.anschlag_h = 120.0;
        let mut akt = Vec::new();
        let mut out = ctx.run_ui(eingabe(vec![], Modifiers::NONE, 0.0), |ui| {
            roll.zeichnen(ui, rect, RollDaten { projekt: &mut p, status: &status, aktionen: &mut akt });
        });
        out.textures_delta.clear();
        roll.achse = Zeitachse { px_pro_schlag: 76.0, links: 200.0 };
        roll.zeile_h = 12.0;
        roll.oben = 86.0;
        // Alle außer einer sichtbaren Note gewählt, damit Shift+Gummiband nachweislich trifft
        let idx_probe = (n * 208) / 512;
        roll.auswahl = (0..n).filter(|&i| i != idx_probe).collect();

        // Start in leerer Zeile ganz oben (Tonhöhe 85 hat keine Noten -> garantiert Gummiband)
        let g = roll.gitter();
        let start_pos = pos2(g.min.x + 8.0, g.min.y + 4.0);
        let shift = Modifiers { shift: true, ..Default::default() };
        let mut t = 0.0;
        for ev in [
            vec![],
            vec![Event::PointerMoved(start_pos)],
            vec![Event::PointerButton { pos: start_pos, button: PointerButton::Primary, pressed: true, modifiers: shift }],
            vec![Event::PointerMoved(pos2(g.max.x - 10.0, g.max.y - 10.0))],
        ] {
            t += 1.0 / 60.0;
            akt.clear();
            let mut out = ctx.run_ui(eingabe(ev, shift, t), |ui| {
                roll.zeichnen(ui, rect, RollDaten { projekt: &mut p, status: &status, aktionen: &mut akt });
            });
            out.textures_delta.clear();
        }
        assert_eq!(roll.auswahl.len(), n, "Pianoroll-Gummiband muss die fehlende Note hinzugefügt haben");

        let mut step = 0usize;
        let mut last_geo = (0, 0, 0);
        let st = messen_zeiten(3, 40, Duration::from_millis(1200), || {
            step += 1;
            t += 1.0 / 60.0;
            akt.clear();
            let p_pos = pos2(g.min.x + 300.0 + (step % 30) as f32 * 20.0, g.max.y - 10.0);
            let mut out = ctx.run_ui(eingabe(vec![Event::PointerMoved(p_pos)], shift, t), |ui| {
                roll.zeichnen(ui, rect, RollDaten { projekt: &mut p, status: &status, aktionen: &mut akt });
            });
            last_geo = formen_zaehlen(&ctx, &out);
            out.textures_delta.clear();
        });
        drucke_ui(&format!("roll_marquee_{tag}_all_sel"), &st, last_geo);
    }

    // 2c: Editing ops (noten_loeschen, noten_teilen, noten_kleben, anschlagspur)
    let alle: Vec<usize> = (0..n).collect();
    {
        let st = messen_zeiten(3, 25, Duration::from_millis(1000), || {
            let mut v = noten.clone();
            b::noten_loeschen(&mut v, &alle);
            assert!(v.is_empty());
            black_box(v.len());
        });
        drucke_op(&format!("roll_noten_loeschen_{tag}"), &st);
    }
    {
        let st = messen_zeiten(3, 25, Duration::from_millis(1000), || {
            let mut v = noten.clone();
            let neu = b::noten_teilen(&mut v, &alle, 200.05);
            black_box(neu.len());
        });
        drucke_op(&format!("roll_noten_teilen_{tag}"), &st);
    }
    {
        let st = messen_zeiten(3, 25, Duration::from_millis(1000), || {
            let mut v = noten.clone();
            let neu = b::noten_kleben(&mut v, &alle);
            assert_eq!(neu.len(), 36);
            black_box(neu.len());
        });
        drucke_op(&format!("roll_noten_kleben_{tag}"), &st);
    }
    {
        let sp = anschlagspur::Spur {
            rect: Rect::from_min_size(pos2(64.0, 480.0), vec2(1216.0, 108.0)),
            achse: Zeitachse { px_pro_schlag: 76.0, links: 200.0 },
            clip_pos: 0.0,
        };
        let idx_mitte = (n * 208) / 512;
        let ziel = sp.spitze(&noten[idx_mitte]);
        let st = messen_zeiten(5, 50, Duration::from_millis(800), || {
            let hit = sp.treffer(&noten, &alle, ziel);
            assert!(hit.is_some());
            black_box(hit);
        });
        drucke_op(&format!("roll_anschlag_treffer_{tag}"), &st);
    }
    {
        let st = messen_zeiten(3, 25, Duration::from_millis(800), || {
            let mut v = noten.clone();
            let g = anschlagspur::linie(&mut v, &alle, (200.0, 40.0), (216.0, 120.0));
            assert!(!g.is_empty());
            black_box(g.len());
        });
        drucke_op(&format!("roll_anschlag_linie_{tag}"), &st);
    }
}

fn bench_pianoroll() {
    println!("\n--- Case 2: Piano Roll (25k & 50k MIDI notes, Ctrl+A, velocity lane open) ---");
    bench_pianoroll_groesse(25_000, "25k");
    bench_pianoroll_groesse(50_000, "50k");
}

// =========================================================================
// Case 3: CC Lane (10,000 points, 2,000 selected, 4-bar viewport)
// =========================================================================

fn cc_spur(n: usize) -> ReglerSpur {
    let punkte = (0..n)
        .map(|i| {
            let zeit = i as f64 * 0.1;
            let wert = (64.0 + 55.0 * (zeit * 0.41).sin()).round().clamp(0.0, 127.0) as u16;
            ReglerPunkt { zeit, wert }
        })
        .collect();
    ReglerSpur { art: ReglerArt::MODULATION, kanal: 0, punkte }
}

fn bench_cc_lane() {
    println!("\n--- Case 3: CC Lane (10,000 points, 2,000 selected, 4-bar view) ---");
    let skala_r = Rect::from_min_size(pos2(0.0, 0.0), vec2(64.0, 120.0));
    let bereich = Rect::from_min_size(pos2(64.0, 0.0), vec2(1216.0, 120.0));
    let fl = reglerspur::Flaeche {
        rect: bereich.shrink2(vec2(0.0, 6.0)),
        achse: Zeitachse { px_pro_schlag: 76.0, links: 400.0 },
        null: 0.0,
        art: ReglerArt::MODULATION,
    };
    let clip_len = 1000.0;

    // 3a: Zoomed 4-bar render frame (reglerspur::malen)
    {
        let ctx = egui::Context::default();
        theme::einrichten(&ctx);
        let spur = cc_spur(10_000);
        let mut z = reglerspur::Zustand::default();
        z.waehlen(Wahl::Regler(ReglerArt::MODULATION));
        z.auswahl = (3500..5500).collect();

        let mut t = 0.0;
        let mut last_geo = (0, 0, 0);
        let st = messen_zeiten(5, 60, Duration::from_millis(1200), || {
            t += 1.0 / 60.0;
            let mut out = ctx.run_ui(eingabe(vec![], Modifiers::NONE, t), |ui| {
                let pa = ui.painter();
                let ppp = ui.ctx().pixels_per_point();
                reglerspur::malen(
                    &reglerspur::Bild { pa, ppp, skala: skala_r, bereich, fl, clip_len, farbe: theme::amber() },
                    Some(&spur),
                    &z,
                );
            });
            last_geo = formen_zaehlen(&ctx, &out);
            out.textures_delta.clear();
        });
        drucke_ui("cc_render_10k_sel2k_4bar", &st, last_geo);
    }

    // 3b: Drag frame (dragging 2,000 selected CC points via bedienen)
    {
        let ctx = egui::Context::default();
        theme::einrichten(&ctx);
        let mut midi = MidiClip { noten: Vec::new(), regler: vec![cc_spur(10_000)], skala: None };
        let mut z = reglerspur::Zustand::default();
        z.waehlen(Wahl::Regler(ReglerArt::MODULATION));
        let mut noten_auswahl = Vec::new();
        let start_pos = fl.pos(&midi.regler[0].punkte[4050]);

        // Erstes Bild bindet clip-1 (sonst leert bedienen die Auswahl beim Clip-Wechsel)
        let mut t = 0.0;
        {
            let mut out = ctx.run_ui(eingabe(vec![], Modifiers::NONE, t), |ui| {
                z.bedienen(ui, bereich, &fl, "clip-1", &mut midi, false, Some(0.25), &mut noten_auswahl);
            });
            out.textures_delta.clear();
        }
        z.auswahl = (3500..5500).collect();

        for ev in [
            vec![Event::PointerMoved(start_pos)],
            vec![Event::PointerButton { pos: start_pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }],
            vec![Event::PointerMoved(start_pos + vec2(10.0, -8.0))],
        ] {
            t += 1.0 / 60.0;
            let mut out = ctx.run_ui(eingabe(ev, Modifiers::NONE, t), |ui| {
                z.bedienen(ui, bereich, &fl, "clip-1", &mut midi, false, Some(0.25), &mut noten_auswahl);
            });
            out.textures_delta.clear();
        }
        assert!(z.zieht(), "CC-Drag muss aktiv sein");
        assert_eq!(z.auswahl.len(), 2000, "CC-Drag muss alle 2000 gewählten Punkte verschieben");

        let mut step = 0usize;
        let mut last_geo = (0, 0, 0);
        let st = messen_zeiten(5, 50, Duration::from_millis(1200), || {
            step += 1;
            t += 1.0 / 60.0;
            let p = start_pos + vec2(10.0 + (step % 20) as f32 * 0.5, -8.0 + (step % 10) as f32 * 0.5);
            let mut out = ctx.run_ui(eingabe(vec![Event::PointerMoved(p)], Modifiers::NONE, t), |ui| {
                z.bedienen(ui, bereich, &fl, "clip-1", &mut midi, false, Some(0.25), &mut noten_auswahl);
                let pa = ui.painter();
                let ppp = ui.ctx().pixels_per_point();
                reglerspur::malen(
                    &reglerspur::Bild { pa, ppp, skala: skala_r, bereich, fl, clip_len, farbe: theme::amber() },
                    midi.regler_spur(ReglerArt::MODULATION),
                    &z,
                );
            });
            last_geo = formen_zaehlen(&ctx, &out);
            out.textures_delta.clear();
        });
        drucke_ui("cc_drag_10k_sel2k", &st, last_geo);
    }

    // 3c: Marquee drag frame (Shift + rubber-band with 2,000 selected)
    {
        let ctx = egui::Context::default();
        theme::einrichten(&ctx);
        let mut midi = MidiClip { noten: Vec::new(), regler: vec![cc_spur(10_000)], skala: None };
        let mut z = reglerspur::Zustand::default();
        z.waehlen(Wahl::Regler(ReglerArt::MODULATION));
        let mut noten_auswahl = Vec::new();
        let shift = Modifiers { shift: true, ..Default::default() };
        let start_pos = pos2(bereich.min.x + 8.0, bereich.min.y + 4.0);

        // Erstes Bild bindet clip-1 (sonst leert bedienen die Auswahl beim Clip-Wechsel)
        let mut t = 0.0;
        {
            let mut out = ctx.run_ui(eingabe(vec![], Modifiers::NONE, t), |ui| {
                z.bedienen(ui, bereich, &fl, "clip-1", &mut midi, false, Some(0.25), &mut noten_auswahl);
            });
            out.textures_delta.clear();
        }
        // 2,000 Punkte vor dem Sichtbereich gewählt, damit Shift+Gummiband 160 neue Punkte hinzufügt
        z.auswahl = (0..2000).collect();

        for ev in [
            vec![Event::PointerMoved(start_pos)],
            vec![Event::PointerButton { pos: start_pos, button: PointerButton::Primary, pressed: true, modifiers: shift }],
            vec![Event::PointerMoved(pos2(bereich.min.x + 400.0, bereich.max.y - 6.0))],
        ] {
            t += 1.0 / 60.0;
            let mut out = ctx.run_ui(eingabe(ev, shift, t), |ui| {
                z.bedienen(ui, bereich, &fl, "clip-1", &mut midi, false, Some(0.25), &mut noten_auswahl);
            });
            out.textures_delta.clear();
        }
        assert!(z.zieht(), "CC-Marquee muss aktiv sein");
        assert!(z.auswahl.len() > 2000, "CC-Marquee muss neue Punkte zu den 2000 vorhandenen hinzufügen");

        let mut step = 0usize;
        let mut last_geo = (0, 0, 0);
        let st = messen_zeiten(5, 50, Duration::from_millis(1200), || {
            step += 1;
            t += 1.0 / 60.0;
            let p = pos2(bereich.min.x + 300.0 + (step % 30) as f32 * 20.0, bereich.max.y - 6.0);
            let mut out = ctx.run_ui(eingabe(vec![Event::PointerMoved(p)], shift, t), |ui| {
                z.bedienen(ui, bereich, &fl, "clip-1", &mut midi, false, Some(0.25), &mut noten_auswahl);
                let pa = ui.painter();
                let ppp = ui.ctx().pixels_per_point();
                reglerspur::malen(
                    &reglerspur::Bild { pa, ppp, skala: skala_r, bereich, fl, clip_len, farbe: theme::amber() },
                    midi.regler_spur(ReglerArt::MODULATION),
                    &z,
                );
            });
            last_geo = formen_zaehlen(&ctx, &out);
            out.textures_delta.clear();
        });
        drucke_ui("cc_marquee_10k_sel2k", &st, last_geo);
    }

    // 3d: Delete (punkte_loeschen) 2,000 selected out of 10,000
    {
        let basis = cc_spur(10_000);
        let auswahl: Vec<usize> = (3500..5500).collect();
        let st = messen_zeiten(5, 40, Duration::from_millis(1000), || {
            let mut r = basis.clone();
            reglerspur::punkte_loeschen(&mut r, &auswahl);
            assert_eq!(r.punkte.len(), 8_000);
            black_box(r.punkte.len());
        });
        drucke_op("cc_delete_10k_sel2k", &st);
    }
}

fn main() {
    println!("=== OSYNTH Editor Scaling Benchmark (headless egui::Context, --release) ===");
    bench_automation();
    bench_pianoroll();
    bench_cc_lane();
}
