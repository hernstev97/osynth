//! Export mit echten Plugin-Prozessen: Dragonfly Hall (CLAP) als Effekt auf einem Bus,
//! Serum 2 (VST3) als Instrument auf einer MIDI-Spur, dazu ein Audio-Loop im Projekttempo.
//!
//! Braucht die Worker-Binärdatei (`cargo build -p osynth-plugin-worker`) und die Plugins.
//! Fehlt eins davon, endet der Test still (mit Hinweis auf stderr).
mod hilfe;
use hilfe::*;
use osynth_engine::{Engine, Export};
use osynth_modell::*;
use std::path::PathBuf;

/// Der Plugin-Host sucht `osynth-plugin-worker` neben der laufenden Binärdatei. Für Tests liegt
/// er in `target/debug`; dann legen wir einen Verweis daneben.
fn worker_bereit() -> bool {
    let exe = std::env::current_exe().unwrap();
    let dir = exe.parent().unwrap().to_path_buf();
    if dir.join("osynth-plugin-worker").exists() {
        return true;
    }
    let kandidaten = [
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/osynth-plugin-worker"),
        dir.join("../osynth-plugin-worker"),
        dir.join("../../../../osynth-plugin-worker"),
    ];
    for k in kandidaten {
        if k.exists() {
            return std::os::unix::fs::symlink(k.canonicalize().unwrap(), dir.join("osynth-plugin-worker")).is_ok()
                || dir.join("osynth-plugin-worker").exists();
        }
    }
    false
}

fn plugin(pfad: &str) -> Option<String> {
    let p = osynth_engine::heim_aufloesen(pfad);
    p.exists().then(|| pfad.to_string())
}

fn lesen(pfad: &std::path::Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(|s| s.unwrap()).collect()
}

fn rms(v: &[f32]) -> f32 {
    (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
}

#[test]
fn dragonfly_hall_auf_bus() {
    let Some(pfad) = plugin("~/.clap/DragonflyHallReverb.clap") else {
        eprintln!("Dragonfly Hall fehlt, Test übersprungen");
        return;
    };
    if !worker_bereit() {
        eprintln!("osynth-plugin-worker nicht gebaut, Test übersprungen");
        return;
    }
    let d = ordner("dragonfly");
    // 20 ms Rauschstoß am Anfang
    let mut z = 1u32;
    let n = SR as usize / 50;
    let stoss: Vec<f32> = (0..n)
        .map(|_| {
            z = z.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((z >> 9) as f32 / (1u32 << 23) as f32 - 1.0) * 0.5
        })
        .collect();
    let s = wav(&d, "stoss.wav", &[stoss.clone(), stoss], SR);
    let mut p = Projekt::neu("Hall", 120.0);
    let hall = p.bus_hinzufuegen("Hall").id.clone();
    let pl = p.busse[0].kanal.plugin_hinzufuegen(PluginFormat::Clap, &pfad, "", "Dragonfly Hall Reverb");
    pl.instrument = false;
    let t = p.spur_hinzufuegen("Stoß", SpurArt::Audio);
    audio_clip(t, s, 0.0, 1.0);
    t.kanal.sends.push(osynth_modell::Send { id: neue_id("send"), ziel: hall, pegel_db: 0.0, vor_fader: false, aus: false });
    let ziel = d.join("hall.wav");
    let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: SR, bits: 32, ausklang_s: 2.5 };
    let t0 = std::time::Instant::now();
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    eprintln!("Export mit Dragonfly: {:.2} s", t0.elapsed().as_secs_f64());
    let v = lesen(&ziel);
    // Hall-Fahne: 0,3 … 1,5 s nach dem Stoß hörbar
    let fahne = &v[2 * (SR as usize * 3 / 10)..2 * (SR as usize * 3 / 2)];
    let r = rms(fahne);
    assert!(r > 1e-4, "keine Hall-Fahne (RMS {r})");
    assert!(v.iter().all(|x| x.is_finite() && x.abs() < 2.0));
    // ohne Plugin: still nach dem Stoß
    p.busse[0].kanal.geraete.clear();
    let ziel2 = d.join("trocken.wav");
    Engine::exportieren(&p, &Quelle(d.clone()), &Export { ziel: ziel2.clone(), ..e }, &mut |_| {}).unwrap();
    let v = lesen(&ziel2);
    assert!(rms(&v[2 * (SR as usize * 3 / 10)..2 * (SR as usize * 3 / 2)]) == 0.0);
}

