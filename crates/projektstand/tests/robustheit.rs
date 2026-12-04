//! Regressionstests für Befunde W13a/W13d in `projektstand`:
//! NaN-Projekt wird nicht geschrieben, fehlende aktive Variante panict nicht,
//! zyklische Vorgängerkette bricht mit Fehler statt Endlosschleife ab.

use osynth_modell::Projekt;
use projektstand::Projektspeicher;

#[test]
fn nan_projekt_wird_nicht_auf_platte_geschrieben() {
    let dir = tempfile::tempdir().unwrap();
    let p = Projekt::neu("Sauber", 120.0);
    let sp = Projektspeicher::anlegen(dir.path(), &p).unwrap();

    let mut kaputt = p.clone();
    kaputt.tempo = f64::NAN;
    assert!(sp.arbeitsstand_schreiben(&kaputt).is_err());
    assert!(sp.speichern(&kaputt, None).is_err());
    // Alter Stand auf Platte blieb unversehrt und lesbar:
    assert_eq!(sp.arbeitsstand().unwrap().tempo, 120.0);
}

#[test]
fn fehlende_aktive_variante_liefert_fehler_statt_panic() {
    let dir = tempfile::tempdir().unwrap();
    let sp = Projektspeicher::anlegen(dir.path(), &Projekt::neu("Var", 120.0)).unwrap();
    let vpfad = dir.path().join("verlauf").join("varianten.json");
    std::fs::write(&vpfad, r#"{"aktiv":"GibtEsNicht","varianten":[]}"#).unwrap();

    assert!(sp.aktive_variante().is_err());
    assert!(sp.letzte_version().is_err());
}

#[test]
fn zyklische_versionskette_bricht_mit_fehler_ab() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Projekt::neu("Zyklus", 120.0);
    let sp = Projektspeicher::anlegen(dir.path(), &p).unwrap();
    sp.speichern(&p, Some("v1")).unwrap();
    p.tempo = 130.0;
    sp.speichern(&p, Some("v2")).unwrap();

    // Künstlichen Zyklus 1 -> 2 -> 1 in verlauf/versionen/000001.json einbauen
    let v1 = dir.path().join("verlauf").join("versionen").join("000001.json");
    let mut txt = std::fs::read_to_string(&v1).unwrap();
    txt = txt.replace("\"vorgaenger\": null", "\"vorgaenger\": 2");
    std::fs::write(&v1, txt).unwrap();

    let erg = sp.zeitleiste("Original");
    assert!(erg.is_err(), "zyklische Versionskette muss Fehler liefern");
}

#[test]
fn anlegen_mit_nan_hinterlaesst_keinen_halbfertigen_ordner() {
    let dir = tempfile::tempdir().unwrap();
    let ziel = dir.path().join("halbfertig");
    let mut p = Projekt::neu("Kaputt", 120.0);
    p.tempo = f64::NAN;
    assert!(Projektspeicher::anlegen(&ziel, &p).is_err());
    assert!(!ziel.join("verlauf").exists(), "bei ungültigem Projekt darf kein verlauf/-Ordner entstehen");
}

#[test]
fn unbekanntes_geraet_ueberlebt_projektstand_speichern_und_pruefen() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Projekt::neu("Vorwärts", 126.0);
    let s = p.spur_hinzufuegen("Lead", osynth_modell::SpurArt::Audio);
    s.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq);
    let sp = Projektspeicher::anlegen(dir.path(), &p).unwrap();

    // Unbekanntes Gerät in projekt.json injizieren (wie aus neuerer OSYNTH-Version)
    let mut val: serde_json::Value = serde_json::from_slice(&std::fs::read(sp.projektdatei()).unwrap()).unwrap();
    let fremd_eigen = serde_json::json!({
        "art": "zukunft_fx",
        "tiefe": 0.42,
        "muster": [1, 0, 1, 1]
    });
    val["spuren"][0]["kanal"]["geraete"][0]["eigen"] = fremd_eigen.clone();
    std::fs::write(sp.projektdatei(), serde_json::to_vec_pretty(&val).unwrap()).unwrap();

    let geladen = sp.arbeitsstand().expect("muss trotz unbekanntem Gerät laden");
    assert_eq!(geladen.unbekannte_eigene_geraete().len(), 1);
    sp.speichern(&geladen, Some("Mit unbekanntem Gerät")).unwrap();
    let bericht = sp.pruefen(true).unwrap();
    assert!(bericht.probleme.is_empty(), "Prüfung muss sauber bleiben: {:?}", bericht.probleme);

    let erneut = sp.arbeitsstand().unwrap();
    let out_val = serde_json::to_value(&erneut).unwrap();
    assert_eq!(out_val["spuren"][0]["kanal"]["geraete"][0]["eigen"], fremd_eigen);
}

#[test]
fn abgeschnittene_und_korrupte_json_dateien_panicken_nicht() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Projekt::neu("FuzzJSON", 124.0);
    let s = p.spur_hinzufuegen("Synth", osynth_modell::SpurArt::Midi);
    s.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq);
    let sp = Projektspeicher::anlegen(dir.path(), &p).unwrap();
    sp.speichern(&p, Some("v1")).unwrap();

    let ziele = [
        sp.projektdatei(),
        dir.path().join("verlauf").join("varianten.json"),
        dir.path().join("verlauf").join("versionen").join("000001.json"),
    ];
    let originale: Vec<Vec<u8>> = ziele.iter().map(|z| std::fs::read(z).unwrap()).collect();

    for (idx, ziel) in ziele.iter().enumerate() {
        let orig = &originale[idx];
        // Jedes 5-%-Präfix + leere Datei + Müllbytes testen
        for schritt in 0..20 {
            let len = orig.len() * schritt / 20;
            std::fs::write(ziel, &orig[..len]).unwrap();
            let _ = sp.arbeitsstand();
            let _ = sp.aktive_variante();
            let _ = sp.zeitleiste("Original");
            let _ = sp.pruefen(false);
        }
        for muell in [&b""[..], &b"{}"[..], &b"null"[..], &b"\x00\xff\xfe\xfd"[..], &b"{\"format\":999999}"[..]] {
            std::fs::write(ziel, muell).unwrap();
            let _ = sp.arbeitsstand();
            let _ = sp.aktive_variante();
            let _ = sp.zeitleiste("Original");
            let _ = sp.pruefen(false);
        }
        // Original wiederherstellen für das nächste Ziel
        std::fs::write(ziel, orig).unwrap();
    }
    assert!(sp.arbeitsstand().is_ok(), "nach Wiederherstellung muss das Projekt wieder lesbar sein");
}
