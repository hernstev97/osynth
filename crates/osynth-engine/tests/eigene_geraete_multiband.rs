//! Multiband-Dynamik (OSY-61) in der Engine: Wiedergabe und Export identisch (auch nach dem
//! Schreiben und Neu-Lesen des Projekts), Latenzausgleich in jeder Bauart, Neuaufbau, wenn ein
//! Schalter die Latenz ändert, externe Sidechain, zeitgenaue Automation.
//!
//! Wiedergabe heißt hier: derselbe Audio-Kern wie im Echtbetrieb, Block für Block über den
//! Prüfstand. Nichts ist hörbar.
mod hilfe;
use hilfe::*;
use osynth_engine::{Engine, Export, PruefOptionen, Pruefstand};
use osynth_modell::multiband_param as mp;
use osynth_modell::*;
use std::path::Path;
use std::sync::atomic::Ordering;

/// Ton (220 Hz + 3,3 kHz) und Puls auf zwei Spuren; die Multiband-Dynamik auf dem Ton hört im
/// Bassband auf sich selbst und im Höhenband auf den Puls (Sidechain).
fn szene(d: &Path, modus: MbModus) -> (Projekt, String) {
    let n = SR as usize;
    let w = std::f64::consts::TAU / SR as f64;
    let l: Vec<f32> = (0..n).map(|i| ((w * 220.0 * i as f64).sin() * 0.5 + (w * 3300.0 * i as f64).sin() * 0.2) as f32).collect();
    let r: Vec<f32> = l.iter().map(|x| x * 0.5).collect();
    let ton = wav(d, "ton.wav", &[l, r], SR);
    let puls: Vec<f32> = (0..n).map(|i| (-((i % 12_000) as f32) / 400.0).exp() * if (i / 8) % 2 == 0 { 0.7 } else { -0.7 }).collect();
    let puls = wav(d, "puls.wav", &[puls.clone(), puls], SR);
    let mut p = Projekt::neu("Multiband", 120.0);
    let t = p.spur_hinzufuegen("Puls", SpurArt::Audio);
    audio_clip(t, puls, 0.0, 2.0);
    t.kanal.lautstaerke_db = -12.0;
    let puls_id = t.id.clone();
    let t = p.spur_hinzufuegen("Ton", SpurArt::Audio);
    audio_clip(t, ton, 0.0, 2.0);
    let g = t.kanal.eigenes_geraet_hinzufuegen(EigenArt::Multiband);
    let e = g.eigen.as_mut().unwrap();
    assert!(e.setzen(mp::MODUS, modus as u8 as f64));
    for (k, wert) in [(mp::VON, 30.0), (mp::BIS, 800.0), (mp::SCHWELLE, -24.0), (mp::BEREICH, -12.0), (mp::RATIO, 4.0), (mp::KNIE, 6.0)] {
        assert!(e.setzen(mp::band(0, k), wert));
    }
    for (k, wert) in [(mp::VON, 800.0), (mp::BIS, 30_000.0), (mp::SCHWELLE, -40.0), (mp::BEREICH, -9.0), (mp::RATIO, 100.0), (mp::QUELLE, 1.0), (mp::PEGEL, 3.0), (mp::LOOKAHEAD, 5.0)] {
        assert!(e.setzen(mp::band(1, k), wert));
    }
    g.sidechain.push(SidechainQuelle { kanal: puls_id, abgriff: Abgriff::VorFader });
    let id = g.id.clone();
    (p, id)
}

fn wiedergabe(d: &Path, p: &Projekt, gesamt: usize, block: usize) -> (Pruefstand, [Vec<f32>; 2]) {
    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d.to_path_buf())), PruefOptionen { metronom: false, ..Default::default() });
    ps.projekt(p);
    ps.warten(std::time::Duration::from_secs(60)).unwrap();
    ps.befehl(osynth_engine::Befehl::Abspielen);
    ps.pflegen();
    let aus = ps.rendern(gesamt, block);
    (ps, aus)
}

fn lesen(pfad: &Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(|s| s.unwrap()).collect()
}

