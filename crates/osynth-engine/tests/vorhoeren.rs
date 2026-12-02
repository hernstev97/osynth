//! Samples vorhören (OSY-20 / 0289), offline: Pegel, Kopfhörer-Deckel, Ausgangsschutz bei zu
//! lauten Dateien, Projekttempo, Loop, Raster-Sync bei laufendem Transport, Stopp und Ersetzen,
//! keine Reservierung im Audio-Thread.
//! Nichts ist hörbar: alles läuft im Prüfstand ohne Audio-Gerät.
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Befehl, PruefOptionen, Pruefstand, Schutz, VorhoerModus};
use osynth_modell::{LoopBereich, Projekt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn stand(d: &Path, kopfhoerer: bool) -> Pruefstand {
    let o = PruefOptionen { metronom: false, kopfhoerer, deckel_db: -12.0, ..Default::default() };
    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d.to_path_buf())), o);
    ps.projekt(&Projekt::neu("Vorhören", 120.0));
    ps.warten(Duration::from_secs(5)).unwrap();
    ps
}

fn vorhoer_befehl(pfad: PathBuf, quell_tempo: Option<f64>) -> Befehl {
    Befehl::SampleVorhoeren { pfad, quell_tempo, loop_an: false, im_takt: false, modus: VorhoerModus::Auto, start_anteil: 0.0 }
}

