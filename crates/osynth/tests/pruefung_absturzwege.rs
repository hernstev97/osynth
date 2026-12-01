//! Prüfdurchgang 1.12.2026 (Auftrag 0280): die Wege, auf denen ein Programm gern abstürzt,
//! durch die echte App und mit dem Projekt, in dem alles Neue steckt (`pruefhilfe::reich`):
//!
//! * Plugin-Prozesse sterben, während Automation ihre Parameter fährt und ein Sidechain anliegt;
//! * die Spur wird gelöscht, die Sidechain-Quelle ist (bei offenem Geräte-Fenster, bei
//!   laufender Wiedergabe), und kommt mit Strg+Z zurück;
//! * ein Bus wird gelöscht, auf den Ausgänge, Sends mit Automation und eine Sidechain zeigen;
//! * Projektwechsel mitten in der Wiedergabe, mit offenem Drummer und offenem Geräte-Fenster;
//! * eine alte Version wird wiederhergestellt, während Editor und Geräte-Fenster offen sind.
//!
//! Engine ohne Audio-Gerät, nie hörbar. Die Tests laufen im Sandkasten (eigene „Zuletzt“-Liste).
mod pruefhilfe;
use eframe::egui::{Key, Modifiers};
use osynth::eigen;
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

#[test]
fn sidechain_quelle_loeschen_und_zurueckholen() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let r = reich(&mut a, None);
    a.sichern();
    let vorher = a.projekt().clone();
    let ton_vorher = a.export("vorher.wav", 0.0, 12.0);
    // Fenster des Kompressors offen (er hört auf die Drums), Wiedergabe läuft
    eigen::oeffnen(&a.h.ctx, &r.komp);
    a.schritte(4);
    assert!(eigen::ist_offen(&a.h.ctx, &r.komp));
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Wiedergabe", |x| x.status().spielt);
    // die Drums-Spur ist Quelle für den Kompressor am Bass: löschen mit Strg+Rücktaste
    kopf_klicken(&mut a, &r.drums);
    a.taste(Key::Backspace, STRG);
    a.bis(10.0, "Spur gelöscht", |x| x.projekt().spur(&r.drums).is_none());
    a.warten(0.4);
    assert!(a.app().status().spielt, "die Wiedergabe läuft weiter");
    let komp = |p: &Projekt| p.plugins().find(|(_, g)| g.id == r.komp).map(|(_, g)| g.sidechain.clone()).unwrap();
    assert!(komp(a.projekt()).is_empty(), "die Sidechain auf die gelöschte Spur ist weg");
    assert!(a.projekt().muster.iter().any(|m| m.id == r.muster), "das Muster bleibt in der Leiste");
    assert!(eigen::ist_offen(&a.h.ctx, &r.komp), "das Fenster des Kompressors bleibt offen");
    // ohne Quelle klingt es anders, und der Export geht weiter
    let ohne = a.export("ohne.wav", 0.0, 12.0);
    assert!(ohne != ton_vorher);
    // Strg+Z: Spur, Clips, Kit und Sidechain sind zurück, es klingt wie vorher
    a.taste(Key::Z, STRG);
    a.warten(0.3);
    assert!(*a.projekt() == vorher, "Strg+Z bringt die Spur und die Sidechain zurück");
    assert!(a.app().status().spielt);
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Stop", |x| !x.status().spielt);
    assert!(a.export("zurueck.wav", 0.0, 12.0) == ton_vorher, "nach Strg+Z klingt der Export wie vorher");
    // Wiederholen löscht wieder, Rückgängig holt wieder
    a.taste(Key::Z, STRG_UMSCHALT);
    assert!(a.projekt().spur(&r.drums).is_none());
    a.taste(Key::Z, STRG);
    assert!(*a.projekt() == vorher);
}

