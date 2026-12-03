//! DSP- und Echtzeitprüfungen (`assert_no_alloc`) für OSYNTH L-Faux (OSY-112).
use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::lfo::{
    LFO_MAX_PUNKTE, LFO_WERKS_PRESETS, LfoEinstellung, LfoFilterTyp, LfoPunkt, LfoRate, LfoTriggerModus, lfo_param, lfo_werks_preset,
};
use osynth_modell::EigenGeraet;
use std::sync::atomic::Ordering;

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

const SR: f64 = 48_000.0;

#[test]
fn echtzeit_null_allokationen_inkl_kurventausch_und_midi() {
    let mut e = lfo_werks_preset("Trance Gate · Filter-Gate").unwrap();
    e.pan_an = true;
    e.trigger = LfoTriggerModus::MidiRetrigger;
    let g = EigenGeraet::LfoTool(Box::new(e.clone()));
    let geteilt = Geteilt::neu(&g);
    let mut inst = Instanz::neu(geteilt.clone(), SR, 512);

    // Neue Kurve außerhalb des Audio-Threads vorbereiten
    let neu = EigenGeraet::LfoTool(Box::new(lfo_werks_preset("Trance Gate · 1/16 Klassik").unwrap()));
    let mut l = [0.4f32; 512];
    let mut r = [-0.4f32; 512];
    let mut muell = None;

    for block_n in [1usize, 17, 64, 256, 512] {
        geteilt.abgleichen(&neu);
        assert_no_alloc(|| {
            inst.transport(138.0, true, 1.25);
            inst.midi([0x90, 60, 100]);
            inst.parameter_normiert(lfo_param::FILTER_CUTOFF, 0.42);
            inst.parameter_normiert(lfo_param::TIEFE, 0.9);
            inst.prozess(&mut l[..block_n], &mut r[..block_n], None);
            muell = inst.muell_abholen();
        });
        drop(muell.take());
    }
    assert_no_alloc(|| inst.zuruecksetzen());
    assert!(geteilt.anzeige.lfo.phase.lesen().is_finite());
    assert!(geteilt.anzeige.lfo.wert.lesen().is_finite());
}

#[test]
fn trance_gate_kein_knacken_dank_smooth() {
    // Harte senkrechte Rechteck-Kante (0 -> 1 bei Phase 0.25, 1 -> 0 bei Phase 0.5)
    let punkte = vec![
        LfoPunkt::neu(0.0, 0.0, 0.0),
        LfoPunkt::neu(0.25, 0.0, 0.0),
        LfoPunkt::neu(0.25, 1.0, 0.0),
        LfoPunkt::neu(0.50, 1.0, 0.0),
        LfoPunkt::neu(0.50, 0.0, 0.0),
        LfoPunkt::neu(1.0, 0.0, 0.0),
    ];
    let e_glatt = LfoEinstellung {
        punkte: punkte.clone(),
        sync: true,
        rate_sync: LfoRate::Viertel,
        glaettung_ms: 4.0,
        vol_an: true,
        vol_tiefe: 1.0,
        tiefe: 1.0,
        mix: 1.0,
        ..Default::default()
    };
    let e_hart = LfoEinstellung { glaettung_ms: 0.0, ..e_glatt.clone() };

    let laufen = |e: LfoEinstellung| -> Vec<f32> {
        let t = Geteilt::neu(&EigenGeraet::LfoTool(Box::new(e)));
        let mut inst = Instanz::neu(t, SR, 256);
        let n_gesamt = 24_000; // 0,5 s = 1 Schlag bei 120 BPM = 1 voller Zyklus
        let mut l = vec![1.0f32; n_gesamt];
        let mut r = vec![1.0f32; n_gesamt];
        let mut pos = 0usize;
        while pos < n_gesamt {
            let m = (n_gesamt - pos).min(256);
            let schlag = pos as f64 / (SR * 0.5);
            inst.transport(120.0, true, schlag);
            inst.prozess(&mut l[pos..pos + m], &mut r[pos..pos + m], None);
            pos += m;
        }
        l
    };

    let y_hart = laufen(e_hart);
    let y_glatt = laufen(e_glatt);
    let max_sprung = |v: &[f32]| v.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);

    let sprung_hart = max_sprung(&y_hart);
    let sprung_glatt = max_sprung(&y_glatt);
    assert!(sprung_hart > 0.9, "Ohne Smooth muss die Kante hart springen: {sprung_hart}");
    assert!(sprung_glatt < 0.025, "Mit 4 ms Smooth darf es nicht knacken (max Sprung {sprung_glatt})");
    // Im offenen Bereich (Phase 0.38 = Sample ~9120) erreicht auch das geglättete Gate vollen Pegel
    assert!(y_glatt[9120] > 0.98, "Offenes Gate zu leise: {}", y_glatt[9120]);
    // Im geschlossenen Bereich (Phase 0.75 = Sample ~18000) ist es vollständig zu
    assert!(y_glatt[18000] < 0.01, "Geschlossenes Gate nicht zu: {}", y_glatt[18000]);
}

