//! OSY-26 Step-Sequencer: Muster-Clips und das eingebaute Drum-Kit im Audio-Kern.
//!
//! * Steps liegen auf dem berechneten Sample (auch bei krummem Tempo, über Blockgrenzen, in
//!   Wiederholungen und nach einem Versatz), Swing ist nachgemessen.
//! * Drum-Kit: Anschlag, Lautstärke, Pan, Tonhöhe, Choke-Gruppe, Neuanschlag ohne Knacken.
//! * Stop mitten im Schlag, Cycle, Springen: nichts hängt.
//! * Wiedergabe und WAV-Export sind bitgleich.
//! * Der Audio-Thread reserviert dabei nichts (`assert_no_alloc`).
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Befehl, Engine, Export};
use osynth_modell::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// Kurzer Schlag: ein Sample mit Wert `a`, danach Stille (Stereo, damit der Pan in der Mitte
/// nichts ändert).
fn schlag(dir: &std::path::Path, name: &str, a: f32) -> SampleVerweis {
    let mut x = vec![0f32; 16];
    x[0] = a;
    wav(dir, name, &[x.clone(), x], SR)
}

/// MIDI-Spur „Drums“ mit Kit: Kick (36), Hat zu (42), Hat offen (46).
fn drums(p: &mut Projekt, kick: SampleVerweis, hat: SampleVerweis, offen: SampleVerweis) {
    let s = p.spur_hinzufuegen("Drums", SpurArt::Midi);
    let kit = s.drumkit_mut().unwrap();
    kit.klang_setzen(Klang::neu("Kick", 36, kick));
    kit.klang_setzen(Klang::neu("Hat zu", 42, hat));
    kit.klang_setzen(Klang::neu("Hat offen", 46, offen));
}

/// Muster mit Zeilen für Kick, Hat zu, Hat offen und den Steps je Zeile (voller Anschlag).
fn muster(name: &str, kick: &[u16], hat: &[u16], offen: &[u16]) -> Muster {
    let mut m = Muster::neu(name);
    for (zname, ton, steps) in [("Kick", 36, kick), ("Hat zu", 42, hat), ("Hat offen", 46, offen)] {
        let id = m.zeile_hinzufuegen(zname, ton, 0);
        for &nr in steps {
            m.zeile_mut(&id).unwrap().setzen(nr, Some(127));
        }
    }
    m
}

/// Stellen, an denen ein Signal von null auf nicht null springt, mit dem Wert dort.
fn anschlaege(x: &[f32]) -> Vec<(usize, f32)> {
    (0..x.len()).filter(|&i| x[i] != 0.0 && (i == 0 || x[i - 1] == 0.0)).map(|i| (i, x[i])).collect()
}

#[test]
fn steps_liegen_auf_dem_berechneten_sample() {
    let d = ordner("steps-zeit");
    let (kick, hat, offen) = (schlag(&d, "kick.wav", 0.8), schlag(&d, "hat.wav", 0.3), schlag(&d, "offen.wav", 0.1));
    for tempo in [120.0, 133.0, 87.5] {
        let mut p = Projekt::neu("Steps", tempo);
        drums(&mut p, kick.clone(), hat.clone(), offen.clone());
        let m = muster("Beat", &[0, 4, 8, 12], &[2, 3, 6, 10, 14, 15], &[]);
        let mid = m.id.clone();
        p.muster_setzen(m);
        // Clip ab Schlag 2, 9 Schläge: zwei ganze Durchgänge und ein Schlag vom dritten
        p.muster_clip_anlegen(0, &mid, 2.0, 9.0).unwrap();
        let spb = SR as f64 * 60.0 / tempo;
        let n = (12.0 * spb) as usize;
        let mut soll: Vec<(usize, f32)> = Vec::new();
        for durchgang in 0..3 {
            for (steps, a) in [(vec![0u16, 4, 8, 12], 0.8f32), (vec![2, 3, 6, 10, 14, 15], 0.3)] {
                for nr in steps {
                    let b = 2.0 + durchgang as f64 * 4.0 + nr as f64 * 0.25;
                    if b < 11.0 {
                        soll.push(((b * spb).round() as usize, a));
                    }
                }
            }
        }
        soll.sort_by_key(|x| x.0);
        let mut erster: Option<Vec<f32>> = None;
        for block in [64usize, 256, 777, 4096] {
            let mut ps = pruefstand(&d);
            starten(&mut ps, &p);
            let [l, r] = ps.rendern(n, block);
            assert_eq!(l, r, "Mitte: beide Seiten gleich");
            assert_eq!(anschlaege(&l), soll, "Tempo {tempo}, Block {block}");
            match &erster {
                Some(e) => assert_eq!(&l, e, "Blockgröße {block} ändert nichts"),
                None => erster = Some(l),
            }
        }
    }
}

