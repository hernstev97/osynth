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
