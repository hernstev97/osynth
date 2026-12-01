//! Kandidat mit den CLAP-Testplugins aus `osynth-testplugin`: Latenz, Parameter (normiert und
//! nach Text), Erhalt über den Neustart, Wiederholbarkeit.
mod kandidat_hilfe;
use kandidat_hilfe::{rauschen, testplugin};
use osynth_messplatz::aufnahme::Stereo;
use osynth_messplatz::kandidat::plugin::PluginKandidat;
use osynth_messplatz::kandidat::{Kandidat, oeffnen};

fn verzoegerung() -> String {
    format!("clap:{}#osynth.test.verzoegerung", testplugin())
}
fn pegel() -> String {
    format!("clap:{}#osynth.test.pegel", testplugin())
}
/// Parameter „Pegel“ von `osynth.test.pegel`
const PEGEL: u32 = 1;

#[test]
fn verzoegerung_meldet_und_haelt_64_samples() {
    for block in [64usize, 512, 100] {
        let mut k = oeffnen(&verzoegerung(), 48_000, block).unwrap();
        assert_eq!(k.latenz(), 64);
        // ohne Einlaufzeit: Der Ring des Plugins ist nach dem Start leer
        k.neu_starten().unwrap();
        assert_eq!(k.latenz(), 64);
        let ein = rauschen(10 * block + 17, 5);
        let aus = k.rechnen(&ein).unwrap();
        assert!(aus.l[..64].iter().chain(&aus.r[..64]).all(|v| *v == 0.0), "die ersten 64 Samples sind Stille");
        assert_eq!(aus.l[64..], ein.l[..ein.l.len() - 64], "links genau um 64 Samples verzögert");
        assert_eq!(aus.r[64..], ein.r[..ein.r.len() - 64], "rechts genau um 64 Samples verzögert");
        assert_eq!(k.info().name, "Verzögerung 64");
    }
}

#[test]
fn pegel_parameter_normiert_und_nach_text() {
    let mut k = oeffnen(&pegel(), 48_000, 512).unwrap();
    let liste = k.parameter().unwrap();
    let p = liste.iter().find(|p| p.id == PEGEL).expect("Parameter 1");
    assert_eq!((p.name.as_str(), p.wert, p.standard, p.text.as_str(), p.stufen), ("Pegel", 1.0, 1.0, "100 %", 0));
    assert_eq!(k.parameter_text(PEGEL, 0.5).unwrap(), "50 %");
    assert_eq!(k.parameter_text(PEGEL, 1.0).unwrap(), "100 %", "die Abfrage ändert den Parameter nicht");
    assert!(k.parameter_text(77, 0.5).is_err());
    assert!(k.parameter_setzen(77, 0.5).unwrap_err().contains("gibt es nicht"));
    assert!(k.parameter_setzen(PEGEL, 1.5).is_err());

    // normiert setzen wirkt
    k.parameter_setzen(PEGEL, 0.5).unwrap();
    // schon vor dem nächsten Block steht der neue Wert in der Liste
    let p = k.parameter().unwrap().into_iter().find(|p| p.id == PEGEL).unwrap();
    assert_eq!((p.wert, p.text.as_str()), (0.5, "50 %"));
    k.neu_starten().unwrap();
    let ein = rauschen(3000, 9);
    let aus = k.rechnen(&ein).unwrap();
    let halb = Stereo { l: ein.l.iter().map(|v| v * 0.5).collect(), r: ein.r.iter().map(|v| v * 0.5).collect() };
    assert!(aus == halb, "Ausgang ist der halbe Eingang");
    let p = k.parameter().unwrap().into_iter().find(|p| p.id == PEGEL).unwrap();
    assert_eq!((p.wert, p.text.as_str()), (0.5, "50 %"), "das Plugin meldet den Wert selbst");
    let info = k.info();
    assert_eq!(info.parameter.len(), 1);
    assert_eq!((info.parameter[0].id, info.parameter[0].name.as_str(), info.parameter[0].normiert, info.parameter[0].text.as_str()), (PEGEL, "Pegel", 0.5, "50 %"));

    // nach Text: Das Testplugin kann Text nicht umrechnen, der Messplatz sucht über die Anzeige
    k.parameter_setzen_text(PEGEL, "25 %").unwrap();
    let info = k.info();
    assert_eq!(info.parameter.len(), 1, "je ID ein Eintrag");
    assert!((info.parameter[0].normiert - 0.25).abs() < 1e-9, "gefunden: {}", info.parameter[0].normiert);
    assert_eq!(info.parameter[0].text, "25 %");
    k.neu_starten().unwrap();
    let aus = k.rechnen(&ein).unwrap();
    for (a, e) in aus.l.iter().zip(&ein.l) {
        assert!((a - e * 0.25).abs() <= 1e-9, "{a} statt {}", e * 0.25);
    }
    // Zahl ohne Einheit, Zahl außerhalb, Unsinn
    k.parameter_setzen_text(PEGEL, "80").unwrap();
    assert!((k.info().parameter[0].normiert - 0.8).abs() < 1e-9);
    assert!(k.parameter_setzen_text(PEGEL, "150 %").unwrap_err().contains("über dem Bereich"));
    assert!(k.parameter_setzen_text(PEGEL, "laut").unwrap_err().contains("keine Zahl"));
    assert!(k.parameter_setzen_text(PEGEL, "3 dB").unwrap_err().contains("Einheit"));
    assert!((k.info().parameter[0].normiert - 0.8).abs() < 1e-9, "ein Fehler ändert nichts");
}