/// Blöcke rechnen, bis das Vorhören klingt (Hintergrund-Thread), dann `sek` Sekunden aufnehmen.
fn hoeren(ps: &mut Pruefstand, sek: f64) -> [Vec<f32>; 2] {
    let ende = Instant::now() + Duration::from_secs(20);
    loop {
        ps.pflegen();
        let [l, r] = ps.rendern(128, 128);
        if l.iter().any(|x| *x != 0.0) || Instant::now() > ende {
            let [mut l2, mut r2] = ps.rendern((SR as f64 * sek) as usize, 128);
            l2.splice(0..0, l);
            r2.splice(0..0, r);
            return [l2, r2];
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn spitze(x: &[f32]) -> f32 {
    x.iter().fold(0f32, |m, v| m.max(v.abs()))
}

fn datei(d: &Path, name: &str, wert: f32, sek: f64) -> PathBuf {
    wav(d, name, &gleich(wert, wert, sek), SR);
    d.join(name)
}

#[test]
fn pegel_und_stopp() {
    let d = ordner("vorhoeren-pegel");
    let f = datei(&d, "dc.wav", 0.5, 2.0);
    let mut ps = stand(&d, false);
    // gestoppter Transport: Vorhören klingt trotzdem, Standard −12 dB
    ps.befehl(vorhoer_befehl(f.clone(), None));
    assert_eq!(ps.status().vorhoeren, Some(f.clone()), "lädt");
    let [l, r] = hoeren(&mut ps, 0.2);
    let soll = 0.5 * db(-12.0);
    assert!((spitze(&l) - soll).abs() < 1e-3, "{} statt {soll}", spitze(&l));
    assert!((spitze(&r) - soll).abs() < 1e-3);
    assert_eq!(ps.status().vorhoeren, Some(f.clone()), "klingt");
    assert!(ps.status().vorhoer_pos.is_some(), "Fortschritt gemeldet");
    assert!(!ps.status().spielt, "Transport bleibt stehen");
    // Lautstärke ändern
    ps.befehl(Befehl::VorhoerPegel(-6.0));
    ps.pflegen();
    let [l, _] = ps.rendern(4800, 128);
    assert!((l[4799] - 0.5 * db(-6.0)).abs() < 1e-3, "{}", l[4799]);
    // Stopp: nach einem Block still, Anzeige leer
    ps.befehl(Befehl::VorhoerenStopp);
    ps.pflegen();
    let _ = ps.rendern(128, 128);
    let [l, _] = ps.rendern(4800, 128);
    assert!(l.iter().all(|x| *x == 0.0));
    assert_eq!(ps.status().vorhoeren, None);
    assert_eq!(ps.status().vorhoer_pos, None);
    // zu Ende gespielt: Anzeige leer
    let kurz = datei(&d, "kurz.wav", 0.3, 0.05);
    ps.befehl(vorhoer_befehl(kurz, None));
    let _ = hoeren(&mut ps, 0.2);
    ps.pflegen();
    assert_eq!(ps.status().vorhoeren, None);
    // kaputte Datei: Meldung, nichts klingt
    let kaputt = d.join("kaputt.wav");
    std::fs::write(&kaputt, "kein Audio").unwrap();
    ps.befehl(vorhoer_befehl(kaputt, None));
    let ende = Instant::now() + Duration::from_secs(5);
    while ps.status().vorhoeren.is_some() && Instant::now() < ende {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(ps.status().vorhoeren, None);
    assert!(ps.ereignisse().iter().any(|e| matches!(e, osynth_engine::Ereignis::Fehler(t) if t.contains("Vorhören"))));
}

#[test]
fn ersetzen() {
    let d = ordner("vorhoeren-ersetzen");
    let a = datei(&d, "a.wav", 0.2, 3.0);
    let b = datei(&d, "b.wav", -0.4, 3.0);
    let mut ps = stand(&d, false);
    ps.befehl(vorhoer_befehl(a, None));
    let _ = hoeren(&mut ps, 0.1);
    ps.befehl(vorhoer_befehl(b.clone(), None));
    let ende = Instant::now() + Duration::from_secs(10);
    let mut l = Vec::new();
    while Instant::now() < ende {
        ps.pflegen();
        let [x, _] = ps.rendern(128, 128);
        if x[127] < 0.0 {
            l = x;
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!((l[127] - (-0.4 * db(-12.0))).abs() < 1e-3, "nur noch b: {}", l[127]);
    let [x, _] = ps.rendern(128, 128);
    assert!(x.iter().all(|v| (v - (-0.4 * db(-12.0))).abs() < 1e-3), "a ist weg");
    assert_eq!(ps.status().vorhoeren, Some(b));
}

/// Kopfhörer-Deckel gilt auch fürs Vorhören.
#[test]
fn kopfhoerer_deckel() {
    let d = ordner("vorhoeren-deckel");
    let f = datei(&d, "dc.wav", 0.5, 2.0);
    let mut ps = stand(&d, true);
    ps.befehl(vorhoer_befehl(f, None));
    let [l, _] = hoeren(&mut ps, 0.3);
    let soll = 0.5 * db(-12.0) * db(-12.0);
    assert!((l[l.len() - 1] - soll).abs() < 1e-3, "{} statt {soll}", l[l.len() - 1]);
}

/// Zu laute Datei (+20 dBFS, Float-WAV) bei 0 dB Vorhör-Lautstärke: Schutz greift, stumm.
/// NaN und Inf in einer Datei werden beim Dekodieren zu 0 und kommen nie an.
#[test]
fn schutz_greift() {
    let d = ordner("vorhoeren-schutz");
    let laut = datei(&d, "laut.wav", 10.0, 1.0);
    let mut ps = stand(&d, true);
    ps.befehl(Befehl::VorhoerPegel(0.0));
    ps.befehl(vorhoer_befehl(laut, None));
    let ende = Instant::now() + Duration::from_secs(10);
    while !matches!(ps.status().schutz, Schutz::Ausgeloest { .. }) && Instant::now() < ende {
        let _ = ps.rendern(128, 128);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(matches!(ps.status().schutz, Schutz::Ausgeloest { .. }), "Schutz hat nicht gegriffen");
    let [l, r] = ps.rendern(4800, 128);
    assert!(l.iter().chain(r.iter()).all(|x| *x == 0.0), "nach dem Auslösen stumm");

    let mut kaputt = vec![0.25f32; SR as usize / 2];
    kaputt[100] = f32::NAN;
    kaputt[200] = f32::INFINITY;
    wav(&d, "nan.wav", &[kaputt.clone(), kaputt], SR);
    let mut ps = stand(&d, true);
    ps.befehl(vorhoer_befehl(d.join("nan.wav"), None));
    let [l, r] = hoeren(&mut ps, 0.6);
    assert!(l.iter().chain(r.iter()).all(|x| x.is_finite()));
    assert!(spitze(&l) > 0.0);
    assert_eq!(ps.status().schutz, Schutz::Bereit);
}

/// Im Projekttempo: Loop mit 120 BPM bei Projekttempo 60 klingt doppelt so lang.
#[test]
fn im_projekttempo() {
    let d = ordner("vorhoeren-tempo");
    // 2 s Sinus (Rubber Band/Signalsmith brauchen Inhalt, Gleichspannung wäre ein Sonderfall)
    let n = SR as usize * 2;
    let sinus: Vec<f32> = (0..n).map(|i| (i as f32 / SR as f32 * 440.0 * std::f32::consts::TAU).sin() * 0.5).collect();
    wav(&d, "loop.wav", &[sinus.clone(), sinus], SR);
    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d.clone())), PruefOptionen { metronom: false, ..Default::default() });
    ps.projekt(&Projekt::neu("Langsam", 60.0));
    ps.warten(Duration::from_secs(5)).unwrap();
    let laenge = |ps: &mut Pruefstand, quell_tempo| {
        ps.befehl(vorhoer_befehl(d.join("loop.wav"), quell_tempo));
        let [l, _] = hoeren(ps, 6.0);
        l.iter().rposition(|x| x.abs() > 0.01).unwrap_or(0) as f64 / SR as f64
    };
    let normal = laenge(&mut ps, None);
    assert!((normal - 2.0).abs() < 0.05, "Originaltempo {normal} s");
    let gedehnt = laenge(&mut ps, Some(120.0));
    assert!((gedehnt - 4.0).abs() < 0.1, "im Projekttempo {gedehnt} s statt 4");
}

/// Loop bei laufendem Transport: wartet auf die nächste Zählzeit, läuft im Raster weiter
/// (auch über Cycle-Umbruch) und lässt sich im Flug abschalten (`VorhoerLoop(false)`).
#[test]
fn loop_im_takt_und_cycle_sync() {
    let d = ordner("vorhoeren-takt");
    // 1 Takt bei 120 BPM (2,0 s = 96000 Samples): deutliche Impulse auf Beat 1..4
    let n = SR as usize * 2;
    let mut sig = vec![0.0f32; n];
    for (beat, amp) in [(0usize, 0.8f32), (1, 0.6), (2, 0.4), (3, 0.2)] {
        for j in 0..400 {
            sig[beat * 24_000 + j] = amp;
        }
    }
    let pfad = d.join("drum_loop_120bpm.wav");
    wav(&d, "drum_loop_120bpm.wav", &[sig.clone(), sig], SR);

    let mut proj = Projekt::neu("Takt", 120.0);
    proj.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 4.0 };
    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d.clone())), PruefOptionen { metronom: false, kopfhoerer: false, ..Default::default() });
    ps.projekt(&proj);
    ps.warten(Duration::from_secs(5)).unwrap();

    // Transport startet bei Schlag 0,5 (mitten zwischen Beat 1 und Beat 2)
    ps.befehl(Befehl::Springen(0.5));
    ps.befehl(Befehl::Abspielen);
    let _ = ps.rendern(128, 128);
    assert!(ps.status().spielt);

    // Loop im Takt starten (Modus Rhythmisch, da Drum-Loop)
    ps.befehl(Befehl::SampleVorhoeren {
        pfad: pfad.clone(),
        quell_tempo: Some(120.0),
        loop_an: true,
        im_takt: true,
        modus: VorhoerModus::Rhythmisch,
        start_anteil: 0.0,
    });

    // Warten bis der Puffer im Kern angekommen ist (dabei noch vor Schlag 1)
    let ende = Instant::now() + Duration::from_secs(5);
    while !ps.status().vorhoer_wartet && ps.status().vorhoer_pos.is_none() && Instant::now() < ende {
        ps.pflegen();
        let _ = ps.rendern(64, 64);
        std::thread::sleep(Duration::from_millis(1));
    }
    // Jetzt über zwei komplette Takte (4 s) rendern: muss sauber durchloopen und am Ende noch laufen!
    let [l, _] = ps.rendern(SR as usize * 4, 128);
    assert!(spitze(&l) > 0.1, "Loop hat im Takt nicht geklungen");
    assert_eq!(ps.status().vorhoeren, Some(pfad), "Loop muss nach 4 s weiterlaufen");
    assert!(ps.status().vorhoer_pos.is_some());

    // Loop im Flug ausschalten → läuft zu Ende und meldet fertig
    ps.befehl(Befehl::VorhoerLoop(false));
    let _ = ps.rendern(SR as usize * 3, 128);
    ps.pflegen();
    assert_eq!(ps.status().vorhoeren, None, "Nach VorhoerLoop(false) nicht beendet");
}

