//! OSY-51: Plugin-Zustände überleben Sichern und Neustart, von Ende zu Ende, ohne Ton.
//!
//! Je Plugin (Serum 2 als VST3, Dragonfly Room Reverb als CLAP): laden, einen Parameter über
//! den Weg der Makros (`Befehl::PluginParameter`) ändern, Zustand holen und als Version sichern,
//! Engine und Sitzung verwerfen, das Projekt wie beim Programmstart neu öffnen und prüfen, dass
//! das Plugin den geänderten Wert hat und den gesicherten Zustand zurückgibt.
//!
//! Dazu: Wiederherstellen einer älteren Version setzt deren Zustand im laufenden Plugin.
//!
//! Braucht den gebauten `osynth-plugin-worker` und die Plugins; fehlt eins, wird übersprungen.
//! Die Engine läuft ohne Audio-Gerät (Leerlauf), nichts ist hörbar.
use osynth::sitzung::Sitzung;
use osynth_engine::{Befehl, Engine, Ereignis, Konfig, PluginZustand};
use osynth_modell::*;
use osynth_plugin_host::PluginInfo;
use std::time::{Duration, Instant};

fn plugin_finden(name: &str, format: PluginFormat) -> Option<PluginInfo> {
    if !osynth_plugin_host::worker::worker_binary().exists() {
        eprintln!("osynth-plugin-worker nicht gebaut ({}), Test übersprungen", osynth_plugin_host::worker::worker_binary().display());
        return None;
    }
    let p = osynth_plugin_host::suchen().into_iter().find(|p| p.name.contains(name) && p.format == format && !p.yabridge);
    if p.is_none() {
        eprintln!("{name} ({format:?}) nicht gefunden, Test übersprungen");
    }
    p
}

fn engine(s: &Sitzung) -> Engine {
    Engine::ohne_audio(Konfig { ausgang_db: -30.0, verbinden: false, ..Default::default() }, s.sample_quelle())
}

