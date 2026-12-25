//! Umfassende DSP-, Echtzeit- (`assert_no_alloc`) und Funktionsprüfungen für den OSYNTH Sampler (OSY-99).
//! Alles rechnet offline und stumm.
use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use osynth_geraete::sampler::{SamplerAudio, SamplerDaten, optimieren};
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::sampler::*;
use osynth_modell::{EigenArt, EigenGeraet};
use std::f64::consts::TAU;
use std::sync::Arc;

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

const SR: f64 = 48_000.0;

fn sinus_audio(freq: f64, frames: usize, amp: f32) -> Arc<SamplerAudio> {
    let x: Vec<f32> = (0..frames).map(|i| (TAU * freq * i as f64 / SR).sin() as f32 * amp).collect();
    Arc::new(SamplerAudio::neu(&x, &x, SR as u32))
}

fn sampler_mit(e: SamplerEinstellung, audio: Arc<SamplerAudio>, slices: &[f64]) -> (Arc<Geteilt>, Instanz) {
    let g = Geteilt::neu(&EigenGeraet::Sampler(Box::new(e)));
    g.sampler_bruecke.as_ref().unwrap().setzen(Some(SamplerDaten { audio, slices: slices.into(), gedehnt: false }));
    let inst = Instanz::neu(g.clone(), SR, 512);
    (g, inst)
}

fn rendern(inst: &mut Instanz, frames: usize, block: usize) -> (Vec<f32>, Vec<f32>) {
    let mut ol = vec![0.0f32; frames];
    let mut or = vec![0.0f32; frames];
    let mut off = 0;
    while off < frames {
        let m = (frames - off).min(block);
        inst.prozess(&mut ol[off..off + m], &mut or[off..off + m], None);
        off += m;
    }
    (ol, or)
}

fn rms(x: &[f32]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>() / x.len() as f64).sqrt()
}

/// Pflichtnachweis `AGENTS.md` §2: 16 Stimmen mit Filter (Drive + 2× OS), LFO 1/2, Mod-Matrix,
/// Sustain, Pitchbend und Sample-Tausch laufen vollständig ohne Heap-Allokation im Audio-Thread.
#[test]
fn echtzeit_keine_allokation_bei_16_stimmen_und_sampletausch() {
    let mut e = SamplerEinstellung::default();
    e.filter_an = true;
    e.filter_typ = SamplerFilterTyp::Lp24Fett;
    e.filter_cutoff_hz = 2400.0;
    e.filter_reso = 0.55;
    e.filter_drive = 0.45;
    e.lfo[0].an = true;
    e.lfo[0].rate_hz = 4.0;
    e.lfo[0].ziel = ModZiel::FilterCutoff;
    e.lfo[0].tiefe = 0.3;
    e.lfo[1].an = true;
    e.lfo[1].sync = true;
    e.lfo[1].ziel = ModZiel::AmpPan;
    e.lfo[1].tiefe = 0.4;
    e.mod_matrix[0] = ModSlot { quelle: ModQuelle::Anschlag, via: ModQuelle::Aus, ziel: ModZiel::FilterCutoff, tiefe: 0.4, via_min: 0.0 };

    let a1 = sinus_audio(220.0, 48_000, 0.4);
    let a2 = sinus_audio(330.0, 48_000, 0.4);
    let (g, mut inst) = sampler_mit(e, a1, &[]);
    let neu_daten = SamplerDaten { audio: a2, slices: Box::new([]), gedehnt: false };

    let mut l = vec![0.0f32; 256];
    let mut r = vec![0.0f32; 256];
    let mut muell_gefunden = false;

    // Daten-Tausch außerhalb vorbereiten (Box::new passiert außerhalb assert_no_alloc)
    // Erster Lauf: 16 Stimmen + Sustain + Pitchbend + Modwheel -> null Allokation!
    let mut abfall = Vec::with_capacity(8);
    assert_no_alloc(|| {
        inst.transport(128.0, true, 0.0);
        inst.midi([0xB0, 64, 127]); // Sustain an
        inst.midi([0xB0, 1, 90]);   // Modwheel
        inst.midi([0xE0, 0, 96]);   // Pitchbend hoch
        for k in 0..16u8 {
            inst.midi([0x90, 48 + k, 100]);
        }
        for _ in 0..20 {
            inst.prozess(&mut l, &mut r, None);
        }
        inst.midi([0xB0, 64, 0]); // Sustain los
        for k in 0..16u8 {
            inst.midi([0x80, 48 + k, 0]);
        }
        for _ in 0..10 {
            inst.prozess(&mut l, &mut r, None);
        }
    });
    assert!(rms(&l) > 0.01, "16 Stimmen müssen klingen");

    // Sample-Tausch (Steuerung schreibt außerhalb Audio-Thread, Audio-Thread holt ohne Alloc!)
    g.sampler_bruecke.as_ref().unwrap().setzen(Some(neu_daten));
    assert_no_alloc(|| {
        inst.prozess(&mut l, &mut r, None);
        if let Some(m) = inst.muell_abholen() {
            muell_gefunden = true;
            // Müll nicht im Audio-Thread droppen, sondern in vorgehaltenen Vec legen
            abfall.push(m);
        }
    });
    assert!(muell_gefunden, "alter Datensatz muss über muell_abholen zurückkommen");
    drop(abfall);
}

