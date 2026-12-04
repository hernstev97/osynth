//! Stresstests & Kantenfall-Härtung für die OSYNTH-Engine:
//! 1. 1000-Block-Foltertest: schnelles Start/Stop/Springen/1-Sample-Loop mit Metronom, Clips,
//!    Automation, Sidechain und eigenen Geräten unter striktem `assert_no_alloc`.
//! 2. Extreme Tempo-Rampen (`Δschlag = 1e-310`, 5 ↔ 999 BPM) & entartete Taktarten (`0/0`, `255/1`).
//! 3. 0-Längen-, Negativ-, Inf-, Extrem-Loop-Clips & 0-Frame-/kaputte/1-Hz-WAVs.
//! 4. Zyklische Summenstapel (`summen_eltern`) werden ohne Hänger/Panic sauber aufgebrochen.
//! 5. Plötzlicher Worker-Absturz (`SIGKILL`) mitten im Audioblock: Audio-Thread blockiert nicht,
//!    alloziert nicht, bleibt endlich, Worker erholt sich.
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Befehl, PruefOptionen, Pruefstand};
use osynth_modell::*;
use std::time::{Duration, Instant};

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

#[test]
fn torture_start_stop_loop_automation_sidechain_zero_alloc() {
    let d = ordner("stress-torture");
    let sig: Vec<f32> = (0..SR as usize)
        .map(|i| (std::f64::consts::TAU * 220.0 * i as f64 / SR as f64).sin() as f32 * 0.25)
        .collect();
    let sv = wav(&d, "ton.wav", &[sig.clone(), sig], SR);

    let mut p = Projekt::neu("Torture", 128.0);
    p.metronom.an = true;
    p.loop_bereich = LoopBereich { an: true, start: 1.0, ende: 1.0 + 1.0e-6 };

    let s1 = p.spur_hinzufuegen("Audio", SpurArt::Audio);
    let s1_id = s1.id.clone();
    let mut ac = AudioClip::neu(sv.clone());
    ac.wiederholen = true;
    s1.clip_hinzufuegen("Loop", 0.0, 32.0, ClipInhalt::Audio(ac));
    s1.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    s1.kanal.automation.kurven.push(Kurve {
        ziel: AutomationsZiel::Lautstaerke,
        punkte: vec![
            Punkt::neu(0.0, 0.7),
            Punkt { schlag: 1.0, wert: 0.3, form: Kurvenform::Bogen { biegung: 0.5 } },
            Punkt { schlag: 2.0, wert: 0.9, form: Kurvenform::Bogen { biegung: -0.5 } },
        ],
    });

    let s2 = p.spur_hinzufuegen("SC-Ziel", SpurArt::Audio);
    s2.clip_hinzufuegen("A2", 0.0, 16.0, ClipInhalt::Audio(AudioClip::neu(sv)));
    let komp = s2.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
    komp.sidechain = vec![SidechainQuelle { kanal: s1_id, abgriff: Abgriff::default() }];

    let s3 = p.spur_hinzufuegen("MIDI", SpurArt::Midi);
    s3.kanal.eigenes_geraet_hinzufuegen(EigenArt::Sampler);
    s3.clip_hinzufuegen(
        "Notes",
        0.0,
        16.0,
        ClipInhalt::Midi(MidiClip {
            noten: (0..16)
                .map(|i| Note {
                    tonhoehe: 48 + (i % 12) as u8,
                    start: i as f64 * 0.25,
                    laenge: 0.2,
                    anschlag: 100,
                    kanal: 0,
                    stumm: false,
                })
                .collect(),
            ..Default::default()
        }),
    );

    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d)), PruefOptionen { metronom: true, ..Default::default() });
    ps.projekt(&p);
    ps.warten(Duration::from_secs(10)).unwrap();

    let mut l = vec![0.0f32; 128];
    let mut r = vec![0.0f32; 128];
    let vorher = violation_count();

    for b in 0..1000usize {
        match b % 11 {
            0 => ps.befehl(Befehl::Abspielen),
            1 => ps.befehl(Befehl::Springen(1.0)),
            2 => ps.befehl(Befehl::Springen(0.0)),
            3 => ps.befehl(Befehl::Springen(1.0e-9)),
            4 => ps.befehl(Befehl::Springen(1.0e8)),
            5 => ps.befehl(Befehl::Springen(-5.0)),
            6 => ps.befehl(Befehl::Springen(f64::NAN)),
            7 => ps.befehl(Befehl::Springen(f64::INFINITY)),
            8 => ps.befehl(Befehl::Stop),
            9 => ps.befehl(Befehl::Abspielen),
            _ => {
                p.loop_bereich = match (b / 11) % 4 {
                    0 => LoopBereich { an: true, start: 1.0, ende: 1.0 + 1.0e-7 },
                    1 => LoopBereich { an: true, start: 2.0, ende: 2.0 },
                    2 => LoopBereich { an: true, start: 5.0, ende: 1.0 },
                    _ => LoopBereich { an: true, start: 0.0, ende: 4.0 },
                };
                ps.projekt(&p);
            }
        }
        ps.pflegen();

        assert_no_alloc(|| {
            ps.block(&mut l, &mut r);
        });
        assert!(
            l.iter().chain(&r).all(|v| v.is_finite()),
            "Torture Block {b}: nicht-endliche Ausgabe!"
        );
    }
    let allocs = violation_count() - vorher;
    assert_eq!(allocs, 0, "Audio-Kern allozierte {allocs}x im Torture-Test!");
}