/// Im Audio-Thread: Abspielen, Ersetzen, Loop, Raster-Sync, Stopp und Pegel ohne eine einzige Reservierung.
#[test]
fn reserviert_nichts() {
    let d = ordner("vorhoeren-echtzeit");
    let a = datei(&d, "a.wav", 0.2, 0.5);
    let b = datei(&d, "b.wav", 0.1, 2.0);
    let mut ps = stand(&d, true);
    ps.befehl(Befehl::Abspielen);
    let (mut l, mut r) = (vec![0f32; 128], vec![0f32; 128]);
    let vorher = violation_count();
    let mut klang = 0;
    for i in 0..3000usize {
        // Steuerungs-Seite (darf reservieren)
        match i % 500 {
            0 => ps.befehl(vorhoer_befehl(a.clone(), None)),
            120 => ps.befehl(Befehl::SampleVorhoeren {
                pfad: b.clone(),
                quell_tempo: Some(120.0),
                loop_an: true,
                im_takt: true,
                modus: VorhoerModus::Rhythmisch,
                start_anteil: 0.0,
            }),
            320 => ps.befehl(Befehl::VorhoerLoop(false)),
            380 => ps.befehl(Befehl::VorhoerPegel(-((i % 7) as f64))),
            440 => ps.befehl(Befehl::VorhoerenStopp),
            _ => {}
        }
        ps.pflegen();
        assert_no_alloc(|| ps.block(&mut l, &mut r));
        if l[0] != 0.0 {
            klang += 1;
        }
        if i % 50 == 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    assert!(klang > 100, "Vorhören hat kaum geklungen ({klang} Blöcke)");
    assert_eq!(violation_count() - vorher, 0, "Reservierung im Audio-Thread");
}
