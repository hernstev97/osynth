//! OSY-16/17 gegen den echten Audio-Server (PipeWire über JACK): Geräteliste, Reihenfolge der
//! Eingänge, MIDI-Quellen. Nie hörbar: der Ausgang wird **nicht** verbunden (`verbinden:
//! false`), Lautstärke −30 dB. Läuft nur von Hand:
//! `cargo test -p osynth-engine --test jack_geraete -- --ignored --nocapture`
use osynth_engine::{Engine, Konfig, Verkabelung};
use std::time::Duration;

#[test]
#[ignore = "braucht PipeWire/JACK"]
fn geraete_und_verkabelung() {
    let konfig = Konfig { client_name: "osynth-geraetetest".into(), verbinden: false, ausgang_db: -30.0, eingaenge_verbinden: true, neu_verbinden_s: None, pm_qos_us: None, ..Default::default() };
    let e = Engine::starten(konfig, Box::new(|_s: &osynth_modell::SampleVerweis| std::path::PathBuf::new())).expect("JACK");
    std::thread::sleep(Duration::from_millis(300));
    let g = e.geraete();
    assert!(g.verbunden);
    println!("Abtastrate {} Hz, Puffer {}", g.abtastrate, g.puffer);
    for (i, p) in g.audio_ein.iter().enumerate() {
        println!("Eingang {:2}: {} | {}", i + 1, p.geraet, p.kanal);
    }
    for p in &g.audio_aus {
        println!("Ausgang  : {} | {}", p.geraet, p.kanal);
    }
    for (p, an) in &g.midi_ein {
        println!("MIDI {}: {} | {}", if *an { "an " } else { "aus" }, p.geraet, p.kanal);
    }
    assert!(g.ausgang.is_none(), "Ausgang bleibt unverbunden");
    // eine MIDI-Quelle ausschalten und wieder an: ohne Neustart
    if let Some((p, _)) = g.midi_ein.first() {
        e.verkabelung_setzen(Verkabelung { midi_aus: vec![p.name.clone()], ..Default::default() });
        let g2 = e.geraete();
        assert!(!g2.midi_ein[0].1, "aus");
        e.verkabelung_setzen(Verkabelung::default());
        assert!(e.geraete().midi_ein[0].1, "wieder an");
    }
    // Eingangsgerät wählen: dessen Eingänge stehen vorne
    if let Some(letztes) = g.audio_ein.last().map(|p| p.geraet.clone()) {
        e.verkabelung_setzen(Verkabelung { eingangsgeraet: Some(letztes.clone()), ..Default::default() });
        assert_eq!(e.geraete().audio_ein[0].geraet, letztes);
    }
    drop(e);
}

/// Auftrag 0278 (Headset trennt sich): OSYNTH öffnet kein Aufnahmegerät, nur weil es läuft.
/// Eingänge sind erst verbunden, wenn eine Audiospur scharf ist oder mithört, und danach wieder
/// gelöst. Eingangsgerät ist das letzte der Liste (bei Steven das Interface), damit der Test
/// kein Headset-Mikrofon anfasst.
#[test]
#[ignore = "braucht PipeWire/JACK"]
fn eingaenge_erst_bei_bedarf() {
    use osynth_modell::{Eingang, Projekt, SpurArt};
    let name = "osynth-bedarfstest";
    let konfig = Konfig { client_name: name.into(), verbinden: false, ausgang_db: -30.0, eingaenge_verbinden: true, neu_verbinden_s: None, pm_qos_us: None, ..Default::default() };
    let e = Engine::starten(konfig, Box::new(|_s: &osynth_modell::SampleVerweis| std::path::PathBuf::new())).expect("JACK");
    std::thread::sleep(Duration::from_millis(300));
    let g = e.geraete();
    if g.audio_ein.is_empty() {
        eprintln!("kein Aufnahme-Eingang, nichts zu prüfen");
        return;
    }
    let geraet = g.audio_ein.last().unwrap().geraet.clone();
    e.verkabelung_setzen(Verkabelung { eingangsgeraet: Some(geraet.clone()), ..Default::default() });
    let g = e.geraete();
    let (pruefer, _) = jack::Client::new("osynth-bedarfspruefer", jack::ClientOptions::NO_START_SERVER).expect("JACK");
    let verbunden = |warten_auf: usize| {
        let lesen = || -> Vec<String> {
            (0..g.audio_ein.len()).flat_map(|i| pruefer.port_by_name(&format!("{name}:in_{}", i + 1)).and_then(|p| p.get_connections().ok()).unwrap_or_default()).collect()
        };
        // der Pflege-Thread verkabelt alle 10 ms
        let t = std::time::Instant::now();
        let mut v = lesen();
        while v.len() != warten_auf && t.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(20));
            v = lesen();
        }
        v
    };
    let mut p = Projekt::neu("Bedarf", 120.0);
    p.spur_hinzufuegen("MIDI", SpurArt::Midi).aufnahme = true;
    let spur = p.spur_hinzufuegen("Audio", SpurArt::Audio).id.clone();
    e.projekt(&p);
    assert!(verbunden(0).is_empty(), "nichts scharf: kein Eingang verbunden, kein Aufnahmegerät offen");
    // scharf: nur der gewählte Eingang (mono, Eingang 1 des gewählten Geräts)
    let audio = p.spuren.iter_mut().find(|s| s.id == spur).unwrap();
    audio.eingang = Eingang::Audio { erster: 0, stereo: false };
    audio.aufnahme = true;
    e.projekt(&p);
    let v = verbunden(1);
    println!("scharf: {v:?}");
    assert_eq!(v, vec![g.audio_ein[0].name.clone()]);
    assert_eq!(g.audio_ein[0].geraet, geraet);
    // Mithören statt scharf: bleibt verbunden
    let audio = p.spuren.iter_mut().find(|s| s.id == spur).unwrap();
    audio.aufnahme = false;
    audio.mithoeren = true;
    e.projekt(&p);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(verbunden(1).len(), 1);
    // aus: wieder gelöst
    p.spuren.iter_mut().find(|s| s.id == spur).unwrap().mithoeren = false;
    e.projekt(&p);
    assert!(verbunden(0).is_empty(), "Eingang wieder gelöst");
    drop(e);
}