#[test]
fn extreme_tempo_rampen_und_taktarten_ohne_haenger() {
    let d = ordner("stress-tempo-taktart");
    let mut p = Projekt::neu("ExtremTempo", 120.0);
    p.metronom.an = true;
    p.taktart = Taktart { zaehler: 0, nenner: 0 };
    p.tempo_punkte = vec![
        TempoPunkt { schlag: 0.0, bpm: 5.0, rampe: true },
        TempoPunkt { schlag: 1.0e-310, bpm: 999.0, rampe: true },
        TempoPunkt { schlag: 0.5, bpm: 20.0, rampe: true },
        TempoPunkt { schlag: 1.0, bpm: 999.0, rampe: true },
        TempoPunkt { schlag: 2.0, bpm: f64::NAN, rampe: true },
    ];
    p.taktwechsel = vec![
        Taktwechsel { takt: 2, zaehler: 0, nenner: 0 },
        Taktwechsel { takt: 3, zaehler: 255, nenner: 1 },
        Taktwechsel { takt: 4, zaehler: 7, nenner: 16 },
    ];

    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d)), PruefOptionen { metronom: true, ..Default::default() });
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();

    let [l, r] = ps.rendern(4096, 256);
    assert!(l.iter().chain(&r).all(|v| v.is_finite()), "Extrem-Tempo erzeugte NaN/Inf");
}