#[test]
fn parameter_ueberleben_den_neustart() {
    let mut k = PluginKandidat::oeffnen(&pegel(), 48_000, 256).unwrap();
    k.einlauf_setzen(0.05);
    k.parameter_setzen(PEGEL, 0.125).unwrap();
    let ein = rauschen(2000, 11);
    for runde in 0..3 {
        let pid = k.pid().unwrap();
        k.neu_starten().unwrap();
        assert_ne!(k.pid().unwrap(), pid, "Runde {runde}: neuer Prozess");
        let aus = k.rechnen(&ein).unwrap();
        assert!(aus.l.iter().zip(&ein.l).all(|(a, e)| *a == e * 0.125), "Runde {runde}: Pegel 0,125 gilt im neuen Prozess");
        let p = k.parameter().unwrap().into_iter().find(|p| p.id == PEGEL).unwrap();
        assert_eq!(p.wert, 0.125);
    }
    // schnelle Betriebsart: derselbe Prozess, derselbe Klang
    k.schnell_setzen(true);
    let pid = k.pid().unwrap();
    k.neu_starten().unwrap();
    assert_eq!(k.pid().unwrap(), pid);
    assert!(k.rechnen(&ein).unwrap().l.iter().zip(&ein.l).all(|(a, e)| *a == e * 0.125));
    // Das Testplugin hat keine state-Erweiterung: Zustand setzen ist ein klarer Fehler und
    // lässt die Parameter stehen.
    let e = k.zustand_setzen(b"x").unwrap_err();
    assert!(e.contains("Zustand setzen"), "{e}");
    assert!(k.zustand_holen().is_err());
    assert_eq!(k.info().parameter.len(), 1);
    assert!(k.info().zustand_sha256.is_none());
}

#[test]
fn parameter_ohne_neustart_wirkt_im_naechsten_block() {
    let mut k = oeffnen(&pegel(), 48_000, 128).unwrap();
    k.neu_starten().unwrap();
    let ein = rauschen(256, 2);
    assert!(k.rechnen(&ein).unwrap() == ein, "Standard ist Pegel 1");
    k.parameter_setzen(PEGEL, 0.0).unwrap();
    let aus = k.rechnen(&ein).unwrap();
    assert!(aus.l.iter().all(|v| *v == 0.0), "das Ereignis steht am Anfang des nächsten Blocks");
}

#[test]
fn zwei_laeufe_sind_bitgleich() {
    let ein = rauschen(48_000 + 333, 21);
    let lauf = |k: &mut Box<dyn Kandidat>| {
        k.neu_starten().unwrap();
        k.rechnen(&ein).unwrap()
    };
    let mut k = oeffnen(&pegel(), 48_000, 512).unwrap();
    k.parameter_setzen(PEGEL, 0.3).unwrap();
    let (a, b) = (lauf(&mut k), lauf(&mut k));
    assert!(a == b, "Pegel: zwei Läufe unterscheiden sich");
    assert!(a.l.iter().any(|v| *v != 0.0));
    // ein zweiter Kandidat mit denselben Einstellungen liefert dasselbe
    let mut k2 = oeffnen(&pegel(), 48_000, 512).unwrap();
    k2.parameter_setzen(PEGEL, 0.3).unwrap();
    assert!(lauf(&mut k2) == a);
    assert_eq!(k2.info(), k.info());
    let mut v = oeffnen(&verzoegerung(), 48_000, 512).unwrap();
    let (a, b) = (lauf(&mut v), lauf(&mut v));
    assert!(a == b, "Verzögerung: zwei Läufe unterscheiden sich");
}
