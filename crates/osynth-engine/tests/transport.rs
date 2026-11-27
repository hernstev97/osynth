//! Transport, Metronom mit Akzent und Einzähler, Aufnahme (Audio und MIDI).
mod hilfe;
use hilfe::*;
use osynth_engine::{Befehl, Ereignis, MidiEin, PruefOptionen, Pruefstand};
use osynth_modell::*;
use std::time::{Duration, Instant};

fn klick_anfaenge(l: &[f32]) -> Vec<usize> {
    let mut v = Vec::new();
    let mut still = usize::MAX / 2;
    for (i, x) in l.iter().enumerate() {
        if x.abs() > 1e-4 {
            if still > 2000 {
                // der Klick beginnt bei 0 (Sinus mit Anstieg), erstes hörbares Sample ist das nächste
                v.push(i.saturating_sub(1));
            }
            still = 0;
        } else {
            still += 1;
        }
    }
    v
}

fn nulldurchgaenge(x: &[f32]) -> usize {
    x.windows(2).filter(|w| (w[0] <= 0.0) != (w[1] <= 0.0)).count()
}

#[test]
fn metronom_mit_akzent() {
    let mut p = Projekt::neu("Klick", 120.0);
    p.metronom = osynth_modell::Metronom { an: true, pegel_db: -6.0, einzaehler_takte: 0 };
    let mut ps = Pruefstand::mit(SR, Box::new(Quelle("/".into())), PruefOptionen::default());
    starten(&mut ps, &p);
    let [l, r] = ps.rendern(SR as usize * 5 / 2 + 1000, 256);
    assert_eq!(l, r);
    let a = klick_anfaenge(&l);
    assert_eq!(a, vec![0, 24000, 48000, 72000, 96000, 120000]);
    // Akzent (1760 Hz) auf der Eins, sonst 1320 Hz: Nulldurchgänge in 10 ms
    let z = |i: usize| nulldurchgaenge(&l[i..i + 480]);
    assert!((z(0) as i32 - 35).abs() <= 2, "Akzent {}", z(0));
    assert!((z(24000) as i32 - 26).abs() <= 2, "normal {}", z(24000));
    assert!((z(96000) as i32 - 35).abs() <= 2);
    let spitze = l[..2000].iter().fold(0f32, |m, x| m.max(x.abs()));
    assert!(spitze < 0.9 * db(-6.0) + 1e-3 && spitze > 0.3 * db(-6.0), "Spitze {spitze}");
    // 3/4: Akzent alle drei Schläge
    p.taktart = Taktart { zaehler: 3, nenner: 4 };
    ps.befehl(Befehl::Stop);
    ps.befehl(Befehl::Stop);
    starten(&mut ps, &p);
    let [l, _] = ps.rendern(SR as usize * 2, 256);
    let akzente: Vec<usize> = klick_anfaenge(&l).into_iter().filter(|&i| nulldurchgaenge(&l[i..i + 480]) > 30).collect();
    assert_eq!(akzente, vec![0, 72000]);
}

#[test]
fn stop_zweimal_und_springen() {
    let mut p = Projekt::neu("Transport", 120.0);
    p.loop_bereich = LoopBereich { an: false, start: 2.0, ende: 6.0 };
    let mut ps = Pruefstand::neu(SR, Box::new(Quelle("/".into())));
    starten(&mut ps, &p);
    ps.rendern(48000, 512);
    assert!((ps.status().position - 2.0).abs() < 1e-9);
    ps.befehl(Befehl::Stop);
    ps.rendern(512, 512);
    assert!((ps.status().position - 2.0).abs() < 1e-9, "erstes Stop bleibt stehen");
    ps.befehl(Befehl::Stop);
    ps.rendern(512, 512);
    assert_eq!(ps.status().position, 0.0, "zweites Stop: Anfang");
    // mit Loop: zweites Stop springt an den Loop-Anfang
    p.loop_bereich.an = true;
    ps.projekt(&p);
    ps.befehl(Befehl::Springen(5.0));
    ps.befehl(Befehl::Stop);
    ps.rendern(512, 512);
    assert!((ps.status().position - 2.0).abs() < 1e-9);
    // Loop läuft: nach 5 Schlägen ab 2 sind wir bei 3 (2 + 5 − 4)
    ps.befehl(Befehl::Abspielen);
    ps.rendern(120000, 500);
    assert!((ps.status().position - 3.0).abs() < 1e-9, "{}", ps.status().position);
}

