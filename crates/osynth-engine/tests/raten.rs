//! Robustheit: Abtastraten 44,1 und 96 kHz durchgängig (Clips, Stretch, Noten, Metronom, Plugins,
//! Export), wechselnde Blockgrößen (PipeWire-Quantum) ohne Unterschied im Ergebnis.
mod hilfe;
use hilfe::*;
use osynth_engine::{Befehl, Engine, Export, PruefOptionen, Pruefstand};
use osynth_modell::*;

fn szene(d: &std::path::Path, sr_sample: u32) -> Projekt {
    // Sample in 48 kHz bzw. anderer Rate, 120 BPM, folgt dem Tempo
    let n = sr_sample as usize;
    let sinus: Vec<f32> = (0..n).map(|i| (std::f64::consts::TAU * 300.0 * i as f64 / sr_sample as f64).sin() as f32 * 0.3).collect();
    let s = wav(d, &format!("ton-{sr_sample}.wav"), &[sinus.clone(), sinus], sr_sample);
    let mut p = Projekt::neu("Raten", 100.0);
    p.metronom.an = true;
    p.metronom.pegel_db = -30.0;
    p.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 6.0 };
    let t = p.spur_hinzufuegen("Ton", SpurArt::Audio);
    let mut c = AudioClip::neu(s);
    c.quell_tempo = Some(120.0);
    t.clip_hinzufuegen("Ton", 1.0, 2.0, ClipInhalt::Audio(c));
    let m = p.spur_hinzufuegen("Keys", SpurArt::Midi);
    let noten = (0..8).map(|i| Note { tonhoehe: 60 + i, start: i as f64 * 0.5, laenge: 0.3, anschlag: 90, kanal: 0, stumm: false }).collect();
    m.clip_hinzufuegen("N", 0.0, 4.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
    p
}

#[test]
fn abtastraten_durchgaengig() {
    for sr in [44100u32, 96000] {
        let d = ordner(&format!("rate-{sr}"));
        let p = szene(&d, 48000);
        let mut ps = Pruefstand::mit(sr, Box::new(Quelle(d.clone())), PruefOptionen::default());
        ps.projekt(&p);
        ps.warten(std::time::Duration::from_secs(60)).unwrap();
        ps.befehl(Befehl::Abspielen);
        // 100 BPM: ein Schlag = 0,6 s
        let spb = sr as f64 * 0.6;
        let [l, _] = ps.rendern((spb * 4.0) as usize, 512);
        // Metronom-Klick auf jedem Schlag, Clip ab Schlag 1 für 2 Schläge (1 s Original × 1,2)
        let klick = |b: f64| {
            let i = (b * spb) as usize;
            l[i + 1..i + 400].iter().any(|x| x.abs() > 0.005)
        };
        assert!(klick(0.0) && klick(2.0) && klick(3.0), "{sr}: Klick");
        let ton: Vec<usize> = (0..l.len()).filter(|&i| i % 3000 == 0).filter(|&i| l[i..i + 200].iter().any(|x| x.abs() > 0.1)).collect();
        assert!(ton.iter().all(|&i| i as f64 >= spb - 1.0), "{sr}: Ton vor dem Clip");
        assert!(ton.iter().any(|&i| (i as f64) > spb * 2.0), "{sr}: Ton fehlt");
        // Frequenz bleibt 300 Hz (Stretch auf der richtigen Rate)
        let a = (spb * 1.5) as usize;
        let null = l[a..a + sr as usize / 10].windows(2).filter(|w| (w[0] <= 0.0) != (w[1] <= 0.0)).count();
        assert!((null as i64 - 60).abs() <= 3, "{sr}: {null} Nulldurchgänge statt 60");
        let st = ps.status();
        assert_eq!(st.abtastrate, sr);
        assert!((st.position - 4.0).abs() < 1e-6, "{sr}: {}", st.position);
    }
}

