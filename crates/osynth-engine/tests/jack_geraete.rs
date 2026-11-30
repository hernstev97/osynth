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