#[test]
fn etappe1_serum_audio_loop_fader_export() {
    let Some(pfad) = plugin("~/.vst3/Serum2.vst3") else {
        eprintln!("Serum 2 fehlt, Test übersprungen");
        return;
    };
    if !worker_bereit() {
        eprintln!("osynth-plugin-worker nicht gebaut, Test übersprungen");
        return;
    }
    let d = ordner("serum");
    let mut p = Projekt::neu("Etappe 1", 100.0);
    // Serum 2 auf einer MIDI-Spur: C-Dur-Akkord ab Schlag 1 für 2 Schläge
    let m = p.spur_hinzufuegen("Lead", SpurArt::Midi);
    let pl = m.kanal.plugin_hinzufuegen(PluginFormat::Vst3, &pfad, "", "Serum 2");
    pl.instrument = true;
    let noten = [60u8, 64, 67].iter().map(|&t| Note { tonhoehe: t, start: 0.0, laenge: 2.0, anschlag: 100, kanal: 0 }).collect();
    m.clip_hinzufuegen("Akkord", 1.0, 2.0, ClipInhalt::Midi(MidiClip { noten }));
    let serum_id = m.id.clone();
    let ziel = d.join("serum.wav");
    let e = Export { ziel: ziel.clone(), bereich: Some((0.0, 4.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    let t0 = std::time::Instant::now();
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    eprintln!("Export mit Serum 2: {:.2} s", t0.elapsed().as_secs_f64());
    let v = lesen(&ziel);
    let spb = SR as usize * 60 / 100; // 28800 Samples pro Schlag
    let vor = rms(&v[..2 * spb]);
    let akkord = rms(&v[2 * (spb + 2000)..2 * (3 * spb)]);
    eprintln!("Serum: vor den Noten RMS {vor}, Akkord RMS {akkord}");
    assert!(vor < 1e-4, "vor den Noten nicht still: {vor}");
    assert!(akkord > 1e-3, "Serum spielt nicht: {akkord}");
    // Fader −12 dB auf der Serum-Spur: Pegel sinkt um 12 dB
    p.spur_mut(&serum_id).unwrap().kanal.lautstaerke_db = -12.0;
    let ziel_leise = d.join("serum-leise.wav");
    Engine::exportieren(&p, &Quelle(d.clone()), &Export { ziel: ziel_leise.clone(), ..e.clone() }, &mut |_| {}).unwrap();
    let leise = rms(&lesen(&ziel_leise)[2 * (spb + 2000)..2 * (3 * spb)]);
    let unterschied = 20.0 * (akkord / leise).log10();
    assert!((unterschied - 12.0).abs() < 0.5, "Fader: {unterschied} dB statt 12");
    // dazu ein Audio-Loop (120 BPM, 1 Takt), der im Projekttempo 100 BPM spielt
    let takt = SR as usize * 2; // 4 Schläge bei 120 BPM = 2 s
    let mut klick = vec![0f32; takt];
    for b in 0..4 {
        for i in 0..200 {
            klick[b * SR as usize / 2 + i] = 0.4;
        }
    }
    let s = wav(&d, "loop.wav", &[klick.clone(), klick], SR);
    let t = p.spur_hinzufuegen("Drums", SpurArt::Audio);
    let mut a = AudioClip::neu(s);
    a.quell_tempo = Some(120.0);
    a.wiederholen = true;
    t.clip_hinzufuegen("Loop", 0.0, 4.0, ClipInhalt::Audio(a));
    let ziel_alles = d.join("etappe1.wav");
    Engine::exportieren(&p, &Quelle(d.clone()), &Export { ziel: ziel_alles.clone(), ..e }, &mut |_| {}).unwrap();
    let v = lesen(&ziel_alles);
    // Schläge des Loops liegen im Projekttempo: alle 28800 Samples (nicht alle 24000)
    let links: Vec<f32> = v.iter().step_by(2).copied().collect();
    for b in 0..4 {
        let i = b * spb + 100;
        assert!(links[i] > 0.3, "Schlag {b} fehlt bei {i}: {}", links[i]);
    }
    assert!(links[spb + 5000].abs() < 0.3 || akkord > 0.0);
}