#[test]
fn swing_schrittweite_und_versatz() {
    let d = ordner("steps-swing");
    let (kick, hat, offen) = (schlag(&d, "kick.wav", 0.8), schlag(&d, "hat.wav", 0.3), schlag(&d, "offen.wav", 0.1));
    let mut p = Projekt::neu("Swing", 120.0);
    drums(&mut p, kick, hat, offen);
    // Hat auf jedem Step, Swing 50 %: jeder zweite Step rückt um 0,5 · 1/32 = 1500 Samples
    let mut m = muster("Swing", &[], &(0..16).collect::<Vec<u16>>(), &[]);
    m.swing = 0.5;
    let mid = m.id.clone();
    p.muster_setzen(m);
    p.muster_clip_anlegen(0, &mid, 0.0, 4.0).unwrap();
    let hoeren = |p: &Projekt, n: usize| {
        let mut ps = pruefstand(&d);
        starten(&mut ps, p);
        anschlaege(&ps.rendern(n, 512)[0]).into_iter().map(|x| x.0).collect::<Vec<_>>()
    };
    let soll: Vec<usize> = (0..16).map(|nr| nr * 6000 + if nr % 2 == 1 { 1500 } else { 0 }).collect();
    assert_eq!(hoeren(&p, 96000), soll, "Swing 50 %");
    // Triolen-Swing (2/3): der zweite Step liegt bei 2/3 des Paars = 8000 Samples nach dem ersten
    p.muster_mut(&mid).unwrap().swing = 2.0 / 3.0;
    let h = hoeren(&p, 96000);
    assert_eq!((h[0], h[1], h[2], h[3]), (0, 8000, 12000, 20000));
    // Achteltriolen: 8000 Samples je Step, kein Swing; 16 Steps sind 5⅓ Schläge
    let m = p.muster_mut(&mid).unwrap();
    m.schritt = Schrittweite::AchtelTriole;
    p.spuren[0].clips[0].laenge = 16.0 / 3.0;
    let h = hoeren(&p, 128_000);
    assert_eq!(h, (0..16).map(|nr| nr * 8000).collect::<Vec<_>>(), "Achteltriolen");
    // 1/32 mit Länge 8 (ein Schlag): Clip über zwei Schläge, Anfang um 3/32 im Muster versetzt
    // (wie nach dem Teilen): erst die Steps 3 … 7, dann wieder alle acht, dann 0 … 2
    let m = p.muster_mut(&mid).unwrap();
    m.schritt = Schrittweite::Zweiunddreissigstel;
    m.laenge = 8;
    m.swing = 0.0;
    p.spuren[0].clips[0].laenge = 2.0;
    p.spuren[0].clips[0].schleife = Some(Schleife { laenge: 1.0, versatz: 0.375 });
    let h = hoeren(&p, 60_000);
    assert_eq!(h, (0..16).map(|k| k * 3000).collect::<Vec<_>>(), "16 Steps zu je 3000 Samples, lückenlos über die Grenze");
    // nur Step 0 gesetzt: mit Versatz 3 Steps kommt er nach 5 Steps und danach alle 8
    p.muster_mut(&mid).unwrap().zeilen[1].steps.retain(|s| s.nr == 0);
    assert_eq!(hoeren(&p, 60_000), vec![15_000, 39_000]);
}