#[test]
fn exakter_tempo_sync_und_blockgroessen_invarianz() {
    let e = lfo_werks_preset("Trance Gate · 1/16 Klassik").unwrap();
    let rechnen = |block: usize| -> Vec<f32> {
        let t = Geteilt::neu(&EigenGeraet::LfoTool(Box::new(e.clone())));
        let mut inst = Instanz::neu(t, SR, block.max(64));
        let n = 4096;
        let mut l: Vec<f32> = (0..n).map(|i| (i as f32 * 0.05).sin() * 0.6).collect();
        let mut r = l.clone();
        let bpm = 140.0;
        let mut pos = 0;
        while pos < n {
            let m = (n - pos).min(block);
            let schlag = pos as f64 * bpm / (60.0 * SR);
            inst.transport(bpm, true, schlag);
            inst.prozess(&mut l[pos..pos + m], &mut r[pos..pos + m], None);
            pos += m;
        }
        l
    };

    let ref_256 = rechnen(256);
    for block in [1usize, 13, 64] {
        let y = rechnen(block);
        let diff = ref_256.iter().zip(&y).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
        assert!(diff < 1e-5, "Blockgröße {block} weicht ab: max diff = {diff}");
    }
}

#[test]
fn filter_stabilitaet_lp_hp_bp_bei_hoher_resonanz_und_schneller_modulation() {
    for typ in LfoFilterTyp::ALLE {
        let e = LfoEinstellung {
            sync: true,
            rate_sync: LfoRate::Zweiunddreissigstel,
            glaettung_ms: 1.0,
            vol_an: false,
            filter_an: true,
            filter_typ: typ,
            filter_cutoff_hz: 1200.0,
            filter_resonanz: 0.92,
            filter_mod: 1.0,
            tiefe: 1.0,
            mix: 1.0,
            ..Default::default()
        };
        let t = Geteilt::neu(&EigenGeraet::LfoTool(Box::new(e)));
        let mut inst = Instanz::neu(t, SR, 256);
        let mut max_abs = 0.0f32;
        for b in 0..80 {
            let mut l = [0.0f32; 256];
            let mut r = [0.0f32; 256];
            for i in 0..256 {
                let s = (b * 256 + i) as f32;
                // Breitbandiges Testsignal (Mischung aus 120 Hz, 1.5 kHz, 8 kHz)
                let v = 0.25 * (s * 0.015).sin() + 0.25 * (s * 0.19).sin() + 0.25 * (s * 1.05).sin();
                l[i] = v;
                r[i] = v;
            }
            let schlag = (b * 256) as f64 * 140.0 / (60.0 * SR);
            inst.transport(140.0, true, schlag);
            inst.prozess(&mut l, &mut r, None);
            for (&a, &c) in l.iter().zip(&r) {
                assert!(a.is_finite() && c.is_finite(), "Filter {typ:?} wurde NaN/Inf");
                max_abs = max_abs.max(a.abs()).max(c.abs());
            }
        }
        assert!(max_abs > 0.05 && max_abs < 20.0, "Filter {typ:?} instabil oder stumm: max={max_abs}");
    }
}

