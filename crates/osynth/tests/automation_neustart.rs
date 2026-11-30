//! Automation über Sichern, Neu-Öffnen und Export (OSY-21, Lehre aus „Arbeitsfluss“): Nach
//! einem Neustart (Projekt sichern, Sitzung schließen, neu öffnen) steht die Automation
//! unverändert im Projekt, und der WAV-Export klingt genau wie davor. Ein Projekt ohne
//! Automation bleibt beim Sichern bytegleich wie vor OSY-21.
//!
//! Dazu der Weg aus dem Plugin-Fenster: Das Test-Plugin „Pegel“ meldet eine Fahrt seines
//! Reglers mit Gesten wie ein echtes Plugin-Fenster; im Modus Touch zeichnet die App sie auf.
//! Alles offline bzw. ohne Audio-Gerät, nie hörbar.
mod hilfe;
use hilfe::*;
use osynth::sitzung::Sitzung;
use osynth_engine::{Befehl, Engine, Export};
use osynth_modell::*;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn wav_schreiben(pfad: &Path, sek: f64) {
    let sr = 48000u32;
    let spec = hound::WavSpec { channels: 2, sample_rate: sr, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(pfad, spec).unwrap();
    for i in 0..(sek * sr as f64) as usize {
        let x = (std::f64::consts::TAU * 220.0 * i as f64 / sr as f64).sin() * 0.5;
        let v = (x * 32767.0) as i16;
        w.write_sample(v).unwrap();
        w.write_sample(v).unwrap();
    }
    w.finalize().unwrap();
}

fn exportieren(s: &Sitzung, ziel: &Path) -> Vec<f32> {
    let e = Export { ziel: ziel.to_path_buf(), bereich: Some((0.0, 8.0)), abtastrate: 48000, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&s.projekt, &*s.sample_quelle(), &e, &mut |_| {}).unwrap();
    hound::WavReader::open(ziel).unwrap().samples::<f32>().map(|x| x.unwrap()).collect()
}

fn pegel(db: f64) -> f64 {
    // auf sechs Stellen wie die Oberfläche: so liest JSON jeden Wert exakt zurück
    (Skala::Pegel.normiert(db) * 1e6).round() / 1e6
}

#[test]
fn sichern_neu_oeffnen_export_gleich() {
    let tmp = tempfile::tempdir().unwrap();
    let quelle = tmp.path().join("ton.wav");
    wav_schreiben(&quelle, 4.0);
    let ordner = tmp.path().join("Projekt");
    let mut s = Sitzung::neu(&ordner, "Automation").unwrap();
    let info = s.sample_importieren(&quelle).unwrap();
    let bus = s.projekt.bus_hinzufuegen("Hall").id.clone();
    let t = s.projekt.spur_hinzufuegen("Ton", SpurArt::Audio);
    t.clip_hinzufuegen("Ton", 0.0, 8.0, ClipInhalt::Audio(AudioClip::neu(info.sample.clone())));
    t.kanal.sends.push(Send { id: "s1".into(), ziel: bus, pegel_db: -12.0, vor_fader: false, aus: false });
    s.speichern(Some("ohne Automation")).unwrap();
    // ohne Automation steht nichts davon in der Datei (alte Projekte bleiben, wie sie sind)
    let json_ohne = s.projekt.als_json();
    assert!(!json_ohne.contains("automation"));
    let ohne = exportieren(&s, &tmp.path().join("ohne.wav"));

    // Automation auf Spur, Bus und Master
    let k = &mut s.projekt.spuren[0].kanal;
    k.automation.modus = AutomationsModus::Touch;
    k.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte =
        vec![Punkt { schlag: 0.0, wert: pegel(-18.0), form: Kurvenform::Bogen { biegung: -0.5 } }, Punkt::neu(4.0, pegel(0.0)), Punkt::neu(4.0, pegel(-9.0)), Punkt::neu(8.0, pegel(-3.0))];
    k.automation.kurve_oder_neu(&AutomationsZiel::Pan).punkte = vec![Punkt::neu(0.0, 0.1), Punkt { schlag: 4.0, wert: 0.9, form: Kurvenform::Sprung }, Punkt::neu(6.0, 0.5)];
    k.automation.kurve_oder_neu(&AutomationsZiel::Stumm).punkte = vec![Punkt::neu(0.0, 0.0), Punkt::neu(7.0, 0.0), Punkt::neu(7.0, 1.0), Punkt::neu(7.5, 1.0), Punkt::neu(7.5, 0.0)];
    k.automation.kurve_oder_neu(&AutomationsZiel::Send { send: "s1".into() }).punkte = vec![Punkt::neu(0.0, 0.0), Punkt::neu(8.0, pegel(0.0))];
    s.projekt.busse[0].kanal.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![Punkt::neu(0.0, pegel(0.0)), Punkt::neu(8.0, pegel(-20.0))];
    s.projekt.master.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![Punkt::neu(6.0, pegel(0.0)), Punkt { schlag: 8.0, wert: 0.0, form: Kurvenform::SBogen { biegung: 0.4 } }];
    let klartext = s.aenderungen();
    assert!(klartext.iter().any(|t| t == "Automation Lautstärke auf ‚Ton‘ neu (4 Punkte)"), "{klartext:?}");
    assert!(klartext.iter().any(|t| t == "Automation auf ‚Ton‘: Modus Read → Touch"), "{klartext:?}");
    assert!(klartext.iter().any(|t| t == "Automation Lautstärke auf dem Master neu (2 Punkte)"), "{klartext:?}");
    let vorher = exportieren(&s, &tmp.path().join("vorher.wav"));
    let unterschied = vorher.iter().zip(&ohne).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
    assert!(unterschied > 0.05, "die Automation ist zu hören ({unterschied})");
    s.speichern(Some("mit Automation")).unwrap();
    let projekt_vorher = s.projekt.clone();
    drop(s);

    // Neustart: Sitzung neu öffnen
    let s = Sitzung::oeffnen(&ordner).unwrap();
    assert_eq!(s.projekt, projekt_vorher, "Automation nach dem Neu-Öffnen unverändert");
    assert!(!s.ungespeichert());
    let nachher = exportieren(&s, &tmp.path().join("nachher.wav"));
    assert!(vorher == nachher, "Export nach dem Neu-Öffnen klingt anders");
    // noch einmal sichern ändert nichts (bytegleich)
    assert_eq!(s.projekt.als_json(), projekt_vorher.als_json());
}

fn testplugin() -> String {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let ok = std::process::Command::new(cargo).args(["build", "-p", "osynth-testplugin", "-p", "osynth-plugin-worker"]).current_dir(env!("CARGO_MANIFEST_DIR")).status().expect("cargo").success();
    assert!(ok, "Test-Plugin oder Worker ließ sich nicht bauen");
    let so = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/libosynth_testplugin.so");
    so.canonicalize().expect("libosynth_testplugin.so").to_string_lossy().to_string()
}

/// Regler im eigenen Fenster des Plugins: Das Test-Plugin fährt seinen Pegel selbst von 1,0
/// auf 0,3 und meldet Geste Anfang, Werte, Geste Ende (wie CLAP gesture begin/end). Bei
/// laufender Wiedergabe im Modus Touch entsteht daraus die Kurve, die Unterspur legt sich
/// selbst an, und nach dem Ende der Geste gilt wieder der alte Wert.
#[test]
fn regler_im_plugin_fenster_wird_aufgezeichnet() {
    let so = testplugin();
    let mut a = app();
    a.spur("Audiospur");
    let mut pid = String::new();
    a.h.state_mut().einstellen(|p, _, _| {
        let k = &mut p.spuren[0].kanal;
        k.automation.modus = AutomationsModus::Touch;
        pid = k.plugin_hinzufuegen(PluginFormat::Clap, &so, "osynth.test.pegel", "Pegel").id.clone();
    });
    let t0 = Instant::now();
    while !a.app().status().plugins.iter().any(|(id, z)| *id == pid && *z == osynth_engine::PluginZustand::Laeuft) {
        assert!(t0.elapsed() < Duration::from_secs(30), "Test-Plugin lädt nicht");
        a.warten(0.05);
    }
    a.taste(eframe::egui::Key::Space, eframe::egui::Modifiers::NONE);
    a.warten(0.5);
    assert!(a.app().status().spielt);
    let ziel = AutomationsZiel::Parameter { plugin: pid.clone(), param: 1 };
    // „Fahrt“ (Parameter 2) auf 0,3: das Plugin dreht seinen Pegel selbst dorthin (0,25 s)
    let p0 = a.app().status().position;
    a.app().engine().unwrap().befehl(Befehl::PluginParameter { plugin_id: pid.clone(), param_id: 2, wert: 0.3 });
    a.warten(0.12);
    assert!(a.app().automation().schreibt(), "während der Geste schreibt Touch");
    assert_eq!(a.app().automation().gehalten(), vec![(a.app().projekt().spuren[0].id.clone(), ziel.clone())]);
    a.warten(0.8);
    assert!(!a.app().automation().schreibt(), "Geste zu Ende");
    let p1 = a.app().status().position;
    a.taste(eframe::egui::Key::Space, eframe::egui::Modifiers::NONE);
    a.warten(0.2);
    let k = a.app().projekt().spuren[0].kanal.automation.kurve(&ziel).cloned().expect("Unterspur für den Parameter ist von selbst entstanden");
    assert!(k.punkte.len() >= 3 && k.punkte.len() <= 8, "ausgedünnt: {:?}", k.punkte);
    // vor der Fahrt der alte Wert, am Ende der Fahrt 0,3, danach wieder der alte Wert. Das
    // Modell kannte den Parameter vorher nicht: als alter Wert gilt dann der erste Wert, den
    // das Plugin meldet (die Aufsicht liest alle 10 ms, die Fahrt ist da schon ein Stück weit).
    let alt = k.wert_bei((p0 - 0.3).max(0.0)).unwrap();
    assert!(alt > 0.9 && alt <= 1.0, "Wert vor der Fahrt: {alt}");
    let tief = k.punkte.iter().map(|p| p.wert).fold(1.0, f64::min);
    assert!((tief - 0.3).abs() < 0.02, "tiefster Wert {tief}: {:?}", k.punkte);
    assert_eq!(k.wert_bei(p1 + 1.0), Some(alt), "nach der Geste zurück zum alten Wert");
    let (anfang, ende) = (k.punkte.first().unwrap().schlag, k.punkte.last().unwrap().schlag);
    assert!(anfang >= p0 - 0.1 && ende <= p1 && ende - anfang > 0.3 && ende - anfang < 0.9, "Fahrt von {anfang} bis {ende} (ausgelöst bei {p0}, 0,25 s = 0,5 Schläge)");
}