#[test]
fn kit_pegel_pan_tonhoehe() {
    let d = ordner("steps-kit");
    // Gleichspannung 0,5 (Stereo, 0,2 s), Mono 0,4, Sinus 480 Hz (Stereo, 0,2 s)
    let dc = wav(&d, "dc.wav", &gleich(0.5, 0.5, 0.2), SR);
    let mono = wav(&d, "mono.wav", &[vec![0.4; 9600]], SR);
    let sinus: Vec<f32> = (0..9600).map(|i| (std::f64::consts::TAU * 480.0 * i as f64 / SR as f64).sin() as f32 * 0.5).collect();
    let sin = wav(&d, "sin.wav", &[sinus.clone(), sinus], SR);
    let mut p = Projekt::neu("Kit", 120.0);
    drums(&mut p, dc.clone(), mono, sin);
    // Kick auf Schlag 0 mit vollem, auf Schlag 1 mit halbem Anschlag
    let mut m = muster("Pegel", &[0, 4], &[], &[]);
    m.zeilen[0].setzen(4, Some(64));
    let mid = m.id.clone();
    p.muster_setzen(m);
    p.muster_clip_anlegen(0, &mid, 0.0, 4.0).unwrap();
    let hoeren = |p: &Projekt, n: usize| {
        let mut ps = pruefstand(&d);
        starten(&mut ps, p);
        ps.rendern(n, 256)
    };
    let [l, r] = hoeren(&p, 48_000);
    assert!(l[..9600].iter().all(|x| *x == 0.5) && l[9600..24000].iter().all(|x| *x == 0.0), "voller Anschlag, Sample zu Ende");
    let halb = 0.5 * (64.0f32 / 127.0).powi(2);
    assert!((l[24000] - halb).abs() < 1e-7 && (r[30000] - halb).abs() < 1e-7, "Anschlag 64: Pegel × (64/127)²");
    // Lautstärke des Klangs −6 dB, Pan ganz links (Stereo-Sample: Balance)
    let kit = p.spuren[0].drumkit.as_mut().unwrap();
    kit.klang_mut(36).unwrap().lautstaerke_db = -6.0;
    kit.klang_mut(36).unwrap().pan = -1.0;
    let [l, r] = hoeren(&p, 12_000);
    let gemessen = 20.0 * (l[100] / 0.5).log10();
    assert!((gemessen + 6.0).abs() < 0.01, "Lautstärke gemessen {gemessen} dB");
    assert!(r[..9600].iter().all(|x| x.abs() < 1e-6), "ganz links: rechts still");
    // Spurfader −12 dB wirkt obendrauf
    p.spuren[0].kanal.lautstaerke_db = -12.0;
    let [l, _] = hoeren(&p, 12_000);
    let gemessen = 20.0 * (l[100] / 0.5).log10();
    assert!((gemessen + 18.0).abs() < 0.01, "mit Spurfader {gemessen} dB");
    p.spuren[0].kanal.lautstaerke_db = 0.0;
    // Zeilen-Lautstärke im Muster −12 dB: über den Anschlag, am Kit genau −12 dB (± Rundung)
    let kit = p.spuren[0].drumkit.as_mut().unwrap();
    kit.klang_mut(36).unwrap().lautstaerke_db = 0.0;
    kit.klang_mut(36).unwrap().pan = 0.0;
    p.muster_mut(&mid).unwrap().zeilen[0].lautstaerke_db = -12.0;
    let [l, _] = hoeren(&p, 12_000);
    let gemessen = 20.0 * (l[100] / 0.5).log10();
    assert!((gemessen + 12.0).abs() < 0.15, "Zeilen-Lautstärke {gemessen} dB");
    // Mono-Sample (Hat zu): Mitte −3 dB je Seite, ganz rechts nur rechts mit vollem Pegel
    let m = p.muster_mut(&mid).unwrap();
    m.zeilen[0].leeren();
    m.zeilen[1].setzen(0, Some(127));
    let [l, r] = hoeren(&p, 12_000);
    assert!((l[50] - 0.4 * std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6 && l[50] == r[50], "Mono Mitte: {}", l[50]);
    p.spuren[0].drumkit.as_mut().unwrap().klang_mut(42).unwrap().pan = 1.0;
    let [l, r] = hoeren(&p, 12_000);
    assert!(l[50].abs() < 1e-6 && (r[50] - 0.4).abs() < 1e-6, "Mono rechts: {} {}", l[50], r[50]);
    // Tonhöhe: Sinus 480 Hz eine Oktave höher = 960 Hz, halb so lang; +7 Halbtöne = 719,2 Hz
    let m = p.muster_mut(&mid).unwrap();
    m.zeilen[1].leeren();
    m.zeilen[2].setzen(0, Some(127));
    let gipfel = |x: &[f32]| (1..x.len() - 1).filter(|&i| x[i] > 0.4 && x[i] > x[i - 1] && x[i] >= x[i + 1]).count();
    let [l, _] = hoeren(&p, 12_000);
    assert_eq!(gipfel(&l), 96, "Original: 480 Hz über 0,2 s");
    p.spuren[0].drumkit.as_mut().unwrap().klang_mut(46).unwrap().halbtoene = 12.0;
    let [l, _] = hoeren(&p, 12_000);
    assert_eq!(gipfel(&l[..4800]), 96, "Oktave höher: 960 Hz über 0,1 s");
    assert!(l[4800..].iter().all(|x| *x == 0.0), "halb so lang");
    p.spuren[0].drumkit.as_mut().unwrap().klang_mut(46).unwrap().halbtoene = 7.0;
    let [l, _] = hoeren(&p, 12_000);
    let dauer = (9600.0 / 2f64.powf(7.0 / 12.0)) as usize;
    let hz = gipfel(&l) as f64 / (dauer as f64 / SR as f64);
    assert!((hz - 480.0 * 2f64.powf(7.0 / 12.0)).abs() < 8.0, "Quinte höher: {hz} Hz");
    assert!(l[dauer + 2..].iter().all(|x| *x == 0.0));
    let spitze = l.iter().fold(0f32, |a, x| a.max(x.abs()));
    assert!((spitze - 0.5).abs() < 0.01, "Pegel bleibt: {spitze}");
}

#[test]
fn choke_und_neuanschlag_ohne_knacken() {
    let d = ordner("steps-choke");
    // lange Gleichspannung als „offene Hat“, kurze als „Hat zu“
    let kick = wav(&d, "kick.wav", &gleich(0.5, 0.5, 0.5), SR);
    let zu = wav(&d, "zu.wav", &gleich(0.25, 0.25, 0.01), SR);
    let offen = wav(&d, "offen.wav", &gleich(0.4, 0.4, 0.5), SR);
    let mut p = Projekt::neu("Choke", 120.0);
    drums(&mut p, kick, zu, offen);
    assert_eq!(p.spuren[0].drumkit.as_ref().unwrap().klang(42).unwrap().choke, 1, "Hi-Hats teilen sich die Choke-Gruppe");
    // Hat offen auf Step 0 (klingt 24000 Samples), Hat zu auf Step 2 (12000) schneidet sie ab
    let m = muster("Choke", &[], &[2], &[0]);
    let mid = m.id.clone();
    p.muster_setzen(m);
    p.muster_clip_anlegen(0, &mid, 0.0, 4.0).unwrap();
    let hoeren = |p: &Projekt| {
        let mut ps = pruefstand(&d);
        starten(&mut ps, p);
        ps.rendern(48_000, 256)[0].clone()
    };
    let l = hoeren(&p);
    assert!(l[..12000].iter().all(|x| *x == 0.4));
    // 4 ms (192 Samples) nach dem Anschlag der geschlossenen Hat ist die offene weg
    assert!(l[12000 + 193..12000 + 480].iter().all(|x| *x == 0.25), "nur noch Hat zu: {}", l[12300]);
    assert!(l[12000 + 481..].iter().all(|x| *x == 0.0), "danach still, die offene Hat ist abgeschnitten");
    // weich: kein Sprung außer dem Einsatz der geschlossenen Hat selbst
    let spruenge: Vec<usize> = (1..l.len()).filter(|&i| (l[i] - l[i - 1]).abs() > 0.4 / 192.0 * 1.01).collect();
    assert_eq!(spruenge, vec![12000, 12480], "nur Einsatz und Ende der Hat zu: {spruenge:?}");
    // ohne Choke-Gruppe klingt die offene Hat aus
    for k in &mut p.spuren[0].drumkit.as_mut().unwrap().klaenge {
        k.choke = 0;
    }
    let l = hoeren(&p);
    assert!(l[12481..24000].iter().all(|x| *x == 0.4));
    // Neuanschlag desselben Klangs: der alte blendet aus, kein Knacken, der Pegel verdoppelt sich nicht
    let m = p.muster_mut(&mid).unwrap();
    m.zeilen[1].leeren();
    m.zeilen[2].setzen(1, Some(127));
    let l = hoeren(&p);
    assert!((l[6000] - 0.8).abs() < 1e-6, "im Augenblick des Neuanschlags klingen beide");
    assert!(l[6000 + 193..6000 + 24000].iter().all(|x| *x == 0.4), "danach nur der neue");
    let max = (6001..l.len()).map(|i| (l[i] - l[i - 1]).abs()).fold(0f32, f32::max);
    assert!(max <= 0.4, "kein Sprung über den Pegel eines Klangs hinaus: {max}");
    let fein = (6001..6193).map(|i| (l[i] - l[i - 1]).abs()).fold(0f32, f32::max);
    assert!(fein <= 0.4 / 192.0 * 1.01, "Ausblenden in Stufen von höchstens {}: {fein}", 0.4 / 192.0);
}

#[test]
fn stop_cycle_springen_nichts_haengt() {
    let d = ordner("steps-stop");
    let kick = wav(&d, "kick.wav", &gleich(0.5, 0.5, 1.5), SR);
    let hat = schlag(&d, "hat.wav", 0.3);
    let mut p = Projekt::neu("Stop", 120.0);
    drums(&mut p, kick, hat.clone(), hat);
    // langer Klang (1,5 s) auf Schlag 3 (Step 12), Cycle über einen Takt
    let m = muster("Lang", &[12], &[0], &[]);
    let mid = m.id.clone();
    p.muster_setzen(m);
    p.muster_clip_anlegen(0, &mid, 0.0, 16.0).unwrap();
    p.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 4.0 };
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    // erster Durchgang: Hat auf 0, der lange Klang ab 72000
    let [l, _] = ps.rendern(96_000, 300);
    assert_eq!(l[0], 0.3);
    assert!(l[72_000..96_000].iter().all(|x| *x == 0.5));
    // Cycle-Sprung: der lange Klang klingt in den Anfang hinein (One-Shot), die Hat kommt wieder auf 0
    let [l, _] = ps.rendern(96_000, 300);
    assert!((l[0] - 0.8).abs() < 1e-6, "Hat + ausklingender Klang");
    assert!(l[1..48_000].iter().all(|x| *x == 0.5), "klingt 1,5 s aus");
    assert!(l[48_001..72_000].iter().all(|x| *x == 0.0));
    assert!(l[72_000..].iter().all(|x| *x == 0.5), "zweiter Durchgang: wieder auf Schlag 3");
    // Stop mitten im Klang: in 12 ms still, danach bleibt es still
    ps.rendern(10_000, 300);
    ps.befehl(Befehl::Stop);
    let [l, _] = ps.rendern(48_000, 256);
    assert!(l[0] > 0.45 && l[400] < 0.2, "blendet aus: {} {}", l[0], l[400]);
    assert!(l[577..].iter().all(|x| *x == 0.0), "nach 12 ms still");
    let max = (1..l.len()).map(|i| (l[i] - l[i - 1]).abs()).fold(0f32, f32::max);
    assert!(max < 0.5 / 576.0 * 1.01, "ohne Knacken: {max}");
    // wieder starten und während des Klangs springen: der alte Klang blendet aus, am Ziel spielt es sofort
    p.loop_bereich.an = false;
    ps.projekt(&p);
    ps.befehl(Befehl::Springen(3.0));
    ps.befehl(Befehl::Abspielen);
    let [l, _] = ps.rendern(12_000, 256);
    assert!(l.iter().all(|x| *x == 0.5), "ab Schlag 3 der lange Klang");
    ps.befehl(Befehl::Springen(4.0));
    let [l, _] = ps.rendern(24_000, 256);
    assert!((l[0] - 0.8).abs() < 1e-6, "Hat am Ziel (Schlag 4) plus der ausblendende Klang");
    assert!(l[577..].iter().all(|x| *x == 0.0), "der Klang von vor dem Sprung ist weg");
    // Muster während der Wiedergabe ändern: wirkt ohne Neustart, nichts hängt
    p.muster_mut(&mid).unwrap().zeilen[0].leeren();
    p.muster_mut(&mid).unwrap().zeilen[1].setzen(8, Some(127));
    ps.projekt(&p);
    let [l, _] = ps.rendern(72_000, 256);
    assert_eq!(anschlaege(&l), vec![(24_000, 0.3)], "ab jetzt nur die Hat auf Step 8 (Schlag 6)");
}

