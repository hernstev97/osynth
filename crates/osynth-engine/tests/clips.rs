//! Clip-Wiedergabe sample-genau: Lage, Versatz, Länge, Wiederholen, Pegel, Blenden, Tempo, Formate.
mod hilfe;
use hilfe::*;
use osynth_modell::*;
use std::process::Command;

const N: usize = 10000;

fn rampe() -> Vec<Vec<f32>> {
    let l: Vec<f32> = (0..N).map(|i| 0.1 + i as f32 / 20000.0).collect();
    let r: Vec<f32> = l.iter().map(|x| -x).collect();
    vec![l, r]
}

/// Projekt mit einem Clip rendern; `f` passt den Clip an.
fn spielen(f: impl Fn(&mut Clip, &mut AudioClip), tempo: f64, samples: usize, block: usize) -> [Vec<f32>; 2] {
    let d = ordner(&format!("clip-{}", block));
    let s = wav(&d, "rampe.wav", &rampe(), SR);
    let mut p = Projekt::neu("Clips", tempo);
    let t = p.spur_hinzufuegen("T", SpurArt::Audio);
    audio_clip(t, s, 1.0, 1.0);
    let c = &mut t.clips[0];
    let mut a = match &c.inhalt {
        ClipInhalt::Audio(a) => a.clone(),
        _ => unreachable!(),
    };
    // die genauen Vergleiche unten ohne Kantenblende; die prüft `kantenblende_2ms`
    a.ohne_kantenblende = true;
    f(c, &mut a);
    c.inhalt = ClipInhalt::Audio(a);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    ps.rendern(samples, block)
}

#[test]
fn lage_und_laenge_sample_genau() {
    let roh = rampe();
    for block in [100, 77, 4096] {
        // Clip bei Schlag 1 = Sample 24000, 1 Schlag lang, Sample 10000 lang
        let [l, r] = spielen(|_, _| {}, 120.0, 60000, block);
        assert!(l[..24000].iter().all(|&x| x == 0.0), "vor dem Clip still");
        for t in 0..N {
            assert_eq!(l[24000 + t], roh[0][t], "Block {block}, t {t}");
            assert_eq!(r[24000 + t], roh[1][t]);
        }
        assert!(l[24000 + N..].iter().all(|&x| x == 0.0), "nach dem Sample still");
    }
}

#[test]
fn versatz_wiederholen_pegel_blenden() {
    let roh = rampe();
    // Versatz 0,1 s = 4800 Samples
    let [l, _] = spielen(|_, a| a.versatz_s = 0.1, 120.0, 50000, 128);
    assert_eq!(l[24000], roh[0][4800]);
    assert_eq!(l[24000 + N - 4801], roh[0][N - 1]);
    assert_eq!(l[24000 + N - 4800], 0.0);
    // Wiederholen über die ganze Clip-Länge (24000 Samples)
    let [l, _] = spielen(|_, a| a.wiederholen = true, 120.0, 50000, 128);
    for t in [0, 9999, 10000, 15000, 23999] {
        assert_eq!(l[24000 + t], roh[0][t % N], "t {t}");
    }
    assert_eq!(l[48000], 0.0, "Clip endet nach einem Schlag");
    // Clip kürzer als das Sample: endet sample-genau
    let [l, _] = spielen(|c, _| c.laenge = 0.25, 120.0, 50000, 128);
    assert_eq!(l[24000 + 5999], roh[0][5999]);
    assert_eq!(l[30000], 0.0);
    // Pegel −6 dB
    let [l, _] = spielen(|_, a| a.pegel_db = -6.0, 120.0, 30000, 128);
    assert!((l[24100] - roh[0][100] * db(-6.0)).abs() < 1e-7);
    // Einblenden 0,25 Schläge (6000 Samples), Ausblenden 0,25 Schläge am Clip-Ende
    let [l, _] = spielen(
        |_, a| {
            a.einblenden = 0.25;
            a.ausblenden = 0.25;
            a.wiederholen = true;
        },
        120.0,
        50000,
        128,
    );
    assert_eq!(l[24000], 0.0);
    assert!((l[24000 + 3000] - roh[0][3000] * 0.5).abs() < 1e-6);
    assert!((l[24000 + 6000] - roh[0][6000]).abs() < 1e-7);
    assert!(l[47999].abs() < 1e-6, "Ende ausgeblendet");
    assert!((l[48000 - 3001] - roh[0][(24000 - 3001) % N] * 0.5).abs() < 1e-4);
}