#[test]
fn export_gleich_wiedergabe_in_jedem_modus_auch_nach_neustart() {
    for modus in MbModus::ALLE {
        let d = ordner(&format!("multiband-export-{}", modus as u8));
        let (p, id) = szene(&d, modus);
        // der Export gleicht die Latenz des Geräts aus (die Datei beginnt mit dem ersten Ton);
        // die Wiedergabe über den Prüfstand kommt um sie verzögert
        let lat = osynth_geraete::latenz(p.spuren[1].kanal.geraete[0].eigen.as_ref().unwrap(), SR as f64);
        let laenge = (p.ende() * 60.0 / p.tempo * SR as f64).round() as usize + SR as usize / 2;
        let gesamt = laenge + lat;
        let (mut ps, [sl, sr]) = wiedergabe(&d, &p, gesamt, 1024);
        let geteilt = ps.geraet(&id).unwrap();
        assert!(geteilt.anzeige.bloecke.load(Ordering::Relaxed) > 0, "{modus:?}: Gerät hat nicht gerechnet");
        assert!(geteilt.anzeige.sidechain_da.load(Ordering::Relaxed), "{modus:?}: Sidechain kommt nicht an");
        // beide Bänder haben geregelt: das Bassband auf sich, das Höhenband auf den Puls
        for band in 0..2 {
            let tief = geteilt.anzeige.multiband.band[band].gain_min_db.lesen();
            assert!(tief < -3.0, "{modus:?}: Band {} hat nur {tief} dB geregelt", band + 1);
        }
        assert!(ps.ereignisse().is_empty());
        assert!(sl.iter().chain(sr.iter()).all(|x| x.is_finite()) && sl.iter().any(|x| x.abs() > 0.05));
        // andere Blockgröße: bitgleich
        let (_, [bl, br]) = wiedergabe(&d, &p, gesamt, 96);
        assert!(bl.iter().zip(&sl).chain(br.iter().zip(&sr)).all(|(a, b)| a.to_bits() == b.to_bits()), "{modus:?}: Blockgröße ändert den Klang");
        // Export = Wiedergabe
        let ziel = d.join("mix.wav");
        let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: SR, bits: 32, ausklang_s: 0.5 };
        Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
        let v = lesen(&ziel);
        assert_eq!(v.len(), 2 * laenge);
        let max = (0..laenge).map(|i| (v[2 * i] - sl[i + lat]).abs().max((v[2 * i + 1] - sr[i + lat]).abs())).fold(0.0, f32::max);
        assert_eq!(max, 0.0, "{modus:?}: Export weicht von der Wiedergabe ab");
        // Neustart: Projekt schreiben und neu lesen
        let neu = Projekt::aus_json(&p.als_json()).unwrap();
        assert_eq!(neu, p, "{modus:?}: das Projekt kommt nicht unverändert zurück");
        let (_, [nl, nr]) = wiedergabe(&d, &neu, gesamt, 1024);
        assert!(nl.iter().zip(&sl).chain(nr.iter().zip(&sr)).all(|(a, b)| a.to_bits() == b.to_bits()), "{modus:?}: nach dem Neu-Lesen klingt es anders");
    }
}