#[test]
fn samples_kommen_spaeter_und_kit_ohne_instrument() {
    let d = ordner("steps-laden");
    let (kick, hat, offen) = (schlag(&d, "kick.wav", 0.8), schlag(&d, "hat.wav", 0.3), schlag(&d, "offen.wav", 0.1));
    let mut p = Projekt::neu("Laden", 120.0);
    drums(&mut p, kick.clone(), hat, offen);
    let m = muster("Beat", &[0, 4, 8, 12], &[], &[]);
    let mid = m.id.clone();
    p.muster_setzen(m);
    p.muster_clip_anlegen(0, &mid, 0.0, 400.0).unwrap();
    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    // sofort abspielen, ohne auf die Samples zu warten: irgendwann klingt die Kick, auf dem Schlag
    let mut gefunden = None;
    for i in 0..400 {
        let [l, _] = ps.rendern(24_000, 256);
        if let Some((k, a)) = anschlaege(&l).first().copied() {
            gefunden = Some((i, k, a));
            break;
        }
        ps.pflegen();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let (_, k, a) = gefunden.expect("Kick kam nie");
    assert_eq!((k, a), (0, 0.8), "nach dem Laden genau auf dem Schlag");
    // ein neuer Klang kommt dazu (Sample ins Kit gezogen): spielt ohne Neustart
    let neu = schlag(&d, "rim.wav", 0.6);
    p.spuren[0].drumkit.as_mut().unwrap().klang_setzen(Klang::neu("Rim", 37, neu));
    let z = p.muster_mut(&mid).unwrap().zeile_hinzufuegen("Rim", 37, 6);
    p.muster_mut(&mid).unwrap().zeile_mut(&z).unwrap().setzen(2, Some(127));
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(20)).unwrap();
    // an einen Taktanfang springen, damit die Lage im Block feststeht
    ps.befehl(Befehl::Springen(40.0));
    let [l, _] = ps.rendern(96_000, 256);
    assert_eq!(anschlaege(&l), vec![(0, 0.8), (12_000, 0.6), (24_000, 0.8), (48_000, 0.8), (72_000, 0.8)]);
    // Kit weg (Spur ohne Instrument): still, ohne Absturz; wieder da: spielt wieder
    let kit = p.spuren[0].drumkit.take();
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(20)).unwrap();
    ps.befehl(Befehl::Springen(40.0));
    let [l, _] = ps.rendern(48_000, 256);
    assert!(l.iter().all(|x| *x == 0.0));
    p.spuren[0].drumkit = kit;
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(20)).unwrap();
    ps.befehl(Befehl::Springen(40.0));
    let [l, _] = ps.rendern(48_000, 256);
    assert_eq!(anschlaege(&l).len(), 3);
}

