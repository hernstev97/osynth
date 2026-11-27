//! Latenzausgleich (PDC): gemeldete Latenz je Kette, Ausgleich über Spuren, Sends und Busse,
//! Änderung zur Laufzeit ohne Knacken, Export ohne Vorlauf.
//!
//! Ein Gerät, das nicht geladen werden kann, wirkt mit vorgegebener Latenz als reine
//! Verzögerung (Umweg für das trockene Signal). So lässt sich der Ausgleich ohne Plugin-Prozess
//! sample-genau prüfen. Dazu ein Export mit Spectral Shift (meldet 7200 Samples), falls vorhanden.
mod hilfe;
use hilfe::*;
use osynth_engine::{Befehl, Engine, Export, Pruefstand};
use osynth_modell::*;

/// Stereo-Sample mit einem Impuls bei `bei`
fn impuls(d: &std::path::Path, name: &str, bei: usize, wert: f32) -> SampleVerweis {
    let mut v = vec![0f32; SR as usize];
    v[bei] = wert;
    wav(d, name, &[v.clone(), v], SR)
}

fn impulse(l: &[f32]) -> Vec<(usize, f32)> {
    l.iter().enumerate().filter(|(_, x)| x.abs() > 1e-6).map(|(i, x)| (i, *x)).collect()
}

fn verzoegerer(k: &mut Kanal) -> String {
    let p = k.plugin_hinzufuegen(PluginFormat::Clap, "/gibt/es/nicht.clap", "", "Verzögerer");
    p.instrument = false;
    p.id.clone()
}

fn szene(d: &std::path::Path) -> (Projekt, String, String) {
    let s = impuls(d, "imp.wav", 1000, 0.25);
    let mut p = Projekt::neu("PDC", 120.0);
    let hall = p.bus_hinzufuegen("Hall").id.clone();
    let a = p.spur_hinzufuegen("A", SpurArt::Audio);
    audio_clip(a, s.clone(), 1.0, 1.0);
    let pa = verzoegerer(&mut a.kanal);
    let b = p.spur_hinzufuegen("B", SpurArt::Audio);
    audio_clip(b, s, 1.0, 1.0);
    b.kanal.sends.push(osynth_modell::Send { id: neue_id("send"), ziel: hall, pegel_db: 0.0, vor_fader: false, aus: false });
    // Bus mit eigenem Verzögerer: auch dieser Weg wird ausgeglichen
    let pb = verzoegerer(&mut p.busse[0].kanal);
    (p, pa, pb)
}

#[test]
fn ausgleich_ueber_spuren_sends_und_busse() {
    let d = ordner("pdc");
    let (p, pa, pb) = szene(&d);
    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(10)).unwrap();
    // ohne Latenz: alles bei 24000 + 1000
    ps.befehl(Befehl::Abspielen);
    let [l, _] = ps.rendern(30000, 256);
    assert_eq!(impulse(&l), vec![(25000, 0.75)]);
    // A meldet 1000, der Hall-Bus 300. Spätester Weg: A mit 1000. B direkt wird um 1000
    // verzögert, B über Hall: 300 im Bus + 700 Ausgleich hinter dem Bus → alles bei 25000 + 1000
    ps.latenz_vorgeben(&pa, Some(1000));
    ps.latenz_vorgeben(&pb, Some(300));
    ps.befehl(Befehl::Stop);
    ps.befehl(Befehl::Stop);
    ps.rendern(512, 256);
    ps.befehl(Befehl::Abspielen);
    let [l, _] = ps.rendern(30000, 256);
    assert_eq!(impulse(&l), vec![(26000, 0.75)], "alle Wege gleich spät");
    // Anzeige zeigt, was zu hören ist: 30000 Samples gespielt, 1000 Vorlauf
    let pos = ps.status().position;
    assert!((pos - (30000.0 - 1000.0) / 24000.0).abs() < 1e-9, "{pos}");
    // Bus wird zum spätesten Weg (2000): A wird jetzt um 1000 verzögert
    ps.latenz_vorgeben(&pb, Some(2000));
    ps.befehl(Befehl::Stop);
    ps.befehl(Befehl::Stop);
    ps.rendern(4096, 256);
    ps.befehl(Befehl::Abspielen);
    let [l, _] = ps.rendern(30000, 256);
    assert_eq!(impulse(&l), vec![(27000, 0.75)]);
}

