//! MIDI-Regler (OSY-24) durch echte Plugin-Prozesse, offline: CC, Pitchbend, Aftertouch und
//! Sustain aus Clips kommen zeitgenau im Instrument an, stehen nach Sprung, Cycle, Loop,
//! Clip-Ende und Stop richtig, werden mit den Noten aufgenommen (auch im Cycle) und klingen im
//! Export und nach Speichern und Neu-Öffnen wie in der Wiedergabe. Keine Reservierung im
//! Audio-Thread.
//!
//! Gemessen wird mit den Test-Instrumenten aus `crates/osynth-testplugin` (CLAP): Ihr Ausgang
//! ist der zuletzt empfangene Regler-Wert, sample-genau. Nichts ist hörbar.
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Befehl, Engine, Ereignis, Export, MidiEin, Pruefstand};
use osynth_modell::*;
use std::path::PathBuf;
use std::time::Duration;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const PB: &str = "osynth.test.regler-pb";
const CC: &str = "osynth.test.regler-cc";
const CC2: &str = "osynth.test.regler-cc2";
const SYNTH: &str = "osynth.test.regler-synth";
const AUSDRUCK: &str = "osynth.test.ausdruck";
const AUSDRUCK_NOTEN: &str = "osynth.test.ausdruck-noten";
/// Samples pro Schlag bei 120 BPM
const SPB: usize = 24000;

/// Test-Plugin und Worker bauen (schnell, wenn aktuell) und den Pfad des Bundles liefern.
fn testplugin() -> String {
    static GEBAUT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    GEBAUT
        .get_or_init(|| {
            let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
            let ok = std::process::Command::new(cargo)
                .args(["build", "-p", "osynth-testplugin", "-p", "osynth-plugin-worker"])
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .status()
                .expect("cargo")
                .success();
            assert!(ok, "Test-Plugin oder Worker ließ sich nicht bauen");
            assert!(worker_bereit(), "osynth-plugin-worker fehlt");
            let so = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/libosynth_testplugin.so");
            so.canonicalize().expect("libosynth_testplugin.so").to_string_lossy().to_string()
        })
        .clone()
}

fn bahn(art: ReglerArt, punkte: &[(f64, u16)]) -> ReglerSpur {
    ReglerSpur { art, kanal: 0, punkte: punkte.iter().map(|&(zeit, wert)| ReglerPunkt { zeit, wert }).collect() }
}

fn note(ton: u8, start: f64, laenge: f64) -> Note {
    Note { tonhoehe: ton, start, laenge, anschlag: 127, kanal: 0, stumm: false }
}

/// Projekt mit einer MIDI-Spur, einem Test-Instrument und einem Clip.
fn projekt(plugin_id: &str, position: f64, laenge: f64, noten: Vec<Note>, regler: Vec<ReglerSpur>) -> Projekt {
    let mut p = Projekt::neu("Regler", 120.0);
    p.metronom.einzaehler_takte = 0;
    let s = p.spur_hinzufuegen("Synth", SpurArt::Midi);
    let g = s.kanal.plugin_hinzufuegen(PluginFormat::Clap, &testplugin(), plugin_id, "Test");
    g.instrument = true;
    s.clip_hinzufuegen("Clip", position, laenge, ClipInhalt::Midi(MidiClip { noten, regler, ..Default::default() }));
    p
}

/// Laden (Plugin im eigenen Prozess), noch nicht abspielen.
fn laden(d: &std::path::Path, p: &Projekt) -> Pruefstand {
    let mut ps = pruefstand(d);
    ps.projekt(p);
    ps.warten(Duration::from_secs(30)).unwrap();
    ps.pflegen();
    ps
}

/// Laden, ab Anfang abspielen, `n` Samples in Blöcken der Größe `block` rendern.
fn lauf(name: &str, p: &Projekt, n: usize, block: usize) -> [Vec<f32>; 2] {
    let d = ordner(name);
    let mut ps = laden(&d, p);
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    ps.rendern(n, block)
}