fn lesen(pfad: &std::path::Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(|s| s.unwrap()).collect()
}

/// Rauschen mit Abklingen, wiederholbar (kleiner Zufallsgenerator).
fn rauschen(saat: u32, n: usize, pegel: f32) -> Vec<f32> {
    let mut z = saat;
    (0..n)
        .map(|i| {
            z = z.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((z >> 8) as f32 / (1u32 << 23) as f32 - 1.0) * pegel * (1.0 - i as f32 / n as f32)
        })
        .collect()
}

/// Ein Beat mit allem, was den Klang bestimmt: Swing, Anschläge, Zeilen-Lautstärke, Klang mit
/// Lautstärke, Pan, Tonhöhe und Choke, Samples in anderer Abtastrate, Muster-Clip mehrfach,
/// wiederholt, mit Versatz und stumm; dazu Spurfader und Pan.
fn beat(d: &std::path::Path) -> Projekt {
    let kick = wav(d, "kick.wav", &[rauschen(1, 9000, 0.5), rauschen(2, 9000, 0.5)], SR);
    let zu = wav(d, "zu.wav", &[rauschen(3, 2000, 0.2)], 44_100);
    let offen = wav(d, "offen.wav", &[rauschen(4, 30_000, 0.2), rauschen(5, 30_000, 0.2)], SR);
    let mut p = Projekt::neu("Beat", 126.0);
    drums(&mut p, kick, zu, offen);
    let s = &mut p.spuren[0];
    s.kanal.lautstaerke_db = -3.0;
    s.kanal.pan = 0.2;
    let kit = s.drumkit.as_mut().unwrap();
    kit.klang_mut(36).unwrap().halbtoene = -3.0;
    kit.klang_mut(36).unwrap().lautstaerke_db = -2.0;
    kit.klang_mut(42).unwrap().pan = -0.4;
    kit.klang_mut(46).unwrap().pan = 0.5;
    kit.klang_mut(46).unwrap().halbtoene = 2.5;
    let mut m = muster("Beat A", &[0, 4, 7, 8, 12], &[2, 3, 6, 10, 11, 14], &[6, 14]);
    m.swing = 0.4;
    m.zeilen[1].lautstaerke_db = -4.0;
    m.zeilen[0].setzen(7, Some(60));
    m.zeilen[1].setzen(3, Some(45));
    let a = m.id.clone();
    p.muster_setzen(m);
    let mut m2 = muster("Fill", &[0, 3, 6, 9, 12, 15, 18, 21], &(0..24).collect::<Vec<u16>>(), &[23]);
    m2.schritt = Schrittweite::SechzehntelTriole;
    m2.laenge = 24;
    let b = m2.id.clone();
    p.muster_setzen(m2);
    p.muster_clip_anlegen(0, &a, 0.0, 8.0).unwrap();
    p.muster_clip_anlegen(0, &b, 8.0, 4.0).unwrap();
    let c = p.muster_clip_anlegen(0, &a, 12.0, 6.5).unwrap();
    let stumm = p.muster_clip_anlegen(0, &b, 12.0, 4.0).unwrap();
    for clip in &mut p.spuren[0].clips {
        if clip.id == c {
            clip.schleife = Some(Schleife { laenge: 4.0, versatz: 1.75 });
        }
        if clip.id == stumm {
            clip.stumm = true;
        }
    }
    p
}