#[test]
fn folgt_dem_projekttempo() {
    // Sample in 120 BPM, Projekt in 60 BPM: doppelt so lang (Zeitfaktor 2), Clip bei Schlag 1 = Sample 48000
    let [l, _] = spielen(
        |c, a| {
            a.quell_tempo = Some(120.0);
            c.laenge = 2.0;
        },
        60.0,
        120000,
        256,
    );
    assert!(l[..48000].iter().all(|&x| x == 0.0));
    let laut: Vec<usize> = (0..l.len()).filter(|&i| l[i].abs() > 0.01).collect();
    let (a, e) = (laut[0], *laut.last().unwrap());
    assert!((48000..48000 + 200).contains(&a), "Anfang {a}");
    let laenge = e - a + 1;
    assert!((laenge as f64 - 2.0 * N as f64).abs() < 0.02 * N as f64, "Länge {laenge}");
    // ohne Tempo-Angabe: Originalgeschwindigkeit
    let [l, _] = spielen(|c, _| c.laenge = 2.0, 60.0, 120000, 256);
    let laut = (0..l.len()).filter(|&i| l[i].abs() > 0.01).count();
    assert_eq!(laut, N);
}

#[test]
fn andere_abtastrate_wird_umgerechnet() {
    let d = ordner("rate");
    let n = 44100;
    let sinus: Vec<f32> = (0..n).map(|i| (std::f64::consts::TAU * 441.0 * i as f64 / 44100.0).sin() as f32 * 0.5).collect();
    let s = wav(&d, "441.wav", &[sinus.clone(), sinus], 44100);
    let mut p = Projekt::neu("Rate", 120.0);
    let t = p.spur_hinzufuegen("T", SpurArt::Audio);
    audio_clip(t, s, 0.0, 4.0);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let [l, _] = ps.rendern(60000, 512);
    // 1 s Original = 48000 Samples bei 48 kHz, Frequenz bleibt 441 Hz
    let laut = (0..l.len()).filter(|&i| l[i].abs() > 1e-3).max().unwrap();
    assert!((laut as i64 - 48000).abs() < 50, "Ende {laut}");
    for i in [1000usize, 20000, 40000] {
        let soll = (std::f64::consts::TAU * 441.0 * i as f64 / 48000.0).sin() as f32 * 0.5;
        assert!((l[i] - soll).abs() < 2e-3, "i {i}: {} statt {soll}", l[i]);
    }
}

/// FLAC, MP3 und OGG über symphonia; die Testdateien macht ffmpeg (fehlt es: überspringen).
#[test]
fn formate_flac_mp3_ogg_aiff() {
    if Command::new("ffmpeg").arg("-version").output().is_err() {
        eprintln!("ffmpeg fehlt, Test übersprungen");
        return;
    }
    let d = ordner("formate");
    let n = SR as usize;
    let sinus: Vec<f32> = (0..n).map(|i| (std::f64::consts::TAU * 480.0 * i as f64 / SR as f64).sin() as f32 * 0.5).collect();
    wav(&d, "quelle.wav", &[sinus.clone(), sinus.clone()], SR);
    for (endung, args) in [
        ("flac", vec!["-c:a", "flac"]),
        ("mp3", vec!["-c:a", "libmp3lame", "-b:a", "192k"]),
        ("ogg", vec!["-c:a", "libvorbis", "-q:a", "6"]),
        ("aiff", vec!["-c:a", "pcm_s16be"]),
    ] {
        let ziel = d.join(format!("test.{endung}"));
        let ok = Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-i"])
            .arg(d.join("quelle.wav"))
            .args(&args)
            .arg(&ziel)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            eprintln!("{endung}: ffmpeg kann es nicht erzeugen, übersprungen");
            continue;
        }
        let bytes = std::fs::read(&ziel).unwrap();
        let s = SampleVerweis { datei: format!("test.{endung}"), inhalt: Inhalt::von_bytes(&bytes), bytes: bytes.len() as u64 };
        let mut p = Projekt::neu("Formate", 120.0);
        let t = p.spur_hinzufuegen("T", SpurArt::Audio);
        audio_clip(t, s, 0.0, 4.0);
        let mut ps = pruefstand(&d);
        starten(&mut ps, &p);
        assert!(ps.ereignisse().iter().all(|e| !matches!(e, osynth_engine::Ereignis::Fehler(_))), "{endung}");
        let [l, _] = ps.rendern(n + 2000, 512);
        if endung == "aiff" || endung == "flac" {
            // verlustfrei: genau so lang wie das Original (symphonia zählt bei AIFF sonst 2 Frames mehr)
            let ende = (0..l.len()).rev().find(|&i| l[i].abs() > 1e-6).unwrap();
            assert!(ende < n && ende > n - 20, "{endung}: Ende {ende}");
        }
        let spitze = l[5000..40000].iter().fold(0f32, |a, x| a.max(x.abs()));
        assert!((spitze - 0.5).abs() < 0.03, "{endung}: Spitze {spitze}");
    }
}

