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
    let e = Engine::ohne_audio(Konfig { pm_qos_us: None, neu_verbinden_s: None, ..Default::default() }, Box::new(Quelle(d)));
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
    // kleines Projekt, damit der Callback wirklich arbeitet: Loop, Noten, Send auf Hall-Bus,
    // Dragonfly Hall (falls da), Mithören. Ausgang unverbunden und −30 dB, Kopfhörer-Modus an.
    let s = wav(&d, "loop.wav", &gleich(0.05, 0.05, 1.0), SR);
    let mut p = Projekt::neu("JACK", 120.0);
    p.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 4.0 };
    let hall = p.bus_hinzufuegen("Hall").id.clone();
    if let Some(pfad) = plugin("~/.clap/DragonflyHallReverb.clap").filter(|_| worker_bereit()) {
        p.busse[0].kanal.plugin_hinzufuegen(PluginFormat::Clap, &pfad, "", "Dragonfly Hall Reverb");
    }
    let t = p.spur_hinzufuegen("Loop", SpurArt::Audio);
    let mut c = AudioClip::neu(s);
    c.wiederholen = true;
    t.clip_hinzufuegen("Loop", 0.0, 8.0, ClipInhalt::Audio(c));
    t.mithoeren = true;
    t.kanal.sends.push(osynth_modell::Send { id: neue_id("send"), ziel: hall, pegel_db: -6.0, vor_fader: false, aus: false });
    let m = p.spur_hinzufuegen("Keys", SpurArt::Midi);
    let noten = (0..16).map(|i| Note { tonhoehe: 60 + i as u8 % 7, start: i as f64 * 0.25, laenge: 0.2, anschlag: 90, kanal: 0 }).collect();
    m.clip_hinzufuegen("N", 0.0, 4.0, ClipInhalt::Midi(MidiClip { noten }));
    let keys = m.id.clone();
    let e = Engine::starten(konfig, Box::new(Quelle(d))).expect("JACK");
    e.projekt(&p);
    e.befehl(Befehl::SpurAusgewaehlt { spur_id: Some(keys) });
    std::thread::sleep(Duration::from_millis(300));
    e.befehl(Befehl::Abspielen);
    let sek: u64 = std::env::var("OSYNTH_JACK_SEK").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    for i in 0..(sek * 10) {
        std::thread::sleep(Duration::from_millis(100));
        if i % 10 == 5 {
            // Werte und Aufbau ändern, während JACK läuft
            p.spuren[0].kanal.lautstaerke_db = -((i % 7) as f64);
            p.tempo = if i % 20 == 5 { 118.0 } else { 120.0 };
            e.projekt(&p);
        }
    }
    let s = e.status();
    eprintln!("JACK: {} Hz, Puffer {}, Position {:.3}, CPU {:.2} %, Aussetzer {}", s.abtastrate, s.puffer, s.position, s.cpu, s.aussetzer);
    assert!(s.verbunden);
    assert!(s.abtastrate >= 44100);
    assert!(s.position > 0.0, "{}", s.position);
    assert!(s.kopfhoerer);
    assert_eq!(s.schutz, osynth_engine::Schutz::Bereit);
    e.befehl(Befehl::Stop);
}

#[test]
fn engine_ist_send_und_sync() {
    fn pruefen<T: std::marker::Send + Sync>() {}
    pruefen::<Engine>();
}