#[test]
fn export_bitgleich_mit_wiedergabe() {
    let d = ordner("steps-export");
    let p = beat(&d);
    let ziel = d.join("beat.wav");
    let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: SR, bits: 32, ausklang_s: 1.0 };
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    let v = lesen(&ziel);
    let n = v.len() / 2;
    assert_eq!(n, (18.5 * 60.0 / 126.0 * SR as f64).round() as usize + SR as usize);
    assert!(v.iter().any(|x| x.abs() > 0.05), "es klingt etwas");
    for block in [256usize, 1000] {
        let mut ps = pruefstand(&d);
        starten(&mut ps, &p);
        let [l, r] = ps.rendern(n, block);
        let ungleich = (0..n).find(|&i| v[2 * i] != l[i] || v[2 * i + 1] != r[i]);
        assert_eq!(ungleich, None, "Wiedergabe (Block {block}) und Export weichen ab bei Sample {ungleich:?}");
    }
    // Gegenprobe: ein Step mehr, und der Export ist ein anderer
    let mut q = p.clone();
    q.muster[0].zeilen[0].setzen(2, Some(100));
    let ziel2 = d.join("beat2.wav");
    Engine::exportieren(&q, &Quelle(d.clone()), &Export { ziel: ziel2.clone(), ..e.clone() }, &mut |_| {}).unwrap();
    assert_ne!(lesen(&ziel2), v);
    // Export nur eines Bereichs mitten im Muster: gleich dem Stück der Wiedergabe ab dort
    let ziel3 = d.join("teil.wav");
    Engine::exportieren(&p, &Quelle(d.clone()), &Export { ziel: ziel3.clone(), bereich: Some((12.0, 16.0)), ausklang_s: 0.0, ..e.clone() }, &mut |_| {}).unwrap();
    let teil = lesen(&ziel3);
    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(20)).unwrap();
    ps.befehl(Befehl::Springen(12.0));
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let [l, r] = ps.rendern(teil.len() / 2, 512);
    assert!((0..l.len()).all(|i| teil[2 * i] == l[i] && teil[2 * i + 1] == r[i]), "Bereich ab Schlag 12");
}

