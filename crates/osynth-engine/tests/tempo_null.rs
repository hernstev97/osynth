//! Null-Test für die Tempo-Karte (OSY-23): Ein Projekt **ohne** Tempo- und Taktartwechsel
//! klingt bitgleich wie vor dem Umbau der Zeitachse. Die Prüfsummen unten stammen aus einem
//! Lauf genau dieser Datei auf dem Stand vor OSY-23 (Commit 4789cf6, Anfang von
//! `feat/osy-23-tempo`, dazu nur das Test-Instrument „Ton“ im Test-Plugin).
//!
//! Das Projekt deckt ab, was an der Zeitachse hängt: Audioclips mit und ohne „folgt Tempo“
//! (gedehnt in beiden Modi), Versatz, Blenden, Kantenblende, Überblendung zweier Clips, Loop,
//! „Wiederholen“, Noten durch ein Instrument (eigener Plugin-Prozess), Cycle, Metronom mit
//! 6/8-Betonung, Export des ganzen Projekts und eines Bereichs.
mod hilfe;
use hilfe::*;
use osynth_engine::{Befehl, Engine, Export, PruefOptionen, Pruefstand};
use osynth_modell::*;
use std::path::{Path, PathBuf};
use std::time::Duration;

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

/// Prüfsumme (FNV-1a über die Bits).
fn pruefsumme(teile: &[&[f32]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for x in teile.iter().flat_map(|t| t.iter()) {
        for b in x.to_bits().to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

fn rauschen(n: usize, saat: u32, pegel: f32) -> Vec<f32> {
    let mut z = saat;
    (0..n)
        .map(|_| {
            z = z.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((z >> 9) as f32 / (1u32 << 23) as f32 - 1.0) * pegel
        })
        .collect()
}

/// Ton mit ein paar Anschlägen: etwas, an dem die Dehnung arbeiten muss.
fn klang(sek: f64, hz: f64) -> Vec<f32> {
    let n = (sek * SR as f64) as usize;
    (0..n)
        .map(|i| {
            let t = i as f64 / SR as f64;
            let h = (-(t % 0.25) / 0.06).exp();
            ((std::f64::consts::TAU * hz * t).sin() * h * 0.4) as f32
        })
        .collect()
}

fn projekt(d: &Path, tempo: f64, taktart: Taktart) -> Projekt {
    let n = SR as usize;
    let a = wav(d, "a.wav", &[rauschen(2 * n, 1, 0.3), rauschen(2 * n, 2, 0.3)], SR);
    let b = wav(d, "b.wav", &[klang(2.0, 220.0)], SR);
    let c = wav(d, "c.wav", &[klang(1.0, 330.0), klang(1.0, 331.0)], SR);
    let mut p = Projekt::neu("Null", tempo);
    p.taktart = taktart;
    // 1: läuft in Echtzeit, Versatz, Blenden, Pegel
    let t = p.spur_hinzufuegen("Echtzeit", SpurArt::Audio);
    let id = audio_clip(t, a.clone(), 0.5, 2.25);
    if let ClipInhalt::Audio(x) = &mut t.clips.iter_mut().find(|c| c.id == id).unwrap().inhalt {
        x.versatz_s = 0.123;
        x.einblenden = 0.3;
        x.ausblenden = 0.7;
        x.pegel_db = -4.0;
    }
    // zwei Clips mit Überblendung an der Grenze
    let id1 = audio_clip(t, a.clone(), 3.0, 1.0);
    let id2 = audio_clip(t, a.clone(), 4.0, 1.5);
    for c in t.clips.iter_mut() {
        if let ClipInhalt::Audio(x) = &mut c.inhalt {
            if c.id == id1 {
                x.ueber_ende = 0.2;
                x.ausblenden = 0.2;
            }
            if c.id == id2 {
                x.versatz_s = 0.5;
                x.ueber_anfang = 0.2;
                x.einblenden = 0.2;
            }
        }
    }
    // 2: folgt dem Tempo (Rhythmisch), als Loop mit Versatz im Durchgang
    let t = p.spur_hinzufuegen("Loop", SpurArt::Audio);
    let id = audio_clip(t, b.clone(), 1.0, 6.5);
    let cl = t.clips.iter_mut().find(|c| c.id == id).unwrap();
    cl.schleife = Some(Schleife { laenge: 2.0, versatz: 0.5 });
    if let ClipInhalt::Audio(x) = &mut cl.inhalt {
        x.quell_tempo = Some(120.0);
        x.modus = StretchModus::Rhythmisch;
        x.einblenden = 0.25;
    }
    t.kanal.pan = -0.4;
    // 3: folgt dem Tempo (Tonal, eine Terz höher), „Wiederholen“ über das Sample hinaus
    let t = p.spur_hinzufuegen("Tonal", SpurArt::Audio);
    let id = audio_clip(t, c.clone(), 0.0, 5.0);
    if let ClipInhalt::Audio(x) = &mut t.clips.iter_mut().find(|c| c.id == id).unwrap().inhalt {
        x.quell_tempo = Some(110.0);
        x.modus = StretchModus::Tonal;
        x.halbtoene = 3.0;
        x.wiederholen = true;
        x.ohne_kantenblende = true;
    }
    t.kanal.lautstaerke_db = -6.0;
    // 4: Noten durch ein Instrument, mit Loop
    let t = p.spur_hinzufuegen("Noten", SpurArt::Midi);
    let g = t.kanal.plugin_hinzufuegen(PluginFormat::Clap, &testplugin(), TON, "Ton");
    g.instrument = true;
    let noten = [(0.0, 0.4, 57u8), (1.0 / 3.0, 0.2, 64), (0.77, 0.6, 60), (1.5, 1.0, 67), (2.31, 0.11, 72)]
        .iter()
        .map(|&(start, laenge, tonhoehe)| Note { tonhoehe, start, laenge, anschlag: 96, kanal: 0, stumm: false })
        .collect();
    t.clip_hinzufuegen("M", 0.25, 7.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() })).schleife = Some(Schleife { laenge: 2.5, versatz: 0.0 });
    t.kanal.pan = 0.5;
    p.master.lautstaerke_db = -2.0;
    p
}

fn lesen(pfad: &Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(Result::unwrap).collect()
}

#[test]
fn ohne_tempowechsel_bitgleich() {
    let d = ordner("tempo-null");
    let mut summen = Vec::new();
    for (tempo, taktart) in [(100.0, Taktart { zaehler: 4, nenner: 4 }), (133.7, Taktart { zaehler: 6, nenner: 8 })] {
        let p = projekt(&d, tempo, taktart);
        // Wiedergabe mit Metronom, dann Cycle (Loop-Sprünge mitten im Block)
        let mut q = p.clone();
        q.metronom = osynth_modell::Metronom { an: true, pegel_db: -9.0, einzaehler_takte: 0 };
        let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d.clone())), PruefOptionen::default());
        ps.projekt(&q);
        ps.warten(Duration::from_secs(60)).unwrap();
        ps.befehl(Befehl::Abspielen);
        ps.pflegen();
        let [l, r] = ps.rendern(5 * SR as usize, 257);
        assert!(l.iter().any(|x| x.abs() > 0.01), "Projekt ist still");
        summen.push(pruefsumme(&[&l, &r]));
        q.loop_bereich = LoopBereich { an: true, start: 1.25, ende: 4.0 };
        q.metronom.an = false;
        ps.projekt(&q);
        ps.befehl(Befehl::Stop);
        ps.befehl(Befehl::Springen(1.25));
        ps.befehl(Befehl::Abspielen);
        ps.pflegen();
        let [l, r] = ps.rendern(4 * SR as usize, 1000);
        summen.push(pruefsumme(&[&l, &r]));
        // Export: ganzes Projekt und ein Bereich, der nicht bei 0 beginnt
        for (name, bereich) in [("ganz", None), ("bereich", Some((1.3, 6.1)))] {
            let ziel = d.join(format!("{name}-{tempo}.wav"));
            let e = Export { ziel: ziel.clone(), bereich, abtastrate: SR, bits: 32, ausklang_s: 0.25 };
            Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
            let v = lesen(&ziel);
            summen.push(v.len() as u64);
            summen.push(pruefsumme(&[&v]));
        }
    }
    eprintln!("Prüfsummen: {summen:#018x?}");
    assert_eq!(summen, REFERENZ, "Ohne Tempowechsel klingt das Projekt anders als vor OSY-23");
}

/// Prüfsummen des Stands vor OSY-23 (4789cf6): je Tempo Wiedergabe, Cycle, Export ganz (Länge,
/// Summe), Export Bereich (Länge, Summe).
const REFERENZ: [u64; 12] = [
    0xa40147dc71bc1855,
    0x906f5f07d8a7d9d1,
    0x000000000006f540,
    0xe29237dc1907c04c,
    0x00000000000495c0,
    0x062d8d119451a6ab,
    0x3c0d9cf4578fadaf,
    0x978a86832f6eb74e,
    0x0000000000054be8,
    0x981b4b5c5e7e8618,
    0x0000000000038588,
    0xbc780f2c30b564d6,
];