/// Stellen, an denen sich das Signal ändert: (Sample, neuer Wert).
fn wechsel(x: &[f32]) -> Vec<(usize, f32)> {
    let mut v = Vec::new();
    let mut letzter = 0.0f32;
    for (i, &s) in x.iter().enumerate() {
        if s != letzter {
            v.push((i, s));
            letzter = s;
        }
    }
    v
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// Grundfrequenz aus den Nulldurchgängen nach oben (für den Sinus des Test-Synths).
fn frequenz(x: &[f32]) -> f64 {
    let mut d = Vec::new();
    for i in 1..x.len() {
        if x[i - 1] < 0.0 && x[i] >= 0.0 {
            d.push(i as f64 - x[i] as f64 / (x[i] - x[i - 1]) as f64);
        }
    }
    assert!(d.len() > 4, "zu wenig Nulldurchgänge");
    SR as f64 * (d.len() - 1) as f64 / (d[d.len() - 1] - d[0])
}

// ------------------------------------------------------------------------------------------
// Wiedergabe kommt zeitgenau im Plugin an
// ------------------------------------------------------------------------------------------

#[test]
fn schalter_und_linie_kommen_auf_dem_sample_an() {
    // Clip ab Schlag 1, 2 Schläge: Pedal an bei Schlag 1,5, aus bei 2,25; Modulation als Linie
    // von 0 (Schlag 1,25) auf 127 (Schlag 1,75)
    let regler = vec![bahn(ReglerArt::SUSTAIN, &[(0.5, 127), (1.25, 0)]), bahn(ReglerArt::MODULATION, &[(0.25, 0), (0.75, 127)])];
    let p = projekt(CC, 1.0, 2.0, Vec::new(), regler);
    let [l, r] = lauf("regler-zeit", &p, 4 * SPB, 256);
    assert_eq!(wechsel(&r), vec![(SPB * 3 / 2, 1.0), (SPB * 9 / 4, 0.0)], "Sustain genau auf dem Sample");
    // Modulation: vor der Linie 0, auf der Linie gilt der Wert am letzten Rasterpunkt der
    // Zeitachse (alle 64 Samples), danach 127 bis zum Clip-Ende, dort zurück auf 0
    let (a, e) = (SPB * 5 / 4, SPB * 7 / 4);
    assert!(l[..a].iter().all(|&x| x == 0.0));
    for s in a..e {
        let raster = (s / 64 * 64).max(a);
        let soll = (127.0 * (raster - a) as f64 / (e - a) as f64).round() as f32 / 127.0;
        assert_eq!(l[s], soll, "Sample {s}");
    }
    assert!(wechsel(&l[a..e]).len() >= 126, "jede Stufe 0…127 kommt an");
    assert!(l[e..3 * SPB].iter().all(|&x| x == 1.0));
    assert!(l[3 * SPB..].iter().all(|&x| x == 0.0), "Clip-Ende: Modulation steht wieder auf 0");
    // unabhängig von der Blockgröße (Wiedergabe mit 256, Export mit 1024, PipeWire mit 100 …)
    for block in [100usize, 1000, 4096] {
        let [l2, r2] = lauf("regler-zeit-block", &p, 4 * SPB, block);
        assert!(l2 == l && r2 == r, "Blockgröße {block} weicht ab");
    }
}

#[test]
fn pitchbend_in_voller_aufloesung_und_aftertouch() {
    let regler = vec![
        bahn(ReglerArt::Pitchbend, &[(0.0, 8192), (1.0, 16383), (2.0, 16383), (2.0, 8193), (3.0, 0)]),
        bahn(ReglerArt::Aftertouch, &[(0.5, 100)]),
    ];
    let p = projekt(PB, 0.0, 4.0, Vec::new(), regler);
    let [l, r] = lauf("regler-pb", &p, 5 * SPB, 512);
    assert!(l[SPB..2 * SPB].iter().all(|&x| x == 8191.0 / 8192.0), "ganz oben: 16383");
    assert_eq!(l[2 * SPB], 1.0 / 8192.0, "kleinster Schritt über der Mitte (14 Bit) kommt an");
    assert_eq!(l[3 * SPB], -1.0, "ganz unten: 0");
    // Linie nach oben: streng steigend von Raster zu Raster
    let stufen: Vec<f32> = (0..SPB).step_by(64).map(|s| l[s]).collect();
    assert!(stufen.windows(2).all(|w| w[1] > w[0]));
    assert_eq!(l[4 * SPB], 0.0, "Clip-Ende: Pitchbend in der Mitte");
    assert_eq!(wechsel(&r), vec![(SPB / 2, 100.0 / 127.0), (4 * SPB, 0.0)], "Aftertouch, am Clip-Ende zurück");
}

// ------------------------------------------------------------------------------------------
// Chase: Sprung, Start mitten im Clip, Stop
// ------------------------------------------------------------------------------------------

/// Erstes Sample des nächsten Blocks nach einem Befehl.
fn nach(ps: &mut Pruefstand, b: Befehl) -> (f32, f32) {
    ps.befehl(b);
    ps.pflegen();
    let [l, r] = ps.rendern(256, 256);
    (l[0], r[0])
}

#[test]
fn chase_nach_sprung_start_und_stop() {
    let regler = || {
        vec![
            bahn(ReglerArt::Pitchbend, &[(0.0, 8192), (2.0, 12288)]),
            bahn(ReglerArt::Aftertouch, &[(4.0, 50)]),
            bahn(ReglerArt::MODULATION, &[(1.0, 100)]),
            bahn(ReglerArt::SUSTAIN, &[(0.5, 127), (6.0, 0)]),
            bahn(ReglerArt::EXPRESSION, &[(1.0, 40)]),
            bahn(ReglerArt::Cc(74), &[(3.0, 90)]),
        ]
    };
    // Pitchbend und Aftertouch
    let d = ordner("chase-pb");
    let mut ps = laden(&d, &projekt(PB, 0.0, 8.0, Vec::new(), regler()));
    ps.befehl(Befehl::Springen(5.0));
    assert_eq!(nach(&mut ps, Befehl::Abspielen), (0.5, 50.0 / 127.0), "Start mitten im Clip: sofort der Wert, der dort gilt");
    assert_eq!(nach(&mut ps, Befehl::Springen(3.0)), (0.5, 0.0), "Sprung zurück im Lauf: Aftertouch wieder 0");
    assert_eq!(nach(&mut ps, Befehl::Springen(1.0)).0, 0.25, "Sprung auf die Linie");
    assert_eq!(nach(&mut ps, Befehl::Stop), (0.0, 0.0), "Stop: Pitchbend in der Mitte");
    // Modulation und Sustain
    let d = ordner("chase-cc");
    let mut ps = laden(&d, &projekt(CC, 0.0, 8.0, Vec::new(), regler()));
    ps.befehl(Befehl::Springen(5.0));
    assert_eq!(nach(&mut ps, Befehl::Abspielen), (100.0 / 127.0, 1.0));
    assert_eq!(nach(&mut ps, Befehl::Springen(7.0)), (100.0 / 127.0, 0.0), "hinter dem Pedal-Aus");
    assert_eq!(nach(&mut ps, Befehl::Springen(0.25)), (0.0, 0.0), "vor den ersten Punkten: Ruhe");
    assert_eq!(nach(&mut ps, Befehl::Springen(2.0)), (100.0 / 127.0, 1.0));
    assert_eq!(nach(&mut ps, Befehl::Stop), (0.0, 0.0), "Stop: Modulation 0, Pedal los");
    // Expression (Ruhewert 127) und CC 74 (kein Ruhewert)
    let d = ordner("chase-cc2");
    let mut ps = laden(&d, &projekt(CC2, 0.0, 8.0, Vec::new(), regler()));
    ps.befehl(Befehl::Springen(5.0));
    assert_eq!(nach(&mut ps, Befehl::Abspielen), (40.0 / 127.0, 90.0 / 127.0));
    assert_eq!(nach(&mut ps, Befehl::Springen(0.5)), (1.0, 90.0 / 127.0), "Expression zurück auf 127; CC 74 bleibt stehen");
    assert_eq!(nach(&mut ps, Befehl::Springen(5.0)), (40.0 / 127.0, 90.0 / 127.0));
    assert_eq!(nach(&mut ps, Befehl::Stop), (1.0, 90.0 / 127.0), "Stop: Expression 127, CC 74 fährt nicht zu");
}

#[test]
fn cycle_sprung_und_loop_grenze() {
    // Cycle über Schlag 0…2. Pedal an bei Schlag 1 und nie aus: Nach dem Sprung ist es wieder los.
    let mut p = projekt(CC, 0.0, 4.0, Vec::new(), vec![bahn(ReglerArt::SUSTAIN, &[(1.0, 127)]), bahn(ReglerArt::MODULATION, &[(0.5, 60), (1.5, 60), (1.5, 120)])]);
    p.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 2.0 };
    for block in [256usize, 1000] {
        let [l, r] = lauf("regler-cycle", &p, 5 * SPB, block);
        assert_eq!(wechsel(&r), vec![(SPB, 1.0), (2 * SPB, 0.0), (3 * SPB, 1.0), (4 * SPB, 0.0)], "Block {block}");
        let m: Vec<(usize, f32)> = wechsel(&l).into_iter().map(|(s, x)| (s, (x * 127.0).round())).collect();
        assert_eq!(
            m,
            vec![(SPB / 2, 60.0), (SPB * 3 / 2, 120.0), (2 * SPB, 0.0), (SPB * 5 / 2, 60.0), (SPB * 7 / 2, 120.0), (4 * SPB, 0.0), (SPB * 9 / 2, 60.0)],
            "Block {block}: Modulation nach jedem Cycle-Sprung wie am Anfang"
        );
    }
    // Pedal über den ganzen Cycle unten: Am Sprung wird es für ein Sample gelöst (sonst klängen
    // die Noten vom Ende des Cycles weiter) und steht danach wieder
    p.spuren[0].clips[0].inhalt = ClipInhalt::Midi(MidiClip { noten: Vec::new(), regler: vec![bahn(ReglerArt::SUSTAIN, &[(0.0, 127)])], ..Default::default() });
    let [_, r] = lauf("regler-cycle-pedal", &p, 3 * SPB, 256);
    assert_eq!(wechsel(&r), vec![(0, 1.0), (2 * SPB, 0.0), (2 * SPB + 1, 1.0)]);
    // Loop eines Clips (OSY-11): Durchgang 1 Schlag, an jeder Loop-Grenze beginnt der Inhalt neu
    let mut p = projekt(CC, 0.0, 3.0, Vec::new(), vec![bahn(ReglerArt::SUSTAIN, &[(0.5, 127)])]);
    p.spuren[0].clips[0].schleife = Some(Schleife { laenge: 1.0, versatz: 0.0 });
    let [_, r] = lauf("regler-loop", &p, 4 * SPB, 300);
    assert_eq!(wechsel(&r), vec![(SPB / 2, 1.0), (SPB, 0.0), (SPB * 3 / 2, 1.0), (2 * SPB, 0.0), (SPB * 5 / 2, 1.0), (3 * SPB, 0.0)]);
}

