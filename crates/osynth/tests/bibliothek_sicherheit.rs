//! Rückfalltests für Bibliothek-Sicherheit (K7):
//! - Verschieben auf einen Symlink, der auf dieselbe Datei zeigt, löscht das Original nicht.
//! - Beschädigte `Plugins.json` wird beim Schreiben als `.kaputt` gesichert statt still geleert.
use osynth::bibliothek::Bibliothek;

#[test]
fn verschieben_auf_symlink_zum_original_loescht_datei_nicht() {
    let tmp = tempfile::tempdir().unwrap();
    let bib = Bibliothek::oeffnen(tmp.path()).unwrap();
    let ordner = bib.ordner_anlegen(std::path::Path::new(""), Some("Drums")).unwrap();
    let orig = bib.samples().join("kick.wav");
    std::fs::write(&orig, b"RIFF-TEST-KICK-DATEN").unwrap();
    let link = bib.samples().join(&ordner).join("kick.wav");
    std::os::unix::fs::symlink(&orig, &link).unwrap();

    let res = bib.verschieben(&orig, std::path::Path::new("Drums")).expect("Verschieben auf Symlink muss gelingen");
    assert!(res.pfad.exists(), "Zieldatei fehlt nach Verschieben");
    assert!(!std::fs::symlink_metadata(&res.pfad).unwrap().file_type().is_symlink(), "Symlink wurde nicht ersetzt");
    assert_eq!(std::fs::read(&res.pfad).unwrap(), b"RIFF-TEST-KICK-DATEN", "Dateiinhalt verloren!");
}

#[test]
fn beschaedigte_plugins_json_wird_gesichert_statt_ueberschrieben() {
    let tmp = tempfile::tempdir().unwrap();
    let bib = Bibliothek::oeffnen(tmp.path()).unwrap();
    let plugins_json = tmp.path().join("Plugins.json");
    std::fs::write(&plugins_json, "{ kaputtes json").unwrap();

    // Lesen für die Oberfläche liefert leer, überschreibt die Datei aber nicht
    assert!(bib.plugin_ordner().is_empty());
    assert!(plugins_json.exists());

    // Schreibvorgang verweigert stilles Überschreiben und legt Sicherung `.kaputt` an
    let err = bib.plugin_ordner_anlegen(Some("Synths")).unwrap_err();
    assert!(err.contains("beschädigt"), "unerwarteter Fehler: {err}");
    assert!(tmp.path().join("Plugins.json.kaputt").exists(), "Sicherung Plugins.json.kaputt fehlt");
    assert_eq!(std::fs::read_to_string(tmp.path().join("Plugins.json.kaputt")).unwrap(), "{ kaputtes json");
}