/// Pflichtnachweis `AGENTS.md` §4: Blockgrößen-Invarianz inklusive Blockgröße 1!
#[test]
fn blockgroessen_invarianz_inklusive_1() {
    let mut e = SamplerEinstellung::default();
    e.filter_an = true;
    e.filter_typ = SamplerFilterTyp::Lp12Sanft;
    e.filter_cutoff_hz = 1800.0;
    e.filter_reso = 0.4;
    e.filter_drive = 0.25;
    e.lfo[0].an = true;
    e.lfo[0].rate_hz = 5.0;
    e.lfo[0].ziel = ModZiel::Pitch;
    e.lfo[0].tiefe = 0.05;
    let audio = sinus_audio(261.6256, 24_000, 0.5);

    let (_, mut i1) = sampler_mit(e.clone(), audio.clone(), &[]);
    let (_, mut i256) = sampler_mit(e, audio, &[]);
    i1.midi([0x90, 64, 110]);
    i256.midi([0x90, 64, 110]);
    let (l1, r1) = rendern(&mut i1, 1024, 1);
    let (l256, r256) = rendern(&mut i256, 1024, 256);

    let mut max_diff = 0.0f32;
    for k in 0..1024 {
        max_diff = max_diff.max((l1[k] - l256[k]).abs()).max((r1[k] - r256[k]).abs());
    }
    assert!(max_diff < 1e-6, "Blockgröße 1 vs 256 weicht ab: {max_diff}");
}

#[test]
fn classic_one_shot_und_sustain_verhalten() {
    let audio = sinus_audio(440.0, 24_000, 0.5);

    // Classic: Note Off nach 2000 Samples + Release 20 ms -> ab 5000 Samples still
    let mut ec = SamplerEinstellung::default();
    ec.modus = SamplerModus::Classic;
    ec.amp_env.release_ms = 20.0;
    let (_, mut ic) = sampler_mit(ec, audio.clone(), &[]);
    ic.midi([0x90, 60, 127]);
    let (a, _) = rendern(&mut ic, 2000, 256);
    assert!(rms(&a) > 0.2);
    ic.midi([0x80, 60, 0]);
    let (b, _) = rendern(&mut ic, 4000, 256);
    assert!(rms(&b[2000..]) < 1e-5, "Classic muss nach Release still sein");

    // One Shot: Note Off nach 500 Samples wird ignoriert, Sample spielt voll durch
    let mut eo = SamplerEinstellung::default();
    eo.modus = SamplerModus::OneShot;
    eo.amp_env.release_ms = 5.0;
    let (_, mut io) = sampler_mit(eo, audio.clone(), &[]);
    io.midi([0x90, 60, 127]);
    let _ = rendern(&mut io, 500, 128);
    io.midi([0x80, 60, 0]);
    let (rest, _) = rendern(&mut io, 10_000, 256);
    assert!(rms(&rest[4000..8000]) > 0.2, "One Shot darf bei Note Off nicht abbrechen");

    // Sustain-Pedal (CC64) im Classic-Modus hält Note trotz Note Off
    let mut es = SamplerEinstellung::default();
    es.modus = SamplerModus::Classic;
    es.amp_env.release_ms = 10.0;
    let (_, mut is) = sampler_mit(es, audio, &[]);
    is.midi([0xB0, 64, 127]);
    is.midi([0x90, 60, 127]);
    let _ = rendern(&mut is, 1000, 256);
    is.midi([0x80, 60, 0]);
    let (gehalten, _) = rendern(&mut is, 4000, 256);
    assert!(rms(&gehalten[2000..]) > 0.2, "Sustain muss Note halten");
    is.midi([0xB0, 64, 0]);
    let (aus, _) = rendern(&mut is, 3000, 256);
    assert!(rms(&aus[1500..]) < 1e-5, "Nach Sustain-Ende muss Note ausklingen");
}

