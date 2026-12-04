//! Vorwärtskompatibilität von `EigenGeraet` (unbekannte/neuere eingebaute Geräte & Felder).
use osynth_modell::{EigenArt, EigenGeraet, PluginFormat, Projekt, SpurArt};

#[test]
fn unbekanntes_eigenes_geraet_laedt_verlustfrei_und_speichert_identisch() {
    let mut p = Projekt::neu("Unbenannt 3", 124.0);
    let s = p.spur_hinzufuegen("Synth", SpurArt::Midi);
    let eq = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    eq.name = "Zukunft-LFO".into();
    eq.plugin_id = "osynth.zukunft-lfo".into();

    // JSON mit unbekannter Geräte-Variante (wie z. B. "lfo_tool" in einer älteren Fassung)
    let mut val = serde_json::to_value(&p).unwrap();
    let roh_geraet = serde_json::json!({
        "art": "zukunft_lfo_v2",
        "tiefe": 0.85,
        "punkte": [
            { "x": 0.0, "y": 1.0, "krumm": -0.35 },
            { "x": 0.5, "y": 0.25, "krumm": 0.4 }
        ],
        "modus": "super_gate",
        "aktiv": true
    });
    val["spuren"][0]["kanal"]["geraete"][0]["eigen"] = roh_geraet.clone();
    let json = serde_json::to_string_pretty(&val).unwrap();

    // Deserialisieren darf NICHT abbrechen!
    let geladen: Projekt = serde_json::from_str(&json).expect("unbekanntes Gerät darf Laden nicht abbrechen");
    let pl = &geladen.spuren[0].kanal.geraete[0];
    assert_eq!(pl.format, PluginFormat::Eigen);
    assert_eq!(pl.eigen_art(), None);
    let unb = pl.eigen.as_ref().and_then(EigenGeraet::unbekannt).expect("Unbekannt-Platzhalter");
    assert_eq!(unb.art, "zukunft_lfo_v2");
    assert_eq!(unb.roh, roh_geraet);
    assert_eq!(
        geladen.unbekannte_eigene_geraete(),
        vec![("Synth".to_string(), "Zukunft-LFO".to_string(), "zukunft_lfo_v2".to_string())]
    );

    // Parameter-Zugriffe bleiben sicher No-Op / None
    assert_eq!(pl.eigen.as_ref().unwrap().wert(0), None);
    assert_eq!(pl.eigen.as_ref().unwrap().normiert(0), None);
    assert!(pl.eigen.as_ref().unwrap().parameter().is_empty());

    // Verlustfreie Rückspeicherung: Original-JSON bleibt identisch erhalten
    let zurueck_val = serde_json::to_value(&geladen).unwrap();
    assert_eq!(zurueck_val["spuren"][0]["kanal"]["geraete"][0]["eigen"], roh_geraet);
}

#[test]
fn bekanntes_geraet_mit_neuerer_enum_variante_bleibt_verlustfrei_erhalten() {
    let mut p = Projekt::neu("Neuere EQ-Variante", 120.0);
    let s = p.spur_hinzufuegen("Bass", SpurArt::Audio);
    s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);

    let mut val = serde_json::to_value(&p).unwrap();
    val["spuren"][0]["kanal"]["geraete"][0]["eigen"]["phasenmodus"] = serde_json::json!("quantum_phase_v9");
    let erwartetes_eigen = val["spuren"][0]["kanal"]["geraete"][0]["eigen"].clone();

    let geladen: Projekt = serde_json::from_value(val).expect("neuere Feldvariante wird aufgefangen");
    let unb = geladen.spuren[0].kanal.geraete[0]
        .eigen
        .as_ref()
        .and_then(EigenGeraet::unbekannt)
        .expect("muss als verlustfreier Platzhalter geladen werden");
    assert_eq!(unb.art, "kanal_eq");
    assert!(unb.ursache.is_some());
    assert_eq!(serde_json::to_value(&geladen).unwrap()["spuren"][0]["kanal"]["geraete"][0]["eigen"], erwartetes_eigen);
}

#[test]
fn echt_kaputtes_eigen_json_wird_weiterhin_abgelehnt() {
    assert!(serde_json::from_str::<EigenGeraet>("{}").is_err());
    assert!(serde_json::from_str::<EigenGeraet>("42").is_err());
    assert!(serde_json::from_str::<EigenGeraet>(r#"{"art": ""}"#).is_err());
    assert!(serde_json::from_str::<EigenGeraet>(r#"{"art": 123}"#).is_err());
}