#[test]
fn einzaehler_vor_der_aufnahme() {
    let d = ordner("einzaehler");
    let mut p = Projekt::neu("Einzähler", 120.0);
    p.metronom = osynth_modell::Metronom { an: false, pegel_db: 0.0, einzaehler_takte: 1 };
    let s = p.spur_hinzufuegen("Gesang", SpurArt::Audio);
    s.aufnahme = true;
    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d.clone())), PruefOptionen { aufnahme_ordner: Some(d.clone()), ..Default::default() });
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    ps.befehl(Befehl::Springen(4.0));
    ps.befehl(Befehl::Aufnahme);
    // stiller Eingang: mit Auto-Mithören hört die Spur mit R ihn während Einzähler und Aufnahme
    let ein = vec![0.0f32; 256];
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    let mut aus = Vec::new();
    ps.pflegen();
    ps.block_mit(&[&ein, &ein], &[], &mut l, &mut r);
    assert!((ps.status().position - (4.0 - 4.0 + 256.0 / 24000.0)).abs() < 1e-9, "Einzähler ab Schlag 0");
    aus.extend_from_slice(&l);
    for _ in 0..(SR as usize * 3 / 256) {
        ps.block_mit(&[&ein, &ein], &[], &mut l, &mut r);
        aus.extend_from_slice(&l);
    }
    // vier Klicks im Einzähler, danach (Metronom aus) keiner mehr
    assert_eq!(klick_anfaenge(&aus), vec![0, 24000, 48000, 72000]);
    ps.befehl(Befehl::Stop);
    let t0 = Instant::now();
    let mut datei = None;
    while datei.is_none() && t0.elapsed() < Duration::from_secs(5) {
        ps.block_mit(&[&ein, &ein], &[], &mut l, &mut r);
        for e in ps.ereignisse() {
            if let Ereignis::AudioAufgenommen { datei: f, position, .. } = e {
                assert!((position - 4.0).abs() < 1e-9, "Aufnahme ab Schlag 4, nicht ab dem Einzähler");
                datei = Some(f);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let datei = datei.expect("Aufnahme");
    let w = hound::WavReader::open(&datei).unwrap();
    // 3 s + 256 gerechnet, davon 2 s (96000) Einzähler
    let n = w.duration() as usize;
    assert_eq!(n, 256 * (SR as usize * 3 / 256 + 1) - 96000);
}

#[test]
fn aufnahme_audio_und_midi() {
    let d = ordner("aufnahme");
    let mut p = Projekt::neu("Aufnahme", 120.0);
    p.metronom.einzaehler_takte = 0;
    let a = p.spur_hinzufuegen("Gitarre", SpurArt::Audio);
    a.aufnahme = true;
    a.eingang = Eingang::Audio { erster: 1, stereo: false };
    let a_id = a.id.clone();
    let m = p.spur_hinzufuegen("Keys", SpurArt::Midi);
    m.aufnahme = true;
    let m_id = m.id.clone();
    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d.clone())), PruefOptionen { aufnahme_ordner: Some(d.clone()), ..Default::default() });
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    ps.befehl(Befehl::Springen(8.0));
    ps.befehl(Befehl::Aufnahme);
    ps.pflegen();
    let mut l = vec![0f32; 128];
    let mut r = vec![0f32; 128];
    let mut eingang2 = Vec::new();
    for b in 0..400usize {
        let e1: Vec<f32> = vec![0.9; 128];
        let e2: Vec<f32> = (0..128).map(|i| ((b * 128 + i) as f32 * 0.001).sin() * 0.5).collect();
        eingang2.extend_from_slice(&e2);
        let midi: Vec<MidiEin> = match b {
            10 => vec![MidiEin { offset: 0, daten: [0x90, 60, 100] }],
            // Note-Off 12000 Samples (½ Schlag) später
            103 => vec![MidiEin { offset: 96, daten: [0x80, 60, 0] }],
            _ => vec![],
        };
        ps.block_mit(&[&e1, &e2], &midi, &mut l, &mut r);
    }
    ps.befehl(Befehl::Stop);
    let t0 = Instant::now();
    let (mut audio, mut midi) = (None, None);
    while (audio.is_none() || midi.is_none()) && t0.elapsed() < Duration::from_secs(5) {
        ps.block(&mut l, &mut r);
        for e in ps.ereignisse() {
            match e {
                Ereignis::AudioAufgenommen { spur_id, datei, position } => {
                    assert_eq!(spur_id, a_id);
                    assert!((position - 8.0).abs() < 1e-9);
                    audio = Some(datei);
                }
                Ereignis::MidiAufgenommen { spur_id, noten, position } => {
                    assert_eq!(spur_id, m_id);
                    midi = Some((noten, position));
                }
                Ereignis::Fehler(f) => panic!("{f}"),
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut w = hound::WavReader::open(audio.expect("Audio")).unwrap();
    assert_eq!(w.spec().channels, 1);
    assert_eq!(w.spec().sample_format, hound::SampleFormat::Float);
    let x: Vec<f32> = w.samples::<f32>().map(|s| s.unwrap()).collect();
    assert_eq!(x, eingang2, "Eingang 2 (mono) bit-genau");
    let (noten, position) = midi.expect("MIDI");
    assert_eq!(noten.len(), 1);
    let start_soll = 10.0 * 128.0 / 24000.0;
    assert!((position + noten[0].start - 8.0 - start_soll).abs() < 1e-9);
    assert!((noten[0].laenge - 0.5).abs() < 1e-9, "{}", noten[0].laenge);
    assert_eq!((noten[0].tonhoehe, noten[0].anschlag), (60, 100));
}

#[test]
fn mithoeren_durch_die_spur() {
    let d = ordner("mithoeren");
    let mut p = Projekt::neu("Mithören", 120.0);
    let s = p.spur_hinzufuegen("Gitarre", SpurArt::Audio);
    s.eingang = Eingang::Audio { erster: 1, stereo: false };
    s.kanal.lautstaerke_db = -6.0;
    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d.clone())), PruefOptionen { metronom: false, ..Default::default() });
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    let e1 = vec![0.9f32; 256];
    let e2: Vec<f32> = (0..256).map(|i| (i as f32 * 0.05).sin() * 0.4).collect();
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    // aus: nichts zu hören
    ps.block_mit(&[&e1, &e2], &[], &mut l, &mut r);
    assert!(l.iter().all(|&x| x == 0.0));
    // „I“ an, ohne Transport und ohne Aufnahme: Eingang 2 im selben Block, Fader wirkt, Mono −3 dB
    p.spuren[0].mithoeren = true;
    ps.projekt(&p);
    ps.block_mit(&[&e1, &e2], &[], &mut l, &mut r);
    ps.block_mit(&[&e1, &e2], &[], &mut l, &mut r);
    let g = db(-6.0) * db(-3.0103);
    for i in [0usize, 17, 255] {
        assert!((l[i] - e2[i] * g).abs() < 1e-4 && (r[i] - e2[i] * g).abs() < 1e-4, "{i}: {} statt {}", l[i], e2[i] * g);
    }
}

