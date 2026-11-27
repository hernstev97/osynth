//! Prüfung: Ein Plugin-Absturz mitten im Export darf keine scheinbar fertige, aber lückenhafte
//! WAV-Datei liefern. Eigene Testdatei (eigener Prozess), weil der Test Plugin-Prozesse
//! dieses Prozesses beendet.
mod hilfe;
use hilfe::*;
use osynth_engine::{Engine, Export};
use osynth_modell::*;

/// Plugin-Prozesse, deren Elternprozess dieser Testprozess ist.
fn worker_pids() -> Vec<i32> {
    let eigen = std::process::id() as i32;
    let mut v = Vec::new();
    for e in std::fs::read_dir("/proc").unwrap().flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<i32>() else { continue };
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else { continue };
        let Some(klammer) = stat.rfind(')') else { continue };
        let name = &stat[stat.find('(').unwrap_or(0) + 1..klammer];
        let rest: Vec<&str> = stat[klammer + 2..].split_whitespace().collect();
        let ppid: i32 = rest.get(1).and_then(|x| x.parse().ok()).unwrap_or(0);
        if ppid == eigen && name.starts_with("osynth-plugin") {
            v.push(pid);
        }
    }
    v
}

#[test]
fn export_mit_plugin_absturz_liefert_fehler() {
    let Some(pfad) = plugin("~/.clap/DragonflyHallReverb.clap") else {
        eprintln!("Dragonfly Hall fehlt, Test übersprungen");
        return;
    };
    if !worker_bereit() {
        eprintln!("osynth-plugin-worker nicht gebaut, Test übersprungen");
        return;
    }
    let d = ordner("export-absturz");
    let s = wav(&d, "ton.wav", &gleich(0.05, 0.05, 2.0), SR);
    let mut p = Projekt::neu("Absturz", 120.0);
    let t = p.spur_hinzufuegen("Ton", SpurArt::Audio);
    audio_clip(t, s, 0.0, 4.0);
    t.clips[0].inhalt = match t.clips[0].inhalt.clone() {
        ClipInhalt::Audio(mut a) => {
            a.wiederholen = true;
            ClipInhalt::Audio(a)
        }
        x => x,
    };
    t.clips[0].laenge = 120.0;
    let pl = t.kanal.plugin_hinzufuegen(PluginFormat::Clap, &pfad, "", "Dragonfly Hall Reverb");
    pl.instrument = false;
    let ziel = d.join("absturz.wav");
    let e = Export { ziel: ziel.clone(), bereich: Some((0.0, 120.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    let mut getoetet = false;
    let ergebnis = Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |f| {
        if !getoetet && f > 0.1 {
            for pid in worker_pids() {
                unsafe { libc::kill(pid, libc::SIGKILL) };
                getoetet = true;
            }
        }
    });
    assert!(getoetet, "kein Plugin-Prozess gefunden");
    assert!(ergebnis.is_err(), "Export meldet Erfolg, obwohl das Plugin mittendrin abgestürzt ist: {ergebnis:?}");
    assert!(!ziel.exists(), "lückenhafte Datei liegt am Ziel");
}
