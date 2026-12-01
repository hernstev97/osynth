//! Messhilfe für Geräteprobleme (nur von Hand, Auftrag 0278): ein Projekt über JACK abspielen
//! wie die Anwendung, ohne Fenster. Immer mit einer **Kopie** des Projektordners, sehr leise.
//!
//! `HP_PROJEKT=<Ordner> cargo test -p osynth --test geraet_probe -- --ignored --nocapture`
//!
//! - `HP_SEK` Dauer (45), `HP_DB` Ausgang in dB (−40), `HP_STEHT=1` nicht abspielen
//! - `HP_SCHARF=1` erste Audiospur scharf (verbindet ihre Eingänge)
//! - `HP_EINGANGSGERAET=<JACK-Gerät>` wie Einstellungen → Audio → Eingangsgerät
//! - `HP_OHNE_EIN=1` keine Eingänge verbinden, `HP_OHNE_QOS=1` ohne PM-QoS
//!
//! Headset-Abbruch nachstellen (HyperX Cloud III Wireless): Probe läuft, dann das Gerät neu
//! öffnen wie beim Einstecken, `pactl set-card-profile <Karte> off` und zurück auf
//! `output:analog-stereo+input:mono-fallback`. Danach `journalctl -k -f` beobachten: Stürzt
//! der Dongle ab, meldet der Kernel alle rund 31 s `USB disconnect` und kurz `0e8d:0003`.
use osynth::sitzung::Sitzung;
use osynth_engine::{Befehl, Engine, Konfig};
use std::time::Duration;

fn an(name: &str) -> bool {
    std::env::var(name).as_deref() == Ok("1")
}

#[test]
#[ignore = "braucht PipeWire/JACK, ein Gerät und HP_PROJEKT"]
fn probe() {
    let ordner = std::path::PathBuf::from(std::env::var("HP_PROJEKT").expect("HP_PROJEKT"));
    let sek: u64 = std::env::var("HP_SEK").ok().and_then(|s| s.parse().ok()).unwrap_or(45);
    let db: f64 = std::env::var("HP_DB").ok().and_then(|s| s.parse().ok()).unwrap_or(-40.0);
    let mut s = Sitzung::oeffnen(&ordner).expect("Projekt");
    if an("HP_SCHARF") {
        // erste Audiospur scharf: OSYNTH verbindet ihre Eingänge (Standard: Eingang 1–2)
        if let Some(spur) = s.projekt.spuren.iter_mut().find(|x| x.art == osynth_modell::SpurArt::Audio) {
            spur.aufnahme = true;
        }
    }
    let konfig = Konfig {
        client_name: "osynth-geraetprobe".into(),
        ausgang_db: db,
        eingaenge_verbinden: !an("HP_OHNE_EIN"),
        pm_qos_us: (!an("HP_OHNE_QOS")).then_some(20),
        verkabelung: osynth_engine::Verkabelung { eingangsgeraet: std::env::var("HP_EINGANGSGERAET").ok(), ..Default::default() },
        ..Default::default()
    };
    let e = Engine::starten(konfig, s.sample_quelle()).expect("JACK");
    e.projekt(&s.projekt);
    std::thread::sleep(Duration::from_millis(3000));
    let g = e.geraete();
    println!("Abtastrate {} Hz, Puffer {}, Ausgang {:?}, {} Eingänge", g.abtastrate, g.puffer, g.ausgang, g.audio_ein.len());
    if !an("HP_STEHT") {
        e.befehl(Befehl::Abspielen);
    }
    for i in 0..sek {
        std::thread::sleep(Duration::from_secs(1));
        if i % 10 == 9 {
            let st = e.status();
            println!("{} s: spielt {}, Position {:.1}, verbunden {}, Aussetzer {}", i + 1, st.spielt, st.position, st.verbunden, st.aussetzer);
        }
    }
    e.befehl(Befehl::Stop);
    drop(e);
}
