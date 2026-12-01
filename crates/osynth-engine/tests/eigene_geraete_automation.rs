//! Automation (OSY-21) steuert Parameter eigener Geräte (OSY-29): Eine Kurve auf dem
//! Ausgangspegel des Kanal-EQ fährt den Pegel wie gezeichnet, in der Wiedergabe und im Export
//! gleich, und nach dem Neu-Lesen des Projekts wieder gleich. Nichts ist hörbar.
mod hilfe;
use hilfe::*;
use osynth_engine::{Befehl, Engine, Export, PruefOptionen, Pruefstand};
use osynth_modell::*;
use std::path::Path;

/// Gleichspannung 0,5 auf einer Spur, Kanal-EQ ohne Bänder; der Ausgangspegel des EQ fährt
/// über Schlag 0 bis 4 (2 s bei 120 BPM) von 0 dB auf −12 dB und bleibt dort.
fn szene(d: &Path) -> (Projekt, String) {
    let quelle = wav(d, "gleich.wav", &gleich(0.5, 0.5, 3.0), SR);
    let mut p = Projekt::neu("Automation", 120.0);
    let t = p.spur_hinzufuegen("Ton", SpurArt::Audio);
    audio_clip(t, quelle, 0.0, 6.0);
    let g = t.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    let id = g.id.clone();
    let b = param_bereich(EigenArt::KanalEq, eq_param::AUSGANG).unwrap();
    let ziel = AutomationsZiel::Parameter { plugin: id.clone(), param: eq_param::AUSGANG };
    let k = t.kanal.automation.kurve_oder_neu(&ziel);
    k.einfuegen(Punkt::neu(0.0, b.normiert(0.0)));
    k.einfuegen(Punkt::neu(4.0, b.normiert(-12.0)));
    (p, id)
}

fn wiedergabe(d: &Path, p: &Projekt, gesamt: usize) -> [Vec<f32>; 2] {
    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d.to_path_buf())), PruefOptionen { metronom: false, ..Default::default() });
    ps.projekt(p);
    ps.warten(std::time::Duration::from_secs(60)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    ps.rendern(gesamt, 256)
}

#[test]
fn kurve_faehrt_den_ausgang_des_eq() {
    let d = ordner("eigen-automation");
    let (p, _) = szene(&d);
    let n = SR as usize;
    let [l, _] = wiedergabe(&d, &p, 3 * n);
    let pegel = |s: f64| l[(s * SR as f64) as usize] as f64;
    let soll = |db: f64| 0.5 * 10f64.powf(db / 20.0);
    // die Fahrt ist in dB linear: nach 1 s −6 dB, ab 2 s −12 dB
    assert!((pegel(0.5) - soll(-3.0)).abs() < 0.01, "0,5 s: {} statt {}", pegel(0.5), soll(-3.0));
    assert!((pegel(1.0) - soll(-6.0)).abs() < 0.01, "1 s: {} statt {}", pegel(1.0), soll(-6.0));
    assert!((pegel(2.5) - soll(-12.0)).abs() < 0.002, "2,5 s: {} statt {}", pegel(2.5), soll(-12.0));
    // stetig fallend, ohne Stufen (kein Zipper): Über 2 s fällt der Pegel um 12 dB, je
    // Sample also um 0,000125 dB; eine Stufe von mehr als 0,02 dB wäre ein Sprung der Automation
    for i in (n / 10)..(2 * n) {
        let (a, b) = (l[i - 1], l[i]);
        assert!(b <= a + 1e-6, "steigt bei {i}");
        assert!((a - b) / a < 0.0025, "Stufe bei {i}: {a} → {b}");
    }
    // ohne Kurve (Modus Aus) bleibt der Pegel stehen
    let mut aus = p.clone();
    aus.spuren[0].kanal.automation.modus = AutomationsModus::Aus;
    let [l, _] = wiedergabe(&d, &aus, 3 * n);
    assert!((l[(2.5 * SR as f64) as usize] - 0.5).abs() < 1e-4);
}

#[test]
fn export_und_neustart_klingen_wie_die_wiedergabe() {
    let d = ordner("eigen-automation-export");
    let (p, _) = szene(&d);
    let gesamt = (p.ende() * 60.0 / p.tempo * SR as f64).round() as usize;
    let [l, r] = wiedergabe(&d, &p, gesamt);
    let ziel = d.join("mix.wav");
    let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    let v: Vec<f32> = hound::WavReader::open(&ziel).unwrap().samples::<f32>().map(|s| s.unwrap()).collect();
    assert_eq!(v.len(), 2 * gesamt);
    let abweichung = (0..gesamt).map(|i| (v[2 * i] - l[i]).abs().max((v[2 * i + 1] - r[i]).abs())).fold(0.0, f32::max);
    // Wiedergabe in Blöcken von 256, Export in seinen eigenen: Die Fahrt ist trotzdem dieselbe
    assert!(abweichung < 1e-4, "Export weicht von der Wiedergabe ab: {abweichung}");
    // der Export enthält die Fahrt
    assert!((v[2 * (SR as usize * 5 / 2)] as f64 - 0.5 * 10f64.powf(-12.0 / 20.0)).abs() < 0.002);
    // Projekt schreiben, neu lesen: gleiche Wiedergabe
    let q = Projekt::aus_json(&p.als_json()).unwrap();
    assert_eq!(q, p);
    let [l2, r2] = wiedergabe(&d, &q, gesamt);
    assert!(l == l2 && r == r2, "nach dem Neu-Lesen klingt es anders");
}