#[test]
fn bus_mit_sends_automation_und_sidechain_loeschen() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let r = reich(&mut a, None);
    // zusätzlich hört der Kompressor am Master-nahen Bass auf den Hall, und die Gruppe geht in den Hall
    let (hall, gruppe, bass) = (r.hall.clone(), r.gruppe.clone(), r.bass.clone());
    a.h.state_mut().einstellen(move |p, _, reiter| {
        p.busse.iter_mut().find(|b| b.id == gruppe).unwrap().kanal.sends.push(Send { id: "send-gruppe-hall".into(), ziel: hall.clone(), pegel_db: -12.0, vor_fader: true, aus: false });
        let k = &mut p.spur_mut(&bass).unwrap().kanal;
        k.geraete[0].sidechain.push(SidechainQuelle { kanal: hall.clone(), abgriff: Abgriff::VorFader });
        *reiter = osynth::zustand::UntenReiter::Mixer;
    });
    a.sichern();
    let vorher = a.projekt().clone();
    let ton_vorher = a.export("vorher.wav", 0.0, 12.0);
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Wiedergabe", |x| x.status().spielt);
    // beide Busse nacheinander im Mixer anklicken und mit Entf löschen
    for (name, id) in [("Hall", r.hall.clone()), ("Gruppe", r.gruppe.clone())] {
        let zug = {
            use egui_kittest::kittest::Queryable;
            a.h.step();
            a.h.query_all_by_label(&format!("Fader {name}")).last().map(|n| n.rect()).unwrap_or_else(|| panic!("Kanalzug {name}"))
        };
        a.klick(eframe::egui::pos2(zug.center().x, zug.top() - 100.0));
        assert_eq!(a.app().auswahl().bus.as_deref(), Some(id.as_str()), "Bus {name} gewählt");
        a.taste(Key::Delete, Modifiers::NONE);
        a.bis(5.0, "Bus gelöscht", |x| x.projekt().bus(&id).is_none());
        a.warten(0.3);
        assert!(a.app().status().spielt, "die Wiedergabe läuft nach dem Löschen von {name} weiter");
    }
    let p = a.projekt();
    assert!(p.busse.is_empty());
    for s in &p.spuren {
        assert_eq!(s.kanal.ausgang, Ausgang::Master, "Ausgang von {}", s.name);
        assert!(s.kanal.sends.is_empty(), "Sends von {}", s.name);
        assert!(s.kanal.automation.kurven.iter().all(|k| !matches!(k.ziel, AutomationsZiel::Send { .. })), "Kurve eines gelöschten Sends bleibt auf {}", s.name);
        assert!(s.kanal.geraete.iter().all(|g| g.sidechain.iter().all(|q| p.spur(&q.kanal).is_some())), "Sidechain auf einen gelöschten Bus bleibt auf {}", s.name);
    }
    lesbar(p);
    let ohne = a.export("ohne.wav", 0.0, 12.0);
    assert!(spitze(&ohne) > 0.01 && ohne != ton_vorher);
    // zweimal Strg+Z: alles wie vorher
    a.taste(Key::Z, STRG);
    a.taste(Key::Z, STRG);
    a.warten(0.3);
    assert!(*a.projekt() == vorher, "Strg+Z bringt Busse, Sends, Kurven und Sidechain zurück");
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Stop", |x| !x.status().spielt);
    assert!(a.export("zurueck.wav", 0.0, 12.0) == ton_vorher, "nach Strg+Z klingt der Export wie vorher");
}

fn lesbar(p: &Projekt) {
    let zurueck = Projekt::aus_json(&p.als_json()).expect("Projekt lesbar");
    assert!(zurueck == *p);
}