#[test]
fn loop_modi_vorwaerts_pingpong_und_ausklang() {
    // 10000 Samples: erste Hälfte 0,5, zweite Hälfte (ab 5000) Marker −0,5 -> unterscheidbar
    let mut sig = vec![0.5f32; 10_000];
    for x in &mut sig[8000..] {
        *x = -0.5;
    }
    let audio = Arc::new(SamplerAudio::neu(&sig, &sig, SR as u32));

    // Forward Loop zwischen 0,2 und 0,6 -> läuft unendlich weiter (auch nach 30000 Samples!)
    let mut e = SamplerEinstellung::default();
    e.loop_modus = LoopModus::Vorwaerts;
    e.loop_start = 0.2;
    e.loop_ende = 0.6;
    e.loop_xfade = 0.05;
    let (_, mut inst) = sampler_mit(e.clone(), audio.clone(), &[]);
    inst.midi([0x90, 60, 127]);
    let (out, _) = rendern(&mut inst, 30_000, 256);
    assert!(rms(&out[25_000..]) > 0.3, "Forward Loop muss endlos klingen");

    // Ping-Pong Loop -> ebenfalls endlos
    e.loop_modus = LoopModus::Wechselnd;
    let (_, mut inst_pp) = sampler_mit(e.clone(), audio.clone(), &[]);
    inst_pp.midi([0x90, 60, 127]);
    let (out_pp, _) = rendern(&mut inst_pp, 30_000, 256);
    assert!(rms(&out_pp[25_000..]) > 0.3, "Ping-Pong Loop muss endlos klingen");

    // Ausklang (Play to End on Release): nach Note Off verlässt die Stimme den Loop und erreicht −0,5
    e.loop_modus = LoopModus::Ausklang;
    e.amp_env.release_ms = 2000.0;
    let (_, mut inst_ak) = sampler_mit(e, audio, &[]);
    inst_ak.midi([0x90, 60, 127]);
    let _ = rendern(&mut inst_ak, 12_000, 256);
    inst_ak.midi([0x80, 60, 0]);
    let (nach, _) = rendern(&mut inst_ak, 10_000, 256);
    assert!(nach.iter().any(|&v| v < -0.15), "Ausklang muss nach Loslassen hinter den Loop bis zum Sample-Ende laufen");
}

#[test]
fn slice_modus_spielt_nur_gewaehlten_slice_und_gate() {
    // 2 Slices: 0..0.5 hat 200 Hz, 0.5..1.0 hat Stille (0.0)
    let n = 16_000;
    let mut sig = vec![0.0f32; n];
    for i in 0..8000 {
        sig[i] = (TAU * 200.0 * i as f64 / SR).sin() as f32 * 0.6;
    }
    let audio = Arc::new(SamplerAudio::neu(&sig, &sig, SR as u32));
    let mut e = SamplerEinstellung::default();
    e.modus = SamplerModus::Slice;
    e.slice_start_taste = 36;
    e.slice_gate = false;
    e.slice_bis_ende = false;
    let (_, mut inst) = sampler_mit(e, audio, &[0.0, 0.5]);

    // Taste 36 = Slice 0 (200 Hz) -> klingt
    inst.midi([0x90, 36, 127]);
    let (s0, _) = rendern(&mut inst, 4000, 256);
    assert!(rms(&s0) > 0.25, "Slice 0 muss klingen");
    let _ = rendern(&mut inst, 6000, 256); // auslaufen

    // Taste 37 = Slice 1 (Stille) -> still
    inst.midi([0x90, 37, 127]);
    let (s1, _) = rendern(&mut inst, 4000, 256);
    assert!(rms(&s1) < 1e-4, "Slice 1 muss still sein");

    // Taste 50 = außerhalb der Slices -> still
    inst.midi([0x90, 50, 127]);
    let (s_aus, _) = rendern(&mut inst, 2000, 256);
    assert!(rms(&s_aus) < 1e-5);
}

