//! Zusammenspiel der Pakete aus „Automation“ und „Step-Sequencer“ (Auftrag 0276), offline
//! nachgemessen. Jedes Paket prüft sich selbst; hier steht, was erst nach dem Zusammenführen
//! stimmen kann:
//!
//! * Ein Muster-Clip auf dem Drum-Kit (OSY-26) folgt der Tempo-Karte (OSY-23): Die Steps liegen
//!   nach Sprung und Rampe auf dem berechneten Sample, die Lautstärke-Automation (OSY-21) wirkt
//!   an derselben Stelle, und der WAV-Export gleicht der Wiedergabe.
//! * „Varispeed und MIDI“ (OSY-22) versetzt Noten um Halbtöne. Auf einer Spur mit Drum-Kit
//!   wählt die Note den Klang: Dort bleibt sie stehen, sonst wäre das Kit stumm.
mod hilfe;
use hilfe::*;
use osynth_engine::{Engine, Export};
use osynth_modell::*;

/// Kurzer Schlag: ein Sample mit Wert `a`, danach Stille.
fn schlag(dir: &std::path::Path, name: &str, a: f32) -> SampleVerweis {
    let mut x = vec![0f32; 16];
    x[0] = a;
    wav(dir, name, &[x.clone(), x], SR)
}

/// Stellen, an denen das Signal von null auf nicht null springt, mit dem Wert dort.
fn anschlaege(x: &[f32]) -> Vec<(usize, f32)> {
    (0..x.len()).filter(|&i| x[i] != 0.0 && (i == 0 || x[i - 1] == 0.0)).map(|i| (i, x[i])).collect()
}

fn lesen(pfad: &std::path::Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(|s| s.unwrap()).collect()
}

/// Spur „Drums“ mit Kit (Kick auf Note 36) und einem Muster mit der Kick auf jeder Zählzeit,
/// als Clip über `schlaege` Schläge ab Songanfang.
fn beat(d: &std::path::Path, tempo: f64, schlaege: f64) -> Projekt {
    let kick = schlag(d, "kick.wav", 0.8);
    let mut p = Projekt::neu("Zusammenspiel", tempo);
    p.spur_hinzufuegen("Drums", SpurArt::Midi).drumkit_mut().unwrap().klang_setzen(Klang::neu("Kick", 36, kick));
    let mut m = Muster::neu("Beat");
    let z = m.zeile_hinzufuegen("Kick", 36, 0);
    for nr in [0u16, 4, 8, 12] {
        m.zeile_mut(&z).unwrap().setzen(nr, Some(127));
    }
    let id = m.id.clone();
    p.muster_setzen(m);
    p.muster_clip_anlegen(0, &id, 0.0, schlaege).unwrap();
    p
}

