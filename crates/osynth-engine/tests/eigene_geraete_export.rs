//! Eigene Geräte (OSY-29, OSY-58) über Export und Neustart: Ein Projekt mit Kanal-EQ und
//! Kompressor klingt im WAV-Export genau wie bei der Wiedergabe, und nach dem Schreiben und
//! Neu-Lesen des Projekts (JSON, wie `projekt.json`) wieder genau gleich. Dazu der Export bei
//! 44,1 und 96 kHz.
//!
//! Wiedergabe heißt hier: derselbe Audio-Kern wie im Echtbetrieb, Block für Block über den
//! Prüfstand. Nichts ist hörbar.
mod hilfe;
use hilfe::*;
use osynth_engine::{Engine, Export, PruefOptionen, Pruefstand};
use osynth_modell::*;
use std::path::Path;
use std::sync::atomic::Ordering;

/// Szene: Ton und Puls auf zwei Spuren, Kanal-EQ und Kompressor auf Spur, Bus und Master, eine
/// Sidechain vom Puls auf den Kompressor des Tons. Liefert das Projekt und die IDs der eigenen
/// Geräte.
fn szene(d: &Path) -> (Projekt, Vec<String>) {
    let n = SR as usize;
    let w = std::f64::consts::TAU / SR as f64;
    let l: Vec<f32> = (0..n).map(|i| ((w * 220.0 * i as f64).sin() * 0.5 + (w * 3300.0 * i as f64).sin() * 0.1) as f32).collect();
    let r: Vec<f32> = l.iter().map(|x| x * 0.5).collect();
    let ton = wav(d, "ton.wav", &[l, r], SR);
    // Puls: alle 0,25 s ein kurzer, abklingender Schlag
    let puls: Vec<f32> = (0..n).map(|i| (-((i % 12_000) as f32) / 400.0).exp() * if (i / 40) % 2 == 0 { 0.7 } else { -0.7 }).collect();
    let puls = wav(d, "puls.wav", &[puls.clone(), puls], SR);
    let mut p = Projekt::neu("Export", 120.0);
    p.metronom.an = true; // gehört nicht in den Export
    let bus = p.bus_hinzufuegen("Gruppe").id.clone();
    let mut ids = Vec::new();

    let t = p.spur_hinzufuegen("Puls", SpurArt::Audio);
    audio_clip(t, puls, 0.0, 2.0);
    t.kanal.lautstaerke_db = -6.0;
    let puls_id = t.id.clone();
    let k = t.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
    let e = k.eigen.as_mut().unwrap();
    assert!(e.setzen(komp_param::SCHWELLE, -18.0) && e.setzen(komp_param::RATIO, 3.0) && e.setzen(komp_param::ATTACK, 5.0));
    ids.push(k.id.clone());

    let t = p.spur_hinzufuegen("Ton", SpurArt::Audio);
    audio_clip(t, ton, 1.0, 2.0);
    t.kanal.lautstaerke_db = -3.0;
    t.kanal.pan = 0.3;
    t.kanal.ausgang = Ausgang::Bus(bus.clone());
    t.kanal.sends.push(osynth_modell::Send { id: neue_id("send"), ziel: bus, pegel_db: -10.0, vor_fader: true, aus: false });
    let q = t.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    let e = q.eigen.as_mut().unwrap();
    assert!(e.setzen(eq_param::AUSGANG, -4.0));
    assert!(e.setzen(eq_param::band(0, eq_param::FREQUENZ), 3300.0) && e.setzen(eq_param::band(0, eq_param::GAIN), -9.0) && e.setzen(eq_param::band(0, eq_param::Q), 2.0));
    assert!(e.setzen(eq_param::band(1, eq_param::TYP), 3.0) && e.setzen(eq_param::band(1, eq_param::FREQUENZ), 90.0));
    ids.push(q.id.clone());
    let k = t.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
    let e = k.eigen.as_mut().unwrap();
    assert!(e.setzen(komp_param::SCHWELLE, -24.0) && e.setzen(komp_param::RATIO, 4.0) && e.setzen(komp_param::MAKEUP, 2.0));
    k.sidechain.push(SidechainQuelle { kanal: puls_id, abgriff: Abgriff::VorFader });
    ids.push(k.id.clone());

    let q = p.busse[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    assert!(q.eigen.as_mut().unwrap().setzen(eq_param::band(5, eq_param::GAIN), 3.0));
    ids.push(q.id.clone());
    let q = p.master.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    assert!(q.eigen.as_mut().unwrap().setzen(eq_param::AUSGANG, -2.0));
    ids.push(q.id.clone());
    let k = p.master.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
    assert!(k.eigen.as_mut().unwrap().setzen(komp_param::LIMITER, 1.0));
    ids.push(k.id.clone());
    (p, ids)
}

fn lesen(pfad: &Path) -> (hound::WavSpec, Vec<f32>) {
    let mut r = hound::WavReader::open(pfad).unwrap();
    let spec = r.spec();
    let v = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().map(|s| s.unwrap()).collect(),
        hound::SampleFormat::Int => {
            let k = (1u64 << (spec.bits_per_sample - 1)) as f32;
            r.samples::<i32>().map(|s| s.unwrap() as f32 / k).collect()
        }
    };
    (spec, v)
}

/// Wiedergabe über den Prüfstand: wie im Export ohne Metronom, in Blöcken von 1024.
fn wiedergabe(d: &Path, p: &Projekt, rate: u32, gesamt: usize) -> (Pruefstand, [Vec<f32>; 2]) {
    let mut ps = Pruefstand::mit(rate, Box::new(Quelle(d.to_path_buf())), PruefOptionen { metronom: false, ..Default::default() });
    let mut q = p.clone();
    q.metronom.an = false;
    ps.projekt(&q);
    ps.warten(std::time::Duration::from_secs(60)).unwrap();
    ps.befehl(osynth_engine::Befehl::Abspielen);
    ps.pflegen();
    let aus = ps.rendern(gesamt, 1024);
    (ps, aus)
}