#[test]
fn pan_dry_wet_midi_retrigger_und_nan_selbstheilung() {
    // 1. Auto-Pan verschiebt Energie zwischen L und R
    let e_pan = lfo_werks_preset("Auto-Pan · 1/8 Ping-Pong").unwrap();
    let t = Geteilt::neu(&EigenGeraet::LfoTool(Box::new(e_pan)));
    let mut inst = Instanz::neu(t, SR, 256);
    let mut l = [0.5f32; 256];
    let mut r = [0.5f32; 256];
    // Phase 0.1 → links (Kurvenwert 0.05)
    inst.transport(120.0, true, 0.1);
    inst.prozess(&mut l, &mut r, None);
    assert!(l[255] > r[255] * 2.0, "Phase 0.1 muss nach links pannen: L={} R={}", l[255], r[255]);
    // Phase 0.7 → rechts (Kurvenwert 0.95)
    let mut l2 = [0.5f32; 256];
    let mut r2 = [0.5f32; 256];
    inst.transport(120.0, true, 0.7);
    for _ in 0..4 {
        l2.fill(0.5);
        r2.fill(0.5);
        inst.prozess(&mut l2, &mut r2, None);
    }
    assert!(r2[255] > l2[255] * 2.0, "Phase 0.7 muss nach rechts pannen: L={} R={}", l2[255], r2[255]);

    // 2. MIDI One-Shot startet erst nach Note-On
    let mut e_midi = LfoEinstellung {
        punkte: vec![LfoPunkt::neu(0.0, 0.0, 0.0), LfoPunkt::neu(1.0, 1.0, 0.0)],
        trigger: LfoTriggerModus::MidiOneShot,
        sync: false,
        rate_hz: 10.0,
        glaettung_ms: 0.0,
        ..Default::default()
    };
    let tm = Geteilt::neu(&EigenGeraet::LfoTool(Box::new(e_midi.clone())));
    let mut im = Instanz::neu(tm.clone(), SR, 256);
    let (mut l, mut r) = ([1.0f32; 256], [1.0f32; 256]);
    im.transport(120.0, false, 0.0);
    im.prozess(&mut l, &mut r, None);
    assert!(!tm.anzeige.lfo.aktiv.load(Ordering::Relaxed), "Ohne Note-On bleibt One-Shot inaktiv");
    l.fill(1.0);
    r.fill(1.0);
    im.midi([0x90, 60, 127]);
    im.prozess(&mut l, &mut r, None);
    assert!(tm.anzeige.lfo.aktiv.load(Ordering::Relaxed), "Nach Note-On läuft One-Shot");
    assert!(l[255] > l[0], "Rampe steigt nach Note-On: {} -> {}", l[0], l[255]);

    // 3. Dry/Wet = 0 lässt Signal unverändert durch
    e_midi.mix = 0.0;
    e_midi.trigger = LfoTriggerModus::Transport;
    let td = Geteilt::neu(&EigenGeraet::LfoTool(Box::new(e_midi)));
    let mut id = Instanz::neu(td, SR, 128);
    let (mut l, mut r) = ([0.75f32; 128], [-0.25f32; 128]);
    id.prozess(&mut l, &mut r, None);
    assert!((l[127] - 0.75).abs() < 1e-6 && (r[127] + 0.25).abs() < 1e-6);

    // 4. NaN/Inf-Selbstheilung auf Filter-Preset
    let ef = lfo_werks_preset("Trance Gate · Filter-Gate").unwrap();
    let tf = Geteilt::neu(&EigenGeraet::LfoTool(Box::new(ef)));
    let mut inf_inst = Instanz::neu(tf, SR, 64);
    let (mut l, mut r) = ([f32::NAN; 64], [f32::INFINITY; 64]);
    inf_inst.prozess(&mut l, &mut r, None);
    assert!(l.iter().all(|v| v.is_finite()) && r.iter().all(|v| v.is_finite()));
    l.fill(0.5);
    r.fill(0.5);
    inf_inst.prozess(&mut l, &mut r, None);
    assert!(l.iter().all(|v| v.is_finite()) && r.iter().all(|v| v.is_finite()));

    // 5. Alle 36 Werks-Presets rechnen sauber ohne NaN
    assert_eq!(LFO_WERKS_PRESETS.len(), 36);
    for info in LFO_WERKS_PRESETS {
        let ep = lfo_werks_preset(info.name).unwrap();
        let tp = Geteilt::neu(&EigenGeraet::LfoTool(Box::new(ep)));
        let mut ip = Instanz::neu(tp, SR, 128);
        let (mut l, mut r) = ([0.5f32; 128], [0.5f32; 128]);
        ip.transport(128.0, true, 0.5);
        ip.prozess(&mut l, &mut r, None);
        assert!(l.iter().all(|v| v.is_finite()) && r.iter().all(|v| v.is_finite()), "{}", info.name);
    }
}