/// Der Audio-Thread reserviert nichts: Muster und Kit ändern sich während der Wiedergabe
/// (Steps, Länge, Swing, Lautstärke, Pan, Tonhöhe, Klang dazu und weg, Kit an und aus), dazu
/// Cycle, Stop, Start und Springen.
#[test]
fn echtzeit_ohne_reservierung() {
    let d = ordner("steps-echtzeit");
    let mut p = beat(&d);
    p.loop_bereich = LoopBereich { an: true, start: 2.0, ende: 9.0 };
    let extra = wav(&d, "extra.wav", &[rauschen(9, 4000, 0.3)], SR);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let mut l = vec![0f32; 128];
    let mut r = vec![0f32; 128];
    let vorher = violation_count();
    let mut laut = 0usize;
    for b in 0..4000usize {
        // außerhalb des Audio-Threads (darf reservieren): Bedienung und Pflege
        if b % 25 == 0 {
            let k = b / 25;
            let m = &mut p.muster[0];
            m.zeilen[k % 3].setzen((k * 5 % 16) as u16, if k % 4 == 0 { None } else { Some(40 + (k % 80) as u8) });
            let kit = p.spuren[0].drumkit.as_mut().unwrap();
            kit.klang_mut(36).unwrap().lautstaerke_db = -((k % 9) as f64);
            kit.klang_mut(42).unwrap().pan = (k % 7) as f64 / 3.0 - 1.0;
        }
        if b % 200 == 100 {
            let m = &mut p.muster[0];
            m.laenge = if m.laenge == 16 { 12 } else { 16 };
            m.swing = (b % 600) as f64 / 600.0;
            p.spuren[0].drumkit.as_mut().unwrap().klang_mut(46).unwrap().halbtoene = (b % 5) as f64 - 2.0;
            p.muster_clips_abgleichen();
        }
        if b % 700 == 350 {
            // Klang dazu oder weg (neue Definition, klingende Stimmen blenden aus)
            let kit = p.spuren[0].drumkit.as_mut().unwrap();
            if kit.klang(50).is_some() {
                kit.klaenge.retain(|k| k.ton != 50);
            } else {
                kit.klang_setzen(Klang::neu("Extra", 50, extra.clone()));
            }
        }
        if b % 1100 == 800 {
            // Kit einen Block lang weg, dann wieder da: zweimal Neuaufbau des Graphen
            let kit = p.spuren[0].drumkit.take();
            ps.projekt(&p);
            ps.pflegen();
            assert_no_alloc(|| ps.block(&mut l, &mut r));
            p.spuren[0].drumkit = kit;
        }
        if b % 900 == 450 {
            ps.befehl(Befehl::Stop);
        }
        if b % 900 == 460 {
            ps.befehl(Befehl::Springen(((b / 900) % 4) as f64 * 3.0));
            ps.befehl(Befehl::Abspielen);
        }
        if b % 333 == 0 {
            ps.befehl(Befehl::Springen(1.0 + (b % 7) as f64));
        }
        ps.projekt(&p);
        ps.pflegen();
        assert_no_alloc(|| ps.block(&mut l, &mut r));
        assert!(l.iter().chain(r.iter()).all(|x| x.is_finite()));
        laut += l.iter().filter(|x| x.abs() > 0.01).count();
    }
    assert_eq!(violation_count() - vorher, 0, "Reservierungen im Audio-Thread");
    assert!(laut > 50_000, "es hat wirklich gespielt: {laut} laute Samples");
    // Gegenprobe: der Zähler bemerkt eine Reservierung
    let v = violation_count();
    assert_no_alloc(|| {
        let x = vec![0u8; 100];
        std::hint::black_box(x);
    });
    assert!(violation_count() > v);
}

