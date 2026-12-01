//! Prüfdurchgang 1.12.2026 (Auftrag 0280): Was die echte App abspielt, gleicht dem WAV-Export.
//!
//! Die anderen Vergleiche rechnen im Prüfstand der Engine. Hier spielt die App selbst (Leertaste),
//! ihre Engine schreibt den Master mit (ohne Audio-Gerät, nie hörbar), und der Mitschnitt wird
//! gegen den Export desselben Projekts gehalten: mit Tempo-Sprung und Rampe, Taktartwechseln,
//! Varispeed, Muster- und Drummer-Clip, MIDI-Reglern, Automation auf Fader, Pan, Stumm, Send und
//! Geräte-Parametern, Kanal-EQ und Kompressor mit Sidechain.
//!
//! So fällt auf, wenn die Oberfläche der Engine etwas anderes gibt als dem Export.
mod pruefhilfe;
use eframe::egui::{Key, Modifiers};
use osynth_engine::Befehl;
use osynth_modell::*;
use pruefhilfe::*;

fn lesen(pfad: &std::path::Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(|s| s.unwrap()).collect()
}

/// Größte Abweichung zwischen Mitschnitt und Export, wenn der Mitschnitt um `versatz` Samples
/// später beginnt; verglichen werden die Samples `von..bis` des Exports.
fn abweichung(mit: &[f32], export: &[f32], versatz: usize, von: usize, bis: usize) -> f32 {
    (von..bis).map(|i| (mit[2 * (i + versatz)] - export[2 * i]).abs().max((mit[2 * (i + versatz) + 1] - export[2 * i + 1]).abs())).fold(0f32, f32::max)
}

fn wiedergabe_gegen_export(varispeed: Varispeed, grenze: Grenze) {
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    reich(&mut a, None);
    a.h.state_mut().einstellen(move |p, _, _| {
        p.varispeed = varispeed;
        p.metronom.an = false;
    });
    a.sichern();
    // der Export kennt keinen Kopfhörer-Deckel: für den Vergleich aus
    a.app().engine().unwrap().befehl(Befehl::KopfhoererModus { an: false, deckel_db: 0.0 });
    let export = a.export("export.wav", 0.0, 24.0);
    assert!(spitze(&export) > 0.05);
    let n = export.len() / 2;

    // abspielen von Anfang an, etwas länger als der verglichene Bereich
    let sekunden = 9.0;
    a.taste(Key::Enter, Modifiers::NONE);
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Wiedergabe", |x| x.status().spielt);
    a.warten(sekunden + 0.6);
    assert!(a.app().status().spielt, "die Wiedergabe läuft durch");
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Stop", |x| !x.status().spielt);
    let wurzel = a.beenden();
    let mit = lesen(&wurzel.join("mitschnitt.wav"));

    // Beginn der Wiedergabe im Mitschnitt: Die Engine startet auf einer Blockgrenze (256), davor
    // ist Stille. Gesucht wird der Versatz, bei dem ein Stück aus der Mitte am besten passt.
    let erster_ton = mit.chunks(2).position(|c| c[0] != 0.0 || c[1] != 0.0).expect("der Mitschnitt enthält Ton");
    let export_ton = export.chunks(2).position(|c| c[0] != 0.0 || c[1] != 0.0).unwrap();
    assert!(erster_ton >= export_ton);
    let grob = erster_ton - export_ton;
    let (von, bis) = (2 * SR as usize, ((sekunden as usize) * SR as usize).min(n - 1));
    let versatz = (grob.saturating_sub(2048)..grob + 2048)
        .filter(|v| v % 256 == grob % 256 || true)
        .min_by(|x, y| abweichung(&mit, &export, *x, von, von + 4800).total_cmp(&abweichung(&mit, &export, *y, von, von + 4800)))
        .unwrap();
    // läuft die Zeit auseinander? Je Sekunde muss derselbe Versatz der beste sein.
    for sek in 1..(sekunden as usize) {
        let v0 = sek * SR as usize;
        let bester = (versatz.saturating_sub(32)..versatz + 32).min_by(|x, y| abweichung(&mit, &export, *x, v0, v0 + 9600).total_cmp(&abweichung(&mit, &export, *y, v0, v0 + 9600))).unwrap();
        assert_eq!(bester, versatz, "Sekunde {sek}: Wiedergabe und Export laufen auseinander");
    }
    let groesste = abweichung(&mit, &export, versatz, von, bis);
    let laut = spitze(&export[2 * von..2 * bis]);
    let effektiv = |f: &dyn Fn(usize) -> f64| ((von..bis).map(f).sum::<f64>() / (bis - von) as f64).sqrt();
    let rest = effektiv(&|i| ((mit[2 * (i + versatz)] - export[2 * i]) as f64).powi(2)) / effektiv(&|i| (export[2 * i] as f64).powi(2));
    eprintln!("Varispeed {varispeed:?}: Versatz {versatz} Samples, größte Abweichung {groesste:e} bei Spitze {laut:.3}, Unterschied im Mittel {:.1} dB unter dem Signal", -20.0 * rest.log10());
    assert!(laut > 0.05, "im verglichenen Stück ist Ton");
    match grenze {
        Grenze::Spitze(anteil) => assert!(groesste <= anteil * laut, "Wiedergabe der App weicht vom Export ab: {groesste:e} (Spitze {laut})"),
        Grenze::Mittel(db) => assert!(-20.0 * rest.log10() > db, "Wiedergabe der App weicht im Mittel zu stark vom Export ab: {:.1} dB unter dem Signal", -20.0 * rest.log10()),
    }
}

enum Grenze {
    /// größte Abweichung eines Samples als Anteil der Spitze
    Spitze(f32),
    /// Unterschied im Mittel mindestens so viele dB unter dem Signal
    Mittel(f64),
}

#[test]
fn app_wiedergabe_gleicht_dem_export() {
    wiedergabe_gegen_export(Varispeed { an: true, modus: VarispeedModus::NurGeschwindigkeit, prozent: 6.0, ..Default::default() }, Grenze::Spitze(1e-4));
}

#[test]
fn app_wiedergabe_gleicht_dem_export_ohne_varispeed() {
    wiedergabe_gegen_export(Varispeed::default(), Grenze::Spitze(1e-4));
}

/// Als Bandmaschine hängt die innere Stückelung an der Blockgröße (bekannte Einschränkung aus dem
/// Bericht zu OSY-22): Die Automation greift bis zu 16 Samples früher oder später, an schnellen
/// Fahrten und Stumm-Kanten weichen einzelne Samples deshalb um einige Prozent der Spitze ab.
/// Dazu kommt ein fester Versatz unter einem Sample (das Band läuft auch im Stillstand weiter).
/// Die Zeit läuft nicht auseinander, und im Mittel liegt der Unterschied rund 30 dB unter dem
/// Signal; verlangt werden 20 dB.
#[test]
fn app_wiedergabe_gleicht_dem_export_als_bandmaschine() {
    wiedergabe_gegen_export(Varispeed { an: true, modus: VarispeedModus::Band, prozent: -12.0, ..Default::default() }, Grenze::Mittel(20.0));
}