/// Wartet, bis das Plugin läuft (Engine bekommt dabei laufend das Projekt, wie in der App).
fn bis_laeuft(e: &Engine, p: &Projekt, id: &str) {
    let t = Instant::now();
    loop {
        e.projekt(p);
        let z = e.status().plugins.iter().find(|(i, _)| i == id).map(|(_, z)| z.clone());
        match z {
            Some(PluginZustand::Laeuft) => return,
            Some(PluginZustand::Fehler(f)) => panic!("Plugin lädt nicht: {f}"),
            _ => {}
        }
        assert!(t.elapsed() < Duration::from_secs(60), "Plugin läuft nach 60 s nicht: {z:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Aktuellen Zustand holen, wie Strg+S es tut.
fn zustand_holen(e: &Engine, p: &Projekt, id: &str) -> Vec<u8> {
    e.ereignisse();
    e.befehl(Befehl::PluginZustaendeHolen);
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(20) {
        e.projekt(p);
        for ev in e.ereignisse() {
            match ev {
                Ereignis::PluginZustand { plugin_id, zustand } if plugin_id == id => return zustand,
                Ereignis::Fehler(f) => panic!("Fehler beim Zustand holen: {f}"),
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("kein Zustand nach 20 s");
}

/// Wert eines Parameters, wie das Plugin ihn meldet.
fn wert(e: &Engine, id: &str, param: u32) -> f64 {
    e.plugin_parameter(id).iter().find(|q| q.id == param).map(|q| q.wert).expect("Parameter fehlt")
}

/// Wartet, bis das Plugin den Wert meldet (Parameter gehen über den nächsten Block ins Plugin).
fn bis_wert(e: &Engine, p: &Projekt, id: &str, param: u32, soll: f64) -> f64 {
    let t = Instant::now();
    loop {
        e.projekt(p);
        let ist = wert(e, id, param);
        if (ist - soll).abs() < 1e-3 || t.elapsed() > Duration::from_secs(10) {
            return ist;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Ein stufenloser, automatisierbarer Parameter mit gut unterscheidbarem neuen Wert.
fn parameter_waehlen(e: &Engine, id: &str, bevorzugt: &[&str]) -> (u32, String, f64, f64) {
    let liste = e.plugin_parameter(id);
    assert!(!liste.is_empty(), "Plugin meldet keine Parameter");
    let geeignet = |q: &&osynth_plugin_host::ParamInfo| q.automatisierbar && q.stufen == 0;
    let q = bevorzugt
        .iter()
        .find_map(|n| liste.iter().filter(geeignet).find(|q| q.name.eq_ignore_ascii_case(n)))
        .or_else(|| liste.iter().find(geeignet))
        .expect("kein passender Parameter");
    let neu = if q.wert < 0.5 { 0.8125 } else { 0.1875 };
    (q.id, q.name.clone(), q.wert, neu)
}

fn plugin_einsetzen(s: &mut Sitzung, info: &PluginInfo) -> String {
    let art = if info.instrument { SpurArt::Midi } else { SpurArt::Audio };
    let spur = s.projekt.spur_hinzufuegen(&info.name, art);
    let g = spur.kanal.plugin_hinzufuegen(info.format, &info.pfad, &info.plugin_id, &info.name);
    g.instrument = info.instrument;
    g.id.clone()
}

fn rundreise(info: PluginInfo, bevorzugt: &[&str]) {
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("Zustand");
    let mut s = Sitzung::neu(&ordner, "Zustand").unwrap();
    let id = plugin_einsetzen(&mut s, &info);

    // 1. Laden, Parameter ändern (Weg der Makros), sichern wie Strg+S
    let e = engine(&s);
    bis_laeuft(&e, &s.projekt, &id);
    let (param, name, alt, neu) = parameter_waehlen(&e, &id, bevorzugt);
    e.befehl(Befehl::PluginParameter { plugin_id: id.clone(), param_id: param, wert: neu });
    let ist = bis_wert(&e, &s.projekt, &id, param, neu);
    assert!((ist - neu).abs() < 1e-3, "{}: Parameter „{name}“ kam nicht im Plugin an ({ist} statt {neu})", info.name);
    let gesichert = zustand_holen(&e, &s.projekt, &id);
    s.zustand_ablegen(&id, &gesichert).unwrap();
    assert_eq!(s.speichern(None).unwrap(), Some(1));
    drop(e);
    drop(s);

    // 2. Neu öffnen wie beim Programmstart: Sitzung öffnen, Engine mit ihrer Quelle
    let s = Sitzung::oeffnen(&ordner).unwrap();
    assert!(s.wiederherstellbar().is_none());
    let e = engine(&s);
    bis_laeuft(&e, &s.projekt, &id);
    let ist = bis_wert(&e, &s.projekt, &id, param, neu);
    eprintln!("{}: „{name}“ {alt:.4} → {neu:.4}, nach Neustart {ist:.4}", info.name);
    assert!(
        (ist - neu).abs() < 1e-3,
        "{}: nach dem Neustart steht „{name}“ auf {ist:.4} statt {neu:.4} (Standard {alt:.4}): Zustand nicht im Plugin angekommen",
        info.name
    );
    let zurueck = zustand_holen(&e, &s.projekt, &id);
    assert_eq!(zurueck.len(), gesichert.len(), "{}: zurückgeholter Zustand hat eine andere Länge", info.name);
    assert!(zurueck == gesichert, "{}: zurückgeholter Zustand weicht vom gesicherten ab", info.name);
}

#[test]
fn serum2_vst3_zustand_ueberlebt_neustart() {
    let Some(info) = plugin_finden("Serum 2", PluginFormat::Vst3).filter(|p| p.instrument) else { return };
    rundreise(info, &["Main Vol", "A Level", "Master Volume"]);
}

#[test]
fn dragonfly_clap_zustand_ueberlebt_neustart() {
    let Some(info) = plugin_finden("Dragonfly Room Reverb", PluginFormat::Clap) else { return };
    rundreise(info, &["Size", "Dry Level", "Wet Level"]);
}

fn rms_export(s: &Sitzung, p: &Projekt, ziel: &std::path::Path) -> f32 {
    let export = osynth_engine::Export { ziel: ziel.to_path_buf(), bereich: Some((0.0, 4.0)), abtastrate: 48000, bits: 32, ausklang_s: 0.0 };
    let datei = Engine::exportieren(p, s.sample_quelle().as_ref(), &export, &mut |_| {}).unwrap();
    let mut r = hound::WavReader::open(&datei).unwrap();
    let v: Vec<f32> = r.samples::<f32>().map(|x| x.unwrap()).collect();
    assert!(v.iter().all(|x| x.is_finite()));
    (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
}

/// Der WAV-Export rechnet mit dem gesicherten Zustand (vorher: Init-Zustand, wie beim Öffnen).
/// Serum 2 mit leiserem „Main Vol“ im Zustand muss leiser exportieren als ohne Zustand.
#[test]
fn export_rechnet_mit_gesichertem_zustand() {
    let Some(info) = plugin_finden("Serum 2", PluginFormat::Vst3).filter(|p| p.instrument) else { return };
    let tmp = tempfile::tempdir().unwrap();
    let mut s = Sitzung::neu(&tmp.path().join("Export"), "Export").unwrap();
    let id = plugin_einsetzen(&mut s, &info);
    let noten = [57u8, 60, 64].iter().map(|&t| Note { tonhoehe: t, start: 0.0, laenge: 3.5, anschlag: 100, kanal: 0, stumm: false }).collect();
    s.projekt.spuren[0].clip_hinzufuegen("Akkord", 0.0, 4.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));

    let e = engine(&s);
    bis_laeuft(&e, &s.projekt, &id);
    let param = e.plugin_parameter(&id).iter().find(|q| q.name == "Main Vol").map(|q| q.id).expect("Main Vol");
    e.befehl(Befehl::PluginParameter { plugin_id: id.clone(), param_id: param, wert: 0.1 });
    assert!((bis_wert(&e, &s.projekt, &id, param, 0.1) - 0.1).abs() < 1e-3);
    let z = zustand_holen(&e, &s.projekt, &id);
    drop(e);
    s.zustand_ablegen(&id, &z).unwrap();

    let mit = rms_export(&s, &s.projekt, &tmp.path().join("mit.wav"));
    let mut ohne_zustand = s.projekt.clone();
    ohne_zustand.spuren[0].kanal.geraete[0].zustand = None;
    let ohne = rms_export(&s, &ohne_zustand, &tmp.path().join("ohne.wav"));
    eprintln!("Export RMS: mit gesichertem Zustand (Main Vol 0,1) {mit:.5}, Init-Zustand {ohne:.5}");
    assert!(ohne > 1e-3, "Serum spielt im Export nicht");
    assert!(mit < 0.5 * ohne, "Export ignoriert den gesicherten Zustand: RMS {mit:.5} gegen {ohne:.5} ohne Zustand");
}