#[test]
fn latenz_aendern_ohne_knacken() {
    let d = ordner("pdc-knacken");
    let s = wav(&d, "dc.wav", &gleich(0.25, 0.25, 1.0), SR);
    let mut p = Projekt::neu("PDC", 120.0);
    let a = p.spur_hinzufuegen("A", SpurArt::Audio);
    let mut c = AudioClip::neu(s.clone());
    c.wiederholen = true;
    a.clip_hinzufuegen("A", 0.0, 64.0, ClipInhalt::Audio(c.clone()));
    let pa = verzoegerer(&mut a.kanal);
    let b = p.spur_hinzufuegen("B", SpurArt::Audio);
    b.clip_hinzufuegen("B", 0.0, 64.0, ClipInhalt::Audio(c));
    let mut ps: Pruefstand = pruefstand(&d);
    starten(&mut ps, &p);
    ps.rendern(4800, 256);
    let mut alles = Vec::new();
    for lat in [2000usize, 500, 0, 3000] {
        ps.latenz_vorgeben(&pa, Some(lat));
        let [l, _] = ps.rendern(8192, 256);
        alles.extend_from_slice(&l);
    }
    let schritt = alles.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
    assert!(schritt < 0.01, "Sprung {schritt} beim Ändern der Latenz");
    assert!((alles.last().unwrap() - 0.5).abs() < 1e-6);
}

#[test]
fn export_mit_spectral_shift_ohne_versatz() {
    let Some(pfad) = plugin("~/.clap/Spectral Shift.clap") else {
        eprintln!("Spectral Shift fehlt, Test übersprungen");
        return;
    };
    if !worker_bereit() {
        eprintln!("osynth-plugin-worker nicht gebaut, Test übersprungen");
        return;
    }
    let d = ordner("pdc-spectral");
    let s = impuls(&d, "imp.wav", 1000, 0.5);
    let mut p = Projekt::neu("PDC", 120.0);
    let a = p.spur_hinzufuegen("A", SpurArt::Audio);
    audio_clip(a, s.clone(), 1.0, 1.0);
    let pl = a.kanal.plugin_hinzufuegen(PluginFormat::Clap, &pfad, "", "Spectral Shift");
    pl.instrument = false;
    let b = p.spur_hinzufuegen("B", SpurArt::Audio);
    audio_clip(b, s, 1.0, 1.0);
    let lauf = |p: &Projekt, name: &str| -> Vec<f32> {
        let ziel = d.join(name);
        let e = Export { ziel: ziel.clone(), bereich: Some((0.0, 4.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
        Engine::exportieren(p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
        hound::WavReader::open(&ziel).unwrap().samples::<f32>().map(|s| s.unwrap()).step_by(2).collect()
    };
    let spitze = |v: &[f32]| (0..v.len()).max_by(|&i, &j| v[i].abs().total_cmp(&v[j].abs())).unwrap();
    // nur B (trocken): Impuls genau an seiner Stelle im Arrangement
    let mut nur_b = p.clone();
    nur_b.spuren[0].kanal.stumm = true;
    let vb = lauf(&nur_b, "b.wav");
    assert_eq!(spitze(&vb), 25000, "trockene Spur verschoben");
    // nur A (durch Spectral Shift, 7200 Samples Latenz): Spitze an derselben Stelle
    let mut nur_a = p.clone();
    nur_a.spuren[1].kanal.stumm = true;
    let va = lauf(&nur_a, "a.wav");
    let sa = spitze(&va);
    eprintln!("Spectral Shift: Spitze bei {sa} (trocken 25000), Wert {}", va[sa]);
    assert!((sa as i64 - 25000).abs() <= 64, "Spitze bei {sa}");
}