#[test]
fn clip_verschieben_ohne_neuaufbau() {
    let d = ordner("verschieben");
    let s = wav(&d, "s.wav", &gleich(0.5, 0.5, 1.0), SR);
    let mut p = Projekt::neu("V", 120.0);
    let t = p.spur_hinzufuegen("T", SpurArt::Audio);
    audio_clip(t, s, 4.0, 1.0);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let [l, _] = ps.rendern(24000, 512);
    assert!(l.iter().all(|&x| x == 0.0));
    // Clip nach vorn auf Schlag 1,5 ziehen, während es spielt (Position jetzt Schlag 1)
    p.spuren[0].clips[0].position = 1.5;
    ps.projekt(&p);
    let [l, _] = ps.rendern(24000, 512);
    assert!(l[..12000].iter().all(|&x| x == 0.0));
    // nach der 2-ms-Kantenblende
    assert!(l[12000 + 96..].iter().all(|&x| x == 0.5));
}

#[test]
fn clip_aenderung_blendet_ueber() {
    let d = ordner("ueberblenden");
    let s = wav(&d, "s.wav", &gleich(0.5, 0.5, 4.0), SR);
    let mut p = Projekt::neu("X", 120.0);
    let t = p.spur_hinzufuegen("T", SpurArt::Audio);
    audio_clip(t, s, 0.0, 8.0);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    ps.rendern(1024, 256);
    // Clip-Pegel ändern: neue Clip-Liste, Übergang über einen Block statt Sprung
    if let ClipInhalt::Audio(a) = &mut p.spuren[0].clips[0].inhalt {
        a.pegel_db = -6.0;
    }
    ps.projekt(&p);
    let [l, _] = ps.rendern(512, 256);
    let ziel = 0.5 * db(-6.0);
    assert!((l[0] - (0.5 + (ziel - 0.5) / 256.0)).abs() < 1e-5, "{}", l[0]);
    let max_schritt = l.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
    assert!(max_schritt < 0.002, "Sprung {max_schritt}");
    assert!((l[300] - ziel).abs() < 1e-6);
}

#[test]
fn kantenblende_2ms() {
    let roh = rampe();
    // Clip ab Schlag 1, 0,25 Schläge (6000 Samples), mit Versatz: Kanten an Anfang und Ende
    let [l, _] = spielen(
        |c, a| {
            a.ohne_kantenblende = false;
            a.versatz_s = 0.01;
            c.laenge = 0.25;
        },
        120.0,
        40000,
        128,
    );
    let k = 96; // 2 ms bei 48 kHz
    let v = 480; // Versatz 10 ms
    assert_eq!(l[24000], 0.0);
    assert!((l[24000 + k / 2] - roh[0][v + k / 2] * 0.5).abs() < 1e-6);
    assert_eq!(l[24000 + k], roh[0][v + k]);
    assert_eq!(l[24000 + 3000], roh[0][v + 3000]);
    assert!(l[29999].abs() < 1e-6, "Ende ausgeblendet: {}", l[29999]);
    assert!((l[30000 - 1 - k / 2] - roh[0][v + 6000 - 1 - k / 2] * 0.5).abs() < 1e-6);
    // eigene Blende geht vor
    let [l, _] = spielen(
        |c, a| {
            a.ohne_kantenblende = false;
            a.einblenden = 0.25;
            c.laenge = 1.0;
        },
        120.0,
        40000,
        128,
    );
    assert!((l[24000 + 3000] - roh[0][3000] * 0.5).abs() < 1e-6, "{} {}", l[24000 + 3000], roh[0][3000] * 0.5);
}