fn groesste_abweichung(datei: &[f32], l: &[f32], r: &[f32]) -> f32 {
    assert_eq!(datei.len(), 2 * l.len());
    let mut max = 0f32;
    for i in 0..l.len() {
        max = max.max((datei[2 * i] - l[i]).abs()).max((datei[2 * i + 1] - r[i]).abs());
    }
    max
}

/// Länge wie im Export: Schläge 0 bis Projektende plus Ausklang.
fn laenge(p: &Projekt, rate: u32, ausklang_s: f64) -> usize {
    (p.ende() * 60.0 / p.tempo * rate as f64).round() as usize + (ausklang_s * rate as f64).round() as usize
}

#[test]
fn export_gleich_wiedergabe_auch_nach_neustart() {
    let d = ordner("eigen-export");
    let (p, ids) = szene(&d);
    let gesamt = laenge(&p, SR, 0.5);
    let (mut ps, [sl, sr]) = wiedergabe(&d, &p, SR, gesamt);
    // die Geräte haben gerechnet und sind hörbar: ohne sie klingt es anders
    for id in &ids {
        assert!(ps.geraet(id).unwrap().anzeige.bloecke.load(Ordering::Relaxed) > 0, "Gerät {id} hat nicht gerechnet");
    }
    assert!(ps.ereignisse().is_empty());
    let mut ohne = p.clone();
    for k in ohne.spuren.iter_mut().map(|s| &mut s.kanal).chain(ohne.busse.iter_mut().map(|b| &mut b.kanal)).chain(std::iter::once(&mut ohne.master)) {
        k.geraete.clear();
    }
    let (_, [ol, _]) = wiedergabe(&d, &ohne, SR, gesamt);
    let unterschied = sl.iter().zip(&ol).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(unterschied > 0.01, "die eigenen Geräte sind in der Wiedergabe nicht zu hören");
    assert!(sl.iter().chain(sr.iter()).all(|x| x.is_finite()) && sl.iter().any(|x| x.abs() > 0.01));

    // Export = Wiedergabe
    for bits in [32u16, 24, 16] {
        let ziel = d.join(format!("mix-{bits}.wav"));
        let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: SR, bits, ausklang_s: 0.5 };
        Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
        let (spec, v) = lesen(&ziel);
        assert_eq!((spec.channels, spec.sample_rate, spec.bits_per_sample), (2, SR, bits));
        let toleranz = match bits {
            32 => 0.0,
            24 => 1.0 / 8_388_607.0,
            _ => 2.0 / 32767.0,
        };
        let max = groesste_abweichung(&v, &sl, &sr);
        assert!(max <= toleranz, "{bits} Bit: Export weicht um {max} von der Wiedergabe ab");
    }

    // Neustart: Projekt schreiben, neu lesen, wieder rendern und exportieren
    let datei = d.join("projekt.json");
    std::fs::write(&datei, p.als_json()).unwrap();
    let neu = Projekt::aus_json(&std::fs::read_to_string(&datei).unwrap()).unwrap();
    assert_eq!(neu, p, "das Projekt kommt nicht unverändert zurück");
    let (_, [nl, nr]) = wiedergabe(&d, &neu, SR, gesamt);
    assert!(nl.iter().zip(&sl).chain(nr.iter().zip(&sr)).all(|(a, b)| a.to_bits() == b.to_bits()), "nach dem Neu-Lesen klingt das Projekt anders");
    let ziel = d.join("neu.wav");
    let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: SR, bits: 32, ausklang_s: 0.5 };
    Engine::exportieren(&neu, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    let (_, v) = lesen(&ziel);
    assert_eq!(groesste_abweichung(&v, &sl, &sr), 0.0, "Export nach dem Neu-Lesen weicht ab");

    // Bereich mitten im Stück: die Geräte starten wie bei der Wiedergabe ab dort
    let ziel = d.join("bereich.wav");
    let e = Export { ziel: ziel.clone(), bereich: Some((1.0, 3.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    let (_, v) = lesen(&ziel);
    assert_eq!(v.len(), 2 * 48_000);
    assert!(v.iter().all(|x| x.is_finite()) && v.iter().any(|x| x.abs() > 0.01));
}

#[test]
fn export_bei_44_1_und_96_khz() {
    for rate in [44_100u32, 96_000] {
        let d = ordner(&format!("eigen-export-{rate}"));
        let (p, ids) = szene(&d);
        let gesamt = laenge(&p, rate, 0.25);
        let (ps, [sl, sr]) = wiedergabe(&d, &p, rate, gesamt);
        // die Geräte rechnen mit der Rate des Kerns
        for id in &ids {
            assert_eq!(ps.geraet(id).unwrap().anzeige.abtastrate.load(Ordering::Relaxed), rate, "Gerät {id}");
        }
        let ziel = d.join("mix.wav");
        let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: rate, bits: 32, ausklang_s: 0.25 };
        Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
        let (spec, v) = lesen(&ziel);
        assert_eq!((spec.channels, spec.sample_rate, spec.bits_per_sample), (2, rate, 32));
        assert_eq!(v.len(), 2 * gesamt);
        assert!(v.iter().all(|x| x.is_finite()) && v.iter().any(|x| x.abs() > 0.01), "{rate} Hz: Export ist still oder kaputt");
        let max = groesste_abweichung(&v, &sl, &sr);
        assert_eq!(max, 0.0, "{rate} Hz: Export weicht um {max} von der Wiedergabe ab");
    }
}
