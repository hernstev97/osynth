//! Prüfdurchgang 1.12.2026 (Auftrag 0280): Grenzfälle im Audio-Kern mit den neuen Funktionen.
//! Leeres Projekt, 96 kHz, Tempo an den Grenzen (5 und 999 BPM), ein sehr langes Projekt (Stelle
//! nach über neun Stunden), viele Spuren mit Geräten. Jedes Mal: kein Absturz, kein Speicher im
//! Audio-Thread, Anschläge auf dem berechneten Sample, Wiedergabe gleich Export.
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Befehl, Engine, Export, PruefOptionen, Pruefstand, Schutz};
use osynth_modell::tempo::{TEMPO_MAX, TEMPO_MIN};
use osynth_modell::*;
use std::path::Path;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn pegel(db: f64) -> f64 {
    Skala::Pegel.normiert(db)
}

/// Ein Sample mit Wert `a`, danach Stille (bei `rate`).
fn schlag(d: &Path, name: &str, a: f32, rate: u32) -> SampleVerweis {
    let mut x = vec![0f32; 16];
    x[0] = a;
    wav(d, name, &[x.clone(), x], rate)
}

/// Drum-Spur mit der Kick auf jeder Zählzeit als Muster-Clip ab `position`, `schlaege` lang,
/// dazu Lautstärke-Automation (0 dB, ab der Mitte −12 dB) und ein Kanal-EQ ohne wirkendes Band.
fn beat(d: &Path, tempo: f64, position: f64, schlaege: f64, rate: u32) -> Projekt {
    let mut p = Projekt::neu("Grenzfall", tempo);
    let s = p.spur_hinzufuegen("Drums", SpurArt::Midi);
    s.drumkit_mut().unwrap().klang_setzen(Klang::neu("Kick", 36, schlag(d, &format!("kick-{rate}.wav"), 0.8, rate)));
    s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    s.kanal.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte =
        vec![Punkt::neu(position, pegel(0.0)), Punkt::neu(position + schlaege / 2.0 - 0.25, pegel(0.0)), Punkt::neu(position + schlaege / 2.0 - 0.125, pegel(-12.0))];
    let mut m = Muster::neu("Beat");
    let z = m.zeile_hinzufuegen("Kick", 36, 0);
    for nr in [0u16, 4, 8, 12] {
        m.zeile_mut(&z).unwrap().setzen(nr, Some(127));
    }
    let id = m.id.clone();
    p.muster_setzen(m);
    p.muster_clip_anlegen(0, &id, position, schlaege).unwrap();
    p
}

fn anschlaege(x: &[f32]) -> Vec<(usize, f32)> {
    (0..x.len()).filter(|&i| x[i] != 0.0 && (i == 0 || x[i - 1] == 0.0)).map(|i| (i, x[i])).collect()
}

fn lesen(pfad: &Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(|s| s.unwrap()).collect()
}

#[test]
fn leeres_projekt() {
    let d = ordner("grenz-leer");
    let p = Projekt::neu("Leer", 120.0);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let [l, r] = ps.rendern(4800, 256);
    assert!(l.iter().chain(&r).all(|x| *x == 0.0));
    assert!(ps.status().spielt);
    // Export ohne Inhalt: klare Meldung, keine Datei
    let ziel = d.join("leer.wav");
    let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: SR, bits: 24, ausklang_s: 0.0 };
    let fehler = Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap_err();
    assert!(fehler.contains("Nichts zu exportieren"), "{fehler}");
    assert!(!ziel.exists());
    // ein Bereich im leeren Projekt gibt Stille in der richtigen Länge
    let e = Export { ziel: ziel.clone(), bereich: Some((0.0, 4.0)), abtastrate: SR, bits: 24, ausklang_s: 0.0 };
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    assert_eq!(hound::WavReader::open(&ziel).unwrap().duration(), 2 * SR);
    // leere Spuren, leere Muster, leere Kurven, Geräte ohne Signal
    let mut q = Projekt::neu("Fast leer", 120.0);
    q.spur_hinzufuegen("Audio", SpurArt::Audio).kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
    let s = q.spur_hinzufuegen("Drums", SpurArt::Midi);
    s.drumkit_mut();
    s.kanal.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke);
    s.kanal.automation.kurve_oder_neu(&AutomationsZiel::Parameter { plugin: "fehlt".into(), param: 3 }).punkte = vec![Punkt::neu(0.0, 0.5)];
    let id = q.muster_anlegen("Leer");
    q.muster_clip_anlegen(1, &id, 0.0, 4.0).unwrap();
    q.muster_clip_anlegen(1, "fehlt", 4.0, 4.0);
    q.tempo_punkte = vec![TempoPunkt { schlag: 2.0, bpm: 60.0, rampe: true }];
    let mut ps = pruefstand(&d);
    starten(&mut ps, &q);
    let [l, _] = ps.rendern(96_000, 512);
    assert!(l.iter().all(|x| *x == 0.0));
}

