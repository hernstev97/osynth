//! Varispeed (OSY-22) durch die ganze Engine, offline: Dauer und Tonhöhe nachgemessen in allen
//! drei Modi, für Audioclips (mit und ohne „folgt Tempo“) und ein Plugin-Instrument im eigenen
//! Prozess; Export wie Wiedergabe; ohne Reservierung im Audio-Thread.
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Befehl, Engine, Export};
use osynth_modell::*;
use std::path::{Path, PathBuf};

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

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

fn sinus(hz: f64, sek: f64) -> Vec<f32> {
    (0..(sek * SR as f64) as usize).map(|i| (std::f64::consts::TAU * hz * i as f64 / SR as f64).sin() as f32 * 0.4).collect()
}

/// Drei Spuren, je hart links, hart rechts und Mitte auseinanderzuhalten wäre unnötig: Jede
/// Spur klingt in ihrem eigenen Zeitfenster.
/// * Schlag 0–2: Instrument, Note A (440 Hz)
/// * Schlag 4–6: Audioclip 1000 Hz, folgt dem Tempo (Original 120 BPM)
/// * Schlag 8–10: Audioclip 1500 Hz, läuft in Echtzeit
fn projekt(d: &Path, v: Varispeed) -> Projekt {
    let ton = wav(d, "ton1000.wav", &[sinus(1000.0, 4.0)], SR);
    let frei = wav(d, "ton1500.wav", &[sinus(1500.0, 4.0)], SR);
    let mut p = Projekt::neu("Varispeed", 120.0);
    p.varispeed = v;
    let t = p.spur_hinzufuegen("M", SpurArt::Midi);
    let g = t.kanal.plugin_hinzufuegen(PluginFormat::Clap, &testplugin(), TON, "Ton");
    g.instrument = true;
    let noten = vec![Note { tonhoehe: 69, start: 0.0, laenge: 2.0, anschlag: 127, kanal: 0, stumm: false }];
    t.clip_hinzufuegen("M", 0.0, 4.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
    let t = p.spur_hinzufuegen("Folgt", SpurArt::Audio);
    let mut a = AudioClip::neu(ton);
    a.quell_tempo = Some(120.0);
    a.modus = StretchModus::Tonal;
    a.ohne_kantenblende = true;
    t.clip_hinzufuegen("A", 4.0, 2.0, ClipInhalt::Audio(a));
    let t = p.spur_hinzufuegen("Echtzeit", SpurArt::Audio);
    let mut a = AudioClip::neu(frei);
    a.modus = StretchModus::Tonal;
    a.ohne_kantenblende = true;
    t.clip_hinzufuegen("B", 8.0, 2.0, ClipInhalt::Audio(a));
    p
}

/// Frequenz aus den Nulldurchgängen (aufwärts) im Fenster.
fn frequenz(x: &[f32]) -> f64 {
    let mut erste = None;
    let mut letzte = 0.0;
    let mut n = 0usize;
    for i in 1..x.len() {
        if x[i - 1] <= 0.0 && x[i] > 0.0 {
            let t = (i - 1) as f64 + (-x[i - 1] / (x[i] - x[i - 1])) as f64;
            if erste.is_none() {
                erste = Some(t);
            } else {
                n += 1;
            }
            letzte = t;
        }
    }
    match erste {
        Some(e) if n > 0 => n as f64 * SR as f64 / (letzte - e),
        _ => 0.0,
    }
}

/// Anfang und Ende des Tons im Fenster `[von, bis)` Sekunden (Schwelle 5 % der Spitze).
fn grenzen(x: &[f32], von: f64, bis: f64) -> (f64, f64) {
    let (a, e) = ((von * SR as f64) as usize, ((bis * SR as f64) as usize).min(x.len()));
    let spitze = x[a..e].iter().fold(0f32, |m, v| m.max(v.abs()));
    let laut = |v: &f32| v.abs() > 0.05 * spitze.max(1e-6);
    let anfang = x[a..e].iter().position(laut).map(|i| a + i).unwrap_or(a);
    let ende = x[a..e].iter().rposition(laut).map(|i| a + i + 1).unwrap_or(a);
    (anfang as f64 / SR as f64, ende as f64 / SR as f64)
}

fn rendern(d: &Path, p: &Projekt, sek: f64) -> Vec<f32> {
    let mut ps = pruefstand(d);
    ps.projekt(p);
    ps.warten(std::time::Duration::from_secs(60)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let [l, _] = ps.rendern((sek * SR as f64) as usize, 512);
    l
}

/// Erwartung je Modus: (Tonhöhe Instrument, Tonhöhe „folgt“, Tonhöhe Echtzeit) als Faktor.
fn pruefen(d: &Path, modus: VarispeedModus, prozent: f64, tonhoehe: (f64, f64, f64)) {
    let v = Varispeed { an: true, modus, prozent, ..Default::default() };
    let f = v.faktor();
    let p = projekt(d, v);
    let aus = rendern(d, &p, 5.5 / f + 0.3);
    // Dauer: alles liegt bei 1/Faktor der Zeit. Bei 120 BPM ist ein Schlag 0,5 s.
    for (name, a, e, hz, tol_hz) in [("Instrument", 0.0, 2.0, 440.0 * tonhoehe.0, 0.5), ("folgt Tempo", 4.0, 6.0, 1000.0 * tonhoehe.1, 4.0), ("Echtzeit", 8.0, 10.0, 1500.0 * tonhoehe.2, 6.0)] {
        let (soll_a, soll_e) = (a * 0.5 / f, e * 0.5 / f);
        let (ist_a, ist_e) = grenzen(&aus, (soll_a - 0.2).max(0.0), soll_e + 0.2);
        assert!((ist_a - soll_a).abs() < 0.012, "{modus:?} {prozent} %: {name} beginnt bei {ist_a:.4} s statt {soll_a:.4} s");
        assert!((ist_e - soll_e).abs() < 0.012, "{modus:?} {prozent} %: {name} endet bei {ist_e:.4} s statt {soll_e:.4} s");
        // Tonhöhe in der Mitte des Tons
        let (ma, me) = (((soll_a + 0.15 / f) * SR as f64) as usize, ((soll_e - 0.15 / f) * SR as f64) as usize);
        let ist = frequenz(&aus[ma..me]);
        assert!((ist - hz).abs() < tol_hz, "{modus:?} {prozent} %: {name} klingt mit {ist:.2} Hz statt {hz:.2} Hz");
        eprintln!("{modus:?} {prozent:+} %: {name} {ist_a:.3}–{ist_e:.3} s, {ist:.2} Hz (Soll {hz:.2})");
    }
}

#[test]
fn nur_geschwindigkeit() {
    let d = ordner("varispeed-tempo");
    // Tempo ändert sich, Tonhöhe bleibt: auch der Clip ohne „folgt Tempo“ wird gedehnt
    pruefen(&d, VarispeedModus::NurGeschwindigkeit, 25.0, (1.0, 1.0, 1.0));
    pruefen(&d, VarispeedModus::NurGeschwindigkeit, -20.0, (1.0, 1.0, 1.0));
}

#[test]
fn bandmaschine() {
    let d = ordner("varispeed-band");
    // alles läuft schneller und klingt entsprechend höher, auch das Plugin-Instrument
    pruefen(&d, VarispeedModus::Band, 25.0, (1.25, 1.25, 1.25));
    pruefen(&d, VarispeedModus::Band, -50.0, (0.5, 0.5, 0.5));
    pruefen(&d, VarispeedModus::Band, 100.0, (2.0, 2.0, 2.0));
    // ein Halbton tiefer
    let halbton = (2f64.powf(-1.0 / 12.0) - 1.0) * 100.0;
    pruefen(&d, VarispeedModus::Band, halbton, (2f64.powf(-1.0 / 12.0), 2f64.powf(-1.0 / 12.0), 2f64.powf(-1.0 / 12.0)));
}

#[test]
fn varispeed_und_midi() {
    let d = ordner("varispeed-midi");
    // Audio wie ein Band; die Note springt um ganze Halbtöne: +25 % sind 3,86, also 4 Halbtöne
    pruefen(&d, VarispeedModus::BandUndMidi, 25.0, (2f64.powf(4.0 / 12.0), 1.25, 1.25));
    pruefen(&d, VarispeedModus::BandUndMidi, -10.0, (2f64.powf(-2.0 / 12.0), 0.9, 0.9));
}

/// Aus oder 0 %: bitgleich wie ohne Varispeed.
#[test]
fn aus_ist_bitgleich() {
    let d = ordner("varispeed-aus");
    let ohne = rendern(&d, &projekt(&d, Varispeed::default()), 5.8);
    for v in [
        Varispeed { an: false, modus: VarispeedModus::Band, prozent: 30.0, ..Default::default() },
        Varispeed { an: true, modus: VarispeedModus::Band, prozent: 0.0, ..Default::default() },
        Varispeed { an: true, modus: VarispeedModus::BandUndMidi, prozent: 0.0, ..Default::default() },
    ] {
        assert_eq!(rendern(&d, &projekt(&d, v), 5.8), ohne, "{v:?}");
    }
}

/// Export berücksichtigt Varispeed wie die Wiedergabe: gleiche Länge (÷ Faktor), gleiche Samples.
#[test]
fn export_wie_wiedergabe() {
    let d = ordner("varispeed-export");
    for modus in VarispeedModus::ALLE {
        let v = Varispeed { an: true, modus, prozent: 25.0, ..Default::default() };
        let p = projekt(&d, v);
        // Projekt bis Schlag 10 = 5 s, mit +25 % also 4 s
        let ziel = d.join(format!("{modus:?}.wav"));
        let e = Export { ziel: ziel.clone(), bereich: Some((0.0, 10.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
        Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
        let w: Vec<f32> = hound::WavReader::open(&ziel).unwrap().samples::<f32>().map(Result::unwrap).collect();
        assert_eq!(w.len() / 2, 4 * SR as usize, "{modus:?}: Länge des Exports");
        let aus = rendern(&d, &p, 4.0);
        // Der Export rechnet in Blöcken zu 1024, der Lauf oben zu 512. Als Bandmaschine hängt
        // die Einteilung des Kerns an der Blockgröße (Rundung der Stückelung): hörbar gleich,
        // nicht bitgleich; die beiden anderen Modi sind es.
        let mut max = 0f32;
        for i in 0..aus.len() {
            max = max.max((w[2 * i] - aus[i]).abs());
        }
        match modus {
            VarispeedModus::Band => assert!(max < 2e-3, "{modus:?}: Abweichung {max}"),
            _ => assert_eq!(max, 0.0, "{modus:?}"),
        }
    }
}

/// Umschalten, Werte ändern und Abspielen in allen Modi: keine Reservierung im Audio-Thread.
#[test]
fn varispeed_reserviert_nichts() {
    let d = ordner("varispeed-echtzeit");
    let mut p = projekt(&d, Varispeed::default());
    p.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 10.0 };
    p.metronom.an = true;
    let mut ps = pruefstand_mit_klick(&d);
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(60)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    let ein = vec![0.01f32; 256];
    let vorher = violation_count();
    let mut laut = false;
    for b in 0..3600usize {
        if b % 300 == 0 {
            // außerhalb des Audio-Threads: Modus und Wert wechseln, aus und wieder an
            let k = b / 300;
            p.varispeed = Varispeed { an: k % 4 != 3, modus: VarispeedModus::ALLE[k % 3], prozent: [-50.0, -12.0, 6.0, 33.0, 100.0][k % 5], ..Default::default() };
            ps.projekt(&p);
            ps.warten(std::time::Duration::from_secs(60)).unwrap();
        }
        ps.pflegen();
        assert_no_alloc(|| ps.block_mit(&[&ein, &ein], &[], &mut l, &mut r));
        assert!(l.iter().chain(r.iter()).all(|x| x.is_finite()));
        laut |= l.iter().any(|x| x.abs() > 0.05);
    }
    assert!(laut, "es klingt etwas");
    assert_eq!(violation_count() - vorher, 0, "Reservierungen im Audio-Kern mit Varispeed");
}