#[test]
fn projektwechsel_mitten_in_der_wiedergabe() {
    sandkasten();
    let so = testplugin();
    let tmp = tempfile::tempdir().unwrap();
    let anders = tmp.path().join("zwei").join("Anderes");
    std::fs::create_dir_all(anders.parent().unwrap()).unwrap();
    let anderes = anderes_projekt(&anders);
    let eins = tmp.path().join("eins");
    let mut a = starten(&eins);
    let r = reich(&mut a, Some(&so));
    a.sichern();
    // wie beim normalen Programmstart: das offene Projekt steht in „Zuletzt“
    osynth::sitzung::zuletzt_merken(&eins.join("Projekt")).unwrap();
    // ungesicherte Änderung, Drummer-Clip im Editor offen, Geräte-Fenster offen, Unterspuren
    // und globale Spur eingeblendet, Wiedergabe läuft
    a.taste(Key::K, Modifiers::NONE);
    let drummer_clip = a.projekt().spuren[0].clips.iter().find(|c| a.projekt().drummer_clip(c)).expect("Drummer-Clip").clone();
    let p = a.in_spur(0, drummer_clip.position + 1.0);
    a.doppelklick(p);
    assert_eq!(a.app().pianoroll().clip.as_deref(), Some(drummer_clip.id.as_str()), "Drummer-Clip im Editor");
    eigen::oeffnen(&a.h.ctx, &r.eq);
    a.taste(Key::A, Modifiers::NONE);
    a.taste(Key::G, Modifiers::NONE);
    let erstes = a.projekt().clone();
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Wiedergabe", |x| x.status().spielt);
    a.warten(0.5);

    // Wechsel über „Zuletzt“
    a.projekt_oeffnen(&anders);
    a.warten(0.5);
    assert!(*a.projekt() == anderes, "das andere Projekt ist geöffnet und unverändert");
    assert!(!a.app().status().spielt, "nach dem Wechsel steht die Wiedergabe");
    assert!(a.app().status().position.abs() < 1e-6, "Abspielposition am Anfang: {}", a.app().status().position);
    assert!(!a.app().sitzung().ungespeichert(), "das frisch geöffnete Projekt ist nicht „geändert“");
    assert!(!eigen::ist_offen(&a.h.ctx, &r.eq), "das Geräte-Fenster des alten Projekts ist zu");
    a.bis(10.0, "Plugins des alten Projekts beendet", |_| worker().is_empty());
    // im neuen Projekt bedienen: alles geht, nichts vom alten taucht auf
    for k in [Key::A, Key::G, Key::P, Key::X, Key::Space] {
        a.taste(k, Modifiers::NONE);
    }
    a.warten(0.4);
    assert!(a.app().status().spielt);
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Stop", |x| !x.status().spielt);
    a.taste(Key::Z, STRG);
    assert!(*a.projekt() == anderes, "Strg+Z holt nichts aus dem alten Projekt herüber");

    // zurück ins erste Projekt: die ungesicherte Änderung ist als Version da, alles steht wie vorher
    a.projekt_oeffnen(&eins.join("Projekt"));
    a.warten(0.3);
    assert!(*a.projekt() == erstes, "das erste Projekt steht wie beim Verlassen (mit der ungesicherten Änderung)");
    assert!(a.app().sitzung().wiederherstellbar().is_none());
    let v = a.app().sitzung().versionen();
    assert_eq!(v[0].name.as_deref(), Some("Automatisch vor Projektwechsel"), "{v:?}");
    let ids = [&r.ton, &r.pegel, &r.ducker];
    a.bis(40.0, "Plugins laufen wieder", |x| ids.iter().all(|id| x.status().plugins.iter().any(|(i, z)| i == *id && *z == PluginZustand::Laeuft)));
    let wurzel = a.beenden();
    assert!(wurzel.ends_with("eins"));
}

#[test]
fn alte_version_bei_offenem_editor_und_geraete_fenster() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    a.taste(Key::K, Modifiers::NONE);
    a.sichern();
    let v1 = a.app().sitzung().aktuelle_version().unwrap().nummer;
    let leer = a.projekt().clone();
    let r = reich(&mut a, None);
    a.sichern();
    let v2 = a.app().sitzung().aktuelle_version().unwrap().nummer;
    let voll = a.projekt().clone();
    // alles offen, was auf Dinge zeigt, die es in v1 nicht gibt
    let clip = a.projekt().spuren[0].clips[0].clone();
    let p = a.in_spur(0, clip.position + 1.0);
    a.doppelklick(p);
    assert!(a.app().pianoroll().clip.is_some());
    eigen::oeffnen(&a.h.ctx, &r.eq);
    eigen::oeffnen(&a.h.ctx, &r.komp);
    a.taste(Key::A, Modifiers::NONE);
    a.taste(Key::G, Modifiers::NONE);
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Wiedergabe", |x| x.status().spielt);
    a.warten(0.3);
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Stop", |x| !x.status().spielt);

    // v1 (leer) wiederherstellen: Editor und Fenster haben nichts mehr, worauf sie zeigen
    a.version_wiederherstellen(v1);
    a.warten(0.3);
    assert!(*a.projekt() == leer, "v1 steht");
    assert!(a.app().pianoroll().clip.is_none(), "der Editor zeigt keinen Clip mehr, den es nicht gibt");
    assert!(!eigen::ist_offen(&a.h.ctx, &r.eq) && !eigen::ist_offen(&a.h.ctx, &r.komp), "die Fenster der Geräte, die es nicht mehr gibt, sind zu");
    for k in [Key::P, Key::X, Key::A, Key::G, Key::Delete, Key::Space] {
        a.taste(k, Modifiers::NONE);
    }
    a.warten(0.3);
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Stop", |x| !x.status().spielt);
    assert!(*a.projekt() == leer, "die Tasten haben am leeren Projekt nichts geändert");
    // und zurück zu v2: wieder alles da
    a.version_wiederherstellen(v2);
    a.warten(0.3);
    assert!(*a.projekt() == voll, "v2 steht wieder");
    let p = a.in_spur(0, clip.position + 1.0);
    a.doppelklick(p);
    assert_eq!(a.app().pianoroll().clip.as_deref(), Some(clip.id.as_str()), "der Clip lässt sich wieder öffnen");
}