#[test]
fn kaputte_clips_und_wavs_ohne_panic() {
    let d = ordner("stress-kaputte-clips");
    // 1) Gültige kurze WAV
    let ok = wav(&d, "ok.wav", &gleich(0.2, 0.2, 0.25), SR);
    // 2) 0-Frame-WAV
    let leer_pfad = d.join("leer.wav");
    {
        let spec = hound::WavSpec { channels: 2, sample_rate: SR, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
        hound::WavWriter::create(&leer_pfad, spec).unwrap().finalize().unwrap();
    }
    let leer_sv = SampleVerweis { datei: "leer.wav".into(), inhalt: Inhalt::von_bytes(&std::fs::read(&leer_pfad).unwrap()), bytes: 44 };
    // 3) 1-Hz-WAV
    let ein_hz = wav(&d, "einhz.wav", &[vec![0.1; 4], vec![0.1; 4]], 1);
    // 4) Korrupte WAV (Müllbytes)
    let kaputt_pfad = d.join("kaputt.wav");
    std::fs::write(&kaputt_pfad, b"RIFF\x00\x00\x00\x00WAVEnot_a_real_wav").unwrap();
    let kaputt_sv = SampleVerweis { datei: "kaputt.wav".into(), inhalt: Inhalt::von_bytes(b"bad"), bytes: 28 };

    let mut p = Projekt::neu("KaputtClips", 120.0);
    let s = p.spur_hinzufuegen("Audio", SpurArt::Audio);
    // 0-Länge
    s.clip_hinzufuegen("Null", 0.0, 0.0, ClipInhalt::Audio(AudioClip::neu(ok.clone())));
    // Negativ-Länge
    s.clip_hinzufuegen("Neg", 0.0, -4.0, ClipInhalt::Audio(AudioClip::neu(ok.clone())));
    // Inf-Länge
    s.clip_hinzufuegen("Inf", 0.0, f64::INFINITY, ClipInhalt::Audio(AudioClip::neu(ok.clone())));
    // Extrem-Loop (1e12 Schläge, 1/64-Schleife)
    let mut extrem = AudioClip::neu(ok);
    extrem.wiederholen = true;
    let c = s.clip_hinzufuegen("ExtremLoop", 0.0, 1.0e12, ClipInhalt::Audio(extrem));
    c.schleife = Some(Schleife { laenge: 1.0 / 64.0, versatz: 0.0 });
    // 0-Frame, 1-Hz, korrupte WAVs
    s.clip_hinzufuegen("Leer", 0.0, 4.0, ClipInhalt::Audio(AudioClip::neu(leer_sv)));
    s.clip_hinzufuegen("EinHz", 0.0, 4.0, ClipInhalt::Audio(AudioClip::neu(ein_hz)));
    s.clip_hinzufuegen("Kaputt", 0.0, 4.0, ClipInhalt::Audio(AudioClip::neu(kaputt_sv)));

    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    // Samples laden lassen (kaputte liefern Fehler statt ewig zu hängen)
    let _ = ps.warten(Duration::from_secs(5));
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();

    let [l, r] = ps.rendern(2048, 256);
    assert!(l.iter().chain(&r).all(|v| v.is_finite()), "Kaputte Clips erzeugten NaN/Inf");
}

#[test]
fn zyklische_summenstapel_werden_sauber_aufgebrochen() {
    let d = ordner("stress-zyklus-stapel");
    let sv = wav(&d, "dc.wav", &gleich(0.25, 0.25, 1.0), SR);

    let mut p = Projekt::neu("Zyklus", 120.0);
    let a = p.spur_hinzufuegen("A", SpurArt::Audio);
    a.clip_hinzufuegen("C", 0.0, 4.0, ClipInhalt::Audio(AudioClip::neu(sv)));
    let a_id = a.id.clone();
    let b = p.spur_hinzufuegen("B", SpurArt::Audio);
    let b_id = b.id.clone();
    // Zyklus über Summen-Stapel-Eltern (A -> B -> A)
    p.spuren[0].eltern_id = Some(b_id);
    p.spuren[1].eltern_id = Some(a_id);
    p.spuren[0].ordner = Some(OrdnerInfo { art: OrdnerArt::SummenStapel, eingeklappt: false });
    p.spuren[1].ordner = Some(OrdnerInfo { art: OrdnerArt::SummenStapel, eingeklappt: false });

    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();

    let [l, r] = ps.rendern(1024, 256);
    assert!(l.iter().chain(&r).all(|v| v.is_finite()), "Zyklische Stapel erzeugten NaN/Inf");
}

#[test]
fn worker_sigkill_mitten_im_block_blockiert_und_alloziert_nicht() {
    let Some(pfad) = plugin("~/.clap/DragonflyHallReverb.clap") else {
        panic!("DragonflyHallReverb.clap fehlt unter ~/.clap/ — Worker-Crash-Test darf nicht still übersprungen werden");
    };
    assert!(
        worker_bereit(),
        "osynth-plugin-worker nicht gebaut — vor dem Test `cargo build --bin osynth-plugin-worker` ausführen"
    );

    let d = ordner("stress-worker-sigkill");
    let sv = wav(&d, "sig.wav", &gleich(0.2, 0.2, 4.0), SR);
    let mut p = Projekt::neu("WorkerCrash", 120.0);
    let t = p.spur_hinzufuegen("Hall", SpurArt::Audio);
    let pl_id = t.kanal.plugin_hinzufuegen(PluginFormat::Clap, &pfad, "", "Dragonfly Hall Reverb").id.clone();
    let mut ac = AudioClip::neu(sv);
    ac.wiederholen = true;
    t.clip_hinzufuegen("Loop", 0.0, 32.0, ClipInhalt::Audio(ac));

    let mut ps = Pruefstand::mit(
        SR,
        Box::new(Quelle(d)),
        PruefOptionen {
            metronom: false,
            echtzeit_frist: Some(0.85),
            ..Default::default()
        },
    );
    ps.projekt(&p);
    ps.warten(Duration::from_secs(15)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();

    let mut l = vec![0.0f32; 256];
    let mut r = vec![0.0f32; 256];
    // Ein paar warme Blöcke laufen lassen
    for _ in 0..8 {
        ps.block(&mut l, &mut r);
    }

    // Worker-PID suchen und mitten im Lauf hart abschießen (SIGKILL)
    let pid = ps.plugin_pid(&pl_id).expect("Plugin-Worker muss laufen");
    unsafe { libc::kill(pid as i32, libc::SIGKILL) };

    // Audio-Thread darf weder blockieren (> 100 ms), noch allozieren, noch NaN liefern
    let vorher = violation_count();
    let t0 = Instant::now();
    for _ in 0..16 {
        assert_no_alloc(|| {
            ps.block(&mut l, &mut r);
        });
        assert!(l.iter().chain(&r).all(|v| v.is_finite()), "Worker-SIGKILL erzeugte NaN/Inf");
    }
    let dauer = t0.elapsed();
    let allocs = violation_count() - vorher;
    assert_eq!(allocs, 0, "Audio-Thread allozierte nach Worker-SIGKILL!");
    assert!(dauer < Duration::from_millis(500), "Audio-Thread hing nach Worker-SIGKILL ({dauer:?})!");

    // Aufsicht startet den Worker automatisch neu
    let warten_bis = Instant::now() + Duration::from_secs(15);
    let mut neu_gestartet = false;
    while Instant::now() < warten_bis {
        ps.pflegen();
        if let Some(neue_pid) = ps.plugin_pid(&pl_id)
            && neue_pid != pid
        {
            neu_gestartet = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(neu_gestartet, "Plugin-Worker wurde nach SIGKILL nicht neu gestartet");
}