#[test]
fn pitchbend_und_mono_legato_und_optimiert() {
    // Pitchbend +12 Halbtöne verdoppelt die Frequenz (von 200 Hz auf 400 Hz)
    let audio = sinus_audio(200.0, 48_000, 0.5);
    let mut e = SamplerEinstellung::default();
    e.pitch_bend_bereich = 12;
    let (_, mut inst) = sampler_mit(e, audio, &[]);
    inst.midi([0xE0, 127, 127]); // voller Pitchbend hoch (+12 HT)
    inst.midi([0x90, 60, 127]);
    let (out, _) = rendern(&mut inst, 4800, 256);
    // Nulldurchgänge zählen: 400 Hz in 0,1 s = ~80 Nulldurchgänge (200 Hz wären ~40)
    let zd = out[480..].windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
    assert!((33..=39).contains(&zd), "erwartet ~36 steigende Nulldurchgänge (400 Hz in 0,09 s), erhalten {zd}");

    // Optimiert-Analyse auf stillem Rand + leisem 440 Hz Ton
    let mut x = vec![0.0f32; 48_000];
    for i in 6000..42_000 {
        x[i] = (TAU * 440.0 * i as f64 / SR).sin() as f32 * 0.2;
    }
    let opt = optimieren(&x, &x, SR as u32);
    assert_eq!(opt.stimmung.unwrap().0, 69);
    assert!(opt.start > 0.1 && opt.ende < 0.92);
    assert!(opt.sample_gain_db > 11.0);
    assert!(opt.schleife.is_some());
    assert!(EigenArt::Sampler.ist_instrument());
}