#[test]
fn tempowechsel_ohne_loch() {
    let d = ordner("tempo-loch");
    let n = SR as usize * 4;
    let sinus: Vec<f32> = (0..n).map(|i| (std::f64::consts::TAU * 330.0 * i as f64 / SR as f64).sin() as f32 * 0.3).collect();
    let s = wav(&d, "ton.wav", &[sinus.clone(), sinus], SR);
    let mut p = Projekt::neu("Tempo", 120.0);
    let t = p.spur_hinzufuegen("T", SpurArt::Audio);
    let mut a = AudioClip::neu(s);
    a.quell_tempo = Some(120.0);
    a.modus = StretchModus::Tonal;
    a.wiederholen = true;
    t.clip_hinzufuegen("Loop", 0.0, 64.0, ClipInhalt::Audio(a));
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    ps.rendern(4800, 256);
    // Tempo ändern: neue Fassung rendert im Hintergrund, die alte spielt ohne Loch weiter
    for tempo in [100.0, 90.0, 130.0] {
        p.tempo = tempo;
        ps.projekt(&p);
        for b in 0..40 {
            let [l, _] = ps.rendern(256, 256);
            let rms = (l.iter().map(|x| x * x).sum::<f32>() / 256.0).sqrt();
            assert!(rms > 0.1, "Tempo {tempo}, Block {b}: RMS {rms}");
            ps.pflegen();
        }
        ps.warten(std::time::Duration::from_secs(30)).unwrap();
    }
}

/// OSY-11: Loop eines Audioclips. Der Durchgang wiederholt nur den Inhalt des Clips (ab dem
/// Versatz im Sample), sample-genau auf dem Schlagraster, auch wenn die Grenze mitten im
/// Block liegt.
#[test]
fn audio_loop_wiederholt_den_durchgang() {
    let roh = rampe();
    for block in [128, 77, 4096] {
        // Durchgang 0,125 Schläge = 3000 Samples, Clip 0,5 Schläge = 4 Durchgänge
        let [l, _] = spielen(
            |c, a| {
                a.versatz_s = 0.01; // 480 Samples ins Sample hinein
                c.laenge = 0.5;
                c.schleife = Some(Schleife { laenge: 0.125, versatz: 0.0 });
            },
            120.0,
            40000,
            block,
        );
        for t in [0usize, 1, 2999, 3000, 3001, 5999, 6000, 9000, 11999] {
            assert_eq!(l[24000 + t], roh[0][480 + t % 3000], "Block {block}, t {t}");
        }
        assert_eq!(l[36000], 0.0, "Clip endet nach 0,5 Schlägen");
    }
    // Clip beginnt mitten im Durchgang (z. B. nach Teilen): Inhalt bleibt auf dem Raster
    let [l, _] = spielen(
        |c, _| {
            c.laenge = 0.5;
            c.schleife = Some(Schleife { laenge: 0.125, versatz: 0.0625 }); // 1500 Samples
        },
        120.0,
        40000,
        100,
    );
    assert_eq!(l[24000], roh[0][1500]);
    assert_eq!(l[24000 + 1499], roh[0][2999]);
    assert_eq!(l[24000 + 1500], roh[0][0], "neuer Durchgang");
    assert_eq!(l[24000 + 4500], roh[0][0]);
    // Durchgang länger als das Sample: Rest still, der nächste Durchgang spielt wieder
    let [l, _] = spielen(
        |c, _| {
            c.laenge = 1.0;
            c.schleife = Some(Schleife { laenge: 0.5, versatz: 0.0 }); // 12000 Samples, Sample 10000
        },
        120.0,
        50000,
        128,
    );
    assert_eq!(l[24000 + 9999], roh[0][9999]);
    assert!(l[24000 + 10000..24000 + 12000].iter().all(|&x| x == 0.0));
    assert_eq!(l[24000 + 12000], roh[0][0]);
    assert_eq!(l[24000 + 12000 + 9999], roh[0][9999]);
}

/// Blenden gelten für den ganzen Clip mit allen Durchgängen (Anfang des ersten, Ende des letzten).
#[test]
fn audio_loop_mit_blenden_und_pegel() {
    let roh = rampe();
    let [l, _] = spielen(
        |c, a| {
            c.laenge = 1.0;
            c.schleife = Some(Schleife { laenge: 0.25, versatz: 0.0 }); // 6000 Samples
            a.einblenden = 0.125;
            a.ausblenden = 0.125;
            a.pegel_db = -6.0;
        },
        120.0,
        50000,
        256,
    );
    let g = db(-6.0);
    assert_eq!(l[24000], 0.0);
    assert!((l[24000 + 1500] - roh[0][1500] * g * 0.5).abs() < 1e-6, "Mitte der Einblende");
    assert!((l[24000 + 6000 + 100] - roh[0][100] * g).abs() < 1e-6, "zweiter Durchgang ohne Blende");
    assert!((l[24000 + 12000 + 100] - roh[0][100] * g).abs() < 1e-6, "dritter Durchgang ohne Blende");
    assert!(l[47999].abs() < 1e-5, "Ende ausgeblendet");
}