// ------------------------------------------------------------------------------------------
// Hörbar: Pitchbend verschiebt die Tonhöhe, Sustain hält Noten, Expression regelt
// ------------------------------------------------------------------------------------------

#[test]
fn synth_tonhoehe_sustain_und_expression() {
    // a' (440 Hz) über 2 Schläge; ab Schlag 1 Pitchbend einen Halbton hoch (halber Weg bei ±2)
    let p = projekt(SYNTH, 0.0, 8.0, vec![note(69, 0.0, 2.0)], vec![bahn(ReglerArt::Pitchbend, &[(1.0, 8192 + 4096)])]);
    let [l, _] = lauf("synth-pb", &p, 3 * SPB, 256);
    let f0 = frequenz(&l[2000..SPB - 2000]);
    let f1 = frequenz(&l[SPB + 2000..2 * SPB - 2000]);
    assert!((f0 - 440.0).abs() < 0.05, "ohne Bend {f0} Hz");
    assert!((f1 - 440.0 * 2f64.powf(1.0 / 12.0)).abs() < 0.05, "mit Bend {f1} Hz statt 466,16");
    assert!(l[2 * SPB..].iter().all(|&x| x == 0.0), "Note zu Ende");
    // Sustain: Note bis Schlag 1, Pedal von 0,5 bis 2: klingt bis Schlag 2
    let p = projekt(SYNTH, 0.0, 8.0, vec![note(69, 0.0, 1.0)], vec![bahn(ReglerArt::SUSTAIN, &[(0.5, 127), (2.0, 0)])]);
    let [l, _] = lauf("synth-pedal", &p, 3 * SPB, 256);
    assert!(rms(&l[SPB + 100..2 * SPB - 100]) > 0.15, "Pedal hält die Note");
    assert!(l[2 * SPB..].iter().all(|&x| x == 0.0), "Pedal los: still");
    // ohne Pedal endet sie bei Schlag 1
    let p = projekt(SYNTH, 0.0, 8.0, vec![note(69, 0.0, 1.0)], Vec::new());
    let [l, _] = lauf("synth-ohne", &p, 3 * SPB, 256);
    assert!(l[SPB..].iter().all(|&x| x == 0.0));
    // Expression halbiert den Pegel ab Schlag 1
    let p = projekt(SYNTH, 0.0, 8.0, vec![note(69, 0.0, 2.0)], vec![bahn(ReglerArt::EXPRESSION, &[(0.0, 127), (1.0, 127), (1.0, 64)])]);
    let [l, _] = lauf("synth-expr", &p, 2 * SPB, 256);
    let v = rms(&l[SPB + 100..2 * SPB - 100]) / rms(&l[100..SPB - 100]);
    assert!((v - 64.0 / 127.0).abs() < 0.005, "{v}");
}

