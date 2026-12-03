//! Tempo-Karte und Taktartwechsel (OSY-23) durch die ganze Engine, offline:
//! Clip-Grenzen und Noten liegen nach Sprung und Rampe auf dem berechneten Sample (egal wie
//! die Blöcke liegen), das Metronom betont nach einem Taktartwechsel richtig, gedehnte
//! Audioclips folgen der Karte (Klicks nachgemessen, beide Modi, mit Flex und als Loop),
//! Export und Wiedergabe sind bitgleich, auch nach Speichern und Neu-Laden des Projekts.
mod hilfe;
use hilfe::*;
use osynth_engine::{Befehl, Engine, Ereignis, Export, MidiEin, PruefOptionen, Pruefstand};
use osynth_modell::*;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const TON: &str = "osynth.test.ton";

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

fn tp(schlag: f64, bpm: f64, rampe: bool) -> TempoPunkt {
    TempoPunkt { schlag, bpm, rampe }
}

/// Die Karte aller Tests: 120, Sprung auf 90 bei Schlag 2, Rampe auf 150 bis Schlag 6,
/// Sprung auf 60 bei Schlag 8.
fn karte() -> Vec<TempoPunkt> {
    vec![tp(2.0, 90.0, false), tp(6.0, 150.0, true), tp(8.0, 60.0, false)]
}

/// Sample, auf dem der Schlag `b` liegt.
fn sample(p: &Projekt, b: f64) -> usize {
    (p.zeitkarte().sekunde(b) * SR as f64).round() as usize
}

/// Anfang und Ende (erstes stilles Sample) jedes zusammenhängenden Stücks Ton.
fn stuecke(x: &[f32], luecke: usize) -> Vec<(usize, usize)> {
    let mut v: Vec<(usize, usize)> = Vec::new();
    let mut still = usize::MAX / 2;
    for (i, s) in x.iter().enumerate() {
        if s.abs() > 1e-7 {
            if still >= luecke {
                v.push((i, i + 1));
            }
            v.last_mut().unwrap().1 = i + 1;
            still = 0;
        } else {
            still += 1;
        }
    }
    v
}

#[test]
fn clip_grenzen_nach_sprung_und_rampe() {
    let d = ordner("tempo-clips");
    let s = wav(&d, "dc.wav", &gleich(0.5, 0.5, 6.0), SR);
    let mut p = Projekt::neu("Tempo", 120.0);
    p.tempo_punkte = karte();
    let t = p.spur_hinzufuegen("A", SpurArt::Audio);
    let clips = [(1.0, 0.5), (1.75, 0.75), (3.0, 0.5), (5.5, 1.0), (7.5, 1.0), (9.25, 0.5)];
    for &(pos, laenge) in &clips {
        let id = audio_clip(t, s.clone(), pos, laenge);
        if let ClipInhalt::Audio(a) = &mut t.clips.iter_mut().find(|c| c.id == id).unwrap().inhalt {
            a.ohne_kantenblende = true;
        }
    }
    let n = sample(&p, 11.0);
    let mut laeufe = Vec::new();
    for block in [64usize, 1000, 4096] {
        let mut ps = pruefstand(&d);
        starten(&mut ps, &p);
        let [l, r] = ps.rendern(n, block);
        assert_eq!(l, r);
        laeufe.push(l);
    }
    assert_eq!(laeufe[0], laeufe[1], "Blockgröße 64 und 1000 gleich");
    assert_eq!(laeufe[0], laeufe[2], "Blockgröße 64 und 4096 gleich");
    let ist = stuecke(&laeufe[0], 1);
    let soll: Vec<(usize, usize)> = clips.iter().map(|&(pos, laenge)| (sample(&p, pos), sample(&p, pos + laenge))).collect();
    assert_eq!(ist, soll, "jede Clipgrenze auf dem Sample der Tempo-Karte");
    // Gegenprobe von Hand: Schlag 1 = 24000; Schlag 3 = 2 Schläge bei 120, dann ein Schlag der
    // Rampe 90 → 150 (15 BPM je Schlag): 60/15 · ln(105/90) s
    assert_eq!(soll[0].0, 24000);
    assert_eq!(soll[2].0, ((1.0 + 4.0 * (105.0f64 / 90.0).ln()) * SR as f64).round() as usize);
    // hinter der Rampe (4 Schläge 90 → 150: 60/15 · ln(150/90) s) und dem Sprung auf 60
    let rampe = 60.0 / 15.0 * (150.0f64 / 90.0).ln();
    let schlag8 = 1.0 + rampe + 2.0 * 60.0 / 150.0;
    assert_eq!(soll[5].0, ((schlag8 + 1.25) * SR as f64).round() as usize);
    // Zeit-Anzeige: Position nach dem Lauf
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    ps.rendern(n, 512);
    assert!((ps.status().position - 11.0).abs() < 1e-4, "Position {}", ps.status().position);
}

