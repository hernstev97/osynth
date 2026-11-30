//! Sidechain mit einem echten VST3 über yabridge (FabFilter Pro-C 3), offline und unhörbar.
//! Läuft nur, wenn Pro-C 3 installiert ist (sonst still übersprungen). Wine braucht beim ersten
//! Start einige Sekunden.
//!
//! Ablauf: Bass (Gleichspannung 0,25) durch Pro-C 3, dessen Sidechain auf „extern“ steht
//! (Parameter des Plugins). Kick (laute Impulse) als Quelle vor dem Fader, Kick selbst stumm.
//! Mit Sidechain muss der Bass während der Kicks leiser werden, ohne Sidechain nicht.
mod hilfe;
use hilfe::*;
use osynth_engine::{Befehl, Pruefstand};
use osynth_modell::*;
use std::time::Duration;

const PRO_C3: &str = "~/.vst3/yabridge/FabFilter Pro-C 3.vst3";

fn rms(v: &[f32]) -> f32 {
    (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
}

#[test]
fn pro_c3_mit_sidechain() {
    let Some(pfad) = plugin(PRO_C3) else {
        eprintln!("Pro-C 3 fehlt, Test übersprungen");
        return;
    };
    if !worker_bereit() {
        eprintln!("osynth-plugin-worker nicht gebaut, Test übersprungen");
        return;
    }
    let d = ordner("pro-c3");
    // Kick: 200-Hz-Burst (0,9) für 4800 Samples alle 24000 Samples. Kein Gleichanteil: das
    // Sidechain-EQ von Pro-C 3 hat ab Werk einen Low Cut bei 85 Hz.
    let mut k = vec![0f32; 4 * SR as usize];
    for s in (0..k.len()).step_by(24000) {
        for (j, x) in k.iter_mut().skip(s).take(4800).enumerate() {
            *x = 0.9 * (std::f32::consts::TAU * 200.0 * j as f32 / SR as f32).sin();
        }
    }
    let kick = wav(&d, "kick.wav", &[k.clone(), k], SR);
    let bass = wav(&d, "bass.wav", &gleich(0.25, 0.25, 4.0), SR);
    let mut p = Projekt::neu("Pro-C 3", 120.0);
    let kick_id = {
        let t = p.spur_hinzufuegen("Kick", SpurArt::Audio);
        audio_clip(t, kick, 0.0, 8.0);
        t.kanal.stumm = true;
        t.id.clone()
    };
    let t = p.spur_hinzufuegen("Bass", SpurArt::Audio);
    audio_clip(t, bass, 0.0, 8.0);
    let comp = t.kanal.plugin_hinzufuegen(PluginFormat::Vst3, &pfad, "", "Pro-C 3").id.clone();

    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d.clone())), osynth_engine::PruefOptionen { metronom: false, ..Default::default() });
    ps.projekt(&p);
    ps.warten(Duration::from_secs(90)).unwrap();
    ps.pflegen();
    let st = ps.status();
    let neben = st.neben_eingaenge.iter().find(|(i, _)| *i == comp).map(|(_, v)| v.clone()).unwrap_or_default();
    eprintln!("Pro-C 3 meldet Neben-Eingänge {neben:?}");
    assert!(!neben.is_empty(), "Pro-C 3 meldet keinen Sidechain-Eingang");
    let params = ps.plugin_parameter(&comp);
    for q in params.iter().filter(|q| {
        let n = q.name.to_lowercase();
        (n.contains("side chain") && !n.contains(" eq ")) || n == "threshold" || n == "ratio"
    }) {
        eprintln!("Parameter {} „{}“ = {:.3} ({}), Stufen {}", q.id, q.name, q.wert, q.text, q.stufen);
    }
    // „Externer Sidechain“ an, Schwelle tief: der Kompressor soll nur auf den Kick hören
    let finde = |name: &str| params.iter().find(|q| q.name.eq_ignore_ascii_case(name)).map(|q| (q.id, q.stufen));
    let ext = finde("Side Chain Input");
    let schwelle = finde("Threshold");
    if let Some((id, stufen)) = ext {
        // Stufe 1 von 0…stufen: „External“
        ps.befehl(Befehl::PluginParameter { plugin_id: comp.clone(), param_id: id, wert: 1.0 / stufen.max(1) as f64 });
    }
    if let Some((id, _)) = schwelle {
        ps.befehl(Befehl::PluginParameter { plugin_id: comp.clone(), param_id: id, wert: 0.3 });
    }
    // Werte einmal durch einen Block schicken und nachsehen, was das Plugin daraus macht
    ps.pflegen();
    let _ = ps.rendern(2048, 256);
    std::thread::sleep(Duration::from_millis(300));
    for q in ps.plugin_parameter(&comp).iter().filter(|q| q.name == "Side Chain Input" || q.name == "Threshold") {
        eprintln!("jetzt: „{}“ = {}", q.name, q.text);
    }
    let messen = |ps: &mut Pruefstand| -> (f32, f32) {
        ps.befehl(Befehl::Stop);
        ps.befehl(Befehl::Stop);
        ps.befehl(Befehl::Abspielen);
        ps.pflegen();
        let [l, _] = ps.rendern(4 * SR as usize, 256);
        // zweite Sekunde: Pegel während der Kicks und dazwischen
        let mut im = Vec::new();
        let mut zwischen = Vec::new();
        for (i, x) in l.iter().enumerate().skip(SR as usize).take(2 * SR as usize) {
            if i % 24000 < 4800 { im.push(*x) } else if i % 24000 > 12000 { zwischen.push(*x) }
        }
        (rms(&im), rms(&zwischen))
    };
    let (ohne_im, ohne_zw) = messen(&mut ps);
    p.spuren[1].kanal.geraete[0].sidechain.push(SidechainQuelle { kanal: kick_id, abgriff: Abgriff::VorFader });
    ps.projekt(&p);
    ps.pflegen();
    let (mit_im, mit_zw) = messen(&mut ps);
    eprintln!("ohne Sidechain: im Kick {ohne_im:.4}, dazwischen {ohne_zw:.4}; mit Sidechain: im Kick {mit_im:.4}, dazwischen {mit_zw:.4}");
    assert!(ext.is_some(), "Pro-C 3: Parameter für externen Sidechain nicht gefunden");
    assert!(mit_im < 0.8 * mit_zw, "Pro-C 3 duckt den Bass nicht über den Sidechain");
    assert!((ohne_im - ohne_zw).abs() < 0.05 * ohne_zw.max(1e-6), "ohne Sidechain darf der Kick nichts bewirken");
}