#[test]
fn clap_dialekt_bekommt_noten_expression_und_nachgebildetes_pedal() {
    // Plugin ohne MIDI-Dialekt: Pitchbend als Tuning (±2 Halbtöne), Aftertouch als Pressure
    let regler = vec![bahn(ReglerArt::Pitchbend, &[(0.0, 16383), (1.0, 16383), (1.0, 0)]), bahn(ReglerArt::Aftertouch, &[(0.5, 127)])];
    let [l, r] = lauf("ausdruck", &projekt(AUSDRUCK, 0.0, 2.0, Vec::new(), regler), 3 * SPB, 256);
    assert!((l[100] - 8191.0 / 8192.0).abs() < 1e-6, "Tuning fast +2 Halbtöne: {}", l[100]);
    assert_eq!(l[SPB], -1.0, "Tuning −2 Halbtöne");
    assert_eq!(l[2 * SPB], 0.0, "Clip-Ende: zurück");
    assert_eq!(wechsel(&r), vec![(SPB / 2, 1.0), (2 * SPB, 0.0)]);
    // Sustain: Der Host hält das Note-Off zurück, bis das Pedal losgelassen wird; CC 1 → Vibrato
    let regler = vec![bahn(ReglerArt::SUSTAIN, &[(0.5, 127), (2.0, 0)]), bahn(ReglerArt::MODULATION, &[(0.25, 127)])];
    let [l, r] = lauf("ausdruck-noten", &projekt(AUSDRUCK_NOTEN, 0.0, 4.0, vec![note(60, 0.0, 1.0), note(64, 0.0, 1.5)], regler), 3 * SPB, 256);
    assert_eq!(wechsel(&l), vec![(0, 2.0 / 8.0), (2 * SPB, 0.0)], "beide Noten klingen bis zum Pedal-Aus");
    assert_eq!(wechsel(&r), vec![(SPB / 4, 1.0)]);
}

// ------------------------------------------------------------------------------------------
// Live und Aufnahme
// ------------------------------------------------------------------------------------------

