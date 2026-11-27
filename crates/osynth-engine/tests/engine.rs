//! Die Engine als Ganzes: ohne Audio-Gerät und (auf Wunsch) mit JACK über PipeWire.
//!
//! Der JACK-Test läuft nur mit `OSYNTH_JACK_TEST=1`: leeres Projekt, Ausgang nicht verbunden,
//! −30 dB. Es ist nichts zu hören.
mod hilfe;
use hilfe::*;
use osynth_engine::{Befehl, Engine, Konfig};
use osynth_modell::*;
use std::time::Duration;

#[test]
fn ohne_audio_laeuft_der_transport() {
    let d = ordner("ohne-audio");
    let e = Engine::ohne_audio(Konfig { pm_qos_us: None, ..Default::default() }, Box::new(Quelle(d)));
    let p = Projekt::neu("Leer", 120.0);
    e.projekt(&p);
    e.befehl(Befehl::Abspielen);
    std::thread::sleep(Duration::from_millis(500));
    let s = e.status();
    assert!(!s.verbunden);
    assert!(s.spielt);
    // 0,5 s bei 120 BPM = 1 Schlag (großzügig wegen Planung)
    assert!(s.position > 0.6 && s.position < 1.6, "{}", s.position);
    e.befehl(Befehl::Stop);
    std::thread::sleep(Duration::from_millis(50));
    assert!(!e.status().spielt);
}

#[test]
fn jack_ueber_pipewire() {
    if std::env::var("OSYNTH_JACK_TEST").as_deref() != Ok("1") {
        eprintln!("JACK-Test übersprungen (OSYNTH_JACK_TEST=1 setzen)");
        return;
    }
    let d = ordner("jack");
    let konfig = Konfig {
        client_name: "OSYNTH-Test".into(),
        verbinden: false,
        eingaenge_verbinden: false,
        ausgang_db: -30.0,
        pm_qos_us: Some(20),
        ..Default::default()
    };
    let e = Engine::starten(konfig, Box::new(Quelle(d))).expect("JACK");
    let p = Projekt::neu("Leer", 120.0);
    e.projekt(&p);
    e.befehl(Befehl::Abspielen);
    std::thread::sleep(Duration::from_millis(800));
    let s = e.status();
    eprintln!("JACK: {} Hz, Puffer {}, Position {:.3}, CPU {:.2} %, Aussetzer {}", s.abtastrate, s.puffer, s.position, s.cpu, s.aussetzer);
    assert!(s.verbunden);
    assert!(s.abtastrate >= 44100);
    assert!(s.position > 0.5, "{}", s.position);
    assert_eq!(s.schutz, osynth_engine::Schutz::Bereit);
    e.befehl(Befehl::Stop);
}

#[test]
fn engine_ist_send_und_sync() {
    fn pruefen<T: std::marker::Send + Sync>() {}
    pruefen::<Engine>();
}