#[test]
fn bei_96_khz() {
    let d = ordner("grenz-96k");
    let rate = 96_000u32;
    let mut p = beat(&d, 120.0, 0.0, 16.0, rate);
    p.tempo_punkte = vec![TempoPunkt { schlag: 4.0, bpm: 90.0, rampe: false }, TempoPunkt { schlag: 8.0, bpm: 150.0, rampe: true }];
    // Bass mit Kompressor (Sidechain von den Drums) und EQ
    let n = 4 * rate as usize;
    let sinus: Vec<f32> = (0..n).map(|i| ((std::f64::consts::TAU * 110.0 * i as f64 / rate as f64).sin() * 0.3) as f32).collect();
    let drums = p.spuren[0].id.clone();
    let b = p.spur_hinzufuegen("Bass", SpurArt::Audio);
    b.clip_hinzufuegen("Bass", 0.0, 16.0, ClipInhalt::Audio(AudioClip::neu(wav(&d, "bass96.wav", &[sinus.clone(), sinus], rate))));
    let k = b.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
    k.sidechain = vec![SidechainQuelle { kanal: drums, abgriff: Abgriff::VorFader }];
    let e = k.eigen.as_mut().unwrap();
    assert!(e.setzen(komp_param::SCHWELLE, -30.0) && e.setzen(komp_param::RATIO, 8.0));
    let q = b.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    let e = q.eigen.as_mut().unwrap();
    assert!(e.setzen(eq_param::band(0, eq_param::BENUTZT), 1.0) && e.setzen(eq_param::band(0, eq_param::FREQUENZ), 16_000.0) && e.setzen(eq_param::band(0, eq_param::GAIN), 6.0));
    let zk = p.zeitkarte();
    let n = (zk.sekunde(12.0) * rate as f64).round() as usize;
    let mut ps = Pruefstand::mit(rate, Box::new(Quelle(d.clone())), PruefOptionen { metronom: false, ..Default::default() });
    starten(&mut ps, &p);
    assert_eq!(ps.status().abtastrate, rate);
    let vorher = violation_count();
    let mut l = vec![0f32; n];
    let mut r = vec![0f32; n];
    let mut i = 0;
    while i < n {
        let m = (n - i).min(1024);
        assert_no_alloc(|| ps.block(&mut l[i..i + m], &mut r[i..i + m]));
        i += m;
    }
    assert_eq!(violation_count() - vorher, 0, "Reservierungen bei 96 kHz");
    assert!(l.iter().all(|x| x.is_finite()));
    assert_eq!(ps.status().schutz, Schutz::Bereit);
    // Export bei 96 kHz gleicht der Wiedergabe
    let ziel = d.join("96k.wav");
    let e = Export { ziel: ziel.clone(), bereich: Some((0.0, 12.0)), abtastrate: rate, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    let v = lesen(&ziel);
    assert_eq!(v.len() / 2, n, "Länge des Exports bei 96 kHz");
    let abweichung = (0..n).map(|i| (v[2 * i] - l[i]).abs().max((v[2 * i + 1] - r[i]).abs())).fold(0f32, f32::max);
    assert!(abweichung < 1e-6, "Export weicht bei 96 kHz von der Wiedergabe ab: {abweichung:e}");
    // derselbe Song bei 48 kHz dauert gleich lang (halb so viele Samples) und ist etwa so laut
    let ziel48 = d.join("48k.wav");
    let e = Export { ziel: ziel48.clone(), bereich: Some((0.0, 12.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    let v48 = lesen(&ziel48);
    assert!((v48.len() as i64 - v.len() as i64 / 2).abs() <= 2, "48 kHz: {} Samples, 96 kHz: {}", v48.len() / 2, v.len() / 2);
    let rms = |x: &[f32]| (x.iter().map(|a| (*a as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
    let (a, b) = (rms(&v), rms(&v48));
    assert!((20.0 * (a / b).log10()).abs() < 0.5, "Pegel bei 96 kHz {a}, bei 48 kHz {b}");
}

#[test]
fn tempo_an_den_grenzen() {
    let d = ordner("grenz-tempo");
    for (tempo, schlaege) in [(TEMPO_MIN, 2.0), (TEMPO_MAX, 64.0), (20.0, 4.0), (400.0, 32.0)] {
        let p = beat(&d, tempo, 0.0, schlaege, SR);
        let spb = SR as f64 * 60.0 / tempo;
        let n = (schlaege * spb).round() as usize;
        let mut erster: Option<Vec<f32>> = None;
        for block in [64usize, 1000, 4096] {
            let mut ps = pruefstand(&d);
            starten(&mut ps, &p);
            let vorher = violation_count();
            let mut l = vec![0f32; n];
            let mut r = vec![0f32; n];
            let mut i = 0;
            while i < n {
                let m = (n - i).min(block);
                assert_no_alloc(|| ps.block(&mut l[i..i + m], &mut r[i..i + m]));
                i += m;
            }
            assert_eq!(violation_count() - vorher, 0, "Reservierungen bei {tempo} BPM");
            let ist = anschlaege(&l);
            assert_eq!(ist.len(), schlaege as usize, "{tempo} BPM, Block {block}: eine Kick je Zählzeit, gefunden {}", ist.len());
            for (k, &(sample, a)) in ist.iter().enumerate() {
                let soll = (k as f64 * spb).round() as i64;
                assert!((sample as i64 - soll).abs() <= 1, "{tempo} BPM, Block {block}, Kick {k}: Sample {sample} statt {soll}");
                let pegel = if (k as f64) < schlaege / 2.0 { 0.8 } else { 0.8 * db(-12.0) };
                assert!((a - pegel).abs() < 2e-3, "{tempo} BPM, Block {block}, Kick {k}: Pegel {a} statt {pegel}");
            }
            match &erster {
                Some(e) => assert_eq!(anschlaege(e).iter().map(|x| x.0).collect::<Vec<_>>(), ist.iter().map(|x| x.0).collect::<Vec<_>>(), "{tempo} BPM: Blockgröße {block} verschiebt nichts"),
                None => erster = Some(l),
            }
        }
        let ziel = d.join(format!("tempo-{tempo}.wav"));
        let e = Export { ziel: ziel.clone(), bereich: Some((0.0, schlaege)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
        Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
        let v: Vec<f32> = lesen(&ziel).chunks(2).map(|c| c[0]).collect();
        assert_eq!(anschlaege(&v).iter().map(|x| x.0).collect::<Vec<_>>(), anschlaege(erster.as_ref().unwrap()).iter().map(|x| x.0).collect::<Vec<_>>(), "{tempo} BPM: Export und Wiedergabe");
    }
    // Rampe von der unteren zur oberen Grenze über 8 Schläge, Sprung zurück
    let mut p = beat(&d, TEMPO_MIN, 0.0, 16.0, SR);
    p.tempo_punkte = vec![TempoPunkt { schlag: 8.0, bpm: TEMPO_MAX, rampe: true }, TempoPunkt { schlag: 12.0, bpm: TEMPO_MIN, rampe: false }];
    let zk = p.zeitkarte();
    let n = (zk.sekunde(13.0) * SR as f64).round() as usize;
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let [l, _] = ps.rendern(n, 512);
    let ist = anschlaege(&l);
    assert_eq!(ist.len(), 13, "Rampe 5 → 999 BPM: {} Kicks", ist.len());
    for (k, &(sample, _)) in ist.iter().enumerate() {
        let soll = (zk.sekunde(k as f64) * SR as f64).round() as i64;
        assert!((sample as i64 - soll).abs() <= 1, "Rampe, Kick {k}: Sample {sample} statt {soll}");
    }
}

#[test]
fn sehr_langes_projekt() {
    // Clip bei Schlag 100 000: bei 180 BPM nach gut neun Stunden
    let d = ordner("grenz-lang");
    let fern = 100_000.0;
    let mut p = beat(&d, 180.0, fern, 16.0, SR);
    p.tempo_punkte = vec![TempoPunkt { schlag: 50_000.0, bpm: 170.0, rampe: true }];
    p.taktart_setzen(1000, Taktart { zaehler: 7, nenner: 8 });
    assert!(p.ende() >= fern + 16.0);
    let zk = p.zeitkarte();
    let spb = SR as f64 * 60.0 / 170.0;
    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(20)).unwrap();
    ps.befehl(Befehl::Springen(fern - 1.0));
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let n = (10.0 * spb) as usize;
    let vorher = violation_count();
    let mut l = vec![0f32; n];
    let mut r = vec![0f32; n];
    let mut i = 0;
    while i < n {
        let m = (n - i).min(256);
        assert_no_alloc(|| ps.block(&mut l[i..i + m], &mut r[i..i + m]));
        i += m;
    }
    assert_eq!(violation_count() - vorher, 0);
    let ist = anschlaege(&l);
    assert_eq!(ist.len(), 9, "neun Kicks ab Schlag {fern}: {ist:?}");
    for (k, &(sample, a)) in ist.iter().enumerate() {
        let soll = ((k as f64 + 1.0) * spb).round() as i64;
        assert!((sample as i64 - soll).abs() <= 1, "Kick {k} nach neun Stunden: Sample {sample} statt {soll}");
        let pegel = if k < 8 { 0.8 } else { 0.8 * db(-12.0) };
        assert!((a - pegel).abs() < 2e-3, "Kick {k}: Pegel {a} statt {pegel} (Automation an der fernen Stelle)");
    }
    assert!((ps.status().position - (fern - 1.0 + 10.0)).abs() < 0.01, "Position {}", ps.status().position);
    // Export eines Stücks an der fernen Stelle
    let ziel = d.join("fern.wav");
    let e = Export { ziel: ziel.clone(), bereich: Some((fern, fern + 8.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    let v: Vec<f32> = lesen(&ziel).chunks(2).map(|c| c[0]).collect();
    let soll_n = (zk.dauer(fern, fern + 8.0) * SR as f64).round() as usize;
    assert!((v.len() as i64 - soll_n as i64).abs() <= 1, "Länge {} statt {soll_n}", v.len());
    assert_eq!(anschlaege(&v).len(), 8, "acht Kicks im Export");
}

#[test]
fn viele_spuren() {
    let d = ordner("grenz-viele");
    let mut p = Projekt::neu("Viele", 128.0);
    let hall = p.bus_hinzufuegen("Hall").id.clone();
    let s = wav(&d, "ton.wav", &gleich(0.002, 0.002, 2.0), SR);
    let anzahl = 150;
    for i in 0..anzahl {
        let quelle = (i > 0).then(|| p.spuren[i - 1].id.clone());
        let t = p.spur_hinzufuegen(&format!("Spur {i}"), SpurArt::Audio);
        let mut a = AudioClip::neu(s.clone());
        a.ohne_kantenblende = true;
        a.wiederholen = true;
        t.clip_hinzufuegen("Ton", 0.0, 64.0, ClipInhalt::Audio(a));
        t.kanal.sends.push(Send { id: format!("send-{i}"), ziel: hall.clone(), pegel_db: -20.0, vor_fader: false, aus: false });
        let g = t.kanal.eigenes_geraet_hinzufuegen(if i % 2 == 0 { EigenArt::KanalEq } else { EigenArt::Kompressor });
        // jede Spur hört auf die davor: eine Kette von Sidechains durch das ganze Projekt
        if let Some(q) = quelle {
            g.sidechain = vec![SidechainQuelle { kanal: q, abgriff: if i % 3 == 0 { Abgriff::NachFader } else { Abgriff::VorFader } }];
        }
        t.kanal.automation.kurve_oder_neu(&AutomationsZiel::Pan).punkte = vec![Punkt::neu(0.0, 0.5), Punkt::neu(64.0, 0.5)];
    }
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let vorher = violation_count();
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    for _ in 0..200 {
        assert_no_alloc(|| ps.block(&mut l, &mut r));
    }
    assert_eq!(violation_count() - vorher, 0, "Reservierungen mit {anzahl} Spuren");
    // 150 Spuren zu je 0,002: Summe 0,3 plus der Hall-Bus (−20 dB), Pan in der Mitte
    let soll = anzahl as f32 * 0.002 * (1.0 + db(-20.0)) * std::f32::consts::FRAC_1_SQRT_2 * std::f32::consts::SQRT_2;
    assert!(l.iter().all(|x| x.is_finite()));
    let ist = l[255];
    assert!((ist / soll - 1.0).abs() < 0.3, "Summe {ist}, erwartet etwa {soll}");
    assert_eq!(ps.status().schutz, Schutz::Bereit);
    // eine Spur mitten aus der Kette löschen: die Sidechain dahinter fällt weg, nichts stürzt ab
    p.spuren.remove(70);
    ps.projekt(&p);
    ps.pflegen();
    for _ in 0..50 {
        assert_no_alloc(|| ps.block(&mut l, &mut r));
    }
    assert!(l.iter().all(|x| x.is_finite()));
}