fn noten_projekt(noten: &[(f64, f64, u8)]) -> Projekt {
    let mut p = Projekt::neu("Noten", 120.0);
    let t = p.spur_hinzufuegen("M", SpurArt::Midi);
    let g = t.kanal.plugin_hinzufuegen(PluginFormat::Clap, &testplugin(), TON, "Ton");
    g.instrument = true;
    let noten = noten.iter().map(|&(start, laenge, tonhoehe)| Note { tonhoehe, start, laenge, anschlag: 127, kanal: 0, stumm: false }).collect();
    t.clip_hinzufuegen("M", 0.0, 64.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
    p
}

/// Noten kommen im Plugin-Prozess auf dem Sample an, das die Tempo-Karte vorgibt.
#[test]
fn noten_nach_sprung_und_rampe() {
    let d = ordner("tempo-noten");
    let noten = [(0.5, 0.25, 69u8), (1.9, 0.2, 69), (2.0 + 1.0 / 3.0, 0.25, 69), (3.3, 0.25, 69), (5.0, 0.5, 69), (7.75, 0.5, 69), (9.0, 0.25, 69)];
    let mut p = noten_projekt(&noten);
    p.tempo_punkte = karte();
    let n = sample(&p, 10.0);
    let mut laeufe = Vec::new();
    for block in [64usize, 777, 4096] {
        let mut ps = pruefstand(&d);
        starten(&mut ps, &p);
        let [l, _] = ps.rendern(n, block);
        laeufe.push(l);
    }
    assert_eq!(laeufe[0], laeufe[1], "Blockgröße 64 und 777 gleich");
    assert_eq!(laeufe[0], laeufe[2], "Blockgröße 64 und 4096 gleich");
    // Der Sinus beginnt am Note-An mit Phase 0: das erste hörbare Sample ist das nächste.
    let ist: Vec<(usize, usize)> = stuecke(&laeufe[0], 8).into_iter().map(|(a, e)| (a - 1, e)).collect();
    assert_eq!(ist.len(), noten.len(), "{ist:?}");
    for (i, &(start, laenge, _)) in noten.iter().enumerate() {
        assert_eq!(ist[i].0, sample(&p, start), "Note {i} beginnt auf dem berechneten Sample");
        let ende = sample(&p, start + laenge);
        assert!(ist[i].1 <= ende && ende - ist[i].1 <= 60, "Note {i} endet bei {} statt {ende}", ist[i].1);
    }
    // Dieselben Noten ohne Karte liegen woanders (der Test misst wirklich die Karte)
    let mut ohne = p.clone();
    ohne.tempo_punkte.clear();
    assert_ne!(sample(&p, 3.3), sample(&ohne, 3.3));
}

fn klick_anfaenge(l: &[f32]) -> Vec<usize> {
    let mut v = Vec::new();
    let mut still = usize::MAX / 2;
    for (i, x) in l.iter().enumerate() {
        if x.abs() > 1e-4 {
            if still > 2000 {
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

/// Metronom durch den Kern: Zählzeiten und Betonung nach Taktartwechseln, Tempo nach einem
/// Tempowechsel. 4/4, ab Takt 2 3/4, ab Takt 4 6/8; ab Takt 4 (Schlag 10) 60 BPM.
#[test]
fn metronom_nach_taktart_und_tempowechsel() {
    let mut p = Projekt::neu("Klick", 120.0);
    p.metronom = osynth_modell::Metronom { an: true, pegel_db: -6.0, einzaehler_takte: 0 };
    p.taktwechsel = vec![Taktwechsel { takt: 2, zaehler: 3, nenner: 4 }, Taktwechsel { takt: 4, zaehler: 6, nenner: 8 }];
    p.tempo_punkte = vec![tp(10.0, 60.0, false)];
    let zk = p.zeitkarte();
    assert_eq!(zk.takt(4).anfang, 10.0);
    // Zählzeiten: Takt 1 Viertel 0–3, Takt 2 und 3 Viertel 4–9, Takt 4 und 5 Achtel ab 10
    let mut soll: Vec<(f64, bool)> = Vec::new();
    for (takt, zaehlzeiten, schritt) in [(1, 4, 1.0), (2, 3, 1.0), (3, 3, 1.0), (4, 6, 0.5), (5, 6, 0.5)] {
        for k in 0..zaehlzeiten {
            soll.push((zk.takt(takt).anfang + k as f64 * schritt, k == 0));
        }
    }
    let n = sample(&p, 16.0) - 100;
    for block in [256usize, 999] {
        let mut ps = Pruefstand::mit(SR, Box::new(Quelle("/".into())), PruefOptionen::default());
        starten(&mut ps, &p);
        let [l, _] = ps.rendern(n, block);
        let ist = klick_anfaenge(&l);
        assert_eq!(ist, soll.iter().map(|&(b, _)| sample(&p, b)).collect::<Vec<_>>(), "Blockgröße {block}");
        // Betonung (1760 Hz) nur auf der Eins jedes Takts: Nulldurchgänge in 10 ms
        for (&i, &(b, eins)) in ist.iter().zip(&soll) {
            let z = nulldurchgaenge(&l[i..i + 480]);
            assert_eq!(z > 30, eins, "Schlag {b}: {z} Nulldurchgänge");
        }
    }
    // Abstand der Achtel bei 60 BPM: 24000 Samples
    assert_eq!(sample(&p, 10.5) - sample(&p, 10.0), 24000);
}

/// Einzähler in der Taktart, die an der Aufnahmestelle gilt (hier 3/4 ab Takt 2), und die
/// aufgenommene Note landet am richtigen Schlag der Tempo-Karte.
#[test]
fn einzaehler_und_aufnahme_nach_wechsel() {
    let d = ordner("tempo-aufnahme");
    let mut p = Projekt::neu("Aufnahme", 120.0);
    p.metronom = osynth_modell::Metronom { an: false, pegel_db: 0.0, einzaehler_takte: 1 };
    p.taktwechsel = vec![Taktwechsel { takt: 2, zaehler: 3, nenner: 4 }];
    p.tempo_punkte = vec![tp(4.0, 90.0, false)];
    let s = p.spur_hinzufuegen("Keys", SpurArt::Midi);
    s.aufnahme = true;
    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d.clone())), PruefOptionen { aufnahme_ordner: Some(d.clone()), ..Default::default() });
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    ps.befehl(Befehl::SpurAusgewaehlt { spur_id: Some(p.spuren[0].id.clone()) });
    // Aufnahme ab Takt 3 (Schlag 7): Einzähler = ein 3/4-Takt, also ab Schlag 4
    ps.befehl(Befehl::Springen(7.0));
    ps.befehl(Befehl::Aufnahme);
    ps.pflegen();
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    let mut aus = Vec::new();
    ps.block_mit(&[], &[], &mut l, &mut r);
    aus.extend_from_slice(&l);
    let nach_einem_block = 4.0 + 256.0 / 32000.0;
    assert!((ps.status().position - nach_einem_block).abs() < 1e-9, "Einzähler ab Schlag 4, Position {}", ps.status().position);
    // Drei Klicks im Einzähler bei 90 BPM (32000 Samples je Viertel)
    let einzaehler = 3 * 32000;
    while aus.len() < einzaehler + 256 {
        ps.block_mit(&[], &[], &mut l, &mut r);
        aus.extend_from_slice(&l);
    }
    assert_eq!(klick_anfaenge(&aus), vec![0, 32000, 64000]);
    // Note live spielen: genau 1,5 Schläge nach Aufnahmebeginn (48000 Samples bei 90 BPM)
    let an = einzaehler + 48000;
    let ab = an + 16000;
    let mut pos = aus.len();
    while pos < ab + 4096 {
        let mut midi = Vec::new();
        for (wann, daten) in [(an, [0x90, 60, 100]), (ab, [0x80, 60, 0])] {
            if wann >= pos && wann < pos + 256 {
                midi.push(MidiEin::neu((wann - pos) as u32, daten));
            }
        }
        ps.block_mit(&[], &midi, &mut l, &mut r);
        pos += 256;
    }
    ps.befehl(Befehl::Stop);
    let t0 = Instant::now();
    let mut gefunden = None;
    while gefunden.is_none() && t0.elapsed() < Duration::from_secs(5) {
        ps.block_mit(&[], &[], &mut l, &mut r);
        ps.pflegen();
        for e in ps.ereignisse() {
            if let Ereignis::MidiAufgenommen { noten, position, .. } = e {
                gefunden = Some((noten, position));
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let (noten, position) = gefunden.expect("MIDI-Aufnahme");
    assert_eq!(noten.len(), 1);
    let start = position + noten[0].start;
    assert!((start - 8.5).abs() < 1e-3, "Note bei Schlag {start} statt 8,5");
    assert!((noten[0].laenge - 0.5).abs() < 1e-3, "Länge {}", noten[0].laenge);
}

/// Klickzug: Einzel-Frame-Impulse an den Stellen (Sekunden).
fn klicks(stellen: &[f64], sekunden: f64) -> Vec<Vec<f32>> {
    let mut v = vec![0.0f32; (sekunden * SR as f64) as usize];
    for &s in stellen {
        v[(s * SR as f64).round() as usize] = 0.9;
    }
    vec![v.clone(), v]
}

/// Lage des Energie-Maximums (über ±0,5 ms geglättet) im Fenster ±`fenster_s` um `soll` (Frames).
fn spitze(x: &[f32], soll: f64, fenster_s: f64) -> f64 {
    let g = (0.0005 * SR as f64) as isize;
    let f = (fenster_s * SR as f64) as isize;
    let mitte = soll.round() as isize;
    let e = |i: isize| -> f64 { (i - g..=i + g).map(|j| x.get(j.max(0) as usize).map(|&s| (s as f64).powi(2)).unwrap_or(0.0)).sum() };
    let mut best = (f64::MIN, 0isize);
    for lag in -f..=f {
        let v = e(mitte + lag);
        if v > best.0 {
            best = (v, lag);
        }
    }
    (mitte + best.1) as f64
}

/// Ein gedehnter Audioclip folgt der Karte über einen Sprung und eine Rampe hinweg: Jeder
/// Klick des Samples (120 BPM, Achtel) liegt dort, wo die Tempo-Karte seinen Schlag hinlegt.
/// Beide Stretch-Modi, dazu mit einem verschobenen Flex-Marker.
#[cfg(feature = "stretch")]
#[test]
fn gedehnter_clip_folgt_der_karte() {
    let d = ordner("tempo-stretch");
    // 8 s = 16 Schläge bei 120 BPM; Klicks auf jeder Achtel, 50 ms hinter dem Raster
    let stellen: Vec<f64> = (0..32).map(|k| k as f64 * 0.25 + 0.05).collect();
    let s = wav(&d, "klicks.wav", &klicks(&stellen, 8.0), SR);
    // Flex: der Klick bei 1,05 s kommt 40 ms später, Anker an den Nachbarn
    let marker = vec![FlexMarker { quelle_s: 0.8, ziel_s: 0.8 }, FlexMarker { quelle_s: 1.05, ziel_s: 1.09 }, FlexMarker { quelle_s: 1.3, ziel_s: 1.3 }];
    for (modus, grenze_ms) in [(StretchModus::Rhythmisch, 2.0), (StretchModus::Tonal, 3.0)] {
        for flex in [false, true] {
            let mut p = Projekt::neu("Stretch", 120.0);
            // Sprung auf 90 bei Schlag 6, Rampe von 90 auf 150 über die Schläge 10 bis 14
            p.tempo_punkte = vec![tp(6.0, 90.0, false), tp(10.0, 90.0, false), tp(14.0, 150.0, true)];
            let t = p.spur_hinzufuegen("Klicks", SpurArt::Audio);
            let mut a = AudioClip::neu(s.clone());
            a.quell_tempo = Some(120.0);
            a.modus = modus;
            a.ohne_kantenblende = true;
            a.flex = flex;
            a.flex_marker = marker.clone();
            let abb = a.flex_abbildung();
            t.clip_hinzufuegen("K", 2.0, 16.0, ClipInhalt::Audio(a));
            let n = sample(&p, 18.5);
            let mut ps = pruefstand(&d);
            starten(&mut ps, &p);
            let [l, _] = ps.rendern(n, 512);
            let mut max = 0.0f64;
            for &q in &stellen {
                // Stelle im Clipinhalt → Schlag (2 Schläge je Sekunde bei 120) → Sample der Karte
                let schlag = 2.0 + abb.ziel(q) * 2.0;
                let soll = p.zeitkarte().sekunde(schlag) * SR as f64;
                let ist = spitze(&l, soll, 0.012);
                let ms = (ist - soll) * 1000.0 / SR as f64;
                assert!(ms.abs() <= grenze_ms, "{modus:?}, Flex {flex}: Klick bei {q} s (Schlag {schlag:.3}) liegt {ms:.2} ms daneben");
                max = max.max(ms.abs());
            }
            eprintln!("{modus:?}, Flex {flex}: größte Abweichung {max:.2} ms");
            // Der Tempowechsel wirkt: ohne Karte läge der letzte Klick weit daneben
            let ohne = 2.0 * 0.5 + stellen[31];
            assert!((p.zeitkarte().sekunde(2.0 + stellen[31] * 2.0) - ohne).abs() > 0.2);
        }
    }
}

/// Loop über einen Tempowechsel: Jeder Durchgang beginnt an seinem Schlag, auch der, in dem
/// das Tempo wechselt, und die danach laufen im neuen Tempo.
#[cfg(feature = "stretch")]
#[test]
fn loop_ueber_einen_tempowechsel() {
    let d = ordner("tempo-loop");
    // 1 s = 2 Schläge bei 120; Klicks bei Schlag 0,1 und 1,1 des Durchgangs
    let s = wav(&d, "loop.wav", &klicks(&[0.05, 0.55], 1.0), SR);
    let mut p = Projekt::neu("Loop", 120.0);
    p.tempo_punkte = vec![tp(5.0, 80.0, false)];
    let t = p.spur_hinzufuegen("Loop", SpurArt::Audio);
    let mut a = AudioClip::neu(s);
    a.quell_tempo = Some(120.0);
    a.ohne_kantenblende = true;
    t.clip_hinzufuegen("L", 0.0, 12.0, ClipInhalt::Audio(a)).schleife = Some(Schleife { laenge: 2.0, versatz: 0.0 });
    let n = sample(&p, 12.5);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let [l, _] = ps.rendern(n, 480);
    let mut max = 0.0f64;
    for durchgang in 0..6 {
        for im_durchgang in [0.1, 1.1] {
            let schlag = durchgang as f64 * 2.0 + im_durchgang;
            let soll = p.zeitkarte().sekunde(schlag) * SR as f64;
            let ms = (spitze(&l, soll, 0.012) - soll) * 1000.0 / SR as f64;
            assert!(ms.abs() <= 2.0, "Durchgang {durchgang}, Schlag {schlag}: {ms:.2} ms daneben");
            max = max.max(ms.abs());
        }
    }
    eprintln!("Loop über den Wechsel: größte Abweichung {max:.2} ms");
    // genau 12 Klicks, keiner doppelt an einer Naht
    let laut = l.iter().filter(|x| x.abs() > 0.2).count();
    assert!(laut >= 12, "nur {laut} Klick-Samples");
    assert!(stuecke(&l, 2000).len() == 12, "{} Klicks statt 12", stuecke(&l, 2000).len());
}

fn lesen(pfad: &Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(Result::unwrap).collect()
}

/// Projekt mit allem, was an der Karte hängt: Noten durch ein Instrument, gedehnter Clip über
/// Sprung und Rampe, Clip in Echtzeit, Taktartwechsel.
fn mischprojekt(d: &Path) -> Projekt {
    let stellen: Vec<f64> = (0..16).map(|k| k as f64 * 0.25 + 0.05).collect();
    let s = wav(d, "klicks.wav", &klicks(&stellen, 4.0), SR);
    let dc = wav(d, "dc.wav", &gleich(0.2, 0.1, 3.0), SR);
    let mut p = noten_projekt(&[(0.0, 0.5, 60), (1.5, 0.5, 64), (3.25, 1.0, 67), (6.0, 0.75, 72), (9.5, 0.5, 60)]);
    p.tempo_punkte = karte();
    p.taktwechsel = vec![Taktwechsel { takt: 2, zaehler: 7, nenner: 8 }];
    let t = p.spur_hinzufuegen("Klicks", SpurArt::Audio);
    let mut a = AudioClip::neu(s);
    a.quell_tempo = Some(120.0);
    a.einblenden = 0.5;
    t.clip_hinzufuegen("K", 1.0, 8.0, ClipInhalt::Audio(a));
    let t = p.spur_hinzufuegen("Echtzeit", SpurArt::Audio);
    audio_clip(t, dc, 4.5, 4.0);
    p
}

/// Wiedergabe gegen WAV-Export, und Speichern → Neu-Laden → gleiches Ergebnis.
#[test]
fn export_wie_wiedergabe_und_nach_neu_laden() {
    let d = ordner("tempo-export");
    let p = mischprojekt(&d);
    let ende = p.ende();
    assert_eq!(ende, 64.0, "MIDI-Clip bis Schlag 64");
    // Export bis Schlag 11
    let n = sample(&p, 11.0);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let [l, r] = ps.rendern(n, 1024);
    assert!(l.iter().any(|x| x.abs() > 0.05));
    let ziel = d.join("mix.wav");
    let e = Export { ziel: ziel.clone(), bereich: Some((0.0, 11.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    let v = lesen(&ziel);
    assert_eq!(v.len(), 2 * n, "Länge des Exports folgt der Tempo-Karte");
    for i in 0..n {
        assert_eq!((v[2 * i], v[2 * i + 1]), (l[i], r[i]), "Sample {i}");
    }
    // Bereich mitten im Song, über Rampe und Sprung
    let (a, b) = (3.0, 9.5);
    let ziel = d.join("bereich.wav");
    let e = Export { ziel: ziel.clone(), bereich: Some((a, b)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    let w = lesen(&ziel);
    assert_eq!(w.len(), 2 * (sample(&p, b) - sample(&p, a)));
    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(Duration::from_secs(30)).unwrap();
    ps.befehl(Befehl::Springen(a));
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let [bl, br] = ps.rendern(w.len() / 2, 1024);
    for i in 0..w.len() / 2 {
        assert_eq!((w[2 * i], w[2 * i + 1]), (bl[i], br[i]), "Bereich, Sample {i}");
    }
    // Speichern → Neu-Laden: dasselbe Projekt aus seinem JSON klingt bitgleich
    let json = p.als_json();
    assert!(json.contains("tempo_punkte") && json.contains("taktwechsel"));
    let q = Projekt::aus_json(&json).unwrap();
    assert_eq!(q, p);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &q);
    let [l2, r2] = ps.rendern(n, 333);
    assert_eq!(l2, l, "nach dem Neu-Laden gleich (auch bei anderer Blockgröße)");
    assert_eq!(r2, r);
}

/// Die Karte ändert sich während der Wiedergabe: Die Position bleibt am selben Schlag, danach
/// läuft es im neuen Tempo weiter.
#[test]
fn karte_aendern_im_lauf() {
    let d = ordner("tempo-lauf");
    let s = wav(&d, "dc.wav", &gleich(0.5, 0.5, 4.0), SR);
    let mut p = Projekt::neu("Lauf", 120.0);
    let t = p.spur_hinzufuegen("A", SpurArt::Audio);
    let id = audio_clip(t, s, 4.0, 1.0);
    if let ClipInhalt::Audio(a) = &mut t.clips.iter_mut().find(|c| c.id == id).unwrap().inhalt {
        a.ohne_kantenblende = true;
    }
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let [l, _] = ps.rendern(48000, 500); // bis Schlag 2
    assert!(l.iter().all(|x| *x == 0.0));
    assert!((ps.status().position - 2.0).abs() < 1e-9);
    // Tempopunkt vor der Position: ab Schlag 1 gilt 60 BPM
    p.tempo_punkte = vec![tp(1.0, 60.0, false)];
    ps.projekt(&p);
    ps.pflegen();
    let [l, _] = ps.rendern(3 * 48000 + 24000, 500);
    assert!((ps.status().position - 5.5).abs() < 1e-4, "Position {}", ps.status().position);
    // Clip ab Schlag 4: zwei Schläge später bei 48000 Samples je Schlag, ein Schlag lang
    let ist = stuecke(&l, 1);
    assert_eq!(ist.len(), 1);
    assert!((ist[0].0 as i64 - 96000).abs() <= 1 && (ist[0].1 as i64 - 144000).abs() <= 1, "{ist:?}");
}