#[test]
fn akustik_aliasing_filter_und_selbstheilung() {
    // 1. Aliasing-Messung beim Transponieren (+12 HT und +24 HT):
    // Testsignal: 2-Ton-Signal mit 1 kHz Grundton (0 dB) + 15 kHz Oberton (0 dB) bei 48 kHz.
    // Bei +12 HT (2x): 15 kHz -> 30 kHz -> würde naiv auf 18 kHz zurückfalten!
    // Bei +24 HT (4x): 15 kHz -> 60 kHz -> würde naiv auf 12 kHz zurückfalten!
    let n = 48_000usize;
    let sig: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            ((TAU * 1000.0 * t).sin() * 0.4 + (TAU * 15_000.0 * t).sin() * 0.4) as f32
        })
        .collect();
    let audio = Arc::new(SamplerAudio::neu(&sig, &sig, SR as u32));

    let goertzel_db = |x: &[f32], freq_hz: f64| -> f64 {
        let len = x.len();
        let mut re = 0.0f64;
        let mut im = 0.0f64;
        let w = TAU * freq_hz / SR;
        // Hann-Fenster gegen Leakage
        let mut sum_win = 0.0f64;
        for (i, &v) in x.iter().enumerate() {
            let win = 0.5 * (1.0 - (TAU * i as f64 / len as f64).cos());
            sum_win += win;
            let s = v as f64 * win;
            let ph = w * i as f64;
            re += s * ph.cos();
            im -= s * ph.sin();
        }
        let mag = 2.0 * (re * re + im * im).sqrt() / sum_win.max(1.0);
        20.0 * mag.max(1e-12).log10()
    };

    // +12 HT (MIDI 72 bei Root 60): Nutzton bei 2 kHz, Aliasing-Frequenz bei 18 kHz
    let (_, mut inst12) = sampler_mit(SamplerEinstellung::default(), audio.clone(), &[]);
    inst12.midi([0x90, 72, 127]);
    let (out12, _) = rendern(&mut inst12, 12_000, 256);
    let nutz12 = goertzel_db(&out12[2048..10_240], 2000.0);
    let alias12 = goertzel_db(&out12[2048..10_240], 18_000.0);
    let unterdrueckung12 = nutz12 - alias12;

    // +24 HT (MIDI 84 bei Root 60): Nutzton bei 4 kHz, Aliasing-Frequenz bei 12 kHz
    let (_, mut inst24) = sampler_mit(SamplerEinstellung::default(), audio, &[]);
    inst24.midi([0x90, 84, 127]);
    let (out24, _) = rendern(&mut inst24, 10_000, 256);
    let nutz24 = goertzel_db(&out24[1024..9216], 4000.0);
    let alias24 = goertzel_db(&out24[1024..9216], 12_000.0);
    let unterdrueckung24 = nutz24 - alias24;

    // 2. Filter-Sperrdämpfung (LP 24 dB Warm bei Cutoff 500 Hz auf 4 kHz Sinus = 3 Oktaven -> ~72 dB)
    let audio4k = sinus_audio(4000.0, 48_000, 0.5);
    let mut ef = SamplerEinstellung::default();
    ef.filter_an = true;
    ef.filter_typ = SamplerFilterTyp::Lp24Warm;
    ef.filter_cutoff_hz = 500.0;
    ef.filter_reso = 0.0;
    ef.filter_drive = 0.0;
    let (_, mut inst_f) = sampler_mit(ef, audio4k, &[]);
    inst_f.midi([0x90, 60, 127]);
    let (out_f, _) = rendern(&mut inst_f, 12_000, 256);
    let sperr_db = goertzel_db(&out_f[2048..10_240], 4000.0) - (20.0 * 0.5f64.log10());

    // 3. Selbstheilung bei NaN/Inf im Quell-Sample
    let mut kaputt = vec![0.25f32; 4096];
    kaputt[100] = f32::NAN;
    kaputt[200] = f32::INFINITY;
    kaputt[300] = f32::NEG_INFINITY;
    let audio_nan = Arc::new(SamplerAudio::neu(&kaputt, &kaputt, SR as u32));
    let mut e_nan = SamplerEinstellung::default();
    e_nan.filter_an = true;
    e_nan.filter_typ = SamplerFilterTyp::Lp24Fett;
    e_nan.filter_cutoff_hz = 1200.0;
    e_nan.filter_drive = 0.6;
    let (_, mut inst_nan) = sampler_mit(e_nan, audio_nan, &[]);
    inst_nan.midi([0x90, 60, 127]);
    let (out_nan, _) = rendern(&mut inst_nan, 4096, 256);
    assert!(out_nan.iter().all(|v| v.is_finite()), "Sampler darf nie NaN/Inf ausgeben");

    eprintln!(
        "MESSUNG_SAMPLER: +12st aliasing_rejection={:.1} dB (nutz={:.1}, alias={:.1}) | +24st aliasing_rejection={:.1} dB (nutz={:.1}, alias={:.1}) | LP24_Warm_3oct={:.1} dB",
        unterdrueckung12, nutz12, alias12, unterdrueckung24, nutz24, alias24, sperr_db
    );
    assert!(unterdrueckung12 > 65.0, "+12 st Aliasing-Unterdrückung zu gering: {unterdrueckung12:.1} dB");
    assert!(unterdrueckung24 > 65.0, "+24 st Aliasing-Unterdrückung zu gering: {unterdrueckung24:.1} dB");
    assert!(sperr_db < -60.0, "LP24 Sperrdämpfung 3 Oktaven über Cutoff zu gering: {sperr_db:.1} dB");
}

