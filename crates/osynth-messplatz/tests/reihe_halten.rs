//! Messreihe mit `"halten": true`: Der Plugin-Prozess startet einmal für alle Fälle, und
//! Einstellungen wandern trotzdem nicht von Fall zu Fall. Eigenes Testprogramm, weil es die
//! Prozessstarts des ganzen Programms zählt.
mod kandidat_hilfe;
use kandidat_hilfe::testplugin;
use osynth_messplatz::ergebnis::{Ergebnis, Messdatei};
use osynth_messplatz::kandidat::plugin::prozess_starts;
use osynth_messplatz::messreihe::{self, Messreihe};

fn reihe(aus: &std::path::Path, halten: bool) -> Messreihe {
    let json = serde_json::json!({
        "aus": aus,
        "kandidaten": { "pegel": { "spec": format!("clap:{}#osynth.test.pegel", testplugin()), "halten": halten } },
        "faelle": [
            { "name": "halb", "messung": { "art": "frequenzgang", "laenge_s": 0.1 }, "einstellung": { "pegel": [ { "p": 1, "normiert": 0.5 } ] } },
            { "name": "werk", "messung": { "art": "frequenzgang", "laenge_s": 0.1 }, "einstellung": { "pegel": [] } },
            { "name": "viertel", "messung": { "art": "frequenzgang", "laenge_s": 0.1 }, "einstellung": { "pegel": [ { "p": "Pegel", "text": "25 %" } ] } }
        ]
    });
    serde_json::from_value(json).unwrap()
}

/// Betrag bei 1 kHz in dB aus `daten.json` eines Falls.
fn betrag_db(aus: &std::path::Path, fall: &str) -> f64 {
    let text = std::fs::read_to_string(aus.join(fall).join("pegel").join("daten.json")).unwrap();
    let m: Messdatei = serde_json::from_str(&text).unwrap();
    let Ergebnis::Frequenzgang(f) = m.ergebnis else { panic!("kein Frequenzgang") };
    let i = f.frequenz_hz.iter().position(|hz| *hz >= 1000.0).unwrap();
    f.betrag_db[i]
}

#[test]
fn halten_startet_einmal_und_setzt_je_fall_zurueck() {
    let tmp = std::env::temp_dir().join(format!("osynth-reihe-halten-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);

    // ohne Halten: je Fall zwei Prozesse (Öffnen, dann der Neustart vor der Aufnahme)
    let vorher = prozess_starts();
    let ohne = tmp.join("ohne");
    let zeilen = messreihe::laufen(&reihe(&ohne, false), None).unwrap();
    assert!(zeilen.iter().all(|z| z.fehler.is_none()), "{:?}", zeilen.iter().map(|z| &z.fehler).collect::<Vec<_>>());
    assert_eq!(prozess_starts() - vorher, 6, "ohne Halten startet jeder Fall seinen Prozess zweimal");

    // mit Halten: ein Prozess für alle Fälle
    let vorher = prozess_starts();
    let mit = tmp.join("mit");
    let zeilen = messreihe::laufen(&reihe(&mit, true), None).unwrap();
    assert!(zeilen.iter().all(|z| z.fehler.is_none()), "{:?}", zeilen.iter().map(|z| &z.fehler).collect::<Vec<_>>());
    assert_eq!(prozess_starts() - vorher, 1, "mit Halten startet der Prozess nur einmal");

    // dieselben Ergebnisse, und „werk“ nach „halb“ steht wieder auf 100 %
    for (fall, soll) in [("halb", -6.0206), ("werk", 0.0), ("viertel", -12.0412)] {
        for ordner in [&ohne, &mit] {
            let db = betrag_db(ordner, fall);
            assert!((db - soll).abs() < 0.001, "{fall} in {}: {db} dB statt {soll} dB", ordner.display());
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
}
