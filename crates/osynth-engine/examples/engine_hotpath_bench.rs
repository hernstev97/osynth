//! Reproduzierbarer Engine-Hotpath-Benchmark (offline, stumm, deterministisch).
//!
//! Misst alle sechs Kern-Engpässe (Steuerungs-Abgleich beim Fader-Ziehen, Crossfade-Bau,
//! RT-Lang+Kurz-Clips, RT-Automation, RT-MIDI-Regler+Tempo-Rampen, PDC-Verzögerungen sowie
//! `osynth-modell` Flex/Zeitkarte) mit strikter `assert_no_alloc`-Prüfung auf allen RT-Fällen.
//!
//! Aufruf:
//! `cargo run --release -p osynth-engine --example engine_hotpath_bench`
use assert_no_alloc::{AllocDisabler, assert_no_alloc, violation_count};
use osynth_engine::{Befehl, PruefOptionen, Pruefstand, SampleQuelle};
use osynth_modell::automation::{AutomationsModus, AutomationsZiel, Kurve, Punkt};
use osynth_modell::{
    AudioClip, Ausgang, Clip, ClipInhalt, EigenArt, FlexAbbildung, FlexMarker, Inhalt, MidiClip,
    Note, OrdnerArt, PluginFormat, Projekt, ReglerArt, ReglerPunkt, ReglerSpur, SampleVerweis,
    Send, SpurArt, Taktart, TempoPunkt, Zeitkarte,
};
use std::collections::HashMap;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

const SR: u32 = 48_000;
const BLOCK: usize = 256;

struct TempSamples {
    pfade: HashMap<Inhalt, PathBuf>,
}

impl SampleQuelle for TempSamples {
    fn pfad(&self, sample: &SampleVerweis) -> PathBuf {
        self.pfade.get(&sample.inhalt).cloned().unwrap_or_default()
    }
}