#[test]
fn wechselnde_blockgroessen_gleiches_ergebnis() {
    let d = ordner("bloecke");
    let p = szene(&d, 44100);
    let lauf = |bloecke: &dyn Fn(usize) -> usize| -> Vec<f32> {
        let mut ps = Pruefstand::mit(48000, Box::new(Quelle(d.clone())), PruefOptionen::default());
        ps.projekt(&p);
        ps.warten(std::time::Duration::from_secs(60)).unwrap();
        ps.befehl(Befehl::Abspielen);
        let gesamt = 48000 * 5;
        let mut aus = Vec::with_capacity(gesamt);
        let mut i = 0;
        let mut k = 0;
        while aus.len() < gesamt {
            let n = bloecke(k).min(gesamt - aus.len());
            let [l, _] = ps.rendern(n, n);
            aus.extend_from_slice(&l);
            i += n;
            k += 1;
        }
        let _ = i;
        aus
    };
    let fest = lauf(&|_| 128);
    // wie ein PipeWire-Quantum, das zwischen 32 und 2048 springt, dazu krumme Größen
    let groessen = [32usize, 2048, 77, 1024, 5, 256, 4096, 333];
    let wechselnd = lauf(&|k| groessen[k % groessen.len()]);
    let mut max = 0f32;
    for (a, b) in fest.iter().zip(&wechselnd) {
        max = max.max((a - b).abs());
    }
    assert!(max < 1e-6, "Abweichung {max}");
    assert!(fest.iter().any(|x| x.abs() > 0.1));
}

#[test]
fn plugins_bei_44100_und_96000() {
    let Some(hall) = plugin("~/.clap/DragonflyHallReverb.clap") else {
        eprintln!("Dragonfly fehlt, Test übersprungen");
        return;
    };
    if !worker_bereit() {
        eprintln!("osynth-plugin-worker nicht gebaut, Test übersprungen");
        return;
    }
    let serum = plugin("~/.vst3/Serum2.vst3");
    for sr in [48000u32, 44100, 96000] {
        let d = ordner(&format!("plugin-rate-{sr}"));
        let mut p = szene(&d, 48000);
        p.metronom.an = false;
        let bus = p.bus_hinzufuegen("Hall").id.clone();
        p.busse[0].kanal.plugin_hinzufuegen(PluginFormat::Clap, &hall, "", "Dragonfly Hall Reverb");
        p.spuren[0].kanal.sends.push(osynth_modell::Send { id: neue_id("send"), ziel: bus, pegel_db: 0.0, vor_fader: false, aus: false });
        if let Some(s) = &serum {
            p.spuren[1].kanal.plugin_hinzufuegen(PluginFormat::Vst3, s, "", "Serum 2").instrument = true;
        }
        let ziel = d.join("mix.wav");
        let e = Export { ziel: ziel.clone(), bereich: Some((0.0, 4.0)), abtastrate: sr, bits: 32, ausklang_s: 1.0 };
        Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
        let r = hound::WavReader::open(&ziel).unwrap();
        assert_eq!(r.spec().sample_rate, sr);
        let v: Vec<f32> = r.into_samples::<f32>().map(|s| s.unwrap()).collect();
        assert_eq!(v.len(), 2 * (sr as f64 * (2.4 + 1.0)).round() as usize);
        // Hall-Fahne im Ausklang (nach dem Clip-Ende bei 1,8 s), Serum vor dem Clip (0…0,6 s)
        let rms = |a: f64, b: f64| {
            let s = &v[2 * (a * sr as f64) as usize..2 * (b * sr as f64) as usize];
            (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
        };
        assert!(rms(2.5, 3.2) > 1e-4, "{sr}: keine Hall-Fahne");
        if serum.is_some() {
            assert!(rms(0.0, 0.15) > 1e-3, "{sr}: Serum still (Worker neu gebaut?)");
        }
        assert!(v.iter().all(|x| x.is_finite()));
    }
}