#[test]
fn alle_36_werks_presets_zero_alloc_und_klickfrei() {
    assert_eq!(LFO_WERKS_PRESETS.len(), 36);
    let start = EigenGeraet::LfoTool(Box::new(LfoEinstellung::default()));
    let geteilt = Geteilt::neu(&start);
    let mut inst = Instanz::neu(geteilt.clone(), SR, 256);

    for info in LFO_WERKS_PRESETS {
        let ep = lfo_werks_preset(info.name).unwrap_or_else(|| panic!("Preset fehlt: {}", info.name));
        assert!(ep.punkte.len() >= 2 && ep.punkte.len() <= LFO_MAX_PUNKTE, "{}", info.name);
        assert!(ep.glaettung_ms >= 2.0, "{} muss Glättung >= 2 ms haben", info.name);

        let neu = EigenGeraet::LfoTool(Box::new(ep.clone()));
        geteilt.abgleichen(&neu);

        // Live-Wechsel + Verarbeitung mehrerer Blöcke streng allokationsfrei
        let mut muell = None;
        let mut l_rt = [0.4f32; 256];
        let mut r_rt = [-0.4f32; 256];
        assert_no_alloc(|| {
            inst.transport(128.0, true, 0.25);
            inst.prozess(&mut l_rt, &mut r_rt, None);
            muell = inst.muell_abholen();
        });
        drop(muell.take());
        assert!(l_rt.iter().all(|v| v.is_finite()) && r_rt.iter().all(|v| v.is_finite()), "RT-Block NaN/Inf in {}", info.name);

        // Separater Klick- und Pegeltest über einen halben Takt (ca. 0,94 s bei 128 BPM)
        let tp = Geteilt::neu(&neu);
        let mut ip = Instanz::neu(tp, SR, 256);
        let n_bloecke = 180usize; // 180 * 256 = 46080 Samples ≈ 0,96 s
        let mut prev_l: Option<f32> = None;
        let mut prev_r: Option<f32> = None;
        let mut max_sprung = 0.0f32;
        let mut max_abs = 0.0f32;
        let mut l = [0.0f32; 256];
        let mut r = [0.0f32; 256];

        for b in 0..n_bloecke {
            for k in 0..256 {
                let s = if ep.filter_an {
                    // Sauberer 220-Hz-Sinus für Filter-Presets (max. natürlicher Sample-Sprung ~0.014)
                    let ph = (b * 256 + k) as f32 / SR as f32;
                    (std::f32::consts::TAU * 220.0 * ph).sin() * 0.5
                } else {
                    // Konstanter Gleichpegel misst jede Hüllkurven-/Pan-Kante direkt
                    0.5
                };
                l[k] = s;
                r[k] = s;
            }
            let schlag = (b * 256) as f64 * 128.0 / (60.0 * SR);
            ip.transport(128.0, true, schlag);
            assert_no_alloc(|| {
                ip.prozess(&mut l, &mut r, None);
            });
            // Nach 4 ms Einschwingzeit (Block 0) Klickfreiheit prüfen
            for k in 0..256 {
                let a = l[k];
                let c = r[k];
                assert!(a.is_finite() && c.is_finite(), "NaN/Inf in {}", info.name);
                max_abs = max_abs.max(a.abs()).max(c.abs());
                if b >= 2 {
                    if let Some(pl) = prev_l {
                        max_sprung = max_sprung.max((a - pl).abs());
                    }
                    if let Some(pr) = prev_r {
                        max_sprung = max_sprung.max((c - pr).abs());
                    }
                }
                prev_l = Some(a);
                prev_r = Some(c);
            }
        }
        assert!(max_abs > 0.01 && max_abs < 12.0, "{} unplausibler Pegel: {max_abs}", info.name);
        let grenze = if ep.filter_an { 0.25 } else { 0.04 };
        assert!(
            max_sprung < grenze,
            "{} knackt: max Sample-Sprung = {max_sprung:.4} (Grenze {grenze})",
            info.name
        );
    }
}
