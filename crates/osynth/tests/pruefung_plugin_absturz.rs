//! Prüfdurchgang 1.12.2026 (Auftrag 0280): Plugin-Prozesse sterben, während Automation ihre
//! Parameter fährt und ein Sidechain anliegt. Die App läuft weiter, die Plugins kommen wieder,
//! nach dem dritten Absturz in 30 Sekunden erst auf Knopfdruck. Dazu: Absturz genau beim Sichern
//! und Absturz mit sofortigem Löschen der Spur.
//!
//! Eigenes Testprogramm (eigener Prozess), weil der Test alle Plugin-Prozesse seines Programms
//! beendet. Engine ohne Audio-Gerät, nie hörbar.
mod pruefhilfe;
use eframe::egui::{Key, Modifiers};
use osynth_engine::PluginZustand;
use osynth_modell::*;
use pruefhilfe::*;

/// Prozesse der Plugins dieses Testprogramms (Kinder mit dem Namen des Workers).
fn worker() -> Vec<i32> {
    let eigen = std::process::id() as i32;
    let mut v = Vec::new();
    for e in std::fs::read_dir("/proc").unwrap().flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<i32>() else { continue };
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else { continue };
        let (Some(a), Some(z)) = (stat.find('('), stat.rfind(')')) else { continue };
        let ppid: i32 = stat[z + 2..].split_whitespace().nth(1).and_then(|x| x.parse().ok()).unwrap_or(0);
        if ppid == eigen && stat[a + 1..z].starts_with("osynth-plugin") {
            v.push(pid);
        }
    }
    v
}

fn laufen(a: &Pr, ids: &[&String]) -> bool {
    ids.iter().all(|id| a.app().status().plugins.iter().any(|(i, z)| i == *id && *z == PluginZustand::Laeuft))
}

fn spur_index(a: &Pr, id: &str) -> usize {
    a.projekt().spuren.iter().position(|s| s.id == id).expect("Spur")
}

/// In den Spurkopf klicken (freie Fläche neben dem Namen): wählt die Spur.
fn kopf_klicken(a: &mut Pr, id: &str) {
    let i = spur_index(a, id);
    let r = a.app().arrangement().kopf_lage(i).expect("Spurkopf sichtbar");
    a.klick(eframe::egui::pos2(r.min.x + 160.0, r.min.y + 14.0));
    assert_eq!(a.app().auswahl().spur.as_deref(), Some(id), "Spur gewählt");
}

#[test]
fn plugin_absturz_bei_automation_und_sidechain() {
    sandkasten();
    let so = testplugin();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let r = reich(&mut a, Some(&so));
    a.h.state_mut().einstellen(|p, _, _| p.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 12.0 });
    a.sichern();
    let vorher = a.projekt().clone();
    let ids = [&r.ton, &r.pegel, &r.ducker];
    assert!(laufen(&a, &ids));
    assert_eq!(worker().len(), 3, "drei Plugin-Prozesse");

    // Wiedergabe: die Automation fährt den Pegel-Regler, am Ducker liegt die Sidechain an
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Wiedergabe", |x| x.status().spielt);
    a.warten(0.5);
    for runde in 0..2 {
        for pid in worker() {
            unsafe { libc::kill(pid, libc::SIGKILL) };
        }
        // die App läuft weiter, die Wiedergabe auch, und die Plugins kommen von selbst wieder
        a.warten(0.3);
        assert!(a.app().status().spielt, "Runde {runde}: die Wiedergabe läuft nach dem Absturz der Plugins weiter");
        a.bis(40.0, "Plugins laufen wieder", |x| ids.iter().all(|id| x.status().plugins.iter().any(|(i, z)| i == *id && *z == PluginZustand::Laeuft)));
        assert!(a.app().status().spielt);
        assert_eq!(worker().len(), 3, "Runde {runde}: wieder drei Prozesse, keine Reste");
        // der Sidechain-Eingang des Duckers ist wieder gemeldet
        a.bis(10.0, "Sidechain wieder da", |x| x.status().neben_eingaenge.iter().any(|(i, n)| i == &r.ducker && !n.is_empty()));
        // die Automation kommt wieder an: Der Regler folgt der Kurve an der Abspielposition
        let kurve = a.projekt().spur(&r.keys).unwrap().kanal.automation.kurve(&AutomationsZiel::Parameter { plugin: r.pegel.clone(), param: 1 }).unwrap().clone();
        let mut naechste = f64::MAX;
        let t = std::time::Instant::now();
        while naechste > 0.08 && t.elapsed().as_secs_f64() < 8.0 {
            a.warten(0.05);
            let pos = a.app().status().position;
            let ist = a.app().engine().unwrap().plugin_parameter(&r.pegel).iter().find(|q| q.id == 1).map(|q| q.wert).unwrap_or(-1.0);
            naechste = naechste.min((ist - kurve.wert_bei(pos).unwrap()).abs());
        }
        assert!(naechste <= 0.08, "Runde {runde}: nach dem Neustart folgt der Regler der Kurve nicht mehr (Abstand {naechste})");
    }
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Stop", |x| !x.status().spielt);
    assert!(*a.projekt() == vorher, "Abstürze der Plugins ändern das Projekt nicht");

    // Dritter Absturz in 30 Sekunden, genau beim Sichern: Strg+S wartet höchstens zwei Sekunden
    // und sichert trotzdem. Die Plugins starten jetzt nicht mehr von selbst (so gewollt) …
    a.taste(Key::K, Modifiers::NONE);
    for pid in worker() {
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
    a.sichern();
    a.bis(10.0, "Plugins melden den Fehler", |x| ids.iter().all(|id| x.status().plugins.iter().any(|(i, z)| i == *id && matches!(z, PluginZustand::Fehler(_)))));
    assert!(worker().is_empty());
    a.taste(Key::Space, Modifiers::NONE);
    a.warten(0.4);
    assert!(a.app().status().spielt, "die Spur spielt ohne ihre Plugins weiter");
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Stop", |x| !x.status().spielt);
    // … bis man sie neu startet (der Knopf in der Geräte-Kette schickt diesen Befehl)
    for id in ids {
        a.app().engine().unwrap().befehl(osynth_engine::Befehl::PluginNeuStarten { plugin_id: id.clone() });
    }
    a.bis(40.0, "Plugins laufen nach dem Neustart von Hand", |x| ids.iter().all(|id| x.status().plugins.iter().any(|(i, z)| i == *id && *z == PluginZustand::Laeuft)));
    // Absturz und sofort die Spur mit den Plugins löschen, dann zurückholen
    let stand = a.projekt().clone();
    kopf_klicken(&mut a, &r.keys);
    for pid in worker() {
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
    a.taste(Key::Backspace, STRG);
    a.bis(10.0, "Spur gelöscht", |x| x.projekt().spur(&r.keys).is_none());
    a.warten(0.5);
    assert!(worker().is_empty(), "nach dem Löschen der Spur laufen keine Plugin-Prozesse mehr: {:?}", worker());
    a.taste(Key::Z, STRG);
    assert!(*a.projekt() == stand, "Strg+Z bringt die Spur mit ihren Plugins zurück");
    a.bis(40.0, "Plugins laufen wieder", |x| ids.iter().all(|id| x.status().plugins.iter().any(|(i, z)| i == *id && *z == PluginZustand::Laeuft)));
    let wurzel = a.beenden();
    let a = starten(&wurzel);
    assert!(*a.projekt() == stand, "nach dem Neustart steht das Projekt wie vor dem Beenden");
}
