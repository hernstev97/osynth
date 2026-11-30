//! OSY-53: Beim Löschen einer Spur endet der Prozess ihres Plugins; Strg+Z startet ihn wieder.
//! Eigenes CLAP-Test-Plugin in einem echten Plugin-Prozess, Engine ohne Audio-Gerät (nie
//! hörbar). Eigene Testdatei, damit nur dieser Test Plugin-Prozesse startet (gezählt werden
//! die Kindprozesse dieses Testprozesses).
mod hilfe;
use eframe::egui::Key;
use hilfe::{Probe, STRG, app};
use osynth_engine::PluginZustand;
use osynth_modell::{PluginFormat, SpurArt};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Test-Plugin und Worker bauen (schnell, wenn aktuell); Pfad des Bundles.
fn testplugin() -> String {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let ok = std::process::Command::new(cargo)
        .args(["build", "-p", "osynth-testplugin", "-p", "osynth-plugin-worker"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .status()
        .expect("cargo")
        .success();
    assert!(ok, "Test-Plugin oder Worker ließ sich nicht bauen");
    let so = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/libosynth_testplugin.so");
    so.canonicalize().expect("libosynth_testplugin.so").to_string_lossy().to_string()
}

/// Laufende Plugin-Prozesse (Kinder dieses Testprozesses, Name „osynth-plugin-worker“).
fn worker() -> usize {
    let ich = std::process::id().to_string();
    let Ok(d) = std::fs::read_dir("/proc") else { return 0 };
    d.flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("stat")).ok())
        .filter(|stat| {
            // „pid (name) zustand ppid …“; der Name kann Leerzeichen enthalten
            let Some((name, rest)) = stat.split_once(") ") else { return false };
            let felder: Vec<&str> = rest.split_whitespace().collect();
            name.contains("osynth-plugin") && felder.first() != Some(&"Z") && felder.get(1) == Some(&ich.as_str())
        })
        .count()
}

fn warten_bis(a: &mut Probe, was: &str, f: impl Fn(&Probe) -> bool) {
    let t0 = Instant::now();
    while !f(a) {
        assert!(t0.elapsed() < Duration::from_secs(30), "{was}: Zeit abgelaufen");
        a.warten(0.05);
    }
}

#[test]
fn plugin_prozess_endet_und_kommt_mit_strg_z_zurueck() {
    let so = testplugin();
    let mut a = app();
    let mut comp = String::new();
    a.h.state_mut().einstellen(|p, _, _| {
        p.spur_hinzufuegen("Kick", SpurArt::Audio);
        let bass = p.spur_hinzufuegen("Bass", SpurArt::Audio);
        comp = bass.kanal.plugin_hinzufuegen(PluginFormat::Clap, &so, "osynth.test.ducker", "Ducker").id.clone();
    });
    let laeuft = |a: &Probe, id: &str| a.app().status().plugins.iter().any(|(pid, z)| pid == id && *z == PluginZustand::Laeuft);
    warten_bis(&mut a, "Plugin startet", |a| laeuft(a, &comp));
    assert_eq!(worker(), 1, "ein Plugin-Prozess");

    // Spur wählen, Strg+Rücktaste: Spur weg (nach dem Holen der Zustände), Prozess endet
    let p = a.kopf(1);
    a.klick(p);
    a.taste(Key::Backspace, STRG);
    warten_bis(&mut a, "Spur gelöscht", |a| a.spurnamen() == ["Kick"]);
    warten_bis(&mut a, "Plugin-Prozess endet", |_| worker() == 0);
    warten_bis(&mut a, "Engine meldet das Plugin nicht mehr", |a| !a.app().status().plugins.iter().any(|(pid, _)| pid == &comp));

    // Strg+Z: Spur mit Plugin zurück, der Prozess läuft wieder
    a.taste(Key::Z, STRG);
    assert_eq!(a.spurnamen(), ["Kick", "Bass"]);
    assert_eq!(a.app().projekt().spuren[1].kanal.geraete[0].id, comp);
    warten_bis(&mut a, "Plugin startet nach Strg+Z", |a| laeuft(a, &comp));
    assert_eq!(worker(), 1);
}