/// Auf einer Spur mit Plugin-Instrument sind die Zeilen Noten für das Plugin: echtes Serum 2
/// (VST3, eigener Prozess), offline exportiert. Ein Drum-Kit, das noch an der Spur hängt,
/// schweigt, solange das Plugin-Instrument da ist. Ohne Serum 2 oder Worker übersprungen.
#[test]
fn muster_spielt_plugin_instrument() {
    let Some(pfad) = plugin("~/.vst3/Serum2.vst3") else {
        eprintln!("Serum 2 fehlt, Test übersprungen");
        return;
    };
    if !worker_bereit() {
        eprintln!("osynth-plugin-worker nicht gebaut, Test übersprungen");
        return;
    }
    let d = ordner("steps-serum");
    let dc = wav(&d, "dc.wav", &gleich(0.5, 0.5, 0.2), SR);
    let mut p = Projekt::neu("Bass", 100.0);
    let s = p.spur_hinzufuegen("Bass", SpurArt::Midi);
    s.kanal.plugin_hinzufuegen(PluginFormat::Vst3, &pfad, "", "Serum 2").instrument = true;
    // ein Kit auf demselben Ton: darf neben dem Plugin nicht klingen
    s.drumkit_mut().unwrap().klang_setzen(Klang::neu("Gleichspannung", 60, dc));
    let mut m = Muster::neu("Bass 1");
    let z = m.zeile_hinzufuegen("C3", 60, 3);
    // Steps 4 und 12: Schlag 1 und 3
    m.zeile_mut(&z).unwrap().setzen(4, Some(110));
    m.zeile_mut(&z).unwrap().setzen(12, Some(110));
    let mid = m.id.clone();
    p.muster_setzen(m);
    p.muster_clip_anlegen(0, &mid, 0.0, 8.0).unwrap();
    let ziel = d.join("serum.wav");
    let e = Export { ziel: ziel.clone(), bereich: Some((0.0, 8.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    let v = lesen(&ziel);
    let links: Vec<f32> = v.iter().step_by(2).copied().collect();
    let spb = SR as usize * 60 / 100;
    let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
    let vor = rms(&links[..spb - 100]);
    assert!(vor < 1e-4, "vor dem ersten Step nicht still: {vor}");
    // die Note klingt einen Step lang (1/16 = 7200 Samples) ab Schlag 1, 3, 5 und 7 (zweiter Durchgang)
    for schlag in [1usize, 3, 5, 7] {
        let ton = rms(&links[schlag * spb + 1500..schlag * spb + 7000]);
        assert!(ton > 1e-3, "Serum spielt den Step auf Schlag {schlag} nicht: {ton}");
    }
    // das Kit hätte 0,5 Gleichspannung gespielt
    let mittel = links[spb + 1500..spb + 7000].iter().sum::<f32>() / 5500.0;
    assert!(mittel.abs() < 0.1, "das Drum-Kit klingt neben dem Plugin-Instrument: Mittel {mittel}");
    // Gegenprobe: Zeile stumm, und es bleibt still
    p.muster_mut(&mid).unwrap().zeilen[0].stumm = true;
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    let v = lesen(&ziel);
    assert!(rms(&v) < 1e-4, "stumme Zeile klingt");
}