#[test]
fn sampler_loop_start_gleich_ende_panikt_nicht() {
    let audio = sinus_audio(440.0, 1000, 0.5);
    for modus in [LoopModus::Vorwaerts, LoopModus::Rueckwaerts, LoopModus::Wechselnd, LoopModus::Ausklang] {
        let mut e = SamplerEinstellung::default();
        e.start = 0.5;
        e.ende = 0.5;
        e.loop_modus = modus;
        let (_, mut inst) = sampler_mit(e, audio.clone(), &[]);
        let mut l = vec![0.0f32; 256];
        let mut r = vec![0.0f32; 256];
        assert_no_alloc(|| {
            inst.midi([0x90, 60, 127]);
            inst.prozess(&mut l, &mut r, None);
        });
        assert!(l.iter().chain(&r).all(|v| v.is_finite()), "Sampler darf bei start == ende + {modus:?} keine NaN/Inf ausgeben");
    }
}

#[test]
fn sampler_loop_zwei_frames_sample_panikt_nicht() {
    for frames in [1usize, 2, 3] {
        let sig: Vec<f32> = (0..frames).map(|i| if i % 2 == 0 { 0.5 } else { -0.5 }).collect();
        let audio = Arc::new(SamplerAudio::neu(&sig, &sig, SR as u32));
        for modus in [LoopModus::Vorwaerts, LoopModus::Rueckwaerts, LoopModus::Wechselnd, LoopModus::Ausklang] {
            let mut e = SamplerEinstellung::default();
            e.start = 0.0;
            e.ende = 1.0;
            e.loop_modus = modus;
            let (_, mut inst) = sampler_mit(e, audio.clone(), &[]);
            let mut l = vec![0.0f32; 256];
            let mut r = vec![0.0f32; 256];
            assert_no_alloc(|| {
                inst.midi([0x90, 60, 127]);
                inst.prozess(&mut l, &mut r, None);
            });
            assert!(
                l.iter().chain(&r).all(|v| v.is_finite()),
                "Sampler darf bei {frames}-Frame-Sample + {modus:?} keine NaN/Inf ausgeben"
            );
        }
    }
}

#[test]
fn sampler_slice_nan_panikt_nicht() {
    let audio = sinus_audio(440.0, 1000, 0.5);
    let mut e = SamplerEinstellung::default();
    e.modus = SamplerModus::Slice;
    e.slice_start_taste = 36;
    let (_, mut inst) = sampler_mit(e, audio, &[f64::NAN, 0.5, f64::INFINITY]);
    let mut l = vec![0.0f32; 256];
    let mut r = vec![0.0f32; 256];
    assert_no_alloc(|| {
        inst.midi([0x90, 36, 127]);
        inst.midi([0x90, 37, 127]);
        inst.midi([0x90, 38, 127]);
        inst.prozess(&mut l, &mut r, None);
    });
    assert!(l.iter().chain(&r).all(|v| v.is_finite()), "Sampler darf bei NaN/Inf-Slices nicht paniken oder NaN ausgeben");
}