/// Bis zum Ereignis `MidiAufgenommen` weiterrechnen.
fn aufnahme_holen(ps: &mut Pruefstand) -> (Vec<Note>, Vec<ReglerSpur>, f64) {
    let (mut l, mut r) = (vec![0f32; 128], vec![0f32; 128]);
    let t0 = std::time::Instant::now();
    while t0.elapsed() < Duration::from_secs(5) {
        ps.block(&mut l, &mut r);
        for e in ps.ereignisse() {
            match e {
                Ereignis::MidiAufgenommen { noten, regler, position, .. } => return (noten, regler, position),
                Ereignis::Fehler(f) => panic!("{f}"),
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("keine MIDI-Aufnahme");
}

fn punkte(r: &ReglerSpur) -> Vec<(f64, u16)> {
    r.punkte.iter().map(|p| (p.zeit, p.wert)).collect()
}

#[test]
fn live_und_aufnahme_speichern_regler_mit_den_noten() {
    let d = ordner("regler-aufnahme");
    let mut p = projekt(CC, 0.0, 0.0, Vec::new(), Vec::new());
    p.spuren[0].clips.clear();
    p.spuren[0].aufnahme = true;
    let spur = p.spuren[0].id.clone();
    let mut ps = laden(&d, &p);
    ps.befehl(Befehl::SpurAusgewaehlt { spur_id: Some(spur.clone()) });
    ps.projekt(&p);
    ps.befehl(Befehl::Aufnahme);
    ps.pflegen();
    let (mut l, mut r) = (vec![0f32; 128], vec![0f32; 128]);
    let (mut live_l, mut live_r) = (Vec::new(), Vec::new());
    for b in 0..300usize {
        let midi: Vec<MidiEin> = match b {
            10 => vec![MidiEin::neu(0, [0x90, 60, 100])],
            20 => vec![MidiEin::neu(32, [0xB0, 64, 127])],
            40 => vec![MidiEin::neu(5, [0xB0, 1, 77])],
            41 => vec![MidiEin::neu(0, [0xB0, 1, 80])],
            50 => vec![MidiEin::neu(7, [0xE0, 1, 100]), MidiEin::neu(9, [0xD0, 55, 0]), MidiEin::neu(11, [0xB0, 74, 33])],
            103 => vec![MidiEin::neu(96, [0x80, 60, 0])],
            200 => vec![MidiEin::neu(64, [0xB0, 64, 0])],
            _ => vec![],
        };
        ps.block_mit(&[], &midi, &mut l, &mut r);
        live_l.extend_from_slice(&l);
        live_r.extend_from_slice(&r);
    }
    // Live: Was vom Keyboard kommt, erreicht das Instrument im selben Block auf dem Sample
    assert_eq!(wechsel(&live_r), vec![(20 * 128 + 32, 1.0), (200 * 128 + 64, 0.0)]);
    assert_eq!(wechsel(&live_l), vec![(40 * 128 + 5, 77.0 / 127.0), (41 * 128, 80.0 / 127.0)]);
    ps.befehl(Befehl::Stop);
    let (noten, regler, position) = aufnahme_holen(&mut ps);
    let schlag = |block: usize, off: usize| (block * 128 + off) as f64 / SPB as f64 - position;
    assert_eq!(noten.len(), 1);
    assert!((noten[0].start - schlag(10, 0)).abs() < 1e-9);
    let finde = |art: ReglerArt| regler.iter().find(|r| r.art == art).unwrap_or_else(|| panic!("{art:?} fehlt")).clone();
    let nah = |ist: Vec<(f64, u16)>, soll: Vec<(f64, u16)>| {
        assert_eq!(ist.len(), soll.len(), "{ist:?} statt {soll:?}");
        for (a, b) in ist.iter().zip(&soll) {
            assert!((a.0 - b.0).abs() < 1e-9 && a.1 == b.1, "{ist:?} statt {soll:?}");
        }
    };
    nah(punkte(&finde(ReglerArt::SUSTAIN)), vec![(schlag(20, 32), 127), (schlag(200, 64), 0)]);
    nah(punkte(&finde(ReglerArt::MODULATION)), vec![(schlag(40, 5), 77), (schlag(41, 0), 80)]);
    nah(punkte(&finde(ReglerArt::Pitchbend)), vec![(schlag(50, 7), 100 * 128 + 1)]);
    nah(punkte(&finde(ReglerArt::Aftertouch)), vec![(schlag(50, 9), 55)]);
    nah(punkte(&finde(ReglerArt::Cc(74))), vec![(schlag(50, 11), 33)]);
    assert_eq!(regler.len(), 5);
    // Der aufgenommene Clip spielt die Regler an derselben Stelle wieder ab wie live gespielt
    p.spuren[0].aufnahme = false;
    p.spuren[0].clip_hinzufuegen("Aufnahme", position, 4.0, ClipInhalt::Midi(MidiClip { noten, regler, ..Default::default() }));
    let mut ps = laden(&ordner("regler-aufnahme-wiedergabe"), &p);
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let [wl, wr] = ps.rendern(300 * 128, 128);
    assert_eq!(wechsel(&wr), wechsel(&live_r), "Sustain: Wiedergabe wie gespielt");
    // Modulation: an den gespielten Stellen derselbe Wert; dazwischen legt die Wiedergabe eine
    // Linie (hier 123 Samples lang), also Werte zwischen den beiden gespielten
    for s in [0usize, 40 * 128 + 4, 40 * 128 + 5, 41 * 128, 41 * 128 + 500, 299 * 128] {
        assert_eq!(wl[s], live_l[s], "Modulation bei Sample {s}");
    }
    assert!(wl[40 * 128 + 5..41 * 128].iter().all(|&x| (77.0 / 127.0..=80.0 / 127.0).contains(&x)));
}

#[test]
fn cycle_aufnahme_fuehrt_regler_zusammen() {
    let d = ordner("regler-cycle-aufnahme");
    let mut p = projekt(CC, 0.0, 0.0, Vec::new(), Vec::new());
    p.spuren[0].clips.clear();
    p.spuren[0].aufnahme = true;
    p.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 2.0 };
    let mut ps = laden(&d, &p);
    ps.befehl(Befehl::Aufnahme);
    ps.pflegen();
    let (mut l, mut r) = (vec![0f32; 128], vec![0f32; 128]);
    // ein Durchgang = 2 Schläge = 375 Blöcke zu 128 Samples
    for b in 0..800usize {
        let midi: Vec<MidiEin> = match b {
            // erster Durchgang: Note, Pedal, Rad
            10 => vec![MidiEin::neu(0, [0x90, 60, 100])],
            100 => vec![MidiEin::neu(0, [0xB0, 64, 127])],
            150 => vec![MidiEin::neu(0, [0xB0, 1, 100])],
            160 => vec![MidiEin::neu(0, [0xB0, 1, 90])],
            190 => vec![MidiEin::neu(0, [0x80, 60, 0])],
            200 => vec![MidiEin::neu(0, [0xB0, 64, 0])],
            // zweiter Durchgang: nur das Rad, an derselben Stelle im Takt
            525 => vec![MidiEin::neu(0, [0xB0, 1, 20])],
            530 => vec![MidiEin::neu(0, [0xB0, 1, 30])],
            _ => vec![],
        };
        ps.block_mit(&[], &midi, &mut l, &mut r);
        if b % 50 == 0 {
            ps.pflegen();
        }
    }
    ps.befehl(Befehl::Stop);
    let (noten, regler, position) = aufnahme_holen(&mut ps);
    assert_eq!(position, 0.0);
    assert_eq!(noten.len(), 1, "Noten zusammengeführt wie bisher");
    let t = |block: usize| block as f64 * 128.0 / SPB as f64;
    let pedal = regler.iter().find(|r| r.art == ReglerArt::SUSTAIN).unwrap();
    assert_eq!(punkte(pedal), vec![(t(100), 127), (t(200), 0)], "Pedal aus dem ersten Durchgang bleibt");
    let rad = regler.iter().find(|r| r.art == ReglerArt::MODULATION).unwrap();
    assert_eq!(punkte(rad), vec![(t(150), 20), (t(155), 30), (t(160), 90)], "zweiter Durchgang ersetzt das Rad dort, wo er es bewegt hat");
}

// ------------------------------------------------------------------------------------------
// Echtzeit, Export, Neu-Öffnen
// ------------------------------------------------------------------------------------------

/// Stück mit allem: Noten, Pitchbend-Linie, Pedal, Expression, Loop-Clip.
fn stueck() -> Projekt {
    let noten = vec![note(57, 0.0, 1.0), note(64, 0.5, 0.75), note(69, 2.0, 1.5)];
    let regler = vec![
        bahn(ReglerArt::Pitchbend, &[(0.0, 8192), (1.0, 12000), (2.0, 4000), (3.0, 8192)]),
        bahn(ReglerArt::SUSTAIN, &[(0.25, 127), (1.75, 0), (2.5, 127)]),
        bahn(ReglerArt::EXPRESSION, &[(0.0, 127), (2.0, 60), (3.5, 110)]),
        bahn(ReglerArt::MODULATION, &[(0.0, 0), (4.0, 127)]),
    ];
    let mut p = projekt(SYNTH, 0.5, 4.0, noten, regler);
    let s = &mut p.spuren[0];
    let c = s.clip_hinzufuegen("Loop", 5.0, 3.0, ClipInhalt::Midi(MidiClip { noten: vec![note(72, 0.0, 0.5)], regler: vec![bahn(ReglerArt::Pitchbend, &[(0.0, 8192), (1.0, 16383)])], ..Default::default() }));
    c.schleife = Some(Schleife { laenge: 1.0, versatz: 0.0 });
    p
}

#[test]
fn keine_reservierung_im_audio_thread() {
    let d = ordner("regler-echtzeit");
    let mut p = stueck();
    p.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 7.0 };
    let mut ps = laden(&d, &p);
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let (mut l, mut r) = (vec![0f32; 256], vec![0f32; 256]);
    let vorher = violation_count();
    let mut laut = 0f32;
    for b in 0..2000usize {
        match b {
            500 => ps.befehl(Befehl::Springen(3.0)),
            900 => ps.befehl(Befehl::Stop),
            950 => ps.befehl(Befehl::Abspielen),
            1500 => ps.befehl(Befehl::Springen(5.5)),
            _ => {}
        }
        assert_no_alloc(|| ps.block(&mut l, &mut r));
        laut = laut.max(rms(&l));
    }
    assert_eq!(violation_count() - vorher, 0, "Reservierungen im Audio-Thread");
    assert!(laut > 0.05, "es hat auch etwas geklungen");
}

fn wav_lesen(pfad: &std::path::Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(|s| s.unwrap()).collect()
}

#[test]
fn export_wie_wiedergabe_und_nach_neu_oeffnen() {
    let d = ordner("regler-export");
    let p = stueck();
    let gesamt = 9 * SPB;
    // Wiedergabe: Prüfstand in Blöcken wie PipeWire sie liefert
    let mut ps = laden(&d, &p);
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let [wl, wr] = ps.rendern(gesamt, 256);
    assert!(rms(&wl) > 0.02, "Wiedergabe klingt");
    // Export (rechnet in anderen Blöcken, eigener Plugin-Prozess)
    let export = |p: &Projekt, name: &str| {
        let ziel = d.join(name);
        let e = Export { ziel: ziel.clone(), bereich: Some((0.0, 9.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
        Engine::exportieren(p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
        wav_lesen(&ziel)
    };
    let v = export(&p, "mix.wav");
    assert_eq!(v.len(), 2 * gesamt);
    let abweichung = (0..gesamt).map(|i| (v[2 * i] - wl[i]).abs().max((v[2 * i + 1] - wr[i]).abs())).fold(0f32, f32::max);
    assert_eq!(abweichung, 0.0, "Export weicht von der Wiedergabe ab");
    // Speichern → Neu-Öffnen: gleiches Projekt, gleicher Klang
    let json = p.als_json();
    let q = Projekt::aus_json(&json).unwrap();
    assert_eq!(q, p);
    assert_eq!(q.als_json(), json);
    let v2 = export(&q, "mix-neu.wav");
    assert!(v2 == v, "nach Neu-Öffnen klingt es anders");
    // Gegenprobe: ohne die Regler klingt es anders (der Test misst also wirklich die Regler)
    let mut ohne = p.clone();
    for c in &mut ohne.spuren[0].clips {
        if let ClipInhalt::Midi(m) = &mut c.inhalt {
            m.regler.clear();
        }
    }
    assert!(export(&ohne, "mix-ohne.wav") != v);
}

// ------------------------------------------------------------------------------------------
// Echtes Plugin: Serum 2 als VST3 (IMidiMapping), offline
// ------------------------------------------------------------------------------------------

/// Grundfrequenz über die Autokorrelation (für beliebige Wellenformen).
fn grundfrequenz(x: &[f32]) -> f64 {
    let n = 8192.min(x.len() / 2);
    let (min, max) = (SR as usize / 1000, SR as usize / 60);
    let akf = |lag: usize| -> f64 { (0..n).map(|i| x[i] as f64 * x[i + lag] as f64).sum() };
    let e0 = akf(0).max(1e-12);
    // erstes deutliches Maximum (nicht ein Vielfaches der Periode)
    let werte: Vec<f64> = (0..=max + 1).map(|l| if l < min { 0.0 } else { akf(l) / e0 }).collect();
    let spitze = werte.iter().cloned().fold(0.0, f64::max);
    let lag = (min + 1..max).find(|&l| werte[l] > 0.9 * spitze && werte[l] >= werte[l - 1] && werte[l] >= werte[l + 1]).expect("keine Periode");
    let (a, b, c) = (werte[lag - 1], werte[lag], werte[lag + 1]);
    let fein = if (a - 2.0 * b + c).abs() > 1e-12 { 0.5 * (a - c) / (a - 2.0 * b + c) } else { 0.0 };
    SR as f64 / (lag as f64 + fein)
}

#[test]
fn serum_vst3_pitchbend_verschiebt_die_tonhoehe() {
    let Some(pfad) = plugin("~/.vst3/Serum2.vst3") else {
        eprintln!("Serum 2 fehlt, Test übersprungen");
        return;
    };
    testplugin();
    let d = ordner("regler-serum");
    let bauen = |regler: Vec<ReglerSpur>, noten: Vec<Note>| {
        let mut p = Projekt::neu("Serum", 120.0);
        let s = p.spur_hinzufuegen("Lead", SpurArt::Midi);
        let g = s.kanal.plugin_hinzufuegen(PluginFormat::Vst3, &pfad, "", "Serum 2");
        g.instrument = true;
        s.clip_hinzufuegen("Clip", 0.0, 8.0, ClipInhalt::Midi(MidiClip { noten, regler, ..Default::default() }));
        p
    };
    let export = |p: &Projekt, name: &str, bereich: (f64, f64)| -> Vec<f32> {
        let ziel = d.join(name);
        let e = Export { ziel: ziel.clone(), bereich: Some(bereich), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
        Engine::exportieren(p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
        let v = wav_lesen(&ziel);
        (0..v.len() / 2).map(|i| 0.5 * (v[2 * i] + v[2 * i + 1])).collect()
    };
    // a (220 Hz) über 8 Schläge; bei Schlag 4 springt der Pitchbend ganz nach oben
    let lang = vec![Note { tonhoehe: 57, start: 0.0, laenge: 8.0, anschlag: 100, kanal: 0, stumm: false }];
    let p = bauen(vec![bahn(ReglerArt::Pitchbend, &[(0.0, 8192), (4.0, 8192), (4.0, 16383)])], lang.clone());
    let x = export(&p, "bend.wav", (0.0, 8.0));
    let f0 = grundfrequenz(&x[SPB..3 * SPB]);
    let f1 = grundfrequenz(&x[5 * SPB..7 * SPB]);
    let halbtoene = 12.0 * (f1 / f0).log2();
    eprintln!("Serum 2 (VST3): ohne Bend {f0:.2} Hz, mit Bend {f1:.2} Hz = {halbtoene:+.2} Halbtöne");
    assert!((f0 - 220.0).abs() < 3.0, "Grundton {f0} Hz");
    assert!(halbtoene > 0.9, "Pitchbend kommt nicht an: {halbtoene:+.2} Halbtöne");
    // Chase: Start bei Schlag 5, hinter dem Pitchbend-Punkt. Die Note bei Schlag 6 klingt hoch,
    // obwohl der Punkt selbst nie abgespielt wurde.
    let zwei = vec![Note { tonhoehe: 57, start: 0.0, laenge: 3.0, anschlag: 100, kanal: 0, stumm: false }, Note { tonhoehe: 57, start: 6.0, laenge: 2.0, anschlag: 100, kanal: 0, stumm: false }];
    let q = bauen(vec![bahn(ReglerArt::Pitchbend, &[(0.0, 8192), (4.0, 8192), (4.0, 16383)])], zwei);
    let y = export(&q, "bend-ab-5.wav", (5.0, 8.0));
    assert!(rms(&y[..SPB - 2000]) < 1e-3, "vor der zweiten Note still");
    let f2 = grundfrequenz(&y[SPB + SPB / 4..3 * SPB - SPB / 4]);
    eprintln!("Serum 2 (VST3): Start bei Schlag 5, Note bei Schlag 6: {f2:.2} Hz");
    assert!((12.0 * (f2 / f1).log2()).abs() < 0.1, "Chase: {f2} Hz statt {f1} Hz");
    // Gegenprobe ohne Regler: Tonhöhe bleibt
    let z = export(&bauen(Vec::new(), lang), "ohne.wav", (0.0, 8.0));
    let f3 = grundfrequenz(&z[5 * SPB..7 * SPB]);
    assert!((12.0 * (f3 / f0).log2()).abs() < 0.1, "ohne Bend: {f3} Hz");
    // Sustain: Note bis Schlag 1, Pedal bis Schlag 5: Zwischen Schlag 2 und 4 klingt es noch,
    // ohne Pedal nicht
    let kurz = vec![Note { tonhoehe: 57, start: 0.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false }];
    let mit = export(&bauen(vec![bahn(ReglerArt::SUSTAIN, &[(0.5, 127), (5.0, 0)])], kurz.clone()), "pedal.wav", (0.0, 8.0));
    let ohne = export(&bauen(Vec::new(), kurz), "pedal-ohne.wav", (0.0, 8.0));
    let (a, b) = (rms(&mit[2 * SPB..4 * SPB]), rms(&ohne[2 * SPB..4 * SPB]));
    eprintln!("Serum 2 (VST3): Schlag 2–4 mit Pedal RMS {a:.5}, ohne {b:.5}; nach Pedal-Aus (Schlag 6–8) {:.5}", rms(&mit[6 * SPB..]));
    assert!(a > 10.0 * b.max(1e-5), "Sustain kommt nicht an: mit {a}, ohne {b}");
    assert!(rms(&mit[6 * SPB..]) < 0.1 * a, "nach dem Loslassen klingt es weiter");
}

// ------------------------------------------------------------------------------------------
// yabridge: Kontakt 8 (Windows-VST3 über Wine). Nur von Hand, weil Wine starten muss:
// `cargo test -p osynth-engine --test midi_regler yabridge -- --ignored --nocapture`
// ------------------------------------------------------------------------------------------

/// Ein yabridge-Instrument bekommt dieselben Ereignisse (derselbe VST3-Weg im Worker): Der
/// Export mit Pitchbend, Modulation und Sustain läuft durch, das Plugin bleibt am Leben. Ohne
/// geladenes Kontakt-Instrument klingt nichts, die Wirkung lässt sich so nicht messen.
#[test]
#[ignore]
fn yabridge_kontakt_bekommt_regler_ohne_ausfall() {
    let Some(pfad) = plugin("~/.vst3/yabridge/Kontakt 8.vst3") else {
        eprintln!("Kontakt 8 (yabridge) fehlt, Test übersprungen");
        return;
    };
    testplugin();
    let d = ordner("regler-yabridge");
    let mut p = Projekt::neu("Kontakt", 120.0);
    let s = p.spur_hinzufuegen("Kontakt", SpurArt::Midi);
    let g = s.kanal.plugin_hinzufuegen(PluginFormat::Vst3, &pfad, "", "Kontakt 8");
    g.instrument = true;
    let regler = vec![
        bahn(ReglerArt::Pitchbend, &[(0.0, 8192), (2.0, 16383), (3.0, 0)]),
        bahn(ReglerArt::MODULATION, &[(0.0, 0), (4.0, 127)]),
        bahn(ReglerArt::SUSTAIN, &[(0.5, 127), (3.5, 0)]),
        bahn(ReglerArt::Aftertouch, &[(1.0, 90)]),
    ];
    s.clip_hinzufuegen("Clip", 0.0, 4.0, ClipInhalt::Midi(MidiClip { noten: vec![note(60, 0.0, 2.0), note(64, 1.0, 2.0)], regler, ..Default::default() }));
    let ziel = d.join("kontakt.wav");
    let e = Export { ziel: ziel.clone(), bereich: Some((0.0, 6.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    let t0 = std::time::Instant::now();
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).expect("Export mit Kontakt 8");
    let v = wav_lesen(&ziel);
    assert_eq!(v.len(), 2 * 6 * SPB);
    assert!(v.iter().all(|x| x.is_finite()));
    eprintln!("Kontakt 8 (yabridge): Export mit Reglern in {:.1} s durchgelaufen, RMS {:.5}", t0.elapsed().as_secs_f64(), rms(&v));
}
