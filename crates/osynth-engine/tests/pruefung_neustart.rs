//! Prüfung: Neustarts eines abgestürzten Plugin-Prozesses hinterlassen keine offenen
//! Dateideskriptoren und keine Zombie-Prozesse. Eigene Testdatei (eigener Prozess), weil der
//! Test Plugin-Prozesse dieses Prozesses beendet.
mod hilfe;
use hilfe::*;
use osynth_modell::*;
use osynth_plugin_host::{Host, HostEreignis};
use std::time::{Duration, Instant};

fn kinder() -> Vec<(i32, char)> {
    let eigen = std::process::id() as i32;
    let mut v = Vec::new();
    for e in std::fs::read_dir("/proc").unwrap().flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<i32>() else { continue };
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else { continue };
        let Some(k) = stat.rfind(')') else { continue };
        let rest: Vec<&str> = stat[k + 2..].split_whitespace().collect();
        let zustand = rest.first().and_then(|s| s.chars().next()).unwrap_or('?');
        let ppid: i32 = rest.get(1).and_then(|x| x.parse().ok()).unwrap_or(0);
        if ppid == eigen {
            v.push((pid, zustand));
        }
    }
    v
}

fn offene_fds() -> usize {
    std::fs::read_dir("/proc/self/fd").unwrap().count()
}

#[test]
fn neustarts_ohne_fd_leck_und_zombies() {
    let Some(pfad) = plugin("~/.clap/DragonflyHallReverb.clap") else {
        eprintln!("Dragonfly Hall fehlt, Test übersprungen");
        return;
    };
    if !worker_bereit() {
        eprintln!("osynth-plugin-worker nicht gebaut, Test übersprungen");
        return;
    }
    let mut k = Kanal::default();
    let pl = k.plugin_hinzufuegen(PluginFormat::Clap, &pfad, "", "Dragonfly Hall Reverb").clone();
    let host = Host::neu(SR);
    let platz = host.laden(&pl, None).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let fd0 = offene_fds();
    for runde in 0..2 {
        let pid = host.pid(&pl.id).expect("Prozess läuft");
        unsafe { libc::kill(pid as i32, libc::SIGKILL) };
        let t0 = Instant::now();
        loop {
            if host.ereignisse().iter().any(|e| matches!(e, HostEreignis::NeuGestartet { .. })) {
                break;
            }
            assert!(t0.elapsed() < Duration::from_secs(20), "Runde {runde}: kein Neustart");
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    assert_eq!(platz.einhaengungen.load(std::sync::atomic::Ordering::Relaxed), 3);
    let fd1 = offene_fds();
    let zombies: Vec<_> = kinder().into_iter().filter(|(_, z)| *z == 'Z').collect();
    assert!(zombies.is_empty(), "Zombies: {zombies:?}");
    assert_eq!(fd1, fd0, "offene Deskriptoren vor/nach zwei Neustarts");
    host.entfernen(&pl.id);
    std::thread::sleep(Duration::from_millis(100));
    assert!(kinder().is_empty(), "nach entfernen laufen noch Kinder: {:?}", kinder());
}