/// Zwei gleiche Spuren, eine mit neutraler Multiband-Dynamik: Die Engine gleicht die Latenz
/// aus, die Summe ist das Doppelte der einzelnen Spur (kein Kammfilter).
#[test]
fn latenz_wird_ausgeglichen_und_ein_schalter_baut_neu() {
    let d = ordner("multiband-latenz");
    let n = SR as usize;
    let w = std::f64::consts::TAU / SR as f64;
    let x: Vec<f32> = (0..n).map(|i| ((w * 997.0 * i as f64).sin() * 0.2 + (w * 6100.0 * i as f64).sin() * 0.1) as f32).collect();
    let ton = wav(&d, "ton.wav", &[x.clone(), x.clone()], SR);
    let mut p = Projekt::neu("Latenz", 120.0);
    p.master.lautstaerke_db = 0.0;
    for name in ["A", "B"] {
        let t = p.spur_hinzufuegen(name, SpurArt::Audio);
        audio_clip(t, ton.clone(), 0.0, 2.0);
        t.kanal.lautstaerke_db = 0.0;
        t.kanal.pan = 0.0;
    }
    let (_, [ohne, _]) = wiedergabe(&d, &p, 24_000, 512);
    let id = {
        let g = p.spuren[1].kanal.eigenes_geraet_hinzufuegen(EigenArt::Multiband);
        let e = g.eigen.as_mut().unwrap();
        assert!(e.setzen(mp::band(0, mp::VON), 200.0) && e.setzen(mp::band(0, mp::BIS), 2000.0));
        g.id.clone()
    };
    let mut gesehen = Vec::new();
    for (modus, os, lookahead) in [(MbModus::Dynamisch, 0.0, 1.0), (MbModus::Linear, 0.0, 1.0), (MbModus::Dynamisch, 1.0, 0.0), (MbModus::Linear, 2.0, 1.0)] {
        {
            let e = p.spuren[1].kanal.geraete[0].eigen.as_mut().unwrap();
            assert!(e.setzen(mp::MODUS, modus as u8 as f64) && e.setzen(mp::UEBERABTASTUNG, os) && e.setzen(mp::LOOKAHEAD_AN, lookahead));
        }
        let lat = osynth_geraete::latenz(p.spuren[1].kanal.geraete[0].eigen.as_ref().unwrap(), SR as f64);
        gesehen.push(lat);
        let (ps, [mit, _]) = wiedergabe(&d, &p, 24_000 + lat, 512);
        // die Engine hat mit genau dieser Latenz gebaut: beide Spuren liegen übereinander
        let max = (4_800..24_000).map(|i| (mit[i + lat] - ohne[i]).abs()).fold(0.0, f32::max);
        let grenze = if os == 0.0 { 2e-5 } else { 2e-3 };
        assert!(max < grenze, "{modus:?} Überabtastung {os} Lookahead {lookahead}: Summe weicht um {max} ab (Latenz {lat})");
        assert!(ps.geraet(&id).unwrap().anzeige.bloecke.load(Ordering::Relaxed) > 0);
    }
    assert_eq!(gesehen[0], 960);
    assert_eq!(gesehen[1], 960 + 3072);
    assert!(gesehen[2] > 0 && gesehen[2] < 100 && gesehen[3] > gesehen[1]);

    // im laufenden Betrieb: Der Schalter ändert die Latenz, die Engine baut neu; die Anzeige
    // des Geräts (derselbe geteilte Zustand) überlebt, und es klingt danach wie frisch gebaut
    let e = p.spuren[1].kanal.geraete[0].eigen.as_mut().unwrap();
    assert!(e.setzen(mp::MODUS, 0.0) && e.setzen(mp::UEBERABTASTUNG, 0.0) && e.setzen(mp::LOOKAHEAD_AN, 1.0));
    let (mut ps, _) = wiedergabe(&d, &p, 4_800, 512);
    let vorher = ps.geraet(&id).unwrap();
    let bloecke = vorher.anzeige.bloecke.load(Ordering::Relaxed);
    p.spuren[1].kanal.geraete[0].eigen.as_mut().unwrap().setzen(mp::LOOKAHEAD_AN, 0.0);
    ps.projekt(&p);
    ps.pflegen();
    let [l, _] = ps.rendern(9_600, 512);
    ps.pflegen();
    assert!(std::sync::Arc::ptr_eq(&vorher, &ps.geraet(&id).unwrap()), "die Anzeige des Geräts überlebt den Neuaufbau");
    assert!(vorher.anzeige.bloecke.load(Ordering::Relaxed) > bloecke && ps.ereignisse().is_empty());
    // ohne Latenz liegen beide Spuren wieder unverzögert übereinander (Position 4800 + i)
    let max = (4_800..9_600).map(|i| (l[i] - ohne[4_800 + i]).abs()).fold(0.0, f32::max);
    assert!(max < 2e-5, "nach dem Umschalten weicht die Summe um {max} ab");
}

/// Automation des Bandpegels: zeitgenau, bei jeder Blockgröße gleich, und Export wie Wiedergabe.
#[test]
fn automation_ist_zeitgenau_und_im_export_gleich() {
    let d = ordner("multiband-automation");
    let (mut p, id) = szene(&d, MbModus::Dynamisch);
    let bereich = mp::bereich(mp::band(1, mp::PEGEL)).unwrap();
    let ziel = AutomationsZiel::Parameter { plugin: id.clone(), param: mp::band(1, mp::PEGEL) };
    let k = p.spuren[1].kanal.automation.kurve_oder_neu(&ziel);
    k.einfuegen(Punkt::neu(0.0, bereich.normiert(3.0)));
    k.einfuegen(Punkt::neu(2.0, bereich.normiert(-18.0)));
    k.einfuegen(Punkt::neu(4.0, bereich.normiert(6.0)));
    let lat = 960;
    let gesamt = SR as usize + lat;
    let (_, [a, _]) = wiedergabe(&d, &p, gesamt, 1024);
    let (_, [b, _]) = wiedergabe(&d, &p, gesamt, 64);
    assert!(a.iter().zip(&b).all(|(x, y)| x.to_bits() == y.to_bits()), "Automation klingt je nach Blockgröße anders");
    // die Fahrt ist zu hören: ohne Kurve klingt es anders
    let (ohne, _) = szene(&d, MbModus::Dynamisch);
    let (_, [c, _]) = wiedergabe(&d, &ohne, gesamt, 1024);
    assert!(a.iter().zip(&c).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max) > 0.02, "die Kurve wirkt nicht");
    let ziel = d.join("auto.wav");
    Engine::exportieren(&p, &Quelle(d.clone()), &Export { ziel: ziel.clone(), bereich: Some((0.0, 2.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 }, &mut |_| {}).unwrap();
    let v = lesen(&ziel);
    let max = (0..SR as usize).map(|i| (v[2 * i] - a[i + lat]).abs()).fold(0.0, f32::max);
    assert_eq!(max, 0.0, "Export weicht von der Wiedergabe mit Automation ab");
}