fn wav_schreiben(pfad: &Path, freq: f64, dauer_s: f64) -> SampleVerweis {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SR,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(pfad, spec).expect("wav");
    let n = (dauer_s * SR as f64) as usize;
    for i in 0..n {
        let t = i as f64 / SR as f64;
        let l = (2.0 * std::f64::consts::PI * freq * t).sin() * 0.25;
        let r = (2.0 * std::f64::consts::PI * (freq * 1.005) * t).sin() * 0.25;
        w.write_sample((l * 32000.0) as i16).unwrap();
        w.write_sample((r * 32000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
    let bytes = std::fs::metadata(pfad).map(|m| m.len()).unwrap_or(0);
    let hex = format!("{:064x}", (freq.to_bits()).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    SampleVerweis {
        datei: pfad.file_name().unwrap().to_string_lossy().into_owned(),
        inhalt: Inhalt::aus_hex(&hex).unwrap(),
        bytes,
    }
}

/// Bench 1 (Control Drag Sync — Bad Condition):
/// 100 tracks (50 audio × 60 crossfaded clips = 3,000 clips; 50 MIDI × 1,000 notes = 50,000 notes;
/// 20 tracks × 1,000 auto pts; 4 buses, 2 sends/track, folder stacks),
/// 100 consecutive `Steuerung::projekt()` fader drags (`lautstaerke_db += 0.1`).
fn bench1_control_drag_sync(sv: &SampleVerweis, wav_pfad: &Path) {
    let mut p = Projekt::neu("Bench1 Drag Sync", 120.0);
    let mut bus_ids = Vec::new();
    for bi in 0..4 {
        bus_ids.push(p.bus_hinzufuegen(&format!("Bus {bi}")).id.clone());
    }
    let mut audio_ids = Vec::new();
    for si in 0..50usize {
        let s = p.spur_hinzufuegen(&format!("Audio {si:02}"), SpurArt::Audio);
        s.kanal.lautstaerke_db = -12.0;
        s.kanal.ausgang = Ausgang::Bus(bus_ids[si % 2].clone());
        s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
        for sb in 0..2 {
            s.kanal.sends.push(Send {
                id: format!("send-a-{si}-{sb}"),
                ziel: bus_ids[2 + sb].clone(),
                pegel_db: -12.0,
                vor_fader: false,
                aus: false,
            });
        }
        for ci in 0..60usize {
            let mut ac = AudioClip::neu(sv.clone());
            ac.versatz_s = 0.25;
            ac.ueber_anfang = 0.05;
            ac.ueber_ende = 0.05;
            s.clips.push(Clip {
                id: format!("ac-{si}-{ci}"),
                name: format!("C{ci}"),
                position: ci as f64 * 2.0,
                laenge: 2.0,
                inhalt: ClipInhalt::Audio(ac),
                schleife: None,
                farbe: None,
                stumm: false,
            });
        }
        if si < 10 {
            s.kanal.automation.modus = AutomationsModus::Read;
            let punkte = (0..1000)
                .map(|k| Punkt::neu(k as f64 * 0.25, 0.5 + 0.1 * ((k % 5) as f64 / 5.0)))
                .collect();
            s.kanal.automation.kurven.push(Kurve { ziel: AutomationsZiel::Lautstaerke, punkte });
        }
        audio_ids.push(s.id.clone());
    }
    let mut midi_ids = Vec::new();
    for si in 0..50usize {
        let s = p.spur_hinzufuegen(&format!("MIDI {si:02}"), SpurArt::Midi);
        s.kanal.lautstaerke_db = -12.0;
        s.kanal.ausgang = Ausgang::Bus(bus_ids[si % 2].clone());
        s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
        for sb in 0..2 {
            s.kanal.sends.push(Send {
                id: format!("send-m-{si}-{sb}"),
                ziel: bus_ids[2 + sb].clone(),
                pegel_db: -12.0,
                vor_fader: false,
                aus: false,
            });
        }
        let noten: Vec<Note> = (0..1000)
            .map(|k| Note {
                tonhoehe: 48 + (k % 24) as u8,
                start: k as f64 * 0.25,
                laenge: 0.2,
                anschlag: 96,
                kanal: 0,
                stumm: false,
            })
            .collect();
        s.clips.push(Clip {
            id: format!("mc-{si}"),
            name: format!("M{si}"),
            position: 0.0,
            laenge: 256.0,
            inhalt: ClipInhalt::Midi(MidiClip { noten, regler: Vec::new(), skala: None }),
            schleife: None,
            farbe: None,
            stumm: false,
        });
        if si < 10 {
            s.kanal.automation.modus = AutomationsModus::Read;
            let punkte = (0..1000)
                .map(|k| Punkt::neu(k as f64 * 0.25, 0.5 + 0.1 * ((k % 5) as f64 / 5.0)))
                .collect();
            s.kanal.automation.kurven.push(Kurve { ziel: AutomationsZiel::Pan, punkte });
        }
        midi_ids.push(s.id.clone());
    }
    // Ordner-Stapel, um `ordner_eltern` in `Stummschaltung` mitzutesten
    p.ordner_anlegen(&audio_ids[0..25], OrdnerArt::SummenStapel);
    p.ordner_anlegen(&midi_ids[0..25], OrdnerArt::OrdnerStapel);

    let mut pfade = HashMap::new();
    pfade.insert(sv.inhalt.clone(), wav_pfad.to_path_buf());
    let mut stand = Pruefstand::mit(
        SR,
        Box::new(TempSamples { pfade }),
        PruefOptionen { metronom: false, ..Default::default() },
    );
    stand.projekt(&p);
    stand.warten(Duration::from_secs(30)).expect("bench1 load");
    let mut l = [0.0f32; BLOCK];
    let mut r = [0.0f32; BLOCK];
    stand.block(&mut l, &mut r);

    let last_idx = p.spuren.len() - 1;
    let iters = 100usize;
    let t0 = Instant::now();
    for _ in 0..iters {
        p.spuren[last_idx].kanal.lautstaerke_db += 0.1;
        stand.projekt(&p);
    }
    let gesamt_ms = t0.elapsed().as_secs_f64() * 1e3;
    let je_drag_us = gesamt_ms * 1e3 / iters as f64;
    println!(
        "Bench 1 (Control Drag Sync, 100 drags, 100T/3k clips/50k notes/20k auto): total {:8.2} ms | {:8.1} µs/drag (gen={})",
        gesamt_ms,
        je_drag_us,
        stand.generation()
    );
}

/// Bench 2 (Crossfade Build — Bad Condition):
/// 3,000 crossfaded audio clips on 1 track -> `ClipListe::aus_spur_bezug` via `projekt()`.
fn bench2_crossfade_build(sv: &SampleVerweis, wav_pfad: &Path) {
    let mut p = Projekt::neu("Bench2 Crossfade Build", 120.0);
    let s = p.spur_hinzufuegen("Crossfades", SpurArt::Audio);
    for ci in 0..3000usize {
        let mut ac = AudioClip::neu(sv.clone());
        ac.versatz_s = 0.25;
        ac.ueber_anfang = 0.05;
        ac.ueber_ende = 0.05;
        s.clips.push(Clip {
            id: format!("xf-{ci}"),
            name: format!("XF{ci}"),
            position: ci as f64 * 1.0,
            laenge: 1.0,
            inhalt: ClipInhalt::Audio(ac),
            schleife: None,
            farbe: None,
            stumm: false,
        });
    }

    let mut pfade = HashMap::new();
    pfade.insert(sv.inhalt.clone(), wav_pfad.to_path_buf());
    let mut stand = Pruefstand::mit(
        SR,
        Box::new(TempSamples { pfade }),
        PruefOptionen { metronom: false, ..Default::default() },
    );
    stand.projekt(&p);
    stand.warten(Duration::from_secs(30)).expect("bench2 load");
    let mut l = [0.0f32; BLOCK];
    let mut r = [0.0f32; BLOCK];
    stand.block(&mut l, &mut r);

    let iters = 10usize;
    let t0 = Instant::now();
    for i in 0..iters {
        if let ClipInhalt::Audio(a) = &mut p.spuren[0].clips[0].inhalt {
            a.pegel_db = -((i % 7) as f64 + 0.5);
        }
        stand.projekt(&p);
    }
    let gesamt_ms = t0.elapsed().as_secs_f64() * 1e3;
    let je_bau_ms = gesamt_ms / iters as f64;
    // Drain messages cleanly
    stand.block(&mut l, &mut r);
    stand.pflegen();
    println!(
        "Bench 2 (Crossfade Build, 3,000 clips × 10 builds):                     total {:8.2} ms | {:8.3} ms/build",
        gesamt_ms, je_bau_ms
    );
}

/// Bench 3 (RT Long+Short Clip Prefix-Max — Bad Condition):
/// 16 tracks each with 1 long clip (0..512) + 2,000 short clips (0..512),
/// rendering 4,000 blocks of 256 samples near beat 480.
fn bench3_rt_long_short_clips(sv: &SampleVerweis, wav_pfad: &Path) {
    let mut p = Projekt::neu("Bench3 Long+Short Clips", 120.0);
    for si in 0..16usize {
        let s = p.spur_hinzufuegen(&format!("Track {si:02}"), SpurArt::Audio);
        s.kanal.lautstaerke_db = -18.0;
        // 1 long clip spanning 0..512
        let mut long_ac = AudioClip::neu(sv.clone());
        long_ac.wiederholen = true;
        long_ac.einblenden = 0.1;
        long_ac.ausblenden = 0.1;
        long_ac.pegel_db = -6.0;
        s.clips.push(Clip {
            id: format!("long-{si}"),
            name: "Long".into(),
            position: 0.0,
            laenge: 512.0,
            inhalt: ClipInhalt::Audio(long_ac),
            schleife: None,
            farbe: None,
            stumm: false,
        });
        // 2,000 short clips across 0..512
        for ci in 0..2000usize {
            let mut ac = AudioClip::neu(sv.clone());
            ac.pegel_db = -6.0;
            ac.einblenden = 0.01;
            ac.ausblenden = 0.01;
            s.clips.push(Clip {
                id: format!("short-{si}-{ci}"),
                name: format!("S{ci}"),
                position: ci as f64 * 0.256,
                laenge: 0.2,
                inhalt: ClipInhalt::Audio(ac),
                schleife: None,
                farbe: None,
                stumm: false,
            });
        }
    }

    let mut pfade = HashMap::new();
    pfade.insert(sv.inhalt.clone(), wav_pfad.to_path_buf());
    let mut stand = Pruefstand::mit(
        SR,
        Box::new(TempSamples { pfade }),
        PruefOptionen { metronom: false, ..Default::default() },
    );
    stand.projekt(&p);
    stand.warten(Duration::from_secs(30)).expect("bench3 load");
    stand.befehl(Befehl::Springen(460.0));
    stand.befehl(Befehl::Abspielen);
    stand.pflegen();

    let mut l = [0.0f32; BLOCK];
    let mut r = [0.0f32; BLOCK];
    for _ in 0..32 {
        stand.block(&mut l, &mut r);
    }

    let bloecke = 4000usize;
    let vorher_alloc = violation_count();
    let mut peak = 0.0f32;
    let mut energie = 0.0f64;
    let t0 = Instant::now();
    for _ in 0..bloecke {
        assert_no_alloc(|| {
            stand.block(&mut l, &mut r);
        });
        for (&a, &b) in l.iter().zip(r.iter()) {
            debug_assert!(a.is_finite() && b.is_finite());
            peak = peak.max(a.abs()).max(b.abs());
            energie += (a as f64) * (a as f64) + (b as f64) * (b as f64);
        }
    }
    let gesamt_ms = t0.elapsed().as_secs_f64() * 1e3;
    let allocs = violation_count() - vorher_alloc;
    assert_eq!(allocs, 0, "Bench 3 RT alloc violation!");
    println!(
        "Bench 3 (RT Long+Short Clips, 16T × 2001 clips, 4000 blk):              total {:8.2} ms | {:8.2} µs/blk | peak={:.5} E={:.4} alloc={}",
        gesamt_ms,
        gesamt_ms * 1e3 / bloecke as f64,
        peak,
        energie,
        allocs
    );
}

/// Bench 4 (RT Automation — Bad Condition):
/// 64 tracks × 8 param auto curves (10,000 pts each, flat across block) + moving volume/pan +
/// 2 sends (1 PDC delayed), 2,000 blocks of 256 samples.
fn bench4_rt_automation(sv: &SampleVerweis, wav_pfad: &Path) {
    let mut p = Projekt::neu("Bench4 RT Automation", 120.0);
    let bus0 = p.bus_hinzufuegen("Bus Direct").id.clone();
    let bus1 = p.bus_hinzufuegen("Bus PDC").id.clone();

    // Dummy track introducing 2048-sample latency on Bus PDC so send #2 of all 64 tracks gets PDC delay
    let dummy = p.spur_hinzufuegen("LatencyRef", SpurArt::Audio);
    dummy.kanal.ausgang = Ausgang::Bus(bus1.clone());
    let dummy_pl = dummy.kanal.plugin_hinzufuegen(PluginFormat::Clap, "/dummy/pdc.clap", "pdc", "PDC").id.clone();

    // Shared 10,000-point flat-across-block curves (1 point per beat across 0..10,000)
    let flat_punkte: Vec<Punkt> = (0..10_000).map(|k| Punkt::neu(k as f64 * 1.0, 0.5)).collect();

    for si in 0..64usize {
        let s = p.spur_hinzufuegen(&format!("AutoT {si:02}"), SpurArt::Audio);
        s.kanal.lautstaerke_db = -24.0;
        s.kanal.ausgang = Ausgang::Bus(bus0.clone());
        let wz_id = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug).id.clone();

        let mut ac = AudioClip::neu(sv.clone());
        ac.wiederholen = true;
        ac.pegel_db = -12.0;
        s.clips.push(Clip {
            id: format!("a4-{si}"),
            name: "Audio".into(),
            position: 0.0,
            laenge: 512.0,
            inhalt: ClipInhalt::Audio(ac),
            schleife: None,
            farbe: None,
            stumm: false,
        });

        let send0 = format!("s4-{si}-0");
        let send1 = format!("s4-{si}-1");
        s.kanal.sends.push(Send { id: send0.clone(), ziel: bus0.clone(), pegel_db: -18.0, vor_fader: false, aus: false });
        s.kanal.sends.push(Send { id: send1.clone(), ziel: bus1.clone(), pegel_db: -18.0, vor_fader: false, aus: false });

        s.kanal.automation.modus = AutomationsModus::Read;
        // Moving volume + pan across 0..200 beats
        s.kanal.automation.kurven.push(Kurve {
            ziel: AutomationsZiel::Lautstaerke,
            punkte: vec![Punkt::neu(0.0, 0.45), Punkt::neu(100.0, 0.65), Punkt::neu(200.0, 0.40)],
        });
        s.kanal.automation.kurven.push(Kurve {
            ziel: AutomationsZiel::Pan,
            punkte: vec![Punkt::neu(0.0, 0.25), Punkt::neu(100.0, 0.75), Punkt::neu(200.0, 0.30)],
        });
        // 8 parameter automation curves (10,000 pts each, flat across block)
        for pi in 0..8u32 {
            s.kanal.automation.kurven.push(Kurve {
                ziel: AutomationsZiel::Parameter { plugin: wz_id.clone(), param: pi },
                punkte: flat_punkte.clone(),
            });
        }
    }

    let mut pfade = HashMap::new();
    pfade.insert(sv.inhalt.clone(), wav_pfad.to_path_buf());
    let mut stand = Pruefstand::mit(
        SR,
        Box::new(TempSamples { pfade }),
        PruefOptionen { metronom: false, ..Default::default() },
    );
    stand.latenz_vorgeben(&dummy_pl, Some(2048));
    stand.projekt(&p);
    stand.warten(Duration::from_secs(30)).expect("bench4 load");
    stand.befehl(Befehl::Springen(10.0));
    stand.befehl(Befehl::Abspielen);
    stand.pflegen();

    let mut l = [0.0f32; BLOCK];
    let mut r = [0.0f32; BLOCK];
    for _ in 0..32 {
        stand.block(&mut l, &mut r);
    }

    let bloecke = 2000usize;
    let vorher_alloc = violation_count();
    let mut peak = 0.0f32;
    let mut energie = 0.0f64;
    let t0 = Instant::now();
    for _ in 0..bloecke {
        assert_no_alloc(|| {
            stand.block(&mut l, &mut r);
        });
        for (&a, &b) in l.iter().zip(r.iter()) {
            debug_assert!(a.is_finite() && b.is_finite());
            peak = peak.max(a.abs()).max(b.abs());
            energie += (a as f64) * (a as f64) + (b as f64) * (b as f64);
        }
    }
    let gesamt_ms = t0.elapsed().as_secs_f64() * 1e3;
    let allocs = violation_count() - vorher_alloc;
    assert_eq!(allocs, 0, "Bench 4 RT alloc violation!");
    println!(
        "Bench 4 (RT Automation, 64T × 8×10k param + vol/pan + PDC send, 2k blk):total {:8.2} ms | {:8.2} µs/blk | peak={:.5} E={:.4} alloc={}",
        gesamt_ms,
        gesamt_ms * 1e3 / bloecke as f64,
        peak,
        energie,
        allocs
    );
}

/// Bench 5 (RT MIDI CC/Pitchbend Ramps + Tempo Ramps — Bad Condition):
/// 16 MIDI tracks × 8 CC/Pitchbend lanes (5,000 pts each, smooth ramps) + 64-point tempo ramp map,
/// 2,000 blocks of 256 samples.
fn bench5_rt_midi_regler_tempo_ramps() {
    let mut p = Projekt::neu("Bench5 MIDI Regler + Tempo Ramps", 120.0);
    // 64-point tempo ramp map spanning 0..512 beats
    for i in 1..=64usize {
        let bpm = 90.0 + ((i * 17) % 70) as f64;
        p.tempo_punkte.push(TempoPunkt { schlag: i as f64 * 8.0, bpm, rampe: true });
    }
    let arten = [
        ReglerArt::Pitchbend,
        ReglerArt::MODULATION,
        ReglerArt::Cc(74),
        ReglerArt::Cc(11),
        ReglerArt::Cc(71),
        ReglerArt::Cc(73),
        ReglerArt::Cc(72),
        ReglerArt::Aftertouch,
    ];
    for si in 0..16usize {
        let s = p.spur_hinzufuegen(&format!("MIDI-R {si:02}"), SpurArt::Midi);
        let mut regler = Vec::with_capacity(8);
        for (li, &art) in arten.iter().enumerate() {
            let max_v = art.max() as f64;
            let punkte: Vec<ReglerPunkt> = (0..5000usize)
                .map(|k| {
                    let zeit = k as f64 * 0.1;
                    let phase = (k as f64 * 0.05 + li as f64 + si as f64 * 0.3).sin() * 0.5 + 0.5;
                    ReglerPunkt { zeit, wert: (phase * max_v).round() as u16 }
                })
                .collect();
            regler.push(ReglerSpur { art, kanal: 0, punkte });
        }
        s.clips.push(Clip {
            id: format!("mr-{si}"),
            name: "Regler".into(),
            position: 0.0,
            laenge: 512.0,
            inhalt: ClipInhalt::Midi(MidiClip { noten: Vec::new(), regler, skala: None }),
            schleife: None,
            farbe: None,
            stumm: false,
        });
    }

    let mut stand = Pruefstand::mit(
        SR,
        Box::new(TempSamples { pfade: HashMap::new() }),
        PruefOptionen { metronom: false, ..Default::default() },
    );
    stand.projekt(&p);
    stand.warten(Duration::from_secs(30)).expect("bench5 load");
    stand.befehl(Befehl::Springen(16.0));
    stand.befehl(Befehl::Abspielen);
    stand.pflegen();

    let mut l = [0.0f32; BLOCK];
    let mut r = [0.0f32; BLOCK];
    for _ in 0..32 {
        stand.block(&mut l, &mut r);
    }

    let bloecke = 2000usize;
    let vorher_alloc = violation_count();
    let t0 = Instant::now();
    for _ in 0..bloecke {
        assert_no_alloc(|| {
            stand.block(&mut l, &mut r);
        });
    }
    let gesamt_ms = t0.elapsed().as_secs_f64() * 1e3;
    let allocs = violation_count() - vorher_alloc;
    assert_eq!(allocs, 0, "Bench 5 RT alloc violation!");
    println!(
        "Bench 5 (RT MIDI Regler 16T×8×5k + 64 tempo ramps, 2000 blk):           total {:8.2} ms | {:8.2} µs/blk | alloc={}",
        gesamt_ms,
        gesamt_ms * 1e3 / bloecke as f64,
        allocs
    );
}

/// Bench 6 (PDC Delay + Delayed Sends):
/// 64 tracks × 2 delayed sends (2048-sample PDC), 2,000 blocks of 256 samples.
fn bench6_pdc_delayed_sends(sv: &SampleVerweis, wav_pfad: &Path) {
    let mut p = Projekt::neu("Bench6 PDC Delayed Sends", 120.0);
    let bus0 = p.bus_hinzufuegen("Bus PDC A").id.clone();
    let bus1 = p.bus_hinzufuegen("Bus PDC B").id.clone();

    let dummy = p.spur_hinzufuegen("LatencyRef", SpurArt::Audio);
    dummy.kanal.ausgang = Ausgang::Bus(bus0.clone());
    dummy.kanal.sends.push(Send {
        id: "dummy-send".into(),
        ziel: bus1.clone(),
        pegel_db: -60.0,
        vor_fader: false,
        aus: false,
    });
    let dummy_pl = dummy.kanal.plugin_hinzufuegen(PluginFormat::Clap, "/dummy/pdc.clap", "pdc", "PDC").id.clone();

    for si in 0..64usize {
        let s = p.spur_hinzufuegen(&format!("PdcT {si:02}"), SpurArt::Audio);
        s.kanal.lautstaerke_db = -24.0;
        let mut ac = AudioClip::neu(sv.clone());
        ac.wiederholen = true;
        ac.pegel_db = -12.0;
        s.clips.push(Clip {
            id: format!("p6-{si}"),
            name: "Audio".into(),
            position: 0.0,
            laenge: 512.0,
            inhalt: ClipInhalt::Audio(ac),
            schleife: None,
            farbe: None,
            stumm: false,
        });
        s.kanal.sends.push(Send { id: format!("s6-{si}-0"), ziel: bus0.clone(), pegel_db: -18.0, vor_fader: false, aus: false });
        s.kanal.sends.push(Send { id: format!("s6-{si}-1"), ziel: bus1.clone(), pegel_db: -18.0, vor_fader: false, aus: false });
    }

    let mut pfade = HashMap::new();
    pfade.insert(sv.inhalt.clone(), wav_pfad.to_path_buf());
    let mut stand = Pruefstand::mit(
        SR,
        Box::new(TempSamples { pfade }),
        PruefOptionen { metronom: false, ..Default::default() },
    );
    stand.latenz_vorgeben(&dummy_pl, Some(2048));
    stand.projekt(&p);
    stand.warten(Duration::from_secs(30)).expect("bench6 load");
    stand.befehl(Befehl::Springen(0.0));
    stand.befehl(Befehl::Abspielen);
    stand.pflegen();

    let mut l = [0.0f32; BLOCK];
    let mut r = [0.0f32; BLOCK];
    for _ in 0..32 {
        stand.block(&mut l, &mut r);
    }

    let bloecke = 2000usize;
    let vorher_alloc = violation_count();
    let mut peak = 0.0f32;
    let mut energie = 0.0f64;
    let t0 = Instant::now();
    for _ in 0..bloecke {
        assert_no_alloc(|| {
            stand.block(&mut l, &mut r);
        });
        for (&a, &b) in l.iter().zip(r.iter()) {
            debug_assert!(a.is_finite() && b.is_finite());
            peak = peak.max(a.abs()).max(b.abs());
            energie += (a as f64) * (a as f64) + (b as f64) * (b as f64);
        }
    }
    let gesamt_ms = t0.elapsed().as_secs_f64() * 1e3;
    let allocs = violation_count() - vorher_alloc;
    assert_eq!(allocs, 0, "Bench 6 RT alloc violation!");
    println!(
        "Bench 6 (PDC Delay + 2 Delayed Sends 64T, 2048 samp, 2000 blk):         total {:8.2} ms | {:8.2} µs/blk | peak={:.5} E={:.4} alloc={}",
        gesamt_ms,
        gesamt_ms * 1e3 / bloecke as f64,
        peak,
        energie,
        allocs
    );
}

/// Bench 7 (`osynth-modell` FlexAbbildung + Zeitkarte::ausschnitt):
/// 2,000 flex markers × 200k lookups; 2,000 tempo segments × 20k `ausschnitt` calls.
fn bench7_modell_binary_search() {
    let marker: Vec<FlexMarker> = (1..=2000)
        .map(|i| FlexMarker { quelle_s: i as f64 * 0.1, ziel_s: i as f64 * 0.1 + 0.01 * ((i % 3) as f64) })
        .collect();
    let flex = FlexAbbildung::aus_markern(&marker);
    let mut acc = 0.0f64;
    let t0 = Instant::now();
    for i in 0..200_000usize {
        let q = (i % 1999) as f64 * 0.1 + 0.037;
        acc += flex.ziel(black_box(q));
        acc += flex.quelle(black_box(q));
        acc += flex.dehnung_bei(black_box(q));
    }
    let flex_ms = t0.elapsed().as_secs_f64() * 1e3;

    let tempo_punkte: Vec<TempoPunkt> = (1..=2000)
        .map(|i| TempoPunkt { schlag: i as f64 * 4.0, bpm: 100.0 + (i % 40) as f64, rampe: i % 2 == 0 })
        .collect();
    let karte = Zeitkarte::neu(120.0, Taktart::default(), &tempo_punkte, &[]);
    let mut segs = 0usize;
    let t1 = Instant::now();
    for i in 0..20_000usize {
        let von = (i % 1900) as f64 * 4.0 + 1.0;
        let a = karte.ausschnitt(black_box(von), black_box(von + 12.0));
        segs += a.len();
    }
    let karte_ms = t1.elapsed().as_secs_f64() * 1e3;
    black_box((acc, segs));
    println!(
        "Bench 7 (osynth-modell Flex 2k×200k / Zeitkarte::ausschnitt 2k×20k):    Flex {:8.2} ms | Ausschnitt {:8.2} ms (acc={:.1}, segs={})",
        flex_ms, karte_ms, acc, segs
    );
}

fn main() {
    let temp = std::env::temp_dir().join(format!("osynth-hotpath-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).expect("temp dir");

    let wav_pfad = temp.join("tone.wav");
    let sv = wav_schreiben(&wav_pfad, 220.0, 4.0);

    println!("=== OSYNTH Engine Hotpath Benchmark (--release, {} Hz, block={}) ===", SR, BLOCK);
    bench1_control_drag_sync(&sv, &wav_pfad);
    bench2_crossfade_build(&sv, &wav_pfad);
    bench3_rt_long_short_clips(&sv, &wav_pfad);
    bench4_rt_automation(&sv, &wav_pfad);
    bench5_rt_midi_regler_tempo_ramps();
    bench6_pdc_delayed_sends(&sv, &wav_pfad);
    bench7_modell_binary_search();

    let _ = std::fs::remove_dir_all(&temp);
}