#[test]
fn muster_und_automation_folgen_der_tempokarte() {
    let d = ordner("zusammen-tempo");
    let mut p = beat(&d, 120.0, 12.0);
    // 120 BPM, bei Schlag 4 Sprung auf 90, danach Rampe bis Schlag 8 auf 150
    p.tempo_punkte = vec![TempoPunkt { schlag: 4.0, bpm: 90.0, rampe: false }, TempoPunkt { schlag: 8.0, bpm: 150.0, rampe: true }];
    // Lautstärke: 0 dB bis Schlag 6, Fahrt bis Schlag 6,5 auf −12 dB
    let wert = |db: f64| Skala::Pegel.normiert(db);
    p.spuren[0].kanal.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![Punkt::neu(0.0, wert(0.0)), Punkt::neu(6.0, wert(0.0)), Punkt::neu(6.5, wert(-12.0))];
    let zk = p.zeitkarte();
    let n = (zk.sekunde(12.0) * SR as f64).round() as usize;

    let mut erster: Option<Vec<f32>> = None;
    for block in [64usize, 256, 1000] {
        let mut ps = pruefstand(&d);
        starten(&mut ps, &p);
        let [l, r] = ps.rendern(n, block);
        assert_eq!(l, r);
        let ist = anschlaege(&l);
        assert_eq!(ist.len(), 12, "eine Kick je Zählzeit: {ist:?}");
        for (k, &(sample, a)) in ist.iter().enumerate() {
            // Stelle: Sekunde der Zählzeit nach der Tempo-Karte (Sprung und Rampe integriert)
            let soll = (zk.sekunde(k as f64) * SR as f64).round() as i64;
            assert!((sample as i64 - soll).abs() <= 1, "Block {block}, Kick {k}: Sample {sample} statt {soll}");
            // Pegel: vor der Fahrt 0 dB, danach −12 dB
            let pegel = if k <= 6 { 0.8 } else { 0.8 * db(-12.0) };
            assert!((a - pegel).abs() < 2e-3, "Block {block}, Kick {k}: Pegel {a} statt {pegel}");
        }
        // nach dem Sprung auf 90 BPM liegen die Kicks weiter auseinander als davor
        assert!(ist[5].0 - ist[4].0 > ist[1].0 - ist[0].0);
        // Andere Blockgröße: dieselben Stellen. Die Automation rechnet in Stücken von 16 Samples
        // ab Blockanfang, deshalb darf die Kick am Anfang der Fahrt um den Weg eines Stücks abweichen.
        match &erster {
            Some(e) => {
                assert_eq!(anschlaege(e).iter().map(|x| x.0).collect::<Vec<_>>(), ist.iter().map(|x| x.0).collect::<Vec<_>>(), "Blockgröße {block} verschiebt nichts");
                let abweichung = l.iter().zip(e).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
                assert!(abweichung < 1e-5, "Blockgröße {block}: Abweichung {abweichung}");
                eprintln!("Blockgröße {block}: größte Abweichung zur ersten {abweichung:e}");
            }
            None => erster = Some(l),
        }
    }

    // WAV-Export gleich der Wiedergabe
    let ziel = d.join("zusammen.wav");
    let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    let v = lesen(&ziel);
    let wiedergabe = erster.unwrap();
    let m = (v.len() / 2).min(wiedergabe.len());
    assert!(m + 2 >= n, "Export ist {m} Samples lang, erwartet {n}");
    let abweichung = (0..m).map(|i| (v[2 * i] - wiedergabe[i]).abs()).fold(0.0, f32::max);
    eprintln!("Export gegen Wiedergabe (Block 64): größte Abweichung {abweichung:e}");
    assert!(abweichung < 1e-6, "Export weicht von der Wiedergabe ab: {abweichung}");
    assert_eq!(anschlaege(&(0..m).map(|i| v[2 * i]).collect::<Vec<_>>()).iter().map(|x| x.0).collect::<Vec<_>>(), anschlaege(&wiedergabe[..m]).iter().map(|x| x.0).collect::<Vec<_>>(), "Export: Kicks an denselben Stellen");

    // Gegenprobe: Ohne Tempopunkte liegen die Kicks woanders
    let mut q = p.clone();
    q.tempo_punkte.clear();
    let mut ps = pruefstand(&d);
    starten(&mut ps, &q);
    let [l, _] = ps.rendern(n, 256);
    assert_ne!(anschlaege(&l).iter().map(|x| x.0).collect::<Vec<_>>(), anschlaege(&wiedergabe).iter().map(|x| x.0).collect::<Vec<_>>());
}

#[test]
fn varispeed_und_midi_laesst_das_drumkit_klingen() {
    let d = ordner("zusammen-varispeed");
    let mut p = beat(&d, 120.0, 8.0);
    // +12,2462 % sind zwei Halbtöne: Note 36 würde zu 38, dort hat das Kit keinen Klang
    p.varispeed = Varispeed { an: true, modus: VarispeedModus::BandUndMidi, prozent: 12.2462, ..Default::default() };
    assert_eq!(p.varispeed.halbtoene().round(), 2.0);
    let spb = SR as f64 * 60.0 / (120.0 * p.varispeed.faktor());
    let n = (8.0 * spb) as usize;
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let [l, _] = ps.rendern(n, 256);
    let ist = anschlaege(&l);
    assert_eq!(ist.len(), 8, "die Kick klingt auf jeder Zählzeit: {ist:?}");
    for (k, &(sample, a)) in ist.iter().enumerate() {
        let soll = (k as f64 * spb).round() as i64;
        assert!((sample as i64 - soll).abs() <= 1, "Kick {k}: Sample {sample} statt {soll} (schneller um den Varispeed-Faktor)");
        assert!((a - 0.8).abs() < 1e-3, "Kick {k}: Pegel {a}");
    }
}
