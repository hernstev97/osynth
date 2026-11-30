//! Prüfungsbefund 4: Gleichzeitiges Laden derselben Instanz-ID und Entfernen während des
//! Ladens dürfen keinen Plugin-Prozess ohne Eintrag zurücklassen. Braucht Dragonfly Hall (CLAP)
//! und den gebauten Worker; sonst übersprungen.
use osynth_modell::{Plugin, PluginFormat};
use osynth_plugin_host::Host;
use std::sync::Arc;
use std::time::Duration;

fn hall() -> Option<Plugin> {
    let home = std::env::var("HOME").ok()?;
    std::path::Path::new(&format!("{home}/.clap/DragonflyHallReverb.clap")).exists().then(|| Plugin {
        id: "hall-wettlauf".into(),
        format: PluginFormat::Clap,
        pfad: "~/.clap/DragonflyHallReverb.clap".into(),
        plugin_id: "michaelwillis.dragonfly.hall".into(),
        name: "Dragonfly Hall Reverb".into(),
        hersteller: String::new(),
        instrument: false,
        umgangen: false,
        parameter: Vec::new(),
        makros: Vec::new(),
        zustand: None,
        sidechain: Vec::new(),
        eigen: None,
    })
}

/// Kindprozesse dieses Testprogramms, die `osynth-plugin-worker` sind.
fn worker_kinder() -> Vec<u32> {
    let ich = std::process::id();
    let mut v = Vec::new();
    for e in std::fs::read_dir("/proc").unwrap().flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<u32>() else { continue };
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else { continue };
        let Some(rest) = stat.rfind(')').map(|i| &stat[i + 2..]) else { continue };
        let f: Vec<&str> = rest.split_whitespace().collect();
        // Zustand Z (Zombie) zählt mit: auch der wäre ein Fehler
        if f.get(1).and_then(|p| p.parse::<u32>().ok()) == Some(ich) && stat.contains("osynth-plugin-w") {
            v.push(pid);
        }
    }
    v
}

#[test]
fn gleichzeitig_laden_und_entfernen_laesst_keinen_prozess_zurueck() {
    let Some(p) = hall() else {
        eprintln!("Dragonfly Hall fehlt, übersprungen");
        return;
    };
    if !osynth_plugin_host::worker::worker_binary().is_file() {
        eprintln!("Worker nicht gebaut, übersprungen");
        return;
    }
    let host = Arc::new(Host::neu(48000));
    // 1. Zwei gleichzeitige Aufträge für dieselbe ID: am Ende genau ein Prozess
    let a = {
        let (h, p) = (host.clone(), p.clone());
        std::thread::spawn(move || h.laden(&p, None).is_ok())
    };
    let b = {
        let (h, p) = (host.clone(), p.clone());
        std::thread::spawn(move || h.laden(&p, None).is_ok())
    };
    let (ra, rb) = (a.join().unwrap(), b.join().unwrap());
    assert!(ra || rb, "keiner der beiden Aufträge hat geladen");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(worker_kinder().len(), 1, "nach zwei gleichzeitigen Aufträgen: {:?}", worker_kinder());
    // 2. Entfernen während eines laufenden Ladens: danach kein Prozess
    host.entfernen(&p.id);
    let c = {
        let (h, p) = (host.clone(), p.clone());
        std::thread::spawn(move || h.laden(&p, None))
    };
    std::thread::sleep(Duration::from_millis(1));
    host.entfernen(&p.id);
    let _ = c.join().unwrap();
    host.entfernen(&p.id);
    std::thread::sleep(Duration::from_millis(300));
    assert!(worker_kinder().is_empty(), "verwaiste Prozesse: {:?}", worker_kinder());
}
