//! Ausgabe der neuen Messarten (Bericht, Bilder, `daten.json`, Vergleich) und ihr Weg durch die
//! Messreihe: neue Arten im JSON, Kanal-Wege, Summe mehrerer Einstellungen.
use osynth_messplatz::aufnahme::{Plan, Quelle};
use osynth_messplatz::ausgabe;
use osynth_messplatz::kandidat::oeffnen;
use osynth_messplatz::messreihe::{self, Messreihe};
use osynth_messplatz::messung;
use osynth_messplatz::pruefreihe::faelle;
use osynth_messplatz::referenz::Referenz;
use std::path::{Path, PathBuf};

const FS: u32 = 48_000;

fn ordner(name: &str) -> PathBuf {
    let o = std::env::temp_dir().join(format!("osynth-messplatz-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    std::fs::create_dir_all(&o).unwrap();
    o
}

fn spec(r: &Referenz) -> String {
    format!("referenz:{}", serde_json::to_string(r).unwrap())
}

fn messen(ziel: &Path, geraet: &Referenz, plan: Plan) -> osynth_messplatz::ergebnis::Messdatei {
    let mut k = oeffnen(&spec(geraet), FS, 512).unwrap();
    let a = messung::aufnehmen(k.as_mut(), "fall", plan, None).unwrap();
    ausgabe::fall_auswerten_und_schreiben(ziel, &a).unwrap().0
}

fn dateien(o: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(o).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    v.sort();
    v
}

/// Jede neue Art schreibt Bericht, Bilder und Daten; die Daten lassen sich exakt zurücklesen.
#[test]
fn jede_neue_art_schreibt_bericht_bilder_und_daten() {
    let o = ordner("arten");
    let plaene: Vec<(&str, Referenz, Plan, &[&str], &str)> = vec![
        ("vorecho", Referenz::LinFir { f0: 500.0, samples: 300 }, Plan::Vorecho { vorlauf: 64, hoehe: 0.25, laenge: 9600 }, &["huellkurve.svg", "huellkurve_baender.svg"], "Vorschwingen bis −60 dB"),
        ("spitzen", Referenz::Clip { schwelle: 0.5 }, Plan::Spitzen { quelle: faelle::quelle_sinus(FS, 5, 32, 10.0, 1.0, 0.1), deckel_dbtp: Some(-6.0) }, &["spitzen.svg"], "Der Deckel von −6,00 dBTP ist überschritten"),
        ("lautheit", Referenz::Durch, Plan::Lautheit { quelle: faelle::quelle_ebu(FS, &[(-23.0, 4.0)], 1), ziel: None }, &["kurzzeit.svg", "momentan.svg"], "Ausgang: integrierte Lautheit"),
        ("aliasprofil", Referenz::Kubik, faelle::plan_aliasprofil(FS, 1024, &[1000.0, 5000.0, 10_000.0, 20_000.0], &[-6.0, 0.0]), &["alias_linie.svg", "alias_summe.svg", "thd.svg"], "größte Alias-Summe"),
        ("zweiton", Referenz::Kubik, faelle::plan_zweiton(FS, 4096, 18_000.0, 19_000.0, 0.5, 0.5), &["produkte.svg"], "Summe der Faltprodukte"),
    ];
    for (art, geraet, plan, bilder, text) in plaene {
        let ziel = o.join(art);
        let m = messen(&ziel, &geraet, plan);
        assert_eq!(m.ergebnis.art(), art);
        let da = dateien(&ziel);
        for b in bilder {
            assert!(da.contains(&b.to_string()), "{art}: {b} fehlt in {da:?}");
            let svg = std::fs::read_to_string(ziel.join(b)).unwrap();
            assert!(svg.starts_with("<svg") && svg.contains("</svg>") && !svg.contains("NaN"), "{art}/{b}");
        }
        let bericht = std::fs::read_to_string(ziel.join("bericht.md")).unwrap();
        assert!(bericht.contains(text), "{art}: „{text}“ fehlt im Bericht:\n{bericht}");
        assert!(bericht.contains("## Kennzahlen") && bericht.contains("## Bilder"));
        // daten.json: exakt zurück
        assert_eq!(ausgabe::messdatei_lesen(&ziel).unwrap(), m);
        // zweimal schreiben ergibt dieselben Bytes
        let vorher = std::fs::read(ziel.join("daten.json")).unwrap();
        messen(&ziel, &geraet, m.fall.plan.clone());
        assert_eq!(std::fs::read(ziel.join("daten.json")).unwrap(), vorher);
    }
    std::fs::remove_dir_all(&o).unwrap();
}

/// Vergleich zweier Kandidaten bei den neuen Arten: Kennzahlen als Differenz, Kurven
/// übereinander; ein Ergebnis gegen sich selbst ist überall 0.
#[test]
fn vergleich_der_neuen_arten() {
    let o = ordner("vergleich");
    let plan = Plan::Vorecho { vorlauf: 64, hoehe: 0.25, laenge: 9600 };
    let kurz = messen(&o.join("kurz"), &Referenz::LinFir { f0: 500.0, samples: 200 }, plan.clone());
    let lang = messen(&o.join("lang"), &Referenz::LinFir { f0: 500.0, samples: 400 }, plan);
    let v = ausgabe::vergleich_schreiben(&o.join("v"), &kurz, &lang).unwrap();
    assert_eq!(v.art, "vorecho");
    let zahl = |name: &str| v.kennzahlen.iter().find(|k| k.name == name).unwrap_or_else(|| panic!("{name} fehlt: {:?}", v.kennzahlen.iter().map(|k| &k.name).collect::<Vec<_>>())).wert;
    assert_eq!(zahl("Lage der Hauptspitze B − A"), 200.0);
    assert!(zahl("Vorschwingen bis −60 dB B − A") > 1.0, "das längere Filter schwingt länger vor");
    assert!(v.kurven.iter().any(|k| k.name.starts_with("huellkurve: breitbandig")));
    let da = dateien(&o.join("v"));
    assert!(da.contains(&"huellkurve.svg".to_string()) && da.contains(&"vergleich.md".to_string()), "{da:?}");
    assert!(std::fs::read_to_string(o.join("v/vergleich.md")).unwrap().contains("Größte Abweichung"));
    let selbst = ausgabe::vergleichen(&kurz, &kurz).unwrap();
    assert!(selbst.kennzahlen.iter().all(|k| k.wert == 0.0) && selbst.kurven.iter().all(|k| k.y.iter().all(|y| *y == 0.0)));

    // Lautheit: Glocke gegen Durchleitung
    let plan = Plan::Lautheit { quelle: Quelle::Programm { laenge: 4 * FS as usize, pegel_db: 0.0, saat: 1 }, ziel: None };
    let a = messen(&o.join("a"), &Referenz::Durch, plan.clone());
    let b = messen(&o.join("b"), &Referenz::Glocke { f0: 1000.0, q: 0.5, gain_db: 6.0 }, plan);
    let v = ausgabe::vergleich_schreiben(&o.join("vl"), &a, &b).unwrap();
    let d = v.kennzahlen.iter().find(|k| k.name == "Ausgang: integrierte Lautheit B − A").unwrap().wert;
    assert!(d > 1.0 && d < 6.0, "{d}");
    assert_eq!(v.kennzahlen.iter().find(|k| k.name == "Eingang: integrierte Lautheit B − A").unwrap().wert, 0.0);
    // verschiedene Arten lassen sich nicht vergleichen
    assert!(ausgabe::vergleichen(&a, &kurz).is_err());
    std::fs::remove_dir_all(&o).unwrap();
}

/// Messreihe mit den neuen Arten, einem Kanal-Weg und einer Summe mehrerer Einstellungen.
#[test]
fn messreihe_mit_neuen_arten_kanaelen_und_summe() {
    let o = ordner("reihe");
    let f0 = faelle::weichen_f0(FS);
    let weiche = |zweig: u32| Referenz::Weiche { f0, typ: 2, zweig };
    let sidechain = faelle::bandkompressor(0.01, 0.1, 48, 0, true);
    let json = serde_json::json!({
        "aus": o,
        "abtastrate": FS,
        "rohdaten": false,
        "kandidaten": {
            "glocke": { "spec": spec(&Referenz::Glocke { f0: 1000.0, q: 1.0, gain_db: 6.0 }) },
            "durch": { "spec": spec(&Referenz::Durch) },
            "band": { "spec": spec(&sidechain) },
            "ganz": { "spec": spec(&weiche(3)) },
            "clip": { "spec": spec(&Referenz::Clip { schwelle: 0.5 }) }
        },
        "faelle": [
            { "name": "kanal_links", "messung": { "art": "frequenzgang", "laenge_s": 0.5 }, "kanaele": "links",
              "einstellung": { "glocke": [], "durch": [] }, "vergleich": ["durch", "glocke"] },
            { "name": "seite", "messung": { "art": "frequenzgang", "laenge_s": 0.5 }, "kanaele": "seite", "einstellung": { "glocke": [] } },
            { "name": "band_sidechain", "einstellung": { "band": [] },
              "messung": { "art": "band", "f_mess_hz": 1000, "pegel_mess_dbfs": -20, "ziel": "sidechain", "pegel_dbfs": [-50, -10, -50], "dauer_s": [0.2, 0.3, 1.0] } },
            { "name": "vorecho", "messung": { "art": "vorecho", "laenge_s": 0.2 }, "einstellung": { "glocke": [] } },
            { "name": "spitzen", "einstellung": { "clip": [] },
              "messung": { "art": "spitzen", "quelle": { "form": "sinus", "frequenz_hz": 12000, "phase_grad": 45, "pegel_dbfs": 0, "dauer_s": 0.2 }, "deckel_dbtp": -1 } },
            { "name": "lautheit", "einstellung": { "durch": [], "glocke": [] }, "vergleich": ["durch", "glocke"],
              "messung": { "art": "lautheit", "quelle": { "form": "toene", "toene": [[-23, 4]] }, "ziel_lufs": -23, "toleranz_lu": 0.5 } },
            { "name": "alias", "messung": { "art": "aliasprofil", "pegel_dbfs": [0], "fenster": 1024, "frequenzen_hz": [5000, 15000] }, "einstellung": { "clip": [] } },
            { "name": "zweiton", "messung": { "art": "zweiton", "f_a_hz": 18000, "f_b_hz": 19000, "pegel_dbfs": -6, "fenster": 4096 }, "einstellung": { "clip": [] } },
            { "name": "neutral", "messung": { "art": "frequenzgang", "laenge_s": 0.5 }, "neutral": true, "einstellung": { "ganz": [] } }
        ]
    });
    let reihe: Messreihe = serde_json::from_value(json).unwrap();
    let zeilen = messreihe::laufen(&reihe, None).unwrap();
    for z in &zeilen {
        assert!(z.fehler.is_none(), "{}: {:?}", z.fall, z.fehler);
    }
    assert_eq!(zeilen.len(), 9);
    // Kanal-Weg links: zweiter Ausgang im Unterordner, Vergleich beider Ausgänge
    let links = ausgabe::messdatei_lesen(&o.join("kanal_links/glocke")).unwrap();
    let rechts = ausgabe::messdatei_lesen(&o.join("kanal_links/glocke/rechts")).unwrap();
    assert_eq!((links.fall.ausgang.as_deref(), rechts.fall.ausgang.as_deref()), (None, Some("rechts")));
    assert!(o.join("kanal_links/vergleich/vergleich.json").is_file() && o.join("kanal_links/vergleich_rechts/vergleich.json").is_file());
    assert!(std::fs::read_to_string(o.join("kanal_links/glocke/bericht.md")).unwrap().contains("[rechts/bericht.md](rechts/bericht.md)"));
    assert!(o.join("seite/glocke/seite/daten.json").is_file());
    // ohne „rohdaten“ bleiben keine WAV-Dateien liegen, auch nicht die der Sidechain
    assert!(dateien(&o.join("band_sidechain/band")).iter().all(|d| !d.ends_with(".wav")));
    // Urteil der Lautheit im Bericht, Vergleich meldet die Änderung durch die Glocke
    assert!(std::fs::read_to_string(o.join("lautheit/durch/bericht.md")).unwrap().contains("**eingehalten**"));
    assert!(zeilen[5].kennzahlen.iter().any(|k| k.name == "Ausgang: integrierte Lautheit B − A" && k.wert > 1.0));
    // „neutral“ steht im Frequenzgang
    let osynth_messplatz::ergebnis::Ergebnis::Frequenzgang(f) = ausgabe::messdatei_lesen(&o.join("neutral/ganz")).unwrap().ergebnis else { panic!() };
    assert!(f.neutral.unwrap().betrag_max_db < 1e-4);
    ausgabe::uebersicht_schreiben(&o, "Probe", "").unwrap();
    let uebersicht = std::fs::read_to_string(o.join("uebersicht.md")).unwrap();
    for art in ["Zeitverhalten eines Bands", "Vor- und Nachschwingen", "Spitzenpegel und True Peak", "Lautheit", "Aliasing-Profil", "Zweiton"] {
        assert!(uebersicht.contains(art), "{art} fehlt in der Übersicht");
    }
    std::fs::remove_dir_all(&o).unwrap();
}

/// Summe mehrerer Einstellungen in der Messreihe. Prüfgeräte haben keine Parameter; die Teile
/// sind hier deshalb eigene Kandidaten, und die Summe entsteht über `summe_schreiben` wie beim
/// Befehl `summe`.
#[test]
fn summe_der_teile_gegen_das_ganze() {
    let o = ordner("summe");
    let f0 = faelle::weichen_f0(FS);
    let mut aufnahmen = Vec::new();
    for zweig in [0u32, 1] {
        let mut k = oeffnen(&spec(&Referenz::Weiche { f0, typ: 2, zweig }), FS, 512).unwrap();
        let a = messung::aufnehmen(k.as_mut(), &format!("teil{zweig}"), faelle::plan_impuls(FS), None).unwrap();
        // über die Platte, wie der Befehl `summe` es tut
        let e = osynth_messplatz::analyse::auswerten(&a).unwrap();
        ausgabe::fall_schreiben(&o.join(format!("teil{zweig}")), &a, &e).unwrap();
        aufnahmen.push(ausgabe::aufnahme_lesen(&o.join(format!("teil{zweig}"))).unwrap());
    }
    let mut k = oeffnen(&spec(&Referenz::Weiche { f0, typ: 2, zweig: 3 }), FS, 512).unwrap();
    let ganz_aufnahme = messung::aufnehmen(k.as_mut(), "ganz", faelle::plan_impuls(FS), None).unwrap();
    let (ganz, _) = ausgabe::fall_auswerten_und_schreiben(&o.join("ganz"), &ganz_aufnahme).unwrap();
    let (summe, kennzahlen) = messreihe::summe_schreiben("summe", &aufnahmen.iter().collect::<Vec<_>>(), Some(&ganz), &o.join("summe"), &o.join("summe_gegen_ganz"), false).unwrap();
    assert_eq!(summe.fall.teile, ["teil0", "teil1"]);
    assert!(summe.fall.kandidat.name.starts_with("Summe von 2 Messungen"));
    let groesste = kennzahlen.iter().find(|k| k.name == "Betrag: größte Abweichung").unwrap().wert;
    assert!(groesste < 1e-5, "Summe weicht vom Ganzen um {groesste} dB ab");
    let bericht = std::fs::read_to_string(o.join("summe/bericht.md")).unwrap();
    assert!(bericht.contains("Summe der Antworten von") && bericht.contains("Größte Abweichung des Betrags von 0 dB"), "{bericht}");
    assert!(o.join("summe_gegen_ganz/vergleich.md").is_file());
    assert!(!o.join("summe/antwort.wav").exists());
    std::fs::remove_dir_all(&o).unwrap();
}

/// Angaben, die nicht gehen, nennen den Grund.
#[test]
fn angaben_werden_geprueft() {
    assert!(messreihe::kanaele_lesen(Some("oben"), None).unwrap_err().contains("links, rechts, mitte, seite"));
    assert!(messreihe::kanaele_lesen(None, Some("ms")).unwrap_err().contains("braucht"));
    assert_eq!(messreihe::kanaele_lesen(None, None).unwrap(), None);
    use osynth_messplatz::aufnahme::{Ausgaenge, Eingang};
    let k = messreihe::kanaele_lesen(Some("seite"), None).unwrap().unwrap();
    assert_eq!((k.ein, k.aus), (Eingang::Seite, Ausgaenge::Ms));
    let k = messreihe::kanaele_lesen(Some("mitte"), Some("lr")).unwrap().unwrap();
    assert_eq!((k.ein, k.aus), (Eingang::Mitte, Ausgaenge::Lr));
    let band: messreihe::MessAngabe = serde_json::from_value(serde_json::json!({ "art": "band", "f_mess_hz": 1000, "ziel": "oben", "pegel_dbfs": [-40, -10], "dauer_s": [0.1, 0.1] })).unwrap();
    assert!(band.vorbereiten(FS).unwrap_err().contains("haupt und sidechain"));
    // Frequenzen werden auf ganzzahlige Verhältnisse der Perioden gerundet
    let band: messreihe::MessAngabe = serde_json::from_value(serde_json::json!({ "art": "band", "f_mess_hz": 1000, "f_ausloeser_hz": 240, "pegel_dbfs": [-40, -10], "dauer_s": [0.1, 0.1] })).unwrap();
    let (Plan::Band { periode, ausloeser, fenster, amplitude, .. }, _) = band.vorbereiten(FS).unwrap() else { panic!() };
    assert_eq!((periode, ausloeser.periode, fenster, amplitude), (48, 192, 192, 0.1));
    // ein Ton, der selbst springt: kein eigener Messton
    let selbst: messreihe::MessAngabe = serde_json::from_value(serde_json::json!({ "art": "band", "f_mess_hz": 50, "pegel_dbfs": [-40, -10], "dauer_s": [0.5, 0.5] })).unwrap();
    let (Plan::Band { periode, ausloeser, amplitude, .. }, _) = selbst.vorbereiten(FS).unwrap() else { panic!() };
    assert_eq!((periode, ausloeser.periode, amplitude), (960, 960, 0.0));
    assert_eq!(messreihe::frequenz_bruch(12_000.0, FS), (1, 4));
    assert_eq!(messreihe::frequenz_bruch(1000.0, 44_100), (10, 441));
}

/// `"summe"` in der Messreihe: je Kandidat das Ganze, jedes Teil mit seinen zusätzlichen
/// Schritten, die Summe der Teile und ihr Vergleich mit dem Ganzen. Hier mit dem Kanal-EQ: zwei
/// Teile mit je einer Glocke; ihre Summe ist das Doppelte des Ganzen plus die Glocken.
#[test]
fn messreihe_summe_mehrerer_einstellungen() {
    let o = ordner("reihe-summe");
    let json = serde_json::json!({
        "aus": o,
        "abtastrate": FS,
        "kandidaten": { "eq": { "spec": "eigen:kanal-eq" } },
        "faelle": [
            { "name": "teile", "messung": { "art": "frequenzgang", "laenge_s": 0.5 }, "einstellung": { "eq": [] },
              "summe": { "teile": {
                  "a": { "eq": [ { "p": 19, "text": "200" }, { "p": 20, "text": "6" } ] },
                  "b": { "eq": [ { "p": 19, "text": "5000" }, { "p": 20, "text": "-6" } ] } } } }
        ]
    });
    let reihe: Messreihe = serde_json::from_value(json).unwrap();
    let zeilen = messreihe::laufen(&reihe, None).unwrap();
    assert!(zeilen[0].fehler.is_none(), "{:?}", zeilen[0].fehler);
    let basis = o.join("teile/eq");
    for pfad in ["daten.json", "teil_a/daten.json", "teil_b/daten.json", "summe/daten.json", "summe/bericht.md", "summe_gegen_ganz/vergleich.md"] {
        assert!(basis.join(pfad).is_file(), "{pfad} fehlt");
    }
    // die Teile tragen ihre eigenen Schritte, das Ganze nicht
    let ganz = ausgabe::messdatei_lesen(&basis).unwrap();
    let teil_a = ausgabe::messdatei_lesen(&basis.join("teil_a")).unwrap();
    assert!(ganz.fall.kandidat.parameter.is_empty());
    assert_eq!(teil_a.fall.kandidat.parameter.len(), 2);
    let summe = ausgabe::messdatei_lesen(&basis.join("summe")).unwrap();
    assert_eq!(summe.fall.teile, ["teile_eq_teil_a", "teile_eq_teil_b"]);
    // fern beider Glocken ist jedes Teil 0 dB, die Summe also +6,02 dB gegen das Ganze
    let osynth_messplatz::ergebnis::Ergebnis::Frequenzgang(f) = &summe.ergebnis else { panic!() };
    let i = f.frequenz_hz.iter().position(|hz| *hz > 1000.0).unwrap();
    assert!((f.betrag_db[i] - 20.0 * 2f64.log10()).abs() < 0.05, "{}", f.betrag_db[i]);
    assert!(zeilen[0].kennzahlen.iter().any(|k| k.name == "Betrag: größte Abweichung" && k.wert > 6.0));
    std::fs::remove_dir_all(&o).unwrap();
}