/// Polyphone Blockgrößen-Invarianz (1 vs 7 vs 64 vs 256) für Stereo & Mono im 4-Kanal-Batch-Pfad
/// mit Lp24Warm + Drive + Filter-Env + LFO + gekrümmten ADSR (k = ±0,3) sowie 64-Stimmen Zero-Alloc.
#[test]
fn polyphonie_batch_blockgroesse_mono_paritaet_und_64_stimmen_zero_alloc() {
    let mut e = SamplerEinstellung::default();
    e.amp_polyphonie = PolyphonieWahl::Stimmen64;
    e.loop_modus = LoopModus::Vorwaerts;
    e.loop_start = 0.1;
    e.loop_ende = 0.9;
    e.filter_an = true;
    e.filter_typ = SamplerFilterTyp::Lp24Warm;
    e.filter_cutoff_hz = 1600.0;
    e.filter_reso = 0.45;
    e.filter_drive = 0.35;
    e.filter_env_tiefe = 0.45;
    e.amp_pan = 0.35;
    e.amp_env.attack_ms = 5.0;
    e.amp_env.decay_ms = 200.0;
    e.amp_env.sustain = 0.5;
    e.amp_env.attack_kurve = 0.3;
    e.amp_env.decay_kurve = -0.3;
    e.amp_env.release_kurve = 0.3;
    e.filter_env.attack_ms = 5.0;
    e.filter_env.decay_ms = 300.0;
    e.filter_env.sustain = 0.3;
    e.filter_env.attack_kurve = 0.3;
    e.filter_env.decay_kurve = -0.3;
    e.lfo[0].an = true;
    e.lfo[0].rate_hz = 4.0;
    e.lfo[0].ziel = ModZiel::FilterCutoff;
    e.lfo[0].tiefe = 0.25;

    let frames = 24_000usize;
    let sl: Vec<f32> = (0..frames).map(|i| (TAU * 220.0 * i as f64 / SR).sin() as f32 * 0.4).collect();
    let sr_diff: Vec<f32> = (0..frames).map(|i| (TAU * 223.0 * i as f64 / SR).sin() as f32 * 0.4).collect();
    let audio_mono = Arc::new(SamplerAudio::neu(&sl, &sl, SR as u32));
    let audio_stereo = Arc::new(SamplerAudio::neu(&sl, &sr_diff, SR as u32));
    assert!(audio_mono.mono);
    assert!(!audio_stereo.mono);

    // 1. Blockgrößen-Invarianz (1, 7, 64 vs 256) für 9 Stimmen (trifft 4er-/2er-Batches UND Reststimme!)
    for (name, audio) in [("mono", audio_mono.clone()), ("stereo", audio_stereo.clone())] {
        let run = |blk: usize| {
            let (_, mut inst) = sampler_mit(e.clone(), audio.clone(), &[]);
            for k in 0..9u8 {
                inst.midi([0x90, 48 + k * 2, 105]);
            }
            rendern(&mut inst, 1024, blk)
        };
        let (l256, r256) = run(256);
        assert!(rms(&l256) > 0.05 && rms(&r256) > 0.05, "{name}: kein Signal");
        for &blk in &[1usize, 7, 64] {
            let (lb, rb) = run(blk);
            let mut max_diff = 0.0f32;
            for i in 0..1024 {
                max_diff = max_diff.max((lb[i] - l256[i]).abs()).max((rb[i] - r256[i]).abs());
            }
            assert!(max_diff < 1e-5, "{name} Blockgröße {blk} vs 256 weicht ab: {max_diff}");
        }
    }

    // 2. Mono-Schnellpfad-Parität: Stereo-Sample mit 1e-7 Unterschied am letzten Sample vs echtes Mono
    let mut sl_fast_gleich = sl.clone();
    sl_fast_gleich[frames - 1] += 1e-4; // zwingt stereo = true, beeinflusst ersten 1024 Samples nicht
    let audio_erzwungen_stereo = Arc::new(SamplerAudio::neu(&sl, &sl_fast_gleich, SR as u32));
    assert!(!audio_erzwungen_stereo.mono);
    let (_, mut i_mono) = sampler_mit(e.clone(), audio_mono.clone(), &[]);
    let (_, mut i_ster) = sampler_mit(e.clone(), audio_erzwungen_stereo, &[]);
    for k in 0..8u8 {
        i_mono.midi([0x90, 50 + k, 110]);
        i_ster.midi([0x90, 50 + k, 110]);
    }
    let (ml, mr) = rendern(&mut i_mono, 1024, 256);
    let (stl, str_) = rendern(&mut i_ster, 1024, 256);
    let mut mono_diff = 0.0f32;
    for i in 0..1024 {
        mono_diff = mono_diff.max((ml[i] - stl[i]).abs()).max((mr[i] - str_[i]).abs());
    }
    assert!(mono_diff < 1e-5, "Mono-Schnellpfad weicht vom Stereo-Pfad ab: {mono_diff}");

    // 3. 64 Stimmen Stereo & Mono streng Zero-Alloc
    for audio in [audio_mono, audio_stereo] {
        let (_, mut inst) = sampler_mit(e.clone(), audio, &[]);
        let mut l = vec![0.0f32; 256];
        let mut r = vec![0.0f32; 256];
        inst.prozess(&mut l, &mut r, None);
        assert_no_alloc(|| {
            for v in 0..64u8 {
                inst.midi([0x90, 36 + (v % 48), 110]);
            }
            for _ in 0..8 {
                inst.prozess(&mut l, &mut r, None);
            }
        });
        assert!(l.iter().chain(&r).all(|v| v.is_finite()));
        assert!(rms(&l) > 0.05);
    }
}