/// Loopback: Ausgang über eine künstliche Gerätelatenz zurück in den Eingang, aufnehmen.
/// Mit Ausgleich (Ein- + Ausgangslatenz, ggf. Korrektur) liegt der aufgenommene Klick
/// sample-genau dort, wo er im Arrangement steht.
fn loopback(meldung: (u32, u32), wirklich: usize, korrektur: i64) -> (i64, Vec<(f64, f64)>) {
    let d = ordner("loopback");
    let mut v = vec![0f32; SR as usize];
    v[1000] = 0.5;
    let s = wav(&d, "klick.wav", &[v.clone(), v], SR);
    let mut p = Projekt::neu("Loopback", 120.0);
    p.metronom.einzaehler_takte = 0;
    let k = p.spur_hinzufuegen("Klick", SpurArt::Audio);
    let mut c = AudioClip::neu(s);
    c.ohne_kantenblende = true;
    k.clip_hinzufuegen("Klick", 1.0, 1.0, ClipInhalt::Audio(c));
    let r = p.spur_hinzufuegen("Aufnahme", SpurArt::Audio);
    r.aufnahme = true;
    r.eingang = Eingang::Audio { erster: 0, stereo: false };
    r.kanal.lautstaerke_db = -200.0; // Mithören stumm, sonst Rückkopplung
    let m = p.spur_hinzufuegen("Keys", SpurArt::Midi);
    m.aufnahme = true;
    let mut ps = Pruefstand::mit(
        SR,
        Box::new(Quelle(d.clone())),
        PruefOptionen { aufnahme_ordner: Some(d.clone()), metronom: false, geraet_latenz: meldung, aufnahme_korrektur: korrektur, ..Default::default() },
    );
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    ps.befehl(Befehl::Springen(0.0));
    ps.befehl(Befehl::Aufnahme);
    ps.pflegen();
    let mut weg: std::collections::VecDeque<f32> = std::iter::repeat_n(0.0, wirklich).collect();
    let mut l = vec![0f32; 128];
    let mut rr = vec![0f32; 128];
    let still = vec![0f32; 128];
    let mut ende = None;
    let t0 = std::time::Instant::now();
    let (mut datei, mut noten) = (None, Vec::new());
    for b in 0.. {
        let ein: Vec<f32> = (0..128).map(|_| weg.pop_front().unwrap()).collect();
        // Taste bei Sample 30000 (Block 234, Offset 48), losgelassen 6000 Samples später
        let midi: Vec<MidiEin> = match b {
            234 => vec![MidiEin { offset: 48, daten: [0x90, 64, 100] }],
            281 => vec![MidiEin { offset: 32, daten: [0x80, 64, 0] }],
            _ => vec![],
        };
        ps.block_mit(&[&ein, &still], &midi, &mut l, &mut rr);
        weg.extend(l.iter().copied());
        if b == 400 {
            ps.befehl(Befehl::Stop);
            ende = Some(b);
        }
        for e in ps.ereignisse() {
            match e {
                Ereignis::AudioAufgenommen { datei: f, position, .. } => datei = Some((f, position)),
                Ereignis::MidiAufgenommen { noten: n, position, .. } => noten = n.iter().map(|x| (x.start + position, x.laenge)).collect(),
                _ => {}
            }
        }
        if ende.is_some() && datei.is_some() && !noten.is_empty() || t0.elapsed() > Duration::from_secs(5) {
            break;
        }
    }
    let (datei, position) = datei.expect("Aufnahme");
    let x: Vec<f32> = hound::WavReader::open(datei).unwrap().samples::<f32>().map(|s| s.unwrap()).collect();
    let i = x.iter().position(|v| v.abs() > 0.1).expect("Klick in der Aufnahme") as i64;
    ((position * 24000.0).round() as i64 + i, noten)
}

#[test]
fn aufnahme_latenzausgleich_loopback() {
    // ohne Angabe der Gerätelatenz liegt der Klick um die Rundlaufzeit zu spät
    assert_eq!(loopback((0, 0), 500, 0).0, 25500);
    // mit gemeldeter Latenz (300 Eingang + 200 Ausgang) genau auf 25000; Beginn vor Schlag 0
    // wird abgeschnitten, die Aufnahme beginnt bei 0
    let (klick, noten) = loopback((300, 200), 500, 0);
    assert_eq!(klick, 25000);
    // MIDI: um die Ausgangslatenz früher (man spielt zu dem, was man hört)
    assert_eq!(noten.len(), 1);
    assert!((noten[0].0 - 29800.0 / 24000.0).abs() < 1e-9, "{:?}", noten);
    assert!((noten[0].1 - 0.25).abs() < 1e-9);
    // Gerät meldet zu wenig (wirklich 564): manuelle Korrektur 64
    assert_eq!(loopback((300, 200), 564, 64).0, 25000);
}

#[test]
fn auto_input_monitoring() {
    let d = ordner("auto-mithoeren");
    let mut p = Projekt::neu("Auto", 120.0);
    p.metronom.einzaehler_takte = 0;
    let s = p.spur_hinzufuegen("Gitarre", SpurArt::Audio);
    s.aufnahme = true;
    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d.clone())), PruefOptionen { metronom: false, aufnahme_ordner: Some(d.clone()), ..Default::default() });
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    let ein = vec![0.2f32; 256];
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    let mut hoeren = |ps: &mut Pruefstand| {
        ps.block_mit(&[&ein, &ein], &[], &mut l, &mut r);
        ps.block_mit(&[&ein, &ein], &[], &mut l, &mut r);
        l[255]
    };
    // R ohne I, Auto an: gestoppt still, während der Aufnahme hörbar, beim bloßen Abspielen still
    assert_eq!(hoeren(&mut ps), 0.0);
    ps.befehl(Befehl::Aufnahme);
    assert!((hoeren(&mut ps) - 0.2).abs() < 1e-6);
    ps.befehl(Befehl::Stop);
    ps.befehl(Befehl::Abspielen);
    assert_eq!(hoeren(&mut ps), 0.0);
    // Auto aus: R hört immer mit
    ps.befehl(Befehl::AutoMithoeren(false));
    assert!((hoeren(&mut ps) - 0.2).abs() < 1e-6);
    ps.befehl(Befehl::Stop);
    assert!((hoeren(&mut ps) - 0.2).abs() < 1e-6);
    // ohne R: nichts
    p.spuren[0].aufnahme = false;
    ps.projekt(&p);
    assert_eq!(hoeren(&mut ps), 0.0);
}
